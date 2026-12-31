//! What a part is: the cells it fills, the faces that connect, how its halves move, what it
//! does when powered, how it collides and what it looks like. All data; see [`crate::catalog`].

use glam::{IVec3, Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Which drawer of the workbench a part lives in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Beams,
    Plates,
    Wheels,
    Drive,
    Motors,
    Joints,
    Ropes,
    Control,
    Weights,
    Show,
    Weapons,
    Armour,
}

impl Family {
    pub const ALL: [Family; 12] = [
        Family::Beams, Family::Plates, Family::Wheels, Family::Drive, Family::Motors, Family::Joints, Family::Ropes, Family::Control, Family::Weights, Family::Show, Family::Weapons, Family::Armour,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Family::Beams => "Beams",
            Family::Plates => "Bricks",
            Family::Wheels => "Wheels",
            Family::Drive => "Gears",
            Family::Motors => "Motors",
            Family::Joints => "Joints",
            Family::Ropes => "Ropes & Grip",
            Family::Control => "Control",
            Family::Weights => "Weight & Air",
            Family::Show => "Show",
            Family::Weapons => "Weapons",
            Family::Armour => "Armour",
        }
    }
}

/// What a structural part or wheel is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Material {
    #[default]
    Plastic,
    Wood,
    Steel,
    Rubber,
    Foam,
    Glide,
}

/// The numbers physics uses.
#[derive(Clone, Copy, Debug)]
pub struct Stuff {
    /// Mass of one full stud cube. (Water is [`crate::sim::WATER`].)
    pub density: f32,
    pub friction: f32,
    pub bounce: f32,
}

impl Material {
    pub const ALL: [Material; 6] = [Material::Plastic, Material::Wood, Material::Steel, Material::Rubber, Material::Foam, Material::Glide];

    pub fn stuff(self) -> Stuff {
        let s = |density, friction, bounce| Stuff { density, friction, bounce };
        match self {
            Material::Plastic => s(0.25, 0.6, 0.15),
            Material::Wood => s(0.18, 0.75, 0.1),
            Material::Steel => s(1.0, 0.5, 0.05),
            Material::Rubber => s(0.35, 1.4, 0.45),
            Material::Foam => s(0.05, 0.9, 0.25),
            Material::Glide => s(0.22, 0.12, 0.05),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Material::Plastic => "Plastic",
            Material::Wood => "Wood",
            Material::Steel => "Steel",
            Material::Rubber => "Rubber",
            Material::Foam => "Foam",
            Material::Glide => "Glide",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Material::Plastic => "The all-rounder.",
            Material::Wood => "Lighter than plastic, a bit more grip.",
            Material::Steel => "Four times the weight. Good ballast. Magnets love it.",
            Material::Rubber => "Grips and bounces.",
            Material::Foam => "Almost weightless. Floats.",
            Material::Glide => "Slides over anything.",
        }
    }
}

/// Which half of a part something belongs to. 0 is always the body.
pub type Node = u8;

#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub at: IVec3,
    /// The half that fills it.
    pub node: Node,
}

/// A face that locks to whatever solid face touches it.
#[derive(Clone, Copy, Debug)]
pub struct Socket {
    pub cell: IVec3,
    pub dir: IVec3,
    pub node: Node,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JointKind {
    /// Turns freely about the axis.
    Spin { drag: f32 },
    /// Turns about the axis between two angles (radians).
    Swing { min: f32, max: f32 },
    /// Slides along the axis between two distances (studs).
    Slide { min: f32, max: f32 },
    /// Slides on a spring.
    Shock { min: f32, max: f32, stiffness: f32, damping: f32 },
    /// Turns every way.
    Ball,
    /// Bends every way but passes the turning on, like a drive shaft's elbow.
    Universal,
    /// Holds fast, until its part lets go.
    Clasp,
}

#[derive(Clone, Copy, Debug)]
pub struct JointDef {
    pub a: Node,
    pub b: Node,
    pub at: Vec3,
    pub axis: Vec3,
    pub kind: JointKind,
}

/// Inside gearing: `sum(factor * turning speed)` of these joints (by index) is held at zero.
#[derive(Clone, Copy, Debug)]
pub struct Gearing(pub &'static [(usize, f32)]);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Solid {
    /// Full size; edges are softened a little.
    Block(Vec3),
    /// A cylinder along local x: radius, width.
    Disc(f32, f32),
    Ball(f32),
    /// A right-angle ramp filling the box: full height at -x, nothing at +x.
    Ramp(Vec3),
}

#[derive(Clone, Copy, Debug)]
pub struct Collide {
    pub node: Node,
    pub solid: Solid,
    pub at: Vec3,
    /// Replaces the material's friction (tyres, casters).
    pub friction: Option<f32>,
    /// Weight compared with a solid block of the material.
    pub heft: f32,
}

/// What powering a part does. Input runs from -1 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Device {
    /// Turns joint 0. Torque falls away as it nears top speed (radians a second).
    Motor { torque: f32, speed: f32 },
    /// Holds joint 0 at an angle; full input is `range` radians (tunable).
    Servo { torque: f32, range: f32, speed: f32 },
    /// Pushes joint 0 out: -1..1 maps to its whole travel, or 0..1 if it `kicks`.
    Piston { force: f32, travel: f32, speed: f32, kicks: bool },
    /// Reels the rope tied to it.
    Winch { force: f32, speed: f32 },
    /// Pushes along local +x.
    Fan { force: f32, water: bool },
    /// Fan that burns once for some seconds.
    Rocket { force: f32, burn: f32 },
    /// Belt that drives whatever it touches (studs a second).
    Tread { force: f32, speed: f32 },
    /// Pulls towards steel within reach of the +x face.
    Magnet { force: f32, reach: f32 },
    /// Grips any surface its +x face touches.
    Sticky { force: f32 },
    /// Fires a hook along +x; hold to reel in, reverse to let go.
    Grapple { reach: f32, force: f32, speed: f32 },
    /// Resists tipping, always on.
    Gyro { torque: f32 },
    /// Pushes off whatever is in front of the +x face; hardest when close.
    Repel { force: f32, reach: f32 },
    /// A heavy wheel inside: turning it one way tips the machine the other. Nose up is positive.
    Flywheel { torque: f32 },
    /// Pulls upwards.
    Lifter { force: f32 },
    /// Lets go of joint 0, once and for all, throwing the halves apart.
    Popper { force: f32 },
    /// Joint 0 turns one way only.
    Ratchet { torque: f32 },
    /// Burns whatever is close in front of +x (damage a second).
    Torch { heat: f32, reach: f32 },
    /// Shoots along +x, then loads again for some seconds.
    Cannon { force: f32, reach: f32, reload: f32 },
    /// Knocks out the power of whatever it hits, for some seconds.
    Jammer { reach: f32, time: f32 },
    /// Patches up the most damaged part of its own machine (repair a second).
    Mender { rate: f32 },
    Light,
    Horn,
    /// Carries the channels; also powers three small motors.
    Receiver,
    Battery { power: f32 },
    /// Signals: 1 while the +x face touches something.
    Bumper,
    /// 1 while something is nearer than the tuned distance in front of +x.
    Eye { reach: f32 },
    /// Nose up is positive, down negative; full at 45 degrees.
    Tilt,
    /// On, off, on, off. Tuned period.
    Timer,
    /// Back and forth smoothly between -1 and 1. Tuned period.
    Wobble,
    /// Each press switches it over.
    Toggle,
    /// Each press says something between -1 and 1, and nobody knows what.
    Dice,
    /// How fast it goes along +x; full at the tuned speed.
    Speedo,
    And,
    Or,
    Not,
}

impl Device {
    /// Units of electricity at full tilt.
    pub fn draw(self) -> f32 {
        match self {
            Device::Motor { torque, speed } => (torque * speed / 4800.0).clamp(0.5, 4.0),
            Device::Servo { .. } | Device::Piston { .. } => 0.5,
            Device::Winch { .. } | Device::Tread { .. } | Device::Grapple { .. } => 1.0,
            Device::Fan { .. } | Device::Repel { .. } | Device::Lifter { .. } => 1.5,
            Device::Flywheel { .. } => 1.0,
            Device::Magnet { .. } | Device::Sticky { .. } | Device::Cannon { .. } => 0.5,
            Device::Torch { .. } | Device::Jammer { .. } => 1.0,
            Device::Mender { .. } => 2.0,
            _ => 0.0,
        }
    }

    pub fn supply(self) -> f32 {
        match self {
            Device::Receiver => 4.0,
            Device::Battery { power } => power,
            _ => 0.0,
        }
    }

    /// Takes a wire.
    pub fn has_input(self) -> bool {
        !matches!(self, Device::Receiver | Device::Battery { .. } | Device::Bumper | Device::Eye { .. } | Device::Tilt | Device::Timer | Device::Gyro { .. } | Device::Wobble | Device::Speedo | Device::Ratchet { .. })
    }

    /// Can be the start of a wire (the receiver's channels are separate).
    pub fn has_output(self) -> bool {
        matches!(self, Device::Bumper | Device::Eye { .. } | Device::Tilt | Device::Timer | Device::And | Device::Or | Device::Not | Device::Wobble | Device::Toggle | Device::Dice | Device::Speedo)
    }

    /// A number the player can set: name, lowest, highest, start.
    pub fn tuning(self) -> Option<(&'static str, f32, f32, f32)> {
        match self {
            Device::Motor { .. } | Device::Winch { .. } | Device::Tread { .. } | Device::Fan { .. } | Device::Repel { .. } | Device::Lifter { .. } | Device::Flywheel { .. } => Some(("Power", 0.1, 1.0, 1.0)),
            Device::Servo { range, .. } => Some(("Swing (degrees)", 10.0, 120.0, range.to_degrees().round())),
            Device::Eye { reach } => Some(("Sees up to (studs)", 1.0, reach, 5.0)),
            Device::Speedo => Some(("Full at (studs a second)", 5.0, 60.0, 20.0)),
            Device::Timer | Device::Wobble => Some(("Period (seconds)", 0.2, 6.0, 1.0)),
            _ => None,
        }
    }
}

/// Which colour a shape takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tint {
    /// The player's choice.
    Main,
    /// The player's choice, darker.
    Shade,
    Metal,
    Dark,
    Tyre,
    Hex(u32),
    /// Shines; brighter while powered.
    Glow(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prim {
    /// Block with softened edges.
    Block(Vec3),
    /// Along x: radius, width.
    Disc(f32, f32),
    /// Tyre along x: radius, width, tread blocks (0 = slick).
    Tyre(f32, f32, u8),
    /// Gear along x: pitch radius, width, teeth.
    Gear(f32, f32, u8),
    /// Pulley along x: radius, width.
    Pulley(f32, f32),
    /// Cone along +x: radius, length.
    Cone(f32, f32),
    Ball(f32),
    /// Tall at -x, nothing at +x.
    Ramp(Vec3),
    /// Spring along y: radius, length.
    Coil(f32, f32),
    /// Beam with pin holes along x: length.
    Holed(f32),
    /// A row of studs filling this many cells on top (x, z).
    Studs(i32, i32),
}

#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub node: Node,
    pub prim: Prim,
    pub at: Vec3,
    pub rot: Quat,
    pub tint: Tint,
}

/// Gear teeth on the outside, or a groove for a belt: about local x, centred on `at`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rim {
    Gear(f32),
    Pulley(f32),
}

#[derive(Clone, Debug)]
pub struct PartDef {
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    pub family: Family,
    pub cells: Vec<Cell>,
    pub sockets: Vec<Socket>,
    pub nodes: Node,
    pub joints: Vec<JointDef>,
    pub gearing: Vec<Gearing>,
    pub collide: Vec<Collide>,
    pub looks: Vec<Look>,
    pub device: Option<Device>,
    pub rim: Option<Rim>,
    /// Where a rope ties on.
    pub tie: Option<Vec3>,
    /// Fixed mass of a stud cube, for parts whose material is not the player's choice.
    pub density: Option<f32>,
    pub colour: [u8; 3],
    /// Story level (1-based) whose completion hands it over; 0 = from the start.
    pub unlock: u8,
    /// Constant upward push (balloons).
    pub lift: f32,
    /// Area that catches air, facing local y.
    pub sail: f32,
    /// How far the sail leans forward (radians): then speed presses it down.
    pub pitch: f32,
    /// A fin that bends as it is swung: how much it drives forwards (along local x), compared with what it pushes aside.
    pub flex: f32,
    /// Cloth: holds back movement in any direction.
    pub drag: f32,
    /// Replaces the material's bounce when above 0.
    pub bounce: f32,
    /// How much a blow from it hurts, compared with a plain brick.
    pub bite: f32,
    /// How much it hurts while sliding or spinning along something.
    pub cut: f32,
    /// How much it takes to break, compared with a plain part of its size.
    pub tough: f32,
    /// Which of its own axes it looks the same along both ways; used by the mirror tool.
    pub symmetric: usize,
    /// A bare shaft: it turns in the hole of a beam when something is on the other side.
    pub axle: bool,
}

impl PartDef {
    /// Can the player pick what it is made of?
    pub fn material_choice(&self) -> bool {
        self.density.is_none()
    }

    /// A bare shaft?
    pub fn is_axle(&self) -> bool {
        self.axle
    }

    /// Has holes from side to side (along local z) that an axle can turn in?
    pub fn is_holed(&self) -> bool {
        self.family == Family::Beams && self.nodes == 1 && self.looks.iter().any(|l| matches!(l.prim, Prim::Holed(_)))
    }
}
