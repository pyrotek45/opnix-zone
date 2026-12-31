//! Draws every battlefield and small wild map from above, to look at:
//! `OZ_PICTURES=folder [OZ_MAP=CinderBay|WILD|ROAM] [OZ_SIZE=900] [OZ_VIEW=x,z,reach] cargo test -p oz_core --test war_pictures -- --ignored`.
use oz_core::worldgen::{Layout, battlefield::picture::{picture, view}};

#[test]
#[ignore]
fn draw() {
    let Ok(folder) = std::env::var("OZ_PICTURES") else { return };
    let size = std::env::var("OZ_SIZE").ok().and_then(|n| n.parse().ok()).unwrap_or(900);
    let only = std::env::var("OZ_MAP").ok();
    for layout in Layout::WAR.into_iter().chain(Layout::WILD).chain(Layout::ROAM).filter(|l| only.as_ref().is_none_or(|name| format!("{l:?}") == *name || name == "WILD" && l.is_wild() || name == "ROAM" && Layout::ROAM.contains(l))) {
        let from = std::time::Instant::now();
        let mut out = format!("P6 {size} {size} 255\n").into_bytes();
        let part: Option<Vec<f32>> = std::env::var("OZ_VIEW").ok().map(|v| v.split(',').filter_map(|n| n.parse().ok()).collect());
        let dots = part.filter(|v| v.len() == 3).map_or_else(|| picture(layout, size), |v| view(layout, glam::Vec2::new(v[0], v[1]), v[2], size));
        out.extend(dots.into_iter().flatten());
        std::fs::write(format!("{folder}/{layout:?}.ppm"), out).unwrap();
        println!("{layout:?} {:?}", from.elapsed());
    }
}
