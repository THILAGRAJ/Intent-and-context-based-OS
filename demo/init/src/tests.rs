use crate::config::{Config, ConfigError, Service};
use crate::supervise::{Runner, Supervisor};
use std::time::{Duration, Instant};

#[test]
fn defaults_make_a_phone_on_ethernet() {
    let c = Config::parse("").unwrap();
    assert_eq!(
        (c.kind.as_str(), c.role.as_str(), c.net_iface.as_str()),
        ("phone", "device", "eth0")
    );
    let names: Vec<_> = c.services().into_iter().map(|s| s.name).collect();
    assert_eq!(names, ["dhcp", "screen"]);
}

#[test]
fn phone_on_wifi_runs_wifi_dhcp_and_screen() {
    let c = Config::parse("kind = phone\n# the mini PC\nhub = 192.168.1.20:7879\nwifi_ssid = Home\nwifi_psk = secret #pass\nmodules = msm ath10k_snoc\n").unwrap();
    assert_eq!(c.net_iface, "wlan0");
    assert_eq!(c.modules, ["msm", "ath10k_snoc"]);
    let s = c.services();
    assert_eq!(s[0].name, "wifi");
    let screen = s.iter().find(|s| s.name == "screen").unwrap();
    assert!(
        screen
            .env
            .contains(&("FABRIC_HUB".into(), "192.168.1.20:7879".into()))
    );
    assert!(
        screen
            .env
            .contains(&("FABRIC_DISPLAY".into(), "native".into()))
    );
    let wpa = c.wpa_conf().unwrap();
    assert!(wpa.contains("ssid=\"Home\"") && wpa.contains("psk=\"secret #pass\""));
}

#[test]
fn a_laptop_can_be_hub_and_screen() {
    let c = Config::parse("kind=laptop\nrole=both\n").unwrap();
    let s = c.services();
    let names: Vec<_> = s.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["dhcp", "hub", "screen"]);
    let screen = s.iter().find(|s| s.name == "screen").unwrap();
    assert!(
        screen
            .env
            .contains(&("FABRIC_HUB".into(), "127.0.0.1:7879".into()))
    );
}

#[test]
fn bad_settings_are_refused() {
    assert_eq!(
        Config::parse("kind=toaster"),
        Err(ConfigError::BadValue("kind", "toaster".into()))
    );
    assert_eq!(
        Config::parse("colour=red"),
        Err(ConfigError::UnknownKey("colour".into()))
    );
    assert_eq!(Config::parse("just words"), Err(ConfigError::BadLine(1)));
    assert!(matches!(
        Config::parse("wifi_ssid=a\""),
        Err(ConfigError::BadValue("wifi_ssid", _))
    ));
    assert!(
        Config::parse("wifi_ssid=x\nwifi_psk=p\"q").is_err(),
        "no injection through the password"
    );
}

/// Fake processes: each start returns a handle; tests decide when they exit.
#[derive(Default)]
struct Fake {
    started: Vec<String>,
    exit_now: bool,
    fail_start: bool,
}

impl Runner for Fake {
    type Handle = ();
    fn start(&mut self, s: &Service) -> std::io::Result<()> {
        if self.fail_start {
            return Err(std::io::Error::other("no such file"));
        }
        self.started.push(s.name.clone());
        Ok(())
    }
    fn exited(&mut self, _: &mut ()) -> bool {
        self.exit_now
    }
}

fn sup(now: Instant) -> Supervisor<Fake> {
    Supervisor::new(
        Fake::default(),
        vec![Service::new("screen", "/x", &[])],
        now,
    )
}

#[test]
fn crashes_restart_with_growing_pauses() {
    let t0 = Instant::now();
    let s = |n: u64| t0 + Duration::from_millis(n);
    let mut sv = sup(t0);
    sv.tick(t0);
    assert_eq!(sv.running(), ["screen"]);
    let mut restarts = vec![];
    let mut now = t0;
    for _ in 0..7 {
        // Crash right away, then find the first moment it starts again.
        set_exit(&mut sv, true);
        sv.tick(now);
        set_exit(&mut sv, false);
        let crashed = now;
        while sv.running().is_empty() {
            now += Duration::from_millis(100);
            sv.tick(now);
        }
        restarts.push((now - crashed).as_secs());
    }
    assert_eq!(restarts, [1, 2, 4, 8, 16, 30, 30]);
    let _ = s(0);
}

#[test]
fn a_long_healthy_run_resets_the_pause() {
    let t0 = Instant::now();
    let mut sv = sup(t0);
    sv.tick(t0);
    for crash_at in [0u64, 2, 6] {
        set_exit(&mut sv, true);
        sv.tick(t0 + Duration::from_secs(crash_at));
        set_exit(&mut sv, false);
        sv.tick(t0 + Duration::from_secs(crash_at + 10));
    }
    // Now it runs for two minutes, then crashes: the pause is back to one second.
    let crash = t0 + Duration::from_secs(16 + 120);
    set_exit(&mut sv, true);
    sv.tick(crash);
    set_exit(&mut sv, false);
    sv.tick(crash + Duration::from_millis(999));
    assert!(sv.running().is_empty());
    sv.tick(crash + Duration::from_secs(1));
    assert_eq!(sv.running(), ["screen"]);
}

#[test]
fn a_missing_program_is_retried_not_fatal() {
    let t0 = Instant::now();
    let mut sv = Supervisor::new(
        Fake {
            fail_start: true,
            ..Fake::default()
        },
        vec![Service::new("hub", "/nope", &[])],
        t0,
    );
    sv.tick(t0);
    assert!(sv.running().is_empty());
    assert!(sv.log[0].contains("failed to start"));
}

fn set_exit(sv: &mut Supervisor<Fake>, v: bool) {
    sv.runner_mut().exit_now = v;
}

#[test]
fn helpers_start_before_the_network() {
    let c = Config::parse("helpers = /usr/bin/pd-mapper; /usr/bin/rmtfs -r -P -s ;").unwrap();
    let s = c.services();
    assert_eq!(s[0].name, "helper1");
    assert_eq!(s[1].program, "/usr/bin/rmtfs");
    assert_eq!(s[1].args, ["-r", "-P", "-s"]);
    assert_eq!(s[2].name, "dhcp");
    assert_eq!(s.len(), 4, "two helpers, dhcp, screen");
}

fn scratch(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("fabric-init-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn finds_driver_aliases_once_each() {
    let d = scratch("alias");
    for (dir, alias) in [("a", "pci:v8086"), ("a/b", "usb:v05AC"), ("c", "pci:v8086")] {
        std::fs::create_dir_all(d.join(dir)).unwrap();
        std::fs::write(d.join(dir).join("modalias"), format!("{alias}\n")).unwrap();
    }
    std::os::unix::fs::symlink(&d, d.join("c/loop")).unwrap();
    assert_eq!(crate::hw::modaliases(&d), ["pci:v8086", "usb:v05AC"]);
}

#[test]
fn finds_a_partition_by_name() {
    let d = scratch("part");
    for (dev, name) in [("sda16", "boot_a"), ("sda17", "userdata"), ("sda", "")] {
        std::fs::create_dir_all(d.join(dev)).unwrap();
        let line = if name.is_empty() {
            String::new()
        } else {
            format!("PARTNAME={name}\n")
        };
        std::fs::write(
            d.join(dev).join("uevent"),
            format!("MAJOR=8\nDEVNAME={dev}\n{line}"),
        )
        .unwrap();
    }
    assert_eq!(
        crate::hw::partition(&d, "userdata").as_deref(),
        Some("sda17")
    );
    assert_eq!(crate::hw::partition(&d, "system"), None);
}

#[test]
fn every_image_settings_file_is_valid() {
    for (name, text) in [
        ("qemu", include_str!("../../../images/targets/qemu.conf")),
        (
            "laptop",
            include_str!("../../../images/targets/laptop.conf"),
        ),
        ("hub", include_str!("../../../images/targets/hub.conf")),
        (
            "tv-pi5",
            include_str!("../../../images/targets/tv-pi5.conf"),
        ),
        (
            "oneplus6",
            include_str!("../../../images/targets/oneplus6.conf"),
        ),
    ] {
        let c = Config::parse(text).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!(!c.services().is_empty(), "{name} starts something");
    }
    let phone = Config::parse(include_str!("../../../images/targets/oneplus6.conf")).unwrap();
    assert_eq!(phone.helpers.len(), 3);
    assert_eq!(phone.data_partition.as_deref(), Some("userdata"));
}
