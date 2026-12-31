//! Bodies are made on another thread: one is a dozen limbs of many parts each, and takes four milliseconds. Whoever
//! comes is made as soon as the rules know of them, and shown once they are ready, two or three pictures later.

use super::{easel::{Easel, key}, shapes::Built};
use crate::{data::{bodies::{self, Body}, foes::Kind}, sim::foe::{Foe, Side}};
use bevy::prelude::*;
use std::{collections::{HashMap, HashSet}, sync::{Mutex, mpsc::{Receiver, Sender, channel}}};

/// Which body it is that a foe has.
#[derive(Clone, Copy)]
enum Which { Person(u32), Kind(Kind, u32) }

/// What a foe looks like, by a number, and how to make it.
fn which(f: &Foe) -> (u64, Which) {
    // One without all its sirens looks it.
    let look = if f.kind.sirens() > 0 { u32::from(f.broken) } else { f.id % bodies::LOOKS };
    if f.side == Side::Friend && matches!(f.kind, Kind::Usher | Kind::Rustler) { (key(("friend", look)), Which::Person(look)) } else { (key((f.kind, look)), Which::Kind(f.kind, look)) }
}

/// The number of what a foe looks like.
pub fn looks_of(f: &Foe) -> u64 { which(f).0 }

/// The limb of a body, as the easel knows it.
pub fn limb(looks: u64, n: usize) -> u64 { key(("limb", looks, n)) }

struct Ready { looks: u64, body: Body, limbs: Vec<(u64, [Option<Mesh>; 2])> }

fn made(looks: u64, which: Which) -> Ready {
    let body = match which { Which::Person(look) => bodies::person((look + 3) as u8, look + 2), Which::Kind(kind, look) => bodies::of(kind, look) };
    let limbs = body.limbs.iter().enumerate().filter(|(_, l)| !l.model.parts.is_empty()).map(|(n, l)| {
        let mut b = Built::default();
        b.model(&l.model);
        (limb(looks, n), b.meshes())
    }).collect();
    Ready { looks, body, limbs }
}

/// Whoever makes them, and what is on its way. The thread ends by itself when nobody asks any more.
#[derive(Default)]
pub struct Ahead { hand: Option<(Sender<(u64, Which)>, Mutex<Receiver<Ready>>)>, asked: HashSet<u64>, failed: bool }

impl Ahead {
    /// Asks for the bodies of all who came, and takes in what is ready: one a picture.
    pub fn go_on(&mut self, foes: &[Foe], bodies: &mut HashMap<u64, Body>, easel: &mut Easel, meshes: &mut Assets<Mesh>) {
        if self.hand.is_none() && !self.failed {
            let (ask, jobs) = channel::<(u64, Which)>();
            let (tell, done) = channel();
            let hand = std::thread::Builder::new().name("bodies".into()).spawn(move || while let Ok((looks, which)) = jobs.recv() { if tell.send(made(looks, which)).is_err() { return } });
            match hand { Ok(_) => self.hand = Some((ask, Mutex::new(done))), Err(_) => self.failed = true }
        }
        let Some((ask, done)) = &self.hand else { return };
        let come = done.lock().ok().and_then(|d| d.try_recv().ok());
        if let Some(r) = come {
            self.asked.remove(&r.looks);
            for (shape, limbs) in r.limbs { easel.has(shape, limbs.map(|m| m.map(|m| meshes.add(m)))) }
            bodies.insert(r.looks, r.body);
        }
        for f in foes {
            let (looks, which) = which(f);
            if !bodies.contains_key(&looks) && self.asked.insert(looks) && ask.send((looks, which)).is_err() { self.failed = true }
        }
        // Without anybody to make them they are made where they are drawn, as everything else is.
        if self.failed { (self.hand, self.asked) = (None, HashSet::new()) }
    }

    /// It is on its way: there is nothing to show yet.
    pub fn waits(&self, looks: u64) -> bool { self.asked.contains(&looks) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_comes_from_another_thread_whole() {
        let (mut ahead, mut bodies, mut easel, mut meshes) = (Ahead::default(), HashMap::new(), Easel::default(), Assets::<Mesh>::default());
        let foes = [Foe::new(1, Kind::Husk, 3, Vec3::ZERO), Foe::new(5, Kind::Husk, 3, Vec3::ZERO), Foe::new(2, Kind::Hound, 3, Vec3::ZERO)];
        ahead.go_on(&foes, &mut bodies, &mut easel, &mut meshes);
        assert!(foes.iter().all(|f| ahead.waits(looks_of(f)) || bodies.contains_key(&looks_of(f))));
        for _ in 0..2000 { if bodies.len() == 2 { break } std::thread::sleep(std::time::Duration::from_millis(5)); ahead.go_on(&foes, &mut bodies, &mut easel, &mut meshes); }
        assert_eq!(bodies.len(), 2, "two who look the same are made once");
        for f in &foes {
            let looks = looks_of(f);
            assert!(!ahead.waits(looks));
            for (n, l) in bodies[&looks].limbs.iter().enumerate() { assert_eq!(easel.knows(limb(looks, n)), !l.model.parts.is_empty()) }
        }
    }
}
