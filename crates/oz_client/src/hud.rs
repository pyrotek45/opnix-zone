//! The heads-up display, drawn as shapes rather than sentences.
//!
//! Health and beacon integrity are segmented bars, ammunition is a row of
//! rounds, the day/night cycle is a sun sliding along a track, hostiles and
//! team scores are bars, and a radar shows what is around you. Numbers only
//! appear where a count genuinely matters. Every element is a plain coloured
//! rectangle, updated only when its value changes.

use crate::{
    ClientSet,
    input::Controls,
    stations::{Nearby, Placement},
    ui::{self, Screen},
    view::ViewState,
};
use bevy::{
    asset::RenderAssetUsages,
    ecs::hierarchy::ChildSpawnerCommands,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use oz_core::arsenal::resolve;
use oz_sim::prelude::*;

const HEALTH_SEGMENTS: u8 = 10;
const BEACON_SEGMENTS: u8 = 20;
const AMMO_PIPS: u8 = 30;
const SLOTS: u8 = 8;
const GEAR_PIPS: u8 = 4;
const BLIPS: u8 = 40;
pub(crate) const RADAR: f32 = 190.0;
pub(crate) const RADAR_RANGE: f32 = 60.0;

struct RadarContact {
    offset: Vec2,
    color: Color,
    diameter: f32,
    round: bool,
}
const TRACK: f32 = 260.0;
const SCORE_TRACK: f32 = 190.0;
const RELOAD_TRACK: f32 = 144.0;

const OFF: Color = Color::srgba(0.10, 0.14, 0.17, 0.75);
const FRAME: Color = Color::srgba(0.02, 0.04, 0.06, 0.82);
/// The HUD's panels, pips and text are drawn this much bigger than their nominal sizes.
const HUD_SIZE: f32 = 1.3;
const AMBER: Color = Color::srgb(1.0, 0.80, 0.40);
const RED: Color = Color::srgb(1.0, 0.33, 0.37);
const TEAL: Color = Color::srgb(0.25, 0.80, 0.82);
const CORAL: Color = Color::srgb(0.95, 0.52, 0.42);
const BLUE: Color = Color::srgb(0.31, 0.64, 1.0);
const GOLD: Color = Color::srgb(1.0, 0.82, 0.23);

fn team_colors(alternate: bool) -> [Color; 2] {
    if alternate { [BLUE, GOLD] } else { [TEAL, CORAL] }
}
const ORE: [Color; 3] = [Color::srgb(0.62, 0.65, 0.72), Color::srgb(0.90, 0.55, 0.30), Color::srgb(0.62, 0.97, 0.89)];

/// Messages shown mid-screen for a few seconds.
#[derive(Resource, Default)]
pub struct Notices(Vec<(String, f32)>);

impl Notices {
    pub fn push(&mut self, text: String) {
        self.0.retain(|(existing, _)| *existing != text);
        self.0.push((text, 5.0));
        if self.0.len() > 4 {
            self.0.remove(0);
        }
    }
}

/// One lamp in a bar, a pip, a radar blip or a crosshair tick.
#[derive(Component, Clone, Copy)]
enum Seg {
    Health(u8),
    Beacon(u8),
    Ammo(u8),
    Slot(u8),
    Gear(u8),
    Blip(u8),
    Tick(u8),
    /// One pixel of the hit marker X: (diagonal 0-3, pixel along it 0-2).
    Mark(u8, u8),
    /// The sun / moon marker riding the day track.
    Orb,
}

/// A bar whose width is a fraction of its track.
#[derive(Component, Clone, Copy)]
enum Fill {
    Phase,
    ScoreA,
    ScoreB,
    Reload,
}

#[derive(Component, Clone, Copy)]
enum Num {
    Health,
    Ammo,
    Reserve,
    Weapon,
    WeaponStatus,
    /// The other guns carried (the secondary, or the rest in Horde).
    Carry,
    /// Horde: the gun's upgrade level and its mods.
    Mods,
    /// The gear and how many are left.
    Gear,
    /// The perk (in Horde, every perk held).
    Perk,
    Reload,
    Credits,
    Ore(u8),
    Day,
    ScoreA,
    ScoreB,
    Notice,
    Prompt,
    Hint,
}

/// Groups that only exist in some modes.
#[derive(Component, Clone, Copy, PartialEq)]
enum Zone {
    Coop,
    Beacon,
    Versus,
    Reload,
}

#[derive(Component)]
struct HudRoot;

#[derive(Component)]
struct NetStats;

/// Full-screen scope mask, shown while aiming through magnified optics.
#[derive(Component)]
struct ScopeOverlay;

#[derive(Component)]
struct ScopeGlass;

#[derive(Component)]
struct ScopePower;

/// One limb of the little stance figure: 0 head, 1 body, 2 legs.
#[derive(Component, Clone, Copy)]
struct StanceLimb(u8);

#[derive(Resource)]
pub(crate) struct ScopeImages([Handle<Image>; 2]);

impl ScopeImages {
    pub(crate) fn image(&self, kind: u8) -> Handle<Image> {
        self.0[(kind.clamp(1, 2) - 1) as usize].clone()
    }
}

fn bake_scope_images(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(ScopeImages([images.add(scope_image(1)), images.add(scope_image(2))]));
}

pub(crate) fn spawn_scope_mask(commands: &mut Commands, image: Handle<Image>) -> (Entity, Entity) {
    let mut glass = Entity::PLACEHOLDER;
    let root = commands
        .spawn((MatchEntity, Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, GlobalZIndex(-45), Visibility::Hidden))
        .with_children(|overlay| {
            overlay.spawn((Node { flex_grow: 1.0, height: Val::Percent(100.0), ..default() }, BackgroundColor(Color::BLACK)));
            glass = overlay.spawn((ImageNode::new(image), Node { height: Val::Percent(100.0), aspect_ratio: Some(1.0), ..default() })).id();
            overlay.spawn((Node { flex_grow: 1.0, height: Val::Percent(100.0), ..default() }, BackgroundColor(Color::BLACK)));
        }).id();
    (root, glass)
}

/// A round scope mask: black outside the glass, a reticle inside. `kind` 1 = ACOG chevron,
/// 2 = fine crosshair.
fn scope_image(kind: u8) -> Image {
    // Fine enough that hairlines stay hairlines on a big screen.
    let size = 640usize;
    let c = size as f32 / 2.0;
    let mut pixels = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = (x as f32 + 0.5 - c, y as f32 + 0.5 - c);
            let d = (dx * dx + dy * dy).sqrt() / c;
            let mut rgba = [0u8, 0, 0, 0];
            if d > 0.97 {
                rgba = [0, 0, 0, 255];
            } else if d > 0.93 {
                rgba = [18, 22, 26, 255];
            } else if d > 0.86 {
                // Vignette inside the rim.
                rgba = [0, 0, 0, ((d - 0.86) / 0.07 * 170.0) as u8];
            }
            let line = |v: f32, w: f32| v.abs() < w;
            if kind == 2 {
                // Heavy posts from the edge, fine cross in the middle, mil dots.
                let post = (line(dx, 2.6) && dy.abs() > c * 0.45) || (line(dy, 2.6) && dx.abs() > c * 0.45);
                let fine = (line(dx, 0.55) || line(dy, 0.55)) && d < 0.93;
                let dot = (line(dx, 1.6) || line(dy, 1.6)) && ((dx.abs().max(dy.abs()) / (c * 0.09)).fract() < 0.05) && dx.abs().max(dy.abs()) > 6.0 && d < 0.45;
                if (post && d < 0.93) || fine || dot {
                    rgba = [8, 8, 10, 255];
                }
            } else if kind == 1 {
                // An amber chevron with a fine stadia line below it.
                // A slim chevron whose tip is the aim point, and hairline stadia.
                let up = dy;
                let chevron = up >= 0.0 && up < c * 0.07 && (dx.abs() - up * 0.9).abs() < 0.9;
                let stadia = line(dx, 0.45) && dy > c * 0.1 && dy < c * 0.6;
                if chevron {
                    rgba = [255, 190, 70, 255];
                } else if stadia || (line(dy, 0.45) && dx.abs() > c * 0.55 && d < 0.93) {
                    rgba = [10, 10, 10, 230];
                }
            }
            pixels[(y * size + x) * 4..(y * size + x) * 4 + 4].copy_from_slice(&rgba);
        }
    }
    let mut image =
        Image::new(Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 }, TextureDimension::D2, pixels, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    image.sampler = bevy::image::ImageSampler::linear();
    image
}

#[derive(Component)]
struct HurtOverlay;

struct SoundPing { at: Vec3, by: Option<u8>, until: f32 }
#[derive(Resource, Default)]
struct SoundPings(Vec<SoundPing>);

fn record_pings(time: Res<Time>, mut events: EventReader<FxEvent>, mut pings: ResMut<SoundPings>) {
    let now = time.elapsed_secs();
    pings.0.retain(|p| p.until > now);
    for event in events.read() {
        let (at, by, duration) = match *event {
            FxEvent::Shot { from, by, quiet: false, local: false, .. } => (from, Some(by), 1.05),
            FxEvent::Explosion { at, .. } | FxEvent::Flash { at, .. } => (at, None, 1.45),
            _ => continue,
        };
        if let Some(by) = by { pings.0.retain(|p| p.by != Some(by)); }
        if pings.0.len() == 40 { pings.0.remove(0); }
        pings.0.push(SoundPing { at, by, until: now + duration });
    }
}

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SoundPings>()
            .add_systems(OnEnter(MatchPhase::Active), |mut pings: ResMut<SoundPings>| pings.0.clear())
            .add_systems(Update, record_pings.in_set(ClientSet::Present).before(update_shapes).run_if(in_state(MatchPhase::Active)))
            .init_resource::<Notices>()
            .init_resource::<HandActions>()
            .init_resource::<StripActions>()
            .add_systems(Startup, bake_scope_images)
            .add_systems(OnEnter(MatchPhase::Active), spawn_hud)
            .init_resource::<CrossAim>()
            .add_systems(Update, ((update_text, update_strip).chain(), (aim_crosshair, update_shapes).chain(), scope_and_stance.after(crate::view::FollowPlayer), safe_area, net_stats).in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)));
    }
}

fn block(width: f32, height: f32, color: Color) -> impl Bundle {
    (Node { width: Val::Px(width * HUD_SIZE), height: Val::Px(height * HUD_SIZE), ..default() }, BackgroundColor(color))
}

fn at(node: Node) -> Node {
    Node { position_type: PositionType::Absolute, ..node }
}

fn safe_area(settings: Res<crate::settings::Settings>, mut roots: Query<&mut Node, With<HudRoot>>) {
    // Measured from the screen's height, so an ultrawide screen does not push the HUD far
    // in from its corners; at 0 it sits right in them.
    let inset = Val::Vh(f32::from(settings.hud_inset));
    for mut root in &mut roots {
        let root = &mut *root;
        for side in [&mut root.left, &mut root.right, &mut root.top, &mut root.bottom] {
            set(side, inset);
        }
        set(&mut root.width, Val::Auto);
        set(&mut root.height, Val::Auto);
    }
}

fn number(parent: &mut ChildSpawnerCommands, kind: Num, size: f32, color: Color) {
    // Bigger than nominal, with a hard dark shadow so it reads over a bright sky or a wall.
    parent.spawn((
        kind,
        Text::new(""),
        TextFont { font_size: (size * HUD_SIZE).round(), ..default() },
        TextColor(color),
        TextShadow { offset: Vec2::splat(2.0), color: Color::srgba(0.0, 0.0, 0.0, 0.9) },
    ));
}

fn row(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(gap), align_items: AlignItems::Center, ..default() }
}

fn column(gap: f32, align: AlignItems) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(gap), align_items: align, ..default() }
}

fn framed(node: Node) -> impl Bundle {
    (Node { padding: UiRect::all(Val::Px(10.0)), border: UiRect::all(Val::Px(2.0)), ..node }, BackgroundColor(FRAME), BorderColor(Color::srgba(0.30, 0.40, 0.42, 0.8)))
}

fn spawn_hud(mut commands: Commands, mut notices: ResMut<Notices>, scopes: Res<ScopeImages>) {
    notices.0.clear();
    let (mask, glass) = spawn_scope_mask(&mut commands, scopes.image(2));
    commands.entity(mask).insert(ScopeOverlay).with_children(|overlay| {
        overlay.spawn(at(Node {
            width: Val::Percent(100.0), bottom: Val::Percent(20.0), justify_content: JustifyContent::Center, ..default()
        })).with_children(|line| {
            line.spawn((
                ScopePower, Text::new(""), TextFont { font_size: 18.0, ..default() }, TextColor(ui::TEXT),
                Node { display: Display::None, padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)), ..default() },
                BackgroundColor(FRAME),
            ));
        });
    });
    commands.entity(glass).insert(ScopeGlass);
    commands.spawn((
        MatchEntity,
        NetStats,
        Text::new(""),
        TextFont { font_size: 12.0, ..default() },
        TextColor(ui::DIM),
        Node { position_type: PositionType::Absolute, right: Val::Px(RADAR + 32.0), top: Val::Px(20.0), ..default() },
        GlobalZIndex(-30),
    ));
    let full = || at(Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() });
    commands.spawn((MatchEntity, HurtOverlay, full(), BackgroundColor(Color::NONE), GlobalZIndex(40)));
    commands.spawn((MatchEntity, HudRoot, full(), GlobalZIndex(-40))).with_children(|hud| {
        // Bottom left: health as a segmented bar behind a medical cross, plus gear pips.
        hud.spawn(framed(at(Node { left: Val::Px(20.0), bottom: Val::Px(20.0), ..column(6.0, AlignItems::Start) }))).with_children(|panel| {
            panel.spawn(row(3.0)).with_children(|bar| {
                bar.spawn(Node { width: Val::Px(16.0), height: Val::Px(16.0), margin: UiRect::right(Val::Px(5.0)), ..default() }).with_children(|cross| {
                    cross.spawn((at(Node { left: Val::Px(5.0), width: Val::Px(6.0), height: Val::Px(16.0), ..default() }), BackgroundColor(RED)));
                    cross.spawn((at(Node { top: Val::Px(5.0), width: Val::Px(16.0), height: Val::Px(6.0), ..default() }), BackgroundColor(RED)));
                });
                for i in 0..HEALTH_SEGMENTS {
                    bar.spawn((Seg::Health(i), block(15.0, 14.0, OFF)));
                }
                number(bar, Num::Health, 15.0, ui::TEXT);
            });
            panel.spawn(row(10.0)).with_children(|line| {
                // A tiny figure that stands, crouches or lies down with you.
                line.spawn(Node { width: Val::Px(26.0), height: Val::Px(24.0), ..default() }).with_children(|figure| {
                    for limb in 0..3 {
                        figure.spawn((StanceLimb(limb), at(Node::default()), BackgroundColor(ui::TEXT)));
                    }
                });
                line.spawn(row(4.0)).with_children(|gear| {
                    for i in 0..GEAR_PIPS {
                        gear.spawn((Seg::Gear(i), block(10.0, 10.0, OFF)));
                    }
                });
                number(line, Num::Gear, 13.0, ui::TEXT);
            });
            number(panel, Num::Perk, 12.0, ui::ACCENT);
        });

        // Bottom right: weapon slots, the round counter, and one pip per round.
        hud.spawn(framed(at(Node { right: Val::Px(20.0), bottom: Val::Px(20.0), ..column(5.0, AlignItems::End) }))).with_children(|panel| {
            number(panel, Num::Carry, 11.0, ui::DIM);
            number(panel, Num::Weapon, 13.0, ui::DIM);
            number(panel, Num::Mods, 12.0, ui::ACCENT);
            panel.spawn(Node { align_items: AlignItems::End, column_gap: Val::Px(8.0), ..default() }).with_children(|count| {
                number(count, Num::Ammo, 34.0, ui::TEXT);
                number(count, Num::Reserve, 16.0, ui::DIM);
            });
            number(panel, Num::WeaponStatus, 13.0, ui::ACCENT);
            panel.spawn(Node { width: Val::Px(AMMO_PIPS as f32 * 6.0 * HUD_SIZE), column_gap: Val::Px(2.0), ..default() }).with_children(|pips| {
                for i in 0..AMMO_PIPS {
                    pips.spawn((Seg::Ammo(i), block(4.0, 11.0, OFF)));
                }
            });
            panel.spawn(row(3.0)).with_children(|slots| {
                for i in 0..SLOTS {
                    slots.spawn((Seg::Slot(i), Node { width: Val::Px(20.0 * HUD_SIZE), height: Val::Px(7.0 * HUD_SIZE), ..default() }, BackgroundColor(OFF)));
                }
            });
        });

        // Top left: what the team owns, each with its own colour chip.
        hud.spawn((Zone::Coop, framed(at(Node { left: Val::Px(20.0), top: Val::Px(18.0), ..column(4.0, AlignItems::Start) })))).with_children(|panel| {
            let mut line = |kind: Num, chip: Color, round: bool| {
                panel.spawn(row(8.0)).with_children(|line| {
                    line.spawn((block(12.0, 12.0, chip), BorderRadius::all(Val::Px(if round { 6.0 } else { 0.0 }))));
                    number(line, kind, 16.0, ui::TEXT);
                });
            };
            line(Num::Credits, AMBER, true);
            for ore in 0..3 {
                line(Num::Ore(ore), ORE[ore as usize], false);
            }
        });

        // Top centre: the day track (a sun that slides to dusk, then the hostile bar), the beacon, or the scores.
        hud.spawn(at(Node { width: Val::Percent(100.0), top: Val::Px(16.0), justify_content: JustifyContent::Center, ..default() })).with_children(|top| {
            top.spawn(column(6.0, AlignItems::Center)).with_children(|stack| {
                stack.spawn((Zone::Coop, row(8.0))).with_children(|phase| {
                    number(phase, Num::Day, 18.0, ui::TEXT);
                    phase.spawn((Node { width: Val::Px(TRACK), height: Val::Px(12.0), ..default() }, BackgroundColor(OFF))).with_children(|track| {
                        track.spawn((Fill::Phase, at(Node { height: Val::Px(12.0), ..default() }), BackgroundColor(AMBER)));
                        track.spawn((Seg::Orb, at(Node { top: Val::Px(-4.0), width: Val::Px(20.0), height: Val::Px(20.0), ..default() }), BackgroundColor(AMBER), BorderRadius::all(Val::Px(10.0))));
                    });
                });
                stack.spawn((Zone::Beacon, row(2.0))).with_children(|beacon| {
                    beacon.spawn((Node { width: Val::Px(12.0), height: Val::Px(12.0), margin: UiRect::right(Val::Px(6.0)), ..default() }, BackgroundColor(ui::ACCENT)));
                    for i in 0..BEACON_SEGMENTS {
                        beacon.spawn((Seg::Beacon(i), block(11.0, 9.0, OFF)));
                    }
                });
                stack.spawn((Zone::Versus, row(8.0))).with_children(|scores| {
                    number(scores, Num::ScoreA, 24.0, TEAL);
                    for (fill, color, justify) in [(Fill::ScoreA, TEAL, JustifyContent::End), (Fill::ScoreB, CORAL, JustifyContent::Start)] {
                        scores.spawn((Node { width: Val::Px(SCORE_TRACK), height: Val::Px(14.0), justify_content: justify, ..default() }, BackgroundColor(OFF))).with_children(|track| {
                            track.spawn((fill, Node { height: Val::Px(14.0), ..default() }, BackgroundColor(color)));
                        });
                    }
                    number(scores, Num::ScoreB, 24.0, CORAL);
                });
            });
        });

        // Top right: radar centered on the player or spectator subject.
        hud.spawn((
            crate::tactical::RadarFrame,
            at(Node { right: Val::Px(20.0), top: Val::Px(18.0), width: Val::Px(RADAR), height: Val::Px(RADAR), border: UiRect::all(Val::Px(2.0)), overflow: Overflow::clip(), ..default() }),
            BackgroundColor(FRAME),
            BorderColor(Color::srgba(0.30, 0.40, 0.42, 0.8)),
        ))
        .with_children(|radar| {
            let center = || at(Node { left: Val::Percent(50.0), top: Val::Percent(50.0), width: Val::Px(0.0), height: Val::Px(0.0), ..default() });
            // The map itself, under everything else (see `tactical::minimap`).
            radar.spawn((crate::tactical::MinimapPivot, center()));
            for i in 0..BLIPS {
                radar.spawn((Seg::Blip(i), at(Node::default()), BackgroundColor(Color::NONE), BorderRadius::ZERO));
            }
            radar.spawn(center()).with_children(|anchor| {
                // You: an arrowhead pointing the way you face, cyan with a dark outline.
                anchor.spawn((crate::tactical::RadarArrow, at(Node { left: Val::Px(-8.0), top: Val::Px(-9.0), width: Val::Px(16.0), height: Val::Px(18.0), ..default() })))
                    .with_children(|arrow| {
                        // (top, half width) of each 2-px row: widening from the tip, then the notch.
                        let rows: [(f32, f32); 8] = [(0.0, 1.0), (2.0, 2.0), (4.0, 3.0), (6.0, 4.0), (8.0, 5.0), (10.0, 6.0), (12.0, 7.0), (14.0, 8.0)];
                        for (outline, grow, color) in [(true, 1.0, Color::srgba(0.0, 0.0, 0.0, 0.85)), (false, 0.0, Color::srgb(0.35, 0.95, 1.0))] {
                            for (top, half) in rows {
                                let half = half + grow;
                                // The back of the arrow is cut in: the last rows leave a gap in the middle.
                                let notch = if top >= 12.0 { (top - 10.0) * 0.75 } else { 0.0 };
                                let pieces = if notch > 0.0 { vec![(8.0 - half, half - notch), (8.0 + notch, half - notch)] } else { vec![(8.0 - half, half * 2.0)] };
                                for (left, width) in pieces {
                                    let _ = outline;
                                    arrow.spawn((at(Node { left: Val::Px(left), top: Val::Px(top - grow), width: Val::Px(width.max(1.0)), height: Val::Px(2.0 + grow * 2.0), ..default() }), BackgroundColor(color)));
                                }
                            }
                        }
                    });
            });
        });

        // Crosshair: four ticks that spread with movement and recoil.
        hud.spawn((CrossRoot, at(Node { left: Val::Percent(50.0), top: Val::Percent(50.0), ..default() }))).with_children(|cross| {
            for i in 0..4 {
                cross.spawn((Seg::Tick(i), at(Node::default()), BackgroundColor(ui::TEXT)));
            }
            // The hit marker: an X of chunky pixels that pops out on every hit.
            for d in 0..4 {
                for p in 0..3 {
                    cross.spawn((Seg::Mark(d, p), at(Node { width: Val::Px(3.0), height: Val::Px(3.0), ..default() }), BackgroundColor(Color::NONE)));
                }
            }
        });

        spawn_strip(hud);
        let centered = |top: f32| at(Node { width: Val::Percent(100.0), top: Val::Percent(top), justify_content: JustifyContent::Center, ..default() });
        hud.spawn((Zone::Reload, Node { display: Display::None, ..centered(73.0) })).with_children(|line| {
            line.spawn(framed(column(4.0, AlignItems::Center))).with_children(|panel| {
                number(panel, Num::Reload, 17.0, ui::TEXT);
                panel.spawn(block(RELOAD_TRACK, 5.0, OFF)).with_children(|track| {
                    track.spawn((Fill::Reload, block(0.0, 5.0, AMBER)));
                });
            });
        });
        for (kind, top, size, color) in [(Num::Notice, 21.0, 21.0, ui::TEXT), (Num::Prompt, 62.0, 19.0, ui::ACCENT), (Num::Hint, 79.0, 13.0, ui::DIM)] {
            hud.spawn(centered(top)).with_children(|c| {
                let hint = matches!(kind, Num::Hint);
                let mut line = c.spawn((kind, Text::new(""), TextFont { font_size: size, ..default() }, TextColor(color), TextLayout::new_with_justify(JustifyText::Center)));
                if hint {
                    line.insert((BackgroundColor(Color::NONE), Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)), ..default() }));
                }
            });
        }
    });
}

/// The crosshair's root (it moves off centre when the shots do not go where the camera looks).
#[derive(Component)]
struct CrossRoot;

/// Where shots really go, on screen: the crosshair's offset from the middle (logical px), how
/// many pixels a unit of spread (the tangent of the cone) covers there, and whether the next
/// shot is a blind one.
#[derive(Resource, Default)]
struct CrossAim {
    px_per_spread: f32,
    blind: bool,
}

/// The reticle follows the viewing direction through cover transitions.
fn aim_crosshair(view: Res<ViewState>, cover: Res<crate::cover::Cover>, windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    camera: Query<&Projection, With<crate::view::WorldCamera>>, me: Query<&PlayerInput, With<LocalPlayer>>, mut aim: ResMut<CrossAim>,
) {
    let (Ok(window), Ok(projection), Ok(input)) = (windows.single(), camera.single(), me.single()) else { return };
    let fov = if let Projection::Perspective(p) = projection { p.fov } else { 1.2 };
    aim.blind = input.held(buttons::BLIND) || (view.third > 0.4 && cover.wall.is_some_and(|w| w.low));
    aim.px_per_spread = window.height() * 0.5 / (fov * 0.5).tan();
}

/// What you can do right now, as key chips stacked bottom left above your health: out of
/// the middle of the screen, where they used to cover what you were shooting at.
pub const STRIP_ROWS: usize = 4;

#[derive(Component)]
struct StripRow(usize);

#[derive(Component)]
struct StripKey(usize);

#[derive(Component)]
struct StripLabel(usize);

/// Context actions other systems offer this frame (vault, cook, stabilize, swap).
#[derive(Resource, Default, Clone, PartialEq)]
pub struct HandActions(pub Vec<(String, String)>);

fn spawn_strip(hud: &mut ChildSpawnerCommands) {
    hud.spawn(at(Node { left: Val::Px(20.0), bottom: Val::Px(134.0), ..column(4.0, AlignItems::Start) })).with_children(|strip| {
        // Top row is the newest thing to do; keep rows in a fixed order so they never jump.
        for i in 0..STRIP_ROWS {
            strip.spawn((StripRow(i), row(7.0), Visibility::Hidden)).with_children(|line| {
                line.spawn((
                    Node { padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)), border: UiRect::all(Val::Px(1.0)), min_width: Val::Px(26.0), justify_content: JustifyContent::Center, ..default() },
                    BackgroundColor(Color::srgba(0.02, 0.04, 0.06, 0.8)),
                    BorderColor(ui::ACCENT),
                    BorderRadius::all(Val::Px(3.0)),
                ))
                .with_children(|chip| {
                    chip.spawn((StripKey(i), Text::new(""), TextFont { font_size: 12.0, ..default() }, TextColor(ui::ACCENT)));
                });
                line.spawn((StripLabel(i), Text::new(""), TextFont { font_size: 13.0, ..default() }, TextColor(ui::TEXT), TextShadow::default()));
            });
        }
    });
}

fn update_strip(
    actions: Res<StripActions>,
    mut rows: Query<(&StripRow, &mut Visibility)>,
    mut keys: Query<(&StripKey, &mut Text), Without<StripLabel>>,
    mut labels: Query<(&StripLabel, &mut Text), Without<StripKey>>,
) {
    if !actions.is_changed() {
        return;
    }
    for (row, mut visibility) in &mut rows {
        set(&mut *visibility, if row.0 < actions.0.len() { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (key, mut text) in &mut keys {
        set(&mut text.0, actions.0.get(key.0).map_or(String::new(), |a| a.0.clone()));
    }
    for (label, mut text) in &mut labels {
        set(&mut text.0, actions.0.get(label.0).map_or(String::new(), |a| a.1.clone()));
    }
}

/// Everything in the strip this frame.
#[derive(Resource, Default, Clone, PartialEq)]
struct StripActions(Vec<(String, String)>);

pub(crate) fn set<T: PartialEq>(slot: &mut T, value: T) {
    if *slot != value {
        *slot = value;
    }
}

#[allow(clippy::too_many_arguments)]
fn update_text(
    time: Res<Time<Real>>,
    state: Res<MatchState>,
    content: Res<Content>,
    rules: Res<Rules>,
    controls: Res<Controls>,
    nearby: Res<Nearby>,
    placing: Res<Placement>,
    screen: Res<Screen>,
    mut notices: ResMut<Notices>,
    spectate: Res<crate::spectate::Spectate>,
    (death, prediction, role, settings, cover, door_prompt): (
        Res<crate::fx::DeathInfo>,
        Res<crate::predict::Prediction>,
        Res<NetRole>,
        Res<crate::settings::Settings>,
        Res<crate::cover::Cover>,
        Res<crate::props::DoorPrompt>,
    ),
    (players, subject): (Query<(&Health, &Arsenal, &Player, &PlayerInput, &Mover, Has<LocalPlayer>)>, Res<crate::view::ViewSubject>),
    mut texts: Query<(&Num, &mut Text, &mut TextColor, Option<&mut BackgroundColor>)>,
    mut root: Query<&mut Visibility, With<HudRoot>>,
    (hand_actions, mut strip, killcam): (Res<HandActions>, ResMut<StripActions>, Res<crate::killcam::KillCam>),
    mut shown_for: Local<f32>,
) {
    let dt = time.delta_secs();
    notices.0.retain_mut(|(_, ttl)| {
        *ttl -= dt;
        *ttl > 0.0
    });
    if let Ok(mut visibility) = root.single_mut() {
        // Hidden while a kill cam plays: its letterbox carries what matters.
        set(&mut *visibility, if matches!(*screen, Screen::None | Screen::Chat) && !killcam.playing() { Visibility::Inherited } else { Visibility::Hidden });
    }
    // The HUD follows whoever the view does (a spectated player in first person).
    let pick = subject.0.or_else(|| spectate.enabled.then_some(spectate.target).flatten())
        .and_then(|e| players.get(e).ok()).or_else(|| players.iter().find(|(.., local)| *local));
    let Some((health, arsenal, player, input, mover, local)) = pick else {
        return;
    };
    *shown_for = if state.is_added() { 0.0 } else { *shown_for + dt };
    let index = arsenal.current as usize;
    let weapon = content.weapons.get(index).zip(arsenal.weapons.get(index));
    let pending = if local && *role == NetRole::Client { prediction.pending } else { 0 };
    let ammo = weapon.map_or(0, |(_, weapon)| weapon.ammo.saturating_sub(pending));
    let has_reserve = weapon.is_some_and(|(def, weapon)| def.infinite_reserve || weapon.reserve > 0);
    let reload = arsenal.reload_progress();
    let weapon_status = if reload.is_some() {
        String::new()
    } else if let Some((def, weapon)) = weapon.filter(|(def, _)| def.mag > 0) {
        let stats = resolve(def, weapon, &content.attachments);
        if ammo == 0 {
            if has_reserve { "EMPTY MAGAZINE" } else { "OUT OF AMMO" }.to_string()
        } else if f32::from(ammo) <= (f32::from(stats.mag) * 0.25).max(1.0) {
            "LOW AMMO".to_string()
        } else if stats.brace_bonus(input.brace_support(mover.speed, mover.grounded)).is_some() {
            "BRACED".to_string()
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    use crate::bindings::Action;
    let key = |action| settings.bindings.label(action);
    let (use_key, fire_key, cancel_key, rotate_key): (String, String, String, String) =
        if controls.gamepad { ("X".into(), "RT".into(), "B".into(), "X".into()) } else { (key(Action::Interact), key(Action::Fire), "ESC".into(), key(Action::Reload)) };
    let killer = death.killer.and_then(|id| state.roster.iter().find(|r| r.id == id)).map(|r| r.name.clone());
    // Search and destroy, and a hunt with no lives left: dead is out.
    let one_life = (state.obj.kind == oz_sim::objective::kind::BOMB || rules.hunt && state.lives == 0) && state.phase == Phase::Live;
    let prompt = if !health.alive() && rules.horde {
        if spectate.name.is_empty() { String::new() } else { format!("DOWN  -  WATCHING {}  -  [{fire_key}] NEXT", spectate.name) }
    } else if !health.alive() && one_life {
        if spectate.name.is_empty() { "ELIMINATED  -  OUT UNTIL THE NEXT ROUND".to_string() } else { format!("ELIMINATED  -  WATCHING {}  -  [{fire_key}] NEXT", spectate.name) }
    } else if !health.alive() {
        match killer {
            Some(name) => format!("KILLED BY {name}  -  BACK IN {:.0}", player.respawn.ceil()),
            None => format!("DOWN  -  BACK IN {:.0}", player.respawn.ceil()),
        }
    } else if spectate.enabled {
        String::new()
    } else if player.protect > 0.0 {
        "SPAWN PROTECTED".to_string()
    } else if let Some(kind) = placing.kind {
        let name = content.structures.get(kind as usize).map_or("STRUCTURE", |s| s.name);
        format!("{name}\n[{fire_key}] BUILD   [{rotate_key}] ROTATE   [{cancel_key}] DONE")
    } else {
        String::new()
    };
    // Things to do here, as key chips in the strip.
    let mut chips: Vec<(String, String)> = Vec::new();
    if health.alive() && !spectate.enabled && placing.kind.is_none() {
        if let Some((_, open)) = door_prompt.0 {
            chips.push((use_key.clone(), format!("{} DOOR", if open { "CLOSE" } else { "OPEN" })));
        } else if let Some((_, kind)) = nearby.0 {
            chips.push((use_key.clone(), content.stations.get(kind as usize).map_or("STATION", |s| s.name).to_string()));
        }
        if weapon.is_some_and(|(def, _)| def.mag > 0) && ammo == 0 && has_reserve && reload.is_none() {
            chips.push((if controls.gamepad { "X".into() } else { key(Action::Reload) }, "RELOAD".into()));
        }
        chips.extend(hand_actions.0.iter().cloned());
        if cover.wall.is_some() && !cover.aiming {
            let (cover_key, aim_key) = if controls.gamepad { ("LB".to_string(), "LT".to_string()) } else { (key(Action::Cover), key(Action::Aim)) };
            let what = match cover.wall.map(|w| w.low) {
                Some(true) => "POP UP",
                _ if cover.edges.contains(&true) => "PEEK",
                _ => "AIM",
            };
            chips.push((aim_key, what.into()));
            chips.push((if controls.gamepad { "RT".to_string() } else { key(Action::Fire) }, "BLIND FIRE".into()));
            if cover.wall.is_some_and(|w| w.low) && !chips.iter().any(|c| c.1 == "VAULT") {
                chips.push((if controls.gamepad { "A".to_string() } else { key(Action::Jump) }, "VAULT".into()));
            }
            chips.push((cover_key, "LEAVE COVER".into()));
        } else if cover.available && cover.wall.is_none() {
            chips.push((if controls.gamepad { "LB".into() } else { key(Action::Cover) }, "TAKE COVER".into()));
        }
    }
    chips.truncate(STRIP_ROWS);
    if strip.0 != chips {
        strip.0 = chips;
    }
    // Controls are shown while a match is young    // Controls are shown while a match is young, then get out of the way.
    let help = if rules.pvp {
        format!(
            "{} FIRE   {} AIM   {} RELOAD   {} COVER   HOLD {} COOK GEAR   {} MELEE   {} CLASS   {} SPRINT   ESC PAUSE",
            key(Action::Fire),
            key(Action::Aim),
            key(Action::Reload),
            key(Action::Cover),
            key(Action::Gear),
            key(Action::Melee),
            key(Action::Loadout),
            key(Action::Sprint)
        )
    } else {
        format!(
            "{} FIRE   {} AIM   {} RELOAD   {} USE   {} COVER   1-8 WEAPON   {} SPRINT   ESC PAUSE",
            key(Action::Fire),
            key(Action::Aim),
            key(Action::Reload),
            key(Action::Interact),
            key(Action::Cover),
            key(Action::Sprint)
        )
    };
    let watching = if controls.gamepad {
        format!("SPECTATING  {}    D-PAD LEFT / RIGHT SWITCH    Y CAMERA    START PAUSE", spectate.name)
    } else if spectate.observing {
        format!("SPECTATING  {}    LEFT / RIGHT SWITCH    B CAMERA    ESC PAUSE", spectate.name)
    } else {
        format!("SPECTATING  {}    LEFT / RIGHT SWITCH    B CAMERA    V RETURN", spectate.name)
    };
    let hint = if spectate.enabled {
        watching.as_str()
    } else if *shown_for > 30.0 {
        ""
    } else if controls.gamepad {
        "STICKS MOVE / LOOK    RT FIRE    LT AIM    X RELOAD / USE    A JUMP / VAULT    B CROUCH (HOLD PRONE)    LB COVER    HOLD RB COOK GEAR    R3 MELEE    Y WEAPON    START PAUSE"
    } else {
        help.as_str()
    };

    for (kind, mut text, mut color, backdrop) in &mut texts {
        if let Some(mut backdrop) = backdrop {
            let watching = spectate.enabled && !spectate.name.is_empty();
            set(&mut backdrop.0, if watching { FRAME } else { Color::NONE });
            set(&mut color.0, if watching { ui::TEXT } else { ui::DIM });
        }
        if matches!(kind, Num::Ammo) {
            // Amber when the magazine runs low, red when it is empty.
            let tint = if reload.is_some() || weapon_status.is_empty() { ui::TEXT } else if ammo == 0 { ui::WARN } else { AMBER };
            if color.0 != tint {
                color.0 = tint;
            }
        }
        if matches!(kind, Num::WeaponStatus) {
            set(&mut color.0, if reload.is_some() || weapon_status == "BRACED" { ui::ACCENT } else if ammo == 0 { ui::WARN } else { AMBER });
        }
        let wanted = match kind {
            Num::Health => format!("{:.0}", health.hp.max(0.0)),
            Num::Ammo => weapon.map_or(String::new(), |(def, _)| if def.mag == 0 { String::new() } else { ammo.to_string() }),
            Num::Reserve => weapon.map_or(String::new(), |(def, owned)| {
                if def.mag == 0 {
                    String::new()
                } else if def.infinite_reserve {
                    "INF".into()
                } else {
                    owned.reserve.to_string()
                }
            }),
            Num::Weapon => weapon.map_or(String::new(), |(def, _)| def.name.to_string()),
            Num::WeaponStatus => weapon_status.clone(),
            Num::Carry => {
                let others: Vec<&str> = (0..arsenal.weapons.len()).filter(|i| *i != index && arsenal.owns(*i)).filter_map(|i| content.weapons.get(i)).filter(|w| w.frame.is_some()).map(|w| w.name).collect();
                if others.is_empty() { String::new() } else { format!("ALSO  {}", others.join("  /  ")) }
            }
            Num::Mods => weapon.map_or(String::new(), |(_, w)| {
                let level = w.progression.map_or(0, |p| p.total());
                let mods: Vec<String> = w.mods.iter().flatten().map(|(kind, l)| format!("{} {l}", kind.name())).collect();
                let mut parts = Vec::new();
                if level > 0 {
                    parts.push(format!("LV {level}"));
                }
                parts.extend(mods);
                parts.join("  /  ")
            }),
            Num::Gear => content.gear.get(player.gear as usize).map_or(String::new(), |g| format!("{} x{}", g.name, player.gear_left)),
            Num::Perk => if rules.horde {
                state.horde.survivor(player.id).map_or(String::new(), |s| {
                    let held: Vec<&str> = (0..oz_sim::zombies::perk::COUNT as u8).filter(|p| s.has(*p)).map(|p| oz_sim::zombies::perk::NAMES[p as usize]).collect();
                    held.join("  /  ")
                })
            } else {
                content.perks.get(player.perk as usize).map_or(String::new(), |p| format!("PERK  {}", p.name))
            },
            Num::Reload => weapon.map_or("RELOADING", |(def, _)| {
                use oz_core::arsenal::{GunClass, ReloadStyle};
                if def.reload_style != ReloadStyle::Single { "RELOADING" }
                else if def.class == GunClass::Shotgun { "LOADING SHELL" }
                else { "LOADING ROUND" }
            }).to_string(),
            Num::Credits => state.stock.credits.to_string(),
            Num::Ore(ore) => state.stock.ore[*ore as usize].to_string(),
            Num::Day => format!("{:02}", state.day),
            Num::ScoreA | Num::ScoreB => {
                let team = usize::from(matches!(kind, Num::ScoreB));
                set(&mut color.0, team_colors(settings.blue_gold_markers)[team]);
                state.scores[team].to_string()
            }
            Num::Notice => notices.0.iter().map(|(text, _)| text.as_str()).collect::<Vec<_>>().join("\n"),
            Num::Prompt => prompt.clone(),
            Num::Hint => hint.to_string(),
        };
        set(&mut text.0, wanted);
    }
}

#[allow(clippy::too_many_arguments)]
fn update_shapes(
    state: Res<MatchState>,
    content: Res<Content>,
    rules: Res<Rules>,
    view: Res<ViewState>,
    (spectate, screen): (Res<crate::spectate::Spectate>, Res<crate::ui::Screen>),
    (prediction, role): (Res<crate::predict::Prediction>, Res<NetRole>),
    (players, subject): (Query<(&Health, &Arsenal, &Player, &Transform, &PlayerInput, &Mover, Has<LocalPlayer>)>, Res<crate::view::ViewSubject>),
    enemies: Query<&Transform, With<Enemy>>,
    others: Query<(&Transform, &Player, &Health), Without<LocalPlayer>>,
    stations: Query<&Transform, With<Station>>,
    mut segments: Query<(&Seg, &mut BackgroundColor, &mut Node, Option<&mut BorderRadius>), (Without<Fill>, Without<Zone>)>,
    mut fills: Query<(&Fill, &mut Node, &mut BackgroundColor), (Without<Seg>, Without<Zone>)>,
    mut zones: Query<(&Zone, &mut Node), (Without<Seg>, Without<Fill>)>,
    mut hurt: Query<&mut BackgroundColor, (With<HurtOverlay>, Without<Seg>, Without<Fill>)>,
    (mut wave_size, mut contacts, pings): (Local<u32>, Local<Vec<RadarContact>>, Res<SoundPings>),
    (killcam, statics, map, aim, settings, time): (Res<crate::killcam::KillCam>, Res<Statics>, Res<Map>, Res<CrossAim>, Res<crate::settings::Settings>, Res<Time>),
) {
    let pick = subject.0.or_else(|| spectate.enabled.then_some(spectate.target).flatten())
        .and_then(|e| players.get(e).ok()).or_else(|| players.iter().find(|(.., local)| *local));
    let Some((health, arsenal, me, transform, input, mover, local)) = pick else {
        return;
    };
    if let Ok(mut overlay) = hurt.single_mut() {
        let low = if health.alive() { (0.35 - health.fraction()).max(0.0) * 0.6 } else { 0.45 };
        // Damage, flash and low-health tints belong to the game view, never to a menu over it.
        let in_menu = !matches!(*screen, crate::ui::Screen::None | crate::ui::Screen::Chat);
        // A kill cam shows the killer's clean view, not our own red-tinted death screen.
        let color = if in_menu || killcam.playing() {
            Color::NONE
        } else if let Some(downed) = state.downed.iter().find(|d| d.player == me.id).filter(|_| health.alive()) {
            // Down: the robot's systems failing - a red pulse that quickens and deepens as
            // the timer runs out, with a stutter of interference.
            let left = (downed.seconds / oz_sim::revival::BLEED_SECONDS).clamp(0.0, 1.0);
            let t = time.elapsed_secs();
            let pulse = 0.5 + 0.5 * (t * (4.0 + 8.0 * (1.0 - left))).sin();
            let stutter = if (t * 23.0).sin() > 0.93 { 0.12 } else { 0.0 };
            Color::srgba(0.55, 0.02, 0.02, (0.16 + 0.22 * (1.0 - left) + 0.08 * pulse + stutter).min(0.5))
        } else if view.blind > 0.0 {
            let opacity = view.blind.min(1.0).powf(0.7);
            if settings.dark_flashbangs { Color::srgba(0.02, 0.02, 0.03, opacity) } else { Color::srgba(1.0, 1.0, 0.96, opacity) }
        } else {
            let warmth = if state.burning_players.contains(&me.id) { 0.045 } else { 0.0 };
            Color::srgba(0.8, 0.05 + 2.0 * warmth, 0.05, (view.hurt * 0.075 + low * 0.5 + warmth).min(0.25))
        };
        set(&mut overlay.0, color);
    }
    let reload = arsenal.reload_progress();
    for (zone, mut node) in &mut zones {
        let on = match zone {
            Zone::Coop => !rules.pvp && !rules.horde,
            Zone::Beacon => state.objective_max > 0.0,
            Zone::Versus => rules.pvp,
            Zone::Reload => reload.is_some() && health.alive(),
        };
        set(&mut node.display, if on { Display::Flex } else { Display::None });
    }

    // Day: the bar drains toward nightfall. Night: it shows how much of the wave is left.
    let night = state.phase == Phase::Night;
    *wave_size = if night { (*wave_size).max(state.enemies_left) } else { 0 };
    let phase_fraction = if night {
        state.enemies_left as f32 / (*wave_size).max(1) as f32
    } else if rules.day_seconds > 0.0 {
        (state.timer / rules.day_seconds).clamp(0.0, 1.0)
    } else {
        (state.timer / 12.0).clamp(0.0, 1.0)
    };
    let limit = rules.score_limit.max(1) as f32;
    let palette = team_colors(settings.blue_gold_markers);
    for (fill, mut node, mut color) in &mut fills {
        let (width, tint) = match fill {
            Fill::Phase => (TRACK * phase_fraction, if night { RED } else { AMBER }),
            Fill::ScoreA => (SCORE_TRACK * (state.scores[0] as f32 / limit).min(1.0), palette[0]),
            Fill::ScoreB => (SCORE_TRACK * (state.scores[1] as f32 / limit).min(1.0), palette[1]),
            Fill::Reload => (RELOAD_TRACK * reload.unwrap_or(0.0), AMBER),
        };
        set(&mut node.width, Val::Px(width.round()));
        set(&mut color.0, tint);
    }

    let radar = crate::tactical::RadarLayout::new(&settings, input.yaw);
    let here = transform.translation.xz();
    contacts.clear();
    let mut contact = |at: Vec3, color: Color, range: f32, diameter: f32, round: bool| {
        let offset = at.xz() - here;
        if offset.length_squared() < range.min(radar.range).powi(2) && contacts.len() < BLIPS as usize {
            contacts.push(RadarContact { offset: radar.project(offset), color, diameter, round });
        }
    };
    let team = (me.team as usize).min(1);
    let uav = state.uav[team] > 0.0;
    let sweep = state.sweep[team] > 0.0;
    let tracker = matches!(oz_sim::player::perk(&content, me), Some(PerkEffect::Tracker));
    let mut perks = [None; 256];
    for entry in &state.roster {
        perks[usize::from(entry.id)] = content.perks.get(entry.perk as usize).map(|perk| perk.effect);
    }
    for ping in pings.0.iter().rev() {
        if ping.by == Some(me.id) { continue; }
        let color = ping.by.and_then(|id| state.roster.iter().find(|r| r.id == id)).map_or(AMBER, |r| palette[usize::from(r.team.min(1))]);
        contact(ping.at, color, radar.range, if ping.by.is_some() { 7.0 } else { 9.0 }, true);
    }
    for (other, player, other_health) in &others {
        if other_health.alive() && player.id != me.id {
            let friend = player.team == me.team;
            let effect = perks[usize::from(player.id)];
            let (ghost, silent) = (matches!(effect, Some(PerkEffect::Ghost)), matches!(effect, Some(PerkEffect::Quiet)));
            let loud = player.flags & oz_sim::player::flags::LOUD != 0;
            let on_feet = player.flags & oz_sim::player::flags::STANCE == 0;
            // Opponents show when they are close enough to hear (Dead Silence halves that), when
            // they fire something loud, while your team's UAV is up (Ghosts stay hidden from it,
            // not from the advanced UAV), or - with Tracker - whenever they are up and about nearby.
            let range = if friend || sweep || loud || (uav && !ghost) {
                RADAR_RANGE
            } else if tracker && on_feet && !silent {
                oz_core::content::TRACKER_RANGE
            } else if silent {
                8.0
            } else {
                16.0
            };
            let downed = friend && (state.is_downed(player.id) || rules.horde && state.horde.is_down(player.id));
            let color = if downed {
                if settings.blue_gold_markers { Color::WHITE } else { AMBER }
            } else if rules.extract && state.extract.peaceful(player.id) {
                // Extraction: passers-by and police not after the squad show grey.
                Color::srgb(0.62, 0.64, 0.68)
            } else {
                palette[usize::from(player.team.min(1))]
            };
            contact(other.translation, color, range, if downed { 8.0 } else { 5.0 }, !friend);
        }
    }
    for station in &stations {
        contact(station.translation, AMBER, RADAR_RANGE, 4.0, false);
    }
    for enemy in &enemies {
        contact(enemy.translation, if settings.blue_gold_markers { GOLD } else { RED }, RADAR_RANGE, 5.0, true);
    }
    // An enemy EMP: the radar shows nothing but drifting static.
    if rules.pvp && state.emp[team] > 0.0 {
        contacts.clear();
        let t = state.emp[team] * 7.0;
        for k in 0..7 {
            let a = (t.floor() * 1.7 + k as f32 * 2.399).sin() * 43_758.545;
            let b = (t.floor() * 2.3 + k as f32 * 1.618).cos() * 12_345.678;
            contacts.push(RadarContact {
                offset: Vec2::new(a.fract(), b.fract()) * radar.center() * 0.9,
                color: Color::srgba(0.7, 0.75, 0.8, 0.5), diameter: 4.0, round: false,
            });
        }
    }

    let index = arsenal.current as usize;
    let weapon = content.weapons.get(index).zip(arsenal.weapons.get(index));
    let (mag, ammo) = weapon.map_or((0, 0), |(def, owned)| {
        let stats = resolve(def, owned, &content.attachments).with_support(input.brace_support(mover.speed, mover.grounded));
        let pending = if local && *role == NetRole::Client { prediction.pending } else { 0 };
        (if def.mag == 0 { 0 } else { stats.mag }, owned.ammo.saturating_sub(pending))
    });
    let pips = mag.min(AMMO_PIPS as u16) as f32;
    let lit_pips = if mag > 0 {
        (ammo as f32 / mag as f32 * pips).ceil()
    } else {
        0.0
    };
    let health_lit = (health.fraction() * HEALTH_SEGMENTS as f32).ceil() as u8;
    let health_color = if health.fraction() > 0.5 {
        ui::GOOD
    } else if health.fraction() > 0.25 {
        AMBER
    } else {
        RED
    };
    let beacon_fraction = if state.objective_max > 0.0 { state.objective_hp / state.objective_max } else { 0.0 };
    let beacon_lit = (beacon_fraction * BEACON_SEGMENTS as f32).ceil() as u8;
    let owned: Vec<usize> = (0..arsenal.weapons.len()).filter(|i| arsenal.owns(*i)).collect();
    // The ticks sit on the real cone: hip fire is wide, moving blooms it, the sights close it.
    let aiming = input.held(buttons::AIM);
    let cone = weapon.map_or(0.02, |(def, owned)| {
        let stats = resolve(def, owned, &content.attachments);
        let hip = match oz_sim::player::perk(&content, me) {
            Some(oz_core::content::PerkEffect::Hipfire(scale)) if !aiming => scale,
            _ => 1.0,
        };
        oz_sim::weapons::shot_cone(def.class, &stats, aiming, hip, input.stance, mover.speed, mover.grounded)
    });
    // The ticks sit on the edge of where a shot can land, as seen from here: blind fire
    // throws its shots wide (as the simulation does), and the size is measured on screen.
    let cone = if aim.blind { (cone * oz_sim::weapons::BLIND_SPREAD).max(oz_sim::weapons::BLIND_MIN_SPREAD) } else { cone };
    let gap = 3.0 + (cone * aim.px_per_spread).min(220.0) + view.recoil * 9.0 + if view.hit > 0.0 { if view.head_hit || view.limb_hit > 0.0 { 7.0 } else { 3.0 } } else { 0.0 };
    // Over a player: the crosshair takes their team colour, so you never shoot a friend by mistake.
    let show_cross = health.alive() && view.ads < 0.85 && !spectate.enabled;
    let under = (show_cross && view.hit <= 0.0 && rules.pvp && matches!(*screen, Screen::None | Screen::Chat)).then(|| {
        let eye = transform.translation + Vec3::Y * input.eye();
        let aim = input.aim_dir();
        others.iter().filter(|(_, _, h)| h.alive())
            .filter_map(|(t, p, _)| oz_sim::combat::ray_sphere(eye, aim, t.translation + Vec3::Y * 1.0, 0.55).filter(|d| *d < 90.0).map(|d| (d, p.team)))
            // Only someone you can actually see: never through a wall, a floor or a hill.
            .filter(|(d, _)| statics.raycast(eye, aim, *d).is_none() && map.raycast(eye, aim, *d) >= *d - 0.1)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, team)| team)
    }).flatten();
    let cross_color = if view.hit > 0.0 {
        // Kills are red, headshots and severed limbs white-hot, plain hits amber.
        if view.kill {
            RED
        } else if view.head_hit || view.limb_hit > 0.0 {
            Color::WHITE
        } else {
            AMBER
        }
    } else {
        match under {
            Some(team) if rules.pvp && settings.blue_gold_markers => palette[usize::from(team.min(1))],
            // Green never means "shoot": friends are green whichever team you are on.
            Some(team) if rules.pvp && team == me.team => ui::GOOD,
            Some(_) if rules.pvp => RED,
            _ => crate::settings::Settings::CROSSHAIRS[settings.crosshair as usize].1,
        }
    };

    for (segment, mut color, mut node, radius) in &mut segments {
        let tint = match *segment {
            Seg::Health(i) => {
                if i < health_lit {
                    health_color
                } else {
                    OFF
                }
            }
            Seg::Beacon(i) => {
                if i < beacon_lit {
                    if beacon_fraction < 0.25 { RED } else { ui::ACCENT }
                } else {
                    OFF
                }
            }
            Seg::Ammo(i) => {
                set(&mut node.display, if (i as f32) < pips { Display::Flex } else { Display::None });
                if (i as f32) < lit_pips {
                    if ammo as f32 <= mag as f32 * 0.25 {
                        RED
                    } else {
                        AMBER
                    }
                } else {
                    OFF
                }
            }
            Seg::Slot(i) => {
                set(&mut node.display, if (i as usize) < owned.len() { Display::Flex } else { Display::None });
                if owned.get(i as usize) == Some(&index) { AMBER } else { OFF }
            }
            Seg::Gear(i) => {
                set(&mut node.display, if i < me.gear_left { Display::Flex } else { Display::None });
                CORAL
            }
            Seg::Blip(i) => match contacts.get(i as usize) {
                Some(contact) => {
                    let start = radar.center() - contact.diameter * 0.5;
                    set(&mut node.left, Val::Px((start + contact.offset.x).round()));
                    set(&mut node.top, Val::Px((start + contact.offset.y).round()));
                    set(&mut node.width, Val::Px(contact.diameter));
                    set(&mut node.height, Val::Px(contact.diameter));
                    if let Some(mut radius) = radius {
                        set(&mut *radius, if contact.round { BorderRadius::MAX } else { BorderRadius::ZERO });
                    }
                    contact.color
                }
                None => Color::NONE,
            },
            Seg::Tick(i) => {
                // Left, right, up, down.
                let (x, y, w, h) = match i {
                    0 => (-gap - 8.0, -1.0, 8.0, 2.0),
                    1 => (gap, -1.0, 8.0, 2.0),
                    2 => (-1.0, -gap - 8.0, 2.0, 8.0),
                    _ => (-1.0, gap, 2.0, 8.0),
                };
                set(&mut node.left, Val::Px(x.round()));
                set(&mut node.top, Val::Px(y.round()));
                set(&mut node.width, Val::Px(w));
                set(&mut node.height, Val::Px(h));
                if show_cross { cross_color } else { Color::NONE }
            }
            Seg::Mark(d, p) => {
                // Pops out big, then shrinks back in as it fades; bigger for headshots and kills.
                let life = if view.head_hit || view.limb_hit > 0.0 { 0.22 } else { 0.14 };
                let k = (view.hit / life).clamp(0.0, 1.0);
                let reach = if view.kill {
                    9.0
                } else if view.head_hit {
                    7.5
                } else {
                    6.0
                } + 5.0 * k;
                let (sx, sy) = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)][d as usize];
                let r = reach + p as f32 * 3.0;
                let size = if view.kill || view.head_hit { 4.0 } else { 3.0 };
                set(&mut node.left, Val::Px((sx * r - size * 0.5).round()));
                set(&mut node.top, Val::Px((sy * r - size * 0.5).round()));
                set(&mut node.width, Val::Px(size));
                set(&mut node.height, Val::Px(size));
                if view.hit > 0.0 && health.alive() {
                    let color = if view.kill {
                        RED
                    } else if view.head_hit || view.limb_hit > 0.0 {
                        Color::srgb(1.0, 0.85, 0.3)
                    } else {
                        Color::WHITE
                    };
                    color.with_alpha(k.sqrt())
                } else {
                    Color::NONE
                }
            }
            Seg::Orb => {
                // The sun slides from dawn to dusk; at night a pale moon sits at the end.
                let travel = if night { 1.0 } else { 1.0 - phase_fraction };
                set(&mut node.left, Val::Px((travel * (TRACK - 20.0)).round()));
                if night { Color::srgb(0.75, 0.85, 1.0) } else { Color::srgb(1.0, 0.93, 0.6) }
            }
        };
        set(&mut color.0, tint);
    }
}

/// Scope mask while aiming through magnified glass, and the stance figure.
fn scope_and_stance(
    view: Res<ViewState>,
    screen: Res<Screen>,
    images: Option<Res<ScopeImages>>,
    (players, subject): (Query<(&PlayerInput, Has<LocalPlayer>)>, Res<crate::view::ViewSubject>),
    mut overlay: Query<&mut Visibility, With<ScopeOverlay>>,
    mut glass: Query<&mut ImageNode, With<ScopeGlass>>,
    mut power: Query<(&mut Text, &mut Node), (With<ScopePower>, Without<StanceLimb>)>,
    mut limbs: Query<(&StanceLimb, &mut Node)>,
    killcam: Res<crate::killcam::KillCam>,
) {
    // A replay looking down the killer's scope shows its glass too (the view fills `scoped`
    // from the recording), also behind the end-of-match screen.
    let replay = killcam.playing() && view.scoped > 0.5;
    if let Ok(mut visibility) = overlay.single_mut() {
        let wanted = if replay || (view.scoped > 0.5 && matches!(*screen, Screen::None | Screen::Theater)) { Visibility::Inherited } else { Visibility::Hidden };
        set(&mut *visibility, wanted);
    }
    if let (Ok(mut glass), Some(images)) = (glass.single_mut(), images) {
        let kind = view.scope_kind;
        let handle = &images.0[(kind.clamp(1, 2) - 1) as usize];
        if glass.image != *handle {
            glass.image = handle.clone();
        }
    }
    if let Ok((mut text, mut node)) = power.single_mut() {
        set(&mut text.0, view.scope_power.map_or(String::new(), |zoom| format!("{zoom}X")));
        set(&mut node.display, if view.scope_power.is_some() { Display::Flex } else { Display::None });
    }
    let pick = subject.0.and_then(|e| players.get(e).ok()).or_else(|| players.iter().find(|(_, local)| *local));
    let Some((input, _)) = pick else { return };
    for (limb, mut node) in &mut limbs {
        // (left, top, width, height) for head, body, legs in each stance.
        let (x, y, w, h) = match (input.stance, limb.0) {
            (stance::PRONE, 0) => (20.0, 14.0, 6.0, 6.0),
            (stance::PRONE, 1) => (8.0, 16.0, 12.0, 5.0),
            (stance::PRONE, _) => (0.0, 17.0, 8.0, 4.0),
            (stance::CROUCH, 0) => (12.0, 4.0, 6.0, 6.0),
            (stance::CROUCH, 1) => (11.0, 10.0, 6.0, 7.0),
            (stance::CROUCH, _) => (7.0, 17.0, 10.0, 5.0),
            (_, 0) => (10.0, 0.0, 6.0, 6.0),
            (_, 1) => (10.0, 7.0, 6.0, 9.0),
            _ => (10.0, 16.0, 6.0, 8.0),
        };
        set(&mut node.left, Val::Px(x));
        set(&mut node.top, Val::Px(y));
        set(&mut node.width, Val::Px(w));
        set(&mut node.height, Val::Px(h));
    }
}

/// Frame rate and ping in the corner, when switched on in Settings.
fn net_stats(time: Res<Time<Real>>, settings: Res<crate::settings::Settings>, role: Res<NetRole>, ping: Res<oz_sim::net::Ping>, mut text: Query<(&mut Text, &mut Node), With<NetStats>>, mut fps: Local<f32>) {
    let Ok((mut text, mut node)) = text.single_mut() else {
        return;
    };
    set(&mut node.right, Val::Px(crate::tactical::RadarLayout::new(&settings, 0.0).size + 32.0));
    let dt = time.delta_secs().max(1e-4);
    *fps += (1.0 / dt - *fps) * 0.05;
    let wanted = if !settings.net_stats {
        String::new()
    } else if *role == NetRole::Client {
        format!("{:.0} FPS\n{} MS", *fps, ping.0)
    } else {
        format!("{:.0} FPS", *fps)
    };
    if text.0 != wanted {
        text.0 = wanted;
    }
}
