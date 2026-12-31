//! Menus are described as plain data (a [`Page`]); how they look, scroll and answer the mouse is
//! all here.

use crate::{
    booth::Booth,
    ink::hex,
    menu::{Act, Dial, Field, Menu},
};
use bevy::{
    input::mouse::{AccumulatedMouseScroll, MouseScrollUnit},
    prelude::*,
    ui::RelativeCursorPosition,
};
use oz_core::strokes;

/// Something that can be pressed.
#[derive(Component)]
#[require(Node, Interaction, bevy::ui::FocusPolicy::Block)]
pub struct Button;

#[derive(Resource, Clone)]
pub struct Letters {
    pub text: Handle<Font>,
    pub loud: Handle<Font>,
}

pub fn install(app: &mut App) {
    let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
    let mut add = |bytes: Vec<u8>| fonts.add(Font::from_bytes(bytes));
    let letters = Letters { text: add(strokes::build("Nightpatch", 88.0, 0.0)), loud: add(strokes::build("Nightpatch Loud", 134.0, 0.0)) };
    app.insert_resource(letters);
}

pub const ACCENT: u32 = 0xffb066;
pub const COOL: u32 = 0x7fe0d0;
pub const INK: u32 = 0xf3ead9;
pub const DIM: u32 = 0x9a948a;
pub const RED: u32 = 0xff5a4a;

/// How much of the room behind it a menu keeps out.
const SHEET: f32 = 0.93;

pub fn color(c: u32, a: f32) -> Color {
    let v = hex(c);
    Color::linear_rgba(v.x, v.y, v.z, a)
}
pub fn glass(a: f32) -> Color {
    Color::srgba(0.045, 0.042, 0.06, a)
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Live {
    /// How the picture is drawn, and how often.
    Picture,
    /// How hard the sound works.
    Sound,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Head(String),
    Words(String),
    /// What changes while it is read, kept up to date where it stands.
    Live(Live),
    Gap,
    Button { label: String, value: String, act: Act, lit: bool },
    /// Several short ones beside each other.
    Row(Vec<(String, Act, bool)>),
    Slider { label: String, what: Dial },
    Field { label: String, text: String, field: Field, open: bool },
    Swatches { label: String, colors: Vec<u32>, now: usize, acts: Vec<Act> },
    Choice { label: String, all: Vec<(String, Act)>, now: usize },
    Cards(Vec<Card>),
    /// A cable: click to find it, or to pull it.
    Cord { color: u32, label: String, find: Act, pull: Act },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub key: &'static str,
    pub name: String,
    pub tint: u32,
    pub act: Act,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Page {
    pub title: String,
    pub sub: String,
    pub tabs: Vec<(String, Act, bool)>,
    pub blocks: Vec<Block>,
    pub foot: String,
    /// The whole window rather than a column of it.
    pub wide: bool,
}

#[derive(Component)]
pub struct Root;
#[derive(Component, Clone)]
pub struct Does(pub Act);
#[derive(Component)]
pub struct Slides(pub Dial);
#[derive(Component)]
pub struct Fill(pub Dial);
#[derive(Component)]
pub struct Says(pub Dial);
#[derive(Component)]
pub struct Scrolls;
/// A card's picture, filled in when it has been taken.
#[derive(Component)]
pub struct Picture(pub &'static str);
#[derive(Component)]
pub struct Rest(pub Color, pub Color);

fn px(v: f32) -> Val {
    Val::Px(v)
}

pub fn words(letters: &Letters, text: impl Into<String>, size: f32, c: Color, loud: bool) -> impl Bundle {
    (Text::new(text.into().to_uppercase()), TextFont { font: if loud { letters.loud.clone().into() } else { letters.text.clone().into() }, font_size: FontSize::Px(size), ..default() }, TextColor(c))
}

/// Puts a page up when it is another one than is there.
pub fn draw(mut commands: Commands, mut menu: ResMut<Menu>, letters: Res<Letters>, booth: Res<Booth>, roots: Query<Entity, With<Root>>, scroll: Query<&ScrollPosition, With<Scrolls>>) {
    if menu.drawn == menu.page {
        return;
    }
    let page = menu.page.clone();
    let same_place = menu.drawn.as_ref().zip(page.as_ref()).is_some_and(|(a, b)| a.title == b.title && a.sub == b.sub && a.tabs == b.tabs);
    let offset = if same_place { scroll.iter().next().cloned().unwrap_or_default() } else { ScrollPosition::default() };
    roots.iter().for_each(|e| commands.entity(e).despawn());
    menu.drawn = page.clone();
    let Some(page) = page else { return };
    let shade = commands
        .spawn((
            Root,
            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), position_type: PositionType::Absolute, align_items: AlignItems::Center, justify_content: if page.wide { JustifyContent::Center } else { JustifyContent::FlexStart }, padding: UiRect::axes(px(if page.wide { 0.0 } else { 44.0 }), px(0.0)), ..default() },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.01, 0.28)),
            GlobalZIndex(20),
        ))
        .id();
    commands.entity(shade).with_children(|p| {
        p.spawn((
            Node { border_radius: BorderRadius::all(px(14.0)), width: if page.wide { Val::Percent(88.0) } else { px(760.0) }, height: Val::Percent(88.0), flex_direction: FlexDirection::Row, border: UiRect::all(px(1.5)), ..default() },
            BackgroundColor(glass(SHEET)),
            BorderColor::all(color(ACCENT, 0.28)),
        ))
        .with_children(|p| {
            // Tabs down the side.
            p.spawn((Node { border_radius: BorderRadius::left(px(14.0)), width: px(196.0), flex_direction: FlexDirection::Column, padding: UiRect::all(px(12.0)), row_gap: px(3.0), overflow: Overflow::clip_y(), ..default() }, BackgroundColor(Color::srgba(1.0, 0.9, 0.8, 0.025)))).with_children(|p| {
                p.spawn((words(&letters, "NIGHTPATCH", 19.0, color(ACCENT, 1.0), true), Node { margin: UiRect::new(px(8.0), px(0.0), px(6.0), px(14.0)), ..default() }));
                let small = page.tabs.len() > 14;
                for (label, act, on) in &page.tabs {
                    let rest = if *on { color(ACCENT, 0.2) } else { Color::NONE };
                    p.spawn((Button, Does(act.clone()), Rest(rest, color(ACCENT, 0.12)), Node { border_radius: BorderRadius::all(px(7.0)), padding: UiRect::axes(px(10.0), px(if small { 3.6 } else { 8.5 })), ..default() }, BackgroundColor(rest)))
                        .with_child(words(&letters, label.clone(), if small { 13.0 } else { 15.0 }, color(if *on { ACCENT } else { INK }, if *on { 1.0 } else { 0.8 }), *on));
                }
            });
            p.spawn(Node { flex_grow: 1.0, flex_basis: px(0.0), min_width: px(0.0), flex_direction: FlexDirection::Column, padding: UiRect::new(px(24.0), px(16.0), px(20.0), px(14.0)), ..default() }).with_children(|p| {
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, flex_shrink: 0.0, margin: UiRect::bottom(px(4.0)), ..default() }).with_children(|p| {
                    p.spawn(words(&letters, page.title.clone(), 27.0, color(INK, 1.0), true));
                    p.spawn((Button, Does(Act::Close), Rest(Color::NONE, color(RED, 0.4)), Node { border_radius: BorderRadius::all(px(7.0)), padding: UiRect::axes(px(12.0), px(6.0)), ..default() }, BackgroundColor(Color::NONE))).with_child(words(&letters, "X", 18.0, color(DIM, 1.0), true));
                });
                if !page.sub.is_empty() {
                    p.spawn((words(&letters, page.sub.clone(), 14.0, color(DIM, 1.0), false), Node { margin: UiRect::bottom(px(10.0)), ..default() }));
                }
                p.spawn((Scrolls, Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, flex_basis: px(0.0), row_gap: px(7.0), padding: UiRect::right(px(10.0)), overflow: Overflow::scroll_y(), ..default() }, offset)).with_children(|p| {
                    page.blocks.iter().for_each(|b| block(p, b, &letters, &booth));
                    p.spawn(Node { height: px(12.0), flex_shrink: 0.0, ..default() });
                });
                if !page.foot.is_empty() {
                    p.spawn((words(&letters, page.foot.clone(), 13.0, color(DIM, 1.0), false), Node { margin: UiRect::top(px(8.0)), ..default() }));
                }
            });
        });
    });
}

fn block(p: &mut ChildSpawnerCommands, b: &Block, letters: &Letters, booth: &Booth) {
    let label = |p: &mut ChildSpawnerCommands, text: &str| {
        p.spawn((words(letters, text, 15.0, color(INK, 0.9), false), Node { width: px(170.0), flex_shrink: 0.0, ..default() }));
    };
    let row = Node { align_items: AlignItems::Center, min_height: px(34.0), flex_shrink: 0.0, ..default() };
    match b {
        Block::Head(t) => {
            p.spawn((words(letters, t.clone(), 15.0, color(ACCENT, 1.0), true), Node { margin: UiRect::new(px(0.0), px(0.0), px(12.0), px(2.0)), flex_shrink: 0.0, ..default() }));
        }
        Block::Words(t) => {
            p.spawn((words(letters, t.clone(), 14.5, color(INK, 0.72), false), Node { flex_shrink: 0.0, max_width: Val::Percent(100.0), ..default() }));
        }
        Block::Live(what) => {
            p.spawn((*what, words(letters, "", 14.5, color(INK, 0.72), false), Node { flex_shrink: 0.0, max_width: Val::Percent(100.0), ..default() }));
        }
        Block::Gap => {
            p.spawn(Node { height: px(8.0), flex_shrink: 0.0, ..default() });
        }
        Block::Button { label, value, act, lit } => {
            let rest = if *lit { color(ACCENT, 0.24) } else { Color::srgba(1.0, 0.95, 0.88, 0.055) };
            p.spawn((Button, Does(act.clone()), Rest(rest, color(ACCENT, 0.34)), Node { border_radius: BorderRadius::all(px(8.0)), padding: UiRect::axes(px(14.0), px(9.0)), column_gap: px(16.0), justify_content: JustifyContent::SpaceBetween, flex_shrink: 0.0, ..default() }, BackgroundColor(rest))).with_children(|p| {
                p.spawn(words(letters, label.clone(), 16.0, color(INK, 1.0), *lit));
                p.spawn(words(letters, value.clone(), 14.0, color(COOL, 0.9), false));
            });
        }
        Block::Row(all) => {
            p.spawn(Node { column_gap: px(7.0), row_gap: px(7.0), flex_wrap: FlexWrap::Wrap, flex_shrink: 0.0, ..default() }).with_children(|p| all.iter().for_each(|(t, act, lit)| chip(p, t, act, *lit, letters)));
        }
        Block::Slider { label: t, what } => {
            p.spawn(row).with_children(|p| {
                label(p, t);
                p.spawn((Button, Slides(*what), RelativeCursorPosition::default(), Node { flex_grow: 1.0, height: px(24.0), align_items: AlignItems::Center, ..default() })).with_children(|p| {
                    p.spawn((Node { border_radius: BorderRadius::all(px(4.0)), width: Val::Percent(100.0), height: px(8.0), ..default() }, BackgroundColor(Color::srgba(1.0, 0.95, 0.88, 0.1)))).with_children(|p| {
                        p.spawn((Fill(*what), Node { border_radius: BorderRadius::all(px(4.0)), width: Val::Percent(0.0), height: px(8.0), ..default() }, BackgroundColor(color(ACCENT, 0.95))));
                    });
                });
                p.spawn((words(letters, "", 14.0, color(COOL, 1.0), false), Says(*what), Node { width: px(92.0), margin: UiRect::left(px(14.0)), ..default() }));
            });
        }
        Block::Field { label: t, text, field, open } => {
            p.spawn(row).with_children(|p| {
                label(p, t);
                let rest = if *open { color(COOL, 0.14) } else { Color::srgba(1.0, 0.95, 0.88, 0.055) };
                p.spawn((Button, Does(Act::Type(*field)), Rest(rest, color(COOL, 0.2)), Node { border_radius: BorderRadius::all(px(8.0)), flex_grow: 1.0, padding: UiRect::axes(px(12.0), px(8.0)), border: UiRect::all(px(1.0)), ..default() }, BackgroundColor(rest), BorderColor::all(color(COOL, if *open { 0.8 } else { 0.15 }))))
                    .with_child(words(letters, if *open { format!("{text}_") } else if text.is_empty() { "CLICK AND TYPE".into() } else { text.clone() }, 16.0, color(if text.is_empty() && !*open { DIM } else { INK }, 1.0), false));
            });
        }
        Block::Cord { color: c, label: t, find, pull } => {
            p.spawn(row).with_children(|p| {
                let rest = Color::srgba(1.0, 0.95, 0.88, 0.055);
                p.spawn((Button, Does(find.clone()), Rest(rest, color(COOL, 0.2)), Node { border_radius: BorderRadius::all(px(8.0)), flex_grow: 1.0, align_items: AlignItems::Center, column_gap: px(10.0), padding: UiRect::axes(px(12.0), px(6.0)), ..default() }, BackgroundColor(rest))).with_children(|p| {
                    p.spawn((Node { border_radius: BorderRadius::all(px(4.0)), width: px(26.0), height: px(7.0), ..default() }, BackgroundColor(color(*c, 1.0))));
                    p.spawn(words(letters, t.clone(), 14.0, color(INK, 1.0), false));
                });
                chip(p, "PULL OUT", pull, false, letters);
            });
        }
        Block::Swatches { label: t, colors, now, acts } => {
            p.spawn(row).with_children(|p| {
                label(p, t);
                p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(6.0), row_gap: px(6.0), ..default() }).with_children(|p| {
                    for (n, (c, act)) in colors.iter().zip(acts).enumerate() {
                        p.spawn((Button, Does(act.clone()), Node { border_radius: BorderRadius::all(px(14.0)), width: px(27.0), height: px(27.0), border: UiRect::all(px(2.5)), ..default() }, BackgroundColor(color(*c, 1.0)), BorderColor::all(if n == *now { color(INK, 1.0) } else { Color::srgba(1.0, 1.0, 1.0, 0.1) })));
                    }
                });
            });
        }
        Block::Choice { label: t, all, now } => {
            p.spawn(row).with_children(|p| {
                label(p, t);
                p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(5.0), row_gap: px(5.0), flex_shrink: 1.0, ..default() }).with_children(|p| all.iter().enumerate().for_each(|(n, (t, act))| chip(p, t, act, n == *now, letters)));
            });
        }
        Block::Cards(cards) => {
            p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(9.0), row_gap: px(9.0), flex_shrink: 0.0, ..default() }).with_children(|p| {
                for c in cards {
                    let rest = Color::srgba(1.0, 0.95, 0.88, 0.045);
                    p.spawn((Button, Does(c.act.clone()), Rest(rest, color(c.tint, 0.3)), Node { border_radius: BorderRadius::all(px(9.0)), width: px(142.0), height: px(142.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, border: UiRect::bottom(px(3.0)), ..default() }, BackgroundColor(rest), BorderColor::all(color(c.tint, 0.85)))).with_children(|p| {
                        let mut image = ImageNode::new(booth.get(c.key).unwrap_or_default());
                        if booth.get(c.key).is_none() {
                            image.color = Color::NONE;
                        }
                        p.spawn((image, Picture(c.key), Node { border_radius: BorderRadius::top(px(8.0)), width: px(138.0), height: px(108.0), ..default() }));
                        p.spawn((words(letters, c.name.clone(), if c.name.len() > 14 { 11.5 } else { 13.0 }, color(INK, 0.95), false), Node { margin: UiRect::top(px(4.0)), ..default() }));
                    });
                }
            });
        }
    }
}

fn chip(p: &mut ChildSpawnerCommands, t: &str, act: &Act, lit: bool, letters: &Letters) {
    let rest = if lit { color(ACCENT, 0.85) } else { Color::srgba(1.0, 0.95, 0.88, 0.07) };
    p.spawn((Button, Does(act.clone()), Rest(rest, color(ACCENT, if lit { 1.0 } else { 0.36 })), Node { border_radius: BorderRadius::all(px(7.0)), padding: UiRect::axes(px(11.0), px(7.0)), ..default() }, BackgroundColor(rest))).with_child(words(letters, t, 13.5, if lit { color(0x18130c, 1.0) } else { color(INK, 0.95) }, lit));
}

/// Keeps up to date what changes by itself, without putting the page up anew under the pointer.
pub fn live(menu: Res<Menu>, sound: Res<crate::sound::Sound>, time: Res<Time>, mut next: Local<f32>, mut all: Query<(&Live, &mut Text)>) {
    *next -= time.delta_secs();
    if *next > 0.0 && all.iter().all(|t| !t.1.0.is_empty()) {
        return;
    }
    *next = 0.5;
    for (what, mut text) in &mut all {
        let want = match what {
            Live::Picture => menu.drawing.clone(),
            Live::Sound => match sound.effort() {
                k if k <= 0.0 => "NO SOUND CARD IS PLAYING.".into(),
                k => format!("THE SOUND TAKES {:.0}% OF THE TIME IT HAS.{}", k * 100.0, if k > 0.85 { " THAT IS TOO MUCH FOR THIS PROCESSOR: CHOOSE A LONGER ANSWER, OR SWITCH SOME GEAR OFF." } else { "" }),
            },
        };
        if text.0 != want {
            text.0 = want;
        }
    }
}

/// Things light up under the pointer, pages roll with the wheel, pictures arrive.
pub fn feel(wheel: Res<AccumulatedMouseScroll>, booth: Res<Booth>, mut under: Query<(&Interaction, &Rest, &mut BackgroundColor), Changed<Interaction>>, mut rolls: Query<(&mut ScrollPosition, &ComputedNode), With<Scrolls>>, mut pictures: Query<(&Picture, &mut ImageNode)>) {
    for (i, rest, mut back) in &mut under {
        back.0 = if *i == Interaction::None { rest.0 } else { rest.1 };
    }
    if wheel.delta.y != 0.0 {
        let step = if wheel.unit == MouseScrollUnit::Line { 60.0 } else { 1.0 };
        for (mut at, node) in &mut rolls {
            let most = (node.content_size().y - node.size().y).max(0.0) * node.inverse_scale_factor();
            at.0.y = (at.0.y - wheel.delta.y * step).clamp(0.0, most);
        }
    }
    for (p, mut image) in &mut pictures {
        if image.color == Color::NONE && let Some(h) = booth.get(p.0) {
            image.image = h;
            image.color = Color::WHITE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oz_core::legible::{WRITING, contrast_on_glass};

    #[test]
    fn everything_written_can_be_read() {
        let (sheet, of) = (glass(SHEET), |c: Color| c.to_srgba().to_vec3());
        for ink in [ACCENT, COOL, INK, DIM, RED] {
            let found = contrast_on_glass(of(color(ink, 1.0)), of(sheet), SHEET);
            assert!(found >= WRITING, "{ink:06x}: {found:.1}");
        }
    }
}
