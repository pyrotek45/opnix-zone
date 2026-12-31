//! Building things out of boxes with soft edges, turned pieces and tubes. A [`Shape`] keeps its
//! parts by finish, so a whole sofa or synthesizer is drawn in a few goes.

use crate::ink::{Canvas, cloud, hash, lumps};
use bevy::{
    asset::RenderAssetUsages,
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
    render::mesh::{Indices, PrimitiveTopology},
};
use oz_engine::lean;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish {
    Matte,
    Satin,
    Gloss,
    Metal,
    Cloth,
    Wood,
    /// Shines by itself; goes dark when switched off.
    Glow,
    /// See-through.
    Glass,
}
pub use Finish::*;
const FINISHES: usize = 8;

/// How rough and how metallic it is, of what can share a mesh.
fn made_of(finish: Finish) -> Option<(f32, f32)> {
    match finish {
        Matte => Some((0.85, 0.0)),
        Satin => Some((0.42, 0.0)),
        // (Under a coat of varnish.)
        Gloss => Some((0.18, 0.0)),
        Metal => Some((0.3, 0.92)),
        Wood => Some((0.5, 0.0)),
        Cloth | Glow | Glass => None,
    }
}

/// The materials everything shares.
#[derive(Resource, Clone)]
pub struct Looks {
    pub finish: [Handle<StandardMaterial>; FINISHES],
    /// White light from off to blinding: the colour is the mesh's.
    pub glow: Vec<Handle<StandardMaterial>>,
}

pub const GLOW_STEPS: usize = 16;

impl Looks {
    pub fn glow_at(&self, k: f32) -> &Handle<StandardMaterial> {
        &self.glow[(k.clamp(0.0, 1.0) * (GLOW_STEPS - 1) as f32).round() as usize]
    }
}

pub fn setup(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let grain = |u: f32, v: f32| {
        let bend = lumps(Vec2::new(u * 4.0, v * 2.0), 4) * 0.7;
        let line = cloud(Vec2::new(u * 4.0, (v + bend * 0.05) * 64.0), 64, 3);
        let ring = ((v * 9.0 + bend * 2.2) * TAU * 0.5).sin() * 0.5 + 0.5;
        0.62 + 0.3 * line + 0.16 * ring
    };
    let mut wood = Canvas::new(512, 512, Vec3::ONE);
    for (n, p) in wood.px.iter_mut().enumerate() {
        *p = Vec3::splat(grain((n % 512) as f32 / 512.0, (n / 512) as f32 / 512.0));
    }
    let weave = |x: usize, y: usize| ((x as f32 * PI / 4.0).sin() * if (y / 4).is_multiple_of(2) { 1.0 } else { -1.0 } + (y as f32 * PI / 4.0).sin() * 0.7) * 0.25 + hash(x as i32, y as i32) * 0.5;
    let mut cloth = Canvas::new(128, 128, Vec3::ONE);
    for (n, p) in cloth.px.iter_mut().enumerate() {
        *p = Vec3::splat(0.86 + 0.14 * weave(n % 128, n / 128));
    }
    let wood = images.add(wood.image(true));
    let cloth_bumps = images.add(Canvas::bumps(128, 128, 1.1, weave));
    let cloth = images.add(cloth.image(true));
    let base = |(rough, metal): (f32, f32)| StandardMaterial { perceptual_roughness: rough, metallic: metal, reflectance: 0.45, ..default() };
    let glow: Vec<_> = (0..GLOW_STEPS)
        .map(|n| {
            let k = n as f32 / (GLOW_STEPS - 1) as f32;
            let v = 0.045 + k.powf(1.8) * 6.5;
            materials.add(StandardMaterial { base_color: LinearRgba::rgb(v, v, v).into(), unlit: true, ..default() })
        })
        .collect();
    let finish = [
        materials.add(base(made_of(Matte).unwrap_or_default())),
        materials.add(base(made_of(Satin).unwrap_or_default())),
        materials.add(base(made_of(Gloss).unwrap_or_default())),
        materials.add(base(made_of(Metal).unwrap_or_default())),
        materials.add(StandardMaterial { base_color_texture: Some(cloth), normal_map_texture: Some(cloth_bumps), ..base((0.96, 0.0)) }),
        materials.add(StandardMaterial { base_color_texture: Some(wood), ..base(made_of(Wood).unwrap_or_default()) }),
        glow[10].clone(),
        materials.add(StandardMaterial { base_color: Color::srgba(0.75, 0.9, 1.0, 0.13), alpha_mode: AlphaMode::Blend, double_sided: true, cull_mode: None, ..base((0.06, 0.0)) }),
    ];
    commands.insert_resource(Looks { finish, glow });
}

#[derive(Default, Clone)]
struct Part {
    at: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    color: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    index: Vec<u32>,
}

impl Part {
    fn point(&mut self, at: Vec3, normal: Vec3, color: Vec3, uv: Vec2) -> u32 {
        self.at.push(at.to_array());
        self.normal.push(normal.normalize_or(Vec3::Y).to_array());
        self.color.push(color.extend(1.0).to_array());
        self.uv.push(uv.to_array());
        self.at.len() as u32 - 1
    }
    fn add(&mut self, p: Part) {
        let start = self.at.len() as u32;
        self.at.extend(p.at);
        self.normal.extend(p.normal);
        self.color.extend(p.color);
        self.uv.extend(p.uv);
        self.index.extend(p.index.iter().map(|i| i + start));
    }
    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.color)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_indices(Indices::U32(self.index))
    }
}

#[derive(Clone)]
pub struct Shape {
    parts: [Part; FINISHES],
    /// Everything is added in here.
    pub place: Transform,
}

impl Default for Shape {
    fn default() -> Self {
        Self { parts: std::array::from_fn(|_| Part::default()), place: Transform::IDENTITY }
    }
}

/// Across, and along: which ways a box's side is read for its texture.
const SIDES: [(Vec3, Vec3, Vec3); 6] = [
    (Vec3::X, Vec3::Z, Vec3::Y),
    (Vec3::NEG_X, Vec3::NEG_Z, Vec3::Y),
    (Vec3::Y, Vec3::X, Vec3::Z),
    (Vec3::NEG_Y, Vec3::X, Vec3::NEG_Z),
    (Vec3::Z, Vec3::NEG_X, Vec3::Y),
    (Vec3::NEG_Z, Vec3::X, Vec3::Y),
];

impl Shape {
    pub fn is_empty(&self) -> bool {
        self.parts.iter().all(|p| p.index.is_empty())
    }

    /// The same with everything `inside` put at `place`.
    pub fn with(&mut self, place: Transform, inside: impl FnOnce(&mut Self)) -> &mut Self {
        let was = self.place;
        self.place = was * place;
        inside(self);
        self.place = was;
        self
    }

    pub fn tri(&mut self, finish: Finish, points: [Vec3; 3], color: Vec3) -> &mut Self {
        let p = points.map(|p| self.place.transform_point(p));
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        let part = &mut self.parts[finish as usize];
        let i = p.map(|p| part.point(p, n, color, p.xz()));
        part.index.extend(i);
        self
    }

    /// Four corners going round against the clock.
    pub fn quad(&mut self, finish: Finish, c: [Vec3; 4], color: Vec3) -> &mut Self {
        let p = c.map(|p| self.place.transform_point(p));
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        let uv = [Vec2::ZERO, Vec2::X * c[0].distance(c[1]), Vec2::new(c[0].distance(c[1]), c[1].distance(c[2])), Vec2::Y * c[1].distance(c[2])];
        let part = &mut self.parts[finish as usize];
        let i: Vec<u32> = (0..4).map(|k| part.point(p[k], n, color, uv[k])).collect();
        part.index.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
        self
    }

    /// A box round `mid`, its edges rounded off by `soft`.
    pub fn slab(&mut self, finish: Finish, mid: Vec3, size: Vec3, soft: f32, color: Vec3) -> &mut Self {
        let half = size * 0.5;
        let soft = soft.min(half.min_element() * 0.98).max(0.0);
        let inner = half - soft;
        // Wood runs along the longest way.
        let long = if size.x >= size.y && size.x >= size.z { Vec3::X } else if size.y >= size.z { Vec3::Y } else { Vec3::Z };
        let place = self.place;
        let part = &mut self.parts[finish as usize];
        let mut corner = |n: Vec3, sx: Vec3, sy: Vec3, k: usize| {
            let (a, b) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][k];
            let dir = sx * a + sy * b;
            let at = mid + n * half + dir * inner;
            // The normal leans a touch over the edge, so light rolls round it.
            let lean = if soft > 0.0 { n + dir * 0.18 } else { n };
            let flat = at - mid * 0.0;
            let uv = if sx.abs() == long { Vec2::new(flat.dot(sx), flat.dot(sy)) } else { Vec2::new(flat.dot(sy), flat.dot(sx)) };
            part.point(place.transform_point(at), place.rotation * lean, color, uv + hash((mid.x * 97.0) as i32, (mid.z * 89.0 + mid.y * 31.0) as i32))
        };
        let mut ids = [[0u32; 4]; 6];
        for (s, (n, sx, sy)) in SIDES.into_iter().enumerate() {
            let sx = if sx.cross(sy).dot(n) < 0.0 { -sx } else { sx };
            for (k, id) in ids[s].iter_mut().enumerate() {
                *id = corner(n, sx, sy, k);
            }
        }
        for f in ids {
            part.index.extend([f[0], f[1], f[2], f[0], f[2], f[3]]);
        }
        if soft > 0.0 {
            // Close the gaps: an edge between each two sides, a corner between each three.
            let find = |s: usize, want: Vec3| {
                let (n, sx, sy) = SIDES[s];
                let sx = if sx.cross(sy).dot(n) < 0.0 { -sx } else { sx };
                (0..4).find(|k| {
                    let (a, b) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][*k];
                    (n + sx * a + sy * b - want).length() < 0.1
                })
            };
            let get = |s: usize, want: Vec3| find(s, want).map_or(0, |k| ids[s][k]);
            for a in 0..6 {
                for b in a + 1..6 {
                    let (na, nb) = (SIDES[a].0, SIDES[b].0);
                    if na.dot(nb).abs() > 0.5 {
                        continue;
                    }
                    let along = na.cross(nb);
                    let (p, q) = (na + nb - along, na + nb + along);
                    let (a0, a1, b0, b1) = (get(a, p), get(a, q), get(b, p), get(b, q));
                    part.index.extend([a0, b0, b1, a0, b1, a1]);
                }
            }
            for k in 0..8 {
                let v = Vec3::new(if k & 1 == 0 { 1.0 } else { -1.0 }, if k & 2 == 0 { 1.0 } else { -1.0 }, if k & 4 == 0 { 1.0 } else { -1.0 });
                let (x, y, z) = (get(if v.x > 0.0 { 0 } else { 1 }, v), get(if v.y > 0.0 { 2 } else { 3 }, v), get(if v.z > 0.0 { 4 } else { 5 }, v));
                part.index.extend(if v.x * v.y * v.z > 0.0 { [x, y, z] } else { [x, z, y] });
            }
        }
        self
    }

    /// Turned on a lathe round the upright: (radius, height) from the bottom up. `ribs` cuts
    /// grooves for a grip.
    pub fn lathe(&mut self, finish: Finish, foot: Vec3, outline: &[(f32, f32)], around: usize, ribs: f32, color: Vec3) -> &mut Self {
        let place = self.place * Transform::from_translation(foot);
        let part = &mut self.parts[finish as usize];
        // Sharp turns get both normals; gentle ones share.
        let slope = |a: (f32, f32), b: (f32, f32)| Vec2::new(b.1 - a.1, a.0 - b.0).normalize_or(Vec2::Y);
        for w in outline.windows(2).enumerate() {
            let (n, w) = w;
            let own = slope(w[0], w[1]);
            let join = |other: Option<Vec2>| other.filter(|o| o.dot(own) > 0.6).map_or(own, |o| (o + own).normalize_or(own));
            let first = join(n.checked_sub(1).map(|k| slope(outline[k], w[0])));
            let last = join(outline.get(n + 2).map(|o| slope(w[1], *o)));
            let start = part.at.len() as u32;
            for k in 0..=around {
                let a = k as f32 / around as f32 * TAU;
                let (s, c) = a.sin_cos();
                let rib = if ribs > 0.0 && k % 2 == 1 { 1.0 - ribs } else { 1.0 };
                for (p, n) in [(w[0], first), (w[1], last)] {
                    let r = p.0 * rib;
                    part.point(place.transform_point(Vec3::new(r * c, p.1, r * s)), place.rotation * Vec3::new(n.x * c, n.y, n.x * s), color, Vec2::new(p.1, a * p.0));
                }
            }
            for k in 0..around as u32 {
                let i = start + k * 2;
                part.index.extend([i, i + 1, i + 3, i, i + 3, i + 2]);
            }
        }
        self
    }

    pub fn rod(&mut self, finish: Finish, foot: Vec3, r: f32, high: f32, color: Vec3) -> &mut Self {
        let e = (r * 0.18).min(high * 0.2);
        self.lathe(finish, foot, &[(0.0, 0.0), (r - e, 0.0), (r, e), (r, high - e), (r - e, high), (0.0, high)], (12.0 + r * 60.0).min(32.0) as usize, 0.0, color)
    }

    pub fn ball(&mut self, finish: Finish, mid: Vec3, size: Vec3, color: Vec3) -> &mut Self {
        let outline: Vec<(f32, f32)> = (0..=10).map(|k| { let a = k as f32 / 10.0 * PI; (a.sin() * 0.5, -a.cos() * 0.5) }).collect();
        self.with(Transform::from_translation(mid).with_scale(size), |s| {
            s.lathe(finish, Vec3::ZERO, &outline, 16, 0.0, color);
        })
    }

    /// A tube through points; `r` may change along it.
    pub fn tube(&mut self, finish: Finish, points: &[Vec3], r: impl Fn(f32) -> f32, around: usize, color: Vec3) -> &mut Self {
        if points.len() < 2 {
            return self;
        }
        let place = self.place;
        let part = &mut self.parts[finish as usize];
        let start = part.at.len() as u32;
        let last = points.len() - 1;
        let mut up = (points[1] - points[0]).any_orthonormal_vector();
        for (n, p) in points.iter().enumerate() {
            let along = (points[(n + 1).min(last)] - points[n.saturating_sub(1)]).normalize_or(Vec3::Y);
            up = (up - along * up.dot(along)).normalize_or(along.any_orthonormal_vector());
            let side = along.cross(up);
            let r = r(n as f32 / last as f32);
            for k in 0..=around {
                let (s, c) = (k as f32 / around as f32 * TAU).sin_cos();
                let dir = up * c + side * s;
                part.point(place.transform_point(*p + dir * r), place.rotation * dir, color, Vec2::new(n as f32 * 0.1, k as f32 * 0.05));
            }
        }
        let ring = around as u32 + 1;
        for n in 0..last as u32 {
            for k in 0..around as u32 {
                let i = start + n * ring + k;
                part.index.extend([i, i + 1, i + ring + 1, i, i + ring + 1, i + ring]);
            }
        }
        self
    }

    pub fn stick(&mut self, finish: Finish, a: Vec3, b: Vec3, r: f32, color: Vec3) -> &mut Self {
        let turn = Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::Y));
        self.with(Transform::from_translation(a).with_rotation(turn), |s| {
            s.rod(finish, Vec3::ZERO, r, a.distance(b), color);
        })
    }

    /// A leaf from `root` along `dir`, bending down, `long` and `wide`.
    pub fn leaf(&mut self, root: Vec3, dir: Vec3, long: f32, wide: f32, droop: f32, color: Vec3) -> &mut Self {
        let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let mut at = root;
        let mut dir = dir.normalize_or(Vec3::Y);
        const N: usize = 6;
        let mut rows = Vec::new();
        for k in 0..=N {
            let t = k as f32 / N as f32;
            let w = wide * 0.5 * (t * PI).sin().powf(0.7) * (1.0 - t * 0.35);
            let up = side.cross(dir).normalize_or(Vec3::Y);
            rows.push((at - side * w + up * w * 0.35, at, at + side * w + up * w * 0.35, up));
            at += dir * long / N as f32;
            dir = (dir - Vec3::Y * droop / N as f32).normalize_or(dir);
        }
        let place = self.place;
        let part = &mut self.parts[Satin as usize];
        for back in [false, true] {
            let start = part.at.len() as u32;
            for (k, r) in rows.iter().enumerate() {
                let n = if back { -r.3 } else { r.3 };
                let shade = 0.75 + 0.5 * k as f32 / N as f32;
                for (p, lean, c) in [(r.0, -side, shade), (r.1, Vec3::ZERO, shade * 0.72), (r.2, side, shade)] {
                    part.point(place.transform_point(p), place.rotation * (n + lean * 0.35), color * c, Vec2::ZERO);
                }
            }
            for k in 0..N as u32 {
                for j in 0..2 {
                    let i = start + k * 3 + j;
                    let f = [i, i + 1, i + 4, i, i + 4, i + 3];
                    part.index.extend(if back { [f[0], f[2], f[1], f[3], f[5], f[4]] } else { f });
                }
            }
        }
        self
    }

    /// One mesh for each finish there is.
    pub fn meshes(self, meshes: &mut Assets<Mesh>) -> Baked {
        Baked::of(self.loose(), meshes)
    }

    /// The same before the engine has them: this can be done on another thread.
    pub fn loose(self) -> Vec<(Finish, Mesh)> {
        let all = [Matte, Satin, Gloss, Metal, Cloth, Wood, Glow, Glass];
        // What is solid and has no weave is drawn in one go: every corner knows what it is made of.
        let (mut solid, mut rest) = (Part::default(), Vec::new());
        for (mut p, f) in self.parts.into_iter().zip(all).filter(|(p, _)| !p.index.is_empty()) {
            let Some((rough, metal)) = made_of(f) else {
                rest.push((f, p));
                continue;
            };
            let said = lean::finish(rough, metal, f == Wood);
            p.color.iter_mut().for_each(|c| c[3] = said);
            solid.add(p);
        }
        if !solid.index.is_empty() {
            rest.push((Wood, solid));
        }
        rest.into_iter().map(|(f, p)| (f, p.mesh())).collect()
    }

    /// Everything in one mesh, whatever its finish.
    pub fn one(self, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
        meshes.add(self.raw())
    }
    pub fn raw(self) -> Mesh {
        let mut out = Part::default();
        self.parts.into_iter().for_each(|p| out.add(p));
        out.mesh()
    }
}

/// A shape on the graphics card, ready to be put anywhere any number of times.
#[derive(Clone, Default)]
pub struct Baked(pub Vec<(Finish, Handle<Mesh>)>);

/// A shining part that follows whether its thing is switched on.
#[derive(Component)]
pub struct Shine;

impl Baked {
    pub fn of(loose: Vec<(Finish, Mesh)>, meshes: &mut Assets<Mesh>) -> Self {
        Self(loose.into_iter().map(|(f, m)| (f, meshes.add(m))).collect())
    }
    pub fn spawn(&self, commands: &mut Commands, looks: &Looks, parent: Entity) {
        for (finish, mesh) in &self.0 {
            let mut e = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(looks.finish[*finish as usize].clone()), ChildOf(parent)));
            if *finish == Glow {
                e.insert((Shine, NotShadowCaster, NotShadowReceiver));
            }
            if *finish == Glass {
                e.insert(NotShadowCaster);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every face of a closed solid looks outward.
    #[test]
    fn solids_are_the_right_way_out() {
        for (name, make) in [
            ("slab", (|s| { s.slab(Matte, Vec3::ZERO, Vec3::new(1.0, 2.0, 3.0), 0.1, Vec3::ONE); }) as fn(&mut Shape)),
            ("rod", |s| { s.rod(Matte, Vec3::NEG_Y, 0.5, 2.0, Vec3::ONE); }),
            ("ball", |s| { s.ball(Matte, Vec3::ZERO, Vec3::ONE, Vec3::ONE); }),
            ("tube", |s| { s.tube(Matte, &[Vec3::NEG_X, Vec3::X], |_| 0.2, 8, Vec3::ONE); }),
        ] {
            let mut s = Shape::default();
            make(&mut s);
            let p = &s.parts[0];
            for t in p.index.chunks(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(p.at[i as usize]));
                let n = (b - a).cross(c - a);
                let mid = (a + b + c) / 3.0;
                let out = if name == "tube" { mid.with_x(0.0) } else { mid };
                assert!(n.length() < 1e-6 || n.dot(out) > 0.0, "{name}: {a} {b} {c}");
                assert!(n.length() < 1e-6 || n.dot(Vec3::from(p.normal[t[0] as usize])) > 0.0, "{name} is lit from inside");
            }
        }
    }
}
