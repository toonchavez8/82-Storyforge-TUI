//! Resolve the 2024 Fighter's Action Surge resource and combat turn window.

use crate::{
    ActionSurgePhase, CharacterResource, CombatAction, CombatState, GameCommand, GameEvent,
    GameState, MagicCommand, RulesetCatalog, SpellCastingTime,
};

use super::{AtomicEffect, ContentId, derive_current_character, rejected_command};

struct ActionSurgeContext {
    feature: ContentId,
    resource: ContentId,
    uses: CharacterResource,
    round: u32,
}

fn context(
    state: &GameState,
    ruleset: &RulesetCatalog,
    feature_index: u16,
) -> Result<ActionSurgeContext, String> {
    let combat = state
        .combat
        .as_ref()
        .ok_or("Action Surge requires an active duel")?;
    if combat.outcome.is_some() {
        return Err("Action Surge requires an active turn".to_owned());
    }
    if combat.action_surge_phase.is_some() {
        return Err("Action Surge is already active".to_owned());
    }
    if combat.action_surge_used_round == Some(combat.round) {
        return Err("Action Surge can be used only once per turn".to_owned());
    }
    if combat.pending_enemy_attack.is_some()
        || combat.pending_protection_attack.is_some()
        || combat.pending_enemy_spell.is_some()
        || combat.pending_condition_resistance.is_some()
        || !combat.pending_hazard_resistances.is_empty()
        || combat.pending_martial_grapple
        || combat.pending_offhand_attack
        || combat.pending_cleave_attack.is_some()
    {
        return Err(
            "Action Surge is unavailable while another combat choice is pending".to_owned(),
        );
    }

    let character = state
        .character
        .as_ref()
        .ok_or("a ruleset character is required")?;
    let feature = ruleset
        .features
        .get(usize::from(feature_index))
        .filter(|feature| character.features.contains(&feature.id))
        .ok_or("the character does not have Action Surge")?;
    let mut effects = feature.effects.iter().filter_map(|effect| match effect {
        AtomicEffect::ActionSurge { class, resource } => Some((class, resource)),
        _ => None,
    });
    let (class, resource) = effects
        .next()
        .ok_or("the feature does not grant Action Surge")?;
    if effects.next().is_some() {
        return Err("the Action Surge feature is invalid".to_owned());
    }
    if !character
        .classes
        .iter()
        .any(|entry| &entry.class_id == class && entry.level >= 2)
    {
        return Err("Action Surge requires two levels in the granting class".to_owned());
    }
    let derived =
        derive_current_character(state, ruleset)?.ok_or("character resources are unavailable")?;
    let uses = *derived
        .resources
        .get(resource)
        .ok_or("the Action Surge resource is unavailable")?;
    if uses.current <= 0 {
        return Err("no Action Surge uses remain".to_owned());
    }

    Ok(ActionSurgeContext {
        feature: feature.id.clone(),
        resource: resource.clone(),
        uses,
        round: combat.round,
    })
}

/// Lists granted Action Surge features that can be activated this turn.
pub(super) fn options<'a>(state: &GameState, ruleset: &'a RulesetCatalog) -> Vec<(u16, &'a str)> {
    ruleset
        .features
        .iter()
        .enumerate()
        .filter_map(|(index, feature)| {
            let index = u16::try_from(index).ok()?;
            context(state, ruleset, index).ok()?;
            Some((index, feature.title.as_str()))
        })
        .collect()
}

/// Spends one Action Surge use and opens the player's action window.
pub(super) fn resolve(
    state: &GameState,
    ruleset: &RulesetCatalog,
    feature_index: u16,
) -> Vec<GameEvent> {
    let context = match context(state, ruleset, feature_index) {
        Ok(context) => context,
        Err(reason) => return rejected_command(reason),
    };
    let current_resource = CharacterResource {
        current: context.uses.current - 1,
        maximum: context.uses.maximum,
    };
    vec![GameEvent::ActionSurgeUsed {
        feature: context.feature,
        resource: context.resource,
        previous_resource: context.uses,
        current_resource,
        round: context.round,
    }]
}

/// Applies an Action Surge event only when its saved resource and turn facts match.
pub(super) fn apply(state: &mut GameState, ruleset: &RulesetCatalog, event: &GameEvent) -> bool {
    match event {
        GameEvent::ActionSurgeUsed {
            feature,
            resource,
            previous_resource,
            current_resource,
            round,
        } => {
            let Some(feature_index) = ruleset
                .features
                .iter()
                .position(|entry| &entry.id == feature)
                .and_then(|index| u16::try_from(index).ok())
            else {
                return false;
            };
            let Ok(context) = context(state, ruleset, feature_index) else {
                return false;
            };
            let expected_resource = CharacterResource {
                current: context.uses.current - 1,
                maximum: context.uses.maximum,
            };
            if context.feature != *feature
                || context.resource != *resource
                || context.uses != *previous_resource
                || expected_resource != *current_resource
                || context.round != *round
            {
                return false;
            }
            let Some(character) = state.character.as_mut() else {
                return false;
            };
            character
                .resources
                .insert(resource.clone(), *current_resource);
            let Some(combat) = state.combat.as_mut() else {
                return false;
            };
            combat.action_surge_phase = Some(ActionSurgePhase::MainActionRequired);
            combat.action_surge_used_round = Some(*round);
            true
        }
        GameEvent::ActionSurgeAdditionalActionReady { round } => change_phase(
            state,
            *round,
            ActionSurgePhase::MainActionRequired,
            Some(ActionSurgePhase::AdditionalActionReady),
        ),
        GameEvent::ActionSurgeMainActionDeclined { round } => {
            change_phase(state, *round, ActionSurgePhase::MainActionRequired, None)
        }
        GameEvent::ActionSurgeAdditionalActionResolved { round, .. } => {
            change_phase(state, *round, ActionSurgePhase::AdditionalActionReady, None)
        }
        _ => false,
    }
}

fn change_phase(
    state: &mut GameState,
    round: u32,
    expected: ActionSurgePhase,
    next: Option<ActionSurgePhase>,
) -> bool {
    let Some(combat) = state.combat.as_mut() else {
        return false;
    };
    if combat.round != round
        || combat.action_surge_used_round != Some(round)
        || combat.action_surge_phase != Some(expected)
    {
        return false;
    }
    combat.action_surge_phase = next;
    true
}

/// Holds the projection needed to defer or resume one opponent response.
pub(super) struct TurnResponse {
    pub(super) events: Vec<GameEvent>,
    pub(super) combat: CombatState,
    pub(super) defer_enemy_turn: bool,
}

/// Advances Action Surge after an action that would normally end the player's turn.
pub(super) fn finish_turn_action(
    events: &[GameEvent],
    combat: &CombatState,
) -> Option<TurnResponse> {
    let phase = combat.action_surge_phase?;
    let declined = events.iter().any(|event| {
        matches!(
            event,
            GameEvent::CombatActionDeclared {
                action: CombatAction::EndTurn
            }
        )
    });
    let mut events = events.to_vec();
    let mut projected_combat = combat.clone();
    let defer_enemy_turn = match phase {
        ActionSurgePhase::MainActionRequired if declined => {
            events.push(GameEvent::ActionSurgeMainActionDeclined {
                round: combat.round,
            });
            projected_combat.action_surge_phase = None;
            false
        }
        ActionSurgePhase::MainActionRequired => {
            events.push(GameEvent::ActionSurgeAdditionalActionReady {
                round: combat.round,
            });
            projected_combat.action_surge_phase = Some(ActionSurgePhase::AdditionalActionReady);
            true
        }
        ActionSurgePhase::AdditionalActionReady => {
            events.push(GameEvent::ActionSurgeAdditionalActionResolved {
                round: combat.round,
                used: !declined,
            });
            projected_combat.action_surge_phase = None;
            false
        }
    };
    Some(TurnResponse {
        events,
        combat: projected_combat,
        defer_enemy_turn,
    })
}

/// Reports whether a command would spend the Action Surge window on the Magic action.
pub(super) fn is_magic_action_command(command: &GameCommand, ruleset: &RulesetCatalog) -> bool {
    let action = match command {
        GameCommand::CombatAction { action }
        | GameCommand::CombatActionWithForesight { action, .. }
        | GameCommand::CombatActionWithOpponentForesight { action, .. }
        | GameCommand::CombatActionAtTarget { action, .. }
        | GameCommand::CombatActionAtTargetWithForesight { action, .. } => {
            matches!(
                action,
                CombatAction::CastCantrip | CombatAction::CastLeveledSpell
            )
        }
        _ => false,
    };
    action
        || command_spell_id(command)
            .and_then(|spell| ruleset.spells.iter().find(|entry| &entry.id == spell))
            .is_some_and(|spell| spell.casting.time == SpellCastingTime::Action)
}

fn command_spell_id(command: &GameCommand) -> Option<&ContentId> {
    match command {
        GameCommand::Magic(command) => match command.as_ref() {
            MagicCommand::CastSpell { spell, .. }
            | MagicCommand::CastFreeSpell { spell, .. }
            | MagicCommand::CastSpellWithMetamagic { spell, .. }
            | MagicCommand::CastFreeSpellWithMetamagic { spell, .. }
            | MagicCommand::CastSpellWithAdjustments { spell, .. } => Some(spell),
            _ => None,
        },
        GameCommand::CastSpellAtTarget { spell, .. }
        | GameCommand::CastSpellAtTargets { spell, .. }
        | GameCommand::CastSpellAtTargetWithForesight { spell, .. }
        | GameCommand::CastFreeSpellAtTarget { spell, .. }
        | GameCommand::CastSpellAtTargetWithMetamagic { spell, .. }
        | GameCommand::CastFreeSpellAtTargetWithMetamagic { spell, .. }
        | GameCommand::CastSpellAtTargetWithAdjustments { spell, .. }
        | GameCommand::CastSpellAtAreaPoint { spell, .. } => Some(spell),
        GameCommand::CastAdjustedSpellWithForesight { cast, .. } => command_spell_id(cast),
        _ => None,
    }
}
