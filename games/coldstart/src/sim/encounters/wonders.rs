//! Those that move, fall, blow or shine: what comes past out of the fog, and what stands in it.

use super::{Act, Deal, Encounter, Later, round};
use crate::{
    data::{cues::Cue, foes::Kind, stuff::{Rare, Stuff}},
    sim::{body::{flat, toward, xz}, game::{Game, Tell}, loot::Loot, world::level_at},
};
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Seconds the sky stays out of order.
pub(super) const STORMS_FOR: f32 = 24.0;
/// Seconds from a ring on the ground to what comes down in it.
pub const RING_WARNS: f32 = 1.3;
/// Radians a second the light goes round, how far it reaches, and half of how wide it is.
pub(super) const LIGHT_TURNS: f32 = 0.75;
pub(super) const LIGHT_REACH: f32 = 14.0;
pub(super) const LIGHT_WIDE: f32 = 0.2;

impl Game {
    /// Straight on, at this pace, as things do that have wheels. True where the way ends.
    fn rolls_on(&mut self, e: &mut Encounter, pace: f32, dt: f32) -> bool {
        let d = xz(e.spot(0) - e.at);
        if d.length() < pace * dt * 2.0 { e.vel = Vec3::ZERO; return true }
        let way = d.normalize_or(Vec2::X);
        if (e.vel.length() - pace).abs() > 0.5 { self.meets_changed = true }
        e.vel = Vec3::new(way.x, 0.0, way.y) * pace;
        e.at += e.vel * dt;
        e.at.y = self.places.ground(e.at.x, e.at.z);
        e.yaw = toward(way);
        false
    }
    /// The same through the air: over the roofs on the way, and not through them.
    pub(super) fn flies_on(&mut self, e: &mut Encounter, pace: f32, dt: f32) -> bool {
        /// Metres ahead at which it sees a roof, metres it keeps above it, and metres a second it climbs and comes down.
        const AHEAD: [f32; 3] = [0.0, 7.0, 14.0];
        const ABOVE: f32 = 4.0;
        const CLIMBS: f32 = 4.0;
        const COMES_DOWN: f32 = 1.2;
        /// Metres up to which there may be a roof, and how wide it looks for one.
        const HIGHEST: f32 = 60.0;
        const WIDE: f32 = 1.5;
        let y = e.at.y;
        let over = self.rolls_on(e, pace, dt);
        let way = e.vel.normalize_or_zero();
        let roof = AHEAD.map(|m| self.places.support(e.at + way * m, WIDE, HIGHEST)).into_iter().fold(f32::MIN, f32::max);
        let want = (roof + ABOVE).max(e.at.y + super::OVERHEAD);
        e.at.y = y + (want - y).clamp(-COMES_DOWN * dt, CLIMBS * dt);
        over
    }
    /// Whoever is in front of it is thrown aside.
    fn runs_down(&mut self, e: &Encounter, front: f32, reach: f32, harm: f32) {
        const EVERY: u64 = 14;
        if !self.steps.is_multiple_of(EVERY) { return }
        let f = flat(e.yaw);
        let at = e.at + Vec3::new(f.x, 0.0, f.y) * front;
        if self.ones().iter().any(|o| xz(o.at - at).length() < reach) || self.foes.iter().any(|o| o.alive() && xz(o.at - at).length() < reach) { let push = Vec3::new(f.x * 9.0 - f.y * 4.0, 3.0, f.y * 9.0 + f.x * 4.0); self.shoves(at, reach, harm, push); self.sounds(Cue::Crash, at) }
    }

    /// It keeps a little ahead, and somewhere it stops.
    pub(super) fn lamp_ahead(&mut self, e: &mut Encounter, d: Deal) {
        const SEES: f32 = 16.0;
        const KEEPS: f32 = 9.0;
        const PACE: f32 = 7.2;
        const THERE: f32 = 3.5;
        let Deal::Step(dt) = d else { return };
        let (one, near) = self.nearest(e.at);
        match e.act {
            Act::Waits => if near < SEES { self.sounds(Cue::Ding, e.at); self.goes_to(e, Act::Begun) },
            Act::Begun => {
                let to = e.spot(0);
                if near < KEEPS { if self.walks_to(e, to, PACE, dt) { self.goes_to(e, Act::Ends) } } else if e.vel != Vec3::ZERO { e.vel = Vec3::ZERO; self.meets_changed = true }
                if self.steps.is_multiple_of(360) { self.sounds(Cue::Ding, e.at) }
            }
            Act::Ends if near < THERE => {
                let at = e.at;
                match e.fate {
                    0 => { self.pays(at, 2, Rare::Fine, 110.0); self.closes(e, "IT GOES OUT. UNDER IT SOMETHING WAS HIDDEN, WELL, BY SOMEBODY AFRAID.") }
                    1 => { self.lets_out(e, Kind::Angler, 1, at, one.who); self.closes(e, "THE LIGHT IS ON A STALK. THE STALK IS ON A HEAD.") }
                    2 => { self.remembers(e); self.pays(at, 1, Rare::Good, 60.0); self.closes(e, "A NAME IS SCRATCHED HERE, AND A DATE. THE LIGHT STANDS OVER IT, AND THEN IT DOES NOT.") }
                    _ => { for i in 0..3 { let to = round(at, i as f32 * 2.1, 10.0); self.star(to) } self.thank(at, 80.0); self.closes(e, "IT GOES UP, AND UP. SOMETHING UP THERE ANSWERS. STAND STILL.") }
                }
            }
            _ => {}
        }
    }

    /// Fate 0 goes through, 1 stops and lets one on, 2 stops and lets them out, 3 has room for luggage and
    /// no driver to mind it. `n[0]`: it has stopped once.
    pub(super) fn night_bus(&mut self, e: &mut Encounter, d: Deal) {
        const PACE: f32 = 13.0;
        const STOPS_FOR: f32 = 14.0;
        const HARM: f32 = 26.0;
        let Deal::Step(dt) = d else {
            if let (Deal::Used(who, _), Act::Turns) = (d, e.act) {
                self.tell_one(who, Tell::Mend(400.0));
                self.pays(e.spot(1), 1, Rare::Good, 90.0);
                self.sounds(Cue::Start, e.at);
                self.says(e, "THE SEAT IS WARM. SOMEBODY ELSE'S HAT IS ON IT. NOBODY ASKS FOR A TICKET.");
                self.goes_to(e, Act::Ends);
            }
            return;
        };
        match e.act {
            Act::Waits | Act::Ends => {
                let (_, near) = self.nearest(e.at);
                if e.act == Act::Waits && near < 32.0 && self.steps.is_multiple_of(50) { self.sounds(Cue::Horn, e.at) }
                self.runs_down(e, 3.6, 2.1, HARM);
                if self.rolls_on(e, PACE, dt) { self.sounds(Cue::Crash, e.at); self.spills(e.at, Stuff::Scrap, 6); self.closes(e, "END OF THE LINE. ALL CHANGE. NOBODY DOES."); return }
                if e.n[0] == 0 && near < 9.0 {
                    e.n[0] = 1;
                    match e.fate {
                        1 | 2 => {
                            let f = flat(e.yaw);
                            let door = e.at + Vec3::new(-f.y, 0.0, f.x) * 2.2;
                            let door = if xz(self.nearest(e.at).0.at - e.at).dot(Vec2::new(-f.y, f.x)) < 0.0 { e.at * 2.0 - door } else { door };
                            e.spots.truncate(1);
                            e.spots.push(door);
                            e.vel = Vec3::ZERO;
                            self.sounds(Cue::Tyre, e.at);
                            self.sounds(Cue::DoorOpen, door);
                            if e.fate == 1 { self.says(e, "THE DOORS OPEN. IT IS WARM IN THERE.") } else { self.says(e, "THE DOORS OPEN. THEY ALL WANT TO GET OUT AT ONCE."); let who = self.nearest(e.at).0.who; for i in 0..2 + self.players() { let at = round(door, i as f32 * 1.7, 0.8); self.lets_out(e, Kind::Commuter, 0, at, who); } }
                            self.goes_to(e, Act::Turns);
                        }
                        3 => { let at = e.at - e.vel.normalize_or(Vec3::X) * 5.0; self.pays(at, 2, Rare::Good, 60.0); self.says(e, "A SUITCASE COMES OFF THE ROOF. THE BUS DOES NOT CARE.") }
                        _ => { self.spills(e.at, Stuff::Token, 12); self.thank(e.at, 30.0) }
                    }
                }
            }
            Act::Turns if e.t > STOPS_FOR => { self.sounds(Cue::DoorShut, e.at); self.goes_to(e, Act::Ends) }
            _ => {}
        }
    }

    /// Chairs, tables and a wardrobe, all one way. Fate 1: what they run from comes after.
    pub(super) fn stampede(&mut self, e: &mut Encounter, d: Deal) {
        const PACE: f32 = 7.4;
        const HARM: f32 = 8.0;
        const BEHIND: f32 = 3.0;
        let Deal::Step(dt) = d else { return };
        if !matches!(e.act, Act::Waits | Act::Begun) { return }
        if self.steps.is_multiple_of(18) { self.sounds(Cue::WoodHit, e.at) }
        self.runs_down(e, 0.5, 2.7, HARM);
        if e.n[0] == 0 && e.age > BEHIND { e.n[0] = 1; e.spots.push(e.at) }
        if self.rolls_on(e, PACE, dt) {
            let at = e.at;
            self.sounds(Cue::WoodBreak, at);
            self.spills(at, Stuff::Wood, 8);
            match e.fate {
                1 => { let from = e.spots.get(1).copied().unwrap_or(at); let from = if self.witnessed(from) { self.unseen_near(from, 22.0).unwrap_or(at) } else { from }; let who = self.nearest(at).0.who; let kind = self.no_person(at); self.lets_out(e, kind, 2, from, who); self.spills(at, Stuff::Token, 25); self.closes(e, "THEY WERE NOT RUNNING TO SOMEWHERE. TURN ROUND.") }
                2 => { self.pays(at, 1, Rare::Fine, 80.0); self.closes(e, "A FOOTSTOOL STAYS BEHIND. IT LOOKS AT YOU. IT OPENS ITS DRAWER.") }
                _ => { self.pays(at, 1, Rare::Good, 60.0); self.closes(e, "THEY STAND STILL AGAIN, IN A CIRCLE, AS IF SOMEBODY WERE ABOUT TO HAVE TEA.") }
            }
        }
    }

    /// `spots`: where it comes down next. `n[0]`: twice as often. `n[1]`: how many times so far.
    pub(super) fn loose_sky(&mut self, e: &mut Encounter, d: Deal) {
        const FROM: f32 = 17.0;
        const RINGS_TO: f32 = 26.0;
        const EVERY: f32 = 1.9;
        const HARM: f32 = 24.0;
        match (d, e.act) {
            (Deal::Step(_), Act::Waits) => if self.nearest(e.at).1 < FROM { self.sounds(Cue::Shock, e.at); self.says(e, "THE RODS HUM. THERE IS A LEVER."); self.goes_to(e, Act::Begun) },
            (Deal::Step(dt), Act::Begun) => {
                let every = if e.n[0] == 1 { EVERY * 0.72 } else { EVERY };
                let phase = |t: f32| t.rem_euclid(every);
                let (now, was) = (phase(e.t), phase((e.t - dt).max(0.0)));
                if now < was || e.t <= dt * 1.5 {
                    // One for everybody where they are about to be, and one for nobody.
                    let mut rings: Vec<Vec3> = self.ones().iter().filter(|o| !o.down && xz(o.at - e.at).length() < RINGS_TO).map(|o| o.at + o.vel * 0.45).collect();
                    let (a, r) = (self.rng.range(0.0, TAU), self.rng.range(3.0, 10.0));
                    rings.push(round(e.at, a, r));
                    for p in &mut rings { p.y = self.places.support(*p + Vec3::Y * 1.2, 0.2, 1.4) }
                    e.spots = rings;
                    e.n[1] += 1;
                    self.meets_changed = true;
                    self.sounds(Cue::WindUp, e.at + Vec3::Y * 4.0);
                }
                if now >= RING_WARNS.min(every - 0.05) && was < RING_WARNS.min(every - 0.05) { for p in std::mem::take(&mut e.spots) { self.zaps(p, HARM); self.sounds(Cue::Shock, p) } self.meets_changed = true }
                if e.t > STORMS_FOR { e.spots.clear(); self.spills(e.at, Stuff::Cell, 20); self.spills(e.at, Stuff::Battery, 1); self.pays(e.at, 1, Rare::Good, 90.0); self.closes(e, "IT HAS NOTHING LEFT. THE RODS ARE WARM. SOMETHING FELL OUT OF THEM.") }
            }
            (Deal::Used(..), Act::Waits | Act::Begun) => {
                self.sounds(Cue::Click, e.at);
                match e.fate {
                    0 => { e.spots.clear(); self.pays(e.at, 2, Rare::Fine, 110.0); self.closes(e, "CLUNK. THE SKY IS OFF. SOMEBODY WROTE ON THE LEVER: ASK BEFORE USE.") }
                    1 if e.n[0] == 0 => { e.n[0] = 1; self.says(e, "THAT WAS NOT OFF. THAT WAS MORE."); if e.act == Act::Waits { self.goes_to(e, Act::Begun) } self.meets_changed = true }
                    1 => { e.spots.clear(); self.pays(e.at, 2, Rare::Fine, 110.0); self.closes(e, "AND THAT WAS OFF. IT SAYS SO, ON THE BACK.") }
                    _ => { e.spots.clear(); for _ in 0..6 { self.rains(e.at) } self.thank(e.at, 90.0); self.closes(e, "THE CLOUDS LET GO OF EVERYTHING THEY HAD PICKED UP.") }
                }
            }
            _ => {}
        }
    }

    /// `n[0]`: how frightened it is. `n[1]`: sixths of a second everybody near has stood still.
    pub(super) fn walking_house(&mut self, e: &mut Encounter, d: Deal) {
        const PACE: f32 = 2.3;
        const FLEES: f32 = 6.8;
        const NEAR: f32 = 13.0;
        const LOUD: f32 = 5.6;
        const STILL: f32 = 0.4;
        const TRUSTS: i16 = 10;
        const SITS_FOR: f32 = 24.0;
        match (d, e.act) {
            (Deal::Step(dt), Act::Waits | Act::Begun) => {
                let by: Vec<_> = self.ones().into_iter().filter(|o| !o.down && xz(o.at - e.at).length() < NEAR).collect();
                let loud = by.iter().any(|o| o.pace() > LOUD || o.rides);
                if loud && e.n[0] == 0 { e.n[0] = 1; self.says(e, "IT PICKS UP ITS STEPS AND RUNS."); self.sounds(Cue::WoodHit, e.at); self.meets_changed = true }
                if self.steps.is_multiple_of(10) { e.n[1] = if e.n[0] == 0 && e.act == Act::Waits && !by.is_empty() && by.iter().all(|o| o.pace() < STILL) { e.n[1] + 1 } else { 0 } }
                if e.n[1] > TRUSTS { e.vel = Vec3::ZERO; self.sounds(Cue::WoodHit, e.at); self.says(e, "IT STOPS. IT SMELLS AT YOU, WITH THE LETTERBOX. IT SITS DOWN."); self.goes_to(e, Act::Turns); return }
                let pace = if e.n[0] > 0 { FLEES } else { PACE };
                let beat = if e.n[0] > 0 { 22 } else { 48 };
                if self.steps.is_multiple_of(beat) { self.sounds(Cue::StepWood, e.at) }
                if self.rolls_on(e, pace, dt) { if e.n[0] > 0 { self.spills(e.at, Stuff::Wood, 6); self.closes(e, "IT STANDS VERY STILL AND PRETENDS THAT IT WAS ALWAYS HERE.") } else { self.sounds(Cue::WoodHit, e.at); self.goes_to(e, Act::Turns) } }
            }
            (Deal::Shot(_, from, dir, far), Act::Waits | Act::Begun | Act::Turns) if self.is_hit(from, dir, far, e.at + Vec3::Y * 3.0, 2.6) => { if e.n[0] == 0 { e.n[0] = 1; self.spills(e.at, Stuff::Wood, 4); self.says(e, "OW, SAYS THE HOUSE."); if e.act == Act::Turns { self.goes_to(e, Act::Begun) } } }
            (Deal::Used(who, _), Act::Turns) => {
                let f = flat(e.yaw);
                let door = e.at + Vec3::new(f.x, 0.0, f.y) * 2.6;
                self.sounds(Cue::Knock, door);
                match e.fate {
                    0 => { self.tell(Tell::Feast { at: door }); self.pays(door, 1, Rare::Fine, 120.0); self.closes(e, "\"COME IN, COME IN, DON'T MIND THE LEGS. SOUP?\"") }
                    1 => { self.lets_out(e, Kind::Matron, 0, door, who); self.closes(e, "\"WIPE YOUR FEET.\" YOU HAVE NOT WIPED YOUR FEET.") }
                    _ => { self.pays(door, 1, Rare::Great, 130.0); self.closes(e, "NOBODY IS IN. THE HOUSE OPENS THE DOOR ITSELF, AND GIVES YOU WHAT WAS LEFT IN IT. IT WANTS TO BE LIGHTER.") }
                }
            }
            (Deal::Step(_), Act::Turns) if e.t > SITS_FOR => { if xz(e.spot(0) - e.at).length() < 3.0 { self.closes(e, "IT HAS FALLEN ASLEEP. THE SHUTTERS GO UP AND DOWN.") } else { self.says(e, "UP IT GETS. IT HAS SOMEWHERE TO BE."); self.goes_to(e, Act::Begun) } }
            _ => {}
        }
    }

    /// Fate 0 is hurt and nothing else; 1 was waiting for somebody to come close.
    pub(super) fn giant(&mut self, e: &mut Encounter, d: Deal) {
        match d {
            Deal::Step(_) => if e.act == Act::Waits && self.steps.is_multiple_of(240) && self.nearest(e.at).1 < 30.0 { self.sounds(Cue::Groan, e.at) },
            Deal::Used(_, 0) => {
                self.sounds(Cue::Heal, e.at);
                self.tell(Tell::Rises { at: e.at, good: true });
                self.thank(e.at, 140.0);
                self.will_hear(Later::GiantFriend, 2, 0, "BIG ONE".into());
                self.closes(e, "IT LOOKS AT ITS HAND. IT LOOKS AT YOURS. IT WILL NOT FORGET HOW SMALL IT WAS.");
            }
            Deal::Used(who, _) => {
                let at = e.spot(1);
                if e.fate == 1 { self.lets_out(e, Kind::Hauler, 0, at, who).health *= 0.55; self.pays(at, 1, Rare::Fine, 60.0); self.closes(e, "IT COULD GET UP. IT ONLY NEEDED A REASON."); return }
                self.sounds(Cue::Break, at);
                self.pays(at, 2, Rare::Great, 100.0);
                self.will_hear(Later::GiantBrother, 2, 0, "THE OTHER ONE".into());
                self.closes(e, "IT STOPS. FAR OFF SOMETHING JUST AS BIG STOPS WALKING, AND LISTENS.");
            }
            Deal::Shot(..) => {}
        }
    }

    /// `n[0]`: how many boxes have come off. Fate 1: something lives in them. 2: the movers are not movers.
    pub(super) fn moving_van(&mut self, e: &mut Encounter, d: Deal) {
        const PACE: f32 = 9.5;
        const HARM: f32 = 24.0;
        const BOX_EVERY: f32 = 11.0;
        const BOXES: i16 = 6;
        match (d, e.act) {
            (Deal::Step(dt), Act::Waits) => {
                self.runs_down(e, 2.6, 1.9, HARM);
                if self.steps.is_multiple_of(70) { self.sounds(Cue::CarHorn, e.at) }
                let there = self.rolls_on(e, PACE, dt);
                if e.age * PACE > BOX_EVERY * f32::from(e.n[0] + 1) && e.n[0] < BOXES {
                    e.n[0] += 1;
                    let at = e.at - e.vel.normalize_or(Vec3::X) * 3.4;
                    self.sounds(Cue::WoodBreak, at);
                    if e.fate == 1 && e.n[0] % 3 == 0 { let who = self.nearest(at).0.who; self.lets_out(e, Kind::Tick, 0, at, who); } else if e.n[0] % 3 == 1 { self.reward(at, 1, Rare::Plain) } else {
                        let (what, many) = [(Stuff::Token, 14), (Stuff::Cloth, 4), (Stuff::Tin, 2), (Stuff::Wire, 4), (Stuff::Parts, 1)][e.odd(70 + e.n[0] as u32, 5) as usize];
                        self.spills(at, what, many);
                    }
                }
                if there { self.sounds(Cue::Crash, e.at); self.van_stands(e, false) }
            }
            (Deal::Shot(_, from, dir, far), Act::Waits) if self.is_hit(from, dir, far, e.at + Vec3::Y * 0.7, 1.7) => { e.n[1] += 1; self.sounds(Cue::Clang, e.at); if e.n[1] >= 3 { self.sounds(Cue::Crash, e.at); self.van_stands(e, true) } }
            _ => {}
        }
    }
    fn van_stands(&mut self, e: &mut Encounter, shot: bool) {
        let at = e.at;
        let f = flat(e.yaw);
        let back = at - Vec3::new(f.x, 0.0, f.y) * 3.6;
        if e.fate == 2 { let who = self.nearest(at).0.who; for i in 0..1 + self.players() { let p = round(back, i as f32 * 2.0, 1.2); self.lets_out(e, Kind::Rustler, 0, p, who); } self.pays(back, 1, Rare::Fine, 60.0); self.closes(e, "THAT IS NOT THEIR FURNITURE. THEY WOULD RATHER YOU DID NOT SAY SO.") } else { self.pays(back, if shot { 2 } else { 1 }, Rare::Fine, 80.0); self.closes(e, if shot { "A TYRE GOES. THE REST COMES OUT OF THE BACK, NICELY SORTED." } else { "IT HAS ARRIVED. THIS WAS THE ADDRESS. THERE IS NO HOUSE." }) }
    }

    /// `n[0]`: how many of the three are gone. `n[1]`: tenths of a second at which the last one went.
    pub(super) fn balloon_man(&mut self, e: &mut Encounter, d: Deal) {
        const PACE: f32 = 2.4;
        const SINKS: f32 = 1.9;
        const FALLS: f32 = 9.0;
        const WIDE: f32 = 0.75;
        const APART: i16 = 5;
        const HELLO: f32 = 12.0;
        match (d, e.act) {
            (Deal::Step(dt), Act::Waits) => {
                let over = self.flies_on(e, PACE, dt);
                if (e.t / HELLO).floor() > ((e.t - dt) / HELLO).floor() && self.nearest(e.at).1 < 45.0 { self.says(e, ["TWO OF THEM! ONLY TWO! NOT THREE!", "I CAN SEE MY HOUSE! IT'S WALKING!", "IT'S COLD UP HERE! AND THERE'S NO SUN EITHER!"][(e.t / HELLO) as usize % 3]) }
                if over { e.vel = Vec3::Y * 1.4; self.goes_to(e, Act::Over) }
            }
            (Deal::Shot(_, from, dir, far), Act::Waits) => {
                let at = e.at + Vec3::Y * 2.9;
                if (e.age * 10.0) as i16 - e.n[1] < APART || !self.is_hit(from, dir, far, at, WIDE) { return }
                (e.n[0], e.n[1]) = (e.n[0] + 1, (e.age * 10.0) as i16);
                self.sounds(Cue::Break, at);
                self.meets_changed = true;
                if e.n[0] == 1 { self.says(e, "YES! ONE MORE! CAREFUL!") } else { e.vel = Vec3::NEG_Y * SINKS; self.lands(e); self.says(e, "THAT'S IT! STOP! DOWN I COME!"); self.goes_to(e, Act::Begun) }
            }
            (Deal::Shot(_, from, dir, far), Act::Begun) if e.n[0] == 2 && (e.age * 10.0) as i16 - e.n[1] >= APART && self.is_hit(from, dir, far, e.at + Vec3::Y * 2.9, WIDE) => { e.n[0] = 3; e.vel = Vec3::NEG_Y * FALLS; self.sounds(Cue::Break, e.at); self.says(e, "THAT WAS THREEEEE"); self.meets_changed = true }
            (Deal::Step(dt), Act::Begun) => {
                if !self.sinks_down(e, dt) { return }
                let at = e.at;
                if e.n[0] == 3 { self.sounds(Cue::Fall, at); self.spills(at, Stuff::Scrap, 8); self.spills(at, Stuff::Token, 20); self.closes(e, "OW. I SAID TWO. NO, NO. I'M ALL RIGHT. THAT ARM WAS ALREADY LIKE THAT."); return }
                match e.fate {
                    0 => { self.pays(at, 2, Rare::Fine, 130.0); self.closes(e, "THERE IS NOTHING UP THERE. I LOOKED. SOMEBODY HAS TO KNOW THAT. THANK YOU.") }
                    1 => { self.closes(e, "GROUND! LOVELY GROUND! I'M WALKING HOME. ON THE GROUND. TAKE THIS."); self.thanks(at) }
                    _ => { let who = self.nearest(at).0.who; self.comes_running(Kind::Rustler, 1 + self.players(), at, who); self.pays(at, 2, Rare::Fine, 100.0); self.closes(e, "I'LL BE HONEST. I WAS RUNNING FROM THEM. TAKE IT. IT'S THEIRS. BYE.") }
                }
            }
            _ => {}
        }
    }

    /// Where something that comes down from there is to land: where one can get at it, and not on a roof.
    fn lands(&mut self, e: &mut Encounter) {
        // Further out as well: under a hall or between houses the first two dozen metres are all roofs and yards.
        const ASIDE: f32 = 56.0;
        const PLACES: usize = 40;
        /// Metres to all sides that are free, for what jumps out of it to fall on.
        const OPEN: f32 = 1.5;
        // Not into a yard that nobody gets into: there has to be a way out toward whoever is nearest.
        let ones = self.everybody().min_by(|a, b| xz(*a - e.at).length().total_cmp(&xz(*b - e.at).length()));
        let spot = |g: &mut Self, n: usize, reached: bool| {
            let (a, r) = (n as f32 * 2.4, ASIDE * n as f32 / PLACES as f32);
            let p = g.free_ground(e.at + Vec3::new(a.sin() * r, 0.0, a.cos() * r), 3.0)?;
            (!g.places.roofed(p) && g.stands_free(p, OPEN) && (!reached || ones.is_none_or(|o| g.can_walk(p, o)))).then_some(p)
        };
        // Whoever stands where no way leads from still gets it on the ground, and not on a roof.
        let found = (0..PLACES).find_map(|n| spot(self, n, true)).or_else(|| (0..PLACES).find_map(|n| spot(self, n, false)));
        let to = found.unwrap_or(Vec3::new(e.at.x, self.places.support(e.at, 0.3, 0.5), e.at.z));
        e.spots = vec![to];
    }
    /// A step of coming down, first over the place and then onto it. True once it is there.
    fn sinks_down(&mut self, e: &mut Encounter, dt: f32) -> bool {
        /// It is over the place (m aside) when it has as many metres to go yet as this times those.
        const FIRST_ASIDE: f32 = 0.6;
        let to = e.spot(0);
        let seconds = ((e.at.y - to.y) / -e.vel.y.min(-1.0)).max(dt);
        let aside = xz(to - e.at);
        let by = (aside / (seconds * FIRST_ASIDE)).clamp_length_max(aside.length() / dt);
        (e.vel.x, e.vel.z) = (by.x, by.y);
        e.at += e.vel * dt;
        if e.at.y > to.y { return false }
        e.at = to;
        true
    }

    /// The string between the mail and what carries it. Hit it, and what hangs there comes down.
    pub(super) fn air_mail(&mut self, e: &mut Encounter, d: Deal) {
        const PACE: f32 = 5.6;
        const FALLS: f32 = 9.8;
        const WIDE: f32 = 0.85;
        match (d, e.act) {
            (Deal::Step(dt), Act::Waits) => {
                let over = self.flies_on(e, PACE, dt);
                if self.steps.is_multiple_of(40) { self.sounds(Cue::Servo, e.at) }
                if over { e.vel = Vec3::Y * 3.0; self.goes_to(e, Act::Over) }
            }
            (Deal::Shot(who, from, dir, far), Act::Waits) if self.is_hit(from, dir, far, e.at - Vec3::Y * 0.9, WIDE) => {
                e.who = Some(who);
                e.vel = Vec3::ZERO;
                self.lands(e);
                self.sounds(Cue::Pluck, e.at);
                self.says(e, "TWANG.");
                self.goes_to(e, Act::Begun);
            }
            (Deal::Step(dt), Act::Begun) => {
                e.vel.y -= FALLS * dt;
                if !self.sinks_down(e, dt) { return }
                let (at, who) = (e.at, self.led_by(e));
                self.sounds(Cue::WoodBreak, at);
                match e.fate {
                    0 => { self.pays(at, 2, Rare::Fine, 90.0); self.closes(e, "TO: WHOEVER IS LEFT. FROM: NOBODY. WITH LOVE.") }
                    1 => { let harm = 44.0 * crate::sim::foe::Foe::strength(level_at(xz(at))); self.explode(at + Vec3::Y * 0.4, 5.0, harm); self.spills(at, Stuff::Pipebomb, 2); self.closes(e, "FRAGILE, IT SAID. IT DID SAY FRAGILE.") }
                    2 => { self.remembers(e); self.spills(at, Stuff::Token, 25); self.closes(e, "LETTERS. HUNDREDS OF THEM. NOBODY AT ANY OF THESE ADDRESSES.") }
                    _ => { self.lets_out(e, Kind::Kite, 1, at + Vec3::Y * 8.0, who); self.pays(at, 1, Rare::Fine, 80.0); self.closes(e, "THE CARRIER COMES BACK FOR IT. THE CARRIER IS CROSS.") }
                }
            }
            _ => {}
        }
    }

    /// `n[0]`: how often it has seen somebody. `n[1]`: the plug is out. `n[2]`: seconds times ten until it
    /// can see again. Fate 1: the plug bites. Fate 2: what it guards is somebody.
    pub(super) fn searchlight(&mut self, e: &mut Encounter, d: Deal) {
        const FROM: f32 = 19.0;
        const BLINKS: i16 = 35;
        const ALARMS: i16 = 3;
        match (d, e.act) {
            (Deal::Step(_), Act::Waits) => if self.nearest(e.at).1 < FROM { self.goes_to(e, Act::Begun) },
            (Deal::Step(_), Act::Begun) => {
                if e.n[1] == 1 || !self.steps.is_multiple_of(6) { return }
                e.n[2] = (e.n[2] - 1).max(0);
                if e.n[2] > 0 { return }
                let lamp = e.at + Vec3::Y * 3.0;
                let caught = self.ones().into_iter().find(|o| {
                    let d = xz(o.at - e.at);
                    let off = (toward(d) - e.yaw + PI).rem_euclid(TAU) - PI;
                    !o.down && d.length() < LIGHT_REACH && d.length() > 1.6 && off.abs() < LIGHT_WIDE && self.places.sees(lamp, o.at + Vec3::Y * if o.crouch { 0.7 } else { 1.3 })
                });
                let Some(o) = caught else { return };
                (e.n[0], e.n[2]) = (e.n[0] + 1, BLINKS);
                self.meets_changed = true;
                self.sounds(Cue::Horn, e.at);
                self.says(e, "ONE. COUNTED. STAY WHERE YOU ARE.");
                let at = e.at;
                self.heard(at, 50.0);
                self.comes_running(Kind::Runner, 1 + self.players() / 2, at, o.who);
                if e.n[0] >= ALARMS { self.closes(e, "THE COUNT IS COMPLETE. THE LAMP BURNS THROUGH. DARK.") }
            }
            (Deal::Used(who, 0), _) => {
                e.n[1] = 1;
                self.sounds(Cue::Click, e.at);
                if e.fate == 1 { let at = self.of(who); self.zaps(at, 18.0); self.says(e, "THE PLUG BITES. BUT IT IS OUT.") } else { self.says(e, "CLICK. SO THAT IS HOW DARK IT IS.") }
                self.meets_changed = true;
            }
            (Deal::Used(..), _) => {
                let at = e.spot(0);
                if e.fate == 2 { self.closes(e, "\"IS IT GONE? IS IT LOOKING? I'VE BEEN IN THIS CRATE SINCE SPRING.\""); self.thanks(at) } else { self.pays(at, 2, if e.n[0] == 0 { Rare::Great } else { Rare::Fine }, 120.0); self.closes(e, "IT GOES ROUND, AND ROUND. IT HAS NOTHING LEFT TO LOOK AFTER.") }
            }
            _ => {}
        }
    }

    /// It goes where they go, under the ice.
    pub(super) fn under_ice(&mut self, e: &mut Encounter, d: Deal) {
        const FROM: f32 = 11.0;
        const PACE: f32 = 4.2;
        const KNOCKS: f32 = 1.6;
        match (d, e.act) {
            (Deal::Step(_), Act::Waits) => if self.nearest(e.at).1 < FROM { self.goes_to(e, Act::Begun) },
            (Deal::Step(dt), Act::Begun) => {
                let (one, near) = self.nearest(e.at);
                let to = xz(one.at - e.at);
                let way = to.normalize_or_zero();
                let next = e.at + Vec3::new(way.x, 0.0, way.y) * PACE * dt;
                let goes = near > 1.4 && self.places.ice(next);
                let vel = if goes { Vec3::new(way.x, 0.0, way.y) * PACE } else { Vec3::ZERO };
                if vel.distance(e.vel) > 1.5 { self.meets_changed = true }
                e.vel = vel;
                if goes { e.at = next }
                if (e.t / KNOCKS).floor() > ((e.t - dt) / KNOCKS).floor() { self.sounds(Cue::Knock, e.at) }
                if e.t > 60.0 { self.closes(e, "THE LIGHT UNDER THE ICE GOES DOWN, SLOWLY, AND WAVES.") }
            }
            (Deal::Used(who, _), Act::Begun) => {
                let at = e.at;
                e.vel = Vec3::ZERO;
                self.sounds(Cue::Glass, at);
                self.sounds(Cue::Splash, at);
                match e.fate {
                    0 => { self.pays(at, 2, Rare::Great, 120.0); self.closes(e, "A DIVER'S LAMP, AND A BOX TIED TO IT. SOMEBODY SENT IT UP.") }
                    1 => { self.lets_out(e, Kind::Angler, 1, at, who); self.closes(e, "IT KNOCKED SO POLITELY.") }
                    _ => { self.closes(e, "A HAND. ANOTHER HAND. \"THANK YOU. IS IT STILL TUESDAY?\""); self.thanks(at) }
                }
            }
            _ => {}
        }
    }

    /// For the drawing: how much of the ring's warning is over, from 0 to 1.
    pub fn ring_nears(e: &Encounter) -> f32 {
        const EVERY: f32 = 1.9;
        let every = if e.n[0] == 1 { EVERY * 0.72 } else { EVERY };
        (e.t.rem_euclid(every) / RING_WARNS).min(1.0)
    }
    /// A thing on the ground, for those that only leave something.
    pub(super) fn puts_down(&mut self, what: Stuff, many: u16, at: Vec3) {
        self.throw(Loot::Heap(crate::data::stuff::heap(what, many)), at, 0.1);
    }
}
