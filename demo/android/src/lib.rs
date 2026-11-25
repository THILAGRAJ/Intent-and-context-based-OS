//! Fabric on an Android phone, with Android left in place (the Nokia 5.4, whose bootloader
//! cannot be unlocked).
//!
//! The shell is as thin as Android allows: Android's own `NativeActivity` loads this
//! library, hands it a window and an input queue, and everything else is the shared device
//! core (`fabric_device`): the secure link to the hub, the Rust renderer, transitions and
//! ripples. There is no Java or Kotlin code: the phone's calendar and alarms are reached
//! through JNI to Android's own framework classes (`jni`, `tools`). The same core runs on the Linux device images,
//! so a phone with Fabric as its whole OS stays possible later.
//!
//! Settings are dropped into the app's shared files folder on the phone,
//! `/sdcard/Android/data/<app id>/files` (`dev.fabric.phone.latest` for the latest build):
//! `keys/` is this phone's pairing (made by
//! `fabric-keys pair`), and `hub` holds the hub's address (`host:port`). On start the app
//! moves the keys into its private folder (owner-only files) and deletes the shared copy,
//! because other apps and anyone with USB access can read the shared folder.

use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

#[cfg(target_os = "android")]
mod activity;
// The phone's own tools, through JNI to Android's framework. They build everywhere so the
// pure parts are tested on the hub's computer; only Android calls them.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod jni;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod player;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod tools;

/// A renderer pixel (0xRRGGBB) as an RGBX_8888 window pixel (bytes R, G, B, X in memory).
pub fn rgbx(p: u32) -> u32 {
    0xff00_0000 | (p & 0xff) << 16 | (p & 0xff00) | (p >> 16) & 0xff
}

/// The text of an Android key press (`AKEYCODE_*`), as the device core names keys:
/// letters, digits, a few marks, "Enter" and "Backspace". Others are left to Android.
pub fn key_text(code: i32, shift: bool) -> Option<String> {
    let c = match code {
        7..=16 => (b'0' + (code - 7) as u8) as char,
        29..=54 => {
            let c = (b'a' + (code - 29) as u8) as char;
            if shift { c.to_ascii_uppercase() } else { c }
        }
        55 => ',',
        56 => '.',
        62 => ' ',
        69 => '-',
        75 => '\'',
        76 => '/',
        77 => '@',
        66 => return Some("Enter".into()),
        67 => return Some("Backspace".into()),
        _ => return None,
    };
    Some(c.to_string())
}

/// The private pairing folder and the hub's address. `shared` is the folder the person
/// pushes settings into, `private` the app's own folder.
pub fn settings(shared: &Path, private: &Path) -> (PathBuf, String) {
    let read = |p: PathBuf| {
        fs::read_to_string(p)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    // Pairing by code saves the hub's address privately; a hand-copied one is the fallback.
    let hub = read(private.join("hub"))
        .or_else(|| read(shared.join("hub")))
        .unwrap_or_else(|| format!("127.0.0.1:{}", fabric_link::DEFAULT_PORT));
    (private.join("keys"), hub)
}

/// Move a pairing pushed into the shared folder into the private one (folder 0700, files
/// 0600), then delete the shared copy. Returns whether there was one to move.
pub fn adopt_keys(shared: &Path, private: &Path) -> io::Result<bool> {
    let from = shared.join("keys");
    let Ok(entries) = fs::read_dir(&from) else {
        return Ok(false);
    };
    let to = private.join("keys");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&to)?;
    for e in entries {
        let e = e?;
        if !e.file_type()?.is_file() {
            continue;
        }
        let data = fs::read(e.path())?;
        let tmp = to.join(".incoming");
        io::Write::write_all(
            &mut fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&tmp)?,
            &data,
        )?;
        fs::rename(&tmp, to.join(e.file_name()))?;
    }
    fs::remove_dir_all(&from)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_become_text() {
        assert_eq!(key_text(29, false).as_deref(), Some("a"));
        assert_eq!(key_text(54, true).as_deref(), Some("Z"));
        assert_eq!(key_text(7, false).as_deref(), Some("0"));
        assert_eq!(key_text(62, false).as_deref(), Some(" "));
        assert_eq!(key_text(66, false).as_deref(), Some("Enter"));
        assert_eq!(key_text(67, false).as_deref(), Some("Backspace"));
        assert_eq!(key_text(4, false), None, "back stays with Android");
    }

    #[test]
    fn pixels_are_reordered_for_the_window() {
        let p = rgbx(0x12_34_56);
        assert_eq!(p.to_le_bytes(), [0x12, 0x34, 0x56, 0xff]);
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fabric-android-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn settings_come_from_the_files_folders() {
        let (shared, private) = (temp("shared"), temp("private"));
        let (keys, hub) = settings(&shared, &private);
        assert_eq!(
            keys,
            private.join("keys"),
            "keys are read only from the private folder"
        );
        assert!(hub.starts_with("127.0.0.1:"), "no hub file: this phone");
        fs::write(shared.join("hub"), "192.168.1.20:7879\n").unwrap();
        assert_eq!(settings(&shared, &private).1, "192.168.1.20:7879");
        fs::write(private.join("hub"), "10.0.0.5:7879").unwrap();
        assert_eq!(
            settings(&shared, &private).1,
            "10.0.0.5:7879",
            "the address saved by pairing wins"
        );
    }

    #[test]
    fn pushed_keys_move_to_the_private_folder() {
        use std::os::unix::fs::PermissionsExt;
        let (shared, private) = (temp("shared2"), temp("private2"));
        assert!(
            !adopt_keys(&shared, &private).unwrap(),
            "nothing pushed yet"
        );
        fs::create_dir_all(shared.join("keys")).unwrap();
        fs::write(shared.join("keys/device.secret"), "secret").unwrap();
        fs::write(shared.join("keys/hub.public"), "public").unwrap();
        assert!(adopt_keys(&shared, &private).unwrap());
        assert!(!shared.join("keys").exists(), "the shared copy is gone");
        let secret = private.join("keys/device.secret");
        assert_eq!(fs::read_to_string(&secret).unwrap(), "secret");
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&secret), 0o600);
        assert_eq!(mode(&private.join("keys")), 0o700);
        assert_eq!(
            fs::read_to_string(private.join("keys/hub.public")).unwrap(),
            "public"
        );
    }
}
