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
use bevy::{pbr::NotShadowCaster, prelude::*};
use oz_core::arsenal::SLOT_COUNT;
use oz_sim::prelude::*;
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
/// The fades go over everything in the game view, the damage tint included.
const CURTAIN_Z: i32 = 41;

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
    sound: u8,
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
    head: bool,
}

struct Replay {
    /// Recorded time now playing, and where it ends.
    clock: f32,
    end: f32,
    death: f32,
    killer: u8,
    ghosts: Vec<(u8, Entity)>,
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
    death: f32,
    killer: u8,
    title: String,
}

#[derive(Resource, Default)]
pub struct KillCam {
    frames: VecDeque<Frame>,
    shots: VecDeque<ShotRecord>,
    kills: VecDeque<KillRecord>,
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
    capture: Option<(f32, u8, String)>,
    best: Option<Clip>,
    /// The replay is looking down a scope of this kind (0 = none): the HUD draws its glass.
    pub scope: u8,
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
}

impl Pov {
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
            .add_systems(OnEnter(MatchPhase::Active), |mut cam: ResMut<KillCam>| *cam = KillCam::default())
            .add_systems(Update, bait.run_if(in_state(MatchPhase::Active)))
            .add_systems(Update, (record, run).chain().in_set(ClientSet::Present).after(crate::spectate::Spectating).before(crate::avatar::AnimateRigs).run_if(in_state(MatchPhase::Active)));
    }
}

fn record(
    time: Res<Time>,
    state: Res<MatchState>,
    content: Res<Content>,
    mut cam: ResMut<KillCam>,
    mut events: EventReader<FxEvent>,
    players: Query<(&Player, &Transform, &PlayerInput, &Health, Option<&Arsenal>)>,
    mut was_live: Local<bool>,
) {
    let now = time.elapsed_secs();
    let live = state.phase == Phase::Live;
    if !live {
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
    }
    for event in events.read() {
        match event {
            FxEvent::Shot { by, sound, quiet, from, to, tracer, beam, .. } => {
                cam.shots.push_back(ShotRecord { t: now, by: *by, sound: *sound, quiet: *quiet, from: *from, to: *to, tracer: *tracer, beam: *beam });
            }
            FxEvent::Killed { victim, by, head, blast } if victim != by => {
                cam.kills.push_back(KillRecord { t: now, by: *by, head: *head });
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
                    cam.capture = Some((now, *by, title));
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
    if let Some((death, killer, title)) = cam.capture.clone()
        && now - death > FINALE_AFTER + 0.1
    {
        cam.capture = None;
        let window = |t: f32| t >= death - FINALE_BEFORE && t <= death + FINALE_AFTER;
        let frames = cam.frames.iter().filter(|f| window(f.t)).cloned().collect();
        let shots = cam.shots.iter().filter(|s| window(s.t)).copied().collect();
        let kills = cam.kills.iter().filter(|k| window(k.t)).copied().collect();
        cam.best = Some(Clip { frames, shots, kills, death, killer, title });
    }
    while cam.frames.front().is_some_and(|f| f.t < now - KEEP) {
        cam.frames.pop_front();
    }
    while cam.shots.front().is_some_and(|s| s.t < now - KEEP) {
        cam.shots.pop_front();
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
    for (_, entity) in replay.ghosts {
        commands.entity(entity).despawn();
    }
    commands.entity(replay.overlay).despawn();
    cam.scope = 0;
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
    mut sounds: EventWriter<PlaySfx>,
    mut commands: Commands,
    local: Query<(&Player, &Health), With<LocalPlayer>>,
    mut robots: LiveRobots,
    mut ghosts: Query<(&mut Transform, &mut Pose, &mut Visibility), (With<Ghost>, Without<crate::avatar::PlayerRobot>)>,
    mut tracers: Query<(Entity, &mut ReplayTracer)>,
    mut furniture: Query<(&ReplayUi, &mut BackgroundColor), Without<FadeOut>>,
    mut fades: Query<(Entity, &mut FadeOut, &mut BackgroundColor), Without<ReplayUi>>,
) {
    let now = time.elapsed_secs();
    let dt = time.delta_secs().min(0.05);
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
        && let Some(clip) = cam.best.take()
    {
        let ghosts = spawn_ghosts(&mut commands, &art, &parts, &content, &mut guns, &mut meshes, &clip.frames, clip.death - FINALE_BEFORE, clip.death + FINALE_AFTER);
        let name = state.roster.iter().find(|r| r.id == clip.killer).map_or("?".to_string(), |r| r.name.clone());
        let weapon = sample_in(&clip.frames, clip.killer, clip.death).and_then(|s| content.weapons.get(s.weapon as usize)).map_or("", |w| w.name);
        let overlay = overlay(&mut commands, "PLAY OF THE MATCH", &format!("{name}  -  {}", clip.title), weapon, "");
        let start = clip.frames.first().map_or(clip.death, |f| f.t);
        cam.frames = clip.frames.iter().cloned().collect();
        cam.shots = clip.shots.iter().copied().collect();
        cam.kills = clip.kills.iter().copied().collect();
        take_view(&mut cam, &mut view, clip.killer, start);
        cam.replay = Some(Replay { clock: start, end: clip.death + FINALE_AFTER, death: clip.death, killer: clip.killer, ghosts, overlay, finale: true, shown: 0.0, hit: 0.0, hit_kill: false, hit_head: false });
        cam.best = Some(clip);
    }

    // Start once we know who did it.
    if let Some(died) = cam.pending
        && cam.replay.is_none()
        && now - died >= DELAY
    {
        let killer = death.killer.filter(|k| *k != me.id);
        if let Some(killer) = killer {
            cam.pending = None;
            let start = (died - BEFORE).max(cam.frames.front().map_or(died, |f| f.t));
            if cam.frames.iter().any(|f| f.t >= start && f.t <= died && f.bodies.iter().any(|b| b.id == killer)) {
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
                if let Some((_, you)) = ghosts.iter().find(|(id, _)| *id == me.id) {
                    commands.spawn((
                        Mesh3d(art.primitive(Shape::Shard)),
                        MeshMaterial3d(art.paint(Paint::Red)),
                        Transform::from_xyz(0.0, 2.35, 0.0).with_scale(Vec3::new(0.18, 0.26, 0.18)),
                        NotShadowCaster,
                        ChildOf(*you),
                    ));
                }
                let name = state.roster.iter().find(|r| r.id == killer).map_or("?".to_string(), |r| r.name.clone());
                let weapon = cam.sample(killer, died).and_then(|s| content.weapons.get(s.weapon as usize)).map_or("", |w| w.name);
                let skip = if controls.gamepad { "(A)".to_string() } else { settings.bindings.label(crate::bindings::Action::Jump) };
                let overlay = overlay(&mut commands, "KILLCAM", &format!("KILLED BY  {name}"), weapon, &format!("[{skip}]  SKIP"));
                take_view(&mut cam, &mut view, killer, start);
                cam.replay = Some(Replay { clock: start, end: died + AFTER, death: died, killer, ghosts, overlay, finale: false, shown: 0.0, hit: 0.0, hit_kill: false, hit_head: false });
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
    } else if !replay.finale && (replay.clock >= replay.end || (replay.shown > 0.2 && (controls.jump_pressed || controls.ui.accept))) {
        // Over, or skipped: back to our own eyes, through black, and the respawn comes.
        cam.replay = Some(replay);
        finish(&mut cam, &mut view, &mut commands, &mut robots);
        if !health.alive() {
            commands.spawn((
                MatchEntity,
                FadeOut(FADE_OUT),
                Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
                BackgroundColor(Color::BLACK),
                GlobalZIndex(CURTAIN_Z),
            ));
        }
        return;
    }
    // The play of the match slows down around the killing shot; a kill cam runs in real time.
    let slow = replay.finale && (replay.clock - replay.death).abs() < SLOW_SPAN;
    let before = replay.clock;
    replay.clock += dt * if slow { SLOW } else { 1.0 };
    replay.shown += dt;
    replay.hit = (replay.hit - dt).max(0.0);

    for mut visibility in robots.iter_mut() {
        if *visibility != Visibility::Hidden {
            *visibility = Visibility::Hidden;
        }
    }
    let recording: &KillCam = &cam;
    for (id, entity) in &replay.ghosts {
        let Ok((mut transform, mut pose, mut shown)) = ghosts.get_mut(*entity) else {
            continue;
        };
        // Seen through the killer's eyes: their own body stays out of the shot.
        let wanted = if *id == replay.killer { Visibility::Hidden } else { Visibility::Inherited };
        if *shown != wanted {
            *shown = wanted;
        }
        let Some(s) = recording.sample(*id, replay.clock) else {
            continue;
        };
        let earlier = recording.sample(*id, replay.clock - 0.08).unwrap_or(s);
        transform.translation = s.pos;
        transform.rotation = Quat::from_rotation_y(s.yaw);
        let moved = (s.pos - earlier.pos).xz();
        let forward = Vec2::new(-s.yaw.sin(), -s.yaw.cos());
        let speed = (moved.length() / 0.08).min(9.0) * if moved.dot(forward) < -0.01 { -1.0 } else { 1.0 };
        pose.speed += (speed - pose.speed) * 0.3;
        pose.stance = s.flags & flags::STANCE;
        pose.pitch = s.pitch;
        pose.aiming = s.flags & flags::AIMING != 0;
        pose.reloading = s.flags & flags::RELOADING != 0;
        pose.sprinting = s.flags & flags::SPRINTING != 0;
        pose.dead = !s.alive;
        pose.shoulder = content.weapons.get(s.weapon as usize).is_some_and(|def| def.shoulder_fired());
        let lean = flags::lean(s.flags) as f32;
        pose.lean += (lean - pose.lean) * 0.25;
    }

    // The shots fired in this slice of the recording fly and sound again.
    for shot in recording.shots.iter().filter(|s| s.t > before && s.t <= replay.clock) {
        let span = shot.to - shot.from;
        let length = span.length();
        if length < 0.05 {
            continue;
        }
        let dir = span / length;
        let own = shot.by == replay.killer;
        sounds.write(PlaySfx { volume: if shot.quiet { 0.3 } else { 1.0 }, ..PlaySfx::new(Sfx::Shot(shot.sound), (!own).then_some(shot.from)) });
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
        let struck = replay.ghosts.iter().any(|(id, _)| *id != shot.by && recording.sample(*id, shot.t).is_some_and(|b| b.alive && (b.pos + Vec3::Y).distance(shot.to) < 0.9));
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
        if struck && own && !replay.hit_kill {
            replay.hit = 0.14;
            replay.hit_head = false;
            sounds.write(PlaySfx::ui(Sfx::HitTick).quiet(0.85));
        }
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
    let pov = recording.sample(replay.killer, replay.clock).map(|killer| {
        let earlier = recording.sample(replay.killer, replay.clock - 0.1).unwrap_or(killer);
        let shots = recording.shots.iter().filter(|s| s.by == replay.killer && s.t <= replay.clock).count() as u32;
        Pov {
            at: killer.pos,
            yaw: killer.yaw,
            pitch: killer.pitch,
            stance: killer.flags & flags::STANCE,
            lean: flags::lean(killer.flags),
            aiming: killer.flags & flags::AIMING != 0,
            reloading: killer.flags & flags::RELOADING != 0,
            weapon: killer.weapon,
            parts: killer.parts,
            shots,
            speed: (killer.pos - earlier.pos).xz().length() / 0.1,
        }
    });
    cam.scope = 0;
    cam.pov = pov;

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
            ReplayUi::Tick if view.ads < 0.5 => Color::WHITE.with_alpha(0.75),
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

/// Pose of one robot in a recording, at time `t` (nearest frame).
fn sample_in(frames: &[Frame], id: u8, t: f32) -> Option<Sample> {
    frames.iter().min_by(|a, b| (a.t - t).abs().total_cmp(&(b.t - t).abs())).and_then(|f| f.bodies.iter().find(|b| b.id == id).copied())
}

/// Stand-ins for everyone seen in a stretch of recording.
#[allow(clippy::too_many_arguments)]
fn spawn_ghosts(commands: &mut Commands, art: &Art, parts: &RobotParts, content: &Content, guns: &mut GunCache, meshes: &mut Assets<Mesh>, frames: &[Frame], from: f32, to: f32) -> Vec<(u8, Entity)> {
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
            (id, root)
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
            GlobalZIndex(35),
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
                GlobalZIndex(CURTAIN_Z),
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
