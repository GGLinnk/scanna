use super::*;

#[test]
fn the_manifest_rejects_unknown_files_and_invalid_binaries_before_packaging() {
    let mut files = BTreeMap::new();
    assert!(matches!(
        windows_package("", &files),
        Err(PackageError::Publisher)
    ));
    let publisher = "CN=Example";
    assert!(matches!(
        windows_package(publisher, &files),
        Err(PackageError::MissingExecutable)
    ));
    files.insert("Scanna/../outside.exe".into(), vec![1]);
    assert!(matches!(
        windows_package(publisher, &files),
        Err(PackageError::UnexpectedEntry(_))
    ));
    files.clear();
    files.insert(CONSOLE.into(), b"broken".to_vec());
    assert!(matches!(
        windows_package(publisher, &files),
        Err(PackageError::InvalidBinary(_, _))
    ));
}

#[test]
fn the_console_alias_keeps_the_publisher_inside_its_attribute_and_has_no_start_entry() {
    let console = std::fs::read(std::env::current_exe().unwrap()).unwrap();
    let files = BTreeMap::from([(CONSOLE.into(), console)]);
    let publisher = "CN=Example & \"Partners\"";
    let xml = manifest::generate(publisher, &files).unwrap();
    let manifest = roxmltree::Document::parse(&xml).unwrap();
    let attribute = |tag: &str, name: &str| {
        manifest
            .descendants()
            .find(|node| node.tag_name().name() == tag)
            .unwrap()
            .attribute(name)
            .unwrap()
    };
    assert_eq!(attribute("Identity", "Publisher"), publisher);
    assert_eq!(attribute("VisualElements", "AppListEntry"), "none");
    assert_eq!(attribute("ExecutionAlias", "Alias"), "scanna-cli.exe");
    assert_eq!(
        attribute("Application", "Executable"),
        r"Scanna\scanna-cli.exe"
    );
}
