//! Campaign event replay.

use super::super::{
    BTreeMap, CombatAction, CombatActor, CraftingEvent, CraftingInput, CraftingRules, GameCommand,
    GameEvent, GameState, InventoryRules, LootRules, MagicRules, QuestRules, RulesetCatalog,
    RuntimeRules, active_dedications, append_duel_start, append_encounter_start,
    apply_sunlight_damage_event, attack_action_attack_count, can_study_creature_tracks,
    condition_has_tag, configure_carrying_weights, foresight_combat, handle_command_with_rng,
    heroic_inspiration, magic_item_identification, potion_deconstruction, valid_hunted_tracking,
};
use super::{
    apply_events_with_magic_rules_and_shop_locations, apply_foresight_event,
    command_for_delayed_spell_check, replay_command_batch, replay_craft_completion,
    replay_craft_inspiration, replay_item_use, replay_targeted_spell_cast, rng_from_state,
};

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
    while index < events.len() {
        if matches!(
            events.get(index),
            Some(GameEvent::PotionHeroicInspirationChosen { .. })
        ) {
            let Some(count) =
                potion_deconstruction::replay_inspiration(state, events, index, &runtime_rules)
            else {
                return;
            };
            index += count;
            continue;
        }
        if matches!(
            events.get(index),
            Some(GameEvent::CraftHeroicInspirationChosen { .. })
        ) {
            let Some(count) = replay_craft_inspiration(state, events, index, &runtime_rules) else {
                return;
            };
            index += count;
            continue;
        }
        if matches!(
            events.get(index),
            Some(GameEvent::ExamHeroicInspirationChosen { .. })
        ) {
            let Some(count) = heroic_inspiration::replay_exam(state, events, index, &runtime_rules)
            else {
                return;
            };
            index += count;
            continue;
        }
        if matches!(
            events.get(index),
            Some(GameEvent::CipherHeroicInspirationChosen { .. })
        ) {
            let Some(count) =
                heroic_inspiration::replay_cipher(state, events, index, &runtime_rules)
            else {
                return;
            };
            index += count;
            continue;
        }
        if matches!(
            events.get(index),
            Some(GameEvent::InvestigationHeroicInspirationChosen { .. })
        ) {
            let Some(count) =
                heroic_inspiration::replay_investigation(state, events, index, &runtime_rules)
            else {
                return;
            };
            index += count;
            continue;
        }
        if matches!(
            events.get(index),
            Some(GameEvent::SceneHeroicInspirationChosen { .. })
        ) {
            let Some(count) = heroic_inspiration::replay(state, events, index, &runtime_rules)
            else {
                return;
            };
            index += count;
            continue;
        }
        if let Some(GameEvent::ForesightAdjustedSpellCastChosen { cast, roll_index }) =
            events.get(index)
        {
            let command = GameCommand::CastAdjustedSpellWithForesight {
                cast: cast.clone(),
                roll_index: *roll_index,
            };
            let Some(count) = replay_command_batch(state, events, index, &runtime_rules, &command)
            else {
                return;
            };
            index += count;
            continue;
        }
        if let Some(GameEvent::ForesightSpellCastChosen {
            spell,
            slot_level,
            character_level,
            target,
            roll_index,
        }) = events.get(index)
        {
            let command = GameCommand::CastSpellAtTargetWithForesight {
                spell: spell.clone(),
                slot_level: *slot_level,
                character_level: *character_level,
                target: *target,
                roll_index: *roll_index,
            };
            let Some(count) = replay_command_batch(state, events, index, &runtime_rules, &command)
            else {
                return;
            };
            index += count;
            continue;
        }
        if matches!(
            events.get(index),
            Some(GameEvent::ForesightSpellRollUsed { .. })
        ) {
            return;
        }
        if let Some(
            GameEvent::ForesightCombatActionChosen { action, roll_index }
            | GameEvent::ForesightOpponentCheckChosen { action, roll_index },
        ) = events.get(index)
        {
            let Some(count) = foresight_combat::replay(
                state,
                events,
                index,
                &runtime_rules,
                *action,
                *roll_index,
                matches!(
                    events.get(index),
                    Some(GameEvent::ForesightOpponentCheckChosen { .. })
                ),
            ) else {
                return;
            };
            index += count;
            continue;
        }
        if let Some(GameEvent::ForesightAdditionalOpponentAttackChosen { roll_index, .. }) =
            events.get(index)
        {
            let command = GameCommand::UseAdditionalOpponentAttackForesight {
                roll_index: *roll_index,
            };
            let Some(count) = replay_command_batch(state, events, index, &runtime_rules, &command)
            else {
                return;
            };
            index += count;
            continue;
        }
        if let Some(GameEvent::ForesightAdditionalOpponentConditionSaveChosen {
            roll_index, ..
        }) = events.get(index)
        {
            let command = GameCommand::UseAdditionalOpponentConditionSaveForesight {
                roll_index: *roll_index,
            };
            let Some(count) = replay_command_batch(state, events, index, &runtime_rules, &command)
            else {
                return;
            };
            index += count;
            continue;
        }
        if matches!(
            events.get(index),
            Some(GameEvent::ForesightCombatRollUsed { .. })
        ) {
            return;
        }
        if matches!(
            events.get(index),
            Some(GameEvent::ForesightRefreshed { .. } | GameEvent::ForesightRollUsed { .. })
        ) {
            apply_foresight_event(state, events, index, ruleset_catalog);
            index += 1;
            continue;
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
                    return;
                }
                social_rules.companions.apply(
                    state,
                    &social_rules.relationships,
                    inventory_rules,
                    event,
                );
                index += 1;
                continue;
            }
            if let crate::CompanionEvent::TurnResolved(turn) = event.as_ref() {
                let command = GameCommand::Companion(turn.command.clone());
                let expected = handle_command_with_rng(
                    state,
                    &command,
                    &runtime_rules,
                    &mut rng_from_state(state),
                );
                if expected.is_empty()
                    || events.get(index..index.saturating_add(expected.len()))
                        != Some(expected.as_slice())
                {
                    return;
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
                index += expected.len();
                continue;
            }
            if social_rules
                .companions
                .plan(state, &social_rules.relationships, &event.command())
                .as_ref()
                != Ok(event.as_ref())
            {
                return;
            }
            if let crate::CompanionEvent::Departed { scene, .. }
            | crate::CompanionEvent::ConversationStarted { scene, .. } = event.as_ref()
                && events.get(index + 1)
                    != Some(&GameEvent::SceneEntered {
                        from: state.active_scene.clone(),
                        to: scene.clone(),
                    })
            {
                return;
            }
            social_rules.companions.apply(
                state,
                &social_rules.relationships,
                inventory_rules,
                event,
            );
            index += 1;
            continue;
        }
        if let Some(GameEvent::Relationship(event)) = events.get(index) {
            if matches!(
                event.as_ref(),
                crate::RelationshipEvent::VeelaCharmEndedByHarm { .. }
            ) {
                if !super::social_harm::apply_veela_charm_harm(
                    state,
                    &events[..index],
                    event,
                    &social_rules.relationships,
                ) {
                    return;
                }
                index += 1;
                continue;
            }
            if matches!(
                event.as_ref(),
                crate::RelationshipEvent::VeelaCharmResolved { .. }
            ) {
                let Some(relationship_command) = event.command() else {
                    return;
                };
                let command = GameCommand::Relationship(Box::new(relationship_command));
                let expected = handle_command_with_rng(
                    state,
                    &command,
                    &runtime_rules,
                    &mut rng_from_state(state),
                );
                let end = index.saturating_add(expected.len());
                if expected.is_empty() || events.get(index..end) != Some(expected.as_slice()) {
                    return;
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
                index = end;
                continue;
            }
            if matches!(event.as_ref(), crate::RelationshipEvent::InteractionResolved { action, .. } if social_rules.companions.is_approval(action))
            {
                return;
            }
            let Some(relationship_command) = event.command() else {
                return;
            };
            if social_rules
                .relationships
                .plan_with_inventory(state, &relationship_command, inventory_rules)
                .as_ref()
                != Ok(event.as_ref())
            {
                return;
            }
            if let crate::RelationshipEvent::GiftGiven(gift) = event.as_ref() {
                social_rules
                    .relationships
                    .apply_gift(state, gift, inventory_rules);
            } else {
                social_rules.relationships.apply(state, event);
            }
            index += 1;
            continue;
        }
        if let Some(GameEvent::CompanionWorld(event)) = events.get(index) {
            if let Some(scene) = &event.changes.scene
                && events.get(index + 1)
                    != Some(&GameEvent::SceneEntered {
                        from: state.active_scene.clone(),
                        to: scene.clone(),
                    })
            {
                return;
            }
            if !social_rules
                .companion_world
                .apply(state, &social_rules.relationships, event)
            {
                return;
            }
            index += 1;
            continue;
        }
        if let Some(GameEvent::Region(event)) = events.get(index) {
            if !social_rules
                .regions
                .apply(state, &social_rules.factions, event)
            {
                return;
            }
            index += 1;
            continue;
        }
        if let Some(GameEvent::Faction(event)) = events.get(index) {
            let command = crate::FactionCommand::Apply {
                action: event.action.clone(),
            };
            if social_rules.factions.plan(state, &command).as_ref() != Ok(event.as_ref()) {
                return;
            }
            crate::FactionRules::apply(state, event);
            index += 1;
            continue;
        }
        if matches!(
            events.get(index),
            Some(GameEvent::CombatSpellCastingChecked { .. })
        ) {
            let cast = match events.get(index) {
                Some(GameEvent::CombatSpellCastingChecked {
                    delayed: Some(pending),
                    ..
                }) => &pending.cast,
                Some(GameEvent::CombatSpellCastingChecked { delayed: None, .. }) => {
                    let Some(GameEvent::TargetedSpellCast(cast)) = events.get(index + 1) else {
                        return;
                    };
                    cast
                }
                _ => return,
            };
            let Some(command) = command_for_delayed_spell_check(cast) else {
                return;
            };
            let Some(applied_count) =
                replay_command_batch(state, events, index, &runtime_rules, &command)
            else {
                return;
            };
            index += applied_count;
            continue;
        }
        if matches!(
            events.get(index),
            Some(GameEvent::CombatActionDeclared {
                action: CombatAction::CompleteDelayedSpell
            })
        ) {
            let Some(applied_count) = replay_command_batch(
                state,
                events,
                index,
                &runtime_rules,
                &GameCommand::CombatAction {
                    action: CombatAction::CompleteDelayedSpell,
                },
            ) else {
                return;
            };
            index += applied_count;
            continue;
        }
        if matches!(
            events.get(index),
            Some(GameEvent::CombatActionDeclared {
                action: CombatAction::UseMetamorphMagic
            })
        ) {
            let change = events[index + 1..]
                .iter()
                .take(2)
                .find_map(|event| match event {
                    GameEvent::CharacterMetamorphosed { change } => Some(change.clone()),
                    _ => None,
                });
            let Some(change) = change else {
                return;
            };
            let Some(applied_count) = replay_command_batch(
                state,
                events,
                index,
                &runtime_rules,
                &GameCommand::UseMetamorphMagic { change },
            ) else {
                return;
            };
            index += applied_count;
            continue;
        }
        if let Some(GameEvent::CombatConditionResisted { condition, .. }) = events.get(index) {
            let Some(applied_count) = replay_command_batch(
                state,
                events,
                index,
                &runtime_rules,
                &GameCommand::ResistCombatCondition {
                    condition: condition.clone(),
                },
            ) else {
                return;
            };
            index += applied_count;
            continue;
        }
        if let Some(event) = events.get(index) {
            let command = match event {
                GameEvent::CombatHazardConditionResisted { pending, .. } => {
                    Some(GameCommand::ResistCombatCondition {
                        condition: pending.condition.clone(),
                    })
                }
                GameEvent::CombatHazardConditionDeclined { .. } => {
                    Some(GameCommand::DeclineCombatReaction)
                }
                _ => None,
            };
            if let Some(command) = command {
                let Some(applied_count) =
                    replay_command_batch(state, events, index, &runtime_rules, &command)
                else {
                    return;
                };
                index += applied_count;
                continue;
            }
        }
        if matches!(events.get(index), Some(GameEvent::CombatReactionDeclined)) {
            let Some(applied_count) = replay_command_batch(
                state,
                events,
                index,
                &runtime_rules,
                &GameCommand::DeclineCombatReaction,
            ) else {
                return;
            };
            index += applied_count;
            continue;
        }
        if let Some(GameEvent::ShortRestSpellExchange {
            exchange,
            hit_dice,
            slots,
        }) = events.get(index)
        {
            let Some(applied_count) = replay_command_batch(
                state,
                events,
                index,
                &runtime_rules,
                &GameCommand::ShortRestWithSpellExchange {
                    exchange: exchange.clone(),
                    hit_dice: *hit_dice,
                    slots: slots.clone(),
                },
            ) else {
                return;
            };
            index += applied_count;
            continue;
        }
        if let Some(GameEvent::ShortRestHitDieSpent { roll, .. }) = events.get(index) {
            let Some(die) = roll.request.dice.first() else {
                return;
            };
            let Some(applied_count) = replay_command_batch(
                state,
                events,
                index,
                &runtime_rules,
                &GameCommand::SpendShortRestHitDieOf { sides: die.sides },
            ) else {
                return;
            };
            index += applied_count;
            continue;
        }
        if let Some(GameEvent::ShortRestHitDice { rolls, slots, .. }) = events.get(index) {
            let Ok(count) = u8::try_from(rolls.len()) else {
                return;
            };
            let Some(applied_count) = replay_command_batch(
                state,
                events,
                index,
                &runtime_rules,
                &GameCommand::ShortRestWithHitDice {
                    count,
                    slots: slots.clone(),
                },
            ) else {
                return;
            };
            index += applied_count;
            continue;
        }
        if let Some(GameEvent::ShortRestSlotRecovery { slots, .. }) = events.get(index) {
            let Some(applied_count) = replay_command_batch(
                state,
                events,
                index,
                &runtime_rules,
                &GameCommand::ShortRestWithSlotRecovery {
                    slots: slots.clone(),
                },
            ) else {
                return;
            };
            index += applied_count;
            continue;
        }
        if let Some(GameEvent::LongRestMasteryExchange {
            spells,
            exchange,
            cantrip,
        }) = events.get(index)
        {
            let Some(applied_count) = replay_command_batch(
                state,
                events,
                index,
                &runtime_rules,
                &GameCommand::RestWithMasteryExchange {
                    spells: spells.clone(),
                    exchange: exchange.clone(),
                    cantrip: cantrip.clone(),
                },
            ) else {
                return;
            };
            index += applied_count;
            continue;
        }
        if let Some(GameEvent::LongRestCantripExchange { spells, exchange }) = events.get(index) {
            let Some(applied_count) = replay_command_batch(
                state,
                events,
                index,
                &runtime_rules,
                &GameCommand::RestWithCantripExchange {
                    spells: spells.clone(),
                    exchange: exchange.clone(),
                },
            ) else {
                return;
            };
            index += applied_count;
            continue;
        }
        if let Some(GameEvent::LongRestPreparation { spells }) = events.get(index) {
            let Some(applied_count) = replay_command_batch(
                state,
                events,
                index,
                &runtime_rules,
                &GameCommand::RestWithPreparation {
                    spells: spells.clone(),
                },
            ) else {
                return;
            };
            index += applied_count;
            continue;
        }
        if let Some(GameEvent::CombatActionDeclared { action }) = events.get(index)
            && (matches!(
                action,
                CombatAction::UseSustainedSpell
                    | CombatAction::Grapple
                    | CombatAction::MartialGrapple
                    | CombatAction::MartialPin
                    | CombatAction::MartialTakedown
                    | CombatAction::ReleaseGrapple
                    | CombatAction::Disarm { .. }
                    | CombatAction::MartialDisarm { .. }
                    | CombatAction::MaintainDedication
                    | CombatAction::ReleaseConcentration
                    | CombatAction::DismissSummon { .. }
                    | CombatAction::Intimidate
                    | CombatAction::SenseHitPoints
                    | CombatAction::RespondToSurrenderDemand { .. }
                    | CombatAction::AttemptStabilization
                    | CombatAction::RemoveActionRemovableCondition { .. }
                    | CombatAction::DismissBonusCondition { .. }
                    | CombatAction::UseCharmAction
                    | CombatAction::CalmBeast
                    | CombatAction::UseClassHealing { .. }
                    | CombatAction::WeaponStrikeWithOffhand
                    | CombatAction::CleaveExtraAttack
                    | CombatAction::WeaponThrow
                    | CombatAction::RecoverThrownWeapon { .. }
            ) || events[index..].iter().any(|candidate| {
                matches!(
                    candidate,
                    GameEvent::CombatConditionsEndedByDamage { .. }
                        | GameEvent::CombatConditionsEndedByCompanionDamage { .. }
                        | GameEvent::CombatHostileSpellCastingChecked { .. }
                        | GameEvent::CombatOffhandAttackStarted
                        | GameEvent::CombatOffhandAttackOffered
                        | GameEvent::CombatOffhandAttackDeclined
                        | GameEvent::CombatCleaveAttackStarted { .. }
                        | GameEvent::CombatCleaveAttackOffered { .. }
                        | GameEvent::CombatCleaveAttackDeclined
                        | GameEvent::CombatMartialGrappleOffered
                        | GameEvent::CombatPlayerSurrenderDemanded
                        | GameEvent::CombatOpponentDisabledTarget { .. }
                )
            }) || state.combat.as_ref().is_some_and(|combat| {
                combat.pending_martial_grapple
                    || combat.pending_offhand_attack
                    || combat.pending_cleave_attack.is_some()
                    || combat.setup.movement.is_some()
                    || combat.setup.enemy_basic_attack_damage_type.is_some()
                    || combat.pending_hostile_delayed_spell.is_some()
                    || (combat.dedication_upkeep_due
                        && !active_dedications(combat, ruleset_catalog).is_empty())
            }) || (matches!(
                action,
                CombatAction::WeaponStrike
                    | CombatAction::WeaponStrikeRerollLowDamage
                    | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
                    | CombatAction::WeaponStrikeVersatileTwoHanded
                    | CombatAction::UnarmedStrike
            ) && attack_action_attack_count(state, ruleset_catalog) > 1)
                || state.combat.as_ref().is_some_and(|combat| {
                    combat.conditions.iter().any(|active| {
                        active.rounds_remaining > 0
                            && condition_has_tag(
                                ruleset_catalog,
                                &active.condition,
                                crate::ConditionTag::DisadvantageOnNextAttack,
                            )
                    })
                }))
        {
            let target = events[index..].iter().find_map(|event| match event {
                GameEvent::CombatAttackResolved {
                    attacker: CombatActor::Player,
                    target: Some(target),
                    ..
                }
                | GameEvent::CombatBeastCalmed { target, .. } => Some(*target),
                _ => None,
            });
            let command = target.map_or(GameCommand::CombatAction { action: *action }, |target| {
                GameCommand::CombatActionAtTarget {
                    action: *action,
                    target,
                }
            });
            let Some(applied_count) =
                replay_command_batch(state, events, index, &runtime_rules, &command)
            else {
                return;
            };
            index += applied_count;
            continue;
        }
        if matches!(events.get(index), Some(GameEvent::TargetedSpellCast(_))) {
            let Some(applied_count) =
                replay_targeted_spell_cast(state, events, index, &runtime_rules)
            else {
                return;
            };
            index += applied_count;
            continue;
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
