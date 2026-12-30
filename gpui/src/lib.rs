#[cfg(target_os = "android")]
mod artwork;
#[cfg(any(test, target_os = "android"))]
mod layout;
#[cfg(any(test, target_os = "android"))]
mod model;
#[cfg(any(test, target_os = "android"))]
mod playback;
#[cfg(any(test, target_os = "android"))]
mod preference;
#[cfg(any(test, target_os = "android"))]
mod profile;
#[cfg(target_os = "android")]
mod video_bridge;
#[cfg(target_os = "android")]
mod viewer;
