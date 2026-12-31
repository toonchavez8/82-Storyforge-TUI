//! Routes events to their state transition handlers in their original order.

use std::collections::{BTreeMap, VecDeque};

use super::super::{
    CombatTarget, GameEvent, GameState, InventoryRules, LootRules, MagicRules, QuestRules,
    RulesetCatalog, can_observe_duel_opponent, clear_orphaned_grapple_pins,
};

mod action_surge;
mod boss_objectives;
mod cleave;
mod combat_movement;
mod combat_state;
mod combat_tactics;
mod combat_turns;
mod condition_saves;
mod items_magic;
mod maneuvers;
mod quests;
mod time_travel;
mod weapon_mastery;
mod world;

// These values can span several events in one batch.
struct ReplayContext<'a> {
    state: &'a mut GameState,
    events: &'a [GameEvent],
    inventory_rules: &'a InventoryRules,
    loot_rules: &'a LootRules,
    ruleset_catalog: &'a RulesetCatalog,
    magic_rules: &'a MagicRules,
    shop_locations: Option<&'a BTreeMap<crate::ContentId, crate::ContentId>>,
    quest_rules: &'a QuestRules,
    regions: &'a crate::RegionRules,
    pending_boss_entry: VecDeque<GameEvent>,
    pending_attack_condition_spend: Option<CombatTarget>,
}

enum ReplayStep {
    Applied,
    // Invalid individual events can be skipped while later events still apply.
    SkipCleanup,
    // An invalid paired event makes the rest of the batch unsafe to replay.
    Stop,
}

#[expect(
    clippy::too_many_arguments,
    reason = "replay uses the active validated catalogs"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the exhaustive event routing table assigns each variant to a handler"
)]
pub(in crate::engine) fn apply_events_with_magic_rules_and_shop_locations(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    shop_locations: Option<&BTreeMap<crate::ContentId, crate::ContentId>>,
    quest_rules: &QuestRules,
    regions: &crate::RegionRules,
) {
    let mut context = ReplayContext {
        state,
        events,
        inventory_rules,
        loot_rules,
        ruleset_catalog,
        magic_rules,
        shop_locations,
        quest_rules,
        regions,
        pending_boss_entry: VecDeque::new(),
        pending_attack_condition_spend: None,
    };
    for (index, event) in events.iter().enumerate() {
        let step = match event {
            GameEvent::ForesightSpellRollUsed { .. }
            | GameEvent::ForesightCombatRollUsed { .. }
            | GameEvent::ForesightRefreshed { .. }
            | GameEvent::ForesightRollUsed { .. }
            | GameEvent::LivingWorld(..)
            | GameEvent::ChoiceSelectionChanged { .. }
            | GameEvent::TurnAdvanced { .. }
            | GameEvent::CharacterInstalled { .. }
            | GameEvent::CharacterAggregateInstalled { .. }
            | GameEvent::ConditionAppearanceDescribed { .. }
            | GameEvent::CharacterMetamorphosed { .. }
            | GameEvent::CharacterRecipeChoiceSelected { .. }
            | GameEvent::CharacterFeatureChoiceSelected { .. }
            | GameEvent::LongRestMasteryExchange { .. }
            | GameEvent::CharacterLeveledUp { .. }
            | GameEvent::CipherDiscovered { .. }
            | GameEvent::CipherAccessGranted { .. }
            | GameEvent::CipherSpellCast { .. }
            | GameEvent::CipherDeciphered { .. }
            | GameEvent::CipherWritten { .. }
            | GameEvent::WorldInstalled { .. }
            | GameEvent::FlagChanged { .. }
            | GameEvent::HuntedCreatureTrackingStarted { .. }
            | GameEvent::MagicSenseStarted { .. }
            | GameEvent::MagicAuraInspected { .. }
            | GameEvent::MagicSenseEnded
            | GameEvent::VisualObservationResolved { .. }
            | GameEvent::SceneChoiceResolved { .. }
            | GameEvent::ResidenceInvitationGranted { .. }
            | GameEvent::MagicalAgingResolved { .. }
            | GameEvent::SubstanceInteractionResolved { .. }
            | GameEvent::CreatureTracksStudied { .. }
            | GameEvent::RecipeLearned { .. }
            | GameEvent::ExperienceAwarded(..)
            | GameEvent::PassiveAbilityCheckResolved(..)
            | GameEvent::AbilityCheckRolled { .. }
            | GameEvent::TacticalMindApplied { .. }
            | GameEvent::DiceRolled { .. }
            | GameEvent::DisguiseInspected { .. }
            | GameEvent::SceneEntered { .. } => world::apply(&mut context, index, event),
            GameEvent::ActionSurgeUsed { .. }
            | GameEvent::ActionSurgeAdditionalActionReady { .. }
            | GameEvent::ActionSurgeMainActionDeclined { .. }
            | GameEvent::ActionSurgeAdditionalActionResolved { .. } => {
                action_surge::apply(&mut context, event)
            }
            GameEvent::CombatStarted { .. }
            | GameEvent::CombatOffhandAttackStarted
            | GameEvent::CombatWeaponThrown { .. }
            | GameEvent::CombatThrownWeaponRecovered { .. }
            | GameEvent::CombatSunlightDamageApplied { .. }
            | GameEvent::CombatDamageApplied { .. }
            | GameEvent::CombatItemConsumed
            | GameEvent::CombatSpellSlotSpent { .. }
            | GameEvent::CombatPlayerHealed { .. }
            | GameEvent::MagicalAdrenalineUsed { .. }
            | GameEvent::ClassHealingUsed { .. }
            | GameEvent::Rested { .. }
            | GameEvent::ShortRested { .. }
            | GameEvent::ShortRestHitDice { .. }
            | GameEvent::ShortRestHitDieSpent { .. }
            | GameEvent::ShortRestSlotRecovery { .. } => {
                combat_state::apply(&mut context, index, event)
            }
            GameEvent::CombatConditionSaveResolved { .. }
            | GameEvent::CombatConditionMovementSaveResolved { .. }
            | GameEvent::CombatStabilizationCheckResolved { .. } => {
                condition_saves::apply(&mut context, index, event)
            }
            GameEvent::CombatGrappleResolved { .. }
            | GameEvent::CombatBeastCalmed { .. }
            | GameEvent::CombatCharmResolved { .. }
            | GameEvent::CombatConditionsEndedByDamage { .. }
            | GameEvent::CombatConditionsEndedByCompanionDamage { .. }
            | GameEvent::TimedConditionEndedByTrigger { .. }
            | GameEvent::CombatDisarmResolved { .. }
            | GameEvent::GrappleEscapeContestResolved { .. }
            | GameEvent::CombatConditionEscapeResolved { .. }
            | GameEvent::CombatConditionRemovedByAction { .. } => {
                maneuvers::apply(&mut context, index, event)
            }
            GameEvent::ConcentrationReleased
            | GameEvent::DedicationMaintained { .. }
            | GameEvent::DedicationEnded { .. }
            | GameEvent::CombatMoved { .. }
            | GameEvent::CombatStoodUp { .. }
            | GameEvent::CombatRoundAdvanced { .. }
            | GameEvent::CombatEnded { .. } => combat_turns::apply(&mut context, index, event),
            GameEvent::CombatOpponentMoved { .. } => combat_movement::apply(&mut context, event),
            GameEvent::RandomValuesConsumed { .. }
            | GameEvent::RitualCastingTimeElapsed { .. }
            | GameEvent::ClockAdvanced { .. }
            | GameEvent::WorldConditionDismissed { .. }
            | GameEvent::JourneyStarted { .. }
            | GameEvent::JourneyAdvanced { .. }
            | GameEvent::TravelEventTriggered { .. }
            | GameEvent::ScheduleHookTriggered { .. }
            | GameEvent::TravelCompleted { .. } => time_travel::apply(&mut context, index, event),
            GameEvent::Item(..)
            | GameEvent::Magic(..)
            | GameEvent::FlexibleCastingResolved { .. }
            | GameEvent::TargetedSpellCast(..)
            | GameEvent::CombatHostileSpellCastingChecked { .. }
            | GameEvent::CombatSpellCastingChecked { .. }
            | GameEvent::CombatDelayedSpellCompleted { .. }
            | GameEvent::CombatConditionResisted { .. }
            | GameEvent::CombatHazardConditionApplied { .. }
            | GameEvent::CombatHazardConditionResisted { .. }
            | GameEvent::CombatHazardConditionDeclined { .. }
            | GameEvent::CombatHostileSpellCast(..)
            | GameEvent::CombatHostileSpellDeflected(..)
            | GameEvent::CharacterStartingMoneyGranted { .. } => {
                items_magic::apply(&mut context, index, event)
            }
            GameEvent::QuestSchool(..)
            | GameEvent::PuzzleChanged(..)
            | GameEvent::ExamChanged(..)
            | GameEvent::PotionDeconstructed(..)
            | GameEvent::MagicItemIdentified { .. }
            | GameEvent::Campaign(..)
            | GameEvent::Relationship(..)
            | GameEvent::Faction(..)
            | GameEvent::Region(..)
            | GameEvent::CompanionWorld(..)
            | GameEvent::Companion(..)
            | GameEvent::Secret(..)
            | GameEvent::ForesightAdjustedSpellCastChosen { .. }
            | GameEvent::ForesightSpellCastChosen { .. }
            | GameEvent::ForesightCombatActionChosen { .. }
            | GameEvent::ForesightOpponentCheckChosen { .. }
            | GameEvent::ForesightAdditionalOpponentAttackChosen { .. }
            | GameEvent::CombatHitPointsSensed { .. }
            | GameEvent::RestInterrupted { .. }
            | GameEvent::CombatOpeningSurpriseResolved { .. }
            | GameEvent::ShortRestSpellExchange { .. }
            | GameEvent::LongRestCantripExchange { .. }
            | GameEvent::LongRestPreparation { .. }
            | GameEvent::Crafting(..)
            | GameEvent::CombatActionDeclared { .. }
            | GameEvent::SustainedSpellActionResolved { .. }
            | GameEvent::CombatEscapeResolved { .. }
            | GameEvent::CombatReactionChosen { .. }
            | GameEvent::HeadmasterActionChosen { .. }
            | GameEvent::CombatAiDecision { .. }
            | GameEvent::StealthOpeningResolved { .. }
            | GameEvent::SceneHeroicInspirationChosen { .. }
            | GameEvent::InvestigationHeroicInspirationChosen { .. }
            | GameEvent::CipherHeroicInspirationChosen { .. }
            | GameEvent::ExamHeroicInspirationChosen { .. }
            | GameEvent::CraftHeroicInspirationChosen { .. }
            | GameEvent::PotionHeroicInspirationChosen { .. }
            | GameEvent::CommandRejected { .. } => quests::apply(&mut context, index, event),
            GameEvent::CombatOffhandAttackOffered
            | GameEvent::CombatOffhandAttackDeclined
            | GameEvent::CombatMartialGrappleOffered
            | GameEvent::CombatMartialGrappleClosed { .. }
            | GameEvent::CombatGrappleReleased { .. }
            | GameEvent::CombatMartialDisarmTaken { .. }
            | GameEvent::CombatTakedownKnockedProne { .. }
            | GameEvent::CombatCounterPrepared { .. }
            | GameEvent::CombatCounterResolved { .. } => {
                combat_tactics::apply(&mut context, index, event)
            }
            GameEvent::CombatCleaveAttackOffered { .. }
            | GameEvent::CombatCleaveAttackStarted { .. }
            | GameEvent::CombatCleaveAttackDeclined => cleave::apply(&mut context, index, event),
            GameEvent::CombatWeaponMasterySapApplied { .. }
            | GameEvent::CombatWeaponMasterySlowApplied { .. }
            | GameEvent::CombatWeaponMasteryVexApplied { .. }
            | GameEvent::CombatWeaponMasteryToppleResolved { .. }
            | GameEvent::CombatWeaponMasteryPushApplied { .. } => {
                weapon_mastery::apply(&mut context, index, event)
            }
            GameEvent::CombatBossPhaseChanged { .. }
            | GameEvent::CombatBossHealed { .. }
            | GameEvent::CombatBossConditionCleared { .. }
            | GameEvent::CombatBossConditionApplied { .. }
            | GameEvent::CombatMoraleChanged { .. }
            | GameEvent::CombatMoraleObjectiveLost { .. }
            | GameEvent::CombatIntimidationResolved { .. }
            | GameEvent::CombatSurrenderOffered
            | GameEvent::CombatSurrenderTermsRequested { .. }
            | GameEvent::CombatSurrenderResolved { .. }
            | GameEvent::CombatPlayerSurrenderDemanded
            | GameEvent::CombatPlayerSurrenderResponded { .. }
            | GameEvent::CombatHazardActivated { .. }
            | GameEvent::CombatInteractableUsed { .. }
            | GameEvent::CombatOpponentDisabledTarget { .. }
            | GameEvent::CombatSummonCalled { .. }
            | GameEvent::CombatSummonExpired { .. }
            | GameEvent::CombatSummonDismissed { .. }
            | GameEvent::CombatSummonInteraction { .. }
            | GameEvent::CombatObjectiveCompleted { .. }
            | GameEvent::CombatThreatAdvanced { .. }
            | GameEvent::CombatReactionOffered { .. }
            | GameEvent::CombatAdditionalOpponentForesightOffered { .. }
            | GameEvent::ForesightAdditionalOpponentConditionSaveChosen { .. }
            | GameEvent::CombatAdditionalOpponentConditionForesightOffered { .. }
            | GameEvent::CombatAdditionalOpponentMovementEffectsCompleted { .. }
            | GameEvent::CombatProtectionReactionOffered { .. }
            | GameEvent::CombatProtectionReactionUsed { .. }
            | GameEvent::CombatHostileSpellReactionOffered { .. }
            | GameEvent::CombatReactionDeclined
            | GameEvent::CombatAttackResolved { .. }
            | GameEvent::CombatOpponentAttackResolved { .. } => {
                boss_objectives::apply(&mut context, index, event)
            }
        };
        match step {
            ReplayStep::Stop => return,
            ReplayStep::SkipCleanup => continue,
            ReplayStep::Applied => {}
        }
        if let Some(combat) = context.state.combat.as_mut() {
            clear_orphaned_grapple_pins(combat, ruleset_catalog);
        }
        if context
            .state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.observed_rounds > 0)
            && !can_observe_duel_opponent(context.state, ruleset_catalog)
            && let Some(combat) = context.state.combat.as_mut()
        {
            combat.observed_rounds = 0;
        }
        super::super::condition_rules::restore_expired_condition_suppressions(context.state);
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        CombatActor, CombatTarget, ContentId, ExperienceAward, GameEvent, GameState, OpponentId,
        SubstanceInteraction, SubstanceReaction, apply_events,
    };

    #[test]
    fn attack_target_inference_preserves_legacy_event_meaning() {
        let legacy_enemy_attack = GameEvent::CombatAttackResolved {
            attacker: CombatActor::Enemy,
            target: None,
            total: 13,
            target_ac: 12,
            hit: true,
        };
        let serialized = ron::to_string(&legacy_enemy_attack).expect("event should serialize");
        assert!(!serialized.contains("target:"));
        let restored: GameEvent =
            ron::from_str(&serialized).expect("legacy event should deserialize");
        assert_eq!(restored.combat_attack_target(), Some(CombatTarget::Player));

        let targeted_attack = GameEvent::CombatAttackResolved {
            attacker: CombatActor::Player,
            target: Some(CombatTarget::AdditionalOpponent(OpponentId(9))),
            total: 16,
            target_ac: 13,
            hit: true,
        };
        let restored: GameEvent = ron::from_str(
            &ron::to_string(&targeted_attack).expect("targeted event should serialize"),
        )
        .expect("targeted event should deserialize");
        assert_eq!(
            restored.combat_attack_target(),
            Some(CombatTarget::AdditionalOpponent(OpponentId(9)))
        );
    }

    #[test]
    fn missing_character_skips_an_award_and_continues_replay() {
        let id = ContentId::new("test.scene").unwrap();
        let mut state = GameState::new(id);
        let events = [
            GameEvent::TurnAdvanced { turn: 1 },
            GameEvent::ExperienceAwarded(ExperienceAward {
                reward: ContentId::new("test.reward").unwrap(),
                previous: 0,
                current: 10,
            }),
            GameEvent::TurnAdvanced { turn: 2 },
        ];
        apply_events(&mut state, &events);
        assert_eq!(state.turn, 2);
    }

    #[test]
    fn invalid_paired_event_stops_the_batch() {
        let id = ContentId::new("test.scene").unwrap();
        let mut state = GameState::new(id);
        let events = [
            GameEvent::TurnAdvanced { turn: 1 },
            GameEvent::SubstanceInteractionResolved {
                substance: ContentId::new("test.substance").unwrap(),
                interaction: SubstanceInteraction::Touch,
                reaction: SubstanceReaction::Unaffected,
            },
            GameEvent::TurnAdvanced { turn: 2 },
        ];
        apply_events(&mut state, &events);
        assert_eq!(state.turn, 1);
    }
}
