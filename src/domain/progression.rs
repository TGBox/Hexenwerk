//! Pure deterministic campaign progression: wing seals, portal unlocks, and boss state.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// Wing seals required to unlock the Sanctuary Hub's Boss Altar portal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WingSealId {
    /// Seal earned by clearing Wing I: Catacombs.
    Catacombs,
    /// Seal earned by clearing Wing II: Belfry.
    Belfry,
}

impl WingSealId {
    /// Returns the localized German display name for this wing seal.
    #[must_use]
    pub const fn display_name_de(self) -> &'static str {
        match self {
            Self::Catacombs => "Siegel der Katakomben",
            Self::Belfry => "Siegel des Glockenturms",
        }
    }

    /// Returns the originating room identifier for this wing seal.
    #[must_use]
    pub const fn room_id(self) -> &'static str {
        match self {
            Self::Catacombs => "wing_catacombs",
            Self::Belfry => "wing_belfry",
        }
    }
}

/// Persistent hub campaign progress tracking collected seals and boss victory.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignProgress {
    /// Distinct wing seals collected in this run.
    pub collected_seals: BTreeSet<WingSealId>,
    /// True once the Sanctuary Boss has been defeated.
    pub boss_defeated: bool,
}

impl CampaignProgress {
    /// Total number of wing seals required to unlock the Boss Altar.
    pub const TOTAL_SEALS: u8 = 2;

    /// Returns the count of distinct collected wing seals.
    #[must_use]
    pub fn seal_count(&self) -> u8 {
        self.collected_seals.len() as u8
    }

    /// Returns true if `seal` has already been collected.
    #[must_use]
    pub fn has_seal(&self, seal: WingSealId) -> bool {
        self.collected_seals.contains(&seal)
    }

    /// Records `seal` as collected, returning true if it was newly acquired.
    pub fn collect_seal(&mut self, seal: WingSealId) -> bool {
        self.collected_seals.insert(seal)
    }

    /// Returns true if enough wing seals have been gathered to enter a portal.
    #[must_use]
    pub fn is_portal_unlocked(&self, required_seals: u8) -> bool {
        self.seal_count() >= required_seals
    }

    /// Marks the Sanctuary Boss as defeated.
    pub fn mark_boss_defeated(&mut self) {
        self.boss_defeated = true;
    }

    /// Resets all campaign progression for a fresh run.
    pub fn reset(&mut self) {
        self.collected_seals.clear();
        self.boss_defeated = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_collection_is_idempotent_and_unlocks_boss_portal() {
        let mut progress = CampaignProgress::default();
        assert_eq!(progress.seal_count(), 0);
        assert!(progress.is_portal_unlocked(0));
        assert!(!progress.is_portal_unlocked(1));
        assert!(!progress.is_portal_unlocked(2));

        assert!(progress.collect_seal(WingSealId::Catacombs));
        assert!(!progress.collect_seal(WingSealId::Catacombs));
        assert_eq!(progress.seal_count(), 1);
        assert!(progress.has_seal(WingSealId::Catacombs));
        assert!(!progress.is_portal_unlocked(2));

        assert!(progress.collect_seal(WingSealId::Belfry));
        assert_eq!(progress.seal_count(), 2);
        assert!(progress.is_portal_unlocked(2));
    }

    #[test]
    fn boss_defeat_and_reset_update_campaign_state() {
        let mut progress = CampaignProgress::default();
        progress.collect_seal(WingSealId::Catacombs);
        progress.collect_seal(WingSealId::Belfry);
        progress.mark_boss_defeated();
        assert!(progress.boss_defeated);

        progress.reset();
        assert!(!progress.boss_defeated);
        assert_eq!(progress.seal_count(), 0);
        assert!(!progress.has_seal(WingSealId::Catacombs));
    }
}
