//! Keep CLI fixtures independent of the desktop and any connected terminal.

mod process;

pub(crate) fn client() -> std::process::Command {
    let mut client = process::background(env!("CARGO_BIN_EXE_scanna"));
    client.env("SCANNA_HEADLESS", "true");
    #[cfg(target_os = "linux")]
    for display in ["DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET"] {
        client.env_remove(display);
    }
    client
}
