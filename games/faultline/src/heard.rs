//! What FAULTLINE sounds like: five peoples, each with voices, guns and an end of its own, and
//! the music they work to.

use crate::{
    actors::Actors,
    data::{Flight, Kind, People, Skill, tag},
    desk::{Desk, Told},
    land::Mood,
    round::Round,
    stage::Stage,
    world::{Event, NOBODY},
};
use oz_arcade::{
    game::Noise,
    prelude::*,
    song::{Beat, DORIAN, HARMONIC, LYDIAN, Lead, MINOR, PHRYGIAN, PLAIN, Pad, Song},
};
use std::f32::consts::TAU;

macro_rules! sounds {
    ($($name:ident: $seconds:expr, $wet:expr, $tail:expr, $make:expr;)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[repr(usize)]
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub enum S { $($name),* }
        pub static SOUNDS: &[Noise] = &[$(Noise { seconds: $seconds, make: $make, wet: $wet, tail: $tail }),*];
    };
}

/// A tone that slides from one pitch to another.
fn slip(m: &mut Mix, from: f32, a: f32, b: f32, fall: f32, gain: f32, decay: f32) {
    m.each(from, move |t, _| {
        let turns = b * t + (a - b) * (1.0 - (-t * fall).exp()) / fall;
        ((TAU * turns).sin() + (TAU * turns * 2.0).sin() * 0.3) * gain * (-t * decay).exp() * (t * 400.0).min(1.0)
    });
}
/// A burst of air: how loud, how quickly gone, from where to where it falls.
fn puff(m: &mut Mix, from: f32, gain: f32, decay: f32, high: f32, low: f32) {
    m.sweep(from, move |t| gain * (-t * decay).exp(), move |t| high * (-t * decay * 0.8).exp() + low, 0.75);
}
/// A throat: a buzz through two formants that move.
fn throat(m: &mut Mix, from: f32, long: f32, hz: f32, bend: f32, gain: f32) {
    m.each(from, move |t, _| {
        if t > long {
            return 0.0;
        }
        let k = t / long;
        let f = hz * (1.0 + bend * k) + (t * 170.0).sin() * hz * 0.04;
        let phase = TAU * f * t;
        let mut s = 0.0;
        for h in 1..9 {
            let hf = h as f32 * f;
            let near = |c: f32| (-((hf - c) / 260.0).powi(2)).exp();
            s += (phase * h as f32).sin() * (near(620.0 + 500.0 * k) + near(1500.0 - 300.0 * k) * 0.7 + 0.06);
        }
        s * gain * (k * std::f32::consts::PI).sin().max(0.0).powf(0.6)
    });
}

sounds! {
    // ---- Guns -----------------------------------------------------------------------------
    REPEATER: 0.16, 0.12, 0.3, |m| { puff(m, 0.0, 0.8, 42.0, 3200.0, 380.0); m.strike(0.0, 0.6, &[(150.0, 1.0, 34.0), (410.0, 0.4, 50.0)]); };
    HEAVY_GUN: 0.4, 0.25, 0.6, |m| { puff(m, 0.0, 1.1, 16.0, 2600.0, 160.0); m.strike(0.0, 0.9, &[(74.0, 1.0, 15.0), (190.0, 0.5, 24.0)]); };
    RAIL: 0.5, 0.3, 0.7, |m| { slip(m, 0.0, 2600.0, 120.0, 18.0, 0.5, 10.0); puff(m, 0.0, 0.8, 22.0, 5200.0, 500.0); m.strike(0.0, 0.5, &[(92.0, 1.0, 16.0)]); };
    FLAME: 0.6, 0.15, 0.4, |m| m.sweep(0.0, |t| 1.1 * (t * 18.0).min(1.0) * (-t * 6.0).exp(), |t| 420.0 + 900.0 * (t * 9.0).sin().abs() + 300.0 * (t * 51.0).sin(), 0.8);
    ZAP: 0.3, 0.2, 0.4, |m| { m.each(0.0, |t, _| ((TAU * 118.0 * t).sin() * 6.0 + (TAU * 1730.0 * t).sin() * 2.0).tanh() * 0.45 * (-t * 13.0).exp() * if (t * 90.0).sin() > -0.3 { 1.0 } else { 0.2 }); puff(m, 0.0, 0.5, 18.0, 6000.0, 1800.0); };
    CANNON: 1.0, 0.4, 1.2, |m| { puff(m, 0.0, 1.4, 7.0, 1900.0, 80.0); m.strike(0.0, 1.2, &[(46.0, 1.0, 6.0), (71.0, 0.7, 9.0), (133.0, 0.4, 14.0)]); puff(m, 0.0, 0.6, 60.0, 5000.0, 900.0); };
    ROCKET: 0.7, 0.2, 0.5, |m| m.sweep(0.0, |t| 0.8 * (t * 30.0).min(1.0) * (-t * 5.0).exp(), |t| 700.0 + 2400.0 * (-t * 5.0).exp(), 0.5);
    LASER: 0.26, 0.25, 0.5, |m| { slip(m, 0.0, 1650.0, 420.0, 17.0, 0.4, 15.0); slip(m, 0.0, 2480.0, 640.0, 17.0, 0.2, 18.0); };
    HAMMER: 0.6, 0.35, 0.8, |m| { slip(m, 0.0, 880.0, 70.0, 14.0, 0.7, 8.0); m.strike(0.02, 0.9, &[(62.0, 1.0, 10.0), (247.0, 0.4, 16.0), (623.0, 0.2, 22.0)]); };
    SWEEP: 0.8, 0.3, 0.6, |m| { m.each(0.0, |t, _| { let f = 310.0 + 260.0 * (t * 5.0).sin(); ((TAU * f * t).sin() * 3.0 + (TAU * f * 1.5 * t).sin()).tanh() * 0.32 * (t * 40.0).min(1.0) * (-t * 4.5).exp() }); puff(m, 0.0, 0.5, 6.0, 5200.0, 1500.0); };
    BLADE: 0.24, 0.2, 0.4, |m| { m.strike(0.02, 0.35, &[(1870.0, 0.6, 22.0), (2930.0, 0.5, 26.0), (4410.0, 0.3, 34.0)]); puff(m, 0.0, 0.6, 26.0, 5200.0, 1200.0); };
    CLAW: 0.17, 0.1, 0.2, |m| { puff(m, 0.0, 0.8, 34.0, 2400.0, 300.0); puff(m, 0.04, 0.6, 40.0, 3300.0, 500.0); };
    TUSK: 0.6, 0.2, 0.6, |m| { puff(m, 0.0, 1.2, 13.0, 1300.0, 90.0); m.strike(0.0, 1.1, &[(52.0, 1.0, 11.0), (88.0, 0.6, 16.0)]); throat(m, 0.0, 0.4, 62.0, -0.2, 0.4); };
    SPIT: 0.28, 0.1, 0.2, |m| { m.sweep(0.0, |t| 0.9 * (t * 60.0).min(1.0) * (-t * 17.0).exp(), |t| 600.0 + 2800.0 * t * 4.0, 0.3); throat(m, 0.0, 0.12, 170.0, 0.8, 0.3); };
    BARBS: 0.16, 0.12, 0.2, |m| { slip(m, 0.0, 900.0, 2300.0, 20.0, 0.25, 26.0); puff(m, 0.0, 0.5, 40.0, 4200.0, 900.0); };
    THORNS: 0.8, 0.3, 0.7, |m| { for i in 0..8 { let at = i as f32 * 0.032; puff(m, at, 0.6, 26.0, 1600.0 + i as f32 * 240.0, 180.0); m.strike(at, 0.3, &[(120.0 + i as f32 * 18.0, 1.0, 26.0)]); } };
    MUSKET: 0.7, 0.35, 0.9, |m| { puff(m, 0.0, 0.7, 60.0, 5200.0, 1200.0); puff(m, 0.03, 1.2, 14.0, 2300.0, 150.0); m.strike(0.03, 0.8, &[(98.0, 1.0, 16.0), (233.0, 0.4, 26.0)]); };
    THUNDER: 0.9, 0.4, 1.1, |m| { m.each(0.0, |t, _| ((TAU * 97.0 * t).sin() * 7.0 + (TAU * 1310.0 * t).sin() * 2.0).tanh() * 0.4 * (-t * 16.0).exp() * if (t * 130.0).sin() > -0.2 { 1.0 } else { 0.15 }); puff(m, 0.0, 0.8, 16.0, 6500.0, 900.0); puff(m, 0.05, 0.8, 5.0, 700.0, 70.0); };
    STRING: 0.4, 0.15, 0.3, |m| { m.strike(0.0, 0.5, &[(196.0, 1.0, 20.0), (398.0, 0.5, 26.0), (803.0, 0.25, 34.0)]); m.sweep(0.01, |t| 0.4 * (-t * 16.0).exp(), |t| 2600.0 + 1800.0 * t, 0.3); };
    WHOOSH: 0.6, 0.2, 0.4, |m| m.sweep(0.0, |t| 0.8 * (t * 11.0).min(1.0) * (-t * 7.0).exp(), |t| 500.0 + 1500.0 * (t * 7.0).sin().abs(), 0.45);
    // ---- What they do -----------------------------------------------------------------------
    TINK: 0.09, 0.05, 0.1, |m| { m.strike(0.0, 0.3, &[(1240.0, 0.6, 60.0), (2310.0, 0.4, 80.0)]); puff(m, 0.0, 0.3, 80.0, 4000.0, 1000.0); };
    SPLAT: 0.4, 0.15, 0.3, |m| { m.sweep(0.0, |t| 1.0 * (-t * 14.0).exp(), |t| 1300.0 * (-t * 16.0).exp() + 260.0 + 120.0 * (t * 80.0).sin(), 0.35); m.strike(0.0, 0.5, &[(95.0, 1.0, 22.0)]); };
    POP: 0.7, 0.3, 0.6, |m| { throat(m, 0.0, 0.07, 240.0, 1.5, 0.5); puff(m, 0.05, 1.2, 11.0, 2600.0, 200.0); m.strike(0.05, 0.9, &[(70.0, 1.0, 14.0)]); };
    SHIELD: 0.3, 0.3, 0.5, |m| { m.bell(0.0, 1320.0, 0.14, 20.0); m.bell(0.0, 1987.0, 0.09, 26.0); };
    BURST: 0.7, 0.3, 0.8, |m| { puff(m, 0.0, 1.2, 10.0, 2700.0, 140.0); m.strike(0.0, 0.9, &[(64.0, 1.0, 12.0), (151.0, 0.5, 18.0)]); for i in 0..4 { m.strike(0.12 + i as f32 * 0.07, 0.12, &[(700.0 + (i * 533 % 900) as f32, 1.0, 30.0)]); } };
    BLAST: 1.8, 0.5, 1.8, |m| { puff(m, 0.0, 1.5, 4.0, 2200.0, 60.0); m.strike(0.0, 1.4, &[(38.0, 1.0, 3.8), (57.0, 0.8, 5.0), (96.0, 0.4, 9.0)]); for i in 0..9 { m.strike(0.15 + i as f32 * 0.085, 0.16, &[(380.0 + (i * 397 % 1100) as f32, 1.0, 16.0)]); puff(m, 0.1 + i as f32 * 0.09, 0.25, 26.0, 1500.0, 300.0); } };
    SQUELCH: 0.45, 0.15, 0.4, |m| { throat(m, 0.0, 0.16, 310.0, -0.5, 0.6); m.sweep(0.03, |t| 0.9 * (-t * 13.0).exp(), |t| 900.0 * (-t * 10.0).exp() + 220.0 + 100.0 * (t * 66.0).sin(), 0.4); };
    ROAR: 1.7, 0.4, 1.4, |m| { throat(m, 0.0, 1.2, 74.0, -0.45, 1.0); throat(m, 0.02, 1.0, 111.0, -0.5, 0.5); m.sweep(0.1, |t| 0.8 * (t * 6.0).min(1.0) * (-t * 3.5).exp(), |t| 700.0 * (-t * 2.0).exp() + 110.0, 0.6); m.strike(0.55, 0.9, &[(43.0, 1.0, 8.0)]); };
    SHATTER: 0.8, 0.5, 1.1, |m| { for i in 0..9 { let f = 1300.0 + (i * 719 % 2900) as f32; m.strike(i as f32 * 0.018, 0.16, &[(f, 1.0, 14.0), (f * 1.51, 0.5, 18.0)]); } puff(m, 0.0, 0.8, 18.0, 6000.0, 700.0); m.strike(0.0, 0.5, &[(110.0, 1.0, 14.0)]); };
    COLLAPSE: 2.2, 0.7, 2.2, |m| { slip(m, 0.0, 180.0, 900.0, 3.0, 0.4, 5.0); puff(m, 0.28, 1.3, 4.5, 3800.0, 90.0); for i in 0..16 { let f = 700.0 + (i * 613 % 3100) as f32; m.strike(0.28 + i as f32 * 0.035, 0.13, &[(f, 1.0, 9.0), (f * 1.5, 0.5, 11.0)]); } m.strike(0.28, 1.2, &[(41.0, 1.0, 4.0), (62.0, 0.7, 6.0)]); };
    RATTLE: 0.7, 0.3, 0.7, |m| { for i in 0..9 { let at = i as f32 * 0.037 + (i % 3) as f32 * 0.012; let f = 520.0 + (i * 389 % 900) as f32; m.strike(at, 0.26, &[(f, 1.0, 42.0), (f * 2.4, 0.4, 60.0)]); } puff(m, 0.0, 0.5, 14.0, 900.0, 140.0); };
    BELL: 3.0, 0.7, 2.6, |m| { m.strike(0.0, 0.9, &[(98.0, 1.0, 1.3), (196.0, 0.6, 1.9), (233.0, 0.5, 2.3), (294.0, 0.35, 3.0), (394.0, 0.4, 3.4), (529.0, 0.2, 5.0)]); puff(m, 0.0, 0.5, 14.0, 1500.0, 120.0); };
    SPLINTER: 0.7, 0.2, 0.5, |m| { for i in 0..7 { let at = i as f32 * 0.03; puff(m, at, 0.6, 44.0, 3200.0 - i as f32 * 280.0, 300.0); m.strike(at, 0.3, &[(290.0 + (i * 173 % 400) as f32, 1.0, 34.0)]); } m.strike(0.0, 0.6, &[(82.0, 1.0, 14.0)]); };
    ROSE: 0.8, 0.45, 0.9, |m| { m.sweep(0.0, |t| 0.6 * (t * 5.0).min(1.0) * (-(t - 0.25).max(0.0) * 8.0).exp(), |t| 260.0 + 1500.0 * t, 0.35); m.strike(0.24, 0.35, &[(147.0, 1.0, 7.0), (220.0, 0.6, 8.0), (349.0, 0.3, 10.0)]); };
    // ---- Feet, wheels and wings ------------------------------------------------------------
    BOOTS: 0.14, 0.1, 0.15, |m| { m.strike(0.0, 0.45, &[(118.0, 1.0, 40.0), (236.0, 0.4, 60.0)]); puff(m, 0.0, 0.35, 55.0, 1500.0, 300.0); m.strike(0.035, 0.12, &[(1900.0, 0.6, 80.0)]); };
    CLAWS: 0.16, 0.08, 0.12, |m| for i in 0..4 { m.strike(i as f32 * 0.032, 0.22, &[(1250.0 + (i * 397 % 700) as f32, 0.8, 90.0), (420.0, 0.5, 70.0)]); puff(m, i as f32 * 0.032, 0.12, 90.0, 3600.0, 900.0); };
    TREAD: 0.6, 0.3, 0.5, |m| { m.strike(0.0, 1.0, &[(41.0, 1.0, 9.0), (67.0, 0.7, 13.0), (158.0, 0.25, 22.0)]); puff(m, 0.0, 0.5, 16.0, 500.0, 90.0); puff(m, 0.09, 0.2, 14.0, 2100.0, 600.0); };
    CHIME: 0.3, 0.4, 0.5, |m| { m.strike(0.0, 0.16, &[(1318.0, 0.6, 16.0), (1976.0, 0.4, 20.0)]); m.strike(0.05, 0.3, &[(140.0, 0.7, 40.0)]); };
    WHEELS: 0.4, 0.12, 0.25, |m| { m.sweep(0.0, |t| 0.4 * (t * 14.0).min(1.0) * (-t * 7.0).exp(), |t| 320.0 + 120.0 * (t * 60.0).sin(), 0.7); for i in 0..3 { m.strike(0.04 + i as f32 * 0.1, 0.25, &[(240.0 + (i * 83 % 90) as f32, 1.0, 44.0), (610.0, 0.3, 60.0)]); } };
    WINGS: 0.3, 0.12, 0.2, |m| for i in 0..2 { m.sweep(i as f32 * 0.13, |t| 0.5 * (t * 40.0).min(1.0) * (-t * 22.0).exp(), |t| 700.0 - 1400.0 * t.min(0.3), 0.8); };
    // ---- What it was that was hit ---------------------------------------------------------
    CLANK: 0.2, 0.2, 0.3, |m| { m.strike(0.0, 0.4, &[(730.0, 0.8, 26.0), (1170.0, 0.6, 32.0), (2410.0, 0.3, 44.0)]); puff(m, 0.0, 0.2, 80.0, 4200.0, 1200.0); };
    THUD: 0.16, 0.1, 0.15, |m| { m.strike(0.0, 0.5, &[(134.0, 1.0, 34.0)]); puff(m, 0.0, 0.4, 40.0, 700.0, 160.0); };
    CRUMBLE: 0.5, 0.2, 0.4, |m| { m.strike(0.0, 0.5, &[(88.0, 1.0, 20.0)]); for i in 0..5 { puff(m, 0.03 + i as f32 * 0.055, 0.3 - i as f32 * 0.045, 34.0, 1500.0 + (i * 271 % 900) as f32, 260.0); } };
    DEBRIS: 1.8, 0.4, 1.0, |m| for i in 0..13 { let at = 0.1 + i as f32 * 0.1 + (i * 7 % 5) as f32 * 0.016; m.strike(at, 0.5 * (1.0 - i as f32 / 15.0), &[(90.0 + (i * 61 % 240) as f32, 1.0, 24.0), (520.0 + (i * 191 % 800) as f32, 0.3, 40.0)]); puff(m, at, 0.3 * (1.0 - i as f32 / 14.0), 26.0, 1700.0, 220.0); };
    // ---- The place itself, now and then -----------------------------------------------------
    GUST: 3.2, 0.5, 1.4, |m| m.sweep(0.0, |t| 0.5 * (t * TAU * 0.156).sin().max(0.0).powi(2), |t| 340.0 + 420.0 * (t * TAU * 0.156).sin().max(0.0) + 60.0 * (t * 7.0).sin(), 0.4);
    CREAK: 1.3, 0.5, 1.2, |m| m.each(0.0, |t, _| ((TAU * (96.0 * t + 14.0 * t * t)).sin() * 4.0 * (0.5 + 0.5 * (t * 39.0).sin())).tanh() * 0.14 * (t * 4.0).min(1.0) * (-(t - 0.7).max(0.0) * 6.0).exp());
    CALLER: 1.5, 0.7, 1.8, |m| for (i, f) in [784.0f32, 1046.0, 880.0].into_iter().enumerate() { m.each(i as f32 * 0.24, move |t, _| if t < 0.2 { (TAU * (f * t + 0.6 * (t * 34.0).sin())).sin() * 0.16 * (t * 30.0).min(1.0) * ((0.2 - t) * 22.0).min(1.0) } else { 0.0 }); };
    ICE: 1.4, 0.6, 1.8, |m| { slip(m, 0.0, 1900.0, 210.0, 9.0, 0.28, 5.0); m.strike(0.0, 0.3, &[(311.0, 1.0, 6.0), (467.0, 0.6, 8.0), (1244.0, 0.3, 14.0)]); slip(m, 0.22, 2600.0, 380.0, 12.0, 0.14, 8.0); };
    GULP: 1.0, 0.4, 0.9, |m| { slip(m, 0.0, 70.0, 190.0, 5.0, 0.5, 5.0); puff(m, 0.12, 0.5, 9.0, 700.0, 110.0); slip(m, 0.4, 110.0, 240.0, 8.0, 0.25, 9.0); };
    FAR_BELL: 3.4, 0.9, 3.0, |m| m.strike(0.0, 0.3, &[(98.0, 1.0, 1.0), (196.0, 0.5, 1.4), (233.0, 0.4, 1.6), (294.0, 0.25, 2.0), (523.0, 0.1, 3.2)]);
    // ---- Whoever has won lets everyone know -------------------------------------------------
    CHEER_MEN: 1.5, 0.45, 0.8, |m| for i in 0..7 { let k = i as f32; throat(m, k * 0.05, 0.75 + (i % 3) as f32 * 0.12, 150.0 + (i * 47 % 120) as f32, 0.35 + (i % 2) as f32 * 0.2, 0.2); };
    CHEER_BLOOM: 1.5, 0.4, 0.8, |m| for i in 0..6 { throat(m, i as f32 * 0.09, 0.5, 90.0 + (i * 83 % 260) as f32, 0.8, 0.24); };
    CHEER_LATTICE: 2.0, 0.6, 1.4, |m| for (i, n) in [0.0, 7.0, 12.0, 19.0, 12.0, 24.0].into_iter().enumerate() { m.bell(i as f32 * 0.1, semis(n), 0.13, 3.5); };
    // ---- Work ------------------------------------------------------------------------------
    PLACE: 0.4, 0.2, 0.3, |m| { m.strike(0.0, 0.8, &[(84.0, 1.0, 18.0), (212.0, 0.5, 26.0)]); puff(m, 0.0, 0.5, 22.0, 900.0, 160.0); m.strike(0.09, 0.4, &[(320.0, 1.0, 30.0)]); };
    BUILT_ANVIL: 1.2, 0.4, 1.0, |m| { m.strike(0.0, 1.0, &[(66.0, 1.0, 8.0), (131.0, 0.6, 11.0), (393.0, 0.4, 14.0), (791.0, 0.2, 18.0)]); m.sweep(0.12, |t| 0.6 * (-t * 5.0).exp(), |_| 3400.0, 0.4); m.bell(0.2, semis(0.0), 0.18, 6.0); m.bell(0.32, semis(7.0), 0.18, 5.0); };
    BUILT_BLOOM: 1.2, 0.35, 0.9, |m| { throat(m, 0.0, 0.6, 92.0, 0.7, 0.7); m.sweep(0.0, |t| 0.6 * (t * 5.0).min(1.0) * (-t * 4.0).exp(), |t| 260.0 + 600.0 * t, 0.4); throat(m, 0.45, 0.3, 190.0, 0.4, 0.3); };
    BUILT_LATTICE: 1.6, 0.6, 1.6, |m| for (i, n) in [0.0, 5.0, 10.0, 15.0, 17.0].into_iter().enumerate() { m.bell(i as f32 * 0.07, semis(n), 0.17, 3.5); };
    BUILT_TOLL: 2.4, 0.6, 2.0, |m| { m.strike(0.0, 0.7, &[(110.0, 1.0, 1.8), (220.0, 0.6, 2.4), (262.0, 0.5, 2.8), (330.0, 0.3, 3.4)]); m.strike(0.42, 0.4, &[(82.0, 1.0, 2.0), (165.0, 0.6, 2.8), (196.0, 0.4, 3.2)]); };
    BUILT_GALE: 1.4, 0.4, 1.0, |m| { m.strike(0.0, 0.9, &[(92.0, 1.0, 13.0), (208.0, 0.6, 19.0)]); m.sweep(0.0, |t| 0.5 * (-t * 4.0).exp(), |t| 1500.0 + 500.0 * (t * 20.0).sin(), 0.5); for (i, n) in [7.0, 12.0, 16.0].into_iter().enumerate() { m.bell(0.12 + i as f32 * 0.09, semis(n), 0.14, 6.0); } };
    HATCH: 0.4, 0.2, 0.3, |m| { throat(m, 0.05, 0.16, 280.0, 0.9, 0.5); puff(m, 0.0, 0.7, 20.0, 1500.0, 300.0); };
    WARP: 0.9, 0.5, 1.0, |m| { m.each(0.0, |t, _| (TAU * (260.0 * t + 700.0 * t * t)).sin() * 0.3 * (t * 5.0).min(1.0) * (-(t - 0.4).max(0.0) * 9.0).exp()); m.bell(0.42, 1568.0, 0.2, 7.0); m.bell(0.42, 2349.0, 0.1, 9.0); };
    DOOR: 0.3, 0.2, 0.3, |m| { m.strike(0.0, 0.5, &[(170.0, 1.0, 24.0), (520.0, 0.4, 34.0)]); m.sweep(0.04, |t| 0.3 * (-t * 14.0).exp(), |_| 2600.0, 0.4); };
    PICK: 0.12, 0.1, 0.15, |m| { m.strike(0.0, 0.4, &[(1680.0, 0.7, 40.0), (2620.0, 0.4, 60.0)]); puff(m, 0.0, 0.25, 60.0, 3000.0, 700.0); };
    DIG: 0.8, 0.2, 0.5, |m| { m.sweep(0.0, |t| 1.0 * (t * 10.0).min(1.0) * (-t * 5.0).exp(), |t| 300.0 + 140.0 * (t * 44.0).sin(), 0.8); m.strike(0.3, 0.7, &[(58.0, 1.0, 12.0)]); };
    CRATE: 1.4, 0.4, 1.0, |m| { m.sweep(0.0, |t| 0.8 * (t * 2.2).min(1.0) * (-(t - 0.5).max(0.0) * 9.0).exp(), |t| 3200.0 - 2200.0 * t, 0.4); m.strike(0.55, 1.2, &[(55.0, 1.0, 9.0), (143.0, 0.5, 14.0), (610.0, 0.2, 20.0)]); };
    // ---- Skills ----------------------------------------------------------------------------
    BLINK: 0.4, 0.4, 0.6, |m| { slip(m, 0.0, 420.0, 2600.0, 9.0, 0.35, 11.0); m.sweep(0.0, |t| 0.4 * (-t * 14.0).exp(), |t| 1500.0 + 9000.0 * t, 0.3); };
    STORM: 2.6, 0.5, 1.6, |m| { for i in 0..14 { let at = i as f32 * 0.17 + (i % 3) as f32 * 0.05; m.each(at, move |t, _| ((TAU * (140.0 + (i * 37 % 90) as f32) * t).sin() * 7.0).tanh() * 0.3 * (-t * 16.0).exp()); puff(m, at, 0.5, 20.0, 5600.0, 700.0); } m.each(0.0, |t, _| ((TAU * 55.0 * t).sin() + (TAU * 82.8 * t).sin()) * 0.25 * (t * 4.0).min(1.0) * (-(t - 1.8).max(0.0) * 3.0).exp()); };
    DOME: 1.3, 0.6, 1.2, |m| for (i, n) in [-12.0, -5.0, 0.0, 4.0].into_iter().enumerate() { m.bell(i as f32 * 0.02, semis(n), 0.22, 2.6); };
    MEND: 0.8, 0.4, 0.8, |m| for (i, n) in [4.0, 7.0, 11.0].into_iter().enumerate() { m.bell(i as f32 * 0.07, semis(n), 0.17, 5.0); };
    SURGE: 1.1, 0.4, 0.9, |m| { throat(m, 0.0, 0.8, 70.0, 1.2, 0.8); for i in 0..3 { throat(m, 0.4 + i as f32 * 0.13, 0.12, 300.0 + i as f32 * 60.0, 0.6, 0.3); } };
    BURN: 0.5, 0.2, 0.4, |m| m.sweep(0.0, |t| 0.9 * (t * 20.0).min(1.0) * (-t * 7.0).exp(), |t| 500.0 + 2600.0 * t, 0.5);
    CHAIN: 0.9, 0.3, 0.6, |m| { for i in 0..11 { m.strike(i as f32 * 0.032, 0.22, &[(1500.0 + (i * 311 % 800) as f32, 0.6, 38.0), (2900.0, 0.3, 50.0)]); } m.strike(0.36, 0.9, &[(71.0, 1.0, 12.0), (163.0, 0.5, 18.0)]); };
    HORN: 2.2, 0.7, 1.8, |m| m.each(0.0, |t, _| ((TAU * 82.0 * t).sin() * 2.6 + (TAU * 123.4 * t).sin() * 1.3).tanh() * 0.4 * (t * 5.0).min(1.0) * (-(t - 1.1).max(0.0) * 4.0).exp());
    SQUALL: 2.6, 0.4, 1.4, |m| m.sweep(0.0, |t| 1.0 * (t * 2.5).min(1.0) * (-(t - 1.2).max(0.0) * 2.4).exp(), |t| 640.0 + 360.0 * (t * 9.0).sin() + 150.0 * (t * 23.0).sin(), 0.35);
    COINS: 0.8, 0.3, 0.6, |m| for i in 0..7 { let f = 1900.0 + (i * 431 % 1500) as f32; m.strike(i as f32 * 0.055, 0.2, &[(f, 1.0, 18.0), (f * 1.47, 0.5, 22.0)]); };
    // ---- Voices: chosen, going, fighting ---------------------------------------------------
    HEAR_ANVIL: 0.26, 0.1, 0.2, |m| { m.strike(0.0, 0.25, &[(940.0, 0.5, 40.0)]); m.each(0.03, |t, _| if t < 0.16 { ((TAU * 145.0 * t).sin() * 3.0 + (TAU * 290.0 * t).sin()).tanh() * 0.22 * (0.4 + 0.6 * (t * 160.0).sin().abs()) } else { 0.0 }); m.strike(0.2, 0.2, &[(1180.0, 0.5, 60.0)]); };
    GO_ANVIL: 0.3, 0.1, 0.2, |m| for (i, f) in [165.0f32, 220.0].into_iter().enumerate() { m.each(0.02 + i as f32 * 0.11, move |t, _| if t < 0.09 { ((TAU * f * t).sin() * 3.0 + (TAU * f * 2.0 * t).sin()).tanh() * 0.24 * (0.5 + 0.5 * (t * 190.0).sin().abs()) } else { 0.0 }); };
    FIGHT_ANVIL: 0.4, 0.15, 0.3, |m| { for (i, f) in [196.0f32, 196.0, 147.0].into_iter().enumerate() { m.each(0.02 + i as f32 * 0.09, move |t, _| if t < 0.08 { ((TAU * f * t).sin() * 5.0 + (TAU * f * 1.5 * t).sin()).tanh() * 0.28 } else { 0.0 }); } m.strike(0.0, 0.4, &[(98.0, 1.0, 20.0)]); };
    HEAR_BLOOM: 0.3, 0.15, 0.3, |m| throat(m, 0.0, 0.2, 230.0, 0.35, 0.55);
    GO_BLOOM: 0.3, 0.15, 0.3, |m| { throat(m, 0.0, 0.1, 260.0, -0.2, 0.5); throat(m, 0.11, 0.12, 310.0, 0.3, 0.5); };
    FIGHT_BLOOM: 0.5, 0.2, 0.4, |m| { throat(m, 0.0, 0.36, 150.0, 0.9, 0.8); m.sweep(0.0, |t| 0.35 * (t * 9.0).min(1.0) * (-t * 7.0).exp(), |t| 900.0 + 2600.0 * t, 0.4); };
    HEAR_LATTICE: 0.5, 0.45, 0.8, |m| { m.bell(0.0, semis(12.0), 0.13, 9.0); m.bell(0.05, semis(19.0), 0.09, 10.0); };
    GO_LATTICE: 0.5, 0.45, 0.8, |m| { m.bell(0.0, semis(7.0), 0.13, 9.0); m.bell(0.07, semis(14.0), 0.11, 9.0); };
    FIGHT_LATTICE: 0.6, 0.45, 0.9, |m| { m.bell(0.0, semis(0.0), 0.16, 8.0); m.bell(0.05, semis(1.0), 0.12, 8.0); m.bell(0.1, semis(12.0), 0.12, 8.0); };
    HEAR_TOLL: 0.6, 0.45, 0.8, |m| { m.strike(0.0, 0.3, &[(196.0, 1.0, 7.0), (392.0, 0.5, 9.0), (466.0, 0.4, 10.0)]); throat(m, 0.02, 0.3, 88.0, -0.15, 0.28); };
    GO_TOLL: 0.6, 0.45, 0.8, |m| { throat(m, 0.0, 0.2, 98.0, -0.1, 0.34); throat(m, 0.2, 0.24, 78.0, -0.1, 0.34); };
    FIGHT_TOLL: 0.8, 0.5, 0.9, |m| { throat(m, 0.0, 0.5, 70.0, 0.5, 0.5); m.strike(0.0, 0.4, &[(147.0, 1.0, 6.0), (294.0, 0.5, 8.0), (350.0, 0.4, 9.0)]); };
    HEAR_GALE: 0.4, 0.2, 0.4, |m| { m.each(0.0, |t, _| if t < 0.16 { (TAU * (880.0 * t + 900.0 * t * t)).sin() * 0.2 * (t * 60.0).min(1.0) * ((0.16 - t) * 40.0).min(1.0) } else { 0.0 }); puff(m, 0.0, 0.2, 20.0, 4200.0, 1500.0); };
    GO_GALE: 0.45, 0.2, 0.4, |m| for (i, f) in [988.0f32, 1318.0].into_iter().enumerate() { m.each(i as f32 * 0.12, move |t, _| if t < 0.12 { (TAU * f * t).sin() * 0.2 * (t * 70.0).min(1.0) * ((0.12 - t) * 40.0).min(1.0) } else { 0.0 }); };
    FIGHT_GALE: 0.6, 0.25, 0.5, |m| { for (i, f) in [740.0f32, 988.0, 1480.0].into_iter().enumerate() { m.each(i as f32 * 0.085, move |t, _| if t < 0.13 { ((TAU * f * t).sin() + (TAU * f * 2.0 * t).sin() * 0.3) * 0.2 * (t * 70.0).min(1.0) * ((0.13 - t) * 40.0).min(1.0) } else { 0.0 }); } puff(m, 0.0, 0.4, 9.0, 3600.0, 700.0); };
    // ---- Word from the field ----------------------------------------------------------------
    ALARM: 1.1, 0.35, 0.8, |m| for i in 0..3 { m.each(i as f32 * 0.24, |t, _| if t < 0.17 { ((TAU * 523.0 * t).sin() + (TAU * 784.0 * t).sin() * 0.5).tanh() * 0.32 * (t * 90.0).min(1.0) * ((0.17 - t) * 50.0).min(1.0) } else { 0.0 }); };
    CANNOT: 0.22, 0.15, 0.2, |m| { m.strike(0.0, 0.4, &[(174.0, 0.7, 20.0), (185.0, 0.7, 20.0)]); };
    LEARNED: 1.4, 0.5, 1.4, |m| for (i, n) in [0.0, 4.0, 7.0, 11.0, 16.0].into_iter().enumerate() { m.bell(i as f32 * 0.09, semis(n), 0.17, 4.0); };
    PING: 0.8, 0.5, 1.0, |m| { m.bell(0.0, semis(12.0), 0.22, 6.0); m.bell(0.16, semis(17.0), 0.22, 5.0); };
    WAVE: 3.4, 0.8, 2.6, |m| { throat(m, 0.0, 2.8, 41.0, 0.3, 1.0); m.each(0.0, |t, _| ((TAU * 55.0 * t).sin() * 2.0 + (TAU * 110.7 * t).sin()).tanh() * 0.4 * (t * 1.5).min(1.0) * (-(t - 1.6).max(0.0) * 1.8).exp()); };
    WON: 3.6, 0.7, 3.0, |m| { for (i, n) in [0.0, 4.0, 7.0, 12.0, 16.0, 19.0, 24.0].into_iter().enumerate() { m.bell(i as f32 * 0.13, semis(n - 5.0), 0.2, 2.0); } m.strike(0.0, 0.9, &[(65.0, 1.0, 3.0), (98.0, 0.6, 4.0)]); };
    LOST: 3.6, 0.8, 3.0, |m| { for (i, n) in [7.0, 3.0, 0.0, -5.0, -12.0].into_iter().enumerate() { m.bell(i as f32 * 0.32, semis(n - 7.0), 0.22, 1.8); } m.strike(1.3, 1.0, &[(36.0, 1.0, 2.0), (54.0, 0.6, 3.0)]); };
    // ---- Menus -----------------------------------------------------------------------------
    MOVE: 0.06, 0.1, 0.1, |m| m.strike(0.0, 0.16, &[(1040.0, 0.7, 60.0), (1660.0, 0.3, 80.0)]);
    ACCEPT: 0.35, 0.25, 0.4, |m| { m.strike(0.0, 0.5, &[(130.0, 1.0, 26.0), (392.0, 0.5, 30.0)]); m.bell(0.04, semis(7.0), 0.16, 13.0); };
    BACK: 0.22, 0.2, 0.3, |m| m.strike(0.0, 0.45, &[(196.0, 0.8, 24.0), (131.0, 0.7, 20.0)]);
    DENY: 0.2, 0.2, 0.3, |m| m.strike(0.0, 0.4, &[(139.0, 0.7, 20.0), (147.0, 0.7, 20.0)]);
    PRESS: 0.07, 0.05, 0.1, |m| m.strike(0.0, 0.24, &[(720.0, 0.7, 60.0), (1310.0, 0.3, 80.0)]);
}

pub static HUMS: &[Noise] = &[
    // Wind over open ground.
    Noise { seconds: 6.0, make: |m| m.sweep(0.0, |t| 0.4 + 0.2 * (t * TAU / 6.0).sin(), |t| 380.0 + 190.0 * (t * TAU / 3.0).sin(), 0.6), wet: 0.0, tail: 0.0 },
    // What glows in the fault: a slow boil.
    Noise { seconds: 4.0, make: |m| { m.sweep(0.0, |t| 0.7 + 0.25 * (t * TAU).sin(), |t| 110.0 + 40.0 * (t * TAU / 2.0).sin(), 0.8); m.each(0.0, |t, _| (TAU * 38.0 * t).sin() * 0.2 * (1.0 + (TAU * 0.5 * t).sin())); }, wet: 0.0, tail: 0.0 },
    // Night in the jungle.
    Noise { seconds: 4.0, make: |m| m.each(0.0, |t, _| { let c = |f: f32, r: f32| (TAU * f * t).sin() * (TAU * r * t).sin().max(0.0).powi(6); (c(3250.0, 7.0) + c(4100.0, 5.5) * 0.7 + c(2450.0, 1.5) * 0.6) * 0.12 }), wet: 0.0, tail: 0.0 },
    // A battle, far or near.
    Noise { seconds: 3.0, make: |m| m.sweep(0.0, |t| 0.8 + 0.3 * (t * TAU / 1.5).sin(), |t| 90.0 + 40.0 * (t * TAU).sin(), 0.9), wet: 0.0, tail: 0.0 },
];

pub static SONGS: &[Song] = &[
    Song {
        name: "WHAT THE GROUND KEEPS", bpm: 82.0, key: 45, scale: DORIAN, chords: [1, 4, 1, 7, 6, 4, 5, 5],
        tune: ["a-------", "d---f---", "e-------", "g---d---", "f---c---", "d-------", "e---b---", "--------"],
        lead: Lead::Flute, arp: [0, 2, 4, 2, 5, 4, 2, 1], arp_voice: Lead::String, beat: Beat::Soft, grit: 0.25, seed: 301, pad: Pad::Choir, ..PLAIN
    },
    // Anvil.
    Song {
        name: "SHIFT WHISTLE", bpm: 104.0, key: 40, scale: DORIAN, chords: [1, 1, 4, 4, 1, 1, 7, 5],
        tune: ["a-c-d-e-", "--d-c-a-", "d-f-g-a-", "--g-f-d-", "a-c-d-e-", "g---e---", "d-b-g-b-", "e-------"],
        lead: Lead::String, arp: [0, 0, 4, 0, 2, 0, 4, 2], arp_voice: Lead::Pluck, beat: Beat::Funk, grit: 0.7, seed: 302, pad: Pad::Organ, swing: 0.25,
        other: Some(([6, 7, 1, 1], ["f---a---", "g---b---", "e-c-a-c-", "a-------"])), ..PLAIN
    },
    Song {
        name: "THIRTY MEN DOWN", bpm: 118.0, key: 38, scale: MINOR, chords: [1, 6, 3, 7, 1, 6, 4, 5],
        tune: ["a---a-c-", "c---a-f-", "e---g-e-", "d---b---", "a-c-e-a-", "a-f-c-f-", "f---d---", "e-------"],
        lead: Lead::Brass, arp: [0, 4, 0, 2, 0, 4, 1, 2], arp_voice: Lead::Square, beat: Beat::Factory, grit: 0.8, pump: true, seed: 303, pad: Pad::Warm, ..PLAIN
    },
    // Bloom.
    Song {
        name: "SOFT UNDERFOOT", bpm: 96.0, key: 41, scale: PHRYGIAN, chords: [1, 2, 1, 7, 1, 2, 6, 1],
        tune: ["a-b-a---", "f---b---", "e---a---", "g-f-d---", "a-b-c-b-", "b---f---", "f-a-c---", "a-------"],
        lead: Lead::Marimba, arp: [0, 3, 1, 4, 2, 5, 3, 1], arp_voice: Lead::Marimba, beat: Beat::Trap, grit: 0.55, seed: 304, pad: Pad::Choir, ..PLAIN
    },
    Song {
        name: "MANY MOUTHS", bpm: 128.0, key: 43, scale: HARMONIC, chords: [1, 1, 4, 5, 1, 6, 4, 5],
        tune: ["a.b.c.b.", "a---e---", "d.e.f.e.", "e---b---", "a.c.b.d.", "c---a---", "f-d-b-d-", "e---g---"],
        lead: Lead::Marimba, arp: [0, 1, 0, 2, 0, 3, 0, 1], arp_voice: Lead::Chip, beat: Beat::Break, grit: 0.8, seed: 305, pad: Pad::Warm, ..PLAIN
    },
    // Lattice.
    Song {
        name: "COUNTING LIGHT", bpm: 100.0, key: 46, scale: LYDIAN, chords: [1, 2, 1, 5, 6, 2, 4, 5],
        tune: ["e---b---", "f---d---", "g---e---", "b---d---", "c-e-a---", "d-f-b---", "a---f---", "g-------"],
        lead: Lead::Bell, arp: [0, 2, 4, 6, 5, 4, 2, 1], arp_voice: Lead::Bell, beat: Beat::Wave, grit: 0.35, seed: 306, pad: Pad::Glass, ..PLAIN
    },
    Song {
        name: "NINE HUNDRED YEARS LATE", bpm: 132.0, key: 42, scale: MINOR, chords: [1, 6, 7, 1, 4, 6, 7, 5],
        tune: ["a---e---", "c---a---", "b---d---", "a-------", "d-f-a---", "c-a-f---", "g-b-d---", "e---b---"],
        lead: Lead::Organ, arp: [0, 2, 4, 5, 6, 5, 4, 2], arp_voice: Lead::Saw, beat: Beat::Trance, grit: 0.6, pump: true, seed: 307, pad: Pad::Choir,
        other: Some(([6, 7, 1, 5], ["f---c---", "g---d---", "a-e-c-e-", "b---e---"])), ..PLAIN
    },
    // Holding out.
    Song {
        name: "DOORS OF THE FAULT", bpm: 140.0, key: 37, scale: PHRYGIAN, chords: [1, 1, 2, 1, 1, 6, 7, 1],
        tune: ["a.a.b.a.", "e---c---", "b.b.d.b.", "a---e---", "a.a.b.c.", "f---a---", "g---b---", "a-------"],
        lead: Lead::Brass, arp: [0, 0, 1, 0, 0, 4, 0, 1], arp_voice: Lead::Square, beat: Beat::Drums, grit: 0.95, pump: true, seed: 308, pad: Pad::Choir, ..PLAIN
    },
    // Toll.
    Song {
        name: "NOBODY TOLD THE WATCH", bpm: 88.0, key: 38, scale: HARMONIC, chords: [1, 1, 4, 5, 1, 6, 4, 5],
        tune: ["a---e---", "c---a---", "d---f---", "e---g---", "a-b-c-b-", "a---f---", "d-c-b-a-", "e-------"],
        lead: Lead::Organ, arp: [0, 4, 7, 4, 0, 4, 2, 4], arp_voice: Lead::Bell, beat: Beat::Soft, grit: 0.45, seed: 309, pad: Pad::Choir, ..PLAIN
    },
    Song {
        name: "GET UP AGAIN", bpm: 112.0, key: 40, scale: MINOR, chords: [1, 7, 6, 5, 1, 7, 4, 5],
        tune: ["a.a.a.c.", "b---g---", "a---f---", "e---b---", "a.a.c.e.", "d---b---", "f-e-d-c-", "e-------"],
        lead: Lead::Brass, arp: [0, 0, 2, 0, 4, 0, 2, 0], arp_voice: Lead::String, beat: Beat::Drums, grit: 0.75, seed: 310, pad: Pad::Organ, ..PLAIN
    },
    // Gale.
    Song {
        name: "ONE ROPE", bpm: 108.0, key: 43, scale: LYDIAN, chords: [1, 5, 2, 1, 4, 1, 5, 5],
        tune: ["g-b-d---", "d-c-b---", "a-b-c-e-", "g-------", "e-d-c---", "b-c-d-g-", "a---f---", "d-------"],
        lead: Lead::Flute, arp: [0, 2, 4, 2, 5, 4, 2, 4], arp_voice: Lead::Pluck, beat: Beat::Funk, grit: 0.4, seed: 311, pad: Pad::Warm, swing: 0.3, ..PLAIN
    },
    Song {
        name: "THE LONG WAY DOWN", bpm: 134.0, key: 45, scale: DORIAN, chords: [1, 4, 1, 7, 1, 4, 5, 1],
        tune: ["a-c-e-g-", "f-d-a---", "e-c-a-c-", "g---b---", "a-c-e-a-", "f-g-a-f-", "e-d-b-g-", "a-------"],
        lead: Lead::String, arp: [0, 2, 0, 4, 0, 2, 5, 4], arp_voice: Lead::Pluck, beat: Beat::Break, grit: 0.65, pump: true, seed: 312, pad: Pad::Glass, ..PLAIN
    },
];

/// Which of them are played for a people, one after the other.
fn songs(p: People) -> [usize; 2] {
    match p {
        People::Anvil => [1, 2],
        People::Bloom => [3, 4],
        People::Toll => [8, 9],
        People::Gale => [10, 11],
        _ => [5, 6],
    }
}
/// Seconds before another song comes.
const SONG_LASTS: f32 = 260.0;

#[derive(Default)]
pub struct Ears {
    /// Seconds until each sound may be heard again.
    rest: Vec<f32>,
    alarm: f32,
    over: bool,
    wave: u16,
    clock: f32,
    voice: f32,
    /// Until the next step is heard, the next word of the land, and the next cheer.
    step: f32,
    land: f32,
    cheer: f32,
    /// How many answers there were: no two in a row are the same.
    answers: usize,
}

fn gun(k: Kind, arm: usize) -> S {
    let a = &k.def().arms[arm];
    match k {
        Kind::Bulwark => S::FLAME,
        Kind::Wasp => S::ZAP,
        Kind::Longbore | Kind::Halo | Kind::Beamer => S::RAIL,
        Kind::Thornback => S::THORNS,
        Kind::Arc => S::SWEEP,
        Kind::Maul => S::HAMMER,
        Kind::Lance | Kind::Cathedral => S::ROCKET,
        Kind::Titan => if arm == 1 { S::ROCKET } else { S::HEAVY_GUN },
        Kind::Kestrel | Kind::Sentry => S::HEAVY_GUN,
        Kind::Behemoth | Kind::Colossus => S::TUSK,
        Kind::Sentinel | Kind::Shade => S::BLADE,
        Kind::Barb | Kind::Spine | Kind::Nurse => S::BARBS,
        Kind::Linesman => S::MUSKET,
        Kind::Thunderhead | Kind::Pendulum => S::THUNDER,
        Kind::Cracker => S::ROCKET,
        Kind::Skiff | Kind::Bola | Kind::Whaler | Kind::Stormcrow | Kind::Boltmast => S::STRING,
        Kind::Kettle | Kind::Puffer | Kind::Moth | Kind::Censer | Kind::Watchfire => S::BURN,
        Kind::King | Kind::Revenant | Kind::Watchman => S::BLADE,
        Kind::Tusker | Kind::Wrecker => S::TUSK,
        Kind::Millstone => S::WHOOSH,
        _ if a.range < 1.0 => S::CLAW,
        _ => match (a.flight, k.def().people) {
            (Flight::Lob(_), _) => S::CANNON,
            (Flight::Homing(_), People::Bloom | People::Wild) => S::SPIT,
            (Flight::Homing(_), _) => S::LASER,
            (_, People::Lattice) => S::LASER,
            _ => S::REPEATER,
        },
    }
}

/// Larger ones sound lower.
fn pitch(k: Kind) -> f32 {
    1.25 - (k.def().radius.min(1.6)) * 0.42
}

#[allow(clippy::too_many_arguments)]
pub fn play(r: Res<Round>, desk: Res<Desk>, stage: Res<Stage>, actors: Res<Actors>, room: Res<Room>, mut speaker: ResMut<Speaker>, time: Res<Time>, mut ears: Local<Ears>) {
    let dt = time.delta_secs();
    let e = &mut *ears;
    if e.rest.is_empty() {
        e.rest = vec![0.0; SOUNDS.len()];
    }
    e.rest.iter_mut().for_each(|r| *r -= dt);
    e.alarm -= dt;
    e.voice -= dt;
    e.clock += dt;
    let Some(w) = r.world.as_deref().filter(|_| room.playing()) else {
        speaker.song = 0;
        speaker.drive = 0.15;
        speaker.quiet();
        speaker.hum(0, 0.3, 0.9);
        (e.over, e.wave, e.clock) = (false, 0, 0.0);
        return;
    };
    // (What is in the middle of the picture should sound near, however high the eye is.)
    speaker.carry = desk.far * 1.05;
    let people = r.eyes().or(Some(0)).filter(|m| w.players.get(*m as usize).is_some_and(|p| p.people.is_some())).map_or(People::Lattice, |m| w.players[m as usize].people());
    speaker.song = if w.director.mode == crate::rules::Mode::Holdout { 7 } else { songs(people)[(e.clock / SONG_LASTS) as usize % 2] };
    let goal = if r.over > 0.0 { 0.0 } else { (actors.heat * 1.5 + 0.12).min(1.0) };
    speaker.drive += (goal - speaker.drive) * (dt * 0.9).min(1.0);
    let high = 1.0 - ((desk.far - 17.0) / 60.0).clamp(0.0, 0.7);
    let mood = w.land.mood;
    speaker.hum(0, match mood { Mood::Frost => 0.55, Mood::Dusk => 0.35, _ => 0.2 } * (1.3 - high), if mood == Mood::Frost { 1.25 } else { 0.95 });
    speaker.hum(1, if mood == Mood::Ember { 0.5 } else { 0.25 } * high, if mood == Mood::Frost { 0.7 } else { 1.0 });
    speaker.hum(2, if mood == Mood::Jungle { 0.5 * high } else { 0.0 }, 1.0);
    speaker.hum(3, actors.heat * 0.5, 1.0);
    let team = r.eyes().map(|m| w.team(m));
    let heard = |p: Vec2| team.is_none_or(|t| w.seen_at(t, p) >= 2);
    // The same sound again and again is one sound: a hundred rifles are a rattle, not a wall.
    let mut say = |e: &mut Ears, s: S, at: Option<Vec2>, loud: f32, tone: f32, rest: f32| {
        if e.rest[s as usize] > 0.0 {
            return;
        }
        e.rest[s as usize] = rest;
        let tone = tone * (1.0 + ((e.clock * 971.0).sin() * 0.06));
        match at {
            Some(p) => speaker.at(s as usize, stage.at(p), loud, tone),
            None => speaker.play_as(s as usize, loud, tone),
        }
    };
    for ev in &r.events {
        match ev {
            Event::Fired { kind, arm, from, to, .. } if heard(*to) || heard(*from) => {
                let s = gun(*kind, *arm as usize);
                let loud = match s { S::CANNON => 1.0, S::TUSK | S::HAMMER | S::THORNS | S::SWEEP => 0.7, S::HEAVY_GUN | S::RAIL => 0.55, S::CLAW | S::BLADE => 0.32, _ => 0.4 };
                say(e, s, Some(*from), loud, pitch(*kind).max(0.7), if matches!(s, S::CANNON | S::TUSK | S::HAMMER) { 0.09 } else { 0.055 });
            }
            Event::Landed { kind, arm, at, .. } if heard(*at) => {
                let s = match gun(*kind, *arm as usize) { S::CANNON => S::BURST, S::SPIT => S::SPLAT, _ if *kind == Kind::Popper => S::POP, _ => S::TINK };
                say(e, s, Some(*at), if s == S::TINK { 0.18 } else { 0.55 }, 1.0, 0.07);
            }
            Event::Struck(id) => {
                if let Some(b) = w.get(*id).filter(|b| heard(b.at)) {
                    let tags = b.kind.def().tags;
                    let (s, loud) = if b.shield > 0.0 { (S::SHIELD, 0.22) } else if b.kind.is_building() && b.kind.def().people != People::Bloom { (S::CRUMBLE, 0.2) } else if tags & (tag::MECH | tag::HEAVY) != 0 && tags & tag::BIO == 0 || matches!(b.kind, Kind::Watchman | Kind::Pike) { (S::CLANK, 0.16) } else { (S::THUD, 0.2) };
                    say(e, s, Some(b.at), loud, pitch(b.kind).max(0.7), 0.11);
                }
            }
            Event::Died { kind, at, owner, .. } if *owner != NOBODY && heard(*at) => {
                let big = kind.is_building() || kind.def().radius > 0.78;
                let s = match (kind.def().people, big) {
                    (People::Bloom, false) => S::SQUELCH,
                    (People::Bloom, true) => S::ROAR,
                    (People::Lattice, false) => S::SHATTER,
                    (People::Lattice, true) => S::COLLAPSE,
                    (People::Toll, false) => S::RATTLE,
                    (People::Toll, true) => S::BELL,
                    (People::Gale, false) => S::SPLINTER,
                    (People::Wild, false) => S::SQUELCH,
                    (People::Wild, true) => S::ROAR,
                    (_, false) => S::BURST,
                    (_, true) => S::BLAST,
                };
                say(e, s, Some(*at), if big { 1.2 } else { 0.6 }, pitch(*kind).max(0.75), if big { 0.15 } else { 0.06 });
                if kind.is_building() && kind.def().people != People::Bloom {
                    say(e, S::DEBRIS, Some(*at), 0.7, 1.15 - kind.def().size as f32 * 0.06, 0.3);
                }
            }
            Event::Born { kind, owner, at, .. } if w.tick > 20 && *owner != NOBODY && heard(*at) => {
                let s = match kind.def().people { People::Bloom => S::HATCH, People::Lattice => S::WARP, People::Toll => S::RATTLE, People::Gale => S::WHOOSH, _ => S::DOOR };
                say(e, s, Some(*at), 0.45, pitch(*kind).max(0.7), 0.12);
            }
            Event::Founded { at, .. } if heard(*at) => say(e, S::PLACE, Some(*at), 0.6, 1.0, 0.08),
            Event::Built { kind, at, .. } if heard(*at) => {
                let s = match kind.def().people { People::Bloom => S::BUILT_BLOOM, People::Lattice => S::BUILT_LATTICE, People::Toll => S::BUILT_TOLL, People::Gale => S::BUILT_GALE, _ => S::BUILT_ANVIL };
                say(e, s, Some(*at), 0.7, 1.1 - kind.def().size as f32 * 0.05, 0.2);
            }
            Event::Learned { player, .. } if Some(*player) == r.me => say(e, S::LEARNED, None, 0.6, 1.0, 0.5),
            Event::Used { skill, to, from, .. } if heard(*to) || heard(*from) => {
                let (s, loud) = match skill {
                    Skill::Blink => (S::BLINK, 0.6),
                    Skill::Storm => (S::STORM, 0.9),
                    Skill::Barrier => (S::DOME, 0.7),
                    Skill::Mend => (S::MEND, 0.5),
                    Skill::Quicken => (S::DOME, 0.5),
                    Skill::Surge => (S::SURGE, 0.7),
                    Skill::Redline => (S::BURN, 0.5),
                    Skill::Brood | Skill::Snare => (S::THORNS, 0.7),
                    Skill::Tithe => (S::BUILT_TOLL, 0.6),
                    Skill::Echoes | Skill::Bind => (S::BELL, 0.8),
                    Skill::Hook => (S::CHAIN, 0.8),
                    Skill::Gust => (S::WHOOSH, 1.0),
                    Skill::Mist => (S::HORN, 0.7),
                    Skill::Squall => (S::SQUALL, 0.9),
                    Skill::Barter => (S::COINS, 0.7),
                    Skill::Trade => (S::BLINK, 0.8),
                    _ => (S::DOOR, 0.5),
                };
                say(e, s, Some(*to), loud, 1.0, 0.1);
            }
            Event::Burst { at, .. } if heard(*at) => say(e, S::POP, Some(*at), 0.6, 0.9, 0.07),
            Event::Rose { at, .. } if heard(*at) => say(e, S::ROSE, Some(*at), 0.5, 1.0, 0.12),
            Event::Dug(at, _) if heard(*at) => say(e, S::DIG, Some(*at), 0.6, 1.0, 0.1),
            Event::Crate(at) if heard(*at) => say(e, S::CRATE, Some(*at), 0.8, 1.0, 0.2),
            Event::Attacked { player, at, .. } if Some(*player) == r.me && e.alarm <= 0.0 && at.distance(desk.focus) > 14.0 => {
                e.alarm = 9.0;
                say(e, S::ALARM, None, 0.5, 1.0, 1.0);
            }
            Event::Cannot { player, .. } if Some(*player) == r.me => say(e, S::CANNOT, None, 0.6, 1.0, 0.15),
            Event::Ping { player, .. } if r.me.is_none_or(|m| w.team(m) == w.team(*player)) => say(e, S::PING, None, 0.7, 1.0, 0.2),
            Event::Said(_) => say(e, S::PING, None, 0.4, 0.75, 0.5),
            _ => {}
        }
    }
    // Picks and saws around the ore.
    if desk.far < 50.0 && let Some(b) = w.bodies.iter().skip((e.clock * 60.0) as usize % 7).step_by(7).find(|b| b.kind.is_worker() && b.work > 0 && b.load == 0 && b.idle().then_some(()).is_none() && b.at.distance(desk.focus) < desk.reach() && heard(b.at)) {
        say(e, S::PICK, Some(b.at), 0.16, if b.kind == Kind::Mote { 1.6 } else { 0.9 }, 0.16);
    }
    // Feet, wheels and wings of whoever is on the move here: one of them after the other.
    e.step -= dt;
    if desk.far < 48.0 && e.step <= 0.0 {
        let near: Vec<&crate::world::Body> = w.bodies.iter().filter(|b| b.alive() && b.kind.is_unit() && !b.kind.is_worker() && b.at.distance_squared(b.was) > 0.002 && b.at.distance(desk.focus) < desk.reach() * 0.8 && heard(b.at)).collect();
        e.step = 0.24 / (1.0 + near.len() as f32 * 0.12).min(2.6);
        if let Some(b) = near.get((e.clock * 7919.0) as usize % near.len().max(1)) {
            let d = b.kind.def();
            let heavy = d.radius > 0.72;
            let s = match (b.kind, d.people) {
                _ if d.flies() => S::WINGS,
                (Kind::Cracker | Kind::Whaler | Kind::Skiff | Kind::Foghorn | Kind::Catafalque | Kind::Wasp | Kind::Millstone, _) => S::WHEELS,
                _ if heavy => S::TREAD,
                (_, People::Bloom | People::Wild) => S::CLAWS,
                (_, People::Lattice) => S::CHIME,
                (Kind::Hound | Kind::Tusker, _) => S::CLAWS,
                _ => S::BOOTS,
            };
            say(e, s, Some(b.at), if heavy { 0.34 } else if d.flies() { 0.12 } else { 0.15 }, pitch(b.kind).max(0.7), 0.05);
        }
    }
    // The land says something of its own now and then, from somewhere out there.
    e.land -= dt;
    if e.land <= 0.0 {
        let lot = (e.clock * 331.7).sin().abs().fract();
        e.land = 5.0 + lot * 9.0;
        let all: &[S] = match mood { Mood::Dusk => &[S::GUST, S::CREAK, S::GULP], Mood::Jungle => &[S::CALLER, S::CALLER, S::CREAK], Mood::Frost => &[S::ICE, S::GUST, S::GUST], Mood::Ember => &[S::GULP, S::FAR_BELL, S::GULP, S::CREAK] };
        let from = desk.focus + Vec2::from_angle(e.clock * 2.7) * desk.reach() * 0.6;
        say(e, all[(lot * 97.0) as usize % all.len()], Some(from), 0.3 * high, 0.85 + lot * 0.3, 1.0);
    }
    // Those who are left have won, and say so.
    e.cheer -= dt;
    if let Some(team) = w.over && e.cheer <= 0.0 && let Some(b) = w.bodies.iter().filter(|b| b.alive() && b.kind.is_unit() && b.owner != NOBODY && w.team(b.owner) == team).min_by(|p, q| p.at.distance_squared(desk.focus).total_cmp(&q.at.distance_squared(desk.focus))).filter(|b| b.at.distance(desk.focus) < desk.reach() * 1.5) {
        e.cheer = 1.1;
        let s = match b.kind.def().people { People::Bloom | People::Wild => S::CHEER_BLOOM, People::Lattice => S::CHEER_LATTICE, _ => S::CHEER_MEN };
        say(e, s, Some(b.at), 0.6, match b.kind.def().people { People::Toll => 0.72, People::Gale => 1.15, _ => 1.0 }, 0.5);
    }
    for t in &desk.told {
        let voice = |k: Kind, n: usize| match (k.def().people, n) {
            (People::Bloom, 0) => S::HEAR_BLOOM,
            (People::Bloom, 1) => S::GO_BLOOM,
            (People::Bloom, _) => S::FIGHT_BLOOM,
            (People::Lattice, 0) => S::HEAR_LATTICE,
            (People::Lattice, 1) => S::GO_LATTICE,
            (People::Lattice, _) => S::FIGHT_LATTICE,
            (People::Toll, 0) => S::HEAR_TOLL,
            (People::Toll, 1) => S::GO_TOLL,
            (People::Toll, _) => S::FIGHT_TOLL,
            (People::Gale, 0) => S::HEAR_GALE,
            (People::Gale, 1) => S::GO_GALE,
            (People::Gale, _) => S::FIGHT_GALE,
            (_, 0) => S::HEAR_ANVIL,
            (_, 1) => S::GO_ANVIL,
            _ => S::FIGHT_ANVIL,
        };
        let (s, k, loud) = match t {
            Told::Chose(k) => (voice(*k, 0), *k, 0.4),
            Told::Go(k) => (voice(*k, 1), *k, 0.4),
            Told::Fight(k) => (voice(*k, 2), *k, 0.45),
            Told::Press => (S::PRESS, Kind::Ore, 0.6),
            Told::Placed => (S::PLACE, Kind::Ore, 0.5),
            Told::No => (S::CANNOT, Kind::Ore, 0.5),
        };
        // (Whoever clicks ten times in a second is answered once, and hears ten clicks.)
        if e.voice > 0.0 && matches!(t, Told::Chose(_) | Told::Go(_) | Told::Fight(_)) {
            say(e, S::PRESS, None, 0.4, 1.0, 0.02);
            continue;
        }
        if !matches!(t, Told::Press | Told::Placed | Told::No) {
            e.voice = 0.3;
            e.answers += 1;
        }
        // (Five of them speak in turn.)
        let who = [1.0, 0.92, 1.1, 0.97, 1.05][e.answers % 5];
        say(e, s, None, loud, if k == Kind::Ore { 1.0 } else { pitch(k).max(0.6) * who }, 0.03);
    }
    if w.director.wave != e.wave {
        e.wave = w.director.wave;
        say(e, S::WAVE, None, 0.8, 1.0, 1.0);
    }
    if r.over > 0.0 && !e.over {
        e.over = true;
        say(e, if r.last.as_ref().and_then(|l| l.won) == Some(false) { S::LOST } else { S::WON }, None, 0.9, 1.0, 1.0);
    }
}
