//! Touch and keys from Linux input devices (evdev). Each `/dev/input/event*` device is read
//! on its own thread; touches are scaled to panel pixels and keys turned into characters.

use crate::Input;
use crate::sys::{ioctl_value, ioctl_with, ior, iow};
use std::fs::File;
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const ABS_MT_SLOT: u16 = 0x2f;
const ABS_MT_POSITION_X: u16 = 0x35;
const ABS_MT_POSITION_Y: u16 = 0x36;
const BTN_LEFT: u16 = 0x110;
const BTN_TOUCH: u16 = 0x14a;
const KEY_LEFTSHIFT: u16 = 42;
const KEY_RIGHTSHIFT: u16 = 54;

/// `struct input_event` on 64-bit Linux: timeval (16 bytes), type, code, value.
const EVENT_SIZE: usize = 24;

#[repr(C)]
#[derive(Default)]
pub(crate) struct AbsInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

const fn eviocgabs(axis: u16) -> u64 {
    ior::<AbsInfo>(b'E', 0x40 + axis as u8)
}

/// Take a device for Fabric alone, so keys never also reach a console or another program.
const EVIOCGRAB: u64 = iow::<i32>(b'E', 0x90);

/// Turns raw evdev events from one device into touches and characters.
#[derive(Debug, Default)]
pub struct Decoder {
    /// (min, max) of the X and Y axes, if the device has them.
    pub x_range: Option<(i32, i32)>,
    pub y_range: Option<(i32, i32)>,
    /// Panel size that touches are scaled to.
    pub panel: (i32, i32),
    x: i32,
    y: i32,
    /// The multi-touch slot that position events refer to; only the first finger counts.
    slot: i32,
    down: bool,
    shift: bool,
}

fn scale(v: i32, (min, max): (i32, i32), size: i32) -> i32 {
    if max <= min {
        return 0;
    }
    (((v - min) as i64 * (size - 1) as i64) / (max - min) as i64).clamp(0, size as i64 - 1) as i32
}

impl Decoder {
    /// Feed one event. A touch is reported when the finger goes down (at the next sync,
    /// once its position is known); a key when it is pressed.
    pub fn feed(&mut self, ty: u16, code: u16, value: i32) -> Option<Input> {
        match (ty, code) {
            (EV_ABS, ABS_MT_SLOT) => self.slot = value,
            (EV_ABS, ABS_MT_POSITION_X | ABS_MT_POSITION_Y) if self.slot != 0 => {}
            (EV_ABS, ABS_X | ABS_MT_POSITION_X) => self.x = value,
            (EV_ABS, ABS_Y | ABS_MT_POSITION_Y) => self.y = value,
            (EV_KEY, BTN_TOUCH | BTN_LEFT) => self.down = value == 1,
            (EV_KEY, KEY_LEFTSHIFT | KEY_RIGHTSHIFT) => self.shift = value != 0,
            (EV_KEY, k) if value == 1 => return key_name(k, self.shift).map(Input::Key),
            (EV_SYN, 0) if self.down => {
                self.down = false;
                let (xr, yr) = (self.x_range?, self.y_range?);
                return Some(Input::Touch {
                    x: scale(self.x, xr, self.panel.0),
                    y: scale(self.y, yr, self.panel.1),
                });
            }
            _ => {}
        }
        None
    }
}

/// US keyboard layout: the text a key types, or its name for Enter and Backspace.
pub fn key_name(code: u16, shift: bool) -> Option<String> {
    const ROWS: [(u16, &str, &str); 4] = [
        (2, "1234567890-=", "!@#$%^&*()_+"),
        (16, "qwertyuiop[]", "QWERTYUIOP{}"),
        (30, "asdfghjkl;'`", "ASDFGHJKL:\"~"),
        (44, "zxcvbnm,./", "ZXCVBNM<>?"),
    ];
    match code {
        28 => return Some("Enter".into()),
        14 => return Some("Backspace".into()),
        57 => return Some(" ".into()),
        _ => {}
    }
    ROWS.iter().find_map(|&(start, plain, shifted)| {
        let i = code.checked_sub(start)? as usize;
        let row = if shift { shifted } else { plain };
        row.chars().nth(i).map(String::from)
    })
}

/// Start reading every input device in `dir`; touches are scaled to `panel`.
pub fn open_all(dir: &str, panel: (i32, i32)) -> io::Result<Receiver<Input>> {
    let (tx, rx) = channel();
    let mut found = 0;
    // A screen with no touch or keys (a TV with no remote yet) still shows Fabric.
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    for entry in entries {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with("event") {
            continue;
        }
        if let Ok(file) = File::open(entry.path()) {
            found += 1;
            if let Err(e) = ioctl_value(file.as_raw_fd(), EVIOCGRAB, 1) {
                eprintln!("fabric: could not take {}: {e}", entry.path().display());
            }
            // Some touch panels report only multi-touch axes.
            let dec = Decoder {
                x_range: axis(&file, ABS_X).or_else(|| axis(&file, ABS_MT_POSITION_X)),
                y_range: axis(&file, ABS_Y).or_else(|| axis(&file, ABS_MT_POSITION_Y)),
                panel,
                ..Decoder::default()
            };
            let tx = tx.clone();
            thread::spawn(move || read_device(file, dec, tx));
        }
    }
    if found == 0 {
        eprintln!("fabric: no input devices in {dir}; showing screens only");
    }
    Ok(rx)
}

fn axis(file: &File, code: u16) -> Option<(i32, i32)> {
    let mut info = AbsInfo::default();
    ioctl_with(file.as_raw_fd(), eviocgabs(code), &mut info).ok()?;
    (info.maximum > info.minimum).then_some((info.minimum, info.maximum))
}

fn read_device(mut file: File, mut dec: Decoder, tx: Sender<Input>) {
    let mut buf = [0u8; EVENT_SIZE * 64];
    while let Ok(n) = file.read(&mut buf) {
        if n == 0 {
            return;
        }
        for ev in buf[..n].chunks_exact(EVENT_SIZE) {
            let (ty, code, value) = parse(ev);
            if let Some(input) = dec.feed(ty, code, value)
                && tx.send(input).is_err()
            {
                return;
            }
        }
    }
}

/// Type, code and value of one raw `input_event`.
pub fn parse(ev: &[u8]) -> (u16, u16, i32) {
    let ty = u16::from_ne_bytes([ev[16], ev[17]]);
    let code = u16::from_ne_bytes([ev[18], ev[19]]);
    let value = i32::from_ne_bytes([ev[20], ev[21], ev[22], ev[23]]);
    (ty, code, value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(ty: u16, code: u16, value: i32) -> Vec<u8> {
        let mut v = vec![0u8; 16];
        v.extend_from_slice(&ty.to_ne_bytes());
        v.extend_from_slice(&code.to_ne_bytes());
        v.extend_from_slice(&value.to_ne_bytes());
        v
    }

    #[test]
    fn layout_and_ioctl_match_the_kernel() {
        assert_eq!(size_of::<AbsInfo>(), 24);
        assert_eq!(eviocgabs(ABS_X), 0x8018_4540);
        assert_eq!(EVIOCGRAB, 0x4004_4590);
        assert_eq!(parse(&raw(EV_ABS, ABS_Y, -7)), (EV_ABS, ABS_Y, -7));
    }

    #[test]
    fn a_tap_on_a_touchscreen_becomes_a_panel_touch() {
        let mut d = Decoder {
            x_range: Some((0, 1079)),
            y_range: Some((0, 2279)),
            panel: (1080, 2280),
            ..Decoder::default()
        };
        let mut out = vec![];
        for (t, c, v) in [
            (EV_KEY, BTN_TOUCH, 1),
            (EV_ABS, ABS_MT_POSITION_X, 540),
            (EV_ABS, ABS_MT_POSITION_Y, 2000),
            (EV_SYN, 0, 0),
            (EV_ABS, ABS_MT_POSITION_X, 600),
            (EV_SYN, 0, 0),
            (EV_KEY, BTN_TOUCH, 0),
            (EV_SYN, 0, 0),
        ] {
            out.extend(d.feed(t, c, v));
        }
        assert_eq!(
            out,
            vec![Input::Touch { x: 540, y: 2000 }],
            "one touch per finger-down, moves ignored"
        );
    }

    #[test]
    fn touch_axes_scale_to_the_panel() {
        assert_eq!(scale(0, (0, 4095), 1080), 0);
        assert_eq!(scale(4095, (0, 4095), 1080), 1079);
        assert_eq!(scale(2048, (0, 4095), 1080), 539);
        assert_eq!(scale(9999, (0, 4095), 100), 99);
        assert_eq!(scale(5, (3, 3), 100), 0);
    }

    #[test]
    fn keys_type_text_with_shift() {
        let mut d = Decoder::default();
        let typed: Vec<_> = [
            (EV_KEY, 35, 1),
            (EV_KEY, 35, 0),
            (EV_KEY, KEY_LEFTSHIFT, 1),
            (EV_KEY, 23, 1),
            (EV_KEY, KEY_LEFTSHIFT, 0),
            (EV_KEY, 57, 1),
            (EV_KEY, 28, 1),
            (EV_KEY, 14, 1),
        ]
        .into_iter()
        .filter_map(|(t, c, v)| d.feed(t, c, v))
        .collect();
        let want = ["h", "I", " ", "Enter", "Backspace"].map(|k| Input::Key(k.into()));
        assert_eq!(typed, want);
        assert_eq!(key_name(11, false).as_deref(), Some("0"));
        assert_eq!(key_name(999, false), None);
    }

    #[test]
    fn a_second_finger_does_not_move_the_touch() {
        let mut d = Decoder {
            x_range: Some((0, 999)),
            y_range: Some((0, 999)),
            panel: (1000, 1000),
            ..Decoder::default()
        };
        let mut out = vec![];
        for (t, c, v) in [
            (EV_ABS, ABS_MT_SLOT, 0),
            (EV_ABS, ABS_MT_POSITION_X, 100),
            (EV_ABS, ABS_MT_POSITION_Y, 200),
            (EV_ABS, ABS_MT_SLOT, 1),
            (EV_ABS, ABS_MT_POSITION_X, 900),
            (EV_ABS, ABS_MT_POSITION_Y, 900),
            (EV_KEY, BTN_TOUCH, 1),
            (EV_SYN, 0, 0),
        ] {
            out.extend(d.feed(t, c, v));
        }
        assert_eq!(out, vec![Input::Touch { x: 100, y: 200 }]);
    }
}
