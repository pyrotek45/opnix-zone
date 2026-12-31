//! A visit to the city as this machine sees it: who is where, which battles are on, and what
//! came of them. The host fights all battles; everybody else is told and works ahead by itself.

use crate::{
    arenas::GRAND,
    below,
    battle::{Battle, Fx, Hands, Kind, OVER_SECONDS, Press, Stage, Tally, Who},
    city::{self, CITY, DISH_ROOM, Shop},
    doings::{self, Catch, FIRST_FLOOR, Job, Line, TROPHIES, Went},
    folk::{self, FOLK, LAST},
    kit::Card,
    pages,
    party::{self, MARK_STAYS, Mark, Point},
    parts::{Id, SLOTS},
    pilot::Mind,
    purse::{self, Found, Reward},
    story,
    walker::{Does, Local, Pose, Walker},
};
use bevy::math::Vec3Swizzles;
use oz_arcade::prelude::*;
use oz_core::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const DASH: Do = Do::first(0);
pub const GUARD: Do = Do::first(1);
pub const SLAM: Do = Do::first(2);
pub const POWER: Do = Do::first(3);
pub const TRICK: Do = Do::first(4);
pub const BAG: Do = Do::first(5);
pub const MAP: Do = Do::first(6);
pub const PARTY: Do = Do::first(7);
pub const POINT: Do = Do::first(8);

/// Battles at once: one for each dish.
const SITES: usize = city::SITES;
/// How long an open dish waits for others, and the BIG ONE's for friends.
const GATHER: f32 = 8.0;
const GATHER_GIANT: f32 = 15.0;
/// How long one has to answer.
const ASKING: f32 = 20.0;
/// The BIG ONE sleeps this long after it fell.
const SLEEP: f32 = 60.0;
/// How long the button is held to give up.
pub const LEAVES: f32 = 0.9;
/// Those who watch stand this near.
pub const NEAR: f32 = 16.0;
/// So near one has come to the way one marked.
const ARRIVED: f32 = 7.0;
/// At most this much is worked out ahead, in seconds.
const AHEAD: f32 = 0.4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Say {
    /// What I play with from now on.
    Card(Card),
    /// Against one of the town, in my dish. They are the better the more often I beat them.
    Duel { foe: u8, beaten: u8, arena: u8 },
    /// The same, with a friend against two of them.
    Pair { foe: u8, beaten: u8, with: u8, arena: u8 },
    /// Against a friend.
    Ask { to: u8, arena: u8 },
    /// To whoever asked.
    Yes(u8),
    No(u8),
    /// I play at this open dish.
    Join { site: u8, arena: u8 },
    /// A round of a cup.
    Cup { cup: u8, round: u8 },
    /// Whoever holds this floor of THE DEEP.
    Down { floor: u8 },
    Hands(Hands),
    /// With the needle where I saw it.
    Press(Press, f32),
    Leave,
    Give { to: u8, part: Id },
    /// Look there, all of you.
    Mark { at: (f32, f32), what: Point },
    /// Against a dummy, near here.
    Practice { arena: u8, near: (f32, f32) },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum News {
    Asked { from: u8, to: u8, foe: Option<u8> },
    No { from: u8, to: u8 },
    /// No dish is free, or they are playing.
    Busy(u8),
    Over {
        site: u8,
        kind: Kind,
        won: u8,
        /// Who, side, level, and what they did.
        tops: Vec<(Who, u8, u8, Tally)>,
        /// Of these a winner takes one.
        stake: Vec<Id>,
    },
    Gave { from: u8, to: u8, part: Id },
    Mark { from: u8, at: (f32, f32), what: Point },
}

/// A dish where somebody waits for others.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Queue {
    pub site: u8,
    pub arena: u8,
    pub who: Vec<u8>,
    pub left: f32,
}

/// All there is to know, as the host has it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shared {
    pub at: f64,
    pub battles: Vec<(u32, Battle)>,
    pub queues: Vec<Queue>,
    /// How often the BIG ONE fell, and how long it still sleeps.
    pub giant: u8,
    pub sleep: f32,
}

#[derive(Clone)]
struct Offer {
    from: u8,
    to: u8,
    /// One of the town, for two against two.
    foe: Option<u8>,
    beaten: u8,
    arena: u8,
    left: f32,
}

#[derive(Default)]
struct Host {
    cards: HashMap<u8, Card>,
    offers: Vec<Offer>,
    minds: HashMap<(u32, usize), Mind>,
    told: Vec<u32>,
    next: u32,
    seed: u64,
}

/// What one stands next to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Near {
    Folk(u8),
    Friend(u8),
    Dish(u8),
    Shop(Shop),
    Crate(u8),
    /// Somebody who only lives here.
    Passer(u8),
    /// The cage between the two towns.
    Lift,
    /// The canal, with room to throw a line.
    Water,
}

/// How a battle ended for this player.
#[derive(Clone, Debug)]
pub struct Last {
    pub kind: Kind,
    /// At which dish, and the friend who was in it, at one's side or across.
    pub site: u8,
    pub friend: Option<u8>,
    pub won: bool,
    pub reward: Reward,
    pub tally: Tally,
    /// Three of their parts: one may be taken.
    pub prize: Vec<Id>,
    pub taken: Option<Id>,
    pub badge: Option<usize>,
    /// What losing cost.
    pub lost: i64,
    /// What a floor of THE DEEP did.
    pub went: Went,
    /// What a cup paid, if this won it.
    pub trophy: Option<i64>,
}

/// Things to be told about at the edge of the screen, and heard.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Found(Found),
    Busy,
    No(u8),
    Gave(u8, Id),
    /// Watching pays a little.
    Watched(i64),
    Won(String),
    Begins,
    /// Somebody was greeted, and answers.
    Hello,
    /// Gave up, and what that cost.
    Quit(i64),
    /// A court no map shows.
    Court(usize),
    Paid(String),
    Rank(usize),
    /// A lost spring: how many that makes, and a pack for it.
    Spring(i64, Option<usize>),
    /// A parcel is on its way, was brought, or is cold.
    Parcel,
    Brought(i64),
    Cold,
    /// The magnet: thrown, something bites, pulled well or not, landed or gone.
    Cast,
    Bites,
    Pull(bool),
    Landed(Catch),
    Slipped,
    /// The lift moves, or does not.
    Lift,
    Shut,
    /// Two parts sing.
    Duet(usize),
    /// A favour was promised, or thanked for.
    Promised,
    Thanked(usize),
    /// This one points at something.
    Marked(u8),
    /// Something was struck, forged or made better.
    Struck,
}

#[derive(Resource, Default)]
pub struct Town {
    pub no: u32,
    pub t: f32,
    pub me: Walker,
    pub all: Shared,
    host: Host,
    pub others: Vec<(u8, Pose)>,
    pub folk: Vec<Local>,
    pub near: Option<Near>,
    /// Whom a page is about.
    pub talk: Option<Near>,
    /// Friends who want to play: who, against whom, and how long they still wait.
    pub asks: Vec<(u8, Option<u8>, f32)>,
    /// This frame: in which battle, and what.
    pub fx: Vec<(usize, Fx)>,
    seen: HashMap<u32, u32>,
    /// What a guest pressed lately, and when.
    pressed: Vec<(f64, Press, f32)>,
    sent: Hands,
    sent_at: f32,
    /// How far each top is drawn from where it is, after a correction.
    pub slip: HashMap<(u32, usize), Vec2>,
    pub last: Option<Last>,
    pub events: Vec<Event>,
    card: Option<Card>,
    /// Watching the battle at this dish from above.
    pub watch: Option<u8>,
    /// Where the camera is around a dish.
    pub orbit: Vec2,
    /// Crates that are out now, and those this player opened.
    pub crates: Vec<(u8, Vec2, bool)>,
    epoch: i64,
    pub bot: Option<Mind>,
    /// What a passer-by just said to this player, and how long it still hangs in the air.
    pub word: Option<(usize, &'static str, f32)>,
    /// The one last asked for a battle was itching for one.
    pub eager: bool,
    /// How long the way out of a battle has been held.
    pub leaving: f32,
    /// Seconds since the last battle of this player began.
    pub since: f32,
    /// A parcel in hand.
    pub job: Option<Job>,
    /// A magnet in the water.
    pub line: Option<Line>,
    /// What the pages did, for the next frame to show.
    pub said: Vec<Event>,
    /// What the friends point at, and the way one marked for oneself.
    pub marks: Vec<Mark>,
    pub way: Option<Vec2>,
    /// What the pages want the others to hear.
    pub boasts: Vec<String>,
    /// Guarding or running until it is pressed again, for whoever does not like to hold a button.
    keeps_on: bool,
    /// Where one stood, and looked, before a dummy was called.
    stood: Option<(Vec3, Vec2)>,
    /// Seconds since the last whole minute was written down.
    minute: f32,
    /// How dark it is while the lift moves, from 1 down.
    pub dark: f32,
}

/// The battle somebody is in, and which top is theirs.
pub fn seat(all: &Shared, who: Who) -> Option<(usize, usize)> {
    all.battles.iter().enumerate().find_map(|(b, (_, x))| x.seat(who).map(|i| (b, i)))
}

/// Where whoever plays this top stands.
pub fn stand(b: &Battle, i: usize) -> Vec2 {
    let far = if b.tops[i].who == Who::Giant { DISH_ROOM + 1.6 } else { DISH_ROOM + 0.55 };
    CITY.dishes[b.site as usize % SITES] + b.place(i) * far
}

impl Town {
    pub fn mine(&self, me: u8) -> Option<(usize, usize)> {
        seat(&self.all, Who::Player(me))
    }
    /// The battle at a dish.
    pub fn at(&self, site: u8) -> Option<usize> {
        self.all.battles.iter().position(|b| b.1.site == site)
    }
    pub fn queue(&self, site: u8) -> Option<&Queue> {
        self.all.queues.iter().find(|q| q.site == site)
    }
    /// From here on chance falls the same way each time.
    pub fn seed(&mut self, seed: u64) {
        (self.host.seed, self.host.next) = (seed, 0);
    }
    /// Puts these at a dish at once, whatever is there: for scripts.
    pub fn put_on(&mut self, site: u8, arena: u8, kind: Kind, players: Vec<(Who, Card, u8)>) {
        self.all.battles.retain(|b| b.1.site != site);
        start(&mut self.host, &mut self.all, site, arena, kind, players);
    }
    pub fn playing(&self, who: Who) -> bool {
        seat(&self.all, who).is_some()
    }
}

pub fn run(mut r: ResMut<Town>, mut room: ResMut<Room>, play: Res<Play>, mut profile: ResMut<Profile>, mut shakes: Option<ResMut<oz_arcade::controls::Shakes>>, time: Res<Time>, mut shell: Option<ResMut<Shell>>, settings: Option<Res<Settings>>) {
    let r = &mut *r;
    if r.no != room.round() || r.folk.is_empty() {
        let bot = r.bot.take();
        *r = Town { no: room.round(), bot, folk: vec![Local::default(); FOLK], ..default() };
        r.host.seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_micros() as u64);
        r.me.at.x = room.me as f32 * 1.6 * if room.me.is_multiple_of(2) { 1.0 } else { -1.0 };
    }
    let dt = time.delta_secs().min(0.05);
    r.t = room.time() as f32;
    r.fx.clear();
    r.events = std::mem::take(&mut r.said);
    r.dark = (r.dark - dt * 0.8).max(0.0);
    r.others = room.others();
    r.since += dt;
    if let Some(w) = &mut r.word {
        w.2 -= dt;
    }
    r.word = r.word.filter(|w| w.2 > 0.0);
    r.asks.iter_mut().for_each(|a| a.2 -= dt);
    r.asks.retain(|a| a.2 > 0.0);
    r.marks.iter_mut().for_each(|m| m.left -= dt);
    r.marks.retain(|m| m.left > 0.0);
    r.way = r.way.filter(|w| w.distance(r.me.at.xz()) > ARRIVED);
    r.minute += dt;
    if r.minute > 60.0 {
        r.minute -= 60.0;
        let so_far = profile.get("minutes");
        profile.set("minutes", so_far + 1);
    }
    // Whoever has no top yet chooses one before anything else.
    if !purse::begun(&profile) {
        if let Some(shell) = &mut shell && shell.page() != Some(Page::Game(pages::START)) {
            shell.show(&[Page::Game(pages::START)]);
        }
        if r.bot.is_some() || shell.is_none() {
            purse::begin(&mut profile, room.me as usize);
        }
    }
    let card = purse::card(&profile);
    if purse::begun(&profile) && r.card != Some(card) {
        r.card = Some(card);
        room.say(&Say::Card(card));
    }
    let was = r.mine(room.me).map(|(b, _)| r.all.battles[b].0);
    if room.hosting() {
        host(r, &mut room, dt);
    } else {
        guest(r, &mut room, dt);
    }
    // What is new in each battle.
    for (n, (id, b)) in r.all.battles.iter().enumerate() {
        let seen = r.seen.entry(*id).or_insert_with(|| b.log.last().map_or(0, |l| l.0));
        r.fx.extend(b.log.iter().filter(|l| l.0 > *seen).map(|l| (n, l.1)));
        *seen = b.log.last().map_or(*seen, |l| l.0);
    }
    r.slip.retain(|_, s| {
        *s *= (-dt * 9.0).exp();
        s.length_squared() > 1e-5
    });
    let mine = r.mine(room.me);
    if let Some((b, _)) = mine && was != Some(r.all.battles[b].0) {
        (r.since, r.watch, r.orbit) = (0.0, None, Vec2::ZERO);
        r.events.push(Event::Begins);
        r.asks.clear();
        r.keeps_on = false;
        if r.all.battles[b].1.kind == Kind::Practice {
            r.stood = Some((r.me.at, r.me.look));
        }
        if let Some(shell) = &mut shell {
            shell.close();
        }
    }
    // (From the dummy back to where one was.)
    if mine.is_none() && let Some((at, look)) = r.stood.take() {
        (r.me.at, r.me.look, r.me.yaw) = (at, look, look.x);
    }
    let news = room.news::<News>();
    for n in news {
        hear(r, n, &mut room, &mut profile, shell.as_deref_mut());
    }
    // A prize nobody chose is not lost.
    if let (Some(shell), Some(last)) = (&mut shell, &mut r.last)
        && !last.prize.is_empty() && last.taken.is_none() && shell.page() != Some(Page::Game(pages::RESULT))
    {
        take(last, 0, &mut profile);
    }
    let busy = shell.as_ref().is_some_and(|s| s.busy());
    let on = |id: &str| settings.as_ref().is_some_and(|s| s.on(id));
    let guard = guards(r, &play, if mine.is_some() { on("tap_guard") } else { on("tap_run") }, mine.is_some());
    match mine {
        Some((b, i)) => fight(r, b, i, &mut room, &mut profile, &play, guard, dt),
        None => walk(r, &mut room, &play, &mut profile, guard, dt, busy, shell.as_deref_mut()),
    }
    if mine.is_none() && !busy && purse::begun(&profile) && r.watch.is_none() {
        look_about(r, &mut profile, shell.as_deref_mut());
    }
    people(r, dt);
    crates(r, &profile);
    let does = r.mine(room.me).map(|(b, i)| {
        let b = &r.all.battles[b].1;
        match b.stage {
            Stage::Over(t) | Stage::Fall(t, _) => if t == b.tops[i].team { Does::Cheers } else { Does::Sulks },
            _ => Does::Plays,
        }
    });
    room.pose(&r.me.pose(does, purse::level(&profile).0));
    // What the others may hear of it.
    let mut told = std::mem::take(&mut r.boasts);
    told.extend(r.events.iter().filter_map(party::boast));
    if room.online() && on("boast") {
        told.iter().for_each(|t| room.chat(t));
    }
    if let Some(s) = &mut shakes {
        rumble(r, &room, s);
    }
}

/// Whether one guards, or runs: as long as the button is held, or from one press to the next.
fn guards(r: &mut Town, play: &Play, tap: bool, fighting: bool) -> bool {
    if !tap {
        return play.held(GUARD);
    }
    if play.hit(GUARD) {
        r.keeps_on = !r.keeps_on;
    }
    // (Standing still ends a run, and any other move a guard.)
    if if fighting { play.hit(DASH) || play.hit(SLAM) || play.hit(POWER) } else { play.step.length() < 0.1 } {
        r.keeps_on = false;
    }
    r.keeps_on
}

/// Everything the hands should feel.
fn rumble(r: &Town, room: &Room, shakes: &mut oz_arcade::controls::Shakes) {
    use crate::battle::What;
    let Some((b, i)) = r.mine(room.me) else { return };
    for (n, fx) in &r.fx {
        if *n != b {
            continue;
        }
        let near = fx.who as usize == i;
        let k = match fx.what {
            What::Perfect if near => (0.5, 0.2),
            What::Rip if near => (0.3, 0.1),
            What::Smash => (0.35 + fx.k * 0.3, 0.14),
            What::Parry => (0.8, 0.16),
            What::Slam => (0.8, 0.2),
            What::Block => (0.3, 0.08),
            What::Burst | What::Out => (1.0, 0.4),
            What::Power if near => (0.6, 0.25),
            _ => continue,
        };
        shakes.0.push((k.0.min(1.0), k.1));
    }
}

// ---- What this player does ------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn fight(r: &mut Town, b: usize, i: usize, room: &mut Room, profile: &mut Profile, play: &Play, guard: bool, dt: f32) {
    let battle = &r.all.battles[b].1;
    let place = stand(battle, i);
    let c = CITY.dishes[battle.site as usize % SITES];
    // It stands at its side of the dish and looks across.
    let to = (c - place).normalize_or(Vec2::X);
    r.me.at = place.extend(0.0).xzy();
    r.me.vel = Vec3::ZERO;
    r.me.yaw = (-to.x).atan2(-to.y);
    r.me.look = Vec2::new(r.me.yaw, -0.2);
    r.orbit.x = (r.orbit.x - play.look.x).clamp(-1.1, 1.1);
    r.orbit.y = (r.orbit.y + play.look.y).clamp(-0.45, 0.45);
    if play.look.length() < 1e-4 {
        r.orbit *= (-dt * 0.35).exp();
    }
    let turned = Quat::from_rotation_y(r.me.yaw + r.orbit.x) * Vec3::new(play.step.x, 0.0, -play.step.y);
    let mut hands = Hands { steer: turned.xz(), guard };
    let mut presses: Vec<Press> = [(DASH, Press::Dash), (SLAM, Press::Slam), (POWER, Press::Power), (TRICK, Press::Trick)].into_iter().filter(|(d, _)| play.hit(*d)).map(|(_, p)| p).collect();
    let needle = battle.needle();
    if let Some(bot) = &mut r.bot {
        let (h, p) = bot.hands(battle, i, dt);
        hands = h;
        presses.extend(p);
    }
    // The way out: held for a moment, so nobody leaves by accident.
    r.leaving = if play.held(BAG) { r.leaving + dt } else { 0.0 };
    if r.leaving > LEAVES {
        r.leaving = 0.0;
        room.say(&Say::Leave);
        // (Running does not save the stake.)
        match r.all.battles[b].1.kind {
            Kind::Cup(..) => { doings::cup_round(profile, false); }
            Kind::Deep(floor) if floor != FIRST_FLOOR => { doings::went(profile, false); }
            _ => {}
        }
        if let Kind::Trainer(foe) = r.all.battles[b].1.kind {
            let lost = purse::wager(profile, foe);
            purse::pay(profile, lost);
            purse::fame(profile, foe, false, false);
            profile.save();
            r.events.push(Event::Quit(lost));
        }
        return;
    }
    // Steering goes out when it changed, a guard at once.
    r.sent_at += dt;
    if hands.guard != r.sent.guard || (hands.steer.distance(r.sent.steer) > 0.06 && r.sent_at > 0.033) {
        (r.sent, r.sent_at) = (hands, 0.0);
        room.say(&Say::Hands(hands));
    }
    for p in presses {
        room.say(&Say::Press(p, needle));
        if !room.hosting() {
            r.pressed.push((room.time(), p, needle));
            press(&mut r.all.battles[b].1, i, p, needle);
        }
    }
    if !room.hosting() {
        r.all.battles[b].1.tops[i].hands = hands;
    }
    r.me.stride = 0.0;
}

fn press(b: &mut Battle, i: usize, p: Press, needle: f32) {
    if b.stage == Stage::Rip {
        if p == Press::Dash && b.t > 0.25 {
            b.rip(i, needle);
        }
    } else {
        b.press(i, p);
    }
}

#[allow(clippy::too_many_arguments)]
fn walk(r: &mut Town, room: &mut Room, play: &Play, profile: &mut Profile, run: bool, dt: f32, busy: bool, mut shell: Option<&mut Shell>) {
    if let Some(site) = r.watch {
        // From above: moving leaves.
        r.orbit.x -= play.look.x;
        r.orbit.y = (r.orbit.y + play.look.y).clamp(-0.45, 0.45);
        if play.step.length() > 0.5 || play.hit(DASH) || play.hit(SLAM) || r.at(site).is_none() {
            r.watch = None;
        }
        return;
    }
    if let Some(mut line) = r.line {
        if line.step(dt) {
            r.events.push(Event::Bites);
        }
        let mut done = play.step.length() > 0.6 || play.hit(DASH);
        if play.hit(SLAM) && line.bites {
            let ok = line.pull();
            r.events.push(Event::Pull(ok));
            if line.good >= doings::PULLS {
                r.events.push(Event::Landed(doings::landed(profile, line.seed)));
                profile.save();
                done = true;
            } else if line.bad > doings::SLIPS {
                r.events.push(Event::Slipped);
                done = true;
            }
        }
        r.line = (!done && !busy).then_some(line);
        r.near = None;
        r.me.step(Vec2::ZERO, play.look, false, false, dt);
        return;
    }
    r.me.step(play.step, play.look, run, play.hit(DASH), dt);
    r.near = nearest(r, room);
    pick_up(r, profile, dt, busy);
    if busy {
        return;
    }
    if !r.asks.is_empty() && play.hit(POWER) && let Some((from, ..)) = r.asks.pop() {
        room.say(&Say::No(from));
    }
    if play.hit(TRICK) {
        match r.asks.pop() {
            Some((from, ..)) => room.say(&Say::Yes(from)),
            None => r.me.wave = 2.0,
        }
    }
    if play.hit(POINT) {
        let (at, what) = party::look_at(r, &r.me.clone().eye(0.0));
        room.say(&Say::Mark { at: at.into(), what });
    }
    for (button, page) in [(MAP, pages::MAP), (PARTY, pages::PARTY)] {
        if play.hit(button) && let Some(shell) = &mut shell {
            shell.go(Page::Game(page));
            return;
        }
    }
    let mut open = |r: &mut Town, near: Near, page: u8| {
        r.talk = Some(near);
        if let Some(shell) = &mut shell {
            shell.go(Page::Game(page));
        }
    };
    if play.hit(BAG) {
        open(r, Near::Shop(Shop::Bench), pages::BAG);
        return;
    }
    if play.hit(SLAM) && let Some(near) = r.near {
        match near {
            Near::Folk(_) | Near::Friend(_) => open(r, near, pages::TALK),
            Near::Lift if story::lift_moves(profile) => ride(r, profile),
            Near::Lift => r.events.push(Event::Shut),
            Near::Water => {
                r.line = Some(Line::cast(r.me.at.xz(), r.host.seed ^ (r.t.to_bits() as u64) << 8));
                r.events.push(Event::Cast);
            }
            Near::Shop(shop) => open(r, near, [pages::PACK_SHOP, pages::PARTS, pages::DISH_SHOP, pages::BENCH, pages::CAFE][shop as usize]),
            Near::Dish(site) => {
                if r.at(site).is_some() {
                    (r.watch, r.orbit) = (Some(site), Vec2::ZERO);
                } else if site as usize == below::WELL {
                    open(r, near, pages::DEEP);
                } else if doings::cups_at(site as usize).next().is_some() && r.queue(site).is_none() {
                    open(r, near, pages::CUPS);
                } else {
                    room.say(&Say::Join { site, arena: purse::my_arena(profile) });
                }
            }
            Near::Passer(n) => {
                let k = r.t as usize + n as usize * 7;
                r.events.push(Event::Hello);
                r.word = Some((n as usize, folk::CHATTER[k % folk::CHATTER.len()], 3.5));
            }
            Near::Crate(n) => {
                let mut rng = Rng::new(r.host.seed ^ (n as u64) << 20 ^ r.t.to_bits() as u64);
                if let Some(found) = purse::crate_open(profile, n as usize, r.epoch, &mut rng) {
                    r.events.push(Event::Found(found));
                    profile.save();
                }
            }
        }
    }
}

/// Springs one walks through, and a parcel that has to be somewhere.
fn pick_up(r: &mut Town, profile: &mut Profile, dt: f32, busy: bool) {
    let me = r.me.at;
    for (n, (at, high)) in CITY.springs.iter().enumerate() {
        // (Those in the air ask for a jump.)
        if at.distance(me.xz()) < doings::SPRING_REACH && me.y > high - 0.7 && let Some((_, pack)) = doings::spring(profile, n) {
            r.events.push(Event::Spring(doings::springs(profile), pack));
            profile.save();
        }
    }
    let Some(job) = &mut r.job else { return };
    if !busy {
        job.left -= dt;
    }
    if job.to.distance(me.xz()) < doings::JOB_REACH {
        let paid = doings::delivered(profile, job);
        r.job = None;
        r.events.push(Event::Brought(paid));
        profile.save();
    } else if job.left <= 0.0 {
        r.job = None;
        r.events.push(Event::Cold);
    }
}

impl Town {
    /// With the tram to a place, and down or up with the lift if it is in the other town.
    pub fn travel(&mut self, site: usize) {
        party::beside(&mut self.me, site);
        self.got_off();
    }
    /// To a friend; if they play, to the rim of their dish to watch.
    pub fn go_to(&mut self, id: u8) {
        if let Some((b, _)) = seat(&self.all, Who::Player(id)) {
            let site = self.all.battles[b].1.site;
            party::beside(&mut self.me, site as usize);
            self.got_off();
            (self.watch, self.orbit) = (Some(site), Vec2::ZERO);
        } else if let Some((_, pose)) = self.others.iter().find(|o| o.0 == id) {
            party::beside_friend(&mut self.me, pose.at.xz());
            self.got_off();
        }
    }
    fn got_off(&mut self) {
        (self.dark, self.watch, self.line) = (1.0, None, None);
        self.said.push(Event::Lift);
    }
}

/// Down with the lift, or up again.
fn ride(r: &mut Town, profile: &mut Profile) {
    let (to, front) = if below::is(r.me.at.xz()) { (CITY.lift, (CITY.dishes[city::TOWER_SITE] - CITY.lift).normalize_or(Vec2::Y)) } else { (below::LIFT, Vec2::Y) };
    let at = to + front * 2.1;
    r.me.at = at.extend(0.0).xzy();
    r.me.yaw = city::heading(front);
    r.me.look = Vec2::new(r.me.yaw, -0.1);
    r.dark = 1.0;
    // (Nothing keeps warm on the way.)
    r.job = None;
    r.events.push(Event::Lift);
    if profile.get("below") == 0 {
        profile.set("below", 1);
        profile.save();
    }
}

/// What the town has to tell: a court nobody drew, and the next page of the story.
fn look_about(r: &mut Town, profile: &mut Profile, shell: Option<&mut Shell>) {
    let me = r.me.at.xz();
    if party::arrive(profile, me) {
        profile.save();
    }
    for k in 0..folk::ALLEYS {
        if !purse::court(profile, k) && CITY.dishes[city::HIDDEN + k].distance(me) < city::room(city::HIDDEN + k) {
            profile.set(&format!("court{k}"), 1);
            profile.set("rep", purse::rep(profile) + 6);
            r.events.push(Event::Court(k));
            profile.save();
        }
    }
    if let Some(shell) = shell && story::turn(profile) {
        if let Some(paid) = story::paid(profile) {
            r.events.push(Event::Paid(paid));
        }
        profile.save();
        // (Told once it is seen, however it is put away.)
        profile.set("chapter_told", 1);
        shell.show(&[Page::Game(pages::TALE)]);
    }
}

fn nearest(r: &Town, room: &Room) -> Option<Near> {
    let me = r.me.at.xz();
    let mut best: Option<(f32, Near)> = None;
    let mut look = |at: Vec2, reach: f32, near: Near| {
        let k = at.distance(me) / reach;
        if k < 1.0 && best.is_none_or(|b| k < b.0) {
            best = Some((k, near));
        }
    };
    for (n, f) in r.folk.iter().enumerate() {
        if !r.playing(Who::Trainer(n as u8)) {
            look(f.at, 2.7, Near::Folk(n as u8));
        }
    }
    for (id, p) in &r.others {
        if !r.playing(Who::Player(*id)) && room.seat(*id).is_some_and(|s| s.here) {
            look(p.at.xz(), 2.7, Near::Friend(*id));
        }
    }
    for (n, at) in CITY.dishes.iter().enumerate() {
        look(*at, DISH_ROOM + 1.3, Near::Dish(n as u8));
    }
    for s in &CITY.shops {
        look(s.door, 2.6, Near::Shop(s.kind));
    }
    for (n, at, open) in &r.crates {
        if !open {
            look(*at, 2.0, Near::Crate(*n));
        }
    }
    look(CITY.lift, below::LIFT_REACH, Near::Lift);
    look(below::LIFT, below::LIFT_REACH, Near::Lift);
    if best.is_none() {
        let mut look = |at: Vec2, reach: f32, near: Near| {
            let k = at.distance(me) / reach;
            if k < 1.0 && best.is_none_or(|b| k < b.0) {
                best = Some((k, near));
            }
        };
        for n in 0..folk::PASSERS {
            look(folk::passer(n, r.t).at, 1.9, Near::Passer(n as u8));
        }
    }
    best.map(|b| b.1).or_else(|| doings::at_water(me).then_some(Near::Water))
}

/// Takes one of the parts that were at stake.
pub fn take(last: &mut Last, n: usize, profile: &mut Profile) {
    if last.taken.is_none() && let Some(id) = last.prize.get(n) {
        last.taken = Some(*id);
        purse::gain(profile, *id);
        profile.save();
    }
}

fn hear(r: &mut Town, n: News, room: &mut Room, profile: &mut Profile, shell: Option<&mut Shell>) {
    match n {
        News::Asked { from, to, foe } if to == room.me => {
            r.asks.retain(|a| a.0 != from);
            r.asks.push((from, foe, ASKING));
        }
        News::No { from, to } if to == room.me => r.events.push(Event::No(from)),
        News::Busy(to) if to == room.me => r.events.push(Event::Busy),
        News::Gave { from, to, part } if to == room.me => {
            purse::gain(profile, part);
            profile.save();
            r.events.push(Event::Gave(from, part));
        }
        News::Mark { from, at, what } => {
            r.marks.retain(|m| m.from != from);
            r.marks.push(Mark { from, at: at.into(), what, left: MARK_STAYS });
            r.events.push(Event::Marked(from));
        }
        // (It was for nothing: back to the bag, to change what did not work.)
        News::Over { kind: Kind::Practice, tops, .. } => {
            if tops.iter().any(|t| t.0 == Who::Player(room.me)) && let Some(shell) = shell {
                shell.show(&[Page::Game(pages::BAG)]);
            }
        }
        News::Over { site, kind, won, tops, stake } => {
            // How friends fared elsewhere, in their own words.
            for (who, team, ..) in &tops {
                if let Who::Player(id) = who && *id != room.me && let Some(words) = party::news_of(kind, *team == won) {
                    let name = room.name(*id);
                    room.talk.push((name, words, 0.0));
                }
            }
            let me = tops.iter().find(|t| t.0 == Who::Player(room.me));
            let winners: Vec<String> = tops.iter().filter(|t| t.1 == won).map(|t| name(t.0, kind, room)).collect();
            let worth = |team: u8| tops.iter().filter(|t| t.1 != team).map(|t| t.2).max().unwrap_or(1);
            let Some((_, team, _, tally)) = me else {
                if r.me.at.xz().distance(CITY.dishes[site as usize % SITES]) < NEAR {
                    let paid = 6 + worth(255) as i64;
                    purse::earn(profile, paid);
                    r.events.push(Event::Won(winners.join(" AND ")));
                    r.events.push(Event::Watched(paid));
                }
                return;
            };
            let win = *team == won;
            let pay = if let Kind::Trainer(foe) = kind { if win { purse::pays(foe, r.eager) } else { 1.0 } } else { 1.0 };
            let fee = match kind { Kind::Trainer(_) => 1.0, Kind::Friends => 0.8, Kind::Open => 1.1, Kind::Giant(_) => 1.6, Kind::Cup(..) => 1.2, Kind::Deep(_) => 1.0, Kind::Practice => 0.0 };
            let friend = tops.iter().find_map(|t| if let Who::Player(id) = t.0 { (id != room.me).then_some(id) } else { None });
            let mut last = Last { kind, site, friend, won: win, reward: purse::settle(profile, win, worth(*team), tally, fee, pay), tally: *tally, prize: Vec::new(), taken: None, badge: None, lost: 0, went: Went::default(), trophy: None };
            if let Kind::Trainer(foe) = kind {
                let (rep, up) = purse::fame(profile, foe, win, r.eager);
                (last.reward.rep, last.reward.rank) = (rep, up.then(|| purse::rank(profile)));
                if up {
                    r.events.push(Event::Rank(purse::rank(profile)));
                }
                if win && folk::side(foe) == folk::Side::Alley {
                    profile.set("alleys", profile.get("alleys") + 1);
                }
                if !win {
                    last.lost = purse::wager(profile, foe);
                    purse::pay(profile, last.lost);
                }
            }
            match kind {
                Kind::Cup(..) => {
                    last.trophy = doings::cup_round(profile, win);
                    last.reward.coins += last.trophy.unwrap_or(0);
                }
                Kind::Deep(FIRST_FLOOR) => {
                    if win {
                        profile.set("first", profile.get("first") + 1);
                    }
                }
                Kind::Deep(_) => {
                    last.went = doings::went(profile, win);
                    last.reward.coins += last.went.coins;
                    last.reward.packs.extend(last.went.pack);
                }
                Kind::Trainer(foe) if win => {
                    let before = purse::beaten(profile, foe);
                    last.prize = stake;
                    profile.set(&format!("beat{foe}"), before + 1);
                    profile.set(&format!("rest{foe}"), city::epoch() + 1);
                    if folk::champion(foe) && before == 0 && foe != LAST {
                        last.badge = Some(folk::district(foe));
                    }
                    let pack = if foe == LAST { Some(4) } else if folk::champion(foe) { Some(2) } else { None };
                    if let Some(k) = pack.filter(|_| before == 0) {
                        profile.set(&format!("pack{k}"), purse::free_packs(profile, k) + 1);
                        last.reward.packs.push(k);
                    }
                }
                Kind::Giant(tier) if win => {
                    let k = if tier % 4 == 3 { 3 } else if tier % 2 == 1 { 2 } else { 1 };
                    profile.set(&format!("pack{k}"), purse::free_packs(profile, k) + 1);
                    last.reward.packs.push(k);
                    profile.set("giants", profile.get("giants") + 1);
                }
                _ => {}
            }
            profile.save();
            r.last = Some(last);
            r.eager = false;
            if let Some(shell) = shell {
                shell.show(&[Page::Game(pages::RESULT)]);
            } else if let Some(last) = &mut r.last {
                take(last, 0, profile);
            }
        }
        _ => {}
    }
}

/// Three of the parts somebody plays with: the best, and two more.
fn stake(card: &Card, seed: u64) -> Vec<Id> {
    let mut parts = card.build.parts.to_vec();
    let mut rng = Rng::new(seed);
    parts.sort_by_key(|p| std::cmp::Reverse(p.part().rare));
    let mut out = vec![parts.remove(0)];
    while out.len() < 3 {
        out.push(parts.swap_remove(rng.below(parts.len())));
    }
    debug_assert!(out.len() < SLOTS);
    out
}

pub fn name(who: Who, kind: Kind, room: &Room) -> String {
    match who {
        Who::Giant if matches!(kind, Kind::Deep(_)) => "THE FIRST TOP".into(),
        Who::Bot(_) if kind == Kind::Practice => "THE DUMMY".into(),
        Who::Player(id) => room.name(id),
        Who::Trainer(n) | Who::Bot(n) => folk::person(n).name.into(),
        Who::Giant => "THE BIG ONE".into(),
    }
}

// ---- The host ---------------------------------------------------------------------------------------

fn host(r: &mut Town, room: &mut Room, dt: f32) {
    let here: Vec<u8> = room.here().collect();
    let said: Vec<(u8, Say)> = room.hear();
    let (h, all) = (&mut r.host, &mut r.all);
    for (id, say) in said {
        let playing = seat(all, Who::Player(id));
        match say {
            Say::Card(card) => {
                if let Some(card) = card.honest() {
                    h.cards.insert(id, card);
                }
            }
            Say::Hands(hands) => {
                if let Some((b, i)) = playing && hands.steer.is_finite() {
                    all.battles[b].1.tops[i].hands = Hands { steer: hands.steer.clamp_length_max(1.0), ..hands };
                }
            }
            Say::Press(p, needle) => {
                if let Some((b, i)) = playing {
                    press(&mut all.battles[b].1, i, p, if needle.is_finite() { needle } else { 0.0 });
                }
            }
            Say::Leave => leave(h, all, id),
            Say::Duel { foe, beaten, arena } if playing.is_none() => {
                let ok = (foe as usize) < FOLK && seat(all, Who::Trainer(foe)).is_none() && h.cards.contains_key(&id);
                if !ok || !begin(h, all, Kind::Trainer(foe), vec![(Who::Player(id), 0), (Who::Trainer(foe), 1)], Place { arena, near: city::home(foe), site: None }, beaten) {
                    room.tell(&News::Busy(id));
                }
            }
            Say::Pair { foe, beaten, with, arena } if playing.is_none() && with != id => {
                h.offers.retain(|o| o.from != id);
                h.offers.push(Offer { from: id, to: with, foe: Some(foe % FOLK as u8), beaten, arena, left: ASKING });
                room.tell(&News::Asked { from: id, to: with, foe: Some(foe) });
            }
            Say::Ask { to, arena } if playing.is_none() && to != id => {
                h.offers.retain(|o| o.from != id);
                h.offers.push(Offer { from: id, to, foe: None, beaten: 0, arena, left: ASKING });
                room.tell(&News::Asked { from: id, to, foe: None });
            }
            Say::Yes(from) if playing.is_none() => {
                let Some(n) = h.offers.iter().position(|o| o.from == from && o.to == id) else { continue };
                let o = h.offers.remove(n);
                let near = o.foe.map_or(r.me.at.xz(), city::home);
                let ok = seat(all, Who::Player(from)).is_none()
                    && match o.foe {
                        None => begin(h, all, Kind::Friends, vec![(Who::Player(from), 0), (Who::Player(id), 1)], Place { arena: o.arena, near, site: None }, 0),
                        Some(foe) => {
                            // Their neighbour comes along.
                            let other = folk::partner(foe);
                            seat(all, Who::Trainer(foe)).is_none() && seat(all, Who::Trainer(other)).is_none() && begin(h, all, Kind::Trainer(foe), vec![(Who::Player(from), 0), (Who::Trainer(foe), 1), (Who::Player(id), 0), (Who::Trainer(other), 1)], Place { arena: o.arena, near, site: None }, o.beaten)
                        }
                    };
                if !ok {
                    room.tell(&News::Busy(id));
                    room.tell(&News::Busy(from));
                }
            }
            Say::No(from) => {
                h.offers.retain(|o| !(o.from == from && o.to == id));
                room.tell(&News::No { from: id, to: from });
            }
            Say::Join { site, arena } if playing.is_none() && (site as usize) < SITES && all.battles.iter().all(|b| b.1.site != site) => {
                if site == 0 && all.sleep > 0.0 {
                    continue;
                }
                all.queues.iter_mut().for_each(|q| q.who.retain(|w| *w != id));
                match all.queues.iter_mut().find(|q| q.site == site) {
                    Some(q) if q.who.len() < 4 => q.who.push(id),
                    Some(_) => {}
                    None => all.queues.push(Queue { site, arena: if site == 0 { GRAND } else { arena.min(GRAND - 1) }, who: vec![id], left: if site != 0 { GATHER } else if here.len() > 1 { GATHER_GIANT } else { 4.0 } }),
                }
            }
            Say::Cup { cup, round } if playing.is_none() && (cup as usize) < TROPHIES.len() => {
                let t = &TROPHIES[cup as usize];
                let near = CITY.dishes[doings::GREENS + t.green];
                let foe = (h.seed.wrapping_add(h.next as u64 * 13) % LAST as u64) as u8;
                if !begin(h, all, Kind::Cup(cup, round), vec![(Who::Player(id), 0), (Who::Bot(foe), 1)], Place { arena: t.arena, near, site: None }, 0) {
                    room.tell(&News::Busy(id));
                }
            }
            Say::Down { floor } if playing.is_none() && floor > 0 => {
                let foe = if floor == FIRST_FLOOR { Who::Giant } else { Who::Bot(folk::FIRST_BELOW as u8 + floor.wrapping_mul(5) % 16) };
                let arena = if floor == FIRST_FLOOR { GRAND } else { floor.wrapping_mul(7) % GRAND };
                if !begin(h, all, Kind::Deep(floor), vec![(Who::Player(id), 0), (foe, 1)], Place { arena, near: CITY.dishes[below::WELL], site: None }, 0) {
                    room.tell(&News::Busy(id));
                }
            }
            Say::Mark { at, what } if at.0.is_finite() && at.1.is_finite() => room.tell(&News::Mark { from: id, at, what }),
            Say::Practice { arena, near } if playing.is_none() && near.0.is_finite() && near.1.is_finite() => {
                let foe = Who::Bot((h.next % LAST as u32) as u8);
                if !begin(h, all, Kind::Practice, vec![(Who::Player(id), 0), (foe, 1)], Place { arena: arena.min(GRAND - 1), near: near.into(), site: None }, 0) {
                    room.tell(&News::Busy(id));
                }
            }
            Say::Give { to, part } if part.real() && here.contains(&to) => room.tell(&News::Gave { from: id, to, part }),
            _ => {}
        }
    }
    // Whoever is gone leaves their top to the town.
    let gone: Vec<u8> = all.battles.iter().flat_map(|b| &b.1.tops).filter_map(|t| if let Who::Player(id) = t.who { Some(id) } else { None }).filter(|id| !here.contains(id)).collect();
    gone.into_iter().for_each(|id| leave(h, all, id));
    h.offers.iter_mut().for_each(|o| o.left -= dt);
    h.offers.retain(|o| o.left > 0.0);
    all.sleep = (all.sleep - dt).max(0.0);
    for q in &mut all.queues {
        q.left -= dt;
        q.who.retain(|w| here.contains(w));
        if q.who.len() >= 4 {
            q.left = q.left.min(0.5);
        }
    }
    let ready: Vec<Queue> = all.queues.iter().filter(|q| q.left <= 0.0 && !q.who.is_empty()).cloned().collect();
    all.queues.retain(|q| q.left > 0.0 && !q.who.is_empty());
    for q in ready {
        crowd(h, all, q);
    }
    // The battles themselves.
    let mut over = Vec::new();
    for (id, b) in &mut all.battles {
        for i in 0..b.tops.len() {
            if let Some(mind) = h.minds.get_mut(&(*id, i)) {
                let (hands, press) = mind.hands(b, i, dt);
                b.tops[i].hands = hands;
                if let Some(p) = press {
                    b.press(i, p);
                }
            }
        }
        b.step(dt);
        if let Stage::Over(won) = b.stage && b.t > OVER_SECONDS - 0.6 && !h.told.contains(id) {
            h.told.push(*id);
            if let Kind::Giant(_) = b.kind {
                all.sleep = SLEEP;
                if won == 0 {
                    all.giant = all.giant.saturating_add(1);
                }
            }
            room.tell(&News::Over { stake: b.tops.iter().find(|t| matches!(t.who, Who::Trainer(_))).map_or(Vec::new(), |t| stake(&t.card, *id as u64)), site: b.site, kind: b.kind, won, tops: b.tops.iter().map(|t| (t.who, t.team, t.card.level, t.tally)).collect() });
        }
        if b.over() && b.t > OVER_SECONDS {
            over.push(*id);
        }
    }
    all.battles.retain(|b| !over.contains(&b.0));
    h.minds.retain(|k, _| !over.contains(&k.0));
    all.at = room.time();
    room.publish(|| all.clone());
}

/// A player walks away: alone against the town that ends it, else somebody plays on for them.
fn leave(h: &mut Host, all: &mut Shared, id: u8) {
    all.queues.iter_mut().for_each(|q| q.who.retain(|w| *w != id));
    let Some((b, i)) = seat(all, Who::Player(id)) else { return };
    let (no, battle) = &mut all.battles[b];
    if battle.tops.iter().filter(|t| matches!(t.who, Who::Player(_))).count() < 2 {
        let no = *no;
        all.battles.remove(b);
        h.minds.retain(|k, _| k.0 != no);
    } else {
        battle.tops[i].who = Who::Bot(id);
        h.minds.insert((*no, i), Mind::new(0.2, h.seed + id as u64));
    }
}

/// Where a battle is wanted: near there, or at just that dish.
struct Place {
    arena: u8,
    near: Vec2,
    site: Option<u8>,
}

/// Puts a battle on, unless no dish is free. The town plays as well as if beaten so often.
fn begin(h: &mut Host, all: &mut Shared, kind: Kind, who: Vec<(Who, u8)>, place: Place, beaten: u8) -> bool {
    // (Not on the plaza: that one is the BIG ONE's, and the CORDMASTER's.)
    let first = if kind == Kind::Trainer(LAST) { 0 } else { 1 };
    let free = |n: &usize| all.battles.iter().all(|b| b.1.site as usize != *n) && all.queues.iter().all(|q| q.site as usize != *n);
    let near = |n: &usize| CITY.dishes[*n].distance(place.near);
    // (Hidden courts are for those who live there.)
    let hidden = matches!(kind, Kind::Trainer(f) if folk::side(f) == folk::Side::Alley);
    let sites = match kind {
        Kind::Deep(_) => city::TOWN..SITES,
        Kind::Trainer(f) if folk::side(f) == folk::Side::Below => city::TOWN..SITES,
        Kind::Practice if below::is(place.near) => city::TOWN..SITES,
        _ if hidden => first..city::TOWN,
        _ => first..city::HIDDEN,
    };
    let Some(site) = place.site.or_else(|| sites.filter(free).min_by(|a, b| near(a).total_cmp(&near(b))).map(|n| n as u8)) else { return false };
    let top = who.iter().filter_map(|w| if let Who::Player(id) = w.0 { h.cards.get(&id) } else { None }).map(|c| c.level).max().unwrap_or(1);
    let card = |w: Who| {
        let seed = h.seed + h.next as u64;
        Some(match w {
            // (What was found in THE DEEP only works there.)
            Who::Player(id) => { let c = *h.cards.get(&id)?; if matches!(kind, Kind::Deep(_)) { c } else { c.plain() } }
            Who::Bot(_) if matches!(kind, Kind::Cup(..)) => { let Kind::Cup(n, round) = kind else { return None }; doings::cup_foe(n, round, seed) }
            Who::Bot(_) | Who::Giant if matches!(kind, Kind::Deep(_)) => { let Kind::Deep(floor) = kind else { return None }; doings::floor_foe(floor, seed) }
            Who::Trainer(n) => folk::card(n, beaten as i64),
            Who::Bot(n) => folk::card_like(top.max(2) - 1 + n % 3, folk::tribe(n), seed + n as u64, false),
            Who::Giant => folk::card_like((top + all.giant.min(20)).min(purse::TOP_LEVEL), folk::HOMES[all.giant as usize % folk::PEOPLES], seed, true),
        })
    };
    let Some(players) = who.into_iter().map(|(w, team)| Some((w, card(w)?, team))).collect::<Option<Vec<_>>>() else { return false };
    start(h, all, site, place.arena, kind, players);
    true
}

fn start(h: &mut Host, all: &mut Shared, site: u8, arena: u8, kind: Kind, players: Vec<(Who, Card, u8)>) {
    h.next += 1;
    let id = h.next;
    for (i, (who, card, _)) in players.iter().enumerate() {
        // (Nobody holds the cord of a dummy.)
        if !matches!(who, Who::Player(_)) && kind != Kind::Practice {
            h.minds.insert((id, i), Mind::new(folk::skill(card.level), h.seed + id as u64 * 17 + i as u64));
        }
    }
    all.battles.push((id, Battle::new(site, arena, kind, players, h.seed + id as u64 * 101)));
}

/// An open dish is full, or has waited long enough: the town fills it up.
fn crowd(h: &mut Host, all: &mut Shared, q: Queue) {
    let mut who: Vec<(Who, u8)> = q.who.iter().filter(|id| h.cards.contains_key(id)).map(|id| (Who::Player(*id), 0)).collect();
    if who.is_empty() {
        return;
    }
    let mut rng = Rng::new(h.seed + h.next as u64 * 7);
    let fill = if q.site == 0 { 3 } else { 4 };
    while who.len() < fill {
        let n = if q.site as usize >= city::TOWN { (folk::FIRST_BELOW + rng.below(16)) as u8 } else { rng.below(folk::FIRST_BELOW - 1) as u8 };
        if who.iter().all(|w| w.0 != Who::Bot(n)) {
            who.push((Who::Bot(n), 0));
        }
    }
    let kind = if q.site == 0 {
        who.push((Who::Giant, 1));
        Kind::Giant(all.giant)
    } else {
        who.iter_mut().enumerate().for_each(|(i, w)| w.1 = i as u8);
        Kind::Open
    };
    begin(h, all, kind, who, Place { arena: q.arena, near: Vec2::ZERO, site: Some(q.site) }, 0);
}

// ---- A guest ----------------------------------------------------------------------------------------

fn guest(r: &mut Town, room: &mut Room, dt: f32) {
    let now = room.time();
    let line = room.seat(room.me).map_or(0.0, |s| s.ping as f64 / 2000.0);
    let Some((_, mut all)) = room.learn::<Shared>() else {
        // Until the next word of the host, on by itself.
        for (_, b) in &mut r.all.battles {
            b.step(dt);
        }
        r.all.queues.iter_mut().for_each(|q| q.left -= dt);
        return;
    };
    r.pressed.retain(|p| now - p.0 < 1.0);
    for (id, b) in &mut all.battles {
        let old = r.all.battles.iter().find(|x| x.0 == *id).map(|x| &x.1);
        match old {
            Some(old) => b.ready_like(old),
            None => b.ready(),
        }
        let me = b.seat(Who::Player(room.me));
        if let (Some(i), Some(old)) = (me, old) && let Some(t) = old.tops.get(i) {
            b.tops[i].hands = t.hands;
        }
        // Forward to now, with what the host has not heard of yet.
        let mut at = all.at;
        let end = now.min(all.at + AHEAD as f64);
        let mut mine: Vec<&(f64, Press, f32)> = r.pressed.iter().filter(|p| p.0 > all.at - line).collect();
        while at < end {
            const STEP: f64 = 1.0 / 60.0;
            if let Some(i) = me {
                while mine.first().is_some_and(|p| p.0 <= at + STEP) {
                    let p = mine.remove(0);
                    press(b, i, p.1, p.2);
                }
            }
            let step = STEP.min(end - at);
            b.step(step as f32);
            at += step;
        }
        if let Some(old) = old {
            for (i, (t, o)) in b.tops.iter().zip(&old.tops).enumerate() {
                let slip = r.slip.entry((*id, i)).or_default();
                *slip += o.pos - t.pos;
                if slip.length() > 1.4 {
                    *slip = Vec2::ZERO;
                }
            }
        }
        // (What both saw happen is not told twice; what only the host saw is told now.)
        if let (Some(seen), Some(last)) = (r.seen.get_mut(id), b.log.last()) {
            *seen = (*seen).min(last.0);
        }
    }
    r.all = all;
}

// ---- The town --------------------------------------------------------------------------------------

/// The people walk about, play, and come to watch.
fn people(r: &mut Town, dt: f32) {
    let mut spots: HashMap<u8, usize> = HashMap::new();
    for n in 0..FOLK {
        let (home, yaw, _) = folk::stroll(n as u8, r.t);
        let playing = seat(&r.all, Who::Trainer(n as u8)).or_else(|| seat(&r.all, Who::Bot(n as u8)));
        let face = |from: Vec2, to: Vec2| (from.x - to.x).atan2(from.y - to.y);
        if let Some((b, i)) = playing {
            let b = &r.all.battles[b].1;
            let at = stand(b, i);
            r.folk[n].does = Some(match b.stage {
                Stage::Over(t) | Stage::Fall(t, _) => if t == b.tops[i].team { Does::Cheers } else { Does::Sulks },
                _ => Does::Plays,
            });
            let to = face(at, CITY.dishes[b.site as usize % SITES]);
            // (There at once: nobody waits for somebody crossing the town.)
            (r.folk[n].at, r.folk[n].yaw, r.folk[n].pace) = (at, to, 0.0);
            continue;
        }
        let near = r.all.battles.iter().map(|b| &b.1).find(|b| CITY.dishes[b.site as usize % SITES].distance(home) < 17.0);
        if let Some(b) = near {
            let c = CITY.dishes[b.site as usize % SITES];
            let k = spots.entry(b.site).or_default();
            // Between the players, around the dish.
            let a = 0.55 + *k as f32 * 0.77;
            *k += 1;
            let mut way = Vec2::from_angle(a);
            if (0..b.tops.len()).any(|i| b.place(i).dot(way) > 0.93) {
                way = Vec2::from_angle(a + 0.38);
            }
            let spot = c + way * (DISH_ROOM + 1.1 + (n % 2) as f32 * 0.7);
            r.folk[n].go(spot, face(spot, c), dt);
            r.folk[n].at = city::bump(r.folk[n].at, 0.0);
            r.folk[n].does = (r.folk[n].at.distance(spot) < 0.4 && matches!(b.stage, Stage::Fall(..) | Stage::Over(_)) && n % 3 != 0).then_some(Does::Cheers);
        } else {
            r.folk[n].does = None;
            r.folk[n].go(home, yaw, dt);
        }
    }
}

fn crates(r: &mut Town, profile: &Profile) {
    let now = city::epoch();
    if r.epoch != now || r.crates.is_empty() {
        r.epoch = now;
        r.crates = city::crates(now).iter().map(|n| (*n as u8, CITY.nooks[*n], false)).collect();
    }
    for (n, _, open) in &mut r.crates {
        *open = profile.get(&format!("crate{n}")) == now;
    }
}
