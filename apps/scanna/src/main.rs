#![cfg_attr(
    all(windows, feature = "desktop", not(debug_assertions)),
    windows_subsystem = "windows"
)]
#![forbid(unsafe_code)]

mod cli;

use clap::Parser;
use cli::Arguments;
#[cfg(feature = "desktop")]
use scanna_app::desktop;

fn main() -> std::process::ExitCode {
    let result = run();
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    if let count @ 1.. = scanna::stuck_driver_threads() {
        cli::diagnostic(format_args!(
            "Scanner driver calls still blocked at exit: {count}"
        ));
    }
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) if error.is::<cli::capture::Interrupted>() => {
            cli::diagnostic(format_args!("Scanna: {error:#}"));
            std::process::ExitCode::from(130)
        }
        Err(error) => {
            cli::diagnostic(format_args!("Scanna: {error:#}"));
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> anyhow::Result<()> {
    let arguments = Arguments::parse();
    arguments
        .airscan_timeouts()
        .unwrap_or_else(|error| error.exit())
        .apply();
    if matches!(arguments.command, Some(cli::Command::ModelWorker)) {
        return cli::run(arguments);
    }
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    if matches!(arguments.command, Some(cli::Command::SaneWorker)) {
        return cli::run(arguments);
    }
    arguments
        .page_limits()
        .unwrap_or_else(|error| error.exit())
        .apply();
    arguments
        .scan_limits()
        .unwrap_or_else(|error| error.exit())
        .apply();
    let executable = std::env::current_exe()?;
    scanna::ModelWorker::enable(&executable)?;
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    {
        arguments
            .sane_page_limit()
            .unwrap_or_else(|error| error.exit())
            .apply();
        let (direct, isolated) = arguments.scanner_timeouts();
        direct.install()?;
        scanna::SaneWorker::enable_with_queries(&executable, isolated)?;
    }
    if arguments.command.is_some() && (!arguments.images.is_empty() || arguments.export.is_some()) {
        use clap::CommandFactory;
        Arguments::command()
            .error(
                clap::error::ErrorKind::ArgumentConflict,
                "Pass images and export options after the selected command",
            )
            .exit();
    }
    if !arguments.requests_desktop() {
        return cli::run(arguments);
    }
    #[cfg(not(feature = "desktop"))]
    anyhow::bail!("This build has no desktop. Use --help for scanning and export commands.");
    #[cfg(feature = "desktop")]
    {
        use eframe::egui;
        arguments.configure_scanner()?;
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size(desktop::WINDOW_SIZE)
                .with_min_inner_size(desktop::MIN_WINDOW_SIZE)
                .with_decorations(false)
                .with_drag_and_drop(true),
            ..Default::default()
        };
        eframe::run_native(
            desktop::APPLICATION_NAME,
            options,
            Box::new(move |creation| {
                Ok(Box::new(desktop::Workspace::with_config(
                    creation,
                    arguments.images,
                    arguments.config,
                )))
            }),
        )
        .map_err(|error| anyhow::anyhow!("{error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn every_client_argument_has_a_scanna_environment_binding() {
        use clap::CommandFactory;
        fn check(command: &clap::Command) {
            for arg in command.get_arguments() {
                let key = arg.get_env().and_then(|s| s.to_str()).unwrap_or_default();
                assert!(
                    key.starts_with("SCANNA_"),
                    "{} {}",
                    command.get_name(),
                    arg.get_id()
                );
                assert!(arg.is_hide_env_values_set(), "{key}");
            }
            command.get_subcommands().for_each(check);
        }
        check(&Arguments::command());
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[test]
    fn the_sane_override_leaves_direct_transfers_and_queries_unchanged() {
        use std::time::Duration;
        let mut options = Arguments::try_parse_from([
            "scanna",
            "--driver-query-seconds",
            "0",
            "devices",
            "--driver-idle-seconds",
            "43",
            "--sane-idle-seconds",
            "0",
        ])
        .unwrap();
        let (direct, isolated) = options.scanner_timeouts();
        assert_eq!(direct.query, Duration::ZERO);
        assert_eq!(direct.idle, Duration::from_secs(43));
        assert_eq!(isolated, Duration::ZERO);
        options.sane_idle_seconds = None;
        assert_eq!(options.scanner_timeouts(), (direct, direct.idle));
    }

    #[test]
    fn opening_images_still_defaults_to_the_desktop() {
        let options = Arguments::try_parse_from(["scanna", "a.png", "b.jpg"]).unwrap();
        assert!(options.requests_desktop());
        assert_eq!(
            options.images,
            vec![PathBuf::from("a.png"), PathBuf::from("b.jpg")]
        );
    }

    #[test]
    fn headless_input_cannot_fall_back_to_the_desktop() {
        for input in [None, Some("scan.png")] {
            let args = ["scanna", "--headless"].into_iter().chain(input);
            let options = Arguments::try_parse_from(args).unwrap();
            assert!(!options.requests_desktop());
            let error = cli::run(options).unwrap_err();
            assert!(error.to_string().contains("requires a command or --export"));
        }
    }

    #[test]
    fn headless_export_requires_at_least_one_input() {
        assert!(Arguments::try_parse_from(["scanna", "--export", "empty.pdf"]).is_err());
    }
}
