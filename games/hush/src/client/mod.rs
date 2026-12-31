//! What is seen, heard and pressed. The rules run at their own even pace, sixty steps to
//! the second, whatever the screen does; everything here only watches them and draws.

mod actors;
mod armour;
mod beings;
mod signs;
mod book;
pub mod cover;
mod dev;
mod ends;
mod eye;
mod friends;
mod garb;
mod hall;
mod heads;
mod lessons;
mod lod;
mod magazine;
pub mod icons;
mod manner;
mod models;
pub mod options;
mod portrait;
mod rays;
mod relics;
mod scene;
mod screen;
mod steel;
mod village;
mod watchers;
mod weather;
#[cfg(feature = "audio")]
mod sound;
mod stair;

use crate::net::{Door, Knock, Near, Visit};
use crate::sim::{
    Fx, Game, Input, Snd,
    map::Floor,
    game::{Door as DoorSeen, DoorAsk, STEP},
    menu::{Front, FrontDoes, FrontPage, Leave, MenuInput, With as Whose},
    save::{SLOTS, Save},
    town,
};
use bevy::{
    input::keyboard::{Key, KeyboardInput},
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use options::{RUN_ONCE, RUN_ONCE_ON_PAD, Do, Options, Panel, Said, Set};
use oz_engine::{clipboard, present::PresentPlugin, start::{EnginePlugin, present_mode, window_mode}};
use oz_net::rendezvous::Boards;
use oz_input::hands::{Bind, Devices, Direction, GatherInput, InputPlugin, Rumble, map::Slot, nav::Repeat, shape};

/// The evening, or the title before it.
#[derive(Resource)]
pub struct Play {
    pub game: Option<Game>,
    pub front: Front,
    pub panel: Panel,
    /// The magazine with everything in it, to be read at the front or in the middle of a game.
    pub guide: magazine::Guide,
    slot: usize,
    /// On a vigil: who they are in the story, to whom nothing happens meanwhile.
    own: Option<Save>,
    /// Friends come in by the one, or one is at a friend's by the other.
    pub door: Option<Door>,
    pub visit: Option<Visit>,
    near: Near,
    /// The town, for the title to go round.
    behind: Floor,
    owed: f32,
    /// Steps taken this frame, and how far the next one is along.
    pub steps: u32,
    pub between: f32,
    pub fx: Vec<Fx>,
    pub lessons: lessons::Lessons,
    /// What happened between frames, for the next one.
    later: Vec<Fx>,
    pub look: (f32, f32),
    ask: Input,
    pub black: f32,
    quit: bool,
    /// Seconds since it was last written down.
    kept: f32,
    /// For pictures: nothing moves by itself.
    pub still: bool,
    /// For pictures: only what is there. No marks, no words, no hands, and a better lamp.
    pub photo: bool,
    /// Somebody has seen enough of an entrance, and looks out of their own eyes again.
    pub seen_enough: bool,
}

impl Play {
    /// Whether a guardian has the picture to itself: the first time it is met, until it shouts;
    /// and when it ends.
    pub fn staged(&self) -> bool {
        use crate::{data::lords, sim::foe::Act};
        !self.seen_enough && self.game.as_ref().is_some_and(|g| !g.paused() && g.down.is_none() && g.dying.is_none() && (matches!(g.lord_shows(), Some((_, Act::Entrance, t, long)) if long > lords::MET && t < long - lords::SHOUT) || g.lord_ends().is_some()))
    }
}

impl Play {
    /// Whether something is read or set that is not part of the evening.
    pub fn aside(&self) -> bool {
        self.panel.open || self.guide.open
    }

    pub fn floor(&self) -> Option<&Floor> {
        Some(self.game.as_ref().map_or(&self.behind, |g| &g.floor))
    }

    fn new() -> Self {
        let dir = options::home();
        let slots = std::array::from_fn(|i| Save::read(&dir, i));
        Self {
            game: None, front: Front::new(slots), panel: Panel::default(), guide: magazine::Guide::default(), slot: 0, own: None, door: None, visit: None, near: Near::default(), behind: town::build(&Save::new("", 0, 0, 1)), owed: 0.0, steps: 0, between: 0.0, fx: Vec::new(), lessons: lessons::Lessons::default(), later: Vec::new(),
            look: (0.0, 0.0), ask: Input::default(), black: 1.0, quit: false, kept: 0.0, still: false, photo: dev::photo(), seen_enough: false,
        }
    }

    fn begin(&mut self, slot: usize, save: Save) {
        self.own = None;
        self.play(slot, Game::new(save));
    }

    /// An endless vigil, and which of all there could be.
    fn begin_vigil(&mut self, slot: usize, save: Save, run: u32) {
        let game = Game::vigil(&save, run);
        self.own = Some(save);
        self.play(slot, game);
    }

    fn play(&mut self, slot: usize, mut game: Game) {
        self.slot = slot;
        self.later = std::mem::take(&mut game.fx);
        self.look = (game.body.yaw, 0.0);
        self.game = Some(game);
        self.black = 1.0;
        self.keep();
    }

    fn open_door(&mut self) {
        match Door::open(Some(Boards::chosen())) {
            Ok(door) => self.door = Some(door),
            Err(error) => {
                warn!("Could not open the door: {error}");
                self.later.push(Fx::Note("THE DOOR WILL NOT OPEN. IS THE NETWORK THERE?".into()));
            }
        }
    }

    fn knock(&mut self, slot: usize, save: Save, to: &str) {
        self.slot = slot;
        // Someone new is written down before they go anywhere.
        if self.front.slots.get(slot).is_some_and(Option::is_none) {
            if let Err(error) = save.write(&options::home(), slot) {
                warn!("Could not save: {error}");
            }
            self.front.slots[slot] = Some(save.clone());
        }
        match Visit::knock(to, save, Boards::chosen()) {
            Ok(visit) => self.visit = Some(visit),
            Err(_) => self.front.shut("THERE IS NO SUCH DOOR.".into()),
        }
    }

    /// Back to the title, however it came to that.
    fn go_home(&mut self) {
        // What a guest found and had not picked up yet comes with them.
        if let (Some(visit), Some(game)) = (&mut self.visit, &mut self.game) {
            visit.settle_up(game);
            game.gather_up();
        }
        self.keep();
        (self.game, self.own, self.door, self.visit) = (None, None, None, None);
        (self.panel.open, self.guide.open) = (false, false);
        let dir = options::home();
        let old = std::mem::replace(&mut self.front, Front::new(std::array::from_fn::<_, SLOTS, _>(|i| Save::read(&dir, i))));
        (self.front.slot, self.front.last, self.front.code) = (old.slot, old.last, old.code);
        self.later = vec![Fx::Enter];
        self.black = 1.0;
    }

    /// Hears what friends said since the last frame.
    fn listen(&mut self) {
        if let (Some(door), Some(game)) = (&mut self.door, &mut self.game) {
            door.poll(game);
            game.door = DoorSeen { open: true, code: door.code(), invite: door.invite().is_some(), word: std::mem::take(&mut game.door.word), pings: door.pings() };
        }
        if let Some(visit) = &mut self.visit {
            let (knock, new) = visit.poll();
            if let Some(game) = new {
                self.game = Some(game);
                self.black = 1.0;
            }
            match knock {
                Knock::Waiting(word) => {
                    if !self.front.word.starts_with("THE LINE") {
                        self.front.word = word.into();
                    }
                    let reply = visit.reply().is_some();
                    if reply != self.front.reply {
                        (self.front.reply, self.front.at) = (reply, 0);
                    }
                }
                Knock::In => {}
                Knock::Shut(why) => {
                    let lost = visit.is_lost() && self.game.is_some();
                    if self.game.is_some() {
                        self.go_home();
                        self.front.who = self.front.slots[self.front.slot].clone().map(Box::new);
                        self.front.with = Whose::Guest;
                    }
                    self.visit = None;
                    self.front.shut(why);
                    // Nobody meant that. Back in, without having to ask.
                    if lost && let (Some(FrontDoes::Knock(slot, save, to)), _) = self.front.knock(self.front.last.clone()) {
                        self.front.word = "THE LINE WENT DEAD. GOING BACK IN...".into();
                        self.knock(slot, *save, &to);
                    }
                }
            }
        }
        if self.game.is_none() && self.front.page == FrontPage::Door {
            self.near.poll();
            self.front.doors.clone_from(&self.near.doors);
        }
    }

    /// What was asked for on the page about friends.
    fn mind_door(&mut self) {
        let Some(ask) = self.game.as_mut().and_then(|g| g.door_asks.take()) else { return };
        let mut word = String::new();
        match ask {
            DoorAsk::Open => self.open_door(),
            DoorAsk::GoTo(_) | DoorAsk::Give(_) | DoorAsk::Trade(_) => {}
            DoorAsk::Shut => {
                if let Some(game) = &mut self.game {
                    for id in game.ids().into_iter().filter(|id| *id != 0) {
                        game.part(id);
                    }
                    game.door = DoorSeen::default();
                }
                self.door = None;
            }
            DoorAsk::CopyCode | DoorAsk::CopyInvite => {
                let text = self.door.as_ref().and_then(|d| if ask == DoorAsk::CopyCode { d.code() } else { d.invite() });
                word = if text.is_some_and(|t| clipboard::copy(&t)) { "COPIED." } else { "THERE IS NOWHERE TO COPY IT TO." }.into();
            }
            DoorAsk::PasteReply => {
                let took = clipboard::paste().is_some_and(|t| self.door.as_mut().is_some_and(|d| d.accept_reply(&t)));
                word = if took { "THEY CAN COME IN NOW." } else { "THAT IS NOT A REPLY." }.into();
            }
            DoorAsk::SendHome(id) => {
                if let (Some(door), Some(game)) = (&mut self.door, &mut self.game) {
                    door.send_home(game, id);
                }
            }
        }
        if let Some(game) = &mut self.game {
            game.door.word = word;
        }
    }

    fn keep(&mut self) {
        self.kept = 0.0;
        if let Some(game) = &mut self.game {
            game.keep_body();
            // A guest writes down what they found, and their own story, not the host's.
            // Of a vigil only how deep they came is written down, and what they won.
            let save = match (&self.visit, &self.own) {
                (Some(visit), _) => visit.keep(game),
                (None, Some(own)) => own.after_the_vigil(&game.save),
                (None, None) => game.as_written(),
            };
            if let Err(error) = save.write(&options::home(), self.slot) {
                warn!("Could not save: {error}");
                self.later.push(Fx::Note("THE BOOK COULD NOT BE WRITTEN. NOTHING IS SAVED.".into()));
            }
        }
    }
}

pub fn run() {
    let o = Options::load();
    let mut app = App::new();
    app.add_plugins(EnginePlugin { vsync: o.on(Set::Vsync), fullscreen: o.on(Set::Full), ..EnginePlugin::new("HUSH") });
    app.configure_sets(PreUpdate, GatherInput.after(oz_shell::Deaf));
    app.add_plugins((PresentPlugin, InputPlugin));
    #[cfg(feature = "audio")]
    app.add_plugins(sound::SoundPlugin);
    app.insert_resource(ClearColor(Color::BLACK)).insert_resource(o).insert_resource(Play::new());
    app.init_resource::<rays::Rays>().init_resource::<lod::Worth>().init_resource::<scene::Stage>().init_resource::<eye::Eye>().init_resource::<watchers::Dread>().init_resource::<actors::Cast>().init_resource::<friends::Friends>().init_resource::<actors::Shines>().init_resource::<actors::Bits>().init_resource::<screen::Sheet>().init_resource::<portrait::Portrait>();
    app.add_systems(Startup, (eye::set_up, scene::set_up, weather::set_up, actors::set_up, portrait::set_up).chain());
    app.add_systems(PreUpdate, dev::drive.after(GatherInput));
    app.add_systems(Update, (
        scene::coarsen, eye::look, step, eye::stepped, scene::build, rays::fall, (scene::move_things, (actors::act, friends::walk).chain(), eye::take_up, eye::resize), (eye::see, watchers::watch, actors::bits).chain(), scene::shine, weather::blow, screen::draw, portrait::sit, (lod::weigh, lod::make, lod::choose).chain(), (window, leave),
    ).chain());
    app.run();
}

/// What the buttons say to a page.
fn to_page(d: &Devices, o: &Options, sheet: &screen::Sheet, letters: Option<Direction>, cursor: Option<Vec2>, moved: bool, tab: usize) -> MenuInput {
    let key = |k| d.hit(Bind::Key(k));
    let pad = |b| d.hit(Bind::Pad(b));
    // Letters walk through pages too, for those whose hand is already there.
    let step = d.nav.step.or(letters).map(|w| match w {
        Direction::Up => (0, -1),
        Direction::Down => (0, 1),
        Direction::Left => (-1, 0),
        Direction::Right => (1, 0),
    });
    let mut m = MenuInput { step, ..default() };
    if m.step.is_none() && d.scroll != 0.0 {
        m.step = Some((0, if d.scroll > 0.0 { -1 } else { 1 }));
    }
    m.accept = key(KeyCode::Enter) || key(KeyCode::Space) || key(KeyCode::KeyE) && tab == 0 || pad(GamepadButton::South);
    m.back = key(KeyCode::Escape) || key(KeyCode::Backspace) || pad(GamepadButton::East);
    m.alt = key(KeyCode::KeyX) || pad(GamepadButton::West);
    m.drop = key(KeyCode::KeyZ) || key(KeyCode::Delete) || pad(GamepadButton::North);
    m.tab = i32::from(key(KeyCode::KeyE) && tab > 0 || pad(GamepadButton::RightTrigger)) - i32::from(key(KeyCode::KeyQ) || pad(GamepadButton::LeftTrigger));
    m.close = o.binds.hit(d, Do::Pack) || o.binds.hit(d, Do::Map) || pad(GamepadButton::Start);
    if let Some(at) = cursor {
        let p = (at / sheet.size.max(1) as f32).as_ivec2();
        let inside = |r: &[i32; 4]| p.x >= r[0] && p.y >= r[1] && p.x < r[0] + r[2] && p.y < r[1] + r[3];
        let on = sheet.spots.iter().find(|(r, _)| inside(r)).map(|(_, i)| *i);
        let pressed = d.hit(Bind::Mouse(MouseButton::Left));
        if moved || pressed {
            m.point = on;
        }
        m.click = pressed && (on.is_some() || sheet.spots.is_empty() && sheet.columns.is_empty());
        if pressed && let Some((_, i)) = sheet.tabs.iter().find(|(r, _)| inside(r)) {
            m.tab = *i as i32 + 1 - tab as i32;
        }
        if pressed && let Some((_, i)) = sheet.columns.iter().find(|(r, _)| inside(r)) {
            m.section = Some(*i);
        }
    }
    m
}

/// Where someone was at the last two steps of the rules, to be drawn between them: the
/// picture comes round at other times than the rules do.
#[derive(Clone, Copy, Default)]
pub struct Glide {
    before: Vec2,
    after: Vec2,
}

impl Glide {
    pub fn at(at: Vec2) -> Self {
        Self { before: at, after: at }
    }

    pub fn to(&mut self, now: Vec2, steps: u32, between: f32) -> Vec2 {
        if steps > 0 {
            self.before = if steps == 1 { self.after } else { self.after.lerp(now, 0.5) };
            self.after = now;
            if self.before.distance(now) > 2.5 {
                self.before = now;
            }
        }
        self.before.lerp(self.after, between.clamp(0.0, 1.0))
    }
}

/// Evens out the clock. A screen shows pictures at an even pace, but the time between two of
/// them is measured a little long or a little short; walking by it would shiver.
#[derive(Default)]
struct Even {
    mean: f32,
    owed: f32,
}

impl Even {
    fn tick(&mut self, dt: f32) -> f32 {
        self.mean = if self.mean == 0.0 { dt } else { self.mean + (dt - self.mean) * 0.06 };
        // Something held the picture up: that is real, and is not spread about.
        if (dt - self.mean).abs() > self.mean * 0.4 {
            let all = dt + self.owed;
            self.owed = 0.0;
            return all.max(0.0);
        }
        self.owed += dt - self.mean;
        let back = self.owed * 0.08;
        self.owed -= back;
        self.mean + back
    }
}

/// What the buttons say to the delver.
fn to_body(d: &Devices, o: &Options) -> Input {
    let b = &o.binds;
    let hit = |a| b.hit(d, a);
    let held = |a| b.down(d, a);
    let axis = |plus, minus| f32::from(u8::from(held(plus))) - f32::from(u8::from(held(minus)));
    let keys = Vec2::new(axis(Do::East, Do::West), axis(Do::North, Do::South)).clamp_length_max(1.0);
    let stick = shape(o.sticks(d).0, o.part(Set::Dead));
    let wheel = d.scroll as i32;
    Input {
        walk: if stick.length() > keys.length() { stick } else { keys }, sprint: held(Do::Sprint), light: hit(Do::Light), light_held: held(Do::Light), heavy: hit(Do::Heavy),
        block: held(Do::Block), dodge: hit(Do::Dodge), act: hit(Do::Act), act_held: held(Do::Act), cast: hit(Do::Cast), item: hit(Do::Item), swap: hit(Do::Swap), art: hit(Do::Art), lamp: hit(Do::Lamp), lock: hit(Do::Lock),
        lock_step: 0, spell_step: i32::from(hit(Do::SpellNext)) - i32::from(hit(Do::SpellBack)) + wheel, item_step: i32::from(hit(Do::ItemNext)), pack: hit(Do::Pack), journal: hit(Do::Map),
        pause: hit(Do::Pause), ping: hit(Do::Ping), say: hit(Do::Say), ..Input::default()
    }
}

#[derive(Default)]
struct Flick {
    /// Pressed once, where once is enough.
    run: bool,
    block: bool,
    away: bool,
    mouse: f32,
    page: bool,
    even: Even,
    /// Until the next "look here" may be said.
    hush: f32,
    /// Since a pad last pointed: twice at once is something to say.
    twice: f32,
    letters: Repeat,
    /// Until the lock may be swept to the next one again.
    swept: f32,
    /// Seconds the button of the pack has been down, if it began over no page.
    asks: Option<f32>,
    /// The window was the one in front, and seconds since it came back.
    front: bool,
    back: f32,
}

/// Seconds the button of the pack is held for the map.
const MAP_HELD: f32 = 0.25;
/// Seconds after the window comes back in which a click is only that.
const COMES_BACK: f32 = 0.25;
/// Seconds between one sweep of the lock and the next.
const SWEEP_WAIT: f32 = 0.25;
/// Metres within which nobody has time for words.
const NO_TIME: f32 = 9.0;

#[allow(clippy::too_many_arguments)]
fn step(time: Res<Time>, d: Res<Devices>, mut o: ResMut<Options>, sheet: Res<screen::Sheet>, windows: Query<&Window, With<PrimaryWindow>>, mut typed: MessageReader<KeyboardInput>, mut play: ResMut<Play>, mut rumble: ResMut<Rumble>, mut flick: Local<Flick>) {
    let play = &mut *play;
    let dt = flick.even.tick(time.delta_secs().min(0.1));
    rumble.level = o.part(Set::Rumble);
    play.fx = std::mem::take(&mut play.later);
    play.steps = 0;
    play.black = (play.black - dt * 1.6).max(0.0);
    let cursor = windows.single().ok().and_then(|w| w.physical_cursor_position()).filter(|_| !d.is_pad());
    let moved = d.mouse.length() > 0.5;
    let letters = flick.letters.letters(&d, time.delta_secs());
    let front = windows.single().is_ok_and(|w| w.focused);
    let went = flick.front && !front;
    flick.back = if front && !flick.front { 0.0 } else { flick.back + dt };
    flick.front = front;
    let comes_back = flick.back < COMES_BACK;
    let text: Vec<Key> = typed.read().filter(|k| k.state.is_pressed()).map(|k| k.logical_key.clone()).collect();

    play.listen();
    if play.game.is_some() && play.visit.as_ref().is_some_and(|v| !v.is_ready()) {
        // Let in, and the floor is still on its way.
        play.black = 1.0;
        if let (Some(visit), Some(game)) = (&mut play.visit, &mut play.game) {
            visit.step(game, &Input::default());
            visit.flush();
            play.later.append(&mut game.fx);
            play.look = (game.body.yaw, 0.0);
        }
        return;
    }
    if play.panel.open {
        let m = to_page(&d, &o, &sheet, letters, cursor, moved, 1);
        let waited = play.panel.is_waiting();
        let said = Said { step: m.step, accept: m.accept || m.click, back: m.back || m.close, tab: m.tab, point: m.point, section: m.section };
        // Only what is changed is a change.
        if play.panel.step(said, o.bypass_change_detection(), &d) {
            o.set_changed();
            o.save();
            play.fx.push(Fx::Sound(Snd::Move, None));
        } else if m.step.is_some() {
            play.fx.push(Fx::Sound(Snd::Move, None));
        } else if (m.accept || m.back) && !waited {
            play.fx.push(Fx::Sound(if m.back { Snd::Back } else { Snd::Accept }, None));
        }
        meanwhile(play, &o, &mut rumble, dt);
        return;
    }
    if play.guide.open {
        let mut m = to_page(&d, &o, &sheet, letters, cursor, moved, 1);
        // The wheel turns pages; up and down are for what stands on them.
        let wheel = if d.nav.step.is_none() && letters.is_none() && d.scroll != 0.0 { d.scroll.signum() as i32 } else { 0 };
        if wheel != 0 {
            m.step = None;
        }
        // The other button goes back, but over the picture, which it takes hold of.
        let over = |at: [i32; 4]| cursor.is_some_and(|c| { let p = (c / sheet.size.max(1) as f32).as_ivec2(); p.x >= at[0] && p.y >= at[1] && p.x < at[0] + at[2] && p.y < at[1] + at[3] });
        m.back |= d.hit(Bind::Mouse(MouseButton::Right)) && !sheet.figure.as_ref().is_some_and(|f| over(f.at));
        m.click &= !comes_back;
        if let Some(sound) = play.guide.step(&m, wheel, sheet.wide_and_tall(), &|t| options::name_buttons(t, &o, &d), if play.still { 0.0 } else { dt }) {
            play.fx.push(Fx::Sound(sound, None));
        }
        meanwhile(play, &o, &mut rumble, dt);
        return;
    }

    let staged = play.staged();
    let Some(game) = &mut play.game else {
        let mut words = String::new();
        let mut erase = false;
        for k in text {
            match k {
                Key::Character(c) => words.push_str(&c),
                Key::Space => words.push(' '),
                Key::Backspace => erase = true,
                _ => {}
            }
        }
        let tab = play.front.view().tabs_open();
        let mut m = to_page(&d, &o, &sheet, letters, cursor, moved, tab);
        if matches!(play.front.page, FrontPage::Name | FrontPage::Door) {
            // Letters are letters here.
            m.back = d.hit(Bind::Key(KeyCode::Escape)) || d.hit(Bind::Pad(GamepadButton::East));
            m.accept = d.hit(Bind::Key(KeyCode::Enter)) || d.hit(Bind::Pad(GamepadButton::South));
            m.step = d.nav.step.map(|w| match w { Direction::Up => (0, -1), Direction::Down => (0, 1), Direction::Left => (-1, 0), Direction::Right => (1, 0) }).filter(|s| s.0 == 0 || play.front.page == FrontPage::Door);
            if play.front.page == FrontPage::Door && (d.down(Bind::Key(KeyCode::ControlLeft)) || d.down(Bind::Key(KeyCode::ControlRight))) {
                words.clear();
            }
        }
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |t| t.as_nanos() as u64);
        let (mut does, mut sound) = play.front.step(&m, &words, erase, seed);
        let pastes = play.front.page == FrontPage::Door && (d.down(Bind::Key(KeyCode::ControlLeft)) || d.down(Bind::Key(KeyCode::ControlRight))) && d.hit(Bind::Key(KeyCode::KeyV));
        if pastes || does == Some(FrontDoes::Paste) {
            (does, sound) = play.front.pasted(&clipboard::paste().unwrap_or_default());
        }
        if let Some(sound) = sound {
            play.fx.push(Fx::Sound(sound, None));
        }
        match does {
            Some(FrontDoes::Play(slot, save, with)) => {
                play.begin(slot, *save);
                if with == Whose::Host {
                    play.open_door();
                    if let Some(game) = &mut play.game {
                        // Over the opening words, so the code is the first thing there is.
                        game.open(crate::sim::menu::Page::Party);
                    }
                }
            }
            Some(FrontDoes::Vigil(slot, save, with)) => {
                play.begin_vigil(slot, *save, seed as u32 ^ (seed >> 32) as u32);
                if with == Whose::Host {
                    play.open_door();
                    if let Some(game) = &mut play.game {
                        game.open(crate::sim::menu::Page::Party);
                    }
                }
            }
            Some(FrontDoes::Knock(slot, save, to)) => play.knock(slot, *save, &to),
            Some(FrontDoes::Leave) => play.visit = None,
            Some(FrontDoes::Copy) => {
                clipboard::copy(&play.visit.as_ref().and_then(Visit::reply).unwrap_or_default());
            }
            Some(FrontDoes::Paste) => {}
            Some(FrontDoes::Erase(slot)) => {
                // A forgotten delver is put aside, not burned: the last one can be had back by hand.
                let path = Save::path(&options::home(), slot);
                if let Err(error) = std::fs::rename(&path, path.with_extension("forgotten")) {
                    warn!("Could not forget a delver: {error}");
                }
            }
            Some(FrontDoes::Settings) => play.panel.show(),
            Some(FrontDoes::Guide) => play.guide.show(),
            Some(FrontDoes::Quit) => play.quit = true,
            None => {}
        }
        return;
    };

    let mut new = to_body(&d, &o);
    // On a pad the button of the pack is that of the map too, for whoever holds it down: so the
    // pack waits to be let go of.
    if o.binds.get(Do::Map, Slot::Pad).is_none() && d.is_pad() && !game.paused() {
        let down = o.binds.down(&d, Do::Pack);
        let was = flick.asks;
        flick.asks = match (was, down) {
            (_, false) => None,
            (None, true) if new.pack => Some(0.0),
            (None, true) => None,
            (Some(t), true) => Some(t + dt),
        };
        new.pack = !down && was.is_some_and(|t| t < MAP_HELD);
        new.journal |= down && was.is_some_and(|t| t < MAP_HELD) && flick.asks.is_some_and(|t| t >= MAP_HELD);
    }
    if o.n(Set::RunHolds) == RUN_ONCE || o.n(Set::RunHolds) == RUN_ONCE_ON_PAD && d.is_pad() {
        flick.run = (flick.run != o.binds.hit(&d, Do::Sprint)) && new.walk.length() > 0.3;
        new.sprint = flick.run;
    }
    // (Not while the same button does something to a page.)
    if o.on(Set::BlockHolds) && !game.paused() {
        flick.block = (flick.block != o.binds.hit(&d, Do::Block)) && !new.light && !new.heavy && !new.dodge;
        new.block = flick.block;
    }
    // On a pad there is no button to spare, so the one that uses things points at them when
    // there is nothing here to use.
    flick.hush = (flick.hush - dt).max(0.0);
    let free = d.is_pad() && new.act && !game.paused() && game.prompt().is_none() && game.fallen_near().is_none() && game.hurt_near().is_none();
    flick.twice += dt;
    if free {
        let busy = game.foes.iter().any(|f| f.alive() && f.awake() && !f.practice() && f.at.distance(game.body.at) < NO_TIME);
        new.say |= flick.twice < 0.4 && !busy;
        flick.twice = 0.0;
    }
    new.ping |= free && !new.say;
    new.ping &= flick.hush <= 0.0 && !game.others.is_empty() && !game.paused();
    if new.ping {
        flick.hush = 0.7;
    }
    game.rules = crate::sim::game::Rules { harm: [0.45, 0.72, 1.0, 1.4][o.n(Set::Hard) as usize], window: o.part(Set::Window), fright: o.n(Set::Fright) as u8 };
    if game.body.lock.is_some() {
        // A flick of the stick, or a sweep of the mouse, looks to the next one.
        let x = o.sticks(&d).1.x;
        flick.mouse = (flick.mouse + d.mouse.x) * (-8.0 * dt).exp();
        if x.abs() > 0.6 && !flick.away {
            (new.lock_step, flick.away) = (x.signum() as i32, true);
        } else if flick.mouse.abs() > 260.0 && flick.swept <= 0.0 {
            (new.lock_step, flick.mouse, flick.swept) = (flick.mouse.signum() as i32, 0.0, SWEEP_WAIT);
        }
        flick.swept -= dt;
        if x.abs() < 0.3 {
            flick.away = false;
        }
    } else {
        flick.mouse = 0.0;
    }
    let tab = game.view().map_or(0, |v| v.tabs_open());
    new.menu = to_page(&d, &o, &sheet, letters, cursor, moved, tab);
    if comes_back {
        // The click that brought the window back was meant for the window.
        (new.light, new.heavy, new.lock, new.menu.click) = (false, false, false, false);
    }
    // Alone, nothing goes on behind somebody's back.
    new.pause |= went && game.alone() && !game.paused() && game.dying.is_none();
    let ends = game.lord_ends().map(|(_, t)| t);
    if !matches!(game.lord_shows(), Some((_, crate::sim::foe::Act::Entrance, ..))) && ends.is_none() {
        play.seen_enough = false;
    } else if staged {
        // Nobody walks about while they cannot see where; any of these is enough of it.
        let enough = new.light || new.heavy || new.dodge || new.act || new.cast;
        new = Input { yaw: new.yaw, pitch: new.pitch, pause: new.pause, menu: new.menu, ..Input::default() };
        if enough && ends.or(game.lord_shows().map(|(_, _, t, _)| t)).is_some_and(|t| t > crate::data::lords::HEARD_OUT) {
            play.seen_enough = true;
            if !game.away {
                game.hurry_on();
            }
        }
    }
    let used = new.act && !game.paused() && game.prompt().is_some();
    let pointed = new.ping;
    let mut ask = play.ask.then(new);
    (ask.yaw, ask.pitch) = play.look;
    ask = go_on(play, dt, ask, &mut flick.page);
    play.ask = ask;
    play.between = play.owed / STEP;
    let Some(game) = &mut play.game else { return };
    let had = play.lessons.shown().is_some_and(|l| l.3);
    if play.lessons.step(game, o.bypass_change_detection(), used, pointed, dt) {
        o.set_changed();
        o.save();
    }
    if !had && play.lessons.shown().is_some_and(|l| l.3) {
        play.fx.push(Fx::Sound(Snd::Accept, None));
    }
    if game.settings {
        game.settings = false;
        play.panel.show();
    }
    if game.guide {
        game.guide = false;
        play.guide.show();
    }
    afterwards(play, &o, &mut rumble, dt);
}

/// What goes on behind the settings and the guide.
fn meanwhile(play: &mut Play, o: &Options, rumble: &mut Rumble, dt: f32) {
    if play.game.is_none() {
        return;
    }
    play.steps = 1;
    // Friends do not stand still because one of them is reading.
    if play.door.is_some() || play.visit.is_some() {
        go_on(play, dt, Input { yaw: play.look.0, pitch: play.look.1, ..Input::default() }, &mut false);
        play.between = play.owed / STEP;
        afterwards(play, o, rumble, dt);
    }
}

/// What follows from the steps that were just made: what is felt in the hand, what is
/// written down, and whether it is over.
fn afterwards(play: &mut Play, o: &Options, rumble: &mut Rumble, dt: f32) {
    play.mind_door();
    let Some(game) = &mut play.game else { return };
    // Whatever happens to the machine or the line, not much is lost.
    play.kept += dt;
    let due = play.kept > 60.0 && game.dying.is_none();
    let (left, saved) = (game.leave, due || play.fx.contains(&Fx::Saved) || play.fx.contains(&Fx::Enter));
    for fx in &play.fx {
        if let Fx::Rumble(heavy, light, secs) = fx {
            rumble.kick(*heavy, *light, *secs);
        }
    }
    if o.on(Set::Feel) && !game.paused() {
        // The last moment to do something about it is felt, whichever way one is looking.
        let me = game.me;
        let near = |f: &crate::sim::foe::Foe| match f.state {
            crate::sim::foe::State::Wind { t, long, .. } if f.whom == me && f.at.distance(game.body.at) < 7.0 => Some(long - t),
            _ => None,
        };
        let soon = game.foes.iter().filter_map(near).any(|left| (0.16..0.16 + STEP * 1.5).contains(&left));
        if soon {
            rumble.kick(0.0, 0.42, 0.05);
        }
        let left = game.body.life / game.body.max_life;
        let beat = (game.time * 1.5).fract();
        if left < 0.28 && game.down.is_none() && beat < STEP * 1.5 * 1.5 {
            rumble.kick(0.34, 0.0, 0.09);
        }
    }
    if let Some(to) = left {
        play.go_home();
        play.quit = to == Leave::Game;
    } else if saved {
        play.keep();
    }
}

/// As many steps as are owed. Gives back what is still held, for the next.
fn go_on(play: &mut Play, dt: f32, mut ask: Input, page: &mut bool) -> Input {
    let Some(game) = &mut play.game else { return ask };
    play.owed += if play.still { 0.0 } else { dt };
    // A slow machine is played slowly, not in leaps.
    play.owed = play.owed.min(STEP * 6.0);
    while play.owed >= STEP {
        play.owed -= STEP;
        let paused = game.paused();
        if paused != *page {
            // The button that opened or shut a page is not also a blow.
            *page = paused;
            ask = Input { walk: ask.walk, yaw: ask.yaw, pitch: ask.pitch, block: ask.block, sprint: ask.sprint, ..Input::default() };
        }
        match (&mut play.door, &mut play.visit) {
            (Some(door), _) => door.step(game, &ask),
            (_, Some(visit)) => visit.step(game, &ask),
            _ => game.step(&ask),
        }
        play.steps += 1;
        play.fx.append(&mut game.fx);
        // Said once; what is held goes on.
        ask = Input { walk: ask.walk, yaw: ask.yaw, pitch: ask.pitch, block: ask.block, sprint: ask.sprint, light_held: ask.light_held, act_held: ask.act_held, ..Input::default() };
        if play.fx.contains(&Fx::Enter) {
            play.black = 1.0;
            play.owed = 0.0;
        }
    }
    if let Some(door) = &mut play.door {
        door.flush();
    }
    if let Some(visit) = &mut play.visit {
        visit.flush();
    }
    ask
}

/// The mouse belongs to the eyes in play, and to the page when there is one.
fn window(play: Res<Play>, o: Res<Options>, d: Res<Devices>, mut windows: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>) {
    let Ok((mut w, mut cursor)) = windows.single_mut() else { return };
    let playing = play.game.as_ref().is_some_and(|g| !g.paused()) && !play.aside() && w.focused;
    let grab = if playing { if cfg!(target_os = "linux") || cfg!(target_os = "macos") { CursorGrabMode::Locked } else { CursorGrabMode::Confined } } else { CursorGrabMode::None };
    let shown = !playing && !d.is_pad();
    if cursor.grab_mode != grab {
        cursor.grab_mode = grab;
    }
    if cursor.visible != shown {
        cursor.visible = shown;
    }
    if playing && grab == CursorGrabMode::Confined {
        let middle = Vec2::new(w.width(), w.height()) / 2.0;
        w.set_cursor_position(Some(middle));
    }
    if o.is_changed() {
        let mode = window_mode(o.on(Set::Full));
        if w.mode != mode {
            w.mode = mode;
        }
        let present = present_mode(o.on(Set::Vsync));
        if w.present_mode != present {
            w.present_mode = present;
        }
    }
}

fn leave(mut play: ResMut<Play>, mut closing: MessageReader<bevy::window::WindowCloseRequested>, mut leaves: MessageWriter<oz_shell::Leave>) {
    if closing.read().next().is_some() {
        // Friends are told, rather than left to wonder.
        play.go_home();
    }
    if std::mem::take(&mut play.quit) {
        leaves.write(oz_shell::Leave::Home);
    }
}

#[cfg(test)]
mod even {
    use super::*;

    /// Walking at one pace looks like one pace, however the pictures fall between the steps.
    #[test]
    fn what_walks_evenly_is_seen_to() {
        for hz in [48.0f32, 60.0, 75.0, 144.0] {
            let (mut even, mut glide) = (Even::default(), Glide::default());
            let (mut owed, mut at, mut real, mut told) = (0.0f32, Vec2::ZERO, 0.0f32, 0.0f32);
            let mut was = Vec2::ZERO;
            for i in 0..900 {
                // The clock is a tenth out, one way and the other.
                let dt = 1.0 / hz * (1.0 + 0.1 * (i as f32 * 2.3).sin());
                let t = even.tick(dt);
                (real, told, owed) = (real + dt, told + t, owed + t);
                let mut steps = 0;
                while owed >= STEP {
                    owed -= STEP;
                    at.x += 4.0 * STEP;
                    steps += 1;
                }
                let seen = glide.to(at, steps, owed / STEP);
                let pace = (seen.x - was.x) * hz;
                assert!(i < 200 || (pace - 4.0).abs() < 0.35, "{hz} a second: {pace}");
                was = seen;
            }
            assert!((real - told).abs() < 0.03, "no time is lost");
        }
    }
}
