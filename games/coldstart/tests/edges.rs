//! What happens on the road, done wrong: left half way, shot at, burned, run over, slept through, taken
//! into the next world, answered twice and by two at once. Whatever one does, each of them ends by
//! itself, leaves nothing behind, pays at most once and is in the way of nothing else.

use coldstart::{
    data::{encounters::{Later, Meeting}, foes::Kind, guns::GunSeed, happenings::{HAPPENINGS, Prop, Turn}, stuff::{Element, Rare, Stuff, heap}},
    sim::{
        Game, Input,
        bag::Item,
        body::{Life, xz},
        car::Car,
        chunk::{CarKind, Chunk, Station},
        director::{MOST_FOES, Stage},
        encounters::{Act, Owed},
        far::Hosting,
        foe::Mood,
        game::{Ask, News, Patch, STEP, WorldSave},
        fairground,
        pastime::Sport,
        pit,
        story::{Errand, MOST_QUESTS, Quest},
        world::{CHUNK, chunk_of, level_at},
    },
};
use glam::{IVec2, Vec2, Vec3};
use std::{collections::{BTreeMap, HashMap}, sync::{Arc, Mutex}};

const OPEN: Vec3 = Vec3::new(260.0, 0.0, -130.0);
/// So far off that nothing that happened is anybody's business any more.
const AWAY: Vec3 = Vec3::new(1300.0, 0.0, 700.0);
const NOON: f64 = 200.0;
/// The longest any of them may take from the first word to the last (s).
const LONGEST: f32 = 600.0;

/// Land made once is made for every game in the same world.
static LAND: Mutex<BTreeMap<u64, HashMap<IVec2, Arc<Chunk>>>> = Mutex::new(BTreeMap::new());
fn knows_the_land(g: &mut Game) {
    if let Some(k) = LAND.lock().expect("nobody dropped it").get(&g.places.world.seed) { g.places.made.extend(k.iter().map(|(c, k)| (*c, k.clone()))) }
}
fn remembers_the_land(g: &Game) {
    LAND.lock().expect("nobody dropped it").entry(g.places.world.seed).or_default().extend(g.places.made.iter().map(|(c, k)| (*c, k.clone())));
}

fn out_there(seed: u64, clock: f64, at: Vec3) -> Game {
    let mut g = Game::open(WorldSave { seed, clock, chapter: 99, first_fell: true, ..WorldSave::default() }, Life::new("ONE"));
    knows_the_land(&mut g);
    g.quests.clear();
    g.move_to(at);
    g.news.clear();
    g.hero.life.bag.put(heap(Stuff::Token, 900));
    g
}
fn fit(g: &mut Game) {
    g.hero.life.health = g.hero.most();
    (g.hero.life.charge, g.hero.life.warmth, g.hero.down) = (100.0, 100.0, None);
}
/// Everything goes on for so long, and nothing else begins. What was said and shown.
fn goes_on(g: &mut Game, seconds: f32) -> Vec<String> {
    let mut words = Vec::new();
    for _ in 0..(seconds / STEP) as u32 {
        g.step(&Input::default());
        g.worth_telling(g.hero.at);
        for n in g.news.drain(..) { match n { News::Speech { words: w, .. } | News::Toast(w) => words.push(w), _ => {} } }
    }
    words
}
fn an_errand(n: usize) -> Quest {
    Quest { id: 0, what: Errand::Find, name: format!("ERRAND {n}"), about: String::new(), at: Vec3::new(4000.0 + 50.0 * n as f32, 0.0, 0.0), pays: 1, least: Rare::Plain, left: 1, met: false, chapter: None }
}
fn is_busy(g: &mut Game) {
    for n in 0..MOST_QUESTS { g.ask(Ask::Accept { quest: an_errand(n) }) }
    assert_eq!(g.quests.len(), MOST_QUESTS);
}
/// Somebody else in the same world.
fn joined_by(g: &mut Game, at: Vec3) -> (Hosting, u8) {
    let mut h = Hosting::default();
    let who = h.welcome(g, &Life::new("TWO")).expect("there is room");
    let m = g.mates.iter_mut().find(|m| m.id == who).expect("they are here");
    (m.at, m.down) = (at, false);
    (h, who)
}
fn beside(g: &Game, x: f32) -> Vec3 {
    let p = g.hero.at + Vec3::X * x;
    Vec3::new(p.x, g.places.ground(p.x, p.z), p.z)
}
fn a_gun(g: &Game) -> GunSeed {
    g.hero.life.guns.iter().flatten().find_map(|i| if let Item::Gun { seed, .. } = i { Some(*seed) } else { None }).expect("somebody has one")
}
fn shot(g: &mut Game, who: u8, to: Vec3) {
    let gun = a_gun(g);
    let from = g.hero.eye();
    g.settle(who, Ask::Fired { from, to, gun });
}

/// What somebody does who does not do what they were asked to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wrong {
    WalksOff, ComesBack, FallsDown, Sleeps, Leaves, Shoots, BlowsUp, Burns, DrivesOver, AnswersTwice, OthersToo, HandsFull,
}
const ALL: [Wrong; 12] = [Wrong::WalksOff, Wrong::ComesBack, Wrong::FallsDown, Wrong::Sleeps, Wrong::Leaves, Wrong::Shoots, Wrong::BlowsUp, Wrong::Burns, Wrong::DrivesOver, Wrong::AnswersTwice, Wrong::OthersToo, Wrong::HandsFull];

impl Wrong {
    /// Does it to whatever is at this place. The world it goes on in.
    fn does(self, mut g: Game, at: Vec3) -> Game {
        match self {
            Self::WalksOff => g.move_to(AWAY),
            Self::ComesBack => { let was = g.hero.at; g.move_to(at + Vec3::X * 90.0); goes_on(&mut g, 6.0); g.move_to(was) }
            Self::FallsDown => { g.hurt(1.0e6, at); g.hurt(1.0e6, at); goes_on(&mut g, 9.0); }
            Self::Sleeps => { g.clock += 700.0; g.hero.resting = true }
            Self::Leaves => {
                let bytes = bincode::serialize(&g.save()).expect("written");
                let life = std::mem::replace(&mut g.hero.life, Life::new("NOBODY"));
                g = Game::open(bincode::deserialize(&bytes).expect("read"), life);
                knows_the_land(&mut g);
                g.move_to(at + Vec3::X * 3.0);
            }
            Self::Shoots => shot(&mut g, 0, at + Vec3::Y * 0.9),
            Self::BlowsUp => g.settle(0, Ask::Blasted { at: at + Vec3::Y * 0.3, reach: 5.0, element: Element::None }),
            Self::Burns => g.patches.push(Patch { at, what: Stuff::Firebomb, left: 2.0, harm: 1.0, by: Some(0) }),
            Self::DrivesOver => {
                let mut c = Car::new(77, CarKind::Van, at - Vec3::Z * 6.0 + Vec3::Y * 0.3, 0.0, 1.0);
                (c.used, c.vel) = (true, xz(at - c.at).normalize() * 15.0);
                g.cars.push(c);
            }
            Self::AnswersTwice | Self::OthersToo | Self::HandsFull => {}
        }
        g
    }
}

/// One of the [`HAPPENINGS`] with its turn, done wrong before it is answered or after. What is wrong with it.
fn a_happening(what: usize, turn: Turn, wrong: Wrong, answered: bool, at: Vec3) -> Option<String> {
    let mut g = out_there(5, NOON, at);
    if wrong == Wrong::HandsFull { is_busy(&mut g) }
    let spot = beside(&g, 2.0);
    let facts = &HAPPENINGS[what];
    g.begin_event(what, spot, Some(turn));
    let id = g.events.last()?.id;
    goes_on(&mut g, 0.5);
    if answered {
        // Exactly enough, and not one more.
        if let Some(h) = facts.asks { let has = g.hero.life.bag.has(h.what); g.hero.life.bag.pay(&[heap(h.what, has)]); g.hero.life.bag.put(h); if !g.hero.life.bag.pay(&[h]) { return Some("exactly enough is not enough".into()) } }
        g.ask(Ask::Answer { event: id });
        let after = (g.drops.len(), g.foes.len(), g.quests.len(), g.cars.len());
        if wrong == Wrong::AnswersTwice || wrong == Wrong::OthersToo {
            let friend = (wrong == Wrong::OthersToo).then(|| { let at = g.hero.at; joined_by(&mut g, at) });
            let had = facts.asks.map_or(0, |h| g.hero.life.bag.has(h.what));
            let who = friend.map_or(0, |f| f.1);
            for _ in 0..3 { g.settle(who, Ask::Answer { event: id }) }
            if after != (g.drops.len(), g.foes.len(), g.quests.len(), g.cars.len()) { return Some("it paid twice".into()) }
            if let Some(h) = facts.asks && who == 0 && g.hero.life.bag.has(h.what) != had + 3 * h.many { return Some("what was given for nothing did not come back".into()) }
            if who != 0 { g.leaves_us(who) }
        }
        goes_on(&mut g, 0.7);
    }
    let mut g = wrong.does(g, spot);
    let mut t = 0.0;
    while g.events.iter().any(|e| e.id == id) {
        if t > LONGEST { return Some(format!("still there: {:?}", g.events)) }
        goes_on(&mut g, 1.0);
        // Whoever is up again keeps at it, and is not killed by what else there is.
        fit(&mut g);
        g.foes.retain(|f| !f.wild());
        t += 1.0;
        // One that nobody has touched may wait as long as it likes: that is looked at elsewhere.
        if !answered && t > 20.0 { let harmed = matches!(wrong, Wrong::Shoots | Wrong::BlowsUp | Wrong::Burns | Wrong::DrivesOver); if harmed && matches!(facts.prop, Prop::Stranger | Prop::Camper | Prop::Small | Prop::Pinned | Prop::ScrapMan) { return Some("they do not mind at all".into()) } break }
    }
    if g.quests.len() > MOST_QUESTS { return Some("too much to do".into()) }
    // The next thing can happen at the same place, and can be answered.
    g.move_to(at);
    fit(&mut g);
    g.events.clear();
    g.begin_event(what, spot, Some(Turn::Memory));
    let id = g.events.last()?.id;
    g.ask(Ask::Answer { event: id });
    if g.events.iter().any(|e| e.id == id && e.waits()) { return Some("nothing happens there any more".into()) }
    g.events.clear();
    // Nobody and nothing of it is left once everybody is gone.
    g.move_to(AWAY);
    goes_on(&mut g, 1.0);
    remembers_the_land(&g);
    let left = g.foes.iter().filter(|f| f.wild() && xz(f.at - spot).length() < 100.0).count();
    if left > 0 || !g.events.is_empty() { return Some(format!("{left} of them are left, and {:?}", g.events)) }
    None
}

/// Every setting with every turn it can take, each with one of the wrongs; and every turn with every wrong.
fn table(part: usize, parts: usize) {
    let mut bad = Vec::new();
    let mut n = 0;
    for (what, h) in HAPPENINGS.iter().enumerate() {
        let mut turns = h.turns.to_vec();
        turns.sort_by_key(|t| *t as u8);
        turns.dedup();
        for turn in turns {
            n += 1;
            if n % parts != part { continue }
            // Rounds of the table are not in step with the rounds of the wrongs.
            let k = n / parts + n / 12;
            for (wrong, answered) in [(ALL[k % ALL.len()], true), (ALL[(k * 5 + 5) % 9], false)] {
                if let Some(why) = a_happening(what, turn, wrong, answered, OPEN) { bad.push(format!("{} {turn:?} {wrong:?} answered {answered}: {why}", h.name)) }
            }
        }
    }
    assert!(bad.is_empty(), "{} of them:\n{}", bad.len(), bad.join("\n"));
}
#[test]
fn whatever_one_does_what_happens_ends_1() { table(0, 3) }
#[test]
fn whatever_one_does_what_happens_ends_2() { table(1, 3) }
#[test]
fn whatever_one_does_what_happens_ends_3() { table(2, 3) }

#[test]
fn every_turn_stands_every_wrong() {
    let mut bad = Vec::new();
    let mut seen: Vec<Turn> = Vec::new();
    for (what, h) in HAPPENINGS.iter().enumerate() {
        for turn in h.turns {
            if seen.contains(turn) { continue }
            seen.push(*turn);
            for wrong in ALL { if let Some(why) = a_happening(what, *turn, wrong, true, OPEN) { bad.push(format!("{turn:?} {wrong:?}: {why}")) } }
            // And as far out as anybody ever gets.
            if let Some(why) = a_happening(what, *turn, Wrong::AnswersTwice, true, Vec3::new(26000.0, 0.0, 60.0)) { bad.push(format!("{turn:?} at the end of the world: {why}")) }
            // On a corner of four pieces of land, at home by the fire, in the ring, before the train, on a floor in town.
            for (n, at) in [Vec3::new(256.0, 0.0, -128.0), Vec3::new(32.0, 0.0, 48.0), pit::MIDDLE, Vec3::new(4.5 * CHUNK - 2.0, 0.0, 500.0), Vec3::new(560.0, 0.0, 300.0)].into_iter().enumerate() {
                if let Some(why) = a_happening(what, *turn, ALL[(seen.len() + n * 5) % ALL.len()], true, at) { bad.push(format!("{turn:?} at {at:?}: {why}")) }
            }
        }
    }
    assert!(seen.len() >= 20 && bad.is_empty(), "{}", bad.join("\n"));
}

/// One of the meetings, begun and then done wrong.
fn a_meeting(m: Meeting, fate: u8, wrong: Wrong, begun: bool) -> Option<String> {
    let mut g = out_there(5 + u64::from(fate), NOON, OPEN);
    g.hero.life.bag.put(heap(Stuff::Patch, 6));
    if wrong == Wrong::HandsFull { is_busy(&mut g) }
    let spot = beside(&g, 2.0);
    let id = g.begin_encounter(m, spot, Some((Vec2::new(spot.x + 40.0, spot.z), Some(fate))));
    goes_on(&mut g, 0.5);
    let of = |g: &Game| g.encounters.iter().find(|e| e.id == id).cloned();
    if begun && let Some(e) = of(&g) && let Some(h) = g.handles(&e).first().cloned() {
        g.move_to(h.at + Vec3::X * 0.8);
        let pays = |g: &mut Game| h.asks.is_none_or(|a| { let has = g.hero.life.bag.has(a.what); g.hero.life.bag.pay(&[heap(a.what, has)]); g.hero.life.bag.put(a); g.hero.life.bag.pay(&[a]) });
        if !pays(&mut g) { return Some("exactly enough is not enough".into()) }
        g.ask(Ask::Meet { id, n: h.n, paid: h.asks });
        if wrong == Wrong::AnswersTwice || wrong == Wrong::OthersToo {
            let friend = (wrong == Wrong::OthersToo).then(|| { let at = g.hero.at; joined_by(&mut g, at) });
            let who = friend.map_or(0, |f| f.1);
            // Either it is over, and nothing more comes of it, or it is one of those that take more than one.
            let over = of(&g).is_none_or(|e| e.over());
            let was = g.drops.len();
            for n in [h.n, h.n + 1, 250] { g.settle(who, Ask::Meet { id, n, paid: h.asks }) }
            if over && g.drops.len() > was { return Some("it paid twice".into()) }
            goes_on(&mut g, 0.5);
            if who != 0 { g.leaves_us(who) }
        }
        goes_on(&mut g, 0.7);
    }
    let at = of(&g).map_or(spot, |e| e.at);
    let mut g = wrong.does(g, at);
    let mut t = 0.0;
    while let Some(e) = of(&g) {
        if t > LONGEST { return Some(format!("still there: {e:?}")) }
        if !e.at.is_finite() { return Some("it is nowhere".into()) }
        if e.over() && (g.encounter_lines(&e).is_some() || !g.handles(&e).is_empty()) { return Some("it is over, and still says what to do".into()) }
        goes_on(&mut g, 1.0);
        fit(&mut g);
        // Not the one with whom one fights: they are beaten.
        g.foes.retain(|f| !f.wild() || e.foes.contains(&f.id) && m == Meeting::Rival);
        for f in g.foes.iter_mut().filter(|f| f.wild()) { f.health = f.most * 0.2 }
        t += 1.0;
    }
    if g.quests.len() > MOST_QUESTS { return Some("too much to do".into()) }
    // The same one can begin again there, and nobody of it is left.
    g.move_to(OPEN);
    let id = g.begin_encounter(m, spot, Some((Vec2::new(spot.x + 40.0, spot.z), Some(fate))));
    goes_on(&mut g, 0.1);
    if !g.encounters.iter().any(|e| e.id == id) { return Some("it does not come again".into()) }
    g.move_to(AWAY);
    goes_on(&mut g, 1.0);
    remembers_the_land(&g);
    let left = g.foes.iter().filter(|f| f.wild() && xz(f.at - spot).length() < 100.0).count();
    if left > 0 || g.encounters.iter().any(|e| e.id == id) { return Some(format!("{left} of them are left")) }
    None
}
fn meetings(part: usize, parts: usize) {
    let mut bad = Vec::new();
    let mut n = 0;
    for m in Meeting::ALL {
        for fate in 0..m.facts().fates.max(1) {
            for k in 0..3 {
                n += 1;
                if n % parts != part { continue }
                let wrong = ALL[(n * 5 + k) % ALL.len()];
                let begun = k != 2;
                if let Some(why) = a_meeting(m, fate, wrong, begun) { bad.push(format!("{m:?} {fate} {wrong:?} begun {begun}: {why}")) }
            }
        }
    }
    assert!(bad.is_empty(), "{} of them:\n{}", bad.len(), bad.join("\n"));
}
#[test]
fn whatever_one_does_a_meeting_ends_1() { meetings(0, 3) }
#[test]
fn whatever_one_does_a_meeting_ends_2() { meetings(1, 3) }
#[test]
fn whatever_one_does_a_meeting_ends_3() { meetings(2, 3) }

#[test]
fn nothing_calls_for_ever_when_nobody_answers() {
    let mut g = out_there(5, NOON, OPEN);
    let home = g.hero.at;
    for what in 0..HAPPENINGS.len() {
        let a = what as f32;
        let at = home + Vec3::new(a.cos(), 0.0, a.sin()) * (12.0 + a * 0.5);
        g.begin_event(what, at, None);
    }
    let mut said = Vec::new();
    for _ in 0..290 { said.extend(goes_on(&mut g, 1.0)); fit(&mut g); g.move_to(home); g.foes.retain(|f| !f.wild()) }
    assert!(g.events.is_empty(), "{:?}", g.events.iter().map(|e| e.facts().name).collect::<Vec<_>>());
    assert!(said.iter().any(|w| w.contains("WAITED")), "nobody said why");
}

#[test]
fn she_does_not_count_for_ever_for_somebody_who_stands_there() {
    let mut g = out_there(5, NOON, OPEN);
    let at = beside(&g, 9.0);
    let id = g.begin_encounter(Meeting::RedLight, at, None);
    for _ in 0..240 { goes_on(&mut g, 1.0); fit(&mut g); g.foes.retain(|f| !f.wild()) }
    assert!(!g.encounters.iter().any(|e| e.id == id && !e.over()));
}

#[test]
fn it_is_still_there_when_the_only_one_goes_down_beside_it() {
    let mut g = out_there(5, NOON, OPEN);
    let at = beside(&g, 3.0);
    let id = g.begin_encounter(Meeting::Parcel, at, None);
    goes_on(&mut g, 0.3);
    g.hurt(1.0e6, at);
    g.hurt(1.0e6, at);
    assert!(g.hero.down.is_some());
    goes_on(&mut g, 1.0);
    assert!(g.hero.down.is_some() && g.encounters.iter().any(|e| e.id == id && !e.over()));
}

#[test]
fn a_promise_nobody_waited_for_is_kept_for_another_day() {
    for why in [Later::Loan, Later::Rival] {
        let mut g = out_there(5, NOON, OPEN);
        g.owed.push(Owed { why, day: 0, many: 85, times: 1, name: "MR PENNY".into() });
        // From here on they are on their way, and whoever they look for is nowhere to be found.
        for n in 0..60 { if g.encounters.iter().any(|e| matches!(e.what, Meeting::CallsAgain | Meeting::Rival)) { break } let v = Input { go: Vec2::Y, yaw: n as f32, ..Input::default() }; for _ in 0..240 { g.step(&v); fit(&mut g); g.foes.retain(|f| !f.wild()) } }
        let e = g.encounters.iter_mut().find(|e| matches!(e.what, Meeting::CallsAgain | Meeting::Rival)).expect("they come");
        let id = e.id;
        // Nearly out of patience.
        (e.at, e.age, e.act) = (g.hero.at + Vec3::X * 60.0, 259.9, Act::Waits);
        goes_on(&mut g, 1.0);
        assert!(g.encounters.iter().all(|e| e.id != id || e.over()));
        assert_eq!(g.owed.iter().filter(|o| o.why == why).count(), 1, "{why:?}");
        assert!(g.owed.iter().all(|o| o.day > 0 && o.name == "MR PENNY"));
        // And not twice, once it is gone.
        g.move_to(AWAY);
        goes_on(&mut g, 1.0);
        assert_eq!(g.owed.iter().filter(|o| o.why == why).count(), 1, "{why:?}");
    }
}

#[test]
fn a_bid_comes_back_when_the_auction_is_left_or_shot_at() {
    for wrong in [Wrong::WalksOff, Wrong::Shoots] {
        let mut g = out_there(5, NOON, OPEN);
        let had = g.hero.life.bag.has(Stuff::Token);
        let at = beside(&g, 2.0);
        let id = g.begin_encounter(Meeting::Auction, at, None);
        goes_on(&mut g, 0.3);
        let e = g.encounters.iter().find(|e| e.id == id).cloned().expect("it is there");
        let h = g.handles(&e).remove(0);
        assert!(g.hero.life.bag.pay(&[h.asks.expect("a bid")]));
        g.ask(Ask::Meet { id, n: h.n, paid: h.asks });
        let left = g.hero.life.bag.has(Stuff::Token);
        assert!(left < had);
        // Nobody bids against themselves.
        let e = g.encounters.iter().find(|e| e.id == id).cloned().expect("it is there");
        let h = g.handles(&e).remove(0);
        assert!(g.hero.life.bag.pay(&[h.asks.expect("a bid")]));
        g.ask(Ask::Meet { id, n: h.n, paid: h.asks });
        assert_eq!(g.hero.life.bag.has(Stuff::Token), left);
        let mut g = wrong.does(g, e.at);
        goes_on(&mut g, 0.2);
        assert_eq!(g.hero.life.bag.has(Stuff::Token), had, "{wrong:?}");
    }
}

#[test]
fn nobody_names_an_errand_there_is_no_room_for() {
    for (m, promise) in [(Meeting::Blown, "A NOTE"), (Meeting::PasserBy, "THEN:")] {
        let mut g = out_there(5, NOON, OPEN);
        is_busy(&mut g);
        let at = beside(&g, 1.5);
        let id = g.begin_encounter(m, at, Some((Vec2::new(at.x + 40.0, at.z), Some(3))));
        g.news.clear();
        g.ask(Ask::Meet { id, n: 0, paid: None });
        let said = goes_on(&mut g, 0.1);
        assert!(!said.is_empty() && said.iter().all(|w| !w.contains(promise)), "{said:?}");
        assert_eq!(g.quests.len(), MOST_QUESTS);
    }
}

#[test]
fn what_two_bring_at_once_is_taken_from_one_of_them() {
    let mut g = out_there(5, NOON, OPEN);
    let want = heap(Stuff::Cloth, 12);
    g.ask(Ask::Accept { quest: Quest { what: Errand::Fetch(want), ..an_errand(1) } });
    let id = g.quests[0].id;
    let had = g.hero.life.bag.has(Stuff::Cloth);
    g.ask(Ask::HandIn { quest: id });
    g.ask(Ask::HandIn { quest: id });
    assert_eq!(g.hero.life.bag.has(Stuff::Cloth), had + want.many);
}

#[test]
fn who_walks_along_walks_with_whoever_asked_them() {
    let mut g = out_there(5, NOON, OPEN);
    let far = OPEN + Vec3::new(0.0, 0.0, 400.0);
    g.need_land(far);
    let far = Vec3::new(far.x, g.places.ground(far.x, far.z), far.z);
    let (_, who) = joined_by(&mut g, far);
    g.settle(who, Ask::Hire { at: far + Vec3::X, name: "WREN".into() });
    let id = g.foes.last().expect("a friend").id;
    for _ in 0..30 { goes_on(&mut g, 0.2); if let Some(m) = g.mates.first_mut() { (m.at, m.since) = (far, 0.0) } }
    let f = g.foes.iter().find(|f| f.id == id).expect("still about");
    assert!(xz(f.at - far).length() < 40.0, "{} m away", xz(f.at - far).length());
    // Once those have left they follow nobody who did not ask, and nobody is there: they go home.
    g.leaves_us(who);
    goes_on(&mut g, 4.0);
    assert!(g.foes.iter().all(|f| f.id != id), "they stand out there alone");
}

#[test]
fn one_who_waits_with_somebody_who_has_left_is_not_stuck() {
    for m in [Meeting::TenPaces, Meeting::Wedding, Meeting::Shelter, Meeting::LanternWalk, Meeting::Cups, Meeting::Chairs, Meeting::HideAndSeek, Meeting::AirMail] {
        let mut g = out_there(5, NOON, OPEN);
        let there = g.hero.at;
        let (_, who) = joined_by(&mut g, there);
        let at = beside(&g, 2.0);
        let id = g.begin_encounter(m, at, Some((Vec2::new(at.x + 40.0, at.z), None)));
        let e = g.encounters[0].clone();
        if let Some(h) = g.handles(&e).first().cloned() { if let Some(o) = g.mates.first_mut() { o.at = h.at } g.settle(who, Ask::Meet { id, n: h.n, paid: h.asks }) } else { shot(&mut g, who, e.at - Vec3::Y * 0.9) }
        goes_on(&mut g, 0.3);
        g.leaves_us(who);
        let mut t = 0;
        while g.encounters.iter().any(|e| e.id == id && !e.over()) { goes_on(&mut g, 1.0); fit(&mut g); g.foes.retain(|f| !f.wild()); t += 1; assert!(t < 200, "{m:?}: {:?}", g.encounters) }
    }
}

#[test]
fn he_does_not_shoot_whoever_lies_there_or_has_left() {
    for wrong in [Wrong::FallsDown, Wrong::WalksOff] {
        let mut g = out_there(5, NOON, OPEN);
        let at = beside(&g, 2.0);
        let id = g.begin_encounter(Meeting::TenPaces, at, None);
        g.ask(Ask::Meet { id, n: 0, paid: None });
        g.news.clear();
        if wrong == Wrong::FallsDown { g.hurt(1.0e6, at); g.hurt(1.0e6, at) } else { g.move_to(at + Vec3::X * 60.0) }
        let said = goes_on(&mut g, 0.1);
        assert!(g.encounters.iter().all(|e| e.id != id || e.over()) && said.iter().any(|w| w.contains("NOT LIKE THIS") || w.contains("MORE THAN TEN")), "{wrong:?} {said:?}");
    }
}

#[test]
fn the_plug_is_pulled_once() {
    let mut g = out_there(5, NOON, OPEN);
    let at = beside(&g, 2.0);
    let id = g.begin_encounter(Meeting::Searchlight, at, Some((Vec2::ZERO, Some(1))));
    g.ask(Ask::Meet { id, n: 0, paid: None });
    let e = g.encounters.iter().find(|e| e.id == id).expect("it is there");
    let all = g.handles(e);
    assert!(all.len() == 1 && all[0].n == 1, "{all:?}");
}

#[test]
fn what_comes_down_over_a_roof_lands_where_one_can_get_it() {
    let mut g = out_there(5, NOON, OPEN);
    let (mut tried, mut landed) = (0, 0);
    let all: Vec<Vec3> = (-12..12).flat_map(|x| (-12..12).map(move |z| IVec2::new(x, z))).filter(|c| c.length_squared() > 12).flat_map(|c| g.places.chunk(c).homes.iter().filter(|h| !h.tower && h.max.y - h.min.y < 9.0).map(|h| Vec3::new((h.min.x + h.max.x) * 0.5, h.min.y, (h.min.z + h.max.z) * 0.5)).collect::<Vec<_>>()).take(400).step_by(25).collect();
    for home in all {
        for m in [Meeting::AirMail, Meeting::BalloonMan] {
            g.encounters.clear();
            g.move_to(home + Vec3::X * 20.0);
            let id = g.begin_encounter(m, home, Some((Vec2::new(home.x + 40.0, home.z), Some(0))));
            tried += 1;
            for n in 0..80 {
                let Some(e) = g.encounters.iter().find(|e| e.id == id).cloned() else { break };
                if e.over() { break }
                // One string, or two balloons, one after the other.
                if n % 4 == 0 && e.act == Act::Waits { let to = e.at + Vec3::Y * if m == Meeting::AirMail { -0.9 } else { 2.9 }; let gun = a_gun(&g); g.settle(0, Ask::Fired { from: to + Vec3::Y * 3.0, to, gun }) }
                goes_on(&mut g, 0.2);
                fit(&mut g);
            }
            let Some(e) = g.encounters.iter().find(|e| e.id == id && e.over()) else { continue };
            landed += 1;
            assert!(!g.places.roofed(e.at) && g.places.at(e.at).is_some_and(|k| k.home(e.at + Vec3::Y * 0.5).is_none()) && (e.at.y - g.places.ground(e.at.x, e.at.z)).abs() < 0.3, "{m:?} lies at {:?}, over {home:?}", e.at);
        }
    }
    assert!(tried > 8 && landed * 2 > tried, "{landed} of {tried}");
}

#[test]
fn nothing_happens_in_the_pit_on_the_rails_or_on_top_of_another() {
    let mut g = out_there(5, NOON, OPEN);
    let rail = 4.5 * CHUNK;
    for (n, near) in [pit::MIDDLE + Vec3::X * 44.0, pit::MIDDLE - Vec3::Z * 50.0, Vec3::new(rail - 30.0, 0.0, 500.0), Vec3::new(rail + 30.0, 0.0, -500.0), OPEN].into_iter().enumerate() {
        g.move_to(near);
        g.events.clear();
        g.encounters.clear();
        let mut found = 0;
        for k in 0..60 {
            g.hero.yaw = k as f32;
            let at = g.hero.at;
            let Some((p, _)) = g.event_spot(at, Vec3::ZERO) else { continue };
            found += 1;
            assert_ne!(chunk_of(p), pit::AT);
            assert!((p.x - rail).abs() > 5.9, "{p:?} is on the rails");
            assert!(g.events.iter().all(|e| xz(e.at - p).length() > 15.9), "on top of each other");
            if g.events.len() < 4 { g.begin_event(k, p, None) }
        }
        assert!(found > 0, "nowhere near place {n}");
    }
}

#[test]
fn the_light_and_the_wanted_are_where_one_can_get_to() {
    for seed in 1..9_u64 {
        let mut g = out_there(seed, NOON, OPEN + Vec3::new(seed as f32 * 130.0, 0.0, seed as f32 * 90.0));
        for turn in [Turn::Race, Turn::Bounty, Turn::Wheels] {
            let what = HAPPENINGS.iter().position(|h| h.turns.contains(&turn)).expect("some do");
            let at = beside(&g, 1.5);
            g.begin_event(what, at, Some(turn));
            let id = g.events.last().expect("it is there").id;
            let had = (g.quests.len(), g.cars.len(), g.drops.len());
            g.ask(Ask::Answer { event: id });
            let e = *g.events.iter().find(|e| e.id == id).expect("it is there");
            let free = |p: Vec3| g.places.blocked(p + Vec3::Y * 0.4, 0.5, 1.6).is_none() && !Game::in_sanctuary(p);
            match (turn, e.stage) {
                (Turn::Race, Stage::Race(_)) => assert!(free(e.goal) && xz(e.goal - at).length() > 80.0),
                (Turn::Bounty, _) if g.quests.len() > had.0 => assert!(g.quests.last().is_some_and(|q| free(q.at))),
                (Turn::Wheels, _) if g.cars.len() > had.1 => assert!(g.cars.last().is_some_and(|c| c.fits(&g.places) && !g.places.ice(c.at))),
                // There was nowhere, and something else was given for it.
                _ => assert!(g.drops.len() > had.2, "{turn:?} came to nothing"),
            }
            g.events.clear();
        }
    }
}

#[test]
fn a_round_nobody_could_come_to_is_not_won() {
    let mut g = out_there(5, NOON, pit::MIDDLE);
    g.drops.clear();
    g.ask(Ask::Ring);
    assert!(g.bout.is_some());
    // The place is full of others, and they are all awake.
    for n in 0..MOST_FOES { let at = pit::MIDDLE + Vec3::new(60.0 + n as f32 * 0.5, 0.0, 0.0); let f = g.spawn(Kind::Husk, 1, at); (f.mood, f.mind.hunter) = (Mood::Look, true) }
    // (And stay awake: whoever finds nobody goes home after a while, and makes room.)
    for _ in 0..200 { for f in &mut g.foes { f.mood = Mood::Look } goes_on(&mut g, 0.1); fit(&mut g) }
    assert_eq!((g.best_round, g.drops.len()), (0, 0));
    assert!(g.bout.is_some_and(|b| b.round == 0));
    // And it goes on as soon as there is room.
    g.foes.clear();
    for _ in 0..80 { goes_on(&mut g, 0.1); fit(&mut g) }
    assert!(g.bout.is_some_and(|b| b.round >= 1));
    // One that has run off is not waited for.
    for f in g.foes.iter_mut().filter(|f| f.mind.pit) { f.at += Vec3::X * 120.0 }
    for _ in 0..5 { goes_on(&mut g, 0.1); fit(&mut g) }
    assert_eq!(g.best_round, 1);
    // Whoever walks off ends it.
    g.move_to(AWAY);
    goes_on(&mut g, 0.5);
    assert!(g.bout.is_none() && g.foes.iter().all(|f| !f.mind.pit));
}

#[test]
fn a_race_does_not_wait_for_whoever_gave_it_up() {
    let mut g = out_there(5, NOON, OPEN);
    let post = g.places.chunk(fairground::AT).stations.iter().find(|s| s.0 == Station::Race).expect("a post").1;
    g.move_to(post + Vec3::X);
    let (_, who) = joined_by(&mut g, post);
    g.ask(Ask::Begin { what: Sport::Race, at: post });
    goes_on(&mut g, 4.0);
    // One runs it, the other walks home.
    if let Some(m) = g.mates.iter_mut().find(|m| m.id == who) { m.at = post - Vec3::X * 900.0 }
    while let Some(r) = g.next_ring() { g.move_to(r); goes_on(&mut g, 0.2); fit(&mut g); g.foes.retain(|f| !f.wild()) }
    goes_on(&mut g, 0.5);
    assert!(g.pastime.is_none());
}

#[test]
fn the_story_goes_on_whatever_happens_beside_it() {
    let mut g = Game::new(5, Life::new("ONE"));
    let (n, at) = g.quests.iter().find_map(|q| Some((q.chapter?, q.at))).expect("there is a first chapter");
    // Things happen, and are left in the middle, right where it goes on.
    g.move_to(at + Vec3::X * 14.0);
    for (i, turn) in [Turn::Siege, Turn::Race, Turn::Alarm, Turn::Bang].into_iter().enumerate() {
        let what = HAPPENINGS.iter().position(|h| h.turns.contains(&turn)).expect("some do");
        g.begin_event(what, at + Vec3::Z * (2.0 + i as f32), Some(turn));
        let id = g.events.last().expect("it is there").id;
        g.ask(Ask::Answer { event: id });
    }
    g.begin_encounter(Meeting::Sleepers, at, None);
    is_busy_but_one(&mut g);
    let to = g.quests.iter().find(|q| q.chapter == Some(n)).expect("it is kept").at;
    for _ in 0..20 { fit(&mut g); g.hero.at = to; goes_on(&mut g, 0.1); }
    assert_eq!(g.chapter, n + 1);
}
fn is_busy_but_one(g: &mut Game) {
    for n in 0..MOST_QUESTS { g.ask(Ask::Accept { quest: an_errand(n) }) }
}

#[test]
fn everybody_is_as_strong_as_the_place_where_it_happens() {
    for at in [Vec3::new(260.0, 0.0, -130.0), Vec3::new(26000.0, 0.0, 60.0)] {
        for turn in [Turn::Ambush, Turn::Mimic, Turn::Duel, Turn::Thief] {
            let mut g = out_there(5, NOON, at);
            let what = HAPPENINGS.iter().position(|h| h.turns.contains(&turn)).expect("some do");
            let known: Vec<u32> = g.foes.iter().map(|f| f.id).collect();
            let spot = beside(&g, 2.0);
            g.begin_event(what, spot, Some(turn));
            let id = g.events[0].id;
            g.ask(Ask::Answer { event: id });
            let level = level_at(xz(spot));
            let new: Vec<_> = g.foes.iter().filter(|f| !known.contains(&f.id)).collect();
            assert!(!new.is_empty() && new.iter().all(|f| f.level >= level && f.level <= level + 1 && f.kind.facts().from_level <= level + 2), "{turn:?} at {level}: {:?}", new.iter().map(|f| (f.kind, f.level)).collect::<Vec<_>>());
        }
    }
}
