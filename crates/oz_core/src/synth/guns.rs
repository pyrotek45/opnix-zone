//! Gunfire and everything that goes off.
//!
//! A shot is a blast wave out of the muzzle (as wide as the charge is big), the gas tearing
//! after it, the crack of the round, the push of it and the gun's own metal working. That is
//! all that is in the shot itself; what the street, the room or the hills give back is a sound
//! of its own ([`tail`]), so a burst rolls into one long roar instead of a row of echoes.

use super::kit::{Tape, band, high, low};

/// What makes one gun sound unlike another.
struct Gun {
    /// How wide the blast is (ms): a pistol's 0.4, a cannon's 5.
    width: f32,
    blast: f32,
    /// The gas: how bright (Hz) and how long (s) it tears.
    bright: f32,
    tear: f32,
    /// The body of the report, Hz, seconds, level: what is recognised.
    body: (f32, f32, f32),
    /// The push in the chest: Hz, seconds, level.
    push: (f32, f32, f32),
    /// The round's own crack.
    crack: f32,
    /// How big its working parts are (0 for none), when the bolt is back, and how loud.
    metal: (f32, f32, f32),
    /// How hard it is all driven into the ceiling.
    drive: f32,
}

impl Gun {
    fn fire(&self, t: &mut Tape) {
        let k = t.tone;
        let w = self.width * 0.001;
        t.blast(0.0, w, self.blast);
        // It comes back up off the ground a moment later.
        t.blast(0.0021 + w, w * 1.6, -0.45 * self.blast);
        t.burst(0.0, 0.0001, 0.0024, &[high(3200.0 * k)], 1.1 * self.crack);
        t.burst(0.0, 0.0004, self.tear * 0.38, &[band(self.bright * 1.9 * k, 0.6)], 0.9);
        t.burst(0.0003, 0.0008, self.tear, &[low(self.bright * k), high(240.0)], 1.0);
        let (hz, tau, level) = self.body;
        t.burst(0.0006, 0.0015, tau, &[band(hz * k, 0.75)], 1.15 * level);
        t.burst(0.0006, 0.003, tau * 1.7, &[band(hz * 0.52 * k, 0.9)], 0.65 * level);
        let (hz, tau, level) = self.push;
        t.thump(0.0, hz * 2.3, hz, tau, level);
        t.drive(self.drive);
        let (size, back, level) = self.metal;
        if size > 0.0 {
            // Unlocked, back against its stop, and home again.
            t.click(0.012, size * 0.8, level * 0.35);
            t.click(back, size, level * 0.6);
            t.slide(back, back * 0.6, 2400.0 / size, level * 0.16);
            t.click(back * 2.0, size * 1.15, level * 0.75);
        }
    }

    /// The same gun with a can on it: the gas let out slowly, and the metal suddenly the
    /// loudest thing about it.
    fn hush(&self, t: &mut Tape) {
        let k = t.tone;
        let big = (self.width / 0.8).sqrt();
        t.burst(0.0, 0.0012, 0.011 * big, &[band(1150.0 / big * k, 0.7)], 1.0);
        t.burst(0.001, 0.004, 0.026 * big, &[band(620.0 / big * k, 0.8)], 0.7);
        t.burst(0.004, 0.014, 0.034 * big, &[high(2600.0), low(7000.0)], 0.22);
        t.thump(0.0, 210.0 / big, 96.0 / big, 0.022 * big, 0.7);
        t.burst(0.0, 0.0001, 0.002, &[high(3500.0)], 0.35 * self.crack);
        t.drive(1.5);
        let (size, back, level) = self.metal;
        let (size, level) = (size.max(0.8), level.max(0.3));
        t.click(0.006, size * 0.8, level * 0.6);
        t.click(back.max(0.03), size, level * 1.0);
        t.slide(back.max(0.03), 0.03, 2600.0 / size, level * 0.35);
        t.click(back.max(0.03) * 2.0, size * 1.15, level * 1.1);
    }
}

crate::named_bytes! {
    /// What a gun sounds like. Several guns may share a voice.
    pub enum Voice {
        /// A flat snap and a slide.
        Pistol,
        /// A submachine gun: tight, dry and quick.
        Smg,
        /// A wide, deep slam, pumped by hand.
        PumpShotgun,
        /// A hard crack with a bark under it.
        Carbine,
        /// A charge let go, tearing down in pitch, spitting sparks.
        ArcLance,
        /// A slap out of the tube and the motor tearing off.
        Launcher,
        /// A short electric snap: a beam that ticks.
        Spark,
        /// A sentry gun: mean and mechanical.
        Sentry,
        /// The whole valley hears it.
        BoltAction,
        /// Slow, deep, a lot of iron moving.
        HeavyMachineGun,
        /// A bark with a clank behind it.
        Autocannon,
        /// Spat out of the tube, a beat, then the motor lights and it is gone.
        Missile,
        /// A rifle that does not mean to stop.
        LightMachineGun,
        /// A personal defence weapon: a stapler with a temper.
        DefenceWeapon,
        /// Battle and marksman's rifles: longer, and further down.
        BattleRifle,
        /// All of a big round out of a short barrel.
        Magnum,
        /// Lever and scout rifles: woody.
        LeverAction,
        /// Self-loading and double shotguns: shorter, harder.
        AutoShotgun,
        /// Each round is only a tooth of the saw.
        RotaryGun,
        /// A door slammed on the sky.
        AntiMateriel,
    }
}

/// How big the answer of the surroundings to a gun is (see [`report`]).
const SMALL: u8 = 0;
const MIDDLE: u8 = 1;
const BIG: u8 = 2;

impl Voice {
    /// How big the answer of the surroundings is, 0..=3.
    pub fn answer(self) -> u8 {
        use Voice::*;
        match self {
            Pistol | Smg | ArcLance | Spark | Sentry | Missile | DefenceWeapon => SMALL,
            PumpShotgun | Carbine | LightMachineGun | BattleRifle | LeverAction | AutoShotgun | RotaryGun => MIDDLE,
            Launcher | BoltAction | HeavyMachineGun | Autocannon | Magnum | AntiMateriel => BIG,
        }
    }

    /// Does it go off at all (or hum, or whoosh)? Only then has a suppressor anything to do.
    pub fn powder(self) -> bool {
        !matches!(self, Voice::ArcLance | Voice::Launcher | Voice::Spark | Voice::Missile)
    }

    /// How loud it is made, dB.
    pub(super) fn level(self) -> f32 {
        match self {
            Voice::Pistol => -12.0,
            Voice::Smg => -12.5,
            Voice::PumpShotgun => -8.5,
            Voice::Carbine => -10.0,
            Voice::ArcLance => -12.0,
            Voice::Launcher => -9.5,
            Voice::Spark => -24.0,
            Voice::Sentry => -14.0,
            Voice::BoltAction => -8.0,
            Voice::HeavyMachineGun => -9.5,
            Voice::Autocannon => -8.5,
            Voice::Missile => -10.5,
            Voice::LightMachineGun => -10.0,
            Voice::DefenceWeapon => -12.5,
            Voice::BattleRifle => -9.2,
            Voice::Magnum => -9.0,
            Voice::LeverAction => -9.2,
            Voice::AutoShotgun => -9.0,
            Voice::RotaryGun => -11.5,
            Voice::AntiMateriel => -7.0,
        }
    }
}

fn gun(voice: Voice) -> Gun {
    match voice {
        Voice::Pistol => Gun { width: 0.55, blast: 1.5, bright: 3400.0, tear: 0.017, body: (820.0, 0.024, 1.0), push: (118.0, 0.03, 0.8), crack: 0.8, metal: (0.85, 0.034, 0.32), drive: 1.7 },
        Voice::Smg => Gun { width: 0.5, blast: 1.3, bright: 3900.0, tear: 0.013, body: (940.0, 0.019, 1.0), push: (126.0, 0.024, 0.65), crack: 0.7, metal: (0.9, 0.027, 0.3), drive: 1.6 },
        Voice::PumpShotgun => Gun { width: 1.9, blast: 2.0, bright: 1900.0, tear: 0.048, body: (390.0, 0.062, 1.3), push: (66.0, 0.085, 1.3), crack: 0.6, metal: (0.0, 0.0, 0.0), drive: 2.3 },
        Voice::Carbine => Gun { width: 0.8, blast: 1.8, bright: 3000.0, tear: 0.024, body: (610.0, 0.036, 1.15), push: (92.0, 0.046, 0.95), crack: 1.2, metal: (1.0, 0.036, 0.28), drive: 2.0 },
        Voice::Sentry => Gun { width: 0.6, blast: 1.3, bright: 3000.0, tear: 0.015, body: (720.0, 0.022, 1.0), push: (104.0, 0.028, 0.7), crack: 0.6, metal: (1.3, 0.03, 0.5), drive: 1.9 },
        Voice::BoltAction => Gun { width: 1.5, blast: 2.2, bright: 2500.0, tear: 0.05, body: (430.0, 0.066, 1.25), push: (64.0, 0.09, 1.3), crack: 1.6, metal: (0.0, 0.0, 0.0), drive: 2.5 },
        Voice::HeavyMachineGun => Gun { width: 1.3, blast: 1.9, bright: 2100.0, tear: 0.03, body: (400.0, 0.044, 1.3), push: (72.0, 0.06, 1.3), crack: 1.1, metal: (1.7, 0.044, 0.5), drive: 2.4 },
        Voice::Autocannon => Gun { width: 2.2, blast: 2.2, bright: 1700.0, tear: 0.045, body: (300.0, 0.066, 1.35), push: (56.0, 0.09, 1.5), crack: 1.1, metal: (2.6, 0.06, 0.6), drive: 2.6 },
        Voice::LightMachineGun => Gun { width: 0.95, blast: 1.8, bright: 2600.0, tear: 0.022, body: (520.0, 0.034, 1.2), push: (84.0, 0.046, 1.1), crack: 1.0, metal: (1.35, 0.034, 0.42), drive: 2.1 },
        Voice::DefenceWeapon => Gun { width: 0.42, blast: 1.2, bright: 4500.0, tear: 0.01, body: (1180.0, 0.015, 0.95), push: (142.0, 0.018, 0.55), crack: 0.9, metal: (0.75, 0.021, 0.32), drive: 1.6 },
        Voice::BattleRifle => Gun { width: 1.1, blast: 2.0, bright: 2700.0, tear: 0.032, body: (500.0, 0.048, 1.2), push: (78.0, 0.064, 1.15), crack: 1.4, metal: (1.15, 0.045, 0.28), drive: 2.2 },
        Voice::Magnum => Gun { width: 1.2, blast: 2.1, bright: 3000.0, tear: 0.036, body: (470.0, 0.05, 1.3), push: (76.0, 0.07, 1.2), crack: 1.3, metal: (0.0, 0.0, 0.0), drive: 2.4 },
        Voice::LeverAction => Gun { width: 1.0, blast: 1.9, bright: 2300.0, tear: 0.034, body: (560.0, 0.046, 1.2), push: (82.0, 0.06, 1.0), crack: 1.2, metal: (0.0, 0.0, 0.0), drive: 2.1 },
        Voice::AutoShotgun => Gun { width: 1.6, blast: 1.9, bright: 2200.0, tear: 0.034, body: (450.0, 0.046, 1.25), push: (74.0, 0.06, 1.15), crack: 0.6, metal: (1.4, 0.05, 0.36), drive: 2.2 },
        Voice::RotaryGun => Gun { width: 0.7, blast: 1.5, bright: 2900.0, tear: 0.013, body: (640.0, 0.018, 1.1), push: (98.0, 0.024, 0.8), crack: 0.8, metal: (1.2, 0.016, 0.3), drive: 2.0 },
        // (Those without powder are made in `shot`; none of them comes here.)
        Voice::AntiMateriel | Voice::ArcLance | Voice::Launcher | Voice::Spark | Voice::Missile => Gun { width: 2.4, blast: 2.4, bright: 2000.0, tear: 0.066, body: (310.0, 0.09, 1.4), push: (50.0, 0.13, 1.6), crack: 1.7, metal: (0.0, 0.0, 0.0), drive: 2.8 },
    }
}

/// A shot of a gun as it is at the muzzle.
pub fn shot(t: &mut Tape, voice: Voice, hushed: bool) {
    match voice {
        Voice::ArcLance | Voice::Spark => {
            let short = voice == Voice::Spark;
            let (long, level) = if short { (0.07, 0.5) } else { (0.3, 1.0) };
            let (mut a, mut b) = (0.0f32, 0.0f32);
            let tone = t.tone;
            t.add(0.0, long, |x| {
                let k = x / long;
                let hz = tone * (190.0 + 1900.0 * (-k * 5.0).exp());
                a += hz / super::SAMPLE_RATE as f32;
                b += hz * 1.507 / super::SAMPLE_RATE as f32;
                // One bends the other: electricity, not a beep.
                let y = (a * std::f32::consts::TAU + 3.2 * (1.0 - k) * (b * std::f32::consts::TAU).sin()).sin();
                y * (x * 900.0).min(1.0) * (1.0 - k).powi(2) * level
            });
            t.burst(0.0, 0.0004, long * 0.09, &[high(2500.0)], 0.9 * level);
            t.grains(0.005, long * 0.8, if short { 5 } else { 26 }, (2500.0, 9000.0), 0.5 * level);
            if !short {
                t.blast(0.0, 0.0011, 1.2);
                t.burst(0.0, 0.002, 0.05, &[band(330.0, 0.8)], 0.7);
                t.thump(0.0, 190.0, 62.0, 0.08, 1.0);
            }
            t.drive(1.6);
        }
        Voice::Launcher => {
            t.blast(0.0, 0.0028, 2.0);
            t.burst(0.0, 0.001, 0.045, &[low(1500.0), high(120.0)], 1.1);
            t.thump(0.0, 170.0, 58.0, 0.09, 1.2);
            t.swish(0.02, 0.75, (2400.0, 700.0), 0.5, 0.16, 1.1);
            t.burst(0.03, 0.03, 0.14, &[band(240.0, 0.7)], 0.8);
            t.grains(0.04, 0.4, 30, (1800.0, 7000.0), 0.18);
            t.drive(1.9);
        }
        Voice::Missile => {
            t.blast(0.0, 0.002, 1.5);
            t.thud(0.0, 120.0, 0.04, 1.0);
            t.burst(0.12, 0.004, 0.03, &[low(2600.0)], 1.2);
            t.swish(0.12, 1.3, (3100.0, 520.0), 0.45, 0.08, 1.3);
            t.burst(0.12, 0.02, 0.28, &[band(210.0, 0.7)], 0.9);
            t.grains(0.14, 0.7, 50, (2000.0, 8000.0), 0.2);
            t.drive(1.9);
        }
        _ if hushed => gun(voice).hush(t),
        _ => gun(voice).fire(t),
    }
}

/// What a place is given to answer: the report without its metal, or it would rattle back.
pub fn report(t: &mut Tape, size: u8) {
    let g = match size {
        0 => Gun { metal: (0.0, 0.0, 0.0), ..gun(Voice::Smg) },
        1 => Gun { metal: (0.0, 0.0, 0.0), ..gun(Voice::BattleRifle) },
        2 => gun(Voice::AntiMateriel),
        _ => {
            t.blast(0.0, 0.007, 2.4);
            t.burst(0.0, 0.002, 0.09, &[low(1300.0), high(60.0)], 1.4);
            t.burst(0.0, 0.004, 0.16, &[band(150.0, 0.7)], 1.3);
            t.thump(0.0, 110.0, 34.0, 0.2, 1.4);
            t.drive(2.2);
            return;
        }
    };
    g.fire(t);
}

/// A tank or field gun.
pub fn cannon(t: &mut Tape) {
    t.blast(0.0, 0.0046, 2.8);
    t.burst(0.0, 0.0002, 0.004, &[high(2200.0)], 1.6);
    t.burst(0.0, 0.001, 0.05, &[band(1500.0, 0.5)], 1.2);
    t.burst(0.0, 0.002, 0.12, &[low(900.0), high(70.0)], 1.5);
    t.burst(0.003, 0.006, 0.24, &[band(170.0, 0.7)], 1.3);
    t.thump(0.0, 120.0, 30.0, 0.26, 1.7);
    t.drive(2.6);
    // Dust and gravel jump, the barrel comes back, the case hits the floor of the turret.
    t.grains(0.05, 0.6, 60, (1400.0, 6000.0), 0.14);
    t.burst(0.05, 0.09, 0.2, &[band(700.0, 0.6)], 0.16);
    t.click(0.19, 3.4, 0.5);
    t.ring(0.4, &[(520.0, 0.09, 0.3), (1310.0, 0.12, 0.35), (2440.0, 0.08, 0.2), (3900.0, 0.05, 0.12)], 4000.0, 0.5);
}

/// The middle of an explosion: what you hear of it.
pub fn explosion(t: &mut Tape) {
    t.blast(0.0, 0.006, 2.6);
    t.burst(0.0, 0.0006, 0.028, &[band(1900.0, 0.5)], 1.3);
    t.burst(0.0, 0.002, 0.13, &[low(1000.0), high(80.0)], 1.5);
    t.burst(0.01, 0.02, 0.26, &[band(280.0, 0.6)], 1.2);
    t.thump(0.0, 140.0, 34.0, 0.24, 1.5);
    t.drive(2.7);
    // The fireball breathing in after it.
    t.swish(0.1, 0.9, (600.0, 190.0), 0.6, 0.3, 0.5);
}

/// The ground under it, a long way down.
pub fn rumble(t: &mut Tape) {
    t.thump(0.0, 88.0, 27.0, 0.36, 1.1);
    t.burst(0.0, 0.02, 0.4, &[low(170.0), high(24.0)], 1.2);
    t.burst(0.12, 0.2, 0.62, &[band(95.0, 0.7)], 0.9);
    // Not one roll but several, stumbling over each other.
    for k in 0..5 {
        let at = 0.15 + k as f32 * 0.21 + t.rng.range(0.0, 0.12);
        t.burst(at, 0.04, 0.12, &[band(130.0 - 12.0 * k as f32, 0.8)], 0.55 - 0.08 * k as f32);
    }
    t.drive(1.7);
}

/// The snap of it close by, and what it throws about.
pub fn crack(t: &mut Tape) {
    t.blast(0.0, 0.0016, 1.8);
    t.burst(0.0, 0.0001, 0.005, &[high(2600.0)], 1.6);
    t.burst(0.0005, 0.001, 0.03, &[band(1300.0, 0.6)], 1.2);
    t.drive(1.9);
    t.grains(0.03, 0.8, 90, (1500.0, 9000.0), 0.3);
    t.grains(0.2, 0.9, 26, (500.0, 1700.0), 0.35);
}

/// Shrapnel, clods and bricks coming down again.
pub fn debris(t: &mut Tape) {
    for _ in 0..9 {
        let at = t.rng.unit().powf(0.8) * 0.9;
        let (hz, level) = (t.rng.range(110.0, 260.0), t.rng.range(0.3, 0.8));
        t.thud(at, hz, 0.018, level);
        t.grains(at, 0.05, 6, (900.0, 4200.0), 0.35 * level);
    }
    t.grains(0.0, 1.2, 60, (1200.0, 6500.0), 0.16);
    for _ in 0..2 {
        let (at, hz) = (t.rng.range(0.1, 0.9), t.rng.range(900.0, 1700.0));
        t.ring(at, &[(hz, 0.06, 0.3), (hz * 1.63, 0.05, 0.25), (hz * 2.71, 0.03, 0.2)], 4000.0, 0.45);
    }
}

/// The sky splitting, and the pieces rolling away over the hills.
pub fn thunder(t: &mut Tape) {
    t.grains(0.0, 0.25, 40, (900.0, 6000.0), 0.6);
    t.burst(0.0, 0.004, 0.07, &[band(1100.0, 0.5)], 0.9);
    let mut at = 0.03;
    for k in 0..9 {
        let level = (1.0 - k as f32 * 0.09) * t.rng.range(0.55, 1.0);
        let hz = t.rng.range(80.0, 230.0) * (1.0 - k as f32 * 0.06);
        t.burst(at, 0.05 + 0.02 * k as f32, 0.2 + 0.05 * k as f32, &[band(hz, 0.6)], 0.8 * level);
        at += t.rng.range(0.12, 0.46);
    }
    t.burst(0.1, 0.5, 0.9, &[low(120.0), high(28.0)], 0.7);
    t.drive(1.5);
}

/// A jet coming, overhead and gone.
pub fn flyby(t: &mut Tape) {
    t.swish(0.0, 3.4, (260.0, 150.0), 0.5, 0.44, 1.1);
    t.swish(0.2, 2.9, (1500.0, 420.0), 0.5, 0.43, 0.9);
    t.swish(0.7, 1.6, (6200.0, 2100.0), 0.7, 0.4, 0.5);
    // The howl of its fans, falling as it passes.
    let mut phase = 0.0f32;
    t.add(0.3, 2.6, |x| {
        let k = 1.0 / (1.0 + (-(x - 1.1) * 5.0).exp());
        phase += (1950.0 - 950.0 * k) / super::SAMPLE_RATE as f32;
        (phase * std::f32::consts::TAU).sin() * (-((x - 1.0) * 1.7).powi(2)).exp() * 0.12
    });
    t.drive(1.6);
}

/// Decoy flares: a string of pops, each fizzing off.
pub fn flares(t: &mut Tape) {
    for k in 0..6 {
        let at = k as f32 * 0.09 + t.rng.range(0.0, 0.012);
        t.blast(at, 0.0012, 1.0);
        t.burst(at, 0.001, 0.016, &[band(1000.0, 0.8)], 0.8);
        t.thump(at, 210.0, 96.0, 0.028, 0.6);
        t.burst(at + 0.01, 0.03, 0.24, &[high(3000.0), low(9500.0)], 0.2);
        t.grains(at + 0.02, 0.5, 12, (3500.0, 9000.0), 0.12);
    }
}
