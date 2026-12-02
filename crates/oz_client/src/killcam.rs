//! Match awards and selection of a recorded play of the match.

use crate::ClientSet;
use bevy::prelude::*;
use oz_sim::{pov::CameraClip, prelude::*};

/// One player's match, as this machine saw it.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub id: u8,
    pub kills: u32,
    pub heads: u32,
    pub deaths: u32,
    pub longest: f32,
    pub streak: u32,
    pub best_streak: u32,
    pub best_chain: u32,
    chain: u32,
    last_kill: f32,
    pub blasts: u32,
}

/// A scoring play with a complete recording from its actual first-person camera.
pub(crate) struct Highlight {
    pub killer: u8,
    pub title: String,
    pub clip: CameraClip,
    score: f32,
}

#[derive(Clone)]
pub(crate) struct HighlightRequest {
    pub killer: u8,
    pub stamp: f32,
    pub title: String,
    pub score: f32,
    pub deadline: f32,
}

#[derive(Resource, Default)]
pub struct KillCam {
    pub(crate) video_active: bool,
    pub(crate) scene_active: bool,
    pub tallies: Vec<Tally>,
    pub first_blood: Option<u8>,
    pub(crate) request: Option<HighlightRequest>,
    pub(crate) highlight: Option<Highlight>,
}

impl KillCam {
    pub fn playing(&self) -> bool {
        self.video_active || self.scene_active
    }

    pub fn best_play(&self) -> Option<(u8, &str)> {
        self.highlight.as_ref().map(|highlight| (highlight.killer, highlight.title.as_str()))
    }

    pub(crate) fn save_highlight(&mut self, request: HighlightRequest, clip: CameraClip) {
        self.highlight = Some(Highlight { killer: request.killer, title: request.title, clip, score: request.score });
    }

    fn tally(&mut self, id: u8) -> &mut Tally {
        if let Some(at) = self.tallies.iter().position(|t| t.id == id) {
            return &mut self.tallies[at];
        }
        self.tallies.push(Tally { id, ..default() });
        self.tallies.last_mut().expect("just pushed")
    }

    /// The end-of-match awards: (award, player id, why).
    pub fn awards(&self) -> Vec<(&'static str, u8, String)> {
        let mut out = Vec::new();
        let top = |key: &dyn Fn(&Tally) -> f32| self.tallies.iter().filter(|t| key(t) > 0.0).max_by(|a, b| key(a).total_cmp(&key(b)));
        if let Some(t) = top(&|t| t.kills as f32 - t.deaths as f32 * 0.01) {
            out.push(("MVP", t.id, format!("{} KILLS  {} DEATHS", t.kills, t.deaths)));
        }
        if let Some(t) = top(&|t| t.heads as f32) {
            out.push(("SHARPSHOOTER", t.id, format!("{} HEADSHOTS", t.heads)));
        }
        if let Some(t) = top(&|t| t.longest) {
            out.push(("LONGSHOT", t.id, format!("{:.0} M KILL", t.longest)));
        }
        if let Some(t) = top(&|t| if t.best_streak >= 3 { t.best_streak as f32 } else { 0.0 }) {
            out.push(("UNSTOPPABLE", t.id, format!("{} KILL STREAK", t.best_streak)));
        }
        if let Some(t) = top(&|t| if t.best_chain >= 2 { t.best_chain as f32 } else { 0.0 }) {
            out.push(("CHAIN REACTION", t.id, chain_name(t.best_chain).to_string()));
        }
        if let Some(t) = top(&|t| t.blasts as f32) {
            out.push(("DEMOLITIONS", t.id, format!("{} BLAST KILLS", t.blasts)));
        }
        if let Some(t) = top(&|t| if t.kills >= 3 { t.kills as f32 / (t.deaths as f32 + 1.0) } else { 0.0 }) {
            out.push(("SURVIVOR", t.id, format!("{:.1} K/D", t.kills as f32 / t.deaths.max(1) as f32)));
        }
        if let Some(id) = self.first_blood {
            out.push(("FIRST BLOOD", id, "OPENED THE SCORING".to_string()));
        }
        out
    }

}

#[derive(SystemSet, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(crate) struct RecordAwards;

pub struct KillCamPlugin;

impl Plugin for KillCamPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<KillCam>()
            .add_systems(OnExit(MatchPhase::Active), |mut cam: ResMut<KillCam>| *cam = KillCam::default())
            .add_systems(Update, bait.run_if(in_state(MatchPhase::Active)))
            .add_systems(Update, record.in_set(RecordAwards).in_set(ClientSet::Present)
                .run_if(in_state(MatchPhase::Active)).run_if(not(resource_exists::<crate::ServerCapture>)));
    }
}

fn record(
    time: Res<Time>,
    state: Res<MatchState>,
    role: Res<NetRole>,
    clock: Res<oz_sim::net::ServerClock>,
    mut cam: ResMut<KillCam>,
    mut events: EventReader<FxEvent>,
    players: Query<(&Player, &Transform, Has<LocalPlayer>, Has<Bot>)>,
) {
    let now = time.elapsed_secs();
    if !matches!(state.phase, Phase::Live | Phase::Won) {
        events.clear();
        return;
    }
    for event in events.read() {
        let FxEvent::Killed { victim, by, head, blast } = *event else { continue };
        cam.tally(victim).deaths += 1;
        cam.tally(victim).streak = 0;
        if victim == by {
            continue;
        }
        let killer = players.iter().find(|(player, ..)| player.id == by);
        let victim = players.iter().find(|(player, ..)| player.id == victim);
        let distance = victim.zip(killer).map_or(0.0, |((_, from, ..), (_, to, ..))| from.translation.distance(to.translation));
        cam.first_blood.get_or_insert(by);
        let t = cam.tally(by);
        t.kills += 1;
        t.heads += u32::from(head);
        t.blasts += u32::from(blast);
        t.longest = t.longest.max(distance);
        t.streak += 1;
        t.best_streak = t.best_streak.max(t.streak);
        t.chain = if now - t.last_kill < 4.5 { t.chain + 1 } else { 1 };
        t.last_kill = now;
        t.best_chain = t.best_chain.max(t.chain);
        let (chain, streak) = (t.chain, t.streak);
        if !killer.is_some_and(|(_, _, local, bot)| local || bot && *role != NetRole::Client) {
            continue;
        }
        let score = 1.0 + f32::from(u8::from(head)) * 0.6 + (chain - 1) as f32 * 1.6 + distance / 40.0 + f32::from(u8::from(streak >= 5)) * 0.5;
        if cam.highlight.as_ref().is_some_and(|play| play.score >= score) || cam.request.as_ref().is_some_and(|request| request.score >= score) {
            continue;
        }
        let title = if chain >= 2 {
            chain_name(chain).to_string()
        } else if distance > 45.0 {
            format!("{distance:.0} M {}", if head { "HEADSHOT" } else { "LONGSHOT" })
        } else if head {
            "HEADSHOT".to_string()
        } else if blast {
            "BLAST KILL".to_string()
        } else {
            "TAKEDOWN".to_string()
        };
        let stamp = if *role == NetRole::Client { clock.now(now) } else { now };
        cam.request = Some(HighlightRequest { killer: by, stamp, title, score, deadline: now + 0.8 });
    }
}

fn chain_name(chain: u32) -> &'static str {
    match chain {
        0 | 1 => "KILL",
        2 => "DOUBLE KILL",
        3 => "TRIPLE KILL",
        4 => "QUAD KILL",
        _ => "RAMPAGE",
    }
}

/// Developer aid: `OPNIX_BAIT=1` drops the local player halfway to the enemy base once the
/// match is live, facing it, so a death (and its kill cam) comes quickly for screenshots.
fn bait(
    map: Res<Map>,
    state: Res<MatchState>,
    mut players: Query<(&Player, &mut Transform, &mut PlayerInput), With<LocalPlayer>>,
    enemies: Query<(&Player, &Transform, &PlayerInput), Without<LocalPlayer>>,
    mut done: Local<bool>,
    (time, mut held): (Res<Time>, Local<f32>),
) {
    if state.phase != Phase::Live || std::env::var("OPNIX_BAIT").is_err() {
        return;
    }
    // Keep at it for the first moments: the match's own spawn can land after the first frame.
    if *done {
        *held += time.delta_secs();
        if *held > 1.5 {
            return;
        }
    }
    let Ok((me, mut transform, mut input)) = players.single_mut() else { return };
    // `OPNIX_BAIT=close`: a dozen metres in front of the nearest enemy instead, in its sights.
    if std::env::var("OPNIX_BAIT").is_ok_and(|v| v == "close") {
        let mine = transform.translation;
        let Some((at, yaw)) = enemies.iter().filter(|(p, ..)| p.team != me.team).map(|(_, t, i)| (t.translation, i.yaw)).min_by(|a, b| a.0.distance(mine).total_cmp(&b.0.distance(mine))) else { return };
        *done = true;
        let ahead = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
        let spot = at + ahead * 12.0;
        transform.translation = map.ground(spot.x, spot.z);
        let to = at - transform.translation;
        input.yaw = f32::atan2(-to.x, -to.z);
        return;
    }
    let (Some(ours), Some(theirs)) = (oz_sim::player::base_centre(&map, me.team), oz_sim::player::base_centre(&map, 1 - me.team.min(1))) else { return };
    *done = true;
    let mid = ours.lerp(theirs, 0.6);
    transform.translation = map.ground(mid.x, mid.y);
    let to = theirs - mid;
    input.yaw = f32::atan2(-to.x, -to.y);
}
