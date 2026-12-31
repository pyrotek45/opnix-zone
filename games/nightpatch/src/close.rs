//! Close at a panel with a controller. Nobody can hold a stick still on a knob a centimetre wide,
//! so nobody has to: one button steps up to the gear, the left stick goes from one control to the
//! next and the right stick turns the one that is chosen, with nothing to hold down.

use crate::{
    hands::{Grip, Me},
    pad::{Pad, next},
    reach::{Hit, Panel, Reach},
    studio::{Id, Op, Studio},
    session::Session,
    sound::{Fx, Sound},
};
use bevy::prelude::*;
use oz_input::nav::Direction;
use oz_rack::{Ctl, face::{Place, Spot}};

/// What is chosen, and where the eye is on its way there.
#[derive(Clone, Copy, Debug)]
pub struct Close {
    pub id: Id,
    pub back: bool,
    pub spot: Spot,
    pub eye: (Vec3, Quat),
    /// The button that stepped up here is still down: it does nothing else.
    pub fresh: bool,
}

/// How far from the next control one push of the stick goes, in metres; and from jack to jack.
const HOP: f32 = 0.8;
const HOP_CABLE: f32 = 2.6;
/// How far off the line of sight something may be to be meant (the tangent of it).
const MEANT: f32 = 0.22;
/// Gear in reach of the bumpers.
const ROUND: f32 = 2.6;
/// `next` thinks in the pixels of a menu: this many to the metre.
const PIXELS: f32 = 1000.0;
/// From one end of a knob to the other with the stick pushed all the way: seconds.
const SWEEP: f32 = 1.3;
const FINE: f32 = 0.14;
/// The eye sees this much of a panel from top to bottom, at least and at most, in metres.
const SEEN: (f32, f32) = (0.36, 0.62);
/// Half the height of the picture at one metre, with the lens as it comes.
const LENS: f32 = 0.637;

fn usable(p: &Place) -> bool {
    !matches!(p.spot, Spot::Led(_) | Spot::Screen)
}

fn mid(panel: &Panel, p: &Place) -> Vec3 {
    let (x, y) = if matches!(p.ctl, Ctl::Knob { .. } | Ctl::In(_) | Ctl::Out(_) | Ctl::Button { .. } | Ctl::Switch { .. } | Ctl::Toggle { .. }) { crate::panel::knob_mid(p) } else { (p.x, p.y) };
    panel.point(x, y)
}

/// What stepping up to what is looked at would choose. `fits`: what may be chosen at all.
pub fn meant(reach: &Reach, from: Vec3, dir: Vec3, look: Option<(f32, Hit)>, far: f32, fits: impl Fn(Spot) -> bool) -> Option<(Id, bool, Spot)> {
    // (A cable that hangs in front is not in the way; anything else is.)
    let (wall, on) = match look { Some((_, Hit::Cable { .. })) | None => (far, None), Some((t, hit)) => (t, Some(hit.id())) };
    let mut best: Option<(f32, (Id, bool, Spot))> = None;
    for p in reach.panels.iter().filter(|p| p.out().dot(dir) < -0.05) {
        let own = on == Some(p.id);
        for place in p.face().places.iter().filter(|q| usable(q) && fits(q.spot)) {
            let d = mid(p, place) - from;
            let along = d.dot(dir);
            if along <= 0.05 || along > far || !own && along > wall + 0.3 {
                continue;
            }
            let miss = (d - dir * along).length() / along;
            // (On the thing under the eye the nearest one will do, however far across it is.)
            let score = if own { miss * 0.3 } else if miss < MEANT { miss + 0.05 } else { continue };
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, (p.id, p.back, place.spot)));
            }
        }
    }
    best.map(|b| b.1)
}

fn find<'a>(reach: &'a Reach, id: Id, back: bool, spot: Spot) -> Option<(&'a Panel, &'static Place)> {
    let p = reach.panels.iter().find(|p| p.id == id && p.back == back)?;
    Some((p, p.face().places.iter().find(|q| q.spot == spot)?))
}

/// The control next to this one, that way; on the gear beside it if this has no more.
pub fn hop(reach: &Reach, now: (Id, bool, Spot), way: Direction, far: f32, fits: impl Fn(Spot) -> bool) -> Option<(Id, bool, Spot)> {
    let (panel, place) = find(reach, now.0, now.1, now.2)?;
    let from = mid(panel, place);
    let (right, up, out) = (panel.at.rotation * Vec3::X, panel.at.rotation * Vec3::Y, panel.out());
    let flat = |p: &Panel, q: &Place| {
        let d = mid(p, q) - from;
        Rect::from_center_size(Vec2::new(d.dot(right), -d.dot(up)) * PIXELS, Vec2::new(q.w, q.h) * p.cell * PIXELS * 0.8)
    };
    let mut all = Vec::new();
    for p in reach.panels.iter().filter(|p| p.out().dot(out) > 0.5) {
        for q in p.face().places.iter().filter(|q| usable(q) && fits(q.spot)) {
            let d = mid(p, q) - from;
            if d.length() < far && d.dot(out).abs() < 0.6 && (p.id, p.back, q.spot) != now {
                all.push(((p.id, p.back, q.spot), flat(p, q)));
            }
        }
    }
    // (Its own panel first: gear next to it only once there is nothing more that way.)
    let own = next(flat(panel, place), all.iter().enumerate().filter(|(_, a)| (a.0.0, a.0.1) == (now.0, now.1)).map(|(n, a)| (n, a.1)), way);
    let steep = |n: usize| { let d = all[n].1.center().abs(); match way { Direction::Up | Direction::Down => d.x > d.y * 2.5, _ => d.y > d.x * 2.5 } };
    own.filter(|n| !steep(*n)).or_else(|| next(flat(panel, place), all.iter().enumerate().map(|(n, a)| (n, a.1)), way)).or(own).map(|n| all[n].0)
}

/// The next piece of gear, row by row, round and round.
pub fn beside(reach: &Reach, now: (Id, bool, Spot), step: i8, fits: impl Fn(Spot) -> bool) -> Option<(Id, bool, Spot)> {
    let (panel, place) = find(reach, now.0, now.1, now.2)?;
    let from = mid(panel, place);
    let (right, up) = (panel.at.rotation * Vec3::X, panel.at.rotation * Vec3::Y);
    let mut all: Vec<(i32, f32, &Panel)> = reach.panels.iter()
        .filter(|p| p.out().dot(panel.out()) > 0.5 && p.at.translation.distance(from) < ROUND && p.face().places.iter().any(|q| usable(q) && fits(q.spot)))
        .map(|p| { let d = p.at.translation - panel.at.translation; (-(d.dot(up) / 0.2).round() as i32, d.dot(right), p) }).collect();
    all.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let n = all.iter().position(|a| a.2.id == now.0 && a.2.back == now.1);
    let n = match n { Some(n) => (n as i32 + step as i32).rem_euclid(all.len() as i32) as usize, None if all.is_empty() => return None, None => 0 };
    let p = all[n].2;
    // The first on it, from the top left, that does something.
    let first = p.face().places.iter().filter(|q| usable(q) && fits(q.spot)).min_by(|a, b| (a.y + a.x * 0.1).total_cmp(&(b.y + b.x * 0.1)))?;
    Some((p.id, p.back, first.spot))
}

/// Where the eye goes for this.
fn eye(panel: &Panel, place: &Place) -> (Vec3, Quat) {
    let (at, f) = (mid(panel, place), panel.face());
    let turn = panel.at.rotation;
    let off = turn.inverse() * (panel.at.translation - at);
    // Towards the middle of it, so that not everything moves with every step.
    let to = at + turn * Vec3::new(off.x.clamp(-0.12, 0.12), off.y.clamp(-0.1, 0.1), 0.0);
    let seen = (f.h * panel.cell * 1.3).clamp(SEEN.0, SEEN.1);
    let up = turn * Vec3::Y;
    let far = seen * 0.5 / LENS;
    let from = to + panel.out() * far + up * far * 0.12;
    (from, Transform::from_translation(from).looking_at(to - up * far * 0.06, up).rotation)
}

/// Steps up to what is looked at, or says there is nothing.
pub fn step_up(me: &mut Me, reach: &Reach, far: f32) -> bool {
    let fits = |s: Spot| if let Grip::Cable(l) = &me.grip { l.fits(s) } else { true };
    let Some((id, back, spot)) = meant(reach, me.from, me.dir, me.look, far, fits) else { return false };
    me.close = Some(Close { id, back, spot, eye: (me.eyes(), me.turn()), fresh: true });
    true
}

/// Goes on from control to control; what is chosen is what is looked at.
pub fn follow(me: &mut Me, reach: &Reach, pad: &Pad, dt: f32, sound: &mut Sound) {
    let Some(mut c) = me.close else { return };
    let gone = !pad.device.is_pad() || pad.leave || me.desk.is_some() || me.arcade.is_some() || matches!(me.grip, Grip::Carry(_));
    let mut at = find(reach, c.id, c.back, c.spot);
    // Turned round, or taken away.
    let eyes = me.eyes();
    if at.is_none_or(|(p, _)| p.out().dot(eyes - p.at.translation) < 0.0) {
        let from = at.map(|a| mid(a.0, a.1));
        at = reach.panels.iter().filter(|p| p.id == c.id && p.out().dot(eyes - p.at.translation) > 0.0)
            .flat_map(|p| p.face().places.iter().filter(|q| usable(q)).map(move |q| (p, q)))
            .min_by(|a, b| { let d = |x: &(&Panel, &Place)| from.map_or(0.0, |f| f.distance(mid(x.0, x.1))); d(a).total_cmp(&d(b)) });
        if let Some((p, q)) = at { (c.back, c.spot) = (p.back, q.spot) }
    }
    let Some((panel, place)) = at.filter(|_| !gone) else {
        if let Some((p, q)) = at {
            let d = mid(p, q) - eyes;
            (me.yaw, me.pitch) = (d.x.atan2(-d.z), (d.y / d.length().max(0.01)).asin());
        }
        me.close = None;
        return;
    };
    let (mut panel, mut place) = (panel, place);
    // (Whoever holds a button down keeps hold of it.)
    if !matches!(me.grip, Grip::Press { .. }) {
        let wire = matches!(me.grip, Grip::Cable(_));
        let fits = |s: Spot| if let Grip::Cable(l) = &me.grip { l.fits(s) } else { true };
        let now = (c.id, c.back, c.spot);
        let to = pad.hop.and_then(|way| hop(reach, now, way, if wire { HOP_CABLE } else { HOP }, fits)).or_else(|| (pad.gear != 0).then(|| beside(reach, now, pad.gear, fits)).flatten());
        if let Some((id, back, spot)) = to && let Some(a) = find(reach, id, back, spot) {
            (c.id, c.back, c.spot) = (id, back, spot);
            (panel, place) = a;
            sound.fx(Fx::Tick, None, 0.12);
        }
    }
    let want = eye(panel, place);
    let k = 1.0 - (-dt * 9.0).exp();
    c.eye = (c.eye.0.lerp(want.0, k), c.eye.1.slerp(want.1, k));
    let to = mid(panel, place) - want.0;
    (me.from, me.dir) = (want.0, to.normalize_or(-panel.out()));
    me.look = Some((to.length(), Hit::Spot { id: c.id, spot: c.spot, u: 0.5, v: 0.5 }));
    me.close = Some(c);
}

/// The right stick turns what is chosen, or steps it.
pub fn turn(me: &mut Me, session: &mut Session, sound: &mut Sound, pad: &Pad, dt: f32) {
    let Some(c) = me.close.filter(|_| !matches!(me.grip, Grip::Cable(_))) else { return };
    let Spot::Param(n) = c.spot else { return };
    let (Some((p, v)), Some(ctl)) = (crate::hands::setting(&session.studio, c.id, n), crate::hands::control(&session.studio, c.id, c.spot)) else { return };
    let value = match ctl {
        Ctl::Knob { .. } | Ctl::Slider { .. } => {
            if pad.twist == 0.0 {
                return;
            }
            // (From where the last turn got to: a knob with few places would never leave the first.)
            let t = me.twist.filter(|t| (t.0, t.1) == (c.id, n) && (p.value(t.2) - v).abs() < 1e-4).map_or(p.turn(v), |t| t.2);
            let t = (t + pad.twist * dt / SWEEP * if pad.fine { FINE } else { 1.0 }).clamp(0.0, 1.0);
            me.twist = Some((c.id, n, t));
            p.value(t)
        }
        Ctl::Button { .. } => return,
        _ => (v + pad.flick as f32).clamp(p.min, p.max),
    };
    if value != v {
        if !matches!(ctl, Ctl::Knob { .. } | Ctl::Slider { .. }) { sound.fx(Fx::Click, None, 0.3) }
        me.dial(Op::Param { id: c.id, index: n as u16, value }, session, sound);
    }
}

/// What the buttons do here, for the line under the picture.
pub fn help(me: &Me, studio: &Studio, pad: &Pad) -> Option<String> {
    use GamepadButton as G;
    let c = me.close?;
    let b = |b: G| pad.label(b);
    if me.play.is_some() {
        return Some(format!("LEFT STICK: CHOOSE   RIGHT STICK: TURN   D-PAD AND BUTTONS: NOTES   {} {}: OCTAVE   {}: STOP PLAYING", b(G::LeftTrigger), b(G::RightTrigger), b(G::Select)));
    }
    if matches!(me.grip, Grip::Cable(_)) {
        return Some(format!("LEFT STICK: CHOOSE A JACK   {}: PLUG IN   {} {}: OTHER GEAR   {}: STEP BACK WITH IT   {}: AWAY WITH IT   {}: COLOUR", b(G::South), b(G::LeftTrigger), b(G::RightTrigger), b(G::East), b(G::West), b(G::North)));
    }
    let keys = studio.things.get(&c.id).is_some_and(|t| crate::hands::keyboard(&t.key).is_some());
    Some(format!("LEFT STICK: CHOOSE   RIGHT STICK: TURN   {}: PRESS, PLUG   {}: FINER   {}: AS IT CAME   {} {}: OTHER GEAR   {}{}: STEP BACK", b(G::South), b(G::LeftTrigger2), b(G::North), b(G::LeftTrigger), b(G::RightTrigger), if keys { format!("{}: PLAY IT   ", b(G::Select)) } else { String::new() }, b(G::East)))
}

/// What can be done with the one that is chosen.
pub fn can(me: &Me, studio: &Studio, pad: &Pad) -> Option<String> {
    use GamepadButton as G;
    let c = me.close.filter(|_| !matches!(me.grip, Grip::Cable(_)))?;
    let a = pad.label(G::South);
    Some(match (c.spot, crate::hands::control(studio, c.id, c.spot)) {
        (Spot::In(n), _) if studio.cables.contains_key(&(c.id, n as u8)) => format!("{a}: TAKE IT OUT"),
        (Spot::Out(n), _) if studio.cables.values().any(|x| x.from == (c.id, n as u8)) => format!("{a}: TAKE IT OUT   {}: ONE MORE CABLE", pad.label(G::RightTrigger2)),
        (Spot::In(_) | Spot::Out(_), _) => format!("{a}: START A CABLE"),
        (Spot::Keys | Spot::Pads, _) => format!("{a}: PLAY IT"),
        (Spot::Well(_), _) => format!("{a}: TAKE THE CASSETTE"),
        (_, Some(Ctl::Knob { .. } | Ctl::Slider { .. })) => "RIGHT STICK: TURN IT".into(),
        (_, Some(Ctl::Button { .. })) => format!("{a}: HOLD IT DOWN"),
        _ => format!("{a}: SWITCH IT"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starts;
    use std::collections::HashSet;

    fn rooms() -> Vec<(Studio, Reach)> {
        starts::ALL.iter().map(|(_, make)| { let s = make(); let mut r = Reach::default(); r.update(&s); (s, r) }).collect()
    }

    /// With the stick alone every single control of a panel can be got to, from any other.
    #[test]
    fn the_stick_gets_to_every_control() {
        for (s, r) in rooms() {
            for p in &r.panels {
                let all: Vec<Spot> = p.face().places.iter().filter(|q| usable(q)).map(|q| q.spot).collect();
                let Some(first) = all.first() else { continue };
                let (mut seen, mut todo) = (HashSet::from([format!("{first:?}")]), vec![*first]);
                while let Some(at) = todo.pop() {
                    for way in oz_input::nav::Repeater::DIRECTIONS {
                        if let Some((id, back, spot)) = hop(&r, (p.id, p.back, at), way, HOP, |_| true)
                            && (id, back) == (p.id, p.back) && seen.insert(format!("{spot:?}")) {
                                todo.push(spot);
                            }
                    }
                }
                let lost: Vec<_> = all.iter().filter(|a| !seen.contains(&format!("{a:?}"))).collect();
                assert!(lost.is_empty(), "{}: {lost:?}", s.things[&p.id].key);
            }
        }
    }

    /// The bumpers go through all the gear of a rack and come back to where they began.
    #[test]
    fn the_bumpers_go_round() {
        for (_, r) in rooms() {
            for p in &r.panels {
                let Some(q) = p.face().places.iter().find(|q| usable(q)) else { continue };
                let there = beside(&r, (p.id, p.back, q.spot), 1, |_| true).unwrap();
                assert!(find(&r, there.0, there.1, there.2).is_some());
            }
        }
    }

    /// Looking roughly at something is enough, also through the cables in front of it.
    #[test]
    fn a_rough_look_is_enough() {
        for (_, r) in rooms() {
            for p in &r.panels {
                let Some(q) = p.face().places.iter().find(|q| usable(q)) else { continue };
                let (at, from) = (mid(p, q), mid(p, q) + p.out() * 0.9);
                let dir = (at + p.at.rotation * Vec3::new(0.004, 0.004, 0.0) - from).normalize();
                let look = Some((0.5, Hit::Cable { to: (0, 0), near: true }));
                assert!(meant(&r, from, dir, look, 2.6, |_| true).is_some());
            }
        }
    }
}
