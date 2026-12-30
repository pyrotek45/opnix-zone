//! Sitting down at something together: the pointer on it, the games table and the dartboard,
//! what they look like, and players who are not people. The rules are in `tables`, the studio
//! computer in `computer`.

use crate::{
    computer::{self, Desk, name_of},
    hands::Me,
    ink::{Canvas, Side, hex},
    menu::Menu,
    more,
    pad::Pad,
    reach,
    session::Session,
    shape::{Baked, Finish::*, Looks, Shape},
    shared::Say,
    sound::{Fx, Sound},
    studio::{Id, Op, Studio},
    tables::{AROUND, Game, Kind, Move, RINGS, ring},
    things::find,
    ui::{INK, color},
};
use bevy::{prelude::*, window::PrimaryWindow};
use std::{collections::HashMap, f32::consts::TAU, thread::JoinHandle};

/// The picture on the games table, in points: a square.
pub const TABLE: f32 = 760.0;
/// The picture round the dartboard.
pub const DARTS: Vec2 = Vec2::new(880.0, 640.0);
const BOARD: Rect = Rect { min: Vec2::new(124.0, 84.0), max: Vec2::new(636.0, 596.0) };
const MIDDLE: Vec2 = Vec2::new(440.0, 300.0);
const RADIUS: f32 = 220.0;
/// Players' own colours on boards and lists.
const SIDES: [u32; 6] = [0xf2e6cc, 0x3a2a24, 0x35d6d0, 0xff7ac8, 0x8ee04e, 0xffa630];

/// How big the picture on something is, in points.
pub fn points(key: &str) -> Option<Vec2> {
    match key { "computer" => Some(Vec2::new(computer::WIDE, computer::HIGH)), "games_table" => Some(Vec2::splat(TABLE)), "dartboard" => Some(DARTS), "pinball" => Some(crate::arcade::PLAYFIELD), k if crate::arcade::is_arcade(k) => Some(crate::arcade::SCREEN), _ => None }
}

/// Where the picture hangs or lies, and how wide and high it is.
fn screen(studio: &Studio, id: Id) -> Option<(Transform, Vec2)> {
    let item = find(&studio.things.get(&id)?.key)?;
    let (at, size) = more::screen_of(item)?;
    Some((reach::place(studio, id)? * at, size))
}

/// Where the eyes of somebody who sits there are.
pub fn view(studio: &Studio, id: Id, who: u8, fov: f32, aspect: f32) -> Option<(Vec3, Quat)> {
    let (mut at, size) = screen(studio, id)?;
    let thing = studio.things.get(&id)?;
    // (Across from the first player.)
    if thing.key == "arcade_table" && thing.shared.as_ref().is_some_and(|s| s.seat(who) == Some(1)) {
        at.rotation *= Quat::from_rotation_z(TAU * 0.5);
    }
    let k = (fov * 0.5).tan();
    let far = (size.y * 0.5 * 1.12 / k).max(size.x * 0.5 * 1.04 / (k * aspect));
    Some(match thing.key.as_str() {
        "games_table" | "arcade_table" | "pinball" => {
            let from = at.transform_point(Vec3::new(0.0, -0.44, 0.80) * (far / 0.8).max(1.0));
            (from, Transform::from_translation(from).looking_at(at.transform_point(Vec3::new(0.0, -0.035, 0.0)), Vec3::Y).rotation)
        }
        key => {
            let (far, down) = if key == "computer" { (far, size.y * 0.03) } else { (far * 1.05, 0.0) };
            (at.transform_point(Vec3::new(0.0, -down, far)), at.rotation)
        }
    })
}

// ---- The pointer ----------------------------------------------------------------------------

#[derive(Component)]
pub struct Dot;

/// The mouse, a controller's stick or the arrow keys move one pointer over what is sat at.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn point(
    mut commands: Commands, time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, mut mouse: ResMut<ButtonInput<MouseButton>>, menu: Res<Menu>, me: Res<Me>, pad: Res<Pad>, session: Res<Session>, scale: Res<UiScale>, mut desk: ResMut<Desk>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>, eyes: Query<(&Camera, &GlobalTransform), With<crate::app::Eye>>, mut dots: Query<(Entity, &mut Node), With<Dot>>, mut held: Local<[bool; 2]>,
) {
    desk.cursor = None;
    let there = me.desk.filter(|_| !menu.busy()).and_then(|id| Some((screen(&session.studio, id)?, points(&session.studio.things.get(&id)?.key)?, id)));
    let (Some(((at, size), points, id)), Ok(mut w), Ok((camera, eye))) = (there, windows.single_mut(), eyes.single()) else {
        dots.iter().for_each(|d| commands.entity(d.0).despawn());
        for (k, b) in [MouseButton::Left, MouseButton::Right].into_iter().enumerate() {
            if std::mem::take(&mut held[k]) { mouse.release(b) }
        }
        return;
    };
    let mid = Vec2::new(w.width(), w.height()) * 0.5;
    let from = w.cursor_position().unwrap_or(mid);
    // One step on the screen is about one step on a grid.
    let step = w.height() * 0.0275;
    let tap = |a: KeyCode, b: KeyCode| keys.just_pressed(a) as i8 as f32 - keys.just_pressed(b) as i8 as f32;
    let go = Vec2::new(pad.walk.x, -pad.walk.y) * w.height() * 0.75 * time.delta_secs() + Vec2::new(tap(KeyCode::ArrowRight, KeyCode::ArrowLeft), tap(KeyCode::ArrowDown, KeyCode::ArrowUp)) * step;
    let mut to = from;
    if go != Vec2::ZERO {
        to = (from + go).clamp(Vec2::ONE, mid * 2.0 - 1.0);
        w.set_cursor_position(Some(to));
    }
    for (k, (key, b)) in [(KeyCode::Enter, MouseButton::Left), (KeyCode::Backspace, MouseButton::Right)].into_iter().enumerate() {
        if keys.just_pressed(key) { mouse.press(b); held[k] = true }
        if held[k] && !keys.pressed(key) { mouse.release(b); held[k] = false }
    }
    // A hand that throws is never quite still.
    let darts = session.studio.things.get(&id).is_some_and(|t| t.key == "dartboard");
    if darts {
        let t = time.elapsed_secs();
        to += Vec2::new((t * 2.3).sin() + 0.6 * (t * 5.1 + 1.0).sin(), (t * 2.9 + 2.0).sin() + 0.6 * (t * 4.3).cos()) * w.height() * 0.016;
    }
    if let Ok(ray) = camera.viewport_to_world(eye, crate::picture::to_world(camera, &w, to)) {
        let out = at.rotation * Vec3::Z;
        let t = (at.translation - ray.origin).dot(out) / ray.direction.dot(out);
        let q = at.rotation.inverse() * (ray.origin + *ray.direction * t - at.translation);
        let p = Vec2::new(q.x / size.x + 0.5, 0.5 - q.y / size.y) * points;
        if t > 0.0 && p.cmpge(Vec2::ZERO).all() && p.cmplt(points).all() {
            desk.cursor = Some(p);
        }
    }
    if pad.device.is_pad() || darts || go != Vec2::ZERO || !dots.is_empty() {
        let place = |n: &mut Node| (n.left, n.top) = (Val::Px(to.x / scale.0 - 8.0), Val::Px(to.y / scale.0 - 8.0));
        match dots.single_mut() {
            Ok((e, mut n)) if pad.device.is_pad() || darts || keys.get_pressed().next().is_some() => { let _ = e; place(&mut n) }
            Ok((e, _)) => commands.entity(e).despawn(),
            Err(_) => {
                let mut n = Node { position_type: PositionType::Absolute, width: Val::Px(16.0), height: Val::Px(16.0), border: UiRect::all(Val::Px(3.0)), border_radius: BorderRadius::all(Val::Px(9.0)), ..default() };
                place(&mut n);
                commands.spawn((Dot, n, BorderColor::all(color(INK, 1.0)), BackgroundColor(color(0xff3a5a, 0.55)), GlobalZIndex(50)));
            }
        }
    }
}

// ---- What can be clicked --------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Square(u8),
    Card(u8),
    Suit(u8),
    Pack,
    Roll,
    Keep,
    Throw(i16, i16),
    Game(Kind),
    Again,
    Players(i8),
}

/// Whether the board is turned round for this seat.
fn turned(g: &Game, seat: Option<usize>) -> bool {
    seat == Some(1) && matches!(g.kind, Kind::Chess | Kind::Draughts | Kind::Reversi)
}

/// The middle of a square.
fn square(g: &Game, n: u8, flip: bool) -> Vec2 {
    let n = n as f32;
    if g.kind == Kind::Four {
        return Vec2::new(BOARD.min.x + (n % 7.0 + 0.5) * BOARD.width() / 7.0, BOARD.max.y - 36.0 - ((n / 7.0).floor() + 0.5) * BOARD.width() / 7.0);
    }
    let (x, y) = if flip { (7.0 - n % 8.0, 7.0 - (n / 8.0).floor()) } else { (n % 8.0, (n / 8.0).floor()) };
    Vec2::new(BOARD.min.x + (x + 0.5) * 64.0, BOARD.max.y - (y + 0.5) * 64.0)
}

/// Where the cards in a hand are.
fn hand(n: usize) -> impl Iterator<Item = Rect> {
    let step = (640.0 / n.max(1) as f32).min(84.0);
    let first = TABLE * 0.5 - step * (n as f32 - 1.0) * 0.5;
    (0..n).map(move |k| Rect::from_center_size(Vec2::new(first + k as f32 * step, 520.0), Vec2::new(92.0, 130.0)))
}

fn pair(n: usize) -> Rect {
    Rect::from_center_size(Vec2::new(105.0 + (n % 6) as f32 * 110.0, 150.0 + (n / 6) as f32 * 126.0), Vec2::new(82.0, 114.0))
}

const PACK: Rect = Rect { min: Vec2::new(240.0, 215.0), max: Vec2::new(346.0, 365.0) };
const PILE: Rect = Rect { min: Vec2::new(410.0, 215.0), max: Vec2::new(516.0, 365.0) };

struct Button {
    at: Rect,
    hit: Hit,
    words: String,
    lit: bool,
}

fn buttons(g: &Game, eight: bool) -> Vec<Button> {
    let mut all = Vec::new();
    let mut put = |x: f32, y: f32, w: f32, h: f32, hit: Hit, words: &str, lit: bool| all.push(Button { at: Rect::new(x, y, x + w, y + h), hit, words: words.into(), lit });
    let (x, y) = if g.kind == Kind::Darts { (DARTS.x * 0.5 - 170.0, 590.0) } else { (TABLE * 0.5 - 170.0, 660.0) };
    put(x, y, 160.0, 34.0, Hit::Again, "NEW GAME", g.over.is_some());
    if g.kind.most() > 2 {
        put(x + 170.0, y, 34.0, 34.0, Hit::Players(-1), "-", false);
        put(x + 306.0, y, 34.0, 34.0, Hit::Players(1), "+", false);
    }
    if g.kind != Kind::Darts {
        for (n, k) in Kind::TABLE.into_iter().enumerate() {
            put(8.0 + n as f32 * 106.6, 708.0, 102.0, 40.0, Hit::Game(k), k.name(), k == g.kind);
        }
    }
    if g.kind == Kind::Dice && g.over.is_none() {
        put(170.0, 500.0, 190.0, 56.0, Hit::Roll, "ROLL", true);
        put(400.0, 500.0, 190.0, 56.0, Hit::Keep, &format!("KEEP {}", g.pot), g.pot > 0);
    }
    if eight {
        for s in 0..4u8 {
            put(200.0 + s as f32 * 94.0, 380.0, 84.0, 62.0, Hit::Suit(s), "", true);
        }
    }
    all
}

/// What is under a point. `seat`: whose eyes these are; `eight`: a suit is being chosen.
pub fn hit(g: &Game, seat: Option<usize>, eight: bool, p: Vec2) -> Option<Hit> {
    if let Some(b) = buttons(g, eight).into_iter().find(|b| b.at.contains(p)) {
        return Some(b.hit);
    }
    match g.kind {
        Kind::Chess | Kind::Draughts | Kind::Reversi if BOARD.contains(p) => {
            let q = ((p - BOARD.min) / 64.0).min(Vec2::splat(7.99)).as_uvec2();
            let (x, y) = if turned(g, seat) { (7 - q.x, q.y) } else { (q.x, 7 - q.y) };
            Some(Hit::Square((y * 8 + x) as u8))
        }
        Kind::Four if BOARD.contains(p) => Some(Hit::Square((((p.x - BOARD.min.x) / BOARD.width() * 7.0) as u8).min(6))),
        // (They overlap: the last one on top.)
        Kind::LastCard => {
            let mine = seat.and_then(|s| g.hands.get(s)).map_or(0, |h| h.len());
            let card = hand(mine).enumerate().collect::<Vec<_>>().into_iter().rev().find(|c| c.1.contains(p)).map(|c| Hit::Card(c.0 as u8));
            card.or(PACK.contains(p).then_some(Hit::Pack))
        }
        Kind::Pairs => (0..24).find(|n| pair(*n).contains(p)).map(|n| Hit::Square(n as u8)),
        Kind::Darts => {
            let q = (p - MIDDLE) / RADIUS * 1000.0;
            (q.abs().max_element() < 1300.0).then_some(Hit::Throw(q.x as i16, -q.y as i16))
        }
        _ => None,
    }
}

// ---- Pictures -------------------------------------------------------------------------------

/// What one player sees of a table: their seat, what they have picked up, a suit to choose.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Eyes {
    pub seat: Option<usize>,
    pub picked: Option<u8>,
    pub eight: bool,
    pub over: Option<Hit>,
    pub names: Vec<String>,
    /// How many people sit here.
    pub people: usize,
}

const RED: u32 = 0xd23b46;

fn suit(c: &mut Canvas, at: Vec2, s: u8, r: f32) {
    let tone = hex([0x1d2230, RED, 0x1d2230, RED][s as usize % 4]);
    let v = Vec2::new;
    match s % 4 {
        // A leaf.
        0 => {
            for x in [-0.42, 0.42] { c.disc(at + v(x, 0.22) * r, 0.44 * r, tone, 1.0) }
            c.paint(at - r, at + r, tone, |p| { let q = (p - at) / r; ((0.86 - (q.y - 0.12).abs() * 0.0 - q.x.abs() * 1.18 - (0.18 - q.y).max(0.0) * 0.86) * r).clamp(0.0, 1.0) * (q.y < 0.3) as u8 as f32 * (q.y > -0.9) as u8 as f32 });
            c.line(at + v(0.0, 0.3) * r, at + v(0.0, 0.95) * r, 0.2 * r, tone, 1.0);
        }
        // A heart.
        1 => {
            for x in [-0.40, 0.40] { c.disc(at + v(x, -0.3) * r, 0.45 * r, tone, 1.0) }
            c.paint(at - r, at + r, tone, |p| { let q = (p - at) / r; ((0.92 - q.x.abs() * 1.12 - (q.y + 0.08).max(0.0)) * r).clamp(0.0, 1.0) * (q.y > -0.22) as u8 as f32 });
        }
        // A clover.
        2 => {
            for (x, y) in [(-0.42, 0.18), (0.42, 0.18), (0.0, -0.46)] { c.disc(at + v(x, y) * r, 0.42 * r, tone, 1.0) }
            c.line(at, at + v(0.0, 0.95) * r, 0.22 * r, tone, 1.0);
        }
        // A tile.
        _ => c.paint(at - r, at + r, tone, |p| { let q = ((p - at) / r).abs(); ((0.95 - q.x * 1.3 - q.y) * r).clamp(0.0, 1.0) }),
    }
}

fn card(c: &mut Canvas, r: Rect, face: Option<u8>, bright: f32) {
    let (mid, size) = (r.center(), r.size());
    c.slab(mid + 2.5, size, 8.0, Vec3::ZERO, 0.35);
    match face {
        Some(f) => {
            c.slab(mid, size, 8.0, hex(0xfaf5e8) * bright, 1.0);
            let tone = if f / 13 % 2 == 1 { hex(RED) } else { hex(0x1d2230) };
            let words = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"][f as usize % 13];
            let k = size.x / 92.0;
            c.text(r.min + Vec2::new(16.0, 19.0) * k, words, 21.0 * k, 24.0 * k, Side::Middle, tone);
            suit(c, r.min + Vec2::new(16.0, 42.0) * k, f / 13, 8.5 * k);
            suit(c, mid + Vec2::new(6.0, 16.0) * k, f / 13, 25.0 * k);
        }
        None => {
            c.slab(mid, size, 8.0, hex(0xfaf5e8), 1.0);
            c.slab(mid, size - 9.0, 5.0, hex(0x2a4a8c), 1.0);
            for n in 0..4 {
                c.ring(mid, size.x * (0.09 + n as f32 * 0.09), 2.0, hex(0xff9d5c), 0.8);
            }
        }
    }
}

/// Paints the table for one player.
pub fn paint(c: &mut Canvas, g: &Game, e: &Eyes) {
    let v = Vec2::new;
    let (ink, dim, gold) = (hex(0xf3ead9), hex(0xa9b6a4), hex(0xffd35a));
    if g.kind == Kind::Darts {
        return wall(c, g, e);
    }
    c.px.fill(hex(0x14392e));
    c.slab(v(380.0, 380.0), v(748.0, 748.0), 14.0, hex(0x1b4a3b), 1.0);
    let flip = turned(g, e.seat);
    // Who plays, in one line along the top.
    let n = g.players as usize;
    for s in 0..n {
        let x = TABLE / n as f32 * (s as f32 + 0.5);
        let on = g.turn as usize == s && g.over.is_none() || g.over == Some(s as u8);
        let wide = TABLE / n as f32 - 14.0;
        c.slab(v(x, 34.0), v(wide, 50.0), 8.0, if on { gold } else { hex(0x0f2c23) }, 1.0);
        let tone = if on { hex(0x17241c) } else { ink };
        c.disc(v(x - wide * 0.5 + 16.0, 34.0), 7.0, if on { hex(0x17241c) } else { ink }, 1.0);
        c.disc(v(x - wide * 0.5 + 16.0, 34.0), 5.5, hex(side_color(g.kind, s)), 1.0);
        c.text(v(x + 10.0, 25.0), e.names.get(s).map_or("", |n| n), 12.0, wide - 44.0, Side::Middle, tone);
        let score = match g.kind {
            Kind::LastCard => format!("{} CARDS", g.hands.get(s).map_or(0, |h| h.len())),
            Kind::Pairs => format!("{} PAIRS", g.points[s]),
            Kind::Dice => format!("{} OF 100", g.points[s]),
            Kind::Reversi => format!("{}", g.board.iter().filter(|b| **b == s as i8 + 1).count()),
            Kind::Draughts => format!("{} LEFT", g.board.iter().filter(|b| **b * if s == 0 { 1 } else { -1 } > 0).count()),
            _ => String::new(),
        };
        let wins = if g.wins[s] > 0 { format!("{}WON {}", if score.is_empty() { "" } else { "   " }, g.wins[s]) } else { String::new() };
        c.text(v(x + 10.0, 45.0), &format!("{score}{wins}"), 9.0, wide - 44.0, Side::Middle, if on { hex(0x3a4a2c) } else { dim });
    }
    let mine = e.seat == Some(g.turn as usize) && g.over.is_none();
    match g.kind {
        Kind::Chess | Kind::Draughts | Kind::Reversi => {
            c.slab(BOARD.center(), BOARD.size() + 22.0, 6.0, hex(0x3a2217), 1.0);
            let moves = if mine { g.moves() } else { vec![] };
            for n in 0..64u8 {
                let p = square(g, n, flip);
                let light = (n % 8 + n / 8) % 2 == 1;
                let tone = if g.kind == Kind::Reversi { hex(if light { 0x2c7a5a } else { 0x28704f }) } else { hex(if light { 0xe2cfa6 } else { 0x8a5a38 }) };
                c.slab(p, v(63.0, 63.0), 0.0, tone, 1.0);
                if g.last.contains(&n) { c.slab(p, v(63.0, 63.0), 0.0, gold, 0.28) }
                if e.picked == Some(n) { c.slab(p, v(63.0, 63.0), 0.0, hex(0x3dffb0), 0.55) }
                if e.over == Some(Hit::Square(n)) && mine { c.ring(p, 27.0, 3.0, Vec3::ONE, 0.7) }
                let to = moves.iter().any(|m| match m { Move::Put(t) => *t == n, Move::Step { from, to } => *to == n && e.picked == Some(*from), _ => false });
                let from = e.picked.is_none() && moves.iter().any(|m| matches!(m, Move::Step { from, .. } if *from == n));
                if to { c.disc(p, if g.kind == Kind::Reversi { 8.0 } else { 11.0 }, hex(0x3dffb0), 0.75) }
                if from { c.ring(p, 29.0, 2.0, hex(0x3dffb0), 0.6) }
            }
            if g.kind == Kind::Chess && g.over.is_none() && g.in_check(g.turn) {
                let king = if g.turn == 0 { 6 } else { -6 };
                if let Some(at) = g.board.iter().position(|b| *b == king) {
                    c.ring(square(g, at as u8, flip), 30.0, 5.0, hex(0xff3a4a), 1.0);
                }
            }
        }
        Kind::Four => {
            let cell = BOARD.width() / 7.0;
            c.slab(v(BOARD.center().x, BOARD.max.y - 36.0 - cell * 3.0), v(BOARD.width() + 20.0, cell * 6.0 + 20.0), 14.0, hex(0x24489c), 1.0);
            for n in 0..42u8 {
                let p = square(g, n, false);
                c.disc(p, cell * 0.41, hex(0x122450), 1.0);
                if g.over.is_some_and(|o| o < g.players) && g.last.contains(&n) { c.ring(p, cell * 0.44, 5.0, gold, 1.0) }
            }
            if let (true, Some(Hit::Square(x))) = (mine, e.over) {
                let at = v(BOARD.min.x + (x as f32 + 0.5) * cell, 104.0);
                c.disc(at, cell * 0.3, hex(side_color(g.kind, g.turn as usize)), 0.9);
            }
        }
        Kind::LastCard => {
            for k in (0..g.pack.len().min(5)).rev() {
                let o = Vec2::splat(-(k as f32) * 1.5);
                card(c, Rect { min: PACK.min + o, max: PACK.max + o }, None, 1.0);
            }
            c.text(v(PACK.center().x, 382.0), &if mine && g.count > 0 { format!("TAKE {}", g.count) } else if mine { "TAKE ONE".into() } else { format!("{} LEFT", g.pack.len()) }, 10.0, 120.0, Side::Middle, if mine { hex(0x3dffb0) } else { dim });
            if let Some(f) = g.pile.last() { card(c, PILE, Some(*f), 1.0) }
            c.text(v(558.0, 262.0), "GO ON WITH", 9.0, 90.0, Side::Middle, dim);
            c.slab(v(558.0, 298.0), v(46.0, 46.0), 8.0, ink, 1.0);
            suit(c, v(558.0, 298.0), g.mark, 16.0);
            for s in (0..n).filter(|s| Some(*s) != e.seat) {
                let x = TABLE / n as f32 * (s as f32 + 0.5);
                let count = g.hands[s].len().min(12);
                for k in 0..count {
                    card(c, Rect::from_center_size(v(x + (k as f32 - (count as f32 - 1.0) * 0.5) * 11.0, 112.0), v(36.0, 52.0)), None, 1.0);
                }
            }
            if let Some(h) = e.seat.and_then(|s| g.hands.get(s)) {
                for (k, (mut r, f)) in hand(h.len()).zip(h).enumerate() {
                    let can = mine && g.goes(*f);
                    let up = if e.picked == Some(k as u8) { 34.0 } else if can { 14.0 } else { 0.0 } + if e.over == Some(Hit::Card(k as u8)) { 8.0 } else { 0.0 };
                    (r.min.y, r.max.y) = (r.min.y - up, r.max.y - up);
                    card(c, r, Some(*f), if can || !mine { 1.0 } else { 0.62 });
                }
            }
        }
        Kind::Pairs => {
            for k in 0..24 {
                let r = pair(k);
                match g.board[k] {
                    0 => {
                        let up = g.last.contains(&(k as u8));
                        card(c, r, up.then_some(g.pack[k]), 1.0);
                        if !up && mine && e.over == Some(Hit::Square(k as u8)) { c.ring(r.center(), 30.0, 4.0, Vec3::ONE, 0.9) }
                    }
                    w => {
                        c.slab(r.center(), r.size(), 8.0, hex(0x0f2c23), 0.7);
                        suit(c, r.center(), g.pack[k] / 13, 12.0);
                        c.text(r.center() + v(0.0, 34.0), e.names.get(w as usize - 1).map_or("", |n| n), 8.0, 76.0, Side::Middle, dim);
                    }
                }
            }
        }
        Kind::Dice => {
            let mid = v(380.0, 300.0);
            c.slab(mid + 7.0, v(190.0, 190.0), 34.0, Vec3::ZERO, 0.4);
            c.slab(mid, v(190.0, 190.0), 34.0, if g.rolled == 1 { hex(0xff8a7a) } else { hex(0xfaf5e8) }, 1.0);
            let dots: &[(f32, f32)] = match g.rolled { 1 => &[(0.0, 0.0)], 2 => &[(-1.0, -1.0), (1.0, 1.0)], 3 => &[(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)], 4 => &[(-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0)], 5 => &[(-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (0.0, 0.0)], 6 => &[(-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, 0.0), (1.0, 0.0)], _ => &[] };
            for (x, y) in dots { c.disc(mid + v(*x, *y) * 52.0, 17.0, hex(0x1d2230), 1.0) }
            c.text(v(380.0, 440.0), &if g.pot > 0 { format!("{} SO FAR", g.pot) } else if g.rolled == 1 { "A ONE: ALL OF IT GONE".into() } else { "NOTHING ROLLED YET".into() }, 18.0, 500.0, Side::Middle, ink);
        }
        Kind::Darts => {}
    }
    let words = status(g, e);
    c.text(v(380.0, 616.0), &words.0, 16.0, 700.0, Side::Middle, if mine || g.over.is_some() { gold } else { ink });
    c.text(v(380.0, 641.0), words.1, 9.5, 720.0, Side::Middle, dim);
    knobs(c, g, e);
}

fn status(g: &Game, e: &Eyes) -> (String, &'static str) {
    let name = |s: u8| e.names.get(s as usize).cloned().unwrap_or_default();
    let who = match g.over {
        Some(w) if w >= g.players => "NOBODY WINS".into(),
        Some(w) if e.seat == Some(w as usize) => "YOU WIN".into(),
        Some(w) => format!("{} WINS", name(w)),
        None if e.eight => "WHICH SUIT NOW?".into(),
        None if e.seat == Some(g.turn as usize) => "YOUR TURN".into(),
        None => format!("IT IS {}'S TURN", name(g.turn)),
    };
    let late = e.seat.is_some_and(|s| s >= g.players as usize);
    (who, if late { "YOU ARE IN THE NEXT GAME: PRESS NEW GAME WHEN THIS ONE IS OVER" } else { g.kind.rules() })
}

fn side_color(kind: Kind, s: usize) -> u32 {
    match kind { Kind::Four => [0xffd23a, 0xff4a4a][s % 2], Kind::Reversi => [0x15161a, 0xf6f2e8][s % 2], _ => SIDES[s % 6] }
}

fn knobs(c: &mut Canvas, g: &Game, e: &Eyes) {
    for b in buttons(g, e.eight) {
        let over = e.over == Some(b.hit);
        let tone = if b.lit { hex(0xffd35a) } else { hex(0x0f2c23) };
        c.slab(b.at.center(), b.at.size(), 7.0, if over { tone.lerp(Vec3::ONE, 0.25) } else { tone }, 1.0);
        if let Hit::Suit(s) = b.hit { suit(c, b.at.center(), s, 21.0) }
        c.text(b.at.center(), &b.words, if b.at.height() > 50.0 { 19.0 } else { 11.0 }, b.at.width() - 10.0, Side::Middle, if b.lit { hex(0x17241c) } else { hex(0xf3ead9) });
        if b.hit == Hit::Players(-1) {
            c.text(b.at.center() + Vec2::new(68.0, 0.0), &format!("{} PLAYERS", g.players), 10.0, 92.0, Side::Middle, hex(0xf3ead9));
        }
    }
}

/// The dartboard and the slates beside it.
fn wall(c: &mut Canvas, g: &Game, e: &Eyes) {
    let v = Vec2::new;
    c.px.fill(hex(0x2b1a12));
    c.slab(DARTS * 0.5, DARTS - 16.0, 10.0, hex(0x4a2f20), 1.0);
    c.disc(MIDDLE, RADIUS * 1.26, hex(0x14120f), 1.0);
    let (black, cream, red, green) = (hex(0x1a1a1c), hex(0xe9dcb8), hex(0xb83232), hex(0x2f7d4a));
    let out = RADIUS * 1.02;
    let mut paint = c.px.clone();
    for y in (MIDDLE.y - out) as usize..(MIDDLE.y + out) as usize {
        for x in (MIDDLE.x - out) as usize..(MIDDLE.x + out) as usize {
            // Four looks at each point keep the wires smooth.
            let mut sum = Vec3::ZERO;
            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let q = (v(x as f32 + ox, y as f32 + oy) - MIDDLE) / RADIUS;
                let r = q.length();
                let a = (q.x.atan2(-q.y) / TAU * 20.0 + 0.5).rem_euclid(20.0);
                let odd = a as usize % 2 == 1;
                let wire = RINGS.iter().any(|e| (r - e).abs() < 0.005) || r > RINGS[1] && r <= 1.0 && (a.fract().min(1.0 - a.fract()) * r * TAU / 20.0) < 0.004;
                sum += match RINGS.iter().position(|e| r <= *e) {
                    _ if wire => hex(0xb9bec6),
                    Some(0) => red,
                    Some(1) => green,
                    Some(3 | 5) => if odd { green } else { red },
                    Some(_) => if odd { cream } else { black },
                    None => hex(0x14120f),
                };
            }
            paint[y * c.w + x] = sum * 0.25;
        }
    }
    c.px = paint;
    for (k, n) in AROUND.iter().enumerate() {
        let a = k as f32 / 20.0 * TAU;
        c.text(MIDDLE + v(a.sin(), -a.cos()) * RADIUS * 1.13, &n.to_string(), 17.0, 30.0, Side::Middle, hex(0xf3ead9));
    }
    for (k, (x, y)) in g.darts.iter().enumerate() {
        let p = MIDDLE + v(*x as f32, -*y as f32) / 1000.0 * RADIUS;
        c.disc(p + 3.0, 6.0, Vec3::ZERO, 0.4);
        for a in 0..4 {
            let d = Vec2::from_angle(0.6 + k as f32 + a as f32 * TAU / 4.0) * 13.0;
            c.line(p, p + d, 4.0, hex([0x35d6d0, 0xff7ac8, 0xffd23a][k % 3]), 1.0);
        }
        c.disc(p, 3.5, Vec3::ONE, 1.0);
    }
    // Slates: who has how much left.
    for s in 0..g.players as usize {
        let (x, y) = (if s % 2 == 0 { 80.0 } else { 800.0 }, 90.0 + (s / 2) as f32 * 122.0);
        let on = g.turn as usize == s && g.over.is_none() || g.over == Some(s as u8);
        c.slab(v(x, y), v(136.0, 108.0), 6.0, hex(if on { 0x34463e } else { 0x1d2522 }), 1.0);
        c.text(v(x, y - 34.0), e.names.get(s).map_or("", |n| n), 12.0, 124.0, Side::Middle, if on { hex(0xffd35a) } else { hex(0xd8e0da) });
        c.text(v(x, y + 4.0), &g.points[s].to_string(), 34.0, 120.0, Side::Middle, hex(0xf6f6ee));
        if g.wins[s] > 0 {
            c.text(v(x, y + 40.0), &format!("WON {}", g.wins[s]), 9.0, 120.0, Side::Middle, hex(0xa9b6a4));
        }
    }
    let last = g.darts.iter().map(|d| ring(d.0, d.1).1).collect::<Vec<_>>().join("   ");
    c.text(v(440.0, 19.0), &last, 13.0, 460.0, Side::Middle, hex(0xf3ead9));
    c.text(v(440.0, 574.0), &format!("{}   {}", status(g, e).0, g.kind.rules()), 9.5, 460.0, Side::Middle, hex(0xffd35a));
    knobs(c, g, e);
}

// ---- Playing --------------------------------------------------------------------------------

/// Who sits at a table by name, and whoever fills up the rest.
fn names(session: &Session, queue: &[u8], g: &Game) -> Vec<String> {
    const OTHERS: [&str; 6] = ["TUBE", "FADER", "HUM", "RIBBON", "SPOOL", "VALVE"];
    (0..g.players as usize).map(|s| queue.get(s).map_or(OTHERS[s].into(), |w| name_of(session, *w))).collect()
}

#[derive(Resource, Default)]
pub struct Tables {
    visit: u32,
    picked: Option<u8>,
    eight: Option<u8>,
    sure: Option<(Hit, f32)>,
    /// What each table was like when it was last looked at: when that changed, and by how much.
    seen: HashMap<Id, (u32, f32)>,
    thinking: Option<(Id, u32, JoinHandle<Option<Move>>)>,
}

impl Tables {
    /// What this player sees of a table.
    pub fn eyes(&self, session: &Session, id: Id, me: &Me, desk: &Desk) -> Option<Eyes> {
        let shared = session.studio.things.get(&id)?.shared.as_ref()?;
        let g = shared.game()?;
        let here = me.desk == Some(id);
        let seat = shared.seat(session.me).filter(|_| here);
        let eight = self.eight.is_some() && here;
        Some(Eyes { seat, picked: self.picked.filter(|_| here), eight, over: desk.cursor.filter(|_| here).and_then(|p| hit(g, seat, eight, p)).filter(|h| !matches!(h, Hit::Throw(..))), names: names(session, &shared.queue, g), people: shared.queue.len() })
    }
}

#[allow(clippy::too_many_arguments)]
pub fn play(time: Res<Time>, mouse: Res<ButtonInput<MouseButton>>, menu: Res<Menu>, desk: Res<Desk>, mut t: ResMut<Tables>, mut me: ResMut<Me>, mut session: ResMut<Session>, mut sound: ResMut<Sound>) {
    let (t, session, sound) = (&mut *t, &mut *session, &mut *sound);
    let now = time.elapsed_secs();
    if t.visit != session.visit {
        *t = Tables { visit: session.visit, ..default() };
    }
    // Taken away, or no longer this player's: up again.
    if let Some(id) = me.desk
        && session.studio.things.get(&id).is_none_or(|t| t.shared.is_none())
    {
        me.desk = None;
    }
    // What happened at every table, and who has to do something there.
    let all: Vec<(Id, u32, Game, Vec<u8>)> = session.studio.things.iter().filter_map(|(id, t)| { let s = t.shared.as_ref()?; Some((*id, s.rev, s.game()?.clone(), s.queue.clone())) }).collect();
    t.seen.retain(|id, _| all.iter().any(|a| a.0 == *id));
    for (id, rev, g, queue) in &all {
        let was = t.seen.get(id).copied();
        if was.is_none_or(|w| w.0 != *rev) {
            t.seen.insert(*id, (*rev, now));
            let at = reach::place(&session.studio, *id).map(|p| p.translation + Vec3::Y * 0.7);
            if was.is_some() && !(g.last.is_empty() && g.darts.is_empty() && g.pile.len() < 2 && g.rolled == 0) {
                let fx = match g.kind { Kind::Darts => Fx::PlugIn, Kind::Dice => Fx::Clunk, Kind::LastCard | Kind::Pairs => Fx::Step, _ => Fx::Put };
                sound.fx(fx, at, 0.5);
            }
            if me.desk == Some(*id) && was.is_some() {
                let seat = queue.iter().position(|w| *w == session.me);
                (t.picked, t.eight) = (t.picked.filter(|p| g.kind == Kind::Draughts && g.mark == *p), None);
                // The one that has to jump on is picked up already.
                if g.kind == Kind::Draughts && g.mark != 255 && seat == Some(g.turn as usize) { t.picked = Some(g.mark) }
                if let Some(w) = g.over {
                    let won = seat == Some(w as usize);
                    sound.fx(if won { Fx::Coin } else { Fx::Click }, at, if won { 0.8 } else { 0.4 });
                    sound.felt = if won { 0.8 } else { 0.3 };
                }
            }
        }
        // Nobody sits there: they move, once somebody does. (Only the host's do, for everybody.)
        let since = t.seen.get(id).map_or(0.0, |s| now - s.1);
        let wait = match g.kind { Kind::Darts => 1.1, Kind::Pairs => 1.3, Kind::Dice => 1.0, _ => 0.7 };
        if session.me == 0 && !session.is_guest() && !queue.is_empty() && g.over.is_none() && g.turn as usize >= queue.len() && since > wait && t.thinking.is_none() {
            let g = g.clone();
            t.thinking = Some((*id, *rev, std::thread::spawn(move || g.bot())));
        }
    }
    if t.thinking.as_ref().is_some_and(|h| h.2.is_finished())
        && let Some((id, rev, h)) = t.thinking.take()
        && let Ok(Some(go)) = h.join()
        && let Some((.., g, _)) = all.iter().find(|a| (a.0, a.1) == (id, rev))
    {
        session.act(Op::At { id, say: Say::Play { seat: g.turn, go } }, sound);
    }

    // This player.
    let Some(id) = me.desk.filter(|_| !menu.busy()) else {
        (t.picked, t.eight, t.sure) = (None, None, None);
        return;
    };
    let Some((_, _, g, queue)) = all.into_iter().find(|a| a.0 == id) else { return };
    let seat = queue.iter().position(|w| *w == session.me);
    if mouse.just_pressed(MouseButton::Right) {
        (t.picked, t.eight) = (None, None);
    }
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(h) = desk.cursor.and_then(|p| hit(&g, seat, t.eight.is_some(), p)) else {
        t.eight = None;
        return;
    };
    let new = |kind: Kind, players: u8| Move::New { kind, players: players.max(queue.len() as u8).clamp(2, kind.most()), seed: oz_net::random_u64() as u32 };
    let start = match h {
        Hit::Again => Some(new(g.kind, g.players)),
        Hit::Game(k) => Some(new(k, if k.most() > 2 { 3 } else { 2 })),
        Hit::Players(d) => Some(Move::New { kind: g.kind, players: (g.players as i8 + d).clamp(2, g.kind.most() as i8) as u8, seed: oz_net::random_u64() as u32 }),
        _ => None,
    };
    if let Some(go) = start {
        // A game that is going on is not wiped off the table by one slip of the hand.
        let begun = g.over.is_none() && (!g.last.is_empty() || g.pile.len() > 1 || !g.darts.is_empty() || g.rolled > 0);
        if begun && t.sure.is_none_or(|s| s.0 != h || now - s.1 > 4.0) {
            t.sure = Some((h, now));
            session.notes.push("THIS GAME IS NOT OVER. PRESS IT AGAIN TO START ANEW".into());
            sound.fx(Fx::Tick, None, 0.4);
            return;
        }
        (t.sure, t.picked, t.eight) = (None, None, None);
        session.act(Op::At { id, say: Say::Play { seat: seat.unwrap_or(0) as u8, go } }, sound);
        sound.fx(Fx::Click, None, 0.5);
        return;
    }
    if g.over.is_some() || seat != Some(g.turn as usize) {
        sound.fx(Fx::Tick, None, 0.15);
        return;
    }
    let moves = g.moves();
    let go = match h {
        Hit::Square(n) => match g.kind {
            Kind::Chess | Kind::Draughts => {
                let step = t.picked.map(|from| Move::Step { from, to: n }).filter(|m| moves.contains(m));
                if step.is_none() {
                    let can = moves.iter().any(|m| matches!(m, Move::Step { from, .. } if *from == n));
                    t.picked = can.then_some(n).filter(|n| t.picked != Some(*n));
                    sound.fx(if can { Fx::Lift } else { Fx::Tick }, None, 0.3);
                }
                step
            }
            _ => Some(Move::Put(n)).filter(|m| moves.contains(m)),
        },
        Hit::Card(n) => {
            let c = g.hands[g.turn as usize].get(n as usize).copied();
            match c {
                Some(c) if !g.goes(c) => {
                    session.notes.push(if g.count > 0 { "ONLY ANOTHER TWO SAVES YOU" } else { "SAME SUIT OR SAME NUMBER" }.into());
                    None
                }
                Some(c) if c % 13 == 7 => {
                    (t.eight, t.picked) = (Some(n), Some(n));
                    None
                }
                Some(c) => Some(Move::Card(n, c / 13)),
                None => None,
            }
        }
        Hit::Suit(s) => t.eight.map(|n| Move::Card(n, s)),
        Hit::Pack => Some(Move::Draw),
        Hit::Roll => Some(Move::Roll),
        Hit::Keep => (g.pot > 0).then_some(Move::Keep),
        Hit::Throw(x, y) => {
            let left = g.points[g.turn as usize] - ring(x, y).0;
            session.notes.push(format!("{}{}", ring(x, y).1, if left < 0 { ": TOO MANY, THE TURN COUNTS FOR NOTHING" } else { "" }));
            sound.felt = 0.4;
            Some(Move::Throw(x, y))
        }
        _ => None,
    };
    if let Some(go) = go {
        t.picked = None;
        t.eight = None;
        session.act(Op::At { id, say: Say::Play { seat: g.turn, go } }, sound);
    }
}

// ---- Pieces ---------------------------------------------------------------------------------

/// A man on a board: at which table, on which square, what it is.
#[derive(Component)]
pub struct Piece {
    table: Id,
    at: u8,
    what: (u8, usize),
}

#[derive(Resource, Default)]
pub struct Box_(HashMap<(u8, usize), Baked>);

/// What stands on a square: its shape, and whose it is.
fn what(g: &Game, v: i8) -> (u8, usize) {
    match g.kind {
        Kind::Chess => (v.unsigned_abs(), (v < 0) as usize),
        Kind::Draughts => (6 + v.unsigned_abs(), (v < 0) as usize),
        Kind::Reversi => (9, v as usize - 1),
        _ => (10, v as usize - 1),
    }
}

/// Turned on a lathe, in metres.
fn carve(kind: u8, side: usize) -> Shape {
    let mut s = Shape::default();
    let z = Vec3::ZERO;
    let tone = match kind { 9 => hex([0x15161a, 0xf6f2e8][side]), 10 => hex([0xffc81e, 0xe8322e][side]), _ => hex([0xf0e2c0, 0x35211a][side]) };
    let foot = [(0.0, 0.0), (0.021, 0.0), (0.022, 0.006), (0.017, 0.011), (0.012, 0.015)];
    let mut turned = |rest: &[(f32, f32)]| {
        let line: Vec<(f32, f32)> = foot.iter().chain(rest).copied().collect();
        s.lathe(Gloss, z, &line, 28, 0.0, tone);
    };
    match kind {
        1 => turned(&[(0.0065, 0.026), (0.011, 0.029), (0.0065, 0.031), (0.0105, 0.037), (0.0085, 0.043), (0.0, 0.046)]),
        2 => {
            turned(&[(0.011, 0.02), (0.0, 0.022)]);
            // A horse's head: a neck that leans, a long face, two ears.
            s.slab(Gloss, Vec3::new(0.0, 0.032, 0.003), Vec3::new(0.013, 0.03, 0.017), 0.005, tone);
            s.with(Transform::from_xyz(0.0, 0.048, -0.004).with_rotation(Quat::from_rotation_x(0.45)), |s| { s.slab(Gloss, z, Vec3::new(0.012, 0.014, 0.030), 0.005, tone); });
            for x in [-0.004, 0.004] { s.lathe(Gloss, Vec3::new(x, 0.052, 0.006), &[(0.0032, 0.0), (0.0, 0.009)], 8, 0.0, tone); }
        }
        3 => turned(&[(0.0065, 0.036), (0.012, 0.039), (0.0065, 0.042), (0.0105, 0.050), (0.0075, 0.058), (0.0022, 0.063), (0.003, 0.066), (0.0, 0.068)]),
        4 => {
            turned(&[(0.0105, 0.036), (0.0145, 0.039), (0.0145, 0.050), (0.010, 0.050), (0.010, 0.046), (0.0, 0.046)]);
            for k in 0..5 { let a = k as f32 / 5.0 * TAU; s.slab(Gloss, Vec3::new(a.cos() * 0.0118, 0.052, a.sin() * 0.0118), Vec3::splat(0.005), 0.001, tone); }
        }
        5 => {
            turned(&[(0.007, 0.046), (0.013, 0.050), (0.007, 0.053), (0.0095, 0.060), (0.0135, 0.071), (0.0, 0.069)]);
            for k in 0..8 { let a = k as f32 / 8.0 * TAU; s.ball(Gloss, Vec3::new(a.cos() * 0.0122, 0.072, a.sin() * 0.0122), Vec3::splat(0.0024), tone); }
            s.ball(Gloss, Vec3::Y * 0.073, Vec3::splat(0.0045), tone);
        }
        6 => {
            turned(&[(0.0075, 0.050), (0.0135, 0.054), (0.0075, 0.057), (0.0105, 0.066), (0.0135, 0.075), (0.006, 0.079), (0.0, 0.080)]);
            s.slab(Gloss, Vec3::Y * 0.087, Vec3::new(0.0036, 0.016, 0.0036), 0.001, tone).slab(Gloss, Vec3::Y * 0.088, Vec3::new(0.012, 0.0036, 0.0036), 0.001, tone);
        }
        7 | 8 => {
            for k in 0..kind - 6 {
                let y = Vec3::Y * k as f32 * 0.0125;
                s.lathe(Gloss, y, &[(0.0, 0.0), (0.028, 0.0), (0.030, 0.003), (0.030, 0.009), (0.028, 0.012), (0.024, 0.012), (0.022, 0.0095), (0.0, 0.0095)], 36, 0.0, tone);
            }
            if kind == 8 { s.lathe(Metal, Vec3::Y * 0.0222, &[(0.018, 0.0), (0.016, 0.003), (0.012, 0.003), (0.010, 0.0)], 30, 0.0, hex(0xe0b04a)); }
        }
        9 => {
            s.lathe(Gloss, z, &[(0.0, 0.0), (0.027, 0.0), (0.030, 0.0045)], 36, 0.0, hex([0xf6f2e8, 0x15161a][side]));
            s.lathe(Gloss, z, &[(0.030, 0.0045), (0.027, 0.009), (0.0, 0.010)], 36, 0.0, tone);
        }
        _ => {
            s.lathe(Gloss, z, &[(0.0, 0.0), (0.033, 0.0), (0.035, 0.003), (0.035, 0.008), (0.032, 0.010), (0.024, 0.010), (0.022, 0.0075), (0.0, 0.0075)], 36, 0.0, tone);
        }
    }
    s
}

/// Puts the men where the game says they are; they slide there.
#[allow(clippy::too_many_arguments)]
pub fn pieces(mut commands: Commands, time: Res<Time>, session: Res<Session>, me: Res<Me>, looks: Option<Res<Looks>>, mut set: ResMut<Box_>, mut meshes: ResMut<Assets<Mesh>>, mut all: Query<(Entity, &mut Piece, &mut Transform)>) {
    let Some(looks) = looks else { return };
    let ease = 1.0 - (-time.delta_secs() * 11.0).exp();
    let mut used: Vec<(Id, u8)> = Vec::new();
    let games: HashMap<Id, (&Game, Option<usize>, Transform, Vec2)> = session.studio.things.iter().filter_map(|(id, t)| {
        let shared = t.shared.as_ref()?;
        let (at, size) = screen(&session.studio, *id)?;
        Some((*id, (shared.game().filter(|g| matches!(g.kind, Kind::Chess | Kind::Draughts | Kind::Reversi | Kind::Four))?, shared.seat(session.me).filter(|_| me.desk == Some(*id)), at, size)))
    }).collect();
    let spot = |g: &Game, seat: Option<usize>, at: &Transform, size: Vec2, n: u8| {
        let p = square(g, n, turned(g, seat)) / TABLE - 0.5;
        at.transform_point(Vec3::new(p.x * size.x, -p.y * size.y, 0.001))
    };
    // One that moved is still the same one.
    for (_, mut p, _) in &mut all {
        let Some((g, ..)) = games.get(&p.table) else { continue };
        if let [from, to] = g.last[..]
            && p.at == from
            && g.kind != Kind::Four
            && g.board[from as usize] == 0
            && what(g, g.board[to as usize].max(-6)) == p.what
        {
            p.at = to;
        }
    }
    for (e, p, mut at) in &mut all {
        let there = games.get(&p.table).filter(|g| g.0.board.get(p.at as usize).is_some_and(|v| *v != 0 && what(g.0, *v) == p.what) && !used.contains(&(p.table, p.at)));
        let Some((g, seat, place, size)) = there else {
            commands.entity(e).despawn();
            continue;
        };
        used.push((p.table, p.at));
        let to = spot(g, *seat, place, *size, p.at);
        let gap = to - at.translation;
        // (Lifted a little on the way.)
        let flat = Vec2::new(gap.x, gap.z).length();
        at.translation += gap * ease + Vec3::Y * (flat * ease * 0.5).min(0.02);
        let front = if g.kind == Kind::Chess && (p.what.1 == 1) != turned(g, *seat) { TAU * 0.5 } else { 0.0 };
        at.rotation = place.rotation * Quat::from_rotation_x(TAU * 0.25) * Quat::from_rotation_y(front);
    }
    for (id, (g, seat, place, size)) in &games {
        for (n, v) in g.board.iter().enumerate().filter(|b| *b.1 != 0 && !used.contains(&(*id, b.0 as u8))) {
            let what = what(g, *v);
            let baked = set.0.entry(what).or_insert_with(|| carve(what.0, what.1).meshes(&mut meshes));
            let lift = if g.last.contains(&(n as u8)) { 0.09 } else { 0.0 };
            let e = commands.spawn((Piece { table: *id, at: n as u8, what }, Transform::from_translation(spot(g, *seat, place, *size, n as u8) + Vec3::Y * lift), Visibility::Inherited)).id();
            baked.spawn(&mut commands, &looks, e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{starts, studio::{Place, Thing}};

    /// Every game can be played to its end by clicking on what is on the table, from either
    /// side, and every picture of it can be painted.
    #[test]
    fn every_move_has_a_place_to_click() {
        for kind in Kind::TABLE.into_iter().chain([Kind::Darts]) {
            let mut g = Game::start(kind, kind.most().min(3), 5, vec![]);
            let size = if kind == Kind::Darts { DARTS } else { Vec2::splat(TABLE) };
            let mut c = Canvas::new(size.x as usize, size.y as usize, Vec3::ZERO);
            for k in 0..400 {
                let Some(m) = g.bot() else { break };
                let seat = Some(g.turn as usize);
                let flip = turned(&g, seat);
                let at = |n: u8| square(&g, n, flip);
                let clicks: Vec<(Vec2, Hit, bool)> = match m {
                    Move::Step { from, to } => vec![(at(from), Hit::Square(from), false), (at(to), Hit::Square(to), false)],
                    Move::Put(n) if kind == Kind::Pairs => vec![(pair(n as usize).center(), Hit::Square(n), false)],
                    Move::Put(n) => vec![(at(n), Hit::Square(n), false)],
                    Move::Card(n, s) => {
                        let r = hand(g.hands[g.turn as usize].len()).nth(n as usize).unwrap();
                        vec![(r.min + 5.0, Hit::Card(n), false), (buttons(&g, true).iter().find(|b| b.hit == Hit::Suit(s)).unwrap().at.center(), Hit::Suit(s), true)]
                    }
                    Move::Draw => vec![(PACK.center(), Hit::Pack, false)],
                    Move::Roll | Move::Keep => { let h = if m == Move::Roll { Hit::Roll } else { Hit::Keep }; vec![(buttons(&g, false).iter().find(|b| b.hit == h).unwrap().at.center(), h, false)] }
                    _ => vec![],
                };
                for (p, h, eight) in clicks {
                    assert_eq!(hit(&g, seat, eight, p), Some(h), "{kind:?} {m:?}");
                }
                if k % 40 == 0 {
                    paint(&mut c, &g, &Eyes { seat, names: vec!["ONE".into(), "TWO".into(), "THREE".into()], people: 1, picked: Some(3), eight: k % 80 == 0, over: Some(Hit::Square(4)) });
                }
                assert!(g.play(g.turn as usize, m));
            }
            paint(&mut c, &g, &Eyes { names: vec!["ONE".into(); 3], ..Eyes::default() });
            let all = buttons(&g, true);
            for (n, b) in all.iter().enumerate() {
                assert!(b.at.min.cmpge(Vec2::ZERO).all() && b.at.max.cmple(size).all(), "{kind:?} {:?}", b.hit);
                assert!(all[n + 1..].iter().all(|o| o.at.intersect(b.at).is_empty()), "{kind:?} {:?}", b.hit);
            }
        }
        for side in 0..2 { for k in 1..=10 { assert!(!carve(k, side).is_empty()) } }
    }

    /// Whoever sits down looks at the middle of it, and sees all of it.
    #[test]
    fn everything_shared_can_be_seen_from_its_seat() {
        let mut s = starts::empty();
        for (n, key) in ["computer", "games_table", "dartboard", "arcade", "arcade_duo", "arcade_table", "pinball"].into_iter().enumerate() {
            let item = find(key).unwrap();
            let id = n as u32 + 1;
            let y = if item.on == crate::things::On::Wall { 1.5 } else { 0.0 };
            assert!(s.apply(&Op::Add { id, thing: Thing::new(key, Place::Room { at: [0.5, y, -0.5], yaw: 0.7 }) }), "{key}");
            assert!(s.things[&id].shared.is_some());
            let (at, size) = screen(&s, id).unwrap();
            for aspect in [1.25, 1.78] {
                let (from, turn) = view(&s, id, 0, 1.13, aspect).unwrap();
                for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                    let p = turn.inverse() * (at.transform_point(Vec3::new(x * size.x, y * size.y, 0.0)) - from);
                    let k = (1.13f32 * 0.5).tan() * -p.z;
                    assert!(p.z < 0.0 && p.x.abs() <= k * aspect && p.y.abs() <= k, "{key} {aspect}: a corner is out of sight {p}");
                }
            }
        }
    }
}
