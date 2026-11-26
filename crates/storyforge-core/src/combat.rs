use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{ContentId, DiceRollRequest};

/// A player action available during the minimal duel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatAction {
    /// Cast a repeatable low-power spell.
    CastCantrip,
    /// Spend a first-level slot for a stronger spell.
    CastLeveledSpell,
    /// Consume the duel's one healing item.
    UseItem,
    /// Make a Dexterity escape check.
    AttemptEscape,
}

/// The three terminal outcomes of the duel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatOutcome {
    /// The player reduced the enemy to zero hit points.
    Victory,
    /// The player escaped successfully.
    Escaped,
    /// The enemy reduced the player to zero hit points.
    Defeat,
}

/// Identifies the combatant affected by damage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatTarget {
    /// The player character.
    Player,
    /// The duel opponent.
    Enemy,
}

/// Identifies which combatant made an attack roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CombatActor {
    /// The player character.
    Player,
    /// The duel opponent.
    Enemy,
}

/// Creature type relevant to effects that exclude undead and constructs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DuelCreatureKind {
    /// A creature other than undead or a construct.
    Living,
    /// A beast that can be distinguished from other living targets.
    Beast,
    /// An undead creature.
    Undead,
    /// A construct.
    Construct,
}

/// Encounter facts used by spells that require a visible target in range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuelOpponent {
    /// Opponent's creature type.
    pub kind: DuelCreatureKind,
    /// Current distance from the character; spell effects may increase it.
    pub distance_feet: u16,
    /// Whether the character can see the opponent.
    pub visible: bool,
    /// Whether this opponent has the source-defined magical resistance trait.
    #[serde(default)]
    pub magical_resistance: bool,
}

/// Content-authored setup for one one-versus-one duel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuelSetup {
    /// Stable encounter identifier.
    pub encounter_id: ContentId,
    /// Enemy name shown in the combat panel.
    pub enemy_name: String,
    /// Enemy starting hit points.
    pub enemy_hp: i32,
    /// Enemy armor class.
    pub enemy_ac: u8,
    /// Enemy d20 attack modifier.
    pub enemy_attack_bonus: i8,
    /// Enemy saving throw modifiers keyed by ruleset ability ID.
    ///
    /// Missing abilities are not assumed to have a zero modifier. Spells that
    /// call for an absent save fail before consuming a slot or random numbers.
    #[serde(default)]
    pub enemy_saving_throw_modifiers: BTreeMap<ContentId, i8>,
    /// Enemy damage expression.
    pub enemy_damage: DiceRollRequest,
    /// Targeting facts, when authored for the encounter.
    #[serde(default)]
    pub opponent: Option<DuelOpponent>,
    /// DC used by the player's escape check.
    pub escape_dc: u8,
    /// Scene entered after victory.
    pub victory_target: Option<ContentId>,
    /// Scene entered after escape.
    pub escape_target: Option<ContentId>,
    /// Scene entered after defeat.
    pub defeat_target: Option<ContentId>,
    /// Name of the one healing item available in the duel.
    pub item_name: String,
    /// Hit points restored by the item.
    pub item_heal: i32,
}

/// Runtime state for an active or just-completed duel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatState {
    /// Content setup that defines the encounter.
    pub setup: DuelSetup,
    /// Current enemy hit points.
    pub enemy_hp: i32,
    /// Current round number, beginning at one.
    pub round: u32,
    /// Whether the one-use item remains available.
    pub item_available: bool,
    /// Conditions applied to a combatant and their remaining round duration.
    #[serde(default)]
    pub conditions: Vec<CombatCondition>,
    /// Whether the player has used a bonus action in the current round.
    #[serde(default)]
    pub bonus_action_used: bool,
    /// Whether the next spell cast with an action must be a cantrip.
    #[serde(default)]
    pub bonus_spell_limits_action: bool,
    /// Terminal outcome, when the duel has ended.
    pub outcome: Option<CombatOutcome>,
}

/// One active, ruleset-named condition on a combatant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatCondition {
    /// Combatant affected by the condition.
    pub target: CombatTarget,
    /// Condition identifier supplied by the ruleset.
    pub condition: ContentId,
    /// Remaining duration in combat rounds.
    pub rounds_remaining: u16,
    /// Ability save that can end this condition at the target's turn end.
    #[serde(default)]
    pub ends_on_save: Option<ContentId>,
    /// Save DC captured when the condition was applied.
    #[serde(default)]
    pub save_dc: Option<u8>,
}

impl CombatState {
    /// Creates runtime state from content-authored duel setup.
    #[must_use]
    pub fn from_setup(setup: DuelSetup) -> Self {
        Self {
            enemy_hp: setup.enemy_hp,
            setup,
            round: 1,
            item_available: true,
            conditions: Vec::new(),
            bonus_action_used: false,
            bonus_spell_limits_action: false,
            outcome: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_bonus_action_combat_payload_defaults_to_unused() {
        let setup = DuelSetup {
            encounter_id: ContentId::new("test.encounter").expect("valid encounter ID"),
            enemy_name: "Training Shade".to_owned(),
            enemy_hp: 4,
            enemy_ac: 12,
            enemy_attack_bonus: 2,
            enemy_saving_throw_modifiers: BTreeMap::new(),
            enemy_damage: DiceRollRequest {
                label: "shade damage".to_owned(),
                dice: Vec::new(),
                modifier: 0,
                mode: crate::RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
            },
            escape_dc: 12,
            victory_target: None,
            escape_target: None,
            defeat_target: None,
            item_name: "Tonic".to_owned(),
            opponent: None,
            item_heal: 4,
        };
        let current = CombatState::from_setup(setup);
        let serialized = ron::ser::to_string(&current).expect("combat state should serialize");
        let legacy = serialized
            .replace("bonus_action_used:false,", "")
            .replace("bonus_spell_limits_action:false,", "")
            .replace("enemy_saving_throw_modifiers:{},", "")
            .replace("opponent:None,", "");
        assert_ne!(
            serialized, legacy,
            "the new field should be present in current saves"
        );

        let restored: CombatState =
            ron::from_str(&legacy).expect("legacy combat payload should deserialize");
        assert!(!restored.bonus_action_used);
        assert!(!restored.bonus_spell_limits_action);
        assert!(restored.setup.enemy_saving_throw_modifiers.is_empty());
        assert!(restored.setup.opponent.is_none());
    }

    #[test]
    fn old_opponent_and_condition_payloads_default_new_spell_fields() {
        let opponent: DuelOpponent =
            ron::from_str("(kind: Living, distance_feet: 30, visible: true)")
                .expect("older opponent records omit magical resistance");
        assert!(!opponent.magical_resistance);

        let condition: CombatCondition = ron::from_str(
            "(target: Enemy, condition: \"test.condition.blinded\", rounds_remaining: 10)",
        )
        .expect("older conditions omit their save-ending fields");
        assert_eq!(condition.ends_on_save, None);
        assert_eq!(condition.save_dc, None);
    }
}
