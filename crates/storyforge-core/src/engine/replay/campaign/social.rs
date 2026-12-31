//! Replay for companion, relationship, region, and faction events.

use super::super::super::{GameCommand, GameEvent, GameState, handle_command_with_rng};
use super::super::{apply_events_with_magic_rules_and_shop_locations, rng_from_state};
use super::ReplayContext;

pub(super) enum Step {
    /// No event in this module owns the current batch entry.
    Unhandled,
    /// This module validated and applied a batch beginning at the current index.
    Applied(usize),
    /// The event matched this module, but its recorded batch was invalid.
    Invalid,
}

/// Routes authored companion, relationship, regional, and faction events in order.
pub(super) fn replay(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    context: &ReplayContext<'_, '_>,
) -> Step {
    for handler in [replay_companion, replay_relationship, replay_world_social] {
        match handler(state, events, index, context) {
            Step::Unhandled => {}
            result => return result,
        }
    }
    Step::Unhandled
}

/// Validates companion conversations, activities, and departure transitions.
fn replay_companion(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    context: &ReplayContext<'_, '_>,
) -> Step {
    let runtime_rules = context.runtime_rules;
    let inventory_rules = context.inventory_rules;
    let loot_rules = context.loot_rules;
    let ruleset_catalog = context.ruleset_catalog;
    let magic_rules = context.magic_rules;
    let shop_locations = context.shop_locations;
    let quest_rules = context.quest_rules;
    let social_rules = context.social_rules;
    if let Some(GameEvent::Companion(event)) = events.get(index) {
        if matches!(
            event.as_ref(),
            crate::CompanionEvent::ConversationOffered { .. }
        ) {
            if !social_rules
                .companions
                .conversation_offers(state, &events[..index])
                .contains(event)
            {
                return Step::Invalid;
            }
            social_rules.companions.apply(
                state,
                &social_rules.relationships,
                inventory_rules,
                event,
            );
            return Step::Applied(1);
        }
        if let crate::CompanionEvent::TurnResolved(turn) = event.as_ref() {
            let command = GameCommand::Companion(turn.command.clone());
            let expected =
                handle_command_with_rng(state, &command, runtime_rules, &mut rng_from_state(state));
            if expected.is_empty()
                || events.get(index..index.saturating_add(expected.len()))
                    != Some(expected.as_slice())
            {
                return Step::Invalid;
            }
            social_rules.companions.apply(
                state,
                &social_rules.relationships,
                inventory_rules,
                event,
            );
            apply_events_with_magic_rules_and_shop_locations(
                state,
                &expected[1..],
                inventory_rules,
                loot_rules,
                ruleset_catalog,
                magic_rules,
                shop_locations,
                quest_rules,
                &social_rules.regions,
            );
            return Step::Applied(expected.len());
        }
        if social_rules
            .companions
            .plan(state, &social_rules.relationships, &event.command())
            .as_ref()
            != Ok(event.as_ref())
        {
            return Step::Invalid;
        }
        if let crate::CompanionEvent::Departed { scene, .. }
        | crate::CompanionEvent::ConversationStarted { scene, .. } = event.as_ref()
            && events.get(index + 1)
                != Some(&GameEvent::SceneEntered {
                    from: state.active_scene.clone(),
                    to: scene.clone(),
                })
        {
            return Step::Invalid;
        }
        social_rules
            .companions
            .apply(state, &social_rules.relationships, inventory_rules, event);
        return Step::Applied(1);
    }
    Step::Unhandled
}

/// Validates relationship commands, memories, gifts, and linked harm events.
fn replay_relationship(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    context: &ReplayContext<'_, '_>,
) -> Step {
    let runtime_rules = context.runtime_rules;
    let inventory_rules = context.inventory_rules;
    let loot_rules = context.loot_rules;
    let ruleset_catalog = context.ruleset_catalog;
    let magic_rules = context.magic_rules;
    let shop_locations = context.shop_locations;
    let quest_rules = context.quest_rules;
    let social_rules = context.social_rules;
    if let Some(GameEvent::Relationship(event)) = events.get(index) {
        if matches!(
            event.as_ref(),
            crate::RelationshipEvent::VeelaCharmEndedByHarm { .. }
        ) {
            if !super::super::social_harm::apply_veela_charm_harm(
                state,
                &events[..index],
                event,
                &social_rules.relationships,
            ) {
                return Step::Invalid;
            }
            return Step::Applied(1);
        }
        if matches!(
            event.as_ref(),
            crate::RelationshipEvent::VeelaCharmResolved { .. }
        ) {
            let Some(relationship_command) = event.command() else {
                return Step::Invalid;
            };
            let command = GameCommand::Relationship(Box::new(relationship_command));
            let expected =
                handle_command_with_rng(state, &command, runtime_rules, &mut rng_from_state(state));
            let end = index.saturating_add(expected.len());
            if expected.is_empty() || events.get(index..end) != Some(expected.as_slice()) {
                return Step::Invalid;
            }
            social_rules.relationships.apply(state, event);
            apply_events_with_magic_rules_and_shop_locations(
                state,
                &expected[1..],
                inventory_rules,
                loot_rules,
                ruleset_catalog,
                magic_rules,
                shop_locations,
                quest_rules,
                &social_rules.regions,
            );
            return Step::Applied(end - index);
        }
        if matches!(event.as_ref(), crate::RelationshipEvent::InteractionResolved { action, .. } if social_rules.companions.is_approval(action))
        {
            return Step::Invalid;
        }
        let Some(relationship_command) = event.command() else {
            return Step::Invalid;
        };
        if social_rules
            .relationships
            .plan_with_inventory(state, &relationship_command, inventory_rules)
            .as_ref()
            != Ok(event.as_ref())
        {
            return Step::Invalid;
        }
        if let crate::RelationshipEvent::GiftGiven(gift) = event.as_ref() {
            social_rules
                .relationships
                .apply_gift(state, gift, inventory_rules);
        } else {
            social_rules.relationships.apply(state, event);
        }
        return Step::Applied(1);
    }
    Step::Unhandled
}

/// Applies companion goals, regional transitions, and faction changes.
fn replay_world_social(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    context: &ReplayContext<'_, '_>,
) -> Step {
    let social_rules = context.social_rules;
    if let Some(GameEvent::CompanionWorld(event)) = events.get(index) {
        if let Some(scene) = &event.changes.scene
            && events.get(index + 1)
                != Some(&GameEvent::SceneEntered {
                    from: state.active_scene.clone(),
                    to: scene.clone(),
                })
        {
            return Step::Invalid;
        }
        if !social_rules
            .companion_world
            .apply(state, &social_rules.relationships, event)
        {
            return Step::Invalid;
        }
        return Step::Applied(1);
    }
    if let Some(GameEvent::Region(event)) = events.get(index) {
        if !social_rules
            .regions
            .apply(state, &social_rules.factions, event)
        {
            return Step::Invalid;
        }
        return Step::Applied(1);
    }
    if let Some(GameEvent::Faction(event)) = events.get(index) {
        let command = crate::FactionCommand::Apply {
            action: event.action.clone(),
        };
        if social_rules.factions.plan(state, &command).as_ref() != Ok(event.as_ref()) {
            return Step::Invalid;
        }
        crate::FactionRules::apply(state, event);
        return Step::Applied(1);
    }
    Step::Unhandled
}
