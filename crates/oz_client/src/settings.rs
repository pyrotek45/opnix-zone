//! Persistent player options, stored as `key=value` lines in the user's config folder.

use bevy::prelude::*;
use oz_sim::player::ReloadMode;
use std::{fs, path::PathBuf};

/// Letters in a name.
const NAME: usize = 16;

#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Settings {
    pub sensitivity: f32,
    /// Look speed multiplier while aiming down sights.
    pub ads_sensitivity: f32,
    /// Horizontal-ish field of view in degrees.
    pub fov: f32,
    /// Your own hands and arms on the gun, not just the gun.
    pub view_arms: bool,
    /// Show frame rate and ping in the corner.
    pub net_stats: bool,
    /// Show the controls at the start of a match (F2 in a match turns it on and off).
    pub show_controls: bool,
    pub invert_y: bool,
    /// Retro look: size of one rendered pixel on screen (1 = off, sharp).
    pub pixel_size: u32,
    /// Share of the screen's resolution the world is drawn at, smoothly enlarged. Lower = faster.
    pub render_scale: f32,
    /// Draws the world with fewer pixels when frames come too slowly.
    pub auto_resolution: bool,
    /// Smooth the stair-steps off edges (FXAA).
    pub antialias: bool,
    /// The graphics were chosen (by the player, or for this machine on its first run).
    pub graphics_chosen: bool,
    pub dither: bool,
    pub shadows: bool,
    /// Corners and contact points darken (screen-space ambient occlusion).
    pub occlusion: bool,
    /// Bloom: lamps, beams, screens and plasma glow into the air around them.
    pub glow: bool,
    pub camera_shake: f32,
    pub head_bob: f32,
    pub dark_flashbangs: bool,
    pub fullscreen: bool,
    pub vsync: bool,
    pub volume: f32,
    pub effects_volume: f32,
    pub ambience_volume: f32,
    pub announcer_volume: f32,
    pub music_volume: f32,
    pub quiet_mix: bool,
    pub sound_captions: bool,
    /// A kill freezes the picture for an instant (off: aiming never skips a frame).
    pub hit_stop: bool,
    /// Combat effects: full (big shakes, every particle) or reduced (calmer, cheaper).
    pub full_effects: bool,
    /// Controller aim assist (slowdown over targets and a gentle pull while moving).
    pub aim_assist: bool,
    /// Right-stick response: dynamic (fine near the centre, quick at the edge) or standard.
    pub dynamic_curve: bool,
    pub move_deadzone: f32,
    pub look_deadzone: f32,
    pub toggle_aim: bool,
    pub reload_mode: ReloadMode,
    pub auto_swap: bool,
    pub vibration: f32,
    pub ui_scale: f32,
    pub hud_inset: u8,
    pub blue_gold_markers: bool,
    pub minimap_size: u8,
    pub minimap_zoom: u8,
    pub minimap_heading: bool,
    pub reduced_debris: bool,
    /// How much grows underfoot on the battlefields: 0 (nothing) to [`Settings::UNDERGROWTH`]'s last.
    pub undergrowth: u8,
    pub crosshair: u8,
    pub callsign: String,
    pub last_address: String,
    pub bindings: crate::bindings::Bindings,
    /// Gamepad buttons moved around by the player.
    pub pad: oz_input::pad::Remap,
    /// Identifies this install to hosts, so a dropped connection can take its seat back.
    pub token: u64,
    /// The five saved classes, encoded by `loadout` (empty = defaults).
    pub classes: Vec<String>,
    /// The last lobby this player hosted: its mode and map choice (`versus::MAPS`), so
    /// PLAY SOLO and HOST GAME open on the same game again.
    pub lobby_mode: u8,
    pub lobby_map: u8,
}

/// Settings files older than this had the retro look (big dithered pixels) on by default.
const LOOK: u32 = 2;

/// What a graphics preset sets (see [`Settings::GRAPHICS`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Graphics {
    shadows: bool,
    occlusion: bool,
    glow: bool,
    reduced_debris: bool,
    undergrowth: u8,
    antialias: bool,
    /// Percent.
    render_scale: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sensitivity: 1.0,
            ads_sensitivity: 0.8,
            fov: 75.0,
            net_stats: false,
            show_controls: true,
            view_arms: false,
            invert_y: false,
            pixel_size: 1,
            render_scale: 1.0,
            auto_resolution: true,
            antialias: true,
            graphics_chosen: false,
            dither: false,
            shadows: true,
            occlusion: true,
            glow: true,
            camera_shake: 1.0,
            head_bob: 1.0,
            dark_flashbangs: false,
            fullscreen: false,
            vsync: true,
            volume: 0.8,
            effects_volume: 1.0,
            ambience_volume: 1.0,
            announcer_volume: 1.0,
            music_volume: 0.6,
            quiet_mix: false,
            sound_captions: false,
            hit_stop: false,
            full_effects: true,
            aim_assist: true,
            dynamic_curve: true,
            move_deadzone: 0.06,
            look_deadzone: 0.10,
            toggle_aim: false,
            reload_mode: ReloadMode::OnEmpty,
            auto_swap: false,
            vibration: 0.6,
            ui_scale: 1.0,
            hud_inset: 0,
            blue_gold_markers: false,
            minimap_size: 1,
            minimap_zoom: 0,
            minimap_heading: false,
            reduced_debris: false,
            undergrowth: 2,
            crosshair: 0,
            callsign: "OPERATOR".into(),
            last_address: "127.0.0.1".into(),
            bindings: Default::default(),
            pad: Default::default(),
            token: 0,
            classes: Vec::new(),
            lobby_mode: 0,
            lobby_map: 0,
        }
    }
}

pub use oz_shell::shared::config_dir;

fn path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("settings.txt"))
}

impl Settings {
    pub fn load() -> Self {
        let mut s = Self::default();
        let Some(text) = path().and_then(|p| fs::read_to_string(p).ok()) else {
            s.share(&oz_shell::Shared::load());
            s.ensure_token();
            return s;
        };
        let mut look = 0;
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let number = value.parse::<f32>().ok().filter(|n| n.is_finite());
            let flag = value == "true";
            match key {
                "sensitivity" => s.sensitivity = number.unwrap_or(1.0).clamp(0.2, 3.0),
                "invert_y" => s.invert_y = flag,
                "ads_sensitivity" => s.ads_sensitivity = number.unwrap_or(0.8).clamp(0.2, 2.0),
                "fov" => s.fov = number.unwrap_or(75.0).clamp(60.0, 100.0),
                "net_stats" => s.net_stats = flag,
                "show_controls" => s.show_controls = flag,
                "view_arms" => s.view_arms = flag,
                "pixel_size" => s.pixel_size = number.unwrap_or(1.0).clamp(1.0, 6.0) as u32,
                "render_scale" => s.render_scale = number.unwrap_or(1.0).clamp(0.5, 1.0),
                "antialias" => s.antialias = flag,
                "auto_resolution" => s.auto_resolution = flag,
                "graphics_chosen" => s.graphics_chosen = flag,
                "look" => look = number.unwrap_or(0.0) as u32,
                "dither" => s.dither = flag,
                "shadows" => s.shadows = flag,
                "occlusion" => s.occlusion = flag,
                "hit_stop" => s.hit_stop = flag,
                "glow" => s.glow = flag,
                "camera_shake" => s.camera_shake = number.unwrap_or(1.0).clamp(0.0, 1.0),
                "head_bob" => s.head_bob = number.unwrap_or(1.0).clamp(0.0, 1.0),
                "dark_flashbangs" => s.dark_flashbangs = flag,
                "fullscreen" => s.fullscreen = flag,
                "vsync" => s.vsync = flag,
                "volume" => s.volume = number.unwrap_or(0.8).clamp(0.0, 1.0),
                "effects_volume" => s.effects_volume = number.unwrap_or(1.0).clamp(0.0, 1.0),
                "ambience_volume" => s.ambience_volume = number.unwrap_or(1.0).clamp(0.0, 1.0),
                "announcer_volume" => s.announcer_volume = number.unwrap_or(1.0).clamp(0.0, 1.0),
                "music_volume" => s.music_volume = number.unwrap_or(0.6).clamp(0.0, 1.0),
                "quiet_mix" => s.quiet_mix = flag,
                "sound_captions" => s.sound_captions = flag,
                "effects" => s.full_effects = value != "reduced",
                "aim_assist" => s.aim_assist = value != "off",
                "stick_curve" => s.dynamic_curve = value != "standard",
                "move_deadzone" => s.move_deadzone = number.unwrap_or(0.06).clamp(0.04, 0.45),
                "look_deadzone" => s.look_deadzone = number.unwrap_or(0.10).clamp(0.04, 0.45),
                "toggle_aim" => s.toggle_aim = flag,
                "reload_mode" => {
                    if let Some(&(mode, _, _)) = Self::RELOAD_MODES.iter().find(|(_, key, _)| *key == value) {
                        s.reload_mode = mode;
                    }
                }
                "auto_swap" => s.auto_swap = flag,
                "vibration" => s.vibration = number.unwrap_or(0.6).clamp(0.0, 1.0),
                "ui_scale" => s.ui_scale = number.unwrap_or(1.0).clamp(0.9, 1.25),
                // (The older `hud_inset` key measured across the width; it is left behind.)
                "hud_margin" => s.hud_inset = value.parse::<u8>().unwrap_or(0).min(8),
                "blue_gold_markers" => s.blue_gold_markers = flag,
                "minimap_size" => s.minimap_size = value.parse::<u8>().unwrap_or(1).min(2),
                "minimap_zoom" => s.minimap_zoom = value.parse::<u8>().unwrap_or(0).min(2),
                "minimap_heading" => s.minimap_heading = flag,
                "reduced_debris" => s.reduced_debris = flag,
                "undergrowth" => s.undergrowth = value.parse::<u8>().unwrap_or(2).min(Self::UNDERGROWTH.len() as u8 - 1),
                "crosshair" => s.crosshair = value.parse::<u8>().unwrap_or(0).min(3),
                "callsign" => s.callsign = sanitize(value, NAME),
                "last_address" => s.last_address = sanitize(value, 64),
                "token" => s.token = value.parse().unwrap_or(0),
                "class" => s.classes.push(sanitize(value, 200)),
                "lobby_mode" => s.lobby_mode = value.parse().unwrap_or(0),
                "lobby_map" => s.lobby_map = value.parse().unwrap_or(0),
                _ if key.starts_with("pad.") => s.pad.load_line(key, value),
                _ => s.bindings.load_line(key, value),
            }
        }
        if look < LOOK {
            (s.pixel_size, s.dither) = (1, false);
        }
        s.bindings.keep_scope_binding_unique();
        s.share(&oz_shell::Shared::load());
        s.ensure_token();
        s
    }

    /// What is the same in every game counts more than what this file says.
    fn share(&mut self, shared: &oz_shell::Shared) {
        self.callsign = shared.name_or(&Self::default().callsign, NAME);
        (self.volume, self.fullscreen, self.vsync) = (shared.volume, shared.fullscreen, shared.vsync);
    }

    /// Makes up a reconnect token the first time the game runs, and saves it.
    fn ensure_token(&mut self) {
        if self.token != 0 {
            return;
        }
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        let mut x = time ^ ((std::process::id() as u64) << 32) ^ (self as *const Self as u64);
        // splitmix64 finaliser
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        self.token = (x ^ (x >> 31)).max(1);
        self.save();
    }

    pub fn save(&self) {
        let Some(path) = path() else { return };
        let mut shared = oz_shell::Shared::load();
        shared.rename(&self.callsign, &Self::default().callsign, NAME);
        (shared.volume, shared.fullscreen, shared.vsync) = (self.volume, self.fullscreen, self.vsync);
        shared.save();
        let text = format!(
            "sensitivity={}\nads_sensitivity={}\nfov={}\nnet_stats={}\nshow_controls={}\ninvert_y={}\npixel_size={}\ndither={}\nshadows={}\nfullscreen={}\nvsync={}\nvolume={}\ncallsign={}\nlast_address={}\n",
            self.sensitivity,
            self.ads_sensitivity,
            self.fov,
            self.net_stats,
            self.show_controls,
            self.invert_y,
            self.pixel_size,
            self.dither,
            self.shadows,
            self.fullscreen,
            self.vsync,
            self.volume,
            self.callsign,
            self.last_address
        );
        let text = text + &format!("effects={}\nglow={}\nocclusion={}\nhit_stop={}\nlook={LOOK}\nrender_scale={}\nantialias={}\ngraphics_chosen={}\n", if self.full_effects { "full" } else { "reduced" }, self.glow, self.occlusion, self.hit_stop, self.render_scale, self.antialias, self.graphics_chosen);
        let text = text + &format!(
            "effects_volume={}\nambience_volume={}\nannouncer_volume={}\nmusic_volume={}\nquiet_mix={}\nsound_captions={}\n",
            self.effects_volume, self.ambience_volume, self.announcer_volume, self.music_volume, self.quiet_mix, self.sound_captions,
        );
        let text = text + &format!("camera_shake={}\nhead_bob={}\ndark_flashbangs={}\n", self.camera_shake, self.head_bob, self.dark_flashbangs);
        let text = text + &format!("aim_assist={}\nstick_curve={}\n", if self.aim_assist { "on" } else { "off" }, if self.dynamic_curve { "dynamic" } else { "standard" });
        let text = text + &format!("lobby_mode={}\nlobby_map={}\n", self.lobby_mode, self.lobby_map);
        let text = text + &format!("minimap_size={}\nminimap_zoom={}\nminimap_heading={}\nhud_margin={}\nblue_gold_markers={}\n",
            self.minimap_size, self.minimap_zoom, self.minimap_heading, self.hud_inset, self.blue_gold_markers);
        let text = text + &format!(
            "move_deadzone={}\nlook_deadzone={}\ntoggle_aim={}\nvibration={}\nui_scale={}\nreduced_debris={}\nundergrowth={}\ncrosshair={}\n",
            self.move_deadzone, self.look_deadzone, self.toggle_aim, self.vibration, self.ui_scale, self.reduced_debris, self.undergrowth, self.crosshair,
        );
        let text = text + &format!("view_arms={}\nauto_resolution={}\n", self.view_arms, self.auto_resolution);
        let text = text + &format!("token={}\n", self.token) + &self.bindings.save_lines() + &self.pad.save_lines();
        let text = text + &format!("reload_mode={}\nauto_swap={}\n", Self::RELOAD_MODES[self.reload_mode as usize].1, self.auto_swap);
        let text = text + &self.classes.iter().map(|c| format!("class={c}\n")).collect::<String>();
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(path, text);
    }
}

impl Settings {
    pub const RELOAD_MODES: [(ReloadMode, &'static str, &'static str); 3] = [
        (ReloadMode::OnEmpty, "on-empty", "ON EMPTY"),
        (ReloadMode::OnTrigger, "on-trigger", "ON TRIGGER"),
        (ReloadMode::Manual, "manual", "MANUAL"),
    ];

    /// What [`Settings::undergrowth`] is called, least first.
    pub const UNDERGROWTH: [&'static str; 3] = ["OFF", "NEAR", "FULL"];

    /// The graphics presets, cheapest first.
    pub const GRAPHICS: [(&'static str, Graphics); 3] = [
        ("LOW - FASTEST", Graphics { shadows: false, occlusion: false, glow: false, reduced_debris: true, undergrowth: 0, antialias: false, render_scale: 65 }),
        ("MEDIUM", Graphics { shadows: true, occlusion: false, glow: true, reduced_debris: false, undergrowth: 1, antialias: true, render_scale: 100 }),
        ("HIGH", Graphics { shadows: true, occlusion: true, glow: true, reduced_debris: false, undergrowth: 2, antialias: true, render_scale: 100 }),
    ];

    /// The preset these settings amount to, if any.
    pub fn graphics(&self) -> Option<usize> {
        let now = Graphics { shadows: self.shadows, occlusion: self.occlusion, glow: self.glow, reduced_debris: self.reduced_debris, undergrowth: self.undergrowth, antialias: self.antialias, render_scale: (self.render_scale * 100.0).round() as u32 };
        Self::GRAPHICS.iter().position(|(_, preset)| *preset == now)
    }

    pub fn set_graphics(&mut self, preset: usize) {
        let Graphics { shadows, occlusion, glow, reduced_debris, undergrowth, antialias, render_scale } = Self::GRAPHICS[preset].1;
        (self.shadows, self.occlusion, self.glow, self.reduced_debris, self.undergrowth) = (shadows, occlusion, glow, reduced_debris, undergrowth);
        (self.antialias, self.render_scale, self.graphics_chosen) = (antialias, render_scale as f32 / 100.0, true);
    }

    pub const CROSSHAIRS: [(&'static str, Color); 4] = [
        ("WHITE", Color::srgb(0.95, 0.98, 0.96)),
        ("CYAN", Color::srgb(0.25, 1.0, 0.95)),
        ("YELLOW", Color::srgb(1.0, 0.9, 0.2)),
        ("MAGENTA", Color::srgb(1.0, 0.4, 0.9)),
    ];


}

pub fn sanitize(text: &str, max: usize) -> String {
    text.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(max).collect()
}
