//! Those that are about somebody: who wants to be helped, walked with, found or left asleep.

use super::{Act, Deal, Encounter, Later, passes, round};
use crate::{
    data::{cues::Cue, foes::Kind, lore::NOTES, stuff::{Rare, Stuff}},
    sim::{body::xz, game::{Game, Tell, Who}},
};
use glam::Vec3;

/// Seconds the two beams hold once somebody is there.
pub(super) const BEAMS_HOLD: f32 = 20.0;
/// Seconds left for the second of them once the first is out: enough for somebody else, and for nobody alone.
const SLIPS: f32 = 1.2;
/// Seconds a groom who has changed his mind can be caught.
pub(super) const BOLTS_FOR: f32 = 16.0;
/// Seconds within which somebody who asked for one wants a roof.
pub(super) const ROOF_WITHIN: f32 = 140.0;
/// How fast they go who walk along, and how near they keep.
const ALONG: f32 = 5.4;
const BESIDE: f32 = 2.2;

impl Game {
    /// Walks after somebody, and stands beside them.
    fn goes_with(&mut self, e: &mut Encounter, who: Who, dt: f32) -> f32 {
        let to = self.of(who);
        let far = xz(to - e.at).length();
        if far > BESIDE { self.walks_to(e, to, if far > 7.0 { ALONG * 1.35 } else { ALONG }, dt); } else if e.vel != Vec3::ZERO { e.vel = Vec3::ZERO; self.meets_changed = true }
        far
    }
    /// A page of the old story is found on them.
    pub(super) fn remembers(&mut self, e: &Encounter) {
        let n = e.odd(91, NOTES.len() as u32) as u16;
        self.tell(Tell::Note(n));
        self.thank(e.at, 50.0);
    }

    /// `n[0]`: which of the two are out, a bit for each. Fate 0: the left one is honest, 1: the right one
    /// is, 2: both are.
    pub(super) fn two_voices(&mut self, e: &mut Encounter, d: Deal) {
        const FROM: f32 = 9.0;
        const SHOUTS: f32 = 4.0;
        const PLEAS: [&str; 6] = ["HE PUSHED ME UNDER IT!", "SHE'S LYING! SHE ALWAYS LIES!", "I HAVE CHILDREN! WELL. I HAVE A LAMP!", "I'LL PAY! I'LL PAY MORE!", "PLEASE. IT'S SLIPPING.", "I'D PICK ME! WOULDN'T YOU PICK ME?"];
        let honest = |e: &Encounter, n: usize| e.fate == 2 || usize::from(e.fate) == n;
        match (d, e.act) {
            (Deal::Step(_), Act::Waits) => if self.nearest(e.at).1 < FROM { self.sounds(Cue::Groan, e.at); self.goes_to(e, Act::Begun) },
            (Deal::Step(dt), Act::Begun) => {
                if (e.t / SHOUTS).floor() > ((e.t - dt) / SHOUTS).floor() {
                    let k = (e.t / SHOUTS) as usize;
                    if e.n[0] & (1 << (k % 2)) == 0 { let at = e.spot(k % 2) + Vec3::Y * 1.2; self.says_at(at, PLEAS[e.odd(20 + k as u32, 6) as usize]) }
                }
                if e.t < BEAMS_HOLD { return }
                self.sounds(Cue::Crash, e.at);
                if e.n[0] == 0 { self.spills(e.at, Stuff::Scrap, 8); self.closes(e, "THE BEAMS COME DOWN TOGETHER. IT IS VERY QUIET. YOU COULD HAVE."); return }
                let k = usize::from(e.n[0] == 2);
                self.gets_out(e, k, honest(e, k));
                self.closes(e, "THE OTHER BEAM COMES DOWN. NOBODY LOOKS AT IT.");
            }
            (Deal::Used(_, n), Act::Waits | Act::Begun) => {
                if e.act == Act::Waits { self.goes_to(e, Act::Begun) }
                e.n[0] |= 1 << n.min(1);
                self.sounds(Cue::Hammer, e.spot(usize::from(n)));
                if e.n[0] != 3 { e.t = e.t.max(BEAMS_HOLD - SLIPS); self.says_at(e.spot(usize::from(n)) + Vec3::Y * 1.6, "I'M OUT! I'M OUT! THE OTHER ONE'S GOING!"); return }
                for k in 0..2 { self.gets_out(e, k, honest(e, k)) }
                self.pays(e.at, 1, Rare::Great, 120.0);
                self.closes(e, "BOTH. NOBODY EVER GETS BOTH.");
            }
            _ => {}
        }
    }
    /// One of the two is out, and will be heard of again.
    fn gets_out(&mut self, e: &Encounter, k: usize, honest: bool) {
        let at = e.spot(k);
        if honest { self.pays(at, 1, Rare::Good, 60.0) } else { self.spills(at, Stuff::Scrap, 4) }
        let name = if k == 0 { e.name.clone() } else { crate::data::names::someone(&mut self.rng.fork()) };
        self.will_hear(if honest { Later::Grateful } else { Later::Robber }, 1 + e.odd(30 + k as u32, 2), 0, name);
    }

    /// `n[0]`: how much of the flame there is, up to 100. `n[1]`: how often something came for it.
    pub(super) fn lantern_walk(&mut self, e: &mut Encounter, d: Deal) {
        const FULL: i16 = 100;
        const NEAR: f32 = 8.0;
        const PACE: f32 = 2.3;
        const BLOWN: f32 = 3.2;
        let whole = |e: &Encounter| xz(e.spot(0) - e.at).length();
        match (d, e.act) {
            (Deal::Used(who, _), Act::Waits) => { (e.who, e.n) = (Some(who), [FULL, 0, whole(e) as i16, 0]); self.says(e, "GOOD. NOT TOO FAST. IT DOES NOT LIKE FAST."); self.goes_to(e, Act::Begun) }
            (Deal::Step(dt), Act::Begun) => {
                let (one, near) = self.nearest(e.at);
                if near < NEAR { let to = e.spot(0); if self.walks_to(e, to, PACE, dt) { self.goes_to(e, Act::Ends); return } } else if e.vel != Vec3::ZERO { e.vel = Vec3::ZERO; self.meets_changed = true }
                // Twice on the way something wants it out.
                let part = 1.0 - whole(e) / f32::from(e.n[2].max(1));
                if part > 0.3 * f32::from(e.n[1] + 1) && e.n[1] < 2 { e.n[1] += 1; let at = e.at; let many = 1 + self.players(); self.says(e, "THEY HAVE SEEN IT. KEEP THEM OFF. PLEASE."); self.comes_running(Kind::Husk, many, at, one.who) }
                if self.steps.is_multiple_of(6) {
                    let blown = self.foes.iter().any(|f| f.alive() && f.wild() && f.at.distance(e.at) < BLOWN);
                    let was = e.n[0];
                    e.n[0] = if blown { was - 3 } else if near > NEAR { was - 1 } else { (was + 1).min(FULL) }.max(0);
                    if was / 10 != e.n[0] / 10 { self.meets_changed = true }
                    if e.n[0] == 0 { self.sounds(Cue::Miss, e.at); self.remembers(e); self.closes(e, "IT IS OUT. SHE LOOKS AT THE WICK. \"WELL,\" SHE SAYS. \"THAT WAS IT, THEN.\"") }
                }
            }
            (Deal::Step(_), Act::Ends) if e.t > 1.5 => match e.fate {
                0 => { self.pays(e.at, 2, Rare::Fine, 140.0); self.closes(e, "HERE. THIS LAMP. IT WAS HIS. NOW IT IS LIT. THANK YOU.") }
                1 => { let at = e.at; self.tell(Tell::Feast { at }); self.remembers(e); self.pays(at, 1, Rare::Fine, 100.0); self.closes(e, "THERE WERE TWELVE OF US WITH A FLAME. SIT. YOU ARE THE THIRTEENTH.") }
                _ => { let at = e.at + Vec3::Y * 0.5; self.leaves_ember(at); self.thank(at, 100.0); self.closes(e, "ONLY THE LANTERN STANDS THERE. THERE ARE NO FOOTPRINTS BUT YOURS. IT IS STILL WARM.") }
            },
            _ => {}
        }
    }

    /// It walks while nobody looks. Fate 0 has something of yours, 1 is hungry, 2 plays, 3 is afraid.
    pub(super) fn behind_you(&mut self, e: &mut Encounter, d: Deal) {
        const PACE: f32 = 5.6;
        const NEAR: f32 = 5.0;
        const AT_ONES_NECK: f32 = 1.7;
        const STEPS: f32 = 0.55;
        const TIRED: f32 = 70.0;
        match (d, e.act) {
            (Deal::Step(dt), Act::Waits | Act::Begun) => {
                let (one, near) = self.nearest(e.at);
                if self.looked_at(e.at) { if e.vel != Vec3::ZERO { e.vel = Vec3::ZERO; self.meets_changed = true } } else if near > AT_ONES_NECK {
                    self.walks_to(e, one.at, PACE, dt);
                    if (e.age / STEPS).floor() > ((e.age - dt) / STEPS).floor() { self.sounds(Cue::StepHard, e.at) }
                } else { self.asked_what(e, one.who, true); return }
                if e.act == Act::Waits && near < NEAR { self.goes_to(e, Act::Begun) }
                if e.age > TIRED { self.closes(e, "THE STEPS STOP. YOU LISTEN. THEY DO NOT START AGAIN.") }
            }
            (Deal::Used(who, _), Act::Begun) => self.asked_what(e, who, false),
            _ => {}
        }
    }
    pub(super) fn asked_what(&mut self, e: &mut Encounter, who: Who, crept: bool) {
        let at = e.at;
        e.vel = Vec3::ZERO;
        match e.fate {
            0 => { self.pays(at, 1, Rare::Fine, 70.0); self.closes(e, "YOU DROPPED THIS. NINE MILES AGO. YOU WALK VERY FAST.") }
            1 => { let kind = self.no_person(at); let f = self.lets_out(e, kind, 1, at, who); if !crept { f.health *= 0.6 } self.sounds(Cue::Shriek, at); self.closes(e, if crept { "YOU SHOULD HAVE LOOKED." } else { "IT WAS NOT READY YET." }) }
            2 => { self.spills(at, Stuff::Token, 35); self.thank(at, 60.0); self.closes(e, if crept { "BOO! YOUR FACE! OH, YOUR FACE!" } else { "AW. YOU LOOKED. YOU'RE GOOD. YOU'RE VERY GOOD. HERE." }) }
            _ => { self.closes(e, "I DON'T LIKE THE DARK. BUT IT'S NOT FAR, AND I KNOW THE WAY. HERE. FOR LOOKING."); self.thanks(at) }
        }
    }

    /// `n[0]`: how much of the way somebody has walked along as one should, of 100. `n[1]`: offences.
    pub(super) fn funeral(&mut self, e: &mut Encounter, d: Deal) {
        const PACE: f32 = 1.9;
        const NEAR: f32 = 10.0;
        const LOUD: f32 = 5.6;
        const ENOUGH: i16 = 60;
        const OFFENCES: i16 = 3;
        match (d, e.act) {
            (Deal::Step(dt), Act::Waits | Act::Begun) => {
                let to = e.spot(0);
                let there = self.walks_to(e, to, PACE, dt);
                if self.steps.is_multiple_of(150) { self.sounds(Cue::Bell, e.at) }
                let by: Vec<_> = self.ones().into_iter().filter(|o| !o.down && xz(o.at - e.at).length() < NEAR).collect();
                if e.act == Act::Waits && !by.is_empty() { self.goes_to(e, Act::Begun) }
                if self.steps.is_multiple_of(12) && !by.is_empty() {
                    if by.iter().any(|o| o.pace() > LOUD || o.rides) { if self.steps.is_multiple_of(60) { self.offends(e, "NO RUNNING.") } } else if by.iter().any(|o| !o.lamp && o.pace() > 0.3) { e.n[0] = (e.n[0] + 2).min(100); if e.n[0] % 10 == 0 { self.meets_changed = true } } else if self.steps.is_multiple_of(240) { self.says(e, "LAMP OUT, PLEASE. IT IS NOT FOR YOU.") }
                }
                if e.n[1] >= OFFENCES { self.mourners_turn(e); return }
                if there { self.goes_to(e, Act::Ends) }
            }
            (Deal::Shot(_, from, _, _), Act::Waits | Act::Begun) if from.distance(e.at) < NEAR * 2.5 => { self.offends(e, "NO NOISE.") }
            (Deal::Step(_), Act::Ends) if e.t > 2.0 => {
                let at = e.at;
                if e.n[0] < ENOUGH && e.fate != 1 { self.remembers(e); self.closes(e, "THEY SET IT DOWN. THEY SAY A NAME. IT IS NOT ONE YOU KNOW."); return }
                match e.fate {
                    0 => { self.remembers(e); self.pays(at, 2, Rare::Fine, 130.0); self.closes(e, "THANK YOU FOR WALKING. HE HAD NOBODY. HE WOULD WANT YOU TO HAVE THIS.") }
                    1 => { self.closes(e, "KNOCK. KNOCK. \"HELLO? I WAS ONLY CHARGING. IS THIS FOR ME? YOU HAVE IT.\""); self.thanks(at) }
                    _ => { self.pays(at, 1, Rare::Great, 130.0); let me = self.name_of(self.nearest(at).0.who); self.closes(e, &format!("THE COFFIN IS EMPTY. ON THE LID IT SAYS: {me}. THEY ALL SHAKE YOUR HAND.")) }
                }
            }
            _ => {}
        }
    }
    fn offends(&mut self, e: &mut Encounter, words: &str) {
        e.n[1] += 1;
        self.meets_changed = true;
        self.says(e, words);
    }
    fn mourners_turn(&mut self, e: &mut Encounter) {
        let who = self.nearest(e.at).0.who;
        for i in 0..3 { let at = round(e.at, i as f32 * 2.1, 1.4); self.lets_out(e, if i == 0 { Kind::Undertaker } else { Kind::Usher }, 0, at, who); }
        self.closes(e, "THEY PUT IT DOWN. THEY TAKE OFF THEIR GLOVES.");
    }

    /// He is somewhere else: before he is found `at` is where she stands, and after that where he is.
    /// `n[0]`: he has bolted once.
    pub(super) fn wedding(&mut self, e: &mut Encounter, d: Deal) {
        const THERE: f32 = 3.4;
        const LOST: f32 = 32.0;
        const HINT_FROM: f32 = 9.0;
        const BOLTS: f32 = 7.0;
        match (d, e.act) {
            (Deal::Step(_), Act::Waits) => if e.n[1] == 0 && self.nearest(e.at).1 < HINT_FROM {
                e.n[1] = 1;
                let to = xz(e.spot(0) - e.at);
                let way = if to.x.abs() > to.y.abs() { if to.x > 0.0 { "EAST" } else { "WEST" } } else if to.y > 0.0 { "SOUTH" } else { "NORTH" };
                self.says(e, format!("HE WENT TO LOOK FOR A RING. {way} OF HERE. HE IS SHY. BE KIND."));
                self.meets_changed = true;
            },
            (Deal::Used(who, _), Act::Waits) => { (e.who, e.at) = (Some(who), e.spot(0)); self.says(e, "SHE IS STILL THERE? STILL? IS MY TIE STRAIGHT?"); self.goes_to(e, Act::Begun) }
            (Deal::Step(dt), Act::Begun) => {
                let who = self.led_by(e);
                let far = self.goes_with(e, who, dt);
                let left = xz(e.at - e.spot(1)).length();
                if left < THERE {
                    e.at = e.spot(1);
                    let at = e.at;
                    if e.fate == 2 { let kind = self.no_person(at); self.lets_out(e, kind, 1, at, who); self.pays(at, 1, Rare::Fine, 80.0); self.closes(e, "\"THAT IS NOT HER,\" HE SAYS. AND THEN SHE LIFTS THE VEIL.") } else { self.tell(Tell::Feast { at }); self.tell(Tell::Firework { at }); self.pays(at, 2, Rare::Fine, 150.0); self.closes(e, "\"YOU'RE LATE.\" \"I KNOW.\" \"I DO.\" \"I DO.\" THERE IS CAKE. IT IS NINE YEARS OLD.") }
                    return;
                }
                if e.fate == 1 && e.n[0] == 0 && left < 22.0 { e.n[0] = 1; self.says(e, "I CAN'T. I CAN'T! WHAT IF SHE LIKES ME?"); self.goes_to(e, Act::Turns); return }
                if far > LOST { self.closes(e, "HE STANDS THERE. HE THOUGHT YOU KNEW THE WAY.") }
            }
            (Deal::Step(dt), Act::Turns) => {
                let (one, near) = self.nearest(e.at);
                let away = xz(e.at - one.at).normalize_or(glam::Vec2::X) * 6.0;
                self.walks_to(e, e.at + Vec3::new(away.x, 0.0, away.y), if near < 12.0 { BOLTS } else { 3.0 }, dt);
                if e.t > BOLTS_FOR { let ring = e.spot(1); self.pays(ring, 1, Rare::Good, 40.0); self.closes(e, "HE IS GONE. SHE LEAVES THE RING ON THE GROUND. SOMEBODY SHOULD HAVE IT.") }
            }
            (Deal::Used(who, _), Act::Turns) => { e.who = Some(who); self.says(e, "ALL RIGHT. ALL RIGHT! HOLD MY HAND. DON'T TELL HER."); self.goes_to(e, Act::Begun) }
            _ => {}
        }
    }

    /// `n[0]`: how nearly they are awake, of 100. `n[1]`: tenths of that. Fate 1 is an alarm clock in a
    /// bag, 2 only pretend to sleep.
    pub(super) fn sleepers(&mut self, e: &mut Encounter, d: Deal) {
        const HEARS: f32 = 9.0;
        const AWAKE: i16 = 100;
        if e.act != Act::Waits { return }
        match d {
            Deal::Step(_) => {
                if !self.steps.is_multiple_of(6) { return }
                let loud: f32 = self.ones().iter().filter(|o| !o.down && xz(o.at - e.at).length() < HEARS).map(|o| if o.crouch { o.pace() * 0.25 } else { o.pace() * 1.1 } + if o.lamp { 0.9 } else { 0.0 } + if o.rides { 9.0 } else { 0.0 }).sum();
                // Tenths, so that somebody who creeps in the dark gets all the way.
                e.n[1] = (e.n[1] + (loud * 10.0) as i16 - 8).clamp(0, AWAKE * 10);
                let was = e.n[0];
                e.n[0] = e.n[1] / 10;
                if was / 5 != e.n[0] / 5 { self.meets_changed = true }
                if e.n[0] >= AWAKE { self.wake_up(e) }
            }
            Deal::Shot(_, from, _, _) if from.distance(e.at) < HEARS * 3.0 => self.wake_up(e),
            Deal::Used(..) => match e.fate {
                0 => { self.pays(e.at, 2, Rare::Great, 130.0); self.closes(e, "ONE OF THEM TURNS OVER. ONE OF THEM SAYS A NAME. NOBODY WAKES.") }
                1 => { self.sounds(Cue::Phone, e.at); self.pays(e.at, 2, Rare::Fine, 90.0); self.says(e, "RRRRING! WHO PUTS AN ALARM CLOCK IN A BAG?"); self.wake_up(e) }
                _ => { self.pays(e.at, 2, Rare::Fine, 130.0); self.sounds(Cue::Clap, e.at); self.closes(e, "SEVEN SIT UP AND CLAP. THEY WERE NEVER ASLEEP. NOBODY HAD MADE IT SO FAR.") }
            },
            Deal::Shot(..) => {}
        }
    }
    fn wake_up(&mut self, e: &mut Encounter) {
        if e.fate == 2 && e.n[2] == 0 { e.n = [0, 0, 1, 0]; self.says(e, "ONE OPENS AN EYE. LOOKS AT YOU. WINKS. SLEEPS ON."); self.meets_changed = true; return }
        let who = self.nearest(e.at).0.who;
        let many = (3 + self.players()).min(e.spots.len());
        for i in 0..many { let at = e.spot(i); self.lets_out(e, Kind::Husk, 0, at, who); }
        self.sounds(Cue::Groan, e.at);
        self.closes(e, "THEY ARE AWAKE. ALL OF THEM. AT ONCE.");
    }

    /// Somebody who does not want to be outside when it rings. Fate 1 has friends who like to know where
    /// people sleep.
    pub(super) fn before_the_siren(&mut self, e: &mut Encounter, d: Deal) {
        const LOST: f32 = 42.0;
        const TALKS: f32 = 17.0;
        const WORDS: [&str; 5] = ["IS IT FAR? IT'S NOT FAR, IS IT?", "I HAD A HOUSE. IT WALKED OFF.", "I CAN MEND SOCKS. IF ANYBODY HAS SOCKS.", "LISTEN. NO. NOT YET. IT'S NOT YET.", "YOU'RE KIND. PEOPLE SAY THAT'S A THING TO WATCH OUT FOR."];
        match (d, e.act) {
            (Deal::Used(who, _), Act::Waits) => { e.who = Some(who); self.says(e, format!("{}. MY NAME, I MEAN. LEAD ON. QUICK.", e.name)); self.goes_to(e, Act::Begun) }
            (Deal::Step(dt), Act::Begun) => {
                let who = self.led_by(e);
                let far = self.goes_with(e, who, dt);
                if (e.t / TALKS).floor() > ((e.t - dt) / TALKS).floor() { self.says(e, WORDS[(e.t / TALKS) as usize % WORDS.len()]) }
                if self.places.roofed(e.at) || Self::in_sanctuary(e.at) {
                    self.will_hear(Later::Guest, 1, u16::from(e.fate), e.name.clone());
                    self.spills(e.at, Stuff::Token, 15);
                    self.thank(e.at, 110.0);
                    self.closes(e, "A ROOF. OH. LISTEN TO THAT. NOTHING DRIPS. I'LL FIND YOU TOMORROW. I WON'T FORGET.");
                    return;
                }
                if far > LOST || e.t > ROOF_WITHIN { self.remembers(e); self.closes(e, "THEY SIT DOWN WHERE THEY ARE, AND PULL THE COAT OVER THEIR HEAD, AND WAIT.") }
            }
            _ => {}
        }
    }

    /// A poster with a face on it. Tearing it down has three ways to go; signing it has one, tomorrow.
    pub(super) fn your_face(&mut self, e: &mut Encounter, d: Deal) {
        let (Deal::Used(who, n), Act::Waits) = (d, e.act) else { return };
        let at = e.at;
        if n == 1 {
            self.spills(at, Stuff::Token, 40);
            self.thank(at, 40.0);
            self.will_hear(Later::Hunters, 1, 0, e.name.clone());
            self.closes(e, "YOU SIGN IT. IT LOOKS GOOD. THE PRICE GOES UP BY ITSELF. SOMEBODY LEFT A TIP.");
            return;
        }
        self.sounds(Cue::Page, at);
        match e.fate {
            0 => { self.pays(at, 1, Rare::Fine, 50.0); self.closes(e, "THERE IS A HOLE BEHIND IT. THERE IS SOMETHING IN THE HOLE. CLEVER.") }
            1 => { self.comes_running(Kind::Rustler, 1 + self.players(), at, who); self.closes(e, "\"TOLD YOU,\" SAYS SOMEBODY BEHIND YOU. \"THEY ALWAYS TEAR IT DOWN.\"") }
            _ => { self.remembers(e); self.closes(e, "UNDER IT IS ANOTHER ONE. THE SAME FACE. IT IS FROM BEFORE. IT SAYS: MISSED.") }
        }
    }

    /// Whether a shot goes through something this wide at a place.
    pub(super) fn is_hit(&self, from: Vec3, dir: Vec3, far: f32, at: Vec3, wide: f32) -> bool {
        passes(from, dir, far, at).0 < wide
    }
}
