//! Lighting: how every light in the game looks and behaves, apart from any renderer.
//!
//! * [`Flicker`] - what a fixture does over time (steady, fire, failing tubes, guttering
//!   torches, buzzing neon, a slow pulse), as a pure function of time and a seed.
//! * [`Rig`] - a map's sky light: sun or moon, ambient fill, fog and sky brightness, blended
//!   from night to noon and through the weather; the horde maps have their own murk.
//! * [`Flare`] - short lights thrown by shots, blasts and plasma, with one fade curve.
//! * [`budget`] - which of a map's lights are worth lighting for a viewer, with a soft fade
//!   so they never pop, and which of them may cast shadows.
//! * [`kelvin`] - colour temperatures, so lamps, sun and moon share one palette.
//!
//! The client spawns real lights from this; tests and tools can reason about it headless.

use crate::{model::Paint, worldgen::{Layout, Weather}};
use glam::Vec3;

/// What a light does over time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Flicker {
    /// Holds still.
    #[default]
    Steady,
    /// A furnace or brazier: a slow breath with a quick shiver.
    Fire,
    /// A failing tube: mostly on, now and then it stutters and blacks out.
    Failing,
    /// A torch or lantern in a draught: a fast, uneven gutter.
    Gutter,
    /// Neon or a ballast: a faint fast hum, with a rare blink.
    Buzz,
    /// A warning or machine light breathing slowly up and down.
    Pulse,
}

/// A steady pseudo-random number in 0..1 for a seed and a moment.
pub fn hash(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 13;
    (h & 0xFFFF) as f32 / 65535.0
}

impl Flicker {
    /// The light's strength at time `t` (seconds) as a fraction of its full strength.
    /// `seed` keeps two lamps of a kind out of step.
    pub fn level(self, t: f32, seed: u32) -> f32 {
        let phase = (seed % 997) as f32 * 0.61;
        match self {
            Flicker::Steady => 1.0,
            Flicker::Fire => 0.86 + 0.08 * (t * 1.3 + phase).sin() + 0.04 * (t * 9.0 + phase * 3.1).sin() + 0.03 * hash(seed, (t * 11.0) as u32),
            Flicker::Failing => {
                // Each tube is "bad" for a while now and then: it stutters, then may black out.
                let slot = (t / 6.0) as u32;
                if hash(seed, slot) < 0.12 {
                    if hash(seed ^ 0x55, (t * 23.0) as u32) < 0.35 { 0.05 } else { 0.85 }
                } else {
                    0.97 + 0.03 * (t * 50.0 + phase).sin()
                }
            }
            Flicker::Gutter => 0.84 + 0.1 * (t * 7.0 + phase * 1.9).sin() * (t * 2.3 + phase).cos() + 0.06 * hash(seed, (t * 14.0) as u32),
            Flicker::Buzz => {
                let blink = if hash(seed ^ 0xb1, (t * 3.0) as u32) < 0.02 { 0.35 } else { 1.0 };
                (0.95 + 0.05 * (t * 120.0 + phase).sin()) * blink
            }
            Flicker::Pulse => 0.55 + 0.45 * (0.5 + 0.5 * (t * 1.6 + phase).sin()),
        }
    }
}

/// The colour of a black body at `k` kelvin (1000-12000), linear-ish RGB normalised to 1.
pub fn kelvin(k: f32) -> [f32; 3] {
    // After Tanner Helland's fit, in 0..1.
    let t = k.clamp(1000.0, 12000.0) / 100.0;
    let r = if t <= 66.0 { 1.0 } else { (1.292_936 * (t - 60.0).powf(-0.133_204_76)).clamp(0.0, 1.0) };
    let g = if t <= 66.0 { (0.390_081_58 * t.ln() - 0.631_841_4).clamp(0.0, 1.0) } else { (1.129_890_9 * (t - 60.0).powf(-0.075_514_85)).clamp(0.0, 1.0) };
    let b = if t >= 66.0 {
        1.0
    } else if t <= 19.0 {
        0.0
    } else {
        (0.543_206_8 * (t - 10.0).ln() - 1.196_254_1).clamp(0.0, 1.0)
    };
    [r, g, b]
}

/// The colour a fixture of this paint throws. Warm paints read as lamps of that warmth;
/// the rest keep their own colour, lifted so a dark paint still lights.
pub fn light_colour(paint: Paint) -> [f32; 3] {
    match paint {
        Paint::Spark => kelvin(2600.0),
        Paint::Gold => kelvin(2200.0),
        Paint::White => kelvin(5200.0),
        Paint::Cream => kelvin(3400.0),
        _ => {
            let [r, g, b] = paint.rgb();
            let top = r.max(g).max(b).max(0.05);
            [r / top, g / top, b / top]
        }
    }
}

/// A map's sky light at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rig {
    /// The sun by day, the moon by night.
    pub sun: [f32; 3],
    pub sun_lux: f32,
    /// Whether the sun or moon is worth its shadows.
    pub sun_shadows: bool,
    pub ambient: [f32; 3],
    pub ambient_brightness: f32,
    /// Fog colour (linear) and its near and far edges.
    pub fog: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    /// How bright the skybox is drawn, and whether it is the night sky.
    pub sky_brightness: f32,
    pub night_sky: bool,
    /// How wet the ground is (0 dry, 1 soaked): rain, fog damp, a swamp or a sea isle.
    pub wetness: f32,
    /// The glow the fog takes on looking toward the sun or moon (colour times strength).
    pub glare: [f32; 3],
}

/// The sky light of `layout` at `daylight` (0 night, 1 noon) in `weather`. `haze` is the
/// map's own daytime haze colour (linear).
pub fn rig(layout: Layout, daylight: f32, weather: Weather, haze: [f32; 3]) -> Rig {
    let day = daylight.clamp(0.0, 1.0);
    let mix = |night: Vec3, noon: Vec3| night.lerp(noon, day);
    let (sun_scale, fog_scale) = match weather {
        Weather::Clear => (1.0, 1.0),
        Weather::Overcast => (0.3, 0.75),
        Weather::Rain => (0.12, 0.5),
        Weather::Fog => (0.35, 0.28),
    };
    let indoors = matches!(layout, Layout::SpaceStation | Layout::Hangar);
    // Moonlight is cold and dim, noon a warm low sun; the colours from the black body.
    let moon = Vec3::from(kelvin(9500.0)) * Vec3::new(0.62, 0.72, 1.0);
    // (Low winter sun is white over snow, dull red through smoke.)
    let own = crate::worldgen::battlefield::theatre::sky(layout);
    let noon = Vec3::from(kelvin(own.map_or(4300.0, |(noon, _)| noon)));
    let sun = mix(moon, noon);
    let sun_lux = if indoors { 0.0 } else { (500.0 + 6000.0 * day) * sun_scale };
    let grey = sun_scale < 1.0;
    let ambient = mix(Vec3::new(0.35, 0.45, 0.85), if grey { Vec3::new(0.72, 0.76, 0.82) } else { Vec3::new(0.71, 0.82, 1.0) });
    let ambient_brightness = if indoors { 580.0 } else { (110.0 + 310.0 * day) * (0.75 + sun_scale * 0.25) };
    let (sky_brightness, night_sky) = if day >= 0.5 { (1000.0 * (day - 0.5) * 2.0, false) } else { (900.0 * (0.5 - day) * 2.0, true) };
    let sky_brightness = sky_brightness.max(30.0) * (0.35 + 0.65 * sun_scale);
    let haze = Vec3::from(haze);
    // (Over the islands the distance is blue, as it is at sea.)
    let haze = if layout.is_war() { haze.lerp(Vec3::new(0.70, 0.82, 0.93), 0.85) } else { haze };
    // (Each great battlefield and wild map has air of its own.)
    let haze = own.map_or(haze, |(_, air)| Vec3::from(air));
    let haze = if grey { haze.lerp(Vec3::new(0.52, 0.55, 0.58), 0.7) } else { haze };
    // (A moonlit sea is never quite black.)
    let dark = if layout.is_war() { Vec3::new(0.055, 0.08, 0.135) } else { Vec3::new(0.02, 0.035, 0.07) };
    let mut fog = mix(dark, haze * (0.6 + 0.4 * sun_scale));
    let mut fog_start = (35.0 + 25.0 * day) * fog_scale;
    let mut fog_end = (120.0 + 110.0 * day) * fog_scale.max(0.4);
    // The valley is meant to be seen across: the haze stands a good way further back.
    if layout == Layout::Battlefield {
        fog_start *= 2.4;
        fog_end *= 1.9;
    }
    // The coast is three times as far across again, and jets fly over it.
    if layout == Layout::BrokenCoast {
        fog_start *= 4.6;
        fog_end *= 4.4;
    }
    // The wild maps are looked across from their heights.
    if layout.is_wild() {
        fog_start *= 2.2;
        fog_end *= 2.6;
    }
    // The great battlefields are four kilometres from shore to shore.
    if layout.is_great() {
        fog_start *= 5.5;
        fog_end *= if layout == Layout::CinderBay { 5.0 } else { 6.2 };
    }
    let mut rig = Rig {
        sun: sun.to_array(),
        sun_lux,
        sun_shadows: !indoors,
        ambient: ambient.to_array(),
        ambient_brightness,
        fog: fog.to_array(),
        fog_start,
        fog_end,
        sky_brightness,
        night_sky,
        wetness: wetness(layout, weather),
        glare: [0.0; 3],
    };
    // Haze glows round a low sun, and mist round the moon.
    let glow = if indoors { 0.0 } else { (0.18 + 0.5 * day) * (0.6 + 0.4 * (1.0 - fog_scale)) };
    rig.glare = (Vec3::from(rig.sun) * glow).to_array();
    // The horde maps close in: their own murk, much nearer, and their own moon.
    if let Some(murk) = murk(layout) {
        fog = murk.fog * (1.0 + 1.5 * day);
        fog_start = murk.start;
        fog_end = murk.end;
        rig.fog = fog.to_array();
        rig.fog_start = fog_start;
        rig.fog_end = fog_end;
        // A bright moon: dark enough to be afraid of, never too dark to see where you are going.
        rig.sun_lux *= 2.4 - 1.4 * day;
        rig.ambient_brightness *= 2.3 - 1.3 * day;
        let moon = Vec3::from(murk.moon);
        rig.sun = moon.lerp(Vec3::from(rig.sun), day).to_array();
        rig.ambient = Vec3::from(murk.fill).lerp(Vec3::from(rig.ambient), day).to_array();
        rig.glare = (Vec3::from(murk.moon) * 0.22).to_array();
    }
    rig
}

/// A colour grade for the final picture: shadows and highlights tinted apart, saturation,
/// contrast and a film grain. Neutral is ones, ones, 1, 1, 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grade {
    pub shadows: [f32; 3],
    pub highlights: [f32; 3],
    pub saturation: f32,
    pub contrast: f32,
    pub grain: f32,
}

impl Grade {
    pub const NEUTRAL: Grade = Grade { shadows: [1.0; 3], highlights: [1.0; 3], saturation: 1.0, contrast: 1.0, grain: 0.0 };

    fn lerp(self, other: Grade, k: f32) -> Grade {
        let mix3 = |a: [f32; 3], b: [f32; 3]| Vec3::from(a).lerp(Vec3::from(b), k).to_array();
        Grade {
            shadows: mix3(self.shadows, other.shadows),
            highlights: mix3(self.highlights, other.highlights),
            saturation: self.saturation + (other.saturation - self.saturation) * k,
            contrast: self.contrast + (other.contrast - self.contrast) * k,
            grain: self.grain + (other.grain - self.grain) * k,
        }
    }
}

/// Each map's grade at `daylight` in `weather`: a cool night and a warm low sun on the open
/// maps, and a look of its own for every horde map.
pub fn grade(layout: Layout, daylight: f32, weather: Weather) -> Grade {
    let g = |shadows, highlights, saturation, contrast, grain| Grade { shadows, highlights, saturation, contrast, grain };
    let horde = match layout {
        // Cold smoke in the shadows, furnace-orange in the lights.
        Layout::CinderWorks => Some(g([0.9, 0.95, 1.08], [1.08, 0.98, 0.88], 1.05, 1.08, 0.045)),
        // Swamp green, washed out.
        Layout::Blackfen => Some(g([0.9, 1.05, 0.98], [1.0, 1.04, 0.92], 0.85, 1.06, 0.05)),
        // Dusty rose shadows, amber lights.
        Layout::Necropolis => Some(g([1.0, 0.92, 0.96], [1.1, 0.98, 0.82], 1.05, 1.1, 0.04)),
        // Sickly, drained, hard.
        Layout::Hospital => Some(g([0.92, 1.02, 1.03], [0.98, 1.03, 1.0], 0.72, 1.12, 0.06)),
        // Sea-teal shadows.
        Layout::Isle => Some(g([0.88, 1.0, 1.08], [1.0, 1.02, 0.95], 0.9, 1.06, 0.05)),
        // Midnight blue shadows, toffee-apple lights.
        Layout::HollowFair => Some(g([0.96, 0.94, 1.1], [1.1, 0.99, 0.9], 1.12, 1.08, 0.04)),
        // Blue snow, lamplight.
        Layout::WhiteoutLodge => Some(g([0.9, 0.98, 1.12], [1.05, 1.0, 0.94], 0.95, 1.05, 0.035)),
        _ => None,
    };
    if let Some(grade) = horde {
        return grade;
    }
    let night = g([0.92, 0.96, 1.08], [0.98, 1.0, 1.04], 0.88, 1.04, 0.035);
    let noon = g([0.98, 0.99, 1.02], [1.03, 1.0, 0.97], 1.06, 1.03, 0.015);
    let mut grade = night.lerp(noon, daylight.clamp(0.0, 1.0));
    match weather {
        Weather::Rain | Weather::Overcast => grade.saturation *= 0.86,
        Weather::Fog => {
            grade.saturation *= 0.9;
            grade.contrast *= 0.96;
        }
        Weather::Clear => {}
    }
    grade
}

/// How wet a map's surfaces are in `weather`.
pub fn wetness(layout: Layout, weather: Weather) -> f32 {
    let sky: f32 = match weather {
        Weather::Rain => 1.0,
        Weather::Fog => 0.35,
        Weather::Overcast => 0.1,
        Weather::Clear => 0.0,
    };
    let place = match layout {
        Layout::Blackfen | Layout::Isle => 0.5,
        Layout::Hospital | Layout::CinderWorks => 0.2,
        Layout::SpaceStation | Layout::Hangar | Layout::OfficeTower | Layout::Necropolis => -1.0,
        _ => 0.0,
    };
    (sky + place).clamp(0.0, 1.0)
}

/// A horde map's night: fog colour and edges, the moon's tint and the ambient fill.
#[derive(Clone, Copy, Debug)]
pub struct Murk {
    pub fog: Vec3,
    pub start: f32,
    pub end: f32,
    pub moon: [f32; 3],
    pub fill: [f32; 3],
}

/// The horde maps' nights, none for the others.
pub fn murk(layout: Layout) -> Option<Murk> {
    let m = |fog: [f32; 3], start, end, moon, fill| Some(Murk { fog: Vec3::from(fog), start, end, moon, fill });
    match layout {
        // A sickly green moon through the swamp.
        Layout::Blackfen => m([0.05, 0.075, 0.07], 10.0, 64.0, [0.55, 0.78, 0.62], [0.30, 0.45, 0.42]),
        // A blood-orange desert moon.
        Layout::Necropolis => m([0.16, 0.09, 0.08], 16.0, 88.0, [0.95, 0.62, 0.45], [0.48, 0.36, 0.40]),
        // Cold and clinical.
        Layout::Hospital => m([0.055, 0.065, 0.065], 9.0, 60.0, [0.62, 0.74, 0.86], [0.34, 0.42, 0.50]),
        // A drowned teal moon over the sea.
        Layout::Isle => m([0.04, 0.07, 0.075], 12.0, 78.0, [0.48, 0.76, 0.86], [0.26, 0.42, 0.52]),
        // A harvest moon through thin mist.
        Layout::HollowFair => m([0.06, 0.05, 0.085], 14.0, 84.0, [0.92, 0.78, 0.58], [0.44, 0.38, 0.52]),
        // A blizzard's own light: everything is a little blue, and nothing is far off.
        Layout::WhiteoutLodge => m([0.13, 0.17, 0.25], 10.0, 72.0, [0.62, 0.76, 1.0], [0.40, 0.48, 0.64]),
        // Ember-lit smoke.
        Layout::CinderWorks => m([0.075, 0.045, 0.04], 13.0, 76.0, [0.80, 0.58, 0.50], [0.46, 0.34, 0.36]),
        _ => None,
    }
}

/// How each map's own fixtures behave when the map left them steady.
pub fn mood(layout: Layout) -> Flicker {
    match layout {
        Layout::Hospital | Layout::Blackfen | Layout::HollowFair => Flicker::Failing,
        Layout::CinderWorks => Flicker::Fire,
        Layout::Necropolis | Layout::Isle => Flicker::Gutter,
        Layout::SpaceStation => Flicker::Buzz,
        _ => Flicker::Steady,
    }
}

/// A storm's lightning strike `since` seconds after it began: on, off, on brighter, fading.
/// `None` once it is over.
pub fn strike(since: f32) -> Option<f32> {
    let s = since;
    Some(if s < 0.07 {
        0.7
    } else if s < 0.14 {
        0.1
    } else if s < 0.22 {
        1.0
    } else if s < 0.75 {
        (1.0 - (s - 0.22) / 0.5).max(0.0) * 0.6
    } else {
        return None;
    })
}

/// How far a hand-held lamp is turned down with a surface `distance` metres ahead, so a
/// wall in the face is lit, not bleached white.
pub fn torch_scale(distance: f32) -> f32 {
    (distance / 12.0).clamp(0.06, 1.0).powf(1.5)
}

/// The kinds of short light the action throws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flare {
    /// A gun going off.
    Muzzle,
    /// A robot's chest cracking open.
    Spark,
    /// A shell or grenade going off.
    Blast,
    /// A plasma bolt bursting.
    Plasma,
}

/// A flare's shape: peak strength (candela-ish), reach, life and how hard it flickers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlareSpec {
    pub intensity: f32,
    pub range: f32,
    pub life: f32,
    pub flicker: f32,
    /// Colour when the caller has none of its own.
    pub colour: [f32; 3],
}

impl Flare {
    /// This flare at `scale` (blast radius over 4 m, or shot strength).
    pub fn spec(self, scale: f32) -> FlareSpec {
        let s = scale.max(0.05);
        match self {
            Flare::Muzzle => FlareSpec { intensity: 120_000.0 * s * s, range: 7.0 * s.sqrt(), life: 0.05, flicker: 0.25, colour: kelvin(2100.0) },
            Flare::Spark => FlareSpec { intensity: 400_000.0 * s, range: 9.0, life: 0.18, flicker: 0.35, colour: kelvin(1900.0) },
            Flare::Blast => FlareSpec { intensity: 6_000_000.0 * s, range: 28.0 * s, life: 0.42, flicker: 0.3, colour: kelvin(1700.0) },
            Flare::Plasma => FlareSpec { intensity: 1_500_000.0 * s.max(0.5), range: 16.0 * s + 3.0, life: 0.3, flicker: 0.2, colour: [0.6, 0.9, 1.0] },
        }
    }
}

/// A flare's strength with `left` of its `life` to go: a fast square fade with a shiver.
pub fn flare_level(left: f32, life: f32, flicker: f32, t: f32, phase: f32) -> f32 {
    let k = (left / life.max(1e-4)).clamp(0.0, 1.0);
    let shiver = 1.0 - flicker + flicker * (t * 47.0 + phase).sin() * (t * 31.0 + phase * 2.0).cos();
    k * k * shiver
}

/// How much a light at `at` with `range` and `intensity` matters to a viewer at `eye`:
/// zero out of its reach (with a margin), else its strength over distance.
pub fn relevance(at: Vec3, range: f32, intensity: f32, eye: Vec3) -> f32 {
    let d = at.distance(eye);
    let reach = range + 24.0;
    if d > reach {
        return 0.0;
    }
    let edge = ((reach - d) / 8.0).clamp(0.0, 1.0);
    intensity / (1.0 + d * d * 0.05) * edge
}

/// The lights worth lighting for a viewer: each light's target strength in 0..1, at most
/// `max` of them above zero (the most relevant), and the `shadows` most relevant of those
/// near enough flagged to cast shadows.
pub fn budget(lights: &[(Vec3, f32, f32)], eye: Vec3, max: usize, shadows: usize) -> Vec<(f32, bool)> {
    let mut ranked: Vec<(usize, f32)> = lights.iter().enumerate().map(|(i, &(at, range, power))| (i, relevance(at, range, power, eye))).filter(|(_, r)| *r > 0.0).collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut out = vec![(0.0, false); lights.len()];
    for (rank, &(i, _)) in ranked.iter().take(max).enumerate() {
        let (at, range, _) = lights[i];
        let d = at.distance(eye);
        // The last few in the budget fade so a light dropping out never pops.
        let tail = max.saturating_sub(rank);
        let level = (tail as f32 / 4.0).min(1.0) * ((range + 24.0 - d) / 8.0).clamp(0.0, 1.0);
        out[i] = (level, rank < shadows && d < range * 1.2);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flickers_stay_in_range() {
        for f in [Flicker::Steady, Flicker::Fire, Flicker::Failing, Flicker::Gutter, Flicker::Buzz, Flicker::Pulse] {
            for i in 0..4000 {
                let v = f.level(i as f32 * 0.013, i as u32 % 17);
                assert!((0.0..=1.1).contains(&v), "{f:?} gave {v}");
            }
        }
    }

    #[test]
    fn kelvin_runs_warm_to_cold() {
        let warm = kelvin(2000.0);
        let cold = kelvin(9000.0);
        assert!(warm[0] > warm[2] && cold[2] > warm[2]);
        assert!(kelvin(6600.0).iter().all(|c| *c > 0.9));
    }

    #[test]
    fn nights_are_dark_and_days_bright() {
        let night = rig(Layout::Town, 0.0, Weather::Clear, [0.6, 0.7, 0.8]);
        let noon = rig(Layout::Town, 1.0, Weather::Clear, [0.6, 0.7, 0.8]);
        assert!(noon.sun_lux > night.sun_lux * 5.0 && night.night_sky && !noon.night_sky);
        let fen = rig(Layout::Blackfen, 0.0, Weather::Clear, [0.6, 0.7, 0.8]);
        assert!(fen.fog_end < 70.0);
        assert!(!rig(Layout::SpaceStation, 1.0, Weather::Clear, [0.5; 3]).sun_shadows);
        assert!(rig(Layout::Town, 1.0, Weather::Rain, [0.5; 3]).wetness > 0.9 && rig(Layout::SpaceStation, 1.0, Weather::Rain, [0.5; 3]).wetness == 0.0);
    }

    #[test]
    fn the_budget_keeps_the_nearest_and_fades_the_rest() {
        let lights: Vec<(Vec3, f32, f32)> = (0..40).map(|i| (Vec3::new(i as f32 * 3.0, 3.0, 0.0), 10.0, 80_000.0)).collect();
        let picked = budget(&lights, Vec3::ZERO, 8, 2);
        assert_eq!(picked.iter().filter(|(l, _)| *l > 0.0).count(), 8);
        assert!(picked[0].0 > 0.99 && picked[0].1);
        assert_eq!(picked.iter().filter(|(_, s)| *s).count(), 2);
        assert_eq!(picked[39].0, 0.0);
    }

    #[test]
    fn grades_stay_gentle() {
        for layout in [Layout::Town, Layout::CinderWorks, Layout::Blackfen, Layout::Necropolis, Layout::Hospital, Layout::Isle, Layout::HollowFair, Layout::WhiteoutLodge, Layout::SpaceStation] {
            for day in [0.0, 0.5, 1.0] {
                let g = grade(layout, day, Weather::Rain);
                assert!(g.shadows.iter().chain(&g.highlights).all(|c| (0.8..=1.15).contains(c)));
                assert!((0.6..=1.2).contains(&g.saturation) && (0.9..=1.2).contains(&g.contrast) && g.grain < 0.1);
            }
        }
    }

    #[test]
    fn strikes_end() {
        assert!(strike(0.1).is_some() && strike(0.8).is_none());
        assert!(flare_level(0.0, 0.3, 0.2, 1.0, 0.0) == 0.0);
    }
}
