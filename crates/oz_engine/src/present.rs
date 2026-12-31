//! What is drawn small is shown large, in one go.
//!
//! Add [`PresentPlugin`], draw the world to a small image ([`fit`] says how small,
//! [`target_image`] makes one), put that in [`Picture`], and [`Picture::lay`] whatever is
//! drawn over it. No other camera should look at the window.
//!
//! The world, the sheet of words and whatever is inset are each a small picture. Laid out as a page
//! by the engine they would be painted over one another at the full size of the screen and
//! then copied, four or five times over every pixel there is; on a wide screen that costs
//! more than the world does. Here every pixel of the screen is written once, straight to it.
//!
//! A game whose words are Bevy's own UI lays no sheet: it puts [`Over`] on the 2D camera the UI
//! belongs to ([`over`] makes one), and what that camera draws is the sheet.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset, load_embedded_asset},
    image::ImageSampler,
    core_pipeline::{Core2d, FullscreenShader, upscaling::{ViewUpscalingPipeline, upscaling}},
    ecs::schedule::{ScheduleBuildSettings, ScheduleLabel},
    prelude::*,
    render::{
        Extract, Render, RenderApp, RenderStartup, RenderSystems,
        camera::CameraRenderGraph,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        render_asset::RenderAssets,
        render_resource::{binding_types::{texture_2d, uniform_buffer_sized}, *},
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        texture::GpuImage,
        view::ViewTarget,
    },
};
use std::{num::NonZeroU64, ops::Range};

/// How many bytes `How` takes, in `present.wesl`.
const HOW: u64 = 48;

/// All that the eye which looks at the finished picture does.
#[derive(Clone, Debug, Hash, PartialEq, Eq, ScheduleLabel)]
struct Show;

/// On a 2D camera whose picture is laid over the world, and which puts nothing on the screen by itself.
#[derive(Component, Clone, Copy, Default, ExtractComponent)]
#[extract_app(RenderApp)]
pub struct Over;

/// A camera for the UI, with the world under it.
pub fn over(order: isize) -> impl Bundle {
    (Over, Camera2d, Camera { order, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() }, Msaa::Off)
}

/// The eye that looks at nothing but the finished picture.
#[derive(Component, Clone, Copy, ExtractComponent)]
#[extract_app(RenderApp)]
struct Shown;

/// Everything there is to show. All of it belongs to the game; this only puts it on the screen.
#[derive(Resource, Default)]
pub struct Picture {
    /// The world, drawn small, and how many of the window's pixels each of its own covers.
    /// Nought: it fills the window whatever its size, smoothly and not in squares.
    /// While it is no image at all there is only `ClearColor`.
    pub world: Handle<Image>,
    pub each: u32,
    /// The same for the sheet over it.
    pub sheet_each: u32,
    /// One more small picture over both, and where in the window: left, top, width, height.
    pub inset: Option<(Handle<Image>, [i32; 4])>,
    sent: Vec<u8>,
    wide: u32,
    /// Which rows are not as they were.
    rows: Vec<bool>,
    turn: u32,
}

/// Rows that are as they were, between two that are not, up to which both are sent as one: each piece costs something
/// by itself.
const JOINS: usize = 8;

/// The pieces of a sheet that have to be sent, of the rows that changed.
fn pieces(rows: &[bool]) -> Vec<Range<u32>> {
    let mut all: Vec<Range<u32>> = Vec::new();
    for n in (0..rows.len()).filter(|n| rows[*n]) {
        let n = n as u32;
        match all.last_mut() { Some(r) if (n - r.end) as usize <= JOINS => r.end = n + 1, _ => all.push(n..n + 1) }
    }
    all
}

impl Picture {
    /// Lays a sheet of straight-alpha sRGB pixels, `wide` across, over the world. Only the rows
    /// that are not as they were are sent to the graphics card; a sheet that is the same costs
    /// nothing at all.
    pub fn lay(&mut self, wide: u32, data: &[u8]) {
        let each = wide.max(1) as usize * 4;
        if self.sent.len() != data.len() || self.wide != wide {
            (self.rows, self.wide) = (vec![true; data.len() / each], wide);
            self.sent.clear();
            self.sent.extend_from_slice(data);
        } else {
            // (What was laid last may not have been taken yet: only another sheet forgets what changed in it.)
            if self.sent == data { return }
            self.rows.fill(false);
            for ((was, new), row) in self.sent.chunks_exact_mut(each).zip(data.chunks_exact(each)).zip(&mut self.rows) {
                if was != new { was.copy_from_slice(new); *row = true }
            }
        }
        self.turn = self.turn.wrapping_add(1);
    }

    /// Bytes the last sheet sent to the graphics card, if it was laid just now.
    #[must_use]
    pub fn sends(&self) -> usize {
        pieces(&self.rows).iter().map(|r| r.len()).sum::<usize>() * self.wide as usize * 4
    }

    fn size(&self) -> UVec2 {
        if self.wide == 0 { UVec2::ZERO } else { UVec2::new(self.wide, (self.sent.len() / (self.wide as usize * 4)) as u32) }
    }
}

/// No picture is smaller than this either way: a window that is hidden may have no size at all.
const LEAST: u32 = 16;

/// A small texture a camera can draw to, shown again with hard-edged pixels.
pub fn target_image(width: u32, height: u32) -> Image {
    let size = Extent3d { width: width.max(LEAST), height: height.max(LEAST), depth_or_array_layers: 1 };
    let mut image = Image::new_fill(size, TextureDimension::D2, &[0, 0, 0, 255], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    image.sampler = ImageSampler::nearest();
    image
}

/// Makes a picture this large, if it is not. The camera that draws to it takes no notice.
pub fn resize(images: &mut Assets<Image>, picture: &Handle<Image>, size: UVec2) {
    let size = size.max(UVec2::splat(LEAST));
    if images.get(picture).is_some_and(|i| i.size() != size) && let Some(mut image) = images.get_mut(picture) {
        image.resize(Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 });
    }
}

/// How large to draw the world for about so many `rows` (0: every one there is), so that each
/// of its pixels covers the same whole number of the window's. Gives that number, and the size.
pub fn fit(window: UVec2, rows: u32, coarser: u32) -> (u32, UVec2) {
    let window = window.max(UVec2::ONE);
    let rows = if rows == 0 { window.y } else { rows.min(window.y) };
    let each = ((window.y as f32 / rows as f32).round() as u32).max(1) + coarser;
    (each, UVec2::new(window.x.div_ceil(each), window.y.div_ceil(each)))
}

pub struct PresentPlugin;

/// The same, for a game with an [`Over`] camera and no sheet.
pub struct PresentOverPlugin;

impl Plugin for PresentOverPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "present.wesl");
        app.init_resource::<Picture>();
        app.add_plugins(ExtractComponentPlugin::<Over>::default());
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render.init_resource::<Laid>().add_systems(RenderStartup, make_press).add_systems(ExtractSchedule, take).add_systems(Render, send_over.in_set(RenderSystems::PrepareResources).run_if(resource_exists::<Press>));
        render.add_systems(Render, leave_the_window_to_us.in_set(RenderSystems::PrepareBindGroups));
        render.add_systems(Core2d, show_under.after(upscaling).run_if(resource_exists::<Press>));
    }
}

impl Plugin for PresentPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "present.wesl");
        app.init_resource::<Picture>();
        app.add_plugins(ExtractComponentPlugin::<Shown>::default());
        app.add_systems(Startup, |mut commands: Commands| {
            commands.spawn((Shown, Camera { order: 1, clear_color: ClearColorConfig::None, ..default() }, CameraRenderGraph::new(Show), Projection::Orthographic(OrthographicProjection::default_2d()), Msaa::Off));
        });
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render.init_resource::<Laid>().add_systems(RenderStartup, make_press).add_systems(ExtractSchedule, take).add_systems(Render, send.in_set(RenderSystems::PrepareResources).run_if(resource_exists::<Press>));
        let mut all = Schedule::new(Show);
        all.set_build_settings(ScheduleBuildSettings { auto_insert_apply_deferred: false, ..default() });
        all.add_systems(show.run_if(resource_exists::<Press>));
        render.add_schedule(all);
    }
}

/// Bevy would copy what the [`Over`] camera drew to the window, only for it to be painted over
/// by [`show_under`]. Without this component it does not; the camera cannot be set to
/// `CameraOutputMode::Skip`, because then nothing at all may reach the window through it.
fn leave_the_window_to_us(mut commands: Commands, views: Query<Entity, (With<Over>, With<ViewUpscalingPipeline>)>) {
    for view in &views {
        commands.entity(view).remove::<ViewUpscalingPipeline>();
    }
}

/// The sheet as the graphics card has it, and what of it is new.
#[derive(Resource, Default)]
struct Laid {
    turn: u32,
    size: UVec2,
    rows: Vec<bool>,
    data: Vec<u8>,
    texture: Option<(Texture, TextureView, UVec2)>,
    how: [u32; 12],
    world: Option<AssetId<Image>>,
    inset: Option<AssetId<Image>>,
    pipeline: Option<(TextureFormat, CachedRenderPipelineId)>,
}

fn take(mut laid: ResMut<Laid>, picture: Extract<Res<Picture>>, back: Extract<Res<ClearColor>>) {
    let laid = &mut *laid;
    let (size, turn) = (picture.size(), picture.turn);
    if turn != laid.turn || size != laid.size {
        let each = size.x as usize * 4;
        // Whatever was missed, all of it is sent again.
        let all = turn != laid.turn.wrapping_add(1) || size != laid.size;
        laid.rows.resize(size.y as usize, true);
        laid.data.resize(each * size.y as usize, 0);
        for n in 0..size.y as usize {
            if !all && !picture.rows[n] { continue }
            laid.rows[n] = true;
            laid.data[n * each..(n + 1) * each].copy_from_slice(&picture.sent[n * each..(n + 1) * each]);
        }
        (laid.turn, laid.size) = (turn, size);
    }
    let frame = picture.inset.as_ref().map_or([0.0; 4], |(_, f)| f.map(|n| n as f32)).map(f32::to_bits);
    (laid.world, laid.inset) = (Some(picture.world.id()), picture.inset.as_ref().map(|(i, _)| i.id()));
    let back = back.0.to_linear().to_f32_array().map(f32::to_bits);
    laid.how = [picture.each, picture.sheet_each.max(1), 0, 0, frame[0], frame[1], frame[2], frame[3], back[0], back[1], back[2], back[3]];
}

fn send(mut laid: ResMut<Laid>, press: Res<Press>, device: Res<RenderDevice>, queue: Res<RenderQueue>, cache: Res<PipelineCache>, views: Query<&ViewTarget, With<Shown>>) {
    let laid = &mut *laid;
    let size = laid.size;
    if size.x == 0 || size.y == 0 {
        return;
    }
    if laid.texture.as_ref().is_none_or(|t| t.2 != size) {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("the sheet"), size: Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8UnormSrgb, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, view_formats: &[],
        });
        let view = texture.create_view(&TextureViewDescriptor::default());
        laid.texture = Some((texture, view, size));
        laid.rows = vec![true; size.y as usize];
    }
    if let Some((texture, ..)) = &laid.texture {
        let each = size.x * 4;
        for r in pieces(&laid.rows) {
            queue.write_texture(
                TexelCopyTextureInfo { texture, mip_level: 0, origin: Origin3d { x: 0, y: r.start, z: 0 }, aspect: TextureAspect::All }, &laid.data[(r.start * each) as usize..(r.end * each) as usize],
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(each), rows_per_image: None }, Extent3d { width: size.x, height: r.end - r.start, depth_or_array_layers: 1 },
            );
        }
        laid.rows.fill(false);
    }
    let bytes: Vec<u8> = laid.how.iter().flat_map(|n| n.to_le_bytes()).collect();
    queue.write_buffer(&press.how, 0, &bytes);
    laid.make_ready(&press, &cache, views.iter().next());
}

fn send_over(mut laid: ResMut<Laid>, press: Res<Press>, queue: Res<RenderQueue>, cache: Res<PipelineCache>, images: Res<RenderAssets<GpuImage>>, views: Query<&ViewTarget, With<Over>>) {
    let laid = &mut *laid;
    laid.how[1..4].copy_from_slice(&[1, 1, u32::from(laid.world.is_none_or(|id| images.get(id).is_none()))]);
    let bytes: Vec<u8> = laid.how.iter().flat_map(|n| n.to_le_bytes()).collect();
    queue.write_buffer(&press.how, 0, &bytes);
    laid.make_ready(&press, &cache, views.iter().next());
}

impl Laid {
    /// The press is made for the kind of screen there is.
    fn make_ready(&mut self, press: &Press, cache: &PipelineCache, view: Option<&ViewTarget>) {
        let Some(view) = view else { return };
        let Some(format) = view.out_texture_view_format() else { return };
        if self.pipeline.is_none_or(|p| p.0 != format) {
            self.pipeline = Some((format, cache.queue_render_pipeline(press.pipeline(format))));
        }
    }
}

#[derive(Resource)]
struct Press {
    layout: BindGroupLayoutDescriptor,
    how: Buffer,
    shader: Handle<Shader>,
    vertex: VertexState,
}

fn make_press(mut commands: Commands, device: Res<RenderDevice>, assets: Res<AssetServer>, whole: Res<FullscreenShader>, mut laid: ResMut<Laid>) {
    let small = || texture_2d(TextureSampleType::Float { filterable: false });
    let layout = BindGroupLayoutDescriptor::new("present-layout", &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (small(), small(), small(), uniform_buffer_sized(false, NonZeroU64::new(HOW)))));
    let how = device.create_buffer(&BufferDescriptor { label: Some("present-how"), size: HOW, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
    // A graphics card that was lost and came back has none of what it was given before.
    *laid = Laid::default();
    commands.insert_resource(Press { layout, how, shader: load_embedded_asset!(&*assets, "present.wesl"), vertex: whole.to_vertex_state() });
}

impl Press {
    fn pipeline(&self, format: TextureFormat) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("present".into()), layout: vec![self.layout.clone()], vertex: self.vertex.clone(),
            fragment: Some(FragmentState { shader: self.shader.clone(), targets: vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })], ..default() }), ..default()
        }
    }

    /// Lays the world, the sheet and the inset on the window: black until there is something to show.
    fn print(&self, ctx: &mut RenderContext, cache: &PipelineCache, laid: &Laid, target: &ViewTarget, pictures: Option<[&TextureView; 3]>) {
        let Some(window) = target.out_texture_color_attachment(Some(LinearRgba::BLACK)) else { return };
        let bindings = pictures.map(|[world, sheet, inset]| ctx.render_device().create_bind_group("present-bindings", &cache.get_bind_group_layout(&self.layout), &BindGroupEntries::sequential((world, sheet, inset, self.how.as_entire_binding()))));
        let pipeline = laid.pipeline.and_then(|(_, id)| cache.get_render_pipeline(id));
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor { label: Some("present"), color_attachments: &[Some(window)], ..default() });
        if let (Some(pipeline), Some(bindings)) = (pipeline, &bindings) {
            pass.set_render_pipeline(pipeline);
            pass.set_bind_group(0, bindings, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

fn show(view: ViewQuery<&ViewTarget, With<Shown>>, press: Res<Press>, laid: Res<Laid>, images: Res<RenderAssets<GpuImage>>, cache: Res<PipelineCache>, mut ctx: RenderContext) {
    let of = |id: Option<AssetId<Image>>| id.and_then(|id| images.get(id)).map(|i| &i.texture_view);
    let pictures = of(laid.world).zip(laid.texture.as_ref()).map(|(world, (_, sheet, _))| [world, sheet, of(laid.inset).unwrap_or(world)]);
    press.print(&mut ctx, &cache, &laid, view.into_inner(), pictures);
}

fn show_under(view: ViewQuery<&ViewTarget, With<Over>>, press: Res<Press>, laid: Res<Laid>, images: Res<RenderAssets<GpuImage>>, cache: Res<PipelineCache>, mut ctx: RenderContext) {
    let of = |id: Option<AssetId<Image>>| id.and_then(|id| images.get(id)).map(|i| &i.texture_view);
    let target = view.into_inner();
    let sheet = target.main_texture_view();
    let world = of(laid.world).unwrap_or(sheet);
    press.print(&mut ctx, &cache, &laid, target, Some([world, sheet, of(laid.inset).unwrap_or(world)]));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::single_range_in_vec_init)]
    fn only_what_changed_is_sent() {
        let mut p = Picture::default();
        let mut data = vec![0; 8 * 4 * 40];
        p.lay(8, &data);
        assert_eq!((p.size(), pieces(&p.rows), p.turn), (UVec2::new(8, 40), vec![0..40], 1));
        p.lay(8, &data);
        assert_eq!((pieces(&p.rows), p.turn), (vec![0..40], 1), "the same again is nothing new, and nothing is forgotten of what is not taken yet");
        // What is near each other goes as one, the top and the foot of the sheet do not.
        for row in [2, 4, 30] { data[8 * 4 * row + 5] = 9 }
        p.lay(8, &data);
        assert_eq!((pieces(&p.rows), p.turn, p.sends()), (vec![2..5, 30..31], 2, 4 * 8 * 4));
        assert_eq!(p.sent, data);
        p.lay(4, &data);
        assert_eq!((p.size(), pieces(&p.rows)), (UVec2::new(4, 80), vec![0..80]));
    }

    #[test]
    fn pixels_are_whole() {
        assert_eq!(fit(UVec2::new(3440, 1440), 480, 0), (3, UVec2::new(1147, 480)));
        assert_eq!(fit(UVec2::new(1920, 1080), 0, 0), (1, UVec2::new(1920, 1080)));
        assert_eq!(fit(UVec2::new(1920, 1080), 480, 1), (3, UVec2::new(640, 360)));
    }
}
