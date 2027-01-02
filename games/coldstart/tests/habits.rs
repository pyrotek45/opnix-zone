//! What is peculiar about each of them holds: whoever finds it out can count on it.

use coldstart::{
    data::{foes::{Habit, How, Kind}, stuff::Element},
    sim::{Game, Input, body::Life, foe::Mood, game::{Ask, Blow}},
};
use glam::{Vec2, Vec3};

/// Somebody who cannot fall, out on open ground, with nobody else there.
fn field() -> Game {
    let mut g = Game::new(5, Life::new("TEST"));
    g.clock = 200.0;
    g.first_fell = true;
    g.met = u128::MAX;
    g.move_to(Vec3::new(700.0, 1.0, 480.0));
    rest(&mut g, 2);
    g.foes.clear();
    g
}
fn rest(g: &mut Game, steps: usize) {
    for _ in 0..steps { g.hero.life.health = 1.0e5; g.hero.down = None; g.step(&Input::default()) }
}
fn hit(g: &mut Game, foe: u32, harm: f32, blade: bool, head: bool) {
    g.settle(0, Ask::Blow(Blow { foe, harm, shake: 0.0, element: Element::None, takes: false, push: Vec2::ZERO, head, at: Vec3::ZERO, blade }));
}
fn alive(g: &Game, id: u32) -> bool {
    g.foes.iter().any(|f| f.id == id && f.alive())
}

#[test]
fn the_nesting_doll_has_two_in_it() {
    let mut g = field();
    let at = g.hero.at + Vec3::X * 6.0;
    let id = g.spawn(Kind::Doll, 3, at).id;
    hit(&mut g, id, 1.0e6, false, false);
    assert_eq!(g.foes.iter().filter(|f| f.kind == Kind::LittleDoll && f.alive()).count(), 2);
}

#[test]
fn the_janitor_stays_down_only_for_steel_or_a_good_shot() {
    for (blade, head, stays) in [(false, false, false), (true, false, true), (false, true, true)] {
        let mut g = field();
        let at = g.hero.at + Vec3::X * 6.0;
        let id = g.spawn(Kind::Janitor, 3, at).id;
        hit(&mut g, id, 1.0e6, blade, head);
        assert_eq!(!alive(&g, id), stays);
        // Twice is enough for anybody.
        hit(&mut g, id, 1.0e6, false, false);
        assert!(!alive(&g, id));
    }
}

#[test]
fn an_angel_shelters_and_an_undertaker_grows() {
    let mut g = field();
    let at = g.hero.at + Vec3::X * 8.0;
    let husk = g.spawn(Kind::Husk, 5, at).id;
    let health = |g: &Game, id: u32| g.foes.iter().find(|f| f.id == id).map(|f| f.health).expect("there");
    let full = health(&g, husk);
    hit(&mut g, husk, 10.0, false, false);
    let open = full - health(&g, husk);
    let angel = g.spawn(Kind::Angel, 5, at + Vec3::Z * 3.0).id;
    let before = health(&g, husk);
    hit(&mut g, husk, 10.0, false, false);
    assert!(before - health(&g, husk) < open * 0.6, "nobody sheltered it");
    let digs = g.spawn(Kind::Undertaker, 5, at - Vec3::Z * 3.0).id;
    let most = |g: &Game| g.foes.iter().find(|f| f.id == digs).expect("there").most;
    let was = most(&g);
    hit(&mut g, angel, 1.0e6, false, false);
    assert!(most(&g) > was * 1.1);
}

#[test]
fn the_gasman_goes_up_after_a_while_and_takes_the_others_with_him() {
    let mut g = field();
    let at = g.hero.at + Vec3::X * 14.0;
    let gas = g.spawn(Kind::Gasman, 3, at).id;
    let tick = g.spawn(Kind::Tick, 1, at + Vec3::Z * 1.5).id;
    for f in &mut g.foes { f.mind.calm = true }
    hit(&mut g, gas, 1.0e6, false, false);
    assert!(alive(&g, tick), "there is time to get away");
    // (It stays where it is meanwhile, and does not stroll off.)
    let stood = at + Vec3::Z * 1.5;
    for _ in 0..110 { if let Some(f) = g.foes.iter_mut().find(|f| f.id == tick) { f.at = Vec3::new(stood.x, f.at.y, stood.z) } rest(&mut g, 1) }
    assert!(!alive(&g, tick));
}

#[test]
fn one_comes_only_unseen_and_one_only_seen() {
    for (kind, comes_seen) in [(Kind::Mannequin, false), (Kind::Wallflower, true)] {
        for looks in [false, true] {
            let mut g = field();
            // Ahead is where one looks.
            let open = |g: &Game, yaw: f32| { let d = coldstart::sim::body::look(yaw, 0.0) * 13.0; let eye = g.hero.at + Vec3::Y * 1.2; g.places.sees(eye, eye + d) && g.places.sees(eye, eye - d) };
            let yaw = (0..60).map(|i| i as f32 * 0.1).find(|y| open(&g, *y)).expect("a way with nothing in it");
            let ahead = coldstart::sim::body::look(yaw, 0.0);
            let at = g.hero.at + ahead * if looks { 12.0 } else { -12.0 };
            let id = g.spawn(kind, 6, at).id;
            let input = Input { yaw, pitch: 0.0, ..Input::default() };
            g.step(&input);
            for f in &mut g.foes { (f.mood, f.mind.goal, f.mind.target) = (Mood::Hunt, Some(g.hero.at), None) }
            let from = g.foes.iter().find(|f| f.id == id).expect("there").at;
            for _ in 0..80 { g.hero.life.health = 1.0e5; g.step(&input) }
            let went = g.foes.iter().find(|f| f.id == id).map_or(0.0, |f| f.at.distance(from));
            assert_eq!(went > 1.0, looks == comes_seen, "{kind:?}, looked at: {looks}, went {went}");
        }
    }
}

#[test]
fn a_piggy_bank_runs_and_a_magician_is_behind_you() {
    let mut g = field();
    let at = g.hero.at + Vec3::new(0.0, 0.0, -9.0);
    // It has seen who is there.
    let pig = { let f = g.spawn(Kind::PiggyBank, 4, at); f.mood = Mood::Hunt; f.id };
    rest(&mut g, 240);
    assert!(g.foes.iter().find(|f| f.id == pig).is_none_or(|f| f.at.distance(g.hero.at) > 12.0), "it stayed");
    let mut g = field();
    let at = g.hero.at + Vec3::new(0.0, 0.0, -10.0);
    let id = g.spawn(Kind::Magician, 5, at).id;
    let blink = Kind::Magician.facts().attacks.iter().position(|a| matches!(a.how, How::Blink(_))).expect("his trick") as u8;
    let me = g.me;
    if let Some(f) = g.foes.iter_mut().find(|f| f.id == id) { (f.mood, f.t, f.attack, f.mind.target) = (Mood::Act, 0.0, blink, Some(coldstart::sim::foe::Target::Hero(me))) }
    rest(&mut g, 2);
    let f = g.foes.iter().find(|f| f.id == id).expect("there");
    let to = f.at - g.hero.at;
    assert!(to.length() < 4.5 && to.dot(g.hero.dir()) < 0.0, "he is at {to}");
}

/// Everything peculiar is told in the words on it, and nothing peculiar is nobody's.
#[test]
fn there_is_somebody_with_every_habit() {
    let has = |of: fn(&Habit) -> bool| Kind::ALL.iter().any(|k| k.facts().habits.iter().any(of));
    assert!(has(|h| matches!(h, Habit::Shelters(_))) && has(|h| matches!(h, Habit::Splits(..))) && has(|h| matches!(h, Habit::Pack(_))) && has(|h| matches!(h, Habit::Holds(_))) && has(|h| matches!(h, Habit::Keeps(_))));
    for h in [Habit::Poses, Habit::Shy, Habit::WantsEyes, Habit::Blind, Habit::LovesLight, Habit::SeesInTheDark, Habit::GoesUp, Habit::LeavesFire, Habit::Mourns, Habit::StepsAside, Habit::GetsUp, Habit::GrowsBack, Habit::Rages, Habit::Runs] {
        assert!(Kind::ALL.iter().any(|k| k.has(h)), "{h:?}");
    }
}

#[test]
fn what_never_ends_teaches_nothing() {
    for (again, learns) in [(false, true), (true, false)] {
        let mut g = field();
        let at = g.hero.at + Vec3::X * 6.0;
        let foe = g.spawn(Kind::Tick, 3, at);
        foe.mind.again = again;
        let id = foe.id;
        let before = (g.hero.life.level, g.hero.life.learned);
        hit(&mut g, id, 1.0e6, false, false);
        rest(&mut g, 2);
        assert!(!alive(&g, id));
        assert_eq!((g.hero.life.level, g.hero.life.learned) != before, learns, "again: {again}");
    }
}
