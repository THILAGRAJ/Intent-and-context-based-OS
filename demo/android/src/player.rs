//! A video or stream playing inside Fabric's own screen, at the spot of the activity it
//! belongs to: the site's own embedded player (YouTube's, Twitch's) in a web view floating
//! exactly over that activity's piece, moving and resizing with it as the scene changes.
//!
//! Fabric draws nothing over the player (the sites' terms forbid it); the player's corners
//! are rounded in its own page so it sits in the scene without a hard box. Too small a
//! spot (under 200 by 200) hides the player and the scene shows the activity as usual.
//!
//! Android views must be made on the main thread, so the device core only says what it
//! wants (`want`, `stop`, `places`) and wakes the main thread through a pipe on its
//! looper; `settle` there makes the views match. No Java or Kotlin code of ours.

use std::sync::Mutex;

/// The smallest spot a player may take, in panel pixels (YouTube asks for 200 by 200).
pub const MIN_SIDE: i32 = 200;
/// The page the player is loaded from; Twitch's embed checks it names the same host.
pub const HOST: &str = "phone.fabric.local";

/// Where a piece sits on the panel: x, y, width, height in panel pixels.
pub type Rect = (i32, i32, i32, i32);

#[derive(Default)]
struct Wanted {
    /// The activity the player belongs to (`touch:<spot>` is its piece) and its page.
    play: Option<(String, String)>,
    /// Every piece on screen now, by its touch input.
    places: Vec<(String, Rect)>,
}

static WANTED: Mutex<Wanted> = Mutex::new(Wanted {
    play: None,
    places: vec![],
});

/// The embedded player's page for a video (`youtube`) or a live channel (`twitch`), or
/// None for an id that is not one (ids are checked the same way as `tools::watch_url`).
pub fn page(site: &str, id: &str) -> Option<String> {
    crate::tools::watch_url(site, id)?;
    let src = match site {
        "youtube" => format!(
            "https://www.youtube.com/embed/{id}?autoplay=1&playsinline=1&rel=0&origin=https://{HOST}"
        ),
        _ => format!("https://player.twitch.tv/?channel={id}&parent={HOST}&autoplay=true"),
    };
    Some(format!(
        "<!doctype html><meta name=viewport content=\"width=device-width,initial-scale=1\">\
         <style>html,body{{margin:0;height:100%;background:transparent;overflow:hidden}}\
         iframe{{width:100%;height:100%;border:0;border-radius:28px}}</style>\
         <iframe src=\"{src}\" allow=\"autoplay; encrypted-media; picture-in-picture\" \
         allowfullscreen></iframe>"
    ))
}

/// The place for the player: its activity's piece, if it is on screen, with the
/// activity's own actions (its Stop, its other videos) left free above or below it, if
/// what is left is still big enough.
pub fn spot(places: &[(String, Rect)], activity: &str) -> Option<Rect> {
    let want = format!("touch:{activity}");
    let acts = format!("act:{activity}:");
    let (x, mut top, w, h) = places.iter().find(|(i, _)| *i == want)?.1;
    let mut bottom = top + h;
    let mid = top + h / 2;
    for (_, (_, ay, _, ah)) in places.iter().filter(|(i, _)| i.starts_with(&acts)) {
        let gap = 12;
        if ay + ah / 2 >= mid {
            bottom = bottom.min(ay - gap);
        } else {
            top = top.max(ay + ah + gap);
        }
    }
    let r = (x, top, w, bottom - top);
    (r.2 >= MIN_SIDE && r.3 >= MIN_SIDE).then_some(r)
}

/// Play `page` at the activity `activity`'s spot (replacing anything playing).
pub fn want(activity: &str, page: String) {
    WANTED.lock().unwrap().play = Some((activity.into(), page));
    wake();
}

/// Stop playing and take the player away.
pub fn stop() {
    WANTED.lock().unwrap().play = None;
    wake();
}

/// Where every piece is now, after a frame.
pub fn places(places: Vec<(String, Rect)>) {
    let mut w = WANTED.lock().unwrap();
    if w.places != places {
        w.places = places;
        drop(w);
        wake();
    }
}

#[cfg(target_os = "android")]
mod main_thread {
    use super::*;
    use crate::jni::{JObject, Jni, int, obj};
    use std::ffi::c_void;
    use std::os::raw::c_int;
    use std::sync::atomic::{AtomicI32, Ordering};

    unsafe extern "C" {
        fn pipe(fds: *mut c_int) -> c_int;
        fn read(fd: c_int, buf: *mut c_void, n: usize) -> isize;
        fn write(fd: c_int, buf: *const c_void, n: usize) -> isize;
        fn fcntl(fd: c_int, cmd: c_int, arg: c_int) -> c_int;
    }
    #[link(name = "android")]
    unsafe extern "C" {
        fn ALooper_forThread() -> *mut c_void;
        fn ALooper_addFd(
            looper: *mut c_void,
            fd: c_int,
            ident: c_int,
            events: c_int,
            cb: Option<extern "C" fn(c_int, c_int, *mut c_void) -> c_int>,
            data: *mut c_void,
        ) -> c_int;
    }
    const F_SETFL: c_int = 4;
    const O_NONBLOCK: c_int = 0o4000;
    const POLL_CALLBACK: c_int = -2;
    const EVENT_INPUT: c_int = 1;

    static WAKE: AtomicI32 = AtomicI32::new(-1);

    /// The player on screen: the popup window and the web view in it (global references).
    struct Shown {
        popup: JObject,
        web: JObject,
        page: String,
        at: Option<Rect>,
    }
    // SAFETY: only the main thread touches it (under VIEWS' lock).
    unsafe impl Send for Shown {}
    static VIEWS: Mutex<Option<Shown>> = Mutex::new(None);
    /// The main thread's JNI and the activity, for `settle`.
    pub type Main = Box<dyn Fn() -> Option<Jni> + Send>;
    static MAIN: Mutex<Option<Main>> = Mutex::new(None);

    /// On the main thread (`onCreate`): listen for wakes on its looper.
    pub fn install(main: Main) {
        *MAIN.lock().unwrap() = Some(main);
        if WAKE.load(Ordering::SeqCst) >= 0 {
            return;
        }
        let mut fds = [0 as c_int; 2];
        // SAFETY: `fds` has room for the two ends; the looper is this (main) thread's.
        unsafe {
            if pipe(fds.as_mut_ptr()) != 0 {
                return;
            }
            fcntl(fds[0], F_SETFL, O_NONBLOCK);
            fcntl(fds[1], F_SETFL, O_NONBLOCK);
            ALooper_addFd(
                ALooper_forThread(),
                fds[0],
                POLL_CALLBACK,
                EVENT_INPUT,
                Some(woken),
                std::ptr::null_mut(),
            );
        }
        WAKE.store(fds[1], Ordering::SeqCst);
    }

    pub fn wake() {
        let fd = WAKE.load(Ordering::SeqCst);
        if fd >= 0 {
            // SAFETY: one byte from a valid buffer to our pipe; a full pipe already wakes.
            unsafe { write(fd, [1u8].as_ptr() as *const c_void, 1) };
        }
    }

    extern "C" fn woken(fd: c_int, _: c_int, _: *mut c_void) -> c_int {
        let mut buf = [0u8; 64];
        // SAFETY: reading into our own buffer from our own non-blocking pipe.
        while unsafe { read(fd, buf.as_mut_ptr() as *mut c_void, buf.len()) } > 0 {}
        let main = MAIN.lock().unwrap();
        if let Some(j) = main.as_ref().and_then(|m| m())
            && let Err(e) = j.frame(settle)
        {
            crate::activity::log(&format!("player: {e}"));
        }
        1
    }

    /// The activity is going away (Android recreates it on some changes): its views go
    /// with it, and what is wanted stays, so the new activity shows the player again.
    /// On the main thread (`onDestroy`).
    pub fn activity_gone(j: &Jni) {
        if let Some(s) = VIEWS.lock().unwrap().take() {
            let _ = j.frame(|j| {
                let _ = j.call_void(s.popup, "dismiss", "()V", &[]);
                let _ = j.call_void(s.web, "destroy", "()V", &[]);
                Ok(())
            });
            j.drop_global(s.popup);
            j.drop_global(s.web);
        }
    }

    /// Make the views match what is wanted: made, moved, hidden or taken away.
    fn settle(j: &Jni) -> Result<(), String> {
        let (play, places) = {
            let w = WANTED.lock().unwrap();
            (w.play.clone(), w.places.clone())
        };
        let mut views = VIEWS.lock().unwrap();
        let Some((activity, page)) = play else {
            if let Some(s) = views.take() {
                j.call_void(s.popup, "dismiss", "()V", &[])?;
                j.call_void(s.web, "destroy", "()V", &[])?;
                j.drop_global(s.popup);
                j.drop_global(s.web);
            }
            return Ok(());
        };
        if views.is_none() {
            *views = Some(make(j)?);
        }
        let s = views.as_mut().ok_or("no player")?;
        if s.page != page {
            load(j, s.web, &page)?;
            s.page = page;
        }
        let at = spot(&places, &activity);
        match (s.at, at) {
            (_, None) if s.at.is_some() => j.call_void(s.popup, "dismiss", "()V", &[])?,
            (None, Some((x, y, w, h))) => {
                let win = j.call(j.activity, "getWindow", "()Landroid/view/Window;", &[])?;
                let decor = j.call(win, "getDecorView", "()Landroid/view/View;", &[])?;
                // Top left (Gravity.TOP | Gravity.LEFT), in the window's own pixels.
                let sig = "(Landroid/view/View;III)V";
                j.call_void(
                    s.popup,
                    "showAtLocation",
                    sig,
                    &[obj(decor), int(0x33), int(x), int(y)],
                )?;
                j.call_void(
                    s.popup,
                    "update",
                    "(IIII)V",
                    &[int(x), int(y), int(w), int(h)],
                )?;
            }
            (Some(old), Some((x, y, w, h))) if old != (x, y, w, h) => {
                j.call_void(
                    s.popup,
                    "update",
                    "(IIII)V",
                    &[int(x), int(y), int(w), int(h)],
                )?;
            }
            _ => {}
        }
        s.at = at;
        Ok(())
    }

    fn make(j: &Jni) -> Result<Shown, String> {
        let web = j.make(
            "android/webkit/WebView",
            "(Landroid/content/Context;)V",
            &[obj(j.activity)],
        )?;
        let set = j.call(web, "getSettings", "()Landroid/webkit/WebSettings;", &[])?;
        // Only what the embedded player needs; no reading the phone's files or content.
        for (name, on) in [
            ("setJavaScriptEnabled", true),
            ("setDomStorageEnabled", true),
            ("setMediaPlaybackRequiresUserGesture", false),
            ("setAllowFileAccess", false),
            ("setAllowContentAccess", false),
            ("setJavaScriptCanOpenWindowsAutomatically", false),
        ] {
            j.call_void(set, name, "(Z)V", &[crate::jni::boolean(on)])?;
        }
        j.call_void(web, "setBackgroundColor", "(I)V", &[int(0)])?;
        let popup = j.make(
            "android/widget/PopupWindow",
            "(Landroid/view/View;II)V",
            &[obj(web), int(MIN_SIDE), int(MIN_SIDE)],
        )?;
        // The player takes its own touches (pause, volume); it never takes the keyboard.
        j.call_void(popup, "setFocusable", "(Z)V", &[crate::jni::boolean(false)])?;
        j.call_void(
            popup,
            "setClippingEnabled",
            "(Z)V",
            &[crate::jni::boolean(false)],
        )?;
        let web = j.global(web)?;
        let popup = match j.global(popup) {
            Ok(p) => p,
            Err(e) => {
                j.drop_global(web);
                return Err(e);
            }
        };
        Ok(Shown {
            popup,
            web,
            page: String::new(),
            at: None,
        })
    }

    fn load(j: &Jni, web: JObject, page: &str) -> Result<(), String> {
        let base = j.string(&format!("https://{HOST}/"))?;
        let data = j.string(page)?;
        let mime = j.string("text/html")?;
        let enc = j.string("utf-8")?;
        let none: JObject = std::ptr::null_mut();
        let sig = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;\
                   Ljava/lang/String;)V";
        j.call_void(
            web,
            "loadDataWithBaseURL",
            sig,
            &[obj(base), obj(data), obj(mime), obj(enc), obj(none)],
        )
    }
}

#[cfg(target_os = "android")]
use main_thread::wake;
#[cfg(target_os = "android")]
pub use main_thread::{activity_gone, install};
#[cfg(not(target_os = "android"))]
fn wake() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_page_is_the_sites_own_embed_and_nothing_else() {
        let p = page("youtube", "dQw4w9WgXcQ").unwrap();
        assert!(p.contains("https://www.youtube.com/embed/dQw4w9WgXcQ?autoplay=1"));
        let t = page("twitch", "chess_club").unwrap();
        assert!(t.contains(&format!("channel=chess_club&parent={HOST}")));
        assert_eq!(page("youtube", "\"><script>"), None);
        assert_eq!(page("vimeo", "dQw4w9WgXcQ"), None);
    }

    #[test]
    fn the_player_sits_on_its_activity_only_when_there_is_room() {
        let places = vec![
            ("touch:YouTube/videos".to_string(), (10, 20, 600, 400)),
            ("touch:Twitch/live".to_string(), (0, 0, 150, 400)),
        ];
        assert_eq!(spot(&places, "YouTube/videos"), Some((10, 20, 600, 400)));
        // Its own buttons stay free: the player stops above Stop, below the list.
        let mut busy = places.clone();
        busy.push(("act:YouTube/videos:Stop".into(), (40, 360, 120, 50)));
        busy.push(("act:YouTube/videos:Play Rain".into(), (40, 30, 300, 40)));
        assert_eq!(spot(&busy, "YouTube/videos"), Some((10, 82, 600, 266)));
        busy.push(("act:YouTube/videos:Play More".into(), (40, 260, 300, 40)));
        assert_eq!(spot(&busy, "YouTube/videos"), None, "too little room left");
        assert_eq!(
            spot(&places, "Twitch/live"),
            None,
            "too narrow: the scene shows it"
        );
        assert_eq!(spot(&places, "Maps/route"), None);
    }
}
