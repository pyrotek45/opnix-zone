// Textured surfaces (see `surfaces.rs`): a procedural surface texture projected from the axis each
// face looks along, and from two where it lies between them. On what stands still that is worked out
// in the world, so that walls meet without a seam; on what moves, on the thing itself, so that the
// texture goes and turns with it.
// The vertex's first UV picks the texture: x = array layer (0 = none; a quarter more: it may be laid down
// in shifted patches), y = tiles per metre.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_world_from_local,
    mesh_view_bindings::view,
    pbr_bindings,
};
import oz_engine::lean::{Skin, Seen, painted};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var detail_maps: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var detail_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var normal_maps: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var normal_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> strength: vec4<f32>;
/// x: 1 on what moves.
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var<uniform> moves: vec4<f32>;

fn hash3(p: vec3<f32>) -> f32 {
    // Without a sine, which is dear, and not the same on every card.
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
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

/// What a face that looks along one axis has on it there: its colour and gloss, and which way
/// it seems to face.
struct Face {
    detail: vec4<f32>,
    n: vec3<f32>,
}

// Which patches of a loose texture lie here: each is the same texture, but from somewhere else in it.
struct Patches {
    one: vec2<f32>,
    two: vec2<f32>,
    share: f32,
}

// How many patches there are from the lowest to the highest of the noise, and how wide the seam is.
const PATCHES: f32 = 5.0;
const SEAM: f32 = 0.16;
// How often the noise turns within the length of one tile: more than once, or its neighbour looks the same.
const PATCHES_PER_TILE: f32 = 1.15;

fn patches(p: vec3<f32>) -> Patches {
    let v = vnoise(p) * PATCHES;
    let i = floor(v);
    let shift = vec2<f32>(0.7548, 0.5698);
    return Patches(fract(shift * i), fract(shift * (i + 1.0)), smoothstep(0.5 - SEAM, 0.5 + SEAM, v - i));
}

fn face(axis: i32, layer: i32, p: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>, n: vec3<f32>, r: f32, lies: Patches) -> Face {
    // Each reads its texture upright (walls: v runs down).
    let s = select(vec3<f32>(-1.0), vec3<f32>(1.0), n >= vec3<f32>(0.0));
    var uv = vec4<f32>(0.0);
    var g = vec4<f32>(0.0);
    if (axis == 0) {
        uv = vec4<f32>(p.z * s.x, -p.y, 0.0, 0.0);
        g = vec4<f32>(dx.z * s.x, -dx.y, dy.z * s.x, -dy.y);
    } else if (axis == 1) {
        uv = vec4<f32>(p.x, p.z * s.y, 0.0, 0.0);
        g = vec4<f32>(dx.x, dx.z * s.y, dy.x, dy.z * s.y);
    } else {
        uv = vec4<f32>(-p.x * s.z, -p.y, 0.0, 0.0);
        g = vec4<f32>(-dx.x * s.z, -dx.y, -dy.x * s.z, -dy.y);
    }
    var out: Face;
    // Of two patches the second is asked for only along the seam between them.
    let first = select(lies.one, lies.two, lies.share >= 0.999);
    out.detail = textureSampleGrad(detail_maps, detail_sampler, uv.xy + first, layer, g.xy, g.zw);
    var t = textureSampleGrad(normal_maps, normal_sampler, uv.xy + first, layer, g.xy, g.zw).xyz * 2.0 - 1.0;
    if (lies.share > 0.001 && lies.share < 0.999) {
        out.detail = mix(out.detail, textureSampleGrad(detail_maps, detail_sampler, uv.xy + lies.two, layer, g.xy, g.zw), lies.share);
        t = mix(t, textureSampleGrad(normal_maps, normal_sampler, uv.xy + lies.two, layer, g.xy, g.zw).xyz * 2.0 - 1.0, lies.share);
    }
    // Relief, "whiteout" blended onto the face.
    if (axis == 0) {
        out.n = vec3<f32>(abs(t.z) * n.x, -t.y * r + n.y, t.x * r * s.x + n.z);
    } else if (axis == 1) {
        out.n = vec3<f32>(t.x * r + n.x, abs(t.z) * n.y, t.y * r * s.y + n.z);
    } else {
        out.n = vec3<f32>(-t.x * r * s.z + n.x, -t.y * r + n.y, abs(t.z) * n.z);
    }
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let it = &pbr_bindings::material;
    var skin = Skin((*it).base_color, (*it).emissive, (*it).reflectance, (*it).metallic, (*it).perceptual_roughness, (*it).flags);
    @if(VERTEX_COLORS)
    skin.color *= in.color;
    skin.color.a = 1.0;
    let n = normalize(in.world_normal);
    var bumped = n;

    @if(VERTEX_UVS_A) {
    let layer = i32(in.uv.x + 0.5);
    let seen_at = in.world_position.xyz;
    // Where on the texture, in metres, and which way it looks there. Turned back with the thing,
    // but not shrunk or stretched with it: a plank is as wide on a small box as on a large one.
    var wp = seen_at;
    var facing = n;
    var turned = mat3x3<f32>(1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0);
    if (moves.x > 0.5) {
        let place = get_world_from_local(in.instance_index);
        turned = mat3x3<f32>(normalize(place[0].xyz), normalize(place[1].xyz), normalize(place[2].xyz));
        wp = (seen_at - place[3].xyz) * turned;
        facing = n * turned;
    }
    let p = wp * in.uv.y;
    let dx = dpdx(p);
    let dy = dpdy(p);
    let distance = length(seen_at - view.world_position);
    if (layer > 0) {
        // Sharp blend: one projection for each face, a short seam on slopes.
        let a = abs(facing);
        var w = a * a * a;
        w = w * w;
        var first = 0;
        if (w.y > w.x && w.y >= w.z) { first = 1; } else if (w.z > w.x) { first = 2; }
        var second = 0;
        if (first == 0) { second = select(2, 1, w.y > w.z); } else if (first == 1) { second = select(2, 0, w.x > w.z); } else { second = select(1, 0, w.x > w.y); }

        // Far away the detail calms down, so distant walls do not shimmer.
        let fade = clamp(1.0 - (distance - strength.z) / (strength.z * 1.5), 0.25, 1.0);
        let r = strength.y * fade;
        var lies = Patches(vec2<f32>(0.0), vec2<f32>(0.0), 0.0);
        if (fract(in.uv.x) > 0.125 && fract(in.uv.x) < 0.5) { lies = patches(p * PATCHES_PER_TILE); }
        var got = face(first, layer, p, dx, dy, facing, r, lies);
        let share = w[second] / (w[first] + w[second]);
        if (share > 0.03) {
            let other = face(second, layer, p, dx, dy, facing, r, lies);
            let k = (share - 0.03) * 1.0638;
            got.detail = mix(got.detail, other.detail, k);
            got.n = mix(got.n, other.n, k);
        }
        bumped = normalize(turned * got.n);
        let detail = got.detail.rgb * 2.0;
        let gloss = got.detail.a;
        let k = strength.x * fade;
        // Large, slow variation so repeats never line up: patches a little
        // darker or lighter, warmer or cooler, every few metres.
        let broad = vnoise(wp * 0.11) * 0.6 + vnoise(wp * 0.37 + vec3<f32>(17.0)) * 0.4;
        let tint = mix(vec3<f32>(0.86, 0.87, 0.9), vec3<f32>(1.08, 1.05, 1.0), broad);
        // Rain (strength.w): floors and ledges turn dark and glassy, walls a little.
        var wet = 0.0;
        if (strength.w > 0.0) {
            wet = strength.w * mix(0.25, 1.0, smoothstep(0.4, 0.9, n.y)) * smoothstep(0.25, 0.6, vnoise(wp * 0.23 + vec3<f32>(5.0)) + gloss * 0.6);
        }
        skin.color = vec4<f32>(skin.color.rgb * mix(vec3<f32>(1.0), detail * tint, k) * (1.0 - wet * 0.3), 1.0);

        // Recesses (mortar, plank gaps, rivet shadows) read a touch rougher and darker;
        // polished texels (the gloss map) and wet ones turn smooth and catch the lamps.
        let rough = clamp(skin.rough + (1.0 - dot(detail, vec3<f32>(0.333))) * 0.1, 0.3, 1.0);
        let shine = clamp(max(gloss * k, wet * 0.9), 0.0, 1.0);
        skin.rough = mix(rough, 0.14, shine);
        skin.reflectance = mix(skin.reflectance, vec3<f32>(0.6), shine * 0.6);
    }
    }

    var out: FragmentOutput;
    out.color = painted(skin, Seen(in.position, in.world_position, n, bumped, in.instance_index));
    return out;
}
