//! The arcade machines: standing at one, alone or two together, and what is on their screens.
//! The games themselves are in `cabinet`. Whoever came first runs the game and tells everybody
//! else how it stands a few times a second; in between, everyone's copy goes on by itself.

use crate::{
    cabinet::{self, BALL, BAT, BAT_WIDE, Cab, Crossing, DT, FIELD, FIRE, FLIPPERS, FLOOR, HIGH, Heard, Kind, LANES, PEGS, Play, Stage, TARGETS, TOP, Tanks, WALLS, WIDE, What, flipper, tint},
    computer::name_of,
    hands::Me,
    ink::{Canvas, Side, hash, hex},
    menu::Menu,
    reach,
    session::Session,
    shared::Say,
    show::wheel,
    sound::{Fx, Sound},
    studio::{Id, Op},
};
use bevy::prelude::*;
use std::collections::HashMap;

/// The picture on each machine, in points.
pub const SCREEN: Vec2 = Vec2::new(400.0, 320.0);
pub const PLAYFIELD: Vec2 = Vec2::new(320.0, 608.0);

/// How often the others are told, and how long a key counts at least: a short tap must not get
/// lost between two pictures.
const TELL: f32 = 1.0 / 12.0;
const HOLD: f32 = 0.07;

pub fn is_arcade(key: &str) -> bool {
    matches!(key, "arcade" | "arcade_duo" | "arcade_table" | "pinball")
}

/// This player's own copy of a machine.
#[derive(Default)]
struct Live {
    cab: Cab,
    rev: u32,
    behind: f32,
    told: f32,
    /// What was last told, for changes that cannot wait.
    said: (Stage, Kind, u8),
}

#[derive(Resource, Default)]
pub struct Arcade {
    visit: u32,
    live: HashMap<Id, Live>,
    /// Somebody plays with the arrow keys beside this player.
    pair: bool,
    bits: u8,
    held: [f32; 5],
}

/// What one player sees of a machine beside the game itself.
#[derive(Default)]
pub struct Eyes {
    pub names: Vec<String>,
    pub seat: Option<usize>,
    pub pair: bool,
    pub pad: bool,
    pub best: String,
}

/// The best score of a game, and who has it, from what is written on a machine.
fn best(words: &str, game: Kind) -> Option<(&str, u32)> {
    let rest = words.lines().find_map(|l| l.strip_prefix(game.name()))?.trim();
    let (name, score) = rest.rsplit_once(' ')?;
    Some((name, score.parse().ok()?))
}

fn with_best(words: &str, game: Kind, name: &str, score: u32) -> String {
    let mut all: Vec<String> = words.lines().filter(|l| !l.starts_with(game.name()) && !l.trim().is_empty()).map(String::from).collect();
    all.push(format!("{} {name} {score}", game.name()));
    all.join("\n")
}

/// Steps back from a machine.
pub fn leave(me: &mut Me, session: &mut Session, sound: &mut Sound) {
    if let Some(id) = me.arcade.take() {
        session.act(Op::At { id, say: Say::Leave(session.me) }, sound);
    }
}

pub fn play(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, mut arcade: ResMut<Arcade>, mut me: ResMut<Me>, menu: Res<Menu>, mut session: ResMut<Session>, mut sound: ResMut<Sound>) {
    use KeyCode::*;
    let (arcade, session, sound) = (&mut *arcade, &mut *session, &mut *sound);
    let dt = time.delta_secs().min(0.1);
    if me.arcade.is_some_and(|id| session.studio.things.get(&id).is_none_or(|t| t.shared.is_none())) {
        me.arcade = None;
    }
    // This player's hands.
    let mut bits = [0u8; 2];
    if me.arcade.is_some() && !menu.busy() {
        let read = |k: [KeyCode; 5]| k.iter().enumerate().map(|(n, k)| (keys.pressed(*k) as u8) << n).sum::<u8>();
        let (left, arrows) = (read([KeyW, KeyS, KeyA, KeyD, Space]), read([ArrowUp, ArrowDown, ArrowLeft, ArrowRight, Enter]));
        bits = if arcade.pair { [left, arrows] } else { [left | arrows & !FIRE, 0] };
        for n in 0..5 {
            arcade.held[n] = if bits[0] & 1 << n != 0 { HOLD.max(arcade.held[n]) } else { arcade.held[n] - dt };
            if arcade.held[n] > 0.0 { bits[0] |= 1 << n }
        }
    } else {
        arcade.held = [0.0; 5];
    }

    let all: Vec<(Id, u32, Vec<u8>)> = session.studio.things.iter().filter_map(|(id, t)| { let s = t.shared.as_ref()?; s.arcade()?; Some((*id, s.rev, s.queue.clone())) }).collect();
    if arcade.visit != session.visit {
        *arcade = Arcade { visit: session.visit, ..default() };
    }
    arcade.live.retain(|id, _| all.iter().any(|a| a.0 == *id));
    for (id, rev, queue) in all {
        let seat = queue.iter().position(|w| *w == session.me);
        let here = me.arcade == Some(id);
        let runs = seat == Some(0) && here;
        if here && queue.len() > 1 { arcade.pair = false }
        let Some((news, far)) = session.studio.things.get(&id).and_then(|t| t.shared.as_ref()).and_then(|s| s.arcade()).map(|(c, h)| (c, *h)) else { continue };
        let fresh = !arcade.live.contains_key(&id);
        let live = arcade.live.entry(id).or_default();
        if fresh || live.rev != rev {
            live.rev = rev;
            if fresh || !runs {
                live.cab.put_right(news, seat.filter(|_| here));
            }
        }
        if queue.is_empty() {
            live.cab.t += dt;
            continue;
        }
        let mut hands = far;
        if let Some(n) = seat.filter(|n| *n < 2 && here) {
            hands[n] = bits[0];
            if arcade.bits != bits[0] {
                arcade.bits = bits[0];
                session.act(Op::At { id, say: Say::Hands { seat: n as u8, bits: bits[0] } }, sound);
            }
        }
        if runs {
            if queue.len() == 1 {
                if !arcade.pair && keys.just_pressed(Enter) && !menu.busy() && live.cab.stage != Stage::Play {
                    arcade.pair = true;
                    session.notes.push("PLAYER 2: ARROW KEYS AND ENTER".into());
                    sound.fx(Fx::Coin, None, 0.6);
                    bits[1] = 0;
                }
                hands[1] = bits[1];
            }
            let people = if arcade.pair { 2 } else { queue.len().min(2) as u8 };
            // (Who comes in the middle of a game plays in the next one; who leaves is missed at once.)
            if live.cab.stage != Stage::Play || people < live.cab.players {
                live.cab.players = people;
            }
        }
        let was = live.cab.stage;
        let mut heard: Vec<Heard> = Vec::new();
        live.behind += dt;
        while live.behind >= DT {
            live.behind -= DT;
            for h in live.cab.step(hands) {
                if !heard.contains(&h) { heard.push(h) }
            }
        }
        let at = reach::place(&session.studio, id).map(|p| p.translation + Vec3::Y);
        for h in heard {
            let (fx, loud) = match h { Heard::Shot => (Fx::Tick, 0.22), Heard::Hit => (Fx::Pop, 0.28), Heard::Note => (Fx::Coin, 0.45), Heard::Crash => (Fx::PlugOut, 0.7), Heard::Blip => (Fx::Click, 0.22), Heard::Win => (Fx::Coin, 0.9) };
            sound.fx(fx, at, if here { loud } else { loud * 0.6 });
            if here && matches!(h, Heard::Crash | Heard::Win) { sound.felt = sound.felt.max(0.7) }
        }
        if !runs {
            continue;
        }
        let cab = live.cab.clone();
        if was == Stage::Play && cab.stage == Stage::Over && !cab.game.duel() {
            for n in 0..cab.players as usize {
                let words = session.studio.things.get(&id).map(|t| t.words.clone()).unwrap_or_default();
                let name = queue.get(n).map_or("PLAYER 2".into(), |w| name_of(session, *w));
                if cab.score[n] > 0 && best(&words, cab.game).is_none_or(|b| cab.score[n] > b.1) {
                    session.act(Op::Write { id, words: with_best(&words, cab.game, &name, cab.score[n]) }, sound);
                    session.say(&format!("{} AT {}: THE BEST SO FAR", cab.score[n], cab.game.name()));
                }
            }
        }
        live.told -= dt;
        let said = (cab.stage, cab.game, cab.players);
        if live.said != said || live.told <= 0.0 && cab.stage == Stage::Play && session.people.len() > 1 {
            (live.said, live.told) = (said, TELL);
            session.act(Op::At { id, say: Say::Frame(Box::new(cab)) }, sound);
            live.rev = session.studio.things.get(&id).and_then(|t| t.shared.as_ref()).map_or(0, |s| s.rev);
        }
    }
    if me.arcade.is_none() {
        (arcade.pair, arcade.bits) = (false, 0);
    }
}

// ---- Pictures -------------------------------------------------------------------------------

impl Arcade {
    /// Paints a machine for this player.
    pub fn draw(&self, c: &mut Canvas, id: Id, session: &Session, me: &Me, pad: bool, now: f32) {
        let Some(thing) = session.studio.things.get(&id) else { return };
        if !thing.on {
            return c.px.fill(Vec3::splat(0.003));
        }
        let (Some(live), Some(shared)) = (self.live.get(&id), thing.shared.as_ref()) else { return };
        let game = if shared.queue.is_empty() && live.cab.game != Kind::Pinball { Kind::ALL[(now / 6.0) as usize % Kind::ALL.len()] } else { live.cab.game };
        let eyes = Eyes {
            names: shared.queue.iter().map(|w| name_of(session, *w)).collect(),
            seat: shared.seat(session.me).filter(|_| me.arcade == Some(id)),
            pair: self.pair && me.arcade == Some(id),
            pad,
            best: best(&thing.words, game).map_or(String::new(), |b| format!("BEST: {} {}", b.0, b.1)),
        };
        if live.cab.game == Kind::Pinball { table(c, &live.cab, &eyes, now) } else if shared.queue.is_empty() { waiting(c, now, game, &eyes.best) } else { paint(c, &live.cab, &eyes) }
        // The second player at a table sits across: for them the picture is turned round.
        if thing.key == "arcade_table" && eyes.seat == Some(1) {
            c.px.reverse();
        }
    }
}

fn space(c: &mut Canvas, t: f32) {
    let k = c.w as f32 / WIDE;
    for n in 0..46 {
        let speed = 8.0 + 34.0 * hash(n, 2);
        let x = (hash(n, 1) * WIDE - t * speed).rem_euclid(WIDE);
        c.slab(Vec2::new(x, HIGH * hash(n, 3)) * k, Vec2::new(speed * 0.05, 0.8) * k, 0.0, Vec3::splat(0.12 + speed * 0.012), 1.0);
    }
}

fn title(c: &mut Canvas, at: Vec2, words: &str, size: f32, room: f32) {
    for (o, tone) in [(size * 0.05, hex(0xff2a7a)), (0.0, hex(0xe8fdff))] {
        c.text(at + o, words, size, room, Side::Middle, tone);
    }
}

/// Nobody is playing: it shows off.
fn waiting(c: &mut Canvas, t: f32, game: Kind, best: &str) {
    let k = c.w as f32 / WIDE;
    c.px.fill(hex(0x04030a));
    space(c, t);
    let at = |x: f32, y: f32| Vec2::new(x, y) * k;
    let line: Vec<Vec2> = (0..=60).map(|q| { let x = q as f32 / 60.0; at(x * WIDE, HIGH * 0.70 + (x * 30.0 - t * 5.0).sin() * 9.0 * (x * 9.0 + t).sin()) }).collect();
    c.path(&line, 1.6 * k, wheel(t * 0.07) * 0.8, 0.8);
    title(c, at(WIDE * 0.5, HIGH * 0.27), game.name(), 26.0 * k, WIDE * 0.86 * k);
    c.text(at(WIDE * 0.5, HIGH * 0.43), game.how(), 6.5 * k, WIDE * 0.9 * k, Side::Middle, Vec3::splat(0.6));
    c.text(at(WIDE * 0.5, HIGH * 0.54), best, 7.5 * k, WIDE * 0.86 * k, Side::Middle, hex(0x3dffb0));
    if (t * 1.4).fract() < 0.65 {
        c.text(at(WIDE * 0.5, HIGH * 0.9), "FREE PLAY   1 OR 2 PLAYERS", 8.0 * k, WIDE * 0.86 * k, Side::Middle, hex(0xffe04a));
    }
}

fn who(e: &Eyes, cab: &Cab, n: usize) -> String {
    if n == 0 || cab.players > 1 { e.names.get(n).cloned().unwrap_or("PLAYER 2".into()) } else { "ROBOT".into() }
}

fn paint(c: &mut Canvas, cab: &Cab, e: &Eyes) {
    let k = c.w as f32 / WIDE;
    let v = |p: Vec2| p * k;
    let at = |x: f32, y: f32| Vec2::new(x, y) * k;
    let slab = |c: &mut Canvas, p: Vec2, s: Vec2, round: f32, tone: Vec3| c.slab(p * k, s * k, round * k, tone, 1.0);
    c.px.fill(hex(0x04030a));
    let t = cab.t;
    let grey = Vec3::splat(0.75);
    let fire = if e.pad { "FIRE" } else { "SPACE" };
    if cab.stage == Stage::Choose || matches!(cab.play, Play::None) {
        space(c, t);
        title(c, at(WIDE * 0.5, 13.0), "PICK A GAME", 11.0 * k, 130.0 * k);
        for (n, g) in Kind::ALL.into_iter().enumerate() {
            let on = g == cab.game;
            let y = 29.0 + n as f32 * 10.6;
            if on { slab(c, Vec2::new(80.0, y), Vec2::new(112.0, 10.0), 2.0, wheel(0.5 + 0.06 * (t * 2.0).sin()) * 0.55) }
            c.text(at(80.0, y), g.name(), 7.5 * k, 104.0 * k, Side::Middle, if on { Vec3::ONE } else { grey * 0.6 });
        }
        c.text(at(80.0, 106.0), cab.game.how(), 5.6 * k, 154.0 * k, Side::Middle, hex(0x3dffb0));
        c.text(at(80.0, 114.5), &if e.best.is_empty() { format!("{fire}: START") } else { format!("{fire}: START     {}", e.best) }, 5.6 * k, 154.0 * k, Side::Middle, hex(0xffe04a));
        let two = if e.names.len() > 1 { format!("{} AND {}", e.names[0], e.names[1]) } else if e.pair { "TWO PLAYERS AT ONE MACHINE".into() } else { "A FRIEND CAN STEP UP TOO, OR PRESS ENTER FOR THE ARROW KEYS".into() };
        c.text(at(80.0, 122.5), &two, 5.0 * k, 154.0 * k, Side::Middle, grey * 0.7);
        return;
    }
    match &cab.play {
        Play::Static(g) => {
            space(c, t);
            for m in &g.motes {
                match m.what {
                    What::Noise(r) => for q in 0..9 {
                        let o = Vec2::new(hash(q, (t * 18.0) as i32) - 0.5, hash(q + 9, (t * 18.0) as i32) - 0.5) * r * 2.0;
                        slab(c, m.at + o, Vec2::splat(r * 0.62), 0.0, wheel(0.85 + 0.12 * hash(q, 5)) * (0.4 + 0.6 * hash(q, 2)));
                    },
                    What::Note => note(c, m.at, k),
                    What::Shot(n) => c.line(v(m.at), v(m.at - Vec2::X * 6.0), 1.6 * k, tint(n as usize).lerp(Vec3::ONE, 0.5), 1.0),
                }
            }
            for (n, s) in g.ships.iter().enumerate().filter(|s| s.1.lives > 0) {
                if s.safe > 0.0 && (t * 12.0) as i32 % 2 != 0 { continue }
                let line: Vec<Vec2> = [(-14.0, 0.0), (-10.0, 0.0), (-7.0, -5.0), (-2.0, 6.0), (2.0, -4.0), (5.0, 0.0), (9.0, 0.0)].map(|(x, y): (f32, f32)| v(s.at + Vec2::new(x, y * (1.0 + 0.25 * (t * 20.0 + x).sin())))).into();
                c.path(&line, 4.2 * k, tint(n) * 0.4, 0.5);
                c.path(&line, 1.7 * k, tint(n).lerp(Vec3::ONE, 0.8), 1.0);
            }
            for (n, s) in g.ships.iter().enumerate() {
                for l in 0..s.lives { slab(c, Vec2::new(if n == 0 { 62.0 - l as f32 * 6.0 } else { 98.0 + l as f32 * 6.0 }, 7.0), Vec2::new(4.0, 3.0), 0.5, tint(n)) }
            }
        }
        Play::Ping(g) => {
            for n in 0..14 { slab(c, Vec2::new(80.0, TOP + 4.0 + n as f32 * 8.2), Vec2::new(1.4, 4.4), 0.0, hex(0x2a3350)) }
            for (n, x) in [(0, 7.0), (1, WIDE - 7.0)] { slab(c, Vec2::new(x, g.y[n]), Vec2::new(3.6, BAT * 2.0), 1.2, tint(n)) }
            for q in 1..5 { c.disc(v(g.ball - g.go * 0.014 * q as f32), (2.4 - q as f32 * 0.35) * k, hex(0xe8fdff), 0.3 - 0.06 * q as f32) }
            c.disc(v(g.ball), 2.6 * k, Vec3::ONE, 1.0);
        }
        Play::Wires(g) => {
            for x in 0..=10 { slab(c, Vec2::new(x as f32 * 16.0, 70.0), Vec2::new(0.5, 112.0), 0.0, hex(0x10162a)) }
            for y in 0..=7 { slab(c, Vec2::new(80.0, TOP + y as f32 * 16.0), Vec2::new(160.0, 0.5), 0.0, hex(0x10162a)) }
            for y in 0..cabinet::ROWS { for x in 0..cabinet::COLS {
                let w = g.grid[cabinet::cell((x, y))];
                if w > 0 {
                    let n = w as usize - 1;
                    let head = g.heads[n] == (x, y);
                    let lost = g.pause > 0.0 && g.left as usize != n;
                    slab(c, Vec2::new(x as f32 * 4.0 + 2.0, TOP + 2.0 + y as f32 * 4.0), Vec2::splat(if head { 4.4 } else { 3.4 }), 0.6, if head { Vec3::ONE } else { tint(n) * if lost { 0.25 } else { 0.85 } });
                }
            } }
        }
        Play::Cables(g) => {
            slab(c, Vec2::new(80.0, 70.0), Vec2::new(160.0, 112.0), 0.0, hex(0x0a0e18));
            let at = |p: (i8, i8)| Vec2::new(p.0 as f32 * 4.0 + 2.0, TOP + 2.0 + p.1 as f32 * 4.0);
            note(c, at(g.note), k * 0.0 + k);
            for (n, s) in g.snakes.iter().enumerate() {
                let line: Vec<Vec2> = s.iter().map(|p| v(at(*p))).collect();
                c.path(&line, 3.2 * k, tint(n) * 0.75, 1.0);
                c.path(&line, 1.0 * k, tint(n).lerp(Vec3::ONE, 0.5), 0.7);
                // A plug for a head.
                c.disc(v(at(s[0])), 2.7 * k, Vec3::splat(0.85), 1.0);
                c.disc(v(at(s[0])), 1.1 * k, hex(0x101010), 1.0);
            }
        }
        Play::Bricks(g) => {
            for (b, w) in g.wall.iter().enumerate().filter(|b| *b.1 > 0) {
                let p = Vec2::new((b % 10) as f32 * 16.0 + 8.0, 27.0 + (b / 10) as f32 * 6.0);
                let tone = wheel(b as f32 / 10.0 % 6.0 / 6.5 + 0.02);
                slab(c, p, Vec2::new(15.0, 5.0), 0.8, tone * if *w > 1 { 1.0 } else { 0.7 });
                slab(c, p - Vec2::Y * 1.7, Vec2::new(14.0, 0.8), 0.4, tone.lerp(Vec3::ONE, if *w > 1 { 0.9 } else { 0.4 }));
            }
            for n in 0..cab.players as usize { slab(c, Vec2::new(g.x[n], FLOOR), Vec2::new(BAT_WIDE * 2.0, 3.6), 1.6, tint(n)) }
            c.disc(v(g.ball), 2.3 * k, Vec3::ONE, 1.0);
            for l in 0..g.lives { c.disc(at(74.0 + l as f32 * 6.0, 7.0), 1.9 * k, Vec3::ONE, 1.0) }
        }
        Play::Tanks(g) => {
            slab(c, Vec2::new(80.0, 70.0), Vec2::new(160.0, 112.0), 0.0, hex(0x1a1d16));
            for y in 0..14 { for x in 0..20 {
                let p = Vec2::new(x as f32 * 8.0 + 4.0, TOP + 4.0 + y as f32 * 8.0);
                if Tanks::wall(g.yard, p) {
                    slab(c, p, Vec2::splat(8.0), 0.0, hex(0x6b5a3c));
                    slab(c, p - 0.6, Vec2::splat(6.4), 0.5, hex(0x9a8458));
                }
            } }
            for (n, a) in g.tanks.iter().enumerate() {
                if g.safe[n] > 0.0 && (t * 12.0) as i32 % 2 != 0 { continue }
                let (d, o) = (Vec2::from_angle(a.turn), Vec2::from_angle(a.turn).perp());
                for s in [-1.0, 1.0] { c.line(v(a.at + o * 2.8 * s - d * 3.2), v(a.at + o * 2.8 * s + d * 3.2), 1.9 * k, tint(n) * 0.35, 1.0) }
                c.line(v(a.at - d * 2.0), v(a.at + d * 2.0), 4.4 * k, tint(n) * 0.8, 1.0);
                c.line(v(a.at), v(a.at + d * 6.4), 1.5 * k, tint(n).lerp(Vec3::ONE, 0.5), 1.0);
                c.disc(v(a.at), 1.9 * k, tint(n).lerp(Vec3::ONE, 0.3), 1.0);
            }
            for s in &g.shots { c.disc(v(s.at), 1.4 * k, Vec3::ONE, 1.0) }
        }
        Play::Crossing(g) => {
            for lane in 0..=LANES {
                let y = HIGH - 8.0 - lane as f32 * 11.0;
                let safe = lane == 0 || lane == 5 || lane == LANES;
                slab(c, Vec2::new(80.0, y), Vec2::new(160.0, 11.0), 0.0, if safe { hex(0x1f5a35) } else { hex(0x20222a) });
                if !safe && lane != 4 && lane != 8 { for q in 0..10 { slab(c, Vec2::new(q as f32 * 16.0 + 8.0, y - 5.5), Vec2::new(6.0, 0.6), 0.0, hex(0x6a6a5a)) } }
                let Some((first, gap, long, way)) = Crossing::cars(cab.seed, lane, t) else { continue };
                let tone = wheel(hash(lane as i32, 6)) * 0.8 + 0.1;
                for q in -1..5 {
                    let x = first + q as f32 * gap;
                    if x < -20.0 || x > WIDE + 20.0 { continue }
                    slab(c, Vec2::new(x, y), Vec2::new(long, 7.4), 1.8, tone);
                    slab(c, Vec2::new(x - way * 1.0, y), Vec2::new(long * 0.5, 5.6), 1.0, tone * 0.45);
                    for s in [-2.4, 2.4] { c.disc(v(Vec2::new(x + way * (long * 0.5 - 0.8), y + s)), 0.9 * k, hex(0xfff2b0), 1.0) }
                }
            }
            for n in 0..2 {
                let p = Vec2::new(g.at[n].0 as f32 * 16.0 + 8.0 + if g.at[0] == g.at[1] { n as f32 * 5.0 - 2.5 } else { 0.0 }, HIGH - 8.0 - g.at[n].1 as f32 * 11.0);
                if g.down[n] > 0.0 { slab(c, p, Vec2::new(9.0, 2.0), 1.0, tint(n) * 0.5); continue }
                // One of us: a television with legs.
                for s in [-1.6, 1.6] { slab(c, p + Vec2::new(s, 3.4), Vec2::new(1.2, 2.4), 0.3, Vec3::splat(0.5)) }
                slab(c, p - Vec2::Y * 0.6, Vec2::new(8.0, 6.4), 1.2, tint(n));
                slab(c, p - Vec2::Y * 0.6, Vec2::new(5.6, 4.0), 0.8, hex(0x0a1218));
                for s in [-1.2, 1.2] { c.disc(v(p + Vec2::new(s, -0.8)), 0.6 * k, Vec3::ONE, 1.0) }
            }
        }
        _ => {}
    }
    sparks(c, cab, k);
    // The line on top.
    for n in 0..if cab.game.duel() { 2 } else { cab.players as usize } {
        let (x, side) = if n == 0 { (4.0, Side::Left) } else { (WIDE - 4.0, Side::Right) };
        c.text(at(x, 7.0), &format!("{} {}", who(e, cab, n), cab.score[n]), 6.6 * k, 50.0 * k, side, tint(n));
    }
    if cab.stage == Stage::Over {
        over(c, cab, e, at(WIDE * 0.5, HIGH * 0.5), k);
    } else if cab.since < 2.2 && cab.since > 0.05 {
        c.text(at(80.0, 44.0), cab.game.how(), 6.0 * k, 150.0 * k, Side::Middle, Vec3::splat(0.9));
    }
}

fn note(c: &mut Canvas, p: Vec2, k: f32) {
    let g = hex(0x3dffb0);
    c.disc((p + Vec2::new(-1.6, 2.2)) * k, 2.4 * k, g, 1.0);
    c.line((p + Vec2::new(0.4, 2.2)) * k, (p + Vec2::new(0.4, -5.0)) * k, 1.2 * k, g, 1.0);
    c.line((p + Vec2::new(0.4, -5.0)) * k, (p + Vec2::new(3.8, -3.0)) * k, 1.2 * k, g, 1.0);
}

fn sparks(c: &mut Canvas, cab: &Cab, k: f32) {
    for s in &cab.sparks { c.disc(s.at * k, 1.1 * k, s.tone * (s.life * 2.0).min(1.0), 1.0) }
}

fn over(c: &mut Canvas, cab: &Cab, e: &Eyes, mid: Vec2, k: f32) {
    c.slab(mid, Vec2::new(c.w as f32 * 0.94, 46.0 * k), 3.0 * k, hex(0x04030a), 0.88);
    let words = match cab.won { 2 if cab.game.duel() => "A DRAW".into(), 2 => "GAME OVER".into(), n => format!("{} WINS", who(e, cab, n as usize)) };
    let room = c.w as f32 * 0.86;
    title(c, mid - Vec2::Y * 9.0 * k, &words, 15.0 * k, room);
    c.text(mid + Vec2::Y * 6.0 * k, &e.best, 6.0 * k, room, Side::Middle, hex(0x3dffb0));
    let fire = if e.pad { "FIRE" } else { "SPACE" };
    c.text(mid + Vec2::Y * 15.0 * k, &if cab.game == Kind::Pinball { format!("{fire}: AGAIN") } else { format!("{fire}: AGAIN     A DIRECTION: ANOTHER GAME") }, 5.6 * k, room, Side::Middle, Vec3::splat(0.75));
}

/// The pinball table from above, with the points at the near end.
fn table(c: &mut Canvas, cab: &Cab, e: &Eyes, now: f32) {
    let k = c.w as f32 / FIELD.x;
    let v = |x: f32, y: f32| Vec2::new(x, y) * k;
    c.px.fill(hex(0x140b2c));
    // Rays from the middle, a moon, and lamps that run when nobody plays.
    for n in 0..18 {
        let a = Vec2::from_angle(n as f32 / 18.0 * std::f32::consts::TAU + 0.1);
        c.line(v(45.0, 76.0), v(45.0, 76.0) + a * 130.0 * k, 5.0 * k, if n % 2 == 0 { hex(0x3a1a6a) } else { hex(0x1d2a6e) }, 0.8);
    }
    c.disc(v(45.0, 104.0), 17.0 * k, hex(0xffb84a), 0.9);
    c.disc(v(51.0, 100.0), 14.0 * k, hex(0x2a1552), 1.0);
    for n in 0..9 {
        let on = if e.names.is_empty() { (now * 6.0) as i32 % 9 == n } else { matches!(&cab.play, Play::Pinball(g) if n < g.times as i32) };
        let a = Vec2::from_angle(0.35 + n as f32 * 0.306);
        c.disc(v(45.0, 104.0) + a * 24.0 * k, 1.9 * k, if on { hex(0xffe04a) } else { hex(0x5a4a20) }, 1.0);
    }
    let blank = cabinet::Pinball::clone(match &cab.play { Play::Pinball(g) => g, _ => { static IDLE: std::sync::OnceLock<cabinet::Pinball> = std::sync::OnceLock::new(); IDLE.get_or_init(cabinet::Pinball::new) } });
    let g = &blank;
    c.slab(v(94.0, 104.0), Vec2::new(7.4, 124.0) * k, 0.0, hex(0x0a0618), 0.8);
    for (n, t) in TARGETS.iter().enumerate() {
        let down = g.down & 1 << n != 0;
        c.slab(v(t.0, t.1), Vec2::new(2.2, 7.4) * k, 0.6 * k, if down { hex(0x3a3a44) } else { hex(0x3dffb0) }, 1.0);
        c.disc(v(t.0 - 6.0, t.1), 1.6 * k, if down { hex(0x3dffb0) } else { hex(0x1a4a34) }, 1.0);
    }
    for w in WALLS {
        let tone = if w.4 > 0.0 { hex(0xff4d6a) } else { hex(0xc9d2e4) };
        c.line(v(w.0, w.1 + 0.8), v(w.2, w.3 + 0.8), 1.9 * k, Vec3::ZERO, 0.5);
        c.line(v(w.0, w.1), v(w.2, w.3), if w.4 > 0.0 { 2.2 } else { 1.5 } * k, tone, 1.0);
    }
    for (n, p) in PEGS.iter().enumerate() {
        let l = g.lamps[n].max(if e.names.is_empty() { ((now * 3.0 + n as f32).sin() * 0.5 + 0.5) * 0.7 } else { 0.0 });
        let tone = wheel(0.02 + n as f32 * 0.21);
        c.disc(v(p.0, p.1 + 1.2), (p.2 + 0.6) * k, Vec3::ZERO, 0.5);
        c.disc(v(p.0, p.1), p.2 * k, tone * (0.35 + 0.65 * l), 1.0);
        c.disc(v(p.0, p.1), p.2 * 0.66 * k, Vec3::splat(0.9).lerp(tone, 0.35) * (0.45 + 0.55 * l), 1.0);
        c.text(v(p.0, p.1), "100", p.2 * 0.6 * k, p.2 * 1.2 * k, Side::Middle, hex(0x1a1030));
    }
    for n in 0..2 {
        let (a, b) = flipper(n, g.flip[n]);
        c.line(a * k + 1.5, b * k + 1.5, 3.4 * k, Vec3::ZERO, 0.45);
        c.line(a * k, b * k, 3.4 * k, hex(0xf6efe0), 1.0);
        c.line(a * k, b * k, 1.4 * k, hex(0xff4d6a), 1.0);
        c.disc(v(FLIPPERS[n].0, FLIPPERS[n].1), 1.1 * k, hex(0x8a8f9c), 1.0);
    }
    // The plunger and the ball.
    c.slab(v(94.0, 165.0 + g.pull * 4.0), Vec2::new(4.0, 4.0) * k, 0.6 * k, hex(0xd0d6e2), 1.0);
    c.disc(g.ball * k + 2.0, BALL * k, Vec3::ZERO, 0.5);
    c.disc(g.ball * k, BALL * k, Vec3::splat(0.62), 1.0);
    c.disc(g.ball * k - BALL * 0.3 * k, BALL * 0.42 * k, Vec3::ONE, 1.0);
    sparks(c, cab, k);
    // The apron.
    c.slab(v(50.0, 180.0), Vec2::new(100.0, 20.0) * k, 0.0, hex(0x07050f), 1.0);
    c.slab(v(50.0, 170.4), Vec2::new(100.0, 0.8) * k, 0.0, hex(0xc9d2e4), 1.0);
    if e.names.is_empty() {
        c.text(v(50.0, 176.0), "SILVER BALL", 8.0 * k, 90.0 * k, Side::Middle, hex(0xffe04a));
        c.text(v(50.0, 184.5), if e.best.is_empty() { "FREE PLAY" } else { &e.best }, 5.0 * k, 90.0 * k, Side::Middle, hex(0x3dffb0));
        return;
    }
    for n in 0..cab.players as usize {
        let x = if cab.players < 2 { 50.0 } else { 27.0 + n as f32 * 46.0 };
        let on = cab.stage == Stage::Play && g.turn as usize == n;
        c.text(v(x, 176.0), &cab.score[n].to_string(), 8.5 * k, 42.0 * k, Side::Middle, if on { hex(0xffe04a) } else { hex(0x9a8a50) });
        c.text(v(x, 184.5), &format!("{}  {} BALLS", who(e, cab, n), g.balls[n]), 4.4 * k, 44.0 * k, Side::Middle, tint(n));
    }
    match cab.stage {
        Stage::Over => over(c, cab, e, v(50.0, 86.0), 1.1 * k * 0.8),
        Stage::Choose => {
            c.slab(v(45.0, 86.0), Vec2::new(82.0, 34.0) * k, 3.0 * k, hex(0x04030a), 0.86);
            title(c, v(45.0, 79.0), "SILVER BALL", 9.0 * k, 74.0 * k);
            c.text(v(45.0, 88.0), if e.pad { "FIRE: START" } else { "SPACE: START   ENTER: TWO PLAYERS" }, 4.4 * k, 76.0 * k, Side::Middle, hex(0xffe04a));
            c.text(v(45.0, 95.0), &e.best, 4.4 * k, 74.0 * k, Side::Middle, hex(0x3dffb0));
        }
        Stage::Play if g.waiting() && cab.since < 6.0 => c.text(v(45.0, 128.0), cab.game.how(), 4.2 * k, 60.0 * k, Side::Middle, Vec3::splat(0.95)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{starts, studio::{Place, Thing}};

    /// Every game can be painted at any moment, for whoever looks.
    #[test]
    fn every_screen_can_be_painted() {
        for game in Kind::ALL.into_iter().chain([Kind::Pinball]) {
            let size = if game == Kind::Pinball { PLAYFIELD } else { SCREEN };
            let mut c = Canvas::new(size.x as usize, size.y as usize, Vec3::ZERO);
            let mut cab = Cab { game, players: 2, ..Cab::default() };
            let e = Eyes { names: vec!["ANNA".into(), "BEN".into()], seat: Some(1), best: "BEST: ANNA 900".into(), ..Eyes::default() };
            for n in 0..60 * 40 {
                if n % 400 == 0 { if game == Kind::Pinball { table(&mut c, &cab, &e, 1.0) } else { paint(&mut c, &cab, &e) } }
                cab.step([if n % 40 < 20 { FIRE | cabinet::UP } else { 0 }, if n % 60 < 20 { FIRE } else { cabinet::LEFT }]);
            }
            if game == Kind::Pinball { table(&mut c, &cab, &Eyes::default(), 1.0) } else { waiting(&mut c, 2.0, game, "") }
        }
    }

    #[test]
    fn a_machine_remembers_who_was_best() {
        let a = with_best("", Kind::Static, "SOME ONE", 1200);
        let b = with_best(&a, Kind::Bricks, "ANNA", 90);
        let b = with_best(&b, Kind::Static, "BEN", 1300);
        assert_eq!((best(&b, Kind::Static), best(&b, Kind::Bricks), best(&b, Kind::Pinball)), (Some(("BEN", 1300)), Some(("ANNA", 90)), None));
    }

    /// The first to come runs the game; the second one's hands reach it; who leaves is let go.
    #[test]
    fn two_people_share_a_machine() {
        let mut s = starts::empty();
        assert!(s.apply(&Op::Add { id: 1, thing: Thing::new("arcade_duo", Place::Room { at: [0.0; 3], yaw: 0.0 }) }));
        let at = |say| Op::At { id: 1, say };
        for who in [4, 2] { assert!(s.allows(who, &at(Say::Sit(who))) && s.apply(&at(Say::Sit(who)))) }
        assert!(s.allows(2, &at(Say::Hands { seat: 1, bits: FIRE })) && !s.allows(2, &at(Say::Hands { seat: 0, bits: FIRE })));
        assert!(s.apply(&at(Say::Hands { seat: 1, bits: FIRE })));
        let cab = Box::new(Cab { game: Kind::Ping, players: 2, ..Cab::default() });
        assert!(!s.allows(2, &at(Say::Frame(cab.clone()))) && s.allows(4, &at(Say::Frame(cab.clone()))));
        assert!(s.apply(&at(Say::Frame(cab))));
        let shared = |s: &crate::studio::Studio| { let (c, h) = s.things[&1].shared.as_ref().unwrap().arcade().unwrap(); (c.game, *h) };
        assert_eq!(shared(&s), (Kind::Ping, [0, FIRE]));
        assert!(s.apply(&at(Say::Leave(4))));
        assert_eq!(shared(&s).1, [0, 0]);
        assert!(s.allows(2, &at(Say::Frame(Box::default()))));
    }
}
