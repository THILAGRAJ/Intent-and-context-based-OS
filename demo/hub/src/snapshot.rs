//! Draw what a phone would show, from the hub itself: `fabric-demo-hub snapshot SCENE DIR
//! [AT[=INPUT]]...` plays a recorded scene in virtual time and saves the phone's screen at
//! each second `AT` as a PPM picture, after applying `INPUT` (a touch, an action or words)
//! at that second. Nothing is sent anywhere.
//!
//! It runs the same engine and the same painter a phone runs, so it is how the look is
//! checked without a device, and the start of hub-drawn screens for devices too weak to
//! paint their own.

use crate::actions::{self, Asker};
use crate::compose::{Device, compose};
use crate::moment::Moment;
use fabric_render::canvas::Canvas;
use fabric_render::ui::{Images, Ui};
use std::io::Write;
use std::path::Path;

/// The phone size drawn: a 720 x 1600 panel less Android's bars, at 2 pixels per point.
const LOGICAL: (i32, i32) = (360, 760);
const SCALE: i32 = 2;

pub fn run(args: &[String]) -> std::io::Result<()> {
    let (Some(name), Some(dir)) = (args.first(), args.get(1)) else {
        return Err(std::io::Error::other(
            "usage: fabric-demo-hub snapshot SCENE DIR [AT[=INPUT]]...",
        ));
    };
    let events = crate::replay::scene(name)
        .ok_or_else(|| std::io::Error::other(format!("no recorded scene {name}")))?;
    let mut shots: Vec<(u64, Option<String>)> = vec![];
    for a in &args[2..] {
        let (at, input) = match a.split_once('=') {
            Some((at, i)) => (at, Some(i.to_string())),
            None => (a.as_str(), None),
        };
        let at = at
            .parse()
            .map_err(|_| std::io::Error::other(format!("not a second: {at}")))?;
        shots.push((at, input));
    }
    let until = shots.iter().map(|s| s.0).max().unwrap_or(0);
    let (catalog, devices) = (
        crate::apps::catalog(),
        [Device {
            id: 1,
            kind: "phone".into(),
        }],
    );
    let start = 1_000_000;
    let mut m = Moment::default();
    let mut images = Images::new();
    let mut calm = crate::calm::Calm::default();
    for at in 0..=until {
        let now = start + at;
        for e in events.iter().filter(|e| e.at == at) {
            if let Some((from, text)) = crate::replay::apply(&mut m, e, now) {
                m.apply_input(&from, &text, now);
            }
        }
        if at % 5 == 0 {
            crate::gate::release(&mut m, now);
            actions::expire(&mut m, now);
        }
        for (_, input) in shots.iter().filter(|s| s.0 == at) {
            if let Some(text) = input {
                if text.starts_with("act:") {
                    let asker = Asker {
                        kind: "phone",
                        id: 1,
                    };
                    actions::act(&mut m, &catalog, asker, text, now);
                } else {
                    m.apply_input("phone", text, now);
                }
            }
        }
        // The phone's screen settles every second, as on a real device.
        let Some(s) = compose(&m, &devices, now).into_iter().next() else {
            continue;
        };
        let screen = crate::hub::to_link_calm(&s, "phone", &m, now, &mut calm);
        if !shots.iter().any(|s| s.0 == at) {
            continue;
        }
        for i in std::iter::once(&screen.leader).chain(&screen.rest) {
            if let Some(img) = crate::images::get(&i.image).and_then(fabric_render::image::decode) {
                images.insert(i.image.clone(), img);
            }
        }
        let mut cv = Canvas::new(LOGICAL.0 * SCALE, LOGICAL.1 * SCALE);
        let mut ui = Ui::new(&mut cv, SCALE);
        ui.images = Some(&images);
        fabric_render::scene::handheld(&mut ui, &screen, "");
        save(&cv, &Path::new(dir).join(format!("{name}-{at:03}.ppm")))?;
    }
    Ok(())
}

fn save(cv: &Canvas, path: &Path) -> std::io::Result<()> {
    let mut f = std::fs::File::create(path)?;
    write!(f, "P6\n{} {}\n255\n", cv.w, cv.h)?;
    let bytes: Vec<u8> = cv
        .px
        .iter()
        .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8])
        .collect();
    f.write_all(&bytes)
}
