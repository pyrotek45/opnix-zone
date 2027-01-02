//! What every name in [`crate::data::cues::Cue`] sounds like, what a place sounds like when nothing
//! happens in it, and what is heard far off. Everything out here is metal, wood, glass and wind.

pub use crate::data::cues::Cue;
use oz_core::synth::{self, Sfx, Space, Voice};
use oz_sound::{shelf, tone::*};

/// What goes on for as long as one is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bed { Wind, Trees, Snow, Room, Fire, Rain, Engine, Heart, Train }

/// What is heard now and then, and seldom from near.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Far { Creak, Metal, Howl, Owl, Static, Shots, Rumble, Drip, Settle }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    Cue(Cue),
    Bed(Bed),
    Far(Far),
    /// A shot or a blade finds one of them, and the same on the head.
    Hit(bool),
    /// What a place gives back of a shot: of a small gun's, a rifle's and a big one's (0 to 2).
    Tail(u8, Space),
    /// A round goes past one's ear.
    Crack,
    /// An empty case on the ground.
    Casing,
    /// One of several in a row; it goes up with the count.
    Chain,
}

impl shelf::Cue for Sound {
    fn takes(self) -> u32 {
        use Cue::*;
        match self {
            Self::Hit(_) | Self::Casing => 4,
            Self::Tail(..) | Self::Crack => 2,
            Self::Far(_) => 2,
            Self::Cue(StepHard | StepSoft | StepWood | StepMetal | StepSnow) => 5,
            Self::Cue(Pistol | Revolver | Smg | Rifle | Shotgun | Heavy | Hush | Zap | Whoosh | Clang | Thud | Groan | Growl | FoeStep | WoodHit | Hammer | Hurt | Pluck) => 3,
            Self::Cue(WhooshBig | Crunch | Shriek | Servo | Break | Fall | Glass | WoodBreak | Blast | Pick | Coin | Page) => 2,
            _ => 1,
        }
    }
    fn draw(self, take: u32) -> Vec<i16> {
        draw(self, take)
    }
}

/// Metal on metal: bright, and gone, but for one part of it.
fn clang(t: &mut Tape, at: f32, hz: f32, half: f32, gain: f32) {
    let parts: Vec<(f32, f32, f32)> = [1.0_f32, 1.41, 2.07, 2.76, 3.51, 4.33, 5.70].into_iter().map(|r| (r * t.dice.range(0.985, 1.015), t.dice.range(0.35, 1.0) / r.sqrt(), half * t.dice.range(0.5, 1.2) / r.powf(0.6))).collect();
    t.ring(at, hz, &parts, gain * 0.5).air(at, 0.06, (7000.0, 3200.0), 0.7, 0.0004, 0.007, gain * 0.7);
}

/// A small key, switch or latch.
fn click(t: &mut Tape, at: f32, hz: f32, gain: f32) {
    t.air(at, 0.02, (hz * 1.6, hz), 1.2, 0.0002, 0.003, gain).ring(at, hz, &[(1.0, 1.0, 0.006), (2.3, 0.5, 0.004)], gain * 0.7);
}

/// A tone of a small loudspeaker.
fn tone(t: &mut Tape, at: f32, long: f32, hz: f32, gain: f32) {
    t.put(at, long, move |s, _| {
        let k = (s / 0.006).min(1.0) * ((long - s) / 0.02).clamp(0.0, 1.0);
        let w = s * hz * std::f32::consts::TAU;
        (w.sin() + 0.35 * (w * 2.0).sin() + 0.16 * (w * 3.0).sin()) * k * gain
    });
}

/// A note that rings: menus, prizes, a level.
fn bell(t: &mut Tape, at: f32, note: f32, half: f32, gain: f32) {
    t.ring(at, hertz(note), &[(1.0, 1.0, half), (2.0, 0.45, half * 0.6), (3.01, 0.22, half * 0.35), (5.4, 0.10, half * 0.12)], gain);
}

/// A sound of IRON TOWN's, as it is heard there, no louder than `peak`: guns are the same everywhere.
fn shared(sfx: Sfx, take: u32, space: Space, peak: f32) -> Vec<i16> {
    let clip = synth::render_in(sfx, take, space);
    let (from, across) = (f64::from(clip.rate), usize::from(clip.channels.max(1)));
    let mono: Vec<f32> = clip.samples.chunks(across).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect();
    let most = mono.iter().fold(1e-4_f32, |m, x| m.max(x.abs()));
    let step = from / f64::from(RATE);
    let many = (mono.len() as f64 / step) as usize;
    // The last moment is faded, whatever was going on.
    let ends = (RATE as usize / 100).min(many);
    (0..many).map(|n| {
        let at = n as f64 * step;
        let (i, k) = (at as usize, at.fract() as f32);
        let (a, b) = (mono[i.min(mono.len() - 1)], mono[(i + 1).min(mono.len() - 1)]);
        let out = ((many - n) as f32 / ends.max(1) as f32).min(1.0);
        ((a + (b - a) * k) / most * peak * out * 32_767.0) as i16
    }).collect()
}
/// The same, so many times as fast and as high: a smaller gun that fires the same round.
fn faster(s: &[i16], by: f32) -> Vec<i16> {
    (0..(s.len() as f32 / by) as usize).map(|n| s[((n as f32 * by) as usize).min(s.len() - 1)]).collect()
}
/// How loud a shot, what comes back of it, and what hands do to a gun are drawn.
const SHOT_PEAK: f32 = 0.92;
const TAIL_PEAK: f32 = 0.70;
const WORKS_PEAK: f32 = 0.60;


fn throat(t: &mut Tape, at: f32, long: f32, pitch: &[(f32, f32)], mouths: &[(f32, Mouth)], size: f32, rough: f32, gain: f32) {
    let shake = (t.dice.range(5.0, 11.0), 0.02 + rough * 0.04);
    t.throat(at, long, &Throat { pitch, mouths, size, rough, air: 0.3, shake }, 0.04, long * 0.35, gain);
}

/// Said through a broken loudspeaker: cut off below and above, and torn.
fn speaker(t: &mut Tape) {
    t.high(260.0).lift(1500.0, 1.6, 1.4).drive(3.4).low(4200.0);
}

fn draw(sound: Sound, take: u32) -> Vec<i16> {
    let seed = {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        format!("{sound:?}").hash(&mut h);
        h.finish() as u32
    } ^ take.wrapping_mul(7919);
    let mut d = Dice::new(seed);
    match sound {
        Sound::Cue(c) => cue(c, take, seed, &mut d),
        Sound::Bed(b) => bed(b, seed),
        Sound::Far(f) => far(f, seed, &mut d),
        Sound::Hit(head) => {
            let mut t = Tape::new(0.5, seed);
            t.air(0.0, 0.03, (5200.0, 2200.0), 0.8, 0.0002, 0.004, 0.9).thump(0.0, (210.0, 64.0), 0.014, 0.04, 1.0);
            clang(&mut t, 0.0, d.range(480.0, 760.0) * if head { 1.6 } else { 1.0 }, if head { 0.13 } else { 0.05 }, if head { 1.1 } else { 0.7 });
            t.grains(0.0, 0.12, 12, (2600.0, 7600.0), (0.001, 0.004), 0.4).drive(1.8);
            t.done(0.85)
        }
        Sound::Tail(size, space) => shared(Sfx::Tail(size), take, space, TAIL_PEAK),
        Sound::Crack => shared(Sfx::Crack, take, Space::Open, 0.7),
        Sound::Casing => {
            let mut t = Tape::new(0.5, seed);
            let hz = d.range(3300.0, 4600.0);
            for (at, k) in [(0.0, 1.0), (0.11, 0.5), (0.18, 0.26), (0.22, 0.14)] { t.ring(at * d.range(0.9, 1.1), hz * d.range(0.97, 1.03), &[(1.0, 1.0, 0.024), (1.52, 0.6, 0.016), (2.4, 0.3, 0.008)], k); }
            t.done(0.4)
        }
        Sound::Chain => {
            let mut t = Tape::new(0.6, seed);
            clang(&mut t, 0.0, 620.0, 0.05, 0.4);
            bell(&mut t, 0.0, 74.0, 0.12, 0.8);
            bell(&mut t, 0.05, 81.0, 0.16, 0.5);
            t.done(0.6)
        }
    }
}

#[allow(clippy::too_many_lines)]
fn cue(c: Cue, take: u32, seed: u32, d: &mut Dice) -> Vec<i16> {
    let tape = |secs| Tape::new(secs, seed);
    match c {
        Cue::Pistol => shared(Sfx::Shot(Voice::Pistol), take, Space::Open, SHOT_PEAK),
        Cue::Revolver => faster(&shared(Sfx::Shot(Voice::BoltAction), take, Space::Open, SHOT_PEAK), 1.2),
        Cue::Smg => shared(Sfx::Shot(Voice::Smg), take, Space::Open, SHOT_PEAK),
        Cue::Rifle => shared(Sfx::Shot(Voice::Carbine), take, Space::Open, SHOT_PEAK),
        Cue::Long => shared(Sfx::Shot(Voice::BoltAction), take, Space::Open, SHOT_PEAK),
        Cue::Shotgun => shared(Sfx::Shot(Voice::PumpShotgun), take, Space::Open, SHOT_PEAK),
        Cue::Heavy => shared(Sfx::Shot(Voice::HeavyMachineGun), take, Space::Open, SHOT_PEAK),
        Cue::Launcher => shared(Sfx::Shot(Voice::Launcher), take, Space::Open, SHOT_PEAK),
        Cue::Zap => {
            let mut t = tape(0.7);
            let from = d.range(1500.0, 1900.0);
            t.put(0.0, 0.32, move |s, dice| { let hz = from * (-s * 9.0).exp() + 120.0; ((s * hz * 6.3).sin().signum() * 0.5 + dice.both() * 0.3) * (-s * 11.0).exp() });
            t.air(0.0, 0.08, (9000.0, 3000.0), 0.6, 0.0002, 0.012, 0.8).thump(0.0, (190.0, 60.0), 0.02, 0.05, 0.9).room(0.5, 0.2);
            t.done(0.85)
        }
        Cue::Hush => shared(Sfx::ShotQuiet(Voice::Pistol), take, Space::Open, 0.5),
        Cue::Dry => shared(Sfx::DryFire, take, Space::Open, 0.5),
        Cue::MagOut => shared(Sfx::MagOut, take, Space::Open, WORKS_PEAK),
        Cue::MagIn => shared(Sfx::MagIn, take, Space::Open, WORKS_PEAK),
        Cue::Rack => shared(Sfx::Bolt, take, Space::Open, WORKS_PEAK),
        Cue::Shell => shared(Sfx::ShellInsert, take, Space::Open, WORKS_PEAK),
        Cue::Swap | Cue::Aim => { let mut t = tape(0.4); t.whoosh(0.0, 0.22, (400.0, 1500.0, 700.0), 0.8, 0.4, 0.6); click(&mut t, 0.16, 1400.0, 0.4); t.done(if c == Cue::Aim { 0.2 } else { 0.4 }) }
        Cue::Jam => { let mut t = tape(0.4); click(&mut t, 0.0, 800.0, 1.0); t.grains(0.02, 0.10, 14, (900.0, 3000.0), (0.002, 0.006), 0.7); click(&mut t, 0.14, 620.0, 0.7); t.done(0.6) }
        Cue::Whoosh => { let mut t = tape(0.4); t.whoosh(0.0, 0.26, (420.0, d.range(1700.0, 2300.0), 600.0), 1.1, 0.4, 1.0); t.done(0.5) }
        Cue::WhooshBig => { let mut t = tape(0.6); t.whoosh(0.0, 0.42, (160.0, 950.0, 220.0), 1.0, 0.5, 1.0).whoosh(0.06, 0.30, (700.0, 2100.0, 800.0), 1.2, 0.5, 0.35); t.done(0.65) }
        Cue::Clang => { let mut t = tape(0.9); t.thump(0.0, (170.0, 60.0), 0.02, 0.05, 1.0); clang(&mut t, 0.0, d.range(380.0, 560.0), 0.16, 1.0); t.drive(1.6).room(0.4, 0.12); t.done(0.85) }
        Cue::Thud => { let mut t = tape(0.4); t.thump(0.0, (d.range(140.0, 180.0), 52.0), 0.02, 0.06, 1.0).air(0.0, 0.08, (900.0, 300.0), 0.8, 0.001, 0.015, 0.7); t.done(0.75) }
        Cue::Crunch => { let mut t = tape(1.0); t.thump(0.0, (130.0, 40.0), 0.03, 0.10, 1.2).grains(0.0, 0.32, 46, (500.0, 4200.0), (0.002, 0.012), 1.0); clang(&mut t, 0.01, 260.0, 0.10, 0.9); t.drive(2.2).room(0.4, 0.12); t.done(0.94) }
        Cue::Ring => { let mut t = tape(1.6); clang(&mut t, 0.0, 720.0, 0.5, 0.9); t.done(0.6) }
        Cue::Block => { let mut t = tape(0.6); t.thump(0.0, (190.0, 70.0), 0.014, 0.05, 1.0); clang(&mut t, 0.0, 330.0, 0.07, 1.0); t.drive(1.8); t.done(0.8) }
        Cue::Parry => { let mut t = tape(1.6); t.thump(0.0, (150.0, 44.0), 0.03, 0.10, 0.9); clang(&mut t, 0.0, 980.0, 0.34, 1.0); bell(&mut t, 0.0, 88.0, 0.34, 0.5); t.room(0.9, 0.2); t.done(0.92) }
        Cue::Dodge => { let mut t = tape(0.5); t.whoosh(0.0, 0.32, (240.0, 1100.0, 300.0), 0.7, 0.35, 0.9).grains(0.16, 0.14, 14, (700.0, 2600.0), (0.001, 0.005), 0.3); t.done(0.45) }
        Cue::StepHard | Cue::StepSoft | Cue::StepWood | Cue::StepMetal | Cue::StepSnow => {
            let mut t = tape(0.4);
            let toe = d.range(0.055, 0.085);
            t.thump(0.0, (d.range(120.0, 150.0), 60.0), 0.012, 0.018, 0.6);
            match c {
                Cue::StepHard => { t.air(0.0, 0.05, (1100.0, 500.0), 0.8, 0.001, 0.008, 0.7).air(toe, 0.05, (1700.0, 900.0), 0.8, 0.001, 0.007, 0.35).grains(0.0, 0.1, 8, (1500.0, 4500.0), (0.0008, 0.003), 0.3); }
                Cue::StepSoft => { t.grains(0.0, 0.16, 26, (900.0, 4200.0), (0.0008, 0.005), 0.6).air(0.0, 0.12, (500.0, 300.0), 0.8, 0.004, 0.02, 0.6); }
                Cue::StepWood => { let f = d.range(150.0, 200.0); t.ring(0.0, f, &[(1.0, 1.0, 0.03), (2.3, 0.6, 0.018), (3.9, 0.3, 0.010)], 0.8).air(toe, 0.04, (900.0, 600.0), 0.9, 0.001, 0.008, 0.3); }
                Cue::StepMetal => { let hz = d.range(260.0, 340.0); clang(&mut t, 0.0, hz, 0.045, 0.6); }
                _ => { t.grains(0.0, 0.2, 60, (2400.0, 8000.0), (0.0005, 0.002), 0.7).air(0.0, 0.12, (2200.0, 1300.0), 0.8, 0.006, 0.03, 0.45); }
            }
            t.done(0.5)
        }
        Cue::Land => { let mut t = tape(0.5); t.thump(0.0, (120.0, 42.0), 0.02, 0.07, 1.0).air(0.0, 0.1, (1000.0, 300.0), 0.7, 0.001, 0.02, 0.7).grains(0.02, 0.2, 14, (800.0, 3000.0), (0.001, 0.006), 0.4); t.done(0.65) }
        Cue::Jump => { let mut t = tape(0.3); t.whoosh(0.0, 0.2, (300.0, 900.0, 500.0), 0.8, 0.3, 0.8); t.done(0.28) }
        // What walks out there was a voice once.
        Cue::Groan => { let mut t = tape(1.9); let f = d.range(70.0, 96.0); throat(&mut t, 0.0, 1.6, &[(0.0, f), (0.6, f * 1.25), (1.6, f * 0.7)], &[(0.0, UR), (0.8, EH), (1.6, UR)], 1.3, 0.8, 1.0); speaker(&mut t); t.room(0.7, 0.2); t.done(0.7) }
        Cue::Growl => { let mut t = tape(1.2); t.growl(0.0, 1.0, (d.range(60.0, 80.0), 44.0), (900.0, 300.0), 0.03, (0.05, 0.4), 1.0); speaker(&mut t); t.done(0.75) }
        Cue::Shriek => { let mut t = tape(1.3); let f = d.range(420.0, 520.0); throat(&mut t, 0.0, 1.0, &[(0.0, f * 0.7), (0.15, f * 1.6), (1.0, f)], &[(0.0, EH), (0.4, EE), (1.0, EH)], 0.8, 1.0, 1.0); speaker(&mut t); t.room(1.0, 0.25); t.done(0.85) }
        Cue::Scream => { let mut t = tape(1.8); throat(&mut t, 0.0, 1.4, &[(0.0, 330.0), (0.2, 620.0), (1.0, 560.0), (1.4, 380.0)], &[(0.0, EH), (1.4, UR)], 0.95, 0.5, 1.0); t.drive(1.6).room(1.4, 0.35); t.done(0.8) }
        Cue::FoeStep => { let mut t = tape(0.7); t.thump(0.0, (d.range(86.0, 104.0), 34.0), 0.03, 0.10, 1.2); clang(&mut t, 0.02, 190.0, 0.05, 0.4); t.grains(0.02, 0.2, 10, (400.0, 1800.0), (0.002, 0.008), 0.3); t.done(0.85) }
        Cue::Servo => { let mut t = tape(0.7); let (a, b) = (d.range(210.0, 260.0), d.range(330.0, 420.0)); t.put(0.0, 0.5, move |s, _| { let k = s / 0.5; saw((s * slide(a, b, k)).fract(), a / RATE as f32) * swell(s, 0.5, 0.05, 0.12) }); t.low(2600.0).high(180.0); t.done(0.4) }
        Cue::WindUp => { let mut t = tape(0.8); t.put(0.0, 0.6, |s, _| { let hz = 120.0 + 520.0 * (s / 0.6).powi(2); ((s * hz * std::f32::consts::TAU).sin() * 0.6 + (s * hz * 2.0 * std::f32::consts::TAU).sin() * 0.3) * swell(s, 0.6, 0.1, 0.04) }); t.air(0.0, 0.6, (500.0, 3200.0), 1.2, 0.4, 0.2, 0.4).drive(1.8); t.done(0.6) }
        Cue::Break => { let mut t = tape(1.3); t.thump(0.0, (160.0, 38.0), 0.03, 0.12, 1.2); let hz = d.range(280.0, 380.0); clang(&mut t, 0.0, hz, 0.14, 1.0); clang(&mut t, 0.07, hz * 1.5, 0.08, 0.6); t.grains(0.0, 0.6, 60, (900.0, 6500.0), (0.001, 0.010), 0.9).drive(1.9).room(0.6, 0.16); t.done(0.95) }
        Cue::Fall => { let mut t = tape(1.2); t.thump(0.0, (110.0, 40.0), 0.03, 0.09, 1.0); clang(&mut t, 0.01, 210.0, 0.07, 0.7); for i in 0..5 { let (at, hz) = (0.12 + i as f32 * 0.09 * d.range(0.7, 1.3), d.range(320.0, 900.0)); clang(&mut t, at, hz, 0.04, 0.5 / (1.0 + i as f32)) } t.done(0.7) }
        Cue::Beep => { let mut t = tape(0.4); tone(&mut t, 0.0, 0.08, 1250.0, 1.0); tone(&mut t, 0.13, 0.08, 1250.0, 1.0); t.done(0.45) }
        Cue::Horn => { let mut t = tape(3.4); for (hz, k) in [(41.0, 1.0), (55.0, 0.8), (82.4, 0.5), (43.5, 0.5)] { t.put(0.0, 3.0, move |s, _| saw((s * hz).fract(), hz / RATE as f32) * swell(s, 3.0, 0.5, 1.1) * k); } t.low(700.0).drive(2.6).room(2.4, 0.4); t.done(0.95) }
        Cue::Hot => { let mut t = tape(1.6); t.thump(0.0, (120.0, 42.0), 0.05, 0.22, 1.2).air(0.0, 1.1, (300.0, 2400.0), 0.7, 0.12, 0.35, 0.7); for (i, n) in [38.0, 45.0, 50.0].into_iter().enumerate() { let hz = hertz(n); t.put(0.02 * i as f32, 1.1, move |s, _| saw((s * hz).fract(), hz / RATE as f32) * swell(s, 1.1, 0.03, 0.8) * 0.4); } t.low(2600.0).drive(2.2).room(1.0, 0.25); t.done(0.85) }
        Cue::Caw => { let mut t = tape(0.9); for (at, k) in [(0.0, 1.0), (0.2, 1.1), (0.44, 0.92)] { let f = d.range(610.0, 700.0) * k; throat(&mut t, at, 0.15, &[(0.0, f * 0.8), (0.03, f * 1.35), (0.15, f * 0.75)], &[(0.0, EH), (0.15, UR)], 0.6, 1.0, 1.0) } speaker(&mut t); t.room(0.7, 0.2); t.done(0.75) }
        Cue::Hatch => { let mut t = tape(1.4); throat(&mut t, 0.0, 1.0, &[(0.0, 120.0), (0.5, 210.0), (1.0, 90.0)], &[(0.0, UR), (0.5, EH), (1.0, UR)], 1.3, 1.0, 0.8); t.grains(0.15, 1.0, 46, (1400.0, 4600.0), (0.004, 0.02), 0.5); t.drive(1.8).room(0.9, 0.25); t.done(0.85) }
        Cue::Lob => { let mut t = tape(0.9); t.thump(0.0, (150.0, 48.0), 0.03, 0.12, 1.3).air(0.0, 0.3, (900.0, 260.0), 0.6, 0.001, 0.07, 0.9).whoosh(0.05, 0.6, (500.0, 1500.0, 700.0), 0.8, 0.4, 0.35); t.drive(1.8).room(0.6, 0.2); t.done(0.9) }
        Cue::Flash => { let mut t = tape(1.2); t.air(0.0, 0.05, (6500.0, 3000.0), 0.5, 0.0002, 0.012, 1.2).thump(0.0, (260.0, 110.0), 0.02, 0.05, 0.8); t.put(0.04, 1.0, |s, _| (s * std::f32::consts::TAU * (2600.0 + 2200.0 * s)).sin() * swell(s, 1.0, 0.3, 0.5) * 0.12); t.room(0.6, 0.2); t.done(0.8) }
        Cue::Bark => { let mut t = tape(0.6); for at in [0.0, 0.24] { throat(&mut t, at, 0.15, &[(0.0, 300.0), (0.05, 420.0), (0.15, 190.0)], &[(0.0, UR), (0.1, EH)], 0.9, 0.9, 1.0) } speaker(&mut t); t.done(0.75) }
        Cue::Blast => { let mut t = tape(2.6); t.air(0.0, 0.08, (6000.0, 1200.0), 0.5, 0.0002, 0.012, 1.4).thump(0.0, (130.0, 26.0), 0.05, 0.28, 1.6).thump(0.03, (70.0, 22.0), 0.08, 0.4, 1.0).air(0.0, 1.8, (1200.0, 110.0), 0.5, 0.004, 0.30, 1.0).grains(0.15, 1.3, 70, (400.0, 3600.0), (0.002, 0.012), 0.35).drive(3.0).room(1.6, 0.22); t.done(0.98) }
        Cue::Burn => { let mut t = tape(1.2); t.whoosh(0.0, 0.9, (240.0, 1100.0, 300.0), 0.6, 0.25, 1.0).grains(0.1, 0.9, 40, (900.0, 4600.0), (0.001, 0.005), 0.5); t.done(0.7) }
        Cue::Glass => { let mut t = tape(1.1); t.air(0.0, 0.05, (8000.0, 5000.0), 0.7, 0.0002, 0.008, 1.0); for _ in 0..22 { let at = d.unit().powi(2) * 0.6; let (hz, k) = (d.range(2300.0, 7200.0), d.range(0.2, 0.7)); t.ring(at, hz, &[(1.0, 1.0, 0.03), (1.6, 0.5, 0.02)], k); } t.done(0.7) }
        Cue::WoodHit | Cue::Knock => {
            let mut t = tape(0.9);
            let blows: &[f32] = if c == Cue::Knock { &[0.0, 0.19, 0.38] } else { &[0.0] };
            for at in blows { let hz = d.range(110.0, 140.0); t.ring(*at, hz, &[(1.0, 1.0, 0.045), (2.2, 0.7, 0.025), (3.7, 0.4, 0.014)], 1.0).thump(*at, (150.0, 60.0), 0.012, 0.04, 0.8).air(*at, 0.05, (1500.0, 600.0), 0.8, 0.0005, 0.010, 0.6); }
            t.drive(1.5).room(0.4, 0.15);
            t.done(0.85)
        }
        Cue::WoodBreak => { let mut t = tape(1.0); t.thump(0.0, (170.0, 60.0), 0.014, 0.05, 0.9).grains(0.0, 0.45, 60, (500.0, 3600.0), (0.002, 0.012), 1.0); for i in 0..4 { let hz = d.range(150.0, 420.0); t.ring(i as f32 * 0.05, hz, &[(1.0, 1.0, 0.03), (2.4, 0.6, 0.016)], 0.6); } t.drive(1.7); t.done(0.88) }
        Cue::Hammer => { let mut t = tape(0.6); t.thump(0.0, (210.0, 90.0), 0.010, 0.03, 1.0); clang(&mut t, 0.0, d.range(1000.0, 1250.0), 0.04, 0.8); t.ring(0.0, 160.0, &[(1.0, 1.0, 0.04), (2.3, 0.5, 0.02)], 0.6).room(0.3, 0.12); t.done(0.75) }
        Cue::DoorOpen => { let mut t = tape(1.0); click(&mut t, 0.0, 1100.0, 0.7); let f = d.range(240.0, 300.0); t.put(0.08, 0.6, move |s, dice| { let hz = f * (1.0 + 0.5 * s + 0.06 * dice.both()); saw((s * hz).fract(), hz / RATE as f32) * swell(s, 0.6, 0.1, 0.3) * (0.5 + 0.5 * (s * 61.0).sin()) * 0.5 }); t.low(2400.0).room(0.5, 0.2); t.done(0.45) }
        Cue::DoorShut => { let mut t = tape(0.7); t.thump(0.0, (130.0, 50.0), 0.016, 0.06, 1.0).ring(0.0, 140.0, &[(1.0, 1.0, 0.04), (2.4, 0.5, 0.02)], 0.7); click(&mut t, 0.03, 1200.0, 0.8); t.room(0.5, 0.18); t.done(0.7) }
        Cue::Chest => { let mut t = tape(1.1); click(&mut t, 0.0, 1300.0, 0.9); click(&mut t, 0.07, 900.0, 0.7); t.whoosh(0.08, 0.35, (300.0, 900.0, 1400.0), 1.0, 0.7, 0.4).thump(0.34, (150.0, 70.0), 0.012, 0.04, 0.6); bell(&mut t, 0.30, 74.0, 0.20, 0.35); bell(&mut t, 0.37, 81.0, 0.26, 0.30); t.done(0.65) }
        Cue::Locked => { let mut t = tape(0.4); for at in [0.0, 0.09, 0.15] { click(&mut t, at, 760.0, 0.8) } t.done(0.55) }
        Cue::Click | Cue::Lamp => { let mut t = tape(0.12); click(&mut t, 0.0, if c == Cue::Lamp { 2100.0 } else { 1700.0 }, 0.9); t.done(0.45) }
        // It winds up as such things did, and never quite gets to the top.
        Cue::Siren | Cue::SirenFar => {
            let mut t = tape(5.4);
            let mut p = 0.0_f32;
            t.put(0.0, 5.0, move |s, _| { let k = (s / 2.2).min(1.0) * if s > 3.2 { 1.0 - (s - 3.2) * 0.35 } else { 1.0 }; let hz = 170.0 + 330.0 * k; p = (p + hz / RATE as f32).fract(); (saw(p, hz / RATE as f32) * 0.6 + (p * std::f32::consts::TAU).sin() * 0.6) * swell(s, 5.0, 0.6, 1.4) });
            t.low(if c == Cue::SirenFar { 900.0 } else { 2600.0 }).drive(1.5).room(3.0, 0.45);
            t.done(0.8)
        }
        // The same machine, grown into something with a throat: two horns that never agree, up fast and slowly down past where
        // any siren stops, and something that breathes in it.
        Cue::Crier => {
            let mut t = tape(6.4);
            for (off, pan) in [(1.0_f32, 1.0_f32), (1.047, 0.8), (0.503, 0.7)] {
                let mut p = 0.0_f32;
                t.put(0.0, 6.0, move |s, _| {
                    let up = (s / 0.9).min(1.0);
                    let down = ((s - 3.4) / 2.6).clamp(0.0, 1.0);
                    let hz = off * (120.0 + 470.0 * up * up * (1.0 - 0.86 * down)) * (1.0 + 0.02 * (s * 34.0).sin() * (0.3 + down));
                    p = (p + hz / RATE as f32).fract();
                    let throat = 0.72 + 0.28 * (s * std::f32::consts::TAU * (23.0 - 15.0 * down)).sin();
                    (saw(p, hz / RATE as f32) * 0.6 + (p * std::f32::consts::TAU).sin() * 0.5) * throat * pan * swell(s, 6.0, 0.12, 1.2)
                });
            }
            t.air(0.0, 5.0, (900.0, 420.0), 1.4, 0.8, 1.6, 0.35).low(3200.0).drive(2.6).room(3.4, 0.5);
            t.done(0.95)
        }
        // From far off, to nobody: one long note that sinks.
        Cue::CrierFar => {
            let mut t = tape(7.4);
            let from = d.range(230.0, 290.0);
            for off in [1.0_f32, 1.012, 1.498] {
                let mut p = 0.0_f32;
                t.put(0.0, 7.0, move |s, _| { let hz = off * from * (1.0 - 0.42 * (s / 7.0).powi(2)) * (1.0 + 0.012 * (s * 4.1).sin()); p = (p + hz / RATE as f32).fract(); (p * std::f32::consts::TAU).sin() * swell(s, 7.0, 1.8, 3.0) * 0.45 });
            }
            t.low(800.0).drive(1.4).room(4.0, 0.6);
            t.done(0.7)
        }
        // It still reads something out. The words went long ago; how one says them did not.
        Cue::CrierTalk => {
            let mut t = tape(3.6);
            let mut at = 0.05;
            while at < 2.9 {
                let (long, hz, mouth) = (d.range(0.09, 0.26), d.range(78.0, 124.0), d.range(420.0, 1150.0));
                t.put(at, long, move |s, dice| { let voice = saw((s * hz).fract(), hz / RATE as f32); let open = (s * mouth * std::f32::consts::TAU).sin(); (voice * open + dice.both() * 0.12) * swell(s, long, 0.02, 0.05) });
                at += long + if d.unit() < 0.25 { d.range(0.18, 0.4) } else { d.range(0.01, 0.06) };
            }
            t.air(0.0, 3.3, (2600.0, 2200.0), 0.8, 0.05, 1.8, 0.10).high(320.0).low(2300.0).drive(2.8).room(2.6, 0.4);
            t.done(0.6)
        }
        // Every wire of it at once: the hum of the mains with all that rides on it, and sparks that jump across.
        Cue::MastHum => {
            let mut t = tape(4.4);
            for (times, loud) in [(1.0_f32, 1.0_f32), (2.0, 0.8), (3.0, 0.5), (6.0, 0.35), (12.05, 0.16)] {
                t.put(0.0, 4.0, move |s, _| (s * 50.0 * times * std::f32::consts::TAU).sin() * loud * (0.75 + 0.25 * (s * 7.3 * times.sqrt()).sin()) * swell(s, 4.0, 1.0, 1.2));
            }
            for _ in 0..9 { let at = d.range(0.5, 3.4); t.put(at, 0.16, |s, dice| dice.both() * f32::from(u8::from((s * 100.0).fract() < 0.35)) * (-s * 16.0).exp()); }
            t.drive(2.2).low(4200.0).room(2.4, 0.4);
            t.done(0.85)
        }
        // A fan as large as a door blows into cloth, and the cloth has found out how to laugh with it.
        Cue::TubeRoar => {
            let mut t = tape(3.8);
            t.air(0.0, 3.4, (300.0, 900.0), 1.1, 0.3, 1.2, 1.0);
            for n in 0..7 { let at = 0.3 + n as f32 * 0.34; let hz = d.range(150.0, 190.0) - n as f32 * 9.0; t.put(at, 0.26, move |s, _| { let f = hz * (1.0 - 0.9 * s); saw((s * f).fract(), f / RATE as f32) * (0.6 + 0.4 * (s * 190.0).sin()) * swell(s, 0.26, 0.02, 0.12) }); }
            t.grains(0.0, 3.2, 60, (200.0, 900.0), (0.01, 0.04), 0.5).low(2100.0).drive(2.0).room(2.2, 0.4);
            t.done(0.9)
        }
        Cue::Phone => { let mut t = tape(2.2); for at in [0.0, 1.0] { t.put(at, 0.75, |s, _| if (s * 22.0).fract() < 0.55 { (s * 1180.0 * std::f32::consts::TAU).sin() * 0.6 + (s * 1430.0 * std::f32::consts::TAU).sin() * 0.5 } else { 0.0 } * swell(s, 0.75, 0.01, 0.1)); } t.high(500.0).room(0.4, 0.15); t.done(0.55) }
        Cue::Bell => { let mut t = tape(4.0); t.ring(0.0, 196.0, &[(1.0, 1.0, 1.2), (2.0, 0.7, 0.8), (2.4, 0.5, 0.6), (3.0, 0.4, 0.4), (5.3, 0.2, 0.15)], 1.0).air(0.0, 0.05, (3000.0, 1500.0), 0.8, 0.0005, 0.01, 0.4).room(2.2, 0.3); t.done(0.75) }
        Cue::TrainHorn => { let mut t = tape(3.2); for hz in [233.0, 277.0, 349.0, 415.0] { for (at, long) in [(0.0, 0.8), (1.0, 1.7)] { t.put(at, long, move |s, _| saw((s * hz).fract(), hz / RATE as f32) * swell(s, long, 0.06, 0.35) * 0.4); } } t.low(2300.0).drive(1.6).room(2.6, 0.4); t.done(0.85) }
        Cue::Splash => { let mut t = tape(0.9); t.air(0.0, 0.4, (800.0, 2400.0), 0.7, 0.01, 0.09, 1.0).grains(0.05, 0.6, 50, (500.0, 2600.0), (0.004, 0.016), 0.7); t.done(0.6) }
        Cue::Shock => { let mut t = tape(0.7); t.put(0.0, 0.5, |s, dice| if dice.unit() < 0.5 { dice.both() * ((s * 60.0).fract() < 0.4) as u8 as f32 } else { 0.0 } * (-s * 5.0).exp()); t.high(1200.0).air(0.0, 0.04, (9000.0, 4000.0), 0.6, 0.0002, 0.008, 0.9); t.done(0.6) }
        Cue::Acid | Cue::Sizzle => { let mut t = tape(1.2); t.air(0.0, 1.0, (5200.0, 3000.0), 0.7, 0.05, 0.25, 0.7).grains(0.0, 0.9, 70, (1800.0, 6400.0), (0.0008, 0.004), 0.5); t.done(0.45) }
        Cue::Frost => { let mut t = tape(1.0); for _ in 0..16 { let (at, hz) = (d.unit() * 0.5, d.range(2600.0, 6200.0)); t.ring(at, hz, &[(1.0, 1.0, 0.06), (1.5, 0.4, 0.04)], 0.4); } t.air(0.0, 0.5, (6000.0, 2800.0), 0.8, 0.04, 0.12, 0.4); t.done(0.5) }
        Cue::Hurt => { let mut t = tape(0.6); t.thump(0.0, (180.0, 54.0), 0.018, 0.07, 1.2); clang(&mut t, 0.0, 240.0, 0.05, 0.6); t.air(0.0, 0.14, (1600.0, 400.0), 0.7, 0.001, 0.03, 0.8).drive(2.2); t.done(0.88) }
        Cue::Down => { let mut t = tape(2.0); t.put(0.0, 1.5, |s, _| { let hz = 320.0 * (-s * 1.5).exp() + 34.0; saw((s * hz).fract(), hz / RATE as f32) * swell(s, 1.5, 0.01, 0.7) }); t.low(1500.0).thump(0.0, (120.0, 34.0), 0.04, 0.2, 1.2).drive(1.8).room(1.0, 0.25); t.done(0.85) }
        Cue::Up => { let mut t = tape(1.4); t.put(0.0, 0.6, |s, _| { let hz = 60.0 + 420.0 * (s / 0.6).powi(2); saw((s * hz).fract(), hz / RATE as f32) * swell(s, 0.6, 0.05, 0.1) * 0.5 }); t.low(2200.0); for (i, n) in [67.0, 72.0, 79.0].into_iter().enumerate() { bell(&mut t, 0.45 + i as f32 * 0.08, n, 0.25, 0.5) } t.done(0.7) }
        Cue::Heal => { let mut t = tape(1.0); t.air(0.0, 0.3, (900.0, 3200.0), 1.0, 0.1, 0.10, 0.4); for (i, n) in [69.0, 74.0, 78.0].into_iter().enumerate() { bell(&mut t, i as f32 * 0.09, n, 0.2, 0.5) } t.done(0.55) }
        Cue::Eat => { let mut t = tape(0.8); for at in [0.0, 0.22, 0.43] { t.grains(at, 0.12, 22, (500.0, 2800.0), (0.002, 0.008), 0.8).air(at, 0.08, (900.0, 500.0), 1.0, 0.004, 0.02, 0.5); } t.done(0.5) }
        Cue::Pick => { let mut t = tape(0.4); t.whoosh(0.0, 0.12, (700.0, 1900.0, 1500.0), 1.0, 0.5, 0.5); let n = d.range(-1.0, 1.0).round() * 2.0; bell(&mut t, 0.05, 79.0 + n, 0.05, 0.6); bell(&mut t, 0.09, 86.0 + n, 0.06, 0.4); t.done(0.45) }
        Cue::Coin => { let mut t = tape(0.7); for at in [0.0, 0.05, 0.12, 0.17] { let hz = d.range(3000.0, 4400.0); t.ring(at, hz, &[(1.0, 1.0, 0.05), (1.6, 0.5, 0.03), (2.7, 0.3, 0.015)], 0.6); } t.done(0.45) }
        Cue::Rare => { let mut t = tape(1.6); for (i, n) in [62.0, 69.0, 74.0, 78.0, 81.0].into_iter().enumerate() { bell(&mut t, i as f32 * 0.055, n, 0.35, 0.5) } t.room(1.0, 0.25); t.done(0.65) }
        Cue::Storied => { let mut t = tape(3.0); t.thump(0.0, (90.0, 36.0), 0.06, 0.3, 0.9); for (i, n) in [50.0, 57.0, 62.0, 66.0, 69.0, 74.0, 81.0].into_iter().enumerate() { bell(&mut t, i as f32 * 0.07, n, 0.8, 0.5) } t.air(0.0, 1.4, (700.0, 5200.0), 0.9, 0.5, 0.4, 0.25).room(2.0, 0.35); t.done(0.85) }
        Cue::LevelUp => { let mut t = tape(2.4); t.thump(0.0, (100.0, 40.0), 0.05, 0.2, 0.8); for (i, n) in [55.0, 62.0, 67.0, 71.0, 74.0, 79.0].into_iter().enumerate() { bell(&mut t, 0.09 * i as f32, n, 0.5, 0.55) } t.whoosh(0.0, 0.7, (300.0, 2600.0, 5000.0), 0.9, 0.7, 0.35).room(1.4, 0.3); t.done(0.8) }
        Cue::Perk | Cue::Skill => { let mut t = tape(1.3); for (i, n) in [67.0, 74.0, 79.0].into_iter().enumerate() { bell(&mut t, 0.07 * i as f32, n, 0.3, 0.5) } t.room(0.8, 0.2); t.done(if c == Cue::Perk { 0.65 } else { 0.5 }) }
        Cue::Quest => { let mut t = tape(1.4); for (i, n) in [62.0, 65.0, 69.0].into_iter().enumerate() { bell(&mut t, 0.13 * i as f32, n, 0.32, 0.5) } t.done(0.6) }
        Cue::QuestDone => { let mut t = tape(2.2); for (i, n) in [62.0, 66.0, 69.0, 74.0, 78.0, 81.0].into_iter().enumerate() { bell(&mut t, 0.10 * i as f32, n, 0.45, 0.5) } t.room(1.2, 0.3); t.done(0.75) }
        Cue::Page => { let mut t = tape(0.5); t.air(0.0, 0.22, (2200.0, 5200.0), 0.8, 0.05, 0.06, 0.7).grains(0.0, 0.25, 24, (2400.0, 7000.0), (0.0006, 0.003), 0.4); t.done(0.4) }
        Cue::Ping => { let mut t = tape(0.7); bell(&mut t, 0.0, 81.0, 0.12, 0.8); bell(&mut t, 0.09, 88.0, 0.2, 0.7); t.done(0.55) }
        Cue::Craft => { let mut t = tape(1.0); clang(&mut t, 0.0, 700.0, 0.05, 0.7); clang(&mut t, 0.14, 820.0, 0.05, 0.6); t.grains(0.2, 0.2, 18, (1500.0, 4500.0), (0.001, 0.004), 0.4); bell(&mut t, 0.32, 76.0, 0.22, 0.5); bell(&mut t, 0.39, 83.0, 0.26, 0.4); t.done(0.6) }
        Cue::Good => { let mut t = tape(0.5); clang(&mut t, 0.0, 900.0, 0.03, 0.4); bell(&mut t, 0.0, 83.0, 0.12, 0.8); t.done(0.55) }
        Cue::Miss => { let mut t = tape(0.4); t.thump(0.0, (150.0, 90.0), 0.02, 0.04, 0.9); tone(&mut t, 0.0, 0.14, 155.0, 0.6); t.done(0.5) }
        Cue::Sleep => { let mut t = tape(2.4); for (i, n) in [69.0, 65.0, 62.0, 57.0].into_iter().enumerate() { bell(&mut t, 0.28 * i as f32, n, 0.6, 0.5) } t.low(2400.0).room(1.6, 0.35); t.done(0.5) }
        Cue::Start => { let mut t = tape(1.6); for i in 0..5 { t.thump(i as f32 * 0.13, (90.0, 60.0), 0.03, 0.05, 0.8).air(i as f32 * 0.13, 0.08, (900.0, 500.0), 0.9, 0.01, 0.03, 0.5); } t.growl(0.62, 0.9, (46.0, 70.0), (1400.0, 600.0), 0.05, (0.03, 0.4), 1.2).drive(1.8); t.done(0.8) }
        Cue::Stall => { let mut t = tape(1.2); for i in 0..6 { t.thump(i as f32 * (0.10 + i as f32 * 0.02), (90.0, 50.0), 0.03, 0.05, 0.9 - i as f32 * 0.12).air(i as f32 * (0.10 + i as f32 * 0.02), 0.06, (800.0, 400.0), 0.9, 0.01, 0.03, 0.4); } t.done(0.65) }
        // Two beats left out, and a pop behind.
        Cue::Cough => { let mut t = tape(0.7); for (at, hard) in [(0.0, 0.9), (0.11, 0.5), (0.3, 1.1)] { t.thump(at, (95.0, 46.0), 0.02, 0.05, hard).air(at, 0.07, (1100.0, 420.0), 0.9, 0.005, 0.03, 0.5 * hard); } t.drive(1.6).done(0.7) }
        // All the air goes out of the land, and then it is over one: as low as anything goes, with a choir that is none in it.
        Cue::Arrives => { let mut t = tape(6.5); t.air(0.0, 1.6, (200.0, 2600.0), 0.8, 1.4, 0.15, 0.7); t.thump(1.55, (70.0, 22.0), 0.18, 0.9, 1.7).thump(1.62, (44.0, 18.0), 0.3, 1.6, 1.2); t.growl(1.55, 4.2, (34.0, 27.0), (700.0, 180.0), 0.08, (0.05, 2.6), 1.1); for (i, hz) in [87.3, 92.5, 130.8, 138.6].into_iter().enumerate() { t.put(1.6, 4.4, move |s, dice| { let hz = hz * (1.0 - 0.02 * s) * (1.0 + 0.004 * dice.both()); (s * hz * std::f32::consts::TAU).sin().tanh() * swell(s, 4.4, 0.5 + 0.2 * i as f32, 2.6) * 0.16 }); } t.grains(1.6, 2.2, 90, (200.0, 1800.0), (0.004, 0.03), 0.5).drive(1.5).room(2.2, 0.35); t.done(0.97) }
        Cue::Stomp => { let mut t = tape(1.9); t.thump(0.0, (62.0, 24.0), 0.05, 0.42, 1.6).air(0.0, 0.5, (900.0, 160.0), 0.9, 0.005, 0.2, 0.7); t.grains(0.05, 0.9, 50, (300.0, 2600.0), (0.003, 0.02), 0.5).drive(1.9).room(1.4, 0.3); t.done(0.95) }
        // Something is behind you.
        Cue::Sting => { let mut t = tape(1.6); for hz in [311.0, 329.6, 466.2, 493.9] { t.put(0.0, 1.3, move |s, _| saw((s * hz).fract(), hz / RATE as f32) * swell(s, 1.3, 0.01, 1.0) * 0.22); } t.low(2600.0).room(1.2, 0.3); t.done(0.5) }
        Cue::Crash => { let mut t = tape(1.5); t.thump(0.0, (140.0, 34.0), 0.04, 0.16, 1.4); clang(&mut t, 0.0, 230.0, 0.12, 1.0); clang(&mut t, 0.05, 390.0, 0.10, 0.7); t.grains(0.0, 0.8, 80, (600.0, 6000.0), (0.002, 0.012), 0.8).drive(2.4).room(0.6, 0.15); t.done(0.96) }
        Cue::CarHorn => { let mut t = tape(0.9); for hz in [370.0, 466.0] { t.put(0.0, 0.7, move |s, _| saw((s * hz).fract(), hz / RATE as f32) * swell(s, 0.7, 0.02, 0.08) * 0.5); } t.low(3000.0).drive(1.6).room(0.6, 0.2); t.done(0.75) }
        Cue::Tyre => { let mut t = tape(1.0); let f = d.range(760.0, 860.0); t.put(0.0, 0.8, move |s, dice| { let hz = f * (1.0 - 0.15 * s) * (1.0 + 0.015 * dice.both()); (s * hz * std::f32::consts::TAU).sin().tanh() * swell(s, 0.8, 0.06, 0.4) * 0.5 }); t.air(0.0, 0.8, (1800.0, 1100.0), 1.0, 0.05, 0.3, 0.5); t.done(0.45) }
        Cue::CarDoor => { let mut t = tape(0.6); t.thump(0.0, (110.0, 46.0), 0.02, 0.07, 1.1); click(&mut t, 0.0, 900.0, 0.8); clang(&mut t, 0.01, 260.0, 0.03, 0.4); t.done(0.7) }
        Cue::Move => { let mut t = tape(0.08); click(&mut t, 0.0, 2300.0, 0.6); tone(&mut t, 0.0, 0.03, 620.0, 0.3); t.done(0.24) }
        Cue::Accept => { let mut t = tape(0.4); click(&mut t, 0.0, 1500.0, 0.8); t.thump(0.0, (240.0, 130.0), 0.008, 0.02, 0.5); bell(&mut t, 0.02, 74.0, 0.10, 0.5); bell(&mut t, 0.06, 81.0, 0.14, 0.35); t.done(0.45) }
        Cue::Back => { let mut t = tape(0.3); click(&mut t, 0.0, 1200.0, 0.7); bell(&mut t, 0.02, 69.0, 0.07, 0.5); bell(&mut t, 0.06, 62.0, 0.09, 0.4); t.done(0.38) }
        Cue::Deny => { let mut t = tape(0.3); tone(&mut t, 0.0, 0.07, 196.0, 0.8); tone(&mut t, 0.10, 0.10, 165.0, 0.8); t.drive(1.5); t.done(0.38) }
        Cue::Whistle => { let mut t = tape(1.0); for (at, long) in [(0.0, 0.16), (0.24, 0.55)] { t.put(at, long, move |s, dice| { let hz = 2350.0 + 130.0 * (s * 34.0 * std::f32::consts::TAU).sin(); ((s * hz * std::f32::consts::TAU).sin() * 0.7 + dice.both() * 0.16) * swell(s, long, 0.012, 0.05) }); } t.high(900.0).room(0.8, 0.2); t.done(0.5) }
        // Many voices, none of them quite the same, and hands.
        Cue::Cheer => {
            let mut t = tape(3.0);
            for _ in 0..16 { let (at, hz, long) = (d.range(0.0, 0.35), d.range(190.0, 460.0), d.range(1.0, 2.0)); let mut p = 0.0_f32; t.put(at, long, move |s, dice| { let hz = hz * (1.0 + 0.22 * (s * 2.4).sin().max(0.0) + 0.02 * dice.both()); p = (p + hz / RATE as f32).fract(); (saw(p, hz / RATE as f32) * 0.16 + dice.both() * 0.03) * swell(s, long, 0.12, 0.6) }); }
            t.grains(0.15, 2.3, 210, (900.0, 3200.0), (0.002, 0.007), 0.5).low(2800.0).high(220.0).room(1.6, 0.35);
            t.done(0.62)
        }
        Cue::Ding => { let mut t = tape(1.0); t.ring(0.0, d.range(1480.0, 1620.0), &[(1.0, 1.0, 0.28), (2.76, 0.5, 0.12), (5.4, 0.25, 0.05)], 1.0).thump(0.0, (420.0, 200.0), 0.006, 0.012, 0.6).room(0.5, 0.15); t.done(0.6) }
        Cue::Kick => { let mut t = tape(0.4); t.thump(0.0, (190.0, 78.0), 0.012, 0.05, 1.2).air(0.0, 0.03, (1800.0, 700.0), 0.7, 0.0008, 0.012, 0.5).ring(0.0, 230.0, &[(1.0, 0.7, 0.05)], 0.5); t.done(0.75) }
        Cue::Clap => { let mut t = tape(0.7); for at in [0.0, 0.007, 0.016] { t.air(at, 0.10, (1500.0, 1100.0), 1.1, 0.0004, 0.016, 1.0); } t.thump(0.0, (240.0, 130.0), 0.006, 0.02, 0.5).room(0.6, 0.22); t.done(0.8) }
        Cue::Rolls => { let mut t = tape(1.1); for i in 0..9_u8 { let at = f32::from(i) * 0.05 + f32::from(i).powi(2) * 0.005 + d.range(0.0, 0.02); let k = 1.0 - f32::from(i) * 0.08; t.ring(at, d.range(1700.0, 2700.0), &[(1.0, 1.0, 0.012), (1.7, 0.6, 0.007)], k).thump(at, (330.0, 210.0), 0.004, 0.012, 0.5 * k); } t.done(0.6) }
        Cue::Reel => { let mut t = tape(0.6); for i in 0..8_u8 { click(&mut t, f32::from(i) * 0.05, 1300.0 + 60.0 * f32::from(i), 0.7); } t.air(0.0, 0.4, (500.0, 1100.0), 0.8, 0.03, 0.14, 0.4); t.done(0.55) }
        Cue::Dig => { let mut t = tape(0.7); t.thump(0.0, (130.0, 62.0), 0.012, 0.05, 0.8).air(0.0, 0.12, (2600.0, 1100.0), 0.7, 0.002, 0.035, 0.9).grains(0.08, 0.45, 60, (500.0, 2400.0), (0.001, 0.006), 0.6); t.done(0.6) }
        // A ton of it, rolling aside.
        Cue::Vault => { let mut t = tape(3.4); clang(&mut t, 0.0, 190.0, 0.5, 1.0); t.thump(0.0, (90.0, 38.0), 0.03, 0.14, 1.2); t.put(0.35, 2.4, |s, dice| { let hz = 46.0 + 10.0 * (s * 3.0).sin(); (saw((s * hz).fract(), hz / RATE as f32) * 0.5 + dice.both() * 0.28) * swell(s, 2.4, 0.3, 0.5) }); t.low(1500.0); clang(&mut t, 2.75, 150.0, 0.4, 0.9); t.thump(2.75, (80.0, 34.0), 0.03, 0.16, 1.2).drive(1.4).room(1.8, 0.3); t.done(0.85) }
        // ---- What a hand is laid on ----
        // A voice out of a small loudspeaker: how it goes up and down is heard, and not what it says.
        Cue::Telly => {
            let mut t = tape(1.6);
            let f = d.range(112.0, 138.0);
            let mut at = 0.0;
            while at < 1.25 {
                let long = d.range(0.1, 0.24);
                let mouths = [AH, EH, OO, EE, UR];
                let (from, to) = (mouths[d.range(0.0, 4.99) as usize], mouths[d.range(0.0, 4.99) as usize]);
                let up = f * d.range(0.85, 1.3);
                throat(&mut t, at, long, &[(0.0, up), (long, up * 0.88)], &[(0.0, from), (long, to)], 1.0, 0.15, 0.8);
                at += long + d.range(0.01, 0.07);
            }
            t.high(320.0).lift(1400.0, 1.4, 1.2).low(3400.0).drive(1.3);
            t.done(0.42)
        }
        // An audience that was recorded once, and has laughed ever since.
        Cue::Laugh => {
            let mut t = tape(2.4);
            for _ in 0..11 {
                let (f, at) = (d.range(120.0, 290.0), d.range(0.0, 0.5));
                for i in 0..d.range(4.0, 8.0) as usize { let k = i as f32; throat(&mut t, at + k * 0.17, 0.11, &[(0.0, f * (1.1 - k * 0.04)), (0.11, f * (0.95 - k * 0.04))], &[(0.0, AH), (0.11, EH)], 1.0, 0.2, 0.3 * (1.0 - k * 0.1)) }
            }
            t.high(300.0).low(3600.0).room(0.6, 0.25);
            t.done(0.4)
        }
        Cue::Flush => { let mut t = tape(3.2); click(&mut t, 0.0, 700.0, 0.6); t.put(0.05, 2.6, |s, dice| dice.both() * swell(s, 2.6, 0.25, 0.7) * (0.7 + 0.3 * (s * 23.0).sin())); t.low(1900.0).high(180.0).grains(0.4, 2.2, 90, (300.0, 1300.0), (0.004, 0.018), 0.5).room(0.5, 0.2); t.done(0.6) }
        Cue::Hollow => { let mut t = tape(0.9); for at in [0.0, 0.2] { t.thump(at, (190.0, 120.0), 0.01, 0.06, 1.0).ring(at, 164.0, &[(1.0, 1.0, 0.11), (1.9, 0.5, 0.06), (3.2, 0.2, 0.03)], 0.9).air(at, 0.03, (1500.0, 800.0), 0.8, 0.0006, 0.008, 0.4); } t.room(0.9, 0.35); t.done(0.65) }
        Cue::Buzz => { let mut t = tape(1.1); t.put(0.0, 0.9, |s, dice| { let on = if (s * 13.0).fract() < 0.6 || s > 0.5 { 1.0 } else { 0.15 }; saw((s * 100.0).fract(), 100.0 / RATE as f32) * on * swell(s, 0.9, 0.01, 0.2) * 0.5 + dice.both() * 0.05 * on }); t.high(240.0).low(4200.0); click(&mut t, 0.0, 2600.0, 0.5); t.done(0.4) }
        Cue::Quack => { let mut t = tape(0.6); let f = d.range(390.0, 470.0); for at in [0.0, 0.17] { t.put(at, 0.13, move |s, dice| { let hz = f * (1.0 - 1.6 * s); (saw((s * hz).fract(), hz / RATE as f32) * 0.7 + dice.both() * 0.1) * swell(s, 0.13, 0.006, 0.05) }); } t.lift(1250.0, 3.0, 2.2).high(350.0).low(4000.0); t.done(0.6) }
        Cue::Dial => { let mut t = tape(0.4); let n = (d.unit() * 3.99).floor(); tone(&mut t, 0.0, 0.16, 697.0 + 76.0 * n, 0.5); tone(&mut t, 0.0, 0.16, 1209.0 + 127.0 * n, 0.5); click(&mut t, 0.0, 1800.0, 0.4); t.low(3000.0); t.done(0.32) }
        Cue::Spray => { let mut t = tape(2.0); t.air(0.0, 1.7, (6200.0, 2400.0), 0.5, 0.02, 0.8, 1.0).thump(0.0, (120.0, 70.0), 0.02, 0.05, 0.7); t.done(0.55) }
        Cue::Creak => { let mut t = tape(1.0); let f = d.range(210.0, 330.0); t.put(0.0, 0.75, move |s, dice| { let hz = f * (1.0 + 0.35 * (s * 3.4).sin() + 0.04 * dice.both()); let p = (s * hz * 0.23).fract(); (if p < 0.09 { 1.0 - p / 0.09 } else { 0.0 }) * swell(s, 0.75, 0.08, 0.2) }); t.lift(700.0, 4.0, 3.0).lift(1500.0, 5.0, 2.0).high(260.0).low(4000.0); t.done(0.42) }
        Cue::Tick => { let mut t = tape(0.12); click(&mut t, 0.0, d.range(1900.0, 2300.0), 0.9); t.done(0.34) }
        Cue::Thunk => { let mut t = tape(0.5); t.thump(0.0, (170.0, 68.0), 0.01, 0.05, 1.2); click(&mut t, 0.0, 900.0, 0.6); click(&mut t, 0.07, 640.0, 0.4); t.done(0.65) }
        // One pure note: it is played at four speeds.
        Cue::Note => { let mut t = tape(2.2); t.ring(0.0, 392.0, &[(1.0, 1.0, 0.55), (2.0, 0.4, 0.32), (3.0, 0.22, 0.2), (4.2, 0.1, 0.08)], 0.9).air(0.0, 0.03, (3000.0, 1500.0), 0.8, 0.0006, 0.008, 0.2).room(1.2, 0.3); t.done(0.6) }
        Cue::Slides => { let mut t = tape(1.2); t.air(0.0, 0.85, (900.0, 500.0), 0.9, 0.12, 0.35, 0.35).thump(0.86, (120.0, 60.0), 0.01, 0.05, 0.7); clang(&mut t, 0.88, 240.0, 0.04, 0.3); t.low(2600.0).room(0.5, 0.2); t.done(0.45) }
        Cue::Muzak => {
            // Eight slow bars of something nobody ever asked for, out of a very small loudspeaker.
            let mut t = tape(7.2);
            for (n, (note, long)) in [(72.0, 0.4), (76.0, 0.2), (79.0, 0.6), (77.0, 0.2), (76.0, 0.4), (74.0, 0.6), (70.0, 0.2), (74.0, 0.4), (77.0, 0.6), (76.0, 0.2), (72.0, 0.8)].into_iter().enumerate() {
                let at: f32 = [0.0, 0.6, 1.0, 1.8, 2.2, 2.6, 3.4, 3.8, 4.2, 5.0, 5.4][n];
                tone(&mut t, at, long, hertz(note), 0.34);
            }
            for n in 0..8 { let root = [48.0, 48.0, 53.0, 53.0, 46.0, 46.0, 48.0, 43.0][n]; for (k, up) in [(0.0, 0.0), (0.4, 7.0)] { tone(&mut t, n as f32 * 0.8 + k, 0.24, hertz(root + up), 0.3); t.air(n as f32 * 0.8 + k + 0.2, 0.03, (6000.0, 5000.0), 0.8, 0.001, 0.01, 0.12); } }
            t.high(380.0).low(3000.0).room(0.4, 0.2);
            t.done(0.3)
        }
        Cue::Chime => { let mut t = tape(2.4); bell(&mut t, 0.0, 76.0, 0.5, 0.9); bell(&mut t, 0.42, 72.0, 0.7, 0.9); t.room(1.0, 0.25); t.done(0.6) }
        Cue::Static => { let mut t = tape(1.4); t.put(0.0, 1.2, |s, dice| { let k = 0.35 + 0.65 * ((s * 7.0).sin() * (s * 17.3).sin()).abs(); (dice.both() * k + 0.18 * (s * (500.0 + 900.0 * (s * 1.7).sin()) * std::f32::consts::TAU).sin()) * swell(s, 1.2, 0.02, 0.3) }); t.high(420.0).low(5200.0); click(&mut t, 0.0, 1500.0, 0.6); t.done(0.4) }
        // A door somewhere in the head that opens.
        Cue::Secret => { let mut t = tape(4.4); t.thump(0.0, (82.0, 40.0), 0.05, 0.3, 0.7); for (i, n) in [57.0, 64.0, 68.0, 71.0, 76.0, 80.0, 83.0, 88.0].into_iter().enumerate() { bell(&mut t, 0.13 * i as f32, n, 0.7, 0.45) } t.air(0.2, 2.0, (500.0, 5200.0), 0.8, 0.9, 0.7, 0.16).room(2.6, 0.45); t.done(0.8) }
        Cue::Squeak => { let mut t = tape(0.4); let f = d.range(1100.0, 1500.0); t.put(0.0, 0.22, move |s, dice| { let hz = f * (1.0 + 2.2 * s * (0.22 - s) * 20.0); ((s * hz * std::f32::consts::TAU).sin() * 0.7 + dice.both() * 0.12) * swell(s, 0.22, 0.01, 0.06) }); t.done(0.45) }
        // Up with a hiss, a crack, and then it rains.
        Cue::Rocket => { let mut t = tape(3.0); t.put(0.0, 0.5, |s, dice| (dice.both() * 0.3 + (s * (900.0 + 1500.0 * s) * std::f32::consts::TAU).sin() * 0.22) * swell(s, 0.5, 0.05, 0.12)); t.thump(0.5, (150.0, 42.0), 0.03, 0.13, 1.2).air(0.5, 0.3, (4200.0, 900.0), 0.6, 0.001, 0.07, 1.0).grains(0.62, 1.6, 170, (2600.0, 7800.0), (0.0006, 0.004), 0.55).room(2.6, 0.4); t.done(0.75) }
        // A string, plucked: noise that goes round and round until it is a note.
        Cue::Pluck => {
            let mut t = tape(1.8);
            let hz = hertz([52.0, 55.0, 57.0][d.range(0.0, 2.99) as usize]);
            let mut line: Vec<f32> = (0..(RATE as f32 / hz) as usize).map(|_| d.both()).collect();
            let mut i = 0;
            t.put(0.0, 1.7, move |_, _| { let n = (i + 1) % line.len(); let v = line[i]; line[i] = (v + line[n]) * 0.498; i = n; v });
            t.low(3800.0).room(0.5, 0.15);
            t.done(0.6)
        }
    }
}

fn bed(b: Bed, seed: u32) -> Vec<i16> {
    let long = if b == Bed::Heart { 1.0 } else { 9.0 };
    let mut t = Tape::new(long + 1.0, seed);
    let whole = long + 1.0;
    match b {
        Bed::Wind | Bed::Trees | Bed::Snow => {
            let (low, high) = match b { Bed::Wind => (260.0, 620.0), Bed::Trees => (500.0, 1500.0), _ => (420.0, 1100.0) };
            for i in 0..5 { let at = i as f32 * whole / 5.0 - 1.0; let hz = t.dice.range(low, high); let k = t.dice.range(0.5, 1.0); t.whoosh(at.max(0.0), 4.0, (low * 0.6, hz, low * 0.7), 1.3, 0.5, k); }
            t.air(0.0, whole, (low * 0.6, low * 0.6), 0.6, 0.01, 99.0, 0.30);
            if b == Bed::Trees { t.grains(0.0, whole, 130, (2200.0, 6800.0), (0.002, 0.010), 0.10); }
        }
        Bed::Room => { t.air(0.0, whole, (130.0, 130.0), 0.8, 0.01, 99.0, 0.8).put(0.0, whole, |s, _| (s * 50.0 * std::f32::consts::TAU).sin() * 0.12 + (s * 100.0 * std::f32::consts::TAU).sin() * 0.06).grains(0.0, whole, 12, (700.0, 2600.0), (0.002, 0.008), 0.18); }
        Bed::Fire => { t.air(0.0, whole, (320.0, 320.0), 0.6, 0.01, 99.0, 0.5).grains(0.0, whole, 190, (900.0, 5200.0), (0.0006, 0.006), 0.8); }
        Bed::Rain => { t.air(0.0, whole, (3400.0, 3400.0), 0.5, 0.01, 99.0, 0.4).grains(0.0, whole, 700, (1300.0, 5600.0), (0.0006, 0.003), 0.4); }
        // Four strokes to a turn, at a pace the mixer can bend.
        Bed::Engine => { t.put(0.0, whole, |s, dice| { let p = (s * 48.0).fract(); let beat = (s * 12.0).fract(); (saw(p, 48.0 / RATE as f32) * 0.6 + (-p * 9.0).exp() * 0.9 + dice.both() * 0.10) * (0.82 + 0.18 * (beat * std::f32::consts::TAU).sin()) }); t.low(900.0).drive(2.0); }
        // Weight on rails, and the joint under one pair of wheels after the other.
        Bed::Train => {
            t.air(0.0, whole, (110.0, 110.0), 0.8, 0.01, 99.0, 0.9).air(0.0, whole, (420.0, 420.0), 0.5, 0.01, 99.0, 0.16);
            for i in 0..11 { let at = i as f32 * 0.9; t.thump(at, (95.0, 48.0), 0.02, 0.07, 0.8).thump(at + 0.17, (88.0, 44.0), 0.02, 0.07, 0.6); }
        }
        Bed::Heart => { t.thump(0.0, (72.0, 40.0), 0.03, 0.08, 1.0).thump(0.26, (62.0, 36.0), 0.03, 0.08, 0.7); t.level(0.8); t.s.truncate(RATE as usize); return t.ink(); }
    }
    let mut t = t.looped(1.0);
    t.level(0.6).ink()
}

fn far(f: Far, seed: u32, d: &mut Dice) -> Vec<i16> {
    let mut t = Tape::new(3.4, seed);
    match f {
        Far::Creak => { let hz = d.range(90.0, 150.0); t.put(0.0, 1.4, move |s, dice| { let hz = hz * (1.0 + 0.4 * (s * 2.0).sin() + 0.05 * dice.both()); saw((s * hz).fract(), hz / RATE as f32) * swell(s, 1.4, 0.4, 0.5) }); t.low(1400.0); }
        Far::Metal => { let hz = d.range(150.0, 260.0); clang(&mut t, 0.0, hz, 0.5, 0.9); clang(&mut t, 0.5, hz * 0.9, 0.3, 0.4); }
        Far::Howl => { let f = d.range(180.0, 240.0); throat(&mut t, 0.0, 2.4, &[(0.0, f), (0.6, f * 1.8), (1.6, f * 1.7), (2.4, f)], &[(0.0, UR), (2.4, EH)], 1.1, 0.4, 1.0); speaker(&mut t); }
        Far::Owl => for (at, long) in [(0.0, 0.25), (0.5, 0.15), (0.75, 0.5)] { t.put(at, long, move |s, _| (s * 390.0 * std::f32::consts::TAU).sin() * swell(s, long, 0.05, long * 0.5)); },
        Far::Static => { t.put(0.0, 1.6, |s, dice| if (s * 9.0).sin() * (s * 23.0).sin() > -0.2 { dice.both() } else { 0.0 } * swell(s, 1.6, 0.1, 0.4) * 0.4); throat(&mut t, 0.3, 0.9, &[(0.0, 130.0), (0.4, 160.0), (0.9, 110.0)], &[(0.0, EH), (0.3, UR), (0.6, EE), (0.9, UR)], 1.0, 0.3, 0.9); speaker(&mut t); }
        Far::Shots => for i in 0..3 { let at = i as f32 * d.range(0.2, 0.5); t.thump(at, (120.0, 40.0), 0.02, 0.1, 0.9).air(at, 0.5, (700.0, 150.0), 0.5, 0.004, 0.10, 0.6); },
        Far::Rumble => { t.air(0.0, 3.0, (120.0, 60.0), 0.7, 0.8, 0.9, 1.0).thump(0.6, (50.0, 26.0), 0.1, 0.5, 0.6); }
        Far::Drip => for at in [0.0, 0.8, 1.7] { let hz = d.range(1200.0, 1900.0); t.put(at, 0.09, move |s, _| (s * (hz + s * 9000.0) * std::f32::consts::TAU).sin() * (-s * 50.0).exp()); },
        Far::Settle => { t.grains(0.0, 0.9, 26, (300.0, 1900.0), (0.003, 0.014), 0.8).thump(0.1, (90.0, 50.0), 0.02, 0.07, 0.6); }
    }
    t.room(2.0, 0.4);
    t.done(0.6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_makes_a_sound_and_none_of_it_is_too_long() {
        use Cue::*;
        let mut all: Vec<Sound> = [
            Pistol, Revolver, Smg, Rifle, Long, Shotgun, Heavy, Launcher, Zap, Hush, Dry, MagOut, MagIn, Rack, Shell, Swap, Aim, Jam, Whoosh, WhooshBig, Clang, Thud, Crunch, Ring, Block, Parry, Dodge, StepHard, StepSoft, StepWood, StepMetal, StepSnow, Land, Jump,
            Groan, Growl, Shriek, Scream, FoeStep, Servo, WindUp, Break, Fall, Beep, Horn, Bark, Caw, Hot, Hatch, Lob, Flash, Crier, CrierFar, CrierTalk, MastHum, TubeRoar, Blast, Burn, Glass, WoodHit, WoodBreak, Hammer, DoorOpen, DoorShut, Chest, Locked, Click, Siren, SirenFar, Phone, Bell, Knock, TrainHorn, Splash, Shock, Acid, Frost,
            Hurt, Down, Up, Heal, Eat, Pick, Coin, Rare, Storied, LevelUp, Perk, Skill, Quest, QuestDone, Page, Lamp, Ping, Craft, Good, Miss, Sleep, Sizzle, Start, Stall, Cough, Arrives, Stomp, Sting, Crash, CarHorn, Tyre, CarDoor, Move, Accept, Back, Deny, Pluck,
        ].map(Sound::Cue).into();
        all.extend([Bed::Wind, Bed::Trees, Bed::Snow, Bed::Room, Bed::Fire, Bed::Rain, Bed::Engine, Bed::Heart, Bed::Train].map(Sound::Bed));
        all.extend([Far::Creak, Far::Metal, Far::Howl, Far::Owl, Far::Static, Far::Shots, Far::Rumble, Far::Drip, Far::Settle].map(Sound::Far));
        all.extend([Sound::Hit(false), Sound::Hit(true), Sound::Casing, Sound::Chain, Sound::Crack]);
        all.extend((0..3).flat_map(|size| [Space::Open, Space::Street, Space::Room].map(|place| Sound::Tail(size, place))));
        for sound in all {
            let s = draw(sound, 0);
            let most = s.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0);
            assert!(most > 3000, "{sound:?} is hardly there: {most}");
            assert!(most < 32_700, "{sound:?} is cut off");
            assert!(s.len() < RATE as usize * 10, "{sound:?} goes on");
            if !matches!(sound, Sound::Bed(_)) { assert!(s.last().is_none_or(|x| x.unsigned_abs() < 500), "{sound:?} ends with a click") }
        }
    }

    /// Seconds a shot may stay at its loudest.
    const FLAT_MOST: f32 = 0.001;

    #[test]
    fn a_shot_begins_at_once_and_a_big_gun_is_deeper_than_a_small_one() {
        for gun in [Cue::Pistol, Cue::Revolver, Cue::Smg, Cue::Rifle, Cue::Long, Cue::Shotgun, Cue::Heavy, Cue::Launcher] {
            for take in 0..3 {
                let s = draw(Sound::Cue(gun), take);
                let first = s.iter().position(|x| x.unsigned_abs() > 9000).unwrap_or(s.len());
                assert!(first < RATE as usize / 40, "{gun:?} {take} comes {} s late", first as f32 / RATE as f32);
                // What is loudest is rounded off softly where it is made; it is never cut flat for longer than one hears.
                let most = s.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0);
                let flat = s.split(|x| x.unsigned_abs() < most - 1).map(<[i16]>::len).max().unwrap_or(0) as f32 / RATE as f32;
                println!("{gun:?} {take}: flat for {:.2} ms", flat * 1000.0);
                assert!(flat < FLAT_MOST, "{gun:?} {take} is cut flat for {flat} s");
            }
        }
        // How often it crosses nought: less often is deeper.
        let high = |c: Cue| { let s = draw(Sound::Cue(c), 0); s.windows(2).take(RATE as usize / 5).filter(|w| (w[0] < 0) != (w[1] < 0)).count() };
        assert!(high(Cue::Shotgun) < high(Cue::Pistol), "{} and {}", high(Cue::Shotgun), high(Cue::Pistol));
    }
}
