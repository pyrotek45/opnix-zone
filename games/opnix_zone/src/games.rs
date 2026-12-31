//! The games on the shelf. Adding one is one entry here, with a function that builds its
//! little scene from the game's own models.

use crate::props::{Motion, Props};
use bevy::prelude::*;
use oz_arcade::{easel::Easel, speaker::clip};
use oz_core::{
    kit::gun,
    model::{BlockModel, Paint},
    synth::{self, Sfx, Space},
};
use slipstone::{
    geometry,
    level::{Kind, Piece, Skin},
    sound::Fx,
};
use std::f32::consts::{PI, TAU};

pub struct Game {
    /// On the command line and in settings.
    pub id: &'static str,
    pub title: &'static str,
    pub blurb: &'static str,
    /// How many can play, and how.
    pub players: &'static str,
    /// Its light, and its color in the menu (sRGB).
    pub accent: [f32; 3],
    /// Runs the game until it is left.
    pub play: fn(),
    pub serve: Option<fn()>,
    /// Builds its scene, about six metres across, standing on `y = 0` and facing `+Z`.
    pub scene: fn(&mut Props, Entity),
    /// The sound of picking it, a WAV file.
    pub call: fn() -> Vec<u8>,
}

pub const GAMES: &[Game] = &[
    Game {
        id: "iron_town",
        title: "IRON TOWN",
        blurb: "Robot firefights: versus, horde, extraction and a battlefield with tanks and jets.",
        players: "SOLO WITH BOTS OR UP TO 6V6 ONLINE",
        accent: [0.25, 0.85, 0.80],
        play: iron_town::client::run,
        serve: Some(serve_iron_town),
        scene: iron_town,
        call: || synth::render_in(Sfx::Reload, 0, Space::Open).wav(),
    },
    Game {
        id: "slipstone",
        title: "SLIPSTONE",
        blurb: "Marble racing against the clock, with endless runs and a level editor.",
        players: "SOLO, 2 TO 4 ON ONE SCREEN, OR ROOMS OF 8 ONLINE",
        accent: [0.55, 0.50, 1.0],
        play: slipstone::app::run,
        serve: None,
        scene: slipstone,
        call: || slipstone::sound::clip(Fx::Go),
    },
    Game {
        id: "nightpatch",
        title: "NIGHTPATCH",
        blurb: "A music studio to build, patch and play in together, with synths, racks and tape.",
        players: "SOLO, OR UP TO 8 IN ONE STUDIO ONLINE",
        accent: [1.0, 0.66, 0.35],
        play: nightpatch::app::run,
        serve: None,
        scene: nightpatch,
        call: nightpatch::showcase::call,
    },
    Game {
        id: "reflex",
        title: "REFLEX",
        blurb: "Eighteen keepers of light, and all you have is a mirror. Send it back.",
        players: "SOLO, OR ROOMS OF 4 ONLINE",
        accent: [1.0, 0.78, 0.30],
        play: reflex::run,
        serve: None,
        scene: reflex,
        call: || clip(&reflex::heard::SOUNDS[reflex::heard::S::PARRY as usize]),
    },
    Game {
        id: "ledge",
        title: "LEDGE",
        blurb: "A robot late for work, over the roofs. Races, runs together, and a deadline behind you.",
        players: "SOLO, OR ROOMS OF 8 ONLINE",
        accent: [1.0, 0.45, 0.40],
        play: ledge::run,
        serve: None,
        scene: ledge,
        call: || clip(&ledge::heard::SOUNDS[ledge::heard::S::GO as usize]),
    },
    Game {
        id: "starbreak",
        title: "STARBREAK",
        blurb: "Ten skies and ten bosses between you and the star. Bring friends.",
        players: "SOLO, OR ROOMS OF 4 ONLINE",
        accent: [0.35, 0.80, 1.0],
        play: starbreak::run,
        serve: None,
        scene: starbreak,
        call: || clip(&starbreak::heard::SOUNDS[starbreak::heard::S::PULSE as usize]),
    },
    Game {
        id: "faultline",
        title: "FAULTLINE",
        blurb: "Five peoples at a crack in the world. Build, scout and strike: real-time strategy.",
        players: "SOLO, OR UP TO 6 ONLINE: AGAINST EACH OTHER OR TOGETHER",
        accent: [1.0, 0.62, 0.22],
        play: faultline::run,
        serve: None,
        scene: faultline,
        call: || clip(&faultline::heard::SOUNDS[faultline::heard::S::BUILT_ANVIL as usize]),
    },
    Game {
        id: "ripcord",
        title: "RIPCORD",
        blurb: "A town that settles everything with spinning tops. Win parts from its people, build your own, make a name.",
        players: "SOLO, OR UP TO 8 IN ONE TOWN ONLINE",
        accent: [1.0, 0.42, 0.16],
        play: ripcord::run,
        serve: None,
        scene: ripcord,
        call: || clip(&ripcord::heard::SOUNDS[ripcord::heard::S::PERFECT as usize]),
    },
    Game {
        id: "hush",
        title: "HUSH",
        blurb: "A town that does not dream, and a stair under its well. Swords, spells and things that listen.",
        players: "SOLO, OR UP TO 4 TOGETHER ONLINE",
        accent: [0.95, 0.52, 0.22],
        play: hush::client::run,
        serve: None,
        scene: hush,
        call: hush::client::cover::call,
    },
    Game {
        id: "coldstart",
        title: "COLD START",
        blurb: "The sun is out and so are they. Loot, drive, board it up, and last till morning.",
        players: "SOLO, OR UP TO 4 TOGETHER ONLINE",
        accent: [1.0, 0.42, 0.20],
        play: coldstart::client::run,
        serve: None,
        scene: coldstart,
        call: coldstart::client::cover::call,
    },
    Game {
        id: "gapworks",
        title: "GAPWORKS",
        blurb: "Build a machine from bricks and motors, and drive it over the gap.",
        players: "SOLO, OR UP TO 8 ONLINE: RACES, BATTLES, PUZZLES",
        accent: [1.0, 0.80, 0.16],
        play: gapworks::run,
        serve: None,
        scene: gapworks,
        call: gapworks::shelf::call,
    },
    Game {
        id: "gos-engine",
        title: "GOS-ENGINE",
        blurb: "The engine to make your own games: models, scripts, sounds and songs. Then play them with friends.",
        players: "MAKE ALONE, PLAY TOGETHER ONLINE OR ON ONE SCREEN",
        accent: [1.0, 0.54, 0.19],
        play: gos_engine::run,
        serve: None,
        scene: workbench,
        call: gos_engine::shelf::call,
    },
    Game {
        id: "sluice",
        title: "SLUICE",
        blurb: "Not a game: a room for sharing files with friends, straight from computer to computer.",
        players: "SEND A CODE, DROP IN FILES, CHAT",
        accent: [0.20, 0.80, 1.0],
        play: sluice::run,
        serve: None,
        scene: sluice,
        call: || sluice::sound::clip(sluice::sound::Fx::Done),
    },
];

fn serve_iron_town() {
    use bevy::{log::LogPlugin, state::app::StatesPlugin};
    iron_town::server::run(|app, runner| {
        app.add_plugins((MinimalPlugins.set(runner), LogPlugin::default(), StatesPlugin));
    });
}

/// Two robots holding a street corner at night, under a lamp.
fn iron_town(props: &mut Props, root: Entity) {
    let mut street = BlockModel::new()
        .cylinder(Paint::Dark, [0.0, 0.05, 0.0], [5.9, 0.1, 5.9])
        .cube(Paint::Concrete, [0.0, 0.14, -1.35], [4.2, 0.12, 1.5])
        // A corner of a building with a lit window.
        .cube(Paint::Brick, [-0.95, 1.4, -1.75], [2.0, 2.5, 0.3])
        .cube(Paint::Slate, [-0.95, 2.7, -1.75], [2.15, 0.14, 0.42])
        .cube(Paint::Cream, [-1.25, 1.5, -1.59], [0.92, 0.92, 0.04])
        .cube(Paint::Glow, [-1.25, 1.5, -1.565], [0.76, 0.76, 0.03])
        .cube(Paint::Cream, [-1.25, 1.5, -1.54], [0.05, 0.8, 0.03])
        .cube(Paint::Cream, [-1.25, 1.5, -1.54], [0.8, 0.05, 0.03])
        .cube(Paint::Red, [-0.3, 2.2, -1.57], [0.5, 0.09, 0.05])
        // Something to hide behind, and the lamp.
        .cube(Paint::Concrete, [-1.35, 0.45, 0.75], [1.5, 0.7, 0.3])
        .cube(Paint::Rust, [-1.35, 0.83, 0.75], [1.56, 0.07, 0.36])
        .cylinder(Paint::Iron, [1.85, 1.45, -1.0], [0.1, 2.7, 0.1])
        .segment(Paint::Iron, [1.85, 2.78, -1.0], [1.2, 2.86, -0.6], 0.07)
        .cube(Paint::Spark, [1.16, 2.81, -0.57], [0.3, 0.05, 0.2]);
    for z in [-0.35, 0.7, 1.75] {
        street = street.cube(Paint::Mustard, [0.35, 0.105, z], [0.1, 0.012, 0.6]);
    }
    props.model(root, &street, Transform::IDENTITY);
    let guns = oz_core::kit::standard_guns();
    let mut rig = |team: u8, gun: usize, at: Vec3, yaw: f32, crouched: bool| {
        let gun = guns.get(gun).map(|def| oz_core::arsenal::assemble(def, &[0; oz_core::arsenal::SLOT_COUNT]));
        props.robot(root, team, gun.as_ref(), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), crouched);
    };
    rig(0, gun::SMG, Vec3::new(0.75, 0.1, 0.35), PI - 0.45, false);
    rig(1, gun::PDW, Vec3::new(-1.35, 0.1, 0.15), PI + 0.35, true);
    props.model(root, &oz_client::props::car_model(Paint::Coral), Transform::from_xyz(1.75, 0.1, 1.15).with_scale(Vec3::splat(0.42)).with_rotation(Quat::from_rotation_y(0.5)));
    props.lamp(root, Vec3::new(1.16, 2.6, -0.5), Vec3::new(1.0, 0.82, 0.55), 160_000.0);
    props.lamp(root, Vec3::new(-1.25, 1.5, -1.0), Vec3::new(1.0, 0.68, 0.32), 40_000.0);
}

/// Marbles chasing each other round a banked ring, with the best one of all in the middle.
fn slipstone(props: &mut Props, root: Entity) {
    /// Metres, and the ring's size on the shelf.
    const RADIUS: f32 = 3.0;
    const SIZE: f32 = 0.70;
    const TILT: f32 = 14.0;
    let ring = props.commands.spawn((Transform::from_xyz(0.0, 0.75, 0.0).with_scale(Vec3::splat(SIZE)), Visibility::default(), ChildOf(root))).id();
    let mut piece = Piece::new(Kind::Bend, IVec3::ZERO);
    piece.skin = Skin::Glass;
    piece.p[..5].copy_from_slice(&[(RADIUS * 2.0) as i16, 4, TILT as i16, 0, 0]);
    // Turning left from the origin: the middle of the circle is a radius to the left.
    let middle = Vec3::NEG_X * RADIUS;
    for _ in 0..4 {
        for patch in geometry::build(&piece) {
            // (Already where its piece is on the course.)
            props.track(ring, patch, Transform::from_translation(-middle));
        }
        (piece.at, piece.rot) = geometry::exit(&piece);
    }
    for (k, design) in [16, 0, 24].into_iter().enumerate() {
        let marble = props.marble(ring, design, 0.72);
        props.commands.entity(marble).insert(Motion::Roll { round: RADIUS, height: 0.37, radius: 0.36, speed: 3.4, start: k as f32 * TAU / 3.0 });
    }
    let prize = props.marble(root, 20, 1.9);
    props.commands.entity(prize).insert((Transform::from_xyz(0.0, 1.75, 0.0).with_scale(Vec3::splat(1.9)), Motion::Turn(Vec3::new(0.3, 1.0, 0.1).normalize(), 0.5)));
    props.model(root, &BlockModel::new().cylinder(Paint::Dark, [0.0, 0.3, 0.0], [0.9, 0.6, 0.9]).cylinder(Paint::Violet, [0.0, 0.62, 0.0], [0.7, 0.05, 0.7]), Transform::IDENTITY);
    props.lamp(root, Vec3::new(0.0, 0.9, 0.0), Vec3::new(0.6, 0.45, 1.0), 60_000.0);
}

/// A patched rack in the corner of a studio, with somebody listening.
fn nightpatch(props: &mut Props, root: Entity) {
    /// The real things are as big as in a room; here they fill the stage.
    const SIZE: f32 = 1.45;
    let corner = props.commands.spawn((Transform::from_xyz(0.1, 0.0, -0.3).with_scale(Vec3::splat(SIZE)), Visibility::default(), ChildOf(root))).id();
    props.studio(corner);
    props.robot(root, 0, None, Transform::from_xyz(-1.5, 0.03, 0.85).with_rotation(Quat::from_rotation_y(-0.5)), false);
    props.lamp(root, Vec3::new(-0.6, 3.3, 1.6), Vec3::new(1.0, 0.72, 0.45), 130_000.0);
    props.lamp(root, Vec3::new(2.4, 1.6, 0.4), Vec3::new(0.45, 0.65, 1.0), 60_000.0);
}

/// The first keeper among its lamps, with what it throws going round it.
fn reflex(props: &mut Props, root: Entity) {
    let mut hall = BlockModel::new().cylinder(Paint::Slate, [0.0, 0.08, 0.0], [5.8, 0.16, 5.8]).cylinder(Paint::Gold, [0.0, 0.165, 0.0], [4.3, 0.02, 4.3]).cylinder(Paint::Slate, [0.0, 0.175, 0.0], [4.2, 0.02, 4.2]);
    for k in 0..5 {
        let a = PI + (k as f32 - 2.0) * 0.62;
        let (x, z) = (a.sin() * 2.45, a.cos() * 2.45);
        hall = hall.cylinder(Paint::Iron, [x, 0.9, z], [0.09, 1.5, 0.09]).cube(Paint::Iron, [x, 1.68, z], [0.4, 0.06, 0.4]).cube(Paint::Spark, [x, 1.95, z], [0.22, 0.44, 0.22]).cone(Paint::Iron, [x, 2.32, z], [0.5, 0.26, 0.5]);
    }
    props.model(root, &hall, Transform::IDENTITY);
    let keeper = props.drawn(root, reflex::scene::portrait, Transform::from_xyz(0.0, 1.9, 0.0).with_scale(Vec3::splat(0.62)));
    props.commands.entity(keeper).insert(Motion::Bob { base: 1.9, by: 0.14, speed: 1.4 });
    let ring = props.drawn(root, |e| reflex::scene::shards_portrait(e, 2.1), Transform::from_xyz(0.0, 1.3, 0.0).with_rotation(Quat::from_rotation_z(0.2)));
    props.commands.entity(ring).insert(Motion::Turn(Vec3::Y, 0.8));
    props.lamp(root, Vec3::new(0.0, 2.6, 2.4), Vec3::new(1.0, 0.80, 0.50), 160_000.0);
    props.lamp(root, Vec3::new(0.0, 1.9, -1.8), Vec3::new(1.0, 0.55, 0.20), 70_000.0);
}

/// Two roofs with too much air between them, and someone late in the middle of it.
fn ledge(props: &mut Props, root: Entity) {
    props.model(root, &BlockModel::new().cylinder(Paint::Dark, [0.0, 0.05, 0.0], [5.9, 0.1, 5.9]), Transform::IDENTITY);
    props.drawn(root, ledge::scene::portrait, Transform::from_xyz(0.0, 0.1, 0.35).with_scale(Vec3::splat(0.2)));
    // (Larger than life, to be seen from here.)
    let robot = props.drawn(root, ledge::scene::robot_portrait, Transform::from_xyz(0.1, 2.25, 0.75).with_rotation(Quat::from_rotation_y(-PI * 0.5 - 0.35)).with_scale(Vec3::splat(0.8)));
    props.commands.entity(robot).insert(Motion::Bob { base: 2.2, by: 0.16, speed: 1.9 });
    props.lamp(root, Vec3::new(0.0, 0.7, 1.6), Vec3::new(1.0, 0.55, 0.30), 60_000.0);
    props.lamp(root, Vec3::new(-0.2, 3.4, 2.4), Vec3::new(1.0, 0.80, 0.60), 200_000.0);
}

/// A LARK over the rocks with one of them behind it, and the star.
fn starbreak(props: &mut Props, root: Entity) {
    let mut rocks = BlockModel::new().cylinder(Paint::Dark, [0.0, 0.05, 0.0], [5.9, 0.1, 5.9]);
    for (k, (x, z)) in [(-2.0, 0.9), (-1.3, -1.4), (0.4, -0.6), (1.9, 0.7), (1.6, -1.5), (-0.3, 1.6), (-2.3, -0.5)].into_iter().enumerate() {
        let tall = 0.5 + (k * 5 % 4) as f32 * 0.22;
        rocks = rocks.shard(if k % 2 == 0 { Paint::Slate } else { Paint::Rock }, [x, 0.15, z], [0.9, tall * 1.6, 0.8]);
    }
    props.model(root, &rocks, Transform::IDENTITY);
    let star = props.model(root, &BlockModel::new().shard(Paint::Glow, [0.0; 3], [0.8, 0.8, 0.8]).rotated([20.0, 30.0, 0.0]).shard(Paint::Glow, [0.0; 3], [0.8, 0.8, 0.8]).rotated([50.0, 70.0, 20.0]), Transform::from_xyz(1.7, 2.7, -1.7));
    props.commands.entity(star).insert(Motion::Turn(Vec3::Y, 0.3));
    let ship = props.drawn(root, starbreak::scene::portrait, Transform::from_xyz(-0.3, 1.7, 0.5).with_rotation(Quat::from_euler(EulerRot::YXZ, PI - 0.7, 0.3, 0.3)).with_scale(Vec3::splat(0.95)));
    props.commands.entity(ship).insert(Motion::Bob { base: 1.7, by: 0.12, speed: 1.3 });
    let foe = props.drawn(root, starbreak::scene::foe_portrait, Transform::from_xyz(-1.7, 2.9, -1.3).with_rotation(Quat::from_rotation_y(-0.5)).with_scale(Vec3::splat(0.45)));
    props.commands.entity(foe).insert(Motion::Bob { base: 2.9, by: 0.2, speed: 0.9 });
    props.lamp(root, Vec3::new(1.2, 2.6, -0.4), Vec3::new(1.0, 0.70, 0.30), 120_000.0);
    props.lamp(root, Vec3::new(-0.6, 3.0, 2.4), Vec3::new(0.75, 0.90, 1.0), 260_000.0);
}

/// One of each people at the edge of the fault, and what glows in it.
fn faultline(props: &mut Props, root: Entity) {
    let mut ground = BlockModel::new().cylinder(Paint::Dark, [0.0, 0.05, 0.0], [5.9, 0.1, 5.9]);
    // The crack between them, with light at the bottom.
    for k in 0..9 {
        let z = k as f32 * 0.62 - 2.5;
        let x = (k as f32 * 1.9).sin() * 0.22;
        ground = ground.cube(Paint::Glow, [x, 0.15, z], [0.5, 0.05, 0.66]);
        for side in [-1.0, 1.0] {
            // (Low enough for the light to be seen over them.)
            ground = ground.shard(Paint::Rock, [x + side * 0.5, 0.12, z], [0.5, 0.2, 0.7]);
        }
    }
    props.model(root, &ground, Transform::IDENTITY);
    props.drawn(root, |e| faultline::actors::portrait(e, faultline::data::Kind::Titan, 1), Transform::from_xyz(-1.35, 0.12, 0.35).with_rotation(Quat::from_rotation_y(0.75)).with_scale(Vec3::splat(0.74)));
    props.drawn(root, |e| faultline::actors::portrait(e, faultline::data::Kind::Behemoth, 3), Transform::from_xyz(1.5, 0.12, 0.75).with_rotation(Quat::from_rotation_y(-0.8)).with_scale(Vec3::splat(0.62)));
    props.drawn(root, |e| faultline::actors::portrait(e, faultline::data::Kind::King, 0), Transform::from_xyz(-0.25, 0.12, -1.5).with_rotation(Quat::from_rotation_y(0.1)).with_scale(Vec3::splat(0.7)));
    let ship = props.drawn(root, |e| faultline::actors::portrait(e, faultline::data::Kind::Thunderhead, 2), Transform::from_xyz(-1.6, 2.7, -0.9).with_rotation(Quat::from_rotation_y(0.5)).with_scale(Vec3::splat(0.55)));
    props.commands.entity(ship).insert(Motion::Bob { base: 2.7, by: 0.1, speed: 0.7 });
    let flyer = props.drawn(root, |e| faultline::actors::portrait(e, faultline::data::Kind::Cathedral, 0), Transform::from_xyz(0.75, 2.5, -1.3).with_rotation(Quat::from_rotation_y(-0.35)).with_scale(Vec3::splat(0.5)));
    props.commands.entity(flyer).insert(Motion::Bob { base: 2.5, by: 0.14, speed: 0.9 });
    props.lamp(root, Vec3::new(0.0, 0.8, 0.4), Vec3::new(1.0, 0.42, 0.12), 110_000.0);
    props.lamp(root, Vec3::new(-0.4, 3.4, 2.6), Vec3::new(1.0, 0.86, 0.68), 240_000.0);
}

/// Two at a dish, and their tops about to meet.
fn ripcord(props: &mut Props, root: Entity) {
    props.model(root, &BlockModel::new().cylinder(Paint::Dark, [0.0, 0.05, 0.0], [5.9, 0.1, 5.9]), Transform::IDENTITY);
    props.drawn(root, ripcord::scene::portrait, Transform::from_xyz(0.0, 0.1, 0.0).with_scale(Vec3::splat(0.62)));
    // (Larger than life, to be seen from here.)
    for (draw, x, z, turn) in [(ripcord::scene::top_portrait as fn(&mut Easel), -0.62, 0.35, 9.0), (ripcord::scene::foe_portrait, 0.62, -0.05, -8.0)] {
        let top = props.drawn(root, draw, Transform::from_xyz(x, 0.52, z).with_scale(Vec3::splat(1.75)));
        props.commands.entity(top).insert(Motion::Turn(Vec3::Y, turn));
    }
    props.lamp(root, Vec3::new(0.0, 3.4, 1.4), Vec3::new(1.0, 0.82, 0.62), 260_000.0);
    props.lamp(root, Vec3::new(-2.3, 1.5, 1.9), Vec3::new(1.0, 0.42, 0.16), 90_000.0);
    props.lamp(root, Vec3::new(2.3, 1.7, -1.3), Vec3::new(0.30, 0.65, 1.0), 120_000.0);
    props.embers(root, 8, Vec3::new(1.0, 0.55, 0.2));
}

/// The well by candlelight: someone with a lamp, and something on its way up to them.
fn hush(props: &mut Props, root: Entity) {
    use hush::client::cover;
    props.model(root, &BlockModel::new().cylinder(Paint::Dark, [0.0, 0.05, 0.0], [5.9, 0.1, 5.9]).cylinder(Paint::Slate, [0.0, 0.11, 0.0], [5.2, 0.03, 5.2]), Transform::IDENTITY);
    props.sculpted(root, &cover::well(), Transform::from_xyz(-0.45, 0.12, -0.55));
    // (Both larger than life, to be seen from here.)
    let climber = props.sculpted(root, &cover::climber(), Transform::from_xyz(-0.75, 0.05, 0.0).with_scale(Vec3::splat(1.3)));
    props.commands.entity(climber).insert(Motion::Bob { base: 0.05, by: 0.12, speed: 0.8 });
    props.sculpted(root, &cover::delver(), Transform::from_xyz(1.7, 0.12, 1.0).with_rotation(Quat::from_rotation_y(-0.75)).with_scale(Vec3::splat(1.4)));
    props.lamp(root, Vec3::new(0.55, 1.35, 2.3), Vec3::new(1.0, 0.62, 0.30), 420_000.0);
    // The candles round its foot, and what glows in it: down there it is never quite dark.
    props.lamp(root, Vec3::new(-2.1, 1.1, 1.3), Vec3::new(1.0, 0.50, 0.20), 260_000.0);
    props.lamp(root, Vec3::new(-0.45, 1.15, -0.45), Vec3::new(0.35, 0.95, 0.65), 160_000.0);
    props.embers(root, 10, Vec3::new(1.0, 0.45, 0.12));
}

/// A fire by a broken road: one keeps watch, one keeps warm, and one has seen the light.
fn coldstart(props: &mut Props, root: Entity) {
    use coldstart::client::cover;
    props.model(root, &cover::camp(), Transform::IDENTITY);
    props.model(root, &cover::watch(), Transform::from_xyz(1.55, 0.12, 0.75).with_rotation(Quat::from_rotation_y(0.45)).with_scale(Vec3::splat(1.2)));
    props.model(root, &cover::friend(), Transform::from_xyz(-1.15, 0.12, 0.95).with_rotation(Quat::from_rotation_y(0.9)).with_scale(Vec3::splat(1.2)));
    let husk = props.model(root, &cover::husk(), Transform::from_xyz(-2.1, 0.12, -1.0).with_rotation(Quat::from_rotation_y(0.5)).with_scale(Vec3::splat(1.2)));
    props.commands.entity(husk).insert(Motion::Bob { base: 0.12, by: 0.03, speed: 0.7 });
    props.lamp(root, Vec3::new(0.1, 0.9, 1.0), Vec3::new(1.0, 0.50, 0.18), 420_000.0);
    // What is left of the sun, behind it all.
    props.lamp(root, Vec3::new(0.6, 3.2, -2.6), Vec3::new(1.0, 0.24, 0.12), 260_000.0);
    props.lamp(root, Vec3::new(2.6, 2.6, 2.6), Vec3::new(0.55, 0.70, 1.0), 120_000.0);
    props.embers(root, 14, Vec3::new(1.0, 0.45, 0.12));
}

/// A machine of bricks half way over the gap between two desks.
fn gapworks(props: &mut Props, root: Entity) {
    let stud = props.gapworks(root);
    props.commands.entity(stud).insert(Motion::Turn(Vec3::Y, 1.4));
    props.lamp(root, Vec3::new(0.0, 2.6, 1.6), Vec3::new(1.0, 0.86, 0.60), 110_000.0);
}

/// A gate across a channel, lifted a little, with parcels coming through on the water.
fn sluice(props: &mut Props, root: Entity) {
    let mut gate = BlockModel::new()
        .cylinder(Paint::Dark, [0.0, 0.05, 0.0], [5.9, 0.1, 5.9])
        // The channel, and the water in it.
        .cube(Paint::Slate, [-1.35, 0.4, 0.0], [0.5, 0.65, 4.6])
        .cube(Paint::Slate, [1.35, 0.4, 0.0], [0.5, 0.65, 4.6])
        .cube(Paint::Cream, [-1.35, 0.75, 0.0], [0.56, 0.07, 4.66])
        .cube(Paint::Cream, [1.35, 0.75, 0.0], [0.56, 0.07, 4.66])
        .cube(Paint::Teal, [0.0, 0.26, 0.0], [2.2, 0.32, 4.5])
        // The gate in its frame.
        .cube(Paint::Iron, [-1.3, 1.75, -0.5], [0.26, 2.1, 0.34])
        .cube(Paint::Iron, [1.3, 1.75, -0.5], [0.26, 2.1, 0.34])
        .cube(Paint::Iron, [0.0, 2.85, -0.5], [3.1, 0.24, 0.44])
        .cube(Paint::Wood, [0.0, 1.85, -0.5], [2.34, 1.0, 0.14])
        .cube(Paint::Rust, [0.0, 1.5, -0.41], [2.34, 0.1, 0.06])
        .cube(Paint::Rust, [0.0, 2.2, -0.41], [2.34, 0.1, 0.06])
        .cylinder(Paint::Metal, [0.0, 2.75, -0.5], [0.12, 1.0, 0.12])
        .cube(Paint::Aether, [0.0, 1.33, -0.4], [2.3, 0.05, 0.05]);
    // Light runs along with the water.
    for (x, z, long) in [(-0.7, 0.9, 1.1), (0.1, 1.5, 0.8), (0.75, 0.4, 1.3), (-0.2, -1.4, 0.9), (0.6, -1.7, 0.6)] {
        gate = gate.cube(Paint::Aether, [x, 0.425, z], [0.05, 0.012, long]);
    }
    props.model(root, &gate, Transform::IDENTITY);
    let parcel = |paint| BlockModel::new().cube(paint, [0.0; 3], [0.62, 0.46, 0.62]).cube(Paint::Cream, [0.0; 3], [0.13, 0.475, 0.635]).cube(Paint::Cream, [0.0; 3], [0.635, 0.475, 0.13]);
    for (paint, x, z, turn, speed) in [(Paint::Coral, -0.45, 1.5, 0.35, 1.1), (Paint::Mustard, 0.5, 0.65, -0.25, 1.4), (Paint::Violet, -0.1, -1.5, 0.6, 1.25)] {
        let base = 0.6;
        let parcel = props.model(root, &parcel(paint), Transform::from_xyz(x, base, z).with_rotation(Quat::from_rotation_y(turn)));
        props.commands.entity(parcel).insert(Motion::Bob { base, by: 0.05, speed });
    }
    props.lamp(root, Vec3::new(0.0, 1.0, 0.6), Vec3::new(0.35, 0.85, 1.0), 90_000.0);
    props.lamp(root, Vec3::new(1.3, 2.4, 1.0), Vec3::new(1.0, 0.75, 0.45), 40_000.0);
}

/// A king on the bench, half made: scaffolding, a grid, and the arrows to move him by.
fn workbench(props: &mut Props, root: Entity) {
    let mut bench = BlockModel::new()
        .cylinder(Paint::Dark, [0.0, 0.05, 0.0], [5.9, 0.1, 5.9])
        .cube(Paint::Slate, [0.0, 0.16, 0.0], [3.6, 0.14, 3.6]);
    for k in -3..=3 {
        let at = k as f32 * 0.55;
        bench = bench.cube(Paint::Aether, [at, 0.235, 0.0], [0.018, 0.01, 3.5]).cube(Paint::Aether, [0.0, 0.235, at], [3.5, 0.01, 0.018]);
    }
    // The blocks he was begun with.
    for (paint, x, z, size) in [(Paint::Mustard, 1.35, 1.0, 0.42), (Paint::Coral, 0.95, 1.4, 0.32), (Paint::Teal, -1.45, 1.15, 0.38)] {
        bench = bench.cube(paint, [x, 0.24 + size * 0.5, z], [size; 3]);
    }
    props.model(root, &bench, Transform::IDENTITY);
    props.drawn(root, gos_engine::shelf::work, Transform::from_xyz(0.0, 0.24, -0.2).with_rotation(Quat::from_rotation_y(PI - 0.35)));
    let arrows = props.drawn(root, gos_engine::shelf::arrows, Transform::from_xyz(-1.0, 0.55, 0.9));
    props.commands.entity(arrows).insert(Motion::Bob { base: 0.55, by: 0.08, speed: 1.4 });
    props.lamp(root, Vec3::new(1.6, 2.6, 1.8), Vec3::new(1.0, 0.66, 0.36), 260_000.0);
    props.lamp(root, Vec3::new(-1.9, 2.2, 1.2), Vec3::new(0.45, 0.65, 1.0), 160_000.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_game_is_ready_for_the_shelf() {
        for (i, game) in GAMES.iter().enumerate() {
            assert!(!GAMES[..i].iter().any(|g| g.id == game.id), "{} twice", game.id);
            assert!(!game.title.is_empty() && !game.blurb.is_empty() && !game.players.is_empty());
            let call = (game.call)();
            assert!(call.starts_with(b"RIFF") && call.len() > 1_000, "{} has no sound", game.id);
        }
    }

    /// A game that somebody made and forgot to put somewhere is found here.
    #[test]
    fn every_game_there_is_stands_on_the_shelf_and_is_built() {
        let top = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |file: &str| std::fs::read_to_string(top.join(file)).expect(file);
        let lists = ["games/opnix_zone/Cargo.toml", "packaging/build-appimage.sh", "packaging/build-windows.sh", ".github/workflows/release.yml"].map(|file| (file, read(file)));
        for entry in std::fs::read_dir(top.join("games")).expect("the games").flatten() {
            let id = entry.file_name().to_string_lossy().into_owned();
            if id == "opnix_zone" || !entry.path().join("Cargo.toml").exists() { continue }
            assert!(GAMES.iter().any(|g| g.id == id), "{id} is not on the shelf");
            for (file, text) in &lists { assert!(text.contains(id.as_str()), "{id} is missing in {file}") }
        }
    }
}
