//! Stable identities and independent setup for additional duel opponents.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{CombatLifeState, DuelOpponent};
use crate::{ContentId, DiceRollRequest};

/// Stable encounter-local identity for an opponent beyond the legacy primary opponent.
///
/// The value is authored and serialized with events and saves. It must not be
/// derived from a roster index, because authored response order can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct OpponentId(pub u16);

/// The independent basic attack profile used by one additional opponent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuelOpponentAttack {
    /// Modifier added to the opponent's d20 attack roll.
    pub attack_bonus: i8,
    /// Damage expression rolled after a hit.
    pub damage: DiceRollRequest,
}

/// Content-authored starting data for one opponent beyond the legacy primary.
///
/// The vector of these records on [`super::DuelSetup`] is the authored response
/// order. `id` is the stable identity; it is never inferred from that order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuelOpponentDefinition {
    /// Stable, nonzero identity within this encounter.
    pub id: OpponentId,
    /// Name shown for this opponent in combat.
    pub name: String,
    /// Starting and maximum hit points for this opponent.
    pub hit_points: i32,
    /// Armor class used when this opponent is attacked.
    pub armor_class: u8,
    /// Basic attack used during this opponent's response.
    pub attack: DuelOpponentAttack,
    /// Movement available to this opponent on its response.
    pub movement_speed_feet: u16,
    /// Reach of its basic attack.
    pub attack_range_feet: u16,
    /// Signed position on the encounter axis relative to the player.
    pub position_feet: i32,
    /// Visibility, hostility, size, and other target facts for this opponent.
    pub targeting: DuelOpponent,
    /// Saving throw modifiers keyed by ruleset ability ID.
    #[serde(default)]
    pub saving_throw_modifiers: BTreeMap<ContentId, i8>,
    /// Earlier stable-ID beast target in this authored identical-beast group.
    ///
    /// Missing values keep this beast distinct from every other encounter member.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identical_to: Option<super::CombatTarget>,
}

impl DuelOpponentDefinition {
    /// Checks identity, combat statistics, position, and target-distance consistency.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.id.0 != 0
            && !self.name.trim().is_empty()
            && self.hit_points > 0
            && self.armor_class > 0
            && self.attack.damage.is_valid()
            && self.attack_range_feet >= 5
            && self.movement_speed_feet <= 120
            && (-65_535..=65_535).contains(&self.position_feet)
            && self.position_feet.unsigned_abs() == u32::from(self.targeting.distance_feet)
            && self.targeting.distance_feet >= 5
    }
}

/// Saved hit points and life state for one additional opponent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdditionalOpponentState {
    /// Stable identity matching the encounter setup definition.
    pub id: OpponentId,
    /// Current hit points after resolved attacks.
    pub hit_points: i32,
    /// Saved life state; absent legacy values are inferred from hit points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub life_state: Option<CombatLifeState>,
}

impl AdditionalOpponentState {
    /// Starts an opponent at its authored hit-point maximum.
    #[must_use]
    pub fn from_definition(definition: &DuelOpponentDefinition) -> Self {
        Self {
            id: definition.id,
            hit_points: definition.hit_points,
            life_state: Some(CombatLifeState::Conscious),
        }
    }

    /// Returns a life state consistent with current hit points.
    #[must_use]
    pub fn effective_life_state(&self) -> CombatLifeState {
        match (self.hit_points > 0, self.life_state) {
            (true, _) => CombatLifeState::Conscious,
            (false, Some(CombatLifeState::Stable)) => CombatLifeState::Stable,
            (false, _) => CombatLifeState::Downed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DiceRollRequest, DuelCreatureKind, RollMode};

    fn opponent() -> DuelOpponentDefinition {
        DuelOpponentDefinition {
            id: OpponentId(1),
            name: "Second practice shade".to_owned(),
            hit_points: 12,
            armor_class: 13,
            attack: DuelOpponentAttack {
                attack_bonus: 3,
                damage: DiceRollRequest {
                    label: "practice shade damage".to_owned(),
                    dice: vec![crate::DiceGroup { count: 1, sides: 4 }],
                    modifier: 2,
                    mode: RollMode::Normal,
                    drop_lowest: 0,
                    drop_highest: 0,
                    d20_floor: None,
                },
            },
            movement_speed_feet: 30,
            attack_range_feet: 5,
            position_feet: 10,
            targeting: DuelOpponent {
                kind: DuelCreatureKind::Humanoid,
                distance_feet: 10,
                visible: true,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size: None,
                on_ground: Some(true),
                wearing_shoes: None,
            },
            saving_throw_modifiers: BTreeMap::new(),
            identical_to: None,
        }
    }

    #[test]
    fn opponent_definition_rejects_ids_and_positions_that_cannot_be_replayed() {
        let mut definition = opponent();
        assert!(definition.is_valid());

        definition.id = OpponentId(0);
        assert!(!definition.is_valid());
        definition.id = OpponentId(1);
        definition.position_feet = -15;
        assert!(!definition.is_valid());
    }

    #[test]
    fn old_opponent_definitions_default_to_distinct_beasts() {
        let mut linked = opponent();
        linked.targeting.kind = DuelCreatureKind::Beast;
        linked.identical_to = Some(crate::CombatTarget::Enemy);
        let serialized = ron::ser::to_string(&linked).expect("opponent should serialize");
        let identity_start = serialized
            .find("identical_to:")
            .expect("new opponent definitions serialize their identity link");
        let field_start = serialized[..identity_start]
            .rfind(',')
            .expect("the identity link follows other opponent fields");
        let closing_parenthesis = serialized
            .rfind(')')
            .expect("serialized opponents use a record");
        let legacy = format!(
            "{}{}",
            &serialized[..field_start],
            &serialized[closing_parenthesis..]
        );

        let restored: DuelOpponentDefinition =
            ron::from_str(&legacy).expect("older saves omit identity links");
        assert_eq!(restored.identical_to, None);
    }

    #[test]
    fn old_opponent_state_defaults_life_state_from_hit_points() {
        let state: AdditionalOpponentState = ron::from_str("(id: OpponentId(2), hit_points: 0)")
            .expect("older opponent state omits life state");
        assert_eq!(state.id, OpponentId(2));
        assert_eq!(state.hit_points, 0);
        assert_eq!(state.life_state, None);
        assert_eq!(state.effective_life_state(), CombatLifeState::Downed);
    }
}
