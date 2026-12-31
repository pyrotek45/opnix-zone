//! Nobody walks through the wasteland for long without something to step aside for.

use coldstart::sim::{chunk::Chunk, make::make, world::{World, chunk_of}};
use glam::{IVec2, Vec2, Vec3};
use std::collections::{BTreeMap, HashMap};

/// Metres to either side of the way within which something is seen for what it is, by day and in the fog.
const SHOWS: f32 = 42.0;
/// What stands this near to one another is one thing to look at.
const ONE: f32 = 13.0;
/// How far the walks go, how many of them there are in a world, and how many worlds.
const METRES: f32 = 6000.0;
const WALKS: usize = 8;
const WORLDS: u64 = 6;

/// Everything in a chunk that is worth stepping aside for. In town houses are everywhere, so they do not count.
fn sights(c: &Chunk) -> Vec<Vec2> {
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    let outside = |p: &Vec3| c.home(*p).is_none();
    let w = c.corner();
    let mut all: Vec<Vec2> = Vec::new();
    if !c.land.urban() { all.extend(c.homes.iter().map(|h| flat((h.min + h.max) / 2.0))) }
    all.extend(c.layers.iter().filter(|l| l.reach > 50.0).map(|l| flat(l.middle + w)));
    all.extend(c.stations.iter().map(|s| s.1).filter(outside).map(flat));
    all.extend(c.pages.iter().map(|s| s.0).filter(outside).map(flat));
    all.extend(c.holds.iter().filter(|h| h.least > coldstart::data::stuff::Rare::Plain).map(|s| s.at).filter(outside).map(flat));
    all.extend(c.people.iter().map(|p| flat(p.at)));
    // However much there is in one of the things to come across, it is one.
    all.retain(|p| c.finds.iter().all(|f| flat(f.at).distance(*p) > f.room));
    let mut one: Vec<Vec2> = c.finds.iter().map(|f| flat(f.at)).collect();
    for p in all { if one.iter().all(|o| o.distance(p) > ONE) { one.push(p) } }
    one
}

/// The metres between one new thing and the next, by the land they were walked in.
fn walks() -> BTreeMap<String, Vec<f32>> {
    let mut gaps: BTreeMap<String, Vec<f32>> = BTreeMap::new();
    for seed in 0..WORLDS {
        let world = World::new(seed);
        let mut made: HashMap<IVec2, Vec<Vec2>> = HashMap::new();
        for n in 0..WALKS {
            let way = Vec2::from_angle(n as f32 / WALKS as f32 * std::f32::consts::TAU + 0.21 + seed as f32);
            let from = way * 300.0 + Vec2::new(-way.y, way.x) * 90.0;
            let mut seen: Vec<Vec2> = Vec::new();
            let mut since: BTreeMap<String, f32> = BTreeMap::new();
            let mut last = 0.0;
            for s in 0..(METRES / 4.0) as u32 {
                let far = s as f32 * 4.0;
                let p = from + way * far;
                let at = chunk_of(Vec3::new(p.x, 0.0, p.y));
                let land = world.land(at);
                *since.entry(format!("{land:?}")).or_default() += 4.0;
                let mut new = false;
                for c in (-1..=1).flat_map(|x| (-1..=1).map(move |z| at + IVec2::new(x, z))) {
                    let here = made.entry(c).or_insert_with(|| sights(&make(&world, c)));
                    for q in here.iter() { if q.distance(p) < SHOWS && seen.iter().all(|o| o.distance(*q) > ONE) { seen.push(*q); new = true } }
                }
                if new {
                    let most = since.iter().max_by(|a, b| a.1.total_cmp(b.1)).map(|a| a.0.clone()).unwrap_or_default();
                    gaps.entry(most).or_default().push(far - last);
                    (last, since) = (far, BTreeMap::new());
                }
                let back = p - way * 300.0;
                seen.retain(|o| o.distance(back) < 360.0);
            }
        }
    }
    gaps
}

/// How far one goes at the most between two things worth stepping aside for, nine times in ten and ever, in metres.
const OFTEN: f32 = 90.0;
const NEVER: f32 = 300.0;

#[test]
fn something_shows_before_anybody_is_bored() {
    let gaps = walks();
    println!("{:<12}{:>7}{:>8}{:>8}{:>8}{:>8}", "LAND", "MANY", "MEAN", "MIDDLE", "9 IN 10", "MOST");
    let mut all = Vec::new();
    for (land, mut g) in gaps {
        g.sort_by(f32::total_cmp);
        println!("{land:<12}{:>7}{:>8.0}{:>8.0}{:>8.0}{:>8.0}", g.len(), g.iter().sum::<f32>() / g.len() as f32, g[g.len() / 2], g[g.len() * 9 / 10], g[g.len() - 1]);
        // Something new comes out of the fog every hundred metres or sooner, and there is no long nothing anywhere.
        assert!(g[g.len() * 9 / 10] <= OFTEN, "{land} is empty: one walk in ten between two sights is {:.0} m", g[g.len() * 9 / 10]);
        assert!(g[g.len() - 1] <= NEVER, "somebody walks {:.0} m through {land} and sees nothing", g[g.len() - 1]);
        all.extend(g);
    }
    all.sort_by(f32::total_cmp);
    println!("{:<12}{:>7}{:>8.0}{:>8.0}{:>8.0}{:>8.0}", "ALL", all.len(), all.iter().sum::<f32>() / all.len() as f32, all[all.len() / 2], all[all.len() * 9 / 10], all[all.len() - 1]);
}
