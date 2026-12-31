//! What is kept between sessions: settings, times, relics, ghosts and your own levels. Plain
//! files in the settings folder, each replaced whole so a crash never leaves half of one.

use crate::race::Handling;
use crate::{
    campaign::{self, LEVELS_PER_WORLD, Medal},
    controls::Do,
    level::Level,
    options::SETTINGS,
};
use bevy::prelude::*;
use oz_input::{actions::{Action, ActionMap}, stick::Tuning};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

/// `SLIPSTONE_HOME` moves everything (tests, screenshots, a USB stick).
pub fn home() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("SLIPSTONE_HOME") {
        return Some(PathBuf::from(home));
    }
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
        .map(|dir| dir.join("opnix-zone").join("slipstone"))
}

/// Letters in a name.
const NAME: usize = 12;

/// Name, volume and window are the same in every game, but not in a folder set apart for a test.
fn shares() -> bool {
    std::env::var_os("SLIPSTONE_HOME").is_none()
}

fn write(path: &Path, bytes: &[u8]) -> bool {
    let part = path.with_extension("part");
    let done = path.parent().is_none_or(|dir| fs::create_dir_all(dir).is_ok()) && fs::write(&part, bytes).is_ok() && fs::rename(&part, path).is_ok();
    if !done {
        warn!("could not save {}", path.display());
    }
    done
}

#[derive(Resource, Clone, PartialEq)]
pub struct Settings {
    pub name: String,
    /// The code of the room opened here, kept so friends can use it again, and the last one joined.
    pub room_code: String,
    pub last_room: String,
    /// Over everything, and the same in every game.
    pub volume: f32,
    pub sound: f32,
    pub music: f32,
    /// 0 the level's own, 1 shuffled, from 2 on that one always.
    pub song: u8,
    pub show_song: bool,
    pub rumble: f32,
    pub camera_speed: f32,
    /// 0 = the camera never turns by itself.
    pub camera_assist: f32,
    pub camera_distance: f32,
    pub fov: f32,
    pub shake: f32,
    /// 0 low, 1 medium, 2 high.
    /// 0 lowest to 3 high.
    pub quality: u8,
    /// The 3D picture's size against the window's.
    pub sharpness: f32,
    /// Fewer pixels for the world while it does not run smoothly.
    pub auto_detail: bool,
    pub fullscreen: bool,
    pub vsync: bool,
    pub ghost: bool,
    pub house_ghost: bool,
    pub show_splits: bool,
    pub show_tips: bool,
    pub hardcore: bool,
    /// Which of [`Handling`]: see [`Settings::handling`].
    pub handling: u8,
    pub feel_weight: f32,
    pub feel_push: f32,
    pub feel_stop: f32,
    pub feel_air: f32,
    pub feel_grip: f32,
    /// Endless runs, as in [`crate::endless`].
    pub run_style: u8,
    pub run_grade: u8,
    pub run_falls: u8,
    pub run_chase: u8,
    pub run_look: u8,
    pub run_rules: u8,
    pub run_seed: u8,
    /// Hits, leans and slow moments of the camera.
    pub juice: f32,
    pub outline: f32,
    pub marble_light: bool,
    pub landing_ring: bool,
    pub show_trails: bool,
    pub brightness: f32,
    pub bloom: f32,
    pub color: f32,
    pub particles: f32,
    pub weather: bool,
    pub shadows: bool,
    pub camera_height: f32,
    pub hud_size: f32,
    pub show_speed: bool,
    /// 0 km/h, 1 mph, 2 m/s.
    pub units: u8,
    pub show_medals: bool,
    pub show_fps: bool,
    pub show_names: bool,
    pub show_board: bool,
    pub show_talk: bool,
    pub rolling: f32,
    pub quiet_away: bool,
    /// The camera stick: how fast, and which way round.
    pub look_x: f32,
    pub look_y: f32,
    pub swap_x: bool,
    pub swap_y: bool,
    /// 0: turns the moment the stick does. 1: starts and stops gently.
    pub look_smooth: f32,
    pub look_deadzone: f32,
    pub look_curve: f32,
    pub swap_sticks: bool,
    pub mouse_swap_x: bool,
    pub mouse_swap_y: bool,
    /// The middle button in the editor: 0 turns the view as in Godot, 1 slides it as in Unity.
    pub edit_mouse: u8,
    /// The camera buttons: 0 turn while held, 1 an eighth at a time, 2 a quarter.
    pub swing: u8,
    pub swing_speed: f32,
    /// Seconds after looking before the camera follows again.
    pub follow_after: f32,
    pub levels_out: bool,
    /// The editor's button guide: 0 off, 1 a line, 2 all of it.
    pub edit_guide: u8,
    pub marbles: [u8; 4],
    pub trails: [u8; 4],
    pub tuning: Tuning,
    pub controls: ActionMap<Do>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            name: "PLAYER".into(),
            room_code: String::new(),
            last_room: String::new(),
            volume: 0.8,
            sound: 0.8,
            music: 0.6,
            song: 0,
            show_song: true,
            rumble: 0.7,
            camera_speed: 1.0,
            camera_assist: 0.7,
            camera_distance: 1.0,
            fov: 75.0,
            shake: 1.0,
            quality: 3,
            sharpness: 1.0,
            auto_detail: true,
            fullscreen: false,
            vsync: true,
            ghost: true,
            house_ghost: false,
            show_splits: true,
            show_tips: true,
            hardcore: false,
            handling: 0,
            feel_weight: 1.0,
            feel_push: 1.0,
            feel_stop: 1.0,
            feel_air: 1.0,
            feel_grip: 1.0,
            run_style: 0,
            run_grade: 1,
            run_falls: 1,
            run_chase: 1,
            run_look: 0,
            run_rules: 0,
            run_seed: 0,
            juice: 1.0,
            outline: 0.3,
            marble_light: true,
            landing_ring: true,
            show_trails: true,
            brightness: 1.0,
            bloom: 1.0,
            color: 1.0,
            particles: 1.0,
            weather: true,
            shadows: true,
            camera_height: 1.0,
            hud_size: 1.0,
            show_speed: true,
            units: 0,
            show_medals: true,
            show_fps: false,
            show_names: true,
            show_board: true,
            show_talk: true,
            rolling: 0.8,
            quiet_away: true,
            look_x: 1.0,
            look_y: 1.0,
            swap_x: false,
            swap_y: false,
            look_smooth: 0.0,
            look_deadzone: 0.12,
            look_curve: 0.35,
            swap_sticks: false,
            mouse_swap_x: false,
            mouse_swap_y: false,
            edit_mouse: 0,
            swing: 0,
            swing_speed: 1.0,
            follow_after: 0.9,
            levels_out: true,
            edit_guide: 2,
            marbles: [0, 1, 2, 1],
            trails: [1, 1, 1, 1],
            tuning: Tuning::default(),
            controls: ActionMap::default(),
        }
    }
}

impl Settings {
    /// How marbles are to roll.
    pub fn handling(&self) -> Handling {
        Handling::try_from(self.handling).unwrap_or_default()
    }

    /// The marble each seat rolls: its own choice, unless someone before it has the same one.
    /// (Whoever is told apart from nobody else gets another on loan.)
    pub fn worn(&self) -> [u8; 4] {
        let mut worn = self.marbles;
        for seat in 1..worn.len() {
            if worn[..seat].contains(&worn[seat]) {
                worn[seat] = (0..crate::marbles::DESIGNS.len() as u8).find(|d| !worn[..seat].contains(d) && !self.marbles.contains(d)).unwrap_or(worn[seat]);
            }
        }
        worn
    }

    pub fn load() -> Self {
        let mut s = Self::read(&home().and_then(|h| fs::read_to_string(h.join("settings.txt")).ok()).unwrap_or_default());
        if shares() {
            let shared = oz_shell::Shared::load();
            s.name = shared.name_or(&Self::default().name, NAME);
            (s.volume, s.fullscreen, s.vsync) = (shared.volume, shared.fullscreen, shared.vsync);
        }
        s
    }

    fn read(text: &str) -> Self {
        let mut s = Self::default();
        let mut version = 1;
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let four = || {
                let mut out = [0u8; 4];
                out.iter_mut().zip(value.split(',')).for_each(|(o, v)| *o = v.parse().unwrap_or(0));
                out
            };
            match key {
                "version" => version = value.parse().unwrap_or(1),
                "name" => s.name = value.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(NAME).collect(),
                "room_code" => s.room_code = value.trim().into(),
                "last_room" => s.last_room = value.trim().into(),
                "marbles" => s.marbles = four(),
                "trails" => s.trails = four(),
                _ => match SETTINGS.iter().find(|o| o.id == key) {
                    Some(o) => o.load(&mut s, value),
                    None => s.controls.load_line(key, value),
                },
            }
        }
        if version < 2 && !text.is_empty() {
            // One build had a slower, softer camera to begin with, and the stick's speed apart
            // from the mouse's. What was never touched goes back to how it felt before.
            // (A lower quality has been put below the others since.)
            if text.contains("\nquality=") {
                s.quality += 1;
            }
            let plain = Self::default();
            if (s.look_smooth - 0.3).abs() < 0.01 { s.look_smooth = plain.look_smooth }
            if (s.follow_after - 1.2).abs() < 0.01 { s.follow_after = plain.follow_after }
            for speed in [&mut s.look_x, &mut s.look_y] {
                if *speed == 1.0 { *speed = s.camera_speed }
            }
        }
        if version < 3 {
            // The editor has the keys of other editors now. What was never touched moves along.
            for (action, old) in [("grab", "F -none-"), ("delete", "DELETE X"), ("turn", "R -none-"), ("raise", "E -none-"), ("lower", "Q -none-"), ("pick", "C MOUSE3"), ("undo", "Z -none-"), ("redo", "Y -none-"), ("test", "T F5")] {
                let mut was = ActionMap::<Do>::default();
                was.load_line(&format!("key.{action}"), old);
                let Some(a) = Do::ALL.iter().copied().find(|a| a.id() == action) else { continue };
                if (0..2).all(|slot| s.controls.key(a, slot) == was.key(a, slot)) {
                    let new = [0, 1].map(|slot| Self::default().controls.key(a, slot).map_or("-none-".into(), |k| k.name())).join(" ");
                    s.controls.load_line(&format!("key.{action}"), &new);
                }
            }
        }
        s
    }

    pub fn save(&self) {
        let Some(path) = home().map(|h| h.join("settings.txt")) else { return };
        if shares() {
            let mut shared = oz_shell::Shared::load();
            shared.rename(&self.name, &Self::default().name, NAME);
            (shared.volume, shared.fullscreen, shared.vsync) = (self.volume, self.fullscreen, self.vsync);
            shared.save();
        }
        let four = |a: &[u8; 4]| a.map(|n| n.to_string()).join(",");
        let knobs: String = SETTINGS.iter().map(|o| format!("{}={}\n", o.id, (o.get)(self))).collect();
        let text = format!("version=3\nname={}\nroom_code={}\nlast_room={}\n{knobs}marbles={}\ntrails={}\n{}", self.name, self.room_code, self.last_room, four(&self.marbles), four(&self.trails), self.controls.save_lines());
        write(&path, text.as_bytes());
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    /// Milliseconds, 0 = never finished.
    pub best: u32,
    pub splits: Vec<u32>,
    /// The five fastest runs.
    pub top: Vec<u32>,
    pub relic: bool,
    pub plays: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub medals: u32,
    pub golds: u32,
    pub platinums: u32,
    pub relics: u32,
    /// Levels finished, by world.
    pub worlds: [u32; 5],
}

#[derive(Resource, Clone, Default, PartialEq, Debug)]
pub struct Profile {
    pub records: HashMap<String, Record>,
    pub marathons: [u32; 5],
    /// Metres reached on endless runs, by the kind of run.
    pub runs: HashMap<String, u32>,
    pub falls: u32,
    pub metres: f64,
    pub wins: u32,
    pub built: u32,
    /// Unlocks already shown.
    pub seen: Vec<String>,
}

/// Campaign levels go by name; anyone else's by what is in it.
pub fn key(level: &Level, campaign: bool) -> String {
    let slug: String = level.name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    if campaign {
        return slug;
    }
    // (Not the par or the author: beating your own level must not make it another level.)
    let bare = Level { par: 0, author: String::new(), ..level.clone() };
    let hash = bare.to_bytes().iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3));
    format!("own-{hash:016x}")
}

/// Where the times of marbles with powers go: they are not the plain ones' to beat.
pub fn powered(key: &str) -> String {
    format!("pow-{key}")
}

/// And of marbles set up by the player: no medals there.
pub fn felt(key: &str) -> String {
    format!("feel-{key}")
}

impl Profile {
    pub fn load() -> Self {
        let text = home().and_then(|h| fs::read_to_string(h.join("profile.txt")).ok()).unwrap_or_default();
        Self::read(&text)
    }

    fn read(text: &str) -> Self {
        let mut p = Self::default();
        let list = |s: &str| -> Vec<u32> { s.split(',').filter_map(|n| n.parse().ok()).collect() };
        for line in text.lines() {
            let words: Vec<&str> = line.split(' ').collect();
            let n = |i: usize| words.get(i).and_then(|w| w.parse::<u32>().ok()).unwrap_or(0);
            match words[0] {
                "level" if words.len() >= 7 => {
                    p.records.insert(words[1].into(), Record { best: n(2), plays: n(3), relic: words[4] == "relic", splits: list(words[5]), top: list(words[6]) });
                }
                "marathons" => p.marathons.iter_mut().zip(1..).for_each(|(m, i)| *m = n(i)),
                "falls" => p.falls = n(1),
                "metres" => p.metres = words.get(1).and_then(|w| w.parse().ok()).unwrap_or(0.0),
                "run" if words.len() == 3 => {
                    p.runs.insert(words[1].into(), n(2));
                }
                "wins" => p.wins = n(1),
                "built" => p.built = n(1),
                "seen" => p.seen = words[1..].iter().map(ToString::to_string).collect(),
                _ => {}
            }
        }
        p
    }

    fn text(&self) -> String {
        let list = |v: &[u32]| if v.is_empty() { "-".into() } else { v.iter().map(ToString::to_string).collect::<Vec<_>>().join(",") };
        let mut out = format!("falls {}\nmetres {}\nwins {}\nbuilt {}\nmarathons {}\nseen {}\n", self.falls, self.metres, self.wins, self.built, self.marathons.map(|m| m.to_string()).join(" "), self.seen.join(" "));
        let mut runs: Vec<_> = self.runs.iter().collect();
        runs.sort();
        for (key, metres) in runs {
            out += &format!("run {key} {metres}\n");
        }
        let mut keys: Vec<_> = self.records.iter().collect();
        keys.sort_by_key(|k| k.0.clone());
        for (key, r) in keys {
            out += &format!("level {key} {} {} {} {} {}\n", r.best, r.plays, if r.relic { "relic" } else { "-" }, list(&r.splits), list(&r.top));
        }
        out
    }

    pub fn save(&self) {
        if let Some(home) = home() {
            write(&home.join("profile.txt"), self.text().as_bytes());
        }
    }

    pub fn far(&self, key: &str) -> u32 {
        self.runs.get(key).copied().unwrap_or(0)
    }

    /// Enters an endless run; true if it is the longest of its kind.
    pub fn went(&mut self, key: &str, metres: u32) -> bool {
        let best = self.runs.entry(key.into()).or_default();
        let new = metres > *best;
        *best = metres.max(*best);
        new
    }

    pub fn record(&self, key: &str) -> Record {
        self.records.get(key).cloned().unwrap_or_default()
    }

    pub fn medal(&self, index: usize) -> Option<Medal> {
        self.medal_of(&campaign::all()[index].level)
    }

    /// The better of plain and with powers, which stop at gold.
    pub fn medal_of(&self, level: &Level) -> Option<Medal> {
        let k = key(level, true);
        let earned = |k: &str| self.records.get(k).filter(|r| r.best > 0).and_then(|r| Medal::earned(r.best, level.par));
        earned(&k).max(earned(&powered(&k)).map(|m| m.min(Medal::Gold)))
    }

    pub fn tally(&self) -> Tally {
        let mut t = Tally::default();
        for (i, entry) in campaign::all().iter().enumerate() {
            let k = key(&entry.level, true);
            let both = [self.records.get(&k), self.records.get(&powered(&k)), self.records.get(&felt(&k))];
            t.relics += both.iter().flatten().any(|r| r.relic) as u32;
            if both.iter().flatten().all(|r| r.best == 0) {
                continue;
            }
            t.worlds[i / LEVELS_PER_WORLD] += 1;
            if let Some(medal) = self.medal_of(&entry.level) {
                t.medals += medal as u32 + 1;
                t.golds += (medal >= Medal::Gold) as u32;
                t.platinums += (medal == Medal::Platinum) as u32;
            }
        }
        t
    }

    pub fn world_open(&self, world: usize) -> bool {
        std::env::var_os("SLIPSTONE_UNLOCK").is_some() || self.tally().medals >= campaign::WORLDS[world].medals
    }

    /// A world's levels open one after another, two ahead of the last one finished.
    pub fn level_open(&self, index: usize) -> bool {
        let (world, n) = (index / LEVELS_PER_WORLD, index % LEVELS_PER_WORLD);
        self.world_open(world) && (std::env::var_os("SLIPSTONE_UNLOCK").is_some() || n < 3 || self.tally().worlds[world] as usize + 2 >= n)
    }

    /// Enters a finished run; true if it is a new best.
    pub fn enter(&mut self, key: &str, ms: u32, splits: Vec<u32>, relic: bool) -> bool {
        let r = self.records.entry(key.into()).or_default();
        r.plays += 1;
        r.relic |= relic;
        r.top.push(ms);
        r.top.sort();
        r.top.dedup();
        r.top.truncate(5);
        let best = r.best == 0 || ms < r.best;
        if best {
            r.best = ms;
            r.splits = splits;
        }
        best
    }
}

// ---- Ghosts -------------------------------------------------------------------------------

pub fn save_ghost(key: &str, track: &[Vec3]) {
    let Some(home) = home() else { return };
    // A sixty-fourth of a metre is plenty.
    let bytes: Vec<u8> = track.iter().flat_map(|p| p.to_array()).flat_map(|c| ((c * 64.0) as i32).to_le_bytes()).collect();
    write(&home.join("ghosts").join(format!("{key}.ghost")), &bytes);
}

pub fn load_ghost(key: &str) -> Option<Vec<Vec3>> {
    let bytes = fs::read(home()?.join("ghosts").join(format!("{key}.ghost"))).ok()?;
    let n: Vec<f32> = bytes.chunks_exact(4).map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f32 / 64.0).collect();
    Some(n.chunks_exact(3).map(|c| Vec3::new(c[0], c[1], c[2])).collect())
}

// ---- Own levels ---------------------------------------------------------------------------

fn workshop() -> Option<PathBuf> {
    Some(home()?.join("levels"))
}

/// Your levels, last changed first, with their file names.
pub fn own_levels() -> Vec<(String, Level)> {
    let mut found: Vec<_> = workshop()
        .and_then(|dir| fs::read_dir(dir).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "slip"))
        .filter_map(|f| {
            let level = Level::from_text(&fs::read_to_string(f.path()).ok()?)?;
            let when = f.metadata().and_then(|m| m.modified()).ok()?;
            Some((when, f.path().file_stem()?.to_str()?.to_string(), level))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().map(|(_, file, level)| (file, level)).collect()
}

pub fn new_file() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    format!("level-{now}")
}

pub fn save_level(file: &str, level: &Level) -> bool {
    workshop().is_some_and(|dir| write(&dir.join(format!("{file}.slip")), level.to_text().as_bytes()))
}

/// Moved aside, not erased: a slip of the thumb should not cost an evening's work.
pub fn delete_level(file: &str) {
    if let Some(dir) = workshop() {
        let _ = fs::rename(dir.join(format!("{file}.slip")), dir.join(format!("{file}.deleted")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_shares_a_marble_on_one_screen() {
        let mut s = Settings::default();
        assert_eq!(s.worn(), [0, 1, 2, 3]);
        s.marbles = [5, 5, 5, 0];
        assert_eq!(s.worn(), [5, 1, 2, 0]);
        s.marbles = [9, 8, 7, 6];
        assert_eq!(s.worn(), s.marbles);
    }

    #[test]
    fn the_first_camera_comes_back_but_what_was_chosen_stays() {
        let old = Settings::read("camera_speed=1.5\nlook_x=1\nlook_y=0.6\nlook_smooth=0.3\nfollow_after=1.2\n");
        assert_eq!((old.look_x, old.look_y, old.look_smooth, old.follow_after), (1.5, 0.6, 0.0, 0.9));
        let keys = Settings::read("version=2\nkey.grab=F -none-\nkey.pick=C MOUSE3\nkey.turn=J -none-\n").controls;
        assert_eq!([Do::Grab, Do::Pick, Do::Turn, Do::Focus].map(|a| keys.key(a, 0).map(|k| k.name())), ["G", "C", "J", "F"].map(|k| Some(k.to_string())));
        assert_eq!(keys.key(Do::Pick, 1), None);
        let new = Settings::read("version=2\nlook_smooth=0.3\nlook_x=1\ncamera_speed=1.5\n");
        assert_eq!((new.look_smooth, new.look_x), (0.3, 1.0));
        // Untouched sliders are the standard marble.
        assert!(crate::natures::Nature::own_feel(&new).plain());
    }

    #[test]
    fn only_the_standard_marble_earns_everything() {
        let par = campaign::all()[0].level.par;
        let k = key(&campaign::all()[0].level, true);
        let medal = |key: &str| {
            let mut p = Profile::default();
            p.enter(key, par, Vec::new(), false);
            assert_eq!(p.tally().worlds[0], 1);
            p.medal(0)
        };
        assert_eq!((medal(&k), medal(&powered(&k)), medal(&felt(&k))), (Some(Medal::Platinum), Some(Medal::Gold), None));
    }

    #[test]
    fn profiles_survive_and_best_times_only_get_better() {
        let mut p = Profile::default();
        let first = &campaign::all()[0].level;
        let k = key(first, true);
        assert!(p.enter(&k, first.par * 3, vec![900, 1800], false));
        assert!(p.enter(&k, first.par, vec![800], true));
        assert!(!p.enter(&k, first.par + 5, vec![1], false));
        p.metres = 12.5;
        assert!(p.went("0-1", 300) && !p.went("0-1", 200));
        p.seen = vec!["m3".into()];
        assert_eq!(p.record(&k).best, first.par);
        assert_eq!(p.medal(0), Some(Medal::Platinum));
        assert_eq!((p.tally().medals, p.tally().relics), (4, 1));
        assert_eq!(Profile::read(&p.text()), p);
        assert!(p.level_open(0) && !p.world_open(1));
    }

    #[test]
    fn beating_your_level_does_not_change_what_it_is() {
        let mut level = Level::default();
        let before = key(&level, false);
        level.par = 9_000;
        assert_eq!(key(&level, false), before);
        level.laws.gravity = 50;
        assert_ne!(key(&level, false), before);
    }
}
