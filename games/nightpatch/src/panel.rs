//! What a module looks like: its printed plate, knobs, jacks, lights and screens. All of it
//! comes from the module's entry; there is nothing to draw by hand for a new one.

use crate::{
    cords::THICK,
    ink::{Canvas, Side, hex, hash},
    shape::{Baked, Glow, Gloss, Looks, Matte, Metal, Satin, Shape},
};
use bevy::{light::NotShadowCaster, platform::collections::HashMap, prelude::*};
use oz_rack::{
    Ctl, Def, Form,
    def::{Group, Show, Tint},
    face::{Face, Place, Spot, face},
    modules,
};
use std::f32::consts::{PI, TAU};

/// Points across one cell of a printed panel.
const DOTS: f32 = 64.0;
/// Knobs turn this far each way from straight up.
pub const TURN: f32 = 2.45;

pub fn tint(t: Tint) -> Vec3 {
    hex([0xff2a2a, 0xff9a1f, 0x3dff5a, 0x2ff3ff, 0x3f7dff, 0xa95cff, 0xfff0dc][t as usize])
}

pub fn accent(g: Group) -> Vec3 {
    hex([0xff9d2e, 0xff4a3d, 0x2fd8ff, 0xa66bff, 0x54f07a, 0xe9e2d2, 0xff5fc0, 0xffc46b, 0xffb347, 0x5b9dff, 0xff7a4a, 0x62f0ff, 0xffb84a, 0x58c8ff, 0xff6a3a, 0x7dff8a, 0xffd23a][g as usize])
}

/// Cable colours, shared by the plugs.
pub const CABLES: [u32; 12] = [0xff4d3d, 0xffa51f, 0xffe04a, 0x67e84f, 0x25d6b0, 0x35b6ff, 0x5a6bff, 0xb45cff, 0xff5fc8, 0xf2efe6, 0x9a9ea8, 0x3a3d48];

/// How a panel is printed.
struct Style {
    ground: Vec3,
    ink: Vec3,
    knob: Vec3,
    pointer: Vec3,
    accent: Vec3,
    brushed: bool,
}

fn style(def: &Def, color: u8) -> Style {
    let accent = accent(def.group);
    let n = (hash(def.key.bytes().fold(7, |a, b| (a * 31 + b as i32) & 0xff_ffff), 3) * 5.0) as u8 + color;
    let deep = |v: Vec3| v * 0.13 + Vec3::splat(0.012);
    let (ground, ink, knob, pointer, brushed) = match n % 6 {
        0 => (hex(0x1d1f26), hex(0xe8e4da), hex(0x15161a), hex(0xffffff), false),
        1 => (hex(0xd9cfb8), hex(0x23211f), hex(0x1b1b1e), hex(0xfff6e0), false),
        2 => (hex(0x9fa4ab), hex(0x14161a), hex(0x202228), hex(0xffffff), true),
        3 => (deep(accent), hex(0xf4efe4), hex(0xe5dcc6), hex(0x201c1a), false),
        4 => (hex(0x0d0e12), accent * 0.8 + 0.2, hex(0x2a2c33), accent * 0.6 + 0.4, false),
        _ => (hex(0x2c3440), hex(0xeef0f2), hex(0xb9bec6), hex(0x14161a), true),
    };
    if let Form::Unit { .. } = def.form {
        // Studio gear: black, silver, cream, blue steel, gold, grey green.
        let (ground, ink, knob, pointer, brushed) = match color % 7 {
            0 => (hex(0x15161a), hex(0xece8df), hex(0x0c0c0f), hex(0xffffff), true),
            1 => (hex(0x32353c), hex(0xf0ede6), hex(0xb9bec6), hex(0x14161a), true),
            2 => (hex(0xb4b9c0), hex(0x121418), hex(0x17181c), hex(0xffffff), true),
            3 => (hex(0xd8cfb9), hex(0x2a241c), hex(0x3a2a22), hex(0xfff2d8), false),
            4 => (hex(0x2c4a63), hex(0xeef2f4), hex(0xd6d2c6), hex(0x14161a), false),
            5 => (hex(0xb08d4f), hex(0x17120a), hex(0x17181c), hex(0xffffff), true),
            _ => (hex(0x47534b), hex(0xf0eee4), hex(0x101113), hex(0xffffff), false),
        };
        return Style { ground, ink, knob, pointer, accent, brushed };
    }
    Style { ground, ink, knob, pointer, accent, brushed }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    /// Turns with its setting.
    Knob,
    /// Slides up and down a slot this long.
    Slider(f32),
    /// Lights up when on, sinks when pressed.
    Button,
    Step,
}

/// Everything about one kind of module, worked out once.
pub struct Plate {
    pub face: Face,
    print: Handle<StandardMaterial>,
    quad: Handle<Mesh>,
    fixed: Baked,
    knobs: [Handle<Mesh>; 2],
    pub screen: Option<(Place, Show)>,
}

#[derive(Resource, Default)]
pub struct Plates {
    made: HashMap<(usize, u8), Plate>,
    words: HashMap<&'static str, Handle<StandardMaterial>>,
    small: Option<Small>,
    /// How bright print shines, as last set.
    pub light: f32,
}

#[derive(Clone)]
struct Small {
    led: Vec<Handle<Mesh>>,
    glow_cap: HashMap<u8, Handle<Mesh>>,
    slider: Handle<Mesh>,
    word: Handle<Mesh>,
    /// What is lit on the power switch and the play button.
    power: Handle<Mesh>,
    play: Handle<Mesh>,
}

/// Middle of a spot on a panel, in metres from the panel's own middle.
pub fn on_panel(face: &Face, x: f32, y: f32, cell: f32) -> Vec3 {
    Vec3::new((x - face.w * 0.5) * cell, (face.h * 0.5 - y) * cell, 0.0)
}

/// A knob's middle sits above its letters.
pub fn knob_mid(p: &Place) -> (f32, f32) {
    match p.ctl {
        Ctl::Knob { big: true, .. } => (p.x, p.y - 0.18),
        Ctl::Slider { .. } => (p.x, p.y - 0.12),
        Ctl::Steps { .. } => (p.x, p.y + 0.05),
        Ctl::Led(..) => (p.x, p.y - 0.06),
        Ctl::In(_) | Ctl::Out(_) => (p.x, p.y - 0.13),
        _ => (p.x, p.y - 0.13),
    }
}

/// Black keys within an octave.
pub fn is_black(note: u8) -> bool {
    matches!(note % 12, 1 | 3 | 6 | 8 | 10)
}

/// Where a key lies along a keyboard from `from`, `n` keys: middle and width, 0 to 1.
pub fn key_at(from: u8, n: u8, note: u8) -> (f32, f32) {
    let whites = |a: u8, b: u8| (a..b).filter(|k| !is_black(*k)).count() as f32;
    let all = whites(from, from + n);
    let before = whites(from, note);
    if is_black(note) { (before / all, 0.6 / all) } else { ((before + 0.5) / all, 1.0 / all) }
}

/// The key under a point (0 to 1 across, 0 back to 1 front).
pub fn key_under(from: u8, n: u8, u: f32, v: f32) -> Option<u8> {
    let hit = |black: bool| (from..from + n).find(|k| is_black(*k) == black && { let (x, w) = key_at(from, n, *k); (u - x).abs() <= w * 0.5 });
    if v < 0.62 { hit(true).or_else(|| hit(false)) } else { hit(false) }
}

pub fn pad_under(n: u8, u: f32, v: f32) -> u8 {
    let cols = 4;
    let rows = n / cols;
    let (c, r) = (((u * cols as f32) as u8).min(cols - 1), ((v * rows as f32) as u8).min(rows - 1));
    // The lowest row comes first, as on every pad box.
    (rows - 1 - r) * cols + c
}

fn print(def: &Def, f: &Face, st: &Style) -> (Canvas, Canvas) {
    let (w, h) = ((f.w * DOTS) as usize, (f.h * DOTS) as usize);
    let mut c = Canvas::new(w, h, st.ground);
    // (A light panel is lit from inside and its print stays dark; on a dark one the print shines.)
    let bright = st.ground.element_sum() > st.ink.element_sum();
    let mut e = Canvas::new(w, h, if bright { st.ground * 0.2 } else { Vec3::ZERO });
    let shine = |color: Vec3| if bright { st.ink * 0.1 } else { color };
    let d = DOTS;
    let seed = def.key.bytes().fold(11, |a, b| (a * 33 + b as i32) & 0xff_ffff);
    if st.brushed {
        for y in 0..h {
            let k = 0.92 + hash(seed, y as i32) * 0.14;
            c.px[y * w..(y + 1) * w].iter_mut().enumerate().for_each(|(x, p)| *p *= k + hash(x as i32 / 24, y as i32) * 0.05);
        }
    } else {
        for (n, p) in c.px.iter_mut().enumerate() {
            *p *= 0.95 + hash(n as i32 % w as i32, n as i32 / w as i32) * 0.08;
        }
    }
    let unit = matches!(def.form, Form::Unit { .. });
    // A drawing behind it all, one for each family.
    let art = st.accent * 0.55 + st.ground * 0.45;
    let (fw, fh) = (w as f32, h as f32);
    let soft = 0.16;
    let mid = Vec2::new(fw * (0.3 + 0.4 * hash(seed, 1)), fh * (0.35 + 0.2 * hash(seed, 2)));
    match def.group {
        _ if unit => {}
        Group::Source | Group::Keys => {
            for k in 0..7 {
                let pts: Vec<Vec2> = (0..=60).map(|i| { let x = i as f32 / 60.0; Vec2::new(x * fw, mid.y + (k as f32 - 3.0) * d * 0.32 + (x * TAU * (1.0 + hash(seed, 5) * 2.0) + k as f32 * 0.35).sin() * d * 0.9) }).collect();
                c.path(&pts, 2.0, art, soft);
            }
        }
        Group::Filter => {
            for k in 0..6 {
                let peak = 0.3 + k as f32 * 0.09;
                let pts: Vec<Vec2> = (0..=70).map(|i| { let x = i as f32 / 70.0; let g = 1.0 / (1.0 + ((x - peak) * 14.0).max(0.0).powi(2)) + 0.8 * (-((x - peak) * 16.0).powi(2)).exp(); Vec2::new(x * fw, mid.y + d * 1.4 - g * d * 1.5) }).collect();
                c.path(&pts, 2.0, art, soft);
            }
        }
        Group::Mod => (1..9).for_each(|k| c.ring(mid, k as f32 * d * 0.42, 2.0, art, soft)),
        Group::Seq => {
            for y in 0..(f.h * 2.0) as i32 {
                for x in 0..(f.w * 2.0) as i32 {
                    let r = if hash(x + seed, y) > 0.66 { 0.14 } else { 0.05 };
                    c.disc(Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * d * 0.5, r * d, art, soft);
                }
            }
        }
        Group::Drum => (0..22).for_each(|k| { let a = Vec2::from_angle(k as f32 / 22.0 * TAU); c.line(mid + a * d * 0.7, mid + a * d * (1.6 + 1.4 * hash(seed, k)), 2.5, art, soft); }),
        Group::Fx => (0..9).for_each(|k| c.ring(mid + Vec2::new(k as f32 * d * 0.13, k as f32 * d * 0.22), d * (0.3 + k as f32 * 0.36), 1.5 + k as f32 * 0.4, art, soft)),
        _ => (0..(f.w + f.h) as i32 * 2).for_each(|k| { let x = k as f32 * d * 0.5; c.line(Vec2::new(x, 0.0), Vec2::new(x - fh, fh), 1.5, art, soft * 0.5); }),
    }
    // The edge, catching light.
    c.slab(Vec2::new(fw * 0.5, 1.5), Vec2::new(fw, 3.0), 0.0, st.ground * 1.8 + 0.03, 0.8);
    c.slab(Vec2::new(fw * 0.5, fh - 1.5), Vec2::new(fw, 3.0), 0.0, st.ground * 0.4, 0.8);
    for x in [1.0, fw - 1.0] {
        c.line(Vec2::new(x, 0.0), Vec2::new(x, fh), 2.0, st.ground * 0.35, 0.9);
    }
    let both = |c: &mut Canvas, e: &mut Canvas, at: Vec2, words: &str, size: f32, room: f32, color: Vec3, k: f32| {
        c.text(at, words, size, room, Side::Middle, color);
        e.text(at, words, size, room, Side::Middle, shine((color * 0.5 + st.accent * 0.5) * k));
    };
    if unit {
        // The name on the left, where the ear ends, underlined in its colour.
        let left = d * 0.75;
        let low = f.h > 2.0;
        let y = if low { 0.62 } else { 0.5 } * d;
        let size = if low { 0.4 } else { 0.34 } * d;
        // (Two lines if one would be tiny.)
        let words: Vec<&str> = def.name.split(' ').collect();
        let lines = if low && def.name.len() > 11 && words.len() > 1 { let k = words.len().div_ceil(2); vec![words[..k].join(" "), words[k..].join(" ")] } else { vec![def.name.to_string()] };
        for (n, line) in lines.iter().enumerate() {
            let at = Vec2::new(left, y + (n as f32 - (lines.len() - 1) as f32 * 0.5) * size * 1.05);
            c.text(at, line, size, d * 3.0, Side::Left, st.ink);
            e.text(at, line, size, d * 3.0, Side::Left, shine((st.ink * 0.5 + st.accent * 0.5) * 0.8));
        }
        let y = y + size * (0.76 + 0.56 * (lines.len() - 1) as f32);
        c.slab(Vec2::new(left + d * 1.45, y), Vec2::new(d * 2.9, d * 0.045), 0.0, st.accent, 1.0);
        e.slab(Vec2::new(left + d * 1.45, y), Vec2::new(d * 2.9, d * 0.045), 0.0, st.accent, 0.9);
    }
    // The name, on a stripe of its colour.
    let name_ink = if st.accent.element_sum() > 0.9 { hex(0x101114) } else { hex(0xffffff) };
    if !unit {
    c.slab(Vec2::new(fw * 0.5, d * 0.36), Vec2::new(fw - d * 0.62, d * 0.44), d * 0.1, st.accent * 0.75, 0.95);
    e.slab(Vec2::new(fw * 0.5, d * 0.36), Vec2::new(fw - d * 0.62, d * 0.44), d * 0.1, st.accent * 0.42, 1.0);
    // (Between the power switch and the play button.)
    let has = |spot: Spot| f.places.iter().any(|p| p.spot == spot);
    let (left, right) = (if has(Spot::Power) { 0.86 } else { 0.4 }, if has(Spot::Play) { 0.8 } else { 0.4 });
    let mid = Vec2::new((fw + (left - right) * d) * 0.5, d * 0.36);
    let room = fw - (left + right) * d;
    c.text(mid, def.name, d * 0.27, room, Side::Middle, name_ink);
    e.text(mid, def.name, d * 0.27, room, Side::Middle, Vec3::ZERO);
    }
    if let Some([x, y, pw, ph]) = f.plate {
        c.slab(Vec2::new(x, y) * d, Vec2::new(pw, ph) * d, d * 0.14, st.accent * 0.5 + 0.1, 0.9);
        e.slab(Vec2::new(x, y) * d, Vec2::new(pw, ph) * d, d * 0.14, st.accent * 0.07, 1.0);
    }
    let plate_ink = hex(0x0d0e11);
    let mut said: Option<&str> = None;
    for p in &f.places {
        let at = Vec2::new(p.x, p.y) * d;
        let (kx, ky) = knob_mid(p);
        let k = Vec2::new(kx, ky) * d;
        let low = Vec2::new(at.x, (p.y + p.h * 0.5 - 0.13) * d);
        if matches!(p.spot, Spot::Power | Spot::Play) {
            c.disc(at, 0.3 * d, hex(0x08080a), 1.0);
            e.disc(at, 0.3 * d, Vec3::ZERO, 1.0);
            c.ring(at, 0.28 * d, 0.035 * d, hex(0x8c9098), 0.8);
            continue;
        }
        match p.ctl {
            Ctl::Knob { name, min, max, big, .. } => {
                let r = if big { 0.83 } else { 0.42 } * d;
                let ticks = if big { 21 } else { 11 };
                for t in 0..ticks {
                    let a = -TURN + 2.0 * TURN * t as f32 / (ticks - 1) as f32;
                    let dir = Vec2::new(a.sin(), -a.cos());
                    let long = if t == ticks / 2 { 0.09 } else { 0.05 } * d;
                    // (The first and last would run into the name.)
                    if !big && (t == 0 || t == ticks - 1) {
                        continue;
                    }
                    let from = k + dir * r;
                    c.line(from, from + dir * long, 2.0, st.ink, 0.85);
                    e.line(from, from + dir * long, 2.0, shine(st.accent), 0.5);
                }
                if min < 0.0 && max > 0.0 {
                    c.disc(k - Vec2::Y * (r + 0.1 * d), 0.035 * d, st.accent, 1.0);
                }
                both(&mut c, &mut e, low, name, if big { 0.26 } else { 0.2 } * d, (p.w - 0.08) * d, st.ink, 0.85);
            }
            Ctl::Slider { name, .. } => {
                let long = (p.h - 0.55) * d;
                c.slab(k, Vec2::new(0.09 * d, long + 0.1 * d), 0.04 * d, hex(0x050506), 1.0);
                for t in 0..=10 {
                    let y = k.y + long * 0.5 - long * t as f32 / 10.0;
                    let half = if t % 5 == 0 { 0.3 } else { 0.2 } * d;
                    for s in [-1.0, 1.0] {
                        c.line(Vec2::new(k.x + s * 0.12 * d, y), Vec2::new(k.x + s * half, y), 1.5, st.ink, 0.6);
                    }
                }
                both(&mut c, &mut e, low, name, 0.2 * d, (p.w - 0.02) * d, st.ink, 0.7);
            }
            Ctl::Switch { name, .. } | Ctl::Button { name } | Ctl::Toggle { name, .. } => {
                if matches!(p.ctl, Ctl::Switch { .. }) {
                    c.slab(k, Vec2::new(0.94, 0.4) * d, 0.08 * d, hex(0x050506), 1.0);
                } else {
                    c.slab(k, Vec2::splat(0.62) * d, 0.14 * d, hex(0x08080a), 1.0);
                }
                both(&mut c, &mut e, low, name, 0.205 * d, (p.w - 0.06) * d, st.ink, 0.7);
            }
            Ctl::Steps { name, .. } => {
                if said != Some(name) && !name.is_empty() {
                    both(&mut c, &mut e, Vec2::new(at.x + d * 0.2, at.y - 0.29 * d), name, 0.16 * d, d * 1.5, st.ink, 0.6);
                    said = Some(name);
                }
                c.slab(k, Vec2::new(p.w - 0.06, 0.48) * d, 0.08 * d, hex(0x08080a), 1.0);
            }
            Ctl::In(name) | Ctl::Out(name) => {
                let out = matches!(p.ctl, Ctl::Out(_));
                let color = if out && f.plate.is_some() { plate_ink } else { st.ink };
                if out && f.plate.is_none() {
                    c.disc(k, 0.44 * d, st.accent * 0.6, 0.9);
                    e.ring(k, 0.4 * d, 0.05 * d, st.accent, 0.7);
                }
                c.text(low, name, 0.2 * d, (p.w - 0.16) * d, Side::Middle, color);
                e.text(low, name, 0.2 * d, (p.w - 0.16) * d, Side::Middle, shine(if out && f.plate.is_some() { st.accent * 0.5 } else { (st.ink * 0.5 + st.accent * 0.5) * 0.7 }));
            }
            Ctl::Led(name, _) => {
                if !name.is_empty() {
                    both(&mut c, &mut e, Vec2::new(at.x, (p.y + 0.19) * d), name, 0.12 * d, (p.w - 0.02) * d, st.ink, 0.6);
                }
            }
            Ctl::Screen(_) => c.slab(at, Vec2::new(p.w, p.h) * d - 0.06 * d, 0.1 * d, hex(0x050506), 1.0),
            Ctl::Well => c.slab(at, Vec2::new(p.w - 0.1, p.h - 0.08) * d, 0.14 * d, hex(0x050506), 1.0),
            Ctl::Keys { .. } | Ctl::Pads { .. } => c.slab(at, Vec2::new(p.w + 0.1, p.h + 0.05) * d, 0.05 * d, hex(0x0a0a0c), 1.0),
        }
    }
    (c, e)
}

fn screw(s: &mut Shape, at: Vec3, cell: f32) {
    s.with(Transform::from_translation(at).with_rotation(Quat::from_rotation_x(PI * 0.5)), |s| {
        s.lathe(Metal, Vec3::ZERO, &[(0.17 * cell, 0.0), (0.17 * cell, 0.03 * cell), (0.13 * cell, 0.06 * cell), (0.0, 0.06 * cell)], 14, 0.0, hex(0xc9ccd2));
        s.slab(Matte, Vec3::Y * 0.06 * cell, Vec3::new(0.2, 0.01, 0.045) * cell, 0.0, hex(0x15161a));
    });
}

/// Out of the panel is +Z; things turned on the lathe stand up along Y.
fn outward(at: Vec3) -> Transform {
    Transform::from_translation(at).with_rotation(Quat::from_rotation_x(PI * 0.5))
}

fn knob_mesh(r: f32, st: &Style, big: bool) -> Shape {
    let mut s = Shape::default();
    let high = if big { r * 0.72 } else { r * 0.95 };
    s.lathe(Satin, Vec3::ZERO, &[(r * 1.08, 0.0), (r * 1.08, r * 0.1), (r * 0.98, r * 0.16)], 32, 0.0, st.knob * 0.8);
    s.lathe(Satin, Vec3::ZERO, &[(r * 0.97, r * 0.1), (r * 0.92, high * 0.86), (r * 0.8, high)], 36, 0.055, st.knob);
    s.lathe(Satin, Vec3::ZERO, &[(r * 0.86, high * 0.95), (r * 0.8, high), (r * 0.7, high * 1.0), (r * 0.62, high * 0.96), (0.0, high * 0.95)], 28, 0.0, st.knob * 1.15 + 0.004);
    // The line that says where it points: straight up at rest (-Z here, once stood on the panel it is +Y).
    s.slab(Glow, Vec3::new(0.0, high * 1.0, -r * 0.52), Vec3::new(r * 0.15, r * 0.06, r * 0.66), r * 0.02, st.pointer);
    s.slab(Glow, Vec3::new(0.0, high * 0.5, -r * 0.96), Vec3::new(r * 0.15, high * 0.9, r * 0.05), r * 0.02, st.pointer);
    s
}

impl Plates {
    pub fn get(&mut self, module: usize, color: u8, cell: f32, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) -> &Plate {
        let light = self.light;
        self.made.entry((module, color)).or_insert_with(|| {
            let behind = module & BEHIND != 0;
            let def = &modules::all()[module & !BEHIND];
            let f = if behind { oz_rack::face::back(def).unwrap_or_default() } else { face(def) };
            let mut st = style(def, color);
            if behind {
                (st.ground, st.ink, st.brushed) = (hex(0x5a5f68), hex(0xf4f5f7), true);
            }
            let (c, e) = print(def, &f, &st);
            let print = materials.add(StandardMaterial {
                base_color_texture: Some(images.add(c.image(false))),
                emissive_texture: Some(images.add(e.image(false))),
                emissive: LinearRgba::rgb(light, light, light),
                perceptual_roughness: if st.brushed { 0.38 } else { 0.55 },
                metallic: if st.brushed { 0.55 } else { 0.0 },
                ..default()
            });
            let mut s = Shape::default();
            if behind {
                // Sheet metal, a fan and the mains.
                s.slab(Metal, Vec3::NEG_Z * 0.002, Vec3::new((f.w - 1.6) * cell, (f.h - 0.06) * cell, 0.0036), 0.0008, st.ground);
                let r = (f.h * 0.36).min(0.95) * cell;
                s.with(outward(on_panel(&f, f.w - 2.1, f.h * 0.5, cell)), |s| {
                    for k in 1..=4 { let r = r * k as f32 / 4.0; s.lathe(Metal, Vec3::ZERO, &[(r, 0.0), (r, 0.0022), (r - 0.0016, 0.0022), (r - 0.0016, 0.0)], 30, 0.0, hex(0x6b7078)); }
                    s.lathe(Metal, Vec3::ZERO, &[(r * 0.2, 0.0), (r * 0.2, 0.003), (0.0, 0.0035)], 16, 0.0, hex(0x6b7078));
                });
            } else if let Form::Unit { u } = def.form {
                // What is behind the front, ears screwed to the rails, handles on the heavy ones.
                s.slab(Satin, Vec3::NEG_Z * crate::reach::DEEP * 0.5, Vec3::new((f.w - 1.6) * cell, (f.h - 0.08) * cell, crate::reach::DEEP - 0.006), 0.002, hex(0x1c1d22));
                s.slab(Metal, Vec3::NEG_Z * 0.0022, Vec3::new(f.w * cell, (f.h - 0.04) * cell, 0.004), 0.0008, st.ground * 0.7);
                for x in [0.25, f.w - 0.25] {
                    for y in if u == 1 { vec![0.42, f.h - 0.42] } else { vec![0.4, f.h - 0.4] } {
                        screw(&mut s, on_panel(&f, x, y, cell), cell * 1.05);
                    }
                    if u >= 3 {
                        let (a, b) = (on_panel(&f, x, 1.0, cell), on_panel(&f, x, f.h - 1.0, cell));
                        let out = Vec3::Z * 0.028;
                        s.tube(Metal, &[a, a + out * 0.8 - Vec3::Y * 0.002, a + out - Vec3::Y * 0.01, b + out + Vec3::Y * 0.01, b + out * 0.8 + Vec3::Y * 0.002, b], |_| 0.0045, 9, hex(0xc3c7ce));
                    }
                }
            } else {
                for (x, y) in [(0.22, 0.22), (f.w - 0.22, 0.22), (0.22, f.h - 0.16), (f.w - 0.22, f.h - 0.16)] {
                    // (Where a button is there is no screw.)
                    if f.places.iter().any(|p| matches!(p.spot, Spot::Power | Spot::Play) && p.holds(x, y)) { continue }
                    screw(&mut s, on_panel(&f, x, y, cell), cell);
                }
            }
            for p in &f.places {
                let (x, y) = knob_mid(p);
                let at = on_panel(&f, x, y, cell);
                match p.ctl {
                    Ctl::In(_) | Ctl::Out(_) => {
                        let out = matches!(p.ctl, Ctl::Out(_));
                        s.with(outward(at), |s| {
                            // A nut with six sides, a collar and a dark hole.
                            s.lathe(Metal, Vec3::ZERO, &[(0.335 * cell, 0.0), (0.335 * cell, 0.07 * cell), (0.3 * cell, 0.1 * cell), (0.27 * cell, 0.1 * cell)], 6, 0.0, if out { hex(0xe8c27a) } else { hex(0xc3c7ce) });
                            s.lathe(Metal, Vec3::ZERO, &[(0.265 * cell, 0.06 * cell), (0.265 * cell, 0.17 * cell), (0.24 * cell, 0.19 * cell), (0.17 * cell, 0.19 * cell), (0.16 * cell, 0.02 * cell)], 24, 0.0, if out { hex(0xf2d08c) } else { hex(0xd8dbe0) });
                            s.lathe(Matte, Vec3::ZERO, &[(0.165 * cell, 0.05 * cell), (0.0, 0.05 * cell)], 16, 0.0, hex(0x020203));
                        });
                    }
                    Ctl::Led(..) => {
                        s.with(outward(at), |s| {
                            s.lathe(Metal, Vec3::ZERO, &[(0.15 * cell, 0.0), (0.15 * cell, 0.05 * cell), (0.1 * cell, 0.06 * cell)], 14, 0.0, hex(0x8b8f98));
                        });
                    }
                    Ctl::Well => {
                        // A tray with a lip and the two pins a cassette sits on.
                        for (x, y, w, h) in [(0.0, 1.0, p.w, 0.1), (0.0, -1.0, p.w, 0.1), (1.0, 0.0, 0.1, p.h), (-1.0, 0.0, 0.1, p.h)] {
                            s.slab(Metal, at + Vec3::new(x * (p.w - 0.1) * 0.5, y * (p.h - 0.1) * 0.5, 0.09) * cell, Vec3::new(w, h, 0.18) * cell, 0.02 * cell, hex(0x4a4d55));
                        }
                        for x in [-0.021, 0.021] {
                            s.with(outward(at + Vec3::new(x, -0.0075, 0.0)), |s| { s.lathe(Metal, Vec3::ZERO, &[(0.0032, 0.0), (0.0032, 0.0145), (0.0, 0.0155)], 6, 0.0, hex(0xd8dbe0)); });
                        }
                    }
                    Ctl::Screen(_) => {
                        let (hw, hh) = (p.w * 0.5 * cell, p.h * 0.5 * cell);
                        for (m, size) in [(Vec3::Y * hh, Vec3::new(p.w, 0.09, 0.12)), (Vec3::NEG_Y * hh, Vec3::new(p.w, 0.09, 0.12)), (Vec3::X * hw, Vec3::new(0.09, p.h, 0.12)), (Vec3::NEG_X * hw, Vec3::new(0.09, p.h, 0.12))] {
                            s.slab(Gloss, at + m * 0.985 + Vec3::Z * 0.03 * cell, size * cell, 0.03 * cell, hex(0x101116));
                        }
                    }
                    _ => {}
                }
            }
            let knobs = [0.31, 0.66].map(|r| {
                let s = knob_mesh(r * cell, &st, r > 0.5);
                s.one(meshes)
            });
            let quad = meshes.add(Rectangle::new(f.w * cell, f.h * cell));
            let screen = f.places.iter().find_map(|p| if let Ctl::Screen(show) = p.ctl { Some((*p, show)) } else { None });
            Plate { face: f, print, quad, fixed: s.meshes(meshes), knobs, screen }
        })
    }

    /// Print everywhere shines as bright as the studio wants.
    pub fn relight(&mut self, light: f32, materials: &mut Assets<StandardMaterial>) {
        if self.light == light {
            return;
        }
        self.light = light;
        for p in self.made.values() {
            if let Some(mut m) = materials.get_mut(&p.print) {
                m.emissive = LinearRgba::rgb(light, light, light);
            }
        }
    }

    fn small(&mut self, meshes: &mut Assets<Mesh>) -> Small {
        self.small
            .get_or_insert_with(|| {
                let led = (0..7u8)
                    .map(|t| {
                        let t = [Tint::Red, Tint::Amber, Tint::Green, Tint::Cyan, Tint::Blue, Tint::Violet, Tint::White][t as usize];
                        let mut s = Shape::default();
                        s.with(outward(Vec3::ZERO), |s| { s.lathe(Glow, Vec3::ZERO, &[(0.105, 0.0), (0.1, 0.06), (0.07, 0.1), (0.0, 0.115)], 14, 0.0, tint(t)); });
                        s.one(meshes)
                    })
                    .collect();
                let mut slider = Shape::default();
                slider.slab(Satin, Vec3::Z * 0.14, Vec3::new(0.44, 0.24, 0.2), 0.05, hex(0x25272e));
                slider.slab(Glow, Vec3::Z * 0.245, Vec3::new(0.4, 0.035, 0.02), 0.005, hex(0xfff2dd));
                let word = Rectangle::new(0.88, 0.34).mesh().build();
                // A ring, open at the top where the bar is.
                let mut power = Shape::default();
                let bend: Vec<Vec3> = (0..=18).map(|k| { let a = 0.7 + k as f32 / 18.0 * (std::f32::consts::TAU - 1.4); Vec3::new(a.sin() * 0.15, a.cos() * 0.15, 0.03) }).collect();
                power.tube(Glow, &bend, |_| 0.026, 5, tint(Tint::Red));
                power.tube(Glow, &[Vec3::new(0.0, 0.05, 0.03), Vec3::new(0.0, 0.2, 0.03)], |_| 0.026, 5, tint(Tint::Red));
                // A triangle, of ever shorter bars.
                let mut play = Shape::default();
                const BARS: usize = 9;
                for k in 0..BARS {
                    let t = (k as f32 + 0.5) / BARS as f32;
                    play.slab(Glow, Vec3::new(-0.11 + 0.27 * t, 0.0, 0.03), Vec3::new(0.27 / BARS as f32 + 0.002, 0.34 * (1.0 - t), 0.03), 0.0, tint(Tint::Green));
                }
                Small {
                    led,
                    glow_cap: HashMap::default(),
                    slider: slider.one(meshes),
                    word: meshes.add(word),
                    power: power.one(meshes),
                    play: play.one(meshes),
                }
            })
            .clone()
    }

    fn cap(&mut self, group: Group, step: bool, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
        let small = self.small(meshes);
        let key = group as u8 * 2 + step as u8;
        if let Some(h) = small.glow_cap.get(&key) {
            return h.clone();
        }
        let mut s = Shape::default();
        let size = if step { Vec3::new(0.38, 0.4, 0.13) } else { Vec3::new(0.5, 0.5, 0.16) };
        s.slab(Glow, Vec3::Z * size.z * 0.5, size, 0.05, accent(group));
        let h = s.one(meshes);
        if let Some(small) = &mut self.small {
            small.glow_cap.insert(key, h.clone());
        }
        h
    }

    /// A choice, spelled out on its little display.
    pub fn word(&mut self, word: &'static str, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) -> Handle<StandardMaterial> {
        self.words
            .entry(word)
            .or_insert_with(|| {
                let mut c = Canvas::new(112, 44, hex(0x0a0705));
                c.text(Vec2::new(56.0, 22.0), word, 22.0, 100.0, Side::Middle, hex(0xffb347));
                materials.add(StandardMaterial { base_color_texture: Some(images.add(c.image(false))), base_color: LinearRgba::rgb(1.9, 1.9, 1.9).into(), unlit: true, ..default() })
            })
            .clone()
    }
}

/// A module you can see, and the parts of it that move.
#[derive(Component)]
pub struct Module {
    pub id: u32,
    pub def: usize,
    pub cell: f32,
    pub face: Face,
    pub knobs: Vec<Moving>,
    pub leds: Vec<(Entity, u8)>,
    pub words: Vec<(usize, Entity, &'static [&'static str])>,
    pub screen: Option<Screen>,
    /// Piano keys and pads: number, entity, how it rests.
    pub keys: Vec<(u8, Entity, Transform)>,
    pub down: [u64; 2],
    /// The lights of its switch and its play button, and how bright they are.
    pub power: Option<(Entity, u8)>,
    pub play: Option<(Entity, u8)>,
    pub powered: bool,
}

pub struct Moving {
    pub param: usize,
    pub part: Part,
    pub entity: Entity,
    pub rest: Transform,
    pub shown: f32,
    /// Steps: where in the row, and whether the music is there now.
    pub column: usize,
    pub lit: bool,
}

pub struct Screen {
    pub show: Show,
    pub image: Handle<Image>,
    pub material: Handle<StandardMaterial>,
    pub size: UVec2,
    pub color: Vec3,
}

/// Added to a module's number: its back.
pub const BEHIND: usize = 1 << 20;

pub type Stores<'a> = (&'a mut Assets<Mesh>, &'a mut Assets<StandardMaterial>, &'a mut Assets<Image>);

/// Puts a module's panel together under `parent`, facing its +Z.
#[allow(clippy::too_many_arguments)]
pub fn spawn(commands: &mut Commands, plates: &mut Plates, looks: &Looks, stores: Stores, parent: Entity, id: u32, def_at: usize, color: u8, cell: f32) -> Entity {
    let (meshes, materials, images) = stores;
    let def = &modules::all()[def_at & !BEHIND];
    let small = plates.small(meshes);
    let caps = [plates.cap(def.group, false, meshes), plates.cap(def.group, true, meshes)];
    let (face, print, quad, fixed, knob_meshes, screen) = {
        let p = plates.get(def_at, color, cell, meshes, materials, images);
        (p.face.clone(), p.print.clone(), p.quad.clone(), p.fixed.clone(), p.knobs.clone(), p.screen)
    };
    let root = commands.spawn((Transform::IDENTITY, Visibility::Inherited, ChildOf(parent))).id();
    commands.spawn((Mesh3d(quad), MeshMaterial3d(print), NotShadowCaster, ChildOf(root)));
    fixed.spawn(commands, looks, root);
    let params = def.counts().params;
    let mut m = Module { id, def: def_at & !BEHIND, cell, face: face.clone(), knobs: vec![], leds: vec![], words: vec![], screen: None, keys: vec![], down: [0; 2], power: None, play: None, powered: true };
    let satin = &looks.finish[Satin as usize];
    let mut put = |mesh: Handle<Mesh>, material: Handle<StandardMaterial>, t: Transform, shadow: bool| {
        let mut e = commands.spawn((Mesh3d(mesh), MeshMaterial3d(material), t, ChildOf(root)));
        if !shadow {
            e.insert(NotShadowCaster);
        }
        e.id()
    };
    for p in &face.places {
        let (x, y) = knob_mid(p);
        let at = on_panel(&face, x, y, cell);
        match (p.ctl, p.spot) {
            (Ctl::Knob { big, .. }, Spot::Param(n)) => {
                let rest = outward(at);
                let e = put(knob_meshes[big as usize].clone(), satin.clone(), rest, true);
                m.knobs.push(Moving { param: n, part: Part::Knob, entity: e, rest, shown: f32::NAN, lit: false, column: 0 });
            }
            (Ctl::Slider { .. }, Spot::Param(n)) => {
                let rest = Transform::from_translation(at).with_scale(Vec3::splat(cell));
                let e = put(small.slider.clone(), satin.clone(), rest, true);
                m.knobs.push(Moving { param: n, part: Part::Slider((p.h - 0.55) * cell), entity: e, rest, shown: f32::NAN, lit: false, column: 0 });
            }
            (Ctl::Button { .. } | Ctl::Toggle { .. }, Spot::Param(n)) => {
                let rest = Transform::from_translation(at).with_scale(Vec3::splat(cell));
                let e = put(caps[0].clone(), looks.glow[1].clone(), rest, false);
                m.knobs.push(Moving { param: n, part: Part::Button, entity: e, rest, shown: f32::NAN, lit: false, column: 0 });
            }
            (Ctl::Steps { .. }, Spot::Param(n)) => {
                let k = (p.w - 0.1) / 0.38;
                // (Counted along its own row.)
                let column = face.places.iter().filter(|o| matches!(o.ctl, Ctl::Steps { .. }) && (o.y - p.y).abs() < 0.01 && o.x < p.x - 0.01).count();
                let rest = Transform::from_translation(at).with_scale(Vec3::new(cell * k, cell, cell));
                let e = put(caps[1].clone(), looks.glow[1].clone(), rest, false);
                m.knobs.push(Moving { param: n, part: Part::Step, entity: e, rest, shown: f32::NAN, lit: false, column });
            }
            (Ctl::Switch { .. }, Spot::Param(n)) => {
                let e = put(small.word.clone(), default(), Transform::from_translation(at + Vec3::Z * 0.0012).with_scale(Vec3::splat(cell)), false);
                m.words.push((n, e, params[n].opts));
            }
            (_, Spot::Power | Spot::Play) => {
                let play = p.spot == Spot::Play;
                let e = put(if play { small.play.clone() } else { small.power.clone() }, looks.glow[0].clone(), Transform::from_translation(at).with_scale(Vec3::splat(cell)), false);
                *(if play { &mut m.play } else { &mut m.power }) = Some((e, u8::MAX));
            }
            (Ctl::Led(_, t), Spot::Led(_)) => {
                let e = put(small.led[t as usize].clone(), looks.glow[0].clone(), Transform::from_translation(at + Vec3::Z * 0.03 * cell).with_scale(Vec3::splat(cell)), false);
                m.leds.push((e, 255));
            }
            (Ctl::Keys { from, n }, _) => {
                let bars = def.key == "marimba";
                let (w, h) = (p.w * cell, p.h * cell);
                let white = |s: &mut Shape, w: f32, long: f32, c: Vec3| { s.slab(Gloss, Vec3::new(0.0, -long * 0.5, 0.0), Vec3::new(w, long, 0.016), 0.0022, c); };
                let count = (from..from + n).filter(|k| !is_black(*k)).count() as f32;
                let unit = w / count;
                let mut make = |black: bool| {
                    let mut s = Shape::default();
                    if black {
                        s.slab(Gloss, Vec3::new(0.0, -h * 0.3, 0.007), Vec3::new(unit * 0.56, h * 0.6, 0.026), 0.0035, hex(0x101014));
                    } else {
                        white(&mut s, unit * 0.95, h, hex(0xf3eee2));
                    }
                    s.one(meshes)
                };
                let two = [make(false), make(true)];
                for note in from..from + n {
                    let (u, _) = key_at(from, n, note);
                    let black = is_black(note);
                    let back = on_panel(&face, p.x - p.w * 0.5 + u * p.w, p.y - p.h * 0.5, cell) + Vec3::Z * 0.006;
                    let rest = Transform::from_translation(back);
                    let (mesh, material, rest) = if bars {
                        // Bars get shorter as they climb.
                        let long = h * (0.62 - 0.26 * (note - from) as f32 / n as f32);
                        let mut s = Shape::default();
                        s.slab(crate::shape::Wood, Vec3::ZERO, Vec3::new(unit * 0.86, long, 0.018), 0.004, hex(0x8a4326) * (0.8 + 0.4 * hash(note as i32, 4)));
                        let y = if black { p.y - p.h * 0.24 } else { p.y + p.h * 0.2 };
                        let at = on_panel(&face, p.x - p.w * 0.5 + u * p.w, y, cell) + Vec3::Z * if black { 0.03 } else { 0.014 };
                        (s.one(meshes), looks.finish[crate::shape::Wood as usize].clone(), Transform::from_translation(at))
                    } else {
                        (two[black as usize].clone(), looks.finish[Gloss as usize].clone(), rest)
                    };
                    let e = put(mesh, material, rest, false);
                    m.keys.push((note, e, rest));
                }
            }
            (Ctl::Pads { n }, _) => {
                let (cols, rows) = (4u8, n / 4);
                let (pw, ph) = (p.w / cols as f32, p.h / rows as f32);
                let mut s = Shape::default();
                s.slab(Glow, Vec3::Z * 0.006, Vec3::new((pw - 0.14) * cell, (ph - 0.14) * cell, 0.012), 0.003, Vec3::ONE);
                let mut colored = |k: u8| {
                    let mut s = Shape::default();
                    let c = accent([Group::Source, Group::Filter, Group::Fx, Group::Seq][(k / 4 % 4) as usize]);
                    s.slab(Glow, Vec3::Z * 0.006, Vec3::new((pw - 0.14) * cell, (ph - 0.14) * cell, 0.012), 0.003, c);
                    s.one(meshes)
                };
                for k in 0..n {
                    let (c, r) = (k % cols, rows - 1 - k / cols);
                    let at = on_panel(&face, p.x - p.w * 0.5 + (c as f32 + 0.5) * pw, p.y - p.h * 0.5 + (r as f32 + 0.5) * ph, cell);
                    let rest = Transform::from_translation(at);
                    let e = put(colored(k), looks.glow[3].clone(), rest, false);
                    m.keys.push((k, e, rest));
                }
            }
            _ => {}
        }
    }
    if let Some((p, show)) = screen {
        let fine = if matches!(show, Show::Needle | Show::Needles) { 40.0 } else { 28.0 };
        let size = UVec2::new((p.w * fine) as u32, (p.h * fine) as u32);
        let mut image = Canvas::new(size.x as usize, size.y as usize, Vec3::ZERO).image(false);
        // One size only: it is drawn anew many times a second.
        image.data = Some(vec![0; (size.x * size.y * 4) as usize]);
        image.texture_descriptor.mip_level_count = 1;
        image.asset_usage = bevy::asset::RenderAssetUsages::all();
        let image = images.add(image);
        let material = materials.add(StandardMaterial { base_color_texture: Some(image.clone()), base_color: LinearRgba::rgb(2.6, 2.6, 2.6).into(), unlit: true, ..default() });
        let quad = meshes.add(Rectangle::new((p.w - 0.06) * cell, (p.h - 0.06) * cell));
        put(quad, material.clone(), Transform::from_translation(on_panel(&face, p.x, p.y, cell) + Vec3::Z * 0.0015), false);
        m.screen = Some(Screen { show, image, material, size, color: accent(def.group) });
    }
    commands.entity(root).insert(m);
    root
}

/// Draws a module's screen from its points.
pub fn draw_screen(s: &Screen, points: &[f32], number_words: &str, data: &mut [u8]) {
    let (w, h) = (s.size.x as usize, s.size.y as usize);
    let mut c = Canvas::new(w, h, s.color * 0.012 + 0.002);
    let (fw, fh) = (w as f32, h as f32);
    let dim = s.color * 0.05;
    for k in 1..8 {
        c.line(Vec2::new(fw * k as f32 / 8.0, 0.0), Vec2::new(fw * k as f32 / 8.0, fh), 1.0, dim, 0.8);
    }
    for k in 1..4 {
        c.line(Vec2::new(0.0, fh * k as f32 / 4.0), Vec2::new(fw, fh * k as f32 / 4.0), 1.0, dim, 0.8);
    }
    let n = points.len();
    match s.show {
        Show::Needle | Show::Needles => {
            let two = s.show == Show::Needles;
            let each = if two { fw * 0.5 } else { fw };
            c.px.fill(hex(0x050403));
            for k in 0..1 + two as usize {
                let (l, m) = (each * k as f32, each * (k as f32 + 0.5));
                let foot = Vec2::new(m, fh * 1.06);
                let r = (fh * 0.8).min(each * 0.62);
                // Lit from below, like paper with a bulb behind it.
                c.paint(Vec2::new(l + 3.0, 3.0), Vec2::new(l + each - 3.0, fh - 3.0), hex(0xffd9a0) * 0.36, |p| 1.0 - (p.distance(Vec2::new(m, fh)) / (each * 0.95)).powi(2) * 0.55);
                let dir = |t: f32| { let a = (t - 0.5) * 1.55; Vec2::new(a.sin(), -a.cos()) };
                let ink = hex(0x16110c) * 0.3;
                let arc = |a: f32, b: f32| (0..=20).map(|k| foot + dir(a + (b - a) * k as f32 / 20.0) * r).collect::<Vec<_>>();
                c.path(&arc(0.0, 0.83), 1.6, ink, 1.0);
                c.path(&arc(0.83, 1.0), 4.0, hex(0xd8281c) * 0.5, 1.0);
                for t in 0..=6 {
                    let t = t as f32 / 6.0;
                    c.line(foot + dir(t) * r, foot + dir(t) * (r + fh * 0.09), 1.6, if t > 0.83 { hex(0xd8281c) * 0.5 } else { ink }, 1.0);
                }
                let v = points[k].clamp(-0.02, 1.04);
                c.line(foot, foot + dir(v) * (r + fh * 0.05), 1.7, hex(0x050403), 1.0);
                c.disc(Vec2::new(m, fh * 1.02), fh * 0.13, hex(0x0c0a08), 1.0);
            }
        }
        Show::Wave => {
            let at = |k: usize| Vec2::new(k as f32 / (n - 1) as f32 * fw, fh * (0.5 - points[k].clamp(-1.0, 1.0) * 0.44));
            for k in 0..n - 1 {
                c.line(at(k), at(k + 1), 4.0, s.color * 0.25, 0.6);
                c.line(at(k), at(k + 1), 1.4, s.color * 0.8 + 0.2, 1.0);
            }
        }
        Show::Bars => {
            let bw = fw / n as f32;
            for (k, v) in points.iter().enumerate() {
                let top = v.clamp(0.0, 1.0) * fh * 0.94;
                let x = (k as f32 + 0.5) * bw;
                c.line(Vec2::new(x, fh), Vec2::new(x, fh - top), bw * 0.7, s.color * 0.6, 0.9);
                c.disc(Vec2::new(x, fh - top), bw * 0.6, s.color * 0.6 + 0.4, 1.0);
            }
        }
        Show::Dots => {
            let r = fh.min(fw) * 0.46;
            for p in points.chunks(2) {
                c.disc(Vec2::new(fw * 0.5 + p[0].clamp(-1.0, 1.0) * r, fh * 0.5 - p[1].clamp(-1.0, 1.0) * r), 1.6, s.color * 0.7 + 0.3, 0.9);
            }
        }
        Show::Number => {
            c.text(Vec2::new(fw * 0.5, fh * 0.55), number_words, fh * 0.5, fw * 0.9, Side::Middle, s.color);
        }
        Show::Tape => {
            let turn = points[0] * 1.6;
            let full = (points[0] / points[1].max(1.0)).clamp(0.0, 1.0);
            let rec = points[2] == 2.0;
            let color = if rec { hex(0xff4438) } else { s.color };
            for (side, load) in [(0.2, 1.0 - full), (0.56, full)] {
                let m = Vec2::new(fw * side, fh * 0.42);
                c.disc(m, fh * (0.16 + 0.2 * load), color * 0.18, 1.0);
                c.ring(m, fh * 0.37, 1.5, color, 0.8);
                for k in 0..3 {
                    let a = Vec2::from_angle(-turn + k as f32 * TAU / 3.0);
                    c.line(m + a * fh * 0.05, m + a * fh * 0.14, 3.0, color, 1.0);
                }
            }
            c.line(Vec2::new(fw * 0.2, fh * 0.8), Vec2::new(fw * 0.56, fh * 0.8), 1.5, color * 0.6, 1.0);
            let t = points[0];
            c.text(Vec2::new(fw * 0.38, fh * 0.9), &format!("{:02}:{:04.1}", (t / 60.0) as u32, t % 60.0), fh * 0.14, fw * 0.5, Side::Middle, color);
            for k in 0..4 {
                let v = points[3 + k].clamp(0.0, 1.0);
                let x = fw * (0.8 + k as f32 * 0.055);
                for b in 0..10 {
                    let lit = v * 10.0 > b as f32;
                    let tone = if b > 7 { hex(0xff4438) } else { s.color };
                    c.slab(Vec2::new(x, fh * (0.86 - b as f32 * 0.08)), Vec2::new(fw * 0.036, fh * 0.055), 0.0, tone * if lit { 1.0 } else { 0.1 }, 1.0);
                }
            }
        }
    }
    for (p, out) in c.px.iter().zip(data.chunks_mut(4)) {
        for k in 0..3 {
            out[k] = (p[k].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
        }
        out[3] = 255;
    }
}

/// A cable along `points`, with a plug at each end and ties round it.
pub fn cable(a: (Vec3, Vec3), b: (Vec3, Vec3), points: &[Vec3], ties: &[(Vec3, Vec3)], color: Vec3) -> Mesh {
    let mut s = Shape::default();
    s.tube(Satin, points, |_| THICK, 7, color);
    for (at, along) in ties {
        s.tube(Satin, &[*at - *along * 0.008, *at + *along * 0.008], |_| THICK * 1.7, 8, hex(0x08080a));
    }
    for (at, out) in [a, b] {
        let turn = Quat::from_rotation_arc(Vec3::Y, out.normalize_or(Vec3::Y));
        s.with(Transform::from_translation(at).with_rotation(turn), |s| {
            s.lathe(Satin, Vec3::ZERO, &[(0.0098, 0.006), (0.0098, 0.022), (0.0085, 0.025), (0.006, 0.026), (0.0056, 0.038), (0.0, 0.039)], 12, 0.0, color * 0.8 + 0.01);
            s.lathe(Satin, Vec3::ZERO, &[(0.0102, 0.010), (0.0102, 0.013)], 12, 0.0, color * 0.25);
        });
    }
    s.raw()
}

#[cfg(test)]
mod memory {
    use super::*;
    use crate::things::{What, find};

    /// What the print of every first studio takes on the graphics card. Old ones have a gigabyte in all.
    #[test]
    fn the_print_fits_on_an_old_card() {
        for (name, make) in crate::starts::ALL {
            let studio = make();
            let mut seen = std::collections::HashSet::new();
            let mut bytes = 0.0;
            for t in studio.things.values() {
                let m = match find(&t.key).map(|i| i.what) { Some(What::Module(m) | What::Gear(m) | What::Unit(m)) => m, _ => continue };
                if seen.insert((m, t.color)) {
                    let f = face(&modules::all()[m]);
                    bytes += (f.w * f.h * DOTS * DOTS) as f64 * 4.0 * 1.34 * 2.0;
                }
            }
            println!("PRINT {name}: {} kinds, {:.0} MB", seen.len(), bytes / 1e6);
        }
    }
}
