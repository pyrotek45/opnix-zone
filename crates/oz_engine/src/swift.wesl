
// ---- What the engine puts in the place of the function above (see `swift.rs`) ------------------
//
// The same sums as Bevy's, to the last digit that shows, but nothing is worked out before it is
// known to matter: no shadow is looked up for a lamp that does not reach or shines from behind,
// and what is the same for every lamp is worked out once.

fn swift_pow5(x: f32) -> f32 {
    let y = x * x;
    return y * y * x;
}

/// What is the same for every light on one pixel.
struct SwiftSkin {
    N: vec3<f32>,
    V: vec3<f32>,
    NdotV: f32,
    // Burley's view term, without what depends on the light.
    edge: f32,
    a: f32,
    dull: vec3<f32>,
    F0: vec3<f32>,
    F90: f32,
    // What the light that bounces twice adds.
    boost: vec3<f32>,
}

/// The highlight for light from `L`, for each unit of it.
fn swift_shine(s: ptr<function, SwiftSkin>, L: vec3<f32>, NdotL: f32, a: f32) -> vec3<f32> {
    let H = normalize(L + (*s).V);
    let NdotH = saturate(dot((*s).N, H));
    let LdotH = saturate(dot(L, H));
    let NdotV = (*s).NdotV;
    let a2 = a * a;
    let k = a / (1.0 - NdotH * NdotH + NdotH * NdotH * a2);
    let v = NdotL * sqrt((NdotV - a2 * NdotV) * NdotV + a2) + NdotV * sqrt((NdotL - a2 * NdotL) * NdotL + a2);
    let F = (*s).F0 + ((*s).F90 - (*s).F0) * swift_pow5(1.0 - LdotH);
    return F * (*s).boost * (k * k * 0.31830989 * 0.5 / v);
}

/// What comes back off the matt part of it.
fn swift_dull(s: ptr<function, SwiftSkin>, L: vec3<f32>, NdotL: f32) -> vec3<f32> {
    let LdotH = saturate(dot(L, normalize(L + (*s).V)));
    let bend = 2.0 * (*s).a * LdotH * LdotH - 0.5;
    return (*s).dull * ((1.0 + bend * swift_pow5(1.0 - NdotL)) * (1.0 + bend * (*s).edge) * 0.31830989);
}

@if(!PREPASS_FRAGMENT && !(OZ_WHOLE_LIGHT))
fn apply_pbr_lighting(in: pbr_types::PbrInput) -> vec4<f32> {
    let color = in.material.base_color;
    let metallic = in.material.metallic;
    let rough = in.material.perceptual_roughness;
    let shaded = (in.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u;
    let F_ab = lighting::F_AB(rough, max(dot(in.N, in.V), 0.0001));

    var s: SwiftSkin;
    s.N = in.N;
    s.V = in.V;
    s.NdotV = max(dot(in.N, in.V), 0.0001);
    s.edge = swift_pow5(1.0 - s.NdotV);
    s.a = lighting::perceptualRoughnessToRoughness(rough);
    s.dull = calculate_diffuse_color(color.rgb, metallic, 0.0, 0.0);
    s.F0 = calculate_F0(color.rgb, metallic, in.material.reflectance);
    s.F90 = saturate(dot(s.F0, vec3<f32>(50.0 * 0.33)));
    s.boost = 1.0 + s.F0 * (1.0 / (F_ab.x + F_ab.y) - 1.0);

    let view_z = dot(vec4<f32>(
        view_bindings::view.view_from_world[0].z,
        view_bindings::view.view_from_world[1].z,
        view_bindings::view.view_from_world[2].z,
        view_bindings::view.view_from_world[3].z
    ), in.world_position);
    let cluster = clustering::view_fragment_cluster_index(in.frag_coord.xy, view_z, in.is_orthographic);
    var ranges = clustering::unpack_clusterable_object_index_ranges(cluster);
    var direct = vec3<f32>(0.0);

    // Lamps, round ones first and then spots. (Said with `if`s inside one another: some drivers
    // never come out of a loop with `continue`s.)
    for (var i = ranges.first_point_light_index_offset; i < ranges.first_rect_light_index_offset; i = i + 1u) {
        let id = clustering::get_clusterable_object_id(i);
        let lamp = &view_bindings::clustered_lights.data[id];
        let to = (*lamp).position_radius.xyz - in.world_position.xyz;
        let radius = (*lamp).position_radius.w;
        let far2 = dot(to, to);
        let reach = far2 * (*lamp).color_inverse_square_range.w;
        // (A lamp with a size shows its upper edge a little longer.)
        if (reach < 1.0 && dot(in.N, to) + radius > 0.0 && any((*lamp).color_inverse_square_range.rgb > vec3<f32>(0.0))) {
            let ease = 1.0 - reach * reach;
            let far = sqrt(far2);
            let L = to / far;
            var k = ease * ease / max(far2, 0.0001);
            let spot = i >= ranges.first_spot_light_index_offset;
            if (spot) {
                var way = vec3<f32>((*lamp).light_custom_data.x, 0.0, (*lamp).light_custom_data.y);
                way.y = sqrt(max(0.0, 1.0 - way.x * way.x - way.z * way.z));
                if (((*lamp).flags & mesh_view_types::POINT_LIGHT_FLAGS_SPOT_LIGHT_Y_NEGATIVE) != 0u) {
                    way.y = -way.y;
                }
                let cone = saturate(dot(-way, L) * (*lamp).light_custom_data.z + (*lamp).light_custom_data.w);
                k *= cone * cone;
            }
            if (k > 0.0 && shaded && ((*lamp).flags & mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
                if (spot) {
                    k *= shadows::fetch_spot_shadow(id, in.world_position, in.world_normal, (*lamp).shadow_map_near_z, in.frag_coord.xy);
                } else {
                    k *= shadows::fetch_point_shadow(id, in.world_position, in.world_normal, in.frag_coord.xy);
                }
            }
            if (k > 0.0) {
                let NdotL = saturate(dot(in.N, L));
                var back = swift_dull(&s, L, NdotL) * NdotL;
                if (radius > 0.0) {
                    // The highlight of a ball of light: from whichever part of it is nearest the
                    // way the eye is thrown back.
                    let R = reflect(-in.V, in.N);
                    let across = max(0.0001, dot(to, R)) * R - to;
                    let nearest = normalize(to + across * saturate(radius * inverseSqrt(dot(across, across))));
                    let wide = saturate(s.a + radius / (2.0 * far));
                    let less = s.a / wide;
                    let NdotS = saturate(dot(in.N, nearest));
                    let solid = radius * radius / far2;
                    back += swift_shine(&s, nearest, NdotS, mix(s.a, wide, lighting::specular_fix_remap(s.a)))
                        * (less * less * NdotS * saturate(NdotS / max(NdotS + solid, 1e-4)));
                } else {
                    back += swift_shine(&s, L, NdotL, s.a) * NdotL;
                }
                direct += back * (*lamp).color_inverse_square_range.rgb * k;
            }
        }
    }

    // The sun and the moon.
    for (var i = 0u; i < view_bindings::lights.n_directional_lights; i = i + 1u) {
        let sun = &view_bindings::lights.directional_lights[i];
        let L = (*sun).direction_to_light.xyz;
        let NdotL = saturate(dot(in.N, L));
        if (NdotL > 0.0 && any((*sun).color.rgb > vec3<f32>(0.0))) {
            var k = NdotL;
            if (shaded && ((*sun).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
                k *= shadows::fetch_directional_shadow(i, in.world_position, in.world_normal, view_z, in.frag_coord.xy) * in.directional_shadow_factor;
            }
            if (k > 0.0) {
                direct += (swift_dull(&s, L, NdotL) + swift_shine(&s, L, NdotL, s.a)) * (*sun).color.rgb * k;
            }
        }
    }

    // What comes from all around.
    var around = vec3<f32>(0.0);
    var known = false;
    @if(IRRADIANCE_VOLUME) {
        around += irradiance_volume::irradiance_volume_light(in.world_position.xyz, in.N, &ranges) * s.dull * in.diffuse_occlusion;
        known = true;
    }
    @if(ENVIRONMENT_MAP) {
        var sky: lighting::LightingInput;
        sky.layers[LAYER_BASE].NdotV = s.NdotV;
        sky.layers[LAYER_BASE].N = in.N;
        sky.layers[LAYER_BASE].R = reflect(-in.V, in.N);
        sky.layers[LAYER_BASE].perceptual_roughness = rough;
        sky.layers[LAYER_BASE].roughness = s.a;
        sky.P = in.world_position.xyz;
        sky.V = in.V;
        sky.diffuse_color = s.dull;
        sky.metallic = metallic;
        sky.F0_dielectric = calculate_F0_dielectric(in.material.reflectance);
        sky.F0_metallic = color.rgb;
        sky.F_ab = F_ab;
        let light = environment_map::environment_map_light(&sky, &ranges, known);
        around += light.diffuse * in.diffuse_occlusion + light.specular * in.specular_occlusion;
    }
    if (any(view_bindings::lights.ambient_color.rgb > vec3<f32>(0.0))) {
        around += ambient::ambient_light(in.world_position, in.N, in.V, s.NdotV, s.dull, s.F0, rough, in.diffuse_occlusion);
    }

    let glow = in.material.emissive.rgb * color.a * mix(1.0, view_bindings::view.exposure, in.material.emissive.a);
    return vec4<f32>(view_bindings::view.exposure * (direct + around) + glow, color.a);
}
