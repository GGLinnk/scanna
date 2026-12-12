use super::Workspace;
use scanna::{ProfileStore, ScanProfile};
use std::path::Path;

fn workspace_with_book(path: &Path) -> Workspace {
    let mut workspace = Workspace::empty();
    workspace.preferences.config = Some(path.to_owned());
    workspace.preferences.name = "Book".into();
    workspace.scanner.options.group = "Chapter".into();
    workspace.save_profile();
    assert_eq!(workspace.preferences.store.active.as_deref(), Some("Book"));
    workspace
}

#[test]
fn undo_restores_the_saved_profile_without_rolling_back_other_changes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profiles.json");
    let mut workspace = workspace_with_book(&path);
    let initial = ProfileStore::load(&path).unwrap();
    workspace.delete_profile("Book");
    assert_eq!(ProfileStore::load(&path).unwrap(), ProfileStore::default());
    workspace.undo_profile_deletion();
    assert_eq!(ProfileStore::load(&path).unwrap(), initial);
    assert_eq!(workspace.preferences.name, "Book");

    workspace.delete_profile("Book");
    workspace.preferences.name = "Receipts".into();
    workspace.scanner.options.group = "Business".into();
    workspace.save_profile();
    workspace.undo_profile_deletion();
    let saved = ProfileStore::load(&path).unwrap();
    assert_eq!(saved.profiles["Book"], initial.profiles["Book"]);
    assert_eq!(saved.profiles["Receipts"].group, "Business");
    assert_eq!(saved.active.as_deref(), Some("Receipts"));
    assert_eq!(workspace.preferences.name, "Receipts");
    assert_eq!(workspace.preferences.deleted_name(), None);
}

#[test]
fn undo_keeps_an_external_replacement_and_supports_retry_after_a_failed_write() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profiles.json");
    let mut workspace = workspace_with_book(&path);
    workspace.delete_profile("Book");
    workspace.preferences.config = Some(dir.path().to_owned());
    workspace.undo_profile_deletion();
    assert_eq!(workspace.preferences.deleted_name(), Some("Book"));
    workspace.preferences.config = Some(path.clone());
    workspace.undo_profile_deletion();
    assert_eq!(workspace.preferences.deleted_name(), None);
    workspace.delete_profile("Book");

    let mut replacement = ProfileStore::default();
    let other = ScanProfile {
        group: "Revised".into(),
        ..Default::default()
    };
    replacement.profiles.insert("Book".into(), other);
    replacement.save(&path).unwrap();
    workspace.undo_profile_deletion();
    assert!(workspace.preferences.stale);
    assert_eq!(ProfileStore::load(&path).unwrap(), replacement);
    workspace.preferences.refresh_list();
    assert!(!workspace.preferences.stale);
    assert_eq!(workspace.preferences.deleted_name(), None);
    assert_eq!(workspace.preferences.store, replacement);
}
