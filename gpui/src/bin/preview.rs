#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[cfg(target_os = "windows")]
fn main() {
    ddmonitor_gpui::run_preview();
}

#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!("DD preview requires Windows.");
    std::process::exit(1);
}
