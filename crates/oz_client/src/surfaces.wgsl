// Textured surfaces (see `surfaces.rs`): the standard PBR material, with a procedural surface
// texture projected in world space from the three axes (triplanar) and blended by the normal.
// The vertex's first UV picks the texture: x = array layer (0 = none), y = tiles per metre.

#import bevy_pbr::{
    pbr_functions::alpha_discard,
    pbr_fragment::pbr_input_from_standard_material,
    mesh_view_bindings::view,
}

#ifdef PREPASS_PIPELINE
#import bevy_pbr::{
    prepass_io::{VertexOutput, FragmentOutput},
    pbr_deferred_functions::deferred_output,
}
#else
#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}
#endif

@group(2) @binding(100) var detail_maps: texture_2d_array<f32>;
@group(2) @binding(101) var detail_sampler: sampler;
@group(2) @binding(102) var normal_maps: texture_2d_array<f32>;
@group(2) @binding(103) var normal_sampler: sampler;
@group(2) @binding(104) var<uniform> strength: vec4<f32>;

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

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

#ifdef VERTEX_UVS_A
    let layer = i32(in.uv.x + 0.5);
    if (layer > 0) {
        let n = normalize(in.world_normal);
        // Sharp blend: mostly one projection per face, a short seam on slopes.
        var w = pow(abs(n), vec3<f32>(6.0));
        w = w / max(w.x + w.y + w.z, 1e-4);
        let p = in.world_position.xyz * in.uv.y;
        // Each face reads its texture upright (walls: v runs down).
        let uv_x = vec2<f32>(p.z * sign(n.x), -p.y);
        let uv_y = vec2<f32>(p.x, p.z * sign(n.y));
        let uv_z = vec2<f32>(-p.x * sign(n.z), -p.y);

        let dx = textureSample(detail_maps, detail_sampler, uv_x, layer);
        let dy = textureSample(detail_maps, detail_sampler, uv_y, layer);
        let dz = textureSample(detail_maps, detail_sampler, uv_z, layer);
        let mixed = dx * w.x + dy * w.y + dz * w.z;
        let detail = mixed.rgb * 2.0;
        let gloss = mixed.a;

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
        let wet = strength.w * mix(0.25, 1.0, smoothstep(0.4, 0.9, n.y)) * smoothstep(0.25, 0.6, vnoise(wp * 0.23 + vec3<f32>(5.0)) + gloss * 0.6);
        let colour = pbr_input.material.base_color.rgb * mix(vec3<f32>(1.0), detail * tint, k) * (1.0 - wet * 0.3);
        pbr_input.material.base_color = vec4<f32>(colour, pbr_input.material.base_color.a);

        // Relief: each projection's tangent-space normal, "whiteout" blended onto the face.
        var tx = unpack(textureSample(normal_maps, normal_sampler, uv_x, layer));
        var ty = unpack(textureSample(normal_maps, normal_sampler, uv_y, layer));
        var tz = unpack(textureSample(normal_maps, normal_sampler, uv_z, layer));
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
    }
#endif

    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);

#ifdef PREPASS_PIPELINE
    let out = deferred_output(in, pbr_input);
#else
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
#endif
    return out;
}
