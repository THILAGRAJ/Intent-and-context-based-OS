//! The device's settings (`/etc/fabric/device.conf`): plain `key = value` lines,
//! `#` starts a comment. Turned into the list of programs init keeps running.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// phone, laptop, tv, tablet or watch.
    pub kind: String,
    /// device, hub, or both (a laptop can be the hub and a screen at once).
    pub role: String,
    /// Where the hub listens (role hub/both) or where the device finds it.
    pub hub: String,
    pub hub_listen: String,
    pub wifi_ssid: Option<String>,
    pub wifi_psk: Option<String>,
    pub net_iface: String,
    /// Kernel modules to load before anything starts (display, input, Wi-Fi drivers).
    pub modules: Vec<String>,
    /// Hardware helper daemons started before the network, such as the Qualcomm
    /// remote-processor helpers the OnePlus 6 needs for Wi-Fi. Each is a command line.
    pub helpers: Vec<Vec<String>>,
    /// A partition (by name, such as "userdata") mounted read-only at /data, holding
    /// firmware too large for the boot image.
    pub data_partition: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum ConfigError {
    BadLine(usize),
    UnknownKey(String),
    BadValue(&'static str, String),
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, ConfigError> {
        let mut kv = BTreeMap::new();
        for (n, line) in text.lines().enumerate() {
            // Only whole lines are comments, so a Wi-Fi name or password may contain '#'.
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (k, v) = line.split_once('=').ok_or(ConfigError::BadLine(n + 1))?;
            kv.insert(k.trim().to_string(), v.trim().to_string());
        }
        let known = [
            "kind",
            "role",
            "hub",
            "hub_listen",
            "wifi_ssid",
            "wifi_psk",
            "net_iface",
            "modules",
            "helpers",
            "data_partition",
        ];
        if let Some(k) = kv.keys().find(|k| !known.contains(&k.as_str())) {
            return Err(ConfigError::UnknownKey(k.clone()));
        }
        let get = |k: &str| kv.get(k).filter(|v| !v.is_empty()).cloned();
        let kind = get("kind").unwrap_or_else(|| "phone".into());
        if !["phone", "laptop", "tv", "tablet", "watch"].contains(&kind.as_str()) {
            return Err(ConfigError::BadValue("kind", kind));
        }
        let role = get("role").unwrap_or_else(|| "device".into());
        if !["device", "hub", "both"].contains(&role.as_str()) {
            return Err(ConfigError::BadValue("role", role));
        }
        let wifi_ssid = get("wifi_ssid");
        // Values go into a wpa_supplicant file; quotes or newlines could inject settings.
        for (k, v) in [("wifi_ssid", &wifi_ssid), ("wifi_psk", &get("wifi_psk"))] {
            if v.as_ref().is_some_and(|v| v.contains(['"', '\n', '\\'])) {
                return Err(ConfigError::BadValue(k, v.clone().unwrap()));
            }
        }
        let net_iface = get("net_iface")
            .unwrap_or_else(|| if wifi_ssid.is_some() { "wlan0" } else { "eth0" }.into());
        Ok(Config {
            kind,
            role,
            hub: get("hub").unwrap_or_else(|| "127.0.0.1:7879".into()),
            hub_listen: get("hub_listen").unwrap_or_else(|| "0.0.0.0:7879".into()),
            wifi_psk: get("wifi_psk"),
            wifi_ssid,
            net_iface,
            modules: get("modules")
                .map(|m| m.split_whitespace().map(String::from).collect())
                .unwrap_or_default(),
            data_partition: get("data_partition"),
            helpers: get("helpers")
                .map(|h| {
                    h.split(';')
                        .map(|c| c.split_whitespace().map(String::from).collect::<Vec<_>>())
                        .filter(|c| !c.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
        })
    }

    /// The wpa_supplicant settings for the configured network, if any.
    pub fn wpa_conf(&self) -> Option<String> {
        let ssid = self.wifi_ssid.as_ref()?;
        let key = match &self.wifi_psk {
            Some(psk) => format!("    psk=\"{psk}\"\n"),
            None => "    key_mgmt=NONE\n".into(),
        };
        Some(format!(
            "ctrl_interface=/run/wpa_supplicant\nnetwork={{\n    ssid=\"{ssid}\"\n{key}}}\n"
        ))
    }

    /// Every program init keeps running for this device, in start order.
    pub fn services(&self) -> Vec<Service> {
        let mut out = vec![];
        for (i, cmd) in self.helpers.iter().enumerate() {
            let args: Vec<&str> = cmd[1..].iter().map(String::as_str).collect();
            out.push(Service::new(&format!("helper{}", i + 1), &cmd[0], &args));
        }
        if self.wifi_ssid.is_some() {
            out.push(Service::new(
                "wifi",
                "/sbin/wpa_supplicant",
                &["-i", &self.net_iface, "-c", WPA_CONF, "-D", "nl80211"],
            ));
        }
        out.push(Service::new(
            "dhcp",
            "/sbin/udhcpc",
            &["-f", "-i", &self.net_iface, "-s", UDHCPC_SCRIPT],
        ));
        if self.role != "device" {
            out.push(
                Service::new("hub", "/usr/bin/fabric-demo-hub", &[])
                    .env("FABRIC_LINK_ADDR", &self.hub_listen),
            );
        }
        if self.role != "hub" {
            let hub = if self.role == "both" {
                "127.0.0.1:7879"
            } else {
                &self.hub
            };
            out.push(
                Service::new("screen", "/usr/bin/fabric-device", &[])
                    .env("FABRIC_DISPLAY", "native")
                    .env("FABRIC_KIND", &self.kind)
                    .env("FABRIC_HUB", hub),
            );
        }
        out
    }
}

pub const WPA_CONF: &str = "/run/fabric/wpa.conf";
/// Shipped in every image (images/files/udhcpc.script).
pub const UDHCPC_SCRIPT: &str = "/usr/share/fabric/udhcpc.script";

#[derive(Clone, Debug, PartialEq)]
pub struct Service {
    pub name: String,
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

impl Service {
    pub fn new(name: &str, program: &str, args: &[&str]) -> Service {
        Service {
            name: name.into(),
            program: program.into(),
            args: args.iter().map(|a| a.to_string()).collect(),
            env: vec![],
        }
    }

    pub fn env(mut self, k: &str, v: &str) -> Service {
        self.env.push((k.into(), v.into()));
        self
    }
}
