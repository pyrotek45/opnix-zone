//! Iron Town - close-quarters team deathmatch in a procedural town.
//!
//! 1v1 up to 3v3 (or more), with bots filling every empty slot. Players pick
//! a class - two weapons with free attachments, a perk and a piece of gear -
//! and fight to a score limit.
//!
//! The whole game is this one file: a catalog and rules. The lobby, team
//! balancing, bots, scoring, movement, weapons, netcode, rendering and menus
//! all come from the shared Opnix Zone crates.

use bevy::prelude::*;
use oz_core::kit::gun;
use oz_sim::prelude::*;

pub mod zombies;
pub mod server;
pub use zombies::horde_rules;

pub const ROCKET_LAUNCHER: usize = gun::STINGER + 1;

pub(crate) fn weapons() -> Vec<WeaponDef> {
    let mut weapons = oz_core::kit::standard_guns();
    let launcher = &weapons[gun::LAUNCHER];
    weapons.push(WeaponDef {
        name: "HELIOS ROCKET LAUNCHER",
        blurb: "Single-shot, straight-flying rockets. Hit hard, then take cover to reload.",
        mag: 1,
        reserve: 3,
        damage: 120.0,
        splash: 5.0,
        interval: 1.2,
        reload: 3.8,
        spread: 0.006,
        range: 100.0,
        recoil: 2.2,
        weight: 9.0,
        mode: FireMode::Projectile { speed: 52.0, gravity: 0.0 },
        frame: Some(GunFrame {
            body: Paint::Iron, accent: Paint::Gold, furniture: Paint::Dark,
            // A long tube, fired from the shoulder (see `WeaponDef::shoulder_fired`).
            width: 0.16, height: 0.17, receiver: 0.62, barrel: 0.52, bore: 0.15,
            shape: ReceiverShape::Round, barrel_shape: BarrelShape::Shroud, mag: MagShape::Internal,
            stock: StockShape::None, fore: Foregrip::Vertical, handguard: false,
            ..launcher.frame.unwrap_or(GunFrame::RIFLE)
        }),
        ..launcher.clone()
    });
    weapons
}

pub fn catalog(_: &Rules) -> Catalog {
    let mut weapons = weapons();
    // Competitive tuning only. The Horde catalog retains its own progression.
    weapons[gun::SMG].damage = 22.0;
    weapons[gun::PDW].damage = 17.0;
    weapons[gun::DRUM_SMG].damage = 25.0;
    weapons[gun::STINGER].damage = 18.0;
    weapons[gun::SHOTGUN].damage = 25.0;
    weapons[gun::SHOTGUN].spread = 0.09;
    weapons[gun::BREACHER].damage = 14.0;
    weapons[gun::DOUBLE].damage = 22.0;
    weapons[gun::DOUBLE].interval = 0.26;
    weapons[gun::AUTO_SHOTGUN].damage = 16.0;
    for weapon in &mut weapons {
        weapon.price = Cost::FREE;
        // Versus balance: generous reserves, no shopping. Launchers keep their small
        // reserve: one spare load, so the blast is a tool, not the whole fight.
        if weapon.class != GunClass::Launcher {
            weapon.reserve = weapon.mag * 4;
        }
    }
    weapons[0].reserve = 0;
    Catalog {
        weapons,
        attachments: standard_attachments(),
        perks: vec![
            PerkDef { name: "LIGHTWEIGHT", blurb: "Move 12% faster", effect: PerkEffect::Speed(1.12) },
            PerkDef { name: "PLATE CARRIER", blurb: "A 30-point plate shield on every spawn (it does not grow back), but the plates weigh 3 kg", effect: PerkEffect::Health(30.0) },
            PerkDef { name: "FAST HANDS", blurb: "Reload 35% faster", effect: PerkEffect::Reload(0.65) },
            PerkDef { name: "DEADEYE", blurb: "30% tighter spread", effect: PerkEffect::Spread(0.7) },
            PerkDef { name: "SCAVENGER", blurb: "Kills refill a magazine of reserve ammo", effect: PerkEffect::Scavenger },
            PerkDef { name: "GHOST", blurb: "Never shows on enemy radar", effect: PerkEffect::Ghost },
            PerkDef { name: "FLAK JACKET", blurb: "Take 55% less explosive damage", effect: PerkEffect::FlakJacket(0.45) },
            PerkDef { name: "QUICK DRAW", blurb: "Aim and swap 30% faster", effect: PerkEffect::Handling(1.3) },
            PerkDef { name: "STEADY HANDS", blurb: "40% tighter hip fire", effect: PerkEffect::Hipfire(0.6) },
            PerkDef { name: "DEAD SILENCE", blurb: "Your footsteps barely make a sound, to players and bots alike", effect: PerkEffect::Quiet },
            PerkDef { name: "BANDOLIER", blurb: "One extra piece of gear every life", effect: PerkEffect::ExtraGear(1) },
            PerkDef { name: "SECOND WIND", blurb: "Health starts coming back twice as soon, twice as fast", effect: PerkEffect::Regen(2.0) },
            PerkDef { name: "HARDLINE", blurb: "Every killstreak needs one kill fewer", effect: PerkEffect::Hardline },
            PerkDef { name: "TRACKER", blurb: "Hear enemies coming: anyone on their feet within 30 m shows on your radar", effect: PerkEffect::Tracker },
            PerkDef { name: "FREE RUNNER", blurb: "Climb ladders 40% faster and clear long vaults quicker", effect: PerkEffect::Climber(1.4) },
            PerkDef { name: "SECOND CHANCE", blurb: "Once a life, a killing blow downs you instead: crawl and fight on with your sidearm until your systems fail or a teammate gets you up", effect: PerkEffect::SecondChance },
        ],
        gear: vec![
            GearDef { name: "FRAG GRENADE", blurb: "Thrown explosive with a wide blast", kind: GearKind::Frag { damage: 205.0, radius: 11.5 }, count: 2, weight: 0.4 },
            GearDef { name: "STIM", blurb: "Instantly restores 70 health and puts out fire", kind: GearKind::Stim { heal: 70.0 }, count: 2, weight: 0.15 },
            GearDef { name: "SMOKE", blurb: "A thick cloud that blocks sight for 12 seconds", kind: GearKind::Smoke { radius: 5.5, seconds: 12.0 }, count: 2, weight: 0.35 },
            GearDef { name: "FLASHBANG", blurb: "Blinds and deafens anyone facing the blast", kind: GearKind::Flash { radius: 12.0, seconds: 3.5 }, count: 2, weight: 0.3 },
            GearDef { name: "PROXIMITY MINE", blurb: "Arms after a second, blows when an enemy comes close", kind: GearKind::Mine { damage: 170.0, radius: 5.5 }, count: 2, weight: 0.6 },
            GearDef { name: "THROWING KNIFE", blurb: "Silent, fast, lethal on a direct hit", kind: GearKind::Knife { damage: 160.0 }, count: 3, weight: 0.25 },
            GearDef { name: "AMMO PACK", blurb: "Refills reserves for you and teammates nearby", kind: GearKind::Ammo { radius: 6.0 }, count: 1, weight: 1.5 },
        ],
        ..default()
    }
}

/// Team deathmatch. `team_size` and the biome can be changed from the menu.
pub fn deathmatch_rules(seed: u64) -> Rules {
    Rules {
        mode: 0,
        recipe: WorldRecipe::town(seed, Biome::IronShoals),
        day_seconds: 0.0,
        objective_hp: 0.0,
        mining: false,
        difficulty: 1.0,
        start_stock: Stock::default(),
        // Pistol and carbine until the player picks a class.
        starter_weapons: (1 << oz_core::kit::gun::PISTOL) | (1 << oz_core::kit::gun::CARBINE),
        // Long enough to watch the kill-cam replay of how you went down.
        respawn_seconds: 5.5,
        pvp: true,
        team_size: 2,
        score_limit: 25,
        hunt: false,
        ranked: false,
        loot: false,
        time_limit: 0.0,
        no_bots: false,
        map: 0,
        domination: false,
        bomb: false,
        horde: false,
        team_revives: true,
        lobby_all_modes: false,
        extract: false,
        run: Default::default(),
    }
}

/// Terrorist hunt: your squad (you, friends, and bots for any empty seats) clears a town
/// held by a crowd of hostiles that hold posts, patrol, and come running at noise.
/// Hostiles never respawn; the squad shares a few lives.
pub fn hunt_rules(seed: u64) -> Rules {
    Rules { team_revives: false, hunt: true, team_size: 1, score_limit: 0, ..deathmatch_rules(seed) }
}

/// Extraction: the squad (bots for any empty seats) drops into a neon city held by patrolling
/// hostiles, loots it, and gets out on a helicopter to keep what it found; between rounds it
/// spends the haul in the shop. Endless, harder every round (see `oz_sim::extraction`).
pub fn extraction_rules(seed: u64) -> Rules {
    Rules {
        team_revives: true,
        hunt: true,
        extract: true,
        team_size: 4,
        score_limit: 0,
        recipe: oz_core::worldgen::WorldRecipe::metropolis(seed, oz_core::worldgen::Weather::from_seed(seed)),
        ..deathmatch_rules(seed)
    }
}

/// Ranked team deathmatch: the same fight, for rank points.
pub fn ranked_rules(seed: u64) -> Rules {
    Rules { team_revives: false, ranked: true, team_size: 4, ..deathmatch_rules(seed) }
}

/// Scavenge: team deathmatch where you spawn with a pistol and loot the town for the rest.
pub fn scavenge_rules(seed: u64) -> Rules {
    Rules { loot: true, team_size: 3, score_limit: 30, ..deathmatch_rules(seed) }
}

/// Domination: three points around town; every point a team holds scores over time.
/// Kills score nothing - the points do.
pub fn domination_rules(seed: u64) -> Rules {
    Rules { domination: true, team_size: 4, score_limit: 200, ..deathmatch_rules(seed) }
}

/// Search and destroy: one life a round, attackers plant, defenders defuse. First to four rounds.
pub fn search_rules(seed: u64) -> Rules {
    Rules { team_revives: false, bomb: true, team_size: 4, score_limit: 4, ..deathmatch_rules(seed) }
}

pub struct IronTownPlugin;

impl Plugin for IronTownPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Modes(vec![
            ModeDef { name: "TEAM DEATHMATCH", blurb: "Two squads, one town. Bots fill empty slots. First to the score limit wins.", playable: true, rules: deathmatch_rules, catalog },
            ModeDef { name: "SCAVENGE", blurb: "Spawn with a pistol. Guns, ammo, gear and armour lie around town; the fallen drop theirs. Keep fighting to stay armed.", playable: true, rules: scavenge_rules, catalog },
            ModeDef { name: "RANKED TEAM DEATHMATCH", blurb: "Team deathmatch for rank: wins climb from bronze to diamond, losses cost points.", playable: true, rules: ranked_rules, catalog },
            ModeDef {
                name: "TERRORIST HUNT",
                blurb: "Clear the town of hostiles. They hear gunfire and footsteps: suppressors and a light step keep you hidden.",
                playable: true,
                rules: hunt_rules,
                catalog,
            },
            ModeDef {
                name: "DOMINATION",
                blurb: "Take and hold points A, B and C. Stand on a point to capture it - faster with friends. Every point you hold scores; first to 200 wins.",
                playable: true,
                rules: domination_rules,
                catalog,
            },
            ModeDef {
                name: "SEARCH AND DESTROY",
                blurb: "One life per round. Attackers carry the bomb to site A or B and plant it; defenders hold the sites and defuse. Sides swap at half time; first to 4 rounds.",
                playable: true,
                rules: search_rules,
                catalog,
            },
            ModeDef {
                name: "HORDE",
                blurb: "Co-op survival: endless rounds of scrap husks. Earn points, buy guns off the walls, open doors, restore power for perks, reforge your gun. Hold Use to revive.",
                playable: true,
                rules: horde_rules,
                catalog: zombies::catalog,
            },
            ModeDef {
                name: "EXTRACTION",
                blurb: "Drop into a neon city, loot it and get out on a helicopter to keep what you carry. Patrols hunt you as the alert climbs. Spend the haul between rounds on guns, upgrades, armour and abilities - then go again, harder.",
                playable: true,
                rules: extraction_rules,
                catalog,
            },
        ]));
        app.add_plugins((oz_sim::zombies::HordePlugin, oz_sim::extraction::ExtractionPlugin));
    }
}
