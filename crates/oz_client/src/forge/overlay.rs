//! What a builder sees over the picture: the map's name and budget, what the buttons do right
//! now, what is looked at, and what the game has to say.

use super::{Editor, SNAPS};
use crate::{
    bindings::Action,
    hud::Notices,
    input::Controls,
    settings::Settings,
    ui::{self, Screen},
};
use bevy::prelude::*;
use oz_core::forge::{BUDGET, ForgeObject, NEUTRAL, Role};
use oz_sim::{
    forge::{Forged, form},
    prelude::*,
};

const BAR: f32 = 220.0;

#[derive(Component, Clone, Copy, PartialEq)]
pub enum Line {
    Root,
    Name,
    Spent,
    Fill,
    /// Under the middle of the picture: what is looked at or held.
    At,
    Keys,
    Notice,
    /// Who else is building.
    With,
}

fn text(size: f32, color: Color) -> impl Bundle {
    (Text::new(""), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(color), TextShadow::default(), TextLayout::justify(Justify::Center))
}

pub fn spawn(mut commands: Commands) {
    let across = |top: Val, bottom: Val| Node { position_type: PositionType::Absolute, top, bottom, width: Val::Percent(100.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(5.0), ..default() };
    let full = Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() };
    commands.spawn((MatchEntity, Line::Root, full, GlobalZIndex(crate::layers::HUD), Visibility::Hidden)).with_children(|root| {
        root.spawn(across(Val::Px(14.0), Val::Auto)).with_children(|top| {
            top.spawn((Line::Name, text(22.0, ui::TEXT)));
            top.spawn((Node { width: Val::Px(BAR), height: Val::Px(7.0), border: UiRect::all(Val::Px(1.0)), ..default() }, BackgroundColor(Color::srgba(0.1, 0.14, 0.17, 0.75)), BorderColor::all(Color::srgba(0.8, 0.85, 0.85, 0.5))))
                .with_child((Line::Fill, Node { height: Val::Percent(100.0), width: Val::Px(0.0), ..default() }, BackgroundColor(ui::ACCENT)));
            top.spawn((Line::Spent, text(13.0, ui::TEXT)));
            top.spawn((Line::With, text(13.0, ui::ACCENT)));
        });
        root.spawn(across(Val::Percent(21.0), Val::Auto)).with_child((Line::Notice, text(19.0, ui::ACCENT)));
        root.spawn(across(Val::Percent(54.0), Val::Auto)).with_child((Line::At, text(15.0, ui::TEXT)));
        root.spawn(across(Val::Auto, Val::Px(14.0))).with_children(|bottom| {
            bottom.spawn((Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)), max_width: Val::Percent(94.0), ..default() }, BackgroundColor(Color::srgba(0.02, 0.04, 0.06, 0.6)))).with_child((Line::Keys, text(14.0, ui::TEXT)));
        });
        // A dot to aim with.
        root.spawn((Node { position_type: PositionType::Absolute, left: Val::Percent(50.0), top: Val::Percent(50.0), width: Val::Px(5.0), height: Val::Px(5.0), margin: UiRect::new(Val::Px(-2.5), Val::ZERO, Val::Px(-2.5), Val::ZERO), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.8))));
    });
}

/// What an object is and how it is set, in one line.
pub fn describe(object: &ForgeObject, content: &Content) -> String {
    let Some(prop) = object.prop() else { return String::new() };
    let mut out = prop.name.to_string();
    if prop.role.has_team() {
        out += match object.team {
            0 => "  -  TEAL",
            1 => "  -  CORAL",
            _ => "  -  ANY TEAM",
        };
    }
    match prop.role {
        Role::Teleporter => out += &format!("  -  CHANNEL {}", object.channel),
        Role::Checkpoint => out += &format!("  -  GATE {}", object.channel + 1),
        Role::Weapon => out += &format!("  -  {}", super::menus::gives(object, content)),
        _ => {}
    }
    debug_assert!(object.team <= NEUTRAL);
    out
}

/// "[KEY] WHAT IT DOES", a row of them.
fn row(keys: &[(String, &str)]) -> String {
    keys.iter().map(|(key, what)| format!("[{key}] {what}")).collect::<Vec<_>>().join("   ")
}

fn keys(controls: &Controls, settings: &Settings, editor: &Editor, flying: bool) -> String {
    let bound = |action| settings.bindings.label(action);
    let pad = |button| controls.pad(button);
    use GamepadButton as B;
    if !flying {
        return if controls.gamepad { row(&[(pad(B::North), "FLY AND BUILD"), (pad(B::Start), "MAP MENU")]) } else { row(&[("V".into(), "FLY AND BUILD"), ("ESC".into(), "MAP MENU")]) };
    }
    let (take, drop, props, copy, delete, turn, reach) = if controls.gamepad {
        (pad(B::RightTrigger2), pad(B::LeftTrigger2), pad(B::West), pad(B::LeftTrigger), pad(B::RightTrigger), "D-PAD LEFT / RIGHT".to_string(), "D-PAD UP / DOWN".to_string())
    } else {
        (bound(Action::Fire), bound(Action::Aim), bound(Action::Interact), bound(Action::Reload), bound(Action::Gear), format!("{} / {}", bound(Action::Cover), bound(Action::Melee)), "WHEEL".to_string())
    };
    if !editor.idle() {
        return row(&[(take, "PLACE"), (drop, "PUT IT BACK"), (turn, "TURN"), (reach, "FARTHER / NEARER"), (delete, "DELETE")]);
    }
    let (mark, undo, walk, map) = if controls.gamepad { ("BACK".to_string(), pad(B::RightThumb), pad(B::North), pad(B::Start)) } else { (bound(Action::ScopeZoom), "Z".into(), "V".into(), "ESC".into()) };
    if editor.looked.is_some() || !editor.marked.is_empty() {
        let many = !editor.marked.is_empty();
        return row(&[(take, if many { "MOVE ALL" } else { "MOVE" }), (copy, "COPY"), (delete, "DELETE"), (drop, "SETTINGS"), (turn, "TURN"), (mark, "MARK"), (undo, "UNDO")]);
    }
    row(&[(props, "PROPS"), (take, "ONE MORE"), (undo, "UNDO"), (walk, "WALK"), (map, "MAP MENU")])
}

#[allow(clippy::too_many_arguments)]
pub fn update(
    screen: Res<Screen>,
    forged: Res<Forged>,
    editor: Res<Editor>,
    controls: Res<Controls>,
    settings: Res<Settings>,
    content: Res<Content>,
    state: Res<MatchState>,
    (notices, link): (Res<Notices>, Res<NetLink>),
    players: Query<&Player, With<LocalPlayer>>,
    mut lines: Query<(&Line, Option<&mut Text>, Option<&mut TextColor>, Option<&mut Node>, Option<&mut Visibility>)>,
) {
    let spent = forged.map.spent();
    let share = spent as f32 / BUDGET as f32;
    let flying = players.single().is_ok_and(|p| p.form == form::WARDEN);
    let me = players.single().map_or(255, |p| p.id);
    let at = if !flying {
        String::new()
    } else if !editor.idle() {
        let ghosts = editor.ghosts();
        let what = match &ghosts[..] {
            [one] => describe(one, &content),
            many => format!("{} OBJECTS", many.len()),
        };
        let p = ghosts.first().map_or(Vec3::ZERO, ForgeObject::position);
        if editor.fits { format!("{what}\n{:.2}   {:.2}   {:.2}     GRID {} M", p.x, p.y, p.z, SNAPS[editor.snap]) } else { format!("{what}\nDOES NOT FIT: THE BUDGET IS SPENT OR IT IS OFF THE MAP") }
    } else {
        let looked = editor.looked.and_then(|id| forged.map.get(id)).map_or(String::new(), |o| describe(o, &content));
        if editor.marked.is_empty() { looked } else { format!("{looked}\n{} MARKED", editor.marked.len()) }
    };
    for (line, words, tint, node, visibility) in &mut lines {
        let wanted = match line {
            Line::Root => {
                let on = matches!(*screen, Screen::None | Screen::Chat);
                if let Some(mut visibility) = visibility {
                    visibility.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
                }
                continue;
            }
            Line::Fill => {
                if let Some(mut node) = node {
                    let width = Val::Px(((BAR - 2.0) * share.min(1.0)).round());
                    if node.width != width {
                        node.width = width;
                    }
                }
                continue;
            }
            Line::Name => format!("{}{}", forged.map.name, if editor.unsaved { "  *" } else { "" }),
            Line::Spent => format!("{} OBJECTS    BUDGET {spent} / {BUDGET}", forged.map.objects.len()),
            Line::At => at.clone(),
            Line::Keys => keys(&controls, &settings, &editor, flying),
            Line::Notice => notices.text(),
            Line::With => {
                let others: Vec<&str> = state.roster.iter().filter(|r| r.id != me && !r.bot).map(|r| r.name.as_str()).collect();
                let code = crate::lobby::lobby_code(&link).map_or(String::new(), |c| format!("CODE {}", oz_net::rendezvous::pretty_code(&c)));
                match (others.is_empty(), code.is_empty()) {
                    (true, _) => code,
                    (false, true) => format!("BUILDING WITH {}", others.join(", ")),
                    (false, false) => format!("{code}    BUILDING WITH {}", others.join(", ")),
                }
            }
        };
        if let Some(mut words) = words
            && words.0 != wanted
        {
            words.0 = wanted;
        }
        if let (Line::At, Some(mut tint)) = (line, tint) {
            tint.set_if_neq(TextColor(if editor.idle() || editor.fits { ui::TEXT } else { ui::WARN }));
        }
    }
}
