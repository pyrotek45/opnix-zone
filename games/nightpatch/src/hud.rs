//! What is always on the screen: what you look at and what can be done with it, how the studio
//! is running, who is here, what they say. As little as possible, and none of it in a photo.

use oz_shell::fit::{fit, set_scale};
use crate::{
    close,
    app::Eye,
    hands::{self, Grip, Me},
    ink::hex,
    menu::Menu,
    pad::Pad,
    people::Robot,
    save::{self, Settings},
    session::{Session, Standing},
    sound::{Fx, Sound},
    things::GLOWS,
    ui::{COOL, DIM, INK, Letters, RED, ACCENT, color, glass, words},
};
use bevy::{prelude::*, render::view::screenshot::{Screenshot, save_to_disk}};

#[derive(Component)]
pub struct Hud;
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Part {
    Cross,
    Name,
    Can,
    Tip,
    /// The box with the next few in it.
    Corner,
    Studio,
    Beat,
    Level(usize),
    Rec,
    People,
    Talk,
    Typing,
    TypeBox,
    Notes,
    Hint(usize),
    HintKey(usize),
    HintWhat(usize),
    /// What to press while sitting at something.
    Seat,
}
#[derive(Component)]
pub struct Tag(Entity);
#[derive(Component)]
pub struct Tagged;

fn px(v: f32) -> Val {
    Val::Px(v)
}

/// The keys worth a button at the bottom of the screen.
const HINTS: [(&str, &str); 9] = [("B", "ADD"), ("TAB", "POINTER"), ("P", "PLAY"), ("R", "RECORD"), ("H", "HEADPHONES"), ("L", "CABLES"), ("T", "TALK"), ("Q", "POINT"), ("ESC", "MENU")];

/// The same for a controller, and what its buttons do while the left bumper is held.
const PAD_HINTS: [[(GamepadButton, &str); 9]; 2] = {
    use GamepadButton as G;
    [
        [(G::South, "STEP UP"), (G::West, "USE, SIT"), (G::North, "ADD GEAR"), (G::DPadUp, "PLAY"), (G::DPadRight, "RECORD"), (G::DPadDown, "HEADPHONES"), (G::DPadLeft, "TAKE BACK"), (G::Start, "MENU"), (G::LeftTrigger, "MORE")],
        [(G::South, "MOVE IT"), (G::West, "TAKE AWAY"), (G::North, "ONE MORE"), (G::East, "COLOUR"), (G::RightThumb, "TURN ROUND"), (G::DPadRight, "CABLES"), (G::DPadUp, "FASTER"), (G::DPadDown, "SLOWER"), (G::Select, "TALK")],
    ]
};

pub fn raise(mut commands: Commands, letters: Res<Letters>) {
    let text = |part: Part, size: f32, c: u32, loud: bool| (words(&letters, "", size, color(c, 1.0), loud), part);
    commands.spawn((Hud, Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() })).with_children(|p| {
        // A dot to aim with.
        p.spawn((Part::Cross, Node { border_radius: BorderRadius::all(px(3.0)), position_type: PositionType::Absolute, left: Val::Percent(50.0), top: Val::Percent(50.0), width: px(6.0), height: px(6.0), margin: UiRect { left: px(-3.0), top: px(-3.0), ..default() }, ..default() }, BackgroundColor(color(INK, 0.8))));
        // The studio, top left.
        p.spawn((Part::Corner, Node { border_radius: BorderRadius::all(px(10.0)), position_type: PositionType::Absolute, left: px(18.0), top: px(16.0), flex_direction: FlexDirection::Column, row_gap: px(5.0), padding: UiRect::axes(px(13.0), px(10.0)), ..default() }, BackgroundColor(glass(0.5)))).with_children(|p| {
            p.spawn(text(Part::Studio, 15.0, INK, true));
            p.spawn(text(Part::Beat, 13.0, COOL, false));
            for n in 0..2 {
                p.spawn((Node { border_radius: BorderRadius::all(px(2.0)), width: px(150.0), height: px(3.5), ..default() }, BackgroundColor(color(INK, 0.1)))).with_child((Part::Level(n), Node { border_radius: BorderRadius::all(px(2.0)), width: Val::Percent(0.0), height: px(3.5), ..default() }, BackgroundColor(color(COOL, 0.9))));
            }
            p.spawn(text(Part::Rec, 13.0, RED, true));
        });
        p.spawn(Node { position_type: PositionType::Absolute, right: px(20.0), top: px(18.0), ..default() }).with_child((words(&letters, "", 13.5, color(INK, 0.85), false), Part::People, TextLayout::justify(Justify::Right)));
        p.spawn(Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), top: px(20.0), justify_content: JustifyContent::Center, ..default() }).with_child((words(&letters, "", 16.0, color(ACCENT, 1.0), false), Part::Notes, TextLayout::justify(Justify::Center)));
        p.spawn(Node { position_type: PositionType::Absolute, left: px(20.0), bottom: px(62.0), width: px(430.0), flex_direction: FlexDirection::Column, row_gap: px(6.0), ..default() }).with_children(|p| {
            p.spawn(text(Part::Talk, 14.5, INK, false));
            p.spawn((Part::TypeBox, Node { border_radius: BorderRadius::all(px(8.0)), padding: UiRect::axes(px(10.0), px(7.0)), ..default() }, BackgroundColor(glass(0.8)), Visibility::Hidden)).with_child(text(Part::Typing, 15.0, COOL, false));
        });
        // What is looked at.
        p.spawn(Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), bottom: px(60.0), justify_content: JustifyContent::Center, ..default() }).with_children(|p| {
            p.spawn((Part::Tip, Node { border_radius: BorderRadius::all(px(11.0)), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(5.0), max_width: px(760.0), padding: UiRect::axes(px(18.0), px(10.0)), ..default() }, BackgroundColor(glass(0.72)))).with_children(|p| {
                p.spawn((words(&letters, "", 17.0, color(INK, 1.0), false), Part::Name, TextLayout::justify(Justify::Center)));
                p.spawn((words(&letters, "", 12.0, color(DIM, 1.0), false), Part::Can, TextLayout::justify(Justify::Center)));
            });
        });
        p.spawn(Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), bottom: px(5.0), justify_content: JustifyContent::Center, ..default() }).with_child((words(&letters, "", 11.5, color(INK, 0.8), false), Part::Seat));
        // Keys.
        p.spawn(Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), bottom: px(14.0), justify_content: JustifyContent::Center, column_gap: px(7.0), ..default() }).with_children(|p| {
            for (n, (key, what)) in HINTS.iter().enumerate() {
                p.spawn((Part::Hint(n), Node { border_radius: BorderRadius::all(px(8.0)), align_items: AlignItems::Center, column_gap: px(7.0), padding: UiRect::axes(px(9.0), px(6.0)), ..default() }, BackgroundColor(glass(0.55)))).with_children(|p| {
                    p.spawn((Node { border_radius: BorderRadius::all(px(5.0)), padding: UiRect::axes(px(6.0), px(3.0)), ..default() }, BackgroundColor(color(INK, 0.14)))).with_child((words(&letters, *key, 11.5, color(ACCENT, 1.0), true), Part::HintKey(n)));
                    p.spawn((words(&letters, *what, 11.5, color(INK, 0.85), false), Part::HintWhat(n)));
                });
            }
        });
    });
}

/// What to press at the computer or a table.
fn seat_help(key: &str, pad: bool, b: impl Fn(GamepadButton) -> &'static str) -> String {
    use GamepadButton as G;
    match (key, pad) {
        ("computer", false) => "CLICK: PUT, DRAG   RIGHT CLICK: WIPE   SPACE: PLAY   R: RECORD   1-8: TRACK   Z-M: PLAY NOTES   T: GO ON   CTRL + Z: TAKE BACK   F: MOUSE   ESC: GET UP".into(),
        ("computer", true) => format!("{}: PUT, DRAG   {}: WIPE   {}: PLAY   {}: RECORD   {} {}: TRACK   {}: GO ON   {}: TAKE BACK   {}: MOUSE   {}: GET UP", b(G::South), b(G::West), b(G::RightTrigger2), b(G::LeftThumb), b(G::LeftTrigger), b(G::RightTrigger), b(G::LeftTrigger2), b(G::RightThumb), b(G::North), b(G::East)),
        ("pinball", false) => "A, D OR ARROWS: FLIPPERS   HOLD SPACE: PLUNGER   ESC: STEP BACK".into(),
        ("pinball", true) => format!("{} {}: FLIPPERS   HOLD {}: PLUNGER   {}: STEP BACK", b(G::LeftTrigger), b(G::RightTrigger), b(G::South), b(G::East)),
        ("arcade" | "arcade_duo" | "arcade_table", false) => "W A S D OR ARROWS: MOVE   SPACE: FIRE   ENTER: A SECOND PLAYER ON THE ARROW KEYS   ESC: STEP BACK".into(),
        ("arcade" | "arcade_duo" | "arcade_table", true) => format!("STICK: MOVE   {}: FIRE   {}: STEP BACK", b(G::South), b(G::East)),
        ("dartboard", false) => "CLICK: THROW   YOUR HAND IS NEVER QUITE STILL   ESC: STEP BACK".into(),
        ("dartboard", true) => format!("{}: THROW   YOUR HAND IS NEVER QUITE STILL   {}: STEP BACK", b(G::South), b(G::East)),
        (_, false) => "CLICK: PLAY   RIGHT CLICK: NEVER MIND   ESC: GET UP".into(),
        _ => format!("{}: PLAY   {}: NEVER MIND   {}: GET UP", b(G::South), b(G::West), b(G::East)),
    }
}

/// What everything here is drawn for.
const DRAWN_FOR: Vec2 = Vec2::new(1180.0, 760.0);

/// Keeps all of it up to date.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn tell(
    time: Res<Time>, me: Res<Me>, menu: Res<Menu>, pad: Res<Pad>, mut session: ResMut<Session>, sound: Res<Sound>, settings: Res<Settings>, mut notes: Local<Vec<(String, f32)>>, mut rec_for: Local<f32>, windows: Query<&Window>, mut scale: ResMut<UiScale>,
    mut texts: Query<(&Part, &mut Text)>, mut boxes: Query<(&Part, &mut Node, &mut BackgroundColor), Without<Text>>, mut seen: Query<(&Part, &mut Visibility)>, mut hud: Query<&mut Visibility, (With<Hud>, Without<Part>)>, photo: Local<bool>,
) {
    let _ = photo;
    if let Some(w) = windows.iter().next() {
        set_scale(&mut scale, fit(w, DRAWN_FOR) * settings.ui);
    }
    let now = time.elapsed_secs();
    for n in session.notes.drain(..) {
        notes.retain(|o| o.0 != n);
        notes.push((n, now + 3.8));
    }
    notes.retain(|n| n.1 > now);
    let first = notes.len().saturating_sub(3);
    *rec_for = if sound.recording.is_some() { *rec_for + time.delta_secs() } else { 0.0 };
    let beat = sound.view.lock().map_or(0.0, |v| v.beat);
    let s = &session.studio;
    let look = if menu.busy() && menu.chatting().is_none() { None } else { hands::words(&me, &session) };
    let quiet = settings.hints || matches!(me.grip, Grip::Carry(_) | Grip::Cable(_));
    // Bare walls and furniture say nothing unless hints are wanted.
    for (part, mut text) in &mut texts {
        let want = match part {
            Part::Name => look.as_ref().map_or(String::new(), |l| l.0.clone()),
            Part::Can if me.close.is_some() && !matches!(me.grip, Grip::Cable(_)) => close::can(&me, s, &pad).unwrap_or_default(),
            Part::Can => look.as_ref().filter(|_| quiet).map_or(String::new(), |l| pad.say(&l.1, !matches!(me.grip, Grip::None))),
            Part::Seat if me.close.is_some() => close::help(&me, s, &pad).unwrap_or_default(),
            Part::Seat => me.desk.or(me.arcade).and_then(|id| s.things.get(&id)).map_or(String::new(), |t| seat_help(&t.key, pad.device.is_pad(), |b| pad.label(b))),
            Part::HintKey(n) if pad.device.is_pad() => pad.label(PAD_HINTS[pad.more as usize][*n].0).into(),
            Part::HintKey(n) => pad.key(HINTS[*n].0),
            Part::HintWhat(n) => if pad.device.is_pad() { PAD_HINTS[pad.more as usize][*n].1 } else { HINTS[*n].1 }.into(),
            Part::Studio => s.name.clone(),
            Part::Beat => {
                let bar = if s.playing { format!("{}.{}", beat as u64 / 4 + 1, beat as u64 % 4 + 1) } else { "STOPPED".into() };
                format!("{:.0} BPM   {bar}{}", s.bpm, if me.phones.is_some() { "   HEADPHONES" } else { "" })
            }
            Part::Rec => if sound.recording.is_some() { format!("REC {}:{:02}", *rec_for as u32 / 60, *rec_for as u32 % 60) } else { String::new() },
            Part::People => {
                if session.standing == Standing::Alone { String::new() } else {
                    let mut out = session.people.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
                    match &session.standing {
                        Standing::Hosting => out.insert(0, format!("DOOR OPEN   {}", session.code.clone().unwrap_or_default())),
                        Standing::Joining(what) => out.insert(0, format!("{what} ...")),
                        _ => {}
                    }
                    out.join("\n")
                }
            }
            Part::Talk => session.talk.iter().rev().take(7).filter(|t| menu.chatting().is_some() || session.clock() - t.2 < 12.0).map(|t| format!("{}: {}", t.0, t.1)).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n"),
            Part::Typing => menu.chatting().map_or(String::new(), |t| format!("SAY: {t}_")),
            Part::Notes => notes[first..].iter().map(|n| n.0.clone()).collect::<Vec<_>>().join("\n"),
            _ => continue,
        };
        let want = want.to_uppercase();
        if text.0 != want {
            text.0 = want;
        }
    }
    for (part, mut node, mut back) in &mut boxes {
        match part {
            Part::Level(n) => {
                let db = 20.0 * sound.level[*n].max(1e-4).log10();
                let k = ((db + 48.0) / 48.0).clamp(0.0, 1.0) * 100.0;
                // (In steps of a pixel or so: a new width has everything laid out again.)
                let wide = Val::Percent((k * 1.5).round() / 1.5);
                if node.width != wide {
                    node.width = wide;
                }
                back.set_if_neq(BackgroundColor(color(if db > -1.5 { RED } else if db > -8.0 { ACCENT } else { COOL }, 0.9)));
            }
            Part::Hint(n) => {
                let lit = match n { _ if pad.device.is_pad() => match PAD_HINTS[pad.more as usize][*n].1 { "PLAY" => s.playing, "RECORD" => sound.recording.is_some(), "HEADPHONES" => me.phones.is_some(), "MORE" => pad.more, _ => false }, 1 => me.free, 2 => s.playing, 3 => sound.recording.is_some(), 4 => me.phones.is_some(), 5 => me.thin > 0, _ => false };
                back.set_if_neq(BackgroundColor(if lit { color(if *n == 3 && !pad.device.is_pad() || *n == 4 && pad.device.is_pad() { RED } else { ACCENT }, 0.34) } else { glass(0.55) }));
            }
            _ => {}
        }
    }
    let open = menu.busy() && menu.chatting().is_none();
    for (part, mut v) in &mut seen {
        let on = match part {
            Part::Cross => !open && !me.free && me.close.is_none() && me.desk.or(me.arcade).is_none() && !me.third,
            Part::Tip => look.is_some(),
            Part::TypeBox => menu.chatting().is_some(),
            Part::Corner | Part::People => !open && me.desk.or(me.arcade).is_none(),
            Part::Hint(_) => settings.hints && !open && me.close.is_none() && me.desk.or(me.arcade).is_none() && !(pad.device.is_pad() && (me.play.is_some() || !matches!(me.grip, Grip::None))),
            _ => continue,
        };
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
    for mut v in &mut hud {
        v.set_if_neq(if menu.hidden > 0 { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// Moves what floats, if it moved at all: everything touched is laid out again.
fn put(node: &mut Mut<Node>, at: Vec2) {
    let want = ((at.x * 2.0).round() * 0.5, (at.y * 2.0).round() * 0.5);
    let want = (px(want.0), px(want.1));
    if (node.left, node.top) != want {
        (node.left, node.top) = want;
    }
}

/// Names over heads.
#[allow(clippy::type_complexity)]
pub fn names(mut commands: Commands, windows: Query<&Window>, letters: Res<Letters>, menu: Res<Menu>, session: Res<Session>, scale: Res<UiScale>, eyes: Query<(&Camera, &GlobalTransform), With<Eye>>, robots: Query<(Entity, &Robot, &Transform)>, mut tags: Query<(Entity, &Tag, &mut Node, &mut Visibility, &Children)>, mut texts: Query<(&mut Text, &mut TextColor), With<Tagged>>) {
    let (Ok((camera, eye)), Ok(w)) = (eyes.single(), windows.single()) else { return };
    for (e, tag, mut node, mut v, below) in &mut tags {
        let Ok((_, r, at)) = robots.get(tag.0) else {
            commands.entity(e).despawn();
            continue;
        };
        let up = if r.goal.seat.is_some() { 1.55 } else { 2.05 };
        let p = at.translation + Vec3::Y * up;
        let spot = (r.who != session.me && menu.hidden == 0).then(|| camera.world_to_viewport(eye, p).ok()).flatten().filter(|_| eye.translation().distance(p) < 14.0);
        v.set_if_neq(if spot.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(s) = spot.map(|s| crate::picture::to_window(camera, w, s)) {
            put(&mut node, s / scale.0 - Vec2::new(100.0, 12.0));
        }
        for c in below {
            if let Ok((mut t, mut c)) = texts.get_mut(*c) {
                let want = if r.goal.typing { format!("{} ...", r.name) } else { r.name.clone() };
                if t.0 != want {
                    t.0 = want;
                }
                let g = hex(GLOWS[r.style.light as usize % GLOWS.len()].1);
                c.set_if_neq(TextColor(Color::linear_rgb(g.x, g.y, g.z)));
            }
        }
    }
    for (e, r, _) in &robots {
        if !tags.iter().any(|t| t.1.0 == e) {
            commands.spawn((Tag(e), Visibility::Hidden, Node { position_type: PositionType::Absolute, width: px(200.0), justify_content: JustifyContent::Center, ..default() })).with_child((words(&letters, r.name.clone(), 14.0, color(INK, 1.0), true), Tagged));
        }
    }
}

#[derive(Component)]
pub struct Pin(u8);

/// What somebody points out: a mark everybody sees, through walls of gear too.
pub fn pins(mut commands: Commands, windows: Query<&Window>, time: Res<Time>, letters: Res<Letters>, menu: Res<Menu>, me: Res<Me>, session: Res<Session>, scale: Res<UiScale>, eyes: Query<(&Camera, &GlobalTransform), With<Eye>>, mut all: Query<(Entity, &Pin, &mut Node, &mut Visibility)>) {
    let (Ok((camera, eye)), Ok(w)) = (eyes.single(), windows.single()) else { return };
    let mut now: Vec<(u8, Vec3)> = session.poses.iter().filter(|p| p.0 != session.me).filter_map(|p| Some((p.0, Vec3::from(p.1.ping?)))).collect();
    now.extend(me.ping.map(|p| (session.me, p.0)));
    for (e, pin, mut node, mut v) in &mut all {
        let Some(n) = now.iter().position(|p| p.0 == pin.0) else {
            commands.entity(e).despawn();
            continue;
        };
        let (_, at) = now.swap_remove(n);
        let spot = camera.world_to_viewport(eye, at).ok().filter(|_| menu.hidden == 0);
        v.set_if_neq(if spot.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(s) = spot.map(|s| crate::picture::to_window(camera, w, s)) {
            let hop = 5.0 * (time.elapsed_secs() * 5.0).sin().abs();
            put(&mut node, s / scale.0 - Vec2::new(100.0, 48.0 + hop));
        }
    }
    for (who, _) in now {
        let person = session.people.iter().find(|p| p.who == who);
        let g = hex(GLOWS[person.map_or(1, |p| p.style.light) as usize % GLOWS.len()].1);
        let tone = Color::linear_rgb(g.x, g.y, g.z);
        commands.spawn((Pin(who), Visibility::Hidden, Node { position_type: PositionType::Absolute, width: px(200.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(4.0), ..default() })).with_children(|p| {
            p.spawn(words(&letters, person.map_or(session.name.clone(), |p| p.name.clone()), 13.0, tone, true));
            p.spawn((Node { border_radius: BorderRadius::all(px(8.0)), width: px(15.0), height: px(15.0), border: UiRect::all(px(3.0)), ..default() }, BorderColor::all(tone)));
        });
    }
}

/// F2: a picture without any of this on it.
pub fn photo(mut commands: Commands, keys: Res<ButtonInput<KeyCode>>, mut menu: ResMut<Menu>, mut session: ResMut<Session>, mut sound: ResMut<Sound>, mut me: ResMut<Me>, time: Res<Time>) {
    let mut due = false;
    if me.timer > 0.0 {
        let was = me.timer.ceil();
        me.timer -= time.delta_secs();
        if me.timer.ceil() < was {
            sound.fx(Fx::Tick, None, 0.6);
        }
        due = me.timer <= 0.0;
    }
    if due || keys.just_pressed(KeyCode::F2) && !menu.busy() {
        menu.hidden = 4;
    }
    if menu.hidden > 0 {
        menu.hidden -= 1;
        if menu.hidden == 1 && let Some(dir) = save::home().map(|h| h.join("photos")) {
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join(format!("{}.png", save::stamp()));
            session.notes.push(format!("PHOTO: {}", path.display()));
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
            sound.fx(Fx::Click, None, 0.6);
        }
    }
}

/// How many lines of [`speed`] are kept in the file: two for each minute.
const SPEED_LINES: usize = 240;

#[derive(Component)]
pub struct Speed;

/// F3: how fast it runs and what holds it up. The same goes into `speed.txt` beside the settings
/// every half minute, so that somebody whose game is slow can send it.
#[allow(clippy::too_many_arguments)]
pub fn speed(
    mut commands: Commands, keys: Res<ButtonInput<KeyCode>>, letters: Res<Letters>, gauge: Res<oz_engine::gauge::Gauge>, sight: Option<Res<crate::picture::Sight>>, sound: Res<Sound>, settings: Res<Settings>, windows: Query<&Window>,
    mut shown: Query<(Entity, &mut Text), With<Speed>>, mut seen: Local<u32>, mut lines: Local<Vec<String>>,
) {
    let mut fresh = false;
    if keys.just_pressed(KeyCode::F3) {
        if let Ok((e, _)) = shown.single() {
            commands.entity(e).despawn();
        } else {
            fresh = true;
            commands.spawn((Speed, words(&letters, "", 14.0, color(COOL, 1.0), false), Node { position_type: PositionType::Absolute, left: px(18.0), top: px(110.0), ..default() }, GlobalZIndex(50)));
        }
    }
    if *seen == gauge.turn && !fresh {
        return;
    }
    *seen = gauge.turn;
    let (Some(sight), Ok(w)) = (sight, windows.single()) else { return };
    let (r, size) = (gauge.now, w.physical_size().as_vec2());
    let all = [
        format!("{:.0} PICTURES A SECOND, THE LONGEST {:.0} MS, {} HITCHES", r.rate, r.worst, r.hitches),
        format!("GAME {:.1} MS   DRAWING {:.1} MS   CARD {}   SOUND {:.0} %", r.game, r.draw, r.card.map_or("DOES NOT SAY".into(), |c| format!("{c:.1} MS")), sound.effort() * 100.0),
        format!("HOLDING IT UP: {}", r.slowest()),
        format!("{:.0} X {:.0} OF {:.0} X {:.0}   QUALITY {} SHARPNESS {} GIVEN UP {}", size.x * sight.now, size.y * sight.now, size.x, size.y, settings.quality as u8, settings.sharp, sight.gives),
        sight.name.to_uppercase(),
    ];
    for (_, mut t) in &mut shown {
        t.0 = all.join("\n");
    }
    if crate::shots::wanted() {
        println!("SPEED {}", all.join(" | "));
    }
    // (The first seconds are spent putting everything up.)
    if gauge.turn < 6 || !gauge.turn.is_multiple_of(if lines.len() < 6 { 5 } else { 30 }) {
        return;
    }
    if lines.is_empty() {
        lines.push(format!("Nightpatch {}, {} processors", env!("CARGO_PKG_VERSION"), std::thread::available_parallelism().map_or(0, |n| n.get())));
    }
    lines.push(all.join(" | "));
    if lines.len() > SPEED_LINES {
        lines.remove(1);
    }
    if let Some(h) = crate::save::home() {
        let _ = std::fs::write(h.join("speed.txt"), lines.join("\n") + "\n");
    }
}
