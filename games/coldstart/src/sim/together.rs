//! What makes it easy to be out there with others: pointing at things, one map for everybody, handing
//! things over, finding each other again, and using what lies in the chests one stands beside.

use super::{
    bag::Item,
    body::xz,
    chunk::{CarKind, Job},
    game::{Ask, Game, Keep, News, Tell, Who},
    loot::Loot,
    places::Placed,
    world::{Land, chunk_of, middle_of},
};
use crate::data::{
    cues::Cue,
    foes::Kind,
    recipes::Works,
    stuff::{Heap, KINDS, Rare, Sort, Stuff, heap},
};
use glam::{IVec2, Vec3};
use serde::{Deserialize, Serialize};

/// Seconds something stays pointed at.
pub const PING_SECONDS: f32 = 14.0;
/// Metres from which a chest can be used without opening it.
const BESIDE: f32 = 14.0;
/// Tokens for each hundred metres by train.
const FARE: f32 = 1.6;
/// How close to somebody who calls the night tram one is taken along.
const TRAM_TAKES: f32 = 5.0;
/// How near something that hunts has to be for nobody to be able to slip away.
const WATCHED: f32 = 26.0;

/// What is pointed at.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Pointed {
    Here,
    Foe(Kind),
    Item(Item),
    Heap(Heap),
    Car(CarKind),
    Door,
    Chest,
    Person,
}

impl Pointed {
    pub fn words(&self) -> String {
        match self {
            Pointed::Here => "THERE".into(),
            Pointed::Foe(k) => k.facts().name.into(),
            Pointed::Item(i) => i.name(),
            Pointed::Heap(h) => format!("{} {}", h.many, h.what.name()),
            Pointed::Car(k) => k.facts().name.into(),
            Pointed::Door => "WAY IN".into(),
            Pointed::Chest => "NOT SEARCHED YET".into(),
            Pointed::Person => "SOMEBODY".into(),
        }
    }
    pub fn danger(&self) -> bool {
        matches!(self, Pointed::Foe(_))
    }
}

/// Something somebody pointed at.
#[derive(Clone, Copy, Debug)]
pub struct Pinged {
    pub who: Who,
    pub at: Vec3,
    pub what: Pointed,
    pub left: f32,
}

/// What a place on the map is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place { Home, Settlement, Tower, Farm, Fuel, Camp, Odd, Fair, Race, Range, Mast, Vault, Speaker, Halt }

/// What somebody writes on the map for the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Note { Loot, Danger, Shelter, Car }
impl Note {
    pub const ALL: [Note; 4] = [Note::Loot, Note::Danger, Note::Shelter, Note::Car];
    pub fn words(self) -> &'static str {
        ["LOOT HERE", "DANGER", "GOOD SHELTER", "A CAR"][self as usize]
    }
}
/// One of those, and where.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Noted {
    pub who: Who,
    pub at: Vec3,
    pub what: Note,
}
/// Metres within which there is one note, not two.
pub const NOTE_NEAR: f32 = 26.0;
/// Notes a map has room for.
pub const MOST_NOTES: usize = 60;
/// Metres at which one is where one wanted to go.
const ARRIVED: f32 = 14.0;

/// A place somebody has found.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Known {
    pub at: IVec2,
    pub name: String,
    pub what: Place,
    /// Metres in the world, to the thing itself.
    pub spot: Vec3,
}

/// What something is, in a line.
pub fn words_for(l: &Loot) -> String {
    match l { Loot::Heap(h) => format!("{} {}", h.many, h.what.name()), Loot::Item(i) => i.name() }
}

/// Said when nothing more goes into a car.
const BOOT_FULL: &str = "THE BOOT IS FULL. A LARGER CAR HAS MORE ROOM.";

impl Game {
    pub fn name_of(&self, who: Who) -> String {
        if who == self.me { self.hero.life.name.clone() } else { self.mates.iter().find(|m| m.id == who).map_or_else(|| "SOMEBODY".into(), |m| m.name.clone()) }
    }

    /// What it is that is pointed at there.
    pub fn points_at(&self, at: Vec3) -> Pointed {
        if let Some(f) = self.foes.iter().filter(|f| f.alive() && f.wild() && f.middle().distance(at) < f.kind.facts().wide + f.kind.facts().tall * 0.6).min_by(|a, b| a.middle().distance(at).total_cmp(&b.middle().distance(at))) { return Pointed::Foe(f.kind) }
        // What lies about is small: near enough to the line is enough.
        let (eye, dir) = (self.hero.eye(), self.hero.dir());
        let near = |p: Vec3, r: f32| { let t = (p - eye).dot(dir); t > 0.0 && t < eye.distance(at) + 1.0 && (eye + dir * t).distance(p) < r + t * 0.03 };
        if let Some(d) = self.drops.iter().find(|d| near(d.at, 0.4)) { return match d.what { Loot::Item(i) => Pointed::Item(i), Loot::Heap(h) => Pointed::Heap(h) } }
        if let Some(c) = self.cars.iter().find(|c| (c.at + Vec3::Y * c.half().y).distance(at) < c.half().length()) { return Pointed::Car(c.kind) }
        let c = chunk_of(at);
        if let Some(k) = self.places.made.get(&c) {
            if k.people.iter().any(|p| (p.at + Vec3::Y).distance(at) < 1.1) { return Pointed::Person }
            if k.holds.iter().enumerate().any(|(n, h)| h.at.distance(at) < 0.8 && self.can_open(c, n as u16)) { return Pointed::Chest }
            if k.gates.iter().any(|g| g.door && (at - g.mid).abs().cmple(g.half + 0.3).all()) { return Pointed::Door }
        }
        Pointed::Here
    }

    // ---- The map ----

    /// Notes down what is seen on the way: everybody has the same map.
    pub(super) fn explore(&mut self) {
        if !self.steps.is_multiple_of(30) { return }
        if let Some(m) = self.marks.iter().find(|m| m.0 == self.me) && xz(m.1).distance(xz(self.hero.at)) < ARRIVED {
            self.ask(Ask::Mark { at: None });
            self.news.push(News::Arrived);
            self.toast("YOU ARE THERE");
            self.cue(Cue::Good);
        }
        let c = chunk_of(self.hero.at);
        let new: Vec<IVec2> = (-2..=2).flat_map(|x| (-2..=2).map(move |z| c + IVec2::new(x, z))).filter(|c| !self.seen.contains(c)).collect();
        let found = if self.known.iter().any(|k| k.at == c) { None } else { self.worth_a_name(c) };
        if new.is_empty() && found.is_none() { return }
        self.seen.extend(new.iter().copied());
        if let Some(k) = found.clone() {
            let far = middle_of(c).length();
            self.known.push(k.clone());
            self.grow(12.0 + far * 0.03);
            self.cue(Cue::Quest);
            self.news.push(News::Found(k));
        }
        self.ask(Ask::Seen { chunks: new, found });
    }

    fn worth_a_name(&self, c: IVec2) -> Option<Known> {
        let k = self.places.made.get(&c)?;
        let near = |p: Vec3, r: f32| xz(self.hero.at).distance(xz(p)) < r;
        if let Some(name) = &k.name { return Some(Known { at: c, name: name.clone(), what: if c == super::fairground::AT { Place::Fair } else if k.land == Land::Kindling { Place::Home } else { Place::Settlement }, spot: k.people.first().map_or(self.hero.at, |p| p.at) }) }
        if let Some(h) = k.homes.iter().find(|h| h.tower && near((h.min + h.max) / 2.0, 30.0)) { return Some(Known { at: c, name: h.name.clone(), what: Place::Tower, spot: k.throne.unwrap_or(h.max) }) }
        if let Some((name, what, spot)) = self.worth_a_visit(c).filter(|w| near(w.2, 34.0)) { return Some(Known { at: c, name, what, spot }) }
        if let Some(f) = k.finds.iter().find(|f| f.what.large() && near(f.at, 34.0)) { return Some(Known { at: c, name: f.what.facts().name.into(), what: Place::Odd, spot: f.at }) }
        if k.land.urban() { return None }
        let h = k.homes.first()?;
        use super::build::Sort as S;
        near((h.min + h.max) / 2.0, 34.0).then(|| Known { at: c, name: h.name.clone(), what: match h.sort { S::House | S::Barn => Place::Farm, S::Garage => Place::Fuel, S::Cabin => Place::Camp, _ => Place::Odd }, spot: (h.min + h.max) / 2.0 })
    }

    /// Sets the one mark somebody has on the map, or takes it away when it is there already.
    pub fn set_mark(&mut self, at: Vec3) {
        let same = self.marks.iter().any(|m| m.0 == self.me && xz(m.1).distance(xz(at)) < 30.0);
        self.cue(Cue::Ping);
        self.ask(Ask::Mark { at: (!same).then_some(at) });
    }

    /// Writes a note at a place: pressed again it is the next kind, and after the last there is none.
    pub fn next_note(&mut self, at: Vec3) {
        let was = self.notes.iter().find(|n| xz(n.at).distance(xz(at)) <= NOTE_NEAR).copied();
        let what = match was { None => Some(Note::ALL[0]), Some(n) => Note::ALL.get(n.what as usize + 1).copied() };
        self.cue(Cue::Ping);
        self.ask(Ask::Note { at: was.map_or(at, |n| n.at), what });
    }

    // ---- Finding each other ----

    /// Why somebody cannot leave from here just now, if they cannot.
    pub fn held_here(&self) -> Option<&'static str> {
        let h = &self.hero;
        if h.down.is_some() { return Some("NOT WHILE YOU ARE DOWN") }
        if h.seat.is_some() { return Some("GET OUT FIRST") }
        self.foes.iter().any(|f| f.alive() && f.wild() && f.hunts() && f.at.distance(h.at) < WATCHED).then_some("SOMETHING IS WATCHING YOU")
    }
    /// Goes to where another of them is.
    pub fn go_to(&mut self, who: Who) {
        if let Some(w) = self.held_here() { self.toast(w); self.cue(Cue::Deny); return }
        let Some(m) = self.mates.iter().find(|m| m.id == who).cloned() else { return };
        let (at, car, name) = (m.at, m.pose.seat, m.name.clone());
        // Straight into the car, if there is room in it. One that is far off is not known here: then
        // whoever keeps the world says whether there is.
        let full = |id: u32| self.cars.iter().any(|c| c.id == id && c.seats[..c.kind.facts().seats.len()].iter().all(Option::is_some));
        if let Some((id, _)) = car && !full(id) {
            self.move_to(at);
            self.ask(Ask::Sit { car: id, seat: super::car::ANY_SEAT });
            return;
        }
        // Into the train they are in, as it goes.
        if let Some((south, _)) = m.pose.rail { let pace = self.train_pace(at, south); self.move_to(at); self.hero.at = at; self.hero.borne = glam::Vec2::Y * pace } else { self.comes_beside(at) }
        self.toast(format!("WITH {name}"));
        self.cue(Cue::Whoosh);
    }

    /// What the train wants for going to a place, if one can go there from here: only from where people
    /// are to where people are.
    pub fn fare(&self, k: &Known) -> Option<u16> {
        let here = chunk_of(self.hero.at);
        let from = self.places.made.get(&here)?;
        let stops = |w: Place| matches!(w, Place::Home | Place::Settlement | Place::Halt);
        if from.name.is_none() && !super::train::halt(&self.places.world, here) || !stops(k.what) || k.at == here { return None }
        Some(((middle_of(k.at).distance(xz(self.hero.at)) / 100.0 * FARE).ceil() as u16).clamp(2, 60))
    }
    pub fn take_train(&mut self, to: IVec2) {
        if let Some(w) = self.held_here() { self.toast(w); self.cue(Cue::Deny); return }
        let Some(k) = self.known.iter().find(|k| k.at == to).cloned() else { return };
        let Some(cost) = self.fare(&k) else { self.toast("THE TRAIN STOPS ONLY WHERE PEOPLE LIVE"); self.cue(Cue::Deny); return };
        if !self.hero.life.bag.pay(&[heap(Stuff::Token, cost)]) { self.toast(format!("THE FARE IS {cost} TOKENS")); self.cue(Cue::Deny); return }
        let chunk = self.places.chunk(to);
        let mid = middle_of(to);
        let at = chunk.people.first().map_or(Vec3::new(mid.x, chunk.height(mid.x, mid.y), mid.y), |p| p.at + Vec3::new(1.4, 0.1, 1.4));
        let at = if super::train::halt(&self.places.world, to) { super::train::platform(to, true) } else { at };
        self.move_to(at);
        self.toast(format!("THE 9:40 STOPS AT {}", k.name));
        self.cue(Cue::Horn);
    }

    /// The night tram: with a ticket it goes from anywhere, and whatever is after one, to a place one knows or to a
    /// friend. Nobody has seen it come.
    pub fn takes_tram(&mut self, to: Vec3, friend: Option<Who>) {
        let no = if self.hero.down.is_some() { Some("NOT WHILE YOU ARE DOWN") } else if self.hero.seat.is_some() { Some("GET OUT FIRST") } else if self.pastime.as_ref().is_some_and(|p| p.round.holder == Some(self.me)) { Some("NOT WITH THAT PARCEL") } else { None };
        if let Some(w) = no { self.toast(w); self.cue(Cue::Deny); return }
        let to = friend.map_or(to, |f| self.of(f));
        if !self.hero.life.bag.pay(&[heap(Stuff::Ticket, 1)]) { self.toast("YOU HAVE NO TICKET"); self.cue(Cue::Deny); return }
        self.ask(Ask::Tram { at: self.hero.at, to });
        self.steps_off(to);
    }
    /// Somebody called it: all who stand close get in as well.
    pub(super) fn tram_leaves(&mut self, who: Who, at: Vec3, to: Vec3) {
        self.tell(Tell::Cue { cue: Cue::TrainHorn, at });
        self.tell(Tell::Rises { at, good: true });
        let along: Vec<Who> = std::iter::once((self.me, self.hero.at, self.hero.down.is_some() || self.hero.seat.is_some())).chain(self.mates.iter().map(|m| (m.id, m.at, m.down || m.pose.seat.is_some()))).filter(|m| m.0 != who && !m.2 && m.1.distance(at) < TRAM_TAKES).map(|m| m.0).collect();
        for w in along { self.tell_one(w, Tell::Aboard { to }) }
    }
    /// It lets one out beside a place: out of doors, if there is room there.
    pub(super) fn steps_off(&mut self, to: Vec3) {
        self.need_land(to);
        let friend = self.mates.iter().any(|m| m.at.distance(to) < 2.0);
        let free = (0..120).find_map(|n| { let (a, r) = (n as f32 * 2.4, 1.2 + n as f32 * 0.2); self.bare_ground(to + Vec3::new(a.cos() * r, 0.0, a.sin() * r)) });
        match free.filter(|_| !friend) { Some(at) => self.move_to(at + Vec3::Y * 0.05), None => self.comes_beside(to) }
        self.toast("THE NIGHT TRAM. MIND THE GAP.");
        self.news.push(News::Tram);
        self.cue(Cue::TrainHorn);
    }

    // ---- Handing over ----

    fn nearest_mate(&self) -> Option<Who> {
        self.mates.iter().min_by(|a, b| a.at.distance(self.hero.at).total_cmp(&b.at.distance(self.hero.at))).map(|m| m.id)
    }
    /// Gives a thing out of the bag to somebody; to whoever is nearest, if nobody in particular.
    pub fn give_item(&mut self, n: usize, to: Option<Who>) {
        let Some(to) = to.or_else(|| self.nearest_mate()) else { self.toast("THERE IS NOBODY TO GIVE IT TO"); self.cue(Cue::Deny); return };
        let Some(i) = self.take_out(n) else { return };
        let name = self.name_of(to);
        self.toast(format!("{name} HAS IT NOW"));
        self.cue(Cue::Swap);
        self.ask(Ask::Hand { to, what: Loot::Item(i) });
    }
    pub fn give_heap(&mut self, what: Stuff, many: u16, to: Option<Who>) {
        let Some(to) = to.or_else(|| self.nearest_mate()) else { self.toast("THERE IS NOBODY TO GIVE IT TO"); self.cue(Cue::Deny); return };
        let many = many.min(self.hero.life.bag.has(what));
        if many == 0 { self.cue(Cue::Deny); return }
        self.hero.life.bag.pay(&[heap(what, many)]);
        let name = self.name_of(to);
        self.toast(format!("{many} {} FOR {name}", what.name()));
        self.cue(Cue::Swap);
        self.ask(Ask::Hand { to, what: Loot::Heap(heap(what, many)) });
    }
    /// Half of every kind of round, to one of them: what is asked for most.
    pub fn share_rounds(&mut self, to: Who) {
        // What fits their gun first of all; of the rest a little.
        let wants = self.mates.iter().find(|m| m.id == to).and_then(|m| m.pose.gun).map(|g| g.build().ammo);
        let mut any = false;
        for s in Stuff::ALL.into_iter().filter(|s| s.facts().sort == Sort::Ammo) {
            let have = self.hero.life.bag.has(s);
            let many = if wants == Some(s) { have / 2 } else if wants.is_none() { have / 3 } else { 0 };
            if many > 0 { any = true; self.give_heap(s, many, Some(to)) }
        }
        if !any { self.toast("YOU HAVE NONE THAT FIT"); self.cue(Cue::Deny) }
    }

    // ---- What lies in the chests beside one ----

    /// Every chest that is near enough to be used without opening it.
    pub fn keeps_beside(&self) -> Vec<Keep> {
        let at = self.hero.at;
        let mut all = Vec::new();
        let near = |p: Vec3| p.distance(at) < BESIDE;
        for (c, k) in &self.places.made {
            if (c.as_vec2() * 64.0 + 32.0).distance(xz(at)) > 62.0 { continue }
            if k.stations.iter().any(|(s, p)| *s == super::chunk::Station::Stash && near(*p)) && !all.contains(&Keep::Stash) { all.push(Keep::Stash) }
            all.extend(self.places.changed.get(c).iter().flat_map(|k| &k.placed).filter(|p: &&Placed| p.what == Works::Chest && near(p.at)).map(|p| Keep::Chest(*c, p.id)));
        }
        all.extend(self.cars.iter().filter(|c| c.used && near(c.at)).map(|c| Keep::Boot(c.id)));
        all
    }
    /// How much of something is to hand: carried, or in a chest beside.
    pub fn to_hand(&self, what: Stuff) -> u16 {
        self.keeps_beside().iter().fold(self.hero.life.bag.has(what), |n, k| n.saturating_add(self.kept(*k).0[what as usize]))
    }
    pub fn affords(&self, cost: &[Heap]) -> bool {
        self.hero.life.bag.afford(cost) || cost.iter().all(|h| self.to_hand(h.what) >= h.many)
    }
    /// Pays out of the bag, and out of the chests beside for what is not in it.
    pub fn pay(&mut self, cost: &[Heap]) -> bool {
        if self.hero.life.bag.pay(cost) { return true }
        if !self.affords(cost) { return false }
        let keeps = self.keeps_beside();
        for h in cost {
            let mut left = h.many;
            let own = self.hero.life.bag.has(h.what).min(left);
            self.hero.life.bag.pay(&[heap(h.what, own)]);
            left -= own;
            for k in &keeps {
                if left == 0 { break }
                let take = self.kept(*k).0[h.what as usize].min(left);
                if take > 0 { left -= take; self.ask(Ask::Spend { chest: *k, heaps: vec![heap(h.what, take)] }) }
            }
        }
        true
    }
    pub(super) fn spend_from(&mut self, k: Keep, all: &[Heap]) {
        let all = all.to_vec();
        self.with_keep(k, |heaps, _| for h in all { heaps[h.what as usize] = heaps[h.what as usize].saturating_sub(h.many) });
    }

    /// Puts away everything that things are made of, and leaves what one lives on.
    pub fn put_away(&mut self, k: Keep) {
        let mut any = false;
        for s in Stuff::ALL {
            let have = self.hero.life.bag.has(s);
            if have == 0 || !matches!(s.facts().sort, Sort::Material | Sort::Raw) { continue }
            self.hero.life.bag.pay(&[heap(s, have)]);
            self.ask(Ask::Store { chest: k, heap: Some(heap(s, have)), item: None });
            any = true;
        }
        self.cue(if any { Cue::Craft } else { Cue::Deny });
        self.toast(if any { "PUT AWAY. BENCHES NEAR IT CAN USE IT." } else { "NOTHING TO PUT AWAY" });
    }
    /// Puts one thing into a chest.
    pub fn store_item(&mut self, k: Keep, n: usize) {
        if self.hero.life.bag.items.get(n).is_some_and(|i| i.kilograms() > self.boot_room(k)) { self.toast(BOOT_FULL); self.cue(Cue::Deny); return }
        let Some(i) = self.take_out(n) else { return };
        self.ask(Ask::Store { chest: k, heap: None, item: Some(i) });
        self.cue(Cue::Swap);
    }
    pub fn store_heap(&mut self, k: Keep, what: Stuff, many: u16) {
        let have = many.min(self.hero.life.bag.has(what));
        let many = have.min(super::loot::fits_in(self.boot_room(k), what));
        if have > 0 && many == 0 { self.toast(BOOT_FULL); self.cue(Cue::Deny); return }
        if many == 0 { self.cue(Cue::Deny); return }
        if what.facts().sort == Sort::Sun { self.toast("NO CHEST HOLDS THAT. IT BELONGS IN THE GREAT FIRE."); self.cue(Cue::Deny); return }
        self.hero.life.bag.pay(&[heap(what, many)]);
        self.ask(Ask::Store { chest: k, heap: Some(heap(what, many)), item: None });
        self.cue(Cue::Swap);
    }

    // ---- What may go ----

    /// Which of the things in the bag are marked as junk, last first.
    fn junk(&self) -> Vec<usize> {
        let b = &self.hero.life.bag;
        (0..b.items.len()).rev().filter(|n| b.is_junk(&b.items[*n])).collect()
    }
    pub fn sell_junk(&mut self) {
        let all = self.junk();
        if all.is_empty() { self.toast("NOTHING IS MARKED AS JUNK"); self.cue(Cue::Deny); return }
        let (mut many, mut worth) = (0, 0);
        for n in all {
            let pays = u32::from(self.item_pays(&self.hero.life.bag.items[n]));
            // It has said why, and the next one would not go either.
            if !self.sell(n) { break }
            (many, worth) = (many + 1, worth + pays);
        }
        if many > 0 { self.toast(format!("{many} SOLD FOR {worth} TOKENS")) }
        self.tidy();
    }
    pub fn scrap_junk(&mut self) {
        let all = self.junk();
        if all.is_empty() { self.toast("NOTHING IS MARKED AS JUNK"); self.cue(Cue::Deny); return }
        let many = all.len();
        for n in all { self.scrap(n) }
        self.toast(format!("{many} TAKEN APART"));
        self.tidy();
    }
    /// Marks everything plain and lower than what is worn.
    pub fn mark_junk(&mut self) {
        let level = self.hero.life.level;
        let b = &mut self.hero.life.bag;
        let tags: Vec<u64> = b.items.iter().filter(|i| !matches!(i, super::bag::Item::Fit { .. }) && i.rare() == Rare::Plain && i.level() + 1 < level.max(2) && !b.kept.contains(&i.tag()) && !b.junk.contains(&i.tag())).map(Item::tag).collect();
        let many = tags.len();
        b.junk.extend(tags);
        self.toast(if many == 0 { "NOTHING ELSE IS PLAIN AND OLD ENOUGH".into() } else { format!("{many} MARKED AS JUNK") });
        self.cue(if many == 0 { Cue::Deny } else { Cue::Click });
    }
    /// Forgets the marks of what is no longer there.
    pub fn tidy(&mut self) {
        let b = &mut self.hero.life.bag;
        let here: Vec<u64> = b.items.iter().map(Item::tag).collect();
        b.junk.retain(|t| here.contains(t));
        if b.kept.len() > 200 { b.kept.retain(|t| here.contains(t)) }
    }

    /// The chart everybody new to a world is given.
    pub fn chart(&self) -> Tell {
        Tell::Seen { chunks: self.seen.iter().copied().collect(), found: self.known.clone() }
    }
    /// Whoever sells things lives near enough.
    pub fn trader_near(&self) -> bool {
        self.places.at(self.hero.at).is_some_and(|k| k.people.iter().any(|p| p.job == Job::Trader && p.at.distance(self.hero.at) < 7.0))
    }
}

/// A bag with all of its heaps, for whoever counts them.
pub fn empty_heaps() -> Vec<u16> {
    vec![0; KINDS]
}
