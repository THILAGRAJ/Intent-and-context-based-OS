//! The few C library calls std does not expose. std already links the C library,
//! so these need no extra crate. Everything unsafe in the demo lives in this crate.

use std::ffi::c_char;
use std::io;
use std::os::fd::RawFd;

unsafe extern "C" {
    fn ioctl(fd: i32, request: u64, ...) -> i32;
    fn mount(
        src: *const c_char,
        target: *const c_char,
        fstype: *const c_char,
        flags: u64,
        data: *const u8,
    ) -> i32;
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
    fn sethostname(name: *const u8, len: usize) -> i32;
    fn getpid() -> i32;
    fn mmap(addr: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
    fn munmap(addr: *mut u8, len: usize) -> i32;
}

const PROT_READ: i32 = 1;
const PROT_WRITE: i32 = 2;
const MAP_SHARED: i32 = 1;

/// Linux `_IOC` encoding: direction (2 bits), size (14), type (8), number (8).
pub const fn ioc(dir: u64, ty: u8, nr: u8, size: usize) -> u64 {
    (dir << 30) | ((size as u64) << 16) | ((ty as u64) << 8) | nr as u64
}
pub const fn iowr<T>(ty: u8, nr: u8) -> u64 {
    ioc(3, ty, nr, size_of::<T>())
}
pub const fn ior<T>(ty: u8, nr: u8) -> u64 {
    ioc(2, ty, nr, size_of::<T>())
}
pub const fn iow<T>(ty: u8, nr: u8) -> u64 {
    ioc(1, ty, nr, size_of::<T>())
}

/// Run an ioctl whose argument is a plain `#[repr(C)]` struct, retrying on EINTR.
pub fn ioctl_with<T>(fd: RawFd, request: u64, arg: &mut T) -> io::Result<()> {
    loop {
        // SAFETY: `arg` is a live, exclusively borrowed repr(C) struct whose size is
        // encoded in `request`; the kernel writes at most that many bytes into it.
        let r = unsafe { ioctl(fd, request, arg as *mut T) };
        if r == 0 {
            return Ok(());
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

/// Run an ioctl whose argument is a plain number rather than a pointer.
pub fn ioctl_value(fd: RawFd, request: u64, value: usize) -> io::Result<()> {
    // SAFETY: the kernel reads `value` as a number for these requests; no memory is shared.
    match unsafe { ioctl(fd, request, value) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// A shared, writable memory mapping of a device buffer. Unmapped on drop.
pub struct Mapping {
    ptr: *mut u8,
    len: usize,
}

// SAFETY: the mapping is plain memory owned by this value; access goes through &mut self.
unsafe impl Send for Mapping {}

impl Mapping {
    pub fn new(fd: RawFd, len: usize, offset: u64) -> io::Result<Mapping> {
        // SAFETY: we ask for a fresh shared mapping of `fd`; the kernel validates
        // fd, length and offset and returns MAP_FAILED (-1) on error.
        let ptr = unsafe {
            mmap(
                std::ptr::null_mut(),
                len,
                PROT_READ | PROT_WRITE,
                MAP_SHARED,
                fd,
                offset as i64,
            )
        };
        if ptr as isize == -1 {
            return Err(io::Error::last_os_error());
        }
        Ok(Mapping { ptr, len })
    }

    pub fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: `ptr` points to `len` mapped, writable bytes for as long as `self` lives.
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) }
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        // SAFETY: unmapping exactly the region `new` mapped, once.
        unsafe { munmap(self.ptr, self.len) };
    }
}

fn cstr(s: &str) -> io::Result<std::ffi::CString> {
    std::ffi::CString::new(s).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "nul byte"))
}

/// Mount a filesystem (no flags, no options). EBUSY (already mounted) counts as success.
pub fn mount_fs(source: &str, target: &str, fstype: &str) -> io::Result<()> {
    mount_with(source, target, fstype, 0)
}

/// Like `mount_fs`, but read-only (for the phone's firmware partition).
pub fn mount_read_only(source: &str, target: &str, fstype: &str) -> io::Result<()> {
    const MS_RDONLY: u64 = 1;
    mount_with(source, target, fstype, MS_RDONLY)
}

fn mount_with(source: &str, target: &str, fstype: &str, flags: u64) -> io::Result<()> {
    let (s, t, f) = (cstr(source)?, cstr(target)?, cstr(fstype)?);
    // SAFETY: all three are valid NUL-terminated strings that outlive the call; data is null.
    let r = unsafe { mount(s.as_ptr(), t.as_ptr(), f.as_ptr(), flags, std::ptr::null()) };
    let e = io::Error::last_os_error();
    match r {
        0 => Ok(()),
        _ if e.raw_os_error() == Some(16) => Ok(()),
        _ => Err(e),
    }
}

/// Collect every exited child without blocking (PID 1 inherits orphans and must reap them).
/// Returns how many were reaped.
pub fn reap_children() -> usize {
    const WNOHANG: i32 = 1;
    let mut n = 0;
    loop {
        let mut status = 0;
        // SAFETY: `status` is a valid out-pointer; WNOHANG makes the call non-blocking.
        if unsafe { waitpid(-1, &mut status, WNOHANG) } <= 0 {
            return n;
        }
        n += 1;
    }
}

pub fn set_hostname(name: &str) -> io::Result<()> {
    // SAFETY: pointer and length describe the bytes of `name`, which outlives the call.
    match unsafe { sethostname(name.as_ptr(), name.len()) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

pub fn pid() -> i32 {
    // SAFETY: getpid has no preconditions.
    unsafe { getpid() }
}
