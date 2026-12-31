//! Iron Town's horde mode content: the guns (stock and reforged), the husks, and the rules.
//! The round director, points, perks and the rest live in `oz_sim::zombies`.

use oz_core::arsenal::{Caliber, slot};
use oz_core::kit::gun;
use oz_sim::prelude::*;

/// Reforged names for the kit guns, by kit index; anything newer gets a generic one.
fn reforged_name(index: usize, name: &'static str) -> &'static str {
    match index {
        gun::PISTOL => "SUPERNOVA PISTOL",
        gun::SMG => "RIPTIDE SMG",
        gun::SHOTGUN => "TSUNAMI SHOTGUN",
        gun::CARBINE => "PATHFINDER CARBINE",
        gun::LANCE => "THUNDER LANCE",
        gun::LAUNCHER => "SOLAR FLARE",
        crate::ROCKET_LAUNCHER => "HELLFIRE ROCKET LAUNCHER",
        gun::MINIGUN => "HURRICANE LMG",
        gun::SNIPER => "FARSHOT RIFLE",
        gun::BURST => "POSEIDON BURST",
        gun::REVOLVER => "HARBOR MASTER",
        gun::DMR => "WATCHTOWER DMR",
        gun::BREACHER => "BATTERING RAM",
        gun::PDW => "SWARM PDW",
        gun::BATTLE_RIFLE => "BASTION RIFLE",
        gun::BULLPUP => "WARLORD BULLPUP",
        gun::MACHINE_PISTOL => "KILLER BEE",
        gun::DRUM_SMG => "TRENCH STORM",
        gun::CQB => "PHANTOM CQB",
        gun::LEVER => "FRONTIER JUSTICE",
        gun::ANTI_MATERIEL => "TITAN RIFLE",
        gun::ROTARY => "MAELSTROM ROTARY",
        _ => Box::leak(format!("{name} MK II").into_boxed_str()),
    }
}

/// The hottest load a caliber takes: the reforge's tracer and kick.
fn hot_load(caliber: Caliber) -> u8 {
    oz_core::arsenal::ammo_for(caliber).len().saturating_sub(1) as u8
}

fn husk(name: &'static str, hp: f32, speed: f32, radius: f32, damage: f32, interval: f32, gibs: Paint) -> EnemyDef {
    EnemyDef {
        name,
        hp,
        speed,
        radius,
        damage,
        attack_interval: interval,
        reward: 0,
        threat: 1,
        first_wave: 1,
        brain: Brain::Melee,
        prefers: Prefers::Players,
        boss: false,
        gibs,
        // Drawn by the client's own husk rig (see `oz_client::zombies_hud`).
        model: BlockModel::new(),
    }
}

/// Guns that only turn up in the horde mode's salvage crate.
fn horde_only(layout: oz_core::worldgen::Layout, weapons: &[WeaponDef]) -> Vec<WeaponDef> {
    let lance = &weapons[gun::LANCE];
    let launcher = &weapons[gun::LAUNCHER];
    let pistol = &weapons[gun::PISTOL];
    let shotgun = &weapons[gun::SHOTGUN];
    let frame = lance.frame.unwrap_or(GunFrame::RIFLE);
    let mut guns = vec![
        // A ray pistol: a fast run of glowing plasma darts that pop on whatever they strike.
        WeaponDef {
            name: "PHOTON REPEATER",
            blurb: "A ray pistol out of a pulp magazine. Snaps off darts of cyan plasma that pop on whatever they strike.",
            caliber: Caliber::Energy,
            action: Action::Semi,
            mode: FireMode::Projectile { speed: 72.0, gravity: 0.0 },
            mag: 18,
            reserve: 144,
            infinite_reserve: false,
            damage: 240.0,
            splash: 1.3,
            interval: 0.18,
            reload: 1.5,
            range: 40.0,
            recoil: 0.6,
            sound: Voice::ArcLance,
            frame: Some(GunFrame {
                body: Paint::White,
                accent: Paint::Aether,
                furniture: Paint::Red,
                shape: ReceiverShape::Round,
                barrel_shape: BarrelShape::Rails,
                bore: 0.06,
                ..pistol.frame.unwrap_or(GunFrame::RIFLE)
            }),
            ..pistol.clone()
        },
        // An energy scattergun: a fan of violet sparks that shreds anything close.
        WeaponDef {
            name: "NOVA SCATTER",
            blurb: "Splits a star into a fistful of violet sparks. Shreds whatever is close; useless past a few rooms.",
            caliber: Caliber::Energy,
            mag: shotgun.mag.max(8),
            damage: shotgun.damage * 1.9,
            reload: shotgun.reload * 0.8,
            sound: Voice::ArcLance,
            frame: Some(GunFrame {
                body: Paint::Dark,
                accent: Paint::Violet,
                furniture: Paint::Steel,
                barrel_shape: BarrelShape::Shroud,
                ..shotgun.frame.unwrap_or(GunFrame::RIFLE)
            }),
            ..shotgun.clone()
        },
        // A continuous cutting laser: hold the trigger and sweep.
        WeaponDef {
            name: "SOLAR LANCE",
            blurb: "A continuous cutting laser. Hold the trigger and sweep it across them.",
            class: GunClass::Rifle,
            action: Action::Auto,
            mode: FireMode::Beam,
            mag: 90,
            reserve: 360,
            damage: 13.0,
            interval: 0.05,
            reload: 2.2,
            spread: 0.0,
            ads_spread: 1.0,
            range: 32.0,
            recoil: 0.04,
            sound: Voice::ArcLance,
            frame: Some(GunFrame { body: Paint::White, accent: Paint::Red, furniture: Paint::Dark, barrel: 0.5, bore: 0.06, barrel_shape: BarrelShape::Shroud, ..frame }),
            ..lance.clone()
        },
        // Every bolt bursts into a crackling ball that fries whatever stands next to the target.
        WeaponDef {
            name: "ARC CASTER",
            blurb: "Bolts of lightning that burst over everything near what they hit.",
            class: GunClass::Rifle,
            action: Action::Semi,
            mag: 12,
            reserve: 96,
            damage: 140.0,
            splash: 2.6,
            interval: 0.32,
            reload: 2.0,
            range: 60.0,
            recoil: 0.9,
            frame: Some(GunFrame { body: Paint::Steel, accent: Paint::Blue, furniture: Paint::Teal, barrel: 0.3, bore: 0.07, barrel_shape: BarrelShape::Rails, ..frame }),
            ..lance.clone()
        },
        // A slow orb of violet plasma that caves in a whole crowd.
        WeaponDef {
            name: "GRAVITON",
            blurb: "Lobs a slow orb of plasma that implodes, crushing everything around it.",
            caliber: Caliber::Energy,
            mag: 4,
            reserve: 24,
            damage: 320.0,
            splash: 5.0,
            interval: 0.7,
            reload: 2.6,
            mode: FireMode::Projectile { speed: 24.0, gravity: 1.5 },
            frame: Some(GunFrame { body: Paint::Dark, accent: Paint::Violet, furniture: Paint::Purple, ..launcher.frame.unwrap_or(GunFrame::RIFLE) }),
            ..launcher.clone()
        },
    ];
    guns.push(map_special(layout, weapons));
    guns
}

/// Each horde map's own crate gun, found nowhere else.
fn map_special(layout: oz_core::worldgen::Layout, weapons: &[WeaponDef]) -> WeaponDef {
    use oz_core::worldgen::Layout;
    let lance = &weapons[gun::LANCE];
    let frame = lance.frame.unwrap_or(GunFrame::RIFLE);
    // A short, fat beam: hold it on them.
    let beam = |name, blurb, damage: f32, splash: f32, range: f32, body, accent, furniture, barrel_shape| WeaponDef {
        name,
        blurb,
        class: GunClass::Rifle,
        action: Action::Auto,
        mode: FireMode::Beam,
        mag: 70,
        reserve: 280,
        damage,
        splash,
        interval: 0.05,
        reload: 2.0,
        spread: 0.0,
        ads_spread: 1.0,
        range,
        recoil: 0.04,
        sound: Voice::ArcLance,
        frame: Some(GunFrame { body, accent, furniture, barrel: 0.4, bore: 0.08, barrel_shape, ..frame }),
        ..lance.clone()
    };
    match layout {
        // The surgeon's last tool: a red cutting laser that takes them apart up close.
        Layout::Hospital => beam(
            "BONESAW LASER",
            "Theatre Three's surgical laser, wired straight to the mains. Short, red, and it cuts through anything.",
            44.0,
            0.0,
            12.0,
            Paint::White,
            Paint::Red,
            Paint::Steel,
            BarrelShape::Fluted,
        ),
        // A blast furnace's tuyere, pulled out still roaring: a short gout of fire that spreads.
        Layout::CinderWorks => beam(
            "FURNACE BELLOWS",
            "A blast furnace's throat, torn out still roaring. A short gout of fire that splashes over the crowd.",
            26.0,
            1.8,
            14.0,
            Paint::Rust,
            Paint::Spark,
            Paint::Iron,
            BarrelShape::Brake,
        ),
        // A marsh light in a lantern: slow drifting wisps that burst in a cold green flare.
        Layout::Blackfen => WeaponDef {
            name: "WISP LANTERN",
            blurb: "A marsh light caught in a lamp. Lets out slow green wisps that drift into the crowd and burst.",
            caliber: Caliber::Energy,
            action: Action::Semi,
            mag: 6,
            reserve: 48,
            damage: 520.0,
            splash: 3.8,
            interval: 0.55,
            reload: 2.2,
            mode: FireMode::Projectile { speed: 15.0, gravity: 0.0 },
            sound: Voice::ArcLance,
            frame: Some(GunFrame { body: Paint::Teal, accent: Paint::Green, furniture: Paint::Wood, ..weapons[gun::LAUNCHER].frame.unwrap_or(GunFrame::RIFLE) }),
            ..weapons[gun::LAUNCHER].clone()
        },
        // A pharaoh's guard rifle: a hail of golden sun-darts.
        Layout::Necropolis => {
            let carbine = &weapons[gun::CARBINE];
            WeaponDef {
                name: "SCARAB REPEATER",
                blurb: "The tomb guard's rifle. Spits a hail of golden sun-darts that sting like a swarm.",
                caliber: Caliber::Energy,
                action: Action::Auto,
                mag: 36,
                reserve: 288,
                damage: 120.0,
                splash: 0.9,
                interval: 0.11,
                reload: 2.0,
                range: 45.0,
                mode: FireMode::Projectile { speed: 65.0, gravity: 0.0 },
                sound: Voice::ArcLance,
                frame: Some(GunFrame { body: Paint::Gold, accent: Paint::Glow, furniture: Paint::Sandstone, barrel_shape: BarrelShape::Shroud, ..carbine.frame.unwrap_or(GunFrame::RIFLE) }),
                ..carbine.clone()
            }
        }
        // The knife thrower's act, wound up on a spring: a stream of blades off a calliope drum.
        Layout::HollowFair => {
            let smg = &weapons[gun::DRUM_SMG];
            WeaponDef {
                name: "CALLIOPE",
                blurb: "A steam organ that found a better tune. Pipes out bursting notes as fast as you can crank it.",
                caliber: Caliber::Energy,
                action: Action::Auto,
                mag: 50,
                reserve: 300,
                damage: 88.0,
                splash: 1.2,
                interval: 0.1,
                reload: 2.3,
                range: 40.0,
                mode: FireMode::Projectile { speed: 48.0, gravity: 1.5 },
                sound: Voice::ArcLance,
                frame: Some(GunFrame { body: Paint::Coral, accent: Paint::Glow, furniture: Paint::Gold, barrel_shape: BarrelShape::Fluted, ..smg.frame.unwrap_or(GunFrame::RIFLE) }),
                ..smg.clone()
            }
        }
        // An alarm gun off the slopes, loaded with something colder than flares.
        Layout::WhiteoutLodge => WeaponDef {
            name: "AVALANCHE GUN",
            blurb: "They used it to bring the snow down. Lobs a charge of blue cold that bursts across the slope.",
            caliber: Caliber::Energy,
            action: Action::Semi,
            mag: 5,
            reserve: 40,
            damage: 640.0,
            splash: 4.2,
            interval: 0.65,
            reload: 2.3,
            mode: FireMode::Projectile { speed: 34.0, gravity: 9.0 },
            sound: Voice::ArcLance,
            frame: Some(GunFrame { body: Paint::Red, accent: Paint::Aether, furniture: Paint::Walnut, ..weapons[gun::LAUNCHER].frame.unwrap_or(GunFrame::RIFLE) }),
            ..weapons[gun::LAUNCHER].clone()
        },
        // A drowned captain's blunderbuss: a roar of green ghost-shot.
        _ => {
            let double = &weapons[gun::DOUBLE];
            WeaponDef {
                name: "SPECTRAL BLUNDERBUSS",
                blurb: "A drowned captain's blunderbuss, still loaded. Roars out a cone of green ghost-shot.",
                caliber: Caliber::Energy,
                mag: double.mag.max(3),
                damage: double.damage * 2.2,
                reload: double.reload * 0.85,
                sound: Voice::ArcLance,
                frame: Some(GunFrame { body: Paint::Iron, accent: Paint::Green, furniture: Paint::Wood, barrel_shape: BarrelShape::Brake, ..double.frame.unwrap_or(GunFrame::RIFLE) }),
                ..double.clone()
            }
        }
    }
}

/// Each horde map's wonder weapon: built from three parts found about the map.
fn wonder(layout: oz_core::worldgen::Layout, weapons: &[WeaponDef]) -> WeaponDef {
    use oz_core::worldgen::Layout;
    let lance = &weapons[gun::LANCE];
    let launcher = &weapons[gun::LAUNCHER];
    let frame = lance.frame.unwrap_or(GunFrame::RIFLE);
    match layout {
        // Lightning straight out of the swamp: a beam that arcs through a crowd.
        Layout::Blackfen => WeaponDef {
            name: "MIRE TEMPEST",
            blurb: "A storm in a bottle. A beam of lightning that arcs through the crowd round whatever it touches.",
            class: GunClass::Rifle,
            action: Action::Auto,
            mode: FireMode::Beam,
            mag: 120,
            reserve: 480,
            damage: 30.0,
            splash: 2.4,
            interval: 0.05,
            reload: 2.4,
            spread: 0.0,
            ads_spread: 1.0,
            range: 36.0,
            recoil: 0.05,
            frame: Some(GunFrame { body: Paint::Teal, accent: Paint::Aether, furniture: Paint::Dark, barrel: 0.55, bore: 0.08, barrel_shape: BarrelShape::Rails, ..frame }),
            ..lance.clone()
        },
        // The sun, held in a staff: a searing beam that sets everything it crosses alight.
        Layout::Necropolis => WeaponDef {
            name: "DUSKFALL SUNSTAFF",
            blurb: "The sun on a stick. A searing golden beam that burns all it touches and scorches the crowd behind.",
            class: GunClass::Rifle,
            action: Action::Auto,
            mode: FireMode::Beam,
            mag: 100,
            reserve: 400,
            damage: 36.0,
            splash: 2.0,
            interval: 0.05,
            reload: 2.2,
            spread: 0.0,
            ads_spread: 1.0,
            range: 42.0,
            recoil: 0.05,
            frame: Some(GunFrame { body: Paint::Gold, accent: Paint::Glow, furniture: Paint::Sandstone, barrel: 0.7, bore: 0.07, barrel_shape: BarrelShape::Shroud, ..frame }),
            ..lance.clone()
        },
        // A crash cart that never stopped: a ball of lightning that stops every heart in the room.
        Layout::Hospital => WeaponDef {
            name: "LAZARUS ENGINE",
            blurb: "The crash cart that never stopped. Hurls a crackling ball of lightning that stops every heart in the room.",
            caliber: Caliber::Energy,
            mag: 4,
            reserve: 32,
            damage: 1100.0,
            splash: 5.5,
            interval: 0.75,
            reload: 2.6,
            mode: FireMode::Projectile { speed: 38.0, gravity: 0.5 },
            frame: Some(GunFrame { body: Paint::White, accent: Paint::Aether, furniture: Paint::Red, ..launcher.frame.unwrap_or(GunFrame::RIFLE) }),
            ..launcher.clone()
        },
        // A ghost ship's bow-chaser: hurls cannonballs of green wraithfire that burst over a
        // whole deck.
        Layout::Isle => WeaponDef {
            name: "WRAITHFIRE CULVERIN",
            blurb: "The Widow's own bow-chaser, sawn down to carry. Hurls cannonballs of green ghost-fire that burst over a whole deck.",
            caliber: Caliber::Energy,
            mag: 3,
            reserve: 30,
            damage: 1300.0,
            splash: 6.5,
            interval: 0.8,
            reload: 2.8,
            mode: FireMode::Projectile { speed: 44.0, gravity: 3.0 },
            frame: Some(GunFrame { body: Paint::Iron, accent: Paint::Green, furniture: Paint::Wood, ..launcher.frame.unwrap_or(GunFrame::RIFLE) }),
            ..launcher.clone()
        },
        // The last act: a wheel of fireworks that goes off in the middle of the crowd.
        Layout::HollowFair => WeaponDef {
            name: "GRAND FINALE",
            blurb: "Every firework the fair had left, in one barrel. Each shot is the end of the show for whoever is under it.",
            caliber: Caliber::Energy,
            mag: 5,
            reserve: 40,
            damage: 1000.0,
            splash: 6.0,
            interval: 0.6,
            reload: 2.5,
            mode: FireMode::Projectile { speed: 40.0, gravity: 4.0 },
            frame: Some(GunFrame { body: Paint::Purple, accent: Paint::Glow, furniture: Paint::Gold, ..launcher.frame.unwrap_or(GunFrame::RIFLE) }),
            ..launcher.clone()
        },
        // The heart of a glacier: a beam so cold it goes on through the crowd.
        Layout::WhiteoutLodge => WeaponDef {
            name: "WINTER'S HEART",
            blurb: "A splinter of the glacier, still beating. A pale beam that freezes whatever it touches, and those who stand near.",
            class: GunClass::Rifle,
            action: Action::Auto,
            mode: FireMode::Beam,
            mag: 110,
            reserve: 440,
            damage: 33.0,
            splash: 2.2,
            interval: 0.05,
            reload: 2.3,
            spread: 0.0,
            ads_spread: 1.0,
            range: 40.0,
            recoil: 0.05,
            frame: Some(GunFrame { body: Paint::Ice, accent: Paint::Aether, furniture: Paint::Steel, barrel: 0.6, bore: 0.08, barrel_shape: BarrelShape::Fluted, ..frame }),
            ..lance.clone()
        },
        // The foundry's heart: lobs molten slag that bursts in a sea of fire.
        _ => WeaponDef {
            name: "CINDER HEART",
            blurb: "The foundry's molten heart. Lobs globs of white-hot slag that burst over a whole room.",
            caliber: Caliber::Energy,
            mag: 6,
            reserve: 48,
            damage: 900.0,
            splash: 6.5,
            interval: 0.55,
            reload: 2.4,
            mode: FireMode::Projectile { speed: 30.0, gravity: 6.0 },
            frame: Some(GunFrame { body: Paint::Iron, accent: Paint::Spark, furniture: Paint::Rust, ..launcher.frame.unwrap_or(GunFrame::RIFLE) }),
            ..launcher.clone()
        },
    }
}

pub fn catalog(rules: &Rules) -> Catalog {
    let mut weapons = crate::weapons();
    let specials = horde_only(rules.recipe.layout, &weapons);
    weapons.extend(specials);
    // The map's wonder weapon is always the last of the stock guns.
    let wonder_weapon = wonder(rules.recipe.layout, &weapons);
    weapons.push(wonder_weapon);
    for (i, weapon) in weapons.iter_mut().enumerate() {
        weapon.price = Cost::FREE;
        weapon.reserve = weapon.reserve.max((weapon.mag * 5).clamp(24, 360));
        if i == gun::PISTOL {
            weapon.infinite_reserve = false;
            weapon.reserve = 80;
        }
    }
    let base = weapons.len();
    for i in 0..base {
        let mut w = weapons[i].clone();
        w.name = reforged_name(i, w.name);
        w.damage *= if i == gun::PISTOL { 3.0 } else { 2.2 };
        w.mag = ((w.mag as f32 * 1.5).ceil() as u16).max(w.mag + 1);
        w.reserve = (w.reserve * 2).min(600);
        w.interval *= 0.9;
        w.reload *= 0.85;
        if i == gun::PISTOL {
            w.splash = w.splash.max(1.6);
        }
        w.defaults[slot::AMMO] = hot_load(w.caliber);
        if let Some(frame) = w.frame.as_mut() {
            frame.body = Paint::Dark;
            // Energy guns keep burning in their own colour once reforged.
            if w.caliber != Caliber::Energy || !frame.accent.unlit() {
                frame.accent = Paint::Violet;
            }
            frame.furniture = Paint::Purple;
        }
        for part in &mut w.model.parts {
            if !part.paint.unlit() {
                part.paint = if part.paint == Paint::Dark { Paint::Purple } else { Paint::Dark };
            } else {
                part.paint = Paint::Violet;
            }
        }
        weapons.push(w);
    }
    Catalog {
        weapons,
        attachments: standard_attachments(),
        enemies: vec![
            husk("HUSK", 150.0, 1.3, 0.42, 55.0, 1.0, Paint::Rust),
            husk("SLAG BRUTE", 150.0, 2.6, 0.6, 90.0, 1.4, Paint::Iron),
            husk("CRAWLER", 150.0, 1.0, 0.4, 35.0, 1.1, Paint::Rust),
            // Overcharged: sprints in, and bursts when scrapped (see `oz_sim::zombies::kind::VOLT`).
            husk("VOLT HUSK", 150.0, 4.8, 0.4, 40.0, 0.9, Paint::Teal),
            // Pounces from a few metres out and climbs after you (see `oz_sim::zombies::kind`).
            husk("LEAPER", 150.0, 4.2, 0.38, 38.0, 0.8, Paint::Green),
            // Hangs back and lobs acid.
            husk("SPITTER", 150.0, 1.9, 0.42, 30.0, 1.2, Paint::LeafLight),
            // Screams the others into a frenzy.
            husk("SHRIEKER", 150.0, 2.2, 0.42, 45.0, 1.0, Paint::Violet),
            // The boss every tenth round (see `oz_sim::zombies::kind::JUGGERNAUT`).
            husk("JUGGERNAUT", 150.0, 2.3, 0.6, 85.0, 1.6, Paint::Iron),
        ],
        perks: vec![
            PerkDef { name: "NONE", blurb: "", effect: PerkEffect::Speed(1.0) },
            PerkDef { name: "FLEETFOOT", blurb: "Run and walk faster", effect: PerkEffect::Speed(1.15) },
        ],
        gear: vec![
            GearDef { name: "FRAG GRENADE", blurb: "Two a round", kind: GearKind::Frag { damage: 400.0, radius: 6.5 }, count: 2, weight: 0.4 },
            // Only from a FLASH PACK power-up: husks facing the blast reel about dazed.
            GearDef { name: "FLASHBANG", blurb: "Dazes husks facing the blast", kind: GearKind::Flash { radius: 11.0, seconds: 4.0 }, count: 3, weight: 0.3 },
        ],
        wonder: Some(base - 1),
        ..Default::default()
    }
}

/// Horde: you, friends and bots against endless rounds of husks.
pub fn horde_rules(_seed: u64) -> Rules {
    Rules {
        // Its place in Iron Town's mode list (after domination and search and destroy).
        mode: 6,
        recipe: WorldRecipe::horde(oz_core::worldgen::Layout::CinderWorks),
        day_seconds: 0.0,
        objective_hp: 0.0,
        mining: false,
        difficulty: 1.0,
        start_stock: Stock::default(),
        starter_weapons: 1 << gun::PISTOL,
        // Nobody respawns on a timer: the fallen are back at the next round.
        respawn_seconds: 1.0e6,
        pvp: false,
        team_size: 2,
        score_limit: 0,
        hunt: false,
        ranked: false,
        loot: false,
        horde: true,
        team_revives: false,
        lobby_all_modes: false,
        extract: false,
        battle: false,
        run: Default::default(),
        forge: None,
        forging: false,
        host_picks: false,
        custom: None,
        time_limit: 0.0,
        no_bots: false,
        map: 0,
        domination: false,
        bomb: false,
    }
}
