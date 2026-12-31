// Everything seen through the windows, worked out point by point: sky and clouds, a city with
// rooms behind its windows and traffic in its streets, ground, water, leaves and planets.

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, globals},
};

@if(TONEMAP_IN_SHADER) import bevy_core_pipeline::tonemapping::tone_mapping;

struct Place {
    // The way to the sun or moon, and how strong it is.
    sun: vec4<f32>,
    // Its colour, and how big its disc is (radians).
    sun_color: vec4<f32>,
    // Straight up, and how cloudy.
    up: vec4<f32>,
    // The horizon, and how far one can see (metres).
    mid: vec4<f32>,
    // Straight down, and which place it is.
    down: vec4<f32>,
    // What is drawn, and two numbers of its own.
    what: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> place: Place;

// (Not every shape has colours of its own.)
fn tint(in: VertexOutput) -> vec4<f32> {
    @if(VERTEX_COLORS)
    return in.color;
    @else
    return vec4<f32>(1.0);
}

const PI: f32 = 3.14159265;

fn bits(n: vec3<i32>) -> f32 {
    var v = vec3<u32>(bitcast<u32>(n.x), bitcast<u32>(n.y), bitcast<u32>(n.z)) * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v = v ^ (v >> vec3<u32>(16u));
    v.x += v.y * v.z; v.y += v.z * v.x;
    return f32((v.x ^ v.y) >> 8u) / 16777216.0;
}
fn h2(p: vec2<f32>, s: f32) -> f32 { return bits(vec3<i32>(vec2<i32>(floor(p)), i32(s))); }

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(h2(i, 0.0), h2(i + vec2(1.0, 0.0), 0.0), u.x), mix(h2(i + vec2(0.0, 1.0), 0.0), h2(i + vec2(1.0, 1.0), 0.0), u.x), u.y);
}
fn fbm(p0: vec2<f32>, n: i32) -> f32 {
    var p = p0;
    var k = 0.5;
    var sum = 0.0;
    for (var i = 0; i < n; i++) {
        sum += noise(p) * k;
        p = vec2(p.x * 1.62 - p.y * 1.21, p.x * 1.21 + p.y * 1.62) + 17.3;
        k *= 0.5;
    }
    return sum;
}

fn kind() -> i32 { return i32(place.down.w); }
fn glow_of_sun(dir: vec3<f32>) -> vec3<f32> {
    let s = max(dot(dir, place.sun.xyz), 0.0);
    return place.sun_color.rgb * place.sun.w * (pow(s, 5.0) * 0.10 + pow(s, 40.0) * 0.28 + pow(s, 400.0) * 0.9);
}

// The air alone: what far things fade into.
fn air(dir: vec3<f32>) -> vec3<f32> {
    let y = dir.y;
    var c = mix(place.mid.rgb, place.up.rgb, 1.0 - exp(-max(y, 0.0) * 3.4));
    c = mix(c, place.down.rgb, 1.0 - exp(min(y, 0.0) * 7.0));
    return c + glow_of_sun(dir) * smoothstep(-0.25, 0.05, y);
}

fn clouds(dir: vec3<f32>, under: vec3<f32>, quick: bool) -> vec3<f32> {
    let cover = place.up.w;
    if (cover <= 0.0 || dir.y < 0.015) { return under; }
    let p = dir.xz / (dir.y + 0.10) * 1.15 + globals.time * vec2(0.0045, 0.002) + 31.0;
    let n = select(6, 3, quick);
    let warp = vec2(noise(p * 0.7), noise(p * 0.7 + 9.0)) * 0.9;
    let d0 = fbm(p + warp, n);
    let edge = 0.74 - cover * 0.46;
    let d = smoothstep(edge, edge + 0.26, d0);
    if (d <= 0.0) { return under; }
    let toward = normalize(place.sun.xz + vec2(0.0001)) * 0.16;
    let d1 = fbm(p + warp + toward, n);
    let lit = clamp(0.5 + (d0 - d1) * 5.0, 0.0, 1.0);
    let s = max(dot(dir, place.sun.xyz), 0.0);
    let night = place.sun.w < 0.5;
    var bright = place.sun_color.rgb * min(place.sun.w, 1.0) * (0.75 + 0.9 * pow(s, 8.0)) + place.up.rgb * 0.35;
    var dark = mix(place.mid.rgb, place.up.rgb, 0.55) * 0.72;
    if (kind() <= 1) {
        // Over a city the light comes from below.
        dark = place.mid.rgb * 0.62; bright = place.mid.rgb * 1.25 + place.sun_color.rgb * place.sun.w * 0.25;
    } else if (night) { bright = place.sun_color.rgb * (0.10 + 0.5 * pow(s, 20.0)); dark = place.mid.rgb * 0.35; }
    let thick = smoothstep(0.0, 0.9, d);
    let c = mix(bright, dark, clamp(thick * 0.75 - lit * 0.55 + 0.22, 0.0, 1.0));
    return mix(under, mix(c, air(dir), exp(-dir.y * 9.0) * 0.85), d * smoothstep(0.015, 0.10, dir.y) * 0.96);
}

fn stars(dir: vec3<f32>) -> vec3<f32> {
    var sum = vec3(0.0);
    let a = abs(dir);
    var q = vec3(dir.xy / a.z, 0.0);
    if (a.x > a.y && a.x > a.z) { q = vec3(dir.yz / a.x, 1.0 + step(0.0, dir.x)); }
    else if (a.y > a.z) { q = vec3(dir.xz / a.y, 3.0 + step(0.0, dir.y)); }
    else { q.z = 5.0 + step(0.0, dir.z); }
    for (var l = 0; l < 2; l++) {
        let g = q.xy * (70.0 + 90.0 * f32(l));
        let i = floor(g);
        let s = q.z * 7.0 + f32(l) * 50.0;
        let r = h2(i, s);
        if (r > 0.94) {
            let at = vec2(h2(i, s + 1.0), h2(i, s + 2.0)) * 0.6 + 0.2;
            let far = length(g - i - at);
            let big = pow(h2(i, s + 3.0), 16.0);
            let wide = clamp(length(fwidth(g)) * 0.6, 0.02, 0.12);
            let k = exp(-pow(far / (wide * (0.8 + big)), 2.0)) * (0.05 + 0.25 * pow(h2(i, s + 5.0), 3.0) + big * 2.6) * (0.85 + 0.15 * sin(globals.time * 3.0 + r * 900.0));
            sum += mix(vec3(1.0, 0.75, 0.55), vec3(0.65, 0.8, 1.0), h2(i, s + 4.0)) * k;
        }
    }
    return sum;
}

fn sun_disc(dir: vec3<f32>) -> vec3<f32> {
    let size = place.sun_color.w;
    if (size <= 0.0) { return vec3(0.0); }
    let z = place.sun.xyz;
    let x = normalize(cross(vec3(0.0, 1.0, 0.0), z));
    let q = vec2(dot(dir, x), dot(dir, cross(z, x))) / size;
    let r = length(q);
    if (r > 1.1 || dot(dir, z) < 0.0) { return vec3(0.0); }
    let rim = 1.0 - smoothstep(0.97, 1.0 + fwidth(r), r);
    if (place.sun.w < 0.5) {
        // A moon, with its seas and craters, a little past half.
        let n = vec3(q, sqrt(max(1.0 - r * r, 0.0)));
        let seas = smoothstep(0.42, 0.62, fbm(q * 2.3 + 5.0, 4));
        let rough = fbm(q * 9.0, 4);
        let day = smoothstep(-0.12, 0.35, dot(n, normalize(vec3(0.75, 0.25, 0.62))));
        return vec3(1.0, 0.97, 0.9) * (1.05 - 0.5 * seas) * (0.65 + 0.6 * rough) * day * rim * 1.5;
    }
    return place.sun_color.rgb * rim * 14.0;
}

fn whole_sky(dir: vec3<f32>) -> vec3<f32> {
    let k = kind();
    var c = air(dir);
    if (k == 5) {
        c = stars(dir) * 1.4;
        let band = exp(-pow(dot(dir, normalize(vec3(0.35, 0.8, 0.3))) * 3.2, 2.0));
        let q = vec2(atan2(dir.x, dir.z) * 2.0, dir.y * 4.0);
        let dust = fbm(q * 1.4 + 3.0, 6);
        c += band * (vec3(0.055, 0.045, 0.075) + vec3(0.10, 0.04, 0.06) * smoothstep(0.35, 0.75, dust)) * smoothstep(0.75, 0.3, fbm(q * 2.6, 5)) * 1.3;
        return c + sun_disc(dir);
    }
    if (k == 7) {
        // Light coming down through water.
        let a = atan2(dir.x, dir.z);
        let ray = noise(vec2(a * 9.0 + globals.time * 0.07, globals.time * 0.11)) * noise(vec2(a * 23.0 - globals.time * 0.05, 4.0 + globals.time * 0.13));
        return c + place.up.rgb * ray * smoothstep(-0.1, 0.9, dir.y) * 1.4 + vec3(0.5, 0.9, 1.0) * pow(max(dir.y, 0.0), 9.0) * 0.5 * (0.6 + 0.8 * noise(dir.xz * 12.0 + globals.time * 0.4));
    }
    if (place.sun.w < 0.5 && k != 1) { c += stars(dir) * smoothstep(0.0, 0.35, dir.y) * select(1.0, 0.22, k == 0); }
    c += sun_disc(dir) * smoothstep(-0.01, 0.01, dir.y);
    return clouds(dir, c, false);
}

fn haze(c: vec3<f32>, at: vec3<f32>) -> vec3<f32> {
    let way = at - view.world_position;
    let far = length(way);
    let dir = way / far;
    let k = 1.0 - exp(-pow(far / place.mid.w, 1.25));
    return mix(c, air(normalize(vec3(dir.x, max(dir.y, 0.0) * 0.6 + 0.02, dir.z))), k);
}

// Sun and sky on something dull.
fn light(albedo: vec3<f32>, n: vec3<f32>, shade: f32) -> vec3<f32> {
    let day = max(dot(n, place.sun.xyz), 0.0);
    let sky_light = mix(place.down.rgb * 0.35 + place.mid.rgb * 0.18, place.up.rgb * 0.55 + place.mid.rgb * 0.5, n.y * 0.5 + 0.5);
    return albedo * (place.sun_color.rgb * place.sun.w * day * shade * 1.45 + sky_light);
}

// ---- City ----------------------------------------------------------------------------------

fn facade(in: VertexOutput) -> vec3<f32> {
    let n = normalize(in.world_normal);
    let at = in.world_position.xyz;
    let to_eye = normalize(view.world_position - at);
    let seed = floor(tint(in).r * 4095.0 + 0.5);
    let style = tint(in).g;
    let street = at.y + 95.0;
    let r = vec4(bits(vec3(i32(seed), 1, 2)), bits(vec3(i32(seed), 3, 4)), bits(vec3(i32(seed), 5, 6)), bits(vec3(i32(seed), 7, 8)));
    let glassy = style > 0.6;
    let brick = style < 0.28;
    var wall = mix(vec3(0.30, 0.28, 0.26), vec3(0.46, 0.43, 0.38), r.x);
    if (brick) { wall = mix(vec3(0.24, 0.10, 0.07), vec3(0.34, 0.2, 0.14), r.x); }
    if (glassy) { wall = mix(vec3(0.05, 0.06, 0.075), vec3(0.14, 0.15, 0.17), r.x); }

    let tall = select(3.3, 3.7, glassy) + r.y * 0.5;
    let wide = select(select(2.6, 1.9, brick), 1.55, glassy) + r.z * 0.7;
    let q = vec2(in.uv.x / wide, in.uv.y / tall);
    let cell = floor(q);
    let f = q - cell;
    let fw = max(fwidth(q), vec2(0.0001));
    let blur = clamp(max(fw.x, fw.y) * 1.4 - 0.25, 0.0, 1.0);

    // The hole in the wall.
    let lo = select(vec2(0.20, 0.24) + r.xw * 0.06, vec2(0.035, 0.10), glassy);
    let hi = select(vec2(0.80, 0.86) - r.zw * 0.05, vec2(0.965, 0.985), glassy);
    let e = smoothstep(lo - fw * 0.5, lo + fw * 0.5, f) * (1.0 - smoothstep(hi - fw * 0.5, hi + fw * 0.5, f));
    var pane = e.x * e.y;
    let share = (hi.x - lo.x) * (hi.y - lo.y);
    pane = mix(pane, share, blur);

    // The wall itself: courses, stains, a ledge at each floor.
    let grime = fbm(in.uv * vec2(0.35, 0.09) + seed, 4);
    var skin = wall * (0.62 + 0.7 * grime);
    if (brick) { let b = in.uv * vec2(4.0, 12.0); skin *= mix(0.86 + 0.28 * h2(vec2(b.x + floor(b.y) * 0.5, b.y), seed), 1.0, clamp(fwidth(b.y), 0.0, 1.0)); }
    skin *= mix(1.0 - 0.4 * (1.0 - smoothstep(0.0, 0.05, f.y)), 0.97, blur);
    skin *= 1.0 - 0.35 * smoothstep(0.1, 0.0, lo.x - f.x) * step(f.x, lo.x) * (1.0 - blur) * step(lo.y, f.y);
    let lamp = exp(-street / 17.0) * (0.75 + 0.25 * sin(in.uv.x * 0.26));
    let town = vec3(1.0, 0.58, 0.28) * (lamp * 1.3 + 0.06) + place.mid.rgb * 0.7;
    var c = skin * (town + place.sun_color.rgb * place.sun.w * max(dot(n, place.sun.xyz), 0.0) * 1.4 + place.up.rgb * 0.6);

    // Rooms behind the glass, with a depth of their own.
    let office = h2(vec2(cell.y, 3.0), seed) > 0.93;
    let who = h2(vec2(floor(cell.x * 0.5), cell.y), seed + 7.0);
    let busy = 0.12 + 0.30 * r.w * r.w + select(0.0, 0.05, glassy);
    let on = select(step(who, busy), step(h2(cell, seed + 1.0), 0.7), office);
    let tint = h2(vec2(floor(cell.x * 0.5), cell.y), seed + 2.0);
    var warm = mix(vec3(1.0, 0.56, 0.24), vec3(1.0, 0.78, 0.5), tint);
    if (glassy || office) { warm = mix(vec3(1.0, 0.74, 0.46), vec3(0.86, 0.92, 1.0), pow(h2(vec2(cell.y, 9.0), seed), 2.5)); }
    let power = 0.16 + 0.75 * pow(h2(cell, seed + 4.0), 1.6);
    var room = vec3(0.0);
    if (blur < 0.98) {
        let side = normalize(cross(vec3(0.0, 1.0, 0.0), n));
        let d = vec3(-dot(to_eye, side), -to_eye.y, max(dot(to_eye, n), 0.02));
        let p = vec3(f.x * wide, f.y * tall, 0.0);
        let deep = 3.4 + 2.5 * r.z;
        let tx = select(p.x, wide - p.x, d.x > 0.0) / max(abs(d.x), 0.001);
        let ty = select(p.y, tall - p.y, d.y > 0.0) / max(abs(d.y), 0.001);
        let tz = deep / d.z;
        let t = min(tx, min(ty, tz));
        let hit = p + d * t;
        var tone = vec3(0.62, 0.58, 0.52) * (0.6 + 0.5 * h2(cell, seed + 5.0));
        if (t == ty) {
            if (d.y > 0.0) {
                tone = vec3(0.85);
                let bulb = abs(vec2(hit.x - wide * 0.5, hit.z - deep * 0.45));
                if (max(bulb.x - wide * 0.24, bulb.y - 0.22) < 0.0) { tone = vec3(5.0); }
            } else { tone = vec3(0.25, 0.18, 0.12); }
        } else if (t == tz) {
            // Things against the far wall: shelves, a picture, a door.
            let b = vec2(hit.x / wide, hit.y / tall);
            let m = h2(cell, seed + 6.0);
            if (b.y < 0.2 + 0.35 * m && b.x > 0.5 * m && b.x < 0.5 * m + 0.42) { tone *= 0.22; }
            if (b.y > 0.5 && b.y < 0.74 && abs(b.x - 0.3 - 0.4 * m) < 0.12) { tone = vec3(m, 0.4, 1.0 - m) * 0.5; }
        }
        let glow = 1.0 / (0.55 + 0.16 * dot(hit - vec3(wide * 0.5, tall * 0.92, deep * 0.45), hit - vec3(wide * 0.5, tall * 0.92, deep * 0.45)));
        room = tone * warm * glow * power;
        // A blind, some of the way down.
        let shade = h2(cell, seed + 8.0);
        if (shade > 0.55 && f.y > hi.y - (hi.y - lo.y) * (shade - 0.45) * 1.7) { room = warm * power * (0.42 + 0.12 * sin(f.y * 90.0) * (1.0 - blur)); }
        // Somebody is watching television.
        if (who > busy * 0.93 && !glassy) { room = mix(vec3(0.15, 0.3, 0.75), vec3(0.6, 0.65, 0.9), noise(vec2(globals.time * 2.4, seed + cell.y))) * 0.5 * exp(-abs(f.y - 0.45)); }
    }
    let plain = warm * power * 0.62;
    room = mix(room, plain, blur) * on;
    room = mix(room, warm * busy * 0.55 * (0.4 + 1.2 * noise(q * 0.23 + seed)), smoothstep(0.55, 1.0, blur));

    // What the glass mirrors.
    let bounce = reflect(-to_eye, n);
    let fres = 0.05 + 0.95 * pow(1.0 - clamp(dot(to_eye, n), 0.0, 1.0), 5.0);
    var mirror = air(normalize(vec3(bounce.x, abs(bounce.y) + 0.03, bounce.z)));
    mirror += vec3(1.0, 0.62, 0.32) * 0.10 * smoothstep(0.25, -0.35, bounce.y);
    let glass = vec3(0.012, 0.016, 0.022) + mirror * (fres + select(0.05, 0.22, glassy)) + room * vec3(2.9, 2.3, 1.8);
    c = mix(c, glass, pane);
    // Shops at the bottom.
    if (street < 5.0) { let s = h2(vec2(in.uv.x / 7.0, 1.0), seed); c = mix(c, mix(vec3(1.0, 0.7, 0.4), vec3(s, 0.5, 1.0 - s), 0.5) * 1.8, step(0.25, s) * step(0.8, street) * step(street, 3.6)); }
    return haze(c, at);
}

// Streets from above: tarmac, pavements, lamps, and everybody driving somewhere.
const BLOCK: vec2<f32> = vec2<f32>(78.0, 62.0);
const ROAD: f32 = 9.5;
fn lane(along: f32, across: f32, seed: f32, wet: f32) -> vec3<f32> {
    // `across` from the middle of the road: two lanes each way.
    let side = sign(across);
    let row = floor(abs(across) / 3.2);
    if (row > 1.0) { return vec3(0.0); }
    let speed = (7.0 + 5.0 * h2(vec2(seed, row), 3.0 + side)) * side;
    let s = along - globals.time * speed;
    let gap = 13.0;
    let i = floor(s / gap);
    if (h2(vec2(i, seed), 11.0 + row + side * 3.0) > 0.5) { return vec3(0.0); }
    let x = s - (i + 0.3 + 0.4 * h2(vec2(i, seed), 12.0)) * gap;
    let y = abs(across) - (row + 0.5) * 3.2;
    let front = x * side;
    let blur = 0.35 + length(fwidth(vec2(along, across))) * 0.7;
    let head = exp(-(pow(front - 2.0, 2.0) + pow(abs(y) - 0.65, 2.0)) / (blur * blur * 0.6));
    let beam = exp(-pow(y / (0.8 + max(front - 2.0, 0.0) * 0.16), 2.0)) * exp(-max(front - 2.0, 0.0) / (5.0 + 6.0 * wet)) * step(2.0, front);
    let tail = exp(-(pow(front + 2.0, 2.0) + pow(abs(y) - 0.65, 2.0)) / (blur * blur * 0.6));
    let red = exp(-pow(y / 0.9, 2.0)) * exp(-max(-front - 2.0, 0.0) / (1.5 + 5.0 * wet)) * step(front, -2.0);
    return vec3(1.0, 0.9, 0.72) * (head * 5.0 + beam * 0.55) + vec3(1.0, 0.06, 0.03) * (tail * 3.5 + red * 0.4);
}
fn street(in: VertexOutput) -> vec3<f32> {
    let at = in.world_position.xyz;
    let wet = select(0.0, 1.0, kind() == 1);
    let g = at.xz / BLOCK;
    let i = floor(g + 0.5);
    let edge = BLOCK * 0.5 - abs(at.xz - i * BLOCK); // metres to the middle of the nearest street, each way
    let near = min(edge.x, edge.y);
    let road = 1.0 - smoothstep(6.6, 6.9, near);
    var c = vec3(0.05, 0.05, 0.055) * (0.7 + 0.6 * fbm(at.xz * 0.5, 4));
    c = mix(vec3(0.12, 0.115, 0.11) * (0.8 + 0.4 * noise(at.xz * 0.9)), c, road);
    if (near > ROAD) { c = vec3(0.045, 0.05, 0.045); }
    // Lamps along both kerbs.
    let along = select(at.z, at.x, edge.y < edge.x);
    let q = vec2((fract(along / 24.0) - 0.5) * 24.0, near - 7.6);
    let pool = exp(-dot(q, q) / 60.0) + 0.10;
    var lit = vec3(1.0, 0.6, 0.28) * pool * 1.7 + place.mid.rgb;
    var out = c * lit * (1.0 + wet);
    out += vec3(1.0, 0.72, 0.4) * exp(-dot(q, q) / (0.5 + fwidth(along) * 2.0)) * 4.0;
    // Lines: the middle, and where people cross.
    out += vec3(0.30, 0.26, 0.18) * pool * road * (1.0 - smoothstep(0.08, 0.2, abs(near))) * 1.2;
    let other = max(edge.x, edge.y);
    if (other > 8.0 && other < 11.5 && near < 6.5) { out += vec3(0.3) * pool * step(0.5, fract(near / 1.3)); }
    let line = floor(at.xz / BLOCK);
    let sx = at.x - (line.x + 0.5) * BLOCK.x;
    let sz = at.z - (line.y + 0.5) * BLOCK.y;
    if (abs(sx) < 6.6 && abs(sz) > 7.0) { out += lane(at.z, sx, line.x * 7.0 + 1.0, wet); }
    if (abs(sz) < 6.6 && abs(sx) > 7.0) { out += lane(at.x, sz, line.y * 5.0 + 2.0, wet); }
    if (wet > 0.0) { out += air(vec3(0.0, 0.4, 0.0)) * 0.25 + vec3(0.5, 0.2, 0.35) * pow(noise(at.xz * vec2(0.15, 0.6)), 5.0) * 0.8; }
    return haze(out, at);
}

// ---- Ground, water, green --------------------------------------------------------------------

fn bump(n: vec3<f32>, p: vec2<f32>, size: f32, strong: f32, octaves: i32) -> vec3<f32> {
    let e = 0.35 / size;
    let q = p * size;
    let a = fbm(q, octaves);
    let x = fbm(q + vec2(0.35, 0.0), octaves);
    let z = fbm(q + vec2(0.0, 0.35), octaves);
    return normalize(n + vec3(a - x, 0.0, a - z) / e * strong);
}

fn ground(in: VertexOutput) -> vec3<f32> {
    let at = in.world_position.xyz;
    var n = normalize(in.world_normal);
    let p = at.xz;
    let far = length(at - view.world_position);
    let close = exp(-far / 26.0);
    let steep = 1.0 - n.y;
    let k = kind();
    var c = vec3(0.2);
    var shade = 1.0;
    let broad = fbm(p * 0.045, 5);
    let fine = fbm(p * 1.7, 4);
    if (k == 2 || k == 8) {
        let blades = noise(p * vec2(38.0, 9.0)) * noise(p * vec2(11.0, 31.0) + 7.0);
        let green = mix(vec3(0.045, 0.075, 0.02), vec3(0.12, 0.145, 0.045), broad * 1.3 - 0.1);
        c = green * mix(1.0, 0.45 + 2.4 * blades, close) * (0.65 + 0.7 * fine);
        if (k == 2) { let floor_ = mix(vec3(0.10, 0.065, 0.035), vec3(0.16, 0.10, 0.05), noise(p * 9.0)); c = mix(floor_ * (0.6 + 0.8 * fine), c, smoothstep(0.40, 0.62, fbm(p * 0.16 + 5.0, 4))); }
        else { c = mix(c, vec3(0.24, 0.21, 0.08), smoothstep(0.52, 0.8, fbm(p * 0.02 + 3.0, 4)) * 0.6); }
        // Woods on the hills far away, and bare rock where it is too steep.
        let woods = smoothstep(90.0, 170.0, length(p)) * smoothstep(0.40, 0.52, fbm(p * 0.012, 4) + 0.06);
        let crowns = fbm(p * 0.22, 4);
        c = mix(c, mix(vec3(0.012, 0.03, 0.012), vec3(0.055, 0.095, 0.03), smoothstep(0.3, 0.65, crowns)), woods);
        n = normalize(mix(bump(n, p, 0.5, 0.35, 3), bump(n, p, 0.22, 2.6, 3), woods));
        let rock = smoothstep(0.30, 0.48, steep + (fine - 0.5) * 0.25);
        c = mix(c, vec3(0.23, 0.215, 0.20) * (0.5 + fbm(vec2(at.y * 0.4, p.x * 0.07), 4)), rock);
        c = mix(c, vec3(0.8, 0.84, 0.9), smoothstep(95.0, 125.0, at.y + fine * 30.0) * (1.0 - rock * 0.7));
        shade = mix(1.0, 0.45, smoothstep(0.42, 0.62, fbm(p * 0.006 + globals.time * 0.006, 3)));
    } else if (k == 4) {
        c = vec3(0.80, 0.85, 0.93) * (0.88 + 0.16 * broad);
        n = bump(n, p + vec2(fbm(p * 0.3, 2) * 4.0, 0.0), 0.7, 0.32 * exp(-far / 90.0), 4);
        let woods = smoothstep(120.0, 190.0, length(p)) * smoothstep(0.42, 0.5, fbm(p * 0.014, 4)) * smoothstep(80.0, 50.0, at.y);
        c = mix(c, vec3(0.03, 0.05, 0.06) + vec3(0.25, 0.28, 0.33) * smoothstep(0.5, 0.8, fbm(p * 0.25, 3)), woods * 0.9);
        let rock = smoothstep(0.42, 0.6, steep + (fine - 0.5) * 0.3);
        c = mix(c, vec3(0.16, 0.16, 0.18) * (0.4 + fbm(vec2(at.y * 0.3, p.x * 0.05), 4)), rock);
        let glint = step(0.9965, h2(p * 26.0, 5.0)) * close;
        c += vec3(3.0) * glint * smoothstep(0.6, 1.0, noise(p * 3.0 + view.world_position.xz * 5.0));
    } else if (k == 3) {
        c = mix(vec3(0.52, 0.40, 0.26), vec3(0.68, 0.55, 0.37), broad) * (0.82 + 0.3 * fine) * (0.92 + 0.16 * h2(p * 90.0, 1.0) * close + 0.0);
        n = bump(n, p * vec2(1.0, 1.7), 1.9, 0.16 * exp(-far / 30.0), 4);
        let wet = 1.0 - smoothstep(-0.86, -0.45, at.y + (noise(p * 0.7 + globals.time * 0.03) - 0.5) * 0.2 + sin(globals.time * 0.5) * 0.05);
        c *= mix(1.0, 0.42, wet);
        let green = smoothstep(1.2, 3.6, at.y + fine * 2.0);
        c = mix(c, vec3(0.06, 0.11, 0.03) * (0.5 + fbm(p * 0.6, 4)), green);
        n = normalize(mix(n, vec3(0.0, 1.0, 0.0), wet * 0.8));
        c += place.mid.rgb * wet * 0.10;
    } else if (k == 6) {
        let w = p + vec2(fbm(p * 0.07, 3), fbm(p * 0.07 + 7.0, 3)) * 9.0;
        let ripple = sin(w.x * 5.5 + w.y * 1.6) * exp(-far / 38.0);
        c = mix(vec3(0.55, 0.29, 0.13), vec3(0.72, 0.44, 0.22), broad) * (0.9 + 0.18 * fine);
        n = normalize(n + vec3(cos(w.x * 5.5 + w.y * 1.6) * 0.24 * exp(-far / 38.0), 0.0, 0.0));
        c *= 1.0 + 0.07 * ripple;
        n = bump(n, p, 0.16, 0.3, 3);
    } else {
        c = mix(vec3(0.16, 0.22, 0.21), vec3(0.34, 0.40, 0.34), broad) * (0.7 + 0.6 * fine);
        n = bump(n, p, 1.1, 0.4, 3);
        // Light dancing on the bottom.
        var q = p * 0.75;
        var dance = 1.0;
        for (var i = 0; i < 3; i++) { let t = globals.time * (0.5 + 0.13 * f32(i)); q += vec2(sin(q.y * 1.7 + t), cos(q.x * 1.5 - t)) * 0.6; dance *= abs(sin(q.x + t * 0.3) * cos(q.y)) + 0.18; }
        shade = 0.55 + pow(dance, 0.75) * 2.4;
    }
    return haze(light(c, n, shade), at);
}

fn water(in: VertexOutput) -> vec3<f32> {
    let at = in.world_position.xyz;
    let way = view.world_position - at;
    let far = length(way);
    let to_eye = way / far;
    let p = at.xz;
    let t = globals.time;
    var slope = vec2(0.0);
    // Long swell, then smaller and smaller waves on top of it.
    var size = 0.11;
    var high = 0.30;
    for (var i = 0; i < 5; i++) {
        let a = f32(i) * 1.9 + 0.4;
        let q = p * size + vec2(cos(a), sin(a)) * t * (0.35 + 0.16 * f32(i));
        let e = vec2(0.12, 0.0);
        let v = noise(q);
        slope += vec2(noise(q + e.xy) - v, noise(q + e.yx) - v) / 0.12 * high * exp(-far * size / 55.0);
        size *= 2.3;
        high *= 0.62;
    }
    let n = normalize(vec3(-slope.x, 1.6, -slope.y));
    let fres = 0.02 + 0.98 * pow(1.0 - max(dot(n, to_eye), 0.0), 5.0);
    var r = reflect(-to_eye, n);
    r.y = abs(r.y) + 0.004;
    r = normalize(r);
    let mirror = clouds(r, air(r), true);
    // How far out it is: shallow and green, then deep.
    let out = dot(p, normalize(place.sun.xz)) - place.what.y;
    let deep = 1.0 - exp(-max(out, 0.0) / 16.0);
    let sunny = place.sun.w * place.sun_color.rgb;
    let body = mix(vec3(0.16, 0.42, 0.36), vec3(0.008, 0.055, 0.085), deep) * (0.35 + 0.5 * min(place.sun.w, 1.0));
    var c = mix(body, mirror, fres);
    let s = max(dot(r, place.sun.xyz), 0.0);
    c += sunny * (pow(s, 260.0) * 9.0 + pow(s, 28.0) * 0.25);
    // Waves breaking on the sand.
    let wave = out + sin(p.x * 0.11 + p.y * 0.07) * 1.6 + sin(t * 0.5) * 1.3 + fbm(p * 0.35, 3) * 2.4;
    let lace = smoothstep(0.45, 0.62, fbm(p * 1.9 + vec2(t * 0.12, 0.0), 4));
    var foam = smoothstep(3.0, 0.8, wave) * (0.35 + 0.65 * lace);
    let roller = fract((out + t * 1.3 + fbm(p * 0.09, 3) * 9.0) / 15.0);
    foam += smoothstep(0.86, 0.97, roller) * (1.0 - smoothstep(0.985, 1.0, roller)) * smoothstep(34.0, 8.0, out) * smoothstep(0.35, 0.6, fbm(p * 0.7, 4)) * 0.9;
    let whites = smoothstep(0.66, 0.74, fbm(p * vec2(0.05, 0.09) + t * 0.03, 5)) * smoothstep(40.0, 120.0, out) * 0.35;
    c = mix(c, (sunny * 0.75 + place.up.rgb * 0.5 + place.mid.rgb * 0.3), clamp(foam + whites, 0.0, 0.95));
    return haze(c, at);
}

// Anything of one stuff: bark, rock, walls. `what.y`: how rough.
fn solid(in: VertexOutput) -> vec3<f32> {
    let at = in.world_position.xyz;
    let n = normalize(in.world_normal);
    let q = vec2(at.x + at.z * 0.7, at.y);
    let grain = fbm(q * 2.3, 5);
    var c = tint(in).rgb * (0.55 + 0.9 * grain);
    if (kind() == 6) { c *= 0.7 + 0.6 * noise(vec2(at.y * 0.32 + fbm(q * 0.05, 3) * 2.0, 3.0)); }
    let rough = normalize(n + (vec3(noise(q * 5.0), noise(q * 5.0 + 9.0), noise(q * 5.0 + 23.0)) - 0.5) * 0.7);
    return haze(light(c, rough, 1.0), at);
}

// Leaves, needles and grass on cards: `uv` across the card, the normal from the middle of the tree.
fn green(in: VertexOutput) -> vec3<f32> {
    let at = in.world_position.xyz;
    let sort = tint(in).a;
    var keep = 0.0;
    var tone = 1.0;
    if (sort > 0.75) {
        // Broad leaves, two sheets of them.
        for (var l = 0; l < 2; l++) {
            let a = f32(l) * 0.8 + 0.3;
            let g = mat2x2(cos(a), sin(a), -sin(a), cos(a)) * (in.uv - 0.5) * 7.0 + f32(l) * 3.7;
            let i = floor(g);
            let r = h2(i, 3.0 + f32(l) + floor(tint(in).b * 50.0));
            let b = r * 6.28;
            let q = mat2x2(cos(b), sin(b), -sin(b), cos(b)) * (g - i - 0.5 + (vec2(h2(i, 8.0), h2(i, 9.0)) - 0.5) * 0.3);
            let leaf = 1.0 - length(vec2(q.x / 0.46, q.y / (0.25 - 0.22 * abs(q.x))));
            if (leaf > 0.0 && leaf > keep - 1.0) { keep = max(keep, leaf + 0.2); tone = 0.65 + 0.7 * r - 0.22 * step(abs(q.y), 0.02); }
        }
        if (length(in.uv - 0.5) > 0.5) { keep = 0.0; }
    } else if (sort > 0.45) {
        // Needles off a twig.
        let x = abs(in.uv.x - 0.5) * 2.0;
        let long = (0.95 - in.uv.y * 0.75) * (0.75 + 0.5 * h2(vec2(in.uv.y * 26.0, step(0.5, in.uv.x)), 5.0));
        let comb = abs(fract(in.uv.y * 26.0 + x * 3.0) - 0.5);
        keep = step(x, long) * step(comb, 0.40 - x * 0.12) + step(x, 0.05);
        tone = 0.6 + 0.55 * in.uv.y + 0.3 * x;
    } else {
        // Blades of grass.
        for (var i = 0; i < 9; i++) {
            let r = h2(vec2(f32(i), floor(tint(in).b * 97.0)), 2.0);
            let bend = (h2(vec2(f32(i), 4.0), floor(tint(in).b * 97.0)) - 0.5) * 0.5 + sin(globals.time * 1.3 + at.x * 0.6 + r * 6.0) * 0.05;
            let x = (f32(i) + 0.5) / 9.0 + bend * in.uv.y * in.uv.y;
            let tall = 0.5 + 0.5 * r;
            if (in.uv.y < tall && abs(in.uv.x - x) < 0.030 * (1.0 - in.uv.y / tall)) { keep = 1.0; tone = 0.35 + 1.0 * in.uv.y + 0.3 * r; }
        }
    }
    if (keep <= 0.0) { discard; }
    let n = normalize(in.world_normal);
    let to_eye = normalize(view.world_position - at);
    // Sun shines through what it does not shine on.
    let through = pow(max(dot(-to_eye, place.sun.xyz), 0.0), 3.0) * 0.8 + 0.2;
    let c = tint(in).rgb * vec3(1.0, 1.0, 0.0) * tone + vec3(0.0, 0.0, tint(in).g * 0.22) * tone;
    let depth = 0.45 + 0.55 * smoothstep(-0.7, 0.8, n.y);
    var white = vec3(0.0);
    if (kind() == 4 && sort < 0.75) { let s = smoothstep(0.35, 0.7, n.y * 0.6 + noise(at.xz * 3.0 + at.y) * 0.7); return haze(light(mix(c * 0.7, vec3(0.8, 0.85, 0.93), s), n, 1.0) * depth, at); }
    return haze((light(c, n, 1.0) + c * vec3(1.3, 1.5, 0.4) * place.sun_color.rgb * min(place.sun.w, 1.5) * through * 0.5) * depth, at);
}

// ---- Space -----------------------------------------------------------------------------------

fn planet(in: VertexOutput) -> vec3<f32> {
    let n = normalize(in.world_normal);
    let u = in.uv.x * 2.0 * PI;
    let y = in.uv.y;
    // Wound round a cylinder so there is no seam.
    let ring = vec2(cos(u), sin(u)) * 2.2;
    let swirl = fbm(ring + vec2(y * 9.0, -y * 7.0), 5) - 0.5;
    let fine = fbm(ring * 3.0 + vec2(y * 40.0, y * 31.0), 5) - 0.5;
    let b = y * 19.0 + swirl * 1.7 + fine * 0.5;
    let band = noise(vec2(b, 4.0)) * 0.65 + noise(vec2(b * 2.7, 9.0)) * 0.35;
    var c = mix(vec3(0.42, 0.24, 0.15), vec3(0.86, 0.68, 0.46), smoothstep(0.25, 0.75, band));
    c = mix(c, vec3(0.78, 0.76, 0.72), smoothstep(0.62, 0.85, noise(vec2(b * 1.3, 21.0))) * 0.7);
    // One great storm.
    let s = vec2((in.uv.x - 0.32) * 7.0, (y - 0.63) * 22.0);
    let eye = exp(-dot(s, s));
    c = mix(c, vec3(0.62, 0.20, 0.10) * (0.7 + 0.8 * noise(vec2(length(s) * 7.0 - atan2(s.y, s.x), 2.0))), smoothstep(0.3, 0.7, eye));
    let day = dot(n, place.sun.xyz);
    let to_eye = normalize(view.world_position - in.world_position.xyz);
    let rim = pow(1.0 - max(dot(n, to_eye), 0.0), 3.5);
    return c * smoothstep(-0.10, 0.85, day) * 1.25 + vec3(0.9, 0.62, 0.4) * rim * smoothstep(-0.2, 0.5, day) * 0.5;
}
fn rings(in: VertexOutput) -> vec4<f32> {
    let r = in.uv.x;
    let grain = noise(vec2(r * 90.0, 1.0)) * 0.5 + noise(vec2(r * 330.0, 5.0)) * 0.3 + noise(vec2(r * 24.0, 9.0)) * 0.5;
    var a = smoothstep(0.0, 0.05, r) * (1.0 - smoothstep(0.93, 1.0, r)) * clamp(grain, 0.06, 1.0);
    a *= 1.0 - 0.92 * smoothstep(0.60, 0.615, r) * (1.0 - smoothstep(0.65, 0.665, r));
    // The planet's shadow lies across them.
    let mid = tint(in).rgb * 1000.0 - 500.0;
    let spot = in.world_position.xyz - mid;
    let along = dot(spot, place.sun.xyz);
    let off = length(spot - place.sun.xyz * along);
    let dark = select(0.0, 1.0 - smoothstep(place.what.y - 3.0, place.what.y + 2.0, off), along < 0.0);
    return vec4(mix(vec3(0.62, 0.52, 0.42), vec3(0.95, 0.88, 0.76), grain) * 0.95 * (1.0 - 0.97 * dark), a);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var out = seen(in);
    @if(TONEMAP_IN_SHADER) { out = tone_mapping(out, view.color_grading); }
    return out;
}

fn seen(in: VertexOutput) -> vec4<f32> {
    switch (i32(place.what.x)) {
        case 0: { return vec4(whole_sky(normalize(in.world_position.xyz - view.world_position)), 1.0); }
        case 1: { return vec4(facade(in), 1.0); }
        case 2: { return vec4(ground(in), 1.0); }
        case 3: { return vec4(water(in), 1.0); }
        case 4: { return vec4(green(in), 1.0); }
        case 5: { return vec4(street(in), 1.0); }
        case 6: { return vec4(planet(in), 1.0); }
        case 7: { return rings(in); }
        default: { return vec4(solid(in), 1.0); }
    }
}
