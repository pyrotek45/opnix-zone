//! Draws a [`View`]: a title, things to choose from and a panel of words. Screens describe what
//! they show; how it looks, scrolls and answers the mouse is all here.

use crate::{face::Faces, sky};
use bevy::{
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
};
use oz_shell::fit::{DRAWN_FOR, fit, set_scale};

/// Something to press.
#[derive(Component)]
#[require(Node, Interaction, FocusPolicy::Block)]
pub struct Button;

pub const INK: Vec3 = Vec3::ONE;
/// What matters less, and what is locked. Still to be read (see the test).
pub const DIM: Vec3 = Vec3::new(0.67, 0.72, 0.79);
/// The dark glass under a list, a panel of words and what can be chosen: how much of the world
/// behind it is kept out. Less, and nothing can be read over a bright sky.
const GLASS: Vec3 = Vec3::new(0.0, 0.004, 0.012);
const PANEL: f32 = 0.72;
/// Letters under a list and in its rows.
const NOTE_PIXELS: f32 = 13.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// One under the other.
    List,
    /// Cards, this many across.
    Cards(usize),
    /// Round swatches, this many across.
    Swatches(usize),
    /// An on-screen keyboard.
    Keys(usize),
}

impl Shape {
    pub fn across(self) -> usize {
        match self {
            Shape::List => 1,
            Shape::Cards(n) | Shape::Swatches(n) | Shape::Keys(n) => n,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item<A> {
    pub label: String,
    /// On the right of a list row (between arrows if left and right change it), or small on a card.
    pub value: String,
    pub turns: bool,
    /// How far along a slider it is.
    pub along: Option<f32>,
    pub locked: bool,
    /// A dot, or the swatch itself.
    pub color: Option<Vec3>,
    pub marked: bool,
    /// A word in the corner of a card: YOU, READY.
    pub tag: String,
    pub act: A,
}

/// One column of a board: cards that belong together, such as the places of a team.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub title: String,
    pub note: String,
    pub color: Vec3,
    /// How many cards are in it.
    pub cards: usize,
}

/// Columns side by side; more stand below.
const COLUMNS: usize = 3;
const CARD: Vec2 = Vec2::new(226.0, 56.0);

impl<A> Item<A> {
    pub fn new(label: impl Into<String>, act: A) -> Self {
        Self { label: label.into(), value: String::new(), turns: false, along: None, locked: false, color: None, marked: false, tag: String::new(), act }
    }
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }
    /// Left and right change it.
    pub fn turns(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self.turns = true;
        self
    }
    pub fn along(mut self, k: Option<f32>) -> Self {
        self.along = k;
        self
    }
    pub fn lock(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }
    pub fn color(mut self, color: Vec3) -> Self {
        self.color = Some(color);
        self
    }
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = tag.into();
        self
    }
    pub fn mark(mut self, marked: bool) -> Self {
        self.marked = marked;
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: String,
    /// Sits at the right edge of the same line.
    pub right: String,
    pub size: f32,
    pub color: Vec3,
    pub loud: bool,
    /// 0..1: a bar instead of words.
    pub bar: Option<f32>,
    /// A picture instead of words, as tall as `size`.
    pub image: Option<Handle<Image>>,
}

pub fn line(text: impl Into<String>) -> Line {
    Line { text: text.into(), right: String::new(), size: 17.0, color: INK, loud: false, bar: None, image: None }
}

pub fn big(text: impl Into<String>, size: f32, color: Vec3) -> Line {
    Line { size, color, loud: true, ..line(text) }
}

pub fn pair(left: impl Into<String>, right: impl Into<String>) -> Line {
    Line { right: right.into(), ..line(left) }
}

pub fn gap() -> Line {
    Line { size: 8.0, ..line("") }
}

pub fn bar(k: f32, color: Vec3) -> Line {
    Line { bar: Some(k.clamp(0.0, 1.0)), color, ..line("") }
}

/// A square picture among the words.
pub fn image(picture: Handle<Image>, size: f32) -> Line {
    Line { image: Some(picture), size, ..line("") }
}

impl Line {
    pub fn color(mut self, color: Vec3) -> Self {
        self.color = color;
        self
    }
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct View<A> {
    pub title: String,
    pub sub: String,
    pub tabs: Vec<(String, bool)>,
    /// What goes to the tab before and the one after.
    pub turners: (String, String),
    pub shape: Shape,
    pub items: Vec<Item<A>>,
    /// Beside a list: its last items as cards in columns, with the words below them.
    pub board: Vec<Column>,
    pub side: Vec<Line>,
    /// (button, what it does)
    pub foot: Vec<(String, String)>,
    pub accent: Vec3,
    /// The logo instead of a heading.
    pub logo: bool,
    /// Leave the picture behind clear (choosing marbles, results).
    pub clear: bool,
    /// The words at the bottom right, leaving room above them.
    pub low: bool,
    /// Big sub-heading: what is being typed.
    pub big_sub: bool,
    /// Buttons and what they do, instead of things to choose.
    pub caps: Vec<(String, String, String)>,
}

impl<A> View<A> {
    pub fn new(title: impl Into<String>, accent: Vec3) -> Self {
        Self { title: title.into(), sub: String::new(), tabs: Vec::new(), turners: default(), shape: Shape::List, items: Vec::new(), board: Vec::new(), side: Vec::new(), foot: Vec::new(), accent, logo: false, clear: false, low: false, big_sub: false, caps: Vec::new() }
    }
}

impl<A> View<A> {
    /// How many of the items are in the list; the others are on the board.
    pub fn listed(&self) -> usize {
        self.items.len().saturating_sub(self.board.iter().map(|c| c.cards).sum())
    }
    /// Where a card is: band, column, row.
    fn card(&self, n: usize) -> Option<(usize, usize, usize)> {
        let mut at = self.listed();
        for (c, column) in self.board.iter().enumerate() {
            if (at..at + column.cards).contains(&n) {
                return Some((c / COLUMNS, c % COLUMNS, n - at));
            }
            at += column.cards;
        }
        None
    }
    fn at(&self, band: usize, column: usize, row: usize) -> Option<usize> {
        let c = band * COLUMNS + column;
        let here = self.board.get(c).filter(|_| column < COLUMNS)?;
        let before: usize = self.board[..c].iter().map(|c| c.cards).sum();
        (here.cards > 0).then(|| self.listed() + before + row.min(here.cards - 1))
    }
    /// The card that is mine, or the first.
    pub fn mine(&self) -> usize {
        let from = self.listed();
        (from..self.items.len()).find(|i| self.items[*i].marked).unwrap_or(from).min(self.items.len().saturating_sub(1))
    }
    /// Where the cursor goes from here.
    pub fn walk(&self, cursor: usize, x: i32, y: i32) -> usize {
        if self.board.is_empty() {
            return walk(self.shape, self.items.len(), cursor, if self.shape == Shape::List { 0 } else { x }, y);
        }
        let Some((band, column, row)) = self.card(cursor) else {
            return if x > 0 { self.mine() } else { walk(Shape::List, self.listed(), cursor, 0, y) };
        };
        let to = match (x, y) {
            (-1, _) if column == 0 => Some(0),
            (x, 0) => self.at(band, column.saturating_add_signed(x as isize), row),
            (_, -1) if row > 0 => self.at(band, column, row - 1),
            (_, -1) => band.checked_sub(1).and_then(|b| self.at(b, column, usize::MAX)),
            _ if self.at(band, column, row + 1) != Some(cursor) => self.at(band, column, row + 1),
            _ => (0..=column).rev().find_map(|c| self.at(band + 1, c, 0)),
        };
        to.unwrap_or(cursor)
    }
}

#[derive(Component)]
pub struct Sheet;

/// The nth thing of the view on show.
#[derive(Component)]
pub struct Choice(pub usize);

/// Everything else the mouse can press.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Press {
    /// One less or more of the nth thing.
    Step(usize, i32),
    /// The nth thing's slider: to where the mouse is.
    Slide(usize),
    Tab(usize),
    /// The tab before or after.
    Turn(i32),
    /// The nth hint at the bottom does what it says.
    Foot(usize),
    /// Further up or down the list.
    More(i32),
}

/// The first thing of a long list to show. Keys keep the cursor in sight with one to spare; the
/// mouse moves the list only with the wheel, never by pointing.
pub fn first(was: usize, cursor: usize, count: usize, loose: bool) -> usize {
    let most = count.saturating_sub(SHOWN);
    let first = if loose { was } else { was.clamp((cursor + 2).saturating_sub(SHOWN), cursor.saturating_sub(1)) };
    first.min(most)
}

/// Draws over everything, whatever the 3D cameras do.
#[derive(Component)]
pub struct Overlay;

pub fn overlay(mut commands: Commands) {
    commands.spawn((Overlay, oz_engine::small::words(20)));
}

/// Everything is laid out for [`DRAWN_FOR`] and grows with the window.
pub fn scale(windows: Query<&Window>, mut scale: ResMut<UiScale>) {
    let Ok(w) = windows.single() else { return };
    set_scale(&mut scale, fit(w, DRAWN_FOR));
}

pub fn paint(v: Vec3, a: f32) -> Color {
    sky::color(v).with_alpha(a)
}

pub fn text(faces: &Faces, words: impl Into<String>, size: f32, color: Vec3, loud: bool) -> impl Bundle {
    (
        Text::new(words),
        TextFont { font: if loud { faces.loud.clone().into() } else { faces.text.clone().into() }, font_size: FontSize::Px(size), ..default() },
        TextColor(paint(color, 1.0)),
        TextLayout::linebreak(LineBreak::WordBoundary),
    )
}

/// A key cap and what it does.
pub fn cap(row: &mut ChildSpawnerCommands, faces: &Faces, button: &str, what: &str) {
    row.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(7.0), ..default() }).with_children(|r| {
        r.spawn((
            Node { border_radius: BorderRadius::all(Val::Px(6.0)), min_width: Val::Px(26.0), height: Val::Px(24.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, padding: UiRect::horizontal(Val::Px(7.0)), border: UiRect::bottom(Val::Px(3.0)), ..default() },
            BackgroundColor(paint(INK, 0.95)),
            BorderColor::all(paint(INK * 0.45, 1.0)),
        ))
        .with_child(text(faces, button, 13.0, Vec3::splat(0.01), false));
        if !what.is_empty() {
            r.spawn(text(faces, what, 13.0, INK, false));
        }
    });
}

pub const SHOWN: usize = 11;

/// A new page slides in.
#[derive(Component)]
pub struct Slide(pub f32);

pub fn slide(mut pages: Query<(&mut Slide, &mut Node)>, time: Res<Time<Real>>) {
    for (mut s, mut node) in &mut pages {
        if s.0 > 0.0 {
            s.0 = (s.0 - time.delta_secs() * 6.0).max(0.0);
            node.left = Val::Px(-70.0 * s.0 * s.0);
        }
    }
}

pub fn draw<A>(commands: &mut Commands, faces: &Faces, view: &View<A>, cursor: usize, first: usize, camera: Entity, new: f32) {
    let a = view.accent;
    commands
        .spawn((
            Sheet,
            Slide(new),
            UiTargetCamera(camera),
            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), left: Val::Px(-70.0 * new * new), position_type: PositionType::Absolute, flex_direction: FlexDirection::Column, padding: UiRect::axes(Val::Px(56.0), Val::Px(34.0)), ..default() },
            BackgroundColor(paint(GLASS, if view.clear { 0.0 } else { 0.62 })),
        ))
        .with_children(|page| {
            // Heading.
            page.spawn(Node { flex_direction: FlexDirection::Column, height: Val::Px(if view.logo { 150.0 } else if view.big_sub { 104.0 } else { 78.0 }), ..default() }).with_children(|head| {
                if view.logo {
                    head.spawn((text(faces, view.title.clone(), 92.0, INK, true), TextShadow { offset: Vec2::new(5.0, 5.0), color: paint(a * 0.55, 1.0) }));
                    head.spawn((Node { width: Val::Px(560.0), height: Val::Px(6.0), margin: UiRect::vertical(Val::Px(4.0)), ..default() }, BackgroundColor(paint(a, 1.0))));
                } else {
                    head.spawn((text(faces, view.title.clone(), 44.0, INK, true), TextShadow { offset: Vec2::new(3.0, 3.0), color: paint(a * 0.55, 1.0) }));
                }
                if !view.sub.is_empty() {
                    head.spawn((text(faces, view.sub.clone(), if view.big_sub { 30.0 } else { 17.0 }, a.lerp(INK, 0.35), false), TextShadow { offset: Vec2::splat(1.5), color: paint(Vec3::ZERO, 0.7) }));
                }
            });
            if !view.tabs.is_empty() {
                page.spawn(Node { column_gap: Val::Px(6.0), align_items: AlignItems::Center, margin: UiRect::bottom(Val::Px(12.0)), ..default() }).with_children(|row| {
                    let (before, after) = view.turners.clone();
                    row.spawn((Press::Turn(-1), Button, Node::default())).with_children(|c| cap(c, faces, &before, ""));
                    for (n, (name, on)) in view.tabs.iter().enumerate() {
                        row.spawn((Press::Tab(n), Button, Node { border_radius: BorderRadius::all(Val::Px(6.0)), padding: UiRect::axes(Val::Px(16.0), Val::Px(7.0)), ..default() }, BackgroundColor(if *on { paint(a, 1.0) } else { paint(GLASS, PANEL) }))).with_child(text(faces, name.clone(), 15.0, if *on { Vec3::ZERO } else { INK }, false));
                    }
                    row.spawn((Press::Turn(1), Button, Node::default())).with_children(|c| cap(c, faces, &after, ""));
                });
            }
            // Choices on the left, words on the right.
            page.spawn(Node { flex_grow: 1.0, column_gap: Val::Px(36.0), align_items: AlignItems::FlexStart, ..default() }).with_children(|body| {
                if !view.caps.is_empty() {
                    lessons(body, faces, view);
                    return;
                }
                match view.shape {
                    Shape::List => {
                        body.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(5.0), width: Val::Px(if !view.board.is_empty() { 430.0 } else if view.items.iter().any(|i| i.along.is_some()) { 640.0 } else { 520.0 }), flex_shrink: 0.0, ..default() }).with_children(|list| {
                            if first > 0 {
                                list.spawn((Press::More(-1), Button, Node::default())).with_child(text(faces, format!("{first} MORE ABOVE"), NOTE_PIXELS, DIM.lerp(INK, 0.3), false));
                            }
                            for (i, item) in view.items.iter().enumerate().take(view.listed()).skip(first).take(SHOWN) {
                                row(list, faces, item, i, i == cursor, a);
                            }
                            let after = view.listed().saturating_sub(first + SHOWN);
                            if after > 0 {
                                list.spawn((Press::More(1), Button, Node::default())).with_child(text(faces, format!("{after} MORE BELOW"), NOTE_PIXELS, DIM.lerp(INK, 0.3), false));
                            }
                        });
                    }
                    Shape::Cards(n) | Shape::Swatches(n) | Shape::Keys(n) => {
                        let (w, h) = match view.shape {
                            Shape::Cards(_) => (206.0, 66.0),
                            Shape::Swatches(_) => (68.0, 68.0),
                            _ => (56.0, 48.0),
                        };
                        body.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(7.0), row_gap: Val::Px(7.0), width: Val::Px((w + 7.0) * n as f32), flex_shrink: 0.0, ..default() }).with_children(|grid| {
                            for (i, item) in view.items.iter().enumerate() {
                                cell(grid, faces, item, i, i == cursor, a, view.shape, Vec2::new(w, h));
                            }
                        });
                    }
                }
                if !view.board.is_empty() {
                    board(body, faces, view, cursor);
                } else if !view.side.is_empty() {
                    body.spawn((Node { border_radius: BorderRadius::right(Val::Px(10.0)), flex_direction: FlexDirection::Column, row_gap: Val::Px(5.0), flex_grow: 1.0, flex_basis: Val::Px(0.0), min_width: Val::Px(280.0), align_self: if view.low { AlignSelf::FlexEnd } else { AlignSelf::FlexStart }, padding: UiRect::all(Val::Px(20.0)), border: UiRect::left(Val::Px(4.0)), ..default() }, BackgroundColor(paint(GLASS, PANEL)), BorderColor::all(paint(a, 1.0)))).with_children(|side| {
                        for l in &view.side {
                            words(side, faces, l);
                        }
                    });
                }
            });
            // What the buttons do.
            page.spawn(Node { column_gap: Val::Px(12.0), align_items: AlignItems::Center, height: Val::Px(34.0), ..default() }).with_children(|foot| {
                for (n, (button, what)) in view.foot.iter().enumerate() {
                    if button.is_empty() {
                        foot.spawn(text(faces, what.clone(), 17.0, Vec3::new(1.0, 0.72, 0.25), false));
                    } else {
                        foot.spawn((Press::Foot(n), Button, Node { border_radius: BorderRadius::all(Val::Px(8.0)), padding: UiRect { left: Val::Px(5.0), right: Val::Px(12.0), top: Val::Px(4.0), bottom: Val::Px(4.0) }, ..default() }, BackgroundColor(paint(GLASS, PANEL)))).with_children(|c| cap(c, faces, button, what));
                    }
                }
            });
        });
}

/// Columns of cards, and under them a picture with the words beside it.
fn board<A>(body: &mut ChildSpawnerCommands, faces: &Faces, view: &View<A>, cursor: usize) {
    let a = view.accent;
    body.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(12.0), flex_grow: 1.0, flex_basis: Val::Px(0.0), ..default() }).with_children(|all| {
        let mut i = view.listed();
        all.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(9.0), row_gap: Val::Px(12.0), width: Val::Px((CARD.x + 9.0) * COLUMNS as f32), ..default() }).with_children(|grid| {
            for column in &view.board {
                grid.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), width: Val::Px(CARD.x), ..default() }).with_children(|c| {
                    c.spawn((Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, height: Val::Px(30.0), padding: UiRect::horizontal(Val::Px(10.0)), border: UiRect::bottom(Val::Px(4.0)), ..default() }, BackgroundColor(paint(GLASS, PANEL)), BorderColor::all(paint(column.color, 1.0)))).with_children(|h| {
                        h.spawn(text(faces, column.title.clone(), 18.0, INK, true));
                        h.spawn(text(faces, column.note.clone(), NOTE_PIXELS, column.color.lerp(INK, 0.45), false));
                    });
                    for _ in 0..column.cards {
                        if let Some(item) = view.items.get(i) {
                            seat(c, faces, item, i, i == cursor, a);
                        }
                        i += 1;
                    }
                });
            }
        });
        if view.side.is_empty() {
            return;
        }
        all.spawn((Node { border_radius: BorderRadius::right(Val::Px(10.0)), column_gap: Val::Px(16.0), padding: UiRect::all(Val::Px(12.0)), border: UiRect::left(Val::Px(4.0)), width: Val::Px((CARD.x + 9.0) * COLUMNS as f32 - 9.0), ..default() }, BackgroundColor(paint(GLASS, PANEL)), BorderColor::all(paint(a, 1.0)))).with_children(|panel| {
            for l in view.side.iter().filter(|l| l.image.is_some()) {
                panel.spawn(Node { flex_shrink: 0.0, ..default() }).with_children(|p| words(p, faces, l));
            }
            panel.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), flex_grow: 1.0, flex_basis: Val::Px(0.0), ..default() }).with_children(|side| {
                for l in view.side.iter().filter(|l| l.image.is_none()) {
                    words(side, faces, l);
                }
            });
        });
    });
}

/// A card of a board.
fn seat<A>(column: &mut ChildSpawnerCommands, faces: &Faces, item: &Item<A>, i: usize, on: bool, a: Vec3) {
    let ink = if on { Vec3::ZERO } else { INK };
    let soft = if on { Vec3::ZERO } else { DIM.lerp(INK, 0.3) };
    column
        .spawn((
            Choice(i),
            Button,
            Node { height: Val::Px(CARD.y), border_radius: BorderRadius::all(Val::Px(8.0)), border: UiRect::all(Val::Px(3.0)), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, padding: UiRect::axes(Val::Px(10.0), Val::Px(3.0)), row_gap: Val::Px(3.0), overflow: Overflow::clip(), ..default() },
            BackgroundColor(if on { paint(a, 1.0) } else { paint(GLASS, PANEL) }),
            BorderColor::all(if item.marked { paint(if on { INK } else { a }, 1.0) } else { Color::NONE }),
        ))
        .with_children(|c| {
            c.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(8.0), ..default() }).with_children(|r| {
                if let Some(color) = item.color {
                    r.spawn((Node { border_radius: BorderRadius::MAX, width: Val::Px(14.0), height: Val::Px(14.0), border: UiRect::all(Val::Px(1.0)), flex_shrink: 0.0, ..default() }, BackgroundColor(paint(color, 1.0)), BorderColor::all(paint(ink, 0.8))));
                }
                r.spawn((Node { flex_grow: 1.0, ..default() }, text(faces, item.label.clone(), 16.0, ink, false)));
                r.spawn(text(faces, item.tag.clone(), NOTE_PIXELS, if on { Vec3::ZERO } else { a.lerp(INK, 0.4) }, false));
            });
            if !item.value.is_empty() {
                c.spawn(text(faces, item.value.clone(), NOTE_PIXELS, soft, false));
            }
        });
}

/// A page of buttons, big enough to take in at a glance.
fn lessons<A>(body: &mut ChildSpawnerCommands, faces: &Faces, view: &View<A>) {
    body.spawn((Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), width: Val::Percent(100.0), ..default() },)).with_children(|list| {
        for (button, what, more) in &view.caps {
            list.spawn((Node { border_radius: BorderRadius::all(Val::Px(9.0)), height: Val::Px(if view.caps.len() > 8 { 43.0 } else { 52.0 }), align_items: AlignItems::Center, column_gap: Val::Px(20.0), padding: UiRect::horizontal(Val::Px(14.0)), ..default() }, BackgroundColor(paint(GLASS, PANEL)))).with_children(|r| {
                r.spawn(Node { width: Val::Px(210.0), flex_shrink: 0.0, justify_content: JustifyContent::Center, ..default() }).with_children(|c| {
                    c.spawn((Node { border_radius: BorderRadius::all(Val::Px(8.0)), height: Val::Px(34.0), min_width: Val::Px(40.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, padding: UiRect::horizontal(Val::Px(12.0)), border: UiRect::bottom(Val::Px(4.0)), ..default() }, BackgroundColor(paint(INK, 0.95)), BorderColor::all(paint(INK * 0.45, 1.0)))).with_child(text(faces, button.clone(), 17.0, Vec3::splat(0.01), false));
                });
                r.spawn(Node { width: Val::Px(230.0), flex_shrink: 0.0, ..default() }).with_child(text(faces, what.clone(), 21.0, view.accent.lerp(INK, 0.5), true));
                r.spawn(text(faces, more.clone(), 15.0, INK, false));
            });
        }
    });
}

pub fn words(to: &mut ChildSpawnerCommands, faces: &Faces, l: &Line) {
    if let Some(picture) = &l.image {
        to.spawn((ImageNode::new(picture.clone()), Node { width: Val::Px(l.size), height: Val::Px(l.size), align_self: AlignSelf::Center, ..default() }));
    } else if let Some(k) = l.bar {
        to.spawn((Node { border_radius: BorderRadius::all(Val::Px(5.0)), width: Val::Percent(100.0), height: Val::Px(10.0), margin: UiRect::vertical(Val::Px(3.0)), ..default() }, BackgroundColor(paint(INK, 0.12)))).with_child((Node { border_radius: BorderRadius::all(Val::Px(5.0)), width: Val::Percent(k * 100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(paint(l.color, 1.0))));
    } else if l.text.is_empty() && l.right.is_empty() {
        to.spawn(Node { height: Val::Px(l.size), ..default() });
    } else if l.right.is_empty() {
        to.spawn(text(faces, l.text.clone(), l.size, l.color, l.loud));
    } else {
        to.spawn(Node { justify_content: JustifyContent::SpaceBetween, column_gap: Val::Px(12.0), ..default() }).with_children(|r| {
            r.spawn(text(faces, l.text.clone(), l.size, l.color, l.loud));
            r.spawn(text(faces, l.right.clone(), l.size, l.color, l.loud));
        });
    }
}

fn row<A>(list: &mut ChildSpawnerCommands, faces: &Faces, item: &Item<A>, i: usize, on: bool, a: Vec3) {
    let ink = if on { Vec3::ZERO } else if item.locked { DIM } else { INK };
    list.spawn((
        Choice(i),
        Button,
        Node { border_radius: BorderRadius::all(Val::Px(7.0)), height: Val::Px(39.0), align_items: AlignItems::Center, padding: UiRect { left: Val::Px(if on { 22.0 } else { 14.0 }), right: Val::Px(14.0), ..default() }, column_gap: Val::Px(12.0), ..default() },
        BackgroundColor(if on { paint(a, 1.0) } else { paint(GLASS, PANEL) }),
    ))
    .with_children(|r| {
        if let Some(c) = item.color {
            r.spawn((Node { border_radius: BorderRadius::MAX, width: Val::Px(18.0), height: Val::Px(18.0), border: UiRect::all(Val::Px(2.0)), flex_shrink: 0.0, ..default() }, BackgroundColor(paint(c, 1.0)), BorderColor::all(paint(if on { Vec3::ZERO } else { INK }, 0.8))));
        }
        r.spawn((Node { flex_grow: 1.0, ..default() }, text(faces, item.label.clone(), 18.0, ink, false)));
        if item.turns {
            // Less, how much, more: each to be pressed.
            let shade = if on { paint(Vec3::ZERO, 0.22) } else { paint(INK, 0.10) };
            let value = if on { Vec3::ZERO } else { a.lerp(INK, 0.4) };
            let arrow = |r: &mut ChildSpawnerCommands, by: i32| {
                r.spawn((Press::Step(i, by), Button, Node { border_radius: BorderRadius::all(Val::Px(6.0)), width: Val::Px(34.0), height: Val::Px(37.0), flex_shrink: 0.0, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }, BackgroundColor(shade)))
                    .with_child(text(faces, if by < 0 { "<" } else { ">" }, 17.0, value, false));
            };
            r.spawn(Node { column_gap: Val::Px(6.0), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
                arrow(r, -1);
                if let Some(k) = item.along {
                    r.spawn((Press::Slide(i), Button, RelativeCursorPosition::default(), Node { width: Val::Px(110.0), height: Val::Px(39.0), align_items: AlignItems::Center, ..default() })).with_children(|s| {
                        s.spawn((Node { border_radius: BorderRadius::MAX, width: Val::Percent(100.0), height: Val::Px(9.0), ..default() }, BackgroundColor(shade))).with_child((Node { border_radius: BorderRadius::MAX, width: Val::Percent(k * 100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(paint(value, 1.0))));
                    });
                }
                r.spawn(Node { min_width: Val::Px(if item.along.is_some() { 70.0 } else { 92.0 }), justify_content: JustifyContent::Center, ..default() }).with_child(text(faces, item.value.clone(), 16.0, value, false));
                arrow(r, 1);
            });
        } else if !item.value.is_empty() {
            r.spawn(text(faces, item.value.clone(), 17.0, if on { Vec3::ZERO } else { a.lerp(INK, 0.4) }, false));
        }
    });
}

fn cell<A>(grid: &mut ChildSpawnerCommands, faces: &Faces, item: &Item<A>, i: usize, on: bool, a: Vec3, shape: Shape, size: Vec2) {
    let node = Node { width: Val::Px(size.x), height: Val::Px(size.y), border: UiRect::all(Val::Px(3.0)), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    match shape {
        Shape::Cards(_) => {
            let ink = if on { Vec3::ZERO } else if item.locked { DIM } else { INK };
            grid.spawn((
                Choice(i),
                Button,
                Node { border_radius: BorderRadius::all(Val::Px(8.0)), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexStart, padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)), row_gap: Val::Px(4.0), ..node },
                BackgroundColor(if on { paint(a, 1.0) } else { paint(GLASS, PANEL) }),
                BorderColor::all(if item.marked { paint(a, 1.0) } else { Color::NONE }),
            ))
            .with_children(|c| {
                c.spawn(text(faces, item.label.clone(), 15.0, ink, false));
                c.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                    if let Some(color) = item.color {
                        r.spawn((Node { border_radius: BorderRadius::MAX, width: Val::Px(15.0), height: Val::Px(15.0), ..default() }, BackgroundColor(paint(color, 1.0))));
                    }
                    r.spawn(text(faces, item.value.clone(), 14.0, if on { Vec3::ZERO } else { DIM.lerp(INK, 0.3) }, false));
                });
            });
        }
        Shape::Swatches(_) => {
            grid.spawn((Choice(i), Button, Node { border_radius: BorderRadius::all(Val::Px(12.0)), ..node }, BackgroundColor(paint(GLASS, if on { 0.9 } else { PANEL })), BorderColor::all(if on { paint(INK, 1.0) } else if item.marked { paint(a, 1.0) } else { Color::NONE }))).with_children(|c| {
                if item.locked {
                    c.spawn(text(faces, "?", 26.0, DIM, true));
                } else {
                    c.spawn((Node { border_radius: BorderRadius::MAX, width: Val::Px(40.0), height: Val::Px(40.0), border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(paint(item.color.unwrap_or(INK), 1.0)), BorderColor::all(paint(INK, 0.85))));
                }
            });
        }
        _ => {
            grid.spawn((Choice(i), Button, Node { border_radius: BorderRadius::all(Val::Px(7.0)), ..node }, BackgroundColor(if on { paint(a, 1.0) } else { paint(GLASS, PANEL) }), BorderColor::all(Color::NONE))).with_child(text(faces, item.label.clone(), if item.label.len() > 1 { 13.0 } else { 20.0 }, if on { Vec3::ZERO } else { INK }, false));
        }
    }
}

/// Where the cursor goes from here: (across, down) steps, wrapping in a list.
pub fn walk(shape: Shape, count: usize, cursor: usize, x: i32, y: i32) -> usize {
    if count == 0 {
        return 0;
    }
    let n = shape.across() as i32;
    let (count, cursor) = (count as i32, cursor as i32);
    if n == 1 {
        return (cursor + y).rem_euclid(count) as usize;
    }
    let rows = (count + n - 1) / n;
    let (mut c, mut r) = (cursor % n, cursor / n);
    r = (r + y).rem_euclid(rows);
    let width = if r == rows - 1 { count - r * n } else { n };
    c = if x == 0 { c.min(width - 1) } else { (c + x).rem_euclid(width) };
    (r * n + c) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lists_scroll_for_keys_and_stay_put_for_the_mouse() {
        assert_eq!(first(0, 0, 20, false), 0);
        assert_eq!(first(0, 9, 20, false), 0);
        assert_eq!(first(0, 10, 20, false), 1);
        assert_eq!(first(0, 19, 20, false), 20 - SHOWN);
        assert_eq!(first(5, 5, 20, false), 4);
        assert_eq!(first(5, 15, 20, true), 5);
        assert_eq!(first(9, 3, 4, true), 0);
    }

    #[test]
    fn everything_written_can_be_read_over_the_brightest_sky() {
        use oz_core::legible::{LEAST_PIXELS, WRITING, contrast_on_glass};
        for ink in [INK, DIM] {
            let found = contrast_on_glass(ink, GLASS, PANEL);
            assert!(found >= WRITING, "{ink}: {found:.1}");
        }
        const { assert!(NOTE_PIXELS >= LEAST_PIXELS) };
    }

    #[test]
    fn the_cursor_always_lands_on_something() {
        for shape in [Shape::List, Shape::Cards(3), Shape::Keys(10)] {
            for count in 1..25 {
                for cursor in 0..count {
                    for (x, y) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        assert!(walk(shape, count, cursor, x, y) < count);
                    }
                }
            }
        }
        // A list of three beside two teams of two, one card for those who look on, and a band below.
        let mut v = View::new("", INK);
        v.items = (0..10).map(|i| Item::new("", i).mark(i == 5)).collect();
        v.board = [2, 2, 1, 2].map(|cards| Column { title: String::new(), note: String::new(), color: INK, cards }).to_vec();
        assert_eq!(v.listed(), 3);
        assert_eq!((v.walk(0, 1, 0), v.walk(0, 0, -1), v.walk(2, 0, 1)), (5, 2, 0), "to mine; round the list");
        assert_eq!((v.walk(5, -1, 0), v.walk(3, -1, 0), v.walk(6, 1, 0), v.walk(7, 1, 0)), (3, 0, 7, 7), "across, and back to the list");
        assert_eq!((v.walk(4, 0, 1), v.walk(8, 0, -1), v.walk(9, 0, 1), v.walk(6, 0, 1)), (8, 4, 9, 8), "down to the next band and up again");
        for i in 0..10 {
            for (x, y) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                assert!(v.walk(i, x, y) < 10);
            }
        }
        assert_eq!(walk(Shape::Cards(3), 7, 6, 0, 1), 0);
        assert_eq!(walk(Shape::Cards(3), 7, 5, 0, 1), 6);
    }
}
