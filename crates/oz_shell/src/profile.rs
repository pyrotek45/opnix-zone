//! Where a frame's time goes, in any game: `cargo run --release -p opnix_zone --features profile
//! -- slipstone` with `OPNIX_PROFILE=5` prints, every five seconds, what each system, render pass
//! and wait took of each frame. `OPNIX_PROFILE_TOP=n` prints only the first n of them.
//!
//! The first line also says what all processors together spent on a frame. Without a graphics
//! card (lavapipe) that is the number to compare: it counts the drawing too, and hardly minds
//! what else the computer is doing.
//!
//! Bevy marks these for itself when it is built with `trace`; this adds them up, so nothing
//! else has to be installed. Times are of the wall clock, and systems run beside one another:
//! they do not add up to a frame.

use bevy::{log::{BoxedLayer, LogPlugin, tracing::{Subscriber, field::{Field, Visit}, span::{Attributes, Id}}, tracing_subscriber::{Layer, layer::Context, registry::LookupSpan}}, prelude::*};
use std::{cell::RefCell, collections::HashMap, sync::{Mutex, OnceLock}, time::Instant};

/// What it is called; how often it ran, and for how long in all and at worst.
static SPENT: Mutex<Option<HashMap<String, (u32, f64, f64)>>> = Mutex::new(None);

thread_local! {
    static OPEN: RefCell<Vec<(u64, Instant)>> = const { RefCell::new(Vec::new()) };
}

struct Named(String);

#[derive(Default)]
struct Name(String);

impl Visit for Name {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "name" {
            self.0 = value.into();
        }
    }
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "name" {
            self.0 = format!("{value:?}");
        }
    }
}

struct Clock;

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Clock {
    fn on_new_span(&self, a: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        let mut name = Name::default();
        a.record(&mut name);
        if let Some(span) = ctx.span(id) {
            span.extensions_mut().insert(Named(format!("{} {}", span.name(), name.0)));
        }
    }
    fn on_enter(&self, id: &Id, _: Context<'_, S>) {
        OPEN.with_borrow_mut(|o| o.push((id.into_u64(), Instant::now())));
    }
    fn on_exit(&self, id: &Id, ctx: Context<'_, S>) {
        let Some(began) = OPEN.with_borrow_mut(|o| o.iter().rposition(|(n, _)| *n == id.into_u64()).map(|i| o.remove(i).1)) else { return };
        let took = began.elapsed().as_secs_f64() * 1000.0;
        let Some(span) = ctx.span(id) else { return };
        let ext = span.extensions();
        let (Some(name), Ok(mut all)) = (ext.get::<Named>(), SPENT.lock()) else { return };
        let all = all.get_or_insert_default();
        if !all.contains_key(&name.0) {
            all.insert(name.0.clone(), default());
        }
        if let Some(e) = all.get_mut(&name.0) {
            *e = (e.0 + 1, e.1 + took, e.2.max(took));
        }
    }
}

/// What the game itself wants to hear of the log.
static GAMES_OWN: OnceLock<fn(&mut App) -> Option<BoxedLayer>> = OnceLock::new();

/// The same log, with the profiler listening too.
pub(crate) fn listen(log: LogPlugin) -> LogPlugin {
    let _ = GAMES_OWN.set(log.custom_layer);
    LogPlugin { custom_layer: |app| {
        let both: Vec<BoxedLayer> = [GAMES_OWN.get().and_then(|own| own(app)), layer(app)].into_iter().flatten().collect();
        (!both.is_empty()).then(|| Box::new(both) as BoxedLayer)
    }, ..log }
}

/// Milliseconds all processors together have spent on this program so far (nought where the
/// system does not say).
pub fn work() -> f32 {
    /// Linux counts in hundredths of a second.
    const TICK_MS: f32 = 10.0;
    /// Where the time spent in the program and in the system for it are, after the name.
    const USER_TIME: usize = 11;
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let after = stat.rsplit(')').next().unwrap_or_default();
    after.split_whitespace().skip(USER_TIME).take(2).filter_map(|n| n.parse::<f32>().ok()).sum::<f32>() * TICK_MS
}

fn layer(app: &mut App) -> Option<BoxedLayer> {
    let every: f32 = std::env::var("OPNIX_PROFILE").ok()?.parse().ok()?;
    // `OPNIX_ONE=Update,PostUpdate`: those schedules on one thread, to see what sharing them costs.
    let one = std::env::var("OPNIX_ONE").unwrap_or_default();
    let top: usize = std::env::var("OPNIX_PROFILE_TOP").ok().and_then(|n| n.parse().ok()).unwrap_or(70);
    app.add_systems(Startup, move |mut all: ResMut<Schedules>| {
        for (label, schedule) in all.iter_mut() {
            if one.split(',').any(|o| format!("{label:?}") == o) {
                schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
            }
        }
    });
    app.add_systems(Last, move |mut gpu: ResMut<bevy::diagnostic::DiagnosticsStore>, mut since: Local<Option<(Instant, f32, u32)>>| {
        // (Not Bevy's clock: a script that takes pictures sets that as it likes.)
        let (began, worked, frames) = since.get_or_insert_with(|| (Instant::now(), work(), 0));
        *frames += 1;
        let secs = began.elapsed().as_secs_f32();
        if secs < every {
            return;
        }
        let (frames, worked) = (*frames, work() - *worked);
        *since = None;
        let mut all: Vec<_> = SPENT.lock().ok().and_then(|mut s| s.take()).unwrap_or_default().into_iter().collect();
        all.sort_by(|a, b| b.1.1.total_cmp(&a.1.1));
        println!("PROFILE {frames} frames, {:.2} ms each, {:.2} ms of work", secs * 1000.0 / frames as f32, worked / frames as f32);
        let mut passes: Vec<_> = gpu.iter().filter(|d| d.path().as_str().ends_with("elapsed_gpu") && d.measurement().is_some_and(|m| m.time.elapsed().as_secs_f32() < 1.0)).filter_map(|d| Some((d.average()?, d.path().to_string()))).collect();
        gpu.iter_mut().for_each(bevy::diagnostic::Diagnostic::clear_history);
        passes.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (took, name) in passes.into_iter().take(14) {
            println!("PROFILE {took:8.3} ms on the graphics card  {name}");
        }
        for (name, (runs, took, worst)) in all.into_iter().take(top) {
            println!("PROFILE {:8.3} ms {worst:8.2} worst {:6.1}x  {name}", took / f64::from(frames), f64::from(runs) / f64::from(frames));
        }
    });
    Some(Box::new(Clock))
}
