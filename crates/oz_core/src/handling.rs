//! How two hands hold a gun and work it: where the grip, the fore end, the magazine and the bolt of any
//! gun are, where each hand is at every moment of a shot and a reload, how a gun kicks and comes back,
//! and where it sits when the eye looks down its sights. One's own hands and those of a friend across the
//! street ask the same functions, so the two cannot differ.
//!
//! Everything is in the space of the gun's model (+Y up, -Z ahead, the grip at the origin) unless it says
//! otherwise.

use crate::{
    arsenal::{Action, BarrelShape, GripShape, GunClass, GunLayout, MagShape, ReloadStyle, SLOT_COUNT, SightLine, WeaponDef, grip_place, post_grip},
    model::{Anim, BlockModel, part_points},
};
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::PI;

/// A gun in one's own hands is drawn smaller than life, so that it frames the view and does not fill it.
pub const VIEW_SCALE: f32 = 0.62;
/// Where a gun is held before the eye, and where a tube is: up on the right shoulder.
pub const HIP: Vec3 = Vec3::new(0.21, -0.19, -0.50);
pub const SHOULDER: Vec3 = Vec3::new(0.27, -0.1, -0.24);
/// Nearest the eye any part of a gun may come down the sights while still in view: just
/// past the camera's 0.1 m near plane, so nothing is sliced open across the screen.
pub const NEAR_CLEAR: f32 = 0.125;
/// How close iron sights and an optic come to the eye when the gun allows it.
pub const EYE_RELIEF: [f32; 2] = [0.24, 0.28];
/// Metres behind the receiver from which on what belongs to a gun is behind the eye of who holds it.
const CHEEK: f32 = 0.03;
/// Degrees seen from top to bottom at the hip, for which guns are laid out.
pub const VIEW_DEGREES: f32 = 70.0;

/// A place, and how what is there is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub at: Vec3,
    pub turn: Quat,
}

impl Placed {
    pub const IDENTITY: Placed = Placed { at: Vec3::ZERO, turn: Quat::IDENTITY };

    /// There, and turned like that.
    pub fn new(at: Vec3, turn: Quat) -> Self {
        Self { at, turn }
    }
    /// There, as it is.
    pub fn at(at: Vec3) -> Self {
        Self { at, turn: Quat::IDENTITY }
    }
    /// Where a point of it is.
    pub fn point(self, p: Vec3) -> Vec3 {
        self.at + self.turn * p
    }
    /// Something placed on this.
    pub fn then(self, on: Placed) -> Self {
        Self { at: self.point(on.at), turn: self.turn * on.turn }
    }
    /// So far on the way to another place.
    pub fn toward(self, to: Placed, k: f32) -> Self {
        Self { at: self.at.lerp(to.at, k), turn: self.turn.slerp(to.turn, k) }
    }
}

/// What a hand does with what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grasp {
    /// Round the grip, a finger at the trigger.
    Trigger,
    /// All the fingers round something that stands up: a grip, a magazine, the other hand.
    Post,
    /// Under something, the fingers up its far side and the thumb along the near one.
    Under,
    /// Over the top of something.
    Over,
    /// Something small between thumb and fingers: a round, the knob of a bolt.
    Pinch,
}

/// A hand that holds something: `half` is half of how wide that is, and half of how deep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub grasp: Grasp,
    pub half: Vec2,
    pub place: Placed,
}

impl Held {
    fn toward(self, to: Held, k: f32) -> Self {
        // It opens and closes on the way, where nobody can say when.
        Self { place: self.place.toward(to.place, k), ..if k < 0.5 { self } else { to } }
    }
    fn moved(self, by: Vec3) -> Self {
        Self { place: Placed::new(self.place.at + by, self.place.turn), ..self }
    }
}

/// Where a gun is taken hold of, found once for each gun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Holds {
    /// The right hand, and where its finger finds the trigger, as the hand sees it.
    pub grip: Held,
    pub trigger: Vec3,
    /// The left hand while the gun is only held.
    pub fore: Held,
    /// The left hand on the magazine, and where a single round goes in.
    pub mag: Held,
    pub port: Vec3,
    /// What the hand works that readies the next round: the right one on a bolt, the left one over a slide.
    pub action: Held,
    /// What a lever turns about, and what the barrels of a gun that breaks open do.
    pub hinge: Vec3,
    /// How far ahead of the eye the sights are when aimed.
    pub relief: f32,
}

/// Whether this one is loaded by breaking it open.
pub fn breaks_open(def: &WeaponDef) -> bool {
    def.reload_style == ReloadStyle::Magazine && def.frame.is_some_and(|f| f.barrel_shape == BarrelShape::Twin)
}

/// Whether a lever under the grip works it.
pub fn has_lever(def: &WeaponDef) -> bool {
    def.frame.is_some_and(|f| f.grip == GripShape::Lever)
}

/// Whether somebody has to work it by hand after every shot.
pub fn worked_by_hand(def: &WeaponDef) -> bool {
    matches!(def.action, Action::Bolt | Action::Pump) || has_lever(def)
}

/// The lowest and the highest corner of the parts of a model that match.
fn bounds(model: &BlockModel, keep: impl Fn(Anim) -> bool) -> Option<(Vec3, Vec3)> {
    let points = model.parts.iter().filter(|p| keep(p.anim)).flat_map(part_points).chain(model.hulls.iter().filter(|h| keep(h.anim)).flat_map(|h| h.points.iter().copied()));
    points.fold(None, |b, p| Some(b.map_or((p, p), |(lo, hi): (Vec3, Vec3)| (lo.min(p), hi.max(p)))))
}

/// Half of how long a hand is along what it lies under.
const HAND_HALF: f32 = 0.062;

/// Where the left hand lies under a gun: near `want`, clear of the magazine, and not on what sticks out below.
fn under(model: &BlockModel, want: f32, lowest: f32) -> Held {
    // Every part as a box, but for the magazine.
    let boxes: Vec<(Vec3, Vec3, bool)> = model.parts.iter().map(|p| {
        let all = part_points(p);
        let (lo, hi) = all.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), q| (lo.min(*q), hi.max(*q)));
        (lo, hi, p.anim == Anim::Mag)
    }).collect();
    let mut best = (f32::MAX, want, -0.03, 0.03);
    for i in 0..28 {
        let z = -0.14 - 0.02 * i as f32;
        let within = |b: &&(Vec3, Vec3, bool)| b.0.z < z + HAND_HALF && b.1.z > z - HAND_HALF;
        let bare = boxes.iter().filter(|b| !b.2).filter(within);
        let bottom = bare.clone().map(|b| b.0.y).fold(f32::MAX, f32::min);
        // It has to have something over the whole of the palm.
        let over = |z: f32| boxes.iter().any(|b| !b.2 && b.0.z < z && b.1.z > z && b.0.x < 0.0 && b.1.x > 0.0);
        if bottom > 0.2 || !(over(z - 0.045) && over(z) && over(z + 0.045)) { continue }
        let wide = bare.filter(|b| b.0.y < bottom + 0.05).map(|b| b.1.x.max(-b.0.x)).fold(0.0, f32::max);
        let magazine = boxes.iter().filter(|b| b.2).any(|b| within(&b) && b.0.y < 0.0);
        let cost = (z - want).abs() + (lowest - bottom).max(0.0) * 3.0 + if magazine { 1.0 } else { 0.0 } + (0.022 - wide).max(0.0) * 6.0;
        if cost < best.0 { best = (cost, z, bottom, wide) }
    }
    let (_, z, bottom, wide) = best;
    Held { grasp: Grasp::Under, half: Vec2::new(wide.clamp(0.018, 0.075), HAND_HALF), place: Placed::at(Vec3::new(0.0, bottom, z)) }
}

impl Holds {
    /// Those of the gun that `model` was assembled for.
    pub fn of(def: &WeaponDef, equipped: &[u8; SLOT_COUNT], model: &BlockModel, sight: &SightLine) -> Self {
        let place = grip_place(def);
        let raked = Quat::from_rotation_x(place.rake.to_radians());
        let grip = Held { grasp: Grasp::Trigger, half: place.half, place: Placed::new(place.at, raked) };
        let trigger = raked.inverse() * (place.trigger - place.at);
        let (width, height, receiver) = def.frame.map_or((0.08, 0.13, 0.4), |f| (f.width, f.height, f.receiver));
        let slide = bounds(model, |a| a == Anim::Slide).unwrap_or((Vec3::splat(-0.02), Vec3::splat(0.02)));
        let mags = bounds(model, |a| a == Anim::Mag).unwrap_or((Vec3::new(-0.03, -0.2, -0.2), Vec3::new(0.03, -0.1, -0.1)));
        let short = def.class == GunClass::Pistol;
        let fore = if short {
            // The left hand closes round the right one, a little lower and further forward.
            Held { grasp: Grasp::Post, half: place.half + Vec2::new(0.036, 0.040), place: Placed::new(place.at + raked * Vec3::new(0.0, -0.014, -0.004), raked) }
        } else if let Some((at, half)) = post_grip(def, equipped) {
            Held { grasp: Grasp::Post, half, place: Placed::at(at) }
        } else if def.action == Action::Pump {
            let mid = (slide.0 + slide.1) * 0.5;
            Held { grasp: Grasp::Under, half: Vec2::new(slide.1.x, HAND_HALF), place: Placed::at(Vec3::new(0.0, slide.0.y, mid.z)) }
        } else {
            under(model, -(receiver * 0.85 + 0.09).clamp(0.27, 0.46), -height * 0.42)
        };
        let shape = def.frame.map(|f| f.mag);
        let mid = (mags.0 + mags.1) * 0.5;
        let half = Vec2::new(((mags.1.x - mags.0.x) * 0.5).clamp(0.018, 0.09), ((mags.1.z - mags.0.z) * 0.5).clamp(0.02, 0.06));
        let mag = match shape {
            _ if def.shoulder_fired() => Held { grasp: Grasp::Under, half, place: Placed::at(Vec3::new(0.0, mags.0.y, mid.z)) },
            Some(MagShape::Top) => Held { grasp: Grasp::Over, half, place: Placed::at(Vec3::new(0.0, mags.1.y, mid.z)) },
            Some(MagShape::Cylinder) => Held { grasp: Grasp::Pinch, half: Vec2::splat(0.02), place: Placed::at(Vec3::new(mags.0.x, mid.y, mags.1.z)) },
            // From below, the palm on its floor: out of a grip nothing else can be got hold of.
            _ if short || mags.1.y - mags.0.y < 0.13 || half.x > 0.055 => Held { grasp: Grasp::Under, half, place: Placed::at(Vec3::new(mid.x, mags.0.y, mid.z)) },
            _ => Held { grasp: Grasp::Post, half, place: Placed::at(Vec3::new(mid.x, mags.0.y + 0.055, mid.z)) },
        };
        let action = if short { Held { grasp: Grasp::Over, half: Vec2::new(slide.1.x, HAND_HALF), place: Placed::at(Vec3::new(0.0, slide.1.y, slide.1.z - 0.05)) } } else {
            Held { grasp: Grasp::Pinch, half: Vec2::splat(0.014), place: Placed::at(Vec3::new(slide.1.x, (slide.0.y + slide.1.y) * 0.5, (slide.0.z + slide.1.z) * 0.5)) }
        };
        let bottom = -height * 0.5;
        let port = if shape == Some(MagShape::Cylinder) { Vec3::new(-width * 0.5 - 0.05, 0.0, -receiver * 0.45) } else { Vec3::new(0.0, bottom - 0.015, -receiver * 0.42) };
        let hinge = if breaks_open(def) { Vec3::new(0.0, bottom + 0.02, breech(def) - 0.02) } else { Vec3::new(0.0, bottom, -0.06) };
        Self { grip, trigger, fore, mag, port, action, hinge, relief: eye_relief(model, sight) }
    }
}

/// Whether a hand over the top of it pulls it back: a pistol, but no revolver.
pub fn has_slide(def: &WeaponDef) -> bool {
    def.class == GunClass::Pistol && def.frame.is_none_or(|f| f.mag != MagShape::Cylinder)
}

/// The pieces of a gun that move by themselves: what stands still, the magazine, the action, and the barrels
/// of one that [`breaks_open`].
pub fn pieces(def: &WeaponDef, model: &BlockModel) -> [BlockModel; 4] {
    let (hinges, from) = (breaks_open(def), breech(def) + 0.004);
    // (By its middle: what lies ahead of the breech goes down with the barrels.)
    let ahead = |z: f32| hinges && z < from;
    let of = |keep: &dyn Fn(Anim, f32) -> bool| {
        let mut m = model.clone();
        m.parts.retain(|p| keep(p.anim, p.pos.z));
        m.hulls.retain(|h| keep(h.anim, h.points.iter().map(|p| p.z).sum::<f32>() / h.points.len().max(1) as f32));
        m
    };
    let still = |a: Anim| !matches!(a, Anim::Mag | Anim::Slide);
    [of(&|a, z| still(a) && !ahead(z)), of(&|a, _| a == Anim::Mag), of(&|a, _| a == Anim::Slide), of(&|a, z| still(a) && ahead(z))]
}

/// The gun as whoever holds it sees it: without the stock, which goes past the cheek. A stock that is drawn
/// all the same is what one looks at down the sights, and hides the hand at the grip. (What is a tube or
/// has its magazine in its butt stays as it is.)
pub fn past_the_cheek(def: &WeaponDef, model: &BlockModel) -> BlockModel {
    let mut m = model.clone();
    if def.shoulder_fired() || def.frame.is_none_or(|f| f.layout != GunLayout::Conventional) { return m }
    let from = crate::arsenal::back() + CHEEK;
    m.parts.retain(|p| p.pos.z < from);
    m.hulls.retain(|h| h.points.iter().map(|p| p.z).sum::<f32>() / (h.points.len().max(1) as f32) < from);
    m
}

/// Where the barrels of a gun begin, along it.
pub fn breech(def: &WeaponDef) -> f32 {
    crate::arsenal::front(def)
}

/// 0 to 1, slowly at both ends.
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 -> 1 -> 0 over `[a, b]`.
fn bump(t: f32, a: f32, b: f32) -> f32 {
    if t <= a || t >= b { 0.0 } else { ((t - a) / (b - a) * PI).sin() }
}

/// When, as a share of a reload, the magazine is out, the new one is home, and the action is let go.
pub const MAG_OUT: f32 = 0.12;
pub const MAG_IN: f32 = 0.70;
pub const RACKED: f32 = 0.86;
/// The share of a single round's time at which it is in.
pub const ROUND_IN: f32 = 0.62;
/// The share of the time between two shots at which a pump or a bolt is heard.
pub const WORKED: f32 = 0.22;
/// How far a lever is swung down, and barrels drop, in radians.
const LEVER_SWINGS: f32 = 0.75;
const BARRELS_DROP: f32 = 0.58;

/// Where everything that moves about a gun is, at a moment of a shot or a reload.
#[derive(Clone, Copy, Debug)]
pub struct Works {
    /// How far the gun is brought round to be loaded, 0 to 1, and how it is tipped, lowered and rolled for it.
    pub reload_pose: f32,
    pub tilt: f32,
    pub dip: f32,
    pub roll: f32,
    /// How far the magazine is out, and whether it is out of sight.
    pub mag: Vec3,
    pub mag_hidden: bool,
    /// How far the action is back, and how far a lever is down.
    pub slide: Vec3,
    pub lever: f32,
    /// How far barrels are dropped open.
    pub open: f32,
    /// A round on its way in.
    pub shell: Option<Vec3>,
}

impl Works {
    /// The action as it stands, about its hinge.
    pub fn action(&self, holds: &Holds) -> Placed {
        turned_about(holds.hinge, self.lever, self.slide)
    }
    /// The barrels of a gun that breaks open, about theirs.
    pub fn barrels(&self, holds: &Holds) -> Placed {
        turned_about(holds.hinge, -self.open, Vec3::ZERO)
    }
}

fn turned_about(hinge: Vec3, by: f32, moved: Vec3) -> Placed {
    let turn = Quat::from_rotation_x(by);
    Placed::new(hinge - turn * hinge + moved, turn)
}

/// The mechanics of a gun: `reload` is how far a reload is (0 to 1), `empty` whether it was begun with
/// nothing in the gun, and `cycle` goes from 1 at a shot to 0 when the next can be fired.
pub fn works(def: &WeaponDef, reload: Option<f32>, empty: bool, cycle: f32) -> Works {
    let mut w = Works { reload_pose: 0.0, tilt: 0.0, dip: 0.0, roll: 0.0, mag: Vec3::ZERO, mag_hidden: false, slide: Vec3::ZERO, lever: 0.0, open: 0.0, shell: None };
    if let Some(p) = reload {
        let p = p.clamp(0.0, 1.0);
        match def.reload_style {
            ReloadStyle::Magazine if breaks_open(def) => {
                let hold = ease(p / 0.12) * (1.0 - ease((p - 0.88) / 0.12));
                w.reload_pose = hold * 0.6;
                w.tilt = 0.16 * hold;
                w.roll = 0.22 * hold;
                w.dip = 0.03 * hold + 0.03 * bump(p, 0.80, 0.92);
                w.open = BARRELS_DROP * ease((p - 0.04) / 0.14) * (1.0 - ease((p - 0.76) / 0.10));
                // Two rounds, from below, into the breech.
                if (0.24..MAG_IN).contains(&p) {
                    let k = ease((p - 0.28) / 0.36);
                    w.shell = Some(Vec3::new(-0.12, -0.36, 0.16).lerp(Vec3::new(0.0, 0.055, 0.075), k));
                }
            }
            ReloadStyle::Magazine | ReloadStyle::Belt => {
                let belt = def.reload_style == ReloadStyle::Belt;
                let hold = ease(p / 0.15) * (1.0 - ease((p - 0.85) / 0.15));
                w.reload_pose = hold;
                w.tilt = -0.55 * hold * if belt { -0.7 } else { 1.0 };
                w.roll = 0.68 * hold;
                w.dip = 0.048 * hold;
                // Out with the old; in with the new: up into the well, and slapped home. Which way it
                // leaves: down out of the well, up off a top-fed gun, or aside out of a revolver.
                let away = match def.frame.map(|f| f.mag) {
                    // A rocket goes in at the mouth of the tube.
                    _ if def.shoulder_fired() => Vec3::new(0.0, -0.3, -0.45),
                    Some(MagShape::Top) => Vec3::new(0.0, 0.5, 0.12),
                    Some(MagShape::Cylinder) => Vec3::new(-0.3, -0.12, 0.0),
                    _ => Vec3::new(0.0, -0.6, 0.0),
                };
                if p < 0.40 {
                    // (The hand is on it before it moves.)
                    w.mag = away * ease((p - 0.08) / 0.30).powf(1.4);
                } else if p < 0.46 {
                    (w.mag, w.mag_hidden) = (away, true);
                } else if p < MAG_IN {
                    let rise = ease((p - 0.46) / (MAG_IN - 0.46));
                    w.mag = (away + Vec3::X * 0.06) * (1.0 - rise);
                }
                w.dip -= 0.05 * bump(p, 0.68, 0.78);
                if empty && (def.class != GunClass::Pistol || has_slide(def)) {
                    w.slide = Vec3::Z * if def.class == GunClass::Pistol { 0.06 } else { 0.10 } * bump(p, 0.80, 0.95);
                }
            }
            ReloadStyle::Single => {
                w.reload_pose = 0.82;
                w.tilt = -0.29;
                w.roll = 0.65;
                w.dip = 0.05 + 0.03 * bump(p, ROUND_IN - 0.06, 0.96);
                // A round goes from the pocket into the port; the hand goes back for the next one.
                w.shell = (p < ROUND_IN).then(|| { let k = ease(p / ROUND_IN); Vec3::new(-0.14, -0.33, 0.06) * (1.0 - k) });
            }
        }
    }
    // Working the action after a shot.
    if cycle > 0.0 {
        let c = 1.0 - cycle.min(1.0);
        if has_lever(def) {
            w.lever = LEVER_SWINGS * bump(c, 0.12, 0.88);
            w.tilt += 0.05 * bump(c, 0.12, 0.88);
            w.dip += 0.012 * bump(c, 0.12, 0.88);
            return w;
        }
        match def.action {
            Action::Bolt => {
                let lift = bump(c, 0.14, 0.86);
                w.slide = Vec3::new(0.0, 0.03 * lift, 0.09 * bump(c, 0.26, 0.76));
                w.roll += 0.18 * lift;
                w.dip += 0.02 * lift;
            }
            Action::Pump => {
                w.slide = Vec3::Z * 0.12 * bump(c, 0.15, 0.85);
                w.tilt += 0.06 * bump(c, 0.15, 0.85);
            }
            _ if def.class == GunClass::Pistol => w.slide = Vec3::Z * 0.06 * bump(c, 0.0, 0.6),
            _ => w.slide = Vec3::Z * 0.03 * bump(c, 0.0, 0.5),
        }
    }
    w
}

/// Where the left hand is at that moment.
pub fn left_hand(def: &WeaponDef, holds: &Holds, w: &Works, reload: Option<f32>, empty: bool) -> Held {
    let home = if def.action == Action::Pump { holds.fore.moved(w.slide) } else { holds.fore };
    let Some(p) = reload else { return home };
    let between = |a: Held, b: Held, from: f32, until: f32| a.toward(b, ease((p - from) / (until - from)));
    let pinched = |at: Vec3| Held { grasp: Grasp::Pinch, half: Vec2::splat(0.018), place: Placed::at(at) };
    if breaks_open(def) {
        // The fore end goes down with the barrels, and the hand with it.
        let on = Held { place: w.barrels(holds).then(holds.fore.place), ..holds.fore };
        let breech = Vec3::new(0.0, 0.0, breech(def));
        let (low, high) = (pinched(breech + Vec3::new(-0.12, -0.36, 0.16)), pinched(breech + Vec3::new(0.0, 0.055, 0.075)));
        return if p < 0.18 { on } else if p < 0.24 { between(on, low, 0.18, 0.24) } else if p < MAG_IN { pinched(breech + w.shell.unwrap_or_default()) } else { between(high, on, MAG_IN, 0.78) };
    }
    if def.reload_style == ReloadStyle::Single {
        let low = Vec3::new(-0.14, -0.33, 0.06);
        return pinched(holds.port + w.shell.unwrap_or_else(|| low * ease((p - ROUND_IN) / (1.0 - ROUND_IN))));
    }
    let on = holds.mag.moved(w.mag);
    // A slide is pulled back by the left hand; everything else has its handle where the right one gets at it.
    let racks = empty && has_slide(def);
    if p < 0.08 {
        between(home, on, 0.0, 0.08)
    } else if p < MAG_IN + 0.06 {
        on.moved(Vec3::Y * -0.03 * bump(p, MAG_IN, MAG_IN + 0.06))
    } else if racks {
        let over = holds.action.moved(w.slide);
        if p < 0.80 { between(holds.mag, over, MAG_IN + 0.06, 0.80) } else if p < 0.93 { over } else { between(over, home, 0.93, 1.0) }
    } else {
        between(holds.mag, home, MAG_IN + 0.06, 0.92)
    }
}

/// Where the right hand is: on the grip, unless there is a bolt to work, a lever or the handle of an empty gun.
pub fn right_hand(def: &WeaponDef, holds: &Holds, w: &Works, reload: Option<f32>, empty: bool, cycle: f32) -> Held {
    let home = holds.grip;
    if has_lever(def) {
        return Held { place: turned_about(holds.hinge, w.lever * 0.8, Vec3::ZERO).then(home.place), ..home };
    }
    let knob = holds.action.moved(w.slide);
    let there = |c: f32, a: f32, b: f32| ease((c - a) / 0.10) * (1.0 - ease((c - b) / 0.10));
    if def.action == Action::Bolt && cycle > 0.0 {
        return home.toward(knob, there(1.0 - cycle, 0.03, 0.88));
    }
    match reload {
        Some(p) if empty && def.class != GunClass::Pistol && !breaks_open(def) && def.reload_style != ReloadStyle::Single && !def.shoulder_fired() => home.toward(knob, there(p, 0.70, 0.90)),
        _ => home,
    }
}

/// What a shot does to a gun in the hands, and how it dies away. Every shot is a little different.
#[derive(Clone, Copy, Debug, Default)]
pub struct Kick {
    /// How far back and up the gun is thrown.
    pub recoil: f32,
    /// Twisted, in radians, and shoved aside, in metres.
    pub roll: f32,
    pub side: f32,
    /// How far the view widens.
    pub wide: f32,
    /// 1 at a shot, and 0 when the next one can be fired.
    pub cycle: f32,
}

impl Kick {
    /// The `count`-th shot goes off, as hard as [`crate::arsenal::shot_kick`] says.
    pub fn shot(&mut self, strength: f32, count: u32) {
        let r = |k: u32| ((count.wrapping_mul(2_654_435_761).wrapping_add(k.wrapping_mul(40_503))) >> 16) as f32 / 32_768.0 - 1.0;
        let root = strength.max(0.0).sqrt();
        self.recoil = (self.recoil + strength).min(crate::arsenal::MAX_KICK);
        self.roll = (self.roll + r(1) * 0.09 * root).clamp(-0.25, 0.25);
        self.side = (self.side + r(2) * 0.012 * root).clamp(-0.04, 0.04);
        self.wide = (self.wide + strength * 0.9).min(3.5);
        self.cycle = 1.0;
    }
    /// It dies away for `dt` seconds; `interval` lies between two shots of this gun.
    pub fn settle(&mut self, dt: f32, interval: f32) {
        self.wide = (self.wide - dt * 9.0 * self.wide.max(0.3)).max(0.0);
        self.roll *= (-dt * 10.0).exp();
        self.side *= (-dt * 12.0).exp();
        self.recoil = (self.recoil - dt * 6.0 * self.recoil.max(0.4)).max(0.0);
        self.cycle = (self.cycle - dt / interval.max(0.05)).max(0.0);
    }
}

/// Where the aim goes while a gun fires: each shot climbs, a burst climbs harder and wanders to the sides in a
/// way that can be learned, and what was not pulled down by hand comes back partly by itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct Climb {
    burst: u32,
    since: f32,
    pending: Vec2,
    climbed: f32,
}

/// Seconds without a shot after which a burst begins anew, and after which the aim begins to come back.
const BURST_ENDS: f32 = 0.32;
const COMES_BACK: f32 = 0.15;
/// How much of the climb comes back by itself.
const COMES_BACK_BY: f32 = 0.55;

impl Climb {
    /// A shot that kicks so hard; `seed` tells one gun's way of wandering from another's.
    pub fn shot(&mut self, kick: f32, seed: f32) {
        if self.since > BURST_ENDS { self.burst = 0 }
        self.burst += 1;
        let n = self.burst as f32;
        let up = 1.0 + 0.35 * (n.min(10.0) / 10.0);
        let side = 0.6 * ((n * 0.7 + seed).sin() + 0.5 * (n * 1.9 + seed * 2.3).sin()) * if self.burst < 3 { 0.3 } else { 1.0 };
        let impulse = Vec2::new(side, up) * kick * crate::arsenal::RECOIL_RADIANS;
        self.pending += impulse;
        self.climbed += impulse.y;
        self.since = 0.0;
    }
    /// How far the aim moves in the next `dt` seconds: to the side and up, in radians.
    pub fn step(&mut self, dt: f32) -> Vec2 {
        self.since += dt;
        let mut by = self.pending * (1.0 - (-dt * 28.0).exp());
        self.pending -= by;
        if self.since > COMES_BACK && self.climbed > 0.0 {
            let settle = self.climbed * (1.0 - (-dt * 5.0).exp());
            self.climbed -= settle;
            by.y -= settle * COMES_BACK_BY;
        }
        by
    }
    /// Whoever aims pulled it down by so much themself.
    pub fn pulled(&mut self, down: f32) {
        self.climbed = (self.climbed - down.max(0.0)).max(0.0);
    }
}

/// How far ahead of the eye a gun's rear sight (or optic) sits when aimed: as close as
/// [`EYE_RELIEF`] wants unless some part of it (a stock's comb, a carry handle, a charging
/// handle) would then come nearer the eye than [`NEAR_CLEAR`] inside the view; then just
/// far enough out that it does not. A stock passes below and behind the eye; on screen it
/// must not be cut off by the near plane.
pub fn eye_relief(model: &BlockModel, sight: &SightLine) -> f32 {
    let rotation = Quat::from_rotation_arc(sight.dir(), Vec3::NEG_Z);
    let points: Vec<Vec3> = model
        .parts
        .iter()
        .flat_map(part_points)
        .chain(model.hulls.iter().flat_map(|h| h.points.iter().copied()))
        .map(|p| rotation * (p - sight.rear) * VIEW_SCALE)
        .collect();
    // The widest view the gun can be seen in: the hip field of view on an ultrawide screen.
    let half = (VIEW_DEGREES * 0.5).to_radians().tan();
    let (up, side) = (half * 1.25, half * 2.6);
    let clear = |relief: f32| {
        points.iter().all(|p| {
            let depth = relief - p.z;
            let at = depth.max(0.1);
            depth >= NEAR_CLEAR || p.y.abs() > at * up || p.x.abs() > at * side
        })
    };
    let mut relief = EYE_RELIEF[usize::from(sight.optic)];
    while !clear(relief) && relief < 0.8 {
        relief += 0.005;
    }
    relief
}

/// Where the gun sits fully aimed, in camera space: its sight line (the rear notch and the
/// front post, or the optic's axis) along the camera's forward axis, so the post's tip, the
/// dot or the lens centre is on the screen centre and the barrel runs straight away from
/// the eye, with the rear sight `relief` metres ahead of it (see [`eye_relief`]).
pub fn aimed(sight: &SightLine, relief: f32) -> Placed {
    let turn = Quat::from_rotation_arc(sight.dir(), Vec3::NEG_Z);
    Placed { at: Vec3::new(0.0, 0.0, -relief) - turn * sight.rear * VIEW_SCALE, turn }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{arsenal::{assemble, sight_line}, kit::standard_guns};

    #[test]
    fn a_hand_goes_where_it_is_wanted_without_a_jump() {
        for def in standard_guns() {
            let parts = def.defaults;
            let holds = Holds::of(&def, &parts, &assemble(&def, &parts), &sight_line(&def, &parts));
            for empty in [false, true] {
                let at = |i: usize| { let p = Some(i as f32 / 400.0); let w = works(&def, p, empty, 0.0); (left_hand(&def, &holds, &w, p, empty).place.at, right_hand(&def, &holds, &w, p, empty, 0.0).place.at) };
                for i in 1..400 {
                    // A round that is in the gun is let go of; between two of them the hand comes from below again.
                    let (a, b) = (at(i - 1), at(i));
                    assert!(a.0.distance(b.0) < 0.075 && a.1.distance(b.1) < 0.05, "{} at {i}: {} and {}", def.name, a.0.distance(b.0), a.1.distance(b.1));
                }
            }
        }
    }

    #[test]
    fn a_burst_climbs_and_part_of_it_comes_back() {
        let mut c = Climb::default();
        let mut at = Vec2::ZERO;
        for i in 0..60 { if i % 6 == 0 { c.shot(1.0, 0.4) } at += c.step(1.0 / 60.0) }
        let high = at.y;
        assert!(high > 8.0 * crate::arsenal::RECOIL_RADIANS && at.x.abs() < high * 0.6, "{at}");
        for _ in 0..180 { at += c.step(1.0 / 60.0) }
        assert!(at.y < high * 0.62 && at.y > high * 0.3, "{high} to {}", at.y);
    }

    #[test]
    fn a_kick_dies_away_and_no_two_are_alike() {
        let mut k = Kick::default();
        k.shot(2.0, 1);
        let first = k.roll;
        for _ in 0..180 { k.settle(1.0 / 60.0, 0.2) }
        assert!(k.recoil == 0.0 && k.wide == 0.0 && k.cycle == 0.0 && k.roll.abs() < 1e-4 && k.side.abs() < 1e-4);
        k.shot(2.0, 2);
        assert!((k.roll - first).abs() > 1e-3);
    }

    #[test]
    fn the_left_hand_holds_the_gun_and_not_the_air() {
        for def in standard_guns() {
            let Some(_) = def.frame else { continue };
            let parts = def.defaults;
            let model = assemble(&def, &parts);
            let holds = Holds::of(&def, &parts, &model, &sight_line(&def, &parts));
            if holds.fore.grasp != Grasp::Under { continue }
            let at = holds.fore.place.at;
            let near = model.parts.iter().filter(|p| p.anim != Anim::Mag).flat_map(part_points).any(|p| (p.y - at.y).abs() < 0.02);
            assert!(near, "{}: nothing at {at}", def.name);
            assert!((-0.72..-0.12).contains(&at.z), "{}: {at}", def.name);
        }
    }

    #[test]
    fn the_grip_and_the_trigger_are_where_they_are_built() {
        for def in standard_guns() {
            let Some(frame) = def.frame else { continue };
            for grip in [GripShape::Pistol, GripShape::Raked, GripShape::Thumbhole, GripShape::Wrist, GripShape::Lever] {
                let mut def = def.clone();
                def.frame = Some(crate::arsenal::GunFrame { grip, ..frame });
                let (place, model) = (grip_place(&def), assemble(&def, &def.defaults));
                let inside = |at: Vec3, more: f32| {
                    model.parts.iter().any(|p| ((p.rot.inverse() * (at - p.pos)).abs() - p.size * 0.5).max_element() < more)
                        || model.hulls.iter().any(|h| { let (lo, hi) = h.points.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p))); at.cmpge(lo - more).all() && at.cmple(hi + more).all() })
                };
                assert!(inside(place.at, 0.0), "{} {grip:?}: nothing to hold at {}", def.name, place.at);
                assert!(inside(place.trigger, 0.015), "{} {grip:?}: no trigger at {}", def.name, place.trigger);
            }
        }
    }

    #[test]
    fn no_stock_is_before_the_eye_and_the_rest_is_all_there() {
        for def in standard_guns() {
            let model = assemble(&def, &def.defaults);
            let seen = past_the_cheek(&def, &model);
            if def.shoulder_fired() || def.frame.is_none_or(|f| f.layout != GunLayout::Conventional) { assert_eq!(seen.parts.len(), model.parts.len()); continue }
            let most = |m: &BlockModel| m.parts.iter().map(|p| p.pos.z).fold(f32::MIN, f32::max);
            assert!(most(&seen) < crate::arsenal::back() + CHEEK);
            assert_eq!(seen.parts.iter().filter(|p| p.pos.z < 0.0).count(), model.parts.iter().filter(|p| p.pos.z < 0.0).count(), "{}", def.name);
        }
    }

    #[test]
    fn a_revolver_has_no_slide() {
        let mut pistol = standard_guns()[crate::kit::gun::PISTOL].clone();
        assert!(has_slide(&pistol));
        if let Some(f) = &mut pistol.frame { f.mag = MagShape::Cylinder }
        assert!(!has_slide(&pistol) && works(&pistol, Some(0.88), true, 0.0).slide == Vec3::ZERO);
    }
}
