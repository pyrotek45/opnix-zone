//! Nobody is simply there from one moment to the next.

use coldstart::{
    data::foes::Kind,
    sim::{
        Game, Input,
        arrive::Comes,
        body::Life,
        game::{GREY_SECONDS, WorldSave},
        world::chunk_of,
    },
};
use glam::Vec3;
use std::collections::HashSet;

const STEP: f32 = 1.0 / 60.0;

fn out_there(seed: u64, clock: f64, at: Vec3) -> Game {
    let mut g = Game::open(WorldSave { seed, clock, chapter: 99, ..WorldSave::default() }, Life::new("ONE"));
    g.need_land(at);
    g.hero.at = Vec3::new(at.x, g.places.ground(at.x, at.z) + 0.1, at.z);
    g
}

/// Walks for a while, turning, and says who came into plain view out of nothing.
fn who_pops_in(mut g: Game, seconds: f32) -> (usize, Vec<String>) {
    let (mut known, mut events): (HashSet<u32>, HashSet<u32>) = (HashSet::new(), HashSet::new());
    let (mut bad, mut came) = (Vec::new(), 0);
    for n in 0..(seconds / STEP) as u32 {
        let t = n as f32 * STEP;
        g.hero.life.health = 100.0;
        // Whoever draws the world has made it as far as one sees.
        if n % 20 == 0 { let c = chunk_of(g.hero.at); for x in -3..=3 { for z in -3..=3 { g.places.chunk(c + glam::IVec2::new(x, z)); } } }
        // Where they look as things stand before the step: that is what somebody would have seen.
        g.step(&Input { go: glam::Vec2::Y, yaw: (t * 0.31).sin() * 1.4, ..Input::default() });
        for f in &g.foes {
            if !known.insert(f.id) { continue }
            came += 1;
            if f.comes == Comes::Before && g.witnessed(f.at) && f.at.distance(g.hero.at) < g.sight() - 3.0 { bad.push(format!("{:?} at {:.0} m after {t:.1} s", f.kind, f.at.distance(g.hero.at))) }
        }
        for e in &g.events { if events.insert(e.id) && g.witnessed(e.at) && e.at.distance(g.hero.at) < g.sight() - 3.0 { bad.push(format!("{} after {t:.1} s", e.facts().name)) } }
        for c in &g.cars { if known.insert(c.id) && n > 30 && !c.used && g.witnessed(c.at) && c.at.distance(g.hero.at) < g.sight() - 3.0 { bad.push(format!("a car at {:.0} m after {t:.1} s", c.at.distance(g.hero.at))) } }
    }
    (came, bad)
}

#[test]
fn nobody_pops_in_by_night() {
    let mut all = 0;
    for seed in [3, 8] {
        let (came, bad) = who_pops_in(out_there(seed, GREY_SECONDS + 40.0, Vec3::new(260.0, 0.0, -130.0)), 60.0);
        assert!(bad.is_empty(), "{bad:?}");
        all += came;
    }
    assert!(all > 8, "only {all} came");
}

#[test]
fn nobody_pops_in_by_day() {
    let mut all = 0;
    for seed in [3, 8] {
        let (came, bad) = who_pops_in(out_there(seed, 200.0, Vec3::new(260.0, 0.0, -130.0)), 60.0);
        assert!(bad.is_empty(), "{bad:?}");
        all += came;
    }
    assert!(all > 3, "only {all} came");
}

#[test]
fn whoever_climbs_out_does_no_harm_until_it_stands() {
    let mut g = out_there(5, 200.0, Vec3::new(260.0, 0.0, -130.0));
    let at = g.hero.at + Vec3::Z * -1.2;
    let id = g.comes_by(Comes::Ground, Kind::Husk, 3, at).id;
    let f = g.foes.iter().find(|f| f.id == id).unwrap();
    assert!(f.climbs() && f.lift() < -1.5, "it begins under the ground: {}", f.lift());
    let before = g.hero.life.health;
    let mut last = f.lift();
    while g.foes.iter().find(|f| f.id == id).is_some_and(|f| f.climbs()) {
        g.step(&Input::default());
        let Some(f) = g.foes.iter().find(|f| f.id == id) else { panic!("gone") };
        assert!(f.lift() >= last - 1e-4 && f.lift() - last < 0.12, "smoothly, and only up: {last} to {}", f.lift());
        last = f.lift();
    }
    assert!(last.abs() < 0.1 && g.hero.life.health >= before - 0.5);
}

#[test]
fn everyone_can_come_in_every_way() {
    let mut g = out_there(5, 200.0, Vec3::new(260.0, 0.0, -130.0));
    for k in Kind::ALL {
        for how in [Comes::Ground, Comes::Above, Comes::Out] {
            let at = g.hero.at + Vec3::Z * -20.0;
            let f = g.comes_by(how, k, 3, at);
            assert!(f.coming() == Some(0.0) && f.grown() > 0.0);
            f.age = 5.0;
            assert!(f.coming().is_none() && f.lift() == 0.0 && f.grown() == 1.0);
            g.foes.clear();
        }
    }
}
