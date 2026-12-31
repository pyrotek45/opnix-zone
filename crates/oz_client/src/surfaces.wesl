// Textured surfaces (see `surfaces.rs`): the standard PBR material, with a procedural surface
// texture projected in world space from the three axes (triplanar) and blended by the normal.
// The vertex's first UV picks the texture: x = array layer (0 = none), y = tiles per metre.

import bevy_pbr::render::{
    mesh_functions::get_local_from_world,
    pbr_functions::alpha_discard,
    pbr_fragment::pbr_input_from_standard_material,
    mesh_view_bindings::view,
};

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var detail_maps: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var detail_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var normal_maps: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var normal_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> strength: vec4<f32>;

fn unpack(t: vec4<f32>) -> vec3<f32> {
    return t.xyz * 2.0 - 1.0;
}

fn hash3(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3<f32>(127.1, 311.7, 74.7))) * 43758.5453);
}

// Smooth value noise in world space, 0..1.
fn vnoise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash3(i), hash3(i + vec3<f32>(1.0, 0.0, 0.0)), u.x), mix(hash3(i + vec3<f32>(0.0, 1.0, 0.0)), hash3(i + vec3<f32>(1.0, 1.0, 0.0)), u.x), u.y);
    let b = mix(mix(hash3(i + vec3<f32>(0.0, 0.0, 1.0)), hash3(i + vec3<f32>(1.0, 0.0, 1.0)), u.x), mix(hash3(i + vec3<f32>(0.0, 1.0, 1.0)), hash3(i + vec3<f32>(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(a, b, u.z);
}

// One texture seen from the three axes: its colour (and gloss), and the bumps on each side.
struct Cover {
    detail: vec4<f32>,
    tx: vec3<f32>,
    ty: vec3<f32>,
    tz: vec3<f32>,
}

fn cover_at(layer: i32, p: vec3<f32>, n: vec3<f32>, w: vec3<f32>, ddx: vec3<f32>, ddy: vec3<f32>) -> Cover {
    // Each face reads its texture upright (walls: v runs down).
    let uv_x = vec2<f32>(p.z * sign(n.x), -p.y);
    let uv_y = vec2<f32>(p.x, p.z * sign(n.y));
    let uv_z = vec2<f32>(-p.x * sign(n.z), -p.y);
    var out: Cover;
    out.detail = vec4<f32>(0.0);
    out.tx = vec3<f32>(0.0, 0.0, 1.0);
    out.ty = out.tx;
    out.tz = out.tx;
    // Most faces look along one axis: only the projections that show are sampled.
    if (w.x > 0.0) {
        out.detail += textureSampleGrad(detail_maps, detail_sampler, uv_x, layer, ddx.zy, ddy.zy) * w.x;
        out.tx = unpack(textureSampleGrad(normal_maps, normal_sampler, uv_x, layer, ddx.zy, ddy.zy));
    }
    if (w.y > 0.0) {
        out.detail += textureSampleGrad(detail_maps, detail_sampler, uv_y, layer, ddx.xz, ddy.xz) * w.y;
        out.ty = unpack(textureSampleGrad(normal_maps, normal_sampler, uv_y, layer, ddx.xz, ddy.xz));
    }
    if (w.z > 0.0) {
        out.detail += textureSampleGrad(detail_maps, detail_sampler, uv_z, layer, ddx.xy, ddy.xy) * w.z;
        out.tz = unpack(textureSampleGrad(normal_maps, normal_sampler, uv_z, layer, ddx.xy, ddy.xy));
    }
    return out;
}

// The ground (see `oz_core::worldgen::cover`): where the codes start, what a layer counts for in
// one, and how many times a texture goes into a metre.
const CODED: f32 = 1000.0;
const PER_LAYER: i32 = 64;
const GROUND_TILES: f32 = 0.19;

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

@if(VERTEX_UVS_A) {
    let layer = i32(in.uv.x + 0.5);
    if (layer > 0) {
        let n = normalize(in.world_normal);
        // Sharp blend: mostly one projection per face, a short seam on slopes.
        var w = pow(abs(n), vec3<f32>(6.0));
        w = w / max(w.x + w.y + w.z, 1e-4);
        let ground = in.uv.x >= CODED;
        let p = in.world_position.xyz * select(in.uv.y, GROUND_TILES, ground);

        // (Skipping a sample needs its footprint worked out up front.)
        let ddx = dpdx(p);
        let ddy = dpdy(p);
        w = w * vec3<f32>(w > vec3<f32>(0.02));
        w = w / max(w.x + w.y + w.z, 1e-4);
        var cover: Cover;
        if (ground) {
            // Two kinds of cover, the one's high spots coming up through the other.
            let code = layer - i32(CODED);
            let much = in.uv.y;
            if (much < 0.02) {
                cover = cover_at(code / PER_LAYER, p, n, w, ddx, ddy);
            } else if (much > 0.98) {
                cover = cover_at(code % PER_LAYER, p, n, w, ddx, ddy);
            } else {
                let one = cover_at(code / PER_LAYER, p, n, w, ddx, ddy);
                let other = cover_at(code % PER_LAYER, p, n, w, ddx, ddy);
                let ragged = vnoise(in.world_position.xyz * 1.7) - 0.5;
                let lift = dot(other.detail.rgb - one.detail.rgb, vec3<f32>(0.8)) + ragged * 0.5;
                let t = smoothstep(0.0, 1.0, clamp((much - 0.5) * 1.9 + 0.5 + lift * (1.0 - abs(2.0 * much - 1.0)), 0.0, 1.0));
                cover.detail = mix(one.detail, other.detail, t);
                cover.tx = mix(one.tx, other.tx, t);
                cover.ty = mix(one.ty, other.ty, t);
                cover.tz = mix(one.tz, other.tz, t);
            }
        } else {
            cover = cover_at(layer, p, n, w, ddx, ddy);
        }
        var tx = cover.tx;
        var ty = cover.ty;
        var tz = cover.tz;
        let detail = cover.detail.rgb * 2.0;
        let gloss = cover.detail.a;

        // Far away the detail calms down, so distant walls do not shimmer.
        let distance = length(in.world_position.xyz - view.world_position);
        let fade = clamp(1.0 - (distance - strength.z) / (strength.z * 1.5), 0.25, 1.0);
        let k = strength.x * fade;
        // Large, slow variation in world space so repeats never line up: patches a little
        // darker or lighter, warmer or cooler, every few metres.
        let wp = in.world_position.xyz;
        let broad = vnoise(wp * 0.11) * 0.6 + vnoise(wp * 0.37 + vec3<f32>(17.0)) * 0.4;
        let tint = mix(vec3<f32>(0.86, 0.87, 0.9), vec3<f32>(1.08, 1.05, 1.0), broad);
        // Rain (strength.w): floors and ledges turn dark and glassy, walls a little.
        var wet = 0.0;
        if (strength.w > 0.0) {
            wet = strength.w * mix(0.25, 1.0, smoothstep(0.4, 0.9, n.y)) * smoothstep(0.25, 0.6, vnoise(wp * 0.23 + vec3<f32>(5.0)) + gloss * 0.6);
        }
        let colour = pbr_input.material.base_color.rgb * mix(vec3<f32>(1.0), detail * tint, k) * (1.0 - wet * 0.3);
        pbr_input.material.base_color = vec4<f32>(colour, pbr_input.material.base_color.a);

        // Relief: each projection's tangent-space normal, "whiteout" blended onto the face.
        let r = strength.y * fade;
        tx = vec3<f32>(tx.xy * r * vec2<f32>(sign(n.x), -1.0) + n.zy, abs(tx.z) * n.x);
        ty = vec3<f32>(ty.xy * r * vec2<f32>(1.0, sign(n.y)) + n.xz, abs(ty.z) * n.y);
        tz = vec3<f32>(tz.xy * r * vec2<f32>(-sign(n.z), -1.0) + n.xy, abs(tz.z) * n.z);
        let bumped = normalize(tx.zyx * w.x + ty.xzy * w.y + tz.xyz * w.z);
        pbr_input.N = bumped;
        // Recesses (mortar, plank gaps, rivet shadows) read a touch rougher and darker;
        // polished texels (the gloss map) and wet ones turn smooth and catch the lamps.
        let rough = clamp(pbr_input.material.perceptual_roughness + (1.0 - dot(detail, vec3<f32>(0.333))) * 0.1, 0.3, 1.0);
        let shine = clamp(max(gloss * k, wet * 0.9), 0.0, 1.0);
        pbr_input.material.perceptual_roughness = mix(rough, 0.14, shine);
        pbr_input.material.reflectance = mix(pbr_input.material.reflectance, vec3<f32>(0.6), shine * 0.6);
    } else if (in.uv.x < -0.5) {
        // Vehicles: camouflage, scratches, dust and mud, fixed to the thing itself.
        let to_local = get_local_from_world(in.instance_index);
        let q = (to_local * vec4<f32>(in.world_position.xyz, 1.0)).xyz;
        let kind = i32(-in.uv.x + 0.5);
        let n = normalize(in.world_normal);
        var colour = pbr_input.material.base_color.rgb;
        var polish = in.uv.y;
        if (kind <= 2) {
            // Two more colours in soft-edged patches, bigger along the hull than across it.
            let s = q * vec3<f32>(0.95, 1.15, 0.7);
            let warp = vec3<f32>(vnoise(s * 2.3), vnoise(s * 2.3 + vec3<f32>(9.0)), vnoise(s * 2.3 + vec3<f32>(21.0))) * 0.7;
            let one = vnoise(s * 1.15 + warp + vec3<f32>(3.7));
            let two = vnoise(s * 1.05 + warp.yzx + vec3<f32>(31.2));
            colour = mix(colour, colour * vec3<f32>(0.24, 0.33, 0.30), smoothstep(0.52, 0.545, one));
            colour = mix(colour, colour * vec3<f32>(0.80, 0.44, 0.34), smoothstep(0.56, 0.585, two) * (1.0 - smoothstep(0.49, 0.52, one)));
        }
        if (kind == 5) {
            // Burnt out: soot, bare scale going to rust, ash where it was hottest.
            let s = q * 1.7;
            let rust = smoothstep(0.48, 0.66, vnoise(s) * 0.7 + vnoise(q * 7.0) * 0.3);
            let ash = smoothstep(0.62, 0.8, vnoise(s * 1.4 + vec3<f32>(13.0)));
            colour = mix(colour * 0.55, vec3<f32>(0.17, 0.062, 0.025) * (0.6 + 0.8 * vnoise(q * 17.0)), rust * 0.85);
            colour = mix(colour, vec3<f32>(0.21, 0.20, 0.19), ash * 0.6 * clamp(n.y + 0.4, 0.0, 1.0));
        }
        // Faded in patches, streaked where the rain has run, chipped down to the primer.
        let fade = vnoise(q * 1.9 + vec3<f32>(50.0));
        colour = colour * (0.86 + 0.24 * fade);
        let streak = vnoise(vec3<f32>(q.x * 17.0, q.y * 1.3, q.z * 17.0));
        colour = colour * (1.0 - 0.13 * smoothstep(0.55, 0.9, streak) * (1.0 - abs(n.y)));
        if (kind <= 2) {
            let chip = smoothstep(0.80, 0.84, vnoise(q * 15.0)) * smoothstep(0.45, 0.65, vnoise(q * 2.6 + vec3<f32>(77.0)));
            colour = mix(colour, vec3<f32>(0.13, 0.12, 0.11), chip * 0.8);
            polish = polish + chip * 0.4;
        }
        // Dust settles on what faces up; mud is thrown up from below.
        let dust = vec3<f32>(0.40, 0.31, 0.20);
        colour = mix(colour, dust, 0.16 * clamp(n.y, 0.0, 1.0) * (0.5 + fade));
        if (kind == 2 || kind == 4) {
            let splash = q.y - 0.42 * vnoise(vec3<f32>(q.x * 3.0, q.y, q.z * 3.0)) - 0.12 * vnoise(q * 11.0);
            let mud = 1.0 - smoothstep(0.02, 0.34, splash);
            colour = mix(colour, vec3<f32>(0.15, 0.105, 0.065) * (0.8 + 0.5 * fade), mud * 0.85);
            polish = polish * (1.0 - mud);
        }
        let to_eye = normalize(view.world_position - in.world_position.xyz);
        let glance = pow(1.0 - clamp(dot(n, to_eye), 0.0, 1.0), 3.0);
        let sky = 0.35 + 0.65 * clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
        pbr_input.material.base_color = vec4<f32>(colour + vec3<f32>(0.75, 0.85, 1.0) * glance * sky * polish * 0.22, pbr_input.material.base_color.a);
        pbr_input.material.perceptual_roughness = mix(0.92, 0.3, polish);
        pbr_input.material.reflectance = mix(pbr_input.material.reflectance, vec3<f32>(0.8), polish);
    } else if (in.uv.y > 0.01) {
        // An even, polished finish (guns, robots, cars): smooth enough to catch the lights,
        // with a soft sheen along edges turned away from the eye, like a sky reflected.
        let polish = in.uv.y;
        let n = normalize(in.world_normal);
        let to_eye = normalize(view.world_position - in.world_position.xyz);
        let glance = pow(1.0 - clamp(dot(n, to_eye), 0.0, 1.0), 3.0);
        let sky = 0.35 + 0.65 * clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
        let base = pbr_input.material.base_color.rgb;
        pbr_input.material.base_color = vec4<f32>(base * (1.0 + 0.12 * polish * n.y) + vec3<f32>(0.75, 0.85, 1.0) * glance * sky * polish * 0.28, pbr_input.material.base_color.a);
        pbr_input.material.perceptual_roughness = mix(0.9, 0.24, polish);
        pbr_input.material.reflectance = mix(pbr_input.material.reflectance, vec3<f32>(0.85), polish);
    }
}

    pbr_input.material.base_color = alpha_discard(pbr_input.material.flags, pbr_input.material.alpha_cutoff, pbr_input.material.base_color);

@if(PREPASS_PIPELINE)
    let out = deferred_output(in, pbr_input);
@if(!PREPASS_PIPELINE)
    var out: FragmentOutput;
@if(!PREPASS_PIPELINE)
    out.color = apply_pbr_lighting(pbr_input);
@if(!PREPASS_PIPELINE)
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
