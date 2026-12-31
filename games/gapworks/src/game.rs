//! The whole game as plain data plus one list of things a player can do (`Act`). Buttons,
//! keys, sticks and tests all go through `Game::act`; the screen is drawn from what is here.

use crate::{
    bench::{Bench, Note, Tool},
    controls::{self, Controls, Job, SLOTS},
    net::{Match, Online, Phase, Say},
    maker::{Make, Maker, OWN, next_place},
    play::{Pilot, Play, Trace, may_start},
    save::{self, Kind as RowKind, Settings, Story},
    tutor,
};
use bevy::prelude::Resource;
use bevy::math::Vec3;
use oz_brick::levels::puzzles;
use oz_brick::{
    build::{Build, Finish, PartId, Source},
    catalog::def,
    control::{CHANNELS, Channel, Ctl, Mode as ChannelMode, Pad},
    level::Level,
    fighters,
    level::Sport,
    levels::{self, custom::{Kind, Plan}},
    racers,
    part::{Family, Material},
    sim::Event,
};
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Screen {
    Title,
    Slots,
    Story,
    Levels,
    Bench,
    Drive,
    Pause,
    Results,
    Garage,
    Settings,
    Controller,
    Handbook,
    Online,
    Room,
    Confirm,
    Typing,
    NewParts,
    Credits,
    /// Levels of the player's own, and the editor.
    Makers,
    Maker,
    /// Racing, battles, gold rush and so on, against robots.
    Games,
    /// Who came where.
    Standings,
    /// Levels with a rule or an obstacle of their own.
    Puzzles,
    /// Ready-made pieces for the workbench.
    Pieces,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Story,
    Creative,
    Online,
}

pub fn is_puzzle(level: usize) -> bool {
    level.checked_sub(puzzles::FIRST).is_some_and(|i| i < puzzles::all().len())
}

/// What the typed text is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    BuildName,
    SaveAs,
    PlayerName,
    ChannelName(u8),
    JoinCode,
    FindPart,
    LevelName,
    Chat,
    PieceName,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slide {
    Row(usize),
    Gain(usize),
    Tune(PartId),
    Snap(u8),
    Slack(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dev {
    Panel,
    Unlock,
    WinLevel,
    Pause,
    Step,
    Hop,
    Skip,
    Autopilot,
    LoadWinner(u8),
    Stars,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    None,
    Go(Screen),
    Back,
    Quit,
    Ask(&'static str, Box<Act>),
    Yes,
    // Story
    Slot(usize),
    EraseSlot(usize),
    Creative,
    Level(usize),
    Begin,
    // Bench
    Tool(Tool),
    Drawer(Family),
    Part(u16),
    Colour([u8; 3]),
    Brush,
    Material(Option<Material>),
    Finish(Finish),
    Picture(u8),
    Turn(usize, i32),
    Mirror,
    /// Front and back too.
    MirrorEnds,
    /// The mirror line by half studs, or through a part.
    MoveMiddle(i32),
    MiddleHere,
    /// What is missing on the other side.
    Fill,
    Again,
    Flipped(usize),
    Shove(bevy::math::IVec3),
    Resize(i32),
    /// Look from the front, the side or above.
    See(u8),
    Piece(usize),
    OwnPiece(usize),
    ErasePiece(usize),
    Undo,
    Redo,
    /// Shows or hides every step of the machine or level, with all its branches.
    History,
    /// To one of those steps.
    Travel(u64),
    /// Removes the part or piece under the pointer.
    RemoveHere,
    Copy,
    Paste,
    Duplicate,
    Lift,
    Delete,
    SelectAll,
    SelectJoined,
    Select(PartId),
    Centre,
    Clear,
    Colours,
    Focus,
    Help,
    // Wiring
    Channel(u8),
    Reverse(usize),
    Unwire(usize),
    Listen(u8, bool),
    Assign(Ctl),
    ChannelMode(u8),
    ChannelClear(u8),
    ChannelSwap(u8),
    // Runs
    Test,
    Retry,
    /// From the starting mat, checkpoints or not.
    Afresh,
    ToBench,
    Next,
    Camera,
    Watch,
    TakeWinner,
    Starter,
    // Garage
    Save,
    Load(usize),
    Erase(usize),
    Share(usize),
    /// A saved machine onto the one on the bench, instead of in its place.
    Attach(usize),
    /// A saved machine to everybody in the room.
    Send(usize),
    ShareThis,
    SharePiece(usize),
    /// Keeps a blueprint somebody in the room shared.
    KeepGift(usize),
    Import,
    // Settings
    Tab(usize),
    Flip(usize),
    Cycle(usize, i32),
    Slide(Slide, f32),
    Nudge(Slide, i32),
    BindKey(Ctl),
    /// Waits for a new key, mouse button or controller button for a job.
    BindJob(Job, usize),
    ClearJob(Job),
    ResetJob(Job),
    /// Which of the lists of keys is shown: 0 is the machine's own.
    KeyPage(usize),
    Defaults,
    // Typing
    Type(Field),
    Letter(char),
    Rub,
    Shift,
    Enter,
    PasteText,
    // Handbook and lessons
    Page(usize),
    Example(usize),
    SkipLesson,
    Lesson,
    // Together
    Host,
    Join,
    Rule(u8, i32),
    StartMatch,
    Ready,
    Cheer(u8),
    Leave,
    CopyCode,
    /// Race robots, without the internet.
    Robots,
    /// Fight them.
    Battle,
    /// Which game is looked at on the games screen, and how it is played.
    Sport(Sport),
    Ride(i32),
    Rivals(i32),
    Skill(i32),
    Laps(i32),
    /// Straight into it.
    Quick,
    /// First to the workbench.
    BuildForIt,
    /// A room for friends where this is played.
    WithFriends,
    /// A ready-made racer on the bench.
    Racer(usize),
    /// A ready-made robot on the bench.
    Fighter(usize),
    Robot,
    Kick(u64),
    /// The host puts up one of their own levels.
    Homemade(usize),
    Surprise,
    Paint(u8),
    ToLobby,
    /// Look at the next machine, once yours is done.
    Spectate,
    Rejoin,
    /// Straight on with the last story.
    Continue,
    Make(Make),
    Dev(Dev),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Snd {
    Hover,
    Press,
    Back,
    Refuse,
    Place,
    Remove,
    Turn,
    Paint,
    Wire,
    Hit(f32),
    Splash,
    Button,
    Hook,
    Rocket,
    Kick,
    Spark(f32),
    Break,
    Out,
    Shot(Vec3),
    Zap(Vec3),
    Win,
    Fall,
    Star(u8),
    Coin,
    Boost,
    Goal,
    Whistle,
    Unlock,
    Count,
    Go,
}

pub struct Result {
    pub stars: u8,
    pub time: f32,
    pub parts: usize,
    pub better: bool,
    /// The best time before this one, and whether this beat it.
    pub before: Option<f32>,
    pub shown: f32,
    pub watched: bool,
    /// Gold studs found, and how many there are.
    pub coins: (usize, usize),
}

/// A word that jumps out of the fight at `at`.
pub struct Pop { pub at: Vec3, pub say: &'static str, pub big: f32, pub colour: u32, pub age: f32, pub life: f32, pub lean: f32 }

#[derive(Resource)]
pub struct Game {
    pub screens: Vec<Screen>,
    pub mode: Mode,
    pub settings: Settings,
    pub stories: Vec<Option<Story>>,
    pub current: Option<usize>,
    pub creative: Bench,
    pub puzzles: std::collections::BTreeMap<String, save::Puzzle>,
    pub bench: Bench,
    pub garage: Vec<Build>,
    pub level: usize,
    pub play: Option<Play>,
    /// The machine driving about behind the title.
    pub demo: Option<Play>,
    pub result: Option<Result>,
    pub best: HashMap<usize, Trace>,
    /// The game picked on the games screen, whose machine is taken (0: the one on the bench),
    /// and whether the workbench was left out.
    pub sport: Sport,
    pub ride: usize,
    quick: bool,
    /// Seconds of driving the wrong way round.
    pub wrong: f32,
    /// What the table last showed.
    stood: (Vec<u8>, usize),
    pub tries: u32,
    pub online: Option<Online>,
    pub plans: Vec<Plan>,
    pub maker: Maker,
    /// The player's own level being played, when `level` is `OWN`.
    pub course: Option<Arc<Level>>,
    /// Goes up with every version of it.
    stage: usize,
    /// The place in `proven::all` of a machine that wins it.
    winner: Option<usize>,
    /// Playing to try out what is in the editor.
    pub trying: bool,
    pub ask: Option<(&'static str, Act)>,
    pub field: Field,
    pub text: String,
    pub capitals: bool,
    pub tab: usize,
    pub page: usize,
    pub listen: Option<(u8, bool)>,
    /// Wait until everything is let go before listening.
    pub armed: bool,
    pub bind: Option<Ctl>,
    /// The job and slot that waits for a key.
    pub hear: Option<(Job, usize)>,
    pub key_page: usize,
    /// The history is open beside the bench or the course.
    pub history: bool,
    /// `settings.jobs`, ready to be asked.
    pub controls: Controls,
    pub lesson: Option<usize>,
    pub looked: f32,
    pub find: String,
    pub toasts: Vec<(String, f32)>,
    pub sounds: Vec<(Snd, Option<Vec3>)>,
    pub fresh: Vec<u16>,
    /// The scene, HUD and menus are redrawn when this changes.
    pub version: u64,
    pub plays: u64,
    pub quit: bool,
    pub dev: bool,
    pub dev_panel: bool,
    pub shake: f32,
    /// Words that jump out of a fight, and how red the edges are after being hurt.
    pub pops: Vec<Pop>,
    pub hurt: f32,
    /// How long the machine being looked at has been out.
    pub lying: f32,
    pub focus: bool,
    /// Where to look at the bench from, once.
    pub see: Option<u8>,
    /// Pieces the player kept.
    pub pieces: Vec<Build>,
    pub camera: u8,
    pub pad: Pad,
    pub palette: bool,
    pub clock: f32,
    saved: u64,
    since_save: f32,
    slide: Option<Slide>,
    since_slide: f32,
    online_level: usize,
    pub countdown: i32,
    clip: String,
    /// Parts picked lately, newest first.
    last_best: Option<f32>,
    heard: usize,
    pub recent: Vec<u16>,
    /// Whose machine is watched in a round, when not one's own.
    pub watching: Option<usize>,
}

impl Game {
    pub fn new(settings: Settings) -> Self {
        let (camera, controls) = (settings.camera, Controls::of(&settings));
        Self {
            sport: Sport::Laps, ride: 1, quick: false, wrong: 0.0, stood: Default::default(),
            screens: vec![Screen::Title], mode: Mode::Story, settings, stories: (0..save::SLOTS).map(save::load_story).collect(), current: None,
            puzzles: save::load_puzzles(),
            creative: { let mut b = Bench::default(); if let Some(last) = save::load_creative() { b.build = last } b }, bench: Bench::default(), garage: save::load_garage(), level: 1, play: None, demo: None, result: None, best: HashMap::new(), tries: 0, online: None, plans: save::load_plans(), maker: Maker::default(), course: None, stage: OWN, winner: None, trying: false,
            ask: None, field: Field::BuildName, text: String::new(), capitals: true, tab: 0, page: 0, listen: None, armed: false, bind: None, hear: None, key_page: 0, history: false, controls, lesson: None, looked: 0.0, find: String::new(), toasts: Vec::new(), sounds: Vec::new(),
            fresh: Vec::new(), version: 1, plays: 0, quit: false, dev: false, dev_panel: false, shake: 0.0, pops: Vec::new(), hurt: 0.0, lying: 0.0, focus: false, see: None, pieces: save::load_pieces(), camera, pad: Pad::default(), palette: false, clock: 0.0, saved: 0, since_save: 0.0, slide: None, since_slide: 1.0,
            online_level: 0, countdown: 0, clip: String::new(), last_best: None, heard: 0, recent: Vec::new(), watching: None,
        }
    }

    pub fn screen(&self) -> Screen {
        *self.screens.last().unwrap_or(&Screen::Title)
    }

    /// The level that would be driven now.
    pub fn here(&self) -> &Level {
        match &self.course { Some(l) if self.level == OWN => l, _ => levels::number(self.level) }
    }

    pub fn making(&self) -> bool {
        self.screen() == Screen::Maker
    }

    /// The pointer builds, rather than walking menus.
    pub fn building(&self) -> bool {
        self.screen() == Screen::Bench
    }

    pub fn driving(&self) -> bool {
        self.screen() == Screen::Drive
    }

    pub fn slot(&self) -> Option<&Story> {
        self.stories.get(self.current?)?.as_ref()
    }

    fn slot_mut(&mut self) -> Option<&mut Story> {
        self.stories.get_mut(self.current?)?.as_mut()
    }

    pub fn say(&mut self, text: impl Into<String>) {
        let text = text.into();
        // A setting stepped through says only where it is now.
        let head = text.split_once(": ").map(|t| t.0.to_string());
        self.toasts.retain(|t| t.0 != text && head.as_ref().is_none_or(|h| t.0.split_once(": ").is_none_or(|t| t.0 != h)));
        self.toasts.push((text, 4.0));
        if self.toasts.len() > 4 { self.toasts.remove(0); }
        self.version += 1;
    }

    pub fn sound(&mut self, s: Snd) {
        self.sounds.push((s, None));
    }

    fn go(&mut self, s: Screen) {
        if self.screen() != s {
            self.screens.push(s);
        }
        (self.listen, self.bind, self.hear) = (None, None, None);
        self.version += 1;
    }

    /// Straight to a screen, with nothing but the title behind it.
    fn jump(&mut self, path: &[Screen]) {
        self.screens = std::iter::once(Screen::Title).chain(path.iter().copied()).collect();
        (self.listen, self.bind, self.hear) = (None, None, None);
        self.version += 1;
    }

    fn back(&mut self) {
        if self.listen.take().is_some() | self.bind.take().is_some() | self.hear.take().is_some() {
            self.version += 1;
            return;
        }
        match self.screen() {
            Screen::Title => return self.act(Act::Ask("Leave the game?", Box::new(Act::Quit))),
            Screen::Bench => {
                if self.palette || self.bench.cancel() || !self.bench.selected.is_empty() {
                    self.palette = false;
                    self.bench.selected.clear();
                    self.version += 1;
                    return;
                }
                return self.go(Screen::Pause);
            }
            Screen::Drive if self.trying => return self.act(Act::ToBench),
            Screen::Drive => return self.go(Screen::Pause),
            Screen::Maker => {
                if self.maker.cancel() { return }
                if !self.maker.saved { self.make(Make::Save) }
                self.maker.halt();
            }
            Screen::Results => return self.act(Act::ToBench),
            Screen::Standings => return self.act(Act::Go(Screen::Games)),
            Screen::Room => return self.act(Act::Ask("Leave the room?", Box::new(Act::Leave))),
            Screen::Settings => save::save_settings(&self.settings),
            Screen::Confirm => self.ask = None,
            Screen::NewParts => self.fresh.clear(),
            _ => {}
        }
        self.screens.pop();
        self.version += 1;
    }

    pub fn save(&mut self) {
        if self.mode == Mode::Story {
            let build = self.bench.kept().clone();
            if let Some(i) = self.current && let Some(s) = self.stories[i].as_mut() {
                s.bench = Some(build);
                save::save_story(i, s);
            }
        }
        if self.mode == Mode::Creative {
            if is_puzzle(self.level) {
                self.puzzles.entry(levels::number(self.level).name.to_string()).or_default().build = Some(self.bench.kept().clone());
                save::save_puzzles(&self.puzzles);
            } else {
                self.creative.build = self.bench.kept().clone();
                save::save_creative(&self.creative.build);
            }
        }
        self.saved = self.bench.version;
        self.since_save = 0.0;
    }

    /// Another level in creative mode. Every puzzle has a workbench of its own, so what stands
    /// on the bench is put away and fetched where one begins or ends.
    fn move_to(&mut self, n: usize) {
        if n == self.level { return }
        let swap = self.mode == Mode::Creative && (is_puzzle(n) || is_puzzle(self.level));
        if swap { self.save() }
        self.level = n;
        self.tries = 0;
        if swap {
            let mine = if is_puzzle(n) { self.puzzles.get(levels::number(n).name.as_ref()).and_then(|p| p.build.clone()) } else { Some(self.creative.build.clone()).filter(|b| !b.parts.is_empty()) };
            self.open_bench(mine.unwrap_or_else(|| Bench::default().build));
        }
    }

    /// Parts with `unlock` up to this are in the drawers.
    fn owned(&self) -> u8 {
        match self.mode {
            Mode::Creative => u8::MAX,
            Mode::Story => self.slot().map_or(0, Story::cleared),
            Mode::Online => self.online.as_ref().map_or(0, |o| crate::net::parts_level(&o.room).saturating_sub(1)),
        }
    }

    fn open_bench(&mut self, build: Build) {
        self.play = None;
        self.result = None;
        self.bench.open(build);
        self.bench.owned = self.owned();
        self.saved = self.bench.version;
    }

    fn about_mirror(&mut self, on: bool) {
        if on { self.say(if self.bench.build.parts.is_empty() { "Your first part will be the middle" } else { "The yellow line is the middle of your machine" }) }
    }

    fn note(&mut self, n: Note) {
        match n {
            Note::OneSided => { self.note(Note::Placed); self.say("The other side has nothing to hold on to there. Is the yellow line in the middle?") }
            Note::Loose => { self.note(Note::Placed); self.say("Both its halves touch there, so it is not held. Turn it, or put it on something else too.") }
            Note::Placed => { self.sound(Snd::Place); if let Some(s) = self.slot_mut() { s.placed += 1 } }
            Note::Removed => self.sound(Snd::Remove),
            Note::Clicked => self.sound(if self.bench.tool == Tool::Wire { Snd::Wire } else { Snd::Press }),
            Note::Painted => self.sound(Snd::Paint),
            Note::Refused(why) => { self.sound(Snd::Refuse); self.say(why) }
        }
        self.version += 1;
    }

    pub fn click(&mut self, add: bool, sample: bool) {
        let n = self.bench.click(add, sample);
        self.note(n);
    }

    // ------------------------------------------------------------------------ doing

    pub fn act(&mut self, act: Act) {
        self.version += 1;
        match act {
            Act::None => {}
            // The controller lives in the wiring panel.
            Act::Go(Screen::Controller) => { self.sound(Snd::Press); if self.screens.contains(&Screen::Bench) { while self.screen() != Screen::Bench { self.screens.pop(); } } self.bench.use_tool(Tool::Wire) }
            Act::Go(Screen::Games) => {
                self.sound(Snd::Press);
                if self.mode != Mode::Creative || !self.screens.contains(&Screen::Bench) && self.bench.build.parts.is_empty() { self.act(Act::Creative) }
                self.play = None;
                self.result = None;
                self.quick = false;
                if self.bench.build.receiver().is_none() && self.ride == 0 { self.ride = 1 }
                if !levels::places(self.sport).contains(&self.level) { self.move_to(levels::places(self.sport)[0]) }
                self.jump(&[Screen::Games]);
            }
            Act::Go(Screen::Puzzles) => {
                self.sound(Snd::Press);
                if self.mode != Mode::Creative { self.act(Act::Creative) }
                self.trying = false;
                self.play = None;
                self.result = None;
                if !is_puzzle(self.level) {
                    // The first one not solved yet.
                    let next = puzzles::all().iter().position(|l| self.puzzles.get(l.name.as_ref()).is_none_or(|p| p.stars == 0)).unwrap_or(0);
                    self.move_to(puzzles::FIRST + next);
                }
                self.jump(&[Screen::Puzzles]);
            }
            Act::Go(s) => { self.sound(Snd::Press); self.go(s) }
            Act::Back => { self.sound(Snd::Back); self.back() }
            Act::Quit => { if !self.maker.saved && self.screens.contains(&Screen::Maker) { self.act(Act::Make(crate::maker::Make::Save)) } self.save(); save::save_settings(&self.settings); self.online = None; self.quit = true }
            Act::Ask(text, yes) => { self.ask = Some((text, *yes)); self.go(Screen::Confirm) }
            Act::Yes => {
                if self.screen() != Screen::Confirm { return }
                self.screens.pop();
                if let Some((_, yes)) = self.ask.take() { self.act(yes) }
            }
            Act::Slot(i) => {
                self.save();
                self.trying = false;
                self.sound(Snd::Press);
                self.current = Some(i);
                if self.settings.last_story != i as u8 { self.settings.last_story = i as u8; save::save_settings(&self.settings) }
                self.mode = Mode::Story;
                let new = self.stories[i].is_none();
                let story = self.stories[i].get_or_insert_with(Story::default).clone();
                self.level = (story.cleared() as usize + 1).min(levels::all().len());
                self.open_bench(story.bench.clone().unwrap_or_else(|| Bench::default().build));
                self.lesson = (new || story.cleared() == 0 && !story.lessons.contains(&"first".to_string())).then_some(0);
                self.looked = 0.0;
                self.jump(if self.lesson.is_some() { &[Screen::Story, Screen::Bench] } else { &[Screen::Story] });
                self.save();
            }
            Act::EraseSlot(i) => { save::erase_story(i); self.stories[i] = None; self.sound(Snd::Remove) }
            Act::Creative => {
                self.save();
                self.trying = false;
                self.sound(Snd::Press);
                self.mode = Mode::Creative;
                self.current = None;
                self.lesson = None;
                self.level = 0;
                let last = std::mem::take(&mut self.creative.build);
                self.open_bench(if last.parts.is_empty() { Bench::default().build } else { last });
                self.jump(&[Screen::Bench]);
            }
            Act::Level(n) if self.mode == Mode::Online => {
                self.sound(Snd::Press);
                if let Some(p) = self.online.as_mut().and_then(Online::party) { p.set_rules(|r| r.level = n as u8) }
            }
            Act::Level(n) => {
                if self.mode == Mode::Story && !self.slot().is_some_and(|s| s.open(n)) && !self.dev {
                    self.sound(Snd::Refuse);
                    return self.say("Finish the level before it first");
                }
                self.sound(Snd::Press);
                self.move_to(n);
                self.tries = 0;
            }
            Act::Begin => {
                self.sound(Snd::Press);
                self.play = None;
                if is_puzzle(self.level) { self.jump(&[Screen::Puzzles, Screen::Bench]) } else if self.mode == Mode::Creative { self.jump(&[Screen::Bench]) } else { self.jump(&[Screen::Story, Screen::Bench]) }
            }
            // ---------------------------------------------------------------- bench
            Act::Tool(t) => { self.sound(Snd::Press); self.bench.use_tool(t); self.palette = matches!(t, Tool::Paint | Tool::Sticker); }
            Act::Drawer(f) => { self.sound(Snd::Press); self.bench.drawer = f; self.find.clear(); if self.bench.tool != Tool::Build { self.bench.use_tool(Tool::Build) } self.palette = false }
            Act::Part(k) => {
                if !self.bench.owns(def(k)) {
                    self.sound(Snd::Refuse);
                    return self.say(if self.bench.limit.allows(def(k)) { format!("Finish level {} to get this", def(k).unlock) } else { self.bench.limit.say.to_string() });
                }
                self.sound(Snd::Press);
                self.recent.retain(|r| *r != k);
                self.recent.insert(0, k);
                self.recent.truncate(6);
                self.bench.pick(k);
                self.bench.drawer = def(k).family;
            }
            Act::Colour(c) => {
                self.sound(Snd::Paint);
                (self.bench.colour, self.bench.brush) = (c, true);
                if self.bench.tool == Tool::Select { self.bench.edit(|p| p.colour = c) }
            }
            Act::Brush => { self.bench.brush = !self.bench.brush; self.sound(Snd::Press) }
            Act::Material(m) => {
                self.sound(Snd::Press);
                self.bench.material = m;
                if self.bench.tool == Tool::Select && let Some(m) = m { self.bench.edit(|p| if p.def().material_choice() { p.material = m }) }
            }
            Act::Finish(f) => {
                self.sound(Snd::Press);
                (self.bench.finish, self.bench.brush) = (f, true);
                if self.bench.tool == Tool::Select { self.bench.edit(|p| p.finish = f) }
            }
            Act::Picture(p) => { self.sound(Snd::Press); self.bench.picture = p; if self.bench.tool != Tool::Sticker { self.bench.use_tool(Tool::Sticker) } }
            Act::Turn(a, q) => { self.sound(Snd::Turn); self.bench.turn(a, q) }
            Act::Mirror => { self.sound(Snd::Press); self.bench.mirror_sides(); self.about_mirror(self.bench.mirror) }
            Act::MoveMiddle(by) => { let n = self.bench.move_middle(by); self.note(n) }
            Act::MiddleHere => { let n = self.bench.middle_here(); self.note(n) }
            Act::MirrorEnds => { self.sound(Snd::Press); self.bench.mirror_ends(); self.about_mirror(self.bench.ends) }
            Act::Fill => { let n = self.bench.fill(); if n == Note::Placed { self.say("The missing side is there now, wires too") } self.note(n) }
            Act::Again => { let n = self.bench.again(); self.note(n) }
            Act::Flipped(a) => { let n = self.bench.flip(a); self.note(n) }
            Act::Shove(by) => { let n = self.bench.shove(by); self.note(n) }
            Act::Resize(by) => { let n = self.bench.resize(by); self.note(n) }
            Act::See(i) => { self.sound(Snd::Press); (self.see, self.focus) = (Some(i), true) }
            Act::Piece(i) => if let Some(p) = crate::pieces::ALL.get(i) { self.take_piece(&(p.make)()) },
            Act::OwnPiece(i) => if let Some(b) = self.pieces.get(i).cloned() { self.take_piece(&b) },
            Act::ErasePiece(i) => if i < self.pieces.len() { self.pieces.remove(i); save::save_pieces(&self.pieces); self.sound(Snd::Remove) },
            Act::History => { self.sound(Snd::Press); self.history = !self.history }
            Act::Travel(step) => {
                let went = if self.making() { self.maker.go_back_to(step) } else { self.bench.go_back_to(step) };
                self.sound(if went { Snd::Press } else { Snd::Refuse });
            }
            Act::RemoveHere => if self.making() {
                match self.maker.remove_here() { Ok(()) => self.sound(Snd::Remove), Err(e) => self.say(e) }
            } else { let n = self.bench.remove_here(); self.note(n) },
            Act::Undo => if self.bench.undo() { self.sound(Snd::Back) } else { self.sound(Snd::Refuse) },
            Act::Redo => if self.bench.redo() { self.sound(Snd::Press) } else { self.sound(Snd::Refuse) },
            Act::Copy => { let n = self.bench.copy(); if n == Note::Clicked { self.say("Copied") } self.note(n) }
            Act::Paste => { let n = self.bench.paste(); self.note(n) }
            Act::Duplicate => { let n = self.bench.duplicate(); self.note(n) }
            Act::Lift => { let n = self.bench.lift(); self.note(n) }
            Act::Delete => { let n = self.bench.delete(); self.note(n) }
            Act::SelectAll => { self.sound(Snd::Press); self.bench.select_all() }
            Act::SelectJoined => { self.sound(Snd::Press); self.bench.select_joined() }
            Act::Select(id) => { self.sound(Snd::Press); self.bench.use_tool(Tool::Select); self.bench.selected = vec![id]; self.focus = true }
            Act::Centre => { self.sound(Snd::Place); self.bench.change(|_| {}); self.bench.centre() }
            Act::Clear => { self.sound(Snd::Remove); self.bench.clear() }
            Act::Colours => { self.sound(Snd::Press); self.palette = !self.palette }
            Act::Focus => self.focus = true,
            Act::Help => { self.sound(Snd::Press); self.page = 0; self.go(Screen::Handbook) }
            // ---------------------------------------------------------------- wiring
            Act::Channel(c) => { self.sound(Snd::Press); self.bench.first = None; self.bench.channel = c; if self.building() && self.bench.tool != Tool::Wire { self.bench.use_tool(Tool::Wire) } }
            Act::Reverse(i) => { self.sound(Snd::Wire); self.bench.change(|b| if let Some(w) = b.wires.get_mut(i) { w.gain = -w.gain }) }
            Act::Unwire(i) => { self.sound(Snd::Remove); self.bench.change(|b| if i < b.wires.len() { b.wires.remove(i); }) }
            Act::Listen(c, plus) => { self.sound(Snd::Press); self.bench.channel = c; self.listen = if self.listen == Some((c, plus)) { None } else { Some((c, plus)) }; self.armed = false }
            Act::Assign(ctl) => self.assign(ctl),
            Act::ChannelMode(c) => { self.sound(Snd::Press); self.bench.change(|b| if let Some(c) = b.channels.get_mut(c as usize) { let i = ChannelMode::ALL.iter().position(|m| *m == c.mode).unwrap_or(0); c.mode = ChannelMode::ALL[(i + 1) % 3] }) }
            Act::ChannelClear(c) => { self.sound(Snd::Remove); self.bench.change(|b| if let Some(c) = b.channels.get_mut(c as usize) { c.plus.clear(); c.minus.clear() }) }
            Act::ChannelSwap(c) => { self.sound(Snd::Press); self.bench.change(|b| if let Some(c) = b.channels.get_mut(c as usize) { std::mem::swap(&mut c.plus, &mut c.minus) }) }
            // ---------------------------------------------------------------- runs
            Act::Test => self.test(false),
            Act::Retry => {
                if let Some(o) = self.online.as_mut().filter(|_| self.mode == Mode::Online && self.play.as_ref().is_some_and(Play::is_remote)) { self.sounds.push((Snd::Back, None)); return o.say(Say::Rescue) }
                if self.play.as_ref().is_some_and(Play::is_remote) || self.mode == Mode::Online && !self.testing() { return }
                // On a long course only as far back as the last checkpoint; `Afresh` goes to the mat.
                if self.mend() { return }
                self.act(Act::Afresh)
            }
            Act::Afresh => {
                if self.play.as_ref().is_some_and(Play::is_remote) || self.mode == Mode::Online && !self.testing() { return }
                let watched = self.play.as_ref().and_then(|p| p.pilot.clone());
                let build = self.play.as_ref().map(|p| p.builds[p.me].clone());
                self.sound(Snd::Back);
                if let Some(b) = build { self.start(b, watched) }
            }
            Act::ToBench => {
                self.sound(Snd::Back);
                // A ready-made machine that was driven comes along, to be worked on.
                if std::mem::take(&mut self.quick) && self.ride > 0 && let Some(b) = self.play.as_ref().and_then(|p| p.builds.get(p.me)).cloned() { self.bench.load(b); self.bench.centre(); self.ride = 0 }
                self.play = None;
                self.result = None;
                if std::mem::take(&mut self.trying) { return self.jump(&[Screen::Makers, Screen::Maker]) }
                if self.mode == Mode::Online { self.jump(&[Screen::Room, Screen::Bench]) } else if self.mode == Mode::Story { self.jump(&[Screen::Story, Screen::Bench]) } else { self.jump(&[Screen::Bench]) }
                self.show_new();
            }
            Act::Next => {
                if self.trying { return self.act(Act::ToBench) }
                if self.level == OWN { (self.play, self.result, self.tries, self.level) = (None, None, 0, 0); self.sound(Snd::Press); return self.jump(&[Screen::Makers]) }
                if is_puzzle(self.level) {
                    let n = puzzles::all().len();
                    let at = self.level - puzzles::FIRST;
                    // On to the next one that is not solved.
                    let next = (1..=n).map(|k| (at + k) % n).find(|k| self.puzzles.get(puzzles::all()[*k].name.as_ref()).is_none_or(|p| p.stars == 0)).unwrap_or((at + 1) % n);
                    self.move_to(puzzles::FIRST + next);
                    return self.act(Act::Go(Screen::Puzzles));
                }
                self.play = None;
                self.result = None;
                self.tries = 0;
                // A journey was a detour: back to where the story is.
                let story = self.slot().map(|s| s.cleared() as usize + 1).filter(|_| self.mode == Mode::Story && self.level > levels::STORY);
                self.level = story.unwrap_or(self.level + 1).min(levels::all().len());
                self.sound(Snd::Press);
                if self.mode == Mode::Story { self.jump(&[Screen::Story]) } else { self.jump(&[Screen::Bench]) }
                self.show_new();
            }
            Act::Camera => { self.camera = (self.camera + 1) % save::CAMERAS.len() as u8; self.sound(Snd::Press); self.say(format!("Camera: {}", save::CAMERAS[self.camera as usize])) }
            Act::Watch if is_puzzle(self.level) => {
                let answers: Vec<_> = puzzles::answers().into_iter().filter(|a| a.puzzle + puzzles::FIRST == self.level).collect();
                let a = &answers[self.tries as usize % answers.len()];
                self.tries += 1;
                self.sound(Snd::Press);
                self.start((a.build)(), Some(Pilot::Answer(a.drive)));
            }
            Act::Watch => {
                let own = self.winner.filter(|_| self.level == OWN);
                let winners: Vec<_> = oz_brick::proven::all().into_iter().enumerate().filter(|(i, w)| if self.level == OWN { own == Some(*i) } else { w.0 as usize == self.level }).map(|w| w.1).collect();
                if winners.is_empty() { return self.say("Nobody has a trick for this one") }
                let (n, d, s) = winners[self.tries as usize % winners.len()].clone();
                self.tries += 1;
                self.sound(Snd::Press);
                self.start(d.build(n), Some(Pilot::Proven(d, s)));
            }
            Act::TakeWinner => {
                let Some(p) = &self.play else { return };
                let b = p.builds[p.me].clone();
                self.act(Act::ToBench);
                self.bench.load(b);
                self.bench.centre();
            }
            Act::Starter => {
                self.sound(Snd::Place);
                self.bench.load(tutor::starter());
                self.bench.centre();
                self.say("Here is a rolling frame. The wiring is up to you.");
            }
            // ---------------------------------------------------------------- garage
            Act::Save => {
                let b = self.bench.kept().clone();
                if b.parts.is_empty() { return self.say("There is nothing on the mat to save") }
                save::save_build(&b);
                self.garage.retain(|g| g.name != b.name);
                self.say(format!("Saved \"{}\" with your blueprints", b.name));
                self.garage.push(b);
                self.garage.sort_by_key(|b| b.name.to_lowercase());
                self.sound(Snd::Place);
            }
            Act::Load(i) => {
                let Some(b) = self.garage.get(i).cloned() else { return };
                if let Some(p) = b.parts.iter().find(|p| !self.bench.owns(p.def())) {
                    self.sound(Snd::Refuse);
                    return self.say(format!("It uses a part you do not have here yet: {}", p.def().name));
                }
                self.sound(Snd::Place);
                self.bench.load(b);
                self.act(Act::ToBench);
            }
            Act::Erase(i) => if i < self.garage.len() { let b = self.garage.remove(i); save::erase_build(&b.name); self.sound(Snd::Remove) },
            Act::Share(i) => {
                if let Some(b) = self.garage.get(i).cloned() { self.hand_out(&b) }
            }
            Act::ShareThis => {
                let b = self.bench.kept().clone();
                if b.parts.is_empty() { return self.say("There is nothing on the mat to share") }
                self.hand_out(&b);
            }
            Act::SharePiece(i) => if let Some(b) = self.pieces.get(i).cloned() { self.hand_out(&b) },
            Act::Attach(i) => if let Some(b) = self.garage.get(i).cloned() { self.take_piece(&b) },
            Act::Send(i) => if let (Some(b), Some(o)) = (self.garage.get(i).cloned(), &mut self.online) {
                o.say(Say::Blueprint(b));
                self.sound(Snd::Press);
                self.say("Everyone in the room can keep it now");
            },
            Act::KeepGift(i) => if let Some((_, b)) = self.online.as_ref().and_then(|o| o.gifts.get(i)).cloned() { self.keep(b) },
            Act::Import => match oz_client::clipboard::paste().as_deref().and_then(save::unshare) {
                Some(b) => self.keep(b),
                None => { self.sound(Snd::Refuse); self.say("No blueprint code on the clipboard. Copy the whole code first.") }
            },
            // ---------------------------------------------------------------- settings
            Act::Tab(t) => { self.sound(Snd::Press); self.tab = t; (self.bind, self.hear) = (None, None) }
            Act::KeyPage(i) => { self.sound(Snd::Press); self.key_page = i; (self.bind, self.hear) = (None, None) }
            Act::Flip(i) => { self.sound(Snd::Press); if let Some(RowKind::Toggle(at)) = save::rows().get(i).map(|r| &r.kind) { let v = at(&mut self.settings); *v = !*v } self.apply() }
            Act::Cycle(i, by) => { self.sound(Snd::Press); if let Some(RowKind::Pick(at, names)) = save::rows().get(i).map(|r| &r.kind) { let v = at(&mut self.settings); *v = (*v as i32 + by).rem_euclid(names.len() as i32) as u8 } self.apply() }
            Act::Slide(s, f) => self.slide(s, f),
            Act::Nudge(s, by) => { let f = self.fraction(s); let step = self.step(s); self.sound(Snd::Hover); self.slide(s, (f + step * by as f32).clamp(0.0, 1.0)) }
            Act::BindKey(c) => { self.sound(Snd::Press); self.bind = Some(c); (self.hear, self.armed) = (None, false) }
            Act::BindJob(j, slot) => { self.sound(Snd::Press); self.hear = Some((j, slot)); (self.bind, self.armed) = (None, false) }
            Act::ClearJob(j) => { self.sound(Snd::Remove); for slot in 0..SLOTS { controls::bind(&mut self.settings, j, slot, ""); } self.rebound() }
            Act::ResetJob(j) => { self.sound(Snd::Press); controls::reset(&mut self.settings, j); self.rebound() }
            Act::Defaults => { let name = self.settings.name.clone(); self.settings = Settings { name, ..Settings::default() }; self.sound(Snd::Press); self.apply() }
            // ---------------------------------------------------------------- typing
            Act::Type(f) => {
                self.field = f;
                self.text = match f {
                    Field::BuildName | Field::SaveAs => self.bench.build.name.clone(),
                    Field::PlayerName => self.settings.name.clone(),
                    Field::ChannelName(c) => self.bench.build.channels[c as usize].name.clone(),
                    Field::JoinCode | Field::Chat | Field::PieceName => String::new(),
                    Field::FindPart => self.find.clone(),
                    Field::LevelName => self.maker.plan.name.clone(),
                };
                self.capitals = self.text.is_empty();
                self.sound(Snd::Press);
                self.go(Screen::Typing);
            }
            Act::Letter(c) => if self.text.chars().count() < 60 { self.text.push(if self.capitals { c.to_ascii_uppercase() } else { c }); self.capitals = false; self.sound(Snd::Hover) },
            Act::Rub => { self.text.pop(); self.sound(Snd::Back) }
            Act::Shift => self.capitals = !self.capitals,
            Act::PasteText => if let Some(t) = oz_client::clipboard::paste() { self.text.push_str(t.trim()); self.text = self.text.chars().take(2000).collect() },
            Act::Enter => self.enter(),
            // ---------------------------------------------------------------- lessons
            Act::Page(p) => { self.sound(Snd::Press); self.page = p }
            Act::Example(p) => {
                let Some(make) = tutor::pages().get(p).and_then(|p| p.example) else { return };
                self.sound(Snd::Place);
                if self.mode == Mode::Creative || self.current.is_none() {
                    if self.mode != Mode::Creative { self.act(Act::Creative) }
                    self.bench.load(make());
                    self.bench.centre();
                    self.jump(&[Screen::Bench]);
                    self.say("Press Test to try it, or take it apart. Undo brings yours back.");
                } else {
                    // In the story it is for looking at: a drive in the yard with everything allowed.
                    self.level = self.level.max(1);
                    self.start_on(0, make(), None);
                }
            }
            Act::SkipLesson => { self.lesson = None; if let Some(s) = self.slot_mut() { s.lessons.push("first".into()) } self.sound(Snd::Press) }
            Act::Lesson => { self.sound(Snd::Press); self.lesson = Some(0); self.looked = 0.0; self.level = 1; self.play = None; self.jump(&[Screen::Story, Screen::Bench]) }
            // ---------------------------------------------------------------- together
            Act::Host => match Online::host(&self.settings) {
                Ok(o) => { self.enter_room(o) }
                Err(e) => self.say(e),
            },
            Act::Robots => match Online::practice(&self.settings, 3) {
                Ok(o) => self.enter_room(o),
                Err(e) => self.say(e),
            },
            Act::Sport(s) => {
                self.sound(Snd::Press);
                self.sport = s;
                self.level = levels::places(s)[0];
                self.ride = self.ride.min(racers::count(s));
            }
            Act::Ride(by) => {
                self.sound(Snd::Press);
                let n = racers::count(self.sport) as i32 + 1;
                self.ride = (self.ride as i32 + by).rem_euclid(n) as usize;
                // An empty bench has nothing to offer.
                if self.ride == 0 && self.bench.build.receiver().is_none() { self.ride = if by > 0 { 1 } else { n as usize - 1 } }
            }
            Act::Rivals(by) => { self.sound(Snd::Press); self.settings.rivals = (self.settings.rivals as i32 + by).clamp(i32::from(!matches!(self.sport, Sport::Laps | Sport::Gold)), save::MOST_RIVALS as i32) as u8 }
            Act::Skill(by) => { self.sound(Snd::Press); self.settings.skill = (self.settings.skill as i32 + by).clamp(0, 2) as u8 }
            Act::Laps(by) => { self.sound(Snd::Press); self.settings.laps = (self.settings.laps as i32 + by).clamp(1, save::MOST_LAPS as i32) as u8 }
            Act::Quick => {
                let b = if self.ride == 0 { self.bench.kept().clone() } else { let mut b = racers::ready(self.sport, self.ride - 1); dress(&mut b, self.ride as u64); b };
                if let Err(why) = may_start(&b, self.here()) { self.sound(Snd::Refuse); return self.say(why) }
                save::save_settings(&self.settings);
                self.sound(Snd::Go);
                (self.quick, self.tries) = (true, 0);
                self.start(b, None);
            }
            Act::BuildForIt => {
                self.sound(Snd::Press);
                if self.ride > 0 { let mut b = racers::ready(self.sport, self.ride - 1); dress(&mut b, self.ride as u64); self.bench.load(b); self.bench.centre(); self.ride = 0 }
                self.jump(&[Screen::Games, Screen::Bench]);
            }
            Act::WithFriends => {
                let (kind, level) = (Match::of(self.sport), self.level as u8);
                match Online::host(&self.settings) {
                    Ok(mut o) => { if let Some(p) = o.party() { p.set_rules(|r| (r.kind, r.rounds) = (kind, 3)); p.set_rules(|r| r.level = level) } self.enter_room(o) }
                    Err(e) => self.say(e),
                }
            }
            Act::Racer(i) => {
                let Some(r) = racers::ALL.get(i) else { return };
                let b = r.build();
                if let Some(p) = b.parts.iter().find(|p| !self.bench.owns(p.def())) {
                    self.sound(Snd::Refuse);
                    return self.say(format!("It uses a part you do not have here yet: {}", p.def().name));
                }
                self.sound(Snd::Place);
                self.bench.load(b);
                self.bench.centre();
                self.act(Act::ToBench);
                self.say(format!("{} is on the mat. Make it yours! Undo brings back what was there.", r.name));
            }
            Act::Battle => match Online::practice(&self.settings, 3) {
                Ok(mut o) => { if let Some(p) = o.party() { p.set_rules(|r| (r.kind, r.rounds) = (Match::Battle, 3)) } self.enter_room(o) }
                Err(e) => self.say(e),
            },
            Act::Fighter(i) => {
                let Some(f) = fighters::ALL.get(i) else { return };
                let b = f.build();
                if let Some(p) = b.parts.iter().find(|p| !self.bench.owns(p.def())) {
                    self.sound(Snd::Refuse);
                    return self.say(format!("It uses a part you do not have here yet: {}", p.def().name));
                }
                self.sound(Snd::Place);
                self.bench.load(b);
                self.bench.centre();
                self.act(Act::ToBench);
                self.say(format!("{} is on the mat. Make it yours! Undo brings back what was there.", f.name));
            }
            Act::Robot => { let ok = self.online.as_mut().and_then(Online::party).is_some_and(|p| p.add_robot()); self.sound(if ok { Snd::Place } else { Snd::Refuse }) }
            Act::Kick(id) => { self.sound(Snd::Remove); if let Some(o) = &mut self.online { o.kick(id) } }
            Act::Homemade(i) => {
                let Some(p) = self.plans.get(i).cloned() else { return };
                if let Some(why) = p.problem() { self.sound(Snd::Refuse); return self.say(why) }
                self.sound(Snd::Press);
                if let Some(o) = self.online.as_mut().and_then(Online::party) { o.set_homemade(p) }
            }
            Act::Surprise => { self.sound(Snd::Press); if let Some(p) = self.online.as_mut().and_then(Online::party) { p.set_rules(|r| r.level = 0) } }
            Act::Paint(c) => {
                self.sound(Snd::Paint);
                self.settings.paint = c;
                save::save_settings(&self.settings);
                if let Some(o) = &mut self.online { o.say(Say::Paint(c)) }
            }
            Act::ToLobby => { self.sound(Snd::Back); if let Some(p) = self.online.as_mut().and_then(Online::party) { p.to_lobby() } }
            Act::Spectate => if let Some(p) = &self.play && self.online.is_some() && !p.builds.is_empty() {
                let n = p.builds.len();
                self.watching = Some((p.me.min(n - 1) + 1) % n);
                self.sound(Snd::Press);
            },
            Act::Rejoin => { let code = self.settings.last_room.clone(); if !code.is_empty() { self.join(&code) } }
            Act::Continue => {
                let last = (0..self.stories.len()).filter(|i| self.stories[*i].is_some()).max_by_key(|i| (*i == self.settings.last_story as usize, self.stories[*i].as_ref().map_or(0, |s| s.seconds as u32)));
                if let Some(i) = last { self.act(Act::Slot(i)) }
            }
            Act::Join => self.act(Act::Type(Field::JoinCode)),
            Act::Leave => { self.online = None; self.play = None; self.mode = Mode::Creative; self.sound(Snd::Back); self.jump(&[Screen::Online]) }
            Act::Rule(which, by) => { self.sound(Snd::Press); self.rule(which, by) }
            Act::StartMatch => { self.sound(Snd::Press); if let Some(p) = self.online.as_mut().and_then(Online::party) { p.start() } }
            Act::Ready => self.ready(),
            Act::Cheer(c) => if let Some(o) = &mut self.online { o.say(Say::Cheer(c)) },
            Act::CopyCode => if let Some(code) = self.online.as_ref().and_then(Online::code) { let ok = oz_client::clipboard::copy(&code); self.say(if ok { "Code copied" } else { "No clipboard here" }) },
            Act::Make(m) => self.make(m),
            Act::Dev(d) => self.develop(d),
        }
    }

    /// Sets the level in the editor up to be driven.
    fn lay(&mut self, plan: &Plan) {
        self.stage += 1;
        self.course = Some(Arc::new(plan.level()));
        self.winner = plan.winner;
        (self.level, self.tries) = (OWN, 0);
        self.best.remove(&OWN);
    }

    fn make(&mut self, m: Make) {
        let refuse = |g: &mut Self, why: &str| { g.sound(Snd::Refuse); g.say(why) };
        match m {
            Make::New => {
                let mut plan = Plan { by: self.settings.name.clone(), ..Plan::default() };
                let mut n = 2;
                while self.plans.iter().any(|p| p.name == plan.name) { plan.name = format!("My Level {n}"); n += 1 }
                self.sound(Snd::Press);
                self.maker.open(plan);
                self.go(Screen::Maker);
            }
            Make::Open(i) => {
                let Some(p) = self.plans.get(i).cloned() else { return };
                self.sound(Snd::Press);
                self.maker.open(p);
                self.go(Screen::Maker);
            }
            Make::Play(i) => {
                let Some(p) = self.plans.get(i).cloned() else { return };
                if let Some(why) = p.problem() { return refuse(self, &why) }
                self.act(Act::Creative);
                self.lay(&p);
                self.say(format!("\"{}\": build something for it, then press Test drive", p.name));
            }
            Make::Erase(i) => if i < self.plans.len() { let p = self.plans.remove(i); save::erase_plan(&p.name); self.sound(Snd::Remove) },
            Make::Share(i) => {
                let Some(p) = self.plans.get(i) else { return };
                let ok = oz_client::clipboard::copy(&save::share_plan(p));
                self.say(if ok { "Copied. Paste it to a friend." } else { "No clipboard here" });
            }
            Make::Import => match oz_client::clipboard::paste().as_deref().and_then(save::unshare_plan) {
                Some(mut p) => {
                    // A friend's level never replaces one of yours.
                    let (name, mut n) = (p.name.clone(), 2);
                    while self.plans.iter().any(|q| q.name == p.name) { p.name = format!("{} {n}", name.chars().take(24).collect::<String>()); n += 1 }
                    save::save_plan(&p);
                    self.say(format!("\"{}\" is in your levels", p.name));
                    self.plans.push(p);
                    self.plans.sort_by_key(|p| p.name.to_lowercase());
                    self.sound(Snd::Place);
                }
                None => refuse(self, "No shared level on the clipboard"),
            },
            Make::Save => {
                let p = self.maker.plan.clone();
                save::save_plan(&p);
                self.say(format!("Saved \"{}\"", p.name));
                self.plans.retain(|q| q.name != p.name);
                self.plans.push(p);
                self.plans.sort_by_key(|p| p.name.to_lowercase());
                self.maker.saved = true;
                self.sound(Snd::Place);
            }
            Make::Take(k) => { self.sound(Snd::Press); self.maker.take(k) }
            Make::Undo => { let ok = self.maker.undo(); self.sound(if ok { Snd::Back } else { Snd::Refuse }) }
            Make::Redo => { let ok = self.maker.redo(); self.sound(if ok { Snd::Press } else { Snd::Refuse }) }
            Make::Delete => match self.maker.delete() { Ok(()) => self.sound(Snd::Remove), Err(e) => refuse(self, e) },
            Make::Duplicate => match self.maker.duplicate() { Ok(()) => self.sound(Snd::Place), Err(e) => refuse(self, e) },
            Make::Size(i, by) => { let ok = self.maker.edit(|p| { let step = if p.kind == Kind::Bridge { 3.2 } else if i == 1 || p.size[i] < 4.0 { 0.5 } else { 1.0 }; p.size[i] += step * by as f32; }); self.sound(if ok { Snd::Hover } else { Snd::Refuse }) }
            Make::Move(i, by) => { let ok = self.maker.edit(|p| p.at[i] += if i == 1 { 0.5 } else { 1.0 } * by as f32); if ok && let Some(p) = self.maker.piece() && p.kind.spec().top { self.maker.level = p.at[1] } self.sound(if ok { Snd::Hover } else { Snd::Refuse }) }
            Make::Turn(by) => { let ok = self.maker.edit(|p| p.turn += by as i16 * if p.kind == Kind::Fan { 90 } else { 15 }); self.sound(if ok { Snd::Turn } else { Snd::Refuse }) }
            Make::Dial(by) => { let ok = self.maker.edit(|p| if let Some((d, _)) = p.kind.spec().dial { p.dial = ((p.dial / d.step).round() + by as f32) * d.step }); self.sound(if ok { Snd::Hover } else { Snd::Refuse }) }
            Make::Ground(g) => { self.maker.edit(|p| p.ground = g); self.sound(Snd::Paint) }
            Make::Colour(c) => { self.maker.edit(|p| p.colour = c); self.sound(Snd::Paint) }
            Make::Drop => { let ok = self.maker.drop(); self.sound(if ok { Snd::Place } else { Snd::Refuse }) }
            Make::Place(by) => { self.maker.change(|p| p.place = next_place(p.place, by)); self.sound(Snd::Press) }
            Make::Gravity(by) => { self.maker.change(|p| p.gravity = (p.gravity as i32 + by * 5).clamp(15, 200) as u16); self.sound(Snd::Hover) }
            // What earns a star changes nothing about the course.
            Make::Parts(by) => { let m = &mut self.maker; m.plan.par_parts = (m.plan.par_parts as i32 + by).clamp(1, 200) as usize; m.saved = false; m.version += 1; self.sound(Snd::Hover) }
            Make::Time(by) => { let m = &mut self.maker; m.plan.par_time = (m.plan.par_time + by as f32).clamp(1.0, 300.0); m.saved = false; m.version += 1; self.sound(Snd::Hover) }
            Make::Check => {
                if let Some(why) = self.maker.plan.problem() { return refuse(self, &why) }
                self.sound(Snd::Press);
                self.maker.ask();
            }
            Make::Stop => { self.sound(Snd::Back); self.maker.halt() }
            Make::Push(by) => { let ok = self.maker.push(by as f32 * 2.0); self.sound(if ok { Snd::Hover } else { Snd::Refuse }) }
            Make::Extend => if self.maker.extend() { self.sound(Snd::Place) } else { refuse(self, "No room for more") },
            Make::Roll(size) => { self.maker.invent(size); self.sound(Snd::Unlock); self.say("Undo brings back what was there"); self.maker.ask() }
            Make::Hard(by) => { let m = &mut self.maker; m.hard = (m.hard as i32 + by).clamp(0, 4) as u8; m.version += 1; self.sound(Snd::Hover) }
            Make::Visit(i) => { let stops = self.maker.stops(); self.maker.visit = stops.get(i).copied(); self.sound(Snd::Press) }
            Make::Test | Make::TestHere | Make::Bench => {
                let plan = self.maker.plan.clone();
                if let Some(why) = plan.problem() { return refuse(self, &why) }
                let skip = if m == Make::TestHere { self.maker.behind() } else { 0 };
                self.maker.cancel();
                if m == Make::Bench {
                    self.make(Make::Save);
                    self.act(Act::Creative);
                    self.lay(&plan);
                    return;
                }
                if self.mode != Mode::Creative {
                    // The story's bench goes back where it belongs first.
                    self.save();
                    self.mode = Mode::Creative;
                    (self.current, self.lesson) = (None, None);
                    let last = self.creative.build.clone();
                    self.open_bench(last);
                }
                self.lay(&plan);
                self.trying = true;
                // Your own machine if there is one, or one of ours to try it with.
                let mine = [&self.bench.build, &self.creative.build].into_iter().find(|b| !b.wires.is_empty() && may_start(b, self.here()).is_ok()).cloned();
                let build = mine.unwrap_or_else(|| {
                    let all = oz_brick::proven::all();
                    let (n, d, _) = &all[plan.winner.filter(|w| *w < all.len()).unwrap_or_else(|| all.iter().position(|w| w.0 == 5).unwrap_or(0))];
                    d.build(*n)
                });
                self.say(format!("Driving \"{}\". Esc goes back to the editor.", build.name));
                self.sound(Snd::Go);
                self.start(build, None);
                if skip > 0 && let Some(p) = &mut self.play { p.skip_to(skip) }
            }
        }
    }

    fn join(&mut self, code: &str) {
        match Online::join(code) {
            Ok(o) => {
                // Remembered for coming back after a lost connection.
                self.settings.last_room = code.trim().chars().take(200).collect();
                save::save_settings(&self.settings);
                self.enter_room(o)
            }
            Err(e) => self.say(e),
        }
    }

    fn enter_room(&mut self, o: Online) {
        self.save();
        self.sound(Snd::Press);
        self.mode = Mode::Online;
        self.current = None;
        self.lesson = None;
        self.play = None;
        self.online_level = 0;
        self.online = Some(o);
        self.jump(&[Screen::Online, Screen::Room]);
    }

    /// The code of a machine on the clipboard, to send to anyone.
    fn hand_out(&mut self, b: &Build) {
        let ok = oz_client::clipboard::copy(&save::share(b));
        self.sound(if ok { Snd::Press } else { Snd::Refuse });
        self.say(if ok { "Code copied. Paste it to a friend." } else { "No clipboard here" });
    }

    /// Somebody's blueprint among the player's own; one of the same name stays.
    fn keep(&mut self, mut b: Build) {
        b.name = oz_client::settings::sanitize(&b.name, 24).trim().to_string();
        if b.name.is_empty() { b.name = "Blueprint".into() }
        let same = |a: &Build| save::share(a) == save::share(&b);
        if !self.garage.iter().any(same) {
            let name = b.name.clone();
            let taken = |n: &str| self.garage.iter().any(|g| g.name.eq_ignore_ascii_case(n));
            if let Some(n) = std::iter::once(name.clone()).chain((2..).map(|i| format!("{name} {i}"))).find(|n| !taken(n)) { b.name = n }
            save::save_build(&b);
            self.garage.push(b.clone());
            self.garage.sort_by_key(|b| b.name.to_lowercase());
        }
        self.sound(Snd::Place);
        self.say(format!("\"{}\" is with your blueprints", b.name));
    }

    fn take_piece(&mut self, b: &Build) {
        let n = self.bench.take(b);
        let took = n == Note::Clicked;
        self.note(n);
        if took { while self.screen() != Screen::Bench && self.screens.len() > 1 { self.screens.pop(); } }
    }

    /// A key, mouse button or controller button for the job that waits for one.
    pub fn heard(&mut self, to: &str) {
        let Some((job, slot)) = self.hear.take() else { return };
        self.sound(Snd::Press);
        if let Some(other) = controls::bind(&mut self.settings, job, slot, to) {
            let left = controls::bound(&self.settings, other, slot).to_string();
            self.say(if left.is_empty() { format!("\"{}\" had that. It has none now.", other.name()) } else { format!("\"{}\" had that. They changed places.", other.name()) });
        }
        self.rebound();
    }

    fn rebound(&mut self) {
        self.controls = Controls::of(&self.settings);
        self.version += 1;
        save::save_settings(&self.settings);
    }

    fn apply(&mut self) {
        self.settings.tidy();
        self.controls = Controls::of(&self.settings);
        self.camera = self.settings.camera;
        (self.bench.auto_turn, self.bench.keep_part) = (self.settings.auto_turn, self.settings.keep_part);
    }

    fn enter(&mut self) {
        if self.screen() != Screen::Typing { return }
        let text = std::mem::take(&mut self.text);
        self.screens.pop();
        self.sound(Snd::Press);
        // Names go through files and over the network, and have to be readable everywhere.
        let clean = oz_client::settings::sanitize(text.trim(), 2000).trim().to_string();
        match self.field {
            Field::JoinCode => if !clean.is_empty() { self.join(&clean) },
            Field::Chat => if !clean.is_empty() && let Some(o) = &mut self.online { o.say(Say::Chat(clean)) },
            Field::FindPart => { self.find = clean.to_lowercase(); if self.bench.tool != Tool::Build { self.bench.use_tool(Tool::Build) } }
            _ if clean.is_empty() => {}
            Field::LevelName => {
                // Under its new name it is the same level, not a copy.
                let old = self.maker.plan.name.clone();
                self.maker.plan.name = clean;
                self.maker.plan.tidy();
                if old != self.maker.plan.name && self.plans.iter().any(|p| p.name == old) { save::erase_plan(&old); self.plans.retain(|p| p.name != old) }
                self.make(Make::Save);
            }
            Field::BuildName => self.bench.change(|b| b.name = clean.chars().take(24).collect::<String>().trim().to_string()),
            Field::SaveAs => { self.bench.change(|b| b.name = clean.chars().take(24).collect::<String>().trim().to_string()); self.act(Act::Save) }
            Field::PlayerName => { self.settings.name = clean; self.settings.tidy(); save::save_settings(&self.settings) }
            Field::PieceName => if let Some(b) = self.bench.piece(&clean.chars().take(20).collect::<String>()) {
                self.pieces.retain(|p| p.name != b.name);
                self.pieces.insert(0, b);
                self.pieces.truncate(60);
                save::save_pieces(&self.pieces);
                self.say("Kept with your pieces");
            },
            Field::ChannelName(c) => self.bench.change(|b| b.channels[c as usize].name = clean.chars().take(16).collect::<String>().trim().to_string()),
        }
    }

    pub fn assign(&mut self, ctl: Ctl) {
        let Some((c, plus)) = self.listen.take() else { return };
        self.sound(Snd::Wire);
        self.bench.change(|b| {
            let ch: &mut Channel = &mut b.channels[c as usize];
            // One control does one direction of a channel; pressing it again takes it off.
            let (list, other) = if plus { (&mut ch.plus, &mut ch.minus) } else { (&mut ch.minus, &mut ch.plus) };
            other.retain(|x| *x != ctl);
            if list.contains(&ctl) { list.retain(|x| *x != ctl) } else { list.push(ctl) }
        });
        // Sticks have two ends: fill in the other if it is still empty.
        let ch = &self.bench.build.channels[c as usize];
        if let Some(o) = ctl.opposite() {
            let (mine, other) = if plus { (&ch.plus, &ch.minus) } else { (&ch.minus, &ch.plus) };
            if mine.contains(&ctl) && other.is_empty() && matches!(ctl, Ctl::LUp | Ctl::LDown | Ctl::LLeft | Ctl::LRight | Ctl::RUp | Ctl::RDown | Ctl::RLeft | Ctl::RRight) {
                self.bench.slide(false, |b| if plus { b.channels[c as usize].minus.push(o) } else { b.channels[c as usize].plus.push(o) });
                self.say(format!("{} does the opposite", o.name()));
            }
        }
        self.version += 1;
    }

    /// Where a slider stands, 0 to 1.
    pub fn fraction(&self, s: Slide) -> f32 {
        match s {
            Slide::Row(i) => { let mut copy = self.settings.clone(); match &save::rows()[i].kind { RowKind::Slide(at, lo, hi, ..) => (*at(&mut copy) - lo) / (hi - lo), _ => 0.0 } }
            Slide::Gain(i) => self.bench.build.wires.get(i).map_or(0.0, |w| w.gain.abs()),
            Slide::Snap(c) => self.bench.build.channels[c as usize].snap,
            Slide::Slack(i) => self.bench.build.ropes.get(i).map_or(0.0, |r| r.slack / 12.0),
            Slide::Tune(id) => self.bench.build.get(id).and_then(|p| p.def().device?.tuning().map(|(_, lo, hi, _)| (p.tune - lo) / (hi - lo))).unwrap_or(0.0),
        }
    }

    fn step(&self, s: Slide) -> f32 {
        match s {
            Slide::Row(i) => match save::rows()[i].kind { RowKind::Slide(_, lo, hi, step, _) => step / (hi - lo), _ => 0.1 },
            _ => 0.05,
        }
    }

    fn slide(&mut self, s: Slide, f: f32) {
        let fresh = self.slide != Some(s) || self.since_slide > 0.6;
        (self.slide, self.since_slide) = (Some(s), 0.0);
        let f = if f.is_finite() { f.clamp(0.0, 1.0) } else { 0.0 };
        match s {
            Slide::Row(i) => { if let RowKind::Slide(at, lo, hi, step, _) = &save::rows()[i].kind { *at(&mut self.settings) = lo + ((f * (hi - lo)) / step).round() * step } self.apply() }
            Slide::Gain(i) => self.bench.slide(fresh, |b| if let Some(w) = b.wires.get_mut(i) { w.gain = w.gain.signum() * (f * 20.0).round().max(1.0) / 20.0 }),
            Slide::Snap(c) => self.bench.slide(fresh, |b| b.channels[c as usize].snap = (f * 20.0).round() / 20.0),
            Slide::Slack(i) => self.bench.slide(fresh, |b| if let Some(r) = b.ropes.get_mut(i) { r.slack = (f * 24.0).round() * 0.5 }),
            Slide::Tune(id) => self.bench.slide(fresh, |b| if let Some(p) = b.get_mut(id) && let Some((_, lo, hi, _)) = p.def().device.and_then(|d| d.tuning()) { p.tune = lo + (hi - lo) * (f * 40.0).round() / 40.0 }),
        }
    }

    // ------------------------------------------------------------------------ runs

    /// An online player trying their machine out before handing it in.
    pub fn testing(&self) -> bool {
        self.online.as_ref().is_some_and(|o| o.room.phase == Phase::Build)
    }

    fn test(&mut self, watch: bool) {
        let _ = watch;
        self.bench.cancel();
        let b = self.bench.build.clone();
        if let Err(why) = may_start(&b, self.here()) {
            self.sound(Snd::Refuse);
            return self.say(why);
        }
        self.save();
        self.sound(Snd::Go);
        self.start(b, None);
        if self.settings.tips && self.tries >= 3 && (self.mode == Mode::Story || is_puzzle(self.level)) && self.tries.is_multiple_of(3) {
            self.say(format!("Tip: {}", self.here().tip));
        }
    }

    fn start(&mut self, b: Build, pilot: Option<Pilot>) {
        self.start_on(self.level, b, pilot);
    }

    fn start_on(&mut self, level: usize, b: Build, pilot: Option<Pilot>) {
        self.plays += 1;
        let mut p = match &self.course {
            Some(l) if level == OWN => Play::on(self.plays, OWN, self.stage, l.clone(), vec![(b, 0.0)], 0, false),
            _ if !matches!(levels::number(level).sport, Sport::Cross | Sport::Battle) => {
                let sport = levels::number(level).sport;
                let mut all = vec![(b, 0.0)];
                let first = self.tries as usize + if self.quick { self.ride } else { 0 };
                for k in 0..self.settings.rivals as usize {
                    let mut other = racers::ready(sport, first + k);
                    dress(&mut other, self.plays + k as u64);
                    all.push((other, 0.0));
                }
                if sport == Sport::Football { for (i, b) in all.iter_mut().enumerate() { shirt(&mut b.0, i) } }
                let n = all.len();
                let mut p = Play::new(self.plays, level, all, 0, true);
                p.terms(levels::number(level).bell, self.settings.laps);
                p.robots = (1..n).map(|m| (m, fighters::Trigger::Always)).collect();
                p.skill = [0.35, 0.7, 1.0][self.settings.skill as usize % 3];
                p.wait = 3.0;
                self.sport = sport;
                (self.wrong, self.countdown, self.stood) = (0.0, 4, Default::default());
                p
            }
            _ if levels::number(level).ring > 0.0 && self.quick => {
                let mut all = vec![(b, 0.0)];
                let mut robots = Vec::new();
                for k in 0..self.settings.rivals.max(1) as usize {
                    let f = (self.tries as usize + self.ride + k * 5) % fighters::ALL.len();
                    let mut other = fighters::ALL[f].build();
                    dress(&mut other, self.plays + k as u64);
                    all.push((other, 0.0));
                    robots.push((k + 1, fighters::ALL[f].trigger));
                }
                let mut p = Play::new(self.plays, level, all, 0, true);
                p.robots = robots;
                p
            }
            _ if levels::number(level).ring > 0.0 => {
                // Somebody to try it on; a different one every time.
                let k = (self.tries as usize + 1) % fighters::ALL.len();
                let mut other = fighters::ALL[k].build();
                dress(&mut other, self.plays);
                let mut p = Play::new(self.plays, level, vec![(b, 0.0), (other, 0.0)], 0, true);
                p.robots = vec![(1, fighters::ALL[k].trigger)];
                self.say(format!("Against {}. {}", fighters::ALL[k].name, fighters::ALL[k].blurb));
                p
            }
            _ => Play::new(self.plays, level, vec![(b, 0.0)], 0, false),
        };
        if pilot.is_none() {
            self.tries += 1;
        }
        p.pilot = pilot;
        self.play = Some(p);
        self.result = None;
        let base: &[Screen] = match self.mode { Mode::Story => &[Screen::Story, Screen::Bench, Screen::Drive], Mode::Creative if is_puzzle(self.level) => &[Screen::Puzzles, Screen::Bench, Screen::Drive], Mode::Creative if self.quick => &[Screen::Games, Screen::Drive], Mode::Creative => &[Screen::Bench, Screen::Drive], Mode::Online => &[Screen::Room, Screen::Bench, Screen::Drive] };
        if self.trying { self.jump(&[Screen::Makers, Screen::Maker, Screen::Drive]) } else { self.jump(base) }
    }

    /// Back to the last checkpoint, if there is one behind us. Watched runs start over.
    fn mend(&mut self) -> bool {
        let Some(p) = self.play.as_mut().filter(|p| p.pilot.is_none() && p.now.checks.get(p.me).is_some_and(|c| *c > 0) && p.now.finished[p.me].is_none()) else { return false };
        let me = p.me;
        if let Some(s) = &mut p.sim { s.rescue(me) }
        true
    }

    fn show_new(&mut self) {
        if !self.fresh.is_empty() { self.go(Screen::NewParts); self.sound(Snd::Unlock) }
    }

    fn finish(&mut self) {
        let Some(p) = &self.play else { return };
        let Some(time) = p.now.finished[p.me] else { return };
        let level = p.course.clone();
        let parts = p.builds[p.me].parts.len();
        // Starting half-way is for trying things out.
        let watched = p.pilot.is_some() || p.late;
        let coins = (p.now.coins.get(p.me).copied().unwrap_or(0) as usize, level.coins.len());
        let stars = level.stars(time, parts);
        let number = p.level;
        self.last_best = self.best.get(&number).map(|b| b.time);
        if !watched && self.best.get(&number).is_none_or(|b| time < b.time) {
            self.best.insert(number, p.trace(time));
        }
        let mut better = false;
        let before = self.slot().map(|s| s.record(number).time).filter(|t| *t > 0.0).or(self.puzzles.get(level.name.as_ref()).map(|p| p.time).filter(|t| *t > 0.0 && is_puzzle(number))).or(self.last_best);
        if !watched && self.mode == Mode::Story && number > 0 {
            let before = self.slot().map_or(0, Story::cleared);
            let tries = std::mem::take(&mut self.tries);
            if let Some(s) = self.slot_mut() {
                better = s.finish(number, stars, time, parts as u32);
                s.levels[number - 1].tries += tries;
                let now = s.cleared();
                self.fresh = oz_brick::catalog::all().iter().enumerate().filter(|(_, d)| d.unlock > before && d.unlock <= now).map(|(i, _)| i as u16).collect();
                self.bench.owned = now;
                if now > before && now % 10 == 0 && let Some(l) = levels::all().get(levels::STORY + now as usize / 10 - 1) { self.say(format!("A big journey is open: {}", l.name)) }
            }
            if self.lesson.is_some() && number == 1 { self.act(Act::SkipLesson) }
            self.save();
        }
        if !watched && is_puzzle(number) && self.mode == Mode::Creative {
            self.tries = 0;
            let p = self.puzzles.entry(level.name.to_string()).or_default();
            better = p.stars > 0 && time < p.time;
            if p.stars == 0 || time < p.time { (p.time, p.parts) = (time, parts as u32) }
            p.stars = p.stars.max(stars);
            save::save_puzzles(&self.puzzles);
        }
        if number == OWN && !watched {
            // Its maker (or anybody here) has done it.
            let name = level.name.to_string();
            if self.trying { self.maker.plan.won = true; self.maker.version += 1 }
            if let Some(p) = self.plans.iter_mut().find(|p| p.name == name && !p.won) { p.won = true; save::save_plan(p) }
        }
        self.sound(Snd::Win);
        self.result = Some(Result { stars, time, parts, better, before, shown: 0.0, watched, coins });
    }

    /// Once a frame.
    pub fn tick(&mut self, dt: f32, pad: Pad) {
        self.clock += dt;
        let limit = self.here().limit;
        if self.bench.limit != limit { self.bench.limit = limit; self.version += 1 }
        self.since_slide += dt;
        self.pad = pad;
        self.shake = (self.shake - dt * 2.5).max(0.0);
        self.hurt = (self.hurt - dt * 1.8).max(0.0);
        for p in &mut self.pops { p.age += dt }
        self.pops.retain(|p| p.age < p.life);
        let shown = self.toasts.len();
        self.toasts.iter_mut().for_each(|t| t.1 -= dt);
        self.toasts.retain(|t| t.1 > 0.0);
        if self.toasts.len() != shown { self.version += 1 }
        self.tick_online(dt, pad);
        // Autosave shortly after the last change.
        if self.bench.version != self.saved {
            self.since_save += dt;
            if self.since_save > 3.0 { self.save() }
        }
        if let Some(s) = self.slot_mut() { s.seconds += dt }
        self.tick_lesson();
        self.maker.listen();
        self.tick_demo(dt);

        let live = matches!(self.screen(), Screen::Drive | Screen::Results | Screen::Standings) || self.mode == Mode::Online;
        let slow = crate::play::speed_of(&self.settings);
        if let Some(p) = self.play.as_mut().filter(|_| live) {
            if p.is_remote() { p.glide(dt) } else {
                let moved = p.now.speed.get(p.me).copied().unwrap_or(0.0) * dt;
                p.advance(dt * slow, pad);
                if let Some(s) = self.current.and_then(|i| self.stories[i].as_mut()) { s.driven += moved }
            }
        }
        self.hear();
        self.count_down();
        self.look_out(dt);
        let Some(p) = &self.play else { return };
        if self.driving() && !p.is_remote() && p.me < p.builds.len() {
            let (over, fell, done) = (p.over, p.now.fell[p.me], p.now.finished[p.me].is_some());
            if p.is_battle() {
                if done && over <= dt * 1.5 { self.sound(Snd::Win); self.say("You win!") }
                if done && over > 5.0 { self.act(Act::Retry) }
            } else if p.is_contest() {
                if done && over <= dt * 1.5 { self.sound(Snd::Win) }
                if over > if fell { 2.6 } else { 2.0 } { self.compare(); self.go(Screen::Standings) }
                return;
            } else {
                if done && self.result.is_none() { self.finish() }
                if done && over > 1.1 { self.go(Screen::Results) }
            }
            if fell && over > 0.0 && over <= dt * 1.5 {
                self.sound(Snd::Fall);
                if let Some(s) = self.slot_mut() { s.falls += 1 }
                self.version += 1;
            }
            // Long enough to see it land and what it knocks over.
            if fell && over > 4.0 && self.settings.auto_reset { self.act(Act::Retry) }
        }
        if let Some(r) = &mut self.result && self.screens.last() == Some(&Screen::Results) {
            let before = (r.shown * 2.5) as u8;
            r.shown += dt;
            let now = (r.shown * 2.5) as u8;
            if now != before && now <= r.stars { let s = Snd::Star(now); self.sounds.push((s, None)); self.version += 1 }
        }
    }

    /// Three, two, one before a game against robots.
    fn count_down(&mut self) {
        let Some(p) = self.play.as_ref().filter(|p| !p.is_remote() && p.is_contest() && self.screens.last() == Some(&Screen::Drive)) else { return };
        let c = p.wait.ceil().max(0.0) as i32;
        if c == self.countdown { return }
        self.countdown = c;
        self.version += 1;
        self.sound(if c == 0 { Snd::Go } else { Snd::Count });
    }

    /// Says when somebody is going round the wrong way, and keeps the table up to date.
    fn look_out(&mut self, dt: f32) {
        let Some(p) = &self.play else { return };
        let Some(b) = &p.now.board else { return };
        let now = (b.order.clone(), p.now.finished.iter().flatten().count());
        if now != self.stood && self.screens.last() == Some(&Screen::Standings) { self.version += 1 }
        self.stood = now;
        let road = &p.course.road;
        if road.line.is_empty() { return }
        let Some(row) = b.rows.get(p.me) else { return };
        let v = p.now.focus[p.me] - p.before.focus[p.me];
        let back = v.dot(road.way(row.way as i32)) < -0.04 && p.now.speed[p.me] > 5.0;
        self.wrong = if back { self.wrong + dt } else { (self.wrong - dt * 3.0).max(0.0) }.min(2.0);
    }

    /// The end of a contest: a best run is kept to race against.
    fn compare(&mut self) {
        let Some(p) = &self.play else { return };
        let (number, me) = (p.level, p.me);
        if p.course.sport != Sport::Laps || p.is_remote() || p.now.board.as_ref().is_some_and(|b| b.rows.len() > 1) { return }
        let Some(time) = p.now.finished[me] else { return };
        if self.best.get(&number).is_none_or(|b| time < b.time) { self.best.insert(number, p.trace(time)); }
    }

    /// Once round: is it the best ever here?
    fn lap(&mut self) {
        let Some(p) = &self.play else { return };
        let Some(row) = p.now.board.as_ref().and_then(|b| b.rows.get(p.me)).copied().filter(|r| r.last > 0.0) else { return };
        let name = p.course.name.to_string();
        let old = self.settings.best_laps.get(&name).copied();
        if old.is_none_or(|o| row.last < o - 0.005) {
            self.settings.best_laps.insert(name, row.last);
            save::save_settings(&self.settings);
            self.say(if let Some(o) = old { format!("{:.2} s. A new best lap, by {:.2}!", row.last, o - row.last) } else { format!("First lap here: {:.2} s", row.last) });
        } else { self.say(format!("{:.2} s", row.last)) }
    }

    fn hear(&mut self) {
        let Some(p) = &mut self.play else { return };
        let me = p.focus(p.me.min(p.builds.len().saturating_sub(1)));
        let (mine, battle) = (p.me, p.is_battle());
        let mut gone = Vec::new();
        let mut back = 0;
        let mut lap = false;
        let pop = |pops: &mut Vec<Pop>, at: Vec3, say: &'static str, big: f32, colour: u32| {
            // One word at a time in one spot.
            if battle && pops.len() < 7 && !pops.iter().any(|q| q.age < 0.35 && q.at.distance(at) < 6.0 && q.big >= big) {
                pops.push(Pop { at: at + Vec3::Y * 6.5, say, big, colour, age: 0.0, life: if big > 1.3 { 1.5 } else { 0.8 }, lean: ((at.x * 7.3 + at.z * 3.1).sin()) * 0.22 })
            }
        };
        let words = |at: Vec3, all: &[&'static str]| all[(at.x * 13.7 + at.z * 5.3).abs() as usize % all.len()];
        for e in std::mem::take(&mut p.events) {
            let (s, at) = match e {
                Event::Hit { at, force, .. } if force > 1.5 => {
                    if at.distance(me) < 14.0 && force > 25.0 { self.shake = (self.shake + (force * 0.004).min(0.5)).min(1.0) }
                    (Snd::Hit(force), at)
                }
                Event::Splash { at } => (Snd::Splash, at),
                Event::Button { .. } => (Snd::Button, me),
                Event::Grapple { at, .. } => (Snd::Hook, at),
                Event::Rocket { at } => (Snd::Rocket, at),
                Event::Kick { at } => (Snd::Kick, at),
                Event::Spark { at, force } => {
                    if force > 14.0 {
                        pop(&mut self.pops, at, words(at, &["Wham!", "Clang!", "Bonk!", "Pow!"]), 0.8, 0xffffff);
                        if at.distance(me) < 14.0 { self.shake = (self.shake + 0.3).min(1.0) }
                    }
                    (Snd::Spark(force), at)
                }
                Event::Break { at, machine } => {
                    pop(&mut self.pops, at, words(at, &["Crunch!", "Snap!", "Crack!", "Rip!", "Smash!"]), 1.1, if machine == mine { 0xff6a50 } else { 0xffcc22 });
                    if machine == mine { self.hurt = 1.0 }
                    if at.distance(me) < 16.0 { self.shake = (self.shake + 0.5).min(1.0) }
                    (Snd::Break, at)
                }
                Event::Out { at, machine } => {
                    self.shake = 1.0;
                    if battle { pop(&mut self.pops, at, if machine == mine { "Ouch!" } else { "K.O.!" }, 1.9, 0xff8a28); gone.push(machine) }
                    (Snd::Out, at)
                }
                Event::Shot { from, to, .. } => (Snd::Shot(to), from),
                Event::Zap { from, to } => (Snd::Zap(to), from),
                Event::Check { at, machine } => {
                    if machine == mine { self.pops.push(Pop { at: at + Vec3::Y * 9.0, say: "Checkpoint!", big: 1.5, colour: 0x5fd06a, age: 0.0, life: 1.6, lean: 0.0 }) }
                    (Snd::Star(2), at)
                }
                Event::Rescue { at, machine } => {
                    if machine == mine { self.pops.push(Pop { at: at + Vec3::Y * 9.0, say: "Try again!", big: 1.1, colour: 0xffffff, age: 0.0, life: 1.2, lean: 0.0 }); back += 1 }
                    (Snd::Fall, at)
                }
                Event::Coin { at, machine } => {
                    if machine == mine { self.pops.push(Pop { at: at + Vec3::Y * 2.5, say: "+1", big: 0.9, colour: 0xffcc22, age: 0.0, life: 0.8, lean: 0.0 }) }
                    (Snd::Coin, at)
                }
                Event::Lap { at, machine, .. } => {
                    if machine != mine { continue }
                    lap = true;
                    (Snd::Star(3), at)
                }
                Event::Boost { at, machine } => {
                    if machine == mine { self.shake = (self.shake + 0.35).min(1.0) }
                    (Snd::Boost, at)
                }
                Event::Goal { at, team } => {
                    self.shake = 1.0;
                    let ours = team == oz_brick::sim::contest::team(mine);
                    self.pops.push(Pop { at: at + Vec3::Y * 9.0, say: if ours { "Goal!" } else { "Against us!" }, big: 2.2, colour: if team == 0 { 0xff6a50 } else { 0x58a8ff }, age: 0.0, life: 2.0, lean: 0.0 });
                    (Snd::Goal, me)
                }
                Event::Whistle => (Snd::Whistle, me),
                _ => continue,
            };
            if self.sounds.len() < 24 { self.sounds.push((s, Some(at))) }
        }
        if lap { self.lap() }
        if back > 0 && let Some(s) = self.slot_mut() { s.falls += back }
        for m in gone.into_iter().filter(|m| *m != mine) {
            let name = self.online.as_ref().and_then(|o| o.room.players.iter().find(|q| q.machine.map(|k| k as usize) == Some(m)).map(|q| q.name.clone())).or_else(|| self.play.as_ref().and_then(|p| p.builds.get(m)).map(|b| b.name.clone()));
            if let Some(n) = name { self.say(format!("{n} is out!")) }
        }
    }

    /// The title screen shows a machine the prover knows can win, on a level the player has seen.
    fn tick_demo(&mut self, dt: f32) {
        if !matches!(self.screen(), Screen::Title | Screen::Slots | Screen::Online | Screen::Credits) && !(self.screen() == Screen::Settings && self.play.is_none() && self.screens.get(1) == Some(&Screen::Settings)) {
            return;
        }
        if self.demo.as_ref().is_none_or(|d| d.over > 2.0 || d.now.time > 30.0) {
            let all = oz_brick::proven::all();
            let shows = [0usize, 9, 16, 31, 46, 61, 77, 92, 12, 107];
            let (n, d, s) = all[shows[self.plays as usize % shows.len()] % all.len()].clone();
            self.plays += 1;
            let mut b = d.build(n);
            dress(&mut b, self.plays);
            let mut p = Play::new(self.plays, n as usize, vec![(b, 0.0)], 0, false);
            p.pilot = Some(Pilot::Proven(d, s));
            self.demo = Some(p);
        }
        if let Some(d) = &mut self.demo { d.advance(dt, Pad::default()); d.events.clear() }
    }

    fn tick_lesson(&mut self) {
        let Some(step) = self.lesson else { return };
        if self.mode != Mode::Story { return }
        let steps = tutor::first_machine();
        if steps.get(step).is_some_and(|s| (s.done)(self)) {
            self.lesson = Some(step + 1).filter(|s| *s < steps.len());
            self.sound(Snd::Star(1));
            self.version += 1;
        }
    }

    // ------------------------------------------------------------------------ together

    fn rule(&mut self, which: u8, by: i32) {
        let Some(p) = self.online.as_mut().and_then(Online::party) else { return };
        let step = |v: u16, by: i32, size: i32, lo: i32, hi: i32| (v as i32 + by * size).clamp(lo, hi) as u16;
        p.set_rules(|r| match which {
            0 => { let i = Match::ALL.iter().position(|m| *m == r.kind).unwrap_or(0) as i32; r.kind = Match::ALL[(i + by).rem_euclid(Match::ALL.len() as i32) as usize] }
            1 if r.kind.sport() != Sport::Cross => {
                let all = levels::places(r.kind.sport());
                let at = all.iter().position(|n| *n == r.level as usize).map_or(0, |i| i as i32 + 1) + by;
                r.level = match at.rem_euclid(all.len() as i32 + 1) { 0 => 0, i => all[i as usize - 1] as u8 };
            }
            1 => r.level = (if r.level == crate::net::HOMEMADE { 0 } else { r.level as i32 } + by).rem_euclid(levels::all().len() as i32 + 1) as u8,
            2 => r.rounds = step(r.rounds as u16, by, 1, 1, 20) as u8,
            3 => r.build_time = step(r.build_time, by, 30, 30, 1200),
            4 => r.drive_time = step(r.drive_time, by, 10, 20, 600),
            5 => r.all_parts = !r.all_parts,
            7 => r.laps = (r.laps as i32 + by).clamp(1, 9) as u8,
            _ => r.bump = !r.bump,
        });
    }

    fn ready(&mut self) {
        let Some(o) = &self.online else { return };
        let build = o.room.phase == Phase::Build;
        if build && let Err(why) = may_start(self.bench.kept(), self.here()) {
            self.sound(Snd::Refuse);
            return self.say(why);
        }
        self.sound(Snd::Press);
        let b = build.then(|| self.bench.kept().clone());
        if let Some(o) = &mut self.online { o.say(Say::Ready(b)) }
    }

    fn tick_online(&mut self, dt: f32, pad: Pad) {
        let Some(mut o) = self.online.take() else { return };
        let before = (o.room.phase, o.room.round);
        let mut old = o.room.clone();
        let mine = o.mine().is_some_and(|p| p.ready);
        let draft = (!mine && may_start(self.bench.kept(), self.here()).is_ok()).then_some(self.bench.kept());
        o.update(dt, pad, draft, &self.settings);
        // The seconds going by are drawn on their own.
        old.left = o.room.left;
        if o.room.phase != Phase::Lobby { for (a, b) in old.players.iter_mut().zip(&o.room.players) { a.ping = b.ping } }
        if o.room != old || o.said != self.heard { self.version += 1; if o.said != self.heard && o.talk.last().is_some_and(|t| t.0 != self.settings.name) { self.sound(Snd::Hover) } self.heard = o.said }
        if let Some(p) = o.course.take() {
            self.stage += 1;
            self.course = Some(Arc::new(p.level()));
        }
        if let Some(t) = o.trouble.take() {
            self.play = None;
            self.mode = Mode::Creative;
            self.jump(&[Screen::Online]);
            return self.say(t);
        }
        let phase = o.room.phase;
        self.level = if phase == Phase::Lobby { self.level } else if o.room.level == crate::net::HOMEMADE { OWN } else { o.room.level as usize };
        // Without a machine in this round there is still somebody to watch.
        let mine = o.mine().and_then(|p| p.machine).map(|m| m as usize);
        if self.watching.is_none() && let Some(p) = self.play.as_ref().filter(|p| p.is_remote()) && mine.is_none_or(|m| p.now.finished.get(m).is_some_and(Option::is_some) || p.now.fell.get(m) == Some(&true)) && phase == Phase::Drive && p.now.finished.get(p.me).is_none_or(|f| f.is_some_and(|t| p.now.time > t + 3.0)) {
            // Yours is in (or down): after a moment, whoever is still going.
            self.watching = (0..p.builds.len()).find(|m| p.now.finished[*m].is_none() && !p.now.fell[*m]);
        }
        // Whoever is out looks on over the shoulder of somebody who is not.
        let out = self.play.as_ref().filter(|p| p.is_remote() && phase == Phase::Drive && p.now.fell.get(p.me) == Some(&true));
        self.lying = if out.is_some() { self.lying + dt } else { 0.0 };
        if self.lying > 2.2 && let Some(p) = out
            && let Some(m) = (0..p.builds.len()).find(|m| p.now.finished[*m].is_none() && !p.now.fell[*m]) { (self.watching, self.lying) = (Some(m), 0.0) }
        let me = self.watching.or(mine).unwrap_or(0);
        if let Some(machines) = o.machines.take() {
            self.plays += 1;
            self.watching = None;
            let me = mine.unwrap_or(0);
            self.play = (!machines.is_empty()).then(|| match &self.course {
                Some(l) if self.level == OWN => Play::remote_on(self.plays, OWN, self.stage, l.clone(), machines, me),
                _ => Play::remote(self.plays, self.level, machines, me),
            });
        }
        if let Some(p) = &mut self.play && p.is_remote() {
            p.me = me.min(p.builds.len().saturating_sub(1));
            let was = p.now.finished.clone();
            for f in o.frames.drain(..) { p.receive(&f) }
            // Yours is a triumph, the others' a bell.
            for (m, t) in p.now.finished.iter().enumerate() {
                if t.is_some() && was.get(m).is_some_and(Option::is_none) { self.sounds.push((if Some(m) == mine { Snd::Win } else { Snd::Star(1) }, None)) }
            }
        }
        o.frames.clear();
        let round = (phase, o.room.round);
        let left = o.room.left;
        let drive = o.room.rules.drive_time as f32;
        self.online = Some(o);
        if round != before {
            match phase {
                Phase::Lobby | Phase::Final => { if phase == Phase::Final { self.sound(Snd::Win) } else { self.play = None } self.jump(&[Screen::Online, Screen::Room]) }
                Phase::Build => {
                    self.play = None;
                    self.watching = None;
                    let keep = self.bench.kept().clone();
                    let owned = self.owned();
                    self.open_bench(if keep.parts.iter().all(|p| p.def().unlock <= owned) { keep } else { Bench::default().build });
                    self.jump(&[Screen::Room, Screen::Bench]);
                    let bare = self.here().ring > 0.0 && self.bench.build.parts.is_empty();
                    self.say(format!("Round {}: {}{}", round.1, self.here().name, if bare { ". Ready-made machines are under Blueprints" } else { "" }));
                    self.sound(Snd::Go);
                }
                Phase::Drive => { self.countdown = -1; self.jump(&[Screen::Room, Screen::Drive]) }
                Phase::Score => { self.jump(&[Screen::Room]); self.sound(Snd::Star(3)) }
            }
        }
        if phase == Phase::Drive {
            let c = (left - drive).ceil().max(0.0) as i32;
            if c != self.countdown {
                self.sound(if c == 0 { Snd::Go } else { Snd::Count });
                self.countdown = c;
                self.version += 1;
            }
        }
    }

    // ------------------------------------------------------------------------ dev

    fn develop(&mut self, d: Dev) {
        if d != Dev::Panel && !self.dev { return }
        self.sound(Snd::Press);
        match d {
            Dev::Panel => { self.dev = true; self.dev_panel = !self.dev_panel; }
            Dev::Unlock => self.bench.owned = u8::MAX,
            Dev::WinLevel => {
                let n = self.level;
                if n > 0 && let Some(s) = self.slot_mut() { s.finish(n, 1, 99.0, 99); self.bench.owned = self.owned(); self.say(format!("Level {n} marked as finished")); }
            }
            Dev::Stars => if let Some(s) = self.slot_mut() { for n in 1..=levels::all().len() { s.finish(n, 3, 5.0, 10); } self.bench.owned = u8::MAX },
            Dev::Pause => if let Some(p) = &mut self.play { p.paused = !p.paused },
            Dev::Step => if let Some(p) = &mut self.play { p.paused = true; p.nudge += 1 },
            Dev::Hop => if let Some(s) = self.play.as_mut().and_then(|p| p.sim.as_mut()) && !s.machines.is_empty() { s.nudge(0, Vec3::Y * 12.0) },
            Dev::Skip => if let Some(s) = self.play.as_mut().and_then(|p| p.sim.as_mut()) && !s.machines.is_empty() { s.teleport(0, Vec3::new(8.0, 1.0, 0.0)) },
            Dev::Autopilot => if let Some(p) = &mut self.play && let Some(w) = oz_brick::proven::all().into_iter().find(|w| w.0 as usize == p.level.max(1)) { p.pilot = if p.pilot.is_some() { None } else { Some(Pilot::Proven(w.1, w.2)) } },
            Dev::LoadWinner(i) => if self.building() {
                let all: Vec<_> = oz_brick::proven::all().into_iter().filter(|w| w.0 as usize == self.level.max(1)).collect();
                if let Some((n, d, _)) = all.get(i as usize) {
                    self.bench.owned = u8::MAX;
                    self.bench.load(d.build(*n));
                    self.bench.centre();
                    self.say(d.name());
                }
            }
        }
    }

    pub fn clip(&self) -> &str {
        &self.clip
    }

    /// Channels that listen to the right stick: then it does not turn the camera.
    pub fn right_stick_taken(&self) -> bool {
        let Some(b) = self.play.as_ref().and_then(|p| p.builds.get(p.me)) else { return false };
        let used: Vec<u8> = b.wires.iter().filter_map(|w| match w.from { Source::Channel(c) => Some(c), Source::Part(_) => None }).collect();
        (0..CHANNELS as u8).filter(|c| used.contains(c)).any(|c| b.channels[c as usize].plus.iter().chain(&b.channels[c as usize].minus).any(|c| matches!(c, Ctl::RUp | Ctl::RDown | Ctl::RLeft | Ctl::RRight)))
    }
}

/// Paints a machine in the colour of its team.
pub fn shirt(b: &mut Build, k: usize) {
    let c = if oz_brick::sim::contest::team(k) == 0 { [0xe2, 0x3b, 0x2e] } else { [0x1f, 0x7a, 0xc8] };
    for p in &mut b.parts { if matches!(p.def().family, Family::Beams | Family::Plates | Family::Motors) { p.colour = c } }
}

/// Colours for show machines, so the title screen is not all grey.
pub fn dress(b: &mut Build, seed: u64) {
    const COATS: [[[u8; 3]; 2]; 5] = [[[0xe2, 0x3b, 0x2e], [0xf5, 0xc5, 0x2a]], [[0x1f, 0x7a, 0xc8], [0xf2, 0xf0, 0xe8]], [[0x2f, 0x9e, 0x58], [0xf5, 0xc5, 0x2a]], [[0xf0, 0x7c, 0x1e], [0x2b, 0x2f, 0x36]], [[0x7b, 0x4f, 0xc4], [0x3f, 0xc7, 0xc0]]];
    let coat = COATS[seed as usize % COATS.len()];
    let mut n = 0;
    for p in &mut b.parts {
        match p.def().family {
            Family::Beams | Family::Plates => { p.colour = coat[n % 2]; n += 1 }
            Family::Motors => p.colour = coat[1],
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oz_brick::catalog::kind;

    fn game() -> Game {
        Game::new(Settings::default())
    }

    fn wait(g: &mut Game, seconds: f32, pad: Pad) {
        for _ in 0..(seconds * 60.0) as usize { g.tick(1.0 / 60.0, pad) }
    }

    #[test]
    fn a_new_story_from_title_to_the_second_level() {
        let mut g = game();
        g.act(Act::Slot(0));
        assert!(g.lesson == Some(0) && g.building());
        g.act(Act::Test);
        assert!(!g.driving(), "an empty mat cannot be driven");
        // Take the starter and do the wiring by hand, as the lesson asks.
        g.act(Act::Starter);
        g.act(Act::Test);
        g.act(Act::ToBench);
        let motors: Vec<_> = g.bench.build.parts.iter().filter(|p| p.kind == kind("motor")).map(|p| (p.id, p.orient().apply(bevy::math::IVec3::X).z)).collect();
        g.act(Act::Tool(Tool::Wire));
        g.act(Act::Channel(0));
        for (id, _) in &motors { g.bench.build.toggle_wire(Source::Channel(0), *id); }
        for i in 0..2 { if motors[i].1 > 0 { g.act(Act::Reverse(i)) } }
        g.act(Act::Go(Screen::Controller));
        g.act(Act::Listen(0, true));
        g.act(Act::Assign(Ctl::LUp));
        assert_eq!(g.bench.build.channels[0].minus, vec![Ctl::LDown], "the other end of the stick is filled in");
        g.act(Act::Back);
        g.act(Act::Test);
        assert!(g.driving());
        wait(&mut g, 8.0, Pad::default().with(Ctl::LUp, 1.0));
        assert_eq!(g.screen(), Screen::Results, "the starter crosses the first gap");
        assert!(g.result.as_ref().unwrap().stars >= 1 && g.lesson.is_none());
        assert!(g.slot().unwrap().open(2) && !g.fresh.is_empty());
        g.act(Act::Next);
        assert_eq!((g.level, g.screen()), (2, Screen::NewParts));
        g.act(Act::Back);
        assert_eq!(g.screen(), Screen::Story);
        g.act(Act::Level(9));
        assert_eq!(g.level, 2, "locked levels stay locked");
    }

    #[test]
    fn falling_puts_you_back_on_the_mat() {
        let mut g = game();
        g.act(Act::Creative);
        g.act(Act::Level(25));
        g.act(Act::Starter);
        g.bench.change(|b| { tests_wire(b) });
        g.act(Act::Test);
        let first = g.play.as_ref().unwrap().id;
        wait(&mut g, 12.0, Pad::default().with(Ctl::LUp, 1.0));
        assert!(g.driving() && g.play.as_ref().unwrap().id > first, "it fell and started again");
        g.act(Act::Back);
        assert_eq!(g.screen(), Screen::Pause);
        g.act(Act::ToBench);
        assert!(g.building() && g.play.is_none());
    }

    fn tests_wire(b: &mut Build) {
        let motors: Vec<_> = b.parts.iter().filter(|p| p.kind == kind("motor")).map(|p| (p.id, p.orient().apply(bevy::math::IVec3::X).z)).collect();
        for (id, z) in motors { b.wire(0, id, -z as f32) }
        b.channels[0].plus = vec![Ctl::LUp];
    }

    #[test]
    fn watching_a_winner_wins_but_gives_no_stars() {
        let mut g = game();
        g.act(Act::Slot(1));
        g.act(Act::Watch);
        wait(&mut g, 20.0, Pad::default());
        assert!(g.result.as_ref().is_some_and(|r| r.watched));
        assert_eq!(g.slot().unwrap().stars(), 0);
    }

    #[test]
    fn puzzles_have_benches_rules_and_stars_of_their_own() {
        let mut g = game();
        g.act(Act::Creative);
        g.act(Act::Starter);
        let car = g.bench.build.parts.len();
        g.act(Act::Go(Screen::Puzzles));
        assert_eq!((g.screen(), g.level), (Screen::Puzzles, puzzles::FIRST));
        g.act(Act::Begin);
        assert!(g.building() && g.bench.build.parts.is_empty(), "a bench of its own");
        g.tick(0.016, Pad::default());
        g.act(Act::Part(kind("wheel_m")));
        assert_ne!(g.bench.part, kind("wheel_m"), "no wheels here");
        g.act(Act::Starter);
        g.act(Act::Test);
        assert!(!g.driving(), "nor by the back door");
        for a in puzzles::answers().iter().take(2) {
            g.bench.load((a.build)());
            g.act(Act::Test);
            assert!(g.driving());
            for _ in 0..60 * 20 {
                if g.result.is_some() { break }
                let p = g.play.as_ref().unwrap();
                let pad = if p.now.time < 0.33 { Pad::default() } else { (a.drive)(p.sim.as_ref().unwrap(), 0) };
                g.tick(1.0 / 60.0, pad);
            }
            assert!(g.result.as_ref().is_some_and(|r| !r.watched && r.stars > 0), "{}", a.name);
            g.act(Act::ToBench);
        }
        assert!(g.puzzles["On Foot"].stars > 0);
        g.act(Act::Test);
        g.act(Act::Go(Screen::Puzzles));
        g.act(Act::Level(puzzles::FIRST + 1));
        g.act(Act::Watch);
        wait(&mut g, 12.0, Pad::default());
        assert!(g.result.as_ref().is_some_and(|r| r.watched) && !g.puzzles.get("Pocket Money").is_some_and(|p| p.stars > 0), "watching is not solving");
        g.act(Act::TakeWinner);
        g.act(Act::Creative);
        assert_eq!(g.bench.build.parts.len(), car, "the creative machine is still there");
        g.tick(0.016, Pad::default());
        g.act(Act::Part(kind("wheel_m")));
        assert_eq!(g.bench.part, kind("wheel_m"));
    }

    #[test]
    fn settings_move_with_buttons_alone() {
        let mut g = game();
        for (i, r) in save::rows().iter().enumerate() {
            match r.kind {
                RowKind::Toggle(_) => { g.act(Act::Flip(i)); g.act(Act::Flip(i)) }
                RowKind::Pick(..) => { g.act(Act::Cycle(i, 1)); g.act(Act::Cycle(i, -1)) }
                RowKind::Slide(..) => {
                    let f = g.fraction(Slide::Row(i));
                    g.act(Act::Nudge(Slide::Row(i), if f < 0.5 { 1 } else { -1 }));
                    assert_ne!(g.fraction(Slide::Row(i)), f, "{} does not move", r.name);
                }
            }
        }
    }

    #[test]
    fn any_job_can_be_given_another_key() {
        let mut g = game();
        for job in Job::all() { for slot in 0..SLOTS {
            g.act(Act::BindJob(job, slot));
            assert_eq!(g.hear, Some((job, slot)));
            let to = if slot == crate::controls::PAD_SLOT { "PAD Y" } else { "CTRL+F9" };
            let to = if oz_input::bind::Bind::parse(to).is_some() || slot != crate::controls::PAD_SLOT { to } else { "" };
            g.heard(to);
            assert_eq!(g.hear, None);
            assert_eq!(controls::bound(&g.settings, job, slot), to, "{}", job.name());
            g.act(Act::ClearJob(job));
            assert!((0..SLOTS).all(|s| controls::bound(&g.settings, job, s).is_empty()));
            g.act(Act::ResetJob(job));
        } }
        g.act(Act::Defaults);
        assert!(g.settings.jobs.is_empty(), "as it came: {:?}", g.settings.jobs);
    }

    #[test]
    fn a_slide_is_one_undo_step() {
        let mut g = game();
        g.act(Act::Creative);
        g.bench.load(tutor::starter());
        g.bench.change(tests_wire);
        for i in 0..10 { g.act(Act::Slide(Slide::Gain(0), i as f32 / 10.0)) }
        assert!(g.bench.build.wires[0].gain.abs() > 0.8);
        g.act(Act::Undo);
        assert_eq!(g.bench.build.wires[0].gain.abs(), 1.0);
        assert_eq!(g.bench.build.wires.len(), 2);
    }

    #[test]
    fn making_a_level_driving_it_and_keeping_it() {
        let mut g = game();
        g.act(Act::Go(Screen::Makers));
        g.act(Act::Make(Make::New));
        assert!(g.making());
        g.maker.picked = Some(0);
        g.act(Act::Make(Make::Move(0, -2)));
        g.act(Act::Make(Make::Test));
        assert!(g.driving() && g.trying && g.level == OWN);
        wait(&mut g, 12.0, Pad::default().with(Ctl::LUp, 1.0));
        assert_eq!(g.screen(), Screen::Results);
        assert!(g.maker.plan.won, "winning it proves it");
        g.act(Act::Next);
        assert!(g.making() && g.play.is_none() && !g.trying);
        g.act(Act::Make(Make::Save));
        g.act(Act::Back);
        assert_eq!((g.screen(), g.plans.len()), (Screen::Makers, 1));
        // Playing it is like any other level, with a bench to build on.
        g.act(Act::Make(Make::Play(0)));
        assert!(g.building() && g.level == OWN && g.here().name == "My Level");
        g.act(Act::Starter);
        g.bench.change(tests_wire);
        g.act(Act::Test);
        wait(&mut g, 12.0, Pad::default().with(Ctl::LUp, 1.0));
        assert_eq!(g.screen(), Screen::Results);
        g.act(Act::Next);
        assert_eq!(g.screen(), Screen::Makers);
    }

    #[test]
    fn trying_a_level_leaves_the_story_machine_alone() {
        let mut g = game();
        g.act(Act::Slot(0));
        g.act(Act::Starter);
        let mine = g.bench.build.clone();
        g.act(Act::Go(Screen::Makers));
        g.act(Act::Make(Make::New));
        g.act(Act::Make(Make::Test));
        g.act(Act::Back);
        assert!(g.making());
        assert_eq!(g.stories[0].as_ref().unwrap().bench.as_ref(), Some(&mine));
        g.act(Act::Creative);
        assert!(g.bench.build.parts.is_empty(), "nor does it turn up in creative");
    }

    #[test]
    fn a_whole_match_against_robots() {
        let mut g = game();
        g.act(Act::Go(Screen::Online));
        g.act(Act::Robots);
        wait(&mut g, 0.2, Pad::default());
        assert_eq!((g.screen(), g.online.as_ref().unwrap().room.players.len()), (Screen::Room, 4));
        g.act(Act::Go(Screen::Levels));
        g.act(Act::Level(1));
        g.act(Act::Back);
        for _ in 0..4 { g.act(Act::Rule(2, -1)) }
        g.act(Act::StartMatch);
        wait(&mut g, 0.2, Pad::default());
        assert!(g.building() && g.level == 1, "{:?}", g.screens);
        g.act(Act::Starter);
        g.bench.change(tests_wire);
        // Trying it out first does not hand it in.
        g.act(Act::Test);
        wait(&mut g, 1.0, Pad::default());
        assert!(g.driving());
        g.act(Act::ToBench);
        g.act(Act::Ready);
        wait(&mut g, 0.3, Pad::default());
        assert!(g.driving() && g.play.as_ref().unwrap().is_remote(), "{:?}", g.screens);
        for _ in 0..70 { if g.online.as_ref().unwrap().room.phase != Phase::Drive { break } wait(&mut g, 1.0, Pad::default().with(Ctl::LUp, 1.0)) }
        let room = &g.online.as_ref().unwrap().room;
        assert_eq!((g.screen(), room.phase), (Screen::Room, Phase::Score));
        assert!(room.players.iter().any(|p| !p.robot() && p.time.is_some()), "{:?}", room.players);
        g.act(Act::Ready);
        wait(&mut g, 0.3, Pad::default());
        assert_eq!(g.online.as_ref().unwrap().room.phase, Phase::Final);
        g.act(Act::ToLobby);
        wait(&mut g, 0.2, Pad::default());
        g.act(Act::Back);
        g.act(Act::Yes);
        assert!(g.online.is_none() && g.screen() == Screen::Online);
    }

    #[test]
    fn a_shared_level_survives_the_trip() {
        let mut p = Plan::default();
        for k in Kind::ALL { p.pieces.push(oz_brick::levels::custom::Piece::new(k, Vec3::new(20.0, 0.5, 0.0))) }
        p.tidy();
        assert_eq!(save::unshare_plan(&format!("look at this:\n{}\n", save::share_plan(&p))), Some(p));
        assert_eq!(save::unshare_plan("GAPLEVEL1:{\"name\":3}"), None);
    }

    #[test]
    fn the_title_demo_plays_by_itself() {
        let mut g = game();
        wait(&mut g, 3.0, Pad::default());
        assert!(g.demo.is_some());
    }

    #[test]
    fn every_game_against_robots_from_the_title_to_the_table_and_again() {
        for (sport, _) in [(Sport::Laps, 0), (Sport::Battle, 0), (Sport::Gold, 0), (Sport::Hill, 0), (Sport::Sumo, 0), (Sport::Football, 0)] {
            let mut g = game();
            (g.settings.rivals, g.settings.laps) = (2, 1);
            g.act(Act::Go(Screen::Games));
            assert_eq!(g.screen(), Screen::Games);
            g.act(Act::Sport(sport));
            assert!(levels::places(sport).contains(&g.level));
            g.act(Act::Quick);
            assert!(g.driving(), "{sport:?}: {:?}", g.screen());
            assert_eq!(g.play.as_ref().unwrap().builds.len(), 3);
            if sport == Sport::Battle { continue }
            assert!(g.play.as_ref().unwrap().wait > 2.0);
            wait(&mut g, 2.0, Pad::default());
            assert_eq!(g.play.as_ref().unwrap().now.time, 0.0, "nobody moves before go");
            for _ in 0..300 { if g.screen() == Screen::Standings { break } wait(&mut g, 1.0, Pad::default()) }
            assert_eq!(g.screen(), Screen::Standings, "{sport:?} never ends");
            assert_eq!(g.play.as_ref().unwrap().now.board.as_ref().unwrap().order.len(), 3);
            g.act(Act::Afresh);
            assert!(g.driving() && g.play.as_ref().unwrap().wait > 2.0);
            // Back from there to the games, and on to the title.
            g.act(Act::Go(Screen::Games));
            assert!(g.play.is_none() && g.screen() == Screen::Games);
            g.act(Act::Back);
            assert_eq!(g.screen(), Screen::Title);
        }
    }

    #[test]
    fn alone_on_a_track_the_best_run_and_the_best_lap_are_kept() {
        let mut g = game();
        (g.settings.rivals, g.settings.laps) = (0, 1);
        g.act(Act::Go(Screen::Games));
        g.act(Act::Quick);
        assert_eq!(g.play.as_ref().unwrap().builds.len(), 1);
        for _ in 0..60 * 240 {
            if g.screen() == Screen::Standings { break }
            // A robot's hands on the player's controls.
            let pad = { let p = g.play.as_mut().unwrap(); let s = p.sim.as_mut().unwrap(); racers::mind(s, 0); racers::play(s, 0, 1.0) };
            g.tick(1.0 / 60.0, pad);
        }
        assert_eq!(g.screen(), Screen::Standings);
        assert!(g.best.contains_key(&g.level));
        assert!(g.settings.best_laps.values().all(|t| *t > 5.0) && g.settings.best_laps.len() == 1);
        g.act(Act::ToBench);
        assert!(g.building() && !g.bench.build.parts.is_empty(), "the machine that was driven is on the bench");
    }

    #[test]
    fn what_is_in_hand_belongs_to_the_machine() {
        let mut g = Game::new(Settings { public_lobby: false, ..Settings::default() });
        g.act(Act::Creative);
        g.act(Act::Starter);
        let whole = g.bench.build.clone();
        g.act(Act::SelectAll);
        g.act(Act::Lift);
        assert!(g.bench.build.parts.is_empty(), "all of it is in hand");
        // Lifting again, a second press in a hurry, used to be the end of the game.
        g.act(Act::Lift);
        g.save();
        assert_eq!(g.creative.build, whole, "saved whole");
        g.act(Act::Save);
        assert_eq!(g.garage.last().map(|b| b.parts.len()), Some(whole.parts.len()));
        g.act(Act::Test);
        assert!(g.driving());
        assert_eq!(g.play.as_ref().unwrap().builds[0].parts.len(), whole.parts.len());
    }

    #[test]
    fn names_can_be_read_everywhere() {
        let mut g = Game::new(Settings::default());
        g.act(Act::Creative);
        for typed in ["Zoë's 日本 car", "\u{202e}\n\t", "   ", "a name that goes on and on and on and on"] {
            g.act(Act::Type(Field::BuildName));
            g.text = typed.into();
            g.act(Act::Enter);
            let n = &g.bench.build.name;
            assert!(!n.is_empty() && n.len() <= 24 && n.trim() == n && n.is_ascii(), "{n:?}");
        }
    }
}
