//! Reads the selected directory off the event thread and ignores superseded requests.

use super::{FileMode, IMAGE_EXTENSIONS};
use eframe::egui;
use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    sync::{
        Arc, OnceLock,
        mpsc::{self, Receiver},
    },
};

pub(super) struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub directory: bool,
    pub size: u64,
    pub hidden: bool,
}

impl Entry {
    fn read(file: fs::DirEntry) -> io::Result<Self> {
        let path = file.path();
        let info = fs::metadata(&path)?;
        let name = file.file_name().to_string_lossy().into_owned();
        let hidden = name.starts_with('.');
        #[cfg(windows)]
        let hidden = hidden || {
            use std::os::windows::fs::MetadataExt;
            info.file_attributes() & 2 != 0
        };
        Ok(Self {
            path,
            name,
            directory: info.is_dir(),
            size: info.len(),
            hidden,
        })
    }

    pub fn matches(&self, mode: &FileMode, search: &str, hidden: bool) -> bool {
        if self.hidden && !hidden
            || !search.is_empty() && !self.name.to_lowercase().contains(search)
        {
            return false;
        }
        if self.directory {
            return true;
        }
        let ext = self
            .path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default();
        match mode {
            FileMode::Program | FileMode::Reader => {
                !cfg!(windows) || ext.eq_ignore_ascii_case("exe")
            }
            FileMode::Calibration | FileMode::Authorities => ext.eq_ignore_ascii_case("json"),
            FileMode::Model(_) => ext.eq_ignore_ascii_case("onnx"),
            FileMode::Source | FileMode::Import => {
                IMAGE_EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(ext))
            }
            FileMode::Export(format, ..) => scanna::ExportFormat::from_path(&self.path)
                .is_ok_and(|f| f.extension() == format.extension()),
            FileMode::Folder | FileMode::Copies(_) | FileMode::Batch(..) => false,
        }
    }
}

pub(super) type Request = Receiver<(PathBuf, io::Result<Vec<Entry>>)>;
pub(super) type Places = Arc<OnceLock<Option<directories::UserDirs>>>;

/// Keep typed file names within the directory displayed to the user.
pub(super) fn simple_name(name: &str) -> bool {
    let path = Path::new(name);
    !name.is_empty()
        && !name.contains(['/', '\\', ':'])
        && !name.chars().any(char::is_control)
        && matches!(path.components().next(), Some(Component::Normal(_)))
        && !name.ends_with(['.', ' '])
}

pub(super) fn read(
    path: Option<PathBuf>,
    create: bool,
    places: &Places,
    ctx: &egui::Context,
) -> io::Result<Request> {
    let (sender, receiver) = mpsc::channel();
    let places = Arc::clone(places);
    let ctx = ctx.clone();
    std::thread::Builder::new()
        .name("scanna-directory".into())
        .spawn(move || {
            // Resolving user folders may read the host configuration or contact the file system.
            let user = places.get_or_init(directories::UserDirs::new);
            let path = path.unwrap_or_else(|| {
                user.as_ref()
                    .map(|dirs| dirs.document_dir().unwrap_or(dirs.home_dir()).to_owned())
                    .unwrap_or_else(|| ".".into())
            });
            let result = (|| {
                if create {
                    fs::create_dir(&path)?;
                }
                let mut rows = Vec::new();
                for entry in fs::read_dir(&path)? {
                    if let Ok(entry) = Entry::read(entry?) {
                        rows.push(entry);
                    }
                }
                rows.sort_by_cached_key(|e| (!e.directory, e.name.to_lowercase()));
                Ok(rows)
            })();
            if sender.send((path, result)).is_ok() {
                ctx.request_repaint_of(egui::ViewportId::ROOT);
            }
        })?;
    Ok(receiver)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leaf_names_never_switch_directory() {
        for name in [
            "", ".", "..", "a/", "../tax", "a:b", r"\file", "x.", "x ", "a\nb",
        ] {
            assert!(!simple_name(name), "{name:?}");
        }
        assert!(simple_name("Été 2026.tiff"));
    }

    #[test]
    fn background_listing_distinguishes_images_and_folders() {
        let root = tempfile::tempdir().unwrap();
        for name in ["one.JPG", ".hidden.png", "report.docx"] {
            fs::write(root.path().join(name), []).unwrap();
        }
        fs::create_dir(root.path().join("folder")).unwrap();
        let places = Places::default();
        let (directory, rows) = read(
            Some(root.path().to_owned()),
            false,
            &places,
            &egui::Context::default(),
        )
        .unwrap()
        .recv()
        .unwrap();
        assert_eq!(directory, root.path());
        assert!(places.get().is_some());
        let rows = rows.unwrap();
        assert_eq!(rows.len(), 4);
        let count = |mode: FileMode, term, hidden| {
            rows.iter()
                .filter(|e| e.matches(&mode, term, hidden))
                .count()
        };
        assert_eq!(count(FileMode::Import, "", false), 2);
        assert_eq!(count(FileMode::Import, "", true), 3);
        assert_eq!(count(FileMode::Folder, "", false), 1);
        assert_eq!(count(FileMode::Import, "one", false), 1);
    }
}
