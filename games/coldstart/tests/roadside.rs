//! What one is asked for by the road, and a house that is to be cleared: that it is near, that all of them are really in there,
//! and that it comes to an end whatever the last of them does.

use coldstart::{
    data::{foes::Kind, happenings::{HAPPENINGS, Turn}, stuff::Rare},
    sim::{Game, Input, body::{Life, xz}, foe::Mood, game::{Ask, Blow}, story::{Errand, Quest}},
};
use glam::{Vec2, Vec3};

/// Seconds after which whoever still hides has come out, with room for two times round.
const COMES_OUT: usize = 90;

fn step(g: &mut Game) {
    g.step(&Input::default());
    (g.hero.life.health, g.hero.down) = (g.hero.most(), None);
    g.news.clear();
}
/// Somebody who stays alive, somewhere on a street of houses.
fn among_houses(seed: u64) -> (Game, Vec3) {
    let mut g = Game::new(seed, Life::new("TEST"));
    g.move_to(Vec3::new(32.0, 0.5, 420.0));
    for _ in 0..40 { step(&mut g) }
    let at = g.hero.at;
    (g, at)
}
/// The errand of clearing a house that somebody by the road has.
fn house_to_clear(g: &mut Game, from: Vec3) -> Quest {
    for id in 0..HAPPENINGS.len() {
        if !HAPPENINGS[id].turns.contains(&Turn::Vermin) { continue }
        g.events.clear();
        g.begin_event(id, from, Some(Turn::Vermin));
        let id = g.events.last().expect("it stands there").id;
        g.settle(g.me, Ask::Answer { event: id });
        if let Some(q) = g.quests.iter().find(|q| matches!(q.what, Errand::Nest(_))) { return q.clone() }
    }
    panic!("nobody has a house to clear");
}

#[test]
fn a_house_to_clear_has_all_of_them_in_it_and_comes_to_an_end() {
    for seed in [5, 8, 21] {
        let (mut g, at) = among_houses(seed);
        g.quests.clear();
        let q = house_to_clear(&mut g, at);
        let Errand::Nest(many) = q.what else { unreachable!() };
        let id = g.quests.iter().find(|o| o.what == q.what).unwrap().id;
        // Before its door, out on the ground.
        let out = q.at + Vec3::new(9.0, 0.0, 9.0);
        g.move_to(out.with_y(g.places.ground(out.x, out.z) + 0.1));
        for _ in 0..60 { step(&mut g) }
        let theirs: Vec<Vec3> = g.foes.iter().filter(|f| f.quest == Some(id) && f.alive()).map(|f| f.at).collect();
        assert_eq!(theirs.len(), usize::from(many), "world {seed}: as many as was said");
        for p in &theirs { assert!(xz(*p - q.at).length() < 40.0, "world {seed}: one of them is {:.0} m off", p.distance(q.at)) }
        // All but one fall. The last is somewhere it cannot be found from, and knows of nobody.
        let last = g.foes.iter().filter(|f| f.quest == Some(id)).map(|f| f.id).next().unwrap();
        let fall: Vec<u32> = g.foes.iter().filter(|f| f.quest == Some(id) && f.id != last).map(|f| f.id).collect();
        for f in fall { kill(&mut g, f) }
        for _ in 0..30 { step(&mut g) }
        assert_eq!(g.quests.iter().find(|o| o.id == id).map(|o| o.left), Some(1), "world {seed}");
        if let Some(f) = g.foes.iter_mut().find(|f| f.id == last) { (f.mood, f.mind.target, f.mind.goal) = (Mood::Idle, None, None) }
        let mut came = false;
        for _ in 0..COMES_OUT * 60 {
            step(&mut g);
            came |= g.foes.iter().any(|f| f.id == last && (f.hunts() || f.mind.goal.is_some()));
            if came { break }
        }
        assert!(came, "world {seed}: the last one never comes looking");
        kill(&mut g, last);
        for _ in 0..30 { step(&mut g) }
        assert!(g.quests.iter().all(|o| o.id != id), "world {seed}: it is over when they are");
    }
}

/// One of them falls by the hand of whoever plays.
fn kill(g: &mut Game, id: u32) {
    for _ in 0..8 {
        let Some(f) = g.foes.iter().find(|f| f.id == id && f.alive()) else { return };
        let (at, harm) = (f.at, f.most * 9.0);
        g.struck(g.me, &Blow { foe: id, harm, shake: 0.0, element: coldstart::data::stuff::Element::None, takes: false, push: Vec2::ZERO, head: true, at, blade: true });
    }
}

#[test]
fn who_asks_by_the_road_sends_one_somewhere_near_and_pays_for_it() {
    for (turn, which) in [(Turn::Vermin, 3), (Turn::Strewn, 7), (Turn::Guard, 6), (Turn::Carries, 5)] {
        let mut taken = 0;
        for (id, h) in HAPPENINGS.iter().enumerate().filter(|(_, h)| h.turns.contains(&turn)) {
            let (mut g, at) = among_houses(5 + which);
            g.quests.clear();
            g.begin_event(id, at, Some(turn));
            let Some(e) = g.events.last().map(|e| e.id) else { panic!("{} does not stand there", h.name) };
            g.settle(g.me, Ask::Answer { event: e });
            // Either it is an errand, or one is thanked for having stopped.
            let Some(q) = g.quests.last() else { assert!(!g.drops.is_empty(), "{}: nothing at all", h.name); continue };
            taken += 1;
            assert!(match turn { Turn::Vermin => matches!(q.what, Errand::Nest(_)), Turn::Strewn => matches!(q.what, Errand::Gather(_)), Turn::Guard => matches!(q.what, Errand::Hold(_)), _ => q.what == Errand::Deliver }, "{}: {:?}", h.name, q.what);
            assert!(q.pays > 30 && q.least >= Rare::Fine, "{}: {} tokens", h.name, q.pays);
            if turn != Turn::Carries { assert!(q.at.distance(at) < 420.0, "{}: {:.0} m is not near", h.name, q.at.distance(at)) }
        }
        assert!(taken > 0, "{turn:?} never comes to anything");
    }
}

#[test]
fn nobody_by_the_road_sends_one_off_who_has_enough_to_do() {
    let (mut g, at) = among_houses(5);
    let id = HAPPENINGS.iter().position(|h| h.turns.contains(&Turn::Guard)).unwrap();
    g.quests.clear();
    while g.quests.len() < coldstart::sim::story::MOST_QUESTS {
        let n = g.quests.len() as u32;
        g.quests.push(Quest { id: 900 + n, what: Errand::Slay(Kind::Husk), name: "ONE MORE".into(), about: String::new(), at: at + Vec3::X * 900.0, pays: 1, least: Rare::Plain, left: 1, met: false, chapter: None });
    }
    g.begin_event(id, at, Some(Turn::Guard));
    let (e, had) = (g.events.last().unwrap().id, g.quests.len());
    g.settle(g.me, Ask::Answer { event: e });
    assert_eq!(g.quests.len(), had);
    assert!(!g.drops.is_empty(), "then there is something for having stopped");
}
