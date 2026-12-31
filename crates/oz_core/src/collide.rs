//! Static collision: every wall, floor, stair and prop as an axis-aligned box,
//! bucketed in a coarse grid so movement, line-of-sight and bullets only test
//! the handful of boxes near them.

use glam::{Vec2, Vec3, Vec3Swizzles};
use crate::material::Material;

/// How high a walker can step up without jumping (stairs, kerbs, low rubble).
pub const STEP: f32 = 0.45;

/// A box, upright, turned `yaw` radians about the vertical (0 for almost everything: walls
/// and furniture on a street grid). `half` is along its own sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub center: Vec3,
    pub half: Vec3,
    pub yaw: f32,
}

/// `(x, z)` turned by `yaw` the way a body turned by it is (as `Quat::from_rotation_y`).
pub fn turned(v: Vec2, yaw: f32) -> Vec2 {
    let (sin, cos) = yaw.sin_cos();
    Vec2::new(v.x * cos + v.y * sin, v.y * cos - v.x * sin)
}

impl Aabb {
    pub fn new(center: Vec3, half: Vec3) -> Self {
        Self { center, half, yaw: 0.0 }
    }

    /// From two opposite corners, in any order.
    pub fn span(a: Vec3, b: Vec3) -> Self {
        Self { center: (a + b) * 0.5, half: (a - b).abs() * 0.5, yaw: 0.0 }
    }

    /// The same box turned by `yaw` about its own middle.
    pub fn turned(self, yaw: f32) -> Self {
        Self { yaw: self.yaw + yaw, ..self }
    }

    /// Half its extent along the world's axes.
    pub fn reach(&self) -> Vec3 {
        if self.yaw == 0.0 {
            return self.half;
        }
        let (sin, cos) = (self.yaw.sin().abs(), self.yaw.cos().abs());
        Vec3::new(self.half.x * cos + self.half.z * sin, self.half.y, self.half.x * sin + self.half.z * cos)
    }

    /// The point of the box nearest `p`.
    pub fn closest(&self, p: Vec3) -> Vec3 {
        let local = turned(p.xz() - self.center.xz(), -self.yaw).clamp(-self.half.xz(), self.half.xz());
        let out = self.center.xz() + turned(local, self.yaw);
        Vec3::new(out.x, p.y.clamp(self.bottom(), self.top()), out.y)
    }

    pub fn min(&self) -> Vec3 {
        self.center - self.reach()
    }

    pub fn max(&self) -> Vec3 {
        self.center + self.reach()
    }

    pub fn top(&self) -> f32 {
        self.center.y + self.half.y
    }

    pub fn bottom(&self) -> f32 {
        self.center.y - self.half.y
    }

    /// (x, z) in the box's own frame, from its middle.
    pub fn local(&self, x: f32, z: f32) -> Vec2 {
        let v = Vec2::new(x - self.center.x, z - self.center.z);
        if self.yaw == 0.0 { v } else { turned(v, -self.yaw) }
    }

    fn local_dir(&self, v: Vec3) -> Vec3 {
        if self.yaw == 0.0 {
            return v;
        }
        let flat = turned(v.xz(), -self.yaw);
        Vec3::new(flat.x, v.y, flat.y)
    }

    fn world_dir(&self, v: Vec3) -> Vec3 {
        let flat = turned(v.xz(), self.yaw);
        Vec3::new(flat.x, v.y, flat.y)
    }

    /// Outward normal of the face at a ray's contact point.
    pub fn face_normal(&self, contact: Vec3) -> Vec3 {
        let relative = self.local_dir(contact - self.center) / self.half.max(Vec3::splat(1e-3));
        let magnitude = relative.abs();
        if magnitude.x >= magnitude.y && magnitude.x >= magnitude.z {
            self.world_dir(Vec3::X * relative.x.signum())
        } else if magnitude.y >= magnitude.z {
            Vec3::Y * relative.y.signum()
        } else {
            self.world_dir(Vec3::Z * relative.z.signum())
        }
    }

    /// Does the footprint (XZ) come within `radius` of a point?
    pub fn touches(&self, x: f32, z: f32, radius: f32) -> bool {
        let p = self.local(x, z);
        p.x.abs() < self.half.x + radius && p.y.abs() < self.half.z + radius
    }

    /// Which way out of the footprint is nearest from (x, z): the normal of the side there.
    pub fn side_normal(&self, x: f32, z: f32) -> Vec2 {
        let p = self.local(x, z);
        let n = if p.x.abs() - self.half.x > p.y.abs() - self.half.z { Vec2::new(p.x.signum(), 0.0) } else { Vec2::new(0.0, p.y.signum()) };
        turned(n, self.yaw)
    }

    /// Ray entry and exit distances, if the ray hits within `max`.
    pub fn ray(&self, origin: Vec3, dir: Vec3, max: f32) -> Option<(f32, f32)> {
        let (origin, dir) = (self.local_dir(origin - self.center), self.local_dir(dir));
        let (mut lo, mut hi) = (0.0f32, max);
        for axis in 0..3 {
            let half = self.half[axis];
            if dir[axis].abs() < 1e-6 {
                if origin[axis].abs() > half {
                    return None;
                }
            } else {
                let (a, b) = ((-half - origin[axis]) / dir[axis], (half - origin[axis]) / dir[axis]);
                lo = lo.max(a.min(b));
                hi = hi.min(a.max(b));
                if hi < lo {
                    return None;
                }
            }
        }
        Some((lo, hi))
    }

    /// Do two boxes overlap? (Exact for turned ones too.)
    pub fn overlaps(&self, other: &Aabb) -> bool {
        if (self.center.y - other.center.y).abs() >= self.half.y + other.half.y {
            return false;
        }
        let between = (other.center - self.center).xz();
        [self.yaw, self.yaw + std::f32::consts::FRAC_PI_2, other.yaw, other.yaw + std::f32::consts::FRAC_PI_2].into_iter().all(|yaw| {
            let axis = turned(Vec2::X, yaw);
            let reach = |b: &Aabb| turned(Vec2::X, b.yaw).dot(axis).abs() * b.half.x + turned(Vec2::Y, b.yaw).dot(axis).abs() * b.half.z;
            between.dot(axis).abs() < reach(self) + reach(other)
        })
    }
}

/// A smooth walkable slope over a rectangular footprint: a pitched roof, walked as drawn
/// rather than as the stair steps under it that carry its other collision. Its surface is
/// the lowest of its planes, capped at `top`. Boxes it covers (tops from `bottom` up to
/// `top`, inside the footprint) are no longer stood on: their corners would poke through.
#[derive(Clone, Debug, PartialEq)]
pub struct Ramp {
    pub min: Vec2,
    pub max: Vec2,
    pub bottom: f32,
    pub top: f32,
    /// Each plane as (dh/dx, dh/dz, height at x = z = 0).
    pub planes: Vec<Vec3>,
    /// How far the whole of it (`min`, `max` and the planes as given) is turned about the middle
    /// of its footprint, as [`Aabb::yaw`].
    pub yaw: f32,
}

impl Ramp {
    /// (x, z) as it is on the slope before it is turned.
    fn local(&self, x: f32, z: f32) -> Vec2 {
        let p = Vec2::new(x, z);
        if self.yaw == 0.0 {
            return p;
        }
        let middle = (self.min + self.max) * 0.5;
        middle + turned(p - middle, -self.yaw)
    }

    /// Surface height at (x, z), taken at the nearest point of the footprint.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let p = self.local(x, z).clamp(self.min, self.max);
        self.planes.iter().fold(self.top, |h, plane| h.min(plane.x * p.x + plane.y * p.y + plane.z))
    }

    /// Does the footprint come within `radius` of (x, z)?
    pub fn touches(&self, x: f32, z: f32, radius: f32) -> bool {
        let p = self.local(x, z);
        p.x > self.min.x - radius && p.x < self.max.x + radius && p.y > self.min.y - radius && p.y < self.max.y + radius
    }

    /// The square of the world it lies in: corners.
    fn bounds(&self) -> (Vec2, Vec2) {
        let (middle, half) = ((self.min + self.max) * 0.5, (self.max - self.min) * 0.5);
        let reach = Aabb::new(Vec3::ZERO, Vec3::new(half.x, 0.0, half.y)).turned(self.yaw).reach();
        (middle - Vec2::new(reach.x, reach.z), middle + Vec2::new(reach.x, reach.z))
    }
}

#[derive(Clone)]
pub struct StaticWorld {
    boxes: Vec<Aabb>,
    /// Under a ramp: not stood on (see [`Ramp`]).
    covered: Vec<bool>,
    ramps: Vec<Ramp>,
    /// Which ramps are over each cell.
    ramp_cells: Vec<Vec<u32>>,
    materials: Vec<Material>,
    cell: f32,
    half: f32,
    side: usize,
    cells: Vec<Vec<u32>>,
}

impl StaticWorld {
    pub fn new(half_extent: f32) -> Self {
        let cell = 4.0;
        let side = (2.0 * half_extent / cell).ceil() as usize + 1;
        Self { boxes: Vec::new(), covered: Vec::new(), ramps: Vec::new(), ramp_cells: vec![Vec::new(); side * side], materials: Vec::new(), cell, half: half_extent, side, cells: vec![Vec::new(); side * side] }
    }

    fn coord(&self, v: f32) -> usize {
        (((v + self.half) / self.cell).floor() as isize).clamp(0, self.side as isize - 1) as usize
    }

    pub fn len(&self) -> usize {
        self.boxes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.boxes.is_empty()
    }

    pub fn boxes(&self) -> &[Aabb] {
        &self.boxes
    }

    pub fn add(&mut self, aabb: Aabb) {
        self.add_surface(aabb, Material::default());
    }

    pub fn add_surface(&mut self, aabb: Aabb, material: Material) {
        let index = self.boxes.len() as u32;
        let (min, max) = (aabb.min(), aabb.max());
        for z in self.coord(min.z)..=self.coord(max.z) {
            for x in self.coord(min.x)..=self.coord(max.x) {
                self.cells[z * self.side + x].push(index);
            }
        }
        self.boxes.push(aabb);
        self.materials.push(material);
        self.covered.push(false);
    }

    /// Takes away every box from number `len` on: what was put up since (field works, say).
    pub fn truncate(&mut self, len: usize) {
        for (i, b) in self.boxes.iter().enumerate().skip(len) {
            let (min, max) = (b.min(), b.max());
            for z in self.coord(min.z)..=self.coord(max.z) {
                for x in self.coord(min.x)..=self.coord(max.x) {
                    self.cells[z * self.side + x].retain(|k| *k != i as u32);
                }
            }
        }
        self.boxes.truncate(len);
        self.materials.truncate(len);
        self.covered.truncate(len);
    }

    /// Adds a smooth slope to stand on (see [`Ramp`]), after the boxes it covers. A map
    /// has a few dozen at most, so they are not bucketed.
    pub fn add_ramp(&mut self, ramp: Ramp) {
        let (low, high) = ramp.bounds();
        for cz in self.coord(low.y)..=self.coord(high.y) {
            for cx in self.coord(low.x)..=self.coord(high.x) {
                let cell = cz * self.side + cx;
                self.ramp_cells[cell].push(self.ramps.len() as u32);
                for &i in &self.cells[cell] {
                    let b = &self.boxes[i as usize];
                    // (A step under a turned roof is turned with it.)
                    let c = ramp.local(b.center.x, b.center.z);
                    let reach = Aabb::new(Vec3::ZERO, b.half).turned(b.yaw - ramp.yaw).reach();
                    let (lo, hi) = (Vec3::new(c.x - reach.x, 0.0, c.y - reach.z), Vec3::new(c.x + reach.x, 0.0, c.y + reach.z));
                    let inside = lo.x >= ramp.min.x - 0.01 && hi.x <= ramp.max.x + 0.01 && lo.z >= ramp.min.y - 0.01 && hi.z <= ramp.max.y + 0.01;
                    self.covered[i as usize] |= inside && b.top() >= ramp.bottom - 0.01 && b.top() <= ramp.top + 0.01;
                }
            }
        }
        self.ramps.push(ramp);
    }

    /// The ramps whose cells overlap the circle (one may come up more than once).
    fn ramps_near(&self, x: f32, z: f32, radius: f32) -> impl Iterator<Item = &Ramp> {
        let (xs, zs) = (self.coord(x - radius)..=self.coord(x + radius), self.coord(z - radius)..=self.coord(z + radius));
        zs.flat_map(move |cz| xs.clone().flat_map(move |cx| &self.ramp_cells[cz * self.side + cx])).map(|i| &self.ramps[*i as usize])
    }

    /// Visits boxes whose cells overlap the circle (x, z, radius). A box may be visited more than once.
    pub fn near(&self, x: f32, z: f32, radius: f32, mut visit: impl FnMut(usize, &Aabb)) {
        for cz in self.coord(z - radius)..=self.coord(z + radius) {
            for cx in self.coord(x - radius)..=self.coord(x + radius) {
                for &i in &self.cells[cz * self.side + cx] {
                    visit(i as usize, &self.boxes[i as usize]);
                }
            }
        }
    }

    /// Would a body (feet height, `height` tall, `radius` wide) overlap a box it cannot step onto?
    pub fn blocked(&self, x: f32, z: f32, feet: f32, height: f32, radius: f32) -> bool {
        let mut hit = false;
        self.near(x, z, radius, |_, b| {
            hit |= b.touches(x, z, radius) && b.bottom() < feet + height && b.top() > feet + STEP;
        });
        hit
    }

    /// A step (x, z) of a body that a wall standing at an angle is in the way of, turned to run
    /// along that wall. `None` when only square walls are near: those are slid along by moving
    /// one axis at a time.
    ///
    /// `others` are whatever else may be in the way besides the map (shut doors).
    pub fn slide(&self, at: Vec2, step: Vec2, feet: f32, height: f32, radius: f32, others: &[Aabb]) -> Option<Vec2> {
        let mut step = step;
        // Where two walls meet at a shallow angle, along one and then along the other.
        for turn in 0..3 {
            let (x, z) = (at.x + step.x, at.y + step.y);
            let mut most = 0.0;
            let mut normal = Vec2::ZERO;
            let mut visit = |b: &Aabb| {
                if b.yaw != 0.0 && b.touches(x, z, radius) && b.bottom() < feet + height && b.top() > feet + STEP {
                    let n = b.side_normal(at.x, at.y);
                    let into = -step.dot(n);
                    if into > most {
                        (most, normal) = (into, n);
                    }
                }
            };
            self.near(x, z, radius, |_, b| visit(b));
            others.iter().for_each(&mut visit);
            if most <= 0.0 {
                return (turn > 0).then_some(step);
            }
            step += normal * (most + 1e-4);
        }
        Some(step)
    }

    /// Highest walkable top under (x, z) that is no more than a step above `feet`.
    pub fn support(&self, x: f32, z: f32, feet: f32) -> f32 {
        self.support_within(x, z, feet, 0.12)
    }

    /// Like [`Self::support`], for a body `radius` wide: a robot whose body is
    /// over the edge of a ledge stands on it rather than sliding down into it.
    /// A ramp counts only under the body's centre, so a body on a slope stands on the
    /// slope, not up on its uphill side or on a neighbouring wing's roof edge. With the
    /// centre off every ramp, one still under the body holds it up like any other ledge:
    /// half over a gable end, it does not drop down beside the wall.
    pub fn support_within(&self, x: f32, z: f32, feet: f32, radius: f32) -> f32 {
        let mut best = f32::NEG_INFINITY;
        self.near(x, z, radius + 0.08, |i, b| {
            if b.touches(x, z, radius) && b.top() <= feet + STEP && !self.covered[i] {
                best = best.max(b.top());
            }
        });
        let on_ramp = self.ramps_near(x, z, 0.02).any(|r| r.touches(x, z, 0.02));
        let reach = if on_ramp { 0.02 } else { radius };
        for ramp in self.ramps_near(x, z, reach).filter(|r| r.touches(x, z, reach)) {
            let h = ramp.height(x, z);
            if h <= feet + STEP {
                best = best.max(h);
            }
        }
        best
    }

    /// If a body with its feet here is inside a pitched roof (in the steps under its slope,
    /// which hold nobody up), the height of the slope over it.
    pub fn roof_over(&self, x: f32, z: f32, feet: f32) -> Option<f32> {
        let over = |r: &&Ramp| r.touches(x, z, 0.0) && feet > r.bottom + 0.05 && feet + STEP < r.height(x, z);
        let top = self.ramps_near(x, z, 0.0).filter(over).map(|r| r.height(x, z)).reduce(f32::max)?;
        let mut inside = false;
        self.near(x, z, 0.1, |i, b| inside |= self.covered[i] && b.touches(x, z, 0.1) && b.bottom() < feet + 0.5 && b.top() > feet + 0.05);
        inside.then_some(top)
    }

    /// Tops of every box under (x, z): the surfaces something could stand on there.
    pub fn tops_at(&self, x: f32, z: f32) -> Vec<f32> {
        let mut tops = Vec::new();
        self.near(x, z, 0.2, |_, b| {
            if b.touches(x, z, 0.12) {
                tops.push(b.top());
            }
        });
        tops
    }

    /// Does any box intersect this volume? `except` skips boxes centred within 0.6 m of a point.
    pub fn overlaps(&self, center: Vec3, half: Vec3, except: Option<Vec3>) -> bool {
        let mut hit = false;
        self.near(center.x, center.z, half.x.max(half.z), |_, b| {
            let skip = except.is_some_and(|p| b.center.xz().distance(Vec2::new(p.x, p.z)) < 0.6);
            hit |= !skip && b.overlaps(&Aabb::new(center, half));
        });
        hit
    }

    /// A box by index (as returned by [`StaticWorld::raycast`]).
    pub fn aabb(&self, index: usize) -> Option<&Aabb> {
        self.boxes.get(index)
    }

    pub fn material(&self, index: usize) -> Option<Material> {
        self.materials.get(index).copied()
    }

    /// First box along a ray: (distance, box index).
    pub fn raycast(&self, origin: Vec3, dir: Vec3, max: f32) -> Option<(f32, usize)> {
        self.raycast_except(origin, dir, max, None)
    }

    pub fn raycast_except(&self, origin: Vec3, dir: Vec3, max: f32, excluded: Option<usize>) -> Option<(f32, usize)> {
        let mut best: Option<(f32, usize)> = None;
        let step = self.cell * 0.5;
        let steps = (max / step).ceil() as usize;
        let mut last = (usize::MAX, usize::MAX);
        // The 3 x 3 window slides along the ray, so most of its cells were searched a step
        // ago; a cell leaves the window for good once passed, so the recent ones suffice.
        let mut seen = [usize::MAX; 32];
        let mut seen_at = 0usize;
        // A box spans every cell it overlaps: test each once (a long floor would otherwise be
        // tested in every cell the ray crosses). A repeat beyond the ring is only re-tested.
        let mut tested = [u32::MAX; 64];
        let mut tested_at = 0usize;
        for i in 0..=steps {
            let travelled = (i as f32 * step).min(max);
            // Nothing later along the ray can beat a hit we already have.
            if best.is_some_and(|(d, _)| d + self.cell < travelled) {
                break;
            }
            let p = origin + dir * travelled;
            let (cx, cz) = (self.coord(p.x), self.coord(p.z));
            if (cx, cz) == last {
                continue;
            }
            last = (cx, cz);
            for z in cz.saturating_sub(1)..=(cz + 1).min(self.side - 1) {
                for x in cx.saturating_sub(1)..=(cx + 1).min(self.side - 1) {
                    let cell = z * self.side + x;
                    if seen.contains(&cell) {
                        continue;
                    }
                    seen[seen_at % seen.len()] = cell;
                    seen_at += 1;
                    for &index in &self.cells[cell] {
                        if Some(index as usize) == excluded || tested.contains(&index) {
                            continue;
                        }
                        tested[tested_at % tested.len()] = index;
                        tested_at += 1;
                        if let Some((enter, _)) = self.boxes[index as usize].ray(origin, dir, max)
                            && best.is_none_or(|(d, _)| enter < d) {
                                best = Some((enter, index as usize));
                            }
                    }
                }
            }
        }
        best
    }

    /// How far the ray travels inside box `index` (for bullets punching through thin walls).
    pub fn thickness(&self, index: usize, origin: Vec3, dir: Vec3) -> f32 {
        self.boxes.get(index).and_then(|b| b.ray(origin, dir, f32::MAX)).map_or(f32::MAX, |(enter, exit)| exit - enter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall() -> StaticWorld {
        let mut w = StaticWorld::new(50.0);
        w.add(Aabb::span(Vec3::new(4.0, 0.0, -5.0), Vec3::new(4.3, 3.0, 5.0)));
        w.add(Aabb::span(Vec3::new(-2.0, 0.0, -1.0), Vec3::new(-1.0, 0.3, 1.0)));
        w
    }

    #[test]
    fn blocking_stepping_and_support() {
        let w = wall();
        assert!(w.blocked(4.1, 0.0, 0.0, 1.7, 0.3));
        assert!(!w.blocked(0.0, 0.0, 0.0, 1.7, 0.3));
        // The low box is a step, not a wall, and you stand on it.
        assert!(!w.blocked(-1.5, 0.0, 0.0, 1.7, 0.3));
        assert!((w.support(-1.5, 0.0, 0.0) - 0.3).abs() < 1e-5);
        assert_eq!(w.support(0.0, 0.0, 0.0), f32::NEG_INFINITY);
        // Standing on top of the wall itself is possible once you are up there.
        assert!((w.support(4.1, 0.0, 3.0) - 3.0).abs() < 1e-5);
    }

    #[test]
    fn a_turned_wall_blocks_stops_shots_and_is_slid_along() {
        let mut w = StaticWorld::new(50.0);
        let turn = 0.5f32;
        w.add(Aabb::new(Vec3::new(5.0, 1.5, 0.0), Vec3::new(4.0, 1.5, 0.2)).turned(turn));
        // Its far end lies where a mesh turned by the same yaw puts it.
        let end = glam::Quat::from_rotation_y(turn) * Vec3::X * 3.8 + Vec3::X * 5.0;
        assert!(w.blocked(end.x, end.z, 0.0, 1.7, 0.1));
        assert!(!w.blocked(end.x, -end.z, 0.0, 1.7, 0.1), "and not mirrored");
        let (d, i) = w.raycast(Vec3::new(5.0, 1.0, 10.0), Vec3::NEG_Z, 40.0).unwrap();
        let normal = w.aabb(i).unwrap().face_normal(Vec3::new(5.0, 1.0, 10.0 - d));
        assert!((d - (10.0 - 0.2 / turn.cos())).abs() < 1e-3, "{d}");
        assert!((normal - glam::Quat::from_rotation_y(turn) * Vec3::Z).length() < 1e-4);
        // Walking straight at it carries a body along it, not to a stop.
        let mut at = Vec2::new(5.0, 2.0);
        for _ in 0..500 {
            let step = Vec2::new(0.0, -0.05);
            let next = if w.blocked(at.x, at.y - 0.05, 0.0, 1.7, 0.3) { at + w.slide(at, step, 0.0, 1.7, 0.3, &[]).unwrap() } else { at + step };
            assert!(!w.blocked(next.x, next.y, 0.0, 1.7, 0.29));
            at = next;
        }
        assert!(at.y < -2.0, "slid round the end of it: {at}");
        let a = Aabb::new(Vec3::ZERO, Vec3::ONE);
        assert!(a.overlaps(&Aabb::new(Vec3::X * 2.2, Vec3::ONE).turned(0.7)) && !a.overlaps(&Aabb::new(Vec3::X * 2.2, Vec3::ONE)));
    }

    #[test]
    fn rays_hit_the_nearest_box_and_measure_thickness() {
        let w = wall();
        let (d, index) = w.raycast(Vec3::new(-10.0, 1.0, 0.0), Vec3::X, 40.0).unwrap();
        assert!((d - 14.0).abs() < 1e-4 && index == 0);
        assert!((w.thickness(0, Vec3::new(-10.0, 1.0, 0.0), Vec3::X) - 0.3).abs() < 1e-4);
        assert!(w.raycast(Vec3::new(-10.0, 4.0, 0.0), Vec3::X, 40.0).is_none());
        assert!(w.overlaps(Vec3::new(4.0, 1.0, 0.0), Vec3::splat(0.5), None));
        assert!(!w.overlaps(Vec3::new(4.0, 1.0, 0.0), Vec3::splat(0.5), Some(Vec3::new(4.15, 0.0, 0.0))));
    }
}

#[cfg(test)]
mod support_tests {
    use super::*;

    #[test]
    fn a_ramp_is_walked_smoothly_over_its_steps() {
        let mut world = StaticWorld::new(50.0);
        // Two steps up to a ridge at 0.8, and a ramp from 0 at the eaves up over their corners.
        world.add(Aabb::span(Vec3::new(-1.4, 0.0, -2.0), Vec3::new(1.4, 0.4, 2.0)));
        world.add(Aabb::span(Vec3::new(-0.8, 0.4, -2.0), Vec3::new(0.8, 0.8, 2.0)));
        let slope = 0.4 / 0.6;
        world.add_ramp(Ramp { min: Vec2::splat(-2.0), max: Vec2::splat(2.0), bottom: 0.0, top: 0.8, planes: vec![Vec3::new(slope, 0.0, 2.0 * slope), Vec3::new(-slope, 0.0, 2.0 * slope)], yaw: 0.0 });
        let mut feet = 0.0;
        let mut x = -1.95f32;
        while x < 1.95 {
            let next = world.support(x, 0.0, feet);
            assert!((next - feet).abs() < 0.05, "a jump from {feet} to {next} at x = {x}");
            assert!(!world.blocked(x, 0.0, next, 1.7, 0.3), "the steps under the ramp never block it at x = {x}");
            feet = next;
            x += 0.05;
        }
        assert!((world.support(0.0, 0.0, 1.0) - 0.8).abs() < 1e-5, "the ridge is flat");
        // Half over the gable end, the body is still held up; clear of it, it is not.
        assert!((world.support_within(0.0, 2.2, 0.8, 0.3) - 0.8).abs() < 1e-5);
        assert_eq!(world.support_within(0.0, 2.4, 0.8, 0.3), f32::NEG_INFINITY);
        // Sunk into it: back up on top. On it, or beside it: left alone.
        assert_eq!(world.roof_over(0.0, 0.0, 0.2), Some(0.8));
        assert_eq!(world.roof_over(0.0, 0.0, 0.8), None);
        assert_eq!(world.roof_over(0.0, 2.2, 0.2), None);
    }

    #[test]
    fn a_body_over_a_ledge_stands_on_it() {
        let mut world = StaticWorld::new(50.0);
        world.add(Aabb::span(Vec3::new(0.0, 0.0, -2.0), Vec3::new(1.0, 1.2, 2.0)));
        // Centre just off the ledge, body still over it.
        let (x, z) = (-0.2, 0.0);
        assert_eq!(world.support(x, z, 1.25), f32::NEG_INFINITY, "the centre alone misses it");
        assert!((world.support_within(x, z, 1.25, 0.27) - 1.2).abs() < 1e-5);
    }
}
