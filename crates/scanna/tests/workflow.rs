use image::{DynamicImage, Rgb, RgbImage};
use scanna::{
    Cleanup, Document, ExportFormat, ImportBatch, OutputPlan, Page, ProfileStore, ScanProfile,
    ScanSeries, Scanner, Source, Tone,
};

fn sheet() -> Page {
    Page::from_image(
        DynamicImage::ImageRgb8(RgbImage::from_fn(160, 80, |x, y| {
            Rgb([x as u8, y as u8, 120])
        })),
        "sheet".into(),
    )
    .unwrap()
}

#[test]
fn profiles_round_trip_and_a_bad_frame_cannot_replace_the_file() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("profiles.json");
    let mut store = ProfileStore::load(&path).unwrap();
    let profile = ScanProfile {
        group: "Receipts".into(),
        regions: vec![[0., 0., 0.5, 1.]],
        ..Default::default()
    };
    store.profiles.insert("Receipts".into(), profile.clone());
    store.active = Some("Receipts".into());
    store.save(&path).unwrap();
    assert_eq!(ProfileStore::load(&path).unwrap(), store);
    store.profiles.get_mut("Receipts").unwrap().regions[0][2] = 0.;
    assert!(store.save(&path).is_err());
    assert_eq!(
        ProfileStore::load(&path).unwrap().profiles["Receipts"],
        profile
    );
}

#[test]
fn saving_a_stale_profile_list_preserves_the_other_edit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profiles.json");
    let empty = ProfileStore::load(&path).unwrap();
    let mut first = empty.clone();
    first.profiles.insert("Book".into(), ScanProfile::default());
    first.save_if_unchanged(&path, &empty).unwrap();
    let mut second = first.clone();
    second.active = Some("Book".into());
    second.save_if_unchanged(&path, &first).unwrap();
    assert!(matches!(
        empty.save_if_unchanged(&path, &first),
        Err(scanna::ProfileError::Changed)
    ));
    assert_eq!(ProfileStore::load(&path).unwrap(), second);
}

#[test]
fn series_freezes_two_regions_and_counts_logical_pages() {
    let device = Scanner {
        id: "a".into(),
        label: "scanner".into(),
    };
    let mut source = Source {
        id: "flat".into(),
        label: "Glass".into(),
        feeder: false,
        duplex: false,
        resolution: None,
        color: None,
        brightness: None,
        contrast: None,
    };
    let mut profile = ScanProfile {
        request: source.request(&device, source.defaults(), false),
        regions: vec![[0.5, 0., 1., 1.], [0., 0., 0.5, 1.]],
        group: "Book".into(),
        ..Default::default()
    };
    let mut series = ScanSeries::begin(&source, profile.clone()).unwrap();
    profile.regions.clear();
    let mut document = Document::default();
    for _ in 0..2 {
        let pages = series.profile().process(vec![sheet()]).unwrap();
        series.record(pages.len());
        document.append(pages);
    }
    assert_eq!(series.completed(), 4);
    assert_eq!(document.pages()[0].dimensions(), [80, 80]);
    assert_eq!(
        document.pages()[0]
            .render()
            .unwrap()
            .to_rgb8()
            .get_pixel(0, 0)[0],
        80
    );
    assert_eq!(
        document.pages()[1]
            .render()
            .unwrap()
            .to_rgb8()
            .get_pixel(0, 0)[0],
        0
    );
    document.assign_group(&[0, 2], "Back");
    document.reorder(0, 3);
    assert_eq!(document.groups(), ["Book", "Back"]);
    assert_eq!(document.collect_pages(Some("Back")).len(), 2);
    assert_eq!(document.selection(), Some(3));
    source.feeder = true;
    assert!(ScanSeries::begin(&source, profile).is_none());
    assert!(source.request(&device, source.defaults(), true).is_none());
}

#[test]
fn automatic_output_preserves_names_and_cannot_escape_the_chosen_folder() {
    let dir = tempfile::tempdir().unwrap();
    let plan = OutputPlan {
        directory: dir.path().to_owned(),
        template: "{title}".into(),
        automatic: true,
    };
    let files = plan
        .save(&[sheet(), sheet()], ExportFormat::Png, "../x")
        .unwrap();
    assert_eq!(files.len(), 2);
    assert_ne!(files[0], files[1]);
    assert!(files.iter().all(|p| p.parent() == Some(dir.path())));
    let extra = plan.save(&[sheet()], ExportFormat::Png, "../x").unwrap();
    assert!(!files.contains(&extra[0]));
    assert_eq!(ImportBatch::from_paths(files).pages.len(), 2);
}

#[test]
fn processing_trims_white_space_and_skips_blanks_only_when_requested() {
    let mut pixels = RgbImage::from_pixel(120, 80, Rgb([255; 3]));
    let blank = Page::from_image(DynamicImage::ImageRgb8(pixels.clone()), "blank".into()).unwrap();
    let cleanup = Cleanup {
        skip_blank: true,
        trim: true,
        tone: Tone::Document,
        mirror: true,
        ..Default::default()
    };
    assert!(cleanup.apply(&blank).unwrap().is_none());
    assert!(Cleanup::default().apply(&blank).unwrap().is_some());
    for x in 20..50 {
        for y in 10..25 {
            pixels.put_pixel(x, y, Rgb([0; 3]));
        }
    }
    let original = Page::from_image(DynamicImage::ImageRgb8(pixels), "text".into()).unwrap();
    let changed = cleanup.apply(&original).unwrap().unwrap();
    assert_eq!(changed.dimensions(), [38, 23]);
    assert_eq!(original.dimensions(), [120, 80]);
    assert_eq!(changed.render().unwrap().to_luma8().get_pixel(4, 4)[0], 0);
}

#[test]
fn every_single_image_encoder_reopens() {
    let dir = tempfile::tempdir().unwrap();
    for format in ExportFormat::ALL.into_iter().filter(|f| !f.is_multipage()) {
        let path = dir.path().join(format!("image.{}", format.extension()));
        format.write(&[sheet()], &path).unwrap();
        assert_eq!(ExportFormat::from_path(&path).unwrap(), format);
        let batch = ImportBatch::from_paths(vec![path]);
        assert!(batch.failures.is_empty(), "{:?}", batch.failures);
        assert_eq!(batch.pages[0].dimensions(), [160, 80]);
    }
}

#[test]
fn clipped_unicode_titles_keep_a_unique_counter() {
    let dir = tempfile::tempdir().unwrap();
    let plan = OutputPlan {
        directory: dir.path().to_owned(),
        template: "{title} {counter}".into(),
        automatic: true,
    };
    let title = "東京 🗂".repeat(90);
    let a = plan.stem(&[], &title, 1);
    let b = plan.stem(&[], &title, 2);
    assert_ne!(a, b);
    let paths = plan
        .save(&[sheet(), sheet()], ExportFormat::Png, &title)
        .unwrap();
    assert_eq!(paths[0], dir.path().join(format!("{a}.png")));
    assert_eq!(paths[1], dir.path().join(format!("{b}.png")));
}

#[test]
fn grouped_output_preserves_order_caps_document_size_and_emits_companions() {
    let dir = tempfile::tempdir().unwrap();
    let mut profile = ScanProfile::default();
    profile.output.directory = dir.path().to_owned();
    profile.output.template = "{profile}/{group}/Part {counter:02}".into();
    profile.batch.per_group = true;
    profile.batch.max_pages = 2;
    profile.batch.copies = vec![ExportFormat::Png, ExportFormat::Png];
    let mut pages = vec![sheet(), sheet(), sheet(), sheet()];
    for (page, name) in pages.iter_mut().zip(["A", "B", "A", "A"]) {
        page.set_group(name);
    }
    let paths = profile.save_batch(&pages, "Project").unwrap();
    assert_eq!(paths.len(), 7);
    assert!(paths[0].ends_with("Project/A/Part 01.pdf"));
    assert!(paths[1].ends_with("Project/A/Part 02.pdf"));
    assert!(paths[5].ends_with("Project/B/Part 01.pdf"));
    assert_eq!(
        lopdf::Document::load(&paths[0]).unwrap().get_pages().len(),
        2
    );
    assert_eq!(
        lopdf::Document::load(&paths[1]).unwrap().get_pages().len(),
        1
    );
}

#[test]
fn recovery_keeps_capture_order_and_skips_automatic_filing() {
    let dir = tempfile::tempdir().unwrap();
    let mut profile = ScanProfile::default();
    profile.output.directory = dir.path().to_owned();
    profile.output.template = "{group}/{title}".into();
    profile.format = ExportFormat::Tiff;
    profile.batch.per_group = true;
    profile.batch.max_pages = 2;
    profile.batch.copies = vec![ExportFormat::Png];
    profile.export.after_save = Some(dir.path().join("unavailable-handler.exe"));
    let mut pages = [sheet(), sheet(), sheet()];
    pages[1].rotate(true);
    for (page, name) in pages.iter_mut().zip(["A", "B", "A"]) {
        page.set_group(name);
    }
    assert!(
        profile
            .recover_ungrouped(&pages, Some("protected"))
            .is_err()
    );
    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
    let paths = profile.recover_ungrouped(&pages, None).unwrap();
    assert_eq!(paths.len(), 2);
    assert_eq!(dir.path().read_dir().unwrap().count(), 2);
    assert!(paths[0].ends_with("Recovered 0001.tiff"));
    assert!(paths[1].ends_with("Recovered 0002.tiff"));
    let decoded = ImportBatch::from_paths(paths);
    assert!(decoded.failures.is_empty());
    assert_eq!(
        decoded
            .pages
            .iter()
            .map(Page::dimensions)
            .collect::<Vec<_>>(),
        [[160, 80], [80, 160], [160, 80]]
    );
    assert_eq!(pages[1].group(), Some("B"));
}

#[test]
fn filename_diagnostics_distinguish_fields_and_preserve_the_output_policy() {
    use scanna::TemplateError;
    use std::error::Error;

    let mut plan = OutputPlan {
        automatic: true,
        ..Default::default()
    };
    assert!(plan.needs_directory());
    assert!(plan.validate_template().is_ok());
    assert!(!plan.valid());
    let issue = |template: &str| {
        let output = OutputPlan {
            template: template.to_owned(),
            ..Default::default()
        };
        assert!(!output.valid(), "{template}");
        output.validate_template().unwrap_err()
    };
    assert!(matches!(issue(""), TemplateError::Empty));
    assert!(matches!(
        issue("Études//Page"),
        TemplateError::MissingName { part: 2 }
    ));
    assert!(matches!(
        issue("../Page"),
        TemplateError::DotsOrSpaces { part: 1 }
    ));
    assert!(matches!(
        issue("été/x:y"),
        TemplateError::Character {
            part: 2,
            character: ':'
        }
    ));
    assert!(matches!(
        issue("x?"),
        TemplateError::Character {
            part: 1,
            character: '?'
        }
    ));
    assert!(matches!(issue("x}"), TemplateError::UnexpectedClose));
    assert!(matches!(issue("{group"), TemplateError::MissingClose));
    assert!(matches!(
        issue("{date:%Y/%m}"),
        TemplateError::SeparatorInField
    ));
    assert!(matches!(issue("{date:{year}}"), TemplateError::NestedField));
    assert!(matches!(issue("{}"), TemplateError::EmptyField));
    assert!(
        matches!(issue("Été/{groups}"), TemplateError::UnknownField { field } if field == "groups")
    );
    assert!(matches!(
        issue("{counter:13}"),
        TemplateError::CounterWidth { width: 13 }
    ));
    assert!(matches!(
        issue("{time:Hours}"),
        TemplateError::MissingDirective { .. }
    ));
    let counter = issue("{counter:counter:03}");
    assert!(matches!(counter, TemplateError::CounterNumber(_)));
    assert!(counter.source().is_some());
    let date = issue("{date:%}");
    assert!(matches!(date, TemplateError::DateSyntax { .. }));
    assert!(date.source().is_some());

    let folder = tempfile::tempdir().unwrap();
    plan.directory = folder.path().to_owned();
    assert!(!plan.needs_directory());
    for template in ["{counter:1}", "{counter:012}", "{doc_date:%D}/{time:%H:%M}"] {
        plan.template = template.into();
        plan.validate_template().unwrap();
        assert!(plan.can_save());
    }
    let profile = ScanProfile {
        output: plan,
        ..Default::default()
    };
    let relative = profile.preview_path([], "Été").unwrap();
    assert_eq!(relative.components().count(), 2);
    assert!(!relative.to_string_lossy().contains(':'));
    assert!(folder.path().read_dir().unwrap().next().is_none());
}

#[test]
fn scanned_text_cannot_supply_extra_template_components() {
    let dir = tempfile::tempdir().unwrap();
    let mut plan = OutputPlan {
        directory: dir.path().to_owned(),
        ..Default::default()
    };
    for invalid in [
        "/absolute",
        "../x",
        "x//file",
        "x/{unknown}",
        "{date:}",
        "{time:broken}",
        "{datetime:%}",
        "{sender:%F}",
        "{doc_date:%d/%m/%Y}",
        "{doc_date:../../%d}",
        "{datetime:{counter}%Y}",
        "{counter:0}",
        "C:/file",
        "{sender",
    ] {
        plan.template = invalid.into();
        assert!(!plan.valid(), "{invalid}");
    }
    plan.template = "{type}/{doc_date} {sender}".into();
    let text = "Northwind / {counter}\nFacture\n31/02/2026 14/09/2026";
    let paths = plan.save(&[sheet()], ExportFormat::Png, text).unwrap();
    assert!(paths[0].ends_with("Invoice/2026-09-14 Northwind _ {counter}.png"));
    let suggestion = scanna::Suggestion::from_text(text);
    assert_eq!(
        suggestion.filename(),
        "2026-09-14 Northwind _ {counter} Invoice"
    );
}

#[test]
fn formatted_document_dates_keep_directive_output_inside_one_component() {
    let root = tempfile::tempdir().unwrap();
    let mut plan = OutputPlan {
        directory: root.path().to_owned(),
        template: "{doc_date:%Y}/{doc_date:%d.%m.%Y} {doc_date:%D} {counter:4}".into(),
        ..Default::default()
    };
    assert!(plan.valid() && plan.uses_document_fields());
    let paths = plan
        .save(&[sheet()], ExportFormat::Png, "Invoice 14/09/2026")
        .unwrap();
    assert!(paths[0].ends_with("2026/14.09.2026 09_14_26 0001.png"));
    plan.template = "{datetime} {date:%Y-%m-%d} {time:%H-%M-%S}".into();
    assert!(plan.valid() && !plan.uses_document_fields());
    let stem = plan.stem(&[], "", 1);
    let (datetime, parts) = stem.split_at(19);
    assert_eq!(datetime, parts.trim());
    plan.template = "{doc_date:%F} {date:%F}".into();
    let fallback = plan.stem(&[], "Impossible 30/02/2026", 1);
    let (first, last) = fallback.split_once(' ').unwrap();
    assert_eq!(first, last);
}

#[test]
fn filing_preview_predicts_the_first_group_without_writes_or_recognition() {
    let root = tempfile::tempdir().unwrap();
    let mut profile = ScanProfile::default();
    profile.output.directory = root.path().join("Output");
    profile.output.template = "{profile}/{group} {pages} {counter:02}".into();
    profile.batch.per_group = true;
    profile.batch.max_pages = 2;
    profile.format = ExportFormat::Tiff;
    let pages = ["North", "South", "North", "North"].map(|group| {
        let mut page = sheet();
        page.set_group(group);
        page
    });
    let preview = profile.preview_path(&pages, "Archive").unwrap();
    assert!(preview.ends_with("Archive/North 2 01.tiff"));
    assert!(!profile.output.directory.exists());
    let saved = profile.save_batch(&pages, "Archive").unwrap();
    assert_eq!(saved[0], profile.output.directory.join(preview));
    profile.format = ExportFormat::Png;
    assert!(
        profile
            .preview_path(&pages, "Archive")
            .unwrap()
            .ends_with("Archive/North 1 01.png")
    );
    profile.output.template = "{title}".into();
    assert_eq!(
        profile.preview_path(&pages, "Test").unwrap(),
        std::path::Path::new("Scanna.png")
    );
    assert!(pages[0].cached_text(&profile.export.recognition).is_none());
    profile.output.template = "../file".into();
    assert!(profile.preview_path(&pages, "Test").is_err());
}

#[cfg(unix)]
#[test]
fn a_linked_subfolder_does_not_redirect_exports() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("Archive")).unwrap();
    let plan = OutputPlan {
        directory: dir.path().to_owned(),
        template: "Archive/{title}".into(),
        automatic: true,
    };
    assert!(plan.save(&[sheet()], ExportFormat::Png, "scan").is_err());
    assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
fn raster_output_preserves_density_and_sixteen_bit_grayscale() {
    let dir = tempfile::tempdir().unwrap();
    let mut page = Page::from_image(
        DynamicImage::ImageLuma16(image::ImageBuffer::from_fn(160, 80, |x, y| {
            image::Luma([(x * 300 + y) as u16])
        })),
        "Gray".into(),
    )
    .unwrap();
    page.set_dpi(Some([300., 600.]));
    for format in [ExportFormat::Png, ExportFormat::Jpeg, ExportFormat::JpegXl] {
        let path = dir.path().join(format!("sample.{}", format.extension()));
        format.write(std::slice::from_ref(&page), &path).unwrap();
        let decoded =
            Page::from_encoded(&std::fs::read(path).unwrap(), "Round trip".into()).unwrap();
        if format != ExportFormat::JpegXl {
            assert_eq!(decoded.dpi().unwrap().map(f32::round), [300., 600.]);
        }
        if format != ExportFormat::Jpeg {
            assert_eq!(
                decoded.render().unwrap().to_luma16().get_pixel(125, 14)[0],
                37514
            );
        }
    }
}

#[test]
fn post_save_failure_preserves_completed_file_and_stops_before_the_next_part() {
    let dir = tempfile::tempdir().unwrap();
    let mut profile = scanna::ScanProfile::default();
    profile.output.directory = dir.path().to_owned();
    profile.output.template = "Test & Co {counter:02}".into();
    profile.export.after_save = Some(dir.path().join("missing-handler.exe"));
    profile.format = scanna::ExportFormat::Png;
    let page =
        scanna::Page::from_image(image::DynamicImage::new_rgb8(48, 24), "Test".into()).unwrap();
    let error = profile
        .save_batch(&[page.clone(), page.clone()], "Profile")
        .unwrap_err();
    assert!(matches!(error, scanna::DocumentError::AfterSave { .. }));
    assert!(image::open(dir.path().join("Test & Co 01.png")).is_ok());
    assert!(!dir.path().join("Test & Co 02.png").exists());
    // The test runner sees the absolute filename as a filter matching no test.
    profile.export.after_save = Some(std::env::current_exe().unwrap());
    assert_eq!(
        profile.save_batch(&[page], "Test").unwrap(),
        [dir.path().join("Test & Co 02.png")]
    );
}

#[test]
fn pixel_crops_follow_a_rotated_view_and_fit_preserves_physical_size() {
    let mut page = sheet();
    page.set_dpi(Some([320., 160.]));
    page.set_crop([0.25, 0.25, 0.75, 0.75]);
    page.rotate(true);
    let view = page.cropped_pixels([10, 15, 20, 40]).unwrap();
    let expected = page.render().unwrap().crop_imm(10, 15, 20, 40);
    assert_eq!(view.render().unwrap(), expected);
    assert!(page.cropped_pixels([20, 15, 21, 40]).is_err());
    let corrected = Cleanup {
        pixel_crop: Some([10, 15, 20, 40]),
        resize: scanna::Resize {
            width: Some(10),
            height: None,
        },
        ..Default::default()
    }
    .apply(&page)
    .unwrap()
    .unwrap();
    assert_eq!(corrected.dimensions(), [10, 20]);
    assert_eq!(corrected.dpi(), Some([80., 160.]));
    assert_eq!(page.dimensions(), [40, 80]);
}

#[test]
fn contact_sheets_continue_in_group_order_and_preserve_earlier_outputs() {
    let root = tempfile::tempdir().unwrap();
    let mut profile = ScanProfile::default();
    profile.output.directory = root.path().to_owned();
    profile.output.template = "{group}/Pages {page} {counter:02}".into();
    profile.batch.per_group = true;
    profile.batch.max_pages = 1;
    profile.batch.contact_sheet = Some(scanna::ContactSheet {
        columns: 2,
        rows: 1,
    });
    let pages: Vec<_> = [("Red", 10), ("Blue", 20), ("Red", 30), ("Red", 40)]
        .into_iter()
        .map(|(group, value)| {
            let pixels = RgbImage::from_pixel(100, 60, Rgb([value, 50, 90]));
            let mut page =
                Page::from_image(DynamicImage::ImageRgb8(pixels), "Test".into()).unwrap();
            page.set_group(group);
            page
        })
        .collect();
    let results = profile.save_batch(&pages, "Test").unwrap();
    assert_eq!(results.len(), 7);
    let load = |name| image::open(root.path().join(name)).unwrap().into_rgb8();
    let first = load("Red/Pages 1 01.contact.png");
    assert_eq!(first.get_pixel(first.width() / 4, 150)[0], 10);
    assert_eq!(first.get_pixel(first.width() * 3 / 4, 150)[0], 30);
    let last = load("Red/Pages 3 02.contact.png");
    assert_eq!(last.get_pixel(last.width() / 2, 150)[0], 40);
    let other = load("Blue/Pages 1 01.contact.png");
    assert_eq!(other.get_pixel(other.width() / 2, 150)[0], 20);
    let again = profile.save_batch(&pages, "Test").unwrap();
    assert!(again.iter().all(|file| !results.contains(file)));
    assert_eq!(load("Red/Pages 1 01.contact.png"), first);
    profile.batch.contact_sheet.as_mut().unwrap().rows = 0;
    assert!(!profile.valid());
    assert!(profile.save_batch(&pages, "Test").is_err());
}

#[test]
fn an_overview_alone_requires_a_folder_but_a_feeder_limit_does_not() {
    let mut batch = scanna::BatchOptions {
        feeder_limit: 2,
        ..Default::default()
    };
    assert!(!batch.needs_folder());
    batch.contact_sheet = Some(scanna::ContactSheet::default());
    assert!(batch.needs_folder());
}

#[test]
fn a_blocked_group_reports_only_committed_files_in_write_order() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut profile = ScanProfile::default();
    profile.output.directory = root.into();
    profile.output.template = "{group}/Scan {counter:02}".into();
    profile.batch.per_group = true;
    profile.batch.max_pages = 1;
    profile.batch.copies = vec![ExportFormat::Png, ExportFormat::Png];
    profile.batch.contact_sheet = Some(scanna::ContactSheet::default());
    std::fs::create_dir(root.join("North")).unwrap();
    std::fs::write(root.join("North/Scan 01.pdf"), b"keep").unwrap();
    std::fs::write(root.join("South"), b"blocked").unwrap();
    let pages = ["North", "South", "North", "East"].map(|group| {
        let mut page = sheet();
        page.set_group(group);
        page
    });

    let failure = profile.save_batch_report(&pages, "Test", None).unwrap_err();
    assert!(matches!(
        failure.reason,
        scanna::DocumentError::InvalidDestination
    ));
    assert_eq!(failure.destination, Some(root.join("South/Scan 01.pdf")));
    assert_eq!(
        failure.committed.as_ref(),
        [
            "North/Scan 02.pdf",
            "North/Scan 03.pdf",
            "North/Scan 01.png",
            "North/Scan 02.png",
            "North/Scan 01.contact.png",
        ]
        .map(|name| root.join(name))
    );
    assert!(failure.committed.iter().all(|path| path.is_file()));
    assert_eq!(
        std::fs::read(root.join("North/Scan 01.pdf")).unwrap(),
        b"keep"
    );
    assert_eq!(std::fs::read(root.join("South")).unwrap(), b"blocked");
    assert!(!root.join("East").exists());
    assert_eq!(
        root.join("North").read_dir().unwrap().count(),
        failure.committed.len() + 1
    );
}

#[test]
fn a_failed_program_counts_the_final_file_and_never_promises_a_second() {
    let root = tempfile::tempdir().unwrap();
    let mut profile = ScanProfile::default();
    profile.output.directory = root.path().to_owned();
    profile.output.template = "Scan {counter:02}".into();
    profile.batch.max_pages = 1;
    profile.export.after_save = Some(root.path().join("missing-handler.exe"));
    let failure = profile
        .save_batch_report(&[sheet(), sheet()], "Test", None)
        .unwrap_err();
    let saved = root.path().join("Scan 01.pdf");
    assert_eq!(failure.committed.as_ref(), std::slice::from_ref(&saved));
    assert!(
        matches!(failure.reason, scanna::DocumentError::AfterSave { file, .. } if file == saved)
    );
    assert!(failure.destination.is_none());
    assert!(saved.is_file());
    assert!(!root.path().join("Scan 02.pdf").exists());
}

#[test]
fn rejected_copies_and_invalid_paths_never_appear_as_saved() {
    let folder = tempfile::tempdir().unwrap();
    let mut profile = ScanProfile::default();
    profile.output.directory = folder.path().to_owned();
    profile.batch.copies.push(ExportFormat::Png);
    let issue = profile
        .save_batch_report(&[sheet()], "", Some("fixture-password"))
        .unwrap_err();
    assert!(matches!(
        issue.reason,
        scanna::DocumentError::UnprotectedCopies
    ));
    assert!(issue.committed.is_empty() && issue.destination.is_none());
    assert!(!format!("{issue:?}").contains("fixture-password"));
    profile.output.template = "../bad".into();
    let issue = profile
        .output
        .save_report(&[sheet()], ExportFormat::Png, "")
        .unwrap_err();
    assert!(matches!(
        issue.reason,
        scanna::DocumentError::InvalidDestination
    ));
    assert!(issue.committed.is_empty() && issue.destination.is_none());
    assert_eq!(folder.path().read_dir().unwrap().count(), 0);
}
