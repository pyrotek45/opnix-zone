//! Every entry of every table, at its edges: each thing that can be carried, each prop, each
//! creature, each spell and each page, with nothing, with too much, twice over, in the wrong
//! place and in other people's hands. A new entry is tried here without a line being written.

mod common;

use common::check;
use glam::Vec2;
use hush::{
    data::{
        arms::{Element, Weapon},
        charms::CHARMS,
        events::{Cost, EVENTS},
        foes::Kind,
        gear::{Held, MOST_PLUS, MOST_TIER, NAMED, Slot, TRAITS, Thing, Trait, Use, What},
        magic::Spell,
        perks::Perk,
        regions,
        riddles::RIDDLES,
        story::Who,
        suits::Suit,
    },
    sim::{
        Game, Input,
        foe::State,
        game::{Loot, STEP, Target},
        hero::Hit,
        map::{Floor, Prop, Tile},
        menu::{MenuInput, Page, Tab},
        save::Save,
    },
};
use oz_core::rng::Rng;

/// A floor in the middle of the stair, without a guardian.
const DEEP: u16 = 14;
const RICH: u32 = 500_000;
#[rustfmt::skip]
const PEOPLE: [Who; 18] = [
    Who::Hesk, Who::Merrin, Who::Tavi, Who::Bram, Who::Olla, Who::Ness, Who::Vale, Who::Widow, Who::Odd, Who::Sister, Who::Gravekeeper, Who::Fisher, Who::Rook, Who::Vex, Who::Orin, Who::Mae, Who::Wren, Who::Iva,
];

type Made = (What, u8, Vec<Trait>, Option<u8>);

/// Everything that can lie in a pack, as poor as it comes and as good.
fn everything() -> Vec<Made> {
    let mut whats: Vec<What> = Weapon::ALL.map(What::Arm).to_vec();
    whats.extend(Slot::ALL.map(What::Worn));
    whats.extend(Held::ALL.map(What::Held));
    whats.extend(Suit::ALL.into_iter().flat_map(|suit| Slot::ALL.into_iter().filter(|s| *s != Slot::Shield).map(move |s| What::Piece(suit, s))));
    let mut all: Vec<Made> = Vec::new();
    for (n, what) in whats.into_iter().enumerate() {
        all.push((what, 0, Vec::new(), None));
        let traits = (0..3).map(|k| Trait(((n * 3 + k) % TRAITS.len()) as u8)).collect();
        all.push((what, MOST_TIER, traits, None));
    }
    all.extend((0..CHARMS.len() as u8).map(|c| (What::Charm(c), 0, Vec::new(), None)));
    for (n, named) in NAMED.iter().enumerate() {
        all.extend([0, MOST_TIER].map(|tier| (named.what, tier, Vec::new(), Some(n as u8))));
    }
    all
}

fn delver(name: &str) -> Save {
    let mut save = Save::new(name, 1, 2, 11);
    (save.level, save.mae_met, save.deepest, save.gold) = (12, true, DEEP, RICH);
    save
}

fn game(floor: u16) -> Game {
    let mut game = Game::new(delver("ONE"));
    game.pages.clear();
    if floor > 0 {
        game.enter(floor);
    }
    game.fx.clear();
    game
}

fn quiet(game: &mut Game) {
    game.foes.clear();
    game.everyone(|g| g.pages.clear());
}

fn step(game: &mut Game, input: &Input) {
    game.step(input);
    game.fx.clear();
}

fn wait(game: &mut Game, secs: f32) {
    for _ in 0..(secs / STEP) as u32 {
        step(game, &Input::default());
    }
}

/// Chooses a row of the page that is up.
fn row(game: &mut Game, at: usize, alt: bool) {
    let menu = MenuInput { point: Some(at), accept: !alt, alt, ..MenuInput::default() };
    step(game, &Input { menu, ..Input::default() });
}

fn give(save: &mut Save, (what, tier, traits, named): &Made) -> u32 {
    save.gain(*what, *tier, traits.clone(), *named)
}

/// Everything that follows from what they have on is a number one can live with.
fn sane(save: &Save, what: &dyn std::fmt::Debug) {
    let sum = save.sum();
    let (life, spirit, breath) = (save.max_life(&sum), save.max_spirit(&sum), save.max_breath(&sum));
    assert!((1.0..60_000.0).contains(&life) && (1.0..6000.0).contains(&spirit) && (1.0..1000.0).contains(&breath), "{what:?}: {life} {spirit} {breath}");
    for perk in Perk::ALL {
        assert!(sum.more(*perk).is_finite() && sum.more(*perk) > 0.0 && sum.less(*perk).is_finite() && sum.less(*perk) > 0.0, "{what:?}: {perk:?} is {} and {}", sum.more(*perk), sum.less(*perk));
    }
}

fn kept(save: &Save, what: &dyn std::fmt::Debug) {
    let bytes = bincode::serialize(save).expect("it can be written");
    let back: Save = bincode::deserialize(&bytes).expect("and read");
    assert!(back.is_whole() && back == *save && back.clone().made_sound() == *save, "{what:?} is changed by being kept");
}

#[test]
fn every_thing_can_be_named_priced_worn_held_and_taken_off() {
    for made in everything() {
        let mut save = delver("ONE");
        let id = give(&mut save, &made);
        for plus in [0, MOST_PLUS] {
            save.pack.last_mut().expect("it was given").plus = plus;
            let t = save.thing(id).expect("it is there");
            assert!(!t.name().trim().is_empty() && !t.name().contains("  ") && (made.3.is_none() || !t.about().is_empty()), "{made:?} is {:?}, {:?}", t.name(), t.about());
            assert!(t.price() > 0 && t.price() < 200_000 && t.strength().is_finite() && t.pace().is_finite(), "{made:?} costs {}", t.price());
        }
        for _ in 0..3 {
            save.wear(id);
            sane(&save, &made);
            assert!(save.arm().is_some(), "{made:?}: nothing to strike with");
            kept(&save, &made);
        }
        for (set, off) in [(0, false), (1, true), (1, false), (0, true), (0, false), (0, true)] {
            save.hold(id, set, off);
            sane(&save, &made);
            for hand in 0..2 {
                save.hand = hand;
                assert!(save.arm().is_some(), "{made:?} in {set} {off}: hand {hand} is empty");
                assert!(save.other().is_none_or(|o| Some(o.id) != save.arm().map(|a| a.id)), "{made:?} is in both hands");
            }
            kept(&save, &made);
        }
        save.wear_best();
        save.dress_well(None);
        sane(&save, &made);
        kept(&save, &made);
    }
}

#[test]
fn every_thing_is_put_down_taken_up_dropped_and_sold() {
    let mut game = game(DEEP);
    quiet(&mut game);
    for made in everything() {
        let (named, before) = (game.save.named_found.len(), game.save.pack.len());
        let id = give(&mut game.save, &made);
        assert!(game.put_down(id), "{made:?}");
        assert_eq!(game.save.pack.len(), before);
        let i = game.floor.props.iter().rposition(|p| matches!(p.prop, Prop::Left(_)) && !p.used).expect("it lies there");
        assert!(game.floor.tile_at(game.floor.props[i].at).walks(), "{made:?} lies in a wall");
        (game.body.at, game.body.yaw) = (game.floor.props[i].at + Vec2::X * 0.1, 0.0);
        game.body.at = game.floor.slide(game.body.at, 0.4, false);
        step(&mut game, &Input { act: true, ..Input::default() });
        let back = game.save.pack.last().expect("it is back");
        assert_eq!((game.save.pack.len(), back.what, back.tier, back.named), (before + 1, made.0, made.1, made.3));
        assert!(game.save.named_found.len() <= named + usize::from(made.3.is_some()), "{made:?} is found again each time");
        // On the ground as something that fell from a foe.
        let id = back.id;
        game.save.pack.retain(|t| t.id != id);
        game.drop_loot(game.body.at, Loot::Thing(made.0, made.1, made.2.clone(), made.3, 0));
        wait(&mut game, 0.8);
        assert_eq!(game.save.pack.len(), before + 1, "{made:?} was not picked up");
        // And sold for less than it is worth.
        let t = game.save.pack.last().expect("it is there").clone();
        game.save.pack.last_mut().expect("it is there").plus = 0;
        game.save.gold = 0;
        game.open(Page::Shop { who: Who::Bram, selling: true });
        while game.save.pack.iter().any(|p| p.id == t.id) {
            let left = game.save.pack.len();
            row(&mut game, 0, false);
            assert!(game.save.pack.len() < left, "{made:?} cannot be sold");
        }
        assert!(game.save.gold > 0, "{made:?} is sold for nothing");
        quiet(&mut game);
        game.floor.props.retain(|p| !matches!(p.prop, Prop::Left(_)));
        game.floor.left.clear();
    }
}

#[test]
fn a_named_thing_taken_up_a_hundred_times_is_one_find() {
    let mut save = delver("ONE");
    for _ in 0..100 {
        let id = save.gain(NAMED[3].what, 0, Vec::new(), Some(3));
        save.pack.retain(|t| t.id != id);
    }
    assert_eq!(save.named_found, vec![3]);
}

#[test]
fn two_of_one_charm_are_never_both_on() {
    for c in 0..CHARMS.len() as u8 {
        let mut save = delver("ONE");
        let ids = [0; 3].map(|_| save.gain(What::Charm(c), 0, Vec::new(), None));
        save.wear_best();
        assert_eq!(save.charms.iter().flatten().count(), 1, "charm {c}");
        for id in ids {
            save.wear(id);
            assert!(save.charms.iter().flatten().count() <= 1, "charm {c}");
        }
    }
}

/// Every weapon, with everything beside it, struck with in every way there is.
#[test]
fn every_pair_of_hands_can_strike_block_switch_and_let_its_art_go() {
    let mut beside: Vec<Option<What>> = vec![None, Some(What::Worn(Slot::Shield))];
    beside.extend(Weapon::ALL.map(|w| Some(What::Arm(w))));
    beside.extend(Held::ALL.map(|h| Some(What::Held(h))));
    std::thread::scope(|s| {
        for part in 0..3 {
            let beside = &beside;
            s.spawn(move || {
                let mut game = game(DEEP);
                for (n, weapon) in Weapon::ALL.into_iter().enumerate().filter(|(n, _)| n % 3 == part) {
                    for (k, off) in beside.iter().enumerate() {
                        let mut save = Save::new("ONE", 0, ((n + k) % 6) as u8, 3);
                        (save.level, save.mae_met) = (12, true);
                        save.off = [None; 2];
                        let id = save.gain(What::Arm(weapon), 5, vec![Trait(k as u8)], None);
                        save.hold(id, 0, false);
                        if let Some(off) = off {
                            let id = save.gain(*off, 5, vec![Trait(n as u8)], None);
                            save.hold(id, 0, true);
                        }
                        game.save = save;
                        quiet(&mut game);
                        game.shots.clear();
                        game.body.at = game.floor.start;
                        game.tally();
                        let foe = game.add_foe(Kind::Straw, game.body.at + game.body.ahead() * 1.6, 5.0);
                        let what = format!("{weapon:?} beside {off:?}");
                        for t in 0..200 {
                            (game.body.breath, game.body.life, game.body.art) = (game.body.max_breath, game.body.max_life, 1.0);
                            let yaw = game.body.yaw;
                            step(&mut game, &Input { yaw, light: t % 11 == 0 && t < 90, heavy: t == 95, block: (120..130).contains(&t), swap: t == 135 || t == 165, dodge: t == 160, art: t == 170, ..Input::default() });
                        }
                        check(&game, &what);
                        assert!(game.foes.iter().any(|f| f.id == foe && f.life > 0.0), "{what}: straw does not die");
                        assert!(game.save.straw_hits > 0, "{what}: nothing was hit");
                        assert!(game.shots.len() < 60 && game.fields.len() < 12, "{what}: {} shots", game.shots.len());
                    }
                }
            });
        }
    });
}

#[test]
fn everything_on_the_belt_is_used_everywhere_and_never_for_nothing() {
    let places: Vec<u16> = vec![0, 1, DEEP, regions::lords_floor(0), regions::BOTTOM, regions::BOTTOM + 2, regions::aside(0), regions::BARN];
    for place in places {
        for thing in Use::ALL {
            for full in [true, false] {
                let mut game = game(place);
                let what = format!("{thing:?} on floor {place}, full {full}");
                game.save.uses.fill(1);
                game.save.uses[thing as usize] = 0;
                // None of it: nothing happens, and nothing goes below nought.
                game.swallow(thing);
                assert_eq!(game.save.count(thing), 0, "{what}");
                game.save.uses[thing as usize] = thing.facts().3;
                assert_eq!(game.save.stock(thing, 200), 0, "{what}");
                (game.save.oil, game.save.lamp) = (if full { 1.0 } else { 0.0 }, true);
                if !full {
                    (game.body.life, game.body.spirit) = (1.0, 0.0);
                }
                for n in 0..thing.facts().3 {
                    let had = game.save.count(thing);
                    let (life, spirit, oil) = (game.body.life, game.body.spirit, game.save.oil);
                    game.swallow(thing);
                    if matches!(thing, Use::Tonic | Use::Cordial | Use::Oil) {
                        let better = game.body.life > life || game.body.spirit > spirit || game.save.oil > oil;
                        assert_eq!(game.save.count(thing) < had, better, "{what}, number {n}: used up for nothing, or for free");
                    }
                    step(&mut game, &Input::default());
                    game.pages.clear();
                    check(&game, &what);
                }
                wait(&mut game, 1.0);
                check(&game, &what);
            }
        }
    }
}

#[test]
fn the_whistle_does_what_it_says() {
    let mut game = game(DEEP);
    quiet(&mut game);
    let here = game.body.at;
    let near = game.add_foe(Kind::Ghoul, here + Vec2::X, 5.0);
    let far = game.add_foe(Kind::Ghoul, here + Vec2::X * 40.0, 5.0);
    game.foes[1].wake();
    game.save.uses[Use::Whistle as usize] = 1;
    game.swallow(Use::Whistle);
    let awake = |id: u32| game.foes.iter().find(|f| f.id == id).is_some_and(|f| f.awake());
    assert!(awake(near) && !awake(far));
}

#[test]
fn every_spell_is_said_everywhere_with_and_without_a_foe_and_a_wall() {
    for place in [0, 1, DEEP, regions::lords_floor(2), regions::BOTTOM] {
        let mut game = game(place);
        for spell in Spell::all() {
            for (n, yaw) in [0.0f32, 1.57, 3.1, -1.57].into_iter().enumerate() {
                let what = format!("{} on {place}, looking {yaw}", spell.facts().name);
                game.pages.clear();
                (game.save.spells, game.save.ready, game.save.ready_at) = (vec![spell], vec![spell], 200);
                (game.body.spirit, game.body.life) = (game.body.max_spirit, game.body.max_life);
                if n == 1 {
                    let before = game.floor.go(game.body.at, game.body.ahead(), 0.4, false);
                    let foe = game.add_foe(Kind::Ghoul, before, 1.0);
                    game.foes.iter_mut().find(|f| f.id == foe).expect("it is there").life = 1.0;
                }
                for t in 0..70 {
                    step(&mut game, &Input { yaw, cast: t == 0, ..Input::default() });
                }
                check(&game, &what);
                // With nothing to pay with.
                game.body.spirit = 0.0;
                for t in 0..70 {
                    step(&mut game, &Input { yaw, cast: t == 0, ..Input::default() });
                    assert!(game.body.spirit >= 0.0, "{what}: spirit owed");
                }
                assert!(game.shots.len() < 80 && game.fields.len() < 40);
            }
        }
    }
}

/// Only what burns sets alight.
#[test]
fn a_cone_of_antlers_sets_nothing_on_fire() {
    let mut game = game(DEEP);
    for spell in Spell::all().filter(|s| matches!(s.facts().work, hush::data::magic::Work::Cone { .. })) {
        quiet(&mut game);
        let at = game.body.at + game.body.ahead() * 1.5;
        game.add_foe(Kind::Straw, at, 5.0);
        (game.save.spells, game.save.ready, game.body.spirit) = (vec![spell], vec![spell], game.body.max_spirit);
        let (mut burnt, yaw) = (false, game.body.yaw);
        for t in 0..60 {
            step(&mut game, &Input { yaw, cast: t == 0, ..Input::default() });
            burnt |= game.foes[0].burn > 0.0;
        }
        assert_eq!(burnt, spell.facts().element == Element::Fire, "{}", spell.facts().name);
    }
}

/// Every prop there can be, laid before one's feet.
fn every_prop() -> Vec<Prop> {
    let mut all = vec![
        Prop::Chest { rich: false }, Prop::Chest { rich: true }, Prop::Urn, Prop::Lever, Prop::Heartbell, Prop::Spring, Prop::Down, Prop::Up, Prop::Lamp, Prop::Bed, Prop::Grave, Prop::Key,
        Prop::Well, Prop::Hatch, Prop::Stall, Prop::Barrel, Prop::Board, Prop::Bones, Prop::SmallBed, Prop::Taper, Prop::Portal, Prop::Hand, Prop::Watcher, Prop::Brazier, Prop::Left(0), Prop::Left(900),
    ];
    all.extend((0..9).map(Prop::Bell));
    all.extend((0..9).flat_map(|r| (0..3).map(move |n| Prop::Tablet(r, n))));
    all.extend(hush::sim::map::Snare::ALL.map(Prop::Snare));
    all.extend((0..EVENTS.len() as u8).map(Prop::Event));
    all.extend(hush::data::quests::Quest::ALL.map(Prop::Quest));
    all.extend((0..hush::sim::riddle::CASKETS).map(Prop::Casket));
    all.extend((0..3).map(Prop::Chime));
    all.extend((0..4).map(Prop::Aside));
    all.extend((0..RIDDLES.len() as u8).map(Prop::Mouth));
    all.extend((0..hush::data::leaves::ALL as u8).map(Prop::Leaf));
    all.extend(PEOPLE.map(Prop::Person));
    all
}

#[test]
fn every_prop_is_used_twice_by_one_with_a_full_pack_and_by_a_friend() {
    let all = every_prop();
    std::thread::scope(|s| {
        for part in 0..4 {
            let all = &all;
            s.spawn(move || {
                for (n, prop) in all.iter().enumerate().filter(|(n, _)| n % 4 == part) {
                    for place in [0, DEEP] {
                        let what = format!("{prop:?} on {place}");
                        let mut game = game(place);
                        quiet(&mut game);
                        let id = game.join(delver("TWO")).expect("there is room");
                        while game.save.pack.len() < game.save.room() {
                            game.save.gain(What::Arm(Weapon::ALL[n % 18]), 0, Vec::new(), None);
                        }
                        let i = game.floor.props.len();
                        let at = game.body.at + game.body.ahead() * 0.9;
                        game.floor.props.push(hush::sim::map::Placed { prop: *prop, at, yaw: 0.0, used: false });
                        for who in [0, id, 0] {
                            for choice in 0..4 {
                                if game.floor.props.get(i).is_some_and(|p| p.prop == *prop) {
                                    game.with(who, |g| g.act_on(Target::Prop(i)));
                                }
                                for t in 0..40 {
                                    // Whatever it says is read, and whatever it asks is answered.
                                    let menu = MenuInput { point: Some(choice), accept: t % 3 == 0, ..MenuInput::default() };
                                    if let Some(o) = game.others.iter_mut().find(|o| o.id == id) {
                                        o.input = Input { menu, ..Input::default() };
                                    }
                                    step(&mut game, &Input { menu, ..Input::default() });
                                }
                                check(&game, &what);
                                game.everyone(|g| g.pages.clear());
                                game.leave = None;
                            }
                        }
                        kept(&game.save, &what);
                    }
                }
            });
        }
    });
}

#[test]
fn every_offer_is_refused_to_the_poor_and_takes_no_more_than_it_says() {
    for (e, event) in EVENTS.iter().enumerate() {
        for (n, pick) in event.picks.iter().enumerate() {
            let what = format!("{}, {}", event.name, pick.name);
            for poor in [true, false] {
                let mut game = game(DEEP);
                quiet(&mut game);
                let i = game.floor.props.len();
                let at = game.body.at + game.body.ahead();
                game.floor.props.push(hush::sim::map::Placed { prop: Prop::Event(e as u8), at, yaw: 0.0, used: false });
                let depth = u32::from(game.depth());
                (game.save.gold, game.save.oil, game.body.spirit) = (0, 0.0, 0.0);
                game.save.uses.fill(0);
                let share = |p: u32| p as f32 / 100.0;
                if !poor {
                    // To the penny.
                    match pick.cost {
                        Cost::Gold(g) => game.save.gold = g * depth,
                        Cost::Oil(p) => game.save.oil = share(p),
                        Cost::Spirit(p) => game.body.spirit = game.body.max_spirit * share(p),
                        Cost::Tonic => game.save.uses[Use::Tonic as usize] = 1,
                        _ => {}
                    }
                }
                match pick.cost {
                    Cost::Life(p) if poor => game.body.life = game.body.max_life * share(p) - 0.01,
                    Cost::Forever(_) if poor => {
                        game.save.given = 9999;
                        game.tally();
                    }
                    _ => {}
                }
                let free = pick.cost == Cost::Nothing;
                assert_eq!(game.can_pay(pick.cost), free || !poor, "{what}, poor {poor}");
                game.open(Page::Event { event: e as u8, prop: i });
                game.pick_event(e as u8, i, n);
                assert!(!poor || free || !game.floor.props[i].used, "{what} is given for nothing");
                assert!(game.body.life > 0.0 && game.body.spirit >= -0.001 && game.save.oil >= 0.0, "{what}");
                game.save.oil = game.save.oil.clamp(0.0, 1.0);
                game.pages.clear();
                wait(&mut game, 0.5);
                check(&game, &what);
            }
        }
    }
}

/// Every creature: beside a wall and in the open, near and far, alone and in a crowd, small
/// numbers and large, killed by everything there is to be killed by.
#[test]
fn every_creature_lives_moves_and_dies_where_there_is_floor() {
    let kinds: Vec<Kind> = Kind::all().collect();
    std::thread::scope(|s| {
        for part in 0..4 {
            let kinds = &kinds;
            s.spawn(move || {
                for kind in kinds.iter().copied().enumerate().filter(|(n, _)| n % 4 == part).map(|(_, k)| k) {
                    for level in [1.0, 27.0, 400.0] {
                        let mut game = game(if kind.is_lord() { regions::lords_floor(1) } else { DEEP });
                        quiet(&mut game);
                        // Nobody is felled by one blow of it.
                        game.save.level = 9_999;
                        game.tally();
                        let what = format!("{kind:?} of level {level}");
                        // In the corners of the room one stands in.
                        let here = game.body.at;
                        for way in [Vec2::new(1.0, 1.0), Vec2::new(-1.0, 1.0), Vec2::new(1.0, -1.0)] {
                            let at = game.floor.go(here, way * 6.0, 0.6, false);
                            game.add_foe(kind, at, level);
                        }
                        game.foes.iter_mut().for_each(|f| f.wake());
                        for t in 0..60 * 12 {
                            // They stand still for it, and are not killed.
                            game.body.life = game.body.max_life;
                            step(&mut game, &Input { yaw: t as f32 * 0.01, ..Input::default() });
                            game.pages.clear();
                            if t % 5 == 0 {
                                check(&game, &what);
                            }
                        }
                        assert!(game.foes.len() < 80, "{what}: {} of them", game.foes.len());
                        // Every way to be hit, each once by nothing and once by far too much.
                        for element in [Element::None, Element::Fire, Element::Frost, Element::Toll, Element::Blood, Element::Light] {
                            for harm in [0.0, 1e9] {
                                let foe = game.add_foe(kind, here, level);
                                let i = game.foes.iter().position(|f| f.id == foe).expect("it is there");
                                game.harm_foe(i, Hit { harm, shake: harm, element, from: here, by_hand: element == Element::None, heavy: true, last: true });
                                for _ in 0..6 {
                                    game.body.life = game.body.max_life;
                                    step(&mut game, &Input::default());
                                    game.pages.clear();
                                }
                                check(&game, &what);
                            }
                        }
                        assert!(kind.is_lord() || game.foes.iter().any(|f| !f.alive()) || kind == Kind::Straw || game.save.felled.iter().any(|(k, _)| *k == kind), "{what} does not die");
                        for _ in 0..240 {
                            game.body.life = game.body.max_life;
                            step(&mut game, &Input::default());
                            game.pages.clear();
                        }
                        check(&game, &what);
                    }
                }
            });
        }
    });
}

#[test]
fn whoever_walks_beside_you_is_never_in_a_wall() {
    let mut save = delver("ONE");
    let skill = hush::data::skills::SKILLS.iter().position(|s| s.perks.iter().any(|(p, _)| *p == Perk::Company)).expect("somebody's");
    save.skills[skill] = 1;
    let mut game = Game::new(save);
    for floor in [1, 2, DEEP, DEEP + 1, regions::lords_floor(3)] {
        game.pages.clear();
        game.enter(floor);
        assert_eq!(game.beside.len(), 1);
        game.foes.retain(|f| f.ally);
        let cells: Vec<Vec2> = (0..game.floor.tiles.len() as i32).map(|i| glam::IVec2::new(i % game.floor.w, i / game.floor.w)).filter(|c| game.floor.tile(*c).walks()).map(Floor::middle).step_by(5).collect();
        for (n, at) in cells.into_iter().enumerate() {
            // They turn up far off all at once, with their back to anything at all.
            game.body.at = at;
            step(&mut game, &Input { yaw: n as f32 * 1.57, ..Input::default() });
            check(&game, &format!("company on {floor}"));
        }
    }
}

/// Every page of the book and every row of it, by somebody with nothing and by somebody with
/// one of everything.
#[test]
fn every_page_can_be_opened_with_nothing_and_with_everything() {
    let tabs = [Tab::You, Tab::Gifts, Tab::Tidy, Tab::Arms, Tab::Worn, Tab::Charms, Tab::Supplies, Tab::Spells, Tab::Skills, Tab::Quests, Tab::Map, Tab::Foes, Tab::Stones, Tab::Deeds];
    for rich in [false, true] {
        let mut game = game(DEEP);
        quiet(&mut game);
        if rich {
            for made in everything() {
                give(&mut game.save, &made);
            }
            game.save.spells = Spell::all().collect();
            game.save.uses = Use::ALL.map(|u| u.facts().3).to_vec();
        } else {
            game.save.pack.clear();
            (game.save.hands, game.save.off, game.save.charms) = ([None; 2], [None; 2], [None; 3]);
            game.save.worn = [None; Slot::COUNT];
            (game.save.spells, game.save.ready, game.save.gold, game.save.points) = (Vec::new(), Vec::new(), 0, 0);
            game.save.uses.fill(0);
        }
        game.tally();
        let mut pages: Vec<Page> = tabs.map(Page::Book).to_vec();
        for who in PEOPLE {
            pages.extend([Page::Talk(who), Page::Shop { who, selling: false }, Page::Shop { who, selling: true }]);
        }
        pages.extend([Page::Forge, Page::Recast, Page::Rope, Page::Help, Page::Words, Page::Goals, Page::Rack, Page::Party, Page::Pause, Page::Hold(1), Page::Hold(u32::MAX), Page::Give(1), Page::Trade(1), Page::Nights]);
        pages.extend((0..12).map(Page::Fit));
        pages.extend(Slot::ALL.map(Page::Face));
        for page in pages {
            game.pages.clear();
            game.open(page.clone());
            let len = game.view().map_or(0, |v| v.rows.len().max(v.nodes.len()));
            for at in (0..len.min(60)).chain([len, 9999]) {
                for alt in [false, true] {
                    game.pages.clear();
                    game.open(page.clone());
                    row(&mut game, at, alt);
                    game.view();
                    (game.leave, game.settings, game.guide) = (None, false, false);
                }
            }
            check(&game, &format!("{page:?}, rich {rich}"));
            // With nothing in hand one still strikes, with whatever is there.
            game.pages.clear();
            step(&mut game, &Input { light: true, block: true, cast: true, item: true, ..Input::default() });
        }
    }
}

#[test]
fn a_damaged_or_lying_delver_is_made_sound_and_harms_nobody() {
    let huge = |rng: &mut Rng| *rng.pick(&[0u32, 1, 7, 255, 65_535, 1 << 31, u32::MAX - 1, u32::MAX]).expect("there are some");
    let odd = |rng: &mut Rng| *rng.pick(&[f32::NAN, f32::INFINITY, -f32::INFINITY, -1.0, 0.0, 1e30]).expect("there are some");
    for seed in 0..300u64 {
        let mut rng = Rng::new(seed);
        let r = &mut rng;
        let mut save = delver("TWO");
        for _ in 0..1 + r.below(6) {
            match r.below(24) {
                0 => save.level = huge(r),
                1 => (save.lesson, save.points) = (huge(r), huge(r)),
                2 => save.gold = huge(r),
                3 => save.life = odd(r),
                4 => save.spirit = odd(r),
                5 => save.oil = odd(r),
                6 => save.given = huge(r) as i32,
                7 => save.hands = [Some(huge(r)), None],
                8 => save.off = [Some(huge(r)), Some(1)],
                9 => save.worn = [Some(1 + r.below(8) as u32); Slot::COUNT],
                10 => save.charms = [Some(huge(r)); 3],
                11 => save.uses = vec![huge(r) as u8; Use::ALL.len()],
                12 => (save.ready_use, save.ready_at, save.hand) = (huge(r) as u8, huge(r) as u8, huge(r) as u8),
                13 => save.spells = vec![Spell(huge(r) as u8), Spell(200)],
                14 => save.ready = vec![Spell(huge(r) as u8); 9],
                15 => (save.stocked, save.nights, save.falls, save.answered) = (huge(r), huge(r), huge(r), huge(r)),
                16 => save.favours = vec![huge(r) as u8; 3],
                17 => save.boons = vec![(huge(r) as u16, huge(r) as u8); 5],
                18 => (save.leaves, save.bells, save.vows, save.deeds) = (vec![huge(r) as u8], vec![huge(r) as u8], vec![huge(r) as u8], vec![huge(r) as u8]),
                19 => save.skills.fill(huge(r) as u8),
                20 => save.pack.push(Thing { id: huge(r), what: What::Piece(Suit::ALL[2], Slot::Shield), tier: 255, plus: 255, traits: vec![Trait(255); 9], named: Some(255), fresh: true, kept: true }),
                21 => save.pack.push(Thing { id: 1, what: What::Charm(255), tier: 255, plus: 255, traits: vec![Trait(255); 9], named: Some(3), fresh: true, kept: true }),
                22 => (save.next_id, save.deepest, save.dive) = (huge(r), huge(r) as u16, huge(r)),
                _ => (save.people, save.calling, save.played, save.named_found) = (255, 254, odd(r), vec![255, 3]),
            }
        }
        let what = format!("damage {seed}");
        let sound = save.clone().made_sound();
        assert!(sound.is_whole(), "{what}");
        assert_eq!(sound.clone().made_sound(), sound, "{what}: once is enough");
        sane(&sound, &what);
        kept(&sound, &what);

        let mut game = game(DEEP);
        quiet(&mut game);
        let id = game.join(save).expect("there is room");
        for tab in [Tab::You, Tab::Arms, Tab::Worn, Tab::Charms, Tab::Supplies, Tab::Spells, Tab::Skills, Tab::Stones, Tab::Deeds, Tab::Tidy] {
            game.with(id, |g| {
                g.open(Page::Book(tab));
                g.view();
                g.pages.clear();
            });
        }
        for t in 0..90 {
            let input = Input { light: t % 20 == 0, cast: t == 50, item: t == 70, swap: t == 10, ..Input::default() };
            game.others.iter_mut().for_each(|o| o.input = input);
            step(&mut game, &Input::default());
        }
        game.teach(1e6);
        check(&game, &what);
    }
}

#[test]
fn a_well_delver_is_not_changed_by_being_made_sound() {
    let mut rng = Rng::new(4);
    for calling in 0..12 {
        let mut save = Save::new("ONE", calling, calling, 9);
        for floor in 1..40 {
            let (what, tier, traits, named) = save.roll(&mut rng, floor, 3);
            let id = save.gain(what, tier, traits, named);
            save.wear(id);
            save.learn(5000.0);
            assert_eq!(save.clone().made_sound(), save, "calling {calling}, floor {floor}");
        }
    }
}

/// Struck down with every state upon them, one gets up again without any of it.
#[test]
fn whoever_falls_with_anything_going_on_wakes_whole() {
    for n in 0..8 {
        let mut game = game(DEEP);
        quiet(&mut game);
        let b = &mut game.body;
        match n {
            0 => b.burning = 9.0,
            1 => b.balm = (4.0, 9.0),
            2 => b.bread = 60.0,
            3 => b.ward = 1.0,
            4 => (b.fury, b.unseen) = ((35.0, 9.0), 9.0),
            5 => b.rooted = 9.0,
            6 => b.spirit = 0.0,
            _ => {
                let foe = game.add_foe(Kind::Ghoul, game.body.at + Vec2::X, 1.0);
                game.body.lock = Some(foe);
            }
        }
        game.save.gold = 101;
        game.wound(1e9, game.body.at, true);
        game.save.second_wind = false;
        wait(&mut game, 6.0);
        game.pages.clear();
        wait(&mut game, 0.2);
        assert!(game.in_town() && game.dying.is_none() && game.body.life > 0.9 * game.body.max_life && game.body.burning <= 0.0, "case {n}: {:?}", game.body);
        assert_eq!(game.save.gold, 51, "case {n}");
        assert!(!game.foes.iter().any(|f| matches!(f.state, State::Wind { .. })) && game.floor.tile_at(game.body.at) != Tile::Rock);
        check(&game, &format!("case {n}"));
    }
}

/// A friend's machine may be late, broken or lying. Whatever it asks for, the host's world stands.
#[test]
fn nothing_a_guest_asks_for_breaks_the_hosts_world() {
    use hush::sim::{far::{Dealt, Hosting, Shown, Up, Want}, game::Fx, held::Left, hero::Do, trade::TradeSay};
    let far_off = Vec2::new(1e9, -1e9);
    for (n, floor) in [0, 1, DEEP, regions::lords_floor(1), regions::BOTTOM, regions::aside(1)].into_iter().enumerate() {
        for seed in 0..40u64 {
            let mut rng = Rng::new(seed * 31 + n as u64);
            let mut game = game(floor);
            let mut hosting = Hosting::default();
            let id = hosting.welcome(&mut game, delver("TWO")).expect("there is room");
            hosting.welcome(&mut game, delver("THREE")).expect("there is room");
            for _ in 0..12 {
                let r = &mut rng;
                let place = *r.pick(&[0usize, 1, 5, 40, 9_999, usize::MAX]).expect("there are some");
                let byte = *r.pick(&[0u8, 1, 2, 7, 40, 255]).expect("there are some");
                let at = *r.pick(&[game.body.at, far_off, Vec2::NAN, Vec2::ZERO, Vec2::new(f32::INFINITY, 0.0)]).expect("there are some");
                let much = *r.pick(&[0.0f32, -5.0, 1e30, f32::NAN]).expect("there are some");
                let cell = glam::IVec2::new(r.below(300) as i32 - 100, *r.pick(&[0, 5, i32::MAX, i32::MIN]).expect("there are some"));
                let thing = Thing { id: 7, what: *r.pick(&[What::Charm(byte), What::Piece(Suit::ALL[1], Slot::Shield), What::Worn(Slot::Shield), What::Arm(Weapon::Dagger)]).expect("there are some"), tier: byte, plus: byte, traits: vec![Trait(byte); 5], named: Some(byte), fresh: false, kept: false };
                let pages = [
                    Page::Rope, Page::Sleep, Page::Free(PEOPLE[r.below(18)]), Page::Riddle { riddle: byte, prop: place, order: [byte; 4] }, Page::Event { event: byte, prop: place }, Page::Doors { from: u16::from(byte), three: [byte; 3] },
                    Page::Talk(PEOPLE[r.below(18)]), Page::Boon([byte; 3]), Page::EndChoice, Page::MaeChoice, Page::Forge,
                ];
                let foe = game.foes.get(r.below(game.foes.len().max(1))).map_or(1, |f| f.id);
                let shown = Shown { at: game.body.at, pace: Vec2::ZERO, yaw: 0.0, pitch: 0.0, now: Do::Stand, t: 0.0, blocking: false, lit: true, life: 5.0, max_life: 9.0, unseen: 0.0, down: None };
                let want = match r.below(27) {
                    0 => Want::Act(Target::Prop(place)),
                    1 => Want::Act(Target::Tile(cell)),
                    2 => Want::Door(cell, r.chance(0.5)),
                    3 => Want::Found(cell),
                    4 => Want::Broke(place),
                    5 => Want::Key(place),
                    6 => Want::Sprung(place),
                    7..=9 => Want::Pick { page: r.pick(&pages).expect("there are some").clone(), at: place, alt: r.chance(0.2) },
                    10 => Want::Home,
                    11 => Want::Flag(Some(at)),
                    12 => Want::Nurse(byte),
                    13 => Want::Portal,
                    14 => Want::Hatch,
                    15 => Want::Crawl(much),
                    16 => Want::Share(much),
                    17 => Want::Duet,
                    18 => Want::Raise(much),
                    19 => Want::Taunt(much, much),
                    20 => Want::Fell,
                    21 => Want::Give(byte, Loot::Thing(thing.what, byte, vec![Trait(byte); 4], Some(byte), byte)),
                    22 => Want::Give(byte, Loot::Book(Spell(byte))),
                    23 => Want::Leave(Left::Thing(thing)),
                    24 => Want::Trade(r.pick(&[TradeSay::Ask(byte), TradeSay::Offer(vec![thing], u32::MAX), TradeSay::Agree(true, u32::MAX), TradeSay::Leave]).expect("there are some").clone()),
                    25 => Want::Dealt(u32::MAX, vec![Dealt { id: foe, life: much, stance: much, burn: 1e30, chill: -1e30, shove: at, slow: Some((much, much)), loot: u32::MAX, state: byte, ..Dealt::default() }]),
                    _ => Want::Climb,
                };
                let what = format!("floor {floor}, seed {seed}: {want:?}");
                hosting.before(&mut game, 1.0);
                for visit in 0..4 {
                    hosting.hear(&mut game, id, Up::Want(visit, shown, vec![want.clone()]), 1.0);
                }
                for _ in 0..20 {
                    let menu = MenuInput { accept: true, ..MenuInput::default() };
                    game.step(&Input { menu, ..Input::default() });
                    hosting.after(&mut game);
                    assert!(!game.fx.iter().any(|fx| matches!(fx, Fx::Harm { amount, .. } if amount.is_nan())), "{what}");
                    game.fx.clear();
                    game.leave = None;
                    if game.body.life <= 1.0 {
                        game.body.life = game.body.max_life;
                    }
                }
                check(&game, &what);
                let mut freed = game.save.freed.clone();
                freed.dedup();
                assert_eq!(freed.len(), game.save.freed.len(), "{what}: freed twice");
            }
        }
    }
}

#[test]
fn every_thing_can_be_handed_to_a_friend_whose_pack_is_full() {
    let mut game = game(0);
    let id = game.join(delver("TWO")).expect("there is room");
    let full = |save: &mut Save| {
        while save.pack.len() < save.room() {
            let id = save.gain(What::Worn(Slot::Cap), 0, Vec::new(), None);
            save.pack.iter_mut().find(|t| t.id == id).expect("it was given").kept = true;
        }
    };
    full(&mut game.others[0].save);
    for made in everything() {
        let mine = give(&mut game.save, &made);
        game.pages.clear();
        game.open(Page::Give(id));
        let before = game.save.pack.len();
        // The first row is gold; what was begun with lies after what was found.
        let len = game.view().expect("a page").rows.len();
        for at in 1..len {
            if game.save.thing(mine).is_some() {
                let was = game.save.clone();
                row(&mut game, at, false);
                if game.save.thing(mine).is_some() {
                    (game.save, game.drops) = (was, Vec::new());
                }
            }
        }
        assert_eq!(game.save.pack.len(), before - 1, "{made:?}");
        game.pages.clear();
        game.everyone(Game::gather_up);
        wait(&mut game, 0.7);
        game.everyone(Game::gather_up);
        let theirs = &mut game.others[0].save;
        let got = theirs.pack.iter().any(|t| t.what == made.0 && t.named == made.3 && t.tier == made.1);
        // A poor thing may be let go of at once, for gold: the pack is full.
        assert!(got || theirs.gold > RICH, "{made:?} is lost");
        theirs.gold = RICH;
        theirs.pack.retain(|t| t.kept || t.id < 8);
        check(&game, &format!("{made:?}, given"));
        assert!(game.save.is_whole());
    }
}

/// On a vigil there is no town, and everything is still used, or said no to.
#[test]
fn everything_on_the_belt_and_every_spell_works_on_a_vigil() {
    let mut game = Game::vigil(&delver("ONE"), 6);
    for camp in [true, false] {
        for thing in Use::ALL {
            game.pages.clear();
            game.save.uses.fill(0);
            game.save.uses[thing as usize] = thing.facts().3;
            (game.body.life, game.body.spirit) = (1.0, 0.0);
            let floor = game.floor.number;
            game.swallow(thing);
            wait(&mut game, 0.5);
            assert!(!matches!(thing, Use::Portal | Use::Bellcord) || game.save.count(thing) == thing.facts().3 && game.floor.number == floor, "{thing:?} left the vigil");
            check(&game, &format!("{thing:?} on a vigil, camp {camp}"));
        }
        for spell in Spell::all() {
            (game.save.spells, game.save.ready) = (vec![spell], vec![spell]);
            for t in 0..70 {
                (game.body.spirit, game.body.life) = (game.body.max_spirit, game.body.max_life);
                step(&mut game, &Input { yaw: t as f32 * 0.1, cast: t == 0, ..Input::default() });
                game.pages.clear();
            }
            check(&game, &format!("{} on a vigil, camp {camp}", spell.facts().name));
        }
        // And down to where the fighting is.
        game.enter(regions::vigil_floor(1));
    }
    assert!(game.vigil.is_some());
}
