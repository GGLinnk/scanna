//! Isolate local checks from keyboard input and user deployment settings.

use std::process::{Command, Stdio};

const PREFIX: &[u8] = b"SCANNA_";

pub(crate) fn background(executable: &str) -> Command {
    let mut command = Command::new(executable);
    command.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(winsafe::co::CREATE::NO_WINDOW.raw());
    }
    for (name, _) in std::env::vars_os() {
        if name
            .as_encoded_bytes()
            .get(..PREFIX.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(PREFIX))
        {
            command.env_remove(name);
        }
    }
    command
}
