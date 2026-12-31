#[cfg(any(test, target_os = "android"))]
mod accounts;
#[cfg(target_os = "android")]
mod artwork;
#[cfg(any(test, target_os = "android"))]
mod audio;
#[cfg(any(test, target_os = "android"))]
mod catalog;
#[cfg(any(test, target_os = "android"))]
mod chat;
#[cfg(any(test, target_os = "android"))]
mod combinations;
#[cfg(any(test, target_os = "android"))]
mod diagnostics;
#[cfg(any(test, target_os = "android"))]
mod following;
#[cfg(any(test, target_os = "android"))]
mod gestures;
#[cfg(any(test, target_os = "android"))]
mod grid;
#[cfg(any(test, target_os = "android"))]
mod history;
#[cfg(any(test, target_os = "android"))]
mod layout;
#[cfg(any(test, target_os = "android"))]
mod model;
#[cfg(any(test, target_os = "android"))]
mod monitor;
#[cfg(any(test, target_os = "android"))]
mod placement;
#[cfg(any(test, target_os = "android"))]
mod playback;
#[cfg(any(test, target_os = "android"))]
mod policy;
#[cfg(any(test, target_os = "android"))]
mod preference;
#[cfg(any(test, target_os = "android"))]
mod profile;
#[cfg(any(test, target_os = "android"))]
mod rotation;
#[cfg(any(test, target_os = "android"))]
mod snapshot;
#[cfg(any(test, target_os = "android"))]
mod transfer;
#[cfg(target_os = "android")]
mod video_bridge;
#[cfg(target_os = "android")]
mod viewer;
