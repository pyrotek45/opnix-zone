//! Custom games: twelve games, every rule of them on a dial, and ready-made mixes.
//!
//! A [`Variant`] is one set of rules: a game and one setting for each [`Opt`]. The table
//! [`OPTIONS`] says what each option is called, what it can be and which games it is for;
//! menus, saved files and the rules themselves all read it, so a new option is one line there
//! and one place that uses it. [`Law`] is the variant turned into numbers for the systems
//! that need them every frame.
//!
//! The games themselves run in [`play`], what lies about on forged maps in [`pads`].

pub mod pads;
pub mod play;
#[cfg(test)]
mod tests;

use crate::state::{MatchState, Rules};
use bevy::prelude::*;
use oz_core::arsenal::GunClass;
use serde::{Deserialize, Serialize};

/// Longest name of a saved variant.
pub const NAME_MAX: usize = 20;
/// Free-for-all: everyone is a team of one, numbered from here (2 means a draw elsewhere).
pub const SOLO: u8 = 3;

/// The games.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Game {
    #[default]
    TeamBattle,
    FreeForAll,
    Flag,
    Hill,
    Core,
    Infection,
    ArmsRace,
    Titan,
    LastStanding,
    Race,
    Domination,
    Demolition,
}

impl Game {
    pub const ALL: [Game; 12] = [
        Game::TeamBattle, Game::FreeForAll, Game::Flag, Game::Hill, Game::Core, Game::Infection,
        Game::ArmsRace, Game::Titan, Game::LastStanding, Game::Race, Game::Domination, Game::Demolition,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Game::TeamBattle => "TEAM BATTLE",
            Game::FreeForAll => "FREE FOR ALL",
            Game::Flag => "CAPTURE THE FLAG",
            Game::Hill => "KING OF THE HILL",
            Game::Core => "HOT CORE",
            Game::Infection => "INFECTION",
            Game::ArmsRace => "ARMS RACE",
            Game::Titan => "TITAN",
            Game::LastStanding => "LAST ONE STANDING",
            Game::Race => "RACE",
            Game::Domination => "DOMINATION",
            Game::Demolition => "SEARCH AND DESTROY",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Game::TeamBattle => "TWO TEAMS. EVERY KILL IS A POINT.",
            Game::FreeForAll => "EVERYONE FOR THEMSELVES. EVERY KILL IS A POINT.",
            Game::Flag => "TAKE THEIR FLAG AND BRING IT HOME TO YOUR STAND.",
            Game::Hill => "STAND ALONE ON THE HILL. EVERY SECOND IS A POINT.",
            Game::Core => "PICK UP THE HOT CORE AND KEEP IT. EVERY SECOND IS A POINT.",
            Game::Infection => "WHOEVER THE INFECTED CATCH JOINS THEM. LAST THE ROUND.",
            Game::ArmsRace => "EVERY KILL HANDS YOU THE NEXT GUN. FINISH THEM ALL TO WIN.",
            Game::Titan => "ONE GIANT AGAINST EVERYONE. BRING IT DOWN TO BECOME IT.",
            Game::LastStanding => "A FEW LIVES EACH. THE LAST ONE UP TAKES THE ROUND.",
            Game::Race => "THROUGH THE GATES IN ORDER. FIRST TO FINISH ITS LAPS WINS.",
            Game::Domination => "TAKE AND HOLD THREE POINTS. HELD POINTS SCORE.",
            Game::Demolition => "ONE LIFE A ROUND. PLANT THE BOMB, OR STOP THEM.",
        }
    }

    /// What a saved file calls it. Never changes.
    pub fn id(self) -> &'static str {
        match self {
            Game::TeamBattle => "team_battle",
            Game::FreeForAll => "free_for_all",
            Game::Flag => "flag",
            Game::Hill => "hill",
            Game::Core => "core",
            Game::Infection => "infection",
            Game::ArmsRace => "arms_race",
            Game::Titan => "titan",
            Game::LastStanding => "last_standing",
            Game::Race => "race",
            Game::Domination => "domination",
            Game::Demolition => "demolition",
        }
    }

    /// The score to win when the setting is NORMAL (0: something else ends it).
    fn normal_score(self) -> u32 {
        match self {
            Game::TeamBattle => 50,
            Game::FreeForAll | Game::Titan => 20,
            Game::Flag => 3,
            Game::Hill | Game::Core => 100,
            Game::Domination => 200,
            Game::Demolition => 4,
            Game::Infection | Game::ArmsRace | Game::LastStanding | Game::Race => 0,
        }
    }

    /// Seconds a match lasts when the setting is NORMAL.
    fn normal_time(self) -> f32 {
        match self {
            Game::Demolition | Game::LastStanding | Game::Infection => 0.0,
            Game::Race => 900.0,
            _ => 600.0,
        }
    }
}

/// Where in the rules editor an option is found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Match,
    Players,
    Weapons,
    Objective,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Match, Tab::Players, Tab::Weapons, Tab::Objective];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Match => "MATCH",
            Tab::Players => "PLAYERS",
            Tab::Weapons => "WEAPONS",
            Tab::Objective => "OBJECTIVE",
        }
    }
}

/// Every rule that can be set. The order is the order in [`OPTIONS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Opt {
    Score,
    Time,
    Rounds,
    Teams,
    Respawn,
    Lives,
    Friendly,
    Streaks,
    Health,
    Regen,
    Damage,
    Vampire,
    HeadsOnly,
    Speed,
    Gravity,
    Jump,
    Radar,
    Loadout,
    Ammo,
    Gear,
    MapGuns,
    Vehicles,
    FlagHome,
    FlagReturn,
    CarrierSpeed,
    CarrierGun,
    HillMove,
    FirstInfected,
    InfectedSpeed,
    InfectedHealth,
    TitanHealth,
    TitanDamage,
    Setback,
    Laps,
}

pub struct OptDef {
    pub opt: Opt,
    /// What a saved file calls it. Never changes.
    pub id: &'static str,
    pub name: &'static str,
    pub help: &'static str,
    pub tab: Tab,
    /// What it can be: how it reads, and the number behind it.
    pub values: &'static [(&'static str, f32)],
    pub default: u8,
    /// The games it means something in; empty for all.
    pub games: &'static [Game],
}

const OFF_ON: &[(&str, f32)] = &[("OFF", 0.0), ("ON", 1.0)];
const NORMAL: f32 = -1.0;

macro_rules! opt {
    ($opt:ident, $id:literal, $name:literal, $help:literal, $tab:ident, $values:expr, $default:literal, [$($game:ident),*]) => {
        OptDef { opt: Opt::$opt, id: $id, name: $name, help: $help, tab: Tab::$tab, values: $values, default: $default, games: &[$(Game::$game),*] }
    };
}

pub static OPTIONS: &[OptDef] = &[
    opt!(Score, "score", "SCORE TO WIN", "The first to reach it wins the match.", Match,
        &[("NORMAL", NORMAL), ("1", 1.0), ("3", 3.0), ("5", 5.0), ("10", 10.0), ("15", 15.0), ("25", 25.0), ("50", 50.0), ("75", 75.0), ("100", 100.0), ("150", 150.0), ("200", 200.0), ("250", 250.0), ("NO LIMIT", 0.0)], 0,
        [TeamBattle, FreeForAll, Flag, Hill, Core, Titan, Domination, Demolition]),
    opt!(Time, "time", "TIME LIMIT", "When it runs out, whoever is ahead wins. Infection: how long a round lasts.", Match,
        &[("NORMAL", NORMAL), ("1 MIN", 60.0), ("2 MIN", 120.0), ("3 MIN", 180.0), ("5 MIN", 300.0), ("8 MIN", 480.0), ("10 MIN", 600.0), ("15 MIN", 900.0), ("20 MIN", 1200.0), ("NO LIMIT", 0.0)], 0, []),
    opt!(Rounds, "rounds", "ROUNDS", "Last one standing: rounds to win. Infection: rounds in a match.", Match,
        &[("1", 1.0), ("2", 2.0), ("3", 3.0), ("5", 5.0), ("7", 7.0), ("10", 10.0)], 2, [Infection, LastStanding]),
    opt!(Teams, "teams", "TEAMS", "Two teams, or everyone for themselves.", Match, OFF_ON, 0, [Hill, Core, ArmsRace, LastStanding]),
    opt!(Respawn, "respawn", "RESPAWN TIME", "Seconds out of the fight after going down.", Match,
        &[("INSTANT", 1.0), ("2 SECONDS", 2.0), ("3 SECONDS", 3.0), ("5 SECONDS", 5.0), ("8 SECONDS", 8.0), ("10 SECONDS", 10.0), ("15 SECONDS", 15.0)], 2,
        [TeamBattle, FreeForAll, Flag, Hill, Core, Infection, ArmsRace, Titan, LastStanding, Race, Domination]),
    opt!(Lives, "lives", "LIVES", "How often each player comes back in a round.", Match,
        &[("1", 1.0), ("2", 2.0), ("3", 3.0), ("5", 5.0), ("10", 10.0)], 2, [LastStanding]),
    opt!(Friendly, "friendly_fire", "FRIENDLY FIRE", "Your shots hurt your own team too.", Match, OFF_ON, 0, [TeamBattle, Flag, Hill, Core, LastStanding, Domination, Demolition]),
    opt!(Streaks, "streaks", "KILLSTREAKS", "Rewards for kills in a row: scans, drones, strikes.", Match, OFF_ON, 0, []),
    opt!(Health, "health", "HEALTH", "How much everyone can take.", Players,
        &[("10%", 0.1), ("25%", 0.25), ("50%", 0.5), ("75%", 0.75), ("100%", 1.0), ("150%", 1.5), ("200%", 2.0), ("300%", 3.0), ("500%", 5.0)], 4, []),
    opt!(Regen, "regen", "SELF REPAIR", "How fast damage mends by itself.", Players, &[("NONE", 0.0), ("SLOW", 0.5), ("NORMAL", 1.0), ("FAST", 3.0)], 2, []),
    opt!(Damage, "damage", "DAMAGE", "How hard every weapon hits.", Players,
        &[("25%", 0.25), ("50%", 0.5), ("75%", 0.75), ("100%", 1.0), ("125%", 1.25), ("150%", 1.5), ("200%", 2.0), ("300%", 3.0), ("ONE HIT", 1000.0)], 3, []),
    opt!(Vampire, "vampire", "VAMPIRE", "Part of the damage you do repairs you.", Players, &[("OFF", 0.0), ("25%", 0.25), ("50%", 0.5), ("100%", 1.0)], 0, []),
    opt!(HeadsOnly, "heads_only", "HEADSHOTS ONLY", "Bullets only count on the head.", Players, OFF_ON, 0, []),
    opt!(Speed, "speed", "SPEED", "How fast everyone moves.", Players, &[("60%", 0.6), ("80%", 0.8), ("100%", 1.0), ("120%", 1.2), ("150%", 1.5), ("200%", 2.0)], 2, []),
    opt!(Gravity, "gravity", "GRAVITY", "How hard the ground pulls.", Players, &[("30%", 0.3), ("50%", 0.5), ("75%", 0.75), ("100%", 1.0), ("150%", 1.5), ("200%", 2.0)], 3, []),
    opt!(Jump, "jump", "JUMP HEIGHT", "How high a jump goes.", Players, &[("50%", 0.5), ("100%", 1.0), ("150%", 1.5), ("200%", 2.0), ("300%", 3.0), ("500%", 5.0)], 1, []),
    opt!(Radar, "radar", "RADAR", "What the radar shows of the other side.", Players, &[("DARK", -1.0), ("NORMAL", 0.0), ("EVERYONE", 1.0)], 1, []),
    opt!(Loadout, "loadout", "WEAPONS", "What everyone carries.", Weapons,
        &[("OWN CLASS", 0.0), ("PISTOLS", 1.0), ("SMGS", 2.0), ("SHOTGUNS", 3.0), ("RIFLES", 4.0), ("SNIPERS", 5.0), ("MACHINE GUNS", 6.0), ("LAUNCHERS", 7.0), ("BARE HANDS", 8.0), ("RANDOM EVERY LIFE", 9.0), ("SCAVENGE", 10.0)], 0,
        [TeamBattle, FreeForAll, Flag, Hill, Core, Infection, Titan, LastStanding, Race, Domination, Demolition]),
    opt!(Ammo, "ammo", "AMMUNITION", "Bottomless: spares never run out. Endless: no reloading either.", Weapons, &[("NORMAL", 0.0), ("BOTTOMLESS", 1.0), ("ENDLESS", 2.0)], 0, []),
    opt!(Gear, "gear", "GRENADES AND GEAR", "None, what your class carries, or as many as you like.", Weapons, &[("NONE", 0.0), ("NORMAL", 1.0), ("ENDLESS", 2.0)], 1, []),
    opt!(MapGuns, "map_guns", "PADS ON THE MAP", "Weapon, ammo and power pads placed in Forge.", Weapons, OFF_ON, 1, []),
    opt!(Vehicles, "vehicles", "VEHICLES", "Those placed in Forge, or some at every base where the map has room.", Weapons,
        &[("NONE", 0.0), ("AS ON THE MAP", 1.0), ("JEEPS", 2.0), ("ARMOUR", 3.0), ("HELICOPTERS", 4.0), ("ALL KINDS", 5.0)], 1, []),
    opt!(FlagHome, "flag_home", "OWN FLAG AT HOME", "You only score while your own flag is on its stand.", Objective, OFF_ON, 0, [Flag]),
    opt!(FlagReturn, "flag_return", "DROPPED FLAG", "How a flag lying on the ground gets home.", Objective, &[("TOUCH IT", 0.0), ("AFTER 10 SECONDS", 10.0), ("AFTER 30 SECONDS", 30.0)], 0, [Flag]),
    opt!(CarrierSpeed, "carrier_speed", "CARRIER SPEED", "How fast you are with it in your hands.", Objective, &[("60%", 0.6), ("80%", 0.8), ("90%", 0.9), ("100%", 1.0), ("120%", 1.2)], 2, [Flag, Core]),
    opt!(CarrierGun, "carrier_gun", "CARRIER CAN SHOOT", "Or needs both hands for it.", Objective, OFF_ON, 1, [Flag, Core]),
    opt!(HillMove, "hill_move", "HILL MOVES", "How often the hill goes somewhere else.", Objective, &[("NEVER", 0.0), ("EVERY 20 S", 20.0), ("EVERY 45 S", 45.0), ("EVERY 90 S", 90.0)], 2, [Hill]),
    opt!(FirstInfected, "first_infected", "FIRST INFECTED", "How many start a round infected.", Objective, &[("1", 1.0), ("2", 2.0), ("3", 3.0), ("A THIRD", -3.0)], 0, [Infection]),
    opt!(InfectedSpeed, "infected_speed", "INFECTED SPEED", "How fast the infected are.", Objective, &[("90%", 0.9), ("100%", 1.0), ("115%", 1.15), ("130%", 1.3), ("160%", 1.6)], 2, [Infection]),
    opt!(InfectedHealth, "infected_health", "INFECTED HEALTH", "How much the infected can take.", Objective, &[("50%", 0.5), ("100%", 1.0), ("150%", 1.5), ("250%", 2.5)], 1, [Infection]),
    opt!(TitanHealth, "titan_health", "TITAN HEALTH", "How much the titan can take.", Objective, &[("200%", 2.0), ("400%", 4.0), ("600%", 6.0), ("1000%", 10.0)], 1, [Titan]),
    opt!(TitanDamage, "titan_damage", "TITAN DAMAGE", "How hard the titan hits.", Objective, &[("100%", 1.0), ("150%", 1.5), ("200%", 2.0), ("400%", 4.0)], 1, [Titan]),
    opt!(Setback, "setback", "MELEE SETS BACK", "Going down to a melee strike costs you a gun.", Objective, OFF_ON, 1, [ArmsRace]),
    opt!(Laps, "laps", "LAPS", "Times round all the gates.", Objective, &[("1", 1.0), ("2", 2.0), ("3", 3.0), ("5", 5.0), ("10", 10.0)], 2, [Race]),
];

impl OptDef {
    /// Does this option do anything in these rules?
    pub fn shown(&self, variant: &Variant) -> bool {
        // Friendly fire needs friends.
        (self.games.is_empty() || self.games.contains(&variant.game)) && (self.opt != Opt::Friendly || !variant.solo())
    }
}

/// One custom game: which game it is and how every rule is set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Variant {
    pub name: String,
    pub game: Game,
    /// An index into each option's values, in the order of [`OPTIONS`].
    set: Vec<u8>,
}

impl Default for Variant {
    fn default() -> Self {
        Self::of(Game::TeamBattle)
    }
}

impl Variant {
    /// A game as it comes.
    pub fn of(game: Game) -> Self {
        Self { name: game.title().to_string(), game, set: OPTIONS.iter().map(|o| o.default).collect() }
    }

    /// The same with one rule changed to the value reading `label` (left alone if there is none).
    fn with(mut self, opt: Opt, label: &str) -> Self {
        let at = OPTIONS[opt as usize].values.iter().position(|(l, _)| *l == label);
        debug_assert!(at.is_some(), "{opt:?} has no value {label}");
        if let Some(at) = at {
            self.set[opt as usize] = at as u8;
        }
        self
    }

    fn called(mut self, name: &str) -> Self {
        self.name = name.to_string();
        self
    }

    /// Puts anything read from a file or the network back in range.
    pub fn sane(mut self) -> Self {
        self.set.resize(OPTIONS.len(), 0);
        for (value, def) in self.set.iter_mut().zip(OPTIONS) {
            if *value as usize >= def.values.len() {
                *value = def.default;
            }
        }
        self.name = oz_core::forge::clean_title(&self.name);
        self
    }

    pub fn index(&self, opt: Opt) -> usize {
        let def = &OPTIONS[opt as usize];
        self.set.get(opt as usize).map_or(def.default as usize, |v| (*v as usize).min(def.values.len() - 1))
    }

    pub fn label(&self, opt: Opt) -> &'static str {
        OPTIONS[opt as usize].values[self.index(opt)].0
    }

    pub fn value(&self, opt: Opt) -> f32 {
        OPTIONS[opt as usize].values[self.index(opt)].1
    }

    pub fn is_on(&self, opt: Opt) -> bool {
        self.value(opt) > 0.0
    }

    /// Moves a rule along its values, going round at the ends.
    pub fn step(&mut self, opt: Opt, step: i8) {
        let count = OPTIONS[opt as usize].values.len() as i32;
        let next = (self.index(opt) as i32 + step as i32).rem_euclid(count) as u8;
        if let Some(value) = self.set.get_mut(opt as usize) {
            *value = next;
        }
    }

    pub fn is_default(&self, opt: Opt) -> bool {
        self.index(opt) == OPTIONS[opt as usize].default as usize
    }

    /// Everyone against everyone.
    pub fn solo(&self) -> bool {
        match self.game {
            Game::FreeForAll | Game::Race => true,
            Game::Hill | Game::Core | Game::ArmsRace | Game::LastStanding => !self.is_on(Opt::Teams),
            _ => false,
        }
    }

    /// Points belong to players rather than to two fixed teams.
    pub fn tallied(&self) -> bool {
        self.solo() || matches!(self.game, Game::Infection | Game::Titan)
    }

    pub fn score_limit(&self) -> u32 {
        match self.value(Opt::Score) {
            v if v == NORMAL => self.game.normal_score(),
            v => v as u32,
        }
    }

    pub fn time_limit(&self) -> f32 {
        match self.value(Opt::Time) {
            v if v == NORMAL => self.game.normal_time(),
            v => v,
        }
    }

    /// Infection: how long the survivors have to last.
    pub fn round_time(&self) -> f32 {
        match self.value(Opt::Time) {
            v if v == NORMAL => 150.0,
            v => v,
        }
    }

    /// Writes the variant into the rules every other system reads.
    pub fn apply(&self, rules: &mut Rules) {
        rules.score_limit = self.score_limit();
        rules.time_limit = if self.game == Game::Infection { 0.0 } else { self.time_limit() };
        rules.respawn_seconds = self.value(Opt::Respawn);
        rules.domination = self.game == Game::Domination;
        rules.bomb = self.game == Game::Demolition;
        rules.loot = self.weapons() == Weapons::Scavenge;
        rules.team_revives = false;
        rules.pvp = true;
        rules.custom = Some(self.clone());
    }

    pub fn weapons(&self) -> Weapons {
        if self.game == Game::ArmsRace {
            return Weapons::Ladder;
        }
        match self.value(Opt::Loadout) as u8 {
            1 => Weapons::Only(GunClass::Pistol),
            2 => Weapons::Only(GunClass::Smg),
            3 => Weapons::Only(GunClass::Shotgun),
            4 => Weapons::Only(GunClass::Rifle),
            5 => Weapons::Only(GunClass::Sniper),
            6 => Weapons::Only(GunClass::Lmg),
            7 => Weapons::Only(GunClass::Launcher),
            8 => Weapons::Hands,
            9 => Weapons::Random,
            10 => Weapons::Scavenge,
            _ => Weapons::Own,
        }
    }

    pub fn law(&self) -> Law {
        Law {
            on: true,
            solo: self.solo(),
            // Domination and the bomb score by themselves; the rest are scored in `play`.
            kills_score: self.game == Game::TeamBattle,
            damage: self.value(Opt::Damage),
            heads_only: self.is_on(Opt::HeadsOnly),
            friendly: self.is_on(Opt::Friendly) && !self.solo(),
            vampire: self.value(Opt::Vampire),
            titan_damage: if self.game == Game::Titan { self.value(Opt::TitanDamage) } else { 1.0 },
        }
    }

    /// The rules that differ from the game as it comes, for a line under its name.
    pub fn changes(&self) -> Vec<String> {
        OPTIONS.iter().filter(|o| o.shown(self) && !self.is_default(o.opt)).map(|o| format!("{} {}", o.name, self.label(o.opt))).collect()
    }

    /// As text, one setting a line, by names that stay the same between versions.
    pub fn to_text(&self) -> String {
        let mut out = format!("name = {}\ngame = {}\n", self.name, self.game.id());
        for def in OPTIONS.iter().filter(|d| !self.is_default(d.opt)) {
            out += &format!("{} = {}\n", def.id, self.label(def.opt));
        }
        out
    }

    /// Reads [`Self::to_text`]; what it does not know is left as it comes. `None` without a game.
    pub fn from_text(text: &str) -> Option<Self> {
        let lines: Vec<(&str, &str)> = text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect();
        let find = |key: &str| lines.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
        let game = Game::ALL.into_iter().find(|g| Some(g.id()) == find("game"))?;
        let mut variant = Variant::of(game);
        if let Some(name) = find("name") {
            variant.name = name.to_string();
        }
        for (i, def) in OPTIONS.iter().enumerate() {
            if let Some(at) = find(def.id).and_then(|v| def.values.iter().position(|(l, _)| *l == v)) {
                variant.set[i] = at as u8;
            }
        }
        Some(variant.sane())
    }
}

/// What everyone carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Weapons {
    Own,
    Only(GunClass),
    Hands,
    Random,
    Scavenge,
    /// Arms race: the gun the player has got to.
    Ladder,
}

/// What a hit does under these rules; kept in [`CustomState`] so whatever deals damage has it
/// at hand. The default changes nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Law {
    pub on: bool,
    pub solo: bool,
    /// A kill is a point for the team.
    pub kills_score: bool,
    /// 0: nobody can be hurt at all.
    pub damage: f32,
    pub heads_only: bool,
    pub friendly: bool,
    pub vampire: f32,
    pub titan_damage: f32,
}

impl Default for Law {
    fn default() -> Self {
        Self { on: false, solo: false, kills_score: true, damage: 1.0, heads_only: false, friendly: false, vampire: 0.0, titan_damage: 1.0 }
    }
}

/// Ready-made games, one for every mood.
pub fn presets() -> Vec<Variant> {
    use Game as G;
    use Opt as O;
    let of = Variant::of;
    vec![
        of(G::TeamBattle),
        of(G::FreeForAll),
        of(G::Flag),
        of(G::Hill),
        of(G::Core),
        of(G::Infection),
        of(G::ArmsRace),
        of(G::Titan),
        of(G::LastStanding),
        of(G::Race),
        of(G::Domination),
        of(G::Demolition),
        of(G::TeamBattle).called("BLAST PIT").with(O::Loadout, "LAUNCHERS").with(O::Ammo, "BOTTOMLESS").with(O::Jump, "200%").with(O::Gravity, "75%"),
        of(G::TeamBattle).called("MOON SNIPERS").with(O::Loadout, "SNIPERS").with(O::Gravity, "30%").with(O::Jump, "150%").with(O::Ammo, "BOTTOMLESS"),
        of(G::FreeForAll).called("ONE SHOT").with(O::Loadout, "PISTOLS").with(O::Damage, "ONE HIT").with(O::Gear, "NONE").with(O::Radar, "DARK"),
        of(G::TeamBattle).called("TRUE AIM").with(O::HeadsOnly, "ON").with(O::Loadout, "RIFLES").with(O::Gear, "NONE"),
        of(G::FreeForAll).called("BARE KNUCKLES").with(O::Loadout, "BARE HANDS").with(O::Speed, "120%").with(O::Gear, "NONE").with(O::Score, "15"),
        of(G::FreeForAll).called("GRAB BAG").with(O::Loadout, "RANDOM EVERY LIFE").with(O::Gear, "ENDLESS").with(O::Respawn, "INSTANT"),
        of(G::TeamBattle).called("IRON GIANTS").with(O::Health, "300%").with(O::Speed, "80%").with(O::Loadout, "MACHINE GUNS").with(O::Ammo, "ENDLESS"),
        of(G::TeamBattle).called("BLOOD OIL").with(O::Vampire, "100%").with(O::Regen, "NONE").with(O::Health, "150%"),
        of(G::TeamBattle).called("MOTOR POOL").with(O::Vehicles, "ALL KINDS").with(O::Loadout, "LAUNCHERS").with(O::Speed, "120%"),
        of(G::Flag).called("RUSH THE FLAG").with(O::CarrierSpeed, "120%").with(O::Speed, "120%").with(O::Respawn, "2 SECONDS").with(O::Score, "5"),
        of(G::Hill).called("RESTLESS HILL").with(O::HillMove, "EVERY 20 S").with(O::Teams, "ON").with(O::Loadout, "SHOTGUNS"),
        of(G::Core).called("HEAVY CORE").with(O::CarrierSpeed, "60%").with(O::CarrierGun, "OFF").with(O::Teams, "ON"),
        of(G::Infection).called("OUTBREAK").with(O::FirstInfected, "3").with(O::InfectedSpeed, "130%").with(O::InfectedHealth, "50%").with(O::Loadout, "SHOTGUNS"),
        of(G::Titan).called("COLOSSUS").with(O::TitanHealth, "1000%").with(O::TitanDamage, "400%").with(O::Speed, "120%"),
        of(G::LastStanding).called("NO SECOND CHANCE").with(O::Lives, "1").with(O::Regen, "NONE").with(O::Rounds, "5"),
        of(G::Race).called("ROCKET FEET").with(O::Speed, "200%").with(O::Jump, "200%").with(O::Gravity, "75%").with(O::Loadout, "BARE HANDS"),
    ]
}

/// What a [`Mark`] is.
pub mod mark {
    pub const FLAG: u8 = 0;
    pub const HILL: u8 = 1;
    pub const CORE: u8 = 2;
    pub const GATE: u8 = 3;

    /// Where a flag or the core is.
    pub const HOME: u8 = 0;
    pub const CARRIED: u8 = 1;
    pub const DROPPED: u8 = 2;
    /// A hill more than one side stands on.
    pub const CONTESTED: u8 = 3;
}

/// A place or a thing the game is about, for everyone to see.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    /// See [`mark`].
    pub kind: u8,
    /// Whose it is, or who holds it ([`crate::objective::NEUTRAL`] for nobody).
    pub team: u8,
    pub at: Vec3,
    /// Where it belongs (a flag's or the core's stand).
    pub home: Vec3,
    pub state: u8,
    pub holder: Option<u8>,
    /// Hills: how far they reach. Dropped things: seconds until they go home.
    pub size: f32,
    /// Which way a gate faces.
    pub yaw: f32,
}

/// Boosts from pads ([`Boost::kind`]).
pub mod boost {
    pub const POWER: u8 = 0;
    pub const HASTE: u8 = 1;
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Boost {
    pub player: u8,
    pub kind: u8,
    pub left: f32,
}

/// Someone went down: what the games score by. Authority only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fallen {
    pub victim: u8,
    pub by: Option<u8>,
    pub melee: bool,
}

/// The state of a custom game, sent with every snapshot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CustomState {
    pub marks: Vec<Mark>,
    /// Points by player (free for all and the like), arms race guns, race gates passed.
    pub tally: Vec<(u8, u16)>,
    /// 1-based; 0 before the first.
    pub round: u8,
    /// Seconds left in an infection round, until a hill moves, or until the next round.
    pub timer: f32,
    /// The round is decided and the next has not begun.
    pub resting: bool,
    pub wins: [u8; 2],
    /// Last one standing: lives left by player.
    pub lives: Vec<(u8, u8)>,
    pub boosts: Vec<Boost>,
    /// The titan.
    pub titan: Option<u8>,
    /// Who won, where a player does and not a team.
    pub champion: Option<u8>,

    /// The rules of a hit (every machine works it out from the rules).
    #[serde(skip)]
    pub law: Law,
    #[serde(skip)]
    pub fallen: Vec<Fallen>,
    /// Repairs owed by [`Law::vampire`]: (player, how much).
    #[serde(skip)]
    pub owed: Vec<(u8, f32)>,
    /// Guns in an arms race: whoever has made this many points is down to bare hands.
    #[serde(skip)]
    pub rungs: u16,
    /// The hit being dealt right now is a melee strike.
    #[serde(skip)]
    pub melee: bool,
}

impl CustomState {
    pub fn points(&self, player: u8) -> u16 {
        self.tally.iter().find(|(id, _)| *id == player).map_or(0, |(_, n)| *n)
    }

    pub(crate) fn add(&mut self, player: u8, by: i32) {
        let add = |n: u16| (n as i32 + by).clamp(0, u16::MAX as i32) as u16;
        match self.tally.iter_mut().find(|(id, _)| *id == player) {
            Some((_, n)) => *n = add(*n),
            None => self.tally.push((player, add(0))),
        }
    }

    pub fn boosted(&self, player: u8, kind: u8) -> bool {
        self.boosts.iter().any(|b| b.player == player && b.kind == kind)
    }

    pub fn carrying(&self, player: u8) -> Option<&Mark> {
        self.marks.iter().find(|m| m.state == mark::CARRIED && m.holder == Some(player))
    }

    /// The best player so far, and by how much they lead. `None` when nobody has a point.
    pub fn leader(&self) -> Option<(u8, u16)> {
        self.tally.iter().copied().filter(|(_, n)| *n > 0).max_by_key(|(id, n)| (*n, std::cmp::Reverse(*id)))
    }
}

/// How fast a player moves under the rules, over what they would.
pub fn speed(rules: &Rules, state: &MatchState, player: u8, team: u8) -> f32 {
    let custom = &state.custom;
    let boost = if custom.boosted(player, boost::HASTE) { 1.45 } else { 1.0 };
    let Some(v) = rules.custom.as_ref().filter(|_| !rules.forging) else { return boost };
    let mut speed = v.value(Opt::Speed) * boost;
    if custom.carrying(player).is_some() {
        speed *= v.value(Opt::CarrierSpeed);
    }
    if v.game == Game::Infection && team == 1 && custom.round > 0 {
        speed *= v.value(Opt::InfectedSpeed);
    }
    speed
}

/// How much a player can take under the rules.
pub fn health(rules: &Rules, state: &MatchState, player: u8, team: u8, base: f32) -> f32 {
    let Some(v) = rules.custom.as_ref().filter(|_| !rules.forging) else { return base };
    let own = match v.game {
        Game::Infection if team == 1 && state.custom.round > 0 => v.value(Opt::InfectedHealth),
        Game::Titan if state.custom.titan == Some(player) => v.value(Opt::TitanHealth),
        _ => 1.0,
    };
    (base * v.value(Opt::Health) * own).max(1.0)
}

/// May this player fire (their hands may be full)?
pub fn may_shoot(rules: &Rules, state: &MatchState, player: u8, team: u8) -> bool {
    if rules.forging {
        return false;
    }
    let Some(v) = &rules.custom else { return true };
    let full = !v.is_on(Opt::CarrierGun) && state.custom.carrying(player).is_some();
    let claws = v.game == Game::Infection && team == 1 && state.custom.round > 0;
    let out_of_guns = v.weapons() == Weapons::Ladder && state.custom.rungs > 0 && state.custom.points(player) >= state.custom.rungs;
    !(full || claws || out_of_guns || v.weapons() == Weapons::Hands)
}

/// Is `other` someone a player on `team` can hurt?
pub fn foes(state: &MatchState, team: u8, other: u8) -> bool {
    team != other || state.custom.law.friendly
}
