//! What RIPCORD sounds like.

use crate::{
    battle::{Stage, What},
    city::CITY,
    doings::Catch,
    pages::{self, Pages},
    purse::Found,
    rules::Rare,
    town::{Event, Town},
};
use oz_arcade::{
    game::Noise,
    prelude::*,
    song::{Beat, DORIAN, HARMONIC, LYDIAN, Lead, MINOR, MIXO, PLAIN, Pad, Song},
};
use std::f32::consts::TAU;

macro_rules! sounds {
    ($($name:ident: $seconds:expr, $wet:expr, $tail:expr, $make:expr;)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[repr(usize)]
        #[derive(Clone, Copy)]
        pub enum S { $($name),* }
        pub static SOUNDS: &[Noise] = &[$(Noise { seconds: $seconds, make: $make, wet: $wet, tail: $tail }),*];
    };
}

sounds! {
    STEP: 0.12, 0.1, 0.2, |m| { m.sweep(0.0, |t| 0.5 * (-t * 55.0).exp(), |_| 900.0, 0.8); m.strike(0.0, 0.35, &[(95.0, 0.8, 45.0), (420.0, 0.12, 60.0)]); };
    LEAP: 0.2, 0.1, 0.3, |m| { m.sweep(0.0, |t| 0.4 * (-t * 18.0).exp(), |t| 600.0 + t * 3000.0, 0.7); m.strike(0.0, 0.3, &[(120.0, 0.6, 35.0)]); };
    LAND: 0.2, 0.15, 0.3, |m| { m.strike(0.0, 0.7, &[(70.0, 0.9, 24.0), (150.0, 0.5, 34.0)]); m.sweep(0.0, |t| 0.4 * (-t * 38.0).exp(), |_| 700.0, 0.8); };
    // The cord: a zip that ends in a snap.
    RIP: 0.5, 0.2, 0.4, |m| { for i in 0..22 { let at = 0.012 * i as f32 * (1.0 - i as f32 * 0.012); m.strike(at, 0.35, &[(620.0 + i as f32 * 60.0, 0.5, 120.0), (1900.0 + i as f32 * 90.0, 0.25, 150.0)]); } m.sweep(0.0, |t| 0.5 * (t * 9.0).min(1.0) * (-(t - 0.2).max(0.0) * 18.0).exp(), |t| 900.0 + t * 7000.0, 0.5); };
    PERFECT: 1.1, 0.4, 1.2, |m| { for (i, n) in [0.0, 7.0, 12.0, 16.0].into_iter().enumerate() { m.bell(i as f32 * 0.05, semis(n), 0.22, 4.0); } m.sweep(0.0, |t| 0.4 * (-t * 7.0).exp(), |t| 1500.0 + t * 6000.0, 0.6); };
    GO: 0.7, 0.4, 0.9, |m| { m.bell(0.0, semis(7.0), 0.3, 6.0); m.bell(0.0, semis(12.0), 0.25, 6.0); m.strike(0.0, 0.5, &[(82.0, 0.9, 9.0)]); };
    CLINK: 0.25, 0.2, 0.4, |m| { m.strike(0.0, 0.5, &[(1870.0, 0.5, 26.0), (2960.0, 0.35, 32.0), (4410.0, 0.2, 40.0)]); m.sweep(0.0, |t| 0.3 * (-t * 60.0).exp(), |_| 5000.0, 0.6); };
    SMASH: 0.7, 0.3, 0.7, |m| { m.strike(0.0, 0.9, &[(74.0, 1.0, 11.0), (196.0, 0.6, 15.0), (610.0, 0.45, 13.0), (1130.0, 0.35, 11.0), (2350.0, 0.22, 16.0)]); m.sweep(0.0, |t| 0.8 * (-t * 26.0).exp(), |t| 3200.0 - t * 4000.0, 0.8); };
    BLOCK: 0.35, 0.2, 0.4, |m| { m.strike(0.0, 0.8, &[(170.0, 0.8, 22.0), (430.0, 0.5, 26.0), (905.0, 0.3, 30.0)]); m.sweep(0.0, |t| 0.4 * (-t * 45.0).exp(), |_| 1400.0, 0.8); };
    PARRY: 1.1, 0.5, 1.2, |m| { m.strike(0.0, 0.9, &[(1240.0, 0.7, 5.0), (1862.0, 0.6, 6.0), (3105.0, 0.4, 8.0), (4960.0, 0.25, 11.0)]); m.strike(0.0, 0.6, &[(98.0, 1.0, 12.0)]); m.sweep(0.0, |t| 0.5 * (-t * 30.0).exp(), |_| 6000.0, 0.5); };
    PLATE: 0.6, 0.3, 0.6, |m| for i in 0..5 { m.strike(i as f32 * 0.035, 0.45, &[(1400.0 + i as f32 * 260.0, 0.5, 14.0), (3100.0 + i as f32 * 340.0, 0.25, 20.0)]); };
    JUMP: 0.3, 0.1, 0.3, |m| m.each(0.0, |t, _| (TAU * (220.0 * t + 700.0 * t * t)).sin() * 0.4 * (-t * 11.0).exp());
    SLAM: 1.1, 0.35, 0.9, |m| { m.strike(0.0, 1.2, &[(46.0, 1.0, 6.0), (71.0, 0.8, 8.0), (152.0, 0.6, 12.0), (690.0, 0.3, 14.0)]); m.sweep(0.0, |t| 0.9 * (-t * 14.0).exp(), |t| 1400.0 * (-t * 5.0).exp() + 90.0, 0.8); };
    WALL: 0.4, 0.25, 0.5, |m| { m.strike(0.0, 0.7, &[(260.0, 0.7, 16.0), (545.0, 0.5, 18.0), (1420.0, 0.25, 22.0)]); };
    BUMPER: 0.5, 0.3, 0.5, |m| { m.each(0.0, |t, _| (TAU * (880.0 * t - 500.0 * t * t)).sin() * 0.45 * (-t * 9.0).exp()); m.strike(0.0, 0.6, &[(120.0, 0.9, 16.0)]); };
    DASH: 0.35, 0.15, 0.3, |m| m.sweep(0.0, |t| 0.9 * (t * 30.0).min(1.0) * (-t * 13.0).exp(), |t| 700.0 + t * 6500.0, 0.55);
    DODGE: 0.4, 0.3, 0.6, |m| { m.sweep(0.0, |t| 0.4 * (-t * 11.0).exp(), |t| 4200.0 - t * 6000.0, 0.4); m.bell(0.03, semis(14.0), 0.14, 12.0); };
    NOVA: 1.1, 0.4, 1.0, |m| { m.each(0.0, |t, _| (TAU * (190.0 * t - 70.0 * t * t)).sin() * 0.7 * (-t * 4.0).exp()); m.sweep(0.0, |t| 0.8 * (-t * 6.0).exp(), |t| 3600.0 * (-t * 4.0).exp() + 160.0, 0.6); };
    BOLT: 0.6, 0.35, 0.8, |m| { for i in 0..7 { m.sweep(i as f32 * 0.03, |t| 0.8 * (-t * 60.0).exp(), |_| 2500.0 + (i * 1733 % 4000) as f32, 0.5); } m.strike(0.0, 0.7, &[(58.0, 0.9, 10.0)]); };
    BOOM: 1.2, 0.4, 1.0, |m| { m.strike(0.0, 1.1, &[(42.0, 1.0, 5.0), (63.0, 0.7, 7.0)]); m.sweep(0.0, |t| 1.0 * (-t * 7.0).exp(), |t| 1800.0 * (-t * 6.0).exp() + 80.0, 0.9); };
    BURST: 1.8, 0.45, 1.4, |m| { m.strike(0.0, 1.2, &[(40.0, 1.0, 4.0), (90.0, 0.7, 7.0), (310.0, 0.4, 9.0)]); m.sweep(0.0, |t| 1.0 * (-t * 5.0).exp(), |t| 4200.0 * (-t * 5.0).exp() + 100.0, 0.85); for i in 0..9 { m.strike(0.12 + i as f32 * 0.09, 0.3 - i as f32 * 0.025, &[(1500.0 + (i * 677 % 1900) as f32, 0.5, 16.0), (2700.0 + (i * 911 % 1500) as f32, 0.3, 22.0)]); } };
    OUT: 1.5, 0.4, 1.2, |m| { m.each(0.0, |t, _| (TAU * (620.0 * t - 210.0 * t * t)).sin() * 0.35 * (-t * 2.5).exp()); for i in 0..5 { m.strike(0.35 + i as f32 * 0.16, 0.5 - i as f32 * 0.08, &[(410.0 + i as f32 * 40.0, 0.6, 14.0), (1700.0, 0.3, 20.0)]); } };
    STOPPED: 1.3, 0.3, 0.8, |m| for i in 0..12 { let at = 0.9 * (1.0 - (1.0 - i as f32 / 12.0).powi(2)); m.strike(at, 0.4, &[(330.0 + i as f32 * 14.0, 0.6, 26.0), (940.0, 0.25, 34.0)]); };
    POWER: 1.4, 0.5, 1.4, |m| { m.each(0.0, |t, _| ((TAU * 110.0 * t).sin() + (TAU * 165.0 * t).sin() * 0.8 + (TAU * 330.5 * t).sin() * 0.5).tanh() * 0.6 * (t * 14.0).min(1.0) * (-t * 3.0).exp()); m.sweep(0.0, |t| 0.7 * (-t * 4.0).exp(), |t| 500.0 + t * 6000.0, 0.5); m.bell(0.05, semis(12.0), 0.22, 4.0); };
    TRICK: 0.4, 0.3, 0.5, |m| { m.bell(0.0, semis(4.0), 0.22, 14.0); m.bell(0.06, semis(11.0), 0.2, 12.0); };
    PICKUP: 0.5, 0.3, 0.6, |m| for (i, n) in [0.0, 5.0, 9.0].into_iter().enumerate() { m.bell(i as f32 * 0.05, semis(n + 7.0), 0.2, 11.0); };
    LEECH: 0.5, 0.3, 0.5, |m| m.each(0.0, |t, _| (TAU * (520.0 * t - 380.0 * t * t)).sin() * (TAU * 31.0 * t).sin() * 0.6 * (-t * 6.0).exp());
    BLINK: 0.4, 0.4, 0.6, |m| m.each(0.0, |t, _| (TAU * (300.0 * t + 2400.0 * t * t)).sin() * 0.35 * (-t * 9.0).exp());
    CHEER: 2.2, 0.5, 1.2, |m| for i in 0..34 { let at = (i * 37 % 100) as f32 * 0.011; let hz = 420.0 + (i * 173 % 520) as f32; m.each(at, move |t, _| (TAU * (hz * t + hz * 0.25 * t * t)).sin() * 0.055 * (t * 9.0).min(1.0) * (-t * 2.6).exp()); };
    OOH: 1.4, 0.5, 1.0, |m| for i in 0..18 { let hz = 210.0 + (i * 97 % 160) as f32; m.each((i % 5) as f32 * 0.02, move |t, _| (TAU * (hz * t - hz * 0.12 * t * t)).sin() * 0.06 * (t * 8.0).min(1.0) * (-t * 2.8).exp()); };
    COINS: 0.7, 0.3, 0.7, |m| for i in 0..5 { m.bell(i as f32 * 0.06, 1568.0 + (i % 3) as f32 * 420.0, 0.15, 12.0); };
    TEAR: 0.6, 0.2, 0.4, |m| for i in 0..16 { m.sweep(i as f32 * 0.02, |t| 0.6 * (-t * 70.0).exp(), |_| 3000.0 + (i * 977 % 3500) as f32, 0.6); };
    COMMON: 0.5, 0.3, 0.6, |m| { m.bell(0.0, semis(0.0), 0.22, 9.0); m.bell(0.06, semis(5.0), 0.2, 9.0); };
    RARE: 1.2, 0.5, 1.4, |m| for (i, n) in [0.0, 4.0, 7.0, 11.0, 14.0].into_iter().enumerate() { m.bell(i as f32 * 0.06, semis(n), 0.2, 4.5); };
    MYTHIC: 2.6, 0.6, 2.2, |m| { for (i, n) in [-12.0, 0.0, 7.0, 12.0, 16.0, 19.0, 24.0].into_iter().enumerate() { m.bell(i as f32 * 0.09, semis(n), 0.2, 2.2); } m.strike(0.0, 0.9, &[(55.0, 1.0, 2.4), (110.0, 0.6, 3.2)]); m.sweep(0.0, |t| 0.4 * (t * 2.0).min(1.0) * (-t * 1.8).exp(), |t| 1200.0 + t * 4000.0, 0.4); };
    LEVEL: 1.6, 0.5, 1.4, |m| for (i, n) in [0.0, 0.0, 7.0, 12.0].into_iter().enumerate() { m.bell([0.0, 0.12, 0.24, 0.42][i], semis(n), 0.26, 3.6); };
    WIN: 2.2, 0.5, 1.8, |m| for (i, n) in [0.0, 4.0, 7.0, 12.0, 7.0, 12.0, 16.0].into_iter().enumerate() { m.bell(i as f32 * 0.11, semis(n), 0.24, 3.4); };
    LOSE: 1.4, 0.4, 1.2, |m| for (i, n) in [3.0, 0.0, -4.0, -9.0].into_iter().enumerate() { m.bell(i as f32 * 0.17, semis(n), 0.2, 5.0); };
    // Somebody says a word or two, as robots do.
    HELLO: 0.6, 0.2, 0.4, |m| for i in 0..5 { let hz = [330.0, 440.0, 392.0, 523.0, 349.0][i]; m.each(i as f32 * 0.085, move |t, _| if t < 0.07 { ((TAU * hz * t).sin() * 0.5 + (TAU * hz * 2.02 * t).sin() * 0.25) * (t * 90.0).min(1.0) * (1.0 - t / 0.07) * 0.6 } else { 0.0 }); };
    FLAP: 1.1, 0.25, 0.5, |m| for i in 0..15 { m.sweep(i as f32 * 0.055, |t| 0.5 * (-t * 60.0).exp(), |_| 1100.0 + (i * 371 % 900) as f32, 0.6); };
    // Cups on tables.
    CUP: 0.3, 0.3, 0.4, |m| m.strike(0.0, 0.3, &[(2210.0, 0.5, 30.0), (3480.0, 0.3, 36.0), (5230.0, 0.15, 44.0)]);
    CRACKLE: 0.3, 0.1, 0.2, |m| for i in 0..4 { m.sweep((i * 7 % 5) as f32 * 0.04, |t| 0.5 * (-t * 160.0).exp(), |_| 1800.0 + (i * 933 % 2500) as f32, 0.6); };
    TRAM: 3.4, 0.4, 1.0, |m| { m.sweep(0.0, |t| 0.5 * (t * 1.2).min(1.0) * ((3.4 - t) * 1.2).clamp(0.0, 1.0), |t| 140.0 + 40.0 * (t * 4.0).sin(), 0.8); for i in 0..6 { m.strike(0.3 + i as f32 * 0.42, 0.25, &[(88.0, 0.8, 22.0), (410.0, 0.2, 30.0)]); m.strike(0.38 + i as f32 * 0.42, 0.2, &[(96.0, 0.8, 22.0)]); } m.bell(0.2, 1320.0, 0.08, 6.0); };
    // Blows in a row: higher with each of them.
    COMBO: 0.9, 0.4, 0.8, |m| { for (i, n) in [0.0, 7.0, 12.0].into_iter().enumerate() { m.bell(i as f32 * 0.04, semis(n), 0.22, 6.0); } m.strike(0.0, 0.6, &[(74.0, 1.0, 12.0)]); m.sweep(0.0, |t| 0.4 * (-t * 14.0).exp(), |t| 1800.0 + t * 7000.0, 0.5); };
    STOP: 1.2, 0.6, 1.4, |m| { m.each(0.0, |t, _| (TAU * (900.0 * t - 330.0 * t * t)).sin() * 0.35 * (-t * 3.4).exp()); for i in 0..3 { m.strike(i as f32 * 0.16, 0.5, &[(1800.0, 0.6, 60.0), (3100.0, 0.3, 80.0)]); } };
    HOOK: 0.6, 0.25, 0.5, |m| { for i in 0..12 { m.strike(i as f32 * 0.025, 0.3, &[(740.0 - i as f32 * 28.0, 0.5, 60.0), (2100.0, 0.25, 90.0)]); } m.strike(0.3, 0.7, &[(120.0, 0.9, 16.0), (560.0, 0.4, 20.0)]); };
    TOLL: 2.4, 0.6, 2.0, |m| { m.bell(0.0, 196.0, 0.5, 1.8); m.bell(0.0, 293.7, 0.25, 2.4); m.bell(0.0, 470.0, 0.2, 3.4); m.strike(0.0, 0.6, &[(98.0, 0.8, 4.0), (1240.0, 0.2, 14.0)]); };
    BLOOM: 0.6, 0.4, 0.8, |m| for (i, n) in [0.0, 3.0, 7.0, 10.0].into_iter().enumerate() { m.each(i as f32 * 0.045, move |t, _| (TAU * semis(n) * 0.5 * t).sin() * 0.22 * (t * 60.0).min(1.0) * (-t * 10.0).exp()); };
    SPIT: 0.2, 0.1, 0.2, |m| m.each(0.0, |t, _| (TAU * (700.0 * t - 1500.0 * t * t)).sin() * 0.4 * (-t * 26.0).exp());
    // The street goes wild.
    ROAR: 3.4, 0.5, 1.6, |m| { for i in 0..60 { let at = (i * 37 % 100) as f32 * 0.016; let hz = 330.0 + (i * 173 % 640) as f32; m.each(at, move |t, _| (TAU * (hz * t + hz * 0.2 * t * t)).sin() * 0.04 * (t * 7.0).min(1.0) * (-t * 1.7).exp()); } m.sweep(0.0, |t| 0.35 * (t * 5.0).min(1.0) * (-t * 1.2).exp(), |t| 900.0 + 300.0 * (t * 9.0).sin(), 0.8); };
    // Confetti: small pops.
    POPS: 1.2, 0.3, 0.6, |m| for i in 0..9 { m.strike(i as f32 * 0.09 + (i * 7 % 5) as f32 * 0.02, 0.5, &[(300.0 + (i * 91 % 400) as f32, 0.7, 40.0)]); m.sweep(i as f32 * 0.09, |t| 0.3 * (-t * 60.0).exp(), |_| 3500.0, 0.6); };
    REEL: 0.35, 0.2, 0.3, |m| for i in 0..9 { m.strike(i as f32 * 0.03, 0.25, &[(1500.0 + (i % 2) as f32 * 300.0, 0.6, 90.0)]); };
    SPLASH: 0.9, 0.3, 0.7, |m| { m.sweep(0.0, |t| 0.8 * (t * 40.0).min(1.0) * (-t * 7.0).exp(), |t| 700.0 + 2200.0 * (-t * 9.0).exp(), 0.7); for i in 0..6 { let hz = 500.0 + (i * 211 % 700) as f32; m.each(0.1 + i as f32 * 0.07, move |t, _| (TAU * (hz * t + hz * 3.0 * t * t)).sin() * 0.12 * (-t * 22.0).exp()); } };
    ASK: 0.8, 0.4, 0.8, |m| for i in 0..3 { m.bell(i as f32 * 0.13, semis(if i == 2 { 12.0 } else { 7.0 }), 0.22, 9.0); };
    MOVE: 0.06, 0.1, 0.1, |m| m.bell(0.0, 1174.0, 0.14, 60.0);
    ACCEPT: 0.3, 0.2, 0.5, |m| { m.bell(0.0, semis(2.0), 0.2, 16.0); m.bell(0.05, semis(9.0), 0.2, 14.0); };
    BACK: 0.2, 0.2, 0.4, |m| m.bell(0.0, semis(-3.0), 0.2, 20.0);
    DENY: 0.2, 0.2, 0.3, |m| m.strike(0.0, 0.4, &[(155.0, 0.7, 20.0), (164.0, 0.7, 20.0)]);
}

pub static HUMS: &[Noise] = &[
    // The town in the evening.
    Noise { seconds: 6.0, make: |m| { m.sweep(0.0, |t| 0.4 + 0.12 * (t * TAU / 6.0).sin(), |t| 210.0 + 60.0 * (t * TAU / 3.0).sin(), 0.8); m.each(0.0, |t, _| (TAU * 60.0 * t).sin() * 0.05 + (TAU * 120.0 * t).sin() * 0.03); }, wet: 0.0, tail: 0.0 },
    // A top at full spin.
    Noise { seconds: 2.0, make: |m| { m.each(0.0, |t, _| ((TAU * 180.0 * t).sin() * 0.5 + (TAU * 361.0 * t).sin() * 0.3 + (TAU * 722.0 * t).sin() * 0.12) * (0.7 + 0.3 * (TAU * 13.0 * t).sin()) * 0.5); m.sweep(0.0, |_| 0.18, |_| 2400.0, 0.7); }, wet: 0.0, tail: 0.0 },
    // People around a dish.
    Noise { seconds: 5.0, make: |m| for i in 0..7 { let hz = 160.0 + i as f32 * 41.0; let beat = 1.0 + (i % 3) as f32; m.each(0.0, move |t, _| (TAU * hz.round() * t).sin() * 0.05 * (0.5 + 0.5 * (TAU * beat / 5.0 * t + i as f32).sin()).powi(3)); }, wet: 0.0, tail: 0.0 },
];

pub static SONGS: &[Song] = &[
    Song {
        name: "WHIRL CITY", bpm: 104.0, key: 45, scale: DORIAN, chords: [1, 4, 7, 3, 1, 4, 5, 5],
        tune: ["5---7-a-", "c---b-a-", "7---5-4-", "5-------", "5---7-a-", "d---c-a-", "b---g---", "e-------"],
        lead: Lead::Flute, arp: [0, 2, 4, 5, 4, 2, 4, 2], arp_voice: Lead::Pluck, beat: Beat::Funk, grit: 0.35, seed: 71, pad: Pad::Warm, swing: 0.3, ..PLAIN
    },
    Song {
        name: "LAMPS ON", bpm: 92.0, key: 48, scale: LYDIAN, chords: [1, 2, 6, 5, 1, 2, 4, 5],
        tune: ["5---a---", "b---a-5-", "6---c---", "b-------", "5---a---", "d---c-b-", "a---6---", "5-------"],
        lead: Lead::Marimba, arp: [0, 4, 2, 5, 4, 2, 1, 2], arp_voice: Lead::Bell, beat: Beat::Half, grit: 0.2, seed: 72, pad: Pad::Glass, swing: 0.2, ..PLAIN
    },
    Song {
        name: "LET IT RIP", bpm: 148.0, key: 40, scale: MINOR, chords: [1, 1, 6, 7, 1, 1, 4, 5],
        tune: ["a.a.c.e.", "d-c-a---", "f.f.e.c.", "d-b-g---", "a.a.c.e.", "g-e-c---", "d-f-a-f-", "e---b---"],
        lead: Lead::Square, arp: [0, 0, 2, 0, 4, 0, 2, 4], arp_voice: Lead::Saw, beat: Beat::Break, grit: 0.7, pump: true, seed: 73, pad: Pad::Organ,
        other: Some(([6, 7, 1, 1], ["c-c-f-a-", "d-d-g-b-", "e---c---", "a-------"])), ..PLAIN
    },
    Song {
        name: "BADGE ON THE LINE", bpm: 160.0, key: 38, scale: HARMONIC, chords: [1, 4, 5, 1, 6, 4, 5, 5],
        tune: ["a-e-a-c-", "d---f-d-", "e-g-b-g-", "a---e---", "c-f-a-f-", "d-f-d-a-", "b-e-g-b-", "e-------"],
        lead: Lead::Brass, arp: [0, 2, 4, 2, 5, 4, 2, 4], arp_voice: Lead::Saw, beat: Beat::Factory, grit: 0.85, pump: true, seed: 74, pad: Pad::Choir,
        other: Some(([4, 5, 1, 5], ["f-a-f-d-", "g-b-g-e-", "c---a---", "b---e---"])), ..PLAIN
    },
    Song {
        name: "THE BIG ONE", bpm: 126.0, key: 36, scale: MIXO, chords: [1, 1, 7, 7, 4, 4, 1, 5],
        tune: ["a---a-c-", "e---d-c-", "b---b-d-", "f---e-d-", "d---f-a-", "c-a-f---", "e---c-a-", "b-------"],
        lead: Lead::Saw, arp: [0, 0, 4, 0, 5, 0, 4, 2], arp_voice: Lead::Chip, beat: Beat::Wave, grit: 0.95, pump: true, seed: 75, pad: Pad::Choir, ..PLAIN
    },
    Song {
        name: "UNDER IT ALL", bpm: 84.0, key: 43, scale: LYDIAN, chords: [1, 5, 2, 6, 1, 4, 2, 5],
        tune: ["e-------", "b---a---", "f---a-c-", "a-------", "e---g---", "c---b-a-", "f---e-d-", "b-------"],
        lead: Lead::Bell, arp: [0, 4, 2, 7, 4, 2, 5, 2], arp_voice: Lead::Marimba, beat: Beat::Half, grit: 0.15, seed: 76, pad: Pad::Glass, swing: 0.1, ..PLAIN
    },
];

#[derive(Default)]
pub struct Ears {
    step: i32,
    asks: usize,
    pack: Option<(usize, bool)>,
    won: Option<bool>,
    level: u8,
}

pub fn play(r: Res<Town>, p: Res<Pages>, room: Res<Room>, shell: Res<Shell>, scene: Res<crate::scene::Scene>, mut speaker: ResMut<Speaker>, mut ears: Local<Ears>) {
    let one = |s: S| s as usize;
    speaker.carry = 9.0;
    // (Below it is the same air, only far lower.)
    speaker.hum(0, 0.35, if crate::below::is(Vec2::new(r.me.at.x, r.me.at.z)) { 0.55 } else { 1.0 });
    let mut spin = 0.0f32;
    let mut pitch = 1.0;
    let mut crowd = 0.0f32;
    // ---- Packs, heard on their page ------------------------------------------------------------------
    if shell.page() == Some(Page::Game(pages::REVEAL)) {
        let torn = p.age > 1.0;
        let now = Some((p.shown, torn));
        if ears.pack != now {
            ears.pack = now;
            if !torn {
                speaker.play_as(one(S::TEAR), 0.6, 0.9);
            } else if let Some(id) = p.on_show() {
                let s = match id.part().rare { Rare::Common | Rare::Uncommon => S::COMMON, Rare::Rare | Rare::Epic => S::RARE, _ => S::MYTHIC };
                speaker.play_as(one(s), 0.85, 1.0);
            }
        }
    } else {
        ears.pack = None;
    }
    if !room.playing() {
        speaker.song = 0;
        speaker.drive = 0.45;
        speaker.hum(1, if scene.demo.is_some() { 0.05 } else { 0.0 }, 1.0);
        speaker.hum(2, 0.12, 1.0);
        *ears = Ears::default();
        return;
    }
    let mine = r.mine(room.me);
    let hears = mine.map(|m| m.0).or_else(|| r.watch.and_then(|s| r.at(s)));
    for (n, fx) in &r.fx {
        let Some((_, b)) = r.all.battles.get(*n) else { continue };
        let c = CITY.dishes[b.site as usize];
        let at = Vec3::new(c.x + fx.at.x, 0.8, c.y + fx.at.y);
        let near = if hears == Some(*n) { 1.0 } else { 0.55 };
        let mut play = |s: S, v: f32, pitch: f32| speaker.at(one(s), at, v * near, pitch);
        // (No two blows sound the same.)
        let odd = 0.94 + (fx.at.x * 91.7 + fx.at.y * 57.3).fract().abs() * 0.12;
        match fx.what {
            What::Rip => play(S::RIP, 0.9, odd),
            What::Perfect => { play(S::RIP, 0.9, 1.1); play(S::PERFECT, 0.8, 1.0) }
            What::Go => play(S::GO, 0.8, 1.0),
            What::Touch => play(S::CLINK, 0.45 + fx.k * 0.2, odd),
            What::Smash => play(S::SMASH, (0.7 + fx.k * 0.25).min(1.2), odd / (0.9 + fx.k * 0.1)),
            What::Block => play(S::BLOCK, 0.8, odd),
            What::Parry => { play(S::PARRY, 1.0, odd); play(S::OOH, 0.5, 1.2) }
            What::Plate => play(S::PLATE, 0.7, odd),
            What::Jump => play(S::JUMP, 0.5, odd),
            What::Land => play(S::LAND, 0.4 * fx.k, odd),
            What::Slam => play(S::SLAM, 1.1, odd),
            What::Wall => play(S::WALL, (fx.k * 0.6).min(0.8), odd),
            What::Bumper => play(S::BUMPER, 0.8, odd),
            What::Dash => play(S::DASH, 0.6, odd),
            What::Dodge => play(S::DODGE, 0.7, 1.0),
            What::Nova | What::Wave => play(S::NOVA, 0.8, odd),
            What::Bolt => play(S::BOLT, 0.8, odd),
            What::Boom => play(S::BOOM, 0.9, odd),
            What::Burst => { play(S::BURST, 1.2, 1.0); play(S::CHEER, 0.8, 1.0) }
            What::Rise => play(S::MYTHIC, 0.6, 1.3),
            What::Out => { play(S::OUT, 1.0, 1.0); play(S::CHEER, 0.8, 0.95) }
            What::Stopped => { play(S::STOPPED, 0.9, 1.0); play(S::OOH, 0.7, 0.9) }
            What::Power => play(S::POWER, 1.0, odd),
            What::Trick => play(S::TRICK, 0.8, 1.0),
            What::Pickup => play(S::PICKUP, 0.7, odd),
            What::Leech => play(S::LEECH, 0.5, odd),
            What::Blink => play(S::BLINK, 0.6, odd),
            What::Stop => play(S::STOP, 0.8, odd),
            What::Hook => play(S::HOOK, 0.8, odd),
            What::Toll => play(S::TOLL, 0.8, odd),
            What::Bloom => play(S::BLOOM, 0.6, odd),
            What::Pulse => play(S::NOVA, 0.6, 0.7),
            What::Combo => {
                play(S::COMBO, 0.45 + fx.k.min(5.0) * 0.08, 2f32.powf((fx.k.min(8.0) - 2.0) * 2.0 / 12.0));
                if fx.k >= 3.0 { play(S::CHEER, 0.4 + fx.k.min(6.0) * 0.08, 1.05) }
            }
            // (Only the end of it all is worth a roar.)
            What::Won => if matches!(b.stage, Stage::Over(_)) { play(S::ROAR, 0.9, 1.0); play(S::POPS, 0.6, 1.0) },
        }
    }
    let deep = crate::below::is(Vec2::new(r.me.at.x, r.me.at.z));
    speaker.song = if deep { 5 } else { 1 };
    speaker.drive = 0.35 + (r.me.vel.length() / 9.0).min(1.0) * 0.4;
    if let Some(n) = hears {
        let b = &r.all.battles[n].1;
        let i = mine.map_or(0, |m| m.1);
        let t = &b.tops[i];
        let share = t.share(b.kit(i));
        if b.stage == Stage::Fight && t.up() {
            spin = 0.10 + share * 0.16;
            pitch = 0.6 + share * 0.7 + t.vel.length() * 0.03;
        }
        crowd = 0.45;
        speaker.song = match b.kind {
            crate::battle::Kind::Giant(_) | crate::battle::Kind::Deep(crate::doings::FIRST_FLOOR) => 4,
            crate::battle::Kind::Deep(n) if crate::battle::boss(n) => 3,
            crate::battle::Kind::Cup(_, n) if n + 1 >= crate::doings::ROUNDS => 3,
            crate::battle::Kind::Trainer(f) if crate::folk::champion(f) => 3,
            _ => 2,
        };
        speaker.drive = match b.stage {
            Stage::Rip => 0.25,
            Stage::Fight => if share < 0.35 || b.tops.iter().any(|t| t.lock > 70.0) { 1.0 } else { 0.7 },
            _ => 0.4,
        };
    } else if r.all.battles.iter().any(|b| CITY.dishes[b.1.site as usize].distance(Vec2::new(r.me.at.x, r.me.at.z)) < crate::town::NEAR) {
        crowd = 0.3;
    }
    speaker.hum(1, spin, pitch);
    speaker.hum(2, crowd, 1.0);
    // ---- Feet and news ----------------------------------------------------------------------------------
    let step = (r.me.stride / std::f32::consts::PI) as i32;
    if step != ears.step && r.me.at.y <= 0.0 && mine.is_none() {
        speaker.play_as(one(S::STEP), 0.3, if step % 2 == 0 { 1.0 } else { 1.08 });
    }
    ears.step = step;
    if r.me.leapt {
        speaker.play_as(one(S::LEAP), 0.5, 1.0);
    }
    if r.me.landed {
        speaker.play_as(one(S::LAND), 0.5, 1.0);
    }
    if r.asks.len() > ears.asks {
        speaker.play_as(one(S::ASK), 0.8, 1.0);
    }
    ears.asks = r.asks.len();
    for (what, at) in &scene.life.sounds {
        use crate::life::Noise;
        let (s, volume) = match what { Noise::Flap => (S::FLAP, 0.6), Noise::Cup => (S::CUP, 0.35), Noise::Crackle => (S::CRACKLE, 0.5), Noise::Tram => (S::TRAM, 1.0), Noise::Talk => (S::HELLO, 0.22) };
        speaker.at(one(s), *at, volume, 0.85 + (at.x * 3.7 + at.z * 1.9).fract().abs() * 0.4);
    }
    for e in &r.events {
        match e {
            Event::Hello => speaker.play_as(one(S::HELLO), 0.6, 0.9 + (r.t * 7.0).fract() * 0.35),
            Event::Found(Found::Coins(_)) | Event::Watched(_) => speaker.play_as(one(S::COINS), 0.7, 1.0),
            Event::Found(_) | Event::Gave(..) => speaker.play_as(one(S::RARE), 0.7, 1.0),
            Event::Busy | Event::No(_) | Event::Quit(_) => speaker.play_as(one(S::DENY), 0.6, 1.0),
            Event::Court(_) => speaker.play_as(one(S::MYTHIC), 0.45, 1.3),
            Event::Paid(_) => { speaker.play_as(one(S::COINS), 0.8, 1.0); speaker.play_as(one(S::WIN), 0.6, 1.0) }
            Event::Rank(_) => speaker.play_as(one(S::LEVEL), 0.8, 0.9),
            Event::Begins | Event::Won(_) => {}
            // (Each spring of a row is a step higher.)
            Event::Spring(n, pack) => {
                speaker.play_as(one(S::SPIT), 0.5, 1.4);
                speaker.play_as(one(S::PICKUP), 0.8, 2f32.powf((n % 8) as f32 / 12.0));
                if pack.is_some() { speaker.play_as(one(S::RARE), 0.8, 1.0) }
            }
            Event::Parcel => speaker.play_as(one(S::GO), 0.6, 1.1),
            Event::Brought(_) => { speaker.play_as(one(S::COINS), 0.8, 1.1); speaker.play_as(one(S::CHEER), 0.35, 1.2) }
            Event::Cold | Event::Slipped => speaker.play_as(one(S::LOSE), 0.4, 1.2),
            Event::Cast => { speaker.play_as(one(S::REEL), 0.5, 1.3); speaker.play_as(one(S::SPLASH), 0.7, 1.0) }
            Event::Bites => speaker.play_as(one(S::ASK), 0.8, 1.3),
            Event::Pull(true) => { speaker.play_as(one(S::REEL), 0.8, 1.0); speaker.play_as(one(S::CLINK), 0.6, 1.2) }
            Event::Pull(false) => speaker.play_as(one(S::DENY), 0.6, 0.9),
            Event::Landed(what) => {
                speaker.play_as(one(S::SPLASH), 0.9, 1.1);
                speaker.play_as(one(match what { Catch::Junk(..) | Catch::Scrap(_) => S::COINS, Catch::Part(..) => S::RARE, Catch::Pack(_) => S::MYTHIC }), 0.7, 1.0);
            }
            Event::Shut => speaker.play_as(one(S::DENY), 0.6, 0.7),
            Event::Lift => { speaker.play_as(one(S::REEL), 0.9, 0.5); speaker.play_as(one(S::TOLL), 0.5, 0.7) }
            Event::Duet(_) => { speaker.play_as(one(S::MYTHIC), 0.6, 1.2); speaker.play_as(one(S::TOLL), 0.5, 1.5) }
            Event::Promised => speaker.play_as(one(S::ACCEPT), 0.8, 1.2),
            Event::Thanked(_) => { speaker.play_as(one(S::COINS), 0.8, 1.0); speaker.play_as(one(S::WIN), 0.6, 1.1) }
            Event::Marked(_) => { speaker.play_as(one(S::ASK), 0.8, 1.6); speaker.play_as(one(S::CLINK), 0.35, 1.8) }
            Event::Struck => { speaker.play_as(one(S::CLINK), 0.9, 0.7); speaker.play_as(one(S::PARRY), 0.5, 0.8) }
        }
    }
    let won = r.last.as_ref().map(|l| (l.won, l.reward.levels));
    if let Some((w, levels)) = won && (ears.won != Some(w) || ears.level != levels) && shell.page() == Some(Page::Game(pages::RESULT)) {
        (ears.won, ears.level) = (Some(w), levels);
        speaker.play_as(one(if w { S::WIN } else { S::LOSE }), 0.8, 1.0);
        if levels > 0 {
            speaker.play_as(one(S::LEVEL), 0.7, 1.0);
        }
    }
    if mine.is_some() {
        ears.won = None;
    }
}
