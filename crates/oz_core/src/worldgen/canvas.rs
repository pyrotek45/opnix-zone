//! The empty worlds of Forge: flat ground, one big hall or open water, with a base at each
//! end so they can be played on from the first block placed.

use super::*;

impl World {
    /// Dead flat, so what is built on it stands level, falling away into the sea at the edge.
    pub(super) fn canvas_height(&self, x: f32, z: f32) -> f32 {
        let reach = self.recipe.main_radius;
        // (The meadow is an island like any other: round-cornered, with capes and coves. Fully flat
        // as far as things can be built.)
        let inside = if self.recipe.layout == Layout::Meadow {
            let round = (x.powi(4) + z.powi(4)).powf(0.25);
            reach + 3.0 - round + 7.0 * noise::fbm(self.recipe.seed, x * 0.028, z * 0.028, 3)
        } else {
            reach - x.abs().max(z.abs())
        };
        let shore = (inside / 8.0).clamp(-1.0, 1.0);
        (shore * 1.4).min(0.0)
    }

    pub(super) fn canvas(&mut self) {
        let reach = match self.recipe.layout {
            Layout::Hangar => {
                self.bare_hall();
                38.0
            }
            Layout::OpenSea => {
                self.raft();
                5.0
            }
            _ => 48.0,
        };
        for team in 0..2 {
            let x = if team == 0 { -reach } else { reach };
            let step = if self.recipe.layout.drowns() { 1.6 } else { 3.0 };
            self.team_spawns[team] = (0..6).map(|i| Vec2::new(x + (i % 2) as f32 * step * if team == 0 { 1.0 } else { -1.0 }, (i as f32 - 2.5) * step)).collect();
            if self.recipe.layout.drowns() {
                let feet: Vec<Vec3> = self.team_spawns[team].iter().map(|p| Vec3::new(p.x, 0.0, p.y)).collect();
                self.raised_spawns.extend(feet);
            }
        }
        self.spawn = self.team_spawns[0][2];
    }

    /// A deck to start from, floating on the sea.
    fn raft(&mut self) {
        let half = 8.0;
        self.solid(Aabb::span(Vec3::new(-half, -0.9, -half), Vec3::new(half, 0.0, half)), Paint::Planks);
        for side in [-1.0, 1.0] {
            self.decor(Aabb::new(Vec3::new(side * half, -0.12, 0.0), Vec3::new(0.12, 0.14, half + 0.1)), Paint::Wood);
            self.decor(Aabb::new(Vec3::new(0.0, -0.12, side * half), Vec3::new(half + 0.1, 0.14, 0.12)), Paint::Wood);
            for x in [-1.0, 1.0] {
                let at = Vec3::new(x * (half - 0.4), 0.0, side * (half - 0.4));
                self.decor(Aabb::new(at + Vec3::Y * 0.5, Vec3::new(0.1, 0.5, 0.1)), Paint::Dark);
                self.decor(Aabb::new(at + Vec3::Y * 1.08, Vec3::new(0.12, 0.1, 0.12)), Paint::Glow);
                self.lights.push(MapLight { at: at + Vec3::Y * 1.4, paint: Paint::Glow, intensity: 46_000.0, range: 11.0, ..Default::default() });
            }
        }
    }

    /// Four walls, a roof on trusses and rows of lamps, 104 m each way and 30 m high.
    fn bare_hall(&mut self) {
        let (half, height) = (52.0, 30.0);
        self.solid(Aabb::span(Vec3::new(-half, -0.6, -half), Vec3::new(half, 0.02, half)), Paint::Steel);
        for side in [-1.0f32, 1.0] {
            let (a, b) = (side * half, side * (half + 1.0));
            self.solid(Aabb::span(Vec3::new(a, -0.5, -half - 1.0), Vec3::new(b, height, half + 1.0)), Paint::Slate);
            self.solid(Aabb::span(Vec3::new(-half, -0.5, a), Vec3::new(half, height, b)), Paint::Slate);
            // A painted band and a lit strip at head height, so the walls read as walls.
            let inner = side * (half - 0.05);
            for (y, tall, paint) in [(0.6, 0.6, Paint::Dark), (3.2, 0.12, Paint::Mustard), (6.0, 0.08, Paint::Aether)] {
                self.decor(Aabb::new(Vec3::new(inner, y, 0.0), Vec3::new(0.06, tall, half)), paint);
                self.decor(Aabb::new(Vec3::new(0.0, y, inner), Vec3::new(half, tall, 0.06)), paint);
            }
            for i in -4..=4 {
                let along = i as f32 * 12.0;
                self.solid(Aabb::span(Vec3::new(a, 0.0, along - 0.5), Vec3::new(a - side * 0.7, height, along + 0.5)), Paint::Iron);
                self.solid(Aabb::span(Vec3::new(along - 0.5, 0.0, a), Vec3::new(along + 0.5, height, a - side * 0.7)), Paint::Iron);
            }
        }
        self.solid(Aabb::span(Vec3::new(-half - 1.0, height, -half - 1.0), Vec3::new(half + 1.0, height + 0.8, half + 1.0)), Paint::Dark);
        for i in -4..=4 {
            let x = i as f32 * 12.0;
            self.decor(Aabb::new(Vec3::new(x, height - 0.7, 0.0), Vec3::new(0.3, 0.5, half)), Paint::Iron);
        }
        for i in -2..=2 {
            for k in -2..=2 {
                let at = Vec3::new(i as f32 * 20.0, height - 1.6, k as f32 * 20.0);
                self.decor(Aabb::new(at, Vec3::new(1.8, 0.14, 0.5)), Paint::White);
                // Warm lamps down the middle, cool ones to the sides.
                let paint = if i == 0 { Paint::Spark } else { Paint::White };
                self.lights.push(MapLight { at: at - Vec3::Y * 0.8, paint, intensity: 900_000.0, range: 46.0, ..Default::default() });
            }
        }
        for (i, x) in [-44.0, 44.0].into_iter().enumerate() {
            let paint = [Paint::Aether, Paint::Coral][i];
            for z in [-10.0, 10.0] {
                self.lights.push(MapLight { at: Vec3::new(x, 4.0, z), paint, intensity: 90_000.0, range: 18.0, ..Default::default() });
            }
        }
    }
}
