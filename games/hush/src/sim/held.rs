//! Things put down, and places kept. Whatever is put down lies there for anyone. A party that
//! goes up to the town leaves the floor behind it exactly as it was, and everyone comes back
//! to where they stood.

use super::{
    far::Want,
    foe::Foe,
    game::{Drop, Fx, Game, Snd},
    map::{Floor, Placed, Prop, toward},
    menu::Page,
};
use crate::data::{arms::Element, gear::{Thing, Use}, regions::{self, REGIONS}};
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// Nothing that is after anyone may be nearer than this when a party goes up by itself.
const SAFE: f32 = 15.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Left {
    Thing(Thing),
    Use(Use),
}

impl Left {
    pub fn name(&self) -> String {
        match self {
            Left::Thing(t) => t.name(),
            Left::Use(u) => u.facts().0.into(),
        }
    }
}

pub struct Place {
    floor: Floor,
    pub(super) foes: Vec<Foe>,
    crowded: usize,
    drops: Vec<Drop>,
    seen: Vec<bool>,
    keys: u8,
    riddle: super::riddle::Riddle,
    night: super::omen::Night,
    dread: super::dread::Dread,
    flags: Vec<super::flag::Flag>,
    /// Who stood where, and which way they looked.
    spots: Vec<(u8, Vec2, f32)>,
}

impl Place {
    /// Their spot is not for whoever has their seat next.
    pub(super) fn forget(&mut self, id: u8) {
        self.spots.retain(|s| s.0 != id);
    }
}

impl Game {
    // ---- putting things down ----------------------------------------------------------

    /// Puts something from the pack on the ground. Says no to what is worn or marked to keep.
    pub fn put_down(&mut self, id: u32) -> bool {
        let Some(i) = self.save.pack.iter().position(|t| t.id == id) else { return false };
        if self.save.is_on(id) || self.save.pack[i].kept {
            self.note(if self.save.pack[i].kept { "YOU SAID YOU WOULD KEEP THAT." } else { "TAKE IT OFF FIRST." });
            self.sound(Snd::Deny);
            return false;
        }
        if self.is_quiet(None) || self.is_sworn() {
            return false;
        }
        let thing = self.save.pack.remove(i);
        self.leave_it(Left::Thing(Thing { fresh: false, ..thing }));
        true
    }

    pub fn put_down_use(&mut self, thing: Use) -> bool {
        if self.save.count(thing) == 0 {
            self.sound(Snd::Deny);
            return false;
        }
        if self.is_quiet(None) {
            return false;
        }
        self.save.uses[thing as usize] -= 1;
        self.leave_it(Left::Use(thing));
        true
    }

    fn leave_it(&mut self, left: Left) {
        self.note(format!("PUT DOWN: {}.{}", left.name(), if self.in_town() { " IT LIES HERE UNTIL YOU LEAVE THE GAME." } else { "" }));
        self.sound(Snd::Back);
        self.fx.push(Fx::Saved);
        if self.away { self.wants.push(Want::Leave(left)) } else { self.leave_here(left) }
    }

    /// The host lays it at the feet of whoever is in hand.
    pub(super) fn leave_here(&mut self, left: Left) {
        let near = |p: Vec2| self.floor.props.iter().any(|o| !o.used && o.at.distance(p) < 0.6);
        let (from, ahead) = (self.body.at, self.body.ahead());
        let at = (0..24).map(|i| from + Vec2::from_angle(ahead.to_angle() + i as f32 * 0.8) * (0.9 + i as f32 * 0.05)).find(|p| self.floor.clear(from, *p, 0.3) && !near(*p)).unwrap_or(from);
        let n = self.floor.left.len() as u16;
        self.floor.left.push(left);
        self.floor.props.push(Placed { prop: Prop::Left(n), at, yaw: self.body.yaw, used: false });
        self.fx.push(Fx::Changed);
    }

    /// Somebody takes it up again.
    pub(super) fn take_up(&mut self, prop: usize) {
        let Prop::Left(n) = self.floor.props[prop].prop else { return };
        let Some(left) = self.floor.left.get(usize::from(n)).cloned() else { return };
        match &left {
            Left::Thing(t) => {
                if self.save.pack.len() >= self.save.room() {
                    self.note("YOUR PACK IS FULL.");
                    return self.sound(Snd::Deny);
                }
                let id = self.save.gain(t.what, t.tier, t.traits.clone(), t.named);
                if let Some(new) = self.save.pack.iter_mut().find(|t| t.id == id) {
                    new.plus = t.plus;
                }
            }
            Left::Use(u) => {
                if self.save.stock(*u, 1) == 0 {
                    self.note(format!("{}: NO ROOM.", left.name()));
                    return self.sound(Snd::Deny);
                }
            }
        }
        self.floor.props[prop].used = true;
        self.note(left.name());
        self.sound(Snd::Find);
        self.fx.push(Fx::Changed);
        self.fx.push(Fx::Saved);
    }

    /// The town is built again each time. What lies about in it is not to go with it.
    pub(super) fn stow(&mut self) {
        if self.in_town() {
            let left = &self.floor.left;
            self.attic = self.floor.props.iter().filter_map(|p| match p.prop {
                Prop::Left(n) if !p.used => left.get(usize::from(n)).map(|l| (l.clone(), p.at)),
                _ => None,
            }).collect();
        }
    }

    pub(super) fn unstow(&mut self) {
        if !self.in_town() {
            return;
        }
        // The other side of a door that was left open.
        if self.place.as_ref().is_some_and(|p| p.floor.find(|p| p == Prop::Portal).is_some()) {
            let from = Floor::middle(glam::IVec2::new(31, 25));
            let near = |p: Vec2| self.floor.props.iter().any(|o| o.at.distance(p) < 1.5);
            let at = (0..32).map(|i| from + Vec2::from_angle(i as f32 * 0.785) * (2.6 + (i / 8) as f32 * 0.7)).find(|p| self.floor.clear(from, *p, 0.6) && !near(*p)).unwrap_or(from);
            self.floor.props.push(Placed { prop: Prop::Portal, at, yaw: toward(from - at), used: false });
        }
        for (n, (left, at)) in std::mem::take(&mut self.attic).into_iter().enumerate() {
            self.floor.left.push(left);
            self.floor.props.push(Placed { prop: Prop::Left(n as u16), at, yaw: 0.0, used: false });
        }
    }

    // ---- a door in the air -------------------------------------------------------------

    /// Why no door will open here, if none will.
    pub(super) fn no_door(&self) -> Option<&'static str> {
        if self.in_town() {
            Some("YOU ARE ALREADY HERE.")
        } else if self.vigil.is_some() {
            Some("THERE IS NO TOWN TO GO TO FROM HERE.")
        } else if self.lord.is_some() || self.floor.number == super::world::BARN {
            Some("IT WILL NOT OPEN HERE.")
        } else if self.floor.find(|p| p == Prop::Portal).is_some() {
            Some("ONE IS OPEN ALREADY.")
        } else {
            None
        }
    }

    pub fn open_portal(&mut self) {
        let (from, ahead) = (self.body.at, self.body.ahead());
        let near = |p: Vec2| self.floor.props.iter().any(|o| !o.used && o.at.distance(p) < 0.9);
        let at = (0..32).map(|i| from + Vec2::from_angle(ahead.to_angle() + [0.0, 0.5, -0.5, 1.0, -1.0, 1.8, -1.8, 3.0][i % 8]) * (2.2 - (i / 8) as f32 * 0.4)).find(|p| self.floor.clear(from, *p, 0.5) && !near(*p)).unwrap_or(from);
        self.floor.props.push(Placed { prop: Prop::Portal, at, yaw: toward(from - at), used: false });
        self.fx.push(Fx::Wave { at, radius: 2.4, element: Element::Light });
        self.fx.push(Fx::Changed);
        self.sound(Snd::Bell);
        self.sound(Snd::Blink);
        let name = self.save.name.clone();
        self.note_others(&format!("{name} HAS OPENED A DOOR TO THE TOWN. STEP THROUGH IT."));
    }

    pub(super) fn step_through(&mut self) {
        if self.in_town() {
            return self.go_back();
        }
        if self.lord.is_some() {
            self.note("NOT WITH THIS IN THE ROOM.");
            return self.sound(Snd::Deny);
        }
        if !self.gathered(self.body.at, 0) {
            return;
        }
        self.note_others("YOUR PLACE IS KEPT. THE DOOR IS STILL OPEN.");
        self.sound(Snd::Blink);
        self.go_home();
    }

    // ---- going up, and coming back ------------------------------------------------------

    /// Why the party cannot go up from here just now, if it cannot.
    pub fn stays(&self) -> Option<&'static str> {
        if self.in_town() {
            return Some("YOU ARE ALREADY HERE.");
        }
        if self.vigil.is_some() {
            return Some("THERE IS NO WAY UP FROM HERE.");
        }
        if self.lord.is_some() {
            return Some("NOT WITH THIS IN THE ROOM.");
        }
        if self.bodies().any(|(_, _, up)| !up) {
            return Some("NOT WITH SOMEBODY LYING HERE.");
        }
        let hunted = self.bodies().any(|(_, b, _)| b.since_hurt < 3.0 || self.foes.iter().any(|f| f.alive() && f.awake() && !f.tame && f.at.distance(b.at) < SAFE));
        hunted.then_some("NOT WITH SOMETHING AFTER YOU.")
    }

    /// Everybody up to the town. The floor waits for them.
    pub fn climb(&mut self) {
        if let Some(why) = self.stays() {
            self.note(why);
            return self.sound(Snd::Deny);
        }
        if self.away {
            return self.wants.push(Want::Climb);
        }
        let name = self.save.name.clone();
        self.note_others(&format!("{name} TAKES EVERYONE UP. YOUR PLACE IS KEPT."));
        self.sound(Snd::Bell);
        self.go_home();
    }

    /// Before a floor is left for the town.
    pub(super) fn keep_place(&mut self) {
        if self.in_town() || self.lord.is_some() || self.floor.number == super::world::BARN || self.floor.number == 0 {
            return;
        }
        let spots = self.bodies().map(|(id, b, _)| (id, b.at, b.yaw)).collect();
        self.kept = Some(self.floor.number);
        self.place = Some(Box::new(Place {
            floor: self.floor.clone(), foes: std::mem::take(&mut self.foes), drops: std::mem::take(&mut self.drops), seen: std::mem::take(&mut self.seen), keys: self.keys,
            riddle: std::mem::take(&mut self.riddle), night: std::mem::take(&mut self.night), dread: std::mem::take(&mut self.dread), flags: std::mem::take(&mut self.flags), spots, crowded: self.crowded,
        }));
    }

    /// Down to where they were, everyone.
    pub fn go_back(&mut self) {
        if !self.in_town() || self.kept.is_none() {
            return self.sound(Snd::Deny);
        }
        if self.away {
            return self.wants.push(Want::Return);
        }
        if !self.gathered(self.body.at, self.kept.unwrap_or(0)) {
            return;
        }
        let Some(p) = self.place.take() else { return };
        self.kept = None;
        self.everyone(Self::keep_body);
        self.stow();
        self.floor = p.floor;
        // It shuts behind the last of them.
        self.floor.props.retain(|p| p.prop != Prop::Portal);
        (self.shots, self.fields, self.lord, self.crawl) = (Vec::new(), Vec::new(), None, 0.0);
        self.perils.clear();
        (self.foes, self.drops, self.seen, self.keys, self.riddle, self.night) = (p.foes, p.drops, p.seen, p.keys, p.riddle, p.night);
        (self.dread, self.flags) = (p.dread, p.flags);
        self.crowded = p.crowded;
        self.drafts.clear();
        // Whatever was after them has lost interest, and nothing stands where they will.
        for i in 0..self.foes.len() {
            let f = &mut self.foes[i];
            if !f.alive() || f.hidden || f.tame {
                continue;
            }
            f.calm();
            for (_, at, _) in &p.spots {
                let off = f.at - *at;
                if off.length() < 6.0 {
                    let way = if off.length() > 0.1 { off.normalize() } else { Vec2::X };
                    let far = (0..8).map(|k| *at + Vec2::from_angle(way.to_angle() + k as f32 * 0.785) * 7.0).find(|to| self.floor.clear(f.at, *to, 0.5));
                    f.at = far.unwrap_or(f.at);
                }
            }
        }
        self.stand_all();
        let first = p.spots.iter().find(|s| s.0 == self.me).or(p.spots.first()).map_or((self.body.at, self.body.yaw), |s| (s.1, s.2));
        self.everyone(|g| {
            let (at, yaw) = p.spots.iter().find(|s| s.0 == g.me).map_or_else(|| (g.around(first.0, first.1, g.me), first.1), |s| (s.1, s.2));
            (g.body.at, g.body.yaw, g.flow_from) = (at, yaw, glam::IVec2::MIN);
            g.pages.retain(|p| matches!(p.page, Page::Say { .. }));
            g.walk_flow();
        });
        self.crowd_in();
        let number = self.floor.number;
        self.banner(REGIONS[self.floor.region].name, format!("FLOOR {}. JUST AS YOU LEFT IT.", regions::depth(number)));
        self.sound(Snd::Accept);
        self.fx.push(Fx::Enter);
        self.fx.push(Fx::Saved);
    }
}
