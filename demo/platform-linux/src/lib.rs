//! Fabric demo platform layer for Linux.
//!
//! Gives the device program a panel to draw on (DRM/KMS dumb buffer) and a stream of
//! touches and key presses (evdev). Only this crate uses Linux interfaces directly, so a
//! different kernel later replaces this crate and nothing else (ADR 0001).

pub mod evdev;
pub mod kms;
mod sys;

/// Process-level calls an init (PID 1) needs.
pub mod process {
    pub use crate::sys::{mount_fs, mount_read_only, pid, reap_children, set_hostname};
}

/// A touch in panel pixels, or a key the person typed.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Touch { x: i32, y: i32 },
    Key(String),
}
