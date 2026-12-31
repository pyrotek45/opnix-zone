//! The few pieces every panel is made of: plates, writing, keycaps and buttons that carry an `Act`.

use crate::game::Act;
use bevy::{prelude::*, ui::FocusPolicy};

pub const PLATE: Color = Color::srgb(0.98, 0.97, 0.94);
pub const INK: Color = Color::srgb(0.12, 0.14, 0.18);
pub const SOFT: Color = Color::srgb(0.34, 0.37, 0.42);
pub const YELLOW: Color = Color::srgb(1.0, 0.80, 0.12);
pub const RED: Color = Color::srgb(0.72, 0.13, 0.10);
pub const GREEN: Color = Color::srgb(0.07, 0.43, 0.19);
pub const DIM: Color = Color::srgb(0.88, 0.87, 0.83);
pub const GOLD: Color = Color::srgb(0.54, 0.34, 0.0);
pub const NONE: Color = Color::NONE;

/// Something to press.
#[derive(Component)]
#[require(Node, Interaction, FocusPolicy::Block)]
pub struct Button;

/// What pressing this does.
#[derive(Component, Clone)]
pub struct Does(pub Act);

/// The colour to go back to when the pointer leaves.
#[derive(Component)]
pub struct Rest(pub Color);

pub struct Pen<'a, 'w> {
    pub c: &'a mut ChildSpawnerCommands<'w>,
}

pub fn pad(x: f32, y: f32) -> UiRect {
    UiRect::axes(Val::Px(x), Val::Px(y))
}

/// Things one under another.
pub fn column(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(gap), ..default() }
}

pub fn row(gap: f32) -> Node {
    Node { align_items: AlignItems::Center, column_gap: Val::Px(gap), ..default() }
}

pub fn wrap(gap: f32) -> Node {
    Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(gap), row_gap: Val::Px(gap), ..default() }
}

pub fn padded(node: Node, x: f32, y: f32) -> Node {
    Node { padding: pad(x, y), ..node }
}

impl Pen<'_, '_> {
    pub fn text(&mut self, say: impl Into<String>, size: f32, colour: Color) -> EntityCommands<'_> {
        // `font::install` put our typeface where the default one lives.
        self.c.spawn((Text::new(say), TextFont::from_font_size(size), TextColor(colour)))
    }

    /// Writing that turns to a new line at this width.
    pub fn lines(&mut self, say: impl Into<String>, size: f32, colour: Color, wide: f32) {
        self.text(say, size, colour).insert(Node { max_width: px(wide), ..default() });
    }

    /// A box with things inside.
    pub fn node<'x>(&'x mut self, node: Node, look: impl Bundle, inside: impl FnOnce(&mut Pen)) -> EntityCommands<'x> {
        let mut e = self.c.spawn((node, look));
        e.with_children(|c| inside(&mut Pen { c }));
        e
    }

    pub fn plate<'x>(&'x mut self, node: Node, colour: Color, inside: impl FnOnce(&mut Pen)) -> EntityCommands<'x> {
        // `Interaction` lets the game know the pointer is on a panel and not on the bench behind.
        self.node(Node { border_radius: BorderRadius::all(px(10.0)), ..node }, (Interaction::None, BackgroundColor(colour), BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.35), px(0.0), px(4.0), px(0.0), px(8.0))), inside)
    }

    pub fn row(&mut self, gap: f32, inside: impl FnOnce(&mut Pen)) {
        self.node(row(gap), (), inside);
    }

    pub fn cap(&mut self, name: &str) -> EntityCommands<'_> {
        let node = Node { min_width: px(34.0), height: px(34.0), padding: pad(8.0, 0.0), border: UiRect { left: px(2.0), right: px(2.0), top: px(2.0), bottom: px(5.0) }, align_items: AlignItems::Center, justify_content: JustifyContent::Center, border_radius: BorderRadius::all(px(7.0)), ..default() };
        self.node(node, (BackgroundColor(Color::WHITE), BorderColor::all(SOFT)), |p| { p.text(name, 17.0, INK); })
    }

    pub fn hint(&mut self, caps: &[&str], what: &str) {
        self.row(5.0, |p| {
            for c in caps { p.cap(c); }
            p.text(what, 17.0, INK).insert(Node { margin: UiRect { left: px(3.0), right: px(8.0), ..default() }, ..default() });
        });
    }

    /// Anything can be a button.
    pub fn button<'x>(&'x mut self, act: Act, node: Node, colour: Color, inside: impl FnOnce(&mut Pen)) -> EntityCommands<'x> {
        self.node(Node { border_radius: BorderRadius::all(px(8.0)), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..node }, (Button, Does(act), Rest(colour), BackgroundColor(colour)), inside)
    }

    /// The usual kind: a word on a coloured key. Dark words on light keys, light on dark.
    pub fn press(&mut self, act: Act, word: &str, colour: Color) -> EntityCommands<'_> {
        let l = colour.to_srgba();
        let ink = if colour.alpha() < 0.1 || l.red * 0.35 + l.green * 0.5 + l.blue * 0.15 > 0.5 { INK } else { Color::WHITE };
        self.button(act, Node { padding: pad(14.0, 8.0), min_height: px(38.0), ..default() }, colour, |p| { p.text(word, 18.0, ink); })
    }
}

pub fn lit(on: bool) -> Color {
    if on { YELLOW } else { DIM }
}

/// Buttons change under the pointer and get an edge, so that the one picked is clear from afar.
pub fn glow(game: Res<crate::game::Game>, mut all: Query<(&Interaction, &Rest, &mut BackgroundColor, Option<&mut Outline>), Changed<Interaction>>) {
    for (i, rest, mut bg, edge) in &mut all {
        if let Some(mut e) = edge {
            let on = *i != Interaction::None;
            (e.width, e.offset) = (px(if on { 3.0 } else { 2.0 }), px(if on { -3.0 } else { -2.0 }));
            e.color = if on || game.settings.contrast { INK } else { Color::NONE };
        }
        bg.0 = match i {
            Interaction::None => rest.0,
            _ if rest.0.alpha() < 0.1 => Color::srgba(0.0, 0.0, 0.0, 0.10),
            Interaction::Hovered => rest.0.mix(&Color::WHITE, 0.35),
            Interaction::Pressed => rest.0.mix(&Color::BLACK, 0.2),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oz_core::legible::{WRITING, contrast};

    #[test]
    fn everything_written_can_be_read() {
        let of = |c: Color| c.to_srgba().to_vec3();
        for (name, ink) in [("INK", INK), ("SOFT", SOFT), ("RED", RED), ("GREEN", GREEN), ("GOLD", GOLD)] {
            for (ground, paper) in [("PLATE", PLATE), ("DIM", DIM)] {
                let found = contrast(of(ink), of(paper));
                assert!(found >= WRITING, "{name} on {ground}: {found:.1}");
            }
        }
        // White words on the dark keys, dark ones on the yellow.
        for (ink, key) in [(Color::WHITE, GREEN), (Color::WHITE, RED), (INK, YELLOW)] {
            assert!(contrast(of(ink), of(key)) >= WRITING);
        }
    }
}
