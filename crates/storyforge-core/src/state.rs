use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    CharacterAggregate, CombatCondition, CombatState, ContentId, Equipment, Inventory, Money,
    PlayerCharacter, Shop, WorldState,
};

mod events;
mod scene;

pub use events::{CombatDamageAdjustment, ExperienceAward, GameEvent};
pub use scene::{
    AbilityCheckDefinition, AbilityCheckTag, CheckResult, SceneCondition, SceneEffect,
    StealthOpeningDefinition, StealthOpeningOutcome,
};

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes fields by reference"
)]
const fn is_zero_u64(value: &u64) -> bool {
    *value == 0
}

/// A condition temporarily hidden by a timed condition and eligible to return
/// when that suppressing condition ends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionSuppression {
    /// The active condition that currently suppresses the saved condition.
    pub suppressor: ContentId,
    /// Exact condition snapshot to restore, including its remaining duration.
    pub condition: CombatCondition,
}

/// Represents the current state of an active game session.
///
/// This structure contains the gameplay state needed to resume or save a run,
/// including character aggregates, inventory, equipment, combat, and world time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameState {
    /// Unspent Foresight rolls, in the order recorded at the last long rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub foresight_rolls: Vec<u8>,
    /// Hit Dice already spent during the current short rest, while it awaits completion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_rest_hit_dice_spent: Option<u8>,
    /// Persistent companion goals and downtime assignments.
    #[serde(default, skip_serializing_if = "crate::CompanionWorldState::is_empty")]
    pub companion_world: crate::CompanionWorldState,
    /// Persistent regional influence, income and travel assets.
    #[serde(default, skip_serializing_if = "crate::RegionalState::is_empty")]
    pub regions: crate::RegionalState,
    /// Optional living-world progress, omitted for campaigns without it.
    #[serde(
        default,
        skip_serializing_if = "crate::simulation::LivingWorldState::is_empty"
    )]
    pub living_world: crate::simulation::LivingWorldState,
    /// Identifier of the scene currently being shown to the player.
    pub active_scene: ContentId,

    /// Index of the currently highlighted choice within the active scene.
    ///
    /// The UI updates this as the player navigates the available options.
    pub selected_choice: usize,

    /// Number of turns that have elapsed since the game started.
    ///
    /// This can be used for gameplay logic, scripting, or analytics.
    pub turn: u64,

    /// Chronological record of gameplay events that have occurred.
    ///
    /// This is useful for debugging, replay systems, or displaying a history
    /// to the player.
    pub event_log: Vec<GameEvent>,

    /// Finished player character installed after creation confirmation.
    pub player_character: Option<PlayerCharacter>,

    /// Ruleset-aware source character aggregate.
    #[serde(default)]
    pub character: Option<CharacterAggregate>,

    /// Seed used by the gameplay random stream.
    #[serde(default)]
    pub rng_seed: u64,

    /// Number of random values already consumed from the gameplay stream.
    #[serde(default)]
    pub rng_counter: u64,

    /// Story flags set by resolved scene effects.
    #[serde(default)]
    pub flags: BTreeMap<String, i32>,

    /// Optional arc progress for campaigns that define progression rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign: Option<Box<crate::CampaignProgress>>,

    /// Scenes entered in order, including the starting scene.
    #[serde(default)]
    pub scene_history: Vec<ContentId>,

    /// Most recent visible ability-check result.
    #[serde(default)]
    pub last_check: Option<CheckResult>,

    /// Active or most recently completed duel state.
    #[serde(default)]
    pub combat: Option<CombatState>,

    /// Conditions suspended by timed effects, retained until their suppressor ends.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_suppressions: Vec<ConditionSuppression>,

    /// Last issued reaction ID. Older saves begin at zero.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub combat_reaction_sequence: u64,

    /// Stack and unique-item inventory owned during gameplay.
    #[serde(default)]
    pub inventory: Inventory,

    /// Equipped unique-item instances.
    #[serde(default)]
    pub equipment: Equipment,

    /// Currency balance in the active campaign's smallest unit.
    #[serde(default)]
    pub money: Money,

    /// Campaign shops and their persistent stock revisions.
    #[serde(default)]
    pub shops: BTreeMap<ContentId, Shop>,

    /// One-time loot containers already collected in this save.
    #[serde(default)]
    pub claimed_loot_containers: BTreeSet<ContentId>,

    /// Named XP rewards already granted during the campaign.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub claimed_experience_awards: BTreeSet<ContentId>,

    /// Persistent quest and objective progress keyed by stable quest ID.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub quests: BTreeMap<ContentId, crate::QuestProgress>,

    /// Scheduled class invitations and attendance results.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub class_sessions: BTreeMap<ContentId, crate::ClassProgress>,

    /// Immutable changes to school cohort scores.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cohort_points: Vec<crate::PointEntry>,

    /// Progress toward school training features.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub training: BTreeMap<ContentId, crate::TrainingProgress>,

    /// Saved puzzle instances, including their generated solutions.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub puzzles: BTreeMap<ContentId, crate::PuzzleProgress>,

    /// Saved preparation choices and completed exam results.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub exams: BTreeMap<ContentId, crate::ExamProgress>,

    /// Persistent NPC relationships and memory occurrences. Older saves start empty.
    #[serde(default, skip_serializing_if = "crate::RelationshipState::is_empty")]
    pub relationships: crate::RelationshipState,

    /// Invitations granted by occupants, keyed by residence. Older saves have none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub residence_invitations: BTreeMap<ContentId, ContentId>,

    /// Persistent faction reputation and leadership. Older saves start with no history.
    #[serde(default, skip_serializing_if = "crate::FactionState::is_empty")]
    pub factions: crate::FactionState,

    /// Party membership and companion resources. Older saves start empty.
    #[serde(default, skip_serializing_if = "crate::CompanionState::is_empty")]
    pub companions: crate::CompanionState,
    /// Investigations and source-specific testimony. Older saves start empty.
    #[serde(default, skip_serializing_if = "crate::SecretState::is_empty")]
    pub secrets: crate::SecretState,

    /// Authored ciphers found during play. Older saves start with none.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub discovered_ciphers: BTreeMap<ContentId, crate::DiscoveredCipher>,

    /// Written ciphers created during this run. Older saves start with none.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub ciphers: BTreeMap<u64, crate::WrittenCipher>,

    /// Recipes the character has learned through campaign content.
    #[serde(default)]
    pub known_recipes: BTreeSet<ContentId>,

    /// Identified item instances. Older saves begin with no identified items.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub identified_magic_items: BTreeSet<crate::ItemInstanceId>,

    /// Conditions that expire on the next scene entry.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scene_conditions: BTreeMap<ContentId, String>,

    /// The creature currently marked as Hunted, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hunted_creature: Option<crate::CreatureTracks>,

    /// Active tracking observation, cleared when another choice or scene is entered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hunted_tracking: Option<crate::HuntedTracking>,

    /// Active scene-local magic sense maintained through concentration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magic_sense: Option<crate::MagicSenseState>,

    /// Last scene-local visual observation, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual_observation: Option<crate::VisualObservation>,

    /// Serializable world, clock, and journey aggregate.
    #[serde(default)]
    pub world: Option<WorldState>,
}

impl GameState {
    /// Creates a new game state starting at the given scene.
    ///
    /// # Parameters
    ///
    /// * `active_scene` - The first scene that should become active.
    ///
    /// # Returns
    ///
    /// A fresh `GameState` where:
    /// - the supplied scene becomes the active scene
    /// - the first choice is selected (`0`)
    /// - the turn counter starts at `0`
    /// - the event log is empty
    /// - inventory and equipment are empty
    #[must_use]
    #[allow(clippy::needless_pass_by_value)]
    pub fn new(active_scene: ContentId) -> Self {
        let scene_history = vec![active_scene.clone()];
        Self {
            foresight_rolls: Vec::new(),
            short_rest_hit_dice_spent: None,
            companion_world: crate::CompanionWorldState::default(),
            regions: crate::RegionalState::default(),
            living_world: crate::simulation::LivingWorldState::default(),
            active_scene,

            // Start by highlighting the first available choice.
            // Should always be valid index into the scene's choice list.
            selected_choice: 0,

            // No turns have elapsed yet.
            // should never decrease
            turn: 0,

            // No gameplay events have occurred yet.
            // Should be ordered chronologically.
            event_log: Vec::new(),

            player_character: None,
            character: None,
            rng_seed: 0,
            rng_counter: 0,
            flags: BTreeMap::new(),
            campaign: None,
            scene_history,
            last_check: None,
            combat: None,
            condition_suppressions: Vec::new(),
            combat_reaction_sequence: 0,
            inventory: Inventory::default(),
            equipment: Equipment::default(),
            money: Money::ZERO,
            shops: BTreeMap::new(),
            claimed_loot_containers: BTreeSet::new(),
            claimed_experience_awards: BTreeSet::new(),
            quests: BTreeMap::new(),
            class_sessions: BTreeMap::new(),
            cohort_points: Vec::new(),
            training: BTreeMap::new(),
            puzzles: BTreeMap::new(),
            exams: BTreeMap::new(),
            relationships: crate::RelationshipState::default(),
            residence_invitations: BTreeMap::new(),
            factions: crate::FactionState::default(),
            companions: crate::CompanionState::default(),
            secrets: crate::SecretState::default(),
            discovered_ciphers: BTreeMap::new(),
            ciphers: BTreeMap::new(),
            known_recipes: BTreeSet::new(),
            identified_magic_items: BTreeSet::new(),
            scene_conditions: BTreeMap::new(),
            hunted_creature: None,
            hunted_tracking: None,
            magic_sense: None,
            visual_observation: None,
            world: None,
        }
    }

    /// Cumulative XP on the installed character, using the legacy sheet as a fallback.
    #[must_use]
    pub fn total_experience(&self) -> Option<u32> {
        self.character
            .as_ref()
            .map(|character| character.experience)
            .or_else(|| {
                self.player_character
                    .as_ref()
                    .map(|character| character.experience)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{AbilityCheckDefinition, GameEvent};
    use crate::CombatActor;

    #[test]
    fn old_ability_check_payload_defaults_to_no_named_skill() {
        let check: AbilityCheckDefinition = ron::from_str(
            "(ability: Intelligence, dc: 12, success_target: None, failure_target: None)",
        )
        .expect("older scene checks omit the optional skill");

        assert_eq!(check.skill, None);
        assert!(check.tags.is_empty());
        assert!(check.stealth.is_none());
    }

    #[test]
    fn stealth_opening_margins_include_both_boundaries() {
        use super::StealthOpeningOutcome::{Detected, Partial, Undetected};
        assert_eq!(super::StealthOpeningOutcome::from_totals(9, 10), Detected);
        assert_eq!(super::StealthOpeningOutcome::from_totals(10, 10), Partial);
        assert_eq!(super::StealthOpeningOutcome::from_totals(14, 10), Partial);
        assert_eq!(
            super::StealthOpeningOutcome::from_totals(15, 10),
            Undetected
        );
        assert_eq!(
            super::StealthOpeningOutcome::from_totals(i16::MAX, i16::MIN),
            Undetected
        );
    }

    #[test]
    fn old_movement_events_default_to_legacy_full_turn_movement() {
        let event: GameEvent = ron::from_str(
            "CombatMoved(actor: Player, previous_distance_feet: 15, current_distance_feet: 45)",
        )
        .expect("older movement events omit their spent movement value");

        assert!(matches!(
            event,
            GameEvent::CombatMoved {
                actor: CombatActor::Player,
                movement_spent_feet: None,
                ..
            }
        ));
    }

    #[test]
    fn old_rest_event_defaults_to_no_exhaustion_and_no_provisions() {
        let event: GameEvent = ron::from_str(
            "Rested(hp: 8, resources: {}, spell_slots: {}, temporary_spell_slots: {})",
        )
        .expect("older rest events omit exhaustion and provision snapshots");

        assert!(matches!(
            event,
            GameEvent::Rested {
                previous_exhaustion_levels: None,
                exhaustion_levels: None,
                provisions,
                ..
            } if provisions.is_empty()
        ));
    }
}
