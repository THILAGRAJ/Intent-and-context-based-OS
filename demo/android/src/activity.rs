//! The thin shell. Android calls `ANativeActivity_onCreate`; we keep the window and input
//! queue it hands over, and run the shared device core on its own thread. Only Android's
//! stable NDK C API is used (libandroid, liblog).

use crate::{adopt_keys, key_text, rgbx, settings};
use fabric_device::{App, Display, Event, Fit, Link, Pairing, Tools, connect_forever};
use fabric_render::{Hit, canvas::Canvas, logical_size};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::fs;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

/// Android's `ANativeActivity` (android/native_activity.h), the fields we read.
#[repr(C)]
pub struct ANativeActivity {
    callbacks: *mut Callbacks,
    vm: *mut c_void,
    env: *mut c_void,
    clazz: *mut c_void,
    internal_data_path: *const c_char,
    external_data_path: *const c_char,
    sdk_version: i32,
    instance: *mut c_void,
    asset_manager: *mut c_void,
    obb_path: *const c_char,
}

type Cb = Option<extern "C" fn(*mut ANativeActivity)>;
type PtrCb = Option<extern "C" fn(*mut ANativeActivity, *mut c_void)>;

/// `ANativeActivityCallbacks`, in header order.
#[repr(C)]
struct Callbacks {
    on_start: Cb,
    on_resume: Cb,
    on_save_instance_state: Option<extern "C" fn(*mut ANativeActivity, *mut usize) -> *mut c_void>,
    on_pause: Cb,
    on_stop: Cb,
    on_destroy: Cb,
    on_window_focus_changed: Option<extern "C" fn(*mut ANativeActivity, c_int)>,
    on_native_window_created: PtrCb,
    on_native_window_resized: PtrCb,
    on_native_window_redraw_needed: PtrCb,
    on_native_window_destroyed: PtrCb,
    on_input_queue_created: PtrCb,
    on_input_queue_destroyed: PtrCb,
    on_content_rect_changed: Option<extern "C" fn(*mut ANativeActivity, *const c_void)>,
    on_configuration_changed: Cb,
    on_low_memory: Cb,
}

/// `ANativeWindow_Buffer`.
#[repr(C)]
struct Buffer {
    width: i32,
    height: i32,
    stride: i32,
    format: i32,
    bits: *mut c_void,
    reserved: [u32; 6],
}

const RGBX_8888: i32 = 2;
const KEY: i32 = 1;
const MOTION: i32 = 2;
const ACTION_DOWN: i32 = 0;
const META_SHIFT_ON: i32 = 1;
const SHOW_IMPLICIT: u32 = 1;

type InputCb = Option<extern "C" fn(c_int, c_int, *mut c_void) -> c_int>;

#[link(name = "android")]
unsafe extern "C" {
    fn ANativeWindow_setBuffersGeometry(w: *mut c_void, wd: i32, ht: i32, format: i32) -> i32;
    fn ANativeWindow_getWidth(w: *mut c_void) -> i32;
    fn ANativeWindow_getHeight(w: *mut c_void) -> i32;
    fn ANativeWindow_lock(w: *mut c_void, out: *mut Buffer, dirty: *mut c_void) -> i32;
    fn ANativeWindow_unlockAndPost(w: *mut c_void) -> i32;
    fn ALooper_forThread() -> *mut c_void;
    fn AInputQueue_attachLooper(
        q: *mut c_void,
        looper: *mut c_void,
        ident: c_int,
        callback: InputCb,
        data: *mut c_void,
    );
    fn AInputQueue_detachLooper(q: *mut c_void);
    fn AInputQueue_getEvent(q: *mut c_void, out: *mut *mut c_void) -> i32;
    fn AInputQueue_preDispatchEvent(q: *mut c_void, e: *mut c_void) -> i32;
    fn AInputQueue_finishEvent(q: *mut c_void, e: *mut c_void, handled: c_int);
    fn AInputEvent_getType(e: *const c_void) -> i32;
    fn AMotionEvent_getAction(e: *const c_void) -> i32;
    fn AMotionEvent_getX(e: *const c_void, pointer: usize) -> f32;
    fn AMotionEvent_getY(e: *const c_void, pointer: usize) -> f32;
    fn AKeyEvent_getAction(e: *const c_void) -> i32;
    fn AKeyEvent_getKeyCode(e: *const c_void) -> i32;
    fn AKeyEvent_getMetaState(e: *const c_void) -> i32;
    fn ANativeActivity_showSoftInput(a: *mut ANativeActivity, flags: u32);
    fn ANativeActivity_hideSoftInput(a: *mut ANativeActivity, flags: u32);
}

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

pub(crate) fn log(text: &str) {
    let text = std::ffi::CString::new(text.replace('\0', " ")).unwrap_or_default();
    // SAFETY: both are valid NUL-terminated strings for the duration of the call.
    unsafe { __android_log_write(4, c"fabric".as_ptr(), text.as_ptr()) };
}

/// The window Android gave us. The lock is held while drawing, so when Android takes the
/// window back, `window_destroyed` waits for the frame in progress to finish.
struct Win(*mut c_void);
// SAFETY: an ANativeWindow may be used from any thread; access is serialised by WINDOW.
unsafe impl Send for Win {}
static WINDOW: Mutex<Option<Win>> = Mutex::new(None);
/// The bottom of the part of the window not covered by Android's navigation bar, in
/// window pixels; 0 until Android says. Fabric draws and takes touches only above it.
static CONTENT_BOTTOM: AtomicI32 = AtomicI32::new(0);
/// Android asked for the window to be drawn again (a new or resized window).
static REDRAW: AtomicBool = AtomicBool::new(false);
static INPUTS: Mutex<Option<Sender<Raw>>> = Mutex::new(None);
/// The live activity, for the on-screen keyboard; None once Android destroys it.
struct Act(*mut ANativeActivity);
// SAFETY: the keyboard calls may come from any thread (NDK docs); access is serialised.
unsafe impl Send for Act {}
static ACTIVITY: Mutex<Option<Act>> = Mutex::new(None);

/// Input as Android gives it: a touch in window pixels, or a key's text.
enum Raw {
    Touch(i32, i32),
    Key(String),
}
static START: Once = Once::new();
static ASK: Once = Once::new();

/// Called by NativeActivity on the main thread, again whenever Android recreates the
/// activity; the core starts only once and keeps its link to the hub.
///
/// # Safety
/// `activity` must be the valid activity NativeActivity passes in.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ANativeActivity_onCreate(
    activity: *mut ANativeActivity,
    _state: *mut c_void,
    _len: usize,
) {
    // SAFETY: NativeActivity passes a valid activity with a valid callbacks table.
    let a = unsafe { &mut *activity };
    let cb = unsafe { &mut *a.callbacks };
    cb.on_native_window_created = Some(window_created);
    cb.on_native_window_resized = Some(window_redraw);
    cb.on_native_window_redraw_needed = Some(window_redraw);
    cb.on_native_window_destroyed = Some(window_destroyed);
    cb.on_input_queue_created = Some(queue_created);
    cb.on_input_queue_destroyed = Some(queue_destroyed);
    cb.on_destroy = Some(destroyed);
    cb.on_content_rect_changed = Some(content_rect);
    *ACTIVITY.lock().unwrap() = Some(Act(activity));
    // Android's permission prompt must start on the main thread, which this is; asked
    // once per run of the app, for what the phone's tools need (see `tools::ask`).
    // The embedded player's views are made here, on the main thread, when the core asks.
    let env = a.env as usize;
    crate::player::install(Box::new(move || {
        let g = ACTIVITY.lock().unwrap();
        let Act(a) = g.as_ref()?;
        // SAFETY: called on the main thread (its looper), whose JNIEnv is `env`; the
        // activity is live while it is in ACTIVITY.
        Some(unsafe { crate::jni::Jni::on(env as *mut c_void, (**a).clazz) })
    }));
    ASK.call_once(|| {
        // SAFETY: on the main thread `env` is its JNIEnv and `clazz` the live activity.
        let j = unsafe { crate::jni::Jni::on(a.env, a.clazz) };
        if let Err(e) = crate::tools::ask(&j) {
            log(&format!("permissions: {e}"));
        }
    });
    // SAFETY: a non-null path from NativeActivity is a valid C string.
    let path = |p: *const c_char| {
        (!p.is_null())
            .then(|| PathBuf::from(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()))
    };
    let (Some(shared), Some(private)) = (path(a.external_data_path), path(a.internal_data_path))
    else {
        log("no files folders");
        return;
    };
    START.call_once(|| {
        std::thread::spawn(move || run(shared, private));
    });
}

/// The device core: wait for a pairing, link to the hub, show screens, send touches back.
fn run(shared: PathBuf, private: PathBuf) {
    let (input_tx, inputs) = channel();
    *INPUTS.lock().unwrap() = Some(input_tx);
    // Draw at the panel's own density and shape, so text is sharp and nothing is
    // stretched: a logical screen about 390 wide, at 1 to 3 device pixels per point.
    let panel = panel_size();
    let (logical, scale) = layout(panel);
    log(&format!("screen {}x{} at {scale}x", logical.0, logical.1));
    let mut window = Window {
        scale,
        fit: None,
        inputs,
        last: None,
        targets: vec![],
        height: panel.map(|p| p.1),
    };
    let mut app = App::with_size("phone".into(), logical, scale);
    let ask = [
        "Pair this phone with your hub",
        "On the hub's computer run: fabric-keys invite KEYS phone",
        "Then tap below and type the code it shows",
        "(or the hub's address, a space, then the code)",
    ];
    app.set_prompt(&ask);
    let mut checked: Option<Instant> = None;
    let (pairing, hub) = loop {
        if checked.is_none_or(|t| t.elapsed() >= Duration::from_secs(5)) {
            checked = Some(Instant::now());
            // Read again each time: the hub's address may change after the app started.
            let (keys, hub) = settings(&shared, &private);
            // A pairing copied in by hand replaces the old one, and leaves the shared folder.
            match adopt_keys(&shared, &private) {
                Ok(true) => log("pairing moved into the app's private folder"),
                Ok(false) => {}
                Err(e) => log(&format!("could not move the pairing: {e}")),
            }
            if let Ok(p) = Pairing::load(&keys) {
                break (p, hub);
            }
        }
        if let Some(text) = app.step_local(&mut window) {
            app.set_prompt(&["Pairing..."]);
            app.step_local(&mut window);
            let keys = private.join("keys");
            match fabric_device::pair_by_code(&text, &keys)
                .and_then(|hub| fs::write(private.join("hub"), &hub))
            {
                Ok(()) => {
                    log("paired by code");
                    checked = None;
                }
                Err(e) => {
                    log(&format!(
                        "pairing by code failed ({} characters typed): {e}",
                        text.chars().count()
                    ));
                    let e = format!("That did not work: {e}");
                    let mut lines = vec![e.as_str()];
                    lines.extend_from_slice(&ask);
                    app.set_prompt(&lines);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(33));
    };
    log(&format!("Fabric phone: hub {hub}"));
    app.set_prompt(&["Connecting to your hub..."]);
    let (tx, rx) = channel();
    let link = Link::default();
    app.set_hub(pairing.hub);
    app.set_tools(Box::new(PhoneTools { jni: None }));
    connect_forever(hub, pairing, "phone".into(), link.clone(), tx);
    app.run(&mut window, &link, &rx);
}

/// The panel size once Android has given the app its window (waits up to 3 seconds).
fn panel_size() -> Option<(i32, i32)> {
    for _ in 0..30 {
        let g = WINDOW.lock().unwrap();
        if let Some(Win(w)) = g.as_ref() {
            // SAFETY: `w` stays valid while WINDOW's lock is held (see `window_destroyed`).
            let p = unsafe { (ANativeWindow_getWidth(*w), ANativeWindow_getHeight(*w)) };
            if p.0 > 0 && p.1 > 0 {
                drop(g);
                // Give Android a moment to say where its navigation bar is.
                for _ in 0..10 {
                    if CONTENT_BOTTOM.load(Ordering::SeqCst) > 0 {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                return Some(usable(p));
            }
        }
        drop(g);
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}

/// The logical screen and drawing scale for a panel: about 390 logical pixels wide.
pub fn layout(panel: Option<(i32, i32)>) -> ((i32, i32), i32) {
    let Some((w, h)) = panel else {
        return (logical_size("phone"), 1);
    };
    let s = ((w as f32 / 390.0).round() as i32).clamp(1, fabric_render::font::MAX_SCALE);
    ((w / s, h / s), s)
}

struct Window {
    /// Device pixels per logical pixel in the frames drawn.
    scale: i32,
    fit: Option<Fit>,
    inputs: Receiver<Raw>,
    /// The last frame shown, drawn again when Android hands over a new window.
    last: Option<Canvas>,
    /// The tappable places last written to the log.
    targets: Vec<Hit>,
    /// The usable height (above the navigation bar) when the app started.
    height: Option<i32>,
}

impl Display for Window {
    /// Log where each tappable place is on the panel, so the emulator test can touch the
    /// screen like a person (`adb shell input tap`), and the area each takes, so it can tell
    /// which activity leads. Only ids, positions and sizes, no content.
    fn targets(&mut self, hits: &[Hit]) {
        let Some(fit) = &self.fit else { return };
        if hits == self.targets.as_slice() {
            return;
        }
        self.targets = hits.to_vec();
        // Where each piece is on the panel, for a player that floats over its activity.
        let k = self.scale;
        crate::player::places(
            hits.iter()
                .map(|h| {
                    let (x0, y0) = fit.to_panel(h.x * k, h.y * k);
                    let (x1, y1) = fit.to_panel((h.x + h.w) * k, (h.y + h.h) * k);
                    (h.input.clone(), (x0, y0, x1 - x0, y1 - y0))
                })
                .collect(),
        );
        log("targets now:");
        for h in hits {
            let k = self.scale;
            let (x, y) = fit.to_panel((h.x + h.w / 2) * k, (h.y + h.h / 2) * k);
            log(&format!("target {} {x} {y} {}", h.input, h.w * h.h));
        }
    }

    fn present(&mut self, frame: &Canvas) {
        self.last = Some(frame.clone());
        let g = WINDOW.lock().unwrap();
        let Some(Win(w)) = g.as_ref() else { return };
        let w = *w;
        // SAFETY: `w` stays valid while WINDOW's lock is held (see `window_destroyed`).
        let panel = unsafe { (ANativeWindow_getWidth(w), ANativeWindow_getHeight(w)) };
        if panel.0 <= 0 || panel.1 <= 0 {
            return;
        }
        // Keep clear of the navigation bar, so the bottom row (Ask) stays touchable. The
        // height is fixed at start: the on-screen keyboard also shrinks the content rect,
        // and the screen must not shrink with it.
        let height = *self.height.get_or_insert_with(|| usable(panel).1);
        let panel = (panel.0, panel.1.min(height));
        let size = (frame.w, frame.h);
        if self.fit.as_ref().map(|f| (f.panel, f.logical)) != Some((panel, size)) {
            self.fit = Some(Fit::new(size, panel));
        }
        let fit = self.fit.as_ref().expect("just set");
        let mut b: Buffer = unsafe { std::mem::zeroed() };
        // SAFETY: as above; `b` is a valid out-pointer.
        if unsafe { ANativeWindow_lock(w, &mut b, null_mut()) } != 0 {
            return;
        }
        if b.format != RGBX_8888 {
            // SAFETY: the buffer was locked just above; always hand it back.
            unsafe { ANativeWindow_unlockAndPost(w) };
            return;
        }
        let bits = b.bits.cast::<u32>();
        fit.rows(frame, |y, row| {
            if y >= b.height {
                return;
            }
            let n = b.width.min(row.len() as i32) as usize;
            // SAFETY: row `y` of the locked buffer holds `stride` >= `width` pixels.
            let dst =
                unsafe { std::slice::from_raw_parts_mut(bits.add((y * b.stride) as usize), n) };
            for (d, s) in dst.iter_mut().zip(row) {
                *d = rgbx(*s);
            }
        });
        // Under the navigation bar: plain black, never stale pixels.
        for y in fit.panel.1..b.height {
            // SAFETY: as above, row `y` of the locked buffer.
            let dst = unsafe {
                std::slice::from_raw_parts_mut(bits.add((y * b.stride) as usize), b.width as usize)
            };
            dst.fill(rgbx(0));
        }
        // SAFETY: the buffer was locked above.
        unsafe { ANativeWindow_unlockAndPost(w) };
    }

    fn poll(&mut self) -> Option<Event> {
        if REDRAW.swap(false, Ordering::SeqCst)
            && let Some(f) = self.last.take()
        {
            self.present(&f);
        }
        loop {
            match self.inputs.try_recv().ok()? {
                Raw::Key(k) => return Some(Event::Key(k)),
                Raw::Touch(x, y) => {
                    if let Some((lx, ly)) = self.fit.as_ref().and_then(|f| f.to_logical(x, y)) {
                        return Some(Event::Touch(lx / self.scale, ly / self.scale));
                    }
                }
            }
        }
    }

    fn keyboard(&mut self, show: bool) {
        if let Some(Act(a)) = ACTIVITY.lock().unwrap().as_ref() {
            // SAFETY: the activity is live while it is in ACTIVITY (cleared in `destroyed`).
            unsafe {
                if show {
                    ANativeActivity_showSoftInput(*a, SHOW_IMPLICIT);
                } else {
                    ANativeActivity_hideSoftInput(*a, 0);
                }
            }
        }
    }
}

extern "C" fn destroyed(a: *mut ANativeActivity) {
    // SAFETY: Android calls this on the main thread with the live activity and its env.
    let (env, clazz) = unsafe { ((*a).env, (*a).clazz) };
    // SAFETY: as above; the views were made on this thread and belong to this activity.
    crate::player::activity_gone(&unsafe { crate::jni::Jni::on(env, clazz) });
    let mut g = ACTIVITY.lock().unwrap();
    if g.as_ref().is_some_and(|Act(p)| *p == a) {
        *g = None;
    }
}

extern "C" fn window_created(_: *mut ANativeActivity, w: *mut c_void) {
    // SAFETY: Android hands over a valid window. Keep its size; ask for RGBX pixels.
    unsafe { ANativeWindow_setBuffersGeometry(w, 0, 0, RGBX_8888) };
    *WINDOW.lock().unwrap() = Some(Win(w));
    REDRAW.store(true, Ordering::SeqCst);
}

/// Android's `ARect`: the visible part of the window.
#[repr(C)]
struct ARect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

extern "C" fn content_rect(_: *mut ANativeActivity, r: *const c_void) {
    // SAFETY: Android passes a valid ARect for the duration of the call.
    if let Some(r) = unsafe { r.cast::<ARect>().as_ref() } {
        CONTENT_BOTTOM.store(r.bottom, Ordering::SeqCst);
        REDRAW.store(true, Ordering::SeqCst);
    }
}

/// The panel Fabric may use: the window minus the navigation bar at the bottom.
fn usable(panel: (i32, i32)) -> (i32, i32) {
    let bottom = CONTENT_BOTTOM.load(Ordering::SeqCst);
    if bottom > panel.1 / 2 && bottom < panel.1 {
        (panel.0, bottom)
    } else {
        panel
    }
}

extern "C" fn window_redraw(_: *mut ANativeActivity, _: *mut c_void) {
    REDRAW.store(true, Ordering::SeqCst);
}

extern "C" fn window_destroyed(_: *mut ANativeActivity, _: *mut c_void) {
    // Waits for a frame in progress: Android reclaims the window when this returns.
    *WINDOW.lock().unwrap() = None;
}

extern "C" fn queue_created(_: *mut ANativeActivity, q: *mut c_void) {
    // SAFETY: called on the activity's main thread, which has a looper; `q` is valid
    // until `queue_destroyed`, which detaches it first.
    unsafe { AInputQueue_attachLooper(q, ALooper_forThread(), 1, Some(input_ready), q) };
}

extern "C" fn queue_destroyed(_: *mut ANativeActivity, q: *mut c_void) {
    // SAFETY: `q` was attached in `queue_created`.
    unsafe { AInputQueue_detachLooper(q) };
}

/// Input is ready on the main thread. Touch-downs and typed keys go to the core; every
/// other event, such as the back button, is left to Android.
extern "C" fn input_ready(_fd: c_int, _events: c_int, q: *mut c_void) -> c_int {
    let mut e = null_mut();
    // SAFETY: `q` is the attached queue; each event is finished exactly once.
    while unsafe { AInputQueue_getEvent(q, &mut e) } >= 0 {
        if unsafe { AInputQueue_preDispatchEvent(q, e) } != 0 {
            continue;
        }
        let kind = unsafe { AInputEvent_getType(e) };
        let raw = if kind == MOTION && unsafe { AMotionEvent_getAction(e) } & 0xff == ACTION_DOWN {
            let at = unsafe { (AMotionEvent_getX(e, 0), AMotionEvent_getY(e, 0)) };
            Some(Raw::Touch(at.0 as i32, at.1 as i32))
        } else if kind == KEY && unsafe { AKeyEvent_getAction(e) } == ACTION_DOWN {
            let shift = unsafe { AKeyEvent_getMetaState(e) } & META_SHIFT_ON != 0;
            key_text(unsafe { AKeyEvent_getKeyCode(e) }, shift).map(Raw::Key)
        } else {
            None
        };
        let handled = raw.is_some();
        if let (Some(r), Some(tx)) = (raw, INPUTS.lock().unwrap().as_ref()) {
            let _ = tx.send(r);
        }
        unsafe { AInputQueue_finishEvent(q, e, c_int::from(handled)) };
    }
    1
}

/// The phone's calendar and alarms, offered to the hub (see `tools`). JNI is attached to
/// the device core's own thread on the first call.
struct PhoneTools {
    jni: Option<crate::jni::Jni>,
}

impl Tools for PhoneTools {
    fn call(&mut self, tool: &str, args: &[(String, String)]) -> (u16, String) {
        let g = ACTIVITY.lock().unwrap();
        let Some(Act(a)) = g.as_ref() else {
            return (503, "{}".into());
        };
        // SAFETY: the activity stays valid while ACTIVITY's lock is held (see `destroyed`).
        let (vm, clazz) = unsafe { ((**a).vm, (**a).clazz) };
        if self.jni.is_none() {
            // SAFETY: `vm` is the app's JavaVM and `clazz` the live activity object.
            self.jni = unsafe { crate::jni::Jni::attach(vm, clazz) };
        }
        match self.jni.as_mut() {
            Some(j) => {
                // Android may have made a new activity since the last call.
                j.activity = clazz;
                crate::tools::call(j, tool, args)
            }
            None => (503, "{}".into()),
        }
    }
}
