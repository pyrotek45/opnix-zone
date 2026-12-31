//! What is chosen before a game: the map, the rules, and who sits where. The host keeps it; the
//! others see it and ask for their own people and team.

use crate::{
    data::People,
    land::Land,
    maps,
    mind::Level,
    plans,
    round::{Tape, Up},
    rules::Mode,
    world::{Seat, World},
};
use oz_arcade::prelude::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const SPEEDS: [(&str, f32); 4] = [("RELAXED", 0.75), ("STEADY", 1.0), ("QUICK", 1.25), ("FURIOUS", 1.5)];
/// Any of them, found out only once it begins.
pub const ANY: u8 = 255;

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Who {
    #[default]
    Nobody,
    /// By the number of their seat in the room.
    Person(u8),
    Bot(Level),
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Place {
    pub who: Who,
    /// 0..3, or [`ANY`].
    pub people: u8,
    pub team: u8,
    /// The build order of a bot, or the one shown to a player.
    pub plan: u8,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct Shown {
    map: String,
    mode: Mode,
    speed: u8,
    places: Vec<Place>,
    /// So that guests know a map only the host has.
    starts: u8,
    /// Who only looks on, by their seats in the room.
    watchers: Vec<u8>,
    practice: bool,
}

/// What a player asks the host for: their people, side and build order, and whether they play at all.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Wish {
    pub people: u8,
    /// Which place, and which team it is to be for.
    pub place: u8,
    pub team: u8,
    pub plan: u8,
    pub watch: bool,
}

#[derive(Resource)]
pub struct Table {
    /// Which of [`maps::all`], and after them those made here.
    pub map: usize,
    pub own: Vec<Arc<Land>>,
    pub speed: u8,
    pub places: [Place; 6],
    /// What a guest sees of the host's.
    pub theirs: Option<(String, Mode, u8)>,
    /// Whether the host's is for practice.
    told: bool,
    /// To be played instead of a new game.
    pub tape: Option<Tape>,
    /// My own wishes, sent to the host.
    pub wish: Wish,
    wished: Option<Wish>,
    /// Those who only look on. Their places go to bots, or to friends.
    pub watchers: Vec<u8>,
    /// A map just being made, to be tried.
    pub trying: Option<Arc<Land>>,
    pub sort: Sort,
    /// Of bots that sit down by themselves.
    pub level: Level,
}

impl Default for Table {
    fn default() -> Self {
        let mut t = Self { map: 0, own: Vec::new(), speed: 2, places: [Place { plan: ANY, ..Place::default() }; 6], theirs: None, told: false, tape: None, wish: Wish { plan: ANY, ..Wish::default() }, wished: None, watchers: Vec::new(), trying: None, sort: Sort::Duel, level: Level::Easy };
        t.places[1] = Place { who: Who::Bot(Level::Easy), people: ANY, team: 1, plan: ANY };
        t
    }
}

/// What kind of game is looked for; the maps to choose from follow from it.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Sort {
    /// With a build order beside the picture, and nobody at all to fight if so wished.
    Practice,
    #[default]
    Duel,
    Pairs,
    Triples,
    /// Everyone here on one side, bots on the other.
    Together,
    Holdout,
    Story,
    /// Maps made here.
    Own,
}

impl Sort {
    pub const ALL: [Sort; 8] = [Sort::Practice, Sort::Duel, Sort::Pairs, Sort::Triples, Sort::Together, Sort::Holdout, Sort::Story, Sort::Own];
    pub fn name(self) -> &'static str {
        match self {
            Sort::Practice => "PRACTICE",
            Sort::Duel => "1 AGAINST 1",
            Sort::Pairs => "2 AGAINST 2",
            Sort::Triples => "3 AGAINST 3",
            Sort::Together => "TOGETHER AGAINST BOTS",
            Sort::Holdout => "HOLD OUT TOGETHER",
            Sort::Story => "A STORY",
            Sort::Own => "MAPS MADE HERE",
        }
    }
}

/// Everything a machine needs to set the same battle out.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Deal {
    pub land: Vec<u8>,
    pub map: String,
    pub mode: Mode,
    pub seed: u64,
    pub speed: u8,
    pub places: Vec<Option<Dealt>>,
    /// The build orders are shown while it is played.
    pub practice: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Dealt {
    pub name: String,
    pub color: u8,
    pub people: People,
    pub team: u8,
    pub person: Option<u8>,
    pub bot: Option<(Level, u8)>,
    /// The build order to be shown, if any.
    pub plan: u8,
}

impl Deal {
    pub fn world(&self) -> Option<World> {
        let land = Arc::new(Land::read(&self.land)?);
        let seats: Vec<Option<Seat>> = self.places.iter().enumerate().map(|(i, p)| p.as_ref().map(|p| Seat { people: p.people, team: p.team, start: i as u8, bot: p.bot })).collect();
        Some(World::new(land, &seats, self.seed, self.mode))
    }
    pub fn speed(&self) -> f32 {
        SPEEDS[self.speed as usize % SPEEDS.len()].1
    }
}

impl Table {
    pub fn maps(&self) -> usize {
        maps::all().len() + self.own.len()
    }
    pub fn land(&self, i: usize) -> (Arc<Land>, Mode) {
        let all = maps::all();
        match all.get(i) {
            Some(b) => (b.land.clone(), b.mode),
            None => self.own.get(i - all.len()).map_or_else(|| (all[0].land.clone(), all[0].mode), |l| (l.clone(), mode_of(l))),
        }
    }
    /// The maps for a kind of game.
    pub fn fitting(&self, s: Sort) -> Vec<usize> {
        let made = maps::all().len();
        (0..self.maps()).filter(|i| {
            let (land, mode) = self.land(*i);
            let n = land.starts.len();
            match s {
                Sort::Own => *i >= made,
                _ if *i >= made => false,
                Sort::Duel | Sort::Practice => mode == Mode::Battle && n == 2,
                Sort::Pairs => mode == Mode::Battle && n == 4,
                Sort::Triples => mode == Mode::Battle && n == 6,
                Sort::Together => mode == Mode::Battle && n >= 4,
                Sort::Holdout => mode == Mode::Holdout,
                Sort::Story => mode == Mode::Story,
            }
        }).collect()
    }
    pub fn chosen(&self) -> (Arc<Land>, Mode) {
        match &self.trying {
            Some(l) => (l.clone(), mode_of(l)),
            None => self.land(self.map),
        }
    }
    /// Places there are on this map.
    pub fn starts(&self) -> usize {
        self.chosen().0.starts.len().clamp(1, 6)
    }
    /// Places on the map that is played, also when it is the host's.
    pub fn places_here(&self) -> usize {
        self.theirs.as_ref().map_or(self.starts(), |s| s.2 as usize).clamp(1, 6)
    }
    /// The team after (or before) that of place `i`, of those there are.
    pub fn next_team(&self, i: usize, by: i32) -> u8 {
        let mut teams: Vec<u8> = self.places[..self.places_here()].iter().map(|p| p.team).chain([0, 1]).collect();
        teams.sort_unstable();
        teams.dedup();
        let at = teams.iter().position(|t| *t == self.places[i].team).unwrap_or(0) as i32;
        teams[(at + by).rem_euclid(teams.len() as i32) as usize]
    }
    /// Whoever sits at `i` goes over to a team: into an empty place of theirs, or they and a bot change
    /// places, so that the sides stay as they were and everybody starts beside their own. With two
    /// places the two change over. If only people sit there, they are one more.
    pub fn change_team(&mut self, i: usize, team: u8) {
        let n = self.places_here();
        if i >= n || self.places[i].team == team {
            return;
        }
        let free = |bots: bool| (0..n).find(|j| self.places[*j].team == team && if bots { matches!(self.places[*j].who, Who::Bot(_)) } else { self.places[*j].who == Who::Nobody });
        let to = if n == 2 { Some(1 - i) } else { free(false).or_else(|| free(true)) };
        match to {
            Some(j) => self.swap(i, j),
            None => self.places[i].team = team,
        }
    }
    /// They change places; the teams stay where they are.
    fn swap(&mut self, i: usize, j: usize) {
        let (a, b) = (self.places[i], self.places[j]);
        self.places[i] = Place { team: a.team, ..b };
        self.places[j] = Place { team: b.team, ..a };
    }
    /// Whoever sits at `i` moves to `j`, unless a person sits there.
    pub fn sit(&mut self, i: usize, j: usize) -> bool {
        let n = self.places_here();
        let free = i < n && j < n && i != j && !matches!(self.places[j].who, Who::Person(_));
        if free {
            self.swap(i, j);
        }
        free
    }
    /// What a player says to the host who wants to be at place `j`.
    pub fn ask_for(&mut self, j: usize) {
        self.wish = Wish { place: j as u8, team: self.places[j].team, watch: false, ..self.wish };
    }
    /// Everybody somewhere else, as luck has it.
    pub fn shuffle(&mut self, mut luck: u64) {
        let on: Vec<usize> = (0..self.starts()).filter(|i| self.places[*i].who != Who::Nobody).collect();
        for k in (1..on.len()).rev() {
            luck = luck.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
            self.swap(on[k], on[(luck >> 33) as usize % (k + 1)]);
        }
    }
    /// Bots of one kind in every place nobody has; none: all of them go.
    pub fn bots(&mut self, level: Option<Level>) {
        self.level = level.unwrap_or(self.level);
        let n = self.starts();
        for p in self.places.iter_mut().take(n).filter(|p| !matches!(p.who, Who::Person(_))) {
            *p = match level {
                Some(l) if matches!(p.who, Who::Bot(_)) => Place { who: Who::Bot(l), ..*p },
                Some(l) => Place { who: Who::Bot(l), people: ANY, plan: ANY, ..*p },
                None => Place { who: Who::Nobody, ..*p },
            };
        }
    }
    /// The host sends somebody to those who look on.
    pub fn look_on(&mut self, id: u8, room: &Room) {
        self.seat(id, true);
        self.tidy(room);
    }
    /// Sits people down where there is room, and gives each side of the map a team.
    pub fn tidy(&mut self, room: &Room) {
        let (n, mode) = (self.starts(), self.chosen().1);
        let all: Vec<u8> = room.seats().iter().map(|s| s.id).collect();
        self.watchers.retain(|w| all.contains(w));
        let here: Vec<u8> = all.into_iter().filter(|id| !self.watchers.contains(id)).collect();
        for p in &mut self.places {
            if let Who::Person(id) = p.who && !here.contains(&id) {
                // (Whoever gets up to look on leaves a bot behind; whoever is gone, an empty chair.)
                p.who = if self.watchers.contains(&id) && mode == Mode::Battle { Who::Bot(self.level) } else { Who::Nobody };
            }
        }
        for i in n..6 {
            if let Who::Person(_) = self.places[i].who && let Some(free) = (0..n).find(|j| !matches!(self.places[*j].who, Who::Person(_))) {
                self.places[free].who = self.places[i].who;
            }
            self.places[i].who = Who::Nobody;
        }
        for id in here {
            if self.places.iter().any(|p| p.who == Who::Person(id)) {
                continue;
            }
            // (Together: on the side of the others who are here.)
            let near = (0..n).find(|i| self.sort == Sort::Together && self.places[*i].team == 0 && !matches!(self.places[*i].who, Who::Person(_)));
            let free = near.or_else(|| (0..n).find(|i| self.places[*i].who == Who::Nobody)).or_else(|| (0..n).find(|i| matches!(self.places[*i].who, Who::Bot(_))));
            if let Some(i) = free {
                self.places[i] = Place { who: Who::Person(id), people: if id == room.me { self.wish.people } else { 0 }, plan: ANY, ..self.places[i] };
            }
        }
        if mode != Mode::Battle {
            self.places.iter_mut().for_each(|p| p.team = 0);
        } else if self.places[..n].iter().filter(|p| p.who != Who::Nobody).all(|p| p.team == self.places[0].team) {
            self.places.iter_mut().enumerate().for_each(|(i, p)| p.team = i as u8 % 2);
        }
    }
    /// A map was chosen: teams by the side they start on, bots in the empty places of a battle.
    pub fn fill(&mut self, room: &Room) {
        let (n, mode, level) = (self.starts(), self.chosen().1, self.level);
        for (i, p) in self.places.iter_mut().enumerate().take(n) {
            p.team = if mode == Mode::Battle { i as u8 % 2 } else { 0 };
            if p.who == Who::Nobody && mode == Mode::Battle {
                *p = Place { who: Who::Bot(level), people: ANY, plan: ANY, ..*p };
            } else if mode == Mode::Story && matches!(p.who, Who::Bot(_)) {
                p.who = Who::Nobody;
            }
        }
        // Everyone on one side: those here take the places of the first team.
        if self.sort == Sort::Together {
            let away: Vec<usize> = (0..n).filter(|i| self.places[*i].team != 0 && matches!(self.places[*i].who, Who::Person(_))).collect();
            for i in away {
                if let Some(j) = (0..n).find(|j| self.places[*j].team == 0 && !matches!(self.places[*j].who, Who::Person(_))) {
                    let (a, b) = (self.places[i], self.places[j]);
                    self.places[i] = Place { team: a.team, ..b };
                    self.places[j] = Place { team: b.team, ..a };
                }
            }
        }
        self.tidy(room);
    }
    /// The kind of game of last time.
    fn recall(&mut self, sort: i64, room: &Room) {
        // (0: never chosen.)
        let Some(sort) = usize::try_from(sort - 1).ok().and_then(|i| Sort::ALL.get(i)) else { return };
        if let Some(map) = self.fitting(*sort).first() {
            (self.sort, self.map) = (*sort, *map);
            self.fill(room);
        }
    }
    /// Sits down, or gets up to look on.
    pub fn watch(&mut self, room: &Room, on: bool) {
        self.wish.watch = on;
        if room.hosting() {
            self.seat(room.me, on);
            self.tidy(room);
        }
    }
    fn seat(&mut self, id: u8, watch: bool) {
        self.watchers.retain(|w| *w != id);
        if watch {
            self.watchers.push(id);
        }
    }
    /// Whether build orders are shown in the game to come.
    pub fn practice(&self) -> bool {
        if self.theirs.is_some() { self.told } else { self.sort == Sort::Practice }
    }
    /// Whether there are sides at all.
    pub fn battle(&self) -> bool {
        self.theirs.as_ref().map_or(self.chosen().1, |s| s.1) == Mode::Battle
    }
    /// Gives a guest what they asked for.
    pub fn grant(&mut self, from: u8, wish: Wish) {
        let Some(i) = self.places.iter().position(|p| p.who == Who::Person(from)) else { return };
        let p = &mut self.places[i];
        (p.people, p.plan) = (if (wish.people as usize) < People::ALL.len() { wish.people } else { ANY }, wish.plan);
        let to = wish.place as usize;
        if to != i {
            self.sit(i, to);
        } else if wish.team < 6 && self.battle() {
            self.change_team(i, wish.team);
        }
    }
    /// What stands in the way of a start.
    pub fn trouble(&self) -> Option<&'static str> {
        let on: Vec<&Place> = self.places[..self.places_here()].iter().filter(|p| p.who != Who::Nobody).collect();
        if on.is_empty() {
            Some("NOBODY PLAYS")
        } else if !self.practice() && self.battle() && on.len() == 1 {
            Some("NOBODY TO FIGHT YET: SEND A FRIEND THE CODE, OR CHOOSE BOTS")
        } else if !self.practice() && self.battle() && on.iter().all(|p| p.team == on[0].team) {
            Some("EVERYONE IS ON ONE TEAM: NOBODY TO FIGHT")
        } else {
            None
        }
    }
    pub fn deal(&self, room: &Room, seed: u64) -> Deal {
        let (land, mode) = self.chosen();
        let mut luck = seed | 1;
        let mut roll = |n: usize| {
            luck ^= luck << 13;
            luck ^= luck >> 7;
            luck ^= luck << 17;
            (luck >> 33) as usize % n.max(1)
        };
        let mut worn: Vec<u8> = room.seats().iter().map(|s| s.color).collect();
        let mut names: Vec<&str> = BOTS.to_vec();
        let places = self.places[..self.starts()].iter().map(|p| {
            let people = People::ALL[if p.people == ANY { roll(People::ALL.len()) } else { p.people as usize % People::ALL.len() }];
            let plans = plans::of(people).count();
            let plan = if p.plan == ANY { roll(plans) as u8 } else { p.plan % plans.max(1) as u8 };
            let d = |name, color, person, bot, plan| Some(Dealt { name, color, people, team: p.team, person, bot, plan });
            match p.who {
                Who::Nobody => None,
                Who::Person(id) => d(room.name(id), room.seat(id).map_or(0, |s| s.color), Some(id), None, if self.sort == Sort::Practice { p.plan } else { ANY }),
                Who::Bot(level) => {
                    let color = (0..crate::GAME.colors.len() as u8).find(|c| !worn.contains(c)).unwrap_or(0);
                    worn.push(color);
                    d(names.remove(roll(names.len())).to_string(), color, None, Some((level, plan)), plan)
                }
            }
        }).collect();
        Deal { land: land.write(), map: land.name.clone(), mode, seed, speed: self.speed, places, practice: self.sort == Sort::Practice }
    }
    pub fn pack(&self) -> Vec<u8> {
        let (land, mode) = self.chosen();
        bincode::serialize(&Shown { map: land.name.clone(), mode, speed: self.speed, places: self.places.to_vec(), starts: self.starts() as u8, watchers: self.watchers.clone(), practice: self.sort == Sort::Practice }).unwrap_or_default()
    }
    pub fn unpack(&mut self, bytes: &[u8]) {
        let Ok(s) = bincode::deserialize::<Shown>(bytes) else { return };
        for (p, t) in self.places.iter_mut().zip(&s.places) {
            *p = *t;
        }
        self.speed = s.speed;
        (self.watchers, self.told) = (s.watchers, s.practice);
        self.theirs = Some((s.map, s.mode, s.starts));
    }
    /// The place this machine's player sits in.
    pub fn mine(&self, room: &Room) -> Option<usize> {
        self.places.iter().position(|p| p.who == Who::Person(room.me))
    }
}

/// Bots' names.
const BOTS: [&str; 12] = ["FOREMAN", "OLD MOTHER", "TALLYMAN", "SALT", "THE CLERK", "NIGHT SHIFT", "BRASS", "LONG ANNA", "QUARRY", "NUMBER NINE", "MUD", "THE USHER"];

/// A map of one's own is a battle, unless its own rules can end it.
pub fn mode_of(l: &Land) -> Mode {
    use crate::land::Then;
    if l.rules.iter().any(|r| r.then.iter().any(|t| matches!(t, Then::Win))) { Mode::Story } else if l.starts.len() < 2 { Mode::Holdout } else { Mode::Battle }
}

/// Before a game: everyone's place, and what guests wish for.
pub fn run(mut table: ResMut<Table>, mut room: ResMut<Room>, profile: Res<Profile>, mut begun: Local<bool>) {
    if !*begun {
        *begun = true;
        table.wish.people = profile.get("people").try_into().unwrap_or(0);
        table.own = crate::editor::shelf();
        table.recall(profile.get("sort"), &room);
    }
    if room.playing() || room.seats().is_empty() {
        return;
    }
    let t = table.bypass_change_detection();
    if room.hosting() {
        t.theirs = None;
        for (from, up) in room.hear::<Up>() {
            let Up::Wish(wish) = up else { continue };
            if t.watchers.contains(&from) != wish.watch {
                t.seat(from, wish.watch);
                t.tidy(&room);
            }
            t.grant(from, wish);
        }
        t.tidy(&room);
    } else if room.online() && !room.joining() && t.theirs.is_some() {
        if t.wished.is_none() {
            // (Sat down on the side the host has room on.)
            let Some(i) = t.mine(&room) else { return };
            (t.wish.place, t.wish.team, t.wish.watch) = (i as u8, t.places[i].team, false);
        }
        if t.wished != Some(t.wish) {
            t.wished = Some(t.wish);
            room.say(&Up::Wish(t.wish));
        }
    } else {
        t.wished = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sat(who: &[(Who, u8)], starts: usize) -> Table {
        let mut t = Table::default();
        t.map = (0..t.maps()).find(|m| t.land(*m).0.starts.len() == starts && t.land(*m).1 == Mode::Battle).unwrap();
        for (p, (who, team)) in t.places.iter_mut().zip(who) {
            (p.who, p.team) = (*who, *team);
        }
        t
    }
    /// Who is on a team, by the places on the map.
    fn on(t: &Table, team: u8) -> Vec<Who> {
        t.places[..t.starts()].iter().filter(|p| p.team == team && p.who != Who::Nobody).map(|p| p.who).collect()
    }
    fn ask(t: &mut Table, who: u8, team: u8) {
        let place = t.places.iter().position(|p| p.who == Who::Person(who)).unwrap_or(0) as u8;
        t.grant(who, Wish { people: 1, place, team, plan: ANY, watch: false });
    }

    #[test]
    fn everybody_can_choose_their_team() {
        const BOT: Who = Who::Bot(Level::Hard);
        let (host, guest) = (Who::Person(0), Who::Person(1));
        // Two with a bot each: the guest joins the host, and the bots are left to each other.
        let mut t = sat(&[(host, 0), (guest, 1), (BOT, 0), (BOT, 1)], 4);
        ask(&mut t, 1, 0);
        assert_eq!((on(&t, 0), on(&t, 1)), (vec![host, guest], vec![BOT, BOT]));
        assert_eq!(t.places.iter().find(|p| p.who == guest).unwrap().people, 1);
        // The same asked again (with other people, say) changes nothing.
        ask(&mut t, 1, 0);
        assert_eq!(on(&t, 0), vec![host, guest]);
        // And back.
        ask(&mut t, 1, 1);
        assert_eq!(on(&t, 1).len(), 2);
        assert!(on(&t, 1).contains(&guest) && t.trouble().is_none());
        // An empty place is taken before a bot is moved.
        let mut t = sat(&[(host, 0), (guest, 1), (Who::Nobody, 0), (BOT, 1)], 4);
        ask(&mut t, 1, 0);
        assert_eq!((on(&t, 0), on(&t, 1)), (vec![host, guest], vec![BOT]));
        // Nobody to change with: three against one, if that is what they want.
        let mut t = sat(&[(host, 0), (guest, 1), (Who::Person(2), 0), (BOT, 1)], 4);
        ask(&mut t, 1, 0);
        assert_eq!(on(&t, 0).len(), 3);
        // Two places: they change over, and there is still somebody to fight.
        let mut t = sat(&[(host, 0), (guest, 1)], 2);
        ask(&mut t, 1, 0);
        assert_eq!((on(&t, 0), on(&t, 1), t.trouble()), (vec![guest], vec![host], None));
        // A certain place: a bot makes room, a person does not.
        let mut t = sat(&[(host, 0), (guest, 1), (BOT, 0), (BOT, 1)], 4);
        let to = |place| Wish { people: 1, place, team: 0, plan: ANY, watch: false };
        t.grant(1, to(2));
        assert_eq!((t.places[2].who, t.places[2].team, t.places[1].who, t.places[1].team), (guest, 0, BOT, 1));
        t.grant(1, to(0));
        t.grant(1, to(77));
        assert_eq!((t.places[0].who, t.places[2].who), (host, guest));
        // Mixed up, everybody is still there, two on each side.
        for luck in 0..20 {
            t.shuffle(luck);
            assert_eq!((on(&t, 0).len(), on(&t, 1).len()), (2, 2));
            assert!([host, guest].iter().all(|w| t.places.iter().filter(|p| p.who == *w).count() == 1));
        }
        t.bots(None);
        assert_eq!(t.places.iter().filter(|p| p.who != Who::Nobody).count(), 2);
        t.bots(Some(Level::Hard));
        assert_eq!(on(&t, 0).len() + on(&t, 1).len(), 4);
        // Nonsense from outside does nothing.
        let mut t = sat(&[(guest, 0), (host, 1)], 2);
        ask(&mut t, 1, 200);
        ask(&mut t, 9, 1);
        assert_eq!(on(&t, 0), vec![guest]);
    }
}
