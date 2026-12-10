#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app_icons;
mod browser_check;
mod checkout;
mod coding;
mod components;
mod device;
mod history;
mod diagnostics;
mod feedback;
#[cfg(any(target_os = "windows", target_os = "macos"))]
mod self_test;
mod web_pages;
mod identity;
mod library;
mod next_build;
mod personal_library;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod onboarding_ui;
mod own_keys;
mod stock_codex;
#[cfg(target_os = "macos")]
mod mac_ui;
#[cfg(target_os = "macos")]
mod mac_keychain;
#[cfg(target_os = "windows")]
mod windows_ui;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const CHANGELOG: &str = "Staff and students can install the Codex CLI and code from Classroom in an approved local project folder. Existing workspace permissions and model limits apply.";

fn main() {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    if std::env::args_os().any(|arg| arg == "--fetch-reports") {
        let code = match feedback::fetch_reports() {
            Ok(_) => 0,
            Err(error) => { diagnostics::log(&format!("fetch-reports: {error}")); 1 }
        };
        std::process::exit(code);
    }
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    if let Some(arg) = std::env::args_os().find(|arg| arg == "--self-test" || arg == "--self-test-full") {
        std::process::exit(self_test::run_from_command_line(arg == "--self-test-full"));
    }
    #[cfg(target_os = "windows")]
    let result = windows_ui::run();
    #[cfg(target_os = "macos")]
    let result = mac_ui::run();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let result: Result<(), String> = Err("Use a supported native Windows or macOS build.".into());

    if let Err(message) = result {
        #[cfg(not(target_os = "windows"))]
        eprintln!("{message}");
        #[cfg(target_os = "windows")]
        let _ = message;
        std::process::exit(1);
    }
}
