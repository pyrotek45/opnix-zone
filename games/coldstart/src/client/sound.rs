//! What reaches the ears. It listens to the rules as the picture does, and tells the mixer what was
//! heard, from where, and through how many walls; it chooses the music, and what is in the air.

use super::{Play, options::{Options, Set}, sky::Eye, ui::Heard as Pressed};
use crate::{
    data::{foes::Kind, stuff::Element},
    sim::{Game, foe::{Mood, Side}, game::{News, Phase}, loot::Loot, world::{Land, chunk_of, train}},
    sound::{cues::{Bed, Cue, Far, Sound}, songs},
};
use bevy::{prelude::*, window::PrimaryWindow};
use oz_core::{model::Paint, synth::Space};
use oz_engine::speaker::{self, Live, SpeakerPlugin};
use oz_sound::{mixer::{Bus, Command, Mixer, OneShot}, score::Piece, shelf::Shelf, tone::Dice};
use std::{collections::HashMap, sync::{Arc, mpsc::Sender}};

/// Metres within which those out there are listened to.
const HEARS: f32 = 38.0;
/// The same for those as tall as a house, how loud it is at the least from anywhere within that, and how loud its steps are.
const HEARS_CRIER: f32 = 145.0;
const CRIER_AT_LEAST: f32 = 0.24;
const CRIER_TREADS: f32 = 0.10;
/// How loud steps are of one that walks about, of one that is after somebody, and of a large one: one has to hear them come.
const TREADS: (f32, f32, f32) = (0.5, 0.95, 1.3);
/// Seconds between two sounds of the same sort, so that ten at once are not ten times as loud.
const APART: f32 = 0.035;
/// Metres off from which the black is heard to come, how loud it is once it is there, and how low: it is
/// the noise of a train, far slower.
const RUMBLES_FROM: f32 = 2200.0;
const RUMBLES: f32 = 0.55;
const RUMBLES_AT: f32 = 0.34;
/// Metres within which somebody else's engine is listened to, and the train.
const ENGINE_CARRIES: f32 = 90.0;
const TRAIN_CARRIES: f32 = 160.0;
/// Metres a second sideways before tyres squeal, and seconds from one squeal to the next.
const SQUEALS: f32 = 2.2;
const SQUEAL_SECONDS: f32 = 0.65;
/// Seconds between two gulps of what goes under.
const GULP_SECONDS: f32 = 1.1;
/// Seconds a piece plays at least, so that a street corner does not change the music.
const PLAYS_ON: f32 = 14.0;

#[derive(Resource)]
struct Ears {
    say: Sender<Command>,
    shelf: Arc<Shelf<Sound>>,
    dice: Dice,
    levels: Option<[i32; 4]>,
    room: Option<(Land, bool)>,
    /// For each of them: metres since a foot came down, seconds until it makes itself heard, and where it was.
    feet: HashMap<u32, (f32, f32, Vec3)>,
    lately: HashMap<Sound, f32>,
    /// Seconds until a car that sinks is heard again.
    gulp: f32,
    /// Whether a world was open the last time.
    was_on: bool,
    far: f32,
    song: Option<usize>,
    played: f32,
    /// How much is going on, as the music hears it: up at once, and down slowly.
    heat: f32,
    /// How many fell one after another, and seconds left to go on with it.
    chain: (u32, f32),
}

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(SpeakerPlugin).add_systems(Startup, begin).add_systems(Last, (hear, reel.run_if(resource_exists::<Recorder>)).chain());
    }
}

fn begin(mut commands: Commands, mut live: ResMut<Assets<Live>>) {
    let say = if super::film::shot().is_some() {
        // Filmed, it is written down in step with the pictures, however long they take.
        let (say, ears) = std::sync::mpsc::channel();
        commands.insert_resource(Recorder { mixer: std::sync::Mutex::new(Mixer::new(ears)), heard: Vec::new(), owed: 0.0 });
        say
    } else { speaker::start(&mut commands, &mut live) };
    let shelf = Shelf::open(speaker::spare_threads().min(2));
    use Cue::*;
    let mut first: Vec<Sound> = [
        Move, Accept, Back, Deny, StepHard, StepWood, StepSoft, Pistol, Whoosh, Clang, Thud, Dry, MagOut, MagIn, Rack, Swap, Hurt, Pick, Click, Lamp, DoorOpen, DoorShut, Chest, Break, Fall, Groan, WindUp, Parry, Block, Dodge, Land, Jump, Revolver, Smg, Rifle, Shotgun, Good, Rare, LevelUp,
        Coin, Quest, Ping, Hammer, WoodHit, WoodBreak, Growl, Servo, FoeStep, Shriek, Crunch, WhooshBig, Siren, Down, Up, Heal, Eat, Shell, Blast, Glass, Craft, Start, CarDoor, Page,
    ].map(Sound::Cue).into();
    first.extend([Sound::Bed(Bed::Wind), Sound::Hit(false), Sound::Hit(true), Sound::Bed(Bed::Room), Sound::Bed(Bed::Heart), Sound::Casing, Sound::Bed(Bed::Fire), Sound::Bed(Bed::Engine), Sound::Chain]);
    // The first time somebody asks for one that is not made yet it is not heard at all.
    first.extend([
        Bell, Phone, Scream, Knock, SirenFar, Horn, TrainHorn, CarHorn, Dig, Crash, Stall, Tyre, Splash, StepMetal, StepSnow, Whistle, Ding, Cheer, Kick, Rocket, Rolls, Vault, Zap, Burn, Hot, Sizzle, Skill, Perk, QuestDone, Storied, Bark, Caw, Beep, Hatch, Lob, Flash, Hush, Heavy, Long, MastHum, TubeRoar, Crier, CrierFar, CrierTalk,
        Launcher, Jam, Locked, Ring, Clap, Cough, Arrives, Stomp, Sting, Slides, Muzak, Chime,
    ].map(Sound::Cue));
    first.extend((0..3).flat_map(|size| [Space::Street, Space::Open, Space::Room].map(|place| Sound::Tail(size, place))));
    first.push(Sound::Crack);
    first.push(Sound::Bed(Bed::Train));
    shelf.want(&first);
    commands.insert_resource(Ears { say, shelf, dice: Dice::new(super::fresh_seed() as u32), levels: None, room: None, feet: HashMap::new(), lately: HashMap::new(), gulp: 0.0, was_on: false, far: 9.0, song: None, played: 0.0, heat: 0.0, chain: (0, 0.0) });
}

/// What is heard while somebody films.
#[derive(Resource)]
struct Recorder { mixer: std::sync::Mutex<Mixer>, heard: Vec<i16>, owed: f32 }

/// As much sound as one picture lasts; at the end of the film it is written beside the pictures.
fn reel(mut r: ResMut<Recorder>, play: Res<Play>) {
    let r = &mut *r;
    r.owed += oz_sound::tone::RATE as f32 / super::film::RATE as f32;
    let many = r.owed as usize;
    r.owed -= many as f32;
    let Ok(mixer) = r.mixer.get_mut() else { return };
    let new: Vec<i16> = mixer.by_ref().take(many * 2).map(|x| (x.clamp(-1.0, 1.0) * 32_767.0) as i16).collect();
    if play.film.runs() { r.heard.extend(new) } else if !r.heard.is_empty() { super::film::keep_sound(&std::mem::take(&mut r.heard)) }
}

/// How a thing sounds from here.
#[derive(Clone, Copy)]
struct Heard { gain: f32, pan: f32, low: f32, wet: f32 }

const NEAR: Heard = Heard { gain: 1.0, pan: 0.0, low: 15_500.0, wet: 0.16 };

/// Metres round whoever sits in a car that are inside it, or part of it.
const ONES_OWN: f32 = 3.5;
/// Hertz above which little comes into a closed car, and how much of the air outside does.
const SHUT_IN: f32 = 2400.0;
const AIR_INSIDE: f32 = 0.35;

/// In a car with doors. On a bike everything is heard.
fn shut_in(game: &Game) -> bool {
    game.my_car().is_some_and(|c| c.kind != crate::sim::chunk::CarKind::Bike)
}

fn from_here(eye: &Eye, game: &Game, at: Vec3) -> Heard {
    let to = at - eye.at;
    let far = to.length();
    let way = to / far.max(0.01);
    let near = (far / 1.5).min(1.0);
    let hidden = far > 2.0 && !game.places.sees(eye.at, at + Vec3::Y * 0.4);
    // What is behind one is duller, which is how one knows.
    let behind = 1.0 - 0.35 * (-way.dot(eye.dir())).max(0.0) * near;
    Heard {
        gain: 1.0 / (1.0 + (far / 9.0).powf(1.7)) * if hidden { 0.6 } else { 1.0 },
        pan: way.dot(eye.turn * Vec3::X) * near * 0.85,
        low: (15_000.0 * (-far / 45.0).exp() * behind).min(if hidden { 1100.0 } else { 15_000.0 }).min(if far > ONES_OWN && shut_in(game) { SHUT_IN } else { 15_000.0 }).max(250.0),
        wet: (0.15 + far / 60.0).min(0.9) * if hidden { 1.3 } else { 1.0 },
    }
}

impl Ears {
    fn tell(&self, c: Command) {
        self.say.send(c).ok();
    }
    fn play(&mut self, sound: Sound, h: Heard, gain: f32, rate: f32, delay: f32, bus: Bus) {
        if h.gain * gain < 0.004 || self.lately.contains_key(&sound) { return }
        let chance = (self.dice.unit() * 1000.0) as u32;
        let Some(sample) = self.shelf.take(sound, chance) else { return };
        self.lately.insert(sound, APART);
        // Never quite the same twice; but a note is a note.
        let bent = if bus == Bus::Menu { 1.0 } else { self.dice.range(0.96, 1.05) };
        self.tell(Command::Play(OneShot { sample, gain: gain * h.gain, pan: h.pan, rate: rate * bent, cutoff_hz: h.low, wet: h.wet, bus, delay }));
    }
}

/// What it sounds like to stand on.
fn step(p: Paint) -> Cue {
    match p {
        Paint::Planks | Paint::Oak | Paint::Walnut | Paint::Wood => Cue::StepWood,
        Paint::Metal | Paint::Iron | Paint::Steel | Paint::Rust | Paint::Gunmetal => Cue::StepMetal,
        Paint::White | Paint::Snow => Cue::StepSnow,
        Paint::Concrete | Paint::Tile | Paint::Lino | Paint::Brick | Paint::Slate | Paint::Rock => Cue::StepHard,
        _ => Cue::StepSoft,
    }
}

/// How loud each is beside the others.
fn weight(c: Cue) -> f32 {
    use Cue::*;
    match c {
        Click | Lamp | Swap | Aim | Jump | Move => 0.5,
        Horn | Blast | Siren | TrainHorn | LevelUp | Storied | Parry => 1.0,
        Pick | Coin | Ping | Servo => 0.6,
        _ => 0.8,
    }
}
/// What is said of oneself, and is not in the world.
fn is_sign(c: Cue) -> bool {
    use Cue::*;
    matches!(c, Rare | Storied | LevelUp | Perk | Skill | Quest | QuestDone | Page | Ping | Craft | Good | Miss | Deny | Accept | Back | Move | Coin | Pick)
}

/// What a place rings like, what is in its air, and what is heard in it now and then.
fn place(land: Land, roofed: bool) -> ([f32; 3], Bed, &'static [Far]) {
    if roofed { return ([0.7, 0.55, 0.16], Bed::Room, &[Far::Creak, Far::Settle, Far::Drip, Far::Settle, Far::Static]) }
    match land {
        Land::City | Land::Works => ([2.6, 0.40, 0.26], Bed::Wind, &[Far::Metal, Far::Rumble, Far::Shots, Far::Static, Far::Creak]),
        Land::Kindling | Land::Settlement | Land::Homes => ([1.3, 0.55, 0.14], Bed::Wind, &[Far::Creak, Far::Howl, Far::Shots, Far::Metal, Far::Static]),
        Land::Woods => ([1.0, 0.65, 0.16], Bed::Trees, &[Far::Owl, Far::Creak, Far::Howl, Far::Settle]),
        Land::Hills | Land::Farms => ([1.8, 0.60, 0.12], Bed::Trees, &[Far::Owl, Far::Howl, Far::Rumble, Far::Creak]),
        Land::Marsh => ([1.2, 0.70, 0.18], Bed::Rain, &[Far::Drip, Far::Owl, Far::Creak]),
        Land::Snow => ([0.8, 0.75, 0.08], Bed::Snow, &[Far::Howl, Far::Rumble]),
        Land::Ash | Land::Glass => ([3.4, 0.35, 0.34], Bed::Snow, &[Far::Rumble, Far::Metal, Far::Static]),
    }
}

/// Which way a place answers a shot.
fn answers(land: Land, roofed: bool) -> Space {
    if roofed { Space::Room } else if matches!(land, Land::City | Land::Works | Land::Kindling | Land::Settlement | Land::Homes) { Space::Street } else { Space::Open }
}

/// Metres from one's ear at which a round that goes by is heard.
const PASSES_NEAR: f32 = 2.5;
/// How near a shot from there to there comes to somebody it did not end at.
fn past(from: Vec3, to: Vec3, ear: Vec3) -> f32 {
    let way = to - from;
    let k = (ear - from).dot(way) / way.length_squared().max(0.01);
    if (0.05..1.0).contains(&k) { (from + way * k).distance(ear) } else { f32::MAX }
}

/// How fast an engine turns at so many metres a second. It changes up as it goes: the note climbs,
/// falls back, and climbs again.
fn revs(pace: f32) -> f32 {
    let gear = (pace / 8.5).floor().min(3.0);
    0.8 + ((pace - gear * 8.5) / 8.5).min(1.4) * 0.62 + gear * 0.07
}

/// How loud an engine is to whoever sits beside it.
fn roars(pace: f32) -> f32 {
    0.34 + (pace * 0.006).min(0.2)
}

/// How loud tyres squeal that slide sideways at so many metres a second over that.
fn squeal(skids: f32, on: Paint) -> Option<f32> {
    (skids > SQUEALS && matches!(step(on), Cue::StepHard | Cue::StepMetal)).then(|| 0.16 * skids.min(3.5))
}

/// Which piece suits what is going on.
fn song(g: &Game, land: Land, great: bool) -> &'static Piece {
    let h = &g.hero;
    if h.down.is_some() { return &songs::DOWN }
    if great { return &songs::GREAT }
    if h.seat.is_some() { return &songs::DRIVE }
    if h.fire_near && g.phase() != Phase::Curfew || h.resting { return &songs::CAMP }
    if Game::in_sanctuary(h.at) || land == Land::Settlement { return &songs::HOME }
    if g.phase() != Phase::Grey { return &songs::CURFEW }
    if g.places.at(h.at).and_then(|k| k.home(h.at)).is_some_and(|x| x.1.tower) { return &songs::TOWER }
    match land { Land::Ash | Land::Snow | Land::Glass => &songs::WASTES, Land::Woods | Land::Hills | Land::Farms | Land::Marsh => &songs::ROADS, _ => &songs::STREETS }
}

#[allow(clippy::too_many_lines)]
fn hear(time: Res<Time<Real>>, mut play: ResMut<Play>, o: Res<Options>, eye: Res<Eye>, mut ears: ResMut<Ears>, windows: Query<&Window, With<PrimaryWindow>>) {
    let dt = time.delta_secs().min(0.1);
    let e = &mut *ears;
    let front = windows.iter().any(|w| w.focused) || super::film::shot().is_some();
    let levels = [Set::Volume, Set::Music, Set::World].map(|s| o.n(s));
    let levels = [levels[0], levels[1], levels[2], i32::from(front)];
    if e.levels != Some(levels) {
        e.levels = Some(levels);
        // As the ear counts it, not as the wire does; and nothing at all while something else is in front.
        let [all, music, world] = [levels[0], levels[1], levels[2]].map(|n| (n as f32 / 100.0).powf(1.6));
        e.tell(Command::Levels { all: if front { all * 1.3 } else { 0.0 }, music: music * 1.6, world: world * 1.4 });
    }
    e.lately.retain(|_, t| { *t -= dt; *t > 0.0 });
    e.gulp -= dt;
    e.chain.1 -= dt;
    e.played += dt;
    // Whoever goes back to the title leaves the noise behind, and the echo of the place too.
    if e.was_on && !play.on {
        e.tell(Command::StopAll);
        let (room, ..) = place(Land::Kindling, false);
        e.tell(Command::Room { seconds: room[0], dull: room[1], wet: room[2] });
    }
    e.was_on = play.on;
    let menu = Heard { wet: 0.05, ..NEAR };
    for h in std::mem::take(&mut play.heard) {
        let c = match h { Pressed::Move => Cue::Move, Pressed::Accept => Cue::Accept, Pressed::Back => Cue::Back, Pressed::Deny => Cue::Deny };
        e.play(Sound::Cue(c), menu, 0.8, 1.0, 0.0, Bus::Menu);
    }
    let open = play.pages_open();
    let still = open && play.alone();
    let (mut piece, mut muffled, mut heart, mut heat): (&'static Piece, f32, f32, f32) = (&songs::TITLE, 0.0, 0.0, 0.0);
    let mut rumble = 0.0;
    let mut beds = [(Bed::Wind, 0.22, 1.0), (Bed::Fire, 0.0, 1.0), (Bed::Engine, 0.0, 1.0)];
    // What goes by outside: how loud, from which side, and how fast.
    let (mut other, mut train) = ((0.0, 0.0, 1.0), (0.0, 0.0, 1.0));
    if let Some(g) = play.game.as_ref().filter(|_| play.on) {
        for n in &play.news { happened(e, n, g, &eye) }
        let land = g.places.world.land(chunk_of(g.hero.at));
        let h = &g.hero;
        let (room, bed, about) = place(land, h.roofed);
        if e.room != Some((land, h.roofed)) {
            e.room = Some((land, h.roofed));
            e.tell(Command::Room { seconds: room[0], dull: room[1], wet: room[2] });
            let mut want = vec![Sound::Bed(bed)];
            want.extend(about.iter().map(|f| Sound::Far(*f)));
            e.shelf.want(&want);
        }
        let mut great = false;
        for f in g.foes.iter().filter(|f| f.alive() && f.wild()) {
            let far = f.at.distance(h.at);
            let known = f.hunts();
            great |= f.kind.facts().great && known && far < 60.0;
            heat = heat.max(if known && far < 16.0 || matches!(f.mood, Mood::Wind | Mood::Act) && far < 25.0 { 2.0 } else if known && far < 40.0 { 1.1 } else if far < 14.0 { 0.75 } else { 0.0 });
            let crier = f.kind.giant();
            if still || far > if crier { HEARS_CRIER } else { HEARS } || f.side == Side::Friend { continue }
            let first = 1.0 + e.dice.unit() * 6.0;
            let (mut gone, mut next, was) = *e.feet.entry(f.id).or_insert((0.0, first, f.at));
            gone += was.distance(f.at).min(1.0);
            next -= dt;
            let tall = f.kind.facts().tall;
            // Large ones speak and tread lower.
            let low = (1.8 / tall).powf(0.45).clamp(0.5, 1.4);
            if gone > tall * 0.5 {
                gone = 0.0;
                if f.kind.aloft() == 0.0 { let s = from_here(&eye, g, f.at); let s = if crier { Heard { gain: s.gain.max(CRIER_TREADS), ..s } } else { s }; e.play(Sound::Cue(Cue::FoeStep), s, if tall > 2.6 { TREADS.2 } else if known { TREADS.1 } else { TREADS.0 }, low, 0.0, Bus::World) }
            }
            if next <= 0.0 {
                next = if known { 3.0 } else { 5.0 } + e.dice.unit() * 7.0;
                let c = match f.kind { Kind::Crier => if far > 45.0 || e.dice.unit() < 0.35 { Cue::CrierFar } else { Cue::CrierTalk }, Kind::Watchman => Cue::Horn, Kind::Outage => Cue::MastHum, Kind::WavingMan => Cue::TubeRoar, Kind::Hound | Kind::Plough => Cue::Growl, Kind::Tick | Kind::Kite | Kind::Photographer => Cue::Beep, Kind::Magpie => Cue::Caw, Kind::Matron => Cue::Hatch, Kind::Vendor | Kind::Commuter | Kind::LostProperty => Cue::Click, Kind::Moth | Kind::Wasp | Kind::Owl => Cue::Beep, Kind::Ballerina | Kind::Carousel | Kind::Chandelier => Cue::Bell, Kind::PiggyBank => Cue::Coin, Kind::DrumMajor => Cue::FoeStep, Kind::Teddy | Kind::Locomotive => Cue::Growl, Kind::Strider | Kind::Collector => Cue::Servo, _ => if e.dice.unit() < 0.6 { Cue::Groan } else { Cue::Servo } };
                let s = from_here(&eye, g, f.at + Vec3::Y * tall * 0.8);
                let s = if crier { Heard { gain: s.gain.max(CRIER_AT_LEAST), ..s } } else { s };
                // Its horns are as deep as they are made.
                let low = if crier { 1.0 } else { low };
                e.play(Sound::Cue(c), s, 0.5, low, 0.0, Bus::World);
            }
            e.feet.insert(f.id, (gone, next, f.at));
        }
        e.feet.retain(|id, _| g.foes.iter().any(|f| f.id == *id));
        // Of all nights this is the one in which nothing is heard, but the knocks.
        let quiet = g.omen() == Some(crate::data::nights::Night::Quiet);
        let shut = shut_in(g);
        // What lives to the north of here hears it first, and says so. Then it is quiet.
        let near = super::dread::near(g);
        if !still && near > 0.0 && super::dread::hush(g) == 0.0 {
            e.far -= dt * 4.0 * near;
            if e.far <= 0.0 && e.dice.unit() < 0.6 {
                e.far = 8.0 + e.dice.unit() * 20.0;
                let s = Heard { gain: 0.3 + 0.5 * near, pan: e.dice.range(-0.8, 0.8), low: if h.roofed || shut { 1400.0 } else { 4200.0 }, wet: 0.9 };
                let what = if e.dice.unit() < 0.6 { Far::Howl } else { Far::Creak };
                e.play(Sound::Far(what), s, 0.9, 0.9, 0.0, Bus::World);
            }
        }
        if super::dread::hush(g) > 0.0 { e.far = e.far.max(4.0) }
        if !still && !quiet { e.far -= dt * if heat > 1.5 { 0.2 } else { 1.0 } }
        if e.far <= 0.0 {
            e.far = 8.0 + e.dice.unit() * 20.0;
            let what = about[(e.dice.unit() * 0.999 * about.len() as f32) as usize];
            let pan = if e.dice.unit() < 0.5 { -1.0 } else { 1.0 } * e.dice.range(0.3, 0.95);
            let s = Heard { gain: e.dice.range(0.25, 0.6), pan, low: if h.roofed || shut { 1500.0 } else { 3500.0 }, wet: 0.8 };
            e.play(Sound::Far(what), s, 0.8, 1.0, 0.0, Bus::World);
        }
        beds[0] = (bed, if quiet { 0.0 } else if still { 0.08 } else if h.roofed { 0.22 } else { 0.32 } * if shut { AIR_INSIDE } else { 1.0 }, 1.0);
        if h.fire_near && !still { beds[1].1 = 0.4 }
        if let Some((id, _)) = h.seat && let Some(c) = g.cars.iter().find(|c| c.id == id) && c.runs() && !still {
            let pace = c.pace().abs();
            beds[2] = (Bed::Engine, roars(pace), revs(pace));
            let tyre = Sound::Cue(Cue::Tyre);
            if let Some(gain) = squeal(c.skids, g.surface(c.at)).filter(|_| !e.lately.contains_key(&tyre)) {
                e.play(tyre, NEAR, gain, 1.0, 0.0, Bus::Player);
                e.lately.insert(tyre, SQUEAL_SECONDS);
            }
        }
        if !still {
            let own = h.seat.map(|s| s.0);
            let far = |c: &crate::sim::car::Car| c.at.distance(eye.at);
            if let Some(c) = g.cars.iter().filter(|c| Some(c.id) != own && c.seats[0].is_some() && c.runs() && far(c) < ENGINE_CARRIES).min_by(|a, b| far(a).total_cmp(&far(b))) {
                let (s, pace) = (from_here(&eye, g, c.at + Vec3::Y), c.pace().abs());
                other = (roars(pace) * 1.4 * s.gain, s.pan, revs(pace));
            }
            if let Some((at, pace)) = train::near(eye.at, g.clock).filter(|w| w.0.distance(eye.at) < TRAIN_CARRIES).min_by(|a, b| a.0.distance(eye.at).total_cmp(&b.0.distance(eye.at))) {
                let (s, quick) = (from_here(&eye, g, at), pace.abs() / train::FAST);
                train = (0.9 * s.gain * (0.5 + 0.5 * quick), s.pan, 0.6 + 0.4 * quick);
            }
        }
        let life = h.life.health / h.most();
        if life < 0.35 { heart = 0.3 + 0.6 * (1.0 - life / 0.35); muffled = 0.35 * (1.0 - life / 0.35) }
        if h.down.is_some() { (heart, muffled) = (0.9, 0.7) }
        let off = crate::sim::black::off(g.clock, h.at);
        let off = if g.phase().curfew() { RUMBLES_FROM * 0.5 } else { off.0.min(off.1) as f32 };
        rumble = RUMBLES * (1.0 - off / RUMBLES_FROM).clamp(0.0, 1.0).powi(2) * if still { 0.0 } else { 1.0 };
        // In the last of it there is one's own heart, and at the very end nothing else.
        heart = heart.max(0.9 * super::dread::near(g).powi(2));
        muffled = muffled.max(0.85 * super::dread::hush(g));
        if still { heart = 0.0 }
        if open { muffled = muffled.max(0.35) }
        piece = song(g, land, great);
        if great { heat = 2.0 }
    } else { e.room = None; e.feet.clear() }
    if !play.on { play.news.clear() }
    e.heat += (heat - e.heat) * (1.0 - (-dt * if heat > e.heat { 4.0 } else { 0.22 }).exp());
    let id = std::ptr::from_ref(piece) as usize;
    // What cannot wait begins at once; the rest lets the last one have its time.
    if e.song != Some(id) && (e.song.is_none() || piece.sudden || e.played > PLAYS_ON || !play.on) {
        (e.song, e.played) = (Some(id), 0.0);
        let seed = (e.dice.unit() * 1e6) as u32;
        e.tell(Command::Music(Some(piece), seed));
    }
    e.tell(Command::Intensity(e.heat));
    e.tell(Command::World { speed: if play.is_slow() { 0.45 } else { 1.0 }, muffled });
    let list = beds.into_iter().chain([(Bed::Heart, heart, 1.0 + (heart - 0.3).max(0.0) * 0.6)]).map(|(bed, gain, rate)| (bed, gain, 0.0, rate));
    let list = list.chain([(Bed::Engine, other.0, other.1, other.2), (Bed::Train, train.0, train.1, train.2), (Bed::Train, rumble, 0.0, RUMBLES_AT)]);
    for (slot, (bed, gain, pan, rate)) in list.enumerate() {
        let sample = if gain > 0.0 { e.shelf.take(Sound::Bed(bed), 0) } else { None };
        e.tell(Command::Loop { slot, sample, gain, pan, rate });
    }
}

fn happened(e: &mut Ears, n: &News, g: &Game, eye: &Eye) {
    match n {
        News::Cue(c) => {
            e.play(Sound::Cue(*c), if is_sign(*c) { Heard { wet: 0.08, ..NEAR } } else { NEAR }, weight(*c), 1.0, 0.0, Bus::Player);
            if matches!(c, Cue::Parry | Cue::LevelUp | Cue::Storied | Cue::Down) { e.tell(Command::Duck(0.6)) }
        }
        News::Meets { .. } => e.play(Sound::Cue(Cue::Sting), Heard { gain: 0.9, pan: 0.0, low: 20_000.0, wet: 0.3 }, 1.0, 0.7, 0.0, Bus::World),
        News::CueAt(c, at) => { let h = from_here(eye, g, *at); let h = if matches!(c, Cue::Siren | Cue::SirenFar | Cue::Crier | Cue::MastHum | Cue::TubeRoar | Cue::Horn | Cue::TrainHorn | Cue::Blast) { Heard { gain: h.gain.max(0.3), ..h } } else { h }; e.play(Sound::Cue(*c), h, weight(*c), 1.0, 0.0, Bus::World) }
        News::Fired { who, from, to, gun, silent: false } => {
            let built = gun.build();
            let cue = if built.element == Element::Shock { Cue::Zap } else if built.loud() < 14.0 { Cue::Hush } else { Game::gun_cue(gun.kind) };
            let mine = *who == g.me;
            let h = if mine { NEAR } else { from_here(eye, g, *from) };
            let bus = if mine { Bus::Player } else { Bus::World };
            e.play(Sound::Cue(cue), h, if mine { 0.9 } else { 1.0 }, 1.0, 0.0, bus);
            // What comes back of it, from where it is heard.
            if !matches!(cue, Cue::Zap | Cue::Hush) {
                let size = built.def.sound.answer().min(2);
                e.play(Sound::Tail(size, answers(g.places.world.land(chunk_of(g.hero.at)), g.hero.roofed)), Heard { wet: 0.0, ..h }, 0.5 + 0.12 * f32::from(size), 1.0, 0.0, bus);
            }
            if !mine && past(*from, *to, eye.at) < PASSES_NEAR { e.play(Sound::Crack, NEAR, 0.5, 1.0, 0.0, Bus::World) }
            // Whoever has to work it is heard doing that.
            if oz_core::handling::worked_by_hand(&built.def) { e.play(Sound::Cue(Cue::Rack), h, 0.6, 1.0, built.stats.interval * oz_core::handling::WORKED, bus) }
            if mine && cue != Cue::Zap && cue != Cue::Launcher { e.play(Sound::Casing, Heard { pan: 0.35, gain: 0.3, ..NEAR }, 0.6, 1.0, 0.42, Bus::Player) }
        }
        News::Harm { at, head, .. } => { let h = from_here(eye, g, *at); e.play(Sound::Hit(*head), Heard { gain: h.gain.max(0.5), ..h }, if *head { 1.0 } else { 0.7 }, 1.0, 0.0, Bus::Player) }
        News::Died2 { at, mine, kind } => {
            let h = from_here(eye, g, *at);
            let h = if *mine { Heard { gain: h.gain.max(0.6), ..h } } else { h };
            let low = (1.8 / kind.facts().tall).powf(0.4).clamp(0.55, 1.3);
            e.play(Sound::Cue(Cue::Break), h, 1.0, low, 0.0, Bus::Player);
            e.play(Sound::Cue(Cue::Fall), h, 0.6, low, 0.45, Bus::Player);
            if *mine {
                e.tell(Command::Duck(0.4));
                e.chain = (if e.chain.1 > 0.0 { e.chain.0 + 1 } else { 1 }, 6.0);
                // Each in a row is a step higher.
                if e.chain.0 > 1 { let step = [0, 2, 4, 7, 9, 12, 14][(e.chain.0 as usize - 2).min(6)]; e.play(Sound::Chain, NEAR, 0.55, 2.0_f32.powf(step as f32 / 12.0), 0.06, Bus::Menu) }
            }
        }
        News::Blast { at, .. } => { let h = from_here(eye, g, *at); e.play(Sound::Cue(Cue::Blast), Heard { gain: h.gain.max(0.35), ..h }, 1.0, 1.0, 0.0, Bus::Player); e.tell(Command::Duck(0.7)) }
        News::Struck { at, paint, .. } => { let h = from_here(eye, g, *at); let c = match step(*paint) { Cue::StepWood => Cue::WoodHit, Cue::StepMetal => Cue::Clang, _ if *paint == Paint::Glass => Cue::Glass, _ => Cue::Thud }; e.play(Sound::Cue(c), h, 0.35, 1.5, 0.0, Bus::World) }
        News::Step { surface, loud } => e.play(Sound::Cue(step(*surface)), NEAR, 0.12 + 0.28 * loud, 1.0, 0.0, Bus::Player),
        News::Hurt { from, .. } => { let h = from_here(eye, g, *from); e.play(Sound::Cue(Cue::Hurt), Heard { pan: h.pan * 0.6, ..NEAR }, 0.9, 1.0, 0.0, Bus::Player) }
        News::Down => e.play(Sound::Cue(Cue::Down), NEAR, 1.0, 1.0, 0.0, Bus::Player),
        News::Parry { .. } => { e.play(Sound::Cue(Cue::Parry), NEAR, 1.0, 1.0, 0.0, Bus::Player); e.tell(Command::Duck(0.6)) }
        News::Level(_) => e.play(Sound::Cue(Cue::LevelUp), NEAR, 0.9, 1.0, 0.0, Bus::Menu),
        News::Learned(..) => e.play(Sound::Cue(Cue::Skill), NEAR, 0.6, 1.0, 0.0, Bus::Menu),
        News::Got(l) => { let c = match l { Loot::Item(i) if i.rare() as u8 >= 4 => Cue::Storied, Loot::Item(i) if i.rare() as u8 >= 2 => Cue::Rare, _ => Cue::Pick }; e.play(Sound::Cue(c), NEAR, 0.7, 1.0, 0.0, Bus::Player) }
        News::Tale { radio: true, .. } => { e.play(Sound::Cue(Cue::Click), NEAR, 0.7, 1.0, 0.0, Bus::Player); e.play(Sound::Cue(Cue::Zap), Heard { low: 2600.0, ..NEAR }, 0.16, 0.6, 0.05, Bus::Player); e.play(Sound::Cue(Cue::Beep), Heard { low: 3000.0, ..NEAR }, 0.35, 0.8, 0.2, Bus::Player) }
        News::Tale { .. } => e.play(Sound::Cue(Cue::Page), NEAR, 0.7, 0.9, 0.0, Bus::Player),
        News::Page(_) => e.play(Sound::Cue(Cue::Page), NEAR, 0.7, 1.0, 0.0, Bus::Player),
        News::Paid { .. } => e.play(Sound::Cue(Cue::QuestDone), NEAR, 0.9, 1.0, 0.0, Bus::Menu),
        News::Dawn(_) | News::Arrived | News::Found(_) => e.play(Sound::Cue(Cue::Quest), NEAR, 0.7, 1.0, 0.0, Bus::Menu),
        // Everything else goes quiet under it.
        News::Curfew => { e.play(Sound::Cue(Cue::Arrives), Heard { low: 9000.0, wet: 0.4, ..NEAR }, 1.0, 1.0, 0.0, Bus::World); e.tell(Command::Duck(0.25)) }
        News::Comfort(_) => e.play(Sound::Cue(Cue::Good), NEAR, 0.8, 0.8, 0.0, Bus::Menu),
        News::Siren => { e.play(Sound::Cue(Cue::Siren), Heard { low: 5000.0, wet: 0.6, ..NEAR }, 0.7, 1.0, 0.0, Bus::World); e.tell(Command::Duck(0.5)) }
        News::Ping { .. } => e.play(Sound::Cue(Cue::Ping), NEAR, 0.6, 1.0, 0.0, Bus::Menu),
        News::Trades | News::Handed { .. } | News::Shown { .. } => e.play(Sound::Cue(Cue::Coin), NEAR, 0.7, 1.0, 0.0, Bus::Player),
        News::Crash(k) => e.play(Sound::Cue(Cue::Crash), NEAR, 0.4 + 0.6 * k.min(1.0), 1.0, 0.0, Bus::Player),
        News::Ice { at, how } => { let h = from_here(eye, g, *at); e.play(Sound::Cue(Cue::Glass), h, 0.5 + 0.5 * how.min(1.0), 0.6, 0.0, Bus::World) }
        News::Sinks { at } => if e.gulp <= 0.0 { let h = from_here(eye, g, *at); e.gulp = GULP_SECONDS; e.play(Sound::Cue(Cue::Splash), h, 0.7, 0.6, 0.0, Bus::World) },
        News::Rises { at, .. } => { let h = from_here(eye, g, *at); e.play(Sound::Cue(Cue::Heal), h, 0.8, 0.8, 0.0, Bus::World) }
        News::Played { cue, at, rate } => e.play(Sound::Cue(*cue), from_here(eye, g, *at), weight(*cue), *rate, 0.0, Bus::World),
        News::Touched { .. } | News::Secret { .. } => {}
        News::Through(_) => e.play(Sound::Cue(Cue::Ding), NEAR, 0.8, 1.25, 0.0, Bus::Player),
        News::Target { at, friend, .. } => { let h = from_here(eye, g, *at); e.play(Sound::Cue(if *friend { Cue::Deny } else { Cue::Ding }), Heard { gain: h.gain.max(0.4), ..h }, 0.8, 1.0, 0.0, Bus::World) }
        News::Goal { .. } => e.play(Sound::Cue(Cue::Horn), NEAR, 0.4, 1.7, 0.0, Bus::World),
        News::Firework(at) => { let h = from_here(eye, g, *at); e.play(Sound::Cue(Cue::Rocket), Heard { gain: h.gain.max(0.18), ..h }, 1.0, 1.0, 0.0, Bus::World) }
        News::Rolled { won: Some(won), .. } => e.play(Sound::Cue(if *won { Cue::Rare } else { Cue::Miss }), NEAR, 0.6, 1.0, 0.7, Bus::Player),
        News::Five(_) => e.play(Sound::Cue(Cue::Clap), NEAR, 1.0, 1.0, 0.0, Bus::Player),
        News::Today => e.play(Sound::Cue(Cue::Skill), NEAR, 0.4, 1.3, 0.0, Bus::Menu),
        News::Robbed(_) => e.play(Sound::Cue(Cue::Down), NEAR, 0.5, 1.6, 0.0, Bus::Player),
        News::Others { what, .. } => {
            use crate::sim::others::Shows;
            let (cue, at, gain, rate) = match what {
                Shows::Hits { at, head, .. } => { e.play(Sound::Hit(*head), from_here(eye, g, *at), 0.6, 1.0, 0.0, Bus::World); return }
                Shows::Parry { at } => (Cue::Parry, at, 0.9, 1.0),
                Shows::Clean { at } => (Cue::Ring, at, 0.5, 1.0),
                Shows::Step { at, paint, loud } => (step(*paint), at, 0.16 + 0.34 * loud, 1.0),
                Shows::Crash { at, hard } => (Cue::Crash, at, 0.4 + 0.6 * hard.min(1.0), 1.0),
                Shows::Ram { at, hard, .. } => (Cue::Crunch, at, 0.5 + 0.5 * hard, 0.8),
                Shows::Hurt { at, .. } => (Cue::Hurt, at, 0.6, 1.0),
                Shows::Five { at } => (Cue::Clap, at, 0.9, 1.0),
                _ => return,
            };
            e.play(Sound::Cue(cue), from_here(eye, g, *at), gain, rate, 0.0, Bus::World);
        }
        News::Clean => e.play(Sound::Cue(Cue::Good), NEAR, 0.6, 1.0, 0.0, Bus::Player),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floors_sound_like_what_they_are() {
        assert_eq!((step(Paint::Planks), step(Paint::Tile), step(Paint::Rust), step(Paint::Mud)), (Cue::StepWood, Cue::StepHard, Cue::StepMetal, Cue::StepSoft));
    }

    #[test]
    fn tyres_squeal_on_the_road_and_only_when_they_slide() {
        assert!(squeal(0.6, Paint::Slate).is_none() && squeal(3.0, Paint::Mud).is_none());
        assert!(squeal(3.0, Paint::Slate).is_some_and(|gain| (0.2..0.8).contains(&gain)));
    }

    #[test]
    fn an_engine_climbs_and_changes_up() {
        assert!(revs(8.0) > revs(1.0) && revs(8.6) < revs(8.4));
        assert!((0..60).all(|v| (0.5..2.0).contains(&revs(v as f32))));
    }
}
