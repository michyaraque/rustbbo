#[cfg_attr(windows, path = "registry.rs")]
#[cfg_attr(target_os = "macos", path = "launch_services.rs")]
#[cfg_attr(not(any(windows, target_os = "macos")), path = "desktop_entry.rs")]
mod handler;
mod mailbox;
#[cfg(unix)]
mod programs;

pub use self::handler::{claim, is_claimed, is_supported, release};
pub use self::mailbox::{Mailbox, deliver};
