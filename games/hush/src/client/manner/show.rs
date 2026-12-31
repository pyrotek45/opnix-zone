//! Guardians making something of themselves: how they wait to be found, how they get up, how
//! they change, how pleased they are, and how they go.

use crate::data::lords::{self, Entrance, Feat, Posture};
use crate::sim::{feat::beats, foe::{Act, Foe}};
use bevy::prelude::*;
use oz_core::{body::Body, noise::smooth};
use oz_engine::skeleton::{ARM, CHEST, HEAD, HEM, HIPS, JAW, LEG, NECK, Pose, TAIL, TAIL2, WAIST};
use std::f32::consts::PI;

/// Metres one that floats is off the floor.
const OFF_THE_FLOOR: f32 = 0.55;
/// How far one that is changing is lifted, and one that brings the light down.
const LIFTED: f32 = 0.7;

fn upright(body: Body) -> bool {
    matches!(body, Body::Man | Body::Robe | Body::Hole | Body::Child)
}

/// Fills `p` with one attitude. What has no knees to go down on does what it can.
pub(super) fn posture(p: &mut Pose, body: Body, which: Posture, now: f32) {
    let (slow, breath) = ((now * 0.8).sin(), (now * 1.5).sin());
    if !upright(body) {
        return creature(p, body, which, now);
    }
    p.plant = true;
    match which {
        Posture::Kneel => {
            p.leg(0, 1.45, 1.55, -0.10);
            p.leg(1, -0.10, 1.75, 0.12);
            p.set(HIPS, 0.0, 0.0, 0.0);
            p.set(WAIST, -0.34 + breath * 0.015, 0.0, 0.0);
            p.set(CHEST, -0.42 + breath * 0.03, 0.10, 0.0);
            p.set(NECK, -0.40, 0.0, 0.06);
            p.set(HEAD, -0.34, 0.0, 0.05);
            p.arm(0, 0.95, 0.0, -0.10, 0.75, 0.4);
            p.arm(1, 0.80, 0.0, 0.18, 0.35, 0.0);
        }
        Posture::Float => {
            p.plant = false;
            p.shift.y = OFF_THE_FLOOR + slow * 0.07;
            p.leg(0, 0.10, 0.35 + slow * 0.05, -0.02);
            p.leg(1, 0.24, 0.60 - slow * 0.05, 0.02);
            p.set(WAIST, 0.10, 0.0, slow * 0.03);
            p.set(CHEST, 0.24 + breath * 0.02, 0.0, 0.0);
            p.set(HEAD, 0.20, 0.0, slow * 0.10);
            p.arm(0, 0.30, 0.0, -1.05 - slow * 0.08, 0.35, -0.35);
            p.arm(1, 0.30, 0.0, 1.05 + slow * 0.08, 0.35, -0.35);
        }
        Posture::Turned => {
            p.set(CHEST, -0.10 + breath * 0.03, 0.0, 0.0);
            p.set(WAIST, -0.05, 0.0, slow * 0.02);
            // It hears you, over one shoulder.
            let over = smooth((now * 0.21).sin() * 3.0 - 1.4);
            p.set(NECK, -0.06, over * 0.50, 0.0);
            p.set(HEAD, -0.10, over * 0.75, over * 0.12);
            p.arm(0, 0.08, 0.0, -0.10, 0.25, 0.1);
            p.arm(1, 0.12, 0.0, 0.12, 0.30, 0.1);
        }
        Posture::Unfold => {
            p.leg(0, 1.60, 2.35, -0.20);
            p.leg(1, 1.55, 2.30, 0.24);
            p.set(WAIST, -0.62 + breath * 0.02, 0.10, 0.0);
            p.set(CHEST, -0.80 + breath * 0.04, -0.12, 0.0);
            p.set(NECK, -0.55, 0.0, 0.30);
            p.set(HEAD, -0.40, 0.3, 0.35);
            p.arm(0, 1.35, -0.45, -0.12, 1.75, 0.5);
            p.arm(1, 1.25, 0.45, 0.12, 1.85, 0.5);
        }
        Posture::Rear | Posture::Kindle => {
            // The chest is a door, and it is open.
            let tremble = (now * 23.0).sin() * 0.018;
            p.leg(0, 0.32, 0.30, -0.16);
            p.leg(1, -0.18, 0.22, 0.18);
            p.set(WAIST, 0.20 + tremble, 0.0, 0.0);
            p.set(CHEST, 0.44 + breath * 0.04, 0.0, tremble);
            p.set(NECK, 0.22, 0.0, 0.0);
            p.set(HEAD, 0.34, 0.0, tremble * 2.0);
            p.arm(0, 0.70, 0.0, -1.35 + tremble, 0.55, -0.5);
            p.arm(1, 0.70, 0.0, 1.35 + tremble, 0.55, -0.5);
        }
        Posture::Bow => {
            p.leg(0, 0.55, 0.40, -0.05);
            p.leg(1, -0.30, 0.55, 0.12);
            p.set(WAIST, -0.62, 0.0, 0.0);
            p.set(CHEST, -0.46, 0.18, 0.0);
            p.set(NECK, 0.30, 0.0, 0.0);
            p.set(HEAD, 0.42, 0.0, 0.18);
            p.arm(0, 0.45, 0.0, -1.55, 0.15, -0.2);
            p.arm(1, 0.85, 0.75, -0.05, 1.55, 0.2);
        }
        Posture::Mirror => {
            // As you stand: a weapon up, and the weight off the front foot.
            p.leg(0, 0.34, 0.40, -0.06);
            p.leg(1, -0.22, 0.30, 0.12);
            p.set(HIPS, 0.0, -0.25, 0.0);
            p.set(CHEST, -0.06 + breath * 0.02, 0.0, 0.0);
            p.arm(1, 1.35, -0.10, 0.12, 0.45, -0.25);
            p.arm(0, 0.55, 0.0, -0.10, 1.15, 0.0);
            p.set(HEAD, -0.04, 0.0, 0.10);
        }
    }
}

/// The same, for what goes on four legs, or eight, or none.
fn creature(p: &mut Pose, body: Body, which: Posture, now: f32) {
    let breath = (now * 1.4).sin();
    let small = matches!(which, Posture::Kneel | Posture::Unfold | Posture::Turned | Posture::Bow);
    match body {
        Body::Beast | Body::Stag if small => {
            // Lying as deer lie; or grazing, with its back to you.
            p.plant = true;
            if which == Posture::Turned {
                p.set(NECK, -0.75 + breath * 0.04, 0.12, 0.0);
                p.set(HEAD, -0.30, 0.0, 0.0);
                return;
            }
            for a in ARM {
                p.set(a, 1.1, 0.0, 0.0);
                p.set(a + 1, -1.9, 0.0, 0.0);
            }
            for l in LEG {
                p.set(l, 0.9, 0.0, 0.0);
                p.set(l + 1, 0.3, 0.0, 0.0);
                p.set(l + 2, -1.2, 0.0, 0.0);
            }
            p.set(NECK, -0.35, 0.0, 0.0);
        }
        Body::Beast | Body::Stag => {
            p.set(HIPS, 0.95 + breath * 0.03, 0.0, 0.0);
            p.set(WAIST, 0.22, 0.0, 0.0);
            p.set(CHEST, 0.20, 0.0, 0.0);
            p.set(NECK, -0.45, 0.0, (now * 1.1).sin() * 0.12);
            p.set(HEAD, -0.15, 0.0, 0.0);
            p.set(JAW, -0.75, 0.0, 0.0);
            for (a, m) in [(ARM[0], 1.0), (ARM[1], -1.0)] {
                p.set(a, 0.60 + m * (now * 3.0).sin() * 0.30, 0.0, 0.0);
                p.set(a + 1, -1.20, 0.0, 0.0);
            }
            for l in LEG {
                p.set(l, -0.75, 0.0, 0.0);
                p.set(l + 1, 0.30, 0.0, 0.0);
                p.set(l + 2, -0.45, 0.0, 0.0);
            }
        }
        Body::Crab => {
            let up = if small { -0.32 } else { 0.30 };
            p.shift.y = up + breath * 0.02;
            for (i, m) in [(0, -1.0f32), (1, 1.0)] {
                if small {
                    p.set(ARM[i], -0.35, 0.75 * m, 0.0);
                    continue;
                }
                let snap = (now * 6.0 + m).sin().max(0.0);
                p.set(ARM[i], 1.05, -0.60 * m, 0.0);
                p.set(ARM[i] + 1, 0.60, 0.0, 0.0);
                p.set(ARM[i] + 2, 0.65 * snap, 0.0, 0.0);
            }
            p.set(HIPS, if small { 0.0 } else { 0.36 }, 0.0, 0.0);
            p.set(CHEST, if small { -0.25 } else { 0.35 }, 0.0, 0.0);
        }
        Body::Moth | Body::Wisp => {
            let k = if small { -0.4 } else { 0.7 };
            p.shift.y = k * 0.5 + breath * 0.05;
            p.set(HIPS, 0.55 * k, 0.0, 0.0);
            p.set(CHEST, 0.35 * k, 0.0, 0.0);
            p.set(TAIL, 0.6 * k, 0.0, breath * 0.2);
            p.set(TAIL2, 0.5 * k, 0.0, breath * 0.3);
            for (a, m) in [(ARM[0], -1.0f32), (ARM[1], 1.0)] {
                p.set(a, 0.0, 0.0, m * if small { -0.9 } else { 0.55 + (now * 9.0).sin() * 0.12 });
            }
        }
        _ => {}
    }
}

/// Head back, everything open.
fn roar(p: &mut Pose, body: Body, now: f32) {
    let shake = (now * 57.0).sin() * 0.035;
    if upright(body) {
        p.plant = true;
        p.leg(0, 0.62, 0.70, -0.16);
        p.leg(1, -0.42, 0.40, 0.18);
        p.set(HIPS, 0.0, 0.0, 0.0);
        p.set(WAIST, -0.30, shake, 0.0);
        p.set(CHEST, -0.12, shake, shake);
        p.arm(0, 0.25, 0.0, -1.05, 0.80, 0.55);
        p.arm(1, 0.25, 0.0, 1.05, 0.80, 0.55);
    } else {
        creature(p, body, Posture::Rear, now);
    }
    p.set(NECK, 0.38, shake * 2.0, 0.0);
    p.set(HEAD, 0.30, -shake * 2.0, shake * 2.0);
    p.set(JAW, -0.95 + shake, 0.0, 0.0);
}

/// As it was before you came in.
pub fn waits(p: &mut Pose, foe: &Foe, now: f32) {
    let Some(e) = lords::entrance(foe.kind) else { return };
    let mut q = Pose { fast: 6.0, firm: 0.9, ..p.clone() };
    posture(&mut q, foe.kind.facts().body, e.waits, now);
    *p = q;
}

/// Somewhere in the middle of showing you.
pub fn shows(p: &mut Pose, foe: &Foe, act: Act, t: f32, long: f32, now: f32) {
    let body = foe.kind.facts().body;
    let entrance = lords::entrance(foe.kind);
    match (act, entrance) {
        (Act::Entrance, Some(e)) => enters(p, body, e, t, long, now),
        (Act::Turn, _) => {
            // It goes in on itself; and what comes back out is worse.
            // Slowly, and off the floor, with everything in it wanting out.
            let (into, out) = (smooth(t / 0.6), smooth((t - lords::TURN_BREAKS) / 0.14));
            let up = smooth((t - 0.25) / (lords::TURN_BREAKS - 0.4)) * (1.0 - smooth((t - lords::TURN_BREAKS - 0.25) / 0.22));
            let mut small = p.clone();
            posture(&mut small, body, Posture::Unfold, now);
            small.shift.y = small.shift.y.min(0.0);
            p.blend(&small, into * 0.85 * (1.0 - out));
            let rattle = (now * 71.0).sin() * 0.05 * into * (1.0 - out);
            p.add(CHEST, 0.0, rattle, rattle);
            p.add(HEAD, 0.0, rattle * 2.0, -rattle * 2.0);
            let mut q = p.clone();
            roar(&mut q, body, now);
            p.blend(&q, out * (1.0 - smooth((t - long + 0.35) / 0.35)));
            (p.fast, p.firm) = if out > 0.0 { (26.0, 0.55) } else { (12.0, 0.8) };
            p.shift.y += LIFTED * up;
            p.plant = upright(body) && up < 0.03;
        }
        _ => {
            let k = smooth(t / 0.22) * (1.0 - smooth((t - long + 0.28) / 0.28));
            let mut q = p.clone();
            if entrance.is_some() && !foe.great {
                gloats(&mut q, body, foe.id as usize + foe.next, t, now);
            } else {
                roar(&mut q, body, now);
            }
            p.blend(&q, k);
            (p.fast, p.firm) = (14.0, 0.7);
            p.plant = q.plant;
        }
    }
}

fn enters(p: &mut Pose, body: Body, e: &Entrance, t: f32, long: f32, now: f32) {
    let shout = long - lords::SHOUT;
    let k = t / shout.max(0.1);
    let (still, up) = (1.0 - smooth((k - 0.10) / 0.40), smooth((k - 0.40) / 0.30));
    // Its legs are its own while it walks.
    let mut q = p.clone();
    posture(&mut q, body, e.waits, now);
    let mut shown = p.clone();
    posture(&mut shown, body, e.shows, now);
    let walking = e.walks > 0.0 && upright(body);
    p.blend(&shown, up * if walking { 0.80 } else { 1.0 });
    p.blend(&q, still);
    if walking && still < 0.2 {
        p.plant = e.shows != Posture::Float;
    }
    if e.shows == Posture::Unfold && upright(body) {
        // Taller than there is any need for.
        let k = up * (1.0 - still);
        p.shift.y += 0.10 * k;
        p.set(WAIST, 0.16 * k, 0.0, 0.0);
        p.set(CHEST, 0.26 * k, 0.0, 0.0);
        p.set(NECK, 0.20 * k, 0.0, 0.0);
        for i in 0..2 {
            let m = if i == 0 { -1.0 } else { 1.0 };
            p.leg(i, 0.06, 0.04, m * 0.06);
            p.arm(i, 0.20 + k * 0.5, 0.0, m * (0.25 + k * 0.45), 0.15 + (now * 1.7 + m).sin() * 0.08, -0.6);
        }
    }
    // Then drawn in, for the length of a breath; and out.
    let breath = smooth((t - shout + 0.45) / 0.35) * (1.0 - smooth((t - shout) / 0.10));
    p.add(CHEST, 0.24 * breath, 0.0, 0.0);
    p.add(HEAD, -0.22 * breath, 0.0, 0.0);
    let loud = smooth((t - shout) / 0.10) * (1.0 - smooth((t - long + 0.30) / 0.30));
    let mut q = p.clone();
    roar(&mut q, body, now);
    p.blend(&q, loud);
    (p.fast, p.firm) = if loud > 0.0 { (30.0, 0.6) } else { (7.0, 0.85) };
}

/// Arms up over its head, or whatever it has for arms.
fn calls_down(p: &mut Pose, body: Body, now: f32) {
    let tremble = (now * 29.0).sin() * 0.03;
    if upright(body) {
        p.plant = false;
        p.leg(0, 0.18, 0.55, -0.04);
        p.leg(1, -0.10, 0.80, 0.06);
        p.set(WAIST, 0.22, 0.0, 0.0);
        p.set(CHEST, 0.42, tremble, 0.0);
        p.arm(0, 2.55, 0.0, -0.50 + tremble, 0.35, -0.6);
        p.arm(1, 2.55, 0.0, 0.50 + tremble, 0.35, -0.6);
        p.set(HEM, 0.25, 0.0, 0.0);
    } else {
        creature(p, body, Posture::Rear, now);
    }
    p.set(NECK, 0.35, 0.0, tremble);
    p.set(HEAD, 0.45, 0.0, tremble);
    p.set(JAW, -0.8 + tremble, 0.0, 0.0);
}

/// Both hands in the floor, and all of it behind them.
fn strikes_floor(p: &mut Pose, body: Body) {
    p.plant = true;
    if upright(body) {
        p.leg(0, 1.25, 1.35, -0.20);
        p.leg(1, -0.35, 1.25, 0.22);
        p.set(WAIST, -0.62, 0.0, 0.0);
        p.set(CHEST, -0.58, 0.0, 0.0);
        p.arm(0, 0.75, 0.0, -0.18, 0.10, 0.5);
        p.arm(1, 0.75, 0.0, 0.18, 0.10, 0.5);
    } else {
        p.set(HIPS, -0.22, 0.0, 0.0);
        p.set(CHEST, -0.30, 0.0, 0.0);
        p.shift.y -= 0.12;
    }
    p.set(NECK, 0.45, 0.0, 0.0);
    p.set(HEAD, 0.35, 0.0, 0.0);
    p.set(JAW, -0.7, 0.0, 0.0);
}

/// In the middle of what it does before everybody. The body keeps to the beat the rules keep.
pub fn feat(p: &mut Pose, foe: &Foe, feat: Feat, t: f32, now: f32) {
    /// The share of the way to the next beat in which it is still down from the last.
    const HOLDS: f32 = 0.30;
    let body = foe.kind.facts().body;
    let (done, on) = beats(feat, foe.part, t);
    let mut up = p.clone();
    let mut down = p.clone();
    (p.fast, p.firm) = (30.0, 0.7);
    match feat {
        Feat::Rain => {
            // It hangs there for as long as it takes.
            calls_down(&mut up, body, now);
            let k = if done == 0 { smooth(on) } else { 1.0 };
            p.blend(&up, k);
            p.shift.y = up.shift.y + LIFTED * k + (now * 1.6).sin() * 0.08 * k;
            p.plant = false;
            // A jerk of the wrists for each.
            let snap = if done > 0 { (1.0 - on * 3.0).max(0.0) } else { 0.0 };
            for a in ARM {
                p.add(a, -0.55 * snap, 0.0, 0.0);
            }
        }
        Feat::Fall if foe.airborne() => {
            // Folded, all the way up; and spread, all the way down.
            posture(&mut up, body, Posture::Unfold, now);
            roar(&mut down, body, now);
            p.blend(&up, 1.0);
            if on > 0.5 {
                p.blend(&down, 1.0);
            }
            p.plant = false;
        }
        Feat::Fall => {
            strikes_floor(&mut down, body);
            p.blend(&down, if done == 0 { smooth(on * 1.3) } else { 1.0 });
            p.plant = true;
        }
        Feat::Beams => {
            // It stands with everything open, and lets it go round.
            roar(&mut up, body, now);
            p.blend(&up, if done == 0 { smooth(on * 1.2) } else { 1.0 - smooth((on - 0.94) / 0.06) });
            let shudder = (now * 53.0).sin() * 0.03 * f32::from(u8::from(done > 0));
            p.add(CHEST, shudder, shudder, 0.0);
            p.plant = upright(body);
        }
        Feat::Slices if done > 0 => {
            // Up while they wait, and down with them.
            let k = on * 1.75 / 1.5;
            calls_down(&mut up, body, now);
            up.plant = upright(body);
            strikes_floor(&mut down, body);
            p.blend(&up, smooth(k / 0.5));
            p.blend(&down, smooth((k - 0.92) / 0.08));
            p.fast = if k > 0.9 { 60.0 } else { 18.0 };
            p.plant = true;
        }
        Feat::Slices => {
            calls_down(&mut up, body, now);
            p.blend(&up, smooth(on));
            p.plant = upright(body);
        }
        Feat::Rings | Feat::Spokes => {
            if feat == Feat::Rings { calls_down(&mut up, body, now) } else { roar(&mut up, body, now) }
            up.plant = upright(body);
            strikes_floor(&mut down, body);
            // Up slowly, and down at once.
            let k = if done == 0 { smooth(on * 1.25) } else { smooth((on - HOLDS) / 0.45) };
            let falls = smooth((on - 0.93) / 0.07);
            if done > 0 {
                p.blend(&down, 1.0 - smooth((on - HOLDS) / 0.4));
            }
            p.blend(&up, k);
            p.blend(&down, falls);
            p.fast = if falls > 0.0 || done > 0 && on < 0.1 { 60.0 } else { 18.0 };
            p.plant = up.plant || falls > 0.0;
        }
    }
}

fn gloats(p: &mut Pose, body: Body, which: usize, t: f32, now: f32) {
    if !upright(body) {
        creature(p, body, if which.is_multiple_of(2) { Posture::Bow } else { Posture::Rear }, now);
        return;
    }
    p.plant = true;
    p.set(JAW, -0.25 - (now * 11.0).sin().abs() * 0.25, 0.0, 0.0);
    match which % 4 {
        0 => {
            // Come on, then. With one hand.
            let beckon = (t * 11.0).sin().max(0.0);
            p.arm(1, 1.35, 0.0, 0.10, 0.45 + beckon * 0.9, 0.5 + beckon * 0.6);
            p.arm(0, 0.15, 0.0, -0.35, 0.25, 0.0);
            p.set(HEAD, 0.12, 0.0, 0.32);
            p.set(CHEST, 0.12, -0.25, 0.0);
        }
        1 => {
            // It claps. Slowly.
            let clap = ((t * 8.0).sin() * 1.6).clamp(-1.0, 1.0);
            for i in 0..2 {
                let m = if i == 0 { 1.0 } else { -1.0 };
                p.arm(i, 1.05, m * (0.35 + clap * 0.35), 0.0, 0.85, 0.0);
            }
            p.set(HEAD, 0.05, 0.0, -0.28);
        }
        2 => posture(p, body, Posture::Bow, now),
        _ => {
            // Laughing, all over.
            let laugh = (t * 19.0).sin() * 0.09;
            p.set(WAIST, 0.12 + laugh * 0.4, 0.0, 0.0);
            p.set(CHEST, 0.36 + laugh, 0.0, 0.0);
            p.set(NECK, 0.30, 0.0, 0.0);
            p.set(HEAD, 0.32 - laugh, 0.0, 0.1);
            p.arm(0, 0.30, 0.0, -0.85, 0.45, -0.3);
            p.arm(1, 0.30, 0.0, 0.85, 0.45, -0.3);
            p.set(JAW, -0.60 - laugh * 3.0, 0.0, 0.0);
        }
    }
}

/// The last of a guardian, until what was in it gets out: down; then up, by the chest, as if
/// somebody had hold of a string there. True while it lasts.
pub fn dies(p: &mut Pose, foe: &Foe, t: f32, now: f32) -> bool {
    if !foe.kind.is_lord() || t >= lords::BURST {
        return false;
    }
    let body = foe.kind.facts().body;
    let up = smooth((t - 0.9) / 1.1);
    *p = Pose { fast: 9.0, firm: 0.6, plant: up < 0.05, ..Pose::default() };
    posture(p, body, Posture::Kneel, now);
    let mut q = Pose { shift: Vec3::Y * (0.55 + up * 0.45) * up, ..p.clone() };
    let shiver = (now * 67.0).sin() * 0.07 * up;
    if upright(body) {
        q.leg(0, -0.35, 0.65, -0.06);
        q.leg(1, -0.15, 0.95, 0.08);
        q.set(WAIST, 0.45, 0.0, shiver);
        q.set(CHEST, 0.75, shiver, 0.0);
        q.arm(0, -0.45, 0.0, -0.95 + shiver, 0.35, 0.2);
        q.arm(1, -0.45, 0.0, 0.95 + shiver, 0.35, 0.2);
        q.set(HEM, 0.5, 0.0, 0.0);
    } else {
        q.set(HIPS, 0.30, shiver, 0.0);
        q.set(CHEST, 0.35, 0.0, shiver);
    }
    q.set(NECK, 0.60, shiver, 0.0);
    q.set(HEAD, 0.55, -shiver * 2.0, shiver);
    q.set(JAW, -0.95, 0.0, 0.0);
    p.blend(&q, up);
    p.shift.y = q.shift.y;
    p.plant = up < 0.05;
    p.tip = Vec2::new(0.0, (now * 1.3).sin() * 0.05 * PI * up);
    true
}
