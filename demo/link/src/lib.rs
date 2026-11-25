//! Fabric demo link: the messages a hub and a device exchange.
//!
//! Wire format, per frame: a 4-byte big-endian length `n`, then `n` bytes made of a
//! 1-byte message type and its body. Strings are a 2-byte big-endian length plus UTF-8.
//! Frames larger than [`MAX_FRAME`] are refused.
//!
//! This link is plaintext and unauthenticated. It is for a development network only,
//! until the Fabric handshake (FH, phase P1) wraps it. Nothing that moves money or
//! sends on the person's behalf may use it before then.

use std::io::{self, Read, Write};

pub const MAX_FRAME: usize = 256 * 1024;
pub const DEFAULT_PORT: u16 = 7879;

/// One item on a screen, already ranked by the composer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub lines: Vec<String>,
    pub actions: Vec<String>,
    /// Ambient light as 0xRRGGBB.
    pub light: u32,
    /// Seconds left to the deadline, if any.
    pub deadline_in: Option<u32>,
    /// Full length of the deadline window in seconds, for drawing a draining bar.
    pub window: u32,
    /// 0 for the leader; 1 and up for items further back.
    pub depth: u8,
    /// The device kind where this item leads, if elsewhere ("" if none).
    pub leads_on: String,
    /// What shape of thing this is, from the app's description, so a screen can give it a
    /// fitting place: "trip", "product", "media", "agenda", "audio", "message", "info",
    /// or "" when unknown.
    pub form: String,
    /// Percent of the screen this activity gets now (0: not shown at this moment).
    pub share: u8,
    /// How it takes part in the scene now, chosen by the hub (see [`Role`]).
    pub role: u8,
    /// The activity it sits beside, when it is part of another's view ("" if none).
    pub near: String,
    /// A line Fabric wrote from the task data, linking it to the rest of the moment.
    pub note: String,
    /// The name of a picture from the app ("" if none), sent once as [`Msg::Image`].
    pub image: String,
    /// The pieces of the app to draw, most important first ("time", "map", "picture",
    /// "video", "title", "facts", "actions", "faces", "voice"). The hub keeps as many as the
    /// level allows; a device skips names it does not know.
    pub pieces: Vec<String>,
    /// How urgent it is now, 0 to 100. It changes every second and is drawn in place
    /// (glow, warmth, weight), without moving anything.
    pub heat: u8,
    /// The app it comes from, as people know it ("Ride", "Shop"), so a screen can say
    /// which app each part of the scene belongs to.
    pub app: String,
    /// The real route, when the app gave one: points as x, y pairs from 0 to 1000 in a
    /// square, north up, so a map piece draws the actual way there.
    pub route: Vec<u16>,
}

/// How much of the screen an activity holds now: its level, set by the hub's scheduler.
/// Levels change only in clear steps, so a screen stays calm while urgency rises (see
/// [`Item::heat`]). A device may fall back to [`Role::Small`] for a value it does not know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Role {
    /// Leads: its visual is the scene's background and its pieces are the largest.
    Lead = 0,
    /// Large: several of its pieces, at a good size.
    Large = 1,
    /// Small: its one or two most important pieces.
    Small = 2,
    /// Background, like music: a quiet line at the bottom.
    Ambient = 4,
}

impl Role {
    pub fn of(v: u8) -> Role {
        match v {
            0 => Role::Lead,
            1 => Role::Large,
            4 => Role::Ambient,
            _ => Role::Small,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screen {
    pub leader: Item,
    pub rest: Vec<Item>,
    pub held: u16,
    pub cause: String,
}

/// A screen is by far the most common message, so it is kept inline rather than boxed.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    /// Device to hub, first message: what kind of device this is and its screen size.
    Hello {
        kind: String,
        width: u16,
        height: u16,
    },
    /// Hub to device: the id the hub gave this device.
    Welcome { id: u64 },
    /// Hub to device: the whole screen for this moment.
    Screen(Screen),
    /// Device to hub: a touch on an item (`touch:<id>`) or words the person said or typed.
    Input { text: String },
    /// Hub to device: a picture an app gave, sent once before a screen that shows it. The
    /// bytes are a QOI image (see `fabric_render::image`).
    Image { name: String, data: Vec<u8> },
    /// Device to hub: the person's answer to an app's sign-in question (`task`), sealed on
    /// the device to the hub's key (`fabric_secure::seal`), so only the hub's vault opens it.
    Sealed { task: String, data: Vec<u8> },
    /// Hub to device: call one of the device's own tools (the phone's calendar, alarms),
    /// with named text arguments. The device answers with `Answer` and the same `id`.
    Call {
        id: u32,
        tool: String,
        args: Vec<(String, String)>,
    },
    /// Device to hub: a tool's answer, an HTTP-like status and a JSON body.
    Answer { id: u32, status: u16, body: String },
}

const HELLO: u8 = 1;
const WELCOME: u8 = 2;
const SCREEN: u8 = 3;
const INPUT: u8 = 4;
const IMAGE: u8 = 5;
const SEALED: u8 = 6;
const CALL: u8 = 7;
const ANSWER: u8 = 8;

#[derive(Default)]
struct Enc(Vec<u8>);

impl Enc {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn str(&mut self, s: &str) {
        let b = &s.as_bytes()[..s.len().min(u16::MAX as usize)];
        let b = &b[..floor_char(s, b.len())];
        self.u16(b.len() as u16);
        self.0.extend_from_slice(b);
    }
    fn strs(&mut self, v: &[String]) {
        self.u8(v.len().min(255) as u8);
        v.iter().take(255).for_each(|s| self.str(s));
    }
    fn item(&mut self, i: &Item) {
        self.str(&i.id);
        self.str(&i.title);
        self.strs(&i.lines);
        self.strs(&i.actions);
        self.u32(i.light);
        self.u32(i.deadline_in.map_or(u32::MAX, |d| d.min(u32::MAX - 1)));
        self.u32(i.window);
        self.u8(i.depth);
        self.str(&i.leads_on);
        self.str(&i.form);
        self.u8(i.share);
        self.u8(i.role);
        self.str(&i.near);
        self.str(&i.note);
        self.str(&i.image);
        self.strs(&i.pieces);
        self.u8(i.heat);
        self.str(&i.app);
        self.u16(i.route.len().min(512) as u16);
        for v in i.route.iter().take(512) {
            self.u16(*v);
        }
    }
    fn bytes(&mut self, b: &[u8]) {
        self.u32(b.len() as u32);
        self.0.extend_from_slice(b);
    }
}

/// Largest char boundary in `s` at or below `n`.
fn floor_char(s: &str, mut n: usize) -> usize {
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    n
}

struct Dec<'a>(&'a [u8]);

impl Dec<'_> {
    fn take(&mut self, n: usize) -> io::Result<&[u8]> {
        if self.0.len() < n {
            return Err(bad("truncated message"));
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> io::Result<u16> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn str(&mut self) -> io::Result<String> {
        let n = self.u16()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| bad("bad utf-8"))
    }
    fn strs(&mut self) -> io::Result<Vec<String>> {
        (0..self.u8()?).map(|_| self.str()).collect()
    }
    fn item(&mut self) -> io::Result<Item> {
        Ok(Item {
            id: self.str()?,
            title: self.str()?,
            lines: self.strs()?,
            actions: self.strs()?,
            light: self.u32()?,
            deadline_in: Some(self.u32()?).filter(|&d| d != u32::MAX),
            window: self.u32()?,
            depth: self.u8()?,
            leads_on: self.str()?,
            form: self.str()?,
            share: self.u8()?,
            role: self.u8()?,
            near: self.str()?,
            note: self.str()?,
            image: self.str()?,
            pieces: self.strs()?,
            heat: self.u8()?,
            app: self.str()?,
            route: {
                let n = self.u16()? as usize;
                (0..n).map(|_| self.u16()).collect::<io::Result<_>>()?
            },
        })
    }
    fn bytes(&mut self) -> io::Result<Vec<u8>> {
        let n = self.u32()? as usize;
        Ok(self.take(n)?.to_vec())
    }
}

fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

impl Msg {
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::default();
        match self {
            Msg::Hello {
                kind,
                width,
                height,
            } => {
                e.u8(HELLO);
                e.str(kind);
                e.u16(*width);
                e.u16(*height);
            }
            Msg::Welcome { id } => {
                e.u8(WELCOME);
                e.u32((*id >> 32) as u32);
                e.u32(*id as u32);
            }
            Msg::Screen(s) => {
                e.u8(SCREEN);
                e.item(&s.leader);
                e.u8(s.rest.len().min(255) as u8);
                s.rest.iter().take(255).for_each(|i| e.item(i));
                e.u16(s.held);
                e.str(&s.cause);
            }
            Msg::Input { text } => {
                e.u8(INPUT);
                e.str(text);
            }
            Msg::Image { name, data } => {
                e.u8(IMAGE);
                e.str(name);
                e.bytes(data);
            }
            Msg::Sealed { task, data } => {
                e.u8(SEALED);
                e.str(task);
                e.bytes(data);
            }
            Msg::Call { id, tool, args } => {
                e.u8(CALL);
                e.u32(*id);
                e.str(tool);
                let flat: Vec<String> = args
                    .iter()
                    .flat_map(|(k, v)| [k.clone(), v.clone()])
                    .collect();
                e.strs(&flat);
            }
            Msg::Answer { id, status, body } => {
                e.u8(ANSWER);
                e.u32(*id);
                e.u16(*status);
                e.bytes(body.as_bytes());
            }
        }
        e.0
    }

    pub fn decode(body: &[u8]) -> io::Result<Msg> {
        let mut d = Dec(body);
        let m = match d.u8()? {
            HELLO => Msg::Hello {
                kind: d.str()?,
                width: d.u16()?,
                height: d.u16()?,
            },
            WELCOME => Msg::Welcome {
                id: (u64::from(d.u32()?) << 32) | u64::from(d.u32()?),
            },
            SCREEN => {
                let leader = d.item()?;
                let rest = (0..d.u8()?).map(|_| d.item()).collect::<io::Result<_>>()?;
                Msg::Screen(Screen {
                    leader,
                    rest,
                    held: d.u16()?,
                    cause: d.str()?,
                })
            }
            INPUT => Msg::Input { text: d.str()? },
            IMAGE => Msg::Image {
                name: d.str()?,
                data: d.bytes()?,
            },
            SEALED => Msg::Sealed {
                task: d.str()?,
                data: d.bytes()?,
            },
            CALL => {
                let (id, tool, flat) = (d.u32()?, d.str()?, d.strs()?);
                if flat.len() % 2 != 0 {
                    return Err(bad("odd tool arguments"));
                }
                let args = flat
                    .chunks(2)
                    .map(|p| (p[0].clone(), p[1].clone()))
                    .collect();
                Msg::Call { id, tool, args }
            }
            ANSWER => Msg::Answer {
                id: d.u32()?,
                status: d.u16()?,
                body: String::from_utf8(d.bytes()?).map_err(|_| bad("answer not UTF-8"))?,
            },
            t => return Err(bad(&format!("unknown message type {t}"))),
        };
        if !d.0.is_empty() {
            return Err(bad("trailing bytes"));
        }
        Ok(m)
    }
}

/// Write one framed message.
pub fn send(w: &mut impl Write, m: &Msg) -> io::Result<()> {
    let body = m.encode();
    if body.len() > MAX_FRAME {
        return Err(bad("frame too large"));
    }
    let mut buf = (body.len() as u32).to_be_bytes().to_vec();
    buf.extend_from_slice(&body);
    w.write_all(&buf)
}

/// Read one framed message.
pub fn recv(r: &mut impl Read) -> io::Result<Msg> {
    let mut len = [0; 4];
    r.read_exact(&mut len)?;
    let n = u32::from_be_bytes(len) as usize;
    if n == 0 || n > MAX_FRAME {
        return Err(bad("bad frame length"));
    }
    let mut body = vec![0; n];
    r.read_exact(&mut body)?;
    Msg::decode(&body)
}

#[cfg(test)]
mod tests;
