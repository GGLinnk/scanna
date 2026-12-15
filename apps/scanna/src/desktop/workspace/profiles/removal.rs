//! Keep one profile deletion reversible independently of page edits.

use super::{Preferences, ScanProfile, Workspace};

pub(super) struct RemovedProfile {
    name: String,
    profile: ScanProfile,
    active: bool,
}

impl Preferences {
    pub(in crate::desktop) fn deleted_name(&self) -> Option<&str> {
        self.removed.as_ref().map(|deleted| deleted.name.as_str())
    }
}

impl Workspace {
    pub(in crate::desktop) fn delete_profile(&mut self, name: &str) {
        let mut store = self.preferences.store.clone();
        let Some(profile) = store.profiles.remove(name) else {
            return;
        };
        let active = store.active.as_deref() == Some(name);
        if active {
            store.active = None;
        }
        if self.persist(store) {
            let prefs = &mut self.preferences;
            prefs.removed = Some(Box::new(RemovedProfile {
                name: name.into(),
                profile,
                active,
            }));
            if active && !self.scanner.source_pending() {
                prefs.pending = None;
            }
            prefs.name.clear();
            prefs.notice = Some(Ok(format!("Deleted profile “{name}”.")));
        }
    }

    pub(in crate::desktop) fn undo_profile_deletion(&mut self) {
        let Some(removed) = &self.preferences.removed else {
            return;
        };
        let mut store = self.preferences.store.clone();
        if store.profiles.contains_key(&removed.name) {
            return;
        }
        let name = removed.name.clone();
        let activate = removed.active && store.active.is_none();
        if activate {
            store.active = Some(name.clone());
        }
        store.profiles.insert(name.clone(), removed.profile.clone());
        if self.persist(store) {
            if activate && self.preferences.name.is_empty() {
                self.preferences.name = name.clone();
            }
            self.preferences.notice = Some(Ok(format!("Restored profile “{name}”.")));
        }
    }
}

#[cfg(test)]
mod tests;
