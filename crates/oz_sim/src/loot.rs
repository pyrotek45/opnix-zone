//! Scavenge: everyone spawns with a pistol and a spare magazine; everything else is
//! found. Weapons (with whatever parts they come with), ammo, gear and armour lie
//! around the town and come back a while after they are taken. Anyone who goes down
//! drops their gun and some ammo, so the fighting keeps everyone supplied.
//!
//! Walk over ammo, gear and armour to take them. Walk over a gun to take it while a
//! hand is free (you carry two); with both full, press Use to swap the gun you are
//! holding for it - yours drops where you stand.
//!
//! Every spot is somewhere both teams can walk to from their spawns (the nav grid decides,
//! ladders included): never inside anything, on a roof with no way up or under water. Better
//! guns are harder to find: each spot has a [`Tier`] - the riskier the spot (upper floors, the
//! middle of the map, between the bases), the rarer what lies there. Pistols, SMGs and
//! shotguns turn up everywhere; rifles and marksman rifles mostly at the riskier spots; sniper
//! rifles, machine guns, launchers and the costliest attachments only at the riskiest.
//!
//! The other versus modes have no loot, but the fallen there sometimes drop a box of
//! ammo (always when their killer is running dry), so nobody is left with an empty gun.

use crate::{
    net::NetIds,
    player::{Arsenal, Health, Player, PlayerInput},
    session::{Content, Map, MatchEntity, Statics},
    sim_dt,
    state::{CommandEvent, FxEvent, MatchState, Phase, PlayerCommand, Rules, SimRng},
};
use bevy::prelude::*;
use oz_core::{
    arsenal::{GunClass, SLOT_COUNT, WeaponDef, options, resolve},
    collide::StaticWorld,
    content::Catalog,
    rng::Rng,
    synth::Sfx,
    worldgen::World as GameMap,
};

/// How rare what lies at a loot spot is, by how risky the spot is to reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    Common,
    Uncommon,
    Rare,
}

impl Tier {
    /// The tier a gun belongs to: sidearms, SMGs and shotguns are common, rifles (and the
    /// marksman rifles among them) uncommon, sniper rifles, machine guns and launchers rare.
    pub fn of(def: &WeaponDef) -> Tier {
        match def.class {
            GunClass::Pistol | GunClass::Smg | GunClass::Shotgun | GunClass::Tool => Tier::Common,
            GunClass::Rifle => Tier::Uncommon,
            GunClass::Sniper | GunClass::Lmg | GunClass::Launcher => Tier::Rare,
        }
    }
}

/// What a pickup gives.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Loot {
    Weapon { index: u8, parts: [u8; SLOT_COUNT], ammo: u16, reserve: u16 },
    Ammo,
    /// A catalog gear index.
    Gear(u8),
    Armor,
    /// A killstreak supply crate (`killstreak::SupplyCrate`): not taken like loot.
    Supply { team: u8, uses: u8 },
    /// Extraction: something worth credits, taking up bag slots (see `extraction::valuable`).
    Valuable { kind: u8, value: u16, slots: u8 },
    /// Forged maps: full repair.
    Health,
    /// Forged maps: a while of double damage or speed (see `custom::boost`).
    Boost { kind: u8, seconds: u8 },
}

/// What a pad on a forged map always holds, and how long it stays empty (0: for good).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offer {
    pub role: oz_core::forge::Role,
    /// Which gun, or which gear.
    pub value: u8,
    pub every: f32,
}

/// How long a boost from a pad lasts, in seconds.
pub const BOOST_SECONDS: u8 = 20;

/// The guns a weapon pad can hold, in the order its setting steps through them.
pub fn pad_guns(content: &Catalog) -> Vec<u8> {
    content.weapons.iter().enumerate().filter(|(_, w)| w.frame.is_some()).map(|(i, _)| i as u8).collect()
}

impl Offer {
    fn loot(&self, content: &Catalog) -> Option<Loot> {
        use oz_core::forge::Role;
        Some(match self.role {
            Role::Weapon => {
                let guns = pad_guns(content);
                let index = *guns.get(self.value as usize % guns.len().max(1))?;
                let def = content.weapons.get(index as usize)?;
                Loot::Weapon { index, parts: def.defaults, ammo: def.mag, reserve: def.reserve.max(def.mag * 2) }
            }
            Role::Ammo => Loot::Ammo,
            Role::Health => Loot::Health,
            Role::Shield => Loot::Armor,
            Role::Power => Loot::Boost { kind: crate::custom::boost::POWER, seconds: BOOST_SECONDS },
            Role::Haste => Loot::Boost { kind: crate::custom::boost::HASTE, seconds: BOOST_SECONDS },
            Role::Gear => Loot::Gear((self.value as usize % content.gear.len().max(1)) as u8),
            _ => return None,
        })
    }
}

/// Something lying on the ground to take.
#[derive(Component, Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Pickup {
    pub loot: Loot,
    /// Dropped by a fallen player: gone after this many seconds. Placed loot does not expire.
    pub life: Option<f32>,
}

/// A place loot appears, and when it comes back after being taken.
#[derive(Component, Clone, Copy, Debug)]
pub struct LootSpot {
    pub at: Vec3,
    pub tier: Tier,
    pub wait: f32,
    pub stocked: Option<Entity>,
    /// A pad on a forged map: always the same thing.
    pub offer: Option<Offer>,
}

/// Marks a downed player whose gun has already been dropped.
#[derive(Component)]
pub struct Dropped;

/// How many places loot appears.
const SPOTS: usize = 46;
/// Seconds before an emptied spot is restocked.
const RESTOCK: f32 = 35.0;
/// How long a dropped gun stays.
const DROP_LIFE: f32 = 45.0;
/// Reach for picking things up.
const REACH: f32 = 1.4;
/// Armour raises maximum health to this.
pub const ARMORED: f32 = 150.0;

/// Loot runs in scavenge, and in terrorist hunt (fallen hostiles drop their guns and ammo).
pub fn scavenge(rules: Option<Res<Rules>>) -> bool {
    rules.is_some_and(|rules| rules.loot || rules.hunt)
}

/// Is there anything to pick up: scavenged loot, or pads on a forged map?
pub fn lying_about(rules: Option<Res<Rules>>) -> bool {
    rules.is_some_and(|rules| rules.loot || rules.hunt || crate::custom::pads::gives(&rules))
}

/// Chance a gun at a spot of each tier is of each tier: (common, uncommon, rare).
pub const GUN_ODDS: [[f32; 3]; 3] = [[0.85, 0.15, 0.0], [0.35, 0.55, 0.10], [0.0, 0.35, 0.65]];

/// What appears at a spot: mostly guns (with a random set of parts), then ammo, gear, armour.
/// The spot's tier sets how good a gun it holds and how many and how costly its parts.
pub fn roll(content: &Catalog, rng: &mut Rng, tier: Tier) -> Loot {
    let guns: Vec<u8> = (1..content.weapons.len() as u8).filter(|i| content.weapons[*i as usize].frame.is_some()).collect();
    let r = rng.unit();
    if r < 0.45 && !guns.is_empty() {
        // Which tier of gun, then which gun of that tier (falling back to any).
        let odds = GUN_ODDS[tier as usize];
        let pick = rng.unit();
        let want = if pick < odds[0] { Tier::Common } else if pick < odds[0] + odds[1] { Tier::Uncommon } else { Tier::Rare };
        let of_tier: Vec<u8> = guns.iter().copied().filter(|i| Tier::of(&content.weapons[*i as usize]) == want).collect();
        let pool = if of_tier.is_empty() { &guns } else { &of_tier };
        let index = pool[rng.below(pool.len())];
        let def = &content.weapons[index as usize];
        let mut parts = def.defaults;
        let fit = match tier {
            Tier::Common => 0.2,
            Tier::Uncommon => 0.45,
            Tier::Rare => 0.7,
        };
        for (slot, part) in parts.iter_mut().enumerate() {
            let mut choices = options(def, &content.attachments, slot);
            // The costliest third of the parts for a slot only turn up at the rare spots, the
            // middle third from the uncommon ones up.
            choices.sort_by_key(|c| c.3);
            let keep = match tier {
                Tier::Common => choices.len().div_ceil(3),
                Tier::Uncommon => (choices.len() * 2).div_ceil(3),
                Tier::Rare => choices.len(),
            };
            choices.truncate(keep.max(1).min(choices.len()));
            if rng.chance(fit) && !choices.is_empty() {
                *part = choices[rng.below(choices.len())].0 as u8;
            }
        }
        let state = oz_core::arsenal::WeaponState { equipped: parts, ..Default::default() };
        let mag = resolve(def, &state, &content.attachments).mag;
        Loot::Weapon { index, parts, ammo: mag, reserve: mag * 2 }
    } else if r < 0.75 {
        Loot::Ammo
    } else if r < 0.9 && !content.gear.is_empty() {
        Loot::Gear(rng.below(content.gear.len()) as u8)
    } else {
        Loot::Armor
    }
}

/// Where loot lies on a map: `count` spots both teams can walk to from their spawns, each
/// with its tier - the riskiest fifth rare, the next third uncommon, the rest common.
pub fn loot_spots(map: &GameMap, statics: &StaticWorld, nav: &crate::nav::Nav, rng: &mut SimRng, count: usize) -> Vec<(Vec3, Tier)> {
    let spawns: Vec<Vec3> = (0..2u8)
        .map(|team| {
            let p = map.team_spawns[team as usize].first().copied().unwrap_or(map.spawn);
            Vec3::new(p.x, crate::player::ground_under(map, statics, p.x, p.y, map.height(p.x, p.y) + 1.0), p.y)
        })
        .collect();
    let centre = (spawns[0].xz() + spawns[1].xz()) * 0.5;
    let reach = (spawns[0].xz().distance(spawns[1].xz()) * 0.5).max(20.0);
    let mut found: Vec<(Vec3, f32)> = Vec::with_capacity(count);
    for _ in 0..count * 40 {
        if found.len() >= count {
            break;
        }
        // A point on any floor: round the waypoints indoors, anywhere in the arena outside.
        let (x, z) = if let Some(p) = rng.0.pick(&map.waypoints).copied() {
            (p.x + rng.0.range(-1.5, 1.5), p.z + rng.0.range(-1.5, 1.5))
        } else {
            let r = map.arena * 0.95;
            (rng.0.range(-r, r), rng.0.range(-r, r))
        };
        if !map.in_bounds(x, z) || map.team_spawns.iter().flatten().any(|s| s.distance(Vec2::new(x, z)) < 12.0) {
            continue;
        }
        let ground = map.height(x, z);
        let level = rng.0.below(3) as f32;
        let at = Vec3::new(x, crate::player::ground_under(map, statics, x, z, ground + level * 3.2 + 1.0), z);
        // Dry, clear of everything solid, apart from the other spots, and walkable to.
        let dry = at.y > map.water + 0.1;
        let clear = !statics.blocked(at.x, at.z, at.y + 0.05, 1.7, 0.45);
        let apart = found.iter().all(|(p, _)| p.distance(at) > 4.0);
        if !(dry && clear && apart && spawns.iter().all(|s| nav.reaches(*s, at))) {
            continue;
        }
        // Risk: up off the ground (upper floors, roofs, ledges), and out in the middle.
        let height = ((at.y - ground) / 3.2).clamp(0.0, 2.0);
        let middle = 1.0 - (at.xz().distance(centre) / reach).clamp(0.0, 1.0);
        found.push((at, height * 0.6 + middle));
    }
    let mut order: Vec<usize> = (0..found.len()).collect();
    order.sort_by(|a, b| found[*b].1.total_cmp(&found[*a].1));
    let mut tiers = vec![Tier::Common; found.len()];
    for (rank, &i) in order.iter().enumerate() {
        let f = rank as f32 / found.len().max(1) as f32;
        tiers[i] = if f < 0.2 { Tier::Rare } else if f < 0.55 { Tier::Uncommon } else { Tier::Common };
    }
    found.into_iter().zip(tiers).map(|((at, _), tier)| (at, tier)).collect()
}

/// Authority: lays the loot spots out once per match (after the lobby).
#[allow(clippy::too_many_arguments)]
pub fn place_spots(mut commands: Commands, map: Res<Map>, statics: Res<Statics>, nav: Option<Res<crate::nav::Nav>>, mut rng: ResMut<SimRng>, spots: Query<(), With<LootSpot>>, state: Res<MatchState>, rules: Res<Rules>) {
    // Loot lying about town is scavenge only; hunt just has what hostiles drop.
    if !rules.loot || !spots.is_empty() || state.phase == Phase::Lobby {
        return;
    }
    let built;
    let nav = match nav.as_deref() {
        Some(nav) => nav,
        None => {
            built = crate::nav::Nav::build(&map, &statics);
            &built
        }
    };
    for (at, tier) in loot_spots(&map, &statics, nav, &mut rng, SPOTS) {
        commands.spawn((MatchEntity, LootSpot { at, tier, wait: rng.0.range(0.0, 2.0), stocked: None, offer: None }));
    }
}

/// Puts the kit for scavenge on a player: a pistol, one spare magazine, no gear.
pub fn strip(content: &oz_core::content::Catalog, player: &mut Player, arsenal: &mut Arsenal) {
    let pistol = content.weapons.iter().position(|w| w.frame.is_some()).unwrap_or(0);
    for (index, (weapon, def)) in arsenal.weapons.iter_mut().zip(&content.weapons).enumerate() {
        weapon.owned = index == pistol;
        if weapon.owned {
            weapon.equipped = def.defaults;
            weapon.ammo = def.mag;
            weapon.reserve = def.mag;
        }
    }
    arsenal.current = pistol as u8;
    arsenal.reload = 0.0;
    player.gear_left = 0;
}

/// Authority: restocks spots, ages dropped guns, drops the guns of the fallen, and hands
/// out whatever players walk over (or ask for with Use).
#[allow(clippy::too_many_arguments)]
pub fn run_loot(
    time: Res<Time>,
    content: Res<Content>,
    mut state: ResMut<MatchState>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    mut spots: Query<&mut LootSpot>,
    mut full_told: Local<Vec<(u8, f32)>>,
    mut pickups: Query<(Entity, &Transform, &mut Pickup)>,
    mut players: Query<(Entity, &mut Player, &Transform, &mut PlayerInput, &mut Arsenal, &mut Health, Has<Dropped>), Without<Pickup>>,
    mut orders: MessageReader<CommandEvent>,
    mut fx: MessageWriter<FxEvent>,
    rules: Res<Rules>,
) {
    let dt = sim_dt(&time);
    if state.phase == Phase::Lobby {
        return;
    }
    // Restock empty spots.
    for mut spot in &mut spots {
        if spot.stocked.is_some_and(|e| pickups.get(e).is_ok()) {
            continue;
        }
        if spot.stocked.take().is_some() {
            spot.wait = match spot.offer {
                Some(offer) if offer.every <= 0.0 => f32::MAX,
                Some(offer) => offer.every,
                None => RESTOCK,
            };
        }
        spot.wait -= dt;
        if spot.wait <= 0.0 {
            let Some(loot) = spot.offer.map_or_else(|| Some(roll(&content.0, &mut rng.0, spot.tier)), |offer| offer.loot(&content)) else { continue };
            spot.stocked = Some(commands.spawn((MatchEntity, ids.next(), Pickup { loot, life: None }, Transform::from_translation(spot.at))).id());
        }
    }
    // Dropped guns do not lie around forever.
    for (entity, _, mut pickup) in &mut pickups {
        if let Some(life) = pickup.life.as_mut() {
            *life -= dt;
            if *life <= 0.0 {
                commands.entity(entity).despawn();
            }
        }
    }
    let drop_at = |commands: &mut Commands, ids: &mut NetIds, at: Vec3, loot: Loot| {
        commands.spawn((MatchEntity, ids.next(), Pickup { loot, life: Some(DROP_LIFE) }, Transform::from_translation(at)));
    };
    // The fallen drop what they held (anything but the starting pistol) and some ammo.
    for (entity, _, transform, _, arsenal, health, dropped) in &mut players {
        if health.alive() {
            if dropped {
                commands.entity(entity).remove::<Dropped>();
            }
            continue;
        }
        // (Where only pads give things, the fallen leave ammo now and then: see `drop_ammo`.)
        if dropped || !(rules.loot || rules.hunt) {
            continue;
        }
        commands.entity(entity).insert(Dropped);
        let index = arsenal.current as usize;
        if let (Some(weapon), Some(def)) = (arsenal.weapons.get(index), content.weapons.get(index))
            && index != 0
            && def.frame.is_some()
        {
            drop_at(&mut commands, &mut ids, transform.translation + Vec3::new(0.3, 0.0, 0.0), Loot::Weapon { index: index as u8, parts: weapon.equipped, ammo: weapon.ammo, reserve: weapon.reserve });
        }
        drop_at(&mut commands, &mut ids, transform.translation - Vec3::new(0.3, 0.0, 0.0), Loot::Ammo);
    }

    // Use near a gun with both hands full: swap.
    let swaps: Vec<u8> = orders.read().filter(|o| o.command == PlayerCommand::Pickup).map(|o| o.player).collect();

    for (_, mut player, transform, mut input, mut arsenal, mut health, _) in &mut players {
        if !health.alive() {
            continue;
        }
        let feet = transform.translation;
        let wants_swap = swaps.contains(&player.id) && !state.is_downed(player.id);
        let mut best_swap: Option<(f32, Entity)> = None;
        for (entity, at, pickup) in &pickups {
            let offset = at.translation - feet;
            if offset.xz().length() > REACH || offset.y.abs() > 1.6 {
                continue;
            }
            let owned: Vec<usize> = (0..arsenal.weapons.len()).filter(|i| arsenal.owns(*i)).collect();
            let taken = match pickup.loot {
                Loot::Ammo => take_ammo(&content, &mut arsenal).then(|| "AMMO".to_string()),
                Loot::Armor => {
                    let base = crate::custom::health(&rules, &state, player.id, player.team, crate::player::BASE_HEALTH);
                    let armored = base * ARMORED / crate::player::BASE_HEALTH;
                    (health.max < armored).then(|| {
                        // Patched up to the base, with a fresh plate shield over it.
                        health.max = armored;
                        health.hp = (health.hp.max(base) + armored - base).min(armored);
                        "ARMOUR PLATES".to_string()
                    })
                }
                Loot::Health => (health.hp < health.max || player.lost != 0).then(|| {
                    health.hp = health.max;
                    player.lost = 0;
                    player.limb_hp = [crate::player::LIMB_HP; 4];
                    player.burn_time = 0.0;
                    "FULL REPAIR".to_string()
                }),
                Loot::Boost { kind, seconds } => {
                    crate::custom::play::give_boost(&mut state, player.id, kind, seconds as f32);
                    Some(if kind == crate::custom::boost::POWER { "DOUBLE DAMAGE" } else { "OVERDRIVE" }.to_string())
                }
                Loot::Gear(index) => content.gear.get(index as usize).and_then(|gear| {
                    (player.gear != index || player.gear_left < gear.count).then(|| {
                        player.gear = index;
                        player.gear_left = gear.count;
                        gear.name.to_string()
                    })
                }),
                Loot::Supply { .. } => None,
                Loot::Valuable { kind, value, slots } => state.extract.stash(player.id, kind, value, slots).or_else(|| {
                    let now = time.elapsed_secs();
                    if !full_told.iter().any(|(id, at)| *id == player.id && now - at < 4.0) {
                        full_told.retain(|(id, _)| *id != player.id);
                        full_told.push((player.id, now));
                        fx.write(FxEvent::tell(player.id, "BAG FULL"));
                    }
                    None
                }),
                Loot::Weapon { index, parts, ammo, reserve } => {
                    let i = index as usize;
                    let Some(def) = content.weapons.get(i) else { continue };
                    if owned.contains(&i) {
                        // The same gun again: strip it for ammo.
                        let weapon = &mut arsenal.weapons[i];
                        (weapon.reserve < def.reserve.max(def.mag * 4)).then(|| {
                            weapon.reserve = (weapon.reserve + ammo + reserve).min(def.reserve.max(def.mag * 4));
                            format!("{} AMMO", def.name)
                        })
                    } else if owned.len() < 2 {
                        let weapon = &mut arsenal.weapons[i];
                        weapon.owned = true;
                        weapon.equipped = parts;
                        weapon.ammo = ammo;
                        weapon.reserve = reserve;
                        input.weapon = index;
                        Some(def.name.to_string())
                    } else {
                        if wants_swap && best_swap.is_none_or(|(d, _)| offset.length() < d) {
                            best_swap = Some((offset.length(), entity));
                        }
                        None
                    }
                }
            };
            if let Some(what) = taken {
                commands.entity(entity).despawn();
                fx.write(FxEvent::tell(player.id, format!("+ {what}")));
                fx.write(FxEvent::Sound { sfx: Sfx::Buy, at: Some(feet) });
                break;
            }
        }
        // Swap the gun in hand for the one on the floor.
        if let Some((_, entity)) = best_swap
            && let Ok((_, _, pickup)) = pickups.get(entity)
            && let Loot::Weapon { index, parts, ammo, reserve } = pickup.loot
        {
            let current = arsenal.current as usize;
            if let Some(held) = arsenal.weapons.get(current).copied() {
                arsenal.weapons[current].owned = false;
                drop_at(&mut commands, &mut ids, feet + Vec3::Y * 0.1, Loot::Weapon { index: current as u8, parts: held.equipped, ammo: held.ammo, reserve: held.reserve });
            }
            let weapon = &mut arsenal.weapons[index as usize];
            weapon.owned = true;
            weapon.equipped = parts;
            weapon.ammo = ammo;
            weapon.reserve = reserve;
            arsenal.current = index;
            arsenal.reload = 0.0;
            input.weapon = index;
            commands.entity(entity).despawn();
            let name = content.weapons.get(index as usize).map_or("", |d| d.name);
            fx.write(FxEvent::tell(player.id, format!("+ {name}")));
            fx.write(FxEvent::Sound { sfx: Sfx::Swap, at: Some(feet) });
        }
    }
}

/// An ammo box: two magazines more for every gun carried, up to what it can hold.
/// False if every gun is already full.
fn take_ammo(content: &Content, arsenal: &mut Arsenal) -> bool {
    let mut any = false;
    for (weapon, def) in arsenal.weapons.iter_mut().zip(&content.weapons) {
        let cap = def.reserve.max(def.mag * 4);
        if weapon.owned && !def.infinite_reserve && weapon.reserve < cap {
            weapon.reserve = (weapon.reserve + def.mag.max(1) * 2).min(cap);
            any = true;
        }
    }
    any
}

/// Is a gun carried running dry: less than a spare magazine left behind the one loaded?
/// (Sidearms with endless reserve do not count: nobody wants to be left with only those.)
pub fn low_on_ammo(content: &Content, arsenal: &Arsenal) -> bool {
    arsenal.weapons.iter().zip(&content.weapons).any(|(weapon, def)| weapon.owned && !def.infinite_reserve && def.mag > 0 && weapon.reserve < def.mag)
}

/// Versus modes without loot: the fallen sometimes drop ammo.
pub fn ammo_drops(rules: Option<Res<Rules>>) -> bool {
    rules.is_some_and(|rules| rules.pvp && !rules.loot && !rules.hunt)
}

/// Chance someone killed drops an ammo box when their killer is not short of ammo.
pub const AMMO_DROP_CHANCE: f32 = 0.25;
/// Most dropped ammo boxes lying about at once.
const AMMO_DROPS: usize = 6;
/// How long a dropped ammo box lies before it goes.
const AMMO_LIFE: f32 = 30.0;

/// Authority, versus modes without loot: a kill sometimes leaves an ammo box where the
/// victim fell, always when the killer is low on ammo. Never more than a few at once:
/// past that the oldest one goes.
#[allow(clippy::too_many_arguments)]
pub fn drop_ammo(
    content: Res<Content>,
    state: Res<MatchState>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    mut kills: MessageReader<FxEvent>,
    players: Query<(&Player, &Transform, &Arsenal)>,
    boxes: Query<(Entity, &Pickup)>,
) {
    let killed: Vec<(u8, u8)> = kills.read().filter_map(|e| if let FxEvent::Killed { victim, by, .. } = *e { Some((victim, by)) } else { None }).collect();
    if state.phase == Phase::Lobby || killed.is_empty() {
        return;
    }
    let mut lying: Vec<(Entity, f32)> = boxes.iter().filter_map(|(e, p)| (p.loot == Loot::Ammo).then_some((e, p.life?))).collect();
    for (victim, by) in killed {
        let Some((_, at, _)) = players.iter().find(|(p, ..)| p.id == victim) else { continue };
        let short = players.iter().find(|(p, ..)| p.id == by).is_some_and(|(_, _, arsenal)| low_on_ammo(&content, arsenal));
        if !short && !rng.0.chance(AMMO_DROP_CHANCE) {
            continue;
        }
        if lying.len() >= AMMO_DROPS {
            // Make room: the one with the least time left goes.
            lying.sort_by(|a, b| b.1.total_cmp(&a.1));
            if let Some((oldest, _)) = lying.pop() {
                commands.entity(oldest).despawn();
            }
        }
        let entity = commands.spawn((MatchEntity, ids.next(), Pickup { loot: Loot::Ammo, life: Some(AMMO_LIFE) }, Transform::from_translation(at.translation + Vec3::Y * 0.1))).id();
        lying.push((entity, AMMO_LIFE));
    }
}

/// Authority, versus modes without loot: ages the dropped ammo boxes and hands them to
/// whoever walks over one with room for it.
pub fn take_dropped_ammo(
    time: Res<Time>,
    content: Res<Content>,
    mut commands: Commands,
    mut boxes: Query<(Entity, &Transform, &mut Pickup)>,
    mut players: Query<(&Player, &Transform, &mut Arsenal, &Health)>,
    mut fx: MessageWriter<FxEvent>,
) {
    let dt = sim_dt(&time);
    for (entity, at, mut pickup) in &mut boxes {
        let (Loot::Ammo, Some(life)) = (pickup.loot, pickup.life.as_mut()) else { continue };
        *life -= dt;
        if *life <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let taker = players.iter_mut().find(|(_, feet, arsenal, health)| {
            let offset = at.translation - feet.translation;
            health.alive() && offset.xz().length() < REACH && offset.y.abs() < 1.6 && arsenal.weapons.iter().zip(&content.weapons).any(|(w, d)| w.owned && !d.infinite_reserve && w.reserve < d.reserve.max(d.mag * 4))
        });
        if let Some((player, feet, mut arsenal, _)) = taker {
            take_ammo(&content, &mut arsenal);
            commands.entity(entity).despawn();
            fx.write(FxEvent::tell(player.id, "+ AMMO".to_string()));
            fx.write(FxEvent::Sound { sfx: Sfx::Buy, at: Some(feet.translation) });
        }
    }
}

/// Where a bot with empty hands should go: the nearest gun on the ground.
pub fn nearest_gun<'a>(from: Vec3, pickups: impl Iterator<Item = (&'a Transform, &'a Pickup)>) -> Option<Vec3> {
    pickups
        .filter(|(_, p)| matches!(p.loot, Loot::Weapon { .. }))
        .map(|(t, _)| t.translation)
        .min_by(|a, b| a.distance_squared(from).total_cmp(&b.distance_squared(from)))
}

/// Packs loot for a snapshot: (sub, aux, 24 bits of parts).
pub fn encode(loot: &Loot) -> (u8, u8, u32) {
    match *loot {
        Loot::Ammo => (0, 0, 0),
        Loot::Armor => (1, 0, 0),
        Loot::Gear(index) => (2, index, 0),
        Loot::Weapon { index, parts, .. } => (3, index, parts.iter().enumerate().fold(0u32, |bits, (i, p)| bits | ((*p as u32 & 7) << (i * 3)))),
        Loot::Supply { team, uses } => (4, team, uses as u32),
        Loot::Valuable { kind, value, slots } => (5, kind, value as u32 | (slots as u32) << 16),
        Loot::Health => (6, 0, 0),
        Loot::Boost { kind, seconds } => (7, kind, seconds as u32),
    }
}

pub fn decode(sub: u8, aux: u8, packed: u32) -> Loot {
    match sub {
        0 => Loot::Ammo,
        1 => Loot::Armor,
        2 => Loot::Gear(aux),
        4 => Loot::Supply { team: aux, uses: (packed & 0xff) as u8 },
        5 => Loot::Valuable { kind: aux, value: (packed & 0xffff) as u16, slots: (packed >> 16 & 0xff) as u8 },
        6 => Loot::Health,
        7 => Loot::Boost { kind: aux, seconds: packed as u8 },
        _ => Loot::Weapon { index: aux, parts: std::array::from_fn(|i| ((packed >> (i * 3)) & 7) as u8), ammo: 0, reserve: 0 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use oz_core::worldgen::{Biome, Layout, Theme, Weather, WorldRecipe};

    /// Every gun lies where both teams can walk to it, never in anything, on a roof with no
    /// way up or under water; the riskier spots hold the rarer guns, and across many seeds
    /// common guns turn up most, rare ones least.
    #[test]
    fn guns_lie_within_reach_and_the_best_are_hardest_to_find() {
        let catalog = Catalog { weapons: oz_core::kit::standard_guns(), ..Default::default() };
        let mut recipes: Vec<(String, WorldRecipe)> = Vec::new();
        for seed in [1u64, 4, 9, 16] {
            recipes.push((format!("town {seed}"), WorldRecipe::themed(seed, Biome::IronShoals, Theme::ALL[seed as usize % Theme::ALL.len()])));
            recipes.push((format!("small town {seed}"), WorldRecipe::grid_town(Layout::SmallTown, seed, Biome::IronShoals)));
        }
        for layout in [Layout::Mountainside, Layout::OfficeTower, Layout::Crossroads, Layout::Dockyard, Layout::SpaceStation] {
            recipes.push((format!("{layout:?}"), WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear)));
        }
        let mut found = [[0usize; 3]; 3];
        for (what, recipe) in recipes {
            let map = GameMap::generate(recipe);
            let statics = map.statics();
            let nav = crate::nav::Nav::build(&map, &statics);
            let mut rng = SimRng(Rng::new(recipe.seed ^ 0x100f));
            let spots = loot_spots(&map, &statics, &nav, &mut rng, SPOTS);
            assert!(spots.len() >= SPOTS * 3 / 4, "{what}: only {} loot spots", spots.len());
            let spawns: Vec<Vec3> = (0..2).map(|t| {
                let p = map.team_spawns[t].first().copied().unwrap_or(map.spawn);
                Vec3::new(p.x, crate::player::ground_under(&map, &statics, p.x, p.y, map.height(p.x, p.y) + 1.0), p.y)
            }).collect();
            let mut counts = [0usize; 3];
            for &(at, tier) in &spots {
                assert!(at.y > map.water + 0.1, "{what}: loot under water at {at:?}");
                assert!(!statics.blocked(at.x, at.z, at.y + 0.05, 1.7, 0.45), "{what}: loot inside something at {at:?}");
                for s in &spawns {
                    assert!(nav.reaches(*s, at), "{what}: loot at {at:?} cannot be reached from {s:?}");
                }
                counts[tier as usize] += 1;
            }
            assert!(counts.iter().all(|c| *c > 0), "{what}: tiers {counts:?}");
            for &(_, tier) in &spots {
                for _ in 0..40 {
                    if let Loot::Weapon { index, .. } = roll(&catalog, &mut rng.0, tier) {
                        found[tier as usize][Tier::of(&catalog.weapons[index as usize]) as usize] += 1;
                    }
                }
            }
        }
        eprintln!("guns by spot tier (common, uncommon, rare): {found:?}");
        // Common spots never hold the rare guns; rare spots mostly do.
        assert_eq!(found[0][2], 0);
        assert!(found[2][2] > found[2][0] + found[2][1] / 2);
        // Over the whole map, common guns are the most found and rare the least.
        let total: Vec<usize> = (0..3).map(|g| (0..3).map(|t| found[t][g]).sum()).collect();
        assert!(total[0] > total[1] && total[1] > total[2], "guns found by tier {total:?}");
    }

    #[test]
    fn loot_round_trips_through_a_snapshot() {
        for loot in [Loot::Ammo, Loot::Armor, Loot::Gear(3), Loot::Supply { team: 1, uses: 2 }, Loot::Weapon { index: 7, parts: [1, 0, 2, 3, 0, 1, 4], ammo: 0, reserve: 0 }] {
            let (sub, aux, packed) = encode(&loot);
            assert_eq!(decode(sub, aux, packed), loot);
        }
    }
}
