//! The studio computer: what is on its screen, and working at it. Eight tracks, sixteen
//! patterns and a song play everything that is plugged into the box beside it. One player at a
//! time has the mouse; whoever else sits down sees the same screen and gets it next.

use crate::{
    hands::{Me, keyboard},
    ink::{Canvas, Side, hash, hex},
    menu::Menu,
    session::Session,
    shared::{Edit, Say, View, bar_of, steps, tick_of},
    sound::{Fx, Sound},
    studio::{Id, Op, Studio},
    things::find,
};
use bevy::prelude::*;
use oz_rack::{
    modules,
    score::{BAR, FULL, MOST_LANES, PATTERNS, Part, Pattern, REST, Row, SCALES, Song, TICKS, TRACKS, Tone, Track},
};

/// What a lane is called that goes out of the MOVE jack.
pub const MOVE: &str = "MOVE JACK";
/// The picture, in points.
pub const WIDE: f32 = 1280.0;
pub const HIGH: f32 = 800.0;

/// The parts of the screen. Each is painted again only when something in it has changed.
const BAR_TOP: Rect = Rect { min: Vec2::ZERO, max: Vec2::new(WIDE, 88.0) };
const LIST: Rect = Rect { min: Vec2::new(0.0, 88.0), max: Vec2::new(204.0, 648.0) };
const MAIN: Rect = Rect { min: Vec2::new(204.0, 88.0), max: Vec2::new(1044.0, 648.0) };
const PANEL: Rect = Rect { min: Vec2::new(1044.0, 88.0), max: Vec2::new(WIDE, 648.0) };
const FOOT: Rect = Rect { min: Vec2::new(0.0, 648.0), max: Vec2::new(WIDE, HIGH) };
const PARTS: [Rect; 5] = [BAR_TOP, LIST, MAIN, PANEL, FOOT];

const TOP: f32 = 112.0;
const TRACK: f32 = 48.0;
const GRID: Rect = Rect { min: Vec2::new(258.0, TOP), max: Vec2::new(1036.0, TOP + TRACK * 8.0) };
const LANE: Rect = Rect { min: Vec2::new(258.0, 504.0), max: Vec2::new(1036.0, 566.0) };
/// Notes in sight.
const NOTES: usize = 24;
/// What notes keep to, in ticks.
pub const SNAPS: [(&str, u32); 8] = [("1/4", 96), ("1/8", 48), ("1/16", 24), ("1/32", 12), ("1/8T", 32), ("1/16T", 16), ("1/64", 6), ("FREE", 1)];
/// What one click brings along, in steps of the scale (or semitones, for the last two).
const CHORDS: [(&str, &[i32]); 8] = [("ONE NOTE", &[0]), ("TRIAD", &[0, 2, 4]), ("SEVENTH", &[0, 2, 4, 6]), ("NINTH", &[0, 2, 4, 6, 8]), ("SUS 4", &[0, 3, 4]), ("OPEN", &[0, 4, 9]), ("FIFTH", &[0, 7]), ("OCTAVE", &[0, 12])];
/// Knobs in sight beside the grid.
const KNOBS: usize = 15;
const TINTS: [u32; 8] = [0xff5a5f, 0xffa630, 0x8ee04e, 0x35d6d0, 0x4f9dff, 0xb07bff, 0xff7ac8, 0xf2e05a];

// ---- What is plugged in ---------------------------------------------------------------------

/// What a track's outputs go to: things by MIDI first, then those by pitch and gate.
pub fn targets(studio: &Studio, id: Id, track: usize) -> Vec<(Id, bool)> {
    let mut all: Vec<(Id, bool)> = Vec::new();
    for (row, midi) in [(0, true), (1, false), (2, false), (3, false)] {
        for (to, _) in studio.cables.iter().filter(|c| c.1.from == (id, (row * TRACKS + track) as u8)) {
            if !all.iter().any(|a| a.0 == to.0) {
                all.push((to.0, midi));
            }
        }
    }
    all.sort_by_key(|a| !a.1);
    all
}

/// The knobs a track can move: which, its name, how far round it is. They are those of the first
/// thing its MIDI cable goes to.
pub fn knobs(studio: &Studio, id: Id, track: usize) -> Vec<(u16, String, f32)> {
    let Some(t) = targets(studio, id, track).into_iter().find(|t| t.1).and_then(|t| studio.things.get(&t.0)) else { return vec![] };
    let Some(m) = find(&t.key).and_then(|i| i.module()) else { return vec![] };
    let steps: Vec<&str> = modules::all()[m].ctls.iter().filter_map(|c| if let oz_rack::def::Ctl::Steps { name, .. } = c { Some(*name) } else { None }).collect();
    let all = &crate::reach::counts()[m].params;
    all.iter().enumerate().filter(|(n, p)| !p.held && *n < 255 && !steps.iter().any(|s| p.name.strip_prefix(s).is_some_and(|r| r.trim().parse::<u8>().is_ok()))).map(|(n, p)| (n as u16, p.name.to_string(), t.params.get(n).map_or(0.0, |v| p.turn(*v)))).collect()
}

/// The drums a track plays, lowest first, if it is drums.
fn drums(studio: &Studio, id: Id, track: usize) -> Option<Vec<String>> {
    const ALL: [&str; 14] = ["KICK", "SNARE", "HAT", "OPEN HAT", "CLAP", "LOW TOM", "TOM", "HIGH TOM", "RIM", "CRASH", "RIDE", "BELL", "SHAKER", "CONGA"];
    let t = studio.things.get(&targets(studio, id, track).into_iter().find(|t| t.1)?.0)?;
    let kit = |k: &[usize]| Some(k.iter().map(|k| ALL[*k].to_string()).collect());
    match t.key.as_str() {
        "boomer" => Some(["KICK", "SNARE", "CLAP", "HAT", "OPEN HAT", "TOM", "BELL", "SHAKER"].map(String::from).into()),
        "rhythmbox" => kit(&[0, 1, 2, 8]),
        "circles" => Some((1..=4).map(|n| format!("WHEEL {n}")).collect()),
        "u_drums" => kit(&[0, 1, 2, 3, 4, 6, 9, 11]),
        "drumkit" => kit(&[0, 1, 2, 3, 5, 7, 9, 10]),
        "crunchbox" => kit(&[0, 1, 2, 3, 4, 8, 6, 9]),
        key => keyboard(key).filter(|k| k.2).map(|k| if k.1 > 8 { (0..k.1).map(|n| ALL.get(n as usize).map_or(format!("PAD {}", n + 1), |s| s.to_string())).collect() } else { (1..=k.1).map(|n| format!("PAD {n}")).collect() }),
    }
}

/// All the screen says that is not in the song itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    /// What each track plays, and its drums.
    tracks: Vec<(String, Option<Vec<String>>)>,
    knobs: Vec<(u16, String, f32)>,
    /// Who sits here, the one with the mouse first.
    names: Vec<String>,
    mine: bool,
    here: bool,
    playing: bool,
    bpm: f32,
    /// Notes picked out, by whoever looks.
    picked: Vec<(u16, u8)>,
    /// The box that picks them, and where the pointer is.
    frame: Option<(Vec2, Vec2)>,
    cursor: Option<Vec2>,
}

/// What moves without anybody doing anything.
#[derive(Clone, Debug, Default)]
pub struct Live {
    pub beat: f64,
    pub t: f32,
    /// How loud what each track plays is right now.
    pub loud: [f32; TRACKS],
    /// Knobs a song is moving: which, and where to.
    pub moved: Vec<(u16, f32)>,
}

impl Info {
    pub fn of(session: &Session, id: Id, desk: Option<&Desk>) -> Self {
        let s = &session.studio;
        let time = session.time(id);
        let shared = s.things.get(&id).and_then(|t| t.shared.as_ref());
        let queue = shared.map_or(vec![], |s| s.queue.clone());
        let track = shared.and_then(|s| s.song()).map_or(0, |v| v.1.track as usize);
        let name = |t: usize| {
            let all = targets(s, id, t);
            let first = all.first().and_then(|a| find(&s.things.get(&a.0)?.key)).map_or("", |i| i.name);
            if all.len() > 1 { format!("{first} +{}", all.len() - 1) } else { first.into() }
        };
        Self {
            tracks: (0..TRACKS).map(|t| (name(t), drums(s, id, t))).collect(),
            knobs: knobs(s, id, track),
            names: queue.iter().map(|w| name_of(session, *w)).collect(),
            mine: queue.first() == Some(&session.me),
            here: queue.contains(&session.me),
            playing: time.playing,
            bpm: time.bpm,
            picked: desk.map_or(vec![], |d| d.picked.clone()),
            frame: desk.and_then(|d| if let Some(Drag::Frame { from }) = &d.drag { Some((*from, d.cursor?)) } else { None }),
            cursor: desk.and_then(|d| d.cursor),
        }
    }
}

/// What is heard and moving on every track.
pub fn live(session: &Session, sound: &Sound, id: Id, beat: f64, t: f32) -> Live {
    let mut live = Live { beat, t, ..Live::default() };
    let Ok(view) = sound.view.lock() else { return live };
    let track = session.studio.things.get(&id).and_then(|t| t.shared.as_ref()?.song()).map_or(0, |v| v.1.track as usize);
    for n in 0..TRACKS {
        let Some(look) = targets(&session.studio, id, n).first().and_then(|t| view.looks.get(sound.patch.slot(t.0)?)) else { continue };
        live.loud[n] = look.outs.iter().take(2).fold(0.0, |a: f32, o| a.max(o.abs())) / 5.0;
        if n == track {
            live.moved = look.moved.iter().filter(|m| (m.0 as usize) < 250).map(|m| (m.0 as u16, m.1)).collect();
        }
    }
    live
}

pub fn name_of(session: &Session, who: u8) -> String {
    session.people.iter().find(|p| p.who == who).map_or_else(|| if who == session.me { session.name.clone() } else { "SOMEBODY".into() }, |p| p.name.clone())
}

// ---- Where everything is --------------------------------------------------------------------

/// What can be done to notes: to those that are picked, or to all of a track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Quantize,
    Loosen,
    Up,
    Down,
    OctaveUp,
    OctaveDown,
    Sooner,
    Later,
    Shorter,
    Longer,
    Legato,
    Chords,
    Arp,
    Strum,
    Twice,
    Half,
    Backwards,
    Mirror,
    Ratchet,
    Thin,
    Shuffle,
    Swell,
    Even,
    Copy,
    Paste,
    Delete,
}

const CHANGES: [(&str, Change, &str); 26] = [
    ("QUANTIZE", Change::Quantize, "PUTS NOTES ON THE GRID"),
    ("LOOSEN", Change::Loosen, "A LITTLE LATE, A LITTLE EARLY, NEVER EQUALLY LOUD"),
    ("NOTE +", Change::Up, "ONE STEP UP IN THE SCALE"),
    ("NOTE -", Change::Down, "ONE STEP DOWN IN THE SCALE"),
    ("OCT +", Change::OctaveUp, "AN OCTAVE UP"),
    ("OCT -", Change::OctaveDown, "AN OCTAVE DOWN"),
    ("< EARLIER", Change::Sooner, "ONE GRID STEP EARLIER"),
    ("LATER >", Change::Later, "ONE GRID STEP LATER"),
    ("SHORTER", Change::Shorter, "HALF AS LONG"),
    ("LONGER", Change::Longer, "TWICE AS LONG"),
    ("LEGATO", Change::Legato, "EVERY NOTE LASTS UNTIL THE NEXT"),
    ("CHORDS", Change::Chords, "A TRIAD ON EVERY NOTE, IN THE SONG'S KEY"),
    ("BREAK UP", Change::Arp, "CHORDS BECOME ONE NOTE AFTER ANOTHER"),
    ("STRUM", Change::Strum, "CHORDS AS IF ON A GUITAR"),
    ("2X FASTER", Change::Twice, "TWICE AS FAST, AND TWICE"),
    ("2X SLOWER", Change::Half, "HALF AS FAST"),
    ("BACKWARDS", Change::Backwards, "THE LAST NOTE FIRST"),
    ("MIRROR", Change::Mirror, "UP IS DOWN"),
    ("ROLL", Change::Ratchet, "EVERY NOTE TWICE IN THE SAME TIME"),
    ("THIN OUT", Change::Thin, "TAKES SOME AWAY"),
    ("SHUFFLE", Change::Shuffle, "THE SAME RHYTHM, OTHER NOTES"),
    ("SWELL", Change::Swell, "FROM SOFT TO LOUD"),
    ("EVEN", Change::Even, "ALL AS LOUD AS A NEW NOTE"),
    ("COPY", Change::Copy, "CTRL + C"),
    ("PASTE", Change::Paste, "CTRL + V"),
    ("DELETE", Change::Delete, "THE DELETE KEY"),
];

const SHAPES: [&str; 6] = ["RISE", "FALL", "WAVE", "STEPS", "DICE", "CLEAR"];

#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Play,
    Rec,
    Home,
    Bpm(i8),
    Tap,
    Mode,
    Swing(i8),
    Key(i8),
    Scale(i8),
    Undo(bool),
    Pass,
    Tab(u8),
    Tool(u8),
    Snap(i8),
    Zoom(i8),
    Page(i8),
    Chord(i8),
    Ghosts,
    Fold,
    Octave(i8),
    Track(u8),
    Mute(u8),
    Solo(u8),
    /// A place on the grid: how many ticks into the pattern, and which note.
    Note(u32, u8),
    Hear(u8),
    Lane(u32, u8),
    LaneOf(u8),
    Drop,
    Shape(u8),
    Change(Change),
    Make,
    Knob(u16),
    Auto(u16),
    Panel(i8),
    Pattern(u8),
    Bars(i8),
    Double,
    Clone,
    Clear,
    Row(u8),
    AddRow,
    CutRow,
    Times(i8),
    Shift(i8),
    From,
    Next,
    Loop,
    /// A track in one part of the song.
    Clip(u8, u8),
    /// On the TRACKS page: how loud, and everything else that has a minus and a plus.
    Level(u8, u8),
    Fx(u8, u8, i8),
}

/// What each button is for: said on top while the pointer is on it.
fn tip(h: &Hit) -> &'static str {
    match h {
        Hit::Play => "START AND STOP THE WHOLE STUDIO. SPACE",
        Hit::Rec => "WHAT YOU PLAY IS WRITTEN DOWN: ON THIS COMPUTER'S KEYS, OR ON WHAT IS PLUGGED IN. R",
        Hit::Home => "BACK TO THE START",
        Hit::Bpm(_) => "HOW FAST. THE WHEEL WORKS TOO",
        Hit::Tap => "CLICK IT IN TIME WITH WHAT YOU HEAR IN YOUR HEAD",
        Hit::Mode => "PLAYS ONE PATTERN ROUND AND ROUND, OR THE SONG",
        Hit::Swing(_) => "EVERY SECOND STEP COMES LATE",
        Hit::Key(_) | Hit::Scale(_) => "THE SONG'S KEY: BRIGHT ROWS BELONG TO IT",
        Hit::Undo(false) => "TAKES BACK THE LAST THING. CTRL + Z",
        Hit::Undo(true) => "DOES IT AGAIN. CTRL + Y",
        Hit::Pass => "HANDS THE MOUSE TO WHO SITS BESIDE YOU, OR ASKS FOR IT. F",
        Hit::Tab(0) => "DRAW NOTES AND MOVE KNOBS",
        Hit::Tab(1) => "THE WHOLE SONG AT A GLANCE",
        Hit::Tab(_) => "HOW LOUD EVERY TRACK IS, AND WHAT HAPPENS TO ITS NOTES ON THE WAY OUT",
        Hit::Tool(0) => "PEN: CLICK PUTS A NOTE, DRAG MAKES IT LONGER, ITS END STRETCHES IT",
        Hit::Tool(1) => "PICK: DRAG A BOX ROUND NOTES, THEN MOVE OR CHANGE ALL OF THEM",
        Hit::Tool(_) => "RUBBER: WIPES. THE RIGHT BUTTON ALWAYS DOES",
        Hit::Snap(_) => "THE GRID NOTES KEEP TO. SHIFT WHILE DRAGGING LETS GO OF IT",
        Hit::Zoom(_) => "HOW MANY BARS YOU SEE. CTRL AND THE WHEEL DO IT TOO",
        Hit::Page(_) => "ON TO THE NEXT BARS",
        Hit::Chord(_) => "WHAT ONE CLICK PUTS",
        Hit::Ghosts => "SHOWS THE NOTES OF THE OTHER TRACKS",
        Hit::Fold => "HIDES THE NOTES THAT ARE NOT IN THE KEY",
        Hit::Octave(_) => "HIGHER OR LOWER. THE WHEEL DOES IT TOO",
        Hit::Track(_) => "THIS TRACK. 1 TO 8",
        Hit::Mute(_) => "SILENT",
        Hit::Solo(_) => "ONLY THIS ONE",
        Hit::Hear(_) => "HEAR IT",
        Hit::Lane(..) => "DRAW HOW HARD, OR WHERE THE KNOB SHOULD BE",
        Hit::LaneOf(_) => "WHAT IS DRAWN HERE",
        Hit::Drop => "LETS GO OF THIS KNOB",
        Hit::Shape(_) => "DRAWS A WHOLE CURVE AT ONCE",
        Hit::Change(c) => CHANGES.iter().find(|a| a.1 == *c).map_or("", |a| a.2),
        Hit::Make => "NO IDEA? THIS HAS ONE",
        Hit::Knob(_) => "THE REAL KNOB OVER THERE: DRAG IT UP AND DOWN",
        Hit::Auto(_) => "THE SONG MOVES THIS KNOB: DRAW HOW UNDER THE NOTES",
        Hit::Panel(_) => "MORE KNOBS",
        Hit::Pattern(_) => "SIXTEEN PATTERNS. IT CHANGES WHEN THIS ONE IS OVER",
        Hit::Bars(_) => "HOW LONG THE PATTERN IS",
        Hit::Double => "TWICE AS LONG, WITH THE SAME AGAIN BEHIND IT",
        Hit::Clone => "COPIES THIS PATTERN TO THE NEXT EMPTY ONE",
        Hit::Clear => "EMPTIES THE PATTERN. UNDO BRINGS IT BACK",
        Hit::Row(_) => "A PART OF THE SONG",
        Hit::AddRow => "PUTS THIS PATTERN INTO THE SONG",
        Hit::CutRow => "TAKES THIS PART OUT OF THE SONG",
        Hit::Times(_) => "HOW OFTEN. 0: UNTIL SOMEBODY PRESSES GO ON",
        Hit::Shift(_) => "EARLIER OR LATER IN THE SONG",
        Hit::From => "PLAYS THE SONG FROM THIS PART",
        Hit::Next => "ON TO THE NEXT PART WHEN THIS ONE IS OVER. T",
        Hit::Loop => "WHAT COMES AFTER THE END",
        Hit::Clip(..) => "CLICK: THIS TRACK IS SILENT IN THIS PART",
        Hit::Level(..) => "HOW HARD ITS NOTES ARE PLAYED",
        Hit::Fx(_, k, _) => FX.get(*k as usize).map_or("", |f| f.1),
        Hit::Note(..) => "",
    }
}

const FX: [(&str, &str); 10] = [
    ("PITCH", "SEMITONES UP OR DOWN"),
    ("LENGTH", "SHORT AND DRY, OR LONG"),
    ("LATE", "BEHIND THE BEAT, OR AHEAD OF IT"),
    ("LOOSE", "HOW HUMAN IT PLAYS"),
    ("CHANCE", "HOW LIKELY EACH NOTE IS PLAYED"),
    ("ECHO", "NOTES THAT COME BACK SOFTER"),
    ("ECHO GAP", "STEPS BETWEEN THEM"),
    ("ARP", "BREAKS HELD CHORDS UP"),
    ("ARP RATE", "HOW FAST"),
    ("ARP SPAN", "OVER HOW MANY OCTAVES"),
];

struct Button {
    at: Rect,
    hit: Hit,
    words: String,
    lit: bool,
    tone: u32,
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, x + w, y + h)
}

/// How wide a tick is, the first one in sight, and how many there are.
fn page(song: &Song, v: &View) -> (f32, u32, u32) {
    let bars = song.patterns[v.pattern as usize].bars as u32;
    let zoom = (v.zoom as u32).min(bars);
    let first = (v.page as u32).min(bars.div_ceil(zoom) - 1) * zoom;
    let bar = BAR as u32;
    (GRID.width() / (zoom * bar) as f32, first * bar, zoom * bar)
}

/// The notes in sight, lowest first.
fn rows(song: &Song, info: &Info, v: &View) -> Vec<u8> {
    match info.tracks.get(v.track as usize).and_then(|t| t.1.as_ref()) {
        Some(d) => (0..d.len().clamp(4, 16) as u8).collect(),
        None if v.fold => (v.low..=127).filter(|n| song.in_scale(*n)).take(NOTES).collect(),
        None => { let low = v.low.min(128 - NOTES as u8); (low..low + NOTES as u8).collect() }
    }
}

fn kit(info: &Info, track: u8) -> bool {
    info.tracks.get(track as usize).is_some_and(|t| t.1.is_some())
}

/// Whether the song plays, not one pattern.
fn whole(song: &Song) -> bool {
    song.cue.next.map_or(song.cue.song, |n| n.0)
}

fn note_name(n: u8) -> String {
    format!("{}{}", ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][n as usize % 12], n as i32 / 12 - 1)
}

fn letter(p: u8) -> char {
    (b'A' + p % 16) as char
}

const ROW_WIDE: f32 = 70.0;
const ROWS: usize = 17;
/// Parts of the song on the SONG page: how wide a bar is, and the first one in sight.
const CLIPS: Rect = Rect { min: Vec2::new(212.0, 112.0), max: Vec2::new(1036.0, 496.0) };

fn first_row(v: &View) -> usize {
    (v.row as usize).saturating_sub(ROWS - 3)
}

/// Every part of the song in sight on the SONG page: which, and from where to where.
fn sections(song: &Song, v: &View) -> Vec<(usize, f32, f32)> {
    let long = |r: &Row| song.patterns[r.pattern as usize].bars as f32 * r.times.max(1) as f32;
    let all: f32 = song.rows.iter().map(long).sum();
    let bar = (CLIPS.width() / all.max(8.0)).max(13.0);
    let mut x = CLIPS.min.x;
    let mut first = 0;
    // (Far enough along that the chosen part is in sight.)
    while first < v.row as usize && song.rows[first..=(v.row as usize).min(song.rows.len().saturating_sub(1))].iter().map(long).sum::<f32>() * bar > CLIPS.width() * 0.8 { first += 1 }
    let mut out = Vec::new();
    for (n, r) in song.rows.iter().enumerate().skip(first) {
        let w = long(r) * bar;
        if x >= CLIPS.max.x - 4.0 { break }
        out.push((n, x, (x + w).min(CLIPS.max.x)));
        x += w;
    }
    out
}

const STRIP: f32 = 104.5;
const FADER: (f32, f32) = (134.0, 246.0);
const FX_TOP: f32 = 302.0;
const FX_HIGH: f32 = 34.0;

/// Every button on the screen: drawn from this, and hit by this.
fn buttons(song: &Song, v: &View, info: &Info) -> Vec<Button> {
    const PLAIN: u32 = 0x9fb6e8;
    const GREEN: u32 = 0x3dffb0;
    const GOLD: u32 = 0xffd84a;
    const RED: u32 = 0xff4a5a;
    let mut all = Vec::with_capacity(160);
    let mut put = |x: f32, y: f32, w: f32, h: f32, hit: Hit, words: &str, lit: bool, tone: u32| all.push(Button { at: rect(x, y, w, h), hit, words: words.into(), lit, tone });
    let pattern = &song.patterns[v.pattern as usize];
    let part = &pattern.parts[v.track as usize];

    // The top: the clock and the key.
    put(12.0, 8.0, 34.0, 36.0, Hit::Home, "<<", false, PLAIN);
    put(50.0, 8.0, 74.0, 36.0, Hit::Play, if info.playing { "STOP" } else { "PLAY" }, info.playing, GREEN);
    put(128.0, 8.0, 54.0, 36.0, Hit::Rec, "REC", v.rec, RED);
    put(366.0, 8.0, 24.0, 36.0, Hit::Bpm(-1), "-", false, PLAIN);
    put(454.0, 8.0, 24.0, 36.0, Hit::Bpm(1), "+", false, PLAIN);
    put(482.0, 8.0, 42.0, 36.0, Hit::Tap, "TAP", false, PLAIN);
    put(534.0, 8.0, 98.0, 36.0, Hit::Mode, if whole(song) { "SONG" } else { "PATTERN" }, whole(song), GOLD);
    put(642.0, 8.0, 22.0, 36.0, Hit::Swing(-1), "-", false, PLAIN);
    put(724.0, 8.0, 22.0, 36.0, Hit::Swing(1), "+", false, PLAIN);
    let key = note_name(song.key);
    put(756.0, 8.0, 40.0, 36.0, Hit::Key(1), &key[..key.len() - 2], false, GOLD);
    put(800.0, 8.0, 112.0, 36.0, Hit::Scale(1), SCALES[song.scale as usize].0, false, GOLD);
    put(922.0, 8.0, 52.0, 36.0, Hit::Undo(false), "UNDO", false, PLAIN);
    put(978.0, 8.0, 52.0, 36.0, Hit::Undo(true), "REDO", false, PLAIN);
    if info.here && (info.names.len() > 1 || !info.mine) {
        put(1186.0, 8.0, 84.0, 36.0, Hit::Pass, if info.mine { "HAND ON" } else { "ASK" }, false, GOLD);
    }
    // The second line: pages, and what the page needs.
    for (n, w) in ["NOTES", "SONG", "TRACKS"].into_iter().enumerate() {
        put(12.0 + n as f32 * 64.0, 52.0, 60.0, 30.0, Hit::Tab(n as u8), w, v.tab as usize == n, GREEN);
    }
    if v.tab == 0 {
        for (n, w) in ["PEN", "PICK", "RUBBER"].into_iter().enumerate() {
            put(212.0 + n as f32 * 62.0, 52.0, 58.0, 30.0, Hit::Tool(n as u8), w, v.tool as usize == n, 0x4fc3ff);
        }
        put(406.0, 52.0, 84.0, 30.0, Hit::Snap(1), &format!("GRID {}", SNAPS[v.snap as usize].0), false, PLAIN);
        put(494.0, 52.0, 102.0, 30.0, Hit::Chord(1), CHORDS[v.chord as usize].0, v.chord > 0, GOLD);
        let seen = v.zoom.min(pattern.bars);
        put(600.0, 52.0, 24.0, 30.0, Hit::Page(-1), "<", false, PLAIN);
        put(628.0, 52.0, 52.0, 30.0, Hit::Zoom(1), &format!("{seen} {}", if seen == 1 { "BAR" } else { "BARS" }), false, PLAIN);
        put(684.0, 52.0, 24.0, 30.0, Hit::Page(1), ">", false, PLAIN);
        put(714.0, 52.0, 66.0, 30.0, Hit::Ghosts, "GHOSTS", v.ghosts, 0xb07bff);
        if !kit(info, v.track) {
            put(784.0, 52.0, 70.0, 30.0, Hit::Fold, "IN KEY", v.fold, 0xb07bff);
        }
    }
    // Tracks.
    for (t, track) in song.tracks.iter().enumerate() {
        let y = TOP + t as f32 * TRACK;
        put(146.0, y + 5.0, 24.0, 20.0, Hit::Mute(t as u8), "M", track.mute, RED);
        put(173.0, y + 5.0, 24.0, 20.0, Hit::Solo(t as u8), "S", track.solo, GOLD);
        put(8.0, y + 1.0, 192.0, TRACK - 3.0, Hit::Track(t as u8), "", v.track as usize == t, TINTS[t]);
    }
    match v.tab {
        0 => {
            // What lies under the grid.
            for n in 0..=part.lanes.len() {
                let words = if n == 0 { "HOW HARD" } else { &part.lanes[n - 1].knob };
                put(8.0, 504.0 + n as f32 * 28.0, if n > 0 { 162.0 } else { 192.0 }, 25.0, Hit::LaneOf(n as u8), words, v.lane as usize == n, GREEN);
                if n > 0 && v.lane as usize == n { put(174.0, 504.0 + n as f32 * 28.0, 26.0, 25.0, Hit::Drop, "X", false, RED) }
            }
            for (n, w) in SHAPES.into_iter().enumerate() {
                put(258.0 + n as f32 * 60.0, 570.0, 57.0, 18.0, Hit::Shape(n as u8), w, false, GREEN);
            }
            if !kit(info, v.track) {
                put(212.0, 88.0, 21.0, 21.0, Hit::Octave(-1), "-", false, PLAIN);
                put(235.0, 88.0, 21.0, 21.0, Hit::Octave(1), "+", false, PLAIN);
            }
            for (n, (w, c, _)) in CHANGES.into_iter().enumerate() {
                let (r, q) = (n / 13, n % 13);
                put(212.0 + q as f32 * 63.4, 592.0 + r as f32 * 27.0, 61.0, 24.0, Hit::Change(c), w, false, if c == Change::Delete { RED } else { PLAIN });
            }
        }
        1 => {
            for (n, x0, x1) in sections(song, v) {
                put(x0 + 1.0, 90.0, x1 - x0 - 2.0, 20.0, Hit::Row(n as u8), &format!("{}{}", letter(song.rows[n].pattern), if song.rows[n].times == 1 { String::new() } else { format!(" X{}", song.rows[n].times) }), v.row as usize == n, GOLD);
                for t in 0..TRACKS {
                    put(x0 + 1.0, TOP + t as f32 * TRACK + 2.0, x1 - x0 - 2.0, TRACK - 4.0, Hit::Clip(n as u8, t as u8), "", false, TINTS[t]);
                }
            }
        }
        _ => {
            for t in 0..TRACKS {
                let x = 208.0 + t as f32 * STRIP;
                put(x + 34.0, FADER.0 - 8.0, STRIP - 52.0, FADER.1 - FADER.0 + 16.0, Hit::Level(t as u8, 0), "", false, TINTS[t]);
                put(x + 6.0, 270.0, 44.0, 24.0, Hit::Mute(t as u8), "MUTE", song.tracks[t].mute, RED);
                put(x + 54.0, 270.0, 44.0, 24.0, Hit::Solo(t as u8), "SOLO", song.tracks[t].solo, GOLD);
                for k in 0..FX.len() {
                    let y = FX_TOP + k as f32 * FX_HIGH;
                    put(x + 6.0, y, 20.0, 30.0, Hit::Fx(t as u8, k as u8, -1), "-", false, PLAIN);
                    put(x + STRIP - 27.0, y, 20.0, 30.0, Hit::Fx(t as u8, k as u8, 1), "+", false, PLAIN);
                }
            }
        }
    }
    // The knobs of what is plugged in.
    if info.knobs.len() > KNOBS {
        put(1206.0, 94.0, 30.0, 24.0, Hit::Panel(-1), "<", false, PLAIN);
        put(1240.0, 94.0, 30.0, 24.0, Hit::Panel(1), ">", false, PLAIN);
    }
    for q in 0..KNOBS {
        let Some(k) = info.knobs.get(v.panel as usize * KNOBS + q) else { break };
        let m = knob_at(q);
        let there = part.lanes.iter().any(|l| l.knob == k.1);
        put(m.x + 14.0, m.y + 7.0, 22.0, 20.0, Hit::Auto(k.0), "~", there, GREEN);
        put(m.x - 36.0, m.y - 26.0, 72.0, 72.0, Hit::Knob(k.0), "", false, PLAIN);
    }
    put(1052.0, 616.0, 220.0, 26.0, Hit::Auto(VOLTS_AT), "DRAW FOR THE MOVE JACK", part.lanes.iter().any(|l| l.knob == MOVE), GREEN);
    // Patterns.
    for p in 0..PATTERNS {
        put(8.0 + p as f32 * 60.0, 656.0, 57.0, 58.0, Hit::Pattern(p as u8), "", v.pattern as usize == p, GOLD);
    }
    put(976.0, 656.0, 24.0, 27.0, Hit::Bars(-1), "-", false, PLAIN);
    put(1068.0, 656.0, 24.0, 27.0, Hit::Bars(1), "+", false, PLAIN);
    put(976.0, 687.0, 116.0, 27.0, Hit::Double, "TWICE AS LONG", false, PLAIN);
    put(1098.0, 656.0, 84.0, 27.0, Hit::Clone, "COPY TO NEW", false, PLAIN);
    put(1186.0, 656.0, 86.0, 27.0, Hit::Clear, "CLEAR ALL", false, RED);
    put(1098.0, 687.0, 174.0, 27.0, Hit::Make, "MAKE SOMETHING UP", false, GREEN);
    // The song.
    for (n, r) in song.rows.iter().enumerate().skip(first_row(v)).take(ROWS) {
        let x = 8.0 + (n - first_row(v)) as f32 * (ROW_WIDE + 4.0);
        let times = if r.times == 0 { "HOLD".into() } else { format!("X{}", r.times) };
        put(x, 722.0, ROW_WIDE, 36.0, Hit::Row(n as u8), &format!("{} {times}", letter(r.pattern)), v.row as usize == n, GOLD);
    }
    let mut x = 8.0;
    let mut tool = |w: f32, hit: Hit, words: &str, lit: bool, tone: u32| {
        put(x, 766.0, w, 27.0, hit, words, lit, tone);
        x += w + 5.0;
    };
    tool(170.0, Hit::AddRow, &format!("ADD {} TO THE SONG", letter(v.pattern)), false, GREEN);
    if !song.rows.is_empty() {
        tool(76.0, Hit::Times(-1), "FEWER", false, PLAIN);
        tool(76.0, Hit::Times(1), "MORE", false, PLAIN);
        tool(90.0, Hit::Shift(-1), "< EARLIER", false, PLAIN);
        tool(90.0, Hit::Shift(1), "LATER >", false, PLAIN);
        tool(94.0, Hit::CutRow, "TAKE OUT", false, RED);
        tool(140.0, Hit::From, "PLAY FROM HERE", false, GREEN);
        tool(100.0, Hit::Next, "GO ON >>", song.cue.next.is_some() && info.playing, GOLD);
        tool(170.0, Hit::Loop, if song.again { "AT THE END: AGAIN" } else { "AT THE END: STOP" }, song.again, PLAIN);
    }
    all
}

const VOLTS_AT: u16 = oz_rack::score::VOLTS;

/// The middle of a knob beside the grid.
fn knob_at(q: usize) -> Vec2 {
    Vec2::new(1088.0 + (q % 3) as f32 * 74.0, 156.0 + (q / 3) as f32 * 94.0)
}

/// What is under a point.
pub fn hit(song: &Song, v: &View, info: &Info, p: Vec2) -> Option<Hit> {
    if let Some(b) = buttons(song, v, info).into_iter().find(|b| b.at.contains(p)) {
        if let Hit::Level(t, _) = b.hit {
            return Some(Hit::Level(t, ((FADER.1 - p.y) / (FADER.1 - FADER.0) * 200.0).clamp(0.0, 200.0) as u8));
        }
        return Some(b.hit);
    }
    if v.tab != 0 {
        return None;
    }
    let (wide, first, _) = page(song, v);
    let rows = rows(song, info, v);
    let note = |y: f32| rows[(((GRID.max.y - 0.01 - y) / GRID.height() * rows.len() as f32).max(0.0) as usize).min(rows.len() - 1)];
    let tick = |x: f32| first + ((x.min(GRID.max.x - 0.01) - GRID.min.x) / wide) as u32;
    if GRID.contains(p) {
        return Some(Hit::Note(tick(p.x), note(p.y)));
    }
    if p.x > 208.0 && p.x < GRID.min.x && p.y >= GRID.min.y && p.y < GRID.max.y {
        return Some(Hit::Hear(note(p.y)));
    }
    (p.x >= LANE.min.x && p.x < LANE.max.x && p.y > LANE.min.y - 6.0 && p.y < LANE.max.y + 6.0).then(|| Hit::Lane(tick(p.x) / TICKS, (((LANE.max.y - p.y) / LANE.height()).clamp(0.0, 1.0) * FULL as f32) as u8))
}

// ---- The picture ----------------------------------------------------------------------------

/// The parts of the screen as they were painted last.
#[derive(Default)]
pub struct Screen {
    like: [u64; 5],
    over: Vec<[usize; 4]>,
}

const INK: u32 = 0xe8ecf4;
const DIM: u32 = 0x8e98b0;
const BACK: u32 = 0x0c0f17;
const SHEET: u32 = 0x151a26;

impl Screen {
    /// Brings a picture up to date. `base` has everything but what moves; what comes back is
    /// where `c` has changed.
    pub fn paint(&mut self, base: &mut Canvas, c: &mut Canvas, song: &Song, v: &View, info: &Info, live: &Live) -> Vec<[usize; 4]> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let of = |f: &dyn std::ops::Fn(&mut DefaultHasher)| { let mut h = DefaultHasher::new(); f(&mut h); h.finish() | 1 };
        let knobs = |h: &mut DefaultHasher| info.knobs.iter().for_each(|k| (k.0, &k.1, (k.2 * 500.0) as i32).hash(h));
        let v0 = View { mouse: [0; 2], ..*v };
        let pattern = &song.patterns[v.pattern as usize];
        let new = [
            of(&|h| { (v0.tab, v0.tool, v0.snap, v0.chord, v0.zoom, v0.page, v0.fold, v0.ghosts, v0.rec, v0.track, v0.pattern).hash(h); (song.swing, song.key, song.scale, whole(song), info.playing, (info.bpm * 10.0) as i32, &info.names, info.mine, info.here).hash(h) }),
            of(&|h| { (v0.track, v0.pattern, v0.tab, v0.lane, pattern, &song.tracks).hash(h); info.tracks.iter().for_each(|t| t.0.hash(h)) }),
            of(&|h| { (&info.picked, v0, info.tracks.get(v.track as usize)).hash(h); match v.tab { 0 => (pattern, song.key, song.scale).hash(h), 1 => song.hash(h), _ => song.tracks.hash(h) } }),
            of(&|h| { (v0.track, v0.panel, &pattern.parts[v.track as usize].lanes, &info.tracks[v.track as usize].0).hash(h); knobs(h) }),
            of(&|h| { (v0.pattern, v0.row, &song.patterns, &song.rows, song.again, song.cue.next.is_some() && info.playing).hash(h) }),
        ];
        let mut dirty = std::mem::take(&mut self.over);
        for (n, r) in PARTS.iter().enumerate() {
            if self.like[n] != new[n] {
                self.like[n] = new[n];
                section(base, n, song, v, info);
                dirty.push([r.min.x as usize, r.min.y as usize, r.max.x as usize, r.max.y as usize]);
            }
        }
        for d in &dirty {
            for y in d[1]..d[3] {
                let (a, b) = (y * c.w + d[0], y * c.w + d[2]);
                c.px[a..b].copy_from_slice(&base.px[a..b]);
            }
        }
        c.touched = Some(vec![]);
        moving(c, song, v, info, live);
        self.over = c.touched.take().unwrap_or_default();
        dirty.extend(self.over.iter().copied());
        dirty
    }
}

fn section(c: &mut Canvas, n: usize, song: &Song, v: &View, info: &Info) {
    let r = PARTS[n];
    let at = Vec2::new;
    for y in r.min.y as usize..r.max.y as usize {
        // (A little lighter toward the top.)
        let tone = hex(BACK) * (1.25 - 0.4 * y as f32 / HIGH);
        c.px[y * WIDE as usize + r.min.x as usize..y * WIDE as usize + r.max.x as usize].fill(tone);
    }
    match n {
        0 => top(c, song, v, info),
        1 => list(c, song, v, info),
        2 => match v.tab { 0 => roll(c, song, v, info), 1 => arrange(c, song, v, info), _ => strips(c, song) },
        3 => panel(c, song, v, info),
        _ => foot(c, song, v),
    }
    for b in buttons(song, v, info).iter().filter(|b| r.contains(b.at.center())) {
        let (mid, size) = (b.at.center(), b.at.size());
        let tone = hex(b.tone);
        if b.words.is_empty() {
            continue;
        }
        c.veil(mid, size, 4.0, if b.lit { tone * 0.8 } else { hex(0x232b3d) }, 1.0);
        if !b.lit {
            c.veil(at(mid.x, b.at.min.y + 1.0), at(size.x - 6.0, 1.0), 0.0, Vec3::ONE, 0.07);
        }
        c.text(mid, &b.words, if size.y > 32.0 { 13.0 } else if size.y > 20.5 { 10.5 } else { 9.5 }, size.x - 8.0, Side::Middle, if b.lit { hex(0x0a0d14) } else { tone.lerp(hex(INK), 0.45) });
    }
}

/// The display in the top line, dark glass.
const CLOCK: Rect = Rect { min: Vec2::new(190.0, 8.0), max: Vec2::new(358.0, 44.0) };

fn top(c: &mut Canvas, song: &Song, v: &View, info: &Info) {
    let at = Vec2::new;
    let (ink, dim) = (hex(INK), hex(DIM));
    c.veil(at(WIDE * 0.5, 24.0), at(WIDE, 48.0), 0.0, hex(0x1b2232), 1.0);
    c.veil(at(WIDE * 0.5, 48.0), at(WIDE, 1.5), 0.0, hex(0x3dffb0), 0.35);
    c.veil(CLOCK.center(), CLOCK.size(), 5.0, hex(0x05070b), 1.0);
    c.text(at(422.0, 20.0), &format!("{:.0}", info.bpm), 17.0, 58.0, Side::Middle, ink);
    c.text(at(422.0, 37.0), "BPM", 9.0, 58.0, Side::Middle, dim);
    c.text(at(694.0, 20.0), &song.swing.to_string(), 15.0, 58.0, Side::Middle, ink);
    c.text(at(694.0, 37.0), "SWING", 9.0, 56.0, Side::Middle, dim);
    let room = if info.here && (info.names.len() > 1 || !info.mine) { 136.0 } else { 228.0 };
    match info.names.first() {
        Some(first) => {
            c.text(at(1042.0, if info.names.len() > 1 { 18.0 } else { 26.0 }), &if info.mine { "YOU HAVE THE MOUSE".into() } else { format!("{first} HAS THE MOUSE") }, 11.5, room, Side::Left, if info.mine { hex(0x3dffb0) } else { hex(0xffd84a) });
            if info.names.len() > 1 { c.text(at(1042.0, 35.0), &format!("NEXT: {}", info.names[1..].join(", ")), 9.5, room, Side::Left, dim) }
        }
        None => c.text(at(1042.0, 26.0), "SIT DOWN AND PLAY THE ROOM", 11.0, room, Side::Left, dim),
    }
    let _ = v;
}

/// Notes as little lines in a box.
fn sketch(c: &mut Canvas, r: Rect, p: &Pattern, part: &Part, tone: Vec3, times: u32) {
    let (lo, hi) = part.notes.iter().fold((127u8, 0u8), |a, n| (a.0.min(n.note), a.1.max(n.note)));
    let all = steps(p) as f32 * TICKS as f32;
    let wide = r.width() / times as f32;
    let thick = (r.height() / ((hi.max(lo) - lo) as f32 + 1.0)).clamp(1.4, 4.0);
    for q in 0..times {
        for n in part.notes.iter().filter(|n| (n.at as f32) < all) {
            let (x0, x1) = (n.at as f32 / all, ((n.at + n.long) as f32 / all).min(1.0));
            let up = if hi > lo { (n.note - lo) as f32 / (hi - lo) as f32 } else { 0.5 };
            let y = r.max.y - thick * 0.5 - up * (r.height() - thick);
            c.veil(Vec2::new(r.min.x + (q as f32 + (x0 + x1) * 0.5) * wide, y), Vec2::new(((x1 - x0) * wide - 0.6).max(1.4), thick), 0.0, tone, 1.0);
        }
    }
}

fn list(c: &mut Canvas, song: &Song, v: &View, info: &Info) {
    let at = Vec2::new;
    c.text(at(12.0, 100.0), "WHAT IT PLAYS", 9.5, 120.0, Side::Left, hex(DIM));
    let pattern = &song.patterns[v.pattern as usize];
    let solo = song.tracks.iter().any(|t| t.solo);
    for (t, (name, _)) in info.tracks.iter().enumerate() {
        let y = TOP + t as f32 * TRACK;
        let here = v.track as usize == t;
        let tone = hex(TINTS[t]);
        let quiet = song.tracks[t].mute || solo && !song.tracks[t].solo;
        c.veil(at(104.0, y + TRACK * 0.5 - 0.5), at(192.0, TRACK - 3.0), 5.0, if here { tone * 0.22 + hex(SHEET) } else { hex(SHEET) }, 1.0);
        c.veil(at(12.0, y + TRACK * 0.5 - 0.5), at(5.0, TRACK - 11.0), 2.0, tone, if quiet { 0.25 } else { 1.0 });
        let own = &song.tracks[t].name;
        c.text(at(20.0, y + 14.0), &format!("{} {}", t + 1, if !own.is_empty() { own } else if name.is_empty() { "NOT PLUGGED IN" } else { name }), 11.5, 122.0, Side::Left, if here { hex(INK) } else if name.is_empty() { hex(DIM) * 0.7 } else { hex(DIM) });
        sketch(c, Rect::new(20.0, y + 27.0, 142.0, y + 42.0), pattern, &pattern.parts[t], tone * if quiet { 0.3 } else { 0.85 }, 1);
        let fx = &song.tracks[t];
        let words = [(fx.arp > 0, "ARP"), (fx.echo > 0, "ECHO"), (fx.shift != 0, "PITCH"), (fx.chance < 100, "CHANCE")].iter().filter(|w| w.0).map(|w| w.1).next();
        if let Some(w) = words { c.text(at(197.0, y + 36.0), w, 8.5, 32.0, Side::Right, hex(0x3dffb0)) }
        c.veil(at(171.0, y + 29.0), at(50.0, 2.0), 0.0, hex(0x2a3348), 1.0);
    }
}

fn roll(c: &mut Canvas, song: &Song, v: &View, info: &Info) {
    let at = Vec2::new;
    let (ink, dim) = (hex(INK), hex(DIM));
    let pattern = &song.patterns[v.pattern as usize];
    let part = &pattern.parts[v.track as usize];
    let tint = hex(TINTS[v.track as usize]);
    let (wide, first, shown) = page(song, v);
    let rows = rows(song, info, v);
    let high = GRID.height() / rows.len() as f32;
    let kit = info.tracks.get(v.track as usize).and_then(|t| t.1.as_ref());
    let x = |t: f32| GRID.min.x + (t - first as f32) * wide;
    let row_y = |note: u8| rows.iter().position(|n| *n == note).map(|r| GRID.max.y - (r as f32 + 0.5) * high);
    for (r, n) in rows.iter().enumerate() {
        let y = GRID.max.y - (r as f32 + 0.5) * high;
        let black = [1, 3, 6, 8, 10].contains(&(n % 12));
        let back = if kit.is_some() { hex(if r % 2 == 0 { 0x1c2333 } else { 0x171d2a }) } else if n % 12 == song.key { hex(0x27324a) } else if song.in_scale(*n) { hex(0x1d2435) } else { hex(0x12161f) };
        c.veil(at(GRID.center().x, y), at(GRID.width(), high - 1.0), 0.0, back, 1.0);
        match kit {
            Some(k) => {
                c.veil(at(232.0, y), at(46.0, high - 2.0), 3.0, hex(0x232b3d), 1.0);
                c.text(at(232.0, y), k.get(r).map_or("", |s| s), 9.5, 42.0, Side::Middle, ink * 0.85);
            }
            None => {
                c.veil(at(232.0, y), at(48.0, high - 1.0), 1.5, hex(0xe2e5ec), 1.0);
                if black { c.veil(at(224.0, y), at(32.0, high - 1.0), 1.5, hex(0x1a1d26), 1.0) }
                if n % 12 == song.key || n % 12 == 0 {
                    c.text(at(254.0, y), &note_name(*n), 9.0, 28.0, Side::Right, hex(0x20242e));
                }
            }
        }
    }
    // Lines of the grid; as fine as notes are put.
    let snap = SNAPS[v.snap as usize].1;
    let fine = if snap as f32 * wide < 5.0 { 24 } else { snap };
    for s in 0..=shown / fine {
        let t = s * fine;
        c.veil(at(x((first + t) as f32), GRID.center().y), at(1.0, GRID.height()), 0.0, hex(0xaebbd6), 0.08);
    }
    for s in 0..=shown / (TICKS * 4) {
        let t = first + s * TICKS * 4;
        let bar = t.is_multiple_of(BAR as u32);
        for r in [GRID, LANE] { c.veil(at(x(t as f32), r.center().y), at(if bar { 1.8 } else { 1.0 }, r.height()), 0.0, hex(0xaebbd6), if bar { 0.6 } else { 0.26 }) }
        if s < shown / (TICKS * 4) {
            let words = if bar { format!("{}", t / BAR as u32 + 1) } else { format!("{}.{}", t / BAR as u32 + 1, t % BAR as u32 / (TICKS * 4) + 1) };
            c.text(at(x(t as f32) + 4.0, 100.0), &words, if bar { 12.0 } else { 9.0 }, 40.0, Side::Left, if bar { ink } else { dim * 0.8 });
        }
    }
    let span = first..first + shown;
    // The other tracks, faintly: one hears what one sees.
    if v.ghosts && kit.is_none() {
        for (t, p) in pattern.parts.iter().enumerate().filter(|p| p.0 != v.track as usize && info.tracks[p.0].1.is_none()) {
            for n in p.notes.iter().filter(|n| (n.at as u32) < span.end && (n.at + n.long) as u32 > span.start) {
                let Some(y) = row_y(n.note) else { continue };
                let (x0, x1) = (x(n.at as f32).max(GRID.min.x), x((n.at + n.long) as f32).min(GRID.max.x));
                c.veil(at((x0 + x1) * 0.5, y), at((x1 - x0 - 1.0).max(2.0), high - 5.0), 2.0, hex(TINTS[t]), 0.26);
            }
        }
    }
    for n in part.notes.iter().filter(|n| (n.at as u32) < span.end && (n.at + n.long) as u32 > span.start) {
        let Some(y) = row_y(n.note) else {
            // Out of sight, above or below.
            let below = rows.first().is_some_and(|l| n.note < *l);
            c.veil(at(x(n.at as f32).max(GRID.min.x) + 4.0, if below { GRID.max.y - 2.0 } else { GRID.min.y + 2.0 }), at(8.0, 3.0), 1.0, tint, 1.0);
            continue;
        };
        let (x0, x1) = (x(n.at as f32).max(GRID.min.x), x((n.at + n.long) as f32).min(GRID.max.x));
        let k = 0.35 + 0.65 * n.vel as f32 / 127.0;
        let on = info.picked.contains(&(n.at, n.note));
        let (mid, size) = (at((x0 + x1) * 0.5, y), at((x1 - x0 - 1.0).max(3.0), high - 2.0));
        if on { c.veil(mid, size + 3.0, 4.0, Vec3::ONE, 1.0) }
        c.veil(mid, size, 3.0, tint * k, 1.0);
        c.veil(at(mid.x, mid.y - size.y * 0.27), at((size.x - 5.0).max(1.0), 1.6), 0.8, Vec3::ONE, 0.32);
        if size.x > 26.0 && kit.is_none() && high > 13.0 { c.text(at(x0 + 5.0, y + 1.0), &note_name(n.note), 8.5, size.x - 8.0, Side::Left, hex(0x0a0d14)) }
    }
    if part.notes.is_empty() {
        let words = if info.tracks[v.track as usize].0.is_empty() { "PLUG MIDI, OR PITCH AND GATE, OF THIS TRACK INTO SOMETHING THAT PLAYS" } else { "CLICK TO PUT A NOTE, DRAG TO MAKE IT LONGER. OR: MAKE SOMETHING UP" };
        c.text(GRID.center(), words, 13.0, 700.0, Side::Middle, ink * 0.55);
    }
    // Under it: how hard, or a knob.
    c.veil(LANE.center(), LANE.size() + 2.0, 0.0, hex(SHEET), 0.75);
    for q in 1..4 { c.veil(at(LANE.center().x, LANE.min.y + q as f32 * LANE.height() * 0.25), at(LANE.width(), 1.0), 0.0, hex(0xaebbd6), 0.07) }
    let lane = v.lane.checked_sub(1).and_then(|l| part.lanes.get(l as usize));
    let step = TICKS as f32 * wide;
    if let Some(l) = lane {
        let there = l.knob == MOVE || info.knobs.iter().any(|k| k.1 == l.knob);
        let mut old: Option<Vec2> = None;
        for s in first / TICKS..span.end / TICKS {
            let v = l.steps.get(s as usize).copied().unwrap_or(REST);
            if v == REST { old = None; continue }
            let p = at(x((s * TICKS) as f32) + step * 0.5, LANE.max.y - v as f32 / FULL as f32 * LANE.height());
            let tone = hex(0x3dffb0) * if there { 1.0 } else { 0.35 };
            c.veil(at(p.x, (p.y + LANE.max.y) * 0.5), at(step - 1.0, LANE.max.y - p.y + 1.0), 0.0, tone, 0.28);
            c.veil(p, at(step - 1.0, 2.4), 0.0, tone, 1.0);
            if let Some(o) = old { c.line(o + at(step * 0.5, 0.0), p - at(step * 0.5, 0.0), 1.2, tone, 0.6) }
            old = Some(p);
        }
        if !there { c.text(LANE.center(), "WHAT IS PLUGGED IN HAS NO SUCH KNOB", 12.0, 600.0, Side::Middle, hex(0xffa630)) }
        else if l.steps.iter().all(|s| *s == REST) { c.text(LANE.center(), "DRAW HOW THE KNOB SHOULD MOVE", 12.0, 600.0, Side::Middle, ink * 0.55) }
    } else {
        for n in part.notes.iter().filter(|n| span.contains(&(n.at as u32))) {
            let k = n.vel as f32 / 127.0;
            let p = at(x(n.at as f32) + 3.0, LANE.max.y - k * LANE.height());
            c.veil(at(p.x, (p.y + LANE.max.y) * 0.5), at(3.0, k * LANE.height()), 1.0, tint * 0.8, 1.0);
            c.disc(p + at(0.0, 2.0), if info.picked.contains(&(n.at, n.note)) { 5.0 } else { 3.6 }, if info.picked.contains(&(n.at, n.note)) { Vec3::ONE } else { tint }, 1.0);
        }
    }
    c.text(at(254.0, LANE.min.y + 6.0), "100", 8.5, 34.0, Side::Right, dim);
    c.text(at(254.0, LANE.max.y - 5.0), "0", 8.5, 34.0, Side::Right, dim);
}

fn arrange(c: &mut Canvas, song: &Song, v: &View, info: &Info) {
    let at = Vec2::new;
    for t in 0..TRACKS { c.veil(at(CLIPS.center().x, TOP + (t as f32 + 0.5) * TRACK), at(CLIPS.width(), TRACK - 2.0), 3.0, hex(SHEET), 1.0) }
    if song.rows.is_empty() {
        c.text(CLIPS.center(), "NO SONG YET", 20.0, 500.0, Side::Middle, hex(INK));
        c.text(CLIPS.center() + at(0.0, 26.0), "PICK A PATTERN BELOW AND ADD IT TO THE SONG, ONE AFTER ANOTHER", 12.0, 700.0, Side::Middle, hex(DIM));
    }
    for (n, x0, x1) in sections(song, v) {
        let r = song.rows[n];
        let p = &song.patterns[r.pattern as usize];
        if v.row as usize == n { c.veil(at((x0 + x1) * 0.5, CLIPS.center().y), at(x1 - x0, CLIPS.height()), 3.0, hex(0xffd84a), 0.10) }
        for t in 0..TRACKS {
            let part = &p.parts[t];
            let y = TOP + t as f32 * TRACK;
            let off = r.mutes >> t & 1 == 1;
            if part.is_empty() { continue }
            let tone = hex(TINTS[t]);
            c.veil(at((x0 + x1) * 0.5, y + TRACK * 0.5), at(x1 - x0 - 2.0, TRACK - 6.0), 4.0, tone * if off { 0.09 } else { 0.30 }, 1.0);
            c.veil(at((x0 + x1) * 0.5, y + 5.0), at(x1 - x0 - 4.0, 3.0), 1.0, tone * if off { 0.25 } else { 1.0 }, 1.0);
            sketch(c, Rect::new(x0 + 4.0, y + 12.0, x1 - 4.0, y + TRACK - 7.0), p, part, if off { tone * 0.22 } else { tone.lerp(Vec3::ONE, 0.25) }, r.times.clamp(1, 16) as u32);
            if off { c.text(at((x0 + x1) * 0.5, y + TRACK * 0.5 + 2.0), "SILENT", 9.0, x1 - x0 - 6.0, Side::Middle, hex(DIM)) }
        }
        c.veil(at(x1, CLIPS.center().y), at(1.4, CLIPS.height()), 0.0, hex(0xaebbd6), 0.35);
    }
    // What the whole of it comes to.
    let bars: u32 = song.rows.iter().map(|r| song.patterns[r.pattern as usize].bars as u32 * r.times.max(1) as u32).sum();
    let long = bars as f32 * 240.0 / info.bpm.max(1.0);
    let hold = song.rows.iter().any(|r| r.times == 0);
    for (n, (big, small)) in [(song.rows.len().to_string(), "PARTS"), (bars.to_string(), "BARS"), (format!("{}:{:02}{}", long as u32 / 60, long as u32 % 60, if hold { "+" } else { "" }), "MINUTES")].into_iter().enumerate() {
        let x = 300.0 + n as f32 * 170.0;
        c.veil(at(x, 545.0), at(158.0, 74.0), 7.0, hex(SHEET), 1.0);
        c.text(at(x, 536.0), &big, 26.0, 140.0, Side::Middle, hex(INK));
        c.text(at(x, 566.0), small, 10.0, 140.0, Side::Middle, hex(DIM));
    }
    for (k, w) in ["CLICK A CLIP: THAT TRACK IS SILENT IN THAT PART. SO ONE PATTERN MAKES A WHOLE SONG.", "A PART THAT IS ON HOLD GOES ON UNTIL SOMEBODY PRESSES GO ON: MADE FOR PLAYING LIVE.", "DOUBLE CLICK A PART TO OPEN ITS NOTES."].into_iter().enumerate() {
        c.text(at(216.0, 600.0 + k as f32 * 16.0), w, 10.0, 810.0, Side::Left, hex(DIM));
    }
    if let Some(r) = song.rows.get(v.row as usize) {
        c.text(at(760.0, 536.0), &format!("PART {}: PATTERN {}", v.row + 1, letter(r.pattern)), 15.0, 270.0, Side::Left, hex(0xffd84a));
        c.text(at(760.0, 560.0), &if r.times == 0 { "ON HOLD".into() } else { format!("{} TIMES", r.times) }, 11.0, 270.0, Side::Left, hex(INK));
    }
}

fn fx_words(t: &oz_rack::score::Track, k: usize) -> String {
    match k {
        0 => format!("{:+}", t.shift),
        1 => format!("{}%", t.gate),
        2 => format!("{:+}", t.late),
        3 => format!("{}%", t.loose),
        4 => format!("{}%", t.chance),
        5 => if t.echo == 0 { "OFF".into() } else { format!("X{}", t.echo) },
        6 => t.gap.to_string(),
        7 => oz_rack::score::ARPS[t.arp as usize].into(),
        8 => oz_rack::score::RATES[t.rate as usize].0.into(),
        _ => format!("{} OCT", t.span),
    }
}

fn strips(c: &mut Canvas, song: &Song) {
    let at = Vec2::new;
    let plain = oz_rack::score::Track::default();
    for (t, track) in song.tracks.iter().enumerate() {
        let x = 208.0 + t as f32 * STRIP;
        let tone = hex(TINTS[t]);
        c.veil(at(x + STRIP * 0.5, 368.0), at(STRIP - 4.0, 552.0), 6.0, hex(SHEET), 1.0);
        c.veil(at(x + STRIP * 0.5, 96.0), at(STRIP - 12.0, 4.0), 2.0, tone, 1.0);
        c.text(at(x + STRIP * 0.5, 112.0), &format!("TRACK {}", t + 1), 11.0, STRIP - 14.0, Side::Middle, hex(INK));
        // The fader, and room for how loud it is beside it.
        let mid = x + STRIP * 0.5 + 8.0;
        c.veil(at(mid, (FADER.0 + FADER.1) * 0.5), at(6.0, FADER.1 - FADER.0 + 8.0), 3.0, hex(0x05070b), 1.0);
        for q in 0..=4 {
            let y = FADER.1 - (FADER.1 - FADER.0) * q as f32 / 4.0;
            c.veil(at(mid, y), at(30.0, 1.0), 0.0, hex(0xaebbd6), 0.25);
        }
        let y = FADER.1 - (FADER.1 - FADER.0) * track.level as f32 / 200.0;
        c.veil(at(mid, (y + FADER.1) * 0.5), at(4.0, FADER.1 - y), 2.0, tone, 0.9);
        c.veil(at(mid, y + 2.0), at(34.0, 17.0), 4.0, Vec3::ZERO, 0.5);
        c.veil(at(mid, y), at(34.0, 16.0), 4.0, hex(0xd6dbe6), 1.0);
        c.veil(at(mid, y), at(30.0, 2.0), 0.0, tone, 1.0);
        c.veil(at(x + 20.0, (FADER.0 + FADER.1) * 0.5), at(12.0, FADER.1 - FADER.0 + 4.0), 2.0, hex(0x05070b), 1.0);
        c.text(at(mid, 260.0), &format!("{}%", track.level), 10.0, 60.0, Side::Middle, hex(INK));
        for (k, f) in FX.iter().enumerate() {
            let y = FX_TOP + k as f32 * FX_HIGH;
            let words = fx_words(track, k);
            let on = words != fx_words(&plain, k);
            c.veil(at(x + STRIP * 0.5, y + 15.0), at(STRIP - 56.0, 30.0), 3.0, hex(0x05070b), 0.7);
            c.text(at(x + STRIP * 0.5, y + 7.5), f.0, 8.0, STRIP - 60.0, Side::Middle, hex(DIM));
            c.text(at(x + STRIP * 0.5, y + 21.0), &words, 11.0, STRIP - 60.0, Side::Middle, if on { tone.lerp(Vec3::ONE, 0.25) } else { hex(INK) * 0.75 });
        }
    }
}

const ROUND: f32 = 2.36;

fn panel(c: &mut Canvas, song: &Song, v: &View, info: &Info) {
    let at = Vec2::new;
    let tone = hex(TINTS[v.track as usize]);
    let part = &song.patterns[v.pattern as usize].parts[v.track as usize];
    c.veil(PANEL.center(), PANEL.size() - 8.0, 7.0, hex(SHEET), 1.0);
    let name = &info.tracks[v.track as usize].0;
    c.veil(at(1056.0, 106.0), at(4.0, 22.0), 2.0, tone, 1.0);
    c.text(at(1064.0, 106.0), if name.is_empty() { "NOTHING PLUGGED IN" } else { name }, 12.5, if info.knobs.len() > KNOBS { 138.0 } else { 200.0 }, Side::Left, hex(INK));
    if info.knobs.is_empty() {
        for (k, w) in ["PLUG THIS TRACK'S MIDI JACK", "INTO A SYNTH AND ITS KNOBS", "SHOW UP HERE: TURN THEM,", "OR LET THE SONG DO IT."].into_iter().enumerate() {
            c.text(at(1162.0, 300.0 + k as f32 * 20.0), w, 11.0, 210.0, Side::Middle, hex(DIM));
        }
    }
    for q in 0..KNOBS {
        let Some(k) = info.knobs.get(v.panel as usize * KNOBS + q) else { break };
        let m = knob_at(q);
        let auto = part.lanes.iter().any(|l| l.knob == k.1);
        let arc = |a: f32, b: f32| (0..=20).map(|s| { let t = a + (b - a) * s as f32 / 20.0; m + at(t.sin(), -t.cos()) * 22.0 }).collect::<Vec<_>>();
        c.path(&arc(-ROUND, ROUND), 3.6, hex(0x2c3650), 1.0);
        if !auto { c.path(&arc(-ROUND, -ROUND + 2.0 * ROUND * k.2), 3.6, tone, 1.0) }
        c.disc(m + at(0.0, 1.5), 16.0, Vec3::ZERO, 0.5);
        c.disc(m, 15.5, hex(0x333d55), 1.0);
        c.disc(m - at(0.0, 1.5), 13.5, hex(0x434f6c), 1.0);
        if !auto { let t = -ROUND + 2.0 * ROUND * k.2; let d = at(t.sin(), -t.cos()); c.line(m + d * 5.0, m + d * 14.0, 2.6, Vec3::ONE, 1.0) }
        c.text(m + at(0.0, 38.0), &k.1, 9.0, 66.0, Side::Middle, if auto { hex(0x3dffb0) } else { hex(DIM).lerp(hex(INK), 0.35) });
    }
}

fn foot(c: &mut Canvas, song: &Song, v: &View) {
    let at = Vec2::new;
    c.veil(at(WIDE * 0.5, 649.0), at(WIDE, 1.5), 0.0, hex(0xaebbd6), 0.16);
    for (p, pattern) in song.patterns.iter().enumerate() {
        let r = rect(8.0 + p as f32 * 60.0, 656.0, 57.0, 58.0);
        let here = v.pattern as usize == p;
        let full = pattern.parts.iter().any(|p| !p.is_empty());
        c.veil(r.center(), r.size(), 5.0, if here { hex(0x4a3f1a) } else if full { hex(0x222a3c) } else { hex(0x141926) }, 1.0);
        c.text(at(r.min.x + 9.0, 666.0), &letter(p as u8).to_string(), 12.0, 14.0, Side::Middle, if here { hex(0xffd84a) } else if full { hex(INK) } else { hex(DIM) * 0.7 });
        if full {
            c.text(at(r.max.x - 5.0, 666.0), &format!("{}", pattern.bars), 9.0, 24.0, Side::Right, hex(DIM));
            for (t, part) in pattern.parts.iter().enumerate().filter(|p| !p.1.notes.is_empty()) {
                let y = 674.0 + t as f32 * 4.6;
                sketch(c, Rect::new(r.min.x + 5.0, y, r.max.x - 5.0, y + 3.6), pattern, part, hex(TINTS[t]), 1);
            }
        }
    }
    let bars = song.patterns[v.pattern as usize].bars;
    c.text(at(1034.0, 670.0), &format!("{bars} {}", if bars == 1 { "BAR" } else { "BARS" }), 11.0, 62.0, Side::Middle, hex(INK));
    if song.rows.is_empty() {
        c.text(at(14.0, 740.0), "NO SONG YET: ADD PATTERNS ONE AFTER ANOTHER", 12.0, 700.0, Side::Left, hex(DIM));
    }
}

/// Where the music is, what sounds, and the pointers.
fn moving(c: &mut Canvas, song: &Song, v: &View, info: &Info, live: &Live) {
    let at = Vec2::new;
    let tick = tick_of(live.beat);
    let green = hex(0x3dffb0);
    let words = if info.playing { format!("{:03}.{}.{}", tick / BAR + 1, tick % BAR / 96 + 1, tick % 96 / 24 + 1) } else { "---.-.-".into() };
    c.text(at(CLOCK.min.x + 10.0, 26.0), &words, 19.0, 96.0, Side::Left, green);
    let secs = if info.playing { live.beat as f32 * 60.0 / info.bpm.max(1.0) } else { 0.0 };
    c.text(at(CLOCK.max.x - 8.0, 20.0), &format!("{}:{:02}", secs as u32 / 60, secs as u32 % 60), 11.0, 48.0, Side::Right, green * 0.7);
    // Four lamps count along.
    for q in 0..4 { c.disc(at(CLOCK.max.x - 40.0 + q as f32 * 10.0, 36.0), 2.6, if info.playing && tick % BAR / 96 == q { green } else { hex(0x1c3a30) }, 1.0) }
    let here = info.playing.then(|| song.at(tick)).flatten();
    // How loud every track is.
    for t in 0..TRACKS {
        let k = live.loud[t].sqrt().min(1.0);
        if k < 0.03 { continue }
        let tone = if k > 0.92 { hex(0xff4a5a) } else { hex(TINTS[t]).lerp(Vec3::ONE, 0.2) };
        c.veil(at(146.0 + 25.0 * k, TOP + t as f32 * TRACK + 29.0), at(50.0 * k, 3.0), 1.0, tone, 1.0);
        if v.tab == 2 {
            let h = (FADER.1 - FADER.0) * k;
            c.veil(at(208.0 + t as f32 * STRIP + 20.0, FADER.1 - h * 0.5), at(9.0, h), 1.0, tone, 1.0);
        }
    }
    if let Some(a) = here {
        if v.tab == 0 && a.pattern == v.pattern as usize {
            let (wide, first, shown) = page(song, v);
            let x = GRID.min.x + (a.tick as f32 - first as f32) * wide;
            let rows = rows(song, info, v);
            let high = GRID.height() / rows.len() as f32;
            // What sounds now shines.
            for n in song.patterns[a.pattern].parts[v.track as usize].notes.iter().filter(|n| (n.at as u32..(n.at + n.long) as u32).contains(&a.tick)) {
                let Some(r) = rows.iter().position(|q| *q == n.note) else { continue };
                let y = GRID.max.y - (r as f32 + 0.5) * high;
                c.veil(at(232.0, y), at(48.0, high - 2.0), 2.0, hex(TINTS[v.track as usize]), 0.8);
                let (x0, x1) = ((GRID.min.x + (n.at as f32 - first as f32) * wide).max(GRID.min.x), (GRID.min.x + ((n.at + n.long) as f32 - first as f32) * wide).min(GRID.max.x));
                if x1 > x0 { c.veil(at((x0 + x1) * 0.5, y), at(x1 - x0 - 1.0, high - 2.0), 3.0, Vec3::ONE, 0.55) }
            }
            if a.tick >= first && a.tick < first + shown {
                c.veil(at(x - 5.0, GRID.center().y), at(10.0, GRID.height()), 0.0, green, 0.10);
                c.veil(at(x, (GRID.min.y + LANE.max.y) * 0.5), at(1.8, LANE.max.y - GRID.min.y), 0.0, green.lerp(Vec3::ONE, 0.5), 0.95);
                c.path(&[at(x - 5.0, GRID.min.y - 7.0), at(x + 5.0, GRID.min.y - 7.0), at(x, GRID.min.y), at(x - 5.0, GRID.min.y - 7.0)], 2.0, green, 1.0);
            }
        }
        let k = a.tick as f32 / (steps(&song.patterns[a.pattern]) * TICKS) as f32;
        let p = rect(8.0 + a.pattern as f32 * 60.0, 656.0, 57.0, 58.0);
        c.frame(p, green);
        c.veil(at(p.min.x + 57.0 * k, 685.0), at(1.6, 52.0), 0.0, Vec3::ONE, 0.8);
        if let Some(r) = a.row {
            let turns = song.rows[r].times.max(1) as f32;
            let part = ((a.turn as f32 + k) / turns).min(1.0);
            if r >= first_row(v) && r < first_row(v) + ROWS {
                let x = 8.0 + (r - first_row(v)) as f32 * (ROW_WIDE + 4.0);
                c.veil(at(x + ROW_WIDE * 0.5 * part, 756.0), at(ROW_WIDE * part, 4.0), 1.0, green, 1.0);
            }
            if v.tab == 1 && let Some(s) = sections(song, v).iter().find(|s| s.0 == r) {
                let x = s.1 + (s.2 - s.1) * part;
                c.veil(at(x, CLIPS.center().y), at(2.0, CLIPS.height()), 0.0, green.lerp(Vec3::ONE, 0.5), 0.95);
            }
        }
    }
    if let Some((whole, n, _)) = song.cue.next.filter(|n| info.playing && n.2 as u64 > tick / BAR && (live.t * 4.0).fract() < 0.5) {
        let r = if whole { rect(8.0 + (n as usize).saturating_sub(first_row(v)) as f32 * (ROW_WIDE + 4.0), 722.0, ROW_WIDE, 36.0) } else { rect(8.0 + n as f32 * 60.0, 656.0, 57.0, 58.0) };
        c.frame(r, hex(0xffd84a));
    }
    // Knobs the song turns.
    let part = &song.patterns[v.pattern as usize].parts[v.track as usize];
    for q in 0..KNOBS {
        let Some(k) = info.knobs.get(v.panel as usize * KNOBS + q) else { break };
        let moved = live.moved.iter().find(|m| m.0 == k.0).map(|m| m.1);
        if moved.is_none() && !part.lanes.iter().any(|l| l.knob == k.1) { continue }
        let t = -ROUND + 2.0 * ROUND * moved.unwrap_or(k.2);
        let (m, d) = (knob_at(q), at(t.sin(), -t.cos()));
        c.disc(m + d * 22.0, 4.0, green, 1.0);
        c.line(m + d * 5.0, m + d * 14.0, 2.6, green, 1.0);
    }
    if let Some((a, b)) = info.frame {
        let r = Rect::from_corners(a.clamp(GRID.min, GRID.max), b.clamp(GRID.min, GRID.max));
        c.veil(r.center(), r.size(), 0.0, hex(0x4fc3ff), 0.14);
        c.frame(r, hex(0x4fc3ff));
    }
    // What is under the pointer, and what it is for.
    if let Some(p) = info.cursor {
        let h = hit(song, v, info, p);
        if let Some(b) = buttons(song, v, info).iter().find(|b| b.at.contains(p)) { c.frame(b.at, hex(0x9fb6e8)) }
        let words = match &h {
            Some(Hit::Note(t, n)) => format!("{}   BAR {}.{}.{}", info.tracks[v.track as usize].1.as_ref().map_or(note_name(*n), |k| k.get(*n as usize).cloned().unwrap_or_default()), t / BAR as u32 + 1, t % BAR as u32 / 96 + 1, t % 96 / 24 + 1),
            Some(Hit::Lane(_, k)) => format!("{}%   {}", *k as u32 * 100 / FULL as u32, tip(&Hit::Lane(0, 0))),
            Some(Hit::Knob(n)) => { let k = info.knobs.iter().find(|k| k.0 == *n); k.map_or(String::new(), |k| format!("{}: {:.0}%   DRAG IT UP AND DOWN", k.1, k.2 * 100.0)) }
            Some(h) => tip(h).into(),
            None => String::new(),
        };
        c.text(at(1268.0, 67.0), &words, 10.5, 400.0, Side::Right, hex(0xc7d3f0));
    }
    if !info.names.is_empty() && !info.mine {
        let p = at(v.mouse[0] as f32 * WIDE, v.mouse[1] as f32 * HIGH) / 1000.0;
        for (o, tone) in [(1.5, Vec3::ZERO), (0.0, hex(0xffd84a))] {
            c.path(&[p + o, p + o + at(0.0, 19.0), p + o + at(5.5, 14.0), p + o + at(14.0, 14.0), p + o], 2.4, tone, 1.0);
        }
        c.text(p + at(18.0, 20.0), &info.names[0], 11.0, 120.0, Side::Left, hex(0xffd84a));
    }
}

impl Canvas {
    fn frame(&mut self, r: Rect, tone: Vec3) {
        let (mid, size) = (r.center(), r.size());
        for (m, s) in [(Vec2::new(mid.x, r.min.y), Vec2::new(size.x, 2.0)), (Vec2::new(mid.x, r.max.y), Vec2::new(size.x, 2.0)), (Vec2::new(r.min.x, mid.y), Vec2::new(2.0, size.y)), (Vec2::new(r.max.x, mid.y), Vec2::new(2.0, size.y))] {
            self.veil(m, s, 0.0, tone, 1.0);
        }
    }
}

// ---- What is done to notes ------------------------------------------------------------------

/// A note so many steps of the scale away.
fn along(song: &Song, note: u8, steps: i32) -> u8 {
    let mut n = note as i32;
    for _ in 0..steps.abs() {
        loop {
            n += steps.signum();
            if !(0..=127).contains(&n) { return note }
            if song.in_scale(n as u8) { break }
        }
    }
    n as u8
}

/// The notes one click puts.
fn chord(song: &Song, kind: u8, note: u8) -> Vec<u8> {
    let (_, steps) = CHORDS[kind as usize % CHORDS.len()];
    steps.iter().map(|s| if kind >= 6 { (note as i32 + s).min(127) as u8 } else { along(song, note, *s) }).collect()
}

/// Changes some notes; the rest of the part stays. What comes back are those that take their
/// place.
fn change(song: &Song, tones: &[Tone], what: Change, snap: u32, end: u32, drums: bool, vel: u8, seed: i32) -> Vec<Tone> {
    let mut out: Vec<Tone> = tones.to_vec();
    let r = |a: usize, b: i32| hash(seed.wrapping_add(a as i32 * 131), b);
    let (from, to) = (tones.iter().map(|t| t.at as u32).min().unwrap_or(0) / snap * snap, tones.iter().map(|t| (t.at + t.long) as u32).max().unwrap_or(0).div_ceil(snap) * snap);
    let (lo, hi) = (tones.iter().map(|t| t.note).min().unwrap_or(60), tones.iter().map(|t| t.note).max().unwrap_or(60));
    let starts: Vec<u16> = { let mut s: Vec<u16> = tones.iter().map(|t| t.at).collect(); s.sort_unstable(); s.dedup(); s };
    match what {
        Change::Quantize => for t in &mut out { t.at = ((t.at as u32 + snap / 2) / snap * snap % end) as u16; t.long = ((t.long as u32 + snap / 2) / snap * snap).max(snap) as u16 },
        Change::Loosen => for (k, t) in out.iter_mut().enumerate() { t.at = (t.at as i32 + (r(k, 1) * 7.0) as i32 - 3).clamp(0, end as i32 - 1) as u16; t.vel = (t.vel as f32 * (0.78 + 0.4 * r(k, 2))).clamp(1.0, 127.0) as u8 },
        Change::Up | Change::Down | Change::OctaveUp | Change::OctaveDown => for t in &mut out {
            t.note = match what { Change::Up if drums => (t.note + 1).min(15), Change::Down if drums => t.note.saturating_sub(1), Change::Up => along(song, t.note, 1), Change::Down => along(song, t.note, -1), _ if drums => t.note, Change::OctaveUp if hi < 116 => t.note + 12, Change::OctaveDown if lo >= 12 => t.note - 12, _ => t.note };
        },
        Change::Sooner => for t in &mut out { t.at = ((t.at as u32 + end - snap) % end) as u16 },
        Change::Later => for t in &mut out { t.at = ((t.at as u32 + snap) % end) as u16 },
        Change::Shorter => for t in &mut out { t.long = (t.long / 2).max(6) },
        Change::Longer => for t in &mut out { t.long = (t.long as u32 * 2).min(end - t.at as u32).max(1) as u16 },
        Change::Legato => for t in &mut out { t.long = (starts.iter().find(|s| **s > t.at).map_or(to.max(t.at as u32 + 1).min(end), |s| *s as u32) - t.at as u32).max(1) as u16 },
        Change::Chords => out = tones.iter().flat_map(|t| chord(song, 1, t.note).into_iter().map(|note| Tone { note, ..*t })).collect(),
        Change::Arp => {
            out.clear();
            for s in &starts {
                let mut held: Vec<Tone> = tones.iter().filter(|t| t.at == *s).copied().collect();
                held.sort_by_key(|t| t.note);
                let long = held.iter().map(|t| t.long as u32).max().unwrap_or(snap);
                for k in 0..(long / snap).max(1) {
                    let t = held[k as usize % held.len()];
                    out.push(Tone { at: (*s as u32 + k * snap).min(end - 1) as u16, long: snap as u16, ..t });
                }
            }
        }
        Change::Strum => {
            out.sort_by_key(|t| (t.at, t.note));
            let mut k = 0;
            for n in 0..out.len() {
                k = if n > 0 && tones.iter().any(|t| t.at == out[n].at && t.note < out[n].note) { k + 1 } else { 0 };
                let late = k.min(out[n].long.saturating_sub(1) / 4) * 4;
                out[n].long -= late;
                out[n].at = (out[n].at as u32 + late as u32).min(end - 1) as u16;
            }
        }
        Change::Twice => {
            let half = (to - from) / 2;
            out = (0..2).flat_map(|q| tones.iter().map(move |t| Tone { at: (from + (t.at as u32 - from) / 2 + q * half) as u16, long: (t.long / 2).max(3), ..*t })).collect();
        }
        Change::Half => out = tones.iter().filter_map(|t| { let at = from + (t.at as u32 - from) * 2; (at < end).then(|| Tone { at: at as u16, long: (t.long as u32 * 2).min(end - at) as u16, ..*t }) }).collect(),
        Change::Backwards => for t in &mut out { t.at = (from + to - (t.at + t.long) as u32).clamp(0, end - 1) as u16 },
        Change::Mirror => for t in &mut out { let n = hi - (t.note - lo); t.note = if drums || song.in_scale(n) { n } else { along(song, n, -1) } },
        Change::Ratchet => out = tones.iter().flat_map(|t| { let l = (t.long / 2).max(3); [Tone { long: l, ..*t }, Tone { at: (t.at as u32 + l as u32).min(end - 1) as u16, long: l, vel: (t.vel as f32 * 0.82).max(1.0) as u8, ..*t }] }).collect(),
        Change::Thin => out = tones.iter().enumerate().filter(|(k, t)| r(*k, 3) > 0.35 || (t.at as u32).is_multiple_of(BAR as u32)).map(|t| *t.1).collect(),
        Change::Shuffle => { let notes: Vec<u8> = tones.iter().map(|t| t.note).collect(); for (k, t) in out.iter_mut().enumerate() { t.note = notes[(r(k, 4) * notes.len() as f32) as usize % notes.len()] } }
        Change::Swell => for t in &mut out { t.vel = (30.0 + 97.0 * (t.at as u32 - from) as f32 / (to - from).max(1) as f32) as u8 },
        Change::Even => for t in &mut out { t.vel = vel },
        Change::Delete => out.clear(),
        Change::Copy | Change::Paste => {}
    }
    out
}

/// One of the curves over the steps of a lane.
fn shape(kind: u8, s: u32, all: u32, seed: i32) -> u8 {
    let t = s as f32 / all.max(2) as f32;
    (FULL as f32 * match kind { 0 => t, 1 => 1.0 - t, 2 => 0.5 - 0.45 * (t * std::f32::consts::TAU * (all as f32 / 16.0)).cos(), 3 => ((s / 4) % 4) as f32 / 3.0, 4 => hash(seed + s as i32, 3), _ => return REST }) as u8
}

// ---- Working at it --------------------------------------------------------------------------

/// What the mouse is doing on the screen.
enum Drag {
    /// New notes: where they began, and which.
    Draw { at: u16, notes: Vec<u8> },
    /// Drums, one after another.
    Paint { note: u8, last: u32 },
    Wipe,
    /// Notes that are there: the rest of the part, how they were, which one was taken and how
    /// far from its start.
    Move { rest: Part, tones: Vec<Tone>, grab: Tone, off: i32, last: (i32, i32) },
    Stretch { rest: Part, tones: Vec<Tone>, grab: Tone, last: i32 },
    Lane,
    Hear(u8),
    /// A box round notes.
    Frame { from: Vec2 },
    /// A real knob: how far round it was, and where the pointer was.
    Knob { index: u16, turn: f32, from: f32 },
    Level(u8),
}

#[derive(Resource, Default)]
pub struct Desk {
    visit: u32,
    id: Option<Id>,
    drag: Option<Drag>,
    back: Vec<Op>,
    clip: Vec<Tone>,
    picked: Vec<(u16, u8)>,
    told: f32,
    /// Since when nothing was done, with somebody waiting.
    idle: f32,
    asked: f32,
    /// When TAP was clicked, and a part of the song.
    taps: Vec<f32>,
    twice: (u8, f32),
    /// Notes being recorded: on which track and pattern, since when.
    held: Vec<(Id, u8, usize, usize, u32, f64, u8)>,
    keys: Vec<(KeyCode, u8)>,
    pub cursor: Option<Vec2>,
}

/// The lower row of letters, a piano from C.
const PIANO: [KeyCode; 12] = [KeyCode::KeyZ, KeyCode::KeyS, KeyCode::KeyX, KeyCode::KeyD, KeyCode::KeyC, KeyCode::KeyV, KeyCode::KeyG, KeyCode::KeyB, KeyCode::KeyH, KeyCode::KeyN, KeyCode::KeyJ, KeyCode::KeyM];

impl Desk {
    fn edit(&mut self, id: Id, edit: Edit, session: &mut Session, sound: &mut Sound) {
        self.act(Op::At { id, say: Say::Song(edit) }, session, sound);
    }

    fn act(&mut self, op: Op, session: &mut Session, sound: &mut Sound) {
        // (A whole stroke is one step to take back: what was before the first of it.)
        if self.drag.is_some() {
            if self.back.is_empty() { self.back = session.studio.undo(&op) }
            session.act(op, sound);
        } else {
            session.act_kept(vec![op], sound);
        }
    }

    fn done(&mut self, id: Id, session: &mut Session, sound: &mut Sound) {
        if let Some(Drag::Hear(note)) = self.drag.take() {
            session.act(Op::Note { id, note, on: false, vel: 0.0 }, sound);
        }
        session.keep(std::mem::take(&mut self.back));
    }
}

/// Gets up from whatever this player sits at.
pub fn leave(me: &mut Me, session: &mut Session, sound: &mut Sound) {
    if let Some(id) = me.desk.take() {
        session.act(Op::At { id, say: Say::Leave(session.me) }, sound);
    }
}

/// Sits down at something people share, if this player may.
pub fn sit(me: &mut Me, id: Id, session: &mut Session, sound: &mut Sound) {
    if !session.may(1) {
        return session.notes.push("THE HOST ALLOWS LISTENING ONLY".into());
    }
    session.act(Op::At { id, say: Say::Sit(session.me) }, sound);
    me.desk = Some(id);
    me.free = false;
    sound.fx(Fx::Put, None, 0.3);
}

fn song_of(session: &Session, id: Id) -> Option<(Song, View)> {
    session.studio.things.get(&id)?.shared.as_ref()?.song().map(|(s, v)| (s.clone(), v))
}

/// A part with some of its notes changed.
fn with(rest: &Part, tones: &[Tone]) -> Part {
    let mut part = rest.clone();
    part.notes.retain(|n| !tones.iter().any(|t| (t.at, t.note) == (n.at, n.note)));
    for t in tones {
        if !part.notes.iter().any(|n| (n.at, n.note) == (t.at, t.note)) { part.notes.push(*t) }
    }
    part.notes.sort_by_key(|n| (n.at, n.note));
    part
}

#[allow(clippy::too_many_arguments)]
pub fn work(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, wheel: Res<bevy::input::mouse::AccumulatedMouseScroll>, menu: Res<Menu>, mut desk: ResMut<Desk>, mut me: ResMut<Me>, mut session: ResMut<Session>, mut sound: ResMut<Sound>) {
    use KeyCode::*;
    let (desk, me, session, sound) = (&mut *desk, &mut *me, &mut *session, &mut *sound);
    if desk.visit != session.visit {
        // (What was copied may be pasted in the next studio.)
        *desk = Desk { visit: session.visit, clip: std::mem::take(&mut desk.clip), ..default() };
    }
    let heard = std::mem::take(&mut session.heard);
    let Some(id) = me.desk.filter(|id| song_of(session, *id).is_some()) else {
        if let Some(old) = desk.id.take() {
            desk.done(old, session, sound);
            for (_, note) in std::mem::take(&mut desk.keys) {
                session.act(Op::Note { id: old, note, on: false, vel: 0.0 }, sound);
            }
            desk.held.clear();
            desk.picked.clear();
        }
        return;
    };
    desk.id = Some(id);
    let info = Info::of(session, id, Some(desk));
    // (Plugged into a clock, its buttons are that clock's.)
    let starter = session.studio.starter(id).unwrap_or(id);
    let Some((song, view)) = song_of(session, id) else { return };
    let beat = session.time(id).beat;
    if info.mine {
        record(desk, id, &heard, &song, &view, &info, beat, session, sound);
    }
    if menu.busy() {
        desk.done(id, session, sound);
        return;
    }
    let tap = |k: KeyCode| keys.just_pressed(k);
    let ctrl = keys.any_pressed([ControlLeft, ControlRight, SuperLeft]);
    let shift = keys.any_pressed([ShiftLeft, ShiftRight]);

    // Everybody who sits here can play along.
    let kit = kit(&info, view.track);
    let base = if kit { 0 } else { (view.low / 12 + 1) * 12 };
    let mut up = Vec::new();
    desk.keys.retain(|k| keys.pressed(k.0) || { up.push(k.1); false });
    for note in up {
        session.act(Op::Note { id, note, on: false, vel: 0.0 }, sound);
    }
    if !ctrl {
        for (n, k) in PIANO.iter().enumerate().filter(|k| tap(*k.1)) {
            let note = (base + n as u8).min(127);
            desk.keys.push((*k, note));
            session.act(Op::Note { id, note, on: true, vel: if shift { 1.0 } else { 0.78 } }, sound);
        }
    }

    desk.asked -= time.delta_secs();
    let under = desk.cursor.and_then(|p| hit(&song, &view, &info, p));
    if !info.mine {
        desk.done(id, session, sound);
        if tap(KeyF) || mouse.just_pressed(MouseButton::Left) && under == Some(Hit::Pass) {
            if session.me == 0 {
                // (It is the host's room: they need not wait for somebody who went to make tea.)
                session.act(Op::At { id, say: Say::Pass }, sound);
            } else if desk.asked <= 0.0 {
                desk.asked = 6.0;
                session.say("CAN I HAVE THE MOUSE?");
            }
        }
        return;
    }

    // Somebody waits and nothing happens: their turn.
    let busy = keys.get_pressed().next().is_some() || mouse.get_pressed().next().is_some() || !desk.held.is_empty();
    desk.idle = if busy || info.names.len() < 2 { 0.0 } else { desk.idle + time.delta_secs() };
    if desk.idle > 90.0 {
        desk.idle = 0.0;
        session.notes.push("SOMEBODY WAITS: THE MOUSE IS THEIRS NOW".into());
        session.act(Op::At { id, say: Say::Pass }, sound);
        return;
    }

    let clock = time.elapsed_secs();
    let now = if info.playing { bar_of(beat) } else { 0 };
    let mut next = view;
    let (down, right) = (mouse.just_pressed(MouseButton::Left), mouse.pressed(MouseButton::Right));
    // Keys for what is done all the time.
    let mut act: Option<Hit> = None;
    if ctrl {
        for (k, h) in [(KeyC, Hit::Change(Change::Copy)), (KeyV, Hit::Change(Change::Paste)), (KeyD, Hit::Clone), (KeyY, Hit::Undo(true)), (KeyZ, Hit::Undo(shift))] {
            if tap(k) { act = Some(h) }
        }
    } else {
        for (n, k) in [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8].into_iter().enumerate() {
            if tap(k) { act = Some(Hit::Track(n as u8)) }
        }
        for (k, h) in [(Space, Hit::Play), (KeyR, Hit::Rec), (KeyF, Hit::Pass), (Comma, Hit::Octave(-1)), (Period, Hit::Octave(1)), (PageUp, Hit::Track((view.track + 7) % 8)), (PageDown, Hit::Track((view.track + 1) % 8)), (BracketLeft, Hit::Pattern((view.pattern + 15) % 16)), (BracketRight, Hit::Pattern((view.pattern + 1) % 16)), (KeyT, Hit::Next), (KeyQ, Hit::Change(Change::Quantize)), (Delete, Hit::Change(Change::Delete)), (F2, Hit::Tab(0)), (F3, Hit::Tab(1)), (F4, Hit::Tab(2)), (KeyW, Hit::Tool((view.tool + 1) % 3))] {
            if tap(k) { act = Some(h) }
        }
        // (An empty hand deletes nothing.)
        if act == Some(Hit::Change(Change::Delete)) && desk.picked.is_empty() { act = None }
    }
    if wheel.delta.y != 0.0 && act.is_none() {
        let d = wheel.delta.y.signum() as i8;
        act = match under {
            Some(Hit::Bpm(_)) => Some(Hit::Bpm(d)),
            Some(Hit::Swing(_)) => Some(Hit::Swing(d)),
            Some(Hit::Key(_)) => Some(Hit::Key(d)),
            Some(Hit::Scale(_)) => Some(Hit::Scale(d)),
            Some(Hit::Snap(_)) => Some(Hit::Snap(-d)),
            Some(Hit::Chord(_)) => Some(Hit::Chord(-d)),
            Some(Hit::Fx(t, k, _)) => Some(Hit::Fx(t, k, d)),
            Some(Hit::Level(t, _)) => Some(Hit::Level(t, (song.tracks[t as usize].level as i32 + d as i32 * 5).clamp(0, 200) as u8)),
            Some(Hit::Knob(k)) => {
                let turn = info.knobs.iter().find(|n| n.0 == k).map_or(0.0, |n| n.2);
                turn_knob(desk, id, view.track as usize, k, turn + d as f32 * 0.03, session, sound);
                None
            }
            _ if ctrl => Some(Hit::Zoom(-d)),
            _ if shift => Some(Hit::Page(-d)),
            _ => {
                next.low = (next.low as i32 + d as i32 * 2).clamp(0, 104) as u8;
                None
            }
        };
        if let Some(Hit::Level(t, k)) = act {
            desk.edit(id, Edit::Track { track: t, to: Track { level: k, ..song.tracks[t as usize].clone() } }, session, sound);
            act = None;
        }
    }
    if down && desk.drag.is_none() && act.is_none() {
        act.clone_from(&under);
    }
    let (p, t) = (view.pattern, view.track);
    let part = song.patterns[p as usize].parts[t as usize].clone();
    let end = steps(&song.patterns[p as usize]) * TICKS;
    let snap = if shift { 1 } else { SNAPS[view.snap as usize].1 };
    let found = |tick: u32, note: u8| part.notes.iter().rev().find(|n| n.note == note && (n.at as u32..(n.at + n.long) as u32).contains(&tick)).copied();
    desk.picked.retain(|q| part.notes.iter().any(|n| (n.at, n.note) == *q));

    if ctrl && tap(KeyA) {
        desk.picked = part.notes.iter().map(|n| (n.at, n.note)).collect();
    }
    // Wiping: the right button, or the rubber.
    let rubber = view.tool == 2 && view.tab == 0 && mouse.pressed(MouseButton::Left) && matches!(under, Some(Hit::Note(..) | Hit::Lane(..)));
    if (right || rubber) && !matches!(desk.drag, Some(Drag::Draw { .. } | Drag::Move { .. } | Drag::Lane | Drag::Knob { .. })) {
        if desk.drag.is_none() {
            desk.drag = Some(Drag::Wipe);
        }
        match under {
            Some(Hit::Note(tick, note)) if let Some(n) = found(tick, note) => {
                desk.edit(id, Edit::Cut { pattern: p, track: t, notes: vec![(n.at, n.note)] }, session, sound);
                sound.fx(Fx::Tick, None, 0.2);
            }
            Some(Hit::Lane(step, _)) if view.lane > 0 => desk.edit(id, Edit::Step { pattern: p, track: t, lane: view.lane - 1, step: step as u8, value: REST }, session, sound),
            _ => {}
        }
        return;
    }
    if !mouse.pressed(MouseButton::Left) && desk.drag.is_some() {
        if let (Some(Drag::Frame { from }), Some(to)) = (&desk.drag, desk.cursor) {
            let r = Rect::from_corners(*from, to);
            let (wide, first, _) = page(&song, &view);
            let rows = rows(&song, &info, &view);
            let high = GRID.height() / rows.len() as f32;
            let inside = |n: &Tone| rows.iter().position(|q| *q == n.note).is_some_and(|q| {
                let y = GRID.max.y - (q as f32 + 0.5) * high;
                let x = |t: f32| GRID.min.x + (t - first as f32) * wide;
                y + high * 0.4 > r.min.y && y - high * 0.4 < r.max.y && x((n.at + n.long) as f32) > r.min.x && x(n.at as f32) < r.max.x
            });
            if !shift { desk.picked.clear() }
            let more: Vec<(u16, u8)> = part.notes.iter().filter(|n| inside(n)).map(|n| (n.at, n.note)).filter(|n| !desk.picked.contains(n)).collect();
            desk.picked.extend(more);
        }
        desk.done(id, session, sound);
    }
    // On with what was begun. (It stays begun, so that all of it is one step to take back.)
    if let Some(mut drag) = desk.drag.take() {
        let mut to: Option<Part> = None;
        let mut say: Option<Edit> = None;
        let mut picked: Option<Vec<(u16, u8)>> = None;
        match (&mut drag, &under) {
            (Drag::Draw { at, notes }, Some(Hit::Note(tick, _))) => {
                let grid = snap.max(3);
                let stop = tick / grid * grid + grid;
                let was = part.notes.iter().find(|n| n.at == *at && notes.contains(&n.note)).map_or(0, |n| n.long as u32);
                // (It grows as soon as the pointer is past its end, and shrinks again.)
                let long = stop.saturating_sub(*at as u32).min(end - *at as u32);
                if long > 0 && long != was && (long > was || long >= grid && was > view.long as u32) {
                    say = Some(Edit::Add { pattern: p, track: t, notes: part.notes.iter().filter(|n| n.at == *at && notes.contains(&n.note)).map(|n| Tone { long: long as u16, ..*n }).collect() });
                    next.long = long as u16;
                }
            }
            (Drag::Paint { note, last }, Some(Hit::Note(tick, _))) => {
                let grid = snap.max(6);
                if tick / grid != *last {
                    *last = tick / grid;
                    if found(*last * grid, *note).is_none() {
                        say = Some(Edit::Add { pattern: p, track: t, notes: vec![Tone { at: (*last * grid) as u16, long: grid.min(TICKS) as u16, note: *note, vel: view.vel }] });
                        sound.fx(Fx::Tick, None, 0.15);
                    }
                }
            }
            (Drag::Move { rest, tones, grab, off, last }, Some(Hit::Note(tick, note))) => {
                let grid = snap as i32;
                let at = ((*tick as i32 - *off + grid / 2).div_euclid(grid)) * grid;
                let (first, final_) = (tones.iter().map(|n| n.at as i32).min().unwrap_or(0), tones.iter().map(|n| n.at as i32).max().unwrap_or(0));
                let (lo, hi) = (tones.iter().map(|n| n.note as i32).min().unwrap_or(0), tones.iter().map(|n| n.note as i32).max().unwrap_or(0));
                let d = ((at - grab.at as i32).clamp(-first, end as i32 - 1 - final_), (*note as i32 - grab.note as i32).clamp(-lo, 127 - hi));
                if d != *last {
                    if d.1 != last.1 && !info.playing { blip(id, (grab.note as i32 + d.1) as u8, session, sound) }
                    *last = d;
                    let new: Vec<Tone> = tones.iter().map(|n| Tone { at: (n.at as i32 + d.0) as u16, note: (n.note as i32 + d.1) as u8, ..*n }).collect();
                    to = Some(with(rest, &new));
                    if !desk.picked.is_empty() { picked = Some(new.iter().map(|n| (n.at, n.note)).collect()) }
                }
            }
            (Drag::Stretch { rest, tones, grab, last }, Some(Hit::Note(tick, _))) => {
                let grid = snap as i32;
                let d = (*tick as i32 / grid + 1) * grid - (grab.at + grab.long) as i32;
                if d != *last {
                    *last = d;
                    let new: Vec<Tone> = tones.iter().map(|n| Tone { long: (n.long as i32 + d).clamp(3, end as i32) as u16, ..*n }).collect();
                    next.long = new.iter().find(|n| (n.at, n.note) == (grab.at, grab.note)).map_or(next.long, |n| n.long);
                    to = Some(with(rest, &new));
                }
            }
            (Drag::Hear(old), Some(Hit::Hear(n))) if n != old => {
                session.act(Op::Note { id, note: *old, on: false, vel: 0.0 }, sound);
                session.act(Op::Note { id, note: *n, on: true, vel: 0.8 }, sound);
                *old = *n;
            }
            (Drag::Level(n), _) => {
                let level = desk.cursor.map_or(0.0, |c| (FADER.1 - c.y) / (FADER.1 - FADER.0) * 200.0).clamp(0.0, 200.0);
                // (It stays at 100 a little longer.)
                let level = if (level - 100.0).abs() < 5.0 { 100 } else { level as u8 };
                if desk.cursor.is_some() && song.tracks[*n as usize].level != level {
                    say = Some(Edit::Track { track: *n, to: Track { level, ..song.tracks[*n as usize].clone() } });
                }
            }
            _ => {}
        }
        let lane = matches!(drag, Drag::Lane);
        let knob = if let Drag::Knob { index, turn, from } = &drag { desk.cursor.map(|c| (*index, turn + (from - c.y) / if shift { 700.0 } else { 160.0 })) } else { None };
        desk.drag = Some(drag);
        if let Some(q) = picked { desk.picked = q }
        if let Some(part) = to { say = Some(Edit::Part { pattern: p, track: t, part }) }
        if let Some(e) = say { desk.edit(id, e, session, sound) }
        if let (true, Some(Hit::Lane(step, value))) = (lane, &under) {
            draw_lane(desk, id, &part, &view, *step, *value, session, sound);
        }
        if let Some((k, turn)) = knob { turn_knob(desk, id, t as usize, k, turn, session, sound) }
    }

    let mut rows = song.rows.clone();
    let row = (view.row as usize).min(rows.len().saturating_sub(1));
    let set = |f: &dyn std::ops::Fn(&mut Song)| { let mut s = song.clone(); f(&mut s); Edit::Set { again: s.again, swing: s.swing, key: s.key, scale: s.scale } };
    if act.is_some() && !matches!(act, Some(Hit::Note(..) | Hit::Hear(_) | Hit::Lane(..) | Hit::Knob(_) | Hit::Level(..))) {
        sound.fx(Fx::Click, None, 0.25);
    }
    let bars = song.patterns[p as usize].bars;
    let track = |n: u8, f: &dyn std::ops::Fn(&mut Track)| { let mut to = song.tracks[n as usize].clone(); f(&mut to); Edit::Track { track: n, to } };
    // (A pattern that is over at this bar.)
    let over = if info.playing { song.at(tick_of(beat)).map_or(now + 1, |a| a.end) } else { 0 };
    match act {
        None => {}
        Some(Hit::Play) => {
            session.act(Op::Run { id: starter, playing: !info.playing, bpm: info.bpm }, sound);
        }
        Some(Hit::Home) => {
            // (Stopping and starting is what brings everything back to the first beat.)
            if info.playing {
                session.act(Op::Run { id: starter, playing: false, bpm: info.bpm }, sound);
                session.act(Op::Run { id: starter, playing: true, bpm: info.bpm }, sound);
            }
            next.page = 0;
        }
        Some(Hit::Rec) => {
            next.rec = !view.rec;
            if next.rec && !info.playing {
                session.act(Op::Run { id: starter, playing: true, bpm: info.bpm }, sound);
            }
        }
        Some(Hit::Bpm(d)) => {
            session.act(Op::Run { id: starter, playing: info.playing, bpm: (info.bpm + d as f32 * if shift { 10.0 } else { 1.0 }).clamp(30.0, 300.0) }, sound);
        }
        Some(Hit::Tap) => {
            desk.taps.retain(|q| clock - q < 6.0);
            if desk.taps.last().is_some_and(|q| clock - q > 2.0) { desk.taps.clear() }
            desk.taps.push(clock);
            let n = desk.taps.len();
            if n > 2 {
                let bpm = 60.0 * (n - 1) as f32 / (desk.taps[n - 1] - desk.taps[0]).max(0.1);
                session.act(Op::Run { id: starter, playing: info.playing, bpm: bpm.round().clamp(30.0, 300.0) }, sound);
            }
        }
        Some(Hit::Mode) => {
            let to = !whole(&song);
            if to && song.rows.is_empty() {
                session.notes.push("NO SONG YET: ADD A PATTERN TO IT FIRST".into());
            } else {
                desk.edit(id, Edit::Cue { song: to, from: if to { 0 } else { p as u16 }, bar: over, now }, session, sound);
            }
        }
        Some(Hit::Swing(d)) => desk.edit(id, set(&|s| s.swing = (s.swing as i32 + d as i32 * 5).clamp(0, 100) as u8), session, sound),
        Some(Hit::Key(d)) => desk.edit(id, set(&|s| s.key = (s.key as i32 + d as i32).rem_euclid(12) as u8), session, sound),
        Some(Hit::Scale(d)) => desk.edit(id, set(&|s| s.scale = (s.scale as i32 + d as i32).rem_euclid(SCALES.len() as i32) as u8), session, sound),
        Some(Hit::Undo(again)) => {
            session.step_back(again, sound);
            return;
        }
        Some(Hit::Pass) => {
            if info.names.len() > 1 {
                session.act(Op::At { id, say: Say::Pass }, sound);
                return;
            }
            session.notes.push("NOBODY ELSE SITS HERE".into());
        }
        Some(Hit::Tab(n)) => next.tab = n,
        Some(Hit::Tool(n)) => next.tool = n,
        Some(Hit::Snap(d)) => next.snap = (view.snap as i32 + d as i32).rem_euclid(SNAPS.len() as i32) as u8,
        Some(Hit::Chord(d)) => next.chord = (view.chord as i32 + d as i32).rem_euclid(CHORDS.len() as i32) as u8,
        Some(Hit::Zoom(d)) => {
            // (More than there is to see is all of it; after that, one bar again.)
            let most = bars.next_power_of_two();
            let seen = view.zoom.min(most);
            next.zoom = if d > 0 { if seen >= most { 1 } else { seen * 2 } } else { (seen / 2).max(1) };
            next.page = (view.page as u32 * view.zoom as u32 / next.zoom as u32) as u8;
        }
        Some(Hit::Page(d)) => {
            let all = bars.div_ceil(view.zoom.min(bars)) as i32;
            next.page = (view.page as i32 + d as i32).rem_euclid(all) as u8;
        }
        Some(Hit::Ghosts) => next.ghosts = !view.ghosts,
        Some(Hit::Fold) => next.fold = !view.fold,
        Some(Hit::Track(n)) => {
            if n != view.track {
                (next.track, next.lane, next.panel) = (n, 0, 0);
                desk.picked.clear();
                // What is played by hand goes where the eyes are.
                let hands = modules::all().iter().find(|d| d.key == "computer").and_then(|d| d.counts().params.iter().position(|p| p.name == "HANDS PLAY"));
                if let Some(index) = hands {
                    session.act(Op::Param { id, index: index as u16, value: n as f32 }, sound);
                }
                // To where its notes are.
                let notes = &song.patterns[p as usize].parts[n as usize].notes;
                if let (Some(lo), Some(hi)) = (notes.iter().map(|n| n.note).min(), notes.iter().map(|n| n.note).max())
                    && (lo < next.low || hi as usize >= next.low as usize + NOTES)
                {
                    next.low = ((lo as i32 + hi as i32) / 2 - NOTES as i32 / 2).clamp(0, 104) as u8;
                }
            }
        }
        Some(Hit::Mute(n)) => desk.edit(id, track(n, &|t| t.mute = !t.mute), session, sound),
        Some(Hit::Solo(n)) => desk.edit(id, track(n, &|t| t.solo = !t.solo), session, sound),
        Some(Hit::Level(n, _)) => desk.drag = Some(Drag::Level(n)),
        Some(Hit::Fx(n, k, d)) => {
            let d = d as i32;
            let by = |v: i32, step: i32, lo: i32, hi: i32| (v + d * step).clamp(lo, hi);
            desk.edit(id, track(n, &|t| match k {
                0 => t.shift = by(t.shift as i32, if shift { 12 } else { 1 }, -36, 36) as i8,
                1 => t.gate = by(t.gate as i32, 10, 10, 250) as u8,
                2 => t.late = by(t.late as i32, 1, -12, 12) as i8,
                3 => t.loose = by(t.loose as i32, 10, 0, 100) as u8,
                4 => t.chance = by(t.chance as i32, 10, 0, 100) as u8,
                5 => t.echo = by(t.echo as i32, 1, 0, 6) as u8,
                6 => t.gap = by(t.gap as i32, 1, 1, 16) as u8,
                7 => t.arp = (t.arp as i32 + d).rem_euclid(oz_rack::score::ARPS.len() as i32) as u8,
                8 => t.rate = (t.rate as i32 + d).rem_euclid(oz_rack::score::RATES.len() as i32) as u8,
                _ => t.span = by(t.span as i32, 1, 1, 4) as u8,
            }), session, sound);
        }
        Some(Hit::Note(tick, note)) => match found(tick, note) {
            Some(n) => {
                let key = (n.at, n.note);
                if view.tool == 1 && shift {
                    if let Some(q) = desk.picked.iter().position(|q| *q == key) { desk.picked.remove(q); } else { desk.picked.push(key) }
                } else if kit && view.tool == 0 && desk.picked.is_empty() {
                    desk.drag = Some(Drag::Wipe);
                    desk.edit(id, Edit::Cut { pattern: p, track: t, notes: vec![key] }, session, sound);
                } else {
                    if !desk.picked.contains(&key) {
                        desk.picked.clear();
                        if view.tool == 1 { desk.picked.push(key) }
                    }
                    let taken = |o: &Tone| (o.at, o.note) == key || desk.picked.contains(&(o.at, o.note));
                    let tones: Vec<Tone> = part.notes.iter().filter(|o| taken(o)).copied().collect();
                    let mut rest = part.clone();
                    rest.notes.retain(|o| !taken(o));
                    let (wide, ..) = page(&song, &view);
                    let near = ((n.at + n.long) as f32 - tick as f32) * wide;
                    (next.long, next.vel) = (n.long, n.vel);
                    if !info.playing { blip(id, note, session, sound) }
                    desk.drag = Some(if near < 8.0 && n.long as f32 * wide > 14.0 { Drag::Stretch { rest, tones, grab: n, last: 0 } } else { Drag::Move { rest, tones, grab: n, off: tick as i32 - n.at as i32, last: (0, 0) } });
                }
            }
            None if view.tool == 1 => desk.drag = desk.cursor.map(|from| Drag::Frame { from }),
            None => {
                desk.picked.clear();
                let grid = snap.max(if kit { 6 } else { 1 });
                let at = (tick / grid * grid) as u16;
                let long = if kit { grid.min(TICKS) } else { (view.long as u32).min(end - at as u32) } as u16;
                let notes = if kit { vec![note] } else { chord(&song, view.chord, note) };
                desk.drag = Some(if kit { Drag::Paint { note, last: tick / grid } } else { Drag::Draw { at, notes: notes.clone() } });
                desk.edit(id, Edit::Add { pattern: p, track: t, notes: notes.iter().map(|note| Tone { at, long, note: *note, vel: view.vel }).collect() }, session, sound);
                if !info.playing {
                    for note in notes { blip(id, note, session, sound) }
                }
            }
        },
        Some(Hit::Hear(note)) => {
            session.act(Op::Note { id, note, on: true, vel: 0.8 }, sound);
            desk.drag = Some(Drag::Hear(note));
        }
        Some(Hit::Lane(step, value)) => {
            desk.drag = Some(Drag::Lane);
            draw_lane(desk, id, &part, &view, step, value, session, sound);
        }
        Some(Hit::LaneOf(n)) => next.lane = n,
        Some(Hit::Drop) => {
            if let Some(l) = view.lane.checked_sub(1).and_then(|l| part.lanes.get(l as usize)) {
                desk.edit(id, Edit::Knob { pattern: p, track: t, knob: l.knob.clone(), on: false }, session, sound);
            }
            next.lane = 0;
        }
        Some(Hit::Shape(k)) => {
            let (all, seed) = (steps(&song.patterns[p as usize]), oz_net::random_u64() as i32);
            let mut new = part.clone();
            if let Some(l) = view.lane.checked_sub(1).and_then(|l| new.lanes.get_mut(l as usize)) {
                for s in 0..all { if let Some(v) = l.steps.get_mut(s as usize) { *v = shape(k, s, all, seed) } }
            } else {
                for n in &mut new.notes { let v = shape(k, n.at as u32 / TICKS, all, seed); n.vel = if v == REST { view.vel } else { (20 + v as u32 * 107 / FULL as u32) as u8 } }
            }
            desk.edit(id, Edit::Part { pattern: p, track: t, part: new }, session, sound);
        }
        Some(Hit::Change(what)) => {
            let taken = |o: &Tone| desk.picked.is_empty() || desk.picked.contains(&(o.at, o.note));
            let tones: Vec<Tone> = part.notes.iter().filter(|o| taken(o)).copied().collect();
            let mut rest = part.clone();
            rest.notes.retain(|o| !taken(o));
            match what {
                Change::Copy if tones.is_empty() => session.notes.push("THERE ARE NO NOTES TO COPY".into()),
                Change::Copy => {
                    session.notes.push(format!("{} NOTES COPIED", tones.len()));
                    desk.clip = tones;
                }
                Change::Paste if desk.clip.is_empty() => session.notes.push("NOTHING COPIED YET".into()),
                Change::Paste => {
                    // To where the pointer is; else to where they came from.
                    let first = desk.clip.iter().map(|n| n.at).min().unwrap_or(0) as i32;
                    let grid = SNAPS[view.snap as usize].1;
                    let to = if let Some(Hit::Note(tick, _)) = under { (tick / grid * grid) as i32 } else { first };
                    let new: Vec<Tone> = desk.clip.iter().map(|n| (n, n.at as i32 - first + to)).filter(|n| n.1 < end as i32).map(|(n, at)| Tone { at: at as u16, ..*n }).collect();
                    desk.edit(id, Edit::Part { pattern: p, track: t, part: with(&part, &new) }, session, sound);
                    desk.picked = new.iter().map(|n| (n.at, n.note)).collect();
                }
                _ if tones.is_empty() => session.notes.push("THERE ARE NO NOTES HERE YET".into()),
                _ => {
                    let new = change(&song, &tones, what, SNAPS[view.snap as usize].1.max(3), end, kit, view.vel, oz_net::random_u64() as i32);
                    let some = !desk.picked.is_empty();
                    desk.edit(id, Edit::Part { pattern: p, track: t, part: with(&rest, &new) }, session, sound);
                    if some { desk.picked = new.iter().map(|n| (n.at, n.note)).collect() }
                }
            }
        }
        Some(Hit::Make) => {
            let seed = oz_net::random_u64() as i32;
            let made = make_up(&song, seed, info.tracks[t as usize].1.as_ref().map(|k| k.len()), steps(&song.patterns[p as usize]), view.low);
            desk.edit(id, Edit::Part { pattern: p, track: t, part: Part { notes: made, lanes: part.lanes.clone() } }, session, sound);
        }
        Some(Hit::Knob(index)) => {
            if let (Some(k), Some(c)) = (info.knobs.iter().find(|k| k.0 == index), desk.cursor) {
                desk.drag = Some(Drag::Knob { index, turn: k.2, from: c.y });
            }
        }
        Some(Hit::Auto(n)) => {
            let knob = if n == VOLTS_AT { MOVE.to_string() } else { info.knobs.iter().find(|k| k.0 == n).map_or(String::new(), |k| k.1.clone()) };
            next.tab = 0;
            match part.lanes.iter().position(|l| l.knob == knob) {
                Some(l) => next.lane = l as u8 + 1,
                None if part.lanes.len() >= MOST_LANES => session.notes.push("FOUR KNOBS A TRACK, NO MORE: LET GO OF ONE FIRST".into()),
                None => {
                    desk.edit(id, Edit::Knob { pattern: p, track: t, knob, on: true }, session, sound);
                    next.lane = part.lanes.len() as u8 + 1;
                }
            }
        }
        Some(Hit::Panel(d)) => next.panel = (view.panel as i32 + d as i32).rem_euclid(info.knobs.len().div_ceil(KNOBS).max(1) as i32) as u8,
        Some(Hit::Pattern(n)) => {
            (next.pattern, next.page, next.lane) = (n, 0, 0);
            desk.picked.clear();
            // One pattern after another plays the one that is looked at, once this one is over.
            if !whole(&song) {
                desk.edit(id, Edit::Cue { song: false, from: n as u16, bar: over, now }, session, sound);
            }
        }
        Some(Hit::Bars(d)) => {
            let to = if d > 0 { [1, 2, 3, 4, 6, 8].into_iter().find(|b| *b > bars).unwrap_or(8) } else { [8, 6, 4, 3, 2, 1].into_iter().find(|b| *b < bars).unwrap_or(1) };
            desk.edit(id, Edit::Bars { pattern: p, bars: to }, session, sound);
        }
        Some(Hit::Double) => {
            let was = &song.patterns[p as usize];
            if was.bars * 2 > oz_rack::score::MOST_BARS {
                session.notes.push("EIGHT BARS ARE THE MOST".into());
            } else {
                desk.edit(id, Edit::Pattern { to: p, pattern: Box::new(double(was)) }, session, sound);
            }
        }
        Some(Hit::Clone) => match song.patterns.iter().position(|p| p.parts.iter().all(Part::is_empty)) {
            Some(to) => {
                desk.edit(id, Edit::Pattern { to: to as u8, pattern: Box::new(song.patterns[p as usize].clone()) }, session, sound);
                session.notes.push(format!("{} IS NOW IN {} TOO", letter(p), letter(to as u8)));
                next.pattern = to as u8;
            }
            None => session.notes.push("ALL SIXTEEN ARE FULL".into()),
        },
        Some(Hit::Clear) => desk.edit(id, Edit::Pattern { to: p, pattern: Box::new(Pattern { bars, ..Pattern::default() }) }, session, sound),
        Some(Hit::Octave(d)) => next.low = (view.low as i32 + d as i32 * 12).clamp(0, 104) as u8,
        Some(Hit::Clip(n, t)) => {
            if let Some(r) = rows.get_mut(n as usize) {
                r.mutes ^= 1 << t;
                (next.row, next.pattern) = (n, r.pattern);
                desk.edit(id, Edit::Rows(rows), session, sound);
            }
        }
        Some(Hit::Row(n)) => {
            next.row = n;
            if let Some(r) = song.rows.get(n as usize) {
                (next.pattern, next.page, next.lane) = (r.pattern, 0, 0);
                desk.picked.clear();
            }
            if desk.twice.0 == n && clock - desk.twice.1 < 0.4 { next.tab = 0 }
            desk.twice = (n, clock);
        }
        Some(Hit::AddRow) => {
            let at = if rows.is_empty() { 0 } else { row + 1 };
            if rows.len() < oz_rack::score::MOST_ROWS {
                rows.insert(at, Row { pattern: p, times: 1, mutes: 0 });
                next.row = at as u8;
                desk.edit(id, Edit::Rows(rows), session, sound);
            }
        }
        Some(Hit::CutRow) => {
            if row < rows.len() {
                rows.remove(row);
                next.row = row.min(rows.len().saturating_sub(1)) as u8;
                desk.edit(id, Edit::Rows(rows), session, sound);
            }
        }
        Some(Hit::Times(d)) => {
            if let Some(r) = rows.get_mut(row) {
                r.times = (r.times as i32 + d as i32).clamp(0, 32) as u8;
                if r.times == 0 {
                    session.notes.push("HOLD: IT GOES ON UNTIL SOMEBODY PRESSES GO ON".into());
                }
                desk.edit(id, Edit::Rows(rows), session, sound);
            }
        }
        Some(Hit::Shift(d)) => {
            let to = row as i32 + d as i32;
            if to >= 0 && (to as usize) < rows.len() {
                rows.swap(row, to as usize);
                next.row = to as u8;
                desk.edit(id, Edit::Rows(rows), session, sound);
            }
        }
        Some(Hit::From) => {
            desk.edit(id, Edit::Cue { song: true, from: row as u16, bar: over, now }, session, sound);
            if !info.playing {
                session.act(Op::Run { id: starter, playing: true, bpm: info.bpm }, sound);
            }
        }
        Some(Hit::Next) => {
            let to = match song.at(tick_of(beat)).filter(|_| info.playing).and_then(|a| a.row) { Some(r) => (r + 1) % rows.len().max(1), None => row };
            if !rows.is_empty() {
                desk.edit(id, Edit::Cue { song: true, from: to as u16, bar: over, now }, session, sound);
            }
        }
        Some(Hit::Loop) => desk.edit(id, set(&|s| s.again = !s.again), session, sound),
    }

    // Where this player's pointer is, for the others: now and then.
    if let Some(c) = desk.cursor {
        next.mouse = [(c.x / WIDE * 1000.0) as u16, (c.y / HIGH * 1000.0) as u16];
    }
    desk.told -= time.delta_secs();
    if next != view && (desk.told <= 0.0 || View { mouse: view.mouse, ..next } != view) {
        desk.told = 0.1;
        session.act(Op::At { id, say: Say::View(next) }, sound);
    }
}

/// A short taste of a note.
fn blip(id: Id, note: u8, session: &mut Session, sound: &mut Sound) {
    session.act(Op::Note { id, note, on: true, vel: 0.78 }, sound);
    session.act(Op::Note { id, note, on: false, vel: 0.0 }, sound);
}

/// Turns a knob on what a track plays.
#[allow(clippy::too_many_arguments)]
fn turn_knob(desk: &mut Desk, id: Id, track: usize, index: u16, turn: f32, session: &mut Session, sound: &mut Sound) {
    let Some(to) = targets(&session.studio, id, track).into_iter().find(|t| t.1) else { return };
    let Some(thing) = session.studio.things.get(&to.0) else { return };
    let Some(p) = find(&thing.key).and_then(|i| i.module()).and_then(|m| crate::reach::counts()[m].params.get(index as usize)) else { return };
    let value = p.value(turn.clamp(0.0, 1.0));
    if thing.params.get(index as usize) != Some(&value) {
        desk.act(Op::Param { id: to.0, index, value }, session, sound);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_lane(desk: &mut Desk, id: Id, part: &Part, v: &View, step: u32, value: u8, session: &mut Session, sound: &mut Sound) {
    let (pattern, track) = (v.pattern, v.track);
    if v.lane > 0 {
        let was = part.lanes.get(v.lane as usize - 1).and_then(|l| l.steps.get(step as usize));
        if was.is_some_and(|w| *w != value) {
            desk.edit(id, Edit::Step { pattern, track, lane: v.lane - 1, step: step as u8, value }, session, sound);
        }
        return;
    }
    let vel = (value as f32 / FULL as f32 * 127.0).clamp(1.0, 127.0) as u8;
    let some = desk.picked.clone();
    let notes: Vec<Tone> = part.notes.iter().filter(|n| n.at as u32 / TICKS == step && n.vel != vel && (some.is_empty() || some.contains(&(n.at, n.note)))).map(|n| Tone { vel, ..*n }).collect();
    if !notes.is_empty() {
        desk.edit(id, Edit::Add { pattern, track, notes }, session, sound);
    }
}

/// What is played while REC is lit is written down, on the nearest step.
#[allow(clippy::too_many_arguments)]
fn record(desk: &mut Desk, id: Id, heard: &[Op], song: &Song, v: &View, info: &Info, beat: f64, session: &mut Session, sound: &mut Sound) {
    if !v.rec || !info.playing {
        desk.held.clear();
        return;
    }
    let tick = tick_of(beat);
    for op in heard {
        let Op::Note { id: on, note, on: down, vel } = *op else { continue };
        // At the computer: its own track. At something it plays: that one's.
        let track = if on == id { Some(v.track as usize) } else { (0..TRACKS).find(|t| targets(&session.studio, id, *t).contains(&(on, true))) };
        let (Some(track), Some(at)) = (track, song.at(tick)) else { continue };
        if down {
            let end = steps(&song.patterns[at.pattern]) * TICKS;
            desk.held.push((on, note, track, at.pattern, (at.tick + TICKS / 2) / TICKS * TICKS % end, beat, (vel * 127.0).clamp(1.0, 127.0) as u8));
        } else if let Some(n) = desk.held.iter().position(|h| (h.0, h.1) == (on, note)) {
            let (_, note, track, pattern, at, since, vel) = desk.held.remove(n);
            let end = steps(&song.patterns[pattern]) * TICKS;
            let long = ((beat - since) * (TICKS * 4) as f64).clamp(TICKS as f64 / 2.0, (end - at) as f64) as u16;
            desk.edit(id, Edit::Add { pattern: pattern as u8, track: track as u8, notes: vec![Tone { at: at as u16, long, note, vel }] }, session, sound);
        }
    }
}

/// The same again after itself.
fn double(was: &Pattern) -> Pattern {
    let mut p = was.clone();
    let half = steps(was);
    p.bars *= 2;
    for part in &mut p.parts {
        let more: Vec<Tone> = part.notes.iter().filter(|n| (n.at as u32) < half * TICKS).map(|n| Tone { at: n.at + (half * TICKS) as u16, ..*n }).collect();
        part.notes.retain(|n| (n.at as u32) < half * TICKS);
        part.notes.extend(more);
        for l in &mut part.lanes {
            l.steps.resize(128, REST);
            l.steps.copy_within(..half as usize, half as usize);
        }
    }
    p
}

/// Something to begin with, in the song's own key: beats for drums, else a line that comes back
/// to where it started.
fn make_up(song: &Song, seed: i32, kit: Option<usize>, long: u32, low: u8) -> Vec<Tone> {
    let r = |a: i32, b: i32| hash(seed.wrapping_add(a * 131), b);
    let mut all = Vec::new();
    let mut put = |step: u32, long: u32, note: u8, vel: f32| all.push(Tone { at: (step * TICKS) as u16, long: (long * TICKS) as u16, note, vel: (vel * 127.0) as u8 });
    match kit {
        Some(n) => {
            let odd = r(1, 1) < 0.4;
            for s in 0..long {
                let (q, k) = (s % 16, s as i32);
                if q % 8 == 0 || !odd && q % 4 == 0 || r(k % 16, 2) < 0.12 { put(s, 1, 0, 0.9) }
                if q % 8 == 4 || r(k % 32, 3) < 0.05 { put(s, 1, 1, if q % 8 == 4 { 0.85 } else { 0.4 }) }
                if n > 2 && (q % 2 == 0 || r(k % 16, 4) < 0.3) { put(s, 1, 2, if q % 4 == 0 { 0.7 } else { 0.45 }) }
                if n > 4 && r(k % 32, 5) < 0.07 { put(s, 1, 3 + (r(k, 6) * (n.min(8) - 3) as f32) as u8, 0.6) }
            }
        }
        None => {
            let scale = SCALES[song.scale as usize].1;
            let base = (low as i32 + 6 - song.key as i32).div_euclid(12) * 12 + song.key as i32;
            let base = if base < low as i32 { base + 12 } else { base };
            let note = |d: i32| (base + scale[d.rem_euclid(scale.len() as i32) as usize] as i32 + d.div_euclid(scale.len() as i32) * 12).clamp(0, 127) as u8;
            // One bar of rhythm, over chords that wander and come home.
            let roots = [0, [3, 4, 5][(r(0, 7) * 2.99) as usize], [2, 5, 3][(r(1, 7) * 2.99) as usize], 4];
            let mut s = 0;
            while s < long {
                let q = (s % 16) as i32;
                let wide = [1, 2, 2, 3, 4][(r(q, 8) * 4.99) as usize].min(long - s);
                if r(q, 9) < 0.82 {
                    let d = roots[(s / 16 % 4) as usize] + [0, 2, 4, 6, 7][(r(q, 10 + (s / 32) as i32) * 4.99) as usize];
                    put(s, wide, note(d % (scale.len() as i32 + 3)), if q % 4 == 0 { 0.85 } else { 0.62 });
                }
                s += wide;
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{shared::What, starts, studio::{Place, Thing}};

    fn room() -> (Session, Sound) {
        let mut s = Session::default();
        let mut sound = Sound::open(0, true);
        let mut start = starts::empty();
        for (id, key, x) in [(1, "computer", -1.0), (2, "glassbox", 1.0), (3, "boomer", 2.0)] {
            assert!(start.apply(&Op::Add { id, thing: Thing::new(key, Place::Room { at: [x, 0.0, 0.0], yaw: 0.0 }) }));
        }
        s.enter(start, 0, &mut sound);
        for (from, to) in [(0u8, 2), (1, 3)] {
            let jack = crate::reach::counts()[find(&s.studio.things[&to].key).unwrap().module().unwrap()].ins.iter().position(|n| *n == "MIDI").unwrap() as u8;
            assert!(s.act(Op::Plug { from: (1, from), to: (to, jack), color: 0 }, &mut sound));
        }
        (s, sound)
    }

    #[test]
    fn it_knows_what_is_plugged_in() {
        let (mut s, mut sound) = room();
        s.act(Op::At { id: 1, say: Say::Sit(0) }, &mut sound);
        let info = Info::of(&s, 1, None);
        assert_eq!((info.tracks[0].0.as_str(), info.tracks[2].0.as_str()), ("GLASS SYNTH", ""));
        assert!(info.tracks[0].1.is_none() && info.tracks[1].1.as_ref().is_some_and(|k| k[0] == "KICK"));
        assert!(info.mine && info.knobs.iter().any(|k| k.1 == "BRIGHT"));
    }

    /// No button lies on another, on any page, and each does what it says it is.
    #[test]
    fn every_button_can_be_hit() {
        let (s, _) = room();
        let mut song = Song { rows: vec![Row { pattern: 0, times: 2, mutes: 0 }; 20], ..Song::default() };
        song.patterns[0].bars = 8;
        song.patterns[0].parts[0].lanes = vec![oz_rack::score::Lane { knob: "BRIGHT".into(), at: 0, steps: vec![100; 128] }; 4];
        let info = Info { names: vec!["A".into(), "B".into()], here: true, mine: true, playing: true, ..Info::of(&s, 1, None) };
        let (mut base, mut c, mut screen) = (Canvas::new(WIDE as usize, HIGH as usize, Vec3::ZERO), Canvas::new(WIDE as usize, HIGH as usize, Vec3::ZERO), Screen::default());
        for v in [View::default(), View { lane: 1, row: 19, ..View::default() }, View { tab: 1, ..View::default() }, View { tab: 1, row: 19, ..View::default() }, View { tab: 2, track: 1, ..View::default() }, View { fold: true, zoom: 8, ..View::default() }] {
            let all = buttons(&song, &v, &info);
            let over = |a: &Hit, b: &Hit| matches!((a, b), (Hit::Track(_), Hit::Mute(_) | Hit::Solo(_)) | (Hit::Knob(_), Hit::Auto(_)));
            for b in all.iter() {
                assert!(b.at.min.x >= 0.0 && b.at.max.x <= WIDE && b.at.max.y <= HIGH, "{:?}", b.hit);
                assert!(PARTS.iter().filter(|p| p.contains(b.at.min + 0.5) && p.contains(b.at.max - 0.5)).count() == 1, "{:?} lies across two parts", b.hit);
                let mid = if matches!(b.hit, Hit::Track(_) | Hit::Knob(_)) { b.at.min + 3.0 } else { b.at.center() };
                let h = hit(&song, &v, &info, mid);
                assert!(h == Some(b.hit.clone()) || matches!((&h, &b.hit), (Some(Hit::Level(a, _)), Hit::Level(b, _)) if a == b), "{h:?} {:?}", b.hit);
                assert!(matches!(b.hit, Hit::Note(..)) || !tip(&b.hit).is_empty());
                for o in all.iter().filter(|o| !std::ptr::eq(*o, b) && !over(&o.hit, &b.hit) && !over(&b.hit, &o.hit)) {
                    assert!(o.at.intersect(b.at).is_empty(), "{:?} lies on {:?}", o.hit, b.hit);
                }
            }
            let dirty = screen.paint(&mut base, &mut c, &song, &v, &info, &Live { beat: 3.3, ..Live::default() });
            assert!(!dirty.is_empty());
            // The same again: only what moves is painted.
            let again = screen.paint(&mut base, &mut c, &song, &v, &info, &Live { beat: 3.4, ..Live::default() });
            assert!(again.iter().map(|d| (d[2] - d[0]) * (d[3] - d[1])).sum::<usize>() < 300_000);
        }
        let v = View::default();
        assert_eq!(hit(&song, &v, &info, GRID.min + 1.0), Some(Hit::Note(0, v.low + 23)));
        assert_eq!(hit(&song, &v, &info, Vec2::new(GRID.min.x + 1.0, GRID.max.y - 1.0)), Some(Hit::Note(0, v.low)));
    }

    /// Whatever is done to notes, they stay inside the pattern and in the song's key.
    #[test]
    fn changed_notes_stay_playable() {
        let song = Song { key: 2, ..Song::default() };
        let tones: Vec<Tone> = (0..8).map(|k| Tone { at: k * 48, long: 48, note: along(&song, 62, k as i32), vel: 90 }).collect();
        for (_, what, _) in CHANGES {
            let new = change(&song, &tones, what, 24, 384, false, 100, 5);
            for n in &new {
                assert!((n.at as u32) < 384 && n.long > 0 && n.vel > 0 && song.in_scale(n.note), "{what:?} {n:?}");
            }
            assert_eq!(new.is_empty(), what == Change::Delete, "{what:?}");
        }
        assert_eq!(change(&song, &tones, Change::Backwards, 24, 384, false, 100, 0)[0].at, 336);
        assert_eq!(chord(&song, 1, 62), [62, 65, 69]);
        let broken = change(&song, &change(&song, &tones[..1], Change::Chords, 24, 384, false, 100, 0), Change::Arp, 24, 384, false, 100, 0);
        assert_eq!(broken.iter().map(|n| (n.at, n.note)).collect::<Vec<_>>(), [(0, 62), (24, 65)]);
    }

    /// Writes the pages as pictures for somebody to look at: `NIGHTPATCH_SHOTS=dir`.
    #[test]
    #[ignore = "makes pictures"]
    fn pictures() {
        let Some(dir) = std::env::var_os("NIGHTPATCH_SHOTS") else { return };
        let mut s = Session::default();
        let mut sound = Sound::open(0, true);
        s.enter(starts::big_room(), 0, &mut sound);
        let id = *s.studio.things.iter().find(|t| t.1.key == "computer").unwrap().0;
        s.act(Op::At { id, say: Say::Sit(0) }, &mut sound);
        s.act(Op::Run { id, playing: true, bpm: 118.0 }, &mut sound);
        let song = song_of(&s, id).unwrap().0;
        for (n, v, cursor) in [(0, View { track: 2, pattern: 1, low: 64, zoom: 2, ..View::default() }, Vec2::new(700.0, 607.0)), (1, View { track: 1, pattern: 1, lane: 1, low: 52, zoom: 4, ..View::default() }, Vec2::new(1090.0, 160.0)), (2, View { pattern: 1, zoom: 2, ..View::default() }, Vec2::new(500.0, 300.0)), (3, View { tab: 1, row: 1, pattern: 1, ..View::default() }, Vec2::new(500.0, 200.0)), (4, View { tab: 2, track: 1, ..View::default() }, Vec2::new(300.0, 560.0))] {
            s.act(Op::At { id, say: Say::View(v) }, &mut sound);
            let info = Info { cursor: Some(cursor), ..Info::of(&s, id, None) };
            let (mut base, mut c) = (Canvas::new(WIDE as usize, HIGH as usize, Vec3::ZERO), Canvas::new(WIDE as usize, HIGH as usize, Vec3::ZERO));
            let live = Live { beat: 16.0 + 5.3, t: 0.1, loud: [0.7, 0.4, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0], moved: vec![] };
            let t = std::time::Instant::now();
            let mut screen = Screen::default();
            screen.paint(&mut base, &mut c, &song, &v, &info, &live);
            let first = t.elapsed();
            screen.paint(&mut base, &mut c, &song, &v, &info, &live);
            println!("page {n}: all of it {first:?}, what moves {:?}", t.elapsed() - first);
            let mut out = format!("P6 {} {} 255\n", c.w, c.h).into_bytes();
            out.extend(c.px.iter().flat_map(|p| p.to_array().map(|k| (k.clamp(0.0, 1.0).sqrt() * 255.0) as u8)));
            std::fs::write(std::path::Path::new(&dir).join(format!("pc{n}.ppm")), out).unwrap();
        }
    }

    #[test]
    fn a_song_is_heard_and_taken_back() {
        let (mut s, mut sound) = room();
        s.act(Op::At { id: 1, say: Say::Sit(0) }, &mut sound);
        let notes = make_up(&Song::default(), 5, None, 16, 48);
        assert!(notes.len() > 3 && notes.iter().all(|n| Song::default().in_scale(n.note)));
        let part = Part { notes, lanes: vec![] };
        let was = s.studio.clone();
        assert!(s.act_kept(vec![Op::At { id: 1, say: Say::Song(Edit::Part { pattern: 0, track: 0, part: part.clone() }) }], &mut sound));
        assert!(s.act_kept(vec![Op::At { id: 1, say: Say::Song(Edit::Pattern { to: 0, pattern: Box::new(double(&s.studio.things[&1].shared.as_ref().unwrap().song().unwrap().0.patterns[0])) }) }], &mut sound));
        let song = s.studio.things[&1].shared.as_ref().unwrap().song().unwrap().0.clone();
        assert_eq!((song.patterns[0].bars, song.patterns[0].parts[0].notes.len()), (2, part.notes.len() * 2));
        s.step_back(false, &mut sound);
        s.step_back(false, &mut sound);
        let song = |s: &Studio| { let What::Song(song, _) = s.things[&1].shared.as_ref().unwrap().what.clone() else { panic!() }; song };
        assert_eq!(song(&s.studio), song(&was));
        // Somebody without the mouse changes nothing.
        assert!(!s.studio.allows(3, &Op::At { id: 1, say: Say::Song(Edit::Track { track: 0, to: Track::default() }) }));
        assert!(!s.studio.allows(3, &Op::At { id: 1, say: Say::Sit(2) }));
    }
}
