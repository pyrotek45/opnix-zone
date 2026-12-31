//! The world is drawn to a picture of its own, as large as the machine can keep up with, and that
//! is laid under the words, which are always sharp. A wide screen has three times the pixels of an
//! ordinary one, and nearly all that is slow about drawing is slow once for each of them.

use crate::{app::Eye, menu::Menu, save::Settings, stage::Quality};
use bevy::{
    anti_alias::fxaa::Fxaa,
    camera::{Hdr, RenderTarget},
    post_process::bloom::Bloom,
    prelude::*,
    render::renderer::RenderAdapterInfo,
};
use oz_shell::card::Card;
use oz_engine::{gauge::{Gauge, GaugePlugin}, pace::Share, present::{self, Picture}};

/// How SHARPNESS can be: found out by itself, or this share of the window each way.
pub const SHARP: [(&str, f32); 5] = [("AUTO", 0.0), ("FULL", 1.0), ("3/4", 0.75), ("1/2", 0.5), ("1/3", 0.34)];

/// What AUTO gives up, one after another, once it draws less than this share of the window each way:
/// smooth edges are made in a cheaper way, live lights stand still, and at last QUALITY is LIGHT.
/// Each of them brings back some of the pixels.
const GIVES: [f32; 3] = [0.7, 0.5, 0.35];

#[derive(Resource)]
pub struct Sight {
    image: Handle<Image>,
    share: Option<(UVec2, Share)>,
    pub card: Card,
    pub name: String,
    /// The share of the window's pixels drawn just now, each way.
    pub now: f32,
    /// What AUTO had to give up besides pixels: see [`GIVES`].
    pub gives: usize,
    /// How long since the start.
    up: f32,
    /// Frames a second, evened out.
    pub rate: f32,
}

pub fn install(app: &mut App) {
    app.add_plugins((present::PresentOverPlugin, GaugePlugin)).add_systems(PostStartup, begin).add_systems(First, fit);
}

fn begin(mut commands: Commands, mut images: ResMut<Assets<Image>>, card: Option<Res<RenderAdapterInfo>>, eyes: Query<Entity, With<Eye>>, mut picture: ResMut<Picture>) {
    let image = images.add(present::target_image(320, 180));
    picture.world = image.clone();
    picture.each = 0;
    commands.spawn((IsDefaultUiCamera, present::over(1)));
    for e in &eyes {
        commands.entity(e).insert(RenderTarget::Image(image.clone().into()));
    }
    let (kind, name) = Card::of(card.as_deref());
    commands.insert_resource(Sight { image, share: None, card: kind, name, now: 1.0, gives: 0, up: 0.0, rate: 60.0 });
}

/// Makes the picture as large as it should be now.
#[allow(clippy::too_many_arguments)]
fn fit(real: Res<Time<Real>>, gauge: Res<Gauge>, outside: Res<crate::panorama::Panorama>, warm: Res<oz_engine::warmup::Warmup>, settings: Res<Settings>, sight: Option<ResMut<Sight>>, mut quality: ResMut<Quality>, mut images: ResMut<Assets<Image>>, windows: Query<&Window>, mut menu: ResMut<Menu>, mut last: Local<Option<u8>>) {
    let (Some(mut sight), Ok(w)) = (sight, windows.single()) else { return };
    let sight = &mut *sight;
    let size = w.physical_size().max(UVec2::ONE);
    let dt = real.delta_secs();
    sight.up += dt;
    sight.rate += (1.0 / dt.max(0.001) - sight.rate) * 0.05;
    // (Somebody chose anew: whatever was given up is tried again.)
    let ask = settings.quality as u8 * 10 + settings.sharp;
    if *last != Some(ask) {
        // (There is no use in finding out first that a machine like that is slow.)
        let weak = last.is_none() && settings.quality == crate::save::Picture::Good && sight.card.is_weak() && !crate::shots::wanted();
        *last = Some(ask);
        (sight.share, sight.gives) = (None, if weak { GIVES.len() } else { 0 });
    }
    let asked = std::env::var("NIGHTPATCH_SHARE").ok().filter(|_| crate::shots::wanted());
    let auto = asked.as_deref() == Some("auto");
    let fixed = asked.and_then(|s| s.parse().ok());
    let fixed = fixed.or((settings.sharp > 0).then(|| SHARP[settings.sharp as usize % SHARP.len()].1));
    sight.now = match fixed {
        Some(k) => k,
        // (Pictures for checking are whole, unless NIGHTPATCH_SHARE is "auto".)
        None if crate::shots::wanted() && !auto => 1.0,
        None => {
            if sight.share.as_ref().is_none_or(|s| s.0 != size) {
                sight.share = Some((size, Share::new(size, sight.card.pixels())));
            }
            let Some((_, share)) = &mut sight.share else { return };
            // The first seconds are spent putting everything up, and say nothing; nor does painting what is outside.
            if sight.up > 4.0 && warm.is_done() && !outside.busy() && (w.focused || auto) {
                let goal = 1.0 / if sight.card == Card::None { 24.0 } else { 58.0 };
                share.watch(dt, gauge.card, goal);
                if GIVES.get(sight.gives).is_some_and(|k| share.share() < *k) {
                    sight.gives += 1;
                }
            }
            share.share()
        }
    };
    let want = (size.as_vec2() * sight.now.clamp(0.1, 1.0)).round().as_uvec2();
    present::resize(&mut images, &sight.image, want);
    // (Said anew now and then: numbers that flicker cannot be read.)
    if (sight.up * 2.0) as u32 != ((sight.up - dt) * 2.0) as u32 {
        let help = match (sight.card, sight.gives >= GIVES.len()) {
            (Card::None, _) => " NO GRAPHICS CARD WAS FOUND, SO THE PROCESSOR DRAWS EVERYTHING: IS THE CARD'S DRIVER INSTALLED?",
            (_, true) => " QUALITY WAS TURNED DOWN TO LIGHT TO KEEP UP.",
            _ => "",
        };
        let r = gauge.now;
        let card = r.card.map_or("DOES NOT SAY".into(), |c| format!("{c:.1} MS"));
        menu.drawing = format!("{:.0} PICTURES A SECOND, {} X {}, DRAWN BY {}. EACH TAKES THE GAME {:.1} MS, DRAWING {:.1} MS, THE CARD {card}. HOLDING IT UP: {}.{help}", sight.rate, want.x, want.y, sight.name.to_uppercase(), r.game, r.draw, r.slowest());
    }
    let q = Quality(match sight.gives { 0 | 1 => settings.quality, 2 => settings.quality.min(crate::save::Picture::Good), _ => crate::save::Picture::Light });
    if *quality != q {
        *quality = q;
    }
}

/// What the eye can do without where time is short.
pub fn lens(mut commands: Commands, quality: Res<Quality>, sight: Option<Res<Sight>>, eyes: Query<Entity, With<Eye>>, mut was: Local<Option<(crate::save::Picture, bool)>>) {
    let smooth = quality.0 > crate::save::Picture::Light && sight.is_none_or(|s| s.gives == 0);
    if *was == Some((quality.0, smooth)) {
        return;
    }
    *was = Some((quality.0, smooth));
    for e in &eyes {
        let mut e = commands.entity(e);
        // Without light beyond white there is no glow around lamps, and a third less to carry about.
        if quality.0 == crate::save::Picture::Light { e.remove::<(Hdr, Bloom)>() } else { e.insert((Hdr, Bloom { intensity: 0.13, max_mip_dimension: 256, ..Bloom::NATURAL })) };
        if smooth { e.remove::<Fxaa>().insert(Msaa::Sample4) } else { e.insert((Fxaa::default(), Msaa::Off)) };
    }
}

/// Where in the world's picture something on the window is.
pub fn to_world(camera: &Camera, window: &Window, at: Vec2) -> Vec2 {
    at * camera.logical_viewport_size().unwrap_or(window.size()) / window.size().max(Vec2::ONE)
}

/// Where on the window something in the world's picture is.
pub fn to_window(camera: &Camera, window: &Window, at: Vec2) -> Vec2 {
    at * window.size() / camera.logical_viewport_size().unwrap_or(window.size()).max(Vec2::ONE)
}

