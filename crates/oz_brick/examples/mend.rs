//! After a change to the physics: which machines of `proven.rs` still win, and for those that do
//! not, a close relative that does. Writes the file again with `--write`.
//!   cargo run --release -p oz_brick --example mend [--write]
use oz_brick::{designs::*, levels, proven};
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering}};

/// Relatives tried for each loser before it is given up.
const TRIES: usize = 60;

fn wins(n: u8, d: &Design, style: Style) -> bool {
    let level = &levels::all()[n as usize - 1];
    let long = n as usize > levels::STORY;
    std::panic::catch_unwind(|| {
        let b = d.build(n);
        let (lo, hi) = b.bounds().unwrap();
        d.legal(n) && (hi - lo + 1).as_vec3().cmple(level.room).all() && attempt(level, &b, 45.0 + level.length() * if long { 0.25 } else { 0.0 }, |sim| d.pad(style, sim, 0)).time.is_some()
    }).unwrap_or(false)
}

/// The same idea, a little different: batteries, how hard it is driven, receiver, weights, length.
fn relatives(d: &Design, style: Style) -> Vec<(Design, Style)> {
    let styles = match style { Style::Steady(_) => [1.0, 0.8, 0.6, 0.4].map(Style::Steady), Style::Patient(_) => [1.0, 0.8, 0.6, 0.5].map(Style::Patient) };
    let mut bodies = Vec::new();
    match d {
        Design::Rover(r) => for more in [0, 4, -4] { for batteries in [r.batteries, r.batteries - 1, r.batteries + 1] { for receiver in [r.receiver, r.receiver + 1, r.receiver - 1] {
            let len = r.len + more;
            let axles = r.axles.iter().map(|a| (if a.0 > r.len / 2 { a.0 + more } else { a.0 }, a.1, a.2)).collect();
            let receiver = if r.receiver > r.len / 2 { receiver + more } else { receiver };
            let weights = r.weights.iter().map(|w| if *w > r.len / 2 { w + more } else { *w }).collect();
            if batteries >= 0 && receiver >= 0 { bodies.push(Design::Rover(Rover { len, axles, receiver, weights, batteries })) }
        } } },
        Design::Boat { len, wheel, propellers, foam } => for l in [0, 4, -4] { for p in [0, 1, -1] { bodies.push(Design::Boat { len: len + l, wheel, propellers: propellers + p, foam: *foam }) } },
        other => bodies.push(other.clone()),
    }
    bodies.iter().flat_map(|b| styles.iter().map(move |s| (b.clone(), *s))).take(TRIES).collect()
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let all = proven::all();
    let next = AtomicUsize::new(0);
    let kept = Mutex::new(Vec::new());
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| loop {
        let i = next.fetch_add(1, Ordering::Relaxed);
        let Some((n, d, style)) = all.get(i) else { return };
        if wins(*n, d, *style) { kept.lock().unwrap().push((i, *n, format!("{d:?}"), *style)); continue }
        let taken = |x: &Design| all.iter().any(|a| a.0 == *n && format!("{:?}", a.1) == format!("{x:?}") );
        match relatives(d, *style).into_iter().find(|(x, s)| (!taken(x) || format!("{x:?}") == format!("{d:?}")) && wins(*n, x, *s)) {
            Some((x, s)) => { println!("level {n}: {} -> {} {s:?}", d.name(), x.name()); kept.lock().unwrap().push((i, *n, format!("{x:?}"), s)) }
            None => println!("level {n}: {} is lost", d.name()),
        }
    }); });
    let mut kept = kept.into_inner().unwrap();
    kept.sort_by_key(|k| k.0);
    println!("{} of {} kept", kept.len(), all.len());
    if !std::env::args().any(|a| a == "--write") { return }
    let old = include_str!("../src/proven.rs");
    let head = &old[..old.find("    vec![").unwrap()];
    let mut text = format!("{head}    vec![\n");
    for (_, n, d, s) in kept {
        let d = d.replace("axles: [", "axles: vec![").replace("weights: [", "weights: vec![");
        text += &format!("        ({n}, Design::{d}, Style::{s:?}),\n");
    }
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/src/proven.rs"), text + "    ]\n}\n").unwrap();
}
