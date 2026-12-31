//! What each player sees over their part of the screen: clock, speed, gems and shouts.

use crate::race::Handling;
use crate::{
    campaign::Medal,
    controls::{Do, Menu},
    face::Faces,
    look::look,
    menus::Pages,
    physics::clock,
    race::{Phase, Racer, Rig, Run, Scene, Source, medal_color},
    save::{Profile, Settings},
    stage::Stage,
    ui::{DIM, INK, paint, text},
};
use bevy::prelude::*;

#[derive(Component)]
pub struct Hud(usize);

#[derive(Component, Clone, Copy, PartialEq)]
pub enum Bit {
    Clock,
    Under,
    Speed,
    SpeedBar,
    Gems,
    Power,
    Shout,
    Flash,
    Song,
    Count,
    Hint,
    Place,
    TipBox,
    TipKey,
    Tip,
    Fps,
    /// The corner with place and gems.
    Corner,
    /// Online: one line of the order of the race, and one of what was said.
    Rank(u8),
    Talk(u8),
}

impl Bit {
    fn size(self) -> f32 {
        match self {
            Bit::Clock => 46.0,
            Bit::Under => 16.0,
            Bit::Speed => 32.0,
            Bit::Gems => 24.0,
            Bit::Power => 20.0,
            Bit::Shout => 40.0,
            Bit::Count => 130.0,
            Bit::TipKey => 20.0,
            Bit::Tip => 22.0,
            Bit::Fps => 14.0,
            Bit::Rank(_) | Bit::Talk(_) => 16.0,
            _ => 19.0,
        }
    }
}

/// Which bit, of which seat.
#[derive(Component)]
pub struct Part(Bit, usize);

pub fn show(
    mut commands: Commands,
    scene: Res<Scene>,
    faces: Res<Faces>,
    rigs: Query<(&Rig, &Camera)>,
    overlay: Query<Entity, With<crate::ui::Overlay>>,
    mut huds: Query<(Entity, &Hud, &mut Node)>,
) {
    let on = *scene == Scene::Race;
    for (e, hud, _) in &huds {
        if !on || !rigs.iter().any(|(r, _)| r.seat == hud.0) {
            commands.entity(e).despawn();
        }
    }
    let (true, Ok(overlay)) = (on, overlay.single()) else { return };
    for (rig, camera) in &rigs {
        let seat = rig.seat;
        // Over that seat's part of the screen, but always as sharp as the window.
        let place = match (&camera.viewport, camera.physical_target_size()) {
            (Some(v), Some(whole)) => {
                let k = 100.0 / whole.as_vec2();
                (v.physical_position.as_vec2() * k, v.physical_size.as_vec2() * k)
            }
            _ => (Vec2::ZERO, Vec2::splat(100.0)),
        };
        let node = Node { left: Val::Percent(place.0.x), top: Val::Percent(place.0.y), width: Val::Percent(place.1.x), height: Val::Percent(place.1.y), position_type: PositionType::Absolute, ..default() };
        if let Some((_, _, mut now)) = huds.iter_mut().find(|h| h.1.0 == seat) {
            if *now != node {
                *now = node;
            }
            continue;
        }
        // (Small letters get something dark to stand on; see `update`.)
        let plate = || (Plate, Node { border_radius: BorderRadius::all(Val::Px(6.0)), padding: UiRect::axes(Val::Px(9.0), Val::Px(2.0)), display: Display::None, ..default() }, BackgroundColor(Color::NONE));
        let shade = TextShadow { offset: Vec2::splat(2.5), color: paint(Vec3::ZERO, 0.75) };
        commands
            .spawn((Hud(seat), UiTargetCamera(overlay), GlobalZIndex(-10), node))
            .with_children(|page| {
                page.spawn((Part(Bit::Flash, seat), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(Color::NONE)));
                let middle = |top: Val| Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), top, justify_content: JustifyContent::Center, ..default() };
                page.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::FlexStart, ..middle(Val::Px(16.0)) }).with_children(|c| {
                    c.spawn((Part(Bit::Clock, seat), text(&faces, "0:00.000", 46.0, INK, true), shade));
                    c.spawn(plate()).with_child((Part(Bit::Under, seat), text(&faces, "", 16.0, DIM, false), shade));
                });
                page.spawn(middle(Val::Percent(30.0))).with_children(|c| {
                    c.spawn((Part(Bit::Shout, seat), text(&faces, "", 40.0, INK, true), shade));
                });
                page.spawn(middle(Val::Percent(38.0))).with_children(|c| {
                    c.spawn((Part(Bit::Count, seat), text(&faces, "", 130.0, INK, true), shade));
                });
                page.spawn(Node { bottom: Val::Px(26.0), ..middle(Val::Auto) }).with_children(|c| {
                    c.spawn(plate()).with_child((Part(Bit::Hint, seat), text(&faces, "", 19.0, INK, false), shade));
                });
                page.spawn(Node { bottom: Val::Px(70.0), align_items: AlignItems::Center, column_gap: Val::Px(12.0), ..middle(Val::Auto) }).with_children(|c| {
                    c.spawn((Part(Bit::TipBox, seat), Node { border_radius: BorderRadius::all(Val::Px(8.0)), padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)), display: Display::None, ..default() }, BackgroundColor(paint(INK, 0.95)))).with_child((Part(Bit::TipKey, seat), text(&faces, "", 20.0, Vec3::splat(0.01), false)));
                    c.spawn((Part(Bit::Tip, seat), text(&faces, "", 22.0, INK, true), shade));
                });
                page.spawn(Node { position_type: PositionType::Absolute, right: Val::Px(16.0), top: Val::Px(12.0), ..default() }).with_children(|c| {
                    c.spawn(plate()).with_child((Part(Bit::Fps, seat), text(&faces, "", 14.0, INK, false), shade));
                });
                page.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(24.0), bottom: Val::Px(20.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), ..default() }).with_children(|c| {
                    if seat == 0 {
                        for n in 0..4 {
                            c.spawn(plate()).with_child((Part(Bit::Talk(n), seat), text(&faces, "", 16.0, INK, false), shade));
                        }
                    }
                    c.spawn(plate()).with_child((Part(Bit::Song, seat), text(&faces, "", 16.0, INK, false), shade));
                });
                page.spawn(Node { position_type: PositionType::Absolute, right: Val::Px(24.0), bottom: Val::Px(22.0), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, ..default() }).with_children(|c| {
                    c.spawn(plate()).with_child((Part(Bit::Power, seat), text(&faces, "", 20.0, INK, false), shade));
                    c.spawn((Part(Bit::Speed, seat), text(&faces, "0", 32.0, INK, true), shade));
                    c.spawn((Node { border_radius: BorderRadius::MAX, width: Val::Px(150.0), height: Val::Px(7.0), ..default() }, BackgroundColor(paint(Vec3::ZERO, 0.5)))).with_child((Part(Bit::SpeedBar, seat), Node { border_radius: BorderRadius::MAX, width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(paint(INK, 1.0))));
                });
                page.spawn((Part(Bit::Corner, seat), Node { position_type: PositionType::Absolute, left: Val::Px(24.0), top: Val::Px(20.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), ..default() })).with_children(|c| {
                    c.spawn(plate()).with_child((Part(Bit::Place, seat), text(&faces, "", 19.0, INK, false), shade));
                    c.spawn((Part(Bit::Gems, seat), text(&faces, "", 24.0, INK, true), shade));
                    if seat == 0 {
                        for n in 0..crate::online::MOST as u8 {
                            c.spawn(plate()).with_child((Part(Bit::Rank(n), seat), text(&faces, "", 16.0, INK, false), shade));
                        }
                    }
                });
            });
    }
}

/// The dark behind small letters: there when they are, and fading with them.
#[derive(Component)]
pub struct Plate;

pub fn plates(mut plates: Query<(&Children, &mut Node, &mut BackgroundColor), With<Plate>>, words: Query<(&Text, &TextColor)>) {
    for (children, mut node, mut fill) in &mut plates {
        let Some((text, color)) = children.first().and_then(|c| words.get(*c).ok()) else { continue };
        let show = if text.0.is_empty() { Display::None } else { Display::Flex };
        if node.display != show {
            node.display = show;
        }
        let to = paint(Vec3::ZERO, 0.42 * color.0.alpha());
        if fill.0 != to {
            fill.0 = to;
        }
    }
}

pub fn update(
    (run, trek, speaker, club): (Res<Run>, Res<crate::endless::Trek>, Res<crate::sound::Speaker>, Res<crate::online::Club>),
    stage: Res<Stage>,
    menu: Res<Menu>,
    settings: Res<Settings>,
    pages: Res<Pages>,
    racers: Query<&Racer>,
    profile: Res<Profile>,
    frames: Res<Frames>,
    mut parts: Query<(&Part, Option<&mut Text>, Option<&mut TextColor>, Option<&mut TextFont>, &mut Node, Option<&mut BackgroundColor>, Option<&mut TextShadow>)>,
    mut huds: Query<&mut Visibility, With<Hud>>,
) {
    let want = if pages.open() { Visibility::Hidden } else { Visibility::Inherited };
    for mut seen in &mut huds {
        if *seen != want {
            *seen = want;
        }
    }
    let accent = look(run.level.world).ui;
    let online = run.source == Source::Online;
    let watched = run.watch.and_then(|w| racers.get(w).ok()).and_then(|r| r.remote.as_ref()).map(|f| f.peer);
    let crowded = racers.iter().filter(|r| r.seat.is_some()).count() > 1;
    for (Part(bit, seat), words, color, font, mut node, fill, shadow) in &mut parts {
        let Some(racer) = racers.iter().find(|r| r.seat == Some(*seat)) else { continue };
        let me = &racer.run;
        let speed = me.vel.length();
        if *bit == Bit::Flash {
            if let Some(mut fill) = fill {
                // Red creeps in with the dark behind.
                let near = trek.behind().filter(|_| run.phase == Phase::Going).map_or(0.0, |m| (1.0 - m / 22.0).clamp(0.0, 1.0));
                let (tint, k) = if near > racer.flash.1 { (crate::race::BAD, near * (0.7 + 0.3 * (stage.time * 9.0).sin())) } else { racer.flash };
                let to = paint(tint, (k * k * 0.26 * settings.juice.min(1.0) * 64.0).round() / 64.0);
                if fill.0 != to {
                    fill.0 = to;
                }
            }
            continue;
        }
        if *bit == Bit::Corner {
            // Half a screen has no room for it beside the clock.
            let top = Val::Px(if crowded { 74.0 * settings.hud_size } else { 20.0 });
            if node.top != top {
                node.top = top;
            }
            continue;
        }
        if *bit == Bit::SpeedBar {
            let k = (speed / 40.0).min(1.0);
            node.width = Val::Percent((k * 100.0).round());
            if let Some(mut fill) = fill {
                fill.0 = paint(INK.lerp(accent, k), 1.0);
            }
            continue;
        }
        let tip = if settings.show_tips && racer.seat == Some(0) && racer.pilot.is_none() { tip(&profile, me, run.phase, &menu, &settings) } else { None };
        let (text, ink) = match bit {
            Bit::TipBox => {
                let show = if tip.is_some() { Display::Flex } else { Display::None };
                if node.display != show {
                    node.display = show;
                }
                continue;
            }
            Bit::Flash | Bit::SpeedBar | Bit::Corner => continue,
            // What is playing, for a moment after it starts.
            Bit::Song => {
                let since = speaker.since;
                let on = settings.music > 0.0 && settings.show_song && *seat == 0 && since < 6.0;
                (if on { format!("MUSIC: {}", crate::music::name(speaker.song)) } else { String::new() }, accent.lerp(INK, 0.5))
            }
            Bit::TipKey => (tip.map_or(String::new(), |t| t.0), Vec3::splat(0.01)),
            Bit::Tip => (tip.map_or(String::new(), |t| t.1.into()), INK),
            Bit::Fps => (if settings.show_fps && *seat == 0 { format!("{:.0} FPS", frames.0) } else { String::new() }, DIM.lerp(INK, 0.6)),
            Bit::Clock if matches!(run.source, Source::Endless(_)) || online && club.room.endless.is_some() => (format!("{:.0} M", trek.far), if trek.best > 20.0 && trek.far > trek.best { accent } else { INK }),
            Bit::Clock => {
                let before = if let Source::Marathon { sum, .. } = run.source { sum } else { 0 };
                (clock(before + me.ms()), if me.finished.is_some() { accent } else { INK })
            }
            Bit::Rank(n) => match club.order.get(*n as usize).filter(|_| online && settings.show_board && club.order.len() > 1) {
                Some(r) => {
                    let end = match (r.time, r.gap) {
                        _ if r.far.is_some() => format!("{} M{}", r.far.unwrap_or(0), if r.time.is_some() { "  OUT" } else { "" }),
                        (Some(0), _) => "OUT".into(),
                        (Some(ms), _) if *n == 0 => clock(ms),
                        (_, Some(gap)) if *n > 0 => format!("+{gap:.1}"),
                        _ => String::new(),
                    };
                    let mine = r.id == club.me;
                    let tint = crate::marbles::DESIGNS[(r.design as usize).min(crate::marbles::DESIGNS.len() - 1)].color;
                    (format!("{}{}  {}  {end}", if mine { "> " } else { "" }, n + 1, r.name), if mine { INK } else { tint.lerp(INK, 0.45) } * if r.time == Some(0) { 0.5 } else { 1.0 })
                }
                None => (String::new(), INK),
            },
            Bit::Talk(n) => match club.feed.get(*n as usize).filter(|_| online && settings.show_talk) {
                Some((said, _)) => (said.clone(), INK),
                None => (String::new(), INK),
            },
            Bit::Under if online && club.room.endless.is_some() && !club.done() => {
                let falls = trek.falls_left().map(|n| format!("{n} FALL{} LEFT", if n == 1 { "" } else { "S" }));
                let clock = club.room.last.map(|t| format!("{}:{:02}", t as u32 / 60, t as u32 % 60));
                let hurry = club.room.last.is_some_and(|t| t < 15.0);
                (if trek.waits { "THE NEXT STRETCH IS ON ITS WAY".into() } else { clock.into_iter().chain(falls).collect::<Vec<_>>().join("    ") }, if hurry { crate::race::BAD } else { DIM.lerp(INK, 0.5) })
            }
            Bit::Under if online => match (club.room.last, club.room.cup) {
                (Some(left), _) if club.room.members.iter().any(|m| m.racing && m.time.is_none()) => (format!("{:.0} SECONDS LEFT", left.ceil()), if left < 10.0 { crate::race::BAD } else { crate::race::GOLD }),
                (_, cup) if cup > 0 => (format!("RACE {} OF {cup}", club.room.raced + 1), DIM.lerp(INK, 0.5)),
                _ => (String::new(), DIM),
            },
            Bit::Under => match (&run.source, run.solo()) {
                (Source::Endless(_), _) => {
                    let best = if trek.best > 0.0 { format!("BEST {:.0} M", trek.best) } else { String::new() };
                    let left = trek.falls_left().map_or(String::new(), |n| format!("{n} FALL{} LEFT", if n == 1 { "" } else { "S" }));
                    ([best, left].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("    "), DIM.lerp(INK, 0.5))
                }
                (Source::Marathon { at, .. }, _) => (format!("LEVEL {} OF {}", at + 1, crate::campaign::LEVELS_PER_WORLD), DIM.lerp(INK, 0.5)),
                // The next medal still within reach, so there is always something to chase.
                (_, true) if run.handling == Handling::Own => ("MY OWN HANDLING".into(), DIM.lerp(INK, 0.5)),
                (_, true) if run.level.par > 0 && settings.show_medals => match Medal::ALL.into_iter().rev().find(|m| m.time(run.level.par) >= me.ms() && Medal::with(m.time(run.level.par), run.level.par, run.handling) == Some(*m)) {
                    Some(m) => (format!("{} {}", m.title(), clock(m.time(run.level.par))), medal_color(m)),
                    None => ("NO MEDAL".into(), DIM),
                },
                _ => (String::new(), DIM),
            },
            Bit::Speed => (if settings.show_speed { format!("{:.0} {}", speed * [3.6, 2.237, 1.0][settings.units as usize % 3], ["KM/H", "MPH", "M/S"][settings.units as usize % 3]) } else { String::new() }, INK),
            Bit::Gems if trek.behind().is_some() && !(online && club.done()) => {
                let gap = trek.behind().unwrap_or(0.0).max(0.0);
                (format!("THE DARK: {gap:.0} M"), if gap < 15.0 { crate::race::BAD } else { INK })
            }
            Bit::Gems => {
                let n = stage.course.gems;
                (if n > 0 { format!("GEMS {} / {n}", me.gems_taken()) } else { String::new() }, if me.gems_taken() == n { crate::race::GOOD } else { accent.lerp(INK, 0.3) })
            }
            Bit::Power => match (me.power, me.nature.own) {
                (Some(p), _) => (format!("{}  {}", menu.prompt(&settings, Do::Power), p.title()), accent.lerp(INK, 0.4)),
                (_, Some((p, _))) if me.own_wait <= 0.0 => (format!("{}  {}", menu.prompt(&settings, Do::Power), p.title()), racer.color().lerp(INK, 0.4)),
                (_, Some((p, _))) => (format!("{} IN {:.0}", p.title(), me.own_wait.ceil()), DIM.lerp(INK, 0.3)),
                _ => (String::new(), INK),
            },
            Bit::Shout => racer.shout.as_ref().map_or((String::new(), INK), |s| (s.text.clone(), s.color)),
            Bit::Count => match run.phase {
                Phase::Count(t) if t > 60.0 => ("...".into(), INK),
                Phase::Count(t) if t <= 3.0 => (format!("{}", t.ceil() as u32), INK),
                Phase::Going if !run.solo() && me.ticks < 90 => ("GO!".into(), crate::race::GOOD),
                _ => (String::new(), INK),
            },
            Bit::Hint if online && club.done() => {
                let who = run.watch.and_then(|_| club.order.iter().find(|r| r.time.is_none() && watched == Some(r.id)));
                let more = club.order.iter().filter(|r| r.time.is_none() && r.id != club.me).count() > 1;
                (who.map_or(String::new(), |r| if more { format!("WATCHING {}    {} {} SOMEONE ELSE", r.name, menu.prompt(&settings, Do::TurnLeft), menu.prompt(&settings, Do::TurnRight)) } else { format!("WATCHING {}", r.name) }), INK)
            }
            Bit::Hint => match run.phase {
                Phase::Ready => (if run.level.hint.is_empty() { run.level.name.clone() } else { run.level.hint.clone() }, INK),
                // Stuck for good? Say how to get out of it.
                Phase::Going if me.falls >= 3 && run.solo() && me.ticks % 1200 < 400 => (format!("{} STARTS OVER    {} BACK TO THE CHECKPOINT", menu.prompt(&settings, Do::Restart), menu.prompt(&settings, Do::Checkpoint)), DIM.lerp(INK, 0.6)),
                _ => (String::new(), INK),
            },
            Bit::Place => {
                if run.solo() || run.source == Source::Demo {
                    (String::new(), INK)
                } else if online {
                    let place = club.order.iter().position(|r| r.id == club.me).unwrap_or(0);
                    (if club.order.len() > 1 { format!("{} OF {}", PLACES[place.min(7)], club.order.len()) } else { String::new() }, racer.color().lerp(INK, 0.4))
                } else {
                    let mut all: Vec<&Racer> = racers.iter().collect();
                    all.sort_by_key(|r| standing(r));
                    let place = all.iter().position(|r| r.seat == Some(*seat)).unwrap_or(0) + 1;
                    let wins = if run.source == Source::Versus { format!("   WINS {} OF {}", run.scores[*seat], run.rounds) } else { String::new() };
                    (format!("{}  {}{wins}", racer.name, PLACES[(place - 1).min(7)]), racer.color().lerp(INK, 0.4))
                }
            }
        };
        let (Some(mut words), Some(mut color)) = (words, color) else { continue };
        if words.0 != text {
            words.0 = text;
        }
        // What was only worth a moment fades away.
        let left = match bit {
            Bit::Song => (6.0 - speaker.since).clamp(0.0, 1.0),
            Bit::Talk(n) => club.feed.get(*n as usize).map_or(0.0, |f| (9.0 - f.1).clamp(0.0, 1.0)),
            _ => 1.0,
        };
        if let Some(mut shadow) = shadow {
            let to = paint(Vec3::ZERO, 0.75 * left);
            if shadow.color != to {
                shadow.color = to;
            }
        }
        let ink = paint(ink, left);
        if color.0 != ink {
            color.0 = ink;
        }
        if let Some(mut font) = font {
            let mut size = bit.size();
            if let (Bit::Shout, Some(shout)) = (bit, &racer.shout) {
                // It lands with a thump.
                size += 26.0 * (shout.left - shout_length(shout)).clamp(0.0, 1.0);
            }
            let size = FontSize::Px((size * settings.hud_size).round());
            if font.font_size != size {
                font.font_size = size;
            }
        }
    }
}

/// The next control this player has not found yet and could use now: button, what it does.
fn tip(profile: &Profile, me: &crate::physics::Runner, phase: Phase, menu: &Menu, settings: &Settings) -> Option<(String, &'static str)> {
    if !matches!(phase, Phase::Ready | Phase::Going) || me.finished.is_some() {
        return None;
    }
    let new = |what: &str| !profile.seen.iter().any(|s| s == what);
    let pad = menu.device.is_pad();
    let on = |a: Do| menu.prompt(settings, a);
    if new("did-roll") {
        Some((if pad { "LEFT STICK".into() } else { [Do::Forward, Do::Left, Do::Back, Do::Right].map(on).join(" ") }, "ROLL"))
    } else if new("did-look") {
        Some((if pad { "RIGHT STICK" } else { "MOUSE" }.into(), "LOOK AROUND"))
    } else if new("did-power") && (me.power.is_some() || me.nature.own.is_some()) {
        Some((on(Do::Power), if me.power.is_some() { "USE THE POWER YOU PICKED UP" } else { "USE YOUR MARBLE'S OWN POWER" }))
    } else if new("did-jump") {
        Some((on(Do::Jump), "JUMP"))
    } else if new("did-restart") && me.ticks > 900 {
        Some((on(Do::Restart), "START OVER, ANY TIME"))
    } else if new("did-checkpoint") && me.falls > 0 && !me.splits.is_empty() {
        Some((on(Do::Checkpoint), "BACK TO THE LAST CHECKPOINT"))
    } else {
        None
    }
}

/// Frames per second, smoothed.
#[derive(Resource, Default)]
pub struct Frames(f32);

pub fn frames(time: Res<Time<Real>>, mut frames: ResMut<Frames>) {
    let now = 1.0 / time.delta_secs().max(1e-4);
    frames.0 += (now - frames.0) * 0.05;
}

fn shout_length(s: &crate::race::Shout) -> f32 {
    s.full - 0.15
}

const PLACES: [&str; 8] = ["1ST", "2ND", "3RD", "4TH", "5TH", "6TH", "7TH", "8TH"];

/// Smaller is further ahead.
pub fn standing(r: &Racer) -> (u32, u32, i64) {
    if let Some(ms) = r.run.finished {
        return (0, ms, 0);
    }
    let passed = r.remote.as_ref().map_or(r.run.splits.len() as u32 * 1000 + r.run.gems_taken() as u32 * 10, |far| far.progress);
    (1, u32::MAX - passed, 0)
}
