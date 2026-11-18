//! A panel through DRM/KMS: find a connected output, take its preferred mode, allocate
//! one 32-bit "dumb" buffer, map it, and show it. Drawing is a copy into that buffer.
//!
//! The structs mirror `include/uapi/drm/drm_mode.h` (64-bit layout).

use crate::sys::{Mapping, ioctl_with, iowr};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;

#[repr(C)]
#[derive(Default)]
pub(crate) struct CardRes {
    fb_id_ptr: u64,
    crtc_id_ptr: u64,
    connector_id_ptr: u64,
    encoder_id_ptr: u64,
    count_fbs: u32,
    count_crtcs: u32,
    count_connectors: u32,
    count_encoders: u32,
    min_width: u32,
    max_width: u32,
    min_height: u32,
    max_height: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct ModeInfo {
    clock: u32,
    hdisplay: u16,
    hsync_start: u16,
    hsync_end: u16,
    htotal: u16,
    hskew: u16,
    vdisplay: u16,
    vsync_start: u16,
    vsync_end: u16,
    vtotal: u16,
    vscan: u16,
    vrefresh: u32,
    flags: u32,
    kind: u32,
    name: [u8; 32],
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct GetConnector {
    encoders_ptr: u64,
    modes_ptr: u64,
    props_ptr: u64,
    prop_values_ptr: u64,
    count_modes: u32,
    count_props: u32,
    count_encoders: u32,
    encoder_id: u32,
    connector_id: u32,
    connector_type: u32,
    connector_type_id: u32,
    connection: u32,
    mm_width: u32,
    mm_height: u32,
    subpixel: u32,
    pad: u32,
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct GetEncoder {
    encoder_id: u32,
    encoder_type: u32,
    crtc_id: u32,
    possible_crtcs: u32,
    possible_clones: u32,
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct Crtc {
    set_connectors_ptr: u64,
    count_connectors: u32,
    crtc_id: u32,
    fb_id: u32,
    x: u32,
    y: u32,
    gamma_size: u32,
    mode_valid: u32,
    mode: ModeInfo,
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct CreateDumb {
    height: u32,
    width: u32,
    bpp: u32,
    flags: u32,
    handle: u32,
    pitch: u32,
    size: u64,
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct FbCmd {
    fb_id: u32,
    width: u32,
    height: u32,
    pitch: u32,
    bpp: u32,
    depth: u32,
    handle: u32,
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct MapDumb {
    handle: u32,
    pad: u32,
    offset: u64,
}

const D: u8 = b'd';
const GETRESOURCES: u64 = iowr::<CardRes>(D, 0xA0);
const SETCRTC: u64 = iowr::<Crtc>(D, 0xA2);
const GETENCODER: u64 = iowr::<GetEncoder>(D, 0xA6);
const GETCONNECTOR: u64 = iowr::<GetConnector>(D, 0xA7);
const ADDFB: u64 = iowr::<FbCmd>(D, 0xAE);
const CREATE_DUMB: u64 = iowr::<CreateDumb>(D, 0xB2);
const MAP_DUMB: u64 = iowr::<MapDumb>(D, 0xB3);
const CONNECTED: u32 = 1;

fn ptr<T>(v: &mut [T]) -> u64 {
    v.as_mut_ptr() as u64
}

/// An open panel with a mapped XRGB8888 buffer that is on screen.
pub struct Panel {
    _card: File,
    map: Mapping,
    pub width: i32,
    pub height: i32,
    pitch: usize,
}

impl Panel {
    /// Open `path` (for example /dev/dri/card0) and light the first connected output.
    pub fn open(path: &str) -> io::Result<Panel> {
        let card = OpenOptions::new().read(true).write(true).open(path)?;
        let fd = card.as_raw_fd();
        let fail = |m: &str| io::Error::new(io::ErrorKind::NotFound, m.to_string());

        // Resources, in the usual two calls: counts first, then the id lists.
        let mut res = CardRes::default();
        ioctl_with(fd, GETRESOURCES, &mut res)?;
        let mut crtcs = vec![0u32; res.count_crtcs as usize];
        let mut conns = vec![0u32; res.count_connectors as usize];
        let mut encs = vec![0u32; res.count_encoders as usize];
        let mut res = CardRes {
            crtc_id_ptr: ptr(&mut crtcs),
            connector_id_ptr: ptr(&mut conns),
            encoder_id_ptr: ptr(&mut encs),
            count_crtcs: crtcs.len() as u32,
            count_connectors: conns.len() as u32,
            count_encoders: encs.len() as u32,
            ..CardRes::default()
        };
        ioctl_with(fd, GETRESOURCES, &mut res)?;

        let (conn, mode) = conns
            .iter()
            .find_map(|&id| connected(fd, id).ok().flatten())
            .ok_or_else(|| fail("no connected display"))?;
        let crtc_id = pick_crtc(fd, &conn, &crtcs).ok_or_else(|| fail("no usable CRTC"))?;

        let (width, height) = (mode.hdisplay as u32, mode.vdisplay as u32);
        let mut dumb = CreateDumb {
            width,
            height,
            bpp: 32,
            ..CreateDumb::default()
        };
        ioctl_with(fd, CREATE_DUMB, &mut dumb)?;
        let mut fb = FbCmd {
            width,
            height,
            pitch: dumb.pitch,
            bpp: 32,
            depth: 24,
            handle: dumb.handle,
            ..FbCmd::default()
        };
        ioctl_with(fd, ADDFB, &mut fb)?;
        let mut m = MapDumb {
            handle: dumb.handle,
            ..MapDumb::default()
        };
        ioctl_with(fd, MAP_DUMB, &mut m)?;
        let map = Mapping::new(fd, dumb.size as usize, m.offset)?;

        let mut ids = [conn.connector_id];
        let mut set = Crtc {
            set_connectors_ptr: ptr(&mut ids),
            count_connectors: 1,
            crtc_id,
            fb_id: fb.fb_id,
            mode_valid: 1,
            mode,
            ..Crtc::default()
        };
        ioctl_with(fd, SETCRTC, &mut set)?;
        Ok(Panel {
            _card: card,
            map,
            width: width as i32,
            height: height as i32,
            pitch: dumb.pitch as usize,
        })
    }

    /// Write one row of 0x00RRGGBB pixels at row `y` (XRGB8888 is little-endian BGRX in memory).
    pub fn write_row(&mut self, y: i32, row: &[u32]) {
        if y < 0 || y >= self.height {
            return;
        }
        let start = y as usize * self.pitch;
        let n = row.len().min(self.width as usize);
        let dst = &mut self.map.bytes()[start..start + n * 4];
        for (d, p) in dst.chunks_exact_mut(4).zip(row) {
            d.copy_from_slice(&p.to_le_bytes());
        }
    }
}

/// The connector with this id, and its preferred mode, if a display is plugged in.
fn connected(fd: i32, id: u32) -> io::Result<Option<(GetConnector, ModeInfo)>> {
    let mut c = GetConnector {
        connector_id: id,
        ..GetConnector::default()
    };
    ioctl_with(fd, GETCONNECTOR, &mut c)?;
    if c.connection != CONNECTED || c.count_modes == 0 {
        return Ok(None);
    }
    let mut modes = vec![ModeInfo::default(); c.count_modes as usize];
    let mut encs = vec![0u32; c.count_encoders as usize];
    let mut c = GetConnector {
        connector_id: id,
        modes_ptr: ptr(&mut modes),
        count_modes: modes.len() as u32,
        encoders_ptr: ptr(&mut encs),
        count_encoders: encs.len() as u32,
        ..GetConnector::default()
    };
    ioctl_with(fd, GETCONNECTOR, &mut c)?;
    const PREFERRED: u32 = 1 << 3;
    let mode = modes
        .iter()
        .find(|m| m.kind & PREFERRED != 0)
        .or(modes.first())
        .copied();
    if c.encoder_id == 0 {
        c.encoder_id = encs.first().copied().unwrap_or(0);
    }
    Ok(mode.map(|m| (c, m)))
}

/// The CRTC the connector's encoder drives now, or the first one it can drive.
fn pick_crtc(fd: i32, conn: &GetConnector, crtcs: &[u32]) -> Option<u32> {
    let mut e = GetEncoder {
        encoder_id: conn.encoder_id,
        ..GetEncoder::default()
    };
    ioctl_with(fd, GETENCODER, &mut e).ok()?;
    if e.crtc_id != 0 {
        return Some(e.crtc_id);
    }
    crtcs
        .iter()
        .enumerate()
        .find(|(i, _)| e.possible_crtcs & (1 << i) != 0)
        .map(|(_, &c)| c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn struct_layouts_match_the_kernel() {
        assert_eq!(size_of::<CardRes>(), 64);
        assert_eq!(size_of::<ModeInfo>(), 68);
        assert_eq!(size_of::<GetConnector>(), 80);
        assert_eq!(size_of::<GetEncoder>(), 20);
        assert_eq!(size_of::<Crtc>(), 104);
        assert_eq!(size_of::<CreateDumb>(), 32);
        assert_eq!(size_of::<FbCmd>(), 28);
        assert_eq!(size_of::<MapDumb>(), 16);
    }

    #[test]
    fn ioctl_numbers_match_the_kernel() {
        // Values from the kernel headers on x86_64 and arm64.
        assert_eq!(GETRESOURCES, 0xC040_64A0);
        assert_eq!(GETCONNECTOR, 0xC050_64A7);
        assert_eq!(SETCRTC, 0xC068_64A2);
        assert_eq!(CREATE_DUMB, 0xC020_64B2);
        assert_eq!(MAP_DUMB, 0xC010_64B3);
        assert_eq!(ADDFB, 0xC01C_64AE);
    }

    #[test]
    fn missing_card_is_an_error_not_a_panic() {
        assert!(Panel::open("/nonexistent/card0").is_err());
    }
}
