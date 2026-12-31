//! The armory: five classes, each with two weapons and their attachments, a
//! perk and a piece of gear, edited on one screen with the gun turning
//! beside the lists.
//!
//! * **In the lobby** every class can be edited. The five classes are tabs along
//!   the top (LB / RB, Q / E); below them is everything the class carries, one
//!   card per slot. Guns are one list, with chips to show only one kind;
//!   attachments are a card per slot that opens the list of parts that fit,
//!   each with what it makes better and worse, or a whole build in one press.
//!   The gun on the stage and the stat bars show whatever the cursor is on
//!   before you commit. B / Esc / right click goes back a page.
//! * **During a ranked match** the classes are locked: you can only choose which
//!   one to spawn with next (L / D-pad down opens the picker).
//!
//! Classes are saved in the settings file. The chosen class goes to the
//! authority as an ordinary `Loadout` command, attachments included, so
//! the host validates it like any other order.

use crate::{
    ClientSet,
    input::Controls,
    settings::Settings,
    showroom::Stage,
    ui::{self, Act, ActEvent, FocusRequest, Focused, Order, Screen, UiDirty},
};
use bevy::{ecs::hierarchy::ChildSpawnerCommands, prelude::*};
use oz_core::arsenal::{SLOT_COUNT, SLOTS, WeaponDef, WeaponState, load_speed, options, resolve};
use oz_core::kit::gun;
use oz_sim::prelude::*;

pub const CLASS_COUNT: usize = 5;
pub const CLASS_NAMES: [&str; CLASS_COUNT] = ["ASSAULT", "CLOSE QUARTERS", "MARKSMAN", "BREACHER", "RECON"];
const TABS: [&str; 5] = ["PRIMARY", "SECONDARY", "PERK", "GEAR", "STREAKS"];

/// The player's five classes: which one they spawn with, and the armory's place.
#[derive(Resource, Clone)]
pub struct Class {
    pub slots: [Loadout; CLASS_COUNT],
    /// The class to spawn with.
    pub active: usize,
    /// The armory's open tab: 0 primary, 1 secondary, 2 perk, 3 gear, 4 killstreaks.
    pub tab: u8,
    /// Which page of the armory is showing.
    pub page: Page,
    /// The kind of gun being browsed (`GunClass` as a number), or [`ALL_KINDS`].
    pub kind: u8,
    /// The attachment slot whose parts are listed.
    pub slot: u8,
    loaded: bool,
}

/// Where in the armory we are. B / Esc goes back up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// Everything the class carries, one card per slot (or, when classes are locked, the
    /// list of classes to spawn with).
    #[default]
    Class,
    /// What can go in a slot.
    Pick,
    /// A gun's attachment slots.
    Parts,
    /// The parts that fit one attachment slot.
    Options,
}

/// No filter on the kind of gun.
const ALL_KINDS: u8 = u8::MAX;

/// Ready-made sets of attachments: name, what it is for.
pub const BUILDS: [(&str, &str); 4] = [
    ("CLOSE UP", "QUICK TO RAISE AND TIGHT FROM THE HIP, FOR ROOMS AND CORNERS."),
    ("LONG RANGE", "FAR REACHING AND STEADY, WITH A MAGNIFIED SIGHT WHERE ONE FITS."),
    ("QUIET", "SUPPRESSED: STAYS OFF ENEMY RADAR, AND HANDLES WELL."),
    ("STANDARD", "THE GUN AS IT COMES."),
];

/// The parts of a ready-made build: slot by slot, what suits it best of what is `open`.
fn build_parts(def: &WeaponDef, content: &Content, build: u8, open: impl Fn(usize, usize) -> bool) -> [u8; SLOT_COUNT] {
    let mut parts = def.defaults;
    if build as usize >= BUILDS.len() - 1 {
        return parts;
    }
    let score = |parts: [u8; SLOT_COUNT]| {
        let r = resolve(def, &WeaponState { equipped: parts, ..default() }, &content.attachments);
        let ln = |v: f32| v.max(0.001).ln();
        let common = ln(r.damage) - ln(r.interval) * 0.5 - ln(r.recoil) * 0.5 - ln(r.reload) * 0.3 + ln(f32::from(r.mag)) * 0.2 + (r.burn + r.frost) * 0.01;
        common
            + match build {
                0 => ln(r.handling) * 2.6 - ln(r.spread) * 1.3 - if r.scope.magnifies() { 2.0 } else { 0.0 },
                1 => ln(r.range) * 1.6 - ln(r.recoil) * 0.9 - ln(r.spread * r.ads_spread) * 0.8 + ln(r.handling) * 0.3 + if r.ads_fov < 45.0 && !matches!(def.class, oz_core::arsenal::GunClass::Pistol | oz_core::arsenal::GunClass::Shotgun) { 0.5 } else { 0.0 },
                _ => ln(r.handling) * 1.4 - ln(r.recoil) * 0.4 + if r.quiet { 4.0 } else { 0.0 } - if r.scope.magnifies() { 0.6 } else { 0.0 },
            }
    };
    for slot in 0..SLOT_COUNT {
        let best = options(def, &content.attachments, slot).into_iter().filter(|(i, ..)| open(slot, *i)).map(|(i, ..)| {
            let mut with = parts;
            with[slot] = i as u8;
            (i as u8, score(with))
        });
        if let Some((i, _)) = best.max_by(|a, b| a.1.total_cmp(&b.1)) {
            parts[slot] = i;
        }
    }
    parts
}

/// What fitting `variant` changes against the slot's standard part: (words, is it good).
fn effects(def: &WeaponDef, content: &Content, parts: [u8; SLOT_COUNT], slot: usize, variant: u8) -> Vec<(String, bool)> {
    let with = |v: u8| {
        let mut p = parts;
        p[slot] = v;
        resolve(def, &WeaponState { equipped: p, ..default() }, &content.attachments)
    };
    let (a, b) = (with(0), with(variant));
    let mut out = Vec::new();
    if b.scope > a.scope {
        out.push(("MAGNIFIED".to_string(), true));
    }
    if b.quiet && !a.quiet {
        out.push(("OFF RADAR".to_string(), true));
    }
    if b.pierce && !a.pierce {
        out.push(("PIERCES".to_string(), true));
    }
    // (name, before, after, more is better)
    for (name, x, y, more) in [
        ("DAMAGE", a.damage * f32::from(a.pellets), b.damage * f32::from(b.pellets), true),
        ("RANGE", a.range, b.range, true),
        ("RECOIL", a.recoil, b.recoil, false),
        ("HIP SPREAD", a.spread, b.spread, false),
        ("AIMED SPREAD", a.ads_spread, b.ads_spread, false),
        ("HANDLING", a.handling, b.handling, true),
        ("RELOAD TIME", a.reload, b.reload, false),
        ("ROUNDS", f32::from(a.mag), f32::from(b.mag), true),
    ] {
        let change = (y / x.max(0.0001) - 1.0) * 100.0;
        if change.abs() >= 2.0 {
            out.push((format!("{change:+.0}% {name}"), (change > 0.0) == more));
        }
    }
    let kg = b.weight - a.weight;
    if kg.abs() >= 0.1 {
        out.push((format!("{kg:+.1} KG"), kg < 0.0));
    }
    // The good first.
    out.sort_by_key(|(_, good)| !good);
    out
}

impl Default for Class {
    fn default() -> Self {
        let class = |primary: usize, secondary: usize, perk: u8, gear: u8| Loadout { primary: primary as u8, secondary: secondary as u8, perk, gear, parts: None, streaks: [0; 3] };
        Self {
            slots: [
                class(gun::CARBINE, gun::PISTOL, 0, 0),
                class(gun::SMG, gun::PISTOL, 2, 3),
                class(gun::DMR, gun::REVOLVER, 3, 2),
                class(gun::SHOTGUN, gun::PISTOL, 1, 0),
                class(gun::SNIPER, gun::MACHINE_PISTOL, 5, 4),
            ],
            active: 0,
            tab: 0,
            page: Page::Class,
            kind: ALL_KINDS,
            slot: 0,
            loaded: false,
        }
    }
}

impl Class {
    /// The class this player spawns with.
    pub fn current(&self) -> Loadout {
        self.slots[self.active]
    }

    /// The weapon in a tab's slot (tabs 0 and 1) and its fitted parts.
    fn weapon(&self, tab: u8) -> (u8, [u8; SLOT_COUNT]) {
        let c = self.slots[self.active];
        let parts = c.parts.unwrap_or_default();
        if tab == 1 { (c.secondary, parts[1]) } else { (c.primary, parts[0]) }
    }
}

/// `primary,secondary,perk,gear;parts;parts`, one line per class in the settings file.
fn encode(loadout: &Loadout) -> String {
    let parts = loadout.parts.unwrap_or_default();
    let list = |p: &[u8; SLOT_COUNT]| p.iter().map(u8::to_string).collect::<Vec<_>>().join(",");
    let streaks = loadout.streaks.iter().map(u8::to_string).collect::<Vec<_>>().join(",");
    format!("{},{},{},{};{};{};{streaks}", loadout.primary, loadout.secondary, loadout.perk, loadout.gear, list(&parts[0]), list(&parts[1]))
}

fn decode(text: &str) -> Option<Loadout> {
    let mut sections = text.split(';');
    let head: Vec<u8> = sections.next()?.split(',').filter_map(|n| n.trim().parse().ok()).collect();
    let mut parts = [[0u8; SLOT_COUNT]; 2];
    for side in &mut parts {
        let values: Vec<u8> = sections.next()?.split(',').filter_map(|n| n.trim().parse().ok()).collect();
        if values.len() != SLOT_COUNT {
            return None;
        }
        side.copy_from_slice(&values);
    }
    let mut streaks = [0u8; 3];
    if let Some(section) = sections.next() {
        for (slot, value) in streaks.iter_mut().zip(section.split(',').filter_map(|n| n.trim().parse().ok())) {
            *slot = value;
        }
    }
    (head.len() == 4).then(|| Loadout { primary: head[0], secondary: head[1], perk: head[2], gear: head[3], parts: Some(parts), streaks })
}

fn is_gun(content: &Content, index: u8) -> bool {
    content.weapons.get(index as usize).is_some_and(|w| w.frame.is_some())
}

/// The parts on `def` with any that do not fit replaced by its defaults.
fn fitted(def: &WeaponDef, content: &Content, parts: [u8; SLOT_COUNT]) -> [u8; SLOT_COUNT] {
    std::array::from_fn(|slot| {
        let fits = options(def, &content.attachments, slot).iter().any(|(i, ..)| *i == parts[slot] as usize);
        if fits { parts[slot] } else { def.defaults[slot] }
    })
}

/// Is this gun one for the secondary slot (a sidearm or a launcher)?
fn secondary_gun(content: &Content, index: u8) -> bool {
    content.weapons.get(index as usize).is_some_and(|w| w.class.secondary())
}

/// Makes a class valid for this catalog: a real primary, a real secondary (a sidearm or a
/// launcher, never a second primary), parts that fit.
fn normalize(loadout: &mut Loadout, content: &Content) {
    let guns: Vec<u8> = (0..content.weapons.len() as u8).filter(|i| is_gun(content, *i)).collect();
    let primary = guns.iter().copied().find(|g| !secondary_gun(content, *g));
    let secondary = guns.iter().copied().find(|g| secondary_gun(content, *g));
    let (Some(primary), Some(secondary)) = (primary, secondary) else {
        return;
    };
    if !is_gun(content, loadout.primary) || secondary_gun(content, loadout.primary) {
        loadout.primary = primary;
    }
    if !is_gun(content, loadout.secondary) || !secondary_gun(content, loadout.secondary) {
        loadout.secondary = secondary;
    }
    loadout.perk = loadout.perk.min(content.perks.len().saturating_sub(1) as u8);
    loadout.gear = loadout.gear.min(content.gear.len().saturating_sub(1) as u8);
    let mut parts = loadout.parts.unwrap_or_else(|| [content.weapons[loadout.primary as usize].defaults, content.weapons[loadout.secondary as usize].defaults]);
    parts[0] = fitted(&content.weapons[loadout.primary as usize], content, parts[0]);
    parts[1] = fitted(&content.weapons[loadout.secondary as usize], content, parts[1]);
    loadout.parts = Some(parts);
    loadout.streaks = oz_sim::killstreak::chosen(loadout.streaks);
}

fn save(class: &Class, settings: &mut Settings) {
    settings.classes = class.slots.iter().map(encode).collect();
    settings.save();
}

/// Label for loadout input; the gunsmith runs after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct LoadoutInput;

pub struct LoadoutPlugin;

#[derive(Resource, Default)]
pub(crate) struct ArmoryCatalog(Option<(u8, Content)>);

impl ArmoryCatalog {
    pub(crate) fn content<'a>(&'a self, loaded: &'a Content) -> &'a Content {
        self.0.as_ref().map_or(loaded, |(_, catalog)| catalog)
    }
}

impl Plugin for LoadoutPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Class>()
            .init_resource::<ArmoryCatalog>()
            .add_systems(
                Update,
                (prepare_catalog, load, toggle, armory_actions, send_class, hold_primary)
                    .chain()
                    .in_set(LoadoutInput)
                    .in_set(ClientSet::Input)
                    .after(crate::input::ReadDevices)
                    .before(crate::menu::MenuActions)
                    .run_if(in_state(MatchPhase::Active)),
            )
            .add_systems(Update, (preview, scroll_armory).after(crate::menu::BuildScreens).in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)));
    }
}

fn prepare_catalog(state: Res<MatchState>, loaded: Res<Rules>, modes: Res<Modes>, mut catalog: ResMut<ArmoryCatalog>) {
    let selected = state.selected_rules(&loaded);
    let mode = (selected.pvp && selected.mode != loaded.mode).then_some(selected.mode);
    if catalog.0.as_ref().map(|(mode, _)| *mode) != mode {
        catalog.0 = mode.and_then(|mode| {
            let definition = modes.0.get(mode as usize)?;
            Some((mode, Content(std::sync::Arc::new((definition.catalog)(selected)))))
        });
    }
}

/// Reads the saved classes once, and fits them to the match's catalog.
fn load(mut class: ResMut<Class>, settings: Res<Settings>, (content, catalog): (Res<Content>, Res<ArmoryCatalog>), career: Res<crate::career::Career>, state: Res<MatchState>, rules: Res<Rules>) {
    if !class.loaded {
        class.loaded = true;
        for (slot, text) in class.slots.iter_mut().zip(&settings.classes) {
            if let Some(loadout) = decode(text) {
                *slot = loadout;
            }
        }
    }
    if state.selected_rules(&rules).pvp && (content.is_changed() || catalog.is_changed() || career.is_changed() || class.slots.iter().any(|s| s.parts.is_none())) {
        // Valid for this catalog. (Unlocks only bind in ranked: see `send`.)
        for slot in class.slots.iter_mut() {
            normalize(slot, catalog.content(&content));
        }
    }
}

fn toggle(controls: Res<Controls>, rules: Res<Rules>, state: Res<MatchState>, mut screen: ResMut<Screen>, mut request: ResMut<FocusRequest>, mut class: ResMut<Class>) {
    if controls.loadout && rules.pvp && !rules.extract && *screen == Screen::None && state.phase == Phase::Live {
        *screen = Screen::Loadout;
        request.0 = Some(Act::ClassPick(class.active as u8));
    }
    if *screen != Screen::Loadout && class.page != Page::Class {
        class.page = Page::Class;
    }
}

/// Classes are edited between matches, and in unranked play during them too (changes apply
/// on the next spawn); in a ranked match they are locked and can only be picked.
fn editable(state: &MatchState, ranked: bool) -> bool {
    state.phase != Phase::Live || !ranked
}

#[allow(clippy::too_many_arguments)]
fn armory_actions(
    mut events: MessageReader<ActEvent>,
    mut screen: ResMut<Screen>,
    mut class: ResMut<Class>,
    mut dirty: ResMut<UiDirty>,
    mut settings: ResMut<Settings>,
    mut request: ResMut<FocusRequest>,
    (content, career, rules, catalog): (Res<Content>, Res<crate::career::Career>, Res<Rules>, Res<ArmoryCatalog>),
    state: Res<MatchState>,
    mut players: Query<(&Player, &mut PlayerInput), With<LocalPlayer>>,
    mut orders: MessageWriter<CommandEvent>,
    mut fx: MessageWriter<FxEvent>,
    mut sounds: MessageWriter<crate::fx::PlaySfx>,
    focused: Res<Focused>,
) {
    if *screen != Screen::Loadout {
        return;
    }
    let rules = state.selected_rules(&rules);
    if !rules.pvp {
        class.page = Page::Class;
        *screen = Screen::Lobby;
        return;
    }
    let content = catalog.content(&content);
    let Ok((player, mut input)) = players.single_mut() else {
        return;
    };
    let ranked = rules.ranked;
    let edit = editable(&state, ranked);
    let mut changed = false;
    let mut leave = |class: &mut Class, settings: &mut Settings, screen: &mut Screen, send: bool| {
        if send {
            let mut loadout = class.current();
            // Ranked plays with what you have unlocked; everything else, with anything.
            if ranked {
                career.enforce(&mut loadout, content);
            }
            orders.write(CommandEvent { player: player.id, command: PlayerCommand::Loadout(loadout) });
            input.weapon = loadout.primary;
        }
        class.page = Page::Class;
        save(class, settings);
        *screen = if state.phase == Phase::Lobby { Screen::Lobby } else { Screen::None };
    };
    for ActEvent(act) in events.read() {
        let active = class.active;
        match act {
            Act::ClassPick(index) => {
                class.active = (*index as usize).min(CLASS_COUNT - 1);
                if !edit {
                    // Mid-match: this is the class for the next life.
                    fx.write(FxEvent::tell(player.id, format!("{} - NEXT SPAWN", CLASS_NAMES[class.active])));
                    leave(&mut class, &mut settings, &mut screen, true);
                    return;
                }
                class.page = Page::Class;
                request.0 = Some(Act::ClassPick(class.active as u8));
                changed = true;
                dirty.0 = true;
            }
            Act::ArmoryTab(tab) if edit => {
                class.tab = (*tab).min(TABS.len() as u8 - 1);
                open_tab(&mut class, &mut request);
                dirty.0 = true;
            }
            // The bumpers turn whatever row of tabs is on screen: classes, kinds of gun, or
            // attachment slots.
            Act::Tab(step) if edit => {
                match class.page {
                    Page::Class => {
                        class.active = (class.active as i32 + step).rem_euclid(CLASS_COUNT as i32) as usize;
                        request.0 = Some(match focused.0.clone() {
                            Some(act @ (Act::ArmoryTab(_) | Act::ArmoryParts(_))) => act,
                            _ => Act::ClassPick(class.active as u8),
                        });
                        changed = true;
                    }
                    Page::Pick if class.tab <= 1 => {
                        let kinds: Vec<u8> = std::iter::once(ALL_KINDS).chain(kinds_for(content, class.tab)).collect();
                        let at = kinds.iter().position(|k| *k == class.kind).unwrap_or(0) as i32;
                        class.kind = kinds[(at + step).rem_euclid(kinds.len() as i32) as usize];
                        request.0 = Some(first_shown(&class, content));
                    }
                    Page::Options => {
                        let (weapon, parts) = class.weapon(class.tab.min(1));
                        if let Some(def) = content.weapons.get(weapon as usize) {
                            let slots: Vec<u8> = (0..SLOT_COUNT as u8).filter(|s| options(def, &content.attachments, *s as usize).len() > 1).collect();
                            let at = slots.iter().position(|s| *s == class.slot).unwrap_or(0) as i32;
                            if !slots.is_empty() {
                                class.slot = slots[(at + step).rem_euclid(slots.len() as i32) as usize];
                                request.0 = Some(Act::ArmoryFit(class.slot, parts[class.slot as usize]));
                            }
                        }
                    }
                    _ => continue,
                }
                dirty.0 = true;
            }
            Act::ArmoryKind(kind) if edit => {
                class.kind = *kind;
                request.0 = Some(Act::ArmoryKind(*kind));
                dirty.0 = true;
            }
            Act::ArmoryParts(side) if edit => {
                class.tab = (*side).min(1);
                class.page = Page::Parts;
                let (weapon, _) = class.weapon(class.tab);
                let first = content.weapons.get(weapon as usize).and_then(|def| (0..SLOT_COUNT).find(|s| options(def, &content.attachments, *s).len() > 1)).unwrap_or(0);
                request.0 = Some(Act::ArmorySlot(first as u8));
                dirty.0 = true;
            }
            Act::ArmorySlot(slot) if edit => {
                class.slot = (*slot).min(SLOT_COUNT as u8 - 1);
                class.page = Page::Options;
                let (_, parts) = class.weapon(class.tab.min(1));
                request.0 = Some(Act::ArmoryFit(class.slot, parts[class.slot as usize]));
                dirty.0 = true;
            }
            Act::ArmoryItem(item) if edit => {
                let tab = class.tab;
                let slot = &mut class.slots[active];
                let mut parts = slot.parts.unwrap_or_default();
                match tab {
                    0 | 1 if is_gun(content, *item) && rules.ranked && !career.gun_unlocked(*item) => {
                        sounds.write(crate::fx::PlaySfx::ui(Sfx::UiDeny));
                        continue;
                    }
                    0 | 1 if is_gun(content, *item) => {
                        let (mine, other) = if tab == 0 { (slot.primary, slot.secondary) } else { (slot.secondary, slot.primary) };
                        let side = tab as usize;
                        if *item == other {
                            // Already in the other slot: the two swap places, parts and all.
                            parts.swap(0, 1);
                            if tab == 0 { slot.secondary = mine } else { slot.primary = mine }
                        } else if *item != mine {
                            parts[side] = content.weapons[*item as usize].defaults;
                        }
                        if tab == 0 {
                            slot.primary = *item
                        } else {
                            slot.secondary = *item
                        }
                        slot.parts = Some(parts);
                        // Chosen: back to the class, on the attachments for this gun.
                        class.page = Page::Class;
                        request.0 = Some(Act::ArmoryParts(tab));
                    }
                    2 | 3 => {
                        if tab == 2 {
                            slot.perk = (*item).min(content.perks.len().saturating_sub(1) as u8);
                        } else {
                            slot.gear = (*item).min(content.gear.len().saturating_sub(1) as u8);
                        }
                        // Chosen: back to the class.
                        class.page = Page::Class;
                        request.0 = Some(Act::ArmoryTab(tab));
                    }
                    4 if oz_sim::killstreak::def(*item).is_some() => {
                        // Toggle: up to three, at least one, kept cheapest first.
                        let mut picked: Vec<u8> = slot.streaks.iter().copied().filter(|id| *id != 0).collect();
                        if let Some(at) = picked.iter().position(|id| id == item) {
                            if picked.len() > 1 {
                                picked.remove(at);
                            }
                        } else {
                            if picked.len() >= 3 {
                                picked.pop();
                            }
                            picked.push(*item);
                        }
                        picked.sort_by_key(|id| oz_sim::killstreak::def(*id).map_or(0, |d| d.kills));
                        slot.streaks = [0; 3];
                        for (s, id) in slot.streaks.iter_mut().zip(picked) {
                            *s = id;
                        }
                    }
                    _ => {}
                }
                changed = true;
                dirty.0 = true;
            }
            Act::ArmoryFit(..) | Act::ArmoryBuild(_) if edit => {
                let side = class.tab.min(1) as usize;
                let (weapon, mut parts) = class.weapon(side as u8);
                let Some(def) = content.weapons.get(weapon as usize) else {
                    continue;
                };
                // Ranked: only what this gun's kills have unlocked.
                let open = |slot: usize, variant: usize| !ranked || career.part_unlocked(def, content, weapon, slot, variant as u8);
                match act {
                    Act::ArmoryFit(slot, variant) => {
                        let fits = options(def, &content.attachments, *slot as usize).iter().any(|(i, ..)| *i == *variant as usize);
                        if !fits || !open(*slot as usize, *variant as usize) {
                            sounds.write(crate::fx::PlaySfx::ui(Sfx::UiDeny));
                            continue;
                        }
                        parts[*slot as usize] = *variant;
                        class.page = Page::Parts;
                        request.0 = Some(Act::ArmorySlot(*slot));
                    }
                    Act::ArmoryBuild(build) => {
                        parts = build_parts(def, content, *build, open);
                        request.0 = Some(act.clone());
                    }
                    _ => {}
                }
                let slot = &mut class.slots[active];
                let mut all = slot.parts.unwrap_or_default();
                all[side] = parts;
                slot.parts = Some(all);
                changed = true;
                dirty.0 = true;
            }
            Act::Back if edit && class.page != Page::Class => {
                // Up one page, landing on what we came from.
                let (page, focus) = match class.page {
                    Page::Options => (Page::Parts, Act::ArmorySlot(class.slot)),
                    Page::Parts => (Page::Class, Act::ArmoryParts(class.tab)),
                    _ => (Page::Class, Act::ArmoryTab(class.tab)),
                };
                class.page = page;
                request.0 = Some(focus);
                dirty.0 = true;
            }
            Act::Deploy | Act::Back => {
                leave(&mut class, &mut settings, &mut screen, edit);
                return;
            }
            _ => {}
        }
    }
    if changed {
        save(&class, &mut settings);
    }
}

/// Opens the current tab's list, on what the slot holds now.
fn open_tab(class: &mut Class, request: &mut FocusRequest) {
    class.kind = ALL_KINDS;
    class.page = Page::Pick;
    request.0 = Some(tab_focus(class));
}

/// The kinds of gun the primary (0) or secondary (1) slot takes, in list order.
fn kinds_for(content: &Content, tab: u8) -> impl Iterator<Item = u8> {
    GUN_KINDS.into_iter().filter(move |kind| kind.secondary() == (tab == 1) && content.weapons.iter().any(|w| w.frame.is_some() && w.class == *kind)).map(|k| k as u8)
}

/// Where the cursor goes when the gun list is filtered: the gun held, if it is still
/// listed, else the first one.
fn first_shown(class: &Class, content: &Content) -> Act {
    let (held, _) = class.weapon(class.tab.min(1));
    let listed = |i: u8| class.kind == ALL_KINDS || content.weapons.get(i as usize).is_some_and(|w| w.class as u8 == class.kind);
    if listed(held) {
        return Act::ArmoryItem(held);
    }
    Act::ArmoryItem((0..content.weapons.len() as u8).find(|i| is_gun(content, *i) && listed(*i)).unwrap_or(held))
}

/// Where focus goes when a slot's list opens: the item it holds now.
fn tab_focus(class: &Class) -> Act {
    let c = class.slots[class.active];
    Act::ArmoryItem(match class.tab {
        0 => c.primary,
        1 => c.secondary,
        2 => c.perk,
        3 => c.gear,
        _ => c.streaks[0],
    })
}

/// Before a match starts the host always has the class you will spawn with. Ranked plays
/// with what your career has unlocked, so a lobby switched to ranked sends the class again,
/// fitted to your unlocks.
#[allow(clippy::too_many_arguments)]
fn send_class(
    class: Res<Class>,
    state: Res<MatchState>,
    rules: Res<Rules>,
    (content, career): (Res<Content>, Res<crate::career::Career>),
    players: Query<(Entity, &Player), With<LocalPlayer>>,
    mut orders: MessageWriter<CommandEvent>,
    mut sent: Local<Option<(Entity, Loadout)>>,
) {
    let Ok((entity, player)) = players.single() else {
        return;
    };
    if !rules.pvp || state.phase != Phase::Lobby || class.slots.iter().any(|s| s.parts.is_none()) {
        return;
    }
    let mut loadout = class.current();
    if rules.ranked {
        career.enforce(&mut loadout, &content);
    }
    if *sent != Some((entity, loadout)) {
        *sent = Some((entity, loadout));
        orders.write(CommandEvent { player: player.id, command: PlayerCommand::Loadout(loadout) });
    }
}

/// After a respawn the new class may have arrived: draw its primary.
fn hold_primary(class: Res<Class>, rules: Res<Rules>, mut players: Query<(&Health, &Arsenal, &mut PlayerInput), With<LocalPlayer>>, mut was_alive: Local<bool>) {
    let Ok((health, arsenal, mut input)) = players.single_mut() else {
        return;
    };
    let respawned = health.alive() && !*was_alive;
    *was_alive = health.alive();
    let primary = class.current().primary;
    // Scavenge: hold whatever you actually have.
    if rules.loot {
        if !arsenal.owns(input.weapon as usize) {
            input.weapon = arsenal.current;
        }
        return;
    }
    if rules.pvp && (respawned || !arsenal.owns(input.weapon as usize)) && arsenal.owns(primary as usize) {
        input.weapon = primary;
    }
}

fn set_text<F: bevy::ecs::query::QueryFilter>(query: &mut Query<&mut Text, F>, value: String) {
    if let Ok(mut text) = query.single_mut()
        && text.0 != value
    {
        text.0 = value;
    }
}

#[derive(Component, Clone, Copy)]
struct ArmoryFill(usize);

#[derive(Component, Clone, Copy)]
struct ArmoryDelta(usize);

#[derive(Component)]
struct ArmoryStats;

#[derive(Component)]
struct ArmoryList;

#[derive(Component)]
struct ArmoryStatValue(usize);

/// The description of the focused weapon, part, perk or gear.
#[derive(Component)]
struct ArmoryBlurb;

/// The name of the gun being previewed.
#[derive(Component)]
struct ArmoryTitle;

fn armory_panel(scroll: bool) -> impl Bundle {
    (
        Node {
            width: Val::Percent(100.0),
            flex_shrink: if scroll { 1.0 } else { 0.0 },
            min_height: if scroll { Val::Px(88.0) } else { Val::Auto },
            overflow: if scroll { Overflow::scroll_y() } else { Overflow::visible() },
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(6.0),
            padding: UiRect::all(Val::Px(14.0)),
            border: UiRect::left(Val::Px(3.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.045, 0.065, 0.9)),
        BorderColor::all(ui::ACCENT),
    )
}

fn gear_effect(gear: &GearDef) -> String {
    match gear.kind {
        GearKind::Frag { damage, radius } | GearKind::Mine { damage, radius } => format!("{damage:.0} DAMAGE  |  {radius:.1} M BLAST"),
        GearKind::Smoke { radius, seconds } | GearKind::Flash { radius, seconds } => format!("{radius:.1} M RADIUS  |  {seconds:.1} S"),
        GearKind::Stim { heal } => format!("{heal:.0} HEALTH  |  PUTS OUT FIRE"),
        GearKind::Knife { .. } => "LETHAL ON A DIRECT HIT IN VERSUS".into(),
        GearKind::Ammo { radius } => format!("{radius:.1} M RESUPPLY RADIUS"),
    }
}

/// The kinds of gun, in the order the armory lists them.
const GUN_KINDS: [oz_core::arsenal::GunClass; 7] = {
    use oz_core::arsenal::GunClass::*;
    [Rifle, Smg, Shotgun, Sniper, Lmg, Pistol, Launcher]
};

fn kind_name(kind: u8) -> &'static str {
    GUN_KINDS.iter().find(|k| **k as u8 == kind).map_or("GUNS", |k| k.name())
}

fn heading(parent: &mut ChildSpawnerCommands, text: impl Into<String>) {
    parent
        .spawn((Node { padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)), margin: UiRect::bottom(Val::Px(4.0)), ..default() }, BackgroundColor(Color::srgba(0.45, 0.88, 0.95, 0.16))))
        .with_children(|h| ui::label(h, text, 17.0, ui::ACCENT));
}

fn streak_names(loadout: &Loadout) -> String {
    loadout.streaks.iter().filter_map(|id| oz_sim::killstreak::def(*id)).map(|d| d.name).collect::<Vec<_>>().join(" / ")
}

/// What a class carries in kilograms, and the movement speed that leaves (perks included).
pub fn class_load(content: &Content, loadout: &Loadout) -> (f32, f32) {
    let parts = loadout.parts.unwrap_or_else(|| {
        let defaults = |i: u8| content.weapons.get(i as usize).map_or([0; SLOT_COUNT], |w| w.defaults);
        [defaults(loadout.primary), defaults(loadout.secondary)]
    });
    let count = content.gear.get(loadout.gear as usize).map_or(0, |g| g.count);
    let kg = content.load(&[(loadout.primary as usize, parts[0]), (loadout.secondary as usize, parts[1])], loadout.perk, loadout.gear, count);
    let perk = match content.perks.get(loadout.perk as usize).map(|p| p.effect) {
        Some(oz_core::content::PerkEffect::Speed(scale)) => scale,
        _ => 1.0,
    };
    (kg, load_speed(kg) * perk)
}

fn load_line(content: &Content, loadout: &Loadout) -> String {
    let (kg, speed) = class_load(content, loadout);
    format!("LOAD {kg:.1} KG   SPEED {:.0}%", speed * 100.0)
}

/// What a class slot holds, as one line.
fn slot_value(content: &Content, loadout: &Loadout, tab: u8) -> String {
    let name = |i: u8| content.weapons.get(i as usize).map_or("-", |w| w.name).to_string();
    match tab {
        0 => name(loadout.primary),
        1 => name(loadout.secondary),
        2 => content.perks.get(loadout.perk as usize).map_or("-", |p| p.name).to_string(),
        3 => content.gear.get(loadout.gear as usize).map_or("-".to_string(), |g| format!("{} x{}", g.name, g.count)),
        _ => streak_names(loadout),
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_loadout(mut commands: Commands, dirty: Res<UiDirty>, screen: Res<Screen>, class: Res<Class>, controls: Res<Controls>, content: Option<Res<Content>>, state: Option<Res<MatchState>>, career: Res<crate::career::Career>, rules: Option<Res<Rules>>, catalog: Res<ArmoryCatalog>) {
    let (Screen::Loadout, true, Some(content), Some(state), Some(rules)) = (&*screen, dirty.0, content, state, rules) else {
        return;
    };
    let content = catalog.content(&content);
    let ranked = state.selected_rules(&rules).ranked;
    let edit = editable(&state, ranked);
    let page = if edit { class.page } else { Page::Class };
    let c = class.slots[class.active];
    let (division, points) = career.division();
    let rank_summary = format!("LEVEL {}  ({:.0}%)      RANK {division} {points}", career.level(), career.progress() * 100.0);
    // Locks only show (and only bind) in ranked; everywhere else everything is open.
    let career = if ranked { career.clone() } else { crate::career::Career { xp: u32::MAX / 4, kills: vec![u32::MAX / 4; content.weapons.len()], ..career.clone() } };
    let career = &career;
    let mut order = Order::default();
    let order = &mut order;
    let pad = controls.gamepad;
    let full = Val::Percent(100.0);
    let (weapon, parts) = class.weapon(class.tab.min(1));
    let held_def = content.weapons.get(weapon as usize);
    let fitted_name = |def: &WeaponDef, parts: [u8; SLOT_COUNT], s: usize| options(def, &content.attachments, s).into_iter().find(|(i, ..)| *i == parts[s] as usize).map_or("-", |(_, n, ..)| n);

    ui::root(&mut commands, 0.0).with_children(|root| {
        // The title, and the five classes as tabs.
        root.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(24.0), right: Val::Px(24.0), top: Val::Px(12.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), ..default() }).with_children(|top| {
            top.spawn(Node { column_gap: Val::Px(20.0), align_items: AlignItems::FlexEnd, ..default() }).with_children(|line| {
                ui::label(line, "ARMORY", 34.0, ui::TEXT);
                ui::label(line, if edit { rank_summary } else { "RANKED: PICK THE CLASS FOR YOUR NEXT LIFE. EDIT THEM IN THE LOBBY.".into() }, 13.0, ui::DIM);
            });
            top.spawn(Node { column_gap: Val::Px(6.0), align_items: AlignItems::Center, ..default() }).with_children(|tabs| {
                let turns_classes = page == Page::Class && edit;
                if turns_classes {
                    ui::keycap(tabs, if pad { ui::pad_key("LB") } else { "Q" }, 13.0);
                }
                for (i, name) in CLASS_NAMES.iter().enumerate() {
                    ui::slim(tabs, order, format!("{}  {name}", i + 1), Act::ClassPick(i as u8), None, i == class.active, Val::Auto);
                }
                if turns_classes {
                    ui::keycap(tabs, if pad { ui::pad_key("RB") } else { "E" }, 13.0);
                }
            });
        });

        root.spawn(Node {
            position_type: PositionType::Absolute, left: Val::Px(24.0), top: Val::Px(104.0), bottom: Val::Px(62.0),
            width: Val::Percent(42.0), min_width: Val::Px(300.0), max_width: Val::Px(560.0), ..default()
        }).with_children(|column| {
            column.spawn((armory_panel(true), ArmoryList, bevy::ui::RelativeCursorPosition::default())).with_children(|panel| { match page {
                Page::Class => {
                    for t in 0..TABS.len() as u8 {
                        // What is in the slot, its name over it.
                        let head = |card: &mut ChildSpawnerCommands| {
                            ui::label(card, TABS[t as usize], 12.0, ui::ACCENT);
                            ui::label(card, slot_value(content, &c, t), 18.0, ui::TEXT);
                        };
                        if !edit {
                            panel.spawn(Node { flex_direction: FlexDirection::Column, padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)), ..default() }).with_children(head);
                            continue;
                        }
                        ui::card(panel, order, Act::ArmoryTab(t), full, head);
                        if t <= 1 {
                            // Its attachments, indented under it.
                            let (weapon, parts) = class.weapon(t);
                            let Some(def) = content.weapons.get(weapon as usize) else { continue };
                            let slots = (0..SLOT_COUNT).filter(|s| options(def, &content.attachments, *s).len() > 1).count();
                            let on: Vec<&str> = (0..SLOT_COUNT).filter(|s| parts[*s] != 0).map(|s| fitted_name(def, parts, s)).collect();
                            panel.spawn(Node { width: full, padding: UiRect::left(Val::Px(26.0)), margin: UiRect::bottom(Val::Px(5.0)), flex_shrink: 0.0, ..default() }).with_children(|indent| {
                                ui::card(indent, order, Act::ArmoryParts(t), full, |card| {
                                    ui::label(card, format!("ATTACHMENTS  {}/{slots}", on.len()), 14.0, ui::TEXT);
                                    ui::label(card, if on.is_empty() { "NONE FITTED".to_string() } else { on.join(", ") }, 12.0, ui::DIM);
                                });
                            });
                        }
                    }
                }
                Page::Pick if class.tab <= 1 => {
                    heading(panel, format!("CHOOSE A {}", TABS[class.tab as usize]));
                    // Chips to show one kind of gun only.
                    panel.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(4.0), row_gap: Val::Px(4.0), align_items: AlignItems::Center, margin: UiRect::bottom(Val::Px(4.0)), flex_shrink: 0.0, ..default() }).with_children(|chips| {
                        ui::keycap(chips, if pad { ui::pad_key("LB") } else { "Q" }, 13.0);
                        ui::slim(chips, order, "ALL", Act::ArmoryKind(ALL_KINDS), None, class.kind == ALL_KINDS, Val::Auto);
                        for kind in kinds_for(content, class.tab) {
                            ui::slim(chips, order, kind_name(kind), Act::ArmoryKind(kind), None, class.kind == kind, Val::Auto);
                        }
                        ui::keycap(chips, if pad { ui::pad_key("RB") } else { "E" }, 13.0);
                    });
                    let other = if class.tab == 0 { c.secondary } else { c.primary };
                    for kind in kinds_for(content, class.tab).filter(|k| class.kind == ALL_KINDS || class.kind == *k) {
                        ui::label(panel, kind_name(kind), 13.0, ui::ACCENT);
                        for (i, def) in content.weapons.iter().enumerate().filter(|(_, w)| w.frame.is_some() && w.class as u8 == kind) {
                            let i = i as u8;
                            let locked = !career.gun_unlocked(i);
                            let tag = if locked {
                                format!("   LOCKED  LV {}", crate::career::gun_level(i))
                            } else if i == other {
                                "   (SWAP)".to_string()
                            } else if i == weapon {
                                "   EQUIPPED".to_string()
                            } else {
                                String::new()
                            };
                            ui::slim(panel, order, format!("{}{tag}", def.name), Act::ArmoryItem(i), None, i == weapon, full);
                        }
                    }
                }
                Page::Pick => {
                    heading(panel, if class.tab == 4 { "CHOOSE UP TO THREE STREAKS".to_string() } else { format!("CHOOSE {}", TABS[class.tab as usize]) });
                    let mut item = |id: u8, name: String, note: String, on: bool| {
                        ui::card(panel, order, Act::ArmoryItem(id), full, |card| {
                            ui::label(card, if on { format!("{name}   EQUIPPED") } else { name }, 17.0, if on { ui::GOOD } else { ui::TEXT });
                            ui::label(card, note, 12.0, ui::DIM);
                        });
                    };
                    match class.tab {
                        2 => {
                            for (i, perk) in content.perks.iter().enumerate() {
                                item(i as u8, perk.name.to_string(), perk.blurb.to_string(), i as u8 == c.perk);
                            }
                        }
                        3 => {
                            for (i, gear) in content.gear.iter().enumerate() {
                                item(i as u8, format!("{}  x{}", gear.name, gear.count), gear.blurb.to_string(), i as u8 == c.gear);
                            }
                        }
                        _ => {
                            for def in oz_sim::killstreak::STREAKS.iter() {
                                item(def.id, format!("{}  -  {} KILLS", def.name, def.kills), def.blurb.to_string(), c.streaks.contains(&def.id));
                            }
                        }
                    }
                }
                Page::Parts => {
                    if let Some(def) = held_def {
                        heading(panel, format!("{}  -  ATTACHMENTS", def.name));
                        ui::label(panel, "QUICK BUILDS", 13.0, ui::ACCENT);
                        panel.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(4.0), row_gap: Val::Px(4.0), margin: UiRect::bottom(Val::Px(6.0)), flex_shrink: 0.0, ..default() }).with_children(|chips| {
                            for (i, (name, _)) in BUILDS.iter().enumerate() {
                                let on = parts == build_parts(def, content, i as u8, |s, v| career.part_unlocked(def, content, weapon, s, v as u8));
                                ui::slim(chips, order, *name, Act::ArmoryBuild(i as u8), None, on, Val::Auto);
                            }
                        });
                        for (s, name) in SLOTS.iter().enumerate() {
                            let choices = options(def, &content.attachments, s);
                            if choices.len() < 2 {
                                continue;
                            }
                            let open = choices.iter().filter(|(i, ..)| career.part_unlocked(def, content, weapon, s, *i as u8)).count();
                            let count = if open < choices.len() { format!("{open} OF {} UNLOCKED", choices.len()) } else { format!("{} PARTS", choices.len()) };
                            let on = parts[s] != 0;
                            ui::card(panel, order, Act::ArmorySlot(s as u8), full, |card| {
                                ui::label(card, format!("{name}   -   {count}"), 12.0, ui::ACCENT);
                                ui::label(card, fitted_name(def, parts, s), 17.0, if on { ui::GOOD } else { ui::TEXT });
                            });
                        }
                    }
                }
                Page::Options => {
                    if let Some(def) = held_def {
                        let s = class.slot as usize;
                        panel.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|line| {
                            ui::keycap(line, if pad { ui::pad_key("LB") } else { "Q" }, 13.0);
                            ui::label(line, format!("{}  -  {}", def.name, SLOTS[s]), 17.0, ui::ACCENT);
                            ui::keycap(line, if pad { ui::pad_key("RB") } else { "E" }, 13.0);
                        });
                        for (rank, (i, name, blurb, _)) in options(def, &content.attachments, s).into_iter().enumerate() {
                            let on = parts[s] as usize == i;
                            let locked = !career.part_unlocked(def, content, weapon, s, i as u8);
                            ui::card(panel, order, Act::ArmoryFit(s as u8, i as u8), full, |card| {
                                let (tag, color) = if on { ("   FITTED".to_string(), ui::GOOD) } else if locked { (format!("   LOCKED: {} KILLS WITH THIS GUN", crate::career::Career::part_kills(rank)), ui::DIM) } else { (String::new(), ui::TEXT) };
                                ui::label(card, format!("{name}{tag}"), 17.0, color);
                                let changes = effects(def, content, parts, s, i as u8);
                                if changes.is_empty() {
                                    ui::label(card, blurb, 12.0, ui::DIM);
                                } else {
                                    card.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(12.0), ..default() }).with_children(|line| {
                                        for (words, good) in changes {
                                            ui::label(line, words, 12.0, if good { ui::GOOD } else { ui::WARN });
                                        }
                                    });
                                }
                            });
                        }
                    }
                }
            }
            });
        });

        // Under the gun: its name, what it is, and its numbers.
        root.spawn(Node { position_type: PositionType::Absolute, right: Val::Px(24.0), bottom: Val::Px(62.0), width: Val::Percent(46.0), max_width: Val::Px(620.0), ..default() }).with_children(|column| {
            column.spawn(armory_panel(false)).with_children(|panel| {
                panel.spawn((ArmoryTitle, Text::new(""), TextFont { font_size: FontSize::Px(22.0), ..default() }, TextColor(ui::ACCENT)));
                panel.spawn((ArmoryBlurb, Text::new(""), TextFont { font_size: FontSize::Px(15.0), ..default() }, TextColor(ui::TEXT)));
                // Two columns of bars.
                panel.spawn((ArmoryStats, Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(18.0), row_gap: Val::Px(3.0), margin: UiRect::top(Val::Px(4.0)), ..default() })).with_children(|stats| {
                    for (index, name) in crate::gunsmith::BARS.iter().enumerate() {
                        stats.spawn(Node { width: Val::Percent(48.0), column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() }).with_children(|row| {
                            row.spawn((Text::new(*name), TextFont { font_size: FontSize::Px(13.0), ..default() }, TextColor(ui::TEXT), Node { width: Val::Px(78.0), flex_shrink: 0.0, ..default() }));
                            row.spawn((Node { flex_grow: 1.0, min_width: Val::Px(12.0), height: Val::Px(8.0), ..default() }, BackgroundColor(Color::srgba(0.13, 0.21, 0.26, 0.95)))).with_children(|track| {
                                track.spawn((ArmoryFill(index), Node { position_type: PositionType::Absolute, height: Val::Percent(100.0), ..default() }, BackgroundColor(ui::ACCENT)));
                                track.spawn((ArmoryDelta(index), Node { position_type: PositionType::Absolute, height: Val::Percent(100.0), ..default() }, BackgroundColor(ui::GOOD)));
                            });
                            row.spawn((ArmoryStatValue(index), Text::new(""), TextFont { font_size: FontSize::Px(13.0), ..default() }, TextColor(ui::TEXT), TextLayout::justify(Justify::Right), Node { width: Val::Px(62.0), flex_shrink: 0.0, ..default() }));
                        });
                    }
                });
            });
        });

        // Footer: button prompts.
        root.spawn(Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(14.0),
            left: Val::Px(24.0),
            right: Val::Px(24.0),
            column_gap: Val::Px(8.0),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|bottom| {
            ui::sized_button(bottom, order, "BACK", Act::Back, None, Val::Px(110.0));
            let accept = match page {
                Page::Class if !edit => "SPAWN WITH IT",
                Page::Class => "CHANGE",
                Page::Parts => "OPEN",
                Page::Options => "FIT",
                Page::Pick => "CHOOSE",
            };
            let tabs = match page {
                Page::Class if edit => "CLASS",
                Page::Pick if class.tab <= 1 => "KIND",
                Page::Options => "SLOT",
                _ => "",
            };
            let mut keys = vec![(if pad { ui::pad_key("A") } else { "ENTER / CLICK" }, accept), (if pad { ui::pad_key("B") } else { "ESC / RIGHT CLICK" }, "BACK")];
            if !tabs.is_empty() {
                keys.push((if pad { "BUMPERS" } else { "Q E" }, tabs));
            }
            keys.push(if pad { ("RIGHT STICK", "TURN") } else { ("DRAG", "TURN") });
            keys.push(if pad { ("LT RT", "ZOOM") } else { ("WHEEL", "ZOOM") });
            for (key, what) in keys {
                ui::keycap(bottom, key, 12.0);
                ui::label(bottom, what, 12.0, ui::DIM);
            }
            bottom.spawn(Node { flex_grow: 1.0, ..default() });
            let done = if !edit {
                "CLOSE"
            } else if state.phase == Phase::Lobby {
                "DONE"
            } else {
                "DEPLOY"
            };
            ui::sized_button(bottom, order, done, Act::Deploy, None, Val::Px(180.0));
        });
    });
}

fn scroll_armory(
    focused: Res<Focused>,
    controls: Res<Controls>,
    wheel: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    mut list: Query<(&ComputedNode, &UiGlobalTransform, &bevy::ui::RelativeCursorPosition, &mut ScrollPosition, &Children), With<ArmoryList>>,
    buttons: Query<(&ui::Clickable, &ComputedNode, &UiGlobalTransform)>,
) {
    let Ok((area, transform, cursor, mut offset, children)) = list.single_mut() else { return };
    let max_scroll = ((area.content_size().y - area.size().y) * area.inverse_scale_factor).max(0.0);
    let mut y = offset.y;
    if wheel.delta.y != 0.0 && cursor.cursor_over() {
        y -= wheel.delta.y * if wheel.unit == bevy::input::mouse::MouseScrollUnit::Line { 44.0 } else { 1.0 };
    } else if focused.is_changed() && (controls.gamepad || controls.ui.up || controls.ui.down)
        && let Some(action) = &focused.0
        && let Some((_, item, at)) = children.iter().filter_map(|id| buttons.get(id).ok()).find(|(button, ..)| button.act == *action)
    {
        let delta = at.translation.y - transform.translation.y;
        let limit = ((area.size().y - item.size().y) * 0.5).max(0.0);
        y += (delta - delta.clamp(-limit, limit)) * area.inverse_scale_factor;
    }
    let y = y.clamp(0.0, max_scroll);
    if y != offset.y {
        offset.y = y;
    }
}

/// Every frame: put whatever is under the cursor on the stage and in the card.
#[allow(clippy::too_many_arguments)]
fn preview(
    screen: Res<Screen>,
    focused: Res<Focused>,
    class: Res<Class>,
    (content, catalog): (Res<Content>, Res<ArmoryCatalog>),
    (state, rules, career): (Res<MatchState>, Res<Rules>, Res<crate::career::Career>),
    players: Query<&Player, With<LocalPlayer>>,
    mut stage: ResMut<Stage>,
    mut fills: Query<(&ArmoryFill, &mut Node), Without<ArmoryDelta>>,
    mut deltas: Query<(&ArmoryDelta, &mut Node, &mut BackgroundColor), Without<ArmoryFill>>,
    mut stats: Query<&mut Node, (With<ArmoryStats>, Without<ArmoryDelta>, Without<ArmoryFill>)>,
    (mut blurb, mut title, mut values): (
        Query<&mut Text, (With<ArmoryBlurb>, Without<ArmoryTitle>)>,
        Query<&mut Text, (With<ArmoryTitle>, Without<ArmoryBlurb>)>,
        Query<(&ArmoryStatValue, &mut Text), (Without<ArmoryTitle>, Without<ArmoryBlurb>)>,
    ),
) {
    if *screen != Screen::Loadout {
        return;
    }
    let content = catalog.content(&content);
    let team = players.single().map_or(0, |p| p.team);
    let edit = editable(&state, state.selected_rules(&rules).ranked);
    let page = if edit { class.page } else { Page::Class };
    let operator = |index: usize| {
        let c = class.slots[index];
        Stage::Operator { team, weapon: Some((c.primary, c.parts.unwrap_or_default()[0])) }
    };

    // The class pages: the operator holding the class's primary, and the class in words.
    let class_view = page == Page::Class && !matches!(focused.0, Some(Act::ArmoryTab(0 | 1) | Act::ArmoryParts(_)));
    if let Ok(mut stats) = stats.single_mut() {
        let visible = !class_view && (page == Page::Class || class.tab <= 1);
        let display = if visible { Display::Flex } else { Display::None };
        if stats.display != display {
            stats.display = display;
        }
    }
    if class_view {
        let index = match (&focused.0, page) {
            (Some(Act::ClassPick(i)), Page::Class) => *i as usize,
            _ => class.active,
        }
        .min(CLASS_COUNT - 1);
        let wanted = operator(index);
        if *stage != wanted {
            *stage = wanted;
        }
        let c = class.slots[index];
        let (head, body) = match (&focused.0, page) {
            (Some(Act::ArmoryTab(t)), Page::Class) if *t >= 2 => {
                let text = match t {
                    2 => content.perks.get(c.perk as usize).map_or(String::new(), |p| p.blurb.to_string()),
                    3 => content.gear.get(c.gear as usize).map_or(String::new(), |g| format!("{}\n{}", g.blurb, gear_effect(g))),
                    _ => c.streaks.iter().filter_map(|id| oz_sim::killstreak::def(*id)).map(|d| format!("{:>2} KILLS  {}", d.kills, d.name)).collect::<Vec<_>>().join("\n"),
                };
                (format!("{}: {}", TABS[*t as usize], slot_value(content, &c, *t)), format!("{text}\n{}", load_line(content, &c)))
            }
            _ => {
                let mut lines: Vec<String> = (0..TABS.len() as u8).map(|t| format!("{:<10} {}", TABS[t as usize], slot_value(content, &c, t))).collect();
                if let Some(perk) = content.perks.get(c.perk as usize) {
                    lines.push(format!("\n{}", perk.blurb));
                }
                lines.push(load_line(content, &c));
                (format!("{}  {}", index + 1, CLASS_NAMES[index]), lines.join("\n"))
            }
        };
        set_text(&mut title, head);
        set_text(&mut blurb, body);
        return;
    }

    // Perk, gear and streak lists: the operator, and the description of the focused item.
    if matches!(page, Page::Pick) && class.tab >= 2 {
        let wanted = operator(class.active);
        if *stage != wanted {
            *stage = wanted;
        }
        let selected = tab_focus(&class);
        let item = focused.0.as_ref().filter(|action| matches!(action, Act::ArmoryItem(_))).unwrap_or(&selected);
        let (head, body) = match (item, class.tab) {
            (Act::ArmoryItem(i), 3) => content.gear.get(*i as usize).map_or((String::new(), String::new()), |g| {
                let with = Loadout { gear: *i, ..class.slots[class.active] };
                (format!("{}  x{}", g.name, g.count), format!("{}\n{}\n{:.1} KG OF GEAR  |  {}", g.blurb, gear_effect(g), g.weight * g.count as f32, load_line(content, &with)))
            }),
            (Act::ArmoryItem(i), 2) => content.perks.get(*i as usize).map_or((String::new(), String::new()), |p| {
                let with = Loadout { perk: *i, ..class.slots[class.active] };
                (p.name.to_string(), format!("{}\n{}", p.blurb, load_line(content, &with)))
            }),
            (Act::ArmoryItem(i), _) => oz_sim::killstreak::def(*i).map_or((String::new(), String::new()), |d| {
                let equipped = &class.slots[class.active].streaks;
                let use_status = if equipped.contains(i) { "EQUIPPED" } else { "AVAILABLE" };
                let count = equipped.iter().filter(|id| **id != 0).count();
                (d.name.to_string(), format!("{} KILLS  |  {use_status}  |  {count}/3 REWARDS\n{}", d.kills, d.blurb))
            }),
            _ => (String::new(), String::new()),
        };
        set_text(&mut title, head);
        set_text(&mut blurb, body);
        return;
    }

    // Guns: the one under the cursor turning on the stage, with its numbers against what it replaces.
    let side = match (&focused.0, page) {
        (Some(Act::ArmoryTab(t) | Act::ArmoryParts(t)), Page::Class) => *t,
        _ => class.tab,
    }
    .min(1);
    let (current, current_parts) = class.weapon(side);
    let (weapon, parts, description) = match &focused.0 {
        Some(Act::ArmoryItem(i)) if is_gun(content, *i) => {
            let def = &content.weapons[*i as usize];
            let parts = if *i == current { current_parts } else { def.defaults };
            (*i, parts, format!("{}  -  {}", def.class.name(), def.blurb))
        }
        Some(Act::ArmoryFit(s, variant)) => {
            let def = &content.weapons[current as usize];
            let text = options(def, &content.attachments, *s as usize).into_iter().find(|(i, ..)| *i == *variant as usize).map_or(String::new(), |(_, name, text, _)| format!("{name}: {text}"));
            let mut parts = current_parts;
            parts[*s as usize] = *variant;
            (current, parts, text)
        }
        Some(Act::ArmorySlot(s)) => {
            let def = &content.weapons[current as usize];
            let text = options(def, &content.attachments, *s as usize).into_iter().find(|(i, ..)| *i == current_parts[*s as usize] as usize).map_or(String::new(), |(_, name, text, _)| format!("{name}: {text}"));
            (current, current_parts, text)
        }
        Some(Act::ArmoryBuild(b)) => {
            let def = &content.weapons[current as usize];
            let ranked = state.selected_rules(&rules).ranked;
            let parts = build_parts(def, content, *b, |s, v| !ranked || career.part_unlocked(def, content, current, s, v as u8));
            let names: Vec<&str> = (0..SLOT_COUNT).filter(|s| parts[*s] != 0).filter_map(|s| options(def, &content.attachments, s).into_iter().find(|(i, ..)| *i == parts[s] as usize).map(|(_, n, ..)| n)).collect();
            (current, parts, format!("{}\n{}", BUILDS[*b as usize].1, if names.is_empty() { "NO ATTACHMENTS".to_string() } else { names.join(", ") }))
        }
        _ => (current, current_parts, content.weapons.get(current as usize).map_or(String::new(), |d| d.blurb.to_string())),
    };
    let wanted = Stage::Armory { weapon, parts };
    if *stage != wanted {
        *stage = wanted;
    }
    let Some(def) = content.weapons.get(weapon as usize) else {
        return;
    };
    let stats = resolve(def, &WeaponState { equipped: parts, ..default() }, &content.attachments);
    set_text(&mut title, def.name.to_string());
    // The class as it would be with this gun in the slot: what it weighs and how fast it moves.
    let mut with = class.slots[class.active];
    let mut both = with.parts.unwrap_or_default();
    if side == 0 {
        with.primary = weapon;
        both[0] = parts;
    } else {
        with.secondary = weapon;
        both[1] = parts;
    }
    with.parts = Some(both);
    set_text(&mut blurb, format!("{description}\nRELOAD {:.2} S   CLASS {}", stats.reload, load_line(content, &with)));
    let bar_values = crate::gunsmith::bars(&stats);
    for (value, mut text) in &mut values {
        let label = match value.0 {
            0 if stats.pellets > 1 => format!("{:.0} x {}", stats.damage, stats.pellets),
            0 => format!("{:.0}", stats.damage),
            1 => format!("{:.0} M", stats.range),
            2 | 3 => format!("{:.0}%", bar_values[value.0] * 100.0),
            4 => format!("{:.0}%", stats.handling * 100.0),
            5 => format!("{:.0} RPM", 60.0 / stats.interval.max(0.01)),
            6 => format!("{:.1} KG", stats.weight),
            _ => stats.mag.to_string(),
        };
        if text.0 != label {
            text.0 = label;
        }
    }
    show_bars(content, current, current_parts, weapon, parts, &mut fills, &mut deltas);
}

/// Stat bars for `then`, with the difference from `now` in green (better) or red (worse).
fn show_bars(
    content: &Content,
    now_weapon: u8,
    now_parts: [u8; SLOT_COUNT],
    weapon: u8,
    parts: [u8; SLOT_COUNT],
    fills: &mut Query<(&ArmoryFill, &mut Node), Without<ArmoryDelta>>,
    deltas: &mut Query<(&ArmoryDelta, &mut Node, &mut BackgroundColor), Without<ArmoryFill>>,
) {
    let (Some(a), Some(b)) = (content.weapons.get(now_weapon as usize), content.weapons.get(weapon as usize)) else {
        return;
    };
    let state_of = |parts: [u8; SLOT_COUNT]| WeaponState { equipped: parts, ..default() };
    let now = crate::gunsmith::bars(&resolve(a, &state_of(now_parts), &content.attachments));
    let then = crate::gunsmith::bars(&resolve(b, &state_of(parts), &content.attachments));
    for (fill, mut node) in fills.iter_mut() {
        let width = Val::Percent(now[fill.0].min(then[fill.0]) * 100.0);
        if node.width != width {
            node.width = width;
        }
    }
    for (delta, mut node, mut color) in deltas.iter_mut() {
        let (x, y) = (now[delta.0], then[delta.0]);
        node.left = Val::Percent(x.min(y) * 100.0);
        node.width = Val::Percent((y - x).abs() * 100.0);
        color.0 = if crate::gunsmith::better(delta.0, x, y) { ui::GOOD } else { ui::WARN };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every ready-made build is made of parts that fit, does what it says, and every part
    /// listed says what it changes.
    #[test]
    fn builds_fit_every_gun_and_do_what_they_say() {
        let catalog = oz_core::content::Catalog { weapons: oz_core::kit::standard_guns(), attachments: oz_core::arsenal::standard_attachments(), ..default() };
        let content = Content(std::sync::Arc::new(catalog));
        for def in &content.weapons {
            let stats = |b| resolve(def, &WeaponState { equipped: build_parts(def, &content, b, |_, _| true), ..default() }, &content.attachments);
            for b in 0..BUILDS.len() as u8 {
                let parts = build_parts(def, &content, b, |_, _| true);
                assert_eq!(fitted(def, &content, parts), parts, "{} {}", def.name, BUILDS[b as usize].0);
            }
            assert!(stats(0).handling >= stats(1).handling && stats(1).range >= stats(0).range, "{}", def.name);
            let can_be_quiet = options(def, &content.attachments, 1).iter().any(|(i, ..)| content.attachments[1][*i].mods.quiet);
            assert!(!can_be_quiet || stats(2).quiet, "{}", def.name);
        }
    }

    #[test]
    fn classes_round_trip_through_text() {
        let loadout = Loadout { primary: 3, secondary: 0, perk: 4, gear: 2, parts: Some([[1, 0, 2, 0, 1, 0, 3], [0; SLOT_COUNT]]), streaks: [1, 3, 5] };
        assert_eq!(decode(&encode(&loadout)), Some(loadout));
        assert_eq!(decode(&format!("{};2", encode(&loadout))), Some(loadout));
        assert_eq!(decode("garbage"), None);
    }
}
