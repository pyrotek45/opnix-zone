//! What is on the glass while driving: light plates with dark writing, and keycaps for only
//! those controls the machine is wired to.

use crate::{controls::Job, drive::View, game::{Game, Screen}, ui::*};
use crate::{lobby, net::Phase, play::{Board, Play}};
use bevy::prelude::*;
use oz_brick::{build::Source, control::Ctl, level::{Level, Sport}, sim::{Out, PATIENCE}};

/// A bar showing what is left of machine `m`.
fn health(q: &mut Pen, m: usize, wide: f32, high: f32) {
    q.node(Node { border_radius: BorderRadius::MAX, width: px(wide), height: px(high), ..default() }, BackgroundColor(DIM), |q| {
        q.c.spawn((Node { border_radius: BorderRadius::MAX, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(GREEN), Live::Health(m)));
    });
}

fn why(o: Option<Out>) -> &'static str {
    match o { Some(Out::Broken) => "broken", Some(Out::Gone) => "thrown out", Some(Out::Still) => "counted out", None => "out" }
}

#[derive(Component)]
pub struct Hud;

/// The bits that change all the time.
#[derive(Component)]
pub enum Live {
    Clock,
    /// How far along the level.
    Way,
    /// A keycap that lights while its control is pushed.
    Cap(Vec<Ctl>),
    /// How far somebody in the round has got.
    Racer(usize),
    /// What is left of a machine in a battle.
    Health(usize),
    /// A dot on the map of the track.
    Spot(usize),
    /// Time of this lap, or what is left of the game.
    Lap,
    /// "Wrong way", or how to be put back.
    Warn,
}

/// How big the map of a track is.
const MAP: Vec2 = Vec2::new(196.0, 128.0);

fn on_map(level: &Level, at: Vec3) -> Vec2 {
    let d = at - level.start;
    vec2(d.x, d.z).clamp(vec2(-97.0, -64.0), vec2(97.0, 64.0)) * 1.0 + MAP * 0.5 + 12.0
}

/// Which lap somebody is on, counting from one.
fn lap_of(play: &Play, b: &Board, m: usize) -> usize {
    let n = play.course.road.line.len().max(1);
    b.rows.get(m).map_or(1, |r| (r.way.max(0) as usize / n + 1).min(b.laps.max(1) as usize))
}

/// The colour of a team.
pub fn side(m: usize) -> Color {
    if oz_brick::sim::contest::team(m) == 0 { Color::srgb(0.89, 0.23, 0.18) } else { Color::srgb(0.12, 0.48, 0.78) }
}

/// What stands for a machine in lists and on the map: its team, its player's paint, or its own.
pub fn colour_of(play: &Play, players: Option<&[crate::net::Player]>, m: usize) -> Color {
    if play.course.sport == Sport::Football { return side(m) }
    if let Some(p) = players.and_then(|p| p.iter().find(|p| p.machine.map(|k| k as usize) == Some(m))) { return lobby::paint(p.paint) }
    lobby::paint(m as u8)
}

/// Short enough for a keycap.
pub fn cap_name(c: Ctl, key: &str, pad: bool) -> String {
    if !pad {
        return match key { "UP" => "↑".into(), "DOWN" => "↓".into(), "LEFT" => "←".into(), "RIGHT" => "→".into(), "SPACE" => "Space".into(), k => k.into() };
    }
    match c {
        Ctl::LUp => "Stick ↑", Ctl::LDown => "Stick ↓", Ctl::LLeft => "Stick ←", Ctl::LRight => "Stick →",
        c => c.name(),
    }.into()
}

/// Lays the plates out again, but only when what they say has changed.
pub fn draw(mut commands: Commands, g: Res<Game>, v: Res<View>, old: Query<Entity, With<Hud>>, mut was: Local<String>) {
    let play = g.play.as_ref().filter(|_| g.screen() == Screen::Drive);
    let Some(play) = play else {
        if !was.is_empty() { for e in &old { commands.entity(e).despawn() } was.clear() }
        return;
    };
    let fell = play.now.fell[play.me];
    let done = play.now.finished[play.me];
    let auto = play.pilot.is_some();
    let race = g.online.as_ref().filter(|o| o.room.phase == Phase::Drive);
    let contest = play.now.board.as_ref();
    let sport = play.course.sport;
    let started = play.wait <= 0.0;
    let count = if race.is_some() { g.countdown.clamp(-1, 9) } else if contest.is_some() && !play.is_remote() { play.wait.ceil().max(0.0) as i32 } else { -1 };
    let state = race.map(|_| (play.me, count, play.now.finished.clone(), play.now.fell.clone(), play.now.time < 0.8));
    let board = contest.map(|b| format!("{:?} {:?} {} {:?} {count} {started} {}", b.order, b.over, lap_of(play, b, play.me), b.rows.iter().map(|r| r.points as i32).collect::<Vec<_>>(), play.now.time < 0.8));
    let battle = play.is_battle();
    // Seconds left to move, once it gets serious.
    let still = play.now.idle.get(play.me).filter(|i| battle && !fell && done.is_none() && **i > PATIENCE * 0.45).map(|i| (PATIENCE - i).ceil().max(0.0) as i32);
    let outs = if battle { format!("{:?} {still:?}", play.now.out) } else { String::new() };
    let now = format!("{board:?} {} {} {} {fell} {done:?} {state:?} {} {outs} {:?} {:?}", play.id, v.help, v.pad, play.paused, play.now.checks.get(play.me), play.now.coins.get(play.me));
    if now == *was { return }
    *was = now;
    for e in &old { commands.entity(e).despawn() }
    let level = &*play.course;
    let build = &play.builds[play.me];
    let parts = build.parts.len();
    let passed = play.now.checks.get(play.me).map_or(0, |c| *c as usize);
    let mut put = |node: Node, inside: &mut dyn FnMut(&mut Pen)| {
        commands.spawn((Hud, Node { position_type: PositionType::Absolute, ..node })).with_children(|c| inside(&mut Pen { c }));
    };
    // Which level.
    put(Node { left: px(22.0), top: px(26.0), align_items: AlignItems::Stretch, column_gap: px(8.0), ..default() }, &mut |p| {
        p.plate(Node { width: px(74.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }, YELLOW, |q| {
            for x in [10.0, 42.0] {
                q.node(Node { border_radius: BorderRadius::top(px(4.0)), position_type: PositionType::Absolute, left: px(x), top: px(-7.0), width: px(22.0), height: px(8.0), ..default() }, BackgroundColor(YELLOW), |_| {});
            }
            q.text(if play.level == crate::maker::OWN { "★".to_string() } else if crate::game::is_puzzle(play.level) { "?".to_string() } else if battle { "vs".to_string() } else if let Some(b) = contest { (b.place(play.me) + 1).to_string() } else { play.level.to_string() }, 38.0, INK);
        });
        p.plate(padded(column(3.0), 18.0, 10.0), PLATE, |q| {
            q.text(level.name.clone(), 28.0, INK);
            q.text(level.place.name(), 17.0, SOFT);
        });
    });
    // The clock and how far there is to go.
    put(Node { width: Val::Percent(100.0), top: px(20.0), justify_content: JustifyContent::Center, ..default() }, &mut |p| {
        p.plate(Node { align_items: AlignItems::Center, width: px(if level.checks.is_empty() { 230.0 } else { 380.0 }), ..padded(column(6.0), 20.0, 8.0) }, PLATE, |q| {
            if let Some(b) = contest {
                q.text("0.0", 38.0, INK).insert(Live::Lap);
                let mine = b.rows.get(play.me).copied().unwrap_or_default();
                let say = match sport {
                    Sport::Laps if done.is_some() => "Home!".to_string(),
                    Sport::Laps => format!("Lap {} of {}", lap_of(play, b, play.me), b.laps),
                    Sport::Gold => format!("{:.0} gold studs", mine.points),
                    Sport::Hill => format!("{:.0} of {:.0} s on top", mine.points, oz_brick::sim::contest::HILL),
                    Sport::Football => { let of = |t: usize| b.rows.iter().enumerate().find(|(i, _)| oz_brick::sim::contest::team(*i) == t).map_or(0.0, |r| r.1.points); format!("Red {:.0}  :  {:.0} Blue", of(0), of(1)) }
                    _ => format!("{} still on it", play.now.fell.iter().filter(|f| !**f).count()),
                };
                q.text(say, 21.0, INK);
                if mine.last > 0.0 { q.text(format!("last {:.2}   best {:.2}", mine.last, mine.best), 16.0, SOFT); }
                return;
            }
            q.text("0.0", 38.0, INK).insert(Live::Clock);
            if battle { return health(q, play.me, 190.0, 16.0) }
            q.node(Node { border_radius: BorderRadius::MAX, width: Val::Percent(100.0), height: px(10.0), ..default() }, BackgroundColor(DIM), |q| {
                q.c.spawn((Node { border_radius: BorderRadius::MAX, width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(GREEN), Live::Way));
                // Where the checkpoints are on the way.
                for (i, c) in level.checks.iter().enumerate() {
                    let far = (c.at.x - level.start.x) / level.length().max(1.0) * 100.0;
                    q.node(Node { border_radius: BorderRadius::all(px(2.0)), position_type: PositionType::Absolute, left: Val::Percent(far), top: px(-3.0), width: px(6.0), height: px(16.0), margin: UiRect::left(px(-3.0)), ..default() }, BackgroundColor(if i < passed { GREEN } else { YELLOW }), |_| {});
                }
            });
            if !level.coins.is_empty() { q.row(6.0, |q| { q.node(Node { border_radius: BorderRadius::MAX, width: px(15.0), height: px(15.0), ..default() }, BackgroundColor(GOLD), |_| {}); q.text(format!("{} / {}", play.now.coins.get(play.me).copied().unwrap_or(0), level.coins.len()), 17.0, INK); }); }
        });
    });
    // The three stars.
    let stars = [("Reach the flag".to_string(), done.is_some()), (format!("{} parts or fewer", level.par_parts), done.is_some() && parts <= level.par_parts), (format!("Under {:.0} seconds", level.par_time), done.is_some_and(|t| t <= level.par_time))];
    if let Some(b) = contest {
        // Everybody, best first.
        put(Node { right: px(22.0), top: px(20.0), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, row_gap: px(10.0), ..default() }, &mut |p| {
            if play.builds.len() > 1 { p.plate(padded(column(5.0), 14.0, 10.0), PLATE, |q| for (i, m) in b.order.iter().map(|m| *m as usize).enumerate() {
                let (Some(r), Some(build)) = (b.rows.get(m), play.builds.get(m)) else { continue };
                let who = race.and_then(|o| o.room.players.iter().find(|p| p.machine.map(|k| k as usize) == Some(m)));
                q.row(8.0, |q| {
                    q.text((i + 1).to_string(), 17.0, SOFT).insert(Node { width: px(16.0), ..default() });
                    lobby::brick(q, colour_of(play, race.map(|o| &o.room.players[..]), m), 18.0);
                    q.text(who.map_or(if m == play.me && race.is_none() { "You" } else { build.name.as_str() }, |w| w.name.as_str()), 17.0, INK).insert(Node { width: px(122.0), ..default() });
                    let say = match sport {
                        Sport::Laps => play.now.finished.get(m).copied().flatten().map_or_else(|| format!("lap {}", lap_of(play, b, m)), |t| format!("{t:.1} s")),
                        Sport::Sumo => if play.now.fell.get(m) == Some(&true) { "off".into() } else { "on".into() },
                        _ => format!("{:.0}", r.points),
                    };
                    let good = play.now.finished.get(m).copied().flatten().is_some();
                    q.text(say, 17.0, if good { GREEN } else if play.now.fell.get(m) == Some(&true) { RED } else { INK }).insert(Node { width: px(56.0), ..default() });
                });
            }); }
            if !level.road.line.is_empty() {
                // The track from above.
                p.plate(Node { width: px(MAP.x + 24.0), height: px(MAP.y + 24.0), ..default() }, PLATE, |q| {
                    let road = &level.road;
                    for (i, at) in road.line.iter().enumerate().step_by(2) {
                        let (d, c) = if i == 0 { (11.0, INK) } else { (7.0, Color::srgb(0.62, 0.64, 0.68)) };
                        let s = on_map(level, *at) - Vec2::splat(d * 0.5);
                        q.node(Node { border_radius: BorderRadius::all(px(if i == 0 { 2.0 } else { 4.0 })), position_type: PositionType::Absolute, left: px(s.x), top: px(s.y), width: px(d), height: px(d), ..default() }, BackgroundColor(c), |_| {});
                    }
                    for m in (0..play.builds.len()).filter(|m| *m != play.me).chain([play.me]) {
                        let d = if m == play.me { 15.0 } else { 11.0 };
                        q.c.spawn((Node { border_radius: BorderRadius::MAX, border: UiRect::all(px(2.0)), position_type: PositionType::Absolute, width: px(d), height: px(d), ..default() }, BorderColor::all(if m == play.me { INK } else { Color::WHITE }), BackgroundColor(colour_of(play, race.map(|o| &o.room.players[..]), m)), Live::Spot(m)));
                    }
                });
            }
        });
        put(Node { width: Val::Percent(100.0), top: Val::Percent(22.0), justify_content: JustifyContent::Center, ..default() }, &mut |p| { p.text("", 34.0, YELLOW).insert((Live::Warn, TextShadow::default())); });
        if b.over.is_some_and(|_| done.is_none() || sport != Sport::Laps) {
            let names: Vec<String> = b.winners.iter().map(|m| *m as usize).map(|m| race.and_then(|o| o.room.players.iter().find(|p| p.machine.map(|k| k as usize) == Some(m))).map_or_else(|| if m == play.me { "You".to_string() } else { play.builds[m].name.clone() }, |p| p.name.clone())).collect();
            let say = if sport == Sport::Laps { "Time is up".to_string() } else if names.is_empty() { "A draw!".into() } else if sport == Sport::Football { format!("{} wins!", if b.winners[0] % 2 == 0 { "Red" } else { "Blue" }) } else if names[0] == "You" { "You win!".into() } else { format!("{} wins!", names.join(" and ")) };
            put(Node { width: Val::Percent(100.0), top: Val::Percent(38.0), justify_content: JustifyContent::Center, ..default() }, &mut |p| { p.plate(padded(column(4.0), 44.0, 18.0), GREEN, |q| { q.text(say.as_str(), 34.0, Color::WHITE); }); });
        }
    }
    if let Some(o) = race.filter(|_| contest.is_none()) {
        // In a round it is the others that count.
        put(Node { right: px(22.0), top: px(20.0), ..default() }, &mut |p| {
            p.plate(padded(column(8.0), 16.0, 12.0), PLATE, |q| for player in o.room.players.iter() {
                let Some(m) = player.machine.map(|m| m as usize) else { continue };
                q.row(9.0, |q| {
                    lobby::brick(q, lobby::paint(player.paint), 22.0);
                    q.text(player.name.as_str(), 17.0, INK).insert(Node { width: px(112.0), ..default() });
                    if battle {
                        if play.now.fell.get(m) == Some(&true) { q.text(why(play.now.out.get(m).copied().flatten()), 17.0, RED).insert(Node { width: px(110.0), ..default() }); } else { health(q, m, 110.0, 12.0) }
                        return;
                    }
                    if let Some(t) = play.now.finished.get(m).copied().flatten() { q.text(format!("✓ {t:.1}"), 18.0, GREEN).insert(Node { width: px(110.0), ..default() }); }
                    else if play.now.fell.get(m) == Some(&true) { q.text("fell", 17.0, RED).insert(Node { width: px(110.0), ..default() }); }
                    else { q.node(Node { border_radius: BorderRadius::MAX, width: px(110.0), height: px(9.0), ..default() }, BackgroundColor(DIM), |q| { q.c.spawn((Node { border_radius: BorderRadius::MAX, width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(lobby::paint(player.paint)), Live::Racer(m))); }); }
                });
            });
        });
    }
    if (race.is_some() || contest.is_some())
        && (count > 0 || count == 0 && play.now.time < 0.8) {
            put(Node { width: Val::Percent(100.0), top: Val::Percent(30.0), justify_content: JustifyContent::Center, ..default() }, &mut |p| {
                p.plate(padded(column(0.0), 50.0, 14.0), if count == 0 { GREEN } else { YELLOW }, |q| { q.text(if count == 0 { "Go!".to_string() } else { count.to_string() }, 90.0, if count == 0 { Color::WHITE } else { INK }); });
            });
        }
    if let Some(o) = race {
        let mine = o.mine().and_then(|p| p.machine).map(|m| m as usize);
        if mine != Some(play.me) {
            let who = o.room.players.iter().find(|p| p.machine.map(|m| m as usize) == Some(play.me)).map_or("", |p| p.name.as_str());
            put(Node { width: Val::Percent(100.0), bottom: px(90.0), justify_content: JustifyContent::Center, ..default() }, &mut |p| {
                p.plate(padded(row(10.0), 18.0, 8.0), PLATE, |q| { q.text(format!("Watching {who}"), 19.0, INK); q.cap(&g.controls.cap(Job::Watch, v.hand())); q.text("next", 17.0, SOFT); });
            });
        }
    }
    put(Node { right: px(22.0), top: px(20.0), ..default() }, &mut |p| {
        if race.is_some() || contest.is_some() { return }
        if battle {
            p.plate(padded(column(8.0), 16.0, 12.0), PLATE, |q| for m in (0..play.builds.len()).filter(|m| *m != play.me) {
                q.row(9.0, |q| {
                    q.text(play.builds[m].name.as_str(), 18.0, INK).insert(Node { min_width: px(90.0), ..default() });
                    if play.now.fell[m] { q.text(why(play.now.out.get(m).copied().flatten()), 17.0, RED); } else { health(q, m, 150.0, 12.0) }
                });
            });
            return;
        }
        p.plate(padded(column(6.0), 18.0, 12.0), PLATE, |q| for (what, won) in &stars {
            q.row(10.0, |q| {
                q.text(if *won { "★" } else { "☆" }, 22.0, if *won { GOLD } else { SOFT });
                q.text(what.as_str(), 18.0, INK);
            });
        });
    });
    // What the machine listens to.
    put(Node { left: px(22.0), bottom: px(22.0), ..default() }, &mut |p| {
        if !g.settings.show_pad { return }
        p.plate(padded(column(8.0), 16.0, 12.0), PLATE, |q| {
            q.text(if auto { "Driving itself".to_string() } else { format!("{},  {parts} parts", build.name) }, 17.0, SOFT);
            for (i, ch) in build.channels.iter().enumerate() {
                if !build.wires.iter().any(|w| w.from == Source::Channel(i as u8)) { continue }
                q.row(6.0, |q| {
                    q.text(ch.name.as_str(), 20.0, INK).insert(Node { min_width: px(74.0), ..default() });
                    for side in [&ch.minus, &ch.plus] {
                        if let Some(c) = side.first() { q.cap(&cap_name(*c, g.settings.key(*c), v.pad)).insert(Live::Cap(side.clone())); }
                    }
                    if ch.minus.is_empty() && ch.plus.is_empty() { q.text("no button yet", 17.0, RED); }
                });
            }
        });
    });
    let again = if sport == Sport::Sumo { "" } else if contest.is_some() { "Put me back" } else if race.is_some() || passed > 0 && !auto { "Back to checkpoint" } else { "Restart" };
    let cap = |j: Job| g.controls.cap(j, v.hand());
    let menu = (v.hand().map_or("Esc".to_string(), |f| f.label(GamepadButton::Start).into()), "Menu");
    let mut brief: Vec<(String, &str)> = Vec::new();
    if race.is_none() || !battle { brief.push((cap(Job::Retry), again)) }
    if race.is_some() { if !v.pad { brief.extend([("1-6".to_string(), "Cheer"), (cap(Job::Chat), "Talk")]) } } else { brief.push((cap(Job::ToBench), "Workbench")) }
    if race.is_some() || v.pad { brief.push(menu.clone()) } else { brief.push((cap(Job::Keys), "More")) }
    let more = [(cap(Job::Camera), "Camera"), (format!("{} + drag", cap(Job::DriveLook)), "Look around"), ("Wheel".to_string(), "Zoom"), menu, (cap(Job::Pretty), "Faster picture"), (cap(Job::FullScreen), "Full screen")];
    put(Node { right: px(22.0), bottom: px(22.0), ..default() }, &mut |p| {
        p.plate(padded(column(8.0), 14.0, 10.0), PLATE, |q| {
            if v.help { for (cap, what) in more.iter().filter(|x| !x.0.is_empty()) { q.hint(&[cap.as_str()], what) } }
            q.row(4.0, |q| for (cap, what) in brief.iter().filter(|x| !x.1.is_empty() && !x.0.is_empty()) { q.hint(&[cap.as_str()], what) });
        });
    });
    if let Some(s) = still {
        put(Node { width: Val::Percent(100.0), top: Val::Percent(24.0), justify_content: JustifyContent::Center, ..default() }, &mut |p| {
            p.plate(padded(column(4.0), 34.0, 14.0), YELLOW, |q| { q.text(format!("Keep moving!  {s}"), 30.0, INK); });
        });
    }
    if battle && let Some(m) = done.is_none().then(|| play.now.finished.iter().position(Option::is_some)).flatten().or(done.map(|_| play.me)) {
        let name = race.and_then(|o| o.room.players.iter().find(|p| p.machine.map(|k| k as usize) == Some(m))).map_or(play.builds[m].name.clone(), |p| p.name.clone());
        put(Node { width: Val::Percent(100.0), top: Val::Percent(38.0), justify_content: JustifyContent::Center, ..default() }, &mut |p| {
            p.plate(padded(column(4.0), 44.0, 18.0), GREEN, |q| { q.text(format!("{name} is the last one standing!"), 34.0, Color::WHITE); });
        });
    }
    if fell && done.is_none() && contest.is_none_or(|b| b.over.is_none()) {
        put(Node { width: Val::Percent(100.0), top: Val::Percent(if battle { 15.0 } else { 27.0 }), justify_content: JustifyContent::Center, ..default() }, &mut |p| {
            p.plate(padded(column(8.0), if battle { 24.0 } else { 40.0 }, if battle { 8.0 } else { 18.0 }), PLATE, |q| { let say = if contest.is_some() { "Off the table!" } else if !battle { "Down it goes!" } else { match play.now.out.get(play.me).copied().flatten() { Some(Out::Broken) => "Broken!", Some(Out::Still) => "Counted out", _ => "Thrown out!" } }; q.text(say, 34.0, RED); });
        });
    }
}

pub fn tick(g: Res<Game>, view: Res<View>, time: Res<Time>, mut live: Query<(&Live, Option<&mut Text>, &mut Node, Option<&mut BackgroundColor>)>) {
    let Some(play) = &g.play else { return };
    let level = &*play.course;
    let pad = play.sim.as_ref().and_then(|s| s.machines.get(play.me)).map(|m| m.pad).unwrap_or(g.pad);
    let done = play.now.finished[play.me];
    for (l, text, mut node, colour) in &mut live {
        match l {
            Live::Clock => {
                let say = format!("{:.1}", done.unwrap_or(play.now.time));
                if let Some(mut t) = text && t.0 != say { t.0 = say }
            }
            Live::Lap => {
                let Some(b) = &play.now.board else { continue };
                let say = if level.sport == Sport::Laps {
                    let r = b.rows.get(play.me).copied().unwrap_or_default();
                    format!("{:.1}", done.unwrap_or(if r.way < 0 { 0.0 } else { (play.now.time - r.since).max(0.0) }))
                } else { let left = (b.bell - b.over.unwrap_or(play.now.time)).max(0.0).ceil() as i32; format!("{}:{:02}", left / 60, left % 60) };
                if let Some(mut t) = text && t.0 != say { t.0 = say }
            }
            Live::Warn => {
                let lag = play.now.board.as_ref().and_then(|b| b.rows.get(play.me)).map_or(0.0, |r| r.lag);
                let over = play.now.board.as_ref().is_some_and(|b| b.over.is_some()) || done.is_some();
                let stuck = format!("Stuck? {} puts you back", g.controls.cap(Job::Retry, view.hand()));
                let say = if over { "" } else if g.wrong > 0.8 { "Wrong way!" } else if lag > 3.5 { stuck.as_str() } else { "" };
                if let Some(mut t) = text && t.0 != say { t.0 = say.into() }
            }
            Live::Spot(m) => {
                let Some(at) = play.now.focus.get(*m) else { continue };
                let d = if *m == play.me { 7.5 } else { 5.5 };
                let s = on_map(level, *at) - Vec2::splat(d);
                (node.left, node.top) = (px(s.x), px(s.y));
            }
            Live::Way => {
                let from = level.start.x;
                let way = if done.is_some() { 1.0 } else { ((play.now.focus[play.me].x - from) / (level.goal.lo.x - from)).clamp(0.0, 1.0) };
                node.width = Val::Percent((way * 200.0).round() / 2.0);
            }
            Live::Racer(m) => {
                let from = level.start.x;
                let way = play.now.focus.get(*m).map_or(0.0, |f| ((f.x - from) / (level.goal.lo.x - from)).clamp(0.0, 1.0));
                node.width = Val::Percent((way * 200.0).round() / 2.0);
            }
            Live::Health(m) => {
                let h = play.now.health.get(*m).copied().unwrap_or(1.0);
                // What is lost shines white for a moment while it runs out.
                let (was, now) = (if let Val::Percent(w) = node.width { w } else { 100.0 }, (h * 200.0).round() / 2.0);
                let shown = (was - time.delta_secs() * 45.0).max(now);
                if shown != was { node.width = Val::Percent(shown) }
                if let Some(mut c) = colour { c.set_if_neq(BackgroundColor(if shown > now + 1.0 { Color::WHITE } else if h > 0.6 { GREEN } else if h > 0.3 { YELLOW } else { RED })); }
            }
            Live::Cap(controls) => {
                let on = controls.iter().any(|c| pad.get(*c) > 0.1);
                if let Some(mut c) = colour { c.set_if_neq(BackgroundColor(if on { YELLOW } else { Color::WHITE })); }
            }
        }
    }
}
