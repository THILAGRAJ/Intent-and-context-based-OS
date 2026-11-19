//! Pictures that apps give for their activities (a product shot, a video frame, a face).
//!
//! A real app sends its own pictures through its connection. The demo's stand-in apps
//! have theirs bundled here (drawn by `assets/mkimages.py`). Each is a QOI image, sent to a
//! device once, before the first screen that shows it. Pictures are never part of what
//! the AI composer sees.

/// The bytes of a picture by name, if an app has given one by that name.
pub fn get(name: &str) -> Option<&'static [u8]> {
    match name {
        "shoe" => Some(include_bytes!("../assets/shoe.qoi")),
        "runner" => Some(include_bytes!("../assets/runner.qoi")),
        "driver" => Some(include_bytes!("../assets/driver.qoi")),
        _ => None,
    }
}
