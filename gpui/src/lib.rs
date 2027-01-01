#![cfg(any(
    test,
    target_os = "android",
    all(target_os = "windows", feature = "windows-preview")
))]

mod accounts;
#[cfg(any(
    target_os = "android",
    all(target_os = "windows", feature = "windows-preview")
))]
mod artwork;
mod audio;
mod catalog;
mod chat;
mod combinations;
mod diagnostics;
mod following;
mod gestures;
mod grid;
mod history;
mod layout;
mod model;
mod monitor;
mod placement;
mod playback;
mod policy;
mod preference;
mod profile;
mod rotation;
mod snapshot;
mod transfer;
#[cfg(target_os = "android")]
mod video_bridge;
#[cfg(any(
    target_os = "android",
    all(target_os = "windows", feature = "windows-preview")
))]
mod viewer;

#[cfg(all(target_os = "windows", feature = "windows-preview"))]
#[path = "preview_bridge.rs"]
mod video_bridge;
#[cfg(all(target_os = "windows", feature = "windows-preview"))]
pub use viewer::desktop::run_preview;

#[cfg(all(windows, feature = "preview-probe"))]
pub use viewer::desktop::probe::run as run_probe;
