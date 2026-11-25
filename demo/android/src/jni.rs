//! A small, safe-to-call door to Android's Java framework through JNI, so the phone can
//! offer its own calendar and alarms to the hub without any Java or Kotlin code of ours.
//! Only framework classes are used, and every call checks for a Java exception, which is
//! cleared and turned into an error instead of crashing the app.

use std::ffi::{CStr, CString, c_char, c_void};

pub type JObject = *mut c_void;
type Env = *mut *const *const c_void;

/// A JNI value (`jvalue`).
#[repr(C)]
#[derive(Clone, Copy)]
pub union JValue {
    pub z: u8,
    pub i: i32,
    pub j: i64,
    pub l: JObject,
}

pub fn obj(l: JObject) -> JValue {
    JValue { l }
}
pub fn int(i: i32) -> JValue {
    JValue { i }
}
pub fn long(j: i64) -> JValue {
    JValue { j }
}
pub fn boolean(z: bool) -> JValue {
    JValue { z: z as u8 }
}

// Indices into the JNI function table (jni.h, JNINativeInterface), fixed since JNI 1.1.
const FIND_CLASS: usize = 6;
const EXCEPTION_CLEAR: usize = 17;
const DELETE_LOCAL_REF: usize = 23;
const NEW_OBJECT_A: usize = 30;
const GET_METHOD_ID: usize = 33;
const CALL_OBJECT_A: usize = 36;
const CALL_BOOLEAN_A: usize = 39;
const CALL_INT_A: usize = 51;
const CALL_LONG_A: usize = 54;
const CALL_VOID_A: usize = 63;
const GET_STATIC_METHOD_ID: usize = 113;
const CALL_STATIC_OBJECT_A: usize = 116;
const GET_STATIC_FIELD_ID: usize = 144;
const GET_STATIC_OBJECT_FIELD: usize = 145;
const NEW_STRING_UTF: usize = 167;
const GET_STRING_UTF_CHARS: usize = 169;
const RELEASE_STRING_UTF_CHARS: usize = 170;
const NEW_OBJECT_ARRAY: usize = 172;
const SET_OBJECT_ARRAY_ELEMENT: usize = 174;
const EXCEPTION_CHECK: usize = 228;
// JNIInvokeInterface.
const ATTACH_CURRENT_THREAD: usize = 4;

/// JNI on one thread, attached to the app's Java VM, with the activity as the context.
pub struct Jni {
    env: Env,
    pub activity: JObject,
}

macro_rules! f {
    ($env:expr, $i:expr, $t:ty) => {
        // SAFETY: `$env` is a live JNIEnv; entry `$i` of its table has the type `$t` (jni.h).
        unsafe { std::mem::transmute::<*const c_void, $t>(*(*$env).add($i)) }
    };
}

type Fid = *mut c_void;

impl Jni {
    /// Attach the calling thread to `vm`. `activity` is the NativeActivity's Java object.
    ///
    /// # Safety
    /// `vm` must be the app's JavaVM and `activity` a live global reference to the activity.
    pub unsafe fn attach(vm: *mut c_void, activity: JObject) -> Option<Jni> {
        let vm = vm as *mut *const *const c_void;
        let mut env: Env = std::ptr::null_mut();
        let attach = f!(
            vm,
            ATTACH_CURRENT_THREAD,
            extern "C" fn(*mut c_void, *mut Env, *mut c_void) -> i32
        );
        (attach(vm as *mut c_void, &mut env, std::ptr::null_mut()) == 0 && !env.is_null())
            .then_some(Jni { env, activity })
    }

    fn e(&self) -> *mut c_void {
        self.env as *mut c_void
    }

    /// Any Java exception becomes an error, and is cleared.
    fn check<T>(&self, v: T) -> Result<T, String> {
        let pending = f!(self.env, EXCEPTION_CHECK, extern "C" fn(*mut c_void) -> u8)(self.e());
        if pending != 0 {
            f!(self.env, EXCEPTION_CLEAR, extern "C" fn(*mut c_void))(self.e());
            return Err("Android refused".into());
        }
        Ok(v)
    }

    fn c(s: &str) -> CString {
        CString::new(s).unwrap_or_default()
    }

    pub fn class(&self, name: &str) -> Result<JObject, String> {
        let n = Self::c(name);
        let k = f!(
            self.env,
            FIND_CLASS,
            extern "C" fn(*mut c_void, *const c_char) -> JObject
        )(self.e(), n.as_ptr());
        self.check(k).and_then(|k| nonnull(k, name))
    }

    pub fn class_of(&self, o: JObject) -> Result<JObject, String> {
        // GetObjectClass is entry 31.
        let k = f!(self.env, 31, extern "C" fn(*mut c_void, JObject) -> JObject)(self.e(), o);
        self.check(k).and_then(|k| nonnull(k, "class"))
    }

    fn method(&self, class: JObject, name: &str, sig: &str, stat: bool) -> Result<Fid, String> {
        let (n, s) = (Self::c(name), Self::c(sig));
        let i = if stat {
            GET_STATIC_METHOD_ID
        } else {
            GET_METHOD_ID
        };
        let m = f!(
            self.env,
            i,
            extern "C" fn(*mut c_void, JObject, *const c_char, *const c_char) -> Fid
        )(self.e(), class, n.as_ptr(), s.as_ptr());
        self.check(m).and_then(|m| nonnull(m, name))
    }

    /// Call an instance method returning an object (or null).
    pub fn call(
        &self,
        o: JObject,
        name: &str,
        sig: &str,
        args: &[JValue],
    ) -> Result<JObject, String> {
        let m = self.method(self.class_of(o)?, name, sig, false)?;
        let r = f!(
            self.env,
            CALL_OBJECT_A,
            extern "C" fn(*mut c_void, JObject, Fid, *const JValue) -> JObject
        )(self.e(), o, m, args.as_ptr());
        self.check(r)
    }

    pub fn call_bool(
        &self,
        o: JObject,
        name: &str,
        sig: &str,
        args: &[JValue],
    ) -> Result<bool, String> {
        let m = self.method(self.class_of(o)?, name, sig, false)?;
        let r = f!(
            self.env,
            CALL_BOOLEAN_A,
            extern "C" fn(*mut c_void, JObject, Fid, *const JValue) -> u8
        )(self.e(), o, m, args.as_ptr());
        self.check(r != 0)
    }

    pub fn call_int(
        &self,
        o: JObject,
        name: &str,
        sig: &str,
        args: &[JValue],
    ) -> Result<i32, String> {
        let m = self.method(self.class_of(o)?, name, sig, false)?;
        let r = f!(
            self.env,
            CALL_INT_A,
            extern "C" fn(*mut c_void, JObject, Fid, *const JValue) -> i32
        )(self.e(), o, m, args.as_ptr());
        self.check(r)
    }

    pub fn call_long(
        &self,
        o: JObject,
        name: &str,
        sig: &str,
        args: &[JValue],
    ) -> Result<i64, String> {
        let m = self.method(self.class_of(o)?, name, sig, false)?;
        let r = f!(
            self.env,
            CALL_LONG_A,
            extern "C" fn(*mut c_void, JObject, Fid, *const JValue) -> i64
        )(self.e(), o, m, args.as_ptr());
        self.check(r)
    }

    pub fn call_void(
        &self,
        o: JObject,
        name: &str,
        sig: &str,
        args: &[JValue],
    ) -> Result<(), String> {
        let m = self.method(self.class_of(o)?, name, sig, false)?;
        f!(
            self.env,
            CALL_VOID_A,
            extern "C" fn(*mut c_void, JObject, Fid, *const JValue)
        )(self.e(), o, m, args.as_ptr());
        self.check(())
    }

    pub fn call_static(
        &self,
        class: &str,
        name: &str,
        sig: &str,
        args: &[JValue],
    ) -> Result<JObject, String> {
        let k = self.class(class)?;
        let m = self.method(k, name, sig, true)?;
        let r = f!(
            self.env,
            CALL_STATIC_OBJECT_A,
            extern "C" fn(*mut c_void, JObject, Fid, *const JValue) -> JObject
        )(self.e(), k, m, args.as_ptr());
        self.check(r)
    }

    pub fn static_field(&self, class: &str, name: &str, sig: &str) -> Result<JObject, String> {
        let k = self.class(class)?;
        let (n, s) = (Self::c(name), Self::c(sig));
        let id = f!(
            self.env,
            GET_STATIC_FIELD_ID,
            extern "C" fn(*mut c_void, JObject, *const c_char, *const c_char) -> Fid
        )(self.e(), k, n.as_ptr(), s.as_ptr());
        let id = self.check(id).and_then(|i| nonnull(i, name))?;
        let v = f!(
            self.env,
            GET_STATIC_OBJECT_FIELD,
            extern "C" fn(*mut c_void, JObject, Fid) -> JObject
        )(self.e(), k, id);
        self.check(v)
    }

    pub fn make(&self, class: &str, sig: &str, args: &[JValue]) -> Result<JObject, String> {
        let k = self.class(class)?;
        let m = self.method(k, "<init>", sig, false)?;
        let o = f!(
            self.env,
            NEW_OBJECT_A,
            extern "C" fn(*mut c_void, JObject, Fid, *const JValue) -> JObject
        )(self.e(), k, m, args.as_ptr());
        self.check(o).and_then(|o| nonnull(o, class))
    }

    pub fn string(&self, s: &str) -> Result<JObject, String> {
        let c = Self::c(s);
        let o = f!(
            self.env,
            NEW_STRING_UTF,
            extern "C" fn(*mut c_void, *const c_char) -> JObject
        )(self.e(), c.as_ptr());
        self.check(o).and_then(|o| nonnull(o, "string"))
    }

    pub fn strings(&self, all: &[&str]) -> Result<JObject, String> {
        let k = self.class("java/lang/String")?;
        let a = f!(
            self.env,
            NEW_OBJECT_ARRAY,
            extern "C" fn(*mut c_void, i32, JObject, JObject) -> JObject
        )(self.e(), all.len() as i32, k, std::ptr::null_mut());
        let a = self.check(a).and_then(|a| nonnull(a, "array"))?;
        for (i, s) in all.iter().enumerate() {
            let v = self.string(s)?;
            f!(
                self.env,
                SET_OBJECT_ARRAY_ELEMENT,
                extern "C" fn(*mut c_void, JObject, i32, JObject)
            )(self.e(), a, i as i32, v);
            self.check(())?;
            self.drop(v);
        }
        Ok(a)
    }

    /// A Java string as Rust text; null is empty.
    pub fn text(&self, s: JObject) -> String {
        if s.is_null() {
            return String::new();
        }
        let p = f!(
            self.env,
            GET_STRING_UTF_CHARS,
            extern "C" fn(*mut c_void, JObject, *mut u8) -> *const c_char
        )(self.e(), s, std::ptr::null_mut());
        if p.is_null() {
            let _ = self.check(());
            return String::new();
        }
        // SAFETY: JNI returns a valid NUL-terminated (modified UTF-8) string until released.
        let t = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        f!(
            self.env,
            RELEASE_STRING_UTF_CHARS,
            extern "C" fn(*mut c_void, JObject, *const c_char)
        )(self.e(), s, p);
        t
    }

    /// Run `f` with its own frame of local references, all let go when it returns.
    pub fn frame<T>(&self, f: impl FnOnce(&Jni) -> Result<T, String>) -> Result<T, String> {
        let push = f!(self.env, 19, extern "C" fn(*mut c_void, i32) -> i32);
        if push(self.e(), 64) != 0 {
            self.check(())?;
            return Err("no room for Java references".into());
        }
        let r = f(self);
        f!(self.env, 20, extern "C" fn(*mut c_void, JObject) -> JObject)(
            self.e(),
            std::ptr::null_mut(),
        );
        r
    }

    /// Let go of a local reference early (loops would otherwise fill the local table).
    pub fn drop(&self, o: JObject) {
        if !o.is_null() {
            f!(
                self.env,
                DELETE_LOCAL_REF,
                extern "C" fn(*mut c_void, JObject)
            )(self.e(), o);
        }
    }
}

fn nonnull(p: *mut c_void, what: &str) -> Result<*mut c_void, String> {
    if p.is_null() {
        Err(format!("no {what}"))
    } else {
        Ok(p)
    }
}
