//! The floors of the endless vigil ([`crate::sim::vigil`]): a level is one place dug small
//! enough to fight all over, with its way on shut behind a gate; between two levels lies a
//! camp, laid by hand, with a fire's worth of light and people who sell things.

use super::{Dig, Hall, Hand, away, cells, hall, level as steps_to, roomy, seed, steps, v};
use crate::{
    data::{
        events::EVENTS,
        regions::{self, Layout, REGIONS},
        story::Who,
    },
    sim::{
        map::{AROUND, Floor, Prop, Snare, Tile, toward},
        save::Save,
    },
};
use glam::IVec2;
use oz_core::rng::Rng;

/// Cells along one side of the first level, how many levels it takes to grow by one, and the
/// most it grows by.
const SIDE: i32 = 36;
const GROWS: u16 = 3;
const GROWN: i32 = 8;
/// The fewest cells to walk on, and the fewest steps from one end to the other.
const LEAST_OPEN: usize = 190;
const LEAST_WAY: u16 = 22;
/// How often there is a spring on a level.
const SPRING: f32 = 0.3;
/// How often something odd stands in a camp.
const ODDITY: f32 = 0.5;

/// Those who trade and teach, beside the smith and the baker who are always there.
const CAMPERS: [Who; 5] = [Who::Merrin, Who::Odd, Who::Olla, Who::Sister, Who::Vale];
/// How many of them have come to a camp.
const CAME: usize = 3;

/// Which of the regions a level is like. The first is always the first; after that more and
/// more of them can come up, and never the same one twice in a row.
fn region_of(save: &Save, level: u16) -> usize {
    const FEW: usize = 2;
    const A_NEW_ONE_EVERY: usize = 2;
    let mut at = 0;
    for l in 2..=level {
        let known = (FEW + usize::from(l) / A_NEW_ONE_EVERY).min(REGIONS.len());
        let mut rng = Rng::new(seed(save, regions::vigil_floor(l)) ^ 0x71_61);
        // One of the others: a step round of at least one, and not all the way.
        at = (at % known + 1 + rng.below(known - 1)) % known;
    }
    at
}

/// Tries to build a floor of the vigil.
pub(super) fn attempt(save: &Save, number: u16, rng: Rng) -> Option<Floor> {
    let level = regions::vigil_level(number)?;
    if regions::is_camp(number) { Some(camp(save, number, level, rng)) } else { arena(save, number, level, rng) }
}

fn arena(save: &Save, number: u16, level: u16, rng: Rng) -> Option<Floor> {
    let region_at = region_of(save, level);
    let region = &REGIONS[region_at];
    let lords = regions::is_lords(number);
    let fill = if region.layout == Layout::Islands { Tile::Deep } else { Tile::Rock };
    let mut dig = Dig::new(SIDE + i32::from(level / GROWS).min(GROWN), rng, fill);
    dig.lay(region.layout);
    // Room beside it for the hall, or for the way on.
    dig.widen(if lords { 22 } else { 9 }, fill);
    let walk = cells(&dig, |t| matches!(t, Tile::Floor | Tile::Path));
    if walk.len() < LEAST_OPEN {
        return None;
    }
    // From one end of it to the other, as on the stair.
    let any = walk[dig.rng.below(walk.len())];
    let from = steps(&dig, any);
    let start = *walk.iter().filter(|c| roomy(&dig, **c)).max_by_key(|c| steps_to(&dig, &from, **c))?;
    let from = steps(&dig, start);
    let open: Vec<IVec2> = walk.into_iter().filter(|c| steps_to(&dig, &from, *c) != 0).collect();
    if open.len() < LEAST_OPEN || open.iter().map(|c| steps_to(&dig, &from, *c)).max()? < LEAST_WAY {
        return None;
    }

    let mut hand = Hand { taken: vec![start], props: Vec::new() };
    let mut foes = Vec::new();
    let mut lords_hall = None;
    if lords {
        // Nobody disturbs it until everything outside is dead.
        let Hall { middle, gate, back, half } = hall(&mut dig, &mut hand, &from, region_at, Tile::Gate, 2)?;
        lords_hall = Some((Floor::middle(middle), gate));
        hand.put(Prop::Down, middle + back * half, toward(-back.as_vec2()));
        foes.push((region.lord, Floor::middle(middle)));
    } else {
        let (room, gate) = dig.pocket(v(5, 5), Tile::Gate, &from, true)?;
        let back = away(gate, room.0 + 2);
        hand.put(Prop::Down, room.0 + 2 + back * 2, toward(-back.as_vec2()));
        // What they are fighting for, where it can be had once they are done.
        hand.put(Prop::Chest { rich: false }, room.0 + 2 + back.perp() * 2, toward(-back.perp().as_vec2()));
        hand.put(Prop::Lamp, room.0 + 2 - back.perp() * 2, 0.0);
    }

    let area = open.len();
    let some = |per: usize| (area / per).max(1);
    let springs = usize::from(dig.rng.chance(SPRING));
    let mut scatter = |many: usize, wall: bool, prop: &mut dyn FnMut(&mut Rng) -> Prop| {
        for _ in 0..many {
            let fits = |dig: &Dig, hand: &Hand, c: IVec2| {
                let walls = AROUND.iter().any(|a| matches!(dig.get(c + *a), Tile::Rock | Tile::House));
                roomy(dig, c) && (!wall || walls) && hand.taken.iter().all(|t| (*t - c).abs().max_element() > 1)
            };
            let Some(c) = (0..300).find_map(|_| {
                let c = open[dig.rng.below(open.len())];
                fits(&dig, &hand, c).then_some(c)
            }) else { continue };
            let yaw = AROUND.iter().find(|a| !dig.get(c + **a).opens()).map_or(0.0, |a| toward(-a.as_vec2()));
            let prop = prop(&mut dig.rng);
            hand.put(prop, c, yaw);
        }
    };
    // Light first: one has to see what is coming.
    scatter(some(38), true, &mut |_| Prop::Lamp);
    scatter(some(60), true, &mut |r| if r.chance(0.7) { Prop::Urn } else { Prop::Barrel });
    scatter(some(120), false, &mut |_| Prop::Bones);
    scatter(some(200), false, &mut |r| Prop::Snare(Snare::ALL[r.below(4)]));
    scatter(1, true, &mut |_| Prop::Chest { rich: false });
    scatter(springs, true, &mut |_| Prop::Spring);

    let look = AROUND.iter().max_by_key(|a| (1..9).take_while(|i| dig.get(start + **a * *i).walks()).count())?;
    Some(Floor {
        number, region: region_at, w: dig.w, h: dig.h, props: hand.props, foes, start: Floor::middle(start), start_yaw: toward(look.as_vec2()), hall: lords_hall, left: Vec::new(), tiles: dig.tiles,
    })
}

/// A room out of the way of everything, as the next level is built.
fn camp(save: &Save, number: u16, level: u16, rng: Rng) -> Floor {
    /// Cells of the whole, and the corner and size of the room in it: small enough that the
    /// light of its fires reaches everybody.
    const ALL: i32 = 17;
    const ROOM: (IVec2, IVec2) = (IVec2::new(4, 4), IVec2::new(9, 9));
    /// Which side they stand on, and how far down the room.
    const SPOTS: [(i32, i32); 6] = [(-1, 4), (1, 4), (-1, 2), (1, 2), (-1, 6), (1, 6)];
    /// Cells from the middle of the room to where they stand, and to the fires before them.
    const ASIDE: i32 = 3;
    const FIRES: i32 = 2;
    let mut dig = Dig::new(ALL, rng, Tile::Rock);
    dig.fill(ROOM, Tile::Floor);
    let last = ROOM.1 - 1;
    for corner in [v(0, 0), v(last.x, 0), v(0, last.y), last] {
        dig.set(ROOM.0 + corner, Tile::Rock);
    }
    let mut hand = Hand { taken: Vec::new(), props: Vec::new() };
    let middle = ROOM.0.x + last.x / 2;
    let (top, bottom) = (ROOM.0.y, ROOM.0.y + last.y);
    let north = v(0, -1).as_vec2();
    hand.put(Prop::Down, v(middle, top), toward(-north));
    hand.put(Prop::Spring, v(middle, top + last.y / 2), 0.0);
    for (x, y) in [(-FIRES, 3), (FIRES, 3), (-FIRES, 5), (FIRES, 5)] {
        hand.put(Prop::Brazier, v(middle + x, top + y), 0.0);
        // Somebody has lit these.
        if let Some(fire) = hand.props.last_mut() {
            fire.used = true;
        }
    }

    // Down both sides, each beside what they sell.
    let mut here = vec![Who::Bram, Who::Ness];
    let mut others = CAMPERS.to_vec();
    // The first camp has what one needs first; under a guardian all the places are taken.
    if level == 0 {
        here.extend([Who::Merrin, Who::Odd]);
        others.clear();
    }
    let came = if level > 0 && level.is_multiple_of(regions::VIGIL_LORDS) { SPOTS.len() - here.len() } else { CAME };
    while !others.is_empty() && here.len() < 2 + came {
        here.push(others.swap_remove(dig.rng.below(others.len())));
    }
    for (who, (side, down)) in here.iter().zip(SPOTS) {
        let at = v(middle + side * ASIDE, top + down);
        let inward = toward(v(-side, 0).as_vec2());
        hand.put(Prop::Person(*who), at, inward);
        hand.put(Prop::Stall, at + v(side, 0), inward);
        hand.put(if dig.rng.chance(0.5) { Prop::Lamp } else { Prop::Barrel }, at + v(side, 1), 0.0);
    }
    let start = v(middle, bottom - 1);
    if level > 0 {
        hand.put(Prop::Hand, start + v(2, 0), toward(v(-1, 0).as_vec2()));
        if dig.rng.chance(ODDITY) {
            hand.put(Prop::Event(dig.rng.below(EVENTS.len()) as u8), start + v(-2, 0), toward(v(1, 0).as_vec2()));
        }
    }
    Floor {
        number, region: region_of(save, level + 1), w: dig.w, h: dig.h, props: hand.props, foes: Vec::new(), start: Floor::middle(start), start_yaw: toward(north), hall: None, left: Vec::new(), tiles: dig.tiles,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::build::build;

    fn walkable(floor: &Floor) {
        let from = Floor::cell(floor.start);
        let all = floor.distances(from, Tile::opens);
        for p in &floor.props {
            let i = floor.index(Floor::cell(p.at)).unwrap();
            assert_ne!(all[i], u16::MAX, "{}: {:?} is walled in", floor.number, p.prop);
        }
        assert_eq!(floor.props.iter().filter(|p| p.prop == Prop::Down).count(), 1, "{} has one way on", floor.number);
        assert!(!floor.props.iter().any(|p| matches!(p.prop, Prop::Up | Prop::Portal)), "and none back");
    }

    #[test]
    fn every_level_can_be_fought_on_and_left_once_its_gate_is_up() {
        for run in 0..8 {
            let save = Save::new("A", 0, 0, 5).for_the_vigil(run * 7919);
            for level in (1..=32).chain([90, 400, u16::MAX]) {
                let floor = build(&save, regions::vigil_floor(level));
                walkable(&floor);
                let gate = floor.distances(Floor::cell(floor.start), |t| t.walks() || t == Tile::Door);
                let down = floor.props[floor.find(|p| p == Prop::Down).unwrap()].at;
                assert_eq!(gate[floor.index(Floor::cell(down)).unwrap()], u16::MAX, "level {level}: the way on is shut");
                assert!(gate.iter().filter(|s| **s != u16::MAX).count() >= LEAST_OPEN);
                assert_eq!(floor.hall.is_some(), regions::is_lords(floor.number));
                assert_eq!(floor.foes.len(), usize::from(floor.hall.is_some()), "only a guardian is there from the start");
            }
        }
    }

    #[test]
    fn every_camp_sells_and_leads_on() {
        for level in 0..40 {
            let save = Save::new("A", 0, 0, 5).for_the_vigil(3);
            let floor = build(&save, regions::vigil_floor(level) + 1);
            walkable(&floor);
            let open = floor.distances(Floor::cell(floor.start), Tile::walks);
            for p in &floor.props {
                assert_ne!(open[floor.index(Floor::cell(p.at)).unwrap()], u16::MAX, "nothing in a camp is shut away: {:?}", p.prop);
            }
            let sells = |who| floor.find(|p| p == Prop::Person(who)).is_some();
            assert!(sells(Who::Bram) && sells(Who::Ness));
            assert!(floor.foes.is_empty());
        }
    }

    #[test]
    fn no_two_levels_in_a_row_are_alike_and_no_two_runs() {
        let regions = |run| {
            let save = Save::new("A", 0, 0, 5).for_the_vigil(run);
            (1..60).map(|l| region_of(&save, l)).collect::<Vec<_>>()
        };
        let (a, b) = (regions(1), regions(2));
        assert_ne!(a, b);
        assert_eq!((a[0], b[0]), (0, 0));
        assert!(a.windows(2).all(|w| w[0] != w[1]));
        assert!((0..REGIONS.len()).all(|r| a.contains(&r)), "all of them come up in time: {a:?}");
    }
}
