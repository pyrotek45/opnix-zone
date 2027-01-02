//! How it is to move and to fight: a run goes over into aiming and a blow without a halt, and back.

use coldstart::{
    data::{fits::Worked, foes::Kind, guns::{GunKind, GunSeed, Maker}, stuff::Rare},
    sim::{Game, Input, bag::Item, body::{Do, Hand, Life, RUN, WALK, flat}, foe::Foe, game::STEP},
};
use glam::{Vec2, Vec3};

/// The way that is free for a long run from there.
const OPEN: f32 = std::f32::consts::PI;

fn out_there() -> Game {
    let mut g = Game::new(5, Life::new("TEST"));
    g.clock = 200.0;
    g.first_fell = true;
    g.met = u128::MAX;
    g.move_to(Vec3::new(700.0, 1.0, 480.0));
    go(&mut g, &Input::default(), 0.5);
    g.foes.clear();
    g
}

fn go(g: &mut Game, input: &Input, seconds: f32) {
    for _ in 0..(seconds / STEP) as usize { g.step(input) }
}

fn pace(g: &Game) -> f32 { Vec2::new(g.hero.vel.x, g.hero.vel.z).length() }

/// The button that aims ends a run at once, whatever the feet were at, and the run goes on after it.
#[test]
fn a_run_goes_over_into_aiming() {
    let mut g = out_there();
    let run = Input { go: Vec2::Y, run: true, yaw: OPEN, ..Input::default() };
    go(&mut g, &run, 1.0);
    assert!(g.hero.run && pace(&g) > RUN * 0.9, "it does not run: {}", pace(&g));
    let aim = Input { aim: true, ..run };
    g.step(&aim);
    assert!(!g.hero.run && g.hero.arms.aims, "aiming waits for something");
    let mut was = pace(&g);
    for _ in 0..30 {
        g.step(&aim);
        assert!((pace(&g) - was).abs() < 1.2, "the pace jumps from {was} to {}", pace(&g));
        was = pace(&g);
    }
    assert!(g.hero.arms.aim > 0.99, "half a second on, it is not at the eye");
    assert!(was < WALK * 0.7, "aiming does not slow: {was}");
    go(&mut g, &run, 0.6);
    assert!(g.hero.run && pace(&g) > RUN * 0.85, "the run does not go on: {} at {}, {:?}", pace(&g), g.hero.at, g.places.blocked(g.hero.at + Vec3::Y * 0.4, 0.5, 1.5));
}

/// Somebody who runs and pulls the trigger shoots, and does not run while they do.
#[test]
fn a_shot_out_of_a_run_comes_at_once() {
    let mut g = out_there();
    let run = Input { go: Vec2::Y, run: true, yaw: OPEN, ..Input::default() };
    go(&mut g, &run, 1.0);
    let shots = g.hero.arms.shots;
    g.step(&Input { fire: true, fire_held: true, ..run });
    assert!(g.hero.arms.shots > shots, "it waits before it fires");
    g.step(&run);
    assert!(!g.hero.run);
    go(&mut g, &run, 0.5);
    assert!(g.hero.run);
}

/// A reload that was asked for in a run is one.
#[test]
fn one_can_reload_while_running() {
    let mut g = out_there();
    let run = Input { go: Vec2::Y, run: true, yaw: OPEN, ..Input::default() };
    g.step(&Input { fire: true, fire_held: true, ..run });
    go(&mut g, &run, 1.0);
    // Some shots cost nothing, and a full one is not loaded.
    if let Some(l) = g.hero.loaded_mut() { *l = 3 }
    g.step(&Input { reload: true, ..run });
    go(&mut g, &run, 0.2);
    assert!(g.hero.arms.reload.is_some());
}

/// The feet carry a blow to whoever stands a step too far off, and stop before them.
#[test]
fn a_blow_steps_up_to_whom_it_is_meant_for() {
    let mut g = out_there();
    g.step(&Input { slot: Some(2), ..Input::default() });
    go(&mut g, &Input::default(), 0.5);
    let (from, reach) = (g.hero.at, g.hero.blade.facts().reach);
    let far = reach + 0.9;
    let ahead = flat(g.hero.yaw) * far;
    let id = g.spawn(Kind::Husk, 1, from + Vec3::new(ahead.x, 0.0, ahead.y)).id;
    let was = g.foes.iter().find(|f| f.id == id).map(|f| f.health);
    g.step(&Input { fire: true, ..Input::default() });
    assert!(matches!(g.hero.now, Do::Strike { .. }));
    go(&mut g, &Input::default(), 0.5);
    assert!(from.distance(g.hero.at) > 0.25, "the feet stay where they are");
    let now = g.foes.iter().find(|f| f.id == id).map(|f| f.health);
    assert!(now.is_none() || now < was, "the blow does not reach");
}

/// With that gun in hand, and enough to fill it.
fn armed(g: &mut Game, kind: GunKind, maker: Maker) {
    g.hero.life.guns[0] = Some(Item::gun(GunSeed { seed: 5, maker, kind, rare: Rare::Plain, level: 1, worked: Worked::NOT }));
    g.hero.life.hand = Hand::Gun(0);
    g.hero.dress();
    let ammo = g.hero.gun().map(|(g, _)| g.ammo);
    if let Some(ammo) = ammo { g.hero.life.bag.put(coldstart::data::stuff::heap(ammo, 40)); }
    g.hero.arms = coldstart::sim::body::Arms { drawn: 9.0, since: 9.0, shots: g.hero.arms.shots, ..Default::default() };
}

/// Whatever the gun, its sights are up a quarter of a second after the button, out of a run too; and the
/// first press is a shot in that very step.
#[test]
fn every_gun_is_up_in_a_quarter_of_a_second_and_fires_at_once() {
    for kind in GunKind::ALL {
        for maker in Maker::ALL {
            let mut g = out_there();
            armed(&mut g, kind, maker);
            let run = Input { go: Vec2::Y, run: true, yaw: OPEN, ..Input::default() };
            go(&mut g, &run, 0.6);
            let shots = g.hero.arms.shots;
            g.step(&Input { fire: true, ..run });
            assert!(g.hero.arms.shots > shots, "{maker:?} {kind:?}: a tap out of a run is no shot");
            go(&mut g, &run, 1.5);
            go(&mut g, &Input { aim: true, ..run }, 0.25);
            assert!(g.hero.arms.aim > 0.99, "{maker:?} {kind:?}: {} of the way after a quarter of a second", g.hero.arms.aim);
        }
    }
}

/// A press in the last moments of something else is kept: of a swap, and of a reload.
#[test]
fn a_press_that_comes_a_little_early_is_kept() {
    for kind in [GunKind::Pistol, GunKind::Smg, GunKind::Rifle, GunKind::Double] {
        let mut g = out_there();
        armed(&mut g, kind, Maker::Hollis);
        g.hero.arms.drawn = 0.0;
        while g.hero.arms.drawn < coldstart::sim::arms::SWAP - 0.14 { g.step(&Input::default()) }
        let shots = g.hero.arms.shots;
        g.step(&Input { fire: true, ..Input::default() });
        assert_eq!(g.hero.arms.shots, shots, "{kind:?} fires before it is up");
        go(&mut g, &Input::default(), 0.2);
        assert!(g.hero.arms.shots > shots, "{kind:?}: the press is forgotten");
        // And out of a reload.
        go(&mut g, &Input::default(), 0.6);
        g.step(&Input { reload: true, ..Input::default() });
        assert!(g.hero.arms.reload.is_some());
        let long = g.hero.gun().map_or(0.0, |(g, _)| g.stats.reload);
        while g.hero.arms.reload.is_some_and(|t| t < long - 0.14) { g.step(&Input::default()) }
        let shots = g.hero.arms.shots;
        g.step(&Input { fire: true, ..Input::default() });
        go(&mut g, &Input::default(), 0.25);
        assert!(g.hero.arms.shots > shots, "{kind:?}: the press at the end of a reload is forgotten");
    }
}

/// The new magazine counts from when it is heard to go in; and what is loaded round by round is left off
/// for a shot between two of them.
#[test]
fn a_reload_can_be_left_off_when_there_is_something_in_it() {
    let mut g = out_there();
    armed(&mut g, GunKind::Rifle, Maker::Hollis);
    g.step(&Input { fire: true, ..Input::default() });
    go(&mut g, &Input::default(), 0.3);
    let had = g.hero.loaded();
    g.step(&Input { reload: true, ..Input::default() });
    let long = g.hero.gun().map_or(0.0, |(g, _)| g.stats.reload);
    while g.hero.arms.reload.is_some_and(|t| t < long * 0.75) { g.step(&Input::default()) }
    assert!(g.hero.loaded() > had, "it went in and does not count");
    armed(&mut g, GunKind::Shotgun, Maker::Hollis);
    if let Some(Item::Gun { loaded, .. }) = &mut g.hero.life.guns[0] { *loaded = 3 }
    g.step(&Input { reload: true, ..Input::default() });
    go(&mut g, &Input::default(), 0.1);
    let shots = g.hero.arms.shots;
    g.step(&Input { fire: true, fire_held: true, ..Input::default() });
    assert!(g.hero.arms.shots > shots && g.hero.arms.reload.is_none(), "it goes on loading");
}

/// How many shots of the gun one begins with it takes, there or there.
fn shots_for(kind: Kind, head: bool) -> u32 {
    let mut g = out_there();
    let ahead = flat(OPEN) * 7.0;
    let at = g.hero.at + Vec3::new(ahead.x, 0.0, ahead.y);
    let id = g.spawn(kind, 1, at).id;
    let begins = g.hero.arms.shots;
    for _ in 0..40 {
        // It stands there while one takes aim.
        let Some(f) = g.foes.iter_mut().find(|f| f.id == id).filter(|f| f.alive()) else { break };
        (f.at, f.yaw, f.age) = (at, OPEN + std::f32::consts::PI, 9.0);
        let to = if head { f.head().0 } else { f.middle() } - g.hero.eye();
        let (yaw, pitch) = ((-to.x).atan2(-to.z), to.y.atan2(to.x.hypot(to.z)));
        g.hero.life.health = 100.0;
        (g.hero.arms.cool, g.hero.arms.aim, g.hero.arms.bloom, g.hero.now) = (0.0, 1.0, 0.0, Do::Stand);
        if let Some(l) = g.hero.life.guns[0].as_mut() && let Item::Gun { loaded, .. } = l { *loaded = 9 }
        g.step(&Input { fire: true, aim: true, yaw, pitch, ..Input::default() });
    }
    assert!(!g.foes.iter().any(|f| f.id == id && Foe::alive(f)), "{kind:?} does not fall");
    g.hero.arms.shots - begins
}

/// The common ones near home: one or two to the head, three to five to the body. What is small and quick
/// takes one less.
#[test]
fn common_ones_fall_to_a_few_good_shots() {
    for (kind, body_least) in [(Kind::Husk, 3), (Kind::Runner, 3), (Kind::Hound, 2), (Kind::Crawler, 2)] {
        let (head, body) = (shots_for(kind, true), shots_for(kind, false));
        println!("{kind:?}: {head} to the head, {body} to the body");
        assert!((1..=2).contains(&head) && (body_least..=5).contains(&body) && body >= head, "{kind:?}: {head} to the head, {body} to the body");
    }
}
