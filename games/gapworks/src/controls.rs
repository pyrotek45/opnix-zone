//! What every key, mouse button and controller button does, in one table, so that all of it can
//! be changed. The keys that stand in for the in-game controller are in `save::DEFAULT_KEYS`.

use crate::save::Settings;
use bevy::prelude::*;
use oz_input::{bind::Bind, chord::{Chord, Held}, pad::{self, Family}};

/// Where a job is done. Two jobs in different places may share a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Bench,
    Camera,
    Driving,
    Editor,
    Everywhere,
}

impl Place {
    pub const ALL: [Place; 5] = [Place::Bench, Place::Camera, Place::Driving, Place::Editor, Place::Everywhere];

    pub fn name(self) -> &'static str {
        match self { Place::Bench => "Workbench", Place::Camera => "Camera", Place::Driving => "Driving", Place::Editor => "Level editor", Place::Everywhere => "Everywhere" }
    }

    /// Whether a key used here would get in the way there.
    fn meets(self, other: Place) -> bool {
        self == other || self == Place::Everywhere || other == Place::Everywhere || matches!((self, other), (Place::Camera, Place::Bench | Place::Editor) | (Place::Bench | Place::Editor, Place::Camera))
    }
}

macro_rules! jobs {
    ($($job:ident $place:ident $name:literal [$a:literal $b:literal] $pad:literal;)*) => {
        /// Something a key or button can be made to do.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Job { $($job),* }
        /// Each job: where, what it is called, two keys and a controller button to begin with.
        const TABLE: &[(Job, Place, &str, [&str; 2], &str)] = &[$((Job::$job, Place::$place, $name, [$a, $b], $pad)),*];
    };
}

jobs! {
    Place Bench "Place or select" ["MOUSE1" ""] "south";
    RemoveHere Bench "Remove what I point at (a click, not a drag)" ["MOUSE2" ""] "";
    Delete Bench "Delete" ["DELETE" "X"] "west";
    Sample Bench "Pick up the same part" ["Q" "ALT+MOUSE1"] "";
    Turn Bench "Turn" ["R" ""] "r1";
    TurnBack Bench "Turn the other way" ["SHIFT+R" ""] "";
    Tip Bench "Tip over" ["T" ""] "l1";
    TipBack Bench "Tip the other way" ["SHIFT+T" ""] "";
    Roll Bench "Roll" ["Y" ""] "";
    RollBack Bench "Roll the other way" ["SHIFT+Y" ""] "";
    Again Bench "The same again" ["E" ""] "";
    Lift Bench "Pick up the selection" ["G" ""] "";
    Smaller Bench "Smaller part" ["[" ""] "";
    Bigger Bench "Bigger part" ["]" ""] "";
    Mirror Bench "Mirror sides" ["M" ""] "select";
    MirrorEnds Bench "Mirror ends" ["SHIFT+M" ""] "";
    MiddleHere Bench "Mirror line through this" ["H" ""] "";
    Fill Bench "Fill the other side" ["N" ""] "";
    Flip Bench "Flip front to back" ["J" ""] "";
    FlipSides Bench "Flip side to side" ["SHIFT+J" ""] "";
    Pieces Bench "Ready pieces" ["K" ""] "";
    Undo Bench "Undo" ["CTRL+Z" ""] "left";
    Redo Bench "Redo" ["CTRL+Y" "CTRL+SHIFT+Z"] "right";
    History Bench "History" ["CTRL+H" ""] "l3";
    Copy Bench "Copy" ["CTRL+C" ""] "";
    Paste Bench "Paste" ["CTRL+V" ""] "";
    Duplicate Bench "Duplicate" ["CTRL+D" ""] "";
    SelectAll Bench "Select all" ["CTRL+A" ""] "";
    Save Bench "Save" ["CTRL+S" ""] "";
    Find Bench "Find a part" ["CTRL+F" ""] "";
    Focus Bench "Look at the selection" ["F" ""] "r3";
    Test Bench "Test drive" ["SPACE" "F5"] "north";
    Tool1 Bench "Tool: build" ["1" ""] "";
    Tool2 Bench "Tool: select" ["2" ""] "";
    Tool3 Bench "Tool: paint" ["3" ""] "";
    Tool4 Bench "Tool: sticker" ["4" ""] "";
    Tool5 Bench "Tool: link" ["5" ""] "";
    Tool6 Bench "Tool: wire" ["6" ""] "";
    Tool7 Bench "Tool: rope" ["7" ""] "";
    Tool8 Bench "Tool: bungee" ["8" ""] "";
    Tool9 Bench "Tool: belt" ["9" ""] "";
    Tool10 Bench "Tool: erase" ["0" ""] "";
    NextTool Bench "Next tool" ["" ""] "down";
    LastTool Bench "Tool before" ["" ""] "up";
    ShoveRight Bench "Push right" ["RIGHT" ""] "";
    ShoveLeft Bench "Push left" ["LEFT" ""] "";
    ShoveAway Bench "Push away" ["UP" ""] "";
    ShoveNear Bench "Push nearer" ["DOWN" ""] "";
    ShoveUp Bench "Push up" ["PGUP" ""] "";
    ShoveDown Bench "Push down" ["PGDN" ""] "";
    SeeFront Bench "See the front" ["NUM1" ""] "";
    SeeSide Bench "See the side" ["NUM3" ""] "";
    SeeTop Bench "See the top" ["NUM7" ""] "";
    SeeAll Bench "See it slanted" ["NUM0" ""] "";

    Look Camera "Turn the view (hold)" ["MOUSE2" ""] "";
    Slide Camera "Slide the view (hold)" ["MOUSE3" "SHIFT+MOUSE2"] "";
    ZoomIn Camera "Closer (the wheel always works)" ["" ""] "r2";
    ZoomOut Camera "Further away" ["" ""] "l2";

    DriveLook Driving "Turn the view (hold)" ["MOUSE2" "MOUSE1"] "";
    Camera Driving "Next camera" ["C" ""] "r3";
    Retry Driving "Restart, or back to checkpoint" ["R" ""] "select";
    ToBench Driving "To the workbench" ["TAB" ""] "down";
    Watch Driving "Watch somebody else" ["TAB" ""] "right";
    Keys Driving "Show the keys" ["H" ""] "";

    Put Editor "Pick, put down and drag" ["MOUSE1" ""] "south";
    PullOut Editor "Remove what I point at (a click, not a drag)" ["MOUSE2" ""] "";
    Remove Editor "Delete" ["DELETE" "X"] "west";
    Spin Editor "Turn" ["R" ""] "r1";
    SpinBack Editor "Turn the other way" ["SHIFT+R" ""] "l1";
    Ahead Editor "Move ahead" ["RIGHT" ""] "right";
    Behind Editor "Move back" ["LEFT" ""] "left";
    Aside Editor "Move away" ["UP" ""] "";
    Nearer Editor "Move nearer" ["DOWN" ""] "";
    Raise Editor "Move up" ["E" "PGUP"] "up";
    Lower Editor "Move down" ["Q" "PGDN"] "down";
    Longer Editor "Longer" ["=" "NUM+"] "";
    Shorter Editor "Shorter" ["-" "NUM-"] "";
    Drop Editor "Drop to the ground" ["END" ""] "";
    Twin Editor "Duplicate" ["CTRL+D" "CTRL+C"] "";
    Extend Editor "Another stretch of road" ["N" ""] "";
    Try Editor "Test" ["SPACE" "F5"] "north";
    TryHere Editor "Test from here" ["SHIFT+SPACE" "SHIFT+F5"] "";
    PlanUndo Editor "Undo" ["CTRL+Z" ""] "select";
    PlanRedo Editor "Redo" ["CTRL+Y" "CTRL+SHIFT+Z"] "";
    PlanHistory Editor "History" ["CTRL+H" ""] "l3";
    PlanSave Editor "Save" ["CTRL+S" ""] "";
    PlanFocus Editor "Look at the piece" ["F" ""] "r3";
    Start Editor "Look at the start" ["HOME" ""] "";
    GoOn Editor "Go away from me" ["W" ""] "";
    GoBack Editor "Go nearer" ["S" ""] "";
    GoLeft Editor "Go left" ["A" ""] "";
    GoRight Editor "Go right" ["D" ""] "";

    Help Everywhere "Help" ["F1" ""] "";
    Pretty Everywhere "Faster picture" ["F2" ""] "";
    FullScreen Everywhere "Full screen" ["F11" ""] "";
    Chat Everywhere "Say something (online)" ["ENTER" ""] "";
}

/// The ten tools' keys, in the order of `Tool::ALL`.
pub const TOOLS: [Job; 10] = [Job::Tool1, Job::Tool2, Job::Tool3, Job::Tool4, Job::Tool5, Job::Tool6, Job::Tool7, Job::Tool8, Job::Tool9, Job::Tool10];

/// Where a binding goes: two for keys and mouse buttons, one for the controller.
pub const PAD_SLOT: usize = 2;
pub const SLOTS: usize = 3;

impl Job {
    pub fn all() -> impl Iterator<Item = Job> { TABLE.iter().map(|t| t.0) }
    fn row(self) -> &'static (Job, Place, &'static str, [&'static str; 2], &'static str) { &TABLE[self as usize] }
    pub fn place(self) -> Place { self.row().1 }
    pub fn name(self) -> &'static str { self.row().2 }
    fn id(self) -> String { format!("{self:?}") }
    fn usual(self, slot: usize) -> &'static str { if slot == PAD_SLOT { self.row().4 } else { self.row().3[slot] } }
}

/// What is bound to a job, as the settings file writes it. Empty for nothing.
pub fn bound(s: &Settings, job: Job, slot: usize) -> &str {
    s.jobs.get(&job.id()).and_then(|b| b.get(slot)).map_or(job.usual(slot), |t| t.as_str())
}

/// Binds; a job nearby that had it gets the old one instead, and is returned.
pub fn bind(s: &mut Settings, job: Job, slot: usize, to: &str) -> Option<Job> {
    let old = bound(s, job, slot).to_string();
    let same = |a: usize, b: usize| (a == PAD_SLOT) == (b == PAD_SLOT);
    let other = Job::all().filter(|_| !to.is_empty()).filter(|o| o.place().meets(job.place())).flat_map(|o| (0..SLOTS).map(move |k| (o, k)))
        .find(|(o, k)| (*o, *k) != (job, slot) && same(*k, slot) && bound(s, *o, *k) == to && !shares(job, *o));
    if let Some((o, k)) = other { set(s, o, k, &old) }
    set(s, job, slot, to);
    other.map(|o| o.0).filter(|o| *o != job)
}

/// A click removes and a drag looks, and two jobs that never come up together may share.
fn shares(a: Job, b: Job) -> bool {
    let pair = |x, y| (a, b) == (x, y) || (a, b) == (y, x);
    [Job::RemoveHere, Job::PullOut].iter().any(|r| pair(*r, Job::Look) || pair(*r, Job::Slide)) || pair(Job::ToBench, Job::Watch)
}

fn set(s: &mut Settings, job: Job, slot: usize, to: &str) {
    let mut now: Vec<String> = (0..SLOTS).map(|k| bound(s, job, k).to_string()).collect();
    now[slot] = to.into();
    // Only what is different is kept, so that later versions can improve the rest.
    if (0..SLOTS).all(|k| now[k] == job.usual(k)) { s.jobs.remove(&job.id()); } else { s.jobs.insert(job.id(), now); }
}

/// Back to how it came.
pub fn reset(s: &mut Settings, job: Job) {
    for k in 0..SLOTS { bind(s, job, k, job.usual(k)); }
}

/// The table made ready to ask, worked out once whenever the settings change.
#[derive(Clone, Default)]
pub struct Controls {
    keys: Vec<[Option<Chord>; 2]>,
    pads: Vec<Option<GamepadButton>>,
}

/// What is pressed right now.
#[derive(Clone, Copy)]
pub struct Hands<'a> {
    pub keys: &'a ButtonInput<KeyCode>,
    pub mouse: &'a ButtonInput<MouseButton>,
}

impl Controls {
    pub fn of(s: &Settings) -> Self {
        Self {
            keys: Job::all().map(|j| [0, 1].map(|k| Chord::parse(bound(s, j, k)))).collect(),
            pads: Job::all().map(|j| pad::button_named(bound(s, j, PAD_SLOT))).collect(),
        }
    }

    pub fn pad(&self, job: Job) -> Option<GamepadButton> {
        self.pads.get(job as usize).copied().flatten()
    }

    /// The chord of this job that is meant by what is held: with Shift held "SHIFT+R" is meant
    /// and not "R", but where nothing uses Shift it does no harm.
    fn meant(&self, job: Job, held: Held, down: impl Fn(Bind) -> bool) -> bool {
        let fits = |c: &Chord| c.held.ctrl == held.ctrl && (held.shift || !c.held.shift) && (held.alt || !c.held.alt);
        let weight = |c: &Chord| c.held.shift as u8 + c.held.alt as u8;
        let mine = |c: &Chord| fits(c) && down(c.bind);
        self.keys.get(job as usize).into_iter().flatten().flatten().filter(|c| mine(c)).any(|c| {
            !TABLE.iter().filter(|t| t.0 != job && t.1.meets(job.place())).flat_map(|t| self.keys[t.0 as usize].iter().flatten()).any(|o| o.bind == c.bind && fits(o) && weight(o) > weight(c))
        })
    }

    pub fn hit(&self, job: Job, h: Hands) -> bool {
        self.meant(job, Held::now(h.keys), |b| b.just_pressed(h.keys, h.mouse))
    }

    pub fn held(&self, job: Job, h: Hands) -> bool {
        self.meant(job, Held::now(h.keys), |b| b.pressed(h.keys, h.mouse))
    }

    /// Whether what does this job is down, whatever else is held: for letting go of a drag.
    pub fn down(&self, job: Job, h: Hands) -> bool {
        self.keys.get(job as usize).into_iter().flatten().flatten().any(|c| c.bind.pressed(h.keys, h.mouse))
    }

    /// Let go of just now, by mouse: what a click without a drag is known by.
    pub fn let_go(&self, job: Job, h: Hands) -> bool {
        self.keys.get(job as usize).into_iter().flatten().flatten().any(|c| matches!(c.bind, Bind::Mouse(b) if h.mouse.just_released(b)))
    }

    /// The same key held at both ends is one key: does this job sit on a mouse button?
    pub fn by_mouse(&self, job: Job, h: Hands) -> bool {
        self.keys.get(job as usize).into_iter().flatten().flatten().any(|c| matches!(c.bind, Bind::Mouse(b) if h.mouse.just_pressed(b) || h.mouse.pressed(b)))
    }

    /// For a keycap: the button on the pad in hand, or the first key. Empty if there is none.
    pub fn cap(&self, job: Job, pad: Option<Family>) -> String {
        match pad {
            Some(f) => self.pad(job).map_or(String::new(), |b| button(f, b)),
            None => self.keys.get(job as usize).into_iter().flatten().flatten().next().map_or(String::new(), |c| pretty(&c.name())),
        }
    }
}

impl Controls {
    /// Puts keycap names where a text says "{Turn}". Without a controller button, the key.
    pub fn fill(&self, text: &str, pad: Option<Family>) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('{') {
            out += before;
            let Some((id, tail)) = after.split_once('}') else { rest = after; break };
            let job = Job::all().find(|j| j.id() == id);
            let cap = job.map_or(String::new(), |j| Some(self.cap(j, pad)).filter(|c| !c.is_empty()).unwrap_or_else(|| self.cap(j, None)));
            out += if cap.is_empty() { "no key yet" } else { &cap };
            rest = tail;
        }
        out + rest
    }
}

/// A controller button as printed, short enough for a cap.
pub fn button(f: Family, b: GamepadButton) -> String {
    match b {
        GamepadButton::DPadUp => "D-pad ↑".into(), GamepadButton::DPadDown => "D-pad ↓".into(), GamepadButton::DPadLeft => "D-pad ←".into(), GamepadButton::DPadRight => "D-pad →".into(),
        b => f.label(b).into(),
    }
}

/// "CTRL+MOUSE2" the way people say it.
pub fn pretty(name: &str) -> String {
    let (held, key) = name.rsplit_once('+').filter(|(h, k)| !h.is_empty() && !k.is_empty()).unwrap_or(("", name));
    let key = match key {
        "MOUSE1" => "Left click", "MOUSE2" => "Right click", "MOUSE3" => "Middle click", "MOUSE4" => "Mouse back", "MOUSE5" => "Mouse forward",
        "UP" => "↑", "DOWN" => "↓", "LEFT" => "←", "RIGHT" => "→", "SPACE" => "Space", "TAB" => "Tab", "ENTER" => "Enter", "DELETE" => "Del", "BACKSPACE" => "Backspace", "PGUP" => "Page up", "PGDN" => "Page down",
        "HOME" => "Home", "END" => "End", "INSERT" => "Insert", "ESC" => "Esc", "CAPS" => "Caps", "LSHIFT" => "Left Shift", "RSHIFT" => "Right Shift", "LCTRL" => "Left Ctrl", "RCTRL" => "Right Ctrl", "LALT" => "Left Alt", "RALT" => "Right Alt",
        k => k,
    };
    if held.is_empty() { return key.into() }
    let held = held.replace("CTRL", "Ctrl").replace("SHIFT", "Shift").replace("ALT", "Alt").replace('+', " ");
    format!("{held} {key}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(list: &[KeyCode]) -> ButtonInput<KeyCode> {
        let mut k = ButtonInput::default();
        for c in list { k.press(*c) }
        k
    }

    #[test]
    fn every_job_is_in_its_row_and_every_default_is_a_key() {
        for (i, (job, place, name, on, pad)) in TABLE.iter().enumerate() {
            assert_eq!((*job as usize, name.is_empty()), (i, false));
            for k in on { assert!(k.is_empty() || Chord::parse(k).is_some_and(|c| c.name() == *k), "{job:?}: {k}") }
            assert!(pad.is_empty() || pad::button_named(pad).is_some(), "{job:?}: {pad}");
            // Nothing is on two jobs that could be meant at once.
            for (other, there, _, theirs, button) in &TABLE[..i] {
                if !there.meets(*place) || shares(*job, *other) { continue }
                assert!(on.iter().all(|k| k.is_empty() || !theirs.contains(k)), "{job:?} and {other:?}");
                assert!(pad.is_empty() || pad != button, "{job:?} and {other:?} are both on {pad}");
            }
        }
    }

    #[test]
    fn shift_picks_the_other_job_only_where_there_is_one() {
        let c = Controls::of(&Settings::default());
        let mouse = ButtonInput::default();
        let on = |list: &[KeyCode], job| { let k = keys(list); c.hit(job, Hands { keys: &k, mouse: &mouse }) };
        use KeyCode as K;
        assert!(on(&[K::KeyR], Job::Turn) && !on(&[K::KeyR], Job::TurnBack));
        assert!(on(&[K::ShiftLeft, K::KeyR], Job::TurnBack) && !on(&[K::ShiftLeft, K::KeyR], Job::Turn));
        assert!(on(&[K::ShiftLeft, K::ArrowLeft], Job::ShoveLeft), "nothing else wants Shift here");
        assert!(on(&[K::ControlLeft, K::KeyZ], Job::Undo) && !on(&[K::KeyZ], Job::Undo));
        assert!(!on(&[K::ControlLeft, K::KeyS], Job::GoBack), "saving is not walking");
        assert!(on(&[K::ControlRight, K::ShiftLeft, K::KeyZ], Job::Redo) && !on(&[K::ControlRight, K::ShiftLeft, K::KeyZ], Job::Undo));
    }

    #[test]
    fn anything_can_be_bound_and_nothing_is_lost() {
        let mut s = Settings::default();
        assert_eq!(bind(&mut s, Job::Look, 0, "MOUSE4"), None);
        assert_eq!(bind(&mut s, Job::Turn, 0, "T"), Some(Job::Tip), "whoever had it gets the old one");
        assert_eq!((bound(&s, Job::Turn, 0), bound(&s, Job::Tip, 0)), ("T", "R"));
        assert_eq!(bind(&mut s, Job::Camera, 0, "R"), Some(Job::Retry), "only where they would meet");
        assert_eq!(bind(&mut s, Job::Turn, PAD_SLOT, "north"), Some(Job::Test));
        assert_eq!(bound(&s, Job::Test, PAD_SLOT), "r1");
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Back);
        assert!(Controls::of(&s).held(Job::Look, Hands { keys: &keys(&[]), mouse: &mouse }));
        // Every job on every slot takes anything, and comes back.
        for job in Job::all() {
            for slot in 0..SLOTS {
                let to = if slot == PAD_SLOT { "l3" } else { "CTRL+ALT+F9" };
                bind(&mut s, job, slot, to);
                assert_eq!(bound(&s, job, slot), to);
                bind(&mut s, job, slot, "");
                assert_eq!(bound(&s, job, slot), "");
            }
        }
        for job in Job::all() { reset(&mut s, job) }
        for job in Job::all() { reset(&mut s, job) }
        assert!(s.jobs.is_empty(), "{:?}", s.jobs);
    }

    #[test]
    fn texts_name_the_keys_there_are() {
        let mut s = Settings::default();
        bind(&mut s, Job::Mirror, 0, "B");
        bind(&mut s, Job::Fill, 0, "");
        let c = Controls::of(&s);
        assert_eq!(c.fill("On ({Mirror}), {Fill}. {Again}", None), "On (B), no key yet. E");
        assert_eq!(c.fill("{Test} and {Again}", Some(Family::Nintendo)), "X and E");
        // Every text in the game names jobs there are.
        let texts = crate::tutor::pages().iter().map(|p| p.text).chain(crate::tutor::first_machine().iter().map(|s| s.text)).chain(crate::bench::Tool::ALL.iter().map(|t| t.help())).collect::<Vec<_>>();
        for t in texts {
            for id in t.split('{').skip(1).map(|r| r.split('}').next().unwrap()) { assert!(Job::all().any(|j| j.id() == id), "{id} in {t}") }
        }
    }

    #[test]
    fn caps_say_what_is_printed() {
        let mut s = Settings::default();
        bind(&mut s, Job::Undo, 0, "ALT+MOUSE2");
        let c = Controls::of(&s);
        assert_eq!((c.cap(Job::Undo, None).as_str(), c.cap(Job::Test, None).as_str()), ("Alt Right click", "Space"));
        assert_eq!((c.cap(Job::Delete, Some(Family::PlayStation)).as_str(), c.cap(Job::Turn, Some(Family::Xbox)).as_str()), ("SQUARE", "RB"));
        assert_eq!((pretty("+").as_str(), pretty("CTRL+=").as_str(), pretty("NUM+").as_str()), ("+", "Ctrl =", "NUM+"));
    }
}
