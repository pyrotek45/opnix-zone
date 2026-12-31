//! Machines breaking each other. Every part can take so much; blows, blades, flames and shots
//! wear it down, and then it comes off, taking along whatever only it held on. A machine is out
//! when its receiver breaks, when it leaves the arena, or when it has not moved for a while.

use super::*;

/// Seconds a machine may sit still.
pub const PATIENCE: f32 = 12.0;
/// A push of this size (per physics step) is only leaning.
const LEAN: f32 = 9.0;
/// Damage per unit of push above that.
const BLOW: f32 = 0.3;
/// Share of every blow that shakes the receiver as well, wherever it is.
const SHAKE: f32 = 0.3;
/// The most of a receiver that shaking takes in one go, and how much of that is ready again
/// after a second. Nobody is gone in a blink because three others arrived at once.
const JOLT: (f32, f32) = (0.3, 0.13);
/// Damage per unit of push and stud a second of slipping, for a cutting edge.
const SAW: f32 = 0.0028;

/// Why a machine is out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    /// Its receiver broke.
    Broken,
    /// It fell, sank or was thrown out.
    Gone,
    /// It did not move.
    Still,
}

/// How a battle ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ending {
    pub time: f32,
    /// None: nobody is left.
    pub winner: Option<usize>,
}

/// What a machine has been through.
#[derive(Clone, Debug, Default)]
pub struct Wounds {
    /// What each part can still take, and could at the start.
    pub left: Vec<f32>,
    pub full: Vec<f32>,
    pub broken: Vec<bool>,
    pub out: Option<(f32, Out)>,
    /// Damage done to others, and machines put out.
    pub dealt: f32,
    pub kills: u32,
    /// Seconds without power.
    pub stun: f32,
    /// Seconds since it last got anywhere.
    pub idle: f32,
    /// How much of its receiver was shaken loose lately. It dies down, and there is a most.
    jolt: f32,
    /// Where it was then, and which way its receiver faced.
    seen: (Vec3, Vec3),
    last: Option<usize>,
}

impl Wounds {
    pub(super) fn new(build: &Build, spawn: Pose) -> Self {
        let full: Vec<f32> = build.parts.iter().map(toughness).collect();
        Self { left: full.clone(), broken: vec![false; full.len()], full, seen: (spawn.at, spawn.rot * Vec3::X), ..Self::default() }
    }
}

/// How much damage a part takes before it comes off.
pub fn toughness(p: &crate::build::Part) -> f32 {
    let d = p.def();
    let stuff = if d.density.is_some() { 1.0 } else {
        match p.material { Material::Plastic => 1.0, Material::Wood => 0.8, Material::Steel => 2.2, Material::Rubber => 1.4, Material::Foam => 0.45, Material::Glide => 0.9 }
    };
    // Big things are tougher, but not in proportion.
    (13.0 + 6.0 * (d.cells.len() as f32).powf(0.6)) * stuff * d.tough
}

#[derive(Clone, Copy, Debug)]
struct Blow {
    to: (usize, usize),
    by: Option<usize>,
    hurt: f32,
    at: Vec3,
}

/// What the referee keeps.
#[derive(Default)]
pub(super) struct Fight {
    pub owner: HashMap<ColliderHandle, (usize, usize)>,
    blows: Vec<Blow>,
    pub over: Option<Ending>,
}

impl Sim {
    /// From now on machines can break each other. Before any machine is added.
    pub fn allow_battle(&mut self) {
        (self.fight, self.bump) = (Some(Fight::default()), true);
    }

    pub fn is_battle(&self) -> bool {
        self.fight.is_some()
    }

    pub fn ending(&self) -> Option<Ending> {
        self.fight.as_ref().and_then(|f| f.over)
    }

    /// Puts machine `k` of `n` on the ring around the middle of the arena, facing it.
    pub fn add_fighter(&mut self, build: Build, k: usize, n: usize) -> usize {
        let turn = std::f32::consts::PI + k as f32 / n.max(1) as f32 * std::f32::consts::TAU;
        let out = vec3(turn.cos(), 0.0, turn.sin());
        let rot = Quat::from_rotation_y((out.z).atan2(-out.x));
        let (lo, hi) = build.bounds().unwrap_or_default();
        let mid = (lo + hi).as_vec3() * 0.5;
        let at = self.level.start + out * self.level.ring - rot * vec3(mid.x, 0.0, mid.z) + Vec3::Y * (0.05 - build.floor());
        self.stand(build, Pose { at, rot })
    }

    /// 0 to 1: how much of the machine is left. Its receiver counts for half.
    pub fn health(&self, machine: usize) -> f32 {
        let m = &self.machines[machine];
        let w = &m.wounds;
        if w.out.is_some() { return 0.0 }
        let core = m.receiver.map_or(0.0, |i| w.left[i] / w.full[i]);
        let all: f32 = w.full.iter().sum();
        let left: f32 = w.left.iter().zip(&m.live).filter(|(_, live)| **live).map(|(l, _)| *l).sum();
        0.5 * core + 0.5 * left / all.max(1.0)
    }

    /// Which bodies the halves of each part are in, for those that are not where they were
    /// when the machine started: (part, half, body).
    pub fn scattered(&self, machine: usize) -> Vec<(u16, u8, u16)> {
        let m = &self.machines[machine];
        if !m.wounds.broken.contains(&true) { return Vec::new() }
        let first = m.build.skeleton().body;
        let mut out = Vec::new();
        for (i, (now, was)) in m.body_of.iter().zip(&first).enumerate() {
            for (n, (a, b)) in now.iter().zip(was).enumerate() {
                if a != b { out.push((i as u16, n as u8, *a as u16)) }
            }
        }
        out
    }

    /// Damage from everything that touches, once a physics step.
    pub(super) fn clash(&mut self) {
        let Some(fight) = &mut self.fight else { return };
        for pair in self.world.narrow_phase.contact_pairs() {
            let (a, b) = (fight.owner.get(&pair.collider1).copied(), fight.owner.get(&pair.collider2).copied());
            if a.is_none() && b.is_none() || a.map(|a| a.0) == b.map(|b| b.0) { continue }
            let push = pair.total_impulse_magnitude();
            if push < 0.05 { continue }
            // Ground and furniture do nothing by themselves; blades and hammers of the arena do.
            let mover = |h: ColliderHandle| {
                let body = self.world.colliders[h].parent()?;
                self.movers.iter().position(|m| m.0 == body).map(|i| &self.level.movers[i])
            };
            let edge = |who: Option<(usize, usize)>, h: ColliderHandle| match who {
                Some((m, p)) => { let d = self.machines[m].build.parts[p].def(); Some((d.bite, d.cut)) }
                None => mover(h).map(|m| if m.spin != Vec3::ZERO && m.block.ground == Ground::Metal { (1.5, 5.0) } else { (0.8, 0.0) }),
            };
            let (Some(ea), Some(eb)) = (edge(a, pair.collider1), edge(b, pair.collider2)) else { continue };
            let Some((manifold, contact)) = pair.find_deepest_contact() else { continue };
            let at = g(self.world.colliders[pair.collider1].position().transform_point(contact.local_p1));
            let speed = |h: ColliderHandle| self.world.colliders[h].parent().map_or(Vec3::ZERO, |b| g(self.world.bodies[b].velocity_at_point(v(at))));
            let n = g(manifold.data.normal);
            let slip = speed(pair.collider1) - speed(pair.collider2);
            let slip = (slip - n * slip.dot(n)).length().min(70.0);
            let mut most = 0.0_f32;
            for (to, by, (bite, cut)) in [(a, b, eb), (b, a, ea)] {
                let Some(to) = to else { continue };
                let hurt = (push.min(400.0) - LEAN).max(0.0) * BLOW * bite + push.clamp(0.4, 60.0) * slip * cut * SAW;
                if hurt <= 0.0 { continue }
                most = most.max(hurt);
                fight.blows.push(Blow { to, by: by.map(|b| b.0), hurt, at });
            }
            if most > 1.5 && self.events.len() < 30 { self.events.push(Event::Spark { at, force: most }) }
        }
    }

    /// Torches, guns, jammers and repair kits, once a tick. `m` is out of its place meanwhile.
    pub(super) fn strike(&mut self, m: &mut Machine, index: usize, i: usize) {
        let p = &m.build.parts[i];
        let Some(device) = p.def().device else { return };
        if !matches!(device, Device::Torch { .. } | Device::Cannon { .. } | Device::Jammer { .. } | Device::Mender { .. }) { return }
        let input = m.states[i].input * m.charge;
        let body = m.handles[m.body_of[i][0]];
        let pose = self.pose(body);
        let tip = p.def().looks.iter().filter(|l| l.node == 0).map(|l| l.at.x).fold(0.5, f32::max);
        let (from, dir) = (pose.point(p.point(vec3(tip, 0.0, 0.0))), pose.rot * p.orient().applyf(Vec3::X));
        let own = &m.handles;
        let foreign = |_: ColliderHandle, c: &Collider| c.parent().is_none_or(|b| !own.contains(&b));
        let look = |reach: f32| self.world.cast_ray(&Ray::new(v(from), v(dir)), reach, true, QueryFilter::default().predicate(&foreign));
        m.states[i].at -= DT;
        let ready = m.states[i].at <= 0.0;
        match device {
            Device::Torch { heat, reach } if input > 0.05 => if let Some((c, far)) = look(reach) && let Some(fight) = &mut self.fight && let Some(to) = fight.owner.get(&c) {
                fight.blows.push(Blow { to: *to, by: Some(index), hurt: heat * input * DT * (1.3 - far / reach), at: from + dir * far });
            },
            Device::Cannon { force, reach, reload } if input > 0.5 && ready => {
                m.states[i].at = reload;
                let hit = look(reach);
                let to = from + dir * hit.map_or(reach, |h| h.1);
                self.events.push(Event::Shot { from, to, hit: hit.is_some() });
                self.world.bodies[body].apply_impulse_at_point(v(-dir * force * 0.8), v(from), true);
                if let Some((c, _)) = hit {
                    if let Some(fight) = &mut self.fight && let Some(whom) = fight.owner.get(&c) { fight.blows.push(Blow { to: *whom, by: Some(index), hurt: force, at: to }) }
                    if let Some(b) = self.world.colliders[c].parent().filter(|b| self.world.bodies[*b].is_dynamic()) {
                        self.world.bodies[b].apply_impulse_at_point(v(dir * force * 0.8), v(to), true);
                    }
                }
            }
            Device::Jammer { reach, time } if input > 0.5 && ready => {
                let hit = look(reach);
                m.states[i].at = 8.0;
                self.events.push(Event::Zap { from, to: from + dir * hit.map_or(reach, |h| h.1) });
                if let Some(whom) = hit.and_then(|h| self.fight.as_ref()?.owner.get(&h.0).copied()) && let Some(w) = self.machines.get_mut(whom.0) { w.wounds.stun = time }
            }
            Device::Mender { rate } if input > 0.05 => {
                let w = &mut m.wounds;
                let worst = (0..w.left.len()).filter(|k| m.live[*k] && w.left[*k] < w.full[*k]).min_by(|a, b| (w.left[*a] / w.full[*a]).total_cmp(&(w.left[*b] / w.full[*b])));
                if let Some(k) = worst { w.left[k] = (w.left[k] + rate * input * DT).min(w.full[k]) }
            }
            _ => {}
        }
    }

    /// Hands out what was done this tick, and takes off what cannot stand any more.
    pub(super) fn mend_and_break(&mut self) {
        let Some(fight) = &mut self.fight else { return };
        let blows = std::mem::take(&mut fight.blows);
        let mut off: Vec<(usize, usize, Vec3)> = Vec::new();
        for m in &mut self.machines {
            if let Some(full) = m.receiver.and_then(|r| m.wounds.full.get(r)) { m.wounds.jolt = (m.wounds.jolt - JOLT.1 * full * DT).max(0.0) }
        }
        for b in blows {
            let m = &mut self.machines[b.to.0];
            let (core, live) = (m.receiver, m.live[b.to.1]);
            let w = &mut m.wounds;
            if w.broken[b.to.1] { continue }
            let hurt = b.hurt.min(w.left[b.to.1]);
            // Debris can be hit as often as anybody likes.
            let shaken = core.filter(|c| *c != b.to.1 && live && !w.broken[*c]).map(|c| (c, hurt * SHAKE));
            let shaken = shaken.map(|(c, hurt)| {
                let hurt = hurt.min((JOLT.0 * w.full[c] - w.jolt).max(0.0));
                w.jolt += hurt;
                (c, hurt)
            });
            for (i, hurt) in [Some((b.to.1, hurt)), shaken].into_iter().flatten() {
                w.left[i] = (w.left[i] - hurt).max(0.0);
                if w.left[i] <= 0.0 { w.broken[i] = true; off.push((b.to.0, i, b.at)) }
            }
            let counts = w.out.is_none() && live;
            if let Some(by) = b.by { w.last = Some(by); if counts { let w = &mut self.machines[by].wounds; w.dealt += hurt; if hurt > 0.4 { w.idle = (w.idle - 0.25).max(0.0) } } }
        }
        for m in 0..self.machines.len() {
            if !off.iter().any(|o| o.0 == m) { continue }
            self.come_apart(m);
            let middle = self.receiver_at(m).unwrap_or_default();
            for (_, i, at) in off.iter().filter(|o| o.0 == m) {
                let h = self.machines[m].handles[self.machines[m].body_of[*i][0]];
                let away = (*at - middle).normalize_or(Vec3::X) * vec3(1.0, 0.0, 1.0);
                let b = &mut self.world.bodies[h];
                let kick = (away * 9.0 + Vec3::Y * 12.0) * b.mass();
                b.apply_impulse_at_point(v(kick), v(*at), true);
                // It goes over and over, one way or the other.
                let spin = g(b.angvel()) + Vec3::new(away.z, 0.35, -away.x) * if i % 2 == 0 { 9.0 } else { -9.0 };
                b.set_angvel(v(spin), true);
                self.events.push(Event::Break { machine: m, at: *at });
            }
        }
    }

    /// Splits a machine up after parts of it broke. What was one body can become several;
    /// everything keeps its place and its speed.
    fn come_apart(&mut self, index: usize) {
        let mut m = std::mem::replace(&mut self.machines[index], Machine::empty());
        let new = m.build.skeleton_without(&m.wounds.broken);
        // Halves of each new body, which are always a share of one old body.
        let mut halves: Vec<Vec<(usize, usize)>> = vec![Vec::new(); new.bodies];
        for (i, nodes) in new.body.iter().enumerate() {
            for (n, b) in nodes.iter().enumerate() { halves[*b].push((i, n)) }
        }
        let old_of = |b: usize| { let (i, n) = halves[b][0]; m.body_of[i][n] };
        // The share with the receiver, or else the biggest, goes on as the old body.
        let weight = |b: usize| halves[b].len() + if m.receiver.is_some_and(|r| halves[b].contains(&(r, 0))) { 10_000 } else { 0 };
        let mut heir = vec![None; m.handles.len()];
        for b in 0..new.bodies {
            let old = old_of(b);
            if heir[old].is_none_or(|h| weight(b) > weight(h)) { heir[old] = Some(b) }
        }
        let mut at_of = vec![0; new.bodies];
        let mut changed = Vec::new();
        for b in 0..new.bodies {
            let old = old_of(b);
            if heir[old] == Some(b) { at_of[b] = old; continue }
            let was = &self.world.bodies[m.handles[old]];
            let (pose, speed, spin, com) = (*was.position(), g(was.linvel()), g(was.angvel()), g(was.center_of_mass()));
            let h = self.world.insert_body(RigidBodyBuilder::dynamic().pose(pose).allow_fast_rotation(true).angular_damping(0.4));
            at_of[b] = m.handles.len();
            m.handles.push(h);
            let mut solid = false;
            for (i, n) in &halves[b] {
                for (c, shell) in m.build.parts[*i].def().collide.iter().zip(&m.shells[*i]) {
                    if c.node as usize == *n { self.world.colliders.set_parent(*shell, Some(h), &mut self.world.bodies); solid = true }
                }
            }
            if !solid {
                // Only the bare end of a shaft: give it something to weigh.
                let (i, _) = halves[b][0];
                self.world.bodies[h].set_additional_mass_properties(MassProperties::new(v(m.build.parts[i].centre()), 0.05, Vector::new(0.05, 0.05, 0.05)), true);
            }
            changed.push((h, speed, spin, com));
            let k = &self.world.bodies[m.handles[old]];
            if !changed.iter().any(|c| c.0 == m.handles[old]) { changed.push((m.handles[old], g(k.linvel()), g(k.angvel()), g(k.center_of_mass()))) }
        }
        for (h, speed, spin, com) in changed {
            let colliders = &self.world.colliders;
            let b = &mut self.world.bodies[h];
            b.recompute_mass_properties_from_colliders(colliders);
            if b.mass() < 0.01 {
                b.set_additional_mass_properties(MassProperties::new(b.local_center_of_mass(), 0.1, Vector::new(0.1, 0.1, 0.1)), true);
                b.recompute_mass_properties_from_colliders(colliders);
            }
            b.set_angvel(v(spin), true);
            b.set_linvel(v(speed + spin.cross(g(b.center_of_mass()) - com)), true);
        }
        let body_of: Vec<Vec<usize>> = new.body.iter().map(|nodes| nodes.iter().map(|b| at_of[*b]).collect()).collect();
        // Joints whose ends are somewhere else now are made again.
        let geared = geared(&m.couplings);
        for (i, j) in &new.joints {
            if m.released.contains(&(*i, *j)) { continue }
            let d = m.build.joint(*i, *j);
            let (a, b) = (d.a as usize, d.b as usize);
            let same = m.body_of[*i][a] == body_of[*i][a] && m.body_of[*i][b] == body_of[*i][b];
            if same && m.joints.contains_key(&(*i, *j)) { continue }
            if let Some(h) = m.joints.remove(&(*i, *j)) { self.world.impulse_joints.remove(h, true); }
            let h = self.world.insert_impulse_joint(m.handles[body_of[*i][a]], m.handles[body_of[*i][b]], joint_of(&m.build, *i, *j, ease(&geared, m.body_of[*i][b])).build());
            m.joints.insert((*i, *j), h);
        }
        // Who still hangs together, over every joint.
        let mut island: Vec<usize> = (0..m.handles.len()).collect();
        fn root(of: &[usize], mut i: usize) -> usize { while of[i] != i { i = of[i] } i }
        for (i, j) in m.joints.keys() {
            let d = m.build.joint(*i, *j);
            let (a, b) = (root(&island, body_of[*i][d.a as usize]), root(&island, body_of[*i][d.b as usize]));
            island[a.max(b)] = a.min(b);
        }
        let home = m.receiver.map(|r| root(&island, body_of[r][0]));
        for (i, live) in m.live.iter_mut().enumerate() {
            *live = !m.wounds.broken[i] && Some(root(&island, body_of[i][0])) == home;
        }
        m.body_of = body_of;
        m.wet = wet_cells(&m.build, &m.body_of);
        m.couplings = couplings(&m.build, &m.body_of, &m.wounds.broken);
        m.couplings.retain(|c| {
            let mut all = c.terms.iter().flat_map(|t| [Some(t.body), t.carrier]).flatten().map(|b| root(&island, b));
            let first = all.next();
            all.all(|b| Some(b) == first)
        });
        m.coupled = coupled(&m.couplings);
        m.ropes.retain(|r| !r.tied.iter().flatten().any(|i| m.wounds.broken[*i]));
        for r in &mut m.ropes {
            for (end, tied) in [(&mut r.a, r.tied[0]), (&mut r.b, r.tied[1])] {
                if let (End::Body(b, _), Some(i)) = (end, tied) { *b = m.body_of[i][0] }
            }
        }
        self.machines[index] = m;
    }

    /// The end of a machine whose receiver broke: a good share of it flies apart.
    fn burst(&mut self, m: usize, at: Vec3) {
        let w = &mut self.machines[m].wounds;
        for (i, b) in w.broken.iter_mut().enumerate() { *b |= i % 3 == 1 }
        self.come_apart(m);
        for (k, h) in self.machines[m].handles.iter().enumerate() {
            let b = &mut self.world.bodies[*h];
            let turn = k as f32 * 2.4;
            let away = ((g(b.center_of_mass()) - at) * Vec3::new(1.0, 0.0, 1.0)).normalize_or(Vec3::new(turn.cos(), 0.0, turn.sin()));
            // Light bits go far, the heavy frame only hops.
            let far = (3.0 / b.mass().max(0.2)).clamp(0.25, 1.0);
            b.set_linvel(v(g(b.linvel()) + (away * 13.0 + Vec3::Y * 17.0) * far), true);
            b.set_angvel(v(g(b.angvel()) + Vec3::new(away.z, turn.sin() * 0.5, -away.x) * 10.0 * far), true);
        }
    }

    /// Takes a part off at once.
    pub fn break_off(&mut self, machine: usize, part: usize) {
        if !std::mem::replace(&mut self.machines[machine].wounds.broken[part], true) { self.come_apart(machine) }
    }

    /// Who is still in it.
    pub(super) fn count_out(&mut self) {
        let mut standing = Vec::new();
        let mut bursting = Vec::new();
        for i in 0..self.machines.len() {
            let Some(at) = self.receiver_at(i) else { continue };
            let m = &self.machines[i];
            let face = self.pose(m.handles[m.body_of[m.receiver.unwrap_or(0)][0]]).rot * Vec3::X;
            let (time, floor) = (self.time, self.level.floor);
            let over = self.fight.as_ref().is_some_and(|f| f.over.is_some());
            let m = &mut self.machines[i];
            let w = &mut m.wounds;
            if w.out.is_some() { continue }
            if at.distance(w.seen.0) > 1.8 || face.dot(w.seen.1) < 0.88 { (w.seen, w.idle) = ((at, face), 0.0) } else { w.idle += DT }
            let why = if m.receiver.is_none_or(|r| w.broken[r]) { Some(Out::Broken) } else if at.y < floor { Some(Out::Gone) } else if w.idle > PATIENCE && !over { Some(Out::Still) } else { None };
            let Some(why) = why else { standing.push(i); continue };
            w.out = Some((time, why));
            m.fell = why == Out::Gone;
            let last = w.last;
            if let Some(k) = last.filter(|k| *k != i) { self.machines[k].wounds.kills += 1 }
            self.events.push(Event::Out { machine: i, at });
            if why != Out::Gone { bursting.push((i, at)) }
        }
        for (i, at) in bursting { self.burst(i, at) }
        let (n, time) = (self.machines.len(), self.time);
        if let Some(f) = &mut self.fight && f.over.is_none() && standing.len() <= 1 && n > 1 {
            f.over = Some(Ending { time, winner: standing.first().copied() });
        }
    }
}
