//! Pictures and timings, for checking a game without somebody there to look. Nothing happens
//! unless it is asked for:
//!
//! * `OPNIX_SHOT=file.png` takes a picture and closes. `OPNIX_FRAMES=40,60,80` says after how many
//!   frames, and may name several; each frame is then a thirtieth of a second of the game, however
//!   long it takes to draw. `40-400` is every one of them, for a film, and `OPNIX_FPS=60` makes each a
//!   sixtieth. With `OPNIX_HEAR=film.wav` what is heard meanwhile is written down, in step with them.
//! * `OPNIX_BENCH=60` times that many frames, prints what was in them and closes. With
//!   `OPNIX_BENCH_WHO=1` it says what weighs most.
//! * `OPNIX_SIZE=1920x1080` is how large the window begins.
//!
//! A game decides what is on the screen by then: see `client/dev.rs` in HUSH for one way.

use crate::warmup::Warmup;
use bevy::{prelude::*, render::view::screenshot::{Screenshot, ScreenshotCaptured}, time::TimeUpdateStrategy};
use std::time::Duration;

/// Frames in a second while pictures are taken, unless `OPNIX_FPS` says otherwise.
const PICTURES_A_SECOND: f64 = 30.0;
/// Frames that are not counted, while the first meshes and shaders come in.
const SETTLE: u32 = 18;

pub struct CapturePlugin;

impl Plugin for CapturePlugin {
    fn build(&self, app: &mut App) {
        if std::env::var_os("OPNIX_SHOT").is_some() {
            app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / pictures_a_second()))).init_resource::<Rolling>().add_systems(Last, shoot);
        }
        if std::env::var_os("OPNIX_BENCH").is_some() {
            app.add_systems(Last, bench);
        }
    }
}

/// How large the window begins: `OPNIX_SIZE=1920x1080`, or a size that suits most.
pub fn window_size() -> (u32, u32) {
    let size = std::env::var("OPNIX_SIZE").ok().and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))));
    size.unwrap_or((1280, 720))
}

/// Saves a screenshot as a plain PPM (no image encoders needed); `path` ends in `.png` for
/// readability and is written as `.ppm` beside it.
pub fn save_ppm(path: String) -> impl FnMut(On<ScreenshotCaptured>) {
    move |shot| {
        let Ok(image) = shot.image.clone().try_into_dynamic() else { return };
        let rgb = image.to_rgb8();
        let mut bytes = format!("P6\n{} {}\n255\n", rgb.width(), rgb.height()).into_bytes();
        bytes.extend_from_slice(rgb.as_raw());
        let _ = std::fs::write(path.replace(".png", ".ppm"), bytes);
    }
}

/// Whether a film is being made just now: from its first picture to its last.
#[derive(Resource, Default)]
pub struct Rolling(pub bool);

/// How many frames of the game make a second while pictures are taken.
pub fn pictures_a_second() -> f64 {
    std::env::var("OPNIX_FPS").ok().and_then(|n| n.parse().ok()).filter(|n: &f64| *n >= 1.0).unwrap_or(PICTURES_A_SECOND)
}

/// `40,60-80`: these frames, in order.
fn frames_asked(text: &str) -> Vec<u32> {
    text.split(',').flat_map(|part| {
        let (from, to) = part.split_once('-').unwrap_or((part, part));
        match (from.trim().parse::<u32>(), to.trim().parse::<u32>()) {
            (Ok(from), Ok(to)) => from..to.saturating_add(1),
            _ => 0..0,
        }
    }).collect()
}

/// Pictures, and then out.
fn shoot(mut commands: Commands, warmup: Res<Warmup>, mut rolling: ResMut<Rolling>, mut t: Local<u32>, mut exit: MessageWriter<AppExit>) {
    let Ok(path) = std::env::var("OPNIX_SHOT") else { return };
    // Counted in frames: each is a thirtieth of a second, however long it takes to draw.
    let frames = frames_asked(&std::env::var("OPNIX_FRAMES").unwrap_or_else(|_| "40".into()));
    // Nothing is taken before there is something to see.
    if frames.contains(&(*t + 1)) && !warmup.is_done() {
        return;
    }
    *t += 1;
    rolling.0 = frames.iter().min().is_some_and(|f| t.ge(f)) && frames.iter().max().is_some_and(|f| t.le(f));
    if let Some(n) = frames.iter().position(|f| f == &*t) {
        let path = if n == 0 { path } else { path.replace(".png", &format!("_{n}.png")) };
        commands.spawn(Screenshot::primary_window()).observe(save_ppm(path));
    }
    if *t > frames.iter().max().copied().unwrap_or(0) + 8 {
        exit.write(AppExit::Success);
    }
}

/// How long so many frames take once things have settled, what is in them, and then out.
fn bench(time: Res<Time<Real>>, meshes: Res<Assets<Mesh>>, all: Query<(&Mesh3d, &ViewVisibility)>, whose: Query<(&Mesh3d, &ViewVisibility, Option<&crate::lod::AtMost>, Option<&crate::lod::Reach>, Has<crate::lod::AsItIs>)>, lights: Query<&PointLight>, works: Res<crate::lod::Works>, warmup: Res<Warmup>, worth: Res<crate::pace::Worth>, mut n: Local<(u32, f32, Vec<f32>)>, mut exit: MessageWriter<AppExit>) {
    let Some(many) = std::env::var("OPNIX_BENCH").ok().and_then(|n| n.parse::<u32>().ok()) else { return };
    if warmup.is_done() && (n.0 < SETTLE / 2 || !works.busy()) {
        n.0 += 1;
    }
    if n.0 <= SETTLE {
        return;
    }
    n.1 += time.delta_secs();
    n.2.push(time.delta_secs() * 1000.0);
    if n.0 < SETTLE + many {
        return;
    }
    let tris = |m: &Mesh3d| meshes.get(&m.0).map_or(0, |m| m.try_indices().map_or(0, |i| i.len()) / 3);
    let (mut every, mut seen, mut calls) = (0, 0, 0);
    for (m, v) in &all {
        every += tris(m);
        if v.get() {
            seen += tris(m);
            calls += 1;
        }
    }
    if std::env::var_os("OPNIX_BENCH_WHO").is_some() {
        // Each sort of thing: how coarse it may get, how far it is seen, and whether it changes at all.
        let mut sorts: std::collections::BTreeMap<String, (usize, usize)> = std::collections::BTreeMap::new();
        for (m, _, most, reach, as_it_is) in whose.iter().filter(|w| w.1.get()) {
            let e = sorts.entry(format!("most {:?}, reach {:?}, as it is {as_it_is}", most.map(|m| m.0), reach.map(|r| r.0))).or_default();
            *e = (e.0 + 1, e.1 + tris(m));
        }
        for (sort, (many, all)) in sorts {
            println!("  {sort}: {many} meshes, {}k", all / 1000);
        }
        // What weighs most, by how large it is and how often it is there.
        let mut by: std::collections::HashMap<_, (usize, usize, Vec3)> = std::collections::HashMap::new();
        for (m, _) in all.iter().filter(|(_, v)| v.get()) {
            let e = by.entry(m.0.id()).or_insert((0, tris(m), meshes.get(&m.0).and_then(bevy::camera::primitives::MeshAabb::get_aabb).map_or(Vec3::ZERO, |a| a.half_extents.into())));
            e.0 += 1;
        }
        let mut by: Vec<_> = by.into_values().collect();
        by.sort_by_key(|b| std::cmp::Reverse(b.0 * b.1));
        for (many, each, half) in by.into_iter().take(16) {
            println!("  {}k: {many} of {each}, {half:.1}", many * each / 1000);
        }
    }
    n.2.sort_by(f32::total_cmp);
    println!("BENCH detail {} {:.1} ms a frame, {:.1} middling; {calls} of {} meshes drawn, {}k of {}k triangles, {} lights lit", worth.level, n.1 / many as f32 * 1000.0, n.2[many as usize / 2], all.iter().len(), seen / 1000, every / 1000, lights.iter().filter(|l| l.intensity > 0.0).count());
    exit.write(AppExit::Success);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_asked_for_one_by_one_or_by_the_run() {
        assert_eq!(frames_asked("4,7-9, 12"), [4, 7, 8, 9, 12]);
        assert!(frames_asked("soon").is_empty());
    }
}
