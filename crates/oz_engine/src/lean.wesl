// The light on everything (see `lean.rs`): what Bevy's own shader works out for matt and slightly
// shiny things, without what no game here has: glass, clear coats, brushed metal, light maps.
// Nothing is asked of a light that does not reach, or of anything the fog has altogether.

import bevy_pbr::{
    render::{
        clustered_forward as clustering,
        mesh_bindings::mesh,
        mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
        mesh_view_bindings as view_bindings,
        mesh_view_types,
        pbr_ambient::ambient_light,
        pbr_lighting::{EnvBRDFApprox, F_AB},
        pbr_types,
        shadows,
    },
};

@if(DISTANCE_FOG) import bevy_pbr::render::pbr_functions::apply_fog;
@if(PREMULTIPLY_ALPHA) import bevy_pbr::render::pbr_functions::premultiply_alpha;
@if(TONEMAP_IN_SHADER) import bevy_core_pipeline::tonemapping::{tone_mapping, screen_space_dither};
@if(TONEMAP_IN_SHADER) import bevy_render::maths::powsafe;
@if(SCREEN_SPACE_AMBIENT_OCCLUSION) import bevy_pbr::ssao::utils::ssao_multibounce;

const FLAT: f32 = 0.31830989;
/// Rougher than this, a highlight is too wide to be told from the light round it.
const SHINY: f32 = 0.6;

// The light worked out beforehand, where there is some. Not by way of the clusters, as Bevy goes:
// there is never more than a volume or two, and to ask those is quicker than to look them up.
@if(IRRADIANCE_VOLUME)
fn baked(at: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    // (First which one, then what it says: some drivers do not survive a `return` out of a loop.)
    var one_of = -1;
    var within = vec3<f32>(0.0);
    let many = view_bindings::light_probes.irradiance_volume_count;
    for (var i = 0; i < many; i = i + 1) {
        let there = (transpose(view_bindings::light_probes.irradiance_volumes[i].light_from_world_transposed) * vec4<f32>(at, 1.0)).xyz;
        if (one_of < 0 && all(abs(there) <= vec3<f32>(0.5))) {
            one_of = i;
            within = there;
        }
    }
    var light = vec3<f32>(0.0);
    if (one_of >= 0) {
        let it = &view_bindings::light_probes.irradiance_volumes[one_of];
        @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
        let picture = view_bindings::irradiance_volumes[(*it).cubemap_index];
        @if(!MULTIPLE_LIGHT_PROBES_IN_ARRAY)
        let picture = view_bindings::irradiance_volume;
        let whole = vec3<f32>(textureDimensions(picture));
        let size = whole / vec3<f32>(1.0, 2.0, 3.0);
        let spot = clamp((within + 0.5) * size, vec3<f32>(0.5), size - 0.5) / whole;
        let back = select(vec3<f32>(0.0), vec3<f32>(0.5), n < vec3<f32>(0.0));
        let x = textureSampleLevel(picture, view_bindings::irradiance_volume_sampler, spot + vec3<f32>(0.0, back.x, 0.0), 0.0).rgb;
        let y = textureSampleLevel(picture, view_bindings::irradiance_volume_sampler, spot + vec3<f32>(0.0, back.y, 1.0 / 3.0), 0.0).rgb;
        let z = textureSampleLevel(picture, view_bindings::irradiance_volume_sampler, spot + vec3<f32>(0.0, back.z, 2.0 / 3.0), 0.0).rgb;
        let part = n * n;
        light = (x * part.x + y * part.y + z * part.z) * (*it).intensity;
    }
    return light;
}

// What is mirrored from the picture of all that is round about, where the eye was given one: one look
// into it. What it would give to dull things as well is left to the light worked out beforehand.
@if(ENVIRONMENT_MAP)
fn mirrored(way: vec3<f32>, blur: f32) -> vec3<f32> {
    let all = &view_bindings::light_probes;
    if ((*all).view_cubemap_index < 0) {
        return vec3<f32>(0.0);
    }
    let to = vec3<f32>(way.xy, -way.z);
    let level = blur * f32((*all).smallest_specular_mip_level_for_view);
    @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    return textureSampleLevel(view_bindings::specular_environment_maps[(*all).view_cubemap_index], view_bindings::environment_map_sampler, to, level).rgb * (*all).intensity_for_view;
    @if(!MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    return textureSampleLevel(view_bindings::specular_environment_map, view_bindings::environment_map_sampler, to, level).rgb * (*all).intensity_for_view;
}

struct Skin {
    color: vec4<f32>,
    emissive: vec4<f32>,
    reflectance: vec3<f32>,
    metallic: f32,
    rough: f32,
    /// Of `StandardMaterial`.
    flags: u32,
}

struct Seen {
    /// Where on the screen, where in the world, how the surface lies and how it seems to.
    frag: vec4<f32>,
    at: vec4<f32>,
    flat_n: vec3<f32>,
    n: vec3<f32>,
    instance: u32,
}

fn pow5(x: f32) -> f32 {
    let y = x * x;
    return y * y * x;
}

/// What one light makes of the surface, for each unit of it.
fn one(l: vec3<f32>, n: vec3<f32>, v: vec3<f32>, nv5: f32, a: f32, dull: vec3<f32>, f0: vec3<f32>) -> vec3<f32> {
    let h = normalize(l + v);
    let nl = saturate(dot(n, l));
    let nh = saturate(dot(n, h));
    let lh = saturate(dot(l, h));
    // Burley's: a rough thing is lighter at its edges.
    let edge = 2.0 * a * lh * lh - 0.5;
    let soft = (1.0 + edge * pow5(1.0 - nl)) * (1.0 + edge * nv5) * FLAT;
    // GGX, with the shape of it folded together.
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0001;
    let shine = a2 * FLAT / (d * d * max(0.1, lh * lh) * (4.0 * a + 2.0));
    return (dull * soft + f0 * shine) * nl;
}

fn lit(s: Skin, p: Seen, view_far: vec3<f32>) -> vec3<f32> {
    let view_z = dot(vec4<f32>(
        view_bindings::view.view_from_world[0].z,
        view_bindings::view.view_from_world[1].z,
        view_bindings::view.view_from_world[2].z,
        view_bindings::view.view_from_world[3].z
    ), p.at);
    let ortho = view_bindings::view.clip_from_view[3].w == 1.0;
    let v = normalize(view_far);
    let n = p.n;
    let nv = max(dot(n, v), 0.0001);
    let nv5 = pow5(1.0 - nv);
    let r = clamp(s.rough, 0.089, 1.0);
    let a = r * r;
    let dull = s.color.rgb * (1.0 - s.metallic);
    let f0 = 0.16 * s.reflectance * s.reflectance * (1.0 - s.metallic) + s.color.rgb * s.metallic;
    let shaded = (mesh[p.instance].flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u;

    let shiny = s.rough < SHINY || s.metallic > 0.5;

    var light = vec3<f32>(0.0);
    let cluster = clustering::view_fragment_cluster_index(p.frag.xy, view_z, ortho);
    let range = clustering::unpack_clusterable_object_index_ranges(cluster);
    // Said with `if`s inside one another: some drivers never come out of a loop with `continue`s.
    for (var i = range.first_point_light_index_offset; i < range.first_rect_light_index_offset; i = i + 1u) {
        let id = clustering::get_clusterable_object_id(i);
        let it = &view_bindings::clustered_lights.data[id];
        let to = (*it).position_radius.xyz - p.at.xyz;
        let far2 = max(dot(to, to), 0.0001);
        let reach = far2 * (*it).color_inverse_square_range.w;
        let l = to * inverseSqrt(far2);
        // (A size below nothing: what it lights is known already, and only its highlight is wanted.)
        let gleam = (*it).position_radius.w < 0.0;
        if (reach < 1.0 && (shiny || !gleam) && dot(n, l) > 0.0) {
            let ease = 1.0 - reach * reach;
            // A lamp with a size to it does not burn out what is right beside it.
            let size = (*it).position_radius.w;
            var k = ease * ease / (far2 + size * size);
            let spot = i >= range.first_spot_light_index_offset;
            if (spot) {
                var way = vec3<f32>((*it).light_custom_data.x, 0.0, (*it).light_custom_data.y);
                way.y = sqrt(max(0.0, 1.0 - way.x * way.x - way.z * way.z));
                if (((*it).flags & mesh_view_types::POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u) {
                    way.y = -way.y;
                }
                let cone = saturate(dot(-way, l) * (*it).light_custom_data.z + (*it).light_custom_data.w);
                k *= cone * cone;
            }
            if (k > 0.0 && shaded && ((*it).flags & mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
                if (spot) {
                    k *= shadows::fetch_spot_shadow(id, p.at, p.flat_n, (*it).shadow_map_near_z, p.frag.xy);
                } else {
                    k *= shadows::fetch_point_shadow(id, p.at, p.flat_n, p.frag.xy);
                }
            }
            light += one(l, n, v, nv5, a, select(dull, vec3<f32>(0.0), gleam), f0) * (*it).color_inverse_square_range.rgb * k;
        }
    }

    for (var i = 0u; i < view_bindings::lights.n_directional_lights; i = i + 1u) {
        let it = &view_bindings::lights.directional_lights[i];
        let l = (*it).direction_to_light.xyz;
        if (dot(n, l) > 0.0 && dot((*it).color.rgb, vec3<f32>(1.0)) > 0.0) {
            var k = 1.0;
            if (shaded && ((*it).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
                k = shadows::fetch_directional_shadow(i, p.at, p.flat_n, view_z, p.frag.xy);
            }
            light += one(l, n, v, nv5, a, dull, f0) * (*it).color.rgb * k;
        }
    }

    var open = vec3<f32>(1.0);
    @if(SCREEN_SPACE_AMBIENT_OCCLUSION)
    open = ssao_multibounce(textureLoad(view_bindings::screen_space_ambient_occlusion_texture, vec2<i32>(p.frag.xy), 0i).r, s.color.rgb);
    @if(IRRADIANCE_VOLUME)
    light += baked(p.at.xyz, n) * dull * open;
    light += ambient_light(p.at, n, v, nv, dull, f0, s.rough, open);
    @if(ENVIRONMENT_MAP)
    light += mirrored(reflect(-v, n), s.rough) * EnvBRDFApprox(f0, F_AB(s.rough, nv)) * open;

    let glow = s.emissive.rgb * s.color.a * mix(1.0, view_bindings::view.exposure, s.emissive.a);
    return light * view_bindings::view.exposure + glow;
}

/// Fog that thickens evenly with distance, brighter toward the sun. Bevy's looks up the sun's
/// shadow for every pixel of it, which costs as much as lighting the thing and hardly shows.
@if(DISTANCE_FOG)
fn hazed(color: vec3<f32>, from_eye: vec3<f32>) -> vec3<f32> {
    let fog = &view_bindings::fog;
    let far = length(from_eye);
    var haze = (*fog).base_color.rgb;
    if ((*fog).directional_light_color.a > 0.0) {
        for (var i = 0u; i < view_bindings::lights.n_directional_lights; i = i + 1u) {
            let sun = &view_bindings::lights.directional_lights[i];
            let toward = max(dot(from_eye / far, (*sun).direction_to_light.xyz), 0.0);
            haze += pow(toward, (*fog).directional_light_exponent) * (*sun).color.rgb * view_bindings::view.exposure
                * (*fog).directional_light_color.rgb * (*fog).directional_light_color.a;
        }
    }
    let thick = (*fog).base_color.a * saturate((far - (*fog).be.x) / ((*fog).be.y - (*fog).be.x));
    return mix(color, haze, thick);
}

/// The colour that goes on the screen: lit, unless it is a light itself, and then in the fog.
fn painted(s: Skin, p: Seen) -> vec4<f32> {
    let view_far = view_bindings::view.world_position.xyz - p.at.xyz;
    var out = s.color;
    var clear = true;
    @if(DISTANCE_FOG)
    let foggy = (s.flags & pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT) != 0u;
    @if(DISTANCE_FOG)
    let fog = &view_bindings::fog;
    // Nothing of it is left: only the colour of the fog.
    @if(DISTANCE_FOG)
    clear = !(foggy && (*fog).mode == mesh_view_types::FOG_MODE_LINEAR && (*fog).base_color.a >= 1.0 && dot(view_far, view_far) >= (*fog).be.y * (*fog).be.y);
    if (clear && (s.flags & pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u) {
        out = vec4<f32>(lit(s, p, view_far), out.a);
    }
    @if(DISTANCE_FOG)
    if (foggy) {
        if ((*fog).mode == mesh_view_types::FOG_MODE_LINEAR) {
            out = vec4<f32>(hazed(out.rgb, -view_far), out.a);
        } else {
            out = apply_fog(view_bindings::fog, out, p.at.xyz, view_bindings::view.world_position.xyz, p.frag.xy);
        }
    }
    @if(TONEMAP_IN_SHADER) {
        out = tone_mapping(out, view_bindings::view.color_grading);
        @if(DEBAND_DITHER) {
            let even = powsafe(out.rgb, 1.0 / 2.2) + screen_space_dither(p.frag.xy);
            out = vec4<f32>(powsafe(even, 2.2), out.a);
        }
    }
    @if(PREMULTIPLY_ALPHA)
    out = premultiply_alpha(s.flags, out);
    return out;
}
