//! Where a device's frames go and where its touches and keys come from: the native panel
//! on real hardware, or the developer simulator.

use crate::sim::Event;
use fabric_platform_linux::{Input, evdev, kms::Panel};
use fabric_render::canvas::Canvas;
use std::sync::mpsc::Receiver;

pub trait Display {
    /// Show a frame drawn at the device's logical size.
    fn present(&mut self, frame: &Canvas);
    /// The next touch (in logical pixels) or key, if any.
    fn poll(&mut self) -> Option<Event>;
    /// Show or hide an on-screen keyboard, where the device has one.
    fn keyboard(&mut self, _show: bool) {}
    /// The tappable places on the frame just shown (logical pixels). Only test tooling uses
    /// them, to touch the screen the way a person would.
    fn targets(&mut self, _hits: &[fabric_render::Hit]) {}
}

impl Display for crate::sim::Sim {
    fn present(&mut self, frame: &Canvas) {
        crate::sim::Sim::present(self, frame);
    }
    fn poll(&mut self) -> Option<Event> {
        crate::sim::Sim::poll(self)
    }
}

/// How the logical screen sits on the panel: scaled up evenly and centred, with black bars
/// where the shapes differ.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub logical: (i32, i32),
    pub panel: (i32, i32),
    pub origin: (i32, i32),
    pub size: (i32, i32),
}

impl Fit {
    pub fn new(logical: (i32, i32), panel: (i32, i32)) -> Fit {
        let s = (panel.0 as f32 / logical.0 as f32).min(panel.1 as f32 / logical.1 as f32);
        let size = (
            ((logical.0 as f32 * s) as i32).max(1),
            ((logical.1 as f32 * s) as i32).max(1),
        );
        let origin = ((panel.0 - size.0) / 2, (panel.1 - size.1) / 2);
        Fit {
            logical,
            panel,
            origin,
            size,
        }
    }

    /// A panel pixel as a logical pixel, or None on the black bars.
    pub fn to_logical(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        let (dx, dy) = (x - self.origin.0, y - self.origin.1);
        if dx < 0 || dy < 0 || dx >= self.size.0 || dy >= self.size.1 {
            return None;
        }
        Some((
            dx * self.logical.0 / self.size.0,
            dy * self.logical.1 / self.size.1,
        ))
    }

    /// The panel pixel at the centre of a logical pixel.
    pub fn to_panel(&self, x: i32, y: i32) -> (i32, i32) {
        (
            self.origin.0 + (2 * x + 1) * self.size.0 / (2 * self.logical.0),
            self.origin.1 + (2 * y + 1) * self.size.1 / (2 * self.logical.1),
        )
    }

    /// Scale `frame` to the panel one row at a time (nearest pixel), passing each row on.
    pub fn rows(&self, frame: &Canvas, mut emit: impl FnMut(i32, &[u32])) {
        let xs: Vec<Option<usize>> = (0..self.panel.0)
            .map(|x| self.to_logical(x, self.origin.1).map(|(lx, _)| lx as usize))
            .collect();
        let mut row = vec![0u32; self.panel.0 as usize];
        for y in 0..self.panel.1 {
            match self.to_logical(self.origin.0, y) {
                Some((_, ly)) => {
                    let src = &frame.px[(ly * frame.w) as usize..][..frame.w as usize];
                    for (out, x) in row.iter_mut().zip(&xs) {
                        *out = x.map_or(0, |x| src[x]);
                    }
                }
                None => row.fill(0),
            }
            emit(y, &row);
        }
    }
}

/// The device's own panel and input devices (DRM/KMS and evdev).
pub struct Native {
    panel: Panel,
    input: Receiver<Input>,
    fit: Fit,
}

impl Native {
    pub fn open(card: &str, input_dir: &str, logical: (i32, i32)) -> std::io::Result<Native> {
        let panel = Panel::open(card)?;
        let size = (panel.width, panel.height);
        let input = evdev::open_all(input_dir, size)?;
        Ok(Native {
            panel,
            input,
            fit: Fit::new(logical, size),
        })
    }
}

impl Display for Native {
    fn present(&mut self, frame: &Canvas) {
        let panel = &mut self.panel;
        self.fit.rows(frame, |y, row| panel.write_row(y, row));
    }

    fn poll(&mut self) -> Option<Event> {
        loop {
            match self.input.try_recv().ok()? {
                Input::Key(k) => return Some(Event::Key(k)),
                Input::Touch { x, y } => {
                    if let Some((lx, ly)) = self.fit.to_logical(x, y) {
                        return Some(Event::Touch(lx, ly));
                    }
                }
            }
        }
    }
}
