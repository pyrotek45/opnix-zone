
// ---- What the engine puts in the place of the function above for old computers (`swift.rs`) ----
//
// The same sun, sky, lamps, metal and glow, by shorter sums: no shadows, and highlights only on
// what is smooth enough to have any. About half the work of the real thing for every pixel.
fn apply_pbr_lighting(in: pbr_types::PbrInput) -> vec4<f32> {
    let base = in.material.base_color;
    let metallic = in.material.metallic;
    let rough = in.material.perceptual_roughness;
    let NdotV = max(dot(in.N, in.V), 0.0001);
    let diffuse_color = base.rgb * (1.0 - metallic);
    let F0 = mix(0.16 * in.material.reflectance * in.material.reflectance, base.rgb, metallic);
    // How much of what is all around comes back off the surface as a reflection.
    let r = rough * vec4<f32>(-1.0, -0.0275, -0.572, 0.022) + vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let a004 = min(r.x * r.x, exp2(-9.28 * NdotV)) * r.x + r.y;
    let mirror = F0 * (-1.04 * a004 + r.z) + max(1.04 * a004 + r.w, 0.0);
    let shiny = metallic > 0.05 || rough < 0.6;

    // The sun.
    var light = vec3<f32>(0.0);
    for (var i = 0u; i < view_bindings::lights.n_directional_lights; i = i + 1u) {
        let sun = &view_bindings::lights.directional_lights[i];
        let L = (*sun).direction_to_light.xyz;
        let NdotL = saturate(dot(in.N, L));
        var back = diffuse_color;
        if shiny {
            let H = normalize(L + in.V);
            let NdotH = saturate(dot(in.N, H));
            let LdotH = saturate(dot(L, H));
            let a = max(rough * rough, 0.008);
            let d = NdotH * NdotH * (a * a - 1.0) + 1.0001;
            back += F0 * (a * a / (d * d * max(0.1, LdotH * LdotH) * (a * 4.0 + 2.0)));
        }
        light += back * (*sun).color.rgb * NdotL * 0.31831;
    }

    // Lamps, and the light of the marbles.
    let view_z = dot(vec4<f32>(
        view_bindings::view.view_from_world[0].z,
        view_bindings::view.view_from_world[1].z,
        view_bindings::view.view_from_world[2].z,
        view_bindings::view.view_from_world[3].z
    ), in.world_position);
    let cluster = clustering::view_fragment_cluster_index(in.frag_coord.xy, view_z, in.is_orthographic);
    var near = clustering::unpack_clusterable_object_index_ranges(cluster);
    for (var i = near.first_point_light_index_offset; i < near.first_spot_light_index_offset; i = i + 1u) {
        let lamp = &view_bindings::clustered_lights.data[clustering::get_clusterable_object_id(i)];
        let to = (*lamp).position_radius.xyz - in.world_position.xyz;
        let far = dot(to, to);
        let fall = lighting::getDistanceAttenuation(far, (*lamp).color_inverse_square_range.w);
        light += diffuse_color * (*lamp).color_inverse_square_range.rgb * (fall * saturate(dot(in.N, to) * inverseSqrt(max(far, 0.0001))) * 0.31831);
    }

    // The sky.
@if(ENVIRONMENT_MAP) {
    if view_bindings::light_probes.view_cubemap_index >= 0 {
        let N = vec3<f32>(in.N.xy, -in.N.z);
        let R = reflect(-in.V, in.N);
        @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
        let around = textureSampleLevel(view_bindings::diffuse_environment_maps[view_bindings::light_probes.view_cubemap_index], view_bindings::environment_map_sampler, N, 0.0).rgb;
        @else
        let around = textureSampleLevel(view_bindings::diffuse_environment_map, view_bindings::environment_map_sampler, N, 0.0).rgb;
        var seen = around;
        if shiny {
            let level = rough * f32(view_bindings::light_probes.smallest_specular_mip_level_for_view);
            @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
            seen = textureSampleLevel(view_bindings::specular_environment_maps[view_bindings::light_probes.view_cubemap_index], view_bindings::environment_map_sampler, vec3<f32>(R.xy, -R.z), level).rgb;
            @else
            seen = textureSampleLevel(view_bindings::specular_environment_map, view_bindings::environment_map_sampler, vec3<f32>(R.xy, -R.z), level).rgb;
        }
        light += (diffuse_color * (1.0 - mirror) * around + mirror * seen) * view_bindings::light_probes.intensity_for_view;
    }
}
    light += diffuse_color * view_bindings::lights.ambient_color.rgb;

    let glow = in.material.emissive;
    return vec4<f32>(view_bindings::view.exposure * light + glow.rgb * base.a * mix(1.0, view_bindings::view.exposure, glow.a), base.a);
}
