pub mod desktop;
pub mod mpris;
pub mod tray;

pub use mpris::{MprisBridge, MprisCommand, MprisStateUpdate};
pub use tray::{try_activate_existing_instance, TrayBridge, TrayCommand, TrayStateUpdate};
#[cfg(target_os = "linux")]
pub mod activation;
