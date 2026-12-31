//! The world drawn smaller than the window, and the words over it still sharp.
//!
//! What a pixel costs is most of a frame on a weak graphics card, and the world bears being drawn
//! with fewer of them far better than words do. For games with Bevy's UI: put [`Small`] on the
//! cameras that draw the world and [`Words`] on the 2D camera the UI belongs to ([`words`] makes
//! one), and set [`Share`]. At a share of one the cameras draw straight to the window, and nothing
//! of this costs anything.
//!
//! The small picture is said to be as large as the window, only coarser. So `world_to_viewport`
//! and `viewport_to_world` go on speaking of the same places as the pointer and the UI, and no
//! game has to know how small its world is just now.
//!
//! [`keep_pace`] changes the share by itself, for as long as the frames come too slowly.
//! `OPNIX_SHARE=0.5` draws every game's world so, whatever is set: to look at it, and to measure.

use crate::pace::Pace;
use bevy::{
    asset::RenderAssetUsages,
    camera::{CameraOutputMode, ImageRenderTarget, RenderTarget, visibility::RenderLayers},
    image::ImageSampler,
    prelude::*,
    render::render_resource::{BlendState, Extent3d, TextureDimension, TextureFormat, TextureUsages},
    window::{Monitor, PrimaryWindow},
};

/// A camera that draws the world, and may draw it small.
#[derive(Component, Default)]
pub struct Small;

/// The camera the UI belongs to.
#[derive(Component, Default)]
pub struct Words;

/// How large the world is drawn, each way, against the window.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct Share {
    /// What somebody chose.
    pub chosen: f32,
    /// Fewer pixels while the machine cannot keep up. Off: always as chosen.
    pub auto: bool,
}

impl Default for Share {
    fn default() -> Self {
        Self { chosen: 1.0, auto: false }
    }
}

/// How many pixels the world has just now, each way. For games that share it out among several
/// cameras: a `Viewport` counts in these, not in the window's.
#[derive(Resource, Clone, Copy, PartialEq, Debug, Default)]
pub struct Pixels(pub UVec2);

/// Under this nothing can be told apart any more.
const LEAST: f32 = 0.3;
/// So near to all of it, all of it is no dearer than another picture to lay on the window.
const WHOLE: f32 = 0.99;

/// No mesh is on this layer: the camera for the words draws the UI and nothing else.
const NOTHING: usize = 30;

/// A camera for the UI, over whatever other cameras draw on the window. (With a picture of its own
/// that is blended over theirs, so theirs may be smoothed and hers need not.)
pub fn words(order: isize) -> impl Bundle {
    (
        Words,
        IsDefaultUiCamera,
        Camera2d,
        Camera {
            order,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            output_mode: CameraOutputMode::Write { blend_state: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), clear_color: ClearColorConfig::None },
            ..default()
        },
        RenderLayers::layer(NOTHING),
        Msaa::Off,
    )
}

/// What windows are mostly made of too: so the graphics card has all it needs when the world first
/// turns small, and the picture is not black for a moment.
const LIKE_A_WINDOW: TextureFormat = TextureFormat::Bgra8UnormSrgb;

/// The small picture on the window, under everything else of the UI.
#[derive(Component)]
struct Canvas;

/// How large that picture is for a window of so many pixels; none when the window itself will do.
fn size(window: UVec2, share: f32) -> Option<UVec2> {
    (share < WHOLE && window.min_element() > 16).then(|| (window.as_vec2() * share.max(LEAST)).as_uvec2().max(UVec2::splat(16)))
}

fn image(size: UVec2) -> Image {
    let mut image = Image::new_fill(Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 }, TextureDimension::D2, &[0; 4], LIKE_A_WINDOW, RenderAssetUsages::default());
    image.texture_descriptor.usage |= TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT;
    image.sampler = ImageSampler::linear();
    image
}

/// The share asked for from outside, read once.
#[derive(Deref)]
struct Forced(Option<f32>);

impl Default for Forced {
    fn default() -> Self {
        Self(std::env::var("OPNIX_SHARE").ok().and_then(|share| share.parse().ok()))
    }
}

/// Points the cameras at a small picture, or at the window.
fn shrink(
    mut commands: Commands,
    (share, pace): (Res<Share>, Res<Pace>),
    forced: Local<Forced>,
    mut small: Local<Option<(Handle<Image>, UVec2)>>,
    mut images: ResMut<Assets<Image>>,
    mut pixels: ResMut<Pixels>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut eyes: Query<&mut RenderTarget, With<Small>>,
    words: Query<Entity, With<Words>>,
    canvas: Query<Entity, With<Canvas>>,
) {
    let (Ok(window), Ok(words)) = (windows.single(), words.single()) else { return };
    let share = forced.unwrap_or(share.chosen * if share.auto { pace.share } else { 1.0 });
    let want = size(window.physical_size(), share);
    if small.as_ref().map(|s| s.1) != want {
        for e in &canvas {
            commands.entity(e).despawn();
        }
        *small = want.map(|size| {
            let image = images.add(image(size));
            commands.spawn((Canvas, ImageNode::new(image.clone()), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, GlobalZIndex(i32::MIN), UiTargetCamera(words)));
            (image, size)
        });
    }
    pixels.set_if_neq(Pixels(want.unwrap_or(window.physical_size())));
    let target = small.as_ref().map(|(handle, size)| ImageRenderTarget { handle: handle.clone(), scale_factor: size.x as f32 / window.width().max(1.0) });
    for mut now in &mut eyes {
        let same = match (&*now, &target) {
            (RenderTarget::Image(now), Some(want)) => now == want,
            (RenderTarget::Window(_), None) => true,
            _ => false,
        };
        if !same {
            *now = target.clone().map_or_else(RenderTarget::default, RenderTarget::Image);
        }
    }
}

/// Watches the frames, and draws fewer pixels while there is no time for all of them. A game runs
/// this only while it is being played: a loading level says nothing about pixels. (Behind the
/// curtain it waits by itself.)
pub fn keep_pace(time: Res<Time<Real>>, curtain: Option<Res<oz_shell::curtain::Curtain>>, share: Res<Share>, windows: Query<&Window, With<PrimaryWindow>>, monitors: Query<&Monitor>, mut pace: ResMut<Pace>) {
    let Ok(window) = windows.single() else { return };
    if !share.auto {
        return;
    }
    pace.fit((window.physical_width() * window.physical_height()) as f32 * share.chosen * share.chosen);
    if window.focused && curtain.is_none_or(|c| c.open()) {
        let was = pace.share;
        pace.frame(time.delta_secs(), crate::pace::goal(&monitors));
        if pace.share != was {
            debug!("the world is drawn at {:.0} % of the window each way", pace.share * share.chosen * 100.0);
        }
    } else {
        pace.rest();
    }
}

pub struct SmallPlugin;

impl Plugin for SmallPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Share>().init_resource::<Pixels>().init_resource::<Pace>().add_systems(PreUpdate, shrink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_picture_only_where_it_saves_anything() {
        let window = UVec2::new(1920, 1080);
        assert_eq!(size(window, 1.0), None);
        assert_eq!(size(window, 0.5), Some(UVec2::new(960, 540)));
        assert_eq!(size(window, 0.0), size(window, LEAST), "never too small to see");
        assert_eq!(size(UVec2::ZERO, 0.5), None, "a window that is put away");
    }
}
