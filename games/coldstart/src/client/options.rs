//! What a player can change, and the file it is kept in.

use bevy::prelude::*;
use oz_input::hands::{Action, ActionMap, Bind, Devices, map::Slot};
use oz_shell::Shared;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub enum Do {
    North, South, West, East, Run, Crouch, Jump, Dodge, Fire, Aim, Melee, Throw, Use, Other, Reload, Swap, First, Second, Blade, ItemNext, Lamp, Build, Ping, Shout, Pack, Map, Pause,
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
            Do::North, Do::South, Do::West, Do::East, Do::Run, Do::Crouch, Do::Jump, Do::Dodge, Do::Fire, Do::Aim, Do::Melee, Do::Throw, Do::Use, Do::Other, Do::Reload, Do::Swap,
            Do::First, Do::Second, Do::Blade, Do::ItemNext, Do::Lamp, Do::Build, Do::Ping, Do::Shout, Do::Pack, Do::Map, Do::Pause,
        ]
    }
    fn id(self) -> &'static str {
        [
            "north", "south", "west", "east", "run", "crouch", "jump", "dodge", "fire", "aim", "melee", "throw", "use", "other", "reload", "swap", "first", "second", "blade", "item_next", "lamp",
            "build", "ping", "shout", "pack", "map", "pause",
        ][self as usize]
    }
    fn title(self) -> &'static str {
        [
            "WALK FORWARD", "WALK BACK", "STEP LEFT", "STEP RIGHT", "RUN", "CROUCH", "JUMP", "DODGE", "FIRE OR STRIKE", "AIM OR BLOCK", "QUICK BLADE, HEAVY STRIKE, HORN", "USE THE THING READY",
            "USE, OPEN, TAKE", "THE OTHER THING, CHANGE SEATS", "RELOAD", "NEXT WEAPON (HOLD: CHOOSE)", "FIRST GUN", "SECOND GUN", "BLADE", "NEXT THING (HOLD: CHOOSE)", "LAMP", "BUILD", "POINT IT OUT (TWICE: SHOUT)", "SHOUT", "PACK", "MAP", "PAUSE",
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
            Do::Run => [k(K::ShiftLeft), p(G::LeftThumb)],
            Do::Crouch => [k(K::ControlLeft), p(G::RightThumb)],
            Do::Jump => [k(K::Space), p(G::South)],
            Do::Dodge => [k(K::AltLeft), p(G::East)],
            Do::Fire => [m(MouseButton::Left), p(G::RightTrigger2)],
            Do::Aim => [m(MouseButton::Right), p(G::LeftTrigger2)],
            Do::Melee => [k(K::KeyV), p(G::RightTrigger)],
            Do::Throw => [k(K::KeyG), p(G::LeftTrigger)],
            Do::Use => [k(K::KeyE), p(G::West)],
            // The cross has no way left. Building needs nothing in front of one, and this always does: they get on.
            Do::Other => [k(K::KeyC), p(G::DPadLeft)],
            Do::Reload => [k(K::KeyR), None],
            Do::Swap => [k(K::KeyQ), p(G::North)],
            Do::First => [k(K::Digit1), None],
            Do::Second => [k(K::Digit2), None],
            Do::Blade => [k(K::Digit3), None],
            Do::ItemNext => [k(K::KeyX), p(G::DPadDown)],
            Do::Lamp => [k(K::KeyF), p(G::DPadUp)],
            Do::Build => [k(K::KeyB), p(G::DPadLeft)],
            Do::Ping => [m(MouseButton::Middle), p(G::DPadRight)],
            Do::Shout => [k(K::KeyT), None],
            Do::Pack => [k(K::Tab), p(G::Select)],
            Do::Map => [k(K::KeyM), None],
            Do::Pause => [k(K::Escape), p(G::Start)],
        }
    }
}

/// Everything that can be set, but for the buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub enum Set {
    // The picture.
    Detail, Edges, Bright, View, Full, Vsync,
    // What is on it.
    Shake, Sway, Flash, Marks, Comers, Numbers, Words, Names, Seat, Little, Slow,
    // Sound.
    Volume, Music, World, Captions,
    // Hands.
    Mouse, StickX, StickY, AimSpeed, Dead, Invert, RunHolds, CrouchHolds, AimHolds, Help, Rumble,
    // The game.
    Stops, Hard, Teach, Steady, Films,
}

pub enum Kind {
    /// From, to, by.
    Level(i32, i32, i32),
    Flag,
    Pick(&'static [&'static str]),
}

pub struct Knob {
    #[cfg_attr(not(test), allow(dead_code))]
    set: Set,
    pub page: usize,
    id: &'static str,
    pub title: &'static str,
    pub kind: Kind,
    pub usual: i32,
    pub about: &'static str,
}

pub const PAGES: [&str; 5] = ["PICTURE", "SCREEN", "SOUND", "HANDS", "THE GAME"];

const fn knob(set: Set, page: usize, id: &'static str, title: &'static str, kind: Kind, usual: i32, about: &'static str) -> Knob {
    Knob { set, page, id, title, kind, usual, about }
}

/// In the order of [`Set`].
#[rustfmt::skip]
pub const KNOBS: [Knob; 37] = [
    knob(Set::Detail, 0, "detail", "DETAIL", Kind::Pick(&["AUTO", "LOW", "MEDIUM", "HIGH"]), 0, "HOW MUCH IS DRAWN, HOW FAR OUT, AND HOW MANY LAMPS THROW LIGHT. AUTO WATCHES HOW WELL YOUR MACHINE KEEPS UP."),
    knob(Set::Edges, 0, "edges", "SMOOTH EDGES", Kind::Flag, 0, "WIRES, FENCES AND FAR ROOFS STAND STILL INSTEAD OF GLITTERING. IT ASKS SOMETHING OF THE GRAPHICS CARD."),
    knob(Set::Bright, 0, "bright", "BRIGHTNESS", Kind::Level(50, 200, 10), 100, "TURN IT UP UNTIL YOU CAN JUST SEE INTO A DARK HALLWAY."),
    knob(Set::View, 0, "width", "WIDTH OF VIEW", Kind::Level(60, 110, 2), 74, "IN DEGREES, FROM TOP TO BOTTOM OF WHAT YOU SEE. WIDER SHOWS MORE."),
    knob(Set::Full, 0, "full", "WHOLE SCREEN", Kind::Flag, 0, "FOR ALL THE GAMES."),
    knob(Set::Vsync, 0, "vsync", "WAIT FOR THE SCREEN", Kind::Flag, 1, "STOPS THE PICTURE TEARING. OFF ANSWERS THE HAND A LITTLE SOONER."),
    knob(Set::Shake, 1, "shake", "SHAKE", Kind::Level(0, 100, 10), 80, "HOW HARD THE VIEW IS KNOCKED ABOUT."),
    knob(Set::Sway, 1, "sway", "WALKING SWAY", Kind::Level(0, 100, 10), 80, "TURN IT DOWN IF WALKING MAKES YOU ILL."),
    knob(Set::Flash, 1, "flash", "FLASHES", Kind::Flag, 1, "BRIGHT LIGHT FROM GUNS AND BLASTS."),
    knob(Set::Marks, 1, "marks", "MARKS BEFORE A BLOW", Kind::Flag, 1, "OVER WHOEVER IS ABOUT TO STRIKE. A RING: BLOCK OR DODGE. A TRIANGLE: GET AWAY. A DART: SOMETHING FLIES. A DIAMOND: NO SHIELD HELPS. IT LANDS WHEN THE MARK TURNS WHITE."),
    knob(Set::Comers, 1, "comers", "WHO IS COMING", Kind::Flag, 1, "A RED ARROW TOWARD WHOEVER IS AFTER YOU AND NOT IN SIGHT, LARGER THE NEARER THEY ARE."),
    knob(Set::Numbers, 1, "numbers", "NUMBERS ON HITS", Kind::Flag, 1, "HOW MUCH EACH HIT DID, IN THE COLOUR OF WHAT DID IT."),
    knob(Set::Words, 1, "words", "SIZE OF WORDS", Kind::Pick(&["SMALL", "PLAIN", "LARGE"]), 1, "OF WHAT IS WRITTEN WHILE YOU PLAY. PAGES ARE AS LARGE AS FITS, OR SMALL. A SMALL WINDOW HAS NO ROOM FOR LARGE."),
    knob(Set::Names, 1, "names", "NAMES OF FRIENDS", Kind::Pick(&["NEAR", "ALWAYS"]), 1, "WHETHER YOU SEE WHERE THEY ARE THROUGH WALLS AND FROM FAR OFF."),
    knob(Set::Seat, 1, "seat", "DRIVING VIEW", Kind::Pick(&["FROM THE SEAT", "FROM BEHIND"]), 0, "THE CROUCH BUTTON CHANGES IT WHILE YOU DRIVE."),
    knob(Set::Little, 1, "little_map", "LITTLE MAP", Kind::Pick(&["OFF", "NORTH IS UP", "TURNS WITH YOU"]), 2, "IN THE CORNER: STREETS, FRIENDS, AND WHAT IS AFTER YOU. TURNED WITH YOU, WHAT IS AHEAD IS UP."),
    knob(Set::Slow, 1, "slow", "SLOW MOMENTS", Kind::Flag, 1, "ALONE, A LAST SHOT AND A BLOW THROWN BACK ARE SEEN A LITTLE SLOWER."),
    knob(Set::Volume, 2, "volume", "EVERYTHING", Kind::Level(0, 100, 5), 80, "FOR ALL THE GAMES. YOU WILL HEAR THEM BEFORE YOU SEE THEM."),
    knob(Set::Music, 2, "music", "MUSIC", Kind::Level(0, 100, 5), 60, ""),
    knob(Set::World, 2, "world", "THE WORLD", Kind::Level(0, 100, 5), 80, "WIND, RAIN ON TIN, FAR SIRENS, AND WHAT WALKS."),
    knob(Set::Captions, 2, "captions", "SOUNDS IN WORDS", Kind::Flag, 0, "WRITES WHAT IS HEARD, AND WHICH SIDE IT CAME FROM."),
    knob(Set::Mouse, 3, "mouse", "MOUSE SPEED", Kind::Level(5, 200, 5), 50, ""),
    knob(Set::StickX, 3, "stick", "STICK SPEED, ACROSS", Kind::Level(5, 200, 5), 50, ""),
    knob(Set::StickY, 3, "stick_up", "STICK SPEED, UP", Kind::Level(5, 200, 5), 40, ""),
    knob(Set::AimSpeed, 3, "aim_speed", "SPEED WHILE AIMING", Kind::Level(10, 150, 5), 70, "OF MOUSE AND STICK, WITH THE SIGHTS UP."),
    knob(Set::Dead, 3, "deadzone", "STICK DEAD ZONE", Kind::Level(2, 40, 2), 14, "TURN IT UP IF THE VIEW DRIFTS WITH NOBODY TOUCHING IT."),
    knob(Set::Invert, 3, "invert", "UP IS DOWN", Kind::Flag, 0, "FOR THOSE WHO LEARNED IT THE OTHER WAY ROUND."),
    knob(Set::RunHolds, 3, "running", "RUN", Kind::Pick(&["HOLD", "PRESS ONCE", "ONCE ON A PAD"]), 2, "PRESSED ONCE, YOU RUN UNTIL YOU STOP WALKING."),
    knob(Set::CrouchHolds, 3, "crouching", "CROUCH", Kind::Pick(&["HOLD", "PRESS ONCE", "ONCE ON A PAD"]), 2, "WHETHER THE BUTTON MUST BE HELD."),
    knob(Set::AimHolds, 3, "aiming", "AIM", Kind::Pick(&["HOLD", "PRESS ONCE"]), 0, "WHETHER THE BUTTON MUST BE HELD."),
    knob(Set::Help, 3, "help", "AIM HELP ON A PAD", Kind::Level(0, 100, 10), 40, "A STICK TURNS SLOWER OVER WHAT YOU AIM AT. IT NEVER PULLS."),
    knob(Set::Rumble, 3, "rumble", "RUMBLE", Kind::Level(0, 100, 10), 100, ""),
    knob(Set::Stops, 4, "stops", "PACK STOPS TIME ALONE", Kind::Flag, 1, "WITH NOBODY ELSE THERE, THE WORLD WAITS WHILE YOU LOOK INTO YOUR PACK OR AT THE MAP. AT A BENCH OR A FIRE IT GOES ON."),
    knob(Set::Hard, 4, "hard", "HOW HARD THEY HIT", Kind::Pick(&["GENTLY", "FAIRLY", "AS THEY MEAN IT", "CRUELLY"]), 2, "ONLY YOU ARE HURT LESS OR MORE. CHANGE IT WHENEVER YOU LIKE."),
    knob(Set::Teach, 4, "teach", "LESSONS", Kind::Flag, 1, "A LINE ON WHAT TO PRESS THE FIRST TIME IT WOULD HELP. OFF AND ON AGAIN TELLS YOU EVERYTHING ONCE MORE."),
    knob(Set::Steady, 4, "steady", "STEADY HAND GAMES", Kind::Flag, 1, "STOPPING THE NEEDLE ON THE LIGHT, AT LOCKS AND FISHING. OFF, IT TAKES A MOMENT AND ALWAYS WORKS."),
    knob(Set::Films, 4, "films", "FILMS OF THE STORY", Kind::Flag, 1, "OFF, WHAT HAPPENS IS WRITTEN BESIDE THE GAME INSTEAD. THE STORY PAGE SHOWS THEM AGAIN WHENEVER YOU LIKE."),
];

#[derive(Resource, Clone, Debug)]
pub struct Options {
    now: [i32; KNOBS.len()],
    pub binds: ActionMap<Do>,
    /// Which of the lessons have been had: a bit for each.
    pub taught: u32,
}

/// Puts the names of buttons where a text has `{fire}` and the like.
pub fn name_buttons(text: &str, o: &Options, d: &Devices) -> String {
    if !text.contains('{') {
        return text.into();
    }
    let walk = if d.is_pad() { "LEFT STICK".into() } else { [Do::North, Do::West, Do::South, Do::East].iter().map(|a| o.binds.prompt(d, *a)).collect::<Vec<_>>().join(" ") };
    let mut said = text.replace("{walk}", &walk).replace("{look}", if d.is_pad() { "RIGHT STICK" } else { "THE MOUSE" });
    for a in Do::all() {
        let slot = format!("{{{}}}", a.id());
        if said.contains(&slot) {
            let none = d.is_pad() && o.binds.get(*a, Slot::Pad).is_none();
            let name = match a {
                // What has no button of its own on a pad is had another way.
                Do::Reload if none => format!("{} + {}", o.binds.prompt(d, Do::Aim), o.binds.prompt(d, Do::Use)),
                Do::Map if none => format!("{}, THEN MAP,", o.binds.prompt(d, Do::Pack)),
                Do::Shout if none => format!("{} TWICE", o.binds.prompt(d, Do::Ping)),
                Do::First | Do::Second | Do::Blade if none => o.binds.prompt(d, Do::Swap),
                _ => o.binds.prompt(d, *a),
            };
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

/// With a folder of its own (`COLDSTART_HOME`) nothing of the player's other games is touched.
fn kept_apart() -> bool {
    std::env::var_os("COLDSTART_HOME").is_some()
}

/// Where lives, worlds and settings are kept.
pub fn home() -> PathBuf {
    if let Some(dir) = std::env::var_os("COLDSTART_HOME") {
        return dir.into();
    }
    oz_engine::files::config_dir().map_or_else(|| PathBuf::from("coldstart-saves"), |dir| dir.join("coldstart"))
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
    pub fn at(&self, n: usize) -> i32 {
        self.now[n]
    }
    pub fn on(&self, set: Set) -> bool {
        self.n(set) != 0
    }
    /// A level out of a hundred, as a share.
    pub fn part(&self, set: Set) -> f32 {
        self.n(set) as f32 / 100.0
    }
    /// Whether a button counts as held once it was pressed, on what is in the hand now.
    pub fn once(&self, set: Set, pad: bool) -> bool {
        self.n(set) == 1 || self.n(set) == 2 && pad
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

    pub fn set(&mut self, set: Set, to: i32) {
        self.now[set as usize] = KNOBS[set as usize].kind.hold(to);
    }
    pub fn back(&mut self, n: usize) {
        self.now[n] = KNOBS[n].usual;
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
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let (key, value) = (key.trim(), value.trim());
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

    /// Turns one setting one notch. What is only on or off, or has names, goes round.
    pub fn turn(&mut self, at: usize, way: i32) {
        let v = &mut self.now[at];
        *v = match &KNOBS[at].kind {
            Kind::Level(low, high, by) => (*v + way * by).clamp(*low, *high),
            Kind::Flag => 1 - *v,
            Kind::Pick(names) => (*v + way).rem_euclid(names.len() as i32),
        };
        if KNOBS[at].set == Set::Teach && *v == 1 {
            self.taught = 0;
        }
    }
    /// Pressed rather than turned: from the top it goes round to the bottom.
    pub fn press(&mut self, at: usize) {
        match KNOBS[at].kind {
            Kind::Level(low, high, _) if self.now[at] == high => self.now[at] = low,
            _ => self.turn(at, 1),
        }
    }

    pub fn says(&self, at: usize) -> String {
        let v = self.now[at];
        match &KNOBS[at].kind {
            Kind::Level(..) => format!("{v}"),
            Kind::Flag => if v == 1 { "ON" } else { "OFF" }.into(),
            Kind::Pick(names) => names[v as usize].into(),
        }
    }
    /// How far along a level is, from 0 to 1.
    pub fn along(&self, at: usize) -> Option<f32> {
        if let Kind::Level(low, high, _) = KNOBS[at].kind { Some((self.now[at] - low) as f32 / (high - low) as f32) } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_things_share_a_button() {
        for slot in 0..2 {
            let mut all: Vec<Bind> = Do::all().iter().filter(|a| slot == 0 || **a != Do::Other).filter_map(|a| a.defaults()[slot]).collect();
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
            for _ in 0..=i { o.turn(i, 1) }
        }
        let mut back = Options::default();
        back.read(&o.write());
        assert_eq!(back.now, o.now);
        back.read("width=-4\nshake=what\ndetail=99");
        assert_eq!((back.n(Set::View), back.n(Set::Shake), back.n(Set::Detail)), (60, o.n(Set::Shake), 3));
        for i in 0..KNOBS.len() {
            for _ in 0..60 { back.turn(i, -1); assert!(!back.says(i).is_empty()) }
        }
    }

    #[test]
    fn every_button_has_a_name_on_every_device() {
        let (o, mut d) = (Options::default(), Devices::default());
        let all: String = Do::all().iter().map(|a| format!("{{{}}} ", a.id())).collect();
        assert!(!name_buttons(&all, &o, &d).contains('{'));
        d.device = oz_input::hands::Device::Pad;
        assert!(!name_buttons(&all, &o, &d).contains('{'));
    }
}
