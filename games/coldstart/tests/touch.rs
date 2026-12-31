//! Every line of the table of things to touch, used as a player uses it: found, stood before, pressed,
//! held, shot at, and left alone until it is as it was. Nobody gets rich by it, and all see the same.

mod hand;

use coldstart::{
    data::touch::{Does, MENDED, TABLE, Touchy},
    sim::{
        Game, Input,
        body::Life,
        far::{Hosting, Visiting},
        game::{News, Tell},
        touch::{Fiddle, How, PRICE},
        world::Land,
    },
    data::stuff::{Stuff, heap},
};
use glam::{IVec2, Vec2, Vec3};
use hand::*;

/// Ends whatever wants more than one press, one way or another.
fn finishes(g: &mut Game) -> Vec<News> {
    let mut all = Vec::new();
    for n in 0..4000 {
        let done = match &g.fiddle {
            None => g.task.is_none(),
            Some(Fiddle::Plays { .. } | Fiddle::Digits { .. } | Fiddle::Words { .. }) => { all.append(&mut sets(g, if n % 3 == 0 { Vec2::Y } else { Vec2::ZERO }, n % 3 == 1)); false }
            Some(Fiddle::Notes { played, .. }) => { let end = played.len() > 4; all.append(&mut sets(g, if end { Vec2::ZERO } else { Vec2::X }, end)); false }
        };
        if done { break }
        if g.task.is_some() { let at = Input { yaw: g.hero.yaw, pitch: g.hero.pitch, ..Input::default() }; let on = g.task.as_ref().is_some_and(|t| (t.needle - t.spot).abs() < t.room * 0.3 && t.since > 0.25); g.step(&Input { tap: on, ..at }); all.append(&mut g.news) }
    }
    assert!(g.fiddle.is_none() && g.task.is_none(), "it never lets go");
    all
}

#[test]
fn every_line_is_used_with_the_button() {
    // A handle is for what it belongs to, and is tried there.
    let mut left: Vec<Touchy> = TABLE.iter().filter(|r| !r.tap.is_empty() && r.what != Touchy::Handle).map(|r| r.what).collect();
    for seed in [44, 5, 7] {
        let mut g = game(seed);
        let all = all_near(&mut g, IVec2::ZERO, 11);
        left.retain(|what| {
            let row = what.row();
            for (spot, t) in all.iter().filter(|(_, t)| t.what == *what && (t.part.is_none() || *what == Touchy::Scarecrow)).take(14) {
                // What is in it comes first: it has all been taken out.
                let (aim, day) = (t.aim(), g.day());
                let holds: Vec<u16> = g.places.chunk(spot.0).holds.iter().enumerate().filter(|(_, h)| h.at.distance(aim) < 3.0).map(|(n, _)| n as u16).collect();
                g.places.changed.entry(spot.0).or_default().opened.extend(holds.into_iter().map(|n| (n, day)));
                if !stands_before(&mut g, *spot) { continue }
                g.hero.life.bag.put(heap(Stuff::Token, 9));
                let mut heard = presses(&mut g, false);
                heard.append(&mut finishes(&mut g));
                assert!(touched(&heard, *what), "{what:?}: nothing happens to {t:?}");
                assert!(row.does != Does::Sits || g.hero.perch.is_some(), "{what:?} is not sat on");
                assert!(row.says.is_empty() || !said(&heard).is_empty(), "{what:?} says nothing");
                if row.does == Does::Sits {
                    // Any step gets one up again, to where there is room.
                    waits(&mut g, 2.6);
                    let at = Input { yaw: g.hero.yaw, ..Input::default() };
                    for _ in 0..30 { g.step(&Input { go: Vec2::Y, ..at }) }
                    assert!(g.hero.perch.is_none(), "{what:?}: there is no getting up");
                    assert!(g.places.blocked(g.hero.at + Vec3::Y * 0.4, 0.28, 1.2).is_none(), "{what:?}: stuck in it");
                }
                if !row.other.is_empty() && !g.touch_state(*spot).broken {
                    assert!(stands_before(&mut g, *spot), "{what:?} cannot be used again");
                    let mut heard = presses(&mut g, true);
                    heard.append(&mut finishes(&mut g));
                    assert!(touched(&heard, *what), "{what:?}: nothing comes of the second button");
                }
                return false;
            }
            true
        });
        if left.is_empty() { break }
    }
    // Those that only secrets are made of are used in tests/secrets.rs, and at a counter one talks: see below.
    left.retain(|w| !matches!(w, Touchy::Hollow | Touchy::RedBook | Touchy::KeyBox | Touchy::Combination | Touchy::PaintedDoor | Touchy::OldLamp | Touchy::HandBell | Touchy::Lift | Touchy::LastStep | Touchy::NumberRadio | Touchy::Organ | Touchy::Plaque | Touchy::GraveLight | Touchy::Shard | Touchy::Handle | Touchy::Stall));
    for w in &left { says_why(*w) }
    assert!(left.is_empty(), "nobody could use {left:?}");
}

#[test]
fn a_shot_does_what_the_table_says() {
    let mut left: Vec<Touchy> = TABLE.iter().filter(|r| r.hit != Does::Speaks).map(|r| r.what).collect();
    let mut g = game(44);
    let mut all = all_near(&mut g, IVec2::ZERO, 11);
    // The glass is in a land of its own, and that is further out than the rest.
    const OUT: i32 = 160;
    let glass = (-OUT..=OUT).flat_map(|x| (-OUT..=OUT).map(move |z| IVec2::new(x, z))).filter(|c| g.places.world.land(*c) == Land::Glass).min_by_key(|c| c.length_squared()).expect("there is glass somewhere");
    all.append(&mut all_near(&mut g, glass, 2));
    left.retain(|what| {
        // What another has drawn only rings when it is hit; what breaks has to be one that can.
        for (spot, t) in all.iter().filter(|(_, t)| t.what == *what && (!t.twin || what.row().hit == Does::Moves)).take(14) {
            let aim = g.touch_at(*spot, t);
            for (turn, far) in (0..10).flat_map(|n| [3.5_f32, 6.0].map(|far| (n, far))) {
                let a = t.yaw + [0.0, 0.4, -0.4, 0.9, -0.9, 1.5, -1.5, 2.2, -2.2, 3.1][turn];
                let p = Vec3::new(aim.x + a.sin() * far, t.foot.y.min(aim.y), aim.z + a.cos() * far);
                let floor = g.places.support(p + Vec3::Y * 0.5, 0.3, 0.5);
                let p = Vec3::new(p.x, floor, p.z);
                if g.places.blocked(p + Vec3::Y * 0.4, 0.3, 1.3).is_some() || !g.places.sees(p + Vec3::Y * 1.6, aim + (p + Vec3::Y * 1.6 - aim).normalize_or_zero() * what.row().wide.max(0.4)) { continue }
                g.move_to(p);
                calms(&mut g);
                if let Some(n) = g.hero.loaded_mut() { *n = (*n).max(5) }
                let mut heard = Vec::new();
                for n in 0..40 { let i = Input { fire: n == 20, fire_held: n == 20, aim: true, ..looks_at(&g, aim) }; g.step(&i); heard.append(&mut g.news) }
                if touched(&heard, *what) {
                    let s = g.touch_state(*spot);
                    assert!(!matches!(what.row().hit, Does::Breaks | Does::Falls | Does::Bursts) || s.broken, "{what:?} was hit and is whole");
                    // What is broken is not in the way any more: no wall that nobody sees.
                    let (foot, own) = (t.foot + Vec3::Y * 0.2, spot.1 + 1);
                    let other = g.places.chunk(spot.0).solids.iter().any(|b| b.thing != own && b.min.cmple(foot + 0.2).all() && b.max.cmpge(foot - 0.2).all());
                    if s.broken && !other { assert!(g.places.blocked(foot, 0.05, 0.2).is_none(), "{what:?} is broken and still in the way at {}", t.foot) }
                    return false;
                }
            }
        }
        true
    });
    left.retain(|w| !matches!(w, Touchy::Hollow | Touchy::HandBell));
    for w in &left { says_why(*w) }
    assert!(left.is_empty(), "no shot meets {left:?}");
}

#[test]
fn all_of_it_is_as_it_was_again_by_and_by() {
    let mut g = game(44);
    let all = all_near(&mut g, IVec2::new(1, 0), 4);
    let mut used = 0;
    for row in TABLE.iter() {
        let Some((spot, _)) = all.iter().find(|(_, t)| t.what == row.what) else { continue };
        for how in [How::Tap, How::Struck] { g.settle(0, coldstart::sim::game::Ask::Touch { chunk: spot.0, n: spot.1, how, way: Vec2::Y }); }
        used += 1;
    }
    assert!(used > 50, "{used}");
    assert!(!g.touches.is_empty());
    // Somewhere else, where nobody looks at them.
    let c = Vec3::new(64.0 * 9.0 + 32.0, 0.0, 64.0 * -9.0 + 32.0);
    g.move_to(c);
    for s in g.touches.values_mut() { s.left = s.left.min(3.0); assert!(s.left <= MENDED) }
    waits(&mut g, 9.0);
    assert!(g.touches.is_empty(), "{:?}", g.touches.iter().map(|(k, s)| (g.touch(*k).map(|t| t.what), *s)).collect::<Vec<_>>());
}

#[test]
fn nobody_gets_rich_by_it() {
    let mut g = game(44);
    let all = all_near(&mut g, IVec2::new(1, 0), 4);
    for row in TABLE.iter() {
        let Some((spot, t)) = all.iter().find(|(_, t)| t.what == row.what && t.part.is_none()) else { continue };
        g.move_to(t.foot);
        let mut had = Vec::new();
        for _ in 0..4 {
            for _ in 0..12 {
                for how in [How::Tap, How::Other, How::Struck, How::Score(999), How::Number(123), How::Words([1, 2, 3]), How::Sat(41)] {
                    if how == How::Tap && row.does == Does::Sells { if !g.hero.life.bag.pay(&[heap(Stuff::Token, PRICE)]) { g.hero.life.bag.put(heap(Stuff::Token, PRICE)); continue } }
                    g.settle(0, coldstart::sim::game::Ask::Touch { chunk: spot.0, n: spot.1, how, way: Vec2::Y });
                    if let Some(s) = g.touches.get_mut(spot) { s.t = 1.0; if s.broken && row.does != Does::Sells { s.broken = false } }
                }
            }
            had.push(worth(&g));
        }
        // What there was came at the first go, or cost at least what it was worth.
        assert!(row.does == Does::Sells || had.windows(2).all(|w| w[1] <= w[0]), "{:?} pays again and again: {had:?}", row.what);
        assert!(had[3] < had[0] + 12, "{:?}: {had:?}", row.what);
        g.drops.clear();
    }
}

struct Party { host: Game, hosting: Hosting, guests: Vec<(Game, Visiting)> }
impl Party {
    fn comes(&mut self, name: &str) {
        let life = Life::new(name);
        let who = self.hosting.welcome(&mut self.host, &life).expect("room");
        self.guests.push((Game::guest(self.host.places.world.seed, self.host.clock, who, life), Visiting::default()));
    }
    fn turns(&mut self, n: usize) {
        for _ in 0..n {
            for (g, v) in &mut self.guests { for (up, _) in v.after(g) { self.hosting.hear(&mut self.host, g.me, up) } }
            self.host.step(&Input { yaw: self.host.hero.yaw, pitch: self.host.hero.pitch, ..Input::default() });
            for (who, word, _) in self.hosting.after(&mut self.host) { let (g, v) = &mut self.guests[usize::from(who) - 1]; v.hear(g, word) }
            for (g, _) in &mut self.guests { let i = Input { yaw: g.hero.yaw, pitch: g.hero.pitch, ..Input::default() }; g.step(&i) }
        }
    }
}

#[test]
fn all_guests_see_the_same_and_so_does_who_comes_late() {
    let mut p = Party { host: Game::new(44, Life::new("AL")), hosting: Hosting::default(), guests: Vec::new() };
    p.comes("BO");
    p.comes("CY");
    p.turns(4);
    let all = all_near(&mut p.host, IVec2::new(1, 0), 4);
    let mut tried = 0;
    for what in [Touchy::Television, Touchy::Gnome, Touchy::Barrel, Touchy::Picture, Touchy::Candle, Touchy::Chair, Touchy::Fan, Touchy::DustBin, Touchy::Bottle] {
        let Some((spot, t)) = all.iter().find(|(_, t)| t.what == what && t.part.is_none() && !t.twin).copied() else { continue };
        p.host.move_to(t.foot + Vec3::new(6.0, 0.0, 0.0));
        for (g, _) in &mut p.guests { g.move_to(t.foot + Vec3::X) }
        p.turns(5);
        p.guests[0].0.ask(coldstart::sim::game::Ask::Touch { chunk: spot.0, n: spot.1, how: How::Tap, way: Vec2::X });
        p.turns(8);
        let is = p.host.touch_state(spot);
        assert!(p.host.touches.contains_key(&spot), "{what:?}: whoever keeps the world has not heard of it");
        for (g, _) in &p.guests { let s = g.touch_state(spot); assert!(s.on == is.on && s.broken == is.broken && s.turn == is.turn && s.off.distance(is.off) < 1.0, "{what:?}: {s:?} is not {is:?}") }
        tried += 1;
    }
    assert!(tried >= 5, "{tried}");
    p.comes("DI");
    p.turns(3);
    let late = &p.guests[2].0;
    for (k, s) in &p.host.touches { if s.left > 1.0 { let l = late.touch_state(*k); assert!(l.on == s.on && l.broken == s.broken, "{k:?}: {l:?} is not {s:?}") } }
}

#[test]
fn nobody_reaches_across_the_town() {
    let mut p = Party { host: Game::new(44, Life::new("AL")), hosting: Hosting::default(), guests: Vec::new() };
    p.comes("BO");
    p.turns(4);
    let all = all_near(&mut p.host, IVec2::new(1, 0), 3);
    let (spot, t) = all.iter().find(|(_, t)| t.what == Touchy::Sofa || t.what == Touchy::Chair).copied().expect("something");
    p.guests[0].0.move_to(t.foot + Vec3::X * 120.0);
    p.turns(4);
    for how in [How::Tap, How::Other, How::Ends, How::Rests] { p.guests[0].0.ask(coldstart::sim::game::Ask::Touch { chunk: spot.0, n: spot.1, how, way: Vec2::X }) }
    p.guests[0].0.ask(coldstart::sim::game::Ask::Touch { chunk: spot.0, n: 60_000, how: How::Tap, way: Vec2::new(f32::NAN, 0.0) });
    p.turns(4);
    assert!(!p.host.touches.contains_key(&spot));
}

#[test]
fn whoever_leaves_does_not_keep_the_seat() {
    let mut p = Party { host: Game::new(44, Life::new("AL")), hosting: Hosting::default(), guests: Vec::new() };
    p.comes("BO");
    p.turns(4);
    let all = all_near(&mut p.host, IVec2::new(1, 0), 3);
    let (spot, t) = all.iter().find(|(_, t)| t.what == Touchy::Sofa).copied().expect("a sofa");
    p.host.move_to(t.foot + Vec3::X * 3.0);
    p.guests[0].0.move_to(t.foot + Vec3::X);
    p.turns(4);
    p.guests[0].0.ask(coldstart::sim::game::Ask::Touch { chunk: spot.0, n: spot.1, how: How::Tap, way: Vec2::X });
    p.turns(5);
    assert!(p.host.touch_state(spot).on);
    p.hosting.part(&mut p.host, 1);
    p.guests.clear();
    waits(&mut p.host, 2.0);
    assert!(!p.host.touch_state(spot).on, "somebody who is gone sits there");
}

#[test]
fn it_keeps_quiet_in_a_fight_and_when_there_is_something_to_take() {
    let mut g = game(44);
    let all = all_near(&mut g, IVec2::new(1, 0), 4);
    let (spot, _) = all.iter().find(|(s, t)| t.what == Touchy::Sign && stands_before(&mut g, *s)).copied().expect("a sign");
    assert!(stands_before(&mut g, spot));
    let foot = g.touch(spot).expect("it").foot;
    let at = foot + (g.hero.at - foot).with_y(0.0).normalize() * 0.5;
    let sign = coldstart::sim::deeds::Thing::Touch(spot.0, spot.1);
    // What is looked at is what is meant, also when something lies beside it.
    g.tell(Tell::Drop(coldstart::sim::loot::Drop { id: 1, what: coldstart::sim::loot::Loot::Item(g.hero.life.blade), at, vel: Vec3::ZERO, had: false, age: 1.0, rests: true }));
    assert!(g.prompt().is_some_and(|p| p.what == sign), "one looks at the sign and is offered {:?}", g.prompt());
    let i = looks_at(&g, at);
    g.step(&i);
    assert!(matches!(g.prompt().map(|p| p.what), Some(coldstart::sim::deeds::Thing::Drop(_))), "it is in the way of what lies there: {:?}", g.prompt());
    // Looked at again, it is the sign again.
    let i = looks_at(&g, g.touch_at(spot, &g.touch(spot).expect("it")));
    g.step(&i);
    assert!(g.prompt().is_some_and(|p| p.what == sign));
}

#[test]
fn it_is_written_and_kept() {
    let mut g = game(44);
    let all = all_near(&mut g, IVec2::new(1, 0), 8);
    let (spot, _) = all.iter().find(|(s, t)| matches!(t.what, Touchy::WriteWall | Touchy::Board) && stands_before(&mut g, *s)).copied().expect("a wall");
    presses(&mut g, true);
    assert!(matches!(g.fiddle, Some(Fiddle::Words { .. })));
    sets(&mut g, Vec2::X, false);
    for _ in 0..3 { sets(&mut g, Vec2::ZERO, true); }
    assert_eq!(g.kept.shared.walls.len(), 1);
    let save = g.save();
    let mut again = Game::open(save, Life::new("TEST"));
    assert!(stands_before(&mut again, spot));
    let heard = said(&presses(&mut again, false));
    assert!(heard.iter().any(|w| w.contains("GO NORTH THE GNOME") && w.contains("TEST")), "{heard:?}");
}

/// Wherever on a counter one looks, and at whoever is behind it, one button talks to them and the other rings.
#[test]
fn who_stands_behind_a_counter_is_who_one_talks_to() {
    use coldstart::sim::deeds::Thing;
    let mut g = game(44);
    let counters: Vec<_> = all_near(&mut g, IVec2::ZERO, 1).into_iter().filter(|(s, t)| s.0 == IVec2::ZERO && t.what == Touchy::Stall).collect();
    assert_eq!(counters.len(), 3);
    for (spot, t) in counters {
        // Close to it and a step back, and to the left and right of the middle.
        for (back, side) in [(0.8, 0.0), (1.2, 0.0), (1.5, 0.0), (1.0, 0.8), (1.0, -0.8)] {
            let from = t.out(Vec3::new(side, 0.0, back));
            g.move_to(from);
            for high in [0.6, 1.0, 1.3, 1.6, 1.9] {
                for ahead in [0.4, 0.0, -1.1] {
                    let at = t.out(Vec3::new(0.0, high, ahead));
                    let i = looks_at(&g, at);
                    for _ in 0..4 { g.step(&i); }
                    let p = g.prompt();
                    assert!(p.as_ref().is_some_and(|p| matches!(p.what, Thing::Person(..)) && p.other.is_some()), "{back} back, {side} beside, looking {high} high: {p:?}");
                }
            }
        }
        let was = g.touch_state(spot);
        presses(&mut g, true);
        assert_ne!(format!("{was:?}"), format!("{:?}", g.touch_state(spot)), "the bell is not heard");
        presses(&mut g, false);
    }
}

/// Tells of one that nobody got to where it is and what was offered instead.
fn says_why(what: Touchy) {
    let mut g = game(44);
    let all = all_near(&mut g, IVec2::ZERO, 11);
    let here: Vec<_> = all.iter().filter(|(_, t)| t.what == what).collect();
    println!("{what:?}: {} of them", here.len());
    for (spot, t) in here.into_iter().take(3) { let ok = stands_before(&mut g, *spot); println!("  {spot:?} {t:?} {ok} {:?} {:?}", g.touch_box(*spot, t), g.prompt()) }
}
