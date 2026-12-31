//! Everybody who sits in something, gets into it or out of it, as they are drawn: friends, and whoever plays, out of
//! whose eyes one looks. All of it comes from [`ride::pose`], with the same numbers for everybody.

use super::{actors, easel::{Easel, key}, glide::Rolling, poses::{Grips, Hold}, props, ride::{self, GUN_SIZE, Held, Rides}, vehicles::{self, Bit}};
use crate::{
    data::{bodies::{self, Body, man::*}, guns::{Gun, GunSeed}},
    sim::{car::{Car, Lies}, chunk::CarKind, game::{Pose, Who}},
};
use bevy::prelude::*;
use oz_core::{arsenal::sight_line, noise::smooth};
use std::{collections::HashMap, sync::{LazyLock, Mutex}};

/// Seconds a body takes to go over from how it stood to its way in.
const TAKES_OVER: f32 = 0.10;
/// How far in somebody is when what they carry on their back is off.
const PACK_OFF: f32 = 0.28;
/// All people have the same bones: with these it is known where somebody looks from.
static BONES: LazyLock<Body> = LazyLock::new(|| ride::seated(&bodies::person(0, 0)));

/// A gun, as far as whoever holds it goes, and the seconds it takes to load. It is measured once.
pub fn held(gun: &Gun) -> (Held, f32) {
    static KNOWN: Mutex<Option<HashMap<GunSeed, (Held, f32)>>> = Mutex::new(None);
    let measured = || {
        let (sight, on) = (sight_line(&gun.def, &gun.parts), Grips::of(gun));
        let (fore, near) = match on.hold {
            // The other hand lies round the one that fires it.
            Hold::Small => (on.grip + ROUND, on.grip + ROUND),
            Hold::Tube => (on.below(on.fore), on.below(-0.16)),
            Hold::Long => (on.below(on.fore), on.below(-0.10)),
        };
        (Held { rear: sight.rear, sees: sight.dir(), grip: on.grip, fore, near }, on.reload)
    };
    let Ok(mut known) = KNOWN.lock() else { return measured() };
    let known = known.get_or_insert_default();
    if known.len() > MANY { known.clear() }
    *known.entry(gun.seed).or_insert_with(measured)
}
/// Where the other hand is on a small gun, from the one that fires it.
const ROUND: Vec3 = Vec3::new(-0.045, -0.012, -0.045);
/// Of so many guns it is remembered at most.
const MANY: usize = 400;

/// What a gun does by itself while it is held: how far back and up a shot has thrown it, how far into a reload it is.
#[derive(Clone, Copy, Default)]
pub struct Works { pub kick: Vec2, pub load: Option<f32> }

/// How far a gun is tipped over to be loaded, and how far its magazine is out.
pub fn loads(k: Option<f32>) -> (f32, f32) {
    k.map_or((0.0, 0.0), |k| (smooth((k * 6.0).min(1.0)) * smooth(((1.0 - k) * 6.0).min(1.0)), if k < 0.42 { smooth((k - 0.12) / 0.2) } else { 1.0 - smooth((k - 0.5) / 0.18) }))
}

/// Somebody in a car, in the world: how they hold themself, and where their gun is.
pub struct Shown { pub rides: Rides, pub root: Transform, pub gun: Option<Transform>, pub lies: Lies }

/// How somebody in that seat is, who looks that way of the world's.
pub fn shown(rolling: &Rolling, c: &Car, who: Who, seat: u8, look: Vec2, gun: Option<(Held, Works)>) -> Shown {
    let lies = rolling.lies(c);
    let mut how = rolling.how(c, who, look);
    if let Some((h, w)) = gun { how.held = Some(h); how.kick = w.kick; (how.tip, how.mag) = loads(w.load) }
    let rides = ride::pose(&BONES, c.kind, seat, &how);
    let turned = lies.turned();
    let to = |at: Vec3, q: Quat| Transform::from_translation(lies.out(at)).with_rotation(turned * q);
    Shown { root: to(rides.at, rides.turn), gun: rides.gun.map(|(at, q)| to(at, q).with_scale(Vec3::splat(GUN_SIZE))), rides, lies }
}

impl Shown {
    /// Where they look from.
    pub fn eyes(&self) -> Vec3 { self.lies.out(self.rides.eyes) }
}

/// Draws the body of somebody who sits, with or without its head.
#[allow(clippy::too_many_arguments)]
pub fn body(easel: &mut Easel, meshes: &mut Assets<Mesh>, b: &Body, who: u64, looks: u64, s: &Shown, stance: &bodies::Stance, head: bool) {
    let placed = b.place(stance);
    for (i, (l, (at, q))) in b.limbs.iter().zip(&placed).enumerate() {
        if l.model.parts.is_empty() || i == HEAD && !head { continue }
        easel.put(meshes, key((who, i)), key(("limb", looks, i)), Transform { translation: s.root.transform_point(*at), rotation: s.root.rotation * *q, scale: s.root.scale * b.size }, || l.model.clone());
    }
}

/// A friend in a car, or oneself seen from outside.
pub(super) fn rider(easel: &mut Easel, meshes: &mut Assets<Mesh>, cast: &mut actors::Cast, rolling: &Rolling, c: &Car, m: &crate::sim::game::Mate, seat: u8, dt: f32, now: f32) -> Vec3 {
    let p: &Pose = &m.pose;
    let who = key(("mate", m.id));
    let gun = p.gun.map(|seed| held(&cast.grips.entry(seed).or_insert_with(|| { let g = seed.build(); let at = Grips::of(&g); (g, at) }).0));
    let works = gun.map(|(h, reload)| (h, Works { kick: Vec2::ZERO, load: (p.doing == RELOADS).then_some((p.t / reload.max(0.1)).clamp(0.0, 1.0)) }));
    let s = shown(rolling, c, m.id, seat, Vec2::new(p.yaw, p.pitch), works);
    // Off with the pack before they are in.
    let packed = rolling.board(m.id).is_some_and(|b| b.through(c.kind) < PACK_OFF);
    let looks = key(("mate", m.paint, m.id, !packed));
    let b = cast.bodies.entry(looks).or_insert_with(|| { let b = bodies::person(m.paint, looks_of(m.id)); if packed { b } else { ride::seated(&b) } });
    let b = b.clone();
    // Only for a moment, from how they stood: after that hands are exactly where they belong.
    if !cast.sits.contains_key(&who) && let Some(w) = cast.people.get(&who) { cast.held.insert(who, w.stance()); }
    let since = cast.sits.entry(who).or_insert(0.0);
    *since += dt;
    let k = smooth((*since / TAKES_OVER).min(1.0));
    let stance = cast.held.get(&who).map_or(s.rides.stance, |h| h.toward(&s.rides.stance, k));
    cast.held.insert(who, stance);
    // From here they go on when they are out.
    cast.people.insert(who, actors::Walker::was(stance, now));
    body(easel, meshes, &b, who, looks, &s, &stance, true);
    if let (Some(t), Some(seed)) = (s.gun, p.gun) {
        easel.put(meshes, key((who, "hand")), key(("gun", seed)), t, || props::gun(&seed.build()));
        // What they fire comes out of it.
        if p.aim > 0.5 && let Some((_, at)) = cast.grips.get(&seed) { cast.muzzles.insert(m.id, t.transform_point(at.muzzle)); }
    }
    s.root.translation
}
/// What [`Pose::doing`] is while somebody loads their gun.
const RELOADS: u8 = 4;

/// Which of the ways to look somebody has.
pub fn looks_of(who: Who) -> u32 { u32::from(who) * 2 + 1 }

/// Everything of a car: its body, what one steers with, wheels, pedals, doors and lids, each where it is now.
pub(super) fn car(easel: &mut Easel, meshes: &mut Assets<Mesh>, rolling: &Rolling, c: &Car, root: Transform) {
    let who = key(("car", c.id));
    let (paint, worn) = (c.paint.paint(), c.parts[BODY] < WORN);
    let stands = rolling.stands(c);
    for bit in Bit::all(c.kind) {
        let (at, q) = bit.at(c.kind, &stands);
        let t = Transform { translation: root.transform_point(at), rotation: root.rotation * q, scale: Vec3::ONE };
        // Wheels are alike, and pedals: they are made once.
        let looks = match bit { Bit::Wheel(_) => key(("wheel of", c.kind)), Bit::Pedal(n) => key(("pedal", n)), Bit::Helm if c.kind != CarKind::Bike => key(("helm", c.kind)), _ => key(("bit", c.kind, bit, paint, worn)) };
        let model = || bit.model(c.kind, paint, worn);
        // What is small and inside throws no shadow of its own.
        if matches!(bit, Bit::Pedal(_)) || bit == Bit::Helm && c.kind != CarKind::Bike { easel.light(meshes, key((who, bit)), looks, t, model) } else { easel.put(meshes, key((who, bit)), looks, t, model) }
    }
}
/// Which of a car's parts its body is, and how good that is when rust shows.
const BODY: usize = 3;
const WORN: f32 = 0.5;

/// How the front of one is turned: its lamps go with it if it is a bike.
pub fn lamps_turn(c: &Car, rolling: &Rolling) -> Quat {
    if c.kind == CarKind::Bike { Quat::from_rotation_y(vehicles::turned(c.kind, rolling.stands(c).how.steer)) } else { Quat::IDENTITY }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data::{cabins::Space, guns::{GunKind, Maker}, rig::{self, Limb}, stuff::Rare}, client::ride::{How, pose}};

    /// Whatever gun it is, both hands are on it: at rest, and at the eye wherever one may aim.
    #[test]
    fn every_gun_is_held_with_both_hands_from_every_seat() {
        let mut wrong = Vec::new();
        for (n, kind) in GunKind::ALL.into_iter().enumerate() {
            let gun = GunSeed { seed: 40 + n as u32, maker: Maker::ALL[n % Maker::ALL.len()], kind, rare: Rare::Plain, level: 1, worked: crate::data::fits::Worked::NOT }.build();
            let h = held(&gun).0;
            for car in CarKind::ALL { for seat in 1..car.cabin().places.len() as u8 { for raise in [0.0, 1.0] { for turn in 0..5 {
                if car.place(seat).space == Space::Saddle && raise == 0.0 { continue }
                let (least, most) = car.field(seat);
                let way = least + (most - least) * turn as f32 / 4.0;
                if !car.may_hold(seat, way) { continue }
                let r = pose(&BONES, car, seat, &How { look: Vec2::new(way, 0.0), raise, held: Some(h), ..How::default() });
                let Some((at, q)) = r.gun else { wrong.push(format!("{kind:?} in {car:?} {seat}: no gun")); continue };
                for (limb, on) in [(Limb::HandL, r.fore), (Limb::HandR, h.grip)] {
                    let off = (r.at + r.turn * rig::end(&BONES, &r.stance, limb).0).distance(at + q * on * GUN_SIZE);
                    if off > 0.02 { wrong.push(format!("{kind:?} in {car:?} {seat}, up {raise}, toward {way:.2}: {limb:?} is {:.1} cm off", off * 100.0)) }
                }
            } } } }
        }
        assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    }

    /// What is outlined is what is there: the box of every part of a car lies on what is drawn of it, on every side.
    #[test]
    fn every_outline_lies_on_what_is_drawn() {
        use crate::{client::vehicles::Stands, sim::{car::Part as Lid, contact::{CarPart, car_parts}}};
        use oz_core::model::{Paint, part_points};
        /// Metres an outline may be off what it is round, and what of a door stands out beside the glass: a mirror.
        const OFF: f32 = 0.045;
        const MIRROR: f32 = 0.20;
        let mut wrong = Vec::new();
        for kind in CarKind::ALL {
            let ends = |bit: Bit| -> Vec<(Vec3, Vec3)> {
                let (at, q) = bit.at(kind, &Stands::default());
                bit.model(kind, Paint::Teal, false).parts.iter().map(|p| part_points(p).into_iter().map(|p| at + q * p).fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)))).collect()
            };
            for (part, s) in car_parts(kind) {
                let lid = |l: Lid| kind.panels().iter().enumerate().filter(|(_, p)| p.part == l).map(|(n, _)| Bit::Panel(n as u8)).collect::<Vec<_>>();
                let own = match part { CarPart::Door(n) => vec![Bit::Door(n)], CarPart::Back => lid(Lid::Back), CarPart::Bonnet => lid(Lid::Bonnet), CarPart::Cap => lid(Lid::Cap) };
                let (lo, hi) = (s.at - s.half, s.at + s.half);
                let mut drawn: Vec<_> = own.into_iter().flat_map(ends).collect();
                let beside = if matches!(part, CarPart::Door(_)) { Vec3::X * MIRROR } else { Vec3::ZERO };
                // Nothing of it is outside of its line.
                for (a, b) in &drawn { if (lo - OFF - beside).cmpgt(*a).any() || (hi + OFF + beside).cmplt(*b).any() && !(kind == CarKind::Bike && part == CarPart::Back) { wrong.push(format!("{kind:?} {part:?}: {a:.2} to {b:.2} is outside of {lo:.2} to {hi:.2}")) } }
                // What does not open is part of the body: the side of a bed, a saddle, an engine that lies bare, bags.
                if drawn.is_empty() || kind == CarKind::Bike { drawn.extend(ends(Bit::Body)) }
                let within: Vec<_> = drawn.iter().filter(|(a, b)| a.cmplt(hi).all() && b.cmpgt(lo).all()).collect();
                let (a, b) = within.iter().fold((Vec3::MAX, Vec3::MIN), |(x, y), (a, b)| (x.min(*a), y.max(*b)));
                if (a - OFF).cmpgt(lo).any() || (b + OFF).cmplt(hi).any() { wrong.push(format!("{kind:?} {part:?}: outlined from {lo:.2} to {hi:.2}, drawn from {a:.2} to {b:.2}")) }
            }
            assert!(car_parts(kind).iter().any(|p| p.0 == CarPart::Cap), "{kind:?} has no cap");
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
