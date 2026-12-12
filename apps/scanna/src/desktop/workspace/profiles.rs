mod languages;
mod removal;
pub(in crate::desktop) use languages::Languages;

use eframe::egui;
use scanna::{ProfileStore, ScanProfile, Scanner, ScannerError};

use super::{Operation, Status, Workspace};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(in crate::desktop) enum ProfileSection {
    #[default]
    Filing,
    Recognition,
    Automation,
    Devices,
}

#[derive(Default)]
pub(in crate::desktop) struct Preferences {
    pub config: Option<std::path::PathBuf>,
    pub store: ProfileStore,
    pub name: String,
    pub address: String,
    pub visible: bool,
    pub pending: Option<ScanProfile>,
    pub read_only: bool,
    pub stale: bool,
    removed: Option<Box<removal::RemovedProfile>>,
    pub message: String,
    pub section: ProfileSection,
    pub languages: Languages,
    pub maintenance: Option<(String, Vec<scanna::Maintenance>)>,
    pub models: Option<(scanna::ModelServer, Vec<scanna::ModelInfo>)>,
}

impl Preferences {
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
                self.message = "Profile list reloaded. Current settings kept.".into();
            }
            Err(error) => self.message = super::status::describe_error(&error),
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
                self.preferences.message = super::status::describe_error(&error);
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
                self.preferences.message = "Saved locally.".into();
                true
            }
            Err(error) => {
                self.preferences.stale |= matches!(error, scanna::ProfileError::Changed);
                self.preferences.message = super::status::describe_error(&error);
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
        self.preferences.name = name.to_owned();
        self.preferences.pending = Some(profile.clone());
        self.export_format = profile.format;
        self.scanner.options = profile.clone();
        self.scanner.skip_blank_backs = false;
        self.scanner.paper_format = profile.paper;
        if let Some(index) = index {
            self.choose_scanner(index, ctx);
        } else {
            self.scanner.use_regions(profile.regions, 0);
            if profile.request.is_some() {
                self.scanner.sources.clear();
                self.scanner.status =
                    Status::message("Profile scanner offline. Refresh or choose another scanner.");
            } else {
                self.preferences.pending = None;
            }
        }
        let mut store = self.preferences.store.clone();
        store.active = Some(name.to_owned());
        self.persist(store);
    }

    pub(super) fn restore_profile(&mut self) {
        let Some(profile) = self.preferences.pending.take() else {
            return;
        };
        if let Some(request) = &profile.request {
            let Some(device) = self
                .scanner
                .devices
                .get(self.scanner.device)
                .filter(|s| s.id == request.scanner_id)
            else {
                self.scanner.status =
                    Status::message("Profile device unavailable. Check the source settings.");
                return;
            };
            let Some(index) = device.source_index(
                &self.scanner.sources,
                Some(&request.source_id),
                request.resolution,
                request.color,
            ) else {
                self.scanner.status =
                    Status::message("Saved source unavailable. Choose a new source.");
                return;
            };
            self.scanner.reset_for_source(index);
            self.scanner.area = request.area;
            self.scanner.page_limit = request.page_limit.unwrap_or_default();
            let source = &self.scanner.sources[index];
            let stored = [
                request.resolution,
                request.color,
                request.brightness,
                request.contrast,
            ];
            let controls = [
                &source.resolution,
                &source.color,
                &source.brightness,
                &source.contrast,
            ];
            self.scanner.settings = std::array::from_fn(|i| {
                controls[i]
                    .as_ref()
                    .map(|control| control.values.nearest(stored[i].unwrap_or(control.current)))
            });
        }
        self.scanner.paper_format = profile.paper;
        self.scanner.use_regions(profile.regions, 0);
    }

    pub(in crate::desktop) fn choose_sample(&mut self, ctx: &egui::Context) {
        self.choose_virtual(Scanner::sample(), ctx);
    }

    pub(in crate::desktop) fn choose_virtual(&mut self, device: Scanner, ctx: &egui::Context) {
        if self.scanner_busy() || self.scanner.series_pages().is_some() {
            return;
        }
        let index = self
            .scanner
            .devices
            .iter()
            .position(|known| known.id == device.id)
            .unwrap_or_else(|| {
                self.scanner.devices.push(device);
                self.scanner.devices.len() - 1
            });
        self.preferences.pending = None;
        self.choose_scanner(index, ctx);
    }

    pub(in crate::desktop) fn discover_network(&mut self, ctx: &egui::Context) {
        if !self.scanner_busy() {
            self.start_discovery(Operation::DiscoverNetwork, ctx);
        }
    }

    pub(super) fn include_network(
        &mut self,
        result: Result<Vec<Scanner>, ScannerError>,
    ) -> Result<Vec<Scanner>, ScannerError> {
        let mut network: Vec<_> = self
            .preferences
            .store
            .network
            .iter()
            .filter_map(|url| Scanner::airscan(url).ok())
            .collect();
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
                for device in devices {
                    if !self.scanner.devices.iter().any(|d| d.id == device.id) {
                        self.scanner.devices.push(device);
                    }
                }
                self.scanner.status = Status::message(format!(
                    "{} found. Choose a scanner.",
                    Status::quantity(count, "AirScan device")
                ));
            }
            Err(error) => {
                self.scanner.status = Status::failure("AirScan discovery failed.", &error)
            }
        }
    }

    pub(in crate::desktop) fn add_endpoint(&mut self, ctx: &egui::Context) {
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
                let index = self
                    .scanner
                    .devices
                    .iter()
                    .position(|d| d.id == device.id)
                    .unwrap_or_else(|| {
                        self.scanner.devices.push(device);
                        self.scanner.devices.len() - 1
                    });
                self.preferences.pending = None;
                self.preferences.visible = false;
                self.choose_scanner(index, ctx);
            }
            Err(error) => self.preferences.message = error.to_string(),
        }
    }
}
