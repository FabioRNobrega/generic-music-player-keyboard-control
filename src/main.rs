mod backup;
mod cli;
#[cfg(target_os = "linux")]
mod kde;
mod macos;
mod planner;
mod platform;
mod registry;
mod shortcuts;

use registry::{Result, ShortcutRegistry};
use std::process::ExitCode;

/// The shortcut backend for this OS.
fn connect() -> Result<Box<dyn ShortcutRegistry>> {
    #[cfg(target_os = "linux")]
    return Ok(Box::new(kde::KdeRegistry::connect()?));
    #[cfg(target_os = "macos")]
    return Ok(Box::new(macos::MacRegistry::connect()?));
    #[allow(unreachable_code)]
    Err("no shortcut backend for this OS".into())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).cloned().unwrap_or_default();

    // Hidden: the background agent started by launchd (macOS only).
    #[cfg(target_os = "macos")]
    if cmd == "agent" {
        return macos::agent::main(&args[2..]);
    }

    if !matches!(cmd.as_str(), "install" | "uninstall" | "status") {
        eprintln!("{}", cli::USAGE);
        return ExitCode::from(2);
    }
    if let Err(why) = platform::Platform::detect().check_supported() {
        eprintln!("global-media-shortcuts: {why} No changes made.");
        return ExitCode::from(3);
    }
    let backend = shortcuts::current_backend();
    let bindings = shortcuts::bindings(backend);
    let result = connect().and_then(|mut reg| {
        let store = backup::Store::default_location();
        match cmd.as_str() {
            "install" => cli::install(reg.as_mut(), &store, bindings, backend).map(|_| true),
            "uninstall" => cli::uninstall(reg.as_mut(), &store, bindings, backend).map(|_| true),
            _ => cli::status(reg.as_ref(), bindings, backend),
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
