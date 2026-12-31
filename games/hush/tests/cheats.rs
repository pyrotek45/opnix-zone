//! What somebody would try who wants more than they have earned, or to spoil it for the others:
//! none of it pays, and none of it brings anybody's game down.

use hush::{
    data::{foes::{Kind, Missile}, gear::{self, Use, What}, story::Who},
    sim::{
        Fx, Game, Input,
        far::{Dealt, Hosting, Up, Want},
        game::{Loot, STEP, Shot},
        menu::Page,
        save::{MOST_GOLD, Save},
    },
};
use hush::data::arms::Element;
use glam::Vec2;

fn on_a_floor(floor: u16) -> Game {
    let mut game = Game::new(Save::new("ANN", 0, 0, 7));
    game.pages.clear();
    game.enter(floor);
    game.pages.clear();
    game.foes.clear();
    game.fx.clear();
    game
}

fn wait(game: &mut Game, secs: f32) {
    for _ in 0..(secs / STEP) as u32 {
        game.step(&Input::default());
    }
}

/// A host with one far-off friend, who can say whatever they like.
fn hosting(floor: u16) -> (Game, Hosting, u8) {
    let mut game = on_a_floor(floor);
    let mut hosting = Hosting::default();
    let id = hosting.welcome(&mut game, Save::new("BO", 0, 0, 8)).unwrap();
    (game, hosting, id)
}

fn says(game: &mut Game, hosting: &mut Hosting, id: u8, wants: Vec<Want>) {
    let o = game.others.iter().find(|o| o.id == id).unwrap();
    let shown = hush::sim::far::Shown::of(&o.body, &o.save, None);
    // (The first visit there is.)
    hosting.hear(game, id, Up::Want(1, shown, wants), 1.0);
}

#[test]
fn a_thief_is_no_way_to_get_rich() {
    let mut game = on_a_floor(6);
    let bo = game.join(Save::new("BO", 0, 0, 8)).unwrap();
    const HAD: u32 = 50_000;
    const TAKEN: u32 = 5_000;
    (game.save.gold, game.others[0].save.gold) = (HAD - TAKEN, 0);
    let level = game.level();
    let at = game.body.at + Vec2::new(0.5, 0.0);
    game.others[0].body.at = game.body.at;
    let foe = game.add_foe(Kind::Taxman, at, level);
    let i = game.foes.iter().position(|f| f.id == foe).unwrap();
    (game.foes[i].loot, game.foes[i].robbed) = (TAKEN, 0);
    game.foe_dies(i, false, false);
    game.foes.clear();
    let found = |who: u8, game: &Game| game.drops.iter().filter(|d| d.whose == who).map(|d| if let Loot::Gold(n) = d.loot { n } else { 0 }).sum::<u32>();
    let (mine, theirs) = (found(0, &game), found(bo, &game));
    assert!((TAKEN..TAKEN + 500).contains(&mine), "what was taken comes back, with a little: {mine}");
    assert!((1..500).contains(&theirs), "the others get the little, and not a share of it: {theirs}");
}

#[test]
fn nobody_lives_on_the_barrel() {
    for deep in [1, 5, 10, 15, 20, 27, 40, 60, 90] {
        let mut game = Game::new(Save::new("ANN", 0, 0, 7));
        game.save.deepest = deep;
        // Whoever has everything with a name gets nothing but the rest.
        let mut rng = oz_core::rng::Rng::new(u64::from(deep));
        const TIMES: u32 = 3000;
        let sold: u32 = (0..TIMES).map(|_| {
            let (what, tier, traits, named) = game.save.roll(&mut rng, deep, 4);
            gear::Thing { id: 0, what, tier, plus: 0, traits, named, fresh: false, kept: false }.price() / 3
        }).sum();
        game.save.gold = u32::MAX / 2;
        game.open(Page::Talk(Who::Odd));
        let had = game.save.gold;
        let row = game.view().unwrap().rows.iter().position(|r| r.text.contains("HAND IN THE BARREL")).unwrap();
        game.pages.last_mut().unwrap().at = row;
        game.step(&Input { menu: hush::sim::menu::MenuInput { accept: true, ..Default::default() }, ..Input::default() });
        let paid = had - game.save.gold;
        assert!(paid > sold / TIMES, "floor {deep}: {paid} for what sells for {}", sold / TIMES);
    }
}

#[test]
fn leaving_while_one_falls_is_still_falling() {
    let mut game = on_a_floor(5);
    game.save.gold = 1000;
    game.save.second_wind = false;
    game.body.life = 0.0;
    game.step(&Input::default());
    assert!(game.dying.is_some(), "they are down");
    assert!(game.fx.contains(&Fx::Saved), "and it is written down at once");
    let kept = game.as_written();
    wait(&mut game, 4.0);
    assert!(game.in_town());
    assert_eq!((kept.gold, kept.falls, kept.nights), (game.save.gold, game.save.falls, game.save.nights), "the same as if they had stayed to see it");
}

#[test]
fn gifts_that_cannot_be_are_made_into_some_that_can() {
    let (mut game, mut host, id) = hosting(4);
    game.save.gold = MOST_GOLD - 5;
    let charms = |game: &Game| game.save.pack.iter().filter(|t| matches!(t.what, What::Charm(_))).cloned().collect::<Vec<_>>();
    assert!(charms(&game).is_empty());
    let odd = Loot::Thing(What::Charm(255), 255, vec![gear::Trait(200); 60], Some(255), 255);
    says(&mut game, &mut host, id, vec![Want::Give(0, Loot::Gold(u32::MAX)), Want::Give(0, odd)]);
    wait(&mut game, 3.0);
    assert_eq!(game.save.gold, MOST_GOLD, "it does not come round to nothing");
    let got = charms(&game).pop().expect("it was given");
    assert!(got.named.is_none() && got.tier <= gear::MOST_TIER && got.plus <= gear::MOST_PLUS && got.traits.len() <= gear::MOST_TRAITS);
    assert!(game.save.is_whole(), "and it can be read again tomorrow");
}

#[test]
fn a_guest_chooses_only_where_they_may() {
    let (mut game, mut host, id) = hosting(4);
    let floor = game.floor.number;
    let chest = game.floor.find(|p| matches!(p, hush::sim::map::Prop::Chest { .. } | hush::sim::map::Prop::Urn)).expect("there is one");
    let gold = game.others[0].save.gold;
    for page in [Page::Rope, Page::Sleep, Page::MaeChoice, Page::EndChoice, Page::Boon([0, 1, 2]), Page::Forge, Page::Pause, Page::Event { event: 0, prop: chest }, Page::Trade(0), Page::Give(0)] {
        for at in 0..4 {
            says(&mut game, &mut host, id, vec![Want::Pick { page: page.clone(), at, alt: false }]);
        }
    }
    assert_eq!((game.floor.number, game.others[0].save.gold), (floor, gold));
    assert!(!game.floor.props[chest].used && game.save.nights == 0 && game.leave.is_none());
}

#[test]
fn numbers_that_are_none_do_nothing() {
    let (mut game, mut host, id) = hosting(4);
    let at = game.body.at + Vec2::new(2.0, 0.0);
    let level = game.level();
    let foe = game.add_foe(Kind::Rattlebone, at, level);
    let nan = f32::NAN;
    let shot = Shot { id: 77, at, way: Vec2::splat(nan), high: 1.0, rise: 0.0, harm: nan, shake: 0.0, element: Element::Fire, theirs: false, whose: id, missile: Missile::Arrow, left: f32::INFINITY, blast: 0.0, pierce: false, hit: [0; 6], spell: false, heavy: false, last: false, by: None };
    says(&mut game, &mut host, id, vec![
        Want::Shot(shot), Want::Crawl(nan), Want::Dealt(1, vec![Dealt { id: foe, stance: nan, ..Dealt::default() }, Dealt { id: foe, burn: f32::INFINITY, ..Dealt::default() }]),
        Want::Fx(vec![Fx::Enter, Fx::Saved, Fx::Banner("YOU HAVE LOST".into(), String::new())]), Want::Flag(Some(Vec2::splat(nan))),
    ]);
    assert!(game.shots.is_empty() && game.crawl.is_finite());
    let f = game.foes.iter().find(|f| f.id == foe).unwrap();
    assert!(f.stance.is_finite() && f.burn.is_finite());
    assert!(!game.fx.iter().any(|fx| matches!(fx, Fx::Enter | Fx::Banner(..))), "what the world does is the host's to say");
    wait(&mut game, 1.0);
}

#[test]
fn whoever_takes_an_empty_seat_does_not_take_its_wager() {
    let (mut game, mut host, id) = hosting(4);
    game.ways.next.stakes.push((id, 500));
    game.ways.now.stakes.push((id, 500));
    host.part(&mut game, id);
    assert!(game.ways.next.stakes.is_empty() && game.ways.now.stakes.is_empty());
    assert_eq!(game.save.count(Use::Tonic), Save::new("ANN", 0, 0, 7).count(Use::Tonic));
}
