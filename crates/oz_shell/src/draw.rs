//! Which graphics card draws, and how it is spoken to. Newer ones are left to Bevy: Vulkan, Metal or
//! Direct3D. One from before all these only knows OpenGL, which Bevy cannot open a window with by
//! itself on Linux; without it the processor would draw everything, a hundred times slower.

use bevy::{
    post_process::{bloom::Bloom, dof::DepthOfField},
    prelude::*,
    render::{
        RenderPlugin,
        renderer::{RenderAdapter, RenderAdapterInfo, RenderDevice, RenderInstance, RenderQueue},
        settings::{RenderCreation, WgpuSettings},
    },
    tasks::block_on,
    winit::DisplayHandleWrapper,
};
use wgpu::{Backends, DeviceType};

/// In the place of Bevy's `RenderPlugin`, which it is once it has found out what there is.
pub(crate) struct DrawPlugin;

impl Plugin for DrawPlugin {
    fn build(&self, app: &mut App) {
        let render_creation = choose(app);
        // OpenGL is one line all threads share, and whoever waits a second for it ends the program: a
        // slow machine takes longer than that over one shader. So there they are made in turn.
        let synchronous_pipeline_compilation = matches!(render_creation, RenderCreation::Manual(_));
        app.add_plugins(RenderPlugin { render_creation, synchronous_pipeline_compilation, ..default() });
        if synchronous_pipeline_compilation {
            app.add_systems(Last, plainly);
        }
    }
}

/// What Bevy draws in ways OpenGL has no words for, or old cards no pictures for: each of them would
/// end the program there. Taken off every eye right before it is drawn, whoever put it there.
fn plainly(mut commands: Commands, eyes: Query<Entity, Or<(With<Bloom>, With<DepthOfField>)>>) {
    eyes.iter().for_each(|e| { commands.entity(e).remove::<(Bloom, DepthOfField)>(); });
}

fn choose(app: &App) -> RenderCreation {
    let asked = Backends::from_env();
    let newer = Backends::PRIMARY & asked.unwrap_or(Backends::all());
    let old = asked.unwrap_or(Backends::all()).contains(Backends::GL);
    let there = kinds(newer);
    let any_card = there.iter().any(|k| *k != DeviceType::Cpu);
    if old && !any_card && let Some(found) = opengl(app, there.is_empty()) {
        return found;
    }
    // (Never OpenGL by way of Bevy: it ends in a window nothing can be shown in.)
    let backends = Some(if newer.is_empty() { Backends::PRIMARY } else { newer });
    // (How long the card takes is worth asking; how many corners it counted is not, and counting costs.)
    RenderCreation::Automatic(Box::new(WgpuSettings { backends, disabled_features: Some(wgpu::Features::PIPELINE_STATISTICS_QUERY), ..default() }))
}

/// All that can be spoken to in these ways.
fn kinds(backends: Backends) -> Vec<DeviceType> {
    if backends.is_empty() {
        return vec![];
    }
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends, ..wgpu::InstanceDescriptor::new_without_display_handle() });
    block_on(instance.enumerate_adapters(backends)).iter().map(|a| a.get_info().device_type).collect()
}

/// A card that knows OpenGL, opened for this desktop. `any`: also one the processor only plays.
fn opengl(app: &App, any: bool) -> Option<RenderCreation> {
    let display = app.world().get_resource::<DisplayHandleWrapper>()?.0.clone();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: Backends::GL, ..wgpu::InstanceDescriptor::new_with_display_handle(Box::new(display)) });
    let adapter = block_on(instance.enumerate_adapters(Backends::GL)).into_iter().find(|a| any || a.get_info().device_type != DeviceType::Cpu)?;
    let info = adapter.get_info();
    // Shaders that work out other things than pixels are the least Bevy can do with.
    if !adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::COMPUTE_SHADERS) {
        warn!("{} is too old even for OpenGL here", info.name);
        return None;
    }
    let mut limits = adapter.limits();
    // (Fewer than it takes for the shade in corners: its shaders do not translate, and would end the program.)
    limits.max_storage_textures_per_shader_stage = limits.max_storage_textures_per_shader_stage.min(4);
    let ask = wgpu::DeviceDescriptor { required_features: adapter.features(), required_limits: limits, ..default() };
    let (device, queue) = block_on(adapter.request_device(&ask)).inspect_err(|e| warn!("{} could not be opened: {e}", info.name)).ok()?;
    info!("{info:?}");
    Some(RenderCreation::manual(RenderDevice::from(device), RenderQueue::new(queue), RenderAdapterInfo::new(info), RenderAdapter::new(adapter), RenderInstance::new(instance)))
}
