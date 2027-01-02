//! A tower whose top is somebody's is climbed floor by floor. The black has grown into its stairways, and lets nobody up
//! from a floor until those who hold that floor have fallen. Its elevator goes as far as one has fought, and no further.
//! On the roof sits whoever it belongs to, and the rest of them come up behind.

use super::{
    Game,
    body::{TALL, WIDE, xz},
    chunk::{Chunk, Home},
    foe::Mood,
    game::Tell,
    places::Places,
};
use crate::data::{cues::Cue, foes::{Kind, Twist, who_walks}, stuff::Rare};
use glam::{IVec2, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The foot of a flight of stairs in a tower, as high as the room is: what fills it when nobody is let up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foot {
    pub floor: u8,
    pub min: Vec3,
    pub max: Vec3,
}

/// How far a tower has been climbed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Climb {
    /// The floor that is held now: from there on up every stairway that can be shut is. As many as there are floors: none is.
    pub held: u8,
    /// How many of those who hold it are left, as far as they have come.
    pub left: u8,
}

/// Floors are fought for at most so often in one tower; those between are only lived in.
const FIGHTS: u8 = 5;
/// So many more than there are players hold the first floor, one more for so many floors, and never more than this.
const FEWEST: usize = 3;
const FLOORS_A_HEAD: u8 = 2;
const MOST: usize = 9;
/// From so near the throne it counts as being up there, and how far below it those come from who come up behind (m).
const ON_TOP: f32 = 1.6;
const BEHIND: (f32, f32) = (2.0, 7.5);
/// How far from somebody one of them has to begin (m), and how often a place out of sight is looked for before any will do.
const ROOM: f32 = 4.0;
const TRIES: u8 = 12;
/// Every so many floors they are a level more, and every so many of them one is twisted.
const FLOORS_A_LEVEL: u8 = 2;
const TWISTED: usize = 4;
/// Steps of the director after which whoever is left and has not been found comes looking: about half a minute.
const COMES_LOOKING: u16 = 90;
/// An ember more on top for so many floors.
const FLOORS_AN_EMBER: u8 = 4;
const EMBERS_MOST: u8 = 2;

/// Those who hold a floor just now.
#[derive(Default)]
pub(super) struct Holders {
    ids: Vec<u32>,
    came: bool,
    /// Somebody was left behind and not beaten: they are back when one comes again.
    lost: bool,
    tried: u8,
    idle: u16,
    behind: bool,
}
pub(super) type Garrisons = HashMap<IVec2, Holders>;

/// Whether the way up from a floor can be shut: the topmost always can, and from there down every second or third.
pub fn is_fought_for(floor: u8, floors: u8) -> bool {
    floor < floors && (floors - 1 - floor).is_multiple_of(floors.div_ceil(FIGHTS).max(1))
}
fn next_fight(from: u8, floors: u8) -> u8 { (from..floors).find(|f| is_fought_for(*f, floors)).unwrap_or(floors) }

/// The tower of a chunk that has somebody on top: how high a floor is, and which home it is.
fn tower(k: &Chunk) -> Option<(Vec3, &Home, f32)> {
    let t = k.throne?;
    let h = k.homes.iter().find(|h| h.tower && t.cmpge(h.min).all() && t.cmple(h.max).all())?;
    Some((t, h, (t.y - h.min.y) / f32::from(h.floors.max(1))))
}

impl Places {
    /// What has grown into the stairways of a tower and keeps everybody down there.
    pub fn shut_stairs(&self, c: IVec2) -> impl Iterator<Item = &Foot> {
        let floors = self.made.get(&c).and_then(|k| tower(k)).map_or(0, |t| t.1.floors);
        let climb = self.climbs.get(&c).copied();
        self.made.get(&c).into_iter().flat_map(|k| &k.feet).filter(move |f| climb.is_some_and(|k| f.floor >= k.held) && is_fought_for(f.floor, floors))
    }
    pub(super) fn stairs_near(&self, c: IVec2, (min, max): (Vec2, Vec2), mut each: impl FnMut(Vec3, Vec3)) {
        if !self.climbs.contains_key(&c) { return }
        for f in self.shut_stairs(c) { if f.max.x > min.x && f.min.x < max.x && f.max.z > min.y && f.min.z < max.y { each(f.min, f.max) } }
    }
    /// The highest floor the elevator of a place goes to: one has to have won it first.
    pub fn lift_goes_to(&self, c: IVec2) -> u8 {
        let Some(climb) = self.climbs.get(&c) else { return u8::MAX };
        if self.made.get(&c).and_then(|k| tower(k)).is_some_and(|t| climb.held >= t.1.floors) { u8::MAX } else { climb.held.saturating_sub(1) }
    }
}

impl Game {
    /// The tower one is in, if it is held: its name, how many floors it has, and how far one is.
    pub fn climbing(&self) -> Option<(&str, u8, Climb)> {
        let c = super::world::chunk_of(self.hero.at);
        let climb = *self.places.climbs.get(&c)?;
        let (_, h, _) = tower(self.places.made.get(&c)?)?;
        (self.hero.at.cmpge(h.min).all() && self.hero.at.cmple(h.max + Vec3::Y * 3.0).all()).then(|| (h.name.as_str(), h.floors, climb))
    }

    /// Somebody sits up there: from now on it is held.
    pub(super) fn holds_tower(&mut self, c: IVec2) {
        if self.places.climbs.contains_key(&c) { return }
        let chunk = self.places.chunk(c);
        let Some((_, h, tall)) = tower(&chunk) else { return };
        // Whoever wakes up in it has been let up that far.
        let up = self.everybody().filter(|p| p.cmpge(h.min).all() && p.cmple(h.max).all()).map(|p| ((p.y - h.min.y) / tall) as u8).max();
        let mut held = next_fight(up.unwrap_or(0), h.floors);
        let inside = |p: Vec3, f: &Foot| p.x + WIDE > f.min.x && p.x - WIDE < f.max.x && p.z + WIDE > f.min.z && p.z - WIDE < f.max.z && p.y < f.max.y && p.y + TALL > f.min.y;
        if chunk.feet.iter().any(|f| f.floor >= held && self.everybody().any(|p| inside(p, f))) { held = next_fight(held + 1, h.floors) }
        self.director.garrisons.remove(&c);
        self.climbs_to(c, Some(Climb { held, left: 0 }));
    }
    fn climbs_to(&mut self, chunk: IVec2, climb: Option<Climb>) {
        if self.places.climbs.get(&chunk).copied() == climb { return }
        self.tell(Tell::Climb { chunk, climb });
    }
    /// Everybody is told how far it is, and what opens is heard.
    pub(super) fn hears_climb(&mut self, c: IVec2, climb: Option<Climb>) {
        let was: Vec<Foot> = self.places.shut_stairs(c).copied().collect();
        match climb { Some(k) => { self.places.climbs.insert(c, k); } None => { self.places.climbs.remove(&c); } }
        let now: Vec<Foot> = self.places.shut_stairs(c).copied().collect();
        for f in was.iter().filter(|f| !now.contains(f)) {
            let at = (f.min + f.max) / 2.0;
            self.news.push(super::game::News::Rises { at: at.with_y(f.min.y), good: false });
            self.news.push(super::game::News::CueAt(Cue::Hollow, at));
        }
    }

    /// Whoever it belonged to has fallen: how many embers were up there besides the one they all keep.
    pub(super) fn tower_falls(&mut self, at: Vec3) -> u8 {
        let c = super::world::chunk_of(at);
        let Some(floors) = self.places.made.get(&c).and_then(|k| tower(k)).map(|t| t.1.floors) else { return 0 };
        if !self.places.climbs.contains_key(&c) { return 0 }
        self.director.garrisons.remove(&c);
        self.climbs_to(c, None);
        (floors / FLOORS_AN_EMBER).min(EMBERS_MOST)
    }

    /// Sees to those who hold each tower somebody is in. Called some times a second, where the world is kept.
    pub(super) fn garrisons(&mut self) {
        let mut all: Vec<IVec2> = self.everybody().map(super::world::chunk_of).filter(|c| self.places.climbs.contains_key(c)).collect();
        all.sort_by_key(|c| (c.x, c.y));
        all.dedup();
        for c in all {
            let chunk = self.places.chunk(c);
            let Some((throne, home, tall)) = tower(&chunk) else { continue };
            let Some(at) = self.everybody().filter(|p| p.cmpge(home.min).all() && p.cmple(home.max).all()).max_by(|a, b| a.y.total_cmp(&b.y)) else { continue };
            let climb = self.places.climbs[&c];
            let mut g = self.director.garrisons.remove(&c).unwrap_or_default();
            if climb.held >= home.floors {
                if !g.behind && at.y > throne.y - ON_TOP {
                    g.behind = true;
                    self.holds(&chunk, home, (throne.y - BEHIND.1, throne.y - BEHIND.0), home.floors, Some(throne), true);
                    self.tell(Tell::Cue { cue: Cue::Horn, at: throne + Vec3::Y * 4.0 });
                    self.tell(Tell::Toast("THE REST OF THEM ARE COMING UP BEHIND YOU".into()));
                }
                self.director.garrisons.insert(c, g);
                continue;
            }
            let low = home.min.y + tall * f32::from(climb.held);
            let there = (low - 0.3, low + tall - 0.4);
            if !g.came {
                g.tried += 1;
                g.ids = self.holds(&chunk, home, there, climb.held, None, g.tried > TRIES);
                g.came = !g.ids.is_empty();
                (g.lost, g.idle) = (false, 0);
                // A floor nobody can be on is nobody's.
                if g.tried > TRIES * 2 && !g.came { g.came = true }
            } else {
                let before = g.ids.len();
                let foes = &self.foes;
                g.ids.retain(|id| match foes.iter().find(|f| f.id == *id) { Some(f) => f.alive(), None => { g.lost = true; false } });
                g.idle = if g.ids.len() < before { 0 } else { g.idle.saturating_add(1) };
                if g.idle > COMES_LOOKING {
                    // Whoever sits somewhere and waits is not to be searched for under every bed.
                    g.idle = 0;
                    for f in self.foes.iter_mut().filter(|f| g.ids.contains(&f.id)) { (f.mood, f.mind.goal) = (Mood::Hunt, Some(at)) }
                    let lair = chunk.lairs.iter().copied().filter(|l| l.y > there.0 && l.y < there.1 && l.cmpge(home.min).all() && l.cmple(home.max).all() && !self.witnessed(*l)).min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)));
                    let unseen: Vec<u32> = self.foes.iter().filter(|f| g.ids.contains(&f.id) && !self.witnessed(f.at)).map(|f| f.id).collect();
                    if let Some(l) = lair { for f in self.foes.iter_mut().filter(|f| unseen.contains(&f.id)) { f.at = l } }
                }
            }
            if g.came && g.ids.is_empty() {
                if g.lost { g = Holders::default() } else {
                    let held = next_fight(climb.held + 1, home.floors);
                    self.tell(Tell::Toast(if held >= home.floors { "THE WAY TO THE ROOF IS OPEN".into() } else { format!("FLOOR {} IS YOURS. THE STAIRS LET GO.", climb.held + 1) }));
                    self.tell(Tell::Cue { cue: Cue::Good, at });
                    let pays = xz(at);
                    let foot = chunk.feet.iter().filter(|f| f.floor == climb.held).map(|f| (f.min + f.max) / 2.0).min_by(|a, b| xz(*a).distance(pays).total_cmp(&xz(*b).distance(pays)));
                    if foot.is_some() { let chance = self.rng.unit(); self.reward(at, 1, if held >= home.floors { Rare::spoils(chance, 1.0 + 0.05 * f32::from(home.floors)) } else { Rare::Good }) }
                    g = Holders::default();
                    self.climbs_to(c, Some(Climb { held, left: 0 }));
                    self.director.garrisons.insert(c, g);
                    continue;
                }
            }
            let left = g.ids.len() as u8;
            self.director.garrisons.insert(c, g);
            self.climbs_to(c, Some(Climb { held: climb.held, left }));
        }
    }

    /// Puts those who hold a floor into its rooms, out of sight, and says who they are.
    fn holds(&mut self, chunk: &Chunk, home: &Home, (low, high): (f32, f32), floor: u8, goal: Option<Vec3>, anywhere: bool) -> Vec<u32> {
        let rooms: Vec<Vec3> = chunk.lairs.iter().copied().filter(|l| l.cmpge(home.min).all() && l.cmple(home.max).all() && l.y > low && l.y < high).collect();
        let unseen: Vec<Vec3> = rooms.iter().copied().filter(|l| !self.everybody().any(|p| p.distance(*l) < ROOM) && !self.witnessed(*l)).collect();
        let spots = if unseen.is_empty() && anywhere { rooms } else { unseen };
        if spots.is_empty() { return Vec::new() }
        let many = (FEWEST + self.players() + usize::from(floor / FLOORS_A_HEAD)).min(MOST);
        let level = chunk.level + 1 + floor / FLOORS_A_LEVEL;
        let curfew = self.phase().curfew();
        let mut ids = Vec::new();
        for n in 0..many {
            let kind = (0..40).map(|_| who_walks(level, curfew, self.rng.unit())).find(|k| k.fits() && k.aloft() == 0.0).unwrap_or(Kind::Husk);
            let (a, spot) = (n as f32 * 2.4, spots[n % spots.len()]);
            let beside = spot + Vec3::new(a.cos(), 0.0, a.sin()) * if n < spots.len() { 0.0 } else { 0.9 };
            let spot = if self.places.blocked(beside + Vec3::Y * 0.1, 0.3, 1.0).is_some() { spot } else { beside };
            let twist = (n % TWISTED == TWISTED - 1).then(|| Twist::ALL[self.rng.below(Twist::ALL.len())]);
            let f = self.comes_in(kind, level, spot);
            *f = f.clone().twisted(twist);
            if goal.is_some() { (f.mood, f.mind.goal) = (Mood::Hunt, goal) }
            ids.push(f.id);
        }
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{Input, body::Life, world::chunk_of};

    #[test]
    fn a_tower_is_fought_for_a_few_times_and_always_under_the_roof() {
        for floors in 1..30 {
            let fights = (0..floors).filter(|f| is_fought_for(*f, floors)).count();
            assert!(fights >= 1 && fights <= usize::from(FIGHTS) && is_fought_for(floors - 1, floors), "{floors}: {fights}");
        }
    }

    /// Nobody gets to the top past those who hold it, by the stairs or by the elevator; and whoever beats them does.
    #[test]
    fn it_opens_floor_by_floor() {
        let mut g = Game::new(1, Life::new("TEST"));
        (g.clock, g.first_fell, g.met) = (200.0, true, u128::MAX);
        let d = g.places.world.downtown;
        let c = (-3..=3).flat_map(|x| (-3..=3).map(move |z| d + IVec2::new(x, z))).find(|c| tower(&g.places.chunk(*c)).is_some()).expect("a tower");
        let k = g.places.chunk(c);
        let (throne, home, tall) = tower(&k).expect("a tower");
        let first = k.lairs.iter().copied().filter(|l| l.cmpge(home.min).all() && l.cmple(home.max).all()).min_by(|a, b| a.y.total_cmp(&b.y)).expect("a room");
        g.move_to(first);
        g.holds_tower(c);
        assert!(g.places.shut_stairs(c).count() > 0 && g.places.lift_goes_to(c) == 0);
        let (mut was, mut fights, mut fell) = (g.places.climbs[&c].held, 0, 0);
        for n in 0..60 * 240 {
            g.hero.life.health = 1.0e4;
            g.step(&Input::default());
            let Some(now) = g.places.climbs.get(&c).copied() else { break };
            if n % 30 == 0 {
                let ids: Vec<u32> = g.director.garrisons.get(&c).map(|h| h.ids.clone()).unwrap_or_default();
                for f in g.foes.iter_mut().filter(|f| ids.contains(&f.id) && f.alive()) { f.fall(); fell += 1 }
            }
            if now.held == was { continue }
            fights += 1;
            assert!(now.held > was);
            assert_eq!(g.places.lift_goes_to(c), if now.held >= home.floors { u8::MAX } else { now.held - 1 });
            if now.held >= home.floors { break }
            was = now.held;
            // On to the next one, as one would walk.
            let low = home.min.y + tall * f32::from(was);
            if let Some(l) = k.lairs.iter().find(|l| l.y > low - 0.3 && l.y < low + tall - 0.4 && l.cmpge(home.min).all() && l.cmple(home.max).all()) { g.move_to(*l) }
        }
        assert!(fights >= 1 && fell >= fights * FEWEST, "{fights} fights, {fell} fell");
        assert_eq!(g.places.shut_stairs(c).count(), 0, "up to the roof");
        // And whoever sat there leaves more than others do.
        g.holds_tower(c);
        assert_eq!(g.tower_falls(throne), (home.floors / FLOORS_AN_EMBER).min(EMBERS_MOST));
        assert!(!g.places.climbs.contains_key(&chunk_of(throne)));
    }
}
