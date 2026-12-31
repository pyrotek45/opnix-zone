//! The husks: machines that speak through what is left of a voice box, out of a television.

use super::kit::{Tape, Throat, band, high};

pub fn growl(t: &mut Tape, take: u32) {
    let throat = match take % 3 {
        0 => Throat { seconds: 1.0, pitch: &[66.0, 78.0, 70.0, 52.0], mouth: &[[380.0, 900.0, 2200.0], [560.0, 1050.0, 2400.0], [420.0, 820.0, 2100.0]], breath: 0.25, rasp: 0.95, attack: 0.12, release: 0.35 },
        1 => Throat { seconds: 0.8, pitch: &[84.0, 72.0, 90.0, 60.0], mouth: &[[300.0, 1400.0, 2300.0], [480.0, 1150.0, 2300.0], [330.0, 760.0, 2000.0]], breath: 0.3, rasp: 1.0, attack: 0.06, release: 0.3 },
        _ => Throat { seconds: 1.25, pitch: &[58.0, 62.0, 74.0, 66.0, 48.0], mouth: &[[420.0, 780.0, 2000.0], [600.0, 980.0, 2500.0], [520.0, 900.0, 2300.0], [350.0, 700.0, 2000.0]], breath: 0.35, rasp: 0.9, attack: 0.2, release: 0.45 },
    };
    t.speak(0.0, &throat, 1.0);
    // The cone rattles in its frame.
    t.grains(0.1, throat.seconds * 0.7, 14, (900.0, 3400.0), 0.35);
    t.speaker(0.35);
}

pub fn scream(t: &mut Tape, take: u32) {
    let throat = match take % 3 {
        0 => Throat { seconds: 0.6, pitch: &[190.0, 330.0, 360.0, 250.0], mouth: &[[520.0, 1300.0, 2500.0], [820.0, 1450.0, 2800.0], [700.0, 1200.0, 2500.0]], breath: 0.25, rasp: 0.75, attack: 0.025, release: 0.2 },
        1 => Throat { seconds: 0.5, pitch: &[260.0, 410.0, 300.0], mouth: &[[700.0, 1700.0, 2900.0], [880.0, 1600.0, 2900.0], [600.0, 1100.0, 2400.0]], breath: 0.3, rasp: 0.85, attack: 0.015, release: 0.18 },
        _ => Throat { seconds: 0.75, pitch: &[150.0, 220.0, 310.0, 290.0, 170.0], mouth: &[[450.0, 1000.0, 2300.0], [760.0, 1300.0, 2700.0], [820.0, 1350.0, 2700.0], [500.0, 900.0, 2200.0]], breath: 0.25, rasp: 0.9, attack: 0.04, release: 0.25 },
    };
    t.speak(0.0, &throat, 1.0);
    t.speak(0.012, &Throat { pitch: &[95.0, 160.0, 120.0], ..throat }, 0.45);
    t.speaker(0.5);
}

pub fn death(t: &mut Tape, take: u32) {
    let throat = match take % 3 {
        0 => Throat { seconds: 1.4, pitch: &[250.0, 210.0, 130.0, 80.0, 36.0], mouth: &[[780.0, 1350.0, 2600.0], [620.0, 1050.0, 2400.0], [430.0, 800.0, 2100.0], [300.0, 650.0, 1900.0]], breath: 0.25, rasp: 0.8, attack: 0.03, release: 0.6 },
        1 => Throat { seconds: 1.1, pitch: &[180.0, 240.0, 120.0, 58.0], mouth: &[[600.0, 1600.0, 2700.0], [700.0, 1200.0, 2500.0], [360.0, 760.0, 2000.0]], breath: 0.35, rasp: 0.95, attack: 0.03, release: 0.5 },
        _ => Throat { seconds: 1.7, pitch: &[150.0, 140.0, 100.0, 70.0, 48.0, 28.0], mouth: &[[640.0, 1080.0, 2400.0], [560.0, 900.0, 2300.0], [380.0, 720.0, 2000.0]], breath: 0.3, rasp: 0.9, attack: 0.06, release: 0.8 },
    };
    let end = throat.seconds;
    t.speak(0.0, &throat, 1.0);
    t.speaker(0.6);
    t.grains(end * 0.7, 0.35, 24, (2000.0, 8000.0), 0.22);
}

pub fn moan(t: &mut Tape, take: u32) {
    let throat = match take % 3 {
        0 => Throat { seconds: 2.8, pitch: &[92.0, 112.0, 118.0, 96.0, 78.0], mouth: &[[310.0, 720.0, 2200.0], [560.0, 920.0, 2400.0], [600.0, 960.0, 2400.0], [350.0, 700.0, 2200.0]], breath: 0.4, rasp: 0.55, attack: 0.6, release: 1.0 },
        1 => Throat { seconds: 2.3, pitch: &[130.0, 118.0, 124.0, 90.0], mouth: &[[420.0, 800.0, 2300.0], [330.0, 680.0, 2200.0], [500.0, 880.0, 2300.0]], breath: 0.45, rasp: 0.45, attack: 0.4, release: 0.9 },
        _ => Throat { seconds: 3.2, pitch: &[72.0, 84.0, 104.0, 100.0, 64.0], mouth: &[[300.0, 640.0, 2100.0], [480.0, 840.0, 2300.0], [620.0, 1000.0, 2500.0], [340.0, 660.0, 2100.0]], breath: 0.4, rasp: 0.7, attack: 0.8, release: 1.2 },
    };
    t.speak(0.0, &throat, 1.0);
    t.speaker(0.15);
}

/// Something big, deep in its chest.
pub fn roar(t: &mut Tape, take: u32) {
    let low = Throat { seconds: 1.5, pitch: &[44.0, 62.0, 66.0, 50.0, 34.0], mouth: &[[300.0, 700.0, 1900.0], [620.0, 1080.0, 2400.0], [700.0, 1150.0, 2500.0], [380.0, 780.0, 2000.0]], breath: 0.3, rasp: 1.0, attack: 0.12, release: 0.6 };
    let low = if take % 2 == 0 { low } else { Throat { seconds: 1.15, pitch: &[70.0, 52.0, 64.0, 38.0], mouth: &[[640.0, 1150.0, 2500.0], [420.0, 820.0, 2100.0], [560.0, 980.0, 2300.0]], ..low } };
    t.speak(0.0, &low, 1.0);
    t.speak(0.02, &Throat { pitch: if take % 2 == 0 { &[88.0, 131.0, 138.0, 96.0, 60.0] } else { &[141.0, 99.0, 122.0, 70.0] }, ..low }, 0.6);
    t.burst(0.08, 0.25, 0.4, &[band(120.0, 0.7)], 0.5);
    t.drive(2.2);
}

/// A shrieker: a siren torn out of a throat.
pub fn shriek(t: &mut Tape, take: u32) {
    let up: &[f32] = if take % 2 == 0 { &[420.0, 900.0, 1150.0, 1080.0, 1220.0, 640.0] } else { &[600.0, 1000.0, 860.0, 1240.0, 1180.0, 520.0] };
    let throat = Throat { seconds: 1.4, pitch: up, mouth: &[[700.0, 1700.0, 3000.0], [1050.0, 2100.0, 3500.0], [1000.0, 2000.0, 3400.0], [700.0, 1500.0, 2800.0]], breath: 0.2, rasp: 0.35, attack: 0.05, release: 0.35 };
    t.speak(0.0, &throat, 1.0);
    // A second one, sour against it, and a third below that tears.
    t.speak(0.01, &Throat { pitch: if take % 2 == 0 { &[446.0, 955.0, 1080.0, 1150.0, 1160.0, 600.0] } else { &[566.0, 1060.0, 915.0, 1170.0, 1250.0, 540.0] }, ..throat }, 0.7);
    t.speak(0.02, &Throat { pitch: &[210.0, 420.0, 520.0, 300.0], rasp: 0.9, ..throat }, 0.55);
    t.drive(1.8);
}

/// A swarmling giving up: a yelp and sparks.
pub fn yelp(t: &mut Tape) {
    let throat = Throat { seconds: 0.4, pitch: &[340.0, 420.0, 210.0, 90.0], mouth: &[[700.0, 1500.0, 2700.0], [480.0, 1000.0, 2300.0]], breath: 0.2, rasp: 0.7, attack: 0.01, release: 0.25 };
    t.speak(0.0, &throat, 0.8);
    t.click(0.0, 2.0, 0.8);
    t.thud(0.02, 130.0, 0.05, 0.7);
    t.grains(0.05, 0.3, 26, (2400.0, 9000.0), 0.35);
}

/// Hawked up, and let fly.
pub fn spit(t: &mut Tape) {
    let throat = Throat { seconds: 0.24, pitch: &[120.0, 90.0, 60.0], mouth: &[[420.0, 1100.0, 2300.0], [600.0, 1700.0, 2700.0]], breath: 0.7, rasp: 1.0, attack: 0.02, release: 0.08 };
    t.speak(0.0, &throat, 0.9);
    for _ in 0..12 {
        // Wet: bubbles, going up.
        let (at, hz, level) = (t.rng.range(0.04, 0.5), t.rng.range(320.0, 1300.0), t.rng.range(0.1, 0.4));
        t.add(at, 0.04, |x| (x * std::f32::consts::TAU * hz * (1.0 + x * 14.0)).sin() * (-x / 0.01).exp() * (x * 900.0).min(1.0) * level);
    }
    t.swish(0.2, 0.2, (900.0, 2600.0), 0.8, 0.3, 0.8);
    t.burst(0.28, 0.02, 0.16, &[high(3200.0)], 0.22);
    t.grains(0.3, 0.4, 30, (3000.0, 9000.0), 0.2);
}

/// Hydraulics wound up, and let go.
pub fn pounce(t: &mut Tape) {
    let throat = Throat { seconds: 0.45, pitch: &[70.0, 110.0, 190.0, 230.0], mouth: &[[340.0, 900.0, 2200.0], [700.0, 1500.0, 2700.0]], breath: 0.5, rasp: 0.9, attack: 0.05, release: 0.12 };
    t.speak(0.0, &throat, 0.9);
    t.speaker(0.3);
    t.swish(0.0, 0.5, (1200.0, 5200.0), 0.6, 0.75, 0.6);
    t.click(0.03, 2.0, 0.5);
    t.thud(0.36, 105.0, 0.04, 0.8);
}

/// A swarmling's weapon: a spit of charge.
pub fn zap(t: &mut Tape) {
    super::guns::shot(t, super::Voice::Spark, false);
    t.thump(0.0, 420.0, 130.0, 0.04, 0.7);
    t.burst(0.0, 0.001, 0.03, &[band(700.0, 0.8)], 0.5);
}
