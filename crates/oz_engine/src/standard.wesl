// `StandardMaterial`, under the light of `lean.wgsl`: a colour, how rough and how
// metallic, what it gives off, and a picture for the colour and the glow if it has them. Put in the place of Bevy's own.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_bindings::mesh,
    mesh_view_bindings::view,
    pbr_bindings,
    pbr_functions::{alpha_discard, prepare_world_normal},
    pbr_types,
};
import oz_engine::lean::{Skin, Seen, painted};

@if(BINDLESS) import bevy_render::bindless::{bindless_samplers_filtering, bindless_textures_2d};

/// The way a bumpy surface looks. Which way its picture lies is told from the spots beside this one,
/// so a mesh needs no tangents for it.
fn leaning(n: vec3<f32>, at: vec3<f32>, uv: vec2<f32>, bump: vec3<f32>) -> vec3<f32> {
    let px = cross(dpdy(at), n);
    let py = cross(n, dpdx(at));
    let t = px * dpdx(uv.x) + py * dpdy(uv.x);
    let b = px * dpdx(uv.y) + py * dpdy(uv.y);
    // (Which way round the screen counts is not the same everywhere.)
    let k = inverseSqrt(max(max(dot(t, t), dot(b, b)), 1e-20)) * select(-1.0, 1.0, dot(px, dpdx(at)) > 0.0);
    return normalize(t * k * bump.x + b * k * bump.y + n * bump.z);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    @if(BINDLESS)
    let slot = mesh[in.instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
    @if(BINDLESS)
    let it = &pbr_bindings::material_array[pbr_bindings::material_indices[slot].material];
    @if(!BINDLESS)
    let it = &pbr_bindings::material;
    let flags = (*it).flags;
    var color = (*it).base_color;
    var rough = (*it).perceptual_roughness;
    var metallic = (*it).metallic;
    var plain = false;
    // A corner can say by itself what it is made of (`lean::finish`): many finishes, one mesh.
    @if(VERTEX_COLORS) {
        color *= vec4<f32>(in.color.rgb, min(in.color.a, 1.0));
        if (in.color.a > 1.5) {
            let said = in.color.a - 2.0;
            plain = said < 16.0;
            metallic = floor(said % 16.0) / 15.0;
            rough = fract(said);
        }
    }
    @if(VERTEX_UVS_A)
    if (!plain && (flags & pbr_types::STANDARD_MATERIAL_FLAGS_BASE_COLOR_TEXTURE_BIT) != 0u) {
        let uv = ((*it).uv_transform * vec3<f32>(in.uv, 1.0)).xy;
        @if(BINDLESS)
        color *= textureSampleBias(bindless_textures_2d[pbr_bindings::material_indices[slot].base_color_texture], bindless_samplers_filtering[pbr_bindings::material_indices[slot].base_color_sampler], uv, view.mip_bias);
        @if(!BINDLESS)
        color *= textureSampleBias(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, uv, view.mip_bias);
    }
    color = alpha_discard(flags, (*it).alpha_cutoff, color);

    let n = prepare_world_normal(in.world_normal, (flags & pbr_types::STANDARD_MATERIAL_FLAGS_DOUBLE_SIDED_BIT) != 0u, is_front);
    var glow = (*it).emissive;
    @if(VERTEX_UVS_A)
    if ((flags & pbr_types::STANDARD_MATERIAL_FLAGS_EMISSIVE_TEXTURE_BIT) != 0u) {
        let uv = ((*it).uv_transform * vec3<f32>(in.uv, 1.0)).xy;
        var picture = vec3<f32>(1.0);
        @if(BINDLESS)
        picture = textureSampleBias(bindless_textures_2d[pbr_bindings::material_indices[slot].emissive_texture], bindless_samplers_filtering[pbr_bindings::material_indices[slot].emissive_sampler], uv, view.mip_bias).rgb;
        @if(!BINDLESS)
        picture = textureSampleBias(pbr_bindings::emissive_texture, pbr_bindings::emissive_sampler, uv, view.mip_bias).rgb;
        glow = vec4<f32>(glow.rgb * picture, glow.a);
    }
    var bumpy = normalize(n);
    @if(STANDARD_MATERIAL_NORMAL_MAP) {
        @if(VERTEX_UVS_A)
        if (!plain) {
            let uv = ((*it).uv_transform * vec3<f32>(in.uv, 1.0)).xy;
            var bump = vec3<f32>(0.5, 0.5, 1.0);
            @if(BINDLESS)
            bump = textureSampleBias(bindless_textures_2d[pbr_bindings::material_indices[slot].normal_map_texture], bindless_samplers_filtering[pbr_bindings::material_indices[slot].normal_map_sampler], uv, view.mip_bias).rgb;
            @if(!BINDLESS)
            bump = textureSampleBias(pbr_bindings::normal_map_texture, pbr_bindings::normal_map_sampler, uv, view.mip_bias).rgb;
            bumpy = leaning(bumpy, in.world_position.xyz, uv, bump * 2.0 - 1.0);
        }
    }
    let skin = Skin(color, glow, (*it).reflectance, metallic, rough, flags);
    var out: FragmentOutput;
    out.color = painted(skin, Seen(in.position, in.world_position, n, bumpy, in.instance_index));
    return out;
}
