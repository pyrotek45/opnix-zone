//! Running a level: racers, the clock, ghosts, medals and the camera that follows it all.

use crate::{
    natures::{Nature, PLAIN},
    campaign::{self, Medal},
    controls::{Hold, Inputs, Play},
    fx::Sparks,
    level::{Level, Skin},
    look::look,
    marbles::{DESIGNS, Tailor, Wardrobe},
    physics::{Course, DT, Drive, Event as Happened, HZ, ROLL_SPEED, Runner, World as CourseWorld, bump, clock},
    pilot::{Pilot, TRACK_EVERY},
    save::{self, Profile, Record, Settings},
    sound::{Fx, Speaker},
    stage::{Bumped, Kit, MAX_SEATS, Sprung, Stage},
};
use bevy::{
    camera::{Hdr, Viewport, visibility::RenderLayers},
    input::gamepad::GamepadRumbleRequest,
    prelude::*,
    render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection, Tonemapping},
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// What is in front of the player.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Scene {
    /// Menus, with a level rolling by behind them.
    #[default]
    Menu,
    Race,
    Edit,
}

/// Where the level came from, which decides what its result is good for.
#[derive(Clone, PartialEq, Debug)]
pub enum Source {
    /// Behind the menus.
    Demo,
    Campaign(usize),
    /// Level number within the world, and the milliseconds of those before it.
    Marathon { world: usize, at: usize, sum: u32 },
    /// A level of yours, by file.
    Own(String),
    /// A map that was earned.
    Bonus(usize),
    /// As far as you can get.
    Endless(crate::endless::Plan),
    /// Straight from the editor.
    Test,
    /// Several players at this screen.
    Versus,
    Online,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    /// The clock waits for the first push, so every run sees the machines in the same places.
    Ready,
    /// Seconds until GO.
    Count(f32),
    Going,
    /// Seconds since it was over.
    Done(f32),
}

impl Source {
    pub fn official(&self) -> bool {
        matches!(self, Source::Campaign(_) | Source::Marathon { .. } | Source::Bonus(_))
    }
}

pub struct Ghost {
    pub track: Vec<Vec3>,
    pub body: Entity,
}

/// What a finished solo run was worth.
#[derive(Clone, Default, Debug)]
pub struct Outcome {
    pub ms: u32,
    pub medal: Option<Medal>,
    pub had: Option<Medal>,
    pub best: bool,
    /// The best time before this run.
    pub before: u32,
    pub relic: bool,
}

/// A line that shows for a moment: text, color, seconds left.
#[derive(Clone, Debug)]
pub struct Shout {
    pub text: String,
    pub color: Vec3,
    pub left: f32,
    /// Seconds it had to begin with.
    pub full: f32,
}

oz_core::named_bytes! {
    /// How marbles roll. (Its number is in the settings and in what records are kept under.)
    pub enum Handling {
        /// All alike, for times that compare and every medal.
        Standard,
        /// Each by its own nature: up to gold.
        Powers,
        /// As the player set it: no medals.
        Own,
    }
}

#[derive(Resource)]
pub struct Run {
    pub source: Source,
    pub level: Level,
    pub key: String,
    pub handling: Handling,
    pub phase: Phase,
    pub paused: bool,
    pub record: Record,
    pub track: Vec<Vec3>,
    pub ghosts: Vec<Ghost>,
    pub outcome: Option<Outcome>,
    /// Rounds won, and how many it takes.
    pub scores: [u32; MAX_SEATS],
    pub rounds: u32,
    /// Places so far this round: racer, milliseconds.
    pub places: Vec<(Entity, u32)>,
    /// Seconds not yet stepped.
    pub owed: f32,
    /// Seconds of slow motion left. (The clock counts steps, so no time is won or lost.)
    pub slow: f32,
    /// Tests start from here instead of the start.
    pub from: Option<(Vec3, u8)>,
    /// Home already: the camera is with this one instead.
    pub watch: Option<Entity>,
}

impl Default for Run {
    fn default() -> Self {
        Self {
            source: Source::Demo,
            level: Level::default(),
            key: String::new(),
            handling: Handling::Standard,
            phase: Phase::Ready,
            paused: false,
            record: Record::default(),
            track: Vec::new(),
            ghosts: Vec::new(),
            outcome: None,
            scores: [0; MAX_SEATS],
            rounds: 3,
            places: Vec::new(),
            owed: 0.0,
            slow: 0.0,
            from: None,
            watch: None,
        }
    }
}

impl Run {
    pub fn solo(&self) -> bool {
        matches!(self.source, Source::Campaign(_) | Source::Marathon { .. } | Source::Own(_) | Source::Bonus(_) | Source::Endless(_) | Source::Test)
    }

    /// One of the game's own levels: records go by its name.
    pub fn official(&self) -> bool {
        self.source.official()
    }
}

#[derive(Component)]
pub struct Racer {
    /// Which part of the screen follows it.
    pub seat: Option<usize>,
    pub hold: Hold,
    pub name: String,
    pub design: u8,
    pub trail: u8,
    pub run: Runner,
    pub was: (Vec3, Quat),
    pub pilot: Option<Pilot<'static>>,
    pub drive: Drive,
    pub shout: Option<Shout>,
    /// Someone else moves it: where it was heard from last.
    pub remote: Option<Remote>,
    /// Buttons held since a menu closed, not for the marble.
    held: bool,
    pub events: Vec<Happened>,
    /// Seconds off the ground, and how fast it was coming down.
    air: f32,
    drop: f32,
    /// Gems in quick succession, and how long the next may take.
    chain: (u32, f32),
    /// A tint over the picture, dying away.
    pub flash: (Vec3, f32),
    skid: f32,
    /// When it may next be heard braking.
    creak: f32,
}

/// Another player's marble, as last heard.
#[derive(Clone, Default)]
pub struct Remote {
    pub peer: u32,
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    /// Checkpoints passed and gems taken, for the standings.
    pub progress: u32,
    /// Which stretch of an endless run it is on.
    pub stretch: u32,
}

impl Racer {
    pub fn flash(&mut self, color: Vec3, k: f32) {
        if k > self.flash.1 {
            self.flash = (color, k);
        }
    }

    pub fn new(course: &Course, seat: Option<usize>, hold: Hold, name: &str, design: u8, trail: u8) -> Self {
        let run = Runner::new(course);
        Self {
            seat,
            hold,
            name: name.into(),
            design,
            trail,
            was: (run.pos, run.rot),
            run,
            pilot: None,
            drive: Drive::default(),
            shout: None,
            remote: None,
            held: true,
            events: Vec::new(),
            air: 0.0,
            drop: 0.0,
            chain: (0, 0.0),
            flash: (Vec3::ZERO, 0.0),
            skid: 0.0,
            creak: 0.0,
        }
    }

    pub fn color(&self) -> Vec3 {
        DESIGNS[(self.design as usize).min(DESIGNS.len() - 1)].color
    }

    pub fn say(&mut self, text: impl Into<String>, color: Vec3, seconds: f32) {
        self.shout = Some(Shout { text: text.into(), color, left: seconds, full: seconds });
    }
}

/// Follows a racer.
#[derive(Component)]
pub struct Rig {
    pub seat: usize,
    pub yaw: f32,
    pub pitch: f32,
    /// Seconds since the player last turned the camera.
    idle: f32,
    focus: Vec3,
    reach: f32,
    /// Whom it follows, and how often that one had been put somewhere else.
    cuts: Option<(Entity, u32)>,
    pub shake: f32,
    fov: f32,
    up: f32,
    /// How fast the stick is turning it, softened: right, up.
    sweep: Vec2,
    /// Still to turn, after a camera button.
    owed: f32,
    /// A push of the view outward, dying away.
    punch: f32,
    lean: f32,
    dip: f32,
}

impl Rig {
    /// Cuts to a marble that is new, or somewhere else at once: behind it, looking the way it is
    /// to go. True if it did.
    fn aim(&mut self, entity: Entity, racer: &Racer, settings: &Settings) -> bool {
        let now = Some((entity, racer.run.cuts));
        if self.cuts == now {
            return false;
        }
        let new = self.cuts.is_none_or(|c| c.0 != entity);
        self.cuts = now;
        let v = racer.run.vel;
        let still = v.xz().length() < 2.0;
        self.yaw = if still { racer.run.facing as f32 * FRAC_PI_2 } else { (-v.x).atan2(-v.z) };
        self.focus = racer.run.pos;
        self.reach = 0.0;
        // Whatever it was in the middle of is over.
        (self.owed, self.sweep, self.lean, self.up) = (0.0, Vec2::ZERO, 0.0, 0.0);
        if new || still {
            self.pitch = 0.4 * settings.camera_height;
            self.idle = 9.0;
        }
        if new {
            (self.shake, self.punch, self.dip, self.fov) = (0.0, 0.0, 0.0, 0.0);
        }
        true
    }

    pub fn kick(&mut self, k: f32) {
        self.punch = self.punch.max(k);
    }
}

/// Put racers on a level.
#[derive(Message, Clone)]
pub struct Launch {
    pub source: Source,
    pub level: Level,
    /// Holds of the players at this screen.
    pub players: Vec<Hold>,
    pub from: Option<(Vec3, u8)>,
    /// Keep the score of the match so far.
    pub again: bool,
}

pub struct RacePlugin;

impl Plugin for RacePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Run>()
            .init_resource::<Scene>()
            .init_resource::<crate::endless::Trek>()
            .add_message::<Launch>()
            .add_systems(Update, (launch, face, steer, tick, crate::endless::go, react, haunt, follow, make_way, seats, crate::endless::dark).chain().in_set(Racing));
    }
}

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Racing;

pub const GOLD: Vec3 = Vec3::new(1.0, 0.72, 0.25);
pub const GOOD: Vec3 = Vec3::new(0.25, 1.0, 0.45);
pub const BAD: Vec3 = Vec3::new(1.0, 0.28, 0.22);

pub fn medal_color(medal: Medal) -> Vec3 {
    match medal {
        Medal::Bronze => Vec3::new(0.85, 0.42, 0.18),
        Medal::Silver => Vec3::new(0.72, 0.78, 0.88),
        Medal::Gold => GOLD,
        Medal::Platinum => Vec3::new(0.55, 0.95, 1.0),
    }
}

fn launch(
    mut commands: Commands,
    mut launches: MessageReader<Launch>,
    mut run: ResMut<Run>,
    mut stage: ResMut<Stage>,
    mut scene: ResMut<Scene>,
    mut wardrobe: ResMut<Wardrobe>,
    mut kit: ResMut<Kit>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut sprung: ResMut<Sprung>,
    settings: Res<Settings>,
    profile: Res<Profile>,
    club: Res<crate::online::Club>,
    old: Query<Entity, With<Racer>>,
) {
    let Some(order) = launches.read().last().cloned() else { return };
    for e in &old {
        commands.entity(e).despawn();
    }
    for ghost in run.ghosts.drain(..) {
        commands.entity(ghost.body).despawn();
    }
    sprung.0.clear();
    let demo = order.source == Source::Demo;
    // Going again on the same course need not rebuild it.
    if stage.course.level == order.level && !stage.editing && stage.taken.len() == order.players.len().max(1) {
        stage.world = CourseWorld::default();
        stage.time = 0.0;
        for t in &mut stage.taken {
            *t = crate::stage::Taken { gems: vec![false; order.level.pieces.len()], ..default() };
        }
    } else {
        stage.show(&order.level, order.players.len().max(1), false);
    }
    // Marathons and an author's own time are standard; a room decides for everyone in it.
    let handling = match order.source {
        Source::Demo | Source::Marathon { .. } | Source::Test => Handling::Standard,
        Source::Online if club.room.powers => Handling::Powers,
        Source::Online => Handling::Standard,
        _ if order.players.len() == 1 => handling_of(&settings),
        _ => settings.handling(),
    };
    let nature = |design: u8| match handling {
        Handling::Standard => PLAIN,
        Handling::Powers => crate::natures::nature(design),
        Handling::Own => Nature::own_feel(&settings),
    };
    let mut key = save::key(&order.level, order.source.official());
    match handling {
        Handling::Standard => {}
        Handling::Powers => key = save::powered(&key),
        Handling::Own => key = save::felt(&key),
    }
    let scores = if order.again { run.scores } else { [0; MAX_SEATS] };
    *run = Run { source: order.source.clone(), key, handling, scores, rounds: run.rounds, from: order.from, ..default() };
    run.record = profile.record(&run.key);
    run.level = order.level;
    let several = matches!(run.source, Source::Versus | Source::Online);
    run.phase = if demo { Phase::Going } else if several { Phase::Count(3.6) } else { Phase::Ready };
    if !demo {
        *scene = Scene::Race;
    }
    let mut tailor = Tailor { commands: &mut commands, wardrobe: &mut wardrobe, kit: &mut kit, materials: &mut materials, images: &mut images };
    let shared = RenderLayers::from_layers(&[0]);
    for (seat, hold) in order.players.iter().enumerate() {
        let (design, trail) = (settings.worn()[seat % 4], settings.trails[seat % 4]);
        let name = if several && order.players.len() > 1 { format!("PLAYER {}", seat + 1) } else { settings.name.clone() };
        let mut racer = Racer::new(&stage.course, Some(seat), *hold, &name, design, trail);
        racer.run.nature = nature(design);
        line_up(&mut racer, seat, order.players.len());
        if let Some((at, facing)) = run.from {
            (racer.run.pos, racer.run.facing, racer.run.home) = (at + Vec3::Y, facing, (at, facing));
        }
        racer.was = (racer.run.pos, racer.run.rot);
        if demo {
            racer.pilot = demo_pilot(&run.level);
            racer.seat = Some(0);
        }
        let body = tailor.commands.spawn((racer, Transform::default(), Visibility::default())).id();
        tailor.dress(body, design as usize, &shared);
    }
    if run.solo() && order.players.len() == 1 && run.from.is_none() {
        let mut tracks = Vec::new();
        if settings.ghost
            && let Some(track) = save::load_ghost(&run.key)
        {
            tracks.push((track, look(run.level.world).ui));
        }
        if settings.house_ghost
            && matches!(run.source, Source::Campaign(_) | Source::Bonus(_))
            && let Some(track) = house(&run.level)
        {
            tracks.push((track, GOLD));
        }
        for (track, color) in tracks {
            let body = tailor.commands.spawn((Transform::from_translation(track[0]), Visibility::default())).id();
            tailor.ghost(body, color, &RenderLayers::layer(1));
            run.ghosts.push(Ghost { track, body });
        }
    }
}

/// The handling a run alone counts as. A marble that rolls like the standard one is the standard one.
pub fn handling_of(settings: &Settings) -> Handling {
    let nature = match settings.handling() {
        Handling::Standard => return Handling::Standard,
        Handling::Powers => crate::natures::nature(settings.marbles[0]),
        Handling::Own => Nature::own_feel(settings),
    };
    if nature == (Nature { role: nature.role, about: nature.about, ..PLAIN }) { Handling::Standard } else { settings.handling() }
}

/// The run that set the platinum time; kept, so starting over does not work it out again.
pub fn house(level: &Level) -> Option<Vec<Vec3>> {
    static KEPT: std::sync::Mutex<Option<(String, Vec<Vec3>)>> = std::sync::Mutex::new(None);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, track)) = kept.as_ref().filter(|k| k.0 == level.name) {
        return Some(track.clone());
    }
    let entry = campaign::all().iter().chain(campaign::bonus()).find(|e| e.level.name == level.name)?;
    let (drove, _) = crate::pilot::best(&Course::new(&entry.level), &entry.route)?;
    *kept = Some((level.name.clone(), drove.track.clone()));
    Some(drove.track)
}

pub fn demo_pilot(level: &Level) -> Option<Pilot<'static>> {
    let entry = campaign::all().iter().chain(campaign::bonus()).find(|e| e.level.name == level.name)?;
    Some(Pilot::new(&entry.route, 0.9))
}

/// Side by side behind the line.
pub fn line_up(racer: &mut Racer, seat: usize, of: usize) {
    if of > 1 {
        let side = crate::level::turn(racer.run.facing) * Vec3::X;
        let step = side * (seat as f32 - (of - 1) as f32 * 0.5) * 1.15;
        racer.run.pos += step;
        racer.run.home.0 += step;
    }
    racer.was = (racer.run.pos, racer.run.rot);
}

/// Remembers which controls a player has found, so tips can stop.
fn learn(profile: &mut Profile, play: &Play, has_power: bool, dt: f32, spent: &mut [f32; 2]) {
    spent[0] += dt * (play.roll.length() > 0.3) as u8 as f32;
    spent[1] += play.look.length() + play.turn.length() * dt + play.swing.abs() * dt;
    for (what, done) in [("did-roll", spent[0] > 1.2), ("did-look", spent[1] > 1.2), ("did-jump", play.jump), ("did-power", play.power && has_power), ("did-checkpoint", play.checkpoint), ("did-restart", play.restart)] {
        if done && !profile.seen.iter().any(|s| s == what) {
            profile.seen.push(what.into());
        }
    }
}

/// Turns the cameras to marbles just put down, before anyone steers by them.
fn face(racers: Query<(Entity, &Racer)>, mut rigs: Query<&mut Rig>, settings: Res<Settings>, scene: Res<Scene>, run: Res<Run>) {
    if *scene == Scene::Edit {
        return;
    }
    for mut rig in &mut rigs {
        if let Some((e, racer)) = run.watch.and_then(|w| racers.get(w).ok()).or_else(|| racers.iter().find(|(_, r)| r.seat == Some(rig.seat))) {
            rig.aim(e, racer, &settings);
        }
    }
}

/// Reads every player's hands and turns them into a push.
fn steer(
    inputs: Inputs,
    settings: Res<Settings>,
    time: Res<Time>,
    scene: Res<Scene>,
    mut run: ResMut<Run>,
    mut again: MessageWriter<Launch>,
    mut racers: Query<&mut Racer>,
    mut rigs: Query<&mut Rig>,
    stage: Res<Stage>,
    mut speaker: ResMut<Speaker>,
    mut pages: ResMut<crate::menus::Pages>,
    mut profile: ResMut<Profile>,
    mut taught: Local<[f32; 2]>,
) {
    if *scene != Scene::Race || run.paused || pages.open() {
        // (Whatever is held when a menu closes was not meant for the marble.)
        racers.iter_mut().for_each(|mut r| {
            r.held = true;
            r.drive = Drive::default();
        });
        return;
    }
    let players: Vec<Hold> = racers.iter().filter(|r| r.remote.is_none()).map(|r| r.hold).collect();
    let several = players.len() > 1 || run.source == Source::Online;
    for mut racer in &mut racers {
        let Some(seat) = racer.seat.filter(|_| racer.remote.is_none()) else { continue };
        let mut play: Play = inputs.play(racer.hold, &settings, time.delta_secs());
        if racer.held {
            racer.held = play.jump || play.power;
            (play.jump, play.power) = (false, false);
        }
        learn(&mut profile, &play, racer.run.power.is_some() || racer.run.nature.own.is_some(), time.delta_secs(), &mut taught);
        let mut yaw = 0.0;
        for mut rig in &mut rigs {
            if rig.seat == seat {
                let dt = time.delta_secs().min(0.1);
                if play.look.length() > 1e-4 || play.turn.length() > 0.01 || play.swing != 0.0 {
                    rig.idle = 0.0;
                }
                let soft = settings.look_smooth;
                let k = if soft > 0.0 { 1.0 - (-dt / (soft * 0.22)).exp() } else { 1.0 };
                let sweep = rig.sweep;
                rig.sweep = sweep + (play.turn - sweep) * k;
                let mut right = play.look.x + rig.sweep.x * dt;
                let quick = settings.swing_speed;
                match settings.swing {
                    0 => right += play.swing * 2.4 * quick * dt,
                    n if play.swung => rig.owed += play.swing * FRAC_PI_2 / if n == 1 { 2.0 } else { 1.0 },
                    _ => {}
                }
                if play.center {
                    // Behind the way it rolls; standing still, the way the course goes.
                    let v = racer.run.vel;
                    let want = if v.xz().length() > 1.0 { (-v.x).atan2(-v.z) } else { racer.run.facing as f32 * FRAC_PI_2 };
                    rig.owed = -wrap(want - rig.yaw);
                    rig.pitch = 0.4 * settings.camera_height;
                }
                if rig.owed != 0.0 {
                    let now = rig.owed * (1.0 - (-dt * 11.0 * quick.max(0.6)).exp()) + rig.owed.signum() * 0.2 * dt;
                    let now = if now.abs() >= rig.owed.abs() { rig.owed } else { now };
                    rig.owed -= now;
                    right += now;
                    rig.idle = 0.0;
                }
                rig.yaw -= right;
                rig.pitch = (rig.pitch - play.look.y - rig.sweep.y * dt).clamp(-0.35, 1.35);
                yaw = rig.yaw;
                rig.up = if play.look_back { PI } else { 0.0 };
            }
        }
        if play.pause {
            pages.pause();
            speaker.play(Fx::Back);
            return;
        }
        if racer.pilot.is_some() {
            continue;
        }
        let push = Quat::from_rotation_y(yaw) * Vec3::new(play.roll.x, 0.0, -play.roll.y);
        racer.drive = Drive { dir: Vec2::new(push.x, push.z), jump: play.jump, power: play.power };
        let moving = play.roll.length() > 0.1 || play.jump;
        if run.phase == Phase::Ready && moving {
            run.phase = Phase::Going;
        }
        // (Home already? Again at once, without waiting for the results.)
        let again_now = play.restart && matches!(run.phase, Phase::Done(_)) && !matches!(run.source, Source::Marathon { .. });
        if racer.run.finished.is_some() && !again_now {
            continue;
        }
        if (play.restart || settings.hardcore && !matches!(run.source, Source::Endless(_)) && racer.run.falls > 0 && racer.run.finished.is_none()) && !several {
            // From the top, at once: in a marathon only this level's time is lost.
            let level = if let Source::Endless(plan) = &run.source { crate::endless::stretch(plan, 0).entry.level.clone() } else { run.level.clone() };
            again.write(Launch { source: run.source.clone(), level, players: players.clone(), from: run.from, again: true });
            speaker.play_as(Fx::Back, 0.7, 1.4);
            return;
        }
        if (play.checkpoint || (several && play.restart)) && run.phase == Phase::Going {
            racer.run.respawn(&stage.course);
            racer.was = (racer.run.pos, racer.run.rot);
            speaker.play_as(Fx::Back, 0.8, 0.8);
        }
    }
}

fn tick(
    time: Res<Time>,
    scene: Res<Scene>,
    mut run: ResMut<Run>,
    mut stage: ResMut<Stage>,
    mut racers: Query<(Entity, &mut Racer)>,
    mut speaker: ResMut<Speaker>,
    pages: Res<crate::menus::Pages>,
) {
    let dt = time.delta_secs().min(0.1);
    let online = run.source == Source::Online;
    if *scene == Scene::Edit || (*scene == Scene::Race && (run.paused || pages.halts()) && !online) {
        return;
    }
    if let Phase::Count(left) = &mut run.phase {
        let before = *left;
        *left -= dt;
        if before.ceil() != left.ceil() && *left <= 3.0 && *left > 0.0 {
            speaker.play(Fx::Count);
        }
        if *left <= 0.0 {
            speaker.play(Fx::Go);
            run.owed = -*left;
            run.phase = Phase::Going;
        }
    }
    match &mut run.phase {
        Phase::Ready | Phase::Count(_) => return,
        Phase::Done(t) => *t += dt,
        Phase::Going => {}
    }
    // A held breath after a great hit; only alone, where nobody is waiting.
    let dt = if run.slow > 0.0 && run.solo() && scene_is_race(&scene) {
        run.slow -= dt;
        dt * 0.22
    } else {
        dt
    };
    run.owed = (run.owed + dt).min(0.12);
    let course = stage.course.clone();
    while run.owed >= DT {
        run.owed -= DT;
        let solo = run.solo();
        for (_, mut racer) in &mut racers {
            let racer = &mut *racer;
            if racer.remote.is_some() {
                continue;
            }
            if solo && run.phase == Phase::Going && racer.run.ticks.is_multiple_of(TRACK_EVERY) && racer.run.finished.is_none() {
                run.track.push(racer.run.pos);
            }
            racer.was = (racer.run.pos, racer.run.rot);
            if let Some(pilot) = &mut racer.pilot {
                racer.drive = pilot.drive(&course, &stage.world, &racer.run);
            }
            let mut events = Vec::new();
            racer.run.step(&course, &mut stage.world, racer.drive, &mut events);
            if let Some(pilot) = &mut racer.pilot
                && !events.is_empty()
            {
                pilot.hear(racer.run.pos, &events);
            }
            racer.events.append(&mut events);
        }
        // Marbles knock into each other.
        let all: Vec<(Entity, Vec3, Vec3)> = racers.iter().map(|(e, r)| if let Some(far) = &r.remote { (e, far.pos, far.vel) } else { (e, r.run.pos, r.run.vel) }).collect();
        if all.len() > 1 {
            for (e, mut racer) in &mut racers {
                if racer.remote.is_some() {
                    continue;
                }
                for (other, pos, vel) in &all {
                    if *other != e {
                        let hard = bump(&mut racer.run, *pos, *vel);
                        if hard > 1.5 {
                            let normal = (racer.run.pos - *pos).normalize_or(Vec3::Y);
                            racer.events.push(Happened::Knock(hard, normal));
                        }
                    }
                }
            }
        }
        stage.world.advance();
    }
    stage.time = (stage.world.time() - DT + run.owed).max(0.0);
}

fn scene_is_race(scene: &Scene) -> bool {
    *scene == Scene::Race
}

/// Turns what happened into sound, sparks, words and results.
fn react(
    time: Res<Time>,
    mut run: ResMut<Run>,
    mut stage: ResMut<Stage>,
    mut racers: Query<(Entity, &mut Racer, &mut Transform)>,
    mut rigs: Query<&mut Rig>,
    mut speaker: ResMut<Speaker>,
    mut sparks: ResMut<Sparks>,
    mut rumble: MessageWriter<GamepadRumbleRequest>,
    pads: Query<Entity, With<Gamepad>>,
    settings: Res<Settings>,
    mut profile: ResMut<Profile>,
    scene: Res<Scene>,
    mut sprung: ResMut<Sprung>,
    mut bumped: Query<&mut Bumped>,
) {
    if *scene == Scene::Edit {
        return;
    }
    let dt = time.delta_secs();
    let now = time.elapsed_secs();
    let live = *scene == Scene::Race;
    let part = if matches!(run.phase, Phase::Going | Phase::Done(_)) { (run.owed / DT).clamp(0.0, 1.0) } else { 1.0 };
    let (mut roll, mut wind, mut fastest): (Option<(f32, Skin)>, f32, f32) = (None, 0.0, 0.0);
    let course = stage.course.clone();
    let accent = look(course.level.world).ui;
    for (entity, mut racer, mut at) in &mut racers {
        let racer = &mut *racer;
        if let Some(far) = &racer.remote {
            // Coast on what was last heard, easing onto it.
            let want = far.pos + far.vel * far.age.min(0.25);
            let step = want - at.translation;
            let jump = step.length() > 6.0;
            let moved = if jump { step } else { step * (1.0 - (-dt * 16.0).exp()) };
            at.translation += moved;
            let axis = Vec3::Y.cross(moved);
            if !jump && axis.length() > 1e-5 {
                at.rotation = Quat::from_axis_angle(axis.normalize(), axis.length() / 0.5) * at.rotation;
            }
            racer.run.pos = at.translation;
            racer.run.vel = far.vel;
            continue;
        }
        at.translation = racer.was.0.lerp(racer.run.pos, part);
        at.rotation = racer.was.1.slerp(racer.run.rot, part);
        if let Some(shout) = &mut racer.shout {
            shout.left -= dt;
            if shout.left <= 0.0 {
                racer.shout = None;
            }
        }
        let speed = racer.run.vel.length();
        if live {
            profile.metres += (speed * dt) as f64 * (run.phase == Phase::Going) as u8 as f64;
        }
        if racer.run.on_ground && roll.is_none_or(|(s, _)| s < speed) {
            roll = Some((speed, racer.run.skin));
        }
        wind = wind.max(speed - 9.0);
        fastest = fastest.max(speed);
        let pos = racer.run.pos;
        let color = racer.color();
        let mut shake = 0.0f32;
        let mut buzz = (0.0f32, 0.0f32);
        let juice = if live { settings.juice } else { 0.0 };
        let (mut kick, mut dip) = (0.0f32, 0.0f32);
        racer.flash.1 = (racer.flash.1 - dt * 2.6).max(0.0);
        racer.chain.1 -= dt;
        if racer.chain.1 <= 0.0 {
            racer.chain.0 = 0;
        }
        if racer.run.on_ground {
            // Coming down: dust, a dip of the view, and a word for a long flight.
            if racer.air > 0.35 && racer.run.finished.is_none() {
                let k = (racer.drop / 20.0).clamp(0.0, 1.0);
                sparks.dust(pos - racer.run.normal * 0.45, racer.run.normal, 5 + (k * 14.0) as usize, 2.0 + k * 4.0);
                dip = k;
                if live {
                    speaker.play_as(Fx::Land, 0.25 + k * 0.7, 1.15 - k * 0.3);
                }
                if racer.air > 1.5 && racer.shout.is_none() {
                    racer.say(format!("{:.1} S IN THE AIR", racer.air), accent, 1.1);
                }
            }
            racer.air = 0.0;
            racer.drop = 0.0;
            // Turning hard against its own speed throws up dust.
            let push = Vec3::new(racer.drive.dir.x, 0.0, racer.drive.dir.y);
            let against = -push.dot(racer.run.vel) / speed.max(1.0);
            if against > 0.5 && speed > 9.0 && live && racer.creak < now {
                racer.creak = now + 0.28;
                speaker.play_as(Fx::Skid, 0.25 + (speed / 60.0).min(0.35), 0.9 + (now * 17.0).sin() * 0.12);
            }
            racer.skid += if speed > 7.0 && against > 0.3 && live { dt * 34.0 * settings.juice } else { 0.0 };
            while racer.skid >= 1.0 {
                racer.skid -= 1.0;
                sparks.dust(pos - racer.run.normal * 0.45, racer.run.normal, 1, 2.5);
            }
        } else {
            racer.air += dt;
            racer.drop = -racer.run.vel.y;
        }
        // Air rushing past.
        if live && racer.seat == Some(0) && speed > 17.0 && run.slow <= 0.0 {
            sparks.rush(pos, racer.run.vel, ((speed - 17.0) / 16.0).min(1.0) * juice, dt);
        }
        for event in std::mem::take(&mut racer.events) {
            let volume = if live { 1.0 } else { 0.0 };
            let mut play = |fx, v: f32, p: f32| speaker.play_as(fx, v * volume, p);
            match event {
                Happened::Jump => {
                    play(Fx::Jump, 0.7, 1.0);
                    sparks.puff(pos - Vec3::Y * 0.45, Vec3::splat(0.9), 7, 2.4);
                    buzz = (0.15, 0.05);
                }
                Happened::Knock(hard, normal) => {
                    let k = (hard / 18.0).clamp(0.0, 1.0);
                    let what = match racer.run.skin {
                        Skin::Wood => Fx::KnockWood,
                        Skin::Metal => Fx::KnockMetal,
                        Skin::Grass | Skin::Sand | Skin::Bouncy | Skin::Grip => Fx::KnockSoft,
                        Skin::Glass | Skin::Ice => Fx::KnockGlass,
                        _ => Fx::Knock,
                    };
                    play(what, 0.15 + k * 0.85, 1.15 - k * 0.35 + (now * 91.0).sin() * 0.05);
                    if hard > 6.0 {
                        sparks.burst(pos - normal * 0.5, color, (k * 22.0) as usize, 3.0 + k * 6.0);
                        shake = shake.max(k * 0.6);
                    }
                    buzz = (k * 0.9, 0.05 + k * 0.13);
                }
                Happened::Gem(i) => {
                    let n = racer.run.gems_taken();
                    racer.chain = (racer.chain.0 + 1, 2.2);
                    let chain = racer.chain.0;
                    // Up a scale for as long as they keep coming.
                    const SCALE: [i32; 8] = [0, 2, 4, 7, 9, 12, 14, 16];
                    play(Fx::Gem, 0.8, 2f32.powf(SCALE[(chain as usize - 1).min(7)] as f32 / 12.0));
                    kick = 0.2;
                    sparks.burst(course.level.pieces[i].pos() + Vec3::Y * 0.8, accent, 20 + 6 * chain.min(6) as usize, 5.0);
                    racer.say(if chain > 2 { format!("{chain} IN A ROW") } else { format!("GEM {n} OF {}", course.gems) }, accent, 1.2);
                    buzz = (0.25, 0.08);
                }
                Happened::AllGems => {
                    play(Fx::AllGems, 0.8, 1.0);
                    racer.say("GOAL OPEN", GOOD, 1.8);
                }
                Happened::Check { piece, ms } => {
                    play(Fx::Check, 0.8, 1.0);
                    sparks.ring(course.level.pieces[piece].pos() + Vec3::Y, GOOD, 30);
                    racer.flash(GOOD, 0.35);
                    kick = 0.45;
                    let nth = racer.run.splits.len();
                    match run.record.splits.get(nth.wrapping_sub(1)).filter(|_| run.solo() && settings.show_splits) {
                        Some(best) => {
                            let delta = ms as i64 - *best as i64;
                            let color = if delta <= 0 { GOOD } else { BAD };
                            racer.say(format!("{}{:.3}", if delta <= 0 { "-" } else { "+" }, delta.abs() as f32 / 1000.0), color, 2.2);
                        }
                        None => racer.say(clock(ms), Vec3::ONE, 1.8),
                    }
                    buzz = (0.35, 0.1);
                }
                Happened::Finish { ms } => {
                    play(Fx::Finish, 0.95, 1.0);
                    for i in 0..5 {
                        sparks.confetti(pos + Vec3::new((i as f32 - 2.0) * 1.2, 2.0, 0.0), 26);
                    }
                    sparks.ring(pos, GOLD, 40);
                    racer.flash(Vec3::ONE, 0.8);
                    if live && !matches!(run.source, Source::Endless(_)) {
                        run.slow = 0.55 * settings.juice;
                    }
                    shake = 0.3;
                    buzz = (0.8, 0.35);
                    run.places.push((entity, ms));
                    if live && let Some(seat) = racer.seat {
                        finish(&mut run, &mut profile, racer, seat, ms);
                    }
                }
                Happened::Fall => {
                    play(Fx::Fall, 0.8, 1.0);
                    if live {
                        profile.falls += 1;
                    }
                    racer.flash(BAD, 0.6);
                    // (Falling off is not a jump to be proud of.)
                    (racer.air, racer.drop, racer.chain) = (0.0, 0.0, (0, 0.0));
                    buzz = (0.5, 0.22);
                }
                Happened::Boost => {
                    play(Fx::Boost, 0.75, 1.0);
                    sparks.burst(pos, accent, 18, 7.0);
                    kick = 1.0;
                    shake = 0.25;
                    buzz = (0.6, 0.18);
                }
                Happened::Spring => {
                    play(Fx::Spring, 0.8, 1.0);
                    sparks.ring(pos - Vec3::Y * 0.4, GOLD, 18);
                    for kind in [crate::level::Kind::Spring, crate::level::Kind::Trampoline] {
                        if let Some(i) = nearest(&course, kind, pos) {
                            sprung.0.insert(i, now);
                        }
                    }
                    buzz = (0.5, 0.14);
                }
                Happened::Cannon => {
                    play(Fx::Cannon, 1.0, 1.0);
                    sparks.puff(pos, Vec3::splat(0.75), 26, 8.0);
                    sparks.burst(pos, Vec3::new(1.0, 0.5, 0.1), 30, 12.0);
                    kick = 1.2;
                    racer.flash(Vec3::new(1.0, 0.6, 0.2), 0.5);
                    shake = 0.9;
                    buzz = (1.0, 0.3);
                }
                Happened::Zapped => {
                    play(Fx::Zap, 0.8, 1.0);
                    sparks.burst(pos, BAD, 34, 9.0);
                    shake = 0.5;
                }
                Happened::Bumper(where_) => {
                    play(Fx::Bumper, 0.85, 0.94 + (now * 37.0).sin().abs() * 0.2);
                    for mut b in &mut bumped {
                        if b.0.distance(where_) < 1.0 {
                            b.1 = 1.0;
                        }
                    }
                    sparks.burst(pos, Vec3::new(1.0, 0.4, 0.8), 16, 7.0);
                    shake = 0.35;
                    buzz = (0.8, 0.12);
                }
                Happened::Took(power) => {
                    play(Fx::Took, 0.8, 1.0);
                    racer.say(power.title(), accent, 1.4);
                }
                Happened::Used(_) => {
                    play(Fx::Used, 0.9, 1.0);
                    sparks.ring(pos, color, 30);
                    shake = 0.25;
                    buzz = (0.7, 0.2);
                }
                Happened::Switch(_) => {
                    play(Fx::Switch, 0.85, 1.0);
                    racer.say("GATE OPEN", GOOD, 1.4);
                }
                Happened::Key(n) => {
                    play(Fx::Relic, 0.7, 1.25);
                    sparks.burst(pos, crate::stage::channel(n), 26, 6.0);
                    racer.say("KEY FOUND", crate::stage::channel(n), 1.6);
                }
                Happened::Door(at) => {
                    play(Fx::Switch, 0.9, 0.8);
                    sparks.ring(at + Vec3::Y, GOLD, 30);
                    racer.say("DOOR OPEN", GOOD, 1.4);
                }
                Happened::Smash(at) => {
                    play(Fx::Smash, 1.0, 1.0);
                    for k in 0..4 {
                        sparks.burst(at + Vec3::new((k as f32 - 1.5) * 0.8, 0.6, 0.0), Vec3::new(0.65, 0.95, 1.0), 22, 11.0);
                    }
                    if live {
                        run.slow = 0.16 * settings.juice;
                    }
                    kick = 0.8;
                    racer.flash(Vec3::new(0.7, 0.95, 1.0), 0.5);
                    shake = 0.9;
                    buzz = (1.0, 0.25);
                }
                Happened::Stomp => {
                    play(Fx::Stomp, 1.0, 1.0);
                    sparks.ring(pos - Vec3::Y * 0.4, Vec3::new(1.0, 0.3, 0.2), 40);
                    sparks.puff(pos, Vec3::splat(0.8), 22, 7.0);
                    if live {
                        run.slow = 0.10 * settings.juice;
                    }
                    dip = 1.0;
                    shake = 1.0;
                    buzz = (1.0, 0.3);
                }
                Happened::Warp => {
                    play(Fx::Warp, 0.8, 1.0);
                    sparks.burst(pos, Vec3::new(0.7, 0.4, 1.0), 26, 6.0);
                }
                Happened::Relic => {
                    play(Fx::Relic, 1.0, 1.0);
                    sparks.confetti(pos + Vec3::Y, 40);
                    racer.say("RELIC FOUND. NOW FINISH", GOLD, 2.6);
                }
                Happened::Clock(ms) => {
                    play(Fx::Clock, 0.8, 1.0);
                    racer.say(format!("-{:.1} SECONDS", ms as f32 / 1000.0), GOOD, 1.6);
                }
                Happened::Locked => {
                    play(Fx::Locked, 0.7, 1.0);
                    racer.say(format!("{} GEMS TO GO", course.gems - racer.run.gems_taken()), BAD, 1.6);
                }
            }
        }
        if let Some(seat) = racer.seat {
            for mut rig in &mut rigs {
                if rig.seat == seat {
                    rig.shake = rig.shake.max(shake * settings.shake);
                    rig.kick(kick * juice);
                    rig.dip = rig.dip.max(dip * juice);
                }
            }
            if let Some(taken) = stage.taken.get_mut(seat) {
                if taken.gems != racer.run.gems {
                    taken.gems.clone_from(&racer.run.gems);
                }
                taken.relic = racer.run.relic;
                taken.keys = racer.run.keys;
                taken.clocks.clone_from(&racer.run.clocks);
                taken.check = racer.run.check;
            }
        }
        if live && buzz.0 > 0.02 {
            for pad in &pads {
                if racer.hold == Hold::Anything || racer.hold == Hold::Pad(pad) {
                    oz_input::rumble::pulse(&mut rumble, pad, buzz.0, settings.rumble, buzz.1);
                }
            }
        }
    }
    // The race itself is over once everyone is home, or a while after the first.
    if live && run.phase == Phase::Going && !run.places.is_empty() {
        let racing = racers.iter().filter(|(_, r, _)| r.run.finished.is_none()).count();
        // Whoever is not home half a minute after the winner is out.
        let late = run.source == Source::Versus && racers.iter().any(|(_, r, _)| r.run.ms() > run.places[0].1 + 30_000);
        if racing == 0 || run.solo() || late {
            run.phase = Phase::Done(0.0);
            if !run.solo() && run.source != Source::Online {
                let first = run.places[0].0;
                if let Some(seat) = racers.get(first).ok().and_then(|(_, r, _)| r.seat) {
                    run.scores[seat] += 1;
                }
                profile.wins += 1;
                profile.save();
            }
        }
    }
    // Past a bend in the road the demo goes round again.
    if !live {
        for (_, mut racer, _) in &mut racers {
            if racer.run.finished.is_some() || racer.run.falls > 2 {
                let level = &course.level;
                let nature = racer.run.nature;
                let cuts = racer.run.cuts + 1;
                racer.run = Runner::new(&course);
                (racer.run.nature, racer.run.cuts) = (nature, cuts);
                racer.was = (racer.run.pos, racer.run.rot);
                racer.pilot = demo_pilot(level);
            }
        }
    }
    speaker.roll = if live && run.phase == Phase::Going { roll } else { None };
    speaker.wind = if live && run.phase == Phase::Going { wind } else { 0.0 };
    speaker.drive = if live { 0.35 + (fastest / (ROLL_SPEED * 1.3)).min(1.0) * 0.65 } else { 0.45 };
}

fn nearest(course: &Course, kind: crate::level::Kind, pos: Vec3) -> Option<usize> {
    course.level.pieces.iter().enumerate().filter(|(_, p)| p.kind == kind).min_by(|a, b| a.1.pos().distance(pos).total_cmp(&b.1.pos().distance(pos))).map(|(i, _)| i)
}

fn finish(run: &mut Run, profile: &mut Profile, racer: &mut Racer, seat: usize, ms: u32) {
    if run.solo() && run.from.is_some() {
        racer.say("FINISH", GOOD, 3.0);
        return;
    }
    if !run.solo() {
        let place = run.places.len();
        racer.say(if place == 1 { "FIRST!".into() } else { format!("{place}. PLACE") }, if place == 1 { GOLD } else { Vec3::ONE }, 4.0);
        return;
    }
    if seat != 0 {
        return;
    }
    // Test drives of the editor are entered too: that is how a level gets its author's time.
    let before = run.record.best;
    let (handling, par) = (run.handling, run.level.par);
    let earned = |ms: u32| Medal::with(ms, par, handling);
    let had = (before > 0).then(|| earned(before)).flatten();
    let medal = earned(ms);
    let splits = racer.run.splits.iter().map(|(_, ms)| *ms).collect();
    let best = racer.pilot.is_none() && run.source != Source::Test && profile.enter(&run.key, ms, splits, racer.run.relic);
    if best {
        save::save_ghost(&run.key, &run.track);
    }
    if racer.pilot.is_none() {
        profile.save();
    }
    racer.say(if best && before > 0 { "NEW BEST!".into() } else if let Some(m) = medal { m.title().to_string() } else { "FINISH".into() }, medal.map_or(Vec3::ONE, medal_color), 3.0);
    run.outcome = Some(Outcome { ms, medal, had, best, before, relic: racer.run.relic });
}

/// Ghosts keep pace with the clock.
fn haunt(run: Res<Run>, stage: Res<Stage>, racers: Query<&Racer>, mut bodies: Query<(&mut Transform, &mut Visibility), Without<Racer>>) {
    let me = racers.iter().next().map_or(Vec3::ZERO, |r| r.run.pos);
    for ghost in &run.ghosts {
        let Ok((mut at, mut seen)) = bodies.get_mut(ghost.body) else { continue };
        let t = stage.time * HZ as f32 / TRACK_EVERY as f32;
        let i = (t as usize).min(ghost.track.len().saturating_sub(1));
        let next = (i + 1).min(ghost.track.len() - 1);
        let (a, b) = (ghost.track[i], ghost.track[next]);
        // (A jump that long is a respawn or a warp.)
        at.translation = if a.distance(b) > 4.0 { a } else { a.lerp(b, t.fract()) };
        // Out of the way when it would sit in the player's face, and at the end.
        let away = at.translation.distance(me);
        let over = i + 1 >= ghost.track.len();
        *seen = if over || away < 0.7 { Visibility::Hidden } else { Visibility::Inherited };
    }
}

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// The chase camera: behind the marble, out of walls, pulling back with speed.
/// Is something at `other` in the way of an eye looking at `mine`?
fn hides(eye: Vec3, mine: Vec3, other: Vec3) -> bool {
    let sight = mine - eye;
    let along = (other - eye).dot(sight) / sight.length_squared().max(1e-4);
    // (Side by side is not in the way.)
    (0.0..0.93).contains(&along) && other.distance(eye + sight * along) < crate::physics::RADIUS * (0.35 + 0.65 * along) + 0.12
}

/// A rival right between the camera and its own marble is not shown to that player for as long.
fn make_way(
    mut commands: Commands,
    rigs: Query<(&Rig, &Transform)>,
    racers: Query<(Entity, &Racer, &Transform), Without<Rig>>,
    children: Query<&Children>,
    layers: Query<&RenderLayers>,
    mut was: Local<Vec<(Entity, Vec<usize>)>>,
) {
    was.retain(|w| racers.contains(w.0));
    for (e, _, at) in &racers {
        let blind: Vec<usize> = rigs
            .iter()
            .filter(|(rig, eye)| racers.iter().any(|(own, r, mine)| own != e && r.seat == Some(rig.seat) && hides(eye.translation, mine.translation, at.translation)))
            .map(|(rig, _)| rig.seat)
            .collect();
        let before = was.iter().position(|w| w.0 == e);
        if before.map_or(blind.is_empty(), |i| was[i].1 == blind) {
            continue;
        }
        let shown = if blind.is_empty() { RenderLayers::layer(0) } else { (0..MAX_SEATS).filter(|s| !blind.contains(s)).fold(RenderLayers::none(), |l, s| l.with(s + 1)) };
        // (Layer 5 is for what only throws shadows.)
        for part in children.iter_descendants(e).filter(|c| layers.get(*c).is_ok_and(|l| !l.intersects(&RenderLayers::layer(5)))) {
            commands.entity(part).insert(shown.clone());
        }
        match before {
            Some(i) => was[i].1 = blind,
            None => was.push((e, blind)),
        }
    }
}

fn follow(
    time: Res<Time>,
    stage: Res<Stage>,
    scene: Res<Scene>,
    run: Res<Run>,
    settings: Res<Settings>,
    racers: Query<(Entity, &Racer, &Transform), Without<Rig>>,
    mut rigs: Query<(&mut Rig, &mut Transform, &mut Projection)>,
    garage: Res<crate::menus::Pages>,
) {
    if *scene == Scene::Edit {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let now = time.elapsed_secs();
    for (mut rig, mut at, mut lens) in &mut rigs {
        if let Some(view) = garage.showcase() {
            // (Menus that want the camera for themselves place it.)
            *at = view;
            continue;
        }
        let Some((entity, racer, body)) = run.watch.and_then(|w| racers.get(w).ok()).or_else(|| racers.iter().find(|(_, r, _)| r.seat == Some(rig.seat))) else { continue };
        let watching = run.watch == Some(entity);
        let me = &racer.run;
        let pos = body.translation;
        let flat = Vec3::new(me.vel.x, 0.0, me.vel.z);
        let speed = me.vel.length();
        rig.aim(entity, racer, &settings);
        // Leans into a turn, a little.
        let bend = racer.drive.dir.perp_dot(Vec2::new(flat.x, flat.z).normalize_or_zero());
        let lean = if me.on_ground && settings.juice > 0.0 { bend * (speed / 24.0).min(1.0) * 0.032 * settings.juice } else { 0.0 };
        rig.lean += (lean - rig.lean) * (1.0 - (-dt * 5.0).exp());
        rig.punch *= (-dt * 3.2).exp();
        rig.dip *= (-dt * 7.0).exp();
        rig.idle += dt;
        let demo = racer.pilot.is_some();
        // Swing round behind the way it rolls, unless the player is looking or it is mid-loop.
        let level = me.normal.y > 0.55 || !me.on_ground;
        let assist = if demo || watching { 1.0 } else { settings.camera_assist };
        // Down a shaft: look down, and do not spin along.
        let shaft = stage.course.in_shaft(pos);
        if flat.length() > 3.0 && level && !shaft && rig.idle > if demo { 0.0 } else { settings.follow_after } && me.vel.y.abs() < flat.length() * 1.3 && assist > 0.0 {
            let want = (-flat.x).atan2(-flat.z);
            let turn = wrap(want - rig.yaw);
            // Rolling back toward the camera is steering, not a request to spin round.
            let k = if turn.abs() > 2.3 && !demo { 0.0 } else { (1.0 - (turn.abs() / PI).powi(3)).max(0.0) };
            rig.yaw += turn * (1.0 - (-dt * assist * k * (0.7 + flat.length() * 0.13)).exp());
        }
        if rig.idle > settings.follow_after + 0.7 && (settings.levels_out || demo) {
            let rest = if shaft { 0.85 } else { settings.camera_height } * if shaft { 1.0 } else if me.on_ground { 0.40 } else { 0.40 + (-me.vel.y * 0.02).clamp(-0.1, 0.35) };
            rig.pitch += (rest - rig.pitch) * (1.0 - (-dt * 1.4).exp());
        }
        let done = if watching { 0.0 } else if let Phase::Done(t) = run.phase { t } else if me.finished.is_some() { 1.0 } else { 0.0 };
        if done > 0.0 && !demo {
            rig.yaw += dt * 0.7;
            rig.pitch += (0.25 - rig.pitch) * dt * 2.0;
        }
        // Up and down is followed softly so bumps do not shake the view.
        let k = 1.0 - (-dt * 22.0).exp();
        let lift = 1.0 - (-dt * if me.on_ground { 13.0 } else { 17.0 }).exp();
        rig.focus.x += (pos.x - rig.focus.x) * k.max(0.5);
        rig.focus.z += (pos.z - rig.focus.z) * k.max(0.5);
        rig.focus.y += (pos.y - rig.focus.y) * lift;
        if rig.focus.distance(pos) > 2.5 {
            rig.focus = pos + (rig.focus - pos).clamp_length_max(2.5);
        }
        let turn = Quat::from_rotation_y(rig.yaw + rig.up) * Quat::from_rotation_x(-rig.pitch);
        let back = turn * Vec3::Z;
        let want = (3.7 + (speed * 0.045).min(1.6)) * settings.camera_distance * if done > 0.0 { 0.75 } else { 1.0 };
        let eye = rig.focus + Vec3::Y * 0.75;
        let wall = stage.course.ray(eye, back, want + 0.4);
        let wall = stage.course.ray_moving(&stage.world, stage.time, eye, back, wall.unwrap_or(want + 0.4)).or(wall);
        let clear = wall.map_or(want, |d| (d - 0.35).max(0.9));
        // In at once, out gently.
        rig.reach = if rig.reach == 0.0 || clear < rig.reach { clear } else { rig.reach + (clear - rig.reach) * (1.0 - (-dt * 4.0).exp()) };
        rig.shake = (rig.shake - dt * 1.8).max(0.0);
        let s = rig.shake * rig.shake * 0.35;
        let jolt = Vec3::new((now * 61.0).sin(), (now * 73.0).cos(), (now * 47.0).sin()) * s;
        at.translation = eye + back * rig.reach + jolt - Vec3::Y * rig.dip * 0.22;
        at.rotation = turn * Quat::from_rotation_z((now * 53.0).sin() * s * 0.12 + rig.lean);
        if let Projection::Perspective(lens) = &mut *lens {
            let want = settings.fov + ((speed - 12.0) * 0.75).clamp(0.0, 16.0);
            rig.fov = if rig.fov == 0.0 { want } else { rig.fov + (want - rig.fov) * (1.0 - (-dt * 5.0).exp()) };
            lens.fov = (((rig.fov + rig.punch * 11.0).to_radians() * 0.5).tan() * 0.62).atan() * 2.0;
        }
    }
}

/// One camera per player, sharing the window.
fn seats(
    mut commands: Commands,
    racers: Query<&Racer>,
    mut rigs: Query<(Entity, &Rig, &mut Camera)>,
    pixels: Res<oz_engine::small::Pixels>,
    scene: Res<Scene>,
) {
    let count = if *scene == Scene::Edit { 1 } else { racers.iter().filter_map(|r| r.seat).max().map_or(1, |m| m + 1) };
    let have = rigs.iter().count();
    for (e, rig, _) in &rigs {
        if rig.seat >= count {
            commands.entity(e).despawn();
        }
    }
    for seat in 0..count {
        if have == 0 || !rigs.iter().any(|(_, r, _)| r.seat == seat) {
            spawn_camera(&mut commands, seat);
        }
    }
    let whole = pixels.0;
    if whole.x < 8 || whole.y < 8 {
        return;
    }
    for (_, rig, mut camera) in &mut rigs {
        let (columns, rows) = match count {
            1 => (1, 1),
            // Side by side on wide screens, else one above the other.
            2 if whole.x * 10 >= whole.y * 13 => (2, 1),
            2 => (1, 2),
            _ => (2, 2),
        };
        let cell = UVec2::new(whole.x / columns, whole.y / rows);
        let at = UVec2::new(rig.seat as u32 % columns, rig.seat as u32 / columns);
        let view = (count > 1).then(|| Viewport { physical_position: at * cell, physical_size: cell.max(UVec2::ONE), ..default() });
        let same = match (&camera.viewport, &view) {
            (Some(a), Some(b)) => a.physical_position == b.physical_position && a.physical_size == b.physical_size,
            (None, None) => true,
            _ => false,
        };
        if !same {
            camera.viewport = view;
        }
    }
}

fn spawn_camera(commands: &mut Commands, seat: usize) {
    commands.spawn((
        oz_engine::small::Small,
        Camera3d::default(),
        Hdr,
        Camera { order: seat as isize, ..default() },
        Projection::Perspective(PerspectiveProjection { fov: 1.0, near: 0.08, far: 2_400.0, ..default() }),
        Tonemapping::AcesFitted,
        ColorGrading { global: ColorGradingGlobal { post_saturation: 1.12, ..default() }, midtones: ColorGradingSection { contrast: 1.08, ..default() }, ..default() },
        RenderLayers::from_layers(&[0, seat + 1]),
        Rig { seat, yaw: 0.0, pitch: 0.42, idle: 9.0, focus: Vec3::ZERO, reach: 0.0, cuts: None, shake: 0.0, fov: 0.0, up: 0.0, sweep: Vec2::ZERO, owed: 0.0, punch: 0.0, lean: 0.0, dip: 0.0 },
        Transform::from_xyz(0.0, 4.0, 9.0),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_in_front_is_in_the_way() {
        let (eye, mine) = (Vec3::new(0.0, 2.0, 5.0), Vec3::ZERO);
        assert!(hides(eye, mine, Vec3::new(0.0, 0.5, 1.4)));
        assert!(!hides(eye, mine, Vec3::new(1.0, 0.0, 0.0)), "beside");
        assert!(!hides(eye, mine, Vec3::new(0.0, 0.0, -1.5)), "ahead");
        assert!(!hides(eye, mine, Vec3::new(1.2, 0.5, 2.0)), "behind, but off to the side");
        assert!(!hides(eye, mine, Vec3::new(0.0, 3.0, 8.0)), "behind the camera");
    }
}
