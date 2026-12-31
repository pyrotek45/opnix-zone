//! The odd box: wheels that are not round, things that bounce, float, flail, burst apart and
//! gamble. All of them do something real; most of them are a bad idea at first.

use super::*;
use std::f32::consts::PI;

const PINK: [u8; 3] = [236, 120, 170];
const LIME: [u8; 3] = [140, 214, 70];
const BROWN: [u8; 3] = [124, 82, 52];
const NAVY: [u8; 3] = [44, 62, 110];
const CHEESE: [u8; 3] = [246, 200, 70];
const UP: Quat = Quat::from_xyzw(0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2);

/// A wheel with an axle hole and no opinion yet on its shape.
fn hub(id: &'static str, name: &'static str, blurb: &'static str, unlock: u8, r: f32, colour: [u8; 3]) -> PartDef {
    let reach = (r - 0.5).ceil() as i32;
    let mut p = new(id, name, blurb, Family::Wheels, unlock, colour);
    for y in -reach..=reach {
        for z in -reach..=reach {
            if vec3(0.0, (y.abs() as f32 - 0.5).max(0.0), (z.abs() as f32 - 0.5).max(0.0)).length() < r - 0.15 {
                p = p.cell(ivec3(0, y, z), 0);
            }
        }
    }
    p.socket(IVec3::ZERO, &[IVec3::NEG_X, IVec3::X], 0).look(0, Prim::Disc(0.28, 1.0), Vec3::ZERO, Tint::Metal).weighs(0.25)
}

/// Studs in a row, each one its own piece, joined by whatever `kind` says.
fn string(id: &'static str, name: &'static str, blurb: &'static str, unlock: u8, colour: [u8; 3], n: i32, thin: f32, kind: JointKind, axis: Vec3) -> PartDef {
    let mut p = new(id, name, blurb, Family::Joints, unlock, colour);
    for i in 0..n {
        let (at, node) = (ivec3(i, 0, 0), i as u8);
        p = p.solid(at, at, node, 0.6);
        if i > 0 { p = p.face(at, IVec3::NEG_X, None).joint(node - 1, node, at.as_vec3() - Vec3::X * 0.5, axis, kind); }
        if i < n - 1 { p = p.face(at, IVec3::X, None); }
        let s = 0.96 - thin * i as f32;
        p = p.look(node, Prim::Block(vec3(0.78, s, s)), at.as_vec3(), if i % 2 == 0 { Tint::Main } else { Tint::Shade });
        if i > 0 { p = p.look(node, Prim::Ball(0.3), at.as_vec3() - Vec3::X * 0.5, Tint::Metal); }
    }
    p.weighs(0.25)
}

impl PartDef {
    fn bouncy(mut self, bounce: f32) -> Self {
        self.bounce = bounce;
        self
    }
    fn catching(mut self, sail: f32, drag: f32) -> Self {
        (self.sail, self.drag) = (sail, drag);
        self
    }
}

pub fn make() -> Vec<PartDef> {
    use Device as D;
    use JointKind as J;
    let o = IVec3::ZERO;
    let i = ivec3;
    let v = vec3;
    let x = IVec3::X;
    let zero = Vec3::ZERO;
    let round = |a: f32, r: f32| v(0.0, a.cos() * r, a.sin() * r);
    vec![
        // ---------------------------------------------------------------- wheels, sort of
        hub("square_wheel", "Square Wheel", "Everyone said it could not work. It works. It is just horrible.", 4, 1.5, RED)
            .hit(0, Solid::Block(v(0.88, 2.1, 2.1)), zero, 0.6).grip(1.5).look(0, Prim::Block(v(0.86, 2.1, 2.1)), zero, Tint::Tyre).look(0, Prim::Block(v(0.94, 1.3, 1.3)), zero, Tint::Main),
        hub("egg_wheel", "Egg Wheel", "The axle is off centre, so it gallops. Pairs set half a turn apart walk.", 8, 1.5, WHITE)
            .hit(0, Solid::Disc(1.02, 0.88), v(0.0, 0.42, 0.0), 0.7).grip(1.4).look(0, Prim::Disc(1.02, 0.86), v(0.0, 0.42, 0.0), Tint::Main).look(0, Prim::Disc(0.5, 0.94), v(0.0, 0.42, 0.0), Tint::Hex(0xf5b82e)),
        (0..4).fold(hub("clover_wheel", "Clover Wheel", "Four round leaves. Each one hooks over an edge.", 21, 1.5, GREEN), |p, k| {
            let at = round(k as f32 * PI * 0.5, 0.85);
            p.hit(0, Solid::Disc(0.62, 0.88), at, 0.5).grip(1.5).look(0, Prim::Disc(0.62, 0.86), at, Tint::Main).look(0, Prim::Disc(0.3, 0.92), at, Tint::Shade)
        }).look(0, Prim::Disc(0.5, 0.9), zero, Tint::Shade),
        (0..7).fold(hub("donut_wheel", "Doughnut", "Strawberry icing, real rubber, very bouncy.", 25, 1.5, PINK).hit(0, Solid::Disc(1.45, 0.88), zero, 0.4).grip(1.5).bouncy(0.75)
            .look(0, Prim::Tyre(1.45, 0.86, 0), zero, Tint::Hex(0xc98a4b)).look(0, Prim::Disc(1.2, 0.92), zero, Tint::Main).look(0, Prim::Disc(0.42, 0.95), zero, Tint::Hex(0xc98a4b)), |p, k| {
            let a = k as f32 * PI * 2.0 / 7.0;
            p.look(0, Prim::Block(v(0.98, 0.32, 0.09)), round(a, 0.82), Tint::Hex([0xf5e04a, 0x4ab8f0, 0xffffff][k % 3])).turned(Quat::from_rotation_x(a * 2.6))
        }),
        (0..5).fold(hub("cheese_wheel", "Cheese Wheel", "A whole cheese. Foam-light, wide and grippy. Attracts mice.", 36, 2.5, CHEESE).hit(0, Solid::Disc(2.4, 0.9), zero, 0.2).grip(1.7)
            .look(0, Prim::Disc(2.4, 0.88), zero, Tint::Main), |p, k| p.look(0, Prim::Disc(0.22 + 0.08 * (k % 3) as f32, 0.92), round(k as f32 * 1.26 + 0.3, 1.1 + 0.5 * (k % 2) as f32), Tint::Shade)),
        {
            let mut p = new("bowling_ball", "Bowling Ball", "Rolls every way there is, and weighs as much as the rest of the machine.", Family::Wheels, 31, NAVY).socket(-x, &[-x], 0).socket(x, &[x], 0);
            for a in -1..=1 { for b in -1..=1 { for c in -1..=1 { p = p.cell(i(a, b, c), 0); } } }
            let mut p = p.hit(0, Solid::Ball(1.48), zero, 1.0).grip(1.1).look(0, Prim::Ball(1.48), zero, Tint::Main).look(0, Prim::Disc(0.3, 3.0), zero, Tint::Metal);
            for (y, z) in [(1.32, 0.3), (1.32, -0.3), (1.2, 0.0)] { p = p.look(0, Prim::Ball(0.16), v(if z == 0.0 { 0.75 } else { 0.3 }, y, z), Tint::Dark); }
            p.sockets.retain(|s| s.dir.x != 0);
            p.weighs(0.9)
        },
        (0..6).fold(hub("flower_wheel", "Flower Wheel", "Six soft petals. Gentle on carpets, vicious on stairs.", 52, 2.5, PURPLE), |p, k| {
            let a = k as f32 * PI / 3.0;
            p.hit(0, Solid::Disc(0.72, 0.88), round(a, 1.68), 0.3).grip(1.6).look(0, Prim::Disc(0.72, 0.84), round(a, 1.68), Tint::Main).look(0, Prim::Block(v(0.6, 1.4, 0.5)), round(a, 0.9), Tint::Shade).turned(Quat::from_rotation_x(a))
        }).hit(0, Solid::Disc(0.8, 0.88), zero, 0.4).look(0, Prim::Disc(0.8, 0.96), zero, Tint::Hex(0xf6d23c)),
        // ---------------------------------------------------------------- bouncy and slippery
        new("jelly_cube", "Jelly Cube", "Lime flavour. Whatever lands on it, or whatever it lands on, comes straight back.", Family::Plates, 12, LIME).solid(o, o, 0, 0.5).bouncy(0.97)
            .look(0, Prim::Block(Vec3::splat(0.97)), zero, Tint::Main).look(0, Prim::Ball(0.2), v(0.15, 0.1, 0.38), Tint::Hex(0xf2ffd8)).look(0, Prim::Ball(0.2), v(0.15, 0.1, -0.38), Tint::Hex(0xf2ffd8)).weighs(0.15),
        new("jelly_slab", "Jelly Slab 4x4", "A trampoline to bolt underneath.", Family::Plates, 43, PINK).solid(o, i(3, 0, 3), 0, 0.5).bouncy(1.0)
            .look(0, Prim::Block(v(3.97, 0.97, 3.97)), v(1.5, 0.0, 1.5), Tint::Main).look(0, Prim::Block(v(3.3, 1.0, 3.3)), v(1.5, 0.0, 1.5), Tint::Shade).weighs(0.12),
        {
            let mut p = new("banana", "Banana", "The slipperiest thing in the box. Sledges love it.", Family::Plates, 11, CHEESE).solid(o, i(4, 0, 0), 0, 0.0);
            p.collide.clear();
            for k in 0..5 {
                let t = (k as f32 - 2.0) / 2.0;
                let (at, turn) = (v(k as f32, t * t * 0.22 - 0.1, 0.0), Quat::from_rotation_z(t * 0.25));
                p = p.hit(0, Solid::Block(v(0.98, 0.8, 0.9)), v(k as f32, 0.0, 0.0), 0.6).grip(0.06).look(0, Prim::Disc(0.44 - t.abs() * 0.1, 1.08), at, Tint::Main).turned(turn);
            }
            p.look(0, Prim::Disc(0.14, 0.4), v(4.35, 0.22, 0.0), Tint::Hex(0x5a4a22)).look(0, Prim::Disc(0.12, 0.2), v(-0.5, 0.12, 0.0), Tint::Hex(0x5a4a22)).weighs(0.2)
        },
        new("boot", "Old Boot", "A foot, for machines that would like one. Never slips.", Family::Plates, 16, BROWN)
            .solid(o, i(1, 0, 0), 0, 0.8).solid(i(0, 1, 0), i(0, 1, 0), 0, 0.6).without_inner().grip(2.0)
            .look(0, Prim::Block(v(1.94, 0.3, 0.98)), v(0.5, -0.35, 0.0), Tint::Tyre).look(0, Prim::Block(v(1.8, 0.62, 0.86)), v(0.45, 0.05, 0.0), Tint::Main).look(0, Prim::Disc(0.44, 1.0), v(-0.02, 0.95, 0.0), Tint::Main).turned(UP).look(0, Prim::Disc(0.48, 0.2), v(-0.02, 1.36, 0.0), Tint::Shade).turned(UP)
            .look(0, Prim::Block(v(0.5, 0.06, 0.6)), v(0.55, 0.4, 0.0), Tint::Hex(0xf0e6c8)),
        new("anvil", "Anvil", "Falls faster than you do. (It does not, but it feels like it.)", Family::Weights, 37, DARK).solid(o, i(2, 0, 0), 0, 1.0).solid(i(1, 1, 0), i(1, 1, 0), 0, 0.0).without_inner()
            .look(0, Prim::Block(v(1.8, 0.4, 0.96)), v(1.0, -0.28, 0.0), Tint::Main).look(0, Prim::Block(v(1.0, 0.8, 0.7)), v(1.0, 0.3, 0.0), Tint::Shade).look(0, Prim::Block(v(2.1, 0.6, 0.98)), v(0.9, 1.15, 0.0), Tint::Main).look(0, Prim::Cone(0.36, 1.0), v(1.95, 1.18, 0.0), Tint::Metal).weighs(4.5),
        // ---------------------------------------------------------------- floppy
        string("tentacle", "Tentacle", "Five joints and no bones. Drags, wraps, slaps.", 27, PURPLE, 5, 0.11, J::Ball, Vec3::X),
        string("tail", "Lizard Tail", "Wags from side to side but holds its height.", 34, GREEN, 5, 0.12, J::Swing { min: -0.55, max: 0.55 }, Vec3::Y),
        string("spine", "Spine", "Bends up and down like a back. Long cars drape over hills with it.", 22, WHITE, 4, 0.0, J::Swing { min: -0.35, max: 0.35 }, Vec3::Z),
        string("chain3", "Chain", "Three loose links. Tows without pushing.", 14, GREY, 3, 0.2, J::Ball, Vec3::X),
        shock("pogo", "Pogo Spring", "Soft, tall and never quite still.", 29, LIME, 150.0, 1.5),
        // ---------------------------------------------------------------- it does what?
        elbow("popper", "Popper", "Wire it up. On the signal it lets go and throws its two halves apart. Once.", Family::Joints, 33, RED, Vec3::Z, J::Clasp).device(D::Popper { force: 14.0 }),
        elbow("popper_big", "Big Popper", "The same, with rather more enthusiasm.", Family::Joints, 77, ORANGE, Vec3::Z, J::Clasp).device(D::Popper { force: 60.0 }),
        motor("ratchet", "One-way Axle", "Turns forwards freely and backwards never. No wire needed. Rolls uphill and stays there.", 26, LIME, 1, 1, D::Ratchet { torque: 900.0 }),
        gadget("repel", "Repulsor", "Pushes away from whatever it faces. Point it down and hover; point it back and leave.", Family::Motors, 54, TEAL).device(D::Repel { force: 420.0, reach: 5.0 })
            .look(0, Prim::Disc(0.42, 0.3), v(0.36, 0.0, 0.0), Tint::Dark).look(0, Prim::Disc(0.3, 0.34), v(0.38, 0.0, 0.0), Tint::Glow(0x5af0ff)),
        {
            // Its front is +x like every device, so it is a tile standing on its edge.
            let mut q = new("repel_big", "Hover Plate", "Four studs of nothing at all. Point the glowing side at the ground.", Family::Motors, 71, TEAL).solid(o, i(0, 1, 1), 0, 0.6).look(0, Prim::Block(v(0.7, 1.98, 1.98)), v(-0.14, 0.5, 0.5), Tint::Main).look(0, Prim::Disc(0.8, 0.3), v(0.32, 0.5, 0.5), Tint::Glow(0x5af0ff)).device(D::Repel { force: 1500.0, reach: 7.0 }).weighs(0.3);
            q.sockets.retain(|s| s.dir != x);
            q
        },
        new("moonbox", "Moon Box", "Has some moon in it. Pulls gently upwards while it is on.", Family::Motors, 74, PURPLE).solid(o, o, 0, 0.6)
            .look(0, Prim::Block(Vec3::splat(0.96)), zero, Tint::Main).look(0, Prim::Ball(0.34), v(0.0, 0.3, 0.0), Tint::Glow(0xf4eec0)).device(D::Lifter { force: 130.0 }).weighs(0.2),
        new("reaction", "Reaction Wheel", "Spins inside its box; the machine tips the other way. Land on your wheels, whatever happened.", Family::Motors, 41, ORANGE).solid(o, i(1, 1, 0), 0, 0.8)
            .look(0, Prim::Block(v(1.98, 1.98, 0.6)), v(0.5, 0.5, 0.0), Tint::Main).look(0, Prim::Disc(0.85, 0.96), v(0.5, 0.5, 0.0), Tint::Metal).turned(Quat::from_rotation_y(FRAC_PI_2)).look(0, Prim::Disc(0.35, 1.0), v(0.5, 0.5, 0.0), Tint::Dark).turned(Quat::from_rotation_y(FRAC_PI_2)).device(D::Flywheel { torque: 1400.0 }).weighs(0.9),
        chip("wobble", "Wobbler", "Says left, right, left, right, smoothly, for ever. Give it a servo and watch it swim.", 19, 0xff7ad0, D::Wobble),
        chip("toggle", "Flip Switch", "Press once for on, once more for off.", 24, 0x9dff5a, D::Toggle),
        chip("dice", "Dice", "Each press gives a different answer. Not a good brain, but a brave one.", 47, 0xffffff, D::Dice),
        chip("speedo", "Speed Sensor", "Knows how fast it goes. Make it brake for itself.", 39, 0x5ad0ff, D::Speedo),
        // ---------------------------------------------------------------- catches the air
        {
            let mut p = new("umbrella", "Umbrella", "Slows a fall, catches a breeze, keeps the motor dry.", Family::Weights, 42, RED).cell(o, 0).socket(o, &[-IVec3::Y], 0).cell(i(0, 1, 0), 0).cell(i(0, 2, 0), 0);
            for a in -1..=1 { for b in -1..=1 { p = p.cell(i(a, 3, b), 0); } }
            p = p.hit(0, Solid::Block(v(0.5, 3.0, 0.5)), v(0.0, 1.0, 0.0), 0.3).hit(0, Solid::Block(v(2.8, 0.5, 2.8)), v(0.0, 3.0, 0.0), 0.1).look(0, Prim::Disc(0.12, 3.4), v(0.0, 1.2, 0.0), Tint::Hex(0x6a4a30)).turned(UP);
            for k in 0..8 { let a = k as f32 * PI / 4.0; p = p.look(0, Prim::Block(v(1.5, 0.1, 1.05)), v(a.cos() * 0.75, 3.02, a.sin() * 0.75), if k % 2 == 0 { Tint::Main } else { Tint::Hex(0xf4efe4) }).turned(Quat::from_rotation_y(-a) * Quat::from_rotation_z(-0.38)); }
            p.look(0, Prim::Cone(0.12, 0.4), v(0.0, 3.3, 0.0), Tint::Metal).turned(UP).catching(26.0, 0.0).weighs(0.1)
        },
        {
            let mut p = new("whale_tail", "Whale Tail", "A broad fluke. Swing it up and down under water and it drives a boat.", Family::Weights, 45, NAVY).cell(o, 0).socket(o, &[x], 0);
            for b in -2..=2 { if b != 0 { p = p.cell(i(-1, 0, b), 0); } }
            p = p.cell(-x, 0).hit(0, Solid::Block(v(1.0, 0.5, 0.6)), zero, 0.4).hit(0, Solid::Block(v(0.9, 0.3, 4.8)), v(-1.0, 0.0, 0.0), 0.3).look(0, Prim::Block(v(1.4, 0.5, 0.6)), v(-0.2, 0.0, 0.0), Tint::Main);
            for s in [-1.0, 1.0] { p = p.look(0, Prim::Block(v(0.9, 0.22, 2.5)), v(-1.0, 0.0, s * 1.2), Tint::Main).turned(Quat::from_rotation_y(s * 0.25)); }
            p.flex = 3.0;
            p.catching(12.0, 0.0).weighs(0.15)
        },
        // ---------------------------------------------------------------- because
        {
            let mut p = show("googly", "Googly Eyes", "They really roll. Machines drive better when they can see.", 2, WHITE).hit(0, Solid::Block(v(0.6, 0.4, 0.6)), zero, 0.2);
            p.nodes = 1;
            for s in [-1.0, 1.0] { p = p.look(0, Prim::Ball(0.34), v(0.0, 0.1, s * 0.3), Tint::Main).look(0, Prim::Ball(0.17), v(0.24, 0.08, s * 0.3), Tint::Dark); }
            p
        },
        show("moustache", "Moustache", "Dignity, by the stud.", 13, BROWN).look(0, Prim::Ball(0.2), v(0.3, 0.0, 0.0), Tint::Main)
            .look(0, Prim::Cone(0.2, 0.7), v(0.3, -0.02, 0.1), Tint::Main).turned(Quat::from_rotation_y(-FRAC_PI_2) * Quat::from_rotation_z(0.25)).look(0, Prim::Cone(0.2, 0.7), v(0.3, -0.02, -0.1), Tint::Main).turned(Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_z(0.25)),
        show("chicken", "Rubber Chicken", "Squeaks when wired. Bounces when dropped. Why? Yes.", 20, CHEESE).bouncy(0.9).look(0, Prim::Ball(0.38), v(-0.05, -0.1, 0.0), Tint::Main).look(0, Prim::Ball(0.23), v(0.22, 0.34, 0.0), Tint::Main).look(0, Prim::Cone(0.1, 0.24), v(0.4, 0.33, 0.0), Tint::Hex(0xf08a24))
            .look(0, Prim::Block(v(0.24, 0.16, 0.06)), v(0.2, 0.58, 0.0), Tint::Hex(0xd83a2c)).look(0, Prim::Block(v(0.3, 0.3, 0.08)), v(-0.42, 0.08, 0.0), Tint::Shade).device(D::Horn),
        show("disco", "Disco Ball", "Needs a wire and a Saturday.", 35, GREY).look(0, Prim::Ball(0.46), v(0.0, 0.05, 0.0), Tint::Metal).look(0, Prim::Disc(0.47, 0.06), v(0.0, 0.05, 0.0), Tint::Glow(0xff6ad8)).turned(UP).look(0, Prim::Disc(0.47, 0.06), v(0.0, 0.05, 0.0), Tint::Glow(0x6ad8ff)).device(D::Light),
        show("party_hat", "Party Hat", "For the machine that made it.", 80, PURPLE).look(0, Prim::Cone(0.44, 1.0), v(0.0, -0.45, 0.0), Tint::Main).turned(UP).look(0, Prim::Ball(0.14), v(0.0, 0.52, 0.0), Tint::Hex(0xf6d23c)).look(0, Prim::Disc(0.42, 0.1), v(0.0, -0.4, 0.0), Tint::Hex(0xf6d23c)).turned(UP),
        show("cake", "Slice of Cake", "Lifts nothing but the mood. One candle, still lit.", 72, PINK).look(0, Prim::Block(v(0.8, 0.26, 0.8)), v(0.0, -0.36, 0.0), Tint::Hex(0xc98a4b)).look(0, Prim::Block(v(0.82, 0.12, 0.82)), v(0.0, -0.18, 0.0), Tint::Hex(0xfff4e0)).look(0, Prim::Block(v(0.8, 0.24, 0.8)), v(0.0, 0.0, 0.0), Tint::Main)
            .look(0, Prim::Disc(0.06, 0.34), v(0.0, 0.28, 0.0), Tint::Hex(0x6ab8f0)).turned(UP).look(0, Prim::Ball(0.09), v(0.0, 0.52, 0.0), Tint::Glow(0xffb030)),
        show("teapot", "Teapot", "Short and stout.", 49, TEAL).look(0, Prim::Ball(0.4), v(0.0, -0.08, 0.0), Tint::Main).look(0, Prim::Disc(0.09, 0.4), v(0.42, 0.06, 0.0), Tint::Main).turned(Quat::from_rotation_z(0.7)).look(0, Prim::Disc(0.22, 0.08), v(0.0, 0.3, 0.0), Tint::Shade).turned(UP).look(0, Prim::Ball(0.09), v(0.0, 0.4, 0.0), Tint::Shade).look(0, Prim::Block(v(0.08, 0.36, 0.1)), v(-0.48, 0.0, 0.0), Tint::Shade),
        show("ghost", "Little Ghost", "Glows. Says boo, if you wire it. Weighs what you would expect.", 77, WHITE).look(0, Prim::Ball(0.4), v(0.0, 0.1, 0.0), Tint::Glow(0xd8f0ff)).look(0, Prim::Disc(0.4, 0.5), v(0.0, -0.18, 0.0), Tint::Glow(0xd8f0ff)).turned(UP).look(0, Prim::Ball(0.08), v(0.35, 0.18, 0.13), Tint::Dark).look(0, Prim::Ball(0.08), v(0.35, 0.18, -0.13), Tint::Dark).device(D::Horn).weighs(0.01),
        show("ufo", "Flying Saucer", "Parked. Honestly.", 80, GREY).look(0, Prim::Disc(0.49, 0.14), v(0.0, -0.1, 0.0), Tint::Metal).turned(UP).look(0, Prim::Ball(0.26), v(0.0, 0.0, 0.0), Tint::Glow(0x8affb0)).look(0, Prim::Disc(0.3, 0.3), v(0.0, -0.22, 0.0), Tint::Dark).turned(UP).device(D::Light),
        show("alien", "Alien", "Came with the diorama. Would like to drive.", 82, LIME).look(0, Prim::Ball(0.3), v(0.0, 0.22, 0.0), Tint::Main).look(0, Prim::Disc(0.18, 0.5), v(0.0, -0.22, 0.0), Tint::Main).turned(UP).look(0, Prim::Ball(0.11), v(0.24, 0.24, 0.13), Tint::Dark).look(0, Prim::Ball(0.11), v(0.24, 0.24, -0.13), Tint::Dark).look(0, Prim::Ball(0.07), v(0.0, 0.62, 0.0), Tint::Glow(0xff70e0)),
    ]
}
