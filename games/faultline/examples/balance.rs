//! Prints how units and peoples do against each other: the numbers in `data.rs` are tuned by it.
//!
//! `cargo run --release -p faultline --example balance -- [duels|full|games|levels|step|mirror|odd|tale|maps|watch]`

use faultline::{data::{Kind, People}, maps, mind::Level, plans, proving::*, world::World};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("maps") => maps_drawn(args.get(1).map_or(".", String::as_str)),
        Some("games") => games(args.get(1).and_then(|n| n.parse().ok()).unwrap_or(2), args.get(2).map_or("", String::as_str)),
        Some("watch") => watch(&args[1..]),
        Some("sides") => sides(),
        Some("levels") => levels(),
        Some("step") => step(),
        Some("mirror") => mirror(args.get(1).and_then(|a| a.parse().ok()).unwrap_or(5)),
        Some("corners") => corners(),
        Some("tale") => tale(&args[1..]),
        Some("odd") => odd(args.get(1).and_then(|a| a.parse().ok())),
        Some("full") => duels(true),
        _ => duels(false),
    }
}

/// Work on all processors.
fn spread<T: Sync, R: Send>(jobs: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(j) = jobs.get(i) else { break };
                    let r = f(j);
                    done.lock().unwrap().push((i, r));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

fn duels(studied: bool) {
    let all = fighters();
    let pairs: Vec<(Kind, Kind)> = all.iter().enumerate().flat_map(|(i, a)| all[i + 1..].iter().map(|b| (*a, *b))).collect();
    let scores = spread(&pairs, |(a, b)| duel(*a, *b, studied));
    let of = |a: Kind, b: Kind| pairs.iter().zip(&scores).find_map(|(p, s)| if *p == (a, b) { Some(*s) } else if *p == (b, a) { Some(-*s) } else { None }).unwrap_or(0.0);
    print!("{:10}", "");
    for b in &all {
        print!("{:>5}", &b.def().name[..4.min(b.def().name.len())]);
    }
    println!();
    for a in &all {
        print!("{:10}", a.def().name);
        for b in &all {
            print!("{:>5.0}", of(*a, *b) * 100.0);
        }
        println!();
    }
    println!();
    for a in &all {
        let can: Vec<(f32, Kind)> = all.iter().filter(|b| *b != a).map(|b| (of(*a, *b), *b)).collect();
        let mean = can.iter().map(|c| c.0).sum::<f32>() / can.len() as f32;
        let mut s = can.clone();
        s.sort_by(|x, y| y.0.total_cmp(&x.0));
        let show = |v: &[(f32, Kind)]| v.iter().map(|(n, k)| format!("{} {:.0}", k.def().name, n * 100.0)).collect::<Vec<_>>().join(", ");
        println!("{:10} {:>4.0}  wins {:>2} loses {:>2} | best: {} | worst: {}", a.def().name, mean * 100.0, can.iter().filter(|c| c.0 > 0.15).count(), can.iter().filter(|c| c.0 < -0.15).count(), show(&s[..3]), show(&s[s.len() - 3..]));
    }
}

/// How long a game may take, so that all of them are done in a minute or two.
const MINUTES: u32 = 15;

/// `only`: two first letters, as in "AB" for Anvil and Bloom; nothing for everyone against everyone.
fn games(rounds: u64, only: &str) {
    let fields: Vec<_> = maps::all().iter().filter(|m| m.land.starts.len() == 2 && m.mode == faultline::rules::Mode::Battle).map(|m| m.land.clone()).collect();
    let mut jobs = Vec::new();
    for a in People::ALL {
        for b in People::ALL.into_iter().filter(|b| *b != a) {
            let first = |p: People| p.name().trim_start_matches("THE ").chars().next().unwrap_or(' ');
            if !only.is_empty() && !(only.contains(first(a)) && only.contains(first(b))) {
                continue;
            }
            for x in 0..plans::of(a).count() as u8 {
                for n in 0..rounds {
                    // (Everyone meets different ones, the same each time this is run.)
                    let y = ((x as u64 * 5 + n * 3 + a as u64 * 2 + b as u64 * 7 + 1) % plans::of(b).count() as u64) as u8;
                    jobs.push((a, x, b, y, n));
                }
            }
        }
    }
    let out = spread(&jobs, |(a, x, b, y, n)| {
        let land = fields[(*n as usize + *x as usize) % fields.len()].clone();
        let (won, s, w) = game(land, &[(*a, Level::Brutal, *x), (*b, Level::Brutal, *y)], (n + *x as u64) % 2 == 1, n * 77 + *x as u64 * 13 + *y as u64, MINUTES);
        // (Nobody won in time: whoever has clearly more of an army would have.)
        let army = [0, 1].map(|p| w.players[p].tale.line.last().map_or(0, |l| l.0));
        let won = if won < 2 { won } else if army[0] > army[1] * 3 / 2 { 0 } else if army[1] > army[0] * 3 / 2 { 1 } else { won };
        // (Who was made is who fell and who is left.)
        let tales = [0u8, 1].map(|p| {
            let mut t = w.players[p as usize].tale.clone();
            for b in w.mine(p).filter(|b| b.alive() && b.kind.is_army()) {
                match t.dead.iter_mut().find(|d| d.0 == b.kind) {
                    Some(d) => d.1 += 1,
                    None => t.dead.push((b.kind, 1)),
                }
            }
            t
        });
        (won, s, tales)
    });
    let mut table = std::collections::BTreeMap::<(String, String), (f32, u32)>::new();
    let mut byplan = std::collections::BTreeMap::<String, (f32, u32)>::new();
    let (mut time, mut open, mut first, mut corner) = (Vec::new(), 0, 0.0, 0.0);
    for ((a, x, b, y, n), (won, s, _)) in jobs.iter().zip(&out) {
        let v = match won { 0 => 1.0, 1 => 0.0, _ => { open += 1; 0.5 } };
        time.push(*s);
        first += v;
        corner += if (n + *x as u64) % 2 == 1 { 1.0 - v } else { v };
        let e = table.entry((a.name().into(), b.name().into())).or_default();
        (e.0, e.1) = (e.0 + v, e.1 + 1);
        for (p, n, v) in [(*a, *x, v), (*b, *y, 1.0 - v)] {
            let e = byplan.entry(format!("{:14} {}", p.name(), plans::of(p).nth(n as usize).unwrap().name)).or_default();
            (e.0, e.1) = (e.0 + v, e.1 + 1);
        }
    }
    // Each pair from both seats, as a table: the row against the column.
    print!("{:14}", "");
    People::ALL.iter().for_each(|b| print!("{:>12}", b.name().trim_start_matches("THE ")));
    println!("{:>12}", "ALL");
    for a in People::ALL {
        let of = |a: People, b: People| table.get(&(a.name().to_string(), b.name().to_string())).copied().unwrap_or_default();
        print!("{:14}", a.name());
        let mut all = (0.0, 0);
        for b in People::ALL {
            let (x, y) = (of(a, b), of(b, a));
            let (won, n) = (x.0 + y.1 as f32 - y.0, x.1 + y.1);
            all = (all.0 + won, all.1 + n);
            if n == 0 { print!("{:>12}", "-") } else { print!("{:>12.0}", won / n as f32 * 100.0) }
        }
        println!("{:>12.0}", all.0 / all.1.max(1) as f32 * 100.0);
    }
    for (p, (won, n)) in byplan {
        println!("{p:34} {:>3.0}% of {n}", won / n as f32 * 100.0);
    }
    println!("the first seat won {:.0}%, the first corner {:.0}%", first / time.len() as f32 * 100.0, corner / time.len() as f32 * 100.0);
    for people in People::ALL {
        print!("{:14} mined/army/workers", people.name());
        for minute in [3, 4, 5, 6, 7, 8] {
            let at = minute * 12 - 1;
            let all: Vec<_> = jobs.iter().zip(&out).flat_map(|(j, o)| [(j.0, &o.2[0]), (j.2, &o.2[1])]).filter(|(p, _)| *p == people).filter_map(|(_, t)| t.line.get(at)).collect();
            let mean = |f: fn(&(u32, u32, u16)) -> f32| all.iter().map(|l| f(l)).sum::<f32>() / all.len().max(1) as f32;
            print!("  {minute}: {:.0}/{:.0}/{:.0}", mean(|l| l.1 as f32), mean(|l| l.0 as f32), mean(|l| l.2 as f32));
        }
        println!();
    }
    // What each kind brought in for its price, against each people: 1.0 is even.
    println!("worth destroyed for each worth made (and its share of the army), against each");
    for people in People::ALL {
        for k in Kind::ALL.iter().copied().filter(|k| k.def().people == people && k.is_army()) {
            let mut line = format!("{:14}", k.def().name);
            for foe in People::ALL {
                let (mut made, mut felled, mut all) = (0.0, 0.0, 0.0);
                for (j, o) in jobs.iter().zip(&out) {
                    for (mine, theirs, t) in [(j.0, j.2, &o.2[0]), (j.2, j.0, &o.2[1])] {
                        if mine == people && theirs == foe {
                            let army = |d: &&(Kind, u16)| d.0.is_army();
                            made += t.dead.iter().filter(|d| d.0 == k).map(|d| d.0.def().worth() * d.1 as f32).sum::<f32>();
                            all += t.dead.iter().filter(army).map(|d| d.0.def().worth() * d.1 as f32).sum::<f32>();
                            felled += t.felled.iter().filter(|d| d.0 == k).map(|d| d.1 as f32).sum::<f32>();
                        }
                    }
                }
                if made > 0.0 { line += &format!("{:>7.2} {:>3.0}%", felled / made, made / all.max(1.0) * 100.0) } else { line += "      -     " }
            }
            println!("{line}");
        }
    }
    time.sort_by(f32::total_cmp);
    println!("minutes: shortest {:.1} middle {:.1} longest {:.1}; not finished {open} of {}", time[0] / 60.0, time[time.len() / 2] / 60.0, time[time.len() - 1] / 60.0, time.len());
}

/// Odd players against bots of a level (3: brutal), one line each: `odd [level]`.
fn odd(level: Option<usize>) {
    use faultline::oddities::{Odd, against};
    let level = Level::ALL[level.unwrap_or(3).min(4)];
    let field = maps::all()[0].land.clone();
    // (Each time another of the bot's plans.)
    let jobs: Vec<(People, Odd, People, u8)> = People::ALL.into_iter().flat_map(|p| Odd::all(p).into_iter().enumerate().flat_map(move |(n, o)| People::ALL.map(|f| (p, o, f, n as u8 % 6)))).collect();
    let out = spread(&jobs, |(p, o, f, plan)| {
        let (won, s, w) = against(field.clone(), *p, *o, (*f, level, *plan), 11, 14);
        (won, s, [w.army(0), w.army(1)], [w.players[0].tale.best, w.players[1].tale.best], w.mine(0).filter(|b| b.kind.is_building()).count())
    });
    for (j, o) in jobs.chunks(People::ALL.len()).zip(out.chunks(People::ALL.len())) {
        print!("{:14} {:<18}", j[0].0.name(), format!("{:?}", j[0].1));
        for (won, s, army, best, houses) in o {
            print!(" | {} {:>4.1} army {:>5}/{:<5} best {:>5}/{:<5} h{:<2}", match won { Some(true) => "WON ", Some(false) => "lost", None => "open" }, s / 60.0, army[0], army[1], best[0], best[1], houses);
        }
        println!();
    }
}

/// One odd player against one bot, told as it goes: people odd people [plan] [level].
fn tale(args: &[String]) {
    use faultline::oddities::{Odd, play};
    let n = |i: usize, d: usize| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (p, f) = (People::ALL[n(0, 0) % People::ALL.len()], People::ALL[n(2, 2) % People::ALL.len()]);
    let all = Odd::all(p);
    let odd = all[n(1, 0) % all.len()];
    println!("{} {odd:?} against {}", p.name(), f.name());
    let seat = |people, i: u8, bot| Some(faultline::world::Seat { people, team: i, start: i, bot });
    let mut w = World::new(maps::all()[0].land.clone(), &[seat(p, 0, None), seat(f, 1, Some((Level::ALL[n(4, 3).min(4)], n(3, 250) as u8)))], 11, faultline::rules::Mode::Battle);
    while w.over.is_none() && w.tick < 14 * 1200 {
        let cmds = play(odd, &w, 0).into_iter().map(|c| (0, c)).collect();
        w.step(cmds);
        for e in &w.events {
            if let faultline::world::Event::Cannot { player: 1, why } = e {
                println!("       {:>5.1}s cannot: {why}", w.seconds());
            }
        }
        if w.tick.is_multiple_of(400) {
            let sum = |p: u8| {
                let mut all = std::collections::BTreeMap::<String, u32>::new();
                for b in w.mine(p) {
                    *all.entry(format!("{}{}", b.kind.def().name, if b.done() { "" } else { "*" })).or_default() += 1;
                }
                all.into_iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", ")
            };
            println!("{:>4.0}s  {:>4}/{:<4} {}\n       {:>4}/{:<4} {}", w.seconds(), w.players[0].ore, w.players[0].flux, sum(0), w.players[1].ore, w.players[1].flux, sum(1));
        }
    }
    println!("over: {:?} at {:.0}s", w.over, w.seconds());
}

/// One game, told as it goes: people plan people plan [map] [seed].
fn watch(args: &[String]) {
    let n = |i: usize, d: usize| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (a, b) = (People::ALL[n(0, 0) % People::ALL.len()], People::ALL[n(2, 1) % People::ALL.len()]);
    let land = maps::all()[n(4, 0)].land.clone();
    let seat = |p, i: u8, plan| Some(faultline::world::Seat { people: p, team: i, start: i, bot: Some((Level::Brutal, plan)) });
    let mut w = World::new(land, &[seat(a, 0, n(1, 0) as u8), seat(b, 1, n(3, 0) as u8)], n(5, 1) as u64, faultline::rules::Mode::Battle);
    let mut no = std::collections::BTreeMap::<(u8, &str), u32>::new();
    let mut spent = std::time::Duration::ZERO;
    while w.over.is_none() && w.tick < 40 * 1200 {
        let t = std::time::Instant::now();
        w.step(vec![]);
        spent += t.elapsed();
        for e in &w.events {
            if let faultline::world::Event::Cannot { player, why } = e {
                *no.entry((*player, *why)).or_default() += 1;
            }
        }
        if w.tick.is_multiple_of(600) {
            for p in 0..2u8 {
                let x = &w.players[p as usize];
                let mut c = std::collections::BTreeMap::<&str, u32>::new();
                for b in w.mine(p).filter(|b| !b.kind.is_worker()) {
                    *c.entry(b.kind.def().name).or_default() += 1;
                }
                println!("{:>5.1} p{p} ore {:>4} flux {:>4} supply {:>3}/{:<3} workers {:>2} mined {:>5} {:?}", w.seconds() / 60.0, x.ore, x.flux, x.used / 2, x.room / 2, w.mine(p).filter(|b| b.kind.is_worker()).count(), x.tale.mined, c);
            }
        }
    }
    println!("{no:?}");
    println!("over: {:?} after {:.1} minutes; {:.3} ms a tick, {} bodies", w.over, w.seconds() / 60.0, spent.as_secs_f64() * 1000.0 / w.tick as f64, w.bodies.len());
}

fn maps_drawn(to: &str) {
    for m in maps::all() {
        let w = World::new(m.land.clone(), &[], 1, m.mode);
        let _ = std::fs::write(format!("{to}/{}.ppm", m.land.name.to_lowercase().replace(' ', "_")), picture(&w));
    }
}

/// The same crowd against itself: neither side of the field may be the better one.
fn sides() {
    let mut all = 0.0;
    for k in fighters() {
        let n = bought(k, 1500.0);
        let s: f32 = (1..=12u64).map(|seed| battle(&[(k, n)], &[(k, n)], Trial { seed: seed * 17, ..Default::default() }).score()).sum::<f32>() / 12.0;
        all += s;
        println!("{:10} {:>5.0}", k.def().name, s * 100.0);
    }
    println!("in all {:.0}", all * 100.0 / fighters().len() as f32);
}

/// The same people with the same build order on both sides: is one corner better than the other?
/// The last step of the ladder with more games: Brutal against Hard, from both corners.
fn step() {
    let land = maps::all()[1].land.clone();
    let mut jobs = Vec::new();
    for p in People::ALL {
        for x in 0..plans::of(p).count() as u8 {
            for (seed, swapped) in [(7, false), (7, true), (19, false), (19, true)] {
                jobs.push((p, x, People::ALL[(x as usize + p as usize + seed as usize / 12) % People::ALL.len()], seed, swapped));
            }
        }
    }
    let won = spread(&jobs, |(p, x, q, seed, swapped)| game(land.clone(), &[(*p, Level::Brutal, *x), (*q, Level::Hard, *x % plans::of(*q).count() as u8)], *swapped, *seed + *x as u64, 25).0 == 0);
    println!("BRUTAL over HARD {} of {}", won.iter().filter(|w| **w).count(), won.len());
}

/// Whether each strength of bot beats the next weaker one, whatever it plays; and those games it lost.
fn levels() {
    let land = maps::all()[1].land.clone();
    let mut jobs = Vec::new();
    for pair in [(Level::Medium, Level::Easy), (Level::Hard, Level::Medium), (Level::Brutal, Level::Hard), (Level::Brutal, Level::Easy)] {
        for p in People::ALL {
            for x in 0..plans::of(p).count() as u8 {
                jobs.push((pair, p, x, People::ALL[(x as usize + p as usize) % People::ALL.len()]));
            }
        }
    }
    let out = spread(&jobs, |((strong, weak), p, x, q)| {
        let other = *x % plans::of(*q).count() as u8;
        let (won, seconds, w) = game(land.clone(), &[(*p, *strong, *x), (*q, *weak, other)], x % 2 == 1, *x as u64 + 3, 25);
        (won, seconds, w.army(0), w.army(1))
    });
    let mut table = std::collections::BTreeMap::<String, [u32; 2]>::new();
    for (((strong, weak), p, x, q), (won, seconds, a, b)) in jobs.iter().zip(&out) {
        let e = table.entry(format!("{} over {}", strong.name(), weak.name())).or_default();
        *e = [e[0] + (*won == 0) as u32, e[1] + 1];
        if *won != 0 {
            println!("{} LOST to {}: {} {} against {}, {seconds:.0}s, army {a}/{b}, winner {won}", strong.name(), weak.name(), p.name(), plans::of(*p).nth(*x as usize).map_or("", |p| p.name), q.name());
        }
    }
    for (k, [won, n]) in table {
        println!("{k:20} {won} of {n}");
    }
}

fn mirror(seed: u64) {
    let fields: Vec<_> = maps::all().iter().filter(|m| m.land.starts.len() == 2 && m.mode == faultline::rules::Mode::Battle).map(|m| m.land.clone()).collect();
    let mut jobs = Vec::new();
    for f in 0..fields.len() {
        for p in People::ALL {
            for x in 0..plans::of(p).count() as u8 {
                for swapped in [false, true] {
                    jobs.push((f, p, x, swapped));
                }
            }
        }
    }
    let out = spread(&jobs, |(f, p, x, swapped)| {
        let (won, _, w) = game(fields[*f].clone(), &[(*p, Level::Brutal, *x), (*p, Level::Brutal, *x)], *swapped, *x as u64 + seed, 10);
        // (After ten minutes the bigger army is as good as the winner here.)
        if won < 2 { won } else { (w.army(1) > w.army(0)) as u8 }
    });
    let mut table = std::collections::BTreeMap::<String, [f32; 3]>::new();
    for ((f, p, _, swapped), won) in jobs.iter().zip(&out) {
        let seat = match won { 0 => 1.0, 1 => 0.0, _ => 0.5 };
        for key in ["ALL".to_string(), fields[*f].name.clone(), p.name().to_string()] {
            let e = table.entry(key).or_default();
            *e = [e[0] + seat, e[1] + if *swapped { 1.0 - seat } else { seat }, e[2] + 1.0];
        }
    }
    for (k, [seat, corner, n]) in table {
        println!("{k:16} first seat {:>3.0}%  first corner {:>3.0}%  of {n}", seat / n * 100.0, corner / n * 100.0);
    }
}

/// The same bot in both corners of every map: what each has gathered after some minutes.
fn corners() {
    for m in maps::all().iter().filter(|m| m.land.starts.len() == 2 && m.mode == faultline::rules::Mode::Battle) {
        for people in People::ALL {
            let runs = spread(&[1u64, 2, 3, 4], |seed| game(m.land.clone(), &[(people, Level::Brutal, 0), (people, Level::Brutal, 0)], false, *seed, 4).2);
            let at = |minute: usize, p: usize| runs.iter().filter_map(|w| w.players[p].tale.line.get(minute * 12 - 1)).map(|l| l.1 as f32).sum::<f32>() / 4.0;
            println!("{:16} {:14} gathered at 1, 2, 3 minutes: {:?} against {:?}", m.land.name, people.name(), [1, 2, 3].map(|i| at(i, 0)), [1, 2, 3].map(|i| at(i, 1)));
        }
    }
}
