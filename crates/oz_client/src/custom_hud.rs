//! Custom games while they are played: who is ahead, what the round is doing, what you carry,
//! markers over flags, hills, the core, race gates and the titan, and those things themselves
//! in the world. The rules behind it all are `oz_sim::custom`.

use crate::{
    ClientSet,
    art::Art,
    avatar::Rig,
    lobby::side_color,
    objectives::marker_position,
    particles::Sparks,
    ui::{self, Screen},
    view::WorldCamera,
};
use bevy::{light::NotShadowCaster, prelude::*};
use oz_core::{
    model::{Anim, BlockModel, Paint},
    particles::{Emitter, preset},
};
use oz_sim::{
    custom::{CustomState, Game, Mark, Opt, Variant, boost, mark},
    objective::NEUTRAL,
    prelude::*,
};

/// Markers over things, seen through walls.
const MARKERS: u8 = 6;
/// Names in the list of who is ahead.
const LEADERS: usize = 5;
const CORE_COLOR: Color = Color::srgb(1.0, 0.62, 0.2);
const NOBODY: Color = Color::srgb(0.82, 0.84, 0.86);

#[derive(Component, Clone, Copy, PartialEq)]
enum Part {
    Root,
    /// The clock and the round.
    Clock,
    /// What there is to do, or what you have.
    Status,
    /// Boosts and lives.
    Extras,
    Leaders,
    Leader(u8),
    LeaderName(u8),
    LeaderPoints(u8),
    Marker(u8),
    MarkerBox(u8),
    MarkerLetter(u8),
    MarkerText(u8),
    Mini(u8),
}

pub struct CustomHudPlugin;

impl Plugin for CustomHudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Things>()
            .add_systems(OnEnter(MatchPhase::Active), (spawn, |mut things: ResMut<Things>| *things = Things::default()).run_if(playing))
            .add_systems(
                Update,
                (panels, markers.after(crate::spectate::Spectating), minimap, things, table, burn, stand_tall.after(crate::avatar::AnimateRigs))
                    .in_set(ClientSet::Present)
                    .run_if(in_state(MatchPhase::Active))
                    .run_if(playing),
            );
    }
}

fn playing(rules: Option<Res<Rules>>) -> bool {
    rules.is_some_and(|r| r.custom.is_some() && !r.forging)
}

fn text(size: f32, color: Color) -> impl Bundle {
    (Text::new(""), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(color), TextShadow::default(), TextLayout::justify(Justify::Center))
}

fn set<T: PartialEq>(slot: &mut T, value: T) {
    if *slot != value {
        *slot = value;
    }
}

fn spawn(mut commands: Commands) {
    let across = |top: Val| Node { position_type: PositionType::Absolute, top, width: Val::Percent(100.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(3.0), ..default() };
    commands.spawn((MatchEntity, Part::Root, Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, GlobalZIndex(crate::layers::MODE), Visibility::Hidden)).with_children(|root| {
        root.spawn(across(Val::Px(12.0))).with_children(|top| {
            top.spawn((Part::Leaders, Node { column_gap: Val::Px(6.0), ..default() })).with_children(|row| {
                for i in 0..LEADERS as u8 {
                    row.spawn((
                        Part::Leader(i),
                        Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)), column_gap: Val::Px(8.0), border: UiRect::bottom(Val::Px(3.0)), ..default() },
                        BackgroundColor(Color::srgba(0.02, 0.04, 0.06, 0.7)),
                        BorderColor::all(NOBODY),
                    ))
                    .with_children(|chip| {
                        chip.spawn((Part::LeaderName(i), text(14.0, ui::TEXT)));
                        chip.spawn((Part::LeaderPoints(i), text(14.0, ui::GOOD)));
                    });
                }
            });
        });
        root.spawn(across(Val::Px(76.0))).with_children(|top| {
            top.spawn((Part::Clock, text(17.0, ui::TEXT)));
            top.spawn((Part::Status, text(15.0, ui::ACCENT)));
            top.spawn((Part::Extras, text(14.0, ui::GOOD)));
        });
    });
    for i in 0..MARKERS {
        commands
            .spawn((
                MatchEntity,
                Part::Marker(i),
                Node { position_type: PositionType::Absolute, width: Val::Px(120.0), margin: UiRect::new(Val::Px(-60.0), Val::ZERO, Val::Px(-14.0), Val::ZERO), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() },
                Visibility::Hidden,
                GlobalZIndex(crate::layers::PLACES),
            ))
            .with_children(|marker| {
                marker
                    .spawn((
                        Part::MarkerBox(i),
                        Node { min_width: Val::Px(22.0), height: Val::Px(22.0), padding: UiRect::horizontal(Val::Px(5.0)), border: UiRect::all(Val::Px(2.0)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                        BackgroundColor(Color::srgba(0.02, 0.04, 0.06, 0.6)),
                        BorderColor::all(NOBODY),
                    ))
                    .with_child((Part::MarkerLetter(i), text(13.0, Color::WHITE)));
                marker.spawn((Part::MarkerText(i), text(11.0, ui::TEXT)));
            });
    }
}

fn mmss(seconds: f32) -> String {
    let s = seconds.max(0.0).ceil() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

fn name(state: &MatchState, id: u8) -> &str {
    state.roster.iter().find(|r| r.id == id).map_or("SOMEONE", |r| r.name.as_str())
}

/// A player's points as their game counts them.
fn points(v: &Variant, custom: &CustomState, id: u8) -> String {
    let n = custom.points(id);
    match v.game {
        Game::Race => {
            let gates = custom.marks.len().max(1) as u16;
            format!("LAP {}  {}/{gates}", (n / gates + 1).min(v.value(Opt::Laps) as u16), n % gates)
        }
        Game::ArmsRace => format!("GUN {}", n + 1),
        _ => n.to_string(),
    }
}

/// The clock, and which round it is.
fn clock(v: &Variant, state: &MatchState) -> String {
    let custom = &state.custom;
    if state.phase != Phase::Live {
        return String::new();
    }
    let mut parts = Vec::new();
    if matches!(v.game, Game::Infection | Game::LastStanding) && custom.round > 0 {
        parts.push(format!("ROUND {}", custom.round));
    }
    if custom.resting {
        parts.push(format!("NEXT IN {:.0}", custom.timer.max(0.0).ceil()));
    } else if v.game == Game::Infection && v.round_time() > 0.0 {
        parts.push(mmss(custom.timer));
    }
    if v.game == Game::Hill && custom.timer > 0.0 && !custom.resting {
        parts.push(format!("HILL MOVES IN {:.0}", custom.timer.ceil()));
    }
    parts.join("   ")
}

/// Who is looking: their id and side.
#[derive(Clone, Copy)]
struct Me {
    id: u8,
    team: u8,
}

impl From<&Player> for Me {
    fn from(player: &Player) -> Self {
        Self { id: player.id, team: player.team }
    }
}

/// What matters to this player right now, and its colour.
fn status(v: &Variant, state: &MatchState, me: Me) -> (String, Color) {
    let custom = &state.custom;
    let carried = custom.carrying(me.id).map(|m| m.kind);
    let solo = v.solo();
    let line = |text: &str, color| (text.to_string(), color);
    match v.game {
        Game::Flag => {
            let flag = |team: u8| custom.marks.iter().find(|m| m.kind == mark::FLAG && m.team == team);
            let ours = flag(me.team);
            if carried == Some(mark::FLAG) {
                return line("YOU HAVE THEIR FLAG: BRING IT TO YOUR STAND", ui::GOOD);
            }
            match ours.map(|m| (m.state, m.holder)) {
                Some((mark::CARRIED, Some(by))) => (format!("{} HAS YOUR FLAG", name(state, by)), ui::WARN),
                Some((mark::DROPPED, _)) => line("YOUR FLAG IS DOWN: GET TO IT", ui::WARN),
                _ => line("TAKE THEIR FLAG", ui::ACCENT),
            }
        }
        Game::Hill => match custom.marks.iter().find(|m| m.kind == mark::HILL) {
            Some(m) if m.state == mark::CONTESTED => line("THE HILL IS CONTESTED", ui::WARN),
            Some(m) if m.holder == Some(me.id) && solo || !solo && m.team == me.team => line("YOU HOLD THE HILL", ui::GOOD),
            Some(m) if solo => m.holder.map_or_else(|| line("GET TO THE HILL", ui::ACCENT), |id| (format!("{} HOLDS THE HILL", name(state, id)), ui::WARN)),
            Some(m) if m.team < 2 => line("THEY HOLD THE HILL", ui::WARN),
            _ => line("GET TO THE HILL", ui::ACCENT),
        },
        Game::Core => {
            if carried == Some(mark::CORE) {
                return line("YOU HAVE THE CORE: KEEP IT", ui::GOOD);
            }
            match custom.marks.iter().find(|m| m.kind == mark::CORE).and_then(|m| m.holder) {
                Some(id) => {
                    let friend = !solo && state.roster.iter().any(|r| r.id == id && r.team == me.team);
                    (format!("{} HAS THE CORE", name(state, id)), if friend { ui::GOOD } else { ui::WARN })
                }
                None => line("PICK UP THE CORE", ui::ACCENT),
            }
        }
        Game::Infection if custom.round > 0 => {
            let left = state.roster.iter().filter(|r| r.team == 0).count();
            if me.team == 1 { (format!("INFECTED: CATCH THE LAST {left}"), ui::WARN) } else { (format!("STAY ALIVE: {left} LEFT"), ui::GOOD) }
        }
        Game::Titan => match custom.titan {
            Some(id) if id == me.id => line("YOU ARE THE TITAN", ui::GOOD),
            Some(id) => (format!("BRING DOWN {}", name(state, id)), ui::WARN),
            None => (String::new(), ui::TEXT),
        },
        Game::ArmsRace => {
            let rungs = custom.rungs;
            let mine = custom.points(me.id);
            if rungs > 0 && mine >= rungs { line("ONE MORE, WITH YOUR BARE HANDS", ui::GOOD) } else if rungs > 0 { (format!("GUN {} OF {}", mine + 1, rungs + 1), ui::ACCENT) } else { (String::new(), ui::TEXT) }
        }
        Game::LastStanding => {
            let up = custom.lives.iter().filter(|(_, n)| *n > 0).count();
            (format!("{up} STILL IN"), ui::ACCENT)
        }
        Game::Race if !custom.marks.is_empty() => {
            let gates = custom.marks.len();
            let mine = custom.points(me.id) as usize;
            (format!("LAP {} OF {}   GATE {} OF {gates}", mine / gates + 1, v.label(Opt::Laps), mine % gates + 1), ui::ACCENT)
        }
        _ => (String::new(), ui::TEXT),
    }
}

/// Players from the best down.
fn ranking(state: &MatchState) -> Vec<&RosterEntry> {
    let mut all: Vec<&RosterEntry> = state.roster.iter().collect();
    all.sort_by_key(|r| (std::cmp::Reverse(state.custom.points(r.id)), std::cmp::Reverse(r.kills), r.id));
    all
}

/// The results of a game players win by themselves: headline, colour, summary.
pub fn result(state: &MatchState, variant: Option<&Variant>, me: Option<u8>) -> (String, Color, String) {
    let Some(v) = variant else { return (String::new(), ui::TEXT, String::new()) };
    let table: Vec<String> = ranking(state).into_iter().take(3).map(|r| format!("{} {}", r.name, if v.game == Game::Race { format!("{} GATES", state.custom.points(r.id)) } else { state.custom.points(r.id).to_string() })).collect();
    let (headline, tint) = match state.custom.champion {
        Some(id) if Some(id) == me => ("YOU WIN".to_string(), ui::GOOD),
        Some(id) => (format!("{} WINS", name(state, id)), ui::ACCENT),
        None => ("DRAW".to_string(), ui::TEXT),
    };
    (headline, tint, table.join("   |   "))
}

struct Spot {
    at: Vec3,
    letter: String,
    color: Color,
    line: String,
}

/// Where to look, from where this player stands.
fn spots(v: &Variant, state: &MatchState, me: Me, feet: Vec3, others: &[(u8, Vec3)]) -> Vec<Spot> {
    let custom = &state.custom;
    let far = |at: Vec3| format!("{:.0}m", at.distance(feet));
    let mut out = Vec::new();
    for m in &custom.marks {
        // What you carry yourself needs no marker, only where to take it.
        let mine = m.holder == Some(me.id) && m.state == mark::CARRIED;
        match m.kind {
            mark::FLAG => {
                let own = m.team == me.team;
                if mine {
                    continue;
                }
                let word = match (own, m.state) {
                    (true, mark::HOME) if custom.carrying(me.id).is_some() => "SCORE",
                    (true, mark::HOME) => "DEFEND",
                    (true, mark::CARRIED) => "STOP THEM",
                    (true, _) => "RETURN",
                    (false, mark::CARRIED) => "ESCORT",
                    (false, _) => "TAKE",
                };
                out.push(Spot { at: m.at + Vec3::Y * 2.6, letter: "FLAG".into(), color: side_color(m.team), line: format!("{word}  {}", far(m.at)) });
            }
            mark::HILL => {
                let color = if m.state == mark::CONTESTED { ui::WARN } else { holder_color(m, state) };
                out.push(Spot { at: m.at + Vec3::Y * 3.0, letter: "HILL".into(), color, line: far(m.at) });
            }
            mark::CORE if !mine => out.push(Spot { at: m.at + Vec3::Y * if m.state == mark::CARRIED { 2.5 } else { 1.4 }, letter: "CORE".into(), color: CORE_COLOR, line: far(m.at) }),
            _ => {}
        }
    }
    if v.game == Game::Race && !custom.marks.is_empty() {
        // Your next gate, and the one after it dimmed.
        let passed = custom.points(me.id) as usize;
        for (i, color) in [(0, ui::GOOD), (1, ui::DIM)] {
            let number = (passed + i) % custom.marks.len();
            if i == 1 && custom.marks.len() < 2 {
                break;
            }
            let gate = &custom.marks[number];
            out.push(Spot { at: gate.at + Vec3::Y * 4.4, letter: format!("{}", number + 1), color, line: if i == 0 { far(gate.at) } else { String::new() } });
        }
    }
    if v.game == Game::Titan
        && let Some((_, at)) = custom.titan.filter(|id| *id != me.id).and_then(|id| others.iter().find(|(o, _)| *o == id))
    {
        out.push(Spot { at: *at + Vec3::Y * 2.7, letter: "TITAN".into(), color: ui::WARN, line: far(*at) });
    }
    out.truncate(MARKERS as usize);
    out
}

fn holder_color(m: &Mark, state: &MatchState) -> Color {
    match m.holder.and_then(|id| state.roster.iter().find(|r| r.id == id)).map(|r| r.team) {
        Some(team) => side_color(team),
        None if m.team != NEUTRAL => side_color(m.team),
        None => NOBODY,
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn panels(
    rules: Res<Rules>,
    state: Res<MatchState>,
    screen: Res<Screen>,
    killcam: Res<crate::killcam::KillCam>,
    local: Query<&Player, With<LocalPlayer>>,
    mut nodes: Query<(&Part, &mut Node, Option<&mut BorderColor>, Option<&mut Visibility>), Without<Text>>,
    mut texts: Query<(&Part, &mut Text, &mut TextColor)>,
) {
    let (Some(v), Ok(me)) = (&rules.custom, local.single()) else { return };
    let shown = matches!(*screen, Screen::None | Screen::Chat) && matches!(state.phase, Phase::Live | Phase::Won) && !killcam.playing();
    let ranks = if v.tallied() { ranking(&state) } else { Vec::new() };
    // The best four and you, wherever you are.
    let mut list: Vec<&RosterEntry> = ranks.iter().copied().take(LEADERS).collect();
    if !list.iter().any(|r| r.id == me.id)
        && let Some(mine) = ranks.iter().find(|r| r.id == me.id)
    {
        list.pop();
        list.push(mine);
    }
    for (part, mut node, border, visibility) in &mut nodes {
        match *part {
            Part::Root => {
                if let Some(mut visibility) = visibility {
                    set(&mut *visibility, if shown { Visibility::Inherited } else { Visibility::Hidden });
                }
            }
            Part::Leader(i) => {
                let entry = list.get(i as usize);
                set(&mut node.display, if entry.is_some() { Display::Flex } else { Display::None });
                if let (Some(entry), Some(mut border)) = (entry, border) {
                    set(&mut *border, BorderColor::all(if v.solo() || v.game == Game::Infection { side_color(entry.team) } else if state.custom.titan == Some(entry.id) { ui::WARN } else { NOBODY }));
                }
            }
            _ => {}
        }
    }
    let (status, status_color) = if state.phase == Phase::Live { status(v, &state, me.into()) } else { (String::new(), ui::TEXT) };
    let mut extras: Vec<String> = state.custom.boosts.iter().filter(|b| b.player == me.id).map(|b| format!("{} {:.0}", if b.kind == boost::POWER { "DOUBLE DAMAGE" } else { "HASTE" }, b.left.ceil())).collect();
    if let Some((_, lives)) = state.custom.lives.iter().find(|(id, _)| *id == me.id) {
        extras.push(match lives {
            0 => "OUT UNTIL THE NEXT ROUND".into(),
            1 => "LAST LIFE".into(),
            n => format!("{n} LIVES"),
        });
    }
    for (part, mut words, mut color) in &mut texts {
        let entry = |i: u8| list.get(i as usize);
        let (wanted, tint) = match *part {
            Part::Clock => (clock(v, &state), if state.custom.resting { ui::DIM } else { ui::TEXT }),
            Part::Status => (status.clone(), status_color),
            Part::Extras => (extras.join("   "), ui::GOOD),
            Part::LeaderName(i) => entry(i).map_or((String::new(), ui::TEXT), |r| (r.name.clone(), if r.id == me.id { ui::ACCENT } else { ui::TEXT })),
            Part::LeaderPoints(i) => (entry(i).map_or(String::new(), |r| points(v, &state.custom, r.id)), ui::GOOD),
            _ => continue,
        };
        set(&mut words.0, wanted);
        set(&mut color.0, tint);
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn markers(
    rules: Res<Rules>,
    state: Res<MatchState>,
    screen: Res<Screen>,
    killcam: Res<crate::killcam::KillCam>,
    camera: Query<(&Camera, &GlobalTransform), With<WorldCamera>>,
    local: Query<(&Player, &Transform), With<LocalPlayer>>,
    others: Query<(&Player, &Transform, &Health), Without<LocalPlayer>>,
    mut nodes: Query<(&Part, &mut Node, Option<&mut BorderColor>, Option<&mut Visibility>), Without<Text>>,
    mut texts: Query<(&Part, &mut Text, &mut TextColor)>,
) {
    let (Some(v), Ok((camera, view)), Ok((me, body))) = (&rules.custom, camera.single(), local.single()) else { return };
    let showing = matches!(*screen, Screen::None | Screen::Chat) && state.phase == Phase::Live && !killcam.playing();
    let others: Vec<(u8, Vec3)> = others.iter().filter(|(_, _, h)| h.alive()).map(|(p, t, _)| (p.id, t.translation)).collect();
    let list = if showing { spots(v, &state, me.into(), body.translation, &others) } else { Vec::new() };
    for (part, mut node, border, visibility) in &mut nodes {
        match *part {
            Part::Marker(i) => {
                let spot = list.get(i as usize).and_then(|s| marker_position(camera, view, s.at));
                if let Some(mut visibility) = visibility {
                    set(&mut *visibility, if spot.is_some() { Visibility::Inherited } else { Visibility::Hidden });
                }
                if let Some(p) = spot {
                    set(&mut node.left, Val::Percent((p.x + 1.0) * 50.0));
                    set(&mut node.top, Val::Percent((1.0 - p.y) * 50.0));
                }
            }
            Part::MarkerBox(i) => {
                if let (Some(spot), Some(mut border)) = (list.get(i as usize), border) {
                    set(&mut *border, BorderColor::all(spot.color));
                }
            }
            _ => {}
        }
    }
    for (part, mut words, mut color) in &mut texts {
        let (wanted, tint) = match *part {
            Part::MarkerLetter(i) => list.get(i as usize).map_or((String::new(), Color::WHITE), |s| (s.letter.clone(), s.color)),
            Part::MarkerText(i) => (list.get(i as usize).map_or(String::new(), |s| s.line.clone()), ui::TEXT),
            _ => continue,
        };
        set(&mut words.0, wanted);
        set(&mut color.0, tint);
    }
}

/// The same places on the radar, pinned to its rim when out of range.
#[allow(clippy::type_complexity)]
fn minimap(
    mut commands: Commands,
    rules: Res<Rules>,
    state: Res<MatchState>,
    settings: Res<crate::settings::Settings>,
    pivots: Query<(Entity, Option<&Children>), With<crate::tactical::MinimapPivot>>,
    local: Query<(&Player, &Transform, &PlayerInput), With<LocalPlayer>>,
    others: Query<(&Player, &Transform), Without<LocalPlayer>>,
    mut icons: Query<(&Part, &mut Node, &mut BackgroundColor, &mut Visibility)>,
) {
    let (Ok((pivot, children)), Some(v), Ok((me, body, input))) = (pivots.single(), &rules.custom, local.single()) else { return };
    // The baked map image goes in first (see `tactical::minimap`).
    if children.is_none_or(|c| c.is_empty()) {
        return;
    }
    if !icons.iter().any(|(part, ..)| matches!(part, Part::Mini(_))) {
        for i in 0..MARKERS {
            commands.spawn((
                Part::Mini(i),
                Node { position_type: PositionType::Absolute, width: Val::Px(11.0), height: Val::Px(11.0), border: UiRect::all(Val::Px(2.0)), ..default() },
                BackgroundColor(NOBODY),
                BorderColor::all(Color::srgb(0.02, 0.04, 0.06)),
                Visibility::Hidden,
                ChildOf(pivot),
            ));
        }
        return;
    }
    let others: Vec<(u8, Vec3)> = others.iter().map(|(p, t)| (p.id, t.translation)).collect();
    let list = if state.phase == Phase::Live { spots(v, &state, me.into(), body.translation, &others) } else { Vec::new() };
    let radar = crate::tactical::RadarLayout::new(&settings, input.yaw, false);
    for (part, mut node, mut fill, mut visibility) in &mut icons {
        let Part::Mini(i) = *part else { continue };
        let Some(spot) = list.get(i as usize) else {
            set(&mut *visibility, Visibility::Hidden);
            continue;
        };
        set(&mut *visibility, Visibility::Inherited);
        let offset = (spot.at.xz() - body.translation.xz()).clamp_length_max(radar.range * 0.9) * radar.pixels_per_meter();
        set(&mut node.left, Val::Px((offset.x - 5.5).round()));
        set(&mut node.top, Val::Px((offset.y - 5.5).round()));
        set(&mut fill.0, spot.color);
    }
}

/// The things of the game standing about, one for each mark.
#[derive(Resource, Default)]
struct Things {
    /// The kind, side and size each was built for.
    built: Vec<(u8, u8, u32)>,
    all: Vec<Entity>,
    glow: Vec<Handle<StandardMaterial>>,
}

#[derive(Component)]
struct Thing(usize);

fn paint_of(team: u8) -> Paint {
    if team == NEUTRAL { Paint::White } else { crate::avatar::team_light(team) }
}

/// A flag on its pole, its cloth in strips that wave.
fn flag_model(paint: Paint) -> BlockModel {
    let mut m = BlockModel::new().cylinder(Paint::Metal, [0.0, 1.1, 0.0], [0.06, 2.2, 0.06]).shard(Paint::Gold, [0.0, 2.26, 0.0], [0.12, 0.14, 0.12]).cylinder(Paint::Steel, [0.0, 0.04, 0.0], [0.34, 0.08, 0.34]);
    for i in 0..6 {
        let x = 0.12 + i as f32 * 0.19;
        m = m.cube(paint, [x, 1.78 - (i as f32 * 0.9).sin() * 0.05, (i as f32 * 1.2).sin() * 0.07], [0.2, 0.72 - i as f32 * 0.035, 0.035]).rotated([0.0, (i as f32 * 1.2).cos() * -24.0, 0.0]);
    }
    m
}

fn core_model() -> BlockModel {
    let mut m = BlockModel::new().shard(Paint::Glow, [0.0, 0.45, 0.0], [0.42, 0.42, 0.42]).anim(Anim::Pulse).shard(Paint::White, [0.0, 0.45, 0.0], [0.24, 0.24, 0.24]);
    for i in 0..3 {
        let a = i as f32 * 60.0;
        m = m.cube(Paint::Dark, [0.0, 0.45, 0.0], [0.64, 0.05, 0.05]).rotated([0.0, a, 0.0]).cube(Paint::Gold, [0.0, 0.45, 0.0], [0.05, 0.64, 0.05]).rotated([0.0, 0.0, a]);
    }
    m
}

#[allow(clippy::too_many_arguments)]
fn things(
    time: Res<Time>,
    mut commands: Commands,
    state: Res<MatchState>,
    rules: Res<Rules>,
    art: Res<Art>,
    mut things: ResMut<Things>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    local: Query<(Entity, &Player), With<LocalPlayer>>,
    subject: Res<crate::view::ViewSubject>,
    mut places: Query<(&Thing, &mut Transform, &mut Visibility)>,
) {
    let marks = &state.custom.marks;
    let built: Vec<(u8, u8, u32)> = marks.iter().map(|m| (m.kind, if m.kind == mark::FLAG { m.team } else { NEUTRAL }, if matches!(m.kind, mark::HILL | mark::GATE) { (m.size * 100.0) as u32 } else { 0 })).collect();
    if things.built != built {
        for entity in things.all.drain(..) {
            commands.entity(entity).try_despawn();
        }
        things.glow.clear();
        for (i, m) in marks.iter().enumerate() {
            let glow = materials.add(StandardMaterial { base_color: NOBODY.with_alpha(0.6), unlit: true, alpha_mode: AlphaMode::Blend, double_sided: true, cull_mode: None, ..default() });
            things.glow.push(glow.clone());
            let root = commands.spawn((MatchEntity, Thing(i), Transform::from_translation(m.at), Visibility::Inherited)).id();
            let mut light = |color: Paint, height: f32, strength: f32, range: f32| {
                let [r, g, b] = oz_core::lighting::light_colour(color);
                commands.entity(root).with_child((PointLight { color: Color::srgb(r, g, b), intensity: strength, range, ..default() }, Transform::from_xyz(0.0, height, 0.0)));
            };
            match m.kind {
                mark::FLAG => {
                    light(paint_of(m.team), 1.8, 40_000.0, 9.0);
                    art.spawn(&mut commands, root, &art.bake(&flag_model(paint_of(m.team)), &mut meshes));
                }
                mark::CORE => {
                    light(Paint::Glow, 0.8, 90_000.0, 13.0);
                    art.spawn(&mut commands, root, &art.bake(&core_model(), &mut meshes));
                }
                mark::HILL => {
                    // A ring on the ground and a low wall of light round it.
                    let flat = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
                    let ring = meshes.add(Annulus::new(m.size - 0.3, m.size));
                    let wall = meshes.add(Extrusion::new(Annulus::new(m.size - 0.04, m.size), 0.9));
                    commands.entity(root).with_children(|hill| {
                        hill.spawn((Mesh3d(ring), MeshMaterial3d(glow.clone()), Transform::from_xyz(0.0, 0.07, 0.0).with_rotation(flat), NotShadowCaster));
                        hill.spawn((Mesh3d(wall), MeshMaterial3d(glow.clone()), Transform::from_xyz(0.0, 0.45, 0.0).with_rotation(flat), NotShadowCaster));
                    });
                }
                _ => {
                    // A hoop to go through, standing on the ground.
                    let hoop = meshes.add(Torus::new(m.size - 0.14, m.size + 0.02));
                    commands.entity(root).with_child((Mesh3d(hoop), MeshMaterial3d(glow.clone()), Transform::from_xyz(0.0, m.size * 0.55, 0.0).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)), NotShadowCaster));
                }
            }
            things.all.push(root);
        }
        things.built = built;
        return;
    }
    let me = local.single().ok();
    let own_eyes = subject.0.is_none_or(|e| me.is_some_and(|(local, _)| local == e));
    let t = time.elapsed_secs();
    let k = 1.0 - (-time.delta_secs() * 18.0).exp();
    for (thing, mut transform, mut visibility) in &mut places {
        let Some(m) = marks.get(thing.0) else { continue };
        let carried = m.state == mark::CARRIED;
        let mine = carried && own_eyes && me.is_some_and(|(_, p)| m.holder == Some(p.id));
        // On your own back it would only be in the way.
        set(&mut *visibility, if mine || state.phase == Phase::Lobby { Visibility::Hidden } else { Visibility::Inherited });
        let (lift, spin) = match m.kind {
            mark::CORE if carried => (1.75, t * 3.0),
            mark::CORE => (0.35 + (t * 2.0).sin() * 0.1, t),
            mark::FLAG if carried => (0.75, t * 0.6),
            mark::FLAG if m.state == mark::DROPPED => (0.0, t * 0.4),
            mark::FLAG => (0.0, (t * 1.3).sin() * 0.12),
            mark::GATE => (0.0, m.yaw),
            _ => (0.0, 0.0),
        };
        let want = m.at + Vec3::Y * lift;
        let near = transform.translation.distance(want) < 6.0;
        transform.translation = if near && carried { transform.translation.lerp(want, k) } else { want };
        transform.rotation = Quat::from_rotation_y(spin);
    }
    let v = rules.custom.as_ref();
    let passed = me.map_or(0, |(_, p)| state.custom.points(p.id)) as usize;
    let gates = marks.len().max(1);
    for (i, (m, glow)) in marks.iter().zip(&things.glow).enumerate() {
        let color = match m.kind {
            mark::HILL if m.state == mark::CONTESTED => ui::WARN.with_alpha(0.35 + 0.25 * (t * 9.0).sin().abs()),
            mark::HILL => holder_color(m, &state).with_alpha(0.45),
            mark::GATE if v.is_some_and(|v| v.game == Game::Race) => {
                if i == passed % gates { ui::GOOD.with_alpha(0.85) } else if i == (passed + 1) % gates { ui::ACCENT.with_alpha(0.4) } else { NOBODY.with_alpha(0.12) }
            }
            _ => continue,
        };
        // Look before touching: `get_mut` alone marks the material changed (a re-upload).
        if materials.get(glow).is_some_and(|m| m.base_color != color)
            && let Some(mut material) = materials.get_mut(glow)
        {
            material.base_color = color;
        }
    }
}

/// Embers off the core, and off whoever is boosted.
fn burn(time: Res<Time>, state: Res<MatchState>, players: Query<(&Player, &Transform, Has<LocalPlayer>)>, mut sparks: ResMut<Sparks>, mut carry: Local<f32>) {
    *carry += time.delta_secs();
    if *carry < 1.0 / 15.0 {
        return;
    }
    *carry = 0.0;
    let ember = |born: [f32; 4], spread: f32| Emitter { spread, color: (born, [born[0] * 0.3, born[1] * 0.3, born[2] * 0.3, 0.0]), ..preset::SOLAR };
    for m in state.custom.marks.iter().filter(|m| m.kind == mark::CORE) {
        sparks.0.burst(&ember([5.0, 2.4, 0.5, 0.9], 0.3), m.at + Vec3::Y * if m.state == mark::CARRIED { 2.1 } else { 0.8 }, Vec3::Y, 1.0, None);
    }
    for b in &state.custom.boosts {
        // (Not in your own eyes.)
        if let Some((_, body, false)) = players.iter().find(|(p, ..)| p.id == b.player) {
            sparks.0.burst(&ember(if b.kind == boost::POWER { [6.0, 0.8, 0.5, 0.9] } else { [0.8, 5.0, 4.0, 0.9] }, 0.4), body.translation + Vec3::Y, Vec3::Y, 1.0, None);
        }
    }
}

/// The titan stands a head above everyone.
fn stand_tall(state: Res<MatchState>, players: Query<(&Player, &Rig)>, mut bodies: Query<&mut Transform, Without<Player>>) {
    for (player, rig) in &players {
        let size = if state.custom.titan == Some(player.id) { 1.22 } else { 1.0 };
        if let Ok(mut body) = bodies.get_mut(rig.body)
            && body.scale.x != size
        {
            body.scale = Vec3::splat(size);
        }
    }
}

#[derive(Component)]
struct Table;

/// The table of a game players win by themselves, held up in a match and shown at its end.
#[allow(clippy::too_many_arguments)]
fn table(
    mut commands: Commands,
    controls: Res<crate::input::Controls>,
    screen: Res<Screen>,
    rules: Res<Rules>,
    state: Res<MatchState>,
    local: Query<&Player, With<LocalPlayer>>,
    old: Query<Entity, With<Table>>,
    mut shown: Local<Option<Vec<(u8, u16, u16, u16, u8)>>>,
) {
    let Some(v) = rules.custom.as_ref().filter(|v| v.tallied()) else { return };
    let results = *screen == Screen::GameOver && state.phase == Phase::Won;
    let wanted = (results || controls.scoreboard && *screen == Screen::None).then(|| ranking(&state).iter().map(|r| (r.id, state.custom.points(r.id), r.kills, r.deaths, r.team)).collect::<Vec<_>>());
    if *shown == wanted {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    shown.clone_from(&wanted);
    let Some(rows) = wanted else { return };
    let me = local.single().map_or(255, |p| p.id);
    commands.spawn((MatchEntity, Table, Node { position_type: PositionType::Absolute, top: Val::Px(110.0), right: if results { Val::Px(24.0) } else { Val::Px(370.0) }, width: Val::Px(540.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), padding: UiRect::all(Val::Px(12.0)), ..default() }, BackgroundColor(Color::srgba(0.02, 0.04, 0.06, 0.88)), GlobalZIndex(crate::layers::TABLE))).with_children(|list| {
        let line = |list: &mut ChildSpawnerCommands, cells: [String; 4], color: Color, edge: Color, own: bool| {
            list.spawn((Node { width: Val::Percent(100.0), padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)), border: UiRect::left(Val::Px(5.0)), ..default() }, BorderColor::all(edge), BackgroundColor(if own { Color::srgba(0.2, 0.26, 0.22, 0.95) } else { Color::NONE }))).with_children(|row| {
                for (cell, width) in cells.into_iter().zip([46.0, 26.0, 14.0, 14.0]) {
                    row.spawn(Node { width: Val::Percent(width), ..default() }).with_children(|c| ui::label(c, cell, 16.0, color));
                }
            });
        };
        line(list, [v.name.clone(), "POINTS".into(), "KILLS".into(), "DOWN".into()], ui::ACCENT, Color::NONE, false);
        for (id, _, kills, deaths, team) in rows {
            line(list, [name(&state, id).to_string(), points(v, &state.custom, id), kills.to_string(), deaths.to_string()], ui::TEXT, side_color(team), id == me);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u8, team: u8, name: &str) -> RosterEntry {
        RosterEntry { id, team, name: name.into(), ..Default::default() }
    }

    fn state(points: &[(u8, u16)]) -> MatchState {
        let mut state = MatchState { phase: Phase::Live, ..Default::default() };
        state.roster = vec![entry(0, 3, "ME"), entry(1, 4, "BOB"), entry(2, 5, "ANN")];
        state.custom.tally = points.to_vec();
        state
    }

    #[test]
    fn the_best_are_first_and_the_winner_is_named() {
        let mut state = state(&[(1, 5), (2, 9)]);
        assert_eq!(ranking(&state).iter().map(|r| r.id).collect::<Vec<_>>(), [2, 1, 0]);
        let rules = Variant::of(Game::FreeForAll);
        state.custom.champion = Some(2);
        assert_eq!(result(&state, Some(&rules), Some(0)).0, "ANN WINS");
        assert_eq!(result(&state, Some(&rules), Some(2)).0, "YOU WIN");
        state.custom.champion = None;
        assert_eq!(result(&state, Some(&rules), Some(0)).0, "DRAW");
    }

    #[test]
    fn a_race_points_at_your_next_gate() {
        let v = Variant::of(Game::Race);
        let mut state = state(&[(0, 4)]);
        let gate = |x: f32| Mark { kind: mark::GATE, team: NEUTRAL, at: Vec3::X * x, home: Vec3::ZERO, state: mark::HOME, holder: None, size: 4.0, yaw: 0.0 };
        state.custom.marks = vec![gate(0.0), gate(10.0), gate(20.0)];
        let me = Me { id: 0, team: 3 };
        let spots = spots(&v, &state, me, Vec3::ZERO, &[]);
        assert_eq!(spots.iter().map(|s| s.letter.as_str()).collect::<Vec<_>>(), ["2", "3"]);
        assert_eq!(points(&v, &state.custom, 0), "LAP 2  1/3");
    }

    #[test]
    fn you_are_told_about_the_flag_that_matters() {
        let v = Variant::of(Game::Flag);
        let mut state = state(&[]);
        let flag = |team: u8| Mark { kind: mark::FLAG, team, at: Vec3::ZERO, home: Vec3::ZERO, state: mark::HOME, holder: None, size: 0.0, yaw: 0.0 };
        state.custom.marks = vec![flag(0), flag(1)];
        let me = Me { id: 0, team: 0 };
        assert_eq!(status(&v, &state, me).0, "TAKE THEIR FLAG");
        state.custom.marks[0] = Mark { state: mark::CARRIED, holder: Some(1), ..flag(0) };
        assert_eq!(status(&v, &state, me).0, "BOB HAS YOUR FLAG");
        state.custom.marks[1] = Mark { state: mark::CARRIED, holder: Some(0), ..flag(1) };
        assert!(status(&v, &state, me).0.starts_with("YOU HAVE THEIR FLAG"));
        // What you carry has no marker; where to bring it does.
        assert_eq!(spots(&v, &state, me, Vec3::ZERO, &[]).len(), 1);
    }
}
