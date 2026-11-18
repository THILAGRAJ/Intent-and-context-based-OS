//! Fabric init (stage D5): the first program the kernel starts on a Fabric device image.
//!
//! It mounts the kernel filesystems, names the machine, loads the listed drivers, writes
//! the Wi-Fi settings, and then keeps the network, the hub (if this device is the hub) and
//! the Fabric screen running for as long as the device is on. It never exits: if PID 1
//! exits the kernel stops.
//!
//! Settings come from /etc/fabric/device.conf (see `config.rs`). Messages go to the console.

mod config;
mod hw;
mod supervise;

use config::{Config, WPA_CONF};
use fabric_platform_linux::process;
use std::time::{Duration, Instant};
use supervise::{Processes, Supervisor};

const CONF: &str = "/etc/fabric/device.conf";

fn main() {
    let conf = match std::fs::read_to_string(CONF)
        .map_err(|e| e.to_string())
        .and_then(|t| Config::parse(&t).map_err(|e| format!("{e:?}")))
    {
        Ok(c) => c,
        Err(e) => {
            say(&format!(
                "cannot use {CONF}: {e}; starting as a phone with defaults"
            ));
            Config::parse("").expect("defaults are valid")
        }
    };
    if process::pid() == 1 {
        boot(&conf);
    }
    let mut sup = Supervisor::new(Processes, conf.services(), Instant::now());
    loop {
        sup.tick(Instant::now());
        for line in sup.log.drain(..) {
            say(&line);
        }
        if process::pid() == 1 {
            process::reap_children();
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// One-time machine setup that only PID 1 does.
fn boot(conf: &Config) {
    for (src, dir, fs) in [
        ("proc", "/proc", "proc"),
        ("sysfs", "/sys", "sysfs"),
        ("devtmpfs", "/dev", "devtmpfs"),
        ("tmpfs", "/run", "tmpfs"),
        ("tmpfs", "/tmp", "tmpfs"),
    ] {
        let _ = std::fs::create_dir_all(dir);
        if let Err(e) = process::mount_fs(src, dir, fs) {
            say(&format!("mount {dir}: {e}"));
        }
    }
    if let Err(e) = process::set_hostname(&format!("fabric-{}", conf.kind)) {
        say(&format!("hostname: {e}"));
    }
    if let Some(name) = &conf.data_partition {
        mount_data(name);
    }
    coldplug();
    for m in &conf.modules {
        let ok = std::process::Command::new("/sbin/modprobe")
            .arg(m)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            say(&format!("could not load driver {m}"));
        }
    }
    let _ = std::process::Command::new("/sbin/ip")
        .args(["link", "set", "lo", "up"])
        .status();
    if let Some(wpa) = conf.wpa_conf()
        && let Err(e) = write_private(WPA_CONF, &wpa)
    {
        say(&format!("Wi-Fi settings: {e}"));
    }
    say(&format!("Fabric {} ({}) ready", conf.kind, conf.role));
}

/// Mount the named partition read-only at /data. Devices can take a moment to appear.
fn mount_data(name: &str) {
    for _ in 0..20 {
        if let Some(dev) = hw::partition(std::path::Path::new("/sys/class/block"), name) {
            let _ = std::fs::create_dir_all("/data");
            match process::mount_read_only(&format!("/dev/{dev}"), "/data", "ext4") {
                Ok(()) => return say(&format!("data partition {name} on /data")),
                Err(e) => return say(&format!("mount {name}: {e}")),
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    say(&format!("no partition named {name}"));
}

/// Load the drivers for every device the kernel found, as udev would.
fn coldplug() {
    let aliases = hw::modaliases(std::path::Path::new("/sys/devices"));
    for chunk in aliases.chunks(64) {
        let _ = std::process::Command::new("/sbin/modprobe")
            .args(["-q", "-a"])
            .args(chunk)
            .status();
    }
    say(&format!("checked drivers for {} devices", aliases.len()));
}

/// Write a file only root can read (it holds the Wi-Fi password).
fn write_private(path: &str, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(dir) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?
        .write_all(text.as_bytes())
}

fn say(msg: &str) {
    eprintln!("fabric-init: {msg}");
}

#[cfg(test)]
mod tests;
