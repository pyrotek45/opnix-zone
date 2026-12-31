//! Kill-cam: after you go down, watch how it happened.
//!
//! Every machine keeps a short rolling recording of what it saw: every
//! robot's position, facing, aim, stance and gun, every shot fired and every
//! kill. When the local player dies to another player, a moment later the last
//! few seconds play back at full speed through the killer's eyes: stand-in
//! robots re-enact the moves, the shots fly and sound again, hits flash the
//! killer's hit marker, and it runs on a beat past the kill. The respawn waits
//! for it (the host holds it while [`PlayerInput::watching`] is set), so it is
//! never cut short; Jump / (A) skips it and spawns at once. Nothing else is
//! sent over the network: it replays what this machine already saw, so it works
//! the same offline, hosting and joined.
//!
//! Vehicles are part of it. They go back in time themselves: while a replay runs, `rewind` puts
//! every vehicle (and the record of who sits where) where it was, just for the drawing of the
//! frame, and `put_back` returns them before the simulation sees them. So wheels, turrets,
//! muzzle fire, engines and the camera behind or inside them all work as they do live. A kill by
//! a gun that shoots by itself is seen from behind that gun; one that came out of the sky, from
//! over the victim.
//!
//! It also keeps score of the match for the end screen: every kill is rated
//! (headshots, multi-kills, long shots, streaks) and the best one is kept as a
//! clip that plays behind the awards as the play of the match.

use crate::{
    ClientSet,
    art::Art,
    avatar::{GunCache, Pose, RobotParts, spawn_robot},
    fx::PlaySfx,
    input::Controls,
    ui,
    view::ViewState,
};
use bevy::{light::NotShadowCaster, prelude::*};
use oz_core::{arsenal::{Glass, SLOT_COUNT}, content::ShotLook};
use oz_sim::{
    combat::Projectile,
    killstreak::Aircraft,
    prelude::*,
    war::vehicle::{EMPTY, Gun, Kind, SEATS, Vehicle, VehicleBody, chase},
};
use std::f32::consts::{PI, TAU};
use std::collections::VecDeque;

/// Seconds of history kept.
const KEEP: f32 = 12.0;
/// How much of the run-up to the death is replayed, and how much after it.
const BEFORE: f32 = 3.5;
const AFTER: f32 = 1.0;
/// Seconds after the death before the replay starts.
const DELAY: f32 = 1.0;
/// The play of the match (behind the end screen) is shorter and runs in slow motion
/// around the killing shot.
const FINALE_BEFORE: f32 = 2.6;
const FINALE_AFTER: f32 = 0.6;
const SLOW: f32 = 0.35;
const SLOW_SPAN: f32 = 0.45;
/// Fade in from black at the start, and out to black at the end (seconds).
const FADE_IN: f32 = 0.25;
const FADE_OUT: f32 = 0.3;

#[derive(Clone, Copy, Debug)]
struct Sample {
    id: u8,
    team: u8,
    pos: Vec3,
    yaw: f32,
    pitch: f32,
    flags: u8,
    alive: bool,
    weapon: u8,
    parts: [u8; SLOT_COUNT],
}

#[derive(Clone)]
struct Frame {
    t: f32,
    bodies: Vec<Sample>,
}

#[derive(Clone, Copy)]
struct ShotRecord {
    t: f32,
    by: u8,
    sound: Voice,
    quiet: bool,
    from: Vec3,
    to: Vec3,
    tracer: Paint,
    beam: bool,
}

#[derive(Clone, Copy)]
struct KillRecord {
    t: f32,
    by: u8,
    victim: u8,
    blast: bool,
    head: bool,
}

/// A vehicle as it stood, with who was in it.
#[derive(Clone, Copy)]
struct Hull {
    entity: Entity,
    body: VehicleBody,
    place: Transform,
    seats: [u8; SEATS],
    shots: [u8; 2],
    loaded: f32,
}

/// Something in the air, or a sentry gun: what it was and where it was.
#[derive(Clone, Copy)]
struct Flyer {
    entity: Entity,
    look: ShotLook,
    team: u8,
    place: Transform,
}

/// The machines of a moment, noted less often than the people: they move more evenly.
#[derive(Clone, Default)]
struct Machinery {
    t: f32,
    hulls: Vec<Hull>,
    flyers: Vec<Flyer>,
}

/// Seconds between two of those.
const MACHINE_STEP: f32 = 1.0 / 30.0;

/// Whose view a kill is shown from.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Seen {
    /// The killer's own eyes, or the seat they had in a vehicle.
    Eyes,
    /// Behind a gun of theirs that shot by itself (a sentry gun, a helicopter, a drone), and
    /// where it stood.
    Gun(Option<Entity>, Vec3),
    /// Over the victim: it came from out of sight (shells, bombs).
    Above,
}

/// Something of a replay that others show too (blasts, rounds landing).
#[derive(Message, Clone)]
pub struct Past(pub FxEvent);

/// A robot standing in for a player, and the seat it is in: when it gets a new one it swings
/// over there from where it was.
struct Double {
    id: u8,
    entity: Entity,
    seat: Option<(u16, usize)>,
    from: Vec3,
    moved: f32,
}

struct Replay {
    /// Recorded time now playing, and where it ends.
    clock: f32,
    /// The time shown this frame: the camera and the vehicles were put there before `run`.
    before: f32,
    seen: Seen,
    victim: u8,
    /// The arrow over the victim.
    arrow: Option<Entity>,
    /// Which way an outside camera looks, and the stand-ins of things in flight.
    along: Vec3,
    flyers: Vec<(Entity, Entity)>,
    end: f32,
    death: f32,
    killer: u8,
    ghosts: Vec<Double>,
    overlay: Entity,
    /// The play of the match, looping behind the end screen.
    finale: bool,
    /// Real seconds since it started (for the fade in).
    shown: f32,
    /// The killer's hit marker: seconds left, and whether it marks a kill / a headshot.
    hit: f32,
    hit_kill: bool,
    hit_head: bool,
}

/// One player's match, as this machine saw it.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub id: u8,
    pub kills: u32,
    pub heads: u32,
    pub deaths: u32,
    pub longest: f32,
    pub streak: u32,
    pub best_streak: u32,
    pub best_chain: u32,
    chain: u32,
    last_kill: f32,
    pub blasts: u32,
}

/// The best kill of the match, kept for the end screen.
struct Clip {
    frames: Vec<Frame>,
    shots: Vec<ShotRecord>,
    kills: Vec<KillRecord>,
    machines: Vec<Machinery>,
    blasts: Vec<(f32, Vec3, f32)>,
    victim: u8,
    death: f32,
    killer: u8,
    title: String,
}

#[derive(Resource, Default)]
pub struct KillCam {
    frames: VecDeque<Frame>,
    shots: VecDeque<ShotRecord>,
    kills: VecDeque<KillRecord>,
    machines: VecDeque<Machinery>,
    blasts: VecDeque<(f32, Vec3, f32)>,
    /// The vehicles as they really are, while a replay has them where they were.
    real: Vec<(Entity, VehicleBody, Transform)>,
    real_war: Vec<Vehicle>,
    replay: Option<Replay>,
    /// Our own view as it was before a replay took the camera, put back after it.
    saved_view: Option<ViewState>,
    /// When the local player went down, if a replay may follow.
    pending: Option<f32>,
    was_alive: bool,
    /// Everyone's match so far.
    pub tallies: Vec<Tally>,
    pub first_blood: Option<u8>,
    /// The best kill so far: its score, and the clip once the moment has passed.
    best_score: f32,
    capture: Option<(f32, u8, u8, String)>,
    best: Option<Clip>,
    /// The replay is looking down a scope, if one is there: the HUD draws its glass.
    pub scope: Glass,
    /// While a replay runs: the killer's first-person state, which the view draws instead
    /// of the local player's.
    pub pov: Option<Pov>,
}

/// One frame of someone's first-person view, from a recording.
#[derive(Clone, Copy, Debug)]
pub struct Pov {
    pub at: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub stance: u8,
    pub lean: i8,
    pub aiming: bool,
    pub reloading: bool,
    pub weapon: u8,
    pub parts: [u8; SLOT_COUNT],
    pub shots: u32,
    pub speed: f32,
    /// The seat they had: vehicle, kind and seat.
    pub ride: Option<(u16, Kind, usize)>,
    /// Seen from outside instead: from where, and at what.
    pub watch: Option<(Vec3, Vec3)>,
}

impl Pov {
    /// Where they looked, as their controls had it.
    pub fn look(&self) -> PlayerInput {
        PlayerInput { yaw: self.yaw, pitch: self.pitch, stance: self.stance, buttons: if self.aiming { oz_sim::player::buttons::AIM } else { 0 }, ..default() }
    }

    /// Stand-in components shaped like a live player, for the view code to read.
    pub fn stand_in(&self, base_arsenal: &Arsenal, base_player: &Player) -> (Transform, PlayerInput, Arsenal, oz_sim::player::Mover, Health, Player) {
        let mut arsenal = base_arsenal.clone();
        arsenal.current = self.weapon;
        if let Some(weapon) = arsenal.weapons.get_mut(self.weapon as usize) {
            weapon.owned = true;
            weapon.equipped = self.parts;
            weapon.ammo = weapon.ammo.max(1);
        }
        arsenal.reload = if self.reloading { 1.0 } else { 0.0 };
        arsenal.reload_total = if self.reloading { 2.0 } else { 0.0 };
        arsenal.shots = self.shots;
        let mut buttons = 0;
        if self.aiming {
            buttons |= oz_sim::player::buttons::AIM;
        }
        let input = PlayerInput { yaw: self.yaw, pitch: self.pitch, stance: self.stance, lean: self.lean, weapon: self.weapon, buttons, ..default() };
        let mover = oz_sim::player::Mover { speed: self.speed, grounded: true, ..default() };
        (Transform::from_translation(self.at), input, arsenal, mover, Health { hp: 100.0, max: 100.0 }, base_player.clone())
    }
}

impl KillCam {
    /// Should this cue be shown now? While a replay is on screen only its own shots and blasts are.
    pub fn lets(&self, event: &FxEvent) -> bool {
        self.replay.is_none() || !matches!(event, FxEvent::Shot { .. } | FxEvent::Explosion { .. })
    }

    /// The machines at recorded time `t`, blended between the notes around it.
    fn machinery(&self, t: f32) -> Machinery {
        let after = self.machines.partition_point(|m| m.t < t);
        let (Some(a), b) = (after.checked_sub(1).and_then(|i| self.machines.get(i)).or(self.machines.front()), self.machines.get(after)) else { return default() };
        let Some(b) = b else { return a.clone() };
        let k = ((t - a.t) / (b.t - a.t).max(1e-4)).clamp(0.0, 1.0);
        let blend = |a: Transform, b: Transform| {
            if a.translation.distance(b.translation) > 12.0 {
                return if k < 0.5 { a } else { b };
            }
            Transform { translation: a.translation.lerp(b.translation, k), rotation: a.rotation.slerp(b.rotation, k), scale: a.scale }
        };
        let hulls = a.hulls.iter().map(|h| {
            let Some(n) = b.hulls.iter().find(|n| n.entity == h.entity) else { return *h };
            let turn = |a: f32, b: f32| a + ((b - a + PI).rem_euclid(TAU) - PI) * k;
            let mix = |a: f32, b: f32| a + (b - a) * k;
            let mut body = if k < 0.5 { h.body } else { n.body };
            (body.yaw, body.turret, body.pitch) = (turn(h.body.yaw, n.body.yaw), turn(h.body.turret, n.body.turret), mix(h.body.pitch, n.body.pitch));
            (body.speed, body.power) = (mix(h.body.speed, n.body.speed), mix(h.body.power, n.body.power));
            (body.vel, body.nose) = (h.body.vel.lerp(n.body.vel, k), h.body.nose.lerp(n.body.nose, k));
            Hull { body, place: blend(h.place, n.place), ..if k < 0.5 { *h } else { *n } }
        });
        let flyers = a.flyers.iter().filter_map(|f| {
            let Some(n) = b.flyers.iter().find(|n| n.entity == f.entity) else { return (k < 0.5).then_some(*f) };
            Some(Flyer { place: blend(f.place, n.place), ..*f })
        });
        Machinery { t, hulls: hulls.collect(), flyers: flyers.collect() }
    }

    /// Where somebody sat at recorded time `t`.
    fn seat_at(&self, id: u8, t: f32) -> Option<(u16, Kind, usize)> {
        let at = self.machines.partition_point(|m| m.t <= t).saturating_sub(1);
        self.machines.get(at)?.hulls.iter().find_map(|h| h.seats.iter().position(|s| *s == id).map(|seat| (h.body.id, h.body.kind, seat)))
    }

    /// What a death at `t` is best seen through.
    fn seen(&self, killer: u8, victim: u8, t: f32, blast: bool) -> Seen {
        let Some(v) = self.sample(victim, t - 0.05) else { return Seen::Eyes };
        let chest = v.pos + Vec3::Y;
        // The last round into them came from a gun that shoots by itself.
        let gun = self.shots.iter().rev().find(|s| s.t > t - 0.35 && s.t <= t + 0.05 && s.by == oz_sim::killstreak::DRONE_SHOOTER && s.to.distance(chest) < 1.6 && s.from.distance(s.to) > 2.5);
        if let Some(shot) = gun.filter(|_| !blast) {
            let own = self.machinery(shot.t).flyers.into_iter().filter(|f| f.look.is_air() && f.place.translation.distance(shot.from) < 4.5).min_by(|a, b| a.place.translation.distance(shot.from).total_cmp(&b.place.translation.distance(shot.from)));
            return Seen::Gun(own.map(|f| f.entity), shot.from);
        }
        // A blast far from where the killer was looking: a shell, a bomb or a mine of theirs.
        let Some(k) = self.sample(killer, t - 0.05) else { return Seen::Above };
        let eye = k.pos + Vec3::Y * stance::eye(k.flags & flags::STANCE);
        let off = |s: &Sample, eye: Vec3| (Quat::from_euler(EulerRot::YXZ, s.yaw, s.pitch, 0.0) * Vec3::NEG_Z).angle_between((chest - eye).normalize_or_zero());
        let seat = self.seat_at(killer, t - 0.05);
        let elsewhere = if eye.distance(chest) > 40.0 {
            // From this far it was only them if they were aiming here with something in the last
            // moments (a shell takes a while), or flying over with bombs.
            let armed = seat.is_none_or(|(_, kind, seat)| kind.spec().seats[seat].gun != Gun::None);
            let aimed = (0..9).filter_map(|i| self.sample(killer, t - 0.05 - i as f32 * 0.35)).any(|s| off(&s, s.pos + Vec3::Y * 1.6) < 0.2);
            !(armed && (aimed || seat.is_some_and(|(_, kind, _)| kind.flies())))
        } else {
            !k.alive && seat.is_none() && off(&k, eye) > 0.7
        };
        if blast && elsewhere { Seen::Above } else { Seen::Eyes }
    }

    /// What did it, for the caption.
    fn means(&self, content: &Content, killer: u8, seen: Seen, t: f32) -> String {
        let gun = |s: Seen| match s {
            Seen::Gun(entity, _) => match self.machinery(t - 0.1).flyers.iter().find(|f| Some(f.entity) == entity).map(|f| f.look) {
                Some(ShotLook::Sentry) => "SENTRY GUN",
                Some(ShotLook::Heli) => "ATTACK HELICOPTER",
                Some(ShotLook::Drone) => "DRONE",
                _ => "TURRET",
            },
            _ => "FROM ABOVE",
        };
        if seen != Seen::Eyes {
            return gun(seen).to_string();
        }
        if let Some((_, kind, seat)) = self.seat_at(killer, t - 0.05).filter(|(_, kind, seat)| kind.spec().seats[*seat].gun != Gun::Own) {
            return if kind.mobile() && kind.spec().seats[seat].name != kind.spec().name { format!("{}  -  {}", kind.spec().name, kind.spec().seats[seat].name) } else { kind.spec().name.to_string() };
        }
        self.sample(killer, t).and_then(|s| content.weapons.get(s.weapon as usize)).map_or(String::new(), |w| w.name.to_string())
    }

    /// A replay is on screen.
    pub fn playing(&self) -> bool {
        self.replay.is_some()
    }

    /// A kill cam (not the play of the match behind the results) is on screen: menus wait.
    pub fn holds_input(&self) -> bool {
        self.replay.as_ref().is_some_and(|r| !r.finale)
    }

    /// We are down and a kill cam is coming or playing: the respawn should wait for it.
    pub fn holds_respawn(&self) -> bool {
        self.pending.is_some() || self.replay.as_ref().is_some_and(|r| !r.finale)
    }

    /// Who the replay follows, and when the death was.
    pub fn replay_subject(&self) -> Option<(u8, f32)> {
        self.replay.as_ref().map(|r| (r.killer, r.death))
    }

    /// Recorded positions and aim of one robot (for checking the replay against the truth).
    pub fn track(&self, id: u8) -> Vec<(f32, Vec3, f32, f32)> {
        self.frames.iter().filter_map(|f| f.bodies.iter().find(|b| b.id == id).map(|b| (f.t, b.pos, b.yaw, b.pitch))).collect()
    }

    /// The recorded time the replay is showing.
    pub fn replay_clock(&self) -> Option<f32> {
        self.replay.as_ref().map(|r| r.clock)
    }

    fn tally(&mut self, id: u8) -> &mut Tally {
        if let Some(at) = self.tallies.iter().position(|t| t.id == id) {
            return &mut self.tallies[at];
        }
        self.tallies.push(Tally { id, ..default() });
        self.tallies.last_mut().expect("just pushed")
    }

    /// The end-of-match awards: (award, player id, why).
    pub fn awards(&self) -> Vec<(&'static str, u8, String)> {
        let mut out = Vec::new();
        let top = |key: &dyn Fn(&Tally) -> f32| self.tallies.iter().filter(|t| key(t) > 0.0).max_by(|a, b| key(a).total_cmp(&key(b)));
        if let Some(t) = top(&|t| t.kills as f32 - t.deaths as f32 * 0.01) {
            out.push(("MVP", t.id, format!("{} KILLS  {} DEATHS", t.kills, t.deaths)));
        }
        if let Some(t) = top(&|t| t.heads as f32) {
            out.push(("SHARPSHOOTER", t.id, format!("{} HEADSHOTS", t.heads)));
        }
        if let Some(t) = top(&|t| t.longest) {
            out.push(("LONGSHOT", t.id, format!("{:.0} M KILL", t.longest)));
        }
        if let Some(t) = top(&|t| if t.best_streak >= 3 { t.best_streak as f32 } else { 0.0 }) {
            out.push(("UNSTOPPABLE", t.id, format!("{} KILL STREAK", t.best_streak)));
        }
        if let Some(t) = top(&|t| if t.best_chain >= 2 { t.best_chain as f32 } else { 0.0 }) {
            out.push(("CHAIN REACTION", t.id, chain_name(t.best_chain).to_string()));
        }
        if let Some(t) = top(&|t| t.blasts as f32) {
            out.push(("DEMOLITIONS", t.id, format!("{} BLAST KILLS", t.blasts)));
        }
        if let Some(t) = top(&|t| if t.kills >= 3 { t.kills as f32 / (t.deaths as f32 + 1.0) } else { 0.0 }) {
            out.push(("SURVIVOR", t.id, format!("{:.1} K/D", t.kills as f32 / t.deaths.max(1) as f32)));
        }
        if let Some(id) = self.first_blood {
            out.push(("FIRST BLOOD", id, "OPENED THE SCORING".to_string()));
        }
        out
    }

    /// The play of the match: who made it and what it was.
    pub fn best_play(&self) -> Option<(u8, &str)> {
        self.best.as_ref().map(|c| (c.killer, c.title.as_str()))
    }

    /// One robot's pose at recorded time `t`, blended between the frames around it.
    fn sample(&self, id: u8, t: f32) -> Option<Sample> {
        let after = self.frames.partition_point(|f| f.t < t);
        let find = |index: usize| self.frames.get(index).and_then(|f| f.bodies.iter().find(|b| b.id == id).map(|b| (f.t, *b)));
        let (a, b) = (after.checked_sub(1).and_then(find), find(after));
        match (a, b) {
            (Some((ta, a)), Some((tb, b))) => {
                let k = ((t - ta) / (tb - ta).max(1e-4)).clamp(0.0, 1.0);
                // No sliding across the map when someone respawned between frames.
                if a.pos.distance(b.pos) > 6.0 {
                    return Some(if k < 0.5 { a } else { b });
                }
                let turn = (b.yaw - a.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                Some(Sample { pos: a.pos.lerp(b.pos, k), yaw: a.yaw + turn * k, pitch: a.pitch + (b.pitch - a.pitch) * k, ..if k < 0.5 { a } else { b } })
            }
            (Some((_, a)), None) => Some(a),
            (None, Some((_, b))) => Some(b),
            (None, None) => None,
        }
    }
}

fn chain_name(chain: u32) -> &'static str {
    match chain {
        0 | 1 => "KILL",
        2 => "DOUBLE KILL",
        3 => "TRIPLE KILL",
        4 => "QUAD KILL",
        _ => "RAMPAGE",
    }
}

/// Marks the stand-in robots and tracers of a replay.
#[derive(Component)]
struct Ghost;

#[derive(Component)]
struct ReplayTracer(f32);

pub struct KillCamPlugin;

impl Plugin for KillCamPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<KillCam>()
            .add_message::<Past>()
            .add_systems(OnEnter(MatchPhase::Active), |mut cam: ResMut<KillCam>| *cam = KillCam::default())
            // (Cut off in the middle of one, it must not go on holding the menus' input.)
            .add_systems(OnExit(MatchPhase::Active), |mut cam: ResMut<KillCam>| *cam = KillCam::default())
            .add_systems(First, put_back)
            .add_systems(Update, (record_machines, rewind.in_set(Rewind)).chain().in_set(ClientSet::Present).before(crate::view::FollowPlayer).run_if(in_state(MatchPhase::Active)))
            .add_systems(Update, bait.run_if(in_state(MatchPhase::Active)))
            .add_systems(Update, (record, run, replay_air).chain().in_set(ClientSet::Present).after(crate::spectate::Spectating).before(crate::avatar::AnimateRigs).run_if(in_state(MatchPhase::Active)));
    }
}

fn record(
    time: Res<Time>,
    state: Res<MatchState>,
    content: Res<Content>,
    mut cam: ResMut<KillCam>,
    mut events: MessageReader<FxEvent>,
    players: Query<(&Player, &Transform, &PlayerInput, &Health, Option<&Arsenal>)>,
    mut was_live: Local<bool>,
) {
    let now = time.elapsed_secs();
    let live = state.phase == Phase::Live;
    // The kill that wins it counts like any other, and is filmed to its end.
    let last = *was_live && state.phase == Phase::Won;
    if !live && !last {
        events.clear();
        *was_live = false;
        return;
    }
    if !*was_live {
        // A new match: a clean sheet.
        *was_live = true;
        cam.tallies.clear();
        cam.first_blood = None;
        cam.best_score = 0.0;
        cam.capture = None;
        cam.best = None;
        cam.frames.clear();
        cam.shots.clear();
        cam.kills.clear();
        cam.machines.clear();
        cam.blasts.clear();
    }
    for event in events.read() {
        match event {
            FxEvent::Shot { by, sound, quiet, from, to, tracer, beam, .. } => {
                cam.shots.push_back(ShotRecord { t: now, by: *by, sound: *sound, quiet: *quiet, from: *from, to: *to, tracer: *tracer, beam: *beam });
            }
            FxEvent::Explosion { at, radius } => cam.blasts.push_back((now, *at, *radius)),
            FxEvent::Killed { victim, by, head, blast } if victim != by => {
                cam.kills.push_back(KillRecord { t: now, by: *by, victim: *victim, blast: *blast, head: *head });
                let at = |id: u8| players.iter().find(|(p, ..)| p.id == id).map(|(_, t, ..)| t.translation);
                let distance = at(*victim).zip(at(*by)).map_or(0.0, |(a, b)| a.distance(b));
                if cam.first_blood.is_none() {
                    cam.first_blood = Some(*by);
                }
                cam.tally(*victim).deaths += 1;
                cam.tally(*victim).streak = 0;
                let t = cam.tally(*by);
                t.kills += 1;
                t.heads += *head as u32;
                t.blasts += *blast as u32;
                t.longest = t.longest.max(distance);
                t.streak += 1;
                t.best_streak = t.best_streak.max(t.streak);
                t.chain = if now - t.last_kill < 4.5 { t.chain + 1 } else { 1 };
                t.last_kill = now;
                t.best_chain = t.best_chain.max(t.chain);
                let (chain, streak) = (t.chain, t.streak);
                // How good a play was it?
                let score = 1.0 + if *head { 0.6 } else { 0.0 } + (chain - 1) as f32 * 1.6 + distance / 40.0 + if streak >= 5 { 0.5 } else { 0.0 };
                if score > cam.best_score {
                    cam.best_score = score;
                    let title = if chain >= 2 {
                        chain_name(chain).to_string()
                    } else if distance > 45.0 {
                        format!("{distance:.0} M {}", if *head { "HEADSHOT" } else { "LONGSHOT" })
                    } else if *head {
                        "HEADSHOT".to_string()
                    } else if *blast {
                        "BLAST KILL".to_string()
                    } else {
                        "TAKEDOWN".to_string()
                    };
                    cam.capture = Some((now, *by, *victim, title));
                }
            }
            FxEvent::Killed { victim, .. } => {
                cam.tally(*victim).deaths += 1;
                cam.tally(*victim).streak = 0;
            }
            _ => {}
        }
    }
    let bodies = players
        .iter()
        .map(|(player, transform, input, health, arsenal)| {
            let parts = arsenal
                .and_then(|a| a.weapons.get(input.weapon as usize))
                .map(|w| w.equipped)
                .or_else(|| state.roster.iter().find(|r| r.id == player.id && r.weapon == input.weapon).map(|r| r.parts))
                .or_else(|| content.weapons.get(input.weapon as usize).map(|d| d.defaults))
                .unwrap_or([0; SLOT_COUNT]);
            let lean = match input.lean {
                l if l < 0 => flags::LEAN_LEFT,
                l if l > 0 => flags::LEAN_RIGHT,
                _ => 0,
            };
            let flags = (player.flags & !(flags::STANCE | flags::LEAN_LEFT | flags::LEAN_RIGHT))
                | input.stance.max(player.flags & flags::STANCE)
                | if input.lean != 0 { lean } else { player.flags & (flags::LEAN_LEFT | flags::LEAN_RIGHT) };
            Sample { id: player.id, team: player.team, pos: transform.translation, yaw: input.yaw, pitch: input.pitch, flags, alive: health.alive(), weapon: input.weapon, parts }
        })
        .collect();
    cam.frames.push_back(Frame { t: now, bodies });
    // A great play just happened: once its moment has passed, keep it.
    if let Some((death, killer, victim, title)) = cam.capture.clone()
        && now - death > FINALE_AFTER + 0.1
    {
        cam.capture = None;
        let window = |t: f32| t >= death - FINALE_BEFORE && t <= death + FINALE_AFTER;
        let frames = cam.frames.iter().filter(|f| window(f.t)).cloned().collect();
        let shots = cam.shots.iter().filter(|s| window(s.t)).copied().collect();
        let kills = cam.kills.iter().filter(|k| window(k.t)).copied().collect();
        let machines = cam.machines.iter().filter(|m| window(m.t)).cloned().collect();
        let blasts = cam.blasts.iter().filter(|b| window(b.0)).copied().collect();
        cam.best = Some(Clip { frames, shots, kills, machines, blasts, victim, death, killer, title });
    }
    *was_live = live || cam.capture.is_some();
    while cam.frames.front().is_some_and(|f| f.t < now - KEEP) {
        cam.frames.pop_front();
    }
    while cam.shots.front().is_some_and(|s| s.t < now - KEEP) {
        cam.shots.pop_front();
    }
    while cam.machines.front().is_some_and(|m| m.t < now - KEEP) {
        cam.machines.pop_front();
    }
    while cam.blasts.front().is_some_and(|b| b.0 < now - KEEP) {
        cam.blasts.pop_front();
    }
    while cam.kills.front().is_some_and(|k| k.t < now - KEEP) {
        cam.kills.pop_front();
    }
}

/// The live robots, hidden while a replay's stand-ins take their place.
type LiveRobots<'w, 's> = Query<'w, 's, &'static mut Visibility, (With<crate::avatar::PlayerRobot>, Without<Ghost>)>;

/// The parts of a replay's screen that change while it plays.
#[derive(Component, Clone, Copy)]
enum ReplayUi {
    /// Full-screen black for the fades.
    Curtain,
    /// The killer's hip-fire crosshair (four ticks).
    Tick,
    /// The killer's hit marker (four corners).
    Mark,
}

/// Black fading off the screen after a replay, over the moment the respawn lands.
#[derive(Component)]
struct FadeOut(f32);

/// Ends a replay: stand-ins and overlay go, the live robots and our own view come back.
fn finish(cam: &mut KillCam, view: &mut ViewState, commands: &mut Commands, robots: &mut LiveRobots) {
    let Some(replay) = cam.replay.take() else {
        return;
    };
    for double in &replay.ghosts {
        commands.entity(double.entity).despawn();
    }
    for (_, stand_in) in &replay.flyers {
        commands.entity(*stand_in).despawn();
    }
    if let Some(arrow) = replay.arrow {
        commands.entity(arrow).despawn();
    }
    commands.entity(replay.overlay).despawn();
    cam.scope = Glass::None;
    cam.pov = None;
    if let Some(saved) = cam.saved_view.take() {
        *view = ViewState::after_replay(saved);
    }
    for mut visibility in robots.iter_mut() {
        if *visibility == Visibility::Hidden {
            *visibility = Visibility::Inherited;
        }
    }
}

/// The present's smoke, fire and flying bits. A replay starts without them: what killed you would
/// still be burning in front of the camera before it has happened.
type Leftovers<'w, 's> = Query<'w, 's, Entity, Or<(With<crate::punch::Bit>, With<crate::punch::Flare>, With<crate::fx::Particle>)>>;

/// The air as it was before.
fn clear_air(commands: &mut Commands, sparks: &mut crate::particles::Sparks, leftovers: &Leftovers) {
    sparks.0.live.clear();
    for entity in leftovers {
        commands.entity(entity).despawn();
    }
}

/// Takes the camera for a replay starting at `start` through `killer`'s eyes: our own view
/// is kept aside, and theirs starts clean, already holding their gun.
fn take_view(cam: &mut KillCam, view: &mut ViewState, killer: u8, start: f32) {
    let first = cam.sample(killer, start);
    let shots = cam.shots.iter().filter(|s| s.by == killer && s.t <= start).count() as u32;
    if cam.saved_view.is_none() {
        cam.saved_view = Some(view.clone());
    }
    *view = match first {
        Some(s) => ViewState::for_replay(s.weapon, shots, stance::eye(s.flags & flags::STANCE), s.flags & flags::AIMING != 0),
        None => ViewState::for_replay(0, shots, stance::eye(stance::STAND), false),
    };
}

#[allow(clippy::too_many_arguments)]
fn run(
    time: Res<Time>,
    (controls, settings, death): (Res<Controls>, Res<crate::settings::Settings>, Res<crate::fx::DeathInfo>),
    (art, parts, content, state): (Res<Art>, Res<RobotParts>, Res<Content>, Res<MatchState>),
    (mut guns, mut meshes): (ResMut<GunCache>, ResMut<Assets<Mesh>>),
    mut cam: ResMut<KillCam>,
    mut view: ResMut<ViewState>,
    mut sounds: MessageWriter<PlaySfx>,
    mut commands: Commands,
    local: Query<(&Player, &Health), With<LocalPlayer>>,
    mut robots: LiveRobots,
    mut ghosts: Query<(&mut Transform, &mut Pose, &mut Visibility), (With<Ghost>, Without<crate::avatar::PlayerRobot>)>,
    mut tracers: Query<(Entity, &mut ReplayTracer)>,
    mut furniture: Query<(&ReplayUi, &mut BackgroundColor), Without<FadeOut>>,
    mut fades: Query<(Entity, &mut FadeOut, &mut BackgroundColor), Without<ReplayUi>>,
    (mut sparks, leftovers): (ResMut<crate::particles::Sparks>, Leftovers),
    (hulls, mut past, map, statics, screen): (Query<(&VehicleBody, &Transform, Option<&crate::war::Machine>), Without<Ghost>>, MessageWriter<Past>, Res<Map>, Res<Statics>, Res<crate::ui::Screen>),
) {
    // A menu that stops the clock ends the replay: it would hold that menu's input for good.
    let menus = screen.is_settings() || matches!(*screen, crate::ui::Screen::Pause | crate::ui::Screen::Help);
    let now = time.elapsed_secs();
    // (In real time on a slow machine too, or the respawn would come before the shot does.)
    let dt = time.delta_secs().min(0.25);
    for (entity, mut tracer) in &mut tracers {
        tracer.0 -= dt;
        if tracer.0 <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
    for (entity, mut fade, mut color) in &mut fades {
        fade.0 -= dt;
        if fade.0 <= 0.0 {
            commands.entity(entity).despawn();
        } else {
            color.0 = Color::BLACK.with_alpha((fade.0 / FADE_OUT).min(1.0));
        }
    }
    let Ok((me, health)) = local.single() else {
        return;
    };

    // Watch for our own death.
    if health.alive() {
        cam.was_alive = true;
        cam.pending = None;
    } else if cam.was_alive {
        cam.was_alive = false;
        cam.pending = Some(now);
    }
    let finale = cam.replay.as_ref().is_some_and(|r| r.finale);
    if (health.alive() || state.phase != Phase::Live) && !finale {
        finish(&mut cam, &mut view, &mut commands, &mut robots);
        cam.pending = None;
    }
    if finale && state.phase != Phase::Won {
        finish(&mut cam, &mut view, &mut commands, &mut robots);
    }
    // The match is won: the play of the match loops behind the end screen.
    if state.phase == Phase::Won
        && cam.replay.is_none()
        && cam.capture.is_none()
        && let Some(clip) = cam.best.take()
    {
        let ghosts = spawn_ghosts(&mut commands, &art, &parts, &content, &mut guns, &mut meshes, &clip.frames, clip.death - FINALE_BEFORE, clip.death + FINALE_AFTER);
        let name = state.roster.iter().find(|r| r.id == clip.killer).map_or("?".to_string(), |r| r.name.clone());
        let start = clip.frames.first().map_or(clip.death, |f| f.t);
        cam.frames = clip.frames.iter().cloned().collect();
        cam.shots = clip.shots.iter().copied().collect();
        cam.kills = clip.kills.iter().copied().collect();
        cam.machines = clip.machines.iter().cloned().collect();
        cam.blasts = clip.blasts.iter().copied().collect();
        let blast = clip.kills.iter().any(|k| k.victim == clip.victim && k.by == clip.killer && k.blast);
        let seen = cam.seen(clip.killer, clip.victim, clip.death, blast);
        let weapon = cam.means(&content, clip.killer, seen, clip.death);
        let overlay = overlay(&mut commands, "PLAY OF THE MATCH", &format!("{name}  -  {}", clip.title), &weapon, "");
        clear_air(&mut commands, &mut sparks, &leftovers);
        take_view(&mut cam, &mut view, clip.killer, start);
        cam.replay = Some(Replay { before: start, seen, victim: clip.victim, arrow: None, along: Vec3::ZERO, flyers: Vec::new(), clock: start, end: clip.death + FINALE_AFTER, death: clip.death, killer: clip.killer, ghosts, overlay, finale: true, shown: 0.0, hit: 0.0, hit_kill: false, hit_head: false });
        cam.best = Some(clip);
    }

    // Start once we know who did it.
    if let Some(died) = cam.pending
        && cam.replay.is_none()
        && !menus
        && now - died >= DELAY
    {
        let killer = death.killer.filter(|k| *k != me.id);
        if let Some(killer) = killer {
            cam.pending = None;
            let start = (died - BEFORE).max(cam.frames.front().map_or(died, |f| f.t));
            if cam.frames.iter().any(|f| f.t >= start && f.t <= died && f.bodies.iter().any(|b| b.id == killer)) {
                let blast = cam.kills.iter().any(|k| k.victim == me.id && k.by == killer && k.blast && (k.t - died).abs() < 0.3);
                let seen = cam.seen(killer, me.id, died, blast);
                let frames: Vec<Frame> = cam.frames.iter().cloned().collect();
                let ghosts = spawn_ghosts(&mut commands, &art, &parts, &content, &mut guns, &mut meshes, &frames, start, died + AFTER);
                // How far off you the killer's recorded aim was when you went down (degrees).
                if let (Some(k), Some(v)) = (cam.sample(killer, died - 0.05), cam.sample(me.id, died - 0.05)) {
                    let eye = k.pos + Vec3::Y * stance::eye(k.flags & flags::STANCE);
                    let look = Quat::from_euler(EulerRot::YXZ, k.yaw, k.pitch, 0.0) * Vec3::NEG_Z;
                    let off = look.angle_between((v.pos + Vec3::Y - eye).normalize_or_zero()).to_degrees();
                    info!("kill cam: killer {killer} aim {off:.1} deg off the victim at {:.1} m", eye.distance(v.pos));
                }
                // A bright marker over your own stand-in, so you can see yourself in their sights.
                let arrow = commands.spawn((MatchEntity, VictimArrow, Mesh3d(art.primitive(Shape::Shard)), MeshMaterial3d(art.paint(Paint::Red)), Transform::from_scale(Vec3::ZERO), NotShadowCaster)).id();
                let name = state.roster.iter().find(|r| r.id == killer).map_or("?".to_string(), |r| r.name.clone());
                let weapon = cam.means(&content, killer, seen, died);
                let skip = if controls.gamepad { format!("({})", controls.pad(GamepadButton::South)) } else { settings.bindings.label(crate::bindings::Action::Jump) };
                let overlay = overlay(&mut commands, "KILLCAM", &format!("KILLED BY  {name}"), &weapon, &format!("[{skip}]  SKIP"));
                clear_air(&mut commands, &mut sparks, &leftovers);
                take_view(&mut cam, &mut view, killer, start);
                cam.replay = Some(Replay { before: start, seen, victim: me.id, arrow: Some(arrow), along: Vec3::ZERO, flyers: Vec::new(), clock: start, end: died + AFTER, death: died, killer, ghosts, overlay, finale: false, shown: 0.0, hit: 0.0, hit_kill: false, hit_head: false });
            }
        } else if now - died > 1.6 {
            // Nobody to blame (a fall, our own grenade): no replay.
            cam.pending = None;
        }
    }

    let Some(mut replay) = cam.replay.take() else {
        return;
    };
    if replay.finale && replay.clock >= replay.end {
        // Round again.
        replay.clock = cam.frames.front().map_or(replay.death - FINALE_BEFORE, |f| f.t);
    } else if !replay.finale && (replay.clock >= replay.end || menus || (replay.shown > 0.2 && (controls.jump_pressed || controls.ui.accept))) {
        // Over, or skipped: back to our own eyes, through black, and the respawn comes.
        cam.replay = Some(replay);
        finish(&mut cam, &mut view, &mut commands, &mut robots);
        if !health.alive() {
            commands.spawn((
                MatchEntity,
                FadeOut(FADE_OUT),
                Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
                BackgroundColor(Color::BLACK),
                GlobalZIndex(crate::layers::CURTAIN),
            ));
        }
        return;
    }
    // The play of the match slows down around the killing shot; a kill cam runs in real time.
    let slow = replay.finale && (replay.clock - replay.death).abs() < SLOW_SPAN;
    let before = replay.clock;
    replay.before = before;
    replay.clock += dt * if slow { SLOW } else { 1.0 };
    replay.shown += dt;
    replay.hit = (replay.hit - dt).max(0.0);

    for mut visibility in robots.iter_mut() {
        if *visibility != Visibility::Hidden {
            *visibility = Visibility::Hidden;
        }
    }
    let recording: &KillCam = &cam;
    for double in &mut replay.ghosts {
        let (id, entity) = (&double.id, &double.entity);
        let Ok((mut transform, mut pose, mut shown)) = ghosts.get_mut(*entity) else {
            continue;
        };
        let seat = recording.seat_at(*id, before);
        // Seen through the killer's eyes: their own body stays out of the shot, unless we look
        // at them from behind their vehicle. Whoever is behind armour is out of sight anyway.
        let looking = *id == replay.killer && replay.seen == Seen::Eyes && !seat.is_some_and(|(_, kind, seat)| chase(kind, seat));
        let wanted = if looking || seat.is_some_and(|(_, kind, seat)| kind.spec().seats[seat].shut) { Visibility::Hidden } else { Visibility::Inherited };
        if *shown != wanted {
            *shown = wanted;
        }
        // (The camera and the vehicles are at this moment too, and move on together next frame.)
        let Some(s) = recording.sample(*id, before) else {
            continue;
        };
        let earlier = recording.sample(*id, before - 0.08).unwrap_or(s);
        transform.translation = s.pos;
        transform.rotation = Quat::from_rotation_y(s.yaw);
        let moved = (s.pos - earlier.pos).xz();
        let forward = Vec2::new(-s.yaw.sin(), -s.yaw.cos());
        let going = if seat.is_some() { Vec2::ZERO } else { (moved / 0.08).clamp_length_max(9.0) };
        pose.speed += (going.dot(forward) - pose.speed) * 0.3;
        pose.strafe += (going.dot(Vec2::new(-forward.y, forward.x)) - pose.strafe) * 0.3;
        pose.rise = (s.pos.y - earlier.pos.y) / 0.08;
        pose.airborne = s.alive && seat.is_none() && (pose.rise > 3.2 || pose.rise < -4.5);
        pose.turning = (s.yaw - earlier.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) / 0.08 - std::f32::consts::PI / 0.08;
        pose.stance = s.flags & flags::STANCE;
        pose.pitch = s.pitch;
        pose.aiming = s.flags & flags::AIMING != 0;
        pose.reloading = s.flags & flags::RELOADING != 0;
        pose.sprinting = s.flags & flags::SPRINTING != 0;
        pose.dead = !s.alive;
        let gun = content.weapons.get(s.weapon as usize);
        pose.shoulder = gun.is_some_and(|def| def.shoulder_fired());
        pose.reload_time = gun.map_or(0.0, |def| def.reload);
        let lean = flags::lean(s.flags) as f32;
        pose.lean += (lean - pose.lean) * 0.25;
        // In a vehicle: sitting or standing in it, hands on what they work.
        let ride = seat.filter(|_| s.alive);
        pose.seated = ride.map_or(0, |(_, kind, seat)| if crate::war::board::sits(kind, seat) { 1 } else { 2 });
        pose.sole = ride.and_then(|(_, kind, seat)| crate::war::board::sole(kind, seat));
        pose.low = ride.is_some_and(|(_, kind, seat)| crate::war::board::low(kind, seat));
        pose.unarmed = ride.is_some_and(|(_, kind, seat)| kind.spec().seats[seat].gun != Gun::Own);
        let back = transform.rotation.inverse();
        let hull = |id: u16| hulls.iter().find(|(b, ..)| b.id == id);
        let crew = ride.and_then(|(id, _, seat)| hull(id).and_then(|(body, place, machine)| crate::war::crew(body, place, machine, seat, (s.yaw, s.pitch))));
        if let Some((id, _, seat)) = ride
            && let Some((body, place, _)) = hull(id)
        {
            transform.translation = body.seat(place, seat);
        }
        pose.frame = crew.as_ref().map(|c| back * c.frame);
        pose.hands = crew.and_then(|c| c.hands).map(|hands| hands.map(|h| back * (h - transform.translation)));
        // Into another place, or out: over there in an arc, not in one frame.
        let now_in = ride.map(|(id, _, seat)| (id, seat));
        if now_in != double.seat {
            double.seat = now_in;
            let gap = double.from - transform.translation;
            (double.from, double.moved) = (gap, if s.alive && gap.length() < 7.0 { 0.0 } else { 1.0 });
        }
        if double.moved < 1.0 {
            double.moved = (double.moved + dt / crate::war::CLIMB).min(1.0);
            let k = double.moved;
            pose.hop = back * (double.from * (1.0 - k * k * (3.0 - 2.0 * k))) + Vec3::Y * (k * PI).sin() * 0.45;
        } else {
            double.from = transform.translation;
            pose.hop = Vec3::ZERO;
        }
    }

    // The shots fired in this slice of the recording fly and sound again.
    for shot in recording.shots.iter().filter(|s| s.t > before && s.t <= replay.clock) {
        let span = shot.to - shot.from;
        let length = span.length();
        if length < 0.05 {
            continue;
        }
        let dir = span / length;
        let own = shot.by == replay.killer && replay.seen == Seen::Eyes && recording.seat_at(shot.by, shot.t).is_none_or(|(_, kind, seat)| kind.spec().seats[seat].gun == Gun::Own);
        past.write(Past(FxEvent::Shot { by: shot.by, sound: shot.sound, from: shot.from, to: shot.to, beam: shot.beam, tracer: shot.tracer, quiet: shot.quiet, muzzle_flash: 0, local: false }));
        sounds.write(PlaySfx::shot(shot.sound, shot.quiet, (!own).then_some(shot.from)));
        // The killer's rounds leave from the screen: they start a little ahead and thin, as
        // our own do, instead of a bar out of the middle of the view.
        let ahead = if own { (1.2f32).min(length * 0.5) } else { 0.0 };
        let reach = length - ahead;
        let width = if shot.beam {
            0.05
        } else if own {
            0.018
        } else {
            0.03
        };
        commands.spawn((
            MatchEntity,
            Ghost,
            ReplayTracer(if slow { 0.2 } else { 0.06 }),
            Mesh3d(art.primitive(Shape::Cube)),
            MeshMaterial3d(art.paint(if shot.beam { Paint::Aether } else { shot.tracer })),
            Transform::from_translation(shot.from + dir * (ahead + reach * 0.5)).with_rotation(Quat::from_rotation_arc(Vec3::Z, dir)).with_scale(Vec3::new(width, width, reach)),
            NotShadowCaster,
        ));
        // Rounds landing on someone spark, ring off the plating and mark the killer's hit.
        let struck = replay.ghosts.iter().any(|d| d.id != shot.by && recording.sample(d.id, shot.t).is_some_and(|b| b.alive && (b.pos + Vec3::Y).distance(shot.to) < 0.9));
        if struck && !shot.beam {
            commands.spawn((
                MatchEntity,
                Ghost,
                ReplayTracer(0.07),
                Mesh3d(art.primitive(Shape::Shard)),
                MeshMaterial3d(art.paint(Paint::Spark)),
                Transform::from_translation(shot.to).with_scale(Vec3::splat(0.14)),
                NotShadowCaster,
            ));
            sounds.write(PlaySfx::new(Sfx::ImpactMetal, Some(shot.to)).quiet(0.7));
        }
        // (Their vehicle's gun, or the gun they put there, marks its hits like their own.)
        let theirs = own || match replay.seen {
            Seen::Gun(_, at) => shot.by == oz_sim::killstreak::DRONE_SHOOTER && shot.from.distance(at) < 25.0,
            _ => false,
        };
        if struck && theirs && !replay.hit_kill {
            replay.hit = 0.14;
            replay.hit_head = false;
            sounds.write(PlaySfx::ui(Sfx::HitTick).quiet(0.85));
        }
    }
    for blast in recording.blasts.iter().filter(|b| b.0 > before && b.0 <= replay.clock) {
        past.write(Past(FxEvent::Explosion { at: blast.1, radius: blast.2 }));
    }
    for kill in recording.kills.iter().filter(|k| k.by == replay.killer && k.t > before && k.t <= replay.clock) {
        replay.hit = 0.35;
        replay.hit_kill = true;
        replay.hit_head = kill.head;
        sounds.write(PlaySfx::ui(if kill.head { Sfx::KillHeadshot } else { Sfx::KillConfirm }));
    }
    if replay.hit <= 0.0 {
        replay.hit_kill = false;
    }

    // Through the killer's eyes: the normal first-person view (camera, hands, gun, aim,
    // scope, recoil) is drawn from the killer's recorded state, as they saw it (see `view`).
    let watch = outside(recording, &mut replay, &map, &statics, dt);
    let pov = recording.sample(replay.killer, replay.clock).or_else(|| recording.sample(replay.victim, replay.clock)).map(|killer| {
        let earlier = recording.sample(replay.killer, replay.clock - 0.1).unwrap_or(killer);
        let shots = recording.shots.iter().filter(|s| s.by == replay.killer && s.t <= replay.clock).count() as u32;
        Pov {
            at: killer.pos,
            yaw: killer.yaw,
            pitch: killer.pitch,
            stance: killer.flags & flags::STANCE,
            lean: flags::lean(killer.flags),
            aiming: killer.flags & flags::AIMING != 0 && watch.is_none(),
            reloading: killer.flags & flags::RELOADING != 0,
            ride: recording.seat_at(replay.killer, replay.clock).filter(|_| watch.is_none() && killer.alive),
            watch,
            weapon: killer.weapon,
            parts: killer.parts,
            shots,
            speed: (killer.pos - earlier.pos).xz().length() / 0.1,
        }
    });
    cam.scope = Glass::None;
    cam.pov = pov;

    // (A crosshair where a gun is aimed by eye; the ring of a heavy gun is the vehicle's own.)
    let plain = replay.seen != Seen::Above && !pov.and_then(|p| p.ride).is_some_and(|(_, kind, seat)| kind.spec().seats[seat].gun == Gun::None);
    // Fades, the killer's crosshair (not down the sights) and their hit marker.
    let fade_in = 1.0 - (replay.shown / FADE_IN).clamp(0.0, 1.0);
    let fade_out = if replay.finale { 0.0 } else { ((replay.clock - (replay.end - FADE_OUT)) / FADE_OUT).clamp(0.0, 1.0) };
    let mark = if replay.hit_kill {
        Color::srgb(1.0, 0.25, 0.2)
    } else if replay.hit_head {
        Color::srgb(1.0, 0.85, 0.3)
    } else {
        Color::WHITE
    };
    for (part, mut color) in &mut furniture {
        let wanted = match part {
            ReplayUi::Curtain => Color::BLACK.with_alpha(fade_in.max(fade_out)),
            ReplayUi::Tick if view.ads < 0.5 && plain => Color::WHITE.with_alpha(0.75),
            ReplayUi::Tick => Color::NONE,
            ReplayUi::Mark if replay.hit > 0.0 => mark.with_alpha((replay.hit / 0.14).min(1.0).sqrt()),
            ReplayUi::Mark => Color::NONE,
        };
        if color.0 != wanted {
            color.0 = wanted;
        }
    }
    cam.replay = Some(replay);
}

/// The vehicles are where the replay has them after this.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Rewind;

/// The arrow over the victim of a replay.
#[derive(Component)]
struct VictimArrow;

/// Notes where every machine is, as it really is.
#[allow(clippy::type_complexity)]
fn record_machines(time: Res<Time>, state: Res<MatchState>, mut cam: ResMut<KillCam>, hulls: Query<(Entity, &VehicleBody, &Transform)>, flyers: Query<(Entity, &Transform, Option<&Projectile>, Option<&Aircraft>), (Or<(With<Projectile>, With<Aircraft>)>, Without<Ghost>)>) {
    let now = time.elapsed_secs();
    if state.phase != Phase::Live || cam.machines.back().is_some_and(|m| now - m.t < MACHINE_STEP && now >= m.t) {
        return;
    }
    let hulls = hulls
        .iter()
        .map(|(entity, body, place)| {
            let v = state.war.vehicle(body.id);
            Hull { entity, body: *body, place: *place, seats: v.map_or([EMPTY; SEATS], |v| v.seats), shots: v.map_or([0; 2], |v| [v.shots, v.roof_shots]), loaded: v.map_or(1.0, |v| v.loaded) }
        })
        .collect();
    let flyers = flyers
        .iter()
        .filter_map(|(entity, place, shot, craft)| Some(Flyer { entity, look: shot.map(|s| s.look).or(craft.map(|c| c.look))?, team: shot.map(|s| s.team).or(craft.map(|c| c.team))?, place: *place }))
        .collect();
    cam.machines.push_back(Machinery { t: now, hulls, flyers });
}

/// Puts the vehicles where they were at the moment on screen (see the top of this file).
fn rewind(mut cam: ResMut<KillCam>, mut state: ResMut<MatchState>, mut hulls: Query<(&mut VehicleBody, &mut Transform)>) {
    let Some(t) = cam.replay.as_ref().map(|r| r.clock) else { return };
    let then = cam.machinery(t);
    let war = &mut state.bypass_change_detection().war;
    if cam.real_war.is_empty() {
        cam.real_war = war.vehicles.clone();
    }
    for h in &then.hulls {
        if let Ok((mut body, mut place)) = hulls.get_mut(h.entity) {
            cam.real.push((h.entity, *body, *place));
            (*body, *place) = (h.body, h.place);
        }
        if let Some(v) = war.vehicles.iter_mut().find(|v| v.id == h.body.id) {
            (v.seats, v.shots, v.roof_shots, v.loaded) = (h.seats, h.shots[0], h.shots[1], h.loaded);
            (v.pos, v.yaw, v.turret, v.pitch, v.hp) = (h.place.translation, h.body.yaw, h.body.turret, h.body.pitch, h.body.hp);
            (v.speed, v.vel, v.nose, v.aloft, v.power) = (h.body.speed, h.body.vel, h.body.nose, h.body.aloft, h.body.power);
        }
    }
}

/// Before anything else of the next frame: every vehicle as it really is.
fn put_back(mut cam: ResMut<KillCam>, state: Option<ResMut<MatchState>>, mut hulls: Query<(&mut VehicleBody, &mut Transform)>) {
    for (entity, body, place) in std::mem::take(&mut cam.real) {
        if let Ok((mut b, mut p)) = hulls.get_mut(entity) {
            (*b, *p) = (body, place);
        }
    }
    let war = std::mem::take(&mut cam.real_war);
    if let Some(mut state) = state.filter(|_| !war.is_empty()) {
        state.bypass_change_detection().war.vehicles = war;
    }
}

/// Where an outside camera of a replay stands and what it looks at: behind the gun that did it,
/// swinging round after the victim, or over the victim for what came from the sky.
fn outside(cam: &KillCam, replay: &mut Replay, map: &GameMap, statics: &oz_core::collide::StaticWorld, dt: f32) -> Option<(Vec3, Vec3)> {
    if replay.seen == Seen::Eyes {
        return None;
    }
    let victim = cam.sample(replay.victim, replay.clock)?.pos + Vec3::Y;
    // From `at`, as far that way as there is room.
    let room = |at: Vec3, way: Vec3| {
        let (dir, far) = (way.normalize_or(Vec3::Y), way.length());
        let far = statics.raycast(at, dir, far + 0.4).map_or(far, |(d, _)| (d - 0.4).max(0.3)).min(far);
        let eye = at + dir * (map.raycast(at, dir, far + 0.4) - 0.4).clamp(0.3, far);
        Vec3::new(eye.x, eye.y.max(map.height(eye.x, eye.z) + 0.4), eye.z)
    };
    match replay.seen {
        Seen::Gun(entity, stood) => {
            let craft = cam.machinery(replay.clock).flyers.into_iter().find(|f| Some(f.entity) == entity);
            let at = craft.map_or(stood, |f| f.place.translation);
            let wanted = (victim - at).normalize_or(Vec3::NEG_Z);
            replay.along = if replay.along == Vec3::ZERO { wanted } else { replay.along.lerp(wanted, 1.0 - (-dt * 7.0).exp()).normalize_or(wanted) };
            let (back, up) = match craft.map(|f| f.look) {
                Some(ShotLook::Heli) => (13.0, 3.4),
                Some(ShotLook::Sentry) | None => (1.7, 0.95),
                _ => (3.4, 1.0),
            };
            let flat = Vec3::new(replay.along.x, replay.along.y * 0.6, replay.along.z).normalize_or(wanted);
            let eye = room(at + Vec3::Y * 0.4, -flat * back + Vec3::Y * up);
            Some((eye, at + Vec3::Y * 0.3 + replay.along * at.distance(victim).max(6.0)))
        }
        _ => {
            let turn = 0.6 + replay.shown * 0.12;
            // (Far enough off that the smoke of it does not roll over the camera.)
            Some((room(victim, Vec3::new(turn.sin() * 11.0, 5.5, turn.cos() * 11.0)), victim + Vec3::Y * 0.6))
        }
    }
}

/// Puts the camera of a replay seen from outside.
pub(crate) fn watch_camera(cam: Res<KillCam>, settings: Res<crate::settings::Settings>, mut cameras: Query<(&mut Transform, &mut Projection), With<crate::view::WorldCamera>>) {
    let Some((eye, at)) = cam.pov.filter(|_| cam.playing()).and_then(|p| p.watch) else { return };
    let Ok((mut camera, mut lens)) = cameras.single_mut() else { return };
    *camera = Transform::from_translation(eye).looking_at(at, Vec3::Y);
    if let Projection::Perspective(lens) = &mut *lens {
        lens.fov = crate::view::lens(settings.fov, lens.aspect_ratio);
    }
}

/// Stand-ins for what was in the air (shells, rockets, grenades, helicopters) and the arrow over
/// the victim; the live ones stay out of sight.
#[allow(clippy::type_complexity)]
fn replay_air(
    mut commands: Commands,
    mut cam: ResMut<KillCam>,
    (art, mut meshes, mut models, mut sparks): (Res<Art>, ResMut<Assets<Mesh>>, ResMut<crate::actors::AirModels>, ResMut<crate::particles::Sparks>),
    mut live: Query<&mut Visibility, (Or<(With<Projectile>, With<Aircraft>)>, Without<Ghost>)>,
    mut places: Query<&mut Transform, (Or<(With<Ghost>, With<VictimArrow>)>, Without<crate::view::WorldCamera>)>,
    camera: Query<&Transform, With<crate::view::WorldCamera>>,
    mut hiding: Local<bool>,
    time: Res<Time>,
) {
    let Some(mut replay) = cam.replay.take() else {
        if std::mem::take(&mut *hiding) {
            for mut visibility in &mut live {
                visibility.set_if_neq(Visibility::Inherited);
            }
        }
        return;
    };
    *hiding = true;
    for mut visibility in &mut live {
        visibility.set_if_neq(Visibility::Hidden);
    }
    let then = cam.machinery(replay.before);
    replay.flyers.retain(|(was, stand_in)| {
        let there = then.flyers.iter().any(|f| f.entity == *was);
        if !there {
            commands.entity(*stand_in).despawn();
        }
        there
    });
    for f in &then.flyers {
        if let Some((_, stand_in)) = replay.flyers.iter().find(|(was, _)| *was == f.entity) {
            if let Ok(mut place) = places.get_mut(*stand_in) {
                let step = f.place.translation - place.translation;
                *place = f.place;
                if matches!(f.look, ShotLook::Rocket | ShotLook::Warhead | ShotLook::Missile) && step.length() > 0.05 {
                    sparks.0.burst(&oz_core::particles::Emitter { count: (1, 2), ..oz_core::particles::preset::FLAME }, f.place.translation, -step.normalize(), 0.7, None);
                    sparks.0.burst(&oz_core::particles::Emitter { count: (1, 1), life: (0.6, 1.2), ..oz_core::particles::preset::SMOKE }, f.place.translation, -step.normalize(), 0.35, None);
                }
            }
            continue;
        }
        let stand_in = commands.spawn((MatchEntity, Ghost, f.place, Visibility::Inherited)).id();
        if f.look.is_air() {
            crate::actors::air_craft(&mut commands, &art, &mut meshes, &mut models, stand_in, f.look, f.team);
        } else {
            commands.spawn((Mesh3d(art.primitive(Shape::Shard)), MeshMaterial3d(art.paint(f.look.paint())), Transform::from_scale(Vec3::from_array(f.look.scale())), NotShadowCaster, ChildOf(stand_in)));
        }
        replay.flyers.push((f.entity, stand_in));
    }
    // The arrow: as big from across the valley as from across the street, and gone with them.
    if let Some(mut place) = replay.arrow.and_then(|a| places.get_mut(a).ok())
        && let Some(s) = cam.sample(replay.victim, replay.before)
    {
        let top = then.hulls.iter().find(|h| h.seats.contains(&replay.victim)).map_or(s.pos + Vec3::Y * 2.35, |h| h.place.translation + Vec3::Y * (h.body.kind.spec().half.y * 2.0 + 1.3));
        let far = camera.single().map_or(10.0, |c| c.translation.distance(top));
        let size = if s.alive { (far / 14.0).clamp(1.0, 14.0) } else { 0.0 };
        place.translation = top + Vec3::Y * ((time.elapsed_secs() * 4.0).sin() * 0.08 * size + (size - 1.0) * 0.2);
        place.rotation = Quat::from_rotation_y(time.elapsed_secs() * 2.0);
        place.scale = Vec3::new(0.18, 0.26, 0.18) * size;
    }
    cam.replay = Some(replay);
}

/// Stand-ins for everyone seen in a stretch of recording.
#[allow(clippy::too_many_arguments)]
fn spawn_ghosts(commands: &mut Commands, art: &Art, parts: &RobotParts, content: &Content, guns: &mut GunCache, meshes: &mut Assets<Mesh>, frames: &[Frame], from: f32, to: f32) -> Vec<Double> {
    let mut ids: Vec<(u8, u8, u8, [u8; SLOT_COUNT])> = Vec::new();
    for frame in frames.iter().filter(|f| f.t >= from && f.t <= to) {
        for body in &frame.bodies {
            match ids.iter_mut().find(|(id, ..)| *id == body.id) {
                Some(entry) => *entry = (body.id, body.team, body.weapon, body.parts),
                None => ids.push((body.id, body.team, body.weapon, body.parts)),
            }
        }
    }
    ids.into_iter()
        .map(|(id, team, weapon, fitted)| {
            let root = commands.spawn((MatchEntity, Ghost, Transform::default(), Visibility::Inherited)).id();
            let gun = guns.get(art, meshes, content, weapon, fitted);
            let rig = spawn_robot(commands, art, parts, root, team, gun.as_ref());
            commands.entity(root).insert((rig, Pose::default()));
            Double { id, entity: root, seat: None, from: Vec3::splat(f32::MAX), moved: 1.0 }
        })
        .collect()
}

/// Letterbox bars: what this is, whose play, with what, and how to skip.
fn overlay(commands: &mut Commands, tag: &str, headline: &str, weapon: &str, skip: &str) -> Entity {
    commands
        .spawn((
            MatchEntity,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            GlobalZIndex(crate::layers::REPLAY),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(11.0),
                    padding: UiRect::axes(Val::Px(28.0), Val::Px(10.0)),
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(18.0),
                    ..default()
                },
                BackgroundColor(Color::BLACK),
            ))
            .with_children(|top| {
                top.spawn((Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)), ..default() }, BackgroundColor(Color::srgb(0.75, 0.12, 0.1))))
                    .with_children(|t| ui::label(t, tag, 20.0, ui::TEXT));
                ui::label(top, headline, 20.0, ui::TEXT);
                if !weapon.is_empty() {
                    ui::label(top, weapon, 15.0, ui::ACCENT);
                }
            });
            root.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(11.0),
                    padding: UiRect::axes(Val::Px(28.0), Val::Px(10.0)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::End,
                    ..default()
                },
                BackgroundColor(Color::BLACK),
            ))
            .with_children(|bottom| ui::label(bottom, skip, 14.0, ui::DIM));
            // The killer's crosshair and hit marker, on the screen centre.
            root.spawn(Node { position_type: PositionType::Absolute, left: Val::Percent(50.0), top: Val::Percent(50.0), ..default() }).with_children(|centre| {
                let mut dot = |part: ReplayUi, x: f32, y: f32, w: f32, h: f32| {
                    centre.spawn((
                        part,
                        Node { position_type: PositionType::Absolute, left: Val::Px(x - w * 0.5), top: Val::Px(y - h * 0.5), width: Val::Px(w), height: Val::Px(h), ..default() },
                        BackgroundColor(Color::NONE),
                    ));
                };
                for (x, y, w, h) in [(0.0, -9.0, 2.0, 7.0), (0.0, 9.0, 2.0, 7.0), (-9.0, 0.0, 7.0, 2.0), (9.0, 0.0, 7.0, 2.0)] {
                    dot(ReplayUi::Tick, x, y, w, h);
                }
                for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    for step in 0..3 {
                        let r = 7.0 + step as f32 * 3.0;
                        dot(ReplayUi::Mark, sx * r, sy * r, 3.0, 3.0);
                    }
                }
            });
            // Black over everything for the fade in and out; it starts black, so the first
            // frame never shows the death screen underneath.
            root.spawn((
                ReplayUi::Curtain,
                Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
                BackgroundColor(Color::BLACK),
                GlobalZIndex(crate::layers::CURTAIN),
            ));
        })
        .id()
}

/// Developer aid: `OPNIX_BAIT=1` drops the local player halfway to the enemy base once the
/// match is live, facing it, so a death (and its kill cam) comes quickly for screenshots.
fn bait(
    map: Res<Map>,
    state: Res<MatchState>,
    mut players: Query<(&Player, &mut Transform, &mut PlayerInput), With<LocalPlayer>>,
    enemies: Query<(&Player, &Transform, &PlayerInput), Without<LocalPlayer>>,
    mut done: Local<bool>,
    (time, mut held): (Res<Time>, Local<f32>),
) {
    if state.phase != Phase::Live || std::env::var("OPNIX_BAIT").is_err() {
        return;
    }
    // Keep at it for the first moments: the match's own spawn can land after the first frame.
    if *done {
        *held += time.delta_secs();
        if *held > 1.5 {
            return;
        }
    }
    let Ok((me, mut transform, mut input)) = players.single_mut() else { return };
    // `OPNIX_BAIT=close`: a dozen metres in front of the nearest enemy instead, in its sights.
    if std::env::var("OPNIX_BAIT").is_ok_and(|v| v == "close") {
        let mine = transform.translation;
        let Some((at, yaw)) = enemies.iter().filter(|(p, ..)| p.team != me.team).map(|(_, t, i)| (t.translation, i.yaw)).min_by(|a, b| a.0.distance(mine).total_cmp(&b.0.distance(mine))) else { return };
        *done = true;
        let ahead = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
        let spot = at + ahead * 12.0;
        transform.translation = map.ground(spot.x, spot.z);
        let to = at - transform.translation;
        input.yaw = f32::atan2(-to.x, -to.z);
        return;
    }
    let (Some(ours), Some(theirs)) = (oz_sim::player::base_centre(&map, me.team), oz_sim::player::base_centre(&map, 1 - me.team.min(1))) else { return };
    *done = true;
    let mid = ours.lerp(theirs, 0.6);
    transform.translation = map.ground(mid.x, mid.y);
    let to = theirs - mid;
    input.yaw = f32::atan2(-to.x, -to.y);
}
