//! Puts the game together.

use crate::{
    arcade::{self, Arcade},
    computer,
    together,
    booth::{self, Booth},
    hands::{self, Me, Shades},
    hud,
    menu::{self, Menu},
    outside,
    panel::Plates,
    picture,
    people::{self, Wardrobe},
    reach::Reach,
    room::Air,
    save::{self, Settings},
    session::Session,
    shape,
    shots,
    show,
    sound::Sound,
    stage::{self, Quality, Stage},
    starts,
    studio::{Room, Studio},
    ui,
};
use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    prelude::*,
    window::WindowResolution,
};

pub fn run() {
    let size = std::env::var("NIGHTPATCH_SIZE").ok().and_then(|s| {
        let (w, h) = s.split_once('x')?;
        Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))
    });
    let mut app = App::new();
    let mut window = oz_shell::window("Nightpatch");
    let (w, h) = size.unwrap_or((1280.0, 720.0));
    window.resolution = WindowResolution::new(w as u32, h as u32).with_scale_factor_override(1.0);
    app.add_plugins(oz_shell::frame::plugins(window, default())).add_plugins(oz_shell::ShellPlugin);
    let settings = Settings::load();
    let frames = [128, 256, 512, 1024][settings.buffer as usize % 4];
    // (`LodPlugin` below brings `FrugalPlugin` along; twice is a panic.)
    app.add_plugins((oz_engine::swift::SwiftPlugin, oz_engine::small::SmallPlugin, oz_engine::turns::TurnsPlugin));
    // (Every ceiling lamp shines on a whole studio: one of them in a frame is enough.)
    app.insert_resource(oz_engine::turns::Turns(1));
    ui::install(&mut app);
    outside::install(&mut app);
    picture::install(&mut app);
    app.add_plugins((oz_engine::lean::LeanPlugin, oz_engine::lod::LodPlugin, oz_engine::warmup::WarmupPlugin));
    crate::pad::install(&mut app);
    app.insert_resource(ClearColor(Color::BLACK))
        .insert_resource(GlobalAmbientLight::NONE)
        .insert_resource(Sound::open(frames, shots::wanted()))
        .insert_resource(Quality(settings.quality))
        .insert_resource(crate::midi::open())
        .insert_resource(settings)
        .init_resource::<Session>()
        .init_resource::<Stage>()
        .init_resource::<Plates>()
        .init_resource::<Reach>()
        .init_resource::<Air>()
        .init_resource::<crate::panorama::Panorama>()
        .init_resource::<crate::light::Rays>()
        .init_resource::<Me>()
        .init_resource::<Menu>()
        .init_resource::<Arcade>()
        .init_resource::<computer::Desk>()
        .init_resource::<together::Tables>()
        .init_resource::<together::Box_>()
        .init_resource::<Booth>()
        .init_resource::<Shades>().init_resource::<crate::tumble::Air>()
        .init_resource::<Wardrobe>()
        .add_systems(Startup, (shape::setup, eye, open, hud::raise))
        .add_systems(Update, (tick, together::point, menu::run, hands::walk, hands::hold, computer::work, together::play, together::pieces, show::throw, hands::shades, crate::tumble::fly, stage::follow, (crate::panorama::follow, crate::light::fall, crate::light::hush, crate::light::few), stage::switch, stage::move_parts, stage::wander, outside::weather, hands::eyes, (stage::backs, see), picture::lens).chain())
        .add_systems(Update, (hands::others, people::animate, people::loose_cables).chain().after(hands::hold))
        .add_systems(Update, (booth::shoot, ui::draw, ui::live, ui::feel, hud::tell, hud::names, hud::pins, hud::photo, hud::speed).chain().after(menu::run))
        .add_systems(Update, (arcade::play, show::draw, show::dance).chain().after(stage::follow).before(hud::tell))
        .add_systems(PostUpdate, (hear, menu::goodbye))
        .add_systems(First, (watch, oz_engine::lod::make, oz_engine::lod::choose).chain());
    shots::install(&mut app);
    app.run();
}

fn open(mut session: ResMut<Session>, mut sound: ResMut<Sound>, mut menu: ResMut<Menu>, mut settings: ResMut<Settings>) {
    session.dress(&settings.name.clone(), settings.style);
    let slug = Some(settings.last_studio.clone()).filter(|s| !s.is_empty());
    let (slug, studio) = match slug.as_ref().and_then(|s| save::open(s)) {
        Some(studio) => (slug, studio),
        None => (None, starts::night()),
    };
    let mut studio = studio;
    // (For pictures: another of the first studios, or an empty room somewhere else.)
    if let Some(s) = std::env::var("NIGHTPATCH_START").ok().and_then(|n| starts::ALL.get(n.parse::<usize>().ok()?)).filter(|_| shots::wanted()) {
        studio = (s.1)();
    }
    if let Some(n) = std::env::var("NIGHTPATCH_OUTSIDE").ok().and_then(|n| n.parse().ok()).filter(|_| shots::wanted()) {
        let room = Room { outside: n, ..studio.room.clone() };
        studio = Studio { room, ..Studio::default() };
    }
    let first = slug.is_none();
    menu.move_in(slug, studio, &mut session, &mut sound, &mut settings);
    if first && !shots::wanted() {
        menu.open_help();
    }
}

/// The camera that is this player's eyes (there is another one, for catalogue pictures).
#[derive(Component)]
pub struct Eye;

fn eye(mut commands: Commands) {
    commands.spawn(oz_engine::small::words(20));
    commands.spawn((
        Eye,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { near: 0.02, far: 3000.0, fov: 65f32.to_radians(), ..default() }),
        Tonemapping::AcesFitted,
        Msaa::Off,
        bevy::camera::visibility::RenderLayers::from_layers(&[0, outside::LAYER, outside::FALLING]),
        Transform::from_xyz(0.0, 1.6, 2.0),
    ));
}

/// How closely everything is looked at: what is smaller than a pixel is not drawn, and what is far
/// away is made of less.
fn watch(quality: Res<Quality>, eyes: Query<(&GlobalTransform, &Projection, &Camera), With<Eye>>, mut looked: ResMut<oz_engine::lod::Looked>) {
    let Ok((at, lens, camera)) = eyes.single() else { return };
    let Projection::Perspective(lens) = lens else { return };
    let rows = camera.physical_target_size().map_or(720.0, |s| s.y as f32).max(180.0);
    let forgives = [1.7, 1.15, 0.7][quality.0 as usize];
    *looked = oz_engine::lod::Looked { at: at.translation(), pixel: 2.0 * (lens.fov * 0.5).tan() / rows * forgives, end: 200.0, reach: [0.6, 1.0, 1.6][quality.0 as usize], other: 150.0 };
}

/// What the others did, and what they should know.
fn tick(time: Res<Time>, me: Res<Me>, mut session: ResMut<Session>, mut sound: ResMut<Sound>) {
    session.tick(time.delta_secs(), &me.pose(), &mut sound);
}

fn see(mut commands: Commands, mut air: ResMut<Air>, eyes: Query<Entity, With<Eye>>) {
    if air.fresh {
        for e in &eyes {
            if let Some(m) = air.map.clone() {
                commands.entity(e).insert(m);
            }
            match air.fog.clone() {
                Some(f) => drop(commands.entity(e).insert(f)),
                None => drop(commands.entity(e).remove::<DistanceFog>()),
            }
        }
    }
    air.fresh = false;
}

fn hear(time: Res<Time>, me: Res<Me>, mut sound: ResMut<Sound>, eyes: Query<&Transform, With<Eye>>) {
    // (Seen from outside, one still hears from inside one's own head.)
    if let Ok(e) = eyes.single() {
        sound.ears(if me.third { me.eyes() } else { e.translation }, e.rotation);
    }
    sound.pump(time.delta_secs());
}
