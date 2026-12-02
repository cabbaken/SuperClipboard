#[cfg(any(feature = "desktop", test))]
mod capture_guard;
#[cfg(feature = "desktop")]
mod caret;
#[cfg(feature = "desktop")]
mod desktop;
mod group;
#[cfg(any(feature = "desktop", test))]
mod idle_reclaim;
#[cfg(any(feature = "desktop", test))]
mod image_preview;
pub mod lan;
mod live_sync;
pub mod models;
#[cfg(feature = "desktop")]
mod native;
#[cfg(any(feature = "desktop", test))]
mod panel_layout;
#[cfg(any(feature = "desktop", all(test, windows)))]
mod publication;
pub mod recovery;
#[cfg(any(feature = "desktop", test))]
mod startup;
pub mod store;
pub mod sync;
pub mod transfer;
#[cfg(any(all(feature = "desktop", target_os = "macos"), test))]
mod tray_icon;
#[cfg(feature = "desktop")]
pub use desktop::run;
