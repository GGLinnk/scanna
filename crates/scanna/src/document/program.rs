use std::{path::Path, process::Command};

pub(super) fn valid(program: &Path) -> bool {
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

pub(super) fn prepare(program: &Path) -> Command {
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
