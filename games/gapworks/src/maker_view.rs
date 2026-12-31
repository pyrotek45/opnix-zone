//! The level editor on screen: the course in 3D, what is picked, mouse, keys and controller, and
//! the panels around it.

use crate::{
    art, controls::Job, drive::{Ask, View}, game::{Act, Field, Game, Screen},
    maker::Make,
    panels::{Look, Put, Tab, history, rolling},
    scene::{self, Bench, Kit, Stage}, scenery, shapes::Shape, ui::*,
};
use bevy::{light::{NotShadowCaster, NotShadowReceiver}, prelude::*, window::PrimaryWindow};
use oz_input::pad::Family as PadFamily;
use oz_brick::{level::{Ground, Place}, levels::custom::{Kind, Piece, SIZES}};
use std::sync::atomic::Ordering;

/// Belongs to the course being edited, and goes when it changes.
#[derive(Component)]
pub struct Made;

/// What a piece looks like in the drawer.
pub fn icon(k: Kind) -> Image {
    let mut p = Piece::new(k, Vec3::ZERO);
    (p.size[0], p.size[2]) = (p.size[0].min(20.0), p.size[2].min(14.0));
    let mut pile = art::level_pile(&p.alone());
    if k == Kind::Fan {
        let turn = Quat::from_rotation_y(-0.9);
        let mut ring = Shape::new();
        ring.at(Transform::from_rotation(turn)).prim(oz_brick::part::Prim::Tyre(6.0, 1.6, 0));
        let mut blades = Shape::new();
        for i in 0..4 {
            let r = turn * Quat::from_rotation_x(i as f32 * std::f32::consts::FRAC_PI_2);
            blades.at(Transform::from_translation(r * Vec3::Y * 3.0).with_rotation(r * Quat::from_rotation_y(0.5))).block(vec3(0.3, 5.2, 2.4), 0.05);
        }
        pile = vec![(ring, [0.7, 0.74, 0.8], false), (blades, [0.06, 0.28, 0.58], false)];
    }
    // What the scene draws itself has no block of its own.
    let grey = [0.7, 0.74, 0.8];
    match k {
        Kind::Check => {
            let (mut posts, mut banner) = (Shape::new(), Shape::new());
            for z in [-6.0, 6.0] { posts.at(Transform::from_xyz(0.0, 6.0, z)).block(vec3(1.0, 12.0, 1.0), 0.1); }
            banner.at(Transform::from_xyz(0.0, 11.0, 0.0)).block(vec3(0.8, 3.0, 12.0), 0.1);
            pile = vec![(posts, grey, false), (banner, [0.1, 0.55, 0.15], false)];
        }
        Kind::Coin => { let mut s = Shape::new(); s.at(Transform::from_rotation(Quat::from_rotation_y(-0.6))).disc(1.25, 0.5).disc(0.8, 0.8); pile = vec![(s, [1.0, 0.55, 0.03], false)] }
        Kind::Door => {
            let (mut wall, mut hole) = (Shape::new(), Shape::new());
            for z in [-5.0, 5.0] { wall.at(Transform::from_xyz(0.0, 6.0, z)).block(vec3(1.6, 12.0, 4.0), 0.1); }
            wall.at(Transform::from_xyz(0.0, 13.0, 0.0)).block(vec3(1.6, 3.0, 14.0), 0.1);
            hole.at(Transform::from_xyz(0.0, 0.3, 0.0)).block(vec3(7.0, 0.6, 6.0), 0.1);
            pile = vec![(wall, [0.8, 0.78, 0.7], false), (hole, [0.75, 0.3, 0.1], false)];
        }
        Kind::Hammer => { let mut s = Shape::new(); s.at(Transform::from_xyz(0.0, 12.0, 0.0)).block(vec3(0.6, 14.0, 0.6), 0.1); pile.push((s, grey, false)) }
        _ => {}
    }
    art::picture(96, art::icon(&pile, 96, art::FRONT))
}

/// Twelve bars around a piece.
fn frame(p: &Piece) -> (Mesh, Transform) {
    let (lo, hi) = p.reach();
    let (lo, hi) = (lo - 0.15, hi + 0.15);
    let (mid, size) = ((lo + hi) * 0.5, hi - lo);
    let mut s = Shape::new();
    for a in 0..3 {
        let (u, v) = ((a + 1) % 3, (a + 2) % 3);
        for (i, k) in [(-0.5, -0.5), (-0.5, 0.5), (0.5, -0.5), (0.5, 0.5)] {
            let mut at = mid;
            at[u] += size[u] * i;
            at[v] += size[v] * k;
            let mut bar = Vec3::splat(0.22);
            bar[a] = size[a] + 0.22;
            s.at(Transform::from_translation(at)).block(bar, 0.01);
        }
    }
    let rot = if p.kind == Kind::Fan { Quat::IDENTITY } else { p.rot() };
    (s.mesh(), Transform::from_translation(p.middle()).with_rotation(rot))
}

#[allow(clippy::too_many_arguments)]
pub fn draw(mut commands: Commands, game: Res<Game>, view: Res<View>, mut kit: ResMut<Kit>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>, old: Query<Entity, With<Made>>, mut was: Local<u64>) {
    if !view.making() { *was = 0; return }
    if *was == game.maker.version && !old.is_empty() { return }
    *was = game.maker.version;
    let m = &game.maker;
    let mut b = Bench { meshes: &mut meshes, materials: &mut materials, images: &mut images };
    let shown = m.shown();
    for e in &old { commands.entity(e).despawn() }
    let level = shown.level();
    // What stands around it changes too seldom to be worked out for every move.
    let set = scenery::supports(&level);
    for e in scene::course(&mut commands, &mut kit, &mut b, &level, &set) { commands.entity(e).insert(Made); }
    let mut around = |p: &Piece, c: Color| {
        let (mesh, at) = frame(p);
        let look = b.materials.add(StandardMaterial { base_color: c, unlit: true, ..default() });
        commands.spawn((Made, Stage, Mesh3d(b.meshes.add(mesh)), MeshMaterial3d(look), at, NotShadowCaster, NotShadowReceiver));
    };
    // Where machines start.
    around(&Piece { size: [34.0, 0.1, 24.0], ..Piece::new(Kind::Board, vec3(-19.0, 0.1, 0.0)) }, Color::srgb(0.3, 0.8, 1.0));
    if let Some(p) = m.hover.filter(|h| Some(*h) != m.picked).and_then(|h| m.plan.pieces.get(h)) { around(p, Color::WHITE) }
    if let Some(p) = m.piece() { around(p, Color::srgb(1.0, 0.82, 0.1)) }
    if let Some(p) = &m.ghost { around(p, Color::srgb(0.3, 1.0, 0.45)) }
}

/// The pointer over the course.
pub fn point(mut game: ResMut<Game>, window: Single<&Window, With<PrimaryWindow>>, eye: Query<(&Camera, &GlobalTransform), With<Camera3d>>, panels: Query<&Interaction>, ask: Ask, time: Res<Time<Real>>, mut away: Local<Option<(Vec2, f32)>>) {
    if !game.making() { return }
    let blocked = panels.iter().any(|i| *i != Interaction::None);
    let ray = window.cursor_position().filter(|_| !blocked).and_then(|c| { let (camera, at) = eye.iter().next()?; camera.viewport_to_world(at, c).ok() }).map(|r| (r.origin, *r.direction));
    if ask.clicked_away(&game, Job::PullOut, window.cursor_position(), blocked, &mut away, time.delta_secs()) {
        game.maker.point(ray, false);
        return game.act(Act::RemoveHere);
    }
    // Looking first would bring back a ghost the click is about to put down.
    if !blocked && ask.hit(&game, Job::Put) {
        let more = ask.shift();
        game.maker.point(ray, false);
        match game.maker.press(ray, more) {
            Ok(true) => { game.sound(crate::game::Snd::Place); game.version += 1 }
            Ok(false) => {}
            Err(e) => game.say(e),
        }
        return;
    }
    // Leaving the course in the middle of a drag does not let go.
    let down = ask.down(&game, Job::Put);
    if ray.is_some() || !down { game.maker.point(ray, down) }
}

/// What a key or a controller button means here. `erase` is the big key above Enter.
pub fn shortcut(game: &Game, ask: &Ask, erase: bool) -> Option<Act> {
    let far = if ask.shift() { 5 } else { 1 };
    let find = |list: &[(Job, Act)]| list.iter().find(|x| ask.hit(game, x.0)).map(|x| x.1.clone());
    let make = |j, m| (j, Act::Make(m));
    let picked = game.maker.picked.is_some();
    if picked && erase { return Some(Act::Make(Make::Delete)) }
    find(&[
        make(Job::PlanUndo, Make::Undo), make(Job::PlanRedo, Make::Redo), (Job::PlanHistory, Act::History), make(Job::Twin, Make::Duplicate), make(Job::PlanSave, Make::Save), (Job::PlanFocus, Act::Focus),
        make(Job::TryHere, Make::TestHere), make(Job::Try, Make::Test), make(Job::Start, Make::Visit(0)), make(Job::Extend, Make::Extend),
    ]).or_else(|| if !picked { None } else {
        find(&[
            make(Job::Remove, Make::Delete), make(Job::Spin, Make::Turn(1)), make(Job::SpinBack, Make::Turn(-1)), make(Job::Drop, Make::Drop),
            make(Job::Ahead, Make::Move(0, far)), make(Job::Behind, Make::Move(0, -far)), make(Job::Aside, Make::Move(2, -far)), make(Job::Nearer, Make::Move(2, far)), make(Job::Raise, Make::Move(1, far)), make(Job::Lower, Make::Move(1, -far)),
            make(Job::Longer, Make::Size(0, far)), make(Job::Shorter, Make::Size(0, -far)),
        ])
    })
}

const COLOURS: [u32; 18] = [0xb98552, 0xd9b27c, 0x7a4e32, 0xe9e6df, 0x9aa3ad, 0x3d434c, 0xc4453a, 0xe07a2c, 0xe0b13c, 0x8fcf5a, 0x5b9150, 0x3c9a98, 0xcfe8f4, 0x3f6fae, 0x2e4468, 0x7c5aa6, 0xe58aa8, 0x9b958a];

fn number(v: f32) -> String {
    if (v - v.round()).abs() < 0.01 { format!("{v:.0}") } else if ((v * 10.0) - (v * 10.0).round()).abs() < 0.01 { format!("{v:.1}") } else { format!("{v:.2}") }
}

fn dial(p: &mut Pen, name: &str, value: String, less: Act, more: Act) {
    p.node(Node { justify_content: JustifyContent::SpaceBetween, width: px(298.0), ..row(6.0) }, (), |p| {
        p.text(name, 17.0, INK);
        p.row(4.0, |p| {
            for (act, word) in [(Some(less), "-"), (None, value.as_str()), (Some(more), "+")] {
                match act {
                    Some(a) => { p.button(a, Node { width: px(36.0), height: px(32.0), ..default() }, DIM, |p| { p.text(word, 20.0, INK); }); }
                    None => { p.node(Node { width: px(74.0), justify_content: JustifyContent::Center, ..default() }, (), |p| { p.text(word, 17.0, INK); }); }
                }
            }
        });
    });
}

pub fn panels(put: &mut Put, l: &mut Look, hand: Option<PadFamily>) {
    let g = l.g;
    let m = &g.maker;
    put(Node { left: px(18.0), right: px(18.0), top: px(16.0), justify_content: JustifyContent::SpaceBetween, ..default() }, 1, &mut |p| {
        p.plate(padded(row(8.0), 8.0, 7.0), PLATE, |p| {
            p.press(Act::Go(Screen::Pause), "Menu", DIM);
            p.press(Act::Type(Field::LevelName), &m.plan.name, NONE);
            p.press(Act::Make(Make::Save), if m.saved { "Saved" } else { "Save" }, if m.saved { NONE } else { DIM });
        });
        p.plate(padded(row(8.0), 8.0, 7.0), PLATE, |p| {
            p.press(Act::Make(Make::Undo), "Undo", if m.can_undo() { DIM } else { NONE });
            p.press(Act::Make(Make::Redo), "Redo", if m.can_redo() { DIM } else { NONE });
            p.press(Act::History, "History", lit(g.history));
            p.press(Act::Make(Make::Bench), "Build for it", DIM);
            if m.behind() > 0 { p.press(Act::Make(Make::TestHere), &format!("From checkpoint {}", m.behind()), GREEN); }
            p.press(Act::Make(Make::Test), "Test drive", GREEN);
        });
    });
    // Getting about on a long course.
    let stops = m.stops();
    if stops.len() > 2 || stops[1] > 130.0 {
        put(Node { width: Val::Percent(100.0), bottom: px(76.0), justify_content: JustifyContent::Center, ..default() }, 1, &mut |p| {
            p.plate(padded(row(5.0), 10.0, 7.0), PLATE, |p| {
                p.text("Go to", 15.0, SOFT);
                for i in 0..stops.len() { p.press(Act::Make(Make::Visit(i)), &if i == 0 { "Start".to_string() } else if i + 1 == stops.len() { "Flag".to_string() } else { i.to_string() }, DIM); }
            });
        });
    }
    // Pieces to take.
    put(Node { left: px(18.0), top: px(96.0), bottom: px(96.0), ..default() }, 1, &mut |p| {
        p.plate(padded(column(8.0), 10.0, 10.0), PLATE, |p| {
            p.text("Pieces", 22.0, INK);
            let down = l.icons.down(4, 0);
            p.c.spawn((rolling(4, Node { width: px(270.0), flex_grow: 1.0, flex_basis: px(0.0), align_content: AlignContent::FlexStart, ..wrap(5.0) }, down), Tab(0))).with_children(|c| {
                let mut p = Pen { c };
                for k in Kind::ALL {
                    let pic = l.icons.piece(l.images, k);
                    p.button(Act::Make(Make::Take(if m.hand == Some(k) { None } else { Some(k) })), Node { flex_direction: FlexDirection::Column, width: px(86.0), height: px(92.0), flex_shrink: 0.0, ..default() }, if m.hand == Some(k) { YELLOW } else { DIM }, |p| {
                        p.node(Node { width: px(62.0), height: px(62.0), ..default() }, ImageNode::new(pic), |_| {});
                        p.text(k.spec().name, 15.0, INK);
                    });
                }
            });
        });
    });
    if g.history {
        let past = &m.past;
        put(Node { right: px(18.0), top: px(96.0), bottom: px(96.0), ..default() }, 1, &mut |p| history(p, l, past.rows(), past.branches(), &|n| past.look(&m.plan, n).map_or(String::new(), |(now, was)| crate::maker::told(was, now))));
    } else { put(Node { right: px(18.0), top: px(96.0), ..default() }, 1, &mut |p| {
        p.plate(Node { width: px(330.0), ..padded(column(7.0), 16.0, 12.0) }, PLATE, |p| match (m.hand, m.piece()) {
            (Some(k), _) => {
                p.text(k.spec().name, 24.0, INK);
                p.lines(k.spec().blurb, 16.0, SOFT, 298.0);
                p.lines("Click where it should go. Hold Shift to put down several.", 16.0, INK, 298.0);
            }
            (None, Some(piece)) => one(p, piece),
            _ => whole(p, g),
        });
    }) }
    put(Node { left: px(18.0), right: px(18.0), bottom: px(18.0), align_items: AlignItems::FlexEnd, justify_content: JustifyContent::SpaceBetween, ..default() }, 1, &mut |p| {
        p.plate(padded(row(2.0), 12.0, 8.0), PLATE, |p| {
            let cap = |j: Job| g.controls.cap(j, hand);
            let mut keys: Vec<(Vec<String>, &str)> = if hand.is_some() { vec![(vec![cap(Job::Put)], "Pick / drag"), (vec![cap(Job::Behind), cap(Job::Ahead)], "Move"), (vec![cap(Job::SpinBack), cap(Job::Spin)], "Turn"), (vec![cap(Job::Remove)], "Remove"), (vec![cap(Job::Try)], "Test")] }
                else { vec![(vec![cap(Job::Put)], "Move"), (vec![cap(Job::Lower), cap(Job::Raise)], "Down / up"), (vec![cap(Job::Shorter), cap(Job::Longer)], "Length"), (vec![cap(Job::Spin)], "Turn"), (vec![cap(Job::PullOut)], "Remove"), (vec![cap(Job::GoOn), cap(Job::GoLeft), cap(Job::GoBack), cap(Job::GoRight)], "Go")] };
            if let Some(f) = hand { keys.push((vec![f.label(GamepadButton::East).into()], "Back")) }
            for (caps, what) in &keys { p.hint(&caps.iter().filter(|c| !c.is_empty()).map(String::as_str).collect::<Vec<_>>(), what); }
        });
        if let Some(why) = m.plan.problem() {
            p.plate(padded(row(8.0), 14.0, 10.0), PLATE, |p| { p.text("!", 20.0, RED); p.text(why, 17.0, INK); });
        }
    });
}

/// The picked piece.
fn one(p: &mut Pen, piece: &Piece) {
    let s = piece.kind.spec();
    p.text(s.name, 23.0, INK);
    p.lines(s.blurb, 14.0, SOFT, 298.0);
    for i in 0..3 {
        if !s.sizes[i].is_empty() && s.most[i] > s.least[i] { dial(p, s.sizes[i], number(piece.size[i]), Act::Make(Make::Size(i, -1)), Act::Make(Make::Size(i, 1))) }
    }
    dial(p, "Up / down", number(piece.at[1]), Act::Make(Make::Move(1, -1)), Act::Make(Make::Move(1, 1)));
    dial(p, "Along", number(piece.at[0]), Act::Make(Make::Move(0, -1)), Act::Make(Make::Move(0, 1)));
    dial(p, "Across", number(piece.at[2]), Act::Make(Make::Move(2, -1)), Act::Make(Make::Move(2, 1)));
    if piece.kind != Kind::Finish { dial(p, "With all behind it", String::new(), Act::Make(Make::Push(-1)), Act::Make(Make::Push(1))) }
    if s.turns { dial(p, "Turned", format!("{}°", piece.turn), Act::Make(Make::Turn(-1)), Act::Make(Make::Turn(1))) }
    if let Some((d, _)) = s.dial { dial(p, d.name, if piece.kind == Kind::Door { Place::ALL[piece.dial as usize % Place::ALL.len()].name().into() } else { number(piece.dial) }, Act::Make(Make::Dial(-1)), Act::Make(Make::Dial(1))) }
    if !matches!(piece.kind, Kind::Fan | Kind::Check | Kind::Coin | Kind::Door) {
        p.text("Surface", 15.0, SOFT);
        p.node(wrap(3.0), (), |p| for g in Ground::ALL {
            p.button(Act::Make(Make::Ground(g)), Node { padding: pad(7.0, 4.0), ..default() }, lit(piece.ground == g), |p| { p.text(g.name().split(' ').next().unwrap_or(""), 15.0, INK); });
        });
        p.node(wrap(4.0), (), |p| for c in COLOURS {
            p.button(Act::Make(Make::Colour(c)), Node { width: px(29.0), height: px(26.0), border: UiRect::all(px(3.0)), ..default() }, scene::hex(c).into(), |_| {}).insert(BorderColor::all(if piece.colour == c { INK } else { NONE }));
        });
    }
    p.row(5.0, |p| {
        if piece.kind != Kind::Finish { p.press(Act::Make(Make::Duplicate), "Copy", DIM); }
        p.press(Act::Make(Make::Drop), "Set down", DIM);
        if piece.kind != Kind::Finish { p.press(Act::Make(Make::Delete), "Remove", DIM); }
    });
}

/// The level as a whole.
fn whole(p: &mut Pen, g: &Game) {
    let m = &g.maker;
    p.text("This level", 24.0, INK);
    p.node(Node { justify_content: JustifyContent::SpaceBetween, width: px(298.0), ..row(6.0) }, (), |p| {
        p.press(Act::Make(Make::Place(-1)), "←", DIM);
        p.text(m.plan.place.name(), 17.0, INK);
        p.press(Act::Make(Make::Place(1)), "→", DIM);
    });
    dial(p, "Gravity", format!("{}%", m.plan.gravity), Act::Make(Make::Gravity(-1)), Act::Make(Make::Gravity(1)));
    p.text("Stars for", 15.0, SOFT);
    dial(p, "Parts at most", m.plan.par_parts.to_string(), Act::Make(Make::Parts(-1)), Act::Make(Make::Parts(1)));
    dial(p, "Seconds at most", number(m.plan.par_time), Act::Make(Make::Time(-1)), Act::Make(Make::Time(1)));
    p.node(Node { width: Val::Percent(100.0), height: px(1.0), ..default() }, BackgroundColor(DIM), |_| {});
    if let Some(c) = &m.check {
        let (tried, of, won) = (c.tried.load(Ordering::Relaxed), c.of.load(Ordering::Relaxed), c.won().len());
        p.lines(format!("Machines are trying it: {tried} of {of} back, {won} made it."), 17.0, INK, 298.0);
        p.press(Act::Make(Make::Stop), "Stop", DIM);
        return;
    }
    match &m.report {
        Some(w) if !w.is_empty() => {
            p.lines("It can be won.", 20.0, GREEN, 298.0);
            for w in w.iter().take(4) { p.lines(format!("{:.1} s, {} parts: {}", w.time, w.parts, w.name.replace('_', " ")), 14.0, SOFT, 298.0) }
        }
        Some(_) => {
            p.lines("None of ours could.", 20.0, RED, 298.0);
            p.lines(format!("The best came {:.0}% of the way. If you can do it yourself in a test drive, that counts.", m.reach * 100.0), 15.0, SOFT, 298.0);
        }
        None if m.plan.won => p.lines("Won since the last change.", 18.0, GREEN, 298.0),
        None => p.lines("Nobody has won it yet.", 18.0, SOFT, 298.0),
    }
    p.row(6.0, |p| { p.press(Act::Make(Make::Check), "Can it be won?", YELLOW); p.press(Act::Make(Make::Extend), "Add a stretch", GREEN); });
    p.node(Node { width: Val::Percent(100.0), height: px(1.0), ..default() }, BackgroundColor(DIM), |_| {});
    p.text("Or make me one", 15.0, SOFT);
    p.row(4.0, |p| for (i, (name, _)) in SIZES.iter().enumerate() { p.press(Act::Make(Make::Roll(i)), name, DIM); });
    dial(p, "How hard", ["Easy", "Fair", "Tricky", "Hard", "Mean"][m.hard as usize % 5].into(), Act::Make(Make::Hard(-1)), Act::Make(Make::Hard(1)));
}

/// The list of the player's own levels.
pub fn shelf(p: &mut Pen, l: &mut Look) {
    let g = l.g;
    if g.plans.is_empty() { p.text("Nothing here yet. Make one, or paste one from a friend.", 19.0, SOFT); }
    let down = l.icons.down(5, 0);
    p.c.spawn((rolling(5, Node { width: px(860.0), max_height: px(470.0), ..column(6.0) }, down), Tab(0))).with_children(|c| {
        let mut p = Pen { c };
        for (i, q) in g.plans.iter().enumerate() {
            p.node(Node { flex_shrink: 0.0, ..row(8.0) }, (), |p| {
                p.node(Node { width: px(420.0), ..column(1.0) }, (), |p| {
                    p.text(q.name.as_str(), 20.0, INK);
                    p.text(format!("{}, {:.0} studs, {} pieces{}", q.place.name(), q.pieces[0].at[0] + 19.0, q.pieces.len(), if q.won { ", can be won" } else { "" }), 14.0, SOFT);
                });
                p.press(Act::Make(Make::Play(i)), "Play", YELLOW);
                p.press(Act::Make(Make::Open(i)), "Change", DIM);
                p.press(Act::Make(Make::Share(i)), "Share", DIM);
                p.press(Act::Ask("Throw this level away?", Box::new(Act::Make(Make::Erase(i)))), "Delete", DIM);
            });
        }
    });
    p.row(8.0, |p| { p.press(Act::Make(Make::New), "Make a new level", GREEN); p.press(Act::Make(Make::Import), "Paste a shared level", DIM); });
}
