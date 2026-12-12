//! Read a single runtime credential before any page is fed or destination opened.

use super::arguments::Options;
use anyhow::{Result, bail, ensure};
use scanna::{ExportFormat, ScanProfile};
use std::io::{BufRead, IsTerminal, Read};
use zeroize::Zeroizing;

impl Options {
    pub(super) fn password(&self, profile: &ScanProfile) -> Result<Option<Zeroizing<String>>> {
        if !self.password_stdin && self.password_file.is_none() {
            return Ok(None);
        }
        ensure!(
            matches!(
                profile.format,
                ExportFormat::Pdf | ExportFormat::SearchablePdf
            ),
            "A password requires PDF output"
        );
        if self.output.is_none() && !profile.can_protect_batch() {
            return Err(scanna::DocumentError::UnprotectedCopies.into());
        }
        let limit = ExportFormat::PASSWORD_INPUT_LIMIT as u64;
        let mut value = Zeroizing::new(String::new());
        if let Some(path) = self
            .password_file
            .as_deref()
            .filter(|path| *path != std::path::Path::new("-"))
        {
            ensure!(path.is_file(), "Choose a regular password file");
            if let Some(destination) = self.output.as_deref()
                && destination.try_exists()?
                && destination.canonicalize()? == path.canonicalize()?
            {
                bail!("Choose separate password and destination files");
            }
            std::fs::File::open(path)?
                .take(limit + 1)
                .read_to_string(&mut value)?;
        } else {
            let input = std::io::stdin();
            ensure!(
                !input.is_terminal(),
                "Supply the PDF password through a pipe"
            );
            // Leave subsequent lines available to a manual flatbed series.
            input.lock().take(limit + 1).read_line(&mut value)?;
        }
        ensure!(value.len() as u64 <= limit, "Password input is too long");
        if value.ends_with('\n') {
            value.pop();
            if value.ends_with('\r') {
                value.pop();
            }
        }
        ensure!(
            ExportFormat::valid_password(&value),
            "Invalid PDF password length or characters"
        );
        Ok(Some(value))
    }
}
