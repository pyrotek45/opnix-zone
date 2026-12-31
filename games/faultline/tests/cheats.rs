//! What a player might try that the rules should not allow: orders sent twice, orders for others'
//! things, nonsense, looking through the dark, and getting something for nothing.

use faultline::{
    data::{Kind, People, Skill, Study, TICKS},
    land::Land,
    maps,
    rules::Mode,
    world::{CRATE_ORE, Cmd, Event, Seat, Want, World},
};
use glam::Vec2;
use oz_core::rng::Rng;
use std::sync::Arc;

/// Two peoples on an empty field, rich and learned.
fn field(a: People, b: People) -> World {
    let mut land = Land::blank(64, 48);
    land.starts = vec![(9, 24), (55, 24)];
    let seat = |people, n: u8| Some(Seat { people, team: n, start: n, bot: None });
    let mut w = World::new(Arc::new(land), &[seat(a, 0), seat(b, 1)], 3, Mode::Battle);
    for p in 0..2 {
        (w.players[p].ore, w.players[p].flux) = (2000, 2000);
        Study::ALL.iter().for_each(|s| w.players[p].studies[*s as usize] = 1);
    }
    w
}

fn put(w: &mut World, k: Kind, owner: u8, x: f32, y: f32) -> u32 {
    let b = w.add(k, owner, Vec2::new(x, y));
    b.energy = k.def().energy;
    b.id
}

fn run(w: &mut World, seconds: f32) {
    (0..(seconds * TICKS as f32) as u32).for_each(|_| w.step(Vec::new()));
}

#[test]
fn giving_up_a_building_twice_pays_once() {
    let mut w = field(People::Lattice, People::Anvil);
    let id = put(&mut w, Kind::Node, 0, 20.0, 24.0);
    w.get_mut(id).unwrap().built = 0.5;
    let before = w.players[0].ore;
    w.step(vec![(0, Cmd::Cancel { id, job: None }); 5]);
    assert_eq!(w.players[0].ore - before, w.cost(Kind::Node).0 * 3 / 4);
}

#[test]
fn an_egg_given_up_twice_pays_once_and_gives_back_who_was_in_it() {
    let mut w = field(People::Bloom, People::Anvil);
    put(&mut w, Kind::Vat, 0, 14.0, 24.0);
    let one = put(&mut w, Kind::Skitter, 0, 20.0, 24.0);
    // Named three times and told twice, it still is one skitter.
    w.step(vec![(0, Cmd::Make { from: vec![one, one, one], kind: Kind::Popper }); 2]);
    let eggs: Vec<u32> = w.mine(0).filter(|b| b.kind == Kind::Egg).map(|b| b.id).collect();
    assert_eq!(eggs.len(), 1);
    assert_eq!(w.count(0, Kind::Skitter), 0);
    let before = w.players[0].ore;
    w.step(vec![(0, Cmd::Cancel { id: eggs[0], job: None }); 4]);
    assert!(w.players[0].ore - before <= w.cost(Kind::Popper).0);
    assert_eq!((w.count(0, Kind::Skitter), w.count(0, Kind::Egg)), (1, 0));
}

#[test]
fn the_dark_keeps_its_secrets() {
    let mut w = field(People::Lattice, People::Anvil);
    let far = Vec2::new(40.0, 10.0);
    // Somebody was there once, and the other has built since.
    w.sight[0].iter_mut().for_each(|s| *s = 1);
    let hidden = put(&mut w, Kind::Hab, 1, far.x, far.y);
    let spot = (far.x as u16, far.y as u16);
    assert_eq!(w.obstacle(0, Kind::Node, spot), None, "holding a building over the dark shows what is there");
    // A builder who gets there finds out, and builds next to it.
    let mote = w.mine(0).find(|b| b.kind == Kind::Mote).unwrap().id;
    let before = w.players[0].ore;
    w.get_mut(mote).unwrap().at = far + Vec2::new(-4.0, 0.0);
    w.step(vec![(0, Cmd::Build { units: vec![mote], kind: Kind::Node, at: spot, queue: false })]);
    run(&mut w, 5.0);
    assert_eq!((w.count(0, Kind::Node), w.players[0].ore), (1, before - w.cost(Kind::Node).0));
    assert!(w.mine(0).all(|b| b.kind != Kind::Node || b.at.distance(w.get(hidden).unwrap().at) >= 2.0));
    // Nor does a spell find its way to someone unseen.
    let song = put(&mut w, Kind::Chorus, 0, 20.0, 40.0);
    let target = put(&mut w, Kind::Pike, 1, 50.0, 40.0);
    w.get_mut(hidden).unwrap().hp = 1.0;
    w.step(vec![(0, Cmd::Cast { units: vec![song], skill: Skill::Storm, at: Vec2::new(20.5, 40.0), who: target, queue: false })]);
    run(&mut w, 1.0);
    assert!(w.get(song).unwrap().at.x < 22.0, "it walks after someone nobody sees");
    // A buried burr is not given away by where a unit cannot be projected.
    put(&mut w, Kind::Node, 0, 25.0, 24.0);
    put(&mut w, Kind::Gate, 0, 22.0, 20.0);
    run(&mut w, 0.5);
    let burr = put(&mut w, Kind::Burr, 1, 28.0, 24.0);
    w.get_mut(burr).unwrap().stance = faultline::world::Stance::Dug;
    assert_eq!(w.can_project(0, Kind::Sentinel, Vec2::new(28.0, 24.0)), None);
}

#[test]
fn discord_on_discord_is_no_worse_than_one() {
    let left = |casters: usize| {
        let mut w = field(People::Lattice, People::Anvil);
        let titan = put(&mut w, Kind::Titan, 1, 40.0, 24.0);
        let songs: Vec<u32> = (0..casters).map(|i| put(&mut w, Kind::Chorus, 0, 34.0, 22.0 + i as f32)).collect();
        w.open = true;
        w.step(songs.iter().map(|s| (0, Cmd::Cast { units: vec![*s], skill: Skill::Storm, at: Vec2::new(40.0, 24.0), who: 0, queue: false })).chain([(1, Cmd::Order { units: vec![titan], want: Want::Hold, queue: false })]).collect());
        w.players[0].team = 1;
        run(&mut w, 4.0);
        w.get(titan).unwrap().hp
    };
    assert!(left(1) < Kind::Titan.def().hp - 60.0);
    assert!((left(1) - left(3)).abs() < 6.0, "{} {}", left(1), left(3));
}

#[test]
fn mending_costs_ore_however_it_is_clicked() {
    let mut w = field(People::Anvil, People::Bloom);
    let hab = put(&mut w, Kind::Hab, 0, 20.0, 24.0);
    let rivet = put(&mut w, Kind::Rivet, 0, 18.2, 24.0);
    w.get_mut(hab).unwrap().hp = 100.0;
    run(&mut w, 0.2);
    let (before, mined) = (w.players[0].ore, w.players[0].tale.mined);
    for _ in 0..60 {
        w.step(vec![(0, Cmd::Order { units: vec![rivet], want: Want::Smart(hab), queue: false })]);
        run(&mut w, 0.25);
    }
    let healed = w.get(hab).unwrap().hp - 100.0;
    let paid = before as f32 - w.players[0].ore as f32 + (w.players[0].tale.mined - mined) as f32;
    assert!(healed > 50.0 && paid >= 100.0 * 0.25 * healed / w.full(Kind::Hab) * 0.8, "mended {healed} for {paid}");
}

#[test]
fn who_has_lost_has_nobody_left_in_a_transport() {
    let mut w = field(People::Anvil, People::Bloom);
    let hook = put(&mut w, Kind::Skyhook, 0, 20.0, 10.0);
    let pike = put(&mut w, Kind::Pike, 0, 21.0, 10.0);
    w.step(vec![(0, Cmd::Cast { units: vec![hook], skill: Skill::Load, at: Vec2::ZERO, who: pike, queue: false })]);
    run(&mut w, 3.0);
    assert_eq!(w.get(hook).unwrap().cargo.len(), 1);
    w.step(vec![(0, Cmd::GiveUp)]);
    run(&mut w, 0.2);
    assert_eq!(w.mine(0).count(), 0);
}

#[test]
fn a_hut_in_a_corner_does_not_draw_out_a_lost_battle() {
    let mut w = field(People::Anvil, People::Bloom);
    let hut = put(&mut w, Kind::Hab, 0, 32.0, 4.0);
    let own: Vec<u32> = w.mine(0).filter(|b| b.id != hut).map(|b| b.id).collect();
    own.into_iter().for_each(|id| w.get_mut(id).unwrap().hp = 0.0);
    run(&mut w, 60.0);
    assert!(!w.sees(1, w.get(hut).unwrap()));
    run(&mut w, 40.0);
    assert!(w.sees(1, w.get(hut).unwrap()));
}

#[test]
fn giving_up_a_finished_shell_is_no_business() {
    let mut w = field(People::Anvil, People::Lattice);
    let id = put(&mut w, Kind::Armory, 0, 20.0, 24.0);
    w.get_mut(id).unwrap().built = 0.99;
    w.step(vec![(0, Cmd::Cancel { id, job: None })]);
    run(&mut w, 1.0);
    assert_eq!(w.bodies.iter().filter(|b| b.kind == Kind::Wreck).count(), 0, "three quarters back and the scrap too");
}

#[test]
fn friends_who_share_do_not_lend_what_they_have_learned_or_grown() {
    let mut land = Land::blank(64, 48);
    land.starts = vec![(9, 24), (55, 24), (55, 10)];
    let seat = |people, team, n: u8| Some(Seat { people, team, start: n, bot: None });
    let mut w = World::new(Arc::new(land), &[seat(People::Bloom, 0, 0), seat(People::Bloom, 0, 1), seat(People::Anvil, 1, 2)], 3, Mode::Battle);
    w.players[1].shares = true;
    w.players[0].studies[Study::Burrow as usize] = 1;
    (w.players[0].ore, w.players[0].flux) = (1000, 1000);
    put(&mut w, Kind::Vat, 0, 14.0, 24.0);
    let (mine, theirs) = (put(&mut w, Kind::Skitter, 0, 25.0, 24.0), put(&mut w, Kind::Skitter, 1, 26.0, 24.0));
    w.step(vec![(0, Cmd::Cast { units: vec![mine, theirs], skill: Skill::Dig, at: Vec2::ZERO, who: 0, queue: false })]);
    run(&mut w, 2.0);
    assert!(w.get(mine).unwrap().dug() && !w.get(theirs).unwrap().dug());
    let (a, b) = (put(&mut w, Kind::Skitter, 0, 25.0, 30.0), put(&mut w, Kind::Skitter, 1, 26.0, 30.0));
    w.step(vec![(0, Cmd::Make { from: vec![a, b], kind: Kind::Popper }); 2]);
    assert_eq!((w.count(0, Kind::Egg), w.count(1, Kind::Egg), w.count(1, Kind::Skitter)), (1, 0, 2));
}

#[test]
fn a_thornback_does_not_teach_the_others_to_dig() {
    let mut w = field(People::Bloom, People::Anvil);
    w.players[0].studies[Study::Burrow as usize] = 0;
    let (thorn, skitter) = (put(&mut w, Kind::Thornback, 0, 25.0, 24.0), put(&mut w, Kind::Skitter, 0, 27.0, 24.0));
    w.step(vec![(0, Cmd::Cast { units: vec![thorn, skitter], skill: Skill::Dig, at: Vec2::ZERO, who: 0, queue: false })]);
    run(&mut w, 2.5);
    assert!(w.get(thorn).unwrap().dug() && !w.get(skitter).unwrap().dug());
    // And a click on the ground gets nobody up quicker than the button does.
    w.step(vec![(0, Cmd::Order { units: vec![thorn], want: Want::Move(Vec2::new(30.0, 24.0)), queue: false })]);
    let mut ticks = 0;
    while w.get(thorn).unwrap().at.distance(Vec2::new(25.0, 24.0)) < 0.1 && ticks < 100 {
        w.step(Vec::new());
        ticks += 1;
    }
    assert!(ticks as f32 >= 1.4 * 0.8 * TICKS as f32 - 1.0, "up after {ticks} ticks");
}

#[test]
fn a_gun_that_is_dug_in_shoots_at_whom_it_is_told_to() {
    let mut w = field(People::Anvil, People::Lattice);
    let gun = put(&mut w, Kind::Howitzer, 0, 20.0, 24.0);
    w.step(vec![(0, Cmd::Cast { units: vec![gun], skill: Skill::Dig, at: Vec2::ZERO, who: 0, queue: false })]);
    run(&mut w, 3.0);
    let (_near, far) = (put(&mut w, Kind::Maul, 1, 26.0, 24.0), put(&mut w, Kind::Beamer, 1, 28.0, 31.0));
    for b in w.bodies.iter_mut().filter(|b| b.kind == Kind::Maul) {
        b.kind = Kind::Node;
    }
    put(&mut w, Kind::Pike, 0, 23.0, 30.0);
    w.step(vec![(0, Cmd::Order { units: vec![gun], want: Want::Strike(far), queue: false })]);
    run(&mut w, 0.5);
    assert_eq!(w.get(gun).unwrap().target, far);
}

#[test]
fn a_nurse_mends_only_friends_of_flesh() {
    let mut w = field(People::Bloom, People::Bloom);
    let nurse = put(&mut w, Kind::Nurse, 0, 20.0, 24.0);
    let (foe, whole) = (put(&mut w, Kind::Behemoth, 1, 22.0, 24.0), put(&mut w, Kind::Barb, 0, 20.0, 26.0));
    w.get_mut(foe).unwrap().hp = 100.0;
    for who in [foe, whole] {
        w.step(vec![(0, Cmd::Cast { units: vec![nurse], skill: Skill::Mend, at: Vec2::ZERO, who, queue: false })]);
        assert!(w.events.iter().any(|e| matches!(e, Event::Cannot { player: 0, .. })));
    }
    run(&mut w, 0.5);
    assert!(w.get(foe).is_none_or(|b| b.hp <= 101.0));
    assert!(w.get(nurse).unwrap().energy >= Kind::Nurse.def().energy - 1.0);
}

#[test]
fn a_headquarters_on_its_way_through_the_dark_hides_nobody() {
    let mut w = field(People::Anvil, People::Lattice);
    let hq = w.mine(0).find(|b| b.kind == Kind::Foundry).unwrap().id;
    w.step(vec![(0, Cmd::Cast { units: vec![hq], skill: Skill::Uproot, at: Vec2::ZERO, who: 0, queue: false })]);
    run(&mut w, 100.0);
    assert!(w.get(hq).unwrap().walks());
    let b = w.get(hq).unwrap();
    assert!(w.sees(1, b), "it can walk about for ever and nobody finds it");
}

#[test]
fn a_battle_in_which_nothing_happens_any_more_is_a_draw() {
    let mut w = field(People::Anvil, People::Lattice);
    let gone: Vec<u32> = w.bodies.iter().filter(|b| b.kind.is_worker()).map(|b| b.id).collect();
    for id in gone {
        w.get_mut(id).unwrap().hp = 0.0;
    }
    run(&mut w, 230.0);
    assert_eq!(w.over, None);
    run(&mut w, 20.0);
    assert_eq!(w.over, Some(faultline::rules::DRAW));
}

#[test]
fn nobody_is_set_down_inside_a_wall() {
    let mut w = field(People::Anvil, People::Lattice);
    let at = Vec2::new(30.0, 24.0);
    let hook = put(&mut w, Kind::Skyhook, 0, at.x, at.y);
    let pike = put(&mut w, Kind::Pike, 0, 30.5, 24.0);
    w.step(vec![(0, Cmd::Cast { units: vec![hook], skill: Skill::Load, at, who: pike, queue: false })]);
    run(&mut w, 3.0);
    assert_eq!(w.get(hook).unwrap().cargo.len(), 1);
    // All around it is built up.
    for y in -3..=3 {
        for x in -3..=3 {
            put(&mut w, Kind::Hab, 1, 30.0 + x as f32 * 2.0, 24.0 + y as f32 * 2.0);
        }
    }
    run(&mut w, 0.2);
    w.step(vec![(0, Cmd::Cast { units: vec![hook], skill: Skill::Unload, at, who: 0, queue: false })]);
    run(&mut w, 1.0);
    assert_eq!(w.get(hook).unwrap().cargo.len(), 1, "it came out on the other side of the wall");
}

#[test]
fn a_builder_starts_from_wherever_it_comes() {
    // From everywhere around, a little to this side and that: off a corner it once stood for ever.
    for people in People::ALL {
        for n in 0..48 {
            let mut w = field(people, People::Anvil);
            let hub = Vec2::new(24.0, 30.0);
            if people == People::Lattice {
                put(&mut w, Kind::Node, 0, 24.0, 35.0);
            }
            if people == People::Gale {
                put(&mut w, Kind::Mast, 0, 24.0, 35.0);
            }
            let (way, far) = (Vec2::from_angle(n as f32 * 0.7), 1.5 + (n % 7) as f32 * 0.11);
            let id = put(&mut w, people.worker(), 0, hub.x + way.x * far, hub.y + way.y * far);
            let kind = people.feeder();
            run(&mut w, 1.0);
            for tick in 0..50 {
                w.growth.fill((people == People::Bloom) as u8);
                w.step(if tick == 0 { vec![(0, Cmd::Build { units: vec![id], kind, at: (24, 30), queue: false })] } else { Vec::new() });
            }
            assert!(w.mine(0).any(|b| b.kind == kind && b.at.distance(hub) < 1.0), "{people:?} from {way} {far}");
        }
    }
}

#[test]
fn guns_in_someone_elses_base_need_a_house_there() {
    let mut w = field(People::Anvil, People::Lattice);
    w.sight[0].fill(1);
    put(&mut w, Kind::Muster, 0, 14.0, 34.0);
    assert_eq!(w.obstacle(0, Kind::Sentry, (16, 40)), None);
    assert!(w.obstacle(0, Kind::Sentry, (46, 24)).is_some());
    put(&mut w, Kind::Shop, 0, 44.0, 34.0);
    run(&mut w, 0.1);
    w.sight[0].fill(1);
    assert_eq!(w.obstacle(0, Kind::Sentry, (46, 26)), None);
}

#[test]
fn idle_friends_help_and_those_who_hold_do_not() {
    let mut w = field(People::Anvil, People::Anvil);
    w.open = true;
    put(&mut w, Kind::Foundry, 0, 9.5, 24.5);
    put(&mut w, Kind::Foundry, 1, 54.5, 24.5);
    // The gun reaches the first of them only; the others stand too far back to see to it themselves.
    let gun = put(&mut w, Kind::Longbore, 1, 38.0, 24.0);
    put(&mut w, Kind::Bulwark, 0, 32.5, 24.0);
    let idle = put(&mut w, Kind::Bulwark, 0, 29.0, 23.0);
    let holds = put(&mut w, Kind::Bulwark, 0, 29.0, 26.0);
    w.step(vec![(0, Cmd::Order { units: vec![holds], want: Want::Hold, queue: false }), (1, Cmd::Order { units: vec![gun], want: Want::Hold, queue: false })]);
    let (a, b) = (w.get(idle).unwrap().at, w.get(holds).unwrap().at);
    run(&mut w, 2.0);
    assert!(w.get(idle).unwrap().at.distance(a) > 1.0, "it let its friend be shot");
    assert!(w.get(holds).unwrap().at.distance(b) < 0.3, "it was told to hold");
}

#[test]
fn who_is_dug_in_and_sent_to_fight_shoots_before_getting_up() {
    let mut w = field(People::Bloom, People::Anvil);
    w.open = true;
    put(&mut w, Kind::Hive, 0, 9.5, 24.5);
    put(&mut w, Kind::Foundry, 1, 54.5, 24.5);
    let id = put(&mut w, Kind::Thornback, 0, 30.0, 24.0);
    let prey = put(&mut w, Kind::Titan, 1, 36.0, 24.0);
    w.step(vec![(0, Cmd::Cast { units: vec![id], skill: Skill::Dig, at: Vec2::ZERO, who: 0, queue: false })]);
    run(&mut w, 2.0);
    let before = w.get(prey).unwrap().hp;
    for _ in 0..6 {
        // (A bot says so again and again.)
        w.step(vec![(0, Cmd::Order { units: vec![id], want: Want::Fight(Vec2::new(50.0, 24.0)), queue: false })]);
        run(&mut w, 0.5);
    }
    assert!(w.get(id).is_none_or(|b| b.dug()), "it got up in front of its prey");
    assert!(w.get(prey).unwrap().hp < before, "it never fired");
}

#[test]
fn the_dead_pay_once() {
    let mut w = field(People::Toll, People::Anvil);
    let id = put(&mut w, Kind::Belfry, 0, 14.5, 24.5);
    w.players[0].fallen = 4;
    let before = w.players[0].ore;
    let tithe = (0, Cmd::Cast { units: vec![id], skill: Skill::Tithe, at: Vec2::ZERO, who: 0, queue: false });
    w.step(vec![tithe.clone()]);
    let first = w.players[0].ore - before;
    w.step(vec![tithe]);
    assert!(w.players[0].ore - before - first < first, "the same dead paid twice");
}

#[test]
fn who_got_up_once_stays_down() {
    let mut w = field(People::Toll, People::Anvil);
    put(&mut w, Kind::Belfry, 0, 9.5, 24.5);
    put(&mut w, Kind::Foundry, 1, 54.5, 24.5);
    let id = put(&mut w, Kind::Watchman, 0, 30.0, 24.0);
    let mut fell = 0;
    let mut one = id;
    for _ in 0..4 {
        let Some(b) = w.get_mut(one) else { break };
        b.hp = 0.0;
        fell += 1;
        run(&mut w, 12.0);
        let Some(b) = w.mine(0).find(|b| b.kind == Kind::Watchman && b.alive()) else { break };
        one = b.id;
    }
    assert_eq!(fell, 2);
    assert_eq!(w.count(0, Kind::Cinder), 0);
}

#[test]
fn nobody_huge_ours_or_unseen_is_hooked() {
    let mut w = field(People::Toll, People::Anvil);
    put(&mut w, Kind::Belfry, 0, 9.5, 24.5);
    put(&mut w, Kind::Foundry, 1, 54.5, 24.5);
    let hook = put(&mut w, Kind::Gallows, 0, 26.0, 24.0);
    let (huge, friend, far) = (put(&mut w, Kind::Titan, 1, 31.0, 24.0), put(&mut w, Kind::Hound, 0, 28.0, 27.0), put(&mut w, Kind::Pike, 1, 50.0, 40.0));
    for who in [huge, friend, far, 9999] {
        let was = w.get(who).map(|b| b.at);
        w.step(vec![(0, Cmd::Cast { units: vec![hook], skill: Skill::Hook, at: Vec2::ZERO, who, queue: false })]);
        w.step(Vec::new());
        if let (Some(was), Some(b)) = (was, w.get(who)) {
            assert!(b.at.distance(was) < 0.6, "{who} was pulled");
        }
    }
}

#[test]
fn trading_places_puts_nobody_into_a_wall() {
    let mut w = field(People::Lattice, People::Anvil);
    w.open = true;
    put(&mut w, Kind::Core, 0, 9.5, 24.5);
    put(&mut w, Kind::Foundry, 1, 54.5, 24.5);
    let one = put(&mut w, Kind::Parallax, 0, 30.0, 24.0);
    let bird = put(&mut w, Kind::Kestrel, 1, 34.0, 24.0);
    w.step(vec![(0, Cmd::Cast { units: vec![one], skill: Skill::Trade, at: Vec2::ZERO, who: bird, queue: false })]);
    run(&mut w, 1.0);
    let at = w.get(one).unwrap().at;
    assert!(w.paths.0.free_at(at), "it stands in something at {at}");
}

#[test]
fn a_house_of_the_gale_needs_a_rope_and_costs_once() {
    let mut w = field(People::Gale, People::Anvil);
    put(&mut w, Kind::Anchorage, 0, 9.5, 24.5);
    put(&mut w, Kind::Mast, 0, 10.0, 32.0);
    let hand = put(&mut w, Kind::Rigger, 0, 14.0, 24.0);
    let before = w.players[0].ore;
    // Far from every mast there is no house, whoever asks how often.
    let build = |at| (0, Cmd::Build { units: vec![hand], kind: Kind::Deck, at, queue: false });
    w.step(vec![build((45, 24)); 3]);
    run(&mut w, 1.0);
    assert_eq!((w.count(0, Kind::Deck), w.players[0].ore), (0, before));
    w.step(vec![build((18, 24)); 3]);
    run(&mut w, 1.0);
    assert_eq!((w.count(0, Kind::Deck), before - w.players[0].ore), (1, w.cost(Kind::Deck).0));
}

/// A whirlwind goes after whom its owner sees, and does not give the hidden away.
#[test]
fn a_squall_does_not_smell_the_hidden() {
    let mut w = field(People::Gale, People::Lattice);
    let horn = put(&mut w, Kind::Foghorn, 0, 26.0, 24.0);
    let shade = put(&mut w, Kind::Shade, 1, 33.0, 24.0);
    w.step(vec![(1, Cmd::Order { units: vec![shade], want: Want::Hold, queue: false })]);
    let whole = w.get(shade).map(|b| b.hp + b.shield);
    w.step(vec![(0, Cmd::Cast { units: vec![horn], skill: Skill::Squall, at: Vec2::new(29.0, 24.0), who: 0, queue: false })]);
    run(&mut w, 1.0);
    assert!(!w.zones.is_empty(), "there is no whirlwind");
    run(&mut w, 6.0);
    assert_eq!(w.get(shade).map(|b| b.hp + b.shield), whole);
}

/// Whoever has eaten themselves large is not cut down to size by a nurse.
#[test]
fn a_graft_never_costs_health() {
    let mut w = field(People::Bloom, People::Anvil);
    let nurse = put(&mut w, Kind::Nurse, 0, 26.0, 24.0);
    let glutton = put(&mut w, Kind::Glutton, 0, 28.0, 24.0);
    let b = w.get_mut(glutton).unwrap();
    b.kills = 8;
    b.hp = 420.0;
    w.step(vec![(0, Cmd::Cast { units: vec![nurse], skill: Skill::Mend, at: Vec2::ZERO, who: glutton, queue: false })]);
    run(&mut w, 1.0);
    assert!(w.get(glutton).unwrap().hp > 500.0, "{}", w.get(glutton).unwrap().hp);
}

/// Nets and tusks do nothing to the feet of a bulwark, and all to those of a pike.
#[test]
fn the_steady_are_not_slowed() {
    for (kind, slowed) in [(Kind::Bulwark, false), (Kind::Wrecker, false), (Kind::Pike, true)] {
        let mut w = field(People::Gale, People::Anvil);
        put(&mut w, Kind::Bola, 0, 28.0, 24.0);
        let who = put(&mut w, kind, 1, 31.0, 24.0);
        w.step(vec![(1, Cmd::Order { units: vec![who], want: Want::Hold, queue: false })]);
        let mut was = false;
        for _ in 0..60 {
            w.step(Vec::new());
            was |= w.get(who).is_some_and(|b| b.chill > 0);
        }
        assert_eq!(was, slowed, "{kind:?}");
    }
}

/// A dome stings enemies who wade into it and nobody else, and two are no worse than one.
#[test]
fn a_dome_stings_only_enemies() {
    let lost = |domes: usize, owner: u8| {
        let mut w = field(People::Lattice, People::Lattice);
        let who = put(&mut w, Kind::Behemoth, owner, 31.0, 24.0);
        w.step(vec![(owner, Cmd::Order { units: vec![who], want: Want::Hold, queue: false })]);
        for n in 0..domes {
            let warden = put(&mut w, Kind::Warden, 0, 23.0, 22.0 + n as f32);
            w.step(vec![(0, Cmd::Cast { units: vec![warden], skill: Skill::Barrier, at: Vec2::new(31.0, 24.0), who: 0, queue: false })]);
            run(&mut w, 1.0);
            // (It would shoot, too.)
            w.get_mut(warden).unwrap().hp = 0.0;
        }
        assert_eq!(w.zones.len(), domes);
        let whole = w.get(who).unwrap().hp;
        run(&mut w, 5.0);
        whole - w.get(who).unwrap().hp
    };
    let (none, one, two) = (lost(0, 1), lost(1, 1), lost(2, 1));
    assert!(one > none + 10.0, "{none} {one}");
    assert!((one - two).abs() < 4.0, "{one} {two}");
    assert_eq!(lost(1, 0), 0.0);
}

/// A crowd sent to a place that is walled in settles down before it instead of dancing there for ever.
#[test]
fn who_cannot_get_nearer_has_arrived() {
    let mut w = field(People::Anvil, People::Lattice);
    let goal = Vec2::new(36.0, 24.0);
    for (x, y) in [(-2, -2), (0, -2), (2, -2), (-2, 0), (2, 0), (-2, 2), (0, 2), (2, 2)] {
        put(&mut w, Kind::Hab, 0, goal.x + x as f32, goal.y + y as f32);
    }
    let crowd: Vec<u32> = (0..14).map(|i| put(&mut w, Kind::Pike, 0, 26.0 + (i % 4) as f32, 22.0 + (i / 4) as f32)).collect();
    w.step(vec![(0, Cmd::Order { units: crowd.clone(), want: Want::Move(goal), queue: false })]);
    run(&mut w, 30.0);
    let going = crowd.iter().filter_map(|i| w.get(*i)).filter(|b| !b.orders.is_empty()).count();
    let who: Vec<String> = crowd.iter().filter_map(|i| w.get(*i)).filter(|b| !b.orders.is_empty()).map(|b| format!("{} {:?}", b.at, b.orders)).collect();
    assert_eq!(going, 0, "they are still on their way: {who:#?}");
}

/// What everything of a player's has cost: nothing may make this grow but work.
fn wealth(w: &World, p: u8) -> (u32, u32) {
    let price = |k: Kind| {
        let mut sum = (k.def().ore as u32, k.def().flux as u32);
        // (Who has grown out of somebody has cost that too.)
        if let Some(was) = faultline::data::made_by(k).filter(|m| m.is_unit()) {
            sum = (sum.0 + was.def().ore as u32, sum.1 + was.def().flux as u32);
        }
        sum
    };
    let mut all = (w.players[p as usize].ore, w.players[p as usize].flux);
    let mut add = |(ore, flux): (u32, u32), n: u32| all = (all.0 + ore * n, all.1 + flux * n);
    for b in w.mine(p) {
        // (An egg is worth what is in it.)
        add(price(b.kind), (b.kind != Kind::Egg) as u32);
        b.cargo.iter().for_each(|c| add(price(c.kind), 1));
        for j in &b.queue {
            match j.task {
                faultline::world::Task::Make(k) => add(price(k), k.def().brood as u32),
                faultline::world::Task::Learn(s) => {
                    let c = w.cost_of(p, s);
                    add((c.0, c.1), 1);
                }
            }
        }
    }
    all
}

/// What was said and what came of it, short enough to read.
fn brief(w: &World, cmds: &[(u8, Cmd)]) -> String {
    let said: Vec<String> = cmds.iter().map(|(_, c)| format!("{c:?}").chars().rev().take(60).collect::<String>().chars().rev().collect()).collect();
    format!("{said:#?} {:?}", w.events.iter().filter(|e| !matches!(e, Event::Fired { .. } | Event::Landed { .. } | Event::Struck(_))).collect::<Vec<_>>())
}

/// Every order there is, thousands of them, sensible and not, from someone with no manners:
/// nothing breaks, nobody gets rich, and nobody moves what is not theirs.
#[test]
fn nonsense_and_hammering_get_nobody_anything() {
    for (seed, people) in [(1u64, People::Anvil), (2, People::Bloom), (3, People::Lattice), (4, People::Anvil), (5, People::Bloom), (6, People::Lattice), (7, People::Toll), (8, People::Gale), (9, People::Toll), (10, People::Gale)] {
        let mut rng = Rng::new(seed);
        let mut w = World::new(maps::all()[seed as usize % 3].land.clone(), &[Some(Seat { people, team: 0, start: 0, bot: None }), Some(Seat { people: People::Anvil, team: 1, start: 1, bot: None })], seed, Mode::Battle);
        (w.players[0].ore, w.players[0].flux) = (6000, 6000);
        let home = w.players[0].start;
        // Something of everything, to have something to do nonsense with.
        for (i, k) in Kind::ALL.iter().filter(|k| k.def().people == people && !k.is_brief()).enumerate() {
            let at = home + Vec2::new((i % 6) as f32 * 3.4 - 6.0, 6.0 + (i / 6) as f32 * 3.4);
            w.add(*k, 0, at).energy = k.def().energy;
        }
        let theirs: Vec<(u32, Vec2)> = w.mine(1).filter(|b| b.kind.is_building()).map(|b| (b.id, b.at)).collect();
        let foe_ore = w.players[1].ore;
        for _ in 0..TICKS * 100 {
            let ids: Vec<u32> = w.bodies.iter().filter(|b| b.owner == 0 || rng.chance(0.02)).map(|b| b.id).collect();
            let mut cmds = Vec::new();
            for _ in 0..rng.below(4) {
                let one = |rng: &mut Rng| if rng.chance(0.03) { rng.next_u64() as u32 } else { ids[rng.below(ids.len())] };
                let some = |rng: &mut Rng| { let id = one(rng); let mut v: Vec<u32> = (0..rng.below(6)).map(|_| one(rng)).collect(); v.extend([id, id]); v };
                let place = |rng: &mut Rng| match rng.below(30) { 0 => Vec2::NAN, 1 => Vec2::splat(f32::INFINITY), 2 => Vec2::splat(-1e9), _ => home + Vec2::new(rng.range(-12.0, 25.0), rng.range(-12.0, 25.0)) };
                let kind = |rng: &mut Rng| Kind::ALL[rng.below(Kind::ALL.len())];
                let spot = |rng: &mut Rng| if rng.chance(0.03) { (u16::MAX, u16::MAX) } else { ((home.x + rng.range(-9.0, 20.0)) as u16, (home.y + rng.range(-9.0, 20.0)) as u16) };
                const SKILLS: [Skill; 25] = [Skill::Redline, Skill::Dig, Skill::Blink, Skill::Barrier, Skill::Storm, Skill::Mend, Skill::Load, Skill::Unload, Skill::Detonate, Skill::Brood, Skill::Snare, Skill::Overdrive, Skill::Surge, Skill::Quicken, Skill::Uproot, Skill::Settle, Skill::Barter, Skill::Tithe, Skill::Hook, Skill::Gust, Skill::Mist, Skill::Squall, Skill::Echoes, Skill::Bind, Skill::Trade];
                let queue = rng.chance(0.3);
                let c = match rng.below(12) {
                    0 | 1 => Cmd::Order { units: some(&mut rng), want: match rng.below(7) { 0 => Want::Move(place(&mut rng)), 1 => Want::Fight(place(&mut rng)), 2 => Want::Smart(one(&mut rng)), 3 => Want::Line(place(&mut rng), place(&mut rng), queue), 4 => Want::Patrol(place(&mut rng)), 5 => Want::Hold, _ => Want::Strike(one(&mut rng)) }, queue },
                    2 | 3 => Cmd::Build { units: ids.clone(), kind: kind(&mut rng), at: spot(&mut rng), queue },
                    4 | 5 => Cmd::Make { from: if rng.chance(0.5) { ids.clone() } else { some(&mut rng) }, kind: kind(&mut rng) },
                    6 => Cmd::Learn { from: ids.clone(), study: Study::ALL[rng.below(Study::COUNT)] },
                    7 => Cmd::Project { kind: kind(&mut rng), at: place(&mut rng) },
                    8 => Cmd::Cancel { id: one(&mut rng), job: rng.chance(0.6).then(|| rng.below(6) as u8) },
                    9 => Cmd::Rally { from: some(&mut rng), at: place(&mut rng), on: one(&mut rng), queue: rng.chance(0.5) },
                    10 if rng.chance(0.1) => Cmd::Ping(Vec2::splat(f32::MAX)),
                    10 => Cmd::Gift { to: rng.below(8) as u8, ore: u32::MAX, flux: u32::MAX },
                    _ => Cmd::Cast { units: ids.clone(), skill: SKILLS[rng.below(SKILLS.len())], at: place(&mut rng), who: one(&mut rng), queue },
                };
                // (Hammered: the same again in the same moment.)
                for _ in 0..=rng.below(3) {
                    cmds.push((0, c.clone()));
                }
            }
            let (before, mined, wrecks) = (wealth(&w, 0), (w.players[0].tale.mined, w.players[0].tale.drawn), w.bodies.iter().filter(|b| b.kind == Kind::Wreck).map(|b| b.amount as u32).sum::<u32>());
            w.step(cmds.clone());
            let after = wealth(&w, 0);
            // (Crates from above, trade and tithe are paid with energy: at most this much each.)
            const TRADE: (u32, u32) = (190, 90);
            let paid = w.events.iter().filter(|e| matches!(e, Event::Crate(_))).count() as u32;
            let crates = paid * CRATE_ORE.max(TRADE.0);
            let earned = w.players[0].tale.mined - mined.0 + crates + 1;
            // (A wreck is cut up: at most what lay there.)
            assert!(after.0 <= before.0 + earned + wrecks.min(30), "seed {seed} tick {}: ore {} to {}: {}", w.tick, before.0, after.0, brief(&w, &cmds));
            assert!(after.1 <= before.1 + w.players[0].tale.drawn - mined.1 + paid * TRADE.1 + 1, "seed {seed} tick {}: flux {} to {}: {}", w.tick, before.1, after.1, brief(&w, &cmds));
            assert!(w.players[0].used <= w.players[0].room.max(w.players[0].used.min(faultline::world::CROWD)));
            assert!(w.bodies.iter().all(|b| b.at.is_finite() && b.hp.is_finite() && b.at.cmpge(Vec2::ZERO).all()), "somebody is nowhere");
        }
        assert_eq!(w.players[1].ore.max(foe_ore), w.players[1].ore);
        for (id, at) in theirs {
            assert!(w.get(id).is_none_or(|b| b.at == at));
        }
    }
}
