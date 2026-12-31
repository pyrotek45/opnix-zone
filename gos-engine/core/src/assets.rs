//! What is made besides nodes, as data: sprites, sounds, songs and tiles; models are in
//! [`crate::model`]. How they are drawn and played is the program's business; how they move and
//! what they measure is here.

pub use crate::model::{Clip, Cue, Ease, Form, Key, Limb, Model, Part, Stroke, across};
use crate::{doc::Prop, doc::Sort, props, value::{Value, color}};
use glam::Vec3;
use oz_core::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What things can be made of, in the order of `oz_core::texture::Surface::ALL`.
pub const SURFACES: &[&str] = &[
    "plain", "brick", "concrete", "corroded", "sheet", "tread", "panel", "grime", "planks", "ground", "plaster", "chipped", "tiles", "fabric", "foliage", "stone", "sandstone",
    "glyphs", "asphalt", "sand", "lino", "grain", "enamel", "soil", "paper", "snowpack", "ice", "basalt", "thatch", "logs",
    "cobble", "marble", "turf", "adobe", "redrock", "bamboo", "crag", "strand", "litter", "scree",
];

fn plain() -> String {
    "plain".into()
}

// ---- Sprites ----------------------------------------------------------------------------------

/// The letters pixels are written with; a dot is nothing.
pub const INKS: &str = "0123456789abcdefghijklmnopqrstuvwxyz";

/// A movement of a sprite: its name, first and last picture, and pictures a second.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reel {
    /// Its name.
    pub name: String,
    /// The first picture.
    pub from: usize,
    /// The last one.
    pub to: usize,
    /// How many a second.
    pub fps: f32,
}

/// Pictures made of pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sprite {
    /// The colors, up to 36.
    pub inks: Vec<Vec3>,
    /// Each picture is rows of [`INKS`], from the top down; all are as large as the first.
    pub frames: Vec<Vec<String>>,
    /// Its movements.
    #[serde(default)]
    pub reels: Vec<Reel>,
}

/// The colors a new sprite has.
pub const USUAL_INKS: [&str; 16] = [
    "#0c0c14", "#3a3a4c", "#8a90a0", "#f4f4f0", "#e0343c", "#ff8a2a", "#ffd23c", "#4cc85a", "#1f7a4a", "#3ac8e8", "#3a62e0", "#7a3ac8", "#ff7ac0", "#8a5230", "#e8b088", "#f8e0b0",
];

impl Default for Sprite {
    fn default() -> Self {
        Self { inks: USUAL_INKS.iter().filter_map(|c| color(c)).collect(), frames: vec![vec![".".repeat(16); 16]], reels: Vec::new() }
    }
}

impl Sprite {
    /// Made safe to use, whoever wrote it: there is at least one picture.
    pub fn sane(mut self) -> Self {
        if self.frames.is_empty() {
            self.frames = Self::default().frames;
        }
        let last = self.frames.len() - 1;
        self.reels.iter_mut().for_each(|r| (r.from, r.to) = (r.from.min(last), r.to.min(last)));
        self
    }
    /// From rows of letters, one picture after another. (For sprites written in Rust.)
    pub fn draw(frames: &[&[&str]]) -> Self {
        Self { frames: frames.iter().map(|f| f.iter().map(|r| r.to_string()).collect()).collect(), ..Self::default() }
    }
    /// With other colors.
    pub fn inks(mut self, inks: &[&str]) -> Self {
        self.inks = inks.iter().filter_map(|c| color(c)).collect();
        self
    }
    /// With a movement.
    pub fn reel(mut self, name: &str, from: usize, to: usize, fps: f32) -> Self {
        self.reels.push(Reel { name: name.into(), from, to, fps });
        self
    }
    /// What stands by itself in its first picture, each as a sprite of its own with the place of
    /// its upper left pixel: a head, an arm, a leg drawn beside one another are three pieces.
    /// From the top down. All pictures are cut in the same places.
    pub fn pieces(&self) -> Vec<(Sprite, (usize, usize))> {
        /// Crumbs of fewer pixels are left out.
        const CRUMB: usize = 3;
        let (w, h) = self.size();
        let mut seen = vec![false; w * h];
        let mut out = Vec::new();
        for start in 0..w * h {
            let mut todo = vec![start];
            let mut mine = Vec::new();
            while let Some(i) = todo.pop() {
                let (x, y) = (i % w, i / w);
                if seen[i] || self.ink(0, x, y).is_none() {
                    continue;
                }
                seen[i] = true;
                mine.push((x, y));
                for (nx, ny) in (y.saturating_sub(1)..(y + 2).min(h)).flat_map(|ny| (x.saturating_sub(1)..(x + 2).min(w)).map(move |nx| (nx, ny))) {
                    todo.push(ny * w + nx);
                }
            }
            if mine.len() < CRUMB {
                continue;
            }
            let (x0, x1) = mine.iter().fold((w, 0), |b, p| (b.0.min(p.0), b.1.max(p.0)));
            let (y0, y1) = mine.iter().fold((h, 0), |b, p| (b.0.min(p.1), b.1.max(p.1)));
            let own: std::collections::HashSet<_> = mine.into_iter().collect();
            let frames = (0..self.frames.len()).map(|f| {
                (y0..=y1).map(|y| (x0..=x1).map(|x| self.ink(f, x, y).filter(|_| f > 0 || own.contains(&(x, y))).map_or('.', |i| INKS.as_bytes()[i] as char)).collect()).collect()
            }).collect();
            out.push((Sprite { inks: self.inks.clone(), frames, reels: self.reels.clone() }, (x0, y0)));
        }
        out
    }
    /// Whether something is seen through its first picture.
    pub fn holed(&self) -> bool {
        let (w, h) = self.size();
        (0..w * h).any(|i| self.ink(0, i % w, i / w).is_none())
    }
    /// How many pixels wide and high.
    pub fn size(&self) -> (usize, usize) {
        self.frames.first().map_or((1, 1), |f| (f.iter().map(|r| r.len()).max().unwrap_or(1).max(1), f.len().max(1)))
    }
    /// The number of the ink of one pixel; none where there is nothing.
    pub fn ink(&self, frame: usize, x: usize, y: usize) -> Option<usize> {
        let letter = *self.frames.get(frame)?.get(y)?.as_bytes().get(x)?;
        INKS.bytes().position(|c| c == letter).filter(|i| *i < self.inks.len())
    }
    /// Which picture is shown so many seconds into a movement.
    pub fn frame(&self, clip: &str, seconds: f32) -> usize {
        let last = self.frames.len().saturating_sub(1);
        self.reels.iter().find(|r| r.name == clip).map_or(0, |r| {
            let (from, to) = (r.from.min(last), r.to.min(last));
            from + (seconds.max(0.0) * r.fps) as usize % (to.max(from) - from + 1)
        }).min(last)
    }
}

// ---- Sounds -----------------------------------------------------------------------------------

/// What a layer of a sound is made with. The editor's sliders, the files and the manual are this list.
pub const TONE: &[Prop] = props! {
    /// What swings: a hollow square, a bright saw, a clean sine, a soft triangle, a struck bell, or noise.
    wave: Sort::Pick(&["square", "saw", "sine", "triangle", "bell", "noise"]) => "square",
    /// How high it starts, in hertz. For noise, where its color is.
    pitch: Sort::Number(20.0, 8000.0, 1.0) => 440.0,
    /// How it goes up or down, in half tones a second.
    slide: Sort::Number(-240.0, 240.0, 1.0) => 0.0,
    /// Jumps by so many half tones...
    leap: Sort::Number(-24.0, 24.0, 1.0) => 0.0,
    /// ...after so many seconds.
    leap_after: Sort::Number(0.0, 1.0, 0.01) => 0.08,
    /// When it begins, in seconds.
    after: Sort::Number(0.0, 3.0, 0.01) => 0.0,
    /// How long it takes to be loud.
    rise: Sort::Number(0.0, 2.0, 0.005) => 0.0,
    /// How long it stays loud.
    hold: Sort::Number(0.0, 3.0, 0.01) => 0.05,
    /// How long it takes to be gone.
    fade: Sort::Number(0.005, 4.0, 0.01) => 0.2,
    /// How much it trembles, in half tones.
    wobble: Sort::Number(0.0, 12.0, 0.1) => 0.0,
    /// How often a second.
    wobble_rate: Sort::Number(0.1, 40.0, 0.1) => 7.0,
    /// How rough and broken it is.
    grit: Sort::Number(0.0, 1.0, 0.05) => 0.0,
    /// How loud.
    volume: Sort::Number(0.0, 1.5, 0.05) => 0.6,
};

/// A layer of a sound: values for [`TONE`]; those not named are as usual.
pub type Tone = BTreeMap<String, Value>;

/// A short sound.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sound {
    /// What is heard together.
    pub tones: Vec<Tone>,
    /// How much the place answers, 0 to 1.
    #[serde(default)]
    pub echo: f32,
}

/// One value of a layer.
pub fn tone(t: &Tone, name: &str) -> Value {
    t.get(name).cloned().or_else(|| TONE.iter().find(|p| p.name == name).map(|p| p.usual())).unwrap_or(Value::Number(0.0))
}

/// Sounds to begin with.
pub const PRESETS: [&str; 12] = ["coin", "jump", "land", "hit", "hurt", "shoot", "boom", "step", "click", "power", "win", "lose"];

impl Sound {
    /// Of these layers: each a wave, a pitch, and more values by name.
    pub fn of(layers: &[(&str, f32, &[(&str, f32)])]) -> Self {
        let layer = |(wave, pitch, more): &(&str, f32, &[(&str, f32)])| {
            let mut t = Tone::from([("wave".into(), Value::from(*wave)), ("pitch".into(), Value::from(*pitch))]);
            t.extend(more.iter().map(|(n, v)| (n.to_string(), Value::from(*v))));
            t
        };
        Self { tones: layers.iter().map(layer).collect(), echo: 0.15 }
    }
    /// With so much of an answer from the place.
    pub fn echo(mut self, echo: f32) -> Self {
        self.echo = echo;
        self
    }
    /// How long it is.
    pub fn seconds(&self) -> f32 {
        self.tones.iter().map(|t| ["after", "rise", "hold", "fade"].iter().map(|n| tone(t, n).number()).sum::<f32>()).fold(0.05, f32::max).min(8.0)
    }
    /// One of [`PRESETS`]; another number is another of its kind.
    pub fn preset(name: &str, dice: u64) -> Self {
        let mut r = Rng::new(dice.wrapping_mul(977) + 5);
        let mut v = |a: f32, b: f32| if dice == 0 { (a + b) * 0.5 } else { r.range(a, b) };
        match name {
            "coin" => Self::of(&[("square", v(800.0, 1200.0), &[("leap", v(4.0, 8.0).round()), ("leap_after", 0.06), ("hold", 0.05), ("fade", v(0.2, 0.4)), ("volume", 0.4)]), ("bell", v(1600.0, 2400.0), &[("after", 0.06), ("fade", 0.4), ("volume", 0.3)])]),
            "jump" => Self::of(&[("triangle", v(220.0, 380.0), &[("slide", v(50.0, 100.0)), ("hold", 0.04), ("fade", v(0.12, 0.22)), ("volume", 0.8)]), ("noise", 1800.0, &[("fade", 0.06), ("hold", 0.0), ("volume", 0.12)])]),
            "land" => Self::of(&[("sine", v(90.0, 140.0), &[("slide", -60.0), ("hold", 0.0), ("fade", 0.14), ("volume", 1.0)]), ("noise", v(500.0, 900.0), &[("hold", 0.0), ("fade", 0.09), ("volume", 0.4)])]),
            "hit" => Self::of(&[("noise", v(900.0, 2200.0), &[("slide", -70.0), ("hold", 0.01), ("fade", v(0.08, 0.16)), ("volume", 0.9)]), ("square", v(120.0, 220.0), &[("slide", -90.0), ("hold", 0.0), ("fade", 0.12), ("volume", 0.5), ("grit", 0.3)])]),
            "hurt" => Self::of(&[("saw", v(260.0, 420.0), &[("slide", v(-90.0, -50.0)), ("hold", 0.06), ("fade", 0.25), ("grit", 0.3), ("wobble", 2.0), ("wobble_rate", 22.0)])]),
            "shoot" => Self::of(&[("square", v(700.0, 1300.0), &[("slide", v(-180.0, -100.0)), ("hold", 0.02), ("fade", v(0.1, 0.2)), ("volume", 0.5)]), ("noise", 3000.0, &[("slide", -120.0), ("hold", 0.0), ("fade", 0.08), ("volume", 0.5)])]),
            "boom" => Self::of(&[("noise", v(260.0, 600.0), &[("slide", -22.0), ("hold", 0.08), ("fade", v(0.7, 1.3)), ("volume", 1.3), ("grit", 0.35)]), ("sine", v(60.0, 90.0), &[("slide", -26.0), ("hold", 0.05), ("fade", 0.6), ("volume", 1.3)])]).echo(0.4),
            "step" => Self::of(&[("noise", v(500.0, 1300.0), &[("hold", 0.0), ("fade", v(0.04, 0.08)), ("volume", 0.5)]), ("sine", v(100.0, 150.0), &[("slide", -80.0), ("hold", 0.0), ("fade", 0.06), ("volume", 0.5)])]).echo(0.05),
            "click" => Self::of(&[("triangle", v(900.0, 1500.0), &[("hold", 0.0), ("fade", 0.05), ("volume", 0.5)])]).echo(0.05),
            "power" => Self::of(&[("square", v(280.0, 420.0), &[("slide", v(30.0, 60.0)), ("hold", 0.25), ("fade", 0.3), ("wobble", 1.0), ("wobble_rate", 14.0), ("volume", 0.4)]), ("bell", v(900.0, 1300.0), &[("after", 0.3), ("fade", 0.6), ("volume", 0.4)])]),
            "win" => Self::of(&[("bell", 523.0, &[("fade", 0.5), ("volume", 0.4)]), ("bell", 659.0, &[("after", 0.13), ("fade", 0.5), ("volume", 0.4)]), ("bell", 784.0, &[("after", 0.26), ("fade", 0.5), ("volume", 0.4)]), ("bell", 1047.0, &[("after", 0.39), ("hold", 0.1), ("fade", 1.1), ("volume", 0.5)])]).echo(0.35),
            "lose" => Self::of(&[("saw", 330.0, &[("hold", 0.15), ("fade", 0.2), ("volume", 0.4)]), ("saw", 262.0, &[("after", 0.25), ("hold", 0.15), ("fade", 0.2), ("volume", 0.4)]), ("saw", 196.0, &[("after", 0.5), ("hold", 0.2), ("fade", 0.9), ("slide", -5.0), ("wobble", 0.4), ("volume", 0.45)])]).echo(0.3),
            _ => Self::of(&[("square", v(200.0, 900.0), &[("slide", v(-60.0, 60.0)), ("hold", v(0.0, 0.2)), ("fade", v(0.05, 0.6))])]),
        }
    }
    /// The same, a little different everywhere.
    pub fn shaken(&self, dice: u64) -> Self {
        let mut r = Rng::new(dice);
        let mut out = self.clone();
        for t in &mut out.tones {
            for (name, by) in [("pitch", 0.25), ("slide", 0.4), ("fade", 0.35), ("hold", 0.4)] {
                let was = tone(t, name).number();
                let p = TONE.iter().find(|p| p.name == name);
                if let Some(v) = p.and_then(|p| Value::Number(was * (1.0 + r.range(-by, by))).fit(p.sort)) {
                    t.insert(name.into(), v);
                }
            }
        }
        out
    }
}

// ---- Songs ------------------------------------------------------------------------------------

/// The scales songs can be in.
pub const SCALES: [&str; 7] = ["major", "lydian", "minor", "dorian", "phrygian", "mixo", "harmonic"];
/// Who plays the tune.
pub const LEADS: [&str; 10] = ["saw", "bell", "pluck", "square", "string", "organ", "flute", "brass", "marimba", "chip"];
/// How the drums go.
pub const BEATS: [&str; 11] = ["soft", "house", "wave", "half", "factory", "trance", "break", "funk", "disco", "trap", "drums"];
/// What lies under it all.
pub const PADS: [&str; 4] = ["warm", "choir", "organ", "glass"];

/// A piece of music: a tune, chords and a way of playing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Song {
    /// Beats a minute.
    pub bpm: f32,
    /// The key, as a MIDI note: 48 is C.
    pub key: i32,
    /// One of [`SCALES`].
    pub scale: String,
    /// The step of the scale each of the eight bars stands on, 1 to 7.
    pub chords: [i32; 8],
    /// Eight bars of eighth notes: 1 to 7, a to g an octave up, `-` holds, `.` rests.
    pub tune: Vec<String>,
    /// One of [`LEADS`].
    pub lead: String,
    /// The steps the quick notes under the tune go through, 0 to 5.
    pub arp: [usize; 8],
    /// One of [`LEADS`].
    pub arp_voice: String,
    /// One of [`BEATS`].
    pub beat: String,
    /// One of [`PADS`].
    pub pad: String,
    /// How hard the bass bites, 0 to 1.
    pub grit: f32,
    /// The bass between the beats instead of on all of them.
    pub pump: bool,
    /// How late the notes between the beats come, 0 to 1.
    pub swing: f32,
}

impl Default for Song {
    fn default() -> Self {
        Self::new(112.0, 48, "minor", [1, 1, 6, 6, 3, 3, 7, 7], ["5---3-1-", "2-3-5---", "6---5-3-", "1-------", "3---5-7-", "a---7-5-", "4---2---", "7-------"], "bell", "house")
    }
}

impl Song {
    /// From its tune, chords and drums.
    pub fn new(bpm: f32, key: i32, scale: &str, chords: [i32; 8], tune: [&str; 8], lead: &str, beat: &str) -> Self {
        Self { bpm, key, scale: scale.into(), chords, tune: tune.map(String::from).to_vec(), lead: lead.into(), arp: [0, 2, 1, 2, 3, 2, 1, 2], arp_voice: "pluck".into(), beat: beat.into(), pad: "warm".into(), grit: 0.3, pump: false, swing: 0.0 }
    }
    /// Made safe to play: eight bars of eight, and only what there is.
    pub fn sane(mut self) -> Self {
        self.bpm = if self.bpm.is_finite() { self.bpm.clamp(40.0, 220.0) } else { 110.0 };
        self.key = self.key.clamp(24, 72);
        self.tune.resize(8, "........".into());
        for bar in &mut self.tune {
            let ok: String = bar.chars().map(|c| if matches!(c, '1'..='7' | 'a'..='g' | '-' | '.') { c } else { '.' }).take(8).collect();
            *bar = format!("{ok:.<8}");
        }
        self.chords.iter_mut().for_each(|c| *c = (*c).clamp(1, 7));
        self.arp.iter_mut().for_each(|a| *a = (*a).min(5));
        (self.grit, self.swing) = (self.grit.clamp(0.0, 1.0), self.swing.clamp(0.0, 1.0));
        self
    }
    /// A new one nobody has heard: chords that go well together and a tune that ends at home.
    pub fn dream(dice: u64) -> Self {
        let mut r = Rng::new(dice.wrapping_mul(7919) + 3);
        let mut of = |n: usize| r.below(n);
        let roads = [[1, 1, 6, 6, 4, 4, 5, 5], [1, 5, 6, 4, 1, 5, 4, 5], [6, 6, 4, 4, 1, 1, 5, 5], [1, 1, 3, 3, 4, 4, 5, 5], [1, 1, 7, 7, 6, 6, 7, 7], [1, 4, 1, 5, 6, 4, 2, 5]];
        let chords = roads[of(roads.len())];
        let rhythms = ["x---x-x-", "x-x-x---", "x--x--x-", "x---x---", "x-xxx-x-", "x-------", ".-x-x-x-"];
        let (a, b) = (rhythms[of(rhythms.len())], rhythms[of(rhythms.len())]);
        let notes = b"1234567abcdefg";
        let mut at = of(5) as i32 + 2;
        let tune = (0..8).map(|bar| {
            (if bar % 4 == 3 { "x---x---" } else if bar % 2 == 0 { a } else { b }).bytes().enumerate().map(|(i, c)| {
                if c != b'x' {
                    return c as char;
                }
                // On the beat a note of the chord, in between a step to the side.
                at += of(5) as i32 - 2;
                if i == 0 {
                    let root = chords[bar] - 1;
                    at = [root, root + 2, root + 4, root + 7][of(4)];
                }
                if bar == 7 && i == 4 {
                    at = 0;
                }
                at = at.clamp(0, 11);
                notes[at as usize] as char
            }).collect::<String>()
        }).collect::<Vec<_>>();
        let rows: Vec<&str> = tune.iter().map(String::as_str).collect();
        let mut out = Self::new(84.0 + of(60) as f32, 43 + of(10) as i32, SCALES[of(7)], chords, rows.try_into().unwrap_or(["........"; 8]), LEADS[of(10)], BEATS[of(11)]);
        out.arp_voice = LEADS[of(10)].into();
        out.pad = PADS[of(4)].into();
        out.arp = std::array::from_fn(|_| of(5));
        out.pump = of(2) == 0;
        out.grit = of(8) as f32 / 10.0;
        out
    }
}

// ---- Tiles ------------------------------------------------------------------------------------

/// What fills a cell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tile {
    /// Its name; scripts ask for it.
    pub name: String,
    /// Its form.
    pub form: Lay,
    /// Its color, as on the screen.
    pub color: Vec3,
    /// What it is made of; one of [`SURFACES`].
    #[serde(default = "plain")]
    pub surface: String,
    /// How brightly it shines by itself.
    #[serde(default)]
    pub glow: f32,
    /// A model shown instead, one cell large.
    #[serde(default)]
    pub model: String,
    /// A sprite on its sides instead of the plain color. Only for full tiles, unless the grid is `lit`.
    #[serde(default)]
    pub sprite: String,
    /// In a grid that is `lit`: another sprite for its upper side. Empty is the same as all around.
    #[serde(default)]
    pub top: String,
    /// And one for its lower side.
    #[serde(default)]
    pub under: String,
    /// In a grid that is `lit`: how much is seen through it, 0 to 1. For water and glass. (What a sprite
    /// leaves empty is seen through too: leaves, a window.)
    #[serde(default)]
    pub sheer: f32,
    /// In a grid that is `lit`: how many cells far its light reaches, up to 15. It has the tile's color.
    #[serde(default)]
    pub casts: f32,
    /// Walkers swim in it: they sink slowly, and rise as long as the jump is held.
    #[serde(default)]
    pub wet: bool,
    /// It grows together with others that do: where none stands beside it, it gets an edge. A sprite
    /// with 16 pictures says itself what each looks like: 1 for one to the right, 2 left, 4 above, 8 below, added up.
    #[serde(default)]
    pub joins: bool,
    /// Whether one bumps into it.
    pub solid: bool,
}

/// The forms of tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lay {
    /// The whole cell.
    Full,
    /// Its lower half.
    Half,
    /// A thin plate at the bottom.
    Plate,
    /// Rises from one side to the other.
    Ramp,
    /// A post in the middle.
    Post,
    /// A thin wall in the middle.
    Fence,
    /// Two pictures crossed, for what grows. Needs a sprite, and a grid that is `lit`.
    Cross,
}

impl Lay {
    /// All of them.
    pub const ALL: [Lay; 7] = [Lay::Full, Lay::Half, Lay::Plate, Lay::Ramp, Lay::Post, Lay::Fence, Lay::Cross];
    /// The middle and the size of what it fills, in cells.
    pub fn fills(self) -> (Vec3, Vec3) {
        match self {
            Lay::Full | Lay::Ramp | Lay::Cross => (Vec3::ZERO, Vec3::ONE),
            Lay::Half => (Vec3::new(0.0, -0.25, 0.0), Vec3::new(1.0, 0.5, 1.0)),
            Lay::Plate => (Vec3::new(0.0, -0.45, 0.0), Vec3::new(1.0, 0.1, 1.0)),
            Lay::Post => (Vec3::ZERO, Vec3::new(0.3, 1.0, 0.3)),
            Lay::Fence => (Vec3::ZERO, Vec3::new(1.0, 1.0, 0.16)),
        }
    }
}

/// What a grid is laid with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tiles {
    /// Cells know their tiles by number, so new ones go to the end.
    pub tiles: Vec<Tile>,
}

impl Tile {
    /// One of this form and color.
    pub fn new(name: &str, form: Lay, paint: &str, surface: &str) -> Self {
        Self { name: name.into(), form, color: color(paint).unwrap_or(Vec3::ONE), surface: surface.into(), glow: 0.0, model: String::new(), sprite: String::new(), top: String::new(), under: String::new(), sheer: 0.0, casts: 0.0, wet: false, joins: false, solid: true }
    }
    /// Shining so much.
    pub fn lit(mut self, glow: f32) -> Self {
        self.glow = glow;
        self
    }
    /// With this sprite on its sides, and edges where it ends.
    pub fn drawn(mut self, sprite: &str) -> Self {
        (self.sprite, self.joins) = (sprite.into(), true);
        self
    }
    /// With this sprite on all of its sides, as it is.
    pub fn faced(mut self, sprite: &str) -> Self {
        self.sprite = sprite.into();
        self
    }
    /// With other sprites above and below.
    pub fn capped(mut self, top: &str, under: &str) -> Self {
        (self.top, self.under) = (top.into(), under.into());
        self
    }
    /// So much is seen through it.
    pub fn sheer(mut self, much: f32) -> Self {
        self.sheer = much;
        self
    }
    /// Its light reaches so many cells.
    pub fn casts(mut self, cells: f32) -> Self {
        self.casts = cells;
        self
    }
    /// Shown as this model.
    pub fn shaped(mut self, model: &str) -> Self {
        self.model = model.into();
        self
    }
    /// One swims in it.
    pub fn wet(mut self) -> Self {
        (self.wet, self.solid) = (true, false);
        self
    }
    /// Nobody bumps into it.
    pub fn air(mut self) -> Self {
        self.solid = false;
        self
    }
}

/// The set every project has.
impl Default for Tiles {
    fn default() -> Self {
        Self { tiles: vec![
            Tile::new("grass", Lay::Full, "#5a9a44", "ground"), Tile::new("earth", Lay::Full, "#7a5a40", "ground"), Tile::new("stone", Lay::Full, "#8a8e98", "stone"), Tile::new("brick", Lay::Full, "#a85a44", "brick"),
            Tile::new("wood", Lay::Full, "#a87a4a", "planks"), Tile::new("metal", Lay::Full, "#7a8494", "panel"), Tile::new("sand", Lay::Full, "#d8bc84", "sand"), Tile::new("snow", Lay::Full, "#e8f0fa", "plaster"),
            Tile::new("step", Lay::Half, "#8a8e98", "stone"), Tile::new("ramp", Lay::Ramp, "#8a8e98", "stone"), Tile::new("plank", Lay::Plate, "#a87a4a", "planks"), Tile::new("post", Lay::Post, "#7a5a40", "grain"),
            Tile::new("fence", Lay::Fence, "#7a5a40", "planks"), Tile::new("light", Lay::Full, "#ffd890", "plain").lit(2.5).casts(14.0), Tile::new("lava", Lay::Full, "#ff5a1a", "plain").lit(2.2).casts(12.0).air(), Tile::new("water", Lay::Full, "#3a7ac8", "enamel").air(),
        ] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_drawn_apart_becomes_pieces() {
        let s = Sprite::draw(&[&["00..1", "00..1", "....1", "2...."]]);
        let all = s.pieces();
        assert_eq!(all.iter().map(|p| (p.0.size(), p.1)).collect::<Vec<_>>(), [((2, 2), (0, 0)), ((1, 3), (4, 0))], "a single pixel is a crumb");
        assert_eq!(all[1].0.frames[0], ["1", "1", "1"]);
    }

    #[test]
    fn surfaces_are_those_of_the_core() {
        assert_eq!(SURFACES.len(), oz_core::texture::Surface::ALL.len());
        for (name, s) in SURFACES.iter().zip(oz_core::texture::Surface::ALL) {
            assert_eq!(*name, format!("{s:?}").to_lowercase());
        }
    }

    #[test]
    fn songs_that_are_dreamt_can_be_played() {
        for dice in 0..50 {
            let s = Song::dream(dice);
            assert_eq!(s.clone().sane(), s, "{dice}");
        }
        for (i, p) in PRESETS.iter().enumerate() {
            assert!(Sound::preset(p, i as u64).tones.iter().flatten().all(|(n, v)| TONE.iter().any(|p| p.name == n && v.clone().fit(p.sort).is_some())), "{p}");
        }
    }

    #[test]
    fn whatever_a_file_says_of_models_and_sprites_can_be_shown() {
        let mut m = Model::of(vec![]).limb("a", "c", [0.0; 3]).limb("b", "a", [0.0; 3]).limb("c", "b", [0.0; 3]).clip("back", -2.0, false, &[(0.5, "a", [0.0; 3])]);
        m.clips[0].pose("a", 1.0);
        m = m.sane();
        assert_eq!(m.pose(m.clips.first(), 1.0).len(), 4, "the body and all three limbs");
        assert!(m.clips[0].seconds > 0.0);
        let s = Sprite { frames: Vec::new(), ..Sprite::default() }.reel("far", usize::MAX, 0, 8.0);
        assert_eq!(s.frame("far", 9.0), 0);
        assert_eq!(s.sane().frames.len(), 1);
    }
}
