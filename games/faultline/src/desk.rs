//! The player's hands: the view, who is chosen, what they are told. Mouse, keys and controller
//! all end up here, and everything leaves as a [`Cmd`].

use crate::{
    actors,
    data::{TICKS, Aim, Kind, People, Skill, Study, buildings},
    land::{Spot, heart},
    panel::{self, Under},
    round::Round,
    stage::{FLIGHT, Stage},
    world::{Body, Cmd, Event, NOBODY, Order, Stance, Want, World as Battle},
};
use std::{collections::HashMap, f32::consts::TAU};

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use oz_arcade::{controls::Menu, prelude::*, shell::Page};

/// The order card's places, by row: the keys Q W E R T, A S D F G, Z X C V B.
pub const PLACES: usize = 15;
pub const fn slot(n: u8) -> Do {
    Do::first(n)
}
pub const CHOOSE: Do = Do::first(15);
pub const ACT: Do = Do::first(16);
pub const CANCEL: Do = Do::first(17);
pub const ARMY: Do = Do::first(18);
pub const WORKER: Do = Do::first(19);
pub const NEXT: Do = Do::first(20);
pub const BASE: Do = Do::first(21);
pub const ALARM: Do = Do::first(22);
pub const QUEUE: Do = Do::first(23);
pub const GROUPS: Do = Do::first(24);
pub const CARD: Do = Do::first(25);
pub const CHARGE: Do = Do::first(26);
pub const PING: Do = Do::first(27);
pub const fn group(n: u8) -> Do {
    Do::first(28 + n)
}
pub const HERDS: usize = 10;
/// On a pad, with [`GROUPS`] held: what calls each group.
pub const GROUP_KEYS: [Do; 8] = [CHOOSE, ACT, ARMY, CANCEL, WORKER, NEXT, BASE, ALARM];

const NEAREST: f32 = 17.0;
const FARTHEST: f32 = 112.0;
/// How far one has to pull for a line to be meant: over the ground, and over the screen.
const LINE_TILES: f32 = 1.4;
const LINE_DRAWN: f32 = 26.0;
const USUAL: f32 = 46.0;
/// From here on units are drawn as marks.
const MARKS_FROM: f32 = 94.0;
/// How wide the picture is, in degrees: narrow, so that nothing leans at the edges.
const WIDE: f32 = 46.0;
/// Wider pictures than this see farther to the sides.
const WIDEST_USUAL: f32 = 16.0 / 9.0;
/// Seconds between two clicks that count as one double click.
const DOUBLE: f32 = 0.34;
/// Seconds a button is held on a pad to keep a group.
pub const KEEP: f32 = 0.45;
const GOOD: Vec3 = Vec3::new(0.35, 1.0, 0.45);
const BAD: Vec3 = Vec3::new(1.0, 0.28, 0.18);
const GO: Vec3 = Vec3::new(0.4, 0.95, 0.55);

/// Something chosen that still needs a place.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Aiming {
    Fight,
    Walk,
    Patrol,
    Cast(Skill),
    Build(Kind),
    Project(Kind),
    Ping,
}

/// What an onlooker is told of everyone.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Book {
    #[default]
    Armies,
    Works,
    Lost,
    Learned,
    Shut,
}

impl Book {
    const ALL: [Book; 5] = [Book::Armies, Book::Works, Book::Lost, Book::Learned, Book::Shut];
    pub fn name(self) -> &'static str {
        match self {
            Book::Armies => "ARMIES",
            Book::Works => "IN THE WORKS",
            Book::Lost => "LOST",
            Book::Learned => "LEARNED",
            Book::Shut => "NOTHING",
        }
    }
}

/// What a place on the order card does.
#[derive(Clone, PartialEq, Debug)]
pub enum Press {
    Aim(Aiming),
    Tell(Want),
    Cast(Skill),
    Make(Kind),
    Learn(Study),
    /// The list of buildings, and back.
    Pages(bool),
    /// Tears down what is being built.
    Undo(u32),
    /// For onlookers: through whose eyes, or everything; the view goes along with the fighting; and
    /// what is told of everyone.
    Eyes(Option<u8>),
    Follow,
    Book(Book),
}

#[derive(Clone, Debug)]
pub struct Slot {
    pub press: Press,
    pub name: String,
    pub about: String,
    pub ore: u32,
    pub flux: u32,
    pub supply: u32,
    pub energy: f32,
    pub seconds: f32,
    pub icon: Option<Kind>,
    /// What is missing, if it cannot be done.
    pub locked: Option<String>,
    /// Can it be paid?
    pub poor: bool,
    /// Lit: chosen, or going on.
    pub on: bool,
}

#[derive(Resource)]
pub struct Desk {
    /// Whose it is; nobody when only looking on.
    pub me: Option<u8>,
    /// For onlookers: what is told, and whether the view goes where the fighting is.
    pub book: Book,
    pub follow: bool,
    /// Seconds until the view may go elsewhere.
    stay: f32,
    /// The middle of the picture, and where it is going.
    pub focus: Vec2,
    goal: Vec2,
    /// How many times as wide as tall the picture is.
    pub aspect: f32,
    pub far: f32,
    goal_far: f32,
    round: u32,
    pub chosen: Vec<u32>,
    /// Which kind among them the card is about.
    pub lead: usize,
    pub herds: [Vec<u32>; HERDS],
    /// As a share of the screen.
    pub pointer: Vec2,
    pub on_ground: Vec2,
    pub over: Option<u32>,
    pub under: Option<Under>,
    /// Where a box, or a line of units, was begun.
    pub boxed: Option<Vec2>,
    /// Whoever would be chosen if the box ended now.
    caught: Vec<u32>,
    /// The enemy last told to be struck, and how long that is still shown.
    prey: Option<(u32, f32)>,
    line: Option<Vec2>,
    line_far: bool,
    /// Where the pointer was when it began.
    line_from: Vec2,
    /// Attacks on friends are meant.
    forced: bool,
    /// What was under it then.
    line_on: Option<u32>,
    pub aim: Option<Aiming>,
    pub building: bool,
    pub card: [Option<Slot>; PLACES],
    /// The place marked with the pad.
    pub mark: usize,
    pub in_card: bool,
    /// On a pad: groups are being called or kept.
    pub grouping: bool,
    /// For films: nothing is drawn around the picture.
    pub bare: bool,
    /// For films: the mouse is drawn too, as a camera would not see it.
    pub hand: bool,
    /// For films: the view is led.
    pub rail: Option<Rail>,
    flash: [f32; PLACES],
    clicked: (f32, u32),
    tapped: (f32, u8),
    pub held: [f32; HERDS],
    clock: f32,
    /// Trouble lately: where, when.
    pub alarms: Vec<(Vec2, f32)>,
    alarm: usize,
    idle: usize,
    base: usize,
    walk: f32,
    marks: Vec<(Vec2, Vec3, f32, bool)>,
    /// For the ear: orders given, places chosen and refused since the last frame.
    pub told: Vec<Told>,
    pub pings: Vec<(Vec2, u8, f32)>,
}

/// What the hand did, to be heard.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Told {
    Chose(Kind),
    Go(Kind),
    Fight(Kind),
    Press,
    Placed,
    No,
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            me: None,
            book: Book::default(),
            follow: true,
            stay: 0.0,
            focus: Vec2::splat(40.0),
            goal: Vec2::splat(40.0),
            aspect: WIDEST_USUAL,
            far: USUAL,
            goal_far: USUAL,
            round: 0,
            chosen: Vec::new(),
            lead: 0,
            herds: Default::default(),
            pointer: Vec2::new(0.5, 0.4),
            on_ground: Vec2::ZERO,
            over: None,
            under: None,
            boxed: None,
            caught: Vec::new(),
            prey: None,
            line: None,
            line_far: false,
            line_from: Vec2::ZERO,
            forced: false,
            line_on: None,
            aim: None,
            building: false,
            card: Default::default(),
            mark: 0,
            in_card: false,
            grouping: false,
            bare: false,
            hand: false,
            rail: None,
            flash: [0.0; PLACES],
            clicked: (-9.0, 0),
            tapped: (-9.0, 0),
            held: [0.0; HERDS],
            clock: 0.0,
            alarms: Vec::new(),
            alarm: 0,
            idle: 0,
            base: 0,
            walk: 0.0,
            marks: Vec::new(),
            told: Vec::new(),
            pings: Vec::new(),
        }
    }
}

/// The view of a battle: how it is tilted at this distance.
fn pitch(far: f32) -> f32 {
    (54.0 + 18.0 * ((far - NEAREST) / (FARTHEST - NEAREST)).clamp(0.0, 1.0)).to_radians()
}

/// One view of a film: what is in the middle, from how far, how steep and from which side.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub at: Vec2,
    pub far: f32,
    /// Both in degrees: 90 is straight down, and 0 looks north.
    pub tilt: f32,
    pub turn: f32,
}

impl View {
    fn eye(&self, ground: f32) -> Transform {
        let mid = Vec3::new(self.at.x, ground + 0.6, self.at.y);
        let (tilt, turn) = (self.tilt.to_radians(), self.turn.to_radians());
        let way = Quat::from_rotation_y(turn) * Vec3::new(0.0, tilt.sin(), tilt.cos());
        Transform::from_translation(mid + way * self.far).looking_at(mid, Vec3::Y)
    }
}

/// From one view to another in so many seconds, softly at both ends.
#[derive(Clone, Copy, Debug)]
pub struct Rail {
    pub from: View,
    pub to: View,
    pub gone: f32,
    pub seconds: f32,
}

impl Rail {
    pub fn now(&self) -> View {
        let k = (self.gone / self.seconds.max(0.01)).clamp(0.0, 1.0);
        let k = k * k * (3.0 - 2.0 * k);
        let (a, b) = (&self.from, &self.to);
        View { at: a.at.lerp(b.at, k), far: a.far + (b.far - a.far) * k, tilt: a.tilt + (b.tilt - a.tilt) * k, turn: a.turn + (b.turn - a.turn) * k }
    }
}

impl Desk {
    /// How far from the middle anything can still be seen.
    pub fn reach(&self) -> f32 {
        self.far * 0.78 * (self.aspect / WIDEST_USUAL).max(1.0)
    }
    pub fn icons(&self) -> bool {
        self.far > MARKS_FROM
    }
    pub fn look_at(&mut self, p: Vec2) {
        (self.focus, self.goal) = (p, p);
    }
    /// Not at once: the view glides there.
    pub fn go_to(&mut self, p: Vec2) {
        self.goal = p;
    }
    pub fn far_from(&mut self, far: f32) {
        (self.far, self.goal_far) = (far, far);
    }
    pub fn flash(&self, i: usize) -> f32 {
        self.flash[i]
    }
    /// Those chosen, by kind, the most precious first.
    pub fn kinds<'a>(&self, w: &'a Battle) -> Vec<(Kind, Vec<&'a Body>)> {
        let mut out: Vec<(Kind, Vec<&Body>)> = Vec::new();
        for b in self.chosen.iter().filter_map(|id| w.get(*id)) {
            match out.iter_mut().find(|k| k.0 == b.kind) {
                Some(k) => k.1.push(b),
                None => out.push((b.kind, vec![b])),
            }
        }
        out.sort_by(|a, b| b.0.def().worth().total_cmp(&a.0.def().worth()).then((a.0 as usize).cmp(&(b.0 as usize))));
        out
    }
    pub fn mark(&mut self, at: Vec2, color: Vec3) {
        self.marks.push((at, color, 0.45, false));
    }
    pub fn choose(&mut self, w: &Battle, who: Vec<u32>, more: bool) {
        if more {
            if who.len() == 1 && self.chosen.contains(&who[0]) {
                self.chosen.retain(|c| *c != who[0]);
            } else {
                let new: Vec<u32> = who.into_iter().filter(|i| !self.chosen.contains(i)).collect();
                self.chosen.extend(new);
            }
        } else {
            self.chosen = who;
        }
        (self.lead, self.building, self.aim) = (0, false, None);
        if let Some(k) = self.kinds(w).first() {
            self.told.push(Told::Chose(k.0));
        }
    }
}

/// From the eye through a place on the screen.
pub fn ray(easel: &Easel, area: Vec2, p: Vec2) -> (Vec3, Vec3) {
    let t = (easel.fov * 0.5).tan();
    let ratio = area.x / area.y.max(1.0);
    let way = Vec3::new((p.x - 0.5) * 2.0 * t * ratio, (0.5 - p.y) * 2.0 * t, -1.0);
    (easel.eye.translation, (easel.eye.rotation * way).normalize())
}

/// Where the middle of somebody is, in the world as seen.
pub fn body_at(stage: &Stage, b: &Body, part: f32) -> Vec3 {
    let p = b.was.lerp(b.at, part);
    let mut at = stage.at(p);
    if b.flies() {
        at.y = at.y.max(1.0) + FLIGHT;
    } else if b.walks() {
        at.y += 0.7;
    }
    at + Vec3::Y * actors::tall(b.kind) * 0.4
}

#[allow(clippy::too_many_arguments)]
pub fn run(
    mut desk: ResMut<Desk>,
    mut r: ResMut<Round>,
    mut easel: ResMut<Easel>,
    mut stage: ResMut<Stage>,
    mut shell: ResMut<Shell>,
    hud: Res<Hud>,
    play: Res<Play>,
    menu: Res<Menu>,
    settings: Res<Settings>,
    room: Res<Room>,
    mouse: (Res<AccumulatedMouseMotion>, Res<AccumulatedMouseScroll>, Res<ButtonInput<MouseButton>>),
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window>,
    time: Res<Time>,
) {
    let d = &mut *desk;
    d.told.clear();
    if !room.playing() {
        d.round = 0;
        d.chosen.clear();
        d.aim = None;
        behind(d, &r, &mut easel, &mut stage, &settings, time.delta_secs().min(0.1));
        return;
    }
    let dt = time.delta_secs().min(0.1);
    d.clock += dt;
    let Some(w) = r.world.take() else { return };
    if stage.land.as_ref().is_none_or(|l| !std::sync::Arc::ptr_eq(l, &w.land)) {
        stage.land = Some(w.land.clone());
    }
    if d.round != r.no {
        let far = d.goal_far;
        *d = Desk { round: r.no, goal_far: far, far: far * 1.5, book: d.book, ..default() };
        let home = w.players.get(r.me.unwrap_or(0) as usize).map_or(Vec2::ZERO, |p| p.start);
        d.look_at(home);
    }
    remember(d, &r, &w, dt);
    // (Whoever only watches has no kinds to go through: it is the speed then.)
    if let Some(quick) = &mut r.watching && play.hit(NEXT) {
        *quick = match *quick { q if q < 1.0 => 1.0, q if q >= 8.0 => 0.5, q => q * 2.0 };
    }
    // Those who are gone are no longer chosen. (An egg becomes what hatches from it by itself.)
    let me = r.me;
    d.me = me;
    let team = r.eyes().map(|m| w.team(m));
    d.chosen.retain(|id| w.get(*id).is_some_and(|b| b.alive() && team.is_none_or(|t| w.sees(t, b))));
    for h in &mut d.herds {
        // (Whoever is on board still belongs to their group, and does when they come down.)
        for e in &r.events {
            if let Event::Down { was, id } = e {
                h.iter_mut().filter(|x| *x == was).for_each(|x| *x = *id);
            }
        }
        h.retain(|id| w.get(*id).is_some_and(Body::alive) || w.bodies.iter().any(|b| b.cargo.iter().any(|c| c.id == *id)));
    }
    r.world = Some(w);
    let busy = shell.busy();
    if r.me.is_none() && d.follow {
        follow(d, &r, dt);
    }
    let led = d.goal;
    look(d, &mut easel, &stage, &hud, &play, &menu, &settings, &mouse, &windows, busy, dt);
    // (Whoever moves the view wants it for themselves.)
    if d.goal.distance(led) > 0.01 {
        d.follow = false;
    }
    if let Some(rail) = &mut d.rail {
        rail.gone += dt;
        let v = rail.now();
        (d.focus, d.far) = (v.at, v.far);
        (d.goal, d.goal_far) = (v.at, v.far);
        easel.eye = v.eye(stage.at(v.at).y);
    }
    let Some(w) = r.world.take() else { return };
    feel(d, &w, team, &stage, &hud, &easel, r.part);
    d.card = if me.is_none() { onlooker(&w, d, &r) } else { card(&w, d, me) };
    r.world = Some(w);
    if busy {
        (d.boxed, d.line) = (None, None);
        return;
    }
    hands(d, &mut r, &mut shell, &stage, &hud, &easel, &play, &menu, &keys, dt);
    d.caught = match (d.boxed, r.world.as_deref()) {
        (Some(from), Some(w)) if !tiny(d, &hud, from) => caught(d, w, &stage, &hud, &easel, from, me, r.part),
        _ => Vec::new(),
    };
}

/// What is under the pointer.
fn feel(d: &mut Desk, w: &Battle, team: Option<u8>, stage: &Stage, hud: &Hud, easel: &Easel, part: f32) {
    d.under = panel::under(hud, d, w, d.pointer * hud.area);
    let (eye, way) = ray(easel, hud.area, d.pointer);
    d.on_ground = stage.hit(eye, way).clamp(Vec2::ONE, Vec2::new(w.lay.wide as f32 - 1.0, w.lay.tall as f32 - 1.0));
    d.over = if d.under.is_some() || d.bare { None } else { nearest(w, stage, hud, easel, d.pointer, team, part) };
}

/// Seconds the view stays at one fight before it may leave for a bigger one.
const FIGHT_STAY: f32 = 4.0;

/// The view goes to where most is being lost, as somebody who tells of a game would show it.
fn follow(d: &mut Desk, r: &Round, dt: f32) {
    let Some(w) = r.world.as_deref() else { return };
    d.stay -= dt;
    if d.stay > 0.0 {
        return;
    }
    // (Lately: within two seconds.)
    let lately = |b: &&Body| b.hurt > 0 && w.tick.saturating_sub(b.hurt) < TICKS * 2 && b.alive() && b.owner != NOBODY;
    let hot: Vec<(Vec2, f32)> = w.bodies.iter().filter(lately).map(|b| (b.at, b.kind.def().worth().max(20.0))).collect();
    let heat = |p: Vec2| hot.iter().filter(|h| h.0.distance(p) < 9.0).map(|h| h.1).sum::<f32>();
    let best = hot.iter().step_by(1 + hot.len() / 40).map(|h| (h.0, heat(h.0))).max_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((_, worth)) = best {
        // The middle of it, not its edge.
        let p = best.map_or(d.goal, |b| b.0);
        let near: Vec<&(Vec2, f32)> = hot.iter().filter(|h| h.0.distance(p) < 9.0).collect();
        let mid = near.iter().map(|h| h.0 * h.1).sum::<Vec2>() / worth.max(1.0);
        d.stay = if mid.distance(d.goal) < 10.0 { 0.5 } else { FIGHT_STAY };
        d.goal = mid;
        return;
    }
    // Nothing is fought over: the largest army on its way, then the bases in turn.
    d.stay = FIGHT_STAY * 1.5;
    let army: Vec<Vec2> = w.bodies.iter().filter(|b| b.alive() && b.kind.is_army() && b.at.distance_squared(b.was) > 0.0004).map(|b| b.at).collect();
    let crowd = army.iter().step_by(1 + army.len() / 40).map(|p| (*p, army.iter().filter(|q| q.distance(*p) < 8.0).count())).max_by_key(|c| c.1).filter(|c| c.1 >= 4);
    let homes: Vec<Vec2> = w.bodies.iter().filter(|b| b.alive() && b.kind.is_hq()).map(|b| b.at).collect();
    if let Some((p, _)) = crowd {
        d.goal = p;
    } else if !homes.is_empty() {
        d.goal = homes[(d.clock / d.stay) as usize % homes.len()];
    }
}

/// The order card of somebody who looks on.
fn onlooker(w: &Battle, d: &Desk, r: &Round) -> [Option<Slot>; PLACES] {
    let mut out: [Option<Slot>; PLACES] = Default::default();
    out[0] = Some(Slot { on: r.through.is_none(), ..plain(Press::Eyes(None), "ALL EYES", "EVERYTHING ON THE FIELD, WITHOUT ANY FOG") });
    let on = (0..crate::world::WILD).filter(|i| w.players.get(*i as usize).is_some_and(|p| p.people.is_some()));
    // (Four beside the first place, the last two at the end.)
    for (i, o) in on.enumerate().take(6) {
        out[if i < 4 { i + 1 } else { i + 7 }] = Some(Slot { on: r.through == Some(o), ..plain(Press::Eyes(Some(o)), &r.name(o), "THE FIELD AS THIS PLAYER SEES IT") });
    }
    for (i, b) in Book::ALL.into_iter().enumerate() {
        let about = match b {
            Book::Armies => "WHO FIGHTS FOR WHOM, AND HOW MANY",
            Book::Works => "WHAT IS BEING MADE, BUILT AND LEARNED, AND HOW FAR IT IS",
            Book::Lost => "WHAT EVERYONE HAS LOST SO FAR",
            Book::Learned => "WHAT EVERYONE KNOWS BY NOW",
            Book::Shut => "ONLY THE LINE FOR EACH PLAYER",
        };
        out[i + 5] = Some(Slot { on: d.book == b, ..plain(Press::Book(b), b.name(), about) });
    }
    out[10] = Some(Slot { on: d.follow, ..plain(Press::Follow, "FOLLOW", "THE VIEW GOES WHERE THE FIGHTING IS. IT STOPS WHEN YOU MOVE IT YOURSELF") });
    out
}

/// Behind the menus the view wanders to wherever something goes on.
fn behind(d: &mut Desk, r: &Round, easel: &mut Easel, stage: &mut Stage, settings: &Settings, dt: f32) {
    let Some(w) = r.world.as_deref() else { return };
    if stage.land.as_ref().is_none_or(|l| !std::sync::Arc::ptr_eq(l, &w.land)) {
        stage.land = Some(w.land.clone());
        d.focus = w.players[0].start;
        d.goal = d.focus;
    }
    d.clock += dt;
    d.walk -= dt;
    for e in &r.events {
        if let Event::Fired { to, .. } = e && d.walk <= 0.0 {
            d.goal = *to;
            d.walk = 7.0;
        }
    }
    d.focus += (d.goal - d.focus) * (dt * 0.7).min(1.0);
    d.far = 30.0;
    let turn = (d.clock * 0.05).sin() * 0.5;
    let mid = Vec3::new(d.focus.x, 2.0, d.focus.y);
    easel.eye = Transform::from_translation(mid + Quat::from_rotation_y(turn) * Vec3::new(0.0, 0.62, 0.78) * d.far).looking_at(mid + Quat::from_rotation_y(turn) * Vec3::X * -5.0, Vec3::Y);
    easel.wider = WIDE - settings.get("fov");
}

/// Moves the view and the pointer.
#[allow(clippy::too_many_arguments)]
pub fn look(d: &mut Desk, easel: &mut Easel, stage: &Stage, hud: &Hud, play: &Play, menu: &Menu, settings: &Settings, mouse: &(Res<AccumulatedMouseMotion>, Res<AccumulatedMouseScroll>, Res<ButtonInput<MouseButton>>), windows: &Query<&Window>, busy: bool, dt: f32) {
    let pad = menu.device.is_pad();
    let pace = settings.get("pan") * d.far * 0.95;
    let mut go = Vec2::ZERO;
    if !busy {
        if pad {
            let groups = play.held(GROUPS);
            if !d.in_card && !groups {
                // Slower over somebody, so that they are easy to hit.
                let slow = if d.over.is_some() || matches!(d.under, Some(Under::Place(_) | Under::One(_))) { 1.0 - settings.get("aim_help") * 0.6 } else { 1.0 };
                let s = play.sticks[0];
                let quick = s * s.length().max(0.25) * 1.15 * settings.get("hand") * slow * dt;
                let p = d.pointer + Vec2::new(quick.x, -quick.y * hud.area.x / hud.area.y.max(1.0));
                // Pushed against the edge it takes the view along.
                let over = p - p.clamp(Vec2::splat(0.01), Vec2::splat(0.99));
                go += Vec2::new(over.x, over.y).signum() * Vec2::new((over.x != 0.0) as u8 as f32, (over.y != 0.0) as u8 as f32) * 0.8;
                d.pointer = p.clamp(Vec2::splat(0.01), Vec2::splat(0.99));
            }
            let s = play.sticks[1];
            if groups {
                d.goal_far *= 1.0 - s.y * dt * 1.6;
            } else {
                go += Vec2::new(s.x, -s.y) * 1.15;
            }
        } else {
            if let Some((win, at)) = windows.single().ok().and_then(|w| Some((w, w.cursor_position()?))) {
                d.pointer = at / Vec2::new(win.width(), win.height()).max(Vec2::ONE);
                if settings.on("edges") && win.focused && d.boxed.is_none() {
                    let (px, size) = (at, Vec2::new(win.width(), win.height()));
                    let edge = 5.0;
                    go.x += (px.x > size.x - edge) as i32 as f32 - (px.x < edge) as i32 as f32;
                    go.y += (px.y > size.y - edge) as i32 as f32 - (px.y < edge) as i32 as f32;
                }
            }
            go += Vec2::new(play.step.x, -play.step.y);
            if mouse.2.pressed(MouseButton::Middle) {
                let k = d.far * (easel.fov * 0.5).tan() * 2.0 / hud.area.y.max(1.0);
                d.goal -= mouse.0.delta * k * Vec2::new(1.0, 1.2);
                d.focus = d.goal;
            }
            let turned = mouse.1.delta.y;
            if turned != 0.0 {
                // Towards what is under the pointer, away from the middle.
                let new = (d.goal_far * (1.0 - turned.clamp(-3.0, 3.0) * 0.11)).clamp(NEAREST, FARTHEST);
                if new < d.goal_far && d.under.is_none() {
                    d.goal += (d.on_ground - d.goal) * (1.0 - new / d.goal_far);
                }
                d.goal_far = new;
            }
        }
    }
    // Quick to go, but not at once at full speed: small taps are small steps.
    d.walk = if go == Vec2::ZERO { 0.0 } else { (d.walk + dt * 5.0).min(1.0) };
    d.goal += go.clamp_length_max(1.3) * pace * (0.45 + 0.55 * d.walk) * dt;
    d.goal = d.goal.clamp(Vec2::splat(2.0), Vec2::new(stage.lay.wide.max(8) as f32 - 2.0, stage.lay.tall.max(8) as f32 - 2.0));
    d.goal_far = d.goal_far.clamp(NEAREST, FARTHEST);
    d.aspect = easel.aspect;
    d.focus += (d.goal - d.focus) * (dt * 18.0).min(1.0);
    d.far += (d.goal_far - d.far) * (dt * 9.0).min(1.0);
    easel.eye = eye(d);
    easel.wider = WIDE - settings.get("fov");
}

/// Where one looks from.
fn eye(d: &Desk) -> Transform {
    let tilt = pitch(d.far);
    let mid = Vec3::new(d.focus.x, 3.0, d.focus.y);
    Transform::from_translation(mid + Vec3::new(0.0, tilt.sin(), tilt.cos()) * d.far).looking_at(mid, Vec3::Y)
}

/// Trouble and pings, as they are told.
fn remember(d: &mut Desk, r: &Round, w: &Battle, dt: f32) {
    for e in &r.events {
        match e {
            Event::Attacked { player, at, .. } if Some(*player) == r.me => {
                d.alarms.retain(|a| a.0.distance(*at) > 12.0);
                d.alarms.insert(0, (*at, 0.0));
                d.alarm = 0;
            }
            Event::Ping { player, at } if r.me.is_none_or(|m| w.team(m) == w.team(*player)) => {
                d.pings.push((*at, *player, 0.0));
                d.alarms.insert(0, (*at, 0.0));
                d.alarm = 0;
            }
            Event::Shown(at) => {
                d.goal = *at;
            }
            _ => {}
        }
    }
    d.alarms.iter_mut().for_each(|a| a.1 += dt);
    d.alarms.retain(|a| a.1 < 60.0);
    d.alarms.truncate(6);
    d.pings.iter_mut().for_each(|p| p.2 += dt);
    d.pings.retain(|p| p.2 < 4.0);
    d.marks.iter_mut().for_each(|m| m.2 -= dt);
    d.marks.retain(|m| m.2 > 0.0);
    d.prey = d.prey.map(|p| (p.0, p.1 - dt)).filter(|p| p.1 > 0.0);
    d.flash.iter_mut().for_each(|f| *f = (*f - dt * 5.0).max(0.0));
}

/// Whoever is under the pointer: those above others first.
fn nearest(w: &Battle, stage: &Stage, hud: &Hud, easel: &Easel, pointer: Vec2, team: Option<u8>, part: f32) -> Option<u32> {
    let at = pointer * hud.area;
    let mut best: Option<(f32, u32)> = None;
    for b in w.bodies.iter().filter(|b| b.alive() && team.is_none_or(|t| w.shows(t, b))) {
        // (A vent that is built on lies under the building: one means the building.)
        if b.kind == Kind::Vent && w.bodies.iter().any(|o| o.kind.is_tap() && o.at == b.at && o.alive() && team.is_none_or(|t| w.shows(t, o))) {
            continue;
        }
        let mid = body_at(stage, b, part);
        let Some(p) = hud.find(&easel.eye, easel.fov, mid) else { continue };
        let Some(q) = hud.find(&easel.eye, easel.fov, mid + easel.eye.rotation * Vec3::X * b.radius().max(0.35)) else { continue };
        // (Who walks is hard to hit: next to them is close enough.)
        let slack = if !b.kind.is_unit() { 4.0 } else if b.at == b.was { 7.0 } else { 13.0 } * hud.grown().max(1.0);
        let r = (q.x - p.x).abs() * hud.area.x * if b.kind.is_building() { 0.95 } else { 1.25 } + slack;
        let far = (p * hud.area).distance(at);
        if far < r {
            let score = far / r + if b.kind.is_building() || b.kind.is_land() { 1.0 } else { 0.0 } - if b.flies() { 0.3 } else { 0.0 };
            if best.is_none_or(|x| score < x.0) {
                best = Some((score, b.id));
            }
        }
    }
    best.map(|b| b.1)
}

/// Those the box touches, on the screen.
fn inside(w: &Battle, stage: &Stage, hud: &Hud, easel: &Easel, a: Vec2, b: Vec2, part: f32) -> Vec<u32> {
    let (lo, hi) = (a.min(b), a.max(b));
    w.bodies.iter().filter(|b| b.alive() && !b.kind.is_land() && !b.kind.is_pod()).filter(|b| {
        let mid = body_at(stage, b, part);
        let (Some(p), Some(q)) = (hud.find(&easel.eye, easel.fov, mid), hud.find(&easel.eye, easel.fov, mid + easel.eye.rotation * Vec3::X * b.radius() * 0.6)) else { return false };
        let r = (q.x - p.x).abs() * Vec2::new(1.0, hud.area.x / hud.area.y.max(1.0));
        (p + r).cmpge(lo).all() && (p - r).cmple(hi).all()
    }).map(|b| b.id).collect()
}

fn mine(w: &Battle, me: Option<u8>, b: &Body) -> bool {
    me.is_none_or(|m| w.commands(m, b.owner)) && b.owner != NOBODY
}

#[allow(clippy::too_many_arguments)]
fn hands(d: &mut Desk, r: &mut Round, shell: &mut Shell, stage: &Stage, hud: &Hud, easel: &Easel, play: &Play, menu: &Menu, keys: &ButtonInput<KeyCode>, dt: f32) {
    let Some(w) = r.world.take() else { return };
    let (me, pad, part) = (r.me, menu.device.is_pad(), r.part);
    let queue = play.held(QUEUE);
    let mut todo: Vec<Press> = Vec::new();
    // ---- The pad's two shifts: the card, and groups --------------------------------------------
    let card = pad && play.held(CARD);
    if card && !d.in_card {
        d.mark = d.card.iter().position(Option::is_some).unwrap_or(0);
        d.walk = 0.0;
    }
    if d.in_card && !card {
        d.in_card = false;
    }
    d.in_card = card;
    if d.in_card {
        let nav = menu.nav;
        let (x, y) = (nav.right as i32 - nav.left as i32, nav.down as i32 - nav.up as i32);
        if x != 0 || y != 0 {
            let (cx, cy) = ((d.mark as i32 % 5 + x).rem_euclid(5), (d.mark as i32 / 5 + y).rem_euclid(3));
            d.mark = (cy * 5 + cx) as usize;
        }
        if play.hit(CHOOSE) {
            press(d, d.mark, &mut todo);
        }
        if play.hit(CANCEL) {
            cancel(d, r, &w, shell, false);
        }
    } else if pad && play.held(GROUPS) {
        d.grouping = true;
        for (n, b) in GROUP_KEYS.into_iter().enumerate() {
            if play.held(b) {
                d.held[n] += dt;
                if d.held[n] > KEEP && d.held[n] - dt <= KEEP {
                    d.herds[n] = if queue { [d.herds[n].clone(), d.chosen.clone()].concat() } else { d.chosen.clone() };
                    d.told.push(Told::Press);
                }
            } else {
                if d.held[n] > 0.0 && d.held[n] <= KEEP {
                    recall(d, &w, n);
                }
                d.held[n] = 0.0;
            }
        }
    } else {
        d.grouping = false;
        d.held = [0.0; HERDS];
        if !pad {
            let set = play.held(GROUPS) || keys.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight]);
            for n in 0..HERDS {
                if play.hit(group(n as u8)) {
                    if set {
                        d.herds[n] = d.chosen.clone();
                        d.told.push(Told::Press);
                    } else if queue {
                        let more: Vec<u32> = d.chosen.iter().copied().filter(|c| !d.herds[n].contains(c)).collect();
                        d.herds[n].extend(more);
                        d.told.push(Told::Press);
                    } else {
                        recall(d, &w, n);
                    }
                }
            }
            for i in 0..PLACES {
                if play.hit(slot(i as u8)) && !play.held(GROUPS) {
                    press(d, i, &mut todo);
                }
            }
        }
        if play.hit(CANCEL) {
            cancel(d, r, &w, shell, !pad);
        }
        shortcuts(d, &w, me, play);
        if play.hit(PING) {
            d.aim = Some(Aiming::Ping);
        }
        if play.hit(CHARGE) && !d.chosen.is_empty() && d.under.is_none() {
            let want = target(&w, me, d.over).map_or(Want::Fight(d.on_ground), Want::Strike);
            let at = d.on_ground;
            d.mark(at, BAD);
            give(d, r, &w, want, queue);
        }
        pointer(d, r, &w, stage, hud, easel, play, me, part, queue, &mut todo);
    }
    for p in todo {
        carry_out(d, r, &w, p, queue);
    }
    r.world = Some(w);
}

/// How long it is shown who was told to be struck, and by whom.
const PREY_SECONDS: f32 = 0.9;

/// Tells those chosen, and the ear what kind of answer to give.
fn give(d: &mut Desk, r: &mut Round, w: &Battle, want: Want, queue: bool) {
    if d.chosen.is_empty() {
        return;
    }
    let kind = d.kinds(w).get(d.lead).map_or(Kind::Pike, |k| k.0);
    d.told.push(if matches!(want, Want::Fight(_) | Want::Strike(_) | Want::Line(_, _, true)) { Told::Fight(kind) } else { Told::Go(kind) });
    if let Want::Strike(id) | Want::Smart(id) = want && target(w, d.me, Some(id)).is_some() {
        d.prey = Some((id, PREY_SECONDS));
    }
    r.say(Cmd::Order { units: d.chosen.clone(), want, queue });
}

fn recall(d: &mut Desk, w: &Battle, n: usize) {
    if d.herds[n].is_empty() {
        return;
    }
    let again = d.tapped.1 == n as u8 && d.clock - d.tapped.0 < DOUBLE;
    d.tapped = (d.clock, n as u8);
    let who = d.herds[n].clone();
    if again {
        let all: Vec<Vec2> = who.iter().filter_map(|i| w.get(*i)).map(|b| b.at).collect();
        // Where most of them are.
        if let Some(p) = all.iter().max_by_key(|p| all.iter().filter(|q| q.distance(**p) < 8.0).count()) {
            d.look_at(*p);
        }
    } else {
        d.choose(w, who, false);
    }
}

fn shortcuts(d: &mut Desk, w: &Battle, me: Option<u8>, play: &Play) {
    let Some(m) = me else { return };
    if play.hit(ARMY) {
        let who: Vec<u32> = w.mine(m).filter(|b| b.done() && b.kind.is_army()).map(|b| b.id).collect();
        let again = who == d.chosen && !who.is_empty();
        if again && let Some(b) = who.iter().filter_map(|i| w.get(*i)).max_by_key(|b| who.iter().filter_map(|i| w.get(*i)).filter(|o| o.at.distance(b.at) < 8.0).count()) {
            d.look_at(b.at);
        }
        d.choose(w, who, false);
    }
    if play.hit(WORKER) {
        let idle: Vec<&Body> = w.mine(m).filter(|b| b.kind.is_worker() && b.idle()).collect();
        if idle.is_empty() {
            // Nobody idle: then one from the ore, empty-handed and near to where one looks.
            let near = |b: &&Body| b.at.distance_squared(d.focus) + if b.load > 0 { 60.0 } else { 0.0 } + if d.chosen.contains(&b.id) { 900.0 } else { 0.0 };
            let one = w.mine(m).filter(|b| b.kind.is_worker() && matches!(b.orders.front(), Some(Order::Gather(_)))).min_by(|a, b| near(a).total_cmp(&near(b))).map(|b| b.id);
            match one {
                Some(id) => d.choose(w, vec![id], false),
                None => d.told.push(Told::No),
            }
        } else if play.held(QUEUE) {
            d.choose(w, idle.iter().map(|b| b.id).collect(), false);
        } else {
            d.idle = (d.idle + 1) % idle.len();
            let b = idle[d.idle];
            d.look_at(b.at);
            d.choose(w, vec![b.id], false);
        }
    }
    if play.hit(NEXT) {
        let n = d.kinds(w).len().max(1);
        d.lead = (d.lead + if play.held(QUEUE) { n - 1 } else { 1 }) % n;
        d.building = false;
        d.told.push(Told::Press);
    }
    if play.hit(BASE) {
        let all: Vec<&Body> = w.mine(m).filter(|b| b.kind.is_hq()).collect();
        if !all.is_empty() {
            d.base = (d.base + 1) % all.len();
            let b = all[d.base];
            d.look_at(b.at);
            d.choose(w, vec![b.id], false);
        }
    }
    if play.hit(ALARM) && !d.alarms.is_empty() {
        d.look_at(d.alarms[d.alarm % d.alarms.len()].0);
        d.alarm += 1;
    }
}

/// Somebody who can be struck there.
fn target(w: &Battle, me: Option<u8>, over: Option<u32>) -> Option<u32> {
    let b = w.get(over?)?;
    (b.owner != NOBODY && me.is_some_and(|m| w.hostile(m, b.owner))).then_some(b.id)
}

fn press(d: &mut Desk, i: usize, todo: &mut Vec<Press>) {
    let Some(s) = &d.card[i] else { return };
    d.flash[i] = 1.0;
    if s.locked.is_some() {
        d.told.push(Told::No);
        return;
    }
    d.told.push(Told::Press);
    todo.push(s.press.clone());
}

fn cancel(d: &mut Desk, r: &mut Round, w: &Battle, shell: &mut Shell, menu: bool) {
    if d.aim.take().is_some() || std::mem::take(&mut d.building) || d.boxed.take().is_some() {
        d.told.push(Told::Press);
        return;
    }
    // The last thing ordered in what is chosen.
    let last = d.kinds(w).get(d.lead).and_then(|k| k.1.iter().filter(|b| !b.queue.is_empty()).max_by_key(|b| b.queue.len()).map(|b| (b.id, b.queue.len() as u8 - 1)));
    if let Some((id, job)) = last {
        r.say(Cmd::Cancel { id, job: Some(job) });
        d.told.push(Told::Press);
    } else if menu {
        shell.go(Page::Pause);
    } else {
        d.chosen.clear();
    }
}

fn carry_out(d: &mut Desk, r: &mut Round, w: &Battle, p: Press, queue: bool) {
    let lead: Vec<u32> = d.kinds(w).get(d.lead).map_or_else(Vec::new, |k| k.1.iter().map(|b| b.id).collect());
    match p {
        Press::Aim(a) => d.aim = Some(a),
        Press::Tell(want) => give(d, r, w, want, queue),
        // (Everyone chosen who can, not only the kind on the card.)
        Press::Cast(skill) => r.say(Cmd::Cast { units: d.chosen.clone(), skill, at: Vec2::ZERO, who: 0, queue }),
        Press::Make(kind) if d.kinds(w).get(d.lead).is_some_and(|k| k.0 == Kind::Gate) => d.aim = Some(Aiming::Project(kind)),
        Press::Make(kind) => {
            for _ in 0..if queue && lead.len() < 2 { 5 } else { 1 } {
                r.say(Cmd::Make { from: lead.clone(), kind });
            }
        }
        Press::Learn(study) => r.say(Cmd::Learn { from: lead, study }),
        Press::Pages(on) => d.building = on,
        Press::Undo(id) => r.say(Cmd::Cancel { id, job: None }),
        Press::Eyes(who) => r.through = who,
        Press::Follow => (d.follow, d.stay) = (!d.follow, 0.0),
        Press::Book(b) => d.book = b,
    }
}

/// The tile a building would be set on, with the pointer in its middle.
pub fn site(kind: Kind, w: &Battle, at: Vec2) -> Spot {
    let size = kind.def().size as f32;
    if kind.is_tap() && let Some(v) = w.bodies.iter().filter(|b| b.kind == Kind::Vent).min_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at))).filter(|v| v.at.distance(at) < 3.0) {
        return (v.at.x as u16, v.at.y as u16);
    }
    let from = (at - size * 0.5).round().max(Vec2::ZERO);
    let mid = from + (size / 2.0).floor();
    (mid.x as u16, mid.y as u16)
}

/// Where it is really set: the place under the pointer if it can stand there, or else the nearest
/// one that will do; a headquarters where the ore is best reached from.
pub fn settled(kind: Kind, w: &Battle, me: u8, at: Vec2) -> Spot {
    /// Tiles from the pointer within which a base finds its best place by itself.
    const BASE_PULL: f32 = 3.0;
    let spot = site(kind, w, at);
    if kind.is_hq() && let Some(best) = w.sites.iter().copied().filter(|s| heart(*s, kind.def().size).distance(at) < BASE_PULL && w.obstacle(me, kind, *s).is_none()).min_by(|a, b| heart(*a, kind.def().size).distance(at).total_cmp(&heart(*b, kind.def().size).distance(at))) {
        return best;
    }
    if kind.is_tap() || w.obstacle(me, kind, spot).is_none() {
        return spot;
    }
    crate::world::beside(spot).find(|s| w.obstacle(me, kind, *s).is_none()).unwrap_or(spot)
}

/// The mouse, or the pad's own pointer: choosing, and telling where.
#[allow(clippy::too_many_arguments)]
fn pointer(d: &mut Desk, r: &mut Round, w: &Battle, stage: &Stage, hud: &Hud, easel: &Easel, play: &Play, me: Option<u8>, part: f32, queue: bool, todo: &mut Vec<Press>) {
    let on_map = if let Some(Under::Map(p)) = d.under { Some(p) } else { None };
    let ground = on_map.unwrap_or(d.on_ground);
    d.forced = play.held(GROUPS);
    if play.hit(CHOOSE) {
        match (d.aim, d.under.clone()) {
            (Some(a), None | Some(Under::Map(_))) if !(a == Aiming::Fight && on_map.is_none()) => aimed(d, r, w, a, ground, me, queue),
            // (An attack can also be drawn as a line: told when the button is let go.)
            (Some(Aiming::Fight), None) => (d.line, d.line_far, d.line_from) = (Some(ground), false, d.pointer),
            (_, Some(Under::Place(i))) => press(d, i, todo),
            (_, Some(Under::One(id))) => {
                if queue {
                    d.chosen.retain(|c| *c != id);
                } else if play.held(GROUPS) {
                    let kind = w.get(id).map(|b| b.kind);
                    d.chosen.retain(|c| w.get(*c).map(|b| b.kind) == kind);
                    d.lead = 0;
                } else {
                    d.choose(w, vec![id], false);
                }
            }
            (_, Some(Under::Kind(n))) => (d.lead, d.building) = (n, false),
            (_, Some(Under::Job(id, n))) => {
                r.say(Cmd::Cancel { id, job: Some(n) });
                d.told.push(Told::Press);
            }
            (_, Some(Under::Herd(n))) => recall(d, w, n),
            (_, Some(Under::Idle)) => {
                let mut p = Play::default();
                p.press(WORKER);
                shortcuts(d, w, me, &p);
            }
            (_, Some(Under::Army)) => {
                let mut p = Play::default();
                p.press(ARMY);
                shortcuts(d, w, me, &p);
            }
            (None, None) => d.boxed = Some(d.pointer),
            _ => {}
        }
    }
    // The view follows the pointer over the small map while the button is down.
    if play.held(CHOOSE) && let Some(p) = on_map && d.aim.is_none() && d.boxed.is_none() {
        d.look_at(p);
    }
    if play.off(CHOOSE) {
        if let Some(from) = d.boxed.take() {
            release(d, w, stage, hud, easel, from, me, part, play.held(GROUPS), queue);
        }
        if let Some(from) = d.line.take().filter(|_| d.aim == Some(Aiming::Fight)) {
            if d.line_far && from.distance(d.on_ground) > LINE_TILES && d.chosen.len() > 1 {
                give(d, r, w, Want::Line(from, d.on_ground, true), queue);
                d.aim = if queue { d.aim } else { None };
            } else {
                aimed(d, r, w, Aiming::Fight, from, me, queue);
            }
        }
    }
    // ---- The other button -----------------------------------------------------------------------
    if play.hit(ACT) {
        if d.aim.take().is_some() {
            d.told.push(Told::Press);
            return;
        }
        if d.boxed.take().is_some() || d.chosen.is_empty() || matches!(&d.under, Some(u) if !matches!(u, Under::Map(_))) {
            return;
        }
        smart(d, r, w, ground, on_map.is_some(), me, queue, false);
        // (Who is sent to somebody or something is not lined up beside it because the hand moved.)
        d.line_on = d.over.filter(|i| !d.chosen.contains(i));
        if on_map.is_none() {
            (d.line, d.line_far, d.line_from) = (Some(ground), false, d.pointer);
        }
    }
    if let Some(from) = d.line {
        // (By how far the hand went, too: the ground also moves under it when the view does.)
        let drawn = ((d.pointer - d.line_from) * hud.area).length() > LINE_DRAWN;
        d.line_far |= drawn && from.distance(d.on_ground) > LINE_TILES && (d.line_on.is_none() || d.aim == Some(Aiming::Fight));
        if play.off(ACT) {
            d.line = None;
            if d.line_far && d.chosen.len() > 1 && from.distance(d.on_ground) > LINE_TILES * 0.7 {
                let to = d.on_ground;
                give(d, r, w, Want::Line(from, to, play.held(GROUPS)), queue);
                d.mark(from, GO);
                d.mark(to, GO);
            } else if queue {
                // (What was pointed at when the button went down.)
                d.over = d.line_on.filter(|i| w.get(*i).is_some_and(Body::alive));
                smart(d, r, w, from, false, me, true, true);
            }
        }
    }
}

/// The right thing for what is there. With the queue held it waits for the button to come up,
/// since it might still become a line.
#[allow(clippy::too_many_arguments)]
fn smart(d: &mut Desk, r: &mut Round, w: &Battle, at: Vec2, map: bool, me: Option<u8>, queue: bool, late: bool) {
    if queue && !late && !map {
        return;
    }
    let house = d.chosen.iter().filter_map(|i| w.get(*i)).all(|b| (b.kind.is_building() && !b.walks()) || b.kind.is_pod());
    let over = if map { None } else { d.over };
    if house {
        let from = d.chosen.clone();
        r.say(Cmd::Rally { from, at, on: over.unwrap_or(0), queue });
        d.mark(at, Vec3::new(1.0, 0.85, 0.3));
        d.told.push(Told::Placed);
        return;
    }
    let foe = target(w, me, over);
    match over {
        Some(id) if !d.chosen.contains(&id) || d.chosen.len() == 1 => {
            let b = w.get(id);
            let p = b.map_or(at, |b| b.at);
            d.marks.push((p, if foe.is_some() { BAD } else { GO }, 0.45, true));
            give(d, r, w, Want::Smart(id), queue);
            if foe.is_some() && let Some(Told::Go(k)) = d.told.last().copied() {
                d.told.pop();
                d.told.push(Told::Fight(k));
            }
        }
        _ => {
            // Buildings that were seen there once are walked to and struck.
            d.mark(at, GO);
            give(d, r, w, Want::Move(at), queue);
        }
    }
}

fn aimed(d: &mut Desk, r: &mut Round, w: &Battle, a: Aiming, at: Vec2, me: Option<u8>, queue: bool) {
    let over = if matches!(d.under, Some(Under::Map(_))) { None } else { d.over };
    let mut keep = queue;
    match a {
        Aiming::Fight => {
            let want = match over.and_then(|i| w.get(i)) {
                // (Friends only with Ctrl held: beside one's own people a click is meant for the place.)
                Some(b) if b.owner != NOBODY && !d.chosen.contains(&b.id) && (d.forced || target(w, me, Some(b.id)).is_some()) => Want::Strike(b.id),
                _ => Want::Fight(at),
            };
            d.mark(at, BAD);
            give(d, r, w, want, queue);
        }
        Aiming::Walk => {
            d.mark(at, GO);
            give(d, r, w, Want::Move(at), queue);
        }
        Aiming::Patrol => {
            d.mark(at, Vec3::new(0.4, 0.7, 1.0));
            give(d, r, w, Want::Patrol(at), queue);
        }
        Aiming::Cast(skill) => {
            let def = skill.def();
            let who = over.unwrap_or(0);
            if def.aim == Aim::Unit && who == 0 {
                d.told.push(Told::No);
                return;
            }
            d.mark(at, Vec3::new(0.8, 0.5, 1.0));
            d.told.push(Told::Placed);
            let at = if def.aim == Aim::Unit { w.get(who).map_or(at, |b| b.at) } else { at };
            r.say(Cmd::Cast { units: d.chosen.clone(), skill, at, who, queue });
        }
        Aiming::Build(kind) => {
            let owner = me.unwrap_or(0);
            let spot = settled(kind, w, owner, at);
            if w.obstacle(owner, kind, spot).is_some() {
                d.told.push(Told::No);
                keep = true;
            } else {
                d.told.push(Told::Placed);
                d.mark(heart(spot, kind.def().size), GOOD);
            }
            // (Told in any case: the battle answers why not.)
            r.say(Cmd::Build { units: d.chosen.clone(), kind, at: spot, queue });
            d.building = keep;
        }
        Aiming::Project(kind) => {
            r.say(Cmd::Project { kind, at });
            d.told.push(Told::Placed);
            // As long as there are gates ready, the next click sends the next.
            keep = true;
        }
        Aiming::Ping => {
            r.say(Cmd::Ping(at));
            keep = false;
        }
    }
    if !keep {
        d.aim = None;
    }
}

#[allow(clippy::too_many_arguments)]
fn release(d: &mut Desk, w: &Battle, stage: &Stage, hud: &Hud, easel: &Easel, from: Vec2, me: Option<u8>, part: f32, same: bool, more: bool) {
    if tiny(d, hud, from) {
        let Some(b) = d.over.and_then(|i| w.get(i)) else {
            if !more {
                d.chosen.clear();
                d.building = false;
            }
            return;
        };
        let again = d.clock - d.clicked.0 < DOUBLE && w.get(d.clicked.1).is_some_and(|c| c.kind == b.kind);
        d.clicked = (d.clock, b.id);
        if (again || same) && mine(w, me, b) {
            // Everyone like it in the picture.
            let all = inside(w, stage, hud, easel, Vec2::ZERO, Vec2::ONE, part).into_iter().filter(|i| w.get(*i).is_some_and(|o| o.kind == b.kind && o.owner == b.owner)).collect();
            d.choose(w, all, more);
        } else {
            d.choose(w, vec![b.id], more && mine(w, me, b));
        }
        return;
    }
    let who = caught(d, w, stage, hud, easel, from, me, part);
    if !who.is_empty() || !more {
        d.choose(w, who, more);
    }
}

/// A box so small that it was a click.
fn tiny(d: &Desk, hud: &Hud, from: Vec2) -> bool {
    ((d.pointer - from) * hud.area).length() < 7.0
}

/// Whoever a box from there to the pointer chooses: units, or buildings if there is nobody else.
#[allow(clippy::too_many_arguments)]
fn caught(d: &Desk, w: &Battle, stage: &Stage, hud: &Hud, easel: &Easel, from: Vec2, me: Option<u8>, part: f32) -> Vec<u32> {
    let all = inside(w, stage, hud, easel, from, d.pointer, part);
    let own: Vec<&Body> = all.iter().filter_map(|i| w.get(*i)).filter(|b| mine(w, me, b)).collect();
    let units: Vec<u32> = own.iter().filter(|b| !b.kind.is_building() || b.walks()).map(|b| b.id).collect();
    if units.is_empty() { own.iter().map(|b| b.id).collect() } else { units }
}

// ---- The card ------------------------------------------------------------------------------------

fn plain(press: Press, name: &str, about: &str) -> Slot {
    Slot { press, name: name.into(), about: about.into(), ore: 0, flux: 0, supply: 0, energy: 0.0, seconds: 0.0, icon: None, locked: None, poor: false, on: false }
}

/// What can be told to those the card is about.
pub fn card(w: &Battle, d: &Desk, me: Option<u8>) -> [Option<Slot>; PLACES] {
    let mut out: [Option<Slot>; PLACES] = Default::default();
    let kinds = d.kinds(w);
    let (Some((kind, all)), Some(me)) = (kinds.get(d.lead), me) else { return out };
    let def = kind.def();
    let Some(first) = all.first().filter(|b| w.commands(me, b.owner)) else { return out };
    let owner = first.owner;
    let p = &w.players[owner as usize];
    if !all.iter().any(|b| b.done()) {
        if kind.is_building() {
            out[14] = Some(plain(Press::Undo(first.id), "TEAR DOWN", "THREE QUARTERS OF WHAT IT COST COMES BACK"));
        }
        return out;
    }
    let missing = |k: Kind| k.def().needs.iter().filter(|n| !w.has(owner, **n)).map(|n| n.def().name).collect::<Vec<_>>().join(" AND ");
    let made = |k: Kind, press: Press| {
        let q = k.def();
        let (ore, flux) = w.cost(k);
        let lack = missing(k);
        Slot {
            ore,
            flux,
            supply: q.supply as u32 * q.brood as u32,
            seconds: q.seconds,
            icon: Some(k),
            locked: if !lack.is_empty() { Some(format!("NEEDS {lack}")) } else if !w.open_to(owner, k) { Some("NOT ON THIS MAP".into()) } else { None },
            poor: !w.can_pay(owner, (ore, flux)),
            on: matches!(d.aim, Some(Aiming::Build(a) | Aiming::Project(a)) if a == k),
            ..plain(press, q.name, q.about)
        }
    };
    if d.building && kind.is_worker() {
        for (i, k) in buildings(def.people).iter().enumerate().take(PLACES - 1) {
            out[i] = Some(made(*k, Press::Aim(Aiming::Build(*k))));
        }
        out[14] = Some(plain(Press::Pages(false), "BACK", ""));
        return out;
    }
    let skills = |out: &mut [Option<Slot>; PLACES], from: usize| {
        let mut i = from;
        for s in def.skills {
            let q = s.def();
            // Only what makes sense right now.
            let fits = match s {
                Skill::Settle => all.iter().any(|b| b.walks()),
                Skill::Uproot => all.iter().any(|b| !b.walks()),
                Skill::Unload => all.iter().any(|b| !b.cargo.is_empty()),
                _ => true,
            };
            if !fits {
                continue;
            }
            while i < PLACES && out[i].is_some() {
                i += 1;
            }
            if i >= PLACES {
                break;
            }
            let locked = if let Some(study) = q.needs.filter(|n| !p.knows(*n)) {
                Some(format!("LEARN {} FIRST", study.def().name))
            } else if *s == Skill::Dig && !w.may_dig(owner, *kind) {
                Some("LEARN BURROW FIRST".into())
            } else if q.energy > 0.0 && !all.iter().any(|b| b.energy >= q.energy) {
                Some(format!("NEEDS {:.0} ENERGY", q.energy))
            } else {
                None
            };
            let press = if q.aim == Aim::None { Press::Cast(*s) } else { Press::Aim(Aiming::Cast(*s)) };
            let on = d.aim == Some(Aiming::Cast(*s)) || *s == Skill::Dig && all.iter().any(|b| b.dug()) || *s == Skill::Redline && all.iter().any(|b| b.haste > 0);
            out[i] = Some(Slot { energy: q.energy, locked, on, ..plain(press, q.name, q.about) });
        }
    };
    if kind.is_building() && !first.walks() {
        for (i, k) in def.makes.iter().enumerate() {
            out[i] = Some(made(*k, Press::Make(*k)));
        }
        let row = def.makes.len().div_ceil(5) * 5;
        for (i, s) in def.studies.iter().enumerate() {
            let q = s.def();
            let level = p.level(*s);
            if level >= q.levels {
                continue;
            }
            let (ore, flux, seconds) = w.cost_of(owner, *s);
            let going = w.bodies.iter().any(|b| b.owner == owner && b.queue.iter().any(|j| j.task == crate::world::Task::Learn(*s)));
            let locked = if going { Some("BEING LEARNED".into()) } else { q.needs.filter(|n| !w.has(owner, *n)).map(|n| format!("NEEDS {}", n.def().name)) };
            let name = if q.levels > 1 { format!("{} {}", q.name, level + 1) } else { q.name.into() };
            out[(row + i).min(PLACES - 1)] = Some(Slot { ore, flux, seconds, locked, poor: !w.can_pay(owner, (ore, flux)), on: going, ..plain(Press::Learn(*s), &name, q.about) });
        }
        skills(&mut out, 10);
        return out;
    }
    skills(&mut out, 0);
    let aim = |a: Aiming, name: &str, about: &str| Some(Slot { on: d.aim == Some(a), ..plain(Press::Aim(a), name, about) });
    out[5] = aim(Aiming::Fight, "ATTACK", "GO THERE AND FIGHT WHATEVER IS ON THE WAY. DRAG TO DRAW A LINE");
    out[6] = Some(plain(Press::Tell(Want::Stop), "STOP", "FORGET ALL ORDERS"));
    out[7] = Some(Slot { on: all.iter().all(|b| matches!(b.orders.front(), Some(Order::Hold))), ..plain(Press::Tell(Want::Hold), "HOLD", "STAND STILL AND SHOOT WHAT COMES IN REACH") });
    out[8] = aim(Aiming::Patrol, "PATROL", "BACK AND FORTH BETWEEN HERE AND THERE");
    out[9] = aim(Aiming::Walk, "MOVE", "GO THERE AND LOOK NEITHER LEFT NOR RIGHT");
    for (i, k) in def.makes.iter().enumerate() {
        out[10 + i] = Some(made(*k, Press::Make(*k)));
    }
    if kind.is_worker() {
        out[14] = Some(plain(Press::Pages(true), "BUILD", "WHAT CAN BE PUT UP"));
    }
    out
}

// ---- What is drawn on the ground --------------------------------------------------------------------

/// Rings under those chosen, bars over those hurt, ghosts of what is about to be built.
#[allow(clippy::too_many_arguments)]
pub fn marks(d: Res<Desk>, r: Res<Round>, stage: Res<Stage>, mut easel: ResMut<Easel>, play: Res<Play>, settings: Res<Settings>, room: Res<Room>, time: Res<Time>, mut had: Local<bool>, mut bars: Local<HashMap<u32, Bar>>) {
    if !*had {
        *had = true;
        let mut bold = Sculpt::new();
        bold.plain().ring(Vec3::ZERO, Vec3::Y, 1.0, 0.06, Vec3::ONE);
        easel.shape("mark_bold", bold);
        let mut plate = Sculpt::new();
        plate.plain().rod(Vec3::NEG_Y * 0.01, Vec3::Y * 0.01, 1.0, 1.0, Vec3::ONE);
        easel.shape("mark_plate", plate);
        // Four corners around whoever is aimed at.
        let mut aimed = Sculpt::new();
        for i in 0..4 {
            let turn = Quat::from_rotation_y(i as f32 * TAU / 4.0);
            for (from, to) in [(Vec3::new(1.0, 0.0, 1.0), Vec3::new(0.45, 0.0, 1.0)), (Vec3::new(1.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 0.45))] {
                aimed.plain().rod(turn * from, turn * to, 0.07, 0.05, Vec3::ONE);
            }
        }
        easel.shape("mark_aimed", aimed);
        let mut s = Sculpt::new();
        s.plain().ring(Vec3::ZERO, Vec3::Y, 1.0, 0.035, Vec3::ONE);
        easel.shape("mark", s);
    }
    let Some(w) = r.world.as_deref().filter(|_| room.playing()) else { return };
    let team = r.eyes().map(|m| w.team(m));
    let rim = |easel: &mut Easel, at: Vec3, radius: f32, color: Vec3| easel.put_light("mark", Transform::from_translation(at + Vec3::Y * 0.09).with_scale(Vec3::new(radius, 1.0, radius)), Paint::Light(color));
    let face = easel.eye.rotation;
    let dt = time.delta_secs();
    let lead = d.kinds(w).get(d.lead).map(|k| k.0);
    let several = d.kinds(w).len() > 1;
    for b in w.bodies.iter().filter(|b| b.alive() && !b.kind.is_land() && b.at.distance_squared(d.focus) < (d.reach() + 3.0).powi(2)) {
        let chosen = d.chosen.contains(&b.id);
        let hover = d.over == Some(b.id) || d.caught.contains(&b.id);
        let full = w.full(b.kind).max(1.0);
        let hurt = b.hp < full - 0.5 || b.shield < b.kind.def().shield - 0.5;
        if !(chosen || hover || hurt || !b.done() || settings.on("bars")) || team.is_some_and(|t| !w.sees(t, b)) {
            continue;
        }
        let p = b.was.lerp(b.at, r.part);
        let ground = stage.at(p);
        let foe = r.me.is_some_and(|m| w.hostile(m, b.owner));
        let friend = r.me.is_some_and(|m| m != b.owner) && !foe;
        let color = if b.owner == NOBODY { Vec3::splat(0.7) } else if foe { BAD } else if friend { Vec3::new(1.0, 0.85, 0.3) } else { GOOD };
        if chosen || hover {
            let size = if b.kind.is_building() { b.size() as f32 * 0.66 } else { b.radius() * 1.3 + 0.1 };
            // Those the card is about shine brightest, so that it is clear who an ability comes from.
            let bright = if !chosen { 0.45 } else if several && lead == Some(b.kind) { 1.5 } else { 1.0 };
            if b.kind.is_building() || !chosen {
                rim(&mut easel, ground, size, color * bright);
            } else {
                let feet = if b.flies() { body_at(&stage, b, r.part) - Vec3::Y * 0.35 } else { ground + Vec3::Y * 0.09 };
                easel.put_light("mark_bold", Transform::from_translation(feet).with_scale(Vec3::new(size, 1.0, size)), Paint::Light(color * bright));
                easel.put_light("mark_plate", Transform::from_translation(feet - Vec3::Y * 0.03).with_scale(Vec3::new(size, 1.0, size)), Paint::Haze(color * 0.09 * bright));
            }
            if b.flies() {
                rim(&mut easel, ground, size * 0.5, color * 0.35);
                easel.beam(ground + Vec3::Y * 0.1, ground + Vec3::Y * (FLIGHT - 0.3), 0.014, Paint::Light(color * 0.35));
            }
        }
        if b.kind == Kind::Wreck || d.icons() && !chosen {
            continue;
        }
        // Bars that face the eye.
        let wide = if b.kind.is_building() { b.size() as f32 * 0.62 } else { (b.radius() * 1.9).max(0.7) };
        let mut at = body_at(&stage, b, r.part) + Vec3::Y * (actors::tall(b.kind) * 0.62 + 0.3);
        let thick = if chosen { 0.1 } else { 0.065 } * (d.far / USUAL).clamp(0.7, 1.4);
        let frame = if chosen { color * 0.55 } else { Vec3::splat(0.012) };
        let mut bar = |k: f32, was: f32, color: Vec3| {
            let k = k.clamp(0.0, 1.0);
            let side = face * Vec3::X;
            easel.put_light("cube", Transform::from_translation(at - face * Vec3::Z * 0.02).with_rotation(face).with_scale(Vec3::new(wide + 0.06, thick + 0.05, 0.01)), Paint::Light(frame));
            if chosen {
                easel.put_light("cube", Transform::from_translation(at - face * Vec3::Z * 0.01).with_rotation(face).with_scale(Vec3::new(wide, thick, 0.012)), Paint::Light(Vec3::splat(0.012)));
            }
            // What was just lost stays pale for a moment: that is who is being hit, and how hard.
            if was > k + 0.004 {
                easel.put_light("cube", Transform::from_translation(at + side * wide * ((k + was) * 0.5 - 0.5)).with_rotation(face).with_scale(Vec3::new(wide * (was - k), thick, 0.018)), Paint::Light(Vec3::new(1.5, 1.35, 1.1)));
            }
            easel.put_light("cube", Transform::from_translation(at - side * wide * (1.0 - k) * 0.5).with_rotation(face).with_scale(Vec3::new(wide * k, thick, 0.02)), Paint::Light(color));
            at += face * Vec3::Y * (thick + 0.045);
        };
        let k = b.hp / full;
        let whole = b.kind.def().shield.max(1.0);
        let old = bars.entry(b.id).or_insert(Bar { hp: k, shield: b.shield / whole, seen: 0.0 });
        old.follow(k, b.shield / whole, d.clock, dt);
        let (was, veiled) = (old.hp.min(1.0), old.shield.min(1.0));
        bar(k, was, if foe { Vec3::new(0.95, 0.22, 0.14) } else { Vec3::new(1.0 - (k - 0.4).clamp(0.0, 0.5) * 1.7, (0.2 + k).min(0.85), 0.16) } * 0.9);
        if b.kind.def().shield > 0.0 {
            bar(b.shield / whole, veiled, Vec3::new(0.25, 0.65, 1.0));
        }
        if !b.done() {
            bar(b.built, 0.0, Vec3::new(1.0, 0.8, 0.3));
        } else if chosen && b.kind.def().energy > 0.0 && !b.kind.is_building() {
            bar(b.energy / b.kind.def().energy, 0.0, Vec3::new(0.75, 0.4, 1.0));
        }
    }
    bars.retain(|_, b| b.seen + 2.0 > d.clock && b.seen <= d.clock);
    aims(&mut easel, &d, w, &stage, r.me, team, r.part, settings.on("aims"));
    for (at, color, left, on) in &d.marks {
        let k = left / 0.45;
        let p = stage.at(*at);
        rim(&mut easel, p, (0.25 + 0.75 * k) * if *on { 1.3 } else { 0.85 }, *color * (0.3 + k));
        rim(&mut easel, p, 0.12 + 0.35 * k, *color * (0.3 + k));
    }
    for (at, who, age) in &d.pings {
        let k = (age * 1.6).fract();
        rim(&mut easel, stage.at(*at), 0.4 + k * 3.2, r.color(*who) * (1.4 - k));
        easel.beam(stage.at(*at), stage.at(*at) + Vec3::Y * 7.0, 0.05, Paint::Light(r.color(*who) * (1.0 - age / 4.0)));
    }
    let chosen: Vec<&Body> = d.chosen.iter().filter_map(|i| w.get(*i)).filter(|b| r.me.is_none_or(|m| w.commands(m, b.owner))).collect();
    // Ways: rally points always, orders while more of them are being added.
    // (As easy to see from high above.)
    let thick = (d.far / USUAL).clamp(1.0, 3.0);
    for b in chosen.iter().take(24) {
        let mut from = b.at;
        for (to, _) in b.rally.iter().filter(|_| b.kind.is_building()) {
            let (to, c) = (*to, Vec3::new(1.0, 0.85, 0.3));
            easel.beam(stage.at(from) + Vec3::Y * 0.25, stage.at(to) + Vec3::Y * 0.25, 0.03 * thick, Paint::Light(c * 0.55));
            rim(&mut easel, stage.at(to), 0.4 * thick + (d.clock * 3.0).sin() * 0.05, c);
            // Sparks that run along it, the way they will go.
            let n = (from.distance(to) / 3.0).ceil().max(1.0);
            for i in 0..n as usize {
                let k = ((i as f32 + (d.clock * 0.9).fract()) / n).min(1.0);
                easel.put_light("ball", Transform::from_translation(stage.at(from.lerp(to, k)) + Vec3::Y * 0.28).with_scale(Vec3::splat(0.09 * thick)), Paint::Light(c * 1.3));
            }
            from = to;
        }
        if play.held(QUEUE) || b.orders.len() > 1 {
            let mut from = b.was.lerp(b.at, r.part);
            for o in b.orders.iter().take(12) {
                let (to, c) = match o {
                    Order::Move(p, _) => (*p, GO),
                    Order::Fight(p, _) => (*p, BAD),
                    Order::Patrol(p, _) => (*p, Vec3::new(0.4, 0.7, 1.0)),
                    Order::Build(k, s) => (heart(*s, k.def().size), Vec3::new(1.0, 0.8, 0.3)),
                    Order::Cast(_, p, 0) => (*p, Vec3::new(0.8, 0.5, 1.0)),
                    Order::Strike(i) => match w.get(*i) { Some(t) => (t.at, BAD), None => continue },
                    Order::Follow(i) | Order::Help(i) | Order::Board(i) | Order::Gather(i) => match w.get(*i) { Some(t) => (t.at, GO), None => continue },
                    _ => continue,
                };
                easel.beam(stage.at(from) + Vec3::Y * 0.2, stage.at(to) + Vec3::Y * 0.2, 0.035 * thick, Paint::Light(c * 0.7));
                rim(&mut easel, stage.at(to), 0.28 * thick, c * 0.9);
                from = to;
            }
        }
    }
    // Buildings to come, whoever has been told to put them up; brighter for those who are chosen.
    for b in w.bodies.iter().filter(|b| b.alive() && b.kind.is_worker() && r.me == Some(b.owner)) {
        for (k, s) in b.orders.iter().filter_map(|o| if let Order::Build(k, s) = o { Some((*k, *s)) } else { None }) {
            let (at, size) = (stage.at(heart(s, k.def().size)), k.def().size as f32);
            let bright = if d.chosen.contains(&b.id) { 1.0 } else { 0.55 };
            actors::ghost(&mut easel, k, at, Paint::Haze(GOOD * 0.14 * bright));
            for (x, z, a, c) in [(0.0, 0.5, 1.0, 0.0), (0.0, -0.5, 1.0, 0.0), (0.5, 0.0, 0.0, 1.0), (-0.5, 0.0, 0.0, 1.0)] {
                easel.put_light("cube", Transform::from_translation(at + Vec3::new(x * size, 0.08, z * size)).with_scale(Vec3::new(a * size + 0.04, 0.02, c * size + 0.04)), Paint::Light(GOOD * 0.6 * bright));
            }
        }
    }
    // Being drawn: a line for them to stand on.
    if let Some(from) = d.line.filter(|f| d.line_far && f.distance(d.on_ground) > LINE_TILES * 0.7 && d.chosen.len() > 1) {
        let c = if d.aim == Some(Aiming::Fight) || play.held(GROUPS) { BAD } else { GO };
        let n = d.chosen.len().min(40);
        for i in 0..n {
            rim(&mut easel, stage.at(from.lerp(d.on_ground, i as f32 / (n - 1).max(1) as f32)), 0.24, c);
        }
    }
    match d.aim {
        Some(Aiming::Build(kind)) if d.under.is_none() => {
            let spot = settled(kind, w, r.me.unwrap_or(0), d.on_ground);
            let size = kind.def().size;
            let why = w.obstacle(r.me.unwrap_or(0), kind, spot);
            let c = if why.is_none() { GOOD } else { BAD };
            let at = stage.at(heart(spot, size));
            actors::ghost(&mut easel, kind, at, Paint::Haze(c * 0.3));
            let half = size as f32 * 0.5;
            for (x, z, a, b) in [(0.0, half, size as f32, 0.05), (0.0, -half, size as f32, 0.05), (half, 0.0, 0.05, size as f32), (-half, 0.0, 0.05, size as f32)] {
                easel.put_light("cube", Transform::from_translation(at + Vec3::new(x, 0.1, z)).with_scale(Vec3::new(a, 0.03, b)), Paint::Light(c));
            }
            let reach = kind.def().reach();
            if reach > 0.0 {
                rim(&mut easel, at, reach + half, Vec3::new(1.0, 0.5, 0.3));
            }
            // Ropes of the Gale, light of the Toll: within one of these rings it can stand.
            for (p, far) in r.me.map_or(Vec::new(), |m| w.holds(m, kind)) {
                rim(&mut easel, stage.at(p), far, if kind.def().people == People::Gale { Vec3::new(0.35, 1.0, 0.75) } else { Vec3::new(1.0, 0.45, 0.15) } * 0.6);
            }
            if kind.def().people == People::Lattice {
                power(&mut easel, w, &stage, r.me);
                if kind == Kind::Node {
                    rim(&mut easel, at, crate::world::NODE_REACH, Vec3::new(0.3, 0.8, 1.0) * 0.6);
                }
            }
        }
        Some(Aiming::Project(kind)) if d.under.is_none() => {
            power(&mut easel, w, &stage, r.me);
            let ok = r.me.is_some_and(|m| w.can_project(m, kind, d.on_ground).is_none());
            actors::ghost(&mut easel, kind, stage.at(d.on_ground), Paint::Haze(if ok { GOOD } else { BAD } * 0.4));
        }
        Some(Aiming::Cast(skill)) if d.under.is_none() => {
            let wide = match skill {
                Skill::Barrier => 3.0,
                Skill::Storm => 2.0,
                Skill::Snare => 3.0,
                _ => 0.5,
            };
            rim(&mut easel, stage.at(d.on_ground), wide, Vec3::new(0.8, 0.5, 1.0));
            let range = skill.def().range;
            if range < 30.0 && range > 1.0 {
                for b in chosen.iter().filter(|b| b.kind.def().skills.contains(&skill)).take(6) {
                    rim(&mut easel, stage.at(b.at), range, Vec3::new(0.5, 0.35, 0.8) * 0.6);
                }
            }
        }
        _ => {}
    }
    // The reach of guns that stand still.
    for b in chosen.iter().filter(|b| b.done() && b.kind.def().armed() && (b.kind.is_building() || b.stance == Stance::Dug)).take(4) {
        let reach = (0..b.kind.def().arms.len()).filter(|i| b.kind.def().arms[*i].dug != Some(false) || !b.dug()).map(|i| w.range(b, i)).fold(0.0, f32::max);
        rim(&mut easel, stage.at(b.at), reach + b.radius(), Vec3::new(1.0, 0.5, 0.3) * 0.5);
    }
}

/// What a bar over somebody still shows of what they had a moment ago.
pub struct Bar {
    hp: f32,
    shield: f32,
    seen: f32,
}

impl Bar {
    /// Goes after what is left, so that what was lost can be seen going.
    fn follow(&mut self, hp: f32, shield: f32, now: f32, dt: f32) {
        // (Not looked at for a while: nothing of it is news.)
        if now - self.seen > 0.5 {
            (self.hp, self.shield) = (hp, shield);
        }
        self.seen = now;
        let ease = |old: f32, new: f32| (old - dt * (0.25 + (old - new).max(0.0) * 3.5)).max(new);
        (self.hp, self.shield) = (ease(self.hp, hp), ease(self.shield, shield));
    }
}

/// Red corners around whoever those chosen are shooting at, and lines to whoever they were just told to strike.
#[allow(clippy::too_many_arguments)]
fn aims(easel: &mut Easel, d: &Desk, w: &Battle, stage: &Stage, me: Option<u8>, team: Option<u8>, part: f32, all: bool) {
    let sees = |b: &Body| b.alive() && team.is_none_or(|t| w.sees(t, b));
    let mut corners = |b: &Body, more: f32, color: Vec3| {
        let size = if b.kind.is_building() { b.size() as f32 * 0.5 + 0.25 } else { b.radius() + 0.22 } * more;
        let at = if b.flies() { body_at(stage, b, part) - Vec3::Y * 0.35 } else { stage.at(b.was.lerp(b.at, part)) + Vec3::Y * 0.13 };
        easel.put_light("mark_aimed", Transform::from_translation(at).with_scale(Vec3::new(size, 1.0, size)), Paint::Light(color));
    };
    let own = || d.chosen.iter().filter_map(|i| w.get(*i)).filter(|b| b.alive() && me.is_some_and(|m| w.commands(m, b.owner)));
    if all {
        let mut foes: Vec<u32> = own().filter(|b| b.firing + 10 >= w.tick || b.orders.front() == Some(&Order::Strike(b.target))).map(|b| b.target).filter(|t| *t != 0).collect();
        foes.sort_unstable();
        foes.dedup();
        for b in foes.iter().take(40).filter_map(|i| w.get(*i)).filter(|b| sees(b) && target(w, me, Some(b.id)).is_some()) {
            corners(b, 1.0, BAD * 1.1);
        }
    }
    if let Some((id, left)) = d.prey && let Some(b) = w.get(id).filter(|b| sees(b)) {
        // They close in on it, and blink.
        let k = left / PREY_SECONDS;
        corners(b, 1.1 + k * k * 0.9, BAD * if (left * 14.0) as i32 % 2 == 0 { 2.2 } else { 1.2 });
        let to = body_at(stage, b, part);
        for o in own().take(30) {
            easel.beam(body_at(stage, o, part), to, 0.014, Paint::Haze(BAD * 0.55 * k));
        }
    }
}

/// Where the lattice carries.
fn power(easel: &mut Easel, w: &Battle, stage: &Stage, me: Option<u8>) {
    for (_, at) in w.nodes.iter().filter(|n| Some(n.0) == me) {
        easel.put_light("mark", Transform::from_translation(stage.at(*at) + Vec3::Y * 0.12).with_scale(Vec3::new(crate::world::NODE_REACH, 1.0, crate::world::NODE_REACH)), Paint::Light(Vec3::new(0.3, 0.8, 1.0) * 0.6));
    }
}

#[cfg(test)]
#[path = "person.rs"]
mod person;
