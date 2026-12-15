mod languages;
mod page_fields;
mod removal;
mod scan_fields;
mod timeout_fields;
pub(in crate::desktop) use languages::Languages;
pub(in crate::desktop) use page_fields::{InvalidPageField, PageFields};
pub(in crate::desktop) use scan_fields::{InvalidScanField, ScanFields};
pub(in crate::desktop) use timeout_fields::TimeoutFields;

use eframe::egui;
use scanna::{ProfileStore, ScanProfile, Scanner, ScannerError};

use super::{Operation, Status, Workspace};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(in crate::desktop) enum ProfileSection {
    #[default]
    Filing,
    Quality,
    Recognition,
    Automation,
    Devices,
}

#[derive(Default)]
pub(in crate::desktop) struct Preferences {
    pub config: Option<std::path::PathBuf>,
    pub store: ProfileStore,
    discovered: Vec<Scanner>,
    pub name: String,
    pub address: String,
    pub timeouts: Option<TimeoutFields>,
    pub scan_limits: Option<ScanFields>,
    pub page_limits: Option<PageFields>,
    pub sane_page_mib: Option<String>,
    pub opening_size: Option<[f32; 2]>,
    pub visible: bool,
    pub pending: Option<ScanProfile>,
    pub read_only: bool,
    pub stale: bool,
    removed: Option<Box<removal::RemovedProfile>>,
    pub notice: Option<Result<String, String>>,
    pub section: ProfileSection,
    pub languages: Languages,
    pub maintenance: Option<(String, Vec<scanna::Maintenance>)>,
    pub models: Option<(scanna::ModelServer, Vec<scanna::ModelInfo>)>,
}

impl Preferences {
    pub(in crate::desktop) fn message(&self) -> &str {
        match &self.notice {
            Some(Ok(text) | Err(text)) => text,
            None => "",
        }
    }

    fn accept(&mut self, store: ProfileStore) {
        if self
            .deleted_name()
            .is_some_and(|name| store.profiles.contains_key(name))
        {
            self.removed = None;
        }
        self.store = store;
        self.stale = false;
    }

    pub(in crate::desktop) fn refresh_list(&mut self) {
        match self.path().and_then(|path| ProfileStore::load(&path)) {
            Ok(store) => {
                self.accept(store);
                self.notice = Some(Ok("Profile list reloaded. Current settings kept.".into()));
            }
            Err(error) => self.notice = Some(Err(super::status::describe_error(&error))),
        }
    }

    fn path(&self) -> Result<std::path::PathBuf, scanna::ProfileError> {
        self.config.clone().map_or_else(ProfileStore::path, Ok)
    }
}

impl Workspace {
    pub(super) fn load_preferences(&mut self) {
        match self
            .preferences
            .path()
            .and_then(|path| ProfileStore::load(&path))
        {
            Ok(store) => {
                if let Some(name) = &store.active {
                    self.preferences.name = name.clone();
                    if let Some(profile) = store.profiles.get(name) {
                        self.export_format = profile.format;
                        self.scanner.options = profile.clone();
                        self.scanner.skip_blank_backs = false;
                        self.scanner.paper_format = profile.paper;
                        self.preferences.pending = Some(profile.clone());
                    }
                }
                self.preferences.store = store;
            }
            Err(error) => {
                self.preferences.read_only = true;
                self.preferences.notice = Some(Err(super::status::describe_error(&error)));
                self.status =
                    Status::failure("Cannot read profiles. Existing file preserved.", &error);
            }
        }
    }

    pub(in crate::desktop) fn persist(&mut self, store: ProfileStore) -> bool {
        if self.preferences.read_only {
            return false;
        }
        match self
            .preferences
            .path()
            .and_then(|path| store.save_if_unchanged(&path, &self.preferences.store))
        {
            Ok(()) => {
                self.preferences.accept(store);
                self.preferences.notice = Some(Ok("Saved locally.".into()));
                true
            }
            Err(error) => {
                self.preferences.stale |= matches!(error, scanna::ProfileError::Changed);
                self.preferences.notice = Some(Err(super::status::describe_error(&error)));
                false
            }
        }
    }

    pub(in crate::desktop) fn save_profile(&mut self) {
        let name = self.preferences.name.trim().to_owned();
        if name.is_empty() {
            return;
        }
        let mut profile = self.scanner.profile();
        if let Err(error) = profile.output.validate_template() {
            self.preferences.notice = Some(Err(format!(
                "Check the filename template in Output. {error}"
            )));
            return;
        }
        if profile.output.needs_directory() {
            self.preferences.notice =
                Some(Err("Choose a folder for automatic saving in Output.".into()));
            return;
        }
        // Keep unavailable settings for filing edits without enabling a scan.
        let unavailable = self
            .scanner
            .missing
            .as_ref()
            .or_else(|| self.scanner.selected_device().map(|device| &device.id));
        if profile.request.is_none()
            && let Some(id) = unavailable
            && let Some(saved) = self
                .preferences
                .pending
                .as_ref()
                .or_else(|| self.preferences.store.profiles.get(&name))
            && saved
                .request
                .as_ref()
                .is_some_and(|request| request.scanner_id == *id)
        {
            profile.request.clone_from(&saved.request);
            profile.regions.clone_from(&saved.regions);
        }
        profile.format = self.export_format;
        let mut store = self.preferences.store.clone();
        store.profiles.insert(name.clone(), profile);
        store.active = Some(name);
        self.persist(store);
    }

    pub(in crate::desktop) fn apply_profile(&mut self, name: &str, ctx: &egui::Context) {
        let Some(profile) = self.preferences.store.profiles.get(name).cloned() else {
            return;
        };
        let index = profile.request.as_ref().and_then(|r| {
            self.scanner
                .devices
                .iter()
                .position(|d| d.id == r.scanner_id)
        });
        self.scanner.forget_source();
        self.preferences.name = name.to_owned();
        self.preferences.pending = Some(profile.clone());
        self.export_format = profile.format;
        self.scanner.options = profile.clone();
        self.scanner.skip_blank_backs = false;
        if profile.request.is_some() {
            self.scanner.back_side = scanna::DuplexBack::default();
            self.scanner.fixed_dimensions = None;
        }
        self.scanner.paper_format = profile.paper;
        if let Some(index) = index {
            self.choose_scanner(index, ctx);
        } else {
            if let Some(request) = profile.request {
                self.scanner.disconnect(request.scanner_id);
                self.scanner.status =
                    Status::message("Profile scanner offline. Refresh or choose another scanner.");
            } else {
                self.preferences.pending = None;
            }
            self.scanner.use_regions(profile.regions, 0);
        }
        let mut store = self.preferences.store.clone();
        store.active = Some(name.to_owned());
        self.persist(store);
    }

    pub(super) fn remember_source(&mut self) {
        if self.preferences.pending.is_none() && self.scanner.selected_source().is_some() {
            self.scanner.retain_source();
            self.preferences.pending = Some(self.scanner.profile());
        }
    }

    pub(super) fn restore_profile(&mut self) {
        let Some(profile) = self.preferences.pending.as_ref() else {
            return;
        };
        if let Some(request) = &profile.request {
            // An unsupported setting leaves every alternative, including the first, unselected.
            self.scanner.source = None;
            let Some(device) = self
                .scanner
                .selected_device()
                .filter(|s| s.id == request.scanner_id)
            else {
                self.scanner.status =
                    Status::message("Profile device unavailable. Check the source settings.");
                return;
            };
            let Some(index) = device.restore_source(&self.scanner.sources, request) else {
                let mode = match (
                    request.color.map(scanna::scanner::color_label),
                    request.resolution,
                ) {
                    (Some(color), Some(dpi)) => format!("{color} · {dpi} DPI\n"),
                    (Some(color), None) => format!("{color}\n"),
                    (None, Some(dpi)) => format!("{dpi} DPI\n"),
                    (None, None) => String::new(),
                };
                self.scanner.status = Status::message(format!(
                    "Saved source unavailable.\n{mode}Refresh or choose a source."
                ));
                return;
            };
            self.scanner.source = Some(index);
            self.scanner.area = request.area;
            self.scanner.page_limit = request.page_limit.unwrap_or_default();
            let defaults = self.scanner.sources[index].defaults();
            let stored = request.settings();
            self.scanner.settings = std::array::from_fn(|i| stored[i].or(defaults[i]));
        }
        if let Some(profile) = self.preferences.pending.take() {
            // Paper changes made during a lookup supersede the original profile.
            self.scanner.restore_regions(profile.regions);
        }
    }

    pub(in crate::desktop) fn choose_sample(&mut self, ctx: &egui::Context) {
        self.choose_virtual(Scanner::sample(), ctx);
    }

    pub(in crate::desktop) fn choose_virtual(&mut self, device: Scanner, ctx: &egui::Context) {
        if self.scanner_busy() || self.scanner.series_pages().is_some() {
            return;
        }
        self.connect_device(device, ctx);
    }

    pub(in crate::desktop) fn discover_network(&mut self, ctx: &egui::Context) {
        if !self.scanner_busy() && self.series().is_none() {
            self.start_discovery(Operation::DiscoverNetwork, ctx);
        }
    }

    fn network_devices(&self) -> Vec<Scanner> {
        let mut devices = self.preferences.discovered.clone();
        for address in &self.preferences.store.network {
            if let Ok(device) = Scanner::airscan(address)
                && !devices.iter().any(|known| known.id == device.id)
            {
                devices.push(device);
            }
        }
        devices
    }

    pub(super) fn include_network(
        &mut self,
        result: Result<Vec<Scanner>, ScannerError>,
    ) -> Result<Vec<Scanner>, ScannerError> {
        let mut network = self.network_devices();
        let sample = Scanner::sample();
        if self.scanner.devices.iter().any(|d| d.id == sample.id)
            || self
                .preferences
                .pending
                .as_ref()
                .and_then(|p| p.request.as_ref())
                .is_some_and(|r| r.scanner_id == sample.id)
        {
            network.push(sample);
        }
        for id in self.scanner.devices.iter().map(|d| d.id.as_str()).chain(
            self.preferences
                .store
                .profiles
                .values()
                .filter_map(|p| p.request.as_ref().map(|r| r.scanner_id.as_str())),
        ) {
            if id.starts_with("file:")
                && !network.iter().any(|d| d.id == id)
                && let Ok(device) = Scanner::from_file_id(id)
            {
                network.push(device);
            }
        }
        if network.is_empty() {
            return result;
        }
        let mut devices = result.unwrap_or_else(|error| {
            self.scanner.status = Status::failure("Native discovery unavailable.", &error);
            Vec::new()
        });
        devices.append(&mut network);
        Ok(devices)
    }

    pub(super) fn found_network(&mut self, result: Result<Vec<Scanner>, ScannerError>) {
        match result {
            Ok(devices) => {
                let count = devices.len();
                let previous = self
                    .scanner
                    .selected_device()
                    .map(|device| device.id.clone());
                // An advertised endpoint can also be saved. Rebuild the union by ID.
                let old = self.network_devices();
                self.preferences.discovered = devices;
                let current = self.network_devices();
                let withdrawn = previous.as_ref().is_some_and(|id| {
                    old.iter().any(|known| known.id == *id)
                        && !current.iter().any(|device| device.id == *id)
                });
                if withdrawn {
                    self.remember_source();
                }
                self.scanner
                    .devices
                    .retain(|device| !old.iter().any(|known| known.id == device.id));
                for device in current {
                    if !self
                        .scanner
                        .devices
                        .iter()
                        .any(|known| known.id == device.id)
                    {
                        self.scanner.devices.push(device);
                    }
                }
                let found = Status::quantity(count, "AirScan device");
                if let Some(id) = previous {
                    if let Some(index) = self.scanner.devices.iter().position(|d| d.id == id) {
                        self.scanner.device = Some(index);
                        self.scanner.status = Status::message(format!("{found} found."));
                    } else {
                        self.scanner.disconnect(id);
                        self.scanner.status =
                            Status::message("Scanner offline. Choose another device.");
                    }
                } else if self.scanner.devices.is_empty() {
                    self.scanner.status = Status::message(
                        "No AirScan devices found. Check the network and try again.",
                    );
                } else {
                    self.scanner.status =
                        Status::message(format!("{found} found. Choose a scanner."));
                }
            }
            Err(error) => {
                self.scanner.status = Status::failure("AirScan discovery failed.", &error)
            }
        }
    }

    pub(in crate::desktop) fn add_endpoint(&mut self, ctx: &egui::Context) {
        if self.scanner_busy() || self.series().is_some() {
            return;
        }
        let address = self.preferences.address.trim().to_owned();
        match Scanner::airscan(&address) {
            Ok(device) => {
                let mut store = self.preferences.store.clone();
                if !store.network.contains(&address) {
                    store.network.push(address);
                }
                if !self.persist(store) {
                    return;
                }
                self.preferences.visible = false;
                self.choose_virtual(device, ctx);
            }
            Err(error) => self.preferences.notice = Some(Err(error.to_string())),
        }
    }
}
