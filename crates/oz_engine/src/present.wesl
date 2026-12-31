// The world, the sheet of words over it, and one more picture in its frame over that: each pixel of
// the screen is written once, and nothing is read but the one small pixel it shows.
struct How {
    // How many of the screen's pixels each of the world's covers, and each of the sheet's. Nought
    // for the world: however many it takes to fill the screen, and smoothly.
    each: vec2<u32>,
    // Whether the sheet's colours are already spread by how solid they are, and whether there
    // is a world at all.
    spread: u32,
    bare: u32,
    // Left, top, width and height of that frame. No width, no picture.
    frame: vec4<f32>,
    // What is behind it all when there is no world.
    back: vec4<f32>,
}
@group(0) @binding(0) var world: texture_2d<f32>;
@group(0) @binding(1) var sheet: texture_2d<f32>;
@group(0) @binding(2) var inset: texture_2d<f32>;
@group(0) @binding(3) var<uniform> how: How;

fn at(p: vec2<u32>, size: vec2<u32>) -> vec2<u32> {
    return min(p, size - vec2(1u));
}

// Between the four nearest pixels, holding on to each of them a little: crisper than evenly.
fn smooth_world(spot: vec2<f32>, screen: vec2<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(world));
    let q = spot / screen * size - 0.5;
    let i = floor(q);
    let f = q - i;
    let end = size - 1.0;
    let a = textureLoad(world, vec2<u32>(clamp(i, vec2(0.0), end)), 0).rgb;
    let b = textureLoad(world, vec2<u32>(clamp(i + vec2(1.0, 0.0), vec2(0.0), end)), 0).rgb;
    let c = textureLoad(world, vec2<u32>(clamp(i + vec2(0.0, 1.0), vec2(0.0), end)), 0).rgb;
    let d = textureLoad(world, vec2<u32>(clamp(i + 1.0, vec2(0.0), end)), 0).rgb;
    let s = mix(f, f * f * (3.0 - 2.0 * f), 0.75);
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

@fragment
fn fragment(@builtin(position) spot: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<u32>(spot.xy);
    var c = how.back.rgb;
    if how.bare == 0u {
        if how.each.x == 0u {
            c = smooth_world(spot.xy, vec2<f32>(textureDimensions(sheet) * how.each.y));
        } else {
            c = textureLoad(world, at(p / how.each.x, textureDimensions(world)), 0).rgb;
        }
    }
    let ink = textureLoad(sheet, at(p / how.each.y, textureDimensions(sheet)), 0);
    if how.spread == 1u {
        c = c * (1.0 - ink.a) + ink.rgb;
    } else {
        c = mix(c, ink.rgb, ink.a);
    }
    let in_frame = (spot.xy - how.frame.xy) / max(how.frame.zw, vec2(1.0));
    if how.frame.z > 0.0 && all(in_frame >= vec2(0.0)) && all(in_frame < vec2(1.0)) {
        let size = textureDimensions(inset);
        c = textureLoad(inset, at(vec2<u32>(in_frame * vec2<f32>(size)), size), 0).rgb;
    }
    return vec4(c, 1.0);
}
