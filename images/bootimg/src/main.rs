//! `fabric-bootimg KERNEL INITRAMFS "CMDLINE" OUT`: write an Android boot image for the
//! OnePlus 6/6T (see `images/README.md`).

use fabric_bootimg::{Layout, pack};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [kernel, ramdisk, cmdline, out] = args.as_slice() else {
        eprintln!("usage: fabric-bootimg KERNEL INITRAMFS CMDLINE OUT");
        std::process::exit(2);
    };
    let read = |p: &str| std::fs::read(p).unwrap_or_else(|e| fail(&format!("{p}: {e}")));
    let img = pack(
        &Layout::oneplus_sdm845(),
        &read(kernel),
        &read(ramdisk),
        cmdline,
    )
    .unwrap_or_else(|e| fail(&format!("{e:?}")));
    std::fs::write(out, &img).unwrap_or_else(|e| fail(&format!("{out}: {e}")));
    println!("{out}: {} bytes", img.len());
}

fn fail(msg: &str) -> ! {
    eprintln!("fabric-bootimg: {msg}");
    std::process::exit(1);
}
