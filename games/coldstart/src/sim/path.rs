//! Finding the way: through doors that can be broken, up stairs, round fences. In steps of one metre.

use super::places::{Places, STEP, What};
use glam::{IVec2, IVec3, Vec2, Vec3};
use std::{cmp::Reverse, collections::{BinaryHeap, HashMap}};

/// How many places are looked at before giving up, and how many when it is on another floor (m above or below).
const MOST: usize = 420;
const MOST_STAIRS: usize = 1500;
const FLOOR: f32 = 2.0;
/// Further off than this (m) it is a hill rather than a house.
const INDOORS: f32 = 18.0;
/// What going through a shut door is worth in metres, and each board on it.
const DOOR: f32 = 5.0;
const BOARD: f32 = 5.0;
/// And climbing in at a window rather than walking in at a door.
const WINDOW: f32 = 3.5;

/// How far to the side of a step (m) room is looked for where there is none ahead, and how near to it is there.
const ASIDE: [f32; 2] = [0.3, -0.3];
const THERE: f32 = 0.12;

/// A way there: places to go to one after another. A gate that is in the way is named with the
/// place in front of it.
#[derive(Clone, Debug, Default)]
pub struct Way {
    pub points: Vec<Vec3>,
    /// The gate, or what somebody built, that has to be broken to go on from the last point.
    pub through: Option<What>,
}

/// Looks for a way. One that does not get all the way ends where it came nearest.
pub fn find(places: &Places, from: Vec3, to: Vec3, wide: f32, tall: f32, breaks: bool) -> Way {
    find_far(places, from, to, wide, tall, breaks, looks_for(from, to))
}

/// How hard somebody looks for a way.
#[derive(Clone, Copy, Debug)]
pub struct Looks {
    /// At how many places at the most.
    pub most: usize,
    /// Whether windows are ways: they are for whoever comes in at them, and not for whoever only walks.
    pub windows: bool,
}

/// Metres to the side at which a narrow place is tried as well.
const SQUEEZES: f32 = 0.33;
/// Metres from the middle of a window within which somebody is in its frame, and how tall they are there.
const IN_THE_FRAME: f32 = 0.5;
const SMALL: f32 = 1.2;
/// How often within a metre somebody may sink onto a lower tread.
const TREADS: usize = 4;

/// The same with more patience: `most` places are looked at. Up a whole tower it takes thousands.
pub fn find_within(places: &Places, from: Vec3, to: Vec3, wide: f32, tall: f32, breaks: bool, most: usize) -> Way {
    find_far(places, from, to, wide, tall, breaks, Looks { most, windows: true })
}

/// The same, for whoever wants to know better and has the time, or does not climb.
pub fn find_far(places: &Places, from: Vec3, to: Vec3, wide: f32, tall: f32, breaks: bool, looks: Looks) -> Way {
    let mut search = Search::new(from, to, wide, tall, breaks, looks);
    search.go_on(places, &mut { usize::MAX });
    search.way()
}

/// How hard is looked for a way from one place to another that somebody walks who has no time to lose.
#[must_use]
pub fn looks_for(from: Vec3, to: Vec3) -> Looks {
    Looks { most: if (from.y - to.y).abs() > FLOOR && Vec2::new(from.x - to.x, from.z - to.z).length() < INDOORS { MOST_STAIRS } else { MOST }, windows: true }
}

/// The square of a metre a place is in, and its floor.
fn square(p: Vec3) -> IVec3 { IVec3::new(p.x.round() as i32, (p.y * 1.25).round() as i32, p.z.round() as i32) }

struct Seen {
    at: Vec3,
    cost: f32,
    from: Option<IVec3>,
    through: Option<What>,
}

/// A way that is being looked for: it can be looked for a little at a time, over several steps.
pub struct Search {
    to: Vec3,
    wide: f32,
    tall: f32,
    breaks: bool,
    looks: Looks,
    seen: HashMap<IVec3, Seen>,
    open: BinaryHeap<Reverse<(u32, [i32; 3])>>,
    best: (f32, IVec3),
    looked: usize,
    done: bool,
}

/// So many hard things to ask about are the work of looking at one place.
const WORK_OF_ONE: usize = 60;

impl Search {
    pub fn new(from: Vec3, to: Vec3, wide: f32, tall: f32, breaks: bool, looks: Looks) -> Self {
        let start = square(from);
        let mut new = Self {
            to, wide: wide.min(0.42), tall: tall.min(1.9), breaks, looks,
            seen: HashMap::from([(start, Seen { at: from, cost: 0.0, from: None, through: None })]),
            open: BinaryHeap::from([Reverse((0, start.to_array()))]),
            best: (0.0, start), looked: 0, done: false,
        };
        new.best.0 = new.guess(from);
        new
    }
    /// Where it leads to.
    #[must_use]
    pub fn to(&self) -> Vec3 { self.to }
    fn guess(&self, p: Vec3) -> f32 { (p - self.to).length() * 1.05 + (p.y - self.to.y).abs() * 1.5 }

    /// Looks at so many more places at the most, and takes them off `left`. True once there is nothing more to look for.
    pub fn go_on(&mut self, places: &Places, left: &mut usize) -> bool {
        let _part = oz_core::cost::part("    a way");
        while !self.done && *left > 0 {
            let before = super::places::ASKED.get();
            oz_core::cost::count("places looked at", 1);
            self.done = !self.look(places);
            // Where much stands about, as on the stairs of a tower, one place is as much work as many elsewhere.
            *left = left.saturating_sub(1 + (super::places::ASKED.get() - before) / WORK_OF_ONE);
        }
        self.done
    }

    /// Looks at the next place. False if that was the last.
    fn look(&mut self, places: &Places) -> bool {
        let (to, wide, tall, breaks, looks) = (self.to, self.wide, self.tall, self.breaks, self.looks);
        let key = square;
        let guess = |p: Vec3| (p - to).length() * 1.05 + (p.y - to.y).abs() * 1.5;
        let (seen, open, best) = (&mut self.seen, &mut self.open, &mut self.best);
        let Some(Reverse((_, k))) = open.pop() else { return false };
        let k = IVec3::from_array(k);
        let (at, cost) = { let s = &seen[&k]; (s.at, s.cost) };
        let left = guess(at);
        if left < best.0 {
            *best = (left, k);
        }
        if (at - to).length() < 1.3 {
            *best = (0.0, k);
            return false;
        }
        self.looked += 1;
        if self.looked > looks.most { return false }
        // Doors are seldom where the steps fall: from near one, straight to its middle and out behind it.
        let here = super::world::chunk_of(at);
        for (n, g) in places.made.get(&here).iter().flat_map(|k| k.gates.iter().enumerate()) {
            if !g.door && !looks.windows { continue }
            let foot = g.mid.y - g.half.y;
            let off = Vec2::new(at.x - g.mid.x, at.z - g.mid.z);
            if off.length() > 1.9 || at.y > foot + 0.5 || at.y < foot - if g.door { 0.5 } else { 1.4 } { continue }
            let n = n as u16;
            let s = places.shut(here, n);
            if s.shut() && !breaks { continue }
            let across = if g.half.x < g.half.z { Vec2::X } else { Vec2::Y };
            let side = if off.dot(across) < 0.0 { -1.0 } else { 1.0 };
            let place = |k: f32| { let q = Vec2::new(g.mid.x, g.mid.z) + across * k; Vec3::new(q.x, at.y, q.y) };
            // In the frame itself nobody stands upright, and both sides are the way out.
            if !g.door && off.dot(across).abs() < IN_THE_FRAME && off.dot(across.perp()).abs() < g.half.x.max(g.half.z) {
                for out in [place(0.8), place(-0.8)] {
                    let (got, _) = places.walk(at, Vec2::new(out.x - at.x, out.z - at.z), wide * 0.6, SMALL.min(tall), STEP);
                    if Vec2::new(got.x - out.x, got.z - out.z).length() > 0.3 { continue }
                    let floor = places.support(got + Vec3::Y * 0.1, wide * 0.6, STEP);
                    let out = Vec3::new(got.x, floor, got.z);
                    let (next, cost) = (key(out), cost + 1.0);
                    if next == k || at.y - floor > 3.2 || places.blocked(out + Vec3::Y * 0.05, wide * 0.6, tall - 0.3).is_some() || seen.get(&next).is_some_and(|o| o.cost <= cost) { continue }
                    seen.insert(next, Seen { at: out, cost, from: Some(k), through: None });
                    open.push(Reverse((((cost + guess(out)) * 100.0) as u32, next.to_array())));
                }
                continue;
            }
            let (before, mut past) = (place(side * 0.8), place(-side * 0.8));
            if places.blocked(before + Vec3::Y * STEP, wide * 0.6, tall - STEP).is_some() { continue }
            // One may be near it with a wall in between, as on a stair that goes up beside the door.
            let to_it = Vec2::new(before.x - at.x, before.z - at.z);
            let (got, _) = places.walk(at, to_it, wide * 0.6, tall, STEP);
            if Vec2::new(got.x - before.x, got.z - before.z).length() > 0.3 { continue }
            past.y = places.support(past + Vec3::Y * 0.5, wide * 0.6, STEP);
            if places.blocked(past + Vec3::Y * 0.05, wide * 0.6, tall - 0.3).is_some() { continue }
            let what = What::Gate(here, n);
            let cost = cost + off.length() + 1.6 + if g.door { 0.0 } else { WINDOW } + if s.shut() { DOOR + BOARD * f32::from(s.boards) } else { 0.0 };
            let next = key(past);
            if next != k && seen.get(&next).is_none_or(|o| cost < o.cost - 0.01) {
                // The place in front of it is on the way.
                let front = key(before);
                let via = if front == k || front == next { k } else {
                    let c = cost - 1.0;
                    if seen.get(&front).is_none_or(|o| c < o.cost) { seen.insert(front, Seen { at: before, cost: c, from: Some(k), through: None }); front } else if seen[&front].from == Some(next) { k } else { front }
                };
                seen.insert(next, Seen { at: past, cost, from: Some(via), through: s.shut().then_some(what) });
                open.push(Reverse((((cost + guess(past)) * 100.0) as u32, next.to_array())));
            }
        }
        for d in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            let want = Vec2::new((at.x + d.x).round(), (at.z + d.y).round());
            let by = want - Vec2::new(at.x, at.z);
            let (mut p, mut hit) = places.walk(at, by, wide, tall, STEP);
            // Down a stair feet sink with every tread, and the head comes clear of the floor above.
            for _ in 0..TREADS {
                let rest = want - Vec2::new(p.x, p.z);
                if hit.is_none() || rest.length() < 0.05 { break }
                let floor = places.support(p + Vec3::Y * 0.1, wide * 0.8, STEP);
                if p.y - floor < 0.05 || p.y - floor > STEP { break }
                p.y = floor;
                (p, hit) = places.walk(p, rest, wide, tall, STEP);
            }
            let mut more = 1.0;
            let mut through = None;
            let mut short = Vec2::new(p.x, p.z).distance(want) > 0.3;
            // Stairs and gaps are often no wider than somebody and a hand, and seldom lie on whole metres:
            // straight on from here, or a little to either side.
            if short && !matches!(hit, Some(What::Gate(..) | What::Placed(..))) {
                let side = Vec2::new(d.y.abs(), d.x.abs());
                let now = (Vec2::new(at.x, at.z) - want).dot(side);
                for aside in [now, SQUEEZES, -SQUEEZES] {
                    let to = want + side * aside;
                    let line = |p: Vec2| Vec3::new(p.x, at.y, p.y);
                    if !places.looks_free(line(to - d), line(to), wide) { continue }
                    let (lined, _) = places.walk(at, side * (aside - now), wide, tall, STEP);
                    let (q, _) = places.walk(lined, to - Vec2::new(lined.x, lined.z), wide, tall, STEP);
                    if Vec2::new(q.x, q.z).distance(to) < 0.05 { (p, short) = (q, false); more += (aside - now).abs(); break }
                }
            }
            if short {
                match hit {
                    Some(What::Gate(c, n)) if breaks && (looks.windows || places.made.get(&c).is_none_or(|k| k.gates[usize::from(n)].door)) => {
                        let s = places.shut(c, n);
                        more += DOOR + BOARD * f32::from(s.boards);
                        through = hit;
                        // On the other side of it.
                        p = Vec3::new(want.x + d.x * 0.5, at.y, want.y + d.y * 0.5);
                        if let Some(g) = places.made.get(&c).map(|k| k.gates[usize::from(n)]) {
                            // Windows are climbed through.
                            let side = d;
                            let past = g.mid + Vec3::new(side.x, 0.0, side.y) * 0.75;
                            p = Vec3::new(past.x, at.y, past.z);
                        }
                    }
                    Some(What::Placed(..)) if breaks => {
                        more += DOOR * 2.0;
                        through = hit;
                        p = Vec3::new(want.x + d.x, at.y, want.y + d.y);
                    }
                    // An open doorway seldom lies where the steps fall: a little to the side there may be room.
                    _ => {
                        let across = Vec2::new(d.y, d.x);
                        let beside = ASIDE.iter().find_map(|k| {
                            let (a, _) = places.walk(at, across * *k, wide, tall, STEP);
                            let to = want + across * *k;
                            let (b, _) = places.walk(a, to - Vec2::new(a.x, a.z), wide, tall, STEP);
                            (Vec2::new(b.x, b.z).distance(to) < THERE).then_some(b)
                        });
                        let Some(b) = beside else { continue };
                        p = b;
                    }
                }
            }
            let floor = places.support(p + Vec3::Y * 0.1, wide * 0.8, STEP);
            if p.y - floor > 3.2 {
                continue;
            }
            more += (p.y - floor).max(0.0);
            p.y = floor;
            if through.is_some() && places.blocked(p, wide * 0.7, tall).is_some_and(|b| Some(b) != through) {
                continue;
            }
            let next = key(p);
            let total = cost + more;
            if seen.get(&next).is_none_or(|s| total < s.cost - 0.01) {
                seen.insert(next, Seen { at: p, cost: total, from: Some(k), through });
                open.push(Reverse((((total + guess(p)) * 100.0) as u32, next.to_array())));
            }
        }
        true
    }

    /// The way as far as it is known.
    #[must_use]
    pub fn way(&self) -> Way {
        let mut way = Way::default();
        let mut k = self.best.1;
        let mut steps = 0;
        while let Some(s) = self.seen.get(&k) {
            if s.through.is_some() {
                // Everything after it waits until it is open.
                way.points.clear();
                way.through = s.through;
            } else {
                way.points.push(s.at);
            }
            let Some(from) = s.from else { break };
            k = from;
            steps += 1;
            if steps > self.looks.most {
                break;
            }
        }
        way.points.reverse();
        way
    }
}

/// The middle of a gate's chunk and number, for those who walk to it.
pub fn gate_at(places: &Places, c: IVec2, n: u16) -> Option<Vec3> {
    places.made.get(&c).and_then(|k| k.gates.get(usize::from(n))).map(|g| g.mid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_is_found_into_a_house_and_up() {
        let mut places = Places::new(3);
        let c = places.world.downtown;
        let mut found = 0;
        let mut tried = 0;
        for d in [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
            let chunk = places.chunk(c + d);
            for (n, g) in chunk.gates.iter().enumerate().filter(|(_, g)| g.door && g.out != Vec3::ZERO) {
                places.changed.entry(c + d).or_default().gates.insert(n as u16, super::super::places::Shut { open: false, broken: false, boards: 0, health: 100.0 });
                tried += 1;
                let out = g.mid + g.out * 2.5 - Vec3::Y * g.half.y;
                let within = g.mid - g.out * 2.0 - Vec3::Y * g.half.y;
                let way = find(&places, out, within, 0.36, 1.8, true);
                found += usize::from(way.through == Some(What::Gate(c + d, n as u16)));
            }
        }
        assert!(tried > 3 && found * 4 >= tried * 3, "{found} of {tried}");
    }

    /// Looks it takes at most up two floors, or up all of a tower.
    const UP_A_TOWER: usize = 14_000;

    /// The middles of the rooms on the highest floor of the tower that is nearest to the middle of the city there: feet get up
    /// from them to the roof and down to the street, over stairs that begin and end between whole metres.
    fn rooms_high_up(seed: u64) -> (Places, Vec3, Vec<Vec3>, Vec3) {
        let mut places = Places::new(seed);
        let d = places.world.downtown;
        let mut near: Vec<IVec2> = (-2..=2).flat_map(|x| (-2..=2).map(move |z| IVec2::new(x, z))).collect();
        near.sort_by_key(|o| o.length_squared());
        for c in near.into_iter().map(|o| d + o) {
            let chunk = places.chunk(c);
            let Some(up) = chunk.throne else { continue };
            for n in 0..chunk.gates.len() { places.changed.entry(c).or_default().gates.insert(n as u16, super::super::places::Shut { open: true, broken: true, boards: 0, health: 0.0 }); }
            let Some(g) = chunk.gates.iter().filter(|g| g.door && g.out != Vec3::ZERO).min_by(|a, b| a.mid.distance(up).total_cmp(&b.mid.distance(up))) else { continue };
            let top = chunk.lairs.iter().filter(|l| l.y < up.y - 1.0 && chunk.home(**l + Vec3::Y).is_some_and(|h| h.1.tower)).map(|l| l.y).fold(0.0, f32::max);
            let rooms: Vec<Vec3> = chunk.lairs.iter().filter(|l| (l.y - top).abs() < 0.5).filter_map(|l| places.free_near(*l, 0.3, 1.78, 1.5)).collect();
            if !rooms.is_empty() { return (places, up, rooms, g.mid + g.out - Vec3::Y * g.half.y) }
        }
        panic!("no tower");
    }

    #[test]
    fn stairs_that_lie_between_whole_metres_are_found() {
        for seed in [1, 2, 3] {
            let (places, up, rooms, _) = rooms_high_up(seed);
            for from in rooms {
                let way = find_within(&places, from, up, 0.3, 1.78, true, UP_A_TOWER);
                let ends = way.points.last().copied().unwrap_or(from);
                assert!(way.through.is_some() || ends.distance(up) < 2.6, "world {seed}: from {from} it ends at {ends}, and not at {up}");
            }
        }
    }

    #[test]
    fn the_way_down_a_low_stair_is_found() {
        // A head met the floor above for as long as the feet did not sink, and nobody came down again.
        for seed in [1, 2, 3] {
            let (places, _, rooms, out) = rooms_high_up(seed);
            let from = rooms[0];
            let way = find_within(&places, from, out, 0.3, 1.78, true, UP_A_TOWER * 4);
            let ends = way.points.last().copied().unwrap_or(from);
            assert!(ends.distance(out) < 1.4, "world {seed}: from {from} it ends at {ends}, and not at {out}");
        }
    }

    #[test]
    fn whoever_sits_in_a_window_gets_out_of_it() {
        // Bent down in the frame there was no way to either side, and they sat there for days.
        let mut places = Places::new(3);
        let home = Vec3::new(32.0, 0.0, 32.0);
        for x in -1..=1 { for z in -1..=1 { places.chunk(super::super::world::chunk_of(home) + glam::IVec2::new(x, z)); } }
        // (Only where the pane is gone: nobody sits in a whole one.)
        let frames: Vec<_> = places.made.values().flat_map(|k| k.gates.iter().enumerate().filter(|(n, _)| !places.shut(k.at, *n as u16).shut()).map(|g| g.1)).filter(|g| !g.door && g.mid.y < 2.5).map(|g| g.mid - Vec3::Y * (g.half.y - 0.01)).collect();
        let out = frames.iter().filter(|f| find(&places, **f, **f + Vec3::new(9.0, -1.0, 9.0), 0.3, 1.78, true).points.len() > 1).count();
        assert!(frames.len() > 20 && out * 100 > frames.len() * 95, "{out} of {}", frames.len());
    }

    #[test]
    fn a_door_behind_a_wall_is_not_gone_to() {
        // On this stair the way led to a door on the other side of its wall, and whoever was upstairs stayed there.
        let mut places = Places::new(1);
        let from = Vec3::new(369.0, 3.34, -1710.0);
        places.chunk(super::super::world::chunk_of(from));
        let way = find_within(&places, from, Vec3::new(390.0, 0.0, -1710.0), 0.3, 1.78, true, UP_A_TOWER);
        let ends = way.points.last().copied().unwrap_or(from);
        if let Some(What::Gate(c, n)) = way.through {
            let g = gate_at(&places, c, n).expect("it is there");
            let eye = ends + Vec3::Y * 1.6;
            assert!(places.sees(eye, eye + (g - eye) * 0.85), "it ends at {ends}, before {g}");
        }
    }

    /// How many towers have a way from the street to the roof, and how long it takes to find.
    #[test]
    #[ignore = "a survey"]
    fn there_is_a_way_up_every_tower() {
        let (mut all, mut found, mut looks) = (0, 0, std::time::Duration::ZERO);
        for seed in 1..4_u64 {
            let mut places = Places::new(seed);
            let d = places.world.downtown;
            for (x, z) in (-3..=3).flat_map(|x| (-3..=3).map(move |z| (x, z))) {
                let c = d + IVec2::new(x, z);
                let chunk = places.chunk(c);
                let Some(up) = chunk.throne else { continue };
                let Some(g) = chunk.gates.iter().filter(|g| g.door && g.out != Vec3::ZERO).min_by(|a, b| a.mid.distance(up).total_cmp(&b.mid.distance(up))) else { continue };
                for n in 0..chunk.gates.len() { places.changed.entry(c).or_default().gates.insert(n as u16, super::super::places::Shut { open: true, broken: true, boards: 0, health: 0.0 }); }
                let from = g.mid + g.out - Vec3::Y * g.half.y;
                let t = std::time::Instant::now();
                let way = find_within(&places, from, up, 0.3, 1.78, true, 60_000);
                looks += t.elapsed();
                all += 1;
                let ends = way.points.last().copied().unwrap_or(from);
                if ends.distance(up) < 2.6 { found += 1 } else { println!("seed {seed} {c}: from {from} to {up} it ends at {ends}") }
            }
        }
        println!("{found} of {all} towers, {looks:?}");
        assert_eq!(found, all);
    }
}
