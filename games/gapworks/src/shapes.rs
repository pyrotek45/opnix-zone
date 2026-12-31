//! Every mesh in the game, made in code: softened boxes, lathe-turned discs and tyres, gears,
//! springs. Each part half is merged into at most four meshes, one per kind of surface.

use bevy::{asset::RenderAssetUsages, prelude::*, render::mesh::{Indices, PrimitiveTopology}};
use oz_brick::part::{Prim, Tint};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// What a bit of a part is finished with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Skin {
    /// The player's colour, material and finish.
    Paint,
    Metal,
    /// Fixed colours: black plastic, rubber, white eyes.
    Flat,
    Glow(u32),
}

pub fn skin(tint: Tint) -> (Skin, [f32; 4]) {
    let grey = |v: f32| [v, v, v, 1.0];
    let hex = |h: u32| Color::srgb_u8((h >> 16) as u8, (h >> 8) as u8, h as u8).to_linear().to_f32_array();
    match tint {
        Tint::Main => (Skin::Paint, grey(1.0)),
        Tint::Shade => (Skin::Paint, grey(0.55)),
        Tint::Metal => (Skin::Metal, grey(1.0)),
        Tint::Dark => (Skin::Flat, grey(0.035)),
        Tint::Tyre => (Skin::Flat, grey(0.016)),
        Tint::Hex(h) => (Skin::Flat, hex(h)),
        Tint::Glow(h) => (Skin::Glow(h), grey(1.0)),
    }
}

pub struct Shape {
    pub pos: Vec<[f32; 3]>,
    pub nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    /// Which way u runs, and on which side v is.
    tan: Vec<[f32; 4]>,
    pub col: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
    tint: [f32; 4],
    at: Transform,
}

/// White, not black: a tint of nothing would paint everything dark.
impl Default for Shape {
    fn default() -> Self {
        Self { pos: Vec::new(), nor: Vec::new(), uv: Vec::new(), tan: Vec::new(), col: Vec::new(), idx: Vec::new(), tint: [1.0; 4], at: Transform::IDENTITY }
    }
}

impl Shape {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tint(&mut self, tint: [f32; 4]) -> &mut Self {
        self.tint = tint;
        self
    }

    pub fn at(&mut self, at: Transform) -> &mut Self {
        self.at = at;
        self
    }

    pub fn vert(&mut self, p: Vec3, n: Vec3, uv: Vec2) -> u32 {
        self.pos.push(self.at.transform_point(p).to_array());
        self.nor.push((self.at.rotation * n).to_array());
        self.uv.push(uv.to_array());
        self.col.push(self.tint);
        let t = self.at.rotation * n.any_orthonormal_vector();
        self.tan.push([t.x, t.y, t.z, 1.0]);
        self.pos.len() as u32 - 1
    }

    /// The last point's texture runs along u and v.
    fn runs(&mut self, n: Vec3, u: Vec3, v: Vec3) {
        let t = self.at.rotation * u;
        if let Some(last) = self.tan.last_mut() { *last = [t.x, t.y, t.z, if n.cross(u).dot(v) < 0.0 { -1.0 } else { 1.0 }] }
    }

    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        // Wind it to face the way its normals do.
        let p = |i: u32| Vec3::from_array(self.pos[i as usize]);
        let n = Vec3::from_array(self.nor[a as usize]) + Vec3::from_array(self.nor[b as usize]) + Vec3::from_array(self.nor[c as usize]);
        if (p(b) - p(a)).cross(p(c) - p(a)).dot(n) >= 0.0 { self.idx.extend([a, b, c]) } else { self.idx.extend([a, c, b]) }
    }

    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }

    /// A box whose edges catch the light. UVs are in studs.
    pub fn block(&mut self, size: Vec3, bevel: f32) -> &mut Self {
        let h = size * 0.5;
        let b = bevel.min(h.min_element() * 0.6);
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        // Posts have their grain running up them.
        let post = size.y > 2.5 * size.x.max(size.z);
        // corner (sx, sy, sz) x face axis -> vertex
        let mut id = [[0u32; 3]; 8];
        for (c, ids) in id.iter_mut().enumerate() {
            let s = Vec3::new(if c & 1 == 0 { -1.0 } else { 1.0 }, if c & 2 == 0 { -1.0 } else { 1.0 }, if c & 4 == 0 { -1.0 } else { 1.0 });
            for f in 0..3 {
                let inset = Vec3::splat(b) * (Vec3::ONE - axes[f]);
                let p = s * (h - inset);
                let (mut u, mut v) = match f { 0 => (Vec3::Z, -Vec3::Y), 1 => (Vec3::X, Vec3::Z), _ => (Vec3::X, -Vec3::Y) };
                if (post && f != 1) || (f == 1 && size.z > 2.5 * size.x) { (u, v) = (v.abs(), u) }
                let uv = vec2(p.dot(u), p.dot(v));
                ids[f] = self.vert(p, axes[f] * s, uv);
                self.runs(axes[f] * s, u, v);
            }
        }
        for f in 0..3 {
            let (u, w) = ((f + 1) % 3, (f + 2) % 3);
            for side in 0..2 {
                let base = side << f;
                self.quad(id[base][f], id[base | 1 << u][f], id[base | 1 << u | 1 << w][f], id[base | 1 << w][f]);
            }
            // Edges running along f join faces u and w.
            for su in 0..2 {
                for sw in 0..2 {
                    let c = su << u | sw << w;
                    self.quad(id[c][u], id[c][w], id[c | 1 << f][w], id[c | 1 << f][u]);
                }
            }
        }
        for ids in id {
            self.tri(ids[0], ids[1], ids[2]);
        }
        self
    }

    /// Turns a profile of (x, radius) about the x axis. Corners stay crisp.
    pub fn lathe(&mut self, profile: &[(f32, f32)], sides: usize) -> &mut Self {
        for w in profile.windows(2) {
            let ((x0, r0), (x1, r1)) = (w[0], w[1]);
            let n2 = vec2(-(r1 - r0), x1 - x0).normalize_or_zero();
            let mut ring = Vec::new();
            for i in 0..=sides {
                let a = i as f32 / sides as f32 * TAU;
                let d = Vec3::new(0.0, a.cos(), a.sin());
                let n = d * n2.y + Vec3::X * n2.x;
                let u = a * r0.max(r1);
                let (round, along) = (Vec3::new(0.0, -a.sin(), a.cos()), Vec3::new(x1 - x0, 0.0, 0.0) + d * (r1 - r0));
                let first = self.vert(d * r0 + Vec3::X * x0, n, vec2(u, x0 + r0));
                self.runs(n, round, along);
                let second = self.vert(d * r1 + Vec3::X * x1, n, vec2(u, x1 + r1));
                self.runs(n, round, along);
                ring.push((first, second));
            }
            for p in ring.windows(2) {
                self.quad(p[0].0, p[0].1, p[1].1, p[1].0);
            }
        }
        self
    }

    pub fn disc(&mut self, r: f32, w: f32) -> &mut Self {
        let (h, b) = (w * 0.5, (r * 0.12).min(w * 0.2).min(0.07));
        let sides = if r < 0.35 { 14 } else { (r * 14.0).clamp(22.0, 48.0) as usize };
        self.lathe(&[(-h, 0.0), (-h, r - b), (-h + b, r), (h - b, r), (h, r - b), (h, 0.0)], sides)
    }

    pub fn ball(&mut self, r: f32) -> &mut Self {
        self.ball_of(r, 24)
    }

    /// A ball of scenery: nobody counts the corners of a small one, and a room has hundreds.
    pub fn far_ball(&mut self, r: f32) -> &mut Self {
        self.ball_of(r, ((9.0 + r * 1.6) as usize).clamp(10, 24))
    }

    fn ball_of(&mut self, r: f32, sides: usize) -> &mut Self {
        let n = sides * 7 / 12;
        let first = self.pos.len() as u32;
        for i in 0..=n {
            let t = i as f32 / n as f32 * PI;
            for j in 0..=sides {
                let a = j as f32 / sides as f32 * TAU;
                let d = Vec3::new(-t.cos(), t.sin() * a.cos(), t.sin() * a.sin());
                self.vert(d * r, d, vec2(a * r, t * r));
            }
        }
        let row = sides as u32 + 1;
        for i in 0..n as u32 {
            for j in 0..sides as u32 {
                let a = first + i * row + j;
                self.quad(a, a + 1, a + row + 1, a + row);
            }
        }
        self
    }

    /// A flat outline in (y, z) pushed out along x.
    fn extrude(&mut self, outline: &[Vec2], w: f32) -> &mut Self {
        let h = w * 0.5;
        for i in 0..outline.len() {
            let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
            let d = (b - a).normalize_or_zero();
            let n = Vec3::new(0.0, d.y, -d.x);
            let v: Vec<u32> = [(a, -h), (b, -h), (b, h), (a, h)].map(|(p, x)| self.vert(Vec3::new(x, p.x, p.y), n, vec2(p.x, x))).to_vec();
            self.quad(v[0], v[1], v[2], v[3]);
        }
        for side in [-1.0, 1.0] {
            let n = Vec3::X * side;
            let c = self.vert(n * h, n, Vec2::ZERO);
            let ring: Vec<u32> = outline.iter().map(|p| self.vert(Vec3::new(side * h, p.x, p.y), n, *p)).collect();
            for i in 0..ring.len() {
                self.tri(c, ring[i], ring[(i + 1) % ring.len()]);
            }
        }
        self
    }

    /// A wedge: `high` picks which end of x is tall.
    pub fn ramp(&mut self, size: Vec3, high: f32) -> &mut Self {
        let h = size * 0.5;
        let p = |x: f32, y: f32, z: f32| Vec3::new(x * h.x * high, y * h.y, z * h.z);
        let top = Vec3::new(-high * size.y, size.x, 0.0).normalize();
        let faces: [([Vec3; 4], Vec3); 3] = [
            ([p(1., 1., -1.), p(1., 1., 1.), p(-1., -1., 1.), p(-1., -1., -1.)], top),
            ([p(1., -1., -1.), p(1., -1., 1.), p(1., 1., 1.), p(1., 1., -1.)], Vec3::X * high),
            ([p(1., -1., -1.), p(1., -1., 1.), p(-1., -1., 1.), p(-1., -1., -1.)], Vec3::NEG_Y),
        ];
        for (c, n) in faces {
            let v = c.map(|q| self.vert(q, n, if n.y.abs() > 0.1 { vec2(q.x, q.z) } else { vec2(q.z, q.y) }));
            self.quad(v[0], v[1], v[2], v[3]);
        }
        for z in [-1.0, 1.0] {
            let v = [p(1., -1., z), p(1., 1., z), p(-1., -1., z)].map(|q| self.vert(q, Vec3::Z * z, vec2(q.x, q.y)));
            self.tri(v[0], v[1], v[2]);
        }
        self
    }

    pub fn prim(&mut self, prim: Prim) -> &mut Self {
        match prim {
            Prim::Block(s) => self.block(s, 0.07),
            Prim::Disc(r, w) => self.disc(r, w),
            Prim::Ball(r) => self.ball(r),
            Prim::Cone(r, l) => self.lathe(&[(0.0, 0.0), (0.0, r), (l * 0.92, r * 0.18), (l, 0.0)], 20),
            Prim::Ramp(s) => {
                let s = s - 0.02;
                // The nose keeps a small lip so it does not vanish to a knife edge.
                self.ramp(s, -1.0)
            }
            Prim::Tyre(r, w, blocks) => {
                let (h, e) = (w * 0.5, (r * 0.16).min(w * 0.3));
                let deep = if blocks > 0 { r * 0.07 } else { 0.0 };
                let t = r - deep;
                self.lathe(&[(-h * 0.8, r * 0.58), (-h, r * 0.7), (-h, t - e), (-h + e * 0.4, t - e * 0.25), (-h + e, t), (h - e, t), (h - e * 0.4, t - e * 0.25), (h, t - e), (h, r * 0.7), (h * 0.8, r * 0.58)], 44);
                let base = self.at;
                for i in 0..blocks as usize {
                    for row in 0..2 {
                        let a = (i as f32 + row as f32 * 0.5) / blocks as f32 * TAU;
                        let turn = Transform::from_rotation(Quat::from_rotation_x(a));
                        let place = Transform::from_xyz((row as f32 - 0.5) * w * 0.44, r - deep * 0.7, 0.0).with_rotation(Quat::from_rotation_y(if row == 0 { 0.35 } else { -0.35 }));
                        self.at = base * turn * place;
                        self.block(Vec3::new(w * 0.46, deep * 1.5, TAU * r / blocks as f32 * 0.46), 0.03);
                    }
                }
                self.at = base;
                self
            }
            Prim::Gear(r, w, teeth) => {
                let mut outline = Vec::new();
                let (root, tip) = (r - 0.11, r + 0.075);
                for i in 0..teeth as usize {
                    for (f, rad) in [(0.0, root), (0.22, root), (0.36, tip), (0.6, tip), (0.76, root)] {
                        let a = (i as f32 + f) / teeth as f32 * TAU;
                        outline.push(Vec2::from_angle(a) * rad);
                    }
                }
                self.extrude(&outline, w);
                if r > 1.0 {
                    // Spoke wells.
                    let keep = self.tint;
                    self.tint = [keep[0] * 0.4, keep[1] * 0.4, keep[2] * 0.4, 1.0];
                    let base = self.at;
                    for i in 0..6 {
                        let a = i as f32 / 6.0 * TAU;
                        self.at = base * Transform::from_xyz(0.0, a.cos() * r * 0.58, a.sin() * r * 0.58);
                        self.disc(r * 0.2, w + 0.02);
                    }
                    self.at = base;
                    self.tint = keep;
                }
                self
            }
            Prim::Pulley(r, w) => {
                let h = w * 0.5;
                self.lathe(&[(-h, 0.0), (-h, r - 0.03), (-h + 0.08, r), (-h * 0.5, r - 0.02), (-0.1, r * 0.82), (0.1, r * 0.82), (h * 0.5, r - 0.02), (h - 0.08, r), (h, r - 0.03), (h, 0.0)], 32)
            }
            Prim::Coil(r, l) => {
                let (turns, steps, tube, sides) = (5.0, 72, 0.085, 7);
                let mut rings: Vec<Vec<u32>> = Vec::new();
                for i in 0..=steps {
                    let t = i as f32 / steps as f32;
                    let a = t * turns * TAU;
                    let out = Vec3::new(a.cos(), 0.0, a.sin());
                    let c = out * r + Vec3::Y * (t - 0.5) * l;
                    rings.push((0..=sides).map(|j| {
                        let b = j as f32 / sides as f32 * TAU;
                        let n = out * b.cos() + Vec3::Y * b.sin();
                        self.vert(c + n * tube, n, Vec2::ZERO)
                    }).collect());
                }
                for w in rings.windows(2) {
                    for j in 0..sides {
                        self.quad(w[0][j], w[0][j + 1], w[1][j + 1], w[1][j]);
                    }
                }
                self
            }
            Prim::Holed(n) => {
                self.block(Vec3::new(n, 0.98, 0.98), 0.09);
                let (base, keep) = (self.at, self.tint);
                for i in 0..n as i32 {
                    let x = i as f32 - (n - 1.0) * 0.5;
                    self.at = base * Transform::from_xyz(x, 0.0, 0.0).with_rotation(Quat::from_rotation_y(FRAC_PI_2));
                    self.lathe(&[(-0.505, 0.3), (-0.52, 0.27), (-0.505, 0.24)], 16);
                    self.lathe(&[(0.505, 0.24), (0.52, 0.27), (0.505, 0.3)], 16);
                    self.tint = [keep[0] * 0.12, keep[1] * 0.12, keep[2] * 0.12, 1.0];
                    self.lathe(&[(-0.497, 0.0), (-0.497, 0.25)], 16);
                    self.lathe(&[(0.497, 0.25), (0.497, 0.0)], 16);
                    self.tint = keep;
                }
                self.at = base;
                self
            }
            Prim::Studs(x, z) => {
                let base = self.at;
                for i in 0..x {
                    for j in 0..z {
                        self.at = base * Transform::from_xyz(i as f32 - (x - 1) as f32 * 0.5, 0.57, j as f32 - (z - 1) as f32 * 0.5).with_rotation(Quat::from_rotation_z(FRAC_PI_2));
                        self.lathe(&[(-0.1, 0.3), (0.05, 0.3), (0.075, 0.275), (0.075, 0.0)], 16);
                    }
                }
                self.at = base;
                self
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }

    pub fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }

    /// With tangents, for normal-mapped surfaces.
    pub fn textured_mesh(self) -> Mesh {
        let tan = self.tan.clone();
        self.mesh().with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_start_white() {
        let mut s = Shape::default();
        s.block(Vec3::ONE, 0.1);
        assert!(s.col.iter().all(|c| *c == [1.0; 4]));
    }

    #[test]
    fn every_part_has_a_sound_mesh() {
        for d in oz_brick::catalog::all() {
            for l in &d.looks {
                let mut s = Shape::new();
                s.at(Transform::from_translation(l.at).with_rotation(l.rot)).prim(l.prim);
                assert!(!s.is_empty());
                assert!(s.nor.iter().all(|n| (Vec3::from_array(*n).length() - 1.0).abs() < 0.01), "{} has a broken normal", d.id);
                assert!(s.idx.iter().all(|i| (*i as usize) < s.pos.len()));
                for (t, n) in s.tan.iter().zip(&s.nor) {
                    let t = Vec3::new(t[0], t[1], t[2]);
                    assert!((t.length() - 1.0).abs() < 0.01 && t.dot(Vec3::from_array(*n)).abs() < 0.01, "{} has a broken tangent", d.id);
                }
            }
        }
    }
}
