//! Building at any angle. Every builder draws square to the world, so a thing that is to stand
//! askew is built on a plot of its own whose ground is this map's ground seen turned
//! ([`World::plot_at`]), finished there, and then set in turned back again ([`World::set_in`]).

use super::*;
use crate::collide::turned;
use glam::Quat;

impl World {
    /// An empty stretch of this map's ground to build one thing on, `half` metres to each side of
    /// `at`, as somebody sees it who is turned by `yaw`, and with `lift` taken off its height (for what is
    /// drawn at one height and has to stand at another).
    pub(super) fn plot_at(&self, layout: Layout, at: Vec2, yaw: f32, half: f32, seed: u64, lift: f32) -> World {
        let recipe = WorldRecipe { layout, half_extent: half, seed, ..self.recipe };
        let side = (2.0 * half / recipe.cell).round() as usize + 1;
        let heights = (0..side * side)
            .map(|i| {
                let p = at + turned(Vec2::new((i % side) as f32 * recipe.cell - half, (i / side) as f32 * recipe.cell - half), yaw);
                self.height(p.x, p.y) - lift
            })
            .collect();
        World { recipe, side, heights, arena: half, war: self.war.as_ref().map(|_| Default::default()), ..World::bare(recipe) }
    }

    /// What is done to a whole map once everything stands, done to a plot: ways in kept clear,
    /// cars glazed, lamps lit.
    pub(super) fn finish_plot(&mut self) {
        self.roads.clear();
        self.pave();
        self.clear_doorways();
        self.check_access();
        self.glaze_cars();
        let lamps: Vec<_> = self.props.iter().filter(|p| p.kind == PropKind::Lamp).map(|p| (p.pos, p.scale)).collect();
        for (pos, scale) in lamps {
            self.lights.push(MapLight { at: pos + Vec3::Y * 2.8 * scale, paint: Paint::Spark, intensity: 70_000.0, range: 12.0, dusk: true, ..Default::default() });
        }
        let mut rng = Rng::new(self.recipe.seed ^ 0x11);
        self.settle_lights(&mut rng);
    }

    /// Puts a finished plot into this map with its middle at `at`, turned by `yaw` and `lift` higher than it
    /// was drawn.
    pub(super) fn set_in(&mut self, mut plot: World, at: Vec2, yaw: f32, lift: f32) {
        plot.turn(yaw);
        plot.raise(lift);
        self.annex(plot, at, f32::INFINITY);
    }

    /// Lifts everything on the map (but not the ground).
    fn raise(&mut self, by: f32) {
        if by == 0.0 {
            return;
        }
        self.blocks.iter_mut().for_each(|b| b.aabb.center.y += by);
        self.dressing.iter_mut().for_each(|p| p.pos.y += by);
        self.props.iter_mut().for_each(|p| p.pos.y += by);
        self.lights.iter_mut().for_each(|l| l.at.y += by);
        self.doors.iter_mut().for_each(|d| d.center.y += by);
        self.windows.iter_mut().for_each(|w| w.center.y += by);
        self.clutter.iter_mut().for_each(|c| c.pos.y += by);
        self.thresholds.iter_mut().for_each(|t| t.0.y += by);
        for ladder in &mut self.ladders {
            ladder.foot.y += by;
            ladder.top += by;
        }
        for r in &mut self.ramps {
            r.planes.iter_mut().for_each(|p| p.z += by);
        }
        for p in self.roofs.iter_mut().flat_map(|h| &mut h.points).chain(self.paving.iter_mut().flat_map(|t| &mut t.1)).chain(&mut self.grass).chain(&mut self.flames).chain(&mut self.flags).chain(&mut self.waypoints).chain(&mut self.fountain).chain(&mut self.landing_zones) {
            p.y += by;
        }
    }

    /// Turns everything on the map (but not the ground) about its middle.
    fn turn(&mut self, yaw: f32) {
        if yaw == 0.0 {
            return;
        }
        let spin = Quat::from_rotation_y(yaw);
        let lift = |p: Vec3| {
            let q = turned(Vec2::new(p.x, p.z), yaw);
            Vec3::new(q.x, p.y, q.y)
        };
        for b in &mut self.blocks {
            b.aabb = Aabb { center: lift(b.aabb.center), ..b.aabb }.turned(yaw);
        }
        for part in &mut self.dressing {
            part.pos = lift(part.pos);
            part.rot = spin * part.rot;
        }
        for prop in &mut self.props {
            prop.pos = lift(prop.pos);
            prop.yaw += yaw;
        }
        for p in self.roofs.iter_mut().flat_map(|h| &mut h.points).chain(self.paving.iter_mut().flat_map(|t| &mut t.1)).chain(&mut self.grass).chain(&mut self.flames).chain(&mut self.flags).chain(&mut self.waypoints).chain(&mut self.fountain).chain(&mut self.landing_zones) {
            *p = lift(*p);
        }
        for r in &mut self.ramps {
            let middle = (r.min + r.max) * 0.5;
            let by = turned(middle, yaw) - middle;
            r.min += by;
            r.max += by;
            r.planes.iter_mut().for_each(|p| p.z -= p.x * by.x + p.y * by.y);
            r.yaw += yaw;
        }
        for light in &mut self.lights {
            light.at = lift(light.at);
        }
        for door in &mut self.doors {
            door.center = lift(door.center);
            door.yaw += yaw;
        }
        for window in &mut self.windows {
            window.center = lift(window.center);
            window.yaw += yaw;
        }
        for piece in &mut self.clutter {
            piece.pos = lift(piece.pos);
            piece.yaw += yaw;
        }
        for ladder in &mut self.ladders {
            ladder.foot = lift(ladder.foot);
            ladder.out = turned(ladder.out, yaw);
        }
        for area in &mut self.areas {
            // (Areas stay square to the world: as much of it as takes in the turned one.)
            let (middle, half) = ((area.lo + area.hi) * 0.5, (area.hi - area.lo) * 0.5);
            let reach = Aabb::new(Vec3::ZERO, Vec3::new(half.x, 0.0, half.y)).turned(yaw).reach();
            let middle = turned(middle, yaw);
            (area.lo, area.hi) = (middle - Vec2::new(reach.x, reach.z), middle + Vec2::new(reach.x, reach.z));
        }
        for p in self.team_spawns.iter_mut().flatten() {
            *p = turned(*p, yaw);
        }
        for (_, p, _) in &mut self.street_items {
            *p = turned(*p, yaw);
        }
        for (p, _) in &mut self.thresholds {
            *p = lift(*p);
        }
        // (Paved already, where they were drawn.)
        self.lanes.clear();
        self.roads.clear();
        if let Some(war) = &mut self.war {
            for pad in &mut war.pads {
                pad.at = turned(pad.at, yaw);
                pad.yaw += yaw;
            }
            for point in &mut war.points {
                point.1 = turned(point.1, yaw);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A house built askew stops the same bodies its square twin does, seen from its own side.
    #[test]
    fn a_turned_house_is_the_same_house() {
        let map = World::generate(WorldRecipe::battlefield(Biome::IronShoals, Weather::Clear));
        let flat = World { heights: vec![3.0; map.heights.len()], ..World::bare(map.recipe) };
        let flat = World { side: map.side, ..flat };
        let (at, yaw) = (Vec2::new(40.0, -25.0), 0.7);
        let build = |yaw: f32| {
            let mut plot = flat.plot_at(Layout::Battlefield, at, yaw, 20.0, 9, 0.0);
            plot.house(&mut Rng::new(4), Vec2::new(1.0, 0.5), Vec2::new(6.0, 5.0), 2, 0);
            plot.finish_plot();
            plot
        };
        let (square, mut askew) = (build(yaw), World { side: 2, heights: vec![3.0; 4], ..World::bare(map.recipe) });
        askew.set_in(build(yaw), at, yaw, 0.0);
        assert!(square.doors.len() == askew.doors.len() && !square.doors.is_empty());
        let (a, b) = (square.statics(), askew.statics());
        for i in 0..4000 {
            // (Off the round numbers, where a hair decides whether two things touch.)
            let p = Vec2::new((i % 80) as f32 * 0.25 - 9.963, (i / 80) as f32 * 0.4 - 9.981);
            let q = at + turned(p, yaw);
            for feet in [3.2, 5.0, 6.4, 9.0] {
                assert_eq!(a.blocked(p.x, p.y, feet, 1.7, 0.3), b.blocked(q.x, q.y, feet, 1.7, 0.3), "at {p} feet {feet}");
                let (one, other) = (a.support(p.x, p.y, feet), b.support(q.x, q.y, feet));
                assert!(one == other || (one - other).abs() < 0.01, "at {p} feet {feet}: {one} {other}");
            }
        }
        for (x, y) in square.doors.iter().zip(&askew.doors) {
            let q = at + turned(Vec2::new(x.center.x, x.center.z), yaw);
            assert!(q.distance(Vec2::new(y.center.x, y.center.z)) < 0.01 && y.yaw == yaw);
        }
    }
}
