//! What is seen, heard and pressed. The rules run at their own even pace, sixty steps to the second,
//! whatever the screen does; everything here only watches them and draws.

mod actors;
mod ahead;
mod bot;
mod glide;
mod chart;
pub mod cover;
mod dev;
mod easel;
mod cuts;
mod dread;
mod encounters;
mod film;
mod finds;
mod fx;
mod fists;
pub mod gauge;
mod grid;
mod guide;
mod hands;
mod hud;
mod icons;
mod growths;
mod lifts;
pub mod options;
mod opened;
mod outline;
mod tv;
mod pages;
mod pastimes;
mod poses;
mod props;
mod quick;
mod ride;
mod riders;
#[cfg(test)]
mod rides_tests;
pub mod saves;
mod scene;
mod shapes;
mod sheet;
mod signs;
mod sky;
mod smithy;
#[cfg(feature = "audio")]
mod sound;
mod touch;
mod treads;
mod turntable;
mod ui;
mod vehicles;
mod wall;
mod wrecks;

use crate::{
    net::{Door, Knock, Near, Visit},
    sim::{Game, body::{Input, Life, flat}, game::{Ask, News, STEP, WorldSave}},
};
use bevy::{
    input::keyboard::{Key, KeyboardInput},
    light::{DirectionalLightShadowMap, PointLightShadowMap},
    prelude::*,
    render::view::ColorGrading,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use options::{Do, Options, Set};
use oz_engine::{clipboard, cost::timed, eye::WorldEye, pace::Worth, present::{Picture, PresentPlugin}, start::{EnginePlugin, present_mode, window_mode}};
use oz_input::hands::{Bind, Devices, Direction, GatherInput, InputPlugin, LookStick, Rumble, nav::Repeat, shape};
use oz_net::rendezvous::Boards;
use pages::{Desk, Front, Open, Wants};
use saves::{Kept, LIVES};
use sky::Eye;
use std::f32::consts::{PI, TAU};
use ui::{Heard, Said, Ui};

/// Seconds between one writing down of everything and the next.
/// What plain sights leave of the view: with those one turns as fast as the setting says.
const PLAIN_SIGHTS: f32 = 0.80;
const KEEPS_EVERY: f32 = 60.0;
/// And after something was given away.
const GIVEN_WAITS: f32 = 2.0;
/// A slow machine is played slowly, not in leaps: so many steps in one picture at most.
const MOST_STEPS: f32 = 6.0;
/// Seconds after the window comes back in which a click is only that.
const COMES_BACK: f32 = 0.25;
/// A button pressed again within so many seconds brings the wheel of all it can do.
const PRESSED_TWICE: f32 = 0.35;
/// Seconds in which the second press has to come from somebody who gives up.
const GIVES_UP: f32 = 2.5;
/// Seconds the button is held to get out of what drives, and metres a second from which it drives: the same button loads.
pub(super) const GETS_OUT: f32 = 0.55;
const DRIVES_FROM: f32 = 2.0;

/// Whether somebody sits in something that is on its way: a press alone does not throw them out of it.
pub(super) fn is_under_way(game: &Game) -> bool {
    game.hero.seat.is_some_and(|(id, _)| game.cars.iter().any(|c| c.id == id && c.vel.length() > DRIVES_FROM))
}
/// What the button that gets out does in this picture: how long it has been held, and whether they get out. What is held when it
/// begins to drive, or was held to get in, does not count.
pub(super) fn gets_out(held_for: Option<f32>, under_way: bool, hit: bool, down: bool, dt: f32) -> (Option<f32>, bool) {
    if !under_way { return (None, hit) }
    match held_for {
        _ if !down => (None, false),
        None => (hit.then_some(0.0), false),
        Some(t) if t < GETS_OUT && t + dt >= GETS_OUT => (Some(t + dt), true),
        Some(t) => (Some(t + dt), false),
    }
}
/// Nobody gets out of a car that goes faster (m/s).
pub(crate) const GETS_OUT_BELOW: f32 = 2.0;
/// How far a wheel is turned by a pixel of the mouse.
const POINTS: f32 = 0.012;
/// The world behind the title.
const TITLE_SEED: u64 = 1;
/// Pixels a page has to have, across and down, to hold what is on it.
const PAGE: (u32, u32) = (600, 330);

/// Pixels across that have to be left when what is written is made larger, so that nothing meets.
const LEAST_WIDE: u32 = 400;

/// What is being played, or what is behind the title.
#[derive(Resource)]
pub struct Play {
    pub game: Option<Game>,
    /// The lamps of cars, this frame.
    pub beams: Vec<scene::Beam>,
    /// Whoever plays sees what they sit in from outside.
    pub outside: bool,
    /// Seconds for which whoever just sat down behind a wheel still turns to the road.
    turns_in: f32,
    /// Somebody is in it. If not, it is only looked at.
    pub on: bool,
    slot: usize,
    door: Option<Door>,
    visit: Option<Visit>,
    near: Near,
    /// Where was last knocked, to go back there by oneself when the line fails.
    last_to: Option<String>,
    owed: f32,
    /// Steps taken this frame, and how far the next one is along.
    pub steps: u32,
    pub between: f32,
    /// Everybody's limbs, as they are drawn: the next step's shots go by them.
    pub limbs: crate::sim::shown::Shown,
    /// The cars, as they are drawn.
    pub rolling: glide::Rolling,
    /// What happened this frame.
    pub news: Vec<News>,
    /// What the pages want heard.
    pub heard: Vec<Heard>,
    /// Which way one looks: ahead of the rules, so that it answers at once.
    pub look: Vec2,
    ask: Input,
    pub shines: Vec<scene::Shine>,
    pub grey: f32,
    /// Which night it is or will be, and how much of it is there.
    pub omen: (crate::data::nights::Night, f32),
    pub night_eyes: f32,
    /// How bright the lamp on one's head is: less when what it falls on is near, as an eye would have it.
    pub head_lamp: f32,
    pub desk: Desk,
    pub open: Option<Open>,
    /// Which of the works is about to be put up, and how it is turned.
    pub build: Option<(usize, u8)>,
    /// It would stand where it is shown.
    pub stands: bool,
    pub shout: Option<Vec2>,
    /// The wheel of weapons or things, while one chooses.
    pub quick: Option<quick::Quick>,
    /// The wheel is turned over: gestures instead of words.
    pub gestures: bool,
    /// Seconds for which the button to get out of something that drives has been held.
    pub gets_out: Option<f32>,
    /// Seconds in which another press gives up.
    pub gives_up: f32,
    /// What is looked at in this picture, and what the buttons would do to it.
    pub prompt: Option<crate::sim::deeds::Prompt>,
    /// How far a gun is up to the eye as it is drawn, and how far into a run the hands are.
    pub aims: f32,
    pub runs: f32,
    /// How far the last shots opened the cross in the middle.
    pub opens: f32,
    pub taught: bool,
    /// How dark the screen is, coming in and going out.
    pub black: f32,
    /// The land round one's eyes is there to be seen (see [`scene::build`]), and seconds it was waited for.
    pub land: bool,
    pub waited: f32,
    quit: bool,
    /// Seconds since the black came over whoever plays.
    swallowed: f32,
    kept: f32,
    /// What writes it down.
    writer: saves::Writer,
    pub still: bool,
    /// How it is shown while somebody films it.
    film: film::View,
    /// The films of the story: the one that is on, and the one that waits.
    pub reel: cuts::Reel,
    /// Somebody who plays the whole of it by themselves (`COLDSTART_BOT=story`).
    player: Option<Box<crate::player::Player>>,
    /// Who looks whether the laws of the world hold (`COLDSTART_LAWS=1`): what is broken stands in the log.
    watch: Option<Box<crate::laws::Watch>>,
    /// Seconds left in which everything goes slowly, and how slowly.
    slow: (f32, f32),
    /// Knocks the eye still feels: how far it is leant over, and how far it is drawn in.
    leant: f32,
    drawn: f32,
}

/// The seconds a great moment lasts, and what is left of the pace of things while it does.
const GREAT_MOMENT: (f32, f32) = (0.34, 0.22);
const GOOD_MOMENT: (f32, f32) = (0.10, 0.35);
/// Metres from which something that comes apart is felt.
const FELT_FROM: f32 = 14.0;

/// A world nobody has seen, or for testing the one that `COLDSTART_SEED` says.
pub(crate) fn fresh_seed() -> u64 {
    if let Some(seed) = std::env::var("COLDSTART_SEED").ok().and_then(|s| s.parse().ok()) { return seed }
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |t| t.as_nanos() as u64)
}
pub(crate) fn new_kept(life: &Life) -> Kept {
    Kept { life: life.clone(), world: WorldSave { seed: fresh_seed(), ..WorldSave::default() } }
}
fn read_all() -> Vec<Option<Kept>> {
    let dir = options::home();
    (0..LIVES).map(|n| saves::read(&dir, n)).collect()
}

impl Play {
    fn new() -> Self {
        Self {
            reel: cuts::Reel::default(),
            game: None, on: false, slot: 0, door: None, visit: None, near: Near::default(), last_to: None, owed: 0.0, steps: 0, between: 0.0, limbs: crate::sim::shown::Shown::new(), rolling: glide::Rolling::default(), news: Vec::new(), heard: Vec::new(), look: Vec2::ZERO, ask: Input::default(), shines: Vec::new(), beams: Vec::new(), outside: false, grey: 1.0, night_eyes: 0.0, head_lamp: 0.0,
            desk: Desk::new(read_all()), open: None, build: None, stands: false, shout: None, quick: None, gestures: false, gets_out: None, gives_up: 0.0, prompt: None, aims: 0.0, swallowed: f32::MAX / 2.0, runs: 0.0, opens: 0.0, taught: false, black: 1.0, land: false, waited: 0.0, quit: false, kept: 0.0, writer: saves::Writer::default(), still: false, film: film::View::default(), player: None, watch: None, slow: (0.0, 1.0), leant: 0.0, drawn: 0.0, turns_in: 0.0, omen: (crate::data::nights::Night::Usual, 0.0),
        }
    }
    /// Whether anything is open that the hands are needed for.
    pub fn pages_open(&self) -> bool {
        self.open.is_some() || self.desk.covers() || !self.on
    }
    /// Everything goes slowly for a moment.
    pub fn is_slow(&self) -> bool {
        self.slow.0 > 0.0 && self.alone()
    }
    fn alone(&self) -> bool {
        self.door.is_none() && self.visit.is_none()
    }
    fn say(&mut self, words: &str) {
        self.news.push(News::Toast(words.into()));
    }

    fn enter(&mut self, mut game: Game) {
        if let Some(k) = self.desk.lives.get(self.slot).and_then(Option::as_ref) { game.remember(k.world.trades.clone()); game.met |= k.world.all_met() }
        self.look = Vec2::new(game.hero.yaw, 0.0);
        self.game = Some(game);
        self.watch = std::env::var_os("COLDSTART_LAWS").map(|_| Box::default());
        (self.on, self.black, self.open, self.build, self.owed, self.ask, self.kept) = (true, 1.0, None, None, 0.0, Input::default(), 0.0);
        (self.land, self.waited) = (false, 0.0);
        self.desk.map = None;
    }

    fn begin(&mut self, slot: usize, life: Life) {
        self.slot = slot;
        let world = self.desk.lives.get(slot).and_then(Option::as_ref).map_or_else(|| WorldSave { seed: fresh_seed(), ..WorldSave::default() }, |k| k.world.clone());
        self.enter(Game::open(world, life));
        self.keep();
    }

    fn open_door(&mut self) {
        match Door::open(Some(Boards::chosen())) {
            Ok(door) => self.door = Some(door),
            Err(error) => {
                warn!("Could not open the door: {error}");
                self.say("THE DOOR WILL NOT OPEN. IS THE NETWORK THERE?");
            }
        }
    }

    fn knock(&mut self, slot: usize, life: Life, to: String) {
        self.slot = slot;
        match Visit::knock(&to, life, Boards::chosen()) {
            Ok(visit) => (self.visit, self.last_to) = (Some(visit), Some(to)),
            Err(_) => self.desk.front = Front::Shut { why: "THERE IS NO SUCH DOOR.".into() },
        }
    }

    /// Writes down whoever plays, and their world if it is theirs.
    fn keep(&mut self) {
        let Some(kept) = self.what_to_keep() else { return };
        // Whatever is still being written is older than this.
        let _ = self.writer.rest();
        if let Err(error) = saves::write(&options::home(), self.slot, &kept) { self.not_saved(&error) }
        if let Some(l) = self.desk.lives.get_mut(self.slot) { *l = Some(kept) }
    }

    /// The same while one plays on: another thread does the writing.
    fn keep_on(&mut self) {
        let _part = oz_core::cost::part("  written down");
        if let Some(kept) = self.what_to_keep() { self.writer.give(options::home(), self.slot, kept) }
    }

    fn not_saved(&mut self, error: &std::io::Error) {
        warn!("Could not save: {error}");
        self.say("NOTHING CAN BE SAVED. IS THE DISK FULL?");
    }

    /// All there is to write down of this life, and of the world if it is one's own.
    fn what_to_keep(&mut self) -> Option<Kept> {
        self.kept = 0.0;
        let (Some(game), true) = (&self.game, self.on) else { return None };
        let life = game.life_to_keep();
        let world = if game.keeps { game.save() } else { self.desk.lives.get(self.slot).and_then(Option::as_ref).map_or_else(|| new_kept(&life).world, |k| k.world.clone()) };
        let world = WorldSave { trades: game.dealt(), met: WorldSave::halves(game.met).0, met_more: WorldSave::halves(game.met).1, ..world };
        Some(Kept { life, world })
    }

    /// Back to the title, however it came to that.
    fn go_home(&mut self) {
        if !self.on { self.visit = None; return }
        self.keep();
        if let (Some(door), Some(game)) = (&mut self.door, &mut self.game) { door.shut(game) }
        if let (Some(visit), Some(game)) = (&mut self.visit, &mut self.game) { game.ask(Ask::Bye); visit.step(game, &Input::default()); visit.flush() }
        (self.game, self.door, self.visit, self.open, self.build, self.on) = (None, None, None, None, None, false);
        (self.desk.settings, self.desk.guide, self.desk.front, self.desk.last, self.black) = (false, false, Front::Title, self.slot, 1.0);
    }

    /// Hears what friends said since the last frame.
    fn listen(&mut self) {
        if let (Some(door), Some(game)) = (&mut self.door, &mut self.game) { door.poll(game) }
        let Some(visit) = &mut self.visit else {
            if !self.on && matches!(self.desk.front, Front::Join { .. }) { self.near.poll() }
            return;
        };
        let (knock, new) = visit.poll();
        let lost = visit.is_lost();
        if let Some(game) = new { self.enter(game) }
        match knock {
            Knock::Waiting(word) => if !self.desk.word.starts_with("THE LINE") && !self.desk.word.starts_with("COPIED") { self.desk.word = word.into() },
            Knock::In => {}
            Knock::Shut(why) => {
                let (was_in, slot, to) = (self.on, self.slot, self.last_to.clone());
                if was_in { self.go_home() }
                self.visit = None;
                self.desk.front = Front::Shut { why };
                // Nobody meant that. Back in, without having to ask.
                if lost && was_in && let (Some(to), Some(k)) = (to, self.desk.lives.get(slot).and_then(Option::as_ref)) {
                    let life = k.life.clone();
                    self.knock(slot, life, to);
                    if self.visit.is_some() { (self.desk.front, self.desk.word) = (Front::Knocking { slot }, "THE LINE WENT DEAD. GOING BACK IN...".into()) }
                }
            }
        }
    }

    fn does(&mut self, wants: Wants) {
        match wants {
            Wants::Begin { slot, life } => self.begin(slot, *life),
            Wants::Knock { slot, life, to } => self.knock(slot, *life, to),
            Wants::Leave => self.visit = None,
            Wants::Home => self.go_home(),
            Wants::Quit => { self.go_home(); self.quit = true }
            Wants::OpenDoor => self.open_door(),
            Wants::ShutDoor => { if let (Some(door), Some(game)) = (&mut self.door, &mut self.game) { door.shut(game) } self.door = None }
            Wants::SendHome(id) => if let (Some(door), Some(game)) = (&mut self.door, &mut self.game) { door.send_home(game, id) },
            Wants::CopyCode | Wants::CopyInvite => {
                let text = self.door.as_ref().and_then(|d| if matches!(wants, Wants::CopyCode) { d.code() } else { d.invite() });
                self.say(if text.is_some_and(|t| clipboard::copy(&t)) { "COPIED. SEND IT TO THEM." } else { "THERE IS NOWHERE TO COPY IT TO" });
            }
            Wants::PasteReply => {
                let took = clipboard::paste().is_some_and(|t| self.door.as_mut().is_some_and(|d| d.accept_reply(&t)));
                self.say(if took { "THEY CAN COME IN NOW" } else { "THAT IS NOT A REPLY" });
            }
        }
    }

    /// As many steps as are owed. What is still held stays for the next.
    fn go_on(&mut self, dt: f32) {
        let Some(game) = &mut self.game else { return };
        std::mem::swap(&mut game.shown, &mut self.limbs);
        // What they look into is open, and everybody sees that.
        use crate::sim::{car::Part, game::{Keep, Page}};
        game.hero.opens = match self.open { Some(Open::World(Page::Car(id))) => Some((id, Part::Bonnet)), Some(Open::World(Page::Chest(Keep::Boot(id)))) => Some((id, Part::Back)), _ => None }
            .or(game.work.and_then(|w| if let crate::sim::deeds::Doing::Pour(id) = w.job { Some((id, Part::Cap)) } else { None }));
        self.owed = (self.owed + if self.still { 0.0 } else { dt }).min(STEP * MOST_STEPS);
        while self.owed >= STEP {
            self.owed -= STEP;
            if let Some(hands) = self.film.hands { self.ask = hands }
            if let Some(p) = &mut self.player { self.ask = p.plays(game); self.look = Vec2::new(self.ask.yaw, self.ask.pitch) }
            (self.ask.yaw, self.ask.pitch) = (self.look.x, self.look.y);
            let was = game.my_car().map(|c| c.yaw);
            let sat = game.hero.seat;
            match (&mut self.door, &mut self.visit) {
                (Some(door), _) => door.step(game, &self.ask),
                (_, Some(visit)) => visit.step(game, &self.ask),
                _ => game.step(&self.ask),
            }
            self.steps += 1;
            if let Some(w) = &mut self.watch {
                w.looks(game, STEP);
                for b in w.broken.drain(..) { error!("A LAW IS BROKEN: {:?} at {:.1} in step {}: {}", b.law, b.at, b.step, b.what) }
            }
            if let Some(p) = &mut self.player {
                let before = p.story.len();
                p.hears(&game.news);
                for (_, words) in &p.story[before..] { info!("The player at {:.0}: {words}", game.hero.at) }
            }
            self.look += Vec2::new(-game.hero.kick.x, game.hero.kick.y);
            // Whoever sits in a car is turned with it.
            if let (Some(was), Some(c)) = (was, game.my_car()) { self.look.x += (c.yaw - was + PI).rem_euclid(TAU) - PI }
            // Sitting down one turns to the road, or to whoever sits across.
            if game.hero.seat.is_some() && sat != game.hero.seat { self.turns_in = TURNS_IN }
            self.news.append(&mut game.take_news());
            // Said once; what is held goes on.
            let a = self.ask;
            self.ask = Input { go: a.go, run: a.run, crouch: a.crouch, aim: a.aim, fire_held: a.fire_held, gas: a.gas, brake: a.brake, horn: a.horn, jump: a.jump && driving(game), ..Input::default() };
        }
        // A brake that is let go of is off.
        if self.steps > 0 { self.ask.jump = false }
        self.look.y = self.look.y.clamp(-LOOKS_UP, LOOKS_UP);
        self.between = self.owed / STEP;
        self.rolling.look(game, self.steps, self.between);
        let _part = oz_core::cost::part("  line");
        if let Some(door) = &mut self.door { door.flush() }
        if let Some(visit) = &mut self.visit { visit.flush() }
    }
}

/// From this pace on (m/s) it is a run; how quickly hands go into one, and up to the eye; and how
/// many degrees more one sees.
const RUNS_FROM: f32 = 6.0;
const RUNS_QUICK: f32 = 8.0;
const AIMS_QUICK: f32 = 15.0;
const RUNS_WIDE: f32 = 5.0;
/// How much a shot nods the head at the hip, for a kick of one, in radians; and how many degrees more one sees.
const KICK_NODS: f32 = 0.012;
const KICK_WIDE: f32 = 0.9;
const LOOKS_UP: f32 = 1.42;

pub fn run() {
    if gauge::asked() { return }
    app(false).run();
}

/// The whole of it. Without a screen nothing is drawn, and no window is opened.
fn app(unseen: bool) -> App {
    let o = Options::load();
    let mut app = App::new();
    app.add_plugins(EnginePlugin { vsync: o.on(Set::Vsync), fullscreen: o.on(Set::Full), unseen, ..EnginePlugin::new("COLD START") });
    app.configure_sets(PreUpdate, GatherInput.after(oz_shell::Deaf));
    app.add_plugins((PresentPlugin, InputPlugin));
    app.insert_resource(ClearColor(Color::BLACK)).insert_resource(o).insert_resource(Play::new());
    // All of it from the first moment, and less only where a machine shows that it cannot.
    app.insert_resource(Worth::at(2)).init_resource::<scene::Stage>().init_resource::<Eye>().init_resource::<easel::Easel>().init_resource::<tv::Sets>().init_resource::<outline::Rim>().init_resource::<actors::Cast>().init_resource::<fx::Fx>().init_resource::<hands::Feel>().init_resource::<hud::Hud>().init_resource::<Gait>().init_resource::<Paper>();
    #[cfg(feature = "audio")]
    app.add_plugins(sound::SoundPlugin);
    app.add_systems(Startup, (sky::set_up, wall::set_up, scene::set_up, scene::set_up_headlights, fx::set_up, outline::set_up).chain());
    app.add_systems(PreUpdate, (dev::drive, film::drive).after(GatherInput)).add_plugins(film::FilmPlugin);
    app.add_systems(Update, (
        (scene::age, weigh, look, timed("step", step), timed("stand", stand), happened).chain(),
        (timed("land", scene::build), timed("mark", outline::mark), tv::tune, timed("act", actors::act), cuts::show, timed("ghost", ghost), timed("hands", hands::take_up), turntable::turn, timed("fx", fx::draw), timed("fx", fx::scatter), film_lamps, timed("hang", easel::hang)).chain(),
        (timed("sky", sky::see), sky::rest, wall::stands, timed("shine", scene::shine), scene::headlights, bright).chain(), timed("paper", paper), (timed("lod", oz_engine::lod::make), timed("lod", oz_engine::lod::choose), timed("give", oz_engine::lod::give)).chain(), (window, leave).chain(),
    ).chain());
    // What the engine does by itself, after all of that.
    app.add_systems(PostUpdate, began.before(bevy::transform::TransformSystems::Propagate)).add_systems(Last, ended);
    app
}

/// Milliseconds at which the engine's own part of a picture began.
#[derive(Resource, Default)]
struct Began(f64);
fn began(mut commands: Commands) {
    if oz_core::cost::is_watched() { commands.insert_resource(Began(oz_core::cost::thread_ms())) }
}
fn ended(began: Option<Res<Began>>) {
    if let Some(b) = began.filter(|_| oz_core::cost::is_watched()) { oz_core::cost::add("the engine", oz_core::cost::thread_ms() - b.0) }
}

/// How much slower a stick is over somebody, with all the help there is.
const SLOWS_OVER: f32 = 0.45;
/// Seconds after which the eyes of whoever drives go back to the road, and how far down that is.
const LOOKS_ROUND: f32 = 1.1;
const LOOKS_DOWN: f32 = -0.09;
/// Seconds it takes to turn to the road after getting in, and how quick that is.
const TURNS_IN: f32 = 0.7;
const TURNS_QUICK: f32 = 7.0;
/// Radians of a mouse's count at a speed of 1.
const MOUSE: f32 = 0.0044;

fn look(time: Res<Time>, d: Res<Devices>, o: Res<Options>, mut play: ResMut<Play>, mut stick: Local<LookStick>, mut quiet: Local<f32>) {
    let dt = time.delta_secs().min(0.05);
    let play = &mut *play;
    if play.pages_open() || play.shout.is_some() || play.quick.is_some() || play.black > 0.7 { return }
    let Some(game) = &play.game else { return };
    let aim = game.hero.arms.aim;
    // The nearer a sight brings things, the slower one turns, so that a hand's width stays one.
    let near = game.hero.gun().map_or(1.0, |(g, _)| (g.narrows() / PLAIN_SIGHTS).min(1.0));
    let slow = 1.0 + (o.part(Set::AimSpeed) * near - 1.0) * aim;
    stick.deadzone = o.part(Set::Dead);
    let up = if o.on(Set::Invert) { 1.0 } else { -1.0 };
    let mouse = d.mouse * MOUSE * o.part(Set::Mouse);
    // Over somebody one aims at, a stick is slower. It never turns by itself, and a mouse is left alone.
    let mut drag = 1.0;
    let help = o.part(Set::Help);
    let gun = matches!(game.hero.life.hand, crate::sim::body::Hand::Gun(_));
    let over = if d.is_pad() && help > 0.0 && gun { game.helped_aim() } else { None };
    if let Some((_, yaw, pitch)) = over {
        let off = Vec2::new((yaw - play.look.x + PI).rem_euclid(TAU) - PI, pitch - play.look.y);
        drag = 1.0 - SLOWS_OVER * help * (1.0 - off.length() / 0.11).clamp(0.0, 1.0);
    }
    let push = stick.turn(d.right, 2.0 * drag, dt) * Vec2::new(o.part(Set::StickX), o.part(Set::StickY));
    let by = (mouse + push) * slow;
    play.look += Vec2::new(-by.x, by.y * up);
    // What is pulled down by hand does not come back by itself as well.
    let pulled = -by.y * up;
    // Behind a wheel one looks where one goes, unless one means to look elsewhere.
    *quiet = if by.length() > 0.0008 { 0.0 } else { *quiet + dt };
    if let Some(c) = game.my_car().filter(|c| driving(game) && *quiet > LOOKS_ROUND && c.pace() > 3.0) {
        let off = Vec2::new(crate::sim::foe::turn(play.look.x, c.yaw + game.hero.seat.map_or(0.0, |s| c.kind.place(s.1).faces)), LOOKS_DOWN - play.look.y);
        play.look += off * (1.0 - (-dt * 2.6 * ((*quiet - LOOKS_ROUND) * 1.5).min(1.0)).exp());
    }
    play.turns_in = if by.length() > 0.0008 { 0.0 } else { (play.turns_in - dt).max(0.0) };
    if play.turns_in > 0.0 && let Some(c) = game.my_car() {
        let off = Vec2::new(crate::sim::foe::turn(play.look.x, c.yaw + game.hero.seat.map_or(0.0, |s| c.kind.place(s.1).faces)), LOOKS_DOWN - play.look.y);
        play.look += off * (1.0 - (-dt * TURNS_QUICK).exp());
    }
    play.look.y = play.look.y.clamp(-LOOKS_UP, LOOKS_UP);
    if let Some(g) = &mut play.game { g.hero.arms.climb.pulled(pulled) }
}

#[derive(Default)]
struct Flick {
    run: bool,
    crouch: bool,
    aim: bool,
    even: Even,
    front: bool,
    back: f32,
    /// How long the button that points things out has been held.
    /// Seconds in which another press on it brings the wheel of what can be shouted.
    ping: f32,
    /// The button for weapons or things that is down, and for how many seconds: not yet a tap, nor held.
    pressed: Option<(Do, f32)>,
    /// A page was open a frame ago: what is still held then was meant for it.
    page: bool,
}

/// How much longer or shorter than the others, as a share of them, a picture was that something held up, and by how many
/// seconds the clock may be wrong between two that nothing did.
const HELD_UP: f32 = 0.4;
const CLOCK_ERRS: f32 = 0.0025;
/// Evens out the clock. A screen shows pictures at an even pace, but the time between two of them is
/// measured a little long or a little short; walking by it would shiver.
#[derive(Default)]
struct Even { mean: f32, owed: f32 }
impl Even {
    fn tick(&mut self, dt: f32) -> f32 {
        self.mean = if self.mean == 0.0 { dt } else { self.mean + (dt - self.mean) * 0.06 };
        // Something held the picture up: that is real, and is not spread about.
        // (On a quick screen the clock's own error is a large part of a picture, and still only an error.)
        if (dt - self.mean).abs() > (self.mean * HELD_UP).max(CLOCK_ERRS.min(self.mean * 0.9)) { return (dt + std::mem::take(&mut self.owed)).max(0.0) }
        self.owed += dt - self.mean;
        let back = self.owed * 0.08;
        self.owed -= back;
        self.mean + back
    }
}

/// Whether the button that uses things reloads just now, whatever is near. A pad has no button left for
/// reloading: with the sights up, and something to put into the gun, it is this one.
fn use_loads(d: &Devices, o: &Options, game: &Game) -> bool {
    let h = &game.hero;
    d.is_pad() && o.binds.get(Do::Reload, oz_input::hands::map::Slot::Pad).is_none() && h.down.is_none() && (o.binds.down(d, Do::Aim) || h.arms.aims)
        && h.gun().is_some_and(|(g, _)| h.loaded() < g.stats.mag && h.life.bag.has(g.ammo) > 0)
}

/// What the buttons say to the body.
fn to_body(d: &Devices, o: &Options, game: &Game) -> Input {
    let b = &o.binds;
    let hit = |a| b.hit(d, a);
    let held = |a| b.down(d, a);
    let axis = |plus, minus| f32::from(u8::from(held(plus))) - f32::from(u8::from(held(minus)));
    let keys = Vec2::new(axis(Do::East, Do::West), axis(Do::North, Do::South));
    let stick = shape(d.left, o.part(Set::Dead));
    let go = if stick.length() > keys.length() { stick } else { keys.clamp_length_max(1.0) };
    if game.task.is_some() {
        // Any of these stops the needle.
        let tap = hit(Do::Use) || hit(Do::Fire) || hit(Do::Jump);
        return Input { tap, go: if go.length() > 0.7 { go } else { Vec2::ZERO }, dodge: hit(Do::Dodge) || hit(Do::Pause), ..Input::default() };
    }
    if game.fiddle.is_some() {
        // The stick, the cross, the arrows and the wheel all turn it.
        let one = |way: GamepadButton, key: KeyCode| f32::from(u8::from(d.down(Bind::Pad(way)) || d.down(Bind::Key(key))));
        let cross = Vec2::new(one(GamepadButton::DPadRight, KeyCode::ArrowRight) - one(GamepadButton::DPadLeft, KeyCode::ArrowLeft), one(GamepadButton::DPadUp, KeyCode::ArrowUp) - one(GamepadButton::DPadDown, KeyCode::ArrowDown));
        let go = if cross != Vec2::ZERO { cross } else if d.scroll != 0.0 { Vec2::new(0.0, d.scroll.signum()) } else { go };
        return Input { tap: hit(Do::Use) || hit(Do::Fire) || hit(Do::Jump), go, dodge: hit(Do::Dodge) || hit(Do::Pause) || hit(Do::Aim), ..Input::default() };
    }
    let driving = game.hero.seat.is_some_and(|s| s.1 == 0);
    if driving {
        let gas = d.triggers[1].max(keys.y).clamp(0.0, 1.0);
        let brake = d.triggers[0].max(-keys.y).clamp(0.0, 1.0);
        return Input { go: Vec2::new(go.x, 0.0), gas, brake, horn: held(Do::Melee), jump: held(Do::Jump), tap: hit(Do::Use), other: hit(Do::Other), lamp: hit(Do::Lamp), ..Input::default() };
    }
    let loads = use_loads(d, o, game);
    let free = d.is_pad() && hit(Do::Use) && (loads || game.prompt().is_none());
    Input {
        go, run: held(Do::Run), crouch: held(Do::Crouch), jump: hit(Do::Jump), dodge: hit(Do::Dodge), fire: hit(Do::Fire), fire_held: held(Do::Fire), aim: held(Do::Aim), melee: hit(Do::Melee), reload: hit(Do::Reload) || free,
        swap: i8::from(hit(Do::Swap)) - (d.scroll.clamp(-1.0, 1.0) as i8), slot: if hit(Do::First) { Some(0) } else if hit(Do::Second) { Some(1) } else if hit(Do::Blade) { Some(2) } else { None },
        throw: hit(Do::Throw), item: i8::from(hit(Do::ItemNext)), tap: hit(Do::Use) && !loads, other: hit(Do::Other), lamp: hit(Do::Lamp), ..Input::default()
    }
}

/// Where a wheel is pointed at: the right stick, the mouse, and what it was before when neither moves.
fn points(d: &Devices, at: Vec2) -> Vec2 {
    if d.right.length() > 0.4 { d.right.clamp_length_max(1.0) } else { (at + Vec2::new(d.mouse.x, -d.mouse.y) * POINTS).clamp_length_max(1.0) }
}
/// While one chooses from a wheel, the legs go on and the hands wait.
fn only_walks(i: Input) -> Input {
    Input { go: i.go, run: i.run, crouch: i.crouch, ..Input::default() }
}

/// Presses are kept until a step has taken them.
fn then(a: Input, b: Input) -> Input {
    Input {
        jump: a.jump && a.gas == 0.0 && b.gas == 0.0 || b.jump, dodge: a.dodge || b.dodge, fire: a.fire || b.fire, melee: a.melee || b.melee, reload: a.reload || b.reload, swap: if b.swap != 0 { b.swap } else { a.swap }, slot: b.slot.or(a.slot), throw: a.throw || b.throw, item: if b.item != 0 { b.item } else { a.item },
        tap: a.tap || b.tap, other: a.other || b.other, lamp: a.lamp || b.lamp, ping: a.ping || b.ping, ..b
    }
}

#[allow(clippy::too_many_arguments)]
fn step(time: Res<Time>, d: Res<Devices>, mut o: ResMut<Options>, windows: Query<&Window, With<PrimaryWindow>>, mut play: ResMut<Play>, mut flick: Local<Flick>) {
    let play = &mut *play;
    let flick = &mut *flick;
    let dt = flick.even.tick(time.delta_secs().min(0.1));
    play.news.clear();
    play.steps = 0;
    // The first one sees of a place is all of it: the dark stays until the land is there.
    if play.game.is_some() && !play.land && play.black > 0.9 && play.waited < WAITS_AT_MOST {
        (play.waited, play.black) = (play.waited + dt, DARK_AFTER);
    } else {
        play.black = (play.black - dt * 1.4).max(0.0);
    }
    let front = windows.single().is_ok_and(|w| w.focused);
    let went = flick.front && !front;
    flick.back = if front && !flick.front { 0.0 } else { flick.back + dt };
    flick.front = front;
    { let _part = oz_core::cost::part("  line"); play.listen() }
    if !play.on {
        if play.game.is_none() {
            // Something to look at behind the title.
            let mut g = Game::open(WorldSave { seed: TITLE_SEED, clock: 300.0, chapter: 99, ..WorldSave::default() }, Life::new("NOBODY"));
            g.news.clear();
            play.game = Some(g);
        }
        return;
    }
    let watches = cuts::go_on(play, &o, &d, dt);
    let hit = |a| o.binds.hit(&d, a);
    let mut new = Input::default();
    if watches {
        flick.page = true;
        (flick.ping, play.shout, play.quick, flick.pressed, play.build) = (0.0, None, None, None, None);
        if went { play.open = Some(Open::Pause) }
    } else if play.pages_open() {
        flick.page = true;
        (flick.ping, play.shout, play.quick, flick.pressed) = (0.0, None, None, None);
    } else if let Some(game) = &mut play.game {
        new = to_body(&d, &o, game);
        // The button that shut a page is not also a blow.
        if flick.page { flick.page = d.anything_down() && (new.fire_held || new.aim); if flick.page { new = Input { go: new.go, ..Input::default() } } }
        if flick.back < COMES_BACK { (new.fire, new.fire_held, new.aim) = (false, false, false) }
        if o.once(Set::RunHolds, d.is_pad()) { flick.run = (flick.run != hit(Do::Run)) && new.go.length() > 0.3 && !hit(Do::Crouch); new.run = flick.run }
        if o.once(Set::CrouchHolds, d.is_pad()) { flick.crouch = (flick.crouch != hit(Do::Crouch)) && !new.run && !new.jump; new.crouch = flick.crouch }
        if o.once(Set::AimHolds, d.is_pad()) { flick.aim = (flick.aim != hit(Do::Aim)) && !hit(Do::Run); new.aim = flick.aim }
        game.hero.needles = o.on(Set::Steady);
        game.hero.mercy = [0.45, 0.72, 1.0, 1.4][o.n(Set::Hard).clamp(0, 3) as usize];
        if game.hero.seat.is_some() && hit(Do::Crouch) { let to = 1 - o.n(Set::Seat); o.set(Set::Seat, to); o.save() }
        let hit = |a| o.binds.hit(&d, a);
        // What says yes to a wheel, and what shuts it.
        let yes = hit(Do::Use) || hit(Do::Fire) || hit(Do::Jump);
        let no = hit(Do::Dodge) || hit(Do::Pause);
        // Pressed, it points at something; pressed twice, there is all that can be said.
        flick.ping -= dt;
        if let Some(at) = play.shout {
            let was = hud::picked(at);
            let at = points(&d, at);
            play.shout = Some(at);
            if hud::picked(at) != was { play.heard.push(Heard::Move) }
            if hit(Do::Swap) { play.gestures = !play.gestures; play.heard.push(Heard::Move) }
            if yes && let Some(n) = hud::picked(at) {
                if play.gestures { game.emote(n) } else { game.ask(Ask::Say { words: n }) }
                play.shout = None;
            } else if yes || no || hit(Do::Ping) || hit(Do::Shout) || game.hero.down.is_none() && game.task.is_some() { play.shout = None; play.heard.push(Heard::Back) }
            new = only_walks(new);
            flick.page = true;
        } else if hit(Do::Shout) || hit(Do::Ping) && flick.ping > 0.0 {
            (play.shout, flick.ping) = (Some(Vec2::ZERO), 0.0);
            play.heard.push(Heard::Accept);
        } else if hit(Do::Ping) { (new.ping, flick.ping) = (true, PRESSED_TWICE) }
        // Tapped, the next one; held, the wheel of all of them.
        let able = game.hero.down.is_none() && game.task.is_none() && game.fiddle.is_none() && play.build.is_none() && play.shout.is_none() && !(game.hero.seat.is_some_and(|s| s.1 == 0));
        if !able { (flick.pressed, play.quick) = (None, None) }
        else if let Some(q) = &mut play.quick {
            let was = q.on();
            q.at = points(&d, q.at);
            let waits = q.stick(shape(d.left, o.part(Set::Dead)));
            let by = -(d.scroll.clamp(-1.0, 1.0) as i32);
            if by != 0 { q.turn(by) }
            if hit(Do::Throw) { let did = q.drop(game); play.heard.push(if did { Heard::Accept } else { Heard::Deny }) }
            if q.on() != was { play.heard.push(Heard::Move) }
            // Letting go takes what was pointed at.
            let done = yes || !o.binds.down(&d, q.by) && !play.still;
            new = only_walks(new);
            if waits && d.is_pad() { new.go = Vec2::ZERO }
            flick.page = true;
            play.slow = (quick::PACE.0, quick::PACE.1);
            if done || no { if done && !no { q.take(game); } play.heard.push(if no { Heard::Back } else { Heard::Accept }); play.quick = None }
        } else {
            if let Some(b) = [Do::Swap, Do::ItemNext].into_iter().find(|b| hit(*b)) {
                flick.pressed = Some((b, 0.0));
                // What it does shows once it is let go of; the wheel of the mouse goes on by itself.
                if b == Do::Swap { new.swap -= 1 } else { new.item = 0 }
            }
            if let Some((b, t)) = &mut flick.pressed {
                let b = *b;
                *t += dt;
                match quick::press(o.binds.down(&d, b), *t) {
                    quick::Press::Waits => {}
                    quick::Press::Tapped => { if b == Do::Swap { new.swap = 1 } else { new.item = 1 } flick.pressed = None }
                    quick::Press::Held => {
                        let mut q = quick::Quick::new(game, b, (game.hero.life.hand, game.hero.life.item));
                        q.starts(game);
                        q.walked = Some(shape(d.left, o.part(Set::Dead)));
                        play.quick = Some(q);
                        flick.pressed = None;
                        play.heard.push(Heard::Move);
                    }
                }
            }
        }
        // Out of what drives it takes longer than a press, for the same button loads.
        if game.hero.seat.is_some() {
            let under_way = is_under_way(game);
            let (held, out) = gets_out(play.gets_out, under_way, hit(Do::Use), o.binds.down(&d, Do::Use), dt);
            play.gets_out = held;
            if under_way && d.is_pad() && hit(Do::Use) { new.reload = true }
            new.tap = out;
        } else { play.gets_out = None }
        // Down, it takes two presses to give up: one alone could be an accident.
        play.gives_up = if game.hero.down.is_some() { (play.gives_up - dt).max(0.0) } else { 0.0 };
        if game.hero.down.is_some() && new.tap {
            if play.gives_up > 0.0 { game.hero.down = Some(0.0); play.gives_up = 0.0 } else { play.gives_up = GIVES_UP }
        }
        // The second thing to do with what is looked at goes before building, where both are one button.
        let other = new.other && game.prompt().is_some_and(|p| p.other.is_some());
        // Building takes the hands.
        if let Some((n, turn)) = &mut play.build {
            let many = crate::data::recipes::Works::ALL.len() as i32;
            let by = i32::from(hit(Do::Melee)) - i32::from(hit(Do::Throw)) - d.scroll.clamp(-1.0, 1.0) as i32;
            if by != 0 { *n = (*n as i32 + by).rem_euclid(many) as usize; play.heard.push(Heard::Move) }
            if hit(Do::Swap) || hit(Do::Reload) { *turn = (*turn + 1) % 4; play.heard.push(Heard::Move) }
            if hit(Do::Fire) && flick.back > COMES_BACK { game.put_up(crate::data::recipes::Works::ALL[*n], *turn); }
            let done = hit(Do::Build) || hit(Do::Dodge) || hit(Do::Pause) || game.hero.down.is_some() || game.hero.seat.is_some();
            new = Input { go: new.go, run: new.run, crouch: new.crouch, jump: new.jump, ping: new.ping, ..Input::default() };
            if done { play.build = None; play.heard.push(Heard::Back) }
        } else if game.task.is_none() && game.fiddle.is_none() && game.hero.down.is_none() {
            if hit(Do::Build) && !other && game.hero.seat.is_none() && !game.hero.resting { play.build = Some((0, 0)); play.heard.push(Heard::Accept) }
            if hit(Do::Map) { play.open = Some(Open::Pack(pages::MAP)) } else if hit(Do::Pack) { play.open = Some(Open::Pack(play.desk.tab)) } else if hit(Do::Pause) && play.shout.is_none() && play.quick.is_none() && !flick.page { play.open = Some(Open::Pause) }
        } else if game.hero.down.is_some() && hit(Do::Pause) { play.open = Some(Open::Pause) }
        // Alone, nothing goes on behind somebody's back.
        if went && play.open.is_none() && play.door.is_none() && play.visit.is_none() { play.open = Some(Open::Pause) }
        if play.open.is_some() { play.heard.push(Heard::Accept); new = Input::default() }
    }
    let stops = play.alone() && (watches || play.desk.covers() || match play.open { Some(Open::Pause) => true, Some(Open::Pack(_)) => o.on(Set::Stops), _ => false });
    play.ask = if play.pages_open() { Input::default() } else { then(play.ask, new) };
    // Alone, a great blow is seen more slowly; with others the world cannot wait for one of them.
    play.slow.0 -= dt;
    let pace = if play.is_slow() { play.slow.1 } else { 1.0 };
    if !stops { play.go_on(dt * pace) }
    cuts::hears(&mut play.reel, &play.news, &o);
    let opens = play.news.iter().rev().find_map(|n| if let News::Opens(p) = n { Some(*p) } else { None });
    // Whoever plays by themselves has read it by now.
    if let Some(p) = opens && play.open.is_none() && play.player.is_none() { play.open = Some(Open::World(p)); play.build = None; play.heard.push(Heard::Accept) }
    if play.news.iter().any(|n| matches!(n, News::Moved)) { play.black = 1.0; (play.land, play.waited) = (false, 0.0); if let Some(g) = &play.game { play.look = Vec2::new(g.hero.yaw, 0.0) } }
    // Whatever happens to the machine or the line, not much is lost.
    play.kept += dt;
    // What was given away is written down soon, so that it is not there twice after a sudden end.
    if play.game.as_mut().is_some_and(|g| std::mem::take(&mut g.gave)) && !play.alone() { play.kept = play.kept.max(KEEPS_EVERY - GIVEN_WAITS) }
    if play.kept > KEEPS_EVERY && play.game.as_ref().is_some_and(|g| g.hero.down.is_none()) || play.news.iter().any(|n| matches!(n, News::Dawn(_) | News::Kindled { .. })) { play.keep_on() }
    if let Some(error) = play.writer.look() { play.not_saved(&error) }
}

/// How the eye goes along with the body.
#[derive(Resource, Default)]
struct Gait { glide: glide::Glide, step: f32, stride: f32, shake: f32, land: f32, fell: f32, high: f32, lean: f32, punch: f32, back: f32, behind: f32, rush: f32, sits: Vec2, long: f32 }

/// Metres off at which the lamp on one's head is as bright as it gets.
const LAMP_WHOLE: f32 = 9.0;
/// Where it looks for a wall, off the middle, in radians: one way alone would jump at every edge.
const LAMP_LOOKS: [(f32, f32); 5] = [(0.0, 0.0), (0.15, 0.0), (-0.15, 0.0), (0.0, 0.15), (0.0, -0.15)];
/// Metres the eye is behind the back of a car and over its roof, from outside, and no lower than so much.
const BEHIND: (f32, f32) = (4.6, 0.9);
const BEHIND_LOWEST: f32 = 2.3;
/// Metres over the road from where it is asked how much room there is, and how far it stays from what is there.
const INSIDE: f32 = 1.0;
const CLEAR_OF: f32 = 0.35;
/// Seconds the land is waited for at most, and after how many a word is said about it.
const WAITS_AT_MOST: f32 = 15.0;
const SAYS_SO: f32 = 1.0;
/// How dark it is once the land is there: more than all, so that it has been drawn before anybody sees it.
const DARK_AFTER: f32 = 1.3;
/// How much more light than from there lies on a wall right in front of one, and on somebody: they have to
/// stand out from what is behind them, and their colours have to be seen.
const LAMP_MORE: (f32, f32) = (1.5, 3.0);
/// Cosine of how far off the middle somebody stands in the full light of it, and in none.
const LAMP_CONE: (f32, f32) = (0.96, 0.82);

/// How bright the lamp on one's head burns: whatever is near, wall or body, is not to burn out white.
fn lamp_burns(game: &Game, at: Vec3, yaw: f32, pitch: f32) -> f32 {
    let look = crate::sim::body::look;
    let far = LAMP_LOOKS.iter().map(|(y, p)| game.places.ray(at, look(yaw + y, pitch + p), LAMP_WHOLE).map_or(LAMP_WHOLE, |r| r.far)).sum::<f32>() / LAMP_LOOKS.len() as f32;
    let ahead = look(yaw, pitch);
    let foes = game.foes.iter().map(|f| (f.at, f.kind.facts().tall, f.kind.facts().wide));
    let mates = game.mates.iter().map(|m| (m.at, 1.8, 0.35));
    let folk = game.places.made.values().flat_map(|c| &c.people).map(|p| (p.at, 1.8, 0.35));
    foes.chain(mates).chain(folk).filter(|b| b.0.distance(at) < LAMP_WHOLE + b.1).fold(sky::lamp_for(far, LAMP_WHOLE, LAMP_MORE.0), |burns, (feet, tall, wide)| {
        // The part of them that is nearest to the middle of the light.
        let long = ahead.dot(feet + Vec3::Y * tall / 2.0 - at).max(0.0);
        let to = Vec3::new(feet.x, (at.y + ahead.y * long).clamp(feet.y, feet.y + tall), feet.z) - at;
        let off = to.length();
        let lit = oz_core::noise::smooth(((to.dot(ahead) / off.max(0.01) - LAMP_CONE.1) / (LAMP_CONE.0 - LAMP_CONE.1)).clamp(0.0, 1.0));
        burns + (sky::lamp_for((off - wide).max(0.0), LAMP_WHOLE, LAMP_MORE.1).min(burns) - burns) * lit
    })
}
/// How much of a car's tilt the head of whoever sits in it takes on: along, and across.
const GOES_WITH: (f32, f32) = (0.6, 0.45);
/// The part of the way into a car after which the eye is where the head is.
const HEAD_JOINS: f32 = 0.12;

/// Whoever plays here is behind the wheel of something.
fn driving(game: &Game) -> bool {
    game.hero.seat.is_some_and(|s| s.1 == 0)
}
/// How far somebody looks the way the car goes: 1 ahead, -1 back.
fn ahead_of(yaw: f32, car: f32) -> f32 {
    (yaw - car).cos()
}
/// Metres behind oneself the eye is while one waves or dances.
const STEPS_BACK: f32 = 3.4;

fn stand(time: Res<Time>, o: Res<Options>, mut play: ResMut<Play>, mut eye: ResMut<Eye>, mut g: ResMut<Gait>, mut feel: ResMut<hands::Feel>) {
    let play = &mut *play;
    let (dt, now) = (time.delta_secs().min(0.05), time.elapsed_secs());
    let Some(game) = &mut play.game else { return };
    play.grey = game.grey();
    let ease = |k: f32| 1.0 - (-k * dt).exp();
    // The night there will be shows a while before it is there.
    let tonight = game.phase() != crate::sim::game::Phase::Grey;
    if play.omen.1 < 0.01 { play.omen.0 = game.tonight() }
    let to = if tonight && play.omen.0 == game.tonight() { 1.0 } else { 0.0 };
    play.omen.1 += (to - play.omen.1) * (1.0 - (-0.35 * dt).exp());
    if play.still || !play.on { play.omen.1 = to }
    eye.far = crate::sim::arrive::sees_to(play.grey, 1.0 + (play.omen.0.facts().clear - 1.0) * play.omen.1);
    if !play.on {
        // Slowly past the fire, for as long as nobody goes in.
        let a = 0.5 + 0.35 * (now * 0.05).sin();
        let mid = Vec3::new(32.0, 1.2, 32.0);
        eye.at = mid + Vec3::new(a.sin() * 17.0, 1.6 + 0.4 * (now * 0.11).sin(), a.cos() * 17.0);
        eye.at.y = eye.at.y.max(game.places.ground(eye.at.x, eye.at.z) + 1.4);
        (eye.yaw, eye.pitch, eye.roll, eye.fov) = (a + 0.42, 0.02, 0.0, 56.0);
        (play.head_lamp, play.night_eyes) = (0.0, 0.0);
        return;
    }
    let h = &mut game.hero;
    play.night_eyes = h.perk(crate::data::skills::Perk::NightEyes);
    let (shake, sway) = (o.part(Set::Shake), o.part(Set::Sway));
    feel.sway_level = sway;
    g.shake = (g.shake * (-4.5 * dt).exp()).max(std::mem::take(&mut h.shake) * shake);
    let high = h.eye().y - h.at.y - h.soft;
    g.high += (high - g.high) * ease(14.0);
    let pace = Vec2::new(h.vel.x, h.vel.z).length();
    if h.on_ground && g.fell < -4.0 { g.land = (-g.fell * 0.018).min(0.25) }
    g.fell = if h.on_ground { 0.0 } else { h.vel.y };
    g.land *= (-9.0 * dt).exp();
    let walks = if h.on_ground && h.seat.is_none() && h.down.is_none() { (pace / 5.0).min(1.5) } else { 0.0 };
    g.stride += (walks - g.stride) * ease(8.0);
    g.step += pace * dt * 1.55;
    g.punch = feel.kick.recoil * KICK_NODS * (1.0 - oz_core::noise::smooth(play.aims));
    let side = h.vel.x * -flat(h.yaw).y + h.vel.z * flat(h.yaw).x;
    g.lean += ((-side * 0.0022).clamp(-0.03, 0.03) * sway - g.lean) * ease(8.0);
    let run = h.run && pace > RUNS_FROM;
    let handling = h.gun().map_or(1.0, |(g, _)| g.stats.handling.max(0.4));
    play.aims += (f32::from(u8::from(h.arms.aims)) - play.aims) * ease(AIMS_QUICK * handling);
    play.runs += (f32::from(u8::from(run)) - play.runs) * ease(RUNS_QUICK);
    play.opens = feel.kick.recoil;
    let aim = play.aims;
    let scope = h.gun().map_or(1.0, |(g, _)| g.narrows());
    let mut fov = o.n(Set::View) as f32 * (1.0 + (scope - 1.0) * aim) + RUNS_WIDE * play.runs * (1.0 - aim) + feel.kick.wide * KICK_WIDE * shake;
    let feet = g.glide.to(h.at + Vec3::Y * h.soft, play.steps, play.between);
    let mut at = feet + Vec3::Y * (g.high - g.land + (g.step * 2.0).cos() * 0.022 * g.stride * sway * (1.0 - aim * 0.8));
    // Whoever sits in something is turned with it as it is drawn, not as the last step left it.
    let ridden = game.my_car().map(|c| (c, play.rolling.lies(c)));
    let (yaw, pitch) = (play.look.x + ridden.map_or(0.0, |(c, l)| crate::sim::foe::turn(c.yaw, l.yaw)), play.look.y);
    // A swing takes the head a little of the way with it.
    (eye.yaw, eye.pitch) = (yaw - feel.carry.x * shake, pitch + g.punch + feel.carry.y * shake);
    let wants = if game.hero.lamp && game.hero.seat.is_none() { lamp_burns(game, at, yaw, pitch) } else { 0.0 };
    play.head_lamp += (wants - play.head_lamp) * ease(5.0);
    g.rush += (ridden.map_or(0.0, |(c, _)| (c.pace().abs() * 0.35).min(9.0)) - g.rush) * ease(4.0);
    fov += g.rush;
    play.outside = ridden.is_some() && o.n(Set::Seat) == 1 && play.film.camera.is_none();
    feel.looks = Vec2::new(yaw, pitch);
    if let (Some((c, lies)), Some(rides)) = (ridden, hands::aboard(game, &play.rolling, &feel)) {
        // Out of the eyes of the very body that everybody sees; on the way in from where one stood.
        let (eyes, sits) = play.rolling.board(game.me).map_or((rides.eyes(), 1.0), |b| {
            let stood = lies.out(b.spot) + Vec3::Y * crate::sim::body::EYE;
            (stood.lerp(rides.eyes(), oz_core::noise::smooth(b.k / HEAD_JOINS)), oz_core::noise::smooth(b.k))
        });
        g.high = crate::sim::body::EYE;
        if o.n(Set::Seat) == 1 {
            let half = c.half();
            let (far, up) = (half.z + BEHIND.0, (half.y * 2.0 + BEHIND.1).max(BEHIND_LOWEST) - INSIDE);
            // Under a low roof it is lower, and never on the other side of one.
            let base = lies.at + Vec3::Y * INSIDE;
            let room = |from: Vec3, way: Vec3, far: f32| game.line_past(from, way, far + CLEAR_OF, Some(c.id)).map_or(far, |r| (r.far - CLEAR_OF).max(0.0));
            let from = base + Vec3::Y * room(base, Vec3::Y, up);
            let way = -crate::sim::body::look(yaw, pitch - 0.10);
            let long = room(from, way, far);
            // In at once, and out again gently.
            g.long = if g.long == 0.0 { long } else { long.min(g.long + (long - g.long) * ease(3.0)) };
            at = eyes.lerp(from + way * g.long, sits);
            g.sits = g.sits.lerp(Vec2::ZERO, ease(5.0));
        } else {
            g.long = 0.0;
            at = eyes;
            // The head goes some of the way with a hill or a bend, and later than the car does.
            let tilt = Vec2::new(lies.pitch * GOES_WITH.0, lies.roll * GOES_WITH.1) * ahead_of(yaw, lies.yaw);
            let k = ease(5.0);
            g.sits = g.sits.lerp(tilt, k);
            eye.pitch += g.sits.x;
        }
    } else { (g.sits, g.long) = (Vec2::ZERO, 0.0) }
    // A step back, to see oneself wave.
    let back = f32::from(u8::from(game.hero.emote.is_some()));
    g.back += (back - g.back) * ease(7.0);
    if g.back > 0.01 {
        let from = feet + Vec3::Y * 1.5;
        let way = -crate::sim::body::look(yaw, pitch - 0.16);
        let far = STEPS_BACK * oz_core::noise::smooth(g.back);
        let long = game.line(from, way, far + 0.4).map_or(far, |r| (r.far - 0.4).clamp(0.0, far));
        // In at once, out again slowly: a post one turns past is not a jolt.
        g.behind = if long < g.behind { long } else { g.behind + (long - g.behind) * ease(3.0) };
        at = at.lerp(from + way * g.behind, oz_core::noise::smooth(g.back));
    } else { g.behind = 0.0 }
    if game.hero.down.is_some() { eye.roll += (0.5 - eye.roll) * ease(4.0) } else { let lean = if ridden.is_some() { g.sits.y } else { g.lean }; eye.roll += (lean - eye.roll) * ease(12.0) }
    let n = |f: f32| (now * f).sin() * (now * f * 0.63 + 1.7).sin();
    let k = g.shake * g.shake * 0.12 + g.shake * 0.008;
    eye.yaw += n(41.0) * k;
    eye.pitch += n(37.0) * k;
    eye.roll += n(33.0) * k * 0.8;
    // A knock leans the head over, and lets go of it; a kill pulls the eye in for a moment.
    play.leant *= (-7.0 * dt).exp();
    play.drawn *= (-6.0 * dt).exp();
    eye.roll += play.leant * shake;
    eye.at = at;
    eye.fov = fov * (1.0 - play.drawn * 0.06 * shake);
    if let Some(c) = play.film.camera {
        // Somebody else's eye, that feels what shakes the ground.
        (eye.at, eye.yaw, eye.pitch, eye.roll, eye.fov) = (c.at, c.yaw + n(41.0) * k, c.pitch + n(37.0) * k, c.roll + n(33.0) * k * 0.8, c.fov);
        play.head_lamp = 0.0;
    }
}

/// What happened, as light, sparks and a knock in the hand.
#[allow(clippy::too_many_arguments)]
fn happened(time: Res<Time>, mut play: ResMut<Play>, o: Res<Options>, eye: Res<Eye>, feel: Res<hands::Feel>, cast: Res<actors::Cast>, mut fx: ResMut<fx::Fx>, mut rumble: ResMut<Rumble>) {
    rumble.level = o.part(Set::Rumble);
    let play = &mut *play;
    let eye_at = play.eye_at();
    let Some(game) = &play.game else { return };
    if !play.on { return }
    let bright = if o.on(Set::Flash) { 1.0 } else { 0.25 };
    let mut swallows = false;
    let trembles = dread::shows(game, &mut fx, &eye, time.elapsed_secs(), time.delta_secs().min(0.05));
    // A beat under the hands, quicker the nearer it is.
    if let Some(left) = dread::counts(game) { if (left * if left < 4.0 { 2.0 } else { 1.0 }).fract() > 0.9 { rumble.kick(0.5, 0.15, 0.12) } }
    for n in &play.news {
        match n {
            News::Fired { who, from, to, gun, silent } => {
                let g = gun.build();
                let mine = *who == game.me;
                let from = if mine { feel.muzzle } else { cast.muzzles.get(who).copied().unwrap_or(*from) };
                fx.tracer(from, *to, g.element, if g.stats.pellets > 1 { 0.6 } else { 1.0 });
                if !silent {
                    // One's own is so near that it would turn the snow white.
                    let (at, power) = if mine { (from + eye.dir() * 0.8, 0.35) } else { (from, 0.8) };
                    fx.flash(at, [1.0, 0.72, 0.38], power * bright, 0.10);
                }
                if mine {
                    let ahead = eye.dir();
                    if !silent { fx.sparks(from, ahead * 1.6, 4, [1.0, 0.7, 0.35], 6.0) }
                    fx.smoke(from + ahead * 0.1, 0.03, 0.2, 0.7);
                }
                if mine { let k = (g.stats.recoil * 14.0).clamp(0.2, 1.0); rumble.kick(k * 0.7, k, 0.05 + 0.06 * k) }
            }
            News::Harm { at, element, head, .. } => {
                if *head { fx.hoop(*at, *at - eye_at, 0.35, 0.16, [3.0, 2.2, 0.9]); play.drawn = play.drawn.max(0.35) }
                // What runs in them comes out behind.
                fx.pieces(*at, (*at - eye_at).normalize_or(Vec3::Z) * 2.5, 1 + usize::from(*head) * 2, 0.35, &[oz_core::model::Paint::Rust, oz_core::model::Paint::Steel], false);
                let rgb = if *element == crate::data::stuff::Element::None { [1.0, 0.66, 0.3] } else { element.rgb() }; fx.sparks(*at, (eye_at - *at).normalize_or(Vec3::Y), if *head { 14 } else { 7 }, rgb, 4.4) }
            News::Others { what, .. } => others(what, eye_at, &mut fx),
            News::Struck { at, normal, paint } => fx.struck(*at, *normal, matches!(paint, oz_core::model::Paint::Linen | oz_core::model::Paint::Canvas | oz_core::model::Paint::Oak | oz_core::model::Paint::Wood | oz_core::model::Paint::Planks), matches!(paint, oz_core::model::Paint::Steel)),
            News::Blast { at, reach, element } => { fx.blast(*at, *reach, *element); let near = 1.0 - (at.distance(game.hero.at) / 30.0).min(1.0); if near > 0.0 { rumble.kick(near, near * 0.6, 0.35) } }
            News::Died2 { at, kind, mine } => {
                let facts = kind.facts();
                fx.falls_apart(*at, (*at - eye_at).normalize_or(Vec3::Z) * if *mine { 3.4 } else { 1.2 }, facts.tall / 1.8, &[oz_core::model::Paint::Rust, oz_core::model::Paint::Steel, oz_core::model::Paint::Bone, oz_core::model::Paint::Dark, oz_core::model::Paint::Copper]);
                if *mine {
                    play.drawn = 1.0;
                    if o.on(Set::Slow) { play.slow = if facts.great { GREAT_MOMENT } else { GOOD_MOMENT } }
                    rumble.kick(0.6, 0.5, 0.14);
                } else if at.distance(eye_at) < FELT_FROM { rumble.kick(0.2, 0.2, 0.1) }
            }
            News::Meets { at, .. } => { fx.flash(*at, [1.0, 0.16, 0.08], 2.4 * bright, 0.6); rumble.kick(0.9, 0.6, 0.8) }
            News::Parry { at } => { fx.sparks(*at, Vec3::Y, 34, [1.0, 0.9, 0.5], 6.5); fx.hoop(*at, *at - eye_at, 1.5, 0.28, [4.0, 3.2, 1.6]); play.drawn = 1.0; if o.on(Set::Slow) { play.slow = GOOD_MOMENT } fx.flash(*at, [1.0, 0.85, 0.5], 1.4 * bright, 0.12); rumble.kick(0.7, 1.0, 0.16) }
            News::Hurt { amount, from, .. } => {
                let k = (amount / 30.0).clamp(0.25, 1.0);
                let to = *from - game.hero.at;
                let side = Vec2::new(to.x, to.z).normalize_or_zero().dot(Vec2::new(-flat(play.look.x).y, flat(play.look.x).x));
                play.leant = (play.leant + side * 0.11 * k).clamp(-0.2, 0.2); rumble.kick(k, k * 0.5, 0.18) }
            News::Trades => rumble.kick(0.2, 0.7, 0.18),
            News::Tram => { fx.rises(game.hero.at, [0.35, 0.95, 0.9]); rumble.kick(0.6, 0.5, 0.5) }
            News::Arrived => { fx.rises(game.hero.at, [0.4, 1.0, 0.5]); rumble.kick(0.2, 0.7, 0.25) }
            News::Got(l) => rumble.kick(0.0, if matches!(l, crate::sim::loot::Loot::Item(_)) { 0.55 } else { 0.25 }, 0.05),
            News::Crash(k) => { rumble.kick((k * 0.07).clamp(0.2, 1.0), 0.6, 0.3); if let Some(c) = game.my_car() { let front = c.out(Vec3::new(0.0, 0.6, -c.half().z)); fx.sparks(front, Vec3::Y * 2.0, 14, [1.0, 0.7, 0.35], 5.0); fx.dust(front, 0.5, 5.0) } }
            News::Ram { at, way, hard } => { rumble.kick(0.5 + 0.5 * hard, 0.7, 0.12 + 0.14 * hard); fx.sparks(*at, *way * 0.5, 16 + (16.0 * hard) as usize, [1.0, 0.62, 0.28], 4.0 + 5.0 * hard); fx.pieces(*at, *way * 0.45, 3 + (6.0 * hard) as usize, 0.12, &[oz_core::model::Paint::Iron, oz_core::model::Paint::Steel, oz_core::model::Paint::Rust], false) }
            News::Ice { at, how } => { rumble.kick(0.2 + 0.4 * how, 0.5, 0.15); fx.pieces(*at + Vec3::Y * 0.1, Vec3::Y * (1.0 + 2.0 * how), 5, 0.10, &[oz_core::model::Paint::Haze, oz_core::model::Paint::Slate], false); fx.dust(*at, 0.4, 3.0) }
            News::Sinks { at } => { fx.smoke(*at + Vec3::Y * 0.2, 0.5, 0.1, 3.0); fx.pieces(*at, Vec3::Y * 2.4, 3, 0.08, &[oz_core::model::Paint::Haze, oz_core::model::Paint::Slate], false) }
            News::Touched { what, at, how, on, broken } => { let (low, high) = touch::happens(&mut fx, *what, *at, *how, *on, *broken); if at.distance(game.hero.at) < 4.0 && low + high > 0.0 { rumble.kick(low, high, 0.09) } }
            News::Secret { at, near, .. } => { touch::secret(&mut fx, *at, *near); if *near { play.drawn = 0.7; rumble.kick(0.5, 0.9, 0.5) } }
            News::Curfew => { rumble.kick(1.0, 0.8, 1.2); swallows = true }
            News::Down => rumble.kick(1.0, 0.4, 0.6),
            News::Level(_) => { fx.rises(game.hero.at, [1.0, 0.72, 0.28]); rumble.kick(0.5, 0.8, 0.5) }
            News::Clean => { fx.sparks(eye_at + eye.dir() * 0.6 - Vec3::Y * 0.2, Vec3::Y, 10, [0.6, 0.85, 1.0], 1.6); rumble.kick(0.0, 0.5, 0.06) }
            News::Step { surface, loud } => if *loud > 0.3 { fx.thrown_up(*surface, game.hero.at + Vec3::Y * 0.04 - Vec3::new(game.hero.vel.x, 0.0, game.hero.vel.z) * 0.05, 0.05, loud * 2.5, false) }
            News::Rises { at, good } => { fx.rises(*at, if *good { [1.0, 0.8, 0.4] } else { [0.3, 1.0, 0.45] }); fx.flash(*at + Vec3::Y, if *good { [1.0, 0.8, 0.4] } else { [0.3, 1.0, 0.45] }, 1.6, 0.3) }
            News::Flash { at, blinds } => { fx.flash(*at, [0.9, 0.95, 1.0], 9.0, 0.22); fx.hoop(*at, eye_at - *at, 1.6, 0.25, [2.4, 2.6, 3.0]); if *blinds { rumble.kick(0.5, 1.0, 0.3) } }
            News::Robbed(_) => { fx.sparks(eye_at + eye.dir() * 0.7, Vec3::Y, 16, [1.0, 0.8, 0.3], 3.0); rumble.kick(0.6, 0.6, 0.18) }
            News::Hot => { fx.rises(game.hero.at, [1.0, 0.5, 0.15]); fx.hoop(game.hero.at + Vec3::Y * 0.2, Vec3::Y, 5.0, 0.4, [3.0, 1.3, 0.4]); play.drawn = 1.0; rumble.kick(0.7, 1.0, 0.35) }
            News::Kindled { more, .. } => { let at = crate::sim::ember::HEARTH; for i in 0..if *more { 5 } else { 2 } { fx.rises(at + Vec3::Y * i as f32, [1.0, 0.62, 0.2]) } fx.hoop(at + Vec3::Y * 0.3, Vec3::Y, 16.0, 0.9, [3.0, 1.6, 0.5]); fx.flash(at + Vec3::Y * 2.0, [1.0, 0.6, 0.2], 9.0, 0.7); rumble.kick(1.0, 0.7, if *more { 0.9 } else { 0.4 }) }
            News::Through(at) => { fx.hoop(*at, eye.dir(), 6.0, 0.45, [4.0, 2.8, 0.9]); fx.sparks(*at, Vec3::Y, 26, [1.0, 0.8, 0.3], 6.0); play.drawn = 0.6; rumble.kick(0.3, 0.7, 0.12) }
            News::Target { at, friend, mine } => {
                use oz_core::model::Paint as P;
                fx.pieces(*at, Vec3::new(0.0, 1.0, -2.0), 9, 0.8, if *friend { &[P::Rose, P::Snow] } else { &[P::Carpet, P::Porcelain, P::Wood] }, false);
                fx.sparks(*at, Vec3::Z, 14, if *friend { [1.0, 0.3, 0.3] } else { [1.0, 0.85, 0.4] }, 4.0);
                if *mine { rumble.kick(0.3, 0.5, 0.08) }
            }
            News::Goal { side, .. } => { let at = game.ball.at; fx.rises(at, if *side == 0 { [0.3, 0.9, 0.9] } else { [1.0, 0.4, 0.3] }); if at.distance(game.hero.at) < 40.0 { rumble.kick(0.7, 0.9, 0.5) } }
            News::Firework(at) => fx.firework(*at, bright),
            News::Rolled { won: Some(true), .. } => { fx.sparks(eye_at + eye.dir() * 0.9, Vec3::Y, 30, [1.0, 0.8, 0.3], 3.5); rumble.kick(0.5, 0.8, 0.3) }
            News::Five(at) => { fx.sparks(*at, Vec3::Y, 40, [1.0, 0.85, 0.4], 5.0); fx.hoop(*at, *at - eye_at, 1.3, 0.3, [4.0, 3.0, 1.2]); fx.flash(*at, [1.0, 0.85, 0.5], 1.4 * bright, 0.15); rumble.kick(0.8, 1.0, 0.15) }
            News::Round(_) => rumble.kick(0.5, 0.5, 0.3),
            News::Reels(won) if *won > crate::sim::pit::PULL => { fx.sparks(eye_at + eye.dir() * 0.9, Vec3::Y, 40, [1.0, 0.8, 0.3], 4.0); rumble.kick(0.6, 1.0, 0.5) }
            News::Siren => rumble.kick(0.4, 0.4, 0.4),
            _ => {}
        }
    }
    if play.news.iter().any(|n| matches!(n, News::Harm { .. })) { rumble.kick(0.35, 0.3, 0.07) }
    if swallows { play.swallowed = 0.0 }
    if let Some(g) = &mut play.game { g.hero.shake = g.hero.shake.max(if swallows { 1.0 } else { trembles }) }
}
/// What another did or felt, as it looks from outside: the same sparks and pieces, at the same place, without
/// what only the one it happened to feels of it.
fn others(what: &crate::sim::others::Shows, eye_at: Vec3, fx: &mut fx::Fx) {
    use crate::sim::others::Shows;
    use oz_core::model::Paint;
    match what {
        // How it flinches is in the foe itself (`Foe::felt`), which all of them have.
        Shows::Hits { at, way, head, element, .. } => {
            fx.pieces(*at, *way * 2.5, 1 + usize::from(*head) * 2, 0.35, &[Paint::Rust, Paint::Steel], false);
            let rgb = if *element == crate::data::stuff::Element::None { [1.0, 0.66, 0.3] } else { element.rgb() };
            fx.sparks(*at, -*way, if *head { 14 } else { 7 }, rgb, 4.4);
        }
        Shows::Parry { at } => { fx.sparks(*at, Vec3::Y, 34, [1.0, 0.9, 0.5], 6.5); fx.hoop(*at, *at - eye_at, 1.0, 0.28, [4.0, 3.2, 1.6]) }
        Shows::Clean { at } => fx.sparks(*at, Vec3::Y, 10, [0.6, 0.85, 1.0], 1.6),
        Shows::Step { at, paint, loud } => if *loud > 0.3 { fx.thrown_up(*paint, *at + Vec3::Y * 0.04, 0.05, loud * 2.5, false) },
        Shows::Crash { at, .. } => { fx.sparks(*at, Vec3::Y * 2.0, 14, [1.0, 0.7, 0.35], 5.0); fx.dust(*at, 0.5, 5.0) }
        Shows::Ram { at, way, hard } => { fx.sparks(*at, *way * 0.5, 16 + (16.0 * hard) as usize, [1.0, 0.62, 0.28], 4.0 + 5.0 * hard); fx.pieces(*at, *way * 0.45, 3 + (6.0 * hard) as usize, 0.12, &[Paint::Iron, Paint::Steel, Paint::Rust], false) }
        Shows::Hurt { at, from } => fx.sparks(*at, (*from - *at).normalize_or(Vec3::Y), 5, [1.0, 0.35, 0.25], 2.2),
        Shows::Five { at } => { fx.sparks(*at, Vec3::Y, 40, [1.0, 0.85, 0.4], 5.0); fx.hoop(*at, *at - eye_at, 1.3, 0.3, [4.0, 3.0, 1.2]) }
        _ => {}
    }
}

impl Play {
    fn eye_at(&self) -> Vec3 {
        self.game.as_ref().map_or(Vec3::ZERO, |g| g.hero.eye())
    }
}

/// What is about to be put up, where it would stand.
fn ghost(time: Res<Time>, mut play: ResMut<Play>, mut easel: ResMut<easel::Easel>, mut meshes: ResMut<Assets<Mesh>>) {
    let play = &mut *play;
    let (Some(game), Some((n, turn)), true) = (&play.game, play.build, play.on) else { return };
    let what = crate::data::recipes::Works::ALL[n];
    let (at, stands) = game.would_stand(what, turn);
    play.stands = stands;
    let k = 0.985 + 0.015 * (time.elapsed_secs() * 5.0).sin();
    easel.light(&mut meshes, easel::key("ghost"), easel::key(("works", what, false)), Transform { translation: at, rotation: Quat::from_rotation_y(f32::from(turn) * PI / 2.0), scale: Vec3::splat(k) }, || props::works(what, false));
    let f = what.facts();
    let paint = if stands { oz_core::model::Paint::Green } else { oz_core::model::Paint::Red };
    let (w, l) = (f.half[0] * 2.0 + 0.1, f.half[2] * 2.0 + 0.1);
    for (i, (x, z, sx, sz)) in [(0.0, l / 2.0, w, 0.03), (0.0, -l / 2.0, w, 0.03), (w / 2.0, 0.0, 0.03, l), (-w / 2.0, 0.0, 0.03, l)].into_iter().enumerate() {
        let turned = Quat::from_rotation_y(f32::from(turn) * PI / 2.0);
        easel.light(&mut meshes, easel::key(("ghost", i)), easel::key(("edge", paint)), Transform { translation: at + turned * Vec3::new(x, 0.04, z), rotation: turned, scale: Vec3::new(sx, 0.03, sz) }, || oz_core::model::BlockModel::new().cube(paint, [0.0; 3], [1.0; 3]));
    }
}

/// The lamps a film brings along.
fn film_lamps(mut play: ResMut<Play>) {
    let Play { shines, film, .. } = &mut *play;
    shines.append(&mut film.lamps);
}

fn bright(o: Res<Options>, mut commands: Commands, eyes: Query<Entity, With<WorldEye>>) {
    if !o.is_changed() { return }
    let Ok(e) = eyes.single() else { return };
    let mut g = ColorGrading::default();
    g.global.exposure = o.part(Set::Bright).max(0.1).log2();
    commands.entity(e).insert(g);
}

/// How much is drawn, by what was chosen or by how well the machine keeps up.
fn weigh(mut commands: Commands, o: Res<Options>, play: Res<Play>, mut w: ResMut<Worth>, mut eyes: Query<(Entity, &mut WorldEye, &Msaa)>, mut point: ResMut<PointLightShadowMap>, mut moon: ResMut<DirectionalLightShadowMap>, mut last: Local<Option<usize>>) {
    let asked = std::env::var("COLDSTART_DETAIL").ok().and_then(|d| d.parse().ok());
    // The eye watches how the machine keeps up, and is the only one to: it is told what was chosen.
    let edges = std::env::var("COLDSTART_EDGES").map_or(o.on(Set::Edges), |v| v != "0");
    let edges = if edges { Msaa::Sample4 } else { Msaa::Off };
    for (id, mut e, now) in &mut eyes {
        e.detail = asked.or_else(|| (o.n(Set::Detail) as usize).checked_sub(1));
        if *now != edges { commands.entity(id).insert(edges); }
    }
    // In the dark a world is made: that it takes long says nothing of how it runs.
    if play.black > 0.5 { w.rest() }
    let level = w.level.min(2);
    if last.replace(level) != Some(level) {
        point.size = [256, 512, 1024][level];
        moon.size = [512, 1024, 2048][level];
    }
}

/// What everything written is written on.
#[derive(Resource, Default)]
struct Paper { ui: Ui, letters: Repeat, drag: f32, pressed: (i32, i32), each: u32 }

/// How far a pointer has to go with its button down to pull something along, in pixels of the sheet.
const PULLED: i32 = 5;

/// Keys that do something on a page, whatever they do outside.
const PAGE_KEYS: [KeyCode; 12] = [KeyCode::KeyG, KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD, KeyCode::KeyQ, KeyCode::KeyE, KeyCode::KeyX, KeyCode::KeyZ, KeyCode::Space, KeyCode::Enter, KeyCode::Delete];

/// How far a stick has to go before it moves anything on a page.
const PAGE_DEAD: f32 = 0.15;
/// A stick as a page has it: there down is more, and on a stick up is.
fn down_a_page(stick: Vec2) -> Vec2 { shape(stick, PAGE_DEAD) * Vec2::new(1.0, -1.0) }

/// What the hands say to a page.
fn to_page(d: &Devices, o: &Options, paper: &mut Paper, play: &Play, cursor: Option<Vec2>, dt: f32) -> Said {
    let key = |k| d.hit(Bind::Key(k));
    let pad = |b| d.hit(Bind::Pad(b));
    let mouse = |b| Bind::Mouse(b);
    let typing = !play.on && !play.desk.covers() && play.desk.is_typing();
    let map = play.on && !play.desk.covers() && play.open == Some(Open::Pack(pages::MAP));
    let tabs = play.desk.covers() || matches!(play.open, Some(Open::Pack(_) | Open::Smith(_) | Open::World(crate::sim::game::Page::Trade)));
    // Letters walk through pages too, for those whose hand is already there.
    let letters = paper.letters.letters(d, dt).filter(|_| !typing && !map);
    // The stick moves the map itself; the cross goes from one thing on it to the next.
    let steps = d.nav.step.filter(|_| !(map && d.left.length() > PAGE_DEAD));
    let step = steps.or(letters).map(|w| match w { Direction::Up => (0, -1), Direction::Down => (0, 1), Direction::Left => (-1, 0), Direction::Right => (1, 0) });
    let enter = key(KeyCode::Enter) && !(typing && ((100..200).contains(&paper.ui.at) || (20..40).contains(&paper.ui.at)));
    let at = cursor.map(|c| (c / paper.each.max(1) as f32).as_ivec2()).map(|p| (p.x, p.y));
    let left = mouse(MouseButton::Left);
    if d.hit(left) { (paper.drag, paper.pressed) = (0.0, at.unwrap_or_default()) }
    let mut turn = down_a_page(d.right) * dt;
    // Over the map the letters move it, as they do the body.
    let way = |a, b| f32::from(u8::from(d.down(Bind::Key(a)))) - f32::from(u8::from(d.down(Bind::Key(b))));
    let held = Vec2::new(way(KeyCode::KeyD, KeyCode::KeyA), way(KeyCode::KeyS, KeyCode::KeyW));
    let mut click = d.hit(left);
    if d.down(left) || d.up(left) {
        paper.drag += d.mouse.length();
        if map { click = d.up(left) && paper.drag < 5.0 }
    }
    // In the pack things can be pulled about, so that a click counts when the button comes up again.
    let gear = play.on && !play.desk.covers() && (play.desk.picks.is_some() || matches!(play.open, Some(Open::Pack(0) | Open::Smith(_) | Open::World(crate::sim::game::Page::Shop { .. } | crate::sim::game::Page::Chest(_) | crate::sim::game::Page::Trade))));
    let pulled = gear && (d.down(left) || d.up(left)) && at.is_some_and(|p| (p.0 - paper.pressed.0).abs().max((p.1 - paper.pressed.1).abs()) >= PULLED);
    if gear { click = d.up(left) && !pulled }
    // The map is moved by the pixel, a thing is turned by the radian.
    turn = if map { (turn + (down_a_page(d.left) + if map { held } else { Vec2::ZERO }) * dt) * 300.0 - if d.down(left) { d.mouse / paper.each.max(1) as f32 } else { Vec2::ZERO } } else { turn * 3.0 + if d.down(left) && at.is_some_and(|p| if matches!(play.open, Some(Open::Smith(_))) { let [x, y, w, h] = smithy::window(paper.ui.c.w); p.0 > x && p.0 < x + w && p.1 > y && p.1 < y + h } else { p.0 > paper.ui.c.w - 212 && (!gear || paper.pressed.0 > paper.ui.c.w - 212) }) { d.mouse * 0.012 } else { Vec2::ZERO } };
    let zoom = if map { d.scroll.clamp(-1.0, 1.0) + (d.triggers[1] - d.triggers[0]) * dt * 5.0 + (f32::from(u8::from(d.down(Bind::Key(KeyCode::Equal)))) - f32::from(u8::from(d.down(Bind::Key(KeyCode::Minus))))) * dt * 5.0 } else { 0.0 };
    // The key that opened it shuts it, unless that key means something on a page.
    let shuts = |a| o.binds.get(a, oz_input::hands::map::Slot::Keys).is_some_and(|b| d.hit(b) && matches!(b, Bind::Key(k) if !PAGE_KEYS.contains(&k)));
    let again = matches!(play.open, Some(Open::Pack(_))) && !play.desk.covers() && (shuts(Do::Pack) || map && shuts(Do::Map)) || play.open.is_some() && (pad(GamepadButton::Start) || pad(GamepadButton::Select));
    Said {
        step, scroll: if map { 0 } else { d.scroll.clamp(-1.0, 1.0) as i32 }, accept: enter || key(KeyCode::Space) && !typing || key(KeyCode::KeyE) && !tabs && !typing || pad(GamepadButton::South),
        back: key(KeyCode::Escape) || key(KeyCode::Backspace) && !typing || pad(GamepadButton::East) || d.hit(mouse(MouseButton::Right)) || again, right: d.hit(mouse(MouseButton::Right)),
        alt: key(KeyCode::KeyX) && !typing || pad(GamepadButton::West), more: (key(KeyCode::KeyZ) || key(KeyCode::Delete)) && !typing || pad(GamepadButton::North),
        drop: key(KeyCode::KeyG) && !typing || pad(GamepadButton::RightTrigger2), pulls: pulled.then_some(paper.pressed), lets_go: pulled && d.up(left),
        tab: i32::from(key(KeyCode::KeyE) && !typing || pad(GamepadButton::RightTrigger)) - i32::from(key(KeyCode::KeyQ) && !typing || pad(GamepadButton::LeftTrigger)),
        at, moved: d.mouse.length() > 0.5, click, drags: map && d.down(left), go: [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6].iter().position(|k| key(*k) && !typing), turn: (turn.x, turn.y), zoom,
    }
}

/// Which page it is, so that a new one begins at its beginning.
fn page_of(play: &Play) -> u64 {
    let d = &play.desk;
    if d.settings { return easel::key(("settings", d.page())) }
    if d.guide { return easel::key("guide") }
    if !play.on { return easel::key(("front", std::mem::discriminant(&d.front))) }
    match play.open {
        None => 1,
        Some(Open::Pack(n)) => easel::key(("pack", n, d.is_choosing())),
        Some(Open::Pause) => 2,
        Some(Open::Smith(_)) => 3,
        Some(Open::World(p)) => easel::key(("world", std::mem::discriminant(&p), d.is_choosing())),
    }
}

#[allow(clippy::too_many_arguments)]
fn paper(time: Res<Time>, d: Res<Devices>, mut o: ResMut<Options>, windows: Query<&Window, With<PrimaryWindow>>, mut typed: MessageReader<KeyboardInput>, eye: Res<Eye>, mut play: ResMut<Play>, mut hud: ResMut<hud::Hud>, mut paper: ResMut<Paper>, mut picture: ResMut<Picture>) {
    let Ok(w) = windows.single() else { return };
    let (dt, now) = (time.delta_secs().min(0.05), time.elapsed_secs());
    let play = &mut *play;
    let paper = &mut *paper;
    let (wide, high) = (w.physical_width().max(320), w.physical_height().max(200));
    let paged = play.pages_open();
    // As large as a page still fits; what is written while one plays may be larger, or smaller.
    let fits = (wide / PAGE.0).min(high / PAGE.1).max(1);
    let words = o.n(Set::Words);
    let each = if words == 0 { fits.saturating_sub(1).max(1) } else if words == 2 && !paged && wide / (fits + 1) >= LEAST_WIDE { fits + 1 } else { fits };
    paper.each = each;
    let cursor = w.physical_cursor_position().filter(|_| !d.is_pad());
    let text: Vec<Key> = typed.read().filter(|k| k.state.is_pressed()).map(|k| k.logical_key.clone()).collect();
    let ctrl = d.down(Bind::Key(KeyCode::ControlLeft)) || d.down(Bind::Key(KeyCode::ControlRight)) || d.down(Bind::Key(KeyCode::SuperLeft));
    let said = if paged { to_page(&d, &o, paper, play, cursor, dt) } else { Said::default() };
    let ui = &mut paper.ui;
    ui.tick(dt);
    ui.begin(wide.div_ceil(each) as i32, high.div_ceil(each) as i32, said, page_of(play));
    if let (Some(game), true) = (&play.game, play.on) { let news = std::mem::take(&mut play.news); hud.hear(&news, game, &o); play.news = news } else { hud.clear() }
    let mut wants = None;
    if play.desk.guide {
        guide::draw(ui, &mut play.desk, &o, &d);
    } else if play.desk.settings {
        if pages::settings(ui, &mut play.desk, o.bypass_change_detection(), &d) { o.set_changed(); o.save() }
    } else if !play.on {
        wants = pages::front(ui, &mut play.desk, play.visit.as_ref(), &play.near.doors, &text, ctrl, &d, now);
    } else if play.open.is_some() {
        let door = play.door.as_ref().map(|d| pages::AtDoor { code: d.code(), invite: d.invite().is_some(), reach: d.reach(), pings: d.pings() });
        let guest = play.visit.is_some();
        if let Some(game) = &mut play.game { wants = pages::over(ui, &mut play.desk, &mut play.open, game, door, guest, &o, &d, now).wants }
        // What is said goes on being seen over a page.
        hud.toasts_only(ui, play.open == Some(Open::World(crate::sim::game::Page::Trade)), dt);
    } else if play.reel.runs() {
        cuts::writes(&mut ui.c, &play.reel, &o, &d);
    } else {
        if !play.film.bare { hud::draw(ui, &mut hud, play, &eye, o.bypass_change_detection(), &d, dt, now) }
        film::write(&mut ui.c, &play.film);
        if let (Some((n, _)), Some(game)) = (play.build, &play.game) { let stands = play.stands; pages::build_bar(ui, &mut play.desk, game, n, stands, &o, &d) }
        if std::mem::take(&mut play.taught) { o.save() }
    }
    // Chosen from the page of what can be built: it is put up with one's own hands.
    if let Some(n) = play.desk.builds.take() { (play.open, play.build) = (None, Some((n, 0))) }
    if let (Some((n, beat)), Some(g)) = (play.desk.watch.take(), &play.game) {
        let f = flat(g.hero.yaw);
        let p = g.hero.at + Vec3::new(f.x, 0.0, f.y) * WATCHES_FROM;
        play.reel.again(n, beat, Vec3::new(p.x, g.places.support(p + Vec3::Y, 0.3, 2.0), p.z));
        play.open = None;
    }
    if paged { ui.comes_in() }
    // Kept for a frame: what was chosen lights up by it.
    if cfg!(feature = "audio") { play.heard.extend_from_slice(&ui.heard) }
    if let Some(g) = play.game.as_ref().filter(|g| play.on && g.hero.blind > 0.0) {
        // White fades from the middle of one's eyes last. Without flashes it goes dark instead.
        let k = (g.hero.blind / 1.4).min(1.0).powf(0.7);
        let (w, h) = (ui.c.w, ui.c.h);
        ui.c.rect(0, 0, w, h, if o.on(Set::Flash) { [236, 240, 250, (k * 246.0) as u8] } else { [10, 11, 16, (k * 238.0) as u8] });
    }
    // It has one: for the length of a breath there is nothing at all.
    play.swallowed += dt;
    let gone = dread::swallowed(play.swallowed);
    if play.on && gone > 0.0 { let (w, h) = (ui.c.w, ui.c.h); ui.c.rect(0, 0, w, h, [4, 1, 2, (gone * 255.0) as u8]) }
    if play.black > 0.0 { let (w, h) = (ui.c.w, ui.c.h); ui.c.rect(0, 0, w, h, [2, 2, 4, (play.black.min(1.0) * 255.0) as u8]); if play.waited > SAYS_SO && !play.land { ui.c.centred(w / 2, h / 2, 1, oz_engine::canvas::DIM, "IT IS STILL DARK. A MOMENT.") } }
    picture.sheet_each = each;
    let _part = oz_core::cost::part("  p:lay");
    picture.lay(ui.c.w as u32, &ui.c.data);
    if let Some(wants) = wants { play.does(wants) }
}

/// Metres before one's feet where what is in a film stands when it is seen again.
const WATCHES_FROM: f32 = 2.4;

/// The mouse belongs to the eyes in play, and to the page when there is one.
fn window(play: Res<Play>, o: Res<Options>, d: Res<Devices>, mut windows: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>) {
    let Ok((mut w, mut cursor)) = windows.single_mut() else { return };
    let playing = !play.pages_open() && w.focused;
    let grab = if playing { if cfg!(target_os = "linux") || cfg!(target_os = "macos") { CursorGrabMode::Locked } else { CursorGrabMode::Confined } } else { CursorGrabMode::None };
    let shown = !playing && !d.is_pad();
    if cursor.grab_mode != grab { cursor.grab_mode = grab }
    if cursor.visible != shown { cursor.visible = shown }
    if playing && grab == CursorGrabMode::Confined { let middle = Vec2::new(w.width(), w.height()) / 2.0; w.set_cursor_position(Some(middle)) }
    if o.is_changed() {
        let mode = window_mode(o.on(Set::Full));
        if w.mode != mode { w.mode = mode }
        let present = present_mode(o.on(Set::Vsync));
        if w.present_mode != present { w.present_mode = present }
    }
}

fn leave(mut play: ResMut<Play>, mut closing: MessageReader<bevy::window::WindowCloseRequested>, mut leaves: MessageWriter<oz_shell::Leave>) {
    // Friends are told, rather than left to wonder.
    if closing.read().next().is_some() { play.go_home() }
    if std::mem::take(&mut play.quit) { leaves.write(oz_shell::Leave::Home); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::deeds::Doing;
    use oz_input::hands::Device;

    /// Somebody at a machine that shows so many pictures a second, with nothing but what they see and one button.
    struct Sits { play: Play, o: Options, pad: bool, dt: f32, drawn: Vec<(f32, f32, f32, bool)> }
    impl Sits {
        fn new(pictures: f32, pad: bool, guest: bool) -> Self {
            let mut play = Play::new();
            // Whoever visits somebody has a needle of their own: the line may be as slow as it likes.
            play.game = Some(if guest { Game::guest(5, 60.0, 1, Life::new("BO")) } else { Game::new(5, Life::new("AL")) });
            play.on = true;
            Self { play, o: Options::default(), pad, dt: 1.0 / pictures, drawn: Vec::new() }
        }
        fn game(&mut self) -> &mut Game { self.play.game.as_mut().unwrap() }
        fn picture(&mut self, press: bool) {
            let mut d = Devices::default();
            if self.pad { d.device = Device::Pad }
            if press { d.press(self.o.binds.get(Do::Use, if self.pad { oz_input::hands::map::Slot::Pad } else { oz_input::hands::map::Slot::Keys }).unwrap()) }
            let new = to_body(&d, &self.o, self.play.game.as_ref().unwrap());
            self.play.ask = then(self.play.ask, new);
            self.play.go_on(self.dt);
            if let Some(t) = &self.play.game.as_ref().unwrap().task { self.drawn.push((t.needle, t.spot, t.room, t.rests > 0.0)) }
        }
        /// What is on the screen while so many newer pictures are still on their way to it.
        fn sees(&self, late: usize) -> Option<(f32, f32, f32, bool)> { self.drawn.len().checked_sub(1 + late).map(|n| self.drawn[n]) }
        fn begins(&mut self) { self.drawn.clear(); self.game().begin(Doing::Lock(IVec2::ZERO, u16::MAX)); assert!(self.game().task.is_some()); }
        fn score(&self) -> Option<(u8, u8)> { self.play.game.as_ref().unwrap().task.as_ref().map(|t| (t.hits, t.misses)) }
    }

    /// Whoever presses while the drawn needle is on the drawn mark hits: always, on any machine, and with any device.
    #[test]
    fn out_of_what_drives_one_gets_only_by_holding_it() {
        const DT: f32 = 1.0 / 60.0;
        assert_eq!(gets_out(None, false, true, true, DT), (None, true), "standing, a press is enough");
        let (mut held, mut out) = (None, 0);
        for n in 0..120 { let r = gets_out(held, true, n == 0, n < 10, DT); held = r.0; out += usize::from(r.1) }
        assert_eq!(out, 0, "a press loads, and nobody falls out");
        for n in 0..120 { let r = gets_out(held, true, n == 0, true, DT); held = r.0; out += usize::from(r.1) }
        assert_eq!(out, 1, "held, once");
        // Held from before it drove: not at all.
        (held, out) = (None, 0);
        for _ in 0..120 { let r = gets_out(held, true, false, true, DT); held = r.0; out += usize::from(r.1) }
        assert_eq!(out, 0);
    }
    #[test]
    fn a_press_on_the_mark_is_a_hit_at_any_rate_of_pictures() {
        for pictures in [20.0, 30.0, 47.0, 60.0, 144.0, 240.0] {
            for (pad, guest) in [(false, false), (true, false), (true, true)] {
                for late in 0..=1 {
                    // Early on the mark, late on it, and in between.
                    for want in [-0.98_f32, -0.5, 0.0, 0.6, 0.98] {
                        let mut s = Sits::new(pictures, pad, guest);
                        s.begins();
                        let (mut n, mut waits) = (0, 0);
                        while let Some((_, misses)) = s.score() {
                            assert_eq!(misses, 0, "{pictures} a second, pad {pad}, guest {guest}, {late} late, at {want} of the mark");
                            let press = waits == 0 && s.sees(late).is_some_and(|(needle, spot, room, rests)| {
                                let off = (needle - spot) / (room / 2.0);
                                !rests && off.abs() <= 1.0 && (off - want).abs() < 0.35
                            });
                            waits = if press { 8 } else if waits > 0 { waits - 1 } else { 0 };
                            s.picture(press);
                            n += 1;
                            assert!(n < 9000, "it never ends");
                        }
                    }
                }
            }
        }
    }

    /// Somebody who sees it, and presses a fifth of a second later, a little sooner or later each time.
    #[test]
    fn a_human_hand_wins_it_most_of_the_time() {
        const REACTS: f32 = 0.2;
        const SCATTER: f32 = 0.05;
        let mut rng = oz_core::rng::Rng::new(9);
        for pictures in [20.0, 30.0, 60.0, 144.0] {
            let (mut hits, mut misses, mut longest) = (0_u32, 0_u32, 0.0_f32);
            for _ in 0..40 {
                let mut s = Sits::new(pictures, true, false);
                s.begins();
                let (mut presses_in, mut last, mut took): (Option<f32>, _, _) = (None, (0, 0), 0.0);
                while let Some(now) = s.score() {
                    last = now;
                    let press = presses_in.is_some_and(|t| t <= 0.0);
                    if press { presses_in = None }
                    s.picture(press);
                    took += s.dt;
                    if let Some(t) = &mut presses_in { *t -= s.dt }
                    // Seen going onto the mark: the thumb is on its way.
                    let on = |v: Option<(f32, f32, f32, bool)>| v.is_some_and(|(needle, spot, room, rests)| !rests && (needle - spot).abs() < room / 2.0);
                    if presses_in.is_none() && !press && on(s.sees(1)) && !on(s.sees(2)) { presses_in = Some(REACTS + (rng.unit() + rng.unit() + rng.unit() - 1.5) * 2.0 * SCATTER) }
                    assert!(took < 60.0, "it never ends");
                }
                // The last hit ends it.
                hits += u32::from(last.0);
                misses += u32::from(last.1);
                longest = longest.max(took);
            }
            println!("{pictures} a second: {hits} hits, {misses} misses, {longest:.1} s at most");
            assert!(misses * 9 < hits, "{pictures} a second: {hits} hits and {misses} misses");
            assert!(longest < 15.0);
        }
    }

    /// Nothing is done by holding: a button that stays down for two seconds does what one press does, and the hands ask for nothing else.
    #[test]
    fn a_button_that_stays_down_is_one_press() {
        let mut s = Sits::new(60.0, false, false);
        let mut d = Devices::default();
        let mut seen = 0;
        for n in 0..120 {
            let bind = |a| s.o.binds.get(a, oz_input::hands::map::Slot::Keys).unwrap();
            let all = [bind(Do::Use), bind(Do::Other)];
            if n == 0 { for b in all { d.press(b) } } else { d = Devices::default(); for b in all { d.hold(b) } }
            let i = to_body(&d, &s.o, s.play.game.as_mut().unwrap());
            seen += u32::from(i.tap) + u32::from(i.other);
        }
        assert_eq!(seen, 2);
    }
}

#[cfg(test)]
mod page_tests {
    use super::*;

    /// The map goes where the stick goes: north is up on it, and that is less.
    #[test]
    fn a_stick_moves_a_page_the_way_it_is_pushed() {
        assert!(down_a_page(Vec2::Y).y < -0.9 && down_a_page(Vec2::NEG_Y).y > 0.9);
        assert!(down_a_page(Vec2::X).x > 0.9 && down_a_page(Vec2::NEG_X).x < -0.9);
        assert_eq!(down_a_page(Vec2::splat(0.05)), Vec2::ZERO);
    }
}
