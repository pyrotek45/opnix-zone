//! How each of them carries itself: the walk, the wait, the blow, the fall. Nothing here moves
//! a joint; it says where the joints would like to be, and [`oz_engine::skeleton`] gets them there.

mod nerves;
mod show;
mod moods;

use oz_core::noise::{hash3, smooth};
use oz_engine::skeleton::{ARM, CHEST, HEAD, HEM, HEM2, HIPS, JAW, LEG, NECK, Pose, Puppet, TAIL, TAIL2, WAIST, stride};
use crate::{
    data::{foes::{Kind, Omen}, story::Who},
    sim::{foe::{Foe, State}, map::{toward, turn}},
};
use oz_core::body::Body;
use bevy::prelude::*;
use std::f32::consts::PI;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Gait {
    /// As someone would who has done this before.
    Stride,
    /// One leg is not what it was, and the head goes where it likes.
    Shamble,
    /// Low, and quick, with its hands near the floor.
    Creep,
    Glide,
    /// Still, and then not where it was.
    Jerk,
}

fn gait(kind: Kind) -> Gait {
    match kind {
        Kind::Ghoul | Kind::CinderImp | Kind::Mae | Kind::Tumbler => Gait::Creep,
        Kind::Straw | Kind::Rattlebone | Kind::Drownling | Kind::BellowsMan | Kind::Sleepwalker | Kind::Ropejack | Kind::Clapper | Kind::Pallbearer | Kind::StrawKing | Kind::OtherHesk | Kind::Organist | Kind::Piggyback | Kind::RimeWalker | Kind::Swallowed => Gait::Shamble,
        Kind::LampEater | Kind::Taxman | Kind::SaltNun | Kind::PillarSaint | Kind::Ferrywife | Kind::Choirmother | Kind::Nothing | Kind::LongAunt | Kind::BalloonMan | Kind::NightNurse | Kind::KeeperOfNames => Gait::Glide,
        Kind::Chimer | Kind::Choirling | Kind::Tongueless | Kind::Hushling | Kind::Mouldling | Kind::FirstSleeper | Kind::LateGuest | Kind::NotADeer | Kind::Everyone | Kind::Reader | Kind::Collector => Gait::Jerk,
        _ => Gait::Stride,
    }
}

/// These follow you with their eyes before they have, so to speak, noticed you.
fn stares(kind: Kind) -> bool {
    matches!(kind, Kind::Neighbour | Kind::Taxman | Kind::Tongueless | Kind::SaltNun | Kind::PillarSaint | Kind::Choirling | Kind::Mouldling | Kind::NotADeer | Kind::LongAunt | Kind::Piggyback | Kind::Reader | Kind::BalloonMan | Kind::Tumbler)
}

/// What is remembered about a body from one frame to the next.
#[derive(Default)]
pub struct Mind {
    phase: f32,
    speed: f32,
    yaw: f32,
    spin: f32,
    struck: f32,
    /// The last look at the clock, for those who do not move smoothly.
    held: f32,
    cock: Vec3,
    next: f32,
    was: f32,
    gain: f32,
    step: f32,
    tired: f32,
    breath: f32,
    tic: nerves::Tic,
    /// The last blow it began, to be left hanging in.
    blow: Option<(Omen, usize)>,
    /// Seconds since it noticed somebody.
    noticed: f32,
    awake: bool,
}

pub struct Seen {
    pub at: Vec2,
    pub yaw: f32,
    /// Metres gone over the ground, and how fast.
    pub gone: f32,
    pub speed: f32,
    pub hero: Vec2,
    /// There is nobody left standing for it to mind.
    pub won: bool,
    pub now: f32,
    pub dt: f32,
}

pub fn want(foe: &Foe, m: &mut Mind, doll: &mut Puppet, s: &Seen) -> Pose {
    let (body, how) = (foe.kind.facts().body, gait(foe.kind));
    let seed = foe.id as f32 * 1.37;
    let upright = matches!(body, Body::Man | Body::Robe | Body::Hole | Body::Child);
    m.speed += (s.speed - m.speed) * (1.0 - (-9.0 * s.dt).exp());
    let spin = turn(m.yaw, s.yaw) / s.dt.max(1e-3);
    m.yaw = s.yaw;
    m.spin += (spin.clamp(-9.0, 9.0) - m.spin) * (1.0 - (-8.0 * s.dt).exp());
    let pace = (m.speed / 2.2).min(1.0);
    let run = ((m.speed - 2.6) / 2.6).clamp(0.0, 1.0);
    // Longer steps when it hurries; the feet keep to the ground they cover.
    let swing = (0.26 + 0.20 * pace + 0.20 * run) * if how == Gait::Glide { 0.7 } else { 1.0 };
    let legs = if upright { 0.82 } else if body == Body::Stag { 1.35 } else { 0.62 } * doll.scale;
    m.phase += s.gone * PI / (2.0 * legs * swing.sin()).max(0.05);
    // Those who jerk are seen a few times a second, like something in a bad light.
    let mut now = s.now + seed;
    if how == Gait::Jerk {
        if s.now >= m.held {
            m.held = s.now + 0.07 + hash3((s.now * 60.0) as i32, foe.id as i32, 71) * 0.13;
            m.next = s.now;
        }
        now = m.next + seed;
    }
    let breath = (now * 1.8).sin();
    let mut p = Pose::default();
    match body {
        Body::Man | Body::Robe | Body::Hole | Body::Child => upright_pose(&mut p, foe, how, m, swing, pace, run, breath, now),
        Body::Beast | Body::Stag => beast_pose(&mut p, m, swing, pace, run, breath, now),
        Body::Moth | Body::Wisp => {
            let standing = matches!(foe.kind, Kind::Candlewight);
            if standing {
                p.arms(0.35 + breath * 0.1, 0.12, 0.7, 0.3);
            } else {
                let beat = s.now * if body == Body::Moth { 15.0 } else { 5.0 } + seed;
                for (i, side) in [(0, -1.0f32), (1, 1.0)] {
                    // The root leads and the tips follow it.
                    let flap = |late: f32| (beat - late).sin();
                    p.set(ARM[i], 0.0, side * 0.18 * flap(1.4), side * (0.18 + 0.62 * flap(0.0)));
                    p.set(ARM[i] + 1, 0.0, side * 0.10, side * 0.42 * flap(0.9));
                    p.set(ARM[i] + 2, 0.0, side * 0.12, side * 0.46 * flap(1.7));
                }
            }
            p.shift.y = (now * 2.1).sin() * 0.10 - if standing { 0.10 } else { 0.0 };
            p.shift.x = (now * 1.3).sin() * 0.06;
            p.set(HIPS, -0.30 * pace - 0.05, 0.0, breath * 0.07);
            p.set(CHEST, -0.10 * pace, 0.0, 0.0);
            let eel = foe.kind == Kind::EelWisp;
            let curl = |k: f32| (now * if eel { 4.6 } else { 2.4 } - k).sin();
            let big = if eel { 0.42 } else { 0.18 };
            p.set(TAIL, 0.45 * pace + curl(0.0) * big * 0.5, 0.0, curl(0.7) * big);
            p.set(TAIL2, 0.30 * pace + curl(1.3) * big * 0.6, 0.0, curl(2.0) * big * 1.3);
            p.set(JAW, -0.10 - breath.max(0.0) * 0.12, 0.0, 0.0);
            p.fast = 40.0;
        }
        Body::Crab => {
            for (i, side) in [(0, -1.0f32), (1, 1.0)] {
                for k in 0..4 {
                    // Every other leg, and the far side the other way about.
                    let a = m.phase * 1.3 + if (k + i) % 2 == 0 { 0.0 } else { PI } + k as f32 * 0.35;
                    let up = a.cos().max(0.0) * pace;
                    let fidget = if hash3((s.now * 2.0) as i32 + k as i32 * 7, foe.id as i32, i as i32) > 0.93 { 0.12 } else { 0.0 };
                    p.set(LEG[i] + k, 0.0, side * -a.sin() * 0.34 * pace, side * (up * 0.42 + fidget));
                }
                p.set(ARM[i], breath * 0.05, side * (-0.10 + (now * 0.9 + side).sin() * 0.10), 0.0);
                p.set(ARM[i] + 1, 0.10 + (now * 1.4 + side).sin() * 0.08, 0.0, 0.0);
                p.set(ARM[i] + 2, (now * 2.1 + side * 1.5).sin().max(0.0) * 0.25, 0.0, 0.0);
            }
            p.shift.y = (m.phase * 2.6).sin().abs() * 0.035 * pace + breath * 0.012;
            p.set(HIPS, 0.03 * (m.phase * 1.3).sin() * pace, 0.0, 0.035 * (m.phase * 1.3).cos() * pace);
            p.set(CHEST, breath * 0.05, (now * 0.7).sin() * 0.2, (now * 0.9).sin() * 0.07);
            p.fast = 24.0;
        }
        Body::Chest => {
            if !foe.hidden {
                let hop = (m.phase * 1.4).sin().abs() * pace;
                p.shift.y = 0.10 + hop * 0.20;
                p.set(HIPS, -0.14 * hop, 0.0, (m.phase * 1.4).cos() * 0.12 * pace);
                p.set(HEAD, 0.45 + (now * 3.0).sin() * 0.12 + hop * 0.4, 0.0, 0.0);
                p.set(TAIL, 0.2 + (now * 2.7).sin() * 0.3, (now * 1.9).sin() * 0.5, 0.0);
                p.set(TAIL2, (now * 3.3).sin() * 0.5, (now * 2.3).sin() * 0.6, 0.0);
                for (i, side) in [(0, -1.0f32), (1, 1.0)] {
                    p.set(ARM[i], 0.3 + (m.phase * 1.4 + side).sin() * 0.7 * pace + breath * 0.1, 0.0, 0.0);
                    p.leg(i, (m.phase * 1.4 + side * 1.5).sin() * 0.8 * pace, 0.0, 0.0);
                }
            } else {
                p.shift.y = -0.02;
                // It does breathe, if you watch it long enough.
                p.set(HEAD, ((now * 0.7).sin() - 0.86).max(0.0) * 0.5, 0.0, 0.0);
            }
        }
    }

    if !foe.stone && foe.alive() && (!foe.hidden || body == Body::Chest) {
        nerves::live(&mut p, foe, m, doll, s, now, pace, run);
    }

    // Eyes on you.
    let to = s.hero - s.at;
    let far = to.length();
    let watch = !foe.hidden && !foe.stone && foe.alive() && (foe.awake() || stares(foe.kind) && far < 16.0);
    if watch && far > 0.2 && !matches!(foe.state, State::Reel { .. } | State::Rise { .. }) && !(foe.kind.is_lord() && !foe.awake()) && !matches!(body, Body::Crab | Body::Chest) {
        let most = if stares(foe.kind) && !foe.awake() { 2.5 } else { 1.25 };
        let spine = p.turn[HIPS] + p.turn[WAIST] + p.turn[CHEST];
        let yaw = (turn(s.yaw, toward(to)) - spine.y).clamp(-most, most);
        let up = f32::atan2(1.62 - foe.tall() * 0.9, far.max(0.8)).clamp(-0.8, 0.7) - spine.x * 0.85;
        // Now and then it puts its head on one side, as if that would help.
        if s.now > m.cock.z {
            m.cock.z = s.now + 1.4 + hash3((s.now * 10.0) as i32, foe.id as i32, 73) * 4.0;
            let r = hash3((s.now * 10.0) as i32, foe.id as i32, 74) - 0.5;
            m.cock.x = if r.abs() > 0.22 { r * if how == Gait::Jerk { 2.2 } else { 1.0 } } else { 0.0 };
        }
        p.set(NECK, up * 0.42, yaw * 0.42, m.cock.x * 0.4);
        p.set(HEAD, up * 0.58, yaw * 0.58, m.cock.x * 0.6);
        // It opens its mouth the nearer it is.
        if foe.awake() {
            p.turn[JAW].x -= smooth((4.5 - far) / 3.0) * 0.30 + (now * 2.3).sin().max(0.0) * 0.06;
        }
    }

    let spine = p.turn[HIPS] + p.turn[WAIST] + p.turn[CHEST];
    match foe.state {
        State::Wind { mv, blow, t, long } => {
            let left = long - t;
            // Back while there is time; through in the last tenth of a second.
            let swing = 0.12f32.min(long * 0.4);
            let back = smooth(t / (long - swing).max(0.05) * 1.25);
            let through = 1.0 - (left / swing).clamp(0.0, 1.0);
            let which = (foe.next + blow) % 5;
            let omen = if blow == 0 { mv.omen } else { mv.then[blow - 1].0 };
            m.blow = Some((omen, which));
            strike(&mut p, body, omen, which, back, through * through);
            // Strung tight just before it comes.
            if left < 0.30 && left > swing {
                let k = (s.now * 76.0).sin() * 0.030;
                p.turn[ARM[1]].z += k;
                p.turn[HEAD].z += k * 1.4;
                p.turn[CHEST].y += k * 0.5;
            }
            p.turn[JAW].x -= back * 0.40 + through * 0.45;
            p.fast = if through > 0.0 { 62.0 } else { 17.0 };
            p.firm = 0.8;
        }
        State::Rest { t } => {
            // Spent: it hangs where the blow left it, and has to fetch itself back.
            let hang = smooth(t * 2.6);
            let mut q = p.clone();
            let (omen, which) = m.blow.unwrap_or((Omen::Ring, 0));
            strike(&mut q, body, omen, which, 0.6, 1.0);
            p.blend(&q, hang * 0.75);
            let heave = (s.now * 5.2 + seed).sin();
            p.add(CHEST, heave * 0.06 - 0.05 * hang, 0.0, 0.0);
            p.add(HEAD, -0.22 * hang, 0.0, 0.0);
            p.fast = 8.0;
        }
        State::Reel { t } if t > moods::KNEELS_FROM && !foe.kind.is_lord() => show::posture(&mut p, body, crate::data::lords::Posture::Kneel, s.now + seed),
        State::Reel { t } => {
            let sway = (s.now * 2.7 + seed).sin();
            p.fast = 9.0;
            p.firm = 0.45;
            if upright {
                // Nearly down: the knees have gone, and the arms are nobody's.
                p.set(HIPS, 0.10, sway * 0.12, sway * 0.14);
                p.set(WAIST, 0.16, 0.0, sway * 0.12);
                p.set(CHEST, 0.20, sway * 0.22, -sway * 0.16);
                p.set(NECK, 0.30, sway * 0.3, sway * 0.35);
                p.set(HEAD, 0.34, sway * 0.4, sway * 0.4);
                p.arm(0, -0.40 - sway * 0.2, 0.0, -0.55, 0.45, 0.6);
                p.arm(1, -0.30 + sway * 0.2, 0.0, 0.50, 0.35, 0.6);
                p.leg(0, 0.62 + sway * 0.1, 0.95, -0.12);
                p.leg(1, 0.05 - sway * 0.1, 0.85, 0.12);
                p.set(JAW, -0.5, 0.0, 0.0);
                p.plant = true;
            } else {
                p.tip = Vec2::new(0.12, sway * 0.22);
                p.add(CHEST, 0.2, sway * 0.2, sway * 0.2);
                p.set(HEAD, 0.5, sway * 0.5, sway * 0.4);
                p.shift.y -= 0.10;
                p.set(JAW, -0.6, 0.0, 0.0);
            }
            if t < 0.4 {
                // It gathers itself.
                p.fast = 16.0;
                p.firm = 0.9;
            }
        }
        State::Flinch { .. } => {
            p.fast = 11.0;
            p.firm = 0.40;
            p.add(CHEST, 0.22, 0.0, 0.0);
        }
        State::Rise { t } => rise(&mut p, upright, t, seed),
        State::Show { act, t, long } => show::shows(&mut p, foe, act, t, long, s.now + seed),
        State::Feat { feat, t, .. } => show::feat(&mut p, foe, feat, t, s.now + seed),
        State::Idle if foe.kind.is_lord() => show::waits(&mut p, foe, s.now + seed),
        State::Dead { t } if !show::dies(&mut p, foe, t, s.now) => {
            fall(&mut p, foe, body, fallen(foe, t), doll.back, seed);
        },
        _ => {}
    }

    // It has noticed; or there is nothing left to notice.
    if foe.awake() && !m.awake {
        m.noticed = 0.0;
    }
    m.awake = foe.awake();
    m.noticed += s.dt;
    if !foe.stone && !foe.hidden && foe.alive() && !foe.kind.is_lord() && matches!(foe.state, State::Hunt | State::Idle) {
        if s.won && far < moods::GLOATS_WITHIN {
            moods::gloats(&mut p, body, how == Gait::Creep, foe.id, s.now + seed);
        } else if foe.awake() {
            moods::notices(&mut p, body, how, m.noticed, s.now + seed);
        }
    }

    // However the body turns in a blow, the face stays on you.
    if watch && upright && matches!(foe.state, State::Wind { .. } | State::Rest { .. }) {
        let turned = p.turn[HIPS] + p.turn[WAIST] + p.turn[CHEST] - spine;
        for (j, k) in [(NECK, 0.45), (HEAD, 0.55)] {
            p.turn[j].y -= turned.y * k;
            p.turn[j].x -= turned.x * k * 0.8;
        }
    }

    // Struck: every joint takes some of it, and which way depends on where it stands to you.
    if foe.struck < m.struck && foe.struck < 0.05 && !foe.stone {
        let k = if matches!(foe.state, State::Wind { .. }) { 0.5 } else { 1.4 } / foe.weight().max(1.0).sqrt();
        let way = turn(s.yaw, toward(s.at - s.hero));
        let (ahead, aside) = (way.cos(), way.sin());
        let r = hash3((s.now * 60.0) as i32, foe.id as i32, 75) * 2.0 - 1.0;
        // Pushed forward (away over its own front) or back.
        doll.kick(CHEST, Vec3::new(-6.5 * ahead, r * 6.0, 4.0 * aside) * k);
        doll.kick(WAIST, Vec3::new(-3.0 * ahead, r * 2.5, 2.0 * aside) * k);
        doll.kick(HEAD, Vec3::new(9.0 * ahead, -r * 9.0, 7.0 * r) * k);
        doll.kick(JAW, Vec3::new(-14.0, 0.0, 0.0) * k);
        for a in ARM {
            doll.kick(a, Vec3::new(5.0 * ahead + r * 3.0, 0.0, if a == ARM[0] { -5.0 } else { 5.0 }) * k);
            doll.kick(a + 1, Vec3::new(7.0, 0.0, 0.0) * k);
        }
        doll.kick(TAIL, Vec3::new(5.0, 6.0 * r, 0.0) * k);
    }
    m.struck = foe.struck;

    // Cloth is dragged by where it has just been.
    let drag = (m.speed * 0.11).min(0.55);
    let flutter = (now * 5.7).sin() * 0.03 + (now * 3.1).sin() * 0.03;
    p.set(HEM, -drag - p.turn[HIPS].x * 0.8 + flutter, 0.0, (m.spin * 0.05).clamp(-0.4, 0.4) + flutter * 0.6);
    p.set(HEM2, -drag * 0.7 + flutter * 1.6, 0.0, (m.spin * 0.06).clamp(-0.5, 0.5));

    if foe.stone {
        p = stone(foe, body);
    } else if foe.hidden && body != Body::Chest {
        p = folded(body);
    }
    p
}

#[allow(clippy::too_many_arguments)]
fn upright_pose(p: &mut Pose, foe: &Foe, how: Gait, m: &Mind, swing: f32, pace: f32, run: f32, breath: f32, now: f32) {
    let a = m.phase;
    let (sin, cos) = a.sin_cos();
    let armed = foe.kind.facts().body == Body::Man;
    // Everybody: hips lead, shoulders answer them, and the weight goes over the foot that is down.
    let (crouch, knee) = match how {
        Gait::Creep => (0.62, 0.95),
        Gait::Shamble => (0.20, 0.55),
        Gait::Glide => (0.05, 0.45),
        Gait::Jerk => (0.14, 0.75),
        Gait::Stride => (0.10, 0.70),
    };
    stride(p, a, swing * pace.max(0.02), knee * pace + run * 0.35, crouch + run * 0.10);
    p.set(HIPS, 0.0, -sin * 0.13 * pace, cos * 0.055 * pace);
    p.set(WAIST, -0.05 - 0.10 * pace - run * 0.14, sin * 0.10 * pace, -cos * 0.045 * pace);
    p.set(CHEST, -0.05 + breath * 0.025 - run * 0.08, sin * 0.17 * pace, -cos * 0.03 * pace);
    p.set(NECK, 0.04 + run * 0.10, 0.0, 0.0);
    p.set(HEAD, 0.06 + breath * 0.02, (now * 0.6).sin() * 0.22, (now * 0.43).sin() * 0.06);
    // Arms go with the other leg.
    let (la, ra) = (-sin * (0.42 + run * 0.25) * pace, sin * (0.30 + run * 0.25) * pace);
    p.arm(0, 0.06 + la + breath * 0.03, 0.0, -0.10, 0.30 + la.max(0.0) * 0.7 + run * 0.6, 0.10);
    p.arm(1, 0.16 + ra + breath * 0.03, 0.0, 0.10, if armed { 0.72 } else { 0.35 } + ra.max(0.0) * 0.5 + run * 0.4, 0.05);
    match how {
        Gait::Stride => {
            if foe.awake() && pace < 0.5 {
                // A guard, and a slow shift of the feet behind it.
                let s = (now * 1.3).sin();
                p.leg(0, 0.34, 0.42 + s * 0.05, -0.06);
                p.leg(1, -0.20, 0.30 - s * 0.05, 0.10);
                p.set(HIPS, 0.0, -0.22, s * 0.03);
                p.arm(1, 0.55 + s * 0.06, 0.0, 0.20, 1.05, -0.15);
                p.arm(0, 0.62 - s * 0.05, 0.0, -0.06, 0.95, 0.0);
            }
        }
        Gait::Shamble => {
            // The bad leg comes after.
            let drag = p.turn[LEG[1] + 1].x * 0.55;
            p.turn[LEG[1] + 1].x -= drag;
            p.turn[LEG[1]].z += 0.10;
            let lurch = (a + 0.6).sin();
            p.add(HIPS, 0.0, 0.0, lurch * 0.09 * pace);
            p.add(WAIST, -0.14, 0.0, -lurch * 0.13 * pace + 0.05);
            p.add(CHEST, -0.16 - cos.max(0.0) * 0.08 * pace, 0.12, 0.06);
            let loll = (now * 0.8).sin();
            p.set(NECK, -0.10, 0.10 * loll, 0.16 + loll * 0.12);
            p.set(HEAD, -0.12 + cos * 0.10 * pace, 0.2 * loll, 0.20 + lurch * 0.12);
            p.arm(0, 0.22 + lurch * 0.18 + breath * 0.03, 0.0, -0.05, 0.22 + lurch.max(0.0) * 0.3, 0.45);
            p.arm(1, 0.26 - lurch * 0.14, 0.0, 0.08, 0.35, 0.10);
            p.firm = 0.55;
            p.fast = 9.0;
            if foe.awake() {
                // It wants to have hold of you.
                let reach = (now * 1.1).sin() * 0.12;
                p.arm(0, 1.05 + reach + lurch * 0.10, 0.0, -0.02, 0.50 + reach, 0.35);
            }
        }
        Gait::Creep => {
            p.add(WAIST, -0.42, 0.0, 0.0);
            p.add(CHEST, -0.36 + sin.abs() * 0.05, 0.0, cos * 0.10 * pace);
            p.set(NECK, 0.42, 0.0, 0.0);
            p.set(HEAD, 0.45 + (now * 2.6).sin() * 0.04, (now * 1.7).sin() * 0.3, (now * 1.1).sin() * 0.16);
            // Hands down, feeling for it.
            p.arm(0, 0.75 + sin * 0.55 * pace, 0.0, -0.20 - (now * 2.1).sin() * 0.05, 0.55 + cos.max(0.0) * 0.4 * pace, 0.35);
            p.arm(1, 0.75 - sin * 0.55 * pace, 0.0, 0.20 + (now * 1.9).sin() * 0.05, 0.55 + (-cos).max(0.0) * 0.4 * pace, 0.35);
            // In a hurry it forgets that it ever stood up.
            let k = smooth(run * 1.4);
            if k > 0.0 {
                let gallop = (a + 0.5).sin();
                p.add(HIPS, (-0.46 + gallop * 0.12) * k, 0.0, 0.0);
                p.add(WAIST, -gallop * 0.20 * k, 0.0, 0.0);
                p.add(CHEST, gallop * 0.16 * k, 0.0, 0.0);
                p.add(NECK, 0.30 * k, 0.0, 0.0);
                for (i, late) in [(0, 0.0), (1, 0.7)] {
                    p.turn[LEG[i]].x += 0.46 * k;
                    let reach = (a - late).cos();
                    p.turn[ARM[i]] = p.turn[ARM[i]].lerp(Vec3::new(1.55 + reach * 0.65, 0.0, if i == 0 { -0.16 } else { 0.16 }), k);
                    p.turn[ARM[i] + 1] = p.turn[ARM[i] + 1].lerp(Vec3::new(0.25 + (-(a - late).sin()).max(0.0) * 0.9, 0.0, 0.0), k);
                    p.turn[ARM[i] + 2] = p.turn[ARM[i] + 2].lerp(Vec3::new(0.35 - reach * 0.6, 0.0, 0.0), k);
                }
            }
            p.fast = 19.0;
        }
        Gait::Glide => {
            p.set(WAIST, -0.03, 0.0, (now * 0.7).sin() * 0.03);
            p.set(HEAD, -0.10 + breath * 0.02, 0.0, (now * 0.5).sin() * 0.08);
            let drift = (now * 0.9).sin();
            p.arm(0, 0.42 + drift * 0.08, 0.0, -0.16, 0.70, 0.30 + drift * 0.15);
            p.arm(1, 0.42 - drift * 0.08, 0.0, 0.16, 0.70, 0.30 - drift * 0.15);
            p.shift.y = 0.02;
            p.fast = 7.5;
        }
        Gait::Jerk => {
            // Now and again something in it goes the wrong way.
            let n = (now * 7.0) as i32;
            let r = |k: i32| hash3(n, foe.id as i32, 80 + k) * 2.0 - 1.0;
            let much = if foe.awake() { 1.0 } else { 0.55 };
            p.add(CHEST, -0.10, r(0) * 0.22 * much, r(1) * 0.20 * much);
            p.set(NECK, 0.0, r(2) * 0.35 * much, r(3) * 0.40 * much);
            p.add(HEAD, r(4) * 0.20 * much, r(5) * 0.4 * much, r(6) * 0.45 * much);
            p.arm(0, 0.35 + r(7) * 0.35 * much, 0.0, -0.12, 0.60 + r(8) * 0.5 * much, 0.6 + r(9) * 0.4);
            p.arm(1, 0.35 + r(10) * 0.35 * much, 0.0, 0.12, 0.60 + r(11) * 0.5 * much, 0.6 + r(12) * 0.4);
            p.set(JAW, -(r(13).max(0.0) * 0.45) * much, 0.0, 0.0);
            p.fast = 48.0;
            p.firm = 0.9;
        }
    }
}

fn beast_pose(p: &mut Pose, m: &Mind, swing: f32, pace: f32, run: f32, breath: f32, now: f32) {
    let a = m.phase;
    // A walk goes round the four feet; a run goes front and back.
    let off = |w: f32, r: f32| w + (r - w) * run;
    let feet = [(ARM[0], off(0.0, 0.0), false), (ARM[1], off(PI, 0.5), false), (LEG[0], off(PI * 0.5, PI), true), (LEG[1], off(PI * 1.5, PI + 0.5), true)];
    let big = swing * pace * (1.0 + run * 0.5);
    for (j, late, hind) in feet {
        let (sin, cos) = (a + late).sin_cos();
        let give = cos.max(0.0) * (0.75 + run * 0.5) * pace;
        p.set(j, sin * big, 0.0, 0.0);
        // Front knees fold back; hocks fold the other way.
        p.set(j + 1, if hind { give * 0.6 } else { -give }, 0.0, 0.0);
        p.set(j + 2, if hind { -give * 1.0 } else { -give * 0.6 }, 0.0, 0.0);
    }
    let roll = (a + 0.4).sin();
    p.set(HIPS, run * (a).sin() * 0.14, 0.05 * roll * pace, 0.05 * roll * pace);
    p.set(WAIST, -run * (a).sin() * 0.20, -0.06 * roll * pace, 0.0);
    p.set(CHEST, breath * 0.015 + run * (a + 0.8).sin() * 0.12, -0.05 * roll * pace, -0.05 * roll * pace);
    // Head low, shoulders high.
    p.set(NECK, -0.12 - 0.10 * pace + (a * 2.0).sin() * 0.05 * pace, (now * 0.8).sin() * 0.14, 0.0);
    p.set(HEAD, 0.10 + breath * 0.02, (now * 0.8 + 0.4).sin() * 0.16, (now * 0.5).sin() * 0.06);
    p.set(JAW, -0.08 - (now * 6.0).sin().max(0.0) * 0.10 * (0.4 + pace), 0.0, 0.0);
    p.set(TAIL, -0.25 + run * 0.4, (now * 1.9).sin() * 0.35, 0.0);
    p.set(TAIL2, 0.15, (now * 1.9 - 0.9).sin() * 0.5, 0.0);
    p.plant = true;
    p.fast = 18.0;
}

/// A blow, from drawn back (`back`) to gone through (`through`).
pub fn strike(p: &mut Pose, body: Body, omen: Omen, which: usize, back: f32, through: f32) {
    let rest = p.clone();
    // Between how it stood, drawn back, and gone through.
    let mut to = |p: &mut Pose, j: usize, up: [f32; 3], down: [f32; 3]| {
        // It starts in the hips and is handed on: the hand is last away, and quickest.
        let late = match j {
            CHEST | NECK => 0.35,
            HEAD | 6 | 9 => 0.65,
            7 | 10 => 1.2,
            8 | 11 => 1.9,
            _ => 0.0,
        };
        let a = rest.turn[j].lerp(Vec3::from(up), back.powf(0.8 + late * 0.45));
        p.turn[j] = a.lerp(Vec3::from(down), through.powf(0.6 + late));
    };
    match body {
        Body::Man | Body::Robe | Body::Child | Body::Hole => {
            let [l, r] = ARM;
            let legs = |to: &mut dyn FnMut(&mut Pose, usize, [f32; 3], [f32; 3]), p: &mut Pose, up: [f32; 4], down: [f32; 4]| {
                for s in 0..2 {
                    to(p, LEG[s], [up[s * 2], 0.0, 0.0], [down[s * 2], 0.0, 0.0]);
                    to(p, LEG[s] + 1, [-up[s * 2 + 1], 0.0, 0.0], [-down[s * 2 + 1], 0.0, 0.0]);
                    to(p, LEG[s] + 2, [(up[s * 2 + 1] - up[s * 2]) * 0.75, 0.0, 0.0], [(down[s * 2 + 1] - down[s * 2]) * 0.75, 0.0, 0.0]);
                }
            };
            match (omen, which) {
                (Omen::Diamond, 1 | 3) => {
                    // The shoulder first, with everything behind it, and the arm shut across it.
                    to(p, HIPS, [0.06, 0.55, 0.0], [-0.22, 0.70, 0.0]);
                    to(p, WAIST, [-0.18, 0.30, 0.06], [-0.40, 0.20, 0.0]);
                    to(p, CHEST, [-0.22, 0.35, 0.10], [-0.34, 0.25, -0.12]);
                    to(p, NECK, [0.10, -0.45, 0.0], [0.30, -0.50, 0.0]);
                    to(p, r, [0.45, 1.05, 0.10], [0.95, 1.20, 0.05]);
                    to(p, r + 1, [1.95, 0.0, 0.0], [2.05, 0.0, 0.0]);
                    to(p, l, [-0.30, 0.0, -0.40], [-0.85, 0.0, -0.45]);
                    to(p, l + 1, [0.60, 0.0, 0.0], [0.25, 0.0, 0.0]);
                    legs(&mut to, p, [0.55, 0.95, -0.40, 0.80], [1.05, 0.95, -0.80, 0.20]);
                }
                (Omen::Diamond, 2) => {
                    // Both hands out for you, and the head comes after them.
                    to(p, HIPS, [0.08, 0.0, 0.0], [-0.26, 0.0, 0.0]);
                    to(p, WAIST, [0.16, 0.0, 0.0], [-0.42, 0.0, 0.0]);
                    to(p, CHEST, [0.24, 0.0, 0.0], [-0.30, 0.0, 0.0]);
                    to(p, NECK, [0.20, 0.0, 0.0], [0.55, 0.0, 0.0]);
                    to(p, HEAD, [0.25, 0.0, 0.0], [0.30, 0.0, 0.0]);
                    for (a, m) in [(l, -1.0), (r, 1.0)] {
                        to(p, a, [0.35, 0.0, m * 0.85], [1.75, 0.0, m * 0.02]);
                        to(p, a + 1, [1.85, 0.0, 0.0], [0.10, 0.0, 0.0]);
                        to(p, a + 2, [-0.75, 0.0, 0.0], [0.55, 0.0, 0.0]);
                    }
                    legs(&mut to, p, [0.35, 0.80, -0.30, 0.85], [0.90, 0.80, -0.75, 0.20]);
                }
                (Omen::Diamond, _) => {
                    // Wound up on the back foot; then the whole length of it, at you.
                    to(p, HIPS, [0.05, -0.45, 0.0], [-0.16, 0.35, 0.0]);
                    to(p, WAIST, [0.10, -0.35, 0.0], [-0.26, 0.25, 0.0]);
                    to(p, CHEST, [0.10, -0.45, 0.05], [-0.22, 0.40, 0.0]);
                    to(p, r, [-0.75, 0.0, 0.35], [1.62, 0.0, -0.05]);
                    to(p, r + 1, [1.95, 0.0, 0.0], [0.05, 0.0, 0.0]);
                    to(p, r + 2, [-0.40, 0.0, 0.0], [-0.10, 0.0, 0.0]);
                    to(p, l, [1.25, 0.0, -0.10], [1.50, 0.0, 0.15]);
                    to(p, l + 1, [0.50, 0.0, 0.0], [0.10, 0.0, 0.0]);
                    legs(&mut to, p, [0.45, 0.70, -0.35, 0.75], [0.95, 0.85, -0.70, 0.25]);
                }
                (Omen::Triangle, 1 | 3) => {
                    // Off the ground with its knees up, and down on one of them.
                    let air = back * (1.0 - through);
                    to(p, HIPS, [0.10, -0.20, 0.0], [-0.10, 0.10, 0.0]);
                    to(p, WAIST, [0.22, -0.15, 0.0], [-0.40, 0.10, 0.0]);
                    to(p, CHEST, [0.32, -0.25, 0.0], [-0.52, 0.20, 0.0]);
                    to(p, r, [2.85, 0.0, 0.20], [0.55, 0.0, 0.0]);
                    to(p, r + 1, [1.35, 0.0, 0.0], [0.10, 0.0, 0.0]);
                    to(p, l, [1.60, 0.0, -0.55], [-0.55, 0.0, -0.70]);
                    to(p, l + 1, [0.60, 0.0, 0.0], [0.30, 0.0, 0.0]);
                    to(p, HEAD, [0.10, 0.0, 0.0], [0.55, 0.0, 0.0]);
                    legs(&mut to, p, [1.05, 1.50, 0.55, 1.65], [1.35, 1.50, -0.10, 1.70]);
                    p.shift.y += smooth((back - 0.45) / 0.55) * air * 0.55;
                }
                (Omen::Triangle, 2) => {
                    // Wound right round on itself, and then all the way about.
                    to(p, HIPS, [0.0, -0.85, 0.0], [-0.08, 0.95, 0.0]);
                    to(p, WAIST, [-0.12, -0.50, 0.08], [-0.20, 0.55, 0.0]);
                    to(p, CHEST, [-0.10, -0.65, 0.10], [-0.12, 0.70, -0.08]);
                    to(p, NECK, [0.0, 0.70, 0.0], [0.10, -0.50, 0.0]);
                    to(p, r, [1.20, -0.95, 0.50], [1.35, 0.60, 0.95]);
                    to(p, r + 1, [1.60, 0.0, 0.0], [0.05, 0.0, 0.0]);
                    to(p, l, [1.05, 0.0, -0.30], [1.10, 0.0, -1.25]);
                    to(p, l + 1, [1.10, 0.0, 0.0], [0.10, 0.0, 0.0]);
                    legs(&mut to, p, [0.55, 1.10, -0.30, 1.05], [0.75, 0.80, -0.60, 0.50]);
                }
                (Omen::Triangle, _) => {
                    // Up, both hands, as high as it goes. Then all of it down.
                    to(p, HIPS, [0.12, 0.0, 0.0], [-0.22, 0.0, 0.0]);
                    to(p, WAIST, [0.26, 0.0, 0.0], [-0.46, 0.0, 0.0]);
                    to(p, CHEST, [0.34, 0.0, 0.0], [-0.42, 0.0, 0.0]);
                    for (a, m) in [(l, -1.0), (r, 1.0)] {
                        to(p, a, [2.95, 0.0, m * 0.18], [0.75, 0.0, m * 0.05]);
                        to(p, a + 1, [0.95, 0.0, 0.0], [0.15, 0.0, 0.0]);
                        to(p, a + 2, [-0.45, 0.0, 0.0], [0.25, 0.0, 0.0]);
                    }
                    to(p, HEAD, [0.30, 0.0, 0.0], [0.45, 0.0, 0.0]);
                    legs(&mut to, p, [0.12, 0.10, -0.12, 0.10], [0.80, 1.20, 0.30, 1.20]);
                    p.shift.y += 0.10 * back * (1.0 - through);
                }
                (Omen::Dart, _) => {
                    to(p, HIPS, [0.0, -0.40, 0.0], [0.0, -0.25, 0.0]);
                    to(p, CHEST, [0.08, -0.55, 0.0], [-0.06, -0.20, 0.0]);
                    to(p, l, [1.50, 0.0, 0.10], [1.58, 0.0, 0.10]);
                    to(p, l + 1, [0.05, 0.0, 0.0], [0.0, 0.0, 0.0]);
                    to(p, r, [1.35, 0.0, 0.85], [1.65, 0.0, 0.10]);
                    to(p, r + 1, [1.90, 0.0, 0.0], [0.20, 0.0, 0.0]);
                    legs(&mut to, p, [0.35, 0.35, -0.25, 0.30], [0.40, 0.40, -0.30, 0.25]);
                }
                (_, 0) => {
                    // Over the head, from the heels.
                    to(p, HIPS, [0.06, -0.30, 0.0], [-0.12, 0.28, 0.0]);
                    to(p, WAIST, [0.18, -0.22, 0.0], [-0.34, 0.18, 0.0]);
                    to(p, CHEST, [0.24, -0.38, 0.08], [-0.34, 0.34, -0.06]);
                    to(p, r, [2.75, 0.0, 0.18], [0.62, 0.0, -0.22]);
                    to(p, r + 1, [1.70, 0.0, 0.0], [0.08, 0.0, 0.0]);
                    to(p, r + 2, [-0.55, 0.0, 0.0], [0.35, 0.0, 0.0]);
                    to(p, l, [1.10, 0.0, -0.25], [-0.45, 0.0, -0.35]);
                    to(p, l + 1, [0.70, 0.0, 0.0], [0.90, 0.0, 0.0]);
                    legs(&mut to, p, [0.55, 0.60, -0.20, 0.35], [0.75, 0.80, -0.55, 0.30]);
                }
                (_, 3) => {
                    // Both arms as wide as they go, and then shut.
                    to(p, HIPS, [0.10, 0.0, 0.0], [-0.16, 0.0, 0.0]);
                    to(p, WAIST, [0.16, 0.0, 0.0], [-0.30, 0.0, 0.0]);
                    to(p, CHEST, [0.30, 0.0, 0.0], [-0.34, 0.0, 0.0]);
                    to(p, NECK, [-0.20, 0.0, 0.0], [0.35, 0.0, 0.0]);
                    for (a, m) in [(l, -1.0), (r, 1.0)] {
                        to(p, a, [1.10, 0.0, m * 1.25], [1.40, -m * 0.45, -m * 0.10]);
                        to(p, a + 1, [0.70, 0.0, 0.0], [0.65, 0.0, 0.0]);
                        to(p, a + 2, [-0.70, 0.0, 0.0], [0.75, 0.0, 0.0]);
                    }
                    legs(&mut to, p, [0.30, 0.45, -0.25, 0.45], [0.85, 0.80, -0.60, 0.30]);
                }
                (_, 4) => {
                    // Low and to one side; then up through you with the back of the hand.
                    to(p, HIPS, [-0.10, 0.50, 0.08], [0.04, -0.40, -0.04]);
                    to(p, WAIST, [-0.30, 0.40, 0.14], [0.04, -0.34, -0.10]);
                    to(p, CHEST, [-0.24, 0.62, 0.16], [0.14, -0.60, -0.16]);
                    to(p, r, [0.35, 1.05, -0.15], [1.95, -0.65, 0.55]);
                    to(p, r + 1, [1.35, 0.0, 0.0], [0.15, 0.0, 0.0]);
                    to(p, r + 2, [0.55, 0.0, 0.0], [-0.55, 0.0, 0.0]);
                    to(p, l, [0.30, 0.0, -0.60], [-0.35, 0.0, -0.80]);
                    to(p, l + 1, [0.90, 0.0, 0.0], [0.70, 0.0, 0.0]);
                    legs(&mut to, p, [0.75, 1.15, 0.05, 0.95], [0.40, 0.30, -0.45, 0.20]);
                }
                (_, k) => {
                    // Across: from the right, or back from the left.
                    let m = if k == 1 { 1.0 } else { -1.0 };
                    to(p, HIPS, [0.0, -0.40 * m, 0.0], [-0.06, 0.42 * m, 0.0]);
                    to(p, WAIST, [0.0, -0.40 * m, 0.05 * m], [-0.14, 0.40 * m, -0.05 * m]);
                    to(p, CHEST, [0.04, -0.62 * m, 0.10 * m], [-0.14, 0.62 * m, -0.08 * m]);
                    to(p, r, [1.35, -0.85 * m, 0.45], [1.35, 0.95 * m, 0.10]);
                    to(p, r + 1, [1.45, 0.0, 0.0], [0.12, 0.0, 0.0]);
                    to(p, r + 2, [-0.20, -0.5 * m, 0.0], [0.0, 0.45 * m, 0.0]);
                    to(p, l, [0.70, 0.0, -0.35], [-0.20, 0.0, -0.65]);
                    to(p, l + 1, [0.80, 0.0, 0.0], [0.60, 0.0, 0.0]);
                    legs(&mut to, p, [0.30, 0.50, -0.25, 0.50], [0.55, 0.70, -0.45, 0.30]);
                }
            }
            p.plant = true;
        }
        Body::Beast | Body::Stag if which == 3 => {
            // Up on its hind legs, and down with both feet.
            to(p, HIPS, [0.85, 0.0, 0.0], [-0.20, 0.0, 0.0]);
            to(p, WAIST, [0.25, 0.0, 0.0], [-0.12, 0.0, 0.0]);
            to(p, CHEST, [0.22, 0.0, 0.0], [-0.12, 0.0, 0.0]);
            to(p, NECK, [-0.55, 0.0, 0.0], [0.10, 0.0, 0.0]);
            to(p, HEAD, [-0.25, 0.0, 0.0], [0.25, 0.0, 0.0]);
            to(p, JAW, [-0.70, 0.0, 0.0], [-0.85, 0.0, 0.0]);
            for (a, m) in [(ARM[0], 1.0), (ARM[1], -1.0)] {
                to(p, a, [0.55 + m * 0.25, 0.0, 0.0], [0.60, 0.0, 0.0]);
                to(p, a + 1, [-1.25 - m * 0.25, 0.0, 0.0], [-0.15, 0.0, 0.0]);
                to(p, a + 2, [-0.40, 0.0, 0.0], [0.20, 0.0, 0.0]);
            }
            for l in LEG {
                to(p, l, [-0.70, 0.0, 0.0], [0.35, 0.0, 0.0]);
                to(p, l + 1, [0.30, 0.0, 0.0], [0.25, 0.0, 0.0]);
                to(p, l + 2, [-0.45, 0.0, 0.0], [-0.45, 0.0, 0.0]);
            }
        }
        Body::Beast | Body::Stag if which == 4 => {
            // One foot, round from the side, and the whole front of it goes along.
            let (a, b) = (ARM[1], ARM[0]);
            to(p, HIPS, [0.05, -0.12, 0.10], [-0.06, 0.18, -0.10]);
            to(p, WAIST, [0.10, -0.16, 0.12], [-0.05, 0.22, -0.12]);
            to(p, CHEST, [0.16, -0.24, 0.20], [-0.02, 0.38, -0.22]);
            to(p, NECK, [-0.10, 0.35, 0.0], [0.10, -0.25, 0.0]);
            to(p, HEAD, [0.15, 0.20, -0.25], [0.0, -0.20, 0.25]);
            to(p, JAW, [-0.45, 0.0, 0.0], [-0.70, 0.0, 0.0]);
            to(p, a, [1.15, 0.0, 0.65], [1.30, 0.0, -0.60]);
            to(p, a + 1, [-0.95, 0.0, 0.0], [-0.15, 0.0, 0.0]);
            to(p, a + 2, [-0.50, 0.0, 0.0], [0.45, 0.0, 0.0]);
            to(p, b, [-0.10, 0.0, -0.10], [-0.30, 0.0, -0.05]);
        }
        Body::Beast | Body::Stag => {
            // Down on its haunches, everything drawn in under it. Then at your throat.
            to(p, HIPS, [0.16, 0.0, 0.0], [-0.26, 0.0, 0.0]);
            to(p, WAIST, [-0.18, 0.0, 0.0], [0.16, 0.0, 0.0]);
            to(p, CHEST, [-0.10, 0.0, 0.0], [0.24, 0.0, 0.0]);
            let m = if which == 1 { 1.0 } else { -1.0 };
            to(p, NECK, [-0.45, 0.35 * m, 0.0], [0.42, -0.10 * m, 0.0]);
            to(p, HEAD, [0.50, 0.25 * m, 0.45 * m], [-0.12, -0.1 * m, -0.35 * m]);
            to(p, JAW, [-0.35, 0.0, 0.0], [-0.95, 0.0, 0.0]);
            for a in ARM {
                to(p, a, [0.55, 0.0, 0.0], [1.25, 0.0, 0.0]);
                to(p, a + 1, [-1.00, 0.0, 0.0], [-0.25, 0.0, 0.0]);
                to(p, a + 2, [0.45, 0.0, 0.0], [-0.30, 0.0, 0.0]);
            }
            for l in LEG {
                to(p, l, [0.75, 0.0, 0.0], [-0.75, 0.0, 0.0]);
                to(p, l + 1, [0.35, 0.0, 0.0], [-0.10, 0.0, 0.0]);
                to(p, l + 2, [-0.90, 0.0, 0.0], [0.35, 0.0, 0.0]);
            }
            p.shift.y += 0.24 * through;
        }
        Body::Moth | Body::Wisp if which % 2 == 1 => {
            // Over on one side, and round with the tail of it.
            to(p, HIPS, [0.20, -0.60, 0.55], [-0.35, 0.85, -0.65]);
            to(p, CHEST, [0.10, -0.35, 0.30], [-0.10, 0.45, -0.35]);
            to(p, HEAD, [0.10, 0.55, 0.0], [0.10, -0.45, 0.0]);
            to(p, TAIL, [0.25, 0.70, 0.0], [0.20, -1.05, 0.0]);
            to(p, TAIL2, [0.20, 0.80, 0.0], [0.10, -1.20, 0.0]);
            p.shift.y += 0.16 * back * (1.0 - through);
        }
        Body::Moth | Body::Wisp => {
            // It rears, and spreads, and drops on you.
            to(p, HIPS, [0.62, 0.0, 0.0], [-0.75, 0.0, 0.0]);
            to(p, CHEST, [0.25, 0.0, 0.0], [-0.30, 0.0, 0.0]);
            to(p, TAIL, [0.60, 0.0, 0.0], [0.75, 0.0, 0.0]);
            to(p, TAIL2, [0.50, 0.0, 0.0], [-0.40, 0.0, 0.0]);
            to(p, HEAD, [-0.30, 0.0, 0.0], [0.45, 0.0, 0.0]);
            p.shift.y += (0.30 * back) * (1.0 - through) - 0.16 * through;
        }
        Body::Crab => {
            for (a, m) in [(ARM[0], -1.0f32), (ARM[1], 1.0)] {
                // One claw or both: it shows you which.
                let which = which % 3;
                let k = if which == 2 || (which == 0) == (m > 0.0) { 1.0 } else { 0.45 };
                to(p, a, [0.95 * k, -0.45 * m * k, 0.0], [-0.30, 0.25 * m, 0.0]);
                to(p, a + 1, [0.55 * k, 0.0, 0.0], [-0.10, 0.0, 0.0]);
                to(p, a + 2, [0.50 * k, 0.0, 0.0], [-0.35, 0.0, 0.0]);
            }
            to(p, HIPS, [0.26, 0.0, 0.0], [-0.20, 0.0, 0.0]);
            to(p, CHEST, [0.25, 0.0, 0.0], [-0.45, 0.0, 0.0]);
            p.shift.y += 0.10 * back * (1.0 - through) - 0.05 * through;
        }
        Body::Chest => {
            to(p, HEAD, [1.55, 0.0, 0.0], [0.05, 0.0, 0.0]);
            to(p, HIPS, [0.34, 0.0, 0.0], [-0.42, 0.0, 0.0]);
            to(p, TAIL, [0.9, 0.0, 0.0], [0.1, 0.0, 0.0]);
            for a in ARM {
                to(p, a, [1.1, 0.0, 0.0], [-0.2, 0.0, 0.0]);
            }
        }
    }
}

/// A heap that gets up again, a piece at a time. `t` runs down.
fn rise(p: &mut Pose, upright: bool, t: f32, seed: f32) {
    let heap = smooth((t - 0.15) / 0.75);
    let mut q = Pose { fast: 11.0, firm: 0.55, plant: true, ..Pose::default() };
    if upright {
        q.set(HIPS, 0.25, 0.4, 0.35);
        q.set(WAIST, -0.75, 0.2, 0.25);
        q.set(CHEST, -0.95, 0.3, 0.30);
        q.set(NECK, -0.6, 0.5, 0.5);
        q.set(HEAD, -0.5, 0.6, 0.5);
        q.arm(0, 0.7, 0.0, -0.5, 1.2, 0.8);
        q.arm(1, 0.4, 0.0, 0.7, 1.5, 0.9);
        q.leg(0, 1.55, 2.50, -0.45);
        q.leg(1, 1.35, 2.45, 0.55);
    } else {
        q.shift.y = -0.4;
    }
    let shiver = (t * 41.0 + seed).sin() * 0.09 * (1.0 - heap) * smooth(t * 6.0);
    p.blend(&q, heap);
    p.add(CHEST, shiver, shiver * 2.0, 0.0);
    p.add(HEAD, 0.0, shiver * 4.0, shiver * 3.0);
    (p.fast, p.firm, p.plant) = (11.0, 0.5, true);
}

/// The crawling are knocked over onto their backs, and fold up there, as they do. The rest have no
/// say in how they come down: see [`super::ends`].
fn fall(p: &mut Pose, foe: &Foe, body: Body, t: f32, high: f32, seed: f32) {
    *p = Pose { fast: 26.0, firm: 0.9, ..p.clone() };
    if body != Body::Crab {
        return;
    }
    /// Seconds in the air, and how high the hop is, in its own height.
    const OVER: f32 = 0.42;
    const HOP: f32 = 0.55;
    let k = (t / OVER).min(1.0);
    let over = smooth(k);
    let side = if (seed * 5.0).sin() > 0.0 { 1.0 } else { -1.0 };
    // It rocks on its shell, less and less.
    let rock = (t * 11.0).sin() * 0.30 * (-(t - OVER).max(0.0) * 3.2).exp() * over;
    p.tip = Vec2::new(rock * 0.4, side * (std::f32::consts::PI * over + rock));
    // Tipped right over, down is up: what lifts it off its feet is taken off again.
    p.shift.y = -high * over + (k * std::f32::consts::PI).sin() * high * HOP * if over < 0.5 { 1.0 } else { -1.0 } * (1.0 - over * (1.0 - over) * 4.0).max(0.0);
    let fold = smooth((t - OVER * 0.6) / 0.75);
    let last = (t * 31.0).sin() * 0.16 * smooth((t - OVER) * 5.0) * (-(t - OVER).max(0.0) * 2.6).exp();
    for (i, m) in [(0, -1.0f32), (1, 1.0)] {
        for n in 0..4 {
            let each = n as f32;
            p.set(LEG[i] + n, 0.0, (each - 1.5) * 0.22 * fold * m, m * (0.9 * over * (1.0 - fold) - 1.25 * fold + last * (each * 1.7 + foe.id as f32).sin()));
        }
        p.set(ARM[i], 0.9 * fold, 0.6 * m * fold, 0.0);
        p.set(ARM[i] + 1, 1.0 * fold + last, 0.0, 0.0);
        p.set(ARM[i] + 2, 0.6 * fold, 0.0, 0.0);
    }
    p.set(JAW, -0.5, 0.0, 0.0);
}

/// Seconds since it began to fall. A guardian takes its time about that.
fn fallen(foe: &Foe, t: f32) -> f32 {
    if foe.kind.is_lord() { t - crate::data::lords::BURST } else { t }
}

/// Caught in the act, each in its own.
fn stone(foe: &Foe, body: Body) -> Pose {
    let mut p = Pose { fast: 70.0, firm: 1.0, ..Pose::default() };
    if !matches!(body, Body::Man | Body::Robe | Body::Hole | Body::Child) {
        return p;
    }
    match (foe.id as usize + (foe.at.x + foe.at.y) as usize) % 4 {
        // Hands over its face.
        0 => {
            p.arms(1.35, -0.28, 2.05, 0.3);
            p.set(HEAD, -0.35, 0.0, 0.0);
            p.set(CHEST, -0.18, 0.0, 0.0);
        }
        // Both hands out.
        1 => {
            p.arms(1.50, -0.06, 0.15, -0.4);
            p.set(WAIST, -0.22, 0.0, 0.0);
            p.set(HEAD, 0.25, 0.0, 0.2);
            p.set(JAW, -0.7, 0.0, 0.0);
        }
        // Caught half way through a step, one arm up.
        2 => {
            p.arm(0, 2.5, 0.0, -0.3, 0.7, 0.5);
            p.arm(1, 0.9, 0.0, 0.2, 1.0, 0.4);
            p.set(CHEST, -0.10, 0.5, 0.0);
            p.set(HEAD, 0.1, -0.5, 0.2);
        }
        _ => {
            p.arm(1, 1.55, 0.0, 0.0, 0.05, 0.0);
            p.arm(0, 0.2, 0.0, -0.2, 0.4, 0.2);
            p.set(HEAD, -0.1, 0.0, -0.5);
        }
    }
    p.leg(0, 0.45, 0.35, 0.0);
    p.leg(1, -0.35, 0.25, 0.0);
    p.plant = true;
    p
}

/// Making itself small.
fn folded(body: Body) -> Pose {
    let mut p = Pose { fast: 20.0, firm: 1.0, plant: true, ..Pose::default() };
    match body {
        Body::Beast | Body::Stag => {
            for a in ARM {
                p.set(a, 0.9, 0.0, 0.0);
                p.set(a + 1, -1.7, 0.0, 0.0);
            }
            for l in LEG {
                p.set(l, 0.9, 0.0, 0.0);
                p.set(l + 1, 0.3, 0.0, 0.0);
                p.set(l + 2, -1.2, 0.0, 0.0);
            }
            p.set(NECK, -0.5, 0.0, 0.0);
            p.set(HEAD, -0.2, 0.0, 0.0);
        }
        Body::Man | Body::Robe | Body::Hole | Body::Child => {
            p.set(WAIST, -0.6, 0.0, 0.0);
            p.set(CHEST, -0.6, 0.0, 0.0);
            p.set(NECK, -0.5, 0.0, 0.0);
            p.arms(1.1, -0.2, 1.4, 0.3);
            p.leg(0, 1.5, 2.3, -0.1);
            p.leg(1, 1.5, 2.3, 0.1);
        }
        Body::Crab => {
            p.plant = false;
            p.shift.y = -0.20;
            for (i, m) in [(0, -1.0f32), (1, 1.0)] {
                p.set(ARM[i], -0.4, 0.9 * m, 0.0);
            }
        }
        _ => p.plant = false,
    }
    p
}

/// Someone of the town, at whatever they do: `near` when there is somebody to look at.
pub fn at_rest(who: Who, now: f32, seed: f32, look: Vec2, talking: bool, asleep: bool) -> Pose {
    let mut p = Pose { fast: 6.0, firm: 0.9, ..Pose::default() };
    let breath = (now * 1.5 + seed).sin();
    if asleep {
        p.tip = Vec2::new(1.5, 0.0);
        p.arms(0.10, 0.10, 0.35, 0.1);
        p.set(CHEST, breath * 0.03, 0.0, 0.0);
        p.set(HEAD, 0.1, 0.35, 0.0);
        p.leg(0, 0.18, 0.3, 0.0);
        return p;
    }
    // The weight goes from one leg to the other, and the rest of them follows it.
    let weigh = ((now * 0.23 + seed).sin() * 2.2).clamp(-1.0, 1.0);
    p.set(HIPS, 0.0, weigh * 0.05, weigh * 0.045);
    p.set(WAIST, -0.03, -weigh * 0.03, -weigh * 0.05);
    p.set(CHEST, -0.06 + breath * 0.022, -weigh * 0.03, -weigh * 0.02);
    p.leg(0, 0.05 + weigh.max(0.0) * 0.16, 0.05 + weigh.max(0.0) * 0.32, -0.05);
    p.leg(1, 0.05 + (-weigh).max(0.0) * 0.16, 0.05 + (-weigh).max(0.0) * 0.32, 0.05);
    p.plant = true;
    let idle = ((now * 0.37 + seed * 2.0).sin() * 1.6).clamp(-1.0, 1.0);
    p.set(NECK, look.y * 0.4 - 0.04, look.x * 0.4 + if look == Vec2::ZERO { idle * 0.25 } else { 0.0 }, 0.0);
    p.set(HEAD, look.y * 0.6 + 0.08 + breath * 0.012, look.x * 0.6 + if look == Vec2::ZERO { idle * 0.25 } else { 0.0 }, idle * 0.05);
    p.arm(0, 0.06 + breath * 0.02, 0.0, -0.07, 0.30, 0.05);
    p.arm(1, 0.08 - breath * 0.02, 0.0, 0.07, 0.34, 0.05);
    match who {
        Who::Bram => p.arm(1, 0.35 + (now * 3.2).sin().max(0.0) * 1.1, 0.0, 0.10, 0.9 + (now * 3.2).sin() * 0.5, 0.2),
        // Hands held together low, and wrung now and then.
        Who::Widow | Who::Sister | Who::Ness | Who::Merrin | Who::Olla => {
            let wring = (now * 1.9 + seed).sin() * ((now * 0.31 + seed).sin()).max(0.0) * 0.16;
            p.arm(0, 0.10, -0.95, -0.05, 1.05 + wring, 0.2 + wring);
            p.arm(1, 0.15, 0.95, 0.05, 1.12 - wring, 0.2 - wring);
        }
        Who::Hesk => p.arm(1, 0.55, 0.0, 0.12, 0.85, 0.2),
        Who::Wren => p.arms(0.10 + (now * 0.9).sin() * 0.08, 0.05, 0.2, 0.0),
        Who::Vex => {
            p.arm(0, 0.12, -1.05, -0.06, 1.35, 0.1);
            p.arm(1, 0.22, 1.05, 0.06, 1.45, 0.1);
        }
        _ => {}
    }
    if talking {
        // Hands help.
        let (a, b) = ((now * 2.3 + seed).sin(), (now * 1.7 + seed * 1.3).sin());
        p.arm(1, 0.45 + a * 0.16, 0.0, 0.10 + b * 0.10, 1.10 + b * 0.30, 0.2 + a * 0.25);
        p.add(HEAD, (now * 3.1).sin() * 0.05, 0.0, b * 0.05);
        p.add(CHEST, 0.0, a * 0.05, 0.0);
        p.set(JAW, -((now * 9.0).sin() * (now * 5.3).sin()).abs() * 0.22, 0.0, 0.0);
    }
    p
}

#[cfg(test)]
mod tests {
    use crate::{client::beings, data::foes::Kind};

    #[test]
    fn every_piece_of_skin_hangs_on_something_whole() {
        for kind in Kind::all() {
            oz_engine::skeleton::check(&beings::made(kind), kind.facts().body);
        }
    }
}
