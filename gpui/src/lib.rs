#[cfg(target_os = "android")]
mod artwork;
#[cfg(any(test, target_os = "android"))]
mod layout;
#[cfg(any(test, target_os = "android"))]
mod model;
#[cfg(any(test, target_os = "android"))]
mod preference;
#[cfg(target_os = "android")]
mod viewer;
