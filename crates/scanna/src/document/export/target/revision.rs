//! Compare the selected file before and after the writer prepares its replacement.

use crate::DocumentError;
use sha2::{Digest, Sha256};
use std::{
    fs::{File, Metadata, Permissions},
    io::{self, BufRead, BufReader},
    path::Path,
    time::SystemTime,
};

#[derive(PartialEq)]
pub(super) struct Revision {
    pub(super) bytes: u64,
    modified: Option<SystemTime>,
    permissions: Permissions,
    digest: sha2::digest::Output<Sha256>,
    #[cfg(unix)]
    identity: (u64, u64),
}

impl Revision {
    fn metadata(info: &Metadata) -> Self {
        Self {
            bytes: info.len(),
            modified: info.modified().ok(),
            permissions: info.permissions(),
            digest: Default::default(),
            #[cfg(unix)]
            identity: {
                use std::os::unix::fs::MetadataExt;
                (info.dev(), info.ino())
            },
        }
    }

    pub(super) fn read(path: &Path) -> Result<Option<Self>, DocumentError> {
        let inspect = |reason| DocumentError::InspectDestination {
            path: path.to_owned(),
            reason,
        };
        let info = match path.symlink_metadata() {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            result => result.map_err(inspect)?,
        };
        if !info.is_file() || crate::filesystem::is_link(&info) {
            return Err(inspect(io::Error::other(
                "Only a regular file can be replaced",
            )));
        }
        let mut snapshot = Self::metadata(&info);
        let file = File::open(path).map_err(inspect)?;
        let check = |file: &File| {
            let current = file.metadata().map_err(inspect)?;
            if !current.is_file() || Self::metadata(&current) != snapshot {
                return Err(DocumentError::DestinationChanged(path.to_owned()));
            }
            Ok(())
        };
        check(&file)?;
        let mut reader = BufReader::new(file);
        let mut digest = Sha256::new();
        loop {
            let data = reader.fill_buf().map_err(inspect)?;
            if data.is_empty() {
                break;
            }
            let length = data.len();
            digest.update(data);
            reader.consume(length);
        }
        check(reader.get_ref())?;
        let current = path.symlink_metadata().map_err(inspect)?;
        if !current.is_file()
            || crate::filesystem::is_link(&current)
            || Self::metadata(&current) != snapshot
        {
            return Err(DocumentError::DestinationChanged(path.to_owned()));
        }
        snapshot.digest = digest.finalize();
        Ok(Some(snapshot))
    }

    pub(super) fn confirm(&self, path: &Path) -> Result<(), DocumentError> {
        if Self::read(path)?.as_ref() == Some(self) {
            Ok(())
        } else {
            Err(DocumentError::DestinationChanged(path.to_owned()))
        }
    }

    #[cfg(unix)]
    pub(super) fn preserve_mode(&self, file: &File) -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        // Never transfer set-user-ID, set-group-ID or sticky bits to new content.
        const ACCESS_BITS: u32 = 0o777;
        file.set_permissions(Permissions::from_mode(
            self.permissions.mode() & ACCESS_BITS,
        ))
    }
}
