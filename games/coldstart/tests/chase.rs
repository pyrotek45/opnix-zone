//! Whoever is after somebody does not run after them for ever: they give up, go back and do what they did before. And the
//! tallest of them all, which has the whole land to walk about in.

mod hand;

use coldstart::{
    data::{foes::{How, Kind}, stuff::{Element, Rare, Stuff}},
    sim::{Game, body::{Input, Life}, foe::Mood, game::{Blow, WorldSave}, loot::Loot, bag::Item},
};
use glam::{Vec2, Vec3};

/// Open land, far enough out.
fn out(seed: u64) -> Game {
    let mut g = Game::open(WorldSave { seed, ..Default::default() }, Life::new("X"));
    let at = open_ground(&mut g);
    g.move_to(at);
    g.step(&Input::default());
    g.foes.clear();
    g.cars.clear();
    g
}
/// A place with nothing round it for a while to the east.
fn open_ground(g: &mut Game) -> Vec3 {
    for n in 0..400 {
        let p = Vec3::new(300.0 + n as f32 * 23.0, 0.0, 40.0 + (n % 7) as f32 * 31.0);
        g.need_land(p);
        let up = |g: &Game, x: f32| Vec3::new(p.x + x, g.places.ground(p.x + x, p.z), p.z);
        for x in [0.0, 60.0, 120.0] { g.need_land(p + Vec3::X * x) }
        let at = up(g, 0.0);
        let level = (0..90).all(|x| { let q = up(g, x as f32); (q.y - at.y).abs() < 1.5 && g.places.blocked(q + Vec3::Y * 0.3, 0.5, 1.6).is_none() });
        if level { return at }
    }
    panic!("no open ground");
}
fn on(g: &Game, x: f32, from: Vec3) -> Vec3 { let p = from + Vec3::X * x; p.with_y(g.places.ground(p.x, p.z)) }
fn only(g: &mut Game, id: u32) { g.foes.retain(|f| f.id == id) }

#[test]
fn whoever_is_left_behind_gives_up_and_goes_back() {
    for kind in [Kind::Husk, Kind::Runner, Kind::Hauler] {
        let mut g = out(5);
        let me = g.hero.at;
        let home = on(&g, 14.0, me);
        let f = g.spawn(kind, 2, home);
        f.yaw = std::f32::consts::FRAC_PI_2;
        let id = f.id;
        // It has been there a moment, and then it hears and sees somebody.
        f.mind.home = Some(home);
        (f.mood, f.mind.goal, f.mind.target) = (Mood::Hunt, Some(me), Some(coldstart::sim::foe::Target::Hero(0)));
        for _ in 0..30 { only(&mut g, id); g.step(&Input::default()) }
        assert!(g.foes[0].hunts(), "{kind:?} is after somebody: {:?}", g.foes[0].mood);
        // Off, as fast as a car.
        let mut gave_up = None;
        for n in 0..60 * 40 {
            let far = (n as f32 / 60.0 * 14.0).min(95.0);
            let to = on(&g, -far, me);
            g.need_land(to);
            g.move_to(to);
            g.hero.life.health = 100.0;
            only(&mut g, id);
            g.step(&Input::default());
            if !g.foes[0].awake() && gave_up.is_none() { gave_up = Some(n as f32 / 60.0) }
        }
        let after = gave_up.unwrap_or_else(|| panic!("{kind:?} never gives up: {:?} {:?}", g.foes[0].mood, g.foes[0].at));
        assert!(after < 15.0, "{kind:?} only after {after} s");
        for _ in 0..60 * 40 { only(&mut g, id); g.step(&Input::default()) }
        let f = &g.foes[0];
        assert!(!f.awake() && f.at.distance(home) < 34.0, "{kind:?} is {} m from where it lives, and {:?}", f.at.distance(home), f.mood);
    }
}

#[test]
fn whoever_is_near_is_not_given_up() {
    let mut g = out(5);
    let me = g.hero.at;
    let f = on(&g, 9.0, me);
    let f = g.spawn(Kind::Husk, 2, f);
    let id = f.id;
    (f.mood, f.mind.goal, f.mind.target) = (Mood::Hunt, Some(me), Some(coldstart::sim::foe::Target::Hero(0)));
    let mut struck = false;
    for _ in 0..60 * 12 { only(&mut g, id); g.hero.life.health = 100.0; g.step(&Input::default()); struck |= g.foes[0].mood == Mood::Act }
    assert!(struck, "it came and struck");
}

#[test]
fn the_crier_is_as_tall_as_a_house_walks_about_and_sounds_when_it_sees_somebody() {
    assert!(Kind::Crier.facts().tall > 12.0);
    let mut g = out(5);
    let me = g.hero.at;
    let from = on(&g, 70.0, me);
    g.giant_walks(Kind::Crier, from, me);
    let id = g.foes.iter().find(|f| f.kind == Kind::Crier).unwrap().id;
    assert!(!g.foes.iter().find(|f| f.id == id).unwrap().awake(), "it is after nobody yet");
    let (mut hunts, mut heard, mut went) = (false, false, 0.0_f32);
    for _ in 0..60 * 25 {
        only(&mut g, id);
        g.hero.life.health = 100.0;
        g.step(&Input::default());
        let f = &g.foes[0];
        went = went.max(f.at.distance(from));
        hunts |= f.hunts();
        heard |= g.news.iter().any(|n| matches!(n, coldstart::sim::game::News::CueAt(coldstart::data::cues::Cue::Crier, _)));
        g.news.clear();
        if hunts && heard && went > 10.0 { break }
    }
    assert!(went > 5.0, "it goes about: {went}");
    assert!(hunts && heard, "seen {hunts}, heard {heard}");
}

#[test]
fn its_sirens_break_one_by_one_and_then_it_has_no_voice() {
    let mut g = out(5);
    let at = on(&g, 20.0, g.hero.at);
    let f = g.spawn(Kind::Crier, 3, at);
    let (id, most) = (f.id, f.most);
    let blow = |head| Blow { foe: id, harm: most * 0.05, shake: 0.0, element: Element::None, takes: false, push: Vec2::ZERO, head, at, blade: false };
    for _ in 0..4 { g.struck(g.me, &blow(false)) }
    assert_eq!(g.foes.iter().find(|f| f.id == id).unwrap().broken, 0, "only what hits them breaks them");
    let mut seen = vec![];
    for _ in 0..12 { g.struck(g.me, &blow(true)); let f = g.foes.iter().find(|f| f.id == id).unwrap(); if seen.last() != Some(&f.broken) { seen.push(f.broken) } }
    assert_eq!(seen, [0, 1, 2, 3]);
    assert!(g.foes.iter().find(|f| f.id == id).unwrap().alive());
    g.drops.clear();
    for _ in 0..12 { g.struck(g.me, &blow(true)) }
    // What it leaves is worth it.
    let items: Vec<Rare> = g.drops.iter().filter_map(|d| if let Loot::Item(i) = &d.what { Some(i) } else { None }).map(Item::rare).collect();
    assert!(items.len() >= 6 && items.iter().any(|r| *r >= Rare::Storied) && items.iter().all(|r| *r >= Rare::Great), "{items:?}");
    let many = |s: Stuff| g.drops.iter().filter_map(|d| if let Loot::Heap(h) = d.what { (h.what == s).then_some(u32::from(h.many)) } else { None }).sum::<u32>();
    assert!(many(Stuff::Ember) >= 3 && many(Stuff::Token) >= 400, "{} {}", many(Stuff::Ember), many(Stuff::Token));
}

#[test]
fn every_blow_that_hurts_has_a_mark_and_time_to_answer_it() {
    for k in Kind::ALL {
        for a in k.facts().attacks {
            assert!(a.wind >= 0.5, "{k:?}: {} s are too few", a.wind);
            assert!(a.how.omen().is_some() || a.harm == 0.0 || matches!(a.how, How::Brood(_) | How::Mend(_)), "{k:?}: {:?} comes without a sign", a.how);
        }
    }
}

#[test]
fn nobody_strikes_at_somebody_through_a_wall() {
    let mut g = Game::open(WorldSave { seed: 44, ..Default::default() }, Life::new("X"));
    g.need_land(Vec3::new(32.0, 0.0, 32.0));
    let house = g.places.chunk(glam::IVec2::ZERO).homes.iter().find(|h| h.name == "THE KITCHEN").unwrap().clone();
    // Inside with the back to an outer wall where there is no window, and one of them right behind it.
    let mut tried = 0;
    for n in 0..60 {
        let z = house.min.z + 0.8 + (house.max.z - house.min.z - 1.6) * n as f32 / 60.0;
        let (inside, outside) = (Vec3::new(house.min.x + 0.7, house.min.y + 0.45, z), Vec3::new(house.min.x - 0.75, 0.0, z));
        let outside = outside.with_y(g.places.ground(outside.x, outside.z));
        let wall = g.places.ray(outside + Vec3::Y * 1.1, Vec3::X, 1.5);
        if !wall.is_some_and(|w| !matches!(w.what, coldstart::sim::places::What::Gate(..))) || g.places.blocked(inside, 0.3, 1.6).is_some() { continue }
        tried += 1;
        g.move_to(inside);
        g.foes.clear();
        let me = g.me;
        let f = g.spawn(Kind::Husk, 1, outside);
        let id = f.id;
        f.at = outside;
        (f.mood, f.mind.goal, f.mind.target) = (Mood::Hunt, Some(inside), Some(coldstart::sim::foe::Target::Hero(me)));
        for _ in 0..50 {
            only(&mut g, id);
            g.hero.life.health = 100.0;
            g.step(&Input::default());
            let Some(f) = g.foes.first() else { break };
            if f.at.distance(outside) > 0.6 { break }
            assert!(!(f.mood == Mood::Act && g.places.ray(f.at + Vec3::Y, Vec3::X, 1.0).is_some_and(|w| !matches!(w.what, coldstart::sim::places::What::Gate(..)))), "it strikes at the wall");
            assert!(g.hero.life.health >= 100.0, "and it is felt through it");
        }
        if tried > 6 { break }
    }
    assert!(tried > 2, "{tried}");
}

#[test]
fn each_sees_and_hears_in_its_own_way() {
    // Behind one that looks away nobody is seen, before it they are; and one with a head that turns round sees both.
    let seen = |kind: Kind, side: f32| {
        let mut g = out(5);
        let me = g.hero.at;
        let to = on(&g, 9.0, me);
        let f = g.spawn(kind, 2, to);
        let id = f.id;
        f.yaw = side;
        for _ in 0..40 { only(&mut g, id); g.hero.seen = 1.0; g.foes[0].yaw = side; g.step(&Input::default()); if g.foes[0].awake() { return true } }
        false
    };
    // The hero is to the west of it.
    let (at_them, away) = (std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2);
    assert!(seen(Kind::Husk, at_them) && !seen(Kind::Husk, away), "{} {}", seen(Kind::Husk, at_them), seen(Kind::Husk, away));
    assert!(seen(Kind::Owl, away), "it looks behind itself");
    // The same noise: a hound comes, one that hisses does not even turn.
    let hears = |kind: Kind| {
        let mut g = out(5);
        let to = on(&g, 60.0, g.hero.at);
        g.spawn(kind, 2, to);
        g.heard(to + Vec3::X * 24.0, 20.0);
        g.foes[0].awake()
    };
    assert!(hears(Kind::Hound) && !hears(Kind::Husk) && !hears(Kind::Boiler));
}

#[test]
fn nobody_who_is_called_begins_where_they_could_be_seen_or_close_by() {
    for seed in [5, 9, 44] {
        let mut g = out(seed);
        let me = g.hero.at;
        g.wave(me, 6, 20.0, 40.0);
        for f in &g.foes {
            assert!(f.at.distance(me) > 45.0, "{:?} begins {} m away", f.kind, f.at.distance(me));
            assert!(!g.could_see(f.at), "{:?} is seen to begin", f.kind);
        }
    }
}

#[test]
fn whoever_lay_in_a_bed_wakes_up_beside_it() {
    let mut g = out(5);
    let bed = on(&g, 30.0, g.hero.at) + Vec3::Y * 0.4;
    assert!(g.bed().distance(bed) > 40.0);
    g.wakes = Some(bed);
    assert!(g.bed().distance(bed) < 3.5);
    let kept = g.save();
    let mut again = Game::open(kept, Life::new("X"));
    assert!(again.bed().distance(bed) < 3.5, "and tomorrow as well");
}

#[test]
fn a_place_that_was_cleared_stays_empty() {
    use coldstart::sim::world::chunk_of;
    let mut g = Game::open(WorldSave { seed: 44, clock: 700.0, ..Default::default() }, Life::new("X"));
    // Through town until some live in a place, and then all of them fall.
    let mut cleared = None;
    'town: for n in 1..14 {
        g.move_to(Vec3::new(n as f32 * 64.0 + 5.0, 0.2, 5.0));
        g.hero.unseen = 1000.0;
        for _ in 0..40 { g.hero.life.health = 100.0; g.step(&Input::default()) }
        for _ in 0..5 {
            let all: Vec<(u32, Vec3, f32)> = g.foes.iter().filter(|f| f.alive() && f.wild()).map(|f| (f.id, f.at, f.most)).collect();
            for (foe, at, most) in all { g.struck(g.me, &Blow { foe, harm: most * 40.0, shake: 0.0, element: Element::None, takes: false, push: Vec2::ZERO, head: false, at, blade: true }) }
            g.hero.life.health = 100.0;
            g.step(&Input::default());
        }
        for x in -1..=1 { for z in -1..=1 { let c = chunk_of(g.hero.at) + glam::IVec2::new(x, z); if g.is_cleared(c) { cleared = Some((c, g.hero.at)); break 'town } } }
    }
    let (c, stood) = cleared.expect("a place was cleared");
    // Days later, and after the game was left and begun again.
    let mut save = g.save();
    save.clock += 5.0 * coldstart::sim::game::DAY_SECONDS;
    let mut g = Game::open(save, Life::new("X"));
    g.move_to(stood);
    g.hero.unseen = 1000.0;
    for _ in 0..60 { g.hero.life.health = 100.0; g.step(&Input::default()); }
    let there: Vec<_> = g.foes.iter().filter(|f| f.alive() && f.wild() && !f.mind.hunter && chunk_of(f.at) == c).map(|f| (f.kind, f.at)).collect();
    assert!(g.is_cleared(c) && there.is_empty(), "{there:?}");
}
