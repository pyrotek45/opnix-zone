//! A game as this machine keeps it. Every machine runs the whole battle itself; the host only says
//! what was ordered in which step, so that all of them see the same. Now and then they compare,
//! and whoever went astray, or came back, is sent the whole battle.

use crate::{
    data::TICKS,
    land::Land,
    rules::Mode,
    table::{Deal, Table},
    world::{Cmd, Event, World},
};
use oz_arcade::prelude::*;
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, sync::{Arc, Mutex}};

/// Steps between two comparisons.
const COMPARE: u32 = 40;
/// Steps the host's word may be behind before a guest hurries.
const EASY: usize = 2;

/// What players tell the host.
#[derive(Serialize, Deserialize)]
pub enum Up {
    Do(Vec<Cmd>),
    /// What the battle adds up to here after so many steps.
    Sum(u32, u64),
    /// Has nothing to play on.
    Lost,
    /// In the room before a game.
    Wish(crate::table::Wish),
}

/// What the host tells everyone.
#[derive(Serialize, Deserialize)]
pub enum Down {
    Deal(Box<Deal>),
    Turn(u32, Vec<(u8, Cmd)>),
    /// Everything: how it was dealt, and the battle as it stands.
    Whole(Box<Deal>, Vec<u8>),
}

/// A game kept to be seen again.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Tape {
    pub version: u16,
    pub deal: Option<Deal>,
    pub turns: Vec<(u32, Vec<(u8, Cmd)>)>,
    pub long: u32,
}

impl Tape {
    /// Goes up when old tapes would play out differently: with every change to rules or numbers.
    const VERSION: u16 = 8;

    fn file() -> Option<std::path::PathBuf> {
        Some(crate::folder()?.join("last.game"))
    }
    pub fn read() -> Option<Tape> {
        let t: Tape = bincode::deserialize(&std::fs::read(Self::file()?).ok()?).ok()?;
        (t.version == Self::VERSION && t.deal.is_some() && t.long > TICKS * 20).then_some(t)
    }
    /// Whether one is kept. (Asked every frame by a page: so not read again.)
    pub fn there() -> bool {
        Self::file().is_some_and(|f| f.exists())
    }
    fn keep(&self) {
        if let Some(f) = Self::file() {
            f.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(f, bincode::serialize(self).unwrap_or_default());
        }
    }
}

/// Orders one player can give between two steps.
const SAID_MOST: usize = 128;

#[derive(Resource, Default)]
pub struct Round {
    pub no: u32,
    pub deal: Option<Deal>,
    pub world: Option<Box<World>>,
    /// Which player of the battle this machine is; none: looking on.
    pub me: Option<u8>,
    /// Through whose eyes an onlooker looks; none: everything is seen.
    pub through: Option<u8>,
    /// Said since the last frame, by eyes and ears to be shown.
    pub events: Vec<Event>,
    /// Steps not taken yet.
    turns: VecDeque<(u32, Vec<(u8, Cmd)>)>,
    /// How far the picture is between the last two steps, 0..1.
    pub part: f32,
    /// Seconds' worth of steps the host has still to call.
    due: f32,
    pub cmds: Vec<Cmd>,
    waiting: Vec<(u8, Cmd)>,
    sums: VecDeque<(u32, u64)>,
    /// (Steps until it may be asked, or sent, again.)
    asked: f32,
    sent: f32,
    /// How often the whole battle had to be sent, or was taken in place of ours.
    pub wholes: u32,
    /// For trying things out: plays in my place, and its orders go the way of mine.
    pub hand: Option<Box<crate::mind::Mind>>,
    thought: u32,
    pub tape: Tape,
    /// Seen from a tape: how quick.
    pub watching: Option<f32>,
    away: Vec<u8>,
    /// Who has asked for the whole battle: how often, and for how long not again.
    pleas: std::collections::BTreeMap<u8, (i32, f32)>,
    /// Seconds since it was decided.
    pub over: f32,
    ended: bool,
    /// Nothing moves: paused alone.
    pub still: bool,
    /// Bots play for whoever looks at the title; on its way from its own thread, or here.
    pub demo: bool,
    coming: Option<Arc<Mutex<Option<World>>>>,
    /// Kept for the page afterwards.
    pub last: Option<Last>,
}

/// How the last game went.
#[derive(Clone)]
pub struct Last {
    /// Which round it was: another, another picture.
    pub no: u32,
    pub deal: Deal,
    pub won: Option<bool>,
    pub winner: u8,
    pub seconds: f32,
    pub tales: Vec<(String, Vec3, u8, crate::world::Tale)>,
    pub mode: Mode,
    pub wave: u16,
}

impl Round {
    pub fn on(&self) -> bool {
        self.world.is_some()
    }
    /// Whose sight the picture shows.
    pub fn eyes(&self) -> Option<u8> {
        self.me.or(self.through)
    }
    /// Whether this one looks on, at a game or a tape of one.
    pub fn looks_on(&self) -> bool {
        self.me.is_none() && !self.demo
    }
    pub fn say(&mut self, c: Cmd) {
        if self.watching.is_none() && self.me.is_some() {
            self.cmds.push(c);
        }
    }
    /// An order from the director of a film, who may speak for anyone.
    pub fn direct(&mut self, owner: u8, c: Cmd) {
        self.waiting.push((owner, c));
    }
    pub fn color(&self, owner: u8) -> Vec3 {
        let colors = crate::GAME.colors;
        match self.deal.as_ref().and_then(|d| d.places.get(owner as usize)) {
            Some(Some(p)) => colors[p.color as usize % colors.len()],
            _ => Vec3::new(0.85, 0.3, 0.12),
        }
    }
    pub fn name(&self, owner: u8) -> String {
        match self.deal.as_ref().and_then(|d| d.places.get(owner as usize)) {
            Some(Some(p)) => p.name.clone(),
            _ => "THE WILD".into(),
        }
    }
    /// Whether this one gets the whole battle now.
    fn may_ask(&mut self, person: u8) -> bool {
        let e = self.pleas.entry(person).or_insert((0, 0.0));
        if e.1 > 0.0 {
            return false;
        }
        *e = (e.0 + 1, 1.5 * 1.5f32.powi(e.0.min(12)));
        true
    }
    fn begin(&mut self, deal: Deal, me: u8) {
        self.me = deal.places.iter().position(|p| p.as_ref().is_some_and(|p| p.person == Some(me))).map(|i| i as u8);
        self.world = deal.world().map(Box::new);
        self.tape = Tape { version: Tape::VERSION, deal: Some(deal.clone()), ..default() };
        self.deal = Some(deal);
        self.turns.clear();
        self.sums.clear();
        self.part = 1.0;
    }
    fn take(&mut self, deal: Deal, whole: &[u8], me: u8) {
        let (Ok(mut w), Some(land)) = (bincode::deserialize::<World>(whole), Land::read(&deal.land)) else { return };
        if self.world.as_ref().is_some_and(|h| h.tick == w.tick && h.sum() == w.sum()) {
            return;
        }
        w.revive(Arc::new(land));
        self.begin(deal, me);
        let tick = w.tick;
        self.turns.retain(|t| t.0 > tick);
        self.world = Some(Box::new(w));
        // (What is known from the middle on cannot be played again from the start.)
        self.tape.deal = None;
        self.wholes += 1;
    }
    /// How far it is and whether two machines have the same, for the log of a script.
    pub fn told(&self) -> String {
        let Some(w) = &self.world else { return "NO BATTLE".into() };
        let sums: Vec<String> = self.sums.iter().map(|(t, s)| format!("{t}:{s:x}")).collect();
        format!("tick {} bodies {} wholes {} orders {} over {} sums {}", w.tick, w.bodies.len(), self.wholes, self.tape.turns.len(), w.over.is_some(), sums.join(" "))
    }
    fn step(&mut self, cmds: Vec<(u8, Cmd)>) {
        let Some(w) = &mut self.world else { return };
        if !cmds.is_empty() {
            self.tape.turns.push((w.tick, cmds.clone()));
        }
        w.step(cmds);
        self.tape.long = w.tick;
        self.events.append(&mut w.events);
        if w.tick.is_multiple_of(COMPARE) {
            self.sums.push_back((w.tick, w.sum()));
            if self.sums.len() > 30 {
                self.sums.pop_front();
            }
        }
    }
}

/// Makes the battle go on.
pub fn run(mut r: ResMut<Round>, mut room: ResMut<Room>, table: Res<Table>, editor: Res<crate::editor::Editor>, time: Res<Time>, mut shell: Option<ResMut<Shell>>, mut profile: ResMut<Profile>) {
    let r = &mut *r;
    r.events.clear();
    r.still = false;
    let dt = time.delta_secs().min(0.25);
    if r.demo {
        (r.demo, r.world, r.no) = (false, None, u32::MAX);
    }
    if r.no != room.round() {
        let (last, watch) = (r.last.take(), if room.hosting() && !room.online() { table.tape.clone() } else { None });
        *r = Round { no: room.round(), last, ..default() };
        if editor.open() {
            return;
        }
        if let Some(tape) = watch {
            if let Some(deal) = tape.deal.clone() {
                r.begin(deal, 250);
            }
            r.turns = tape.turns.iter().cloned().collect();
            r.tape = tape;
            r.watching = Some(1.0);
            r.me = None;
        } else if room.hosting() {
            let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_micros() as u64);
            let deal = table.deal(&room, crate::seed().unwrap_or(seed));
            room.tell(&Down::Deal(Box::new(deal)));
        }
    }
    if editor.open() {
        return;
    }
    if let Some(quick) = r.watching {
        watch(r, dt * quick);
    } else {
        if room.hosting() {
            host(r, &mut room, dt);
        }
        for n in room.news::<Down>() {
            match n {
                Down::Deal(d) => r.begin(*d, room.me),
                Down::Turn(n, cmds) => r.turns.push_back((n, cmds)),
                Down::Whole(d, w) => r.take(*d, &w, room.me),
            }
        }
        follow(r, &mut room, dt);
        if let (Some(hand), Some(w), Some(me)) = (&mut r.hand, &r.world, r.me)
            && w.tick != r.thought
        {
            r.thought = w.tick;
            r.cmds.extend(hand.think(w, me));
        }
        if !r.cmds.is_empty() {
            let cmds = std::mem::take(&mut r.cmds);
            room.say(&Up::Do(cmds));
        }
    }
    finish(r, &mut room, shell.as_deref_mut(), &mut profile, dt);
}

fn host(r: &mut Round, room: &mut Room, dt: f32) {
    r.sent -= dt;
    r.pleas.values_mut().for_each(|p| p.1 -= dt);
    let mut whole = false;
    for (from, up) in room.hear::<Up>() {
        let who = r.deal.as_ref().and_then(|d| d.places.iter().position(|p| p.as_ref().is_some_and(|p| p.person == Some(from))));
        match up {
            // (Nobody may say who is away but the host.)
            // (Nor flood the others: what is too much for one step is let go.)
            Up::Do(cmds) if who.is_some_and(|w| r.waiting.iter().filter(|c| c.0 == w as u8).count() < SAID_MOST) => r.waiting.extend(who.into_iter().flat_map(|w| cmds.iter().take(64).filter(|c| !matches!(c, Cmd::Away(..))).map(move |c| (w as u8, c.clone())).collect::<Vec<_>>())),
            Up::Do(_) => {}
            // Who keeps saying that things are not right gets the whole battle again, but each
            // time only after a longer while: everybody has to wait for it.
            Up::Sum(tick, sum) if r.sums.iter().any(|(t, s)| *t == tick && *s != sum) => whole |= r.may_ask(from),
            Up::Sum(..) => {}
            Up::Lost => whole |= r.may_ask(from),
            Up::Wish(..) => {}
        }
    }
    let Some(deal) = &r.deal else { return };
    // A bot stands in for whoever is gone.
    for (i, p) in deal.places.iter().enumerate() {
        let Some(id) = p.as_ref().and_then(|p| p.person) else { continue };
        let gone = !room.here().any(|h| h == id);
        let was = r.away.contains(&(i as u8));
        if gone != was {
            if gone { r.away.push(i as u8) } else { r.away.retain(|a| *a != i as u8) }
            r.waiting.push((i as u8, Cmd::Away(i as u8, gone)));
        }
    }
    let Some(w) = &r.world else { return };
    if whole && r.sent <= 0.0 && r.turns.is_empty() {
        r.sent = 1.5;
        r.wholes += 1;
        room.tell(&Down::Whole(Box::new(deal.clone()), bincode::serialize(&**w).unwrap_or_default()));
    }
    if room.time() < 0.0 {
        return;
    }
    // (Never more than a few at once: a machine that stood still does not run after the clock.)
    r.due = (r.due + dt * TICKS as f32 * deal.speed()).min(5.0);
    let mut n = w.tick + r.turns.len() as u32;
    while r.due >= 1.0 {
        r.due -= 1.0;
        n += 1;
        room.tell(&Down::Turn(n, std::mem::take(&mut r.waiting)));
    }
}

/// Takes the steps the host has called, evenly.
fn follow(r: &mut Round, room: &mut Room, dt: f32) {
    r.asked -= dt;
    let Some(speed) = r.deal.as_ref().map(Deal::speed) else {
        // Came in while it was going on.
        if !room.hosting() && room.time() > 1.0 && r.asked <= 0.0 {
            r.asked = 2.0;
            room.say(&Up::Lost);
        }
        return;
    };
    let host = room.hosting();
    let behind = r.turns.len();
    let hurry = if host || behind <= EASY { 1.0 } else { 1.0 + (behind - EASY) as f32 * 0.15 };
    r.part += dt * TICKS as f32 * speed * hurry;
    // Far behind (just come in): as many as a frame can bear.
    let mut most = if behind > TICKS as usize { 30 } else { 6 };
    while (host || r.part >= 1.0 || behind > TICKS as usize) && most > 0 && let Some((n, cmds)) = r.turns.pop_front() {
        most -= 1;
        let Some(tick) = r.world.as_ref().map(|w| w.tick) else { break };
        if n <= tick {
            continue;
        }
        if n > tick + 1 {
            // A step is missing: only the whole battle helps.
            r.turns.clear();
            if r.asked <= 0.0 {
                r.asked = 2.0;
                room.say(&Up::Lost);
            }
            break;
        }
        r.part = if host { r.due } else { (r.part - 1.0).max(0.0) };
        r.step(cmds);
        if !host && let Some((t, s)) = r.sums.back() && *t == n {
            room.say(&Up::Sum(*t, *s));
        }
    }
    r.part = if host { r.due.min(1.0) } else { r.part.min(1.0) };
}

fn watch(r: &mut Round, dt: f32) {
    let Some(speed) = r.deal.as_ref().map(Deal::speed) else { return };
    r.part += dt * TICKS as f32 * speed;
    let long = r.tape.long;
    let (turns, mut most) = (std::mem::take(&mut r.turns), 16);
    let mut turns = turns;
    let tape = r.tape.clone_head();
    while r.part >= 1.0 && most > 0 && r.world.as_ref().is_some_and(|w| w.tick < long) {
        r.part -= 1.0;
        most -= 1;
        let tick = r.world.as_ref().map_or(0, |w| w.tick);
        let cmds = if turns.front().is_some_and(|t| t.0 == tick) { turns.pop_front().map_or(Vec::new(), |t| t.1) } else { Vec::new() };
        r.step(cmds);
    }
    r.part = r.part.min(1.0);
    r.turns = turns;
    // (Being watched does not change it.)
    (r.tape.turns, r.tape.long) = tape;
    if r.world.as_ref().is_some_and(|w| w.tick >= long && w.over.is_none()) {
        r.over += dt;
    }
}

impl Tape {
    fn clone_head(&mut self) -> (Vec<(u32, Vec<(u8, Cmd)>)>, u32) {
        (std::mem::take(&mut self.turns), self.long)
    }
}

/// Minutes already fought when the title shows it.
const DEMO_FROM: u32 = 5;

/// Behind the menus: bots fight on, or the last game stands as it ended.
pub fn demo(mut r: ResMut<Round>, room: Res<Room>, time: Res<Time>) {
    let r = &mut *r;
    if room.playing() {
        // Paused, alone: nothing moves, and what happened has been seen.
        if room.paused && !room.online() {
            r.still = true;
            r.events.clear();
        }
        return;
    }
    r.events.clear();
    r.still = false;
    if let Some(w) = r.coming.as_ref().and_then(|c| c.lock().ok()?.take()) {
        r.coming = None;
        let places = w.players.iter().take(6).map(|p| p.people.map(|people| crate::table::Dealt { name: people.name().into(), color: crate::panel::theirs(people), people, team: p.team, person: None, bot: None, plan: 0 })).collect();
        r.deal = Some(Deal { land: Vec::new(), map: w.land.name.clone(), mode: Mode::Battle, seed: 0, speed: 1, places, practice: false });
        (r.world, r.me, r.demo, r.watching, r.over) = (Some(Box::new(w)), None, true, None, 0.0);
        r.part = 1.0;
    }
    let done = r.world.as_ref().is_none_or(|w| w.over.is_some());
    if done && r.coming.is_none() && (r.world.is_none() || r.demo) {
        let desk = Arc::new(Mutex::new(None));
        r.coming = Some(desk.clone());
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(3, |d| d.as_micros() as u64);
        std::thread::spawn(move || {
            let maps: Vec<_> = crate::maps::all().iter().filter(|m| m.mode == Mode::Battle && m.land.starts.len() == 2).collect();
            let land = maps[seed as usize / 7 % maps.len()].land.clone();
            let first = (seed / 11) as usize % crate::data::People::ALL.len();
            let seats: Vec<_> = (0..2).map(|i| {
                let people = crate::data::People::ALL[(first + i * (1 + (seed / 5) as usize % 4)) % crate::data::People::ALL.len()];
                Some(crate::world::Seat { people, team: i as u8, start: i as u8, bot: Some((crate::mind::Level::Brutal, (seed / 13) as u8 % 5)) })
            }).collect();
            let mut w = World::new(land, &seats, seed, Mode::Battle);
            while w.tick < DEMO_FROM * 60 * TICKS && w.over.is_none() {
                w.step(Vec::new());
            }
            w.open = true;
            if let Ok(mut d) = desk.lock() {
                *d = Some(w);
            }
        });
    }
    if r.demo && let Some(w) = &mut r.world {
        r.part += time.delta_secs().min(0.2) * TICKS as f32;
        let mut most = 3;
        while r.part >= 1.0 && most > 0 {
            (r.part, most) = (r.part - 1.0, most - 1);
            w.step(Vec::new());
            r.events.append(&mut w.events);
        }
        r.part = r.part.min(1.0);
    }
}

/// Seconds to look at the end before the page about it comes.
const LINGER: f32 = 6.0;

fn finish(r: &mut Round, room: &mut Room, shell: Option<&mut Shell>, profile: &mut Profile, dt: f32) {
    let (Some(w), Some(deal)) = (&r.world, &r.deal) else { return };
    if w.over.is_none() && r.over == 0.0 {
        return;
    }
    if !r.ended {
        r.ended = true;
        let winner = w.over.unwrap_or(255);
        // (In a battle that is a draw; elsewhere everybody has lost.)
        let draw = winner == crate::rules::DRAW && w.director.mode == Mode::Battle;
        let won = r.me.filter(|_| !draw).map(|m| w.team(m) == winner);
        let tales = deal.places.iter().enumerate().filter_map(|(i, p)| p.as_ref().map(|p| (p.name.clone(), r.color(i as u8), w.team(i as u8), w.players[i].tale.clone()))).collect();
        r.last = Some(Last { no: r.no, deal: deal.clone(), won, winner, seconds: w.seconds(), tales, mode: w.director.mode, wave: w.director.wave });
        if r.watching.is_none() {
            if r.tape.deal.is_some() {
                r.tape.keep();
            }
            if let Some(won) = won {
                profile.set("games", profile.get("games") + 1);
                if won {
                    profile.set("won", profile.get("won") + 1);
                    // The hardest bot beaten, by one's own people.
                    if w.director.mode == Mode::Battle
                        && let Some(level) = deal.places.iter().flatten().filter_map(|p| p.bot).map(|b| b.0 as i64 + 1).max()
                    {
                        let people = r.me.map_or(0, |m| w.players[m as usize].people() as i64);
                        profile.most(&format!("beat{people}"), level);
                    }
                }
                if w.director.mode == Mode::Holdout {
                    profile.most("wave", w.director.wave as i64);
                }
                profile.save();
            }
        }
        if let Some(shell) = shell {
            shell.results = Some(crate::pages::RESULT);
        }
    }
    r.over += dt;
    if r.over > LINGER && room.hosting() && r.over < 1000.0 {
        r.over = 1000.0;
        room.finish();
    }
}

