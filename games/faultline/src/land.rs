//! Maps: what is drawn in the editor, saved, sent to friends and played on. Plus what follows
//! from it: how high every corner is, and where one can walk and build.

use crate::data::Kind;
use glam::{IVec2, Vec2};
use serde::{Deserialize, Serialize};

/// Goes up when saved maps would no longer be understood.
pub const VERSION: u16 = 1;
/// Metres from one level to the next. A tile is one metre.
pub const STEP: f32 = 2.0;
/// Level 0 is the fault itself: nothing walks there.
pub const LEVELS: u8 = 4;
pub const SMALLEST: u16 = 48;
pub const LARGEST: u16 = 192;
/// Players a map can have.
pub const MOST: usize = 6;
/// How far a map can change a number of a unit, in tenths: down to so much less, up to so much more.
pub const TWEAK_LEAST: i8 = -8;
pub const TWEAK_MOST: i8 = 20;

pub type Spot = (u16, u16);

pub fn middle(s: Spot) -> Vec2 {
    Vec2::new(s.0 as f32 + 0.5, s.1 as f32 + 0.5)
}

/// Things that stand about. All of them are in the way.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Prop {
    Rock,
    Boulder,
    Tree,
    Spike,
    Lamp,
    Ruin,
}

impl Prop {
    pub const ALL: [Prop; 6] = [Prop::Rock, Prop::Boulder, Prop::Tree, Prop::Spike, Prop::Lamp, Prop::Ruin];
    pub fn name(self) -> &'static str {
        match self {
            Prop::Rock => "ROCK",
            Prop::Boulder => "BOULDER",
            Prop::Tree => "TREE",
            Prop::Spike => "SPIKE",
            Prop::Lamp => "LAMP",
            Prop::Ruin => "RUIN",
        }
    }
    /// Tiles along each side.
    pub fn size(self) -> u16 {
        if matches!(self, Prop::Boulder | Prop::Ruin) { 2 } else { 1 }
    }
}

/// What the light and the ground are like.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Mood {
    #[default]
    Dusk,
    Jungle,
    Frost,
    Ember,
}

impl Mood {
    pub const ALL: [Mood; 4] = [Mood::Dusk, Mood::Jungle, Mood::Frost, Mood::Ember];
    pub fn name(self) -> &'static str {
        match self {
            Mood::Dusk => "DUSK",
            Mood::Jungle => "JUNGLE NIGHT",
            Mood::Frost => "FROST",
            Mood::Ember => "EMBER",
        }
    }
}

/// A unit or building that is there from the start. `owner` 0-5 are players, 6 is the wild.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Placed {
    pub kind: Kind,
    pub owner: u8,
    pub at: Spot,
}

/// A round place with a number, for rules to talk about.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Region {
    pub at: Spot,
    pub reach: u16,
}

/// When a rule goes off.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum When {
    /// Seconds after the start.
    At(u16),
    /// Every so many seconds.
    Every(u16),
    /// Any unit of this player (6: the wild, 7: anyone) comes into this region.
    Enters(u8, u8),
    /// This player has so many of this.
    Has(u8, Kind, u8),
    /// This player has none of this left.
    Lost(u8, Kind),
    /// This player has gathered that much ore in all, in hundreds.
    Gathered(u8, u16),
    /// Another rule has gone off.
    After(u8),
}

/// And what it does.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Then {
    Say(String),
    /// So many of these for this player in this region; true: they attack.
    Spawn { kind: Kind, count: u8, owner: u8, region: u8, angry: bool },
    /// Ore and flux, in tens.
    Give { player: u8, ore: u16, flux: u16 },
    /// Everyone sees this region for a while.
    Show(u8),
    /// The players (all but the wild) win, or lose.
    Win,
    Lose,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Rule {
    pub when: When,
    pub then: Vec<Then>,
}

/// How a kind differs on this map, in steps of a tenth.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Tweak {
    pub kind: Kind,
    pub health: i8,
    pub damage: i8,
    pub speed: i8,
    pub cost: i8,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Land {
    pub name: String,
    pub about: String,
    pub wide: u16,
    pub tall: u16,
    pub mood: Mood,
    /// Row by row: 0 to 3.
    pub level: Vec<u8>,
    pub ramp: Vec<bool>,
    /// Which of the mood's grounds: 0 to 3.
    pub skin: Vec<u8>,
    pub starts: Vec<Spot>,
    /// Rocks of ore and how much is in them.
    pub ores: Vec<(Spot, u16)>,
    /// The middle tile of each vent.
    pub vents: Vec<Spot>,
    pub props: Vec<(Prop, Spot)>,
    pub placed: Vec<Placed>,
    pub regions: Vec<Region>,
    pub rules: Vec<Rule>,
    pub tweaks: Vec<Tweak>,
}

impl Default for Land {
    fn default() -> Self {
        Self::blank(96, 96)
    }
}

pub const ORE: u16 = 1500;
pub const FLUX: u16 = 2250;

impl Land {
    pub fn blank(wide: u16, tall: u16) -> Self {
        let n = wide as usize * tall as usize;
        Self {
            name: "NEW MAP".into(), about: String::new(), wide, tall, mood: Mood::Dusk, level: vec![2; n], ramp: vec![false; n], skin: vec![0; n],
            starts: vec![], ores: vec![], vents: vec![], props: vec![], placed: vec![], regions: vec![], rules: vec![], tweaks: vec![],
        }
    }

    /// The same map with more or less around it: the middle stays the middle.
    pub fn resized(&self, wide: u16, tall: u16) -> Self {
        let mut new = Self { wide, tall, level: vec![], ramp: vec![], skin: vec![], ..self.clone() };
        let (dx, dy) = ((wide as i32 - self.wide as i32) / 2, (tall as i32 - self.tall as i32) / 2);
        for y in 0..tall as i32 {
            for x in 0..wide as i32 {
                // (New ground goes on as the edge was.)
                let from = self.index((x - dx).clamp(0, self.wide as i32 - 1), (y - dy).clamp(0, self.tall as i32 - 1)).unwrap_or(0);
                new.level.push(self.level[from]);
                new.ramp.push(self.ramp[from]);
                new.skin.push(self.skin[from]);
            }
        }
        let fits = |s: &mut Spot| {
            let (x, y) = (s.0 as i32 + dx, s.1 as i32 + dy);
            *s = (x.max(0) as u16, y.max(0) as u16);
            x >= 2 && y >= 2 && x < wide as i32 - 2 && y < tall as i32 - 2
        };
        new.starts.retain_mut(fits);
        new.ores.retain_mut(|o| fits(&mut o.0));
        new.vents.retain_mut(fits);
        new.props.retain_mut(|p| fits(&mut p.1));
        new.placed.retain_mut(|p| fits(&mut p.at));
        // (Rules speak of regions by their number, so none is lost.)
        for r in &mut new.regions {
            fits(&mut r.at);
            r.at = (r.at.0.min(wide - 1), r.at.1.min(tall - 1));
        }
        new
    }
    /// Takes a region away; rules that spoke of a later one still do.
    pub fn drop_region(&mut self, n: usize) {
        self.regions.remove(n);
        let fix = |r: &mut u8| *r -= (*r as usize > n) as u8;
        for rule in &mut self.rules {
            if let When::Enters(_, r) = &mut rule.when {
                fix(r);
            }
            for t in &mut rule.then {
                if let Then::Spawn { region, .. } | Then::Show(region) = t {
                    fix(region);
                }
            }
        }
    }

    pub fn index(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.wide as i32 && y < self.tall as i32).then(|| y as usize * self.wide as usize + x as usize)
    }

    /// Eight rocks and two vents around a place for a headquarters, on the side `turn` quarter
    /// turns from the upper left.
    pub fn base(&mut self, at: Spot, turn: u8, share: f32) {
        const ROCKS: [(i32, i32); 8] = [(-6, 1), (-7, -1), (-6, -3), (-6, -5), (-4, -6), (-2, -7), (0, -6), (2, -7)];
        const VENTS: [(i32, i32); 2] = [(-7, 5), (6, -7)];
        let spin = |(mut x, mut y): (i32, i32)| {
            for _ in 0..turn % 4 {
                (x, y) = (-y, x);
            }
            (at.0 as i32 + x, at.1 as i32 + y)
        };
        for (x, y) in ROCKS.map(spin) {
            if self.index(x, y).is_some() {
                self.ores.push(((x as u16, y as u16), (ORE as f32 * share) as u16));
            }
        }
        for (x, y) in VENTS.map(spin) {
            if self.index(x - 1, y - 1).is_some() && self.index(x + 1, y + 1).is_some() {
                self.vents.push((x as u16, y as u16));
            }
        }
    }

    /// As it is kept in files and sent to friends: runs of the same byte written once.
    pub fn write(&self) -> Vec<u8> {
        let raw = bincode::serialize(self).unwrap_or_default();
        let mut out = b"FLMAP".to_vec();
        out.extend(VERSION.to_le_bytes());
        out.extend((raw.len() as u32).to_le_bytes());
        let mut i = 0;
        while i < raw.len() {
            let b = raw[i];
            let run = raw[i..].iter().take(255).take_while(|c| **c == b).count();
            // (Short runs of other bytes would grow: those are written as they are.)
            if run >= 4 {
                out.extend([0, run as u8, b]);
                i += run;
            } else {
                let mut n = 0;
                while i + n < raw.len() && n < 255 && !(i + n + 4 <= raw.len() && raw[i + n..i + n + 4].iter().all(|c| *c == raw[i + n])) {
                    n += 1;
                }
                out.extend([1, n as u8]);
                out.extend(&raw[i..i + n]);
                i += n;
            }
        }
        out
    }

    /// Nothing if it is not one of ours, damaged, or makes no sense.
    pub fn read(bytes: &[u8]) -> Option<Land> {
        let rest = bytes.strip_prefix(b"FLMAP")?;
        let (version, rest) = rest.split_at_checked(2)?;
        if version != VERSION.to_le_bytes() {
            return None;
        }
        let (length, mut rest) = rest.split_at_checked(4)?;
        let length = u32::from_le_bytes(length.try_into().ok()?) as usize;
        if length > 4_000_000 {
            return None;
        }
        let mut raw = Vec::with_capacity(length);
        while let [how, n, after @ ..] = rest {
            let n = *n as usize;
            if *how == 0 {
                raw.resize(raw.len() + n, *after.first()?);
                rest = &after[1..];
            } else {
                raw.extend(after.get(..n)?);
                rest = &after[n..];
            }
            if raw.len() > length || n == 0 {
                return None;
            }
        }
        let land: Land = bincode::deserialize(&raw).ok()?;
        land.sound().then_some(land)
    }

    /// Whether all in it is where it can be.
    fn sound(&self) -> bool {
        let n = self.wide as usize * self.tall as usize;
        let on = |s: &Spot| s.0 < self.wide && s.1 < self.tall;
        (SMALLEST..=LARGEST).contains(&self.wide)
            && (SMALLEST..=LARGEST).contains(&self.tall)
            && [self.level.len(), self.ramp.len(), self.skin.len()] == [n; 3]
            && self.level.iter().all(|l| *l < LEVELS)
            && self.starts.len() <= MOST
            && self.tweaks.iter().all(|t| [t.health, t.damage, t.speed, t.cost].iter().all(|n| (TWEAK_LEAST..=TWEAK_MOST).contains(n)))
            && self.starts.iter().chain(self.ores.iter().map(|o| &o.0)).chain(&self.vents).chain(self.props.iter().map(|p| &p.1)).chain(self.placed.iter().map(|p| &p.at)).chain(self.regions.iter().map(|r| &r.at)).all(on)
    }

    /// What is still missing before it can be played; nothing if it can.
    pub fn trouble(&self) -> Option<String> {
        if self.starts.len() < 2 && self.rules.is_empty() {
            return Some("IT NEEDS TWO PLACES TO START, OR RULES".into());
        }
        if self.starts.is_empty() && self.placed.iter().all(|p| p.owner >= 6) {
            return Some("NOBODY STARTS ANYWHERE".into());
        }
        let lay = Lay::of(self);
        for (i, s) in self.starts.iter().enumerate() {
            if !lay.room(self, *s, 5) {
                return Some(format!("START {} IS NOT ON FLAT, FREE GROUND", i + 1));
            }
        }
        None
    }
}

/// What follows from a [`Land`]: heights and where things fit.
#[derive(Clone, Default)]
pub struct Lay {
    pub wide: usize,
    pub tall: usize,
    /// Heights of the corners, one more each way than there are tiles.
    pub corners: Vec<f32>,
    /// Nothing walks here, ever.
    pub hard: Vec<bool>,
    /// Can be built on, as far as the ground goes.
    pub flat: Vec<bool>,
    /// The level sight counts by.
    pub level: Vec<u8>,
}

impl Lay {
    pub fn of(land: &Land) -> Lay {
        let (w, h) = (land.wide as usize, land.tall as usize);
        let across = w + 1;
        let mut corners = vec![0.0f32; across * (h + 1)];
        let mut loose = Vec::new();
        for y in 0..=h {
            for x in 0..=w {
                let mut top: Option<u8> = None;
                let (mut sum, mut n) = (0.0, 0.0);
                for (tx, ty) in [(x, y), (x.wrapping_sub(1), y), (x, y.wrapping_sub(1)), (x.wrapping_sub(1), y.wrapping_sub(1))] {
                    if tx < w && ty < h {
                        let i = ty * w + tx;
                        if !land.ramp[i] {
                            top = Some(top.map_or(land.level[i], |t| t.max(land.level[i])));
                        }
                        sum += land.level[i] as f32;
                        n += 1.0;
                    }
                }
                let i = y * across + x;
                match top {
                    Some(t) => corners[i] = t as f32 * STEP,
                    None => {
                        corners[i] = sum / f32::max(n, 1.0) * STEP;
                        loose.push(i);
                    }
                }
            }
        }
        // The insides of ramps settle between what they touch.
        for _ in 0..if loose.is_empty() { 0 } else { 160 } {
            for i in &loose {
                let (x, y) = (i % across, i / across);
                let (mut sum, mut n) = (0.0, 0.0);
                for (cx, cy) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                    if cx < across && cy <= h {
                        sum += corners[cy * across + cx];
                        n += 1.0;
                    }
                }
                corners[*i] = sum / n;
            }
        }
        let mut lay = Lay { wide: w, tall: h, corners, hard: vec![false; w * h], flat: vec![false; w * h], level: land.level.clone() };
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let c = lay.around(x, y);
                let (lo, hi) = (c.iter().copied().fold(f32::MAX, f32::min), c.iter().copied().fold(0.0, f32::max));
                let cliff = hi - lo > STEP * 0.75 && !land.ramp[i];
                lay.hard[i] = cliff || land.level[i] == 0 && !land.ramp[i] || x == 0 || y == 0 || x == w - 1 || y == h - 1;
                lay.flat[i] = !lay.hard[i] && !land.ramp[i] && hi - lo < 0.01;
                if land.ramp[i] {
                    lay.level[i] = ((lo + hi) * 0.5 / STEP + 0.25) as u8;
                }
            }
        }
        for (prop, at) in &land.props {
            for y in at.1..at.1 + prop.size() {
                for x in at.0..at.0 + prop.size() {
                    if let Some(i) = land.index(x as i32, y as i32) {
                        (lay.hard[i], lay.flat[i]) = (true, false);
                    }
                }
            }
        }
        lay
    }

    /// Heights of a tile's four corners.
    pub fn around(&self, x: usize, y: usize) -> [f32; 4] {
        let i = y * (self.wide + 1) + x;
        [self.corners[i], self.corners[i + 1], self.corners[i + self.wide + 1], self.corners[i + self.wide + 2]]
    }

    /// How high the ground is at a point.
    pub fn height(&self, p: Vec2) -> f32 {
        let q = p.clamp(Vec2::ZERO, Vec2::new(self.wide as f32 - 0.001, self.tall as f32 - 0.001));
        if self.corners.is_empty() {
            return 0.0;
        }
        let (x, y) = (q.x as usize, q.y as usize);
        let (fx, fy) = (q.x - x as f32, q.y - y as f32);
        let [a, b, c, d] = self.around(x, y);
        (a * (1.0 - fx) + b * fx) * (1.0 - fy) + (c * (1.0 - fx) + d * fx) * fy
    }

    pub fn tile(&self, p: Vec2) -> usize {
        let x = (p.x.max(0.0) as usize).min(self.wide - 1);
        let y = (p.y.max(0.0) as usize).min(self.tall - 1);
        y * self.wide + x
    }

    /// Whether a building this large, around this tile, stands on flat and empty land.
    pub fn room(&self, land: &Land, at: Spot, size: u8) -> bool {
        let from = corner(at, size);
        let clear = (0..size as i32).all(|y| (0..size as i32).all(|x| land.index(from.x + x, from.y + y).is_some_and(|i| self.flat[i])));
        clear && land.ores.iter().all(|(o, _)| gap(from, size, *o, 1) >= 0) && land.vents.iter().all(|v| gap(from, size, *v, 3) >= 0)
    }
}

/// The upper left tile of a building around `at`.
pub fn corner(at: Spot, size: u8) -> IVec2 {
    IVec2::new(at.0 as i32 - size as i32 / 2, at.1 as i32 - size as i32 / 2)
}
/// The middle of it, in metres.
pub fn heart(at: Spot, size: u8) -> Vec2 {
    corner(at, size).as_vec2() + size as f32 * 0.5
}
/// Free tiles between two squares; below zero if they lie on each other.
pub fn gap(from: IVec2, size: u8, other: Spot, other_size: u8) -> i32 {
    let o = corner(other, other_size);
    let (a, b) = (size as i32, other_size as i32);
    let dx = (o.x - (from.x + a)).max(from.x - (o.x + b));
    let dy = (o.y - (from.y + a)).max(from.y - (o.y + b));
    dx.max(dy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_come_back_as_they_were_and_damaged_ones_do_not() {
        let mut land = Land::blank(64, 80);
        land.base((20, 20), 1, 1.0);
        land.level[700] = 3;
        land.rules.push(Rule { when: When::At(4), then: vec![Then::Say("HELLO".into())] });
        let bytes = land.write();
        assert!(bytes.len() < 2_000);
        assert_eq!(Land::read(&bytes), Some(land));
        for cut in [3, 9, 40, bytes.len() - 1] {
            assert_eq!(Land::read(&bytes[..cut]), None);
        }
        let mut wrong = bytes.clone();
        for i in (0..bytes.len()).step_by(7) {
            wrong[i] ^= 0x55;
            let _ = Land::read(&wrong);
        }
    }

    #[test]
    fn a_map_can_grow_and_shrink() {
        let mut land = Land::blank(64, 64);
        land.level[32 * 64 + 32] = 3;
        land.starts.push((32, 32));
        land.starts.push((3, 3));
        let more = land.resized(96, 80);
        assert_eq!((more.starts[0], more.level[40 * 96 + 48]), ((48, 40), 3));
        assert!(more.sound());
        let less = more.resized(64, 64);
        assert_eq!(less, land);
        assert_eq!(land.resized(48, 48).starts.len(), 1);
    }

    #[test]
    fn cliffs_stop_and_ramps_do_not() {
        let mut land = Land::blank(64, 64);
        for y in 0..64 {
            for x in 30..64 {
                land.level[y * 64 + x] = 3;
            }
            for x in 26..31 {
                land.ramp[y * 64 + x] = (20..26).contains(&y);
            }
        }
        let lay = Lay::of(&land);
        assert!(lay.hard[40 * 64 + 29] && !lay.hard[40 * 64 + 28] && !lay.hard[40 * 64 + 30]);
        assert!((26..31).all(|x| !lay.hard[22 * 64 + x]));
        let up: Vec<f32> = (25..32).map(|x| lay.height(Vec2::new(x as f32 + 0.5, 23.0))).collect();
        assert!(up.windows(2).all(|w| w[1] >= w[0] - 1e-4) && up[6] - up[0] > 1.9, "{up:?}");
    }
}
