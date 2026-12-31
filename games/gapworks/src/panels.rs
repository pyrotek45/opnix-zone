//! Every screen except the driving one: what is drawn is worked out from the game, and every
//! button does an `Act`. Panels are laid out again when something they say has changed.

use crate::{
    art,
    bench::Tool,
    controls::{self, Job, PAD_SLOT, Place, pretty},
    drive::View,
    game::{Act, Dev, Field, Game, Mode, Screen, Slide},
    lobby,
    maker::OWN,
    maker_view,
    save::{self, Kind},
    table::{CHANNEL, emblem},
    tutor,
    ui::*,
};
use bevy::{math::IVec3, input::mouse::AccumulatedMouseScroll, platform::collections::HashMap, prelude::*, ui::ScrollPosition};
use crate::{game::is_puzzle, pieces};
use oz_core::history::Row;
use oz_input::pad::Family as PadFamily;
use std::hash::{Hash, Hasher};
use oz_brick::{build::{Build, Finish, Source}, catalog::{self, def, kind}, control::Mode as ChannelMode, level::Sport, levels::{self, custom::Kind as Piece}, part::{Family, Material}};

#[derive(Component)]
pub struct Panel;

/// A list longer than its panel; remembers how far down it was.
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Roll(pub u8);

#[derive(Resource, Default)]
pub struct Icons {
    prints: HashMap<u64, Handle<Image>>,
    parts: HashMap<u16, Handle<Image>>,
    stickers: HashMap<u8, Handle<Image>>,
    pieces: HashMap<Piece, Handle<Image>>,
    down: HashMap<(u8, u8), f32>,
}

impl Icons {
    /// How far down a list was.
    pub fn down(&self, list: u8, tab: u8) -> f32 {
        self.down.get(&(list, tab)).copied().unwrap_or(0.0)
    }
    pub fn piece(&mut self, images: &mut Assets<Image>, k: Piece) -> Handle<Image> {
        self.pieces.entry(k).or_insert_with(|| images.add(maker_view::icon(k))).clone()
    }
    fn part(&mut self, images: &mut Assets<Image>, k: u16) -> Handle<Image> {
        self.parts.entry(k).or_insert_with(|| images.add(art::part_icon(k))).clone()
    }
    /// A picture of a whole machine.
    fn print(&mut self, images: &mut Assets<Image>, b: &Build) -> Handle<Image> {
        let mut h = std::hash::DefaultHasher::new();
        for p in &b.parts { (p.kind, p.at, p.rot, p.colour).hash(&mut h) }
        self.prints.entry(h.finish()).or_insert_with(|| images.add(art::blueprint(b))).clone()
    }
    fn sticker(&mut self, images: &mut Assets<Image>, i: u8) -> Handle<Image> {
        self.stickers.entry(i).or_insert_with(|| images.add(art::sticker(i))).clone()
    }
}

pub struct Look<'a> {
    /// The pad in hand; None with mouse and keyboard.
    pub hand: Option<PadFamily>,
    /// The pad used last.
    pub family: PadFamily,
    pub g: &'a Game,
    pub icons: &'a mut Icons,
    pub images: &'a mut Assets<Image>,
}

const PAINTS: [[u8; 3]; 24] = [
    [214, 48, 42], [236, 104, 40], [246, 190, 40], [250, 226, 90], [140, 200, 60], [44, 150, 74], [30, 100, 60], [38, 160, 160],
    [70, 180, 230], [40, 104, 190], [36, 54, 120], [128, 84, 180], [190, 80, 170], [240, 130, 176], [250, 200, 190], [150, 80, 50],
    [96, 62, 44], [206, 172, 122], [240, 226, 196], [240, 240, 236], [170, 176, 184], [110, 116, 126], [58, 62, 70], [24, 26, 30],
];

fn rgb(c: [u8; 3]) -> Color {
    Color::srgb_u8(c[0], c[1], c[2])
}

pub fn rolling(roll: u8, node: Node, down: f32) -> impl Bundle {
    (Node { overflow: Overflow::scroll_y(), ..node }, Roll(roll), ScrollPosition(vec2(0.0, down)), Interaction::None)
}

#[allow(clippy::too_many_arguments)]
pub fn draw(mut commands: Commands, game: Res<Game>, view: Res<View>, old: Query<Entity, With<Panel>>, mut icons: ResMut<Icons>, mut images: ResMut<Assets<Image>>, mut was: Local<String>) {
    let g = &*game;
    let shown = g.result.as_ref().map_or(0, |r| (r.shown * 2.5) as u32);
    let murmurs = g.online.as_ref().map_or(0, |o| o.talk.iter().filter(|t| t.3 < 6.0).count());
    let key = format!("{murmurs} {} {} {} {} {} {shown} {:?} {} {}", g.version, g.bench.version, view.hand().map_or(9, |f| f as u8), view.help, g.text, g.screen(), if g.making() { g.maker.version } else { 0 }, g.maker.check.as_ref().map_or(0, |c| c.tried.load(std::sync::atomic::Ordering::Relaxed)));
    if key == *was { return }
    *was = key;
    for e in &old { commands.entity(e).despawn() }
    let mut l = Look { hand: view.hand(), family: view.family, g, icons: &mut icons, images: &mut images };
    let mut put = |node: Node, z: i32, inside: &mut dyn FnMut(&mut Pen)| {
        commands.spawn((Panel, GlobalZIndex(z), Node { position_type: PositionType::Absolute, ..node })).with_children(|c| inside(&mut Pen { c }));
    };
    let full = |shade: bool| Node { width: Val::Percent(100.0), height: Val::Percent(100.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, padding: if shade { UiRect::ZERO } else { UiRect::top(px(120.0)) }, ..default() };
    match g.screen() {
        Screen::Maker => maker_view::panels(&mut put, &mut l, view.hand()),
        Screen::Bench => { bench(&mut put, &mut l, view.hand()); lobby::building(&mut put, &mut l); lobby::murmur(&mut put, &mut l, 200.0) }
        Screen::Drive => lobby::murmur(&mut put, &mut l, 150.0),
        Screen::Title => {
            put(Node { left: px(60.0), top: Val::Percent(14.0), ..default() }, 2, &mut |p| {
                p.node(column(10.0), (), |p| {
                    p.node(Node { column_gap: px(6.0), margin: UiRect::bottom(px(14.0)), ..default() }, (), |p| for (i, c) in "GAPWORKS".chars().enumerate() {
                        let colour = [RED, Color::srgb(0.16, 0.42, 0.78), YELLOW, GREEN][i % 4];
                        p.plate(Node { width: px(68.0), height: px(78.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }, colour, |p| {
                            for x in [8.0, 38.0] { p.node(Node { border_radius: BorderRadius::top(px(4.0)), position_type: PositionType::Absolute, left: px(x), top: px(-8.0), width: px(22.0), height: px(9.0), ..default() }, BackgroundColor(colour), |_| {}); }
                            p.text(c, 50.0, if i % 4 == 2 { INK } else { Color::WHITE });
                        });
                    });
                    let story = g.stories.iter().flatten().max_by_key(|s| s.seconds as u32);
                    let last = g.stories.get(g.settings.last_story as usize).and_then(|s| s.as_ref()).or(story);
                    if let Some(s) = last {
                        let n = (s.cleared() as usize + 1).min(levels::all().len());
                        p.button(Act::Continue, Node { width: px(420.0), height: px(66.0), flex_direction: FlexDirection::Column, ..default() }, YELLOW, |p| { p.text("Carry on", 25.0, INK); p.text(format!("Level {n}: {}", levels::number(n).name), 16.0, INK); });
                    }
                    for (word, act, colour) in [("Story mode", Act::Go(Screen::Slots), if last.is_some() { PLATE } else { YELLOW }), ("Race, battle, football...", Act::Go(Screen::Games), PLATE), ("Puzzles for odd machines", Act::Go(Screen::Puzzles), PLATE), ("Online lobby", Act::Go(Screen::Online), PLATE), ("Creative mode: every part", Act::Creative, PLATE), ("Make your own levels", Act::Go(Screen::Makers), PLATE), ("How to build", Act::Go(Screen::Handbook), PLATE), ("Settings", Act::Go(Screen::Settings), PLATE), (way_out(), Act::Ask("Leave the game?", Box::new(Act::Quit)), PLATE)] {
                        p.button(act, Node { width: px(420.0), height: px(54.0), ..default() }, colour, |p| { p.text(word, 24.0, INK); });
                    }
                });
            });
        }
        s => {
            put(full(true), 5, &mut |p| {
                p.plate(padded(column(16.0), 30.0, 24.0), PLATE, |p| sheet(p, &mut l, s));
            });
        }
    }
    if let Some(at) = g.lesson && g.screen() == Screen::Bench && let Some(step) = tutor::first_machine().get(at) {
        put(Node { width: Val::Percent(100.0), top: px(if g.bench.mirror || g.bench.ends { 190.0 } else { 142.0 }), justify_content: JustifyContent::Center, ..default() }, 3, &mut |p| {
            p.plate(padded(column(6.0), 22.0, 14.0), YELLOW, |p| {
                p.text(format!("{}.  {}", at + 1, step.title), 24.0, INK);
                p.lines(g.controls.fill(step.text, l.hand), 18.0, INK, 620.0);
                p.row(10.0, |p| {
                    if let Some(a) = &step.show { p.press(a.clone(), "Show me", PLATE); }
                    p.press(Act::SkipLesson, "Skip lessons", NONE);
                });
            });
        });
    }
    if g.dev && g.dev_panel {
        put(Node { right: px(18.0), top: Val::Percent(40.0), ..default() }, 8, &mut |p| {
            p.plate(padded(column(5.0), 12.0, 10.0), INK, |p| {
                p.text("Dev mode (F12)", 17.0, YELLOW);
                if let Some(q) = &g.play { p.text(format!("{:.2} ms a tick, {:.1} s", q.cost, q.now.time), 15.0, Color::WHITE); }
                p.node(Node { max_width: px(250.0), ..wrap(5.0) }, (), |p| for (word, d) in [("Unlock parts", Dev::Unlock), ("Win level", Dev::WinLevel), ("All stars", Dev::Stars), ("Pause", Dev::Pause), ("One tick", Dev::Step), ("Hop", Dev::Hop), ("Skip ahead", Dev::Skip), ("Autopilot", Dev::Autopilot), ("Winner 1", Dev::LoadWinner(0)), ("Winner 2", Dev::LoadWinner(1)), ("Winner 3", Dev::LoadWinner(2))] { p.press(Act::Dev(d), word, DIM); });
            });
        });
    }
    if !g.toasts.is_empty() {
        put(Node { width: Val::Percent(100.0), bottom: px(120.0), justify_content: JustifyContent::Center, ..default() }, 9, &mut |p| {
            p.node(Node { align_items: AlignItems::Center, ..column(6.0) }, (), |p| for (t, _) in &g.toasts {
                p.node(Node { border_radius: BorderRadius::all(px(9.0)), padding: pad(18.0, 9.0), ..default() }, BackgroundColor(INK), |p| p.lines(t.as_str(), 19.0, Color::WHITE, 700.0));
            });
        });
    }
}

pub type Put<'a> = dyn FnMut(Node, i32, &mut dyn FnMut(&mut Pen)) + 'a;

// ---------------------------------------------------------------------------- the bench

fn bench(put: &mut Put, l: &mut Look, hand: Option<PadFamily>) {
    let g = l.g;
    let b = &g.bench;
    // Tools along the top.
    put(Node { left: px(18.0), right: px(18.0), top: px(16.0), justify_content: JustifyContent::SpaceBetween, ..default() }, 1, &mut |p| {
        p.plate(padded(row(8.0), 8.0, 7.0), PLATE, |p| {
            p.press(Act::Go(Screen::Pause), "Menu", DIM);
            p.press(Act::Type(Field::BuildName), &b.build.name, NONE);
            p.press(Act::Save, "Save", DIM);
            p.press(Act::Go(Screen::Garage), "Blueprints", DIM);
        });
        p.plate(padded(row(4.0), 8.0, 7.0), PLATE, |p| for (i, t) in Tool::ALL.into_iter().enumerate() {
            p.button(Act::Tool(t), Node { flex_direction: FlexDirection::Column, width: px(62.0), height: px(46.0), ..default() }, if b.tool == t { YELLOW } else { NONE }, |p| {
                p.text(t.name(), 16.0, INK);
                p.text(((i + 1) % 10).to_string(), 14.0, SOFT);
            });
        });
        p.plate(padded(row(8.0), 8.0, 7.0), PLATE, |p| {
            p.press(Act::Undo, "Undo", if b.can_undo() { DIM } else { NONE });
            p.press(Act::Redo, "Redo", if b.can_redo() { DIM } else { NONE });
            p.press(Act::History, "History", lit(g.history));
            p.press(Act::Test, "Test drive", GREEN);
        });
    });
    // What makes building quick.
    put(Node { left: px(392.0), right: px(358.0), top: px(84.0), align_items: AlignItems::Center, ..column(6.0) }, 1, &mut |p| {
        p.plate(padded(row(5.0), 8.0, 5.0), PLATE, |p| {
            p.press(Act::Go(Screen::Pieces), "Ready pieces", YELLOW);
            p.press(Act::Mirror, "Mirror sides", lit(b.mirror));
            p.press(Act::MirrorEnds, "Mirror ends", lit(b.ends));
            p.press(Act::Fill, "Fill side", DIM);
            p.press(Act::Again, "Again", DIM);
            for (i, word) in ["Front", "Side", "Top", "3D"].into_iter().enumerate() { p.press(Act::See(i as u8), word, NONE); }
        });
        if b.mirror || b.ends {
            // Where the mirror stands, and how to put it somewhere else.
            let (less, more) = if b.mirror { ("Left", "Right") } else { ("Back", "Forward") };
            p.plate(padded(row(5.0), 8.0, 5.0), PLATE, |p| {
                p.text("Mirror line", 16.0, SOFT);
                p.press(Act::MoveMiddle(-1), less, DIM);
                p.press(Act::MoveMiddle(1), more, DIM);
                p.press(Act::MiddleHere, "Through selected part", if b.selected.is_empty() { NONE } else { YELLOW });
            });
        }
    });
    // The parts drawer.
    put(Node { left: px(18.0), top: px(96.0), bottom: px(96.0), ..default() }, 1, &mut |p| {
        p.plate(Node { column_gap: px(8.0), padding: pad(8.0, 8.0), ..default() }, PLATE, |p| {
            p.node(column(3.0), (), |p| for f in Family::ALL {
                let icon = l.icons.part(l.images, kind(emblem(f)));
                p.button(Act::Drawer(f), Node { flex_direction: FlexDirection::Column, width: px(86.0), height: px(55.0), ..default() }, if b.drawer == f && g.find.is_empty() { YELLOW } else { NONE }, |p| {
                    p.node(Node { width: px(33.0), height: px(33.0), ..default() }, ImageNode::new(icon), |_| {});
                    p.text(f.name(), 15.0, INK);
                });
            });
            p.node(column(8.0), (), |p| {
                p.press(Act::Type(Field::FindPart), &if g.find.is_empty() { "Find a part...".to_string() } else { format!("\"{}\"  (clear with a tab)", g.find) }, DIM);
                if !g.recent.is_empty() && g.find.is_empty() {
                    p.row(3.0, |p| for k in &g.recent {
                        let icon = l.icons.part(l.images, *k);
                        p.button(Act::Part(*k), Node { width: px(39.0), height: px(39.0), ..default() }, if b.part == *k && b.tool == Tool::Build { YELLOW } else { DIM }, |p| { p.node(Node { width: px(34.0), height: px(34.0), ..default() }, ImageNode::new(icon), |_| {}); });
                    });
                }
                let mut list: Vec<u16> = (0..catalog::all().len() as u16).filter(|k| if g.find.is_empty() { def(*k).family == b.drawer } else { def(*k).name.to_lowercase().contains(&g.find) || def(*k).blurb.to_lowercase().contains(&g.find) }).collect();
                list.sort_by_key(|k| (!b.owns(def(*k)), def(*k).unlock));
                let id = if g.find.is_empty() { Family::ALL.iter().position(|f| *f == b.drawer).unwrap_or(0) as u8 } else { 99 };
                let down = l.icons.down.get(&(0, id)).copied().unwrap_or(0.0);
                p.c.spawn((rolling(0, Node { width: px(252.0), flex_grow: 1.0, flex_basis: px(0.0), align_content: AlignContent::FlexStart, ..wrap(4.0) }, down), Tab(id))).with_children(|c| {
                    let mut p = Pen { c };
                    for k in list {
                        let mine = b.owns(def(k));
                        let icon = l.icons.part(l.images, k);
                        let tint = if mine { Color::WHITE } else { Color::srgba(0.25, 0.25, 0.3, 0.35) };
                        p.button(Act::Part(k), Node { flex_direction: FlexDirection::Column, width: px(81.0), height: px(92.0), overflow: Overflow::clip(), flex_shrink: 0.0, ..default() }, if b.part == k && b.tool == Tool::Build { YELLOW } else { DIM }, |p| {
                            p.node(Node { width: px(58.0), height: px(58.0), ..default() }, ImageNode::new(icon).with_color(tint), |_| {});
                            p.c.spawn((Text::new(if mine { def(k).name.to_string() } else if b.limit.allows(def(k)) { format!("Level {}", def(k).unlock) } else { "Not here".to_string() }), TextFont::from_font_size(12.0), TextColor(if mine { INK } else { SOFT }), TextLayout::justify(Justify::Center), Node { max_width: px(77.0), ..default() }));
                        });
                    }
                });
            });
        });
    });
    if g.history {
        let past = &b.past;
        put(Node { right: px(18.0), top: px(96.0), bottom: px(96.0), ..default() }, 1, &mut |p| history(p, l, past.rows(), past.branches(), &|n| past.look(&b.build, n).map_or(String::new(), |(now, was)| crate::bench::told(was, now))));
    }
    // What the tool in use needs.
    if !g.history { put(Node { right: px(18.0), top: px(96.0), ..default() }, 1, &mut |p| {
        // Long lists of choices roll rather than run into what is below.
        let down = l.icons.down(10, b.tool as u8);
        p.plate(Node { width: px(330.0), max_height: px(690.0), padding: pad(0.0, 14.0), ..default() }, PLATE, |p| {
            p.c.spawn((rolling(10, Node { width: px(330.0), flex_shrink: 0.0, padding: pad(16.0, 0.0), ..column(10.0) }, down), Tab(b.tool as u8))).with_children(|c| tool_panel(&mut Pen { c }, l, hand.is_some()));
        });
    }) }
    // Along the bottom: keys, checklist, level.
    put(Node { left: px(18.0), right: px(18.0), bottom: px(18.0), align_items: AlignItems::FlexEnd, justify_content: JustifyContent::SpaceBetween, ..default() }, 1, &mut |p| {
        p.plate(Node { flex_shrink: 0.0, ..padded(row(2.0), 12.0, 8.0) }, PLATE, |p| {
            let cap = |j: Job| g.controls.cap(j, hand);
            let mut keys: Vec<(Vec<String>, &str)> = if hand.is_some() { vec![(vec![cap(Job::Place)], "Place"), (vec![cap(Job::Tip), cap(Job::Turn)], "Turn"), (vec![cap(Job::Delete)], "Remove"), (vec![cap(Job::Undo)], "Undo"), (vec![cap(Job::Test)], "Test")] }
                else { vec![(vec![cap(Job::Turn), cap(Job::Tip), cap(Job::Roll)], "Turn"), (vec![cap(Job::RemoveHere)], "Remove"), (vec![cap(Job::Mirror)], "Mirror"), (vec![cap(Job::Again)], "Again"), (vec![format!("{} + drag", cap(Job::Look))], "Look")] };
            if let Some(f) = hand { keys.push((vec![f.label(GamepadButton::East).into()], "Back")) }
            for (caps, what) in &keys { p.hint(&caps.iter().filter(|c| !c.is_empty()).map(String::as_str).collect::<Vec<_>>(), what); }
        });
        if !b.limit.say.is_empty() {
            let over = b.limit.most > 0 && b.build.parts.len() > b.limit.most;
            p.plate(padded(column(2.0), 16.0, 9.0), YELLOW, |p| {
                p.text(b.limit.say, 18.0, INK);
                if b.limit.most > 0 { p.text(format!("{} of {} used", b.build.parts.len(), b.limit.most), 16.0, if over { RED } else { INK }); }
            });
        }
        let problems = if g.settings.problems && !b.build.parts.is_empty() { b.build.problems() } else { Vec::new() };
        if !problems.is_empty() {
            p.plate(padded(column(4.0), 14.0, 9.0), PLATE, |p| for q in problems.iter().take(3) {
                let act = q.part.map_or(Act::None, Act::Select);
                p.button(act, Node { column_gap: px(8.0), justify_content: JustifyContent::FlexStart, ..default() }, NONE, |p| {
                    p.text(if q.serious { "!" } else { "·" }, 18.0, if q.serious { RED } else { SOFT });
                    p.lines(q.text.as_str(), 16.0, INK, 330.0);
                });
            });
        }
        p.plate(padded(row(8.0), 10.0, 8.0), PLATE, |p| {
            let all = levels::all().len();
            let arena = g.here().ring > 0.0;
            let puzzle = is_puzzle(g.level);
            let own = g.level == OWN || arena || puzzle || g.mode == Mode::Online;
            if g.mode != Mode::Story && !own { p.press(Act::Level((g.level + all) % (all + 1)), "←", DIM); }
            let say = if own { g.here().name.to_string() } else if g.level == 0 { "Test Yard".to_string() } else { format!("{}.  {}", g.level, levels::number(g.level).name) };
            p.button(if g.mode == Mode::Online { Act::None } else { Act::Go(if g.mode == Mode::Story { Screen::Story } else if puzzle { Screen::Puzzles } else { Screen::Levels }) }, Node { flex_direction: FlexDirection::Column, width: px(230.0), ..default() }, NONE, |p| {
                p.text(say, 19.0, INK);
                p.text(g.here().place.name(), 14.0, SOFT);
            });
            if g.mode != Mode::Story && !own { p.press(Act::Level((g.level + 1) % (all + 1)), "→", DIM); }
        });
    });
}

/// Every step there has been, newest first, with a line for each branch.
pub fn history(p: &mut Pen, l: &mut Look, rows: Vec<Row>, branches: usize, told: &dyn Fn(u64) -> String) {
    /// Rows and branches drawn at most; the one that is current is always among them.
    const SHOWN: usize = 120;
    const LANES: usize = 6;
    const TALL: f32 = 27.0;
    const LANE: f32 = 15.0;
    let here = rows.iter().position(|r| r.here).unwrap_or(0);
    let first = here.saturating_sub(SHOWN / 2).min(rows.len().saturating_sub(SHOWN));
    let lanes = rows.iter().map(|r| r.lane.min(LANES - 1)).max().unwrap_or(0) + 1;
    let place = |n: u64| rows.iter().position(|r| r.number == n);
    // Each branch: from its newest step down to the step it left from.
    let mut spans: Vec<(usize, usize, usize, bool)> = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let from = r.parent.and_then(place).unwrap_or(i);
        match spans.iter_mut().find(|s| s.0 == r.lane) { Some(s) => s.2 = from, None => spans.push((r.lane, i, from, r.lane == 0)) }
    }
    let down = l.icons.down(11, 0);
    p.plate(Node { width: px(330.0), padding: pad(0.0, 14.0), ..column(8.0) }, PLATE, |p| {
        p.node(Node { padding: pad(16.0, 0.0), justify_content: JustifyContent::SpaceBetween, ..row(8.0) }, (), |p| { p.text("History", 24.0, INK); p.press(Act::History, "Close", DIM); });
        p.node(Node { padding: pad(16.0, 0.0), ..default() }, (), |p| p.lines(if branches > 1 { format!("{branches} branches. Click a step to go there.") } else { "Click a step to go there. Do something else from it, and this way stays as a branch.".into() }, 15.0, SOFT, 296.0));
        p.c.spawn((rolling(11, Node { width: px(330.0), flex_grow: 1.0, flex_basis: px(0.0), padding: pad(12.0, 0.0), ..column(0.0) }, down), Tab(0))).with_children(|c| {
            let mut p = Pen { c };
            for (i, r) in rows.iter().enumerate().skip(first).take(SHOWN) {
                p.button(Act::Travel(r.number), Node { width: px(300.0), height: px(TALL), flex_shrink: 0.0, ..default() }, if r.here { YELLOW } else { NONE }, |p| { p.node(Node { width: px(284.0), ..row(8.0) }, (), |p| {
                    p.node(Node { width: px(lanes as f32 * LANE), height: px(TALL), flex_shrink: 0.0, ..default() }, (), |p| {
                        let mut bar = |x: f32, y: f32, w: f32, h: f32, colour: Color, round: f32| { p.c.spawn((Node { position_type: PositionType::Absolute, left: px(x), top: px(y), width: px(w), height: px(h), border_radius: BorderRadius::all(px(round)), ..default() }, BackgroundColor(colour))); };
                        let middle = |lane: usize| (lane.min(LANES - 1) as f32 + 0.5) * LANE;
                        for (lane, new, old, main) in &spans {
                            if i < *new || i > *old { continue }
                            let colour = if *main { INK } else { SOFT };
                            let (from, to) = (if i == *new { TALL * 0.5 } else { 0.0 }, if i == *old { TALL * 0.5 } else { TALL });
                            bar(middle(*lane) - 1.5, from, 3.0, to - from, colour, 0.0);
                            // Where it left the other one.
                            if i == *old && rows[i].lane != *lane { let (a, b) = (middle(rows[i].lane), middle(*lane)); bar(a.min(b), TALL * 0.5 - 1.5, (b - a).abs(), 3.0, colour, 0.0) }
                        }
                        let big = if r.here { 13.0 } else { 9.0 };
                        bar(middle(r.lane) - big * 0.5, (TALL - big) * 0.5, big, big, if r.here { GREEN } else if r.on_path { INK } else { SOFT }, big);
                    });
                    p.text(told(r.number), 16.0, if r.on_path { INK } else { SOFT });
                }); });
            }
        });
    });
}

fn sizes(p: &mut Pen, b: &crate::bench::Bench) {
    p.row(6.0, |p| {
        p.text("Size", 16.0, SOFT);
        p.press(Act::Resize(-1), "Smaller", if b.can_resize(-1) { DIM } else { NONE });
        p.press(Act::Resize(1), "Bigger", if b.can_resize(1) { DIM } else { NONE });
    });
}

fn paints(p: &mut Pen, g: &Game) {
    let b = &g.bench;
    p.node(wrap(5.0), (), |p| for c in PAINTS {
        p.button(Act::Colour(c), Node { width: px(32.0), height: px(32.0), border: UiRect::all(px(3.0)), ..default() }, rgb(c), |_| {}).insert(BorderColor::all(if b.colour == c && (b.brush || b.tool == Tool::Paint) { INK } else { NONE }));
    });
    p.node(wrap(5.0), (), |p| for f in Finish::ALL { p.press(Act::Finish(f), f.name(), lit(b.finish == f)); });
    p.text("Made of", 16.0, SOFT);
    p.node(wrap(5.0), (), |p| for m in Material::ALL { p.press(Act::Material(if b.material == Some(m) { None } else { Some(m) }), m.name(), lit(b.material == Some(m))); });
    if let Some(m) = b.material { p.lines(m.blurb(), 15.0, SOFT, 296.0) }
}

fn tool_panel(p: &mut Pen, l: &mut Look, pad: bool) {
    let g = l.g;
    let b = &g.bench;
    p.text(b.tool.name(), 24.0, INK);
    match b.tool {
        Tool::Build => {
            let d = def(b.part);
            let icon = l.icons.part(l.images, b.part);
            p.row(12.0, |p| {
                p.node(Node { width: px(84.0), height: px(84.0), flex_shrink: 0.0, ..default() }, ImageNode::new(icon), |_| {});
                p.node(column(3.0), (), |p| { p.lines(d.name, 20.0, INK, 200.0); p.lines(d.blurb, 15.0, SOFT, 200.0); });
            });
            p.row(6.0, |p| {
                p.press(Act::Turn(1, 1), "Turn", DIM);
                p.press(Act::Turn(2, 1), "Tip", DIM);
                p.press(Act::Turn(0, 1), "Roll", DIM);
            });
            if b.can_resize(1) || b.can_resize(-1) { sizes(p, b) }
            p.press(Act::Brush, if b.brush { "New parts: my colour" } else { "New parts: own colour" }, lit(b.brush));
            if b.brush { paints(p, g) }
        }
        Tool::Paint => { p.lines(g.controls.fill(b.tool.help(), l.hand), 15.0, SOFT, 296.0); paints(p, g) }
        Tool::Sticker => {
            p.lines(g.controls.fill(b.tool.help(), l.hand), 15.0, SOFT, 296.0);
            p.node(wrap(4.0), (), |p| for i in 0..art::STICKERS as u8 {
                let icon = l.icons.sticker(l.images, i);
                p.button(Act::Picture(i), Node { width: px(33.0), height: px(33.0), ..default() }, if b.picture == i { YELLOW } else { DIM }, |p| { p.node(Node { width: px(28.0), height: px(28.0), ..default() }, ImageNode::new(icon), |_| {}); });
            });
        }
        Tool::Wire => channels(p, g, pad),
        Tool::Select if !b.selected.is_empty() => {
            if let [id] = b.selected[..] && let Some(part) = b.build.get(id) {
                p.lines(part.def().name, 20.0, INK, 296.0);
                p.lines(part.def().blurb, 15.0, SOFT, 296.0);
                if let Some((name, ..)) = part.def().device.and_then(|d| d.tuning()) {
                    let shown = if name == "Power" { format!("{:.0}%", part.tune * 100.0) } else { format!("{:.1}", part.tune) };
                    p.row(8.0, |p| {
                        p.press(Act::Nudge(Slide::Tune(id), -2), "-", DIM);
                        p.text(format!("{name}: {shown}"), 17.0, INK);
                        p.press(Act::Nudge(Slide::Tune(id), 2), "+", DIM);
                    });
                }
                for (i, w) in b.wires_to(id) {
                    let (name, colour) = match w.from {
                        Source::Channel(c) => (b.build.channels[c as usize].name.clone(), rgb(CHANNEL[c as usize % 8])),
                        Source::Part(s) => (b.build.get(s).map_or("?".into(), |p| p.def().name.to_string()), SOFT),
                    };
                    p.node(Node { ..column(4.0) }, (), |p| {
                        p.row(8.0, |p| {
                            p.node(Node { border_radius: BorderRadius::MAX, width: px(14.0), height: px(14.0), ..default() }, BackgroundColor(colour), |_| {});
                            p.text(format!("{name}  {:.0}%", w.gain * 100.0), 17.0, INK);
                        });
                        p.row(5.0, |p| {
                            p.press(Act::Reverse(i), "Reverse", DIM);
                            p.press(Act::Nudge(Slide::Gain(i), -2), "-", DIM);
                            p.press(Act::Nudge(Slide::Gain(i), 2), "+", DIM);
                            p.press(Act::Unwire(i), "Cut", DIM);
                        });
                    });
                }
            } else {
                p.text(format!("{} parts", b.selected.len()), 19.0, INK);
            }
            p.node(wrap(5.0), (), |p| for (act, word) in [(Act::Lift, "Pick up"), (Act::Duplicate, "Copy"), (Act::SelectJoined, "All joined"), (Act::Delete, "Remove"), (Act::Flipped(0), "Flip ends"), (Act::Flipped(2), "Flip sides"), (Act::Type(Field::PieceName), "Keep as piece")] { p.press(act, word, DIM); });
            if b.can_resize(1) || b.can_resize(-1) { sizes(p, b) }
            p.node(wrap(4.0), (), |p| {
                p.text("Move", 16.0, SOFT);
                for (word, by) in [("Back", IVec3::NEG_X), ("Forward", IVec3::X), ("Left", IVec3::NEG_Z), ("Right", IVec3::Z), ("Up", IVec3::Y), ("Down", IVec3::NEG_Y)] { p.press(Act::Shove(by), word, DIM); }
            });
            paints(p, g);
        }
        t => {
            p.lines(g.controls.fill(t.help(), l.hand), 16.0, SOFT, 296.0);
            if t == Tool::Select { p.node(wrap(5.0), (), |p| { p.press(Act::SelectAll, "Select all", DIM); p.press(Act::Centre, "Centre", DIM); p.press(Act::Ask("Take everything off the mat?", Box::new(Act::Clear)), "Clear mat", DIM); }); }
        }
    }
    let (draw, have) = b.build.power();
    if !b.build.parts.is_empty() && b.tool != Tool::Wire {
        p.node(Node { width: Val::Percent(100.0), height: px(1.0), ..default() }, BackgroundColor(DIM), |_| {});
        p.text(format!("{} parts    weight {:.1}", b.build.parts.len(), b.build.mass()), 15.0, SOFT);
        if have > 0.0 && draw > 0.0 {
            let strength = (b.build.strength() * 100.0).round();
            p.text(format!("strength {strength:.0}%  (needs {draw:.1}, has {have:.1})"), 15.0, if draw > have { RED } else { SOFT });
        }
    }
}

/// The in-game controller: eight channels, what each drives, and which buttons it listens to.
fn channels(p: &mut Pen, g: &Game, sticks: bool) {
    let b = &g.bench;
    p.lines("Pick a channel and click motors to wire them. Then give it buttons: press Forward or Back, and push what you want to use.", 15.0, SOFT, 296.0);
    for (i, c) in b.build.channels.iter().enumerate() {
        let n = i as u8;
        let used = b.drives(n);
        if used.is_empty() && b.channel != n && i > 1 && c.plus.is_empty() {
            // Idle channels stay small.
            p.button(Act::Channel(n), Node { justify_content: JustifyContent::FlexStart, column_gap: px(8.0), padding: pad(8.0, 3.0), ..default() }, NONE, |p| {
                p.node(Node { border_radius: BorderRadius::MAX, width: px(14.0), height: px(14.0), ..default() }, BackgroundColor(rgb(CHANNEL[i])), |_| {});
                p.text(c.name.as_str(), 15.0, SOFT);
            });
            continue;
        }
        p.node(Node { border_radius: BorderRadius::all(px(8.0)), ..padded(column(5.0), 8.0, 7.0) }, BackgroundColor(if b.channel == n { Color::srgb(1.0, 0.93, 0.66) } else { DIM }), |p| {
            p.button(Act::Channel(n), Node { justify_content: JustifyContent::FlexStart, column_gap: px(8.0), ..default() }, NONE, |p| {
                let marks = g.settings.wire_marks;
                p.node(Node { border_radius: BorderRadius::MAX, width: px(22.0), height: px(22.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }, BackgroundColor(rgb(CHANNEL[i])), |p| if marks { p.text((i + 1).to_string(), 14.0, Color::WHITE); });
                p.text(c.name.as_str(), 18.0, INK);
                p.lines(if used.is_empty() { "nothing wired".to_string() } else { used.clone() }, 14.0, SOFT, 170.0);
            });
            p.row(5.0, |p| {
                for (plus, word, list) in [(true, "Forward", &c.plus), (false, "Back", &c.minus)] {
                    let on = g.listen == Some((n, plus));
                    let say = if on { "press it now...".to_string() } else if list.is_empty() { format!("{word}?") } else { list.iter().map(|c| crate::hud::cap_name(*c, g.settings.key(*c), sticks)).collect::<Vec<_>>().join(" or ") };
                    p.press(Act::Listen(n, plus), &say, if on { YELLOW } else { Color::WHITE });
                }
            });
            if b.channel == n {
                p.row(5.0, |p| {
                    p.press(Act::ChannelMode(n), match c.mode { ChannelMode::Hold => "While held", ChannelMode::Toggle => "On / off", ChannelMode::Stay => "Stays put" }, Color::WHITE);
                    p.press(Act::ChannelSwap(n), "Swap", Color::WHITE);
                    p.press(Act::Type(Field::ChannelName(n)), "Name", Color::WHITE);
                });
            }
        });
    }
}

// ---------------------------------------------------------------------------- the other screens

fn sheet(p: &mut Pen, l: &mut Look, s: Screen) {
    let g = l.g;
    match s {
        Screen::Slots => {
            title(p, "Story");
            for i in 0..save::SLOTS {
                p.row(10.0, |p| {
                    let (a, b) = g.stories[i].as_ref().map_or(("Start a new story".to_string(), "Parts come as you go".to_string()), |s| (format!("Story {}", i + 1), format!("{} levels, {} stars, {:.0} minutes", s.cleared(), s.stars(), s.seconds / 60.0)));
                    p.button(Act::Slot(i), Node { flex_direction: FlexDirection::Column, width: px(460.0), height: px(78.0), ..default() }, YELLOW, |p| { p.text(a, 24.0, INK); p.text(b, 16.0, INK); });
                    if g.stories[i].is_some() { p.press(Act::Ask("Erase this story for good?", Box::new(Act::EraseSlot(i))), "Erase", DIM); }
                });
            }
        }
        Screen::Story | Screen::Levels => {
            title(p, if s == Screen::Story { "Where to?" } else { "Levels" });
            let online = g.mode == Mode::Online;
            let picked = if online { g.online.as_ref().map_or(0, |o| o.room.rules.level as usize) } else { g.level };
            let sport = if online { g.online.as_ref().map_or(Sport::Cross, |o| o.room.rules.kind.sport()) } else { Sport::Cross };
            let battle = sport != Sport::Cross;
            p.node(Node { column_gap: px(24.0), ..default() }, (), |p| {
                let down = l.icons.down.get(&(1, 0)).copied().unwrap_or(0.0);
                p.c.spawn((rolling(1, Node { width: px(560.0), height: px(560.0), ..column(8.0) }, down), Tab(0))).with_children(|c| {
                    let mut p = Pen { c };
                    let games: &[(Sport, &str)] = if g.mode == Mode::Creative { &GAMES } else { &[] };
                    for (s, _) in GAMES.iter().filter(|x| x.0 == sport).chain(games) {
                        p.text(crate::net::Match::of(*s).name(), 17.0, SOFT);
                        places(&mut p, *s, picked, 262.0);
                    }
                    if battle { return }
                    if online {
                        p.text("Puzzles: with rules of their own", 17.0, SOFT);
                        for pair in (0..levels::puzzles::all().len()).collect::<Vec<_>>().chunks(2) {
                            p.node(Node { flex_shrink: 0.0, ..row(6.0) }, (), |p| for i in pair { puzzle(p, *i, picked, 0, 262.0) });
                        }
                    }
                    p.text("Big journeys: long, with checkpoints", 17.0, SOFT);
                    for (i, pair) in levels::all()[levels::STORY..].chunks(2).enumerate() {
                        p.node(Node { flex_shrink: 0.0, ..row(6.0) }, (), |p| for (k, a) in pair.iter().enumerate() {
                            let n = levels::STORY + i * 2 + k + 1;
                            let open = g.mode != Mode::Story || g.slot().is_some_and(|s| s.open(n));
                            let stars = g.slot().map_or(0, |s| s.record(n).stars) as usize;
                            p.button(Act::Level(n), Node { flex_direction: FlexDirection::Column, width: px(262.0), height: px(54.0), ..default() }, if picked == n { YELLOW } else if open { DIM } else { NONE }, |p| {
                                p.text(a.name.clone(), 17.0, if open { INK } else { SOFT });
                                p.text(if !open { format!("after level {}", levels::after(n)) } else { format!("{}{:.0} studs", if stars > 0 { "★".repeat(stars) + "  " } else { String::new() }, a.length()) }, 13.0, if stars > 0 { GOLD } else { SOFT });
                            });
                        });
                    }
                    p.text("The story", 17.0, SOFT);
                    for (i, place) in levels::all()[..levels::STORY].chunks(5).enumerate() {
                        p.node(Node { flex_shrink: 0.0, ..row(6.0) }, (), |p| {
                            p.text(place[0].place.name(), 17.0, INK).insert(Node { width: px(170.0), ..default() });
                            for k in 0..place.len() {
                                let n = i * 5 + k + 1;
                                let open = g.mode != Mode::Story || g.slot().is_some_and(|s| s.open(n));
                                let stars = g.slot().map_or(0, |s| s.record(n).stars);
                                p.button(Act::Level(n), Node { flex_direction: FlexDirection::Column, width: px(66.0), height: px(52.0), ..default() }, if picked == n { YELLOW } else if open { DIM } else { NONE }, |p| {
                                    p.text(n.to_string(), 20.0, if open { INK } else { SOFT });
                                    if stars > 0 { p.text("★".repeat(stars as usize), 15.0, GOLD); }
                                });
                            }
                        });
                    }
                });
                let level = if online { levels::number(if picked == crate::net::HOMEMADE as usize { 0 } else { picked }) } else { g.here() };
                p.node(Node { width: px(330.0), ..column(12.0) }, (), |p| {
                    if online {
                        p.lines(g.online.as_ref().map_or(String::new(), |o| lobby::level_name(&o.room.rules, o.room.homemade.as_deref())), 27.0, INK, 330.0);
                        if (1..=levels::all().len()).contains(&picked) || is_puzzle(picked) || battle && picked > 0 { p.lines(level.blurb.clone(), 17.0, INK, 330.0) }
                        if !level.limit.say.is_empty() { p.lines(level.limit.say, 17.0, RED, 330.0) }
                        if !battle || picked > 0 { big(p, Act::Back, "Play this one", GREEN); }
                        if battle { p.press(Act::Surprise, "A surprise, every round another", DIM); return }
                        return lobby::homemade(p, l);
                    }
                    p.lines(if g.level == OWN || level.ring > 0.0 { level.name.to_string() } else { format!("{}. {}", g.level, level.name) }, 27.0, INK, 330.0);
                    p.text(level.place.name(), 17.0, SOFT);
                    p.lines(level.blurb.clone(), 19.0, INK, 330.0);
                    if level.ring > 0.0 {
                        p.lines(level.tip.clone(), 18.0, SOFT, 330.0);
                        return big(p, Act::Begin, "To the workbench", GREEN);
                    }
                    p.text(format!("★ reach the flag\n★ {} parts or fewer\n★ under {:.0} seconds", level.par_parts, level.par_time), 18.0, SOFT);
                    if let Some(r) = g.slot().map(|s| s.record(g.level)).filter(|r| r.stars > 0) { p.text(format!("Your best: {:.1} s, {} parts", r.time, r.parts), 18.0, GREEN); }
                    big(p, Act::Begin, "To the workbench", GREEN);
                    p.press(Act::Watch, "Watch one way to do it", DIM);
                });
            });
        }
        Screen::Games => games(p, l),
        Screen::Puzzles => puzzles(p, l),
        Screen::Standings => standings(p, l),
        Screen::Pieces => {
            title(p, "Ready pieces");
            p.lines("Pick one, then click where it should go. Its wires come with it.", 18.0, SOFT, 760.0);
            let b = &g.bench;
            p.node(Node { width: px(790.0), ..wrap(8.0) }, (), |p| for (i, q) in pieces::ALL.iter().enumerate() {
                let build = (q.make)();
                let (mine, allowed) = (build.parts.iter().all(|p| b.owns(p.def())), build.parts.iter().all(|p| b.limit.allows(p.def())));
                let icon = l.icons.print(l.images, &build);
                p.button(Act::Piece(i), Node { width: px(258.0), height: px(80.0), column_gap: px(8.0), padding: pad(5.0, 4.0), justify_content: JustifyContent::FlexStart, ..default() }, if mine { DIM } else { NONE }, |p| {
                    p.node(Node { width: px(70.0), height: px(70.0), flex_shrink: 0.0, ..default() }, ImageNode::new(icon).with_color(if mine { Color::WHITE } else { Color::srgba(0.6, 0.6, 0.65, 0.35) }), |_| {});
                    p.node(column(2.0), (), |p| {
                        p.text(q.name, 18.0, if mine { INK } else { SOFT });
                        let locked = format!("From level {}", pieces::unlock(&build));
                        p.lines(if mine { q.say } else if allowed { locked.as_str() } else { "Not in this puzzle" }, 15.0, SOFT, 166.0);
                    });
                });
            });
            p.text("Your own", 18.0, INK);
            if g.pieces.is_empty() { p.lines("Select some parts on the bench and press \"Keep as piece\". They wait here for the next machine.", 16.0, SOFT, 760.0); }
            let down = l.icons.down.get(&(9, 0)).copied().unwrap_or(0.0);
            p.c.spawn((rolling(9, Node { width: px(790.0), max_height: px(150.0), ..wrap(8.0) }, down), Tab(0))).with_children(|c| {
                let mut p = Pen { c };
                for (i, b) in g.pieces.iter().enumerate() {
                    p.node(Node { flex_shrink: 0.0, ..row(3.0) }, (), |p| {
                        p.press(Act::OwnPiece(i), &format!("{} ({})", b.name, b.parts.len()), YELLOW);
                        p.press(Act::SharePiece(i), "Copy code", DIM);
                        p.press(Act::Ask("Throw this piece away?", Box::new(Act::ErasePiece(i))), "X", NONE);
                    });
                }
            });
        }
        Screen::Garage => {
            title(p, "Blueprints");
            let bench = g.screens.contains(&Screen::Bench);
            p.row(8.0, |p| {
                if bench { p.press(Act::Type(Field::SaveAs), "Save this machine as...", YELLOW); p.press(Act::ShareThis, "Copy its code", DIM); }
                p.press(Act::Import, "Paste a code", DIM);
            });
            if let Some(o) = g.online.as_ref().filter(|o| !o.gifts.is_empty()) {
                p.text("Shared in this room", 17.0, SOFT);
                p.node(Node { max_width: px(800.0), ..wrap(6.0) }, (), |p| for (i, (who, b)) in o.gifts.iter().enumerate() { p.press(Act::KeepGift(i), &format!("Keep \"{}\" by {who}", b.name), YELLOW); });
            }
            if g.garage.is_empty() { p.lines("Nothing saved yet. Every machine you save is a blueprint: open it again, build it onto another one, or send its code to a friend.", 18.0, SOFT, 780.0); }
            let down = l.icons.down(2, 0);
            p.c.spawn((rolling(2, Node { width: px(800.0), max_height: px(if g.garage.len() > 2 { 350.0 } else { 180.0 }), align_content: AlignContent::FlexStart, ..wrap(8.0) }, down), Tab(0))).with_children(|c| {
                let mut p = Pen { c };
                for (i, b) in g.garage.iter().enumerate() {
                    let icon = l.icons.print(l.images, b);
                    p.node(Node { flex_shrink: 0.0, width: px(390.0), border_radius: BorderRadius::all(px(8.0)), padding: UiRect::all(px(8.0)), ..row(10.0) }, BackgroundColor(DIM), |p| {
                        p.node(Node { width: px(150.0), height: px(150.0), flex_shrink: 0.0, ..default() }, ImageNode::new(icon), |_| {});
                        p.node(column(5.0), (), |p| {
                            p.lines(&b.name, 18.0, INK, 205.0);
                            p.text(format!("{} parts", b.parts.len()), 14.0, SOFT);
                            p.node(wrap(4.0), (), |p| {
                                if bench { p.press(Act::Load(i), "Open", YELLOW); p.press(Act::Attach(i), "Build on", PLATE); }
                                p.press(Act::Share(i), "Copy code", PLATE);
                                if g.online.is_some() { p.press(Act::Send(i), "To the room", PLATE); }
                                p.press(Act::Ask("Throw this machine away?", Box::new(Act::Erase(i))), "Delete", PLATE);
                            });
                        });
                    });
                }
            });
            if !bench { return }
            p.text("Ready-made racers", 17.0, SOFT);
            p.node(Node { max_width: px(640.0), ..wrap(6.0) }, (), |p| for (i, r) in oz_brick::racers::ALL.iter().enumerate() { p.press(Act::Racer(i), r.name, DIM); });
            p.text("Ready-made robots, to fight with or to take apart", 17.0, SOFT);
            p.node(Node { max_width: px(640.0), ..wrap(6.0) }, (), |p| for (i, f) in oz_brick::fighters::ALL.iter().enumerate() { p.press(Act::Fighter(i), f.name, DIM); });
        }
        Screen::Pause => {
            title(p, "Paused");
            let driving = g.play.is_some();
            let making = g.screens.contains(&Screen::Maker);
            big(p, Act::Back, "Carry on", YELLOW);
            if g.mode == Mode::Online {
                if driving && g.testing() { big(p, Act::Afresh, "Restart", DIM); big(p, Act::ToBench, "Back to the workbench", DIM) }
                big(p, Act::Go(Screen::Garage), "Blueprints", DIM);
                big(p, Act::Go(Screen::Settings), "Settings", DIM);
                return big(p, Act::Ask("Leave the room?", Box::new(Act::Leave)), "Leave the room", DIM);
            }
            if driving { big(p, Act::Afresh, "From the start", DIM); big(p, Act::ToBench, "Back to the workbench", DIM); } else if !making { big(p, Act::Starter, "Give me a rolling frame", DIM); }
            if making { big(p, Act::Go(Screen::Makers), "My levels", DIM); } else if g.play.as_ref().is_some_and(|p| p.course.sport != Sport::Cross) { big(p, Act::Go(Screen::Games), "Other games", DIM); } else { big(p, Act::Go(if g.mode == Mode::Story { Screen::Story } else if is_puzzle(g.level) { Screen::Puzzles } else { Screen::Levels }), if is_puzzle(g.level) { "Other puzzles" } else { "Choose a level" }, DIM); }
            big(p, Act::Go(Screen::Handbook), "How to build", DIM);
            big(p, Act::Go(Screen::Settings), "Settings", DIM);
            big(p, Act::Go(Screen::Title), "Main menu", DIM);
            if oz_shell::launched() { big(p, Act::Ask("Leave the game?", Box::new(Act::Quit)), way_out(), DIM); }
        }
        Screen::Results => {
            let Some(r) = &g.result else { return };
            let n = ((r.shown * 2.5) as u8).min(r.stars) as usize;
            p.node(Node { align_items: AlignItems::Center, ..column(12.0) }, (), |p| {
                p.text(format!("{}{}", "★".repeat(n), "☆".repeat(3 - n)), 60.0, GOLD);
                p.text(if r.watched { "That is one way to do it" } else { "You made it!" }, 32.0, INK);
                p.text(format!("{:.1} seconds, {} parts", r.time, r.parts), 21.0, SOFT);
                if let Some(b) = r.before.filter(|_| !r.watched) {
                    let d = r.time - b;
                    p.text(if d < -0.04 { format!("New best, by {:.1} seconds!", -d) } else if d > 0.04 { format!("{d:.1} seconds behind your best") } else { "Exactly your best time".into() }, 19.0, if d < -0.04 { GREEN } else { SOFT });
                }
                // What stands between this run and three stars.
                if !r.watched && r.stars < 3 {
                    let l = g.here();
                    if r.parts > l.par_parts { p.text(format!("{} part{} fewer for another star", r.parts - l.par_parts, if r.parts - l.par_parts == 1 { "" } else { "s" }), 17.0, SOFT); }
                    if r.time > l.par_time { p.text(format!("{:.1} seconds quicker for another star", r.time - l.par_time + 0.05), 17.0, SOFT); }
                }
                if r.coins.1 > 0 { p.text(format!("{} of {} gold studs{}", r.coins.0, r.coins.1, if r.coins.0 == r.coins.1 { ", all of them!" } else { "" }), 19.0, if r.coins.0 == r.coins.1 { GOLD } else { SOFT }); }
                let own = g.level == OWN;
                if !r.watched || g.trying { big(p, Act::Next, if g.trying { "Back to the editor" } else if own { "Back to my levels" } else if is_puzzle(g.level) { "Next puzzle" } else { "Next level" }, GREEN); } else { big(p, Act::TakeWinner, "Take it to my workbench", YELLOW); }
                big(p, Act::Afresh, "Again", DIM);
                if !g.trying { big(p, Act::ToBench, "Back to the workbench", DIM); }
            });
        }
        Screen::NewParts => {
            title(p, "New parts!");
            p.node(Node { max_width: px(760.0), ..wrap(8.0) }, (), |p| for k in g.fresh.iter().take(12) {
                let icon = l.icons.part(l.images, *k);
                p.node(Node { width: px(240.0), ..row(8.0) }, (), |p| {
                    p.node(Node { width: px(72.0), height: px(72.0), flex_shrink: 0.0, ..default() }, ImageNode::new(icon), |_| {});
                    p.node(column(2.0), (), |p| { p.lines(def(*k).name, 17.0, INK, 155.0); p.lines(def(*k).blurb, 15.0, SOFT, 155.0); });
                });
            });
        }
        Screen::Confirm => {
            p.text(g.ask.as_ref().map_or("Sure?", |a| a.0), 27.0, INK);
            p.row(12.0, |p| { p.press(Act::Yes, "Yes", YELLOW); p.press(Act::Back, "No", DIM); });
        }
        Screen::Typing => {
            let what = match g.field { Field::PieceName => "Name of this piece", Field::BuildName => "Name of this machine", Field::SaveAs => "Save as", Field::PlayerName => "Your name", Field::ChannelName(_) => "Name of this channel", Field::JoinCode => "Room code", Field::FindPart => "Find a part", Field::LevelName => "Name of this level", Field::Chat => "Say to everyone" };
            title(p, what);
            p.node(Node { border_radius: BorderRadius::all(px(8.0)), width: px(640.0), height: px(54.0), align_items: AlignItems::Center, overflow: Overflow::clip(), justify_content: if g.text.chars().count() > 34 { JustifyContent::FlexEnd } else { JustifyContent::FlexStart }, padding: pad(16.0, 0.0), ..default() }, BackgroundColor(Color::WHITE), |p| { let long = g.text.chars().count(); let end: String = g.text.chars().skip(long.saturating_sub(60)).collect(); p.text(format!("{end}_"), 26.0, INK); });
            for line in ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm'! "] {
                p.row(5.0, |p| for c in line.chars() {
                    let shown = if c == ' ' { "Space".to_string() } else if g.capitals { c.to_ascii_uppercase().to_string() } else { c.to_string() };
                    p.button(Act::Letter(c), Node { width: px(if c == ' ' { 90.0 } else { 58.0 }), height: px(50.0), ..default() }, DIM, |p| { p.text(shown, 21.0, INK); });
                });
            }
            p.row(8.0, |p| { p.press(Act::Shift, "Capitals", lit(g.capitals)); p.press(Act::Rub, "Rub out", DIM); p.press(Act::Enter, "Done", GREEN); });
        }
        Screen::Settings => {
            title(p, "Settings");
            p.row(5.0, |p| for (i, t) in save::TABS.into_iter().enumerate() { p.press(Act::Tab(i), t, lit(g.tab == i)); });
            let down = l.icons.down.get(&(3, g.tab as u8)).copied().unwrap_or(0.0);
            p.c.spawn((rolling(3, Node { width: px(860.0), height: px(500.0), ..column(6.0) }, down), Tab(g.tab as u8))).with_children(|c| {
                let mut p = Pen { c };
                if g.tab == save::KEYS_TAB { key_lists(&mut p, g, l.family) }
                if g.tab == save::PLAYER_TAB { p.press(Act::Type(Field::PlayerName), &format!("Name: {}", g.settings.name), DIM); }
                let mut copy = g.settings.clone();
                for (i, r) in save::rows().iter().enumerate().filter(|(_, r)| r.tab == g.tab) {
                    p.node(Node { justify_content: JustifyContent::SpaceBetween, padding: UiRect::right(px(14.0)), flex_shrink: 0.0, ..row(10.0) }, (), |p| {
                        p.node(column(1.0), (), |p| { p.text(r.name, 19.0, INK); if !r.blurb.is_empty() { p.lines(r.blurb, 14.0, SOFT, 520.0) } });
                        match &r.kind {
                            Kind::Toggle(at) => { let on = *at(&mut copy); p.press(Act::Flip(i), if on { "On" } else { "Off" }, lit(on)); }
                            Kind::Pick(at, names) => p.row(5.0, |p| { p.press(Act::Cycle(i, -1), "←", DIM); p.text(names[*at(&mut copy) as usize], 18.0, INK); p.press(Act::Cycle(i, 1), "→", DIM); }),
                            Kind::Slide(at, .., unit) => { let v = *at(&mut copy); p.row(5.0, |p| { p.press(Act::Nudge(Slide::Row(i), -1), "-", DIM); p.text(if *unit == "%" { format!("{:.0}%", v * 100.0) } else { format!("{v:.0}{unit}") }, 18.0, INK).insert(Node { min_width: px(58.0), ..default() }); p.press(Act::Nudge(Slide::Row(i), 1), "+", DIM); }) }
                        }
                    });
                }
            });
            p.press(Act::Ask("Put every setting back?", Box::new(Act::Defaults)), "Put everything back", DIM);
        }
        Screen::Handbook => {
            title(p, "How to build");
            let pages = tutor::pages();
            p.node(Node { column_gap: px(24.0), ..default() }, (), |p| {
                p.node(column(3.0), (), |p| for (i, q) in pages.iter().enumerate() { p.press(Act::Page(i), q.title, if g.page == i { YELLOW } else { NONE }); });
                let Some(q) = pages.get(g.page) else { return };
                p.node(Node { width: px(560.0), ..column(16.0) }, (), |p| {
                    p.text(q.title, 27.0, INK);
                    p.lines(g.controls.fill(q.text, l.hand), 19.0, INK, 560.0);
                    if q.example.is_some() { p.press(Act::Example(g.page), "Show me one", GREEN); }
                });
            });
        }
        Screen::Online => lobby::entry(p, l),
        Screen::Room => lobby::room(p, l),
        Screen::Makers => { title(p, "Your levels"); maker_view::shelf(p, l) }
        _ => title(p, "Not here yet"),
    }
}

/// Everything that can be bound: the machine's own controller first, then place by place.
fn key_lists(p: &mut Pen, g: &Game, family: PadFamily) {
    p.node(wrap(5.0), (), |p| for (i, name) in std::iter::once("Your machine").chain(Place::ALL.iter().map(|w| w.name())).enumerate() { p.press(Act::KeyPage(i), name, lit(g.key_page == i)); });
    let Some(place) = g.key_page.checked_sub(1).and_then(|i| Place::ALL.get(i)) else {
        p.lines("Keys and mouse buttons that stand in for the controller while driving. What each does is up to your machine.", 15.0, SOFT, 800.0);
        p.node(wrap(8.0), (), |p| for c in oz_brick::control::Ctl::ALL {
            p.node(Node { width: px(410.0), padding: UiRect::right(px(28.0)), justify_content: JustifyContent::SpaceBetween, ..row(8.0) }, (), |p| {
                p.text(c.name(), 18.0, INK);
                p.press(Act::BindKey(c), &if g.bind == Some(c) { "press a key...".into() } else { pretty(g.settings.key(c)) }, if g.bind == Some(c) { YELLOW } else { DIM });
            });
        });
        return;
    };
    p.lines("Click a slot, then press a key or a mouse button, with Ctrl, Shift or Alt if you like. The last slot is for the controller. Esc and Start always go back, so you cannot lock yourself out.", 15.0, SOFT, 800.0);
    let slot = |p: &mut Pen, j: Job, k: usize, wide: f32| {
        let waits = g.hear == Some((j, k));
        let now = controls::bound(&g.settings, j, k);
        let say = if waits { if k == PAD_SLOT { "push it..." } else { "press it..." }.to_string() } else if now.is_empty() { "-".into() } else if k == PAD_SLOT { g.controls.cap(j, Some(family)) } else { pretty(now) };
        p.button(Act::BindJob(j, k), Node { width: px(wide), height: px(34.0), flex_shrink: 0.0, ..default() }, if waits { YELLOW } else { DIM }, |p| { p.text(say, 16.0, INK); });
    };
    for j in Job::all().filter(|j| j.place() == *place) {
        p.node(Node { flex_shrink: 0.0, ..row(6.0) }, (), |p| {
            p.node(Node { width: px(268.0), flex_shrink: 0.0, ..default() }, (), |p| p.lines(j.name(), 17.0, INK, 262.0));
            slot(p, j, 0, 152.0);
            slot(p, j, 1, 152.0);
            slot(p, j, PAD_SLOT, 104.0);
            p.press(Act::ClearJob(j), "None", NONE);
            p.press(Act::ResetJob(j), "Reset", NONE);
        });
    }
}

/// Which list a rolling panel shows, so each remembers its own place.
#[derive(Component)]
pub struct Tab(pub u8);

/// The wheel moves the list under the pointer.
/// The right stick moves the longest one there is.
pub fn roll(game: Res<Game>, time: Res<Time>, pads: Query<&Gamepad>, mut lists: Query<(&Roll, &Tab, &Interaction, &mut ScrollPosition, &ComputedNode)>, wheel: Res<AccumulatedMouseScroll>, mut icons: ResMut<Icons>) {
    let notches = wheel.delta.y / if wheel.unit == bevy::input::mouse::MouseScrollUnit::Pixel { 60.0 } else { 1.0 };
    let stick = if game.building() || game.making() { 0.0 } else { pads.iter().map(|g| g.right_stick().y).filter(|y| y.abs() > 0.2).sum::<f32>() * 12.0 * time.delta_secs() };
    if notches == 0.0 && stick == 0.0 { return }
    for (r, tab, i, mut at, size) in &mut lists {
        if *i == Interaction::None && stick == 0.0 { continue }
        let notches = notches + stick;
        let most = ((size.content_size().y - size.size().y) * size.inverse_scale_factor()).max(0.0);
        at.y = (at.y - notches * 70.0).clamp(0.0, most);
        icons.down.insert((r.0, tab.0), at.y);
    }
}

/// What a screen is called, and the way out of it.
fn title(p: &mut Pen, t: &str) {
    p.node(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: px(40.0), ..default() }, (), |p| { p.text(t, 32.0, INK); p.press(Act::Back, "Back", DIM); });
}

/// What leaving is called: with a shelf behind the game, it leads there.
fn way_out() -> &'static str {
    if oz_shell::launched() { "Back to all games" } else { "Quit" }
}

fn big(p: &mut Pen, act: Act, word: &str, colour: Color) {
    p.button(act, Node { width: px(360.0), height: px(54.0), ..default() }, colour, |p| { p.text(word, 22.0, if colour == GREEN { Color::WHITE } else { INK }); });
}

/// The games there are, and what to call them on the shortest of buttons.
const GAMES: [(Sport, &str); 6] = [(Sport::Laps, "Racetracks"), (Sport::Battle, "Battle"), (Sport::Gold, "Gold rush"), (Sport::Hill, "King of the hill"), (Sport::Sumo, "Sumo"), (Sport::Football, "Football")];

/// Where a game can be played, two in a row.
fn places(p: &mut Pen, sport: Sport, picked: usize, wide: f32) {
    for pair in levels::places(sport).chunks(2) {
        p.node(Node { flex_shrink: 0.0, ..row(6.0) }, (), |p| for n in pair {
            let l = levels::number(*n);
            p.button(Act::Level(*n), Node { flex_direction: FlexDirection::Column, width: px(wide), height: px(50.0), ..default() }, if picked == *n { YELLOW } else { DIM }, |p| {
                p.text(l.name.clone(), 17.0, INK);
                p.text(l.place.name(), 15.0, SOFT);
            });
        });
    }
}

/// A value with an arrow on either side.
fn choice(p: &mut Pen, name: &str, value: String, less: Act, more: Act) {
    p.node(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, height: px(40.0), width: px(370.0), ..default() }, (), |p| {
        p.text(name, 18.0, INK);
        p.row(6.0, |p| {
            p.press(less, "←", DIM);
            p.node(Node { width: px(150.0), justify_content: JustifyContent::Center, ..default() }, (), |p| { p.text(value, 18.0, INK); });
            p.press(more, "→", DIM);
        });
    });
}

/// One puzzle to pick, with the stars it has.
fn puzzle(p: &mut Pen, i: usize, picked: usize, stars: u8, wide: f32) {
    let (l, n) = (&levels::puzzles::all()[i], levels::puzzles::FIRST + i);
    p.button(Act::Level(n), Node { flex_direction: FlexDirection::Column, width: px(wide), height: px(74.0), ..default() }, if picked == n { YELLOW } else { DIM }, |p| {
        p.text(format!("{}.  {}", i + 1, l.name), 18.0, INK);
        p.text(if l.limit.say.is_empty() { l.place.name() } else { l.limit.say }, 15.0, SOFT);
        if stars > 0 { p.text("★".repeat(stars as usize), 15.0, GOLD); }
    });
}

fn puzzles(p: &mut Pen, l: &mut Look) {
    let g = l.g;
    let got = |i: usize| g.puzzles.get(levels::puzzles::all()[i].name.as_ref()).cloned().unwrap_or_default();
    title(p, "Puzzles");
    let n = levels::puzzles::all().len();
    p.text(format!("Every part is yours, but an ordinary car will not do. {} of {n} solved.", (0..n).filter(|i| got(*i).stars > 0).count()), 18.0, SOFT);
    p.node(Node { column_gap: px(26.0), ..default() }, (), |p| {
        p.node(column(8.0), (), |p| for line in (0..n).collect::<Vec<_>>().chunks(2) {
            p.row(8.0, |p| for i in line { puzzle(p, *i, g.level, got(*i).stars, 270.0) });
        });
        let level = g.here();
        let mine = got(g.level.saturating_sub(levels::puzzles::FIRST).min(n - 1));
        p.node(Node { width: px(370.0), ..column(12.0) }, (), |p| {
            p.lines(level.name.clone(), 30.0, INK, 370.0);
            p.lines(level.blurb.clone(), 20.0, INK, 370.0);
            if !level.limit.say.is_empty() { p.plate(padded(column(2.0), 14.0, 8.0), YELLOW, |p| { p.text("The rule", 14.0, INK); p.lines(level.limit.say, 19.0, INK, 330.0); }); }
            if g.settings.tips { p.lines(format!("Hint: {}", level.tip), 17.0, SOFT, 370.0) }
            p.text(format!("★ solve it\n★ {} parts or fewer\n★ under {:.0} seconds", level.par_parts, level.par_time), 18.0, SOFT);
            if mine.stars > 0 { p.text(format!("Your best: {:.1} s, {} parts", mine.time, mine.parts), 18.0, GREEN); }
            big(p, Act::Begin, "To the workbench", GREEN);
            p.press(Act::Watch, "I give up: show me an answer", DIM);
        });
    });
}

fn games(p: &mut Pen, l: &mut Look) {
    let g = l.g;
    title(p, "Games against robots");
    p.node(Node { column_gap: px(8.0), ..default() }, (), |p| for (s, name) in GAMES { p.press(Act::Sport(s), name, lit(g.sport == s)); });
    p.node(Node { column_gap: px(26.0), ..default() }, (), |p| {
        let down = l.icons.down.get(&(3, 0)).copied().unwrap_or(0.0);
        p.c.spawn((rolling(3, Node { width: px(500.0), height: px(440.0), ..column(8.0) }, down), Tab(0))).with_children(|c| {
            let mut p = Pen { c };
            places(&mut p, g.sport, g.level, 236.0);
        });
        p.node(Node { width: px(380.0), ..column(8.0) }, (), |p| {
            let at = g.here();
            p.text(at.name.clone(), 27.0, INK);
            p.lines(at.blurb.clone(), 18.0, INK, 370.0);
            p.lines(crate::net::Match::of(g.sport).blurb(), 16.0, SOFT, 370.0);
            if g.sport == Sport::Laps {
                let best = g.settings.best_laps.get(at.name.as_ref()).map_or("no lap yet".to_string(), |t| format!("best lap {t:.2} s"));
                p.text(format!("{:.0} studs round, {best}", at.road.length()), 16.0, GREEN);
            }
            let ride = if g.ride == 0 { "from the bench".to_string() } else if matches!(g.sport, Sport::Battle | Sport::Sumo) { oz_brick::racers::ready(g.sport, g.ride - 1).name } else { oz_brick::racers::ALL[(g.ride - 1) % 6].name.to_string() };
            choice(p, "Your machine", ride, Act::Ride(-1), Act::Ride(1));
            let alone = g.settings.rivals == 0 && matches!(g.sport, Sport::Laps | Sport::Gold);
            let rivals = g.settings.rivals.max(u8::from(!alone));
            choice(p, "Robots", if alone { "none, on time".into() } else { rivals.to_string() }, Act::Rivals(-1), Act::Rivals(1));
            if !alone && g.sport != Sport::Battle { choice(p, "They are", ["easy", "good", "very good"][g.settings.skill as usize % 3].into(), Act::Skill(-1), Act::Skill(1)); }
            if g.sport == Sport::Laps { choice(p, "Laps", g.settings.laps.to_string(), Act::Laps(-1), Act::Laps(1)); }
            big(p, Act::Quick, "Go!", GREEN);
            p.row(8.0, |p| { p.press(Act::BuildForIt, "To the workbench", YELLOW); p.press(Act::WithFriends, "With friends", DIM); });
        });
    });
}

fn standings(p: &mut Pen, l: &mut Look) {
    let g = l.g;
    let Some(q) = &g.play else { return };
    let Some(b) = &q.now.board else { return };
    let sport = q.course.sport;
    let place = b.place(q.me);
    let won = b.winners.contains(&(q.me as u8)) || sport == Sport::Laps && place == 0 && q.now.finished[q.me].is_some();
    let alone = q.builds.len() == 1;
    let head = if alone { q.now.finished[q.me].map_or("Out of time".to_string(), |t| format!("{t:.2} seconds")) } else if won { "You win!".into() } else if b.over.is_some() && b.winners.is_empty() && sport != Sport::Laps { "A draw".into() } else if sport == Sport::Football { "They were better".into() } else { format!("You are {}", nth(place)) };
    p.node(Node { align_items: AlignItems::Center, ..column(12.0) }, (), |p| {
        p.text(head, 40.0, if won { GREEN } else { INK });
        p.text(q.course.name.clone(), 18.0, SOFT);
        for (i, m) in b.order.iter().map(|m| *m as usize).enumerate() {
            let (Some(row), Some(build)) = (b.rows.get(m), q.builds.get(m)) else { continue };
            p.node(Node { border_radius: BorderRadius::all(px(8.0)), height: px(44.0), padding: pad(14.0, 0.0), justify_content: JustifyContent::SpaceBetween, width: px(620.0), ..list(8.0) }, BackgroundColor(if m == q.me { Color::srgb(1.0, 0.94, 0.72) } else { Color::WHITE }), |p| {
                p.row(12.0, |p| {
                    p.text((i + 1).to_string(), 22.0, SOFT).insert(Node { width: px(22.0), ..default() });
                    if sport == Sport::Football { lobby::brick(p, crate::hud::side(m), 26.0); }
                    p.text(if m == q.me { format!("{} (you)", build.name) } else { build.name.clone() }, 20.0, INK);
                });
                p.row(20.0, |p| {
                    if sport == Sport::Laps && row.best > 0.0 { p.text(format!("best lap {:.2}", row.best), 17.0, SOFT); }
                    let say = match sport {
                        Sport::Laps => q.now.finished[m].map_or_else(|| format!("lap {} of {}", (row.way.max(0) as usize / q.course.road.line.len().max(1) + 1).min(b.laps as usize), b.laps), |t| format!("{t:.2} s")),
                        Sport::Gold => format!("{:.0} studs", row.points),
                        Sport::Hill => format!("{:.0} s on top", row.points),
                        Sport::Football => format!("{:.0} goals", row.points),
                        _ => if q.now.fell[m] { "off the table".into() } else { "still on it".into() },
                    };
                    p.text(say, 19.0, if q.now.finished[m].is_some() { GREEN } else { INK });
                });
            });
        }
        p.row(12.0, |p| {
            p.press(Act::Afresh, "Again", GREEN);
            p.press(Act::ToBench, "To the workbench", YELLOW);
            p.press(Act::Go(Screen::Games), "Other games", DIM);
        });
    });
}

/// The same as `row`, where that name is taken.
fn list(gap: f32) -> Node {
    row(gap)
}

/// First, second, third...
pub fn nth(place: usize) -> String {
    match place { 0 => "first".into(), 1 => "second".into(), 2 => "third".into(), n => format!("{}th", n + 1) }
}
