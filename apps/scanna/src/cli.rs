mod adjustments;
mod arguments;
mod blank_backs;
pub(crate) mod capture;
mod color;
mod devices;
mod histogram;
mod host;
mod models;
mod output;
mod package;
mod password;
mod placement;
mod print;
mod review;

use anyhow::{Context, Result, bail};
use arguments::Options;
pub(crate) use arguments::{Arguments, Command};
use scanna::{ExportFormat, ImportBatch, Page, ProfileStore, ScanProfile, scanner};
use std::path::{Path, PathBuf};

// Losing a diagnostic pipe must never interrupt a transfer, recovery or the original exit code.
pub(crate) fn diagnostic(message: impl std::fmt::Display) {
    use std::io::Write;
    let _ = writeln!(std::io::stderr().lock(), "{message}");
}

impl Arguments {
    pub(crate) fn requests_desktop(&self) -> bool {
        !self.headless && self.command.is_none() && self.export.is_none()
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    pub(crate) fn scanner_timeouts(&self) -> (scanna::DriverTimeouts, std::time::Duration) {
        use std::time::Duration;
        let direct = scanna::DriverTimeouts {
            query: Duration::from_secs(self.driver_query_seconds),
            idle: Duration::from_secs(self.driver_idle_seconds),
        };
        let isolated = self
            .sane_idle_seconds
            .map(Duration::from_secs)
            .unwrap_or(direct.idle);
        (direct, isolated)
    }

    pub(crate) fn configure_scanner(&self) -> Result<()> {
        if let Some(path) = &self.airscan_trust {
            scanna::Scanner::set_airscan_trust(path)?;
        }
        #[cfg(windows)]
        if let Some(path) = &self.sane_library {
            scanna::Scanner::set_sane_library(path)?;
        }
        Ok(())
    }
}

pub(crate) fn run(args: Arguments) -> Result<()> {
    if matches!(
        args.command,
        Some(Command::Devices { .. } | Command::Scan(_) | Command::Maintenance { .. })
    ) {
        args.configure_scanner()?;
    }
    let config = args.config.as_deref();
    match args.command {
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        Some(Command::SaneWorker) => {
            args.configure_scanner()?;
            scanna::SaneWorker::serve()?;
            Ok(())
        }
        Some(Command::ModelWorker) => {
            scanna::ModelWorker::serve(std::io::stdin().lock(), std::io::stdout().lock())?;
            Ok(())
        }
        Some(Command::OcrLanguages) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&scanna::SystemOcr::discover()?)?
            );
            Ok(())
        }
        Some(Command::OcrModel { action }) => {
            use arguments::PackAction;
            let directory = scanna::OcrPack::directory_for(&profile_path(config)?);
            let pack = match action {
                PackAction::Status => scanna::OcrPack::open(&directory)?,
                PackAction::Install {
                    detection,
                    recognition,
                } => scanna::OcrPack::install(&directory, &detection, &recognition)?,
            };
            println!("{}", serde_json::to_string_pretty(&pack)?);
            Ok(())
        }
        Some(Command::Package {
            output,
            companion,
            publisher,
        }) => package::write(&output, companion.as_deref(), publisher.as_deref()),
        Some(Command::ColorProfile { input }) => {
            let profile = scanna::ColorProfile::load(&input)?;
            println!("{}", serde_json::to_string_pretty(&profile)?);
            Ok(())
        }
        Some(Command::Plugin(ref request)) => request.run(config, args.configure_scanner()),
        Some(Command::Config { init, .. }) => {
            let path = profile_path(config)?;
            if init {
                ProfileStore::default().create(&path)?;
            }
            let store = ProfileStore::load(&path)?;
            diagnostic(path.display());
            println!("{}", serde_json::to_string_pretty(&store)?);
            Ok(())
        }
        None => {
            let path = args
                .export
                .context("Headless mode requires a command or --export with input images")?;
            let target = output::preflight(&path, args.no_clobber, args.keep_both)?;
            let saved = export_images(args.images, &target)?;
            if args.keep_both {
                println!("{}", saved.display());
            }
            Ok(())
        }
        Some(Command::Printers { status }) => {
            for queue in scanna::printer::queues()? {
                let name = &queue.printer.name;
                let preference = if queue.printer.is_default {
                    "\tdefault"
                } else {
                    ""
                };
                if status {
                    let jobs = queue.jobs.map_or_else(|| "-".to_owned(), |n| n.to_string());
                    println!("{name}\t{}\t{jobs}{preference}", queue.state.label());
                } else {
                    println!("{name}{preference}");
                }
            }
            Ok(())
        }
        Some(Command::Devices { network, airscan }) => {
            let local = match &airscan {
                Some(endpoint) => Ok(vec![scanna::Scanner::airscan(endpoint)?]),
                None => scanner::discover(),
            };
            let mut devices = match local {
                Ok(devices) => devices,
                Err(error) if network => {
                    diagnostic(format_args!("Native discovery: {error}"));
                    Vec::new()
                }
                Err(error) => return Err(error.into()),
            };
            if network {
                devices.extend(scanner::discover_airscan(std::time::Duration::from_secs(
                    3,
                ))?);
            }
            for device in devices {
                println!("{}\t{}", device.id, device.label);
                match scanner::sources(&device) {
                    Ok(sources) => {
                        for source in sources {
                            println!("{}", devices::describe(&source));
                        }
                    }
                    Err(error) if airscan.is_some() => return Err(error.into()),
                    Err(error) => diagnostic(format_args!("  {error}")),
                }
            }
            Ok(())
        }
        Some(Command::Profiles { show }) => {
            let profiles = ProfileStore::load(&profile_path(config)?)?;
            if let Some(name) = show {
                println!(
                    "{}",
                    serde_json::to_string_pretty(
                        profiles
                            .profiles
                            .get(&name)
                            .context("Unknown scan profile")?
                    )?
                );
            } else {
                for name in profiles.profiles.keys() {
                    println!("{name}");
                }
            }
            Ok(())
        }
        Some(Command::Maintenance { device, action }) => {
            let scanner = if device == "sample" {
                scanna::Scanner::sample()
            } else {
                scanna::Scanner {
                    id: device.clone(),
                    label: device,
                }
            };
            if let Some(action) = action {
                let operation = match action.as_str() {
                    "calibrate" => scanna::Maintenance::Calibrate,
                    "focus" => scanna::Maintenance::Focus,
                    _ => bail!("Unknown maintenance action"),
                };
                scanner.perform(operation)?;
                println!("Completed {} on {}", operation.label(), scanner.label);
            } else {
                for available in scanner.maintenance()? {
                    println!("{}", available.label().to_lowercase());
                }
            }
            Ok(())
        }
        Some(Command::Models {
            service,
            port,
            load,
        }) => {
            let server = service.server(port);
            if let Some(identifier) = load {
                server.load(&identifier)?;
            }
            println!("{}", serde_json::to_string_pretty(&server.models()?)?);
            Ok(())
        }
        Some(Command::ConfigPath) => {
            println!("{}", profile_path(config)?.display());
            Ok(())
        }
        Some(Command::Groups { images }) => {
            let mut names = Vec::new();
            for path in images {
                let _ = ImportBatch::visit_path(&path, |page| {
                    names.push(page.group().map(str::to_owned));
                    std::ops::ControlFlow::<()>::Continue(())
                })
                .with_context(|| path.display().to_string())?;
            }
            println!("{}", serde_json::to_string(&names)?);
            Ok(())
        }
        Some(Command::Histogram(args)) => histogram::write(args),
        Some(Command::Read(arguments::ReadArgs {
            images,
            input_group,
            page_group,
            group_like,
            select_group,
            select_pages,
            select_side,
            rotate_selected_backs,
            page_rotate,
            skip_blank_backs,
            skip_selected_blank_backs,
            region,
            book_spread,
            page_region,
            rotate_backs,
            rotate,
            detection,
            recognition,
            engine,
            tesseract,
            lang,
            review,
            json,
        })) => {
            let mut pages = import_views(
                images,
                rotate_backs,
                rotate_selected_backs,
                &page_rotate,
                &page_region,
            )?;
            let skipped = blank_backs::BlankBacks::identify(
                &mut pages,
                skip_blank_backs,
                skip_selected_blank_backs,
            )?;
            arguments::assign_input_groups(&mut pages, &input_group, &page_group, &group_like)?;
            select_views(&mut pages, select_pages, select_side, select_group)?;
            skipped.remove(&mut pages)?;
            let profile = ScanProfile {
                regions: if book_spread {
                    Page::BOOK_SPREAD.to_vec()
                } else {
                    region
                },
                ..Default::default()
            };
            let mut views = profile.frame_batch(&pages)?;
            for page in &mut views {
                rotate.apply(page);
            }
            let engine = match (detection, recognition) {
                (Some(d), Some(r)) => scanna::LocalOcr::from_files(&d, &r)?,
                _ => {
                    let mut settings = scanna::Recognition::default();
                    arguments::configure_ocr(
                        &mut settings,
                        engine,
                        lang.as_deref(),
                        tesseract.as_deref(),
                        config,
                    )?;
                    settings.engine()?
                }
            };
            if review {
                return review::write(&engine, &views);
            }
            for result in engine.read_views(&views) {
                let layer = result?;
                if json {
                    println!("{}", serde_json::to_string(&layer)?);
                } else {
                    println!("{}", layer.text());
                }
            }
            Ok(())
        }
        Some(Command::Onnx(arguments::OnnxArgs {
            image,
            region,
            rotate,
            model,
            layout,
            normalization,
            input_name,
            output_name,
            width,
            height,
            limit,
        })) => {
            use scanna::inference::{ImageInput, ImageModel, Layout, Normalization};
            let options = ImageInput {
                layout: match layout.as_str() {
                    "nchw" => Layout::ChannelsFirst,
                    "nhwc" => Layout::ChannelsLast,
                    _ => Layout::Auto,
                },
                normalization: match normalization.as_str() {
                    "minus-one-to-one" => Normalization::Signed,
                    "raw" => Normalization::Raw,
                    "imagenet" => Normalization::ImageNet,
                    _ => Normalization::Unit,
                },
                input_name,
                output_name,
                size: width.zip(height).map(|(w, h)| [w, h]),
            };
            let mut pages = import(vec![image])?;
            let [page] = pages.as_mut_slice() else {
                bail!("Choose a single page for image analysis");
            };
            if let Some(bounds) = region {
                page.set_areas(&[bounds], scanna::AreaIndex::default())?;
            }
            rotate.apply(page);
            let result = ImageModel::analyze_file(&model, page, &options, limit)?;
            println!("{}", serde_json::to_string(&result)?);
            Ok(())
        }
        Some(Command::Convert(arguments::ConvertArgs {
            images,
            page_region,
            ocr_edits,
            input_group,
            page_group,
            group_like,
            select_group,
            select_pages,
            select_side,
            rotate_selected_backs,
            page_rotate,
            skip_selected_blank_backs,
            move_pages,
            move_to,
            mut options,
        })) => {
            let mut profile = options.profile(false, config)?;
            options.prepare_output()?;
            if options.skip_blank_backs || skip_selected_blank_backs.is_some() {
                blank_backs::check_cleanup(&profile)?;
            }
            let mut pages = import_views(
                images,
                options.rotate_backs,
                rotate_selected_backs,
                &page_rotate,
                &page_region,
            )?;
            let skipped = blank_backs::BlankBacks::identify(
                &mut pages,
                options.skip_blank_backs,
                skip_selected_blank_backs,
            )?;
            if !page_group.is_empty() || !group_like.is_empty() {
                if options.source_groups.as_deref() == Some("clear") {
                    bail!("Choose either --source-groups clear or individual page groups");
                }
                // A saved scan group must not overwrite edits to individual inputs.
                profile.set_capture_group(scanna::CaptureGroup::FromSource);
            }
            profile.batch.per_group |= !input_group.is_empty();
            arguments::assign_input_groups(&mut pages, &input_group, &page_group, &group_like)?;
            select_views(&mut pages, select_pages, select_side, select_group)?;
            if let (Some(selection), Some(movement)) = (move_pages, move_to) {
                selection.reorder(&mut pages, movement)?;
            }
            skipped.remove(&mut pages)?;
            let password = options.password(&profile)?;
            let pages = profile.process(pages)?;
            options.save(
                pages,
                &profile,
                password.as_ref().map(|p| p.as_str()),
                None,
                None,
                ocr_edits.as_deref(),
            )
        }
        Some(Command::Scan(arguments::ScanArgs {
            device,
            scan_area,
            scan_width,
            scan_height,
            full_bed,
            source,
            dpi,
            color,
            series,
            batches,
            pages,
            progress,
            side_details,
            page_folder,
            page_format,
            keep_page_groups,
            repeat,
            interval,
            placement,
            mut options,
        })) => {
            if keep_page_groups
                && (page_folder.is_none() || page_format != Some(ExportFormat::Tiff))
            {
                bail!("--keep-page-groups requires --page-folder and --page-format tiff");
            }
            let edit = placement::ScanEdit::open(placement)?;
            if edit.is_some() && options.output.is_some() {
                if options.keep_both {
                    bail!("Choose a new file for insertion or replacement");
                }
                options.no_clobber = true;
            }
            let mut profile = options.profile(
                !device
                    .as_deref()
                    .is_some_and(|id| id == "sample" || id.starts_with("file:")),
                config,
            )?;
            if let Some(edit) = &edit {
                edit.check(
                    series,
                    pages,
                    options.output.is_some() && !profile.format.is_multipage(),
                )?;
            }
            if let Some(seconds) = interval {
                profile.interval_seconds = seconds;
            }
            options.check_scan_destination(&profile)?;
            options.prepare_output()?;
            let password = options.password(&profile)?;
            if full_bed && let Some(request) = &mut profile.request {
                request.area = None;
            }
            let copies = page_folder
                .as_deref()
                .map(|directory| -> Result<_> {
                    let copies = scanna::PageCopies::new(
                        directory,
                        page_format.unwrap_or(ExportFormat::Png),
                    )?
                    .with_rotation(options.adjustments.rotate)
                    .with_tiff_groups(keep_page_groups)?;
                    copies.check_directory().with_context(|| {
                        format!("Choose an existing page folder at {}", directory.display())
                    })?;
                    Ok(copies)
                })
                .transpose()?;
            let job = capture::Capture {
                copies,
                area: scan_area,
                lengths: [scan_width, scan_height],
                page_limit: pages,
                back: back_side(options.rotate_backs),
                skip_blank_backs: options.skip_blank_backs,
                progress: (progress || side_details)
                    .then(|| capture::Progress::start(side_details))
                    .transpose()?,
                group_controls: keep_page_groups
                    || (options.groups.is_empty()
                        && options.print_to.is_none()
                        && (options.keep_tiff_groups
                            || (profile.batch.per_group && options.output.is_none()))),
                device,
                source,
                dpi,
                color,
                series,
                batches: if repeat { Some(0) } else { batches },
            };
            let (pages, completion) = job.run(&mut profile, edit.as_ref(), |pages, profile| {
                options.save(
                    pages,
                    profile,
                    password.as_ref().map(|p| p.as_str()),
                    Some(&capture::Completion::Complete),
                    edit.as_ref(),
                    None,
                )
            })?;
            if job.batches.is_some() && pages.is_empty() {
                return match completion {
                    capture::Completion::Failed(error) => Err(error),
                    _ => Ok(()),
                };
            }
            if pages.is_empty()
                && let capture::Completion::Failed(error) = completion
            {
                return Err(error);
            }
            if matches!(completion, capture::Completion::Failed(_)) {
                // Incomplete documents must stay local until the operator reviews them.
                profile.export.after_save = None;
                profile.naming_model = None;
            }
            let count = pages.len();
            let saved = options.save(
                pages,
                &profile,
                password.as_ref().map(|p| p.as_str()),
                Some(&completion),
                edit.as_ref(),
                None,
            );
            if let capture::Completion::Failed(error) = completion {
                let message = match saved {
                    Ok(()) => format!(
                        "Scan incomplete. Recovered {count} {}",
                        if count == 1 { "page" } else { "pages" }
                    ),
                    Err(failure) => format!("Scan incomplete. {failure:#}"),
                };
                return Err(error.context(message));
            }
            saved
        }
    }
}

fn profile_path(path: Option<&Path>) -> Result<PathBuf> {
    Ok(path
        .map(Path::to_owned)
        .map_or_else(ProfileStore::path, Ok)?)
}

fn import(images: Vec<PathBuf>) -> Result<Vec<Page>> {
    let batch = ImportBatch::from_paths(images);
    if !batch.failures.is_empty() {
        bail!(
            "{}",
            batch
                .failures
                .iter()
                .map(|(path, e)| format!("{}: {e}", path.display()))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
    Ok(batch.pages)
}

fn select_views(
    pages: &mut Vec<Page>,
    selection: Option<scanna::PageSelection>,
    side: Option<scanna::SheetSide>,
    select_group: Option<String>,
) -> Result<()> {
    if selection.is_some() || side.is_some() {
        let mut selection = match selection {
            Some(choice) => choice,
            None => scanna::PageSelection::all(pages)?,
        };
        if let Some(side) = side {
            selection.record_sides(pages)?;
            selection = selection
                .for_side(pages, side)?
                .context("No matching sides in this selection")?;
        }
        selection.retain(pages)?;
    }
    if let Some(name) = select_group {
        scanna::PageSelection::for_group(pages, &name)
            .context("No input page in the selection belongs to this group")?
            .retain(pages)?;
    }
    Ok(())
}

fn import_views(
    images: Vec<PathBuf>,
    rotate_backs: bool,
    selection: Option<scanna::PageSelection>,
    rotations: &[arguments::PageRotation],
    regions: &[arguments::PageRegion],
) -> Result<Vec<Page>> {
    let mut pages = import(images)?;
    if let Some(pairs) = selection {
        pairs.rotate_paired_backs(&mut pages)?;
    } else if rotate_backs {
        scanna::DuplexBack::Rotate180.apply(&mut pages);
    }
    arguments::PageRotation::apply(rotations, &mut pages)?;
    arguments::PageRegion::apply(regions, &mut pages)?;
    Ok(pages)
}

fn export_images(images: Vec<PathBuf>, target: &scanna::ExportTarget) -> Result<PathBuf> {
    ExportFormat::from_path(target.path())?
        .write_to(&import(images)?, target, &Default::default(), None)
        .with_context(|| target.path().display().to_string())
}

impl Options {
    fn profile(&self, active: bool, config: Option<&Path>) -> Result<ScanProfile> {
        let mut profile = if self.profile.is_some() || active {
            let store = ProfileStore::load(&profile_path(config)?)?;
            match self.profile.as_ref().or(store.active.as_ref()) {
                Some(name) => store
                    .profiles
                    .get(name)
                    .with_context(|| format!("Unknown profile {name}"))?
                    .clone(),
                None => ScanProfile::default(),
            }
        } else {
            ScanProfile::default()
        };
        arguments::configure_ocr(
            &mut profile.export.recognition,
            self.ocr_engine,
            self.ocr_lang.as_deref(),
            self.tesseract.as_deref(),
            config,
        )?;
        if let Some(value) = self.quality {
            profile.export.jpeg_quality = value.level;
        }
        if let Some(value) = self.jxl_quality.or(self.quality) {
            profile.export.jpeg_xl_quality = value.level;
        }
        if self.no_after_save {
            profile.export.after_save = None;
        } else if let Some(program) = &self.after_save {
            if !program.is_absolute() || !program.is_file() {
                bail!("Choose an absolute path to a trusted post-save program");
            }
            profile.export.after_save = Some(program.clone());
        }
        self.corrections.configure(&mut profile.cleanup)?;
        if let Some(paper) = self.paper {
            profile.paper = paper;
        }
        if let Some(group) = &self.group {
            profile.group.clone_from(group);
        } else if let Some(mode) = &self.source_groups {
            profile.set_capture_group(if mode == "keep" {
                scanna::CaptureGroup::FromSource
            } else {
                scanna::CaptureGroup::Ungrouped
            });
        }
        if self.book_spread {
            profile.regions = Page::BOOK_SPREAD.to_vec();
        } else if !self.region.is_empty() {
            profile.regions.clone_from(&self.region);
        }
        self.adjustments.configure(&mut profile.cleanup);
        if let Some(path) = &self.output {
            let format = ExportFormat::from_path(path)?;
            if self.print_preview && format != ExportFormat::Pdf {
                bail!("Choose a new PDF for the print preview");
            }
            if !(format == ExportFormat::Pdf && profile.format == ExportFormat::SearchablePdf) {
                profile.format = format;
            }
        }
        if let Some(format) = &self.format {
            profile.format = ExportFormat::from_path(Path::new(&format!("scan.{format}")))?;
        }
        if let Some(folder) = &self.folder {
            profile.output.directory.clone_from(folder);
        }
        if let Some(template) = &self.name {
            profile.output.template.clone_from(template);
        }
        self.model.configure(&mut profile, self.name.is_some());
        profile
            .output
            .validate_template()
            .context("Invalid filename template")?;
        if !self.groups.is_empty()
            && self.folder.is_none()
            && !(self.output.is_some() && self.keep_tiff_groups)
        {
            bail!("--groups requires --folder or a TIFF file with --keep-tiff-groups");
        }
        if self.split_by_group || (!self.groups.is_empty() && self.folder.is_some()) {
            profile.batch.per_group = true;
        }
        if let Some(max) = self.max_pages {
            profile.batch.max_pages = max;
        }
        if let Some(grid) = self.contact_sheet {
            profile.batch.contact_sheet = grid.0;
        }
        for ext in &self.also {
            profile
                .batch
                .copies
                .push(ExportFormat::from_path(Path::new(&format!("scan.{ext}")))?);
        }
        let writes_tiff = profile.format == ExportFormat::Tiff
            || (self.output.is_none() && profile.batch.copies.contains(&ExportFormat::Tiff));
        if self.keep_tiff_groups && (self.print_to.is_some() || self.print_preview || !writes_tiff)
        {
            bail!("--keep-tiff-groups requires TIFF output or a TIFF copy");
        }
        if self.ocr {
            if !matches!(
                profile.format,
                ExportFormat::Pdf | ExportFormat::SearchablePdf
            ) {
                bail!("--ocr requires PDF output");
            }
            profile.format = ExportFormat::SearchablePdf;
        }
        if self.output.is_none()
            && self.folder.is_none()
            && profile.output.directory.as_os_str().is_empty()
            && self.print_to.is_none()
        {
            bail!("Choose --output, --folder, --print-to or a profile with an output folder");
        }
        if self.print_preview {
            // Keep early stops and recovery on the same image-only path as a complete preview.
            profile.format = ExportFormat::Pdf;
            profile.export.after_save = None;
            profile.export.jpeg_quality = None;
            profile.export.jpeg_xl_quality = None;
            profile.naming_model = None;
            profile.batch.copies.clear();
        }
        if let Some(name) = &self.print_to {
            // Validate before feeding any paper. Submission rechecks for removed queues.
            let queue = scanna::printer::queues()?
                .into_iter()
                .find(|queue| &queue.printer.name == name)
                .context("Unknown printer. Run scanna printers to list available queues.")?;
            if queue.state.rejects_jobs() {
                bail!("The selected printer is not accepting jobs. Run scanna printers --status.");
            }
            if queue.state.delayed() {
                diagnostic(format_args!(
                    "{} requires attention ({}). The job may wait in the queue.",
                    name,
                    queue.state.label()
                ));
            }
            profile.format = ExportFormat::Pdf;
            profile.batch.copies.clear();
        }
        if !profile.valid() {
            bail!("Invalid capture or output settings");
        }
        Ok(profile)
    }

    fn save(
        &self,
        mut pages: Vec<Page>,
        profile: &ScanProfile,
        password: Option<&str>,
        capture: Option<&capture::Completion>,
        edit: Option<&placement::ScanEdit>,
        corrections: Option<&Path>,
    ) -> Result<()> {
        if pages.is_empty() {
            bail!("No pages remain after processing");
        }
        for page in &mut pages {
            self.adjustments.rotate.apply(page);
        }
        if let Some(path) = corrections {
            review::apply(path, self.output.as_deref(), profile, &mut pages)?;
        }
        // Only newly scanned pages receive the acquisition rotation.
        if let Some(edit) = edit
            && !matches!(capture, Some(capture::Completion::Failed(_)))
        {
            pages = edit.assemble(&pages).map_err(|error| {
                if self.print_to.is_some() {
                    print::retain(error, &pages)
                } else {
                    self.recover_scan(error, &pages, profile, password)
                }
            })?;
        }
        if let Some(printer) = &self.print_to {
            return self.print(printer, pages, capture);
        }
        let result = self.save_files(&mut pages, profile, password, capture);
        if capture.is_some() {
            result.map_err(|error| self.recover_file_error(error, &pages, profile, password))
        } else {
            result
        }
    }
}

fn back_side(rotate: bool) -> scanna::DuplexBack {
    if rotate {
        scanna::DuplexBack::Rotate180
    } else {
        scanna::DuplexBack::AsScanned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, RgbImage};

    #[test]
    fn headless_export_writes_the_requested_image() {
        let directory = tempfile::tempdir().unwrap();
        let input = directory.path().join("source.png");
        RgbImage::from_pixel(5, 3, image::Rgb([17, 35, 91]))
            .save(&input)
            .unwrap();
        let output = directory.path().join("result.PNG");
        let target = scanna::ExportTarget::review(&output).unwrap();
        assert_eq!(export_images(vec![input], &target).unwrap(), output);
        let saved = image::open(output).unwrap().to_rgb8();
        assert_eq!(saved.dimensions(), (5, 3));
        assert_eq!(saved.get_pixel(4, 2).0, [17, 35, 91]);
    }

    #[test]
    fn one_missing_input_leaves_existing_destination_untouched() {
        let directory = tempfile::tempdir().unwrap();
        let image = directory.path().join("page.png");
        DynamicImage::ImageRgb8(RgbImage::new(4, 3))
            .save(&image)
            .unwrap();
        let output = directory.path().join("result.pdf");
        std::fs::write(&output, b"existing file").unwrap();
        let target = scanna::ExportTarget::review(&output).unwrap();
        assert!(export_images(vec![image, directory.path().join("missing.png")], &target).is_err());
        assert_eq!(std::fs::read(&output).unwrap(), b"existing file");
    }
}
