//! Putting a horde map together out of separate places: buildings set down at any angle
//! ([`World::erect`]), clearings and winding trails between them ([`World::clearing`],
//! [`World::trail`]), gates across the trails, boarded breaches in the cliffs husks come
//! through, and what grows on the land left over. See `land` for how the ground is cut.

use super::*;
use crate::collide::{turned, StaticWorld};
use crate::worldgen::land::{ragged, Mark, Shore};

/// The four sides of a building on the drawing board: their windows and doors.
#[derive(Clone, Copy, Default)]
pub(super) struct Sides<'a> {
    /// Along the low-Z side, then the high-Z side.
    pub south: &'a [Cut],
    pub north: &'a [Cut],
    /// Along the low-X side, then the high-X side.
    pub west: &'a [Cut],
    pub east: &'a [Cut],
    /// Sides built some other way: 0 south, 1 north, 2 west, 3 east.
    pub skip: &'a [usize],
}

/// How wide the ravine a husk comes down is, to either side.
const RAVINE: f32 = 2.1;

/// The turn that takes +Z (on the drawing board) to `dir`.
pub(super) fn facing(dir: Vec2) -> f32 {
    dir.x.atan2(dir.y)
}

/// A bought way in: where, does the wall run along x, between which zones, price, debris.
pub(super) type Way = (Vec2, bool, (u8, u8), u32, bool);

impl World {
    /// The zones of a map, by name; storeys give the heights they span.
    pub(super) fn zones(names: &[(&'static str, Option<(f32, f32)>)]) -> Vec<HordeZone> {
        names.iter().map(|(name, levels)| HordeZone { name, levels: *levels, ..Default::default() }).collect()
    }

    /// Four walls, `h` high. Windows face out by themselves.
    pub(super) fn walls(&mut self, lay: &mut HordeLayout, rect: (f32, f32, f32, f32), h: f32, sides: Sides, paint: Paint) {
        let (x0, x1, z0, z1) = rect;
        let v = Vec2::new;
        for (i, (a, b, cuts, out)) in [(v(x0, z0), v(x1, z0), sides.south, -1.0), (v(x0, z1), v(x1, z1), sides.north, 1.0), (v(x0, z0), v(x0, z1), sides.west, -1.0), (v(x1, z0), v(x1, z1), sides.east, 1.0)].into_iter().enumerate() {
            if sides.skip.contains(&i) {
                continue;
            }
            let cuts: Vec<Cut> = cuts.iter().map(|c| if let Cut::Window(at, zone, _) = *c { Cut::Window(at, zone, out) } else { *c }).collect();
            self.zline(lay, a, b, h, &cuts, paint);
        }
    }

    /// The floor, walls (paints: wall, floor) and bought ways in of a building, with no roof on it yet.
    pub(super) fn shell(&mut self, lay: &mut HordeLayout, rect: (f32, f32, f32, f32), h: f32, (wall, floor): (Paint, Paint), sides: Sides, ways: &[Way]) {
        let g = lay.ground;
        self.flat(rect.0, rect.1, rect.2, rect.3, g + 0.002, floor);
        self.walls(lay, rect, h, sides, wall);
        for &(at, along_x, zones, price, debris) in ways {
            self.buy_door(lay, at, along_x, 2.4, zones, price, debris);
        }
    }

    /// A pitched roof over `rect`, its ridge along the longer side, `rise` over the eaves at `y`,
    /// open underneath to the rafters.
    pub(super) fn gable(&mut self, rect: (f32, f32, f32, f32), y: f32, rise: f32, (roof, beam): (Paint, Paint)) {
        /// How far it comes out past the walls, and how thick it is.
        const EAVES: f32 = 0.9;
        const THICK: f32 = 0.35;
        let (x0, x1, z0, z1) = rect;
        let long_x = x1 - x0 >= z1 - z0;
        let (long, wide) = if long_x { ((x0, x1), (z0, z1)) } else { ((z0, z1), (x0, x1)) };
        let at = |l: f32, w: f32, up: f32| if long_x { Vec3::new(l, y + up, w) } else { Vec3::new(w, y + up, l) };
        let mid = (wide.0 + wide.1) * 0.5;
        let slope = rise / (mid - wide.0);
        for (edge, s) in [(wide.0, -1.0f32), (wide.1, 1.0)] {
            let points = [long.0 - EAVES, long.1 + EAVES].into_iter().flat_map(|l| {
                [at(l, edge + s * EAVES, -slope * EAVES), at(l, edge + s * EAVES, THICK - slope * EAVES), at(l, mid, rise), at(l, mid, rise + THICK)]
            }).collect();
            self.roofs.push(crate::worldgen::Hull { paint: roof, points, anim: crate::model::Anim::None });
        }
        // The gables, and what holds it all up.
        for l in [long.0, long.1] {
            let points = [l - 0.12, l + 0.12].into_iter().flat_map(|l| [at(l, wide.0, 0.0), at(l, wide.1, 0.0), at(l, mid, rise)]).collect();
            self.roofs.push(crate::worldgen::Hull { paint: beam, points, anim: crate::model::Anim::None });
        }
        let n = ((long.1 - long.0) / 5.0).round().max(2.0);
        for k in 1..n as usize {
            let l = long.0 + (long.1 - long.0) * k as f32 / n;
            self.trim_bar(at(l, wide.0, 0.1), at(l, wide.1, 0.1), 0.3, beam);
            self.trim_bar(at(l, mid, 0.1), at(l, mid, rise), 0.24, beam);
            for w in [wide.0, wide.1] {
                self.trim_bar(at(l, w, 0.0), at(l, mid, rise - 0.12), 0.22, beam);
            }
        }
    }

    /// A hall on its floor plan: floor, walls (paints: wall, floor, trim), bought ways in, and a
    /// roof (nothing climbs up there), flat or a lattice of glass.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn hall(&mut self, lay: &mut HordeLayout, rect: (f32, f32, f32, f32), h: f32, (wall, floor, trim): (Paint, Paint, Paint), sides: Sides, ways: &[Way], glass: bool) {
        let g = lay.ground;
        let (x0, x1, z0, z1) = rect;
        self.flat(x0, x1, z0, z1, g + 0.002, floor);
        self.walls(lay, rect, h, sides, wall);
        for &(at, along_x, zones, price, debris) in ways {
            self.buy_door(lay, at, along_x, 2.4, zones, price, debris);
        }
        self.ring(x0 - 0.2, x1 + 0.2, z0 - 0.2, z1 + 0.2, g + h - 0.5, g + h - 0.2, 0.1, trim, [false; 4]);
        if glass {
            let bar = |w: &mut World, x0: f32, x1: f32, z0: f32, z1: f32, y: f32| w.decor(Aabb::span(Vec3::new(x0, g + h + y, z0), Vec3::new(x1, g + h + y + 0.2, z1)), Paint::Dark);
            let (nx, nz) = (((x1 - x0) / 4.0).round(), ((z1 - z0) / 4.0).round());
            for k in 0..=nx as usize {
                let x = x0 + (x1 - x0) * k as f32 / nx;
                bar(self, x - 0.08, x + 0.08, z0, z1, -0.03);
            }
            for k in 0..=nz as usize {
                let z = z0 + (z1 - z0) * k as f32 / nz;
                bar(self, x0, x1, z - 0.08, z + 0.08, -0.05);
            }
            return;
        }
        self.decor(Aabb::span(Vec3::new(x0 - 0.3, g + h, z0 - 0.3), Vec3::new(x1 + 0.3, g + h + 0.28, z1 + 0.3)), Paint::Dark);
        if h > 5.0 {
            let mut x = x0 + 5.0;
            while x < x1 - 1.0 {
                self.decor(Aabb::span(Vec3::new(x - 0.12, g + h - 0.7, z0 + 0.2), Vec3::new(x + 0.12, g + h - 0.02, z1 - 0.2)), Paint::Dark);
                x += 8.0;
            }
        }
    }

    /// Stands the building drawn since `m` on the map: its floor plan `rect` belongs to `zones`
    /// (its storeys).
    pub(super) fn erect(&mut self, lay: &mut HordeLayout, m: Mark, zones: &[u8], rect: (f32, f32, f32, f32), pose: Pose) {
        self.set_down(lay, m, pose);
        for z in zones {
            lay.zones[*z as usize].rooms.push((rect, pose));
        }
        if let Some(land) = &mut self.land {
            land.sites.push((rect, pose));
        }
    }

    /// Open ground over a paper rectangle that has been set down, its corners rounded off by `r`.
    pub(super) fn court(&mut self, lay: &mut HordeLayout, zone: u8, pose: Pose, rect: (f32, f32, f32, f32), r: f32) {
        let (x0, x1, z0, z1) = (rect.0 + r, rect.1 - r, rect.2 + r, rect.3 - r);
        let at = |x: f32, z: f32| pose.world(Vec2::new(x, z));
        let mid = (z0 + z1) * 0.5;
        let open = &mut lay.zones[zone as usize].open;
        for (a, b) in [(at(x0, z0), at(x1, z0)), (at(x0, z1), at(x1, z1)), (at(x0, z0), at(x0, z1)), (at(x1, z0), at(x1, z1)), (at(x0, mid), at(x1, mid))] {
            open.push(Stroke { a, b, r, s: r });
        }
    }

    /// Open ground along a chain of points, (x, z, how far to either side).
    pub(super) fn clearing(&mut self, lay: &mut HordeLayout, zone: u8, points: &[(f32, f32, f32)]) {
        let open = &mut lay.zones[zone as usize].open;
        if let [(x, z, r)] = *points {
            open.push(Stroke { a: Vec2::new(x, z), b: Vec2::new(x, z), r, s: r });
        }
        for w in points.windows(2) {
            open.push(Stroke { a: Vec2::new(w[0].0, w[0].1), b: Vec2::new(w[1].0, w[1].1), r: w[0].2, s: w[1].2 });
        }
    }

    /// A trodden trail through `points`, `r` to either side, all of it `zone`'s.
    pub(super) fn trail(&mut self, lay: &mut HordeLayout, zone: u8, points: &[Vec2], r: f32) {
        let round = rounded(points);
        for w in round.windows(2) {
            lay.zones[zone as usize].open.push(Stroke { a: w[0], b: w[1], r, s: r });
            if let Some(land) = &mut self.land {
                land.trails.push(Stroke { a: w[0], b: w[1], r: 1.1, s: 1.1 });
            }
        }
    }

    /// A trail from zone `zones.0` to `zones.1` with a gate (or a fall of rubble) across it in
    /// the middle of its leg `leg`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn gated(&mut self, lay: &mut HordeLayout, points: &[Vec2], r: f32, leg: usize, zones: (u8, u8), price: u32, debris: bool, paint: Paint) {
        let (a, b) = (points[leg], points[leg + 1]);
        let (at, dir) = ((a + b) * 0.5, (b - a).normalize_or_zero());
        let mut first: Vec<Vec2> = points[..=leg].to_vec();
        first.push(at - dir * r);
        let mut second = vec![at + dir * r];
        second.extend(&points[leg + 1..]);
        self.trail(lay, zones.0, &first, r);
        self.trail(lay, zones.1, &second, r);
        let m = self.mark(lay);
        let w = r + 2.6;
        self.zline(lay, Vec2::new(-w, 0.0), Vec2::new(w, 0.0), 3.7, &[Cut::Door(0.0, 2.4)], paint);
        for s in [-1.0f32, 1.0] {
            let g = lay.ground;
            self.solid(Aabb::span(Vec3::new(s * 1.55 - 0.32, g, -0.42), Vec3::new(s * 1.55 + 0.32, g + 4.3, 0.42)), Paint::Wood);
            self.decor(Aabb::new(Vec3::new(s * 1.55, g + 4.45, 0.0), Vec3::new(0.2, 0.16, 0.2)), Paint::Glow);
        }
        self.buy_door(lay, Vec2::ZERO, true, 2.4, zones, price, debris);
        self.set_down(lay, m, Pose { from: Vec2::ZERO, to: at, yaw: facing(dir) });
    }

    /// A boarded breach: a side ravine off `zone`'s open ground at `from`, walled off at `at` but
    /// for a window husks tear in through.
    pub(super) fn breach(&mut self, lay: &mut HordeLayout, zone: u8, from: Vec2, at: Vec2, paint: Paint) {
        let dir = (at - from).normalize_or_zero();
        let r = 2.8;
        lay.zones[zone as usize].open.push(Stroke { a: from, b: at - dir * r, r, s: r });
        let m = self.mark(lay);
        self.zline(lay, Vec2::new(-r - 2.2, 0.0), Vec2::new(r + 2.2, 0.0), 3.5, &[Cut::Window(0.0, zone, 1.0)], paint);
        self.set_down(lay, m, Pose { from: Vec2::ZERO, to: at, yaw: facing(dir) });
    }

    /// A long front facing the water (or the wastes): a wall from `a` to `b` with `n` windows,
    /// the ground outside it (on the left going from `a` to `b` if `left`) running down to the shore.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn front(&mut self, lay: &mut HordeLayout, zone: u8, a: Vec2, b: Vec2, left: bool, n: usize, h: f32, paint: Paint, shore: f32) {
        let along = (b - a).normalize_or_zero();
        let long = a.distance(b);
        // Turned -90 degrees (in x, z) is left of the way.
        let out = if left { Vec2::new(along.y, -along.x) } else { Vec2::new(-along.y, along.x) };
        lay.zones[zone as usize].fronts.push((a, b, out));
        let m = self.mark(lay);
        let cuts: Vec<Cut> = (0..n).map(|k| Cut::Window((k as f32 + 0.5 - n as f32 * 0.5) * (long - 3.0) / n as f32, zone, 1.0)).collect();
        self.zline(lay, Vec2::new(-long * 0.5, 0.0), Vec2::new(long * 0.5, 0.0), h, &cuts, paint);
        let mid = (a + b) * 0.5;
        self.set_down(lay, m, Pose { from: Vec2::ZERO, to: mid, yaw: facing(out) });
        if let Some(land) = &mut self.land {
            let r = 5.2;
            land.pockets.push(Stroke { a: a + along * 3.4 + out * r, b: b - along * 3.4 + out * r, r, s: r });
            if shore > 0.0 {
                land.shores.push(Shore { a: mid + out * 3.5, b: mid + out * (3.5 + shore), r: long * 0.5 + 1.0 });
            }
        }
    }

    /// A footbridge between two doorways, each `(where, which way out of it)`: it leaves both
    /// square on and turns in between. Its deck is at `y`, part of (upper-storey) `zone`:
    /// covered and glazed, or open with rails too high to climb. On trestles.
    pub(super) fn skybridge(&mut self, lay: &mut HordeLayout, zone: u8, from: (Vec2, Vec2), to: (Vec2, Vec2), y: f32, look: Bridge) {
        const HALF: f32 = 1.45;
        let g = lay.ground;
        let roofed = look == Bridge::Covered;
        let (deck, low, post) = match look {
            Bridge::Covered => (Paint::Concrete, Paint::Cream, Paint::Dark),
            Bridge::Open => (Paint::Iron, Paint::Steel, Paint::Dark),
            Bridge::Rope => (Paint::Planks, Paint::Wood, Paint::Wood),
        };
        let square = (from.0.distance(to.0) * 0.3).clamp(1.6, 2.8);
        let line = [from.0, from.0 + from.1 * square, to.0 + to.1 * square, to.0];
        // Something `half` wide standing (or lying) from `p` to `q`, between heights.
        let beam = |p: Vec2, q: Vec2, half: f32, y0: f32, y1: f32| {
            let c = (p + q) * 0.5;
            let mut b = Aabb::new(Vec3::new(c.x, (y0 + y1) * 0.5, c.y), Vec3::new(half, (y1 - y0) * 0.5, p.distance(q) * 0.5));
            b.yaw = facing((q - p).normalize_or(Vec2::Y));
            b
        };
        // The corners of each side: where the two legs' edges meet.
        let side = |s: f32| -> Vec<Vec2> {
            (0..4).map(|i| {
                let way = |k: usize| (line[k + 1] - line[k]).normalize_or(Vec2::Y);
                let (a, b) = (way(i.max(1) - 1), way(i.min(2)));
                let n = (a.perp() + b.perp()).normalize_or(a.perp());
                line[i] + n * s / n.dot(a.perp()).max(0.4)
            }).collect()
        };
        for (i, leg) in line.windows(2).enumerate() {
            let way = (leg[1] - leg[0]).normalize_or(Vec2::Y);
            // (Laid a hair apart, and into the doorways at the ends.)
            let lap = if i == 1 { 0.7 } else { 0.35 };
            let top = y - 0.01 - if i == 1 { 0.008 } else { 0.0 };
            self.solid(beam(leg[0] - way * lap, leg[1] + way * lap, HALF + 0.12, top - 0.24, top), deck);
            if roofed {
                self.decor(beam(leg[0] - way * lap, leg[1] + way * lap, HALF + 0.35, y + 3.1 - i as f32 * 0.01, y + 3.3 - i as f32 * 0.01), Paint::Dark);
                let c = (leg[0] + leg[1]) * 0.5;
                self.decor(beam(c - way * 0.6, c + way * 0.6, 0.1, y + 3.0, y + 3.07), Paint::White);
            } else if look == Bridge::Rope {
                let mut d = 0.3;
                while d < leg[0].distance(leg[1]) {
                    self.decor(beam(leg[0] + way * d, leg[0] + way * (d + 0.1), HALF + 0.2, y - 0.3, y + 0.012), Paint::Dark);
                    d += 0.8;
                }
            }
        }
        for s in [-HALF, HALF] {
            for leg in side(s).windows(2) {
                let (p, q) = (leg[0], leg[1]);
                match look {
                    Bridge::Rope => {
                        self.solid(beam(p, q, 0.05, y, y + 0.16), Paint::Wood);
                        self.solid(beam(p, q, 0.05, y + 0.75, y + 0.9), Paint::Bone);
                        self.solid(beam(p, q, 0.05, y + 1.5, y + 1.62), Paint::Bone);
                    }
                    _ => {
                        self.solid(beam(p, q, 0.1, y, y + 1.0), low);
                        self.solid(beam(p, q, 0.08, y + 1.55, y + 1.7), Paint::Dark);
                        if roofed {
                            self.solid(beam(p, q, 0.1, y + 2.6, y + 3.1), low);
                        }
                    }
                }
                let long = p.distance(q);
                let n = (long / 2.4).ceil().max(1.0);
                for k in 0..=n as usize {
                    let c = p.lerp(q, (k as f32 / n).clamp(0.12 / long, 1.0 - 0.12 / long));
                    let way = (q - p).normalize_or(Vec2::Y) * 0.09;
                    self.decor(beam(c - way, c + way, 0.12, y - 0.02, y + if roofed { 3.0 } else { 1.75 }), post);
                }
            }
        }
        // Trestles.
        let (a, b) = (line[1], line[2]);
        let across = (b - a).normalize_or(Vec2::Y).perp();
        for t in if a.distance(b) > 7.0 { vec![0.15f32, 0.85] } else { vec![0.5] } {
            let c = a.lerp(b, t);
            for s in [-1.25f32, 1.25] {
                let p = c + across * s;
                let foot = if look == Bridge::Rope { self.water - 3.0 } else { g - 1.0 };
                self.solid(Aabb::span(Vec3::new(p.x - 0.16, foot, p.y - 0.16), Vec3::new(p.x + 0.16, y - 0.25, p.y + 0.16)), if look == Bridge::Rope { Paint::Wood } else { Paint::Steel });
            }
            self.decor(beam(c - across * 1.25, c + across * 1.25, 0.1, y - 0.75, y - 0.45), Paint::Dark);
        }
        for leg in line.windows(2) {
            lay.zones[zone as usize].open.push(Stroke { a: leg[0], b: leg[1], r: 0.8, s: 0.8 });
            if let Some(land) = &mut self.land {
                land.gullies.push((Stroke { a: leg[0], b: leg[1], r: 2.4, s: 2.4 }, y - 2.4));
            }
        }
    }

    /// Gives everything put down since `m` that wants a wall at its back, and has none (out in
    /// a yard), a piece of old wall to stand against.
    pub(super) fn back_up(&mut self, lay: &HordeLayout, m: &Mark, paint: Paint) {
        let g = lay.ground;
        let machines: Vec<&HordeMachine> = m.new_machines(lay);
        let mut faces: Vec<(Vec2, Vec2)> = lay.buys[m.buys..].iter().filter(|b| b.pos.y < g + 2.0).map(|b| (b.pos.xz(), b.normal)).collect();
        faces.extend(machines.iter().filter(|m| m.pos.y < g + 0.5).map(|m| (m.pos.xz() - m.facing * 1.4, m.facing)));
        faces.retain(|(at, n)| {
            let behind = *at - *n * 0.25;
            !self.blocks[m.blocks..].iter().any(|b| b.solid && b.aabb.touches(behind.x, behind.y, 0.05) && b.aabb.top() > g + 1.8)
        });
        // In runs along the same line, joined up where they are close.
        let line = |(at, n): &(Vec2, Vec2)| ((n.x * 2.0 + n.y) as i32, (at.dot(*n) * 20.0).round() as i32);
        let run = |(at, n): &(Vec2, Vec2)| at.dot(Vec2::new(-n.y, n.x));
        faces.sort_by(|a, b| line(a).cmp(&line(b)).then(run(a).total_cmp(&run(b))));
        let mut i = 0;
        while i < faces.len() {
            let (at, n) = faces[i];
            let (first, mut last) = (run(&faces[i]), run(&faces[i]));
            while i + 1 < faces.len() && line(&faces[i + 1]) == line(&faces[i]) && run(&faces[i + 1]) - last < 5.0 {
                i += 1;
                last = run(&faces[i]);
            }
            i += 1;
            let side = Vec2::new(-n.y, n.x);
            let face = at - side * at.dot(side);
            let (a, b) = (face + side * (first - 1.8), face + side * (last + 1.8));
            let back = -n * T;
            let (lo, hi) = (a.min(b).min(a + back).min(b + back), a.max(b).max(a + back).max(b + back));
            let h = 2.75;
            self.solid(Aabb::span(Vec3::new(lo.x, g - 0.4, lo.y), Vec3::new(hi.x, g + h, hi.y)), paint);
            self.decor(Aabb::span(Vec3::new(lo.x - 0.06, g + h - 0.12, lo.y - 0.06), Vec3::new(hi.x + 0.06, g + h + 0.05, hi.y + 0.06)), Paint::Dark);
            // Broken off higher at one end, and a buttress behind.
            let step = side.abs() * 0.9 + n.abs() * T;
            let corner = if first.rem_euclid(2.0) < 1.0 { lo } else { hi - step };
            self.solid(Aabb::span(Vec3::new(corner.x, g + h, corner.y), Vec3::new(corner.x + step.x, g + h + 0.7, corner.y + step.y)), paint);
            let mid = (a + b) * 0.5 + back;
            let half = side.abs() * 0.3 + n.abs() * 0.35;
            let c = mid - n * 0.35;
            self.solid(Aabb::span(Vec3::new(c.x - half.x, g - 0.4, c.y - half.y), Vec3::new(c.x + half.x, g + 2.45, c.y + half.y)), paint);
        }
    }

    /// A clear floor spot near `want` inside `zone`: away from walls and clutter (`margin`),
    /// windows, doorways, trap floors and other machines.
    fn free_spot(&self, lay: &HordeLayout, want: Vec2, zone: u8, margin: f32) -> Vec2 {
        let z = &lay.zones[zone as usize];
        let floor = Self::zone_floor(lay, zone);
        // On a storey of a building, only what stands on that floor is in the way.
        let taken = |p: Vec2| if z.levels.is_some() { self.solids().any(|b| b.touches(p.x, p.y, margin) && b.top() > floor + 0.05 && b.bottom() < floor + 2.0) } else { self.occupied(p, margin) };
        let ok = |p: Vec2| {
            z.distance(p) < if z.roofed(p) { -1.2 } else { -3.2 }
                && !taken(p)
                && lay.windows.iter().all(|w| w.inside.xz().distance(p) > 2.0)
                && lay.doors.iter().all(|d| Vec2::new(d.aabb.center.x, d.aabb.center.z).distance(p) > 2.5)
                && lay.traps.iter().all(|t| !t.covers(p) && t.panel.pos.xz().distance(p) > 1.5)
                && lay.machines().all(|m| m.pos.xz().distance(p) > 2.0)
        };
        for ring in 0..60 {
            let r = ring as f32 * 0.5;
            let n = (ring * 6).max(1);
            for k in 0..n {
                let p = want + Vec2::from_angle(k as f32 / n as f32 * TAU) * r;
                if ok(p) {
                    return p;
                }
            }
        }
        want
    }

    /// The wonder weapon's three parts, near the `spots` asked for (on the map), one per zone.
    pub(super) fn wonder_parts(&mut self, lay: &mut HordeLayout, spots: [(Vec2, u8); 3]) {
        for (i, (want, zone)) in spots.into_iter().enumerate() {
            let p = self.free_spot(lay, want, zone, 0.9);
            lay.parts.push(HordeMachine { pos: Vec3::new(p.x, Self::zone_floor(lay, zone), p.y), facing: Vec2::Y, zone, kind: i as u8 });
        }
    }

    /// The floor a zone stands on: the map's ground, or its storey's floor (a storey's
    /// levels start a metre under its floor).
    pub(super) fn zone_floor(lay: &HordeLayout, zone: u8) -> f32 {
        match lay.zones[zone as usize].levels {
            Some((bottom, _)) if bottom > f32::MIN => bottom + 1.0,
            _ => lay.ground,
        }
    }

    /// Done laying the map out: cuts the land round it all, finds where husks come from, and
    /// records the layout. No swinging doors or glass on these maps (the horde mode has its own).
    pub(super) fn finish_horde(&mut self, mut lay: HordeLayout) {
        self.doors.clear();
        self.windows.clear();
        self.team_spawns = [Vec::new(), Vec::new()];
        let g = lay.ground;
        let mut land = self.land.take().unwrap_or_default();
        land.open = lay.zones.iter().filter(|z| on_ground(z, g)).flat_map(|z| z.open.iter().copied()).collect();
        // Through every doorway at ground level, and level where anything stands.
        for door in lay.doors.iter().filter(|d| d.aabb.bottom() < g + 0.5) {
            let (c, n) = (door.aabb.center.xz(), door.normal());
            land.pockets.push(Stroke { a: c - n * 2.4, b: c + n * 2.4, r: 1.7, s: 1.7 });
            land.level.push((c, 3.0));
        }
        for b in self.blocks.iter().filter(|b| b.solid && b.aabb.bottom() < g + 0.4) {
            let c = b.aabb.center.xz();
            if land.sites.iter().all(|(rect, pose)| outside(*rect, pose.plan(c)) > 0.5) {
                land.level.push((c, b.aabb.half.xz().length() + 0.4));
            }
        }
        for m in lay.machines() {
            land.level.push((m.pos.xz(), 1.5));
        }
        for t in &lay.traps {
            land.level.push((Vec2::new(t.floor.0 + t.floor.1, t.floor.2 + t.floor.3) * 0.5, 0.5 * Vec2::new(t.floor.1 - t.floor.0, t.floor.3 - t.floor.2).length()));
        }
        self.cut_pockets(&mut lay, &mut land);
        self.land = Some(land);
        self.cut_land();
        self.place_curios(&mut lay);
        self.place_waypoints(&lay);
        self.horde = Some(Box::new(lay));
    }

    /// Cuts a dead-end ravine outside every window for husks to come down: straight out if there
    /// is rock enough, else at a slant; never near another place, or they would break through.
    fn cut_pockets(&self, lay: &mut HordeLayout, land: &mut Land) {
        let mut statics = StaticWorld::new(self.recipe.half_extent);
        for b in self.solids() {
            statics.add(b);
        }
        let zones = &lay.zones;
        let sites = land.sites.clone();
        // How much rock would be left beside a ravine there, past the least there must be.
        let spare = |p: Vec2, d: f32| {
            let open = zones.iter().filter(|z| on_ground(z, lay.ground)).flat_map(|z| &z.open).map(|s| s.distance(p) - ragged(self.recipe.seed, p, land.rough).abs()).fold(f32::MAX, f32::min) - (RAVINE + 2.0) * (0.55 + 0.45 * (d / 3.0).min(1.0));
            let built = sites.iter().map(|(rect, pose)| outside(*rect, pose.plan(p))).fold(f32::MAX, f32::min);
            let stands = if d > 1.5 && statics.blocked(p.x, p.y, lay.ground + 0.3, 1.4, 1.0) { -5.0 } else { 5.0 };
            let walls = if d > 3.0 { built - RAVINE + 0.6 } else { 5.0 };
            open.min(walls).min(stands)
        };
        for w in &mut lay.windows {
            let start = w.outside.xz();
            let mut best: Option<(f32, Vec2)> = None;
            'search: for long in [8.5f32, 7.0, 5.5, 4.5] {
                for k in 0..=14 {
                    let turn = (k as f32 * 0.5).ceil() * 0.13 * if k % 2 == 0 { 1.0 } else { -1.0 };
                    let way = turned(w.out, turn);
                    let least = (0..=16).map(|j| long * j as f32 / 16.0).map(|d| spare(start + way * d, d)).fold(f32::MAX, f32::min);
                    let value = least.min(0.0) * 10.0 + long * 0.1 - turn.abs() * 0.1;
                    if best.is_none_or(|(b, _)| value > b) {
                        best = Some((value, way * long));
                    }
                    if least >= 0.0 {
                        break 'search;
                    }
                }
            }
            let Some((_, way)) = best else { continue };
            let end = start + way;
            land.pockets.push(Stroke { a: start - w.out * 0.4, b: end, r: RAVINE, s: RAVINE });
            w.spawn = Vec3::new(end.x, lay.ground, end.y);
            w.spread = 1.0;
        }
    }

    /// Where a squad starts, and bots roam: over the first zone's open floor.
    fn place_waypoints(&mut self, lay: &HordeLayout) {
        let mut r = 0.0;
        while r <= 20.0 {
            let n = ((r * 1.6) as usize).max(1);
            for k in 0..n {
                let p = self.spawn + Vec2::from_angle(k as f32 / n as f32 * TAU + r) * r;
                if lay.zones[0].distance(p) < -2.4 && !self.occupied(p, 0.6) && !self.cut_off(p) {
                    self.waypoints.push(Vec3::new(p.x, self.height(p.x, p.y), p.y));
                }
            }
            r += 4.0;
        }
    }

    /// What grows and lies about on the land: `tall` things up on the cliffs, thickest along
    /// their edges, and boulders along the foot of them, out of everyone's way.
    pub(super) fn wilds(&mut self, lay_out: &mut Rng, tall: &[(PropKind, f32, f32)], count: usize, boulders: usize) {
        let half = self.recipe.half_extent - 6.0;
        let mut placed = 0;
        for _ in 0..count * 6 {
            if placed >= count {
                break;
            }
            let p = Vec2::new(lay_out.range(-half, half), lay_out.range(-half, half));
            let d = self.rock(p);
            let y = self.height(p.x, p.y);
            if d < 2.4 || y < self.water + 0.5 || (d > 9.0 && lay_out.below(4) != 0) || d > 30.0 {
                continue;
            }
            let (kind, lo, hi) = *lay_out.pick(tall).unwrap_or(&(PropKind::Tree, 1.0, 1.5));
            let scale = lay_out.range(lo, hi);
            self.props.push(Prop { kind, pos: Vec3::new(p.x, y - 0.25, p.y), yaw: lay_out.range(0.0, TAU), scale });
            placed += 1;
        }
        let Some(lay) = self.horde.take() else { return };
        let mut placed = 0;
        for _ in 0..boulders * 40 {
            if placed >= boulders {
                break;
            }
            let p = Vec2::new(lay_out.range(-half, half), lay_out.range(-half, half));
            let d = self.rock(p);
            if !(-0.5..0.5).contains(&d) || lay.zone_at(p).is_none() {
                continue;
            }
            let near = lay.doors.iter().any(|d| d.aabb.center.xz().distance(p) < 4.5)
                || lay.windows.iter().any(|w| w.center.xz().distance(p) < 4.5)
                || lay.machines().any(|m| m.pos.xz().distance(p) < 2.8)
                || lay.buys.iter().any(|b| b.pos.xz().distance(p) < 2.8)
                || lay.traps.iter().any(|t| Vec2::new(t.floor.0 + t.floor.1, t.floor.2 + t.floor.3).distance(p * 2.0) < 14.0)
                || self.land.as_ref().is_some_and(|l| l.sites.iter().any(|(rect, pose)| outside(*rect, pose.plan(p)) < 2.0))
                || self.occupied(p, 1.2);
            if near {
                continue;
            }
            self.props.push(Prop { kind: PropKind::Rock, pos: Vec3::new(p.x, self.height(p.x, p.y) - 0.2, p.y), yaw: 0.0, scale: lay_out.range(0.7, 1.25) });
            placed += 1;
        }
        self.horde = Some(lay);
    }

    /// The roof of a cave over open ground `strokes`: slabs of rock at every angle, `y` up, with
    /// teeth of stone hanging from them (never lower than a head).
    pub(super) fn cave_roof(&mut self, rng: &mut Rng, strokes: &[Stroke], y: f32) {
        for s in strokes {
            let long = s.a.distance(s.b);
            let n = (long / 5.0).ceil() as usize;
            for i in 0..=n {
                let t = i as f32 / n.max(1) as f32;
                let (c, r) = (s.a.lerp(s.b, t), s.r + (s.s - s.r) * t + 2.6);
                let half = Vec3::new(r * 0.8, 1.1, r * 0.8);
                for turn in [0.0f32, 0.8] {
                    let yaw = rng.range(0.0, 0.5) + turn;
                    let lift = rng.range(0.0, 0.5) + turn * 0.4;
                    let mut slab = Aabb::new(Vec3::new(c.x, y + 1.1 + lift, c.y), half);
                    slab.yaw = yaw;
                    self.decor(slab, Paint::Rock);
                }
                let mut crown = Aabb::new(Vec3::new(c.x, y + 3.0, c.y), Vec3::new(r * 0.55, 1.6, r * 0.5));
                crown.yaw = rng.range(0.0, TAU);
                self.decor(crown, Paint::Rock);
                for _ in 0..(r * 0.7) as usize {
                    let p = c + Vec2::from_angle(rng.range(0.0, TAU)) * r * rng.range(0.1, 0.75);
                    let (len, w) = (rng.range(0.4, 1.7), rng.range(0.1, 0.28));
                    let mut tooth = Aabb::span(Vec3::new(p.x - w, y - len, p.y - w), Vec3::new(p.x + w, y + 0.4, p.y + w));
                    tooth.yaw = rng.range(0.0, 1.5);
                    self.decor(tooth, Paint::Rock);
                    let mut tip = Aabb::span(Vec3::new(p.x - w * 0.5, y - len - 0.4, p.y - w * 0.5), Vec3::new(p.x + w * 0.5, y - len, p.y + w * 0.5));
                    tip.yaw = tooth.yaw;
                    self.decor(tip, Paint::Rock);
                }
            }
        }
    }
}

/// A striped tent roof over `rect`, its edge at `y` and two peaks `rise` over that.
pub(super) fn rounded_tent(w: &mut World, rect: (f32, f32, f32, f32), y: f32, rise: f32, stripes: (Paint, Paint)) {
    use crate::{model::Anim, worldgen::Hull};
    /// Strips of cloth round it, how far its edge comes out past the walls, and how deep the
    /// cloth hangs from it.
    const STRIPS: usize = 40;
    const OUT: f32 = 0.6;
    const VALANCE: f32 = 0.55;
    let (c, half) = (Vec2::new(rect.0 + rect.1, rect.2 + rect.3) * 0.5, Vec2::new(rect.1 - rect.0, rect.3 - rect.2) * 0.5 + OUT);
    // Round the edge of the rectangle by the angle seen from the middle, and up to a ridge.
    let rim = |k: usize| {
        let way = Vec2::from_angle((k as f32 + 0.5) * TAU / STRIPS as f32);
        way * (half.x / way.x.abs().max(1e-4)).min(half.y / way.y.abs().max(1e-4))
    };
    let ridge = half.x * 0.5;
    let peak = |p: Vec2| Vec2::new(p.x.clamp(-ridge, ridge), 0.0);
    for k in 0..STRIPS {
        let paint = if k % 2 == 0 { stripes.0 } else { stripes.1 };
        let (a, b) = (rim(k), rim(k + 1));
        // (It sags halfway up, as cloth does.)
        let at = |p: Vec2, t: f32| { let q = p.lerp(peak(p), t); Vec3::new(c.x + q.x, y + rise * (0.35 * t + 0.65 * t * t), c.y + q.y) };
        for (s, t) in [(0.0, 0.4), (0.4, 0.72), (0.72, 1.0)] {
            let mut points = vec![at(a, s), at(b, s), at(a, t), at(b, t)];
            for i in 0..4 {
                points.push(points[i] + Vec3::Y * 0.08);
            }
            w.roofs.push(Hull { paint, points, anim: Anim::None });
        }
        let (low_a, low_b) = (at(a, 0.0), at(b, 0.0));
        let out = Vec3::new(a.x + b.x, 0.0, a.y + b.y).normalize_or(Vec3::X) * 0.05;
        let tip = (low_a + low_b) * 0.5 - Vec3::Y * VALANCE;
        w.roofs.push(Hull { paint: if k % 2 == 0 { stripes.1 } else { stripes.0 }, points: vec![low_a, low_b, tip, low_a + out, low_b + out, tip + out], anim: Anim::None });
    }
    for x in [-ridge, ridge] {
        let top = Vec3::new(c.x + x, y + rise, c.y);
        w.trim_rod(top, top + Vec3::Y * 1.6, 0.06, Paint::Oak);
        w.flags.push(top + Vec3::Y * 1.6);
    }
}

/// What a footbridge is made of.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Bridge {
    Covered,
    Open,
    Rope,
}

/// Is a zone's open ground on the ground (and not a bridge between storeys)?
fn on_ground(zone: &HordeZone, g: f32) -> bool {
    zone.levels.is_none_or(|(low, high)| low < g && high < g + 4.0)
}

/// The corners of a path taken off (twice over), so that it winds instead of zigzagging.
fn rounded(points: &[Vec2]) -> Vec<Vec2> {
    let mut path = points.to_vec();
    for _ in 0..2 {
        if path.len() < 3 {
            break;
        }
        let mut next = vec![path[0]];
        for (i, w) in path.windows(2).enumerate() {
            if i > 0 {
                next.push(w[0].lerp(w[1], 0.25));
            }
            if i + 2 < path.len() {
                next.push(w[0].lerp(w[1], 0.75));
            }
        }
        next.extend(path.last());
        path = next;
    }
    path
}
