//! Extraction: a squad of up to four (bots fill the empty seats) is set down by helicopter in
//! a neon city held by patrolling hostiles (the terrorist hunt's sentries), scavenges it for
//! valuables, and has to get out on one of the pickups to keep what it carries. What gets out
//! is banked; between rounds the squad spends it on guns, upgrades, armour, a bigger bag and an
//! ability, picks the next contract, and goes in again - to a new city, harder each time, for
//! as long as the squad keeps getting out.
//!
//! * **A living city.** Passers-by stroll the streets and parks (unarmed: they run from
//!   gunfire), police walk the beat, and every tower is held by its own security, more and
//!   better armed the higher you climb, with a boss on the top floor guarding the best loot.
//!   Every building can be walked into; shops have tills to rob.
//! * **Heat.** The squad starts clean: the police leave it alone. Hurting a passer-by or the
//!   police, or robbing a shop, makes it WANTED - the police hunt it down - and from there the
//!   heat climbs over time and with every kill and helicopter: HUNTED (armoured units arrive)
//!   and LOCKDOWN (everyone converges). Tower security fights anyone who comes in, but a fight
//!   in a tower only slowly raises the heat.
//! * **Three pickups.** An early helicopter (four minutes in), the main one (nine) and a last
//!   chance (fourteen), each on its own landing pad. Each one flies in (twenty seconds), sets
//!   down and waits thirty seconds for the squad to hold the pad, then lifts off with whoever
//!   is aboard - early, as soon as everyone still in the city is on the pad. Anyone left when
//!   the last one goes is lost.
//! * **Loot at risk.** Valuables go in your bag, which only holds so much. Downed robots can be
//!   revived; the dead drop their bag for a teammate to pick up. Only what gets out is
//!   banked, shared out across the crew. Nobody out means the run is over.
//! * **Endless and fair.** Hostiles grow in number, accuracy and toughness every round, the
//!   loot is worth more, and the shop's prices creep up; the squad grows stronger with what it
//!   earns.
//!
//! Everything here is authority-side; the state the HUD and the shop need rides in
//! [`MatchState::extract`].

use crate::{
    bots::Bot,
    loot::{Loot, Pickup},
    net::NetIds,
    player::{Arsenal, Health, Mover, Player, PlayerInput},
    session::{Content, Map, MatchEntity, Relaunch, Statics},
    sim_dt,
    state::{CommandEvent, FxEvent, MatchPhase, MatchState, Phase, PlayerCommand, Rules, SimRng},
    SimSet,
};
use bevy::prelude::*;
use oz_core::{
    arsenal::GunClass,
    content::Catalog,
    synth::Sfx,
    weapon_progression::{UpgradeTrack, WeaponProgression},
    worldgen::{Weather, WorldRecipe},
};
use serde::{Deserialize, Serialize};

/// Is this an extraction match?
pub fn extraction(rules: Option<Res<Rules>>) -> bool {
    rules.is_some_and(|r| r.extract)
}

/// `PlayerCommand::Mode` codes for extraction. Shop items are [`shop`] codes below 200.
pub mod act {
    /// Done shopping.
    pub const READY: u8 = 200;
    /// Use your ability.
    pub const ABILITY: u8 = 201;
    /// Drop your bag (everything in it) for a teammate to pick up.
    pub const DROP_BAG: u8 = 202;
    /// Pick contract 0, 1 or 2 for the next round (host only).
    pub const CONTRACT: u8 = 210;
}

/// What the shop sells, as `Mode` codes.
pub mod shop {
    /// `GUN + catalog index`: buy that gun (or carry it, if you already own it).
    pub const GUN: u8 = 0;
    /// `UPGRADE + track`: one level of an upgrade track on the gun you carry.
    pub const UPGRADE: u8 = 40;
    pub const ARMOUR: u8 = 50;
    pub const BAG: u8 = 51;
    pub const AMMO: u8 = 52;
    pub const GEAR_EXTRA: u8 = 53;
    /// `GEAR + catalog gear index`: carry that gear (free).
    pub const GEAR: u8 = 60;
    /// `ABILITY + ability`: buy that ability (it replaces the one you had).
    pub const ABILITY: u8 = 70;
    /// A level of your ability (shorter cooldowns).
    pub const ABILITY_LEVEL: u8 = 80;
}

/// Abilities: one each, used with the killstreak key.
pub mod ability {
    pub const NONE: u8 = 0;
    /// Every hostile shows on the squad's radar for a few seconds.
    pub const SCAN: u8 = 1;
    /// Hostiles cannot see you for a few seconds.
    pub const CLOAK: u8 = 2;
    /// Patches up you and everyone round you.
    pub const MEDIC: u8 = 3;
    /// A burst of thrust straight up: onto awnings, ledges and low roofs.
    pub const JUMP_JET: u8 = 4;
    pub const COUNT: u8 = 5;
    pub const NAMES: [&str; COUNT as usize] = ["NONE", "SCAN PULSE", "CLOAK", "MED BURST", "JUMP JET"];
    pub const BLURBS: [&str; COUNT as usize] = [
        "",
        "Every hostile shows on the squad's radar for 7 seconds",
        "Hostiles cannot see you for 6 seconds",
        "Heals you and everyone within 9 m by 60",
        "Thrust straight up, about two storeys",
    ];
    /// Seconds between uses at level 0.
    pub const COOLDOWN: [f32; COUNT as usize] = [0.0, 45.0, 50.0, 55.0, 14.0];
}

/// What a pickup holds when it is a valuable (see [`Loot::Valuable`]).
pub mod valuable {
    pub const SHARD: u8 = 0;
    pub const CASH: u8 = 1;
    pub const GOLD: u8 = 2;
    pub const CHIP: u8 = 3;
    pub const CORE: u8 = 4;
    /// A fallen robot's bag: everything it held.
    pub const BAG: u8 = 5;
    pub const NAMES: [&str; 6] = ["DATA SHARD", "CASH CASE", "GOLD INGOT", "NEURAL CHIP", "PROTOTYPE CORE", "LOOT BAG"];
    /// Bag slots each takes up.
    pub const SLOTS: [u8; 6] = [1, 2, 2, 1, 3, 0];
    /// What each is worth in round 1.
    pub const BASE: [f32; 6] = [120.0, 300.0, 450.0, 350.0, 1100.0, 0.0];
}

/// Who a hostile-side robot is in the city (see [`ExtractState::npcs`]).
pub mod role {
    /// Not one of the city's own (the squad).
    pub const NONE: u8 = 0;
    /// A passer-by: unarmed, runs from danger.
    pub const CIVILIAN: u8 = 1;
    /// Walks the beat; leaves a clean squad alone, hunts a wanted one.
    pub const POLICE: u8 = 2;
    /// Tower security: holds a floor of its tower.
    pub const GUARD: u8 = 3;
    /// Heavy response once the squad is hunted.
    pub const ARMOURED: u8 = 4;
    /// The top floor of a tall tower.
    pub const BOSS: u8 = 5;
    pub const NAMES: [&str; 6] = ["", "CIVILIAN", "POLICE", "SECURITY", "ARMOURED", "BOSS"];
}

/// Contract modifiers (bits).
pub mod contract {
    pub const NIGHT: u8 = 1;
    pub const STORM: u8 = 2;
    pub const HEAVY: u8 = 4;
    /// A high-value target: an armoured hostile carrying a prototype core.
    pub const HVT: u8 = 8;
    /// A vault of the best loot, wired to an alarm.
    pub const VAULT: u8 = 16;
    pub const NAMES: [(u8, &str, &str); 5] = [
        (NIGHT, "NIGHT", "Dark streets: harder to see, easier to hide. +25% loot"),
        (STORM, "STORM", "Rain drowns your footsteps. +15% loot"),
        (HEAVY, "HEAVY PATROLS", "40% more hostiles. +40% loot"),
        (HVT, "HIGH-VALUE TARGET", "An armoured officer carries a prototype core"),
        (VAULT, "VAULT", "A stash of the best loot, wired to an alarm"),
    ];
    pub const DISTRICTS: [&str; 8] = ["NEON DISTRICT", "FINANCIAL SPIRE", "HARBOUR GRID", "OLD TOWN ARCOLOGY", "SKYLINE HEIGHTS", "CHROME MARKET", "DATA QUARTER", "TRANSIT HUB"];

    /// How much more the loot is worth under these modifiers.
    pub fn bonus(mods: u8) -> f32 {
        1.0 + if mods & NIGHT != 0 { 0.25 } else { 0.0 } + if mods & STORM != 0 { 0.15 } else { 0.0 } + if mods & HEAVY != 0 { 0.4 } else { 0.0 }
    }

    /// Modifier names, joined.
    pub fn describe(mods: u8) -> String {
        let names: Vec<&str> = NAMES.iter().filter(|(bit, ..)| mods & bit != 0).map(|(_, name, _)| *name).collect();
        if names.is_empty() { "STANDARD".to_string() } else { names.join(" + ") }
    }
}

/// Alert levels.
pub mod alert {
    pub const NAMES: [&str; 4] = ["CLEAN", "WANTED", "HUNTED", "LOCKDOWN"];
    /// Seconds for the heat to climb one level by itself, once the squad is wanted (a clean
    /// squad stays clean).
    pub const CLIMB: f32 = 200.0;
    /// Heat from hurting a passer-by or the police (on top of being wanted at once).
    pub const PER_CRIME: f32 = 0.08;
    /// Heat from robbing a shop (on top of being wanted at once).
    pub const PER_ROBBERY: f32 = 0.2;
    /// Alert from each hostile killed.
    pub const PER_KILL: f32 = 0.04;
    /// Alert from each helicopter coming in.
    pub const PER_HELI: f32 = 0.25;
}

/// Pickup timetable and states.
pub mod zone {
    /// Seconds after the insertion each helicopter starts coming in.
    pub const OPENS: [f32; 3] = [240.0, 540.0, 840.0];
    pub const INBOUND: f32 = 20.0;
    /// Seconds a helicopter waits on the pad.
    pub const WAIT: f32 = 30.0;
    pub const LEAVING: f32 = 10.0;
    /// How close to the pad's middle counts as aboard.
    pub const RADIUS: f32 = 10.0;
    pub const SHUT: u8 = 0;
    pub const COMING: u8 = 1;
    pub const DOWN: u8 = 2;
    pub const LEAVING_STATE: u8 = 3;
    pub const GONE: u8 = 4;
    pub const NAMES: [&str; 3] = ["EARLY PICKUP", "MAIN PICKUP", "LAST CHANCE"];
}

/// Seconds of shopping between rounds (cut short once every human is ready).
pub const SHOP_SECONDS: f32 = 75.0;
/// Seconds the run's summary stays up once nobody got out.
pub const RUN_OVER: f32 = 20.0;
/// Seconds the insertion helicopter hangs over the drop before it leaves.
pub const INSERTION: f32 = 9.0;
/// Bag slots at each bag level.
pub const BAG_SLOTS: [u8; 4] = [6, 8, 10, 13];
/// Extra health at each armour level.
pub const ARMOUR_HP: [f32; 4] = [0.0, 25.0, 50.0, 80.0];
/// Prices of the levelled items, before the round's mark-up.
pub const ARMOUR_PRICE: [u32; 3] = [1200, 2400, 4000];
pub const BAG_PRICE: [u32; 3] = [800, 1800, 3200];
pub const AMMO_PRICE: [u32; 3] = [600, 1200, 2000];
pub const GEAR_PRICE: [u32; 2] = [700, 1600];
pub const ABILITY_PRICE: u32 = 1500;
pub const ABILITY_LEVEL_PRICE: [u32; 2] = [1500, 3000];

/// One crew member's kit and money, carried from round to round.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Kit {
    pub id: u8,
    /// Credits to spend.
    pub cash: u32,
    /// Catalog guns owned (bits), besides the pistol everyone has.
    pub guns: u32,
    /// The gun carried in, beside the pistol.
    pub primary: u8,
    /// Upgrades bought for each owned gun.
    pub upgrades: Vec<(u8, WeaponProgression)>,
    pub armour: u8,
    pub bag: u8,
    pub ammo: u8,
    pub gear: u8,
    pub gear_extra: u8,
    pub ability: u8,
    pub ability_level: u8,
    /// Over the whole run.
    pub kills: u32,
    pub extracted: u32,
    pub value: u32,
}

impl Kit {
    pub fn new(id: u8) -> Self {
        Self { id, guns: 1 << oz_core::kit::gun::SMG, primary: oz_core::kit::gun::SMG as u8, ..default() }
    }

    pub fn owns(&self, gun: u8) -> bool {
        gun < 32 && self.guns & (1 << gun) != 0
    }

    pub fn progression(&self, gun: u8) -> WeaponProgression {
        self.upgrades.iter().find(|(g, _)| *g == gun).map_or_else(WeaponProgression::default, |(_, p)| *p)
    }

    pub fn slots(&self) -> u8 {
        BAG_SLOTS[(self.bag as usize).min(3)]
    }

    pub fn cooldown(&self) -> f32 {
        ability::COOLDOWN.get(self.ability as usize).copied().unwrap_or(0.0) * (1.0 - 0.2 * self.ability_level.min(2) as f32)
    }
}

/// The run so far: kept in [`Rules::run`] from round to round, and in the match state while
/// a round is played.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Run {
    /// 1-based (0 reads as 1).
    pub round: u16,
    pub crew: Vec<Kit>,
    /// Everything ever banked.
    pub banked: u32,
    /// This round's contract modifiers.
    pub contract: u8,
    pub district: u8,
}

impl Run {
    pub fn round(&self) -> u16 {
        self.round.max(1)
    }

    pub fn kit(&self, id: u8) -> Option<&Kit> {
        self.crew.iter().find(|k| k.id == id)
    }

    pub fn kit_mut(&mut self, id: u8) -> &mut Kit {
        if let Some(i) = self.crew.iter().position(|k| k.id == id) {
            &mut self.crew[i]
        } else {
            self.crew.push(Kit::new(id));
            self.crew.last_mut().unwrap()
        }
    }

    /// The shop's mark-up this round.
    pub fn markup(&self) -> f32 {
        1.0 + 0.03 * (self.round() - 1) as f32
    }

    /// What loot is worth this round.
    pub fn worth(&self) -> f32 {
        (1.0 + 0.1 * (self.round() - 1) as f32) * contract::bonus(self.contract)
    }
}

/// A pickup's landing pad and helicopter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub at: Vec3,
    /// Seconds after the insertion it starts coming in.
    pub opens: f32,
    pub state: u8,
    /// Seconds left in the state.
    pub timer: f32,
}

impl Zone {
    /// Where the helicopter is now (for riders and the client's model).
    pub fn heli(&self) -> Vec3 {
        let hover = self.at + Vec3::Y * 1.2;
        match self.state {
            zone::COMING => hover + Vec3::new(self.timer * 6.0, self.timer * 3.0, self.timer * 2.0),
            zone::DOWN => hover,
            zone::LEAVING_STATE | zone::GONE => {
                let t = if self.state == zone::GONE { zone::LEAVING } else { zone::LEAVING - self.timer };
                hover + Vec3::new(-t * t * 1.4, t * 4.0 + t * t * 0.6, -t * t * 0.4)
            }
            _ => hover + Vec3::new(400.0, 120.0, 0.0),
        }
    }
}

/// What a crew member carries in their bag this round.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bag {
    pub id: u8,
    pub value: u32,
    pub used: u8,
    pub items: u8,
}

/// An ability's state for one crew member.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Charge {
    pub id: u8,
    pub cooldown: f32,
    /// Seconds of cloak left.
    pub cloak: f32,
}

/// One of the next round's contracts on offer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    pub mods: u8,
    pub district: u8,
}

/// Extraction's replicated state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ExtractState {
    pub run: Run,
    /// 0 to just under 4: the level is the whole part (see [`alert::NAMES`]).
    pub alert: f32,
    /// Seconds since the insertion.
    pub clock: f32,
    pub insertion: f32,
    pub zones: Vec<Zone>,
    pub bags: Vec<Bag>,
    pub charges: Vec<Charge>,
    /// Who got out this round, and on which pickup.
    pub out: Vec<(u8, u8)>,
    /// Who was lost this round (dead, or left behind).
    pub lost: Vec<u8>,
    /// Value got out this round.
    pub haul: u32,
    /// Shopping between rounds: the next round's contracts, the one picked, and who is ready.
    pub shopping: bool,
    pub offers: Vec<Offer>,
    pub pick: u8,
    pub ready: Vec<u8>,
    /// Nobody got out: the run is over.
    pub run_over: bool,
    /// The high-value target (player id), while it stands.
    pub hvt: Option<u8>,
    /// The vault's place, until its alarm goes off.
    pub vault: Option<Vec3>,
    /// The city's own robots by player id, and who each is (see [`role`]).
    pub npcs: Vec<(u8, u8)>,
    /// Shop tills not yet robbed (the cash lies here until taken), and whether the cash has
    /// been seen there yet (it is spawned a frame after it is placed).
    pub tills: Vec<(Vec3, bool)>,
    /// Bags just put down (by whom, where): not picked straight back up by whoever dropped
    /// it, until they step away.
    pub dropped: Vec<(u8, Vec3)>,
    /// Authority bookkeeping.
    pub started: bool,
    pub placed: bool,
    pub hunt_tick: f32,
    pub reinforce_tick: f32,
    pub reinforced: u16,
}

impl ExtractState {
    pub fn level(&self) -> usize {
        (self.alert as usize).min(3)
    }

    /// Who this robot is in the city ([`role::NONE`] for the squad).
    pub fn role(&self, id: u8) -> u8 {
        self.npcs.iter().find(|(n, _)| *n == id).map_or(role::NONE, |(_, r)| *r)
    }

    /// Not at war with the squad: passers-by always, the police while the squad is clean.
    pub fn peaceful(&self, id: u8) -> bool {
        match self.role(id) {
            role::CIVILIAN => true,
            role::POLICE => self.level() == 0,
            _ => false,
        }
    }

    pub fn bag(&self, id: u8) -> Bag {
        self.bags.iter().find(|b| b.id == id).copied().unwrap_or(Bag { id, ..default() })
    }

    fn bag_mut(&mut self, id: u8) -> &mut Bag {
        if let Some(i) = self.bags.iter().position(|b| b.id == id) {
            &mut self.bags[i]
        } else {
            self.bags.push(Bag { id, ..default() });
            self.bags.last_mut().unwrap()
        }
    }

    pub fn charge(&self, id: u8) -> Charge {
        self.charges.iter().find(|c| c.id == id).copied().unwrap_or(Charge { id, ..default() })
    }

    fn charge_mut(&mut self, id: u8) -> &mut Charge {
        if let Some(i) = self.charges.iter().position(|c| c.id == id) {
            &mut self.charges[i]
        } else {
            self.charges.push(Charge { id, ..default() });
            self.charges.last_mut().unwrap()
        }
    }

    pub fn is_out(&self, id: u8) -> bool {
        self.out.iter().any(|(o, _)| *o == id)
    }

    /// Out of the fight: aboard a helicopter, or cloaked. Hostiles do not see them.
    pub fn hidden(&self, id: u8) -> bool {
        self.is_out(id) || self.charge(id).cloak > 0.0
    }

    /// Takes a valuable into a bag if it fits. Returns what was taken.
    pub fn stash(&mut self, id: u8, kind: u8, value: u16, slots: u8) -> Option<String> {
        let room = self.run.kit(id).map_or(BAG_SLOTS[0], Kit::slots);
        let bag = self.bag_mut(id);
        if bag.used + slots > room {
            return None;
        }
        bag.used += slots;
        bag.value += value as u32;
        bag.items += 1;
        let name = valuable::NAMES.get(kind as usize).copied().unwrap_or("LOOT");
        Some(format!("{name} ${value}"))
    }
}

/// Is the shop item for sale to this kit, and at what price? `None` if not.
pub fn price(catalog: &Catalog, run: &Run, kit: &Kit, item: u8) -> Option<u32> {
    let up = |base: u32| (base as f32 * run.markup()).round() as u32;
    match item {
        i if i < shop::UPGRADE => {
            let def = catalog.weapons.get(i as usize)?;
            if i == 0 || def.frame.is_none() || def.class == GunClass::Tool {
                return None;
            }
            if kit.owns(i) {
                return Some(0);
            }
            Some(up(gun_price(def.class)))
        }
        i if (shop::UPGRADE..shop::UPGRADE + 6).contains(&i) => {
            let track = UpgradeTrack::ALL[(i - shop::UPGRADE) as usize];
            if kit.primary == 0 {
                return None;
            }
            kit.progression(kit.primary).quote(track, 1).map(|q| up(q.cost / 2))
        }
        shop::ARMOUR => ARMOUR_PRICE.get(kit.armour as usize).map(|p| up(*p)),
        shop::BAG => BAG_PRICE.get(kit.bag as usize).map(|p| up(*p)),
        shop::AMMO => AMMO_PRICE.get(kit.ammo as usize).map(|p| up(*p)),
        shop::GEAR_EXTRA => GEAR_PRICE.get(kit.gear_extra as usize).map(|p| up(*p)),
        i if (shop::GEAR..shop::GEAR + 10).contains(&i) => catalog.gear.get((i - shop::GEAR) as usize).map(|_| 0),
        i if (shop::ABILITY + 1..shop::ABILITY + ability::COUNT).contains(&i) => (kit.ability != i - shop::ABILITY).then(|| up(ABILITY_PRICE)),
        shop::ABILITY_LEVEL if kit.ability != ability::NONE => ABILITY_LEVEL_PRICE.get(kit.ability_level as usize).map(|p| up(*p)),
        _ => None,
    }
}

pub fn gun_price(class: GunClass) -> u32 {
    match class {
        GunClass::Pistol => 500,
        GunClass::Smg => 900,
        GunClass::Shotgun => 1000,
        GunClass::Rifle => 1600,
        GunClass::Sniper => 2400,
        GunClass::Lmg => 2600,
        GunClass::Launcher => 3400,
        GunClass::Tool => 99_999,
    }
}

/// Buys a shop item for a kit. Returns what was bought, or why not.
pub fn buy(catalog: &Catalog, run: &mut Run, id: u8, item: u8) -> Result<String, &'static str> {
    let kit = run.kit(id).cloned().unwrap_or_else(|| Kit::new(id));
    let Some(cost) = price(catalog, run, &kit, item) else { return Err("NOT FOR SALE") };
    if kit.cash < cost {
        return Err("NOT ENOUGH CREDITS");
    }
    let kit = run.kit_mut(id);
    kit.cash -= cost;
    let what = match item {
        i if i < shop::UPGRADE => {
            kit.guns |= 1 << i;
            kit.primary = i;
            catalog.weapons[i as usize].name.to_string()
        }
        i if (shop::UPGRADE..shop::UPGRADE + 6).contains(&i) => {
            let track = UpgradeTrack::ALL[(i - shop::UPGRADE) as usize];
            let gun = kit.primary;
            let next = kit.progression(gun).quote(track, 1).map(|q| q.after).unwrap_or_default();
            kit.upgrades.retain(|(g, _)| *g != gun);
            kit.upgrades.push((gun, next));
            format!("{} +1", track.name())
        }
        shop::ARMOUR => {
            kit.armour += 1;
            format!("ARMOUR {}", kit.armour)
        }
        shop::BAG => {
            kit.bag += 1;
            format!("BAG ({} SLOTS)", kit.slots())
        }
        shop::AMMO => {
            kit.ammo += 1;
            format!("AMMO {}", kit.ammo)
        }
        shop::GEAR_EXTRA => {
            kit.gear_extra += 1;
            "EXTRA GEAR".to_string()
        }
        i if (shop::GEAR..shop::GEAR + 10).contains(&i) => {
            kit.gear = i - shop::GEAR;
            catalog.gear[kit.gear as usize].name.to_string()
        }
        i if (shop::ABILITY + 1..shop::ABILITY + ability::COUNT).contains(&i) => {
            kit.ability = i - shop::ABILITY;
            kit.ability_level = 0;
            ability::NAMES[kit.ability as usize].to_string()
        }
        _ => {
            kit.ability_level += 1;
            format!("{} LEVEL {}", ability::NAMES[kit.ability as usize], kit.ability_level + 1)
        }
    };
    Ok(what)
}

/// How a bot spends its credits: a real gun first, then armour, the bag, an ability,
/// ammo and upgrades - the cheapest useful thing each time, until it runs out.
pub fn bot_shopping(catalog: &Catalog, run: &mut Run, id: u8) {
    for _ in 0..12 {
        let kit = run.kit(id).cloned().unwrap_or_else(|| Kit::new(id));
        let rifle = catalog.weapons.iter().enumerate().filter(|(i, d)| *i < 32 && d.class == GunClass::Rifle && d.frame.is_some()).map(|(i, _)| i as u8).find(|i| !kit.owns(*i));
        let wants: Vec<u8> = [
            rifle.filter(|_| catalog.weapons[kit.primary as usize].class != GunClass::Rifle),
            Some(shop::ARMOUR),
            Some(shop::BAG),
            (kit.ability == ability::NONE).then_some(shop::ABILITY + ability::MEDIC),
            Some(shop::AMMO),
            Some(shop::UPGRADE),
            Some(shop::ARMOUR),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !wants.into_iter().any(|item| buy(catalog, run, id, item).is_ok()) {
            break;
        }
    }
}

/// The next round's contracts: a standard job, and two with modifiers.
pub fn offers(rng: &mut oz_core::rng::Rng, round: u16) -> Vec<Offer> {
    let mut out = vec![Offer { mods: 0, district: rng.below(contract::DISTRICTS.len()) as u8 }];
    for _ in 0..2 {
        let pick = |rng: &mut oz_core::rng::Rng| contract::NAMES[rng.below(contract::NAMES.len())].0;
        let mut mods = pick(rng);
        if round >= 3 && rng.chance(0.5) {
            mods |= pick(rng);
        }
        out.push(Offer { mods, district: rng.below(contract::DISTRICTS.len()) as u8 });
    }
    out
}

/// The rules for the next round of a run: a new city, harder.
pub fn next_rules(rules: &Rules, run: Run, seed: u64) -> Rules {
    let mut next = rules.clone();
    let mods = run.contract;
    let weather = if mods & contract::STORM != 0 { Weather::Rain } else { [Weather::Clear, Weather::Overcast, Weather::Fog][(seed % 3) as usize] };
    next.recipe = WorldRecipe::metropolis(seed, weather);
    // Hostiles aim and react better each round (on top of the lobby's threat).
    next.difficulty = rules.difficulty / hostile_skill(rules.run.round()) * hostile_skill(run.round());
    next.run = run;
    next
}

/// How tough a hostile is this round.
pub fn hostile_health(round: u16) -> f32 {
    100.0 * (1.0 + 0.07 * (round.max(1) - 1) as f32).min(2.6)
}

/// How many hostiles hold the city: the hunt's count, more every round and under heavy patrols.
pub fn hostile_scale(rules: &Rules) -> f32 {
    let round = rules.run.round();
    let heavy = if rules.run.contract & contract::HEAVY != 0 { 1.4 } else { 1.0 };
    (1.0 + 0.05 * (round - 1) as f32).min(2.0) * heavy
}

/// How well hostiles aim and react this round (multiplies the lobby's threat).
pub fn hostile_skill(round: u16) -> f32 {
    (1.0 + 0.06 * (round.max(1) - 1) as f32).min(2.0)
}

/// The city's own robots for a squad of `squad`: (passers-by, police, tower security).
pub fn city_population(rules: &Rules, squad: u8) -> (usize, usize, usize) {
    let squad = squad.max(1) as usize;
    let civilians = 10 + 3 * squad;
    let police = 5 + squad;
    let security = ((10.0 + 5.0 * squad as f32) * rules.difficulty * hostile_scale(rules)).round().clamp(10.0, 56.0) as usize;
    (civilians, police, security)
}

/// How many robots hold the city (every one a player-side bot on team 1).
pub fn city_size(rules: &Rules, squad: u8) -> usize {
    let (c, p, s) = city_population(rules, squad);
    c + p + s
}

pub struct ExtractionPlugin;

impl Plugin for ExtractionPlugin {
    fn build(&self, app: &mut App) {
        let authority = crate::authority;
        app.add_systems(OnEnter(MatchPhase::Active), setup.run_if(extraction).run_if(authority))
            .add_systems(Update, place_loot.in_set(SimSet::Logic).run_if(extraction).run_if(authority).run_if(in_state(MatchPhase::Active)))
            .add_systems(Update, orders.in_set(SimSet::Orders).after(crate::orders::process_commands).run_if(extraction).run_if(authority).run_if(in_state(MatchPhase::Active)))
            .add_systems(Update, director.in_set(SimSet::Logic).after(crate::player::move_players).run_if(extraction).run_if(authority).run_if(in_state(MatchPhase::Active)))
            .add_systems(Update, squad_bots.in_set(SimSet::Logic).before(crate::bots::drive_bots).run_if(extraction).run_if(authority).run_if(in_state(MatchPhase::Active)));
    }
}

/// Authority: a new round's state, from the run in the rules.
fn setup(rules: Res<Rules>, map: Res<Map>, mut state: ResMut<MatchState>) {
    let mut run = rules.run.clone();
    run.round = run.round();
    state.extract = ExtractState {
        zones: map.landing_zones.iter().enumerate().map(|(i, at)| Zone { at: *at, opens: zone::OPENS[i.min(2)], ..default() }).collect(),
        run,
        ..default()
    };
}

/// Authority: valuables, and a few supplies, laid out once the city's nav is ready. Every
/// tower floor above the lobby has something, better the higher it is (the top floor most of
/// all); every shop has a till to rob; a few small finds and supplies lie about the streets.
fn place_loot(mut commands: Commands, map: Res<Map>, statics: Res<Statics>, nav: Option<Res<crate::nav::Nav>>, mut rng: ResMut<SimRng>, mut ids: ResMut<NetIds>, mut state: ResMut<MatchState>) {
    if state.extract.placed || state.phase == Phase::Lobby {
        return;
    }
    let Some(nav) = nav else { return };
    state.extract.placed = true;
    let worth = state.extract.run.worth();
    let drop = map.team_spawns[0].first().copied().unwrap_or(map.spawn);
    let from = Vec3::new(drop.x, crate::player::ground_under(&map, &statics, drop.x, drop.y, map.height(drop.x, drop.y) + 1.0), drop.y);
    let mut spawn = |loot: Loot, at: Vec3| {
        commands.spawn((MatchEntity, ids.next(), Pickup { loot, life: None }, Transform::from_translation(at)));
    };
    // The towers, floor by floor.
    for t in &map.towers {
        for k in 1..t.floors {
            let frac = k as f32 / (t.floors - 1).max(1) as f32;
            let count = if k + 1 == t.floors { 2 } else if rng.0.chance(0.75) { 1 } else { 0 };
            for _ in 0..count {
                let Some(at) = tower_spot(&map, &statics, &mut rng, t, k).filter(|at| nav.reaches(from, *at)) else { continue };
                let r = rng.0.unit();
                let kind = if frac > 0.75 {
                    [valuable::GOLD, valuable::CHIP, valuable::CORE][(r * 3.0) as usize % 3]
                } else if frac > 0.4 {
                    [valuable::CASH, valuable::GOLD, valuable::CHIP][(r * 3.0) as usize % 3]
                } else if r < 0.6 {
                    valuable::SHARD
                } else {
                    valuable::CASH
                };
                spawn(valuable_loot(kind, worth * (1.0 + 0.06 * k as f32) * rng.0.range(0.85, 1.2)), at);
            }
        }
        // Supplies in the lobby.
        if let Some(at) = tower_spot(&map, &statics, &mut rng, t, 0).filter(|at| nav.reaches(from, *at)) {
            spawn(if rng.0.chance(0.5) { Loot::Ammo } else { Loot::Armor }, at);
        }
    }
    // The shops' tills.
    let mut tills = Vec::new();
    for shop in &map.shops {
        let middle = (shop.lo + shop.hi) * 0.5;
        let half = (shop.hi - shop.lo) * 0.5 - Vec2::splat(0.9);
        for _ in 0..30 {
            let (x, z) = (middle.x + rng.0.range(-half.x, half.x), middle.y + rng.0.range(-half.y, half.y));
            let feet = crate::player::ground_under(&map, &statics, x, z, shop.floor + 0.6);
            let at = Vec3::new(x, feet, z);
            if (feet - shop.floor).abs() < 0.3 && !statics.blocked(x, z, feet + 0.05, 1.7, 0.4) && nav.reaches(from, at) {
                spawn(valuable_loot(valuable::CASH, worth * rng.0.range(1.1, 1.5)), at);
                tills.push((at, false));
                break;
            }
        }
    }
    state.extract.tills = tills;
    // The streets: a few small finds, and supplies.
    let streets: Vec<Vec3> = valuable_spots(&map, &statics, &nav, &mut rng, 22).into_iter().map(|(at, _)| at).filter(|at| !indoors(&map, *at)).collect();
    for (i, at) in streets.into_iter().enumerate() {
        let loot = match i % 5 {
            0 => valuable_loot(valuable::SHARD, worth * rng.0.range(0.85, 1.2)),
            1 => valuable_loot(if rng.0.chance(0.5) { valuable::SHARD } else { valuable::CASH }, worth * rng.0.range(0.85, 1.2)),
            2 => Loot::Ammo,
            3 => Loot::Armor,
            _ => Loot::Gear(rng.0.below(4) as u8),
        };
        spawn(loot, at);
    }
    // The vault: the best of the best, all in one place at the top of the tallest tower.
    if state.extract.run.contract & contract::VAULT != 0
        && let Some(t) = map.towers.iter().max_by_key(|t| t.floors)
        && let Some(at) = tower_spot(&map, &statics, &mut rng, t, t.floors - 1)
    {
        for k in 0..4 {
            let off = Vec3::new((k % 2) as f32 * 0.9 - 0.45, 0.0, (k / 2) as f32 * 0.9 - 0.45);
            spawn(valuable_loot([valuable::CORE, valuable::GOLD, valuable::CHIP, valuable::GOLD][k], worth * 1.3), at + off);
        }
        state.extract.vault = Some(at);
    }
}

/// Inside one of the city's towers or shops.
fn indoors(map: &oz_core::worldgen::World, at: Vec3) -> bool {
    map.towers.iter().any(|t| t.contains(at)) || map.shops.iter().any(|s| s.contains(at))
}

/// A clear spot to stand on storey `k` of a tower.
fn tower_spot(map: &oz_core::worldgen::World, statics: &oz_core::collide::StaticWorld, rng: &mut SimRng, t: &oz_core::worldgen::Tower, k: u32) -> Option<Vec3> {
    let y = t.level(k);
    for _ in 0..40 {
        let x = rng.0.range(t.lo.x + 1.0, t.hi.x - 1.0);
        let z = rng.0.range(t.lo.y + 1.0, t.hi.y - 1.0);
        let feet = crate::player::ground_under(map, statics, x, z, y + 0.6);
        if (feet - y).abs() < 0.3 && !statics.blocked(x, z, feet + 0.05, 1.7, 0.45) {
            return Some(Vec3::new(x, feet, z));
        }
    }
    None
}

/// A clear spot out on the streets (out in the open, nowhere near the insertion or a pad),
/// near `near` (middle, reach) if given.
fn street_spot(map: &oz_core::worldgen::World, statics: &oz_core::collide::StaticWorld, rng: &mut SimRng, near: Option<(Vec2, f32)>) -> Option<Vec3> {
    let drop = map.team_spawns[0].first().copied().unwrap_or(map.spawn);
    for _ in 0..120 {
        let p = match near {
            Some((c, r)) => c + Vec2::new(rng.0.range(-r, r), rng.0.range(-r, r)),
            None => {
                let r = map.arena * 0.92;
                Vec2::new(rng.0.range(-r, r), rng.0.range(-r, r))
            }
        };
        if !map.in_bounds(p.x, p.y) || p.distance(drop) < 26.0 || map.landing_zones.iter().any(|z| z.xz().distance(p) < 11.0) {
            continue;
        }
        let ground = map.height(p.x, p.y);
        let feet = crate::player::ground_under(map, statics, p.x, p.y, ground + 1.0);
        let at = Vec3::new(p.x, feet, p.y);
        if feet - ground > 0.6 || feet < map.water || statics.blocked(p.x, p.y, feet + 0.05, 1.7, 0.45) || indoors(map, at) {
            continue;
        }
        // Out in the open: nothing overhead.
        if statics.raycast(at + Vec3::Y * 1.9, Vec3::Y, 6.0).is_some() {
            continue;
        }
        return Some(at);
    }
    None
}

/// A gun for one of the city's own, of one of these classes (never a sniper rifle).
fn npc_gun(content: &Catalog, rng: &mut SimRng, classes: &[GunClass]) -> Option<usize> {
    let options: Vec<usize> = content.weapons.iter().enumerate().filter(|(i, d)| *i < 32 && d.frame.is_some() && classes.contains(&d.class)).map(|(i, _)| i).collect();
    rng.0.pick(&options).copied()
}

/// Arms one of the city's own with just this gun (or nothing at all).
fn arm(content: &Catalog, arsenal: &mut Arsenal, input: &mut PlayerInput, gun: Option<usize>) {
    for w in arsenal.weapons.iter_mut() {
        w.owned = false;
        w.ammo = 0;
        w.reserve = 0;
    }
    match gun {
        Some(g) => {
            crate::weapons::grant_weapon(arsenal, &content.weapons, g);
            arsenal.current = g as u8;
            input.weapon = g as u8;
        }
        None => {
            arsenal.current = 0;
            input.weapon = 0;
        }
    }
}

/// The gun security carries on a floor `frac` of the way up its tower.
fn security_gun(content: &Catalog, rng: &mut SimRng, frac: f32) -> Option<usize> {
    let classes: &[GunClass] = if frac < 0.34 {
        &[GunClass::Smg, GunClass::Pistol, GunClass::Shotgun]
    } else if frac < 0.67 {
        &[GunClass::Smg, GunClass::Rifle, GunClass::Shotgun]
    } else {
        &[GunClass::Rifle, GunClass::Shotgun, GunClass::Lmg]
    };
    npc_gun(content, rng, classes)
}

/// A valuable worth `worth` times its base.
pub fn valuable_loot(kind: u8, worth: f32) -> Loot {
    let k = (kind as usize).min(4);
    Loot::Valuable { kind, value: (valuable::BASE[k] * worth).round().min(u16::MAX as f32) as u16, slots: valuable::SLOTS[k] }
}

/// Places for valuables anywhere the squad can walk to, upper floors of the towers included,
/// with how risky each is (0 to 1: high up, far from the drop).
fn valuable_spots(map: &oz_core::worldgen::World, statics: &oz_core::collide::StaticWorld, nav: &crate::nav::Nav, rng: &mut SimRng, count: usize) -> Vec<(Vec3, f32)> {
    let drop = map.team_spawns[0].first().copied().unwrap_or(map.spawn);
    let from = Vec3::new(drop.x, crate::player::ground_under(map, statics, drop.x, drop.y, map.height(drop.x, drop.y) + 1.0), drop.y);
    let mut found: Vec<(Vec3, f32)> = Vec::new();
    for _ in 0..count * 50 {
        if found.len() >= count {
            break;
        }
        let r = map.arena * 0.95;
        let (x, z) = (rng.0.range(-r, r), rng.0.range(-r, r));
        if !map.in_bounds(x, z) || drop.distance(Vec2::new(x, z)) < 25.0 || map.landing_zones.iter().any(|p| p.xz().distance(Vec2::new(x, z)) < 11.0) {
            continue;
        }
        let ground = map.height(x, z);
        let level = if rng.0.chance(0.45) { rng.0.below(8) as f32 } else { 0.0 };
        let at = Vec3::new(x, crate::player::ground_under(map, statics, x, z, ground + level * 3.2 + 1.0), z);
        let dry = at.y > map.water + 0.1;
        let clear = !statics.blocked(at.x, at.z, at.y + 0.05, 1.7, 0.45);
        let apart = found.iter().all(|(p, _)| p.distance(at) > 6.0);
        if !(dry && clear && apart && nav.reaches(from, at)) {
            continue;
        }
        let high = ((at.y - ground) / 12.0).clamp(0.0, 1.0);
        let far = (at.xz().distance(drop) / (map.arena * 1.6)).clamp(0.0, 1.0);
        found.push((at, (high * 0.6 + far * 0.6).min(1.0)));
    }
    found
}

/// Authority: shop orders, readying up, contracts and abilities.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
fn orders(
    content: Res<Content>,
    mut events: EventReader<CommandEvent>,
    mut state: ResMut<MatchState>,
    mut players: Query<(&Player, &Transform, &mut Health, &mut Mover, Has<Bot>)>,
    mut fx: EventWriter<FxEvent>,
    mut commands: Commands,
    mut ids: ResMut<NetIds>,
) {
    for event in events.read() {
        let PlayerCommand::Mode(code) = event.command else { continue };
        let id = event.player;
        if code == act::ABILITY {
            if state.phase == Phase::Live {
                use_ability(&mut state, id, &mut players, &mut fx);
            }
            continue;
        }
        if code == act::DROP_BAG {
            // Your whole bag on the ground in front of you, for a teammate to carry out.
            let bag = state.extract.bag(id);
            let me = players.iter().find(|(p, _, health, ..)| p.id == id && health.alive()).map(|(_, t, ..)| *t);
            if state.phase == Phase::Live && bag.value > 0 && !state.extract.is_out(id) && !state.is_downed(id)
                && let Some(t) = me
            {
                let ahead = (t.rotation * Vec3::NEG_Z).with_y(0.0).normalize_or_zero() * 0.9;
                let loot = Loot::Valuable { kind: valuable::BAG, value: bag.value.min(u16::MAX as u32) as u16, slots: bag.used.max(1) };
                let at = t.translation + ahead + Vec3::Y * 0.2;
                commands.spawn((MatchEntity, ids.next(), Pickup { loot, life: None }, Transform::from_translation(at)));
                state.extract.bags.retain(|b| b.id != id);
                state.extract.dropped.push((id, at));
                fx.write(FxEvent::tell(id, format!("BAG DROPPED - ${}", bag.value)));
            }
            continue;
        }
        let x = &mut state.extract;
        match code {
            act::READY if x.shopping => {
                if !x.ready.contains(&id) {
                    x.ready.push(id);
                }
            }
            c if (act::CONTRACT..act::CONTRACT + 3).contains(&c) && x.shopping && id == 0 => {
                x.pick = c - act::CONTRACT;
            }
            c if c < 200 && x.shopping => match buy(&content, &mut x.run, id, c) {
                Ok(what) => {
                    fx.write(FxEvent::tell(id, format!("BOUGHT {what}")));
                    fx.write(FxEvent::Sound { sfx: Sfx::Buy, at: None });
                }
                Err(why) => {
                    fx.write(FxEvent::tell(id, why.to_string()));
                }
            },
            _ => {}
        }
    }
}

fn use_ability(state: &mut MatchState, id: u8, players: &mut Query<(&Player, &Transform, &mut Health, &mut Mover, Has<Bot>)>, fx: &mut EventWriter<FxEvent>) {
    let Some(kit) = state.extract.run.kit(id).cloned() else { return };
    if kit.ability == ability::NONE || state.extract.is_out(id) || state.is_downed(id) {
        return;
    }
    if state.extract.charge(id).cooldown > 0.0 {
        return;
    }
    let Some(me) = players.iter().find(|(p, ..)| p.id == id).map(|(_, t, h, ..)| (t.translation, h.alive())) else { return };
    if !me.1 {
        return;
    }
    match kit.ability {
        ability::SCAN => {
            state.uav[0] = state.uav[0].max(7.0);
            fx.write(FxEvent::notice("SCAN PULSE - HOSTILES MARKED"));
            fx.write(FxEvent::Sound { sfx: Sfx::Alarm, at: Some(me.0) });
        }
        ability::CLOAK => {
            state.extract.charge_mut(id).cloak = 6.0;
            fx.write(FxEvent::tell(id, "CLOAKED"));
            fx.write(FxEvent::Sound { sfx: Sfx::SmokeHiss, at: Some(me.0) });
        }
        ability::MEDIC => {
            for (p, t, mut health, ..) in players.iter_mut() {
                if p.team == 0 && health.alive() && t.translation.distance(me.0) < 9.0 {
                    health.hp = (health.hp + 60.0).min(health.max);
                }
            }
            fx.write(FxEvent::Sound { sfx: Sfx::Buy, at: Some(me.0) });
            fx.write(FxEvent::tell(id, "MED BURST"));
        }
        ability::JUMP_JET => {
            if let Some((.., mut mover, _)) = players.iter_mut().find(|(p, ..)| p.id == id) {
                mover.vertical = 12.5;
                mover.grounded = false;
            }
            fx.write(FxEvent::Sound { sfx: Sfx::Jump, at: Some(me.0) });
        }
        _ => {}
    }
    state.extract.charge_mut(id).cooldown = kit.cooldown();
}

/// Authority: squad bots head for a pickup once one is coming, stay on the pad, and grab
/// valuables while their bags have room.
fn squad_bots(state: Res<MatchState>, mut bots: Query<(&Player, &Transform, &mut Bot)>) {
    let x = &state.extract;
    // The pickup to make for: one that is down, else the one coming, else none.
    let pad = x.zones.iter().filter(|z| z.state == zone::DOWN || z.state == zone::COMING).min_by_key(|z| z.state != zone::DOWN).map(|z| z.at);
    for (player, transform, mut bot) in &mut bots {
        if player.team != 0 {
            continue;
        }
        let room = x.run.kit(player.id).map_or(BAG_SLOTS[0], Kit::slots);
        bot.bag_full = x.bag(player.id).used + 1 > room;
        bot.rally = pad.map(|at| {
            // Spread round the pad rather than all on one spot.
            let a = player.id as f32 * 2.1;
            at + Vec3::new(a.cos(), 0.0, a.sin()) * if transform.translation.distance(at) < 12.0 { 4.0 } else { 0.0 }
        });
    }
}

/// Authority: the round itself - kit on, the alert, the hunters and reinforcements, the
/// pickups, bags dropped and banked, the end of the round, the shop and the next round.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn director(
    time: Res<Time>,
    content: Res<Content>,
    map: Res<Map>,
    rules: Res<Rules>,
    mut state: ResMut<MatchState>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    mut relaunch: ResMut<Relaunch>,
    mut players: Query<(&mut Player, &mut Health, &mut Transform, &mut Arsenal, &mut PlayerInput, &mut Mover, Option<&mut Bot>)>,
    pickups: Query<(&Transform, &Pickup), Without<Player>>,
    mut fx: EventWriter<FxEvent>,
    (mut seen_dead, mut harmed, statics): (Local<Vec<u8>>, Local<Vec<(u8, f32)>>, Res<Statics>),
) {
    let dt = sim_dt(&time);
    match state.phase {
        Phase::Live => {}
        Phase::Won => {
            shop_phase(dt, &content, &rules, &mut state, &mut rng, &mut relaunch, &players, &mut fx);
            return;
        }
        _ => {
            seen_dead.clear();
            harmed.clear();
            return;
        }
    }
    let round = state.extract.run.round();
    // The first frame of the round: kit everyone out, toughen the hostiles, nobody respawns.
    if !state.extract.started {
        state.extract.started = true;
        state.extract.insertion = INSERTION;
        state.lives = 0;
        let hvt_pick = rules.run.contract & contract::HVT != 0;
        for (mut player, mut health, _, mut arsenal, mut input, ..) in &mut players {
            if player.team == 0 {
                let kit = state.extract.run.kit_mut(player.id).clone();
                kit_out(&content, &kit, &mut player, &mut health, &mut arsenal, &mut input);
            }
        }
        populate(&content, &map, &statics, &rules, &mut state.extract, &mut rng, &mut players, round);
        // The high-value target: an officer of tower security, three times as tough.
        let hvt = hvt_pick.then(|| state.extract.npcs.iter().find(|(_, r)| *r == role::GUARD).map(|(id, _)| *id)).flatten();
        if let Some(id) = hvt
            && let Some((_, mut health, ..)) = players.iter_mut().find(|(p, ..)| p.id == id)
        {
            health.max *= 3.0;
            health.hp = health.max;
        }
        state.extract.hvt = hvt;
        let district = contract::DISTRICTS[state.extract.run.district as usize % contract::DISTRICTS.len()];
        fx.write(FxEvent::notice(format!("ROUND {round} - {district} - {}", contract::describe(state.extract.run.contract))));
        if hvt.is_some() {
            fx.write(FxEvent::notice("HIGH-VALUE TARGET IN THE AREA - HE CARRIES A PROTOTYPE CORE"));
        }
    }
    let x = &mut state.extract;
    x.clock += dt;
    x.insertion = (x.insertion - dt).max(0.0);
    for c in &mut x.charges {
        c.cooldown = (c.cooldown - dt).max(0.0);
        c.cloak = (c.cloak - dt).max(0.0);
    }

    // Who is at war with the squad, and crimes: hurting a passer-by or the police makes the
    // squad wanted at once.
    let mut crimes = 0;
    for (player, health, .., bot) in &mut players {
        if player.team != 1 {
            continue;
        }
        let role = state.extract.role(player.id);
        if let Some(mut bot) = bot {
            bot.civilian = role == role::CIVILIAN;
            bot.peaceful = state.extract.peaceful(player.id);
        }
        if role == role::CIVILIAN || role == role::POLICE {
            match harmed.iter_mut().find(|(id, _)| *id == player.id) {
                Some((_, hp)) => {
                    if health.hp < *hp - 0.5 {
                        crimes += 1;
                    }
                    *hp = health.hp;
                }
                None => harmed.push((player.id, health.hp)),
            }
        }
    }
    if crimes > 0 {
        let x = &mut state.extract;
        x.alert = (x.alert.max(1.0) + alert::PER_CRIME * crimes as f32).min(3.99);
    }
    // Bags put down: their droppers can pick them up again once they have stepped away.
    let away: Vec<(u8, Vec3)> = state.extract.dropped.iter().copied().filter(|(id, spot)| players.iter().find(|(p, ..)| p.id == *id).is_none_or(|(_, h, t, ..)| !h.alive() || t.translation.distance(*spot) > 2.2)).collect();
    state.extract.dropped.retain(|d| !away.contains(d));
    // Robbing a shop: the till's cash taken sets off its alarm.
    let mut robbed = Vec::new();
    for (till, seen) in state.extract.tills.iter_mut() {
        let there = pickups.iter().any(|(t, p)| matches!(p.loot, Loot::Valuable { .. }) && t.translation.distance(*till) < 0.6);
        if there {
            *seen = true;
        } else if *seen {
            robbed.push(*till);
        }
    }
    if !robbed.is_empty() {
        let x = &mut state.extract;
        x.tills.retain(|(t, _)| !robbed.contains(t));
        x.alert = (x.alert.max(1.0) + alert::PER_ROBBERY * robbed.len() as f32).min(3.99);
        fx.write(FxEvent::notice("SHOP ALARM - THE POLICE ARE ON THEIR WAY"));
        for at in robbed {
            fx.write(FxEvent::Sound { sfx: Sfx::Alarm, at: Some(at) });
        }
    }

    // Deaths: bags dropped, hostiles counted, the high-value target's core.
    let mut kills = 0;
    for (player, health, transform, ..) in &players {
        let dead = !health.alive();
        let known = seen_dead.contains(&player.id);
        if dead && !known {
            seen_dead.push(player.id);
            if player.team == 1 {
                let who = state.extract.role(player.id);
                if who != role::CIVILIAN {
                    kills += 1;
                }
                if who == role::BOSS {
                    let worth = state.extract.run.worth();
                    let at = transform.translation + Vec3::Y * 0.2;
                    for (k, kind) in [valuable::CORE, valuable::CORE, valuable::GOLD, valuable::CHIP].into_iter().enumerate() {
                        let off = Vec3::new((k % 2) as f32 * 0.8 - 0.4, 0.0, (k / 2) as f32 * 0.8 - 0.4);
                        let loot = valuable_loot(kind, worth * 1.5);
                        commands.spawn((MatchEntity, ids.next(), Pickup { loot, life: None }, Transform::from_translation(at + off)));
                    }
                    fx.write(FxEvent::notice(format!("{} IS DOWN - CLAIM THE LOOT", player.name)));
                }
                if state.extract.hvt == Some(player.id) {
                    state.extract.hvt = None;
                    let worth = state.extract.run.worth();
                    let loot = valuable_loot(valuable::CORE, worth * 1.4);
                    commands.spawn((MatchEntity, ids.next(), Pickup { loot, life: None }, Transform::from_translation(transform.translation + Vec3::Y * 0.2)));
                    fx.write(FxEvent::notice("HIGH-VALUE TARGET DOWN - TAKE THE CORE"));
                }
            } else if !state.extract.is_out(player.id) {
                let bag = state.extract.bag(player.id);
                if bag.value > 0 {
                    let loot = Loot::Valuable { kind: valuable::BAG, value: bag.value.min(u16::MAX as u32) as u16, slots: bag.used.max(1) };
                    commands.spawn((MatchEntity, ids.next(), Pickup { loot, life: None }, Transform::from_translation(transform.translation + Vec3::Y * 0.2)));
                    state.extract.bags.retain(|b| b.id != player.id);
                }
                if !state.extract.lost.contains(&player.id) {
                    state.extract.lost.push(player.id);
                    fx.write(FxEvent::notice(format!("{} IS LOST - THEIR BAG IS ON THE GROUND", player.name)));
                }
            }
        } else if !dead && known {
            seen_dead.retain(|id| *id != player.id);
        }
    }
    // Hostiles who kill count for the run.
    if kills > 0 {
        state.extract.alert += alert::PER_KILL * kills as f32;
    }

    // The alert climbs on its own, and announces each new level.
    let before = state.extract.level();
    if state.extract.alert >= 1.0 {
        state.extract.alert = (state.extract.alert + dt / alert::CLIMB).min(3.99);
    }
    let level = state.extract.level();
    if level > before {
        let line = match level {
            1 => "WANTED - THE POLICE ARE HUNTING YOU",
            2 => "HUNTED - ARMOURED UNITS INBOUND",
            _ => "LOCKDOWN - EVERYTHING IS COMING FOR YOU",
        };
        fx.write(FxEvent::notice(line));
        fx.write(FxEvent::Sound { sfx: Sfx::Alarm, at: None });
    }
    // The vault's alarm: the first thing taken from it.
    if let Some(vault) = state.extract.vault {
        let left = pickups.iter().filter(|(t, p)| matches!(p.loot, Loot::Valuable { .. }) && t.translation.distance(vault) < 2.0).count();
        if left < 4 {
            state.extract.vault = None;
            state.extract.alert = (state.extract.alert + 0.9).min(3.99);
            fx.write(FxEvent::notice("VAULT ALARM - THEY KNOW WHERE YOU ARE"));
            fx.write(FxEvent::Sound { sfx: Sfx::Alarm, at: Some(vault) });
        }
    }

    // Where the squad is: hunters go for the nearest of them.
    let squad: Vec<Vec3> = players.iter().filter(|(p, h, ..)| p.team == 0 && h.alive() && !state.extract.hidden(p.id)).map(|(_, _, t, ..)| t.translation).collect();
    state.extract.hunt_tick -= dt;
    if state.extract.hunt_tick <= 0.0 && level >= 1 && !squad.is_empty() {
        state.extract.hunt_tick = 6.0;
        let share = [0.0, 0.7, 0.85, 1.0][level];
        for (player, health, transform, .., bot) in &mut players {
            let Some(mut bot) = bot else { continue };
            // The police and the armoured units hunt; security keeps to its tower, and
            // passers-by keep out of it.
            let who = state.extract.role(player.id);
            if player.team != 1 || !health.alive() || !(who == role::POLICE || who == role::ARMOURED) {
                continue;
            }
            // The same hostiles hunt each time (by id), more of them as the alert climbs.
            if ((player.id as f32 * 0.618).fract()) >= share {
                continue;
            }
            let feet = transform.translation;
            let near = squad.iter().copied().min_by(|a, b| a.distance_squared(feet).total_cmp(&b.distance_squared(feet))).unwrap();
            let blur = Vec2::from_angle(rng.0.range(0.0, std::f32::consts::TAU)) * rng.0.range(2.0, 7.0);
            bot.post = near + Vec3::new(blur.x, 0.0, blur.y);
            bot.guard = false;
        }
    }
    // Reinforcements: the fallen come back at the far edge of the city.
    if level >= 2 {
        state.extract.reinforce_tick -= dt;
        let cap = 6 + 2 * round + 4 * (level as u16 - 2);
        if state.extract.reinforce_tick <= 0.0 && state.extract.reinforced < cap {
            state.extract.reinforce_tick = if level >= 3 { 14.0 } else { 24.0 };
            let wave = if level >= 3 { 3 } else { 2 };
            let mut sent = 0;
            let centre = if squad.is_empty() { Vec3::ZERO } else { squad.iter().copied().sum::<Vec3>() / squad.len() as f32 };
            for (mut player, mut health, mut transform, mut arsenal, mut input, _, bot) in &mut players {
                let who = state.extract.role(player.id);
                if sent >= wave || player.team != 1 || health.alive() || state.extract.hvt == Some(player.id) || who == role::CIVILIAN || who == role::BOSS {
                    continue;
                }
                let Some(mut bot) = bot else { continue };
                crate::player::respawn(&content, &map, &rules, &state, &mut player, &mut health, &mut transform, &mut arsenal, &mut input);
                // They come back as an armoured unit.
                health.max = hostile_health(round) * 1.8;
                health.hp = health.max;
                let gun = npc_gun(&content, &mut rng, &[GunClass::Rifle, GunClass::Shotgun, GunClass::Lmg]);
                arm(&content, &mut arsenal, &mut input, gun);
                set_role(&mut state.extract, player.id, role::ARMOURED);
                bot.civilian = false;
                bot.peaceful = false;
                // From the side of the city away from the squad.
                let away = Vec2::new(-centre.x, -centre.z).normalize_or(Vec2::X) * map.arena * 0.85;
                let side = Vec2::new(-away.y, away.x).normalize_or_zero() * rng.0.range(-30.0, 30.0);
                let p = away + side;
                transform.translation = Vec3::new(p.x, map.height(p.x, p.y) + 0.1, p.y);
                bot.post = centre;
                bot.guard = false;
                seen_dead.retain(|id| *id != player.id);
                state.extract.reinforced += 1;
                sent += 1;
            }
            if sent > 0 {
                fx.write(FxEvent::notice("ARMOURED UNITS INBOUND"));
            }
        }
    }

    // The pickups.
    let mut rode = Vec::new();
    let mut leaves = Vec::new();
    let ExtractState { zones, alert: city_alert, clock, .. } = &mut state.extract;
    for (i, z) in zones.iter_mut().enumerate() {
        match z.state {
            zone::SHUT if *clock >= z.opens => {
                z.state = zone::COMING;
                z.timer = zone::INBOUND;
                *city_alert = (*city_alert + alert::PER_HELI).min(3.99);
                fx.write(FxEvent::notice(format!("{} INBOUND - 20 SECONDS", zone::NAMES[i.min(2)])));
                fx.write(FxEvent::Sound { sfx: Sfx::Horn, at: None });
            }
            zone::COMING => {
                z.timer -= dt;
                if z.timer <= 0.0 {
                    z.state = zone::DOWN;
                    z.timer = zone::WAIT;
                    fx.write(FxEvent::notice(format!("{} IS DOWN - HOLD THE PAD FOR 30 SECONDS", zone::NAMES[i.min(2)])));
                }
            }
            zone::DOWN => {
                z.timer -= dt;
                if z.timer <= 0.0 {
                    leaves.push(i);
                }
            }
            zone::LEAVING_STATE => {
                z.timer -= dt;
                if z.timer <= 0.0 {
                    z.state = zone::GONE;
                }
            }
            _ => {}
        }
    }
    // Everyone still in the city on the pad: no point waiting.
    let x = &state.extract;
    for (i, z) in x.zones.iter().enumerate() {
        if z.state != zone::DOWN || leaves.contains(&i) || zone::WAIT - z.timer < 4.0 {
            continue;
        }
        let mut active = players.iter().filter(|(p, h, ..)| p.team == 0 && h.alive() && !x.is_out(p.id)).peekable();
        if active.peek().is_some() && active.all(|(_, _, t, ..)| t.translation.xz().distance(z.at.xz()) < zone::RADIUS && (t.translation.y - z.at.y).abs() < 4.0) {
            leaves.push(i);
        }
    }
    for i in leaves {
        let z = state.extract.zones[i];
        for (player, health, transform, ..) in &players {
            let aboard = player.team == 0 && health.alive() && !state.extract.is_out(player.id) && transform.translation.xz().distance(z.at.xz()) < zone::RADIUS && (transform.translation.y - z.at.y).abs() < 4.0;
            if aboard {
                rode.push((player.id, i as u8, player.name.clone()));
            }
        }
        let zone = &mut state.extract.zones[i];
        zone.state = zone::LEAVING_STATE;
        zone.timer = zone::LEAVING;
        let count = rode.iter().filter(|r| r.1 == i as u8).count();
        fx.write(FxEvent::notice(if count > 0 { format!("{} LIFTS OFF WITH {count} ABOARD", zone::NAMES[i.min(2)]) } else { format!("{} LEFT EMPTY", zone::NAMES[i.min(2)]) }));
        fx.write(FxEvent::Sound { sfx: Sfx::RocketFly, at: Some(z.at) });
    }
    for (id, zone_index, _) in &rode {
        state.extract.out.push((*id, *zone_index));
        // Downed robots carried aboard come up.
        state.downed.retain(|d| d.player != *id);
        let bag = state.extract.bag(*id);
        state.extract.haul += bag.value;
        if let Some(kit) = state.extract.run.crew.iter_mut().find(|k| k.id == *id) {
            kit.extracted += 1;
            kit.value += bag.value;
        }
    }
    // Riders sit in their helicopter: safe, out of sight, carried off.
    let zones = state.extract.zones.clone();
    for (mut player, _, mut transform, _, mut input, mut mover, _) in &mut players {
        if let Some((_, zi)) = state.extract.out.iter().find(|(o, _)| *o == player.id) {
            let seat = player.id as f32 * 0.9;
            transform.translation = zones[*zi as usize].heli() + Vec3::new(seat.cos() * 0.8, 0.2, seat.sin() * 0.8);
            mover.vertical = 0.0;
            player.protect = 1.0;
            input.buttons = 0;
        }
    }
    // Left behind when the last helicopter goes.
    let last_gone = state.extract.zones.last().is_none_or(|z| z.state >= zone::LEAVING_STATE);
    if last_gone {
        for (player, mut health, ..) in &mut players {
            if player.team == 0 && health.alive() && !state.extract.is_out(player.id) {
                health.hp = 0.0;
                fx.write(FxEvent::notice(format!("{} WAS LEFT BEHIND", player.name)));
            }
        }
    }
    // The round ends once nobody of the squad is still in the city, and the run ends at once
    // when every human player is lost (bots don't carry on a run alone).
    let in_city = players.iter().any(|(p, h, ..)| p.team == 0 && (h.alive() || state.is_downed(p.id)) && !state.extract.is_out(p.id));
    let humans: Vec<u8> = players.iter().filter(|(p, .., bot)| p.team == 0 && bot.is_none()).map(|(p, ..)| p.id).collect();
    let humans_lost = !humans.is_empty()
        && players.iter().filter(|(p, ..)| humans.contains(&p.id)).all(|(p, h, ..)| !h.alive() && !state.is_downed(p.id) && !state.extract.is_out(p.id));
    if (!in_city || humans_lost) && state.extract.insertion <= 0.0 {
        finish_round(&content, &mut state, &mut rng, &players, &mut fx, humans_lost);
    }
}

fn set_role(x: &mut ExtractState, id: u8, who: u8) {
    match x.npcs.iter_mut().find(|(n, _)| *n == id) {
        Some((_, r)) => *r = who,
        None => x.npcs.push((id, who)),
    }
}

/// Round start: the city's own robots (team 1) get their roles, posts and arms. Passers-by
/// stroll the parks and streets unarmed; the police walk the beat with sidearms; tower
/// security holds floors - mostly high up, and better armed and tougher the higher - with a
/// boss on the top floor of each of the tallest towers.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn populate(
    content: &Catalog,
    map: &oz_core::worldgen::World,
    statics: &oz_core::collide::StaticWorld,
    rules: &Rules,
    x: &mut ExtractState,
    rng: &mut SimRng,
    players: &mut Query<(&mut Player, &mut Health, &mut Transform, &mut Arsenal, &mut PlayerInput, &mut Mover, Option<&mut Bot>)>,
    round: u16,
) {
    let mut ids: Vec<u8> = players.iter().filter(|(p, .., bot)| p.team == 1 && bot.is_some()).map(|(p, ..)| p.id).collect();
    ids.sort_unstable();
    let n = ids.len();
    let (civ, pol, sec) = city_population(rules, rules.team_size);
    let total = (civ + pol + sec).max(1);
    let civilians = n * civ / total;
    let police = n * pol / total;
    let security = n - civilians - police;
    // Security's posts: a boss atop each of the tallest towers (one per six guards), then
    // guards on floors picked mostly from the top down.
    let mut bosses: Vec<usize> = (0..map.towers.len()).filter(|i| map.towers[*i].floors >= 8).collect();
    bosses.sort_by_key(|i| std::cmp::Reverse(map.towers[*i].floors));
    bosses.truncate(if security >= 4 { (security / 6).max(1) } else { 0 });
    let mut floors: Vec<(usize, u32, f32)> = Vec::new();
    for (i, t) in map.towers.iter().enumerate() {
        for k in 0..t.floors {
            let frac = k as f32 / (t.floors - 1).max(1) as f32;
            floors.push((i, k, frac + rng.0.range(0.0, 0.45)));
        }
    }
    floors.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut posts: Vec<(Option<(usize, u32)>, bool)> = bosses.iter().map(|i| (Some((*i, map.towers[*i].floors - 1)), true)).collect();
    let mut f = 0;
    while posts.len() < security {
        posts.push((floors.get(f % floors.len().max(1)).map(|(i, k, _)| (*i, *k)), false));
        f += 1;
    }
    x.npcs.clear();
    for (mut player, mut health, mut transform, mut arsenal, mut input, mut mover, bot) in players.iter_mut() {
        let Some(mut bot) = bot else { continue };
        let Some(order) = ids.iter().position(|id| *id == player.id) else { continue };
        let (who, post, gun, hp) = if order < civilians {
            // Most stroll the parks; the rest the pavements.
            let near = if rng.0.chance(0.6) { rng.0.pick(&map.parks).map(|c| (*c, 9.0)) } else { None };
            let post = street_spot(map, statics, rng, near).or_else(|| street_spot(map, statics, rng, None));
            (role::CIVILIAN, post, None, 60.0)
        } else if order < civilians + police {
            let post = street_spot(map, statics, rng, None);
            (role::POLICE, post, npc_gun(content, rng, &[GunClass::Pistol, GunClass::Smg]), hostile_health(round) * 0.9)
        } else {
            let (spot, boss) = posts.get(order - civilians - police).copied().unwrap_or((None, false));
            let tower = spot.map(|(i, k)| (&map.towers[i], k));
            let post = tower.and_then(|(t, k)| tower_spot(map, statics, rng, t, k).or_else(|| tower_spot(map, statics, rng, t, k.saturating_sub(1))));
            let storey = tower.map_or(0, |(_, k)| k);
            let frac = tower.map_or(0.5, |(t, k)| k as f32 / (t.floors - 1).max(1) as f32);
            if boss {
                (role::BOSS, post, npc_gun(content, rng, &[GunClass::Lmg]), hostile_health(round) * 6.0)
            } else {
                (role::GUARD, post, security_gun(content, rng, frac), hostile_health(round) * (1.0 + 0.1 * storey as f32))
            }
        };
        let post = post.unwrap_or(transform.translation);
        *bot = Bot::sentry(post, who == role::GUARD || who == role::BOSS);
        bot.civilian = who == role::CIVILIAN;
        bot.peaceful = who == role::CIVILIAN || who == role::POLICE;
        transform.translation = post;
        mover.vertical = 0.0;
        arm(content, &mut arsenal, &mut input, gun);
        if who == role::CIVILIAN {
            player.gear_left = 0;
        }
        if who == role::BOSS && !player.name.starts_with("BOSS") {
            player.name = format!("BOSS {}", player.name);
        }
        health.max = hp;
        health.hp = hp;
        x.npcs.push((player.id, who));
    }
}

/// The squad's kit for the round: pistol, primary with its upgrades, ammo, armour, gear.
fn kit_out(content: &Catalog, kit: &Kit, player: &mut Player, health: &mut Health, arsenal: &mut Arsenal, input: &mut PlayerInput) {
    for (i, w) in arsenal.weapons.iter_mut().enumerate() {
        w.owned = i == 0;
    }
    let primary = kit.primary as usize;
    if primary > 0 && primary < arsenal.weapons.len() {
        crate::weapons::grant_weapon(arsenal, &content.weapons, primary);
        let def = &content.weapons[primary];
        let w = &mut arsenal.weapons[primary];
        w.progression = Some(kit.progression(kit.primary)).filter(|p| p.total() > 0);
        w.reserve = def.mag.max(1) * (3 + 2 * kit.ammo as u16);
        arsenal.current = kit.primary;
        input.weapon = kit.primary;
    } else {
        arsenal.current = 0;
        input.weapon = 0;
    }
    if let Some(pistol) = arsenal.weapons.first_mut() {
        pistol.ammo = content.weapons[0].mag;
    }
    health.max = 100.0 + ARMOUR_HP[(kit.armour as usize).min(3)];
    health.hp = health.max;
    if let Some(gear) = content.gear.get(kit.gear as usize) {
        player.gear = kit.gear;
        player.gear_left = gear.count + kit.gear_extra;
    }
}

/// The round is over: bank what got out, then shop - or, if nobody got out, the run is over.
fn finish_round(content: &Catalog, state: &mut MatchState, rng: &mut SimRng, players: &Query<(&mut Player, &mut Health, &mut Transform, &mut Arsenal, &mut PlayerInput, &mut Mover, Option<&mut Bot>)>, fx: &mut EventWriter<FxEvent>, humans_lost: bool) {
    let x = &mut state.extract;
    state.phase = Phase::Won;
    if x.out.is_empty() || humans_lost {
        x.run_over = true;
        state.winner = 1;
        state.timer = RUN_OVER;
        fx.write(FxEvent::notice(format!("RUN OVER - {} ROUNDS, ${} BANKED", x.run.round() - 1, x.run.banked)));
        fx.write(FxEvent::Sound { sfx: Sfx::Alarm, at: None });
        return;
    }
    state.winner = 0;
    state.timer = SHOP_SECONDS;
    x.shopping = true;
    x.run.banked += x.haul;
    // The haul is shared out across the whole crew, a bonus for each robot that got out.
    let crew = players.iter().filter(|(p, ..)| p.team == 0).count();
    let survival = 250 * x.run.round() as u32;
    let share = x.haul / crew.max(1) as u32;
    for (p, ..) in players.iter().filter(|(p, ..)| p.team == 0) {
        let bonus = if x.is_out(p.id) { survival } else { 0 };
        let kit = x.run.kit_mut(p.id);
        kit.cash += share + bonus;
        kit.kills += p.kills as u32;
    }
    x.offers = offers(&mut rng.0, x.run.round() + 1);
    x.pick = 0;
    // Bots shop at once and are ready.
    for (p, .., bot) in players.iter() {
        if p.team == 0 && bot.is_some() {
            bot_shopping(content, &mut x.run, p.id);
            x.ready.push(p.id);
        }
    }
    fx.write(FxEvent::notice(format!("EXTRACTED - ${} BANKED, ${share} EACH", x.haul)));
    fx.write(FxEvent::Sound { sfx: Sfx::Dawn, at: None });
}

/// Between rounds: count the shop down (sooner once every human is ready), then relaunch on
/// the next city; or, the run over, back to round 1 once the summary has been up.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn shop_phase(dt: f32, _content: &Catalog, rules: &Rules, state: &mut MatchState, rng: &mut SimRng, relaunch: &mut Relaunch, players: &Query<(&mut Player, &mut Health, &mut Transform, &mut Arsenal, &mut PlayerInput, &mut Mover, Option<&mut Bot>)>, fx: &mut EventWriter<FxEvent>) {
    let humans: Vec<u8> = players.iter().filter(|(p, .., bot)| p.team == 0 && bot.is_none()).map(|(p, ..)| p.id).collect();
    if state.extract.shopping && !humans.is_empty() && humans.iter().all(|id| state.extract.ready.contains(id)) {
        state.timer = state.timer.min(3.0);
    }
    state.timer -= dt;
    if state.timer > 0.0 || relaunch.0.is_some() {
        return;
    }
    let seed = rng.0.next_u64();
    if state.extract.run_over {
        // Everyone back to the lobby (friends stay together); the next run starts from there.
        relaunch.0 = Some(next_rules(rules, Run::default(), seed));
        return;
    }
    let x = &state.extract;
    let offer = x.offers.get(x.pick as usize).copied().unwrap_or_default();
    let mut run = x.run.clone();
    run.round += 1;
    run.contract = offer.mods;
    run.district = offer.district;
    // The city's time of day and weather ride the lobby's settings into the next round.
    state.time_mode = if offer.mods & contract::NIGHT != 0 { 2 } else { (seed % 2) as u8 };
    state.weather_mode = 0;
    fx.write(FxEvent::notice(format!("ROUND {} - INSERTING", run.round)));
    relaunch.0 = Some(next_rules(rules, run, seed));
}
