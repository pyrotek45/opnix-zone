//! What an elevator looks like: the cab with its panel and the lamp in it, and the leaves of its doors on every floor.

use super::{easel::{Easel, key}, scene::Shine};
use crate::sim::lift::{CAB_OVER, CAB_TALL, DEEP, FRONT, KNOB, Lift, Shaft, WAY_HALF, WAY_TALL, WIDE};
use bevy::{math::{IVec2, Quat, Vec3}, mesh::Mesh, asset::Assets, transform::components::Transform};
use oz_core::model::{BlockModel, Paint as P};

/// From how far off they are drawn, and from how far up or down the doors of a floor (m).
pub const SEEN_FROM: f32 = 30.0;
const SEEN_UP: f32 = 9.0;
/// How narrow a leaf is when it is open, of its width: it goes into itself as well as into the wall.
const FOLDS: f32 = 0.45;
/// How thick the boards of the cab are, and how far it keeps from the shaft (m).
const BOARD: f32 = 0.03;
const KEEPS: f32 = 0.025;

/// The cab with nobody in it, its middle on its floor; its doors look to its own +z.
pub fn cab() -> BlockModel {
    let (w, d) = (WIDE - KEEPS, DEEP - KEEPS);
    let front = d - 0.06;
    let m = BlockModel::new()
        .cube(P::Carpet, [0.0, CAB_OVER - 0.05, 0.0], [w * 2.0 + 0.012, 0.1, d * 2.0 + 0.012])
        .cube(P::Ivory, [0.0, CAB_TALL + 0.04, 0.0], [w * 2.0 + 0.012, 0.08, d * 2.0 + 0.012])
        .cube(P::Glow, [0.0, CAB_TALL - 0.008, -0.05], [0.62, 0.016, 0.62]);
    // Wood below, and above that a mirror on the back wall, for whoever wants to see who stands behind them.
    let m = m.cube(P::Walnut, [0.0, 0.5, -d + BOARD / 2.0], [w * 2.0, 1.0, BOARD]).cube(P::Ivory, [0.0, 1.68, -d + BOARD / 2.0], [w * 2.0, 1.36, BOARD]).cube(P::Steel, [0.0, 1.6, -d + BOARD + 0.006], [1.0, 0.95, 0.012]);
    let m = [-1.0, 1.0].into_iter().fold(m, |m, s: f32| {
        let long = d * 2.0 - BOARD;
        m.cube(P::Walnut, [s * (w - BOARD / 2.0), 0.5, BOARD / 2.0], [BOARD, 1.0, long]).cube(P::Ivory, [s * (w - BOARD / 2.0), 1.68, BOARD / 2.0], [BOARD, 1.36, long])
            // Beside the way in.
            .cube(P::Steel, [s * (WAY_HALF + w - BOARD) / 2.0, CAB_TALL / 2.0, front + 0.02], [w - BOARD - WAY_HALF, CAB_TALL, 0.02])
    });
    let m = m.cube(P::Steel, [0.0, (WAY_TALL + CAB_TALL) / 2.0, front + 0.02], [WAY_HALF * 2.0, CAB_TALL - WAY_TALL, 0.02]);
    // A rail to hold on to.
    let m = m.cube(P::Gold, [0.0, 1.03, -d + BOARD + 0.06], [w * 1.7, 0.035, 0.03]).cube(P::Gold, [-w + BOARD + 0.06, 1.03, 0.0], [0.03, 0.035, d * 1.5]);
    m
}

/// The plate with all the buttons, where they are in the cab: the one for the floor it goes to is lit.
pub fn panel(s: &Shaft, lit: u32, shown: u8) -> BlockModel {
    let rows = f32::from(s.floors.div_ceil(2));
    let (a, b) = (s.knob(0), s.knob(s.floors - 1));
    let (low, high) = (a.y - 0.12, b.y + 0.12 + 0.17);
    let x = a.x + KNOB.z;
    let mid = (s.knob(0).z + s.knob(1).z) / 2.0;
    let turned = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    let mut m = BlockModel::new().cube(P::Steel, [x + 0.001, (low + high) / 2.0, mid], [0.012, high - low, 0.36]);
    let write = |m: &mut BlockModel, words: &str, paint: P, at: Vec3, tall: f32| for p in crate::sim::tableaux::letters(words, paint, tall, tall * 0.17).parts { m.parts.push(oz_core::model::Part { pos: at + turned * p.pos, rot: turned * p.rot, ..p }) };
    for f in 0..s.floors {
        let k = s.knob(f);
        let on = lit & (1 << f) != 0;
        m = m.cube(if on { P::Glow } else { P::Dark }, k.to_array(), [0.022, KNOB.y * 2.0, KNOB.x * 2.0]);
        write(&mut m, &(f + 1).to_string(), if on { P::Dark } else { P::Ivory }, k - Vec3::X * 0.014, 0.055);
    }
    // Which floor it is at, over them.
    let top = Vec3::new(a.x, a.y + rows * 0.15 + 0.03, mid);
    m = m.cube(P::Dark, top.to_array(), [0.022, 0.14, 0.24]);
    write(&mut m, &(shown + 1).to_string(), P::Red, top - Vec3::X * 0.014, 0.10);
    m
}

/// One leaf of a door, its middle in its middle.
pub fn leaf() -> BlockModel {
    BlockModel::new().cube(P::Steel, [0.0; 3], [WAY_HALF, WAY_TALL - 0.02, 0.03]).cube(P::Slate, [0.0, 0.1, 0.0], [WAY_HALF * 0.62, WAY_TALL * 0.55, 0.036])
}

/// The plate one calls it at.
pub fn caller(lit: bool) -> BlockModel {
    BlockModel::new().cube(P::Gold, [0.0, 0.0, -0.008], [0.12, 0.2, 0.016]).cube(if lit { P::Glow } else { P::Dark }, [0.0, 0.0, 0.006], [0.06, 0.06, 0.02])
}

/// Draws one of them as it is just now.
pub fn show(easel: &mut Easel, meshes: &mut Assets<Mesh>, shines: &mut Vec<Shine>, who: (IVec2, u8), s: &Shaft, l: &Lift, eye: Vec3) {
    let turn = s.turn();
    let y = l.up * s.tall;
    let near = |y: f32| (s.mid.y + y + 1.0 - eye.y).abs() < SEEN_UP;
    let open = l.open * l.open * (3.0 - 2.0 * l.open);
    let mut leaves = |easel: &mut Easel, which: u8, y: f32, z: f32, open: f32| for side in [-1.0_f32, 1.0] {
        let wide = 1.0 + (FOLDS - 1.0) * open;
        // Its outer edge goes into the wall, the inner one to that of the way in.
        let x = side * (WAY_HALF * 0.5 + open * (WAY_HALF * (1.0 + FOLDS) * 0.5 + 0.005 - WAY_HALF * 0.5 - WAY_HALF * 0.0));
        easel.put(meshes, key(("lift leaf", who, which, side > 0.0)), key("lift leaf"), Transform { translation: s.place(Vec3::new(x, y + WAY_TALL / 2.0, z)), rotation: turn, scale: Vec3::new(wide, 1.0, 1.0) }, leaf);
    };
    for f in 0..s.floors {
        let up = f32::from(f) * s.tall;
        if near(up) { leaves(easel, f, up, DEEP + FRONT - 0.075, if l.stands() && l.goal == f { open } else { 0.0 }) }
    }
    if near(y) { leaves(easel, u8::MAX, y + CAB_OVER, DEEP - 0.055, open) }
    for f in (0..s.floors).filter(|f| near(f32::from(*f) * s.tall)) {
        let lit = l.calls & (1 << f) != 0 || !l.stands() && l.goal == f;
        easel.light(meshes, key(("lift call", who, f)), key(("lift call", lit)), Transform::from_translation(s.place(s.call(f))).with_rotation(turn), || caller(lit));
    }
    if !near(y) { return }
    let at = Transform::from_translation(s.place(Vec3::Y * y)).with_rotation(turn);
    easel.put(meshes, key(("lift", who)), key("lift"), at, cab);
    let (lit, shown) = (l.calls | if l.stands() { 0 } else { 1 << l.goal }, l.up.round() as u8);
    easel.light(meshes, key(("lift panel", who)), key(("lift panel", s.floors, lit, shown)), at, || panel(s, lit, shown));
    shines.push(Shine { at: s.place(Vec3::new(0.0, y + CAB_TALL - 0.35, 0.05)), rgb: [1.0, 0.80, 0.50], power: 0.16, reach: 5.0 });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_of_it_is_in_one_plane_with_anything_else() {
        let s = Shaft { mid: Vec3::ZERO, out: Vec3::Z, tall: 3.2, floors: 9 };
        let mut all = cab();
        all.parts.extend(panel(&s, 5, 3).parts);
        for (name, m) in [("the cab", all), ("a leaf", leaf()), ("a plate", caller(true))] {
            let f = oz_core::flush::fights(&m.parts, oz_core::flush::MODEL_GAP);
            let f: Vec<_> = f.iter().map(|(a, b)| [*a, *b].map(|n| (m.parts[n].paint, m.parts[n].pos, m.parts[n].size))).collect();
            assert!(f.is_empty(), "{name}: {} of them, {f:#?}", f.len());
        }
    }
}
