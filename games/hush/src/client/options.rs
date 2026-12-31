//! What a player can change, and the file it is kept in.

use crate::sim::menu::{Row, Shape, Tone, View};
use bevy::prelude::*;
use oz_shell::Shared;
use oz_input::hands::{Action, ActionMap, Bind, Devices, map::Slot};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub enum Do {
    North, South, West, East, Sprint, Light, Heavy, Block, Dodge, Act, Cast, Item, Swap, Art, Lamp, Lock, SpellNext, SpellBack, ItemNext, Pack, Map, Pause, Ping, Say,
}

const fn k(key: KeyCode) -> Option<Bind> {
    Some(Bind::Key(key))
}
const fn m(button: MouseButton) -> Option<Bind> {
    Some(Bind::Mouse(button))
}
const fn p(button: GamepadButton) -> Option<Bind> {
    Some(Bind::Pad(button))
}

impl Action for Do {
    #[rustfmt::skip]
    fn all() -> &'static [Self] {
        &[
            Do::North, Do::South, Do::West, Do::East, Do::Sprint, Do::Light, Do::Heavy, Do::Block, Do::Dodge, Do::Act, Do::Cast, Do::Item, Do::Swap, Do::Art,
            Do::Lamp, Do::Lock, Do::SpellNext, Do::SpellBack, Do::ItemNext, Do::Pack, Do::Map, Do::Pause, Do::Ping, Do::Say,
        ]
    }
    fn id(self) -> &'static str {
        [
            "north", "south", "west", "east", "sprint", "light", "heavy", "block", "dodge", "act", "cast", "item", "swap", "art", "lamp", "lock", "spell_next",
            "spell_back", "item_next", "pack", "map", "pause", "ping", "say",
        ][self as usize]
    }
    fn title(self) -> &'static str {
        [
            "WALK FORWARD", "WALK BACK", "STEP LEFT", "STEP RIGHT", "RUN", "STRIKE", "HEAVY STRIKE", "BLOCK", "DODGE", "USE, OPEN, SPEAK", "CAST THE SPELL",
            "USE THE THING READY", "OTHER WEAPON", "THE ART (OR HEAVY WHILE BLOCKING)", "LAMP", "LOCK ON", "NEXT SPELL", "LAST SPELL", "NEXT THING", "PACK", "MAP", "PAUSE", "POINT IT OUT TO FRIENDS", "SAY SOMETHING",
        ][self as usize]
    }
    fn defaults(self) -> [Option<Bind>; 2] {
        use GamepadButton as G;
        use KeyCode as K;
        match self {
            Do::North => [k(K::KeyW), None],
            Do::South => [k(K::KeyS), None],
            Do::West => [k(K::KeyA), None],
            Do::East => [k(K::KeyD), None],
            Do::Sprint => [k(K::ShiftLeft), p(G::LeftThumb)],
            Do::Light => [m(MouseButton::Left), p(G::RightTrigger2)],
            Do::Heavy => [k(K::KeyR), p(G::RightTrigger)],
            Do::Block => [m(MouseButton::Right), p(G::LeftTrigger2)],
            Do::Dodge => [k(K::Space), p(G::East)],
            Do::Act => [k(K::KeyE), p(G::South)],
            Do::Cast => [k(K::KeyQ), p(G::LeftTrigger)],
            Do::Item => [k(K::KeyF), p(G::West)],
            Do::Swap => [k(K::KeyX), p(G::North)],
            Do::Art => [k(K::KeyT), None],
            Do::Lamp => [k(K::KeyL), p(G::DPadUp)],
            Do::Lock => [m(MouseButton::Middle), p(G::RightThumb)],
            Do::SpellNext => [k(K::Digit2), p(G::DPadRight)],
            Do::SpellBack => [k(K::Digit1), p(G::DPadLeft)],
            Do::ItemNext => [k(K::KeyG), p(G::DPadDown)],
            Do::Pack => [k(K::Tab), p(G::Select)],
            Do::Map => [k(K::KeyM), None],
            Do::Pause => [k(K::Escape), p(G::Start)],
            Do::Ping => [k(K::KeyC), None],
            Do::Say => [k(K::KeyV), None],
        }
    }
}

/// Everything that can be set, but for the buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub enum Set {
    // The picture.
    Pixels, Detail, Inks, Dither, Bright, View, Shadows, Full, Vsync,
    // What the head and the screen do.
    Shake, Bob, Flash, Numbers, Words, Compass, Bar, Blood,
    // Sound.
    Volume, Music, Voices, Captions,
    // Hands.
    Mouse, StickX, StickY, Dead, Invert, RunHolds, BlockHolds, Magnet, Rumble,
    // The fight.
    Hard, Window, Marks, Teach, Fright,
    // Hands again.
    Swing, Buttons, Sticks, Feel,
}

enum Kind {
    /// From, to, by.
    Level(i32, i32, i32),
    Flag,
    Pick(&'static [&'static str]),
}

struct Knob {
    #[cfg_attr(not(test), allow(dead_code))]
    set: Set,
    page: usize,
    id: &'static str,
    title: &'static str,
    kind: Kind,
    usual: i32,
    about: &'static str,
}

/// What [`Set::RunHolds`] can be, besides nought: held.
pub const RUN_ONCE: i32 = 1;
pub const RUN_ONCE_ON_PAD: i32 = 2;

const PAGES: [&str; 5] = ["PICTURE", "SCREEN", "SOUND", "HANDS", "THE FIGHT"];
const ROWS: [u32; 6] = [240, 300, 360, 480, 720, 0];

const fn knob(set: Set, page: usize, id: &'static str, title: &'static str, kind: Kind, usual: i32, about: &'static str) -> Knob {
    Knob { set, page, id, title, kind, usual, about }
}

/// In the order of [`Set`].
const KNOBS: [Knob; 39] = [
    knob(Set::Pixels, 0, "pixels", "PIXELS", Kind::Pick(&["HUGE", "LARGE", "OLD", "FINE", "FINER", "ALL OF THEM"]), 3, "HOW LARGE EACH ONE IS. LARGER IS OLDER, AND FASTER TO DRAW."),
    knob(Set::Detail, 0, "detail", "DETAIL", Kind::Pick(&["AUTO", "LOW", "MEDIUM", "HIGH"]), 0, "HOW MUCH IS DRAWN. AUTO WATCHES HOW FAST YOUR MACHINE KEEPS UP."),
    knob(Set::Inks, 0, "inks", "OLD COLOURS", Kind::Level(0, 100, 10), 70, "HOW CLOSELY THE PICTURE KEEPS TO FORTY-SIX COLOURS, AS AN OLD CARD WOULD."),
    knob(Set::Dither, 0, "speckle", "SPECKLE", Kind::Level(0, 100, 10), 40, "THE DOTS BETWEEN ONE COLOUR AND THE NEXT."),
    knob(Set::Bright, 0, "bright", "BRIGHTNESS", Kind::Level(50, 170, 5), 100, "TURN IT UP UNTIL YOU CAN JUST SEE THE CORNERS. NO FARTHER."),
    knob(Set::View, 0, "width", "WIDTH OF VIEW", Kind::Level(60, 120, 2), 84, "IN DEGREES, ACROSS A WIDE SCREEN."),
    knob(Set::Shadows, 0, "shadows", "LAMP SHADOWS", Kind::Flag, 1, "THE LAMP IN YOUR HAND THROWS THEM. TURN IT OFF ON A SLOW MACHINE."),
    knob(Set::Full, 0, "full", "WHOLE SCREEN", Kind::Flag, 0, ""),
    knob(Set::Vsync, 0, "vsync", "WAIT FOR THE SCREEN", Kind::Flag, 1, "STOPS THE PICTURE TEARING. OFF ANSWERS THE HAND A LITTLE SOONER."),
    knob(Set::Shake, 1, "shake", "SHAKE", Kind::Level(0, 100, 10), 80, "HOW HARD THE VIEW IS KNOCKED ABOUT BY A BLOW."),
    knob(Set::Bob, 1, "bob", "WALKING SWAY", Kind::Level(0, 100, 10), 80, "TURN IT DOWN IF WALKING MAKES YOU ILL."),
    knob(Set::Flash, 1, "flash", "FLASHES", Kind::Flag, 1, "BRIGHT FLASHES WHEN THINGS ARE STRUCK, AND A LAMP THAT FAILS."),
    knob(Set::Numbers, 1, "numbers", "NUMBERS ON HITS", Kind::Flag, 1, "HOW MUCH EACH BLOW DID."),
    knob(Set::Words, 1, "words", "SIZE OF WORDS", Kind::Pick(&["SMALL", "PLAIN", "LARGE", "LARGER"]), 1, "OF EVERYTHING WRITTEN ON THE SCREEN."),
    knob(Set::Compass, 1, "compass", "LITTLE MAP", Kind::Flag, 1, "THE ROUND MAP IN THE CORNER."),
    knob(Set::Bar, 1, "bar", "COMPASS", Kind::Flag, 1, "THE LINE AT THE TOP: WHICH WAY YOU LOOK, AND WHERE THINGS LIE."),
    knob(Set::Blood, 1, "blood", "BLOOD", Kind::Flag, 1, ""),
    knob(Set::Volume, 2, "volume", "EVERYTHING", Kind::Level(0, 100, 5), 80, "BEST WITH SOMETHING OVER YOUR EARS. THEY MAKE NOISE BEFORE YOU SEE THEM."),
    knob(Set::Music, 2, "music", "MUSIC", Kind::Level(0, 100, 5), 60, ""),
    knob(Set::Voices, 2, "voices", "WHAT IS IN THE DARK", Kind::Level(0, 100, 5), 80, "BREATH, FOOTSTEPS, AND THINGS FARTHER OFF."),
    knob(Set::Captions, 2, "captions", "SOUNDS IN WORDS", Kind::Flag, 0, "WRITES WHAT IS HEARD, AND WHICH SIDE IT CAME FROM."),
    knob(Set::Mouse, 3, "mouse", "MOUSE SPEED", Kind::Level(5, 200, 5), 50, ""),
    knob(Set::StickX, 3, "stick", "STICK SPEED, ACROSS", Kind::Level(5, 200, 5), 50, ""),
    knob(Set::StickY, 3, "stick_up", "STICK SPEED, UP", Kind::Level(5, 200, 5), 40, ""),
    knob(Set::Dead, 3, "deadzone", "STICK DEAD ZONE", Kind::Level(2, 40, 2), 14, "TURN IT UP IF THE VIEW DRIFTS WITH NOBODY TOUCHING IT."),
    knob(Set::Invert, 3, "invert", "UP IS DOWN", Kind::Flag, 0, "FOR THOSE WHO LEARNED IT THE OTHER WAY ROUND."),
    knob(Set::RunHolds, 3, "running", "RUN", Kind::Pick(&["HOLD", "PRESS ONCE", "ONCE ON A PAD"]), RUN_ONCE_ON_PAD, "WHETHER THE BUTTON MUST BE HELD. PRESSED ONCE, YOU RUN UNTIL YOU STOP WALKING."),
    knob(Set::BlockHolds, 3, "block", "BLOCK", Kind::Pick(&["HOLD", "PRESS ONCE"]), 0, "WHETHER THE BUTTON MUST BE HELD."),
    knob(Set::Magnet, 3, "magnet", "AIM HELP ON A PAD", Kind::Level(0, 100, 10), 50, "THE VIEW SLOWS AS IT CROSSES SOMETHING THAT WANTS YOU DEAD."),
    knob(Set::Rumble, 3, "rumble", "RUMBLE", Kind::Level(0, 100, 10), 100, ""),
    knob(Set::Hard, 4, "hard", "HOW HARD THEY HIT", Kind::Pick(&["GENTLY", "FAIRLY", "AS THEY MEAN IT", "CRUELLY"]), 2, "ONLY YOU ARE HURT LESS OR MORE. CHANGE IT WHENEVER YOU LIKE; NOTHING IS HELD AGAINST YOU."),
    knob(Set::Window, 4, "window", "TIME TO ANSWER", Kind::Level(50, 200, 10), 100, "HOW LONG A DODGE OR A SHIELD HAS TO BE PERFECT."),
    knob(Set::Marks, 4, "marks", "MARKS OVER HEADS", Kind::Flag, 1, "THE RING, THE DIAMOND, THE TRIANGLE AND THE DART. WITHOUT THEM YOU MUST WATCH THE HANDS."),
    knob(Set::Teach, 4, "teach", "LESSONS", Kind::Flag, 1, "A LINE ON WHAT TO PRESS, THE FIRST TIME IT WOULD HELP. TURN IT OFF AND ON TO BE TOLD EVERYTHING AGAIN."),
    knob(Set::Fright, 4, "fright", "FRIGHTS", Kind::Pick(&["NONE SUDDEN", "SOME", "ALL OF THEM"]), 2, "THINGS THAT ARE NOT THERE, AND THINGS THAT ARE. NONE SUDDEN KEEPS THE DARK AND LEAVES OUT THE JUMPING."),
    knob(Set::Swing, 3, "swing", "BLOWS FIND THEIR WAY", Kind::Level(0, 100, 10), 60, "ON A PAD, A STRIKE TURNS YOU A LITTLE TOWARDS WHAT IT WAS MEANT FOR."),
    knob(Set::Buttons, 3, "buttons", "PAD: STRIKE WITH", Kind::Pick(&["TRIGGERS", "BUMPERS", "FACE BUTTONS"]), 0, "TRIGGERS: RIGHT STRIKES, LEFT BLOCKS. BUMPERS: THE SAME, ONE UP. FACE BUTTONS: FOR HANDS THAT LEARNED ON AN OLDER PAD. EVERY BUTTON CAN STILL BE CHANGED BY ITSELF."),
    knob(Set::Sticks, 3, "sticks", "SWAP THE STICKS", Kind::Flag, 0, "WALK WITH THE RIGHT ONE, LOOK WITH THE LEFT."),
    knob(Set::Feel, 3, "feel", "FEEL THEM COMING", Kind::Flag, 1, "THE PAD TICKS IN YOUR HAND JUST BEFORE A BLOW LANDS, AND BEATS WHEN THERE IS NOT MUCH LEFT OF YOU."),
];

#[derive(Resource, Clone, Debug)]
pub struct Options {
    now: [i32; KNOBS.len()],
    pub binds: ActionMap<Do>,
    /// Which of the lessons have been had: a bit for each.
    pub taught: u64,
}

/// Puts the names of buttons where a text has `{light}` and the like.
pub fn name_buttons(text: &str, o: &Options, d: &Devices) -> String {
    if !text.contains('{') {
        return text.into();
    }
    let pad = d.is_pad();
    let (walk, look) = if !pad {
        ([Do::North, Do::West, Do::South, Do::East].iter().map(|a| o.binds.prompt(d, *a)).collect::<Vec<_>>().join(" "), "THE MOUSE")
    } else if o.on(Set::Sticks) {
        ("RIGHT STICK".into(), "LEFT STICK")
    } else {
        ("LEFT STICK".into(), "RIGHT STICK")
    };
    let mut said = text.replace("{walk}", &walk).replace("{look}", look);
    for a in Do::all() {
        let slot = format!("{{{}}}", a.id());
        if said.contains(&slot) {
            let mut name = o.binds.prompt(d, *a);
            // There is no button for these on a pad: they are had another way.
            let none = pad && o.binds.get(*a, Slot::Pad).is_none();
            if none && *a == Do::Map {
                name = format!("HOLD {}", o.binds.prompt(d, Do::Pack));
            } else if none && *a == Do::Say {
                name = format!("{0} {0}", o.binds.prompt(d, Do::Act));
            } else if none && *a == Do::Art {
                name = format!("{} AND {} TOGETHER", o.binds.prompt(d, Do::Block), o.binds.prompt(d, Do::Heavy));
            } else if none && *a == Do::Ping {
                name = o.binds.prompt(d, Do::Act);
            }
            said = said.replace(&slot, &name);
        }
    }
    said.replace("MOUSE1", "LEFT MOUSE").replace("MOUSE2", "RIGHT MOUSE").replace("MOUSE3", "MIDDLE MOUSE")
}

impl Default for Options {
    fn default() -> Self {
        Self { now: std::array::from_fn(|i| KNOBS[i].usual), binds: ActionMap::default(), taught: 0 }
    }
}

/// Which arrangement of the pad the settings were written for.
const LAYOUT: &str = "layout=2";

/// With a folder of its own (`HUSH_HOME`) nothing of the player's other games is touched.
fn kept_apart() -> bool {
    std::env::var_os("HUSH_HOME").is_some()
}

/// Where delvers and settings live.
pub fn home() -> PathBuf {
    if let Some(dir) = std::env::var_os("HUSH_HOME") {
        return dir.into();
    }
    oz_engine::files::config_dir().map_or_else(|| PathBuf::from("hush-saves"), |dir| dir.join("hush"))
}

impl Kind {
    fn hold(&self, v: i32) -> i32 {
        match self {
            Kind::Level(low, high, _) => v.clamp(*low, *high),
            Kind::Flag => v.clamp(0, 1),
            Kind::Pick(names) => v.clamp(0, names.len() as i32 - 1),
        }
    }
}

impl Options {
    pub fn n(&self, set: Set) -> i32 {
        self.now[set as usize]
    }
    pub fn on(&self, set: Set) -> bool {
        self.n(set) != 0
    }
    /// A level out of a hundred, as a share.
    pub fn part(&self, set: Set) -> f32 {
        self.n(set) as f32 / 100.0
    }
    /// Rows of pixels the world is drawn in; 0 is as many as the window has.
    pub fn rows(&self) -> u32 {
        ROWS[self.n(Set::Pixels) as usize]
    }

    fn file() -> PathBuf {
        home().join("options.txt")
    }

    pub fn load() -> Self {
        let mut o = Self::default();
        if let Ok(text) = std::fs::read_to_string(Self::file()) {
            o.read(&text);
            o.binds.untangle();
        }
        if !kept_apart() && let Some(shared) = Shared::kept() {
            o.take(&shared);
        }
        o
    }

    fn set(&mut self, set: Set, to: i32) {
        self.now[set as usize] = KNOBS[set as usize].kind.hold(to);
    }

    /// What the player set for every game counts here as well.
    fn take(&mut self, shared: &Shared) {
        self.set(Set::Volume, (shared.volume * 100.0).round() as i32);
        self.set(Set::Full, i32::from(shared.fullscreen));
        self.set(Set::Vsync, i32::from(shared.vsync));
    }

    fn give(&self, shared: &mut Shared) {
        (shared.volume, shared.fullscreen, shared.vsync) = (self.part(Set::Volume), self.on(Set::Full), self.on(Set::Vsync));
    }

    fn read(&mut self, text: &str) {
        // Block and strike went to the triggers after the first builds; what those wrote down
        // was only what came with them.
        let old = !text.lines().any(|l| l.trim() == LAYOUT);
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let (key, value) = (key.trim(), value.trim());
            if old && key.starts_with("pad.") {
                continue;
            }
            if let Some((i, k)) = KNOBS.iter().enumerate().find(|(_, k)| k.id == key) {
                if let Ok(v) = value.parse() {
                    self.now[i] = k.kind.hold(v);
                }
            } else if key == "taught" {
                self.taught = value.parse().unwrap_or(0);
            } else {
                self.binds.load_line(key, value);
            }
        }
    }

    fn write(&self) -> String {
        let mut text: String = KNOBS.iter().zip(self.now).map(|(k, v)| format!("{}={v}\n", k.id)).collect();
        text.push_str(&format!("{LAYOUT}\n"));
        text.push_str(&format!("taught={}\n", self.taught));
        text.push_str(&self.binds.save_lines());
        text
    }

    pub fn save(&self) {
        let path = Self::file();
        let written = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&path, self.write()));
        if let Err(error) = written {
            warn!("Could not keep the settings: {error}");
        }
        if !kept_apart() {
            let was = Shared::load();
            let mut shared = was.clone();
            self.give(&mut shared);
            if shared != was || Shared::kept().is_none() {
                shared.save();
            }
        }
    }

    /// Gives the pad's buttons to what they do in the arrangement that was picked.
    fn arrange(&mut self) {
        use GamepadButton as G;
        for action in Do::all() {
            if let Some(bind) = action.defaults()[1] {
                self.binds.set(*action, bind);
            }
        }
        let moved: &[(Do, G)] = match self.n(Set::Buttons) {
            1 => &[(Do::Light, G::RightTrigger), (Do::Heavy, G::RightTrigger2), (Do::Block, G::LeftTrigger), (Do::Cast, G::LeftTrigger2)],
            2 => &[(Do::Light, G::West), (Do::Heavy, G::North), (Do::Item, G::RightTrigger), (Do::Swap, G::RightTrigger2)],
            _ => &[],
        };
        for (action, button) in moved {
            self.binds.set(*action, Bind::Pad(*button));
        }
    }

    /// The stick that walks, and the one that looks.
    pub fn sticks(&self, d: &Devices) -> (Vec2, Vec2) {
        if self.on(Set::Sticks) { (d.right, d.left) } else { (d.left, d.right) }
    }

    /// Turns one setting one notch. What is only on or off, or has names, goes round.
    fn turn(&mut self, at: usize, way: i32) {
        let v = &mut self.now[at];
        *v = match &KNOBS[at].kind {
            Kind::Level(low, high, by) => (*v + way * by).clamp(*low, *high),
            Kind::Flag => 1 - *v,
            Kind::Pick(names) => (*v + way).rem_euclid(names.len() as i32),
        };
        if KNOBS[at].set == Set::Buttons {
            self.arrange();
        }
    }

    fn says(&self, at: usize) -> String {
        let v = self.now[at];
        match &KNOBS[at].kind {
            Kind::Level(low, high, _) => {
                let full = ((v - low) * 10 + (high - low) / 2) / (high - low);
                format!("{}{} {v:>3}", "|".repeat(full as usize), ".".repeat(10 - full as usize))
            }
            Kind::Flag => if v == 1 { "ON" } else { "OFF" }.into(),
            Kind::Pick(names) => names[v as usize].into(),
        }
    }
}

/// The settings pages, drawn like every other page: one page for each kind, and the buttons.
#[derive(Default)]
pub struct Panel {
    pub open: bool,
    pub tab: usize,
    pub at: usize,
    /// Waiting for the button this action is to have.
    waiting: bool,
    /// In the page, and not in the list of pages; and whether a mouse brought one there.
    inside: bool,
    pointed: bool,
}

/// What the buttons said to a page this frame.
#[derive(Clone, Copy, Default)]
pub struct Said {
    pub step: Option<(i32, i32)>,
    pub accept: bool,
    pub back: bool,
    pub tab: i32,
    pub point: Option<usize>,
    /// A line of the list at the side was clicked.
    pub section: Option<usize>,
}

impl Panel {
    pub fn show(&mut self) {
        *self = Self { open: true, ..Self::default() };
    }

    pub fn is_waiting(&self) -> bool {
        self.waiting
    }

    fn buttons(&self) -> bool {
        self.tab == PAGES.len()
    }
    fn knobs(&self) -> Vec<usize> {
        (0..KNOBS.len()).filter(|i| KNOBS[*i].page == self.tab).collect()
    }

    pub fn view(&self, o: &Options, d: &Devices) -> View {
        let column = PAGES.into_iter().chain(["BUTTONS"]).map(|p| (p.to_string(), String::new())).collect();
        let (section, aside) = (self.tab, !self.inside);
        const ASIDE: &str = "(A) GO IN   (B) BACK";
        if self.buttons() {
            let mut rows: Vec<Row> = Do::all().iter().map(|a| {
                let name = |slot| o.binds.get(*a, slot).map_or("-".to_string(), |b| d.label(b));
                Row { text: a.title().into(), right: format!("{:>12} {:>8}", name(Slot::Keys), name(Slot::Pad)), ..Row::default() }
            }).collect();
            rows.push(Row { text: "PUT THEM ALL BACK".into(), ..Row::default() });
            return View {
                shape: Shape::List, title: "SETTINGS".into(), column, section, aside, rows, at: self.at,
                hint: if self.waiting { "PRESS WHAT IT SHOULD BE, KEY OR PAD. ESCAPE LEAVES IT AS IT IS." } else if aside { ASIDE } else { "(A) CHANGE   (B) BACK" }.into(), ..View::default()
            };
        }
        let knobs = self.knobs();
        let mut rows: Vec<Row> = knobs.iter().map(|i| Row { text: KNOBS[*i].title.into(), right: o.says(*i), tone: if o.now[*i] == KNOBS[*i].usual { Tone::Plain } else { Tone::Gold }, ..Row::default() }).collect();
        rows.push(Row { text: "PUT THIS PAGE BACK".into(), ..Row::default() });
        let detail = knobs.get(self.at).map_or(vec![("AS IT WAS WHEN YOU FIRST CAME.".into(), Tone::Dim)], |i| {
            let k = &KNOBS[*i];
            vec![(k.title.into(), Tone::Gold), (k.about.into(), Tone::Plain), (if o.now[*i] == k.usual { "" } else { "YOU HAVE CHANGED THIS ONE." }.into(), Tone::Dim)]
        });
        View { shape: Shape::List, title: "SETTINGS".into(), column, section, aside, at: self.at, rows, detail, hint: if aside { ASIDE } else { "LEFT RIGHT CHANGE IT   (B) BACK" }.into(), ..View::default() }
    }

    /// Says whether anything was changed.
    pub fn step(&mut self, said: Said, o: &mut Options, d: &Devices) -> bool {
        if self.waiting {
            if d.key(KeyCode::Escape) || d.hit(Bind::Key(KeyCode::Escape)) {
                self.waiting = false;
                return false;
            }
            if let Some(bind) = d.first_hit(false).or_else(|| d.first_hit(true)) {
                self.waiting = false;
                let action = Do::all()[self.at];
                // The key that opens this page stays where it is, or there would be no way back.
                if action == Do::Pause && !bind.is_pad() {
                    return false;
                }
                o.binds.set(action, bind);
                return true;
            }
            return false;
        }
        let about = if self.inside { 0 } else { said.step.map_or(0, |s| s.1) };
        if said.tab != 0 || about != 0 {
            (self.tab, self.at) = ((self.tab as i32 + said.tab + about).rem_euclid(PAGES.len() as i32 + 1) as usize, 0);
            return false;
        }
        if let Some(to) = said.section {
            (self.tab, self.at, self.inside) = (to.min(PAGES.len()), 0, false);
            return false;
        }
        let knobs = self.knobs();
        let len = if self.buttons() { Do::all().len() } else { knobs.len() } + 1;
        if let Some(point) = said.point.filter(|p| *p < len) {
            (self.at, self.inside, self.pointed) = (point, true, true);
        }
        // One goes into a page from the list at its side, and back to it; a mouse is in both.
        if !self.inside {
            if said.back {
                self.open = false;
            }
            self.inside = said.accept || said.step.is_some_and(|s| s.0 > 0);
            return false;
        }
        if said.step.is_some() {
            self.pointed = false;
        }
        if said.back && !self.pointed {
            self.inside = false;
            return false;
        }
        if said.back {
            self.open = false;
            return false;
        }
        if let Some((x, y)) = said.step {
            if y != 0 {
                self.at = (self.at as i32 + y).rem_euclid(len as i32) as usize;
            } else if let Some(i) = knobs.get(self.at) {
                o.turn(*i, x);
                return true;
            }
        }
        if said.accept {
            if self.at == len - 1 {
                for i in knobs {
                    o.now[i] = KNOBS[i].usual;
                }
                if self.buttons() {
                    o.binds = ActionMap::default();
                    o.arrange();
                }
                return true;
            }
            if self.buttons() {
                self.waiting = true;
            } else {
                // A mouse can only press: from the top it goes round to the bottom.
                let i = knobs[self.at];
                match KNOBS[i].kind {
                    Kind::Level(low, high, _) if o.now[i] == high => o.now[i] = low,
                    _ => o.turn(i, 1),
                }
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_got_at_with_a_stick_and_two_buttons() {
        let (mut o, d) = (Options::default(), Devices::default());
        let step = |x, y| Said { step: Some((x, y)), ..Said::default() };
        let mut panel = Panel::default();
        panel.show();
        for page in 0..PAGES.len() {
            panel.step(Said { accept: true, ..Said::default() }, &mut o, &d);
            for _ in 1..panel.knobs().len() {
                panel.step(step(0, 1), &mut o, &d);
            }
            assert!(panel.step(step(1, 0), &mut o, &d) || panel.step(step(-1, 0), &mut o, &d));
            panel.step(step(-1, 0), &mut o, &d);
            panel.step(Said { back: true, ..Said::default() }, &mut o, &d);
            assert!(panel.open && panel.tab == page, "back to the list");
            panel.step(step(0, 1), &mut o, &d);
        }
        assert!(panel.buttons());
        panel.step(Said { back: true, ..Said::default() }, &mut o, &d);
        assert!(!panel.open);
    }

    #[test]
    fn what_is_set_for_every_game_counts_here() {
        let mut o = Options::default();
        let theirs = Shared { name: "ROWAN".into(), volume: 0.35, fullscreen: true, vsync: false };
        o.take(&theirs);
        assert_eq!((o.n(Set::Volume), o.on(Set::Full), o.on(Set::Vsync)), (35, true, false));
        let mut back = Shared { name: "ROWAN".into(), ..Shared::default() };
        o.give(&mut back);
        assert_eq!(back, theirs);
    }

    #[test]
    fn no_two_things_share_a_button() {
        for slot in 0..2 {
            let mut all: Vec<Bind> = Do::all().iter().filter_map(|a| a.defaults()[slot]).collect();
            let many = all.len();
            all.sort_by_key(|b| b.name());
            all.dedup();
            assert_eq!(all.len(), many);
        }
        assert!(Do::all().iter().enumerate().all(|(i, a)| *a as usize == i));
    }

    #[test]
    fn settings_are_kept_and_none_goes_out_of_its_range() {
        assert!(KNOBS.iter().enumerate().all(|(i, k)| k.set as usize == i && k.kind.hold(k.usual) == k.usual));
        let mut ids: Vec<&str> = KNOBS.iter().map(|k| k.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), KNOBS.len());
        let mut o = Options::default();
        for i in 0..KNOBS.len() {
            for _ in 0..=i {
                o.turn(i, 1);
            }
        }
        let mut back = Options::default();
        back.read(&o.write());
        assert_eq!(back.now, o.now);
        // Settings from before the triggers changed places get the new places; ones that share a button do not.
        let mut old = Options::default();
        old.read("pad.block=PAD_LB\npad.cast=PAD_LT");
        assert_eq!(old.binds, Options::default().binds);
        old.read("layout=2\npad.cast=PAD_LT");
        old.binds.untangle();
        assert_eq!((old.binds.get(Do::Block, Slot::Pad), old.binds.get(Do::Cast, Slot::Pad)), (p(GamepadButton::LeftTrigger2), p(GamepadButton::LeftTrigger)));
        back.read("pixels=99\nwidth=-4\nshake=what");
        assert_eq!((back.n(Set::Pixels), back.n(Set::View), back.n(Set::Shake)), (5, 60, o.n(Set::Shake)));
        for i in 0..KNOBS.len() {
            for _ in 0..60 {
                back.turn(i, -1);
                assert!(!back.says(i).is_empty());
            }
        }
    }
}
