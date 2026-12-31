//! Weighs the engine: how long one step of 1/60 second takes with a lot in play.
//!
//! `cargo run --release -p gos_core --example weigh_step`. There are 16.7 ms for a whole picture.

use gos_core::{kinds::Kind, project::Project, scene::{Node, Scene}, script::Engine, stage::{Hands, Person}};
use std::{sync::Arc, time::Instant};
use glam::Vec3;

/// So many steps, or as many as the second word on the line says.
fn steps() -> usize {
    std::env::args().nth(2).and_then(|n| n.parse().ok()).unwrap_or(300)
}

/// A project with a floor and whatever else is put on it.
fn project(fill: impl FnOnce(&mut Project, &mut Scene)) -> Project {
    let mut p = Project::fresh("WEIGH");
    let mut s = Scene::new(Node::new(Kind::Group, "All"));
    s.add(1, Node::new(Kind::Sky, "Sky"));
    s.add(1, Node::new(Kind::Solid, "Floor").with("size", Vec3::new(200.0, 1.0, 200.0)).put(0.0, -0.5, 0.0));
    s.add(1, Node::new(Kind::Start, "Start").with("scene", "hero"));
    fill(&mut p, &mut s);
    p.scenes.insert("main".into(), s);
    p.about.start = "main".into();
    p
}

fn weigh(name: &str, p: Project) {
    let mut e = Engine::new(Arc::new(p), 1, Default::default());
    let begun = Instant::now();
    e.open("main");
    e.join(Person::new(0, "ONE", Vec3::ONE));
    let opened = begun.elapsed().as_secs_f64() * 1e3;
    let many = steps();
    let mut all: Vec<f64> = (0..many).map(|i| {
        e.hands(0, Hands { step: glam::Vec2::new((i as f32 * 0.02).sin(), 0.5), ..Default::default() });
        let t = Instant::now();
        e.step();
        t.elapsed().as_secs_f64() * 1e3
    }).collect();
    let late = all[many - many.min(60)..].iter().sum::<f64>() / many.min(60) as f64;
    let mean = all.iter().sum::<f64>() / many as f64;
    all.sort_by(f64::total_cmp);
    println!("{name:<44} {:>5} nodes  open {opened:>6.1} ms  step {mean:>6.2} ms  95% {:>6.2}  at the end {late:>6.2}", e.stage().lives.len(), all[many * 95 / 100]);
    for l in e.said().into_iter().filter(|l| l.wrong).take(2) {
        println!("    {}", l.text);
    }
}

fn main() {
    let only = std::env::args().nth(1).unwrap_or_default();
    let run = |name: &str, p: &dyn Fn() -> Project| if name.contains(&only) { weigh(name, p()) };
    run("nothing but the player", &|| project(|_, _| {}));
    run("3000 still blocks", &|| project(|_, s| for i in 0..3000 {
        s.add(1, Node::new(Kind::Solid, "B").put((i % 60) as f32 * 3.0 - 90.0, 0.5, (i / 60) as f32 * 3.0 - 75.0));
    }));
    run("1000 boxes falling into a heap", &|| project(|_, s| for i in 0..1000 {
        s.add(1, Node::new(Kind::Body, "B").put((i % 10) as f32 * 1.1 - 5.0, 1.0 + (i / 100) as f32 * 1.3, (i / 10 % 10) as f32 * 1.1 - 5.0));
    }));
    run("1000 boxes apart, at rest", &|| project(|_, s| for i in 0..1000 {
        s.add(1, Node::new(Kind::Body, "B").put((i % 40) as f32 * 3.0 - 60.0, 0.6, (i / 40) as f32 * 3.0 - 36.0));
    }));
    run("300 walkers hunting by script", &|| project(|p, s| {
        p.scripts.insert("hunt".into(), "function tick(dt)\n  local who = players()[1].node\n  self:walk(who.at - self.at)\nend".into());
        for i in 0..300 {
            s.add(1, Node::new(Kind::Walker, "W").put((i % 20) as f32 * 3.0 - 30.0, 0.1, (i / 20) as f32 * 3.0 - 60.0).runs("hunt"));
        }
    }));
    run("2000 coins turning by script, in zones", &|| project(|p, s| {
        p.scripts.insert("turn".into(), "local base = self.own_at\nfunction tick(dt)\n  self.turn = vec(0, world.time() * 90, 0)\n  self.own_at = base + vec(0, math.sin(world.time()) * 0.1, 0)\nend\nfunction enter(who)\n  self:remove()\nend".into());
        for i in 0..2000 {
            let z = s.add(1, Node::new(Kind::Zone, "Z").put((i % 50) as f32 * 2.0 - 50.0, 0.6, (i / 50) as f32 * 2.0 - 90.0).runs("turn"));
            s.add(z, Node::new(Kind::Model, "M").with("model", "coin"));
        }
    }));
    run("400000 lit cells, one dug and one laid a step", &|| project(|p, s| {
        p.scripts.insert("dig".into(), "local far = 128\nfunction start() self:fill(vec(0, 0, 0), vec(far - 1, 24, far - 1), 'stone') self:vein(vec(0, 0, 0), vec(far - 1, 24, far - 1), nil, { above = 0.62 }) end\nfunction tick(dt)\n  local c = vec(random(far) - 1, 24, random(far) - 1)\n  if self:tile(c) then self:take(c) else self:put(c, 'light') end\nend".into());
        s.add(1, Node::new(Kind::Grid, "World").put(-64.0, -40.0, -64.0).with("cell", 1.0).with("lit", true).runs("dig"));
    }));
}
