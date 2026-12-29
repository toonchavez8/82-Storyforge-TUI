//! Stable identities and saved hit points for passive encounter allies.

use serde::{Deserialize, Serialize};

/// Stable encounter-local identity for an allied battlefield participant.
///
/// The ID is authored and saved with the encounter. It must not be inferred
/// from the ally's position in the encounter definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AllyId(pub u16);

/// Content-authored defensive profile for an allied encounter participant.
///
/// Allies are separate from social companions: this record supplies only the
/// combat facts needed to place and track an ally in a tactical encounter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuelAllyDefinition {
    /// Stable, nonzero identity within the encounter.
    pub id: AllyId,
    /// Name shown in combat snapshots.
    pub name: String,
    /// Starting and maximum hit points.
    pub hit_points: i32,
    /// Armor Class used by future targeted attack paths.
    pub armor_class: u8,
    /// Position on the encounter axis relative to the player.
    pub position_feet: i32,
}

impl DuelAllyDefinition {
    /// Checks the ally's identity, display name, defensive profile, and position.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.id.0 != 0
            && !self.name.trim().is_empty()
            && self.hit_points > 0
            && self.armor_class > 0
            && (-65_535..=65_535).contains(&self.position_feet)
    }
}

/// Saved hit points for one authored ally in an active encounter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuelAllyState {
    /// Stable identity matching the battlefield definition.
    pub id: AllyId,
    /// Current hit points after resolved attacks.
    pub hit_points: i32,
    /// Saved life state; absent values are inferred from current hit points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub life_state: Option<crate::CombatLifeState>,
}

impl DuelAllyState {
    /// Starts an encounter ally at its authored hit-point maximum.
    #[must_use]
    pub fn from_definition(definition: &DuelAllyDefinition) -> Self {
        Self {
            id: definition.id,
            hit_points: definition.hit_points,
            life_state: Some(crate::CombatLifeState::Conscious),
        }
    }

    /// Returns a life state consistent with current hit points.
    #[must_use]
    pub fn effective_life_state(&self) -> crate::CombatLifeState {
        match (self.hit_points > 0, self.life_state) {
            (true, _) => crate::CombatLifeState::Conscious,
            (false, Some(crate::CombatLifeState::Stable)) => crate::CombatLifeState::Stable,
            (false, _) => crate::CombatLifeState::Downed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ally() -> DuelAllyDefinition {
        DuelAllyDefinition {
            id: AllyId(1),
            name: "Courtyard partner".to_owned(),
            hit_points: 8,
            armor_class: 12,
            position_feet: 5,
        }
    }

    #[test]
    fn ally_definition_rejects_missing_identity_or_combat_profile() {
        let mut definition = ally();
        assert!(definition.is_valid());

        definition.id = AllyId(0);
        assert!(!definition.is_valid());
        definition.id = AllyId(1);
        definition.hit_points = 0;
        assert!(!definition.is_valid());
        definition.hit_points = 8;
        definition.armor_class = 0;
        assert!(!definition.is_valid());
    }

    #[test]
    fn older_ally_state_records_keep_their_stable_identity_and_hit_points() {
        let state: DuelAllyState = ron::from_str("(id: AllyId(2), hit_points: 4)")
            .expect("ally state uses only stable encounter facts");
        assert_eq!(state.id, AllyId(2));
        assert_eq!(state.hit_points, 4);
    }
}
