//! What a guest says is not simply believed. Everything they ask for is brought within what somebody
//! could really have done from where they stand, or is not done at all: a broken or a crooked machine
//! must not spoil the world of the others, or stop it.

use super::{
    bag::Item,
    body::xz,
    game::{Ask, Game, Keep, Who, Whose},
    loot::Loot,
    trade::{Offer, Says},
    world::{CHUNK, chunk_of},
};
use crate::data::{recipes::BOARD_PRICE, stuff::{Rare, Stuff, heap}};
use glam::{IVec2, Vec3};

/// Metres somebody can reach, with something in the hand or thrown a little, and with a line that lags.
const REACH: f32 = 16.0;
/// Metres from which anything at all can be done, a long shot included.
const SHOT: f32 = 320.0;
/// The most one blow can do at level 1: a rocket, by somebody with every perk there is.
const BLOW: f32 = 1400.0;
/// The most somebody can be at.
pub const LEVEL_MOST: u8 = 60;
/// The highest a thing can be made for.
const THING_MOST: u8 = 95;
/// Letters in what is said.
const WORDS: usize = 90;
/// Chunks somebody can have seen at once.
const SEES: usize = 60;
/// How many things one can ask for with one breath.
pub const ASKS: usize = 200;
/// How many come along with somebody.
pub(super) const FRIENDS: usize = 2;
/// Litres that are poured into a tank at once.
const POURED: f32 = 150.0;
/// Metres a second at which a car can be sent off by another.
const SHOVES: f32 = 20.0;
/// The most a board asks anybody to do for tokens.
const QUEST_PAYS: u16 = 6000;

fn ok(v: Vec3) -> bool {
    v.is_finite() && v.abs().max_element() < 1.0e6
}
/// A number that is one, between two others.
fn within(v: f32, low: f32, high: f32) -> Option<f32> {
    v.is_finite().then(|| v.clamp(low, high))
}
fn short(mut s: String) -> String {
    if s.len() > WORDS { let end = (0..=WORDS).rev().find(|n| s.is_char_boundary(*n)).unwrap_or(0); s.truncate(end) }
    s
}

/// What somebody has let go of with that: it is theirs again when nothing comes of it.
pub(super) fn held_out(ask: &Ask) -> Vec<Loot> {
    let tokens = |many| vec![Loot::Heap(heap(Stuff::Token, many))];
    match ask {
        Ask::Leave { heaps, .. } => heaps.iter().map(|h| Loot::Heap(*h)).collect(),
        Ask::Toss { item, .. } => vec![Loot::Item(*item)],
        Ask::Store { heap, item, .. } => heap.map(Loot::Heap).into_iter().chain(item.map(Loot::Item)).collect(),
        Ask::Hand { what, .. } => vec![*what],
        Ask::Place { what, .. } => what.facts().takes.iter().map(|h| Loot::Heap(*h)).collect(),
        Ask::Refuel { litres, .. } => vec![Loot::Heap(heap(Stuff::Fuel, litres.clamp(0.0, POURED) as u16))],
        Ask::Fix { part, .. } => vec![Loot::Heap(super::car::fix_price(usize::from(*part)))],
        Ask::Board { .. } => vec![Loot::Heap(BOARD_PRICE)],
        Ask::Meet { paid, .. } => paid.map(Loot::Heap).into_iter().collect(),
        Ask::Hire { .. } => tokens(super::deeds::HIRE),
        Ask::Dice { .. } => tokens(super::pastime::STAKE),
        Ask::Tram { .. } => vec![Loot::Heap(heap(Stuff::Ticket, 1))],
        Ask::Soup { .. } => vec![Loot::Heap(heap(Stuff::Thermos, 1))],
        Ask::Fuse => vec![Loot::Heap(heap(Stuff::Fuse, 1))],
        Ask::Firework { .. } => tokens(super::fairground::FIREWORK),
        Ask::Kindle { many } => vec![Loot::Heap(heap(Stuff::Ember, (*many).min(super::ember::CARRIES)))],
        _ => Vec::new(),
    }
}

impl Game {
    /// The same, as far as it can be so. `None` when it cannot.
    pub(super) fn fair(&self, who: Who, ask: Ask) -> Option<Ask> {
        // Where they are seen to be, or have got to by now: what they do is of this moment, not of a while ago.
        let from = self.of(who);
        let now = self.lines.newest_of(who).unwrap_or(from);
        let level = self.mates.iter().find(|m| m.id == who).map_or(1, |m| m.level).min(LEVEL_MOST);
        let near = |at: Vec3, r: f32| ok(at) && at.distance(from).min(at.distance(now)) < r;
        let by = |c: IVec2| { let lo = c.as_vec2() * CHUNK; c.abs().max_element() < 20_000 && [from, now].into_iter().map(xz).any(|p| p.distance(p.clamp(lo, lo + CHUNK)) < REACH) };
        let keep = |k: Keep| match k { Keep::Stash => true, Keep::Chest(c, _) => by(c), Keep::Boot(id) => self.cars.iter().any(|c| c.id == id && near(c.at, REACH)) };
        let gate = |c: IVec2, n: u16| by(c) && self.places.made.get(&c).is_some_and(|k| usize::from(n) < k.gates.len());
        let whole = |l: &Loot| match l { Loot::Heap(_) => true, Loot::Item(Item::Fit { fit, .. }) => fit.is_real(), Loot::Item(i) => i.level() <= THING_MOST && (0.0..=super::bag::WORN_OUT).contains(&i.wear()) };
        let all_whole = |o: &Offer| o.items.iter().all(|i| whole(&Loot::Item(*i)));
        let car = |id: u32| self.cars.iter().any(|c| c.id == id && near(c.at, REACH));
        Some(match ask {
            // It is out of their bag already, and with a line that lags they may be far off by now.
            Ask::Leave { at, heaps } if ok(at) && heaps.len() <= 64 => Ask::Leave { at, heaps },
            Ask::Toss { at, vel, item } if near(at, REACH) && ok(vel) && whole(&Loot::Item(item)) => Ask::Toss { at, vel: vel.clamp_length_max(20.0), item },
            Ask::Fired { from: a, to, gun } if near(a, REACH) && near(to, SHOT * 2.0) => Ask::Fired { from: a, to, gun },
            Ask::MendNear { at, by } if near(at, REACH) => Ask::MendNear { at, by: within(by, 0.0, 200.0)? },
            Ask::Batter { chunk, gate: n, harm } if gate(chunk, n) => Ask::Batter { chunk, gate: n, harm: within(harm, 0.0, 400.0)? },
            Ask::Damage { chunk, id, harm } if by(chunk) => Ask::Damage { chunk, id, harm: within(harm, 0.0, 400.0)? },
            Ask::Blasted { at, reach, element } if near(at, SHOT) => Ask::Blasted { at, reach: within(reach, 0.0, 14.0)?, element },
            Ask::Blow(mut b) => {
                if !ok(b.at) || !b.push.is_finite() || !self.foes.iter().any(|f| f.id == b.foe && near(f.at, SHOT)) { return None }
                b.harm = within(b.harm, 0.0, BLOW * super::foe::Foe::strength(level))?;
                b.shake = within(b.shake, 0.0, 60.0)?;
                b.push = b.push.clamp_length_max(24.0);
                Ask::Blow(b)
            }
            Ask::Parried { foe } if self.foes.iter().any(|f| f.id == foe && near(f.at, REACH)) => Ask::Parried { foe },
            Ask::Launch(mut s) if near(s.at, REACH) && ok(s.vel) && s.gravity.is_finite() && s.left.is_finite() => {
                s.whose = Whose::Hero(who);
                (s.harm, s.reach, s.left) = (within(s.harm, 0.0, BLOW * super::foe::Foe::strength(level))?, within(s.reach, 0.0, 14.0)?, s.left.min(12.0));
                Ask::Launch(s)
            }
            Ask::Patch(p) if near(p.at, SHOT) && p.left.is_finite() && p.left < 60.0 => Ask::Patch(p),
            Ask::Noise { at, metres } if near(at, SHOT) => Ask::Noise { at, metres: within(metres, 0.0, 140.0)? },
            Ask::Gate { chunk, gate: n } if gate(chunk, n) => Ask::Gate { chunk, gate: n },
            Ask::Lift { chunk, n, floor } if by(chunk) => Ask::Lift { chunk, n, floor },
            Ask::Board { chunk, gate: n, health } if gate(chunk, n) => Ask::Board { chunk, gate: n, health: within(health, 1.0, 4000.0)? },
            Ask::Unboard { chunk, gate: n } if gate(chunk, n) => Ask::Unboard { chunk, gate: n },
            Ask::Open { chunk, hold, luck } if by(chunk) => Ask::Open { chunk, hold, luck: within(luck, 0.0, 4.0)? },
            Ask::Clear { chunk, mess } if by(chunk) => Ask::Clear { chunk, mess },
            Ask::Page { chunk, page } if by(chunk) => Ask::Page { chunk, page },
            Ask::Lamp { chunk, lamp } if by(chunk) => Ask::Lamp { chunk, lamp },
            Ask::Place { what, at, turn } if near(at, REACH) => Ask::Place { what, at, turn },
            Ask::TakeDown { chunk, id } if by(chunk) => Ask::TakeDown { chunk, id },
            Ask::Toggle { chunk, id } if by(chunk) => Ask::Toggle { chunk, id },
            Ask::Grab { id } if self.drops.iter().any(|d| d.id == id && near(d.at, REACH)) => Ask::Grab { id },
            Ask::Store { chest, heap, item } if keep(chest) && item.is_none_or(|i| whole(&Loot::Item(i))) => Ask::Store { chest, heap, item },
            Ask::Fetch { chest, heap, item } if keep(chest) => Ask::Fetch { chest, heap, item },
            // To a friend one can go from anywhere, but not behind the wheel.
            Ask::Sit { car: id, seat } if car(id) || seat != 0 && self.cars.iter().any(|c| c.id == id && c.seats.iter().flatten().any(|s| *s != who)) => Ask::Sit { car: id, seat },
            Ask::Shove { car: id, vel } if car(id) && vel.is_finite() => Ask::Shove { car: id, vel: vel.clamp_length_max(SHOVES) },
            Ask::Fix { car: id, part, by } if car(id) => Ask::Fix { car: id, part, by: within(by, 0.0, 1.0)? },
            // Shot at from far off as well.
            Ask::Dent { car: id, part, by } if usize::from(part) < 4 && self.cars.iter().any(|c| c.id == id && near(c.at, SHOT)) => Ask::Dent { car: id, part, by: within(by, 0.0, 0.5)? },
            Ask::Refuel { car: id, litres } if car(id) => Ask::Refuel { car: id, litres: within(litres, 0.0, POURED)? },
            Ask::Pump { car: id } if car(id) => Ask::Pump { car: id },
            Ask::Service { car: id } if self.service_price(id).is_some() => Ask::Service { car: id },
            Ask::Hire { at, name } if near(at, REACH) && self.foes.iter().filter(|f| f.side == super::foe::Side::Friend).count() < FRIENDS => Ask::Hire { at, name: short(name) },
            Ask::Accept { mut quest } if ok(quest.at) => {
                // The story is told by whoever keeps the world, and only there.
                (quest.chapter, quest.met) = (None, false);
                (quest.pays, quest.least, quest.left) = (quest.pays.min(QUEST_PAYS), quest.least.min(Rare::Mythic), quest.left.clamp(1, 60));
                (quest.name, quest.about) = (short(quest.name), quest.about.chars().take(300).collect());
                Ask::Accept { quest }
            }
            Ask::Raise { who: down, on, more } if !on || near(self.of(down), REACH) => Ask::Raise { who: down, on, more },
            Ask::Shows(mut all) => { all.truncate(super::others::SHOWS_MOST); all.retain(|s| s.is_sound(from, SHOT) || s.is_sound(now, SHOT)); Ask::Shows(all) }
            Ask::Friend { id } if self.foes.iter().any(|f| f.id == id && f.side == super::foe::Side::Friend && near(f.at, REACH)) => Ask::Friend { id },
            Ask::Ping { at, what } if ok(at) => Ask::Ping { at, what },
            Ask::Mark { at } if at.is_none_or(ok) => Ask::Mark { at },
            Ask::Note { at, what } if ok(at) => Ask::Note { at, what },
            Ask::Stolen { foe, many } if self.foes.iter().any(|f| f.id == foe && f.kind == crate::data::foes::Kind::Magpie && near(f.at, REACH)) => Ask::Stolen { foe, many: many.min(super::arms::STOLEN_MOST) },
            Ask::Show { what } if whole(&Loot::Item(what)) => Ask::Show { what },
            Ask::Table(Says::Lay(o) | Says::Carries(o) | Says::Shake { gives: o, .. }) if !all_whole(&o) => return None,
            Ask::Hand { to, what } if whole(&what) => Ask::Hand { to, what },
            Ask::Seen { mut chunks, found } => { chunks.retain(|c| c.abs().max_element() < 20_000); chunks.truncate(SEES); Ask::Seen { chunks, found } }
            Ask::Spend { chest, heaps } if keep(chest) && heaps.len() <= 64 => Ask::Spend { chest, heaps },
            Ask::Tell { words } => Ask::Tell { words: short(words) },
            Ask::Say { words } => Ask::Say { words },
            Ask::Tune { good, longer } => Ask::Tune { good: within(good, 0.0, 1.0)?, longer },
            Ask::Kindle { many } if near(super::ember::HEARTH, REACH) => Ask::Kindle { many: many.min(super::ember::CARRIES) },
            Ask::Ring if near(super::pit::MIDDLE, 40.0) => Ask::Ring,
            Ask::Begin { what, at } if near(at, REACH) => Ask::Begin { what, at },
            Ask::Target { n } if self.pastime.as_ref().is_some_and(|p| near(p.at, REACH)) => Ask::Target { n },
            Ask::Kick { vel } if vel.is_finite() && near(self.ball.at, 80.0) => Ask::Kick { vel: vel.clamp_length_max(super::ball::FASTEST) },
            Ask::Fish { at, well } if near(at, REACH) => Ask::Fish { at, well: within(well, 0.0, 1.0)? },
            Ask::Dig { at } if near(at, REACH) => Ask::Dig { at },
            Ask::Wheel { at } if near(at, REACH) => Ask::Wheel { at },
            Ask::Dice { at } if near(at, REACH) => Ask::Dice { at },
            Ask::Firework { at } if near(at, REACH) => Ask::Firework { at },
            Ask::Tram { at, to } if near(at, REACH) && ok(to) => Ask::Tram { at, to },
            Ask::Soup { at } if near(at, REACH) => Ask::Soup { at },
            Ask::Touch { chunk, n, how, way } if way.is_finite() && [from, now].into_iter().any(|p| self.may_touch(p, (chunk, n), how)) => Ask::Touch { chunk, n, how, way: way.clamp_length_max(1.0) },
            // These name nothing that could be too much: what they ask is looked at where it is done.
            Ask::Meet { id, n, paid } if paid.is_none_or(|h| h.many <= super::encounters::ASKS_MOST) => Ask::Meet { id, n, paid },
            Ask::Rise | Ask::Fuse | Ask::Answer { .. } | Ask::HandIn { .. } | Ask::Drop { .. } | Ask::Table(_) | Ask::Hello { .. } | Ask::Bye => ask,
            _ => return None,
        })
    }

    /// The chunk somebody is in, for those who only know where they are.
    pub fn chunk_under(&self, who: Who) -> IVec2 {
        chunk_of(self.of(who))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data::{foes::Kind, stuff::Element}, sim::{body::Life, far::Hosting, game::Blow}};
    use glam::Vec2;

    fn with_a_guest() -> (Game, Hosting, Who) {
        let mut g = Game::new(5, Life::new("HOST"));
        let mut h = Hosting::default();
        let who = h.welcome(&mut g, &Life::new("GUEST")).expect("there is room");
        g.need_land(Vec3::new(32.0, 0.0, 48.0));
        if let Some(m) = g.mates.first_mut() { m.at = Vec3::new(32.0, 0.0, 44.0) }
        (g, h, who)
    }

    #[test]
    fn a_crooked_guest_gets_no_further_than_an_honest_one() {
        let (mut g, _, who) = with_a_guest();
        let foe = g.spawn(Kind::Husk, 1, Vec3::new(34.0, 0.0, 48.0)).id;
        let blow = |harm: f32| Ask::Blow(Blow { foe, harm, shake: 1.0, element: Element::None, takes: false, push: Vec2::ZERO, head: false, at: Vec3::ZERO, blade: false });
        assert!(matches!(g.fair(who, blow(1.0e30)), Some(Ask::Blow(b)) if b.harm < 2000.0));
        assert!(matches!(g.fair(who, blow(-50.0)), Some(Ask::Blow(b)) if b.harm == 0.0), "nobody heals them");
        assert!(g.fair(who, blow(f32::NAN)).is_none());
        // Doors that are not there, and chunks at the end of all numbers, stop nothing.
        assert!(g.fair(who, Ask::Board { chunk: IVec2::ZERO, gate: 60_000, health: 5.0 }).is_none());
        assert!(g.fair(who, Ask::Open { chunk: IVec2::splat(i32::MAX), hold: 0, luck: 1.0 }).is_none());
        // Friends are not hurt by being mended, and nothing is picked up from across the world.
        assert!(matches!(g.fair(who, Ask::MendNear { at: Vec3::new(32.0, 0.0, 48.0), by: -90.0 }), Some(Ask::MendNear { by, .. }) if by == 0.0));
        g.throw(Loot::Heap(heap(Stuff::Token, 5)), Vec3::new(400.0, 1.0, 0.0), 0.0);
        let id = g.drops[0].id;
        assert!(g.fair(who, Ask::Grab { id }).is_none());
        assert!(g.fair(who, Ask::Kindle { many: 500 }).is_some_and(|a| matches!(a, Ask::Kindle { many } if many <= super::super::ember::CARRIES)));
        let quest = super::super::story::Quest { id: 0, what: super::super::story::Errand::Find, name: "X".repeat(5000), about: String::new(), at: Vec3::ZERO, pays: u16::MAX, least: Rare::Great, left: 1, met: false, chapter: Some(9) };
        assert!(matches!(g.fair(who, Ask::Accept { quest }), Some(Ask::Accept { quest }) if quest.pays <= QUEST_PAYS && quest.chapter.is_none() && quest.name.len() <= WORDS));
    }

    #[test]
    fn nobody_plays_from_the_other_end_of_the_town() {
        use crate::sim::{chunk::Station, fairground, pastime::Sport};
        let mut g = Game::new(5, Life::new("TEST"));
        let mut at = |s: Station| g.places.chunk(fairground::AT).stations.iter().find(|x| x.0 == s).map(|x| x.1).unwrap();
        let (race, dice, pond) = (at(Station::Race), at(Station::Dice), at(Station::Magnet));
        assert!(g.fair(0, Ask::Begin { what: Sport::Race, at: race }).is_none());
        assert!(g.fair(0, Ask::Dice { at: dice }).is_none());
        assert!(g.fair(0, Ask::Fish { at: pond, well: 1.0 }).is_none());
        assert!(g.fair(0, Ask::Target { n: 3 }).is_none(), "there is no range on");
        g.hero.at = race;
        assert!(g.fair(0, Ask::Begin { what: Sport::Race, at: race }).is_some());
        assert!(g.fair(0, Ask::Kick { vel: Vec3::splat(f32::NAN) }).is_none());
        assert!(matches!(g.fair(0, Ask::Kick { vel: Vec3::X * 900.0 }), Some(Ask::Kick { vel }) if vel.length() < 60.0));
    }
}
