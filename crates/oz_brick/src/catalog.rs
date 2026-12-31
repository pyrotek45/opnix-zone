//! Every part in the game. Shafts, outputs, hooks and sensors all face local +x.

mod battle;
mod extra;
mod odd;

use crate::part::*;
use glam::{IVec3, Quat, Vec3, ivec3, vec3};
use std::{collections::HashMap, f32::consts::{FRAC_PI_2, FRAC_PI_4}, sync::LazyLock};

/// Index into [`all`].
pub type Kind = u16;

static PARTS: LazyLock<Vec<PartDef>> = LazyLock::new(make);
static BY_ID: LazyLock<HashMap<&'static str, Kind>> = LazyLock::new(|| PARTS.iter().enumerate().map(|(i, p)| (p.id, i as Kind)).collect());

pub fn all() -> &'static [PartDef] {
    &PARTS
}

pub fn def(kind: Kind) -> &'static PartDef {
    &PARTS[kind as usize]
}

pub fn find(id: &str) -> Option<Kind> {
    BY_ID.get(id).copied()
}

/// For code that names a part itself: panics on a typo.
pub fn kind(id: &str) -> Kind {
    find(id).unwrap_or_else(|| panic!("no part called {id}"))
}

const YELLOW: [u8; 3] = [246, 190, 40];
const RED: [u8; 3] = [206, 48, 42];
const BLUE: [u8; 3] = [40, 104, 190];
const GREEN: [u8; 3] = [52, 150, 74];
const GREY: [u8; 3] = [150, 156, 164];
const DARK: [u8; 3] = [58, 62, 70];
const WHITE: [u8; 3] = [232, 232, 226];
const ORANGE: [u8; 3] = [236, 120, 36];
const TEAL: [u8; 3] = [38, 160, 160];
const PURPLE: [u8; 3] = [128, 84, 180];

fn new(id: &'static str, name: &'static str, blurb: &'static str, family: Family, unlock: u8, colour: [u8; 3]) -> PartDef {
    PartDef {
        id, name, blurb, family, unlock, colour,
        cells: Vec::new(), sockets: Vec::new(), nodes: 1, joints: Vec::new(), gearing: Vec::new(), collide: Vec::new(), looks: Vec::new(),
        device: None, rim: None, tie: None, density: None, lift: 0.0, sail: 0.0, pitch: 0.0, flex: 0.0, drag: 0.0, bounce: 0.0, bite: 1.0, cut: 0.0, tough: 1.0, symmetric: 2, axle: false,
    }
}


/// Rotation taking local x to `axis`.
fn along(axis: Vec3) -> Quat {
    Quat::from_rotation_arc(Vec3::X, axis)
}

impl PartDef {
    fn cell(mut self, at: IVec3, node: Node) -> Self {
        self.cells.push(Cell { at, node });
        self.nodes = self.nodes.max(node + 1);
        self
    }

    fn socket(mut self, cell: IVec3, dirs: &[IVec3], node: Node) -> Self {
        self.nodes = self.nodes.max(node + 1);
        self.sockets.extend(dirs.iter().map(|dir| Socket { cell, dir: *dir, node }));
        self
    }

    fn look(mut self, node: Node, prim: Prim, at: Vec3, tint: Tint) -> Self {
        self.looks.push(Look { node, prim, at, rot: Quat::IDENTITY, tint });
        self
    }

    fn turned(mut self, rot: Quat) -> Self {
        self.looks.last_mut().unwrap().rot = rot;
        self
    }

    fn hit(mut self, node: Node, solid: Solid, at: Vec3, heft: f32) -> Self {
        self.collide.push(Collide { node, solid, at, friction: None, heft });
        self
    }

    fn grip(mut self, friction: f32) -> Self {
        self.collide.last_mut().unwrap().friction = Some(friction);
        self
    }

    fn joint(mut self, a: Node, b: Node, at: Vec3, axis: Vec3, kind: JointKind) -> Self {
        self.nodes = self.nodes.max(a.max(b) + 1);
        self.joints.push(JointDef { a, b, at, axis, kind });
        self
    }

    /// Fills a box of cells, with sockets all round and a matching collider. No looks.
    fn solid(mut self, lo: IVec3, hi: IVec3, node: Node, heft: f32) -> Self {
        for x in lo.x..=hi.x {
            for y in lo.y..=hi.y {
                for z in lo.z..=hi.z {
                    self.cells.push(Cell { at: ivec3(x, y, z), node });
                    let c = ivec3(x, y, z);
                    for dir in crate::grid::DIRS {
                        let n = c + dir;
                        if n.cmplt(lo).any() || n.cmpgt(hi).any() {
                            self.sockets.push(Socket { cell: c, dir, node });
                        }
                    }
                }
            }
        }
        self.nodes = self.nodes.max(node + 1);
        let (l, h) = (lo.as_vec3(), hi.as_vec3());
        self.hit(node, Solid::Block(h - l + Vec3::ONE), (l + h) * 0.5, heft)
    }

    /// Takes the sockets on one side of the part away, or gives them to another half.
    fn face(mut self, cell: IVec3, dir: IVec3, node: Option<Node>) -> Self {
        self.sockets.retain(|s| !(s.cell == cell && s.dir == dir));
        match node {
            Some(node) => self.socket(cell, &[dir], node),
            None => self,
        }
    }

    fn device(mut self, device: Device) -> Self {
        self.device = Some(device);
        self
    }

    fn weighs(mut self, density: f32) -> Self {
        self.density = Some(density);
        self
    }

    /// An output shaft poking out of the +x (or -x) face of a cell.
    fn stub(self, node: Node, at: Vec3, axis: Vec3) -> Self {
        self.look(node, Prim::Disc(0.2, 0.3), at + axis * 0.42, Tint::Metal).turned(along(axis))
    }
}

fn beam(id: &'static str, name: &'static str, n: i32, unlock: u8) -> PartDef {
    let mid = vec3((n - 1) as f32 * 0.5, 0.0, 0.0);
    new(id, name, "The bones of every machine. Locks to anything it touches.", Family::Beams, unlock, [YELLOW, RED, BLUE, GREEN][n as usize % 4])
        .solid(IVec3::ZERO, ivec3(n - 1, 0, 0), 0, 0.85)
        .look(0, Prim::Holed(n as f32), mid, Tint::Main)
        .look(0, Prim::Studs(n, 1), mid, Tint::Main)
}

fn brick(id: &'static str, name: &'static str, x: i32, z: i32, unlock: u8, colour: [u8; 3]) -> PartDef {
    let size = vec3(x as f32, 1.0, z as f32);
    let mid = vec3((x - 1) as f32 * 0.5, 0.0, (z - 1) as f32 * 0.5);
    let wide = x.min(z) >= 4;
    new(id, name, if wide { "Hollow deck: big, stiff and light." } else { "A solid brick." }, Family::Plates, unlock, colour)
        .solid(IVec3::ZERO, ivec3(x - 1, 0, z - 1), 0, if wide { 0.45 } else { 0.8 })
        .look(0, Prim::Block(size), mid, Tint::Main)
        .look(0, Prim::Studs(x, z), mid, Tint::Main)
}

fn slope(id: &'static str, name: &'static str, x: i32, z: i32, unlock: u8) -> PartDef {
    let size = vec3(x as f32, 1.0, z as f32);
    let mid = vec3((x - 1) as f32 * 0.5, 0.0, (z - 1) as f32 * 0.5);
    let mut p = new(id, name, "A ramp. Good for noses that must ride up and over.", Family::Plates, unlock, RED);
    for cx in 0..x {
        for cz in 0..z {
            p = p.cell(ivec3(cx, 0, cz), 0).socket(ivec3(cx, 0, cz), &[IVec3::NEG_Y], 0);
            if cx == 0 {
                p = p.socket(ivec3(0, 0, cz), &[IVec3::NEG_X], 0);
            }
        }
    }
    p.hit(0, Solid::Ramp(size), mid, 0.8).look(0, Prim::Ramp(size), mid, Tint::Main)
}

struct Wheel {
    r: f32,
    w: i32,
    /// None: the player picks the rim, the tyre is always rubber.
    grip: f32,
    heft: f32,
    tread: u8,
}

fn wheel(id: &'static str, name: &'static str, blurb: &'static str, unlock: u8, spec: Wheel, colour: [u8; 3]) -> PartDef {
    let Wheel { r, w, grip, heft, tread } = spec;
    let reach = (r - 0.5).ceil() as i32;
    let mut p = new(id, name, blurb, Family::Wheels, unlock, colour);
    for x in 0..w {
        for y in -reach..=reach {
            for z in -reach..=reach {
                let near = vec3(0.0, (y.abs() as f32 - 0.5).max(0.0), (z.abs() as f32 - 0.5).max(0.0)).length();
                if near < r - 0.15 {
                    p = p.cell(ivec3(x, y, z), 0);
                }
            }
        }
    }
    let mid = vec3((w - 1) as f32 * 0.5, 0.0, 0.0);
    let width = w as f32 - 0.12;
    p.socket(IVec3::ZERO, &[IVec3::NEG_X], 0).socket(ivec3(w - 1, 0, 0), &[IVec3::X], 0)
        .hit(0, Solid::Disc(r, width), mid, heft).grip(grip)
        .look(0, Prim::Tyre(r, width, tread), mid, Tint::Tyre)
        .look(0, Prim::Disc(r * 0.62, width + 0.04), mid, Tint::Main)
        .look(0, Prim::Disc(0.28, width + 0.12), mid, Tint::Metal)
        .weighs(0.22)
}

fn gear(id: &'static str, name: &'static str, teeth: u8, unlock: u8, colour: [u8; 3]) -> PartDef {
    let r = teeth as f32 / 16.0;
    let reach = (r - 0.5).round() as i32;
    let mut p = new(id, name, "Meshes with any gear beside it. Small turning big: slower and stronger. Never slips.", Family::Drive, unlock, colour);
    for y in -reach..=reach {
        for z in -reach..=reach {
            let near = vec3(0.0, (y.abs() as f32 - 0.5).max(0.0), (z.abs() as f32 - 0.5).max(0.0)).length();
            if near < r - 0.15 {
                p = p.cell(ivec3(0, y, z), 0);
            }
        }
    }
    p.rim = Some(Rim::Gear(r));
    p.socket(IVec3::ZERO, &[IVec3::X, IVec3::NEG_X], 0)
        .hit(0, Solid::Disc((r - 0.2).max(0.3), 0.7), Vec3::ZERO, 0.7).grip(0.3)
        .look(0, Prim::Gear(r, 0.7, teeth), Vec3::ZERO, Tint::Main)
        .look(0, Prim::Disc(0.26, 0.98), Vec3::ZERO, Tint::Metal)
        .weighs(0.25)
}

fn pulley(id: &'static str, name: &'static str, r: f32, unlock: u8) -> PartDef {
    let reach = (r - 0.5).round() as i32;
    let mut p = new(id, name, "Pick the belt tool and click two pulleys. Both turn the same way; the belt slips when overloaded.", Family::Drive, unlock, ORANGE);
    for y in -reach..=reach {
        for z in -reach..=reach {
            p = p.cell(ivec3(0, y, z), 0);
        }
    }
    p.rim = Some(Rim::Pulley(r));
    p.socket(IVec3::ZERO, &[IVec3::X, IVec3::NEG_X], 0)
        .hit(0, Solid::Disc(r - 0.08, 0.7), Vec3::ZERO, 0.6).grip(0.5)
        .look(0, Prim::Pulley(r, 0.8), Vec3::ZERO, Tint::Main)
        .look(0, Prim::Disc(0.26, 0.98), Vec3::ZERO, Tint::Metal)
        .weighs(0.2)
}

fn rod(id: &'static str, name: &'static str, n: i32, unlock: u8) -> PartDef {
    let mid = vec3((n - 1) as f32 * 0.5, 0.0, 0.0);
    let mut p = new(id, name, "Joins end to end with wheels, gears and shafts. Put one on each side of a beam and it turns in the hole.", Family::Drive, unlock, DARK);
    p.axle = true;
    for x in 0..n {
        p = p.cell(ivec3(x, 0, 0), 0);
    }
    p.socket(IVec3::ZERO, &[IVec3::NEG_X], 0).socket(ivec3(n - 1, 0, 0), &[IVec3::X], 0)
        .hit(0, Solid::Disc(0.24, n as f32 - 0.04), mid, 1.0).grip(0.3)
        .look(0, Prim::Disc(0.22, n as f32), mid, Tint::Main)
        .weighs(0.5)
}

fn motor(id: &'static str, name: &'static str, blurb: &'static str, unlock: u8, colour: [u8; 3], long: i32, fat: i32, device: Device) -> PartDef {
    let lo = ivec3(1 - long, 0, 0);
    let hi = ivec3(0, fat - 1, fat - 1);
    let mid = (lo + hi).as_vec3() * 0.5;
    let size = (hi - lo + 1).as_vec3();
    let mut p = new(id, name, blurb, Family::Motors, unlock, colour).solid(lo, hi, 0, 1.0);
    for y in 0..fat {
        for z in 0..fat {
            p = p.face(ivec3(0, y, z), IVec3::X, None);
        }
    }
    p.socket(IVec3::ZERO, &[IVec3::X], 1)
        .joint(0, 1, vec3(0.5, 0.0, 0.0), Vec3::X, JointKind::Spin { drag: 0.0 })
        .look(0, Prim::Block(size - vec3(0.24, 0.0, 0.0)), mid - vec3(0.12, 0.0, 0.0), Tint::Main)
        .look(0, Prim::Disc(0.36 * (fat as f32).sqrt(), 0.24), vec3(0.38, 0.0, 0.0), Tint::Dark)
        .look(0, Prim::Block(vec3(0.3, size.y + 0.04, size.z + 0.04)), mid - vec3(size.x * 0.5 - 0.35, 0.0, 0.0), Tint::Dark)
        .stub(1, Vec3::ZERO, Vec3::X)
        .device(device)
        .weighs(0.45)
}

/// Two cells in a row whose joint sits between them.
fn elbow(id: &'static str, name: &'static str, blurb: &'static str, family: Family, unlock: u8, colour: [u8; 3], axis: Vec3, kind: JointKind) -> PartDef {
    let a = Quat::from_rotation_arc(Vec3::X, if axis == Vec3::X { Vec3::Z } else { axis });
    new(id, name, blurb, family, unlock, colour)
        .solid(IVec3::ZERO, IVec3::ZERO, 0, 0.8).face(IVec3::ZERO, IVec3::X, None)
        .solid(IVec3::X, IVec3::X, 1, 0.8).face(IVec3::X, IVec3::NEG_X, None)
        .joint(0, 1, vec3(0.5, 0.0, 0.0), axis, kind)
        .look(0, Prim::Block(vec3(0.7, 0.98, 0.98)), vec3(-0.15, 0.0, 0.0), Tint::Main)
        .look(1, Prim::Block(vec3(0.7, 0.98, 0.98)), vec3(1.15, 0.0, 0.0), Tint::Shade)
        .look(0, if matches!(kind, JointKind::Swing { .. }) { Prim::Disc(0.3, 1.02) } else { Prim::Ball(0.36) }, vec3(0.5, 0.0, 0.0), Tint::Metal).turned(a)
        .weighs(0.3)
}

fn piston(id: &'static str, name: &'static str, blurb: &'static str, unlock: u8, body: i32, travel: f32, force: f32, speed: f32, kicks: bool) -> PartDef {
    let head = ivec3(body, 0, 0);
    let mid = vec3((body - 1) as f32 * 0.5, 0.0, 0.0);
    new(id, name, blurb, Family::Motors, unlock, if kicks { RED } else { TEAL })
        .solid(IVec3::ZERO, ivec3(body - 1, 0, 0), 0, 0.9).face(ivec3(body - 1, 0, 0), IVec3::X, None)
        .solid(head, head, 1, 0.6).face(head, IVec3::NEG_X, None)
        .joint(0, 1, head.as_vec3(), Vec3::X, JointKind::Slide { min: 0.0, max: travel })
        .look(0, Prim::Block(vec3(body as f32, 0.98, 0.98)), mid, Tint::Main)
        .look(0, Prim::Block(vec3(0.2, 1.03, 1.03)), vec3(body as f32 - 0.62, 0.0, 0.0), Tint::Dark)
        .look(1, Prim::Disc(0.22, travel + 0.6), vec3(body as f32 - travel * 0.5 - 0.1, 0.0, 0.0), Tint::Metal)
        .look(1, Prim::Block(vec3(0.8, 0.94, 0.94)), head.as_vec3() + vec3(0.08, 0.0, 0.0), Tint::Shade)
        .device(Device::Piston { force, travel, speed, kicks })
        .weighs(0.35)
}

fn shock(id: &'static str, name: &'static str, blurb: &'static str, unlock: u8, colour: [u8; 3], stiffness: f32, damping: f32) -> PartDef {
    new(id, name, blurb, Family::Joints, unlock, colour)
        .solid(IVec3::ZERO, IVec3::ZERO, 0, 0.5).face(IVec3::ZERO, IVec3::X, None)
        .solid(IVec3::X, IVec3::X, 1, 0.5).face(IVec3::X, IVec3::NEG_X, None)
        .joint(0, 1, vec3(0.5, 0.0, 0.0), Vec3::X, JointKind::Shock { min: -0.7, max: 0.2, stiffness, damping })
        .look(0, Prim::Block(vec3(0.3, 0.96, 0.96)), vec3(-0.35, 0.0, 0.0), Tint::Dark)
        .look(1, Prim::Block(vec3(0.3, 0.96, 0.96)), vec3(1.35, 0.0, 0.0), Tint::Dark)
        .look(0, Prim::Coil(0.36, 1.4), vec3(0.5, 0.0, 0.0), Tint::Main).turned(Quat::from_rotation_z(-FRAC_PI_2))
        .look(1, Prim::Disc(0.16, 1.3), vec3(0.6, 0.0, 0.0), Tint::Metal)
        .weighs(0.25)
}

/// A one-cell gadget with a front face that does something, sockets everywhere else.
fn gadget(id: &'static str, name: &'static str, blurb: &'static str, family: Family, unlock: u8, colour: [u8; 3]) -> PartDef {
    new(id, name, blurb, family, unlock, colour).solid(IVec3::ZERO, IVec3::ZERO, 0, 0.8).face(IVec3::ZERO, IVec3::X, None)
        .look(0, Prim::Block(vec3(0.8, 0.98, 0.98)), vec3(-0.1, 0.0, 0.0), Tint::Main)
        .weighs(0.3)
}

fn chip(id: &'static str, name: &'static str, blurb: &'static str, unlock: u8, glow: u32, device: Device) -> PartDef {
    new(id, name, blurb, Family::Control, unlock, DARK).solid(IVec3::ZERO, IVec3::ZERO, 0, 0.8)
        .look(0, Prim::Block(Vec3::splat(0.98)), Vec3::ZERO, Tint::Main)
        .look(0, Prim::Block(vec3(0.5, 0.1, 0.5)), vec3(0.0, 0.49, 0.0), Tint::Glow(glow))
        .device(device).weighs(0.25)
}

fn tread(id: &'static str, name: &'static str, n: i32, force: f32, unlock: u8) -> PartDef {
    let mid = vec3((n - 1) as f32 * 0.5, 0.5, 0.0);
    let mut p = new(id, name, "A powered belt. Crawls over rubble and barely notices small gaps.", Family::Wheels, unlock, DARK);
    for x in 0..n {
        for y in 0..2 {
            p = p.cell(ivec3(x, y, 0), 0);
            if x > 0 && x < n - 1 {
                p = p.socket(ivec3(x, y, 0), &[IVec3::Z, IVec3::NEG_Z], 0);
            }
        }
    }
    let (r, z) = (0.98, Quat::from_rotation_y(FRAC_PI_2));
    p.hit(0, Solid::Block(vec3(n as f32 - 2.0, 1.96, 0.92)), mid, 0.5).grip(1.4)
        .hit(0, Solid::Disc(r, 0.92), vec3(0.5, 0.5, 0.0), 0.4).grip(1.4)
        .hit(0, Solid::Disc(r, 0.92), vec3(n as f32 - 1.5, 0.5, 0.0), 0.4).grip(1.4)
        .look(0, Prim::Block(vec3(n as f32 - 2.0, 1.94, 0.86)), mid, Tint::Tyre)
        .look(0, Prim::Tyre(r, 0.86, 12), vec3(0.5, 0.5, 0.0), Tint::Tyre).turned(z)
        .look(0, Prim::Tyre(r, 0.86, 12), vec3(n as f32 - 1.5, 0.5, 0.0), Tint::Tyre).turned(z)
        .look(0, Prim::Block(vec3(n as f32 - 2.0, 1.1, 0.94)), mid, Tint::Main)
        .device(Device::Tread { force, speed: 9.0 })
        .weighs(0.3)
}

fn show(id: &'static str, name: &'static str, blurb: &'static str, unlock: u8, colour: [u8; 3]) -> PartDef {
    new(id, name, blurb, Family::Show, unlock, colour).cell(IVec3::ZERO, 0).socket(IVec3::ZERO, &[IVec3::NEG_Y], 0).hit(0, Solid::Block(Vec3::splat(0.8)), Vec3::ZERO, 0.3).weighs(0.12)
}

fn make() -> Vec<PartDef> {
    use Device as D;
    use JointKind as J;
    let o = IVec3::ZERO;
    let mut parts = vec![
        // ---------------------------------------------------------------- beams
        beam("beam1", "Beam 1", 1, 0),
        beam("beam2", "Beam 2", 2, 0),
        beam("beam3", "Beam 3", 3, 0),
        beam("beam4", "Beam 4", 4, 0),
        beam("beam6", "Beam 6", 6, 0),
        beam("beam8", "Beam 8", 8, 0),
        beam("beam12", "Beam 12", 12, 1),
        beam("beam16", "Beam 16", 16, 3),
        {
            let mut p = new("corner", "Corner", "Turns a corner without wobble.", Family::Beams, 2, GREY);
            for c in [o, ivec3(1, 0, 0), ivec3(2, 0, 0), ivec3(0, 1, 0), ivec3(0, 2, 0)] {
                p = p.cell(c, 0).socket(c, &crate::grid::DIRS, 0);
            }
            p.hit(0, Solid::Block(vec3(3.0, 1.0, 1.0)), vec3(1.0, 0.0, 0.0), 0.85).hit(0, Solid::Block(vec3(1.0, 2.0, 1.0)), vec3(0.0, 1.5, 0.0), 0.85)
                .look(0, Prim::Holed(3.0), vec3(1.0, 0.0, 0.0), Tint::Main)
                .look(0, Prim::Holed(2.0), vec3(0.0, 1.5, 0.0), Tint::Main).turned(Quat::from_rotation_z(FRAC_PI_2)).without_inner()
        },
        {
            let mut p = new("tee", "Tee", "Three ways out.", Family::Beams, 2, GREY);
            for c in [o, ivec3(1, 0, 0), ivec3(2, 0, 0), ivec3(1, 1, 0), ivec3(1, 2, 0)] {
                p = p.cell(c, 0).socket(c, &crate::grid::DIRS, 0);
            }
            p.symmetric = 2;
            p.hit(0, Solid::Block(vec3(3.0, 1.0, 1.0)), vec3(1.0, 0.0, 0.0), 0.85).hit(0, Solid::Block(vec3(1.0, 2.0, 1.0)), vec3(1.0, 1.5, 0.0), 0.85)
                .look(0, Prim::Holed(3.0), vec3(1.0, 0.0, 0.0), Tint::Main)
                .look(0, Prim::Holed(2.0), vec3(1.0, 1.5, 0.0), Tint::Main).turned(Quat::from_rotation_z(FRAC_PI_2)).without_inner()
        },
        // ---------------------------------------------------------------- bricks
        brick("brick22", "Brick 2x2", 2, 2, 0, RED),
        brick("brick32", "Brick 3x2", 3, 2, 0, BLUE),
        brick("brick42", "Brick 4x2", 4, 2, 0, YELLOW),
        brick("brick62", "Brick 6x2", 6, 2, 1, GREEN),
        brick("brick82", "Brick 8x2", 8, 2, 2, WHITE),
        brick("deck44", "Deck 4x4", 4, 4, 2, BLUE),
        brick("deck64", "Deck 6x4", 6, 4, 4, GREY),
        brick("deck84", "Deck 8x4", 8, 4, 6, GREY),
        brick("deck124", "Deck 12x4", 12, 4, 12, GREY),
        slope("slope1", "Slope 1x1", 1, 1, 2),
        slope("slope2", "Slope 2x1", 2, 1, 2),
        slope("slope22", "Slope 2x2", 2, 2, 4),
        slope("slope42", "Slope 4x2", 4, 2, 8),
        {
            let p = new("pillar", "Pillar 1x3", "Round, tall and light.", Family::Plates, 3, WHITE).solid(o, ivec3(0, 2, 0), 0, 0.7);
            p.look(0, Prim::Disc(0.42, 3.0), Vec3::Y, Tint::Main).turned(Quat::from_rotation_z(FRAC_PI_2))
                .look(0, Prim::Disc(0.49, 0.3), vec3(0.0, -0.35, 0.0), Tint::Shade).turned(Quat::from_rotation_z(FRAC_PI_2))
                .look(0, Prim::Disc(0.49, 0.3), vec3(0.0, 2.35, 0.0), Tint::Shade).turned(Quat::from_rotation_z(FRAC_PI_2))
        },
        // ---------------------------------------------------------------- wheels
        wheel("roller", "Roller", "Tiny. Rolls under low things and steadies long noses.", 1, Wheel { r: 0.5, w: 1, grip: 1.0, heft: 1.0, tread: 0 }, GREY),
        wheel("wheel_s", "Small Wheel", "Low and nippy. Stopped by a step taller than its hub.", 0, Wheel { r: 1.0, w: 1, grip: 1.3, heft: 0.7, tread: 0 }, WHITE),
        wheel("wheel_m", "Medium Wheel", "The everyday wheel.", 0, Wheel { r: 1.5, w: 1, grip: 1.35, heft: 0.6, tread: 14 }, RED),
        wheel("wheel_mw", "Medium Wide", "Twice as wide: harder to tip.", 3, Wheel { r: 1.5, w: 2, grip: 1.45, heft: 0.55, tread: 14 }, YELLOW),
        wheel("wheel_l", "Large Wheel", "Climbs steps a small wheel only bumps. Needs a strong motor.", 5, Wheel { r: 2.5, w: 1, grip: 1.4, heft: 0.45, tread: 20 }, BLUE),
        wheel("wheel_lw", "Large Wide", "The off-roader.", 10, Wheel { r: 2.5, w: 2, grip: 1.5, heft: 0.4, tread: 20 }, YELLOW),
        wheel("wheel_xl", "Monster Wheel", "Rolls over whole gaps. Gear your motor down first.", 20, Wheel { r: 3.5, w: 2, grip: 1.5, heft: 0.3, tread: 24 }, GREEN),
        wheel("spiked", "Spiked Wheel", "Bites into slippery slopes.", 13, Wheel { r: 1.5, w: 1, grip: 3.2, heft: 0.8, tread: 9 }, GREY),
        wheel("spiked_l", "Large Spiked", "Bites, but bigger.", 26, Wheel { r: 2.5, w: 1, grip: 3.2, heft: 0.6, tread: 14 }, GREY),
        wheel("slick", "Racing Slick", "Light and fast on a clean floor.", 16, Wheel { r: 1.5, w: 2, grip: 1.8, heft: 0.35, tread: 0 }, ORANGE),
        tread("tread6", "Short Track", 6, 420.0, 11),
        tread("tread10", "Long Track", 10, 640.0, 21),
        {
            let p = new("caster", "Ball Caster", "Slides every way. Lets a machine turn on the spot.", Family::Wheels, 4, GREY).cell(o, 0).socket(o, &[IVec3::Y, IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z], 0);
            p.hit(0, Solid::Ball(0.5), Vec3::ZERO, 1.0).grip(0.04).look(0, Prim::Ball(0.5), Vec3::ZERO, Tint::Metal).look(0, Prim::Block(vec3(0.96, 0.4, 0.96)), vec3(0.0, 0.3, 0.0), Tint::Main).weighs(0.4)
        },
        {
            let mut p = new("ski", "Ski", "Glides over cracks that swallow wheels.", Family::Wheels, 7, PURPLE);
            for x in 0..5 {
                p = p.cell(ivec3(x, 0, 0), 0);
                if x < 4 { p = p.socket(ivec3(x, 0, 0), &[IVec3::Y, IVec3::Z, IVec3::NEG_Z], 0); }
            }
            p.hit(0, Solid::Block(vec3(4.0, 0.5, 0.96)), vec3(1.5, -0.25, 0.0), 0.8).grip(0.05)
                .hit(0, Solid::Ball(0.45), vec3(3.9, 0.0, 0.0), 0.3).grip(0.05)
                .look(0, Prim::Block(vec3(4.0, 0.3, 0.96)), vec3(1.5, -0.33, 0.0), Tint::Main)
                .look(0, Prim::Block(vec3(1.2, 0.3, 0.96)), vec3(3.85, 0.02, 0.0), Tint::Main).turned(Quat::from_rotation_z(0.62))
                .look(0, Prim::Block(vec3(3.6, 0.6, 0.5)), vec3(1.5, 0.12, 0.0), Tint::Shade)
                .weighs(0.2)
        },
        // ---------------------------------------------------------------- gears
        rod("rod1", "Axle 1", 1, 2),
        rod("rod2", "Axle 2", 2, 2),
        rod("rod3", "Axle 3", 3, 5),
        rod("rod4", "Axle 4", 4, 5),
        rod("rod6", "Axle 6", 6, 9),
        new("hub", "Wheel Hub", "A free-spinning stub: a motor's unpowered partner. Hang a wheel or gear on it.", Family::Drive, 0, GREY)
            .solid(o, o, 0, 0.7).face(o, IVec3::X, Some(1))
            .joint(0, 1, vec3(0.5, 0.0, 0.0), Vec3::X, J::Spin { drag: 0.6 })
            .look(0, Prim::Block(vec3(0.84, 0.98, 0.98)), vec3(-0.07, 0.0, 0.0), Tint::Main)
            .look(0, Prim::Disc(0.36, 0.2), vec3(0.38, 0.0, 0.0), Tint::Dark)
            .stub(1, Vec3::ZERO, Vec3::X)
            .weighs(0.25),
        new("bearing", "Axle Block", "A free shaft runs right through it. Hold it by its sides; put wheels or gears on either end.", Family::Drive, 2, GREY)
            .solid(o, o, 0, 0.7).face(o, IVec3::X, Some(1)).face(o, IVec3::NEG_X, Some(1))
            .joint(0, 1, Vec3::ZERO, Vec3::X, J::Spin { drag: 0.6 })
            .look(0, Prim::Block(vec3(0.84, 0.98, 0.98)), Vec3::ZERO, Tint::Main)
            .look(0, Prim::Disc(0.36, 0.9), Vec3::ZERO, Tint::Dark)
            .look(1, Prim::Disc(0.2, 1.02), Vec3::ZERO, Tint::Metal)
            .weighs(0.25),
        gear("gear8", "Gear 8", 8, 6, GREY),
        gear("gear24", "Gear 24", 24, 6, YELLOW),
        gear("gear40", "Gear 40", 40, 14, RED),
        pulley("pulley_s", "Small Pulley", 0.5, 9),
        pulley("pulley_l", "Large Pulley", 1.5, 9),
        {
            let mut p = new("corner_box", "Corner Gearbox", "Turns a shaft's spin round a right angle.", Family::Drive, 15, TEAL)
                .solid(o, o, 0, 1.0).face(o, IVec3::X, Some(1)).face(o, IVec3::Z, Some(2))
                .joint(0, 1, Vec3::ZERO, Vec3::X, J::Spin { drag: 0.8 }).joint(0, 2, Vec3::ZERO, Vec3::Z, J::Spin { drag: 0.8 })
                .look(0, Prim::Block(vec3(0.84, 0.98, 0.84)), vec3(-0.07, 0.0, -0.07), Tint::Main).stub(1, Vec3::ZERO, Vec3::X).stub(2, Vec3::ZERO, Vec3::Z).weighs(0.35);
            p.gearing.push(Gearing(&[(0, 1.0), (1, -1.0)]));
            p.symmetric = 1;
            p
        },
        {
            let mut p = new("worm", "Worm Gearbox", "Eight turns in, one turn out: huge force, and nothing can push it back.", Family::Drive, 18, PURPLE)
                .solid(ivec3(0, 0, 0), ivec3(1, 0, 0), 0, 1.0).face(o, IVec3::NEG_X, Some(1)).face(IVec3::X, IVec3::Z, Some(2)).face(IVec3::X, IVec3::NEG_Z, Some(2))
                .joint(0, 1, Vec3::ZERO, Vec3::NEG_X, J::Spin { drag: 40.0 }).joint(0, 2, Vec3::X, Vec3::Z, J::Spin { drag: 0.5 })
                .look(0, Prim::Block(vec3(1.84, 0.98, 0.84)), vec3(0.58, 0.0, 0.0), Tint::Main).stub(1, Vec3::ZERO, Vec3::NEG_X).stub(2, Vec3::X, Vec3::Z).stub(2, Vec3::X, Vec3::NEG_Z).weighs(0.4);
            p.gearing.push(Gearing(&[(0, 1.0), (1, -8.0)]));
            p
        },
        {
            let mut p = new("diff", "Differential", "One shaft drives two wheels and lets them turn at different speeds round a bend.", Family::Drive, 22, ORANGE)
                .solid(o, o, 0, 1.0).face(o, IVec3::NEG_X, Some(1)).face(o, IVec3::Z, Some(2)).face(o, IVec3::NEG_Z, Some(3))
                .joint(0, 1, Vec3::ZERO, Vec3::X, J::Spin { drag: 0.8 }).joint(0, 2, Vec3::ZERO, Vec3::Z, J::Spin { drag: 0.8 }).joint(0, 3, Vec3::ZERO, Vec3::Z, J::Spin { drag: 0.8 })
                .look(0, Prim::Block(vec3(0.84, 0.98, 0.7)), vec3(0.07, 0.0, 0.0), Tint::Main).look(0, Prim::Ball(0.45), Vec3::ZERO, Tint::Dark)
                .stub(1, Vec3::ZERO, Vec3::NEG_X).stub(2, Vec3::ZERO, Vec3::Z).stub(3, Vec3::ZERO, Vec3::NEG_Z).weighs(0.35);
            p.gearing.push(Gearing(&[(0, 2.0), (1, -1.0), (2, -1.0)]));
            p
        },
        {
            let mut p = new("flywheel", "Flywheel", "Heavy disc. Slow to start, hard to stop.", Family::Drive, 28, DARK);
            for y in -1..=1 { for z in -1..=1 { p = p.cell(ivec3(0, y, z), 0); } }
            p.socket(o, &[IVec3::X, IVec3::NEG_X], 0).hit(0, Solid::Disc(1.45, 0.8), Vec3::ZERO, 1.0).grip(0.3)
                .look(0, Prim::Disc(1.45, 0.8), Vec3::ZERO, Tint::Main).look(0, Prim::Disc(1.1, 0.86), Vec3::ZERO, Tint::Metal).look(0, Prim::Disc(0.26, 0.98), Vec3::ZERO, Tint::Dark).weighs(1.6)
        },
        // ---------------------------------------------------------------- motors
        motor("motor", "Motor", "Spins whatever is on its shaft. Wire it to the receiver.", 0, GREY, 2, 1, D::Motor { torque: 420.0, speed: 12.0 }),
        motor("motor_fast", "Fast Motor", "Quick but weak. Gear it down for strength.", 8, ORANGE, 2, 1, D::Motor { torque: 190.0, speed: 28.0 }),
        motor("motor_big", "Big Motor", "Slow, heavy and very strong.", 12, BLUE, 3, 2, D::Motor { torque: 1500.0, speed: 8.0 }),
        motor("servo", "Servo", "Holds an angle instead of spinning. Made for steering.", 4, RED, 1, 1, D::Servo { torque: 900.0, range: 0.6, speed: 4.0 }),
        elbow("servo_arm", "Servo Hinge", "A hinge with muscles. Ramps, arms, legs, necks.", Family::Motors, 7, RED, Vec3::Z, J::Swing { min: -2.1, max: 2.1 }).device(D::Servo { torque: 2600.0, range: 1.05, speed: 1.6 }),
        piston("piston2", "Short Piston", "Pushes out two studs and holds.", 10, 3, 2.0, 1400.0, 4.0, false),
        piston("piston4", "Long Piston", "Pushes out four studs and holds.", 19, 5, 4.0, 1100.0, 5.0, false),
        piston("kicker", "Kicker", "Snaps out hard. Makes things jump.", 24, 2, 1.4, 6000.0, 60.0, true),
        gadget("winch", "Winch", "Reels in the rope tied to its front.", Family::Ropes, 13, TEAL)
            .look(0, Prim::Pulley(0.42, 0.7), vec3(0.2, 0.0, 0.0), Tint::Dark).turned(Quat::from_rotation_y(FRAC_PI_2)).device(D::Winch { force: 1500.0, speed: 6.0 }),
        gadget("fan", "Fan", "Blows air backwards, so it pushes forwards. Works anywhere.", Family::Motors, 17, WHITE)
            .look(0, Prim::Disc(0.48, 0.2), vec3(0.36, 0.0, 0.0), Tint::Dark).look(0, Prim::Block(vec3(0.08, 0.9, 0.2)), vec3(0.48, 0.0, 0.0), Tint::Shade).look(0, Prim::Block(vec3(0.08, 0.2, 0.9)), vec3(0.48, 0.0, 0.0), Tint::Shade)
            .device(D::Fan { force: 170.0, water: false }),
        gadget("propeller", "Propeller", "Strong in water, useless out of it.", Family::Motors, 22, BLUE)
            .look(0, Prim::Cone(0.25, 0.5), vec3(0.4, 0.0, 0.0), Tint::Metal).look(0, Prim::Block(vec3(0.08, 0.95, 0.26)), vec3(0.42, 0.0, 0.0), Tint::Shade).look(0, Prim::Block(vec3(0.08, 0.26, 0.95)), vec3(0.42, 0.0, 0.0), Tint::Shade)
            .device(D::Fan { force: 420.0, water: true }),
        gadget("rocket", "Rocket", "Two seconds of enormous push. One use.", Family::Motors, 25, RED)
            .look(0, Prim::Disc(0.4, 0.9), vec3(0.0, 0.0, 0.0), Tint::Metal).look(0, Prim::Cone(0.4, 0.5), vec3(0.45, 0.0, 0.0), Tint::Main).look(0, Prim::Disc(0.3, 0.2), vec3(-0.5, 0.0, 0.0), Tint::Glow(0xffa040))
            .device(D::Rocket { force: 1100.0, burn: 2.0 }),
        new("gyro", "Gyro", "A spinning top that fights tipping over. Needs no wire.", Family::Motors, 27, PURPLE).solid(o, o, 0, 1.0)
            .look(0, Prim::Block(vec3(0.98, 0.3, 0.98)), vec3(0.0, -0.34, 0.0), Tint::Main).look(0, Prim::Ball(0.44), vec3(0.0, 0.05, 0.0), Tint::Metal).look(0, Prim::Disc(0.49, 0.12), vec3(0.0, 0.05, 0.0), Tint::Glow(0x80c0ff)).turned(Quat::from_rotation_z(FRAC_PI_2))
            .device(D::Gyro { torque: 700.0 }).weighs(0.8),
        // ---------------------------------------------------------------- joints
        elbow("hinge", "Hinge", "Folds freely both ways.", Family::Joints, 3, GREY, Vec3::Z, J::Swing { min: -1.9, max: 1.9 }),
        elbow("ball_joint", "Ball Joint", "Bends every way. Hitch a trailer to it.", Family::Joints, 8, GREY, Vec3::Z, J::Ball),
        elbow("universal", "Universal Joint", "Bends, but still passes the spin along. For drive shafts that turn corners.", Family::Joints, 22, DARK, Vec3::X, J::Universal),
        new("turntable", "Turntable", "A big flat bearing. For crane tops and swinging bridges.", Family::Joints, 11, GREY)
            .solid(ivec3(0, -1, -1), ivec3(0, 1, 1), 0, 0.5).solid(ivec3(1, -1, -1), ivec3(1, 1, 1), 1, 0.4).without_inner()
            .joint(0, 1, vec3(0.5, 0.0, 0.0), Vec3::X, J::Spin { drag: 1.0 })
            .look(0, Prim::Block(vec3(0.94, 2.98, 2.98)), Vec3::ZERO, Tint::Main).look(1, Prim::Disc(1.48, 0.94), vec3(1.0, 0.0, 0.0), Tint::Shade).look(0, Prim::Disc(1.2, 0.3), vec3(0.5, 0.0, 0.0), Tint::Metal).weighs(0.25),
        {
            let mut p = new("slider", "Slider", "A carriage that glides along a rail.", Family::Joints, 10, GREY).solid(o, ivec3(4, 0, 0), 0, 0.7);
            for x in 0..5 { p = p.face(ivec3(x, 0, 0), IVec3::Y, None); }
            p.solid(IVec3::Y, IVec3::Y, 1, 0.7).face(IVec3::Y, IVec3::NEG_Y, None)
                .joint(0, 1, Vec3::Y, Vec3::X, J::Slide { min: 0.0, max: 4.0 })
                .look(0, Prim::Block(vec3(5.0, 0.7, 0.98)), vec3(2.0, -0.14, 0.0), Tint::Main).look(0, Prim::Block(vec3(5.0, 0.3, 0.4)), vec3(2.0, 0.35, 0.0), Tint::Metal).look(1, Prim::Block(vec3(0.98, 0.96, 0.98)), Vec3::Y, Tint::Shade).weighs(0.3)
        },
        shock("shock", "Soft Spring", "Soaks up bumps. For light machines.", 6, YELLOW, 420.0, 26.0),
        shock("shock_hard", "Stiff Spring", "For heavy machines and hard landings.", 15, RED, 1300.0, 60.0),
        // ---------------------------------------------------------------- ropes and grip
        {
            let mut p = gadget("eye", "Rope Eye", "Tie ropes and bungees here with the rope tool.", Family::Ropes, 9, GREY).look(0, Prim::Ball(0.26), vec3(0.38, 0.0, 0.0), Tint::Metal);
            p.tie = Some(vec3(0.5, 0.0, 0.0));
            p
        },
        gadget("magnet", "Magnet", "Pulls itself onto steel while powered.", Family::Ropes, 19, RED).look(0, Prim::Block(vec3(0.3, 0.3, 0.98)), vec3(0.4, 0.34, 0.0), Tint::Metal).look(0, Prim::Block(vec3(0.3, 0.3, 0.98)), vec3(0.4, -0.34, 0.0), Tint::Metal).device(D::Magnet { force: 1300.0, reach: 3.0 }),
        gadget("sticky", "Sucker", "Grips any surface it touches while powered.", Family::Ropes, 21, GREEN).look(0, Prim::Disc(0.46, 0.2), vec3(0.4, 0.0, 0.0), Tint::Tyre).device(D::Sticky { force: 900.0 }),
        {
            let mut p = new("grapple", "Grapple", "Fires a hook. Hold to reel yourself in, reverse to let go.", Family::Ropes, 29, ORANGE).solid(o, IVec3::X, 0, 0.8).face(IVec3::X, IVec3::X, None)
                .look(0, Prim::Block(vec3(1.5, 0.98, 0.98)), vec3(0.25, 0.0, 0.0), Tint::Main).look(0, Prim::Disc(0.4, 0.6), vec3(1.2, 0.0, 0.0), Tint::Dark).look(0, Prim::Cone(0.25, 0.5), vec3(1.4, 0.0, 0.0), Tint::Metal)
                .device(D::Grapple { reach: 40.0, force: 1900.0, speed: 7.0 }).weighs(0.35);
            p.tie = Some(vec3(1.5, 0.0, 0.0));
            p
        },
        // ---------------------------------------------------------------- control
        new("receiver", "Receiver", "The brain. Drag wires from it to everything that should obey you. This is what must reach the flag.", Family::Control, 0, DARK)
            .solid(o, ivec3(1, 0, 1), 0, 1.0)
            .look(0, Prim::Block(vec3(1.98, 0.98, 1.98)), vec3(0.5, 0.0, 0.5), Tint::Main).look(0, Prim::Block(vec3(1.3, 0.1, 0.5)), vec3(0.5, 0.49, 0.15), Tint::Glow(0x4cff8a)).look(0, Prim::Disc(0.06, 1.2), vec3(-0.2, 1.0, 1.1), Tint::Metal).turned(Quat::from_rotation_z(FRAC_PI_2))
            .device(D::Receiver).weighs(0.4),
        new("battery", "Battery", "Everything powered gets up to half as strong again. Many motors need one just to keep up.", Family::Control, 5, GREEN).solid(o, ivec3(1, 0, 0), 0, 1.0)
            .look(0, Prim::Block(vec3(1.98, 0.98, 0.98)), vec3(0.5, 0.0, 0.0), Tint::Main).look(0, Prim::Block(vec3(0.4, 0.12, 0.6)), vec3(0.0, 0.5, 0.0), Tint::Metal).look(0, Prim::Block(vec3(0.4, 0.12, 0.6)), vec3(1.0, 0.5, 0.0), Tint::Glow(0xffe060))
            .device(D::Battery { power: 6.0 }).weighs(0.7),
        gadget("bumper", "Bumper Switch", "On while its front touches something.", Family::Control, 14, YELLOW).look(0, Prim::Block(vec3(0.16, 0.8, 0.8)), vec3(0.42, 0.0, 0.0), Tint::Glow(0xff5040)).device(D::Bumper),
        gadget("sensor", "Distance Eye", "On while something is close in front.", Family::Control, 20, WHITE).look(0, Prim::Disc(0.2, 0.3), vec3(0.36, 0.0, 0.22), Tint::Glow(0x60d0ff)).look(0, Prim::Disc(0.2, 0.3), vec3(0.36, 0.0, -0.22), Tint::Dark).device(D::Eye { reach: 20.0 }),
        chip("tilt", "Tilt Sensor", "Tells how far the nose points up or down.", 23, 0xc080ff, D::Tilt),
        chip("timer", "Timer", "On, off, on, off. Set how fast.", 24, 0xffffff, D::Timer),
        chip("gate_and", "AND Gate", "On only when every wire into it is on.", 26, 0x60ff60, D::And),
        chip("gate_or", "OR Gate", "On when any wire into it is on.", 26, 0x6090ff, D::Or),
        chip("gate_not", "NOT Gate", "On when its wire is off.", 26, 0xff6060, D::Not),
        // ---------------------------------------------------------------- weight and air
        new("weight", "Counterweight", "Heavy. Puts the balance where you want it.", Family::Weights, 1, DARK).solid(o, o, 0, 1.0).look(0, Prim::Block(Vec3::splat(0.98)), Vec3::ZERO, Tint::Main).look(0, Prim::Disc(0.34, 1.02), Vec3::ZERO, Tint::Metal).turned(Quat::from_rotation_y(FRAC_PI_2)).weighs(3.0),
        new("weight_big", "Big Weight", "Very heavy.", Family::Weights, 11, DARK).solid(o, ivec3(1, 0, 1), 0, 1.0).look(0, Prim::Block(vec3(1.98, 0.98, 1.98)), vec3(0.5, 0.0, 0.5), Tint::Main).look(0, Prim::Disc(0.7, 1.03), vec3(0.5, 0.0, 0.5), Tint::Metal).turned(Quat::from_rotation_z(FRAC_PI_2)).weighs(3.0),
        {
            let mut p = new("balloon", "Balloon", "Pulls upwards. Enough of them and you float.", Family::Weights, 30, RED).cell(o, 0).socket(o, &[IVec3::NEG_Y], 0);
            for y in 1..=3 { for x in -1..=1 { for z in -1..=1 { p = p.cell(ivec3(x, y, z), 0); } } }
            p.lift = 150.0;
            p.hit(0, Solid::Ball(1.45), vec3(0.0, 2.0, 0.0), 1.0).grip(0.6).look(0, Prim::Ball(1.45), vec3(0.0, 2.0, 0.0), Tint::Main).look(0, Prim::Disc(0.05, 1.2), vec3(0.0, 0.1, 0.0), Tint::Dark).turned(Quat::from_rotation_z(FRAC_PI_2)).weighs(0.02)
        },
        new("float", "Float", "Full of air. Keeps a machine on top of the water.", Family::Weights, 21, ORANGE).solid(o, ivec3(3, 0, 1), 0, 1.0)
            .look(0, Prim::Block(vec3(3.98, 0.98, 1.98)), vec3(1.5, 0.0, 0.5), Tint::Main).look(0, Prim::Block(vec3(0.3, 1.02, 2.02)), vec3(0.5, 0.0, 0.5), Tint::Dark).look(0, Prim::Block(vec3(0.3, 1.02, 2.02)), vec3(2.5, 0.0, 0.5), Tint::Dark).weighs(0.04),
        {
            let mut p = new("wing", "Wing", "Catches air. Glide off a ledge, or press down at speed.", Family::Weights, 25, WHITE).solid(o, ivec3(1, 0, 5), 0, 1.0);
            p.sail = 12.0;
            p.look(0, Prim::Block(vec3(1.96, 0.3, 5.96)), vec3(0.5, 0.0, 2.5), Tint::Main).look(0, Prim::Block(vec3(0.5, 0.5, 5.9)), vec3(0.95, 0.0, 2.5), Tint::Shade).weighs(0.05)
        },
        // ---------------------------------------------------------------- show
        show("driver", "Driver", "Trusts you completely.", 1, YELLOW).cell(IVec3::Y, 0).look(0, Prim::Block(vec3(0.6, 0.7, 0.8)), vec3(0.0, -0.15, 0.0), Tint::Shade).look(0, Prim::Disc(0.32, 0.6), vec3(0.0, 0.5, 0.0), Tint::Hex(0xf6c840)).turned(Quat::from_rotation_z(FRAC_PI_2)).look(0, Prim::Ball(0.36), vec3(0.0, 0.74, 0.0), Tint::Main).look(0, Prim::Block(vec3(0.06, 0.08, 0.4)), vec3(0.32, 0.55, 0.0), Tint::Dark),
        gadget("headlight", "Headlight", "Light the way. Wire it to a button.", Family::Show, 5, WHITE).look(0, Prim::Disc(0.36, 0.2), vec3(0.34, 0.0, 0.0), Tint::Glow(0xfff0c0)).device(D::Light),
        gadget("horn", "Horn", "Beep.", Family::Show, 3, YELLOW).look(0, Prim::Cone(0.4, 0.6), vec3(0.5, 0.0, 0.0), Tint::Metal).turned(Quat::from_rotation_y(std::f32::consts::PI)).device(D::Horn),
        show("flag", "Flag", "Fly your colour.", 2, RED).cell(IVec3::Y, 0).look(0, Prim::Disc(0.07, 2.4), vec3(0.0, 0.7, 0.0), Tint::Metal).turned(Quat::from_rotation_z(FRAC_PI_2)).look(0, Prim::Block(vec3(1.1, 0.7, 0.06)), vec3(-0.58, 1.5, 0.0), Tint::Main),
        show("eyes", "Googly Eyes", "Every machine is better with eyes.", 4, WHITE).look(0, Prim::Block(vec3(0.9, 0.3, 0.98)), vec3(0.0, -0.35, 0.0), Tint::Shade).look(0, Prim::Ball(0.3), vec3(0.05, 0.05, 0.25), Tint::Hex(0xffffff)).look(0, Prim::Ball(0.3), vec3(0.05, 0.05, -0.25), Tint::Hex(0xffffff)).look(0, Prim::Ball(0.14), vec3(0.27, 0.1, 0.22), Tint::Hex(0x101010)).look(0, Prim::Ball(0.14), vec3(0.27, 0.1, -0.22), Tint::Hex(0x101010)),
        show("antenna", "Antenna", "Better reception. Probably.", 6, RED).cell(IVec3::Y, 0).look(0, Prim::Disc(0.05, 2.2), vec3(0.0, 0.6, 0.0), Tint::Metal).turned(Quat::from_rotation_z(FRAC_PI_2)).look(0, Prim::Ball(0.18), vec3(0.0, 1.7, 0.0), Tint::Main),
        show("beacon", "Beacon", "Flashes when wired.", 8, ORANGE).look(0, Prim::Block(vec3(0.7, 0.3, 0.7)), vec3(0.0, -0.35, 0.0), Tint::Dark).look(0, Prim::Disc(0.3, 0.5), vec3(0.0, 0.05, 0.0), Tint::Glow(0xffa020)).turned(Quat::from_rotation_z(FRAC_PI_2)).device(D::Light),
        show("exhaust", "Exhaust", "Electric motors do not need one. Still.", 12, GREY).look(0, Prim::Disc(0.24, 1.1), vec3(0.0, 0.0, 0.0), Tint::Metal).turned(Quat::from_rotation_z(FRAC_PI_2)).look(0, Prim::Disc(0.3, 0.2), vec3(0.0, 0.5, 0.0), Tint::Dark).turned(Quat::from_rotation_z(FRAC_PI_2)),
        show("crown", "Crown", "For the finest machines only.", 35, YELLOW).look(0, Prim::Disc(0.42, 0.4), vec3(0.0, -0.3, 0.0), Tint::Main).turned(Quat::from_rotation_z(FRAC_PI_2)).look(0, Prim::Cone(0.16, 0.6), vec3(0.3, 0.1, 0.0), Tint::Main).turned(Quat::from_rotation_z(FRAC_PI_2)).look(0, Prim::Cone(0.16, 0.6), vec3(-0.3, 0.1, 0.0), Tint::Main).turned(Quat::from_rotation_z(FRAC_PI_2)).look(0, Prim::Cone(0.16, 0.6), vec3(0.0, 0.1, 0.3), Tint::Main).turned(Quat::from_rotation_z(FRAC_PI_2)).look(0, Prim::Cone(0.16, 0.6), vec3(0.0, 0.1, -0.3), Tint::Main).turned(Quat::from_rotation_z(FRAC_PI_2)),
    ];
    parts.iter_mut().find(|p| p.id == "winch").unwrap().tie = Some(vec3(0.5, 0.0, 0.0));
    let spoiler = {
        let mut p = show("spoiler", "Spoiler", "Presses the wheels down at speed, for grip in fast bends.", 16, RED);
        for z in 1..4 { p = p.cell(ivec3(0, 0, z), 0); }
        for z in 1..4 { p = p.socket(ivec3(0, 0, z), &[IVec3::NEG_Y], 0); }
        (p.sail, p.pitch) = (6.0, 0.2);
        p.look(0, Prim::Block(vec3(0.9, 0.16, 3.96)), vec3(-0.1, 0.35, 1.5), Tint::Main).turned(Quat::from_rotation_z(-0.2)).look(0, Prim::Block(vec3(0.5, 0.8, 0.2)), vec3(0.0, -0.1, 0.0), Tint::Dark).look(0, Prim::Block(vec3(0.5, 0.8, 0.2)), vec3(0.0, -0.1, 3.0), Tint::Dark)
    };
    parts.push(spoiler);
    parts.extend(extra::make());
    parts.extend(odd::make());
    parts.extend(battle::make());
    // A face against another stud of the same part is no face.
    parts = parts.into_iter().map(PartDef::without_inner).collect();
    // What is known to be hard or heavy fights that way too.
    for p in &mut parts {
        match p.id {
            "receiver" => p.tough = 4.0,
            "spiked" | "spiked_l" | "spiked_xl" => (p.bite, p.cut) = (1.8, 0.5),
            "steel_wheel" | "anvil" | "bowling_ball" | "bullbar" => (p.bite, p.tough) = (1.6, 2.0),
            "motor" | "motor_big" | "motor_fast" | "motor_race" | "motor_huge" | "tread6" | "tread10" | "tread14" => p.tough = 1.8,
            _ => {}
        }
    }
    parts
}

impl PartDef {
    /// Removes sockets that face another cell of the same part.
    fn without_inner(mut self) -> Self {
        let cells: Vec<IVec3> = self.cells.iter().map(|c| c.at).collect();
        self.sockets.retain(|s| !cells.contains(&(s.cell + s.dir)));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_box_is_full_and_every_part_is_well_formed() {
        assert!(all().len() >= 90, "{} parts", all().len());
        let mut ids = HashSet::new();
        for p in all() {
            assert!(ids.insert(p.id), "two parts called {}", p.id);
            let cells: HashSet<_> = p.cells.iter().map(|c| c.at).collect();
            assert_eq!(cells.len(), p.cells.len(), "{} fills a cell twice", p.id);
            assert!(!p.sockets.is_empty() && !p.collide.is_empty() && !p.looks.is_empty(), "{}", p.id);
            for s in &p.sockets {
                assert!(cells.contains(&s.cell), "{}: socket on an empty cell", p.id);
                assert!(s.node < p.nodes);
            }
            for j in &p.joints {
                assert!(j.a < p.nodes && j.b < p.nodes && j.a != j.b);
            }
            if p.nodes > 1 {
                assert_eq!(p.joints.len(), p.nodes as usize - 1, "{}: every half hangs on a joint", p.id);
            }
            for f in Family::ALL {
                assert!(all().iter().any(|p| p.family == f));
            }
        }
    }

    #[test]
    fn every_pair_of_gears_can_mesh_on_whole_studs() {
        let radii: Vec<f32> = all().iter().filter_map(|p| match p.rim { Some(Rim::Gear(r)) => Some(r), _ => None }).collect();
        for a in &radii {
            for b in &radii {
                assert_eq!((a + b).fract(), 0.0);
            }
        }
    }
}
