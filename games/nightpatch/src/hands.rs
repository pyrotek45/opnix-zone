//! What this player does: walks about, looks, takes hold of things. A knob is dragged, a cable
//! pulled from jack to jack, furniture carried, keys played. Everything goes through
//! [`Session::act`], so the others see it too.

use crate::{
    cords,
    lead::{self, Lead, Now},
    midi::{self, Heard, Link, Midi},
    pad::Pad,
    build,
    menu::Menu,
    panel::{self, Plates},
    people::{self, EMOTES, EYES, Hand, Pose},
    reach::{self, Hit, Reach},
    room,
    save::Settings,
    session::Session,
    shape::*,
    shots::Script,
    sound::{Fx, Sound},
    stage::{self, Stage},
    studio::{Id, Op, Place, Studio, Thing, units_of, wells},
    tumble::{self, Air},
    things::{CELL, COLORS, GLOWS, Item, On, ROW, UNIT, UNIT_WIDE, What, find},
};
use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use oz_rack::{Ctl, def::Param, face::Spot, modules};
use oz_engine::lod::AsItIs;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How far an arm reaches: generous, this is a game.
const ARM: f32 = 2.6;
const FAR: f32 = 9.0;
const WALK: f32 = 2.3;
const RUN: f32 = 4.6;
/// How far apart the plugs of several cables are held, in metres.
const PLUG_APART: f32 = 0.018;
/// How long the arm goes back for the furthest throw, in seconds.
const WIND: f32 = 0.9;

/// Something carried to where it should stand.
#[derive(Clone, Debug)]
pub struct Carried {
    pub thing: Thing,
    /// None: new from the catalogue.
    pub id: Option<Id>,
    pub turn: f32,
    pub place: Option<Place>,
    pub at: Transform,
    /// Which way over, on top of `turn`: only what is light can be turned like that.
    pub tilt: Quat,
    /// The arm goes back: since when. And the hand turns it: since when, and how far so far.
    wind: Option<f32>,
    spin: Option<(f32, f32)>,
    when: f32,
}

impl Carried {
    fn new(thing: Thing, id: Option<Id>, turn: f32, at: Transform) -> Self {
        Self { thing, id, turn, place: None, at, tilt: Quat::IDENTITY, wind: None, spin: None, when: 0.0 }
    }
    fn way(&self) -> Quat {
        self.tilt * Quat::from_rotation_y(self.turn)
    }
    fn tilted(&self) -> bool {
        (self.tilt * Vec3::Y).y < 0.9999
    }
}

#[derive(Default)]
pub enum Grip {
    #[default]
    None,
    /// Turning something with a range: how far it was, 0 to 1, and what puts it back.
    Knob { id: Id, param: usize, t: f32, back: Vec<Op> },
    /// A button held down.
    Press { id: Id, param: usize },
    /// Drawing across a row of steps: they all become like the first.
    Steps { value: f32, back: Vec<Op> },
    Cable(Box<Lead>),
    Key { id: Id, note: u8 },
    /// In the air over an instrument played without touching it.
    Air { id: Id, near: [f32; 2] },
    Carry(Box<Carried>),
}

#[derive(Resource)]
pub struct Me {
    pub at: Vec3,
    fall: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub crouch: bool,
    high: f32,
    pub seat: Option<(Id, f32)>,
    pub zoom: f32,
    /// The pointer is loose: better for a long stay at the rack.
    pub free: bool,
    pub grip: Grip,
    /// Buttons pressed with a key: which, and when they come up again.
    pressed: Vec<(Id, u16, f32)>,
    /// A key clicked on the screen.
    pub asked: Option<KeyCode>,
    /// The pointer is over keys on the screen, not over the room.
    pub over: bool,
    pub look: Option<(f32, Hit)>,
    pub from: Vec3,
    pub dir: Vec3,
    /// Playing this with the computer's keys: which one, how many octaves up.
    pub play: Option<Id>,
    /// Playing at this arcade cabinet.
    pub arcade: Option<Id>,
    /// Sitting at the computer, the games table or in front of the dartboard.
    pub desk: Option<Id>,
    /// Pointing something out to everybody: where, and until when.
    pub ping: Option<(Vec3, f32)>,
    /// A photo is taken when this runs out.
    pub timer: f32,
    pub typing: bool,
    pub octave: i32,
    keys: Vec<(KeyCode, Id, u8)>,
    /// Waiting for something to move on a controller: what it will be linked to, and until when.
    learn: Option<(Id, u16, f32)>,
    /// What a MIDI keyboard plays.
    pub instrument: Option<Id>,
    midi: Vec<(u8, Id, u8)>,
    pub phones: Option<Id>,
    pub emote: Option<u8>,
    pub mug: bool,
    /// Seen from outside.
    pub third: bool,
    pub cable_color: u8,
    /// A cable being looked for: by its input, and until when it is lit.
    pub found: Option<((Id, u8), f32)>,
    /// 0: all cables hang, 1: tidy along the edges, 2: only those of what is looked at, 3: none.
    pub thin: u8,
    playing_until: f32,
    play_hands: Option<[[f32; 3]; 2]>,
    touch: Vec3,
    pub cable_ends: Option<(Vec3, Vec3)>,
    /// The last knob the wheel turned, and when: a run of clicks is one step to undo.
    wheel: Option<(Id, usize, f32)>,
    clock: f32,
    stride: f32,
}

impl Default for Me {
    fn default() -> Self {
        Self {
            at: Vec3::new(1.6, 0.0, 1.6), fall: 0.0, yaw: -0.5, pitch: -0.05, crouch: false, high: EYES, seat: None, zoom: 0.0, free: false, pressed: vec![], asked: None, over: false, grip: Grip::None, look: None, from: Vec3::Y, dir: Vec3::NEG_Z, play: None, arcade: None, desk: None, ping: None, timer: 0.0, typing: false, octave: 0, keys: vec![],
            learn: None, instrument: None, midi: vec![], phones: None, emote: None, mug: false, third: false, cable_color: 0, found: None, thin: 0, playing_until: 0.0, play_hands: None, touch: Vec3::ZERO, cable_ends: None, wheel: None, clock: 0.0, stride: 0.0,
        }
    }
}

impl Me {
    /// Shows one cable, for so many seconds.
    pub fn light_up(&mut self, to: (Id, u8), secs: f32) {
        self.found = Some((to, self.clock + secs));
    }
    /// Takes something small in the hand.
    pub fn take_up(&mut self, id: Id, session: &mut Session, sound: &mut Sound) {
        pick_up(self, id, session, sound);
    }
    pub fn eyes(&self) -> Vec3 {
        self.at + Vec3::Y * self.high
    }
    pub fn turn(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, -self.yaw, self.pitch, 0.0)
    }
    /// Everything put down as it was.
    pub fn let_go(&mut self, session: &mut Session, sound: &mut Sound) {
        match std::mem::take(&mut self.grip) {
            Grip::Press { id, param } => drop(session.act(Op::Param { id, index: param as u16, value: 0.0 }, sound)),
            Grip::Key { id, note } => drop(session.act(Op::Note { id, note, on: false, vel: 0.0 }, sound)),
            Grip::Air { id, .. } => drop(session.act(Op::Near { id, near: [9.0, 1.0] }, sound)),
            Grip::Knob { back, .. } | Grip::Steps { back, .. } => session.keep(back),
            Grip::Cable(mut lead) => lead.put_back(session, sound),
            Grip::Carry(_) | Grip::None => {}
        }
        for (_, id, note) in std::mem::take(&mut self.keys) {
            session.act(Op::Note { id, note, on: false, vel: 0.0 }, sound);
        }
    }
    pub fn pose(&self) -> Pose {
        let hand = match &self.grip {
            Grip::Cable(lead) => self.cable_ends.map_or(Hand::Free, |(a, b)| Hand::Cable { from: a.to_array(), to: b.to_array(), color: lead.color() }),
            Grip::Knob { .. } | Grip::Press { .. } | Grip::Steps { .. } | Grip::Key { .. } | Grip::Air { .. } => Hand::At(self.touch.to_array()),
            _ => Hand::Free,
        };
        let play = (self.play.is_some() || self.clock < self.playing_until).then_some(self.play_hands).flatten();
        Pose { at: self.at.to_array(), yaw: self.yaw, pitch: self.pitch, seat: self.seat.map(|s| s.1), crouch: self.crouch, hand, play, emote: self.emote, phones: self.phones.is_some(), mug: self.mug, ping: self.ping.map(|p| p.0.to_array()), typing: self.typing }
    }
}

/// What goes along when this is moved: the modules in a rack, whatever stands on a desk.
pub fn along(studio: &Studio, id: Id) -> Vec<Id> {
    let Some(t) = studio.things.get(&id) else { return vec![] };
    let (Some(item), Some(base)) = (find(&t.key), reach::place(studio, id)) else { return vec![] };
    let mut out = studio.inside(id);
    let Some(top) = item.top.filter(|_| t.lean.is_none()) else { return out };
    let back = base.compute_affine().inverse();
    let [w, _, d] = item.size;
    let on: Vec<Id> = studio
        .things
        .iter()
        .filter(|(other, t)| **other != id && match (t.place, find(&t.key)) {
            (Place::Room { at, .. }, Some(i)) if i.on == On::Floor => {
                let p = back.transform_point3(at.into());
                p.x.abs() <= w * 0.5 && p.z.abs() <= d * 0.5 && p.y > top - 0.05 && p.y < top + 0.3
            }
            _ => false,
        })
        .map(|(id, _)| *id)
        .collect();
    for other in on {
        out.push(other);
        out.extend(along(studio, other).into_iter().filter(|o| *o != id));
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Where something carried would stand if it were let go now, and whether it can.
pub fn aim(studio: &Studio, item: &Item, from: Vec3, dir: Vec3, turn: f32, but: Option<Id>, fine: bool) -> Option<(Place, Transform, bool)> {
    let with = |place: Place, ok: bool| Some((place, reach::place_of(studio, item.key, &place)?, ok));
    if let What::Module(m) = item.what {
        let wide = reach::faces()[m].w;
        let mut best: Option<(f32, Place, bool)> = None;
        for (id, t) in &studio.things {
            let (Some(rack), Some(base)) = (find(&t.key), reach::place(studio, *id)) else { continue };
            let What::Rack { rows, cells, .. } = rack.what else { continue };
            for row in 0..rows {
                let mid = base * build::in_rack(rack, row, 0.0, cells as f32);
                let out = mid.rotation * Vec3::Z;
                let k = dir.dot(out);
                let t = (mid.translation - from).dot(out) / k;
                if k > -0.02 || !(0.0..FAR).contains(&t) || best.is_some_and(|b| b.0 < t) {
                    continue;
                }
                let q = mid.rotation.inverse() * (from + dir * t - mid.translation);
                if q.y.abs() > ROW * 0.5 || q.x.abs() > cells as f32 * CELL * 0.5 + 0.1 {
                    continue;
                }
                let x = ((q.x / CELL + cells as f32 * 0.5 - wide * 0.5) * 2.0).round().clamp(0.0, (cells * 2).saturating_sub((wide * 2.0) as u16) as f32) as u16;
                let slot = studio.slot(item.key, *id, row, x, but);
                best = Some((t, slot.unwrap_or(Place::Rack { rack: *id, row, x }), slot.is_some()));
            }
        }
        let (_, place, ok) = best?;
        return with(place, ok);
    }
    if let Some(high) = units_of(item.key) {
        let mut best: Option<(f32, Place, bool)> = None;
        for (id, t) in &studio.things {
            let (Some(bay), Some(base)) = (find(&t.key), reach::place(studio, *id)) else { continue };
            let What::Bay { units, .. } = bay.what else { continue };
            let mid = base * build::in_bay(bay, 0, units);
            let out = mid.rotation * Vec3::Z;
            // (From behind as well: gear goes in from either side.)
            let t = (mid.translation - from).dot(out) / dir.dot(out);
            if dir.dot(out).abs() < 0.02 || !(0.0..FAR).contains(&t) || best.is_some_and(|b| b.0 < t) {
                continue;
            }
            let q = mid.rotation.inverse() * (from + dir * t - mid.translation);
            if q.y.abs() > units as f32 * UNIT * 0.5 + 0.06 || q.x.abs() > UNIT_WIDE * 0.5 + 0.06 {
                continue;
            }
            let row = (units as f32 * 0.5 - q.y / UNIT - high as f32 * 0.5).round().clamp(0.0, units.saturating_sub(high) as f32) as u8;
            let slot = studio.slot(item.key, *id, row, 0, but);
            best = Some((t, slot.unwrap_or(Place::Rack { rack: *id, row, x: 0 }), slot.is_some()));
        }
        let (_, place, ok) = best?;
        return with(place, ok);
    }
    if item.key == "tape" {
        // Into the nearest well of the machine under the eye; else it is only put down.
        let mut best: Option<(f32, Place, bool)> = None;
        for (id, t) in &studio.things {
            let many = find(&t.key).map_or(0, wells);
            let Some(p) = (many > 0).then(|| reach::panel(studio, *id)).flatten() else { continue };
            let k = dir.dot(p.out());
            let t = (p.at.translation - from).dot(p.out()) / k;
            if k > -0.03 || !(0.0..FAR).contains(&t) || best.is_some_and(|b| b.0 < t) {
                continue;
            }
            let f = p.face();
            let q = p.at.rotation.inverse() * (from + dir * t - p.at.translation) / p.cell;
            let (x, y) = (q.x + f.w * 0.5, f.h * 0.5 - q.y);
            if x < 0.0 || y < 0.0 || x > f.w || y > f.h {
                continue;
            }
            let near = f.places.iter().filter_map(|w| if let Spot::Well(n) = w.spot { Some((Vec2::new(w.x - x, w.y - y).length(), n as u16)) } else { None }).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(0, |w| w.1);
            let slot = studio.slot(item.key, *id, 0, near, but);
            best = Some((t, slot.unwrap_or(Place::Rack { rack: *id, row: 0, x: near }), slot.is_some()));
        }
        if let Some((_, place, ok)) = best {
            return with(place, ok);
        }
    }
    let size = studio.room.size;
    let [w, h, d] = item.size;
    let with_it: Vec<Id> = but.into_iter().chain(but.into_iter().flat_map(|id| along(studio, id))).collect();
    let snap = |v: f32| if fine { v } else { (v * 20.0).round() / 20.0 };
    match item.on {
        On::Wall => {
            let (t, normal) = room::meet(size, from, dir)?;
            if normal.y.abs() > 0.5 {
                return None;
            }
            let mut p = from + dir * t;
            let side = Vec3::Y.cross(normal);
            let long = if normal.x.abs() > 0.5 { size[2] } else { size[0] };
            let a = snap(p.dot(side)).clamp(-(long - w).max(0.0) * 0.5, (long - w).max(0.0) * 0.5);
            p = side * a + normal * p.dot(normal) + Vec3::Y * snap(p.y).clamp(h * 0.5, (size[1] - h * 0.5).max(h * 0.5));
            let yaw = normal.x.atan2(normal.z);
            let mut stands = reach::stand(p.to_array(), yaw);
            let ok = tumble::make_room(studio, item, &mut stands, &with_it);
            with(Place::Room { at: stands.translation.to_array(), yaw }, ok)
        }
        _ => {
            let up = item.on == On::Ceiling;
            let mut best: Option<(f32, f32)> = None;
            if up && dir.y > 0.02 {
                best = Some(((size[1] - from.y) / dir.y, size[1]));
            } else if !up && dir.y < -0.02 {
                best = Some((-from.y / dir.y, 0.0));
                // On something: only what would go on a table.
                if w * d < 0.8 && h < 1.4 {
                    for (id, t) in &studio.things {
                        let (Some(table), Place::Room { at, yaw }) = (find(&t.key), t.place) else { continue };
                        let Some(top) = table.top.filter(|_| Some(*id) != but) else { continue };
                        let shelf = (table.key == "desk_big").then_some((top + 0.145, -1.0, -0.22));
                        for (y, lo, hi) in [Some((top, -1.0, 1.0)), shelf].into_iter().flatten() {
                            let k = (at[1] + y - from.y) / dir.y;
                            if k <= 0.0 || best.is_some_and(|b| b.0 < k) {
                                continue;
                            }
                            let p = Quat::from_rotation_y(-yaw) * (from + dir * k - Vec3::from(at));
                            if p.x.abs() < table.size[0] * 0.5 && p.z.abs() < table.size[2] * 0.5 && p.z > lo && p.z < hi {
                                best = Some((k, at[1] + y));
                            }
                        }
                    }
                }
            }
            let (t, y) = best?;
            let p = from + dir * t.min(FAR);
            let (s, c) = turn.sin_cos();
            let (ex, ez) = ((c.abs() * w + s.abs() * d) * 0.5, (s.abs() * w + c.abs() * d) * 0.5);
            let inside = |v: f32, room: f32, half: f32| snap(v).clamp(-(room * 0.5 - half).max(0.0), (room * 0.5 - half).max(0.0));
            let mut stands = reach::stand([inside(p.x, size[0], ex), y, inside(p.z, size[2], ez)], turn);
            let was = stands.translation;
            let clear = tumble::make_room(studio, item, &mut stands, &with_it);
            // (Pushed over the edge of the table, it would hang in the air.)
            let held = y < 0.01 || up || was == stands.translation || studio.things.iter().any(|(id, t)| !with_it.contains(id) && find(&t.key).zip(reach::place(studio, *id)).is_some_and(|(i, at)| { let q = at.compute_affine().inverse().transform_point3(stands.translation); i.top.is_some_and(|top| (q.y - top).abs() < 0.2) && q.x.abs() < i.size[0] * 0.5 && q.z.abs() < i.size[2] * 0.5 }));
            with(Place::Room { at: stands.translation.to_array(), yaw: turn }, t < FAR && clear && held)
        }
    }
}

/// Out of what stands in the way: walls and anything solid at this height.
fn squeeze(studio: &Studio, reach: &Reach, mut p: Vec3) -> Vec3 {
    const BODY: f32 = 0.24;
    for (_, at, item) in &reach.bodies {
        if item.on != On::Floor || matches!(item.what, What::Module(_) | What::Unit(_)) || item.seat.is_some() || item.size[1] < 0.3 || at.translation.y > 1.3 || at.translation.y + item.size[1] < p.y + 0.3 {
            continue;
        }
        let turn = at.rotation;
        let q = turn.inverse() * (p - at.translation);
        let (hx, hz) = (item.size[0] * 0.5 + BODY, item.size[2] * 0.5 + BODY);
        if q.x.abs() < hx && q.z.abs() < hz {
            let (dx, dz) = (hx - q.x.abs(), hz - q.z.abs());
            let q = if dx < dz { Vec3::new(hx * q.x.signum(), q.y, q.z) } else { Vec3::new(q.x, q.y, hz * q.z.signum()) };
            let out = at.translation + turn * q;
            (p.x, p.z) = (out.x, out.z);
        }
    }
    let [w, _, d] = studio.room.size;
    p.x = p.x.clamp(-w * 0.5 + BODY, w * 0.5 - BODY);
    p.z = p.z.clamp(-d * 0.5 + BODY, d * 0.5 - BODY);
    p
}

/// Walking, sitting, looking about.
#[allow(clippy::too_many_arguments)]
pub fn walk(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, moved: Res<AccumulatedMouseMotion>, settings: Res<Settings>, menu: Res<Menu>, session: Res<Session>, reach: Res<Reach>, mut sound: ResMut<Sound>, mut me: ResMut<Me>, mut windows: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>, script: Option<Res<Script>>, pad: Res<Pad>) {
    let me = &mut *me;
    let dt = time.delta_secs().min(0.05);
    me.clock += dt;
    me.ping = me.ping.filter(|p| p.1 > me.clock);
    me.typing = menu.typing.is_some();
    let busy = menu.busy();
    let loose = busy || me.free || me.desk.is_some();
    if let Ok((mut w, mut cursor)) = windows.single_mut() {
        let want = if loose || script.is_some() { CursorGrabMode::None } else { CursorGrabMode::Locked };
        if cursor.grab_mode != want {
            // (Where the pointer cannot be locked it is at least kept inside.)
            cursor.grab_mode = want;
            if loose {
                let mid = Vec2::new(w.width(), w.height()) * 0.5;
                w.set_cursor_position(Some(mid));
            }
        }
    }
    if let Ok((_, mut cursor)) = windows.single_mut() {
        let want = loose && !pad.device.is_pad();
        if cursor.visible != want {
            cursor.visible = want;
        }
    }
    // Looking: not while a knob is turned.
    let held = matches!(me.grip, Grip::Knob { .. } | Grip::Air { .. }) || matches!(&me.grip, Grip::Carry(c) if c.spin.is_some());
    if !busy && !held && me.desk.is_none() && (!me.free || mouse.pressed(MouseButton::Right)) {
        let k = 0.0022 * settings.mouse * (1.0 - 0.6 * me.zoom);
        me.yaw = (me.yaw + moved.delta.x * k).rem_euclid(TAU);
        me.pitch = (me.pitch - moved.delta.y * k * if settings.upside_down { -1.0 } else { 1.0 }).clamp(-1.5, 1.5);
    }
    // (Whatever is grabbed meanwhile; only what is carried is spun with that button.)
    let zoom = !busy && !me.free && me.desk.is_none() && mouse.pressed(MouseButton::Right) && !matches!(me.grip, Grip::Carry(_));
    me.zoom += (zoom as u8 as f32 - me.zoom) * (1.0 - (-dt * 14.0).exp());

    let axis = |a: KeyCode, b: KeyCode| keys.pressed(a) as i8 as f32 - keys.pressed(b) as i8 as f32;
    let still = busy || me.play.is_some() || me.arcade.is_some() || me.desk.is_some() || keys.pressed(KeyCode::ControlLeft) && keys.any_pressed([KeyCode::KeyZ, KeyCode::KeyS]);
    let go = if still { Vec2::ZERO } else { Vec2::new(axis(KeyCode::KeyD, KeyCode::KeyA), axis(KeyCode::KeyW, KeyCode::KeyS)) + pad.walk }.clamp_length_max(1.0);
    me.crouch = !still && keys.pressed(KeyCode::KeyC);
    if let Some((id, _)) = me.seat
        && (go != Vec2::ZERO || !session.studio.things.contains_key(&id)) {
            me.seat = None;
            let ahead = Quat::from_rotation_y(-me.yaw) * Vec3::new(go.x, 0.0, -go.y);
            me.at = squeeze(&session.studio, &reach, me.at + ahead * 0.55);
            me.at.y = 0.0;
        }
    if me.seat.is_none() {
        let speed = if me.crouch { WALK * 0.5 } else if keys.pressed(KeyCode::ShiftLeft) && !matches!(me.grip, Grip::Cable(_)) { RUN } else { WALK };
        let way = Quat::from_rotation_y(-me.yaw) * Vec3::new(go.x, 0.0, -go.y) * speed;
        if go != Vec2::ZERO {
            me.at = squeeze(&session.studio, &reach, me.at + way * dt);
            me.stride += speed * dt;
            if me.stride > 0.85 && me.at.y < 0.01 {
                me.stride = 0.0;
                let soft = session.studio.room.floor == 3;
                sound.fx(Fx::Step, None, if soft { 0.03 } else { 0.08 });
            }
            if me.emote.is_some_and(|e| e != 1) {
                me.emote = None;
            }
        }
        if !still && keys.just_pressed(KeyCode::Space) && me.at.y < 0.01 {
            me.fall = 3.4;
        }
        me.fall -= 9.8 * dt;
        me.at.y += me.fall * dt;
        if me.at.y <= 0.0 {
            (me.at.y, me.fall) = (0.0, 0.0);
        }
        me.at.y = me.at.y.min(session.studio.room.size[1] - EYES - 0.1);
    }
    let high = match me.seat { Some((_, s)) => s + 0.78, None if me.crouch => EYES - 0.55, None => EYES };
    me.high += (high - me.high) * (1.0 - (-dt * 12.0).exp());
}

/// The computer's keys as a piano: two rows, two octaves and a bit.
const PIANO: [(KeyCode, u8); 32] = {
    use KeyCode::*;
    [
        (KeyZ, 0), (KeyS, 1), (KeyX, 2), (KeyD, 3), (KeyC, 4), (KeyV, 5), (KeyG, 6), (KeyB, 7), (KeyH, 8), (KeyN, 9), (KeyJ, 10), (KeyM, 11), (Comma, 12), (KeyL, 13), (Period, 14), (Semicolon, 15), (Slash, 16),
        (KeyQ, 12), (Digit2, 13), (KeyW, 14), (Digit3, 15), (KeyE, 16), (KeyR, 17), (Digit5, 18), (KeyT, 19), (Digit6, 20), (KeyY, 21), (Digit7, 22), (KeyU, 23), (KeyI, 24), (Digit9, 25), (KeyO, 26),
    ]
};
/// And as pads: four by four, the lowest row first.
const PADS: [KeyCode; 16] = {
    use KeyCode::*;
    [KeyZ, KeyX, KeyC, KeyV, KeyA, KeyS, KeyD, KeyF, KeyQ, KeyW, KeyE, KeyR, Digit1, Digit2, Digit3, Digit4]
};

/// The keys or pads something has: from which note, how many, and whether they are pads.
pub fn keyboard(key: &str) -> Option<(u8, u8, bool)> {
    let def = &modules::all()[find(key)?.module()?];
    def.ctls.iter().find_map(|c| match *c {
        Ctl::Keys { from, n } => Some((from, n, false)),
        Ctl::Pads { n } => Some((0, n, true)),
        _ => None,
    })
}

/// Where a key is, for hands to be on.
fn key_place(reach: &Reach, studio: &Studio, id: Id, note: u8) -> Option<Vec3> {
    let t = studio.things.get(&id)?;
    if t.key == "drumkit" {
        let (_, mid, _) = build::DRUMKIT.iter().find(|d| d.0 == note)?;
        return Some(reach::place(studio, id)?.transform_point(*mid));
    }
    let p = reach.panel(id)?;
    let (from, n, pads) = keyboard(&t.key)?;
    let f = p.face().places.iter().find(|p| matches!(p.ctl, Ctl::Keys { .. } | Ctl::Pads { .. }))?;
    let across = if pads { ((note % 4) as f32 + 0.5) / 4.0 } else { panel::key_at(from, n, note.clamp(from, from + n - 1)).0 };
    let down = if pads { 1.0 - ((note / 4) as f32 + 0.5) / (n as f32 / 4.0).ceil().max(1.0) } else { 0.7 };
    Some(p.point(f.x + (across - 0.5) * f.w, f.y + (down - 0.5) * f.h))
}

impl Me {
    fn note(&mut self, id: Id, note: u8, on: bool, vel: f32, session: &mut Session, sound: &mut Sound, reach: &Reach) {
        if on {
            self.instrument = Some(id);
            self.playing_until = self.clock + 1.2;
            if let Some(p) = key_place(reach, &session.studio, id, note) {
                self.touch = p;
                // Whichever hand is nearer goes there.
                let side = self.turn() * Vec3::X * 0.09;
                let [mut a, mut b] = self.play_hands.map_or([p - side, p + side], |h| h.map(Vec3::from));
                if a.distance(p) < b.distance(p) { a = p } else { b = p }
                if a.distance(b) > 0.9 {
                    (a, b) = (p - side, p + side);
                }
                // Never crossed.
                if (b - a).dot(side) < 0.0 {
                    std::mem::swap(&mut a, &mut b);
                }
                self.play_hands = Some([a.to_array(), b.to_array()]);
            }
        }
        session.act(Op::Note { id, note, on, vel }, sound);
    }

    pub fn carry_new(&mut self, key: &str) {
        if find(key).is_none() {
            return;
        }
        let turn = ((self.yaw / (PI / 12.0)).round() * (PI / 12.0)).rem_euclid(TAU);
        self.grip = Grip::Carry(Box::new(Carried::new(Thing::new(key, Place::Room { at: [0.0; 3], yaw: 0.0 }).with_a_beat(), None, -turn, Transform::from_xyz(0.0, -50.0, 0.0))));
    }
}

fn setting(studio: &Studio, id: Id, param: usize) -> Option<(&'static Param, f32)> {
    let t = studio.things.get(&id)?;
    Some((reach::counts()[find(&t.key)?.module()?].params.get(param)?, *t.params.get(param)?))
}

fn control(studio: &Studio, id: Id, spot: Spot) -> Option<Ctl> {
    let t = studio.things.get(&id)?;
    reach::faces()[find(&t.key)?.module()?].places.iter().find(|p| p.spot == spot).map(|p| p.ctl)
}

/// What the televisions show, as the screen draws them.
const TV_CHANNELS: [&str; 9] = ["SIGNAL", "CIRCLES", "TUNNEL", "PLASMA", "NIGHT DRIVE", "AQUARIUM", "BOUNCE", "FIREWORKS", "COMPUTER"];

/// What a thing does when it is used.
fn use_thing(me: &mut Me, id: Id, session: &mut Session, sound: &mut Sound) -> bool {
    let Some(t) = session.studio.things.get(&id) else { return false };
    let Some(item) = find(&t.key) else { return false };
    let at = reach::place(&session.studio, id).unwrap_or_default();
    let (on, turn) = (t.on, me.yaw);
    if let Some(high) = item.seat {
        // A sofa has more than one place: the one nearest to where they look.
        let q = at.rotation.inverse() * (me.from + me.dir * me.look.map_or(1.0, |l| l.0) - at.translation);
        let room = (item.size[0] * 0.5 - 0.42).max(0.0);
        me.at = at.translation + at.rotation * Vec3::new(q.x.clamp(-room, room), 0.0, 0.02);
        me.at.y = 0.0;
        me.seat = Some((id, high + at.translation.y));
        me.yaw = PI - at.rotation.to_euler(EulerRot::YXZ).0;
        if item.key == "stool" || item.key == "chair" {
            me.yaw = turn;
        }
        me.pitch = -0.1;
        sound.fx(Fx::Put, Some(me.at), 0.3);
        return true;
    }
    match item.key {
        "coffee" => {
            me.mug = !me.mug;
            sound.fx(if me.mug { Fx::Coffee } else { Fx::Put }, Some(at.translation), 0.5);
        }
        "mug" => {
            me.mug = !me.mug;
            sound.fx(Fx::Put, Some(at.translation), 0.3);
        }
        "cat" => {
            sound.fx(Fx::Meow, Some(at.translation), 0.6);
            session.act(Op::Switch { id, on: !on }, sound);
        }
        "dice" => {
            let k = oz_net::random_u64();
            sound.fx(Fx::Click, Some(at.translation), 0.7);
            if let Some(Thing { place: Place::Room { at, .. }, .. }) = session.studio.things.get(&id).cloned() {
                session.act(Op::Move { id, place: Place::Room { at, yaw: (k % 628) as f32 * 0.01 } }, sound);
            }
            session.say(&format!("ROLLS A {}", k / 1000 % 6 + 1));
        }
        "phones" => {
            wear(me, Some(id), session, sound);
        }
        "tv" | "oldtv" | "wallscreen" | "projector" => {
            let next = (t.params.first().copied().unwrap_or(0.0) + 1.0).rem_euclid(TV_CHANNELS.len() as f32);
            session.act_kept(vec![Op::Param { id, index: 0, value: next }], sound);
            session.notes.push(format!("CHANNEL {}: {}", next as u8 + 1, TV_CHANNELS[next as usize % TV_CHANNELS.len()]));
            sound.fx(Fx::Click, Some(at.translation), 0.6);
        }
        "arcade" | "arcade_duo" | "arcade_table" | "pinball" => {
            if !session.may(1) {
                session.notes.push("THE HOST ALLOWS LISTENING ONLY".into());
                return true;
            }
            session.act(Op::At { id, say: crate::shared::Say::Sit(session.me) }, sound);
            me.arcade = Some(id);
            me.seat = None;
            sound.fx(Fx::Coin, Some(at.translation), 0.5);
        }
        "computer" | "games_table" | "dartboard" => crate::computer::sit(me, id, session, sound),
        "vending" | "popcorn" | "water" | "tea" => {
            me.mug = true;
            sound.fx(if item.key == "vending" { Fx::Clunk } else if item.key == "popcorn" { Fx::Pop } else { Fx::Coffee }, Some(at.translation), 0.6);
            session.notes.push(match item.key { "vending" => "SOMETHING FIZZY", "popcorn" => "A CUP OF POPCORN", "tea" => "TEA", _ => "A CUP OF WATER" }.into());
        }
        "gong" => sound.fx(Fx::Gong, Some(at.translation + Vec3::Y * 0.7), 1.0),
        "rubber_duck" | "bear" => sound.fx(Fx::Quack, Some(at.translation), if item.key == "rubber_duck" { 0.6 } else { 0.15 }),
        "guitars" | "bass_big" => sound.fx(Fx::Strum, Some(at.translation), 0.7),
        "football" | "pool" => {
            let k = oz_net::random_u64() % 5;
            sound.fx(Fx::Clunk, Some(at.translation), 0.5);
            session.say(match (item.key, k) { ("football", 0 | 1) => "SCORES", ("football", 2) => "HITS THE POST", ("football", _) => "SPINS THE GOALIE", (_, 0) => "POTS THE EIGHT. TOO EARLY", (_, 1 | 2) => "POTS ONE", _ => "MISSES EVERYTHING" });
        }
        "tripod" => {
            me.timer = 3.2;
            session.notes.push("SMILE: A PHOTO IN THREE SECONDS".into());
        }
        _ if item.glows() || item.trick => {
            session.act(Op::Switch { id, on: !on }, sound);
            sound.fx(Fx::Click, Some(at.translation), 0.4);
        }
        _ if keyboard(item.key).is_none() && has_switch(&session.studio, id) => flip(id, session, sound),
        _ => return false,
    }
    true
}

/// What has the switch for this: itself, or the rack whose modules all hang on one.
fn switch_of(studio: &Studio, id: Id) -> Id {
    match studio.things.get(&id) {
        Some(Thing { key, place: Place::Rack { rack, .. }, .. }) if find(key).is_some_and(|i| matches!(i.what, What::Module(_))) => *rack,
        _ => id,
    }
}

/// Whether it can be switched on and off.
fn has_switch(studio: &Studio, id: Id) -> bool {
    studio.things.get(&switch_of(studio, id)).and_then(|t| find(&t.key)).is_some_and(|i| i.key != "tape" && (i.module().is_some() || i.trick || i.glows() || matches!(i.what, What::Rack { .. } | What::Bay { .. })))
}

/// Gives it power, or takes it away.
fn flip(id: Id, session: &mut Session, sound: &mut Sound) {
    let id = switch_of(&session.studio, id);
    let Some((on, name)) = session.studio.things.get(&id).and_then(|t| Some((!t.on, find(&t.key)?.name))) else { return };
    let mut ops = vec![Op::Switch { id, on }];
    // (What is in a rack that is off cannot be switched on alone.)
    if on && let Some(Place::Rack { rack, .. }) = session.studio.things.get(&id).map(|t| t.place) && !session.studio.powered(rack) {
        ops.push(Op::Switch { id: rack, on });
    }
    session.act_kept(ops, sound);
    sound.fx(Fx::Clunk, reach::place(&session.studio, id).map(|p| p.translation), 0.35);
    session.notes.push(format!("{name}: {}", if on { "ON" } else { "OFF" }));
}

/// Makes sure what somebody is about to play has power.
fn wake(id: Id, session: &mut Session, sound: &mut Sound) {
    if !session.studio.powered(id) {
        flip(id, session, sound);
        if !session.studio.powered(id) { flip(id, session, sound) }
    }
}

/// The settings a tape machine is started and stopped with, and whether it runs.
fn tape_keys(id: Id, session: &Session, sound: &Sound) -> Option<(u16, bool)> {
    let m = find(&session.studio.things.get(&id)?.key)?.module()?;
    let def = &modules::all()[m];
    let button = |names: &[&str]| reach::counts()[m].params.iter().position(|p| names.contains(&p.name.as_str()) && p.held);
    let (play, stop) = (button(&["PLAY", "PLAY A"])?, button(&["STOP"])?);
    let lights = def.ctls.iter().filter_map(|c| if let Ctl::Led(name, _) = c { Some(*name) } else { None });
    let slot = sound.patch.slot(id)?;
    let runs = sound.view.lock().ok().is_some_and(|v| v.looks.get(slot).is_some_and(|l| lights.enumerate().any(|(n, name)| matches!(name, "PLAY" | "REC") && l.leds.get(n).is_some_and(|v| *v > 0.1))));
    Some((if runs { stop } else { play } as u16, runs))
}

/// The play button of a machine, or of the one that keeps time for it.
fn start_stop(me: &mut Me, id: Id, session: &mut Session, sound: &mut Sound) {
    let at = me.look.map(|l| me.from + me.dir * l.0);
    let name = |s: &Session, id: Id| s.studio.things.get(&id).and_then(|t| find(&t.key)).map_or("", |i| i.name);
    if let Some(who) = session.studio.starter(id) {
        let playing = !session.time(who).playing;
        if playing { wake(who, session, sound) }
        let bpm = session.studio.things.get(&who).map_or(session.studio.bpm, |t| t.bpm);
        session.act(Op::Run { id: who, playing, bpm }, sound);
        sound.fx(Fx::Click, at, 0.4);
        if playing && session.studio.things.get(&who).is_some_and(|t| t.is_blank()) {
            session.notes.push("ITS STEPS ARE ALL OFF: CLICK SOME OF THEM".into());
        }
        if who != id {
            session.notes.push(format!("{} {}: IT KEEPS TIME FOR THIS", name(session, who), if playing { "PLAYS" } else { "STOPS" }));
        }
    } else if let Some((index, _)) = tape_keys(id, session, sound) {
        wake(id, session, sound);
        session.act(Op::Param { id, index, value: 1.0 }, sound);
        me.pressed.push((id, index, me.clock + PRESS));
        sound.fx(Fx::Clunk, at, 0.4);
    } else if session.studio.things.get(&id).is_some_and(|t| keyboard(&t.key).is_some()) {
        session.notes.push("THAT ONE IS PLAYED BY HAND: F".into());
    } else {
        session.notes.push("THAT DOES NOT PLAY BY ITSELF. SHIFT + P STARTS EVERYTHING".into());
    }
}

/// Something new stands here: straight to playing it, or what to do with it.
fn placed(me: &mut Me, id: Id, session: &mut Session, sound: &mut Sound) {
    let Some(item) = session.studio.things.get(&id).and_then(|t| find(&t.key)) else { return };
    if item.key == "computer" {
        return;
    }
    if keyboard(item.key).is_some() {
        // Without a speaker of its own it goes into the nearest amplifier or mixer with a jack to spare.
        let ops = if matches!(item.key, "guitar" | "bassguitar") { hear(&session.studio, id) } else { vec![] };
        if !ops.is_empty() {
            session.act_kept(ops, sound);
            sound.fx(Fx::PlugIn, None, 0.5);
        }
        play_it(me, id, session, sound);
    } else if item.module().is_some() && crate::studio::time_of(item.key).runs() {
        session.notes.push("P: IT PLAYS   O: ITS POWER   [ ]: ITS TEMPO".into());
    }
}

/// The cable from an instrument to the nearest thing it can be heard through.
fn hear(studio: &Studio, id: Id) -> Vec<Op> {
    let at = |id: Id| reach::place(studio, id).map_or(Vec3::splat(99.0), |p| p.translation);
    let here = at(id);
    let free = |(to, t): (&Id, &Thing)| {
        let item = find(&t.key)?;
        if !matches!(item.key, "desk" | "console" | "amp") && !item.key.starts_with("amp_") {
            return None;
        }
        let jack = reach::counts()[item.module()?].ins.iter().enumerate().position(|(n, name)| name.starts_with("IN") && !studio.cables.contains_key(&(*to, n as u8)))?;
        Some(((*to, jack as u8), at(*to).distance(here)))
    };
    let near = studio.things.iter().filter_map(free).min_by(|a, b| a.1.total_cmp(&b.1));
    near.map(|(to, _)| Op::Plug { from: (id, 0), to, color: 0 }).into_iter().collect()
}

/// How long a button is held down that is pressed with a key.
const PRESS: f32 = 0.12;

/// Headphones on or off: straight from the box they are plugged into, no room in between.
fn wear(me: &mut Me, box_: Option<Id>, session: &mut Session, sound: &mut Sound) {
    let next = if me.phones.is_some() { None } else { box_ };
    if me.phones.is_none() && next.is_none() {
        session.notes.push("NO HEADPHONE BOX HERE. THERE IS ONE IN THE CATALOGUE (B)".into());
        return;
    }
    me.phones = next;
    sound.fx(if next.is_some() { Fx::Put } else { Fx::Lift }, None, 0.4);
    sound.wear(next);
    session.notes.push(if next.is_some() { "HEADPHONES ON: YOU HEAR ONLY WHAT IS PLUGGED INTO THEIR BOX" } else { "HEADPHONES OFF" }.into());
}

/// Moves something and what is on or in it, as ops.
pub fn move_ops(studio: &Studio, id: Id, place: Place) -> Vec<Op> {
    let mut ops = Vec::new();
    let Some(t) = studio.things.get(&id) else { return ops };
    if let (Some(old), Some(new)) = (reach::place(studio, id), reach::place_of(studio, &t.key, &place)) {
        let shift = new.compute_affine() * old.compute_affine().inverse();
        let turn = new.rotation * old.rotation.inverse();
        for other in along(studio, id) {
            if let Some(Thing { place: Place::Room { at, yaw }, .. }) = studio.things.get(&other) {
                let at = shift.transform_point3((*at).into());
                let [w, h, d] = studio.room.size;
                ops.push(Op::Move { id: other, place: Place::Room { at: [at.x.clamp(-w * 0.5, w * 0.5), at.y.clamp(0.0, h), at.z.clamp(-d * 0.5, d * 0.5)], yaw: yaw + turn.to_euler(EulerRot::YXZ).0 } });
            }
        }
    }
    ops.insert(0, Op::Move { id, place });
    ops
}

/// Takes something away; what stood on it comes down to the floor.
pub fn remove_ops(studio: &Studio, id: Id) -> Vec<Op> {
    let mut ops = vec![Op::Remove { id }];
    let floor = match studio.things.get(&id).map(|t| t.place) { Some(Place::Room { at, .. }) => at[1], _ => 0.0 };
    let top = studio.things.get(&id).and_then(|t| find(&t.key)?.top).unwrap_or(0.0);
    for other in along(studio, id) {
        if let Some(Thing { place: Place::Room { at, yaw }, .. }) = studio.things.get(&other) {
            ops.push(Op::Move { id: other, place: Place::Room { at: [at[0], (at[1] - top).max(floor), at[2]], yaw: *yaw } });
        }
    }
    ops
}

type Input<'w> = (Res<'w, ButtonInput<KeyCode>>, Res<'w, ButtonInput<MouseButton>>, Res<'w, AccumulatedMouseMotion>, Res<'w, AccumulatedMouseScroll>);

/// Everything done with the hands.
#[allow(clippy::too_many_arguments)]
pub fn hold(input: Input, mut menu: ResMut<Menu>, mut session: ResMut<Session>, mut sound: ResMut<Sound>, reach: Res<Reach>, midi: Res<Midi>, mut air: ResMut<Air>, mut me: ResMut<Me>, windows: Query<&Window, With<PrimaryWindow>>, eyes: Query<(&Camera, &GlobalTransform), With<crate::app::Eye>>, script: Option<Res<Script>>) {
    let (keys, mouse, moved, wheel) = input;
    let (me, session, sound) = (&mut *me, &mut *session, &mut *sound);
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight) || keys.pressed(KeyCode::SuperLeft);
    let tap = |k: KeyCode| keys.just_pressed(k);

    // Where the eye or the pointer points.
    (me.from, me.dir) = (me.eyes(), me.turn() * Vec3::NEG_Z);
    if let Some((from, yaw, pitch, _)) = script.as_ref().and_then(|s| s.nailed) {
        (me.from, me.dir) = (from, Quat::from_euler(EulerRot::YXZ, -yaw, pitch, 0.0) * Vec3::NEG_Z);
    } else if me.free
        && let (Ok(w), Ok((camera, at))) = (windows.single(), eyes.single())
        && let Some(ray) = w.cursor_position().and_then(|p| camera.viewport_to_world(at, crate::picture::to_world(camera, w, p)).ok())
    {
        (me.from, me.dir) = (ray.origin, *ray.direction);
    }
    let pulling = matches!(me.grip, Grip::Cable(_));
    if !matches!(me.grip, Grip::Knob { .. } | Grip::Press { .. } | Grip::Air { .. }) {
        me.look = reach.look(me.from, me.dir, if pulling { ARM + 1.0 } else { ARM }, pulling);
    }

    plugged_in(me, session, sound, &reach, &midi);
    let now = me.clock;
    me.pressed.retain(|(id, index, until)| now < *until || { session.act(Op::Param { id: *id, index: *index, value: 0.0 }, sound); false });

    if menu.busy() || menu.ate {
        if !matches!(me.grip, Grip::Carry(_)) {
            me.let_go(session, sound);
        }
        me.cable_ends = None;
        return;
    }
    // Sitting at something: all hands are on that (`together` and `computer`).
    if me.desk.is_some() {
        me.let_go(session, sound);
        (me.look, me.cable_ends) = (None, None);
        if tap(KeyCode::Escape) || tap(KeyCode::Tab) {
            crate::computer::leave(me, session, sound);
        }
        return;
    }

    // Playing with the computer's keys: nothing else listens to them meanwhile.
    if let Some(id) = me.play {
        let board = session.studio.things.get(&id).and_then(|t| keyboard(&t.key));
        let away = reach.panel(id).is_none_or(|p| p.at.translation.distance(me.at) > 4.0);
        let Some((from, n, pads)) = board.filter(|_| !tap(KeyCode::Escape) && !tap(KeyCode::Tab) && !tap(KeyCode::Enter) && !away) else {
            me.play = None;
            me.let_go(session, sound);
            return;
        };
        for (step, k) in [(-1, KeyCode::ArrowLeft), (1, KeyCode::ArrowRight)] {
            if tap(k) {
                me.octave = (me.octave + step).clamp(-4, 4);
            }
        }
        let wanted: Vec<(KeyCode, u8)> = if pads {
            PADS.iter().enumerate().filter(|(k, _)| *k < n as usize).map(|(k, c)| (*c, k as u8)).collect()
        } else {
            let low = (from as i32 / 12 + if n > 40 { 2 } else { 1 } + me.octave) * 12;
            PIANO.iter().filter_map(|(c, k)| u8::try_from(low + *k as i32).ok().filter(|v| *v >= from && (*v as u16) < from as u16 + n as u16).map(|v| (*c, v))).collect()
        };
        // Its own beat, or that of what keeps time for it.
        if tap(KeyCode::Space) {
            start_stop(me, id, session, sound);
        }
        let mut up = Vec::new();
        me.keys.retain(|k| keys.pressed(k.0) || { up.push(*k); false });
        for (_, id, note) in up {
            me.note(id, note, false, 0.0, session, sound, &reach);
        }
        for (code, note) in wanted {
            if tap(code) && !ctrl {
                me.keys.push((code, id, note));
                me.note(id, note, true, if shift { 1.0 } else { 0.78 }, session, sound, &reach);
            }
        }
    } else {
        short_keys(me, &keys, shift, ctrl, &mut menu, session, sound);
        if menu.busy() {
            return;
        }
    }

    let notch = match wheel.unit { MouseScrollUnit::Line => wheel.delta.y, MouseScrollUnit::Pixel => wheel.delta.y / 40.0 };
    let (down, up) = (mouse.just_pressed(MouseButton::Left) && !me.over, mouse.just_released(MouseButton::Left));
    let looked = me.look.map(|l| l.1);
    match std::mem::take(&mut me.grip) {
        Grip::None => {
            if let Some(Hit::Spot { id, spot: spot @ Spot::Param(param), .. }) = looked
                && let Some((p, v)) = setting(&session.studio, id, param)
            {
                me.touch = me.from + me.dir * me.look.map_or(0.5, |l| l.0);
                let turns = matches!(control(&session.studio, id, spot), Some(Ctl::Knob { .. } | Ctl::Slider { .. }));
                let set = |value: f32, me: &mut Me, session: &mut Session, sound: &mut Sound| {
                    let op = Op::Param { id, index: param as u16, value };
                    if !me.wheel.is_some_and(|w| w.0 == id && w.1 == param && me.clock - w.2 < 1.2) {
                        let back = session.studio.undo(&op);
                        session.keep(back);
                    }
                    me.wheel = Some((id, param, me.clock));
                    session.act(op, sound);
                };
                if notch != 0.0 && !p.held {
                    let value = if turns { p.value((p.turn(v) + notch * if shift { 0.004 } else { 0.025 }).clamp(0.0, 1.0)) } else { (v + notch.signum()).clamp(p.min, p.max) };
                    set(value, me, session, sound);
                    sound.fx(Fx::Tick, None, 0.12);
                }
                if mouse.just_pressed(MouseButton::Middle) && !p.held {
                    me.wheel = None;
                    set(p.def, me, session, sound);
                    sound.fx(Fx::Click, None, 0.3);
                }
            }
            if down {
                take_hold(me, looked, shift, session, sound, &reach);
            }
        }
        Grip::Knob { id, param, mut t, back } => {
            if up || !session.studio.things.contains_key(&id) {
                session.keep(back);
            } else {
                let k = if shift { 0.0006 } else { 0.0042 } * (1.0 - 0.3 * me.zoom);
                let d = (moved.delta.x - moved.delta.y) * k;
                if d != 0.0
                    && let Some((p, _)) = setting(&session.studio, id, param)
                {
                    t = (t + d).clamp(0.0, 1.0);
                    session.act(Op::Param { id, index: param as u16, value: p.value(t) }, sound);
                }
                me.grip = Grip::Knob { id, param, t, back };
            }
        }
        Grip::Press { id, param } => {
            if up {
                session.act(Op::Param { id, index: param as u16, value: 0.0 }, sound);
            } else {
                me.grip = Grip::Press { id, param };
            }
        }
        Grip::Steps { value, mut back } => {
            if up {
                session.keep(back);
            } else {
                if let Some(Hit::Spot { id, spot: spot @ Spot::Param(param), .. }) = looked
                    && matches!(control(&session.studio, id, spot), Some(Ctl::Steps { .. }))
                    && setting(&session.studio, id, param).is_some_and(|s| s.1 != value)
                {
                    let op = Op::Param { id, index: param as u16, value };
                    back.splice(0..0, session.studio.undo(&op));
                    session.act(op, sound);
                    sound.fx(Fx::Tick, None, 0.2);
                }
                me.grip = Grip::Steps { value, back };
            }
        }
        Grip::Key { id, note } => {
            // Sliding along the keys.
            let next = match looked { Some(Hit::Key { id: i, note, vel }) if i == id => Some((note, vel)), _ => None };
            if up || next.is_some_and(|n| n.0 != note) {
                me.note(id, note, false, 0.0, session, sound, &reach);
            }
            if !up {
                match next {
                    Some((n, vel)) if n != note => {
                        me.note(id, n, true, vel, session, sound, &reach);
                        me.grip = Grip::Key { id, note: n };
                    }
                    _ => me.grip = Grip::Key { id, note },
                }
            }
        }
        Grip::Air { id, mut near } => {
            if up {
                session.act(Op::Near { id, near: [9.0, 1.0] }, sound);
            } else {
                if moved.delta != Vec2::ZERO {
                    near = [(near[0] - moved.delta.x * 0.003).clamp(0.5, 2.65), (near[1] - moved.delta.y * 0.003).clamp(0.0, 1.0)];
                    session.act(Op::Near { id, near }, sound);
                }
                me.grip = Grip::Air { id, near };
            }
        }
        Grip::Cable(mut lead) => {
            let near = match looked { Some(Hit::Spot { id, spot: spot @ (Spot::In(_) | Spot::Out(_)), .. }) => Some((id, spot)), _ => None };
            // (A thing with the other end in it may be taken away meanwhile.)
            lead.ends.retain(|e| session.studio.things.contains_key(&e.0));
            if notch != 0.0 {
                let was = lead.only;
                lead.choose(notch.signum() as i32, session, sound);
                if lead.only != was { sound.fx(Fx::Tick, None, 0.3) }
            }
            if tap(KeyCode::KeyV) && !ctrl {
                lead.repaint();
            }
            if tap(KeyCode::Escape) {
                lead.put_back(session, sound);
                lead::heard(&Now::Gone, me.touch, sound);
            } else if tap(KeyCode::KeyX) || tap(KeyCode::Delete) {
                lead.throw(session);
                sound.fx(Fx::PlugOut, None, 0.25);
            } else {
                let color = lead.color();
                let now = lead.hold(near, down, up, me.clock, session, sound);
                lead::heard(&now, me.touch, sound);
                match now {
                    Now::Held => me.grip = Grip::Cable(lead),
                    Now::Landed => {
                        me.cable_color = (color + 1) % panel::CABLES.len() as u8;
                        // One more from the same jack.
                        if shift && let Some(more) = lead.another(me.clock) { me.grip = Grip::Cable(Box::new(more)) }
                    }
                    Now::Gone => {}
                }
            }
        }
        Grip::Carry(mut c) => {
            let Some(item) = find(&c.thing.key) else { return };
            if notch != 0.0 {
                c.turn += notch.signum() * if shift { PI / 60.0 } else { PI / 12.0 };
            }
            for (k, d) in [(KeyCode::KeyQ, 1.0), (KeyCode::KeyR, -1.0)] {
                if tap(k) {
                    c.turn += d * PI / 4.0;
                }
            }
            if tap(KeyCode::KeyV) {
                c.thing.color = (c.thing.color + 1) % COLORS.len() as u8;
            }
            let dt = (me.clock - c.when).clamp(0.0, 0.05);
            // (The press that picked it up does not drop it again.)
            let fresh = c.when == 0.0;
            c.when = me.clock;
            let small = tumble::light(item);
            // Turned over: step by step, or freely with the right button held.
            if small && !fresh && tap(KeyCode::KeyX) {
                let side = Quat::from_rotation_y((-me.yaw / FRAC_PI_2).round() * FRAC_PI_2) * Vec3::X;
                c.tilt = (Quat::from_axis_angle(side, -FRAC_PI_2) * c.tilt).normalize();
                sound.fx(Fx::Tick, None, 0.2);
            }
            if mouse.just_pressed(MouseButton::Right) {
                c.spin = Some((me.clock, 0.0));
            }
            let mut back = tap(KeyCode::Escape);
            if let Some((since, far)) = &mut c.spin {
                let d = moved.delta;
                *far += d.length();
                if small && *far > 6.0 {
                    let view = Quat::from_rotation_y(-me.yaw);
                    c.tilt = (Quat::from_axis_angle(view * Vec3::X, d.y * 0.009) * Quat::from_rotation_y(d.x * 0.009) * c.tilt).normalize();
                }
                if !mouse.pressed(MouseButton::Right) {
                    back |= *far <= 6.0 && me.clock - *since < 0.4;
                    c.spin = None;
                }
            }
            let mut spot = aim(&session.studio, item, me.from, me.dir, c.turn, c.id, shift);
            // (What is held in one hand is only put down where the hand gets to.)
            if small && spot.as_ref().is_some_and(|s| s.1.translation.distance(me.from) > ARM) || c.spin.is_some_and(|s| s.1 > 6.0) || c.wind.is_some() {
                spot = None;
            }
            if let Some(s) = spot.as_mut().filter(|_| c.tilted()) {
                // As high as it takes for its lowest corner to touch.
                let way = c.way();
                let (lo, hi) = reach::box_of(item);
                let low = (0..8).map(|n| (way * Vec3::new(if n & 1 == 0 { lo.x } else { hi.x }, if n & 2 == 0 { lo.y } else { hi.y }, if n & 4 == 0 { lo.z } else { hi.z })).y).fold(f32::MAX, f32::min);
                let mid = way * Vec3::Y * (hi.y * 0.5);
                s.1.translation += Vec3::new(-mid.x, -low, -mid.z);
                s.1.rotation = way;
            }
            c.place = spot.as_ref().filter(|s| s.2).map(|s| s.0);
            let to = match spot {
                Some(s) => s.1,
                None if small => {
                    let pull = c.wind.map_or(0.0, |w| ((me.clock - w) / WIND).min(1.0));
                    let mut but: Vec<Id> = c.id.into_iter().collect();
                    but.extend(c.id.into_iter().flat_map(|id| along(&session.studio, id)));
                    let solids = tumble::world(&session.studio, &but);
                    let r = Vec3::from(item.size).length() * 0.5;
                    let dir = me.dir;
                    let far = (0.62 + r - 0.2 * pull).min(tumble::ray(&solids, me.from, dir) - r * 0.7).max(0.3);
                    let side = Quat::from_rotation_y(-me.yaw) * Vec3::X;
                    let mid = tumble::clear(&session.studio, &solids, item, c.way(), me.from + dir * far + side * 0.14 - Vec3::Y * (0.12 - 0.12 * pull));
                    Transform::from_translation(mid - c.way() * Vec3::Y * item.size[1] * 0.5).with_rotation(c.way())
                }
                None => Transform::from_translation(me.from + me.dir * 1.5 - Vec3::Y * 0.3).with_rotation(Quat::from_rotation_y(c.turn)),
            };
            // It has some weight: the hand is there first.
            let k = if c.at.translation.y < -20.0 || script.is_some() && dt == 0.0 { 1.0 } else { 1.0 - (-dt * if small { 20.0 } else { 14.0 }).exp() };
            c.at = Transform { translation: c.at.translation.lerp(to.translation, k), rotation: c.at.rotation.slerp(to.rotation, k), ..to };
            if back {
                sound.fx(Fx::Pop, None, 0.3);
                return;
            }
            // Let go of: thrown with F, the longer it is held the further; dropped with G.
            if small && tap(KeyCode::KeyF) {
                c.wind = Some(me.clock);
            }
            let thrown = c.wind.filter(|_| !keys.pressed(KeyCode::KeyF)).map(|w| ((me.clock - w) / WIND).clamp(0.12, 1.0));
            let drop = small && !fresh && (tap(KeyCode::KeyG) || down && c.place.is_none());
            if thrown.is_some() || drop || down && small && c.tilted() {
                let (speed, spin) = match thrown {
                    Some(t) => {
                        let bulk = (1.15 - Vec3::from(item.size).length() * 0.6).clamp(0.45, 1.0);
                        let side = Quat::from_rotation_y(-me.yaw) * Vec3::X;
                        (me.dir * (1.5 + 8.0 * t) * bulk + Vec3::Y * 1.2, side * -(2.0 + 6.0 * t) + me.dir * 1.5)
                    }
                    None => (Vec3::ZERO, Vec3::ZERO),
                };
                let id = match c.id {
                    Some(id) => {
                        if c.thing.color != session.studio.things.get(&id).map_or(0, |t| t.color) {
                            session.act_kept(vec![Op::Paint { id, color: c.thing.color }], sound);
                        }
                        id
                    }
                    None => {
                        let id = session.new_id();
                        let [w, h, d] = session.studio.room.size;
                        let at = c.at.translation.clamp(Vec3::new(-w * 0.5, 0.0, -d * 0.5), Vec3::new(w * 0.5, h, d * 0.5));
                        if !session.act_kept(vec![Op::Add { id, thing: Thing { place: Place::Room { at: at.to_array(), yaw: c.turn }, ..c.thing.clone() } }], sound) {
                            return;
                        }
                        id
                    }
                };
                tumble::let_fly(&mut air, id, item, &c.at, speed, spin, session, sound);
                if let Some(t) = thrown { sound.fx(Fx::Whoosh, None, 0.3 + 0.5 * t) }
                if c.id.is_none() && shift {
                    c.wind = None;
                    me.grip = Grip::Carry(c);
                } else if c.id.is_none() && thrown.is_none() {
                    placed(me, id, session, sound);
                }
                return;
            }
            if down {
                let Some(place) = c.place else {
                    session.notes.push(match item.what {
                        What::Module(_) => "MODULES GO IN A RACK: POINT AT AN EMPTY PLACE IN ONE",
                        What::Unit(_) => "THIS GOES IN A 19 INCH RACK: POINT AT AN EMPTY PLACE IN ONE",
                        _ if item.key == "tape" => "THERE IS A CASSETTE IN IT ALREADY: TAKE THAT OUT FIRST",
                        _ => "NO ROOM FOR IT THERE",
                    }.into());
                    me.grip = Grip::Carry(c);
                    return;
                };
                let ok = match c.id {
                    Some(id) => {
                        let mut ops = move_ops(&session.studio, id, place);
                        if session.studio.things.get(&id).is_some_and(|t| t.color != c.thing.color) {
                            ops.push(Op::Paint { id, color: c.thing.color });
                        }
                        session.act_kept(ops, sound)
                    }
                    None => {
                        let id = session.new_id();
                        let mut ops = vec![Op::Add { id, thing: Thing { place, ..c.thing.clone() } }];
                        // What plays cassettes comes with a fresh one in it.
                        ops.extend((0..wells(item)).map(|x| Op::Add { id: session.new_id(), thing: Thing { color: (id as u8).wrapping_mul(5) % COLORS.len() as u8, ..Thing::new("tape", Place::Rack { rack: id, row: 0, x: x as u16 }) } }));
                        session.act_kept(ops, sound)
                    }
                };
                sound.fx(if item.key == "tape" && matches!(place, Place::Rack { .. }) { Fx::Clunk } else { Fx::Put }, Some(c.at.translation), if ok { 0.6 } else { 0.1 });
                if ok && c.id.is_none() && !shift {
                    if let Some(new) = session.newest(&c.thing.key) { placed(me, new, session, sound) }
                }
                // Several of the same: hold shift.
                if c.id.is_none() && shift {
                    me.grip = Grip::Carry(c);
                }
                return;
            }
            me.grip = Grip::Carry(c);
        }
    }
    me.cable_ends = match &me.grip {
        Grip::Cable(lead) => {
            let there = match looked { Some(Hit::Spot { id, spot, .. }) => reach::jack(&session.studio, id, spot).map(|j| j.0 + j.1 * 0.03), _ => None };
            me.touch = there.unwrap_or(me.from + me.dir * me.look.map_or(0.7, |l| (l.0 - 0.06).clamp(0.25, 0.8)));
            lead.ends.iter().filter_map(|e| Some((reach::jack(&session.studio, e.0, e.1)?.0, me.touch))).next()
        }
        _ => None,
    };
    if pulling && me.cable_ends.is_none() {
        // The module it was plugged into is gone.
        me.grip = Grip::None;
    }
}

/// What real keyboards and controllers do: play an instrument, or turn what they are linked to.
fn plugged_in(me: &mut Me, session: &mut Session, sound: &mut Sound, reach: &Reach, midi: &Midi) {
    let Ok(rx) = midi.heard.lock() else { return };
    if me.learn.is_some_and(|l| me.clock > l.2) {
        me.learn = None;
        session.notes.push("NOTHING MOVED: NOT LINKED".into());
    }
    // (A fader says a lot in one frame: only where it ended up goes to everybody.)
    let mut turned: Vec<(Id, u16, f32)> = Vec::new();
    for (from, heard) in rx.try_iter() {
        if let Some((id, param, _)) = me.learn {
            let new = match (heard, param) {
                (Heard::Key { on: false, .. }, _) | (Heard::Turn { .. }, KEYS) => None,
                (_, KEYS) => Some(Link { from: from.to_string(), code: None, id, param: 0 }),
                _ => Some(Link { from: from.to_string(), code: Some(heard.code()), id, param }),
            };
            if let Some(new) = new {
                session.notes.push(match new.code { Some(c) => format!("LINKED: {} ON {from}", midi::code_name(c)), None => format!("{from} PLAYS THIS NOW, WHEREVER YOU ARE") });
                midi::link(&mut session.links, new);
                session.edits += 1;
                me.learn = None;
                sound.fx(Fx::PlugIn, None, 0.5);
            }
        }
        let code = heard.code();
        let linked: Vec<(Id, u16)> = session.links.iter().filter(|l| l.code == Some(code) && *l.from == *from).map(|l| (l.id, l.param)).collect();
        for (id, param) in &linked {
            let v = match heard { Heard::Key { on, .. } => on as u8 as f32, Heard::Turn { v, .. } => v };
            let Some((p, now)) = setting(&session.studio, *id, *param as usize) else { continue };
            match control(&session.studio, *id, Spot::Param(*param as usize)) {
                Some(Ctl::Knob { .. } | Ctl::Slider { .. }) => {
                    turned.retain(|t| (t.0, t.1) != (*id, *param));
                    turned.push((*id, *param, p.value(v)));
                }
                Some(Ctl::Button { .. }) => drop(session.act(Op::Param { id: *id, index: *param, value: (v > 0.5) as u8 as f32 }, sound)),
                // A button out there goes one further each time; a fader goes where it says.
                _ if v == 1.0 => drop(session.act_kept(vec![Op::Param { id: *id, index: *param, value: if now + 1.0 > p.max { p.min } else { now + 1.0 } }], sound)),
                _ if v > 0.0 && !matches!(heard, Heard::Key { .. }) && p.max - p.min > 1.0 => turned.push((*id, *param, p.value(v))),
                _ => {}
            }
        }
        let Heard::Key { note: key, on, vel, .. } = heard else { continue };
        if !on {
            if let Some(n) = me.midi.iter().position(|m| m.0 == key) {
                let (_, id, note) = me.midi.remove(n);
                me.note(id, note, false, 0.0, session, sound, reach);
            }
            continue;
        }
        if !linked.is_empty() {
            continue;
        }
        // (At the computer, its track is what is played.)
        let desk = me.desk;
        let plays = |id: &Id| session.studio.things.get(id).and_then(|t| if t.key == "computer" && desk == Some(*id) { Some((0, 128, false)) } else { keyboard(&t.key) });
        let own = session.links.iter().find(|l| l.code.is_none() && *l.from == *from).map(|l| l.id);
        let target = desk.filter(|id| plays(id).is_some()).or(own).filter(|id| plays(id).is_some()).or(me.play).or(me.look.map(|l| l.1.id()).filter(|id| plays(id).is_some())).or(me.instrument).filter(|id| plays(id).is_some()).or_else(|| session.studio.things.keys().find(|id| plays(id).is_some()).copied());
        if let Some((id, (from, n, pads))) = target.and_then(|id| Some((id, plays(&id)?))) {
            let note = if pads { (key % 36).min(n - 1) } else { let mut k = key as i32; while k < from as i32 { k += 12 } while k >= from as i32 + n as i32 { k -= 12 } k.max(0) as u8 };
            me.midi.push((key, id, note));
            me.note(id, note, true, vel, session, sound, reach);
        }
    }
    for (id, param, value) in turned {
        let op = Op::Param { id, index: param, value };
        if !me.wheel.is_some_and(|w| w.0 == id && w.1 == param as usize && me.clock - w.2 < 1.2) {
            let back = session.studio.undo(&op);
            session.keep(back);
        }
        me.wheel = Some((id, param as usize, me.clock));
        session.act(op, sound);
    }
}

/// Links what is looked at to the next thing that moves on a controller, or ends such a link.
fn learn(me: &mut Me, session: &mut Session, sound: &mut Sound) {
    if me.learn.take().is_some() {
        session.notes.push("NEVER MIND".into());
        return;
    }
    let Some((_, hit)) = me.look else { return };
    let id = hit.id();
    let param = match hit {
        Hit::Spot { spot: Spot::Param(n), .. } => n as u16,
        _ if session.studio.things.get(&id).is_some_and(|t| keyboard(&t.key).is_some()) => KEYS,
        _ => return session.notes.push("LOOK AT A KNOB, A SWITCH OR AN INSTRUMENT, THEN LINK IT".into()),
    };
    let before = session.links.len();
    session.links.retain(|l| l.id != id || if param == KEYS { l.code.is_some() } else { l.code.is_none() || l.param != param });
    sound.fx(Fx::Click, None, 0.4);
    if session.links.len() < before {
        session.edits += 1;
        session.notes.push("NOT LINKED ANY MORE".into());
        return;
    }
    me.learn = Some((id, param, me.clock + 20.0));
    session.notes.push(if param == KEYS { "NOW PRESS A KEY ON YOUR MIDI KEYBOARD" } else { "NOW MOVE A KNOB, FADER OR PAD ON YOUR CONTROLLER" }.into());
}

/// In place of a setting's number: the keys of an instrument.
const KEYS: u16 = u16::MAX;

/// The left button goes down on something.
/// `fresh`: a new cable, also from a jack that has some.
fn take_hold(me: &mut Me, looked: Option<Hit>, fresh: bool, session: &mut Session, sound: &mut Sound, reach: &Reach) {
    let Some(hit) = looked else { return };
    let at = me.from + me.dir * me.look.map_or(0.5, |l| l.0);
    me.touch = at;
    match hit {
        Hit::Key { id, note, vel } => {
            me.note(id, note, true, vel, session, sound, reach);
            me.grip = Grip::Key { id, note };
        }
        Hit::Spot { id, spot: spot @ Spot::Param(param), .. } => {
            let (Some((p, v)), Some(ctl)) = (setting(&session.studio, id, param), control(&session.studio, id, spot)) else { return };
            let op = |value: f32| Op::Param { id, index: param as u16, value };
            match ctl {
                Ctl::Knob { .. } | Ctl::Slider { .. } => me.grip = Grip::Knob { id, param, t: p.turn(v), back: session.studio.undo(&op(v)) },
                Ctl::Button { .. } => {
                    session.act(op(1.0), sound);
                    sound.fx(Fx::Click, Some(at), 0.4);
                    me.grip = Grip::Press { id, param };
                }
                Ctl::Steps { .. } => {
                    let value = 1.0 - v;
                    let back = session.studio.undo(&op(value));
                    session.act(op(value), sound);
                    sound.fx(Fx::Tick, Some(at), 0.4);
                    me.grip = Grip::Steps { value, back };
                }
                _ => {
                    let value = if v + 1.0 > p.max { p.min } else { v + 1.0 };
                    session.act_kept(vec![op(value)], sound);
                    sound.fx(Fx::Click, Some(at), 0.4);
                }
            }
        }
        Hit::Spot { id, spot: spot @ (Spot::In(_) | Spot::Out(_)), .. } => {
            if let Some(lead) = Lead::press(id, spot, fresh, me.cable_color, me.clock, session, sound) {
                if lead.all.is_empty() { sound.fx(Fx::PlugIn, Some(at), 0.3) } else { sound.fx(Fx::PlugOut, Some(at), 0.5) }
                me.grip = Grip::Cable(Box::new(lead));
            }
        }
        Hit::Cable { to, near } => {
            // Pulled out at the nearer end, the other stays in.
            let Some(c) = session.studio.cables.get(&to).copied() else { return };
            let home = if near { (to.0, Spot::In(to.1 as usize)) } else { (c.from.0, Spot::Out(c.from.1 as usize)) };
            if let Some(lead) = Lead::pull(vec![(to, c)], home, me.clock, session, sound) {
                sound.fx(Fx::PlugOut, Some(at), 0.5);
                me.grip = Grip::Cable(Box::new(lead));
            }
        }
        Hit::Spot { id, spot: Spot::Power, .. } => flip(id, session, sound),
        Hit::Spot { id, spot: Spot::Play, .. } => start_stop(me, id, session, sound),
        Hit::Spot { id, spot: Spot::Well(n), .. } => {
            let tape = session.studio.things.iter().find(|(_, t)| t.key == "tape" && matches!(t.place, Place::Rack { rack, x, .. } if rack == id && x as usize == n)).map(|t| *t.0);
            match tape {
                Some(tape) => pick_up(me, tape, session, sound),
                None => session.notes.push("NO CASSETTE IN IT. TAKE ONE IN YOUR HAND AND PUT IT HERE".into()),
            }
        }
        Hit::Body { id } if session.studio.things.get(&id).is_some_and(|t| t.key == "tape") => pick_up(me, id, session, sound),
        Hit::Spot { id, .. } | Hit::Body { id } => {
            if session.studio.things.get(&id).is_some_and(|t| t.key == "theremin") {
                let near = [1.6, 0.6];
                session.act(Op::Near { id, near }, sound);
                me.grip = Grip::Air { id, near };
            } else if !matches!(looked, Some(Hit::Spot { .. })) && session.studio.things.get(&id).is_some_and(|t| keyboard(&t.key).is_some()) {
                play_it(me, id, session, sound);
            } else if session.studio.things.get(&id).and_then(|t| find(&t.key)).is_some_and(|i| i.module().is_none() || i.trick) {
                use_thing(me, id, session, sound);
            }
        }
    }
}

/// Hands on the keys: from now on the keyboard is an instrument.
fn play_it(me: &mut Me, id: Id, session: &mut Session, sound: &mut Sound) {
    wake(id, session, sound);
    (me.play, me.instrument) = (Some(id), Some(id));
    let runs = session.studio.starter(id).is_some();
    session.notes.push(format!("YOU PLAY IT NOW{}. ENTER: STOP", if runs { ". SPACE: ITS OWN BEAT" } else { "" }));
}

/// Takes a cassette in the hand, out of whatever it is in.
fn pick_up(me: &mut Me, id: Id, session: &mut Session, sound: &mut Sound) {
    let Some(thing) = session.studio.things.get(&id).cloned() else { return };
    if !session.may(1) {
        return session.notes.push("THE HOST ALLOWS LISTENING ONLY".into());
    }
    let at = reach::place(&session.studio, id).unwrap_or_default();
    sound.fx(if matches!(thing.place, Place::Rack { .. }) { Fx::Clunk } else { Fx::Lift }, Some(at.translation), 0.5);
    let turn = match thing.place { Place::Room { yaw, .. } => yaw, _ => -me.yaw };
    me.grip = Grip::Carry(Box::new(Carried::new(thing, Some(id), turn, at)));
}

/// Turns gear round on its spot, or the rack it is in, to get at the plugs behind it.
pub fn turn_round(studio: &Studio, id: Id) -> Vec<Op> {
    let id = cords::holder(studio, id);
    match studio.things.get(&id).map(|t| (t.place, find(&t.key))) {
        Some((Place::Room { at, yaw }, Some(item))) if item.on == On::Floor => move_ops(studio, id, Place::Room { at, yaw: (yaw + PI).rem_euclid(TAU) }),
        _ => vec![],
    }
}

/// One key, one thing.
fn short_keys(me: &mut Me, keys: &ButtonInput<KeyCode>, shift: bool, ctrl: bool, menu: &mut Menu, session: &mut Session, sound: &mut Sound) {
    use KeyCode::*;
    // (Recording is the menu's.)
    let asked = me.asked.take_if(|k| *k != KeyR);
    let tap = |k: KeyCode| keys.just_pressed(k) || asked == Some(k);
    let target = me.look.map(|l| l.1.id());
    let carrying = matches!(me.grip, Grip::Carry(_));
    if me.arcade.is_some() {
        if tap(Escape) || tap(Tab) || tap(KeyE) {
            crate::arcade::leave(me, session, sound);
        }
        return;
    }
    if tap(KeyQ) && !ctrl && !carrying {
        let far = me.look.map(|l| l.0).or_else(|| room::meet(session.studio.room.size, me.from, me.dir).map(|h| h.0)).unwrap_or(3.0);
        me.ping = Some((me.from + me.dir * far, me.clock + 4.0));
        sound.fx(Fx::Pop, Some(me.from + me.dir * far), 0.4);
    }
    if ctrl {
        if tap(KeyZ) || tap(KeyY) {
            if !matches!(me.grip, Grip::None) {
                me.let_go(session, sound);
            }
            let redo = shift || tap(KeyY);
            if session.step_back(redo, sound) {
                sound.fx(if redo { Fx::Put } else { Fx::Lift }, None, 0.4);
            } else {
                session.notes.push(if redo { "NOTHING TO DO AGAIN" } else { "NOTHING TO TAKE BACK" }.into());
            }
        }
        if tap(KeyS) {
            menu.keep(session, sound, false);
            session.notes.push(if session.is_guest() { "THE HOST KEEPS THIS STUDIO. TAKE A COPY HOME: MENU, STUDIOS" } else { "SAVED" }.into());
        }
        return;
    }
    if tap(KeyM) {
        learn(me, session, sound);
    }
    if tap(Tab) {
        me.free = !me.free;
    }
    if tap(KeyL) {
        me.thin = (me.thin + 1) % 4;
        session.notes.push(["CABLES HANG FREELY", "TIDY: CABLES RUN ALONG THE EDGES, TIED TOGETHER", "ONLY THE CABLES OF WHAT YOU LOOK AT", "NO CABLES"][me.thin as usize].into());
    }
    if tap(F5) {
        me.third = !me.third;
    }
    if tap(KeyP) {
        let plays = session.studio.plays();
        match target.filter(|id| !shift && asked.is_none() && session.studio.things.get(id).and_then(|t| find(&t.key)).is_some_and(|i| i.module().is_some() || matches!(i.what, What::Rack { .. }))) {
            Some(id) => start_stop(me, id, session, sound),
            // Everything, or nothing any more.
            None if plays || shift || asked.is_some() => {
                session.act(Op::Play { playing: !plays }, sound);
                sound.fx(Fx::Click, None, 0.3);
                session.notes.push(if plays { "EVERYTHING STOPS" } else { "EVERYTHING PLAYS" }.into());
            }
            None => session.notes.push("LOOK AT A MACHINE AND PRESS P. SHIFT + P STARTS EVERYTHING".into()),
        }
    }
    if tap(KeyO) {
        match target.filter(|id| has_switch(&session.studio, *id)) {
            Some(id) => flip(id, session, sound),
            None => session.notes.push("LOOK AT SOMETHING WITH A SWITCH".into()),
        }
    }
    for (step, k) in [(-1.0, BracketLeft), (1.0, BracketRight)] {
        if tap(k) {
            let by = step * if shift { 10.0 } else { 1.0 };
            // That of what is looked at, or of everything.
            let who = target.map(|id| session.studio.starter(id).unwrap_or(id)).filter(|id| session.studio.things.get(id).is_some_and(|t| crate::studio::time_of(&t.key).has_tempo()));
            match who.and_then(|id| Some((id, session.studio.things.get(&id)?))) {
                Some((id, t)) => {
                    let (playing, bpm) = (t.playing, (t.bpm + by).round());
                    session.act(Op::Run { id, playing, bpm }, sound);
                }
                None => {
                    let bpm = (session.studio.bpm + by).round();
                    session.act(Op::Pace(bpm), sound);
                    session.notes.push(format!("EVERYTHING AT {:.0} BPM", session.studio.bpm));
                }
            }
        }
    }
    for (n, k) in [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8].into_iter().enumerate() {
        if tap(k) {
            me.emote = if me.emote == Some(n as u8) { None } else { Some(n as u8) };
            if me.emote.is_some() {
                session.notes.push(EMOTES[n].into());
            }
        }
    }
    if tap(KeyH) {
        // The box looked at, or the nearest one.
        let at = me.at;
        let place = |id: &Id| reach::place(&session.studio, *id).map_or(99.0, |p| p.translation.distance(at));
        let near = session.studio.things.iter().filter(|(_, t)| t.key == "phones").map(|(id, _)| *id).min_by(|a, b| place(a).total_cmp(&place(b)));
        let looked = target.filter(|id| session.studio.things.get(id).is_some_and(|t| t.key == "phones"));
        wear(me, looked.or(near), session, sound);
    }
    if tap(KeyK) && matches!(me.grip, Grip::None | Grip::Cable(_)) && let Some(id) = target {
        let mut ops = turn_round(&session.studio, id);
        if !session.may(2) {
            ops.truncate(1);
        }
        if ops.is_empty() {
            session.notes.push("THAT ONE DOES NOT TURN".into());
        } else {
            session.act_kept(ops, sound);
            sound.fx(Fx::Lift, me.look.map(|l| me.from + me.dir * l.0), 0.5);
        }
        return;
    }
    if carrying || !matches!(me.grip, Grip::None) {
        return;
    }
    if tap(Escape) {
        if me.free { me.free = false } else { menu.open_main() }
        return;
    }
    if tap(KeyB) {
        menu.open_shop();
        return;
    }
    if tap(KeyT) || tap(Enter) {
        menu.open_chat();
        return;
    }
    if tap(F1) {
        menu.open_help();
        return;
    }
    let Some(id) = target else { return };
    if let Some((_, Hit::Cable { to, .. })) = me.look {
        let Some(c) = session.studio.cables.get(&to).copied() else { return };
        if tap(KeyX) || tap(Delete) {
            session.act_kept(vec![Op::Unplug { to }], sound);
            sound.fx(Fx::PlugOut, Some(me.from + me.dir), 0.5);
        } else if tap(KeyV) {
            session.act_kept(vec![Op::Plug { from: c.from, to, color: (c.color + 1) % panel::CABLES.len() as u8 }], sound);
            sound.fx(Fx::Tick, None, 0.4);
        }
        return;
    }
    let Some(thing) = session.studio.things.get(&id).cloned() else { return };
    let Some(item) = find(&thing.key) else { return };
    if tap(KeyE) && matches!(item.key, "whiteboard" | "stand_music" | "tape") {
        menu.open_board(id, &thing.words);
        return;
    }
    if tap(KeyE) && !use_thing(me, id, session, sound) {
        if keyboard(&thing.key).is_some() {
            play_it(me, id, session, sound);
        } else if tumble::light(item) && item.module().is_none() {
            return pick_up(me, id, session, sound);
        }
    }
    if tap(KeyF) {
        if keyboard(&thing.key).is_some() {
            play_it(me, id, session, sound);
        } else {
            session.notes.push("THAT HAS NO KEYS TO PLAY".into());
        }
    }
    let build = tap(KeyG) || tap(KeyX) || tap(Delete) || tap(KeyV) || tap(KeyN);
    if tap(KeyG) && (thing.key == "tape" || tumble::light(item) && item.module().is_none()) {
        return pick_up(me, id, session, sound);
    }
    if build && !session.may(2) {
        session.notes.push("THE HOST ALLOWS PLAYING HERE, NOT BUILDING".into());
        return;
    }
    let turn = match thing.place { Place::Room { yaw, .. } => yaw, _ => 0.0 };
    let carried = |id: Option<Id>| Grip::Carry(Box::new(Carried::new(Thing { lean: None, ..thing.clone() }, id, turn, reach::place(&session.studio, thing_id(id, target)).unwrap_or_default())));
    if tap(KeyG) {
        me.grip = carried(Some(id));
        sound.fx(Fx::Lift, None, 0.5);
    } else if tap(KeyN) {
        me.grip = carried(None);
        sound.fx(Fx::Pop, None, 0.4);
    } else if tap(KeyX) || tap(Delete) {
        if matches!(item.what, What::Rack { .. } | What::Bay { .. }) && !session.studio.inside(id).is_empty() && !shift {
            session.notes.push("THERE IS GEAR IN IT. SHIFT + X TAKES ALL OF IT AWAY".into());
        } else {
            let ops = remove_ops(&session.studio, id);
            session.act_kept(ops, sound);
            sound.fx(Fx::Pop, me.look.map(|l| me.from + me.dir * l.0), 0.5);
        }
    } else if tap(KeyV) {
        let most = if item.glows() { GLOWS.len() } else { COLORS.len() } as u8;
        let color = if shift { (thing.color + most - 1) % most } else { (thing.color + 1) % most };
        session.act_kept(vec![Op::Paint { id, color }], sound);
        sound.fx(Fx::Tick, None, 0.4);
    }
}

fn thing_id(id: Option<Id>, target: Option<Id>) -> Id {
    id.or(target).unwrap_or(0)
}

/// What only this player sees: the cable in hand, a ring round what is pointed at, and new
/// things before they are put down.
#[derive(Resource, Default)]
pub struct Shades {
    ring: Option<Entity>,
    /// Round both ends of cables that are looked for.
    marks: Vec<Entity>,
    cord: Option<Entity>,
    ghost: Option<(String, u8, Entity)>,
}

#[allow(clippy::too_many_arguments)]
pub fn shades(mut commands: Commands, mut shades: ResMut<Shades>, me: Res<Me>, menu: Res<Menu>, session: Res<Session>, reach: Res<Reach>, looks: Option<Res<Looks>>, mut stage: ResMut<Stage>, mut plates: ResMut<Plates>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>, mut places: Query<(&mut Transform, &mut Visibility)>) {
    let Some(looks) = looks else { return };
    // The ring.
    let ring = *shades.ring.get_or_insert_with(|| {
        let mut s = Shape::default();
        let bend: Vec<Vec3> = (0..=40).map(|k| { let a = k as f32 / 40.0 * TAU; Vec3::new(a.cos(), a.sin(), 0.0) }).collect();
        s.tube(Glow, &bend, |_| 0.05, 6, Vec3::new(1.0, 0.93, 0.8) * 1.6);
        commands.spawn((Mesh3d(meshes.add(s.raw())), MeshMaterial3d(looks.finish[Glow as usize].clone()), Transform::IDENTITY, Visibility::Hidden, NotShadowCaster, NotShadowReceiver)).id()
    });
    let mut at = None;
    if !menu.busy()
        && let Some((_, Hit::Spot { id, spot, .. })) = me.look
        && let Some(p) = reach.side(id, spot)
        && let Some(place) = p.face().places.iter().find(|q| q.spot == spot)
    {
        let r = match place.ctl {
            Ctl::Knob { big: true, .. } => Some(1.02),
            Ctl::Knob { .. } | Ctl::In(_) | Ctl::Out(_) => Some(0.53),
            Ctl::Button { .. } | Ctl::Toggle { .. } | Ctl::Switch { .. } => Some(0.5),
            _ => None,
        };
        let (x, y) = panel::knob_mid(place);
        at = r.map(|r| Transform { translation: p.point(x, y) + p.out() * 0.003, rotation: p.at.rotation, scale: Vec3::splat(r * p.cell) });
    }
    if let Ok((mut t, mut v)) = places.get_mut(ring) {
        v.set_if_neq(if at.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let Some(at) = at {
            *t = at;
        }
    }
    // What a cable joins, lit up: the one looked at, those of the jack looked at, the one looked for.
    stage.bright.clear();
    if !menu.busy() && !matches!(me.grip, Grip::Cable(_) | Grip::Carry(_)) {
        match me.look {
            Some((_, Hit::Cable { to, .. })) => stage.bright.push(to),
            Some((_, Hit::Spot { id, spot: Spot::In(n), .. })) => stage.bright.push((id, n as u8)),
            Some((_, Hit::Spot { id, spot: Spot::Out(n), .. })) => stage.bright.extend(session.studio.cables.iter().filter(|(_, c)| c.from == (id, n as u8)).map(|(to, _)| *to)),
            _ => {}
        }
    }
    stage.bright.extend(me.found.filter(|f| f.1 > me.clock).map(|f| f.0));
    let mut ends: Vec<(Id, Spot)> = stage.bright.iter().filter_map(|to| Some((to, session.studio.cables.get(to)?))).flat_map(|(to, c)| [(to.0, Spot::In(to.1 as usize)), (c.from.0, Spot::Out(c.from.1 as usize))]).collect();
    ends.dedup();
    while shades.marks.len() < ends.len().min(16) {
        let mut s = Shape::default();
        let bend: Vec<Vec3> = (0..=30).map(|k| { let a = k as f32 / 30.0 * TAU; Vec3::new(a.cos(), a.sin(), 0.0) }).collect();
        s.tube(Glow, &bend, |_| 0.09, 6, Vec3::new(1.0, 0.8, 0.4) * 2.2);
        shades.marks.push(commands.spawn((Mesh3d(meshes.add(s.raw())), MeshMaterial3d(looks.finish[Glow as usize].clone()), Transform::IDENTITY, Visibility::Hidden, NotShadowCaster, NotShadowReceiver)).id());
    }
    let beat = 1.0 + 0.12 * (me.clock * 6.0).sin();
    for (n, mark) in shades.marks.iter().enumerate() {
        let jack = ends.get(n).and_then(|(id, spot)| reach::jack(&session.studio, *id, *spot));
        if let Ok((mut t, mut v)) = places.get_mut(*mark) {
            v.set_if_neq(if jack.is_some() { Visibility::Visible } else { Visibility::Hidden });
            if let Some((at, out)) = jack {
                *t = Transform { translation: at + out * 0.004, rotation: Quat::from_rotation_arc(Vec3::Z, out), scale: Vec3::splat(0.0165 * beat) };
            }
        }
    }
    // The cable.
    let had = shades.cord.take();
    if let (Some((_, b)), Grip::Cable(lead)) = (me.cable_ends, &me.grip) {
        let back = match me.look { Some((_, Hit::Spot { id, spot: spot @ (Spot::In(_) | Spot::Out(_)), .. })) => reach.side(id, spot).map_or(-me.dir, |p| p.out()), _ => -me.dir };
        // Several are held like a bunch of flowers.
        let side = back.cross(Vec3::Y).normalize_or(Vec3::X) * PLUG_APART;
        let middle = (lead.ends.len() as f32 - 1.0) * 0.5;
        let mut mesh: Option<Mesh> = None;
        for (n, (id, spot, color)) in lead.ends.iter().enumerate() {
            let Some(a) = reach::jack(&session.studio, *id, *spot) else { continue };
            let b = (b - back * 0.03 + side * (n as f32 - middle), back);
            let one = panel::cable(a, b, &cords::hang(a, b, 0.0), &[], crate::ink::hex(panel::CABLES[*color as usize % panel::CABLES.len()]));
            match &mut mesh { Some(all) => drop(all.merge(&one)), None => mesh = Some(one) }
        }
        let mesh = meshes.add(mesh.unwrap_or_else(|| Shape::default().raw()));
        let e = had.unwrap_or_else(|| commands.spawn((Transform::IDENTITY, MeshMaterial3d(looks.finish[Satin as usize].clone()), AsItIs)).id());
        commands.entity(e).insert(Mesh3d(mesh));
        shades.cord = Some(e);
    } else if let Some(e) = had {
        commands.entity(e).despawn();
    }
    // What is carried.
    stage.carried.clear();
    stage.thin = (me.thin, if me.thin == 2 { me.look.map(|l| l.1.id()) } else { None });
    let mut wanted = None;
    if let Grip::Carry(c) = &me.grip {
        match c.id {
            Some(id) => {
                stage.carried.push((id, c.at));
                if let Some(old) = reach::place(&session.studio, id) {
                    let shift = c.at.compute_affine() * old.compute_affine().inverse();
                    for other in along(&session.studio, id) {
                        if let Some(p) = reach::place(&session.studio, other) {
                            stage.carried.push((other, Transform::from_matrix((shift * p.compute_affine()).into())));
                        }
                    }
                }
            }
            None => wanted = Some((c.thing.key.clone(), c.thing.color, c.at)),
        }
    }
    if let Some((key, color, e)) = shades.ghost.take() {
        match &wanted {
            Some((k, c, at)) if *k == key && *c == color => {
                if let Ok((mut t, _)) = places.get_mut(e) {
                    *t = *at;
                }
                shades.ghost = Some((key, color, e));
            }
            _ => commands.entity(e).despawn(),
        }
    }
    if let (None, Some((key, color, at))) = (&shades.ghost, wanted)
        && let Some(item) = find(&key)
    {
        let e = stage::spawn(&mut commands, &mut stage, &mut plates, &looks, (&mut meshes, &mut materials, &mut images), Id::MAX, item, color, at);
        shades.ghost = Some((key, color, e));
    }
}

/// The camera goes where the eyes are.
#[allow(clippy::too_many_arguments)]
pub fn eyes(time: Res<Time>, me: Res<Me>, settings: Res<Settings>, session: Res<Session>, script: Option<Res<Script>>, mut cameras: Query<(&mut Transform, &mut Projection), With<crate::app::Eye>>, mut lean: Local<(f32, Vec3, Quat)>) {
    for (mut at, mut lens) in &mut cameras {
        let (place, turn, fov) = match script.as_ref().and_then(|s| s.nailed) {
            Some((p, yaw, pitch, fov)) => (p, Quat::from_euler(EulerRot::YXZ, -yaw, pitch, 0.0), fov),
            None => {
                let turn = me.turn();
                let mut p = me.eyes();
                if me.third {
                    let back = turn * Vec3::Z;
                    let far = room::meet(session.studio.room.size, p, back).map_or(2.4, |m| (m.0 - 0.2).clamp(0.1, 2.4));
                    p += back * far + Vec3::Y * 0.1;
                }
                // Down to a screen or a board, and up again.
                let fov = settings.fov.to_radians();
                let aspect = if let Projection::Perspective(p) = &*lens { p.aspect_ratio } else { 1.6 };
                let seat = me.desk.or(me.arcade).and_then(|id| crate::together::view(&session.studio, id, session.me, fov, aspect));
                lean.0 = (lean.0 + time.delta_secs() * if seat.is_some() { 2.8 } else { -3.6 }).clamp(0.0, 1.0);
                if let Some(s) = seat { (lean.1, lean.2) = s }
                let k = lean.0 * lean.0 * (3.0 - 2.0 * lean.0);
                let (p, turn) = if k > 0.0 { (p.lerp(lean.1, k), turn.slerp(lean.2, k)) } else { (p, turn) };
                (p, turn, fov * (1.0 - 0.6 * me.zoom))
            }
        };
        *at = Transform::from_translation(place).with_rotation(turn);
        if let Projection::Perspective(p) = &mut *lens {
            p.fov = fov;
        }
    }
}

/// Everybody else is there too, and in a mirror of one's own making this player.
#[derive(Component)]
pub struct Someone(pub u8);

#[allow(clippy::too_many_arguments)]
pub fn others(mut commands: Commands, session: Res<Session>, me: Res<Me>, script: Option<Res<Script>>, looks: Option<Res<Looks>>, mut wardrobe: ResMut<people::Wardrobe>, mut meshes: ResMut<Assets<Mesh>>, mut robots: Query<(Entity, &mut people::Robot)>, sound: Res<Sound>) {
    let Some(looks) = looks else { return };
    let seen = me.third || script.is_some_and(|s| s.nailed.is_some());
    let mut all: Vec<(u8, Pose)> = session.poses.iter().filter(|p| p.0 != session.me).copied().collect();
    if seen {
        all.push((session.me, me.pose()));
    }
    for (e, mut r) in &mut robots {
        let person = session.people.iter().find(|p| p.who == r.who);
        match (all.iter().find(|p| p.0 == r.who), person) {
            (Some((_, pose)), Some(p)) if p.style == r.style => {
                r.goal = *pose;
                r.name.clone_from(&p.name);
                r.loud = sound.level[0].max(sound.level[1]);
            }
            _ => people::leave(&mut commands, e, &r),
        }
    }
    for (who, pose) in all {
        if !robots.iter().any(|r| r.1.who == who)
            && let Some(p) = session.people.iter().find(|p| p.who == who)
        {
            people::spawn(&mut commands, &mut wardrobe, &looks, &mut meshes, who, &p.name, p.style, pose);
        }
    }
}

/// Whether a key press is worth a line at the bottom of the screen: what is looked at, and what
/// can be done with it.
pub fn words(me: &Me, session: &Session) -> Option<(String, String)> {
    if me.desk.or(me.arcade).is_some() {
        return None;
    }
    let studio = &session.studio;
    if let Grip::Carry(c) = &me.grip {
        let item = find(&c.thing.key)?;
        return Some((item.name.into(), if c.place.is_some() { if tumble::light(item) { "CLICK: PUT IT THERE   WHEEL, X: TURN   HOLD RIGHT: SPIN IT   HOLD F: THROW   G: DROP   V: COLOUR   ESC: PUT BACK" } else { "CLICK: PUT IT THERE   WHEEL: TURN   V: COLOUR   SHIFT: MORE THAN ONE   ESC: PUT BACK" }.into() } else if tumble::light(item) { "HOLD F: THROW, LONGER IS FURTHER   CLICK: DROP   HOLD RIGHT: SPIN IT   X: TIP IT OVER   ESC: PUT BACK".into() } else if matches!(item.what, What::Module(_)) { "POINT AT AN EMPTY PLACE IN A RACK".into() } else if matches!(item.what, What::Unit(_)) { "POINT AT AN EMPTY PLACE IN A 19 INCH RACK".into() } else { "NO ROOM FOR IT THERE".into() }));
    }
    let jack_name = |id: Id, spot: Spot| {
        let t = studio.things.get(&id)?;
        let item = find(&t.key)?;
        let c = &reach::counts()[item.module()?];
        Some(match spot { Spot::In(n) => format!("{}: {}", item.name, c.ins.get(n)?), Spot::Out(n) => format!("{}: {}", item.name, c.outs.get(n)?), _ => return None })
    };
    let hit = me.look?.1;
    let id = hit.id();
    let thing = studio.things.get(&id)?;
    let item = find(&thing.key)?;
    if let Grip::Cable(lead) = &me.grip {
        let from = match lead.ends.as_slice() { [one] => jack_name(one.0, one.1).unwrap_or_default(), more => format!("{} CABLES", more.len()) };
        let to = match hit { Hit::Spot { id, spot, .. } => jack_name(id, spot).filter(|_| lead.fits(spot)), _ => None };
        let which = if lead.all.len() > 1 { "WHEEL: WHICH OF THEM   " } else { "" };
        let back = if lead.all.is_empty() { "ESC: NEVER MIND" } else { "ESC: PUT IT BACK   X: TAKE IT AWAY" };
        return Some((to.map_or(from.clone(), |to| format!("{from}  >  {to}")), format!("CLICK: PLUG IT IN   {which}{back}   V: COLOUR   K: TURN IT ROUND")));
    }
    Some(match hit {
        Hit::Spot { spot: spot @ Spot::Param(n), .. } => {
            let (p, v) = setting(studio, id, n)?;
            let how = match control(studio, id, spot)? {
                Ctl::Knob { .. } | Ctl::Slider { .. } => "DRAG OR WHEEL   SHIFT: FINER   MIDDLE CLICK: AS IT CAME   M: MIDI",
                Ctl::Button { .. } => "HOLD",
                Ctl::Steps { .. } => "CLICK, OR DRAW ACROSS",
                _ => "CLICK",
            };
            let linked = session.links.iter().find(|l| l.id == id && l.param as usize == n && l.code.is_some()).and_then(|l| l.code);
            (format!("{}   {}{}", p.name, p.show(v), linked.map_or(String::new(), |c| format!("   <  {}", midi::code_name(c)))), how.into())
        }
        Hit::Spot { spot: spot @ Spot::In(n), .. } => {
            let from = studio.cables.get(&(id, n as u8)).and_then(|c| jack_name(c.from.0, Spot::Out(c.from.1 as usize)));
            match from {
                Some(from) => (format!("{}  <  {from}", jack_name(id, spot)?), "CLICK: TAKE IT OUT".into()),
                None => (format!("{}  (IN)", jack_name(id, spot)?), "CLICK: START A CABLE".into()),
            }
        }
        Hit::Spot { spot: spot @ Spot::Out(n), .. } => {
            let to: Vec<String> = studio.cables.iter().filter(|(_, c)| c.from == (id, n as u8)).filter_map(|(to, _)| jack_name(to.0, Spot::In(to.1 as usize))).take(3).collect();
            (format!("{}  (OUT){}", jack_name(id, spot)?, if to.is_empty() { String::new() } else { format!("  >  {}", to.join(", ")) }), if to.is_empty() { "CLICK: START A CABLE" } else { "CLICK: TAKE IT OUT   SHIFT + CLICK: ONE MORE CABLE" }.into())
        }
        Hit::Cable { to, .. } => {
            let c = studio.cables.get(&to)?;
            (format!("{}  >  {}", jack_name(c.from.0, Spot::Out(c.from.1 as usize))?, jack_name(to.0, Spot::In(to.1 as usize))?), "CLICK: TAKE THIS END OUT   V: COLOUR   X: AWAY   L: TIDY".into())
        }
        Hit::Spot { spot: Spot::Power, .. } => (format!("{}: POWER {}", item.name, if studio.powered(id) { "ON" } else { "OFF" }), "CLICK".into()),
        Hit::Spot { spot: Spot::Play, .. } => {
            let time = session.time(id);
            let by = studio.clocked_by(id).and_then(|by| find(&studio.things.get(&by)?.key)).map_or(String::new(), |i| format!("   IN TIME WITH {}", i.name));
            (format!("{}: {}   {:.0} BPM{by}", item.name, if time.playing { "PLAYING" } else { "STOPPED" }, time.bpm), "CLICK   [: SLOWER   ]: FASTER".into())
        }
        Hit::Spot { spot: Spot::Well(n), .. } => {
            let tape = studio.things.values().find(|t| t.key == "tape" && matches!(t.place, Place::Rack { rack, x, .. } if rack == id && x as usize == n));
            match tape {
                Some(t) => (format!("CASSETTE  {}", t.words.lines().next().unwrap_or("")), "CLICK: TAKE IT OUT".into()),
                None => ("NO CASSETTE IN IT".into(), "BRING ONE HERE IN YOUR HAND, AND CLICK".into()),
            }
        }
        Hit::Key { .. } => (item.name.into(), if me.play.is_some() { "ENTER: STOP PLAYING   ARROWS: OCTAVE   SPACE: ITS BEAT" } else { "CLICK A KEY   F: PLAY   P: ITS BEAT   M: GIVE IT YOUR MIDI KEYBOARD" }.into()),
        _ => {
            let mut can = Vec::new();
            if item.seat.is_some() {
                can.push("E: SIT");
            } else if item.key == "phones" {
                can.push("H: HEADPHONES");
            } else if item.key == "theremin" {
                can.push("HOLD AND MOVE: PLAY");
            } else if matches!(item.key, "tv" | "oldtv" | "wallscreen" | "projector") {
                can.push("E: NEXT CHANNEL");
            } else if item.key == "tape" {
                can.extend(["CLICK: TAKE IT", "E: WRITE ON IT"]);
            } else if matches!(item.key, "whiteboard" | "stand_music") {
                can.push("E: WRITE");
            } else if matches!(item.key, "arcade" | "arcade_duo" | "arcade_table" | "pinball" | "football" | "pool") {
                can.push("E: PLAY");
            } else if item.key == "computer" {
                can.push("E: SIT DOWN AT IT");
            } else if matches!(item.key, "games_table" | "dartboard") {
                can.push("E: PLAY A GAME");
            } else if matches!(item.key, "vending" | "popcorn" | "water" | "tea" | "coffee") {
                can.push("E: HAVE ONE");
            } else if item.trick || item.glows() || item.key == "mug" {
                can.push("E: USE");
            }
            if keyboard(item.key).is_some() {
                can.push("F: PLAY");
            }
            if studio.starter(id).is_some() {
                can.push(if session.time(studio.starter(id).unwrap_or(id)).playing { "P: STOP" } else { "P: START" });
            } else if item.module().is_some_and(|m| reach::counts()[m].params.iter().any(|p| p.held && p.name.starts_with("PLAY"))) {
                can.push("P: PLAY AND STOP");
            }
            if has_switch(studio, id) {
                can.push(if studio.powered(id) { "O: OFF" } else { "O: ON" });
            }
            let root = studio.things.get(&cords::holder(studio, id)).and_then(|t| find(&t.key));
            if item.module().is_some() && root.is_some_and(|r| r.on == On::Floor) || matches!(item.what, What::Rack { .. } | What::Bay { .. }) {
                can.push("K: TURN IT ROUND");
            }
            can.extend(["G: MOVE", "N: ONE MORE", "V: COLOUR", "X: AWAY"]);
            let help = item.module().map(|m| modules::all()[m].help.to_uppercase()).unwrap_or_default();
            (if item.key == "tape" { format!("CASSETTE  {}", thing.words.lines().next().unwrap_or("")) } else if help.is_empty() { item.name.into() } else { format!("{}: {help}", item.name) }, can.join("   "))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{starts, studio::halves};

    /// Somebody takes a thing from the catalogue and puts it down: the next key they press is music.
    #[test]
    fn what_is_put_down_can_be_played_at_once() {
        let (mut s, mut sound, mut me) = (Session::default(), Sound::open(0, true), Me::default());
        s.enter(crate::starts::empty(), 0, &mut sound);
        let mut put = |key: &str, x: f32, me: &mut Me, s: &mut Session| {
            let id = s.new_id();
            assert!(s.act(Op::Add { id, thing: Thing::new(key, Place::Room { at: [x, 0.0, 0.0], yaw: 0.0 }).with_a_beat() }, &mut sound), "{key}");
            assert_eq!(s.newest(key), Some(id));
            placed(me, id, s, &mut sound);
            id
        };
        let amp = put("amp_clean", 0.0, &mut me, &mut s);
        assert_eq!(me.play, None);
        // Without a speaker of its own it is plugged in by itself.
        let guitar = put("guitar", 1.5, &mut me, &mut s);
        assert_eq!((me.play, s.studio.cables.iter().next().map(|(to, c)| (to.0, c.from.0))), (Some(guitar), Some((amp, guitar))));
        let poly = put("poly", -1.5, &mut me, &mut s);
        assert_eq!((me.play, s.studio.cables.len()), (Some(poly), 1));
        let drums = put("beatbox", 3.0, &mut me, &mut s);
        assert!(!s.studio.things[&drums].is_blank() && Thing::new("beatbox", Place::Room { at: [0.0; 3], yaw: 0.0 }).is_blank());
        // Switched off, then played: it wakes up.
        flip(poly, &mut s, &mut sound);
        assert!(!s.studio.powered(poly));
        play_it(&mut me, poly, &mut s, &mut sound);
        assert!(s.studio.powered(poly));
        // Only the one that is told to starts.
        start_stop(&mut me, drums, &mut s, &mut sound);
        assert!(s.studio.things[&drums].playing && s.studio.things.values().filter(|t| t.playing).count() == 1);
    }

    #[test]
    fn a_desk_takes_what_is_on_it_along() {
        let mut s = starts::night();
        let desk = *s.things.iter().find(|t| t.1.key == "desk_big").unwrap().0;
        let with = along(&s, desk);
        for key in ["fourtrack", "keys", "monitor", "pads", "mug"] {
            assert!(with.iter().any(|id| s.things[id].key == key), "{key} stays behind");
        }
        assert!(!with.iter().any(|id| ["chair", "sofa", "piano"].contains(&s.things[id].key.as_str())));
        let was = s.clone();
        let ops = move_ops(&s, desk, Place::Room { at: [0.5, 0.0, 1.0], yaw: PI });
        let mut back = Vec::new();
        for op in ops {
            back.splice(0..0, s.undo(&op));
            assert!(s.apply(&op), "{op:?}");
        }
        assert_eq!(along(&s, desk), with);
        back.iter().for_each(|op| assert!(s.apply(op)));
        assert_eq!(s, was);
    }

    /// A cassette recorded in one machine, carried by hand to another, plays there.
    #[test]
    fn a_tape_is_carried_from_one_machine_to_another() {
        let mut s = Session::default();
        let mut sound = Sound::open(0, true);
        let mut start = starts::empty();
        for (id, key, x) in [(1, "cassette", -1.0), (2, "player", 1.0)] {
            assert!(start.apply(&Op::Add { id, thing: Thing::new(key, Place::Room { at: [x, 0.0, 0.0], yaw: 0.0 }) }));
        }
        assert!(start.apply(&Op::Add { id: 3, thing: Thing::new("tape", Place::Rack { rack: 1, row: 0, x: 0 }) }));
        s.enter(start, 0, &mut sound);
        sound.reel(3).unwrap().fill(0, 0, &[12_000; 48_000]);
        let look_at = |s: &Session, id: Id| {
            let p = reach::panel(&s.studio, id).unwrap();
            let w = p.face().places.iter().find(|w| w.spot == Spot::Well(0)).unwrap();
            let to = p.point(w.x, w.y);
            let from = to + p.out() * 0.8 + Vec3::Z * 0.1;
            (from, (to - from).normalize())
        };
        let mut me = Me::default();
        let mut r = Reach::default();
        r.update(&s.studio);
        let (from, dir) = look_at(&s, 1);
        let (_, hit) = r.look(from, dir, 3.0, false).unwrap();
        take_hold(&mut me, Some(hit), false, &mut s, &mut sound, &r);
        let Grip::Carry(c) = &me.grip else { panic!("nothing in the hand: {hit:?}") };
        assert_eq!(c.id, Some(3));
        let (from, dir) = look_at(&s, 2);
        let (place, _, ok) = aim(&s.studio, find("tape").unwrap(), from, dir, 0.0, Some(3), false).unwrap();
        assert!(ok && place == Place::Rack { rack: 2, row: 0, x: 0 }, "{place:?}");
        assert!(s.act_kept(move_ops(&s.studio, 3, place), &mut sound));
        assert!(aim(&s.studio, find("tape").unwrap(), from, dir, 0.0, None, false).is_some_and(|a| !a.2), "two in one well");
        // And it is heard from there.
        sound.kept = Some(vec![]);
        sound.ears(Vec3::new(1.0, 1.0, 0.6), Quat::IDENTITY);
        sound.pump(0.1);
        let play = reach::counts()[find("player").unwrap().module().unwrap()].params.iter().position(|p| p.name == "PLAY").unwrap();
        s.act(Op::Param { id: 2, index: play as u16, value: 1.0 }, &mut sound);
        (0..20).for_each(|_| sound.pump(0.02));
        let peak = sound.kept.take().unwrap().iter().fold(0.0f32, |a, v| a.max(v.abs()));
        assert!(peak > 0.005, "silent: {peak}");
        // Turned round, its plugs are on the other side, and turned again it is as it was.
        let was = reach::jack(&s.studio, 2, Spot::Out(0)).unwrap();
        for _ in 0..2 { assert!(s.act_kept(turn_round(&s.studio, 2), &mut sound)) }
        assert!(reach::jack(&s.studio, 2, Spot::Out(0)).unwrap().0.distance(was.0) < 1e-3);
    }

    /// Whatever is carried and wherever one looks, it lands where the studio allows it.
    #[test]
    fn everything_can_be_put_somewhere() {
        let s = starts::night();
        for item in crate::things::items() {
            let mut landed = 0;
            for k in 0..240 {
                let (yaw, pitch) = (k as f32 * 0.41, (k % 13) as f32 * 0.2 - 1.2);
                let dir = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0) * Vec3::NEG_Z;
                if let Some((place, _, true)) = aim(&s, item, Vec3::new(-1.0, 1.5, 0.3), dir, 0.7, None, false) {
                    let mut t = s.clone();
                    assert!(t.apply(&Op::Add { id: 7777, thing: Thing::new(item.key, place) }), "{} at {place:?}", item.key);
                    landed += 1;
                }
            }
            // (There may be no more room for wide ones in the racks.)
            assert!(landed > 0 || halves(item.key).is_some_and(|w| w > 30) || matches!(item.what, What::Unit(_)), "{} finds no place", item.key);
        }
    }
}
