//! Delvers who play by themselves: they walk to what they want, dodge late or not at all,
//! and hit things. What they get through, and how, is what these tests are about.

mod common;

use common::Bot;
use glam::Vec2;
use hush::{
    data::{foes::Kind, regions, story::{Ending, Who}},
    sim::{dread::Stand, 
        Game, Input,
        foe::State,
        map::{Prop, toward},
        menu::{Tab, MenuInput, Page},
        save::Save,
    },
};

fn at(game: &Game, prop: Prop) -> Option<Vec2> {
    game.floor.find(|p| p == prop).map(|i| game.floor.props[i].at)
}

/// Goes through the talk that opens the game.
fn start(calling: u8, seed: u64) -> Game {
    let mut game = Game::new(Save::new("BOT", 0, calling, seed));
    for _ in 0..4000 {
        if !game.paused() {
            break;
        }
        game.step(&Input { menu: MenuInput { accept: true, ..MenuInput::default() }, ..Input::default() });
    }
    assert!(!game.paused());
    game
}

/// How many set out: a third of them get there at least, being no cleverer than they are.
const WALKS: u64 = 12;

#[test]
fn a_delver_walks_the_first_floors_and_comes_home_richer() {
    let mut got = 0;
    for seed in 1..=WALKS {
        let mut game = start(0, seed);
        let mut bot = Bot { dodge: Some(0.16), blows: 0, hurt: 0 };
        game.enter(1);
        // The lever first, when there is a gate, and then the stair.
        for prop in [Prop::Lever, Prop::Down] {
            let Some(to) = at(&game, prop) else { continue };
            assert!(bot.walk(&mut game, to, 400.0) || game.floor.number == 0, "seed {seed}: never got to {prop:?}, at {:?} of {to:?}, life {}", game.body.at, game.body.life);
            if game.floor.number == 0 {
                break;
            }
            // They come to the stair, and have to be stood up to.
            for _ in 0..60 * 240 {
                if prop == Prop::Lever || game.dread.stand == Stand::Won || game.in_town() {
                    break;
                }
                bot.step(&mut game, to, true);
            }
            if !game.in_town() && prop == Prop::Down {
                assert!(game.dread.stand == Stand::Won && bot.walk(&mut game, to, 20.0), "seed {seed}: {:?} at {:?}, {} about", game.dread.stand, game.body.at, game.foes.iter().filter(|f| f.awake()).count());
            }
            for _ in 0..200 {
                let input = Input { yaw: toward(to - game.body.at), act: true, ..Input::default() };
                game.step(&input);
                if prop == Prop::Lever || game.floor.number == 2 {
                    break;
                }
            }
        }
        got += u32::from(game.floor.number == 2);
        assert!(bot.blows > 5, "it never fought");
        assert!(game.save.gold >= 20 && game.save.lesson + game.save.level > 1);
    }
    assert!(got * 3 >= WALKS as u32, "only {got} of {WALKS} got down a floor");
}

/// A guardian, met at the level it is made for.
fn duel(kind: Kind, dodge: Option<f32>, floor: u16) -> (bool, f32, f32) {
    let mut save = Save::new("BOT", 0, 0, 5);
    save.level = regions::level(floor) as u32;
    save.mae_met = true;
    for t in &mut save.pack {
        t.tier = (regions::depth(floor) / 3) as u8;
    }
    let sum = save.sum();
    save.life = save.max_life(&sum);
    let mut game = Game::new(save);
    game.pages.clear();
    game.enter(floor);
    let i = game.foes.iter().position(|f| f.kind == kind).expect("it is on its floor");
    let middle = game.foes[i].at;
    let keep = game.foes[i].id;
    game.foes.retain(|f| f.id == keep);
    game.body.at = middle + Vec2::new(0.0, 6.0);
    let mut bot = Bot { dodge, blows: 0, hurt: 0 };
    let mut secs = 0.0;
    while secs < 400.0 {
        let Some(foe) = game.foes.iter().find(|f| f.id == keep) else { return (true, secs, game.body.life) };
        if game.pages.iter().any(|p| matches!(p.page, Page::MaeChoice | Page::EndChoice | Page::Say { .. })) && matches!(foe.state, State::Reel { t } if t > 100.0) {
            return (true, secs, game.body.life);
        }
        let to = foe.at;
        bot.step(&mut game, to, true);
        if game.dying.is_some() || game.floor.number != floor {
            return (false, secs, foe_life(&game, keep));
        }
        secs += 1.0 / 60.0;
    }
    (false, secs, foe_life(&game, keep))
}
fn foe_life(game: &Game, id: u32) -> f32 {
    game.foes.iter().find(|f| f.id == id).map_or(0.0, |f| f.life / f.max)
}

#[test]
fn guardians_fall_to_those_who_dodge_and_not_to_those_who_do_not() {
    let all: Vec<(usize, Kind)> = regions::REGIONS.iter().map(|r| r.lord).enumerate().collect();
    std::thread::scope(|scope| {
        let runs: Vec<_> = all.iter().map(|(r, kind)| scope.spawn(move || {
            let floor = regions::lords_floor(*r);
            (*kind, duel(*kind, Some(0.14), floor), duel(*kind, None, floor))
        })).collect();
        let mut won = 0;
        for run in runs {
            let (kind, good, bad) = run.join().unwrap();
            println!("{kind:?}: dodging {good:?}, not {bad:?}");
            assert!(!bad.0, "{kind:?} was beaten by someone who never dodged");
            won += u32::from(good.0);
        }
        assert!(won >= 5, "only {won} of 13 can be beaten by dodging");
    });
}

#[test]
fn every_page_can_be_opened_and_turned() {
    let mut game = start(3, 11);
    for who in [Who::Hesk, Who::Bram, Who::Merrin, Who::Odd, Who::Ness, Who::Olla] {
        game.open(Page::Talk(who));
        let rows = game.view().unwrap().rows.len();
        assert!(rows >= 2);
        for _ in 0..rows * 2 {
            game.step(&Input { menu: MenuInput { step: Some((0, 1)), ..MenuInput::default() }, ..Input::default() });
        }
        game.pages.clear();
    }
    game.open(Page::Book(Default::default()));
    for _ in 0..12 {
        for step in [(1, 0), (0, 1), (0, 1), (-1, 0), (0, -1)] {
            game.step(&Input { menu: MenuInput { step: Some(step), ..MenuInput::default() }, ..Input::default() });
            let v = game.view().unwrap();
            assert!(v.rows.is_empty() && v.nodes.is_empty() || v.at < v.rows.len().max(v.nodes.len()));
        }
        game.step(&Input { menu: MenuInput { accept: true, ..MenuInput::default() }, ..Input::default() });
        game.step(&Input { menu: MenuInput { tab: 1, ..MenuInput::default() }, ..Input::default() });
    }
    game.step(&Input { menu: MenuInput { back: true, ..MenuInput::default() }, ..Input::default() });
    assert!(!game.paused());
}

#[test]
fn the_book_is_three_parts_and_a_stick_gets_everywhere_in_it() {
    let press = |game: &mut Game, menu: MenuInput| game.step(&Input { menu, ..Input::default() });
    let step = |x, y| MenuInput { step: Some((x, y)), ..MenuInput::default() };
    let mut game = start(0, 3);
    game.save.points = 40;
    press(&mut game, MenuInput::default());
    game.step(&Input { pack: true, ..Input::default() });
    let mut seen = std::collections::HashSet::new();
    for part in 0..3 {
        let view = game.view().unwrap();
        assert_eq!((view.tab, view.tabs.len(), view.aside), (part, 3, true));
        for _ in 0..view.column.len() {
            seen.insert((part, game.view().unwrap().section));
            press(&mut game, step(0, 1));
        }
        assert_eq!(seen.iter().filter(|s| s.0 == part).count(), view.column.len());
        press(&mut game, MenuInput { tab: 1, ..MenuInput::default() });
    }
    // Every skill of every branch, from the one that is chosen on coming in, and out by going left.
    press(&mut game, MenuInput { tab: 1, ..MenuInput::default() });
    for branch in 0..7 {
        press(&mut game, MenuInput { section: Some(branch), ..MenuInput::default() });
        press(&mut game, step(1, 0));
        let from = game.view().unwrap();
        assert!(!from.aside && from.at / 8 == branch);
        let mut found = std::collections::HashSet::from([from.at]);
        let mut rng = oz_core::rng::Rng::new(branch as u64);
        for _ in 0..4000 {
            press(&mut game, step([(0, 1), (0, -1), (1, 0), (-1, 0)][rng.below(4)].0, 0));
            if !game.view().unwrap().aside && game.view().unwrap().at / 8 == branch {
                found.insert(game.view().unwrap().at);
            }
            press(&mut game, step(0, [1, -1][rng.below(2)]));
            if game.view().unwrap().aside {
                press(&mut game, step(1, 0));
            }
            let at = game.view().unwrap();
            if !at.aside && at.at / 8 == branch {
                found.insert(at.at);
            } else {
                press(&mut game, MenuInput { section: Some(branch), ..MenuInput::default() });
                press(&mut game, step(1, 0));
            }
        }
        assert_eq!(found.len(), 8, "branch {branch}: {found:?}");
        for _ in 0..6 {
            if !game.view().unwrap().aside {
                press(&mut game, step(-1, 0));
            }
        }
        assert!(game.view().unwrap().aside, "left is the way out");
    }
    press(&mut game, MenuInput { back: true, ..MenuInput::default() });
    assert!(!game.paused());
}

#[test]
fn the_pack_says_what_is_new_and_what_is_better() {
    let mut game = start(0, 3);
    let on = game.save.arm().unwrap().clone();
    for (id, tier) in [(9001, 6), (9002, 0)] {
        let mut t = on.clone();
        (t.id, t.tier, t.fresh, t.plus) = (id, tier, true, 0);
        game.save.pack.push(t);
    }
    let me = game.save.arm().unwrap().id;
    game.save.pack.iter_mut().find(|t| t.id == me).unwrap().tier = 3;
    game.open(Page::Book(Tab::Arms));
    let rows = game.view().unwrap().rows;
    assert!(rows.iter().any(|r| r.better == 1) && rows.iter().any(|r| r.better == -1));
    assert!(rows.iter().filter(|r| r.on).all(|r| r.better == 0), "what is on is not better than itself");
    // In from the list at the side, and down past all of them.
    game.step(&Input { menu: MenuInput { step: Some((1, 0)), ..MenuInput::default() }, ..Input::default() });
    for _ in 0..=rows.len() {
        game.step(&Input { menu: MenuInput { step: Some((0, 1)), ..MenuInput::default() }, ..Input::default() });
    }
    assert!(game.view().unwrap().rows.iter().all(|r| !r.fresh), "it was looked at");
}

#[test]
fn a_clean_dodge_and_a_perfect_block_give_an_opening() {
    let mut game = start(0, 3);
    game.enter(1);
    game.foes.truncate(1);
    let at = game.body.at + game.body.ahead() * 1.6;
    game.foes[0].at = at;
    game.foes[0].wake();
    let yaw = game.body.yaw;
    let harm = game.foes[0].harm;
    // Untouched.
    game.step(&Input { yaw, dodge: true, ..Input::default() });
    let life = game.body.life;
    game.take_blow(Some(0), harm, true, at, false);
    assert!(game.body.life == life && game.body.answer > 1.0);
    // Shield up just in time, and shield up too soon.
    for _ in 0..60 {
        game.step(&Input { yaw, ..Input::default() });
        game.foes[0].state = State::Rest { t: 1.0 };
    }
    game.body.answer = 0.0;
    game.step(&Input { yaw, block: true, ..Input::default() });
    let life = game.body.life;
    game.take_blow(Some(0), harm, false, game.body.at + game.body.ahead(), false);
    assert!(game.body.life == life && game.body.answer > 1.0);
    for _ in 0..40 {
        game.foes[0].state = State::Rest { t: 1.0 };
        game.step(&Input { yaw, block: true, ..Input::default() });
    }
    let life = game.body.life;
    game.take_blow(Some(0), harm, false, game.body.at + game.body.ahead(), false);
    assert!(game.body.life < life && game.body.life > life - harm * 0.7, "a plain block stops most of it");
}

#[test]
fn the_story_can_be_ended_three_ways() {
    for (ending, page) in [(Ending::Ring, 0), (Ending::Cut, 1), (Ending::Sing, 2)] {
        let mut game = start(1, 4);
        game.save.mae_spared = true;
        game.save.freed = vec![Who::Rook, Who::Vex, Who::Orin];
        game.save.bells = (0..9).collect();
        game.enter(27);
        game.open(Page::EndChoice);
        for _ in 0..page {
            game.step(&Input { menu: MenuInput { step: Some((0, 1)), ..MenuInput::default() }, ..Input::default() });
        }
        game.step(&Input { menu: MenuInput { accept: true, ..MenuInput::default() }, ..Input::default() });
        assert_eq!(game.save.ending, Some(ending));
        assert!(game.in_town());
        assert_eq!(game.floor.find(|p| p == Prop::Person(Who::Wren)).is_some(), ending != Ending::Ring);
    }
}

#[test]
fn falling_costs_half_and_someone_carries_you_home() {
    let mut game = start(0, 8);
    game.enter(2);
    game.save.gold = 100;
    game.body.life = 0.0;
    for _ in 0..200 {
        game.step(&Input::default());
    }
    assert!(game.in_town() && game.save.gold == 50 && game.save.falls == 1 && game.paused());
}

/// Whoever is killed is told what did it, and how it is beaten.
#[test]
fn a_fall_teaches() {
    let mut game = start(0, 8);
    game.enter(2);
    let foe = game.foes.first().expect("somebody lives here").clone();
    game.body.at = foe.at;
    game.body.grudge = Some(foe.id);
    game.body.life = 0.0;
    for _ in 0..200 {
        game.step(&Input::default());
    }
    let Some(Page::Say { lines, .. }) = game.pages.last().map(|p| &p.page) else { panic!("nothing was said") };
    let facts = foe.kind.facts();
    assert!(lines.last().is_some_and(|l| l.contains(facts.name) && l.contains(facts.beaten)), "{lines:?}");
}

/// What is loosed goes up, down and along just as one looks.
#[test]
fn a_bow_shoots_where_one_looks() {
    let mut game = start(1, 9);
    game.enter(1);
    game.save.hand = 1;
    assert!(game.weapon().facts().shot > 0.0, "a knave has a bow in the second hand");
    let home = game.body.at;
    // The longest clear way there is.
    let long = |yaw: f32| (1..80).map(|i| i as f32 * 0.25).take_while(|k| game.floor.tile_at(home + hush::sim::map::ahead(yaw) * *k).sees()).last().unwrap_or(0.0);
    let yaw = (0..64).map(|i| i as f32 * 0.098).max_by(|a, b| long(*a).total_cmp(&long(*b))).unwrap();
    assert!(long(yaw) > 5.0);
    let rat = game.foes.iter().position(|f| f.tall() < 1.2 && !f.hidden);
    let mut foe = game.foes[rat.unwrap_or(0)].clone();
    let tall = foe.tall();
    foe.at = home + hush::sim::map::ahead(yaw) * 4.0;
    let shoot = |pitch: f32, foe: Option<&hush::sim::foe::Foe>| {
        let mut save = game.save.clone();
        save.hand = 1;
        let mut g = Game::new(save);
        g.pages.clear();
        g.floor = game.floor.clone();
        g.foes = foe.cloned().into_iter().collect();
        g.body.at = home;
        let (mut lands, mut low) = (0.0f32, 9.0f32);
        for i in 0..90 {
            if let Some(f) = g.foes.first_mut() {
                f.at = home + hush::sim::map::ahead(yaw) * 4.0;
            }
            g.step(&Input { yaw, pitch, light: i == 2, ..Input::default() });
            for s in &g.shots {
                (lands, low) = (s.at.distance(home), low.min(s.high));
            }
        }
        (lands, low, g.foes.first().map_or(0.0, |f| f.life))
    };
    // At the floor three metres off: it gets there, and no farther.
    let (lands, low, _) = shoot(-(1.64f32 / 3.0).atan(), None);
    assert!((2.4..3.3).contains(&lands) && low < 0.45, "{lands} {low}");
    // At something at its own height, and well over its head.
    let whole = foe.life;
    assert!(shoot(((tall * 0.5 - 1.64) / 4.0).atan(), Some(&foe)).2 < whole, "it was aimed at");
    assert_eq!(shoot(0.5, Some(&foe)).2, whole, "it was not");
}

/// Running is paid for out of the same breath, and cheaply; run dry, one walks.
#[test]
fn running_costs_a_little_breath() {
    let mut game = start(0, 3);
    let run = |g: &mut Game, secs: f32| {
        let home = g.body.at;
        for _ in 0..(secs * 60.0) as i32 {
            g.body.at = home;
            g.step(&Input { yaw: g.body.yaw, walk: Vec2::Y, sprint: true, ..Input::default() });
        }
    };
    run(&mut game, 2.0);
    assert_eq!(game.body.breath, game.body.max_breath, "nothing in the town");
    game.enter(1);
    game.foes.clear();
    let full = game.body.breath;
    run(&mut game, 2.0);
    let spent = full - game.body.breath;
    assert!((5.0..14.0).contains(&spent), "{spent}");
    run(&mut game, 40.0);
    assert!(game.body.winded || game.body.breath > 0.0);
    for _ in 0..240 {
        game.step(&Input { yaw: game.body.yaw, ..Input::default() });
    }
    assert!(!game.body.winded && game.body.breath > full * 0.9);
}

#[test]
fn coming_and_going_leaves_nothing_behind() {
    let mut g = Game::new(Save::new("HOST", 0, 0, 5));
    g.enter(4);
    let alone: (usize, f32) = (g.foes.len(), g.foes.iter().map(|f| f.max).sum());
    let ann = Save::new("ANN", 0, 0, 9);
    let id = g.join(ann.clone()).expect("a seat");
    let two: (usize, f32) = (g.foes.len(), g.foes.iter().map(|f| f.max).sum());
    assert!(two.0 > alone.0 && two.1 > alone.1 * 1.5, "there is more for two: {alone:?} {two:?}");
    for _ in 0..5 {
        g.part(id).expect("they were here");
        assert_eq!(g.join(ann.clone()), Some(id));
    }
    let now: (usize, f32) = (g.foes.len(), g.foes.iter().map(|f| f.max).sum());
    assert_eq!(now.0, two.0);
    assert!((now.1 - two.1).abs() < two.1 * 0.01, "{two:?} {now:?}");

    // The only one standing goes home: the night does not hang on nobody.
    g.body.life = 0.0;
    for _ in 0..5 {
        g.step(&Input::default());
    }
    assert!(g.down.is_some() && g.dying.is_none());
    g.part(id);
    for _ in 0..5 {
        g.step(&Input::default());
    }
    assert!(g.dying.is_some());
}

#[test]
fn friends_make_each_other_stronger() {
    let mut g = Game::new(Save::new("HOST", 0, 0, 5));
    let id = g.join(Save::new("ANN", 0, 0, 9)).expect("a seat");
    let all = |s: &mut Save| s.skills.iter_mut().skip(32).for_each(|r| *r = 1);
    let before = g.might();
    g.with(id, |g| {
        all(&mut g.save);
        g.tally();
    });
    assert!(g.might() > before * 1.05, "their song is for both");
    // A hurt friend ahead is given a tonic.
    g.save.stock(hush::data::gear::Use::Tonic, 2);
    let had = g.save.count(hush::data::gear::Use::Tonic);
    let at = g.others[0].body.at;
    g.body.yaw = hush::sim::map::toward(at - g.body.at);
    g.others[0].body.life = 5.0;
    g.pages.clear();
    if g.prompt().is_none() {
        let yaw = g.body.yaw;
        g.step(&Input { act: true, yaw, ..Input::default() });
        assert_eq!(g.save.count(hush::data::gear::Use::Tonic), had - 1);
        assert!(g.others[0].body.life > 5.0);
    }
}
