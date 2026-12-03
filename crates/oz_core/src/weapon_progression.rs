//! Repeatable weapon upgrades with finite gameplay multipliers.

use serde::{Deserialize, Serialize};

/// The last distinct look an upgraded gun reaches (see [`WeaponProgression::appearance`]).
pub const MAX_APPEARANCE: u8 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpgradeTrack {
    Firepower,
    Capacity,
    Reload,
    Handling,
    Cadence,
    Accuracy,
}

impl UpgradeTrack {
    pub const ALL: [Self; 6] = [Self::Firepower, Self::Capacity, Self::Reload, Self::Handling, Self::Cadence, Self::Accuracy];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Firepower => "DAMAGE",
            Self::Capacity => "CAPACITY",
            Self::Reload => "RELOAD",
            Self::Handling => "HANDLING",
            Self::Cadence => "FIRE RATE",
            Self::Accuracy => "ACCURACY",
        }
    }

    const fn base_price(self) -> u32 {
        match self {
            Self::Firepower => 1400,
            Self::Capacity | Self::Cadence => 1200,
            Self::Reload | Self::Handling => 1000,
            Self::Accuracy => 950,
        }
    }

    pub fn multiplier(self, level: u32) -> f32 {
        let level = level as f32;
        let gain = level / (level + 14.0);
        match self {
            Self::Firepower => 1.0 + 1.35 * (1.0 + level * 0.12).ln(),
            Self::Capacity => 1.0 + 0.9 * gain,
            Self::Reload => 1.0 - 0.52 * gain,
            Self::Handling => 1.0 + 0.75 * gain,
            Self::Cadence => 1.0 - 0.40 * gain,
            Self::Accuracy => 1.0 - 0.43 * gain,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeaponProgression {
    levels: [u32; UpgradeTrack::ALL.len()],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpgradeQuote {
    pub after: WeaponProgression,
    pub cost: u32,
}

impl WeaponProgression {
    pub fn level(self, track: UpgradeTrack) -> u32 {
        self.levels[track as usize]
    }

    pub fn total(self) -> u32 {
        self.levels.into_iter().fold(0u32, u32::saturating_add)
    }

    /// A small set of model variants covers all possible levels: the gun keeps changing
    /// look for a long while, up to [`MAX_APPEARANCE`].
    pub fn appearance(self) -> u8 {
        let level = self.total();
        [1, 5, 12, 24, 45, 70, 100, 140, 190, 250].partition_point(|threshold| *threshold <= level) as u8
    }

    pub fn multiplier(self, track: UpgradeTrack) -> f32 {
        track.multiplier(self.level(track))
    }

    /// Quotes an atomic purchase at today's price, including each successive stage.
    pub fn quote(self, track: UpgradeTrack, count: u8) -> Option<UpgradeQuote> {
        if !matches!(count, 1 | 5) {
            return None;
        }
        let step = self.level(track);
        let total = self.total();
        let mut cost = 0u32;
        let end = step.checked_add(u32::from(count))?;
        for add in 0..u32::from(count) {
            let level = step + add;
            let investment = u64::from(level) * (190 + u64::from(level.max(1).ilog2()) * 45);
            let price = u64::from(track.base_price()) + (u64::from(total) + u64::from(add)) * 75 + investment;
            cost = cost.checked_add(u32::try_from(price).ok()?)?;
        }
        let mut after = self;
        after.levels[track as usize] = end;
        Some(UpgradeQuote { after, cost })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bulk_prices_equal_successive_upgrades_and_effects_stay_finite() {
        let mut progress = WeaponProgression::default();
        let track = UpgradeTrack::Firepower;
        let mut price = 0;
        for _ in 0..5 {
            let quote = progress.quote(track, 1).unwrap();
            price += quote.cost;
            progress = quote.after;
        }
        let bulk = WeaponProgression::default().quote(track, 5).unwrap();
        assert_eq!(progress, bulk.after);
        assert_eq!(price, bulk.cost);
        assert!(progress.quote(track, 1).unwrap().cost > price / 5);
        assert!(progress.quote(track, 0).is_none());
        for track in UpgradeTrack::ALL {
            let value = track.multiplier(u32::MAX);
            assert!(value.is_finite() && value > 0.45 && value < 40.0);
        }
    }
}
