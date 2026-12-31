//! What reaches the ears: this listens to the rules as the picture does, and tells the mixer
//! ([`crate::sound`]) what was heard, from where, and through how many walls.

use oz_engine::skeleton::Manner;
use super::{Play, eye::Eye, options::{Options, Set}};
use crate::{
    data::{foes::Kind, regions::REGIONS},
    sim::{Fx, Snd, foe::{Foe, State}, map::Floor},
    sound::{
        cues::{Act, Bed, Cue, Far, Ground, place, stuff, voice},
        score,
    },
};
use bevy::prelude::*;
use oz_engine::speaker::{self, Live, SpeakerPlugin};
use oz_sound::{
    mixer::{Bus, Command, OneShot},
    score::Piece,
    shelf::Shelf,
    tone::Dice,
};
use std::{collections::HashMap, sync::{Arc, mpsc::Sender}};

#[derive(Resource)]
struct Ears {
    say: Sender<Command>,
    shelf: Arc<Shelf<Cue>>,
    dice: Dice,
    place: Option<(u16, usize)>,
    levels: Option<[i32; 3]>,
    /// For each of them: how far since a foot came down, and seconds until it makes itself heard.
    feet: HashMap<u32, (f32, f32)>,
    far: f32,
    song: Option<usize>,
    over: bool,
}

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(SpeakerPlugin).add_systems(Startup, begin).add_systems(Update, hear.after(super::step));
    }
}

fn begin(mut commands: Commands, mut live: ResMut<Assets<Live>>) {
    let say = speaker::start(&mut commands, &mut live);
    let shelf = Shelf::open(speaker::spare_threads().min(2));
    use Snd::*;
    let mut first: Vec<Cue> = [Move, Accept, Back, Talk, Deny, Swing, BigSwing, Dodge, Hurt, Block, Perfect, Clean, Reel, Kill, Slam, Wind, Grab, Throw, GuardBreak, Door, Chest, Find, Gold, Lamp, Tired, Urn, Loose, Fire, Frost, Light, Drink, Heal, Fall, LampOut, Gate, LordWake, LordPart, Gather, Crash, Strike].map(Cue::Snd).into();
    first.extend([Cue::Step(Ground::Mud), Cue::Bed(Bed::Rain), Cue::Bed(Bed::Heart), Cue::Spatter, Cue::Fall]);
    shelf.want(&first);
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |t| t.subsec_nanos());
    commands.insert_resource(Ears { say, shelf, dice: Dice::new(seed), place: None, levels: None, feet: HashMap::new(), far: 8.0, song: None, over: false });
}

fn anthem(kind: Kind) -> &'static Piece {
    match kind {
        Kind::Choirless => &score::CHOIRLESS,
        Kind::Ferrywife => &score::FERRYWIFE,
        Kind::Hourwarden => &score::HOURWARDEN,
        Kind::LanternStag => &score::STAG,
        Kind::Bellfounder => &score::BELLFOUNDER,
        Kind::OtherHesk => &score::OTHER,
        Kind::Choirmother => &score::CHOIRMOTHER,
        Kind::Mae => &score::MAE,
        Kind::FirstSleeper => &score::SLEEPER,
        Kind::Miremaw => &score::MIREMAW,
        Kind::FifthDelver => &score::FIFTH_DELVER,
        Kind::NightNurse => &score::NURSE,
        Kind::SwallowedWord => &score::WORD,
        Kind::KeeperOfNames => &score::KEEPER,
        Kind::Ringmaster => &score::RINGMASTER,
        Kind::TenthBell | Kind::Collector => &score::HUNTED,
        _ => &score::STRAW_KING,
    }
}

const FLOORS: [&Piece; 13] = [&score::CRYPT, &score::DROWNED, &score::CLOCKS, &score::MOTHWOOD, &score::KILNS, &score::BELOW, &score::SALT, &score::TOWER, &score::HUSH, &score::WINTER, &score::THROAT, &score::STACKS, &score::FAIR];

/// And in the middle of each.
const DEEPER: [&Piece; 13] = [&score::CRYPT_DEEP, &score::DROWNED_DEEP, &score::CLOCKS_DEEP, &score::WOOD_DEEP, &score::KILNS_DEEP, &score::BELOW_DEEP, &score::SALT_DEEP, &score::TOWER_DEEP, &score::COLD_ROOMS, &score::COLD_ROOMS, &score::WARM_ROOMS, &score::COLD_ROOMS, &score::WARM_ROOMS];

/// How a thing sounds from here.
struct Heard {
    gain: f32,
    pan: f32,
    low: f32,
    wet: f32,
}

fn from_here(eye: &Eye, floor: Option<&Floor>, at: Vec2) -> Heard {
    let here = Vec2::new(eye.at.x, eye.at.z);
    let way = at - here;
    let far = way.length();
    let dir = way / far.max(0.01);
    let (right, ahead) = (Vec2::new(eye.yaw.cos(), -eye.yaw.sin()), Vec2::new(-eye.yaw.sin(), -eye.yaw.cos()));
    let near = (far / 1.2).min(1.0);
    let hidden = far > 1.5 && floor.is_some_and(|f| !f.sees(here, at));
    // What is behind you is duller, which is how you know.
    let behind = 1.0 - 0.35 * (-dir.dot(ahead)).max(0.0) * near;
    Heard {
        gain: 1.0 / (1.0 + (far / 5.0).powf(1.7)) * if hidden { 0.55 } else { 1.0 },
        pan: dir.dot(right) * near * 0.85,
        low: (15_000.0 * (-far / 20.0).exp() * behind).min(if hidden { 950.0 } else { 15_000.0 }),
        wet: (0.22 + far / 26.0).min(1.0) * if hidden { 1.3 } else { 1.0 },
    }
}

impl Ears {
    fn tell(&self, s: Command) {
        self.say.send(s).ok();
    }

    #[allow(clippy::too_many_arguments)]
    fn play(&mut self, cue: Cue, h: &Heard, gain: f32, rate: f32, wait: f32, bus: Bus) {
        if h.gain * gain < 0.004 {
            return;
        }
        let chance = (self.dice.unit() * 1000.0) as u32;
        let Some(sample) = self.shelf.take(cue, chance) else { return };
        let rate = rate * self.dice.range(0.96, 1.05);
        let gain = gain * h.gain * self.dice.range(0.9, 1.05);
        self.tell(Command::Play(OneShot { sample, gain, pan: h.pan, rate, cutoff_hz: h.low, wet: h.wet, bus, delay: wait }));
    }

    fn foe(&mut self, foe: &Foe, act: Act, h: &Heard, gain: f32, wait: f32) {
        let (v, high) = voice(foe.kind);
        let bus = if matches!(act, Act::Lurk | Act::Step) { Bus::World } else { Bus::Player };
        self.play(Cue::Foe(v, act), h, gain, high * if foe.small { 1.25 } else if foe.great { 0.8 } else { 1.0 }, wait, bus);
    }
}

const NEAR: Heard = Heard { gain: 1.0, pan: 0.0, low: 15_500.0, wet: 0.16 };

fn side(pan: f32) -> &'static str {
    if pan < -0.3 { "LEFT" } else if pan > 0.3 { "RIGHT" } else { "NEAR" }
}

#[allow(clippy::too_many_lines)]
fn hear(time: Res<Time<Real>>, mut play: ResMut<Play>, o: Res<Options>, eye: Res<Eye>, mut ears: ResMut<Ears>, mut dread: ResMut<super::watchers::Dread>, mut bits: ResMut<super::actors::Bits>) {
    let dt = time.delta_secs().min(0.1);
    let (play, e) = (&mut *play, &mut *ears);
    let levels = [Set::Volume, Set::Music, Set::Voices].map(|s| o.n(s));
    if e.levels != Some(levels) {
        e.levels = Some(levels);
        // As the ear counts it, not as the wire does.
        let [all, music, dark] = levels.map(|n| (n as f32 / 100.0).powf(1.6));
        e.tell(Command::Levels { all: all * 1.3, music: music * 1.7, world: dark * 1.4 });
    }
    let Play { game, behind, fx, later, panel, guide, .. } = play;
    let floor = game.as_ref().map_or(&*behind, |g| &g.floor);
    for l in bits.landed.drain(..) {
        let h = from_here(&eye, Some(floor), Vec2::new(l.at.x, l.at.z));
        let loud = (l.hard / 5.0).clamp(0.2, 1.0);
        let pitch = 1.12 - loud * 0.25;
        if matches!(l.stuff, crate::sound::cues::Stuff::Flesh | crate::sound::cues::Stuff::Cloth) {
            e.play(Cue::Fall, &h, 0.75 * loud, pitch, 0.0, Bus::Player);
        } else {
            e.play(Cue::Struck(l.stuff, false), &h, 0.5 * loud, pitch * 0.85, 0.0, Bus::Player);
        }
    }
    let layout = REGIONS[floor.region].layout;
    let town = floor.number == 0;
    let (room, bed, ground, about) = place(town, layout);
    if e.place != Some((floor.number, floor.region)) || fx.contains(&Fx::Enter) {
        e.place = Some((floor.number, floor.region));
        e.tell(Command::Room { seconds: room[0], dull: room[1], wet: room[2] });
        e.feet.clear();
        e.far = 7.0;
        let mut kinds: Vec<Kind> = floor.foes.iter().map(|f| f.0).collect();
        if game.as_ref().is_some_and(|g| g.vigil.is_some() && !g.in_camp()) {
            // On a vigil they come later; what they sound like is made before they do.
            kinds.extend(REGIONS[floor.region].foes);
        }
        kinds.sort_unstable();
        kinds.dedup();
        let mut want = vec![Cue::Bed(bed), Cue::Step(ground), Cue::Step(Ground::Wet)];
        for k in kinds {
            let v = voice(k).0;
            want.extend([Cue::Struck(stuff(k), false), Cue::Struck(stuff(k), true)]);
            want.extend([Act::See, Act::Wind, Act::Hurt, Act::Die, Act::Lurk, Act::Step].map(|a| Cue::Foe(v, a)));
        }
        want.extend(about.iter().map(|f| Cue::Far(*f)));
        e.shelf.want(&want);
    }

    let words = o.on(Set::Captions);
    let mut said: Option<String> = None;
    let mut read = |text: &str, h: &Heard| if words && h.gain > 0.05 { said = Some(format!("({}) {text}", side(h.pan))) };

    // What happened.
    for f in fx.iter() {
        match f {
            Fx::Sound(s, at) => {
                let h = at.map_or(NEAR, |at| from_here(&eye, Some(floor), at));
                let own = at.is_none();
                let who = at.and_then(|at| game.as_ref().and_then(|g| g.foes.iter().filter(|f| f.at.distance_squared(at) < 1.0).min_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at)))));
                let lord = who.is_some_and(|f| f.kind.is_lord());
                match s {
                    Snd::Step | Snd::WetStep => {
                        let wet = *s == Snd::WetStep;
                        e.play(Cue::Step(if wet { Ground::Wet } else { ground }), &h, if own { 0.34 } else { 0.6 }, 1.0, 0.0, Bus::Player);
                    }
                    Snd::Wake => if let Some(f) = who {
                        e.foe(f, Act::See, &Heard { gain: h.gain.max(0.35), ..h }, 1.0, 0.0);
                        read("SOMETHING HAS SEEN YOU", &h);
                    },
                    Snd::Wind | Snd::Grab => {
                        e.play(Cue::Snd(*s), &h, if *s == Snd::Grab { 0.75 } else { 0.55 }, if lord { 0.75 } else { 1.0 }, 0.0, Bus::Player);
                        if let Some(f) = who {
                            e.foe(f, Act::Wind, &h, if lord { 1.0 } else { 0.7 }, 0.0);
                        }
                    }
                    Snd::Hit | Snd::BigHit => {
                        let great = *s == Snd::BigHit;
                        let Some(f) = who else { continue };
                        // Each in a row that nothing has answered is pitched a little over the last.
                        let climb = 1.0 + game.as_ref().map_or(0.0, |g| g.body.rhythm.min(8) as f32) * 0.022;
                        // It lands on the ear as hard however far the blade is.
                        let h = Heard { gain: h.gain.max(0.7), ..h };
                        e.play(Cue::Struck(stuff(f.kind), great), &h, if great { 1.25 } else { 1.0 }, if lord { 0.88 } else { 1.0 } * climb, 0.0, Bus::Player);
                        if great {
                            e.tell(Command::Duck(0.28));
                            e.play(Cue::Spatter, &h, 0.4, 1.0, 0.16, Bus::Player);
                        }
                        if f.alive() && (great || e.dice.unit() < 0.55) {
                            e.foe(f, Act::Hurt, &h, 0.6, 0.02);
                        }
                    }
                    Snd::Kill | Snd::FoeDie | Snd::LordDie => {
                        let h = Heard { gain: h.gain.max(0.7), ..h };
                        e.play(Cue::Snd(*s), &h, 1.0, 1.0, 0.0, Bus::Player);
                        if let Some(f) = who {
                            e.foe(f, Act::Die, &h, 0.9, 0.05);
                        }
                        // The rest are heard when they land, wherever that is.
                        if who.is_none_or(|f| super::ends::manner(f.kind) == Manner::Still) {
                            e.play(Cue::Fall, &h, 0.7, 1.0, 0.42, Bus::Player);
                        }
                        e.tell(Command::Duck(if lord { 0.9 } else { 0.35 }));
                    }
                    Snd::Swing | Snd::BigSwing if own => {
                        let slow = game.as_ref().map_or(0.17, |g| g.weapon().facts().wind);
                        e.play(Cue::Snd(*s), &NEAR, 0.75, (0.18 / slow).powf(0.45).clamp(0.7, 1.35), if *s == Snd::BigSwing { 0.05 } else { 0.0 }, Bus::Player);
                    }
                    Snd::LowBell | Snd::MidBell | Snd::HighBell => e.play(Cue::Snd(Snd::Bell), &h, 1.0, match s { Snd::LowBell => 0.55, Snd::MidBell => 0.92, _ => 1.55 }, 0.0, Bus::Player),
                    Snd::Move | Snd::Accept | Snd::Back | Snd::Deny | Snd::Buy | Snd::Talk | Snd::Learn | Snd::Page => e.play(Cue::Snd(*s), &Heard { wet: 0.05, ..NEAR }, 0.8, 1.0, 0.0, Bus::Menu),
                    _ => {
                        match s {
                            Snd::Perfect | Snd::Clean => e.tell(Command::Duck(0.75)),
                            Snd::Art => e.tell(Command::Duck(0.85)),
                            Snd::Reel | Snd::LordPart => e.tell(Command::Duck(0.6)),
                            Snd::LordWake => {
                                e.tell(Command::Duck(0.85));
                                read("SOMETHING VERY LARGE", &h);
                            }
                            Snd::Water => read("WATER MOVES", &h),
                            Snd::Door => read("A DOOR", &h),
                            Snd::Gate => read("A GATE COMES DOWN", &h),
                            Snd::Gather => {
                                e.tell(Command::Duck(0.55));
                                read("IT DRAWS ITSELF UP", &h);
                            }
                            Snd::Crash => {
                                e.tell(Command::Duck(0.5));
                                read("THE FLOOR BREAKS", &h);
                            }
                            Snd::Slam => read("THE FLOOR SHAKES", &h),
                            _ => {}
                        }
                        e.play(Cue::Snd(*s), &h, 0.95, if lord { 0.85 } else { 1.0 }, 0.0, Bus::Player);
                    }
                }
            }
            Fx::Changed | Fx::Saved => {}
            _ => {}
        }
    }

    if let Some((what, at)) = dread.said.take() {
        let h = from_here(&eye, None, at);
        e.play(Cue::Far(what), &Heard { gain: h.gain.max(0.5), wet: 0.35, ..h }, 0.9, 1.0, 0.0, Bus::World);
    }

    let open = panel.open || guide.open || game.as_ref().is_some_and(|g| g.paused());
    let (mut heat, mut slow, mut dull, mut heart) = (0.0f32, 1.0f32, 0.0f32, 0.0f32);
    let mut song: Option<&'static Piece> = Some(&score::TITLE);
    if let Some(g) = game.as_ref() {
        let b = &g.body;
        let me = b.at;
        // Who is about, and what they are doing with themselves.
        if !open {
            for f in &g.foes {
                let far = f.at.distance(me);
                if far > 22.0 || !f.alive() {
                    continue;
                }
                let under = matches!(f.state, State::Under { .. });
                let known = f.awake() && !f.stone && f.kind != Kind::Straw;
                heat = heat.max(if known && (far < 8.5 || matches!(f.state, State::Wind { .. } | State::Feat { .. })) { 2.0 } else if known { 1.1 } else if far < 9.0 && !f.hidden { 0.75 } else { 0.0 });
                if f.hidden || f.stone || under || f.kind == Kind::Straw {
                    continue;
                }
                let first = 1.0 + e.dice.unit() * 7.0;
                let (mut gone, mut next) = *e.feet.entry(f.id).or_insert((0.0, first));
                gone += f.pace.length() * dt;
                next -= dt;
                if gone > 0.62 * f.tall().max(0.9) {
                    gone = 0.0;
                    let h = from_here(&eye, Some(floor), f.at);
                    let heavy = if f.kind.is_lord() || f.tall() > 2.5 { 1.0 } else { 0.5 };
                    e.foe(f, Act::Step, &h, heavy, 0.0);
                }
                if next <= 0.0 {
                    let h = from_here(&eye, Some(floor), f.at);
                    e.foe(f, Act::Lurk, &h, if known { 0.55 } else { 0.8 }, 0.0);
                    if far > 3.0 {
                        read("SOMETHING BREATHES", &h);
                    }
                    next = if known { 3.0 } else { 4.5 } + e.dice.unit() * 6.0;
                }
                e.feet.insert(f.id, (gone, next));
            }
            e.feet.retain(|id, _| g.foes.iter().any(|f| f.id == *id));

            // And who is not.
            e.far -= dt * if heat > 1.5 { 0.2 } else { 1.0 };
            if e.far <= 0.0 {
                e.far = 9.0 + e.dice.unit() * if town { 24.0 } else { 17.0 };
                let what = about[(e.dice.unit() * 0.999 * about.len() as f32) as usize];
                let close = matches!(what, Far::Gasp | Far::Whisper | Far::Behind);
                let fright = o.n(Set::Fright);
                if !close || fright == 2 || fright == 1 && what != Far::Gasp && e.dice.unit() < 0.5 {
                    let pan = if e.dice.unit() < 0.5 { -1.0 } else { 1.0 } * e.dice.range(0.35, 0.95);
                    let h = Heard { gain: e.dice.range(0.35, 0.75), pan, low: if close { 9000.0 } else { 3500.0 }, wet: if close { 0.25 } else { 0.95 } };
                    e.play(Cue::Far(what), &h, 0.8, 1.0, 0.0, Bus::World);
                    read(match what {
                        Far::Whisper => "WHISPERING",
                        Far::Sob => "SOMEONE CRYING",
                        Far::Hum => "A CHILD, HUMMING",
                        Far::Knock => "KNOCKING",
                        Far::Bell => "A BELL, FAR OFF",
                        Far::Behind => "FOOTSTEPS",
                        Far::Gasp => "A BREATH",
                        Far::Chant => "SINGING",
                        Far::Howl | Far::Dog => "AN ANIMAL",
                        _ => "SOMETHING, FAR OFF",
                    }, &h);
                }
            }
        }
        let life = b.life / b.max_life.max(1.0);
        if life < 0.35 && g.dying.is_none() {
            let k = 1.0 - life / 0.35;
            heart = 0.35 + 0.6 * k;
            dull = 0.10 + 0.40 * k;
        }
        if g.crawl > 0.0 {
            (slow, dull) = (0.5, dull.max(0.45));
        }
        if g.dying.is_some() || g.down.is_some() {
            (slow, dull, heart) = (0.6, 0.85, 0.9);
        }
        if open {
            dull = dull.max(0.35);
        }
        let lord = g.lord.and_then(|id| g.foes.iter().find(|f| f.id == id && f.alive()));
        song = Some(if g.dying.is_some() {
            &score::FALLEN
        } else if let Some(f) = lord {
            heat = f.part.min(2) as f32;
            if let State::Show { act: crate::sim::foe::Act::Entrance, t, long } = f.state {
                // Only the bottom of it, and your own heart, until it has finished with you.
                if t < long - crate::data::lords::SHOUT {
                    (heat, heart) = (0.0, heart.max(0.75));
                } else {
                    heat = 2.0;
                }
            }
            anthem(f.kind)
        } else if e.over {
            &score::SUNG
        } else if town {
            if g.save.deepest >= 12 && g.save.ending.is_none() { &score::HOME_LATE } else if !g.alone() { &score::TOGETHER } else { &score::HOME }
        } else if g.in_camp() {
            if g.alone() { &score::HOME_LATE } else { &score::TOGETHER }
        } else {
            match g.strange() {
                Some(crate::sim::omen::Strange::Bearers | crate::sim::omen::Strange::Thief | crate::sim::omen::Strange::Feud | crate::sim::omen::Strange::Kneel | crate::sim::omen::Strange::Beside) | None => {
                    // The last wave of a vigil is the worst of it.
                    let last = g.vigil.as_ref().is_some_and(|v| v.watch.waves > 1 && v.watch.wave == v.watch.waves && !v.watch.clear);
                    if last || g.foes.iter().any(|f| f.great && f.alive() && f.awake() && f.at.distance(me) < 16.0) {
                        &score::NAMED
                    } else if crate::data::regions::nth(floor.number) % 3 == 1 {
                        DEEPER[floor.region]
                    } else {
                        FLOORS[floor.region]
                    }
                }
                Some(_) => &score::HUNTED,
            }
        });
        // From the moment it is over until the next time down.
        e.over = town && g.save.ending.is_some() && (e.over || heart == 0.0 && g.pages.iter().any(|p| matches!(p.page, crate::sim::menu::Page::Credits)));
    }
    if let Some(text) = said.take() {
        later.push(Fx::Note(text));
    }
    let key = song.map(|p| std::ptr::from_ref(p) as usize);
    if key != e.song {
        e.song = key;
        let seed = (e.dice.unit() * 1e6) as u32;
        e.tell(Command::Music(song, seed));
    }
    e.tell(Command::Intensity(heat));
    e.tell(Command::World { speed: slow, muffled: dull });
    let beat = 1.0 + (heart - 0.35).max(0.0) * 0.6;
    for (slot, bed, gain, rate) in [(0, bed, if open { 0.12 } else if town { 0.30 } else { 0.34 }, 1.0), (1, Bed::Heart, heart, beat)] {
        let sample = e.shelf.take(Cue::Bed(bed), 0);
        e.tell(Command::Loop { slot, sample, gain, pan: 0.0, rate });
    }
}
