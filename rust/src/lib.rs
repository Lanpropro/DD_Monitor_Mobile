//! Platform-independent DD Monitor state. Both frontends use the same implementations.
#![recursion_limit = "256"]
pub mod api;
mod frb_generated;
mod session;

#[path = "../../gpui/src/accounts.rs"]
mod accounts;
#[path = "../../gpui/src/audio.rs"]
mod audio;
#[path = "../../gpui/src/catalog.rs"]
mod catalog;
#[path = "../../gpui/src/chat.rs"]
mod chat;
#[path = "../../gpui/src/combinations.rs"]
mod combinations;
#[path = "../../gpui/src/diagnostics.rs"]
mod diagnostics;
#[path = "../../gpui/src/following.rs"]
mod following;
#[path = "../../gpui/src/gestures.rs"]
mod gestures;
#[path = "../../gpui/src/grid.rs"]
mod grid;
#[path = "../../gpui/src/history.rs"]
mod history;
#[path = "../../gpui/src/layout.rs"]
mod layout;
#[path = "../../gpui/src/model.rs"]
mod model;
#[path = "../../gpui/src/monitor.rs"]
mod monitor;
#[path = "../../gpui/src/placement.rs"]
mod placement;
#[path = "../../gpui/src/playback.rs"]
mod playback;
#[path = "../../gpui/src/policy.rs"]
mod policy;
#[path = "../../gpui/src/preference.rs"]
mod preference;
#[path = "../../gpui/src/profile.rs"]
mod profile;
#[path = "../../gpui/src/rotation.rs"]
mod rotation;
#[path = "../../gpui/src/snapshot.rs"]
mod snapshot;
#[path = "../../gpui/src/transfer.rs"]
mod transfer;
