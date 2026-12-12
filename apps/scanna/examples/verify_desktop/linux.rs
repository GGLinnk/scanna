//! Verify the local display server before winit can create a window.

use anyhow::{Context, Result, bail, ensure};
use rustix::net::sockopt::socket_peercred;
use std::{
    env, fs,
    io::ErrorKind,
    os::{
        linux::net::SocketAddrExt,
        unix::net::{SocketAddr, UnixStream},
    },
    path::{Path, PathBuf},
};

pub(super) fn verify() -> Result<()> {
    ensure!(
        env::var_os("WAYLAND_SOCKET").is_none(),
        "Unset WAYLAND_SOCKET to avoid an inherited display connection"
    );
    match (env::var_os("DISPLAY"), env::var_os("WAYLAND_DISPLAY")) {
        (Some(display), None) => x11(display.to_str().context("Invalid X11 display name")?),
        (None, Some(display)) => {
            let path = Path::new(&display);
            let socket = if path.is_absolute() {
                path.to_owned()
            } else {
                let runtime = env::var_os("XDG_RUNTIME_DIR").context("Missing XDG_RUNTIME_DIR")?;
                PathBuf::from(runtime).join(path)
            };
            ensure!(
                socket.is_absolute(),
                "Expected an absolute Wayland socket path"
            );
            let stream = UnixStream::connect(socket).context("Connect to the Wayland socket")?;
            let server = peer(&stream, "weston")?;
            let args = fs::read(server.join("cmdline")).context("Read the Weston backend")?;
            ensure!(headless(&args), "Weston needs an explicit headless backend");
            Ok(())
        }
        (Some(_), Some(_)) => bail!("Set only one of DISPLAY and WAYLAND_DISPLAY"),
        (None, None) => bail!("Start Xvfb or headless Weston on a private display"),
    }
}

fn peer(stream: &UnixStream, expected: &str) -> Result<PathBuf> {
    let owner = socket_peercred(stream).context("Identify the display socket owner")?;
    let server = Path::new("/proc").join(owner.pid.as_raw_pid().to_string());
    let executable = fs::read_link(server.join("exe")).context("Identify the display server")?;
    ensure!(
        executable.file_name() == Some(expected.as_ref()),
        "Expected a private {expected} display"
    );
    Ok(server)
}

fn x11(display: &str) -> Result<()> {
    let local = display
        .strip_prefix(':')
        .context("Expected a local Xvfb display")?;
    let number = match local.split_once('.') {
        Some((number, screen)) => {
            screen.parse::<u16>().context("Invalid X11 screen number")?;
            number
        }
        None => local,
    };
    let display = number
        .parse::<u16>()
        .context("Invalid X11 display number")?;
    let path = format!("/tmp/.X11-unix/X{display}");
    let abstract_address = SocketAddr::from_abstract_name(path.as_bytes())?;
    let filesystem = SocketAddr::from_pathname(path)?;
    // A private filesystem can coexist with an unrelated abstract socket.
    let mut server = None;
    for address in [abstract_address, filesystem] {
        let stream = match UnixStream::connect_addr(&address) {
            Ok(stream) => stream,
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::ConnectionRefused | ErrorKind::NotFound
                ) =>
            {
                continue;
            }
            Err(error) => return Err(error).context("Connect to the X11 socket"),
        };
        let owner = peer(&stream, "Xvfb")?;
        if let Some(previous) = &server {
            ensure!(previous == &owner, "X11 endpoints disagree");
        }
        server = Some(owner);
    }
    ensure!(server.is_some(), "No Xvfb socket for display {display}");
    Ok(())
}

fn headless(command: &[u8]) -> bool {
    let mut arguments = command.split(|&byte| byte == 0).skip(1);
    let mut found = false;
    while let Some(argument) = arguments.next() {
        let backend = match argument {
            b"--" => break,
            b"--backend" | b"-B" => arguments.next(),
            _ => argument
                .strip_prefix(b"--backend=")
                .or_else(|| argument.strip_prefix(b"-B")),
        };
        if let Some(name) = backend {
            if found || !matches!(name, b"headless" | b"headless-backend.so") {
                return false;
            }
            found = true;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_single_explicit_headless_backend_qualifies() {
        for command in [
            &b"weston\0--backend=headless-backend.so\0"[..],
            b"weston\0-B\0headless\0--idle-time=0\0",
        ] {
            assert!(headless(command));
        }
        for command in [
            &b"weston\0"[..],
            b"weston\0--socket=headless\0",
            b"weston\0--\0--backend=headless\0",
            b"weston\0--backend=rdp-backend.so\0",
            b"weston\0--backend=headless,drm\0",
            b"weston\0-Bheadless\0--backend=x11\0",
        ] {
            assert!(!headless(command));
        }
    }

    #[test]
    fn a_local_socket_or_a_remote_x_server_cannot_prove_isolation() -> Result<()> {
        let (client, _server) = UnixStream::pair()?;
        assert!(peer(&client, "Xvfb").is_err());
        assert!(peer(&client, "weston").is_err());
        assert!(x11("localhost:0").is_err());
        Ok(())
    }

    #[test]
    #[ignore = "Requires a private Xvfb or headless Weston display"]
    fn verify_private_display_without_opening_windows() -> Result<()> {
        verify()
    }
}
