//! What is kept between sessions: settings, three story slots, and the garage of saved builds.
//! Plain JSON in the config folder, written to a side file first so a crash never eats a save.

use oz_brick::{build::Build, control::Ctl, levels::custom::Plan};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}};

pub const SLOTS: usize = 3;
/// The most robots in a quick race, and the most rounds of the track.
pub const MOST_RIVALS: u8 = 7;
pub const MOST_LAPS: u8 = 9;

/// The places of [`Settings::quality`] and [`Settings::smoothing`] in their lists.
pub const QUALITY_LOW: u8 = 0;
pub mod edges {
    pub const OFF: u8 = 0;
    /// Afterwards, over the finished picture.
    pub const FAST: u8 = 1;
    /// Each edge drawn finer.
    pub const BEST: u8 = 2;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // Picture
    pub quality: u8,
    pub shadows: bool,
    pub bloom: bool,
    pub contact_shadows: bool,
    pub miniature: f32,
    /// See [`edges`].
    pub smoothing: u8,
    pub brightness: f32,
    pub fov: f32,
    pub fullscreen: bool,
    pub vsync: bool,
    pub fps: bool,
    /// Fewer pixels for the world while the machine cannot keep up.
    pub keep_smooth: bool,
    // Sound
    pub master: f32,
    pub effects: f32,
    pub motors: f32,
    pub music: f32,
    pub clicks: f32,
    // Controls
    pub orbit: f32,
    pub pan: f32,
    pub zoom: f32,
    pub invert_x: bool,
    pub invert_y: bool,
    pub pointer: f32,
    pub deadzone: f32,
    pub swap_sticks: bool,
    pub vibration: f32,
    pub keys: BTreeMap<String, String>,
    /// Keys, mouse and controller buttons of the workbench and so on that were changed.
    pub jobs: BTreeMap<String, Vec<String>>,
    // Workbench
    pub grid: bool,
    pub balance: bool,
    pub auto_turn: bool,
    pub drag_place: bool,
    pub keep_part: bool,
    pub wires_always: bool,
    pub problems: bool,
    // Driving
    pub camera: u8,
    pub cam_distance: f32,
    pub cam_ease: f32,
    pub shake: f32,
    pub game_speed: f32,
    pub auto_reset: bool,
    pub tips: bool,
    pub show_pad: bool,
    pub ghost: bool,
    // Comfort
    pub ui_scale: f32,
    pub contrast: bool,
    pub calm: bool,
    pub wire_marks: bool,
    // Player
    pub name: String,
    pub paint: u8,
    pub public_lobby: bool,
    /// Code of the room last joined, and the story last played.
    pub last_room: String,
    pub last_story: u8,
    // Games against robots
    pub rivals: u8,
    pub skill: u8,
    pub laps: u8,
    /// Best lap on each track, in seconds.
    pub best_laps: BTreeMap<String, f32>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            quality: 1, shadows: true, bloom: true, contact_shadows: true, miniature: 0.35, smoothing: 1, brightness: 1.0, fov: 45.0, fullscreen: false, vsync: true, fps: false, keep_smooth: true,
            master: 0.8, effects: 0.9, motors: 0.6, music: 0.5, clicks: 0.6,
            orbit: 1.0, pan: 1.0, zoom: 1.0, invert_x: false, invert_y: false, pointer: 1.0, deadzone: 0.15, swap_sticks: false, vibration: 0.7,
            keys: DEFAULT_KEYS.iter().map(|(c, k)| (format!("{c:?}"), (*k).to_string())).collect(),
            jobs: BTreeMap::new(),
            grid: true, balance: true, auto_turn: true, drag_place: false, keep_part: true, wires_always: false, problems: true,
            camera: 0, cam_distance: 1.0, cam_ease: 0.5, shake: 0.5, game_speed: 1.0, auto_reset: true, tips: true, show_pad: true, ghost: true,
            ui_scale: 1.0, contrast: false, calm: false, wire_marks: true,
            name: "Builder".into(), paint: 0, public_lobby: true, last_room: String::new(), last_story: 0,
            rivals: 3, skill: 1, laps: 3, best_laps: BTreeMap::new(),
        }
    }
}

/// Keyboard stand-ins for the in-game controller. Names are those of `oz_input::bind`.
pub const DEFAULT_KEYS: [(Ctl, &str); 20] = [
    (Ctl::LUp, "W"), (Ctl::LDown, "S"), (Ctl::LLeft, "A"), (Ctl::LRight, "D"),
    (Ctl::RUp, "UP"), (Ctl::RDown, "DOWN"), (Ctl::RLeft, "LEFT"), (Ctl::RRight, "RIGHT"),
    (Ctl::LT, "Q"), (Ctl::RT, "E"), (Ctl::LB, "Z"), (Ctl::RB, "C"),
    (Ctl::A, "SPACE"), (Ctl::B, "F"), (Ctl::X, "G"), (Ctl::Y, "V"),
    (Ctl::DUp, "I"), (Ctl::DDown, "K"), (Ctl::DLeft, "J"), (Ctl::DRight, "L"),
];

pub enum Kind {
    Toggle(fn(&mut Settings) -> &mut bool),
    /// Lowest, highest, step, unit ("%" shows hundredths).
    Slide(fn(&mut Settings) -> &mut f32, f32, f32, f32, &'static str),
    Pick(fn(&mut Settings) -> &mut u8, &'static [&'static str]),
}

pub struct Row {
    pub tab: usize,
    pub name: &'static str,
    pub blurb: &'static str,
    pub kind: Kind,
}

pub const TABS: [&str; 8] = ["Picture", "Sound", "Controls", "Keys", "Workbench", "Driving", "Comfort", "Player"];
pub const KEYS_TAB: usize = 3;
pub const PLAYER_TAB: usize = 7;

pub fn rows() -> Vec<Row> {
    use Kind::{Pick, Slide, Toggle};
    let r = |tab, name, blurb, kind| Row { tab, name, blurb, kind };
    vec![
        r(0, "Quality", "Low leaves out the miniature blur and the soft shading.", Pick(|s| &mut s.quality, &["Low", "High"])),
        r(0, "Shadows", "Lamps cast shadows. Turning them off is the biggest speed-up.", Toggle(|s| &mut s.shadows)),
        r(0, "Contact shading", "Soft darkening where things meet. Not with Best edges.", Toggle(|s| &mut s.contact_shadows)),
        r(0, "Glow", "Bright lights bleed a little.", Toggle(|s| &mut s.bloom)),
        r(0, "Miniature blur", "Blurs what is near and far, like a photo of a model.", Slide(|s| &mut s.miniature, 0.0, 1.0, 0.05, "%")),
        r(0, "Smooth edges", "Removes jagged lines.", Pick(|s| &mut s.smoothing, &["Off", "Fast", "Best"])),
        r(0, "Brightness", "", Slide(|s| &mut s.brightness, 0.5, 1.6, 0.05, "%")),
        r(0, "Field of view", "Narrow looks like a model, wide shows more.", Slide(|s| &mut s.fov, 30.0, 75.0, 1.0, "°")),
        r(0, "Keep it smooth", "Draws the world a little coarser while this computer cannot keep up.", Toggle(|s| &mut s.keep_smooth)),
        r(0, "Full screen", "", Toggle(|s| &mut s.fullscreen)),
        r(0, "Wait for the screen (vsync)", "Stops tearing.", Toggle(|s| &mut s.vsync)),
        r(0, "Show frame rate", "", Toggle(|s| &mut s.fps)),
        r(1, "Everything", "", Slide(|s| &mut s.master, 0.0, 1.0, 0.05, "%")),
        r(1, "Effects", "Clicks of bricks, bumps, splashes.", Slide(|s| &mut s.effects, 0.0, 1.0, 0.05, "%")),
        r(1, "Motors", "The whine of what you built.", Slide(|s| &mut s.motors, 0.0, 1.0, 0.05, "%")),
        r(1, "Music", "", Slide(|s| &mut s.music, 0.0, 1.0, 0.05, "%")),
        r(1, "Menus", "", Slide(|s| &mut s.clicks, 0.0, 1.0, 0.05, "%")),
        r(2, "Turn speed", "Camera, with mouse or stick.", Slide(|s| &mut s.orbit, 0.2, 3.0, 0.1, "%")),
        r(2, "Slide speed", "Moving the view sideways.", Slide(|s| &mut s.pan, 0.2, 3.0, 0.1, "%")),
        r(2, "Zoom speed", "", Slide(|s| &mut s.zoom, 0.2, 3.0, 0.1, "%")),
        r(2, "Flip left and right", "Camera only.", Toggle(|s| &mut s.invert_x)),
        r(2, "Flip up and down", "Camera only.", Toggle(|s| &mut s.invert_y)),
        r(2, "Pointer speed", "The pointer the left stick moves on the workbench.", Slide(|s| &mut s.pointer, 0.3, 2.5, 0.1, "%")),
        r(2, "Stick dead zone", "Raise it if the view drifts by itself.", Slide(|s| &mut s.deadzone, 0.0, 0.5, 0.01, "%")),
        r(2, "Swap sticks", "", Toggle(|s| &mut s.swap_sticks)),
        r(2, "Vibration", "", Slide(|s| &mut s.vibration, 0.0, 1.0, 0.05, "%")),
        r(4, "Turn parts for me", "Wheels, gears and motors face away from what you point at.", Toggle(|s| &mut s.auto_turn)),
        r(4, "Keep the part in hand", "Place several without picking it again.", Toggle(|s| &mut s.keep_part)),
        r(4, "Place while dragging", "Hold the button and draw a line of parts.", Toggle(|s| &mut s.drag_place)),
        r(4, "Grid", "Lines on the cutting mat.", Toggle(|s| &mut s.grid)),
        r(4, "Balance point", "Shows where the weight is.", Toggle(|s| &mut s.balance)),
        r(4, "Always show wires", "Otherwise only with the wire tool.", Toggle(|s| &mut s.wires_always)),
        r(4, "Checklist", "Lists what still stops the machine from working.", Toggle(|s| &mut s.problems)),
        r(5, "Camera", "C or stick click changes it while driving.", Pick(|s| &mut s.camera, &CAMERAS)),
        r(5, "Camera distance", "", Slide(|s| &mut s.cam_distance, 0.5, 2.0, 0.05, "%")),
        r(5, "Camera softness", "", Slide(|s| &mut s.cam_ease, 0.0, 1.0, 0.05, "%")),
        r(5, "Camera shake", "", Slide(|s| &mut s.shake, 0.0, 1.0, 0.05, "%")),
        r(5, "Game speed", "Slow motion makes hard bits easier. Stars still count.", Slide(|s| &mut s.game_speed, 0.3, 1.0, 0.1, "%")),
        r(5, "Restart after a fall", "Puts the machine back on the mat by itself.", Toggle(|s| &mut s.auto_reset)),
        r(5, "Show tips", "A hint after a few tries.", Toggle(|s| &mut s.tips)),
        r(5, "Show the controller", "What each button does to your machine.", Toggle(|s| &mut s.show_pad)),
        r(5, "Best run ghost", "Race against your own best run.", Toggle(|s| &mut s.ghost)),
        r(6, "Text and menu size", "As large as each screen has room for.", Slide(|s| &mut s.ui_scale, 0.7, 1.6, 0.05, "%")),
        r(6, "Solid menus", "No see-through panels, brighter outlines.", Toggle(|s| &mut s.contrast)),
        r(6, "Calm mode", "No shake, no flashes, fewer moving bits.", Toggle(|s| &mut s.calm)),
        r(6, "Numbers on wires", "Tell channels apart without colour.", Toggle(|s| &mut s.wire_marks)),
        r(7, "Your colour", "Flag and name in multiplayer.", Pick(|s| &mut s.paint, &["Red", "Orange", "Yellow", "Green", "Teal", "Blue", "Purple", "Pink"])),
        r(7, "Lobbies open to the internet", "Friends join with a code. Off: rooms stay on this computer.", Toggle(|s| &mut s.public_lobby)),
    ]
}

pub const CAMERAS: [&str; 5] = ["Chase", "Side on", "High", "On board", "Fixed"];

impl Settings {
    /// Brings loaded or edited values back into range.
    pub fn tidy(&mut self) {
        for row in rows() {
            match row.kind {
                Kind::Slide(at, lo, hi, ..) => { let v = at(self); *v = if v.is_finite() { v.clamp(lo, hi) } else { lo } }
                Kind::Pick(at, names) => { let v = at(self); *v = (*v).min(names.len() as u8 - 1) }
                Kind::Toggle(_) => {}
            }
        }
        self.paint %= 8;
        self.rivals = self.rivals.min(MOST_RIVALS);
        self.skill = self.skill.min(2);
        self.laps = self.laps.clamp(1, MOST_LAPS);
        self.last_story = self.last_story.min(SLOTS as u8 - 1);
        for (c, k) in DEFAULT_KEYS {
            self.keys.entry(format!("{c:?}")).or_insert_with(|| k.into());
        }
        self.name = oz_client::settings::sanitize(&self.name, 16);
        if self.name.trim().is_empty() {
            self.name = "Builder".into();
        }
    }

    pub fn key(&self, c: Ctl) -> &str {
        self.keys.get(&format!("{c:?}")).map_or("", |s| s)
    }

    /// Gives a control a key; whoever had it gets the old one.
    pub fn set_key(&mut self, c: Ctl, key: &str) {
        let mine = self.key(c).to_string();
        if let Some(other) = Ctl::ALL.into_iter().find(|o| *o != c && self.key(*o) == key) {
            self.keys.insert(format!("{other:?}"), mine);
        }
        self.keys.insert(format!("{c:?}"), key.into());
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub stars: u8,
    pub time: f32,
    pub parts: u32,
    pub tries: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Story {
    /// By level, first is level 1.
    pub levels: Vec<Record>,
    /// The machine last on the bench.
    #[serde(deserialize_with = "forgiving")]
    pub bench: Option<Build>,
    pub lessons: Vec<String>,
    /// Places whose arrival card was seen, parts seen.
    pub seen: u8,
    pub seconds: f32,
    pub placed: u32,
    pub driven: f32,
    pub falls: u32,
}

impl Story {
    /// Brings loaded values back into range.
    pub fn tidy(&mut self) {
        self.levels.truncate(u8::MAX as usize);
        for r in &mut self.levels {
            r.stars = r.stars.min(3);
            if !(r.time.is_finite() && r.time >= 0.0) { r.time = 0.0 }
        }
        self.bench = self.bench.take().and_then(mended);
        for v in [&mut self.seconds, &mut self.driven] { if !v.is_finite() { *v = 0.0 } }
    }

    pub fn record(&self, level: usize) -> Record {
        level.checked_sub(1).and_then(|i| self.levels.get(i)).copied().unwrap_or_default()
    }

    /// Highest level finished: parts with `unlock` up to this are owned.
    pub fn cleared(&self) -> u8 {
        // The journeys hand nothing out.
        self.levels.iter().take(oz_brick::levels::STORY).rposition(|r| r.stars > 0).map_or(0, |i| i as u8 + 1)
    }

    pub fn stars(&self) -> u32 {
        self.levels.iter().map(|r| r.stars as u32).sum()
    }

    pub fn open(&self, level: usize) -> bool {
        level <= 1 || oz_brick::levels::after(level) <= self.cleared() as usize
    }

    /// Files a finished run. Returns true if anything got better.
    pub fn finish(&mut self, level: usize, stars: u8, time: f32, parts: u32) -> bool {
        if level == 0 {
            return false;
        }
        if self.levels.len() < level {
            self.levels.resize(level, Record::default());
        }
        let r = &mut self.levels[level - 1];
        let first = r.stars == 0;
        let better = first || stars > r.stars || time < r.time || parts < r.parts;
        r.stars = r.stars.max(stars);
        r.time = if first { time } else { r.time.min(time) };
        r.parts = if first { parts } else { r.parts.min(parts) };
        better
    }
}

fn dir() -> Option<PathBuf> {
    // Tests never touch the player's files.
    if cfg!(test) || std::env::var_os("GAPWORKS_NO_SAVE").is_some() {
        return None;
    }
    std::env::var_os("GAPWORKS_DIR").map(PathBuf::from).or_else(|| oz_shell::shared::config_dir().map(|d| d.join("gapworks")))
}

/// A machine this version cannot read (from a newer one, say) must not take the stars with it.
fn forgiving<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Build>, D::Error> {
    Ok(Option::<serde_json::Value>::deserialize(d)?.and_then(|v| serde_json::from_value(v).ok()))
}

/// None if there is no such file or it is damaged. A damaged one is kept beside the new one that
/// will soon be written in its place, for somebody may be able to save it.
fn read<T: DeserializeOwned>(path: PathBuf) -> Option<T> {
    let text = String::from_utf8_lossy(&fs::read(&path).ok()?).into_owned();
    let read = serde_json::from_str(&text).ok();
    if read.is_none() { let _ = fs::copy(&path, path.with_extension("damaged")); }
    read
}

fn write<T: Serialize>(path: PathBuf, value: &T) -> bool {
    let Ok(text) = serde_json::to_string_pretty(value) else { return false };
    let side = path.with_extension("tmp");
    path.parent().is_some_and(|p| fs::create_dir_all(p).is_ok()) && fs::write(&side, text).is_ok() && fs::rename(side, path).is_ok()
}

/// Name, volume and window are one setting for all games, unless this game's files were moved.
fn shares() -> bool {
    dir().is_some() && std::env::var_os("GAPWORKS_DIR").is_none()
}

pub fn load_settings() -> Settings {
    let mut s: Settings = dir().and_then(|d| read(d.join("settings.json"))).unwrap_or_default();
    if shares() {
        let all = oz_shell::Shared::load();
        s.name = all.name_or(&Settings::default().name, 16);
        (s.master, s.fullscreen, s.vsync) = (all.volume, all.fullscreen, all.vsync);
    }
    s.tidy();
    s
}

pub fn save_settings(s: &Settings) {
    if shares() {
        let mut all = oz_shell::Shared::load();
        all.rename(&s.name, &Settings::default().name, 16);
        (all.volume, all.fullscreen, all.vsync) = (s.master, s.fullscreen, s.vsync);
        all.save();
    }
    if let Some(d) = dir() {
        write(d.join("settings.json"), s);
    }
}

pub fn load_story(slot: usize) -> Option<Story> {
    let mut s: Story = read(dir()?.join(format!("story{}.json", slot + 1)))?;
    s.tidy();
    Some(s)
}

pub fn save_story(slot: usize, s: &Story) {
    if let Some(d) = dir() {
        write(d.join(format!("story{}.json", slot + 1)), s);
    }
}

pub fn erase_story(slot: usize) {
    if let Some(d) = dir() {
        let _ = fs::remove_file(d.join(format!("story{}.json", slot + 1)));
    }
}

/// The garage: every saved build, by name.
pub fn load_garage() -> Vec<Build> {
    let Some(d) = dir() else { return Vec::new() };
    let mut all: Vec<Build> = files(&d.join("builds")).into_iter().filter_map(read).filter_map(mended).collect();
    all.sort_by_key(|b| b.name.to_lowercase());
    all
}

/// All saved things in a folder.
fn files(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect()
}

/// The file with the thing of this name in it: the one it is in already, or else one that is
/// free. "Car 1" and "car-1" have the same file name at heart, but must not overwrite each other.
fn file_of(folder: &Path, name: &str) -> PathBuf {
    #[derive(Deserialize)]
    struct Named { name: String }
    let named = |p: &PathBuf| fs::read(p).ok().and_then(|t| serde_json::from_slice::<Named>(&t).ok()).is_some_and(|n| n.name.trim() == name);
    let mut plain: String = name.chars().take(40).map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    // Windows keeps some names to itself, and nameless files are hidden.
    if plain.is_empty() || ["con", "prn", "aux", "nul"].contains(&plain.as_str()) || (plain.len() == 4 && (plain.starts_with("com") || plain.starts_with("lpt"))) { plain.push('-') }
    let first = folder.join(format!("{plain}.json"));
    if named(&first) { return first }
    if let Some(p) = files(folder).into_iter().find(named) { return p }
    std::iter::once(first).chain((2..).map(|i| folder.join(format!("{plain}-{i}.json")))).find(|p| !p.exists()).unwrap_or_default()
}

fn build_path(name: &str) -> Option<PathBuf> {
    Some(file_of(&dir()?.join("builds"), name))
}

pub fn save_build(b: &Build) {
    if let Some(p) = build_path(&b.name) {
        write(p, b);
    }
}

pub fn erase_build(name: &str) {
    if let Some(p) = build_path(name) {
        let _ = fs::remove_file(p);
    }
}

/// A build as text to paste to a friend.
/// How far a puzzle has got: the stars, the best run, and what stands on its bench.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Puzzle {
    pub stars: u8,
    pub time: f32,
    pub parts: u32,
    #[serde(deserialize_with = "forgiving")]
    pub build: Option<Build>,
}

/// By the name of the puzzle.
pub fn load_puzzles() -> BTreeMap<String, Puzzle> {
    let mut all: BTreeMap<String, Puzzle> = dir().and_then(|d| read(d.join("puzzles.json"))).unwrap_or_default();
    for p in all.values_mut() {
        p.stars = p.stars.min(3);
        p.build = p.build.take().and_then(mended);
    }
    all
}

pub fn save_puzzles(all: &BTreeMap<String, Puzzle>) {
    if let Some(d) = dir() { write(d.join("puzzles.json"), all); }
}

/// Pieces of machines, kept to be used again.
pub fn load_pieces() -> Vec<Build> {
    let all: Vec<Build> = dir().and_then(|d| read(d.join("pieces.json"))).unwrap_or_default();
    all.into_iter().filter(|b| !b.parts.is_empty()).filter_map(mended).collect()
}

pub fn save_pieces(all: &Vec<Build>) {
    if let Some(d) = dir() { write(d.join("pieces.json"), all); }
}

/// The machine last on the bench outside the story.
pub fn load_creative() -> Option<Build> {
    read::<Build>(dir()?.join("creative.json")).and_then(mended)
}

pub fn save_creative(b: &Build) {
    if let Some(d) = dir() { write(d.join("creative.json"), b); }
}

/// Levels the player made or was given, by name.
pub fn load_plans() -> Vec<Plan> {
    let Some(d) = dir() else { return Vec::new() };
    let mut all: Vec<Plan> = files(&d.join("levels")).into_iter().filter_map(read).collect();
    all.iter_mut().for_each(Plan::tidy);
    all.sort_by_key(|p| p.name.to_lowercase());
    all
}

fn plan_path(name: &str) -> Option<PathBuf> {
    Some(file_of(&dir()?.join("levels"), name))
}

pub fn save_plan(p: &Plan) {
    if let Some(path) = plan_path(&p.name) { write(path, p); }
}

pub fn erase_plan(name: &str) {
    if let Some(p) = plan_path(name) { let _ = fs::remove_file(p); }
}

pub fn share_plan(p: &Plan) -> String {
    format!("GAPLEVEL2:{}", pack(p))
}

/// Codes to paste into a chat: squeezed, and written with signs no chat makes bold or a link of.
const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+=";

fn pack<T: Serialize>(what: &T) -> String {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    let _ = std::io::Write::write_all(&mut z, &serde_json::to_vec(what).unwrap_or_default());
    let mut out = String::new();
    for three in z.finish().unwrap_or_default().chunks(3) {
        let n = three.iter().fold(0_u32, |n, b| n << 8 | *b as u32) << (8 * (3 - three.len()));
        for i in 0..=three.len() { out.push(SIGNS[(n >> (18 - 6 * i) & 63) as usize] as char) }
    }
    out
}

/// Whatever a chat did to it (line breaks, words before and after), or None if it is damaged.
fn unpack<T: serde::de::DeserializeOwned>(text: &str, mark: &str) -> Option<T> {
    let code = &text[text.find(mark)? + mark.len()..];
    let signs: Vec<u32> = code.bytes().filter(|b| !b.is_ascii_whitespace()).map_while(|b| SIGNS.iter().position(|s| *s == b)).map(|i| i as u32).take(200_000).collect();
    let mut bytes = Vec::with_capacity(signs.len());
    for four in signs.chunks(4) {
        let n = four.iter().fold(0, |n, s| n << 6 | s) << (6 * (4 - four.len()));
        bytes.extend((0..four.len() - 1).map(|i| (n >> (16 - 8 * i)) as u8));
    }
    // A small code must not unfold into something endless. A damaged one fails its checksum here.
    let mut json = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(flate2::read::ZlibDecoder::new(&bytes[..]), 4_000_000), &mut json).ok()?;
    serde_json::from_slice(&json).ok()
}

pub fn unshare_plan(text: &str) -> Option<Plan> {
    if text.len() > 200_000 { return None }
    let mut p: Plan = match text.find("GAPLEVEL1:") {
        Some(at) => serde_json::from_str(text[at + 10..].trim()).ok()?,
        None => unpack(text, "GAPLEVEL2:")?,
    };
    p.tidy();
    // Which machine won it is for this version of the game to find out.
    p.winner = p.winner.filter(|w| *w < oz_brick::proven::all().len());
    Some(p)
}

pub fn share(b: &Build) -> String {
    format!("GAPWORKS2:{}", pack(&Slim::from(b)))
}

/// Reads shared text; refuses anything damaged, huge or self-overlapping.
pub fn unshare(text: &str) -> Option<Build> {
    if text.len() > 2_000_000 { return None }
    let b: Build = match text.find("GAPWORKS1:") {
        Some(at) => serde_json::from_str(text[at + 10..].trim()).ok()?,
        None => unpack::<Slim>(text, "GAPWORKS2:")?.build()?,
    };
    mended(b)
}

/// A machine with everything left out that is as usual, so that its code stays short.
#[derive(Serialize, Deserialize)]
struct Slim {
    n: String,
    /// Part, where, how it is turned.
    p: Vec<(String, i32, i32, i32, u8)>,
    /// By number: paint, material, finish, stickers, setting; only of parts that differ.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    l: Vec<(u32, oz_brick::build::Part)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    c: Vec<(u32, u32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    r: Vec<oz_brick::build::Rope>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    b: Vec<oz_brick::build::Belt>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    w: Vec<(oz_brick::build::Source, u32, f32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    k: Vec<(u8, oz_brick::control::Channel)>,
}

impl From<&Build> for Slim {
    fn from(b: &Build) -> Self {
        use oz_brick::build::{Belt, Part, Rope, Source};
        // Parts are numbered from one, in order.
        let to = |id: u32| b.index(id).map_or(0, |i| i as u32 + 1);
        let blank = oz_brick::control::blank_channels();
        Slim {
            n: b.name.clone(),
            p: b.parts.iter().map(|p| (p.def().id.to_string(), p.at.x, p.at.y, p.at.z, p.rot)).collect(),
            l: b.parts.iter().enumerate().filter(|(_, p)| Part { id: p.id, ..Part::new(p.kind, p.at, p.orient()) } != **p).map(|(i, p)| (i as u32, p.clone())).collect(),
            c: b.cuts.iter().map(|(a, c)| (to(*a), to(*c))).collect(),
            r: b.ropes.iter().map(|r| Rope { a: to(r.a), b: to(r.b), ..*r }).collect(),
            b: b.belts.iter().map(|r| Belt { a: to(r.a), b: to(r.b) }).collect(),
            w: b.wires.iter().map(|w| (match w.from { Source::Part(p) => Source::Part(to(p)), c => c }, to(w.to), w.gain)).collect(),
            k: b.channels.iter().enumerate().filter(|(i, c)| blank.get(*i) != Some(*c)).map(|(i, c)| (i as u8, c.clone())).collect(),
        }
    }
}

impl Slim {
    fn build(self) -> Option<Build> {
        use oz_brick::build::{Part, Wire};
        let mut b = Build { name: self.n, next: self.p.len() as u32 + 1, cuts: self.c, ropes: self.r, belts: self.b, ..Build::default() };
        for (i, (id, x, y, z, rot)) in self.p.into_iter().enumerate() {
            if rot > 23 { return None }
            b.parts.push(Part { id: i as u32 + 1, ..Part::new(oz_brick::catalog::find(&id)?, bevy::math::IVec3::new(x, y, z), oz_brick::grid::Orient(rot)) });
        }
        for (i, p) in self.l { let q = b.parts.get_mut(i as usize)?; *q = Part { id: q.id, ..p } }
        b.wires = self.w.into_iter().map(|(from, to, gain)| Wire { from, to, gain }).collect();
        for (i, c) in self.k { *b.channels.get_mut(i as usize)? = c }
        Some(b)
    }
}

/// Would this machine still be the same after being saved and loaded? Whatever the workbench makes must be.
#[cfg(test)]
pub fn sound(b: &Build) -> bool {
    let mut again = b.clone();
    again.tidy() && again == *b
}

/// A machine from a file, put right; None if there is no saving it.
fn mended(mut b: Build) -> Option<Build> {
    b.tidy().then_some(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_round_trip_and_bad_values() {
        let mut s = Settings { fov: 9999.0, quality: 77, name: String::new(), ..Settings::default() };
        s.keys.clear();
        s.tidy();
        assert!(s.fov == 75.0 && s.quality == 1 && s.name == "Builder" && s.keys.len() == 20);
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&text).unwrap(), s);
        // Files from older versions simply lack fields.
        assert_eq!(serde_json::from_str::<Settings>("{\"fov\": 50}").unwrap().fov, 50.0);
        assert!(rows().iter().all(|r| r.tab < TABS.len()));
    }

    /// A machine a player sent in, because it did not work: its axles now turn and it drives.
    #[test]
    fn a_players_machine_drives() {
        let code = concat!(
            "GAPWORKS2:eNqlkr1ugzAUhV8lurNT4QsqiLHt0KEdO0Wo4scKKNiOnKaoQrx7rw0mJFRdIqb7+fPxAdODghTefzYyL+tGCWBwhHS3g0LkMgG25RHj9AQZu2HByIwoRfMtDOGEoadkmkbtRxfJRrS4",
            "PheEYjsznlyTrZe6Woj2U3qMf+Jw2l+YpjwgjgeF=nipv7QZmavv1D11SnwjXECMvHrdioeu+lrE+fg583GE8aVp63E0uTd4fjH7VV1wfPl+RlfoRe8R4=NmVytjUNrLiqahs0MPz3WulGghDQbGA8",
            "YfArt4sIsB60HlUtCdT9aG2ytvzydahrePI5AqGzXNL7pTjujK7nnVbUX6SeX0k1DuQL34OhLvjMR1ZLiIfFoG=peUDb8DE8VD",
        );
        let b = unshare(code).expect("the code opens");
        assert_eq!(unshare(&share(&b)).unwrap(), b);
        let mut sim = oz_brick::sim::Sim::new(oz_brick::levels::yard().clone());
        sim.add_machine(b.clone(), 0.0);
        sim.run(0.5);
        let from = sim.receiver_at(0).unwrap();
        let pads = b.channels.iter().filter_map(|c| c.plus.first().copied());
        for c in pads { sim.machines[0].pad.set(c, 1.0) }
        let mut worst = 0.0_f32;
        for _ in 0..240 { sim.step(); worst = worst.max(sim.worst_gap(0).0) }
        let went = sim.receiver_at(0).unwrap() - from;
        // Geared up nine times it is slow to get going, but it goes, and straight.
        assert!(went.x.abs() > 6.0 && went.z.abs() < 2.0, "went {went}");
        assert!(worst < 0.1, "a joint came {worst} apart");
        assert!(sim.is_finite());
    }

    #[test]
    fn rebinding_swaps() {
        let mut s = Settings::default();
        s.set_key(Ctl::LUp, "S");
        assert_eq!((s.key(Ctl::LUp), s.key(Ctl::LDown)), ("S", "W"));
        for (_, k) in DEFAULT_KEYS {
            assert!(oz_input::bind::Bind::parse(k).is_some(), "{k} is not a key");
        }
    }

    #[test]
    fn shared_builds_come_back_and_bad_ones_do_not() {
        let b = oz_brick::proven::all()[0].1.build(40);
        assert_eq!(unshare(&format!("look: {}", share(&b))), Some(b.clone()));
        assert_eq!(unshare("GAPWORKS1:{\"nope\""), None);
        // Machines sent with older versions still open.
        assert_eq!(unshare(&format!("GAPWORKS1:{}", serde_json::to_string(&b).unwrap())), Some(b.clone()));
        // Broken over lines by a chat, with words behind: still the same machine.
        let code = share(&b);
        assert!(code.len() < 600, "{} signs", code.len());
        let lines: Vec<&str> = code.as_bytes().chunks(40).map(|c| std::str::from_utf8(c).unwrap()).collect();
        assert_eq!(unshare(&format!("{}\n try it!", lines.join("\n"))), Some(b.clone()));
        // Cut short or changed: refused, not half a machine.
        for cut in [12, 30, code.len() / 2, code.len() - 9] { assert_eq!(unshare(&code[..cut]), None); }
        for i in (12..code.len()).step_by(7) {
            let mut bad = code.clone().into_bytes();
            bad[i] = if bad[i] == b'A' { b'B' } else { b'A' };
            assert!(unshare(&String::from_utf8(bad).unwrap()).is_none_or(|x| x == b), "changed at {i}");
        }
        // Everything that can be on a machine goes along, for every machine in the game.
        for make in oz_brick::levels::puzzles::answers().iter().map(|a| (a.build)()).chain(oz_brick::fighters::ALL.iter().map(|f| f.build())) {
            let mut b = unshare(&share(&make)).expect("a sound machine");
            b.parts[0].colour = [1, 2, 3];
            b.parts[0].stickers.push(oz_brick::build::Sticker { cell: bevy::math::IVec3::ZERO, dir: bevy::math::IVec3::Y, picture: 3, turn: 1 });
            assert_eq!(unshare(&share(&b)), Some(b));
        }
        let mut wild = b.clone();
        wild.wires[0].from = oz_brick::build::Source::Channel(200);
        assert!(unshare(&share(&wild)).is_some_and(|w| w.wires.len() + 1 == b.wires.len()), "a wire from nowhere is left out");
        let mut twice = b.clone();
        twice.parts.push(twice.parts[0].clone());
        assert_eq!(unshare(&share(&twice)), None);
    }

    #[test]
    fn records_only_improve() {
        let mut s = Story::default();
        assert!(s.open(1) && !s.open(2));
        assert!(s.finish(1, 2, 9.0, 20));
        assert!(!s.finish(1, 1, 12.0, 30));
        assert!(s.finish(1, 1, 5.0, 30));
        let r = s.record(1);
        assert_eq!((r.stars, r.time, r.parts), (2, 5.0, 20));
        assert!(s.open(2) && s.cleared() == 1);
    }

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gapworks-test-{name}-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn names_never_overwrite_each_other_on_disk() {
        let d = folder("names");
        let names = ["Car 1", "car-1", "CAR 1", "con", "COM1", "...", "???", "", "a/b\\c", "../x"];
        for (i, n) in names.iter().enumerate() {
            let mut b = Build { name: n.to_string(), ..Build::default() };
            assert!(write(file_of(&d, n), &b));
            b.next = i as u32 + 50;
            let again = file_of(&d, n);
            assert!(again.starts_with(&d) && again.parent() == Some(d.as_path()), "{again:?}");
            assert!(write(again, &b), "saved once more, in the same place");
        }
        let all: Vec<Build> = files(&d).into_iter().filter_map(read).collect();
        assert_eq!(all.len(), names.len());
        for (i, n) in names.iter().enumerate() { assert!(all.iter().any(|b| b.name == *n && b.next == i as u32 + 50), "{n}") }
        let taken = ["con.json", "com1.json", ".json"];
        assert!(files(&d).iter().all(|f| !taken.contains(&f.file_name().unwrap().to_str().unwrap())));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn damaged_files_cost_as_little_as_can_be() {
        let d = folder("damaged");
        let at = d.join("story1.json");
        let mut s = Story { bench: Some(Build::default()), ..Story::default() };
        s.finish(1, 3, 5.0, 10);
        let text = serde_json::to_string(&s).unwrap();
        // Cut short anywhere, by a full disk or a dead battery: no crash, and the rest is kept aside.
        for n in 0..text.len() {
            fs::write(&at, &text[..n]).unwrap();
            assert!(read::<Story>(at.clone()).is_none());
        }
        assert_eq!(fs::read_to_string(d.join("story1.damaged")).unwrap(), text[..text.len() - 1]);
        fs::write(&at, [0xff, 0xfe, 0x00, 0x80]).unwrap();
        assert!(read::<Story>(at.clone()).is_none());
        // A machine that cannot be read does not take the stars along.
        fs::write(&at, text.replace("\"parts\":[]", "\"parts\":[7]")).unwrap();
        let s = read::<Story>(at).expect("the stars");
        assert!(s.bench.is_none() && s.record(1).stars == 3);
        // Numbers out of range.
        let mut s: Story = serde_json::from_str("{\"levels\":[{\"stars\":250,\"time\":-4}],\"driven\":1e300}").unwrap();
        s.tidy();
        assert_eq!((s.record(1).stars, s.record(1).time, s.driven), (3, 0.0, 0.0));
        let mut s: Settings = serde_json::from_str("{\"paint\":250,\"laps\":0,\"rivals\":200,\"skill\":99,\"last_story\":200,\"camera\":77,\"ui_scale\":1e300,\"name\":\"\\n\",\"keys\":{\"LUp\":\"nonsense\",\"Zap\":\"W\"},\"jobs\":{\"Turn\":[],\"What\":[\"R\",\"R\",\"R\",\"R\"]}}").unwrap();
        s.tidy();
        assert!(s.paint < 8 && (1..=9).contains(&s.laps) && s.rivals <= 7 && s.skill <= 2 && (s.last_story as usize) < SLOTS && (s.camera as usize) < CAMERAS.len() && s.ui_scale <= 1.6 && s.name == "Builder");
        crate::controls::Controls::of(&s);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn the_biggest_machine_there_can_be_is_shared_whole() {
        use oz_brick::{build::{MOST_PARTS, Part, Source, Sticker}, grid::Orient};
        let mut b = Build::default();
        let motor = oz_brick::catalog::kind("motor");
        for i in 0..MOST_PARTS as i32 {
            // Not touching each other, all of them dressed up.
            let mut p = Part::new(motor, bevy::math::IVec3::new(i % 20 * 5 - 50, i / 20 * 5, 0), Orient(0));
            p.colour = [i as u8, (i / 3) as u8, (i * 7) as u8];
            let cell = p.def().cells[0].at;
            for (k, dir) in [bevy::math::IVec3::Y, bevy::math::IVec3::Z, bevy::math::IVec3::NEG_Z].into_iter().enumerate() { p.stickers.push(Sticker { cell, dir, picture: (i as u8).wrapping_mul(k as u8) % 60, turn: 1 }) }
            p.id = b.next;
            b.next += 1;
            b.parts.push(p);
        }
        for i in 1..=MOST_PARTS as u32 { for c in 0..2 { b.toggle_wire(Source::Channel(c), i); } }
        assert!(sound(&b));
        let code = share(&b);
        assert!(code.len() < 60_000, "{}", code.len());
        assert_eq!(unshare(&code), Some(b.clone()));
        let at = b.parts[0].at + bevy::math::IVec3::Z * 9;
        b.parts.push(Part { id: b.next, ..Part::new(motor, at, Orient(0)) });
        assert_eq!(unshare(&share(&b)), None, "one too many");
    }

    #[test]
    fn whatever_is_on_the_clipboard_does_no_harm() {
        let mut l = crate::monkey::Luck(99);
        let code = share(&oz_brick::proven::all()[0].1.build(1));
        let plan = share_plan(&Plan::default());
        for i in 0..3000 {
            let mut t: Vec<u8> = if i % 2 == 0 { code.clone() } else { plan.clone() }.into_bytes();
            for _ in 0..=l.roll(3) {
                let at = l.roll(t.len());
                match l.roll(4) { 0 => { t.truncate(at) } 1 => { t.insert(at, l.roll(128) as u8) } 2 => { t.remove(at); } _ => t[at] = l.roll(128) as u8 }
                if t.is_empty() { break }
            }
            let t = String::from_utf8_lossy(&t);
            if let Some(b) = unshare(&t) { assert!(sound(&b)) }
            unshare_plan(&t);
        }
        for t in ["", "GAPWORKS2:", "GAPWORKS1:", "GAPWORKS1:null", "GAPLEVEL2:A", "GAPWORKS2:é", "GAPWORKS2:GAPWORKS2:"] { assert!(unshare(t).is_none() && unshare_plan(t).is_none(), "{t}") }
        assert!(unshare(&format!("GAPWORKS1:{}", "[".repeat(100_000))).is_none());
    }
}
