//! Check the current checkout using local Cargo processes and synthetic data.

#![forbid(unsafe_code)]

#[path = "../tests/support/process.rs"]
mod process;

use anyhow::{Context, Result, ensure};
use clap::Parser;
use std::{path::PathBuf, process::Command};

#[derive(Parser)]
struct Check {
    /// Also lint this installed cross target. Repeat for more targets.
    #[arg(long = "target", value_name = "TRIPLE")]
    targets: Vec<String>,
    /// Run console and library checks on a host without a desktop session.
    #[arg(long)]
    console_only: bool,
    /// Also run native scenarios on an isolated desktop.
    #[arg(long, conflicts_with = "console_only")]
    isolated_desktop: bool,
    /// Exercise the SANE test driver and a stopped private print queue on Linux.
    #[cfg(target_os = "linux")]
    #[arg(long)]
    linux_drivers: bool,
    /// Check a trusted Windows SANE DLL with an empty backend list.
    #[cfg(windows)]
    #[arg(long, value_name = "ABSOLUTE_DLL_PATH")]
    sane_library: Option<PathBuf>,
}

fn cargo(subcommand: &str) -> Command {
    let mut command = process::background(env!("CARGO"));
    command.args([subcommand, "--manifest-path", "Cargo.toml"]);
    command
}

fn run(command: &mut Command) -> Result<()> {
    eprintln!("Running {command:?}");
    let status = command.status().context("Start local Cargo check")?;
    ensure!(status.success(), "Local check failed with {status}");
    Ok(())
}

#[test]
fn normal_checks_do_not_open_windows() {
    for options in [
        vec![],
        vec!["--console-only"],
        vec!["--target", "aarch64-apple-darwin"],
    ] {
        let args = std::iter::once("verify_local").chain(options);
        assert!(!Check::try_parse_from(args).unwrap().isolated_desktop);
    }
    assert!(
        Check::try_parse_from(["verify_local", "--isolated-desktop"])
            .unwrap()
            .isolated_desktop
    );
    assert!(
        Check::try_parse_from(["verify_local", "--console-only", "--isolated-desktop"]).is_err()
    );
}

fn main() -> Result<()> {
    let check = Check::parse();
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::env::set_current_dir(&workspace).context("Open the workspace root")?;
    run(cargo("fmt").args(["--all", "--check"]))?;

    let features = if check.console_only {
        "--no-default-features"
    } else {
        "--all-features"
    };
    for target in std::iter::once(None).chain(check.targets.iter().map(Some)) {
        let mut lint = cargo("clippy");
        lint.args(["--locked", "--workspace", "--all-targets", features]);
        if let Some(target) = target {
            lint.arg("--target").arg(target);
        }
        run(lint.args(["--", "-D", "warnings"]))?;
    }

    run(cargo("doc").env("RUSTDOCFLAGS", "-D warnings").args([
        "--workspace",
        "--locked",
        "--no-deps",
        "--document-private-items",
        features,
    ]))?;
    run(cargo("doc")
        .env("RUSTDOCFLAGS", "-D warnings -D missing-docs")
        .args(["--lib", "--workspace", "--locked", "--no-deps", features]))?;
    run(cargo("test").args(["--workspace", "--release", "--locked", features]))?;
    if !check.console_only {
        run(cargo("test").args([
            "--release",
            "--locked",
            "-p",
            "scanna-app",
            "--no-default-features",
        ]))?;
    }
    #[cfg(windows)]
    if let Some(library) = &check.sane_library {
        let config = tempfile::tempdir().context("Create isolated SANE configuration")?;
        std::fs::write(config.path().join("dll.conf"), [])?;
        std::fs::write(
            config.path().join("library.txt"),
            library.to_str().context("DLL path encoding")?,
        )?;
        run(cargo("test").env("SANE_CONFIG_DIR", config.path()).args([
            "--release",
            "--locked",
            "-p",
            "scanna",
            "--lib",
            "scanner::sane::windows::tests::enumerate_twice_with_an_empty_backend_list",
            "--",
            "--exact",
            "--ignored",
        ]))?;
    }
    #[cfg(target_os = "linux")]
    if check.linux_drivers {
        for features in ["--no-default-features", "--all-features"] {
            if check.console_only && features == "--all-features" {
                continue;
            }
            run(cargo("test").args([
                "--release",
                "--locked",
                "-p",
                "scanna-app",
                features,
                "--test",
                "sane",
                "--test",
                "cups",
                "--",
                "--ignored",
            ]))?;
        }
    }

    if check.isolated_desktop {
        for compact in [false, true] {
            let folder = if compact {
                "native-compact"
            } else {
                "native-wide"
            };
            let output = std::env::var_os("CARGO_TARGET_DIR")
                .map_or_else(|| PathBuf::from("target"), PathBuf::from)
                .join(folder);
            let mut scenario = cargo("run");
            scenario
                .args([
                    "--release",
                    "--locked",
                    "-p",
                    "scanna-app",
                    "--example",
                    "verify_desktop",
                    "--",
                    "--isolated-desktop",
                ])
                .arg(output);
            if compact {
                scenario.arg("--compact");
            }
            run(&mut scenario)?;
        }
    }
    if !check.isolated_desktop {
        println!("Native window scenarios were not requested.");
    }
    println!(
        "Local checks passed on {} {}.",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    Ok(())
}
