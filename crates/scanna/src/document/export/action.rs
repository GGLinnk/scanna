//! Invoke a trusted program once per committed file without constructing a shell command.

use crate::DocumentError;
use std::{
    io,
    path::Path,
    process::{Command, Stdio},
};

fn command(program: &Path, file: &Path) -> io::Result<Command> {
    let mut command = crate::document::program::prepare(program);
    command
        .arg(std::path::absolute(file)?)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(command)
}

pub(super) fn finish(
    encoding: &super::ExportSettings,
    file: std::path::PathBuf,
) -> Result<std::path::PathBuf, DocumentError> {
    if let Some(program) = &encoding.after_save {
        run(program, &file)?;
    }
    Ok(file)
}

fn run(program: &Path, file: &Path) -> Result<(), DocumentError> {
    let failed = |reason| DocumentError::AfterSave {
        file: file.to_owned(),
        reason,
    };
    let status = command(program, file)
        .and_then(|mut job| job.status())
        .map_err(failed)?;
    if status.success() {
        return Ok(());
    }
    Err(failed(io::Error::other(status.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::program::valid;
    #[test]
    fn filename_is_one_absolute_argument_and_never_part_of_a_command_line() {
        let path = Path::new("Receipt & Bill (1).pdf");
        let program = std::env::current_exe().unwrap();
        assert!(valid(&program));
        assert!(!valid(Path::new("relative.exe")));
        let command = command(&program, path).unwrap();
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            [std::path::absolute(path).unwrap().as_os_str()]
        );
    }
}
