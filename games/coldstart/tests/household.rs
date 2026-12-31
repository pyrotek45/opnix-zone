//! Televisions, radios, jukeboxes, telephones and sofas: one press each, and the same for everybody in the room.

mod hand;

use coldstart::{
    data::{cues::Cue, shows::{CALLS, LINE, SAYS, Show}, touch::Touchy},
    sim::{Game, body::Life, far::{Hosting, Visiting}, game::{Ask, News}, shows::RINGING, touch::{How, Spot, Touch}},
};
use glam::{IVec2, Vec2, Vec3};
use hand::{all_near, calms, game, presses, said, stands_before, waits};

/// The first of them that can be stood before, as a player would.
fn before(g: &mut Game, what: Touchy) -> (Spot, Touch) {
    let all: Vec<_> = all_near(g, IVec2::ZERO, 9).into_iter().filter(|(_, t)| t.what == what).take(40).collect();
    all.into_iter().find(|(s, _)| stands_before(g, *s)).unwrap_or_else(|| panic!("no {what:?} anywhere"))
}
fn words(g: &Game) -> (String, Option<String>) { g.prompt().map(|p| (p.tap.clone(), p.other.clone())).unwrap_or_default() }
fn played(news: &[News], what: Cue) -> usize { news.iter().filter(|n| matches!(n, News::Played { cue, .. } if *cue == what)).count() }

#[test]
fn a_television_goes_on_and_through_its_channels_and_off() {
    let mut g = game(44);
    let (s, _) = before(&mut g, Touchy::Television);
    assert_eq!(words(&g), ("TURN IT ON".into(), None), "there is no channel to change while it is off");
    presses(&mut g, false);
    assert!(g.touch_state(s).on);
    assert_eq!(words(&g), ("TURN IT OFF".into(), Some("OTHER CHANNEL".into())));
    let first = g.touch_state(s).turn;
    let mut had = vec![Show::on(first)];
    for _ in 1..Show::ALL.len() {
        calms(&mut g);
        presses(&mut g, true);
        assert!(g.touch_state(s).on);
        had.push(Show::on(g.touch_state(s).turn));
        let heard = waits(&mut g, LINE as f32 * 3.0);
        let lines = said(&heard);
        let show = *had.last().unwrap();
        assert!(show == Show::Snow || lines.iter().any(|l| show.lines().contains(&l.as_str())), "{show:?} says nothing: {lines:?}");
        assert!(lines.iter().all(|l| show.lines().contains(&l.as_str())), "{show:?} says what belongs to another: {lines:?}");
    }
    assert!(Show::ALL.iter().all(|s| had.contains(s)), "{had:?}");
    presses(&mut g, true);
    assert_eq!(g.touch_state(s).turn, first, "after the last comes the first");
    presses(&mut g, false);
    assert!(!g.touch_state(s).on);
    let after = waits(&mut g, LINE as f32 * 2.0);
    assert!(said(&after).iter().all(|l| !Show::ALL.iter().any(|s| s.lines().contains(&l.as_str()))), "it goes on talking");
}

#[test]
fn a_radio_and_a_jukebox_play() {
    let mut g = game(44);
    for what in [Touchy::Radio, Touchy::Jukebox] {
        let (s, _) = before(&mut g, what);
        presses(&mut g, false);
        let mut notes = 0;
        for _ in 0..4 {
            let was = g.touch_state(s).turn;
            presses(&mut g, true);
            assert_ne!(g.touch_state(s).turn, was, "{what:?}");
            notes += played(&waits(&mut g, 4.0), Cue::Note);
        }
        assert!(notes > 12, "{what:?} is quiet: {notes}");
        presses(&mut g, false);
        assert_eq!(played(&waits(&mut g, 4.0), Cue::Note), 0, "{what:?} goes on");
    }
}

#[test]
fn a_telephone_rings_is_answered_and_somebody_is_there() {
    let mut g = game(44);
    let (s, _) = before(&mut g, Touchy::Telephone);
    assert_eq!(words(&g).0, "LIFT IT");
    g.rings(s);
    let heard = waits(&mut g, 5.5);
    assert!((2..=4).contains(&played(&heard, Cue::Phone)), "{}", played(&heard, Cue::Phone));
    assert_eq!(words(&g), ("ANSWER IT".into(), None));
    let mut heard = presses(&mut g, false);
    assert_eq!(words(&g).0, "HANG UP");
    heard.append(&mut waits(&mut g, SAYS * 2.5));
    let lines = said(&heard);
    assert!(CALLS.iter().any(|c| c.iter().all(|w| lines.iter().filter(|l| l.as_str() == *w).count() == 1)), "{lines:?}");
    assert_eq!(played(&heard, Cue::Phone), 0, "it still rings");
    // They have said it all, and it is a telephone again.
    waits(&mut g, SAYS * 2.0);
    assert_eq!(words(&g).0, "LIFT IT");
    // Nobody comes: it stops by itself. Hung up on: they are gone.
    g.rings(s);
    waits(&mut g, 17.0);
    assert!(!g.touch_state(s).on);
    g.rings(s);
    waits(&mut g, 0.5);
    presses(&mut g, false);
    presses(&mut g, false);
    assert!(!g.touch_state(s).on);
    let lines = said(&waits(&mut g, SAYS * 3.0));
    assert!(!CALLS.iter().flatten().any(|w| lines.iter().any(|l| l == w)), "{lines:?}");
}

#[test]
fn now_and_then_one_rings_near_somebody() {
    let mut g = game(44);
    before(&mut g, Touchy::Telephone);
    g.move_to(g.hero.at);
    let mut rang = false;
    for _ in 0..40 { calms(&mut g); if g.somebody_rings() { rang = true; break } waits(&mut g, 0.1); }
    let near = g.touches.iter().any(|(k, s)| s.on && s.turn == RINGING && g.touch(*k).is_some_and(|t| t.aim().distance(g.hero.at) < 23.0));
    // Right before the only one nobody is startled by it: then there is none.
    let any = g.touches_near(g.hero.at, 22.0).iter().any(|(_, t)| matches!(t.what, Touchy::Telephone | Touchy::PhoneBox) && t.aim().distance(g.hero.at) > 3.0);
    assert_eq!((rang, near), (any, any));
}

/// Two in one room: what is on, on which channel, and what is said, at the same time.
#[test]
fn everybody_sees_the_same_programme() {
    let mut host = game(44);
    let mut hosting = Hosting::default();
    let life = Life::new("BO");
    let who = hosting.welcome(&mut host, &life).unwrap();
    let mut guest = Game::guest(host.places.world.seed, host.clock, who, life);
    let mut v = Visiting::default();
    let (s, t) = before(&mut host, Touchy::Television);
    let mut both = |host: &mut Game, guest: &mut Game, steps: usize| -> (Vec<String>, Vec<String>) {
        let mut heard = (Vec::new(), Vec::new());
        for _ in 0..steps {
            calms(host);
            // Side by side: two in one place step apart.
            guest.hero.at = host.hero.at + Vec3::X * 1.2;
            for (up, _) in v.after(guest) { hosting.hear(host, guest.me, up) }
            host.step(&coldstart::sim::Input::default());
            heard.0.append(&mut said(&std::mem::take(&mut host.news)));
            for (to, down, _) in hosting.after(host) { if to == guest.me { v.hear(guest, down) } }
            guest.step(&coldstart::sim::Input::default());
            heard.1.append(&mut said(&std::mem::take(&mut guest.news)));
        }
        heard
    };
    guest.places.chunk(s.0);
    both(&mut host, &mut guest, 10);
    host.ask(Ask::Touch { chunk: s.0, n: s.1, how: How::Tap, way: Vec2::Y });
    both(&mut host, &mut guest, 30);
    // The one who visits turns to another.
    let was = host.touch_state(s).turn;
    guest.ask(Ask::Touch { chunk: s.0, n: s.1, how: How::Other, way: Vec2::Y });
    both(&mut host, &mut guest, 30);
    assert_ne!(host.touch_state(s).turn, was);
    for _ in 0..Show::ALL.len() {
        assert_eq!((host.touch_state(s).on, host.touch_state(s).turn), (guest.touch_state(s).on, guest.touch_state(s).turn));
        let show = Show::on(host.touch_state(s).turn);
        let (a, b) = both(&mut host, &mut guest, (LINE * 60.0) as usize * 3);
        let of = |all: Vec<String>| -> Vec<String> { all.into_iter().filter(|l| show.lines().contains(&l.as_str())).collect() };
        let (a, b) = (of(a), of(b));
        // One of them may be a moment behind.
        assert!(a.len().abs_diff(b.len()) <= 1 && a.iter().filter(|l| b.contains(l)).count() + 1 >= a.len(), "{show:?}: {a:?} and {b:?}");
        guest.ask(Ask::Touch { chunk: s.0, n: s.1, how: How::Other, way: Vec2::Y });
        both(&mut host, &mut guest, 30);
    }
    assert!(t.foot.distance(host.hero.at) < 6.0, "{} m off, at {} for {}: {:?}", t.foot.distance(host.hero.at), host.hero.at, t.foot, host.hero.down);
}

#[test]
fn two_sit_on_one_sofa_and_neither_in_the_other() {
    let mut g = game(44);
    let all: Vec<_> = all_near(&mut g, IVec2::ZERO, 6).into_iter().filter(|(_, t)| t.what == Touchy::Sofa).collect();
    assert!(all.len() > 6);
    let mut sat = 0;
    for (s, t) in all.iter().filter(|(_, t)| !t.twin).take(20) {
        let twin = (s.0, s.1 + 1);
        let other = g.touch(twin).expect("a sofa has two halves");
        assert!(other.what == Touchy::Sofa && other.twin && (other.foot.distance(t.foot) - 0.84).abs() < 0.01);
        if !stands_before(&mut g, *s) { continue }
        presses(&mut g, false);
        let one: Vec3 = g.hero.at;
        assert!(g.hero.perch.is_some_and(|p| p.spot == *s), "sat down elsewhere");
        if !stands_before(&mut g, twin) { continue }
        presses(&mut g, false);
        assert!(g.hero.perch.is_some_and(|p| p.spot == twin));
        assert!((g.hero.at.distance(one) - 0.84).abs() < 0.05);
        sat += 1;
    }
    assert!(sat > 2, "{sat}");
}
