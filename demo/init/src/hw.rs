//! Finding hardware without udev: which drivers the machine needs, and where a named
//! partition lives. Both read the kernel's own description of the machine under /sys.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Every driver alias the kernel lists for the devices it found (one `modalias` file per
/// device). Loading these is what udev's "coldplug" does at boot.
pub fn modaliases(sys_devices: &Path) -> Vec<String> {
    let mut out = BTreeSet::new();
    let mut stack = vec![sys_devices.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            let Ok(t) = e.file_type() else { continue };
            // /sys is full of links back up the tree; following them would never end.
            if t.is_symlink() {
                continue;
            }
            if t.is_dir() {
                stack.push(e.path());
            } else if e.file_name() == "modalias"
                && let Ok(a) = fs::read_to_string(e.path())
                && !a.trim().is_empty()
            {
                out.insert(a.trim().to_string());
            }
        }
    }
    out.into_iter().collect()
}

/// The device node (such as "sda17") of the partition with this name, from the
/// `PARTNAME=` line the kernel writes in each block device's `uevent` file.
pub fn partition(sys_class_block: &Path, name: &str) -> Option<String> {
    let mut found: Vec<String> = fs::read_dir(sys_class_block)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let ev = fs::read_to_string(e.path().join("uevent")).ok()?;
            let field = |k: &str| {
                ev.lines()
                    .find_map(|l| l.strip_prefix(k).map(str::to_string))
            };
            (field("PARTNAME=")? == name).then(|| field("DEVNAME="))?
        })
        .collect();
    found.sort();
    found.into_iter().next()
}
