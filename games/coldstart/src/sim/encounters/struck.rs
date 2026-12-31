//! Whoever stands by the road is somebody: when they are shot at, burned, blown up or run over they do
//! not go on asking for a tin of soup. Those who only pretended stop pretending, and everybody else runs,
//! and gives nothing. For the [`crate::data::happenings`] as well as for the ones with rules of their own.

use super::{Act, Deal, Encounter, passes};
use crate::{
    data::{cues::Cue, encounters::{Later, Meeting}, foes::Kind, happenings::{Prop, Turn}, stuff::{Heap, Stuff}},
    sim::{body::xz, director::Stage, game::{Game, Tell, Who}},
};
use glam::Vec3;

/// How high the middle of somebody is, and how near to it a shot has to go through (m).
const MIDDLE: f32 = 0.9;
const WIDE: f32 = 0.65;
/// What lies on its back is larger, and lower.
const GIANT_WIDE: f32 = 1.8;
/// How far a shot reaches beyond where it was seen to end (m): into whoever stands just there.
const BEYOND: f32 = 0.7;
/// From how fast on (m/s) a car is something to run from, and how much wider than itself it is taken for (m).
const CAR_FAST: f32 = 4.0;
const CAR_WIDER: f32 = 0.3;
/// How near a fire on the ground has to be (m).
const FIRE_NEAR: f32 = 2.4;
/// Metres from which a blast wakes and offends whoever minds noise.
const BLAST_HEARD: f32 = 30.0;
/// How fast they run (m/s), and how long one of the [`Stage::Over`] is still there (s).
const RUNS: f32 = 6.2;
const GONE_IN: f32 = 0.8;
/// What is said when somebody has been driven off: by whoever can run, by whoever cannot, and by things.
const RAN: [&str; 3] = ["THEY RUN. NOBODY CAN BLAME THEM.", "NO! NO, NO, NO!", "YOU COULD HAVE SAID NO."];
const LAY: &str = "IT IS QUIET UNDER THERE NOW.";

impl Game {
    /// Somebody has shot, and this is where it ended.
    pub(in crate::sim) fn shot_strikes(&mut self, who: Who, from: Vec3, to: Vec3) {
        let far = from.distance(to) + BEYOND;
        let dir = (to - from).normalize_or(Vec3::NEG_Y);
        self.strikes(who, |at, wide| passes(from, dir, far, at).0 < wide);
    }
    /// Something went off, and this was whose.
    pub(in crate::sim) fn blast_strikes(&mut self, who: Who, at: Vec3, reach: f32) {
        self.strikes(who, |p, wide| p.distance(at) < reach + wide);
        let mut all = std::mem::take(&mut self.encounters);
        for e in all.iter_mut().filter(|e| !e.over() && matches!(e.what, Meeting::Funeral | Meeting::Sleepers | Meeting::TenPaces) && e.at.distance(at) < BLAST_HEARD) { self.deals(e, Deal::Shot(who, at, Vec3::Y, 0.0)) }
        all.append(&mut self.encounters);
        self.encounters = all;
    }
    /// Cars that come too fast, and what burns.
    pub(in crate::sim) fn dangers_strike(&mut self) {
        const EVERY: u64 = 4;
        if !self.steps.is_multiple_of(EVERY) || self.events.is_empty() && self.encounters.is_empty() { return }
        let cars: Vec<_> = self.cars.iter().filter(|c| c.vel.length() > CAR_FAST).map(|c| (c.seats.first().copied().flatten(), c.at, c.yaw, c.half())).collect();
        for (who, at, yaw, half) in cars {
            let who = who.unwrap_or(self.me);
            let f = crate::sim::body::flat(yaw);
            let r = glam::Vec2::new(-f.y, f.x);
            self.strikes(who, |p, wide| { let d = xz(p - at); d.dot(f).abs() < half.z + CAR_WIDER + wide * 0.5 && d.dot(r).abs() < half.x + CAR_WIDER + wide * 0.5 && (p.y - at.y).abs() < 2.0 });
        }
        let fires: Vec<_> = self.patches.iter().filter(|p| p.what == Stuff::Firebomb).map(|p| (p.by.unwrap_or(self.me), p.at)).collect();
        for (who, at) in fires { self.strikes(who, |p, _| xz(p - at).length() < FIRE_NEAR && (p.y - at.y).abs() < 2.0) }
    }

    /// Whoever and whatever waits where `hit` says that it hits.
    fn strikes(&mut self, who: Who, hit: impl Fn(Vec3, f32) -> bool) {
        let events: Vec<u32> = self.events.iter().filter(|e| e.waits() && hit(e.at + Vec3::Y * MIDDLE, WIDE)).map(|e| e.id).collect();
        for id in events { self.event_struck(who, id) }
        let mut all = std::mem::take(&mut self.encounters);
        for e in all.iter_mut().filter(|e| !e.over()) {
            let there = match (e.what, e.act) {
                (Meeting::Giant, Act::Waits) => hit(e.at + Vec3::Y * MIDDLE, GIANT_WIDE),
                (Meeting::Wedding, Act::Waits) => hit(e.at + Vec3::Y * MIDDLE, WIDE) || hit(e.spot(0) + Vec3::Y * MIDDLE, WIDE),
                (Meeting::TwoVoices, Act::Waits | Act::Begun) => (0..2).any(|n| e.n[0] & (1 << n) == 0 && hit(e.spot(n) + Vec3::Y * MIDDLE, WIDE)),
                _ => stands_there(e) && hit(e.at + Vec3::Y * MIDDLE, WIDE),
            };
            if there { self.encounter_struck(e, who) }
        }
        all.append(&mut self.encounters);
        self.encounters = all;
    }

    fn event_struck(&mut self, who: Who, id: u32) {
        let Some(e) = self.events.iter().find(|e| e.id == id).copied() else { return };
        // What was going to jump, jumps.
        if matches!(e.turn, Turn::Ambush | Turn::Mimic | Turn::Duel | Turn::Bang | Turn::Thief) { self.answer(who, id); return }
        let words = match e.facts().prop { Prop::Stranger | Prop::Camper | Prop::Small | Prop::ScrapMan => RAN[usize::from(e.call) % RAN.len()], Prop::Pinned => LAY, _ => return };
        self.tell(Tell::Speech { at: e.at + Vec3::Y * 1.9, words: words.into() });
        self.tell(Tell::Cue { cue: Cue::Scream, at: e.at });
        if let Some(e) = self.events.iter_mut().find(|e| e.id == id) { e.stage = Stage::Over(GONE_IN) }
        self.tell_events();
    }

    fn encounter_struck(&mut self, e: &mut Encounter, who: Who) {
        let at = e.at;
        match e.what {
            Meeting::Giant => { self.deals(e, Deal::Used(who, 1)); return }
            Meeting::RedLight if e.fate == 1 => { self.deals(e, Deal::Used(who, 0)); return }
            Meeting::BehindYou if e.fate == 1 => { self.asked_what(e, who, false); return }
            Meeting::TenPaces => {
                self.closes(e, "YOU COULD HAVE SAID YES. HE TAKES IT AS ONE.");
                self.lets_out(e, Kind::Rustler, 1, at, who);
                return;
            }
            Meeting::CallsAgain => match super::late::why(e) {
                // These have not come to talk, or have an answer to that.
                Later::GiantBrother | Later::Hunters | Later::Rival => return,
                Later::Loan | Later::ParcelKept | Later::ParcelOpened => { self.answers_again(e, who, 1); return }
                Later::GiantFriend => { self.closes(e, "IT TAKES ITS HAND BACK. THE HAND IS A FIST."); self.lets_out(e, Kind::Hauler, 0, at, who); return }
                Later::Grateful | Later::Robber | Later::Guest => {}
            },
            Meeting::Auction => self.bid_back(e),
            Meeting::TwoVoices => { self.sounds(Cue::Crash, at); self.closes(e, LAY); return }
            _ => {}
        }
        self.sounds(Cue::Scream, at);
        let words = if e.what == Meeting::Cat { "MRRAW. IT IS GONE." } else { RAN[e.odd(93, RAN.len() as u32) as usize] };
        self.closes(e, words);
        // Away from whoever it was.
        let away = xz(at - self.of(who)).normalize_or(glam::Vec2::X) * RUNS;
        e.vel = Vec3::new(away.x, 0.0, away.y);
    }

    /// Whoever's bid it is has it back.
    pub(super) fn bid_back(&mut self, e: &mut Encounter) {
        if let Some(was) = e.who.take() { self.tell_one(was, Tell::Refund(vec![Heap { what: Stuff::Token, many: e.n[0].max(0) as u16 }])) }
    }
}

/// Whether somebody who minds stands in the middle of it now.
fn stands_there(e: &Encounter) -> bool {
    use Act::{Begun, Ends, Turns, Waits};
    match e.what {
        Meeting::Lender | Meeting::Parcel | Meeting::TenPaces => e.act == Waits,
        Meeting::LanternWalk | Meeting::Shelter | Meeting::RedLight | Meeting::BehindYou | Meeting::Auction | Meeting::PasserBy => matches!(e.act, Waits | Begun),
        Meeting::Wedding => matches!(e.act, Begun | Turns),
        Meeting::CallsAgain | Meeting::Cups | Meeting::Chairs => true,
        Meeting::Cat => matches!(e.act, Waits | Begun | Ends),
        Meeting::HideAndSeek => matches!(e.act, Waits | Ends),
        _ => false,
    }
}
