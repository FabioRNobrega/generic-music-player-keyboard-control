mod backup;
mod cli;
mod kde;
mod planner;
mod platform;
mod registry;
mod shortcuts;

use std::process::ExitCode;

fn main() -> ExitCode {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    if !matches!(cmd.as_str(), "install" | "uninstall" | "status") {
        eprintln!("{}", cli::USAGE);
        return ExitCode::from(2);
    }
    if let Err(why) = platform::Platform::detect().check_supported() {
        eprintln!("global-media-shortcuts: {why} No changes made.");
        return ExitCode::from(3);
    }
    let result = kde::KdeRegistry::connect().and_then(|mut reg| {
        let store = backup::Store::default_location();
        match cmd.as_str() {
            "install" => cli::install(&mut reg, &store).map(|_| true),
            "uninstall" => cli::uninstall(&mut reg, &store).map(|_| true),
            _ => cli::status(&reg),
        }
    });
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("global-media-shortcuts: error: {e}");
            ExitCode::FAILURE
        }
    }
}
