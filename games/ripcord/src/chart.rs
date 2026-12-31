//! The map: small in the corner while walking, and large on a page of its own; and the signs that
//! show in the street which way something is.

use crate::{
    below, city::{self, CITY, SITES, Shop},
    folk::{self, FOLK},
    party, purse, story,
    town::Town,
};
use bevy::math::Vec3Swizzles;
use oz_arcade::{prelude::*, room::Room, save::Profile};
use std::f32::consts::{FRAC_PI_2, TAU};

const GOLD: Vec3 = Vec3::new(1.0, 0.8, 0.3);
const RED: Vec3 = Vec3::new(1.0, 0.25, 0.18);
const GREY: Vec3 = Vec3::splat(0.7);
const GREEN: Vec3 = Vec3::new(0.4, 1.0, 0.5);
/// Parcels.
pub const BLUE: Vec3 = Vec3::new(0.4, 0.75, 1.0);
/// The way one marked for oneself.
pub const PINK: Vec3 = Vec3::new(1.0, 0.45, 0.85);
/// The map in the corner: half of its size, and how many metres it shows each way.
pub const SMALL: f32 = 78.0;
const SMALL_SEES: f32 = 62.0;
/// Room for the list beside the large one, and for what is written above and below.
const LIST_WIDE: f32 = 620.0;
const ABOVE: f32 = 128.0;
const BELOW: f32 = 74.0;

/// A square of the screen and the piece of the town that is on it.
struct Sheet {
    at: At,
    /// Its middle, and half of its size.
    mid: Vec2,
    half: f32,
    centre: Vec2,
    /// Units for a metre.
    scale: f32,
    /// How far the town is turned on it.
    turn: f32,
}

impl Sheet {
    /// From the middle of the sheet.
    fn on(&self, at: Vec2) -> Vec2 {
        Vec2::from_angle(self.turn).rotate((at - self.centre) * self.scale)
    }
    fn holds(&self, d: Vec2, room: f32) -> bool {
        d.abs().max_element() < self.half - room
    }
    /// What one looks for stays at the edge.
    fn pinned(&self, d: Vec2) -> Vec2 {
        let most = self.half - 7.0;
        d * (most / d.abs().max_element().max(most))
    }
}

/// The map in the corner. North stays up, so the town is learned like a map, unless one wants it
/// to turn along.
pub fn small(hud: &mut Hud, r: &Town, room: &Room, p: &Profile, turns: bool) {
    let sheet = Sheet { at: At::TopRight, mid: Vec2::new(-28.0 - SMALL, 28.0 + SMALL), half: SMALL, centre: r.me.at.xz(), scale: SMALL / SMALL_SEES, turn: if turns { r.me.look.x } else { 0.0 } };
    draw(hud, &sheet, r, room, p);
    let trail = story::trail(p, r.me.at.xz());
    if let Some(far) = trail.at.map(|at| at.distance(r.me.at.xz())).filter(|far| *far > 12.0) {
        hud.word(At::TopRight, Vec2::new(-28.0, 28.0 + SMALL * 2.0 + 18.0), 13.0, GOLD, format!("{}  {far:.0} M", trail.title));
    }
}

/// The whole town, or all of the one below, whichever holds the place under the cursor.
pub fn large(hud: &mut Hud, r: &Town, room: &Room, p: &Profile, chosen: Option<usize>) {
    hud.on_page();
    let area = hud.area;
    let half = ((area.x - LIST_WIDE - 56.0).min(area.y - ABOVE - BELOW) * 0.5).max(120.0);
    let under = chosen.map_or(r.me.at.xz(), |k| CITY.dishes[k % SITES]);
    let (centre, sees) = if below::is(under) { (below::BELOW, below::HALL + 4.0) } else { (Vec2::ZERO, city::EDGE) };
    let mid = Vec2::new(LIST_WIDE + (area.x - LIST_WIDE - 56.0) * 0.5, ABOVE + half);
    let sheet = Sheet { at: At::TopLeft, mid, half, centre, scale: half / sees, turn: 0.0 };
    draw(hud, &sheet, r, room, p);
    for k in party::places(p) {
        let d = sheet.on(CITY.dishes[k]);
        if !sheet.holds(d, 4.0) {
            continue;
        }
        let (seen, on) = (party::been(p, k), chosen == Some(k));
        if on {
            hud.disc(sheet.at, sheet.mid + d, 15.0, Vec3::ONE, 1.0, 3.0);
        }
        // (At the TopLeft words begin at their place: this puts them in the middle under it.)
        let name = party::place_name(k);
        let size = if on { 15.0 } else { 12.0 };
        let wide = name.len() as f32 * size * 0.56;
        let x = (sheet.mid.x + d.x - wide * 0.5).clamp(mid.x - half + 6.0, (mid.x + half - wide - 6.0).max(mid.x - half + 6.0));
        let y = sheet.mid.y + d.y + 21.0;
        hud.plate(sheet.at, Vec2::new(x - 5.0, y - size * 0.62), Vec2::new(wide + 10.0, size * 1.3), Vec3::new(0.0, 0.004, 0.012), 0.8, 4.0);
        hud.word(sheet.at, Vec2::new(x, y), size, if on { Vec3::ONE } else if seen { Vec3::splat(0.85) } else { Vec3::splat(0.55) }, name);
    }
    // What the shapes mean.
    let y = mid.y + half - 14.0;
    for (k, (what, along, ink)) in [("DISH", 0.0, GREY), ("SHOP", 0.16, Shop::Parts.color()), ("CRATE", 0.32, GOLD), ("WANTS TO PLAY", 0.49, GOLD), ("THE WAY ON", 0.77, GOLD)].into_iter().enumerate() {
        let at = Vec2::new(mid.x - half + 16.0 + along * half * 2.0, y);
        match k {
            0 => hud.disc(sheet.at, at, 6.0, ink, 1.0, 2.0),
            2 => hud.plate(sheet.at, at - 4.0, Vec2::splat(8.0), ink, 1.0, 0.0),
            3 => hud.disc(sheet.at, at, 4.5, ink, 1.0, 0.0),
            _ => hud.diamond(sheet.at, at, if k == 4 { 9.0 } else { 6.5 }, ink, 1.0),
        }
        hud.word(sheet.at, at + Vec2::new(13.0, 0.0), 12.0, Vec3::splat(0.85), what);
    }
}

fn draw(hud: &mut Hud, s: &Sheet, r: &Town, room: &Room, p: &Profile) {
    let (at, c) = (s.at, s.mid);
    // Things grow less than the map does.
    let big = (s.half / SMALL).sqrt();
    hud.plate(at, c - s.half - 3.0, Vec2::splat(s.half * 2.0 + 6.0), Vec3::new(0.0, 0.006, 0.016), if s.half > SMALL { 0.97 } else { 0.62 }, 12.0);
    // Streets and water, piece by piece. (An alley is thin and dim: one has to look for it.)
    let mut line = |street: &city::Street, ink: Vec3, alpha: f32| {
        for w in street.points.chunks(3).zip(street.points.chunks(3).skip(1)) {
            let (a, b) = (s.on(w.0[0]), s.on(w.1[0]));
            let mid = (a + b) * 0.5;
            if s.holds(mid, 4.0) {
                hud.tick(at, c + mid, Vec2::new((street.half * 1.7 * s.scale).max(1.6), a.distance(b) + 1.5), ink, alpha, (b - a).to_angle() - FRAC_PI_2);
            }
        }
    };
    line(&CITY.canal, Vec3::new(0.05, 0.22, 0.38), 0.9);
    for street in &CITY.streets {
        line(street, Vec3::new(0.24, 0.24, 0.29), if street.half < 2.0 { 0.45 } else { 0.95 });
    }
    for (n, dish) in CITY.dishes.iter().enumerate() {
        let d = s.on(*dish);
        if s.holds(d, 5.0) && (!(city::HIDDEN..city::TOWN).contains(&n) || purse::court(p, n - city::HIDDEN)) {
            let busy = r.at(n as u8).is_some();
            hud.disc(at, c + d, big * if busy { 6.0 } else { 4.5 }, if busy { RED } else { GREY }, 0.9, 2.0);
        }
    }
    for (middle, far) in [(below::BELOW, below::HALL), (below::BELOW, 10.0)] {
        // The hall below, and what lies in its middle.
        const DOTS: usize = 64;
        for k in 0..DOTS {
            let d = s.on(middle + Vec2::from_angle(k as f32 / DOTS as f32 * TAU) * far);
            if s.holds(d, 2.0) {
                hud.disc(at, c + d, 1.8 * big, Vec3::new(0.25, 0.75, 0.6), 0.8, 0.0);
            }
        }
    }
    for lift in [CITY.lift, below::LIFT] {
        let d = s.on(lift);
        if s.holds(d, 4.0) {
            hud.plate(at, c + d - 4.0 * big, Vec2::splat(8.0 * big), GREEN, 1.0, 2.0);
        }
    }
    for n in 0..FOLK {
        let d = s.on(r.folk[n].at);
        if s.holds(d, 3.0) {
            let n = n as u8;
            let ink = if folk::eager(n, r.t) && purse::refusal(p, n).is_none() { GOLD } else if purse::beaten(p, n) > 0 { Vec3::splat(0.35) } else { folk::tribe(n).color() };
            hud.disc(at, c + d, big * if folk::champion(n) { 3.6 } else { 2.4 }, ink, 1.0, 0.0);
        }
    }
    let above = !below::is(s.centre);
    for (n, shop) in CITY.shops.iter().enumerate() {
        let d = s.on(shop.door);
        if (n < Shop::ALL.len() && above) || s.holds(d, 5.0) {
            hud.diamond(at, c + s.pinned(d), 5.0 * big, shop.kind.color(), 1.0);
        }
    }
    for (_, spot, open) in &r.crates {
        let d = s.on(*spot);
        if !open && s.holds(d, 3.0) {
            hud.plate(at, c + d - 2.5 * big, Vec2::splat(5.0 * big), GOLD, 1.0, 0.0);
        }
    }
    for (id, o) in &r.others {
        hud.disc(at, c + s.pinned(s.on(o.at.xz())), 5.0 * big, room.color(*id), 1.0, 0.0);
    }
    let me = s.on(r.me.at.xz());
    if s.holds(me, 4.0) {
        let yaw = r.me.look.x - s.turn;
        hud.disc(at, c + me, 4.5 * big, Vec3::ONE, 1.0, 0.0);
        hud.tick(at, c + me + Vec2::new(-yaw.sin(), -yaw.cos()) * 9.0 * big, Vec2::new(2.5, 9.0) * big, Vec3::ONE, 1.0, -yaw);
    }
    for sign in signs(r, room, p) {
        hud.diamond(at, c + s.pinned(s.on(sign.at)), 6.5 * big, sign.ink, 1.0);
        if let Some(beat) = sign.beat {
            hud.disc(at, c + s.pinned(s.on(sign.at)), (7.0 + beat * 9.0) * big, sign.ink, 1.0 - beat, 2.0);
        }
    }
}

/// Something to walk to.
pub struct Sign {
    pub at: Vec2,
    pub ink: Vec3,
    pub words: String,
    /// 0..1 again and again, for what is new and wants to be seen.
    pub beat: Option<f32>,
}

/// All there is to walk to just now: where the story goes on, a parcel, the way one marked, and
/// what the friends point at.
pub fn signs(r: &Town, room: &Room, p: &Profile) -> Vec<Sign> {
    let mut out = Vec::new();
    if let Some(at) = story::trail(p, r.me.at.xz()).at {
        out.push(Sign { at, ink: GOLD, words: String::new(), beat: None });
    }
    if let Some(at) = r.way {
        out.push(Sign { at, ink: PINK, words: String::new(), beat: None });
    }
    if let Some(job) = &r.job {
        out.push(Sign { at: job.to, ink: BLUE, words: folk::person(job.who).name.into(), beat: None });
    }
    out.extend(r.marks.iter().map(|m| Sign { at: m.at, ink: room.color(m.from), words: if m.from == room.me { m.told() } else { format!("{}: {}", room.name(m.from), m.told()) }, beat: Some((m.left * 1.4).fract()) }));
    out
}

/// The signs in the street itself: over the thing where it is in sight, else at the rim of the
/// screen on the side one has to turn to.
pub fn in_street(hud: &mut Hud, eye: &Transform, fov: f32, r: &Town, room: &Room, p: &Profile) {
    /// Nearer than this one sees the thing itself.
    const THERE: f32 = 9.0;
    /// Above the heads of whoever stands there.
    const HIGH: f32 = 3.1;
    let me = r.me.at.xz();
    for sign in signs(r, room, p) {
        let far = sign.at.distance(me);
        if far < THERE && sign.beat.is_none() || below::is(sign.at) != below::is(me) {
            continue;
        }
        let (q, seen) = hud.toward(eye, fov, sign.at.extend(HIGH).xzy());
        let at = At::Share(q);
        let alpha = if seen { 0.95 } else { 0.7 };
        hud.diamond(at, Vec2::ZERO, 11.0, Vec3::splat(0.01), alpha * 0.7);
        hud.diamond(at, Vec2::ZERO, 8.0, sign.ink, alpha);
        if let Some(beat) = sign.beat {
            hud.disc(at, Vec2::ZERO, 10.0 + beat * 16.0, sign.ink, (1.0 - beat) * alpha, 2.5);
        }
        let words = if sign.words.is_empty() { format!("{far:.0} M") } else { format!("{}  {far:.0} M", sign.words) };
        let wide = words.len() as f32 * 7.4 + 12.0;
        hud.plate(at, Vec2::new(-wide * 0.5, 14.0), Vec2::new(wide, 18.0), Vec3::new(0.0, 0.004, 0.012), 0.6, 5.0);
        hud.write(at, Vec2::new(0.0, 23.0), 13.0, sign.ink.lerp(Vec3::ONE, 0.5), alpha, words, false);
    }
}
