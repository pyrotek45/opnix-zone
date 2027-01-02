//! What happens near somebody reaches them: horns, alarms, blasts, and those one ran away from.

use coldstart::{
    data::{cues::Cue, foes::Kind, happenings::{HAPPENINGS, Turn}},
    sim::{Game, Input, body::Life, car::Car, chunk::CarKind, game::{Ask, News}, world::train},
};
use glam::{IVec2, Vec3};

/// Out on open ground, with nobody else there.
fn field() -> Game {
    let mut g = Game::new(5, Life::new("TEST"));
    g.clock = 200.0;
    g.first_fell = true;
    g.met = u128::MAX;
    g.move_to(Vec3::new(700.0, 1.0, 480.0));
    g.step(&Input::default());
    g.foes.clear();
    g
}

/// Lets time pass for somebody nothing can kill, and counts how often a sound was heard.
fn hears(g: &mut Game, steps: usize, cue: Cue, input: &Input) -> usize {
    let mut many = 0;
    for _ in 0..steps {
        g.hero.life.health = g.hero.most();
        g.hero.down = None;
        g.news.clear();
        g.step(input);
        g.foes.retain(|f| !f.wild());
        many += g.news.iter().filter(|n| matches!(n, News::Cue(c) | News::CueAt(c, _) if *c == cue)).count();
    }
    many
}

/// Begins one that takes this turn, and answers it.
fn begins(g: &mut Game, turn: Turn, off: Vec3) -> u32 {
    let what = HAPPENINGS.iter().position(|h| h.turns.contains(&turn)).expect("there is one");
    let at = g.hero.at + off;
    g.begin_event(what, at, Some(turn));
    let id = g.events.last().expect("begun").id;
    g.ask(Ask::Answer { event: id });
    id
}
fn said(g: &Game, words: &str) -> bool {
    g.news.iter().any(|n| matches!(n, News::Toast(w) if w.contains(words)))
}

#[test]
fn what_waits_calls_again() {
    let mut g = field();
    let what = HAPPENINGS.iter().position(|h| h.name == "A PHONE IS RINGING").expect("there is one");
    let at = g.hero.at + Vec3::X * 3.0;
    g.begin_event(what, at, Some(Turn::Honest));
    assert!(hears(&mut g, 60 * 20, Cue::Phone, &Input::default()) >= 2);
}

#[test]
fn an_alarm_wails_until_it_is_over() {
    let mut g = field();
    begins(&mut g, Turn::Alarm, Vec3::X * 3.0);
    assert!(hears(&mut g, 60 * 20, Cue::SirenFar, &Input::default()) >= 3);
    assert_eq!(hears(&mut g, 60 * 12, Cue::SirenFar, &Input::default()), 0);
}

#[test]
fn what_goes_off_hurts_whoever_stands_there() {
    for (metres, hurts) in [(3.0, true), (9.0, false)] {
        let mut g = field();
        g.hero.life.health = g.hero.most();
        let before = g.hero.life.health;
        begins(&mut g, Turn::Bang, Vec3::X * metres);
        let mut blasts = 0;
        for _ in 0..60 * 3 {
            g.news.clear();
            g.step(&Input::default());
            g.foes.retain(|f| !f.wild());
            blasts += g.news.iter().filter(|n| matches!(n, News::Blast { .. })).count();
        }
        assert_eq!(blasts, 1);
        assert_eq!(g.hero.life.health < before - 5.0, hurts, "{before} and then {} at {metres} m", g.hero.life.health);
    }
}

#[test]
fn only_what_somebody_stays_with_is_held() {
    for (leaves, words) in [(false, "IT IS DONE"), (true, "NOBODY HELD IT")] {
        let mut g = field();
        begins(&mut g, Turn::Siege, Vec3::X * 3.0);
        if leaves { let to = g.hero.at + Vec3::Z * 60.0; g.move_to(to) }
        let mut heard = false;
        for _ in 0..60 * 47 {
            hears(&mut g, 1, Cue::Good, &Input::default());
            heard |= said(&g, words);
            assert!(!leaves || !said(&g, "IT IS DONE"));
        }
        assert!(heard, "{words}");
    }
}

#[test]
fn a_horn_is_heard_for_as_long_as_it_is_held() {
    let mut g = field();
    let at = g.hero.at + Vec3::X * 20.0;
    let mut c = Car::new(9001, CarKind::Hatch, at, 0.0, 1.0);
    // Somebody else sits in it.
    (c.seats[0], c.honks) = (Some(7), true);
    g.cars.push(c);
    let many = hears(&mut g, 60 * 3, Cue::CarHorn, &Input::default());
    assert!((4..=6).contains(&many), "{many}");
    if let Some(c) = g.cars.iter_mut().find(|c| c.id == 9001) { c.honks = false }
    assert_eq!(hears(&mut g, 60, Cue::CarHorn, &Input::default()), 0);
}

/// The southbound train has left the last halt far behind, and the next is far ahead.
fn under_way(g: &mut Game) {
    while { let (at, pace) = train::near(g.hero.at, g.clock).next().expect("a train"); pace < train::FAST || at.z.rem_euclid(train::LEG) > train::LEG / 2.0 } { g.clock += 0.5 }
}

#[test]
fn the_train_warns_whoever_is_ahead_of_it() {
    let mut g = field();
    under_way(&mut g);
    let front = |g: &Game| train::near(g.hero.at, g.clock).next().expect("a train").0;
    let rail = front(&g).x;
    let to = Vec3::new(rail + 6.0, 1.0, front(&g).z + 100.0);
    g.move_to(to);
    assert!(hears(&mut g, 60, Cue::TrainHorn, &Input::default()) == 1);
    // It is past: there is nobody left to warn.
    let to = Vec3::new(rail + 6.0, 1.0, front(&g).z - 60.0);
    g.move_to(to);
    assert_eq!(hears(&mut g, 60 * 10, Cue::TrainHorn, &Input::default()), 0);
}

/// Whoever got onto the rails was struck by each wagon in turn, a few times a second, and was dead before they
/// could turn the wheel.
#[test]
fn a_train_strikes_a_car_once_and_not_with_every_wagon() {
    let mut g = field();
    under_way(&mut g);
    let (front, _) = train::near(g.hero.at, g.clock).next().expect("a train");
    let to = Vec3::new(front.x, 0.4, front.z + 30.0);
    g.move_to(to);
    let mut c = Car::new(9002, CarKind::Hatch, to, 0.0, 1.0);
    c.seats[0] = Some(0);
    g.cars.push(c);
    g.hero.seat = Some((9002, 0));
    let mut struck = 0;
    for _ in 0..60 * 4 {
        // Straight back onto the rails, whatever happens.
        if let Some(c) = g.cars.iter_mut().find(|c| c.id == 9002) { c.at.x += (front.x - c.at.x).clamp(-0.1, 0.1) }
        g.step(&Input::default());
        struck += g.news.drain(..).filter(|n| matches!(n, News::Hurt { .. })).count();
    }
    assert!((1..=2).contains(&struck), "struck {struck} times");
}

#[test]
fn the_one_at_the_top_is_there_once_and_comes_back() {
    let great = |g: &Game| g.foes.iter().filter(|f| f.alive() && matches!(f.kind, Kind::Foreman | Kind::Concierge)).map(|f| f.at).collect::<Vec<_>>();
    let mut g = Game::new(5, Life::new("TEST"));
    g.clock = 200.0;
    g.met = u128::MAX;
    let d = g.places.world.downtown;
    let throne = (-3..=3).flat_map(|x| (-3..=3).map(move |z| d + IVec2::new(x, z))).find_map(|c| g.places.chunk(c).throne).expect("a tower");
    let near = Vec3::new(throne.x + 45.0, 1.0, throne.z);
    let rest = |g: &mut Game| for _ in 0..90 { g.hero.life.health = 1.0e5; g.hero.down = None; g.step(&Input::default()) };
    let there = |g: &Game| great(g).iter().filter(|p| p.distance(throne) < 20.0).count();
    g.move_to(near);
    rest(&mut g);
    assert_eq!(there(&g), 1, "{:?}", great(&g));
    // The next day it is still the same one.
    let day = g.day();
    while g.day() == day { g.clock += 60.0 }
    rest(&mut g);
    assert_eq!(there(&g), 1, "{:?}", great(&g));
    // Run away from it, and come back the same day.
    g.move_to(near + Vec3::X * 900.0);
    rest(&mut g);
    assert_eq!(there(&g), 0);
    g.move_to(near);
    rest(&mut g);
    assert_eq!(there(&g), 1, "{:?}", great(&g));
}
