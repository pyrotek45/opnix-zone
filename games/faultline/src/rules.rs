//! What a battle is about: the last one standing, holding out against the fault, or whatever the
//! map's own rules say.

use crate::{
    data::{Kind, TICKS},
    land::{Land, Then, When, middle},
    world::{Event, NOBODY, Order, WILD, World, ticks},
};
use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Mode {
    /// Until only one team has buildings.
    #[default]
    Battle,
    /// Together against what comes out of the fault.
    Holdout,
    /// Only the map's own rules decide.
    Story,
}

/// Instead of the team that has won: none has.
pub const DRAW: u8 = 255;
/// Waves to live through.
pub const WAVES: u16 = 15;
const FIRST_WAVE: f32 = 150.0;
const BETWEEN: f32 = 50.0;
/// Whoever has had no headquarters for so long is shown to everyone, so that a lost battle is
/// not drawn out by hiding a hut somewhere.
const HOMELESS_SECONDS: f32 = 90.0;
/// What the first worker costs: without that and without one, nothing more comes.
const WORKER_ORE: u32 = 50;
/// When nobody has gathered, made or broken anything for so long, it is a draw; and said before.
const CALM_SECONDS: f32 = 240.0;
const CALM_WARNING: f32 = 180.0;
/// No map's own rules bring in more when there are so many already.
const BODIES_MOST: usize = 1500;

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Director {
    pub mode: Mode,
    /// For each of the map's rules: how often it has gone off, and when last.
    fired: Vec<(u32, u32)>,
    /// Shown to everyone for a while: where, how wide, until when.
    shown: Vec<(Vec2, f32, u32)>,
    pub wave: u16,
    pub next_wave: u32,
    /// Players there at the start.
    many: u32,
    /// For each player: since what tick they have no headquarters. 0: they have one.
    homeless: Vec<u32>,
    /// A sum over all that anyone has got done, and since what tick it is the same.
    calm: (u32, u32),
}

impl Director {
    pub fn new(mode: Mode, land: &Land) -> Self {
        Self { mode, fired: vec![(0, 0); land.rules.len()], next_wave: ticks(FIRST_WAVE), ..Default::default() }
    }

    pub fn show(&self, sight: &mut [Vec<u8>], tick: u32, w: i32, h: i32) {
        for (at, r, until) in self.shown.iter().filter(|s| s.2 > tick) {
            let _ = until;
            for y in ((at.y - r) as i32).max(0)..((at.y + r) as i32).min(h) {
                for x in ((at.x - r) as i32).max(0)..((at.x + r) as i32).min(w) {
                    if Vec2::new(x as f32, y as f32).distance_squared(*at) < r * r {
                        sight.iter_mut().for_each(|s| s[(y * w + x) as usize] = s[(y * w + x) as usize].max(2));
                    }
                }
            }
        }
    }

    pub fn step(&mut self, w: &mut World) {
        if w.over.is_some() || !w.tick.is_multiple_of(TICKS / 2) {
            return;
        }
        if self.many == 0 {
            self.many = w.players.iter().filter(|p| !p.out).count().max(1) as u32;
        }
        self.rules(w);
        // Whoever has no building left is out. (In a story, whoever has nothing left at all.)
        for p in 0..WILD {
            if w.players[p as usize].out {
                continue;
            }
            let left = if self.mode == Mode::Story { w.mine(p).next().is_some() } else { w.mine(p).any(|b| b.kind.is_building()) };
            if !left {
                w.lose(p);
            }
        }
        if self.mode == Mode::Battle {
            self.expose(w);
        }
        let sides = |in_it: fn(&crate::world::Player) -> bool| {
            let mut teams: Vec<u8> = w.players[..WILD as usize].iter().filter(|p| in_it(p)).map(|p| p.team).collect();
            teams.sort_unstable();
            teams.dedup();
            teams
        };
        let teams = sides(|p| !p.out);
        // (Practice with nobody to fight goes on for as long as whoever plays it likes.)
        let alone = sides(|p| p.people.is_some()).len() < 2 && !teams.is_empty();
        if self.mode == Mode::Battle && !alone {
            self.stalemate(w);
        }
        match self.mode {
            Mode::Battle if teams.len() <= 1 && !alone => w.over = Some(teams.first().copied().unwrap_or(DRAW)),
            Mode::Holdout | Mode::Story if teams.is_empty() => w.over = Some(255),
            Mode::Holdout => self.waves(w, teams[0]),
            _ => {}
        }
    }

    /// Nobody can win any more, or wants to.
    fn stalemate(&mut self, w: &mut World) {
        let done = w.players.iter().map(|p| p.tale.mined + p.tale.drawn + p.tale.made + p.tale.lost + p.tale.broken).sum::<u32>() + w.bodies.iter().filter(|b| b.kind.is_building()).map(|b| 1 + (b.built * 50.0) as u32).sum::<u32>();
        if done != self.calm.0 {
            self.calm = (done, w.tick);
        }
        let long = w.tick - self.calm.1;
        if long >= ticks(CALM_SECONDS) {
            w.over = Some(DRAW);
        } else if (ticks(CALM_WARNING)..ticks(CALM_WARNING) + TICKS / 2).contains(&long) {
            w.events.push(Event::Said("NOTHING HAPPENS ANY MORE. IN A MINUTE IT IS A DRAW".into()));
        }
    }

    fn expose(&mut self, w: &mut World) {
        self.shown.retain(|s| s.2 > w.tick);
        self.homeless.resize(WILD as usize, 0);
        for p in 0..WILD {
            // (One that walks away from everybody, or that nobody can work for any more, is none.)
            let broke = !w.mine(p).any(|b| b.kind.is_worker()) && w.players[p as usize].ore < WORKER_ORE;
            let home = !broke && w.mine(p).any(|b| b.kind.is_hq() && !b.walks());
            let since = &mut self.homeless[p as usize];
            if w.players[p as usize].out || home {
                *since = 0;
                continue;
            }
            if *since == 0 {
                *since = w.tick;
            }
            let long = w.tick - *since;
            if long < ticks(HOMELESS_SECONDS) {
                continue;
            }
            if long < ticks(HOMELESS_SECONDS) + TICKS / 2 {
                w.events.push(Event::Said("A BASE WITHOUT A HEADQUARTERS IS SEEN BY ALL".into()));
            }
            let until = w.tick + TICKS;
            self.shown.extend(w.mine(p).filter(|b| b.kind.is_building()).map(|b| (b.at, b.size() as f32 * 0.5 + 1.0, until)));
        }
    }

    fn waves(&mut self, w: &mut World, team: u8) {
        if self.wave >= WAVES {
            if !w.bodies.iter().any(|b| b.owner == WILD && b.alive()) {
                w.over = Some(team);
            }
            return;
        }
        // Those who came and lost their way go on.
        self.goad(w);
        if w.tick < self.next_wave {
            return;
        }
        self.wave += 1;
        self.next_wave = w.tick + ticks(BETWEEN + self.wave as f32);
        let n = self.wave as u32;
        let mut doors: Vec<Vec2> = w.land.regions.iter().map(|r| middle(r.at)).collect();
        if doors.is_empty() {
            let taken = |p: Vec2| w.bodies.iter().any(|b| b.kind.is_hq() && b.at.distance(p) < 20.0);
            doors = w.land.starts.iter().map(|s| middle(*s)).filter(|p| !taken(*p)).collect();
        }
        if doors.is_empty() {
            doors = vec![Vec2::new(w.land.wide as f32 * 0.5, 4.0)];
        }
        let strength = self.many;
        let mut wave: Vec<(Kind, u32)> = vec![(Kind::Crawler, (3 + n * 2) * strength)];
        if n >= 3 {
            wave.push((Kind::Husk, (n - 1) * strength));
        }
        if n >= 5 {
            wave.push((Kind::Broodling, (n - 3) * strength * 2 / 3));
        }
        if n.is_multiple_of(5) {
            wave.push((Kind::Colossus, (n / 5) * strength.div_ceil(2)));
        }
        // From one side at first, from everywhere later.
        let used = (1 + n as usize / 4).min(doors.len());
        let from = (w.chance() * doors.len() as f32) as usize;
        w.events.push(Event::Said(if self.wave == WAVES { "THE LAST WAVE".into() } else { format!("WAVE {} OF {WAVES}", self.wave) }));
        for (kind, count) in wave {
            for i in 0..count {
                let door = doors[(from + i as usize % used) % doors.len()];
                let off = Vec2::new(w.chance() - 0.5, w.chance() - 0.5) * 9.0;
                let at = if kind.def().flies() { door + off } else { w.paths.0.nearest(door + off) };
                w.add(kind, WILD, at);
            }
        }
        for d in 0..used {
            w.events.push(Event::Ping { player: WILD, at: doors[(from + d) % doors.len()] });
        }
        self.goad(w);
    }

    /// Everyone of the wild without an order goes for the nearest base.
    fn goad(&self, w: &mut World) {
        let bases: Vec<Vec2> = w.bodies.iter().filter(|b| b.kind.is_building() && b.owner < WILD && b.alive()).map(|b| b.at).collect();
        for i in 0..w.bodies.len() {
            let b = &w.bodies[i];
            if b.owner == WILD && b.kind.is_unit() && b.idle() && b.target == 0 {
                let at = b.at;
                if let Some(to) = bases.iter().copied().min_by(|x, y| x.distance_squared(at).total_cmp(&y.distance_squared(at))) {
                    w.give(i, Order::Fight(to, to), false);
                }
            }
        }
    }

    fn rules(&mut self, w: &mut World) {
        let land = w.land.clone();
        for (n, rule) in land.rules.iter().enumerate() {
            let (count, last) = self.fired[n];
            let counts = |p: u8, owner: u8| p == 7 && owner != NOBODY || p == owner;
            let now = match &rule.when {
                When::At(s) => count == 0 && w.seconds() >= *s as f32,
                When::Every(s) => w.tick >= last + ticks((*s).max(1) as f32),
                When::After(r) => count == 0 && self.fired.get(*r as usize).is_some_and(|f| f.0 > 0),
                _ if count > 0 => false,
                When::Enters(p, r) => land.regions.get(*r as usize).is_some_and(|r| w.bodies.iter().any(|b| counts(*p, b.owner) && b.alive() && b.kind.is_unit() && b.at.distance(middle(r.at)) < r.reach as f32)),
                When::Has(p, k, many) => w.bodies.iter().filter(|b| counts(*p, b.owner) && b.kind == *k && b.done() && b.alive()).count() >= *many as usize,
                When::Lost(p, k) => w.tick > TICKS && !w.bodies.iter().any(|b| counts(*p, b.owner) && b.kind == *k && b.alive()),
                When::Gathered(p, hundreds) => w.players.get(*p as usize).is_some_and(|x| x.tale.mined >= *hundreds as u32 * 100),
            };
            if !now {
                continue;
            }
            self.fired[n] = (count + 1, w.tick);
            for t in &rule.then {
                self.happen(w, &land, t);
            }
        }
    }

    fn happen(&mut self, w: &mut World, land: &Land, then: &Then) {
        let region = |r: u8| land.regions.get(r as usize).map(|r| (middle(r.at), r.reach as f32));
        match then {
            Then::Say(words) => w.events.push(Event::Said(words.clone())),
            Then::Spawn { kind, count, owner, region: r, angry } => {
                let Some((at, reach)) = region(*r) else { return };
                if *owner < WILD && w.players.get(*owner as usize).is_none_or(|p| p.out) || !kind.is_unit() {
                    return;
                }
                for _ in 0..(*count).min(60) {
                    if w.bodies.len() > BODIES_MOST {
                        return;
                    }
                    let off = Vec2::new(w.chance() * 2.0 - 1.0, w.chance() * 2.0 - 1.0) * reach * 0.7;
                    let spot = if kind.def().flies() { at + off } else { w.paths.0.nearest(at + off) };
                    let owner = (*owner).min(WILD);
                    w.add(*kind, owner, spot);
                    if *angry {
                        let i = w.bodies.len() - 1;
                        let foes: Vec<Vec2> = w.bodies.iter().filter(|b| b.kind.is_building() && w.hostile(owner, b.owner)).map(|b| b.at).collect();
                        if let Some(to) = foes.into_iter().min_by(|a, b| a.distance_squared(spot).total_cmp(&b.distance_squared(spot))) {
                            w.give(i, Order::Fight(to, to), false);
                        }
                    }
                }
            }
            Then::Give { player, ore, flux } => {
                for p in 0..WILD {
                    if (*player == 7 || *player == p) && !w.players[p as usize].out {
                        w.players[p as usize].ore += *ore as u32 * 10;
                        w.players[p as usize].flux += *flux as u32 * 10;
                    }
                }
            }
            Then::Show(r) => {
                if let Some((at, reach)) = region(*r) {
                    self.shown.push((at, reach + 3.0, w.tick + 10 * TICKS));
                    w.events.push(Event::Shown(at));
                }
            }
            // (A person's team wins; the players' bots may be the other side.)
            Then::Win => w.over = Some(w.players[..WILD as usize].iter().find(|p| !p.out && p.bot.is_none()).or(w.players.first()).map_or(0, |p| p.team)),
            Then::Lose => w.over = Some(255),
        }
    }
}
