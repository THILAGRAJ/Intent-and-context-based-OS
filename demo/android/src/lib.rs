//! Fabric on an Android phone, with Android left in place (the Nokia 5.4, whose bootloader
//! cannot be unlocked).
//!
//! The shell is as thin as Android allows: Android's own `NativeActivity` loads this
//! library, hands it a window and an input queue, and everything else is the shared device
//! core (`fabric_device`): the secure link to the hub, the Rust renderer, transitions and
//! ripples. There is no Java or Kotlin code. The same core runs on the Linux device images,
//! so a phone with Fabric as its whole OS stays possible later.
//!
//! Settings live in the app's files folder on the phone,
//! `/sdcard/Android/data/dev.fabric.phone/files`: `keys/` is this phone's pairing (made by
//! `fabric-keys pair`), and `hub` holds the hub's address (`host:port`).

use std::path::{Path, PathBuf};

#[cfg(target_os = "android")]
mod activity;

/// A renderer pixel (0xRRGGBB) as an RGBX_8888 window pixel (bytes R, G, B, X in memory).
pub fn rgbx(p: u32) -> u32 {
    0xff00_0000 | (p & 0xff) << 16 | (p & 0xff00) | (p >> 16) & 0xff
}

/// The pairing folder and the hub's address, from the app's files folder.
pub fn settings(files: &Path) -> (PathBuf, String) {
    let hub = std::fs::read_to_string(files.join("hub"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("127.0.0.1:{}", fabric_link::DEFAULT_PORT));
    (files.join("keys"), hub)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_are_reordered_for_the_window() {
        let p = rgbx(0x12_34_56);
        assert_eq!(p.to_le_bytes(), [0x12, 0x34, 0x56, 0xff]);
    }

    #[test]
    fn settings_come_from_the_files_folder() {
        let dir = std::env::temp_dir().join(format!("fabric-android-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let (keys, hub) = settings(&dir);
        assert_eq!(keys, dir.join("keys"));
        assert!(hub.starts_with("127.0.0.1:"), "no hub file: this phone");
        std::fs::write(dir.join("hub"), "192.168.1.20:7879\n").unwrap();
        assert_eq!(settings(&dir).1, "192.168.1.20:7879");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
