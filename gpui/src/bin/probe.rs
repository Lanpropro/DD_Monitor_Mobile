fn main() {
    #[cfg(windows)]
    ddmonitor_gpui::run_probe();
    #[cfg(not(windows))]
    panic!("Windows preview only");
}
