use std::{path::Path, process::Command};

pub(crate) fn valid(program: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        program.is_absolute()
            && matches!(program.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
            && program
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    }
    #[cfg(not(windows))]
    program.is_absolute()
}

pub(crate) fn prepare(program: &Path) -> Command {
    let command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = command;
        command.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);
        command
    }
    #[cfg(not(windows))]
    command
}

pub(crate) fn wait(
    child: &mut std::process::Child,
    timeout: std::time::Duration,
    poll: std::time::Duration,
) -> std::io::Result<std::process::ExitStatus> {
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) if started.elapsed() < timeout => std::thread::sleep(poll),
            failure => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(failure
                    .err()
                    .unwrap_or_else(|| std::io::ErrorKind::TimedOut.into()));
            }
        }
    }
}
