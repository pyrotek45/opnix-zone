//! Every way somebody on two legs moves, side by side: `COLDSTART_SHOW=poses:n` shows the nth of them from the
//! front, the side and between, at eight moments; `poses:n,v` that one and the two after it from one side (0 to 3).
//! The tests go through the same ones at every sixtieth of a second.

use super::{Play, actors::body, easel::{Easel, key}, pastimes, poses::{self, Falls, Grips, Hands, Held, Mag, Moves, Swing}, props, scene::Shine, treads::{Goes, Tread}};
use crate::data::{blades::{BladeKind, Path}, bodies::{self, Body}, foes::Kind, guns::{Gun, GunKind, GunSeed}, rig, stuff::{Rare, Stuff}};
use bevy::prelude::*;
use oz_core::{model::{BlockModel, Paint}, rng::Rng};
use std::f32::consts::PI;

/// Pictures a second these are worked out at.
pub const RATE: f32 = 60.0;
/// How many moments are side by side, and metres from one to the next, across and up.
const MOMENTS: usize = 8;
const ACROSS: f32 = 1.5;
const UP: f32 = 2.45;
/// Metres above the ground they are shown at, away from everything.
const HIGH: f32 = 60.0;

/// What is held, for whoever draws it.
#[derive(Clone)]
pub enum Thing { Nothing, Gun(Box<Gun>), Blade(BladeKind), Stuff(Stuff) }

/// One way to move, from beginning to end.
pub struct Motion {
    pub name: String,
    pub body: Body,
    pub thing: Thing,
    /// What that looks like, for the tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub model: BlockModel,
    pub seconds: f32,
    /// The soles are on the ground, and stay where they are while they bear.
    #[cfg_attr(not(test), allow(dead_code))]
    pub treads: bool,
    /// How it is at a moment, and where whoever does it is by then.
    #[allow(clippy::type_complexity)]
    pub at: Box<dyn Fn(f32) -> (Held, Vec3) + Send + Sync>,
}

/// A gun of each kind, always the same one.
pub fn gun(kind: GunKind) -> Gun {
    let mut rng = Rng::new(7);
    loop { let s = GunSeed::of(&mut rng, 6, Rare::Good); if s.kind == kind { return s.build() } }
}
/// One that is fired from on top of the shoulder. Nobody makes such a one yet.
fn tube() -> Gun {
    let mut g = gun(GunKind::Launcher);
    g.def.mode = oz_core::arsenal::FireMode::Projectile { speed: 60.0, gravity: 0.0 };
    g.seed.seed ^= 1;
    g
}
const GUNS: [GunKind; 11] = [GunKind::Pistol, GunKind::Revolver, GunKind::Smg, GunKind::Rifle, GunKind::Burst, GunKind::Lever, GunKind::Shotgun, GunKind::Double, GunKind::Sniper, GunKind::Lmg, GunKind::Launcher];

fn only(stance: bodies::Stance) -> Held { Held { stance, thing: None, palms: [None; 2], mag: Mag::In } }

/// Goes that way (to the right, ahead) for so long, turning so fast, over level ground.
fn going(way: Vec2, turns: f32, low: f32, home: &[Vec2; 2], t: f32) -> (Moves, Vec3) {
    let mut tread = Tread::default();
    let (mut at, mut yaw) = (Vec3::ZERO, 0.0_f32);
    let strafes = poses::strafes(way);
    let dt = 1.0 / RATE;
    // It has been going for a while already, a whole number of pictures ago.
    for _ in 0..(t * RATE).round() as usize + 90 {
        at += Quat::from_rotation_y(yaw) * Vec3::new(way.x, 0.0, -way.y) * dt;
        yaw += turns * dt;
        tread.goes(&Goes { at, yaw, legs: 1.0, home: *home, aloft: false, drags: 0.0, borne: Vec3::ZERO }, |_| 0.0, dt);
    }
    let mut soles = poses::soles(&tread, at, yaw, 1.0);
    for s in &mut soles { s.yaw += strafes }
    (Moves { tread, soles, runs: tread.runs(1.0), low, heads: way, pitch: 0.0, strafes, dodges: None, now: t }, Quat::from_rotation_y(-yaw) * at)
}

/// A leap, up and down again.
fn leaps(t: f32) -> (Moves, Vec3) {
    let mut tread = Tread::default();
    let (mut at, mut up, dt) = (Vec3::ZERO, 0.0_f32, 1.0 / RATE);
    for n in 0..(t * RATE).round() as usize + 10 {
        if n == 12 { up = 5.4 }
        if up != 0.0 || at.y > 0.0 { up -= 15.0 * dt; at.y += up * dt; if at.y <= 0.0 { at.y = 0.0; up = 0.0 } }
        tread.goes(&Goes { at, yaw: 0.0, legs: 1.0, home: poses::EASY, aloft: at.y > 0.0, drags: 0.0, borne: Vec3::ZERO }, |_| 0.0, dt);
    }
    (Moves { tread, soles: poses::soles(&tread, at, 0.0, 1.0), ..Moves::stands(&poses::EASY, t) }, at)
}

/// Blows that are looked at, by the line in what each kind can do; one there is no line for is the way it is thrown back.
const STRIKES: [(Kind, u8); 14] = [(Kind::Husk, 0), (Kind::Husk, 1), (Kind::Husk, NO_BLOW), (Kind::Runner, 0), (Kind::Runner, 1), (Kind::Boiler, 0), (Kind::Boiler, 1), (Kind::Screamer, 0), (Kind::Warden, 0), (Kind::Warden, 1), (Kind::Hauler, 0), (Kind::Usher, 0), (Kind::Nurse, 0), (Kind::Doorman, 0)];
const NO_BLOW: u8 = 200;

/// All of them.
pub fn all() -> Vec<Motion> {
    let person = || bodies::person(1, 1);
    let mut out: Vec<Motion> = Vec::new();
    let mut with = |name: String, body: Body, thing: Thing, seconds: f32, treads: bool, at: Box<dyn Fn(f32) -> (Held, Vec3) + Send + Sync>| { let model = match &thing { Thing::Gun(g) => props::gun(g), Thing::Blade(k) => props::blade(*k, Rare::Good), _ => BlockModel::new() }; out.push(Motion { name, body, thing, model, seconds, treads, at }) };
    // ---- With a gun ----
    for (kind, g) in GUNS.into_iter().map(|k| (format!("{k:?}"), gun(k))).chain([("tube".to_string(), tube())]) {
        let b = person();
        let grips = Grips::of(&g);
        // From low ready up to the shoulder, looking up and down, one shot, and down again.
        with(format!("{kind} aims"), person(), Thing::Gun(Box::new(g)), 2.4, true, Box::new(move |t| {
            let aim = (t * 4.0).min(1.0) * ((2.4 - t) * 4.0).clamp(0.0, 1.0);
            let m = Moves { pitch: (t * 2.6).sin() * 0.7, ..Moves::stands(&poses::BRACED, t) };
            let kick = if t > 1.2 { (-(t - 1.2) * 14.0).exp() } else { 0.0 };
            (poses::upright(&b, &m, &Hands::Gun { gun: &grips, aim, reload: None, kick, to: None, drawn: 1.0 }), Vec3::ZERO)
        }));
    }
    for kind in [Some(GunKind::Rifle), Some(GunKind::Pistol), Some(GunKind::Shotgun), None] {
        let (b, g) = (person(), kind.map_or_else(tube, gun));
        let kind = kind.map_or("tube".to_string(), |k| format!("{k:?}"));
        let grips = Grips::of(&g);
        with(format!("{kind} is filled"), person(), Thing::Gun(Box::new(g)), 2.0, true, Box::new(move |t| (poses::upright(&b, &Moves::stands(&poses::BRACED, t), &Hands::Gun { gun: &grips, aim: 0.0, reload: Some(t / 2.0), kick: 0.0, to: None, drawn: 1.0 }), Vec3::ZERO)));
    }
    for (kind, way, low, name) in [(GunKind::Rifle, Vec2::new(0.0, 7.0), 0.0, "runs"), (GunKind::Pistol, Vec2::new(0.0, 7.0), 0.0, "runs"), (GunKind::Launcher, Vec2::new(0.0, 6.0), 0.0, "runs"), (GunKind::Rifle, Vec2::new(0.0, 2.4), 0.0, "walks"), (GunKind::Rifle, Vec2::new(0.0, 2.2), 1.0, "creeps")] {
        let (b, g) = (person(), gun(kind));
        let grips = Grips::of(&g);
        with(format!("{kind:?} {name}"), person(), Thing::Gun(Box::new(g)), 1.0, true, Box::new(move |t| { let (m, at) = going(way, 0.0, low, &poses::EASY, t); (poses::upright(&b, &m, &Hands::Gun { gun: &grips, aim: 0.0, reload: None, kick: 0.0, to: None, drawn: 1.0 }), at) }));
    }
    // ---- With nothing ----
    for (name, way, turns, low) in [("walks", Vec2::new(0.0, 1.5), 0.0, 0.0), ("strides", Vec2::new(0.0, 3.2), 0.0, 0.0), ("jogs", Vec2::new(0.0, 5.4), 0.0, 0.0), ("runs", Vec2::new(0.0, 8.2), 0.0, 0.0), ("goes backward", Vec2::new(0.0, -2.6), 0.0, 0.0), ("goes sideways", Vec2::new(3.0, 0.0), 0.0, 0.0), ("goes aslant", Vec2::new(-3.4, 3.4), 0.0, 0.0), ("creeps", Vec2::new(0.0, 2.2), 0.0, 1.0), ("turns", Vec2::ZERO, 2.2, 0.0)] {
        let b = person();
        with(name.into(), person(), Thing::Nothing, 1.2, turns == 0.0, Box::new(move |t| { let (m, at) = going(way, turns, low, &poses::EASY, t); (poses::upright(&b, &m, &Hands::Free), at) }));
    }
    { let b = person(); with("leaps".into(), person(), Thing::Nothing, 1.1, false, Box::new(move |t| { let (m, at) = leaps(t); (poses::upright(&b, &m, &Hands::Free), at) })) }
    { let b = person(); with("dodges".into(), person(), Thing::Nothing, 0.42, false, Box::new(move |t| { let m = Moves { heads: Vec2::X, dodges: Some(t / 0.42), ..Moves::stands(&poses::EASY, t) }; (poses::upright(&b, &m, &Hands::Free), Vec3::ZERO) })) }
    // ---- With a blade ----
    for (kind, path) in [(BladeKind::Machete, Path::Right), (BladeKind::Machete, Path::Left), (BladeKind::Pipe, Path::Over), (BladeKind::Mirror, Path::Up), (BladeKind::Knife, Path::Thrust), (BladeKind::Machete, Path::Spin), (BladeKind::Bat, Path::Right), (BladeKind::Bat, Path::Left), (BladeKind::FireAxe, Path::Over), (BladeKind::Sledge, Path::Slam), (BladeKind::FireAxe, Path::Up), (BladeKind::Rebar, Path::Thrust), (BladeKind::Rebar, Path::Spin)] {
        let b = person();
        let (wind, rest) = (0.24, 0.44);
        with(format!("{kind:?} {path:?}"), person(), Thing::Blade(kind), wind + rest, true, Box::new(move |t| (poses::upright(&b, &Moves::stands(&poses::BRACED, t), &Hands::Blade { kind, blow: Some(Swing { path, t, wind, rest, heavy: false }), guard: 0.0, drawn: 1.0 }), Vec3::ZERO)));
    }
    for kind in [BladeKind::Pipe, BladeKind::FireAxe, BladeKind::Rebar] {
        let b = person();
        with(format!("{kind:?} is drawn and stops a blow"), person(), Thing::Blade(kind), 1.6, true, Box::new(move |t| (poses::upright(&b, &Moves::stands(&poses::BRACED, t), &Hands::Blade { kind, blow: None, guard: ((t - 0.6) * 5.0).clamp(0.0, 1.0) * ((1.5 - t) * 5.0).clamp(0.0, 1.0), drawn: (t * 3.0).min(1.0) }), Vec3::ZERO)));
        let b = person();
        with(format!("{kind:?} runs"), person(), Thing::Blade(kind), 0.8, true, Box::new(move |t| { let (m, at) = going(Vec2::new(0.0, 7.0), 0.0, 0.0, &poses::EASY, t); (poses::upright(&b, &m, &Hands::Blade { kind, blow: None, guard: 0.0, drawn: 1.0 }), at) }));
    }
    // ---- With the hands ----
    for (name, thing, seconds) in [("throws", Thing::Stuff(Stuff::Firebomb), 0.8), ("eats", Thing::Stuff(Stuff::Tin), 1.4), ("mends", Thing::Nothing, 1.6)] {
        let b = person();
        with(name.into(), person(), thing, seconds, true, Box::new(move |t| { let k = t / seconds; (poses::upright(&b, &Moves::stands(&poses::EASY, t), &match name { "throws" => Hands::Throws(k), "eats" => Hands::Eats(k), _ => Hands::Mends(k) }), Vec3::ZERO) }));
    }
    // ---- Down, and up again ----
    { let b = person(); with("is down".into(), person(), Thing::Nothing, 1.6, false, Box::new(move |t| (only(poses::down(&b, t, Some((poses::clasp(0.0), (t * 1.6 - 0.8).clamp(0.0, 1.0))))), Vec3::ZERO))) }
    { let b = person(); with("is got up".into(), person(), Thing::Nothing, 2.0, false, Box::new(move |t| (only(poses::raised(&b, t, Some(poses::clasp(t / 2.0)), t / 2.0)), Vec3::ZERO))) }
    { let b = person(); with("gets somebody up".into(), person(), Thing::Nothing, 2.6, false, Box::new(move |t| { let k = ((t - 0.6) / 2.0).max(0.0); let (hand, shoulder) = poses::from_beside(k); (only(poses::helps(&b, t, hand, shoulder, (t * 2.5).min(1.0), k)), Vec3::ZERO) })) }
    { let b = person(); with("crawls".into(), person(), Thing::Nothing, 1.6, false, Box::new(move |t| { let (m, at) = going(Vec2::new(0.0, 0.8), 0.0, 0.0, &poses::PALMS, t); (only(poses::crawls(&b, &m.soles, m.tread.phase, t)), at) })) }
    { let b = person(); with("sleeps".into(), person(), Thing::Nothing, 3.0, false, Box::new(move |t| (only(poses::sleeps(&b, t)), Vec3::ZERO))) }
    for (name, make) in [("one with a name", person as fn() -> Body), ("a husk", || bodies::of(Kind::Husk, 0)), ("a runner", || bodies::of(Kind::Runner, 0)), ("a boiler", || bodies::of(Kind::Boiler, 0))] {
        for way in [Falls::Back, Falls::Front] {
            let b = make();
            let deep = b.deep();
            with(format!("{name} falls {way:?}"), make(), Thing::Nothing, 1.6 * b.size.sqrt(), false, Box::new(move |t| { let m = Moves::stands(&poses::EASY, 0.0); let mut from = poses::carries(&m); poses::stands_on(&b, &mut from, &m.soles.map(|s| poses::Sole { at: s.at * b.size, ..s })); (only(poses::falls(&b, &from, way, 1.0, t, deep)), Vec3::ZERO) }));
        }
    }
    { let b = person(); with("sinks down".into(), person(), Thing::Nothing, 1.2, false, Box::new(move |t| { let m = Moves::stands(&poses::EASY, 0.0); let mut from = poses::carries(&m); poses::stands_on(&b, &mut from, &m.soles); (only(poses::slumped(&b, &from, t)), Vec3::ZERO) })) }
    // ---- What two-legged ones do to whoever comes near ----
    for (kind, attack) in STRIKES {
        let b = bodies::of(kind, 0);
        let a = kind.facts().attacks.get(usize::from(attack));
        let does = a.map_or("is thrown back".to_string(), |a| format!("{:?}", a.how));
        with(format!("{} {does}", kind.facts().name.to_lowercase()), bodies::of(kind, 0), Thing::Nothing, a.map_or(1.0, |a| a.wind + 0.18 + a.rest), true, Box::new(move |t| (only(super::actors::strikes(&b, kind, attack, t)), Vec3::ZERO)));
    }
    // ---- For the fun of it ----
    for (n, name) in crate::sim::game::EMOTES.iter().enumerate() {
        with(name.to_string(), person(), Thing::Nothing, 2.4, false, Box::new(move |t| (only(pastimes::emote_stance(crate::sim::game::EMOTES_FROM + n as u8, t)), Vec3::ZERO)));
    }
    let _ = rig::bones;
    out
}

/// Whether they are asked for, and which: the first, and the side it is seen from.
fn asked() -> Option<(usize, Option<usize>)> {
    static ASKED: std::sync::OnceLock<Option<(usize, Option<usize>)>> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        let show = std::env::var("COLDSTART_SHOW").ok()?;
        let mut n = show.strip_prefix("poses")?.trim_start_matches(':').split(',').map(|p| p.parse().ok());
        Some((n.next().flatten().unwrap_or(0), n.next().flatten()))
    })
}

/// Puts them up in the air before whoever plays, and the eye before them.
pub fn draw(play: &mut Play, easel: &mut Easel, meshes: &mut Assets<Mesh>, sheets: &mut Vec<Motion>) {
    let Some((first, side)) = asked() else { return };
    let Some(game) = &play.game else { return };
    if sheets.is_empty() { *sheets = all(); for (n, m) in sheets.iter().enumerate() { println!("pose {n}: {}", m.name) } }
    let middle = game.hero.at + Vec3::Y * HIGH;
    let far = UP * 3.05 * 0.5 / (0.5_f32 * 0.6).tan() ;
    play.film.camera = Some(super::film::Camera { at: middle + Vec3::Z * far, yaw: 0.0, pitch: 0.0, roll: 0.0, fov: 0.6_f32.to_degrees() });
    easel.put(meshes, key("poses' wall"), key("poses' wall"), Transform::from_translation(middle - Vec3::Z * 2.4), || BlockModel::new().cube(Paint::Slate, [0.0; 3], [24.0, 14.0, 0.1]));
    for (x, y, power) in [(-5.0, 4.0, 5.0), (5.0, 5.0, 3.0), (0.0, -1.0, 2.5)] { play.shines.push(Shine { at: middle + Vec3::new(x, y, 7.0), rgb: [1.0, 0.95, 0.88], power, reach: 30.0 }) }
    let from = |v: usize| [PI, PI * 0.5, PI + 0.75, 0.6][v % 4];
    for row in 0..3 {
        let (n, yaw) = side.map_or((first, from(row)), |v| (first + row, from(v)));
        let Some(m) = sheets.get(n) else { continue };
        for col in 0..MOMENTS {
            let (held, at) = (m.at)(m.seconds * col as f32 / (MOMENTS - 1) as f32);
            let who = key(("pose", row, col));
            let foot = middle + Vec3::new((col as f32 - (MOMENTS - 1) as f32 * 0.5) * ACROSS, (1.0 - row as f32) * UP - 1.0, 0.0);
            let root = Transform::from_translation(foot + Vec3::Y * at.y).with_rotation(Quat::from_rotation_y(yaw));
            easel.put(meshes, key((who, "floor")), key("poses' floor"), Transform::from_translation(foot - Vec3::Y * 0.02), || BlockModel::new().cube(Paint::Navy, [0.0; 3], [1.3, 0.04, 1.6]));
            body(easel, meshes, &m.body, who, key(("posing", n)), root, &held.stance);
            let Some((place, size)) = held.thing else { continue };
            let t = |off: Vec3| Transform { translation: root.transform_point(place.at + place.turn * (off * size)), rotation: root.rotation * place.turn, scale: Vec3::splat(size) };
            match &m.thing {
                Thing::Gun(g) => gun_drawn(easel, meshes, who, g, &held, root),
                Thing::Blade(kind) => { let kind = *kind; easel.put(meshes, key((who, "blade")), key(("blade", kind, Rare::Good)), t(Vec3::ZERO), move || props::blade(kind, Rare::Good)) }
                Thing::Stuff(s) => { let s = *s; easel.put(meshes, key((who, "stuff")), key(("stuff", s)), t(Vec3::NEG_Y * 0.08), move || props::stuff(s)) }
                Thing::Nothing => {}
            }
        }
    }
}

/// A gun in somebody's hands; in its parts while it is filled, for one of them comes out.
pub fn gun_drawn(easel: &mut Easel, meshes: &mut Assets<Mesh>, who: u64, g: &Gun, held: &Held, root: Transform) {
    let Some((place, size)) = held.thing else { return };
    let t = |off: Vec3| Transform { translation: root.transform_point(place.at + place.turn * (off * size)), rotation: root.rotation * place.turn, scale: root.scale * size };
    if held.mag == Mag::In { easel.put(meshes, key((who, "hand")), key(("gun", g.seed)), t(Vec3::ZERO), || props::gun(g)); return }
    for n in [0, 2, 3] { easel.put(meshes, key((who, "hand", n)), key(("gun part", g.seed, n)), t(Vec3::ZERO), || props::gun_part(g, n)) }
    if let Mag::Out(off) = held.mag { easel.put(meshes, key((who, "hand", 1_usize)), key(("gun part", g.seed, 1_usize)), t(off), || props::gun_part(g, 1)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{bodies::man::*, rig::Limb};
    use oz_core::model::{Anim, Part};

    /// Metres a palm may be off, a part may be in another, a foot may slide or sink.
    const PALM_OFF: f32 = 0.02;
    const DEEP: f32 = 0.05;
    /// The same for a sleeve that lies against a coat.
    const CLOTH: f32 = 0.07;
    const SLIDES: f32 = 0.006;
    /// Radians a joint can turn between two pictures: a blow is quick, but no quicker.
    const TURNS: f32 = 1.25;

    fn moments(m: &Motion) -> usize { (m.seconds * RATE) as usize }

    /// Every motion at every moment; all that is wrong is said at once.
    fn through(what: impl Fn(&Motion, f32, &Held, Vec3) -> Option<String>) {
        let mut wrong = Vec::new();
        for m in all() {
            let bad: Vec<(f32, String)> = (0..=moments(&m)).filter_map(|n| { let t = n as f32 / RATE; let (h, at) = (m.at)(t); what(&m, t, &h, at).map(|w| (t, w)) }).collect();
            if let Some(first) = bad.first() { wrong.push(format!("{} ({} times, first at {:.2} s): {}; in the middle of them at {:.2} s: {}", m.name, bad.len(), first.0, first.1, bad[bad.len() / 2].0, bad[bad.len() / 2].1)) }
        }
        assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
    }

    /// How far a point is from the nearest thing drawn of a model, that is not further than this.
    fn off(model: &BlockModel, p: Vec3) -> f32 {
        let from = |q: &Part| { let l = q.rot.inverse() * (p - q.pos); (l.abs() - q.size * 0.5).max(Vec3::ZERO).length() };
        let hull = |h: &oz_core::model::Hull| { let (a, b) = h.points.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), p| (a.min(*p), b.max(*p))); (p - p.clamp(a, b)).length() };
        model.parts.iter().map(from).chain(model.hulls.iter().map(hull)).fold(f32::MAX, f32::min)
    }

    #[test]
    fn both_hands_are_on_what_is_held() {
        through(|m, _, h, _| {
            let (place, size) = h.thing?;
            let model = &m.model;
            if model.parts.is_empty() { return None }
            let fills = m.name.contains("filled");
            for (n, limb) in [(0, Limb::HandR), (1, Limb::HandL)] {
                let Some(want) = h.palms[n] else { if m.name.contains("aims") { return Some("a hand has nothing to do".into()) } else { continue } };
                let at = rig::end(&m.body, &h.stance, limb).0;
                if at.distance(want) > PALM_OFF { return Some(format!("{limb:?} is {:.3} from its grip at {want}", at.distance(want))) }
                if fills && n == 1 { continue }
                // And the grip is one: the palm lies on something that is drawn, a palm's thickness off.
                let l = place.turn.inverse() * (at - place.at) / size;
                let d = off(model, l);
                if d > 0.055 { return Some(format!("{limb:?} holds on to nothing, {d:.3} beside it at {l}")) }
            }
            None
        });
    }

    #[test]
    fn arms_do_not_go_through_chest_or_head() {
        through(|m, _, h, _| {
            // One of them has a bag at its hip, and its arm hangs over it.
            if m.name.contains("runner") { return None }
            let b = &m.body;
            let placed = b.place(&h.stance);
            for (upper, lower) in [(ARM_L, FORE_L), (ARM_R, FORE_R)] {
                for limb in [upper, lower] {
                    // A shield is no arm.
                    for p in b.limbs[limb].model.parts.iter().filter(|p| p.size.max_element() < 0.5) {
                        for n in 0..27 {
                            let o = Vec3::new((n % 3) as f32 - 1.0, (n / 3 % 3) as f32 - 1.0, (n / 9) as f32 - 1.0) * 0.42;
                            let l = p.pos + p.rot * (o * p.size);
                            // A shoulder is in its own joint.
                            if limb == upper && l.y > -0.13 { continue }
                            let at = placed[limb].0 + placed[limb].1 * (l * b.size);
                            for on in [CHEST, HEAD] {
                                let q = placed[on].1.inverse() * (at - placed[on].0) / b.size;
                                for s in b.limbs[on].model.parts.iter().filter(|s| s.size.min_element() > 0.05) {
                                    let l = (s.rot.inverse() * (q - s.pos)).abs();
                                    let deep = (s.size * 0.5 - l).min_element();
                                    if deep > if limb == upper { CLOTH } else { DEEP } { return Some(format!("limb {limb} is {deep:.3} in limb {on} at {q}")) }
                                }
                            }
                        }
                    }
                }
            }
            None
        });
    }

    #[test]
    fn what_is_held_is_not_in_chest_or_head() {
        through(|m, _, h, _| {
            let (place, size) = h.thing?;
            let model = &m.model;
            if model.parts.is_empty() { return None }
            let b = &m.body;
            for p in model.parts.iter().filter(|p| p.anim != Anim::Mag) {
                for n in 0..27 {
                    let o = Vec3::new((n % 3) as f32 - 1.0, (n / 3 % 3) as f32 - 1.0, (n / 9) as f32 - 1.0) * 0.45;
                    let at = place.at + place.turn * ((p.pos + p.rot * (o * p.size)) * size);
                    for on in [CHEST, HEAD] {
                        let (from, q) = b.at(&h.stance, on);
                        let l = q.inverse() * (at - from) / b.size;
                        for s in b.limbs[on].model.parts.iter().filter(|s| s.size.min_element() > 0.05) {
                            let deep = (s.size * 0.5 - (s.rot.inverse() * (l - s.pos)).abs()).min_element();
                            if deep > DEEP * 0.8 { return Some(format!("it is {deep:.3} in limb {on} at {l}")) }
                        }
                    }
                }
            }
            None
        });
    }

    #[test]
    fn elbows_and_knees_bend_the_way_they_do() {
        through(|m, _, h, _| {
            let (b, s) = (&m.body, &h.stance);
            for (limb, side) in [(Limb::FootL, -1.0_f32), (Limb::FootR, 1.0)] {
                let (hip, knee, foot) = (b.at(s, limb.parts().0).0, b.at(s, limb.parts().1).0, b.at(s, if side < 0.0 { FOOT_L } else { FOOT_R }));
                let q = b.at(s, HIPS).1;
                let bends = knee - (hip + foot.0) * 0.5;
                if bends.length() > 0.04 * b.size && (q.inverse() * bends).normalize().z > 0.35 { return Some(format!("{limb:?} bends backward: {}", q.inverse() * bends)) }
            }
            for (limb, side) in [(Limb::HandL, -1.0_f32), (Limb::HandR, 1.0)] {
                let (shoulder, elbow, palm) = (b.at(s, limb.parts().0).0, b.at(s, limb.parts().1).0, rig::end(b, s, limb).0);
                let q = b.at(s, CHEST).1;
                let bends = q.inverse() * (elbow - (shoulder + palm) * 0.5);
                if bends.length() > 0.05 * b.size { let n = bends.normalize(); if n.x * side < -0.75 || (n.z < -0.6 && n.y > 0.3) { return Some(format!("{limb:?} bends inward or ahead: {n}")) } }
            }
            None
        });
    }

    #[test]
    fn no_joint_turns_more_than_it_could_between_two_pictures() {
        let mut wrong = Vec::new();
        for m in all() {
            let mut was: Option<Vec<(Vec3, Quat)>> = None;
            let mut worst = (0.0_f32, 0.0_f32, 0_usize);
            for n in 0..=moments(&m) {
                let t = n as f32 / RATE;
                let now = m.body.place(&(m.at)(t).0.stance);
                if let Some(was) = &was { for (l, (a, b)) in was.iter().zip(&now).enumerate() { let d = a.1.angle_between(b.1); if d > worst.0 { worst = (d, t, l) } } }
                was = Some(now);
            }
            if worst.0 > TURNS { wrong.push(format!("{}: limb {} turns {:.2} at {:.2} s", m.name, worst.2, worst.0, worst.1)) }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// The lowest corner of what is drawn of these limbs.
    fn lowest(b: &Body, s: &bodies::Stance, limbs: &[usize]) -> (f32, usize) {
        let placed = b.place(s);
        limbs.iter().map(|&l| (b.limbs[l].model.parts.iter().flat_map(oz_core::model::part_points).map(|p| (placed[l].0 + placed[l].1 * (p * b.size)).y).fold(f32::MAX, f32::min), l)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, 0))
    }

    #[test]
    fn a_foot_that_bears_neither_slides_nor_sinks_nor_floats() {
        for m in all().iter().filter(|m| m.treads && !m.name.contains("Spin")) {
            let mut was: [Option<Vec3>; 2] = [None; 2];
            for n in 0..=moments(m) {
                let t = n as f32 / RATE;
                let (h, at) = (m.at)(t);
                for (i, l) in [FOOT_L, FOOT_R].into_iter().enumerate() {
                    let (p, q) = m.body.at(&h.stance, l);
                    // The ball of the foot: what is on the ground longest.
                    let ball = p + q * Vec3::new(0.0, -0.07, -0.10) + at;
                    let low = lowest(&m.body, &h.stance, &[l]).0;
                    assert!(low > -0.035, "{} at {t:.2} s: foot {i} is {low:.3} under the ground", m.name);
                    let bears = low < 0.02 && ball.y < 0.012;
                    if let (Some(was), true) = (was[i], bears) { assert!(was.xz().distance(ball.xz()) < SLIDES, "{} at {t:.2} s: foot {i} slides {:.3}", m.name, was.xz().distance(ball.xz())) }
                    was[i] = bears.then_some(ball);
                }
                let one = [FOOT_L, FOOT_R].into_iter().map(|l| lowest(&m.body, &h.stance, &[l]).0).fold(f32::MAX, f32::min);
                if m.name.contains("aims") || m.name.contains("filled") || m.name.contains("walks") || m.name.contains("creeps") { assert!(one < 0.03, "{} at {t:.2} s floats {one:.3}", m.name) }
            }
        }
    }

    #[test]
    fn nothing_goes_into_the_ground_and_who_lies_there_lies_on_it() {
        through(|m, t, h, _| {
            let limbs: Vec<usize> = (0..13).collect();
            let (low, limb) = lowest(&m.body, &h.stance, &limbs);
            if low < -0.05 * m.body.size { return Some(format!("limb {limb} is {low:.3} in the ground")) }
            let lies = (m.name.contains("falls") || m.name == "sinks down") && t > m.seconds * 0.85;
            if !lies { return None }
            if low > 0.03 { return Some(format!("floats {low:.3}")) }
            // Not on one corner: hips and chest are down, and so is every hand and foot.
            let trunk = if m.name.contains("falls") { vec![HIPS, CHEST] } else { vec![HIPS, LEG_L, LEG_R] };
            let body = lowest(&m.body, &h.stance, &trunk).0;
            if body > 0.06 * m.body.size { return Some(format!("the trunk is {body:.3} over the ground")) }
            [FORE_L, FORE_R, FOOT_L, FOOT_R].into_iter().filter(|l| !m.body.limbs[*l].model.parts.is_empty()).find_map(|l| { let low = lowest(&m.body, &h.stance, &[l]).0; (low > 0.09 * m.body.size).then(|| format!("limb {l} hangs {low:.3} in the air")) })
        });
    }

    #[test]
    fn who_helps_and_who_is_helped_have_each_other_by_the_hand() {
        let b = bodies::person(1, 1);
        for n in 0..=60 {
            let k = n as f32 / 60.0 * 0.84;
            let up = poses::raised(&b, k * 3.0, Some(poses::clasp(k)), k);
            let (hand, shoulder) = poses::from_beside(k);
            let by = poses::helps(&b, k * 3.0, hand, shoulder, 1.0, k);
            let seen = |p: Vec3| poses::BESIDE + Quat::from_rotation_y(poses::BESIDE_YAW) * p;
            let (one, other) = (rig::end(&b, &up, Limb::HandR).0, seen(rig::end(&b, &by, Limb::HandR).0));
            assert!(one.distance(other) < 0.06, "their hands are {:.3} apart at {k:.2}: {one} and {other}", one.distance(other));
            // Nor are they in one another.
            let (a, c) = (b.at(&up, CHEST).0, seen(b.at(&by, CHEST).0));
            assert!(a.xz().distance(c.xz()) > 0.34 || (a.y - c.y).abs() > 0.5, "one is in the other at {k:.2}: {a} and {c}");
        }
    }

    #[test]
    fn a_muzzle_points_where_one_looks() {
        for kind in GUNS {
            let g = gun(kind);
            let grips = Grips::of(&g);
            let b = bodies::person(1, 1);
            for pitch in [-0.9_f32, -0.3, 0.0, 0.4, 0.9] {
                let to = Vec3::Y * 1.68 + Quat::from_rotation_x(pitch) * Vec3::NEG_Z * 20.0;
                let h = poses::upright(&b, &Moves { pitch, ..Moves::stands(&poses::BRACED, 0.0) }, &Hands::Gun { gun: &grips, aim: 1.0, reload: None, kick: 0.0, to: Some(to), drawn: 1.0 });
                let (place, size) = h.thing.expect("a gun");
                let muzzle = place.out(grips.muzzle * size);
                let off = (place.turn * Vec3::NEG_Z).angle_between(to - muzzle);
                assert!(off < 0.012, "{kind:?} at {pitch}: {off:.3} rad beside it");
            }
        }
    }

    /// A picture of a heap of shapes, seen straight on along -Z: how far across and up a pixel is, and how deep.
    struct Page { wide: usize, tall: usize, rgb: Vec<[u8; 3]>, deep: Vec<f32> }
    const PIXELS: f32 = 118.0;

    impl Page {
        fn model(&mut self, m: &BlockModel, put: impl Fn(Vec3) -> Vec3, at: (f32, f32)) {
            let shapes = m.parts.iter().map(|p| (p.paint, part_shape(p))).chain(m.hulls.iter().map(|h| (h.paint, oz_core::model::convex_hull(&h.points))));
            for (paint, sides) in shapes {
                for side in sides {
                    let p = side.map(&put);
                    let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                    if n.z <= 0.0 { continue }
                    let light = 0.35 + 0.65 * n.dot(Vec3::new(-0.4, 0.75, 0.55).normalize()).max(0.0);
                    let c = paint.rgb().map(|v| (v.clamp(0.0, 1.0) * light * 255.0) as u8);
                    let q = p.map(|p| Vec2::new(at.0 + p.x * PIXELS, at.1 - p.y * PIXELS));
                    let (lo, hi) = (q[0].min(q[1]).min(q[2]).max(Vec2::ZERO), q[0].max(q[1]).max(q[2]));
                    let area = (q[1] - q[0]).perp_dot(q[2] - q[0]);
                    if area.abs() < 1e-6 { continue }
                    for y in lo.y as usize..(hi.y as usize + 1).min(self.tall) {
                        for x in lo.x as usize..(hi.x as usize + 1).min(self.wide) {
                            let o = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                            let (a, b) = ((q[2] - q[1]).perp_dot(o - q[1]) / area, (q[0] - q[2]).perp_dot(o - q[2]) / area);
                            let e = 1.0 - a - b;
                            if a < 0.0 || b < 0.0 || e < 0.0 { continue }
                            let z = p[0].z * a + p[1].z * b + p[2].z * e;
                            let i = y * self.wide + x;
                            if z > self.deep[i] { self.deep[i] = z; self.rgb[i] = c }
                        }
                    }
                }
            }
        }
    }
    fn part_shape(p: &Part) -> Vec<[Vec3; 3]> { oz_core::model::convex_hull(&oz_core::model::part_points(p)) }

    /// Draws every motion from the front, the side and between into a folder, without a screen:
    /// `COLDSTART_SHEETS=<folder> cargo test -p coldstart --lib -- --ignored draws_the_sheets`; `COLDSTART_ONLY=falls` some of them.
    #[test]
    #[ignore = "draws pictures to look at"]
    fn draws_the_sheets() {
        let to = std::env::var("COLDSTART_SHEETS").expect("COLDSTART_SHEETS says where to");
        let some = std::env::var("COLDSTART_ONLY").unwrap_or_default();
        const CELL: (usize, usize) = (160, 250);
        for (n, m) in all().iter().enumerate().filter(|(_, m)| m.name.contains(&some)) {
            let (wide, tall) = (CELL.0 * MOMENTS, CELL.1 * 3);
            let mut page = Page { wide, tall, rgb: vec![[38, 42, 52]; wide * tall], deep: vec![f32::MIN; wide * tall] };
            for row in 0..3 {
                let yaw = Quat::from_rotation_y([PI, PI * 0.5, PI + 0.75][row]);
                for col in 0..MOMENTS {
                    let (h, at) = (m.at)(m.seconds * col as f32 / (MOMENTS - 1) as f32);
                    let k = 1.0 / m.body.size;
                    let up = Vec3::Y * at.y;
                    let mid = ((col * CELL.0 + CELL.0 / 2) as f32, ((row + 1) * CELL.1 - 14) as f32);
                    page.model(&BlockModel::new().cube(Paint::Slate, [0.0, -0.02, 0.0], [1.2, 0.04, 1.2]), |p| yaw * p, mid);
                    for (l, (o, q)) in m.body.limbs.iter().zip(m.body.place(&h.stance)) { page.model(&l.model, |p| yaw * ((o + q * (p * m.body.size)) * k + up), mid) }
                    let Some((place, size)) = h.thing else { continue };
                    let put = |off: Vec3| move |p: Vec3| yaw * (place.out((p + off) * size) + up);
                    match &m.thing {
                        Thing::Gun(g) => for n in 0..3 { if n == 1 { if let Mag::Out(off) = h.mag { page.model(&props::gun_part(g, n), put(off), mid) }
                                if h.mag != Mag::In { continue } } page.model(&props::gun_part(g, n), put(Vec3::ZERO), mid) },
                        Thing::Blade(kind) => page.model(&props::blade(*kind, Rare::Good), put(Vec3::ZERO), mid),
                        Thing::Stuff(s) => page.model(&props::stuff(*s), put(Vec3::NEG_Y * 0.08), mid),
                        Thing::Nothing => {}
                    }
                }
            }
            let mut out = format!("P6 {wide} {tall} 255\n").into_bytes();
            out.extend(page.rgb.iter().flatten());
            std::fs::write(format!("{to}/{n:02}-{}.ppm", m.name.to_lowercase().replace(' ', "-")), out).expect("the folder is there");
        }
    }
}
