//! Team communication. The authority chooses the marker position and audience.

use crate::{combat::Solid, player::eye_point, prelude::*, weapons::obstruction};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const RANGE: f32 = 65.0;
const COOLDOWN: f32 = 1.5;
const ORDER_TIME: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Signal {
    Ping,
    EnemySpotted,
    Follow,
    MoveHere,
    Hold,
    Ammo,
    Assistance,
    Revive,
    Thanks,
}

impl Signal {
    pub const WHEEL: [Self; 8] = [
        Self::EnemySpotted, Self::MoveHere, Self::Hold, Self::Follow,
        Self::Thanks, Self::Revive, Self::Assistance, Self::Ammo,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Ping => "PING",
            Self::EnemySpotted => "ENEMY SPOTTED",
            Self::Follow => "FOLLOW ME",
            Self::MoveHere => "MOVE HERE",
            Self::Hold => "HOLD POSITION",
            Self::Ammo => "NEED AMMUNITION",
            Self::Assistance => "NEED ASSISTANCE",
            Self::Revive => "REVIVE ME",
            Self::Thanks => "THANKS",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct TeamOrder {
    pub signal: Signal,
    pub by: u8,
    pub at: Vec3,
    expires: f32,
}

#[derive(Resource)]
pub struct TeamSignals {
    next_at: [f32; 256],
    orders: [Option<TeamOrder>; 2],
}

impl Default for TeamSignals {
    fn default() -> Self {
        Self { next_at: [0.0; 256], orders: [None; 2] }
    }
}

impl TeamSignals {
    pub(crate) fn order(&self, team: u8, now: f32) -> Option<TeamOrder> {
        self.orders[usize::from(team.min(1))].filter(|order| order.expires > now)
    }
}

pub fn send_signals(
    time: Res<Time>,
    state: Res<MatchState>,
    map: Res<Map>,
    statics: Res<Statics>,
    players: Query<(&Player, &Transform, &PlayerInput, &Health)>,
    solids: Query<(&Transform, &Solid)>,
    mut commands: EventReader<CommandEvent>,
    mut effects: EventWriter<FxEvent>,
    mut signals: ResMut<TeamSignals>,
) {
    if state.over() || state.phase == Phase::Lobby {
        return;
    }
    let now = time.elapsed_secs();
    for command in commands.read() {
        let PlayerCommand::Signal(signal) = command.command else { continue };
        let Some((player, transform, input, health)) = players.iter().find(|(player, ..)| player.id == command.player) else {
            continue;
        };
        if !health.alive() || now < signals.next_at[usize::from(player.id)] {
            continue;
        }
        signals.next_at[usize::from(player.id)] = now + COOLDOWN;
        let feet = transform.translation;
        let at = if matches!(signal, Signal::Ping | Signal::EnemySpotted | Signal::MoveHere) {
            let eye = eye_point(&statics, feet, input);
            let direction = input.aim_dir();
            if !direction.is_finite() {
                continue;
            }
            let reach = obstruction(&map, &statics, &solids, eye, direction, RANGE);
            eye + direction * reach.clamp(0.0, RANGE)
        } else {
            feet + Vec3::Y * 1.25
        };
        if matches!(signal, Signal::Follow | Signal::MoveHere | Signal::Hold) {
            signals.orders[usize::from(player.team.min(1))] = Some(TeamOrder { signal, by: player.id, at, expires: now + ORDER_TIME });
        }
        effects.write(FxEvent::TeamSignal { team: player.team, by: player.id, signal, at });
    }
}
