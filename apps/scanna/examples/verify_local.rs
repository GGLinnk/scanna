//! Check the current checkout using local Cargo processes and synthetic data.

#![forbid(unsafe_code)]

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
    /// Exercise the SANE test driver and a stopped private print queue on Linux.
    #[cfg(target_os = "linux")]
    #[arg(long)]
    linux_drivers: bool,
    /// Check a trusted Windows SANE DLL with an empty backend list.
    #[cfg(windows)]
    #[arg(long, value_name = "ABSOLUTE_DLL_PATH")]
    sane_library: Option<PathBuf>,
}

fn cargo() -> Command {
    Command::new(env!("CARGO"))
}

fn run(command: &mut Command) -> Result<()> {
    eprintln!("Running {command:?}");
    let status = command.status().context("Start local Cargo check")?;
    ensure!(status.success(), "Local check failed with {status}");
    Ok(())
}

fn main() -> Result<()> {
    let check = Check::parse();
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::env::set_current_dir(&workspace).context("Open the workspace root")?;
    run(cargo().args(["fmt", "--all", "--check"]))?;

    let features = if check.console_only {
        "--no-default-features"
    } else {
        "--all-features"
    };
    for target in std::iter::once(None).chain(check.targets.iter().map(Some)) {
        let mut lint = cargo();
        lint.args([
            "clippy",
            "--locked",
            "--workspace",
            "--all-targets",
            features,
        ]);
        if let Some(target) = target {
            lint.arg("--target").arg(target);
        }
        run(lint.args(["--", "-D", "warnings"]))?;
    }

    run(cargo().env("RUSTDOCFLAGS", "-D warnings").args([
        "doc",
        "--workspace",
        "--locked",
        "--no-deps",
        "--document-private-items",
        features,
    ]))?;
    run(cargo()
        .env("RUSTDOCFLAGS", "-D warnings -D missing-docs")
        .args([
            "doc",
            "--lib",
            "--workspace",
            "--locked",
            "--no-deps",
            features,
        ]))?;
    run(cargo().args(["test", "--workspace", "--release", "--locked", features]))?;
    if !check.console_only {
        run(cargo().args([
            "test",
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
        run(cargo().env("SANE_CONFIG_DIR", config.path()).args([
            "test",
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
            run(cargo().args([
                "test",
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

    if !check.console_only {
        for compact in [false, true] {
            let folder = if compact {
                "native-compact"
            } else {
                "native-wide"
            };
            let output = std::env::var_os("CARGO_TARGET_DIR")
                .map_or_else(|| PathBuf::from("target"), PathBuf::from)
                .join(folder);
            let mut scenario = cargo();
            scenario
                .args([
                    "run",
                    "--release",
                    "--locked",
                    "-p",
                    "scanna-app",
                    "--example",
                    "verify_desktop",
                    "--",
                ])
                .arg(output);
            if compact {
                scenario.arg("--compact");
            }
            run(&mut scenario)?;
        }
    }
    println!(
        "Local checks passed on {} {}.",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    Ok(())
}
