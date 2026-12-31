//! What friends need to stay together in a large town, and everybody to get about in it: the places
//! one can ride to, marks that all can see, words that take one press, and telling the others
//! what one found.

use crate::{
    arenas::ARENAS,
    battle::{Kind, Who},
    below, city::{self, CITY, DISH_ROOM, SITES},
    folk,
    pages::{DISTRICT_NAMES, GREEN_NAMES},
    parts::Id,
    purse,
    rules::Rare,
    town::{Event, Near, Town, seat},
    walker::Walker,
};
use bevy::math::Vec3Swizzles;
use oz_arcade::{prelude::*, room::Room, save::Profile};
use serde::{Deserialize, Serialize};

// ---- Places -------------------------------------------------------------------------------------------

/// What a place is called.
pub fn place_name(site: usize) -> &'static str {
    match site {
        0 => "THE PLAZA",
        below::GROTTO => DISTRICT_NAMES[6],
        below::BELFRY => DISTRICT_NAMES[7],
        below::WELL => "THE WELL",
        city::TOWER_SITE => "THE GLASS TOWER",
        k if k >= city::HIDDEN => folk::COURTS[(k - city::HIDDEN) % folk::ALLEYS],
        k if k >= crate::doings::GREENS => GREEN_NAMES[(k - crate::doings::GREENS) % GREEN_NAMES.len()],
        k => DISTRICT_NAMES[k - 1],
    }
}

/// The places on this player's map. (A hidden court is on it once it was found, those below once
/// one has been down there.)
pub fn places(p: &Profile) -> Vec<usize> {
    (0..SITES).filter(|k| if *k >= city::TOWN { p.get("below") > 0 } else { !(city::HIDDEN..city::TOWN).contains(k) || purse::court(p, k - city::HIDDEN) }).collect()
}

/// Whether the tram goes there: only to where one has walked once.
pub fn been(p: &Profile, site: usize) -> bool {
    site == 0 || p.get(&format!("been{site}")) > 0
}

/// Remembers a place the first time somebody stands in it; true if this was that.
pub fn arrive(p: &mut Profile, at: Vec2) -> bool {
    let Some(k) = (0..SITES).find(|k| CITY.dishes[*k].distance(at) < city::room(*k) + 1.0) else { return false };
    let news = !been(p, k);
    if news {
        p.set(&format!("been{k}"), 1);
    }
    news
}

/// How far from the middle of a dish one gets off.
const BESIDE: f32 = DISH_ROOM + 2.6;

/// Puts somebody down beside a dish, looking at it.
pub fn beside(me: &mut Walker, site: usize) {
    let c = CITY.dishes[site % SITES];
    let middle = if below::is(c) { below::BELOW } else { Vec2::ZERO };
    let out = (middle - c).normalize_or(Vec2::Y);
    put(me, c + out * BESIDE, c);
}

/// Puts somebody near a friend.
pub fn beside_friend(me: &mut Walker, at: Vec2) {
    const NEAR: f32 = 2.2;
    // (Wherever there is no wall in between.)
    let spot = (0..8).map(|k| at + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * NEAR).max_by(|a, b| {
        let free = |s: &Vec2| -city::bump(*s, 0.0).distance(*s);
        free(a).total_cmp(&free(b))
    });
    put(me, spot.unwrap_or(at), at);
}

fn put(me: &mut Walker, at: Vec2, facing: Vec2) {
    let at = city::bump(at, 0.0);
    me.at = at.extend(0.0).xzy();
    me.vel = Vec3::ZERO;
    me.yaw = city::heading((facing - at).normalize_or(Vec2::Y));
    me.look = Vec2::new(me.yaw, -0.15);
}

// ---- Marks --------------------------------------------------------------------------------------------

/// What somebody points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Point {
    Here,
    Folk(u8),
    Dish(u8),
    Crate,
    Shop(u8),
}

/// A mark in the town, for everyone to see.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub from: u8,
    pub at: Vec2,
    pub what: Point,
    pub left: f32,
}

/// Seconds a mark stays, and how far one can point.
pub const MARK_STAYS: f32 = 12.0;
const POINTS: f32 = 48.0;
/// How near the line of sight has to pass something to mean it.
const MEANS: f32 = 2.4;

impl Mark {
    pub fn told(&self) -> String {
        match self.what {
            Point::Here => "HERE".into(),
            Point::Folk(n) => folk::person(n % folk::FOLK as u8).name.into(),
            Point::Dish(n) => place_name(n as usize % SITES).into(),
            Point::Crate => "A CRATE".into(),
            Point::Shop(n) => CITY.shops.get(n as usize).map_or("HERE", |s| s.kind.name()).into(),
        }
    }
}

/// What one looks at: a thing if there is one in the way, else a spot on the ground.
pub fn look_at(r: &Town, eye: &Transform) -> (Vec2, Point) {
    let way = *eye.forward();
    let far = city::clear(eye.translation, way, if way.y < -0.01 { (eye.translation.y / -way.y).min(POINTS) } else { POINTS });
    let (from, along) = (eye.translation.xz(), way.xz().normalize_or(Vec2::NEG_Y));
    let mut best: Option<(f32, Vec2, Point)> = None;
    let mut look = |at: Vec2, what: Point| {
        let d = at - from;
        let (ahead, off) = (d.dot(along), d.perp_dot(along).abs());
        // (Not what is behind oneself, and not through a house.)
        if ahead > 4.0 && ahead < POINTS && off < MEANS && city::clear(eye.translation, Vec3::new(d.x, 0.0, d.y).normalize_or(Vec3::Z), d.length()) > d.length() - 1.5 {
            let k = off + ahead * 0.05;
            if best.is_none_or(|b| k < b.0) {
                best = Some((k, at, what));
            }
        }
    };
    r.folk.iter().enumerate().for_each(|(n, f)| look(f.at, Point::Folk(n as u8)));
    r.crates.iter().filter(|c| !c.2).for_each(|c| look(c.1, Point::Crate));
    CITY.dishes.iter().enumerate().for_each(|(n, at)| look(*at, Point::Dish(n as u8)));
    CITY.shops.iter().enumerate().for_each(|(n, s)| look(s.door, Point::Shop(n as u8)));
    best.map_or((from + along * way.xz().length() * far, Point::Here), |b| (b.1, b.2))
}

// ---- Words -------------------------------------------------------------------------------------------

/// What one says most, for whoever has no keyboard at hand.
pub const PHRASES: [&str; 8] = ["COME TO ME!", "LET US PLAY TOGETHER", "WAIT FOR ME", "ON MY WAY", "GOOD GAME!", "AGAIN?", "THANKS!", "LOOK AT THIS!"];

/// Rare enough for the others to hear of it.
const TOLD_FROM: Rare = Rare::Legendary;

pub fn found(id: Id) -> Option<String> {
    (id.part().rare >= TOLD_FROM).then(|| format!("I FOUND {}! {}", id.part().name, id.part().rare.name()))
}

/// What the others should hear of what just happened to this player.
pub fn boast(e: &Event) -> Option<String> {
    match e {
        Event::Rank(k) => Some(format!("THEY CALL ME {} NOW", purse::RANKS[*k].0)),
        Event::Found(purse::Found::Part(id, _)) | Event::Landed(crate::doings::Catch::Part(id, _)) => found(*id),
        Event::Court(_) => Some("I FOUND A HIDDEN COURT".into()),
        _ => None,
    }
}

/// How somebody else's battle ended, in their own words; nothing for those that do not matter.
pub fn news_of(kind: Kind, won: bool) -> Option<String> {
    match (kind, won) {
        (Kind::Trainer(foe), true) => Some(format!("I BEAT {}", folk::person(foe).name)),
        (Kind::Cup(_, n), true) if n + 1 == crate::doings::ROUNDS => Some("I WON A CUP".into()),
        (Kind::Deep(n), true) if crate::battle::boss(n) => Some(format!("I BEAT THE GUARDIAN OF FLOOR {n}")),
        (Kind::Giant(_), true) => Some("THE BIG ONE IS DOWN".into()),
        _ => None,
    }
}

/// What a friend is doing, in a few words.
pub fn doing(r: &Town, room: &Room, id: u8) -> String {
    if let Some((b, i)) = seat(&r.all, Who::Player(id)) {
        let b = &r.all.battles[b].1;
        let foe = b.tops.iter().find(|t| t.team != b.tops[i].team).map_or(String::new(), |t| crate::town::name(t.who, b.kind, room));
        return format!("PLAYS {foe}");
    }
    if let Some(q) = r.all.queues.iter().find(|q| q.who.contains(&id)) {
        return format!("WAITS FOR YOU: {}", place_name(q.site as usize));
    }
    r.others.iter().find(|o| o.0 == id).map_or("ON THE WAY".into(), |o| whereabouts(o.1.at.xz()).into())
}

/// So far from its middle people still say they are at the plaza: as far as its shops.
pub const PLAZA_REACH: f32 = 36.0;

/// The place or the quarter somebody is in.
pub fn whereabouts(at: Vec2) -> &'static str {
    match (0..SITES).find(|k| CITY.dishes[*k].distance(at) < city::room(*k) + 1.0) {
        // (A court is for each to find.)
        Some(k) if (city::HIDDEN..city::TOWN).contains(&k) => "SOMEWHERE HIDDEN",
        Some(k) => place_name(k),
        None if below::is(at) => "THE UNDERTOWN",
        None if at.length() < PLAZA_REACH => place_name(0),
        None => DISTRICT_NAMES[city::quarter(at) as usize],
    }
}

/// The dish the next battle of one's own would be played in, by name.
pub fn my_dish(p: &Profile) -> &'static str {
    ARENAS[purse::my_arena(p) as usize].name
}

/// The friend somebody stands next to or talks to.
pub fn friend(r: &Town) -> Option<u8> {
    if let Some(Near::Friend(id)) = r.talk { Some(id) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parts;

    #[test]
    fn the_tram_goes_only_where_one_has_been() {
        let mut p = Profile::default();
        assert!(been(&p, 0) && !been(&p, 3));
        assert!(places(&p).iter().all(|k| *k < city::HIDDEN), "nothing hidden and nothing below is given away");
        assert!(arrive(&mut p, CITY.dishes[3]) && been(&p, 3));
        assert!(!arrive(&mut p, CITY.dishes[3]), "only the first time is news");
        p.set("below", 1);
        p.set("court2", 1);
        assert!(places(&p).contains(&below::WELL) && places(&p).contains(&(city::HIDDEN + 2)));
    }

    #[test]
    fn one_gets_off_beside_every_dish_and_not_in_a_wall() {
        for k in 0..SITES {
            let mut me = Walker::default();
            beside(&mut me, k);
            let at = me.at.xz();
            assert!(at.distance(CITY.dishes[k]) < city::room(k) + 1.0, "{} is reached", place_name(k));
            assert!(at.distance(city::bump(at, 0.0)) < 0.05, "{}: nobody stands in something", place_name(k));
            assert_eq!(below::is(at), k >= city::TOWN);
        }
    }

    #[test]
    fn what_is_kept_is_never_melted() {
        let mut p = Profile::default();
        let (a, b) = (parts::all().next().expect("one"), parts::all().nth(1).expect("two"));
        for id in [a, a, a, b, b] {
            purse::gain(&mut p, id);
        }
        purse::keep(&mut p, a, true);
        assert_eq!(purse::melt(&mut p), b.part().rare.scrap());
        assert_eq!((purse::has(&p, a), purse::has(&p, b)), (3, 1));
    }
}
