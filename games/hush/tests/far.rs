//! Two machines and the wire between them, all in one thread: a host and a guest, words
//! that take their time, come unevenly, and are sometimes lost. What is measured is what a
//! player would call glitching: being pulled back, foes that jump, life that comes back.

mod common;

use common::Bot;
use glam::Vec2;
use hush::{
    data::{foes::Kind, gear::Use, story::Who},
    sim::{
        Fx, Game, Input,
        far::{Guest, Hosting, Up, Word},
        foe::State,
        game::STEP,
        map::{Prop, Tile, toward},
        menu::{MenuInput, Page},
        save::Save,
    },
};
use oz_core::rng::Rng;
use std::collections::VecDeque;

#[derive(Clone, Copy)]
struct Wire {
    /// Seconds one way, how much that varies, and the share of words lost.
    slow: f64,
    shake: f64,
    loss: f32,
}

const GOOD: Wire = Wire { slow: 0.010, shake: 0.002, loss: 0.0 };
const HOME: Wire = Wire { slow: 0.035, shake: 0.012, loss: 0.01 };
const BAD: Wire = Wire { slow: 0.090, shake: 0.040, loss: 0.06 };

struct Pipe<T> {
    on: VecDeque<(f64, Vec<u8>)>,
    last: f64,
    bytes: usize,
    most: usize,
    of: std::marker::PhantomData<T>,
}

impl<T: serde::Serialize + serde::de::DeserializeOwned> Pipe<T> {
    fn new() -> Self {
        Self { on: VecDeque::new(), last: 0.0, bytes: 0, most: 0, of: std::marker::PhantomData }
    }
    fn put(&mut self, now: f64, wire: Wire, rng: &mut Rng, word: &T, latest: bool) {
        let bytes = bincode::serialize(word).unwrap();
        self.bytes += bytes.len();
        let mut at = now + wire.slow + f64::from(rng.range(0.0, 1.0)) * wire.shake;
        if latest {
            self.most = self.most.max(bytes.len());
            if rng.chance(wire.loss) {
                return;
            }
        } else {
            // Lost once or twice, and sent again; and in order whatever happens.
            while rng.chance(wire.loss) {
                at += wire.slow * 2.0 + 0.03;
            }
            at = at.max(self.last);
            self.last = at;
        }
        self.on.push_back((at, bytes));
    }
    fn take(&mut self, now: f64) -> Vec<T> {
        let mut out = Vec::new();
        self.on.retain(|(at, bytes)| {
            if *at <= now {
                out.push((*at, bincode::deserialize(bytes).unwrap()));
            }
            *at > now
        });
        out.sort_by(|a: &(f64, T), b| a.0.total_cmp(&b.0));
        out.into_iter().map(|(_, w)| w).collect()
    }
}

struct Table {
    host: Game,
    hosting: Hosting,
    guest: Guest,
    game: Game,
    id: u8,
    up: Pipe<Up>,
    down: Pipe<Word>,
    wire: Wire,
    rng: Rng,
    now: f64,
    heard: Vec<Fx>,
    /// Worst things seen on the guest's side.
    pulled: f32,
    jumped: f32,
    healed: f32,
    back: u32,
    was: Vec<(u32, Vec2, Vec2, f32)>,
}

fn save(name: &str, seed: u64) -> Save {
    let mut save = Save::new(name, 0, 0, seed);
    save.met.push(Who::Hesk);
    save
}

impl Table {
    fn new(wire: Wire, floor: u16) -> Self {
        let mut host = Game::new(save("HOST", 3));
        host.pages.clear();
        if floor > 0 {
            host.enter(floor);
        }
        let mut hosting = Hosting::default();
        let mine = save("GUEST", 99);
        let id = hosting.welcome(&mut host, mine.clone()).unwrap();
        let (guest, game) = Guest::new(mine, id);
        let mut t = Self {
            host, hosting, guest, game, id, up: Pipe::new(), down: Pipe::new(), wire, rng: Rng::new(4), now: 100.0, heard: Vec::new(), pulled: 0.0, jumped: 0.0, healed: 0.0, back: 0, was: Vec::new(),
        };
        for _ in 0..60 {
            t.step(&Input::default(), &Input::default());
        }
        assert!(t.guest.ready && t.game.floor.number == floor && t.game.others.len() == 1);
        (t.pulled, t.jumped, t.healed, t.back) = (0.0, 0.0, 0.0, 0);
        t
    }

    fn step(&mut self, host: &Input, guest: &Input) {
        self.now += f64::from(STEP);
        let now = self.now;
        // The guest's clock is not the host's.
        let theirs = now * 1.0002 + 5000.0;
        self.hosting.before(&mut self.host, now);
        for word in self.up.take(now) {
            self.hosting.hear(&mut self.host, self.id, word, now);
        }
        self.host.step(host);
        for (_, word, latest) in self.hosting.after(&mut self.host) {
            self.down.put(now, self.wire, &mut self.rng, &word, latest);
        }
        self.host.fx.clear();

        for word in self.down.take(now) {
            self.guest.hear(word, theirs);
        }
        let from = self.game.body.at;
        self.guest.step(&mut self.game, guest, theirs);
        for (word, latest) in self.guest.said() {
            self.up.put(now, self.wire, &mut self.rng, &word, latest);
        }
        // A guardian's doors take everyone in with them, and say so.
        let entered = self.game.fx.iter().any(|f| matches!(f, Fx::Enter) || matches!(f, Fx::Note(n) if n.contains("ON THE INSIDE OF IT")));
        self.heard.append(&mut self.game.fx);
        if !entered {
            if self.game.body.at.distance(from) > 0.22 && std::env::var_os("SAY").is_some() {
                println!("moved {:.3} doing {:?}, near {:?}", self.game.body.at.distance(from), self.game.body.now, self.game.foes.iter().map(|f| (f.kind, f.at.distance(from), f.at.distance(self.game.body.at), f.state)).min_by(|a, b| a.1.total_cmp(&b.1)));
            }
            // A long lunge is their own doing.
            let own = if matches!(self.game.body.now, hush::sim::hero::Do::Strike { .. }) { (self.game.body.pace.length() * STEP - 0.2).max(0.0) } else { 0.0 };
            self.pulled = self.pulled.max(self.game.body.at.distance(from) - own);
        }
        let mut was = Vec::new();
        for f in &self.game.foes {
            let mut pace = Vec2::ZERO;
            if let Some((_, at, before, life)) = self.was.iter().find(|w| w.0 == f.id).filter(|_| !entered) {
                pace = f.at - *at;
                if !matches!(f.state, State::Under { .. } | State::Hunt) || !f.kind.can(hush::data::foes::Able::Blinks) {
                    if pace.length() > self.jumped && std::env::var_os("SAY").is_some() {
                        println!("{:?} moved {:.3} in {:?} at {:.2}", f.kind, pace.length(), f.state, now - 100.0);
                    }
                    self.jumped = self.jumped.max(pace.length());
                }
                // Forward, back: a judder.
                self.back += u32::from(pace.dot(*before) < 0.0 && pace.length() > 0.03 && before.length() > 0.03);
                if f.alive() && !f.risen {
                    self.healed = self.healed.max((f.life - life) / f.max);
                }
            }
            was.push((f.id, f.at, pace, f.life));
        }
        self.was = was;
    }

    fn wait(&mut self, secs: f32) {
        for _ in 0..(secs * 60.0) as u32 {
            self.step(&Input::default(), &Input::default());
        }
    }

    /// Both sides have the same idea of the guest's things.
    fn agree(&mut self) {
        self.wait(1.5);
        let theirs = &self.host.others[0].save;
        let mine = &self.game.save;
        assert_eq!((theirs.level, theirs.lesson, theirs.points, theirs.gold), (mine.level, mine.lesson, mine.points, mine.gold));
        assert_eq!((&theirs.uses, theirs.pack.len(), &theirs.spells), (&mine.uses, mine.pack.len(), &mine.spells));
        assert_eq!(self.host.floor.tiles, self.game.floor.tiles);
        assert_eq!(self.host.floor.props, self.game.floor.props);
    }
}

fn find(game: &Game, f: impl Fn(Prop) -> bool) -> (usize, Vec2) {
    let i = game.floor.find(f).unwrap();
    (i, game.floor.props[i].at)
}

/// One foe, awake, before the guest.
fn arena(wire: Wire, kind: Kind, level: f32) -> (Table, u32) {
    let mut t = Table::new(wire, 1);
    t.host.foes.clear();
    let (at, way) = (t.game.body.at, t.game.body.ahead());
    let mut to = at + way * 4.0;
    if !t.host.floor.sees(at, to) {
        to = at + way * 2.0;
    }
    let id = t.host.add_foe(kind, to, level);
    t.host.foes[0].wake();
    t.host.body.at = at - way * 3.0;
    (t, id)
}

#[test]
fn nothing_glitches_in_a_fight_over_any_wire() {
    for (name, wire) in [("good", GOOD), ("home", HOME), ("bad", BAD)] {
        for kind in [Kind::Rattlebone, Kind::CogHound, Kind::Shellguard, Kind::BoneArcher] {
            let (mut t, id) = arena(wire, kind, 2.0);
            let mut bot = Bot { dodge: Some(0.15), blows: 0, hurt: 0 };
            let mut secs = 0.0;
            while secs < 60.0 && t.host.foes.iter().any(|f| f.id == id && f.alive()) {
                let to = t.game.foes.iter().find(|f| f.id == id).map_or(t.game.body.at, |f| f.at);
                let ask = bot.ask(&mut t.game, to, true);
                t.step(&Input::default(), &ask);
                secs += STEP;
            }
            let share = t.game.body.life / t.game.body.max_life;
            println!("{name} {kind:?}: {secs:.1} s, life left {share:.2}, moved {:.3}, foe moved {:.3}, foe healed {:.3}, turned back {}, {:.0} B/s down, {:.0} up, snap {}", t.pulled, t.jumped, t.healed, t.back, t.down.bytes as f32 / (secs + 2.0), t.up.bytes as f32 / (secs + 2.0), t.down.most);
            assert!(secs < 60.0, "{kind:?} was never beaten");
            assert!(share > 0.3, "{kind:?} was unfair: {share}");
            // A dodge is 12.5 m/s; nothing else is faster.
            assert!(t.pulled < 0.23, "pulled about by {}", t.pulled);
            // The longest leap there is goes 3 m in 0.18 s.
            assert!(t.jumped < 0.36, "{kind:?} jumped {}", t.jumped);
            assert!(t.healed < 0.02, "{kind:?} got life back: {}", t.healed);
            assert!((t.back as f32) < secs * 1.0 + 3.0, "{kind:?} juddered {} times", t.back);
            assert!(t.host.others[0].save.felled.iter().any(|(k, _)| *k == kind));
            t.agree();
        }
    }
}

#[test]
fn a_dodge_that_was_in_time_here_is_in_time() {
    // The worst wire there is: what counts is what the guest saw.
    let (mut t, _) = arena(BAD, Kind::Rattlebone, 2.0);
    let (mut late, mut clean) = (0, 0);
    let life = t.game.body.life;
    for _ in 0..60 * 40 {
        let foe = t.game.foes.iter().find(|f| f.awake()).map(|f| (f.at, f.omen().map(|(_, _, left)| left)));
        let mut ask = Input { yaw: t.game.body.yaw, ..Input::default() };
        if let Some((at, omen)) = foe {
            ask.yaw = toward(at - t.game.body.at);
            if at.distance(t.game.body.at) > 1.6 {
                ask.walk = Vec2::Y;
            }
            if omen.is_some_and(|left| left < 0.10 && left > 0.0) && t.game.body.breath > 1.0 {
                (ask.dodge, ask.walk) = (true, Vec2::X);
                late += 1;
            }
        }
        t.step(&Input::default(), &ask);
        clean += t.heard.drain(..).filter(|fx| matches!(fx, Fx::Sound(hush::sim::Snd::Clean, None))).count();
    }
    println!("{late} asked, {clean} clean");
    assert!(clean >= 5);
    assert!(t.game.body.life >= life * 0.99, "hit through a dodge that was in time");
}

#[test]
fn what_a_guest_does_to_the_world_is_done() {
    for wire in [GOOD, BAD] {
        let mut t = Table::new(wire, 1);
        t.host.foes.clear();
        // Every chest, urn and door they come to.
        let mut opened = 0;
        for i in 0..t.game.floor.props.len() {
            let p = t.game.floor.props[i];
            if !matches!(p.prop, Prop::Chest { .. } | Prop::Spring | Prop::Tablet(..)) || opened > 8 {
                continue;
            }
            t.game.body.at = p.at + Vec2::new(0.0, 0.9);
            if !t.game.floor.tile_at(t.game.body.at).walks() {
                continue;
            }
            t.wait(0.4);
            t.step(&Input::default(), &Input { yaw: 0.0, act: true, ..Input::default() });
            t.wait(1.5);
            assert!(t.game.pages.len() <= 1);
            t.game.pages.clear();
            assert!(t.host.floor.props[i].used || matches!(p.prop, Prop::Tablet(..)), "{:?}", p.prop);
            opened += 1;
        }
        assert!(opened > 2);
        assert!(t.game.save.gold > 40 && t.game.drops.iter().all(|d| d.whose == t.id));
        assert!(t.host.drops.iter().all(|d| d.whose == 0) && !t.host.drops.is_empty(), "the host finds their own");
        let door = (0..t.game.floor.tiles.len()).find(|i| t.game.floor.tiles[*i] == Tile::Door).unwrap() as i32;
        let cell = glam::IVec2::new(door % t.game.floor.w, door / t.game.floor.w);
        let side = hush::sim::map::AROUND.into_iter().find(|a| t.game.floor.tile(cell + *a).walks()).unwrap();
        t.game.body.at = hush::sim::map::Floor::middle(cell + side);
        t.wait(0.4);
        let yaw = toward(-side.as_vec2());
        t.step(&Input::default(), &Input { yaw, act: true, ..Input::default() });
        assert_eq!(t.game.floor.tile(cell), Tile::Open, "a door opens at once");
        t.agree();
        assert_eq!(t.game.floor.tile(cell), Tile::Open);
        // Down together: called first, and then gone. (Nobody comes to this stair.)
        t.host.dread.stand = hush::sim::dread::Stand::Won;
        t.wait(0.4);
        assert_eq!(t.game.dread.stand, t.host.dread.stand);
        let (_, stair) = find(&t.game, |p| p == Prop::Down);
        t.game.body.at = stair + Vec2::new(0.0, 0.9);
        t.wait(0.5);
        let yaw = toward(stair - t.game.body.at);
        t.step(&Input::default(), &Input { yaw, act: true, ..Input::default() });
        t.wait(0.6);
        assert!(t.host.call.is_some() && t.game.floor.number == 1, "the host is called");
        t.host.body.at = stair + Vec2::new(0.5, 0.9);
        t.wait(0.3);
        t.step(&Input::default(), &Input { yaw, act: true, ..Input::default() });
        t.wait(0.8);
        assert!(t.game.floor.number == 2 && t.host.floor.number == 2);
        t.host.foes.clear();
        t.agree();
    }
}

#[test]
fn a_guest_shops_talks_and_keeps_their_own_story() {
    let mut t = Table::new(HOME, 0);
    t.game.save.gold = 500;
    t.wait(1.0);
    t.game.open(Page::Shop { who: Who::Ness, selling: false });
    let had = t.game.save.count(Use::Bread);
    let accept = Input { menu: MenuInput { accept: true, ..MenuInput::default() }, ..Input::default() };
    t.step(&Input::default(), &accept);
    assert_eq!(t.game.save.count(Use::Bread), had + 1, "a shop answers at once");
    t.game.pages.clear();
    let quests = t.host.save.errands.len();
    // Someone who has something to ask.
    let giver = Who::Ness;
    t.host.save.deepest = 27;
    t.wait(0.6);
    if !t.host.offers(giver).is_empty() {
        t.game.open(Page::Talk(giver));
        t.step(&Input::default(), &accept);
        t.wait(0.5);
        assert_eq!(t.host.save.errands.len(), quests + 1);
    }
    assert_eq!(t.game.save.errands, t.host.save.errands, "the story is the host's");
    let kept = t.guest.save(&t.game);
    assert!(kept.errands.len() <= 1 && kept.seed == 99 && kept.deepest == 0, "and their own is as it was");
    assert_eq!(kept.gold, t.game.save.gold);
    t.game.pages.clear();
    t.agree();
}

#[test]
fn the_fallen_are_got_up_and_when_all_fall_all_are_carried_home() {
    let mut t = Table::new(BAD, 1);
    t.host.foes.clear();
    t.host.body.at = t.game.body.at + Vec2::new(0.3, 0.0);
    t.game.body.life = 0.0;
    t.wait(0.6);
    assert!(t.game.down.is_some() && t.host.others[0].down.is_some());
    let help = Input { act_held: true, ..Input::default() };
    for _ in 0..60 * 3 {
        t.step(&help, &Input::default());
    }
    assert!(t.game.down.is_none() && t.host.others[0].down.is_none() && t.game.body.life > 10.0, "nobody got them up");
    // The other way about.
    t.host.body.life = 0.0;
    t.wait(0.6);
    assert!(t.host.down.is_some() && t.game.others[0].down.is_some());
    for _ in 0..60 * 3 {
        t.step(&Input::default(), &help);
    }
    assert!(t.host.down.is_none(), "the guest cannot get the host up");
    t.game.save.gold = 400;
    t.wait(1.0);
    (t.host.body.life, t.game.body.life) = (0.0, 0.0);
    t.wait(5.0);
    assert!(t.game.save.gold < 400, "a fall costs a guest something too");
    assert!(t.host.in_town() && t.game.in_town() && t.game.down.is_none() && t.game.body.life > 10.0);
    assert!(t.game.paused(), "someone says how they got there");
    // What the fall cost is the same on both sides.
    t.agree();
}

#[test]
fn a_whole_floor_together() {
    let floors: u32 = (1..=4).map(|seed| floors_together(Table::new(HOME, seed))).sum();
    assert!(floors > 0, "neither of them ever got anywhere");
}

/// How many floors two of them get down.
fn floors_together(mut t: Table) -> u32 {
    let mut floors = 0;
    // How the line holds is what is asked here, not how good they are at it.
    (t.host.rules.harm, t.game.rules.harm) = (0.4, 0.4);
    // Both walk to the stair and fight what is on the way.
    let mut bots = [Bot { dodge: Some(0.15), blows: 0, hurt: 0 }, Bot { dodge: Some(0.15), blows: 0, hurt: 0 }];
    for _ in 0..3 {
        let on = t.host.floor.number;
        if on == 0 {
            break;
        }
        for prop in [Prop::Lever, Prop::Down] {
            let Some(i) = t.host.floor.find(|p| p == prop) else { continue };
            let to = t.host.floor.props[i].at;
            for _ in 0..60 * 200 {
                if t.host.floor.number != on || prop == Prop::Lever && t.host.floor.props[i].used {
                    break;
                }
                let mut a = bots[0].ask(&mut t.host, to, true);
                let mut b = bots[1].ask(&mut t.game, to, true);
                for (game, ask) in [(&t.host, &mut a), (&t.game, &mut b)] {
                    if game.body.at.distance(to) < 1.9 && !game.paused() && (prop == Prop::Lever || game.dread.stand == hush::sim::dread::Stand::Won) {
                        (ask.act, ask.yaw, ask.walk) = (true, toward(to - game.body.at), Vec2::ZERO);
                    }
                }
                t.step(&a, &b);
            }
        }
        t.wait(1.0);
        floors += u32::from(t.host.floor.number > on);
        assert_eq!(t.host.floor.number, t.game.floor.number);
    }
    println!("{floors} floors; pulled {:.3}, foes jumped {:.3}, turned back {}, life back {:.3}; {} B down in {:.0} s, biggest {}", t.pulled, t.jumped, t.back, t.healed, t.down.bytes, t.now - 100.0, t.down.most);
    assert!(t.pulled < 0.23 && t.healed < 0.05);
    assert!(t.down.most < 6000);
    floors
}

/// Chooses the line of the page on friends that says this.
fn on_friends(game: &mut Game, says: &str) {
    game.pages.clear();
    game.open(Page::Party);
    let at = game.view().unwrap().rows.iter().position(|r| r.text.contains(says)).unwrap();
    game.pages.last_mut().unwrap().at = at;
}

#[test]
fn friends_give_point_and_go_to_each_other() {
    for wire in [GOOD, BAD] {
        let mut t = Table::new(wire, 1);
        t.host.foes.clear();
        let accept = Input { menu: MenuInput { accept: true, ..MenuInput::default() }, ..Input::default() };
        let still = Input::default();
        t.wait(5.0);
        // From the guest to the host: a purse, and then a thing.
        t.game.save.gold = 120;
        t.game.save.gain(hush::data::gear::What::Charm(4), 0, Vec::new(), None);
        t.wait(1.0);
        let (gold, things, mine) = (t.host.save.gold, t.host.save.pack.len(), t.game.save.pack.len());
        on_friends(&mut t.game, "GIVE HOST");
        t.step(&still, &accept);
        assert_eq!(t.game.pages.last().unwrap().page, Page::Give(0));
        t.step(&still, &accept);
        t.game.pages.last_mut().unwrap().at = 1;
        t.step(&still, &accept);
        t.wait(3.0);
        assert_eq!((t.game.save.gold, t.host.save.gold), (70, gold + 50));
        assert_eq!((t.game.save.pack.len(), t.host.save.pack.len()), (mine - 1, things + 1));
        // And back.
        on_friends(&mut t.host, "GIVE GUEST");
        t.step(&accept, &still);
        t.step(&accept, &still);
        t.host.pages.clear();
        // It waits on the floor while they are still in their pack.
        t.wait(1.0);
        assert_eq!(t.game.save.gold, 70);
        t.game.pages.clear();
        t.wait(3.0);
        assert_eq!((t.game.save.gold, t.host.save.gold), (120, gold));
        t.agree();
        // Both see what either points at.
        t.heard.clear();
        t.step(&still, &Input { ping: true, ..still });
        t.step(&Input { ping: true, ..still }, &still);
        t.wait(1.5);
        let whose: Vec<u8> = t.heard.iter().filter_map(|f| if let Fx::Ping { who, .. } = f { Some(*who) } else { None }).collect();
        assert!(whose.contains(&0) && whose.contains(&t.id), "{whose:?}");
        // Far apart, and then together.
        let (_, stair) = find(&t.game, |p| p == Prop::Down);
        t.host.body.at = stair + Vec2::new(0.0, 0.9);
        t.wait(1.0);
        assert!(t.game.body.at.distance(t.host.body.at) > 8.0);
        on_friends(&mut t.game, "GO TO HOST");
        t.step(&still, &accept);
        assert!(t.game.pages.is_empty() && t.game.body.at.distance(t.host.body.at) < 3.0);
        t.wait(1.0);
        assert!(t.game.body.at.distance(t.host.body.at) < 3.0 && t.host.others[0].body.at.distance(t.game.body.at) < 0.5, "they stay there");
    }
}

#[test]
fn a_trade_is_what_both_agreed_to_and_nothing_else() {
    for wire in [HOME, GOOD, BAD] {
        let mut t = Table::new(wire, 1);
        t.host.foes.clear();
        let accept = Input { menu: MenuInput { accept: true, ..MenuInput::default() }, ..Input::default() };
        let still = Input::default();
        t.game.save.gold = 200;
        t.game.save.gain(hush::data::gear::What::Charm(4), 0, Vec::new(), None);
        t.host.save.gain(hush::data::gear::What::Charm(6), 0, Vec::new(), None);
        t.wait(1.5);
        let (gold, mine, theirs) = (t.host.save.gold, t.game.save.pack.len(), t.host.save.pack.len());
        let has = |g: &Game, c: u8| g.save.pack.iter().filter(|t| t.what == hush::data::gear::What::Charm(c)).count();
        let pick = |g: &mut Game, says: &str| {
            let at = g.view().unwrap().rows.iter().position(|r| r.text.contains(says)).unwrap_or_else(|| panic!("no {says}"));
            g.pages.last_mut().unwrap().at = at;
        };
        let last = |g: &mut Game| {
            let n = g.view().unwrap().rows.len();
            g.pages.last_mut().unwrap().at = n - 1;
        };
        let charm = |g: &Game, c: u8| g.save.pack.iter().find(|t| t.what == hush::data::gear::What::Charm(c)).unwrap().name();
        let (a, b) = (charm(&t.game, 4), charm(&t.host, 6));
        // The guest asks; the host opens their pack and is at the table.
        on_friends(&mut t.game, "TRADE WITH HOST");
        t.step(&still, &accept);
        t.wait(1.0);
        assert_eq!(t.host.asked(), Some(t.id));
        t.step(&Input { pack: true, ..still }, &still);
        assert_eq!(t.host.pages.last().unwrap().page, Page::Trade(t.id));
        t.wait(1.0);
        pick(&mut t.game, &a);
        t.step(&still, &accept);
        pick(&mut t.host, &b);
        let at = t.host.pages.last().unwrap().at;
        t.wait(1.0);
        assert_eq!(t.host.pages.last().unwrap().at, at + 1, "still on their own thing");
        t.step(&accept, &still);
        t.wait(1.0);
        // The host agrees; then the guest changes their mind about the gold, and it has to be agreed again.
        t.host.pages.last_mut().unwrap().at = 0;
        t.step(&accept, &still);
        t.wait(1.0);
        assert!(t.game.trade_of(t.id).unwrap().1.agreed);
        pick(&mut t.game, "GOLD OF YOURS");
        t.step(&still, &accept);
        t.wait(1.0);
        assert!(!t.host.trade_of(0).unwrap().0.agreed);
        t.game.pages.last_mut().unwrap().at = 0;
        t.step(&still, &accept);
        t.wait(1.0);
        assert_eq!((has(&t.game, 4), has(&t.host, 6), t.game.save.gold), (1, 1, 200), "nothing yet");
        t.host.pages.last_mut().unwrap().at = 0;
        t.step(&accept, &still);
        t.wait(3.5);
        assert!(t.game.pages.is_empty() && t.host.pages.is_empty() && t.game.trades.is_empty() && t.host.trades.is_empty());
        assert_eq!((has(&t.game, 4), has(&t.game, 6), has(&t.host, 4), has(&t.host, 6)), (0, 1, 1, 0));
        assert_eq!((t.game.save.gold, t.host.save.gold), (150, gold + 50));
        assert_eq!((t.game.save.pack.len(), t.host.save.pack.len()), (mine, theirs));
        t.agree();
        // One who leaves takes everything back, and the other's page shuts.
        on_friends(&mut t.host, "TRADE WITH GUEST");
        t.step(&accept, &still);
        t.wait(1.0);
        t.step(&still, &Input { pack: true, ..still });
        t.wait(1.0);
        last(&mut t.game);
        t.step(&still, &accept);
        t.game.pages.clear();
        t.wait(1.5);
        assert!(t.host.trades.is_empty() && t.host.pages.iter().all(|p| p.page != Page::Trade(t.id)));
        assert_eq!(t.game.save.pack.len(), mine);
        t.agree();
    }
}

/// Something is put down by one and taken up by the other, forge's work and all; and the whole
/// party goes up, comes down again, and stands where it stood.
#[test]
fn things_lie_where_they_are_put_and_a_place_is_kept_for_everyone() {
    use hush::data::gear::{Slot, Trait, What};
    for wire in [GOOD, BAD] {
        let mut t = Table::new(wire, 3);
        let still = Input::default();
        let act = Input { act: true, ..still };
        t.wait(4.0);
        t.host.foes.iter_mut().for_each(|f| f.at += Vec2::splat(0.0));
        t.host.foes.retain(|f| f.at.distance(t.host.body.at) > 25.0);
        t.wait(2.0);
        // The guest puts a cap down.
        let id = t.game.save.gain(What::Worn(Slot::Cap), 3, vec![Trait(12)], None);
        t.game.save.pack.iter_mut().find(|t| t.id == id).unwrap().plus = 2;
        let (mine, theirs) = (t.game.save.pack.len(), t.host.save.pack.len());
        assert!(t.game.put_down(id));
        assert!(!t.game.put_down(t.game.save.hands[0].unwrap()), "what is in the hand stays there");
        t.wait(2.0);
        assert_eq!(t.game.save.pack.len(), mine - 1);
        assert_eq!((t.host.floor.left.len(), t.game.floor.left.len()), (1, 1));
        let (_, at) = find(&t.host, |p| matches!(p, Prop::Left(_)));
        assert_eq!(find(&t.game, |p| matches!(p, Prop::Left(_))).1, at);
        // The host takes it up.
        t.host.body.at = at + Vec2::new(0.0, 0.5);
        t.host.body.yaw = toward(Vec2::new(0.0, -1.0));
        t.step(&Input { yaw: t.host.body.yaw, ..act }, &still);
        t.wait(2.0);
        assert_eq!(t.host.save.pack.len(), theirs + 1);
        let got = t.host.save.pack.last().unwrap();
        assert_eq!((got.what, got.tier, got.plus, got.traits.len()), (What::Worn(Slot::Cap), 3, 2, 1));
        assert!(t.host.floor.props.iter().all(|p| !matches!(p.prop, Prop::Left(_)) || p.used));

        // Up, asked for by the guest, and down again.
        t.wait(3.0);
        let floor = t.host.floor.clone();
        let (foes, seen) = (t.host.foes.len(), t.host.seen.iter().filter(|s| **s).count());
        let (host, guest) = (t.host.body.at, t.game.body.at);
        assert_eq!(t.game.stays(), None);
        t.game.climb();
        t.wait(4.0);
        assert!(t.host.in_town() && t.game.in_town());
        assert_eq!((t.host.kept, t.game.kept), (Some(3), Some(3)));
        t.game.pages.clear();
        t.host.sleep();
        // Whatever is put down in the town is still there after.
        let id = t.host.save.gain(What::Charm(4), 0, Vec::new(), None);
        t.host.put_down(id);
        let well = find(&t.host, |p| p == Prop::Well).1;
        t.host.body.at = well + Vec2::new(0.0, 1.6);
        t.host.pages.clear();
        t.game.body.at = well + Vec2::new(1.2, 1.6);
        t.wait(2.0);
        t.host.go_back();
        t.wait(4.0);
        assert_eq!((t.host.floor.number, t.game.floor.number), (3, 3));
        assert!(t.host.floor.tiles == floor.tiles && t.host.floor.props == floor.props && t.game.floor.props == floor.props, "it is the same floor");
        assert_eq!(t.host.foes.len(), foes);
        assert!(t.host.seen.iter().filter(|s| **s).count() >= seen);
        assert!(t.host.body.at.distance(host) < 0.5 && t.game.body.at.distance(guest) < 1.0, "{} {}", t.host.body.at.distance(host), t.game.body.at.distance(guest));
        assert_eq!((t.host.kept, t.game.kept), (None, None));
        assert!(t.host.foes.iter().filter(|f| f.alive()).all(|f| f.at.distance(t.host.body.at) > 4.0));
        t.host.go_home();
        t.wait(2.0);
        assert!(t.host.floor.props.iter().any(|p| matches!(p.prop, Prop::Left(_)) && !p.used));
        // Going somewhere else lets go of it.
        t.host.enter(1);
        assert_eq!(t.host.kept, None);
    }
}

#[test]
fn a_door_in_the_air_is_for_everyone_up_and_back() {
    use hush::data::gear::Use;
    for wire in [GOOD, BAD] {
        let mut t = Table::new(wire, 3);
        let still = Input::default();
        t.wait(4.0);
        t.host.foes.retain(|f| f.at.distance(t.host.body.at) > 25.0);
        t.wait(1.0);
        t.game.save.uses[Use::Portal as usize] = 0;
        t.game.save.stock(Use::Portal, 2);
        t.wait(2.0);
        t.game.swallow(Use::Portal);
        t.wait(3.0);
        assert_eq!(t.game.save.count(Use::Portal), 1, "one was read");
        let (_, at) = find(&t.host, |p| p == Prop::Portal);
        assert_eq!(find(&t.game, |p| p == Prop::Portal).1, at);
        // There is one: another would be wasted.
        t.game.swallow(Use::Portal);
        t.wait(2.0);
        assert_eq!(t.game.save.count(Use::Portal), 1);
        // The host steps through what the guest opened.
        t.host.body.at = at + Vec2::new(0.0, 0.7);
        t.host.body.yaw = toward(Vec2::new(0.0, -1.0));
        let host = t.host.body.at;
        t.step(&Input { yaw: t.host.body.yaw, act: true, ..still }, &still);
        t.wait(4.0);
        assert!(t.host.in_town() && t.game.in_town(), "{} {}", t.host.floor.number, t.game.floor.number);
        t.host.pages.clear();
        t.game.pages.clear();
        let (_, there) = find(&t.game, |p| p == Prop::Portal);
        // And the guest goes back down by it, with everyone.
        t.host.body.at = there + Vec2::new(0.8, 0.8);
        t.game.body.at = there + Vec2::new(0.0, 0.7);
        t.game.body.yaw = toward(Vec2::new(0.0, -1.0));
        t.wait(1.0);
        t.step(&still, &Input { yaw: toward(Vec2::new(0.0, -1.0)), act: true, ..still });
        t.wait(4.0);
        assert_eq!((t.host.floor.number, t.game.floor.number), (3, 3));
        assert!(t.host.body.at.distance(host) < 1.0);
        assert!(t.game.floor.find(|p| p == Prop::Portal).is_none(), "it shut behind them");
    }
}

#[test]
fn a_mark_on_the_map_is_seen_by_everyone_until_it_is_taken_away() {
    for wire in [GOOD, BAD] {
        let mut t = Table::new(wire, 1);
        t.host.foes.clear();
        t.wait(1.0);
        let (host, guest) = (t.host.me, t.game.me);
        // Far enough off that nobody is there yet: that would take it away.
        let (theirs, ours) = (t.host.body.at + Vec2::X * 9.0, t.game.body.at + Vec2::X * 9.0 + Vec2::Y);
        t.host.set_flag(Some(theirs));
        t.game.set_flag(Some(ours));
        t.wait(2.0);
        for game in [&t.host, &t.game] {
            let of = |who: u8| game.flags.iter().find(|f| f.by == who).map(|f| f.at);
            assert!(of(host).is_some_and(|at| at.distance(theirs) < 0.1), "the host's is not where it was put");
            assert!(of(guest).is_some_and(|at| at.distance(ours) < 0.1), "the guest's is not where it was put");
        }
        t.game.set_flag(None);
        t.wait(2.0);
        for game in [&t.host, &t.game] {
            assert!(game.flags.iter().all(|f| f.by == host) && game.flags.len() == 1, "it is still there");
        }
    }
}
