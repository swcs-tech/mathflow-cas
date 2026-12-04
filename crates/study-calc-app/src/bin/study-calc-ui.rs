//! Runs the calculator's desktop shell on the machine's own UI backend.
//!
//! The CLI (`study-calc`) stays the engine's entry point — it is what the goldens
//! and the oracle sessions use. This binary is the app.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
use nsh_platform_linux as platform;
#[cfg(target_os = "macos")]
use nsh_platform_macos as platform;
#[cfg(target_os = "windows")]
use nsh_platform_windows as platform;

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn main() -> impl std::process::Termination {
    env_logger::init();
    platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<study_calc_ui::App>()),
        platform::AppOptions {
            title: "study-calc".to_owned(),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            app_id: "com.example.studycalc".to_owned(),
            size: (1180, 660),
            ..Default::default()
        },
    )
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn main() {
    eprintln!("run this on macOS, Windows or Linux");
}
