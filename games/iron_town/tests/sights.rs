//! Every gun Iron Town hands out, horde specials, wonder weapons and reforged guns included,
//! has level, centred and unobstructed sights with every optic it takes, bare, fully
//! enhanced and with every mod's hardware fitted (see `oz_core::sights`).

use iron_town::horde_rules;
use oz_core::{
    arsenal::{MOD_MAX_LEVEL, MOD_SLOTS, ModKind, assemble, assemble_enhanced, mod_dressing, options, slot},
    sights::{sight_builds, sight_faults},
    weapon_progression::MAX_APPEARANCE,
    worldgen::{Layout, WorldRecipe},
};

#[test]
fn every_horde_gun_has_level_clear_sights() {
    let (mut checked, mut faults) = (0, Vec::new());
    for layout in [Layout::CinderWorks, Layout::Blackfen, Layout::Necropolis] {
        let mut rules = horde_rules(1);
        rules.recipe = WorldRecipe::horde(layout);
        let catalog = iron_town::zombies::catalog(&rules);
        for gun in &catalog.weapons {
            for parts in sight_builds(gun, &catalog.attachments) {
                for fault in sight_faults(gun, &parts, &assemble(gun, &parts)) {
                    faults.push(format!("{} {parts:?}: {fault}", gun.name));
                }
                checked += 1;
            }
            // Enhancement hardware and every mod at its top level, with every sight.
            for optic in options(gun, &catalog.attachments, slot::OPTIC).into_iter().map(|o| o.0 as u8) {
                let mut parts = gun.defaults;
                parts[slot::OPTIC] = optic;
                let mut dressings = vec![("enhanced".to_string(), assemble_enhanced(gun, &parts, MAX_APPEARANCE))];
                for kind in ModKind::ALL {
                    let mut mods = [None; MOD_SLOTS];
                    mods[0] = Some((kind, MOD_MAX_LEVEL));
                    dressings.push((kind.name().to_string(), mod_dressing(assemble_enhanced(gun, &parts, MAX_APPEARANCE), gun, &parts, &mods)));
                }
                for (what, model) in dressings {
                    for fault in sight_faults(gun, &parts, &model) {
                        faults.push(format!("{} {parts:?} {what}: {fault}", gun.name));
                    }
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 10000, "{checked}");
    let mut kinds: Vec<(String, usize)> = Vec::new();
    for f in &faults {
        let key: String = f.chars().filter(|c| !c.is_ascii_digit() && *c != '.' && *c != '-').collect();
        match kinds.iter_mut().find(|k| k.0 == key) {
            Some(k) => k.1 += 1,
            None => kinds.push((key, 1)),
        }
    }
    let examples: Vec<String> = kinds.iter().map(|(k, n)| format!("{n} x {}", faults.iter().find(|f| f.chars().filter(|c| !c.is_ascii_digit() && *c != '.' && *c != '-').collect::<String>() == *k).unwrap())).collect();
    assert!(faults.is_empty(), "{} faults in {checked} builds:\n{}", faults.len(), examples.join("\n"));
}

/// `OZ_DUMP_GUNS=file`: writes every horde gun's model as point clouds (one solid a line:
/// gun index, colour, then x y z triples) for drawing them offline.
#[test]
fn dump_guns_for_drawing() {
    let Ok(path) = std::env::var("OZ_DUMP_GUNS") else { return };
    let spec = std::env::var("OZ_DUMP_PARTS").unwrap_or_default();
    let rules = horde_rules(1);
    let catalog = iron_town::zombies::catalog(&rules);
    let mut out = String::new();
    for (i, gun) in catalog.weapons.iter().enumerate() {
        let mut parts = gun.defaults;
        for (slot, v) in spec.split(',').filter_map(|p| p.trim().parse::<u8>().ok()).enumerate().take(parts.len()) {
            if options(gun, &catalog.attachments, slot).iter().any(|o| o.0 as u8 == v) {
                parts[slot] = v;
            }
        }
        let model = assemble(gun, &parts);
        let solids = model
            .parts
            .iter()
            .map(|p| (p.paint, oz_core::model::part_points(p)))
            .chain(model.hulls.iter().map(|h| (h.paint, h.points.clone())));
        for (paint, points) in solids {
            out += &format!("{i}|{}|{:06x}|{}", gun.name, paint.hex(), u8::from(paint.unlit()));
            for p in points {
                out += &format!("|{:.4} {:.4} {:.4}", p.x, p.y, p.z);
            }
            out += "\n";
        }
    }
    std::fs::write(path, out).unwrap();
}
