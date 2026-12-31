//! Where vehicles stand at the start of a match, in every mode: the motor pools and posts of
//! a battlefield, the places marked in Forge, and those a custom game asks for by the bases.

use bevy::prelude::*;
use oz_core::{collide::Aabb, forge::{ForgeMap, Role, TIMERS}, worldgen::World as GameMap};

use super::vehicle::{Kind, Vehicle};
use crate::{
    custom::Opt,
    objective::NEUTRAL,
    player::ground_under,
    session::{Map, Statics},
    state::Rules,
};

/// One place a vehicle stands, and comes back to.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub kind: Kind,
    pub at: Vec3,
    pub yaw: f32,
    pub team: u8,
    /// The objective it belongs to, if any: then it is for whoever holds that.
    pub post: Option<u8>,
    /// Seconds until a lost one is replaced.
    pub again: f32,
}

impl Place {
    /// The vehicle that stands here.
    pub fn vehicle(&self, id: u16) -> Vehicle {
        // (One at a post is nobody's until somebody holds the post.)
        let team = if self.post.is_some() { NEUTRAL } else { self.team };
        Vehicle { post: self.post, open: self.post.is_none() && team == NEUTRAL, again: self.again, ..Vehicle::new(id, self.kind, team, self.at, self.yaw) }
    }
}

/// Every place for a vehicle in this match.
#[derive(Resource, Default)]
pub struct Motors {
    pub places: Vec<Place>,
    battle: bool,
}

impl Motors {
    /// May there be vehicles at all?
    pub fn any(&self) -> bool {
        self.battle || !self.places.is_empty()
    }
}

/// What a custom game puts at each base, by its setting.
fn fleet(setting: f32) -> &'static [Kind] {
    match setting as u8 {
        2 => &[Kind::Jeep, Kind::Jeep],
        3 => &[Kind::Tank, Kind::Carrier],
        4 => &[Kind::Scout, Kind::Gunship],
        5 => &[Kind::Jeep, Kind::Tank, Kind::Scout],
        _ => &[],
    }
}

/// Every machine: works the places out again for other rules or another map.
pub fn find_places(rules: Res<Rules>, map: Res<Map>, statics: Res<Statics>, mut motors: ResMut<Motors>) {
    if !rules.is_changed() && !map.is_changed() {
        return;
    }
    motors.battle = rules.battle;
    motors.places.clear();
    if rules.forging {
        return;
    }
    if let Some(war) = &map.war {
        motors.places.extend(war.pads.iter().map(|pad| {
            let kind = Kind::from(pad.kind);
            Place { kind, at: map.ground(pad.at.x, pad.at.y), yaw: pad.yaw, team: pad.team, post: pad.post, again: kind.spec().replace }
        }));
    }
    let setting = rules.custom.as_ref().map_or(1.0, |v| v.value(Opt::Vehicles));
    if setting == 0.0 {
        return;
    }
    // (Where everyone is on their own there are no sides to park for.)
    let sides = !rules.custom.as_ref().is_some_and(|v| v.tallied());
    if let Some(forged) = &rules.forge {
        motors.places.extend(forged_places(forged, &map, &statics, sides));
    }
    for team in 0..2 {
        for kind in fleet(setting) {
            if let Some(place) = beside_base(&map, &statics, &motors.places, team, *kind, sides) {
                motors.places.push(place);
            }
        }
    }
}

/// The places marked on a forged map.
fn forged_places(forged: &ForgeMap, map: &GameMap, statics: &Statics, sides: bool) -> Vec<Place> {
    let place = |object: &oz_core::forge::ForgeObject| {
        let Some(Role::Vehicle(kind)) = object.prop().map(|p| p.role) else { return None };
        let at = object.position();
        let y = ground_under(map, statics, at.x, at.z, at.y + 0.3);
        // (Setting 0 is "once a round".)
        let again = TIMERS.get(usize::from(object.timer)).copied().filter(|t| *t > 0.0).unwrap_or(f32::INFINITY);
        Some(Place { kind: kind.into(), at: at.with_y(y), yaw: object.yaw(), team: if sides { object.team.min(NEUTRAL) } else { NEUTRAL }, post: None, again })
    };
    forged.objects.iter().filter_map(place).collect()
}

/// Free ground near a team's base for one more vehicle, pointing at the middle of the map. A map
/// that has no room for it (a building, a small yard) does without.
fn beside_base(map: &GameMap, statics: &Statics, others: &[Place], team: u8, kind: Kind, sides: bool) -> Option<Place> {
    /// How far from the base it may stand (metres), and how far apart the rings tried are.
    const NEAR: f32 = 6.0;
    const FAR: f32 = 48.0;
    const RING: f32 = 3.0;
    /// Ways round, room about it, and sky over what flies.
    const WAYS: usize = 20;
    const ROOM: f32 = 1.4;
    const SKY: f32 = 30.0;
    /// Room for people to come back.
    const SPAWN_ROOM: f32 = 3.0;
    let spawns = map.team_spawns.get(usize::from(team)).filter(|s| !s.is_empty())?;
    let base = spawns.iter().sum::<Vec2>() / spawns.len() as f32;
    let half = kind.spec().half;
    let loose: Vec<Aabb> = map.clutter.iter().filter(|c| c.pos.xz().distance(base) < FAR + 8.0).map(|c| Aabb::new(c.pos + Vec3::Y * c.half().y, c.half()).turned(c.yaw)).collect();
    let rings = ((FAR - NEAR) / RING) as usize;
    (0..rings * WAYS).find_map(|i| {
        let way = Vec2::from_angle((i % WAYS) as f32 / WAYS as f32 * std::f32::consts::TAU + (i / WAYS) as f32 * 0.4);
        let p = base + way * (NEAR + (i / WAYS) as f32 * RING);
        if !map.in_bounds(p.x, p.y) || map.height(p.x, p.y) < map.water + 0.2 {
            return None;
        }
        let in_way = |q: Vec2, room: f32| q.distance(p) < half.z + room;
        if spawns.iter().any(|s| in_way(*s, SPAWN_ROOM)) || others.iter().any(|o| in_way(o.at.xz(), o.kind.spec().half.z + ROOM)) {
            return None;
        }
        // (In the open: under a roof is no place to park, still less to take off from.)
        let at = map.ground(p.x, p.y);
        if statics.raycast(at + Vec3::Y * 0.6, Vec3::Y, if kind.flies() { SKY } else { 6.0 }).is_some() {
            return None;
        }
        // Whichever way it can also drive off from.
        let middle = -p.normalize_or_zero();
        let yaw = f32::atan2(-middle.x, -middle.y);
        let test = Vehicle::new(0, kind, team, at, yaw);
        let ahead = -Vec2::new(yaw.sin(), yaw.cos());
        let open = [0.0, half.z + ROOM].into_iter().all(|on| {
            let q = p + ahead * on;
            test.fits(map, statics, &loose, q, yaw, map.height(q.x, q.y))
        });
        open.then_some(Place { kind, at, yaw, team: if sides { team } else { NEUTRAL }, post: None, again: kind.spec().replace })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use oz_core::{forge::{ForgeObject, prop}, worldgen::{Biome, Layout, Weather, WorldRecipe}};

    #[test]
    fn what_is_marked_in_forge_is_what_stands_there() {
        let recipe = WorldRecipe { layout: Layout::ProvingField, ..WorldRecipe::war(Layout::Battlefield, Biome::IronShoals, Weather::Clear) };
        let mut forged = ForgeMap::blank("YARD", recipe).sane();
        for (i, id) in ["park_jeep", "park_tank", "park_jet"].into_iter().enumerate() {
            let mut object = ForgeObject::new(prop(id).expect("it is in the catalogue"), Vec3::new(i as f32 * 14.0, 0.0, 5.0));
            (object.id, object.team, object.timer) = (i as u16 + 1, i as u8, if i == 1 { 7 } else { 0 });
            forged.objects.push(object);
        }
        let map = GameMap::generate(forged.recipe);
        let statics = Statics(std::sync::Arc::new(map.statics()));
        let places = forged_places(&forged, &map, &statics, true);
        assert_eq!(places.iter().map(|p| (p.kind, p.team)).collect::<Vec<_>>(), [(Kind::Jeep, 0), (Kind::Tank, 1), (Kind::Jet, NEUTRAL)]);
        assert_eq!((places[0].again, places[1].again), (TIMERS[0], f32::INFINITY));
        assert!(places[2].vehicle(3).open && !places[0].vehicle(1).open);
        // On their own, everything is anybody's.
        assert!(forged_places(&forged, &map, &statics, false).iter().all(|p| p.team == NEUTRAL));
    }
}
