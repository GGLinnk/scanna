//! Single-file publication must preserve other writers' work.

use scanna::{DocumentError, ExportFormat, ExportTarget, Page};
use std::{fs, path::PathBuf, sync::Barrier};

fn save(target: &ExportTarget) -> Result<PathBuf, DocumentError> {
    let image = image::DynamicImage::new_luma8(16, 24);
    let page = Page::from_image(image, "Receipt".into()).unwrap();
    ExportFormat::Pdf.write_to(&[page], target, &Default::default(), None)
}

#[test]
fn same_length_and_timestamp_do_not_approve_new_content() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("archive.pdf");
    fs::write(&path, b"before").unwrap();
    let original = fs::metadata(&path).unwrap().modified().unwrap();
    let target = ExportTarget::review(&path).unwrap();
    assert_eq!(target.existing_bytes(), Some(6));
    fs::write(&path, b"edited").unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(original)
        .unwrap();
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), original);
    assert!(matches!(save(&target), Err(DocumentError::DestinationChanged(file)) if file == path));
    assert_eq!(fs::read(&path).unwrap(), b"edited");
    assert_eq!(folder.path().read_dir().unwrap().count(), 1);
    fs::remove_file(&path).unwrap();
    assert!(matches!(
        save(&target),
        Err(DocumentError::DestinationChanged(_))
    ));
    assert_eq!(folder.path().read_dir().unwrap().count(), 0);
}

#[test]
fn a_new_name_never_grants_replacement_rights() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("book.pdf");
    let new = ExportTarget::review(&path).unwrap();
    assert_eq!(new.existing_bytes(), None);
    fs::write(&path, b"").unwrap();
    assert!(save(&new).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"");
    let approved = ExportTarget::review(&path).unwrap();
    assert_eq!(approved.existing_bytes(), Some(0));
    assert_eq!(save(&approved).unwrap(), path);
    assert_eq!(lopdf::Document::load(&path).unwrap().get_pages().len(), 1);
    assert!(save(&approved).is_err());
    assert!(matches!(
        ExportTarget::review(folder.path()),
        Err(DocumentError::InspectDestination { .. })
    ));
}

#[test]
fn simultaneous_copies_claim_distinct_names_without_leaving_temporary_files() {
    let folder = tempfile::tempdir().unwrap();
    let name = |stem: &str| folder.path().join(format!("Résumé 五月{stem}.pdf"));
    let target = ExportTarget::keep_both(&name(""));
    assert_eq!(save(&target).unwrap(), name(""));
    let original = fs::read(target.path()).unwrap();
    let start = Barrier::new(2);
    let copy = || {
        start.wait();
        save(&target).unwrap()
    };
    let mut paths = std::thread::scope(|scope| {
        let other = scope.spawn(copy);
        [copy(), other.join().unwrap()]
    });
    paths.sort();
    assert_eq!(paths, [name(" (2)"), name(" (3)")]);
    for file in paths {
        assert_eq!(lopdf::Document::load(file).unwrap().get_pages().len(), 1);
    }
    assert_eq!(fs::read(target.path()).unwrap(), original);
    assert_eq!(folder.path().read_dir().unwrap().count(), 3);
}

#[cfg(unix)]
#[test]
fn replacement_preserves_access_bits_and_rejects_permission_changes_or_links() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("original.pdf");
    let link = folder.path().join("link.pdf");
    fs::write(&path, b"previous").unwrap();
    symlink(&path, &link).unwrap();
    assert!(matches!(
        ExportTarget::review(&link),
        Err(DocumentError::InspectDestination { .. })
    ));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let target = ExportTarget::review(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    assert!(matches!(
        save(&target),
        Err(DocumentError::DestinationChanged(_))
    ));
    assert_eq!(fs::read(&link).unwrap(), b"previous");
    save(&ExportTarget::review(&path).unwrap()).unwrap();
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o7777,
        0o640
    );
    assert!(link.is_symlink());
}
