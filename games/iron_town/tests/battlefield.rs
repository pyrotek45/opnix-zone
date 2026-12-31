//! Battlefield, headless: vehicles, mounted guns, field works, supplies and deployment, on the
//! real map with the real systems. The whole-battle soak is at the end.

use bevy::{prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};
use iron_town::{IronTownPlugin, battlefield_rules};
use oz_core::{content::ShotLook, worldgen::Layout};
use oz_sim::{
    breakables::Trace,
    combat::Burst,
    net::NetIds,
    prelude::*,
    session::player_bundle,
    war::{
        self, KITS, Kit, WORKS, WarOrder, WarState, WorkKind,
        vehicle::{EMPTY, Gun, Kind, Vehicle, VehicleBody, viewpoint},
    },
};
use std::{f32::consts::{PI, TAU}, time::Duration};

const FRAME: f32 = 1.0 / 30.0;
/// The local player, and an enemy and a friend made for the occasion.
const ME: u8 = 0;
const FOE: u8 = 50;
const FRIEND: u8 = 51;

struct Field {
    app: App,
    map: Map,
}

impl Field {
    fn new() -> Self {
        Self::with(battlefield_rules(7), true)
    }

    fn with(mut rules: Rules, empty: bool) -> Self {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, SimPlugin, IronTownPlugin));
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME)));
        if empty {
            rules.no_bots = true;
            rules.team_revives = false;
        }
        let setup = MatchSetup::offline(rules, "ME");
        app.world_mut().resource_mut::<PendingMatch>().0 = Some(if empty { setup } else { MatchSetup { local_player: None, ..setup } });
        for _ in 0..24 {
            app.update();
        }
        app.world_mut().write_message(CommandEvent { player: 0, command: PlayerCommand::Lobby(LobbyAction::Start) });
        for _ in 0..(6.5 / FRAME) as usize {
            app.update();
        }
        let map = app.world().resource::<Map>().clone();
        let mut field = Self { app, map };
        assert_eq!(field.state().phase, Phase::Live);
        if empty {
            field.add(FOE, 1 - field.team(ME));
            field.add(FRIEND, field.team(ME));
            field.step(0.2);
        }
        field
    }

    fn state(&self) -> &MatchState {
        self.app.world().resource::<MatchState>()
    }

    fn war(&self) -> &WarState {
        &self.state().war
    }

    fn change(&mut self, f: impl FnOnce(&mut WarState)) {
        f(&mut self.app.world_mut().resource_mut::<MatchState>().war);
    }

    fn step(&mut self, seconds: f32) {
        for _ in 0..(seconds / FRAME).ceil() as usize {
            self.app.update();
        }
    }

    fn add(&mut self, id: u8, team: u8) {
        let world = self.app.world_mut();
        let bundle = player_bundle(world.resource::<Content>(), world.resource::<Rules>(), world.resource::<Map>(), id, format!("P{id}"), team);
        let net = world.resource_mut::<NetIds>().next();
        world.spawn((bundle, net));
    }

    fn entity(&mut self, id: u8) -> Entity {
        let world = self.app.world_mut();
        world.query::<(Entity, &Player)>().iter(world).find(|(_, p)| p.id == id).unwrap_or_else(|| panic!("no player {id}")).0
    }

    fn get<T: Component + Clone>(&mut self, id: u8) -> T {
        let e = self.entity(id);
        self.app.world().get::<T>(e).unwrap().clone()
    }

    fn with_mut<T: Component<Mutability = bevy::ecs::component::Mutable>>(&mut self, id: u8, f: impl FnOnce(&mut T)) {
        let e = self.entity(id);
        f(&mut self.app.world_mut().get_mut::<T>(e).unwrap());
    }

    fn team(&self, id: u8) -> u8 {
        let mut q = self.app.world().try_query::<&Player>().unwrap();
        q.iter(self.app.world()).find(|p| p.id == id).unwrap().team
    }

    fn at(&mut self, id: u8) -> Vec3 {
        self.get::<Transform>(id).translation
    }

    fn alive(&mut self, id: u8) -> bool {
        self.get::<Health>(id).alive()
    }

    /// Puts somebody down whole, unprotected, with nothing pressed.
    fn put(&mut self, id: u8, at: Vec3) {
        self.with_mut::<Transform>(id, |t| t.translation = at);
        self.with_mut::<Mover>(id, |m| *m = Mover { grounded: true, last: at, last_at: at, ..default() });
        self.with_mut::<Player>(id, |p| p.protect = 0.0);
        self.with_mut::<Health>(id, |h| *h = Health::full(100.0));
        self.with_mut::<PlayerInput>(id, |i| *i = PlayerInput { weapon: i.weapon, ..default() });
    }

    fn input(&mut self, id: u8, f: impl FnOnce(&mut PlayerInput)) {
        self.with_mut::<PlayerInput>(id, f);
    }

    fn order(&mut self, id: u8, order: WarOrder) {
        self.app.world_mut().write_message(CommandEvent { player: id, command: PlayerCommand::War(order) });
        self.app.update();
    }

    /// The first vehicle of a kind on a side.
    fn vehicle(&self, kind: Kind, team: u8) -> u16 {
        self.war().vehicles.iter().find(|v| v.kind == kind && v.team == team).unwrap_or_else(|| panic!("no {kind:?} for {team}")).id
    }

    fn v(&self, id: u16) -> &Vehicle {
        self.war().vehicle(id).unwrap()
    }

    fn edit(&mut self, id: u16, f: impl FnOnce(&mut Vehicle)) {
        self.change(|w| f(w.vehicles.iter_mut().find(|v| v.id == id).unwrap()));
    }

    /// Climbs in beside it, wherever it stands.
    fn board(&mut self, id: u8, vehicle: u16) {
        let v = self.v(vehicle).clone();
        let p = v.pos + Quat::from_rotation_y(v.yaw) * Vec3::new(v.spec().half.x + 0.8, 0.1, 0.0);
        self.put(id, p);
        self.order(id, WarOrder::Enter(vehicle));
        self.step(0.1);
        assert!(self.war().seat(id).is_some_and(|(v, _)| v.id == vehicle), "{id} could not board {:?}", v.kind);
    }

    /// Moves to a seat with such a gun.
    fn man(&mut self, id: u8, seat: usize) {
        for _ in 0..8 {
            if self.war().seat(id).unwrap().1 == seat {
                return;
            }
            self.order(id, WarOrder::Shift);
        }
        panic!("never got to seat {seat}");
    }

    /// Level open ground: nothing within `clear`, and a clear view and level going for `far`
    /// along -z from it.
    fn range(&self, clear: f32, far: f32) -> Vec3 {
        let statics = self.map.statics();
        let mut best = None;
        for i in 0..90 * 90 {
            let p = Vec2::new(-225.0 + (i % 90) as f32 * 5.0, -200.0 + (i / 90) as f32 * 4.6);
            let g = self.map.ground(p.x, p.y);
            let level = (0..=(far / 4.0) as i32).map(|k| self.map.ground(p.x, p.y - k as f32 * 4.0)).all(|q| self.map.in_bounds(q.x, q.z) && q.y > self.map.water + 0.3 && (q.y - g.y).abs() < 0.5 && !statics.blocked(q.x, q.z, q.y + 0.4, 2.0, clear));
            let round = (0..8).map(|k| Vec2::from_angle(k as f32 * PI / 4.0) * clear * 1.6).all(|d| (self.map.height(p.x + d.x, p.y + d.y) - g.y).abs() < 0.8 && !statics.blocked(p.x + d.x, p.y + d.y, g.y + 0.4, 2.0, clear * 0.8));
            let away = self.map.war.as_ref().unwrap().pads.iter().all(|pad| pad.at.distance(p) > 20.0) && oz_sim::player::base_centre(&self.map, 0).unwrap().distance(p) > 60.0 && oz_sim::player::base_centre(&self.map, 1).unwrap().distance(p) > 60.0;
            if level && round && away {
                best = Some(g);
                break;
            }
        }
        best.unwrap_or_else(|| panic!("no open ground {far} m long"))
    }

    fn park(&mut self, id: u16, at: Vec3, yaw: f32) {
        self.edit(id, |v| {
            v.pos = at;
            v.yaw = yaw;
            v.turret = yaw;
            v.pitch = 0.0;
            v.speed = 0.0;
            v.hp = v.spec().hp;
            v.loaded = 1.0;
            v.idle = 0.0;
            v.cooldown = [0.0; 8];
        });
        self.step(0.1);
    }

    /// Points somebody's eyes (or chase camera) at a spot.
    fn look(&mut self, id: u8, target: Vec3) {
        for _ in 0..3 {
            let (v, seat) = self.war().seat(id).map(|(v, s)| (v.id, s)).unwrap();
            let input = self.get::<PlayerInput>(id);
            let (map, statics) = (self.map.clone(), self.app.world().resource::<Statics>().clone());
            let world = self.app.world_mut();
            let from = world.query::<(&VehicleBody, &Transform)>().iter(world).find(|(b, _)| b.id == v).map(|(b, t)| viewpoint(&map, &statics, b, t, seat, input.yaw, input.pitch)).unwrap();
            let to = (target - from).normalize();
            self.input(id, |i| {
                i.yaw = (-to.x).atan2(-to.z);
                i.pitch = to.y.asin();
            });
        }
    }

    /// Runs `f`'s seconds, returning every burst.
    fn bursts(&mut self, seconds: f32) -> Vec<Burst> {
        let mut out = Vec::new();
        let mut cursor = self.app.world().resource::<Messages<Burst>>().get_cursor_current();
        for _ in 0..(seconds / FRAME) as usize {
            self.app.update();
            out.extend(cursor.read(self.app.world().resource::<Messages<Burst>>()).copied());
        }
        out
    }
}

/// Standing free: on the ground, in nothing.
fn stands(field: &mut Field, id: u8) -> Result<(), String> {
    let at = field.at(id);
    let statics = field.app.world().resource::<Statics>();
    let ground = oz_sim::player::ground_under(&field.map, statics, at.x, at.z, at.y + 0.3);
    if statics.blocked(at.x, at.z, at.y + 0.1, 1.5, 0.28) {
        return Err(format!("inside something at {at}"));
    }
    if at.y < field.map.height(at.x, at.z) - 0.2 {
        return Err(format!("under the ground at {at}"));
    }
    if at.y > ground + 2.6 {
        return Err(format!("in the air at {at} (ground {ground})"));
    }
    if let Some(v) = field.war().vehicles.iter().find(|v| v.hp > 0.0 && v.solid().touches(at.x, at.z, 0.2) && at.y < v.solid().top() - 0.15 && at.y + 1.5 > v.solid().bottom()) {
        return Err(format!("inside a {:?} at {at}", v.kind));
    }
    Ok(())
}

#[test]
fn seats_work() {
    let mut f = Field::new();
    let mine = f.team(ME);
    for kind in [Kind::Jeep, Kind::Tank, Kind::Carrier, Kind::Scout, Kind::Gunship, Kind::Transport, Kind::Jet] {
        let id = f.vehicle(kind, mine);
        // Too far off.
        let away = f.v(id).pos + Vec3::new(9.0, 0.0, 9.0);
        f.put(ME, away);
        f.order(ME, WarOrder::Enter(id));
        assert!(f.war().seat(ME).is_none(), "climbed into a {kind:?} from 12 m off");
        // In at the wheel, through every seat and back round.
        f.board(ME, id);
        assert_eq!(f.war().seat(ME).unwrap().1, 0);
        let n = kind.spec().seats.len();
        for k in 1..=n {
            f.order(ME, WarOrder::Shift);
            f.step(0.1);
            assert_eq!(f.war().seat(ME).unwrap().1, k % n);
            let (at, pos) = (f.at(ME), f.v(id).pos);
            assert!(at.distance(pos) < 3.5, "sitting {} m off", at.distance(pos));
        }
        // A friend takes the free seat nearest them; a shift skips it; an enemy is kept out.
        if n > 1 {
            f.board(FRIEND, id);
            let theirs = f.war().seat(FRIEND).unwrap().1;
            assert_ne!(theirs, 0);
            f.order(ME, WarOrder::Shift);
            assert_eq!(f.war().seat(ME).unwrap().1, (1..=n).map(|k| k % n).find(|k| *k != theirs).unwrap());
        }
        let beside = f.v(id).pos + Quat::from_rotation_y(f.v(id).yaw) * Vec3::X * (kind.spec().half.x + 0.8);
        f.put(FOE, beside);
        f.order(FOE, WarOrder::Enter(id));
        assert!(f.war().seat(FOE).is_none(), "an enemy climbed in with us");
        for id in [ME, FRIEND] {
            f.order(id, WarOrder::Leave);
            f.step(0.3);
            assert!(f.war().seat(id).is_none());
            stands(&mut f, id).unwrap_or_else(|e| panic!("getting out of a {kind:?}: {e}"));
        }
        // Empty, it is there for the taking, and changes hands.
        f.put(FOE, beside);
        f.order(FOE, WarOrder::Enter(id));
        assert_eq!(f.war().seat(FOE).map(|(v, s)| (v.team, s)), Some((1 - mine, 0)));
        // The dead do not drive on.
        f.with_mut::<Health>(FOE, |h| h.hp = 0.0);
        f.step(0.2);
        assert!(!f.v(id).crewed());
        f.step(9.0);
        assert!(f.alive(FOE), "never respawned");
    }
}

/// Everyone gets out onto free ground, wherever and however the vehicle was left.
#[test]
fn getting_out_is_never_into_a_wall() {
    let mut f = Field::new();
    let mine = f.team(ME);
    let mut rng = Rng::new(9);
    let ids = [Kind::Jeep, Kind::Tank, Kind::Carrier].map(|k| f.vehicle(k, mine));
    let (mut tried, mut bad) = (0, Vec::new());
    let statics = f.map.statics();
    let points: Vec<Vec3> = f.state().obj.points.iter().map(|p| p.at).collect();
    while tried < 240 {
        let id = ids[tried % 3];
        let near = points[rng.below(points.len())].xz() + Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(4.0, 45.0);
        let yaw = rng.range(0.0, TAU);
        let half = f.v(id).spec().half;
        let at = Vec3::new(near.x, oz_sim::player::ground_under(&f.map, &statics, near.x, near.y, f.map.height(near.x, near.y) + 0.5), near.y);
        // Somewhere it could really have been driven to, walls close by and all.
        let fits = [-1.0, -0.5, 0.0, 0.5, 1.0].iter().all(|k| {
            let q = near + (Quat::from_rotation_y(yaw) * Vec3::Z * (half.z - half.x) * *k).xz();
            f.map.in_bounds(q.x, q.y) && !statics.blocked(q.x, q.y, at.y + 0.5, 1.3, half.x) && (f.map.height(q.x, q.y) - at.y).abs() < 1.0 && at.y > f.map.water - 0.2
        });
        if !fits {
            continue;
        }
        f.park(id, at, yaw);
        f.board(ME, id);
        for _ in 0..tried % f.v(id).spec().seats.len() {
            f.order(ME, WarOrder::Shift);
        }
        f.order(ME, WarOrder::Leave);
        f.step(0.4);
        if let Err(e) = stands(&mut f, ME) {
            bad.push(format!("{:?} at {at} yaw {yaw:.2}: {e}", f.v(id).kind));
        }
        // Nor on the far side of one.
        let (from, to) = (f.v(id).pos + Vec3::Y * half.y.max(1.1), f.at(ME) + Vec3::Y * 1.2);
        if statics.raycast(from, (to - from).normalize(), from.distance(to)).is_some() {
            bad.push(format!("{:?} at {at} yaw {yaw:.2}: through a wall to {to}", f.v(id).kind));
        }
        tried += 1;
    }
    assert!(bad.is_empty(), "{} of {tried} exits are bad:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn driving_feels_right() {
    let mut f = Field::new();
    let mine = f.team(ME);
    let start = f.range(3.0, 90.0);
    for kind in [Kind::Jeep, Kind::Tank, Kind::Carrier] {
        let id = f.vehicle(kind, mine);
        let spec = kind.spec();
        f.park(id, start, 0.0);
        f.board(ME, id);
        // Flat out.
        f.input(ME, |i| i.movement = Vec2::Y);
        f.step(3.5);
        let v = f.v(id).clone();
        assert!(v.speed > spec.speed * 0.75, "{kind:?} only reached {:.1} of {}", v.speed, spec.speed);
        assert!((v.pos.x - start.x).abs() < 1.0 && v.pos.z < start.z - 15.0, "{kind:?} went to {} from {start}", v.pos);
        // The crew came along.
        let at = f.at(ME);
        assert!(at.distance(v.pos) < 3.5);
        // The brake stops it, and it stays stopped.
        f.input(ME, |i| {
            i.movement = Vec2::ZERO;
            i.buttons = buttons::JUMP;
        });
        f.step(1.8);
        let stopped = f.v(id).pos;
        assert!(f.v(id).speed.abs() < 0.3, "{kind:?} still doing {:.1}", f.v(id).speed);
        f.step(1.0);
        assert!(f.v(id).pos.distance(stopped) < 0.1, "{kind:?} creeps when parked");
        // Backwards.
        f.input(ME, |i| {
            i.buttons = 0;
            i.movement = Vec2::NEG_Y;
        });
        f.step(1.5);
        assert!(f.v(id).pos.z > stopped.z + 2.0, "{kind:?} will not back up");
        // Right is right.
        f.park(id, start, 0.0);
        f.input(ME, |i| i.movement = Vec2::new(1.0, 1.0));
        f.step(1.5);
        let v = f.v(id).clone();
        assert!(v.pos.x > start.x + 0.5 && v.forward().x > 0.3, "{kind:?} steered right and faces {}", v.forward());
        // Only tracks turn on the spot.
        f.park(id, start, 0.0);
        f.input(ME, |i| i.movement = Vec2::X);
        f.step(1.0);
        let turned = f.v(id).forward().x > 0.4;
        assert_eq!(turned, spec.tracks, "{kind:?} on the spot faces {}", f.v(id).forward());
        // Nobody at the wheel: it rolls to a stop.
        f.input(ME, |i| i.movement = Vec2::Y);
        f.step(1.5);
        f.order(ME, WarOrder::Leave);
        f.step(3.0);
        assert_eq!(f.v(id).speed, 0.0, "{kind:?} drives on by itself");
        f.park(id, start + Vec3::X * 200.0, 0.0);
        let (home, yaw, _) = f.v(id).home.unwrap();
        f.park(id, home, yaw);
    }
}

/// Hands off the brakes: random driving all over the map never leaves it, sinks into it, flies
/// over it, drowns, or ends inside a wall.
#[test]
fn wild_driving_never_breaks_out() {
    drive_wildly(21);
}

#[test]
fn wild_driving_again() {
    drive_wildly(22);
}

/// (This one used to slide down a steep bank and on into the river.)
#[test]
fn wild_driving_along_the_river() {
    drive_wildly(521);
}

fn drive_wildly(seed: u64) {
    let mut f = Field::new();
    let mut rng = Rng::new(std::env::var("WILD").ok().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0) * 100 + seed);
    // (Those at an objective are nobody's yet.)
    let vehicles: Vec<u16> = f.war().vehicles.iter().filter(|v| !v.kind.flies() && v.post.is_none()).map(|v| v.id).collect();
    for (k, id) in vehicles.iter().enumerate() {
        let who = 60 + k as u8;
        f.add(who, f.v(*id).team);
        f.step(0.1);
        f.board(who, *id);
    }
    let mut stuck: Vec<(f32, Vec3)> = vehicles.iter().map(|id| (0.0, f.v(*id).pos)).collect();
    let mut travelled = 0.0;
    let statics = f.map.statics();
    let mut wedged = Vec::new();
    for round in 0..150 {
        for (k, _) in vehicles.iter().enumerate() {
            let movement = Vec2::new(rng.range(-1.0, 1.0), if rng.chance(0.75) { 1.0 } else { -1.0 });
            f.input(60 + k as u8, |i| i.movement = movement);
        }
        let before: Vec<Vec3> = vehicles.iter().map(|id| f.v(*id).pos).collect();
        for _ in 0..30 {
            f.app.update();
            for id in &vehicles {
                let v = f.v(*id);
                assert!(v.pos.is_finite() && v.yaw.is_finite() && v.speed.is_finite(), "{:?} went to {}", v.kind, v.pos);
                assert!(f.map.in_bounds(v.pos.x, v.pos.z), "{:?} left the map at {}", v.kind, v.pos);
                let land = f.map.height(v.pos.x, v.pos.z);
                assert!(v.pos.y > land - 1.3, "{:?} is under the ground at {} (land {land:.1})", v.kind, v.pos);
                assert!(v.speed.abs() < v.spec().speed * 1.35, "{:?} does {:.1}", v.kind, v.speed);
                assert!(land.max(statics.support(v.pos.x, v.pos.z, v.pos.y + 1.0)) > f.map.water - 1.6, "{:?} is in the river at {}", v.kind, v.pos);
                if statics.blocked(v.pos.x, v.pos.z, v.pos.y + 0.9, 0.8, v.spec().half.x * 0.5) {
                    let near: Vec<_> = statics.boxes().iter().filter(|b| b.touches(v.pos.x, v.pos.z, v.spec().half.x * 0.5) && b.top() > v.pos.y + 0.9 && b.bottom() < v.pos.y + 1.7).map(|b| (b.center, b.half, b.yaw)).collect();
                    wedged.push(format!("{:?} in a wall at {} yaw {:.2} speed {:.1} among {near:?}\n", v.kind, v.pos, v.yaw, v.speed));
                }
            }
        }
        for (k, id) in vehicles.iter().enumerate() {
            travelled += f.v(*id).pos.distance(before[k]);
            // Stuck fast: a minute of every which way without getting two metres off.
            // (One that was wrecked and replaced stands there with nobody in it.)
            let empty = f.v(*id).seats.iter().all(|s| *s == u8::MAX);
            if empty || f.v(*id).pos.distance(stuck[k].1) > 2.0 {
                stuck[k] = (0.0, f.v(*id).pos);
            } else {
                stuck[k].0 += 1.0;
                let v = f.v(*id);
                let near: Vec<_> = statics.boxes().iter().filter(|b| b.touches(v.pos.x, v.pos.z, 3.5) && b.top() > v.pos.y + 0.25 && b.bottom() < v.pos.y + 2.0).map(|b| (b.center, b.half, b.yaw)).collect();
                let loose: Vec<_> = { let mut q = f.app.world().try_query_filtered::<(&Transform, &Solid), With<oz_sim::breakables::ClutterPiece>>().unwrap(); q.iter(f.app.world()).filter(|(t, _)| t.translation.distance(v.pos) < 5.5).map(|(t, s)| (t.translation, s.half, s.yaw)).collect() };
                let others: Vec<_> = f.war().vehicles.iter().filter(|o| o.id != v.id && o.pos.distance(v.pos) < 7.5).map(|o| (o.kind, o.pos, o.yaw)).collect();
                assert!(stuck[k].0 < 40.0, "hp {} seats {:?} ramming {} jam {} speed {} {others:?} loose {loose:?} {:?} is stuck fast at {} yaw {:.2} (round {round}) among {near:?}, land ahead {} behind {}, water {}", v.hp, v.seats, v.ramming, v.jam, v.speed, v.kind, v.pos, v.yaw, f.map.height(v.pos.x + v.forward().x * 2.0, v.pos.z + v.forward().z * 2.0), f.map.height(v.pos.x - v.forward().x * 2.0, v.pos.z - v.forward().z * 2.0), f.map.water);
            }
        }
    }
    wedged.dedup();
    assert!(wedged.is_empty(), "{} frames in walls: {:?}", wedged.len(), wedged.iter().step_by((wedged.len() / 6).max(1)).collect::<Vec<_>>());
    eprintln!("{travelled:.0} m driven");
    assert!(travelled > 3000.0, "only {travelled:.0} m driven");
}

/// Shells and bullets land where the crosshair was.
#[test]
fn guns_hit_what_they_point_at() {
    let mut f = Field::new();
    let mine = f.team(ME);
    let start = f.range(3.0, 90.0);
    let tank = f.vehicle(Kind::Tank, mine);
    f.park(tank, start, 0.0);
    f.board(ME, tank);
    for far in [22.0, 45.0, 85.0] {
        f.edit(tank, |v| v.cooldown = [0.0; 8]);
        let target = f.map.ground(start.x + far * 0.08, start.z - far);
        f.look(ME, target);
        f.step(1.5);
        f.input(ME, |i| i.buttons = buttons::FIRE);
        f.app.update();
        f.input(ME, |i| i.buttons = 0);
        let hit = f.bursts(3.0);
        assert_eq!(hit.len(), 1, "one shell at {far} m");
        let off = hit[0].at.distance(target);
        eprintln!("shell at {far} m: {off:.1} m off");
        assert!(off < 2.6, "a shell for {target} ({far} m) landed {off:.1} m off at {}", hit[0].at);
    }
    // It kills, at the end of the range, and the reload holds.
    let there = f.map.ground(start.x, start.z - 60.0);
    f.put(FOE, there);
    f.look(ME, there + Vec3::Y * 0.4);
    f.step(1.0);
    f.input(ME, |i| i.buttons = buttons::FIRE);
    let kills = f.get::<Player>(ME).kills;
    let shots = f.v(tank).shots;
    let hit = f.bursts(3.0);
    assert!(!f.alive(FOE), "survived a shell at their feet: {hit:?} against {there}, {}", f.at(FOE));
    assert_eq!(f.get::<Player>(ME).kills, kills + 1);
    assert_eq!(f.v(tank).shots - shots, 1, "the reload does not hold");
    f.input(ME, |i| i.buttons = 0);

    // Machine guns and the autocannon.
    for (kind, seat) in [(Kind::Jeep, 1), (Kind::Tank, 1), (Kind::Carrier, 1)] {
        let id = f.vehicle(kind, mine);
        for other in [Kind::Jeep, Kind::Tank, Kind::Carrier] {
            let other = f.vehicle(other, mine);
            f.edit(other, |v| (v.pos, v.yaw) = v.home.map(|h| (h.0, h.1)).unwrap());
        }
        f.order(ME, WarOrder::Leave);
        f.step(0.3);
        f.park(id, start, 0.0);
        f.board(ME, id);
        f.man(ME, seat);
        while !f.alive(FOE) {
            f.step(0.5);
        }
        let there = f.map.ground(start.x + 3.0, start.z - 40.0);
        f.put(FOE, there);
        f.look(ME, there + Vec3::Y * 1.1);
        f.step(0.8);
        // Not one of our own.
        f.put(FRIEND, there + Vec3::Z * 3.0);
        f.input(ME, |i| i.buttons = buttons::FIRE);
        let mut took = 0.0;
        while f.alive(FOE) && took < 4.0 {
            f.app.update();
            took += FRAME;
        }
        f.input(ME, |i| i.buttons = 0);
        eprintln!("{kind:?} seat {seat}: {took:.1} s at 40 m");
        assert!(took < 2.5, "{kind:?}'s gun needed {took:.1} s at 40 m");
        assert!(f.alive(FRIEND), "{kind:?}'s gun killed a friend");
        assert_eq!(f.get::<Health>(FRIEND).hp, 100.0, "{kind:?}'s gun hurt a friend");
        f.put(FRIEND, start + Vec3::new(30.0, 0.0, 30.0));
    }
    // The guns that stand still.
    for kind in [Kind::Nest, Kind::FieldGun] {
        f.order(ME, WarOrder::Leave);
        f.step(0.3);
        let id = {
            let mut state = f.app.world_mut().resource_mut::<MatchState>();
            let id = state.war.next_id();
            state.war.vehicles.push(oz_sim::war::vehicle::Vehicle::new(id, kind, mine, start, 0.0));
            id
        };
        f.step(0.2);
        for other in [Kind::Jeep, Kind::Tank, Kind::Carrier] {
            let other = f.vehicle(other, mine);
            f.edit(other, |v| (v.pos, v.yaw) = v.home.map(|h| (h.0, h.1)).unwrap());
        }
        f.board(ME, id);
        assert_eq!(f.war().seat(ME).map(|(v, s)| (v.id, s)), Some((id, 0)));
        // (No further to the side than the range is clear.)
        for a in [0.0, 0.07, -0.07] {
            let there = f.map.ground(start.x + 40.0 * f32::sin(a), start.z - 40.0 * f32::cos(a));
            while !f.alive(FOE) {
                f.step(0.5);
            }
            f.put(FOE, there);
            f.look(ME, there + Vec3::Y * if kind == Kind::Nest { 1.1 } else { 0.3 });
            f.step(1.2);
            f.input(ME, |i| i.buttons = buttons::FIRE);
            let shots = f.v(id).shots;
            let mut took = 0.0;
            while f.alive(FOE) && took < 6.0 {
                f.app.update();
                took += FRAME;
            }
            f.input(ME, |i| i.buttons = 0);
            let seat = f.at(ME);
            if f.alive(FOE) {
                f.input(ME, |i| i.buttons = buttons::FIRE);
                let landed: Vec<Vec3> = f.bursts(3.0).iter().map(|b| b.at).collect();
                f.input(ME, |i| i.buttons = 0);
                eprintln!("foe {} turret {} pitch {} landed {landed:?}", f.at(FOE), f.v(id).turret, f.v(id).pitch);
            }
            assert!(!f.alive(FOE), "a {kind:?} did not kill at {a}: {} shots, from {seat}", f.v(id).shots - shots);
            assert!((seat - start).dot(there - start) < 0.5, "a {kind:?}'s gunner stands in front of it");
            f.step(3.0);
        }
    }
    // Drivers fire nothing: neither the vehicle's gun nor their own.
    let jeep = f.vehicle(Kind::Jeep, mine);
    f.order(ME, WarOrder::Leave);
    f.step(0.3);
    f.board(ME, jeep);
    let (before, shots) = (f.get::<Arsenal>(ME).shots, f.v(jeep).shots);
    f.input(ME, |i| i.buttons = buttons::FIRE);
    f.step(1.0);
    assert_eq!((f.get::<Arsenal>(ME).shots, f.v(jeep).shots), (before, shots));
}

#[test]
fn armour_wreck_and_replacement() {
    let mut f = Field::new();
    let mine = f.team(ME);
    let start = f.range(3.0, 60.0);
    let rocket = f.app.world().resource::<Content>().weapons.iter().find(|w| w.class == GunClass::Launcher && w.frame.is_some()).unwrap().damage;
    for (kind, bullets, rockets) in [(Kind::Jeep, true, 2..=4), (Kind::Carrier, true, 3..=5), (Kind::Tank, false, 4..=7)] {
        let id = f.vehicle(kind, 1 - mine);
        f.park(id, start, 0.0);
        f.board(FOE, id);
        let trace = |f: &mut Field, by: u8| {
            let b = f.v(id).solid();
            let from = b.center + Vec3::X * 20.0;
            f.app.world_mut().write_message(Trace { origin: from, dir: Vec3::NEG_X, reach: 20.0 - b.half.x, damage: 30.0, by });
            f.app.update();
        };
        let full = f.v(id).hp;
        trace(&mut f, ME);
        assert_eq!(f.v(id).hp < full, bullets, "bullets against a {kind:?}: {} -> {}", full, f.v(id).hp);
        // A barrel going up beside it (nobody's doing) gets at riders, not at a crew behind armour.
        let hurt = |mut state: ResMut<MatchState>, mut fx: MessageWriter<FxEvent>, mut players: Query<(&mut Player, &mut Health)>| {
            let (mut player, mut health) = players.iter_mut().find(|(p, _)| p.id == FOE).unwrap();
            oz_sim::player::damage_player(&mut health, &mut player, 20.0, None, &mut state, &mut fx);
        };
        bevy::ecs::system::RunSystemOnce::run_system_once(f.app.world_mut(), hurt).unwrap();
        assert_eq!(f.get::<Health>(FOE).hp < 100.0, kind == Kind::Jeep, "a blast outside a {kind:?}");
        // Its own side does it no harm.
        f.edit(id, |v| v.hp = v.spec().hp);
        trace(&mut f, FOE);
        let side = f.v(id).solid();
        f.app.world_mut().write_message(Burst { at: side.center, radius: 5.0, damage: rocket, by: FOE, team: 1 - mine, look: ShotLook::Rocket });
        f.step(0.1);
        assert_eq!(f.v(id).hp, full, "{kind:?} hurt by its own side");
        // Rockets do.
        let (funds, kills) = (f.war().funds(ME), f.get::<Player>(ME).kills);
        let mut n = 0;
        while f.v(id).hp > 0.0 {
            f.app.world_mut().write_message(Burst { at: side.center + Vec3::X * side.half.x, radius: 5.0, damage: rocket, by: ME, team: mine, look: ShotLook::Rocket });
            f.step(0.1);
            n += 1;
            assert!(f.v(id).hp <= 0.0 || f.alive(FOE), "the crew died before their {kind:?}");
            assert!(n < 12, "a {kind:?} took {n} rockets");
        }
        eprintln!("{kind:?}: {n} rockets");
        assert!(rockets.contains(&n), "a {kind:?} takes {n} rockets");
        f.step(0.1);
        assert!(!f.alive(FOE), "the crew walked away from a {kind:?} going up");
        assert!(!f.v(id).crewed());
        assert_eq!(f.get::<Player>(ME).kills, kills + 1, "no kill for the crew of a {kind:?}");
        assert!(f.war().funds(ME) >= funds + kind.spec().bounty, "no bounty for a {kind:?}");
        // Nobody drives a wreck.
        let beside = f.v(id).pos + Vec3::X * (kind.spec().half.x + 0.8);
        f.put(ME, beside);
        f.order(ME, WarOrder::Enter(id));
        assert!(f.war().seat(ME).is_none());
        // It clears, and a new one stands on the pad.
        f.step(16.0);
        assert!(f.v(id).hp < 0.0, "the wreck of a {kind:?} is still there");
        f.step(kind.spec().replace + 2.0);
        let (v, (home, ..)) = (f.v(id).clone(), f.v(id).home.unwrap());
        assert!(v.hp == v.spec().hp && v.pos.distance(home) < 0.5 && v.team == 1 - mine, "no new {kind:?}: {} at {}", v.hp, v.pos);
        while !f.alive(FOE) {
            f.step(0.5);
        }
    }
    // Left lying about, a vehicle goes home; one at home stays put.
    let jeep = f.vehicle(Kind::Jeep, mine);
    f.park(jeep, start, 0.0);
    f.put(ME, start + Vec3::X * 30.0);
    f.step(80.0);
    assert!(f.v(jeep).pos.distance(start) < 0.5, "taken back too soon");
    f.step(14.0);
    assert!(f.v(jeep).pos.distance(f.v(jeep).home.unwrap().0) < 0.5, "never went home");
    // Holed, it burns down with nobody seeing to it; near a crate it mends.
    f.park(jeep, start, 0.0);
    f.edit(jeep, |v| v.hp = v.spec().hp * 0.5);
    f.step(5.0);
    assert!(f.v(jeep).hp <= f.v(jeep).spec().hp * 0.5);
    f.change(|w| w.earn(ME, 900));
    f.put(ME, start + Vec3::new(6.0, 0.0, 0.0));
    build(&mut f, ME, WorkKind::Crate, start + Vec3::new(6.0, 0.0, -2.8), 0.0).unwrap();
    f.step(WorkKind::Crate.def().build + 6.0);
    assert!(f.v(jeep).hp > f.v(jeep).spec().hp * 0.6, "a crate does not mend a jeep");
}

#[test]
fn vehicles_run_people_and_works_over() {
    let mut f = Field::new();
    let mine = f.team(ME);
    let start = f.range(3.0, 60.0);
    let charge = |f: &mut Field, id: u16, seconds: f32| {
        f.park(id, start, 0.0);
        f.board(ME, id);
        f.input(ME, |i| i.movement = Vec2::Y);
        f.step(seconds);
    };
    for kind in [Kind::Jeep, Kind::Tank] {
        let id = f.vehicle(kind, mine);
        let ahead = f.map.ground(start.x, start.z - 22.0);
        f.put(FOE, ahead);
        f.put(FRIEND, ahead + Vec3::Z * 6.0);
        let kills = f.get::<Player>(ME).kills;
        charge(&mut f, id, 4.5);
        assert!(!f.alive(FOE), "a {kind:?} drove through an enemy");
        assert_eq!(f.get::<Player>(ME).kills, kills + 1);
        assert_eq!(f.get::<Health>(FRIEND).hp, 100.0, "a {kind:?} hurt a friend");
        f.order(ME, WarOrder::Leave);
        f.step(8.0);
        let (home, yaw, _) = f.v(id).home.unwrap();
        f.park(id, home, yaw);
    }
    f.put(FRIEND, start + Vec3::new(30.0, 0.0, 20.0));
    // A tank goes through sandbags and wire, a jeep does not go through sandbags, and tank
    // traps stop a tank.
    for (kind, work, through) in [(Kind::Tank, WorkKind::Sandbags, true), (Kind::Tank, WorkKind::Wall, true), (Kind::Jeep, WorkKind::Sandbags, false), (Kind::Tank, WorkKind::TankTrap, false), (Kind::Tank, WorkKind::Bunker, false)] {
        f.change(|w| w.earn(FOE, 900));
        let spot = f.map.ground(start.x, start.z - 18.0);
        f.put(ME, spot + Vec3::X * 30.0);
        f.put(FOE, spot + Vec3::Z * (work.def().foot.y + 1.6));
        build(&mut f, FOE, work, spot, 0.0).unwrap();
        f.step(work.def().build + 0.5);
        f.put(FOE, spot + Vec3::X * 25.0);
        let id = f.vehicle(kind, mine);
        // (A wall takes a tank a moment; past a trap it would find its way round in the end.)
        charge(&mut f, id, if through { 7.5 } else { 6.0 });
        let past = f.v(id).pos.z < spot.z - 1.0;
        assert_eq!(past, through, "{kind:?} against {work:?}: stopped at {} (work at {spot}) speed {} ramming {} works {:?}", f.v(id).pos, f.v(id).speed, f.v(id).ramming, f.war().works);
        assert_eq!(f.war().works.is_empty(), through, "{work:?} after a {kind:?}");
        f.order(ME, WarOrder::Leave);
        f.step(3.0);
        let (home, yaw, _) = f.v(id).home.unwrap();
        f.park(id, home, yaw);
        let ids: Vec<u16> = f.war().works.iter().map(|w| w.id).collect();
        for w in ids {
            let at = f.war().works.iter().find(|x| x.id == w).unwrap().at;
            f.put(FOE, at + Vec3::Z * (work.def().foot.y + 1.2));
            f.order(FOE, WarOrder::Salvage(w));
        }
        f.step(0.2);
        assert!(f.war().works.is_empty());
    }
}

/// Orders a work; the reason if it did not go up.
fn build(f: &mut Field, who: u8, kind: WorkKind, at: Vec3, yaw: f32) -> Result<u16, String> {
    let before = f.war().works.len();
    let statics = f.app.world().resource::<Statics>().clone();
    let team = f.team(who);
    let near = f.at(who).y;
    let why = war::site(kind, &f.map, &statics, f.war(), team, at.xz(), near, yaw).err();
    f.order(who, WarOrder::Build { kind, at, turn: (yaw / TAU * 256.0).rem_euclid(256.0) as u8 });
    if f.war().works.len() == before { Err(format!("{kind:?} at {at}: {why:?}")) } else { Ok(f.war().works.last().unwrap().id) }
}

#[test]
fn every_work_goes_up_stands_and_comes_down() {
    let mut f = Field::new();
    let mine = f.team(ME);
    let start = f.range(4.0, 60.0);
    let boxes = f.app.world().resource::<Statics>().boxes().len();
    for def in &WORKS {
        f.change(|w| w.earn(ME, 900));
        let me = f.map.ground(start.x, start.z);
        f.put(ME, me);
        let spot = f.map.ground(start.x, start.z - def.foot.y - war::PLACE_AHEAD);
        let funds = f.war().funds(ME);
        let id = build(&mut f, ME, def.kind, spot, 0.0).unwrap();
        assert_eq!(f.war().funds(ME), funds - def.cost, "{}", def.name);
        // Twice in one place: no.
        assert!(build(&mut f, ME, def.kind, spot, 0.0).is_err(), "two {} in one place", def.name);
        assert_eq!(f.war().funds(ME), funds - def.cost, "charged for a refused {}", def.name);
        f.step(def.build + 0.3);
        let work = *f.war().works.iter().find(|w| w.id == id).unwrap();
        assert!(work.ready(), "{} still not up", def.name);
        assert_eq!(f.app.world().resource::<Statics>().boxes().len(), boxes + def.parts.len(), "{} is not solid", def.name);
        stands(&mut f, ME).unwrap_or_else(|e| panic!("building {}: {e}", def.name));
        // Some have a gun to man, facing out.
        if matches!(def.kind, WorkKind::Nest | WorkKind::FieldGun) {
            let gun = f.war().vehicles.iter().find(|v| v.work == id).unwrap_or_else(|| panic!("no gun on a {}", def.name)).id;
            let behind = f.v(gun).pos + Vec3::Z * (f.v(gun).spec().half.z + 1.4);
            f.put(ME, behind);
            f.order(ME, WarOrder::Enter(gun));
            f.step(0.2);
            assert!(f.war().seat(ME).is_some(), "nobody can man a {}", def.name);
            while !f.alive(FOE) {
                f.step(0.5);
            }
            let foe = f.map.ground(start.x + 1.0, start.z - 45.0);
            f.put(FOE, foe);
            let aim = foe + Vec3::Y * if def.kind == WorkKind::Nest { 1.1 } else { 0.4 };
            f.look(ME, aim);
            f.step(1.0);
            f.input(ME, |i| i.buttons = buttons::FIRE);
            f.step(3.0);
            assert!(!f.alive(FOE), "a {} cannot hit anybody at 45 m", def.name);
            f.input(ME, |i| i.buttons = 0);
            f.order(ME, WarOrder::Leave);
            f.step(0.3);
            stands(&mut f, ME).unwrap_or_else(|e| panic!("leaving a {}: {e}", def.name));
        }
        // Friends' blasts leave it be; enemy ones bring it down.
        f.put(ME, start + Vec3::Z * 25.0);
        f.app.world_mut().write_message(Burst { at: work.at + Vec3::Y * 0.5, radius: 5.0, damage: 5000.0, by: ME, team: mine, look: ShotLook::Rocket });
        f.step(0.2);
        assert!(f.war().works.iter().any(|w| w.id == id && w.hp == 255), "{} wrecked by its own side", def.name);
        let mut hits = 0;
        while f.war().works.iter().any(|w| w.id == id) {
            f.app.world_mut().write_message(Burst { at: work.at + Vec3::Y * 0.5, radius: 5.0, damage: 120.0, by: FOE, team: 1 - mine, look: ShotLook::Rocket });
            f.step(0.1);
            hits += 1;
            assert!(hits < 40, "{} cannot be brought down", def.name);
        }
        eprintln!("{}: {hits} rockets", def.name);
        f.step(1.0);
        assert_eq!(f.app.world().resource::<Statics>().boxes().len(), boxes, "{} left something solid behind", def.name);
        assert!(!f.war().vehicles.iter().any(|v| v.work == id), "{} left its gun behind", def.name);
    }
}

#[test]
fn works_are_refused_where_they_should_be() {
    let mut f = Field::new();
    let mine = f.team(ME);
    let start = f.range(4.0, 60.0);
    f.put(ME, start);
    f.change(|w| w.earn(ME, 900));
    // On somebody, out of reach, from inside a vehicle, too poor.
    f.put(FRIEND, start - Vec3::Z * 2.0);
    assert!(build(&mut f, ME, WorkKind::Sandbags, start - Vec3::Z * 2.0, 0.0).is_err(), "built on a friend");
    f.put(FRIEND, start + Vec3::Z * 20.0);
    assert!(build(&mut f, ME, WorkKind::Sandbags, start - Vec3::Z * 15.0, 0.0).is_err(), "built 15 m away");
    let jeep = f.vehicle(Kind::Jeep, mine);
    f.park(jeep, start + Vec3::X * 6.0, 0.0);
    f.board(ME, jeep);
    let from = f.at(ME);
    assert!(build(&mut f, ME, WorkKind::Sandbags, from - Vec3::Z * 3.5, 0.0).is_err(), "built from a jeep");
    f.order(ME, WarOrder::Leave);
    f.step(0.2);
    f.put(ME, start);
    let funds = f.war().funds(ME);
    f.change(|w| assert!(w.spend(ME, funds)));
    assert!(build(&mut f, ME, WorkKind::Sandbags, start - Vec3::Z * 2.0, 0.0).is_err(), "built for nothing");
    // Garrisons keep their distance, and there are only so many of anything.
    f.change(|w| w.earn(ME, 900));
    build(&mut f, ME, WorkKind::Garrison, start - Vec3::Z * (WorkKind::Garrison.def().foot.y + 1.6), 0.0).unwrap();
    f.change(|w| w.earn(ME, 900));
    f.put(ME, start - Vec3::Z * 14.0);
    assert!(build(&mut f, ME, WorkKind::Garrison, start - Vec3::Z * (15.6 + WorkKind::Garrison.def().foot.y), 0.0).is_err(), "two garrisons 14 m apart");
    // Nothing goes up in either headquarters of the enemy.
    let theirs = oz_sim::player::base_centre(&f.map, 1 - mine).unwrap();
    let theirs = f.map.ground(theirs.x, theirs.y);
    f.put(ME, theirs);
    for k in 0..8 {
        let d = Vec2::from_angle(k as f32 * PI / 4.0) * 2.2;
        let spot = f.map.ground(theirs.x + d.x, theirs.z + d.y);
        assert!(build(&mut f, ME, WorkKind::Sandbags, spot, 0.0).is_err(), "sandbags in their headquarters");
    }
}

#[test]
fn deploying_works_from_everywhere() {
    let mut f = Field::new();
    let mine = f.team(ME);
    let start = f.range(4.0, 60.0);
    let die = |f: &mut Field, choice: u16| {
        f.order(ME, WarOrder::Deploy(choice));
        f.with_mut::<Health>(ME, |h| h.hp = 0.0);
        f.step(1.0);
        let mut t = 0.0;
        while !f.alive(ME) {
            f.step(0.25);
            t += 0.25;
            assert!(t < 15.0, "never came back");
        }
        f.step(0.2);
        stands(f, ME).unwrap_or_else(|e| panic!("deploying to {choice}: {e}"));
        f.at(ME)
    };
    let hq = oz_sim::player::base_centre(&f.map, mine).unwrap();
    // A garrison.
    f.put(ME, start);
    f.change(|w| w.earn(ME, 900));
    let g = build(&mut f, ME, WorkKind::Garrison, start - Vec3::Z * (WorkKind::Garrison.def().foot.y + 1.6), 0.0).unwrap();
    let garrison = war::deploy::GARRISON + g;
    let at = die(&mut f, garrison);
    assert!(at.distance(start) < 12.0 || WorkKind::Garrison.def().build > 7.0, "came back at {at}, garrison by {start}");
    f.step(WorkKind::Garrison.def().build);
    let at = die(&mut f, garrison);
    assert!(at.distance(start) < 12.0, "came back at {at}, garrison by {start}");
    // Overrun: not there.
    let close = start + Vec3::X * 5.0;
    while !f.alive(FOE) {
        f.step(0.5);
    }
    f.put(FOE, close);
    let at = die(&mut f, garrison);
    assert!(at.distance(start) > 20.0, "deployed into the enemy's arms");
    f.put(FOE, f.map.ground(hq.x * -0.8, 60.0));
    // Headquarters when asked for.
    let at = die(&mut f, war::deploy::HQ);
    assert!(at.xz().distance(hq) < 40.0, "headquarters is at {hq}, came back at {at}");
    // A carrier.
    let carrier = f.vehicle(Kind::Carrier, mine);
    f.park(carrier, start + Vec3::new(0.0, 0.0, 8.0), 0.3);
    let at = die(&mut f, war::deploy::CARRIER + carrier);
    assert!(at.distance(start) < 18.0, "carrier by {start}, came back at {at}");
    // Points we hold, all five.
    for i in 0..5 {
        let mut state = f.app.world_mut().resource_mut::<MatchState>();
        state.obj.points[i].owner = mine;
        let point = state.obj.points[i].at;
        let at = die(&mut f, war::deploy::POINT + i as u16);
        assert!(at.xz().distance(point.xz()) < 12.0, "point {i} is at {point}, came back at {at}");
        // Theirs again: elsewhere.
        f.app.world_mut().resource_mut::<MatchState>().obj.points[i].owner = 1 - mine;
        let at = die(&mut f, war::deploy::POINT + i as u16);
        assert!(at.xz().distance(point.xz()) > 12.0, "deployed to an enemy point");
    }
}

#[test]
fn supplies_buy_what_they_say() {
    let mut f = Field::new();
    let start = f.range(4.0, 60.0);
    let mine = f.team(ME);
    assert_eq!(f.war().funds(ME), war::START_FUNDS);
    // Holding ground pays.
    f.put(ME, start);
    f.step(11.0);
    let poor = f.war().funds(ME) - war::START_FUNDS;
    assert!(poor > 0, "no income");
    for p in &mut f.app.world_mut().resource_mut::<MatchState>().obj.points {
        p.owner = mine;
    }
    let had = f.war().funds(ME);
    f.step(11.0);
    assert!(f.war().funds(ME) - had >= poor * 3, "holding everything pays {} against {poor}", f.war().funds(ME) - had);
    for kit in &KITS {
        f.change(|w| w.earn(ME, 900));
        f.put(ME, start);
        f.with_mut::<Player>(ME, |p| p.rewards = [0; 3]);
        f.with_mut::<Health>(ME, |h| h.hp = 40.0);
        let jeep = f.vehicle(Kind::Jeep, mine);
        f.park(jeep, start + Vec3::X * 4.0, 0.0);
        f.edit(jeep, |v| v.hp = 100.0);
        let before = f.war().funds(ME);
        f.order(ME, WarOrder::Buy(kit.kit));
        assert_eq!(f.war().funds(ME), before - kit.cost, "{} was refused or free", kit.name);
        match kit.kit {
            Kit::Medkit => assert_eq!(f.get::<Health>(ME).hp, 100.0),
            Kit::Plates => assert!(f.get::<Health>(ME).hp > 140.0),
            Kit::Repair => assert!(f.v(jeep).hp > 200.0),
            Kit::Ammo => {}
            Kit::Launcher | Kit::AntiAir => {
                let arsenal = f.get::<Arsenal>(ME);
                let content = f.app.world().resource::<Content>();
                let load = if kit.kit == Kit::AntiAir { Warhead::Seeker } else { Warhead::Shaped };
                assert!(content.weapons.iter().enumerate().any(|(i, w)| w.warhead == load && arsenal.owns(i)));
            }
            _ => assert!(f.get::<Player>(ME).rewards.iter().any(|r| *r != 0), "{} gave nothing", kit.name),
        }
        // Not on credit.
        let left = f.war().funds(ME);
        f.change(|w| assert!(w.spend(ME, left)));
        f.with_mut::<Player>(ME, |p| p.rewards = [0; 3]);
        f.order(ME, WarOrder::Buy(kit.kit));
        assert_eq!(f.war().funds(ME), 0);
        assert!(f.get::<Player>(ME).rewards.iter().all(|r| *r == 0), "{} on credit", kit.name);
    }
}

/// Every aircraft in the real game: up by the keys, its guns land where the crosshair is, and
/// everybody can get out of it at any height and live.
#[test]
fn aircraft_fly_fight_and_can_be_left() {
    let mut f = Field::new();
    let mine = f.team(ME);
    let there = f.range(3.0, 60.0);
    for kind in [Kind::Scout, Kind::Gunship, Kind::Transport, Kind::Jet] {
        let id = f.vehicle(kind, mine);
        f.put(FOE, there - Vec3::Z * 60.0);
        f.board(ME, id);
        let (home, yaw) = (f.v(id).pos, f.v(id).yaw);
        f.input(ME, |i| (i.yaw, i.buttons) = (yaw, buttons::JUMP));
        f.step(6.0);
        let up = f.v(id).pos.y - home.y;
        assert!(f.v(id).aloft && up > 18.0, "{kind:?} is {up:.1} m up");
        // Over the open ground, looking down it at a target.
        let hang = there + Vec3::Y * 16.0;
        f.input(ME, |i| i.buttons = 0);
        f.edit(id, |v| (v.pos, v.yaw, v.vel, v.nose) = (hang, 0.0, Vec3::ZERO, Vec2::ZERO));
        f.input(ME, |i| (i.yaw, i.pitch) = (0.0, 0.0));
        f.step(1.5);
        for seat in 0..kind.spec().seats.len() {
            let gun = kind.spec().seats[seat].gun;
            if matches!(gun, Gun::None | Gun::Own) {
                continue;
            }
            // (Somebody has to keep it up.)
            if seat != 0 {
                if f.war().seat(FRIEND).is_none() {
                    f.man(ME, seat);
                    let place = f.v(id).pos;
                    f.put(FRIEND, place);
                    f.order(FRIEND, WarOrder::Enter(id));
                    assert_eq!(f.war().seat(FRIEND).unwrap().1, 0);
                }
                f.man(ME, seat);
            }
            let ahead = f.v(id).pos;
            let mark = match kind {
                // Out of the side, for a door gunner.
                Kind::Transport => ahead + Vec3::new(if seat == 1 { -30.0 } else { 30.0 }, -16.0, 0.0),
                // (A jet's gun points along its nose.)
                Kind::Jet => ahead + Vec3::new(3.0, 1.0, -60.0),
                _ => there - Vec3::Z * 42.0,
            };
            let mark = if kind == Kind::Transport { f.map.ground(mark.x, mark.z) } else { mark };
            f.put(FOE, mark);
            f.look(ME, mark + Vec3::Y * 0.5);
            f.step(1.2);
            f.look(ME, mark + Vec3::Y * 0.5);
            let (before, hp) = (f.v(id).clone(), f.get::<Health>(FOE).hp);
            f.input(ME, |i| i.buttons = buttons::FIRE);
            let mut near = f32::MAX;
            let mut hurt = false;
            for _ in 0..70 {
                near = near.min(f.bursts(FRAME * 1.5).iter().filter(|b| b.by == ME).map(|b| b.at.distance(mark)).fold(f32::MAX, f32::min));
                hurt |= f.get::<Health>(FOE).hp < hp || !f.alive(FOE);
            }
            f.input(ME, |i| i.buttons = 0);
            let v = f.v(id).clone();
            let fired = v.shots.wrapping_sub(before.shots) + v.roof_shots.wrapping_sub(before.roof_shots);
            eprintln!("{kind:?} seat {seat} ({gun:?}): {fired} fired, nearest burst {near:.1}, hurt {hurt}, {:.0} hp", v.hp);
            assert!(fired >= 6, "{kind:?} seat {seat} fired {fired}");
            assert!(hurt || kind == Kind::Jet, "{kind:?}'s {gun:?} missed by {near:.1}");
            if gun == Gun::Rockets {
                assert!(v.loaded < 1.0);
            }
        }
        // Bombs fall where the jet was going.
        if kind == Kind::Jet {
            f.input(ME, |i| i.buttons = buttons::GEAR);
            let landed: Vec<f32> = f.bursts(4.0).iter().filter(|b| b.by == ME && b.damage > 300.0).map(|b| b.at.xz().distance(hang.xz())).collect();
            f.input(ME, |i| i.buttons = 0);
            eprintln!("bombs: {landed:.1?} m off");
            assert!(landed.len() == 2 && landed.iter().all(|d| *d < 6.0), "{landed:?}");
        }
        // Everybody out, up here: a parachute brings them down alive.
        let hp = f.v(id).hp;
        f.edit(id, |v| v.pos.y = there.y + 40.0);
        f.step(0.1);
        // (The other dummy has no body of its own to fall with: it only gives up its seat.)
        if f.war().seat(FRIEND).is_some() {
            f.order(FRIEND, WarOrder::Leave);
            f.step(0.1);
        }
        for who in [ME] {
            // (Each from up there: left to itself it is on its way down.)
            f.edit(id, |v| (v.pos.y, v.vel.y, v.aloft) = (there.y + 40.0, 0.0, true));
            f.order(who, WarOrder::Leave);
            f.step(1.6);
            assert!(f.war().seat(who).is_none());
            assert!(f.get::<Mover>(who).chute, "no parachute from {}", f.at(who));
            let begun = f.at(who).y;
            f.step(1.0);
            assert!((4.0..8.0).contains(&(begun - f.at(who).y)), "fell {} m in a second", begun - f.at(who).y);
            f.step(7.0);
            assert!(f.alive(who) && !f.get::<Mover>(who).chute && f.get::<Health>(who).hp > 99.0, "the landing hurt");
            stands(&mut f, who).unwrap_or_else(|e| panic!("after the parachute: {e}"));
        }
        // With nobody at the stick it comes down, hard; and a new one is brought up.
        f.step(8.0);
        let v = f.v(id);
        assert!(!v.aloft && v.hp < hp, "{kind:?} hangs in the air by itself: {:?} aloft {} hp {} of {hp}, crew {:?}", v.pos, v.aloft, v.hp, v.seats);
        f.edit(id, |v| v.hp = 0.0);
        f.step(14.0 + kind.spec().replace + 3.0);
        assert!(f.v(id).hp > 0.0 && f.v(id).pos.distance(home) < 1.0, "{kind:?} was not replaced");
    }
}

/// Shot down: the wreck falls, whoever was in it is dead, and whoever did it is paid.
#[test]
fn aircraft_are_shot_down() {
    let mut f = Field::new();
    let mine = f.team(ME);
    let there = f.range(3.0, 30.0);
    for kind in [Kind::Scout, Kind::Jet] {
        let id = f.vehicle(kind, mine);
        f.board(ME, id);
        f.edit(id, |v| (v.pos, v.aloft, v.power) = (there + Vec3::Y * 35.0, true, 1.0));
        f.step(0.2);
        let funds = f.war().funds(FOE);
        f.edit(id, |v| (v.hp, v.hurt_by, v.calm) = (0.5, FOE, 0.0));
        f.edit(id, |v| v.crash = 1.0);
        f.step(0.2);
        assert!(!f.alive(ME) && f.v(id).hp <= 0.0 && f.v(id).aloft, "{kind:?} was not brought down");
        assert!(f.war().funds(FOE) > funds, "nothing for the kill");
        let boom = f.bursts(0.1).len();
        f.step(5.0);
        let v = f.v(id).clone();
        assert!(!v.aloft && (v.pos.y - f.map.height(v.pos.x, v.pos.z)).abs() < 1.0, "the wreck hangs at {} ({boom})", v.pos);
        f.step(6.0);
        assert!(f.alive(ME), "never respawned");
    }
}

/// The two answers to machines, fired by hand: shaped charges finish a tank in two; the seeker
/// will not go without a lock, then brings aircraft down however they move, unless they let
/// their flares go.
#[test]
fn launchers_answer_armour_and_aircraft() {
    let mut f = Field::new();
    let theirs = f.team(FOE);
    let start = f.range(3.0, 60.0);
    // On foot: straight at it from the eyes.
    let aim = |f: &mut Field, at: Vec3| {
        let eye = f.at(ME) + Vec3::Y * oz_sim::player::EYE;
        let to = (at - eye).normalize();
        f.input(ME, |i| (i.yaw, i.pitch) = ((-to.x).atan2(-to.z), to.y.asin()));
    };
    let arm = |f: &mut Field, gun: usize| {
        f.with_mut::<Arsenal>(ME, |a| {
            a.weapons[gun].owned = true;
            (a.weapons[gun].ammo, a.weapons[gun].reserve) = (1, 9);
            (a.reload, a.cooldown) = (0.0, 0.0);
        });
        f.input(ME, |i| (i.weapon, i.buttons) = (gun as u8, 0));
        f.step(1.0);
    };
    // A tank, and a jeep.
    for (kind, most) in [(Kind::Tank, 2), (Kind::Jeep, 1)] {
        let id = f.vehicle(kind, theirs);
        f.put(ME, start);
        f.park(id, f.map.ground(start.x, start.z - 32.0), PI * 0.5);
        f.board(FOE, id);
        let mut n = 0;
        while f.v(id).hp > 0.0 {
            arm(&mut f, iron_town::RPG);
            let middle = f.v(id).pos + Vec3::Y * f.v(id).spec().half.y;
            aim(&mut f, middle);
            f.input(ME, |i| i.buttons = buttons::AIM);
            f.step(0.6);
            f.input(ME, |i| i.buttons = buttons::AIM | buttons::FIRE);
            f.step(1.5);
            n += 1;
            assert!(n <= most, "a {kind:?} is still at {} after {n}", f.v(id).hp);
        }
        f.step(9.0);
    }
    // Aircraft going across, at their best speed.
    for (kind, flares, most) in [(Kind::Scout, false, 1), (Kind::Gunship, false, 2), (Kind::Jet, false, 2), (Kind::Transport, true, 0)] {
        let id = f.vehicle(kind, theirs);
        let run = |f: &mut Field, seconds: f32, fire: bool| {
            let mut hit = false;
            for _ in 0..(seconds / FRAME) as usize {
                let hp = f.v(id).hp;
                let at = f.v(id).pos + Vec3::Y * f.v(id).spec().half.y;
                aim(f, at);
                f.input(ME, |i| i.buttons = buttons::AIM | if fire { buttons::FIRE } else { 0 });
                f.step(FRAME);
                hit |= f.v(id).hp < hp - 50.0;
            }
            hit
        };
        let far = if kind == Kind::Jet { 150.0 } else { 90.0 };
        let mut n = 0;
        while f.v(id).hp > 0.0 && n < most.max(1) {
            f.put(ME, start);
            arm(&mut f, iron_town::ANTI_AIR);
            f.board(FOE, id);
            f.input(FOE, |i| (i.movement, i.yaw, i.buttons, i.pitch) = (Vec2::Y, PI * 1.5, 0, 0.0));
            f.edit(id, |v| (v.pos, v.yaw, v.aloft, v.power, v.vel, v.speed, v.nose, v.flares) = (start + Vec3::new(-60.0, if kind == Kind::Jet { 75.0 } else { 45.0 }, far), PI * 1.5, true, 1.0, Vec3::X * v.spec().speed * 0.6, v.spec().speed * 0.6, Vec2::ZERO, 0.0));
            // Pulled too early: nothing leaves the tube.
            run(&mut f, 0.5, true);
            assert_eq!(f.get::<Arsenal>(ME).weapons[iron_town::ANTI_AIR].ammo, 1, "fired without a lock");
            for _ in 0..12 {
                run(&mut f, 0.2, false);
                if f.war().locks.iter().any(|l| l.ready()) {
                    break;
                }
            }
            assert!(f.war().locks.iter().any(|l| l.by == ME && l.ready()), "no lock on a {kind:?}: {:?}, it is at {} aloft {} from {}", f.war().locks, f.v(id).pos, f.v(id).aloft, start);
            run(&mut f, 0.1, true);
            assert_eq!(f.get::<Arsenal>(ME).weapons[iron_town::ANTI_AIR].ammo, 0, "it would not fire");
            assert!(!f.war().hunted.is_empty(), "nobody is told");
            if flares {
                f.input(FOE, |i| i.buttons = buttons::MELEE);
            }
            let hit = run(&mut f, 6.5, false);
            assert_eq!(hit, !flares, "a {kind:?} at {} (flares: {flares})", f.v(id).pos);
            assert_eq!(f.v(id).flares > 0.0, flares);
            n += 1;
        }
        eprintln!("{kind:?}: {n} missiles, {:.0} hp left", f.v(id).hp);
        assert_eq!(f.v(id).hp <= 0.0, !flares, "a {kind:?} is still up after {n}");
        f.step(9.0);
    }
}

/// A battle between bots alone: they drive, shoot from vehicles, dig in and trade ground; nobody
/// falls out of the world; and it runs well inside its frame.
#[test]
fn bots_fight_a_whole_battle() {
    battle_between_bots(battlefield_rules(3), 150.0);
}

/// The same on the largest map there is, which takes longer to cross.
#[test]
fn bots_fight_a_whole_battle_on_the_coast() {
    let mut rules = battlefield_rules(3);
    rules.recipe = oz_core::worldgen::WorldRecipe::war(oz_core::worldgen::Layout::BrokenCoast, rules.recipe.biome, rules.recipe.weather);
    rules.team_size = 16;
    battle_between_bots(rules, 240.0);
}

fn battle_between_bots(rules: Rules, long: f32) {
    let mut f = Field::with(rules, false);
    // (Another battle on the same ground.)
    if let Some(seed) = std::env::var("BATTLE_SEED").ok().and_then(|s| s.parse().ok()) {
        f.app.insert_resource(oz_sim::state::SimRng(Rng::new(seed)));
    }
    let (mut rides, mut works, mut shots, mut wrecks) = (std::collections::HashSet::new(), std::collections::HashSet::new(), 0u32, 0);
    let mut hung = std::collections::HashMap::<u8, f32>::new();
    let (mut flown, mut bailed) = (std::collections::BTreeMap::<String, f32>::new(), 0);
    let (mut owners, mut changes) = (vec![255u8; f.map.war.as_ref().unwrap().points.len()], 0);
    let mut last: std::collections::HashMap<u16, (u8, bool, Vec3)> = default();
    let mut driven = 0.0;
    let mut idle: std::collections::HashMap<u8, (Vec3, f32)> = default();
    let (mut worst_idle, mut clock) = ((0.0f32, String::new()), std::time::Instant::now());
    let seconds = std::env::var("BATTLE_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(long);
    let mut slowest = Duration::ZERO;
    let mut spent = Duration::ZERO;
    let frames = (seconds / FRAME) as usize;
    for n in 0..frames {
        clock = { let _ = clock; std::time::Instant::now() };
        f.app.update();
        let took = clock.elapsed();
        spent += took;
        if n > 60 {
            slowest = slowest.max(took);
        }
        let state = f.state().clone();
        if state.phase != Phase::Live {
            break;
        }
        {
            let world = f.app.world_mut();
            for (p, h, t, m) in world.query::<(&Player, &Health, &Transform, &Mover)>().iter(world) {
                let long = hung.entry(p.id).or_insert(0.0f32);
                *long = if m.chute && h.alive() { *long + FRAME } else { 0.0 };
                bailed += usize::from(*long > 0.0);
                assert!(*long < 25.0, "{} hangs under a parachute at {} {:?} seat {:?}", p.name, t.translation, m.vertical, state.war.seat(p.id).map(|(v, s)| (v.kind, s)));
            }
        }
        for v in &state.war.vehicles {
            if v.aloft && v.hp > 0.0 {
                *flown.entry(format!("{:?} {}", v.kind, v.team)).or_default() += FRAME;
            }
            for s in v.seats.iter().filter(|s| **s != EMPTY) {
                rides.insert((*s, v.kind));
            }
            if let Some((was, up, at)) = last.insert(v.id, (v.shots, v.hp > 0.0, v.pos)) {
                shots += v.shots.wrapping_sub(was) as u32 % 128;
                wrecks += u32::from(up && v.hp <= 0.0);
                driven += if v.pos.distance(at) < 3.0 { v.pos.distance(at) } else { 0.0 };
            }
        }
        works.extend(state.war.works.iter().map(|w| (w.id, w.kind)));
        for (i, p) in state.obj.points.iter().enumerate() {
            if p.owner != owners[i] {
                owners[i] = p.owner;
                changes += 1;
            }
        }
        if n % 30 == 0 {
            let map = f.map.clone();
            let world = f.app.world_mut();
            for (p, h, t) in world.query::<(&Player, &Health, &Transform)>().iter(world) {
                let at = t.translation;
                // (A jet turns round outside.)
                let inside = map.in_bounds(at.x, at.z) || state.war.seat(p.id).is_some_and(|(v, _)| v.aloft);
                assert!(at.is_finite() && inside && at.y > map.height(at.x, at.z) - 2.5, "{} is out of the world at {at}", p.name);
                let entry = idle.entry(p.id).or_insert((at, 0.0));
                let holding = state.obj.points.iter().any(|q| q.at.distance(at) < q.radius + 12.0) || state.war.seat(p.id).is_some_and(|(v, _)| !v.kind.mobile());
                if entry.0.distance(at) > 2.0 || !h.alive() || holding {
                    *entry = (at, 0.0);
                } else {
                    entry.1 += 1.0;
                    if entry.1 > worst_idle.0 {
                        worst_idle = (entry.1, format!("{} at {at} seat {:?}", p.name, state.war.seat(p.id).map(|(v, s)| (v.kind, s))));
                    }
                }
            }
        }
    }
    let state = f.state().clone();
    let kills: u32 = state.roster.iter().map(|r| r.kills as u32).sum();
    let mut by_kind: Vec<String> = WORKS.iter().map(|d| format!("{} {}", works.iter().filter(|w| w.1 == d.kind).count(), d.name)).collect();
    by_kind.retain(|s| !s.starts_with("0 "));
    eprintln!("{seconds} s: {kills} kills, scores {:?}, {} rides, {driven:.0} m driven, {shots} vehicle shots, {wrecks} wrecks, {changes} captures, works {by_kind:?}", state.scores, rides.len());
    eprintln!("seconds in the air: {flown:.0?}, under parachutes {:.0}", bailed as f32 * FRAME);
    eprintln!("longest standing about: {:.0} s, {}", worst_idle.0, worst_idle.1);
    eprintln!("frame: mean {:?}, slowest {slowest:?}", spent / frames as u32);
    assert!(kills > 20, "a quiet battle: {kills} kills");
    assert!(changes >= 6, "ground hardly changes hands: {changes}");
    assert!(rides.len() >= 8 && driven > 800.0, "nobody drives: {} rides, {driven:.0} m", rides.len());
    assert!(flown.len() >= 4 && flown.values().sum::<f32>() > 90.0, "nobody flies: {flown:?}");
    assert!(shots > 40, "vehicle guns are silent: {shots}");
    assert!(works.len() >= 5, "nobody digs in: {}", works.len());
    assert!(worst_idle.0 < 60.0, "stood about for {:.0} s: {}", worst_idle.0, worst_idle.1);
    let _ = (Gun::None, wrecks);
}

/// Shot down against a building: it comes down all the same, and is replaced in the end.
#[test]
fn wrecks_do_not_hang_on_walls() {
    let mut f = Field::new();
    let id = f.vehicle(Kind::Scout, f.team(ME));
    let statics = f.map.statics();
    let points: Vec<Vec3> = f.state().obj.points.iter().map(|p| p.at).collect();
    let mut rng = Rng::new(4);
    let mut tried = 0;
    while tried < 6 {
        // Its body beside something four metres up or more, its rotor over the top of it.
        let p = points[rng.below(points.len())].xz() + Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(4.0, 50.0);
        let ground = f.map.height(p.x, p.y);
        let beside = !statics.blocked(p.x, p.y, ground + 0.3, 12.0, 1.6) && statics.blocked(p.x, p.y, ground + 4.5, 0.5, 2.6);
        if !beside {
            continue;
        }
        tried += 1;
        f.edit(id, |v| (v.pos, v.hp, v.burning, v.aloft, v.idle, v.power, v.vel) = (Vec3::new(p.x, ground + 9.0, p.y), 0.0, 1.0, true, 0.0, 0.5, Vec3::ZERO));
        f.step(6.0);
        let v = f.v(id).clone();
        assert!(!v.aloft, "a wreck hangs at {} over {ground}", v.pos);
        f.step(9.0);
        assert!(f.v(id).hp < 0.0, "a wreck lies at {} for good", v.pos);
    }
}

/// Whoever comes down in the sea can swim, never gets away over the edge, and is ashore again
/// before long even if they do nothing.
fn nobody_is_lost_at_sea(layout: Layout) {
    let mut rules = battlefield_rules(7);
    rules.recipe = oz_core::worldgen::WorldRecipe::war(layout, rules.recipe.biome, rules.recipe.weather);
    let mut f = Field::with(rules, true);
    let edge = f.map.recipe.half_extent - 7.0;
    for k in 0..9 {
        let round = Vec2::from_angle(k as f32 * TAU / 9.0 + 0.2);
        let at = round / round.abs().max_element() * edge;
        f.put(ME, Vec3::new(at.x, f.map.water + 1.0, at.y));
        // Straight out to sea as hard as they can...
        f.input(ME, |i| {
            i.yaw = (-round.x).atan2(-round.y);
            i.movement = Vec2::Y;
        });
        f.step(6.0);
        let here = f.at(ME);
        assert!(f.map.in_bounds(here.x, here.z) && here.y > f.map.water - 1.3, "out of the world at {here}");
        assert!(here.xz().length() < at.length() + 3.0, "swam away: {at} to {here}");
        // ...and then not at all.
        f.input(ME, |i| i.movement = Vec2::ZERO);
        let ashore = (0..100).any(|_| {
            f.step(2.0);
            let p = f.at(ME);
            // (On their feet, with their head above water.)
            f.map.height(p.x, p.z) > f.map.water - 1.2
        });
        let p = f.at(ME);
        assert!(ashore, "still at sea at {p} from {at}, {} m out, over {}, pulled {}", f.map.offshore(p.xz()), f.map.height(p.x, p.z), f.map.ashore(p.xz()));
    }
}

#[test]
fn nobody_is_lost_in_the_valley() {
    nobody_is_lost_at_sea(Layout::Battlefield);
}

#[test]
fn nobody_is_lost_off_the_coast() {
    nobody_is_lost_at_sea(Layout::BrokenCoast);
}

#[test]
fn nobody_is_lost_in_the_ice() {
    nobody_is_lost_at_sea(Layout::WhiteRidge);
}

#[test]
fn nobody_is_lost_off_the_desert() {
    nobody_is_lost_at_sea(Layout::DustBasin);
}

#[test]
fn nobody_is_lost_in_the_bay() {
    nobody_is_lost_at_sea(Layout::CinderBay);
}

#[test]
fn nobody_is_lost_round_the_atoll() {
    nobody_is_lost_at_sea(Layout::CoralRing);
}

#[test]
fn nobody_is_lost_off_the_cities() {
    nobody_is_lost_at_sea(Layout::TwinCities);
}

/// Behind armour a blast takes nobody's leg off; out in the open it does.
#[test]
fn armour_keeps_its_crew_whole() {
    let mut f = Field::new();
    let (mine, theirs) = (f.team(ME), f.team(FOE));
    let there = f.range(4.0, 20.0);
    let id = f.vehicle(Kind::Tank, mine);
    f.park(id, there, 0.0);
    f.board(ME, id);
    f.put(FRIEND, there + Vec3::new(4.0, 0.0, 2.5));
    f.with_mut::<Health>(FRIEND, |h| *h = Health::full(500.0));
    let at = there + Vec3::new(3.0, 0.6, 0.0);
    f.app.world_mut().write_message(Burst { at, radius: 7.0, damage: 330.0, by: FOE, team: theirs, look: oz_sim::prelude::ShotLook::Shell });
    f.step(0.2);
    assert_eq!(f.get::<Player>(ME).lost, 0, "a leg gone inside a tank");
    assert!(f.alive(ME) && f.v(id).hp > 0.0);
}

/// Puts one up on the first open, level ground there is, with a clear view of it from -z.
fn built(f: &mut Field, who: u8, kind: WorkKind) -> (u16, Vec3) {
    let statics = f.map.statics();
    for i in 0..90 * 90 {
        let at = f.map.ground(-225.0 + (i % 90) as f32 * 5.0, -200.0 + (i / 90) as f32 * 4.6);
        if statics.blocked(at.x, at.z, at.y + 0.4, 2.0, 5.0) || statics.raycast(at + Vec3::Y * 0.8, Vec3::NEG_Z, 14.0).is_some() {
            continue;
        }
        f.put(who, at + Vec3::Z * 3.5);
        if let Ok(id) = build(f, who, kind, at, 0.0) {
            f.step(war::WORKS.iter().find(|w| w.kind == kind).unwrap().build + 0.5);
            return (id, at);
        }
    }
    panic!("nowhere for a {kind:?}");
}

/// Nobody shoots their own side's works down, and the other side's bring in what they should.
#[test]
fn bullets_spare_their_own_works() {
    let mut f = Field::new();
    let (work, there) = built(&mut f, ME, WorkKind::Nest);
    f.step(0.3);
    let shoot = |f: &mut Field, by: u8| {
        for _ in 0..60 {
            let b = f.war().works.iter().find(|w| w.id == work).and_then(|w| w.boxes().next());
            let Some(b) = b else { return };
            let middle = b.closest(there + Vec3::Y * 0.4);
            let origin = middle + Vec3::new(0.0, 0.2, -12.0);
            let to = middle - origin;
            f.app.world_mut().write_message(Trace { by, origin, dir: to.normalize(), reach: b.ray(origin, to.normalize(), 30.0).map_or(to.length(), |(d, _)| d), damage: 60.0 });
            f.step(FRAME);
        }
    };
    shoot(&mut f, FRIEND);
    assert!(f.war().works.iter().any(|w| w.id == work), "shot down by its own side");
    let gun = f.war().vehicles.iter().find(|v| v.work == work).unwrap().id;
    f.board(ME, gun);
    let (kills, funds) = (f.get::<Player>(FOE).kills, f.war().funds(FOE));
    shoot(&mut f, FOE);
    f.step(0.3);
    assert!(!f.war().works.iter().any(|w| w.id == work), "it stood up to everything");
    assert!(!f.alive(ME) && f.get::<Player>(FOE).kills == kills + 1 && f.war().funds(FOE) > funds, "nothing for the gunner");
}

/// Armour is no way to camp in the other side's base, and no way to be stuck for good.
#[test]
fn armour_is_no_way_round_the_rules() {
    let mut f = Field::new();
    let (mine, theirs) = (f.team(ME), f.team(FOE));
    let id = f.vehicle(Kind::Tank, mine);
    f.board(ME, id);
    let c = oz_sim::player::base_centre(&f.map, theirs).unwrap();
    let there = f.map.ground(c.x, c.y);
    f.park(id, there, 0.0);
    f.step(4.0);
    assert!(f.v(id).hp < f.v(id).spec().hp * 0.95, "a tank sits in the enemy base unhurt");
    f.app.world_mut().write_message(CommandEvent { player: ME, command: PlayerCommand::SelfDestruct });
    f.step(0.2);
    assert!(!f.alive(ME) && f.war().seat(ME).is_none(), "no way out of a tank");
}

/// A seat somebody else had starts afresh.
#[test]
fn nothing_is_inherited_from_somebody_who_left() {
    let mut f = Field::new();
    let (work, _) = built(&mut f, FRIEND, WorkKind::Sandbags);
    let (gone, team) = (f.entity(FRIEND), f.team(FRIEND));
    f.app.world_mut().despawn(gone);
    f.step(0.1);
    f.add(FRIEND, team);
    f.step(0.1);
    assert_eq!(f.war().funds(FRIEND), oz_sim::war::START_FUNDS);
    assert_ne!(f.war().works.iter().find(|w| w.id == work).unwrap().owner, FRIEND);
}
