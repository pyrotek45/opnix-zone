//! Optional wall-time profiling of the headless simulation schedule.
//!
//! Set OZ_SIM_PROFILE=1 before starting a client, server or simulation test.

use crate::{SimSet, state::MatchPhase};
use bevy::prelude::*;
use std::time::{Duration, Instant};

const WINDOW: usize = 240;
const NAMES: [&str; 5] = ["receive + movement", "orders", "logic", "resolve", "send"];

#[derive(Resource)]
struct Samples {
    last: Instant,
    durations: [Duration; NAMES.len()],
    frames: Vec<[Duration; NAMES.len()]>,
}

pub(crate) fn install(app: &mut App) {
    if !std::env::var_os("OZ_SIM_PROFILE").is_some_and(|value| value == "1") {
        return;
    }
    app.insert_resource(Samples { last: Instant::now(), durations: [Duration::ZERO; NAMES.len()], frames: Vec::with_capacity(WINDOW) })
        .add_systems(
            Update,
            (
                begin.after(crate::session::start_pending_match).before(SimSet::Receive),
                end::<0>.after(SimSet::Receive).after(crate::player::move_players).before(SimSet::Orders),
                end::<1>.after(SimSet::Orders).before(SimSet::Logic),
                end::<2>.after(SimSet::Logic).before(SimSet::Resolve),
                end::<3>.after(SimSet::Resolve).before(SimSet::Send),
                end::<4>.after(SimSet::Send).before(report),
                report,
            ).run_if(in_state(MatchPhase::Active)),
        );
}

fn begin(mut samples: ResMut<Samples>) {
    samples.last = Instant::now();
}

fn end<const STAGE: usize>(mut samples: ResMut<Samples>) {
    let now = Instant::now();
    samples.durations[STAGE] = now.saturating_duration_since(samples.last);
    samples.last = now;
}

fn report(mut samples: ResMut<Samples>) {
    let frame = samples.durations;
    samples.frames.push(frame);
    if samples.frames.len() < WINDOW {
        return;
    }
    let show = |name: &str, mut durations: Vec<Duration>| {
        durations.sort_unstable();
        let ms = |p| durations[(WINDOW * p as usize).div_ceil(100) - 1].as_secs_f64() * 1000.0;
        eprintln!("simulation {name}: p50 {:.3} ms  p95 {:.3} ms  p99 {:.3} ms", ms(50), ms(95), ms(99));
    };
    show("total", samples.frames.iter().map(|frame| frame.iter().sum()).collect());
    for (stage, name) in NAMES.iter().enumerate() {
        show(name, samples.frames.iter().map(|frame| frame[stage]).collect());
    }
    samples.frames.clear();
}
