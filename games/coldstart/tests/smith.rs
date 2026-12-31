//! Working on guns: a part is on a gun or in the bag, never lost and never there twice, and nothing is
//! earned by moving it about. And that what a part promises, it does.

use coldstart::{
    data::{fits::{COATS, Fit}, foes::Kind, guns::{GunKind, GunSeed, Maker}, stuff::{Rare, Stuff, heap}},
    sim::{Game, Input, bag::Item, body::{Hand, Life}, deeds::{Slot, item_fetches}, trade::Offer},
};
use glam::Vec3;
use oz_core::{arsenal::{SLOT_COUNT, slot}, rng::Rng};

const FIRST: Slot = Slot::Gun(0);

fn fit(name: &str) -> Fit {
    Fit::all().find(|f| f.name() == name).expect(name)
}
fn part(name: &str) -> Item {
    Item::Fit { fit: fit(name), id: 7 }
}
/// Somebody with one plain rifle in hand and nothing in the bag.
fn with_rifle() -> Game {
    let mut g = Game::new(5, Life::new("TEST"));
    let mut rng = Rng::new(3);
    let mut s = GunSeed::roll(&mut rng, 5, 1.0);
    (s.kind, s.maker, s.rare) = (GunKind::Rifle, Maker::Hollis, Rare::Plain);
    for p in 0..SLOT_COUNT { s = s.with(p, 0) }
    g.hero.life.guns = [Some(Item::gun(s)), None];
    g.hero.life.hand = Hand::Gun(0);
    g.hero.life.bag.items.clear();
    g.hero.dress();
    g
}
/// Every part there is, on the guns and off them, in order.
fn all_parts(g: &Game) -> Vec<Fit> {
    let l = &g.hero.life;
    let mut all: Vec<Fit> = l.guns.iter().flatten().chain(&l.bag.items).flat_map(|i| match i { Item::Gun { seed, .. } => seed.build().hung().collect(), Item::Fit { fit, .. } => vec![*fit], _ => Vec::new() }).collect();
    all.sort_by_key(|f| (f.place, f.which));
    all
}
fn worth(g: &Game) -> u32 {
    let l = &g.hero.life;
    l.guns.iter().flatten().chain(&l.bag.items).map(Item::worth).sum()
}

#[test]
fn parts_go_on_and_off_and_none_is_lost_or_won() {
    let mut g = with_rifle();
    let mut rng = Rng::new(11);
    for id in 0..40 { let fit = Fit::roll(&mut rng, 2.0); g.hero.life.bag.items.push(Item::Fit { fit, id }) }
    for _ in 0..4 { let s = GunSeed::roll(&mut rng, 9, 3.0); g.hero.life.bag.items.push(Item::gun(s)) }
    let (had, was) = (all_parts(&g), worth(&g));
    for n in 0..400 {
        let many = g.hero.life.bag.items.len();
        // Now on the gun in hand, now on one that lies in the bag, wherever it is by now.
        let guns: Vec<Slot> = [FIRST].into_iter().chain((0..many).filter(|n| matches!(g.hero.life.bag.items[*n], Item::Gun { .. })).map(Slot::Bag)).collect();
        let on = guns[rng.below(guns.len())];
        let name = g.gun_at(on).expect("a gun").name;
        if n % 3 == 0 { g.unhang(on, rng.below(SLOT_COUNT)); } else if let Some(at) = g.hang(on, rng.below(many)) { assert_eq!(g.gun_at(at).expect("still there").name, name) }
        assert_eq!(all_parts(&g), had, "after {n}");
        assert_eq!(worth(&g), was, "after {n}");
    }
    g.strip(FIRST);
    assert_eq!(all_parts(&g), had);
    assert_eq!(g.gun_at(FIRST).expect("a gun").hung().count(), 0);
}

#[test]
fn taking_a_gun_apart_first_and_selling_the_pieces_pays_no_better() {
    let mut rng = Rng::new(4);
    for _ in 0..200 {
        let mut g = with_rifle();
        let s = GunSeed::roll(&mut rng, 20, 6.0);
        let mut whole = Item::gun(s);
        if let Some(w) = whole.wear_mut() { *w = 0.8 }
        g.hero.life.guns[0] = Some(whole);
        g.hero.dress();
        g.strip(FIRST);
        let l = &g.hero.life;
        let pieces: u32 = l.guns[0].iter().chain(&l.bag.items).map(|i| u32::from(item_fetches(i))).sum();
        assert!(pieces <= u32::from(item_fetches(&whole)) + 1, "{pieces} and not {}", item_fetches(&whole));
    }
}

#[test]
fn rounds_that_no_longer_go_in_come_back() {
    let mut g = with_rifle();
    g.hero.life.bag.items.push(part("DRUM MAG"));
    g.wear(0, 0);
    let big = g.gun_at(FIRST).expect("a gun");
    assert!(g.hero.life.bag.items.is_empty() && big.stats.mag > 40, "{}", big.stats.mag);
    if let Some(Item::Gun { loaded, .. }) = &mut g.hero.life.guns[0] { *loaded = big.stats.mag }
    let had = g.hero.life.bag.has(big.ammo) + big.stats.mag;
    assert!(g.unhang(FIRST, slot::MAGAZINE));
    let small = g.gun_at(FIRST).expect("a gun");
    assert_eq!(g.hero.loaded(), small.stats.mag);
    assert_eq!(g.hero.life.bag.has(big.ammo) + small.stats.mag, had);
}

#[test]
fn a_part_goes_only_where_it_belongs() {
    let mut g = with_rifle();
    g.hero.life.bag.items.push(part("SLUG"));
    assert!(g.hang(FIRST, 0).is_none() && g.hero.life.bag.items.len() == 1, "a rifle takes no shells");
    // Paint and charms come with levels.
    let last = COATS.len() as u8 - 1;
    g.hero.life.level = 1;
    assert!(!g.paint_gun(FIRST, last) && !g.paint_gun(FIRST, 200));
    g.hero.life.level = 40;
    assert!(g.paint_gun(FIRST, last) && g.charm_gun(FIRST, 4));
    let (a, b) = (g.gun_at(FIRST).expect("a gun"), with_rifle().gun_at(FIRST).expect("a gun"));
    assert!((a.a_second() - b.a_second()).abs() < 1e-3, "paint does no harm");
    assert_ne!(a.def.frame.map(|f| f.body), b.def.frame.map(|f| f.body));
}

/// Two husks in a line, and how much is left of each after one shot into them.
fn shot_through(g: &mut Game) -> [f32; 2] {
    g.move_to(Vec3::new(560.0, 1.0, 300.0));
    for _ in 0..60 { g.foes.clear(); g.step(&Input::default()) }
    if let Some(Item::Gun { loaded, .. }) = &mut g.hero.life.guns[0] { *loaded = 5 }
    let way = coldstart::sim::body::look(0.0, 0.0);
    let (near, behind) = (g.hero.at + way * 3.0, g.hero.at + way * 5.0);
    for at in [near, behind] { let f = g.spawn(Kind::Husk, 30, at); f.mind.calm = true; f.mind.wait = 1000.0; }
    let most: Vec<f32> = g.foes.iter().map(|f| f.health).collect();
    let input = Input { yaw: 0.0, pitch: -0.12, fire: true, fire_held: true, aim: true, ..Input::default() };
    for _ in 0..40 { g.step(&input) }
    [0, 1].map(|n| g.foes[n].health / most[n])
}

#[test]
fn rounds_do_what_is_written_on_the_box() {
    let plain = shot_through(&mut with_rifle());
    assert!(plain[0] < 1.0 && plain[1] >= 1.0, "a plain round stops in the first: {plain:?}");
    let mut g = with_rifle();
    g.hero.life.bag.items.push(part("ARMOR PIERCING"));
    assert!(g.hang(FIRST, 0).is_some());
    let through = shot_through(&mut g);
    assert!(through[0] < 1.0 && through[1] < 1.0, "it goes through: {through:?}");
    // And a suppressor is heard from less far.
    let loud = g.gun_at(FIRST).expect("a gun").loud();
    g.hero.life.bag.items.push(part("SUPPRESSOR"));
    assert!(g.hang(FIRST, 0).is_some());
    assert!(g.gun_at(FIRST).expect("a gun").loud() < loud * 0.5);
}

#[test]
fn an_offer_says_what_a_gun_is_worth_with_what_hangs_on_it() {
    let mut g = with_rifle();
    let bare = Offer { heaps: vec![heap(Stuff::Wood, 2)], items: vec![g.hero.life.guns[0].expect("one")] }.worth();
    g.hero.life.bag.items.push(part("ACOG 3X"));
    assert!(g.hang(FIRST, 0).is_some());
    let more = Offer { heaps: vec![heap(Stuff::Wood, 2)], items: vec![g.hero.life.guns[0].expect("one")] }.worth();
    assert_eq!(more, bare + fit("ACOG 3X").worth());
}
