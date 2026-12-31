//! `GAPWORKS_SHOTS=folder gapworks [level...]`: photographs winning machines at work, one
//! picture for each level, and leaves. For checking looks without playing.

use crate::{play::Snap, scene::{self, Bench, Kit, Moves, Quality, Ready, Stage}, scenery};
use bevy::{app::AppExit, prelude::*, render::view::screenshot::{Screenshot, ScreenshotCaptured}};
use oz_brick::{level::Sport, levels, proven, sim::Sim};

/// Quiet frames to wait for before each picture.
const CALM: u32 = 3;

#[derive(Resource)]
struct Album {
    folder: String,
    levels: Vec<usize>,
    at: usize,
    wait: u32,
    taken: bool,
    snap: Snap,
    from: Vec3,
}

pub fn wanted() -> Option<String> {
    std::env::var("GAPWORKS_SHOTS").ok()
}

pub fn plugin(app: &mut App) {
    let Some(folder) = wanted() else { return };
    let mut picks: Vec<usize> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    if picks.is_empty() { picks = (0..14).map(|p| p * 5 + 1).collect() }
    // GAPWORKS_EYE="x,y,z": where the camera is, seen from the machine.
    let from = std::env::var("GAPWORKS_EYE").ok().and_then(|s| { let v: Vec<f32> = s.split(',').filter_map(|f| f.trim().parse().ok()).collect(); (v.len() == 3).then(|| vec3(v[0], v[1], v[2])) }).unwrap_or(vec3(-46.0, 27.0, 50.0));
    app.insert_resource(Album { folder, levels: picks, at: 0, wait: 0, taken: false, snap: Snap::default(), from }).add_systems(Update, shoot);
}

/// The first recorded winner, part of the way.
fn moment(n: usize) -> (Vec<oz_brick::build::Build>, Snap) {
    if !matches!(levels::number(n).sport, Sport::Cross | Sport::Battle) {
        // GAPWORKS_AT: seconds into the game.
        let seconds = std::env::var("GAPWORKS_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(5.0_f32);
        let sim = oz_brick::racers::contest(levels::number(n), 6, seconds);
        let mut builds: Vec<oz_brick::build::Build> = sim.machines.iter().map(|m| m.build.clone()).collect();
        for (i, b) in builds.iter_mut().enumerate() { if sim.sport() == Sport::Football { crate::game::shirt(b, i) } else { crate::game::dress(b, i as u64) } }
        // GAPWORKS_WIDE: from above, everything.
        let wide = std::env::var("GAPWORKS_WIDE").is_ok();
        let focus = if wide { vec![levels::number(n).start] } else { sim.receiver_at(0).into_iter().collect() };
        return (builds, Snap { focus, ..Snap::of(&sim) });
    }
    if levels::number(n).ring > 0.0 {
        // Four of the ready-made robots, about to meet.
        let sim = oz_brick::fighters::duel(levels::number(n), &[n % 12, (n + 1) % 12, (n + 3) % 12, (n + 9) % 12], 1.4);
        let mut builds: Vec<oz_brick::build::Build> = sim.machines.iter().map(|m| m.build.clone()).collect();
        for (i, b) in builds.iter_mut().enumerate() { crate::game::dress(b, i as u64) }
        return (builds, Snap { focus: vec![levels::number(n).start], ..Snap::of(&sim) });
    }
    let level = levels::number(n);
    if let Some(a) = n.checked_sub(levels::puzzles::FIRST).and_then(|i| levels::puzzles::answers().into_iter().find(|a| a.puzzle == i)) {
        // GAPWORKS_AT: seconds into the attempt.
        let seconds = std::env::var("GAPWORKS_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(2.0_f32);
        let mut build = (a.build)();
        crate::game::dress(&mut build, n as u64 * 7 + 3);
        let mut sim = Sim::new(level.clone());
        let m = sim.add_machine(build.clone(), 0.0);
        while sim.time < seconds {
            sim.machines[m].pad = if sim.time < 0.33 { default() } else { (a.drive)(&sim, m) };
            sim.step();
        }
        return (vec![build], Snap::of(&sim));
    }
    let (_, design, style) = proven::all().into_iter().rfind(|w| w.0 as usize == n).expect("a winner");
    let mut build = design.build(n as u8);
    crate::game::dress(&mut build, n as u64 * 7 + 3);
    let mut sim = Sim::new(level.clone());
    let m = sim.add_machine(build.clone(), 0.0);
    // GAPWORKS_AT: how far along, 0 to 1.
    let part = std::env::var("GAPWORKS_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(0.22_f32);
    for t in 0..60 * 200 {
        if sim.receiver_at(m).is_some_and(|p| p.x > level.goal.lo.x * part) { break }
        sim.machines[m].pad = if t < 20 { default() } else { design.pad(style, &sim, m) };
        sim.step();
    }
    (vec![build], Snap::of(&sim))
}

#[allow(clippy::too_many_arguments)]
fn shoot(
    mut commands: Commands, mut album: ResMut<Album>, mut kit: ResMut<Kit>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>,
    old: Query<Entity, With<Stage>>, mut moving: Query<(&Moves, &mut Transform)>, mut exit: MessageWriter<AppExit>, ready: Res<Ready>,
) {
    let Some(n) = album.levels.get(album.at).copied() else {
        album.wait += 1;
        if album.wait > 6 { exit.write(AppExit::Success); }
        return;
    };
    let mut b = Bench { meshes: &mut meshes, materials: &mut materials, images: &mut images };
    if album.wait == 0 {
        for e in &old { commands.entity(e).despawn() }
        let level = levels::number(n);
        let (builds, snap) = moment(n);
        scene::stage(&mut commands, &mut kit, &mut b, level, n as u32);
        for (i, build) in builds.iter().enumerate() { scene::machine(&mut commands, &mut kit, &mut b, build, i); }
        let focus = snap.focus[0];
        let at = focus + album.from;
        let look = focus + vec3(12.0, 0.0, -8.0);
        let eye = scene::eye(&mut b, &scenery::mood(level.place), Quality { bloom: 1.0, miniature: 1.0 }, at.distance(focus));
        commands.spawn((Stage, Camera3d::default(), Projection::Perspective(PerspectiveProjection { fov: 0.78, near: 0.5, far: 5000.0, ..default() }), Transform::from_translation(at).looking_at(look, Vec3::Y), eye));
        album.snap = snap;
    }
    scene::follow(&album.snap, &mut moving);
    album.wait += 1;
    if !album.taken && album.wait > 5 && ready.calm() >= CALM {
        (album.taken, album.wait) = (true, 6);
        let path = format!("{}/level{n:02}.ppm", album.folder);
        commands.spawn(Screenshot::primary_window()).observe(move |shot: On<ScreenshotCaptured>| {
            let Ok(image) = shot.event().image.clone().try_into_dynamic() else { return };
            let rgb = image.to_rgb8();
            let mut out = format!("P6 {} {} 255\n", rgb.width(), rgb.height()).into_bytes();
            out.extend_from_slice(rgb.as_raw());
            if let Err(e) = std::fs::write(&path, out) { error!("{path}: {e}") }
        });
    }
    // GAPWORKS_STAY: looks at the first one for good (for measuring).
    if album.taken && album.wait > 9 && std::env::var_os("GAPWORKS_STAY").is_none() {
        album.at += 1;
        album.taken = false;
        album.wait = 0;
    }
}
