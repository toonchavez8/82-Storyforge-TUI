//! Campaign event replay.
mod combat;
mod inspiration;
mod social;

use super::super::{
    BTreeMap, CraftingEvent, CraftingInput, CraftingRules, GameCommand, GameEvent, GameState,
    InventoryRules, LootRules, MagicRules, QuestRules, RulesetCatalog, RuntimeRules,
    append_duel_start, append_encounter_start, apply_sunlight_damage_event,
    can_study_creature_tracks, configure_carrying_weights, handle_command_with_rng,
    magic_item_identification, potion_deconstruction, valid_hunted_tracking,
};
use super::{
    apply_events_with_magic_rules_and_shop_locations, replay_command_batch,
    replay_craft_completion, replay_item_use, rng_from_state,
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
        if let Some(GameEvent::Item(item)) = events.get(index)
            && let Some(instance) = match item.as_ref() {
                crate::ItemEvent::ItemUsed(resolution) => Some(resolution.item.instance_id),
                crate::ItemEvent::ItemStabilized(resolution) => Some(resolution.item.instance_id),
                crate::ItemEvent::ItemConditionRemoved(resolution) => {
                    Some(resolution.item.instance_id)
                }
                crate::ItemEvent::ItemTimedConditionApplied(resolution) => {
                    Some(resolution.item.instance_id)
                }
                _ => None,
            }
        {
            let Some(applied_count) =
                replay_item_use(state, events, index, &runtime_rules, instance)
            else {
                return;
            };
            index += applied_count;
            continue;
        }

        if let Some(GameEvent::Crafting(crafting_event)) = events.get(index)
            && let CraftingEvent::CraftCompleted {
                recipe,
                ingredient_quality,
                check,
                ..
            } = crafting_event.as_ref()
        {
            let input = if let Some(grade) = ingredient_quality {
                CraftingInput::IngredientQuality(*grade)
            } else if let Some(index) = check.as_ref().and_then(|check| check.foresight_index) {
                CraftingInput::Foresight(index)
            } else {
                CraftingInput::Standard
            };
            let Some(applied_count) =
                replay_craft_completion(state, events, index, &runtime_rules, recipe, input)
            else {
                return;
            };
            index += applied_count;
            continue;
        }
        if matches!(events.get(index), Some(GameEvent::PotionDeconstructed(_))) {
            let Some(applied_count) =
                potion_deconstruction::replay(state, events, index, &runtime_rules)
            else {
                return;
            };
            index += applied_count;
            continue;
        }
        if matches!(
            events.get(index),
            Some(GameEvent::MagicItemIdentified { .. })
        ) {
            let Some(applied_count) =
                magic_item_identification::replay(state, events, index, &runtime_rules)
            else {
                return;
            };
            index += applied_count;
            continue;
        }
        if let Some(event @ GameEvent::DisguiseInspected { .. }) = events.get(index)
            && (index == 0
                || !matches!(
                    events.get(index - 1),
                    Some(GameEvent::SceneChoiceResolved { .. })
                )
                || !crate::appearance::valid_disguise_inspection(state, ruleset_catalog, event))
        {
            return;
        }
        if let Some(GameEvent::VisualObservationResolved { observation }) = events.get(index)
            && (index == 0
                || !matches!(
                    events.get(index - 1),
                    Some(GameEvent::SceneChoiceResolved { .. })
                )
                || !crate::vision::valid_observation(state, ruleset_catalog, observation))
        {
            return;
        }
        if let Some(
            event @ (GameEvent::MagicSenseStarted { .. }
            | GameEvent::MagicAuraInspected { .. }
            | GameEvent::MagicSenseEnded),
        ) = events.get(index)
        {
            let follows_choice = index > 0
                && matches!(
                    events.get(index - 1),
                    Some(GameEvent::SceneChoiceResolved { .. })
                );
            let valid = match event {
                GameEvent::MagicSenseStarted { sense } => {
                    crate::magic_sense::valid_start(state, ruleset_catalog, sense)
                }
                GameEvent::MagicAuraInspected { source } => {
                    state.magic_sense.as_ref().is_some_and(|sense| {
                        sense.scene == state.active_scene && sense.can_inspect(source)
                    })
                }
                GameEvent::MagicSenseEnded => state.magic_sense.is_some(),
                _ => false,
            };
            if !follows_choice || !valid {
                return;
            }
        }
        if let Some(GameEvent::HuntedCreatureTrackingStarted { tracking }) = events.get(index)
            && (index == 0
                || !matches!(
                    events.get(index - 1),
                    Some(GameEvent::SceneChoiceResolved { .. })
                )
                || !valid_hunted_tracking(state, ruleset_catalog, tracking))
        {
            return;
        }
        if let Some(GameEvent::CreatureTracksStudied {
            tracks,
            previous_hunted,
            ..
        }) = events.get(index)
            && (index == 0
                || !matches!(
                    events.get(index - 1),
                    Some(GameEvent::SceneChoiceResolved { .. })
                )
                || !matches!(
                    events.get(index + 1),
                    Some(GameEvent::ClockAdvanced { minutes: 10 })
                )
                || !can_study_creature_tracks(state, ruleset_catalog, tracks)
                || state.hunted_creature.as_ref().map(|entry| &entry.creature)
                    != previous_hunted.as_ref())
        {
            return;
        }
        if let Some(GameEvent::MagicalAgingResolved { effect, roll }) = events.get(index) {
            if !crate::aging::valid_event(state, ruleset_catalog, events, index) {
                return;
            }
            crate::aging::apply(state, effect, roll.as_deref());
            index += 1;
            continue;
        }
        if matches!(
            events.get(index),
            Some(GameEvent::SubstanceInteractionResolved { .. })
        ) {
            if !crate::substance::valid_event(state, ruleset_catalog, events, index) {
                return;
            }
            index += 1;
            continue;
        }
        if let Some(GameEvent::ResidenceInvitationGranted {
            residence,
            occupant,
        }) = events.get(index)
        {
            if index == 0
                || !matches!(
                    events.get(index - 1),
                    Some(GameEvent::SceneChoiceResolved { .. })
                )
                || !residence.is_valid_for(ruleset_catalog)
                || !residence.occupants.contains(occupant)
            {
                return;
            }
            state
                .residence_invitations
                .insert(residence.id.clone(), occupant.clone());
            index += 1;
            continue;
        }
        if matches!(
            events.get(index),
            Some(GameEvent::CombatSunlightDamageApplied { .. })
        ) {
            apply_sunlight_damage_event(state, events, index, ruleset_catalog);
            index += 1;
            continue;
        }
        if let Some(GameEvent::CombatOpponentAttackResolved { attacker, .. }) = events.get(index)
            && !state.combat.as_ref().is_some_and(|combat| {
                combat
                    .additional_opponents
                    .iter()
                    .any(|opponent| opponent.id == *attacker && opponent.hit_points > 0)
            })
        {
            // Stop before replaying the attack's following damage event.
            return;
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
