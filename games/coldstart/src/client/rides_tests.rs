//! Tests of everybody in or on something, on the very shapes that are drawn: the parts of bodies as they are
//! posed against the parts of cars as they stand, at every moment. Numbers beside the picture cannot say
//! whether a knee is in a door; only the knee and the door can.

use super::{ride::{self, GUN_SIZE, Held, How, Rides, pose}, vehicles::{self, Bit, Stands, put, seats}};
use crate::{
    data::{bodies::{self, Body, SOLE, man::*}, cabins::{Board, Space, Way}, rig::{self, Limb}},
    sim::chunk::CarKind,
};
use bevy::math::{Quat, Vec2, Vec3};
use oz_core::{flush, inside::depth, model::{Paint, Part}};
use std::collections::BTreeMap;

/// Metres one thing may be in another before it is seen: something hard, a cushion that gives, and somebody
/// one sits close to.
const HARD: f32 = 0.021;
const SOFT: f32 = 0.05;
const CLOSE: f32 = 0.025;
/// How many moments of getting in are looked at.
const MOMENTS: usize = 72;
/// Every hat there is.
const HATS: u32 = 7;

fn body(look: u32) -> Body { ride::seated(&bodies::person((look % 8) as u8, look)) }

/// Every part of somebody where it is drawn, and which limb it is of.
fn limbs(b: &Body, r: &Rides) -> Vec<(usize, Part)> {
    let placed = b.place(&r.stance);
    let mut all = Vec::new();
    for (n, (l, (at, q))) in b.limbs.iter().zip(&placed).enumerate() {
        all.extend(l.model.parts.iter().map(|p| (n, Part { pos: r.at + r.turn * (*at + *q * (p.pos * b.size)), rot: r.turn * *q * p.rot, size: p.size * b.size, ..*p })));
    }
    all
}

/// What was made once.
static MADE: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<(CarKind, Bit), Vec<Part>>>> = std::sync::LazyLock::new(std::sync::Mutex::default);

/// Every part of a car where it is drawn, what it is of, and how much of a limb it takes.
fn car(kind: CarKind, s: &Stands) -> Vec<(String, Bit, Part, f32)> {
    let mut all = Vec::new();
    for bit in Bit::all(kind) {
        let (at, q) = bit.at(kind, s);
        let mut made = MADE.lock().unwrap();
        let model = made.entry((kind, bit)).or_insert_with(|| bit.model(kind, Paint::Teal, false).parts);
        // What is soft comes after what is not.
        let soft = if bit == Bit::Body { model.len() - seats(kind).parts.len() } else { usize::MAX };
        all.extend(put(model, at, q).enumerate().map(|(n, p)| if n >= soft { ("a seat".into(), bit, p, SOFT) } else if bit == Bit::Body { (format!("part {n} of the body"), bit, p, HARD) } else { (format!("{bit:?}"), bit, p, HARD) }));
    }
    all
}

const NAMES: [&str; 13] = ["hips", "chest", "head", "left arm", "left forearm", "right arm", "right forearm", "left leg", "left shin", "right leg", "right shin", "left foot", "right foot"];

/// What of somebody is in what. A hand is meant to be round what it holds, and a foot on what it treads on.
#[derive(Default)]
struct Found(BTreeMap<String, (f32, String)>);
impl Found {
    fn note(&mut self, what: String, deep: f32, when: impl FnOnce() -> String) {
        if self.0.get(&what).is_none_or(|w| w.0 < deep) { self.0.insert(what, (deep, when())); }
    }
    fn body(&mut self, who: &str, l: &[(usize, Part)], car: &[(String, Bit, Part, f32)], holds: Option<u8>, when: &dyn Fn() -> String) {
        for (n, p) in l {
            let hand = matches!(*n, FORE_L | FORE_R);
            for (name, bit, q, gives) in car {
                if hand && (*bit == Bit::Helm || matches!(bit, Bit::Door(d) if Some(*d) == holds)) || matches!(bit, Bit::Pedal(_)) && matches!(*n, FOOT_L | FOOT_R) { continue }
                let deep = depth(p, q);
                if deep > *gives { self.note(format!("{who}: {} in {name}, {:?} at {:.2}", NAMES[*n], q.paint, q.pos), deep, when) }
            }
        }
    }
    fn two(&mut self, who: &str, a: &[(usize, Part)], b: &[(usize, Part)], when: &dyn Fn() -> String) {
        for (n, p) in a { for (m, q) in b {
            // Hands round somebody's belly are on it.
            if matches!(*n, FORE_L | FORE_R) && matches!(*m, HIPS | CHEST) || matches!(*m, FORE_L | FORE_R) && matches!(*n, HIPS | CHEST) { continue }
            let deep = depth(p, q);
            if deep > CLOSE { self.note(format!("{who}: {} in the other's {}", NAMES[*n], NAMES[*m]), deep, when) }
        } }
    }
    #[track_caller]
    fn none(self) {
        let mut all: Vec<_> = self.0.into_iter().collect();
        all.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        assert!(all.is_empty(), "{} go through each other:\n{}", all.len(), all.iter().take(40).map(|(w, (d, t))| format!("  {:.1} cm {w} ({t})\n", d * 100.0)).collect::<String>());
    }
}

fn all_seats(kind: CarKind) -> std::ops::Range<u8> { 0..kind.cabin().places.len() as u8 }
fn ahead(kind: CarKind, seat: u8) -> Vec2 { Vec2::new(kind.place(seat).faces, 0.0) }
fn hand(b: &Body, r: &Rides, n: usize) -> Vec3 { r.at + r.turn * rig::end(b, &r.stance, Limb::HANDS[n]).0 }
fn sole(b: &Body, r: &Rides, n: usize) -> Vec3 { let (at, q) = b.at(&r.stance, [FOOT_L, FOOT_R][n]); r.at + r.turn * (at + q * Vec3::NEG_Y * SOLE * b.size) }

/// Everything a drive does to those in a car: the wheel all the way round, both pedals, and being thrown about.
fn drives() -> Vec<How> {
    let mut all = Vec::new();
    for steer in [-1.0, -0.6, -0.3, 0.0, 0.3, 0.6, 1.0] { all.push(How { steer, gas: steer.abs(), sway: Vec2::new(0.0, steer * 0.12), ..How::default() }) }
    for (gas, brake, on, aside) in [(1.0, 0.0, -0.05, 0.0), (0.0, 1.0, 0.12, 0.0), (0.0, 1.0, 0.12, -0.12), (1.0, 0.0, -0.05, 0.12)] { all.push(How { gas, brake, sway: Vec2::new(on, aside), ..How::default() }) }
    all
}

#[test]
fn nobody_who_sits_is_in_anything() {
    let mut found = Found::default();
    for kind in CarKind::ALL {
        for how in drives() {
            let car = car(kind, &Stands { how, ..Stands::default() });
            for look in 0..HATS {
                let all: Vec<_> = all_seats(kind).map(|s| { let b = body(look + u32::from(s)); limbs(&b, &pose(&b, kind, s, &How { look: ahead(kind, s), ..how })) }).collect();
                for (seat, l) in all.iter().enumerate() {
                    let when = || format!("hat {look}, steering {}, thrown {}", how.steer, how.sway);
                    found.body(&format!("{kind:?} seat {seat}"), l, &car, None, &when);
                    for (o, m) in all.iter().enumerate().skip(seat + 1) { found.two(&format!("{kind:?} seats {seat} and {o}"), l, m, &when) }
                }
            }
        }
    }
    found.none();
}

/// Heads turn, and what is on them with them.
#[test]
fn one_can_look_round() {
    let mut found = Found::default();
    for kind in CarKind::ALL {
        let car = car(kind, &Stands::default());
        for seat in all_seats(kind) {
            for look in 0..HATS { for turn in -4..=4 { for up in [-0.9, -0.3, 0.3, 0.9] {
                let b = body(look);
                let r = pose(&b, kind, seat, &How { look: ahead(kind, seat) + Vec2::new(turn as f32 * 0.4, up), ..How::default() });
                let head: Vec<_> = limbs(&b, &r).into_iter().filter(|l| l.0 == HEAD).collect();
                found.body(&format!("{kind:?} seat {seat}"), &head, &car, None, &|| format!("hat {look} turned {turn} up {up}"));
            } } }
        }
    }
    found.none();
}

/// From standing beside it to sitting, by every door, with everybody else in: nothing goes through anything.
#[test]
fn nobody_goes_through_anything_getting_in_or_out() {
    let mut found = Found::default();
    for kind in CarKind::ALL {
        for door in all_seats(kind) {
            for side in if kind == CarKind::Bike { &[-1.0_f32, 1.0][..] } else { &[1.0][..] } {
                let spot = kind.stands(door, *side);
                let sits: Vec<_> = all_seats(kind).filter(|s| *s != door).map(|s| { let b = body(u32::from(s)); limbs(&b, &pose(&b, kind, s, &How { look: ahead(kind, s), ..How::default() })) }).collect();
                // One takes a hat with a brim off as little as any other.
                for look in [0, 2, 4, 5] {
                    let b = body(look);
                    for m in 0..=MOMENTS {
                        let board = Board { k: m as f32 / MOMENTS as f32, ..Board::into(kind, door, spot, -spot.x.signum() * -1.57) };
                        let mut s = Stands::default();
                        if let Some(d) = s.doors.get_mut(usize::from(door)) { *d = board.opens(kind, door) }
                        let l = limbs(&b, &pose(&b, kind, door, &How { look: ahead(kind, door), board: Some(board), ..How::default() }));
                        let when = || format!("hat {look}, from {side}, {:.2} of the way", board.k);
                        let who = format!("{kind:?} into {door}");
                        found.body(&who, &l, &car(kind, &s), Some(door), &when);
                        for o in &sits { found.two(&who, &l, o, &when) }
                        // Nor through the road.
                        for (n, p) in &l {
                            let low = p.pos.y - (p.rot.inverse() * Vec3::Y).abs().dot(p.size) / 2.0;
                            if low < -HARD { found.note(format!("{who}: {} in the road", NAMES[*n]), -low, when) }
                        }
                    }
                }
            }
        }
    }
    found.none();
}

#[test]
fn hands_stay_on_the_wheel_all_the_way_round() {
    for kind in CarKind::ALL {
        let b = body(1);
        let mut before: Option<[Vec3; 2]> = None;
        for n in -100..=100 {
            let steer = n as f32 / 100.0;
            for how in [How { steer, ..How::default() }, How { steer, sway: Vec2::new(0.12, 0.12 * steer), ..How::default() }] {
                let r = pose(&b, kind, 0, &how);
                let hands = [0, 1].map(|i| hand(&b, &r, i));
                for (i, s) in [-1.0, 1.0].into_iter().enumerate() {
                    let off = hands[i].distance(vehicles::grip(kind, s, steer));
                    assert!(off < 0.02, "{kind:?}, steering {steer}: hand {i} is {off} m off the grip");
                    // Of the wheel that is drawn, not only of where it is said to be.
                    let (at, q) = Bit::Helm.at(kind, &Stands { how, ..Stands::default() });
                    let near = put(&Bit::Helm.model(kind, Paint::Teal, false).parts, at, q).map(|p| { let o = p.rot.inverse() * (hands[i] - p.pos); (o.abs() - p.size / 2.0).max(Vec3::ZERO).length() }).fold(f32::MAX, f32::min);
                    assert!(near < 0.045, "{kind:?}, steering {steer}: hand {i} holds air, {near} m from the wheel");
                }
                assert!(hands[0].distance(hands[1]) > 0.12, "{kind:?}, steering {steer}: one hand is in the other");
                if let Some(o) = before.filter(|_| how.sway == Vec2::ZERO) { for i in 0..2 { assert!(o[i].distance(hands[i]) < 0.02, "{kind:?}: hand {i} jumps at {steer}") } }
                if how.sway == Vec2::ZERO { before = Some(hands) }
            }
        }
    }
}

#[test]
fn feet_are_on_the_floor_and_hips_on_the_cushion() {
    for kind in CarKind::ALL { for seat in all_seats(kind) { for how in drives() {
        let (b, p) = (body(1), kind.place(seat));
        let r = pose(&b, kind, seat, &How { look: ahead(kind, seat), ..how });
        let model = seats(kind);
        for n in 0..2 {
            let at = sole(&b, &r, n);
            // What there is under it: floor, dash, peg, pedal.
            let solid = car(kind, &Stands { how, ..Stands::default() });
            let near = solid.iter().map(|(_, _, p, _)| { let o = p.rot.inverse() * (at - p.pos); (o.abs() - p.size / 2.0).max(Vec3::ZERO).length() }).fold(f32::MAX, f32::min);
            assert!(near < 0.06, "{kind:?} seat {seat}: foot {n} hangs {near} m from anything, at {at}");
        }
        let hips: Vec<_> = limbs(&b, &r).into_iter().filter(|l| l.0 == HIPS).map(|l| l.1).collect();
        let deep = hips.iter().flat_map(|h| model.parts.iter().map(move |s| depth(h, s))).fold(f32::MIN, f32::max);
        assert!((-0.02..SOFT).contains(&deep), "{kind:?} seat {seat}: hips are {deep} m in the cushion, at {}", p.hips);
    } } }
}

/// A door is pulled by its handle: there is no moment at which it swings by itself.
#[test]
fn a_door_opens_with_a_hand_on_it() {
    for kind in CarKind::ALL { for (n, d) in kind.doors().iter().enumerate().filter(|d| d.1.inside) {
        let (b, door) = (body(1), n as u8);
        let spot = kind.stands(door, d.mid.x);
        let (mut held, mut wide) = (0, 0.0_f32);
        for m in 0..=MOMENTS * 2 {
            let board = Board { k: m as f32 / (MOMENTS * 2) as f32, ..Board::into(kind, door, spot, 1.57 * d.mid.x.signum()) };
            let open = board.opens(kind, door);
            wide = wide.max(open);
            if !(0.02..0.35).contains(&open) || board.k > 0.5 { continue }
            let (by, q) = d.hinge.opened(open);
            let at = q * vehicles::handles(kind, d)[0] + by;
            let r = pose(&b, kind, door, &How { look: ahead(kind, door), board: Some(board), ..How::default() });
            let off = hand(&b, &r, 0).distance(at).min(hand(&b, &r, 1).distance(at));
            assert!(off < 0.03, "{kind:?} door {n}, {open} open: no hand is nearer to its handle than {off} m");
            held += 1;
        }
        assert!(held > 3 && wide > 0.99, "{kind:?} door {n}: held {held}, {wide} open");
    } }
}

/// Nothing pops: from one picture to the next no limb goes farther than a quick hand does.
#[test]
fn everything_moves_evenly() {
    const DT: f32 = 1.0 / 60.0;
    const QUICKEST: f32 = 10.5;
    let mut fast: BTreeMap<String, (f32, f32)> = BTreeMap::new();
    for kind in CarKind::ALL { for seat in all_seats(kind) { for door in all_seats(kind).filter(|d| *d == seat || kind.beside(seat).any(|b| b == *d) && kind != CarKind::Bike) {
        let b = body(1);
        let spot = kind.stands(door, 1.0);
        let mut way: Vec<Board> = Vec::new();
        let mut board = Board { way: if door == seat { Way::Door(door) } else { Way::Across(door) }, ..Board::into(kind, seat, spot, 0.4) };
        way.push(board);
        while !board.goes(kind, DT) { way.push(board); assert!(way.len() < 400, "{kind:?} {seat}: it never ends") }
        let mut before: Option<Vec<Vec3>> = None;
        // One picture more: when they sit.
        for board in way.iter().map(|b| Some(*b)).chain([None]) {
            let r = pose(&b, kind, seat, &How { look: ahead(kind, seat), board, ..How::default() });
            let now: Vec<Vec3> = b.place(&r.stance).iter().map(|(at, _)| r.at + r.turn * *at).chain([hand(&b, &r, 0), hand(&b, &r, 1), sole(&b, &r, 0), sole(&b, &r, 1)]).collect();
            if let Some(o) = before { for (n, (a, c)) in o.iter().zip(&now).enumerate() {
                let (quick, k) = (a.distance(*c) / DT, board.map_or(1.0, |b| b.k));
                if quick > QUICKEST { let e = fast.entry(format!("{kind:?} {door} to {seat}: {}", NAMES.get(n).unwrap_or(&"a hand or foot"))).or_default(); if quick > e.0 { *e = (quick, k) } }
            } }
            before = Some(now);
        }
        let long = way.len() as f32 * DT;
        assert!((0.45..1.9).contains(&long), "{kind:?} {door} to {seat} takes {long} s");
    } } }
    assert!(fast.is_empty(), "{} limbs are thrown about, in m/s and when: {fast:.1?}", fast.len());
}

/// What is pointed at from beside it is the door of that very seat: its box is where the door is drawn.
#[test]
fn the_door_one_sees_is_the_door_one_gets() {
    for kind in CarKind::ALL { for (n, d) in kind.doors().iter().enumerate() {
        assert_eq!(usize::from(d.seat), n, "{kind:?}");
        let eye = kind.stands(n as u8, d.mid.x) + Vec3::Y * 1.68;
        let hits = |mid: Vec3, half: Vec3, to: Vec3| { let way = to - eye; let (a, b) = ((mid - half - eye) / way, (mid + half - eye) / way); let (near, far) = (a.min(b).max_element(), a.max(b).min_element()); (near <= far && far > 0.0).then_some(near) };
        let first = kind.doors().iter().filter_map(|o| Some((o.seat, hits(o.mid, o.half, d.mid)?))).min_by(|a, b| a.1.total_cmp(&b.1));
        assert_eq!(first.map(|f| f.0), Some(d.seat), "{kind:?}: whoever stands at door {n} and looks at it points at another");
        if let Some(m) = vehicles::door(kind, n as u8, Paint::Teal, false) {
            for p in m.parts.iter().flat_map(oz_core::model::part_points) {
                // A mirror stands out from it.
                let out = ((p - d.mid).abs() - d.half).max_element();
                assert!(out < 0.2, "{kind:?} door {n}: {p} is drawn {out} m out of its box");
            }
        }
    } }
}

/// Who may shoot does it with both hands on the gun, out of the window and not into their friends.
#[test]
fn a_gun_is_held_with_both_hands_and_into_nobody() {
    let held = GUN;
    let (mut found, mut bad) = (Found::default(), Vec::new());
    for kind in CarKind::ALL { for seat in all_seats(kind).skip(1) {
        let (least, most) = kind.field(seat);
        let (b, solid) = (body(1), car(kind, &Stands::default()));
        let others: Vec<_> = all_seats(kind).filter(|s| *s != seat).map(|s| { let b = body(u32::from(s)); limbs(&b, &pose(&b, kind, s, &How { look: ahead(kind, s), ..How::default() })) }).collect();
        for n in (0..=12).filter(|n| kind.may_hold(seat, least + (most - least) * *n as f32 / 12.0)) { for up in [-0.3, 0.0, 0.3] { for raise in [0.0, 1.0] {
            let look = Vec2::new(least + (most - least) * n as f32 / 12.0, up);
            let r = pose(&b, kind, seat, &How { look, raise, held: Some(held), ..How::default() });
            let Some((at, q)) = r.gun else { assert!(kind.place(seat).space == Space::Saddle && raise == 0.0); continue };
            let off = [hand(&b, &r, 0).distance(at + q * r.fore * GUN_SIZE), hand(&b, &r, 1).distance(at + q * held.grip * GUN_SIZE)];
            if off[0].max(off[1]) > 0.02 { bad.push(format!("{kind:?} seat {seat}, looking {look:.2}, up {raise}: hands are {off:.2?} m off the gun")) }
            if raise == 1.0 && kind.place(seat).space != Space::Saddle {
                // The sights are before the eye, and look where it looks.
                let sight = at + q * held.rear * GUN_SIZE;
                let behind = (sight - r.eyes).normalize().dot(q * Vec3::NEG_Z);
                if behind < 0.99 { bad.push(format!("{kind:?} seat {seat}, looking {look:.2}: the eye is not behind the sights, {behind:.3}")) }
            }
            // The barrel, thinner than it is.
            let barrel = [(HANDS_ARE, Part { shape: oz_core::model::Shape::Cube, pos: at + q * Vec3::Z * -0.34, rot: q, size: Vec3::new(0.03, 0.05, 0.62), ..seats(kind).parts[0] })];
            // Nor into the car they sit in.
            found.body(&format!("{kind:?} seat {seat}, a gun"), &barrel, &solid, None, &|| format!("looking {look:.2}, up {raise}"));
            let own: Vec<_> = limbs(&b, &r).into_iter().filter(|(n, _)| matches!(*n, HEAD | CHEST | LEG_L | LEG_R)).collect();
            found.two(&format!("{kind:?} seat {seat}, a gun in its own"), &barrel, &own, &|| format!("looking {look:.2}, up {raise}"));
            for o in &others { found.two(&format!("{kind:?} seat {seat}, a gun"), &barrel, o, &|| format!("looking {look:.2}, up {raise}")) }
        } } }
    } }
    assert!(bad.is_empty(), "{} times:\n{}", bad.len(), bad.join("\n"));
    found.none();
}
/// A gun as long as most.
const GUN: Held = Held { rear: Vec3::new(0.0, 0.09, 0.02), sees: Vec3::NEG_Z, grip: Vec3::new(0.0, -0.10, 0.03), fore: Vec3::new(0.0, -0.04, -0.36), near: Vec3::new(0.0, -0.04, -0.10) };
/// A limb that is not left out: what a gun counts as.
const HANDS_ARE: usize = HIPS;

/// The road is to be seen from behind every wheel, and by whoever sits beside.
#[test]
fn the_road_is_seen_from_every_seat_in_front() {
    for kind in CarKind::ALL { for seat in 0..2 {
        let b = body(1);
        let r = pose(&b, kind, seat, &How::default());
        let car = car(kind, &Stands::default());
        // Ahead, from a little up to as far down as the road fourteen metres off, nothing is in the way.
        for down in 0..=8 { for aside in [-0.02, 0.0, 0.02] {
            let way = Vec3::new(aside, 0.05 - (0.05 + r.eyes.y / 14.0) * down as f32 / 8.0, -1.0).normalize();
            for (name, _, p, _) in &car {
                let back = p.rot.inverse();
                let (o, d, half) = (back * (r.eyes - p.pos), back * way, p.size / 2.0);
                let (x, y) = ((-half - o) / d, (half - o) / d);
                let (near, far) = (x.min(y).max_element(), x.max(y).min_element());
                assert!(near > far || far < 0.0, "{kind:?} seat {seat}: {name}, {:?} at {} is before the road, {down}", p.paint, p.pos);
            }
        } }
        // Who drives sees their own hands on what they steer with, and whoever has a gun sees that, under the road.
        // As a flat picture has it, that looks straight ahead.
        let below = |p: Vec3| (r.eyes.y - p.y).atan2(r.eyes.z - p.z);
        if seat == 0 { for steer in [-0.35, 0.0, 0.35] {
            let r = pose(&b, kind, 0, &How { steer, ..How::default() });
            for n in 0..2 { let palm = below(hand(&b, &r, n)); assert!(palm < SEES_DOWN && palm > ROAD_ENDS, "{kind:?}: hand {n} is {palm} under the horizon, seen from {}, at {}", r.eyes, hand(&b, &r, n)) }
        } }
    } }
    for kind in CarKind::ALL { for seat in all_seats(kind).skip(1) {
        if kind == CarKind::Bike { continue }
        let (b, held) = (body(1), GUN);
        let r = pose(&b, kind, seat, &How { held: Some(held), ..How::default() });
        let (at, q) = r.gun.expect("a gun");
        let muzzle = at + q * Vec3::Z * -0.65;
        let under = (r.eyes.y - muzzle.y).atan2(Vec2::new(muzzle.x - r.eyes.x, muzzle.z - r.eyes.z).length());
        assert!(under > ROAD_ENDS, "{kind:?} seat {seat}: the muzzle is only {under} under the horizon");
    } }
}
/// Radians under the horizon at which what lies in one's hands may begin, and at which the picture ends.
const ROAD_ENDS: f32 = 0.22;
const SEES_DOWN: f32 = 0.74;

#[test]
fn no_two_faces_of_a_vehicle_are_in_one_place() {
    let mut bad = Vec::new();
    for kind in CarKind::ALL { for (doors, panels) in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0), (1.0, 0.0)] { for steer in [0.0, 1.0] {
        let all: Vec<_> = car(kind, &Stands { doors: [doors; 4], panels: [panels; 4], how: How { steer, ..How::default() }, ..Stands::default() });
        let parts: Vec<Part> = all.iter().map(|c| c.2).collect();
        for (a, b) in flush::fights(&parts, flush::MODEL_GAP * 0.9) { bad.push(format!("{kind:?}, doors {doors}, lids {panels}: {} {:?} at {:.2} and {} {:?} at {:.2}", all[a].0, all[a].2.paint, all[a].2.pos, all[b].0, all[b].2.paint, all[b].2.pos)) }
    } } }
    bad.dedup();
    assert!(bad.is_empty(), "{} pairs:\n{}", bad.len(), bad[..bad.len().min(30)].join("\n"));
}

/// Its box of iron is where the car is that one sees.
#[test]
fn the_box_of_a_car_is_as_large_as_it_looks() {
    for kind in CarKind::ALL {
        let half = kind.facts().half;
        let (mut least, mut most) = (Vec3::MAX, Vec3::MIN);
        for p in vehicles::whole(kind, Paint::Teal, false).parts.iter().flat_map(oz_core::model::part_points) { (least, most) = (least.min(p), most.max(p)) }
        let size = (most - least) / 2.0;
        assert!((size.z - half.z).abs() < 0.25 && (size.x - half.x).abs() < 0.3, "{kind:?}: drawn {size}, but {half} to walk into");
        assert!(least.y.abs() < 0.03, "{kind:?} stands {} m over the road", least.y);
    }
}

/// Whoever goes by the door beside theirs sits down there first; the wheel and the lever are gone round.
#[test]
fn one_can_slide_over() {
    let mut found = Found::default();
    /// The dash and what is on it are brushed past.
    const BRUSHES: f32 = 0.05;
    for kind in CarKind::ALL.into_iter().filter(|k| *k != CarKind::Bike) { for seat in all_seats(kind) {
        let Some(from) = kind.beside(seat).next() else { continue };
        for m in 0..=30 {
            let k = m as f32 / 30.0;
            let b = body(1);
            let board = Board { k, out: false, way: Way::Across(from), spot: Vec3::ZERO, yaw: 0.0 };
            let l = limbs(&b, &pose(&b, kind, seat, &How { look: ahead(kind, seat), board: Some(board), ..How::default() }));
            let mut solid = car(kind, &Stands::default());
            for p in &mut solid { p.3 = p.3.max(BRUSHES) }
            found.body(&format!("{kind:?} {from} over to {seat}"), &l, &solid, None, &|| format!("{k:.2} of the way"));
        }
    } }
    found.none();
}

/// Up a step, over a wall, down on a bench: with what is told late or twice, a pose is still a pose.
#[test]
fn bad_numbers_break_no_bones() {
    let b = body(1);
    for kind in CarKind::ALL { for (seat, k) in [(0, 0.3), (3, 0.5), (200, 0.7), (1, 0.99)] {
        for spot in [Vec3::ZERO, Vec3::new(-9.0, 2.0, 7.0), Vec3::splat(0.5)] {
            let r = pose(&b, kind, seat, &How { steer: 3.0, look: Vec2::new(40.0, 9.0), board: Some(Board { k, out: true, way: Way::Door(seat), spot, yaw: 90.0 }), ..How::default() });
            assert!(r.at.is_finite() && r.eyes.is_finite() && r.stance.turns.iter().all(|q| q.is_finite() && *q != Quat::from_xyzw(0.0, 0.0, 0.0, 0.0)), "{kind:?} {seat}");
        }
    } }
}
