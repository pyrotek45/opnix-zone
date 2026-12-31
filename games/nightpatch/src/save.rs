//! What is kept: studios, tapes, recordings and settings. Plain files, each replaced whole so a
//! crash never leaves half of one. Studios are kept by the names on things, so they still open
//! when a later version has moved its knobs about.

use crate::{
    midi::Link,
    people::Style,
    reach,
    studio::{Id, Op, Place, Room, Studio, Thing},
    things::find,
};
use bevy::prelude::*;
use oz_rack::{Tap, reel::{self, Reel}};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::{Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

/// `NIGHTPATCH_HOME` moves everything (tests, pictures, a USB stick).
pub fn home() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("NIGHTPATCH_HOME") {
        return Some(PathBuf::from(home));
    }
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
        .map(|dir| dir.join("opnix-zone").join("nightpatch"))
}

fn write(path: &Path, bytes: &[u8]) -> bool {
    let part = path.with_extension("part");
    let done = path.parent().is_none_or(|dir| fs::create_dir_all(dir).is_ok()) && fs::write(&part, bytes).is_ok() && fs::rename(&part, path).is_ok();
    if !done {
        warn!("could not save {}", path.display());
    }
    done
}

/// How long a name can be here.
const LONG_NAME: usize = 14;

oz_core::named_bytes! {
    /// How much the picture shows.
    pub enum Picture {
        /// No shadows from the lamps.
        Light,
        Good,
        /// The edges of thin things drawn finer, too.
        Everything,
    }
}

#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub name: String,
    pub style: Style,
    /// The code of the studio opened here, kept so friends can use it again, and the last joined.
    pub code: String,
    pub last_code: String,
    pub last_studio: String,
    pub volume: f32,
    pub mouse: f32,
    pub upside_down: bool,
    pub fov: f32,
    #[serde(deserialize_with = "oz_core::named::forgiving")]
    pub quality: Picture,
    /// How much of the window's pixels the world is drawn with: see `picture::SHARP`.
    pub sharp: u8,
    pub buffer: u8,
    pub fullscreen: bool,
    pub ui: f32,
    /// Keeps a recording here too when somebody else presses REC.
    pub keep_takes: bool,
    pub hints: bool,
    /// 1: cables run tidy.
    pub cables: u8,
    pub vsync: bool,
    /// A controller: how fast it looks, upside down or not, how worn its sticks are, how much it shakes.
    pub pad_look: f32,
    pub pad_flip: bool,
    pub pad_dead: f32,
    pub rumble: f32,
    /// Buttons and keys that were given other jobs, as text.
    pub pad_map: String,
    pub key_map: Vec<(String, String)>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { name: "PLAYER".into(), style: Style { body: 6, light: 9, hat: 0 }, code: String::new(), last_code: String::new(), last_studio: String::new(), volume: 0.8, mouse: 1.0, upside_down: false, fov: 68.0, quality: Picture::Good, sharp: 0, buffer: 1, fullscreen: false, ui: 1.0, keep_takes: true, hints: true, cables: 1, vsync: true, pad_look: 1.0, pad_flip: false, pad_dead: 0.12, rumble: 0.7, pad_map: String::new(), key_map: vec![] }
    }
}

impl Settings {
    pub fn load() -> Self {
        let mut s: Self = home().and_then(|h| fs::read(h.join("settings.json")).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        // (Name, volume and window are the same in every game here.)
        if std::env::var_os("NIGHTPATCH_HOME").is_none() {
            let shared = oz_shell::Shared::load();
            s.name = shared.name_or("PLAYER", LONG_NAME);
            (s.volume, s.fullscreen, s.vsync) = (shared.volume, shared.fullscreen, shared.vsync);
        }
        s.style = s.style.fixed();
        s.name = tidy(&s.name);
        let fix = |v: &mut f32, lo: f32, hi: f32, usual: f32| *v = if v.is_finite() { v.clamp(lo, hi) } else { usual };
        fix(&mut s.volume, 0.0, 1.0, 0.8);
        fix(&mut s.mouse, 0.1, 4.0, 1.0);
        fix(&mut s.fov, 45.0, 100.0, 68.0);
        fix(&mut s.ui, 0.6, 2.0, 1.0);
        fix(&mut s.pad_look, 0.2, 3.0, 1.0);
        fix(&mut s.pad_dead, 0.02, 0.5, 0.12);
        fix(&mut s.rumble, 0.0, 1.0, 0.7);
        s.sharp = s.sharp.min(crate::picture::SHARP.len() as u8 - 1);
        s.buffer = s.buffer.min(3);
        s
    }
    pub fn save(&self) {
        if std::env::var_os("NIGHTPATCH_HOME").is_none() {
            let mut shared = oz_shell::Shared::load();
            let was = shared.clone();
            shared.rename(&self.name, "PLAYER", LONG_NAME);
            (shared.volume, shared.fullscreen, shared.vsync) = (self.volume, self.fullscreen, self.vsync);
            if shared != was {
                shared.save();
            }
        }
        if let (Some(h), Ok(b)) = (home(), serde_json::to_vec_pretty(self)) {
            write(&h.join("settings.json"), &b);
        }
    }
}

/// A name fit to be shown.
pub fn tidy(name: &str) -> String {
    let name: String = name.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(14).collect();
    if name.trim().is_empty() { "PLAYER".into() } else { name.trim().to_ascii_uppercase() }
}

// ---- Studios --------------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    name: String,
    bpm: f32,
    room: Room,
    things: Vec<Kept>,
    cables: Vec<Cord>,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    id: Id,
    key: String,
    place: Place,
    color: u8,
    on: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    settings: BTreeMap<String, f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    song: Option<Box<oz_rack::score::Song>>,
}

#[derive(Serialize, Deserialize)]
struct Cord {
    from: Id,
    out: String,
    to: Id,
    into: String,
    color: u8,
}

/// Names for a list in which some come more than once: the second LEVEL is `LEVEL 2nd`.
fn unique<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    names
        .map(|n| {
            let k = seen.entry(n).or_insert(0);
            *k += 1;
            if *k == 1 { n.to_string() } else { format!("{n} ({k})") }
        })
        .collect()
}

fn module(key: &str) -> Option<usize> {
    find(key)?.module()
}

pub fn to_text(s: &Studio) -> String {
    let jack = |id: Id, n: u8, out: bool| {
        let c = &reach::counts()[module(&s.things.get(&id)?.key)?];
        unique(if out { c.outs.iter() } else { c.ins.iter() }.copied()).get(n as usize).cloned()
    };
    let file = File {
        version: 1,
        name: s.name.clone(),
        bpm: s.bpm,
        room: s.room.clone(),
        things: s
            .things
            .iter()
            .map(|(id, t)| {
                let settings = module(&t.key).map(|m| {
                    let params = &reach::counts()[m].params;
                    unique(params.iter().map(|p| p.name.as_str())).into_iter().zip(params).zip(&t.params).filter(|((_, p), v)| **v != p.def).map(|((n, _), v)| (n, *v)).collect()
                });
                Kept { id: *id, key: t.key.clone(), place: t.place, color: t.color, on: t.on, settings: settings.unwrap_or_default(), song: t.shared.as_ref().and_then(|s| s.song()).map(|s| Box::new(s.0.clone())) }
            })
            .collect(),
        cables: s.cables.iter().filter_map(|(to, c)| Some(Cord { from: c.from.0, out: jack(c.from.0, c.from.1, true)?, to: to.0, into: jack(to.0, to.1, false)?, color: c.color })).collect(),
    };
    serde_json::to_string_pretty(&file).unwrap_or_default()
}

/// Whatever of it still makes sense; what does not is left out.
pub fn from_text(text: &str) -> Option<Studio> {
    let file: File = serde_json::from_str(text).ok()?;
    let mut s = Studio { room: file.room.fixed(), bpm: if file.bpm.is_finite() { file.bpm.clamp(20.0, 300.0) } else { 110.0 }, ..Studio::default() };
    s.apply(&Op::Name(file.name));
    // Racks before what is in them.
    let (room, racked): (Vec<_>, Vec<_>) = file.things.into_iter().partition(|t| matches!(t.place, Place::Room { .. }));
    let (tapes, racked): (Vec<_>, Vec<_>) = racked.into_iter().partition(|t| t.key == "tape");
    for k in room.into_iter().chain(racked).chain(tapes) {
        let mut thing = Thing::new(&k.key, k.place);
        (thing.color, thing.on) = (k.color, k.on);
        if let (Some(mut song), Some(shared)) = (k.song, &mut thing.shared) {
            song.rewind();
            shared.what = crate::shared::What::Song(song, Default::default());
        }
        if let Some(m) = module(&k.key) {
            for (n, name) in unique(reach::counts()[m].params.iter().map(|p| p.name.as_str())).iter().enumerate() {
                if let Some(v) = k.settings.get(name) {
                    thing.params[n] = *v;
                }
            }
        }
        s.apply(&Op::Add { id: k.id, thing });
    }
    for c in file.cables {
        let find = |id: Id, name: &str, out: bool| {
            let k = &reach::counts()[module(&s.things.get(&id)?.key)?];
            unique(if out { k.outs.iter() } else { k.ins.iter() }.copied()).iter().position(|n| n == name).map(|n| n as u8)
        };
        if let (Some(a), Some(b)) = (find(c.from, &c.out, true), find(c.to, &c.into, false)) {
            s.apply(&Op::Plug { from: (c.from, a), to: (c.to, b), color: c.color });
        }
    }
    Some(s)
}

fn studios() -> Option<PathBuf> {
    Some(home()?.join("studios"))
}

/// The saved studios: file name, name, and how long ago, newest first.
pub fn list() -> Vec<(String, String)> {
    let Some(files) = studios().and_then(|d| fs::read_dir(d).ok()) else { return vec![] };
    let mut all: Vec<_> = files
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "json"))
        .filter_map(|f| {
            let when = f.metadata().ok()?.modified().ok()?;
            let slug = f.path().file_stem()?.to_str()?.to_string();
            let name = fs::read_to_string(f.path()).ok().and_then(|t| Some(serde_json::from_str::<serde_json::Value>(&t).ok()?.get("name")?.as_str()?.to_string()))?;
            Some((when, slug, name))
        })
        .collect();
    all.sort_by_key(|(when, ..)| std::cmp::Reverse(*when));
    all.into_iter().map(|(_, slug, name)| (slug, name)).collect()
}

fn good(slug: &str) -> bool {
    !slug.is_empty() && slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A file name nobody has yet.
pub fn new_slug(name: &str) -> String {
    let base: String = name.to_ascii_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let base = if base.trim_matches('-').is_empty() { "studio" } else { base.trim_matches('-') };
    let taken = |s: &str| studios().is_some_and(|d| d.join(format!("{s}.json")).exists());
    if !taken(base) {
        return base.into();
    }
    (2..).map(|n| format!("{base}-{n}")).find(|s| !taken(s)).unwrap_or_else(|| base.into())
}

pub fn store(slug: &str, studio: &Studio) -> bool {
    good(slug) && studios().is_some_and(|d| write(&d.join(format!("{slug}.json")), to_text(studio).as_bytes()))
}

pub fn open(slug: &str) -> Option<Studio> {
    if !good(slug) {
        return None;
    }
    from_text(&fs::read_to_string(studios()?.join(format!("{slug}.json"))).ok()?)
}

/// What controllers are linked to in a studio.
pub fn store_links(slug: &str, links: &[Link]) {
    if let (true, Some(path)) = (good(slug), studios().map(|d| d.join(format!("{slug}.midi")))) && (!links.is_empty() || path.exists()) {
        write(&path, &serde_json::to_vec(links).unwrap_or_default());
    }
}

pub fn open_links(slug: &str) -> Vec<Link> {
    if !good(slug) {
        return vec![];
    }
    studios().and_then(|d| fs::read(d.join(format!("{slug}.midi"))).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Not gone for good: put aside, under another ending.
pub fn bin(slug: &str) {
    if let (true, Some(d)) = (good(slug), studios()) {
        for end in ["json", "tapes", "midi"] {
            let _ = fs::rename(d.join(format!("{slug}.{end}")), d.join(format!("{slug}.{end}.deleted")));
        }
    }
}

// ---- Tapes ----------------------------------------------------------------------------------

/// Everything recorded on machines in the studio: which one, which track, four bits a sample.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Tape {
    pub id: Id,
    pub track: u8,
    pub from: u32,
    pub rate: u32,
    pub bytes: Vec<u8>,
}

/// A machine's tape in pieces of a few seconds, ready to send or keep.
pub fn pieces(id: Id, r: &Reel) -> Vec<Tape> {
    let long = r.rate as usize * 4;
    (0..r.tracks).flat_map(|t| r.copy(t).chunks(long).enumerate().map(|(n, c)| Tape { id, track: t as u8, from: (n * long) as u32, rate: r.rate, bytes: reel::pack(c) }).collect::<Vec<_>>()).collect()
}

/// Puts a piece back, at whatever speed this computer's sound runs.
pub fn wind(r: &Reel, t: &Tape) {
    let samples = reel::unpack(&t.bytes);
    if t.track as usize >= r.tracks || t.rate == 0 || t.rate > 400_000 {
        return;
    }
    if t.rate == r.rate {
        r.fill(t.track as usize, t.from as usize, &samples);
        return;
    }
    let k = r.rate as f64 / t.rate as f64;
    let n = (samples.len() as f64 * k) as usize;
    let out: Vec<i16> = (0..n)
        .map(|i| {
            let x = i as f64 / k;
            let a = samples.get(x as usize).copied().unwrap_or(0) as f64;
            let b = samples.get(x as usize + 1).copied().unwrap_or(a as i16) as f64;
            (a + (b - a) * x.fract()) as i16
        })
        .collect();
    r.fill(t.track as usize, (t.from as f64 * k) as usize, &out);
}

/// Keeps the tapes, on a thread of its own: there can be minutes of them.
pub fn store_tapes(slug: &str, reels: Vec<(Id, Arc<Reel>)>) -> Option<std::thread::JoinHandle<()>> {
    let path = studios()?.join(format!("{slug}.tapes"));
    if !good(slug) || reels.is_empty() && !path.exists() {
        return None;
    }
    Some(std::thread::spawn(move || {
        let all: Vec<Tape> = reels.iter().flat_map(|(id, r)| pieces(*id, r)).collect();
        if let Ok(bytes) = bincode::serialize(&all) {
            // (Only when something is different: disks wear out.)
            if fs::read(&path).ok().as_ref() != Some(&bytes) {
                write(&path, &bytes);
            }
        }
    }))
}

pub fn open_tapes(slug: &str) -> Vec<Tape> {
    if !good(slug) {
        return vec![];
    }
    studios().and_then(|d| fs::read(d.join(format!("{slug}.tapes"))).ok()).and_then(|b| bincode::deserialize(&b).ok()).unwrap_or_default()
}

// ---- Recordings -----------------------------------------------------------------------------

/// Year, month, day, hour, minute, second of this moment, in Greenwich.
fn now() -> [u64; 6] {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, s) = (t / 86_400, t % 86_400);
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    [yoe + era * 400 + (m <= 2) as u64, m, doy - (153 * mp + 2) / 5 + 1, s / 3600, s / 60 % 60, s % 60]
}

pub fn stamp() -> String {
    let [y, m, d, h, min, s] = now();
    format!("{y}-{m:02}-{d:02}-{h:02}{min:02}{s:02}")
}

pub fn recordings() -> Option<PathBuf> {
    Some(home()?.join("recordings"))
}

/// The takes there are, newest first: where, what they are called and how many seconds.
pub fn takes() -> Vec<(String, String, f32)> {
    let Some(files) = recordings().and_then(|d| fs::read_dir(d).ok()) else { return vec![] };
    let mut all: Vec<_> = files
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "wav"))
        .filter_map(|f| {
            let meta = f.metadata().ok()?;
            let mut head = [0; 44];
            std::io::Read::read_exact(&mut fs::File::open(f.path()).ok()?, &mut head).ok()?;
            let rate = u32::from_le_bytes([head[24], head[25], head[26], head[27]]).max(1);
            Some((meta.modified().ok()?, f.path().to_string_lossy().into_owned(), f.path().file_stem()?.to_string_lossy().into_owned(), meta.len().saturating_sub(44) as f32 / 6.0 / rate as f32))
        })
        .collect();
    all.sort_by_key(|t| std::cmp::Reverse(t.0));
    all.into_iter().map(|(_, path, name, secs)| (path, name, secs)).collect()
}

/// A take, ready to be played at this rate: left and right by turns.
pub fn hear_take(path: &str, rate: f32) -> Option<Arc<[f32]>> {
    let bytes = fs::read(path).ok()?;
    let head = bytes.get(..44)?;
    let was = u32::from_le_bytes([head[24], head[25], head[26], head[27]]).clamp(8000, 400_000) as f32;
    let at = |frame: usize, side: usize| {
        let n = 44 + frame * 6 + side * 3;
        bytes.get(n..n + 3).map_or(0.0, |b| i32::from_le_bytes([0, b[0], b[1], b[2]]) as f32 / 2_147_483_648.0)
    };
    let frames = ((bytes.len() - 44) / 6) as f32 * rate / was;
    let k = was / rate;
    Some((0..frames as usize).flat_map(|n| { let x = n as f64 * k as f64; let (i, f) = (x as usize, x.fract() as f32); [0, 1].map(|side| at(i, side) * (1.0 - f) + at(i + 1, side) * f) }).collect())
}

/// A take onto the first two tracks of a cassette, from its start.
pub fn onto_tape(r: &Reel, both: &[f32]) {
    for side in 0..2 {
        let one: Vec<i16> = both.iter().skip(side).step_by(2).take(r.frames).map(|v| (v.clamp(-1.0, 1.0) * TAPE * 32767.0) as i16).collect();
        r.fill(side, 0, &one);
    }
}

/// How loud a full recording is on tape: as loud as the machines like it.
const TAPE: f32 = 0.5;

/// What is on a cassette as a file with the recordings. The third and fourth track, if used, are
/// mixed in on both sides.
pub fn from_tape(r: &Reel, name: &str) -> bool {
    let tracks: Vec<Vec<i16>> = (0..r.tracks).map(|t| r.copy(t)).collect();
    let long = tracks.iter().map(Vec::len).max().unwrap_or(0);
    let at = |t: usize, n: usize| tracks.get(t).and_then(|t| t.get(n)).map_or(0.0, |v| *v as f32 / 32767.0 / TAPE);
    let both: Vec<f32> = (0..long).flat_map(|n| { let mid = (at(2, n) + at(3, n)) * 0.7; [(at(0, n) + mid).clamp(-1.0, 1.0), (at(1, n) + mid).clamp(-1.0, 1.0)] }).collect();
    let Some(dir) = recordings() else { return false };
    let name: String = name.to_ascii_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    fs::create_dir_all(&dir).is_ok() && fs::write(dir.join(format!("{}-{}.wav", name.trim_matches('-'), stamp())), wav(&both, r.rate)).is_ok()
}

/// The longest take: half an hour.
const LONGEST: u32 = 30 * 60;

/// Begins a recording: where it will be, and what the sound is poured into. Writing happens on a
/// thread of its own; the sound never waits for the disk.
pub fn take(studio: &str, rate: u32) -> Option<(String, Tap)> {
    let dir = recordings()?;
    fs::create_dir_all(&dir).ok()?;
    let name: String = studio.to_ascii_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let path = dir.join(format!("{}-{}.wav", name.trim_matches('-'), stamp()));
    let mut file = fs::File::create(&path).ok()?;
    file.write_all(&wav(&[], rate)).ok()?;
    let (mut tx, mut rx) = rtrb::RingBuffer::<[f32; 2]>::new(rate as usize * 4);
    std::thread::spawn(move || {
        let mut frames = 0u32;
        let mut out = Vec::new();
        loop {
            let over = rx.is_abandoned();
            out.clear();
            while let Ok(v) = rx.pop() {
                if frames < LONGEST * rate {
                    frames += 1;
                    for x in v {
                        out.extend(&(((x.clamp(-1.0, 1.0)) * 8_388_607.0) as i32).to_le_bytes()[..3]);
                    }
                }
            }
            let bytes = frames * 6;
            // The head says how much there is, always: pull the plug and the file still plays.
            let done = file.write_all(&out).is_ok()
                && file.seek(SeekFrom::Start(4)).is_ok()
                && file.write_all(&(36 + bytes).to_le_bytes()).is_ok()
                && file.seek(SeekFrom::Start(40)).is_ok()
                && file.write_all(&bytes.to_le_bytes()).is_ok()
                && file.seek(SeekFrom::End(0)).is_ok();
            if over || !done {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    });
    let shown = path.to_string_lossy().into_owned();
    Some((shown, Box::new(move |l, r| {
        // (Full means the disk is far behind: nothing to be done about it here.)
        let _ = tx.push([l, r]);
    })))
}

/// Stereo sound as a file any program opens: 24 bits.
pub fn wav(both: &[f32], rate: u32) -> Vec<u8> {
    let bytes = both.len() as u32 * 3;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * 6).to_le_bytes());
    out.extend(6u16.to_le_bytes());
    out.extend(24u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    for v in both {
        out.extend(&((v.clamp(-1.0, 1.0) * 8_388_607.0) as i32).to_le_bytes()[..3]);
    }
    out
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_studio_comes_back_as_it_was() {
        let s = Studio { playing: false, ..crate::starts::night() };
        assert_eq!(from_text(&to_text(&s)).unwrap(), s);
    }

    #[test]
    fn a_broken_file_costs_only_what_is_broken() {
        let s = crate::starts::night();
        let text = to_text(&s).replace("\"euclid\"", "\"never-heard-of-it\"").replace("\"TUNE\"", "\"NO SUCH KNOB\"");
        let t = from_text(&text).unwrap();
        assert_eq!(t.things.len(), s.things.len() - 1);
        assert!(t.cables.len() < s.cables.len() && t.cables.len() + 8 > s.cables.len());
        assert!(from_text("{ nonsense").is_none());
    }

    #[test]
    fn tape_keeps_its_place_and_its_pitch() {
        let a = Reel::new(4, 10.0, 48_000.0);
        let tone = |r: f32| -> Vec<i16> { (0..(r * 9.0) as usize).map(|k| ((k as f32 / r * 440.0 * std::f32::consts::TAU).sin() * 12_000.0) as i16).collect() };
        a.fill(1, 0, &tone(48_000.0));
        let b = Reel::new(4, 10.0, 44_100.0);
        for p in pieces(5, &a) {
            wind(&b, &p);
        }
        let (want, got) = (tone(44_100.0), b.copy(1));
        let off = want.iter().zip(&got).skip(2000).step_by(97).map(|(a, b)| (*a as f32 - *b as f32).abs()).sum::<f32>() / (want.len() / 97) as f32;
        assert!(got.len() + 200 > want.len() && off < 900.0, "off by {off} of 12000");
        assert!(b.copy(0).is_empty());
    }

    #[test]
    fn dates_are_dates() {
        let [y, m, d, ..] = now();
        assert!((2024..2200).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d));
    }
}
