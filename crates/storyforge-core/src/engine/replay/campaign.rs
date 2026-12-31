//! Campaign event replay.
mod combat;
mod inspiration;
mod items;
mod social;
mod world;

use super::super::{
    BTreeMap, CraftingRules, GameCommand, GameEvent, GameState, InventoryRules, LootRules,
    MagicRules, QuestRules, RulesetCatalog, RuntimeRules, append_duel_start,
    append_encounter_start, configure_carrying_weights, handle_command_with_rng,
};
use super::{
    apply_events_with_magic_rules_and_shop_locations, replay_command_batch, rng_from_state,
};

/// Catalogs and derived replay rules shared with focused campaign handlers.
struct ReplayContext<'runtime, 'rules> {
    runtime_rules: &'runtime RuntimeRules<'rules>,
    inventory_rules: &'rules InventoryRules,
    loot_rules: &'rules LootRules,
    ruleset_catalog: &'rules RulesetCatalog,
    magic_rules: &'rules MagicRules,
    shop_locations: Option<&'rules BTreeMap<crate::ContentId, crate::ContentId>>,
    quest_rules: &'rules QuestRules,
    social_rules: &'rules crate::SocialRules,
}

/// Replays a batch with the campaign's progression and social catalogs.
///
/// Invalid or altered commands stop replay at their first event.
#[expect(
    clippy::too_many_arguments,
    reason = "replay requires the active campaign catalogs"
)]
#[expect(
    clippy::too_many_lines,
    reason = "replay checks complete command batches in order"
)]
pub fn apply_events_with_campaign_rules(
    state: &mut GameState,
    events: &[GameEvent],
    inventory_rules: &InventoryRules,
    loot_rules: &LootRules,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    crafting_rules: &CraftingRules,
    shop_locations: Option<&BTreeMap<crate::ContentId, crate::ContentId>>,
    quest_rules: &QuestRules,
    social_rules: &crate::SocialRules,
    campaign_rules: &crate::CampaignRules,
) {
    let contextual_inventory;
    let inventory_rules = if ruleset_catalog.inventory_weights_half_pounds.is_empty() {
        inventory_rules
    } else {
        contextual_inventory = {
            let mut rules = inventory_rules.clone();
            configure_carrying_weights(&mut rules, state, ruleset_catalog);
            rules
        };
        &contextual_inventory
    };
    let mut index = 0;
    let runtime_rules = RuntimeRules {
        inventory: inventory_rules,
        ruleset: ruleset_catalog,
        loot: loot_rules,
        magic: magic_rules,
        crafting: crafting_rules,
        quests: quest_rules,
        social: social_rules,
        campaign: campaign_rules,
        living_world: None,
        shop_locations,
    };
    let context = ReplayContext {
        runtime_rules: &runtime_rules,
        inventory_rules,
        loot_rules,
        ruleset_catalog,
        magic_rules,
        shop_locations,
        quest_rules,
        social_rules,
    };
    while index < events.len() {
        match inspiration::replay(state, events, index, &runtime_rules, ruleset_catalog) {
            inspiration::Step::Applied(count) => {
                index += count;
                continue;
            }
            inspiration::Step::Invalid => return,
            inspiration::Step::Unhandled => {}
        }
        if let Some(GameEvent::RestInterrupted { setup }) = events.get(index) {
            let expected = append_encounter_start(
                Vec::new(),
                state,
                (**setup).clone(),
                ruleset_catalog,
                &mut rng_from_state(state),
            );
            if !matches!(expected.first(), Some(GameEvent::RestInterrupted { .. }))
                || events.get(index..index.saturating_add(expected.len()))
                    != Some(expected.as_slice())
            {
                return;
            }
            index += 1;
            continue;
        }
        if let Some(GameEvent::CombatStarted { combat }) = events.get(index)
            && combat.setup.rest_interruption.is_some()
            && !events[..index].iter().any(|event| {
                matches!(event,
                    GameEvent::RestInterrupted { setup } if **setup == combat.setup
                )
            })
        {
            return;
        }
        if let Some(GameEvent::CombatStarted { combat }) = events.get(index)
            && combat.setup.player_surprised
        {
            let expected = append_duel_start(
                Vec::new(),
                state,
                combat.setup.clone(),
                ruleset_catalog,
                &mut rng_from_state(state),
            );
            if expected.is_empty()
                || events.get(index..index.saturating_add(expected.len()))
                    != Some(expected.as_slice())
            {
                return;
            }
            apply_events_with_magic_rules_and_shop_locations(
                state,
                &expected,
                inventory_rules,
                loot_rules,
                ruleset_catalog,
                magic_rules,
                shop_locations,
                quest_rules,
                &social_rules.regions,
            );
            index += expected.len();
            continue;
        }
        if let Some(GameEvent::HeadmasterActionChosen { command }) = events.get(index) {
            let expected = handle_command_with_rng(
                state,
                &GameCommand::HeadmasterAction(command.clone()),
                &runtime_rules,
                &mut rng_from_state(state),
            );
            if events.get(index..index.saturating_add(expected.len())) != Some(expected.as_slice())
            {
                return;
            }
            index += 1;
            continue;
        }
        if let Some(GameEvent::Campaign(event)) = events.get(index) {
            let Ok(expected) = campaign_rules.plan(state, &event.command) else {
                return;
            };
            if events.get(index..index.saturating_add(expected.len())) != Some(expected.as_slice())
            {
                return;
            }
            crate::CampaignRules::apply(state, event);
            index += 1;
            continue;
        }
        if let Some(GameEvent::CombatReactionChosen { prompt, command }) = events.get(index) {
            let Some(applied_count) = replay_command_batch(
                state,
                events,
                index,
                &runtime_rules,
                &GameCommand::ResolveCombatReaction {
                    prompt: *prompt,
                    command: command.clone(),
                },
            ) else {
                return;
            };
            index += applied_count;
            continue;
        }
        if let Some(GameEvent::Secret(event)) = events.get(index) {
            let command = if let Some(roll_index) = event.foresight_index {
                GameCommand::InvestigateSecretWithForesight {
                    source: event.source.clone(),
                    roll_index,
                }
            } else {
                GameCommand::InvestigateSecret {
                    source: event.source.clone(),
                }
            };
            let expected = handle_command_with_rng(
                state,
                &command,
                &runtime_rules,
                &mut rng_from_state(state),
            );
            if expected.first() != events.get(index) {
                return;
            }
            crate::SecretRules::apply(state, event);
            index += 1;
            continue;
        }
        match social::replay(state, events, index, &context) {
            social::Step::Applied(count) => {
                index += count;
                continue;
            }
            social::Step::Invalid => return,
            social::Step::Unhandled => {}
        }
        match combat::replay(state, events, index, &context) {
            combat::Step::Applied(count) => {
                index += count;
                continue;
            }
            combat::Step::Invalid => return,
            combat::Step::Unhandled => {}
        }
        match items::replay(state, events, index, &context) {
            items::Step::Applied(count) => {
                index += count;
                continue;
            }
            items::Step::Invalid => return,
            items::Step::Unhandled => {}
        }
        match world::replay(state, events, index, &context) {
            world::Step::Applied(count) => {
                index += count;
                continue;
            }
            world::Step::Invalid => return,
            world::Step::Validated | world::Step::Unhandled => {}
        }
        apply_events_with_magic_rules_and_shop_locations(
            state,
            &events[index..=index],
            inventory_rules,
            loot_rules,
            ruleset_catalog,
            magic_rules,
            shop_locations,
            quest_rules,
            &social_rules.regions,
        );
        index += 1;
    }
}
