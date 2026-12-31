//! A film camera for trailers: `OPNIX_REEL=shots.txt` films a match by a list of shots, frame by
//! frame (however long each takes to draw), with the sounds the game makes, then quits.
//!
//! Each line of the list is a shot: its name, the second of the fight it starts at, how long it
//! lasts, and what the camera does:
//!
//! ```text
//! # Heights are metres above the ground; ways round are degrees from the nose, then up, then metres.
//! coast 5  4 fly -200:60:100 0:30:40 look 0:10:0 60:4:0
//! tank  20 4 ride Tank 150:12:9 100:8:7 fov=50
//! squad 30 3 run 170:10:3.5
//! gun   36 3 eyes
//! fight 40 4 fight 0:14:22 60:10:14 slow=0.5 wreck=1.5
//! ```
//!
//! * `fly FROM TO look AT AT2`: from one place to another, eased;
//! * `ride KIND FROM TO`: beside the vehicle of that kind that is busiest;
//! * `run FROM TO`: beside the fighter who is in the thick of it;
//! * `eyes`: through that fighter's own eyes;
//! * `fight FROM TO`: round the spot where most is being fired.
//! * `mob FROM TO`: beside the husk with most of its kind round it that is nearly upon somebody.
//! * `fov=` degrees; `slow=0.5` half speed; `wreck=1.5`: the vehicle filmed blows up after that many
//!   seconds; `team=0`: only somebody of that side; `shake=0` a camera on a rail; `near=x:z`: only
//!   within 150 m of there; `skip=1`: not drawn, only the time it takes goes by, so that the shots
//!   after it come out as they did with it; `only=40-90`: draws only those of its pictures;
//! * `build=1.5`: in Forge, the map is taken away before the shot and set down again piece by piece,
//!   the middle first, within so many seconds.
//!
//! `$OPNIX_REEL_DIR/<shot>/<frame>.ppm` are the pictures, [`FPS`] a second, and `<shot>.wav` beside
//! them what is heard; `OPNIX_SIZE=1920x1080` is how large they are, and
//! `OPNIX_REEL_DRAFT=10` draws only every tenth, to see soon what a list gives.
//! `OPNIX_REEL_ROUND=9` begins Horde at that round, with a squad that cannot fall.
//! The screen's words are not in them. Whoever is followed lives to the end of the shot.

use crate::{fx::PlaySfx, view::WorldCamera};
use bevy::{platform::collections::HashMap, prelude::*, render::view::screenshot::Screenshot, time::TimeUpdateStrategy};
use oz_core::forge::ForgeObject;
use oz_core::synth::{self, Sfx, Space};
use oz_sim::{
    forge::{Forged, ForgeOrder},
    prelude::*,
    war::vehicle::{EMPTY, Kind, SEATS, VehicleBody},
};
use std::time::Duration;

/// Pictures a second.
pub const FPS: u32 = 30;
/// Pictures drawn and thrown away before a shot, for its shaders and what is loaded as it comes
/// into sight; and before the first one.
const RUN_UP: u32 = 14;
const FIRST_RUN_UP: u32 = 70;
/// How long until it is looked again for somebody to film, seconds.
const SEEK_AGAIN: f32 = 0.4;
/// How far round a spot still belongs to the same fight, metres.
const FIGHT_REACH: f32 = 34.0;
/// From how many sides a fight is looked at before one is chosen.
const WAYS_ROUND: usize = 16;
/// How long a shot fired counts towards where the fight is, seconds.
const SHOT_COUNTS: f32 = 3.0;
/// How far from `near=` a subject may be, metres.
const NEAR: f32 = 150.0;
/// The film's sound: samples a second.
const RATE: u32 = 48_000;

pub struct ReelPlugin;

impl Plugin for ReelPlugin {
    fn build(&self, app: &mut App) {
        let Ok(path) = std::env::var("OPNIX_REEL") else { return };
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| {
            error!("OPNIX_REEL {path}: {error}");
            String::new()
        });
        let draft = std::env::var("OPNIX_REEL_DRAFT").ok().and_then(|n| n.parse().ok()).unwrap_or(1).max(1);
        let round = std::env::var("OPNIX_REEL_ROUND").ok().and_then(|n| n.parse().ok());
        app.insert_resource(Reel { shots: read(&text), draft, round, ..default() })
            .add_systems(Startup, widen)
            .add_systems(Update, guard.in_set(crate::ClientSet::Input).before(act).run_if(in_state(MatchPhase::Active)))
            .add_systems(Update, build.after(act).run_if(resource_exists::<Forged>))
            .add_systems(Update, act.in_set(crate::ClientSet::Input).run_if(in_state(MatchPhase::Active)))
            .add_systems(
                PostUpdate,
                (point, listen)
                    .chain()
                    .before(crate::statics::cull_detail)
                    .before(bevy::transform::TransformSystems::Propagate)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate)
                    .run_if(in_state(MatchPhase::Active)),
            );
    }
}

/// Makes the window, and so the film, `OPNIX_SIZE=1920x1080` large.
fn widen(mut windows: Query<&mut Window>) {
    let size = std::env::var("OPNIX_SIZE").ok().and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))));
    if let (Some((width, height)), Ok(mut window)) = (size, windows.single_mut()) {
        window.resolution.set(width, height);
    }
}

/// What the camera does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Move {
    Fly { from: Vec3, to: Vec3, look: [Vec3; 2] },
    Ride { kind: Kind, from: Vec3, to: Vec3 },
    Run { from: Vec3, to: Vec3 },
    Eyes,
    Fight { from: Vec3, to: Vec3 },
    Mob { from: Vec3, to: Vec3 },
}

/// One line of the list.
#[derive(Clone, Debug, PartialEq)]
struct Shot {
    name: String,
    start: f32,
    seconds: f32,
    what: Move,
    fov: f32,
    slow: f32,
    wreck: Option<f32>,
    /// Within how many seconds Forge's map is set down.
    build: Option<f32>,
    team: Option<u8>,
    shake: f32,
    near: Option<Vec2>,
    skip: bool,
    /// The first and last picture that is wanted.
    only: Option<(u32, u32)>,
}

/// What can be ridden beside.
const KINDS: [Kind; 7] = [Kind::Jeep, Kind::Tank, Kind::Carrier, Kind::Scout, Kind::Gunship, Kind::Transport, Kind::Jet];

/// The shots of a list; a line that makes no sense is said so and left out.
fn read(text: &str) -> Vec<Shot> {
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    lines
        .filter_map(|line| {
            let shot = read_shot(line);
            if shot.is_none() {
                error!("OPNIX_REEL: what is `{line}`?");
            }
            shot
        })
        .collect()
}

fn triple(word: &str) -> Option<Vec3> {
    let v: Vec<f32> = word.split(':').map(str::parse).collect::<Result<_, _>>().ok()?;
    (v.len() == 3).then(|| Vec3::new(v[0], v[1], v[2]))
}

fn read_shot(line: &str) -> Option<Shot> {
    let (options, words): (Vec<&str>, Vec<&str>) = line.split_whitespace().partition(|w| w.contains('='));
    let places: Vec<Vec3> = words.get(4..).unwrap_or_default().iter().filter_map(|w| triple(w)).collect();
    let from = places.first().copied();
    let to = places.get(1).copied().or(from);
    let what = match *words.get(3)? {
        "fly" => {
            let look = *places.get(2)?;
            Move::Fly { from: from?, to: to?, look: [look, places.get(3).copied().unwrap_or(look)] }
        }
        "ride" => Move::Ride { kind: KINDS.into_iter().find(|k| words.get(4).is_some_and(|w| format!("{k:?}") == *w))?, from: from?, to: to? },
        "run" => Move::Run { from: from?, to: to? },
        "eyes" => Move::Eyes,
        "mob" => Move::Mob { from: from?, to: to? },
        "fight" => Move::Fight { from: from?, to: to? },
        _ => return None,
    };
    let option = |name: &str| options.iter().find_map(|o| o.split_once('=').filter(|(n, _)| *n == name).map(|(_, v)| v));
    let number = |name: &str| option(name).and_then(|v| v.parse::<f32>().ok());
    Some(Shot {
        name: words.first()?.to_string(),
        start: words.get(1)?.parse().ok()?,
        seconds: words.get(2)?.parse().ok()?,
        what,
        fov: number("fov").unwrap_or(58.0),
        slow: number("slow").unwrap_or(1.0).clamp(0.05, 1.0),
        wreck: number("wreck"),
        build: number("build"),
        team: number("team").map(|t| t as u8),
        shake: number("shake").unwrap_or(1.0),
        near: option("near").and_then(|v| v.split_once(':')).and_then(|(x, z)| Some(Vec2::new(x.parse().ok()?, z.parse().ok()?))),
        skip: number("skip").is_some_and(|s| s > 0.0),
        only: option("only").and_then(|v| v.split_once('-')).and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))),
    })
}

/// Somebody or something that is filmed.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Subject {
    Vehicle(u16),
    Fighter(Entity),
    Spot,
}

#[derive(Resource, Default)]
struct Reel {
    shots: Vec<Shot>,
    /// The round Horde begins at.
    round: Option<u16>,
    /// Only every so many pictures are drawn.
    draft: u32,
    now: usize,
    /// Seconds of the fight so far, and pictures drawn for this shot, thrown away and kept.
    clock: f32,
    run_up: u32,
    frame: u32,
    subject: Option<Subject>,
    /// What the camera looks at and which way that faces, smoothed.
    at: Option<(Vec3, f32)>,
    /// Shots fired lately: by whom, where from, when.
    fired: Vec<(u8, Vec3, f32)>,
    /// How hard the camera shakes.
    jolt: f32,
    sounds: Vec<Heard>,
    /// What the engines near by do, a line for each picture.
    loops: HashMap<(u16, Sfx, usize), Vec<(u32, f32, f32, f32)>>,
    mixing: Vec<std::thread::JoinHandle<()>>,
    done: u32,
}

/// One sound: when in the shot, how loud, how far to the right, how fast.
struct Heard {
    sfx: Sfx,
    space: Space,
    at: f32,
    gain: f32,
    pan: f32,
    speed: f32,
}

impl Reel {
    fn rolling(&self) -> bool {
        self.run_up > 0 && self.run_up >= self.wanted_run_up()
    }
    fn wanted_run_up(&self) -> u32 {
        if self.now == 0 { FIRST_RUN_UP } else { RUN_UP }
    }
    /// Pictures nobody will look at are not drawn, but for the last few before those that are.
    fn worth_drawing(&self, shot: &Shot) -> bool {
        let (first, last) = shot.only.unwrap_or((0, u32::MAX));
        if self.rolling() { self.frame + RUN_UP >= first && self.frame <= last } else { first < RUN_UP && self.run_up + 2 * RUN_UP >= self.wanted_run_up() }
    }
    /// How far through the shot, 0..=1.
    fn along(&self, shot: &Shot) -> f32 {
        (self.frame as f32 / (shot.seconds * FPS as f32)).min(1.0)
    }
    /// How much is being fired round there.
    fn heat(&self, at: Vec3, reach: f32) -> f32 {
        self.fired.iter().map(|(_, from, _)| (1.0 - from.distance(at) / reach).max(0.0)).sum()
    }
}

/// Whoever is followed gets through the shot alive, and so does a squad thrown into a late round.
/// Whoever sits at this machine is seen like everybody else.
fn guard(
    reel: Res<Reel>, mut state: ResMut<MatchState>, mut begun: Local<bool>,
    mut fighters: Query<(Entity, &mut Health), (With<Player>, Without<LocalPlayer>)>,
    mut me: Query<&mut Visibility, With<LocalPlayer>>,
) {
    if let Some(round) = reel.round.filter(|_| !*begun && !state.horde.survivors.is_empty()) {
        *begun = true;
        state.horde.round = round.saturating_sub(1);
    }
    let shot = reel.shots.get(reel.now);
    let followed = shot.is_some_and(|s| matches!(s.what, Move::Run { .. } | Move::Eyes));
    for (who, mut health) in &mut fighters {
        if health.alive() && (reel.round.is_some() || followed && reel.subject == Some(Subject::Fighter(who))) {
            health.hp = health.hp.max(100.0);
        }
    }
    if shot.is_some_and(|s| s.what != Move::Eyes) {
        for mut shown in &mut me {
            *shown = Visibility::Inherited;
        }
    }
}

type Mob<'w, 's> = Query<'w, 's, (Entity, &'static Transform, &'static Health), (With<oz_sim::enemy::Enemy>, Without<Player>, Without<WorldCamera>)>;
type Fighters<'w, 's> = Query<'w, 's, (Entity, &'static Player, &'static Transform, &'static Health), (Without<LocalPlayer>, Without<WorldCamera>)>;

/// Runs the clock, keeps whoever plays out of harm, picks who is filmed and blows up what must.
#[allow(clippy::too_many_arguments)]
fn act(
    time: Res<Time>,
    (map, statics): (Res<Map>, Res<Statics>),
    mut reel: ResMut<Reel>,
    mut state: ResMut<MatchState>,
    mut events: MessageReader<FxEvent>,
    (fighters, mob): (Fighters, Mob),
    mut me: Query<(&mut Player, &mut Health), With<LocalPlayer>>,
    mut cameras: Query<(&mut Camera, &Transform), With<WorldCamera>>,
    mut spectate: ResMut<crate::spectate::Spectate>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    if !matches!(state.phase, Phase::Live | Phase::Night) {
        return;
    }
    let reel = &mut *reel;
    for (mut me, mut health) in &mut me {
        me.protect = 9.0;
        health.hp = health.hp.max(100.0);
    }
    let Ok((mut camera, eye)) = cameras.single_mut() else { return };
    reel.clock += time.delta_secs();
    let now = reel.clock;
    for event in events.read() {
        match event {
            FxEvent::Shot { by, from, .. } => reel.fired.push((*by, *from, now)),
            FxEvent::Explosion { at, radius } => {
                let far = at.distance(eye.translation);
                reel.jolt = (reel.jolt + radius / (3.0 + far)).min(1.6);
                reel.fired.extend([(EMPTY, *at, now); 4]);
            }
            _ => {}
        }
    }
    reel.fired.retain(|(.., t)| now - t < SHOT_COUNTS);
    reel.jolt *= (-time.delta_secs() * 3.6).exp();
    let Some(shot) = reel.shots.get(reel.now).cloned() else {
        // (A few pictures more, for the last one to be written; and the sound.)
        reel.done += 1;
        if reel.done > RUN_UP {
            for mix in reel.mixing.drain(..) {
                let _ = mix.join();
            }
            exit.write(AppExit::Success);
        }
        return;
    };
    // Until there is somebody to film nothing is drawn, which gets there much sooner.
    if now >= shot.start && reel.subject.is_none() {
        reel.subject = pick(reel, &shot, &state, &fighters, &mob, &map, &statics);
        reel.at = None;
        match reel.subject {
            None => reel.shots[reel.now].start = now + SEEK_AGAIN,
            Some(who) => {
                info!("reel: {} films {who:?} at {now:.1} s", shot.name);
                spectate.enabled = false;
                if let (Subject::Fighter(who), Move::Eyes) = (who, shot.what) {
                    (spectate.enabled, spectate.first_person) = (true, true);
                    spectate.pin(who, "");
                }
            }
        }
    }
    let rolling = reel.subject.is_some();
    let drawn = rolling && !shot.skip && reel.worth_drawing(&shot) && (reel.run_up + reel.frame).is_multiple_of(reel.draft);
    if camera.is_active != drawn {
        camera.is_active = drawn;
    }
    let step = if rolling { shot.slow } else { 1.0 } / FPS as f32;
    commands.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(step)));
    if !rolling {
        spectate.enabled = false;
        return;
    }
    if let (Some(Subject::Vehicle(id)), true) = (reel.subject, reel.rolling())
        && let Some(v) = state.war.vehicles.iter_mut().find(|v| v.id == id)
    {
        match shot.wreck {
            Some(at) if reel.frame as f32 / FPS as f32 >= at => v.hp = 0.0,
            // (What is filmed lives to the end of it.)
            _ => v.hp = v.hp.max(v.spec().hp * 0.5),
        }
    }
}

/// Forge's map comes to be, piece by piece, by the orders a builder gives.
fn build(reel: Res<Reel>, mut forged: ResMut<Forged>, mut heap: Local<Vec<ForgeObject>>, mut of: Local<usize>, mut fx: MessageWriter<FxEvent>) {
    let Some((shot, seconds)) = reel.shots.get(reel.now).and_then(|s| Some((s, s.build?))) else { return };
    if reel.subject.is_none() {
        return;
    }
    if !reel.rolling() && heap.is_empty() {
        *heap = forged.map.objects.clone();
        // (The last one goes down first.)
        heap.sort_by(|a, b| b.position().length().total_cmp(&a.position().length()));
        *of = heap.len();
        let _ = forged.order(0, ForgeOrder::Clear);
    }
    if !reel.rolling() {
        return;
    }
    let done = (reel.frame as f32 * shot.slow / FPS as f32 / seconds).min(1.0);
    let left = *of - (*of as f32 * done) as usize;
    if left < heap.len() {
        let pieces: Vec<_> = heap.drain(left..).rev().collect();
        let at = pieces[0].position();
        let _ = forged.order(0, ForgeOrder::Place(pieces));
        fx.write(FxEvent::Sound { sfx: Sfx::Build, at: Some(at) });
    }
}

/// Somebody, or something, for the shot to follow.
fn pick(reel: &Reel, shot: &Shot, state: &MatchState, fighters: &Fighters, mob: &Mob, map: &Map, statics: &Statics) -> Option<Subject> {
    let wanted = |team: u8, at: Vec3| shot.team.is_none_or(|t| t == team) && shot.near.is_none_or(|n| n.distance(at.xz()) < NEAR);
    // Is there room for the camera, from there and all the way?
    let clear = |to: Vec3, yaw: f32, from: Vec3, until: Vec3| {
        [0.0, 0.5, 1.0].into_iter().filter(|k| {
            let off = beside(yaw, from.lerp(until, *k));
            let far = off.length();
            statics.raycast(to, off / far, far + 0.4).is_none() && map.raycast(to, off / far, far) >= far - 0.2 && !parked(state, to + off, to)
        }).count() as f32 / 3.0
    };
    match shot.what {
        Move::Fly { .. } => Some(Subject::Spot),
        Move::Mob { from, to } => {
            let near = |p: Vec3| fighters.iter().filter(|(.., h)| h.alive()).map(|(_, _, t, _)| t.translation.distance(p)).fold(f32::MAX, f32::min);
            let best = mob.iter().filter(|(.., h)| h.alive()).map(|(e, t, _)| {
                let crowd = mob.iter().filter(|(_, o, _)| o.translation.distance(t.translation) < 7.0).count() as f32;
                let far = near(t.translation);
                let near = if (3.0..14.0).contains(&far) { 1.0 } else { 0.2 };
                (crowd * near * (0.1 + clear(t.translation + Vec3::Y * 1.4, t.rotation.to_euler(EulerRot::YXZ).0, from, to)), e)
            }).max_by(|a, b| a.0.total_cmp(&b.0))?;
            (best.0 > 2.0).then_some(Subject::Fighter(best.1))
        }
        Move::Fight { from, to } => {
            // Where two sides are at each other in the open.
            let best = fighters.iter().filter(|(_, p, t, h)| h.alive() && wanted(p.team, t.translation)).map(|(e, _, t, _)| (reel.heat(t.translation, FIGHT_REACH) * (0.2 + clear(t.translation + Vec3::Y * 2.0, 0.0, from, to)), e)).max_by(|a, b| a.0.total_cmp(&b.0))?;
            (best.0 > 2.0).then_some(Subject::Fighter(best.1))
        }
        Move::Ride { kind, from, to } => {
            let best = state.war.vehicles.iter().filter(|v| v.kind == kind && v.hp > 0.0 && v.crewed() && wanted(v.team, v.pos) && (!kind.flies() || v.aloft))
                .map(|v| {
                    let mine = reel.fired.iter().filter(|(by, ..)| v.seats.contains(by)).count() as f32;
                    let going = v.speed.abs().max(v.vel.length()) / v.spec().speed.max(1.0);
                    ((0.15 + going.min(1.0) + mine.min(3.0) * 0.5 + reel.heat(v.pos, 80.0).min(12.0) * 0.08) * (0.1 + clear(v.pos + Vec3::Y * 2.5, v.yaw, from, to)), v.id)
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))?;
            (best.0 > 0.45).then_some(Subject::Vehicle(best.1))
        }
        Move::Run { .. } | Move::Eyes => {
            let (from, to) = if let Move::Run { from, to } = shot.what { (from, to) } else { (Vec3::new(0.0, 5.0, 1.0), Vec3::new(0.0, 5.0, 1.0)) };
            let best = fighters.iter().filter(|(_, p, t, h)| h.alive() && wanted(p.team, t.translation) && state.war.seat(p.id).is_none())
                .map(|(e, p, t, _)| {
                    let mine = reel.fired.iter().filter(|(by, ..)| *by == p.id).count() as f32;
                    let yaw = t.rotation.to_euler(EulerRot::YXZ).0;
                    // (Right behind a tank there is nothing but the tank to see.)
                    let ahead = t.translation + Quat::from_rotation_y(yaw) * Vec3::NEG_Z * 9.0;
                    let shut_in = parked(state, t.translation + Vec3::Y * 1.4, ahead + Vec3::Y * 1.4) || statics.raycast(t.translation + Vec3::Y * 1.5, Quat::from_rotation_y(yaw) * Vec3::NEG_Z, 7.0).is_some();
                    (if shut_in { 0.3 } else { 1.0 } * (mine.min(6.0) * 0.6 + reel.heat(t.translation, FIGHT_REACH).min(14.0) * 0.12) * (0.1 + clear(t.translation + Vec3::Y * 1.5, yaw, from, to)), e)
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))?;
            (best.0 > 0.6).then_some(Subject::Fighter(best.1))
        }
    }
}

/// Does a vehicle stand between there and there?
fn parked(state: &MatchState, eye: Vec3, to: Vec3) -> bool {
    let line = to - eye;
    state.war.vehicles.iter().any(|v| {
        let half = v.spec().half;
        let middle = v.pos + Vec3::Y * half.y;
        // (What is looked at may well sit in one.)
        if middle.distance(to) < half.z + 0.3 {
            return false;
        }
        let k = ((middle - eye).dot(line) / line.length_squared().max(0.01)).clamp(0.0, 1.0);
        (eye + line * k).distance(middle) < half.x.max(half.y) + if k == 0.0 { half.z * 0.6 } else { 0.2 }
    })
}

/// From something facing `yaw` to a camera `place` = (degrees round, degrees up, metres) from it.
fn beside(yaw: f32, place: Vec3) -> Vec3 {
    let (round, lift) = (place.x.to_radians(), place.y.to_radians());
    Quat::from_rotation_y(yaw) * Vec3::new(round.sin() * lift.cos(), lift.sin(), -round.cos() * lift.cos()) * place.z
}

/// A hand that is never quite still: metres or radians, one for each way.
fn sway(t: f32) -> Vec3 {
    Vec3::new((t * 1.31).sin() + 0.5 * (t * 2.93 + 1.0).sin(), (t * 1.73 + 2.0).sin() + 0.5 * (t * 3.37).sin(), (t * 1.07 + 4.0).sin()) * 0.6
}

/// Puts the camera where the shot has it, and takes the picture.
#[allow(clippy::too_many_arguments)]
fn point(
    time: Res<Time>,
    (map, statics, state): (Res<Map>, Res<Statics>, Res<MatchState>),
    mut reel: ResMut<Reel>,
    target: Res<crate::view::WorldTarget>,
    mut commands: Commands,
    mut cameras: Query<(&mut Transform, &mut Projection, &Children, &Camera), With<WorldCamera>>,
    bodies: Query<(&VehicleBody, &Transform), Without<WorldCamera>>,
    (fighters, mob): (Fighters, Mob),
    mut held: Query<&mut Visibility>,
) {
    let reel = &mut *reel;
    let Ok((mut camera, mut lens, children, on)) = cameras.single_mut() else { return };
    let Some(shot) = reel.shots.get(reel.now).cloned() else { return };
    if !matches!(state.phase, Phase::Live | Phase::Night) || reel.subject.is_none() {
        return;
    }
    let k = reel.along(&shot);
    let eased = k * k * (3.0 - 2.0 * k) * 0.6 + k * 0.4;
    let dt = time.delta_secs();
    let above = |p: Vec3| Vec3::new(p.x, map.height(p.x, p.z).max(map.water) + p.y, p.z);
    let follow = |reel: &mut Reel, to: Vec3, yaw: f32, tight: f32| {
        let blend = 1.0 - (-dt * tight).exp();
        let (at, turned) = reel.at.unwrap_or((to, yaw));
        let round = (yaw - turned + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        // (Kept on the subject itself: only its bumps and turns are smoothed.)
        let next = (Vec3::new(to.x, at.y + (to.y - at.y) * (1.0 - (-dt * 14.0).exp()), to.z), turned + round * blend);
        reel.at = Some(next);
        next
    };
    let own = match (shot.what, reel.subject) {
        (Move::Fly { from, to, look }, _) => {
            let eye = above(from).lerp(above(to), eased);
            let floor = map.height(eye.x, eye.z).max(map.water) + 1.6;
            *camera = Transform::from_translation(eye.with_y(eye.y.max(floor))).looking_at(above(look[0]).lerp(above(look[1]), eased), Vec3::Y);
            false
        }
        (Move::Ride { from, to, .. }, Some(Subject::Vehicle(id))) => {
            if let Some((body, at)) = bodies.iter().find(|(b, _)| b.id == id) {
                let lift = body.kind.spec().half.y * 1.1;
                let (at, yaw) = follow(reel, at.translation + Vec3::Y * lift, body.yaw, 2.4);
                place(&mut camera, &map, &statics, at, beside(yaw, from.lerp(to, eased)), 0.0);
            }
            false
        }
        (Move::Run { from, to }, Some(Subject::Fighter(who))) => {
            if let Ok((_, _, at, health)) = fighters.get(who)
                && health.alive()
            {
                let yaw = at.rotation.to_euler(EulerRot::YXZ).0;
                let (at, yaw) = follow(reel, at.translation + Vec3::Y * 1.45, yaw, 5.0);
                place(&mut camera, &map, &statics, at, beside(yaw, from.lerp(to, eased)), 0.35);
            }
            false
        }
        (Move::Mob { from, to }, Some(Subject::Fighter(who))) => {
            if let Ok((_, at, _)) = mob.get(who) {
                reel.at = Some((at.translation + Vec3::Y * 1.3, at.rotation.to_euler(EulerRot::YXZ).0));
            }
            // (Once it is down the camera stays with the others.)
            if let Some((at, yaw)) = reel.at {
                place(&mut camera, &map, &statics, at, beside(yaw, from.lerp(to, eased)), 0.0);
            }
            false
        }
        (Move::Fight { from, to }, Some(Subject::Fighter(who))) => {
            if reel.at.is_none()
                && let Ok((_, _, at, _)) = fighters.get(who)
            {
                // The middle of everybody round them, from the side that shows most of them.
                let near: Vec<Vec3> = fighters.iter().filter(|(_, _, t, h)| h.alive() && t.translation.distance(at.translation) < FIGHT_REACH).map(|(_, _, t, _)| t.translation).collect();
                let middle = near.iter().sum::<Vec3>() / near.len().max(1) as f32;
                let middle = map.ground(middle.x, middle.z) + Vec3::Y * 1.4;
                let leaves: Vec<(Vec3, f32)> = map.foliage().into_iter().filter(|(p, _)| p.distance(middle) < FIGHT_REACH * 1.5).collect();
                let seen = |yaw: f32| {
                    let eyes = [0.0, 0.5, 1.0].map(|k| middle + beside(yaw, from.lerp(to, k)));
                    let open = |eye: Vec3, to: Vec3| {
                        let way = to - eye;
                        let far = way.length().max(0.1);
                        !parked(&state, eye, to) && !oz_sim::bots::leaves_between(&leaves, eye, to) && statics.raycast(eye, way / far, far - 0.6).is_none() && map.raycast(eye, way / far, far) >= far - 0.6
                    };
                    eyes.iter().map(|eye| {
                        let room = if statics.blocked(eye.x, eye.z, eye.y - 1.0, 2.0, 1.2) { 0.0 } else { 1.0 };
                        room * (near.iter().filter(|p| open(*eye, **p + Vec3::Y * 1.3)).count() as f32 + if open(*eye, middle) { 3.0 } else { 0.0 })
                    }).sum::<f32>()
                };
                let yaw = (0..WAYS_ROUND).map(|i| i as f32 / WAYS_ROUND as f32 * std::f32::consts::TAU).max_by(|a, b| seen(*a).total_cmp(&seen(*b))).unwrap_or(0.0);
                reel.at = Some((middle, yaw));
            }
            if let Some((at, yaw)) = reel.at {
                place(&mut camera, &map, &statics, at, beside(yaw, from.lerp(to, eased)), 0.0);
            }
            false
        }
        _ => true,
    };
    if !own {
        let t = reel.clock;
        let still = if matches!(shot.what, Move::Fly { .. }) { 0.25 } else { 1.0 };
        let hand = sway(t) * 0.006 * still + sway(t * 19.0) * 0.022 * reel.jolt;
        let hand = hand * shot.shake;
        camera.rotation *= Quat::from_euler(EulerRot::YXZ, hand.x, hand.y, hand.z);
        if let Projection::Perspective(lens) = &mut *lens {
            lens.fov = (shot.fov / (16.0 / 9.0)).to_radians().max(0.1);
        }
        // No hands or gun of whoever sits at this machine.
        for child in children.iter() {
            if let Ok(mut held) = held.get_mut(child) {
                *held = Visibility::Hidden;
            }
        }
    }
    if !reel.rolling() {
        reel.run_up += 1;
        return;
    }
    if let (Ok(dir), true) = (std::env::var("OPNIX_REEL_DIR"), on.is_active) {
        let dir = format!("{dir}/{}", shot.name);
        let _ = std::fs::create_dir_all(&dir);
        commands.spawn(Screenshot::image(target.0.clone())).observe(crate::devshots::save_ppm(format!("{dir}/{:04}.ppm", reel.frame)));
    }
    reel.frame += 1;
}

/// Puts the camera `off` from what it looks at, or as near to that as walls and ground let it;
/// `aside`: what it looks at stands that far out of the middle.
fn place(camera: &mut Transform, map: &Map, statics: &Statics, at: Vec3, off: Vec3, aside: f32) {
    let far = off.length();
    let way = off / far;
    let reach = statics.raycast(at, way, far + 0.4).map_or(far, |(d, _)| d - 0.4).clamp(far.min(1.6), far);
    let eye = at + way * reach;
    let eye = eye.with_y(eye.y.max(map.height(eye.x, eye.z).max(map.water) + 0.5));
    let side = way.cross(Vec3::Y).normalize_or_zero();
    *camera = Transform::from_translation(eye).looking_at(at + side * aside, Vec3::Y);
}

/// Notes what is heard in this picture, and makes the shot's sound once it is over.
#[allow(clippy::too_many_arguments)]
fn listen(
    mut reel: ResMut<Reel>,
    mut events: MessageReader<PlaySfx>,
    state: Res<MatchState>,
    statics: Res<Statics>,
    cameras: Query<&Transform, With<WorldCamera>>,
    bodies: Query<(&VehicleBody, &Transform), Without<WorldCamera>>,
) {
    let reel = &mut *reel;
    let Ok(ears) = cameras.single() else { return };
    let Some(shot) = reel.shots.get(reel.now).cloned().filter(|_| reel.rolling() && reel.frame > 0) else {
        events.clear();
        return;
    };
    let pan = |at: Vec3| {
        let side = ears.rotation.inverse() * (at - ears.translation);
        (side.x / side.length().max(4.0)).clamp(-1.0, 1.0) * 0.75
    };
    let now = (reel.frame - 1) as f32 / FPS as f32;
    for event in events.read().filter(|e| !e.sfx.musical() && !e.sfx.looping()) {
        let far = event.at.map_or(0.0, |at| at.distance(ears.translation));
        let gain = event.volume * crate::audio::fade(far, event.sfx.carry());
        if gain < 0.004 {
            continue;
        }
        let hidden = event.at.is_some_and(|at| crate::audio::behind(&statics, ears.translation, at));
        let mut space = crate::audio::heard_as(event.sfx, far, hidden, false, Space::Open);
        while !event.sfx.spaces().contains(&space) {
            space = space.next_best().unwrap_or(Space::Open);
        }
        reel.sounds.push(Heard { sfx: event.sfx, space, at: now + event.delay / shot.slow, gain: gain * if hidden { 0.6 } else { 1.0 }, pan: event.at.map_or(0.0, pan), speed: event.pitch * shot.slow.sqrt() });
    }
    for (body, at) in &bodies {
        let far = at.translation.distance(ears.translation);
        let manned = body.power > 0.03 || state.war.vehicle(body.id).is_some_and(|v| v.seats[..SEATS].iter().any(|s| *s != EMPTY));
        if body.hp <= 0.0 || !body.kind.mobile() || !manned || far > 320.0 {
            continue;
        }
        let k = (body.speed.abs().max(body.vel.length()) / body.kind.spec().speed.max(1.0)).min(1.2);
        let gain = 1.0 / (1.0 + (far / 14.0).powi(2)).sqrt();
        let along = if body.kind.flies() { body.vel } else { Quat::from_rotation_y(body.yaw) * Vec3::NEG_Z * body.speed };
        let towards = along.dot((ears.translation - at.translation).normalize_or_zero()) / 340.0;
        let pitch = shot.slow.sqrt() / (1.0 - towards.clamp(-0.3, 0.3));
        let parts: Vec<(Sfx, usize, f32, f32)> = match body.kind {
            Kind::Scout => vec![(Sfx::RotorLight, 0, 1.3 * body.power, 0.4 + 0.65 * body.power)],
            Kind::Gunship | Kind::Transport => vec![(Sfx::RotorHeavy, 0, 1.4 * body.power, 0.4 + 0.65 * body.power)],
            Kind::Jet => vec![(Sfx::JetEngine, 0, 0.7 + 0.8 * k, 0.75 + 0.45 * k)],
            kind => {
                let sfx = match kind { Kind::Jeep => Sfx::EngineLight, Kind::Tank => Sfx::EngineTank, _ => Sfx::EngineDiesel };
                let blend = synth::engines::rig(sfx).blend(0.2 + 0.7 * k);
                let mut parts: Vec<_> = blend.iter().enumerate().map(|(take, (speed, share))| (sfx, take, share * (0.6 + 0.5 * k), *speed)).collect();
                if kind.spec().tracks {
                    parts.push((Sfx::Tracks, 0, 0.7 * (k * 2.0).min(1.0), 0.65 + 0.6 * k));
                }
                parts
            }
        };
        for (sfx, take, loud, speed) in parts {
            reel.loops.entry((body.id, sfx, take)).or_default().push((reel.frame - 1, loud * gain, speed * pitch, pan(at.translation)));
        }
    }
    if now + 1.0 / (FPS as f32) < shot.seconds {
        return;
    }
    info!("reel: filmed {}, {} pictures, {} sounds", shot.name, reel.frame, reel.sounds.len());
    let (sounds, loops) = (std::mem::take(&mut reel.sounds), std::mem::take(&mut reel.loops));
    if let Ok(dir) = std::env::var("OPNIX_REEL_DIR") {
        let path = format!("{dir}/{}.wav", shot.name);
        reel.mixing.push(std::thread::spawn(move || {
            let track = mix(&sounds, &loops, shot.seconds);
            if let Err(error) = std::fs::write(&path, synth::stereo_wav(&track, RATE)) {
                error!("{path}: {error}");
            }
        }));
    }
    (reel.now, reel.run_up, reel.frame, reel.subject, reel.at) = (reel.now + 1, 0, 0, None, None);
}

/// Everything heard in a shot, left and right by turns, with a second more for what rings on.
fn mix(sounds: &[Heard], loops: &HashMap<(u16, Sfx, usize), Vec<(u32, f32, f32, f32)>>, seconds: f32) -> Vec<f32> {
    let frames = ((seconds + 1.0) * RATE as f32) as usize;
    let mut out = vec![0.0f32; frames * 2];
    let mut made: HashMap<(Sfx, Space, u32), synth::Clip> = HashMap::default();
    // One sample of a clip, at a place between two.
    let sample = |clip: &synth::Clip, at: f32, side: usize| {
        let wide = usize::from(clip.channels);
        let (i, rest) = (at as usize, at.fract());
        let get = |i: usize| clip.samples.get(i * wide + side.min(wide - 1)).copied().unwrap_or(0.0);
        get(i) * (1.0 - rest) + get(i + 1) * rest
    };
    let sides = |pan: f32| [(0.5 - pan * 0.5).sqrt() * std::f32::consts::SQRT_2, (0.5 + pan * 0.5).sqrt() * std::f32::consts::SQRT_2];
    for (n, heard) in sounds.iter().enumerate() {
        let take = n as u32 % heard.sfx.takes(heard.space).max(1);
        let clip = made.entry((heard.sfx, heard.space, take)).or_insert_with(|| synth::render_in(heard.sfx, take, heard.space));
        let step = clip.rate as f32 / RATE as f32 * heard.speed;
        let start = (heard.at * RATE as f32) as usize;
        let long = (clip.samples.len() / usize::from(clip.channels)) as f32;
        for (i, frame) in out.as_chunks_mut::<2>().0.iter_mut().skip(start).enumerate() {
            let at = i as f32 * step;
            if at >= long {
                break;
            }
            for (side, gain) in sides(heard.pan).into_iter().enumerate() {
                frame[side] += sample(clip, at, side) * gain * heard.gain;
            }
        }
    }
    let each = RATE / FPS;
    for ((_, sfx, take), line) in loops {
        let clip = synth::render_in(*sfx, *take as u32, Space::Open);
        let long = (clip.samples.len() / usize::from(clip.channels)).max(1) as f32;
        let mut at = 0.0f32;
        let mut was = line.first().map_or(0.0, |l| l.1);
        for (frame, gain, speed, pan) in line {
            let sides = sides(*pan);
            let start = (*frame * each) as usize;
            for i in 0..each as usize {
                let level = was + (gain - was) * i as f32 / each as f32;
                if let Some(frame) = out.get_mut((start + i) * 2..(start + i) * 2 + 2) {
                    for side in 0..2 {
                        frame[side] += sample(&clip, at, side) * sides[side] * level;
                    }
                }
                at = (at + clip.rate as f32 / RATE as f32 * speed) % long;
            }
            was = *gain;
        }
    }
    let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if peak > 0.98 {
        out.iter_mut().for_each(|s| *s *= 0.98 / peak);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_shots_is_read() {
        let shots = read("# a film\ncoast 5 4 fly -200:60:100 0:30:40 look 0:10:0\n\ntank 20 2.5 ride Tank 150:12:9 100:8:7 fov=50 wreck=1.5 near=10:-20\ngun 36 3 eyes slow=0.5\n");
        assert_eq!(shots.len(), 3);
        assert_eq!(shots[0].what, Move::Fly { from: Vec3::new(-200.0, 60.0, 100.0), to: Vec3::new(0.0, 30.0, 40.0), look: [Vec3::new(0.0, 10.0, 0.0); 2] });
        assert_eq!(shots[1].what, Move::Ride { kind: Kind::Tank, from: Vec3::new(150.0, 12.0, 9.0), to: Vec3::new(100.0, 8.0, 7.0) });
        assert_eq!((shots[1].fov, shots[1].wreck, shots[1].near), (50.0, Some(1.5), Some(Vec2::new(10.0, -20.0))));
        assert_eq!((shots[2].what, shots[2].slow), (Move::Eyes, 0.5));
        let cut = read("a 1 2 mob 0:5:4 only=40-90\nb 3 4 eyes skip=1");
        assert_eq!((cut[0].only, cut[0].skip, cut[1].skip), (Some((40, 90)), false, true));
        for bad in ["coast 5", "x 1 2 fly 1:2:3", "x 1 2 ride Boat 0:0:4", "x 1 y eyes"] {
            assert!(read(bad).is_empty(), "{bad}");
        }
    }

    #[test]
    fn only_what_is_wanted_is_drawn() {
        let shot = read("a 1 4 eyes only=40-90").remove(0);
        let at = |run_up: u32, frame: u32| Reel { now: 1, run_up, frame, ..default() }.worth_drawing(&shot);
        assert!(!at(0, 0) && !at(RUN_UP, 10) && !at(RUN_UP, 91));
        assert!(at(RUN_UP, 40 - RUN_UP) && at(RUN_UP, 90));
        let whole = read("a 1 4 eyes").remove(0);
        assert!(Reel { now: 1, run_up: RUN_UP, frame: 0, ..default() }.worth_drawing(&whole));
    }

    #[test]
    fn a_shot_is_heard_where_and_when_it_was_fired() {
        let heard = Heard { sfx: Sfx::Shot(oz_core::synth::Voice::Carbine), space: Space::Open, at: 0.5, gain: 0.5, pan: 0.7, speed: 1.0 };
        let track = mix(&[heard], &HashMap::default(), 1.0);
        let loud = |from: f32, to: f32, side: usize| track[(from * RATE as f32) as usize * 2..(to * RATE as f32) as usize * 2].iter().skip(side).step_by(2).map(|s| s * s).sum::<f32>();
        assert_eq!(loud(0.0, 0.49, 1), 0.0);
        assert!(loud(0.5, 0.8, 1) > 2.0 * loud(0.5, 0.8, 0) && loud(0.5, 0.8, 0) > 0.0);
        assert!(track.iter().all(|s| s.abs() <= 1.0));
    }
}
