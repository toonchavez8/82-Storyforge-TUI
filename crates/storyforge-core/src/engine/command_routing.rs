//! Route commands to their authoritative rule handlers.

use super::{
    ChaCha8Rng, CombatAction, CombatState, CombatTarget, CraftingInput, GameCommand, GameEvent,
    GameState, RuntimeRules, action_surge, advance_journey, append_character_grant_events,
    append_harm_ended_condition_events, append_social_harm_events,
    append_timed_condition_end_events, companion_combat, decline_combat_reaction,
    deflect_pending_hostile_spell, dismiss_world_condition, effective_exhaustion_levels,
    foresight_combat, foresight_pool_size, foresight_spell, handle_choice_navigation,
    handle_command_with_rng, handle_exam_command, handle_flexible_casting,
    handle_game_crafting_command, handle_game_item_command, handle_game_magic_command,
    handle_game_quest_command, handle_game_ritual_spell_cast, handle_game_targeted_spell_command,
    headmaster_alignment, heroic_inspiration, investigate_secret, long_rest_cantrip,
    long_rest_mastery, magic_item_identification, plan_cipher_spell_cast, potion_deconstruction,
    rejected_command, resist_pending_combat_condition, resolve_combat_action,
    resolve_combat_action_at_target, resolve_metamorph_magic, resolve_prepared_counter,
    resolve_scene_choice, rest, rest_with_preparation, roll_request, scene_effect_events,
    short_rest, short_rest_hit_dice, short_rest_slot_recovery, short_rest_spell_exchange,
    start_duel, start_travel, use_magical_adrenaline, use_protection_reaction, wait_at_location,
};

mod activities;
mod combat;
mod companions;
mod crafting;
mod magic;
mod regions;
mod relationships;
mod rest;
mod scenes;
mod setup_and_cipher;
mod travel;

// Early exits bypass the event additions made after ordinary command routing.
enum CommandRoute {
    Continue(Vec<GameEvent>),
    Exit(Vec<GameEvent>),
}

/// Converts a command into events using the engine-owned random stream.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "root command routing keeps the public command surface auditable"
)]
pub(super) fn handle_command_inner(
    state: &GameState,
    command: &GameCommand,
    runtime_rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let routed_command = match command {
        GameCommand::HeadmasterAction(action) => action.as_ref(),
        other => other,
    };
    if state.combat.as_ref().is_some_and(|combat| {
        combat.action_surge_phase == Some(crate::ActionSurgePhase::AdditionalActionReady)
    }) && action_surge::is_magic_action_command(routed_command, runtime_rules.ruleset)
    {
        return rejected_command(
            "Action Surge's additional action cannot be the Magic action".to_owned(),
        );
    }
    if let GameCommand::HeadmasterAction(action) = command {
        if headmaster_alignment(state, runtime_rules.ruleset).is_none()
            || matches!(
                action.as_ref(),
                GameCommand::HeadmasterAction(_)
                    | GameCommand::InstallWorld { .. }
                    | GameCommand::InstallCharacter { .. }
                    | GameCommand::InstallCharacterAggregate { .. }
            )
        {
            return rejected_command(
                "a valid Headmaster action requires an active lunar transformation".into(),
            );
        }
        let mut events = handle_command_with_rng(state, action, runtime_rules, rng);
        if !matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
            events.insert(
                0,
                GameEvent::HeadmasterActionChosen {
                    command: action.clone(),
                },
            );
        }
        return events;
    }
    if state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.pending_martial_grapple)
        && !matches!(
            command,
            GameCommand::SelectPreviousChoice { .. }
                | GameCommand::SelectNextChoice { .. }
                | GameCommand::CombatAction {
                    action: CombatAction::MartialGrapple | CombatAction::EndTurn
                }
                | GameCommand::CombatActionWithForesight {
                    action: CombatAction::MartialGrapple | CombatAction::EndTurn,
                    ..
                }
                | GameCommand::CombatActionWithOpponentForesight {
                    action: CombatAction::MartialGrapple | CombatAction::EndTurn,
                    ..
                }
                | GameCommand::CombatActionAtTarget {
                    action: CombatAction::MartialGrapple | CombatAction::EndTurn,
                    ..
                }
                | GameCommand::CombatActionAtTargetWithForesight {
                    action: CombatAction::MartialGrapple | CombatAction::EndTurn,
                    ..
                }
        )
    {
        return rejected_command(
            "choose or decline the offered bonus-action grapple first".to_owned(),
        );
    }
    if state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.pending_cleave_attack.is_some())
        && !matches!(
            command,
            GameCommand::SelectPreviousChoice { .. }
                | GameCommand::SelectNextChoice { .. }
                | GameCommand::CombatAction {
                    action: CombatAction::CleaveExtraAttack | CombatAction::EndTurn
                }
                | GameCommand::CombatActionWithForesight {
                    action: CombatAction::CleaveExtraAttack | CombatAction::EndTurn,
                    ..
                }
                | GameCommand::CombatActionWithOpponentForesight {
                    action: CombatAction::CleaveExtraAttack | CombatAction::EndTurn,
                    ..
                }
                | GameCommand::CombatActionAtTarget {
                    action: CombatAction::CleaveExtraAttack | CombatAction::EndTurn,
                    ..
                }
                | GameCommand::CombatActionAtTargetWithForesight {
                    action: CombatAction::CleaveExtraAttack | CombatAction::EndTurn,
                    ..
                }
        )
    {
        return rejected_command("choose or decline the offered Cleave attack first".to_owned());
    }
    if state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.pending_offhand_attack)
        && !matches!(
            command,
            GameCommand::SelectPreviousChoice { .. }
                | GameCommand::SelectNextChoice { .. }
                | GameCommand::CombatAction {
                    action: CombatAction::WeaponStrikeWithOffhand
                        | CombatAction::CleaveExtraAttack
                        | CombatAction::EndTurn
                }
                | GameCommand::CombatActionWithForesight {
                    action: CombatAction::WeaponStrikeWithOffhand
                        | CombatAction::CleaveExtraAttack
                        | CombatAction::EndTurn,
                    ..
                }
                | GameCommand::CombatActionWithOpponentForesight {
                    action: CombatAction::WeaponStrikeWithOffhand
                        | CombatAction::CleaveExtraAttack
                        | CombatAction::EndTurn,
                    ..
                }
                | GameCommand::CombatActionAtTarget {
                    action: CombatAction::WeaponStrikeWithOffhand
                        | CombatAction::CleaveExtraAttack
                        | CombatAction::EndTurn,
                    ..
                }
                | GameCommand::CombatActionAtTargetWithForesight {
                    action: CombatAction::WeaponStrikeWithOffhand
                        | CombatAction::CleaveExtraAttack
                        | CombatAction::EndTurn,
                    ..
                }
        )
    {
        return rejected_command(
            "choose or decline the offered offhand bonus attack first".to_owned(),
        );
    }
    if let GameCommand::ResolveCombatReaction { prompt, command } = command {
        let Some(active) = state.combat_reaction_prompt() else {
            return rejected_command("there is no pending combat reaction".to_owned());
        };
        if active.id != *prompt || !crate::combat::reaction_accepts(active.trigger, command) {
            return rejected_command(
                "the combat reaction prompt or choice is no longer valid".to_owned(),
            );
        }
        let mut events = handle_command_with_rng(state, command, runtime_rules, rng);
        if !matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
            events.insert(
                0,
                GameEvent::CombatReactionChosen {
                    prompt: *prompt,
                    command: command.clone(),
                },
            );
        }
        return events;
    }
    if state.character.as_ref().is_some_and(|character| {
        runtime_rules
            .ruleset
            .exhaustion
            .as_ref()
            .is_some_and(|rules| {
                rules
                    .effects_at_level(effective_exhaustion_levels(
                        character,
                        runtime_rules.ruleset,
                        state.world.as_ref(),
                    ))
                    .dead
            })
    }) {
        return rejected_command("a character who has died cannot take further actions".to_owned());
    }
    let reaction_choice = matches!(
        command,
        GameCommand::DeclineCombatReaction
            | GameCommand::UseProtectionReaction
            | GameCommand::UseAdditionalOpponentAttackForesight { .. }
            | GameCommand::UseAdditionalOpponentConditionSaveForesight { .. }
            | GameCommand::UsePreparedCounter
            | GameCommand::ResistCombatCondition { .. }
    ) || matches!(
        command,
        GameCommand::CastSpellAtTarget {
            target: CombatTarget::Player,
            ..
        } | GameCommand::CastFreeSpellAtTarget {
            target: CombatTarget::Player,
            ..
        } | GameCommand::CastSpellAtTargetWithMetamagic {
            target: CombatTarget::Player,
            ..
        } | GameCommand::CastFreeSpellAtTargetWithMetamagic {
            target: CombatTarget::Player,
            ..
        } | GameCommand::CastSpellAtTargetWithAdjustments {
            target: CombatTarget::Player,
            ..
        } | GameCommand::CastSpellAtAreaPoint {
            target: CombatTarget::Player,
            ..
        } | GameCommand::CastSpellAtTarget {
            target: CombatTarget::Enemy,
            ..
        } | GameCommand::CastFreeSpellAtTarget {
            target: CombatTarget::Enemy,
            ..
        } | GameCommand::CastSpellAtTargetWithMetamagic {
            target: CombatTarget::Enemy,
            ..
        } | GameCommand::CastFreeSpellAtTargetWithMetamagic {
            target: CombatTarget::Enemy,
            ..
        } | GameCommand::CastSpellAtTargetWithAdjustments {
            target: CombatTarget::Enemy,
            ..
        } | GameCommand::CastSpellAtAreaPoint {
            target: CombatTarget::Enemy,
            ..
        }
    );
    if state
        .combat
        .as_ref()
        .and_then(CombatState::surrender_demand_status)
        == Some(crate::SurrenderDemandStatus::Pending)
        && !matches!(
            command,
            GameCommand::CombatAction {
                action: CombatAction::RespondToSurrenderDemand { .. }
            } | GameCommand::SelectNextChoice { .. }
                | GameCommand::SelectPreviousChoice { .. }
        )
    {
        return rejected_command("respond to the opponent's surrender demand first".to_owned());
    }
    if state
        .combat
        .as_ref()
        .and_then(CombatState::surrender_status)
        .is_some_and(|status| {
            matches!(
                status,
                crate::SurrenderStatus::Pending | crate::SurrenderStatus::TermsRequested
            )
        })
        && !matches!(
            command,
            GameCommand::CombatAction {
                action: CombatAction::RespondToSurrender { .. }
            } | GameCommand::SelectNextChoice { .. }
                | GameCommand::SelectPreviousChoice { .. }
        )
    {
        return rejected_command(
            "respond to the opponent's surrender before taking another action".to_owned(),
        );
    }
    if state.combat.as_ref().is_some_and(|combat| {
        combat.pending_additional_opponent_foresight.is_some()
            || combat
                .pending_additional_opponent_condition_foresight
                .is_some()
    }) && !matches!(
        command,
        GameCommand::UseAdditionalOpponentAttackForesight { .. }
            | GameCommand::UseAdditionalOpponentConditionSaveForesight { .. }
            | GameCommand::DeclineCombatReaction
            | GameCommand::SelectNextChoice { .. }
            | GameCommand::SelectPreviousChoice { .. }
    ) {
        return rejected_command(
            "choose or decline Foresight before the added opponent continues".to_owned(),
        );
    }
    if state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.pending_enemy_attack.is_some())
        && !reaction_choice
    {
        return rejected_command(
            "resolve or decline the pending combat reaction before taking another action"
                .to_owned(),
        );
    }
    if state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.pending_protection_attack.is_some())
        && !matches!(
            command,
            GameCommand::UseProtectionReaction
                | GameCommand::DeclineCombatReaction
                | GameCommand::SelectNextChoice { .. }
                | GameCommand::SelectPreviousChoice { .. }
        )
    {
        return rejected_command(
            "use or decline Protection before taking another action".to_owned(),
        );
    }
    if state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.pending_enemy_spell.is_some())
        && !matches!(
            command,
            GameCommand::DeclineCombatReaction
                | GameCommand::UsePreparedCounter
                | GameCommand::DeflectHostileSpell { .. }
                | GameCommand::SelectNextChoice { .. }
                | GameCommand::SelectPreviousChoice { .. }
                | GameCommand::CastSpellAtTarget {
                    target: CombatTarget::Enemy,
                    ..
                }
                | GameCommand::CastSpellAtTarget {
                    target: CombatTarget::Player,
                    ..
                }
                | GameCommand::CastSpellAtTargetWithForesight {
                    target: CombatTarget::Enemy,
                    ..
                }
                | GameCommand::CastSpellAtTargetWithForesight {
                    target: CombatTarget::Player,
                    ..
                }
                | GameCommand::CastFreeSpellAtTarget {
                    target: CombatTarget::Enemy,
                    ..
                }
                | GameCommand::CastFreeSpellAtTarget {
                    target: CombatTarget::Player,
                    ..
                }
                | GameCommand::CastSpellAtTargetWithMetamagic {
                    target: CombatTarget::Enemy,
                    ..
                }
                | GameCommand::CastSpellAtTargetWithMetamagic {
                    target: CombatTarget::Player,
                    ..
                }
                | GameCommand::CastFreeSpellAtTargetWithMetamagic {
                    target: CombatTarget::Enemy,
                    ..
                }
                | GameCommand::CastFreeSpellAtTargetWithMetamagic {
                    target: CombatTarget::Player,
                    ..
                }
                | GameCommand::CastSpellAtTargetWithAdjustments {
                    target: CombatTarget::Enemy,
                    ..
                }
                | GameCommand::CastSpellAtTargetWithAdjustments {
                    target: CombatTarget::Player,
                    ..
                }
                | GameCommand::CastSpellAtAreaPoint {
                    target: CombatTarget::Enemy,
                    ..
                }
        )
        && !matches!(
            command,
            GameCommand::CastAdjustedSpellWithForesight { cast, .. }
                if cast.foresight_cast_target() == Some(CombatTarget::Enemy)
        )
    {
        return rejected_command(
            "resolve a spell reaction or allow the pending hostile spell".to_owned(),
        );
    }
    if state.combat.as_ref().is_some_and(|combat| {
        combat.pending_condition_resistance.is_some()
            || !combat.pending_hazard_resistances.is_empty()
    }) && !matches!(
        command,
        GameCommand::ResistCombatCondition { .. }
            | GameCommand::DeclineCombatReaction
            | GameCommand::SelectNextChoice { .. }
            | GameCommand::SelectPreviousChoice { .. }
    ) {
        return rejected_command(
            "resist or decline the pending condition reaction before taking another action"
                .to_owned(),
        );
    }
    let routed = match command {
        GameCommand::HeadmasterAction(..)
        | GameCommand::Campaign(..)
        | GameCommand::DecipherCipher { .. }
        | GameCommand::DecipherCipherWithForesight { .. }
        | GameCommand::DecipherCipherWithHeroicInspiration { .. }
        | GameCommand::DecipherCipherWithSpell { .. }
        | GameCommand::WriteCipher { .. }
        | GameCommand::UseMetamorphMagic { .. }
        | GameCommand::DescribeConditionAppearance { .. } => {
            setup_and_cipher::route(state, command, runtime_rules, rng)
        }
        GameCommand::SelectNextChoice { .. }
        | GameCommand::SelectPreviousChoice { .. }
        | GameCommand::InstallCharacter { .. }
        | GameCommand::InstallCharacterAggregate { .. }
        | GameCommand::ChooseDeferredRecipe { .. }
        | GameCommand::ChooseDeferredFeature { .. }
        | GameCommand::InstallWorld { .. }
        | GameCommand::ChooseSceneChoice { .. }
        | GameCommand::ChooseSceneChoiceWithForesight { .. }
        | GameCommand::ChooseSceneChoiceWithHeroicInspiration { .. } => {
            scenes::route(state, command, runtime_rules, rng)
        }
        GameCommand::RollDice { .. }
        | GameCommand::StartDuel { .. }
        | GameCommand::CombatAction { .. }
        | GameCommand::CombatActionAtTarget { .. }
        | GameCommand::CombatActionAtTargetWithForesight { .. }
        | GameCommand::CombatActionWithForesight { .. }
        | GameCommand::CombatActionWithOpponentForesight { .. }
        | GameCommand::UseAdditionalOpponentAttackForesight { .. }
        | GameCommand::UseAdditionalOpponentConditionSaveForesight { .. }
        | GameCommand::UseActionSurge { .. }
        | GameCommand::CastSpellAtTargetWithForesight { .. }
        | GameCommand::CastAdjustedSpellWithForesight { .. }
        | GameCommand::DeclineCombatReaction
        | GameCommand::UseProtectionReaction
        | GameCommand::UsePreparedCounter
        | GameCommand::ResolveCombatReaction { .. }
        | GameCommand::DeflectHostileSpell { .. }
        | GameCommand::ResistCombatCondition { .. } => {
            combat::route(state, command, runtime_rules, rng)
        }
        GameCommand::StartTravel { .. }
        | GameCommand::StartTravelAtPace { .. }
        | GameCommand::AdvanceJourney
        | GameCommand::Wait { .. }
        | GameCommand::GatherResource { .. }
        | GameCommand::DismissWorldCondition { .. } => {
            travel::route(state, command, runtime_rules, rng)
        }
        GameCommand::Rest
        | GameCommand::RestWithPreparation { .. }
        | GameCommand::RestWithCantripExchange { .. }
        | GameCommand::RestWithMasteryExchange { .. }
        | GameCommand::ShortRest
        | GameCommand::ShortRestWithSlotRecovery { .. }
        | GameCommand::ShortRestWithHitDice { .. }
        | GameCommand::SpendShortRestHitDie
        | GameCommand::SpendShortRestHitDieOf { .. }
        | GameCommand::ShortRestWithSpellExchange { .. }
        | GameCommand::UseMagicalAdrenaline
        | GameCommand::UseTacticalMind { .. } => rest::route(state, command, runtime_rules, rng),
        GameCommand::Item(..)
        | GameCommand::Magic(..)
        | GameCommand::FlexibleCasting { .. }
        | GameCommand::CastRitualSpellAtTarget { .. }
        | GameCommand::CastSpellAtTarget { .. }
        | GameCommand::CastSpellAtTargets { .. }
        | GameCommand::CastFreeSpellAtTarget { .. }
        | GameCommand::CastSpellAtTargetWithMetamagic { .. }
        | GameCommand::CastFreeSpellAtTargetWithMetamagic { .. }
        | GameCommand::CastSpellAtTargetWithAdjustments { .. }
        | GameCommand::CastSpellAtAreaPoint { .. } => {
            magic::route(state, command, runtime_rules, rng)
        }
        GameCommand::LevelUp(..)
        | GameCommand::CraftRecipe { .. }
        | GameCommand::CraftRecipeWithForesight { .. }
        | GameCommand::CraftRecipeWithHeroicInspiration { .. }
        | GameCommand::CraftRecipeWithIngredientQuality { .. }
        | GameCommand::DeconstructPotion { .. }
        | GameCommand::DeconstructPotionWithForesight { .. }
        | GameCommand::DeconstructPotionWithHeroicInspiration { .. }
        | GameCommand::IdentifyMagicItem { .. }
        | GameCommand::InvestigateSecret { .. }
        | GameCommand::InvestigateSecretWithForesight { .. }
        | GameCommand::InvestigateSecretWithHeroicInspiration { .. } => {
            crafting::route(state, command, runtime_rules, rng)
        }
        GameCommand::Companion(..) | GameCommand::CompanionWorld(..) => {
            companions::route(state, command, runtime_rules, rng)
        }
        GameCommand::Region(..) | GameCommand::Faction(..) => {
            regions::route(state, command, runtime_rules, rng)
        }
        GameCommand::Relationship(..) => relationships::route(state, command, runtime_rules, rng),
        GameCommand::Puzzle(..)
        | GameCommand::Exam(..)
        | GameCommand::ExamWithHeroicInspiration { .. }
        | GameCommand::QuestSchool(..) => activities::route(state, command, runtime_rules, rng),
    };
    let mut events = match routed {
        CommandRoute::Continue(events) => events,
        CommandRoute::Exit(events) => return events,
    };
    append_character_grant_events(state, runtime_rules.ruleset, &mut events);
    append_harm_ended_condition_events(state, runtime_rules.ruleset, &mut events);
    append_social_harm_events(state, &mut events);
    append_timed_condition_end_events(state, runtime_rules.ruleset, &mut events);
    events
}
