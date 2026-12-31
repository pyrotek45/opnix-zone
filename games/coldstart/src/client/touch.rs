//! What a hand is laid on, as it looks: what swings, rolls, spins, burns and lies about in pieces; what
//! mirrors show; and what the screen says while somebody dials, plays or writes.

use super::{easel::{Easel, key}, fx::Fx, scene::Shine};
use crate::{
    data::{
        cues::Cue,
        shows::Show,
        touch::{Does, Drawn, Moves, Touchy, WORDS},
        touch_shapes::{is_over, over, pivot, shape, wreckage},
    },
    sim::{
        Game,
        arcade::{FIELD, MARK, MOTH_AT, Round},
        touch::{Fiddle, How, NOTES, State, Touch, sentence, swings, tilts},
        world::chunk_of,
    },
};
use bevy::prelude::*;
use oz_core::{model::{BlockModel, Paint}, noise::smooth};
use oz_engine::canvas::{self, AMBER, BLACK, Canvas, DIM, Ink, LINE, PALE, SHADE, fade};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Metres from which small and big ones are drawn; what is smaller than so many metres is small.
const SMALL_SEEN: f32 = 30.0;
const SEEN: f32 = 75.0;
const SMALL: f32 = 0.3;
/// How much of what it says in the table a television throws into the room: it is one lamp of the room, not the sun.
const LIGHTS_ROOM: f32 = 0.5;
/// Metres from which the screen of a machine moves.
const SCREEN_SEEN: f32 = 16.0;
/// How near to a mirror one sees oneself in it.
const MIRRORED: f32 = 3.6;
/// Seconds of a traffic light's round: how long it stays red, and amber.
const RED_FOR: f32 = 16.0;
const AMBER_FOR: f32 = 3.0;
const ROUND_OF: f32 = 26.0;

/// What is lit without anybody having touched it.
fn always_lit(what: Touchy) -> bool { matches!(what, Touchy::Vending | Touchy::Chandelier | Touchy::Arcade | Touchy::PhoneBox) }

/// How the moving part of it lies just now, seen from its foot.
fn lies(g: &Game, spot: (IVec2, u16), t: &Touch, s: &State, now: f32) -> Transform {
    let row = t.what.row();
    let at = Vec3::from(pivot(t.what));
    let mut tf = Transform::from_translation(at);
    // It goes on until it is put off, or for its time after a hand was on it.
    let goes = s.on || (s.left > 0.0 && matches!(row.does, Does::Moves | Does::Speaks | Does::Shaken) && s.t < row.lasts) || s.t < 0.9 && s.left > 0.0;
    let fades = if s.on { 1.0 } else { (-s.t * 2.2).exp() };
    match row.moves {
        Moves::Shakes if goes => { tf.rotation = Quat::from_rotation_z((s.t * 34.0).sin() * 0.05 * fades) * Quat::from_rotation_x((s.t * 27.0).cos() * 0.03 * fades); tf.translation.y += (s.t * 31.0).sin().abs() * 0.012 * fades }
        Moves::Swings if t.what == Touchy::Swing => tf.rotation = Quat::from_rotation_x(if s.on { swings(s.t) } else if s.left > 0.0 || s.t > 0.0 { (s.t * 1.95).sin() * 0.5 * (-s.t * 0.5).exp() } else { 0.0 }),
        Moves::Swings if t.what == Touchy::Clock => tf.rotation = Quat::from_rotation_z(if goes { (now * PI).sin() * 0.24 } else { 0.0 }),
        Moves::Swings if goes => tf.rotation = Quat::from_rotation_x((s.t * 7.5).sin() * 0.7 * (-s.t * 0.9).exp()),
        Moves::Spins => {
            let turned = match t.what {
                Touchy::Globe if s.left > 0.0 => 14.0 * (1.0 - (-s.t * 0.7).exp()),
                Touchy::Valve if s.left > 0.0 => TAU * smooth((s.t / 1.2).min(1.0)),
                Touchy::Fan if s.on => now * 17.0,
                Touchy::WindPump if s.on => now * 1.5,
                _ => 0.0,
            };
            tf.rotation = if t.what == Touchy::Globe { Quat::from_rotation_z(-0.4) * Quat::from_rotation_y(turned) } else { Quat::from_rotation_z(turned) };
        }
        Moves::Tips => match t.what {
            Touchy::SeeSaw => tf.rotation = Quat::from_rotation_x(tilts(s.on, g.other_end(spot, t), g.clock)),
            Touchy::Mat => { let k = if s.on { smooth((s.t * 4.0).min(1.0)) } else { 0.0 }; tf.rotation = Quat::from_rotation_x(-1.9 * k); tf.translation += Vec3::new(0.0, 0.2, -0.16) * k }
            Touchy::RedBook => tf.rotation = Quat::from_rotation_x(if s.on { 0.7 * smooth((s.t * 3.0).min(1.0)) } else { 0.0 }),
            _ if goes => { let k = (s.t * PI / row.lasts).sin().max(0.0); tf.translation.y += 0.35 * k; tf.rotation = Quat::from_rotation_z(0.5 * k) }
            _ => {}
        },
        _ => {}
    }
    // A quarter for every hand that turned it, not all at once.
    let turned = |s: &State| (f32::from(s.turn) - 1.0 + smooth((s.t * 2.5).min(1.0))) * FRAC_PI_2;
    match t.what {
        Touchy::Picture => { let askew = ((t.look % 5) as f32 - 2.0) * 0.05 + 0.03; tf.rotation = Quat::from_rotation_z(if s.turn % 2 == 1 { askew * (1.0 - smooth((s.t * 2.0).min(1.0))) } else { askew }) }
        Touchy::Gnome | Touchy::Scarecrow if s.turn > 0 => tf.rotation = Quat::from_rotation_y(turned(s)),
        _ => {}
    }
    // What has rolled, or lies on its side.
    let flat = Vec3::new(s.off.x, 0.0, s.off.z);
    if row.does == Does::Rolls || row.others == Does::Rolls || row.hit == Does::Rolls {
        if flat.length() > 0.02 {
            let dir = Quat::from_rotation_y(-t.yaw) * flat.normalize();
            let heading = Quat::from_rotation_y(dir.x.atan2(dir.z));
            let rolled = |wide: f32| flat.length() / wide;
            tf.rotation = match t.what {
                Touchy::Trolley => heading,
                Touchy::Tyre => heading * Quat::from_rotation_x(rolled(0.33)),
                Touchy::Barrel | Touchy::Can => { let wide = if t.what == Touchy::Can { 0.045 } else { 0.3 }; tf.translation.y = wide; heading * Quat::from_rotation_x(rolled(wide)) * Quat::from_rotation_z(FRAC_PI_2) }
                Touchy::Doll => { tf.translation.y = 0.09; heading * Quat::from_rotation_x(FRAC_PI_2) }
                _ => heading * Quat::from_rotation_x(rolled(0.13)),
            };
        }
        tf.translation += Quat::from_rotation_y(-t.yaw) * s.off;
    }
    tf
}

/// The same for what fell over: how it lies there. Nothing, if there is only rubble.
fn fell(what: Touchy, s: &State) -> Option<Transform> {
    let k = smooth((s.t * 2.4).min(1.0));
    Some(match what {
        Touchy::DustBin => Transform::from_xyz(0.0, 0.26 * k, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2 * k)),
        Touchy::Vending => Transform::from_xyz(0.0, 0.05, 0.36).with_rotation(Quat::from_rotation_x(1.36 * k)) * Transform::from_xyz(0.0, 0.0, -0.36),
        Touchy::Picture => Transform::from_xyz(0.0, 1.55 - 1.26 * k * k, 0.03 + 0.12 * k).with_rotation(Quat::from_rotation_z(0.5 * k) * Quat::from_rotation_x(-0.24 * k)),
        _ => return None,
    })
}

/// Which light of a traffic light is lit: 0 is red, 1 amber, 2 green.
fn phase(t: f32) -> usize { let t = t.rem_euclid(ROUND_OF); if t < RED_FOR { 0 } else if t < RED_FOR + AMBER_FOR { 1 } else { 2 } }

/// Draws whatever of it is not part of the land.
#[allow(clippy::too_many_arguments)]
pub fn draw(g: &Game, easel: &mut Easel, meshes: &mut Assets<Mesh>, shines: &mut Vec<Shine>, fx: &mut Fx, eye: Vec3, dt: f32, now: f32) {
    let here = chunk_of(eye);
    for x in -1..=1 { for z in -1..=1 {
        let c = here + IVec2::new(x, z);
        let Some(chunk) = g.places.made.get(&c) else { continue };
        for (n, t) in chunk.touches.iter().enumerate() {
            let row = t.what.row();
            let far = t.foot.distance(eye);
            if far > if row.wide <= SMALL { SMALL_SEEN } else { SEEN } { continue }
            let spot = (c, n as u16);
            let s = g.touch_state(spot);
            let id = |what: &'static str| key((what, c.x, c.y, n));
            let foot = Transform::from_translation(t.foot).with_rotation(Quat::from_rotation_y(t.yaw));
            let small = row.wide <= SMALL;
            if row.drawn == Drawn::Live && !t.twin {
                let look = key(("touch", t.what, t.look));
                let at = if s.broken { fell(t.what, &s) } else { Some(lies(g, spot, t, &s, now)) };
                match at {
                    Some(at) if t.what == Touchy::Curtain => {
                        // Two halves, that are drawn aside.
                        let k = if s.on { 1.0 - 0.66 * smooth((s.t * 2.2).min(1.0)) } else if s.left > 0.0 { 0.34 + 0.66 * smooth((s.t * 2.2).min(1.0)) } else { 1.0 };
                        for (half, side, turned) in [("left", -0.7, 0.0), ("right", 0.7, PI)] {
                            easel.put(meshes, id(half), look, foot * at * Transform { translation: Vec3::new(side, 0.0, 0.0), rotation: Quat::from_rotation_y(turned), scale: Vec3::new(k, 1.0, 1.0) }, || shape(t.what, t.look));
                        }
                    }
                    Some(at) if small => easel.light(meshes, id("touch"), look, foot * at, || shape(t.what, t.look)),
                    Some(at) => easel.put(meshes, id("touch"), look, foot * at, || shape(t.what, t.look)),
                    None if t.what == Touchy::Chandelier => {
                        let floor = g.places.support(t.foot - Vec3::Y * 1.4, 0.2, 0.0);
                        // It falls the way things do.
                        let y = (t.foot.y - 0.5 - 0.5 * 16.0 * s.t * s.t).max(floor + 0.24);
                        easel.put(meshes, id("touch"), look, Transform::from_xyz(t.foot.x, y, t.foot.z).with_rotation(Quat::from_rotation_z(if y > floor + 0.3 { 0.0 } else { 0.4 })), || shape(t.what, t.look));
                    }
                    // Picked, or gone up in smoke.
                    None if matches!(row.does, Does::Picks) || row.hit == Does::Bursts => {}
                    None => easel.light(meshes, id("rubble"), key(("rubble", t.what)), foot, || wreckage(t.what)),
                }
            }
            if s.broken { continue }
            if is_over(t.what, s.on) {
                let mut at = foot;
                if t.what == Touchy::MusicBox { at.rotation *= Quat::from_rotation_y(now * 2.4) }
                easel.light(meshes, id("over"), key(("over", t.what, t.look)), at, || over(t.what, t.look, true).unwrap_or_default());
            }
            let aim = t.aim();
            match t.what {
                Touchy::Signals => {
                    let on = if s.on { phase(s.t) } else { (now * 0.8).fract().round() as usize * 9 + 1 };
                    if on < 3 {
                        let (y, paint, rgb) = [(3.0, Paint::Red, [1.0, 0.12, 0.08]), (2.75, Paint::Glow, [1.0, 0.6, 0.15]), (2.5, Paint::Aether, [0.2, 1.0, 0.6])][on];
                        let at = foot * Transform::from_xyz(0.0, y, 0.23);
                        easel.light(meshes, id("lit"), key(("lit", on)), at, move || BlockModel::new().cylinder(paint, [0.0; 3], [0.16, 0.025, 0.16]).rotated([90.0, 0.0, 0.0]).cylinder(Paint::Glow, [0.0, 0.0, 0.008], [0.07, 0.02, 0.07]).rotated([90.0, 0.0, 0.0]));
                        shines.push(Shine { at: foot * Vec3::new(0.0, y, 0.6), rgb, power: 0.45, reach: 9.0 });
                    }
                }
                Touchy::Arcade if far < SCREEN_SEEN => screen(easel, meshes, &id, foot, t.look % 2 == 1, now),
                Touchy::Hydrant if s.on => for k in 0..3 { let a = now * 9.0 + k as f32 * 2.1; fx.mote(foot * Vec3::new(a.sin() * 0.2, 0.7 + (a * 3.0).sin().abs() * 1.1, a.cos() * 0.2), [0.45, 0.65, 0.9], dt * 40.0); fx.dust(foot * Vec3::new(a.sin() * 0.7, 0.15, a.cos() * 0.7), 0.2, dt * 8.0) },
                Touchy::Extinguisher if s.on => fx.smoke(foot * Vec3::new(0.0, 0.9, 0.5 + s.t * 0.3), 0.55, 0.02, dt * 26.0),
                Touchy::Valve if s.on => fx.smoke(foot * Vec3::new(0.0, 0.9, 0.2), 0.3, 0.04, dt * 14.0),
                Touchy::Jukebox | Touchy::MusicBox | Touchy::NumberRadio | Touchy::Radio if s.on => fx.mote(aim + Vec3::new((now * 3.0).sin() * 0.3, 0.3, 0.0), [1.0, 0.7, 0.5], dt * 3.0),
                Touchy::Candle | Touchy::GraveLight if s.on => fx.mote(aim + Vec3::Y * 0.1, [1.0, 0.6, 0.2], dt * 1.2),
                _ => {}
            }
            let Some((rgb, power, reach)) = row.glow.filter(|_| s.on || always_lit(t.what)).or((t.what == Touchy::PhoneBox).then_some(([1.0, 0.9, 0.7], 0.35, 5.0))) else { continue };
            if t.what == Touchy::Signals { continue }
            // What is on the screen is what lights the room.
            if t.what == Touchy::Television { let (rgb, k) = super::tv::light(Show::on(s.turn), g.clock); shines.push(Shine { at: t.out(Vec3::new(-0.06, 0.8, 0.75)), rgb, power: power * k * LIGHTS_ROOM, reach }); continue }
            // Flames breathe, tubes stutter, screens flicker.
            let k = match row.moves { Moves::Burns => 0.86 + 0.14 * (now * 11.0 + n as f32).sin() * (now * 7.3).sin(), Moves::Lights => 0.8 + 0.2 * (now * 5.0).sin(), Moves::Screen => 0.75 + 0.25 * (now * 13.0 + n as f32).sin() * (now * 3.1).sin(), _ => 1.0 };
            shines.push(Shine { at: aim + Quat::from_rotation_y(t.yaw) * Vec3::Z * if matches!(row.moves, Moves::Burns) { 0.0 } else { 0.35 }, rgb, power: power * k, reach });
        }
    } }
}

/// What the machine shows while nobody plays: the moth, or the train.
fn screen(easel: &mut Easel, meshes: &mut Assets<Mesh>, id: &impl Fn(&'static str) -> u64, foot: Transform, train: bool, now: f32) {
    let mut dot = |name: &'static str, x: f32, y: f32, w: f32, h: f32, paint: Paint| {
        easel.light(meshes, id(name), key(("dot", paint as u16)), foot * Transform { translation: Vec3::new(x, 1.36 + y, 0.13), rotation: Quat::IDENTITY, scale: Vec3::new(w, h, 1.0) }, || BlockModel::new().cube(paint, [0.0; 3], [1.0, 1.0, 0.006]));
    };
    if train {
        let x = ((now * 0.35).fract() * 1.3).min(1.0) * 0.4 - 0.2;
        dot("one", x, -0.05, 0.12, 0.05, Paint::Glow);
        dot("two", 0.2, 0.03, 0.012, 0.2, Paint::Red);
        dot("three", 0.0, -0.1, 0.5, 0.01, Paint::Aether);
    } else {
        let x = 0.25 - (now * 0.3).fract() * 0.5;
        dot("one", -0.14, (now * 2.6).sin() * 0.06, 0.035, 0.03, Paint::Glow);
        dot("two", x, 0.15, 0.03, 0.12, Paint::Aether);
        dot("three", x, -0.13, 0.03, 0.14, Paint::Aether);
    }
}

/// The mirror one stands before, and how one is seen in it: as half of oneself on the glass, which is just
/// what a mirror shows. How far a wave has got, if one has touched it.
pub fn reflection(g: &Game) -> Option<(Transform, f32)> {
    let me = g.hero.at;
    let (spot, t) = g.touches_near(me + Vec3::Y * 1.4, MIRRORED).into_iter().find(|(s, t)| t.what == Touchy::Mirror && !g.touch_state(*s).broken && (Quat::from_rotation_y(-t.yaw) * (me - t.foot)).z > 0.2)?;
    let s = g.touch_state(spot);
    let by = Quat::from_rotation_y(-t.yaw) * (me - t.foot);
    // It stands across from one: as far aside as one stands oneself, as long as the glass goes.
    let x = (by.x * 0.5).clamp(-0.12, 0.12);
    let at = Transform::from_translation(t.out(Vec3::new(x, 1.02, 0.056))).with_rotation(Quat::from_rotation_y(t.yaw + PI)).with_scale(Vec3::new(0.48, 0.48, 0.012));
    Some((at, if s.left > 0.0 { s.t } else { f32::MAX }))
}

/// Pieces, and what the hand feels of it. How strongly.
pub fn happens(fx: &mut Fx, what: Touchy, at: Vec3, how: How, on: bool, broken: bool) -> (f32, f32) {
    let row = what.row();
    if broken && how != How::Rests {
        let paints: &[Paint] = match what { Touchy::Gnome => &[Paint::Red, Paint::Cream, Paint::Teal], Touchy::Hollow => &[Paint::Cream, Paint::Brick, Paint::Sage], Touchy::Flowers | Touchy::Crop | Touchy::Mushrooms => &[Paint::Leaf], Touchy::DustBin | Touchy::Vending => &[Paint::Iron, Paint::Dark, Paint::Coral], _ => &[Paint::Haze, Paint::Tile, Paint::White] };
        fx.pieces(at, Vec3::Y * 1.6, if matches!(row.does, Does::Picks) { 3 } else { 12 }, 0.09, paints, false);
        fx.dust(at, 0.5, 4.0);
        if matches!(what, Touchy::LampPost | Touchy::Neon | Touchy::MotelSign | Touchy::Chandelier | Touchy::Fan | Touchy::Signals) { fx.sparks(at, Vec3::Y, 22, [1.0, 0.8, 0.4], 4.0); fx.flash(at, [1.0, 0.85, 0.6], 2.0, 0.14) }
        return (0.25, 0.4);
    }
    match (what, how) {
        (_, How::Rests | How::Rises | How::Sat(_)) => (0.0, 0.0),
        (_, How::Note(n)) => { fx.mote(at + Vec3::Y * (0.3 + NOTES[usize::from(n) % NOTES.len()] * 0.3), [1.0, 0.75, 0.4], 2.0); (0.0, 0.2) }
        (Touchy::Television | Touchy::Fuses | Touchy::Neon | Touchy::MotelSign, _) => { fx.sparks(at, Vec3::Y, 5, [0.7, 0.85, 1.0], 1.6); (0.1, 0.2) }
        (Touchy::Candle | Touchy::GraveLight | Touchy::OldLamp, _) if on => { fx.flash(at, [1.0, 0.7, 0.3], 1.0, 0.2); (0.0, 0.15) }
        (Touchy::Tree, _) => { fx.pieces(at + Vec3::Y * 1.6, Vec3::NEG_Y * 0.5, 7, 0.06, &[Paint::Leaf, Paint::Snow], false); (0.0, 0.0) }
        (Touchy::Shard, _) => { fx.sparks(at, Vec3::Y, 8, [0.6, 1.0, 0.9], 2.0); (0.0, 0.3) }
        (Touchy::Plant, How::Other) | (Touchy::Tub, How::Other) | (Touchy::Toilet, How::Other) | (Touchy::Cooler, _) => { fx.pieces(at, Vec3::Y, 5, 0.03, &[Paint::Haze], false); (0.0, 0.1) }
        (_, How::Struck) => { fx.sparks(at, Vec3::Y, 4, [1.0, 0.8, 0.5], 2.0); (0.0, 0.1) }
        _ if row.cue == Cue::Clang || row.cue == Cue::Blast => { fx.dust(at, 0.3, 2.0); (0.12, 0.3) }
        _ => (0.0, 0.12),
    }
}

/// One found: light goes up, for whoever is there.
pub fn secret(fx: &mut Fx, at: Vec3, near: bool) {
    fx.hoop(at, Vec3::Y, if near { 7.0 } else { 3.0 }, 0.9, [3.2, 2.2, 0.8]);
    fx.flash(at, [1.0, 0.8, 0.45], 4.0, 0.6);
    for i in 0..4 { fx.rises(at + Vec3::Y * (i as f32 * 0.4 - 0.8), [1.0, 0.78, 0.35]) }
}

// ---- What the screen says ----

/// What the hands are at, in the middle of the screen. The texts with button names are ready to be shown.
pub fn hud(c: &mut Canvas, g: &Game, (mx, my): (i32, i32), names: &dyn Fn(&str) -> String, now: f32) {
    let Some(f) = &g.fiddle else { return };
    match f {
        Fiddle::Digits { put, need, digit, spot } => {
            let what = g.touch(*spot).map_or("", |t| t.what.row().name);
            let (wide, left) = (*need as i32 * 26, mx - *need as i32 * 13);
            c.plate(mx - 116, my + 12, 232, 82, SHADE, LINE);
            c.centred(mx, my + 18, 1, DIM, what);
            for i in 0..*need {
                let x = left + i as i32 * 26;
                let on = i == put.len();
                c.plate(x + 1, my + 36, 23, 24, [22, 20, 26, 255], if on { AMBER } else { LINE });
                let n = put.get(i).copied().or(on.then_some(*digit));
                if let Some(n) = n { c.centred(x + 13, my + 42, 2, if on { AMBER } else { PALE }, &n.to_string()) }
                if on {
                    // What it is turned with.
                    for k in 0..4 { c.rect(x + 12 - k, my + 30 + k, 1 + k * 2, 1, AMBER); c.rect(x + 12 - k, my + 65 - k, 1 + k * 2, 1, AMBER) }
                }
            }
            let _ = wide;
            c.centred(mx, my + 78, 1, DIM, &names("{walk} TURN   {use} SET   {dodge} LET IT BE"));
        }
        Fiddle::Notes { played, .. } => {
            c.plate(mx - 116, my + 8, 232, 106, SHADE, LINE);
            let lit = played.last().filter(|_| g.fiddled > 0.0);
            for (n, dx, dy, word) in [(0_u8, 0, -18, "HIGH"), (1, -38, 0, "WARM"), (2, 38, 0, "BRIGHT"), (3, 0, 18, "LOW")] {
                let on = lit == Some(&n);
                c.plate(mx + dx - 18, my + 38 + dy - 7, 36, 15, if on { AMBER } else { [34, 30, 38, 255] }, LINE);
                c.centred(mx + dx, my + 38 + dy - 3, 1, if on { BLACK } else { PALE }, word);
            }
            // What was played: higher notes stand higher.
            for (i, n) in played.iter().enumerate() { let y = my + 88 - [9, 3, 6, 0][usize::from(*n) % 4]; c.rect(mx - 66 + i as i32 * 11, y, 7, 3, if i + 1 == played.len() { AMBER } else { PALE }) }
            c.centred(mx, my + 100, 1, DIM, &names("{walk} PLAY   {use} ENOUGH"));
        }
        Fiddle::Words { picks, row, .. } => {
            c.plate(mx - 130, my + 6, 260, 92, SHADE, LINE);
            c.centred(mx, my + 12, 1, DIM, "WITH A BIT OF CHALK");
            for (i, words) in WORDS.iter().enumerate() {
                let on = i == *row;
                let y = my + 28 + i as i32 * 14;
                let word = words[usize::from(picks[i]) % words.len()];
                if on { c.rect(mx - 90, y - 3, 180, 13, fade(AMBER, 0.22)); c.text(mx - 100, y, 1, AMBER, "<"); c.right(mx + 100, y, 1, AMBER, ">") }
                c.centred(mx, y, 1, if on { AMBER } else if i < *row { PALE } else { DIM }, if word.is_empty() { "-" } else { word });
            }
            c.centred(mx, my + 72, 1, PALE, &sentence(*picks));
            c.centred(mx, my + 85, 1, DIM, &names("{walk} CHOOSE   {use} WRITE   {dodge} LET IT BE"));
        }
        Fiddle::Plays { round, spot } => machine(c, g, round, g.touch(*spot).map_or(0, |t| t.look as u8 % 2), (mx, my), names, now),
    }
}

/// The screen of the machine, close by.
fn machine(c: &mut Canvas, g: &Game, r: &Round, game: u8, (mx, my): (i32, i32), names: &dyn Fn(&str) -> String, now: f32) {
    /// How big one dot of the field is.
    const DOT: f32 = 4.0;
    const INK: Ink = [112, 238, 196, 255];
    const LOW: Ink = [38, 92, 84, 255];
    let (w, h) = ((FIELD.0 * DOT) as i32, (FIELD.1 * DOT) as i32);
    let (x0, y0) = (mx - w / 2, my - h / 2 - 8);
    c.plate(x0 - 12, y0 - 24, w + 24, h + 56, [44, 36, 58, 255], AMBER);
    c.rect(x0, y0, w, h, [8, 16, 20, 255]);
    let px = |x: f32, y: f32| (x0 + (x * DOT) as i32, y0 + (y * DOT) as i32);
    let mut dot = |x: f32, y: f32, wide: f32, tall: f32, ink: Ink| {
        // Nothing is drawn beside the glass.
        let (a, b) = (x.max(0.0), (x + wide).min(FIELD.0));
        let (t, u) = (y.max(0.0), (y + tall).min(FIELD.1));
        if b > a && u > t { let (p, q) = px(a, t); c.rect(p, q, ((b - a) * DOT) as i32, ((u - t) * DOT) as i32, ink) }
    };
    if r.game == 0 {
        for (x, gap, _) in &r.walls { let half = 9.5; dot(x - 2.0, 0.0, 4.0, gap - half, LOW); dot(x - 2.5, gap - half - 1.5, 5.0, 1.5, INK); dot(x - 2.0, gap + half, 4.0, FIELD.1, LOW); dot(x - 2.5, gap + half, 5.0, 1.5, INK) }
        let up = r.pace < 0.0;
        dot(MOTH_AT - 1.0, r.at - 1.0, 2.0, 2.0, AMBER);
        for side in [-1.0_f32, 1.0] { dot(MOTH_AT + side * 2.0 - 1.0, r.at + if up { 0.5 } else { -2.0 }, 2.0, 1.5, PALE) }
        dot(FIELD.0 - 5.0, 3.0, 2.0, 2.0, AMBER);
    } else {
        for i in 0..16 { dot(i as f32 * 4.0, 34.0, 2.0, 1.0, LOW) }
        dot(0.0, 33.0, FIELD.0, 0.6, LOW);
        // The lamp to stop at.
        dot(MARK - 0.4, 16.0, 0.8, 17.0, LOW);
        dot(MARK - 1.5, 13.0, 3.0, 3.0, if r.brakes { AMBER } else if (now * 4.0).fract() < 0.5 { AMBER } else { LOW });
        dot(r.at - 14.0, 26.0, 14.0, 6.0, INK);
        dot(r.at - 5.0, 22.5, 4.0, 3.5, INK);
        dot(r.at - 0.8, 27.5, 0.8, 2.0, AMBER);
        for i in 0..3 { dot(r.at - 12.5 + i as f32 * 4.0, 32.0, 2.0, 1.4, PALE) }
        if r.brakes && r.pace > 0.0 { for i in 0..3 { dot(r.at - 12.0 + i as f32 * 4.0 - (now * 20.0).fract() * 2.0, 33.0, 0.8, 0.8, AMBER) } }
    }
    // Lines across the glass.
    for y in (0..h).step_by(4) { c.rect(x0, y0 + y, w, 1, [0, 0, 0, 70]) }
    c.text(x0, y0 - 16, 1, AMBER, r.name());
    let (who, best) = g.best_at(game);
    c.right(x0 + w, y0 - 16, 1, DIM, &format!("BEST: {who} {best}"));
    c.centred(mx, y0 + 6, 2, PALE, &r.score.to_string());
    if r.over { c.rect(mx - 60, my - 22, 120, 26, fade(BLACK, 0.8)); c.centred(mx, my - 14, 1, AMBER, if r.score > 0 { "IT IS OVER. AGAIN?" } else { "OH." }) }
    c.centred(mx, y0 + h + 7, 1, PALE, r.about());
    c.centred(mx, y0 + h + 19, 1, DIM, &names("{use} OR {fire}   {dodge} LEAVE"));
    debug_assert!(canvas::width(r.about()) < w);
}
