//! The look every shop and upgrade menu shares: one window with a header band (what this is,
//! a line under it, your money on the right), optional tabs, and a list of full-width rows,
//! each reading name and what it does on the left, its level as pips, and the price on the
//! right. No boxes inside boxes: rows are separated by hairlines and light up when focused.

use crate::ui::{self, Act, Order};
use bevy::prelude::*;

pub const GOLD: Color = Color::srgb(1.0, 0.82, 0.25);
const SHEET: Color = Color::srgba(0.02, 0.04, 0.06, 0.97);
const BAND: Color = Color::srgba(0.05, 0.10, 0.13, 1.0);
const EDGE: Color = Color::srgb(0.30, 0.40, 0.42);
const PIP_ON: Color = Color::srgb(0.45, 0.88, 0.95);
const PIP_OFF: Color = Color::srgba(0.45, 0.88, 0.95, 0.18);
const SHORT: Color = Color::srgba(1.0, 0.45, 0.36, 0.8);

/// What the right-hand column of a row says.
pub enum Price {
    /// A price: gold when you can afford it, red when you can't.
    Cost { amount: u32, unit: &'static str, afford: bool },
    /// A word instead (OWNED, EQUIPPED, MAXED...).
    Tag(String, Color),
}

impl Price {
    pub fn cost(amount: u32, unit: &'static str, wallet: u32) -> Self {
        Price::Cost { amount, unit, afford: amount <= wallet }
    }

    fn shown(&self) -> (String, Color) {
        match self {
            Price::Cost { amount, unit, afford } => (if *unit == "$" { format!("${amount}") } else { format!("{amount} {unit}") }, if *afford { GOLD } else { SHORT }),
            Price::Tag(text, color) => (text.clone(), *color),
        }
    }
}

/// One row of a list.
pub struct Item {
    pub name: String,
    /// A dim word on the same line as the name (a class, a cooldown).
    pub tag: String,
    /// What it does, under the name. Empty for a one-line row.
    pub detail: String,
    /// Level pips: (have, out of).
    pub level: Option<(u8, u8)>,
    pub price: Price,
    pub act: Act,
}

impl Item {
    pub fn new(name: impl Into<String>, price: Price, act: Act) -> Self {
        Item { name: name.into(), tag: String::new(), detail: String::new(), level: None, price, act }
    }

    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = tag.into();
        self
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    pub fn level(mut self, have: u8, of: u8) -> Self {
        self.level = Some((have, of));
        self
    }
}

/// The window: a dimmed screen, one sheet `width` wide with the header band, and `body`
/// filling it.
pub fn window(commands: &mut Commands, width: f32, title: &str, subtitle: &str, wallet: &str, body: impl FnOnce(&mut ChildSpawnerCommands)) {
    ui::root(commands, 0.82).with_children(|root| {
        root.spawn((
            Node { width: Val::Px(width), max_width: Val::Percent(97.0), max_height: Val::Percent(97.0), flex_direction: FlexDirection::Column, border: UiRect::all(Val::Px(2.0)), ..default() },
            BackgroundColor(SHEET),
            BorderColor(EDGE),
        ))
        .with_children(|sheet| {
            sheet.spawn((Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)), ..default() }, BackgroundColor(BAND))).with_children(|band| {
                band.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), ..default() }).with_children(|left| {
                    ui::label(left, title, 26.0, ui::TEXT);
                    if !subtitle.is_empty() {
                        ui::label(left, subtitle, 13.0, ui::DIM);
                    }
                });
                ui::label(band, wallet, 26.0, GOLD);
            });
            sheet.spawn(Node { flex_direction: FlexDirection::Column, padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)), row_gap: Val::Px(2.0), ..default() }).with_children(body);
        });
    });
}

/// Tabs across the top of the body: `act(i)` switches to tab `i`.
pub fn tabs(parent: &mut ChildSpawnerCommands, order: &mut Order, names: &[&str], active: usize, act: impl Fn(usize) -> Act) {
    parent.spawn(Node { column_gap: Val::Px(4.0), margin: UiRect::bottom(Val::Px(6.0)), ..default() }).with_children(|strip| {
        for (i, name) in names.iter().enumerate() {
            let on = i == active;
            ui::flat_button(strip, order, act(i), Val::Auto, |tab| {
                tab.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), align_items: AlignItems::Center, ..default() }).with_children(|col| {
                    ui::label(col, *name, 16.0, if on { ui::ACCENT } else { ui::DIM });
                    col.spawn((Node { width: Val::Percent(100.0), height: Val::Px(3.0), ..default() }, BackgroundColor(if on { ui::ACCENT } else { Color::NONE })));
                });
            });
        }
    });
}

/// A small heading inside the list.
pub fn section(parent: &mut ChildSpawnerCommands, title: impl Into<String>) {
    parent.spawn((Node { margin: UiRect::new(Val::Px(4.0), Val::Px(0.0), Val::Px(8.0), Val::Px(2.0)), ..default() }, Text::new(title), TextFont { font_size: 13.0, ..default() }, TextColor(ui::ACCENT)));
}

/// A list row.
pub fn row(parent: &mut ChildSpawnerCommands, order: &mut Order, item: Item) {
    ui::list_row(parent, order, item.act.clone(), |row| item_cells(row, &item, 130.0));
}

/// A plain line of text under the list (a hint, a status).
pub fn note(parent: &mut ChildSpawnerCommands, text: impl Into<String>, color: Color) {
    parent.spawn((Node { margin: UiRect::top(Val::Px(6.0)), ..default() }, Text::new(text), TextFont { font_size: 14.0, ..default() }, TextColor(color)));
}

fn item_cells(row: &mut ChildSpawnerCommands, item: &Item, price_width: f32) {
    row.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, row_gap: Val::Px(1.0), ..default() }).with_children(|text| {
        text.spawn(Node { column_gap: Val::Px(10.0), align_items: AlignItems::Baseline, ..default() }).with_children(|line| {
            ui::label(line, item.name.clone(), 17.0, ui::TEXT);
            if !item.tag.is_empty() {
                ui::label(line, item.tag.clone(), 13.0, ui::DIM);
            }
        });
        if !item.detail.is_empty() {
            ui::label(text, item.detail.clone(), 13.0, ui::DIM);
        }
    });
    if let Some((have, of)) = item.level {
        pips(row, have, of);
    }
    let (text, color) = item.price.shown();
    row.spawn((Node { width: Val::Px(price_width), justify_content: JustifyContent::End, ..default() }, Text::new(text), TextFont { font_size: 18.0, ..default() }, TextColor(color), TextLayout::new_with_justify(JustifyText::Right)));
}

/// Level pips: filled up to `have`, out of `of`.
pub fn pips(parent: &mut ChildSpawnerCommands, have: u8, of: u8) {
    parent.spawn(Node { column_gap: Val::Px(3.0), ..default() }).with_children(|pips| {
        for i in 0..of {
            pips.spawn((Node { width: Val::Px(9.0), height: Val::Px(9.0), ..default() }, BackgroundColor(if i < have { PIP_ON } else { PIP_OFF })));
        }
    });
}

/// A row that is not one button but a label with a few choices on the right (+1 / +5).
pub fn choice_row(parent: &mut ChildSpawnerCommands, order: &mut Order, name: &str, detail: &str, level: Option<(u8, u8)>, choices: Vec<(String, Price, Act)>) {
    parent
        .spawn((Node { width: Val::Percent(100.0), padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)), border: UiRect::bottom(Val::Px(1.0)), align_items: AlignItems::Center, column_gap: Val::Px(10.0), ..default() }, BorderColor(Color::srgba(0.30, 0.40, 0.42, 0.25))))
        .with_children(|row| {
            row.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, row_gap: Val::Px(1.0), ..default() }).with_children(|text| {
                ui::label(text, name, 17.0, ui::TEXT);
                if !detail.is_empty() {
                    ui::label(text, detail, 13.0, ui::DIM);
                }
            });
            if let Some((have, of)) = level {
                pips(row, have, of);
            }
            for (label, price, act) in choices {
                let (text, color) = price.shown();
                ui::flat_button(row, order, act, Val::Px(150.0), |button| {
                    button.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::End, width: Val::Percent(100.0), ..default() }).with_children(|col| {
                        ui::label(col, label, 13.0, ui::DIM);
                        ui::label(col, text, 17.0, color);
                    });
                });
            }
        });
}
