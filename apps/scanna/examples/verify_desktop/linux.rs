//! Match each possible display endpoint to one headless server without connecting to it.

use anyhow::{Context, Result, bail, ensure};
use procfs::{
    net::{self, UnixState},
    process::{self, FDTarget, Process},
};
use std::{
    env, fs,
    os::unix::fs::{FileTypeExt, MetadataExt},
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
            let server = owner(&socket, None, "weston")?;
            let args = server.cmdline().context("Read the Weston backend")?;
            ensure!(
                headless(args.iter().map(String::as_str)),
                "Weston needs an explicit headless backend"
            );
            Ok(())
        }
        (Some(_), Some(_)) => bail!("Set only one of DISPLAY and WAYLAND_DISPLAY"),
        (None, None) => bail!("Start Xvfb or headless Weston on a private display"),
    }
}

fn owner(socket: &Path, abstract_name: Option<&Path>, expected: &str) -> Result<Process> {
    let endpoints = net::unix().context("Read the local display socket table")?;
    let mut filesystem = None;
    let mut abstract_socket = None;
    for entry in endpoints {
        let Some(name) = entry.path else { continue };
        if entry.state != UnixState::UNCONNECTED {
            continue;
        }
        let endpoint = if name == socket {
            &mut filesystem
        } else if Some(name.as_path()) == abstract_name {
            &mut abstract_socket
        } else {
            continue;
        };
        ensure!(
            endpoint.replace(entry.inode).is_none(),
            "Multiple servers share the display name"
        );
    }

    let visible = socket.try_exists().context("Locate the display socket")?;
    ensure!(
        !visible || filesystem.is_some(),
        "The display socket owner is outside this session"
    );
    ensure!(
        visible || abstract_socket.is_some(),
        "No local {expected} display socket"
    );
    let endpoints: Vec<_> = [filesystem, abstract_socket]
        .into_iter()
        .flatten()
        .collect();
    // Inaccessible processes cannot qualify as a verified owner.
    for server in process::all_processes()
        .context("List local display servers")?
        .flatten()
    {
        let Ok(executable) = server.exe() else {
            continue;
        };
        if executable.file_name() != Some(expected.as_ref()) {
            continue;
        }
        let mut missing = endpoints.clone();
        for descriptor in server
            .fd()
            .context("Check display server sockets")?
            .flatten()
        {
            if let FDTarget::Socket(inode) = descriptor.target {
                missing.retain(|candidate| *candidate != inode);
            }
        }
        if !missing.is_empty() {
            continue;
        }
        if visible {
            same_socket(socket, &server)?;
        }
        return Ok(server);
    }
    bail!("Expected one visible {expected} process to own every display socket")
}

// Private mounts can give unrelated sockets the same absolute name.
fn same_socket(path: &Path, server: &Process) -> Result<()> {
    let root = Path::new("/proc").join(server.pid.to_string()).join("root");
    let local = fs::metadata(path).context("Read the client display socket")?;
    let remote = fs::metadata(root.join(path.strip_prefix("/")?))
        .context("Read the server display socket")?;
    ensure!(
        local.file_type().is_socket() && local.dev() == remote.dev() && local.ino() == remote.ino(),
        "The client and server see different display sockets"
    );
    Ok(())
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
    let abstract_name = format!("@{path}");
    owner(Path::new(&path), Some(Path::new(&abstract_name)), "Xvfb")?;
    Ok(())
}

fn headless<'a>(command: impl Iterator<Item = &'a str>) -> bool {
    let mut arguments = command.skip(1);
    let mut found = false;
    while let Some(argument) = arguments.next() {
        let backend = match argument {
            "--" => break,
            "--backend" | "-B" => arguments.next(),
            _ => argument
                .strip_prefix("--backend=")
                .or_else(|| argument.strip_prefix("-B")),
        };
        if let Some(name) = backend {
            if found || !matches!(name, "headless" | "headless-backend.so") {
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
            "weston\0--backend=headless-backend.so\0",
            "weston\0-B\0headless\0--idle-time=0\0",
        ] {
            assert!(headless(command.split('\0')));
        }
        for command in [
            "weston\0",
            "weston\0--socket=headless\0",
            "weston\0--\0--backend=headless\0",
            "weston\0--backend=rdp-backend.so\0",
            "weston\0--backend=headless,drm\0",
            "weston\0-Bheadless\0--backend=x11\0",
        ] {
            assert!(!headless(command.split('\0')));
        }
    }

    #[test]
    fn a_local_socket_or_a_remote_x_server_cannot_prove_isolation() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let socket = directory.path().join("test-display");
        let _listener = std::os::unix::net::UnixListener::bind(&socket)?;
        let executable = env::current_exe()?;
        let name = executable.file_name().unwrap().to_str().unwrap();
        assert_eq!(owner(&socket, None, name)?.pid as u32, std::process::id());
        assert!(owner(&socket, None, "weston").is_err());
        assert!(x11("localhost:0").is_err());
        // A second listener at the same name must invalidate the original proof.
        fs::remove_file(&socket)?;
        let _other = std::os::unix::net::UnixListener::bind(&socket)?;
        let error = owner(&socket, None, name).unwrap_err();
        assert!(error.to_string().contains("Multiple servers"));
        Ok(())
    }

    #[test]
    #[ignore = "Requires a private Xvfb or headless Weston display"]
    fn verify_private_display_without_opening_windows() -> Result<()> {
        verify()
    }
}
