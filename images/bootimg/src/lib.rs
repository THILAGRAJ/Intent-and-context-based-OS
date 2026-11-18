//! The Android boot image, version 0: the format a phone's bootloader (fastboot) expects
//! in its `boot` partition. Fabric writes it itself instead of depending on mkbootimg.
//!
//! Layout: one page of header, then the kernel, the initramfs ("ramdisk") and an empty
//! second stage, each padded to a whole page. All numbers are little-endian u32.

pub const MAGIC: &[u8; 8] = b"ANDROID!";
const CMDLINE: usize = 512;
const EXTRA_CMDLINE: usize = 1024;

/// Load addresses are `base + offset`, as phone makers publish them.
#[derive(Clone, Debug)]
pub struct Layout {
    pub base: u32,
    pub kernel_offset: u32,
    pub ramdisk_offset: u32,
    pub second_offset: u32,
    pub tags_offset: u32,
    pub page_size: u32,
}

impl Layout {
    /// The values postmarketOS uses for the OnePlus 6 and 6T.
    pub fn oneplus_sdm845() -> Layout {
        Layout {
            base: 0,
            kernel_offset: 0x8000,
            ramdisk_offset: 0x0100_0000,
            second_offset: 0x00f0_0000,
            tags_offset: 0x100,
            page_size: 4096,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Error {
    CmdlineTooLong,
    TooBig,
    BadPageSize,
}

pub fn pack(
    layout: &Layout,
    kernel: &[u8],
    ramdisk: &[u8],
    cmdline: &str,
) -> Result<Vec<u8>, Error> {
    let page = layout.page_size as usize;
    if !page.is_power_of_two() || page < 2048 {
        return Err(Error::BadPageSize);
    }
    let cmd = cmdline.as_bytes();
    // Both fields must keep a final NUL byte.
    if cmd.len() > CMDLINE - 1 + EXTRA_CMDLINE - 1 {
        return Err(Error::CmdlineTooLong);
    }
    let size = |b: &[u8]| u32::try_from(b.len()).map_err(|_| Error::TooBig);
    let mut h = Vec::with_capacity(page);
    h.extend_from_slice(MAGIC);
    for v in [
        size(kernel)?,
        layout.base.wrapping_add(layout.kernel_offset),
        size(ramdisk)?,
        layout.base.wrapping_add(layout.ramdisk_offset),
        0,
        layout.base.wrapping_add(layout.second_offset),
        layout.base.wrapping_add(layout.tags_offset),
        layout.page_size,
        0, // header version
        0, // OS version: none, so the bootloader skips its rollback check
    ] {
        h.extend_from_slice(&v.to_le_bytes());
    }
    h.extend_from_slice(&[0; 16]); // product name
    let (first, rest) = cmd.split_at(cmd.len().min(CMDLINE - 1));
    field(&mut h, first, CMDLINE);
    // The id field is a checksum the bootloader of an unlocked phone does not check.
    h.extend_from_slice(&[0; 32]);
    field(&mut h, rest, EXTRA_CMDLINE);
    let mut out = h;
    pad(&mut out, page);
    for part in [kernel, ramdisk] {
        out.extend_from_slice(part);
        pad(&mut out, page);
    }
    Ok(out)
}

fn field(out: &mut Vec<u8>, bytes: &[u8], len: usize) {
    out.extend_from_slice(bytes);
    out.resize(out.len() + len - bytes.len(), 0);
}

fn pad(out: &mut Vec<u8>, page: usize) {
    out.resize(out.len().div_ceil(page) * page, 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u32_at(b: &[u8], i: usize) -> u32 {
        u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
    }

    #[test]
    fn header_and_pages() {
        let img = pack(&Layout::oneplus_sdm845(), &[7; 5000], &[9; 10], "quiet").unwrap();
        assert_eq!(&img[..8], MAGIC);
        assert_eq!(u32_at(&img, 8), 5000);
        assert_eq!(u32_at(&img, 12), 0x8000);
        assert_eq!(u32_at(&img, 16), 10);
        assert_eq!(u32_at(&img, 20), 0x0100_0000);
        assert_eq!(u32_at(&img, 32), 0x100);
        assert_eq!(u32_at(&img, 36), 4096);
        assert_eq!(&img[64..70], b"quiet\0");
        // header page, two kernel pages, one ramdisk page
        assert_eq!(img.len(), 4 * 4096);
        assert_eq!(img[4096], 7);
        assert_eq!(img[3 * 4096], 9);
    }

    #[test]
    fn long_command_lines_spill_into_the_extra_field() {
        let cmd = "x".repeat(600);
        let img = pack(&Layout::oneplus_sdm845(), b"k", b"r", &cmd).unwrap();
        assert_eq!(img[64 + 510], b'x');
        assert_eq!(img[64 + 511], 0);
        let extra = 64 + 512 + 32;
        assert_eq!(&img[extra..extra + 89], "x".repeat(89).as_bytes());
        assert_eq!(img[extra + 89], 0);
        assert_eq!(
            pack(&Layout::oneplus_sdm845(), b"k", b"r", &"x".repeat(2000)),
            Err(Error::CmdlineTooLong)
        );
    }
}
