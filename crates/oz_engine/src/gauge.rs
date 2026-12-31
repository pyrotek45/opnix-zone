//! How fast the game runs, and what holds it up: the processor, the thread that draws, or the
//! graphics card. Costs next to nothing, so it can always be there: for a game to go by, for the
//! player to look at, and in a file for whoever has to find out why it is slow on another machine.

use bevy::{
    diagnostic::DiagnosticsStore,
    prelude::*,
    render::{Render, RenderApp, RenderSystems, diagnostic::RenderDiagnosticsPlugin, view::window::prepare_windows},
};
use std::{sync::{Arc, atomic::{AtomicU32, Ordering::Relaxed}}, time::Instant};

pub struct GaugePlugin;

/// Of the last second or so, in thousandths of a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// Pictures a second.
    pub rate: f32,
    /// The longest frame, and how many took more than twice as long as the usual one.
    pub worst: f32,
    pub hitches: u32,
    /// How long the game itself was busy with a frame, and the thread that hands it to the card.
    pub game: f32,
    pub draw: f32,
    /// How long the card was. None if it does not tell.
    pub card: Option<f32>,
}

impl Reading {
    /// What takes longest: that is what has to become less.
    pub fn slowest(&self) -> &'static str {
        let card = self.card.unwrap_or(0.0);
        if self.rate > 57.0 { "NOTHING" } else if card >= self.game && card >= self.draw && card > 12.0 { "GRAPHICS CARD" } else if self.game >= self.draw && self.game > 12.0 { "GAME" } else if self.draw > 12.0 { "DRAWING" } else if self.card.is_none() { "GRAPHICS CARD OR SCREEN" } else { "SCREEN" }
    }
}

/// Written by the thread that draws, in millionths of a second.
#[derive(Resource, Clone, Default)]
struct Drawn(Arc<AtomicU32>);

#[derive(Resource, Default)]
struct Times { began: Option<Instant>, waits: Option<Instant>, waited: f32 }

#[derive(Resource, Default)]
pub struct Gauge {
    pub now: Reading,
    /// Goes up with every new reading.
    pub turn: u32,
    /// How long the card was busy with the last frame it told of, in seconds.
    pub card: Option<f32>,
    drawn: Drawn,
    began: Option<Instant>,
    frames: Vec<f32>,
    sums: [f32; 4],
}

/// How long is looked at for one reading, in seconds.
const EVERY: f32 = 1.0;

impl Plugin for GaugePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<RenderDiagnosticsPlugin>() {
            app.add_plugins(RenderDiagnosticsPlugin);
        }
        let drawn = Drawn::default();
        app.insert_resource(Gauge { drawn: drawn.clone(), ..default() }).add_systems(First, begin).add_systems(Last, end);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(drawn).init_resource::<Times>().add_systems(Render, (
                (|mut t: ResMut<Times>| (t.began, t.waited) = (Some(Instant::now()), 0.0)).before(RenderSystems::ExtractCommands),
                // (Waiting for the screen to take a picture is not work.)
                (|mut t: ResMut<Times>| t.waits = Some(Instant::now())).before(prepare_windows).after(RenderSystems::ExtractCommands),
                (|mut t: ResMut<Times>| t.waited = t.waits.map_or(0.0, |w| w.elapsed().as_secs_f32())).after(prepare_windows).before(RenderSystems::PrepareBindGroups),
                (|t: Res<Times>, d: Res<Drawn>| if let Some(b) = t.began { d.0.store(((b.elapsed().as_secs_f32() - t.waited).max(0.0) * 1e6) as u32, Relaxed) }).after(RenderSystems::PostCleanup),
            ));
        }
    }
}

fn begin(mut g: ResMut<Gauge>, told: Option<Res<DiagnosticsStore>>) {
    let now = Instant::now();
    let card = told.and_then(|t| crate::pace::card_time(&t));
    if let Some(dt) = g.began.replace(now).map(|b| (now - b).as_secs_f32()) {
        g.frames.push(dt);
        g.card = card;
        let drawn = g.drawn.0.load(Relaxed) as f32 / 1000.0;
        g.sums[1] += drawn;
        if let Some(c) = card { g.sums[2] += c * 1000.0; g.sums[3] += 1.0 }
    }
    if g.frames.iter().sum::<f32>() < EVERY {
        return;
    }
    let mut all = std::mem::take(&mut g.frames);
    let (n, secs) = (all.len() as f32, all.iter().sum::<f32>());
    all.sort_by(f32::total_cmp);
    let usual = all[all.len() / 2];
    let [game, draw, card, told] = std::mem::take(&mut g.sums);
    g.now = Reading { rate: n / secs, worst: all.last().map_or(0.0, |w| w * 1000.0), hitches: all.iter().filter(|f| **f > usual * 2.0).count() as u32, game: game / n, draw: draw / n, card: (told > 0.0).then(|| card / told) };
    g.turn += 1;
}

fn end(mut g: ResMut<Gauge>) {
    if let Some(b) = g.began {
        g.sums[0] += b.elapsed().as_secs_f32() * 1000.0;
    }
}
