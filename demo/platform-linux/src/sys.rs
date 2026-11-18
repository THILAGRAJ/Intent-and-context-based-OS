//! The few C library calls std does not expose. std already links the C library,
//! so these need no extra crate. Everything unsafe in the demo lives in this crate.

use std::io;
use std::os::fd::RawFd;

unsafe extern "C" {
    fn ioctl(fd: i32, request: u64, ...) -> i32;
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
