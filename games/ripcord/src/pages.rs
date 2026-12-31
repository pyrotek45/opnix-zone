//! The pages of the game: the first top, the bag, people, shops, packs and what a battle brought.

use crate::{
    arenas::{ARENAS, OWNABLE},
    battle::Kind,
    city::{self, CITY, Shop},
    doings::{self, FIRST_FLOOR, TROPHIES},
    extras::{self, DUETS},
    fitter::{self, AIMS},
    folk::{self, DISTRICTS, HOMES, Side},
    kit::{Build, MOST_LEVEL, RANKS, TALENT_LIST, TALENTS, TRICKS, grown},
    parts::{self, Id, SLOTS, STAT_NAMES, Slot},
    party,
    purse::{self, BOUNTIES, Order, PACKS, STARTERS, TOP_LEVEL},
    rules::{Rare, Rule, Tribe},
    story::{self, CHAPTERS, FAVOURS, Fate, Goal, Stands},
    town::{Event, Near, Say, Town, take},
};
use oz_arcade::{controls::Menu, prelude::*, shell::{EXTRA_ACT, OTHER_ACT, TAB_ACT}};
use bevy::math::Vec3Swizzles;
use oz_core::rng::Rng;

pub const START: u8 = 0;
pub const BAG: u8 = 1;
pub const PICK: u8 = 2;
pub const TALK: u8 = 3;
pub const RESULT: u8 = 4;
pub const PACK_SHOP: u8 = 5;
pub const REVEAL: u8 = 6;
pub const PARTS: u8 = 7;
pub const DISH_SHOP: u8 = 8;
pub const BENCH: u8 = 9;
pub const GIVE: u8 = 10;
pub const CAFE: u8 = 11;
pub const TALE: u8 = 12;
/// One part at the workbench: better, or stamped.
pub const PIECE: u8 = 13;
pub const FORGE: u8 = 14;
pub const CUPS: u8 = 15;
pub const DEEP: u8 = 16;
pub const FAVOUR: u8 = 17;
pub const MAP: u8 = 18;
/// The friends in the room, and what one says to them.
pub const PARTY: u8 = 19;
/// All that came out of many packs at once.
pub const HAUL: u8 = 20;

/// What the entries do. (Those that come in numbers begin at a round one.)
const STARTER: u16 = 10;
const SLOT: u16 = 20;
const TOP: u16 = 30;
const ALBUM: u16 = 31;
const FORGET: u16 = 32;
const PLAY: u16 = 33;
const DISH: u16 = 34;
const NEXT: u16 = 35;
const MELT: u16 = 36;
const TRIBE: u16 = 37;
const GIVING: u16 = 38;
const AGAIN: u16 = 39;
const PRIZE: u16 = 40;
const ON: u16 = 50;
const DRINK: u16 = 60;
const JOB: u16 = 70;
const TO_FORGE: u16 = 71;
const FATE: u16 = 72;
const FAVOR: u16 = 74;
const PROMISE: u16 = 75;
const DOWN: u16 = 76;
const FROM: u16 = 77;
const QUIT: u16 = 78;
const ONWARD: u16 = 79;
const BOON: u16 = 80;
const CUP: u16 = 84;
const FREE: u16 = 94;
const TALENT: u16 = 100;
const TRICK: u16 = 120;
const ARENA: u16 = 140;
const PACK: u16 = 180;
const WITH: u16 = 200;
const RAISE: u16 = 300;
const STAMP: u16 = 301;
const MOLTEN: u16 = 350;
const FOLLOW_STORY: u16 = 399;
const FOLLOW: u16 = 400;
const FRIEND: u16 = 460;
const PLACE: u16 = 480;
const PHRASE: u16 = 520;
const MAKE: u16 = 521;
const UNDO: u16 = 522;
const TRY: u16 = 523;
const ALL_PACKS: u16 = 524;
const ALL_NOW: u16 = 525;
const VISIT: u16 = 526;
const WAY_TO: u16 = 527;
const DONE: u16 = 528;
/// These two are asked about first.
const MELT_ALL: u16 = 529;
const QUIT_IT: u16 = 530;
const YES: u16 = 531;
const FIT: u16 = 10_000;
const BETTER: u16 = 20_000;
const BUY: u16 = 30_000;
const HAND: u16 = 40_000;

const TABS: [&str; 9] = ["TOP", "ALBUM", "DUETS", "TALENTS", "TRICKS", "DISHES", "TASKS", "FAVOURS", "STORY"];
const GOLD: Vec3 = Vec3::new(1.0, 0.78, 0.3);
const GREY: Vec3 = Vec3::splat(0.6);
const GOOD: Vec3 = Vec3::new(0.45, 1.0, 0.5);

/// The part on show came out of the forge, not of a pack.
const FORGED: usize = usize::MAX;

/// Where one is in these pages.
#[derive(Resource, Default)]
pub struct Pages {
    pub tab: usize,
    slot: usize,
    tribe: usize,
    /// The part being worked on.
    piece: Option<Id>,
    /// From which floor one goes down.
    from: usize,
    /// What came out of a pack, and which of it is on show.
    pub pack: Vec<(Id, bool)>,
    pub shown: usize,
    /// Seconds since the one on show came up.
    pub age: f32,
    /// Which pack it was, for the picture.
    pub of: usize,
    /// How the parts to choose from are put in order.
    order: Order,
    /// What a top put together for one should be good at, and what it was before.
    aim: usize,
    before: Option<(i64, Build)>,
    phrase: usize,
    /// How long the cursor has been on the same part.
    dwell: (Option<Id>, f32),
}

impl Pages {
    pub fn on_show(&self) -> Option<Id> {
        self.pack.get(self.shown).map(|p| p.0)
    }
    /// The part under the cursor where one is chosen.
    pub fn under(&self, p: &Profile, at: usize) -> Option<Id> {
        purse::owned_by(p, Slot::ALL[self.slot], self.order).get(at).copied()
    }
}

/// A part one looked at for a moment is not new any more.
pub fn look(mut s: ResMut<Pages>, shell: Res<Shell>, mut p: ResMut<Profile>, time: Res<Time<Real>>) {
    const LOOKED: f32 = 0.8;
    let on = if shell.page() == Some(Page::Game(PICK)) { s.under(&p, shell.cursor()) } else { None };
    if s.dwell.0 != on {
        // (Marked once one goes on, so the list does not change under the cursor.)
        if let (Some(id), true) = (s.dwell.0, s.dwell.1 > LOOKED) && purse::is_new(&p, id) && s.order != Order::Newest {
            purse::seen(&mut p, id);
        }
        s.dwell = (on, 0.0);
    } else if on.is_some() {
        s.dwell.1 += time.delta_secs();
    }
}

// ---- Words -----------------------------------------------------------------------------------------

/// All there is to say about a part, as good as it is at this level.
pub fn about(id: Id, level: u8) -> Vec<Line> {
    let p = id.part();
    let mut out = vec![big(p.name, 22.0, p.rare.color()), line(format!("{}  {}  {}", p.rare.name(), p.tribe.name(), id.slot().name())).size(14.0).color(p.tribe.color().lerp(Vec3::ONE, 0.35))];
    let stats: Vec<String> = p.stats.iter().zip(STAT_NAMES).filter(|(s, _)| **s != 0).map(|(s, name)| format!("{name} {:+.1}", *s as f32 * if *s > 0 { grown(level) } else { 1.0 }).replace(".0", "")).collect();
    if !stats.is_empty() {
        out.push(line(stats.join("   ")).size(15.0));
    }
    out.extend(p.rules.iter().map(|r| line(Rule { then: r.then.times(grown(level)), ..*r }.told()).size(15.0).color(GOLD)));
    out.extend(p.twists.iter().map(|t| line(t.told()).size(15.0).color(GOOD)));
    out
}

/// The same with what this player struck into it.
fn about_mine(p: &Profile, id: Id) -> Vec<Line> {
    let mut out = about(id, purse::part_level(p, id));
    if let Some(s) = extras::stamp(purse::stamp(p, id)) {
        out.push(line(format!("STAMP: {}. {}", s.name, s.told().join(". "))).size(15.0).color(s.rare.color()));
    }
    out
}

fn numbers(b: &Build, was: Option<&Build>) -> Vec<Line> {
    let old = was.map(Build::stats);
    b.stats()
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let d = old.map_or(0.0, |o| s - o[i]);
            let (text, ink) = if d.abs() < 0.05 { (format!("{s:.0}"), Vec3::ONE) } else { (format!("{s:.0}   {d:+.0}"), if d > 0.0 { GOOD } else { Vec3::new(1.0, 0.4, 0.35) }) };
            pair(STAT_NAMES[i], text).size(15.0).color(ink)
        })
        .collect()
}

/// What families are awake in a top, and what is missing for the next.
fn families(b: &Build) -> Vec<Line> {
    let mut out: Vec<Line> = b.duets().flat_map(|n| {
        let e = &DUETS[n].wakes;
        [line(format!("DUET: {}. {}", e.name, e.told().join(". "))).size(14.0).color(e.rare.color())]
    }).collect();
    for tribe in Tribe::ALL {
        let n = b.tribe(tribe);
        for (need, gift) in [3, 5].into_iter().zip(tribe.gifts()) {
            if n >= need {
                out.push(line(format!("{need} {}: {}", tribe.name(), gift.told())).size(14.0).color(tribe.color().lerp(Vec3::ONE, 0.3)));
            } else if n + 1 == need {
                out.push(line(format!("{n} OF {need} {}: {}", tribe.name(), gift.told())).size(14.0).color(GREY));
            }
        }
    }
    out
}

fn money(p: &Profile) -> String {
    format!("{} COINS     {} SCRAP", purse::coins(p), purse::scrap(p))
}

pub fn setup(_: &World) -> Vec<Item<Act>> {
    Vec::new()
}

pub fn brief(world: &World) -> Vec<Line> {
    let p = world.resource::<Profile>();
    let accent = oz_arcade::game::game().accent;
    let mut out = vec![big("WHIRL CITY", 24.0, accent), line("IN THIS TOWN TOPS DECIDE EVERYTHING, AND OVERWIND IS BUYING THE DISHES. WALK ABOUT, PLAY ITS PEOPLE, TAKE THEIR PARTS, MAKE A NAME."), gap()];
    if purse::begun(p) {
        let (level, xp) = purse::level(p);
        out.extend([pair("CHAPTER", CHAPTERS[story::now(p)].name), pair("THEY CALL YOU", purse::RANKS[purse::rank(p)].0), pair("LEVEL", level.to_string()), bar(if level < TOP_LEVEL { xp as f32 / purse::step(level) as f32 } else { 1.0 }, accent), pair("COINS", purse::coins(p).to_string()), pair("PARTS", format!("{} OF {}", purse::known(p), parts::count())), pair("BADGES", {
            // (Nobody above knows of the two below.)
            let of = if p.get("below") > 0 { folk::PEOPLES } else { DISTRICTS };
            format!("{} OF {of}", (0..of).filter(|d| purse::has_badge(p, *d)).count())
        }), pair("BEST ROW OF WINS", p.get("streak_most").to_string()), pair("TIME IN TOWN", format!("{} H {} MIN", p.get("minutes") / 60, p.get("minutes") % 60)), pair("PEOPLE BEATEN", format!("{} OF {}", purse::people(p), folk::FOLK)), pair("BATTLES WON", format!("{} OF {}", p.get("wins"), p.get("fights")))]);
        out.push(line("EVERYTHING IS SAVED BY ITSELF.").size(14.0).color(GREY));
    } else {
        out.push(line("YOU ARE NEW HERE. YOUR FIRST TOP IS ON THE HOUSE."));
    }
    out
}

// ---- Pages -----------------------------------------------------------------------------------------

pub fn page(world: &World, n: u8) -> View<Act> {
    let accent = oz_arcade::game::game().accent;
    let (p, r, s, at) = (world.resource::<Profile>(), world.resource::<Town>(), world.resource::<Pages>(), world.resource::<Shell>().cursor());
    let own = |label: &str, n: u16| Item::new(label, Act::Own(n));
    let mut v = View::new("", accent);
    match n {
        START => {
            v.title = "YOUR FIRST TOP".into();
            v.sub = "ALL THREE CAN WIN. TAKE THE ONE THAT SOUNDS LIKE YOU".into();
            v.clear = true;
            v.items = STARTERS.iter().enumerate().map(|(i, s)| own(s.0, STARTER + i as u16).value(["ATTACK", "GUARD", "STAMINA"][i])).collect();
            let (name, about, places) = STARTERS[at.min(2)];
            let b = Build::of(places);
            v.side = vec![big(name, 24.0, accent), line(about), gap()];
            v.side.extend(numbers(&b, None));
            v.side.push(gap());
            v.side.extend(b.parts.iter().flat_map(|id| id.part().rules.iter().map(|r| line(format!("{}: {}", id.part().name, r.told())).size(13.0).color(GOLD))));
            v.low = true;
        }
        BAG => {
            v.title = "THE BAG".into();
            v.sub = money(p);
            v.tabs = TABS.iter().enumerate().map(|(i, t)| (t.to_string(), i == s.tab)).collect();
            v.turners = world.resource::<Menu>().turners();
            bag(&mut v, p, s, at);
        }
        PICK => {
            let slot = Slot::ALL[s.slot];
            v.title = slot.name().into();
            v.sub = slot.about().into();
            v.clear = true;
            let now = purse::build(p);
            let all = purse::owned_by(p, slot, s.order);
            let menu = world.resource::<Menu>();
            let kept = all.get(at).is_some_and(|id| purse::kept(p, *id));
            v.foot = vec![(menu.accept(), "PUT IT IN".into()), (menu.back(), "BACK".into()), (menu.other(), format!("ORDER: {}", s.order.name())), (menu.extra(), if kept { "DO NOT KEEP ALL" } else { "KEEP ALL OF THESE" }.into())];
            v.items = all.iter().map(|id| part_row(p, *id, FIT).mark(now.part(slot) == *id)).collect();
            if let Some(id) = all.get(at) {
                let mut then = now;
                (then.parts[s.slot], then.levels[s.slot]) = (*id, purse::part_level(p, *id));
                then.stamps[s.slot] = purse::stamp(p, *id);
                v.side = about_mine(p, *id);
                if kept {
                    v.side.push(line("KEPT: NONE OF THESE IS EVER MELTED OR FORGED.").size(14.0).color(GOLD));
                }
                v.side.push(gap());
                v.side.extend(numbers(&then, Some(&now)));
                v.side.push(gap());
                v.side.extend(families(&then));
            }
        }
        TALK => talk(&mut v, world, p, r),
        CAFE => {
            v.title = Shop::Cafe.name().into();
            v.sub = money(p);
            v.items = purse::DRINKS.iter().enumerate().map(|(i, d)| {
                let left = purse::left(p, d.cup);
                let known = d.lasts == 0 && (0..folk::ALLEYS).all(|k| purse::court(p, k));
                let value = if left > 0 { format!("WARM FOR {left} MORE") } else if known { "NOTHING NEW".into() } else { format!("{} COINS", d.price) };
                own(d.name, DRINK + i as u16).value(value).lock(left > 0 || known || purse::coins(p) < d.price)
            }).collect();
            v.items.push(own("CARRY A PARCEL FOR THEM", JOB).value(if r.job.is_some() { "ONE AT A TIME" } else { "PAYS BY THE MINUTE" }).lock(r.job.is_some()));
            v.items.push(Item::new("THANKS, THAT IS ALL", Act::Back));
            if at == purse::DRINKS.len() {
                v.side = vec![big("A RUNNER WANTED", 22.0, accent), line("SOMEBODY ACROSS TOWN WAITS FOR SOMETHING, AND IT WILL NOT STAY WARM. FOLLOW THE BLUE MARK. THE QUICKER, THE MORE IT PAYS."), pair("BROUGHT SO FAR", p.get("jobs").to_string()), gap()];
            }
            if let Some(d) = purse::DRINKS.get(at) {
                v.side = vec![big(d.name, 22.0, accent), line(d.about), gap()];
            }
            let k = (city::epoch() as usize * 3) % folk::CHATTER.len();
            v.side.extend([line("HEARD AT THE NEXT TABLE:").size(14.0).color(GREY), line(format!("\"{}\"", folk::CHATTER[k])).size(15.0), line(format!("\"{}\"", folk::CHATTER[(k + 11) % folk::CHATTER.len()])).size(15.0)]);
        }
        TALE => {
            let c = &CHAPTERS[story::now(p)];
            v.clear = true;
            v.low = true;
            v.title = c.name.into();
            v.sub = format!("{} TELLS YOU", folk::person(c.who).name);
            v.items = vec![own("GO ON", ON)];
            v.side = c.told(p).iter().flat_map(|t| [line(*t).size(16.0), gap()]).collect();
            v.side.push(line(c.todo).size(17.0).color(GOLD));
        }
        RESULT => result(&mut v, world.resource::<Room>(), p, r, at),
        PACK_SHOP => {
            v.title = Shop::Packs.name().into();
            v.sub = money(p);
            v.items = PACKS.iter().enumerate().map(|(i, k)| {
                let free = purse::free_packs(p, i);
                own(k.name, PACK + i as u16).value(if free > 0 { format!("YOU HAVE {free}") } else { format!("{} COINS", k.price) }).lock(free == 0 && purse::coins(p) < k.price).mark(free > 0)
            }).collect();
            let waiting: i64 = (0..PACKS.len()).map(|k| purse::free_packs(p, k)).sum();
            if waiting > 1 {
                v.items.push(own("OPEN ALL YOU HAVE", ALL_PACKS).value(waiting.to_string()));
            }
            v.items.push(own("TRIBE", TRIBE).turns(Tribe::ALL[s.tribe].name()).color(Tribe::ALL[s.tribe].color()));
            let k = &PACKS[if at < PACKS.len() { at } else { 1 }];
            v.side = vec![big(k.name, 22.0, accent), line(k.about), gap()];
            v.side.extend(Rare::ALL.into_iter().zip(k.odds).filter(|(_, o)| *o > 0).map(|(r, o)| pair(r.name(), format!("{:.1}%", o as f32 / 10.0)).size(16.0).color(r.color())));
            v.side.extend([gap(), line("THE CHANCE OF EACH PART.").size(14.0).color(GREY), line(format!("SOMETHING EPIC OR BETTER WITHIN {} PACKS, FOR CERTAIN.", purse::dry(p))).size(14.0).color(GOLD), line("ONLY WHAT YOU WIN IN THE TOWN PAYS HERE.").size(14.0).color(GREY)]);
        }
        REVEAL => {
            v.clear = true;
            v.low = true;
            v.title = PACKS.get(s.of).map_or("OUT OF THE FORGE", |k| k.name).into();
            v.items = vec![own(if s.shown + 1 < s.pack.len() { "NEXT" } else { "DONE" }, NEXT)];
            if s.shown + 1 < s.pack.len() {
                v.items.push(own("ALL AT ONCE", ALL_NOW));
            }
            if let Some((id, new)) = s.pack.get(s.shown).filter(|_| s.age > 1.1) {
                v.sub = if *new { "NEW! " } else { "ONE MORE OF THESE" }.into();
                v.side = about(*id, purse::part_level(p, *id));
            } else {
                v.sub = format!("{} OF {}", s.shown + 1, s.pack.len());
            }
        }
        PARTS => {
            v.title = Shop::Parts.name().into();
            v.sub = money(p);
            let wares = purse::wares(purse::today());
            v.items = wares.iter().map(|id| {
                let price = id.part().rare.price();
                own(id.part().name, BUY + id.0).color(id.part().rare.color()).value(format!("{price} COINS")).lock(purse::coins(p) < price).mark(purse::has(p, *id) > 0)
            }).collect();
            if let Some(id) = wares.get(at) {
                v.side = about(*id, 1);
                v.side.extend([gap(), line(match purse::has(p, *id) { 0 => "YOU DO NOT HAVE THIS ONE.".into(), n => format!("YOU HAVE {n}.") }).size(14.0).color(GREY)]);
            }
            v.side.push(line("OTHER PARTS EVERY DAY.").size(14.0).color(GREY));
        }
        DISH_SHOP => {
            v.title = Shop::Arenas.name().into();
            v.sub = money(p);
            v.items = (0..OWNABLE as u8).map(|n| {
                let have = purse::has_arena(p, n);
                let price = purse::arena_price(n);
                arena_row(n, ARENA).value(if have { "YOURS".into() } else { format!("{price} COINS") }).lock(!have && purse::coins(p) < price)
            }).collect();
            v.side = about_arena(at as u8);
        }
        BENCH => {
            v.title = Shop::Bench.name().into();
            v.sub = money(p);
            let list = bench(p);
            v.items = vec![own("MELT ALL SPARE PARTS", MELT).value(format!("+{} SCRAP", purse::spares(p))).lock(purse::spares(p) == 0), own("THE FORGE", TO_FORGE).value("THREE INTO ONE BETTER")];
            v.items.extend(list.iter().map(|id| {
                let stamp = extras::stamp(purse::stamp(p, *id)).map_or(String::new(), |s| format!("{}   ", s.name));
                own(id.part().name, BETTER + id.0).color(id.part().rare.color()).value(format!("{stamp}LV {}", purse::part_level(p, *id)))
            }));
            match at.checked_sub(2).and_then(|i| list.get(i)) {
                Some(id) => v.side = about_mine(p, *id),
                None if at == 1 => v.side = vec![big("THE FORGE", 22.0, accent), line("THREE SPARE PARTS GO IN. ONE COMES OUT, ONE STEP RARER. NOBODY KNOWS WHICH.")],
                None => v.side = vec![big("SCRAP", 22.0, accent), line("PARTS YOU HAVE TWICE MELT DOWN. SCRAP MAKES THE OTHERS BETTER, UP TO LEVEL 5: MORE OF WHAT THEY GIVE AND DO.")],
            }
        }
        PIECE => {
            let id = s.piece.unwrap_or(purse::build(p).parts[0]);
            let level = purse::part_level(p, id);
            let cost = purse::upgrade_cost(p, id);
            v.title = id.part().name.into();
            v.sub = money(p);
            v.items = vec![own("MAKE IT BETTER", RAISE).value(cost.map_or("AS GOOD AS IT GETS".into(), |c| format!("LV {}   {c} SCRAP", level + 1))).lock(cost.is_none_or(|c| purse::scrap(p) < c))];
            let now = purse::stamp(p, id);
            v.items.extend(extras::STAMPS.iter().enumerate().map(|(n, e)| {
                let mine = now as usize == n + 1;
                own(e.name, STAMP + n as u16).color(e.rare.color()).value(if mine { "STRUCK".into() } else { format!("{} SCRAP", e.scrap()) }).lock(mine || purse::scrap(p) < e.scrap()).mark(mine)
            }));
            v.side = match at.checked_sub(1).and_then(|n| extras::STAMPS.get(n)) {
                Some(e) => {
                    let mut out = vec![big(e.name, 22.0, e.rare.color()), line(format!("{} STAMP", e.rare.name())).size(14.0).color(GREY)];
                    out.extend(e.told().into_iter().map(|t| line(t).color(GOLD)));
                    out.extend([gap(), line("A PART HOLDS ONE STAMP. A NEW ONE GOES OVER THE OLD.").size(14.0).color(GREY), gap()]);
                    out
                }
                None if level < MOST_LEVEL => {
                    let mut out = vec![big(format!("AT LEVEL {}", level + 1), 22.0, GOOD)];
                    out.extend(about(id, level + 1).into_iter().skip(2));
                    out.push(gap());
                    out
                }
                None => Vec::new(),
            };
            v.side.extend(about_mine(p, id));
        }
        FORGE => {
            v.title = "THE FORGE".into();
            v.sub = "THREE SPARE ONES BECOME ONE THAT IS RARER".into();
            v.items = Rare::ALL.into_iter().zip(Rare::ALL.into_iter().skip(1)).enumerate().map(|(n, (from, to))| {
                let have = doings::spares_of(p, from);
                own(&format!("{} TO {}", from.name(), to.name()), MOLTEN + n as u16).color(to.color()).value(format!("{have} SPARE")).lock(have < doings::MELTS as i64)
            }).collect();
            v.side = vec![big("THREE INTO ONE", 22.0, accent), line("ONLY SPARES GO IN: YOU KEEP ONE OF EACH. THE LOWEST LEVELS OF LUCK LIVE HERE, AND SO DO THE HIGHEST."), pair("FORGED SO FAR", p.get("forged").to_string())];
        }
        HAUL => {
            v.title = "ALL OF IT".into();
            let new = s.pack.iter().filter(|x| x.1).count();
            v.sub = format!("{} PARTS, {new} OF THEM NEW", s.pack.len());
            v.items = vec![own("DONE", DONE)];
            v.items.extend(s.pack.iter().map(|(id, new)| Item::new(id.part().name, Act::None).color(id.part().rare.color()).value(if *new { format!("NEW   {}", id.part().rare.name()) } else { id.part().rare.name().into() })));
            if let Some((id, _)) = s.pack.get(at.saturating_sub(1)) {
                v.side = about(*id, purse::part_level(p, *id));
            }
        }
        MAP => {
            v.title = "THE MAP".into();
            v.clear = true;
            v.sub = if r.job.is_some() { "NO TRAM WITH A PARCEL: THEY WANT IT RUN" } else { "THE TRAM TAKES YOU WHERE YOU HAVE BEEN ONCE" }.into();
            let menu = world.resource::<Menu>();
            v.foot = vec![(menu.accept(), "RIDE THERE".into()), (menu.extra(), "MARK THE WAY".into())];
            if world.resource::<Room>().online() {
                v.foot.push((menu.other(), "CALL FRIENDS THERE".into()));
            }
            v.foot.push((menu.back(), "BACK".into()));
            v.items = party::places(p).iter().map(|k| {
                let (been, far) = (party::been(p, *k), CITY.dishes[*k].distance(r.me.at.xz()));
                let other = crate::below::is(CITY.dishes[*k]) != crate::below::is(r.me.at.xz());
                let busy = r.at(*k as u8).is_some();
                own(party::place_name(*k), PLACE + *k as u16).lock(!been || r.job.is_some()).value(if !been { "WALK THERE ONCE".into() } else if busy { "THEY PLAY THERE".into() } else if other { "BY LIFT".into() } else if far < city::room(*k) { "YOU ARE HERE".into() } else { format!("{far:.0} M") })
            }).collect();
        }
        PARTY => friends(&mut v, world, r, s, at),
        CUPS => cups(&mut v, p, r, at),
        DEEP => deep(&mut v, p, s, at),
        FAVOUR => {
            v.clear = true;
            v.low = true;
            let who = if let Some(Near::Folk(n)) = r.talk { n } else { 0 };
            v.title = folk::person(who).name.into();
            v.items = vec![Item::new("GO ON", Act::Back)];
            if let Some((n, how)) = story::favour_of(p, who) {
                let f = &FAVOURS[n];
                v.sub = f.name.into();
                match how {
                    Stands::Open => {
                        v.items = vec![own("I WILL", PROMISE), Item::new("ANOTHER TIME", Act::Back)];
                        v.side = vec![line(f.asks), gap(), line(f.todo).color(GOLD), pair("PAYS", worth(f.coins, f.pack))];
                    }
                    Stands::Promised(have, need) => v.side = vec![line(f.asks), gap(), line(f.todo).color(GOLD), pair("SO FAR", format!("{have} OF {need}"))],
                    Stands::Kept => {
                        v.items = vec![own("YOU ARE WELCOME", PROMISE)];
                        v.side = vec![line(f.thanks), gap(), pair("THEY GIVE YOU", worth(f.coins, f.pack)).color(GOLD)];
                    }
                    Stands::Thanked => v.side = vec![line(f.thanks)],
                }
            }
        }
        _ => {
            v.title = "GIVE A SPARE PART".into();
            v.sub = "WHAT YOU HAVE TWICE".into();
            let all = spare(p);
            v.items = all.iter().map(|id| part_row(p, *id, HAND)).collect();
            if all.is_empty() {
                v.items.push(Item::new("YOU HAVE NOTHING TWICE", Act::Back));
            }
            if let Some(id) = all.get(at) {
                v.side = about(*id, 1);
            }
        }
    }
    v
}

/// Which of one's tops is in hand, by what is in its core.
fn top_row(p: &Profile) -> Item<Act> {
    let core = purse::build(p).part(Slot::Core).part();
    Item::new("TOP", Act::Own(TOP)).turns(format!("{} OF {}: {}", purse::chosen(p) + 1, purse::TOPS, core.name)).color(core.rare.color())
}

/// Who else is in town, and what one can say with one press.
fn friends(v: &mut View<Act>, world: &World, r: &Town, s: &Pages, at: usize) {
    let room = world.resource::<Room>();
    let own = |label: &str, n: u16| Item::new(label, Act::Own(n));
    v.title = "FRIENDS".into();
    if !room.online() {
        v.sub = "NOBODY BUT YOU IS IN THIS TOWN".into();
        v.items = vec![Item::new("OPEN THIS TOWN TO FRIENDS", Act::Open), Item::new("GO TO A FRIEND'S TOWN", Act::Go(Page::Online)), Item::new("NOT NOW", Act::Back)];
        v.side = vec![big("BETTER TOGETHER", 22.0, v.accent), line("YOU KEEP ALL YOU HAVE: YOUR PARTS, YOUR NAME AND YOUR STORY COME ALONG INTO ANY TOWN."), gap(), line("PLAY EACH OTHER, TWO AGAINST TWO, OR ALL AGAINST THE BIG ONE. GIVE EACH OTHER PARTS. EACH OPENS THEIR OWN CRATES AND TAKES THEIR OWN PRIZE: NOBODY TAKES ANYTHING FROM ANYBODY.")];
        return;
    }
    v.sub = match room.code() {
        Some(c) => format!("CODE  {c}"),
        None if room.hosting() => "YOUR TOWN. ITS CODE IS ON THE WAY".into(),
        None => "A FRIEND'S TOWN".into(),
    };
    let others: Vec<_> = room.seats().iter().filter(|s| s.id != room.me).collect();
    v.items = others.iter().map(|x| own(&x.name, FRIEND + x.id as u16).color(room.color(x.id)).value(party::doing(r, room, x.id)).lock(!x.here)).collect();
    v.items.push(own("SAY", PHRASE).turns(party::PHRASES[s.phrase % party::PHRASES.len()]));
    v.items.push(Item::new("SAY SOMETHING ELSE", Act::Go(Page::Typing(oz_arcade::shell::Field::Chat))));
    if room.code().is_some() {
        v.items.push(Item::new("COPY THE CODE", Act::Copy));
    }
    v.side = match others.get(at) {
        Some(x) => {
            let them = r.others.iter().find(|o| o.0 == x.id).map(|o| &o.1);
            let mut out = vec![big(x.name.clone(), 22.0, room.color(x.id)), pair("LEVEL", them.map_or(1, |o| o.level).to_string()), pair("LINE", if x.here { format!("{} MS", x.ping) } else { "BROKEN. IT MENDS BY ITSELF".into() })];
            if let Some(o) = them {
                out.push(pair("WHERE", party::whereabouts(o.at.xz())));
            }
            out
        }
        None if others.is_empty() => vec![big("NOBODY ELSE YET", 22.0, v.accent), line("SEND THEM THE CODE. THEY CAN COME AT ANY TIME.")],
        None => vec![big("SAID IN ONE PRESS", 22.0, v.accent), line("LEFT AND RIGHT CHOOSE THE WORDS.")],
    };
    let from = room.talk.len().saturating_sub(6);
    v.side.push(gap());
    v.side.extend(room.talk[from..].iter().map(|(who, what, _)| line(format!("{who}: {what}")).size(14.0).color(GREY)));
}

fn spare(p: &Profile) -> Vec<Id> {
    Slot::ALL.into_iter().flat_map(|s| purse::owned(p, s)).filter(|id| purse::has(p, *id) > 1).collect()
}

/// What can be worked on: what is in the top first, then all the rest.
fn bench(p: &Profile) -> Vec<Id> {
    let mut out = purse::build(p).parts.to_vec();
    let mut rest: Vec<Id> = parts::all().filter(|id| purse::has(p, *id) > 0 && !out.contains(id)).collect();
    rest.sort_by_key(|id| (std::cmp::Reverse(id.part().rare), id.0));
    out.extend(rest);
    out
}

fn part_row(p: &Profile, id: Id, act: u16) -> Item<Act> {
    let new = purse::is_new(p, id);
    let level = purse::part_level(p, id);
    let n = purse::has(p, id);
    let mut value = if new { "NEW   ".to_string() } else { String::new() };
    if level > 1 {
        value += &format!("LV {level}   ");
    }
    if n > 1 {
        value += &format!("X{n}   ");
    }
    if purse::kept(p, id) {
        value += "KEPT   ";
    }
    Item::new(id.part().name, Act::Own(act + id.0)).color(id.part().rare.color()).value(value + id.part().tribe.name())
}

fn arena_row(n: u8, act: u16) -> Item<Act> {
    let a = &ARENAS[n as usize];
    Item::new(a.name, Act::Own(act + n as u16)).color(a.rare.color())
}

fn about_arena(n: u8) -> Vec<Line> {
    let a = &ARENAS[(n as usize).min(OWNABLE - 1)];
    vec![big(a.name, 22.0, a.rare.color()), line(a.rare.name()).size(14.0).color(a.rare.color()), line(a.about), gap(), pair("ACROSS", format!("{:.1} M", a.radius * 2.0)), pair("GATES", a.gates.len().to_string()), pair("SLOPE", if a.pull > 2.0 { "STEEP" } else if a.pull > 1.0 { "GENTLE" } else { "FLAT" })]
}

fn bag(v: &mut View<Act>, p: &Profile, s: &Pages, at: usize) {
    let own = |label: &str, n: u16| Item::new(label, Act::Own(n));
    let accent = v.accent;
    match s.tab {
        0 => {
            v.clear = true;
            let b = purse::build(p);
            v.items = vec![top_row(p)];
            v.items.extend(Slot::ALL.map(|slot| {
                let id = b.part(slot);
                own(slot.name(), SLOT + slot as u16).turns(id.part().name).color(id.part().rare.color())
            }));
            v.items.push(own("TRY IT ON A DUMMY", TRY));
            v.items.push(own("PUT ONE TOGETHER FOR ME", MAKE).turns(AIMS[s.aim % AIMS.len()].name));
            if s.before.as_ref().is_some_and(|x| x.0 == purse::chosen(p)) {
                v.items.push(own("AS IT WAS BEFORE", UNDO));
            }
            if (1..=SLOTS).contains(&at) {
                v.side = about_mine(p, b.parts[at - 1]);
                v.side.push(gap());
            } else {
                v.side = vec![big("THIS TOP", 22.0, accent)];
            }
            v.side.extend(numbers(&b, None));
            v.side.push(gap());
            v.side.extend(families(&b));
            v.side.push(line("THREE PARTS OF ONE TRIBE WAKE SOMETHING, FIVE WAKE MORE.").size(13.0).color(GREY));
        }
        1 => {
            let slot = Slot::ALL[s.slot];
            v.items = vec![own("SLOT", ALBUM).turns(slot.name())];
            let all: Vec<Id> = parts::of_slot(slot).collect();
            v.items.extend(all.iter().map(|id| {
                let part = id.part();
                let have = purse::has(p, *id) > 0;
                Item::new(if have { part.name } else { "? ? ?" }, Act::None).color(if have { part.rare.color() } else { part.rare.color() * 0.25 }).value(if have { part.tribe.name() } else { part.rare.name() }).lock(!have)
            }));
            match at.checked_sub(1).and_then(|i| all.get(i)) {
                Some(id) if purse::has(p, *id) > 0 => v.side = about(*id, purse::part_level(p, *id)),
                Some(id) => v.side = vec![big("? ? ?", 22.0, GREY), line(format!("{} {}. SOMEBODY IN TOWN HAS IT, OR A PACK.", id.part().rare.name(), id.part().tribe.name()))],
                None => {
                    v.side = vec![big("EVERY PART THERE IS", 22.0, accent), pair("YOU HAVE", format!("{} OF {}", purse::known(p), parts::count())), gap()];
                    v.side.extend(Rare::ALL.map(|r| {
                        let of = |own: bool| parts::all().filter(|id| id.part().rare == r && (!own || purse::has(p, *id) > 0)).count();
                        pair(r.name(), format!("{} OF {}", of(true), of(false))).color(r.color())
                    }));
                }
            }
        }
        2 => {
            // Pairs one can hear first, then those one owns a half of.
            let (have, all) = (doings::duets(p), duet_list(p));
            v.items = all.iter().map(|n| {
                let d = &DUETS[*n];
                let known = doings::duet(p, *n);
                Item::new(if known { d.wakes.name } else { "? ? ?" }, Act::None).color(d.wakes.rare.color() * if known { 1.0 } else { 0.4 }).value(if known { "" } else if duet_ready(p, *n) { "YOU HAVE BOTH" } else { "" }).mark(known)
            }).collect();
            if let Some(n) = all.get(at) {
                let d = &DUETS[*n];
                let known = doings::duet(p, *n);
                v.side = vec![big(if known { d.wakes.name } else { "NOT HEARD YET" }, 22.0, d.wakes.rare.color())];
                for (id, name) in extras::pair(*n).into_iter().zip(d.parts) {
                    // (Of what one does not own only the place is told.)
                    let own = known || purse::has(p, id) > 0;
                    v.side.push(pair(id.slot().name(), if own { name } else { "? ? ?" }).color(if own { id.part().rare.color() } else { GREY }));
                }
                if known {
                    v.side.extend(d.wakes.told().into_iter().map(|t| line(t).size(15.0).color(GOLD)));
                } else if duet_ready(p, *n) {
                    v.side.push(line("PUT BOTH INTO ONE TOP AND LISTEN.").color(GOOD));
                }
                v.side.push(gap());
            }
            v.side.extend([pair("HEARD", format!("{have} OF {}", DUETS.len())), line("SOME TWO PARTS WAKE SOMETHING TOGETHER THAT NEITHER HAS ALONE.").size(14.0).color(GREY)]);
        }
        3 => {
            let has = purse::talents(p);
            let left = purse::points_left(p);
            v.items = (0..TALENTS).map(|i| own(TALENT_LIST[i].name, TALENT + i as u16).value(format!("{} OF {RANKS}", has[i])).lock(left < 1 || has[i] >= RANKS).mark(has[i] > 0)).collect();
            v.items.push(own("TAKE ALL POINTS BACK", FORGET).lock(has == [0; TALENTS]));
            let (level, xp) = purse::level(p);
            v.side = vec![big(format!("LEVEL {level}"), 22.0, accent), bar(if level < TOP_LEVEL { xp as f32 / purse::step(level) as f32 } else { 1.0 }, accent), pair("POINTS TO SPEND", left.to_string()).color(if left > 0 { GOOD } else { GREY }), gap()];
            if let Some(t) = TALENT_LIST.get(at) {
                v.side.extend([big(t.name, 20.0, GOLD), line(format!("{}, EACH TIME.", t.about))]);
            }
            v.side.extend([gap(), line("EVERY LEVEL BRINGS A POINT AND A PACK.").size(14.0).color(GREY)]);
        }
        4 => {
            let (level, now) = (purse::level(p).0, purse::trick(p));
            v.items = TRICKS.iter().enumerate().map(|(i, t)| own(t.name, TRICK + i as u16).value(if t.level > level { format!("LEVEL {}", t.level) } else if i == now as usize { "YOURS".into() } else { String::new() }).lock(t.level > level).mark(i == now as usize)).collect();
            if let Some(t) = TRICKS.get(at) {
                v.side = vec![big(t.name, 22.0, accent), pair("COSTS", format!("{:.0} CHARGE", t.cost)), gap()];
                v.side.extend(t.does.iter().map(|e| line(e.told()).color(GOLD)));
            }
            v.side.extend([gap(), line("A SMALL MOVE OF YOUR OWN, WHATEVER TOP YOU PLAY. IT TAKES CHARGE FROM YOUR SPECIAL.").size(14.0).color(GREY)]);
        }
        5 => {
            let now = purse::my_arena(p);
            v.items = (0..OWNABLE as u8).map(|n| arena_row(n, ARENA).value(if n == now { "LAID OUT" } else if purse::has_arena(p, n) { "" } else { "NOT YOURS YET" }).lock(!purse::has_arena(p, n)).mark(n == now)).collect();
            v.side = about_arena(at as u8);
            v.side.extend([gap(), line("WHOEVER ASKS FOR A BATTLE LAYS OUT THE DISH. PICK ONE THAT SUITS YOUR TOP.").size(14.0).color(GREY)]);
        }
        7 => {
            let followed = story::followed(p);
            // Those promised first, then what is known of the rest.
            let mut all: Vec<(usize, Stands)> = (0..FAVOURS.len()).filter_map(|n| story::stands(p, n).map(|s| (n, s))).collect();
            all.sort_by_key(|(_, s)| match s { Stands::Kept => 0, Stands::Promised(..) => 1, Stands::Open => 2, Stands::Thanked => 3 });
            v.items = all.iter().map(|(n, s)| Item::new(if *s == Stands::Open { folk::person(FAVOURS[*n].who).name } else { FAVOURS[*n].name }, if matches!(s, Stands::Promised(..) | Stands::Kept) { Act::Own(FOLLOW + *n as u16) } else { Act::None }).value(match s {
                _ if followed == Some(*n) => "YOU FOLLOW THIS".into(),
                Stands::Open => "WANTS A WORD".into(),
                Stands::Promised(have, need) => format!("{have} OF {need}"),
                Stands::Kept => "GO AND TELL THEM".into(),
                Stands::Thanked => "DONE".into(),
            }).mark(*s == Stands::Thanked)).collect();
            if let Some((n, s)) = all.get(at) {
                let f = &FAVOURS[*n];
                v.side = vec![big(folk::person(f.who).name, 22.0, accent), line(where_is(f.who)).size(14.0).color(GREY), gap()];
                v.side.extend(match s {
                    Stands::Open => vec![line("GO AND ASK WHAT IT IS.")],
                    Stands::Thanked => vec![line(f.thanks)],
                    _ => vec![line(f.asks), line(f.todo).color(GOLD), pair("PAYS", worth(f.coins, f.pack)), line("CHOOSE IT, AND THE GOLDEN MARK SHOWS THE WAY.").size(14.0).color(GREY)],
                });
                v.side.push(gap());
            }
            if all.is_empty() {
                v.items = vec![Item::new("NOBODY ASKS A STRANGER", Act::None)];
            }
            v.side.push(pair("THANKED BY", format!("{} OF {}", story::thanked(p), FAVOURS.len())));
        }
        8 => {
            let now = story::now(p);
            v.items = (0..=now).rev().map(|n| Item::new(CHAPTERS[n].name, if n == now { Act::Own(FOLLOW_STORY) } else { Act::None }).value(if n == now && story::followed(p).is_some() { "FOLLOW THIS AGAIN" } else if n == now { "NOW" } else { "DONE" }).mark(n < now)).collect();
            let c = &CHAPTERS[now - at.min(now)];
            v.side = vec![line(story::act(now - at.min(now))).size(14.0).color(GOLD), big(c.name, 22.0, accent), line(folk::person(c.who).name).size(14.0).color(GREY), gap()];
            v.side.extend(c.told(p).iter().map(|t| line(*t).size(15.0)));
            v.side.extend([gap(), line(c.todo).color(GOLD)]);
        }
        _ => {
            v.items = purse::bounties(p).iter().map(|(n, done)| Item::new(BOUNTIES[*n].name, Act::None).value(format!("{done} OF {}", BOUNTIES[*n].need))).collect();
            if let Some((n, done)) = purse::bounties(p).get(at) {
                let b = &BOUNTIES[*n];
                v.side = vec![big(b.name, 22.0, accent), bar(*done as f32 / b.need as f32, accent), pair("PAYS", format!("{} COINS{}", b.coins, b.pack.map_or(String::new(), |k| format!(" AND A {}", PACKS[k].name)))), gap()];
            }
            let (rank, rep) = (purse::rank(p), purse::rep(p));
            v.side.push(big(format!("THEY CALL YOU {}", purse::RANKS[rank].0), 20.0, GOLD));
            if let Some(next) = purse::RANKS.get(rank + 1) {
                v.side.push(pair(format!("UNTIL {}", next.0), format!("{rep} OF {}", next.1)).size(15.0));
            }
            v.side.push(gap());
            for d in 0..folk::PEOPLES {
                // (Nobody speaks of those below before one has been there.)
                if d >= DISTRICTS && p.get("below") == 0 {
                    continue;
                }
                let (t, have) = (HOMES[d], purse::has_badge(p, d));
                let chief = folk::person(folk::chief(d)).name;
                v.side.push(pair(format!("{}: {chief}", DISTRICT_NAMES[d]), if have { "YOURS".into() } else { format!("{} OF {}", purse::beaten_in(p, d).min(purse::FOLLOWERS), purse::FOLLOWERS) }).size(15.0).color(if have { t.color().lerp(Vec3::ONE, 0.3) } else { GREY }));
            }
        }
    }
}

pub const DISTRICT_NAMES: [&str; folk::PEOPLES] = ["THE YARD", "HIGH TERRACE", "COLD STORE", "POWER ROW", "FOUNDRY LANE", "THE UNDERSIDE", "THE GROTTO", "THE BELFRY"];

/// Where somebody is found, in words.
pub fn where_is(n: u8) -> String {
    match folk::side(n) {
        Side::Alley => match city::site_of(n) { s if s >= city::HIDDEN => folk::COURTS[s - city::HIDDEN].into(), _ => "BEHIND THE HOUSES".into() },
        Side::Corpo => match city::site_of(n) { city::TOWER_SITE => "BEFORE THE GLASS TOWER".into(), s => GREEN_NAMES[(s - doings::GREENS) % 3].into() },
        Side::Cord => "THE PLAZA".into(),
        _ => DISTRICT_NAMES[folk::district(n)].into(),
    }
}
pub const GREEN_NAMES: [&str; 3] = ["THE WEST GREEN", "THE SOUTH GREEN", "THE NORTH-EAST GREEN"];

/// Coins and a pack, in words.
fn worth(coins: i64, pack: Option<usize>) -> String {
    format!("{coins} COINS{}", pack.map_or(String::new(), |k| format!(" AND A {}", PACKS[k].name)))
}
fn duet_ready(p: &Profile, n: usize) -> bool {
    extras::pair(n).iter().all(|id| purse::has(p, *id) > 0)
}
/// Duets as the bag lists them: heard, possible, half possible, the rest.
fn duet_list(p: &Profile) -> Vec<usize> {
    let mut all: Vec<usize> = (0..DUETS.len()).collect();
    all.sort_by_key(|n| if doings::duet(p, *n) { 0 } else { 3 - extras::pair(*n).iter().filter(|id| purse::has(p, **id) > 0).count() });
    all
}

fn talk(v: &mut View<Act>, world: &World, p: &Profile, r: &Town) {
    let room = world.resource::<Room>();
    let own = |label: &str, n: u16| Item::new(label, Act::Own(n));
    v.clear = true;
    v.low = true;
    let dish = own("THE DISH", DISH).turns(ARENAS[purse::my_arena(p) as usize].name);
    match r.talk {
        Some(Near::Folk(n)) => {
            let who = folk::person(n);
            let beaten = purse::beaten(p, n);
            let card = folk::card(n, beaten);
            v.title = who.name.into();
            v.sub = who.says.into();
            let no = purse::refusal(p, n).or_else(|| (p.get(&format!("rest{n}")) > city::epoch()).then(|| "I NEED A FEW MINUTES TO MEND MY TOP.".into()));
            v.items.push(own(if beaten > 0 { "PLAY AGAIN" } else { "PLAY" }, PLAY).lock(no.is_some()));
            for (id, pose) in &r.others {
                if pose.at.distance(r.me.at) < 14.0 && !r.playing(crate::battle::Who::Player(*id)) {
                    v.items.push(own(&format!("TWO AGAINST TWO WITH {}", room.name(*id)), WITH + *id as u16).lock(no.is_some()));
                }
            }
            if let Some((_, how)) = story::favour_of(p, n).filter(|f| f.1 != Stands::Thanked) {
                v.items.insert(if how == Stands::Kept { 0 } else { 1 }, own(match how { Stands::Kept => "IT IS DONE", Stands::Promised(..) => "WHAT WAS IT YOU WANTED?", _ => "IS SOMETHING THE MATTER?" }, FAVOR));
            }
            v.items.extend([top_row(p), dish]);
            v.items.push(Item::new("NOT NOW", Act::Back));
            let title: String = if folk::side(n) == Side::Alley { format!("PLAYS IN {}. WINNING COUNTS DOUBLE FOR YOUR NAME", folk::COURTS[city::site_of(n) - city::HIDDEN]) } else if folk::side(n) == Side::Corpo { "OVERWIND. THEY PAY FIVE TIMES WHAT OTHERS DO".into() } else if n == folk::LAST { "THE LAST ONE".into() } else if folk::champion(n) { format!("CHAMPION OF {}", DISTRICT_NAMES[folk::district(n)]) } else { DISTRICT_NAMES[folk::district(n)].into() };
            v.side = vec![big(format!("LEVEL {}", card.level), 22.0, v.accent), line(title).size(15.0)];
            if let Some(no) = no {
                v.side.push(line(no).color(GOLD));
            }
            if folk::eager(n, r.t) {
                v.side.push(line("ITCHING FOR A BATTLE: HALF AS MUCH AGAIN IF YOU WIN").size(14.0).color(GOOD));
            }
            let wager = purse::wager(p, n);
            if wager > 0 {
                v.side.push(line(format!("LOSE, AND YOU PAY {wager} COINS")).size(14.0).color(Vec3::new(1.0, 0.45, 0.35)));
            }
            v.side.extend([gap(), line("AT STAKE: THREE OF THESE, YOU KEEP ONE").size(14.0).color(GREY)]);
            v.side.extend(card.build.parts.iter().map(|id| pair(id.part().name, if purse::has(p, *id) > 0 { id.part().rare.name().to_string() } else { format!("NEW   {}", id.part().rare.name()) }).size(16.0).color(id.part().rare.color())));
            if beaten > 0 {
                v.side.push(line(format!("YOU BEAT THEM {} TIME{}. THEY LEARNED FROM IT.", beaten, if beaten > 1 { "S" } else { "" })).size(14.0).color(GREY));
            }
        }
        Some(Near::Friend(id)) => {
            v.title = room.name(id);
            let them = r.others.iter().find(|o| o.0 == id).map(|o| &o.1);
            let level = them.map_or(1, |o| o.level);
            let plays = r.playing(crate::battle::Who::Player(id));
            // (Nobody goes down before the lift moves for them.)
            let shut = p.get("below") == 0 && them.is_some_and(|o| crate::below::is(o.at.xz()));
            v.items = vec![own("PLAY AGAINST THEM", PLAY).lock(plays)];
            if them.is_some_and(|o| plays || o.at.distance(r.me.at) > 14.0) {
                // (First what can be done now.)
                v.items.insert(if plays { 0 } else { 1 }, own(if plays { "WATCH THEM PLAY" } else { "GO TO THEM" }, VISIT).lock(shut || r.job.is_some()).value(if shut { "THE LIFT IS SHUT" } else if r.job.is_some() { "NOT WITH A PARCEL" } else { "" }));
                v.items.push(own("SHOW ME THE WAY", WAY_TO));
            }
            v.items.extend([top_row(p), dish, own("GIVE A SPARE PART", GIVING), Item::new("NOT NOW", Act::Back)]);
            v.sub = party::doing(r, room, id);
            v.side = vec![big(format!("LEVEL {level}"), 22.0, room.color(id)), line("NOTHING IS AT STAKE BETWEEN FRIENDS, BUT BOTH ARE PAID."), gap(), line("TO PLAY TOGETHER, STAND NEXT TO EACH OTHER AND TALK TO SOMEBODY, OR JOIN AT THE GREAT DISH ON THE PLAZA.").size(14.0).color(GREY)];
        }
        _ => v.items = vec![Item::new("GO ON", Act::Back)],
    }
}

fn result(v: &mut View<Act>, room: &Room, p: &Profile, r: &Town, at: usize) {
    let own = |label: &str, n: u16| Item::new(label, Act::Own(n));
    v.clear = true;
    v.low = true;
    let Some(last) = &r.last else {
        v.items = vec![Item::new("GO ON", Act::Back)];
        return;
    };
    v.title = match last.badge {
        Some(d) => format!("{} IS YOURS", DISTRICT_NAMES[d]),
        None if last.won => "YOU WIN".into(),
        None => "NOT THIS TIME".into(),
    };
    match last.kind {
        Kind::Cup(n, round) => v.title = if last.trophy.is_some() { format!("{} IS YOURS", TROPHIES[n as usize].name) } else if last.won { format!("ROUND {} IS WON", round + 1) } else { format!("OUT IN ROUND {}", round + 1) },
        Kind::Deep(FIRST_FLOOR) if last.won => v.title = "IT SPINS NO MORE".into(),
        Kind::Deep(n) if n != FIRST_FLOOR => v.title = if last.won { format!("FLOOR {n} IS BEHIND YOU") } else if last.went.over { format!("IT ENDS ON FLOOR {n}") } else { format!("FLOOR {n} THROWS YOU BACK") },
        _ => {}
    }
    let choosing = last.won && !last.prize.is_empty() && last.taken.is_none();
    v.sub = if choosing { "TAKE ONE OF THEIR PARTS".into() } else if let Some(id) = last.taken { format!("{} IS IN YOUR BAG", id.part().name) } else if let Kind::Deep(_) = last.kind {
        if last.went.over { "YOU WAKE UP BY THE WELL. WHAT YOU WON STAYS YOURS".into() } else if last.went.record { "NOBODY YOU KNOW HAS BEEN THIS FAR".into() } else if last.won { "IT GOES ON DOWN".into() } else { format!("{} LEFT TO LOSE", doings::lives(p)) }
    } else if last.won { "THE STREET SAW IT".into() } else if last.lost > 0 { format!("THAT COST YOU {} COINS. YOUR PARTS STAY YOURS", last.lost) } else { "NOTHING LOST. YOUR PARTS STAY YOURS".into() };
    if choosing {
        v.items = last.prize.iter().enumerate().map(|(i, id)| own(id.part().name, PRIZE + i as u16).color(id.part().rare.color()).value(if purse::has(p, *id) > 0 { "" } else { "NEW" })).collect();
        if let Some(id) = last.prize.get(at) {
            v.side = about(*id, purse::part_level(p, *id));
            v.side.push(gap());
        }
    } else {
        v.items = vec![Item::new("GO ON", Act::Back)];
        if (matches!(last.kind, Kind::Cup(..)) && doings::cup(p).is_some()) || (matches!(last.kind, Kind::Deep(_)) && doings::floor(p).is_some()) {
            v.items = vec![own(if last.won { "ON" } else { "ONCE MORE" }, ONWARD)];
        }
        // Whoever asks for another one is answered here at once.
        if let Some((from, ..)) = r.asks.last() {
            v.items.insert(0, own(&format!("{} WANTS ANOTHER ONE: YES", room.name(*from)), YES).color(room.color(*from)));
        } else if let Some(id) = last.friend.filter(|_| last.kind == Kind::Friends || matches!(last.kind, Kind::Trainer(_)) && !last.won) {
            v.items.push(own(&format!("AGAIN, WITH {}", room.name(id)), AGAIN));
        } else if (!last.won && matches!(last.kind, Kind::Trainer(_))) || last.kind == Kind::Open {
            v.items.push(own("AGAIN", AGAIN));
        }
        v.items.push(own("OPEN THE BAG", NEXT));
    }
    let w = &last.reward;
    v.side.extend([pair("COINS", format!("+{}", w.coins)).color(GOLD), pair("EXPERIENCE", format!("+{}", w.xp))]);
    if w.rep != 0 {
        v.side.push(pair("REPUTATION", format!("{:+}", w.rep)).color(Vec3::new(0.75, 0.6, 1.0)));
    }
    if let Some(k) = w.rank {
        v.side.push(big(format!("NOW THEY CALL YOU {}", purse::RANKS[k].0), 19.0, Vec3::new(0.8, 0.65, 1.0)));
    }
    let (level, xp) = purse::level(p);
    v.side.push(bar(if level < TOP_LEVEL { xp as f32 / purse::step(level) as f32 } else { 1.0 }, v.accent));
    if w.levels > 0 {
        v.side.push(big(format!("LEVEL {level}! A POINT FOR A TALENT"), 19.0, GOOD));
    }
    v.side.extend(w.bounties.iter().map(|b| line(format!("TASK DONE: {b}")).color(GOOD)));
    v.side.extend(w.packs.iter().map(|k| pair(PACKS[*k].name, "+1").color(GOLD)));
    if !choosing {
        let t = &last.tally;
        v.side.push(gap());
        v.side.extend([("SMASHES", t.smashes), ("PARRIES", t.parries), ("SLAMS", t.slams), ("DODGES", t.dodges), ("PERFECT RIPS", t.perfects), ("MOST IN A ROW", t.combo)].into_iter().filter(|x| x.1 > 0).map(|(name, n)| pair(name, n.to_string()).size(15.0)));
    }
}

/// The three cups of a green, or the round one is in.
fn cups(v: &mut View<Act>, p: &Profile, r: &Town, at: usize) {
    let own = |label: &str, n: u16| Item::new(label, Act::Own(n));
    let site = if let Some(Near::Dish(n)) = r.talk { n as usize } else { doings::GREENS };
    v.title = GREEN_NAMES[site.saturating_sub(doings::GREENS) % 3].into();
    v.sub = money(p);
    v.clear = true;
    v.low = true;
    let on = doings::cup(p);
    if let Some((n, round)) = on {
        let t = &TROPHIES[n];
        v.title = t.name.into();
        v.sub = format!("ROUND {} OF {}", round + 1, doings::ROUNDS);
        v.items = vec![own(if round + 1 == doings::ROUNDS { "THE LAST ONE" } else { "NEXT, PLEASE" }, ONWARD), Item::new("LET THEM WAIT", Act::Back), own("LEAVE THE CUP", QUIT)];
        v.side = vec![big(t.name, 22.0, t.metal), line(t.about), gap()];
        v.side.extend((0..doings::ROUNDS).map(|k| pair(format!("ROUND {}", k + 1), if k < round { "WON".into() } else { format!("LEVEL {}", doings::cup_foe(n as u8, k, 1).level) }).color(if k < round { GOOD } else if k == round { Vec3::ONE } else { GREY })));
        return;
    }
    let all: Vec<_> = doings::cups_at(site).collect();
    v.items = all.iter().map(|(n, t)| {
        let ok = purse::rank(p) >= t.rank;
        own(t.name, CUP + *n as u16).color(t.metal).value(if ok { format!("{} COINS TO ENTER", t.fee) } else { format!("FOR {}", purse::RANKS[t.rank].0) }).lock(!ok || purse::coins(p) < t.fee).mark(doings::won(p, *n) > 0)
    }).collect();
    v.items.extend([own("FREE FOR ALL", FREE).value("FOUR TOPS, ONE WINNER"), Item::new("NOT NOW", Act::Back)]);
    v.side = match all.get(at) {
        Some((n, t)) => vec![big(t.name, 22.0, t.metal), line(t.about), gap(), pair("PLAYED IN", ARENAS[t.arena as usize].name), pair("LEVEL", format!("{} TO {}", t.level, doings::cup_foe(*n as u8, doings::ROUNDS - 1, 1).level)), pair("THE CUP PAYS", worth(if doings::won(p, *n) > 0 { t.coins / 2 } else { t.coins }, (doings::won(p, *n) == 0).then_some(t.pack))).color(GOLD), gap(), line("THREE IN A ROW. LOSE ONE, AND YOU ARE OUT.").size(14.0).color(GREY)],
        None => vec![big("CUPS", 22.0, v.accent), pair("ON YOUR SHELF", format!("{} OF {}", doings::trophies(p), TROPHIES.len()))],
    };
}

/// The well: begin, choose a gift, go on, or decide what the story asks.
fn deep(v: &mut View<Act>, p: &Profile, s: &Pages, at: usize) {
    let own = |label: &str, n: u16| Item::new(label, Act::Own(n));
    v.title = "THE DEEP".into();
    v.clear = true;
    v.low = true;
    let goal = CHAPTERS[story::now(p)].goal;
    if goal == Goal::Choose && story::choice(p).is_none() && p.get("chapter_told") > 0 {
        v.title = "ONE TURN LEFT".into();
        v.sub = "SIX PINS IN YOUR HAND. ONLY YOU CAN SAY".into();
        v.items = vec![own("PULL THE PINS. LET IT PLAY", FATE), own("LEAVE THEM IN. LET IT SLEEP", FATE + 1), Item::new("LET ME THINK", Act::Back)];
        v.side = vec![line(["IT WAKES, SPENDS ITS LAST TURN ON YOU, AND LIES DOWN FOR GOOD.", "IT KEEPS ITS LAST TURN FOR SOMEBODY, SOME DAY. YOU WILL MEET ITS DREAM.", "IT HAS WAITED THREE THOUSAND YEARS. IT CAN WAIT FOR YOU."][at.min(2)])];
        return;
    }
    let Some(floor) = doings::floor(p) else {
        let starts = doings::starts(p);
        let from = starts[s.from % starts.len()];
        v.sub = "FLOOR AFTER FLOOR, AND NOBODY KNOWS HOW MANY".into();
        v.items = vec![own("GO DOWN", DOWN)];
        if starts.len() > 1 {
            v.items.push(own("BEGIN ON FLOOR", FROM).turns(from.to_string()));
        }
        if goal == Goal::First || p.get("first") > 0 {
            v.items.insert(0, own("THE FIRST TOP", BOON + 3).color(GOLD));
        }
        v.items.push(Item::new("NOT NOW", Act::Back));
        v.side = vec![line("ON EACH FLOOR SOMEBODY WAITS. BEAT THEM, AND CHOOSE ONE OF THREE THINGS THAT LIE THERE. THEY WORK DOWN HERE ONLY."), line("LOSE THREE TIMES, AND YOU WAKE UP BY THE WELL. EVERY TENTH FLOOR HAS A GUARDIAN. BEATING ONE GIVES A LIFE BACK."), gap(), pair("DEEPEST SO FAR", format!("FLOOR {}", doings::deepest(p))).color(GOLD)];
        return;
    };
    v.title = format!("FLOOR {floor}");
    v.sub = format!("{} TO LOSE     DEEPEST: {}", doings::lives(p), doings::deepest(p));
    let have = doings::boons(p);
    if doings::choosing(p) {
        let three = doings::offers(p);
        v.items = three.iter().enumerate().filter_map(|(k, n)| extras::boon(*n).map(|b| own(b.name, BOON + k as u16).color(b.rare.color()).value(b.rare.name()))).collect();
        if let Some(b) = three.get(at).and_then(|n| extras::boon(*n)) {
            v.side = vec![big(b.name, 22.0, b.rare.color())];
            v.side.extend(b.told().into_iter().map(|t| line(t).color(GOLD)));
        }
    } else {
        v.items = vec![own(if crate::battle::boss(floor) { "FACE THE GUARDIAN" } else { "NEXT, PLEASE" }, ONWARD), Item::new("REST A WHILE", Act::Back), own("GIVE UP THE WAY DOWN", QUIT)];
        v.side = vec![pair("WAITS HERE", format!("LEVEL {}", doings::floor_foe(floor, 1).level))];
    }
    if have.iter().any(|n| extras::boon(*n).is_some()) {
        v.side.extend([gap(), line("WITH YOU ON THE WAY:").size(14.0).color(GREY)]);
    }
    v.side.extend(have.iter().filter_map(|n| extras::boon(*n)).map(|b| line(b.name).size(14.0).color(b.rare.color())));
}

// ---- What pressing does ------------------------------------------------------------------------------

pub fn act(world: &mut World, n: u16, by: i32) {
    world.resource_scope(|world, mut shell: Mut<Shell>| {
        world.resource_scope(|world, mut p: Mut<Profile>| {
            world.resource_scope(|world, mut s: Mut<Pages>| {
                world.resource_scope(|world, mut r: Mut<Town>| {
                    let mut room = world.resource_mut::<Room>();
                    press(&mut shell, &mut p, &mut s, &mut r, &mut room, n, by);
                    p.save();
                });
            });
        });
    });
}

fn round(n: usize, by: i32, of: usize) -> usize {
    (n as i32 + if by == 0 { 1 } else { by.signum() }).rem_euclid(of as i32) as usize
}

fn seed_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}
/// Everything that came out side by side, the best first.
fn lay_out(s: &mut Pages, r: &mut Town) {
    s.pack.sort_by_key(|x| (std::cmp::Reverse(x.0.part().rare), !x.1));
    // (Told once: what one saw coming out of a single pack was told then.)
    if s.shown == 0 && s.age == 0.0 {
        r.boasts.extend(s.pack.iter().filter_map(|x| party::found(x.0)));
    }
    (s.shown, s.age) = (0, 0.0);
}

/// The same page anew, so the cursor starts at its top.
fn again(shell: &mut Shell, page: u8) {
    shell.back();
    shell.go(Page::Game(page));
}
/// Tells of a duet the first time it is heard.
fn sing(p: &mut Profile, r: &mut Town, shell: &mut Shell) {
    if let Some(n) = doings::listen(p) {
        r.said.push(Event::Duet(n));
        shell.say(format!("A DUET! {}: {}", DUETS[n].wakes.name, DUETS[n].wakes.told().join(". ")));
    }
}

fn press(shell: &mut Shell, p: &mut Profile, s: &mut Pages, r: &mut Town, room: &mut Room, n: u16, by: i32) {
    let page = shell.page();
    match n {
        TAB_ACT => {
            s.tab = if by.abs() > 100 { round(s.tab, by, TABS.len()) } else { (by as usize).saturating_sub(1).min(TABS.len() - 1) };
            // (A new page, so the cursor starts at its top.)
            shell.back();
            shell.go(Page::Game(BAG));
        }
        STARTER..SLOT => {
            purse::begin(p, (n - STARTER) as usize);
            shell.back();
        }
        // (What the two other buttons do depends on the page: `by` is where the cursor is.)
        OTHER_ACT if page == Some(Page::Game(PICK)) => {
            s.order = Order::ALL[(s.order as usize + 1) % Order::ALL.len()];
            again(shell, PICK);
        }
        EXTRA_ACT if page == Some(Page::Game(PICK)) => {
            if let Some(id) = s.under(p, by.max(0) as usize) {
                let yes = !purse::kept(p, id);
                purse::keep(p, id, yes);
            }
        }
        EXTRA_ACT | OTHER_ACT => {
            if let Some(k) = party::places(p).get(by.max(0) as usize) {
                let at = CITY.dishes[*k];
                if n == EXTRA_ACT {
                    r.way = Some(at);
                    shell.say(format!("THE PINK MARK LEADS TO {}", party::place_name(*k)));
                } else {
                    room.say(&Say::Mark { at: at.into(), what: party::Point::Dish(*k as u8) });
                    room.chat(&format!("COME TO {}!", party::place_name(*k)));
                    shell.say("THEY SEE IT ON THEIR MAPS");
                }
            }
        }
        FOLLOW_STORY => {
            story::follow(p, None);
            shell.say("THE GOLDEN MARK SHOWS THE WAY OF THE STORY");
        }
        FOLLOW..FRIEND => {
            let k = (n - FOLLOW) as usize;
            let to = if story::followed(p) == Some(k) { None } else { Some(k) };
            story::follow(p, to);
            shell.say(if to.is_some() { "THE GOLDEN MARK SHOWS THE WAY" } else { "BACK TO THE STORY" });
        }
        FRIEND..PLACE => {
            r.talk = Some(Near::Friend((n - FRIEND) as u8));
            shell.go(Page::Game(TALK));
        }
        PLACE..PHRASE => {
            r.travel((n - PLACE) as usize);
            shell.close();
        }
        PHRASE => {
            if by == 0 {
                room.chat(party::PHRASES[s.phrase % party::PHRASES.len()]);
            } else {
                s.phrase = round(s.phrase % party::PHRASES.len(), by, party::PHRASES.len());
            }
        }
        MAKE if by != 0 => s.aim = round(s.aim % AIMS.len(), by, AIMS.len()),
        MAKE => {
            let was = purse::build(p);
            let new = fitter::best(p, &AIMS[s.aim % AIMS.len()]);
            if new.parts == was.parts {
                shell.say("IT CANNOT BE DONE BETTER WITH WHAT YOU HAVE");
            } else {
                s.before = Some((purse::chosen(p), was));
                new.parts.into_iter().for_each(|id| purse::fit(p, id));
                r.said.push(Event::Struck);
                sing(p, r, shell);
            }
        }
        UNDO => {
            if let Some((_, was)) = s.before.take() {
                was.parts.into_iter().for_each(|id| purse::fit(p, id));
            }
        }
        TRY => {
            room.say(&Say::Practice { arena: purse::my_arena(p), near: r.me.at.xz().into() });
            shell.close();
        }
        ALL_PACKS => {
            s.pack.clear();
            for k in 0..PACKS.len() {
                while purse::free_packs(p, k) > 0 {
                    let Some(out) = purse::open(p, k, Some(Tribe::ALL[s.tribe]), &mut Rng::new(seed_now())) else { break };
                    s.pack.extend(out);
                }
            }
            lay_out(s, r);
            r.said.push(Event::Struck);
            shell.go(Page::Game(HAUL));
        }
        ALL_NOW => {
            lay_out(s, r);
            again(shell, HAUL);
        }
        DONE => {
            s.pack.clear();
            shell.back();
        }
        VISIT => {
            if let Some(id) = party::friend(r) {
                r.go_to(id);
            }
            shell.close();
        }
        WAY_TO => {
            if let Some(o) = party::friend(r).and_then(|id| r.others.iter().find(|o| o.0 == id)) {
                r.way = Some(o.1.at.xz());
            }
            shell.close();
        }
        YES => {
            if let Some((from, ..)) = r.asks.pop() {
                room.say(&Say::Yes(from));
            }
            shell.close();
        }
        TOP => p.set("top", round(purse::chosen(p) as usize, by, purse::TOPS as usize) as i64),
        ALBUM => s.slot = round(s.slot, by, SLOTS),
        FORGET => purse::unlearn(p),
        NEXT if page == Some(Page::Game(REVEAL)) => {
            s.age = 0.0;
            s.shown += 1;
            if s.shown >= s.pack.len() {
                s.pack.clear();
                shell.back();
            }
        }
        NEXT => {
            shell.back();
            shell.go(Page::Game(BAG));
        }
        DISH => purse::turn_arena(p, if by == 0 { 1 } else { by }),
        TRIBE => s.tribe = round(s.tribe, by, Tribe::ALL.len()),
        MELT => shell.sure("MELT ALL SPARE PARTS?", format!("+{} SCRAP. YOU KEEP ONE OF EACH, AND ALL YOU MARKED TO KEEP", purse::spares(p)), Act::Own(MELT_ALL)),
        MELT_ALL => {
            let n = purse::melt(p);
            shell.say(format!("{n} SCRAP"));
        }
        GIVING => shell.go(Page::Game(GIVE)),
        PLAY => {
            let arena = purse::my_arena(p);
            match r.talk {
                Some(Near::Folk(foe)) => {
                    r.eager = folk::eager(foe, r.t);
                    room.say(&Say::Duel { foe, beaten: purse::beaten(p, foe).min(99) as u8, arena });
                }
                Some(Near::Friend(to)) => {
                    room.say(&Say::Ask { to, arena });
                    shell.say("ASKED. NOW THEY HAVE TO SAY YES");
                }
                _ => {}
            }
            shell.back();
        }
        AGAIN => {
            shell.back();
            let arena = purse::my_arena(p);
            let Some((kind, site, friend)) = r.last.as_ref().map(|l| (l.kind, l.site, l.friend)) else { return };
            let beaten = |foe: u8| purse::beaten(p, foe).min(99) as u8;
            match (kind, friend) {
                (Kind::Trainer(foe), None) => room.say(&Say::Duel { foe, beaten: beaten(foe), arena }),
                (Kind::Trainer(foe), Some(with)) => room.say(&Say::Pair { foe, beaten: beaten(foe), with, arena }),
                (Kind::Friends, Some(to)) => room.say(&Say::Ask { to, arena }),
                (Kind::Open, _) => room.say(&Say::Join { site, arena }),
                _ => {}
            }
        }
        ON => shell.back(),
        JOB => {
            let seed = r.t.to_bits() as u64 ^ (p.get("jobs") as u64) << 40;
            let job = doings::parcel(p, r.me.at.xz(), seed);
            shell.close();
            r.said.push(Event::Parcel);
            r.job = Some(job);
        }
        TO_FORGE => shell.go(Page::Game(FORGE)),
        FATE..FAVOR => {
            story::choose(p, if n == FATE { Fate::Wakes } else { Fate::Sleeps });
            shell.close();
        }
        FAVOR => shell.go(Page::Game(FAVOUR)),
        PROMISE => {
            if let Some(Near::Folk(who)) = r.talk && let Some((k, how)) = story::favour_of(p, who) {
                if how == Stands::Open {
                    story::promise(p, k);
                    r.said.push(Event::Promised);
                } else if story::thank(p, k) {
                    r.said.push(Event::Thanked(k));
                }
            }
            shell.close();
        }
        DOWN => {
            let starts = doings::starts(p);
            let seed = seed_now();
            doings::descend(p, starts[s.from % starts.len()], seed);
            again(shell, DEEP);
        }
        FROM => s.from = round(s.from % doings::starts(p).len(), by, doings::starts(p).len()),
        QUIT => shell.sure(if page == Some(Page::Game(CUPS)) { "LEAVE THE CUP?" } else { "GIVE UP THE WAY DOWN?" }, "IT BEGINS ANEW THE NEXT TIME", Act::Own(QUIT_IT)),
        QUIT_IT => {
            if page == Some(Page::Game(CUPS)) {
                doings::cup_round(p, false);
            } else {
                doings::give_up(p);
            }
            shell.close();
        }
        // From what a battle brought to what comes next, and from there to the dish.
        ONWARD if page == Some(Page::Game(RESULT)) => {
            let to = if matches!(r.last.as_ref().map(|l| l.kind), Some(Kind::Cup(..))) { CUPS } else { DEEP };
            shell.show(&[Page::Game(to)]);
        }
        ONWARD => {
            if let (Some((cup, round)), Some(Page::Game(CUPS))) = (doings::cup(p), page) {
                room.say(&Say::Cup { cup: cup as u8, round });
            } else if let Some(floor) = doings::floor(p) {
                room.say(&Say::Down { floor });
            }
            shell.close();
        }
        n if n == BOON + 3 => {
            room.say(&Say::Down { floor: FIRST_FLOOR });
            shell.close();
        }
        BOON..CUP => {
            if doings::choose(p, (n - BOON) as usize) {
                r.said.push(Event::Struck);
                again(shell, DEEP);
            }
        }
        CUP..FREE => {
            if doings::enter(p, (n - CUP) as usize) {
                again(shell, CUPS);
            }
        }
        FREE => {
            if let Some(Near::Dish(site)) = r.talk {
                room.say(&Say::Join { site, arena: purse::my_arena(p) });
            }
            shell.close();
        }
        DRINK..TALENT => {
            if let Some(words) = purse::drink(p, (n - DRINK) as usize) {
                shell.say(words);
            }
        }
        PRIZE..ON => {
            if let Some(last) = &mut r.last {
                take(last, (n - PRIZE) as usize, p);
                r.boasts.extend(last.taken.and_then(party::found));
            }
        }
        SLOT..TOP => {
            let slot = (n - SLOT) as usize % SLOTS;
            if by == 0 {
                s.slot = slot;
                shell.go(Page::Game(PICK));
            } else {
                let all = purse::owned(p, Slot::ALL[slot]);
                let now = purse::build(p).parts[slot];
                if let Some(k) = all.iter().position(|id| *id == now) {
                    purse::fit(p, all[round(k, by, all.len())]);
                    sing(p, r, shell);
                }
            }
        }
        TALENT..TRICK => {
            purse::learn(p, (n - TALENT) as usize % TALENTS);
        }
        TRICK..ARENA => p.set("trick", (n - TRICK) as i64),
        ARENA..PACK => {
            let k = ((n - ARENA) as usize).min(OWNABLE - 1) as u8;
            if purse::has_arena(p, k) {
                p.set("arena", k as i64);
                shell.say(format!("{} IS LAID OUT WHEN YOU PLAY", ARENAS[k as usize].name));
            } else if purse::pay(p, purse::arena_price(k)) {
                p.set(&format!("arena{k}"), 1);
                p.set("arena", k as i64);
                shell.say("YOURS. IT IS LAID OUT WHEN YOU PLAY");
            }
        }
        PACK..WITH => {
            let k = (n - PACK) as usize;
            let seed = seed_now();
            if let Some(out) = purse::open(p, k, Some(Tribe::ALL[s.tribe]), &mut Rng::new(seed)) {
                r.boasts.extend(out.iter().filter_map(|x| party::found(x.0)));
                (s.pack, s.shown, s.age, s.of) = (out, 0, 0.0, k);
                shell.go(Page::Game(REVEAL));
            }
        }
        WITH..RAISE => {
            if let Some(Near::Folk(foe)) = r.talk {
                r.eager = folk::eager(foe, r.t);
                room.say(&Say::Pair { foe, beaten: purse::beaten(p, foe).min(99) as u8, with: (n - WITH) as u8, arena: purse::my_arena(p) });
                shell.back();
                shell.say("ASKED. NOW THEY HAVE TO SAY YES");
            }
        }
        RAISE => {
            if let Some(id) = s.piece && purse::upgrade(p, id) {
                r.said.push(Event::Struck);
                shell.say(format!("{} IS BETTER NOW", id.part().name));
            }
        }
        STAMP..MOLTEN => {
            let k = (n - STAMP) as u8 + 1;
            if let Some(id) = s.piece && purse::strike(p, id, k) {
                r.said.push(Event::Struck);
                shell.say(format!("{} IS IN THE METAL", extras::stamp(k).map_or("", |e| e.name)));
            }
        }
        MOLTEN..FOLLOW_STORY => {
            let seed = seed_now();
            if let Some(from) = Rare::ALL.get((n - MOLTEN) as usize) && let Some(out) = doings::forge(p, *from, &mut Rng::new(seed)) {
                (s.pack, s.shown, s.age, s.of) = (vec![out], 0, 0.0, FORGED);
                shell.go(Page::Game(REVEAL));
            }
        }
        FIT..BETTER => {
            let id = Id(n - FIT);
            purse::fit(p, id);
            purse::seen(p, id);
            sing(p, r, shell);
            shell.back();
        }
        BETTER..BUY => {
            s.piece = Some(Id(n - BETTER));
            shell.go(Page::Game(PIECE));
        }
        BUY..HAND => {
            let id = Id(n - BUY);
            if purse::wares(purse::today()).contains(&id) && purse::buy(p, id) {
                shell.say(format!("{} IS IN YOUR BAG", id.part().name));
            }
        }
        HAND.. => {
            let id = Id(n - HAND);
            if let (Some(Near::Friend(to)), true) = (r.talk, purse::has(p, id) > 1) {
                p.set(&format!("part{}", id.0), purse::has(p, id) - 1);
                room.say(&Say::Give { to, part: id });
                shell.say(format!("{} IS THEIRS NOW", id.part().name));
            }
        }
        _ => {}
    }
}
