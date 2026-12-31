//! Clay: bodies, cloth and iron shaped by hand rather than put together from blocks.
//!
//! A [`Clay`] is a heap of soft forms, pressed together and cut into; [`Clay::fire`] walks a
//! grid through it and leaves a skin, grimed and shaded where it folds. What is too thin for
//! clay (blades, ribs, rags, rope) is drawn out by [`Shape`] itself.

use bevy::{asset::RenderAssetUsages, mesh::{Indices, PrimitiveTopology, VertexAttributeValues}, prelude::*};
use crate::art::Baked;
use oz_core::{noise::value3 as noise, worldgen::srgb_to_linear};
use std::f32::consts::TAU;

pub const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A colour, and how filthy it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stain(pub u32, pub f32);

impl Stain {
    fn linear(self) -> Vec3 {
        let part = |s: u32| srgb_to_linear((self.0 >> s & 255) as f32 / 255.0);
        v(part(16), part(8), part(0))
    }
    pub fn dim(self, k: f32) -> Stain {
        let part = |s: u32| (((self.0 >> s & 255) as f32 * k) as u32).min(255) << s;
        Stain(part(16) | part(8) | part(0), self.1)
    }
}

const FILTH: Vec3 = v(0.010, 0.008, 0.007);

/// A colour where it lies: mottled, and dirty in patches.
fn worn(stain: Stain, p: Vec3, seed: f32) -> Vec3 {
    let q = p + Vec3::splat(seed * 3.17);
    let broad = noise(q * 5.5);
    let fine = noise(q * 31.0);
    let c = stain.linear() * (1.0 + 0.28 * broad + 0.22 * fine).max(0.2);
    let dirt = ((noise(q * 9.0 + Vec3::splat(4.0)) * 0.7 + noise(q * 21.0) * 0.5 + stain.1 * 1.7 - 0.9) * 1.6).clamp(0.0, 0.92);
    c.lerp(FILTH, dirt)
}

#[derive(Clone, Default)]
pub struct Skin {
    at: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    color: Vec<[f32; 4]>,
    index: Vec<u32>,
    /// What is held (true) goes with the hand, whatever shape it is.
    held: Vec<bool>,
}

impl Skin {
    pub fn is_empty(&self) -> bool {
        self.at.is_empty()
    }
    /// Every corner of it, and whether it is held.
    pub fn places(&self) -> impl Iterator<Item = (Vec3, bool)> + '_ {
        self.at.iter().enumerate().map(|(i, p)| (Vec3::from(*p), self.held.get(i).copied().unwrap_or(false)))
    }
    /// The three corners of each face, by their place in [`Skin::places`].
    pub fn faces(&self) -> impl Iterator<Item = [u32; 3]> + '_ {
        self.index.as_chunks::<3>().0.iter().copied()
    }
    pub fn skinned(&self, by: &[[(usize, f32); 4]]) -> Option<Mesh> {
        self.mesh().map(|m| {
            m.with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(by.iter().map(|w| w.map(|(j, _)| j as u16)).collect()))
                .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, by.iter().map(|w| w.map(|(_, k)| k)).collect::<Vec<_>>())
        })
    }
    fn put(&mut self, at: Vec3, n: Vec3, c: Vec3) -> u32 {
        self.at.push(at.to_array());
        self.normal.push(n.normalize_or(Vec3::Y).to_array());
        self.color.push([c.x, c.y, c.z, 1.0]);
        self.at.len() as u32 - 1
    }
    fn face(&mut self, p: [Vec3; 3], c: [Vec3; 3]) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        let i = [0, 1, 2].map(|i| self.put(p[i], n, c[i]));
        self.index.extend(i);
    }
    fn join(&mut self, other: &Skin, by: Transform) {
        let from = self.at.len() as u32;
        self.at.extend(other.at.iter().map(|p| by.transform_point(Vec3::from(*p)).to_array()));
        self.normal.extend(other.normal.iter().map(|n| (by.rotation * (Vec3::from(*n) / by.scale)).normalize_or(Vec3::Y).to_array()));
        self.color.extend(&other.color);
        self.held.resize(from as usize, false);
        self.held.extend(other.places().map(|(_, h)| h));
        // Turned inside out, it must be wound the other way.
        if by.scale.x * by.scale.y * by.scale.z < 0.0 {
            self.index.extend(other.index.as_chunks::<3>().0.iter().flat_map(|t| [t[0], t[2], t[1]]).map(|i| i + from));
        } else {
            self.index.extend(other.index.iter().map(|i| i + from));
        }
    }
    /// A shell round all of it, `thick` metres out and wound the other way: drawn in one bright colour
    /// it is an outline, for whatever has to be seen from across a dark room.
    fn rim(&self, thick: f32) -> Option<Mesh> {
        /// Corners nearer to one another than this, in a metre, are one: the shell has no gaps.
        const SAME: f32 = 2000.0;
        let key = |p: &[f32; 3]| p.map(|x| (x * SAME).round() as i32);
        let mut out: std::collections::HashMap<[i32; 3], Vec3> = std::collections::HashMap::new();
        for (p, n) in self.at.iter().zip(&self.normal) {
            *out.entry(key(p)).or_default() += Vec3::from(*n);
        }
        let at: Vec<[f32; 3]> = self.at.iter().map(|p| (Vec3::from(*p) + out[&key(p)].normalize_or_zero() * thick).to_array()).collect();
        let index = self.index.as_chunks::<3>().0.iter().flat_map(|t| [t[0], t[2], t[1]]).collect();
        (!at.is_empty()).then(|| Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all()).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal.clone()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at).with_inserted_indices(Indices::U32(index)))
    }
    fn mesh(&self) -> Option<Mesh> {
        (!self.at.is_empty()).then(|| {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at.clone())
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal.clone())
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.color.clone())
                .with_inserted_indices(Indices::U32(self.index.clone()))
        })
    }
}

/// Something finished: what takes the light, and what gives it.
#[derive(Clone, Default)]
pub struct Shape {
    pub lit: Skin,
    pub glow: Skin,
    seed: f32,
}

/// How a [`Shape::mantle`] falls.
#[derive(Clone, Copy, Debug)]
pub struct Fall {
    /// Metres from the line it hangs from to its foot.
    pub drop: f32,
    /// Metres its foot is behind that line.
    pub back: f32,
    /// How much wider it is at the foot, for each metre it falls.
    pub flare: f32,
    /// How much of its length is torn off here and there, 0 to 1.
    pub tear: f32,
}

impl Shape {
    pub fn bake(&self, meshes: &mut Assets<Mesh>) -> Baked {
        Baked { lit: self.lit.mesh().map(|m| meshes.add(m)), unlit: self.glow.mesh().map(|m| meshes.add(m)), ..Baked::default() }
    }

    /// An outline for it, `thick` metres wide, to be drawn in one bright colour that takes no light.
    pub fn rim(&self, thick: f32, meshes: &mut Assets<Mesh>) -> Option<Handle<Mesh>> {
        self.lit.rim(thick).map(|m| meshes.add(m))
    }

    pub fn join(&mut self, other: &Shape, by: Transform) {
        self.lit.join(&other.lit, by);
        self.glow.join(&other.glow, by);
    }

    /// The same, marked as something carried rather than grown.
    pub fn carried(&self) -> Shape {
        let mut s = self.clone();
        s.lit.held = vec![true; s.lit.at.len()];
        s.glow.held = vec![true; s.glow.at.len()];
        s
    }

    pub fn moved(&self, by: Transform) -> Shape {
        let mut s = Shape::default();
        s.join(self, by);
        s
    }

    /// How far it goes toward -z.
    pub fn reach(&self) -> f32 {
        self.lit.at.iter().fold(0.0, |r: f32, p| r.max(-p[2]))
    }

    /// Every corner of it and which way that faces.
    pub fn corners(&self) -> Vec<(Vec3, Vec3)> {
        self.lit.at.iter().zip(&self.lit.normal).map(|(p, n)| (Vec3::from(*p), Vec3::from(*n))).collect()
    }

    /// Colours it over: `f` is given where, which way that faces, and how much of a colour is
    /// to go on it and which.
    pub fn paint(&mut self, mut f: impl FnMut(Vec3, Vec3) -> (Stain, f32)) {
        for ((p, n), c) in self.lit.at.iter().zip(&self.lit.normal).zip(&mut self.lit.color) {
            let (stain, k) = f(Vec3::from(*p), Vec3::from(*n));
            if k > 0.0 {
                let was = Vec3::new(c[0], c[1], c[2]);
                let to = was.lerp(worn(stain, Vec3::from(*p), 1.0), k.min(1.0));
                *c = [to.x, to.y, to.z, 1.0];
            }
        }
    }

    /// The same, giving light instead of taking it.
    pub fn alight(&self, hex: u32) -> Shape {
        let mut s = Shape { glow: self.lit.clone(), ..Shape::default() };
        let c = Stain(hex, 0.0).linear();
        s.glow.color.iter_mut().for_each(|k| *k = [c.x, c.y, c.z, 1.0]);
        s
    }

    /// The nearest place to the front of a face, `x` across and `y` up.
    pub fn front(&self, x: f32, y: f32) -> Vec3 {
        let near = |p: &[f32; 3]| (p[0] - x).powi(2) + (p[1] - y).powi(2);
        let z = self.lit.at.iter().filter(|p| p[2] < 0.0 && near(p) < 0.006f32.powi(2)).map(|p| p[2]).fold(0.0, f32::min);
        v(x, y, z)
    }

    /// How many triangles there are to it.
    pub fn many(&self) -> usize {
        (self.lit.index.len() + self.glow.index.len()) / 3
    }

    fn seed(&mut self) -> f32 {
        self.seed += 1.0;
        self.seed
    }

    /// Sample a smooth patch on the unit square. The row direction crossed with
    /// the column direction points out. Neighbouring cells share vertices.
    pub fn patch(&mut self, cols: usize, rows: usize, sample: impl Fn(f32, f32) -> (Vec3, Stain)) {
        if cols == 0 || rows == 0 {
            return;
        }
        let start = self.lit.at.len();
        let stride = cols + 1;
        for y in 0..=rows {
            for x in 0..=cols {
                let (p, ink) = sample(x as f32 / cols as f32, y as f32 / rows as f32);
                self.lit.put(p, Vec3::Y, ink.linear());
            }
        }
        for y in 0..=rows {
            for x in 0..=cols {
                let i = start + y * stride + x;
                let at = |j| Vec3::from_array(self.lit.at[j]);
                let across = at(if x < cols { i + 1 } else { i }) - at(if x > 0 { i - 1 } else { i });
                let up = at(if y < rows { i + stride } else { i }) - at(if y > 0 { i - stride } else { i });
                self.lit.normal[i] = up.cross(across).normalize_or(Vec3::Y).to_array();
                if x < cols && y < rows {
                    let a = i as u32;
                    let b = (i + stride) as u32;
                    self.lit.index.extend([a, b, a + 1, a + 1, b, b + 1]);
                }
            }
        }
    }

    /// A tube through these places, so thick at each.
    pub fn tube(&mut self, path: &[(Vec3, f32)], sides: usize, stain: Stain) -> &mut Self {
        let seed = self.seed();
        let mut last = Vec3::ZERO;
        let mut rings: Vec<Vec<u32>> = Vec::new();
        for (i, (p, r)) in path.iter().enumerate() {
            let (a, b) = (path[i.saturating_sub(1)].0, path[(i + 1).min(path.len() - 1)].0);
            let way = (b - a).normalize_or(Vec3::Y);
            let side = if last == Vec3::ZERO { way.any_orthonormal_vector() } else { (last - way * last.dot(way)).normalize_or(way.any_orthonormal_vector()) };
            last = side;
            let up = way.cross(side);
            rings.push((0..sides).map(|k| {
                let t = k as f32 / sides as f32 * TAU;
                let n = side * t.cos() + up * t.sin();
                let at = *p + n * *r * (1.0 + 0.18 * noise((*p + n * 0.1) * 24.0 + Vec3::splat(seed)));
                let c = worn(stain, at, seed) * (0.75 + 0.25 * n.y);
                self.lit.put(at, n, c)
            }).collect());
        }
        for w in rings.windows(2) {
            for k in 0..sides {
                let n = (k + 1) % sides;
                self.lit.index.extend([w[0][k], w[0][n], w[1][k], w[1][k], w[0][n], w[1][n]]);
            }
        }
        // The ends.
        for (ring, from) in [(&rings[0], true), (&rings[rings.len() - 1], false)] {
            for k in 1..sides - 1 {
                self.lit.index.extend(if from { [ring[0], ring[k + 1], ring[k]] } else { [ring[0], ring[k], ring[k + 1]] });
            }
        }
        self
    }

    /// A tube bent through three places.
    pub fn bow(&mut self, a: Vec3, b: Vec3, c: Vec3, from: f32, to: f32, stain: Stain) -> &mut Self {
        let path: Vec<_> = (0..=6).map(|i| {
            let t = i as f32 / 6.0;
            (a * (1.0 - t) * (1.0 - t) + b * 2.0 * t * (1.0 - t) + c * t * t, from + (to - from) * t)
        }).collect();
        self.tube(&path, 5, stain)
    }

    /// A blade along -z, its edges up and down: at each place how far each edge is from the
    /// middle, and how thick it is there. `nicks`: how hard a life it has had.
    pub fn blade(&mut self, path: &[(f32, f32, f32, f32)], stain: Stain, nicks: f32) -> &mut Self {
        let seed = self.seed();
        let mut cuts: Vec<(f32, f32, f32, f32)> = Vec::new();
        for w in path.windows(2) {
            let many = ((w[0].0 - w[1].0).abs() / 0.035).ceil().max(1.0) as usize;
            for i in 0..many {
                let t = i as f32 / many as f32;
                let l = |a: f32, b: f32| a + (b - a) * t;
                cuts.push((l(w[0].0, w[1].0), l(w[0].1, w[1].1), l(w[0].2, w[1].2), l(w[0].3, w[1].3)));
            }
        }
        cuts.push(path[path.len() - 1]);
        let bite = |z: f32, s: f32| {
            let n = noise(v(z * 27.0, s * 7.0, seed));
            // A chip here and there, not a saw.
            ((n - 0.52).max(0.0) * 0.55 + 0.03 * n.max(0.0)) * nicks
        };
        let place = |c: (f32, f32, f32, f32)| {
            let mid = (c.1 + c.2) * 0.5;
            [v(0.0, c.1 + bite(c.0, 1.0) * (c.2 - c.1).abs().min(0.05), c.0), v(c.3, mid, c.0), v(0.0, c.2 - bite(c.0, 2.0) * (c.2 - c.1).abs().min(0.05), c.0), v(-c.3, mid, c.0)]
        };
        for w in cuts.windows(2) {
            let (a, b) = (place(w[0]), place(w[1]));
            for k in 0..4 {
                let n = (k + 1) % 4;
                // Bright only where it is whetted; the flat of it is stained.
                let ink = |p: Vec3, k: usize| worn(if k.is_multiple_of(2) { stain.dim(1.5) } else { stain.dim(0.62) }, p, seed);
                let (p, q, r, s) = (a[k], a[n], b[k], b[n]);
                self.lit.face([p, r, q], [ink(p, k), ink(r, k), ink(q, n)]);
                self.lit.face([q, r, s], [ink(q, n), ink(r, k), ink(s, n)]);
            }
        }
        self
    }

    /// Cloth hung from a line of places, falling along `drop`, torn at the hem. `tear` is how
    /// much of its length may be gone.
    pub fn rag(&mut self, top: &[Vec3], drop: Vec3, tear: f32, stain: Stain) -> &mut Self {
        let seed = self.seed();
        // Finer than it was given.
        let mut line = Vec::new();
        for w in top.windows(2) {
            let many = (w[0].distance(w[1]) / 0.035).ceil().max(1.0) as usize;
            line.extend((0..many).map(|i| w[0].lerp(w[1], i as f32 / many as f32)));
        }
        line.push(top[top.len() - 1]);
        const ROWS: usize = 6;
        let middle = line.iter().sum::<Vec3>() / line.len() as f32;
        let place = |i: usize, j: usize| {
            let p = line[i];
            let long = 1.0 - tear * (0.5 + 0.5 * noise(v(i as f32 * 0.9, seed, 0.0))).powf(1.4) - if i.is_multiple_of(3) { tear * 0.25 } else { 0.0 };
            let t = j as f32 / ROWS as f32 * long;
            let out = (p - middle).with_y(0.0).normalize_or(Vec3::Z);
            let fold = noise(v(i as f32 * 0.55, seed * 2.0, t * 1.4)) * 0.07 * t * drop.length();
            p + drop * t + out * fold
        };
        for i in 0..line.len() - 1 {
            for j in 0..ROWS {
                let (a, b, c, d) = (place(i, j), place(i + 1, j), place(i, j + 1), place(i + 1, j + 1));
                let ink = |p: Vec3, j: usize| worn(stain, p, seed) * (1.0 - 0.45 * j as f32 / ROWS as f32);
                let (ca, cb, cc, cd) = (ink(a, j), ink(b, j), ink(c, j + 1), ink(d, j + 1));
                self.lit.face([a, c, b], [ca, cc, cb]);
                self.lit.face([b, c, d], [cb, cc, cd]);
                self.lit.face([a, b, c], [ca * 0.6, cb * 0.6, cc * 0.6]);
                self.lit.face([b, d, c], [cb * 0.6, cd * 0.6, cc * 0.6]);
            }
        }
        self
    }

    /// Cloth stretched between two lines of as many points.
    pub fn sheet(&mut self, top: &[Vec3], foot: &[Vec3], stain: Stain) -> &mut Self {
        let seed = self.seed();
        const ROWS: usize = 4;
        let place = |i: usize, j: usize| {
            let t = j as f32 / ROWS as f32;
            top[i].lerp(foot[i], t) + Vec3::Y * (t * (1.0 - t)) * 0.14
        };
        for i in 0..top.len().min(foot.len()) - 1 {
            for j in 0..ROWS {
                let p = [place(i, j), place(i + 1, j), place(i, j + 1), place(i + 1, j + 1)];
                let [a, b, c, d] = p;
                let [ca, cb, cc, cd] = p.map(|p| worn(stain, p, seed));
                self.lit.face([a, c, b], [ca, cc, cb]);
                self.lit.face([b, c, d], [cb, cc, cd]);
                self.lit.face([a, b, c], [ca * 0.6, cb * 0.6, cc * 0.6]);
                self.lit.face([b, d, c], [cb * 0.6, cd * 0.6, cc * 0.6]);
            }
        }
        self
    }

    /// Cloth that hangs from a line across the back and widens as it goes, in folds: a cape.
    pub fn mantle(&mut self, line: &[Vec3], fall: Fall, stain: Stain) -> &mut Self {
        const ROWS: usize = 12;
        /// Folds along it, and how deep they are at the foot, in metres.
        const FOLDS: f32 = 6.0;
        const DEEP: f32 = 0.050;
        const FINER: usize = 3;
        let seed = self.seed();
        let fine: Vec<Vec3> = line.windows(2).flat_map(|w| (0..FINER).map(|k| w[0].lerp(w[1], k as f32 / FINER as f32))).chain(line.last().copied()).collect();
        let last = (fine.len() - 1) as f32;
        let place = |n: usize, j: usize| {
            let p = fine[n];
            let gone = fall.tear * (0.5 + 0.5 * noise(v(n as f32 * 0.9, seed, 0.0))).powf(1.4) + if n.is_multiple_of(3) { fall.tear * 0.25 } else { 0.0 };
            let t = j as f32 / ROWS as f32 * (1.0 - gone).max(0.05);
            let along = n as f32 / last;
            let fold = (along * FOLDS * std::f32::consts::TAU).sin() * DEEP * t.sqrt();
            // Close to the back as far as the belt, then away.
            let out = fall.back * t.powf(1.4) * (0.45 + 0.55 * (along * std::f32::consts::PI).sin());
            v(p.x * (1.0 + fall.flare * t * fall.drop), p.y - fall.drop * t, p.z + out + fold)
        };
        for n in 0..fine.len() - 1 {
            for j in 0..ROWS {
                let [a, b, c, d] = [place(n, j), place(n + 1, j), place(n, j + 1), place(n + 1, j + 1)];
                let ink = |p: Vec3, j: usize| worn(stain, p, seed) * (1.0 - 0.45 * j as f32 / ROWS as f32);
                let (ca, cb, cc, cd) = (ink(a, j), ink(b, j), ink(c, j + 1), ink(d, j + 1));
                self.lit.face([a, c, b], [ca, cc, cb]);
                self.lit.face([b, c, d], [cb, cc, cd]);
                self.lit.face([a, b, c], [ca * 0.6, cb * 0.6, cc * 0.6]);
                self.lit.face([b, d, c], [cb * 0.6, cd * 0.6, cc * 0.6]);
            }
        }
        self
    }

    /// Cloth hung from a ring.
    pub fn skirt(&mut self, at: Vec3, wide: f32, deep: f32, drop: Vec3, flare: f32, tear: f32, stain: Stain) -> &mut Self {
        let parts = 6;
        for i in 0..parts {
            let ring: Vec<_> = (0..=3).map(|k| {
                let a = (i as f32 + k as f32 / 3.0 * 1.12) / parts as f32 * TAU;
                at + v(a.cos() * wide, 0.0, a.sin() * deep)
            }).collect();
            let a = (i as f32 + 0.5) / parts as f32 * TAU;
            self.rag(&ring, drop + v(a.cos() * flare, 0.0, a.sin() * flare), tear, stain);
        }
        self
    }

    /// Links from one place to another, hanging a little.
    pub fn chain(&mut self, a: Vec3, b: Vec3, sag: f32, stain: Stain) -> &mut Self {
        let many = (a.distance(b) / 0.045).ceil().max(2.0) as usize;
        let at = |t: f32| a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
        for i in 0..many {
            let (p, q) = (at(i as f32 / many as f32), at((i as f32 + 1.15) / many as f32));
            let r = if i % 2 == 0 { 0.013 } else { 0.007 };
            self.tube(&[(p, r), (q, r)], 4, stain);
        }
        self
    }
    /// The head of a rivet, standing out toward -z.
    pub fn rivet(&mut self, at: Vec3, stain: Stain) -> &mut Self {
        self.tube(&[(at, 0.012), (at - Vec3::Z * 0.014, 0.006)], 6, stain)
    }
    /// An eye with a lid round it, and something burning low in the middle.
    pub fn eye(&mut self, at: Vec3, r: f32, white: Stain, pupil: Stain, hex: u32) -> &mut Self {
        let mut c = Clay::new(0.004, 0.001);
        c.ball(at, Vec3::splat(r), white).ball(at - Vec3::Z * r * 0.86, v(r * 0.42, r * 0.5, r * 0.3), pupil);
        c.fire(r * 0.26, self);
        self.ember(at - Vec3::Z * r * 1.12, r * 0.20, hex)
    }

    /// A small light with no shape to speak of.
    pub fn ember(&mut self, at: Vec3, size: f32, hex: u32) -> &mut Self {
        let c = Stain(hex, 0.0).linear();
        let p = [Vec3::X, Vec3::Y, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Y, Vec3::NEG_Z].map(|d| at + d * size);
        for [i, j, k] in [[0, 1, 2], [1, 3, 2], [3, 4, 2], [4, 0, 2], [1, 0, 5], [3, 1, 5], [4, 3, 5], [0, 4, 5]] {
            self.glow.face([p[i], p[j], p[k]], [c; 3]);
        }
        self
    }

    /// A flame standing on a wick.
    pub fn flame(&mut self, at: Vec3, tall: f32) -> &mut Self {
        for (hex, w, h) in [(0xc2_60_18u32, 0.26, 1.0), (0xff_c8_60, 0.15, 0.66)] {
            let c = Stain(hex, 0.0).linear();
            let low = |a: f32| at + v(a.cos() * w * tall, tall * h * 0.30, a.sin() * w * tall);
            for i in 0..5 {
                let (a, b) = (low(i as f32 / 5.0 * TAU), low((i + 1) as f32 / 5.0 * TAU));
                self.glow.face([a, at + Vec3::Y * tall * h, b], [c; 3]);
                self.glow.face([a, b, at], [c; 3]);
            }
        }
        self
    }
}

enum Form {
    Ball(Vec3, Vec3, Quat),
    Bone(Vec3, Vec3, f32, f32),
    Slab(Vec3, Vec3, f32, Quat),
    /// Turned on a wheel: (height, width) from the bottom up; how deep to how wide; folds.
    Lathe { at: Vec3, turn: Quat, line: Vec<(f32, f32)>, deep: f32, folds: f32, many: f32 },
}

impl Form {
    fn far(&self, p: Vec3) -> f32 {
        match self {
            Form::Ball(at, r, turn) => {
                let q = turn.inverse() * (p - at);
                let (a, b) = ((q / r).length(), (q / (r * r)).length());
                if b < 1e-6 { -r.min_element() } else { a * (a - 1.0) / b }
            }
            Form::Bone(a, b, ra, rb) => {
                let (d, q) = (b - a, p - a);
                let t = (q.dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
                (q - d * t).length() - (ra + (rb - ra) * t)
            }
            Form::Slab(at, half, round, turn) => {
                let q = (turn.inverse() * (p - at)).abs() - *half + Vec3::splat(*round);
                q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - round
            }
            Form::Lathe { at, turn, line, deep, folds, many } => {
                let q = turn.inverse() * (p - at);
                let (low, high) = (line[0].0, line[line.len() - 1].0);
                let y = q.y.clamp(low, high);
                let i = line.windows(2).position(|w| y <= w[1].0).unwrap_or(line.len() - 2);
                let (a, b) = (line[i], line[i + 1]);
                let t = (y - a.0) / (b.0 - a.0).max(1e-6);
                let mut r = a.1 + (b.1 - a.1) * (t * t * (3.0 - 2.0 * t) * 0.5 + t * 0.5);
                let flat = Vec2::new(q.x, q.z / deep);
                if *folds > 0.0 {
                    let down = 1.0 - (y - low) / (high - low);
                    r *= 1.0 + folds * down * (flat.y.atan2(flat.x) * many + (y * 5.0).sin()).sin();
                }
                let out = (flat.length() - r) * deep.min(1.0) * 0.8;
                let over = (low - q.y).max(q.y - high);
                if over > 0.0 && out > 0.0 { out.hypot(over) } else { out.max(over) }
            }
        }
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        match self {
            Form::Ball(at, r, _) => (at - Vec3::splat(r.max_element()), at + Vec3::splat(r.max_element())),
            Form::Bone(a, b, ra, rb) => (a.min(*b) - Vec3::splat(ra.max(*rb)), a.max(*b) + Vec3::splat(ra.max(*rb))),
            Form::Slab(at, half, _, turn) => {
                let r = if *turn == Quat::IDENTITY { *half } else { Vec3::splat(half.length()) };
                (at - r, at + r)
            }
            Form::Lathe { at, turn, line, deep, folds, .. } => {
                let r = line.iter().fold(0.0, |m: f32, l| m.max(l.1)) * (1.0 + folds) * deep.max(1.0);
                let ends = [v(-r, line[0].0, -r), v(r, line[line.len() - 1].0, r)];
                let mut b = (Vec3::MAX, Vec3::MIN);
                for i in 0..8 {
                    let p = *turn * v(ends[i & 1].x, ends[i >> 1 & 1].y, ends[i >> 2 & 1].z) + at;
                    b = (b.0.min(p), b.1.max(p));
                }
                b
            }
        }
    }
}

struct Lump {
    form: Form,
    stain: Stain,
    soft: f32,
    cut: bool,
}

/// Soft forms, one after another: each pressed onto, or cut out of, what was there.
#[derive(Default)]
pub struct Clay {
    lumps: Vec<Lump>,
    soft: f32,
    /// How pitted its skin is, in metres.
    rough: f32,
}

impl Clay {
    pub fn new(soft: f32, rough: f32) -> Self {
        Self { lumps: Vec::new(), soft, rough }
    }
    fn add(&mut self, form: Form, stain: Stain) -> &mut Self {
        self.lumps.push(Lump { form, stain, soft: self.soft, cut: false });
        self
    }
    /// How softly what comes next runs into the rest.
    pub fn soft(&mut self, soft: f32) -> &mut Self {
        self.soft = soft;
        self
    }
    pub fn ball(&mut self, at: Vec3, r: Vec3, s: Stain) -> &mut Self {
        self.add(Form::Ball(at, r, Quat::IDENTITY), s)
    }
    pub fn egg(&mut self, at: Vec3, r: Vec3, turn: Quat, s: Stain) -> &mut Self {
        self.add(Form::Ball(at, r, turn), s)
    }
    pub fn bone(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, s: Stain) -> &mut Self {
        self.add(Form::Bone(a, b, ra, rb), s)
    }
    pub fn slab(&mut self, at: Vec3, half: Vec3, round: f32, turn: Quat, s: Stain) -> &mut Self {
        self.add(Form::Slab(at, half, round, turn), s)
    }
    pub fn lathe(&mut self, at: Vec3, line: &[(f32, f32)], deep: f32, s: Stain) -> &mut Self {
        self.add(Form::Lathe { at, turn: Quat::IDENTITY, line: line.to_vec(), deep, folds: 0.0, many: 1.0 }, s)
    }
    pub fn turned(&mut self, at: Vec3, turn: Quat, line: &[(f32, f32)], deep: f32, s: Stain) -> &mut Self {
        self.add(Form::Lathe { at, turn, line: line.to_vec(), deep, folds: 0.0, many: 1.0 }, s)
    }
    pub fn robe(&mut self, at: Vec3, line: &[(f32, f32)], deep: f32, folds: f32, many: f32, s: Stain) -> &mut Self {
        self.add(Form::Lathe { at, turn: Quat::IDENTITY, line: line.to_vec(), deep, folds, many }, s)
    }
    /// The last form is taken away instead of added, and leaves its own colour in the hole.
    pub fn cut(&mut self) -> &mut Self {
        if let Some(l) = self.lumps.last_mut() {
            l.cut = true;
        }
        self
    }

    fn feel(&self, p: Vec3) -> f32 {
        let mut d = 1e3f32;
        for l in &self.lumps {
            let f = l.form.far(p);
            let k = l.soft.max(1e-4);
            if l.cut {
                let h = (0.5 - 0.5 * (d + f) / k).clamp(0.0, 1.0);
                d = d + (-f - d) * h + k * h * (1.0 - h);
            } else {
                let h = (0.5 + 0.5 * (d - f) / k).clamp(0.0, 1.0);
                d = d + (f - d) * h - k * h * (1.0 - h);
            }
        }
        if self.rough > 0.0 && d.abs() < 0.08 {
            d += self.rough * (noise(p * 26.0) + 0.6 * noise(p * 61.0));
        }
        d
    }

    fn stain(&self, p: Vec3) -> Stain {
        let (mut best, mut at) = (1e9, Stain(0x40_38_38, 0.4));
        for l in &self.lumps {
            let f = l.form.far(p);
            if l.cut {
                if f < 0.006 {
                    (best, at) = (-1.0, l.stain);
                }
            } else if f < best {
                (best, at) = (f, l.stain);
            }
        }
        at
    }

    /// Walks a grid of this size through it, and adds its skin to `into`.
    pub fn fire(&self, cell: f32, into: &mut Shape) {
        let seed = into.seed();
        let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
        for l in self.lumps.iter().filter(|l| !l.cut) {
            let b = l.form.bounds();
            (low, high) = (low.min(b.0), high.max(b.1));
        }
        if low.x > high.x {
            return;
        }
        let pad = cell * 1.5 + self.rough * 1.6 + 0.012;
        (low, high) = (low - Vec3::splat(pad), high + Vec3::splat(pad));
        let n = ((high - low) / cell).ceil().as_uvec3() + UVec3::ONE;
        let (nx, ny, nz) = (n.x as usize, n.y as usize, n.z as usize);
        let id = |x: usize, y: usize, z: usize| x + nx * (y + ny * z);
        let place = |x: usize, y: usize, z: usize| low + v(x as f32, y as f32, z as f32) * cell;
        // Felt coarsely first: most of the box is air.
        let mut d = vec![1.0f32; nx * ny * nz];
        const B: usize = 4;
        for bz in (0..nz).step_by(B) {
            for by in (0..ny).step_by(B) {
                for bx in (0..nx).step_by(B) {
                    let mid = place(bx, by, bz) + Vec3::splat(cell * (B as f32 - 1.0) * 0.5);
                    let far = self.feel(mid);
                    let sure = far.abs() > cell * B as f32 * 1.35 + self.rough * 2.0 + 0.02;
                    for z in bz..(bz + B).min(nz) {
                        for y in by..(by + B).min(ny) {
                            for x in bx..(bx + B).min(nx) {
                                d[id(x, y, z)] = if sure { far } else { self.feel(place(x, y, z)) };
                            }
                        }
                    }
                }
            }
        }
        let mut corner = vec![u32::MAX; nx * ny * nz];
        for z in 0..nz - 1 {
            for y in 0..ny - 1 {
                for x in 0..nx - 1 {
                    let c: [f32; 8] = std::array::from_fn(|i| d[id(x + (i & 1), y + (i >> 1 & 1), z + (i >> 2 & 1))]);
                    let inside = c.iter().filter(|c| **c < 0.0).count();
                    if inside == 0 || inside == 8 {
                        continue;
                    }
                    let (mut sum, mut many) = (Vec3::ZERO, 0.0);
                    for (a, b) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
                        if (c[a] < 0.0) != (c[b] < 0.0) {
                            let t = c[a] / (c[a] - c[b]);
                            let p = |i: usize| v((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2 & 1) as f32);
                            sum += p(a).lerp(p(b), t);
                            many += 1.0;
                        }
                    }
                    let p = place(x, y, z) + sum / many * cell;
                    let e = cell * 0.6;
                    let n = v(
                        self.feel(p + Vec3::X * e) - self.feel(p - Vec3::X * e), self.feel(p + Vec3::Y * e) - self.feel(p - Vec3::Y * e),
                        self.feel(p + Vec3::Z * e) - self.feel(p - Vec3::Z * e),
                    ).normalize_or(Vec3::Y);
                    // Dark where the rest of it leans over.
                    let mut shut = 0.0;
                    for (h, w) in [(0.02, 1.5), (0.05, 1.1), (0.11, 0.6)] {
                        shut += (h - self.feel(p + n * h)).max(0.0) / h * w;
                    }
                    let open = (1.0 - shut * 0.42).clamp(0.06, 1.0);
                    // Whatever stands out is rubbed bare.
                    let edge = ((self.feel(p - n * 0.02) + 0.02) / 0.02).clamp(0.0, 1.0);
                    let c = worn(self.stain(p), p, seed) * open * (1.0 + edge * 0.7);
                    corner[id(x, y, z)] = into.lit.put(p, n, c);
                }
            }
        }
        for z in 1..nz - 1 {
            for y in 1..ny - 1 {
                for x in 1..nx - 1 {
                    let here = d[id(x, y, z)] < 0.0;
                    for axis in 0..3 {
                        let there = d[match axis { 0 => id(x + 1, y, z), 1 => id(x, y + 1, z), _ => id(x, y, z + 1) }] < 0.0;
                        if here == there {
                            continue;
                        }
                        let q = match axis {
                            0 => [id(x, y - 1, z - 1), id(x, y, z - 1), id(x, y, z), id(x, y - 1, z)],
                            1 => [id(x - 1, y, z - 1), id(x - 1, y, z), id(x, y, z), id(x, y, z - 1)],
                            _ => [id(x - 1, y - 1, z), id(x, y - 1, z), id(x, y, z), id(x - 1, y, z)],
                        }.map(|i| corner[i]);
                        if q.contains(&u32::MAX) {
                            continue;
                        }
                        let q = if here { q } else { [q[3], q[2], q[1], q[0]] };
                        into.lit.index.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_faces_outward_and_is_as_large_as_it_was_made() {
        let mut s = Shape::default();
        Clay::new(0.0, 0.0).ball(Vec3::ZERO, Vec3::splat(0.2), Stain(0xffffff, 0.0)).fire(0.02, &mut s);
        assert!(s.lit.at.len() > 200);
        for p in &s.lit.at {
            assert!((Vec3::from(*p).length() - 0.2).abs() < 0.015, "{p:?}");
        }
        for t in s.lit.index.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(s.lit.at[t[i] as usize]));
            assert!((b - a).cross(c - a).dot(a + b + c) >= -1e-9, "wound inward at {a}");
        }
    }

    #[test]
    fn patch_shares_vertices_and_faces_forward() {
        let mut s = Shape::default();
        s.patch(4, 3, |u, v| (Vec3::new(u, v, 0.0), Stain(0xabcdef, 0.0)));
        assert_eq!(s.many(), 24);
        assert_eq!(s.lit.at.len(), 20);
        assert!(s.corners().iter().all(|(_, n)| n.z < -0.99));
    }

    #[test]
    fn a_tube_faces_outward() {
        let mut s = Shape::default();
        s.tube(&[(Vec3::ZERO, 0.1), (Vec3::Y, 0.1)], 6, Stain(0xffffff, 0.0));
        for t in s.lit.index.as_chunks::<3>().0.iter().take(12) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(s.lit.at[t[i] as usize]));
            assert!((b - a).cross(c - a).dot((a + b + c).with_y(0.0)) > 0.0);
        }
    }
}
