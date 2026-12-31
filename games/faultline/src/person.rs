//! A bot that has to play as a person does: every order it thinks of is carried out with the view, the
//! pointer, the two buttons, the keys and the card, by the same code that serves a player. What cannot be
//! done that way, or comes out as something else, is a bug that no battle between common bots would show.

use super::*;
use crate::{data::People, maps, mind::{Level, Mind}, world::Seat};
use std::collections::BTreeMap;

/// More than so many are called as a group, as people do.
const CLICKED_ONE_BY_ONE: usize = 5;
/// How far from where it was meant an order may end up, in tiles.
const NEAR_ENOUGH: f32 = 1.6;
/// What somebody who can work the vents has by then, and more.
const ENOUGH_FLUX: u32 = 800;
/// So often in a game somebody may stand behind others and not be found by the pointer.
const HIDDEN_AT_TIMES: u32 = 3;
/// How many games: each people a few times, on other maps, with other plans and against others.
const GAMES: usize = 15;
/// Minutes that are played.
const MINUTES: u32 = 7;

const HIDDEN: &str = "CANNOT BE CLICKED";

struct Person {
    d: Desk,
    r: Round,
    shell: Shell,
    stage: Stage,
    hud: Hud,
    easel: Easel,
    menu: Menu,
    keys: ButtonInput<KeyCode>,
    mind: Mind,
    /// How often what was done, and what went wrong with examples.
    done: BTreeMap<String, u32>,
    wrong: BTreeMap<String, (u32, String)>,
}

impl Person {
    fn new(w: Battle, seed: u64, people: People) -> Self {
        let mut hud = Hud::default();
        hud.area = Vec2::new(1280.0, 720.0);
        hud.on_page();
        let stage = crate::stage::plain(&w.land, &w.lay);
        let mut r = Round::default();
        (r.me, r.part, r.world) = (Some(0), 1.0, Some(Box::new(w)));
        let mut easel = Easel::default();
        (easel.fov, easel.aspect) = (0.7, 16.0 / 9.0);
        let mind = Mind::new(Level::Brutal, (seed as usize % crate::plans::of(people).count()) as u8, seed);
        Self { d: Desk { me: Some(0), ..default() }, r, shell: Shell::default(), stage, hud, easel, menu: Menu::default(), keys: default(), mind, done: default(), wrong: default() }
    }
    fn w(&self) -> &Battle {
        self.r.world.as_deref().unwrap()
    }
    fn amiss(&mut self, what: String, more: String) {
        self.wrong.entry(what).or_insert((0, more)).0 += 1;
    }
    /// One picture: what the program does in each.
    fn frame(&mut self, play: &Play) {
        self.d.clock += 0.2;
        self.easel.eye = eye(&self.d);
        let w = self.r.world.take().unwrap();
        self.d.chosen.retain(|id| w.get(*id).is_some_and(|b| b.alive()));
        feel(&mut self.d, &w, Some(w.team(0)), &self.stage, &self.hud, &self.easel, 1.0);
        self.d.card = card(&w, &self.d, Some(0));
        self.r.world = Some(w);
        hands(&mut self.d, &mut self.r, &mut self.shell, &self.stage, &self.hud, &self.easel, play, &self.menu, &self.keys, 0.2);
    }
    fn rest(&mut self) {
        self.frame(&Play::default());
    }
    /// A button or key down, and up again in the next picture.
    fn tap(&mut self, b: Do, shift: bool) {
        for down in [true, false] {
            let mut p = Play::default();
            if shift {
                p.hold(QUEUE);
            }
            if down { p.press(b) } else { p.lift(b) }
            self.frame(&p);
        }
    }
    /// Looks there and puts the pointer on it.
    fn point(&mut self, at: Vec3, off: Vec2) {
        self.d.look_at(Vec2::new(at.x, at.z));
        self.easel.eye = eye(&self.d);
        let p = self.hud.find(&self.easel.eye, self.easel.fov, at).expect("in the middle of the picture");
        self.d.pointer = p + off / self.hud.area;
        self.rest();
    }
    /// The pointer on this one, trying a little beside it if somebody else is in front.
    fn find(&mut self, id: u32) -> bool {
        let Some(b) = self.w().get(id) else { return false };
        let at = body_at(&self.stage, b, 1.0);
        for off in [(0.0, 0.0), (0.0, 9.0), (-9.0, 0.0), (9.0, 0.0), (0.0, -9.0), (0.0, 18.0), (-18.0, 8.0), (18.0, 8.0)] {
            self.point(at, Vec2::new(off.0, off.1));
            if self.d.over == Some(id) {
                return true;
            }
        }
        false
    }
    /// Those and nobody else are chosen; true if that worked out.
    fn choose(&mut self, ids: &[u32]) -> bool {
        let mut ids: Vec<u32> = ids.iter().copied().filter(|i| self.w().get(*i).is_some_and(|b| b.alive())).collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() {
            return false;
        }
        let same = |d: &Desk| { let mut c = d.chosen.clone(); c.sort_unstable(); c == ids };
        if same(&self.d) {
            return true;
        }
        if ids.len() <= CLICKED_ONE_BY_ONE {
            for (n, id) in ids.iter().enumerate() {
                if self.find(*id) {
                    self.d.clock += 1.0;
                    self.tap(CHOOSE, n > 0);
                }
            }
            if same(&self.d) {
                return true;
            }
            let kind = self.w().get(ids[0]).unwrap().kind;
            if ids.len() == 1 {
                self.amiss(format!("{} {HIDDEN}", kind.def().name), String::new());
            }
        }
        // (A crowd is called by its number.)
        self.d.herds[0] = ids.clone();
        self.d.clock += 1.0;
        self.tap(group(0), false);
        same(&self.d)
    }
    /// Presses the key of the place on the card that does this; goes through the kinds for it.
    fn order(&mut self, what: &str, is: impl Fn(&Press) -> bool, shift: bool) -> bool {
        let kinds = self.d.kinds(self.w()).len().max(1);
        for _ in 0..kinds {
            self.rest();
            if let Some(i) = self.d.card.iter().position(|s| s.as_ref().is_some_and(|s| is(&s.press))) {
                let s = self.d.card[i].clone().unwrap();
                if let Some(why) = s.locked {
                    self.amiss(format!("{what} IS LOCKED: {why}"), String::new());
                    return false;
                }
                self.tap(slot(i as u8), shift);
                return true;
            }
            self.tap(NEXT, false);
        }
        let who = self.d.kinds(self.w()).first().map(|k| (k.0.def().name, k.1[0].stance));
        self.amiss(format!("NO PLACE ON THE CARD FOR {what}"), format!("{who:?}"));
        false
    }
    fn ground(&mut self, p: Vec2) {
        let at = self.stage.at(p);
        self.point(at, Vec2::ZERO);
    }
    /// Does with hands what was thought of, and tells what came of it.
    fn carry_out(&mut self, c: &Cmd) -> Vec<Cmd> {
        self.r.cmds.clear();
        (self.d.aim, self.d.building) = (None, false);
        let what = format!("{c:?}").split([' ', '{', '(']).next().unwrap_or_default().to_string();
        let who = match c {
            Cmd::Order { units, .. } | Cmd::Build { units, .. } | Cmd::Cast { units, .. } => units.clone(),
            Cmd::Make { from, .. } | Cmd::Learn { from, .. } | Cmd::Rally { from, .. } => from.clone(),
            Cmd::Cancel { id, .. } => vec![*id],
            Cmd::Project { .. } => self.w().mine(0).filter(|b| b.kind == Kind::Gate && b.done()).map(|b| b.id).take(1).collect(),
            _ => return vec![c.clone()],
        };
        if !self.choose(&who) {
            return Vec::new();
        }
        let mut foe = None;
        let ok = match c {
            Cmd::Order { want: Want::Move(p), queue, .. } => {
                self.ground(*p);
                // (Somebody stands there: then with the key, which goes to the place in any case.)
                if self.d.over.is_some() {
                    self.order("MOVE", |x| *x == Press::Aim(Aiming::Walk), false) && { self.tap(CHOOSE, *queue); true }
                } else {
                    self.tap(ACT, *queue);
                    true
                }
            }
            Cmd::Order { want: Want::Fight(p), queue, .. } => self.order("ATTACK", |x| *x == Press::Aim(Aiming::Fight), false) && {
                self.ground(*p);
                // (Clicked on somebody of theirs it is them who are meant, and that is right.)
                foe = target(self.w(), Some(0), self.d.over);
                self.tap(CHOOSE, *queue);
                true
            },
            Cmd::Order { want: Want::Patrol(p), queue, .. } => self.order("PATROL", |x| *x == Press::Aim(Aiming::Patrol), false) && {
                self.ground(*p);
                self.tap(CHOOSE, *queue);
                true
            },
            Cmd::Order { want: Want::Smart(id), queue, .. } => self.find(*id) && { self.tap(ACT, *queue); true },
            Cmd::Order { want: Want::Strike(id), queue, .. } => self.order("ATTACK", |x| *x == Press::Aim(Aiming::Fight), false) && self.find(*id) && { self.tap(CHOOSE, *queue); true },
            Cmd::Order { want, .. } => self.order("HOLD OR STOP", |x| *x == Press::Tell(want.clone()), false),
            Cmd::Build { kind, at, queue, .. } => {
                let (kind, spot) = (*kind, heart(*at, kind.def().size));
                self.order("THE LIST OF BUILDINGS", |x| *x == Press::Pages(true), false) && self.order(kind.def().name, |x| *x == Press::Aim(Aiming::Build(kind)), false) && {
                    self.ground(spot);
                    self.tap(CHOOSE, *queue);
                    true
                }
            }
            Cmd::Make { kind, .. } => self.order(kind.def().name, |x| *x == Press::Make(*kind), false),
            Cmd::Learn { study, .. } => self.order(study.def().name, |x| *x == Press::Learn(*study), false),
            Cmd::Project { kind, at } => self.order(kind.def().name, |x| *x == Press::Make(*kind), false) && { self.ground(*at); self.tap(CHOOSE, false); true },
            Cmd::Rally { at, .. } => { self.ground(*at); self.tap(ACT, false); true }
            Cmd::Cast { skill, at, who, queue, .. } => {
                let (skill, def) = (*skill, skill.def());
                self.order(def.name, |x| *x == Press::Cast(skill) || *x == Press::Aim(Aiming::Cast(skill)), *queue && def.aim == Aim::None) && (def.aim == Aim::None || {
                    let there = if *who != 0 { self.find(*who) } else { self.ground(*at); true };
                    if there {
                        self.tap(CHOOSE, *queue);
                    }
                    there
                })
            }
            Cmd::Cancel { .. } => { self.tap(CANCEL, false); true }
            _ => true,
        };
        let came = std::mem::take(&mut self.r.cmds);
        *self.done.entry(what.clone()).or_default() += 1;
        if ok && !came.iter().any(|x| alike(c, x) || matches!(x, Cmd::Order { want: Want::Strike(id), .. } if Some(*id) == foe)) {
            let short = |c: &Cmd| format!("{c:?}").chars().take(150).collect::<String>();
            let name = if let Cmd::Order { want, .. } = c { format!("{want:?}").split('(').next().unwrap_or_default().to_string() } else { what };
            self.amiss(format!("{name} CAME OUT AS SOMETHING ELSE"), format!("{} -> {:?}", short(c), came.iter().map(short).collect::<Vec<_>>()));
        }
        came
    }
}

/// Whether what was said is what was meant.
fn alike(meant: &Cmd, said: &Cmd) -> bool {
    let near = |a: &Vec2, b: &Vec2| a.distance(*b) < NEAR_ENOUGH;
    match (meant, said) {
        (Cmd::Order { want: a, queue: q, .. }, Cmd::Order { want: b, queue: p, .. }) => q == p && match (a, b) {
            (Want::Move(a), Want::Move(b)) | (Want::Fight(a), Want::Fight(b)) | (Want::Patrol(a), Want::Patrol(b)) => near(a, b),
            _ => a == b,
        },
        (Cmd::Build { kind: a, at: p, .. }, Cmd::Build { kind: b, at: q, .. }) => a == b && near(&heart(*p, a.def().size), &heart(*q, a.def().size)),
        (Cmd::Make { kind: a, .. }, Cmd::Make { kind: b, .. }) => a == b,
        (Cmd::Learn { study: a, .. }, Cmd::Learn { study: b, .. }) => a == b,
        (Cmd::Project { kind: a, at: p }, Cmd::Project { kind: b, at: q }) => a == b && near(p, q),
        (Cmd::Rally { at: p, .. }, Cmd::Rally { at: q, .. }) => near(p, q),
        (Cmd::Cast { skill: a, who: v, .. }, Cmd::Cast { skill: b, who: w, .. }) => a == b && (*v == 0 || v == w),
        (Cmd::Cancel { id: a, .. }, Cmd::Cancel { id: b, .. }) => a == b,
        _ => false,
    }
}

/// A whole game against a common bot; tells what went wrong and how the person did.
fn play(people: People, foe: People, seed: u64) -> (Person, String) {
    let fields: Vec<_> = maps::all().iter().filter(|m| m.land.starts.len() == 2 && m.mode == crate::rules::Mode::Battle).collect();
    let land = fields[seed as usize % fields.len()].land.clone();
    let seat = |people, n: u8, bot| Some(Seat { people, team: n, start: n, bot });
    let w = Battle::new(land, &[seat(people, 0, None), seat(foe, 1, Some((Level::Easy, 0)))], seed, crate::rules::Mode::Battle);
    let mut p = Person::new(w, seed, people);
    // Who was told to go where, and from where: a while later they must have heard it.
    let mut told: Vec<(u32, u32, Vec2)> = Vec::new();
    while p.w().over.is_none() && p.w().tick < MINUTES * 60 * TICKS {
        let mut mind = std::mem::replace(&mut p.mind, Mind::new(Level::Easy, 0, 0));
        let thought = mind.think(p.w(), 0);
        p.mind = mind;
        let mut said = Vec::new();
        for c in &thought {
            let came = p.carry_out(c);
            for c in &came {
                if let Cmd::Order { units, want: Want::Move(to) | Want::Fight(to), queue: false } = c {
                    for b in units.iter().filter_map(|i| p.w().get(*i)).filter(|b| b.at.distance(*to) > 6.0 && b.stance == Stance::Up && b.kind.def().speed > 0.0) {
                        told.push((p.w().tick, b.id, b.at));
                    }
                }
            }
            said.extend(came.into_iter().map(|c| (0, c)));
        }
        let w = p.r.world.as_mut().unwrap();
        w.step(said);
        let now = w.tick;
        let mut deaf = Vec::new();
        told.retain(|(when, id, from)| {
            if now < when + TICKS / 4 {
                return true;
            }
            if let Some(b) = w.get(*id) && b.orders.is_empty() && b.at.distance(*from) < 0.3 && b.alive() {
                deaf.push(b.kind.def().name);
            }
            false
        });
        for name in deaf {
            p.amiss(format!("{name} DID NOT HEAR WHERE TO GO"), String::new());
        }
    }
    let t = &p.w().players[0].tale;
    let told = format!("{people:?}: ore {} flux {} units {} at {}s", t.mined, t.drawn, p.w().mine(0).filter(|b| b.kind.is_unit()).count(), p.w().tick / TICKS);
    (p, told)
}

#[test]
fn a_bot_that_has_to_use_mouse_and_keys_gets_as_far_as_one_that_does_not() {
    let games: Vec<_> = std::thread::scope(|s| {
        let all: Vec<_> = (0..GAMES).map(|n| (n, &People::ALL[n % 5])).map(|(n, people)| s.spawn(move || {
            let (p, told) = play(*people, People::ALL[(n + 1 + n / 5) % 5], n as u64 + 3);
            (*people, told, p.done, p.wrong, p.r.world.unwrap().players[0].tale.drawn)
        })).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let mut bad: Vec<String> = Vec::new();
    for (people, told, done, wrong, drawn) in games {
        println!("{told}\n  did {done:?}");
        for (what, (n, more)) in &wrong {
            if what.ends_with(HIDDEN) && *n <= HIDDEN_AT_TIMES {
                continue;
            }
            bad.push(format!("{people:?}, {n} times: {what}  {more}"));
        }
        // (A test in which nobody does anything would pass as well.)
        if drawn < ENOUGH_FLUX || ["Build", "Make", "Order", "Cast", "Learn"].iter().any(|k| !done.contains_key(*k)) {
            bad.push(format!("{people:?} did not get far: {told}"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Somebody of ours and what they are told, on the first map.
fn alone(people: People) -> Person {
    let land = maps::all()[0].land.clone();
    let seat = |people, n: u8| Some(Seat { people, team: n, start: n, bot: None });
    Person::new(Battle::new(land, &[seat(people, 0), seat(People::Bloom, 1)], 1, crate::rules::Mode::Battle), 1, people)
}

/// Pressing the button and moving a little before it comes up is still a click, not a line.
#[test]
fn a_hand_that_slips_still_gives_the_order() {
    let mut p = alone(People::Anvil);
    let start = p.w().players[0].start;
    let who: Vec<u32> = p.w().mine(0).filter(|b| b.kind.is_worker()).map(|b| b.id).take(3).collect();
    let rock = p.w().bodies.iter().filter(|b| b.kind == Kind::Ore).min_by(|a, b| a.at.distance(start).total_cmp(&b.at.distance(start))).unwrap().id;
    // On a thing even far, on open ground only a little.
    for (on, slip) in [(true, 60.0), (false, 18.0)] {
        for shift in [false, true] {
            // (From far up a little on the screen is a lot on the ground.)
            for far in [USUAL, FARTHEST] {
                p.d.far = far;
                assert!(p.choose(&who));
                if on { assert!(p.find(rock)) } else { p.ground(start + Vec2::new(9.0, 9.0)) }
                p.r.cmds.clear();
                let mut down = Play::default();
                let mut up = Play::default();
                down.press(ACT);
                up.lift(ACT);
                if shift {
                    down.hold(QUEUE);
                    up.hold(QUEUE);
                }
                p.frame(&down);
                p.d.pointer += Vec2::new(slip, 0.0) / p.hud.area;
                p.frame(&up);
                let last = p.r.cmds.last().cloned();
                assert!(matches!(&last, Some(Cmd::Order { want: Want::Smart(i), queue, .. }) if on && *i == rock && *queue == shift) || !on && matches!(&last, Some(Cmd::Order { want: Want::Move(_), queue, .. }) if *queue == shift), "on something: {on}, Shift: {shift}, from {far}: {last:?}");
            }
        }
    }
}

/// Shift and the right button, three times: for those who walk, and for what a building makes.
#[test]
fn ways_are_clicked_one_after_the_other() {
    for people in People::ALL.into_iter().take(5) {
        let mut p = alone(people);
        let start = p.w().players[0].start;
        let worker = p.w().mine(0).find(|b| b.kind.is_worker()).unwrap().id;
        let hq = p.w().mine(0).find(|b| b.kind.is_hq()).unwrap().id;
        for who in [worker, hq] {
            assert!(p.choose(&[who]));
            for (n, off) in [Vec2::new(8.0, 9.0), Vec2::new(12.0, 6.0), Vec2::new(13.0, 11.0)].into_iter().enumerate() {
                p.ground(start + off);
                assert!(p.d.over.is_none(), "somebody stands there");
                p.r.cmds.clear();
                p.tap(ACT, n > 0);
                let said = std::mem::take(&mut p.r.cmds);
                p.r.world.as_mut().unwrap().step(said.into_iter().map(|c| (0, c)).collect());
            }
            let b = p.w().get(who).unwrap();
            assert_eq!(if who == hq { b.rally.len() } else { b.orders.iter().filter(|o| matches!(o, Order::Move(..))).count() }, 3, "{people:?} {:?}: {:?} {:?}", b.kind, b.orders, b.rally);
        }
    }
}
