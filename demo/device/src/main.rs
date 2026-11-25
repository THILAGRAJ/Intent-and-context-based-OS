//! The Fabric device program for Linux: the shared device core (`fabric_device`) drawing
//! on the native panel or the developer simulator.
//!
//! Display: `FABRIC_DISPLAY=native` draws on the device's own panel through DRM/KMS
//! (`FABRIC_CARD`, default /dev/dri/card0) and reads touch and keys from evdev
//! (`FABRIC_INPUT`, default /dev/input). Otherwise frames go to the developer simulator
//! (`FABRIC_SIM`, default 127.0.0.1:7880).
//!
//! Settings: FABRIC_HUB (default 127.0.0.1:7879), FABRIC_KIND (phone, watch, tv, tablet, laptop),
//! FABRIC_KEYS (default /etc/fabric/keys): this device's pairing with its hub, made by
//! `fabric-keys pair`. The link to the hub is always authenticated and encrypted.

use fabric_device::{App, Display, Link, Native, Pairing, Sim, connect_forever};
use fabric_render::logical_size;
use std::sync::mpsc::channel;

fn main() -> std::io::Result<()> {
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
    let hub = env(
        "FABRIC_HUB",
        &format!("127.0.0.1:{}", fabric_link::DEFAULT_PORT),
    );
    let kind = env("FABRIC_KIND", "phone");
    let keys = std::path::PathBuf::from(env("FABRIC_KEYS", "/etc/fabric/keys"));
    let pairing = Pairing::load(&keys)?;
    let mut screen: Box<dyn Display> = if env("FABRIC_DISPLAY", "sim") == "native" {
        let card = env("FABRIC_CARD", "/dev/dri/card0");
        let native = Native::open(
            &card,
            &env("FABRIC_INPUT", "/dev/input"),
            logical_size(&kind),
        )?;
        println!("Fabric {kind}: drawing on {card}, hub {hub}");
        Box::new(native)
    } else {
        let sim = Sim::default();
        let at = sim.serve(&env("FABRIC_SIM", "127.0.0.1:7880"))?;
        println!("Fabric {kind}: simulator at http://{at}/, hub {hub}");
        Box::new(sim)
    };
    let (tx, rx) = channel();
    let link = Link::default();
    let hub_key = pairing.hub;
    connect_forever(hub, pairing, kind.clone(), link.clone(), tx);
    let mut app = App::new(kind);
    app.set_hub(hub_key);
    app.run(screen.as_mut(), &link, &rx);
    Ok(())
}
