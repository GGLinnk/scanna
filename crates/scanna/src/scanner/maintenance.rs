//! Only explicit, currently active driver operations are callable.

use super::{Scanner, ScannerError, acquisition::Reservation, airscan, sample};

/// Device action offered by the selected backend.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Maintenance {
    /// Ask the driver to run its own calibration cycle.
    Calibrate,
    /// Ask the driver to set optical focus automatically.
    Focus,
}

impl Maintenance {
    /// Short action name for the desktop and command line.
    pub fn label(self) -> &'static str {
        match self {
            Self::Calibrate => "Calibrate",
            Self::Focus => "Focus",
        }
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    pub(super) fn names(self) -> &'static [&'static str] {
        match self {
            Self::Calibrate => &["calibrate", "calibrate-now", "calibration"],
            Self::Focus => &["auto-focus", "autofocus", "focus"],
        }
    }
}

impl Scanner {
    /// Checks support for maintenance queries without contacting the scanner.
    ///
    /// Call [Self::maintenance] to find the actions currently available.
    pub fn can_query_maintenance(&self) -> bool {
        self.id == sample::ID || self.maintenance_source().is_some()
    }

    /// Lists available maintenance actions without activating one.
    ///
    /// The sample scanner simulates both actions.
    /// Unsupported drivers return an empty list.
    ///
    /// # Errors
    ///
    /// The device must be available to read its current options.
    pub fn maintenance(&self) -> Result<Vec<Maintenance>, ScannerError> {
        self.service(None)
    }

    /// Requests one advertised maintenance action on the selected scanner.
    ///
    /// # Errors
    ///
    /// Busy devices, unavailable actions and failed driver operations are reported.
    pub fn perform(&self, action: Maintenance) -> Result<(), ScannerError> {
        self.service(Some(action)).map(|_| ())
    }

    fn service(&self, requested: Option<Maintenance>) -> Result<Vec<Maintenance>, ScannerError> {
        if self.id == sample::ID {
            return Ok(vec![Maintenance::Calibrate, Maintenance::Focus]);
        }
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        if let Some(id) = self.maintenance_source() {
            return self.sane_service(id, requested);
        }
        unsupported(requested)
    }

    fn maintenance_source(&self) -> Option<&str> {
        if self.id.starts_with(airscan::PREFIX) || self.id.starts_with(super::file::PREFIX) {
            return None;
        }
        #[cfg(target_os = "linux")]
        return Some(&self.id);
        #[cfg(any(windows, target_os = "macos"))]
        return self.id.strip_prefix(super::sane::PREFIX);
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        None
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    fn sane_service(
        &self,
        id: &str,
        requested: Option<Maintenance>,
    ) -> Result<Vec<Maintenance>, ScannerError> {
        let reservation = Reservation::claim(&self.id)?;
        let Some(requested) = requested else {
            return super::sane::list_maintenance(reservation, id);
        };
        let id = id.to_owned();
        let action = match requested {
            Maintenance::Calibrate => "calibrate the scanner",
            Maintenance::Focus => "focus the scanner",
        };
        super::driver::query(
            action,
            super::DriverTimeouts::current().idle,
            move |deadline| {
                let _reservation = reservation;
                super::sane::perform(&id, requested, deadline)
            },
        )
    }
}

fn unsupported(requested: Option<Maintenance>) -> Result<Vec<Maintenance>, ScannerError> {
    match requested {
        Some(action) => Err(ScannerError::MaintenanceUnavailable(action.label())),
        None => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_simulated_device_accepts_actions_without_a_driver() {
        let sample = Scanner::sample();
        assert!(sample.can_query_maintenance());
        assert_eq!(
            sample.maintenance().unwrap(),
            [Maintenance::Calibrate, Maintenance::Focus]
        );
        sample.perform(Maintenance::Focus).unwrap();
        let device = Scanner::airscan("http://127.0.0.1:1").unwrap();
        assert!(!device.can_query_maintenance());
        assert!(device.maintenance().unwrap().is_empty());
        assert!(matches!(
            device.perform(Maintenance::Calibrate),
            Err(ScannerError::MaintenanceUnavailable(_))
        ));
    }
}
