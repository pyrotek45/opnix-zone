//! Checks a gun's sight picture as it is actually built, block by block.
//!
//! [`sight_line`](crate::arsenal::sight_line) says where the sights are; the viewmodel
//! turns that line onto the view axis when aiming. [`sight_faults`] reads the sights back out
//! of the assembled [`BlockModel`] (the rear notch, the front post and its glowing tip, a
//! red dot or a scope's lens) and checks the picture a player gets through them: the sights
//! level and on the view axis after the aim-down-sights rotation, the posts in plain view,
//! and nothing on the gun (barrel, shroud, muzzle device, magazine, carry handle, mods)
//! poking up into the line between them or into the view past the front post.

use crate::arsenal::{AttachmentTable, SLOT_COUNT, WeaponDef, assemble, options, sight_line, slot};
use crate::model::{BlockModel, Paint, Part, Shape, convex_hull};
use glam::{Quat, Vec3};

/// How far the rear and front sights may differ in height, or sit off the view axis,
/// once aimed (metres in model space): a tenth of a millimetre.
pub const LEVEL_TOLERANCE: f32 = 1e-4;

/// How far behind the rear sight the eye sits in model space (the viewmodel's eye relief
/// at its scale), to look at the posts from.
const EYE_BACK: f32 = 0.4;

/// Every build of a gun worth checking: every sight it takes, with each barrel and muzzle
/// device (they move the front post and stand in front of it), and with each underbarrel
/// part, magazine and stock.
pub fn sight_builds(def: &WeaponDef, table: &AttachmentTable) -> Vec<[u8; SLOT_COUNT]> {
    let fits = |s: usize| options(def, table, s).into_iter().map(|o| o.0 as u8).collect::<Vec<_>>();
    let mut out = Vec::new();
    if def.frame.is_none() {
        return out;
    }
    for optic in fits(slot::OPTIC) {
        for barrel in fits(slot::BARREL) {
            for muzzle in fits(slot::MUZZLE) {
                let mut parts = def.defaults;
                (parts[slot::OPTIC], parts[slot::BARREL], parts[slot::MUZZLE]) = (optic, barrel, muzzle);
                out.push(parts);
            }
        }
        for other in [slot::UNDER, slot::MAGAZINE, slot::STOCK] {
            for variant in fits(other) {
                let mut parts = def.defaults;
                (parts[slot::OPTIC], parts[other]) = (optic, variant);
                out.push(parts);
            }
        }
    }
    out
}

fn same(a: &Part, b: &Part) -> bool {
    a.shape == b.shape && a.paint == b.paint && a.pos.distance(b.pos) < 1e-6 && a.size.distance(b.size) < 1e-6 && a.rot.abs_diff_eq(b.rot, 1e-6)
}

/// The parts of `with` that `without` does not have.
fn extra(with: &BlockModel, without: &BlockModel) -> Vec<Part> {
    with.parts.iter().filter(|p| !without.parts.iter().any(|q| same(p, q))).copied().collect()
}

fn top(p: &Part) -> f32 {
    p.pos.y + p.size.y * 0.5
}

/// Where a ray from `from` along `dir` first enters a part (treated as its box), if it
/// does, as a distance along `dir`.
fn ray_part(from: Vec3, dir: Vec3, part: &Part) -> Option<f32> {
    let inv = part.rot.inverse();
    let (o, d, half) = (inv * (from - part.pos), inv * dir, part.size * 0.5);
    let (mut near, mut far) = (0.0f32, f32::MAX);
    for i in 0..3 {
        if d[i].abs() < 1e-9 {
            if o[i].abs() > half[i] {
                return None;
            }
            continue;
        }
        let (a, b) = ((-half[i] - o[i]) / d[i], (half[i] - o[i]) / d[i]);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
        if near > far {
            return None;
        }
    }
    Some(near)
}

/// Where a ray first enters a convex solid given by its outward faces.
fn ray_hull(from: Vec3, dir: Vec3, faces: &[[Vec3; 3]]) -> Option<f32> {
    let (mut near, mut far) = (0.0f32, f32::MAX);
    for f in faces {
        let n = (f[1] - f[0]).cross(f[2] - f[0]).normalize_or_zero();
        if n == Vec3::ZERO {
            continue;
        }
        let (dist, rate) = ((from - f[0]).dot(n), dir.dot(n));
        if rate.abs() < 1e-9 {
            if dist > 1e-6 {
                return None;
            }
            continue;
        }
        let t = -dist / rate;
        if rate < 0.0 {
            near = near.max(t);
        } else {
            far = far.min(t);
        }
        if near > far {
            return None;
        }
    }
    (!faces.is_empty()).then_some(near)
}

/// Something a ray can hit: a part or a fused hull, and whether it belongs to the sights.
enum Solid<'a> {
    Part(&'a Part, bool),
    Hull(Vec<[Vec3; 3]>, Paint),
}

impl Solid<'_> {
    fn hit(&self, from: Vec3, dir: Vec3) -> Option<f32> {
        match self {
            Solid::Part(p, _) => ray_part(from, dir, p),
            Solid::Hull(faces, _) => ray_hull(from, dir, faces),
        }
    }

    fn sight(&self) -> bool {
        matches!(self, Solid::Part(_, true))
    }

    fn describe(&self) -> String {
        match self {
            Solid::Part(p, _) => format!("{:?} {:?} at {:.3?} size {:.3?}", p.shape, p.paint, p.pos, p.size),
            Solid::Hull(_, paint) => format!("{paint:?} hull"),
        }
    }
}

/// The first solid a ray from `from` along `dir` meets within `reach`.
fn first<'a, 'b>(solids: &'b [Solid<'a>], from: Vec3, dir: Vec3, reach: f32) -> Option<(f32, &'b Solid<'a>)> {
    solids.iter().filter_map(|s| s.hit(from, dir).filter(|t| *t <= reach).map(|t| (t, s))).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Everything wrong with the sight picture of `model`, which must be `def` built with
/// `equipped` (it may carry extra dressing on top, such as mods or enhancement hardware).
/// Empty when the sights are right:
///
/// * the rear notch's two posts are the same height, either side of the front post, and the
///   front post (or the optic's dot or lens) and the rear sight are level with each other
///   and on the view axis once turned by the aim-down-sights rotation, with no cant;
/// * looking from the eye, the front post's tip and both rear posts are in plain view;
/// * nothing but the sights themselves touches the line between the rear sight and the
///   front post (or through the optic), and nothing pokes up into the sight picture above
///   that line or past the front post, out to the muzzle and beyond.
pub fn sight_faults(def: &WeaponDef, equipped: &[u8; SLOT_COUNT], model: &BlockModel) -> Vec<String> {
    let mut faults = Vec::new();
    if def.frame.is_none() {
        return faults;
    }
    let line = sight_line(def, equipped);
    let mut irons = *equipped;
    irons[slot::OPTIC] = 0;
    let bare = assemble(def, &irons);
    let sights: Vec<Part> = if line.optic {
        extra(&assemble(def, equipped), &bare)
    } else {
        let mut dotted = *equipped;
        dotted[slot::OPTIC] = 1;
        extra(&bare, &assemble(def, &dotted))
    };
    if sights.is_empty() {
        faults.push("no sights on the gun".into());
        return faults;
    }
    let is_sight = |p: &Part| sights.iter().any(|q| same(p, q));
    // Where the rendered sights are: (rear, front).
    let along_z = |p: &Part| (p.rot * Vec3::Y).dot(Vec3::Z).abs() > 0.9999;
    let (rear, front) = if line.optic {
        let lens = sights.iter().filter(|p| p.shape == Shape::Cylinder && matches!(p.paint, Paint::Blue | Paint::Violet) && along_z(p)).min_by(|a, b| a.pos.z.total_cmp(&b.pos.z));
        let dot = sights.iter().find(|p| p.paint == Paint::Red && p.shape == Shape::Cube);
        let Some(mark) = lens.or(dot) else {
            faults.push("an optic with no lens or dot".into());
            return faults;
        };
        let back = sights.iter().flat_map(crate::model::part_points).map(|p| p.z).fold(f32::MIN, f32::max);
        if lens.is_some() {
            // Every round piece of a scope's tube runs along the bore, on the lens's axis.
            for p in sights.iter().filter(|p| p.shape == Shape::Cylinder && p.pos.x.abs() < 1e-4 && along_z(p)) {
                if (p.pos.y - mark.pos.y).abs() > LEVEL_TOLERANCE {
                    faults.push(format!("scope tube piece at {:.4} is off the lens axis at {:.4}", p.pos.y, mark.pos.y));
                }
            }
        } else {
            // A dot sits in the middle of its window, between the side posts and between the
            // base and the top bar.
            let posts: Vec<&Part> = sights.iter().filter(|p| p.pos.x.abs() > 0.015 && p.size.y > p.size.x).collect();
            let xs: f32 = posts.iter().map(|p| p.pos.x).sum();
            if posts.len() != 2 || xs.abs() > 1e-4 {
                faults.push(format!("the dot's window posts are not either side of it: {posts:?}"));
            } else {
                let floor = sights.iter().filter(|p| p.pos.x.abs() < 1e-4 && p.pos.y < mark.pos.y && p.size.x > 0.03).map(top).fold(f32::MIN, f32::max);
                let roof = sights.iter().filter(|p| p.pos.x.abs() < 1e-4 && p.pos.y > mark.pos.y && p.size.x > 0.03).map(|p| p.pos.y - p.size.y * 0.5).fold(f32::MAX, f32::min);
                if ((floor + roof) * 0.5 - mark.pos.y).abs() > 0.0015 {
                    faults.push(format!("the dot at {:.4} is not centred in its window {floor:.4}..{roof:.4}", mark.pos.y));
                }
            }
        }
        (Vec3::new(mark.pos.x, mark.pos.y, back), mark.pos)
    } else {
        let Some(tip) = sights.iter().filter(|p| p.pos.x.abs() < 0.005).min_by(|a, b| (a.pos.z, -top(a)).partial_cmp(&(b.pos.z, -top(b))).unwrap_or(std::cmp::Ordering::Equal)) else {
            faults.push("no front post".into());
            return faults;
        };
        let tip = sights.iter().filter(|p| (p.pos.z - tip.pos.z).abs() < 0.01 && p.pos.x.abs() < 0.005).max_by(|a, b| top(a).total_cmp(&top(b))).unwrap_or(tip);
        let mut posts: Vec<&Part> = sights.iter().filter(|p| p.pos.z > tip.pos.z + 0.05 && p.pos.x.abs() > 1e-4).collect();
        posts.sort_by(|a, b| top(b).total_cmp(&top(a)));
        if posts.len() < 2 {
            faults.push("no rear notch".into());
            return faults;
        }
        let (l, r) = (posts[0], posts[1]);
        if (top(l) - top(r)).abs() > LEVEL_TOLERANCE {
            faults.push(format!("rear notch posts at different heights: {:.4} and {:.4}", top(l), top(r)));
        }
        if (l.pos.x + r.pos.x).abs() > LEVEL_TOLERANCE || (l.pos.z - r.pos.z).abs() > LEVEL_TOLERANCE {
            faults.push("rear notch posts are not a matched pair".into());
        }
        let gap = l.pos.x.abs() - l.size.x * 0.5;
        if gap <= tip.size.x * 0.5 + 0.001 {
            faults.push(format!("the rear notch ({gap:.4}) is no wider than the front post ({:.4})", tip.size.x * 0.5));
        }
        for p in sights.iter() {
            if !p.rot.abs_diff_eq(Quat::IDENTITY, 1e-6) {
                faults.push(format!("a sight post is tilted: {p:?}"));
            }
        }
        (Vec3::new((l.pos.x + r.pos.x) * 0.5, top(l).min(top(r)), l.pos.z), Vec3::new(tip.pos.x, top(tip), tip.pos.z))
    };

    // Aimed: the viewmodel turns the sight line onto the view axis.
    let turn = Quat::from_rotation_arc(line.dir(), Vec3::NEG_Z);
    if (turn * Vec3::Y).dot(Vec3::Y) < 1.0 - 1e-7 {
        faults.push("aiming cants or tilts the gun".into());
    }
    let (r, f) = (turn * (rear - line.rear), turn * (front - line.rear));
    if (r.y - f.y).abs() > LEVEL_TOLERANCE {
        faults.push(format!("aimed, the rear sight is {:.5} m above the front", r.y - f.y));
    }
    for (what, p) in [("rear sight", r), ("front sight", f)] {
        if p.x.abs() > LEVEL_TOLERANCE || p.y.abs() > LEVEL_TOLERANCE {
            faults.push(format!("aimed, the {what} is {:.5} right and {:.5} up of the view axis", p.x, p.y));
        }
    }
    if f.z >= r.z - 0.02 {
        faults.push("the front sight is not ahead of the rear".into());
    }

    let solids: Vec<Solid> = model
        .parts
        .iter()
        .map(|p| Solid::Part(p, is_sight(p)))
        .chain(model.hulls.iter().map(|h| Solid::Hull(convex_hull(&h.points), h.paint)))
        .collect();
    let others: Vec<Solid> = model
        .parts
        .iter()
        .filter(|p| !is_sight(p))
        .map(|p| Solid::Part(p, false))
        .chain(model.hulls.iter().map(|h| Solid::Hull(convex_hull(&h.points), h.paint)))
        .collect();

    // The posts are in plain view from the eye: the first thing seen towards each is a sight.
    let eye = rear + Vec3::Z * EYE_BACK;
    let mut targets = vec![("front sight", front - Vec3::Y * 0.0015)];
    if !line.optic {
        for side in [-1.0, 1.0] {
            let post = sights.iter().filter(|p| p.pos.z > front.z + 0.05 && p.pos.x * side > 1e-4).max_by(|a, b| top(a).total_cmp(&top(b)));
            if let Some(p) = post {
                targets.push(("rear notch", Vec3::new(p.pos.x, top(p) - 0.0015, p.pos.z + p.size.z * 0.5)));
            }
        }
    }
    for (what, at) in targets {
        let to = at - eye;
        match first(&solids, eye, to.normalize(), to.length() + 0.01) {
            Some((_, s)) if !s.sight() => faults.push(format!("the {what} is hidden behind {}", s.describe())),
            None if !line.optic => faults.push(format!("the {what} cannot be seen")),
            _ => {}
        }
    }

    // Nothing but the sights on the line between them, nor in the picture above it and
    // past the front post. Irons: a narrow window inside the rear notch; optics: round the
    // optic's axis.
    let reach = (front.z - model.bounds().map_or(front.z - 1.0, |b| b.0.z)) + 0.3;
    let offsets: &[(f32, f32)] = if line.optic {
        &[(0.0, 0.0), (0.01, 0.0), (-0.01, 0.0), (0.0, 0.01), (0.0, -0.008), (0.007, 0.007), (-0.007, 0.007)]
    } else {
        &[(0.0, 0.0005), (0.0, 0.004), (0.0, 0.012), (0.0, 0.03), (0.005, 0.002), (-0.005, 0.002), (0.005, 0.02), (-0.005, 0.02)]
    };
    for (dx, dy) in offsets {
        let from = rear + Vec3::new(*dx, *dy, -0.001);
        if let Some((t, s)) = first(&others, from, Vec3::NEG_Z, rear.z - front.z + reach) {
            faults.push(format!("{} pokes into the sight picture {t:.3} m ahead of the rear sight ({dx}, {dy} off the line)", s.describe()));
        }
    }
    faults
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arsenal::standard_attachments;
    use crate::kit::standard_guns;

    /// Every kit gun, with every sight it takes and every barrel, muzzle device, underbarrel
    /// part, magazine and stock alongside: aimed, the rear and front sights are level and on
    /// the view axis, both are in plain view, and nothing gets between them or pokes up into
    /// the picture.
    /// One line per kind of fault per gun (numbers dropped), with a count and an example.
    pub(crate) fn summary(faults: &[String]) -> String {
        let mut kinds: Vec<(String, usize, String)> = Vec::new();
        for f in faults {
            let name: String = f.split(" [").next().unwrap_or("").into();
            let rest = f.split("]: ").nth(1).unwrap_or(f);
            let key = format!("{name}: {}", rest.chars().filter(|c| !c.is_ascii_digit() && *c != '.' && *c != '-').collect::<String>());
            match kinds.iter_mut().find(|k| k.0 == key) {
                Some(k) => k.1 += 1,
                None => kinds.push((key, 1, f.clone())),
            }
        }
        kinds.iter().map(|k| format!("{} x {}", k.1, k.2)).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn every_kit_gun_has_level_clear_sights_with_every_optic() {
        let table = standard_attachments();
        let (mut checked, mut faults) = (0, Vec::new());
        for gun in standard_guns() {
            for parts in sight_builds(&gun, &table) {
                let model = assemble(&gun, &parts);
                for fault in sight_faults(&gun, &parts, &model) {
                    faults.push(format!("{} {:?}: {fault}", gun.name, parts));
                }
                checked += 1;
            }
        }
        assert!(checked > 3000, "{checked}");
        assert!(faults.is_empty(), "{} faults in {checked} builds:\n{}", faults.len(), summary(&faults));
    }
}
