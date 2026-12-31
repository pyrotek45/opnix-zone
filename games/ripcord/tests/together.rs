//! A host and a guest walk the same town over real sockets: they play each other, play
//! two against two, give each other parts, and give up.

use bevy::prelude::*;
use oz_arcade::{
    controls::Play,
    pair::{Pair, once},
    room::Room,
    save::Profile,
};
use ripcord::{
    GAME, battle::{Kind, Who}, party::{self, Point}, folk::LAST, pages::Pages, pilot::Mind, purse,
    town::{self, Say, Town},
};

fn pair() -> Pair {
    let mut pair = Pair::new(&GAME, |w| {
        w.insert_resource(Pages::default());
        w.insert_resource(Town::default());
        w.resource_mut::<Town>().bot = Some(Mind::new(0.8, 3));
    });
    pair.until(300, frame, |p| p.host.resource::<Town>().others.len() == 1 && p.guest.resource::<Town>().others.len() == 1 && p.host.resource::<Town>().t > 1.0);
    pair
}
fn frame(w: &mut World) {
    once(w, town::run);
}
fn say(w: &mut World, say: Say) {
    w.resource_scope(|_, mut room: Mut<Room>| room.say(&say));
}
fn mine(w: &World) -> bool {
    w.resource::<Town>().mine(w.resource::<Room>().me).is_some()
}
fn done(w: &World) -> bool {
    w.resource::<Town>().last.is_some()
}

#[test]
fn friends_duel_and_both_are_paid() {
    let mut p = pair();
    let guest = p.guest.resource::<Room>().me;
    say(&mut p.host, Say::Ask { to: guest, arena: 2 });
    p.until(200, frame, |p| !p.guest.resource::<Town>().asks.is_empty());
    let host = p.host.resource::<Room>().me;
    say(&mut p.guest, Say::Yes(host));
    p.until(200, frame, |p| mine(&p.host) && mine(&p.guest));
    let coins = [&p.host, &p.guest].map(|w| purse::coins(w.resource::<Profile>()));
    // (They play as they would with hands on the pads; the guest sees what the host decides.)
    p.until(9000, frame, |p| done(&p.host) && done(&p.guest));
    let (h, g) = (p.host.resource::<Town>().last.as_ref().expect("over"), p.guest.resource::<Town>().last.as_ref().expect("over"));
    assert!(h.won != g.won, "one of them wins");
    assert_eq!(h.kind, Kind::Friends);
    for (w, was) in [&p.host, &p.guest].into_iter().zip(coins) {
        assert!(purse::coins(w.resource::<Profile>()) > was);
    }
}

#[test]
fn two_against_two_counts_for_both() {
    let mut p = pair();
    let (host, guest) = (p.host.resource::<Room>().me, p.guest.resource::<Room>().me);
    // The guest asks, against somebody of a hidden court.
    say(&mut p.guest, Say::Pair { foe: LAST + 1, beaten: 0, with: host, arena: 0 });
    p.until(200, frame, |p| !p.host.resource::<Town>().asks.is_empty());
    say(&mut p.host, Say::Yes(guest));
    p.until(200, frame, |p| mine(&p.host) && mine(&p.guest));
    assert_eq!(p.host.resource::<Town>().all.battles[0].1.tops.len(), 4);
    p.until(9000, frame, |p| done(&p.host) && done(&p.guest));
    let (h, g) = (p.host.resource::<Town>().last.as_ref().expect("over"), p.guest.resource::<Town>().last.as_ref().expect("over"));
    assert_eq!(h.won, g.won, "they win or lose together");
    if h.won {
        assert!(h.reward.rep > 0 && g.reward.rep > 0 && !h.prize.is_empty());
        assert_eq!(p.guest.resource::<Profile>().get("alleys"), 1);
    }
}

#[test]
fn no_is_an_answer_and_gifts_arrive() {
    let mut p = pair();
    let (host, guest) = (p.host.resource::<Room>().me, p.guest.resource::<Room>().me);
    say(&mut p.host, Say::Ask { to: guest, arena: 0 });
    p.until(200, frame, |p| !p.guest.resource::<Town>().asks.is_empty());
    say(&mut p.guest, Say::No(host));
    let part = ripcord::parts::all().nth(5).expect("there are hundreds");
    let had = purse::has(p.guest.resource::<Profile>(), part);
    say(&mut p.host, Say::Give { to: guest, part });
    p.until(200, frame, |p| purse::has(p.guest.resource::<Profile>(), part) == had + 1);
    assert!(!mine(&p.host) && !mine(&p.guest));
}

#[test]
fn one_can_give_up() {
    let mut p = pair();
    p.guest.resource_mut::<Town>().bot = None;
    say(&mut p.guest, Say::Duel { foe: 0, beaten: 0, arena: 0 });
    p.until(200, frame, |p| mine(&p.guest));
    p.guest.resource_mut::<Play>().hold(town::BAG);
    p.until(200, frame, |p| !mine(&p.guest));
    assert!(p.host.resource::<Town>().all.battles.is_empty());
}

#[test]
fn friends_see_marks_and_find_each_other() {
    let mut p = pair();
    let (host, guest) = (p.host.resource::<Room>().me, p.guest.resource::<Room>().me);
    say(&mut p.guest, Say::Mark { at: (20.0, -6.0), what: Point::Dish(3) });
    p.until(200, frame, |p| [&p.host, &p.guest].iter().all(|w| w.resource::<Town>().marks.iter().any(|m| m.from == guest && m.what == Point::Dish(3))));
    // The host takes the tram, and the guest goes after them.
    p.host.resource_mut::<Town>().travel(4);
    let at = p.host.resource::<Town>().me.at;
    p.until(200, frame, |p| p.guest.resource::<Town>().others.first().is_some_and(|o| o.1.at.distance(at) < 1.0));
    p.guest.resource_mut::<Town>().go_to(host);
    assert!(p.guest.resource::<Town>().me.at.distance(at) < 4.0);
    // While the host plays, going there means watching.
    say(&mut p.host, Say::Duel { foe: 0, beaten: 0, arena: 0 });
    p.until(200, frame, |p| p.guest.resource::<Town>().playing(Who::Player(host)));
    p.guest.resource_mut::<Town>().go_to(host);
    assert!(p.guest.resource::<Town>().watch.is_some());
    assert!(party::doing(p.guest.resource::<Town>(), p.guest.resource::<Room>(), host).starts_with("PLAYS"));
}

#[test]
fn a_dummy_is_for_nothing_and_brings_one_back() {
    let mut p = pair();
    let at = p.guest.resource::<Town>().me.at;
    let had = p.guest.resource::<Profile>().clone();
    say(&mut p.guest, Say::Practice { arena: 0, near: (at.x, at.z) });
    p.until(200, frame, |p| mine(&p.guest));
    assert!(p.guest.resource::<Town>().me.at.distance(at) > 1.0, "at the dish");
    p.until(9000, frame, |p| !mine(&p.guest));
    let now = p.guest.resource::<Profile>();
    assert!(["coins", "xp", "fights", "wins", "rep"].iter().all(|k| now.get(k) == had.get(k)), "nothing won and nothing lost");
    assert!(p.guest.resource::<Town>().last.is_none());
    assert!(p.guest.resource::<Town>().me.at.distance(at) < 3.0, "back where one was");
}
