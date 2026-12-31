//! A floor: square cells three metres wide, what stands on them, and how to walk, see and
//! find a way across them. `x` runs east and `y` south; a yaw of 0 looks north.

use serde::{Deserialize, Serialize};
use crate::data::{foes::Kind, quests::Quest, story::Who};
use glam::{IVec2, Vec2};

pub const CELL: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tile {
    /// Never dug.
    Rock,
    Floor,
    Path,
    /// Ankle deep: slow.
    Water,
    /// Nothing to stand on, but one can see across.
    Deep,
    Pillar,
    Tree,
    House,
    Fence,
    Door,
    Open,
    Locked,
    /// A lever raises it.
    Gate,
    /// Looks like rock. Isn't.
    Hidden,
}

impl Tile {
    pub fn walks(self) -> bool {
        matches!(self, Tile::Floor | Tile::Path | Tile::Water | Tile::Open)
    }
    /// Could be walked once it is opened.
    pub fn opens(self) -> bool {
        self.walks() || matches!(self, Tile::Door | Tile::Locked | Tile::Gate | Tile::Hidden)
    }
    pub fn sees(self) -> bool {
        self.walks() || matches!(self, Tile::Deep | Tile::Fence | Tile::Pillar | Tile::Tree)
    }
    /// Round, and thinner than its cell.
    pub fn round(self) -> Option<f32> {
        match self {
            Tile::Pillar => Some(0.75),
            Tile::Tree => Some(0.55),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Snare {
    Spikes,
    Darts,
    Flame,
    Gas,
    Alarm,
}

impl Snare {
    pub const ALL: [Snare; 5] = [Snare::Spikes, Snare::Darts, Snare::Flame, Snare::Gas, Snare::Alarm];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Prop {
    Chest { rich: bool },
    Urn,
    Lever,
    /// One of the nine, by region.
    Bell(u8),
    Heartbell,
    Spring,
    Tablet(u8, u8),
    Down,
    /// The way back to the town.
    Up,
    Person(Who),
    Event(u8),
    Snare(Snare),
    Lamp,
    Bed,
    Grave,
    Key,
    Quest(Quest),
    Well,
    Hatch,
    Stall,
    Barrel,
    Board,
    Bones,
    /// The small bed at the bottom.
    SmallBed,
    /// A box that opens to those who do what the verse on it says ([`super::riddle`]).
    Casket(u8),
    /// A bell on a post: low, middle or high.
    Chime(u8),
    /// A candle that does not stay lit.
    Taper,
    /// A stair to one of the places off to the side.
    Aside(u8),
    /// Something somebody has put down: which of [`Floor::left`].
    Left(u16),
    /// A door in the air, and the other side of it.
    Portal,
    /// A hand held up out of the floor, with three things in it ([`crate::data::boons`]).
    Hand,
    /// A mouth in a stone, and which of [`crate::data::riddles::RIDDLES`] it asks.
    Mouth(u8),
    /// A figure that can be turned to look another way.
    Watcher,
    /// A leaf out of a book ([`crate::data::leaves`]).
    Leaf(u8),
    /// A bowl on a stand in a guardian's hall. It is lit when the guardian gets up.
    Brazier,
}

impl Prop {
    /// Whether one would want to go to it, and so the hand on the map stops there.
    pub fn is_on_the_map(self) -> bool {
        !matches!(self, Prop::Lamp | Prop::Urn | Prop::Barrel | Prop::Bones | Prop::Snare(_) | Prop::Brazier | Prop::Grave)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    pub prop: Prop,
    pub at: Vec2,
    pub yaw: f32,
    /// Opened, rung, sprung, read or broken.
    pub used: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Floor {
    /// 0 is the town.
    pub number: u16,
    pub region: usize,
    pub w: i32,
    pub h: i32,
    pub tiles: Vec<Tile>,
    pub props: Vec<Placed>,
    pub foes: Vec<(Kind, Vec2)>,
    pub start: Vec2,
    pub start_yaw: f32,
    /// The guardian's hall: its middle and its door, if there is one.
    pub hall: Option<(Vec2, IVec2)>,
    /// What has been put down here, whether or not it still lies there.
    pub left: Vec<super::held::Left>,
}

pub const AROUND: [IVec2; 4] = [IVec2::new(0, -1), IVec2::new(1, 0), IVec2::new(0, 1), IVec2::new(-1, 0)];

/// The way a yaw looks.
pub fn ahead(yaw: f32) -> Vec2 {
    Vec2::new(-yaw.sin(), -yaw.cos())
}
/// The yaw that looks this way.
pub fn toward(way: Vec2) -> f32 {
    (-way.x).atan2(-way.y)
}
/// The shorter way round from one yaw to another.
pub fn turn(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

impl Floor {
    pub fn cell(at: Vec2) -> IVec2 {
        (at / CELL).floor().as_ivec2()
    }
    pub fn middle(cell: IVec2) -> Vec2 {
        (cell.as_vec2() + 0.5) * CELL
    }
    pub fn index(&self, c: IVec2) -> Option<usize> {
        (c.x >= 0 && c.y >= 0 && c.x < self.w && c.y < self.h).then(|| (c.y * self.w + c.x) as usize)
    }
    pub fn tile(&self, c: IVec2) -> Tile {
        self.index(c).map_or(Tile::Rock, |i| self.tiles[i])
    }
    pub fn set(&mut self, c: IVec2, tile: Tile) {
        if let Some(i) = self.index(c) {
            self.tiles[i] = tile;
        }
    }
    pub fn tile_at(&self, at: Vec2) -> Tile {
        self.tile(Self::cell(at))
    }

    /// Pushes a circle out of everything solid. Flying things cross deep places.
    pub fn slide(&self, mut at: Vec2, radius: f32, flies: bool) -> Vec2 {
        for _ in 0..2 {
            let c = Self::cell(at);
            for y in -1..=1 {
                for x in -1..=1 {
                    let cell = c + IVec2::new(x, y);
                    let tile = self.tile(cell);
                    if tile.walks() || flies && tile == Tile::Deep {
                        continue;
                    }
                    if let Some(round) = tile.round() {
                        let from = at - Self::middle(cell);
                        let gap = from.length();
                        if gap < round + radius {
                            at = Self::middle(cell) + if gap > 1e-3 { from / gap } else { Vec2::X } * (round + radius);
                        }
                        continue;
                    }
                    let low = cell.as_vec2() * CELL;
                    let near = at.clamp(low, low + CELL);
                    let from = at - near;
                    let gap = from.length();
                    if gap >= radius {
                        continue;
                    }
                    if gap > 1e-4 {
                        at = near + from / gap * radius;
                    } else {
                        // Inside: out by the nearest side.
                        let (l, r, u, d) = (at.x - low.x, low.x + CELL - at.x, at.y - low.y, low.y + CELL - at.y);
                        let least = l.min(r).min(u).min(d);
                        if least == l { at.x = low.x - radius } else if least == r { at.x = low.x + CELL + radius } else if least == u { at.y = low.y - radius } else { at.y = low.y + CELL + radius }
                    }
                }
            }
        }
        at
    }

    /// Walks a way that may be longer than a wall is thick, and never through one.
    pub fn go(&self, from: Vec2, way: Vec2, radius: f32, flies: bool) -> Vec2 {
        const MOST_STEPS: f32 = 40.0;
        let longest = (radius * 0.8).max(0.1);
        // Thrown farther than that, one comes no farther: a longer step would clear a wall.
        let way = way.clamp_length_max(longest * MOST_STEPS);
        let steps = (way.length() / longest).ceil().clamp(1.0, MOST_STEPS);
        (0..steps as u32).fold(from, |at, _| self.slide(at + way / steps, radius, flies))
    }

    /// Whether nothing stands between two places.
    pub fn sees(&self, from: Vec2, to: Vec2) -> bool {
        let span = to - from;
        let steps = (span.length() / 0.45).ceil().max(1.0) as i32;
        (0..=steps).all(|i| {
            let at = from + span * (i as f32 / steps as f32);
            let cell = Self::cell(at);
            let tile = self.tile(cell);
            tile.sees() && tile.round().is_none_or(|r| at.distance(Self::middle(cell)) > r)
        })
    }

    /// Whether a walker could go straight there.
    pub fn clear(&self, from: Vec2, to: Vec2, radius: f32) -> bool {
        let span = to - from;
        let side = span.perp().normalize_or_zero() * radius;
        let steps = (span.length() / 0.6).ceil().max(1.0) as i32;
        (0..=steps).all(|i| {
            let at = from + span * (i as f32 / steps as f32);
            [at, at + side, at - side].iter().all(|p| self.tile_at(*p).walks())
        })
    }

    /// Steps from `from` to everywhere it can be walked to; `u16::MAX` where it cannot.
    pub fn distances(&self, from: IVec2, passes: impl Fn(Tile) -> bool) -> Vec<u16> {
        let mut steps = vec![u16::MAX; self.tiles.len()];
        let mut queue = std::collections::VecDeque::new();
        if let Some(i) = self.index(from) {
            steps[i] = 0;
            queue.push_back(from);
        }
        while let Some(c) = queue.pop_front() {
            let here = steps[(c.y * self.w + c.x) as usize];
            for way in AROUND {
                let next = c + way;
                if let Some(i) = self.index(next)
                    && steps[i] == u16::MAX
                    && passes(self.tiles[i])
                {
                    steps[i] = here + 1;
                    queue.push_back(next);
                }
            }
        }
        steps
    }

    /// The next step down a field of distances: where to walk from here.
    pub fn downhill(&self, field: &[u16], at: Vec2) -> Option<Vec2> {
        let here = Self::cell(at);
        let value = |c: IVec2| self.index(c).map_or(u16::MAX, |i| field[i]);
        let mut best = (value(here), None);
        for y in -1..=1 {
            for x in -1..=1 {
                let c = here + IVec2::new(x, y);
                // Never cut a corner.
                if x != 0 && y != 0 && (value(here + IVec2::new(x, 0)) == u16::MAX || value(here + IVec2::new(0, y)) == u16::MAX) {
                    continue;
                }
                if value(c) < best.0 {
                    best = (value(c), Some(c));
                }
            }
        }
        best.1.map(Self::middle)
    }

    pub fn find(&self, prop: impl Fn(Prop) -> bool) -> Option<usize> {
        self.props.iter().position(|p| prop(p.prop))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room() -> Floor {
        let mut tiles = vec![Tile::Rock; 49];
        for y in 1..6 {
            for x in 1..6 {
                tiles[y * 7 + x] = Tile::Floor;
            }
        }
        tiles[3 * 7 + 3] = Tile::Pillar;
        Floor { number: 1, region: 0, w: 7, h: 7, tiles, props: vec![], foes: vec![], start: Vec2::splat(5.0), start_yaw: 0.0, hall: None, left: vec![] }
    }

    #[test]
    fn nothing_walks_through_walls_or_pillars() {
        let floor = room();
        let mut at = Vec2::splat(6.0);
        for step in 0..4000 {
            at = floor.slide(at + Vec2::from_angle(step as f32 * 0.37) * 0.15 + Vec2::new(0.05, 0.03), 0.4, false);
            assert!(at.min_element() >= 3.39 && at.max_element() <= 17.61, "{at}");
            assert!(at.distance(Vec2::splat(10.5)) > 1.14);
        }
        assert!(!floor.sees(Vec2::new(5.0, 10.5), Vec2::new(16.0, 10.5)));
        assert!(floor.sees(Vec2::new(5.0, 5.0), Vec2::new(16.0, 5.0)));
    }

    #[test]
    fn yaws_and_ways_agree() {
        for i in 0..16 {
            let yaw = i as f32 * 0.4 - 3.0;
            assert!(turn(toward(ahead(yaw)), yaw).abs() < 1e-4);
        }
        assert!(ahead(0.0).distance(Vec2::NEG_Y) < 1e-6);
    }
}
