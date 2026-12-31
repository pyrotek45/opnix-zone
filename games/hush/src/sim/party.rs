//! More than one delver. The rules are written for whoever is *in hand* ([`Game::body`],
//! [`Game::save`] and the rest); the others wait in [`Game::others`] and are taken in hand
//! when it is their turn, or when a foe has turned on them. The story is always the
//! host's: it stays in the hand whoever is taken up ([`Save::trade_tale`]), so each guest
//! keeps their own story, untouched, at home.

use super::{
    game::{Friend, Fx, Game, Input, STEP, Snd},
    hero::{Body, Do},
    map::{Floor, ahead},
    menu::{Goods, Open, Page, Then},
    save::Save,
};
use crate::data::{perks::{Perk, Sum}, story::Who};
use glam::{IVec2, Vec2};
use serde::{Deserialize, Serialize};

/// The most who can go down together.
pub const SEATS: usize = 4;
/// Seconds of holding on to get someone up, and how near one must be.
pub const LIFT: f32 = 1.8;
pub const LIFT_REACH: f32 = 2.1;
/// The stair waits for everyone who stands within this, and for so long.
const GATHER: f32 = 9.0;
const PATIENCE: f32 = 10.0;
/// Metres from the middle of a guardian's hall that are surely still in it.
const HALL: f32 = 12.0;

/// A delver who is not in hand.
#[derive(Clone, Debug)]
pub struct Soul {
    /// Their place at the table. The host is 0.
    pub id: u8,
    pub save: Save,
    pub sum: Sum,
    pub body: Body,
    pub input: Input,
    pub pages: Vec<Open>,
    pub shelves: Vec<(Who, Vec<Goods>)>,
    pub mark: super::menu::Bookmark,
    pub hitstop: f32,
    pub friend: Option<Friend>,
    pub down: Option<Down>,
    pub fx: Vec<Fx>,
    pub leave: Option<super::menu::Leave>,
    pub settings: bool,
    pub guide: bool,
    /// Played on another machine.
    pub far: bool,
    pub(super) shared: usize,
    pub(super) flow: Vec<u16>,
    pub(super) flow_from: IVec2,
}

impl Soul {
    pub(super) fn stranger(id: u8, save: Save, sum: Sum, at: Vec2) -> Self {
        Self {
            id, body: Body::new(&save, &sum, at, 0.0), sum, save, input: Input::default(), pages: Vec::new(), shelves: Vec::new(), mark: Default::default(), hitstop: 0.0, friend: None, down: None,
            fx: Vec::new(), shared: 0, leave: None, settings: false, guide: false, far: false, flow: Vec::new(), flow_from: IVec2::MIN,
        }
    }
}

/// Fallen, with others still standing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Down {
    /// Seconds down, and seconds somebody has been getting them up.
    pub t: f32,
    pub lift: f32,
}

/// Somebody is at a way down, and waits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub at: Vec2,
    pub name: String,
    pub by: u8,
    pub t: f32,
    pub to: u16,
}

impl Fx {
    /// As whoever stood by sees it.
    pub(super) fn of_another(&self) -> Self {
        let mut fx = self.clone();
        if let Fx::Harm { mine, .. } = &mut fx {
            *mine = false;
        }
        fx
    }

    /// Whether everyone gets it, or only the one it happened to.
    pub(super) fn is_shared(&self) -> bool {
        match self {
            Fx::Sound(_, at) => at.is_some(),
            Fx::Harm { .. } | Fx::Chips { .. } | Fx::Wave { .. } | Fx::Ping { .. } | Fx::Enter | Fx::Changed | Fx::Saved => true,
            Fx::Swing(..) | Fx::Shake(_) | Fx::Knock(_) | Fx::Rumble(..) | Fx::Bleed(_) | Fx::Banner(..) | Fx::Cry(_) | Fx::Note(_) | Fx::Learned(_) => false,
        }
    }
}

/// What others hear of what a delver hears of themselves.
pub(super) fn overheard(sound: Snd) -> bool {
    matches!(sound, Snd::Step | Snd::WetStep | Snd::Dodge | Snd::Clean | Snd::Swing | Snd::BigSwing | Snd::Loose | Snd::Block | Snd::Perfect | Snd::GuardBreak | Snd::Hurt | Snd::Fire | Snd::Frost | Snd::Light | Snd::Heal | Snd::Ward | Snd::Blink | Snd::Drink | Snd::Lamp | Snd::LampOut | Snd::Fall | Snd::Level | Snd::ArtWind | Snd::Art)
}

impl Game {
    pub fn alone(&self) -> bool {
        self.others.is_empty()
    }
    pub fn many(&self) -> usize {
        self.others.len() + 1
    }
    /// Everyone's place, whoever is in hand first.
    pub fn ids(&self) -> Vec<u8> {
        std::iter::once(self.me).chain(self.others.iter().map(|o| o.id)).collect()
    }
    /// Everyone's body and place, and whether they are on their feet.
    pub fn bodies(&self) -> impl Iterator<Item = (u8, &Body, bool)> + '_ {
        std::iter::once((self.me, &self.body, self.down.is_none())).chain(self.others.iter().map(|o| (o.id, &o.body, o.down.is_none())))
    }
    pub fn name_of(&self, id: u8) -> &str {
        if id == self.me { &self.save.name } else { self.others.iter().find(|o| o.id == id).map_or("", |o| &o.save.name) }
    }

    /// Those on their feet who are nearest a place; whoever is in hand if nobody is.
    pub fn nearest(&self, at: Vec2) -> u8 {
        self.bodies().filter(|(_, _, up)| *up).min_by(|a, b| a.1.at.distance_squared(at).total_cmp(&b.1.at.distance_squared(at))).map_or(self.me, |(id, ..)| id)
    }

    /// The nearest of those who are played on this machine.
    pub(super) fn nearest_here(&self, at: Vec2) -> u8 {
        let far = |id: u8| if id == self.me { self.far } else { self.others.iter().any(|o| o.id == id && o.far) };
        self.bodies().filter(|(id, _, up)| *up && !far(*id)).min_by(|a, b| a.1.at.distance_squared(at).total_cmp(&b.1.at.distance_squared(at))).map_or(self.me, |(id, ..)| id)
    }

    /// Gives everyone else what just happened, if it was the sort of thing one sees from
    /// across a room.
    fn share(&mut self) {
        let from = self.shared.min(self.fx.len());
        if !self.others.is_empty() {
            let at = self.body.at;
            for fx in &self.fx[from..] {
                let seen = match fx {
                    Fx::Sound(sound, None) if overheard(*sound) => Fx::Sound(*sound, Some(at)),
                    fx if fx.is_shared() => fx.of_another(),
                    _ => continue,
                };
                for o in &mut self.others {
                    o.fx.push(seen.clone());
                    o.shared = o.fx.len();
                }
            }
        }
        self.shared = self.fx.len();
    }

    /// Puts down whoever is in hand and takes up the `n`th of the others, who leaves their
    /// place to them.
    fn trade(&mut self, n: usize) {
        self.share();
        let o = &mut self.others[n];
        std::mem::swap(&mut self.save, &mut o.save);
        self.save.trade_tale(&mut o.save);
        std::mem::swap(&mut self.me, &mut o.id);
        std::mem::swap(&mut self.sum, &mut o.sum);
        std::mem::swap(&mut self.body, &mut o.body);
        std::mem::swap(&mut self.pages, &mut o.pages);
        std::mem::swap(&mut self.shelves, &mut o.shelves);
        std::mem::swap(&mut self.mark, &mut o.mark);
        std::mem::swap(&mut self.hitstop, &mut o.hitstop);
        std::mem::swap(&mut self.friend, &mut o.friend);
        std::mem::swap(&mut self.down, &mut o.down);
        std::mem::swap(&mut self.fx, &mut o.fx);
        std::mem::swap(&mut self.shared, &mut o.shared);
        std::mem::swap(&mut self.far, &mut o.far);
        std::mem::swap(&mut self.leave, &mut o.leave);
        std::mem::swap(&mut self.settings, &mut o.settings);
        std::mem::swap(&mut self.guide, &mut o.guide);
        std::mem::swap(&mut self.flow, &mut o.flow);
        std::mem::swap(&mut self.flow_from, &mut o.flow_from);
    }

    /// Does something with that delver in hand.
    pub fn with<R>(&mut self, id: u8, f: impl FnOnce(&mut Self) -> R) -> R {
        match self.others.iter().position(|o| o.id == id) {
            Some(n) => {
                self.trade(n);
                let out = f(self);
                self.trade(n);
                out
            }
            None => f(self),
        }
    }

    /// Does something with each delver in hand in turn.
    pub fn everyone(&mut self, mut f: impl FnMut(&mut Self)) {
        f(self);
        for n in 0..self.others.len() {
            self.trade(n);
            f(self);
            self.trade(n);
        }
    }

    /// Says it to everyone. What comes after it is only for whoever is in hand.
    pub fn tell(&mut self, name: &str, lines: &[&str], then: Then) {
        let whose = self.me;
        self.everyone(|g| g.say(name, lines, if g.me == whose { then.clone() } else { Then::Nothing }));
    }
    /// The host decides how the story goes.
    pub(super) fn tell_host(&mut self, name: &str, lines: &[&str], then: Then) {
        self.everyone(|g| g.say(name, lines, if g.me == 0 { then.clone() } else { Then::Nothing }));
    }
    pub fn banner(&mut self, big: impl Into<String>, small: impl Into<String>) {
        let (big, small) = (big.into(), small.into());
        self.everyone(|g| g.fx.push(Fx::Banner(big.clone(), small.clone())));
    }
    pub(super) fn note_others(&mut self, text: &str) {
        for o in &mut self.others {
            o.fx.push(Fx::Note(text.into()));
            o.shared = o.fx.len();
        }
    }

    /// Someone sits down with their own delver. They come in beside the host. Says which
    /// place is theirs, or that there is none.
    pub fn join(&mut self, save: Save) -> Option<u8> {
        let id = (1..SEATS as u8).find(|id| !self.ids().contains(id))?;
        let mut save = save.made_sound();
        save.life = save.life.max(1.0);
        let sum = save.sum();
        let at = self.beside(id);
        let before = self.others.len();
        let (name, seed) = (save.name.clone(), save.seed);
        let back = self.missed.iter().position(|m| m.0 == name && m.1 == seed).map(|i| self.missed.remove(i)).is_some();
        let mut soul = Soul::stranger(id, save, sum, at);
        // The first thing they see is a face they know.
        let yaw = if at.distance(self.body.at) > 0.3 { super::map::toward(self.body.at - at) } else { self.body.yaw };
        (soul.body.yaw, soul.fx, soul.shared) = (yaw, vec![Fx::Enter], 1);
        self.others.push(soul);
        self.regauge(before);
        self.with(id, |g| {
            g.restock();
            g.walk_flow();
        });
        let vigil = self.vigil.is_some();
        let (host, line) = (self.save.name.clone(), if back { format!("{name} IS BACK.") } else if vigil { format!("{name} SITS DOWN BY THE SPRING.") } else { format!("{name} COMES DOWN THE ROAD WITH A LAMP.") });
        self.note(line.clone());
        self.note_others(&line);
        self.with(id, |g| g.fx.push(if vigil { Fx::Banner(format!("{host}'S VIGIL"), "EVERYONE STARTS WITH NOTHING. HOW DEEP CAN YOU GET?".into()) } else { Fx::Banner(format!("{host}'S NIGHT"), "WHAT YOU FIND IS YOURS. THE STORY IS THEIRS.".into()) }));
        Some(id)
    }

    /// Someone goes home. Gives back what they had with them.
    pub fn part(&mut self, id: u8) -> Option<Save> {
        let n = self.others.iter().position(|o| o.id == id)?;
        self.with(id, Game::keep_body);
        let soul = self.others.remove(n);
        self.is_missed(&soul.save);
        self.missed.push((soul.save.name.clone(), soul.save.seed));
        // Nothing they had begun is left for whoever sits here next.
        self.hushed.retain(|q| *q != id);
        self.trades.retain(|t| t.sides(id).is_none());
        self.call.take_if(|c| c.by == id);
        self.flags.retain(|f| f.by != id);
        // Nor does somebody else's wager pay out to them.
        self.ways.next.stakes.retain(|s| s.0 != id);
        self.ways.now.stakes.retain(|s| s.0 != id);
        if let Some(place) = &mut self.place {
            place.forget(id);
        }
        self.regauge(self.others.len() + 1);
        self.drops.retain(|d| d.whose != id);
        let line = format!("{} WENT HOME.", soul.save.name);
        self.note(line.clone());
        self.note_others(&line);
        for foe in &mut self.foes {
            if foe.whom == id {
                foe.whom = self.me;
            }
        }
        Some(soul.save)
    }

    /// Where that place stands about the one in hand, or about the start of a floor.
    pub(super) fn beside(&self, id: u8) -> Vec2 {
        self.around(self.body.at, self.body.yaw, id)
    }
    pub(super) fn around(&self, at: Vec2, yaw: f32, id: u8) -> Vec2 {
        let turn = [0.0, 1.57, -1.57, std::f32::consts::PI][usize::from(id) % 4];
        // Any side of them will do that is really clear of the walls, and that one could walk to.
        let sides = [0.0, 0.8, -0.8, 1.57, -1.57, 2.4, -2.4, std::f32::consts::PI];
        let spots = sides.iter().flat_map(|more| [1.5f32, 1.0].map(|far| at + ahead(yaw + turn + more) * far));
        let taken = |to: Vec2| self.floor.props.iter().any(|p| p.prop.bulk(p.used).is_some_and(|w| p.at.distance(to) < w + super::hero::WIDE));
        spots.map(|to| (to, self.floor.slide(to, super::hero::WIDE + 0.15, false))).find(|(to, slid)| to.distance(*slid) < 0.02 && !taken(*slid) && self.floor.clear(at, *to, 0.3)).map_or(at, |(to, _)| to)
    }

    /// One sixtieth of a second for all of them. A page stops only whoever is reading it.
    pub(super) fn step_party(&mut self, input: &Input) {
        self.time += STEP;
        if self.dying.is_some() {
            self.world += f64::from(STEP * 0.4);
            self.foes_step(STEP * 0.4);
            self.fall();
            return self.share();
        }
        let on = self.floor.number;
        self.one(input);
        for n in 0..self.others.len() {
            let ask = self.others[n].input;
            // What is held goes on until they say otherwise; what is pressed is pressed once.
            self.others[n].input = ask.held();
            self.trade(n);
            self.one(&ask);
            self.trade(n);
        }
        if self.floor.number != on {
            return self.share();
        }
        self.crawl -= STEP;
        let world = if self.crawl > 0.0 { STEP * 0.45 } else { STEP };
        self.flowing = world;
        self.world += f64::from(world);
        self.foes_step(world);
        self.ask_what_becomes();
        self.shots_step(world);
        self.fields_step(world);
        self.perils_step(world);
        self.omen_step(world);
        self.riddle_step();
        self.vigil_step(world);
        self.company_step(world);
        self.way_step(world);
        self.dread_step(world);
        if self.away {
            self.flag_step();
        } else {
            self.everyone(|g| if !g.far { g.flag_step() });
        }
        self.glory_step(world);
        self.everyone(|g| {
            if g.body.life <= 0.0 && g.down.is_none() && !g.far {
                g.go_down();
            }
        });
        if let Some(call) = &mut self.call {
            call.t += STEP;
            if call.t > 45.0 {
                self.call = None;
            }
        }
        if self.bodies().all(|(_, _, up)| !up) && !self.somebody_will_rise() {
            self.everyone(|g| g.pages.clear());
            self.fall();
        }
        self.share();
    }

    pub(super) fn one(&mut self, input: &Input) {
        if let Some(down) = self.down {
            return self.lie(down);
        }
        if self.far {
            // They walk and strike where they are. Here they are only stood among the rest.
            self.walk_flow();
            return self.lifting(input);
        }
        if self.paused() {
            self.body.pace = Vec2::ZERO;
            self.body.blocking = false;
            // Nobody stops the story for them, so a fallen page is only theirs to shut.
            self.menu_step(&input.menu);
        } else {
            self.save.played += STEP;
            self.hear(input);
            if self.opens(input) {
                return;
            }
            if self.hitstop > 0.0 {
                self.hitstop -= STEP;
                self.body.late = self.body.late.then(*input);
                return;
            }
            let input = &std::mem::take(&mut self.body.late).then(*input);
            self.lifting(input);
            self.hero_step(input, STEP);
        }
        self.friend_step(STEP);
        // Nothing comes into a pack that is being looked through: the rows would move.
        if !self.paused() {
            self.drops_step(STEP);
        }
        self.floor_step(STEP);
    }

    /// Whether one of the fallen has yet to get up by themselves, as they can once a floor.
    fn somebody_will_rise(&mut self) -> bool {
        let mut will = false;
        self.everyone(|g| will |= g.down.is_some() && g.sum.has(Perk::Unbroken) && g.body.rose != Some(g.floor.number));
        will
    }

    pub(super) fn go_down(&mut self) {
        self.down = Some(Down::default());
        self.body.life = 0.0;
        self.body.now = Do::Stand;
        (self.body.blocking, self.body.lock, self.body.burning, self.body.pace) = (false, None, 0.0, Vec2::ZERO);
        self.pages.clear();
        self.sound(Snd::Fall);
        self.fx.push(Fx::Rumble(1.0, 1.0, 0.5));
        let line = format!("{} IS DOWN.", self.save.name);
        self.note_others(&line);
        let learned = self.undone_by().map_or(String::new(), |l| format!(" {l}"));
        self.fx.push(Fx::Banner(String::new(), format!("YOU ARE DOWN. SOMEBODY IS STILL STANDING.{learned}")));
    }

    /// What did it, and how it is beaten: a fall is worth something if it teaches.
    pub(super) fn undone_by(&self) -> Option<String> {
        let at = self.body.at;
        let near = |f: &&super::foe::Foe| f.alive() && f.at.distance(at) < 24.0;
        let foe = self.body.grudge.and_then(|id| self.foes.iter().find(|f| f.id == id)).filter(near)
            // A shot or a fire has nobody's name on it: whoever stands nearest and is awake.
            .or_else(|| self.foes.iter().filter(near).filter(|f| f.awake()).min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at))))?;
        let facts = foe.kind.facts();
        Some(format!("{}: {}", foe.name(), facts.beaten).trim_end_matches([' ', ':']).to_string())
    }

    fn lie(&mut self, down: Down) {
        self.body.pace = Vec2::ZERO;
        // What was begun and let go of slips away.
        let lift = (down.lift - STEP * 0.5).max(0.0);
        self.down = Some(Down { t: down.t + STEP, lift });
        if down.lift >= LIFT {
            let warm = self.others.iter().filter(|o| o.down.is_none() && o.body.at.distance(self.body.at) < LIFT_REACH + 1.0).map(|o| o.sum.get(Perk::Warmhand)).max().unwrap_or(0);
            self.get_up(0.4 + warm as f32 / 100.0);
        } else if down.t > 2.5 && self.sum.has(Perk::Unbroken) && self.body.rose != Some(self.floor.number) {
            self.body.rose = Some(self.floor.number);
            self.get_up(0.35);
        }
    }

    pub(super) fn get_up(&mut self, share: f32) {
        self.down = None;
        self.body.life = self.body.max_life * share;
        self.body.breath = self.body.max_breath;
        // Long enough to get out from under whatever did it.
        self.body.ward = self.body.max_life * 0.25;
        self.body.unseen = self.body.unseen.max(1.0);
        self.sound(Snd::Heal);
        self.fx.push(Fx::Banner(String::new(), "UP.".into()));
    }

    /// Whoever is down and near enough to be got up.
    pub fn fallen_near(&self) -> Option<(u8, Down)> {
        self.others.iter().filter(|o| o.body.at.distance(self.body.at) < LIFT_REACH).find_map(|o| o.down.map(|d| (o.id, d)))
    }

    fn lifting(&mut self, input: &Input) {
        let Some((id, _)) = self.fallen_near().filter(|_| input.act_held && matches!(self.body.now, Do::Stand)) else { return };
        let quick = self.sum.has(Perk::Shoulder);
        let mut rises = None;
        if let Some((at, Down { lift, .. })) = self.others.iter_mut().find(|o| o.id == id).and_then(|o| Some((o.body.at, o.down.as_mut()?))) {
            let was = *lift;
            // The half is what slips away meanwhile.
            *lift += STEP * if quick { 2.5 } else { 1.5 };
            if was < LIFT && *lift >= LIFT {
                self.credit_lift(self.me);
                rises = Some(at);
            }
        }
        if let Some(at) = rises {
            self.uprising(at);
        }
    }

    /// Whether everyone who can walk is here to go on together. If they are not, they are
    /// called; whoever asks again after a while goes, and takes them all along.
    pub(super) fn gathered(&mut self, at: Vec2, to: u16) -> bool {
        if self.alone() {
            return true;
        }
        let near = self.bodies().filter(|(id, _, up)| *up && (*id == self.me || !self.hushed.contains(id))).filter(|(_, b, _)| b.at.distance(at) < GATHER).count();
        let up = self.bodies().filter(|(id, _, up)| *up && (*id == self.me || !self.hushed.contains(id))).count();
        let waited = self.call.as_ref().is_some_and(|c| c.to == to && c.t > PATIENCE);
        if near == up || waited {
            self.call = None;
            return true;
        }
        let name = self.save.name.clone();
        if self.call.as_ref().is_none_or(|c| c.to != to) {
            self.note_others(&format!("{name} IS READY TO GO {}. COME ALONG.", if to == 0 { "HOME" } else { "DOWN" }));
            self.call = Some(Call { at, name, by: self.me, t: 0.0, to });
        }
        self.note(format!("{near} OF {up} ARE HERE. ASK AGAIN IN A WHILE AND ALL GO."));
        self.sound(Snd::Deny);
        false
    }

    /// Nobody is shut out of a guardian's hall.
    /// Its gate has just shut: whoever cannot walk to where `lord` stands is
    /// stood in the hall, as far from it as there is room.
    pub(super) fn draw_in(&mut self, lord: Vec2, middle: Vec2) {
        let within = self.floor.distances(Floor::cell(lord), super::map::Tile::walks);
        let inside = |at: Vec2| self.floor.index(Floor::cell(at)).is_some_and(|i| within[i] != u16::MAX);
        let out: Vec<u8> = self.bodies().filter(|(_, b, _)| !inside(b.at)).map(|(id, ..)| id).collect();
        if out.is_empty() {
            return;
        }
        let bare = |at: Vec2| !self.floor.props.iter().any(|p| p.prop.bulk(p.used).is_some_and(|w| p.at.distance(at) < w + 1.0));
        let to = (0..self.floor.tiles.len()).map(|i| Floor::middle(IVec2::new(i as i32 % self.floor.w, i as i32 / self.floor.w)))
            .filter(|at| inside(*at) && at.distance(middle) < HALL && bare(*at)).max_by(|a, b| a.distance(lord).total_cmp(&b.distance(lord))).unwrap_or(middle);
        let yaw = super::map::toward(lord - to);
        for id in out {
            let to = if id == self.me { to } else { self.around(to, yaw, id) };
            self.with(id, |g| {
                (g.body.at, g.body.yaw, g.flow_from) = (to, yaw, IVec2::MIN);
                g.note("A DOOR SHUTS BEHIND YOU. YOU ARE ON THE INSIDE OF IT.");
            });
        }
    }

    /// Which of them a foe is after: the nearest at first, and after that whoever it was on,
    /// unless they fall, or somebody else is much nearer, or keeps hurting it.
    pub(super) fn whom(&self, i: usize) -> u8 {
        if self.others.is_empty() {
            return self.me;
        }
        let foe = &self.foes[i];
        if !foe.awake() {
            return self.nearest(foe.at);
        }
        let score = |(id, b, _): &(u8, &Body, bool)| {
            b.at.distance(foe.at) - if *id == foe.whom { 2.5 } else { 0.0 } - if *id == foe.sore && foe.struck < 4.0 { 3.0 } else { 0.0 }
                + if matches!(self.floor.tile_at(b.at), super::map::Tile::Rock) || b.unseen > 0.0 { 20.0 } else { 0.0 }
        };
        // One who has dared it comes before all.
        if foe.dared.1 > 0.0 && self.bodies().any(|(id, _, up)| up && id == foe.dared.0) {
            return foe.dared.0;
        }
        // Not in the middle of a blow.
        let set = matches!(foe.state, super::foe::State::Wind { .. }) && self.bodies().any(|(id, _, up)| up && id == foe.whom);
        if set {
            return foe.whom;
        }
        self.bodies().filter(|(_, _, up)| *up).min_by(|a, b| score(a).total_cmp(&score(b))).map_or(self.me, |(id, ..)| id)
    }

    /// Each a new body, at the start of the floor there is now.
    pub(super) fn stand_all(&mut self) {
        let (start, yaw) = (self.floor.start, self.floor.start_yaw);
        let me = self.me;
        self.call = None;
        self.everyone(|g| {
            let down = g.down.take().is_some();
            let at = if g.me == me { start } else { g.around(start, yaw, g.me) };
            let (rose, art) = (g.body.rose, g.body.art);
            g.body = Body::new(&g.save, &g.sum, at, yaw);
            (g.body.rose, g.body.art) = (rose, art);
            if down {
                g.body.life = g.body.life.max(g.body.max_life * 0.3);
            }
            (g.friend, g.hitstop, g.flow_from) = (None, 0.0, IVec2::MIN);
            if g.me != me {
                g.pages.retain(|p| matches!(p.page, Page::Say { .. }));
            }
            g.walk_flow();
        });
    }

    /// A stranger's bright lamp counts as well as your own.
    pub fn is_lit(&self, at: Vec2) -> bool {
        let lit = |save: &Save, b: &Body| save.lamp && save.oil > 0.0 && b.at.distance(at) < 9.0 && self.floor.sees(b.at, at);
        lit(&self.save, &self.body) || self.others.iter().any(|o| lit(&o.save, &o.body))
    }

    pub fn cell_of(&self, id: u8) -> Option<IVec2> {
        self.bodies().find(|(i, ..)| *i == id).map(|(_, b, _)| Floor::cell(b.at))
    }
}
