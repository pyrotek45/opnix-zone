//! Wraithwater Isle: a pirate island in the fog, built for a full squad.
//!
//! You come ashore on the landing beach on the south side. The old harbour town spreads
//! north from it inside its sea walls: the fishers' row and the salt cellars to the west, the
//! smugglers' dock to the east, the Drowned Lantern tavern, the gallows square, the ropewalk
//! and the shipwright's yard behind them. On the east side a black galleon, the Widow, lies
//! beached against the wall: you board her through holes in her hull and climb from the hold
//! to her deck. North of the square are the chapel of the drowned, the pirates' graveyard and
//! the mangrove bog; then the governor's manor (two storeys), the skull cavern, the lighthouse
//! on its point and the wreckers' cove. The reforge waits on the bastion of Blackwall Fort in
//! the north-east corner, reached along the ramparts from the Widow's deck, the manor's study
//! or the cove, behind the dearest doors on the island.
//!
//! Husks crawl up out of the sea onto the beaches and climb in through the windows and the
//! Widow's gunports.

use super::{Cut, DOORWAY, HordeLayout, HordeZone, T, perk_id};
use crate::{
    collide::Aabb,
    kit::gun,
    model::Paint,
    rng::Rng,
    worldgen::{MapLight, Prop, PropKind, World},
};
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Ground height inside the island's walls.
pub(super) const ISLE_GROUND: f32 = 1.2;
/// Storey height of the Widow's deck, the manor's upper floor and the fort's ramparts.
const UP: f32 = 4.0;
/// Height of the town's walls between yards.
const WALL: f32 = 4.6;

impl World {
    pub(in crate::worldgen) fn isle(&mut self, rng: &mut Rng) {
        let g = ISLE_GROUND;
        let f2 = g + UP;
        let mut lay = HordeLayout { name: "WRAITHWATER ISLE", ground: g, ..Default::default() };
        use Cut::{Door, Window};
        let v = Vec2::new;
        let every = super::EVERY_LEVEL;
        let below = (f32::MIN, g + 3.0);
        let above = (g + 3.0, f32::MAX);
        lay.zones = vec![
            HordeZone { name: "LANDING BEACH", rect: (-14.0, 14.0, -56.0, -28.0), levels: every },
            HordeZone { name: "FISHERS' ROW", rect: (-42.0, -14.0, -56.0, -28.0), levels: every },
            HordeZone { name: "SMUGGLERS' DOCK", rect: (14.0, 42.0, -56.0, -28.0), levels: every },
            HordeZone { name: "SALT CELLARS", rect: (-70.0, -42.0, -56.0, -28.0), levels: every },
            HordeZone { name: "THE WIDOW'S HOLD", rect: (42.0, 70.0, -56.0, 0.0), levels: below },
            HordeZone { name: "THE WIDOW'S DECK", rect: (42.0, 70.0, -56.0, 0.0), levels: above },
            HordeZone { name: "THE DROWNED LANTERN", rect: (-14.0, 14.0, -28.0, 0.0), levels: every },
            HordeZone { name: "GALLOWS SQUARE", rect: (-42.0, -14.0, -28.0, 0.0), levels: every },
            HordeZone { name: "ROPEWALK", rect: (-70.0, -42.0, -28.0, 0.0), levels: every },
            HordeZone { name: "SHIPWRIGHT'S YARD", rect: (14.0, 42.0, -28.0, 0.0), levels: every },
            HordeZone { name: "CHAPEL OF THE DROWNED", rect: (-14.0, 14.0, 0.0, 28.0), levels: every },
            HordeZone { name: "PIRATES' GRAVEYARD", rect: (-42.0, -14.0, 0.0, 28.0), levels: every },
            HordeZone { name: "MANGROVE BOG", rect: (-70.0, -42.0, 0.0, 56.0), levels: every },
            HordeZone { name: "GOVERNOR'S MANOR", rect: (14.0, 42.0, 0.0, 28.0), levels: below },
            HordeZone { name: "GOVERNOR'S STUDY", rect: (14.0, 42.0, 0.0, 28.0), levels: (g + 3.0, g + 7.0) },
            HordeZone { name: "BLACKWALL FORT", rect: (42.0, 70.0, 0.0, 56.0), levels: every },
            HordeZone { name: "LIGHTHOUSE POINT", rect: (-14.0, 14.0, 28.0, 56.0), levels: every },
            HordeZone { name: "SKULL CAVERN", rect: (-42.0, -14.0, 28.0, 56.0), levels: every },
            HordeZone { name: "WRECKERS' COVE", rect: (14.0, 42.0, 28.0, 56.0), levels: every },
        ];

        let floors = [
            Paint::Sand, Paint::Planks, Paint::Planks, Paint::Slate, Paint::Planks, Paint::Planks, Paint::Planks, Paint::Slate, Paint::Planks, Paint::Sand,
            Paint::Slate, Paint::Leaf, Paint::Shell, Paint::Carpet, Paint::Carpet, Paint::Concrete, Paint::Rock, Paint::Rock, Paint::Sand,
        ];
        for (i, (zone, paint)) in lay.zones.clone().iter().zip(floors).enumerate() {
            let (x0, x1, z0, z1) = zone.rect;
            let y = if matches!(i, 5 | 14) { f2 } else { g };
            self.flat(x0, x1, z0, z1, y + 0.002, paint);
        }

        // The sea walls round the town: rough stone, windows onto the beaches all round.
        let sea = Paint::Rock;
        self.zline(&mut lay, v(-70.0, -56.0), v(42.0, -56.0), WALL, &[Window(-62.0, 3, -1.0), Window(-50.0, 3, -1.0), Window(-36.0, 1, -1.0), Window(-22.0, 1, -1.0), Window(-9.0, 0, -1.0), Window(0.0, 0, -1.0), Window(9.0, 0, -1.0), Window(20.0, 2, -1.0), Window(34.0, 2, -1.0)], sea);
        self.zline(&mut lay, v(-70.0, 56.0), v(42.0, 56.0), WALL + 1.0, &[Window(-62.0, 12, 1.0), Window(-50.0, 12, 1.0), Window(-36.0, 17, 1.0), Window(-22.0, 17, 1.0), Window(-10.0, 16, 1.0), Window(-4.0, 16, 1.0), Window(12.0, 16, 1.0), Window(20.0, 18, 1.0), Window(34.0, 18, 1.0)], sea);
        self.zline(&mut lay, v(-70.0, -56.0), v(-70.0, 56.0), WALL, &[Window(-42.0, 3, -1.0), Window(-20.0, 8, -1.0), Window(-8.0, 8, -1.0), Window(8.0, 12, -1.0), Window(20.0, 12, -1.0), Window(48.0, 12, -1.0)], sea);

        // The Widow: her hull is the wall on three sides of the hold, gunports for windows,
        // and her bulwarks stand a man's chest above her deck.
        let hull = Paint::Wood;
        let bulwark = UP + 1.2;
        self.zline(&mut lay, v(70.0, -56.0), v(70.0, 0.0), bulwark, &[Window(-48.0, 4, 1.0), Window(-36.0, 4, 1.0), Window(-24.0, 4, 1.0), Window(-12.0, 4, 1.0)], hull);
        self.zline(&mut lay, v(42.0, -56.0), v(70.0, -56.0), bulwark, &[Window(50.0, 4, -1.0)], hull);
        self.zline(&mut lay, v(42.0, -56.0), v(42.0, 0.0), bulwark, &[Door(-42.0, 2.4), Door(-14.0, 2.4)], hull);
        // Her stern against the fort: solid below the deck, a door onto the rampart above.
        self.zline(&mut lay, v(42.0, 0.0), v(70.0, 0.0), UP, &[], Paint::Rock);
        self.on_floor(&mut lay, f2, |w, lay| w.zline(lay, v(42.0, 0.0), v(70.0, 0.0), 3.2, &[Door(64.0, 2.4)], hull));

        // Blackwall Fort's curtain walls: tall dressed stone, windows onto the shingle.
        let fort = Paint::Concrete;
        self.zline(&mut lay, v(70.0, 0.0), v(70.0, 56.0), 7.0, &[Window(10.0, 15, 1.0), Window(22.0, 15, 1.0), Window(34.0, 15, 1.0)], fort);
        self.zline(&mut lay, v(42.0, 56.0), v(70.0, 56.0), 7.0, &[Window(48.0, 15, 1.0), Window(56.0, 15, 1.0)], fort);

        // The town's own walls between the yards: timber palisades, brick, and the cavern's rock.
        let pal = Paint::Wood;
        let brick = Paint::Brick;
        self.zline(&mut lay, v(-42.0, -56.0), v(-42.0, 0.0), WALL, &[Door(-42.0, 2.4), Door(-14.0, 2.4)], brick);
        self.zline(&mut lay, v(-42.0, 0.0), v(-42.0, 28.0), WALL, &[Door(14.0, 2.4)], pal);
        self.zline(&mut lay, v(-42.0, 28.0), v(-42.0, 56.0), WALL + 1.0, &[Door(42.0, 2.4)], Paint::Rock);
        self.zline(&mut lay, v(-14.0, -56.0), v(-14.0, -28.0), WALL, &[Door(-42.0, 2.4)], pal);
        self.zline(&mut lay, v(-14.0, -28.0), v(-14.0, 0.0), WALL, &[Door(-14.0, 2.4)], brick);
        self.zline(&mut lay, v(-14.0, 0.0), v(-14.0, 28.0), WALL, &[Door(14.0, 2.4)], Paint::Slate);
        self.zline(&mut lay, v(-14.0, 28.0), v(-14.0, 56.0), WALL + 1.0, &[Door(42.0, 2.4)], Paint::Rock);
        self.zline(&mut lay, v(14.0, -56.0), v(14.0, -28.0), WALL, &[Door(-42.0, 2.4)], pal);
        self.zline(&mut lay, v(14.0, -28.0), v(14.0, 0.0), WALL, &[Door(-14.0, 2.4)], brick);
        self.zline(&mut lay, v(14.0, 28.0), v(14.0, 56.0), WALL, &[Door(42.0, 2.4)], pal);
        self.zline(&mut lay, v(-70.0, -28.0), v(-42.0, -28.0), WALL, &[Door(-56.0, 2.4)], brick);
        self.zline(&mut lay, v(-42.0, -28.0), v(-14.0, -28.0), WALL, &[Door(-28.0, 2.4)], pal);
        self.zline(&mut lay, v(-14.0, -28.0), v(14.0, -28.0), WALL, &[Door(0.0, 2.4)], brick);
        self.zline(&mut lay, v(14.0, -28.0), v(42.0, -28.0), WALL, &[Door(28.0, 2.4)], pal);
        self.zline(&mut lay, v(-70.0, 0.0), v(-42.0, 0.0), WALL, &[Door(-56.0, 2.4)], brick);
        self.zline(&mut lay, v(-42.0, 0.0), v(-14.0, 0.0), WALL, &[Door(-28.0, 2.4)], Paint::Slate);
        self.zline(&mut lay, v(-14.0, 0.0), v(14.0, 0.0), WALL, &[Door(0.0, 2.4)], brick);
        self.zline(&mut lay, v(-42.0, 28.0), v(-14.0, 28.0), WALL + 1.0, &[Door(-28.0, 2.4)], Paint::Rock);
        self.zline(&mut lay, v(-14.0, 28.0), v(14.0, 28.0), WALL, &[Door(6.0, 2.4)], Paint::Slate);
        self.zline(&mut lay, v(42.0, 28.0), v(42.0, 56.0), 7.0, &[Door(42.0, 2.4)], fort);

        // The governor's manor: two storeys under a slate roof.
        let manor = Paint::Cream;
        let roof_y = 8.6;
        self.zline(&mut lay, v(14.0, 0.0), v(14.0, 28.0), roof_y, &[Door(14.0, 2.4)], manor);
        self.zline(&mut lay, v(14.0, 0.0), v(42.0, 0.0), roof_y, &[Door(28.0, 2.4)], manor);
        self.zline(&mut lay, v(14.0, 28.0), v(42.0, 28.0), roof_y, &[Door(28.0, 2.4)], manor);
        self.zline(&mut lay, v(42.0, 0.0), v(42.0, 28.0), UP, &[], fort);
        self.on_floor(&mut lay, f2, |w, lay| w.zline(lay, v(42.0, 0.0), v(42.0, 28.0), roof_y - UP, &[Door(14.0, 2.4)], manor));

        let doors = [
            (v(-14.0, -42.0), false, (0, 1), 750, false, g),
            (v(14.0, -42.0), false, (0, 2), 750, true, g),
            (v(0.0, -28.0), true, (0, 6), 1000, false, g),
            (v(-42.0, -42.0), false, (1, 3), 1000, true, g),
            (v(-28.0, -28.0), true, (1, 7), 1000, false, g),
            (v(28.0, -28.0), true, (2, 9), 1000, false, g),
            (v(42.0, -42.0), false, (2, 4), 1250, true, g),
            (v(42.0, -14.0), false, (9, 4), 1250, false, g),
            (v(-56.0, -28.0), true, (3, 8), 1000, false, g),
            (v(-14.0, -14.0), false, (6, 7), 1000, false, g),
            (v(14.0, -14.0), false, (6, 9), 1000, true, g),
            (v(-42.0, -14.0), false, (7, 8), 1000, false, g),
            (v(-56.0, 0.0), true, (8, 12), 1250, true, g),
            (v(-28.0, 0.0), true, (7, 11), 1250, false, g),
            (v(0.0, 0.0), true, (6, 10), 1250, false, g),
            (v(28.0, 0.0), true, (9, 13), 1250, false, g),
            (v(-42.0, 14.0), false, (11, 12), 1250, true, g),
            (v(-14.0, 14.0), false, (10, 11), 1250, false, g),
            (v(14.0, 14.0), false, (10, 13), 1250, false, g),
            (v(43.4, -36.0), true, (4, 5), 1500, false, g),
            (v(40.6, 4.0), true, (13, 14), 1500, false, g),
            (v(6.0, 28.0), true, (10, 16), 1500, false, g),
            (v(-28.0, 28.0), true, (11, 17), 1500, true, g),
            (v(-42.0, 42.0), false, (12, 17), 1500, false, g),
            (v(-14.0, 42.0), false, (16, 17), 1500, true, g),
            (v(14.0, 42.0), false, (16, 18), 1500, false, g),
            (v(28.0, 28.0), true, (13, 18), 1500, false, g),
            (v(42.0, 42.0), false, (18, 15), 3000, true, g),
            (v(64.0, 0.0), true, (5, 15), 3000, false, f2),
            (v(42.0, 14.0), false, (14, 15), 3000, false, f2),
        ];
        for (at, along_x, zones, price, debris, floor) in doors {
            self.on_floor(&mut lay, floor, |w, lay| w.buy_door(lay, at, along_x, 2.4, zones, price, debris));
        }

        self.isle_beach(&mut lay, rng);
        self.isle_fishers(&mut lay, rng);
        self.isle_dock(&mut lay, rng);
        self.isle_cellars(&mut lay);
        self.isle_widow(&mut lay, f2);
        self.isle_tavern(&mut lay);
        self.isle_gallows(&mut lay);
        self.isle_ropewalk(&mut lay);
        self.isle_yard(&mut lay);
        self.isle_chapel(&mut lay);
        self.isle_graveyard(&mut lay, rng);
        self.isle_bog(&mut lay, rng);
        self.isle_manor(&mut lay, f2, roof_y);
        self.isle_fort(&mut lay, f2);
        self.isle_lighthouse(&mut lay);
        self.isle_cavern(&mut lay, rng);
        self.isle_cove(&mut lay);
        self.isle_shores(rng);

        self.spawn = Vec2::new(0.0, -44.0);
        self.waypoints_over(g, (-12.0, 12.0, -54.0, -30.0), 5.0);
        // The Wraithfire Culverin: its parts are on the Widow's deck, in the graveyard and out in
        // the bog; it is put together on the altar of bones in the skull cavern.
        self.wonder_parts(&mut lay, [(Vec2::new(56.0, -34.0), 5), (Vec2::new(-20.0, 22.0), 11), (Vec2::new(-48.0, 50.0), 12)], (Vec2::new(-28.0, 55.8), 17, Some(Vec2::NEG_Y)));
        self.finish_horde(lay);
    }

    // ---- Small furniture -----------------------------------------------------------------

    /// A barrel standing at `p` on a floor at `y`.
    fn barrel(&mut self, p: Vec2, y: f32, paint: Paint) {
        self.solid(Aabb::span(Vec3::new(p.x - 0.36, y, p.y - 0.36), Vec3::new(p.x + 0.36, y + 1.0, p.y + 0.36)), paint);
        for h in [0.15, 0.8] {
            self.decor(Aabb::span(Vec3::new(p.x - 0.38, y + h, p.y - 0.38), Vec3::new(p.x + 0.38, y + h + 0.07, p.y + 0.38)), Paint::Dark);
        }
        self.decor(Aabb::span(Vec3::new(p.x - 0.3, y + 1.0, p.y - 0.3), Vec3::new(p.x + 0.3, y + 1.02, p.y + 0.3)), Paint::Wood);
    }

    /// A hanging lantern: a chain from `top` and a glowing cage at `y`.
    fn lantern(&mut self, p: Vec2, y: f32, top: f32, paint: Paint) {
        self.decor(Aabb::span(Vec3::new(p.x - 0.02, y + 0.3, p.y - 0.02), Vec3::new(p.x + 0.02, top, p.y + 0.02)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(p.x - 0.16, y + 0.24, p.y - 0.16), Vec3::new(p.x + 0.16, y + 0.32, p.y + 0.16)), Paint::Iron);
        self.decor(Aabb::span(Vec3::new(p.x - 0.12, y, p.y - 0.12), Vec3::new(p.x + 0.12, y + 0.24, p.y + 0.12)), paint);
        self.decor(Aabb::span(Vec3::new(p.x - 0.14, y - 0.05, p.y - 0.14), Vec3::new(p.x + 0.14, y, p.y + 0.14)), Paint::Iron);
    }

    /// A cannon on its carriage at `p` (floor `y`), its muzzle pointing along `dir` (an axis).
    fn cannon(&mut self, p: Vec2, dir: Vec2, y: f32) {
        let side = Vec2::new(-dir.y, dir.x);
        let span = |c: Vec2, along: f32, across: f32, y0: f32, y1: f32| {
            let half = (dir * along).abs() + (side * across).abs();
            Aabb::span(Vec3::new(c.x - half.x, y + y0, c.y - half.y), Vec3::new(c.x + half.x, y + y1, c.y + half.y))
        };
        self.solid(span(p, 0.6, 0.4, 0.0, 0.55), Paint::Wood);
        for s in [-0.42, 0.42] {
            self.decor(span(p + side * s - dir * 0.3, 0.22, 0.05, 0.0, 0.32), Paint::Dark);
            self.decor(span(p + side * s + dir * 0.35, 0.22, 0.05, 0.0, 0.32), Paint::Dark);
        }
        self.decor(span(p + dir * 0.35, 1.0, 0.17, 0.55, 0.88), Paint::Iron);
        self.decor(span(p + dir * 1.3, 0.08, 0.22, 0.5, 0.94), Paint::Iron);
        self.decor(span(p - dir * 0.6, 0.12, 0.12, 0.6, 0.82), Paint::Dark);
    }

    /// A headstone at `p`, leaning a little either way.
    fn headstone(&mut self, p: Vec2, rng: &mut Rng) {
        let g = ISLE_GROUND;
        let h = rng.range(0.7, 1.15);
        let lean = rng.range(-0.12, 0.12);
        self.solid(Aabb::span(Vec3::new(p.x - 0.4, g, p.y - 0.1), Vec3::new(p.x + 0.4, g + h, p.y + 0.1)), Paint::Slate);
        self.decor(Aabb::span(Vec3::new(p.x - 0.3 + lean, g + h, p.y - 0.09), Vec3::new(p.x + 0.3 + lean, g + h + 0.18, p.y + 0.09)), Paint::Slate);
        self.decor(Aabb::span(Vec3::new(p.x - 0.18, g + h * 0.55, p.y - 0.11), Vec3::new(p.x + 0.18, g + h * 0.62, p.y + 0.11)), Paint::Dark);
        // A low mound in front.
        self.decor(Aabb::span(Vec3::new(p.x - 0.45, g, p.y - 1.9), Vec3::new(p.x + 0.45, g + 0.14, p.y - 0.15)), Paint::Dark);
    }

    /// A ship's mast on a deck at `y`: a solid foot, a tall spar, yards and torn sails.
    fn mast(&mut self, p: Vec2, y: f32, height: f32, sail: Paint, along_x: bool) {
        self.solid(Aabb::span(Vec3::new(p.x - 0.32, y, p.y - 0.32), Vec3::new(p.x + 0.32, y + height, p.y + 0.32)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(p.x - 0.5, y, p.y - 0.5), Vec3::new(p.x + 0.5, y + 0.4, p.y + 0.5)), Paint::Dark);
        for (k, (h, half)) in [(height * 0.35, 6.0f32), (height * 0.62, 5.0), (height * 0.86, 3.6)].into_iter().enumerate() {
            let e = if along_x { Vec3::new(half, 0.12, 0.12) } else { Vec3::new(0.12, 0.12, half) };
            self.decor(Aabb::new(Vec3::new(p.x, y + h, p.y), e), Paint::Wood);
            // The sail under each yard: ragged, in strips with gaps between.
            let drop = height * if k == 2 { 0.22 } else { 0.25 };
            let strips = 6;
            let w = half / strips as f32;
            for s in 0..strips {
                let t = (s as f32 + 0.5) / strips as f32 * 2.0 - 1.0;
                let len = drop * if (s + k) % 3 == 1 { 0.55 } else { 0.9 };
                let c = t * (half - 0.3);
                let (lo, hi) = if along_x {
                    (Vec3::new(p.x + c - w + 0.08, y + h - len, p.y + 0.18), Vec3::new(p.x + c + w - 0.08, y + h - 0.12, p.y + 0.24))
                } else {
                    (Vec3::new(p.x + 0.18, y + h - len, p.y + c - w + 0.08), Vec3::new(p.x + 0.24, y + h - 0.12, p.y + c + w - 0.08))
                };
                self.decor(Aabb::span(lo, hi), sail);
            }
        }
        // The crow's nest.
        let nest = y + height * 0.74;
        self.decor(Aabb::span(Vec3::new(p.x - 0.8, nest, p.y - 0.8), Vec3::new(p.x + 0.8, nest + 0.1, p.y + 0.8)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(p.x - 0.8, nest + 0.1, p.y - 0.8), Vec3::new(p.x + 0.8, nest + 0.7, p.y + 0.8)), Paint::Dark);
        self.decor(Aabb::new(Vec3::new(p.x, nest + 1.0, p.y), Vec3::splat(0.14)), Paint::Green);
    }

    /// A ship at anchor out in the water (scenery): hull, castles, masts and green lanterns.
    fn ghost_ship(&mut self, c: Vec2, along_x: bool, length: f32, beam: f32, lit: bool) {
        let w = self.water;
        let span = |along: (f32, f32), across: (f32, f32), y0: f32, y1: f32| {
            if along_x {
                Aabb::span(Vec3::new(c.x + along.0, y0, c.y + across.0), Vec3::new(c.x + along.1, y1, c.y + across.1))
            } else {
                Aabb::span(Vec3::new(c.x + across.0, y0, c.y + along.0), Vec3::new(c.x + across.1, y1, c.y + along.1))
            }
        };
        let half = length * 0.5;
        // The hull in tiers, narrowing to the keel, and the bow tapering forward.
        for (k, (inset, y0, y1)) in [(0.38f32, -2.0, 0.2), (0.18, 0.2, 1.6), (0.0, 1.6, 3.4)].into_iter().enumerate() {
            let b = beam * 0.5 * (1.0 - inset);
            self.decor(span((-half * (1.0 - inset * 0.4), half * 0.72), (-b, b), w + y0, w + y1), if k == 2 { Paint::Dark } else { Paint::Wood });
        }
        for (i, f) in [0.72f32, 0.82, 0.9].into_iter().enumerate() {
            let b = beam * 0.5 * (0.7 - i as f32 * 0.2);
            self.decor(span((half * f, half * (f + 0.1)), (-b, b), w + 0.2 + i as f32 * 0.5, w + 3.4), Paint::Wood);
        }
        // A gun deck's row of ports, some lit.
        let mut t = -half * 0.8;
        let mut k = 0;
        while t < half * 0.6 {
            for s in [-1.0f32, 1.0] {
                self.decor(span((t - 0.3, t + 0.3), (s * beam * 0.5 - 0.05, s * beam * 0.5 + 0.05), w + 2.0, w + 2.5), if lit && k % 3 == 0 { Paint::Glow } else { Paint::Dark });
            }
            t += 2.4;
            k += 1;
        }
        // The sterncastle and its windows.
        self.decor(span((-half, -half * 0.6), (-beam * 0.45, beam * 0.45), w + 3.4, w + 6.0), Paint::Wood);
        self.decor(span((-half - 0.05, -half + 0.05), (-beam * 0.3, beam * 0.3), w + 4.2, w + 5.2), if lit { Paint::Green } else { Paint::Dark });
        // Masts, yards and rags.
        for (f, h) in [(-0.3f32, 20.0f32), (0.15, 24.0), (0.55, 17.0)] {
            let p = if along_x { Vec2::new(c.x + half * f, c.y) } else { Vec2::new(c.x, c.y + half * f) };
            self.decor(Aabb::span(Vec3::new(p.x - 0.3, w + 3.4, p.y - 0.3), Vec3::new(p.x + 0.3, w + 3.4 + h, p.y + 0.3)), Paint::Wood);
            for (k, hh) in [h * 0.4, h * 0.7].into_iter().enumerate() {
                let yard = beam * 0.6 - k as f32;
                let y = w + 3.4 + hh;
                self.decor(if along_x { Aabb::new(Vec3::new(p.x, y, p.y), Vec3::new(0.12, 0.12, yard)) } else { Aabb::new(Vec3::new(p.x, y, p.y), Vec3::new(yard, 0.12, 0.12)) }, Paint::Wood);
                for s in 0..4 {
                    let a = -yard + 0.4 + s as f32 * (yard * 2.0 - 0.8) / 3.0;
                    let len = h * if s % 2 == 0 { 0.26 } else { 0.16 };
                    let rag = if along_x {
                        Aabb::span(Vec3::new(p.x + 0.15, y - len, p.y + a - 0.7), Vec3::new(p.x + 0.2, y, p.y + a + 0.7))
                    } else {
                        Aabb::span(Vec3::new(p.x + a - 0.7, y - len, p.y + 0.15), Vec3::new(p.x + a + 0.7, y, p.y + 0.2))
                    };
                    self.decor(rag, Paint::Bone);
                }
            }
            if lit {
                self.decor(Aabb::new(Vec3::new(p.x, w + 3.4 + h + 0.3, p.y), Vec3::splat(0.2)), Paint::Green);
            }
        }
        if lit {
            let at = if along_x { Vec3::new(c.x - half * 0.8, w + 7.0, c.y) } else { Vec3::new(c.x, w + 7.0, c.y - half * 0.8) };
            self.lights.push(MapLight { at, paint: Paint::Green, intensity: 60_000.0, range: 22.0, ..Default::default() });
        }
    }

    /// A stair (treads from `base` up to `top`) inside a cage, with a buyable doorway at its
    /// foot: the flight runs down from the upper floor's `edge` along `dir`, `x0..x1` wide,
    /// against a wall on one side and the cage at `cage`. Upstairs a tall guard runs round the
    /// hole. Returns where the foot's doorway is.
    #[allow(clippy::too_many_arguments)]
    fn caged_stair(&mut self, x0: f32, x1: f32, edge: f32, dir: f32, base: f32, top: f32, cage: f32, paint: Paint) -> f32 {
        self.steps_z(x0, x1, edge, dir, base, top, (Paint::Planks, Paint::Wood), Paint::Dark);
        let steps = ((top - base) / 0.32).round().max(2.0) as usize;
        let foot = edge + dir * (steps - 1) as f32 * 0.45;
        let door = foot + dir * 0.6;
        let (za, zb) = (edge.min(door), edge.max(door));
        let ceiling = top - base - 0.25;
        self.solid(Aabb::span(Vec3::new(cage - T * 0.5, base, za - 0.2), Vec3::new(cage + T * 0.5, base + ceiling, zb + 0.2)), paint);
        self.solid(Aabb::span(Vec3::new(x0, base + DOORWAY, door - 0.2), Vec3::new(x1, base + ceiling, door + 0.2)), paint);
        self.solid(Aabb::span(Vec3::new(cage - 0.05, top, za), Vec3::new(cage + 0.05, top + 1.6, zb)), Paint::Wood);
        let (gx0, gx1) = (x0.min(cage), x1.max(cage));
        self.solid(Aabb::span(Vec3::new(gx0, top, door - 0.05), Vec3::new(gx1, top + 1.6, door + 0.05)), Paint::Wood);
        door
    }

    // ---- The yards ------------------------------------------------------------------------

    fn isle_beach(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // A longboat dragged up the sand, oars across it; driftwood; a fire that won't go out.
        self.solid(Aabb::span(Vec3::new(4.5, g, -51.5), Vec3::new(9.5, g + 0.6, -49.9)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(4.7, g + 0.45, -51.3), Vec3::new(9.3, g + 0.62, -50.1)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(9.5, g + 0.1, -51.0), Vec3::new(10.4, g + 0.7, -50.4)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(6.0, g + 0.62, -52.3), Vec3::new(6.1, g + 0.7, -49.1)), Paint::Wood);
        for (x, z, l) in [(-9.0, -36.0, 3.2), (8.0, -32.0, 2.4), (-6.0, -52.0, 2.0)] {
            self.solid(Aabb::span(Vec3::new(x - l * 0.5, g, z - 0.22), Vec3::new(x + l * 0.5, g + 0.42, z + 0.22)), Paint::Wood);
        }
        // The campfire: a ring of stones, green flames.
        let fire = Vec2::new(-4.0, -46.0);
        for k in 0..8 {
            let p = fire + Vec2::from_angle(k as f32 / 8.0 * TAU) * 0.8;
            self.decor(Aabb::new(Vec3::new(p.x, g + 0.12, p.y), Vec3::new(0.18, 0.12, 0.18)), Paint::Rock);
        }
        self.decor(Aabb::new(Vec3::new(fire.x, g + 0.25, fire.y), Vec3::new(0.35, 0.25, 0.35)), Paint::Green);
        self.decor(Aabb::new(Vec3::new(fire.x, g + 0.6, fire.y), Vec3::new(0.15, 0.2, 0.15)), Paint::Aether);
        self.lights.push(MapLight { at: Vec3::new(fire.x, g + 1.0, fire.y), paint: Paint::Green, intensity: 30_000.0, range: 12.0, ..Default::default() });
        // A message in a bottle, glinting in the sand.
        self.decor(Aabb::span(Vec3::new(10.5, g, -53.3), Vec3::new(10.8, g + 0.12, -52.7)), Paint::Aether);
        self.decor(Aabb::span(Vec3::new(10.58, g + 0.04, -52.75), Vec3::new(10.72, g + 0.1, -52.55)), Paint::Bone);
        // A signpost of planks nailed every which way, a skull on top.
        self.solid(Aabb::span(Vec3::new(-0.15, g, -33.15), Vec3::new(0.15, g + 3.2, -32.85)), Paint::Wood);
        for (k, (dx, h)) in [(1.0f32, 2.8), (-1.0, 2.4), (1.0, 2.0)].into_iter().enumerate() {
            self.decor(Aabb::span(Vec3::new(dx.min(0.0) * 1.2, g + h, -33.05 - k as f32 * 0.02), Vec3::new(dx.max(0.0) * 1.2, g + h + 0.25, -32.95)), if k == 1 { Paint::Bone } else { Paint::Planks });
        }
        self.decor(Aabb::new(Vec3::new(0.0, g + 3.35, -33.0), Vec3::new(0.18, 0.18, 0.18)), Paint::Bone);
        for _ in 0..14 {
            let p = Vec2::new(rng.range(-12.5, 12.5), rng.range(-54.5, -30.0));
            if p.distance(Vec2::new(0.0, -44.0)) < 3.0 {
                continue;
            }
            self.decor(Aabb::new(Vec3::new(p.x, g + 0.03, p.y), Vec3::new(rng.range(0.1, 0.3), 0.03, rng.range(0.1, 0.3))), Paint::Shell);
        }
        self.lamp(Vec2::new(-12.6, -30.0));
        self.lamp(Vec2::new(12.6, -54.4));
        Self::wall_buy(lay, Vec2::new(13.8, -50.0), Vec2::NEG_X, gun::DMR, 500, 0);
        Self::wall_buy(lay, Vec2::new(-6.0, -28.2), Vec2::NEG_Y, gun::MACHINE_PISTOL, 600, 0);
        let m = self.machine(lay, Vec2::new(-13.8, -50.0), Vec2::X, 0, perk_id::PATCH_UP, 2.2);
        lay.perks.push(m);
        lay.bench = Some(self.machine(lay, Vec2::new(-13.8, -34.0), Vec2::X, 0, 0, 1.0));
        lay.mod_bench = Some(self.machine(lay, Vec2::new(13.8, -34.0), Vec2::NEG_X, 0, 0, 1.0));
    }

    fn isle_fishers(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Two crooked shacks with pitched roofs.
        for (x0, x1) in [(-40.0f32, -35.0f32), (-22.0, -17.0)] {
            self.solid(Aabb::span(Vec3::new(x0, g, -36.0), Vec3::new(x1, g + 2.8, -31.0)), Paint::Planks);
            for k in 0..4 {
                let inset = k as f32 * 0.6;
                self.decor(Aabb::span(Vec3::new(x0 - 0.3, g + 2.8 + k as f32 * 0.3, -36.3 + inset), Vec3::new(x1 + 0.3, g + 3.1 + k as f32 * 0.3, -30.7 - inset)), Paint::Dark);
            }
            let mid = (x0 + x1) * 0.5;
            self.decor(Aabb::span(Vec3::new(mid - 0.6, g, -36.05), Vec3::new(mid + 0.6, g + 2.0, -36.0)), Paint::Dark);
            self.decor(Aabb::span(Vec3::new(x0 + 0.6, g + 1.2, -36.05), Vec3::new(x0 + 1.4, g + 1.9, -36.0)), if x0 < -30.0 { Paint::Glow } else { Paint::Screen });
        }
        // A drying rack hung with fish, and nets slung between poles.
        for x in [-34.0, -29.0, -24.0] {
            self.decor(Aabb::span(Vec3::new(x - 0.06, g, -46.06), Vec3::new(x + 0.06, g + 2.4, -45.94)), Paint::Wood);
        }
        self.decor(Aabb::span(Vec3::new(-34.0, g + 2.3, -46.03), Vec3::new(-24.0, g + 2.36, -45.97)), Paint::Wood);
        let mut x = -33.5;
        while x < -24.2 {
            let len = rng.range(0.4, 0.75);
            self.decor(Aabb::span(Vec3::new(x - 0.07, g + 2.3 - len, -46.04), Vec3::new(x + 0.07, g + 2.3, -45.96)), if rng.below(4) == 0 { Paint::Bone } else { Paint::Copper });
            x += 0.5;
        }
        for (a, b) in [(-40.5, -36.0), (-20.0, -15.5)] {
            for z in [-52.0, -49.0] {
                self.decor(Aabb::span(Vec3::new(a - 0.05, g, z - 0.05), Vec3::new(a + 0.05, g + 2.6, z + 0.05)), Paint::Wood);
                self.decor(Aabb::span(Vec3::new(b - 0.05, g, z - 0.05), Vec3::new(b + 0.05, g + 2.6, z + 0.05)), Paint::Wood);
            }
            self.decor(Aabb::span(Vec3::new(a, g + 0.9, -52.0), Vec3::new(b, g + 2.4, -51.96)), Paint::Dark);
        }
        // An upturned boat, and lobster pots.
        self.solid(Aabb::span(Vec3::new(-33.5, g, -48.9), Vec3::new(-29.5, g + 0.8, -47.6)), Paint::Teal);
        self.decor(Aabb::span(Vec3::new(-33.3, g + 0.8, -48.5), Vec3::new(-29.7, g + 0.88, -48.0)), Paint::Dark);
        for (x, z) in [(-25.0, -38.0), (-24.0, -38.9), (-38.0, -46.5)] {
            self.solid(Aabb::span(Vec3::new(x - 0.35, g, z - 0.3), Vec3::new(x + 0.35, g + 0.5, z + 0.3)), Paint::Wood);
            self.decor(Aabb::span(Vec3::new(x - 0.37, g + 0.15, z - 0.32), Vec3::new(x + 0.37, g + 0.2, z + 0.32)), Paint::Dark);
        }
        self.lamp(Vec2::new(-27.0, -30.0));
        self.lantern(Vec2::new(-28.0, -54.5), g + 2.6, g + WALL, Paint::Glow);
        Self::wall_buy(lay, Vec2::new(-41.8, -50.0), Vec2::X, gun::REVOLVER, 900, 1);
        let c = self.machine(lay, Vec2::new(-28.0, -55.8), Vec2::Y, 1, 0, 0.0);
        lay.crates.push(c);
    }

    fn isle_dock(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Bollards with rope, smugglers' cargo, a hoist with a net of crates hanging from it.
        for (x, z) in [(18.0, -53.0), (26.0, -53.0), (38.0, -53.0)] {
            self.solid(Aabb::span(Vec3::new(x - 0.25, g, z - 0.25), Vec3::new(x + 0.25, g + 0.7, z + 0.25)), Paint::Iron);
            self.decor(Aabb::span(Vec3::new(x - 0.32, g + 0.7, z - 0.32), Vec3::new(x + 0.32, g + 0.8, z + 0.32)), Paint::Iron);
            self.decor(Aabb::span(Vec3::new(x - 0.28, g + 0.35, z - 0.28), Vec3::new(x + 0.28, g + 0.5, z + 0.28)), Paint::Bone);
        }
        self.crates(Vec2::new(20.0, -36.0), true);
        self.crates(Vec2::new(21.3, -36.2), false);
        self.crates(Vec2::new(36.0, -48.0), true);
        for (x, z) in [(34.0, -34.0), (34.8, -34.9), (33.2, -35.0)] {
            self.barrel(Vec2::new(x, z), g, Paint::Wood);
        }
        // The hoist.
        self.solid(Aabb::span(Vec3::new(37.4, g, -40.4), Vec3::new(38.2, g + 6.0, -39.6)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(31.0, g + 5.6, -40.2), Vec3::new(38.2, g + 6.0, -39.8)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(31.98, g + 3.6, -40.02), Vec3::new(32.02, g + 5.6, -39.98)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(31.2, g + 2.4, -40.8), Vec3::new(32.8, g + 3.6, -39.2)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(31.1, g + 2.3, -40.9), Vec3::new(32.9, g + 3.7, -39.1)), Paint::Dark);
        // A string of lanterns across the dock.
        let mut x = 16.0f32;
        while x <= 40.0 {
            let sag = 0.4 * (1.0 - ((x - 28.0) / 12.0).powi(2));
            self.decor(Aabb::new(Vec3::new(x, g + 3.6 - sag, -45.0), Vec3::splat(0.09)), if rng.below(5) == 0 { Paint::Green } else { Paint::Glow });
            x += 1.6;
        }
        self.lamp(Vec2::new(15.0, -30.0));
        Self::wall_buy(lay, Vec2::new(14.2, -50.0), Vec2::X, gun::SMG, 1000, 2);
        let m = self.machine(lay, Vec2::new(41.8, -32.0), Vec2::NEG_X, 2, perk_id::HAIR_TRIGGER, 2.2);
        lay.perks.push(m);
    }

    fn isle_cellars(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // Roofed over: a long low store of salt barrels, hooks and hams.
        self.decor(Aabb::span(Vec3::new(-70.2, g + WALL, -56.2), Vec3::new(-41.8, g + WALL + 0.35, -27.8)), Paint::Dark);
        for k in 0..7 {
            let z = -54.0 + k as f32 * 4.0;
            self.decor(Aabb::span(Vec3::new(-69.8, g + WALL - 0.35, z - 0.15), Vec3::new(-42.2, g + WALL, z + 0.15)), Paint::Wood);
        }
        for row in [-36.5, -48.5] {
            let mut x = -66.0f32;
            while x <= -47.0 {
                self.barrel(Vec2::new(x, row), g, if (x as i32).rem_euclid(3) == 0 { Paint::Bone } else { Paint::Wood });
                x += 2.4;
            }
        }
        let mut x = -66.0f32;
        while x <= -47.0 {
            self.decor(Aabb::span(Vec3::new(x - 0.02, g + 2.6, -42.52), Vec3::new(x + 0.02, g + WALL - 0.35, -42.48)), Paint::Dark);
            self.decor(Aabb::span(Vec3::new(x - 0.2, g + 2.0, -42.65), Vec3::new(x + 0.2, g + 2.6, -42.35)), if (x as i32).rem_euclid(2) == 0 { Paint::Coral } else { Paint::Rust });
            x += 3.0;
        }
        // The smugglers' trapdoor, a green glow round its edges.
        self.decor(Aabb::span(Vec3::new(-61.2, g + 0.01, -31.8), Vec3::new(-58.8, g + 0.04, -29.8)), Paint::Green);
        self.decor(Aabb::span(Vec3::new(-61.1, g + 0.02, -31.7), Vec3::new(-58.9, g + 0.06, -29.9)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(-60.2, g + 0.06, -30.9), Vec3::new(-59.8, g + 0.1, -30.6)), Paint::Iron);
        for x in [-62.0, -52.0] {
            self.hanging_light(Vec2::new(x, -42.5), g + WALL, Paint::Glow);
        }
        self.lights.push(MapLight { at: Vec3::new(-56.0, g + 3.0, -42.0), paint: Paint::Glow, intensity: 14_000.0, range: 12.0, ..Default::default() });
        Self::wall_buy(lay, Vec2::new(-42.2, -50.0), Vec2::NEG_X, gun::DOUBLE, 1000, 3);
        let c = self.machine(lay, Vec2::new(-69.8, -32.0), Vec2::X, 3, 0, 0.0);
        lay.crates.push(c);
    }

    fn isle_widow(&mut self, lay: &mut HordeLayout, f2: f32) {
        let g = lay.ground;
        // Her deck: a slab over the hold with the hatch for the companionway cut out of it.
        for (x0, x1, z0, z1) in [(42.0, 70.0, -56.0, -36.0), (42.0, 70.0, -30.0, 0.0), (44.6, 70.0, -36.0, -30.0)] {
            self.solid(Aabb::span(Vec3::new(x0, f2 - 0.25, z0), Vec3::new(x1, f2, z1)), Paint::Planks);
        }
        let door = self.caged_stair(42.2, 44.6, -30.0, -1.0, g, f2, 44.8, Paint::Wood);
        debug_assert!((door + 36.0).abs() < 0.3);
        // The hold: pillars under the deck, beams, hammocks, cannons run out at the gunports.
        for z in [-50.0, -40.0, -20.0, -10.0] {
            self.solid(Aabb::span(Vec3::new(55.8, g, z - 0.2), Vec3::new(56.2, f2 - 0.25, z + 0.2)), Paint::Wood);
        }
        let mut z = -54.0;
        while z < 0.0 {
            self.decor(Aabb::span(Vec3::new(42.2, f2 - 0.55, z - 0.15), Vec3::new(69.8, f2 - 0.25, z + 0.15)), Paint::Wood);
            z += 3.0;
        }
        for z in [-42.0, -30.0, -18.0, -6.0] {
            self.cannon(Vec2::new(68.4, z), Vec2::X, g);
        }
        for (z0, z1) in [(-24.0, -16.0), (-12.0, -4.0)] {
            for x in [50.0, 62.0] {
                self.decor(Aabb::span(Vec3::new(x - 0.6, g + 1.7, z0), Vec3::new(x + 0.6, g + 1.8, z1)), Paint::Bone);
                self.decor(Aabb::span(Vec3::new(x - 0.02, g + 1.8, z0), Vec3::new(x + 0.02, f2 - 0.55, z0 + 0.05)), Paint::Dark);
                self.decor(Aabb::span(Vec3::new(x - 0.02, g + 1.8, z1 - 0.05), Vec3::new(x + 0.02, f2 - 0.55, z1)), Paint::Dark);
            }
        }
        for (x, z) in [(47.0, -54.0), (48.0, -54.6), (46.4, -53.0), (50.0, -2.0), (51.0, -1.3)] {
            self.barrel(Vec2::new(x, z), g, Paint::Wood);
        }
        for z in [-46.0, -26.0, -6.0] {
            self.lantern(Vec2::new(49.0, z), g + 2.4, f2 - 0.55, Paint::Green);
        }
        self.lights.push(MapLight { at: Vec3::new(56.0, g + 2.5, -28.0), paint: Paint::Green, intensity: 18_000.0, range: 16.0, ..Default::default() });
        Self::wall_buy(lay, Vec2::new(62.0, -55.8), Vec2::Y, gun::LIGHT_LMG, 1750, 4);
        let m = self.machine(lay, Vec2::new(60.0, -0.2), Vec2::NEG_Y, 4, perk_id::SCRAP_MAGNET, 2.2);
        lay.perks.push(m);

        // On deck: three masts, the helm on the raised quarterdeck, the bowsprit, cannons.
        let quarter = f2 + 1.3;
        self.solid(Aabb::span(Vec3::new(42.2, f2, -8.0), Vec3::new(58.0, quarter, -0.2)), Paint::Planks);
        self.decor(Aabb::span(Vec3::new(42.2, quarter - 0.1, -8.06), Vec3::new(58.0, quarter, -8.0)), Paint::Dark);
        self.steps_z(52.0, 54.4, -8.0, -1.0, f2, quarter, (Paint::Planks, Paint::Wood), Paint::Dark);
        self.solid(Aabb::span(Vec3::new(42.2, quarter + 0.9, -8.04), Vec3::new(52.0, quarter + 1.0, -7.96)), Paint::Wood);
        self.solid(Aabb::span(Vec3::new(54.4, quarter + 0.9, -8.04), Vec3::new(58.0, quarter + 1.0, -7.96)), Paint::Wood);
        self.solid(Aabb::span(Vec3::new(57.96, quarter + 0.9, -8.0), Vec3::new(58.04, quarter + 1.0, -0.2)), Paint::Wood);
        // The helm: a binnacle and the great wheel.
        self.solid(Aabb::span(Vec3::new(49.6, quarter, -4.4), Vec3::new(50.4, quarter + 1.0, -3.6)), Paint::Wood);
        let hub = Vec3::new(50.0, quarter + 1.5, -4.5);
        for k in 0..8 {
            let d = Vec2::from_angle(k as f32 / 8.0 * TAU) * 0.65;
            self.decor(Aabb::new(hub + Vec3::new(d.x, d.y, 0.0), Vec3::new(0.06, 0.06, 0.04)), Paint::Wood);
            self.decor(Aabb::new(hub + Vec3::new(d.x * 1.2, d.y * 1.2, 0.0), Vec3::new(0.04, 0.04, 0.04)), Paint::Wood);
        }
        self.decor(Aabb::new(hub, Vec3::new(0.12, 0.12, 0.08)), Paint::Gold);
        self.decor(Aabb::span(Vec3::new(43.94, quarter, -2.06), Vec3::new(44.06, quarter + 3.0, -1.94)), Paint::Wood);
        self.lantern(Vec2::new(44.3, -2.0), quarter + 2.0, quarter + 3.0, Paint::Green);
        for (z, h) in [(-44.0, 17.0), (-24.0, 21.0), (-14.0, 15.0)] {
            self.mast(Vec2::new(60.0, z), f2, h, Paint::Bone, true);
        }
        for z in [-50.0, -40.0, -30.0, -20.0] {
            self.cannon(Vec2::new(68.4, z), Vec2::X, f2);
        }
        for z in [-50.0, -20.0] {
            self.cannon(Vec2::new(46.0, z), Vec2::NEG_X, f2);
        }
        // Rigging down to the bulwarks.
        for z in [-44.0, -24.0, -14.0] {
            for x in [42.4, 69.6] {
                for k in 0..10 {
                    let t = k as f32 / 10.0;
                    self.decor(Aabb::new(Vec3::new(60.0 + (x - 60.0) * t, f2 + 12.0 - 10.6 * t, z), Vec3::new(0.04, 0.6, 0.04)), Paint::Dark);
                }
            }
        }
        // Bowsprit and figurehead, out over the beach.
        for k in 0..5 {
            let z = -56.0 - k as f32 * 1.6;
            let y = f2 + 0.6 + k as f32 * 0.5;
            self.decor(Aabb::span(Vec3::new(55.7, y, z - 1.6), Vec3::new(56.3, y + 0.5, z)), Paint::Wood);
        }
        self.decor(Aabb::span(Vec3::new(55.5, g + 1.6, -57.2), Vec3::new(56.5, f2 + 0.2, -56.4)), Paint::Bone);
        self.decor(Aabb::span(Vec3::new(55.6, f2 + 0.2, -57.0), Vec3::new(56.4, f2 + 0.8, -56.3)), Paint::Bone);
        self.decor(Aabb::span(Vec3::new(55.7, f2 + 0.45, -57.25), Vec3::new(55.85, f2 + 0.55, -57.2)), Paint::Green);
        self.decor(Aabb::span(Vec3::new(56.15, f2 + 0.45, -57.25), Vec3::new(56.3, f2 + 0.55, -57.2)), Paint::Green);
        // A band of gilt along both her sides.
        self.decor(Aabb::span(Vec3::new(70.2, f2 - 0.6, -55.8), Vec3::new(70.28, f2 - 0.45, -0.2)), Paint::Gold);
        self.decor(Aabb::span(Vec3::new(41.72, f2 - 0.6, -55.8), Vec3::new(41.8, f2 - 0.45, -0.2)), Paint::Gold);
        self.lights.push(MapLight { at: Vec3::new(56.0, f2 + 4.0, -30.0), paint: Paint::Green, intensity: 40_000.0, range: 24.0, ..Default::default() });
        self.relay(lay, Vec2::new(69.8, -36.0), Vec2::NEG_X, 5, f2);
    }

    fn isle_tavern(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // The Drowned Lantern: roof, beams, a long bar, tables, a hearth of green fire.
        self.decor(Aabb::span(Vec3::new(-14.2, g + WALL, -28.2), Vec3::new(14.2, g + WALL + 0.35, 0.2)), Paint::Dark);
        for k in 0..7 {
            let z = -26.0 + k as f32 * 4.0;
            self.decor(Aabb::span(Vec3::new(-13.8, g + WALL - 0.4, z - 0.18), Vec3::new(13.8, g + WALL, z + 0.18)), Paint::Wood);
        }
        self.solid(Aabb::span(Vec3::new(2.0, g, -7.0), Vec3::new(11.0, g + 1.1, -6.0)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(1.9, g + 1.1, -7.1), Vec3::new(11.1, g + 1.18, -5.9)), Paint::Dark);
        // Shelves of bottles behind the bar.
        for (k, y) in [1.4f32, 2.0, 2.6].into_iter().enumerate() {
            self.decor(Aabb::span(Vec3::new(2.0, g + y, -0.5), Vec3::new(11.0, g + y + 0.06, -0.2)), Paint::Wood);
            let mut x = 2.3 + k as f32 * 0.2;
            let mut i = k;
            while x < 10.8 {
                let paint = [Paint::Green, Paint::Coral, Paint::Glow, Paint::Teal, Paint::Bone][i % 5];
                self.decor(Aabb::span(Vec3::new(x - 0.07, g + y + 0.06, -0.42), Vec3::new(x + 0.07, g + y + 0.4, -0.28)), paint);
                x += 0.45;
                i += 3;
            }
        }
        // The barman, still at his post after all these years.
        self.decor(Aabb::span(Vec3::new(6.2, g, -4.6), Vec3::new(6.8, g + 1.3, -4.2)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(6.25, g + 1.3, -4.55), Vec3::new(6.75, g + 1.6, -4.25)), Paint::Bone);
        self.decor(Aabb::new(Vec3::new(6.5, g + 1.78, -4.4), Vec3::splat(0.16)), Paint::Bone);
        self.decor(Aabb::span(Vec3::new(6.4, g + 1.8, -4.58), Vec3::new(6.46, g + 1.85, -4.55)), Paint::Green);
        self.decor(Aabb::span(Vec3::new(6.54, g + 1.8, -4.58), Vec3::new(6.6, g + 1.85, -4.55)), Paint::Green);
        for (x, z) in [(-8.0f32, -20.0f32), (-3.0, -21.0), (-9.0, -10.0), (6.0, -20.0), (8.0, -13.0)] {
            self.solid(Aabb::span(Vec3::new(x - 0.6, g, z - 0.6), Vec3::new(x + 0.6, g + 0.8, z + 0.6)), Paint::Wood);
            self.decor(Aabb::new(Vec3::new(x + 0.2, g + 0.9, z), Vec3::new(0.08, 0.1, 0.08)), Paint::Glow);
            self.decor(Aabb::new(Vec3::new(x - 0.25, g + 0.86, z + 0.2), Vec3::new(0.1, 0.06, 0.1)), Paint::Copper);
            for d in [Vec2::X, Vec2::NEG_X, Vec2::Y] {
                let s = Vec2::new(x, z) + d * 1.0;
                self.decor(Aabb::span(Vec3::new(s.x - 0.22, g, s.y - 0.22), Vec3::new(s.x + 0.22, g + 0.5, s.y + 0.22)), Paint::Dark);
            }
        }
        // The hearth on the south wall.
        self.solid(Aabb::span(Vec3::new(-10.5, g, -27.8), Vec3::new(-5.5, g + 2.6, -27.2)), Paint::Rock);
        self.decor(Aabb::span(Vec3::new(-9.2, g, -27.25), Vec3::new(-6.8, g + 1.3, -27.15)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(-8.8, g, -27.2), Vec3::new(-7.2, g + 0.7, -27.05)), Paint::Green);
        self.decor(Aabb::span(Vec3::new(-10.7, g + 2.6, -27.9), Vec3::new(-5.3, g + 2.8, -26.9)), Paint::Wood);
        self.decor(Aabb::new(Vec3::new(-8.0, g + 3.3, -27.15), Vec3::new(0.25, 0.25, 0.05)), Paint::Bone);
        // A ship's wheel for a chandelier, guttering candles on its rim.
        let c = Vec3::new(0.0, g + 3.3, -14.0);
        self.decor(Aabb::span(Vec3::new(-0.02, g + 3.3, -14.02), Vec3::new(0.02, g + WALL - 0.4, -13.98)), Paint::Dark);
        for k in 0..10 {
            let d = Vec2::from_angle(k as f32 / 10.0 * TAU) * 1.1;
            self.decor(Aabb::new(c + Vec3::new(d.x, 0.0, d.y), Vec3::new(0.12, 0.05, 0.12)), Paint::Wood);
            if k % 2 == 0 {
                self.decor(Aabb::new(c + Vec3::new(d.x, 0.16, d.y), Vec3::new(0.04, 0.1, 0.04)), Paint::Glow);
            }
        }
        // A sea serpent's skeleton mounted along the west wall.
        for k in 0..14 {
            let z = -25.0 + k as f32 * 1.6;
            if (z + 14.0).abs() < 2.0 {
                continue;
            }
            let y = g + 3.2 + (k as f32 * 0.7).sin() * 0.3;
            self.decor(Aabb::new(Vec3::new(-13.55, y, z), Vec3::new(0.12, 0.12, 0.3)), Paint::Bone);
            self.decor(Aabb::new(Vec3::new(-13.55, y - 0.28, z), Vec3::new(0.05, 0.16, 0.04)), Paint::Bone);
        }
        self.decor(Aabb::span(Vec3::new(-13.8, g + 2.9, -27.4), Vec3::new(-13.2, g + 3.6, -26.0)), Paint::Bone);
        self.lights.push(MapLight { at: Vec3::new(0.0, g + 3.0, -14.0), paint: Paint::Glow, intensity: 26_000.0, range: 16.0, ..Default::default() });
        self.lights.push(MapLight { at: Vec3::new(-8.0, g + 1.0, -26.5), paint: Paint::Green, intensity: 12_000.0, range: 9.0, ..Default::default() });
        Self::wall_buy(lay, Vec2::new(13.8, -24.0), Vec2::NEG_X, gun::BURST, 1100, 6);
        Self::wall_buy(lay, Vec2::new(-13.8, -22.0), Vec2::X, gun::CARBINE, 1200, 6);
        let m = self.machine(lay, Vec2::new(-8.0, -0.2), Vec2::NEG_Y, 6, perk_id::QUICKFIX, 2.2);
        lay.perks.push(m);
    }

    fn isle_gallows(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // The gallows on its scaffold, with steps up the side; two nooses still hanging.
        self.solid(Aabb::span(Vec3::new(-38.0, g, -25.0), Vec3::new(-31.0, g + 1.2, -20.0)), Paint::Wood);
        self.solid(Aabb::span(Vec3::new(-36.0, g, -20.0), Vec3::new(-33.0, g + 0.8, -19.4)), Paint::Wood);
        self.solid(Aabb::span(Vec3::new(-36.0, g, -19.4), Vec3::new(-33.0, g + 0.4, -18.8)), Paint::Wood);
        for x in [-37.6, -31.4] {
            self.solid(Aabb::span(Vec3::new(x - 0.15, g + 1.2, -24.75), Vec3::new(x + 0.15, g + 4.4, -24.45)), Paint::Wood);
        }
        self.decor(Aabb::span(Vec3::new(-37.8, g + 4.2, -24.75), Vec3::new(-31.2, g + 4.5, -24.45)), Paint::Wood);
        for x in [-36.0, -33.0] {
            self.decor(Aabb::span(Vec3::new(x - 0.02, g + 3.0, -24.62), Vec3::new(x + 0.02, g + 4.2, -24.58)), Paint::Bone);
            self.decor(Aabb::span(Vec3::new(x - 0.15, g + 2.7, -24.75), Vec3::new(x + 0.15, g + 3.0, -24.45)), Paint::Bone);
        }
        // A gibbet cage hanging from a post, a skeleton slumped in it.
        self.solid(Aabb::span(Vec3::new(-17.0, g, -26.2), Vec3::new(-16.6, g + 4.0, -25.8)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(-19.2, g + 3.8, -26.1), Vec3::new(-16.6, g + 4.0, -25.9)), Paint::Wood);
        let cage = Vec3::new(-18.8, g + 2.4, -26.0);
        for (dx, dz) in [(-0.35, -0.35), (0.35, -0.35), (-0.35, 0.35), (0.35, 0.35)] {
            self.decor(Aabb::new(cage + Vec3::new(dx, 0.0, dz), Vec3::new(0.03, 0.7, 0.03)), Paint::Iron);
        }
        self.decor(Aabb::new(cage + Vec3::Y * 0.7, Vec3::new(0.4, 0.04, 0.4)), Paint::Iron);
        self.decor(Aabb::new(cage - Vec3::Y * 0.7, Vec3::new(0.4, 0.04, 0.4)), Paint::Iron);
        self.decor(Aabb::new(cage + Vec3::new(0.0, -0.2, 0.0), Vec3::new(0.14, 0.3, 0.1)), Paint::Bone);
        self.decor(Aabb::new(cage + Vec3::new(0.05, 0.25, 0.0), Vec3::splat(0.12)), Paint::Bone);
        self.decor(Aabb::span(Vec3::new(-18.82, g + 3.1, -26.02), Vec3::new(-18.78, g + 3.8, -25.98)), Paint::Dark);
        // The well.
        let well = Vec2::new(-22.0, -21.0);
        for (dx, dz, hx, hz) in [(0.0, -0.9, 1.0, 0.12), (0.0, 0.9, 1.0, 0.12), (-0.9, 0.0, 0.12, 1.0), (0.9, 0.0, 0.12, 1.0)] {
            self.solid(Aabb::new(Vec3::new(well.x + dx, g + 0.45, well.y + dz), Vec3::new(hx, 0.45, hz)), Paint::Rock);
        }
        self.decor(Aabb::span(Vec3::new(well.x - 0.8, g + 0.2, well.y - 0.8), Vec3::new(well.x + 0.8, g + 0.24, well.y + 0.8)), Paint::Green);
        for dx in [-0.95, 0.95] {
            self.decor(Aabb::span(Vec3::new(well.x + dx - 0.06, g + 0.9, well.y - 0.06), Vec3::new(well.x + dx + 0.06, g + 2.6, well.y + 0.06)), Paint::Wood);
        }
        self.decor(Aabb::span(Vec3::new(well.x - 1.0, g + 2.5, well.y - 0.05), Vec3::new(well.x + 1.0, g + 2.6, well.y + 0.05)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(well.x - 0.02, g + 1.4, well.y - 0.02), Vec3::new(well.x + 0.02, g + 2.5, well.y + 0.02)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(well.x - 0.15, g + 1.2, well.y - 0.15), Vec3::new(well.x + 0.15, g + 1.45, well.y + 0.15)), Paint::Wood);
        // Stocks, and the town notice board (a wanted poster with a red cross on it).
        self.solid(Aabb::span(Vec3::new(-40.0, g, -11.0), Vec3::new(-39.6, g + 1.0, -9.0)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(-40.1, g + 0.7, -11.2), Vec3::new(-39.5, g + 1.0, -8.8)), Paint::Wood);
        self.solid(Aabb::span(Vec3::new(-24.0, g, -1.0), Vec3::new(-20.0, g + 2.4, -0.2)), Paint::Wood);
        for (x, p) in [(-23.4, Paint::Bone), (-22.4, Paint::Cream), (-21.0, Paint::Bone)] {
            self.decor(Aabb::span(Vec3::new(x - 0.35, g + 1.2, -1.06), Vec3::new(x + 0.35, g + 2.0, -1.0)), p);
        }
        self.decor(Aabb::span(Vec3::new(-22.2, g + 1.45, -1.08), Vec3::new(-21.7, g + 1.85, -1.06)), Paint::Red);
        self.lamp(Vec2::new(-41.0, -27.0));
        self.lamp(Vec2::new(-15.0, -1.0));
        self.horde_trap(lay, (-34.0, -24.0, -12.0, -5.0), Vec2::new(-34.0, -0.2), Vec2::NEG_Y, 7);
        Self::wall_buy(lay, Vec2::new(-41.8, -24.0), Vec2::X, gun::PDW, 1200, 7);
        let m = self.machine(lay, Vec2::new(-41.8, -5.0), Vec2::X, 7, perk_id::FLEETFOOT, 2.2);
        lay.perks.push(m);
    }

    fn isle_ropewalk(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        self.decor(Aabb::span(Vec3::new(-70.2, g + WALL, -28.2), Vec3::new(-41.8, g + WALL + 0.35, 0.2)), Paint::Dark);
        for k in 0..7 {
            let x = -68.0 + k as f32 * 4.4;
            self.decor(Aabb::span(Vec3::new(x - 0.15, g + WALL - 0.4, -27.8), Vec3::new(x + 0.15, g + WALL, -0.2)), Paint::Wood);
        }
        // The rope stretched the length of the shed on trestles, and coils of it.
        for x in [-66.0, -58.0, -50.0, -45.0] {
            self.decor(Aabb::span(Vec3::new(x - 0.05, g, -10.3), Vec3::new(x + 0.05, g + 1.1, -9.7)), Paint::Wood);
        }
        self.decor(Aabb::span(Vec3::new(-67.0, g + 1.05, -10.04), Vec3::new(-44.0, g + 1.12, -9.96)), Paint::Bone);
        for (x, z) in [(-66.0, -3.0), (-63.0, -2.6), (-48.0, -3.2)] {
            for k in 0..3 {
                let r = 0.6 - k as f32 * 0.15;
                self.decor(Aabb::span(Vec3::new(x - r, g + k as f32 * 0.15, z - r), Vec3::new(x + r, g + 0.15 + k as f32 * 0.15, z + r)), Paint::Bone);
            }
        }
        // Tar: barrels and a vat with a bubbling skin.
        for (x, z) in [(-52.0, -26.0), (-51.2, -25.2), (-46.0, -6.0)] {
            self.barrel(Vec2::new(x, z), g, Paint::Dark);
        }
        self.solid(Aabb::span(Vec3::new(-58.0, g, -6.0), Vec3::new(-55.0, g + 0.9, -3.0)), Paint::Iron);
        self.decor(Aabb::span(Vec3::new(-57.8, g + 0.88, -5.8), Vec3::new(-55.2, g + 0.92, -3.2)), Paint::Dark);
        self.decor(Aabb::new(Vec3::new(-56.7, g + 0.93, -4.6), Vec3::new(0.12, 0.02, 0.12)), Paint::Spark);
        for x in [-62.0, -50.0] {
            self.hanging_light(Vec2::new(x, -16.0), g + WALL, Paint::Glow);
        }
        self.lights.push(MapLight { at: Vec3::new(-56.0, g + 3.0, -16.0), paint: Paint::Glow, intensity: 14_000.0, range: 13.0, ..Default::default() });
        self.horde_trap(lay, (-68.0, -60.0, -24.0, -19.0), Vec2::new(-69.8, -14.0), Vec2::X, 8);
        Self::wall_buy(lay, Vec2::new(-42.2, -24.0), Vec2::NEG_X, gun::LEVER, 900, 8);
    }

    fn isle_yard(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // A ship half built on the slip: keel, stem and stern posts, and her ribs.
        self.solid(Aabb::span(Vec3::new(18.0, g, -20.5), Vec3::new(38.0, g + 0.6, -19.5)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(17.5, g + 0.6, -20.3), Vec3::new(18.3, g + 4.0, -19.7)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(37.7, g + 0.6, -20.3), Vec3::new(38.5, g + 3.4, -19.7)), Paint::Wood);
        let mut x = 20.0f32;
        while x <= 36.0 {
            for s in [-1.0f32, 1.0] {
                for (out, y0, y1) in [(0.6f32, 0.6f32, 1.4f32), (1.3, 1.4, 2.3), (1.7, 2.3, 3.3)] {
                    let z = -20.0 + s * out;
                    self.decor(Aabb::span(Vec3::new(x - 0.1, g + y0, z - 0.12), Vec3::new(x + 0.1, g + y1, z + 0.12)), Paint::Wood);
                }
            }
            x += 2.0;
        }
        for z in [-21.7, -18.3] {
            self.decor(Aabb::span(Vec3::new(20.0, g + 3.2, z - 0.08), Vec3::new(36.0, g + 3.34, z + 0.08)), Paint::Planks);
        }
        // Timber stacks, a saw pit, sawhorses, a winch.
        for (x0, x1, h) in [(16.0, 22.0, 1.0), (30.0, 36.0, 1.4)] {
            self.solid(Aabb::span(Vec3::new(x0, g, -26.5), Vec3::new(x1, g + h, -25.0)), Paint::Planks);
            self.decor(Aabb::span(Vec3::new(x0 - 0.05, g + h * 0.5, -26.55), Vec3::new(x1 + 0.05, g + h * 0.5 + 0.08, -24.95)), Paint::Dark);
        }
        self.flat(24.0, 28.0, -9.0, -7.0, g + 0.008, Paint::Dark);
        self.decor(Aabb::span(Vec3::new(23.8, g, -9.2), Vec3::new(28.2, g + 0.25, -9.0)), Paint::Wood);
        for x in [19.0, 21.0] {
            self.decor(Aabb::span(Vec3::new(x - 0.6, g, -5.2), Vec3::new(x + 0.6, g + 0.8, -4.8)), Paint::Wood);
        }
        self.decor(Aabb::span(Vec3::new(18.0, g + 0.8, -5.1), Vec3::new(22.0, g + 0.95, -4.9)), Paint::Planks);
        self.solid(Aabb::span(Vec3::new(38.0, g, -9.0), Vec3::new(40.0, g + 1.2, -7.0)), Paint::Iron);
        self.decor(Aabb::span(Vec3::new(37.8, g + 1.2, -8.2), Vec3::new(40.2, g + 1.5, -7.8)), Paint::Bone);
        self.lamp(Vec2::new(15.0, -27.0));
        self.lamp(Vec2::new(41.0, -1.0));
        Self::wall_buy(lay, Vec2::new(41.8, -24.0), Vec2::NEG_X, gun::BULLPUP, 1300, 9);
        let c = self.machine(lay, Vec2::new(14.2, -4.0), Vec2::X, 9, 0, 0.0);
        lay.crates.push(c);
    }

    fn isle_chapel(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // Roofless: broken rafters overhead, pews in rows, the drowned saint over the altar.
        for k in 0..5 {
            if k == 2 {
                continue;
            }
            let z = 3.0 + k as f32 * 5.5;
            self.decor(Aabb::span(Vec3::new(-13.8, g + WALL - 0.35, z - 0.18), Vec3::new(if k % 2 == 0 { 13.8 } else { 4.0 }, g + WALL, z + 0.18)), Paint::Wood);
        }
        for z in [6.0f32, 9.0, 12.0, 17.0, 20.0] {
            for (x0, x1) in [(-10.0, -2.0), (2.0, 10.0)] {
                if z == 12.0 && x0 > 0.0 {
                    continue;
                }
                self.solid(Aabb::span(Vec3::new(x0, g, z - 0.3), Vec3::new(x1, g + 0.5, z + 0.3)), Paint::Wood);
                self.decor(Aabb::span(Vec3::new(x0, g + 0.5, z + 0.22), Vec3::new(x1, g + 1.0, z + 0.32)), Paint::Wood);
            }
        }
        // The altar and the saint: a figure in a stone net, eyes lit green.
        self.solid(Aabb::span(Vec3::new(-8.0, g, 24.5), Vec3::new(-4.0, g + 1.1, 25.7)), Paint::Rock);
        self.decor(Aabb::span(Vec3::new(-8.1, g + 1.1, 24.4), Vec3::new(-3.9, g + 1.18, 25.8)), Paint::Bone);
        for (x, h) in [(-7.6, 0.3), (-7.1, 0.2), (-4.5, 0.35), (-4.9, 0.18)] {
            self.decor(Aabb::span(Vec3::new(x - 0.05, g + 1.18, 25.0), Vec3::new(x + 0.05, g + 1.18 + h, 25.1)), Paint::Bone);
            self.decor(Aabb::new(Vec3::new(x, g + 1.24 + h, 25.05), Vec3::splat(0.04)), Paint::Glow);
        }
        self.decor(Aabb::span(Vec3::new(-6.6, g + 1.2, 26.8), Vec3::new(-5.4, g + 4.0, 27.6)), Paint::Rock);
        self.decor(Aabb::new(Vec3::new(-6.0, g + 4.3, 27.2), Vec3::new(0.35, 0.35, 0.35)), Paint::Rock);
        self.decor(Aabb::span(Vec3::new(-6.2, g + 4.35, 26.82), Vec3::new(-6.08, g + 4.45, 26.84)), Paint::Green);
        self.decor(Aabb::span(Vec3::new(-5.92, g + 4.35, 26.82), Vec3::new(-5.8, g + 4.45, 26.84)), Paint::Green);
        for (k, z) in [26.6f32, 27.0, 27.4].into_iter().enumerate() {
            self.decor(Aabb::span(Vec3::new(-7.2 + k as f32 * 0.1, g + 1.4, z), Vec3::new(-4.8 - k as f32 * 0.1, g + 1.45, z + 0.04)), Paint::Dark);
        }
        // Stained glass high in the walls: lit red and violet.
        for (x, p) in [(-10.0, Paint::Violet), (-2.0, Paint::Red), (11.0, Paint::Violet)] {
            self.decor(Aabb::span(Vec3::new(x - 0.6, g + 2.6, 27.76), Vec3::new(x + 0.6, g + 4.2, 27.8)), p);
            self.decor(Aabb::span(Vec3::new(x - 0.7, g + 2.5, 27.74), Vec3::new(x + 0.7, g + 2.6, 27.8)), Paint::Dark);
        }
        // The bell tower in the corner, its bell hanging dead.
        self.solid(Aabb::span(Vec3::new(10.6, g, 0.2), Vec3::new(13.8, g + 9.0, 3.4)), Paint::Slate);
        self.decor(Aabb::span(Vec3::new(10.4, g + 9.0, 0.0), Vec3::new(14.0, g + 9.3, 3.6)), Paint::Dark);
        for (x, z) in [(10.6, 0.2), (13.6, 0.2), (10.6, 3.2), (13.6, 3.2)] {
            self.decor(Aabb::span(Vec3::new(x, g + 9.3, z), Vec3::new(x + 0.2, g + 11.3, z + 0.2)), Paint::Slate);
        }
        self.decor(Aabb::span(Vec3::new(10.2, g + 11.3, -0.2), Vec3::new(14.2, g + 11.6, 3.8)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(11.6, g + 9.6, 1.2), Vec3::new(12.8, g + 10.8, 2.4)), Paint::Copper);
        // Candles everywhere.
        for (x, z) in [(-12.5f32, 8.0f32), (-12.5, 16.0), (12.5, 9.0), (12.5, 20.0), (-1.4, 22.0), (1.4, 22.0)] {
            for (dx, h) in [(0.0, 0.5), (0.18, 0.32), (-0.16, 0.22)] {
                self.decor(Aabb::span(Vec3::new(x + dx - 0.05, g, z - 0.05), Vec3::new(x + dx + 0.05, g + h, z + 0.05)), Paint::Bone);
                self.decor(Aabb::new(Vec3::new(x + dx, g + h + 0.05, z), Vec3::splat(0.035)), Paint::Glow);
            }
        }
        self.lights.push(MapLight { at: Vec3::new(-6.0, g + 2.0, 24.0), paint: Paint::Green, intensity: 16_000.0, range: 12.0, ..Default::default() });
        Self::wall_buy(lay, Vec2::new(-13.8, 4.0), Vec2::X, gun::HAND_CANNON, 1500, 10);
        let m = self.machine(lay, Vec2::new(13.8, 8.0), Vec2::NEG_X, 10, perk_id::IRON_HIDE, 2.2);
        lay.perks.push(m);
    }

    fn isle_graveyard(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Rows of headstones (a path kept clear through the middle and to every gate).
        let mut z = 4.0f32;
        while z <= 24.0 {
            let mut x = -39.0f32;
            while x <= -17.0 {
                let p = Vec2::new(x + rng.range(-0.3, 0.3), z);
                let path = (p.x + 28.0).abs() < 2.6 || (p.y - 14.0).abs() < 2.4;
                let tomb = p.x < -32.5 && p.y > 17.0;
                let busy = p.distance(Vec2::new(-20.0, 22.0)) < 2.5 || (p.x > -18.5 && p.y < 7.0);
                if !path && !tomb && !busy && rng.below(5) != 0 {
                    self.headstone(p, rng);
                }
                x += 3.0;
            }
            z += 4.0;
        }
        // Open graves, shovels left in the spoil.
        for (x, z) in [(-20.0f32, 9.0f32), (-35.0, 5.5)] {
            self.flat(x - 0.5, x + 0.5, z - 1.0, z + 1.0, g + 0.01, Paint::Dark);
            self.decor(Aabb::span(Vec3::new(x + 0.6, g, z - 0.9), Vec3::new(x + 1.4, g + 0.45, z + 0.9)), Paint::Sand);
            self.decor(Aabb::span(Vec3::new(x + 0.95, g + 0.3, z - 0.03), Vec3::new(x + 1.0, g + 1.5, z + 0.03)), Paint::Wood);
        }
        // The mausoleum of the island's first captain: skull and bones over the door.
        self.solid(Aabb::span(Vec3::new(-41.8, g, 18.5), Vec3::new(-35.0, g + 3.2, 27.8)), Paint::Slate);
        self.decor(Aabb::span(Vec3::new(-42.0, g + 3.2, 18.3), Vec3::new(-34.8, g + 3.6, 27.8)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(-34.95, g, 21.6), Vec3::new(-34.9, g + 2.4, 24.6)), Paint::Iron);
        self.decor(Aabb::new(Vec3::new(-34.88, g + 2.85, 23.1), Vec3::new(0.03, 0.22, 0.22)), Paint::Bone);
        self.decor(Aabb::new(Vec3::new(-34.88, g + 2.85, 23.1), Vec3::new(0.02, 0.06, 0.55)), Paint::Bone);
        self.decor(Aabb::span(Vec3::new(-34.86, g, 22.2), Vec3::new(-34.84, g + 0.08, 24.0)), Paint::Green);
        for (x, z) in [(-17.0f32, 2.0f32), (-40.0, 14.0)] {
            self.lantern(Vec2::new(x + 0.3, z), g + 1.8, g + 2.4, Paint::Green);
            self.decor(Aabb::span(Vec3::new(x - 0.05, g, z - 0.05), Vec3::new(x + 0.05, g + 2.5, z + 0.05)), Paint::Dark);
            self.decor(Aabb::span(Vec3::new(x - 0.05, g + 2.4, z - 0.05), Vec3::new(x + 0.35, g + 2.5, z + 0.05)), Paint::Dark);
        }
        // A dead tree, bare branches clawing.
        let t = Vec2::new(-23.0, 25.5);
        self.solid(Aabb::span(Vec3::new(t.x - 0.25, g, t.y - 0.25), Vec3::new(t.x + 0.25, g + 3.4, t.y + 0.25)), Paint::Dark);
        for (dx, dz, y, l) in [(1.0f32, 0.0f32, 2.4f32, 1.6f32), (-1.0, 0.3, 2.9, 1.2), (0.2, -1.0, 3.2, 1.0), (-0.5, -0.8, 2.0, 0.9)] {
            let e = Vec3::new(dx.abs() * l * 0.5 + 0.06, 0.06, dz.abs() * l * 0.5 + 0.06);
            self.decor(Aabb::new(Vec3::new(t.x + dx * l * 0.5, g + y + 0.3, t.y + dz * l * 0.5), e), Paint::Dark);
        }
        self.lights.push(MapLight { at: Vec3::new(-28.0, g + 2.0, 14.0), paint: Paint::Green, intensity: 14_000.0, range: 16.0, ..Default::default() });
        Self::wall_buy(lay, Vec2::new(-14.2, 6.0), Vec2::NEG_X, gun::BREACHER, 1250, 11);
    }

    fn isle_bog(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Pools of black water among the roots, boardwalks over them.
        for (x0, x1, z0, z1) in [(-68.0, -58.0, 4.0, 12.0), (-54.0, -44.0, 16.0, 24.0), (-68.0, -60.0, 46.0, 54.0)] {
            self.flat(x0, x1, z0, z1, g + 0.01, Paint::Teal);
            self.flat(x0 + 0.5, x1 - 0.5, z0 + 0.5, z1 - 0.5, g + 0.02, Paint::Dark);
        }
        for (x0, x1, z0, z1) in [(-64.0, -62.0, 4.0, 12.0), (-54.0, -44.5, 19.0, 21.0)] {
            self.solid(Aabb::span(Vec3::new(x0, g, z0), Vec3::new(x1, g + 0.25, z1)), Paint::Planks);
        }
        // The witch's hut up on stilts, a stair to its porch.
        let hut = g + 2.6;
        self.solid(Aabb::span(Vec3::new(-68.0, hut - 0.3, 34.0), Vec3::new(-60.0, hut, 42.0)), Paint::Planks);
        for (x, z) in [(-67.7, 34.3), (-60.3, 34.3), (-67.7, 41.7), (-60.3, 41.7)] {
            self.solid(Aabb::span(Vec3::new(x - 0.2, g, z - 0.2), Vec3::new(x + 0.2, hut - 0.3, z + 0.2)), Paint::Wood);
        }
        self.steps_z(-64.0, -61.6, 34.0, -1.0, g, hut, (Paint::Planks, Paint::Wood), Paint::Dark);
        self.solid(Aabb::span(Vec3::new(-68.0, hut, 34.0), Vec3::new(-67.7, hut + 2.4, 42.0)), Paint::Wood);
        self.solid(Aabb::span(Vec3::new(-68.0, hut, 41.7), Vec3::new(-60.0, hut + 2.4, 42.0)), Paint::Wood);
        self.solid(Aabb::span(Vec3::new(-60.3, hut, 36.5), Vec3::new(-60.0, hut + 2.4, 42.0)), Paint::Wood);
        for k in 0..4 {
            let inset = k as f32 * 0.7;
            self.decor(Aabb::span(Vec3::new(-68.4 + inset, hut + 2.4 + k as f32 * 0.35, 33.6 + inset * 0.3), Vec3::new(-59.6 - inset, hut + 2.75 + k as f32 * 0.35, 42.4 - inset * 0.3)), Paint::Leaf);
        }
        // Charms hanging from the eaves: bones and green bottles.
        for x in [-67.0f32, -65.5, -63.0, -61.0] {
            self.decor(Aabb::span(Vec3::new(x - 0.02, hut + 1.6, 33.7), Vec3::new(x + 0.02, hut + 2.4, 33.75)), Paint::Dark);
            self.decor(Aabb::new(Vec3::new(x, hut + 1.5, 33.72), Vec3::new(0.08, 0.12, 0.05)), if x < -64.0 { Paint::Bone } else { Paint::Green });
        }
        self.decor(Aabb::span(Vec3::new(-67.4, hut, 37.0), Vec3::new(-66.0, hut + 0.9, 38.5)), Paint::Iron);
        self.decor(Aabb::span(Vec3::new(-67.2, hut + 0.88, 37.2), Vec3::new(-66.2, hut + 0.94, 38.3)), Paint::Green);
        self.lights.push(MapLight { at: Vec3::new(-64.0, hut + 1.5, 39.0), paint: Paint::Green, intensity: 12_000.0, range: 10.0, ..Default::default() });
        // Mangroves, and will-o'-the-wisps drifting over the pools.
        for _ in 0..12 {
            let p = Vec2::new(rng.range(-68.0, -44.0), rng.range(2.0, 54.0));
            let busy = p.distance(Vec2::new(-56.0, 28.0)) < 4.0
                || (p.x < -57.0 && p.y > 28.0 && p.y < 44.0)
                || (p.x > -47.0 && ((p.y - 14.0).abs() < 4.0 || (p.y - 42.0).abs() < 4.0 || (p.y - 30.0).abs() < 3.0))
                || p.x < -66.0
                || p.distance(Vec2::new(-48.0, 50.0)) < 3.0
                || (p.y < 5.0 && (p.x + 56.0).abs() < 4.0);
            if busy || self.occupied(p, 1.2) {
                continue;
            }
            self.props.push(Prop { kind: PropKind::Tree, pos: Vec3::new(p.x, g - 0.3, p.y), yaw: rng.range(0.0, TAU), scale: rng.range(0.9, 1.4) });
        }
        for (x, z, y) in [(-63.0, 8.0, 1.2), (-49.0, 20.0, 1.6), (-64.0, 50.0, 1.0), (-52.0, 44.0, 1.8), (-58.0, 26.0, 2.2)] {
            self.decor(Aabb::new(Vec3::new(x, g + y, z), Vec3::splat(0.12)), Paint::Green);
            self.decor(Aabb::new(Vec3::new(x, g + y, z), Vec3::splat(0.2)), Paint::Aether);
        }
        Self::wall_buy(lay, Vec2::new(-42.2, 30.0), Vec2::NEG_X, gun::AUTO_SHOTGUN, 1750, 12);
        self.relay(lay, Vec2::new(-69.8, 14.0), Vec2::X, 12, g);
        let c = self.machine_on(lay, Vec2::new(-64.0, 41.7), Vec2::NEG_Y, 12, 0, 0.0, hut);
        lay.crates.push(c);
    }

    fn isle_manor(&mut self, lay: &mut HordeLayout, f2: f32, roof_y: f32) {
        let g = lay.ground;
        // The upstairs floor (with the stairwell cut out) and the roof over it.
        for (x0, x1, z0, z1) in [(14.0, 42.0, 10.0, 28.0), (14.0, 39.4, 0.0, 10.0)] {
            self.solid(Aabb::span(Vec3::new(x0, f2 - 0.25, z0), Vec3::new(x1, f2, z1)), Paint::Planks);
        }
        self.solid(Aabb::span(Vec3::new(41.8, f2 - 0.25, 0.0), Vec3::new(42.0, f2, 4.0)), Paint::Planks);
        let door = self.caged_stair(39.4, 41.8, 10.0, -1.0, g, f2, 39.2, Paint::Cream);
        debug_assert!((door - 4.0).abs() < 0.3);
        self.solid(Aabb::span(Vec3::new(13.8, g + roof_y, -0.2), Vec3::new(42.2, g + roof_y + 0.3, 28.2)), Paint::Slate);
        for k in 0..5 {
            let inset = 1.0 + k as f32 * 2.2;
            self.decor(Aabb::span(Vec3::new(13.6 + inset, g + roof_y + 0.3 + k as f32 * 0.7, -0.4 + inset), Vec3::new(42.4 - inset, g + roof_y + 1.0 + k as f32 * 0.7, 28.4 - inset)), Paint::Slate);
        }
        for (x, z) in [(18.0, 6.0), (38.0, 22.0)] {
            self.decor(Aabb::span(Vec3::new(x - 0.6, g + roof_y, z - 0.6), Vec3::new(x + 0.6, g + roof_y + 4.6, z + 0.6)), Paint::Brick);
        }
        // Outside: tall windows on both floors (dark, a few lit) and a cornice.
        for i in 0..6 {
            let x = 17.0 + i as f32 * 4.5;
            if (x - 28.0).abs() < 2.0 {
                continue;
            }
            for (y, lit) in [(g + 1.0, i == 1), (f2 + 1.0, i == 4)] {
                for z in [-0.23, 28.23] {
                    self.decor(Aabb::span(Vec3::new(x - 0.7, y, z - 0.03), Vec3::new(x + 0.7, y + 1.8, z + 0.03)), if lit { Paint::Glow } else { Paint::Screen });
                    self.decor(Aabb::span(Vec3::new(x - 0.8, y - 0.1, z - 0.02), Vec3::new(x + 0.8, y + 1.9, z + 0.02)), Paint::Dark);
                }
            }
        }
        self.decor(Aabb::span(Vec3::new(13.6, f2 - 0.3, -0.45), Vec3::new(42.4, f2, -0.2)), Paint::Bone);
        self.decor(Aabb::span(Vec3::new(13.6, f2 - 0.3, 28.2), Vec3::new(42.4, f2, 28.45)), Paint::Bone);

        // Downstairs: the great hall. A long table laid for a feast long rotted, portraits,
        // a hearth, a suit of armour.
        self.solid(Aabb::span(Vec3::new(20.0, g, 16.5), Vec3::new(32.0, g + 0.8, 19.5)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(20.2, g + 0.8, 17.0), Vec3::new(31.8, g + 0.82, 19.0)), Paint::Cream);
        let mut x = 21.0f32;
        while x < 31.5 {
            for z in [16.0, 20.0] {
                self.decor(Aabb::span(Vec3::new(x - 0.25, g, z - 0.25), Vec3::new(x + 0.25, g + 1.2, z + 0.25)), Paint::Wood);
            }
            self.decor(Aabb::new(Vec3::new(x, g + 0.88, 17.6), Vec3::new(0.15, 0.04, 0.15)), Paint::Gold);
            x += 2.0;
        }
        for x in [24.0, 28.0] {
            self.decor(Aabb::span(Vec3::new(x - 0.05, g + 0.8, 18.0), Vec3::new(x + 0.05, g + 1.3, 18.1)), Paint::Gold);
            self.decor(Aabb::new(Vec3::new(x, g + 1.4, 18.05), Vec3::splat(0.05)), Paint::Glow);
        }
        for (x, paint) in [(20.0, Paint::Navy), (24.0, Paint::Carpet), (33.0, Paint::Teal)] {
            self.decor(Aabb::span(Vec3::new(x - 0.8, g + 1.5, 27.74), Vec3::new(x + 0.8, g + 3.2, 27.8)), Paint::Gold);
            self.decor(Aabb::span(Vec3::new(x - 0.65, g + 1.65, 27.72), Vec3::new(x + 0.65, g + 3.05, 27.74)), paint);
            self.decor(Aabb::new(Vec3::new(x, g + 2.6, 27.71), Vec3::new(0.18, 0.22, 0.01)), Paint::Bone);
        }
        self.solid(Aabb::span(Vec3::new(14.2, g, 5.0), Vec3::new(14.9, g + 2.4, 9.0)), Paint::Rock);
        self.decor(Aabb::span(Vec3::new(14.9, g, 5.8), Vec3::new(14.95, g + 1.2, 8.2)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(14.95, g, 6.2), Vec3::new(15.05, g + 0.6, 7.8)), Paint::Glow);
        self.lights.push(MapLight { at: Vec3::new(16.0, g + 1.0, 7.0), paint: Paint::Glow, intensity: 10_000.0, range: 9.0, ..Default::default() });
        self.solid(Aabb::span(Vec3::new(36.0, g, 26.6), Vec3::new(36.8, g + 1.9, 27.4)), Paint::Iron);
        self.decor(Aabb::new(Vec3::new(36.4, g + 2.1, 27.0), Vec3::new(0.22, 0.22, 0.22)), Paint::Iron);
        self.decor(Aabb::span(Vec3::new(36.3, g + 2.1, 26.76), Vec3::new(36.5, g + 2.15, 26.78)), Paint::Red);
        for x in [22.0, 30.0] {
            self.lantern(Vec2::new(x, 8.0), g + 2.6, f2 - 0.25, Paint::Glow);
        }
        Self::wall_buy(lay, Vec2::new(21.0, 0.2), Vec2::Y, gun::BATTLE_RIFLE, 1500, 13);
        let m = self.machine(lay, Vec2::new(14.2, 22.0), Vec2::X, 13, perk_id::SPARE_SOCKET, 2.2);
        lay.perks.push(m);

        // Upstairs: the governor's study. Bookcases, a desk, a chart table with a glowing map
        // of the island, and a sea chest.
        for (x0, x1, z0, z1) in [(14.2f32, 14.8f32, 2.0f32, 8.0f32), (14.2, 14.8, 18.0, 26.0), (18.0, 26.0, 27.2, 27.8)] {
            self.solid(Aabb::span(Vec3::new(x0, f2, z0), Vec3::new(x1, f2 + 2.8, z1)), Paint::Wood);
            for k in 0..4 {
                let y = f2 + 0.4 + k as f32 * 0.6;
                let (a, b) = if x1 - x0 < 1.0 { (Vec3::new(x1, y, z0 + 0.2), Vec3::new(x1 + 0.04, y + 0.4, z1 - 0.2)) } else { (Vec3::new(x0 + 0.2, y, z0 - 0.04), Vec3::new(x1 - 0.2, y + 0.4, z0)) };
                self.decor(Aabb::span(a, b), [Paint::Carpet, Paint::Navy, Paint::Mustard, Paint::Teal][k]);
            }
        }
        self.solid(Aabb::span(Vec3::new(26.0, f2, 6.0), Vec3::new(30.0, f2 + 0.85, 8.0)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(27.6, f2 + 0.85, 6.4), Vec3::new(28.4, f2 + 0.9, 7.0)), Paint::Bone);
        self.decor(Aabb::span(Vec3::new(29.0, f2 + 0.85, 7.2), Vec3::new(29.1, f2 + 1.25, 7.3)), Paint::Gold);
        self.decor(Aabb::new(Vec3::new(29.05, f2 + 1.3, 7.25), Vec3::splat(0.05)), Paint::Glow);
        self.solid(Aabb::span(Vec3::new(20.0, f2, 18.0), Vec3::new(24.0, f2 + 0.9, 21.0)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(20.2, f2 + 0.9, 18.2), Vec3::new(23.8, f2 + 0.93, 20.8)), Paint::Teal);
        for (x, z, w, d) in [(21.2, 19.0, 0.9, 0.6), (22.6, 19.9, 0.6, 0.5), (22.9, 18.9, 0.3, 0.3)] {
            self.decor(Aabb::span(Vec3::new(x - w * 0.5, f2 + 0.93, z - d * 0.5), Vec3::new(x + w * 0.5, f2 + 0.96, z + d * 0.5)), Paint::Sand);
        }
        self.decor(Aabb::new(Vec3::new(21.4, f2 + 0.98, 19.1), Vec3::new(0.08, 0.02, 0.08)), Paint::Red);
        self.lights.push(MapLight { at: Vec3::new(22.0, f2 + 1.6, 19.5), paint: Paint::Aether, intensity: 6_000.0, range: 6.0, ..Default::default() });
        self.solid(Aabb::span(Vec3::new(30.0, f2, 26.6), Vec3::new(32.2, f2 + 0.8, 27.6)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(29.95, f2 + 0.3, 26.55), Vec3::new(32.25, f2 + 0.4, 27.65)), Paint::Gold);
        self.decor(Aabb::span(Vec3::new(30.9, f2 + 0.5, 26.52), Vec3::new(31.3, f2 + 0.7, 26.56)), Paint::Gold);
        self.decor(Aabb::span(Vec3::new(30.2, f2 + 0.8, 26.8), Vec3::new(32.0, f2 + 0.86, 27.4)), Paint::Glow);
        for x in [20.0, 32.0] {
            self.lantern(Vec2::new(x, 14.0), f2 + 2.6, g + roof_y, Paint::Glow);
        }
        Self::wall_buy_on(lay, Vec2::new(14.2, 13.0), Vec2::X, gun::MARKSMAN, 1500, 14, f2);
        self.relay(lay, Vec2::new(24.0, 0.2), Vec2::Y, 14, f2);
        let c = self.machine_on(lay, Vec2::new(41.8, 22.0), Vec2::NEG_X, 14, 0, 0.0, f2);
        lay.crates.push(c);
    }

    fn isle_fort(&mut self, lay: &mut HordeLayout, f2: f32) {
        let g = lay.ground;
        // Ramparts: earth faced with stone along the south and west walls, a stair down from
        // each, and the bastion in the north-east corner.
        self.solid(Aabb::span(Vec3::new(42.2, g, 0.2), Vec3::new(69.8, f2, 4.0)), Paint::Concrete);
        self.solid(Aabb::span(Vec3::new(42.2, g, 4.0), Vec3::new(46.0, f2, 30.0)), Paint::Concrete);
        self.flat(42.2, 69.8, 0.2, 4.0, f2 + 0.002, Paint::Slate);
        self.flat(42.2, 46.0, 4.0, 30.0, f2 + 0.002, Paint::Slate);
        self.steps_z(58.0, 60.4, 4.0, 1.0, g, f2, (Paint::Slate, Paint::Rock), Paint::Dark);
        self.steps_z(43.0, 45.4, 30.0, 1.0, g, f2, (Paint::Slate, Paint::Rock), Paint::Dark);
        for (x0, x1) in [(46.0, 58.0), (60.4, 69.8)] {
            self.solid(Aabb::span(Vec3::new(x0, f2, 3.9), Vec3::new(x1, f2 + 1.0, 4.1)), Paint::Rock);
        }
        self.solid(Aabb::span(Vec3::new(45.9, f2, 4.1), Vec3::new(46.1, f2 + 1.0, 30.0)), Paint::Rock);
        let bastion = g + 5.0;
        self.solid(Aabb::span(Vec3::new(60.0, g, 46.0), Vec3::new(69.8, bastion, 55.8)), Paint::Concrete);
        self.flat(60.0, 69.8, 46.0, 55.8, bastion + 0.002, Paint::Slate);
        self.steps_z(61.0, 63.4, 46.0, -1.0, g, bastion, (Paint::Slate, Paint::Rock), Paint::Dark);
        self.solid(Aabb::span(Vec3::new(59.9, bastion, 46.0), Vec3::new(60.1, bastion + 1.0, 55.8)), Paint::Rock);
        self.solid(Aabb::span(Vec3::new(63.4, bastion, 45.9), Vec3::new(69.8, bastion + 1.0, 46.1)), Paint::Rock);
        // Crenellations along the top of the curtain walls.
        let mut z = 1.0;
        while z < 56.0 {
            self.decor(Aabb::span(Vec3::new(69.7, g + 7.0, z - 0.6), Vec3::new(70.3, g + 7.7, z + 0.6)), Paint::Concrete);
            z += 2.6;
        }
        let mut x = 43.0;
        while x < 70.0 {
            self.decor(Aabb::span(Vec3::new(x - 0.6, g + 7.0, 55.7), Vec3::new(x + 0.6, g + 7.7, 56.3)), Paint::Concrete);
            x += 2.6;
        }
        // Cannons on the ramparts and the bastion, run out over the walls.
        for x in [50.0, 55.0] {
            self.cannon(Vec2::new(x, 1.4), Vec2::NEG_Y, f2);
        }
        for z in [8.0, 22.0] {
            self.cannon(Vec2::new(43.4, z), Vec2::NEG_X, f2);
        }
        self.cannon(Vec2::new(68.4, 50.0), Vec2::X, bastion);
        // Shot stacked in pyramids, the powder magazine, the flag.
        for (cx, cz) in [(52.0, 30.0), (64.0, 12.0)] {
            for k in 0..3 {
                let r = 0.8 - k as f32 * 0.27;
                self.decor(Aabb::span(Vec3::new(cx - r, g + k as f32 * 0.27, cz - r), Vec3::new(cx + r, g + (k + 1) as f32 * 0.27, cz + r)), Paint::Iron);
            }
        }
        self.solid(Aabb::span(Vec3::new(52.0, g, 16.0), Vec3::new(58.0, g + 3.0, 24.0)), Paint::Rock);
        self.decor(Aabb::span(Vec3::new(51.8, g + 3.0, 15.8), Vec3::new(58.2, g + 3.4, 24.2)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(53.8, g, 15.95), Vec3::new(56.2, g + 2.2, 16.0)), Paint::Iron);
        self.decor(Aabb::new(Vec3::new(55.0, g + 2.6, 15.94), Vec3::new(0.25, 0.25, 0.02)), Paint::Bone);
        self.decor(Aabb::new(Vec3::new(55.0, g + 2.6, 15.93), Vec3::new(0.5, 0.06, 0.01)), Paint::Bone);
        self.decor(Aabb::span(Vec3::new(67.85, bastion, 47.85), Vec3::new(68.15, bastion + 9.0, 48.15)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(68.15, bastion + 6.6, 47.98), Vec3::new(71.4, bastion + 8.8, 48.02)), Paint::Dark);
        self.decor(Aabb::new(Vec3::new(69.6, bastion + 7.8, 47.96), Vec3::new(0.35, 0.35, 0.02)), Paint::Bone);
        self.decor(Aabb::new(Vec3::new(69.6, bastion + 7.2, 47.96), Vec3::new(0.6, 0.07, 0.01)), Paint::Bone);
        for (x, z) in [(48.0, 44.0), (64.0, 30.0)] {
            self.decor(Aabb::span(Vec3::new(x - 0.08, g, z - 0.08), Vec3::new(x + 0.08, g + 2.6, z + 0.08)), Paint::Dark);
            self.decor(Aabb::new(Vec3::new(x, g + 2.75, z), Vec3::new(0.25, 0.2, 0.25)), Paint::Spark);
        }
        self.lights.push(MapLight { at: Vec3::new(56.0, g + 3.0, 36.0), paint: Paint::Glow, intensity: 30_000.0, range: 20.0, ..Default::default() });
        self.lights.push(MapLight { at: Vec3::new(65.0, bastion + 2.0, 51.0), paint: Paint::Red, intensity: 18_000.0, range: 12.0, ..Default::default() });
        Self::wall_buy(lay, Vec2::new(52.0, 4.0), Vec2::Y, gun::ROTARY, 2500, 15);
        self.relay(lay, Vec2::new(69.8, 16.0), Vec2::NEG_X, 15, g);
        lay.forge = Some(self.machine_on(lay, Vec2::new(65.0, 55.8), Vec2::NEG_Y, 15, 0, 1.2, bastion));
    }

    fn isle_lighthouse(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // The tower: whitewashed stone banded red, the lamp room on top throwing its beam out to
        // sea, the keeper's platform part way up with the generator that feeds the lamp.
        let (x0, x1, z0, z1) = (3.0, 10.0, 46.0, 53.0);
        let top = g + 18.0;
        self.solid(Aabb::span(Vec3::new(x0, g, z0), Vec3::new(x1, top, z1)), Paint::Cream);
        let mut y = g + 4.0;
        while y < top - 1.0 {
            self.ring(x0, x1, z0, z1, y, y + 1.2, 0.03, Paint::Red, [false; 4]);
            y += 3.6;
        }
        self.decor(Aabb::span(Vec3::new(x0 - 0.8, top, z0 - 0.8), Vec3::new(x1 + 0.8, top + 0.3, z1 + 0.8)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(x0 + 0.8, top + 0.3, z0 + 0.8), Vec3::new(x1 - 0.8, top + 2.8, z1 - 0.8)), Paint::Aether);
        self.decor(Aabb::span(Vec3::new(x0 + 0.5, top + 2.8, z0 + 0.5), Vec3::new(x1 - 0.5, top + 3.4, z1 - 0.5)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(x0 + 2.5, top + 3.4, z0 + 2.5), Vec3::new(x1 - 2.5, top + 4.4, z1 - 2.5)), Paint::Dark);
        let c = Vec3::new((x0 + x1) * 0.5, top + 1.5, (z0 + z1) * 0.5);
        // The beam itself is the client's: it sweeps round (see `zombies_flourish`).
        lay.beacon = Some(c);
        self.lights.push(MapLight { at: c, paint: Paint::Glow, intensity: 200_000.0, range: 40.0, ..Default::default() });
        // The keeper's platform and its stair.
        let deck = g + 3.5;
        self.solid(Aabb::span(Vec3::new(2.0, deck - 0.3, 42.0), Vec3::new(12.0, deck, 46.0)), Paint::Planks);
        for (x, z) in [(2.3, 42.3), (11.7, 42.3)] {
            self.solid(Aabb::span(Vec3::new(x - 0.2, g, z - 0.2), Vec3::new(x + 0.2, deck - 0.3, z + 0.2)), Paint::Wood);
        }
        self.steps_z(2.0, 4.4, 42.0, -1.0, g, deck, (Paint::Planks, Paint::Wood), Paint::Dark);
        self.solid(Aabb::span(Vec3::new(4.4, deck + 0.9, 41.96), Vec3::new(12.0, deck + 1.0, 42.04)), Paint::Wood);
        self.solid(Aabb::span(Vec3::new(11.96, deck + 0.9, 42.0), Vec3::new(12.04, deck + 1.0, 46.0)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(4.0, deck, 45.96), Vec3::new(5.4, deck + 2.2, 46.0)), Paint::Dark);
        // Old keeper's things: a rocking chair, a stack of logbooks, a telescope on a stand.
        self.decor(Aabb::span(Vec3::new(-6.0, g, 52.0), Vec3::new(-5.0, g + 1.0, 53.0)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(-6.1, g, 51.9), Vec3::new(-4.9, g + 0.05, 53.1)), Paint::Dark);
        for k in 0..4 {
            self.decor(Aabb::span(Vec3::new(-3.0, g + k as f32 * 0.1, 53.0), Vec3::new(-2.4, g + (k + 1) as f32 * 0.1 - 0.01, 53.8)), [Paint::Navy, Paint::Carpet, Paint::Mustard, Paint::Cream][k]);
        }
        self.decor(Aabb::span(Vec3::new(-8.02, g, 52.98), Vec3::new(-7.98, g + 1.4, 53.02)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(-8.1, g + 1.4, 52.6), Vec3::new(-7.9, g + 1.6, 53.8)), Paint::Copper);
        for x in [-12.0, 0.0] {
            self.lamp(Vec2::new(x, 30.0));
        }
        Self::wall_buy(lay, Vec2::new(-13.8, 50.0), Vec2::X, gun::SCOUT, 1000, 16);
        lay.power = Some(self.machine_on(lay, Vec2::new(8.5, 46.0), Vec2::NEG_Y, 16, 0, 1.4, deck));
        let c = self.machine(lay, Vec2::new(-13.8, 34.0), Vec2::X, 16, 0, 0.0);
        lay.crates.push(c);
    }

    fn isle_cavern(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Under the rock: a low ceiling hung with stalactites, a glowing pool, a pirate hoard
        // heaped round the altar of bones.
        let roof = g + WALL + 1.0;
        self.decor(Aabb::span(Vec3::new(-42.2, roof, 27.8), Vec3::new(-13.8, roof + 0.6, 56.2)), Paint::Rock);
        for _ in 0..10 {
            let p = Vec2::new(rng.range(-41.0, -15.0), rng.range(29.0, 55.0));
            let s = rng.range(1.5, 4.0);
            let h = rng.range(0.8, 2.4);
            self.decor(Aabb::span(Vec3::new(p.x - s, roof + 0.6, p.y - s), Vec3::new(p.x + s, roof + 0.6 + h, p.y + s)), Paint::Rock);
        }
        for _ in 0..28 {
            let p = Vec2::new(rng.range(-41.0, -15.0), rng.range(29.0, 55.0));
            let len = rng.range(0.4, 1.6);
            let w = rng.range(0.1, 0.25);
            self.decor(Aabb::span(Vec3::new(p.x - w, roof - len, p.y - w), Vec3::new(p.x + w, roof, p.y + w)), Paint::Rock);
        }
        self.flat(-38.0, -30.0, 34.0, 40.0, g + 0.01, Paint::Teal);
        self.flat(-37.5, -30.5, 34.5, 39.5, g + 0.02, Paint::Aether);
        self.lights.push(MapLight { at: Vec3::new(-34.0, g + 1.0, 37.0), paint: Paint::Aether, intensity: 16_000.0, range: 12.0, ..Default::default() });
        // The hoard, and the skeleton crew guarding it.
        for (x, z, w, h) in [(-34.0f32, 54.0f32, 2.4f32, 0.5f32), (-22.0, 54.0, 2.0, 0.6), (-32.5, 52.5, 1.0, 0.3)] {
            self.decor(Aabb::span(Vec3::new(x - w * 0.5, g, z - w * 0.4), Vec3::new(x + w * 0.5, g + h, z + w * 0.4)), Paint::Gold);
        }
        for (x, z) in [(-22.0f32, 50.5f32), (-34.0, 50.0)] {
            self.solid(Aabb::span(Vec3::new(x - 0.55, g, z - 0.35), Vec3::new(x + 0.55, g + 0.6, z + 0.35)), Paint::Wood);
            self.decor(Aabb::span(Vec3::new(x - 0.57, g + 0.25, z - 0.37), Vec3::new(x + 0.57, g + 0.32, z + 0.37)), Paint::Gold);
            self.decor(Aabb::span(Vec3::new(x - 0.5, g + 0.6, z - 0.3), Vec3::new(x + 0.5, g + 0.64, z + 0.3)), Paint::Glow);
        }
        for (x, z) in [(-19.0f32, 46.0f32), (-38.5, 44.0), (-17.0, 33.0)] {
            self.decor(Aabb::span(Vec3::new(x - 0.18, g, z - 0.1), Vec3::new(x + 0.18, g + 0.5, z + 0.1)), Paint::Bone);
            self.decor(Aabb::new(Vec3::new(x, g + 0.65, z), Vec3::splat(0.13)), Paint::Bone);
            self.decor(Aabb::span(Vec3::new(x - 0.3, g, z - 0.05), Vec3::new(x + 0.3, g + 0.06, z + 0.05)), Paint::Bone);
            self.decor(Aabb::new(Vec3::new(x, g + 0.82, z), Vec3::new(0.22, 0.04, 0.22)), Paint::Dark);
        }
        // The great skull carved over the altar: its eyes burn.
        self.decor(Aabb::span(Vec3::new(-31.0, g + 2.6, 55.6), Vec3::new(-25.0, g + 5.4, 55.8)), Paint::Bone);
        for x in [-29.4, -26.6] {
            self.decor(Aabb::span(Vec3::new(x - 0.6, g + 4.0, 55.55), Vec3::new(x + 0.6, g + 4.8, 55.6)), Paint::Dark);
            self.decor(Aabb::span(Vec3::new(x - 0.25, g + 4.2, 55.52), Vec3::new(x + 0.25, g + 4.6, 55.55)), Paint::Green);
        }
        self.decor(Aabb::span(Vec3::new(-28.3, g + 3.4, 55.55), Vec3::new(-27.7, g + 3.9, 55.6)), Paint::Dark);
        for k in 0..6 {
            let x = -29.5 + k as f32 * 0.6;
            self.decor(Aabb::span(Vec3::new(x - 0.2, g + 2.7, 55.55), Vec3::new(x + 0.2, g + 3.1, 55.6)), Paint::Bone);
        }
        self.lights.push(MapLight { at: Vec3::new(-28.0, g + 4.4, 54.0), paint: Paint::Green, intensity: 22_000.0, range: 12.0, ..Default::default() });
        for (x, z) in [(-41.6, 36.0), (-14.4, 50.0), (-24.0, 28.4)] {
            self.decor(Aabb::new(Vec3::new(x, g + 2.4, z), Vec3::new(0.1, 0.3, 0.1)), Paint::Wood);
            self.decor(Aabb::new(Vec3::new(x, g + 2.8, z), Vec3::new(0.14, 0.16, 0.14)), Paint::Spark);
        }
        Self::wall_buy(lay, Vec2::new(-14.2, 34.0), Vec2::NEG_X, gun::STINGER, 2000, 17);
        self.relay(lay, Vec2::new(-41.8, 50.0), Vec2::X, 17, g);
    }

    fn isle_cove(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // A lagoon in the rocks with a wreck's ribs standing out of it, the wreckers' false
        // light on its pole, and their nets.
        self.flat(22.0, 38.0, 40.0, 52.0, g + 0.01, Paint::Teal);
        self.flat(22.6, 37.4, 40.6, 51.4, g + 0.02, Paint::Dark);
        for (x0, x1, z0, z1) in [(21.0, 23.0, 39.0, 40.0), (36.0, 39.0, 51.5, 53.0), (21.5, 22.5, 50.0, 53.0)] {
            self.solid(Aabb::span(Vec3::new(x0, g, z0), Vec3::new(x1, g + 0.7, z1)), Paint::Rock);
        }
        let mut x = 25.0f32;
        while x <= 35.0 {
            for (s, h) in [(-1.0f32, 2.6f32), (1.0, 2.0)] {
                let z = 46.0 + s * 2.6;
                let top = h - (x - 30.0).abs() * 0.1;
                self.decor(Aabb::span(Vec3::new(x - 0.12, g, z - 0.12), Vec3::new(x + 0.12, g + top, z + 0.12)), Paint::Wood);
                let (za, zb) = if s < 0.0 { (z, z + 0.6) } else { (z - 0.6, z) };
                self.decor(Aabb::span(Vec3::new(x - 0.12, g + top - 0.2, za), Vec3::new(x + 0.12, g + top, zb)), Paint::Wood);
            }
            x += 2.0;
        }
        self.decor(Aabb::span(Vec3::new(24.0, g, 45.8), Vec3::new(36.0, g + 0.4, 46.2)), Paint::Wood);
        self.solid(Aabb::span(Vec3::new(17.8, g, 50.8), Vec3::new(18.2, g + 7.0, 51.2)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(17.4, g + 7.0, 50.6), Vec3::new(18.6, g + 7.2, 51.4)), Paint::Iron);
        self.decor(Aabb::span(Vec3::new(17.6, g + 7.2, 50.8), Vec3::new(18.4, g + 7.9, 51.2)), Paint::Glow);
        self.lights.push(MapLight { at: Vec3::new(18.0, g + 7.5, 51.0), paint: Paint::Glow, intensity: 40_000.0, range: 18.0, ..Default::default() });
        for z in [36.0, 39.0] {
            self.decor(Aabb::span(Vec3::new(39.95, g, z - 0.05), Vec3::new(40.05, g + 2.6, z + 0.05)), Paint::Wood);
        }
        self.decor(Aabb::span(Vec3::new(39.98, g + 0.9, 36.0), Vec3::new(40.02, g + 2.4, 39.0)), Paint::Dark);
        // A drowned man's boots sticking up out of the lagoon.
        for x in [31.6, 32.0] {
            self.decor(Aabb::span(Vec3::new(x - 0.12, g, 42.0), Vec3::new(x + 0.12, g + 0.5, 42.3)), Paint::Dark);
        }
        self.horde_trap(lay, (17.0, 25.0, 31.0, 36.0), Vec2::new(14.2, 34.0), Vec2::X, 18);
        Self::wall_buy(lay, Vec2::new(41.8, 50.0), Vec2::NEG_X, gun::ANTI_MATERIEL, 2250, 18);
        let c = self.machine(lay, Vec2::new(41.8, 30.0), Vec2::NEG_X, 18, 0, 0.0);
        lay.crates.push(c);
    }

    /// Past the walls: the beaches and the sea, rocks and wrecks on the shoals, and ships at
    /// anchor in the fog.
    fn isle_shores(&mut self, rng: &mut Rng) {
        let inside = |p: Vec2| p.x.abs() < 92.0 && p.y.abs() < 78.0;
        for _ in 0..80 {
            let p = Vec2::new(rng.range(-118.0, 118.0), rng.range(-118.0, 118.0));
            if inside(p) {
                continue;
            }
            let h = self.height(p.x, p.y);
            let kind = if h > self.water + 0.3 && rng.below(3) == 0 { PropKind::Palm } else { PropKind::Rock };
            let scale = if kind == PropKind::Rock { rng.range(1.2, 4.0) } else { rng.range(0.9, 1.3) };
            self.props.push(Prop { kind, pos: Vec3::new(p.x, h - 0.3, p.y), yaw: rng.range(0.0, TAU), scale });
        }
        // Sea stacks.
        for (x, z, r, h) in [(-104.0f32, -70.0f32, 4.0f32, 14.0f32), (108.0, 64.0, 5.0, 18.0), (-96.0, 92.0, 3.0, 11.0), (92.0, -96.0, 3.5, 9.0)] {
            let base = self.water - 2.0;
            for k in 0..4 {
                let rr = r * (1.0 - k as f32 * 0.18);
                self.decor(Aabb::span(Vec3::new(x - rr, base + k as f32 * h / 4.0, z - rr * 0.8), Vec3::new(x + rr, base + (k + 1) as f32 * h / 4.0, z + rr * 0.8)), Paint::Rock);
            }
        }
        // The fleet: ships at anchor, a couple showing ghost lights.
        self.ghost_ship(Vec2::new(-20.0, -100.0), true, 38.0, 10.0, true);
        self.ghost_ship(Vec2::new(104.0, -20.0), false, 34.0, 9.0, false);
        self.ghost_ship(Vec2::new(-104.0, 24.0), false, 40.0, 11.0, true);
        self.ghost_ship(Vec2::new(40.0, 100.0), true, 30.0, 8.0, false);
        // A wreck broken on the rocks off the south-west point, her stern in the air.
        let w = self.water;
        for k in 0..6 {
            let z = -96.0 + k as f32 * 2.0;
            let x = -96.0 + k as f32 * 1.0;
            self.decor(Aabb::span(Vec3::new(x - 0.2, w - 1.0, z - 0.2), Vec3::new(x + 0.2, w + 3.0 - k as f32 * 0.3, z + 0.2)), Paint::Wood);
            self.decor(Aabb::span(Vec3::new(x + 3.8, w - 1.0, z - 0.2), Vec3::new(x + 4.2, w + 3.2 - k as f32 * 0.3, z + 0.2)), Paint::Wood);
        }
        self.decor(Aabb::span(Vec3::new(-98.0, w - 1.0, -86.0), Vec3::new(-90.0, w + 4.5, -82.0)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(-95.0, w + 4.5, -85.0), Vec3::new(-94.6, w + 14.0, -84.6)), Paint::Wood);
        // Lanterns on posts along the beach, as if someone still meant to guide ships in.
        for (x, z) in [(-82.0f32, -68.0f32), (-30.0, -70.0), (26.0, -70.0), (84.0, -44.0), (84.0, 28.0), (-84.0, 30.0), (4.0, 70.0)] {
            let y = self.height(x, z);
            self.decor(Aabb::span(Vec3::new(x - 0.07, y, z - 0.07), Vec3::new(x + 0.07, y + 2.8, z + 0.07)), Paint::Wood);
            self.decor(Aabb::new(Vec3::new(x, y + 2.95, z), Vec3::new(0.18, 0.2, 0.18)), Paint::Green);
        }
    }
}
