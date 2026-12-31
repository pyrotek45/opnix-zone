//! The workbench, without a pixel of it: tools, ghosts, selection, undo. Everything here works
//! on a ray and a click, so tests drive it exactly as a mouse or a stick-moved pointer does.

use bevy::{math::{IVec3, Vec3}, platform::collections::{HashMap, HashSet}};
use oz_core::history::History;
use oz_brick::{
    control::Channel,
    build::{MOST_PARTS, Belt, Build, Finish, Part, PartId, Rope, RopeKind, Source, Sticker, Wire},
    catalog::{def, kind},
    grid::Orient,
    part::{Device, Family, Material, PartDef},
};

/// Half the size of the mat, in cells.
pub const MAT: IVec3 = IVec3::new(24, 26, 14);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Build,
    Select,
    Paint,
    Sticker,
    Link,
    Wire,
    Rope,
    Bungee,
    Belt,
    Erase,
}

impl Tool {
    pub const ALL: [Tool; 10] = [Tool::Build, Tool::Select, Tool::Paint, Tool::Sticker, Tool::Link, Tool::Wire, Tool::Rope, Tool::Bungee, Tool::Belt, Tool::Erase];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Build => "Build",
            Tool::Select => "Select",
            Tool::Paint => "Paint",
            Tool::Sticker => "Sticker",
            Tool::Link => "Loosen",
            Tool::Wire => "Wire",
            Tool::Rope => "Rope",
            Tool::Bungee => "Bungee",
            Tool::Belt => "Belt",
            Tool::Erase => "Erase",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Tool::Build => "Pick a part, point at a face, click. {Turn}, {Tip} and {Roll} turn it. {RemoveHere} removes.",
            Tool::Select => "Click a part, or draw a box round many. Shift adds. Drag to move, {Duplicate} copies.",
            Tool::Paint => "Click a part to paint it. {Sample} picks up its paint.",
            Tool::Sticker => "Click a face. Click again to take it off. {Turn} turns it.",
            Tool::Link => "Click two touching parts to let them slide past each other, or to lock them again.",
            Tool::Wire => "Pick a channel, or click a sensor. Then click what it should power.",
            Tool::Rope => "Click two parts with rope eyes. Winches and hooks have one too.",
            Tool::Bungee => "Like rope, but it stretches and pulls back.",
            Tool::Belt => "Click two pulleys that face the same way.",
            Tool::Erase => "Click a part to remove it.",
        }
    }
}

/// What the pointer is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    /// None = the mat.
    pub part: Option<PartId>,
    pub cell: IVec3,
    pub dir: IVec3,
}

/// Some parts and everything between them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clip {
    pub parts: Vec<Part>,
    wires: Vec<Wire>,
    ropes: Vec<Rope>,
    belts: Vec<Belt>,
    cuts: Vec<(PartId, PartId)>,
    /// What the channels of its wires do, for a bench that has none of its own yet.
    channels: Vec<(u8, Channel)>,
}

/// World axes a copy is mirrored across: 0 swaps front and back, 2 the sides.
type Across = &'static [usize];

#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    Placed,
    /// Put down, but its mirror image would have hung in the air.
    OneSided,
    /// Put down, but both its halves would be locked to the same part, so it is loose there.
    Loose,
    Removed,
    Clicked,
    Painted,
    Refused(&'static str),
}

/// What was done from one machine to the next, for the history: "+ Motor", "Moved 3 parts".
pub fn told(was: Option<&Build>, now: &Build) -> String {
    let Some(was) = was else { return if now.parts.is_empty() { "Empty mat".into() } else { "The beginning".into() } };
    let many = |n: usize| if n == 1 { "1 part".to_string() } else { format!("{n} parts") };
    let named = |p: Option<&&Part>, n: usize| if let (Some(p), 1) = (p, n) { p.def().name.to_string() } else { many(n) };
    let old: HashMap<PartId, &Part> = was.parts.iter().map(|p| (p.id, p)).collect();
    let new: HashMap<PartId, &Part> = now.parts.iter().map(|p| (p.id, p)).collect();
    let added: Vec<&Part> = now.parts.iter().filter(|p| !old.contains_key(&p.id)).collect();
    let gone: Vec<&Part> = was.parts.iter().filter(|p| !new.contains_key(&p.id)).collect();
    if !added.is_empty() && gone.is_empty() { return format!("+ {}", named(added.first(), added.len())) }
    if added.is_empty() && !gone.is_empty() { return format!("- {}", named(gone.first(), gone.len())) }
    if !added.is_empty() {
        let kinds = |l: &[&Part]| { let mut k: Vec<u16> = l.iter().map(|p| p.kind).collect(); k.sort_unstable(); k };
        return if kinds(&added) == kinds(&gone) { format!("Moved {}", named(added.first(), added.len())) } else { format!("Swapped {} for {}", many(gone.len()), many(added.len())) };
    }
    let both = || now.parts.iter().filter_map(|p| Some((*old.get(&p.id)?, p)));
    let count = |f: &dyn Fn(&Part, &Part) -> bool| both().filter(|(a, b)| f(a, b)).count();
    for (word, n) in [
        ("Moved", count(&|a, b| a.at != b.at || a.rot != b.rot)), ("Resized", count(&|a, b| a.kind != b.kind)),
        ("Painted", count(&|a, b| a.colour != b.colour || a.finish != b.finish || a.material != b.material)),
        ("Sticker on", count(&|a, b| a.stickers != b.stickers)), ("Adjusted", count(&|a, b| a.tune != b.tune)),
    ] {
        if n > 0 { return format!("{word} {}", many(n)) }
    }
    if was.wires != now.wires { return if now.wires.len() > was.wires.len() { "+ Wire" } else if now.wires.len() < was.wires.len() { "- Wire" } else { "Changed a wire" }.into() }
    if was.ropes != now.ropes { return if now.ropes.len() >= was.ropes.len() { "+ Rope" } else { "- Rope" }.into() }
    if was.belts != now.belts { return if now.belts.len() >= was.belts.len() { "+ Belt" } else { "- Belt" }.into() }
    if was.cuts != now.cuts { return "Joined or loosened".into() }
    if was.channels != now.channels { return "Controller".into() }
    if was.name != now.name { return format!("Named {}", now.name) }
    "No change".into()
}

pub struct Bench {
    pub build: Build,
    /// Every machine this one has been, with all the ways it went.
    pub past: History<Build>,
    pub tool: Tool,
    pub part: u16,
    /// The player's own turning, on top of the automatic one.
    pub spin: Orient,
    pub colour: [u8; 3],
    /// New parts take the brush colour instead of their own.
    pub brush: bool,
    pub material: Option<Material>,
    pub finish: Finish,
    pub picture: u8,
    pub picture_turn: u8,
    pub selected: Vec<PartId>,
    /// A copied, duplicated or lifted group in hand.
    pub hand: Option<Clip>,
    /// The build before a group was lifted, to put back on Escape.
    lifted: Option<Build>,
    pub clipboard: Option<Clip>,
    pub first: Option<PartId>,
    pub channel: u8,
    /// Whatever is built on one side appears on the other.
    pub mirror: bool,
    /// The same from front to back.
    pub ends: bool,
    /// Where the mirrors stand, for each world axis: twice the coordinate, so a middle between
    /// two studs can be told. Found when a mirror is turned on and there is a machine to halve.
    pub planes: [Option<i32>; 3],
    /// What was put down last, and how far from the time before: "again" goes on like that.
    last: Vec<PartId>,
    step: Option<IVec3>,
    pub auto_turn: bool,
    pub keep_part: bool,
    pub drawer: Family,
    pub hover: Option<Hit>,
    /// Parts about to be placed, and whether they fit.
    pub ghost: Vec<(Part, bool)>,
    /// For each ghost, which mirror image it belongs to: 0 is the part itself.
    copies: Vec<usize>,
    /// Counts changes, for saving and redrawing.
    pub version: u64,
    /// Parts the player owns: unlock level up to this.
    pub owned: u8,
    /// What the level does not allow.
    pub limit: oz_brick::level::Limit,
}

impl Default for Bench {
    fn default() -> Self {
        let build = Build { name: "My machine".into(), ..Build::default() };
        Self {
            past: History::new(build.clone()), build, tool: Tool::Build, part: kind("beam8"), spin: Orient(0), colour: [0xd8, 0x3a, 0x2f], brush: false,
            material: None, finish: Finish::Gloss, picture: 0, picture_turn: 0, selected: Vec::new(), hand: None, lifted: None, clipboard: None, first: None, channel: 0, mirror: false, ends: false, planes: [None; 3], last: Vec::new(), step: None,
            auto_turn: true, keep_part: true, drawer: Family::Beams, hover: None, ghost: Vec::new(), copies: Vec::new(), version: 1, owned: 0, limit: Default::default(),
        }
    }
}

/// No machine gets bigger than can be saved and shared.
const FULL: Note = Note::Refused("That is as many parts as a machine can have");

impl Bench {
    /// The machine as it is when nothing of it is in hand: what is saved, shared and driven.
    pub fn kept(&self) -> &Build {
        self.lifted.as_ref().unwrap_or(&self.build)
    }

    /// Whether there is room for all the parts about to be placed.
    fn full(&self) -> bool {
        self.build.parts.len() + self.ghost.iter().filter(|g| g.1).count() > MOST_PARTS
    }

    pub fn load(&mut self, build: Build) {
        self.checkpoint();
        self.build = build;
        self.drop_hand();
        self.selected.clear();
        self.last.clear();
        self.ends = false;
        self.planes = [None; 3];
        self.first = None;
    }

    /// Starts afresh without a way back (another slot, another mode).
    pub fn open(&mut self, build: Build) {
        self.load(build);
        self.past = History::new(self.build.clone());
    }

    pub fn owns(&self, d: &PartDef) -> bool {
        d.unlock <= self.owned && self.limit.allows(d)
    }

    /// Call before a change: a new step begins.
    fn checkpoint(&mut self) {
        self.past.begin(&self.build);
        self.version += 1;
    }

    pub fn can_undo(&self) -> bool {
        self.lifted.is_some() || self.past.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.lifted.is_none() && self.past.can_redo()
    }

    pub fn undo(&mut self) -> bool {
        if self.lifted.is_some() {
            self.cancel();
            return true;
        }
        let to = self.past.undo(&self.build);
        self.become_(to)
    }

    pub fn redo(&mut self) -> bool {
        if self.lifted.is_some() { return false }
        let to = self.past.redo(&self.build);
        self.become_(to)
    }

    /// To a step of the history, on whatever branch.
    pub fn go_back_to(&mut self, step: u64) -> bool {
        self.cancel();
        let to = self.past.go(&self.build, step);
        self.become_(to)
    }

    fn become_(&mut self, to: Option<Build>) -> bool {
        let Some(b) = to else { return false };
        self.build = b;
        self.after_time_travel();
        true
    }

    fn after_time_travel(&mut self) {
        self.version += 1;
        let build = &self.build;
        self.selected.retain(|id| build.get(*id).is_some());
        self.last.retain(|id| build.get(*id).is_some());
        self.first = self.first.filter(|id| build.get(*id).is_some());
        self.settle();
    }

    pub fn pick(&mut self, part: u16) {
        self.cancel();
        self.part = part;
        self.tool = Tool::Build;
        self.spin = Orient(0);
    }

    pub fn use_tool(&mut self, tool: Tool) {
        self.cancel();
        self.tool = tool;
    }

    /// Puts down whatever is in hand. True if there was something.
    pub fn cancel(&mut self) -> bool {
        let had = self.hand.is_some() || self.first.is_some();
        if let Some(b) = self.lifted.take() {
            self.build = b;
            // It was only looked at.
            self.past.take_back();
            self.version += 1;
        }
        self.drop_hand();
        self.first = None;
        had
    }

    fn drop_hand(&mut self) {
        self.hand = None;
        self.lifted = None;
        self.ghost.clear();
    }

    // -------------------------------------------------------------------- pointing

    /// The first cell or bit of mat a ray meets. Cell (0,0,0) spans -0.5 to 0.5.
    pub fn cast(&self, from: Vec3, dir: Vec3) -> Option<Hit> {
        let dir = dir.normalize_or_zero();
        if dir == Vec3::ZERO {
            return None;
        }
        let cells = self.build.occupied();
        let level = self.level();
        let top = level as f32 - 0.5;
        let mut cell = (from + 0.5).floor().as_ivec3();
        let step = dir.signum().as_ivec3();
        let mut next = Vec3::ZERO;
        let mut each = Vec3::ZERO;
        for a in 0..3 {
            each[a] = if dir[a].abs() < 1e-9 { f32::INFINITY } else { 1.0 / dir[a].abs() };
            let edge = cell[a] as f32 + 0.5 * step[a] as f32;
            next[a] = if dir[a].abs() < 1e-9 { f32::INFINITY } else { ((edge - from[a]) / dir[a]).abs() };
        }
        let mut face = IVec3::Y;
        for _ in 0..600 {
            if let Some((i, _)) = cells.get(&cell) {
                return Some(Hit { part: Some(self.build.parts[*i].id), cell, dir: face });
            }
            if cell.y < level && step.y <= 0 {
                break;
            }
            let a = if next.x <= next.y && next.x <= next.z { 0 } else if next.y <= next.z { 1 } else { 2 };
            next[a] += each[a];
            cell[a] += step[a];
            face = IVec3::ZERO;
            face[a] = -step[a];
        }
        // The mat.
        if dir.y < -1e-4 && from.y > top {
            let p = from + dir * ((top - from.y) / dir.y);
            let c = IVec3::new(p.x.round() as i32, level - 1, p.z.round() as i32);
            if c.x.abs() <= MAT.x && c.z.abs() <= MAT.z {
                return Some(Hit { part: None, cell: c, dir: IVec3::Y });
            }
        }
        None
    }

    /// Height of the mat: it makes way for wheels that reach below the frame.
    pub fn level(&self) -> i32 {
        self.build.bounds().map_or(0, |(lo, _)| lo.y.min(0))
    }

    /// Wheels, motors and the like sit with their shaft where you point.
    fn has_axis(d: &PartDef) -> bool {
        matches!(d.family, Family::Wheels | Family::Drive | Family::Motors | Family::Joints) && !d.id.starts_with("tread")
            || ["saw_", "spin_", "motor_"].iter().any(|b| d.id.starts_with(b))
    }

    fn base_turn(&self, d: &PartDef, dir: IVec3) -> Orient {
        if self.auto_turn && Self::has_axis(d) && dir.y == 0 { Orient(0).pointing(IVec3::X, dir) } else { Orient(0) }
    }

    /// A fresh part as it would land on `hit`.
    pub fn poised(&self, hit: Hit) -> Part {
        let d = def(self.part);
        let rot = self.spin.after(self.base_turn(d, hit.dir));
        let mut p = Part::new(self.part, IVec3::ZERO, rot);
        if self.brush {
            p.colour = self.colour;
            p.finish = self.finish;
        }
        if let Some(m) = self.material.filter(|_| d.material_choice()) {
            p.material = m;
        }
        let reach = p.cells().map(|(c, _)| c.dot(hit.dir)).min().unwrap_or(0);
        p.at = hit.cell + hit.dir - hit.dir * reach;
        if !Self::has_axis(d) {
            // Everything else hangs by its middle.
            let (lo, hi) = p.cells().fold((IVec3::MAX, IVec3::MIN), |(lo, hi), (c, _)| (lo.min(c), hi.max(c)));
            let off = (lo + hi).div_euclid(IVec3::splat(2)) - (hit.cell + hit.dir);
            p.at -= off * (IVec3::ONE - hit.dir.abs());
        }
        p
    }

    fn on_mat(p: &Part) -> bool {
        p.cells().all(|(c, _)| c.y >= -12 && c.y <= MAT.y && c.x.abs() <= MAT.x && c.z.abs() <= MAT.z)
    }

    /// Call whenever the pointer moved or anything changed: works out hover and ghost.
    pub fn point(&mut self, hit: Option<Hit>) {
        self.settle();
        self.hover = hit;
        self.ghost.clear();
        self.copies.clear();
        let Some(hit) = hit else { return };
        let mut parts = if let Some(clip) = &self.hand {
            let lowest = |parts: &[Part]| parts.iter().flat_map(|p| p.cells().map(|c| c.0.dot(hit.dir)).collect::<Vec<_>>()).min().unwrap_or(0);
            let mid = clip.parts[0].at;
            let at = |lo: i32| hit.cell + hit.dir - mid + hit.dir * (mid.dot(hit.dir) - lo);
            let moved = |by: IVec3| -> Vec<Part> { clip.parts.iter().map(|p| Part { at: p.at + by, ..p.clone() }).collect() };
            // On the mat the lowest part stands; on a part the first one takes hold, as close as
            // the rest allows.
            let whole = at(lowest(&clip.parts));
            let close = at(lowest(&clip.parts[..1]));
            let by = if hit.part.is_none() { whole } else {
                (0..12).map(|k| close + hit.dir * k).find(|by| moved(*by).iter().all(|p| self.build.fits(p, &[]))).unwrap_or(whole)
            };
            moved(by)
        } else if self.tool == Tool::Build {
            vec![self.poised(hit)]
        } else {
            return;
        };
        // The whole machine takes its middle along.
        let sides: &[Across] = if self.whole() { &[] } else { self.sides() };
        if !sides.is_empty() { self.snap(&mut parts, hit) }
        self.copies = vec![0; parts.len()];
        for (k, across) in sides.iter().enumerate() {
            // A part on the middle line is its own twin.
            for t in self.images(&parts, across).into_iter().flatten() {
                parts.push(t);
                self.copies.push(k + 1);
            }
        }
        self.ghost = parts.into_iter().map(|p| { let ok = Self::on_mat(&p) && self.build.fits(&p, &[]); (p, ok) }).collect();
        self.hold_on(hit);
    }

    /// Turns down mirror images that would touch nothing the part itself is going to hang on.
    fn hold_on(&mut self, hit: Hit) {
        let Some(onto) = hit.part.and_then(|id| self.build.index(id)) else { return };
        if self.copies.iter().all(|c| *c == 0) { return }
        let first = self.build.parts.len();
        let which: Vec<usize> = (0..self.ghost.len()).filter(|i| self.ghost[*i].1).collect();
        let mut all = Build { parts: self.build.parts.clone(), ..Build::default() };
        all.parts.extend(which.iter().map(|i| self.ghost[*i].0.clone()));
        let group = groups(&all);
        for (k, i) in which.iter().enumerate() {
            if self.copies[*i] > 0 && group[first + k] != group[onto] { self.ghost[*i].1 = false }
        }
    }

    /// Whether a mirror image is in the way of nothing and still not going to be placed.
    fn one_sided(ghost: &[(Part, bool)], copies: &[usize], build: &Build) -> bool {
        ghost.iter().zip(copies).any(|((p, ok), c)| !ok && *c > 0 && Self::on_mat(p) && build.fits(p, &[]))
    }

    /// What lies across the middle anyway goes exactly onto it, if it still covers the spot
    /// pointed at. Off by one stud it could have no twin.
    fn snap(&self, parts: &mut [Part], hit: Hit) {
        for a in [0, 2] {
            let on = if a == 2 { self.mirror } else { self.ends };
            let Some(plane) = self.planes[a].filter(|_| on && hit.dir[a] == 0) else { continue };
            let cells = || parts.iter().flat_map(|p| p.cells().map(|c| c.0).collect::<Vec<_>>());
            let (lo, hi) = cells().fold((i32::MAX, i32::MIN), |(lo, hi), c| (lo.min(c[a]), hi.max(c[a])));
            let off = plane - (lo + hi);
            if off == 0 || off % 2 != 0 || 2 * lo > plane || 2 * hi < plane { continue }
            let mut by = IVec3::ZERO;
            by[a] = off / 2;
            let spot = hit.cell + hit.dir - by;
            if cells().any(|c| c == spot) && parts.iter().all(|p| self.build.fits(&Part { at: p.at + by, ..p.clone() }, &[])) {
                for p in parts.iter_mut() { p.at += by }
            }
        }
    }

    /// Everything there is, is in hand.
    fn whole(&self) -> bool {
        self.lifted.is_some() && self.build.parts.is_empty()
    }

    /// Finds the middle for mirrors that have none yet. An empty mat has no middle.
    fn settle(&mut self) {
        for (a, on) in [(0, self.ends), (2, self.mirror)] {
            if !on || (self.build.parts.is_empty() && self.lifted.is_none()) {
                self.planes[a] = None;
            } else if self.planes[a].is_none() && !self.build.parts.is_empty() {
                self.planes[a] = Some(self.middle(a));
            }
        }
    }

    /// Twice the coordinate of the plane most of the machine is already the same on both sides
    /// of. A wheel or motor on its own says nothing about it; a pair of them does.
    fn middle(&self, a: usize) -> i32 {
        let cells = self.build.occupied();
        let inner = |p: &Part| !matches!(p.def().family, Family::Wheels | Family::Drive | Family::Motors);
        let any = self.build.parts.iter().any(inner);
        let (lo, hi) = self.build.parts.iter().filter(|p| !any || inner(p)).flat_map(|p| p.cells().map(|c| c.0[a]).collect::<Vec<_>>()).fold((i32::MAX, i32::MIN), |(lo, hi), c| (lo.min(c), hi.max(c)));
        let score = |plane: i32| -> usize {
            self.build.parts.iter().map(|p| {
                let t = self.build.mirrored_on(p, a, plane);
                let same = t.cells().next().and_then(|c| cells.get(&c.0)).map(|x| &self.build.parts[x.0]).filter(|q| q.kind == p.kind && q.cells().map(|c| c.0).collect::<HashSet<_>>() == t.cells().map(|c| c.0).collect::<HashSet<_>>());
                same.filter(|q| q.id != p.id || !any || inner(p)).map_or(0, |_| p.cells().count())
            }).sum()
        };
        (2 * lo..=2 * hi).max_by_key(|m| (score(*m), -(m - lo - hi).abs())).unwrap_or(0)
    }

    pub fn mirror_sides(&mut self) {
        self.mirror = !self.mirror;
        self.version += 1;
        self.point(self.hover);
    }

    /// The mirror the player is likely to mean: the sides, or else the ends.
    fn main_plane(&self) -> Option<usize> {
        if self.mirror { Some(2) } else { self.ends.then_some(0) }
    }

    /// Moves the mirror by half studs.
    pub fn move_middle(&mut self, by: i32) -> Note {
        let Some(a) = self.main_plane() else { return Note::Refused("Turn a mirror on first") };
        let Some(p) = self.planes[a] else { return Note::Refused("Put a part down first") };
        self.planes[a] = Some((p + by).clamp(-2 * MAT[a], 2 * MAT[a]));
        self.version += 1;
        self.point(self.hover);
        Note::Clicked
    }

    /// Puts the mirror through the middle of the selection, or of the part pointed at.
    pub fn middle_here(&mut self) -> Note {
        let ids = self.target();
        if ids.is_empty() { return Note::Refused("Select the part in the middle first") }
        if self.main_plane().is_none() { self.mirror = true }
        let a = self.main_plane().unwrap_or(2);
        let (lo, hi) = ids.iter().filter_map(|id| self.build.get(*id)).flat_map(|p| p.cells().map(|c| c.0[a]).collect::<Vec<_>>()).fold((i32::MAX, i32::MIN), |(lo, hi), c| (lo.min(c), hi.max(c)));
        self.planes[a] = Some(lo + hi);
        self.version += 1;
        self.point(self.hover);
        Note::Clicked
    }

    /// What stands where this part's mirror image would: its twin, or itself on the middle line.
    fn counterpart(&self, id: PartId, across: Across) -> Option<PartId> {
        let p = self.build.get(id)?;
        let t = self.image(p, across);
        let cell = t.cells().next()?.0;
        self.build.parts.iter().find(|q| q.kind == p.kind && q.cells().any(|c| c.0 == cell)).map(|q| q.id)
    }

    /// Joins each new twin the way its original is joined: locked where that is locked, loose
    /// where that is loose. Left to itself a twin may choose another neighbour.
    fn join_alike(&mut self, pairs: &[(PartId, PartId, Across)]) {
        let touching: Vec<(PartId, PartId)> = self.build.touching().iter().map(|c| (self.build.parts[c.a.0].id, self.build.parts[c.b.0].id)).collect();
        let beside = |id: PartId| touching.iter().filter_map(move |(a, b)| if *a == id { Some(*b) } else { (*b == id).then_some(*a) }).collect::<Vec<_>>();
        let known: HashMap<(PartId, usize), PartId> = pairs.iter().map(|(a, b, s)| ((*a, s.len() * 4 + s[0]), *b)).collect();
        for (old, new, across) in pairs {
            let near = beside(*new);
            for n in beside(*old) {
                let Some(m) = known.get(&(n, across.len() * 4 + across[0])).copied().or_else(|| self.counterpart(n, across)) else { continue };
                if m == *new || !near.contains(&m) { continue }
                let cut = (m.min(*new), m.max(*new));
                self.build.cuts.retain(|c| *c != cut);
                if self.build.is_cut(*old, n) { self.build.cuts.push(cut) }
            }
        }
        self.build.cuts.sort_unstable();
    }

    /// The mirrors that are on, one entry for each image they make.
    fn sides(&self) -> &'static [Across] {
        match (self.mirror && self.planes[2].is_some(), self.ends && self.planes[0].is_some()) {
            (false, false) => &[],
            (true, false) => &[&[2]],
            (false, true) => &[&[0]],
            (true, true) => &[&[2], &[0], &[2, 0]],
        }
    }

    fn image(&self, p: &Part, across: Across) -> Part {
        across.iter().fold(p.clone(), |p, a| self.build.mirrored_on(&p, *a, self.planes[*a].unwrap_or(0)))
    }

    /// Mirror images of the first parts of `all`, where they do not get in the way of any of them.
    fn images(&self, all: &[Part], across: Across) -> Vec<Option<Part>> {
        let mut taken: HashSet<IVec3> = all.iter().flat_map(|p| p.cells().map(|c| c.0).collect::<Vec<_>>()).collect();
        let own = self.copies.iter().take_while(|c| **c == 0).count().min(all.len());
        all[..own].iter().map(|p| {
            let t = self.image(p, across);
            if t.cells().any(|(c, _)| taken.contains(&c)) { return None }
            taken.extend(t.cells().map(|c| c.0));
            Some(t)
        }).collect()
    }

    /// How a wire to `part` has to pull on its image.
    fn image_gain(&self, part: &Part, across: Across, from: Source, gain: f32) -> f32 {
        let mut p = part.clone();
        let mut gain = gain;
        for a in across {
            let t = self.build.mirrored_on(&p, *a, 0);
            gain = self.build.mirrored_gain(&Part { id: part.id, ..p }, &t, *a, from, gain);
            p = t;
        }
        gain
    }

    pub fn mirror_ends(&mut self) {
        self.ends = !self.ends;
        self.version += 1;
        self.point(self.hover);
    }

    pub fn turn(&mut self, axis: usize, quarters: i32) {
        if let Some(clip) = &mut self.hand {
            let about = clip.parts[0].at;
            let r = Orient(0).turned(axis, quarters);
            for p in &mut clip.parts {
                p.at = about + r.apply(p.at - about);
                p.rot = r.after(p.orient()).0;
            }
        } else if self.tool == Tool::Sticker {
            self.picture_turn = (self.picture_turn as i32 + quarters).rem_euclid(4) as u8;
        } else if self.tool == Tool::Build {
            self.spin = Orient(0).turned(axis, quarters).after(self.spin);
        } else if self.selected.len() == 1 {
            // Turn it where it stands, if there is room.
            let id = self.selected[0];
            let Some(p) = self.build.get(id) else { return };
            let q = Part { rot: Orient(0).turned(axis, quarters).after(p.orient()).0, ..p.clone() };
            if Self::on_mat(&q) && self.build.fits(&q, &[id]) {
                self.checkpoint();
                if let Some(p) = self.build.get_mut(id) { p.rot = q.rot; }
            }
        }
        self.point(self.hover);
    }

    // -------------------------------------------------------------------- clicking

    /// The main button: does what the tool does.
    pub fn click(&mut self, add: bool, sample: bool) -> Note {
        if self.hand.is_some() {
            return self.set_down();
        }
        let hit = self.hover;
        let on = hit.and_then(|h| h.part);
        if sample {
            if let Some(p) = on.and_then(|id| self.build.get(id)) {
                (self.colour, self.finish) = (p.colour, p.finish);
                self.material = p.def().material_choice().then_some(p.material);
                self.part = p.kind;
                self.drawer = p.def().family;
                self.version += 1;
                return Note::Clicked;
            }
            return Note::Refused("Nothing to copy there");
        }
        match self.tool {
            Tool::Build => {
                if self.ghost.is_empty() { return Note::Refused("Point at the mat or at a part") }
                if !self.owns(def(self.part)) { return Note::Refused(if self.limit.allows(def(self.part)) { "Not unlocked yet" } else { "Not allowed in this puzzle" }) }
                if !self.ghost[0].1 { return Note::Refused("It does not fit there") }
                if self.full() { return FULL }
                self.checkpoint();
                let onto = on;
                let parts = std::mem::take(&mut self.ghost);
                let copies = std::mem::take(&mut self.copies);
                let half = Self::one_sided(&parts, &copies, &self.build);
                let sides = self.sides();
                let mut new = Vec::new();
                let mut twins = Vec::new();
                for ((p, ok), copy) in parts.into_iter().zip(copies) {
                    let Some(id) = ok.then_some(p).and_then(|p| self.build.place(p, onto.filter(|_| copy == 0))) else { continue };
                    if let Some(k) = copy.checked_sub(1) { twins.push((new[0], id, sides[k])) }
                    new.push(id);
                }
                self.join_alike(&twins);
                self.step = self.stride(&new);
                self.last = new;
                if !self.keep_part { self.tool = Tool::Select }
                self.point(None);
                if self.last.first().zip(onto).is_some_and(|(a, b)| self.build.is_cut(*a, b)) { Note::Loose } else if half { Note::OneSided } else { Note::Placed }
            }
            Tool::Select => {
                match on {
                    Some(id) if add => if self.selected.contains(&id) { self.selected.retain(|s| *s != id) } else { self.selected.push(id) },
                    Some(id) => self.selected = vec![id],
                    None if !add => self.selected.clear(),
                    None => {}
                }
                self.version += 1;
                Note::Clicked
            }
            Tool::Erase => {
                let Some(id) = on else { return Note::Refused("Nothing there") };
                let mut ids = vec![id];
                ids.extend(self.twins(id));
                self.remove(&ids);
                Note::Removed
            }
            Tool::Paint => {
                let Some(id) = on else { return Note::Refused("Click a part to paint it") };
                self.checkpoint();
                let twins = self.twins(id);
                for id in std::iter::once(id).chain(twins) {
                    let (colour, finish, material) = (self.colour, self.finish, self.material);
                    if let Some(p) = self.build.get_mut(id) {
                        (p.colour, p.finish) = (colour, finish);
                        if let Some(m) = material.filter(|_| p.def().material_choice()) { p.material = m }
                    }
                }
                Note::Painted
            }
            Tool::Sticker => {
                let (Some(id), Some(h)) = (on, hit) else { return Note::Refused("Click a face to put a sticker on it") };
                self.checkpoint();
                let (picture, turn) = (self.picture, self.picture_turn);
                let p = self.build.get_mut(id).expect("hovered part");
                let back = p.orient();
                let inverse = |v: IVec3| back.axes().map(|a| a.dot(v));
                let (cell, dir) = (IVec3::from_array(inverse(h.cell - p.at)), IVec3::from_array(inverse(h.dir)));
                let old = p.stickers.iter().position(|s| s.cell == cell && s.dir == dir);
                let same = old.is_some_and(|i| p.stickers[i].picture == picture && p.stickers[i].turn == turn);
                if let Some(i) = old { p.stickers.remove(i); }
                if !same { p.stickers.push(Sticker { cell, dir, picture, turn }); }
                Note::Painted
            }
            Tool::Link | Tool::Rope | Tool::Bungee | Tool::Belt => self.pair(on),
            Tool::Wire => {
                let Some(id) = on else { return Note::Refused("Click a motor, or a sensor") };
                let Some(d) = self.build.get(id).and_then(|p| p.def().device) else { return Note::Refused("That part has nothing to power") };
                // A sensor starts a wire; so does a gate, unless a wire is already on its way to it.
                if d.has_output() && self.first.is_none() {
                    self.first = Some(id);
                    self.version += 1;
                    return Note::Clicked;
                }
                if !d.has_input() { return Note::Refused("That part takes no wire") }
                if self.build.receiver().is_none() && self.first.is_none() { return Note::Refused("Add a receiver first: channels live there") }
                let from = match self.first.take() {
                    Some(s) if s == id => return Note::Refused("It cannot power itself"),
                    Some(s) => Source::Part(s),
                    None => Source::Channel(self.channel),
                };
                self.checkpoint();
                let twins = self.pairs(id);
                let on = self.build.toggle_wire(from, id);
                let part = self.build.get(id).cloned().expect("clicked part");
                for (twin, across) in twins {
                    // The twin goes along, the right way round.
                    let has = self.build.wires.iter().any(|w| w.from == from && w.to == twin);
                    if matches!(from, Source::Channel(_)) && has != on {
                        let gain = self.image_gain(&part, across, from, 1.0);
                        self.build.toggle_wire(from, twin);
                        if on && let Some(w) = self.build.wires.last_mut() { w.gain = gain }
                    }
                }
                self.selected = vec![id];
                Note::Clicked
            }
        }
    }

    fn pair(&mut self, on: Option<PartId>) -> Note {
        let Some(id) = on else { return Note::Refused("Click a part") };
        let p = self.build.get(id).expect("hovered part");
        if matches!(self.tool, Tool::Rope | Tool::Bungee) && p.def().tie.is_none() {
            return Note::Refused("No rope eye on that part. Add a Rope Eye.");
        }
        let Some(first) = self.first.take() else {
            self.first = Some(id);
            self.version += 1;
            return Note::Clicked;
        };
        self.version += 1;
        if first == id {
            return Note::Clicked;
        }
        let before = self.build.clone();
        let done = match self.tool {
            Tool::Link => self.build.toggle_link(first, id).map(|_| ()).ok_or("Those two do not touch"),
            Tool::Belt => self.build.toggle_belt(first, id).map(|_| ()),
            _ => self.build.toggle_rope(first, id, if self.tool == Tool::Bungee { RopeKind::Bungee } else { RopeKind::Rope }).map(|_| ()).ok_or("No rope eye there"),
        };
        match done {
            Ok(()) => {
                let after = std::mem::replace(&mut self.build, before);
                self.checkpoint();
                self.build = after;
                Note::Clicked
            }
            Err(e) => Note::Refused(e),
        }
    }

    /// The parts standing where this one's mirror images would, when mirroring.
    fn pairs(&self, id: PartId) -> Vec<(PartId, Across)> {
        let Some(p) = self.build.get(id) else { return Vec::new() };
        let cells = self.build.occupied();
        self.sides().iter().filter_map(|across| {
            let t = self.image(p, across);
            let q = &self.build.parts[cells.get(&t.cells().next()?.0)?.0];
            (q.id != id && q.kind == p.kind).then_some((q.id, *across))
        }).collect()
    }

    fn twins(&self, id: PartId) -> Vec<PartId> {
        self.pairs(id).into_iter().map(|t| t.0).collect()
    }

    /// From what was put down before to `new`, if that was the same thing.
    fn stride(&self, new: &[PartId]) -> Option<IVec3> {
        let looks = |ids: &[PartId]| ids.iter().map(|id| self.build.get(*id).map(|p| (p.kind, p.rot))).collect::<Vec<_>>();
        if new.is_empty() || looks(new) != looks(&self.last) { return None }
        // Mirrored pairs may have moved apart; then there is no one step for all.
        let by: Vec<IVec3> = new.iter().zip(&self.last).filter_map(|(a, b)| Some(self.build.get(*a)?.at - self.build.get(*b)?.at)).collect();
        by.iter().all(|b| *b == by[0]).then_some(by[0])
    }

    pub fn remove(&mut self, ids: &[PartId]) {
        if !ids.is_empty() {
            self.checkpoint();
            self.build.remove(ids);
            self.after_time_travel();
            self.point(None);
        }
    }

    /// What is under the pointer goes, whatever is selected or in hand.
    pub fn remove_here(&mut self) -> Note {
        // With a group in hand it is that which is let go of.
        if self.hand.is_some() || self.first.is_some() { self.cancel(); return Note::Clicked }
        let Some(id) = self.hover.and_then(|h| h.part) else {
            self.selected.clear();
            self.version += 1;
            return Note::Clicked;
        };
        let mut ids = vec![id];
        ids.extend(self.twins(id));
        self.remove(&ids);
        Note::Removed
    }

    /// Delete: the selection, or what is under the pointer.
    pub fn delete(&mut self) -> Note {
        if self.hand.is_some() {
            if self.lifted.take().is_some() {
                self.version += 1;
                self.hand = None;
                self.ghost.clear();
                return Note::Removed;
            }
            self.cancel();
            return Note::Clicked;
        }
        let ids: Vec<PartId> = if self.selected.is_empty() || self.tool == Tool::Build { self.hover.and_then(|h| h.part).into_iter().flat_map(|id| { let mut all = self.twins(id); all.push(id); all }).collect() } else { self.selected.clone() };
        if ids.is_empty() {
            return Note::Refused("Nothing to remove");
        }
        self.remove(&ids);
        Note::Removed
    }

    pub fn clear(&mut self) {
        self.checkpoint();
        self.build = Build { name: self.build.name.clone(), channels: self.build.channels.clone(), ..Build::default() };
        self.after_time_travel();
    }

    // -------------------------------------------------------------------- groups

    fn target(&self) -> Vec<PartId> {
        let picked: Vec<PartId> = self.selected.iter().copied().filter(|id| self.build.get(*id).is_some()).collect();
        if picked.is_empty() { self.hover.and_then(|h| h.part).filter(|id| self.build.get(*id).is_some()).into_iter().collect() } else { picked }
    }

    fn clip(&self, ids: &[PartId], outside: bool) -> Clip {
        let has = |id: &PartId| ids.contains(id);
        let b = &self.build;
        let touches = |a: &PartId, c: &PartId| if outside { has(a) || has(c) } else { has(a) && has(c) };
        Clip {
            parts: ids.iter().filter_map(|id| b.get(*id).cloned()).collect(),
            wires: b.wires.iter().filter(|w| match w.from { Source::Channel(_) => has(&w.to), Source::Part(p) => touches(&p, &w.to) }).copied().collect(),
            ropes: b.ropes.iter().filter(|r| touches(&r.a, &r.b)).cloned().collect(),
            belts: b.belts.iter().filter(|r| touches(&r.a, &r.b)).cloned().collect(),
            cuts: b.cuts.iter().filter(|(a, c)| has(a) && has(c)).copied().collect(),
            channels: b.channels.iter().enumerate().filter(|(_, c)| !c.plus.is_empty() || !c.minus.is_empty()).map(|(i, c)| (i as u8, c.clone())).collect(),
        }
    }

    pub fn copy(&mut self) -> Note {
        let ids = self.target();
        if ids.is_empty() { return Note::Refused("Select something first") }
        self.clipboard = Some(self.clip(&ids, false));
        Note::Clicked
    }

    pub fn paste(&mut self) -> Note {
        let Some(c) = self.clipboard.clone() else { return Note::Refused("Nothing copied yet") };
        self.cancel();
        self.hand = Some(c);
        self.point(self.hover);
        self.version += 1;
        Note::Clicked
    }

    pub fn duplicate(&mut self) -> Note {
        let keep = self.clipboard.take();
        let note = self.copy();
        if note == Note::Clicked { self.paste(); }
        self.clipboard = keep.or(self.clipboard.take());
        note
    }

    /// Picks the selection up to carry it somewhere else.
    pub fn lift(&mut self) -> Note {
        if self.hand.is_some() { return Note::Refused("Put down what you are holding first") }
        let mut ids = self.target();
        if ids.is_empty() { return Note::Refused("Select something first") }
        // It hangs from the part the pointer is on.
        if let Some(i) = self.hover.and_then(|h| h.part).and_then(|h| ids.iter().position(|id| *id == h)) { ids.swap(0, i) }
        let clip = self.clip(&ids, true);
        // Twins come back as mirror images when it is put down.
        let twins: Vec<PartId> = ids.iter().flat_map(|id| self.twins(*id)).filter(|t| !ids.contains(t)).collect();
        self.checkpoint();
        self.lifted = Some(self.build.clone());
        self.build.remove(&ids);
        self.build.remove(&twins);
        self.hand = Some(clip);
        self.selected.clear();
        self.point(self.hover);
        Note::Clicked
    }

    fn set_down(&mut self) -> Note {
        if self.ghost.is_empty() { return Note::Refused("Point at the mat or at a part") }
        if !self.ghost.iter().zip(&self.copies).all(|(g, c)| g.1 || *c > 0) { return Note::Refused("It does not fit there") }
        if self.full() { return FULL }
        if self.lifted.is_none() { self.checkpoint() }
        let clip = self.hand.clone().unwrap_or_default();
        let onto = self.hover.and_then(|h| h.part);
        let ghost = std::mem::take(&mut self.ghost);
        let copies = std::mem::take(&mut self.copies);
        let half = Self::one_sided(&ghost, &copies, &self.build);
        let whole = self.whole();
        let sides = self.sides();
        // Old number to new, for the parts themselves and for each mirror image.
        let mut new: Vec<HashMap<PartId, PartId>> = vec![HashMap::default(); sides.len() + 1];
        let mut all = Vec::new();
        for (i, ((p, ok), copy)) in ghost.into_iter().zip(copies).enumerate() {
            let old = p.id;
            if ok && let Some(id) = self.build.place(p, onto.filter(|_| i == 0)) {
                new[copy].insert(old, id);
                all.push(id);
            }
        }
        let twins: Vec<(PartId, PartId, Across)> = (1..new.len()).flat_map(|k| new[k].iter().filter_map(|(old, id)| Some((*new[0].get(old)?, *id, sides[k - 1]))).collect::<Vec<_>>()).collect();
        for (c, ch) in &clip.channels {
            let mine = &mut self.build.channels[*c as usize];
            if mine.plus.is_empty() && mine.minus.is_empty() && clip.wires.iter().any(|w| w.from == Source::Channel(*c)) { *mine = ch.clone() }
        }
        for (copy, map) in new.iter().enumerate() {
            // Only the parts themselves stay tied to what they were not lifted with.
            let to = |id: PartId| map.get(&id).copied().or_else(|| self.build.get(id).filter(|_| copy == 0).map(|_| id));
            let wires: Vec<Wire> = clip.wires.iter().filter_map(|w| {
                let part = clip.parts.iter().find(|p| p.id == w.to);
                let gain = if let (Some(p), Some(k)) = (part, copy.checked_sub(1)) { self.image_gain(p, sides[k], w.from, w.gain) } else { w.gain };
                Some(Wire { from: match w.from { Source::Part(p) => Source::Part(to(p)?), c => c }, to: to(w.to)?, gain })
            }).collect();
            let ropes: Vec<Rope> = clip.ropes.iter().filter_map(|r| Some(Rope { a: to(r.a)?, b: to(r.b)?, ..*r })).collect();
            let belts: Vec<Belt> = clip.belts.iter().filter_map(|r| Some(Belt { a: to(r.a)?, b: to(r.b)? })).collect();
            let cuts: Vec<(PartId, PartId)> = clip.cuts.iter().filter_map(|(a, b)| Some((to(*a)?, to(*b)?))).map(|(a, b)| (a.min(b), a.max(b))).collect();
            self.build.wires.extend(wires);
            self.build.ropes.extend(ropes);
            self.build.belts.extend(belts);
            for c in cuts {
                if !self.build.cuts.contains(&c) { self.build.cuts.push(c) }
            }
        }
        self.join_alike(&twins);
        // A belt whose pulleys no longer line up falls off.
        let b = &self.build;
        let good: Vec<Belt> = b.belts.iter().filter(|r| {
            let (Some(p), Some(q)) = (b.get(r.a), b.get(r.b)) else { return false };
            (p.at - q.at).dot(p.orient().apply(IVec3::X)) == 0
        }).cloned().collect();
        self.build.belts = good;
        // How far from where it was copied: the next one goes as far again.
        self.step = if all.len() > clip.parts.len() { None } else {
            clip.parts.first().and_then(|p| Some(self.build.get(*new[0].get(&p.id)?)?.at - p.at)).filter(|s| *s != IVec3::ZERO)
        };
        self.last = all.clone();
        if self.lifted.take().is_some() {
            self.hand = None;
            self.selected = all;
            self.tool = Tool::Select;
        }
        if whole { self.planes = [None; 3] }
        self.version += 1;
        self.point(self.hover);
        if half { Note::OneSided } else { Note::Placed }
    }

    /// Puts another one down, as far from the last as that was from the one before.
    pub fn again(&mut self) -> Note {
        let ids = if self.tool == Tool::Select && !self.selected.is_empty() { self.selected.clone() } else { self.last.clone() };
        if ids.is_empty() { return Note::Refused("Put something down first") }
        let clip = self.clip(&ids, false);
        let cells = || clip.parts.iter().flat_map(|p| p.cells().map(|c| c.0.x).collect::<Vec<_>>());
        let wide = cells().max().unwrap_or(0) - cells().min().unwrap_or(0) + 1;
        let mut all = self.last.clone();
        let mut mine = ids.clone();
        all.sort_unstable();
        mine.sort_unstable();
        let by = self.step.filter(|_| all == mine).unwrap_or(IVec3::X * wide);
        let ghost: Vec<(Part, bool)> = clip.parts.iter().map(|p| Part { at: p.at + by, ..p.clone() }).map(|p| { let ok = Self::on_mat(&p) && self.build.fits(&p, &[]); (p, ok) }).collect();
        if !ghost.iter().all(|g| g.1) { return Note::Refused("No room for another one") }
        self.drop_hand();
        self.hand = Some(clip);
        self.copies = vec![0; ghost.len()];
        self.ghost = ghost;
        let hover = self.hover.take();
        let note = self.set_down();
        self.drop_hand();
        if self.tool == Tool::Select { self.selected = self.last.clone() }
        self.point(hover);
        note
    }

    /// Changes parts where they stand, their twins too, if there is room for all of it.
    fn rework(&mut self, change: impl Fn(&Part) -> Part, across: Option<Across>) -> Note {
        let ids: Vec<PartId> = self.selected.iter().copied().filter(|id| self.build.get(*id).is_some()).collect();
        if ids.is_empty() { return Note::Refused("Select something first") }
        let whole = ids.len() == self.build.parts.len();
        let mut out: Vec<Part> = ids.iter().filter_map(|id| self.build.get(*id)).map(&change).collect();
        let mut all = ids.clone();
        for id in &ids {
            for (twin, side) in self.pairs(*id) {
                if all.contains(&twin) { continue }
                let Some(p) = self.build.get(*id).map(&change) else { continue };
                out.push(Part { id: twin, ..self.image(&p, side) });
                all.push(twin);
            }
        }
        let mut clip = self.clip(&all, true);
        if let Some(across) = across {
            for w in &mut clip.wires {
                if let Some(p) = clip.parts.iter().find(|p| p.id == w.to) { w.gain = self.image_gain(p, across, w.from, w.gain) }
            }
        }
        // Stickers are lost in a mirror, not here.
        for p in &mut out {
            let Some(old) = clip.parts.iter().find(|o| o.id == p.id) else { continue };
            // A shorter part has fewer places to stick them on.
            p.stickers = old.stickers.iter().filter(|s| p.def().cells.iter().any(|c| c.at == s.cell)).copied().collect();
        }
        let before = self.build.clone();
        self.build.remove(&all);
        let mut taken = HashSet::new();
        if !out.iter().all(|p| Self::on_mat(p) && self.build.fits(p, &[]) && p.cells().all(|(c, _)| taken.insert(c))) {
            self.build = before;
            return Note::Refused("There is no room for that");
        }
        let after = std::mem::replace(&mut self.build, before);
        self.checkpoint();
        self.lifted = Some(std::mem::replace(&mut self.build, after));
        self.hand = Some(clip);
        self.copies = vec![0; out.len()];
        self.ghost = out.into_iter().map(|p| (p, true)).collect();
        let hover = self.hover.take();
        let note = self.set_down();
        self.selected.truncate(ids.len());
        if whole { self.planes = [None; 3] }
        self.point(hover);
        note
    }

    /// Moves the selection by whole studs.
    pub fn shove(&mut self, by: IVec3) -> Note {
        self.rework(|p| Part { at: p.at + by, ..p.clone() }, None)
    }

    /// Swaps front and back (0) or the sides (2): of what is in hand, or of the selection.
    pub fn flip(&mut self, across: usize) -> Note {
        let how: Across = if across == 0 { &[0] } else { &[2] };
        if let Some(mut clip) = self.hand.take() {
            for w in &mut clip.wires {
                if let Some(p) = clip.parts.iter().find(|p| p.id == w.to) { w.gain = self.image_gain(p, how, w.from, w.gain) }
            }
            let plane = clip.parts.first().map_or(0, |p| p.at[across] * 2);
            for p in &mut clip.parts { *p = self.build.mirrored_on(p, across, plane) }
            self.hand = Some(clip);
            self.point(self.hover);
            return Note::Clicked;
        }
        if self.tool == Tool::Build {
            self.spin = self.spin.mirrored(across, def(self.part).symmetric);
            self.point(self.hover);
            return Note::Clicked;
        }
        let cells = || self.selected.iter().filter_map(|id| self.build.get(*id)).flat_map(|p| p.cells().map(|c| c.0[across]).collect::<Vec<_>>());
        let plane = cells().min().unwrap_or(0) + cells().max().unwrap_or(0);
        let build = self.build.clone();
        self.rework(|p| build.mirrored_on(p, across, plane), Some(how))
    }

    /// The next part of the same series that is here to use: a longer beam, a smaller wheel.
    fn sized(&self, k: u16, by: i32) -> Option<u16> {
        let split = |id: &'static str| -> Option<(&'static str, i32)> {
            let stem = id.trim_end_matches(|c: char| c.is_ascii_digit());
            if stem.len() < id.len() { return Some((stem, id[stem.len()..].parse().ok()?)) }
            let (stem, size) = id.rsplit_once('_')?;
            Some((stem, ["s", "m", "l", "xl"].iter().position(|s| *s == size)? as i32))
        };
        let (stem, size) = split(def(k).id)?;
        (0..oz_brick::catalog::all().len() as u16)
            .filter(|o| self.owns(def(*o)) && def(*o).family == def(k).family)
            .filter_map(|o| split(def(o).id).filter(|s| s.0 == stem && (s.1 - size) * by > 0).map(|s| (s.1, o)))
            .min_by_key(|(s, _)| (s - size).abs()).map(|x| x.1)
    }

    /// Longer or shorter, bigger or smaller: the part in hand, or the selection.
    pub fn resize(&mut self, by: i32) -> Note {
        const END: Note = Note::Refused("There is no other size of that here");
        if self.tool == Tool::Build && self.hand.is_none() {
            let Some(k) = self.sized(self.part, by) else { return END };
            self.part = k;
            self.version += 1;
            self.point(self.hover);
            return Note::Clicked;
        }
        let sizes: HashMap<u16, u16> = self.selected.iter().filter_map(|id| self.build.get(*id)).filter_map(|p| Some((p.kind, self.sized(p.kind, by)?))).collect();
        if sizes.is_empty() { return if self.selected.is_empty() { Note::Refused("Select something first") } else { END } }
        let grown = |p: &Part| sizes.get(&p.kind).map_or(p.clone(), |k| Part { kind: *k, ..p.clone() });
        if self.rework(grown, None) == Note::Placed { return Note::Placed }
        // No room at that end: perhaps at the other.
        self.rework(|p| {
            let q = grown(p);
            let far = |p: &Part| p.cells().map(|c| (c.0 - p.at).dot(p.orient().apply(IVec3::X))).max().unwrap_or(0);
            Part { at: q.at - q.orient().apply(IVec3::X) * (far(&q) - far(p)), ..q }
        }, None)
    }

    pub fn can_resize(&self, by: i32) -> bool {
        if self.tool == Tool::Build { return self.sized(self.part, by).is_some() }
        self.selected.iter().filter_map(|id| self.build.get(*id)).any(|p| self.sized(p.kind, by).is_some())
    }

    /// Gives every part without a twin its mirror image, wires and all: of the selection, or of
    /// the whole machine. Across the mirrors that are on, or side to side.
    pub fn fill(&mut self) -> Note {
        if self.build.parts.is_empty() { return Note::Refused("Build one side first") }
        self.settle();
        if self.sides().is_empty() { self.planes[2] = Some(self.middle(2)) }
        let sides = if self.sides().is_empty() { &[&[2_usize] as Across][..] } else { self.sides() };
        let ids: Vec<PartId> = if self.tool == Tool::Select && !self.selected.is_empty() { self.selected.clone() } else { self.build.parts.iter().map(|p| p.id).collect() };
        let before = self.build.clone();
        let mut new = Vec::new();
        let mut twins = Vec::new();
        for across in sides {
            let mut map: HashMap<PartId, PartId> = HashMap::default();
            let mut fresh = Vec::new();
            for id in &ids {
                let Some(t) = before.get(*id).map(|p| self.image(p, across)) else { continue };
                let there = t.cells().next().and_then(|c| self.build.occupied().get(&c.0).map(|x| x.0)).map(|i| &self.build.parts[i]);
                if let Some(q) = there {
                    if q.kind == t.kind && q.at == t.at { map.insert(*id, q.id); }
                } else if Self::on_mat(&t) && let Some(n) = self.build.place(t, None) {
                    map.insert(*id, n);
                    fresh.push(n);
                    twins.push((*id, n, *across));
                }
            }
            for w in &before.wires {
                let (Some(p), Some(to)) = (before.get(w.to), map.get(&w.to).filter(|t| fresh.contains(t))) else { continue };
                let from = match w.from { Source::Part(s) => match map.get(&s) { Some(s) => Source::Part(*s), None => Source::Part(s) }, c => c };
                let gain = self.image_gain(p, across, w.from, w.gain);
                self.build.wires.push(Wire { from, to: *to, gain });
            }
            let both = |a: PartId, b: PartId| Some((*map.get(&a)?, *map.get(&b)?)).filter(|(a, b)| fresh.contains(a) || fresh.contains(b));
            for r in &before.ropes { if let Some((a, b)) = both(r.a, r.b) { self.build.ropes.push(Rope { a, b, ..*r }) } }
            for r in &before.belts { if let Some((a, b)) = both(r.a, r.b) { self.build.belts.push(Belt { a, b }) } }
            for (a, b) in &before.cuts {
                if let Some((a, b)) = both(*a, *b).map(|(a, b)| (a.min(b), a.max(b))) && !self.build.cuts.contains(&(a, b)) { self.build.cuts.push((a, b)) }
            }
            new.extend(fresh);
        }
        self.join_alike(&twins);
        if new.is_empty() { self.settle(); return Note::Refused("Both sides are the same already") }
        if self.build.parts.len() > MOST_PARTS { self.build = before; self.settle(); return FULL }
        let group = groups(&self.build);
        let of = |id: PartId| self.build.index(id).map(|i| group[i]);
        let half = twins.iter().any(|(a, b, _)| of(*a) != of(*b));
        let after = std::mem::replace(&mut self.build, before);
        self.checkpoint();
        self.build = after;
        self.point(self.hover);
        if half { Note::OneSided } else { Note::Placed }
    }

    /// Takes a whole small machine in hand, to be put onto this one.
    pub fn take(&mut self, piece: &Build) -> Note {
        if let Some(p) = piece.parts.iter().find(|p| !self.owns(p.def())) {
            return Note::Refused(if self.limit.allows(p.def()) { "It uses a part you do not have yet" } else { "It uses a part this puzzle does not allow" });
        }
        self.cancel();
        let ids: Vec<PartId> = piece.parts.iter().map(|p| p.id).collect();
        let mine = std::mem::replace(&mut self.build, piece.clone());
        self.hand = Some(self.clip(&ids, false));
        self.build = mine;
        self.tool = Tool::Select;
        self.selected.clear();
        self.point(self.hover);
        self.version += 1;
        Note::Clicked
    }

    /// The selection as a small machine of its own, to keep.
    pub fn piece(&self, name: &str) -> Option<Build> {
        if self.selected.is_empty() { return None }
        let mut b = self.build.clone();
        let rest: Vec<PartId> = b.parts.iter().map(|p| p.id).filter(|id| !self.selected.contains(id)).collect();
        b.remove(&rest);
        b.name = name.into();
        if let Some((lo, _)) = b.bounds() { b.shift(-lo) }
        Some(b)
    }

    /// Everything a box drawn on the screen caught.
    pub fn catch(&mut self, ids: Vec<PartId>, add: bool) {
        if !add { self.selected.clear() }
        for id in ids { if !self.selected.contains(&id) { self.selected.push(id) } }
        self.version += 1;
    }

    pub fn select_all(&mut self) {
        self.tool = Tool::Select;
        self.selected = self.build.parts.iter().map(|p| p.id).collect();
        self.version += 1;
    }

    /// Everything fixed to the selection, moving parts included.
    pub fn select_joined(&mut self) {
        let Some(id) = self.target().first().copied() else { return };
        let s = self.build.skeleton();
        let whole = self.build.assemblies(&s);
        let Some(i) = self.build.index(id) else { return };
        let me = whole[s.body[i][0]];
        self.selected = self.build.parts.iter().enumerate().filter(|(i, _)| whole[s.body[*i][0]] == me).map(|(_, p)| p.id).collect();
        self.tool = Tool::Select;
        self.version += 1;
    }

    /// Edits every selected part as one undo step.
    pub fn edit(&mut self, change: impl Fn(&mut Part)) {
        if self.selected.is_empty() {
            return;
        }
        self.checkpoint();
        for id in self.selected.clone() {
            if let Some(p) = self.build.get_mut(id) { change(p) }
        }
    }

    /// Edits the build as one undo step (channels, wires, name).
    pub fn change(&mut self, change: impl FnOnce(&mut Build)) {
        self.checkpoint();
        change(&mut self.build);
    }

    /// Like `change`, but slides belonging to one drag share an undo step.
    pub fn slide(&mut self, fresh: bool, change: impl FnOnce(&mut Build)) {
        if fresh { self.checkpoint() }
        self.version += 1;
        change(&mut self.build);
    }

    /// The machine moved so its middle is over the middle of the mat.
    pub fn centre(&mut self) {
        if let Some((lo, hi)) = self.build.bounds() {
            let by = IVec3::new(-(lo.x + hi.x) / 2, -lo.y, 0);
            self.build.shift(by);
            self.planes[0] = self.planes[0].map(|p| p + 2 * by.x);
        }
    }

    /// Wires reaching a device: (index into the build's list, wire).
    pub fn wires_to(&self, id: PartId) -> Vec<(usize, Wire)> {
        self.build.wires.iter().enumerate().filter(|(_, w)| w.to == id).map(|(i, w)| (i, *w)).collect()
    }

    /// What a channel drives, in words: "Motor x2, Winch".
    pub fn drives(&self, channel: u8) -> String {
        drives(&self.build, channel)
    }
}

/// For each part, a number shared by all that hang together by touching.
fn groups(build: &Build) -> Vec<usize> {
    let mut group: Vec<usize> = (0..build.parts.len()).collect();
    fn root(g: &[usize], mut i: usize) -> usize { while g[i] != i { i = g[i] } i }
    for c in build.touching() {
        let (a, b) = (root(&group, c.a.0), root(&group, c.b.0));
        group[a.max(b)] = a.min(b);
    }
    (0..group.len()).map(|i| root(&group, i)).collect()
}

pub fn drives(build: &Build, channel: u8) -> String {
    let mut names: Vec<(&str, usize)> = Vec::new();
    for w in build.wires.iter().filter(|w| w.from == Source::Channel(channel)) {
        let Some(p) = build.get(w.to) else { continue };
        match names.iter_mut().find(|n| n.0 == p.def().name) {
            Some(n) => n.1 += 1,
            None => names.push((p.def().name, 1)),
        }
    }
    names.iter().map(|(n, c)| if *c > 1 { format!("{n} ×{c}") } else { (*n).to_string() }).collect::<Vec<_>>().join(", ")
}

/// Is this a signal source rather than something to power?
pub fn is_source(d: Option<Device>) -> bool {
    d.is_some_and(Device::has_output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aim(b: &mut Bench, from: Vec3, at: Vec3) {
        let hit = b.cast(from, at - from);
        b.point(hit);
    }

    fn put(b: &mut Bench, id: &str, from: Vec3, at: Vec3) -> PartId {
        b.pick(kind(id));
        aim(b, from, at);
        assert_eq!(b.click(false, false), Note::Placed, "{id}");
        b.build.parts.last().unwrap().id
    }

    const ABOVE: Vec3 = Vec3::new(3.0, 30.0, 9.0);

    fn bench() -> Bench {
        Bench { owned: 40, ..Bench::default() }
    }

    #[test]
    fn a_car_can_be_built_with_a_pointer_alone() {
        let mut b = bench();
        put(&mut b, "beam8", ABOVE, Vec3::new(0.0, -0.5, 0.0));
        b.mirror = true;
        let side = Vec3::new(0.0, 6.0, 30.0);
        put(&mut b, "motor", side, Vec3::new(-2.0, 0.0, 0.45));
        assert_eq!(b.build.parts.len(), 3, "mirroring adds a twin");
        let motor = b.build.parts[1].clone();
        assert_eq!(motor.orient().apply(IVec3::X), IVec3::Z, "the shaft faces outwards");
        let tip = motor.cells().map(|c| c.0.z).max().unwrap();
        put(&mut b, "wheel_m", side, Vec3::new(-2.0, 0.0, tip as f32 + 0.45));
        put(&mut b, "hub", side, Vec3::new(3.0, 0.0, 0.45));
        put(&mut b, "wheel_m", side, Vec3::new(3.0, 0.0, 1.45));
        b.mirror = false;
        put(&mut b, "receiver", ABOVE, Vec3::new(0.0, 0.4, 0.0));
        b.use_tool(Tool::Wire);
        for (z, id) in [(1.0, 0), (-1.0, 1)] {
            let _ = id;
            aim(&mut b, Vec3::new(-2.0, 10.0, z * 1.7), Vec3::new(-2.0, 0.0, z * 1.6));
            assert_eq!(b.click(false, false), Note::Clicked);
        }
        assert_eq!(b.build.wires.len(), 2);
        let at = b.build.wires.len();
        b.change(|b| b.wires[at - 1].gain = -1.0);
        assert_eq!(b.drives(0), format!("{} ×2", def(kind("motor")).name));
        b.change(|b| b.channels[0].plus = vec![oz_brick::control::Ctl::LUp]);
        let serious: Vec<_> = b.build.problems().into_iter().filter(|p| p.serious).collect();
        assert!(serious.is_empty(), "{serious:?}");
        // And it drives.
        let level = &oz_brick::levels::all()[0];
        let start = level.start.x;
        let mut run = |flip: bool| {
            if flip { let c = &mut b.build.channels[0]; std::mem::swap(&mut c.plus, &mut c.minus) }
            oz_brick::designs::attempt(level, &b.build, 2.0, |_| oz_brick::control::Pad::default().with(oz_brick::control::Ctl::LUp, 1.0)).reach - start
        };
        assert!(run(false).max(run(true)) > 6.0, "it goes forwards one way or the other");
    }

    fn drives_alike(b: &Build) -> bool {
        // On the drive channel every wheel turns the same way over the ground; on steer the sides differ.
        let sign = |c: u8| -> Vec<(i32, i32)> { b.wires.iter().filter(|w| w.from == Source::Channel(c)).map(|w| { let p = b.get(w.to).unwrap(); let z = p.orient().apply(IVec3::X).z; (z, (w.gain * z as f32).signum() as i32) }).collect() };
        let (drive, steer) = (sign(0), sign(1));
        drive.windows(2).all(|w| w[0].1 == w[1].1) && steer.iter().all(|s| s.0 * s.1 == steer[0].0 * steer[0].1)
    }

    /// A spine with a driven, steered wheel on one side only.
    fn one_side() -> (Bench, PartId) {
        let mut b = bench();
        put(&mut b, "beam8", ABOVE, Vec3::new(0.0, -0.5, 0.0));
        let side = Vec3::new(0.0, 6.0, 30.0);
        let m = put(&mut b, "motor", side, Vec3::new(-2.0, 0.0, 0.45));
        let tip = b.build.get(m).unwrap().cells().map(|c| c.0.z).max().unwrap();
        put(&mut b, "wheel_m", side, Vec3::new(-2.0, 0.0, tip as f32 + 0.45));
        put(&mut b, "receiver", ABOVE, Vec3::new(0.0, 0.4, 0.0));
        (b, m)
    }

    #[test]
    fn the_other_side_is_filled_in_with_wires_that_drive_and_steer() {
        let (mut b, m) = one_side();
        b.build.wire(0, m, -1.0);
        b.build.wire(1, m, 1.0);
        let before = b.build.clone();
        assert_eq!(b.fill(), Note::Placed);
        assert_eq!((b.build.parts.len(), b.build.wires.len()), (6, 4), "a motor and a wheel more");
        assert!(drives_alike(&b.build), "{:?}", b.build.wires);
        assert!(matches!(b.fill(), Note::Refused(_)), "now both sides are the same");
        assert!(b.undo());
        assert_eq!(b.build, before);
        // Both ways at once: four wheels from one.
        b.mirror = true;
        b.mirror_ends();
        assert_eq!(b.fill(), Note::Placed);
        assert_eq!(b.build.parts.iter().filter(|p| p.kind == kind("wheel_m")).count(), 4);
        assert_eq!(b.build.wires.len(), 8);
        assert!(drives_alike(&b.build), "{:?}", b.build.wires);
    }

    #[test]
    fn one_click_wires_both_sides() {
        let (mut b, m) = one_side();
        b.mirror = true;
        b.fill();
        b.use_tool(Tool::Wire);
        for c in [0, 1] {
            b.channel = c;
            let at = b.build.get(m).unwrap().at;
            b.point(Some(Hit { part: Some(m), cell: at, dir: IVec3::Y }));
            assert_eq!(b.click(false, false), Note::Clicked);
        }
        assert_eq!(b.build.wires.len(), 4);
        assert!(drives_alike(&b.build), "{:?}", b.build.wires);
        b.point(Some(Hit { part: Some(m), cell: IVec3::ZERO, dir: IVec3::Y }));
        b.click(false, false);
        assert_eq!(b.build.wires.len(), 2, "and off again together");
    }

    #[test]
    fn the_mirror_stands_in_the_middle_of_the_machine_wherever_that_is() {
        for z in [-9, 0, 7] {
            for (spine, twice) in [("beam8", 2 * z), ("plate28", 2 * z + 1), ("brick22", 2 * z + 1)] {
                if !oz_brick::catalog::all().iter().any(|d| d.id == spine) { continue }
                let mut b = bench();
                b.mirror_sides();
                put(&mut b, spine, Vec3::new(3.0, 30.0, 9.0), Vec3::new(0.0, -0.5, z as f32));
                assert_eq!(b.build.parts.len(), 1, "the first part is the middle");
                let (lo, hi) = b.build.bounds().unwrap();
                assert_eq!(b.planes[2], Some(lo.z + hi.z), "{spine}, about {twice}");
                // A motor and a wheel on one side: both sides get them, and all hangs together.
                let out = hi.z as f32;
                let side = Vec3::new(0.0, 6.0, z as f32 + 30.0);
                put(&mut b, "motor", side, Vec3::new(0.0, 0.0, out + 0.45));
                let tip = b.build.bounds().unwrap().1.z as f32;
                put(&mut b, "wheel_m", side, Vec3::new(0.0, 0.0, tip + 0.45));
                assert_eq!(b.build.parts.len(), 5, "{spine} at {z}");
                let s = b.build.skeleton();
                assert_eq!((s.bodies, s.locked.len()), (3, 0), "{spine} at {z}: a frame and two wheels");
                assert!(groups(&b.build).iter().all(|g| *g == 0));
            }
        }
    }

    #[test]
    fn turned_on_late_the_mirror_still_finds_the_spine() {
        let (mut b, _) = one_side();
        b.build.shift(IVec3::new(0, 0, 6));
        b.mirror_sides();
        assert_eq!(b.planes[2], Some(12), "not thrown off by the wheel on one side");
        assert_eq!(b.fill(), Note::Placed);
        assert_eq!(b.build.skeleton().bodies, 3);
        // The whole machine is moved: the middle goes along and nothing is doubled.
        let n = b.build.parts.len();
        b.select_all();
        assert_eq!(b.shove(IVec3::NEG_Z * 4), Note::Placed);
        assert_eq!((b.build.parts.len(), b.planes[2]), (n, Some(4)));
        // By hand, and back onto the spine.
        assert_eq!(b.move_middle(3), Note::Clicked);
        assert_eq!(b.planes[2], Some(7));
        b.selected = vec![b.build.parts[0].id];
        b.tool = Tool::Select;
        assert_eq!(b.middle_here(), Note::Clicked);
        assert_eq!(b.planes[2], Some(4));
    }

    #[test]
    fn half_of_any_ready_machine_becomes_whole_again() {
        let all = oz_brick::racers::ALL.iter().map(|r| r.build()).chain(oz_brick::fighters::ALL.iter().map(|f| f.build()));
        for mut whole in all {
            whole.shift(IVec3::new(0, 0, 5));
            let mut b = bench();
            b.build = whole.clone();
            b.mirror_sides();
            // Only those that are the same on both sides can be told from a half.
            assert_eq!(b.planes[2], Some(10), "{}: the middle is found", whole.name);
            // (One with something on one side only would get a second of it.)
            if whole.parts.iter().any(|p| b.counterpart(p.id, &[2]).is_none() && !p.cells().any(|c| c.0.z == 5)) { continue }
            let far: Vec<PartId> = whole.parts.iter().filter(|p| p.cells().all(|c| c.0.z < 5) && b.counterpart(p.id, &[2]).is_some()).map(|p| p.id).collect();
            b.build.remove(&far);
            assert_eq!(b.fill(), Note::Placed, "{}", whole.name);
            let (was, now) = (whole.skeleton(), b.build.skeleton());
            assert_eq!((b.build.parts.len(), now.bodies, now.locked.len()), (whole.parts.len(), was.bodies, was.locked.len()), "{}", whole.name);
            assert_eq!(b.build.wires.len(), whole.wires.len(), "{}", whole.name);
        }
    }

    #[test]
    fn a_twin_with_nothing_to_hold_on_to_is_not_left_in_the_air() {
        let mut b = bench();
        put(&mut b, "beam8", ABOVE, Vec3::new(0.0, -0.5, 0.0));
        b.mirror_sides();
        b.move_middle(8);
        b.pick(kind("motor"));
        aim(&mut b, Vec3::new(0.0, 6.0, -30.0), Vec3::new(0.0, 0.0, -0.45));
        assert_eq!(b.click(false, false), Note::OneSided);
        assert_eq!(b.build.parts.len(), 2);
    }

    /// Going back and doing something else keeps what was there as a branch.
    #[test]
    fn undo_is_a_tree() {
        let mut b = bench();
        put(&mut b, "beam8", ABOVE, Vec3::new(0.0, -0.5, 0.0));
        put(&mut b, "brick22", ABOVE, Vec3::new(0.0, 0.5, 0.0));
        let first = b.build.clone();
        assert!(b.undo());
        put(&mut b, "weight", ABOVE, Vec3::new(0.0, 0.5, 0.0));
        let second = b.build.clone();
        assert_eq!(b.past.branches(), 2);
        let steps: Vec<(u64, String)> = b.past.rows().iter().map(|r| { let (now, was) = b.past.look(&b.build, r.number).unwrap(); (r.number, told(was, now)) }).collect();
        let brick = steps.iter().find(|s| s.1 == "+ Brick 2x2").expect("the other way is still listed").0;
        assert!(steps.iter().any(|s| s.1 == "+ Counterweight"), "{steps:?}");
        assert!(b.go_back_to(brick));
        assert_eq!(b.build, first);
        let weight = steps.iter().find(|s| s.1 == "+ Counterweight").unwrap().0;
        assert!(b.go_back_to(weight));
        assert_eq!(b.build, second);
    }

    #[test]
    fn a_right_click_removes_a_part_and_its_twin() {
        let (mut b, _) = one_side();
        b.mirror = true;
        let before = b.build.parts.len();
        // Nothing under the pointer: nothing happens.
        b.point(None);
        b.remove_here();
        assert_eq!(b.build.parts.len(), before);
        put(&mut b, "weight", ABOVE, Vec3::new(1.0, 0.5, 0.0));
        aim(&mut b, ABOVE, Vec3::new(1.0, 1.5, 0.0));
        assert_eq!(b.remove_here(), Note::Removed);
        assert_eq!(b.build.parts.len(), before);
        assert!(b.undo());
        assert_eq!(b.build.parts.len(), before + 1);
    }

    /// A shock laid along a beam touches it with both halves: it cannot be held there.
    #[test]
    fn what_ends_up_loose_is_said() {
        let mut b = bench();
        put(&mut b, "beam8", ABOVE, Vec3::new(0.0, -0.5, 0.0));
        b.pick(kind("hinge"));
        let mut said = Vec::new();
        for turn in 0..24 {
            b.spin = Orient(turn);
            aim(&mut b, ABOVE, Vec3::new(0.0, 0.5, 0.0));
            said.push(b.click(false, false));
            if b.build.parts.len() > 1 { b.undo(); }
        }
        assert!(said.contains(&Note::Loose) && said.contains(&Note::Placed), "{said:?}");
    }

    #[test]
    fn a_twin_is_loose_where_its_original_is_loose() {
        let (mut b, m) = one_side();
        let spine = b.build.parts[0].id;
        assert_eq!(b.build.toggle_link(spine, m), Some(true));
        b.mirror_sides();
        b.fill();
        let twin = b.twins(m)[0];
        assert!(b.build.is_cut(spine, twin));
        b.undo();
        b.build.toggle_link(spine, m);
        b.fill();
        assert!(!b.build.is_cut(spine, b.twins(m)[0]));
    }

    #[test]
    fn again_goes_on_in_the_same_steps() {
        let mut b = bench();
        put(&mut b, "brick22", ABOVE, Vec3::new(-10.0, -0.5, 0.0));
        put(&mut b, "brick22", ABOVE, Vec3::new(-7.0, -0.5, 0.0));
        for _ in 0..3 { assert_eq!(b.again(), Note::Placed) }
        let xs: Vec<i32> = b.build.parts.iter().map(|p| p.at.x).collect();
        assert!(xs.windows(2).all(|w| w[1] - w[0] == 3), "{xs:?}");
        // Without a step it goes right next to it.
        let mut b = bench();
        put(&mut b, "beam4", ABOVE, Vec3::new(0.0, -0.5, 0.0));
        b.again();
        assert_eq!(b.build.parts[1].at.x - b.build.parts[0].at.x, 4);
        assert_eq!(b.build.skeleton().bodies, 1, "and holds on to it");
    }

    #[test]
    fn a_selection_moves_grows_and_flips_with_its_twin() {
        let (mut b, m) = one_side();
        b.build.wire(0, m, -1.0);
        b.build.wire(1, m, 1.0);
        b.mirror = true;
        b.fill();
        let wheel = b.build.parts.iter().find(|p| p.kind == kind("wheel_m")).unwrap().id;
        b.use_tool(Tool::Select);
        b.selected = vec![m, wheel];
        let x = b.build.get(m).unwrap().at.x;
        assert_eq!(b.shove(IVec3::X), Note::Placed);
        assert!(b.build.parts.iter().filter(|p| p.kind == kind("motor")).all(|p| p.at.x == x + 1), "both motors moved");
        assert_eq!((b.build.wires.len(), b.build.skeleton().bodies), (4, 3));
        assert!(drives_alike(&b.build));
        assert!(matches!(b.shove(IVec3::NEG_Z), Note::Refused(_)), "not into the beam");
        assert_eq!(b.build.wires.len(), 4);
        b.selected.retain(|id| b.build.get(*id).unwrap().kind == kind("wheel_m"));
        assert_eq!(b.resize(1), Note::Placed);
        assert_eq!(b.build.parts.iter().filter(|p| p.kind == kind("wheel_l")).count(), 2);
        let spine = b.build.parts.iter().find(|p| p.kind == kind("beam8")).unwrap().id;
        b.selected = vec![spine];
        assert_eq!(b.resize(-1), Note::Placed);
        assert!(b.build.parts.iter().any(|p| p.kind == kind("beam6")));
        // The whole machine turned front to back still drives with both sides alike.
        b.select_all();
        assert_eq!(b.flip(0), Note::Placed);
        assert!(drives_alike(&b.build));
        assert_eq!(b.build.skeleton().bodies, 3);
        while b.undo() {}
        assert!(b.build.parts.is_empty());
    }

    #[test]
    fn lifting_one_side_carries_the_other() {
        let (mut b, m) = one_side();
        b.build.wire(0, m, -1.0);
        b.mirror = true;
        b.fill();
        let n = b.build.parts.len();
        b.use_tool(Tool::Select);
        b.selected = b.build.parts.iter().filter(|p| p.at.z > 0).map(|p| p.id).collect();
        assert_eq!(b.lift(), Note::Clicked);
        assert_eq!(b.build.parts.len(), 2);
        let at = b.hand.as_ref().unwrap().parts[0].at;
        b.point(Some(Hit { part: None, cell: at + IVec3::new(3, -1, 0), dir: IVec3::Y }));
        let low = b.ghost.iter().flat_map(|g| g.0.cells().map(|c| c.0.y).collect::<Vec<_>>()).min().unwrap();
        assert!(low >= 0);
        b.cancel();
        assert_eq!(b.build.parts.len(), n);
    }

    #[test]
    fn undo_and_redo_walk_through_everything() {
        let mut b = bench();
        put(&mut b, "beam4", ABOVE, Vec3::ZERO);
        let one = b.build.clone();
        put(&mut b, "brick22", ABOVE, Vec3::new(0.0, 0.5, 0.0));
        let two = b.build.clone();
        assert!(b.undo());
        assert_eq!(b.build, one);
        assert!(b.redo());
        assert_eq!(b.build, two);
        assert!(!b.redo());
        b.undo();
        b.undo();
        assert!(b.build.parts.is_empty() && !b.undo());
    }

    #[test]
    fn groups_move_with_their_wires() {
        let mut b = bench();
        b.open(oz_brick::proven::all()[0].1.build(40));
        b.centre();
        let before = b.build.clone();
        b.select_all();
        assert_eq!(b.lift(), Note::Clicked);
        assert!(b.build.parts.is_empty());
        b.point(Some(Hit { part: None, cell: IVec3::new(4, -1, 0), dir: IVec3::Y }));
        assert_eq!(b.click(false, false), Note::Placed);
        assert_eq!((b.build.parts.len(), b.build.wires.len()), (before.parts.len(), before.wires.len()));
        assert_eq!(b.build.skeleton().bodies, before.skeleton().bodies);
        b.undo();
        assert_eq!(b.build, before);
        // Let go half way: back as it was.
        b.select_all();
        b.lift();
        b.cancel();
        assert_eq!(b.build, before);
    }

    #[test]
    fn copies_and_turns_and_erases() {
        let mut b = bench();
        put(&mut b, "beam4", ABOVE, Vec3::ZERO);
        b.use_tool(Tool::Select);
        aim(&mut b, ABOVE, Vec3::ZERO);
        b.click(false, false);
        assert_eq!(b.selected.len(), 1);
        assert_eq!(b.duplicate(), Note::Clicked);
        b.turn(1, 1);
        aim(&mut b, ABOVE, Vec3::new(0.0, -0.5, 5.0));
        assert_eq!(b.click(false, false), Note::Placed);
        let (p, q) = (&b.build.parts[0], &b.build.parts[1]);
        assert_ne!(p.orient().apply(IVec3::X).abs(), q.orient().apply(IVec3::X).abs());
        b.cancel();
        b.use_tool(Tool::Erase);
        aim(&mut b, ABOVE, Vec3::ZERO);
        assert_eq!(b.click(false, false), Note::Removed);
        assert_eq!(b.build.parts.len(), 1);
    }

    #[test]
    fn paint_and_stickers_stick_to_the_part() {
        let mut b = bench();
        put(&mut b, "brick22", ABOVE, Vec3::ZERO);
        b.use_tool(Tool::Paint);
        b.colour = [1, 2, 3];
        b.material = Some(Material::Steel);
        aim(&mut b, ABOVE, Vec3::ZERO);
        assert_eq!(b.click(false, false), Note::Painted);
        assert_eq!((b.build.parts[0].colour, b.build.parts[0].material), ([1, 2, 3], Material::Steel));
        b.use_tool(Tool::Sticker);
        b.picture = 4;
        aim(&mut b, ABOVE, Vec3::ZERO);
        b.click(false, false);
        assert_eq!(b.build.parts[0].stickers.len(), 1);
        assert_eq!(b.build.parts[0].stickers[0].dir, IVec3::Y);
        aim(&mut b, ABOVE, Vec3::ZERO);
        b.click(false, false);
        assert!(b.build.parts[0].stickers.is_empty(), "the same sticker again takes it off");
    }

    #[test]
    fn every_part_can_be_put_down_every_way_up() {
        for i in 0..oz_brick::catalog::all().len() as u16 {
            let mut b = bench();
            b.pick(i);
            for turn in 0..4 {
                b.turn(1, turn);
                b.turn(0, 1);
                b.point(Some(Hit { part: None, cell: IVec3::new(0, -1, 0), dir: IVec3::Y }));
                assert!(b.ghost[0].1, "{} does not land on the mat", def(i).id);
            }
        }
    }

    #[test]
    fn a_machine_only_gets_as_big_as_can_be_saved() {
        let mut full = Build::default();
        for i in 0..MOST_PARTS as i32 - 1 {
            full.add("brick22", [i % 20 * 2 - 20, i / 200, i / 20 % 10 * 2 - 10], Orient(0));
        }
        assert_eq!(full.parts.len(), MOST_PARTS - 1);
        let mut b = Bench::default();
        b.load(full);
        b.owned = u8::MAX;
        // One more, and then no more.
        let down = |b: &mut Bench, x: f32| { aim(b, Vec3::new(x, 30.0, 0.3), Vec3::new(x + 0.01, 0.0, 0.3)); b.click(false, false) };
        b.pick(kind("beam4"));
        assert_eq!(down(&mut b, 0.5), Note::Placed);
        assert_eq!(down(&mut b, 12.5), FULL, "and the player is told why");
        // Nor by copies, however many there are of them.
        b.use_tool(Tool::Select);
        b.selected = b.build.parts.iter().rev().take(1).map(|p| p.id).collect();
        b.duplicate();
        assert_eq!(down(&mut b, 12.5), FULL);
        b.cancel();
        assert!(b.build.parts.len() == MOST_PARTS && crate::save::sound(&b.build));
    }
}
