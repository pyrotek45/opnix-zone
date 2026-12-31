//! The endless vigil from the first camp to the last breath: who may come in and when, how
//! waves come and end, what a camp has to offer, and what is kept of it all.

mod common;

use common::Bot;
use hush::{
    data::{gear::Use, regions, story::Who, vows},
    net::{Door, Knock, Visit},
    sim::{
        Fx, Game, Input,
        foe::State,
        map::{Prop, Tile, toward},
        menu::{Front, FrontDoes, FrontPage, MenuInput, Page, Sold, With},
        save::Save,
    },
};
use oz_net::rendezvous::Boards;
use std::time::{Duration, Instant};

fn delver(name: &str) -> Save {
    let mut save = Save::new(name, 0, 0, 7);
    // Somebody with a story behind them.
    (save.level, save.gold, save.met, save.deepest) = (14, 900, vec![Who::Hesk], 12);
    save
}

fn gathered(run: u32) -> Game {
    let mut game = Game::vigil(&delver("ANN"), run);
    game.fx.clear();
    game
}

fn yes() -> MenuInput {
    MenuInput { accept: true, ..MenuInput::default() }
}
fn down() -> MenuInput {
    MenuInput { step: Some((0, 1)), ..MenuInput::default() }
}
fn back() -> MenuInput {
    MenuInput { back: true, ..MenuInput::default() }
}

fn press(game: &mut Game, menu: MenuInput) {
    game.step(&Input { yaw: game.body.yaw, menu, ..Input::default() });
}

/// Walks to the way on and takes it.
fn go_down(game: &mut Game) {
    let at = game.floor.props[game.floor.find(|p| p == Prop::Down).unwrap()].at;
    let off = (game.floor.start - at).normalize_or_zero();
    game.body.at = at + off * 1.2;
    game.body.yaw = toward(-off);
    game.step(&Input { yaw: game.body.yaw, act: true, ..Input::default() });
    // The plain door, if there are three.
    if matches!(game.pages.last().map(|p| &p.page), Some(Page::Doors { .. })) {
        press(game, yes());
    }
}

fn begin(game: &mut Game) {
    go_down(game);
    assert!(matches!(game.pages.last().map(|p| &p.page), Some(Page::SetOut)), "it is asked first: {:?}", game.prompt());
    press(game, yes());
    assert_eq!(game.vigil_level(), Some(1));
    assert!(game.is_sealed());
}

/// Everything that comes dies of itself, until the level is quiet. Says how many did.
fn outlive(game: &mut Game, secs: u32) -> usize {
    let mut n = 0;
    for _ in 0..secs * 60 {
        if game.vigil.as_ref().unwrap().watch.clear {
            return n;
        }
        game.body.life = game.body.max_life;
        for f in game.foes.iter_mut().filter(|f| f.alive() && f.awake() && !matches!(f.state, State::Rise { .. } | State::Under { .. })) {
            f.life = 0.0;
        }
        let here: Vec<usize> = (0..game.foes.len()).filter(|i| game.foes[*i].life <= 0.0).collect();
        for i in here {
            // For good: some of them get up again if they are let.
            game.foe_dies(i, true, false);
            n += 1;
        }
        // Whoever is behind the door has to be called on.
        if let Some((_, gate)) = game.floor.hall.filter(|(_, g)| game.floor.tile(*g) == Tile::Door) {
            game.floor.set(gate, Tile::Open);
            let lord = game.foes.iter().position(|f| f.kind.is_lord() && f.alive()).unwrap();
            game.body.at = game.foes[lord].at + glam::Vec2::X * 4.0;
        }
        game.pages.clear();
        game.step(&Input { yaw: game.body.yaw, ..Input::default() });
        game.fx.clear();
    }
    panic!("level {:?} never ends: {:?}, {} foes, {:?}", game.vigil_level(), game.vigil.as_ref().unwrap().watch, game.foes.iter().filter(|f| f.alive()).count(), game.foes.iter().filter(|f| f.alive()).map(|f| (f.kind, f.state)).collect::<Vec<_>>());
}

#[test]
fn a_run_goes_level_camp_level_camp_and_each_is_harder() {
    for run in 0..3 {
        let mut game = gathered(run * 977 + 1);
        begin(&mut game);
        let mut last = 0.0;
        for level in 1..=11 {
            assert_eq!((game.vigil_level(), game.in_camp()), (Some(level), false));
            assert!(game.level() > last);
            last = game.level();
            assert_eq!(game.save.best_vigil[1], level, "it is written down on the way in");
            let gold = game.save.gold;
            let fell = outlive(&mut game, 400);
            assert!(fell >= 4, "{fell} on level {level}");
            assert!(game.save.gold > gold, "it pays");
            assert_eq!(game.floor.tiles.iter().filter(|t| **t == Tile::Gate).count(), 0);
            go_down(&mut game);
            assert_eq!((game.vigil_level(), game.in_camp()), (Some(level), true), "{:?}", game.prompt());
            assert_eq!(game.save.oil, 1.0);
            for _ in 0..120 {
                game.step(&Input { yaw: game.body.yaw, ..Input::default() });
            }
            assert!(game.foes.is_empty() && !game.paused());
            go_down(&mut game);
        }
    }
}

#[test]
fn a_camp_sells_teaches_and_never_sends_anybody_home() {
    let mut game = gathered(5);
    for level in [0, 1, 5, 9] {
        if level > 0 {
            game.enter(regions::vigil_floor(level) + 1);
        }
        let people: Vec<Who> = game.floor.props.iter().filter_map(|p| if let Prop::Person(w) = p.prop { Some(w) } else { None }).collect();
        assert!(people.len() >= 4);
        for who in people {
            let at = game.floor.find(|p| p == Prop::Person(who)).unwrap();
            let p = game.floor.props[at];
            (game.body.at, game.body.yaw) = (p.at + hush::sim::map::ahead(p.yaw) * 1.2, toward(-hush::sim::map::ahead(p.yaw)));
            game.step(&Input { yaw: game.body.yaw, act: true, ..Input::default() });
            assert!(matches!(game.pages.last().map(|p| &p.page), Some(Page::Talk(w)) if *w == who), "{who:?} answers: {:?}", game.pages.last().map(|p| &p.page));
            let view = game.view().unwrap();
            assert!(view.rows.len() >= 2 && !view.rows.iter().any(|r| r.text.contains("ROPE") || r.text.contains("SLEEP")), "{who:?}: {:?}", view.rows.iter().map(|r| &r.text).collect::<Vec<_>>());
            game.pages.clear();
        }
        assert!(!game.shelves.iter().flat_map(|(_, s)| s).any(|g| matches!(g.sold, Sold::Use(Use::Portal | Use::Bellcord))));
    }
    // Nor does anything they carry.
    for thing in [Use::Portal, Use::Bellcord] {
        game.save.uses[thing as usize] = 1;
        game.swallow(thing);
        assert_eq!(game.save.count(thing), 1);
        assert!(game.in_camp());
    }
}

#[test]
fn when_all_have_fallen_it_begins_again_and_only_the_depth_is_kept() {
    let mut game = gathered(11);
    let first = game.floor.clone();
    begin(&mut game);
    let below = game.floor.clone();
    outlive(&mut game, 200);
    go_down(&mut game);
    go_down(&mut game);
    assert_eq!(game.vigil_level(), Some(2));
    (game.save.gold, game.save.level) = (5000, 9);
    game.body.life = 0.0;
    for _ in 0..60 * 8 {
        game.step(&Input::default());
        if game.is_gathering() {
            break;
        }
    }
    assert!(game.is_gathering() && !game.is_sealed(), "back where it began, and the door can be opened again");
    assert!(matches!(game.pages.last().map(|p| &p.page), Some(Page::Tally { level: 2, before: 0, .. })));
    assert_eq!((game.save.level, game.save.best_vigil), (1, [0, 2, 0, 0]));
    assert!(game.save.gold < 500 && game.body.life > 1.0);
    press(&mut game, back());
    assert!(game.pages.is_empty(), "no page is a dead end");
    assert_eq!(first.number, game.floor.number);
    begin(&mut game);
    assert_ne!(below.tiles, game.floor.tiles, "and never the same way down twice");
}

#[test]
fn what_is_won_goes_home_and_comes_along_the_next_time() {
    let home = delver("ANN");
    let mut game = Game::vigil(&home, 8);
    let plain = (game.save.gold, game.save.count(Use::Tonic));
    begin(&mut game);
    for level in 1..=5 {
        assert_eq!(game.vigil_level(), Some(level));
        outlive(&mut game, 400);
        go_down(&mut game);
        go_down(&mut game);
    }
    // Level 3, its guardian, and not a scratch: nobody can hurt somebody who is not hit.
    for vow in [0, 1] {
        assert!(game.save.vows.contains(&vow), "{:?}", game.save.vows);
    }
    game.meets(9);
    let named = vows::FIRST_THING + 5;
    assert!(game.save.pack.iter().any(|t| t.named == Some(named)), "there and then");
    let after = home.after_the_vigil(&game.save);
    assert!(after.pack.iter().any(|t| t.named == Some(named)) && after.pack.len() > home.pack.len());
    assert_eq!((after.gold, after.level, &after.boons), (home.gold, home.level, &home.boons), "and nothing else of the run");
    assert_eq!(after.after_the_vigil(&game.save), after, "it is not given twice");
    let next = Game::vigil(&after, 9);
    assert!(next.save.gold > plain.0 && next.save.count(Use::Tonic) > plain.1);
    assert!(next.save.pack.iter().any(|t| t.named == Some(named)));
    assert!(next.save.is_whole());
}

#[test]
fn a_harder_night_has_more_of_them_and_they_are_worse() {
    let first = |night: usize| {
        let mut game = gathered(4);
        go_down(&mut game);
        press(&mut game, down());
        press(&mut game, yes());
        assert!(matches!(game.pages.last().map(|p| &p.page), Some(Page::Nights)));
        for _ in 0..(night + 4 - 1) % 4 {
            press(&mut game, down());
        }
        press(&mut game, yes());
        assert_eq!(usize::from(game.night_of_vigil()), night);
        assert!(matches!(game.pages.last().map(|p| &p.page), Some(Page::SetOut)));
        press(&mut game, MenuInput { step: Some((0, -1)), ..MenuInput::default() });
        press(&mut game, yes());
        assert_eq!(game.vigil_level(), Some(1), "and down");
        while game.foes.is_empty() {
            game.step(&Input::default());
        }
        let f = &game.foes[0];
        (f.max / f.kind.facts().hits, f.harm / f.kind.facts().bite)
    };
    let all: Vec<_> = (0..4).map(first).collect();
    assert!(all.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1), "{all:?}");
}

#[test]
fn giving_up_takes_two_presses_and_there_is_no_way_up() {
    let mut game = gathered(3);
    begin(&mut game);
    game.open(Page::Pause);
    let rows: Vec<String> = game.view().unwrap().rows.iter().map(|r| r.text.clone()).collect();
    assert!(!rows.iter().any(|r| r.contains("TOWN")), "{rows:?}");
    let at = rows.iter().position(|r| r.starts_with("GIVE UP")).expect("it is there");
    for _ in 0..at {
        press(&mut game, down());
    }
    press(&mut game, yes());
    assert_eq!(game.vigil_level(), Some(1), "once is not enough");
    press(&mut game, yes());
    assert!(game.is_gathering());
}

/// What anybody would do in a camp: learn, take what the hand has, buy what is better and tonics.
fn spend(game: &mut Game) {
    for skill in [0, 14, 28, 1, 15, 2, 42, 3, 29, 4, 16, 43].into_iter().cycle().take(60) {
        game.save.learn_skill(skill);
    }
    if let Some(i) = game.floor.find(|p| p == Prop::Hand) {
        let at = game.floor.props[i].at;
        game.body.at = at + glam::Vec2::Y * 1.2;
        game.body.yaw = toward(at - game.body.at);
        game.step(&Input { yaw: game.body.yaw, act: true, ..Input::default() });
        press(game, yes());
        assert_eq!(game.save.boons.last().map(|b| b.0), Some(game.floor.number), "the hand gives something");
        game.pages.clear();
    }
    let goods: Vec<_> = game.shelves.iter().flat_map(|(_, s)| s.clone()).collect();
    for good in goods {
        match good.sold {
            Sold::Thing(what, tier, traits, named) if good.price <= game.save.gold => {
                let worn = game.save.pack.iter().filter(|t| t.what.slot() == what.slot() && game.save.is_on(t.id)).map(|t| t.tier).max();
                if what.slot().is_some() && worn.is_none_or(|w| tier > w) {
                    game.save.gold -= good.price;
                    let id = game.save.gain(what, tier, traits, named);
                    game.save.wear(id);
                }
            }
            Sold::Use(Use::Tonic) => {
                while game.save.gold >= good.price && game.save.count(Use::Tonic) < 6 {
                    game.save.gold -= good.price;
                    game.save.uses[Use::Tonic as usize] += 1;
                }
            }
            _ => {}
        }
    }
}

/// How deep one gets who fights as well as a machine that dodges now and then.
fn plays(run: u32, spends: bool, secs: u32) -> u16 {
    let mut game = gathered(run * 31 + 2);
    if spends {
        spend(&mut game);
    }
    begin(&mut game);
    let mut bot = Bot { dodge: Some(0.2), blows: 0, hurt: 0 };
    let mut best = 0;
    for _ in 0..60 * secs {
        if game.is_gathering() {
            break;
        }
        best = best.max(game.vigil_level().unwrap());
        if game.vigil.as_ref().unwrap().watch.clear {
            game.pages.clear();
            if spends && game.in_camp() {
                spend(&mut game);
            }
            game.body.life = if game.in_camp() { game.body.max_life } else { game.body.life };
            go_down(&mut game);
            continue;
        }
        if game.paused() {
            game.pages.clear();
        }
        if game.body.life < game.body.max_life * 0.4 && game.save.count(Use::Tonic) > 0 {
            game.swallow(Use::Tonic);
        }
        let here = game.body.at;
        let to = game.foes.iter().filter(|f| f.alive()).map(|f| f.at).min_by(|a, b| a.distance(here).total_cmp(&b.distance(here))).unwrap_or(game.floor.start);
        bot.step(&mut game, to, true);
    }
    best
}

#[test]
fn whoever_spends_their_gold_gets_deeper() {
    let all = |spends| (0..12).map(|run| plays(run, spends, 900)).collect::<Vec<_>>();
    let (poor, spent) = (all(false), all(true));
    println!("who buys nothing comes to {poor:?}, who does to {spent:?}");
    let sum = |v: &[u16]| v.iter().sum::<u16>();
    assert!(sum(&spent) > sum(&poor));
    assert!(sum(&poor) > 12, "nearly everybody gets past the first");
    assert!(spent.iter().all(|d| *d < 40), "and it does stop somewhere");
}

#[test]
fn it_can_be_begun_from_the_title_with_nothing_but_accept_and_down() {
    let mut front = Front::new([Some(delver("ANN")), None, None]);
    for _ in 0..2 {
        front.step(&down(), "", false, 9);
    }
    front.step(&yes(), "", false, 9);
    assert_eq!(front.page, FrontPage::Vigil);
    front.step(&yes(), "", false, 9);
    assert_eq!(front.page, FrontPage::Slots);
    let (does, _) = front.step(&yes(), "", false, 9);
    let Some(FrontDoes::Vigil(0, save, With::Nobody)) = does else { panic!("{does:?}") };
    assert_eq!(save.level, 14);
    // And back out again, a page at a time.
    front.step(&back(), "", false, 9);
    assert_eq!(front.page, FrontPage::Vigil);
    front.step(&back(), "", false, 9);
    assert_eq!(front.page, FrontPage::Title);
}

// ---- with friends, over real sockets --------------------------------------------------------

struct Table {
    door: Door,
    host: Game,
    guests: Vec<(Visit, Option<Game>, Knock)>,
}

impl Table {
    fn knock(&mut self, name: &str) {
        let visit = Visit::knock(&format!("127.0.0.1:{}", self.door.port()), delver(name), Boards(Vec::new())).expect("a socket");
        self.guests.push((visit, None, Knock::Waiting("")));
    }
    fn go(&mut self) {
        let began = Instant::now();
        self.door.poll(&mut self.host);
        self.door.step(&mut self.host, &Input::default());
        self.door.flush();
        self.host.fx.clear();
        for (visit, game, knock) in &mut self.guests {
            let (how, new) = visit.poll();
            *knock = how;
            if new.is_some() {
                *game = new;
            }
            if let Some(game) = game {
                visit.step(game, &Input::default());
                game.fx.retain(|f| matches!(f, Fx::Banner(..)));
            }
            visit.flush();
        }
        std::thread::sleep(Duration::from_secs_f32(1.0 / 60.0).saturating_sub(began.elapsed()));
    }
    fn until(&mut self, secs: f32, done: impl Fn(&Table) -> bool) -> bool {
        let from = Instant::now();
        while from.elapsed().as_secs_f32() < secs {
            if done(self) {
                return true;
            }
            self.go();
        }
        done(self)
    }
    fn at(&self, n: usize) -> Option<&Game> {
        self.guests[n].1.as_ref()
    }
}

#[test]
fn the_party_comes_in_first_and_nobody_after() {
    let mut t = Table { door: Door::open(None).expect("a loopback door opens"), host: gathered(21), guests: Vec::new() };
    t.knock("BEA");
    assert!(t.until(10.0, |t| t.guests[0].0.is_ready() && t.at(0).is_some_and(|g| g.is_gathering() && g.others.len() == 1)), "the camp takes them in");
    let bea = t.at(0).unwrap();
    assert_eq!((bea.save.level, bea.save.name.as_str()), (1, "BEA"), "as they were on their first day");
    assert_eq!(bea.save.nights, t.host.save.nights);

    // Only the host can begin; then they are both down there.
    go_down(&mut t.host);
    press(&mut t.host, yes());
    assert!(t.until(8.0, |t| t.at(0).is_some_and(|g| g.vigil_level() == Some(1) && !g.in_camp() && g.is_sealed())), "both go down");
    assert_eq!(t.at(0).unwrap().save.best_vigil, [0, 1, 0, 0]);
    assert!(t.until(8.0, |t| t.at(0).is_some_and(|g| g.vigil.as_ref().unwrap().watch.wave == 1 && !g.foes.is_empty())), "and hear of the wave");

    // A stranger is told why not.
    t.knock("LATE");
    assert!(t.until(10.0, |t| matches!(&t.guests[1].2, Knock::Shut(why) if why.contains("VIGIL"))), "{:?}", t.guests[1].2);
    assert!(t.host.others.len() == 1);
    t.guests.pop();

    // Somebody whose line went dead can come back, with what they had.
    t.guests[0].1.as_mut().unwrap().save.gold = 777;
    assert!(t.until(5.0, |t| t.host.others[0].save.gold == 777), "the host hears of it");
    let (visit, game, _) = t.guests.pop().unwrap();
    let kept = visit.keep(&game.unwrap());
    assert_eq!((kept.level, kept.gold, kept.best_vigil), (14, 900, [0, 1, 0, 0]), "at home nothing has changed but how deep they were");
    drop(visit);
    assert!(t.until(15.0, |t| t.host.others.is_empty()), "they are missed");
    t.knock("BEA");
    assert!(t.until(10.0, |t| t.guests[0].0.is_ready() && t.at(0).is_some_and(|g| g.vigil_level() == Some(1))), "{:?}", t.guests[0].2);
    assert_eq!(t.at(0).unwrap().save.gold, 777);

    // It is over for both at once, and both are told.
    t.host.others[0].down = Some(hush::sim::party::Down { t: 0.0, lift: 0.0 });
    t.host.others[0].body.life = 0.0;
    t.host.body.life = 0.0;
    assert!(t.until(15.0, |t| t.host.is_gathering()), "all of them have fallen: {:?}", t.host.down);
    assert!(t.until(8.0, |t| t.at(0).is_some_and(|g| g.is_gathering() && matches!(g.pages.last().map(|p| &p.page), Some(Page::Tally { level: 1, .. })))));
    let bea = t.at(0).unwrap();
    assert!(!bea.is_sealed() && bea.save.gold != 777 && bea.save.nights == t.host.save.nights);
    // And the way in is open once more.
    t.knock("LATE");
    assert!(t.until(10.0, |t| t.guests[1].0.is_ready() && t.host.others.len() == 2), "{:?}", t.guests[1].2);
}
