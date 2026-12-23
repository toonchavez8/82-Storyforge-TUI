//! Resolve rest provisions and resource recovery.

use super::{
    BTreeMap, GameEvent, GameState, InventoryRules, MagicCommand, MagicRules, RulesetCatalog,
    magic_rules_for_state, rest,
};

pub(super) const REST_FOOD_TAG: &str = "core.inventory-tag.food";
pub(super) const REST_DRINK_TAG: &str = "core.inventory-tag.drink";

#[derive(Debug, Default)]
pub(super) struct RestExhaustionRecovery {
    pub(super) provision_events: Vec<GameEvent>,
    pub(super) levels: Option<(u8, u8)>,
    pub(super) provisions: BTreeMap<crate::ContentId, (u32, u32)>,
}

pub(super) fn rest_exhaustion_recovery(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    inventory_rules: &InventoryRules,
) -> RestExhaustionRecovery {
    let Some(character) = state.character.as_ref() else {
        return RestExhaustionRecovery::default();
    };
    let Some(profile) = ruleset_catalog.exhaustion.as_ref() else {
        return RestExhaustionRecovery::default();
    };
    let previous = character.exhaustion_levels;
    if previous == 0 || profile.long_rest_recovery_levels == 0 {
        return RestExhaustionRecovery {
            levels: Some((previous, previous)),
            ..RestExhaustionRecovery::default()
        };
    }

    let consumed_provisions = if profile.long_rest_requires_food_and_drink {
        let Ok(replacement) = rest_provision_override(state, ruleset_catalog) else {
            return RestExhaustionRecovery {
                levels: Some((previous, previous)),
                ..RestExhaustionRecovery::default()
            };
        };
        let Some(consumed) = rest_provisions(state, inventory_rules, replacement) else {
            return RestExhaustionRecovery {
                levels: Some((previous, previous)),
                ..RestExhaustionRecovery::default()
            };
        };
        consumed
    } else {
        BTreeMap::new()
    };
    let provisions = consumed_provisions
        .iter()
        .map(|(item, quantity)| {
            let previous_quantity = state
                .inventory
                .stacks()
                .get(item)
                .copied()
                .unwrap_or_default();
            (
                item.clone(),
                (
                    previous_quantity,
                    previous_quantity.saturating_sub(*quantity),
                ),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let provision_events = provisions
        .iter()
        .map(|(item, (previous_quantity, current_quantity))| {
            GameEvent::Item(Box::new(crate::ItemEvent::StackRemoved {
                item: item.clone(),
                previous_quantity: *previous_quantity,
                current_quantity: *current_quantity,
            }))
        })
        .collect::<Vec<_>>();
    let current = if !profile.long_rest_requires_food_and_drink || !provision_events.is_empty() {
        previous.saturating_sub(profile.long_rest_recovery_levels)
    } else {
        previous
    };
    RestExhaustionRecovery {
        provision_events,
        levels: Some((previous, current)),
        provisions,
    }
}

pub(super) fn rest_provision_override<'a>(
    state: &GameState,
    catalog: &'a RulesetCatalog,
) -> Result<Option<&'a crate::ContentId>, ()> {
    let Some(character) = &state.character else {
        return Ok(None);
    };
    let tags = catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::ReplaceRestProvisions { tag } => Some(tag),
            _ => None,
        })
        .collect::<std::collections::BTreeSet<_>>();
    if tags.len() > 1 {
        return Err(());
    }
    Ok(tags.into_iter().next())
}

pub(super) fn rest_provisions(
    state: &GameState,
    inventory_rules: &InventoryRules,
    replacement: Option<&crate::ContentId>,
) -> Option<BTreeMap<crate::ContentId, u32>> {
    let available = state
        .inventory
        .stacks()
        .iter()
        .filter(|(item, quantity)| {
            **quantity > 0
                && !state.inventory.quest_items().contains(*item)
                && inventory_rules
                    .get(item)
                    .is_some_and(|item_rules| !item_rules.quest_item)
        })
        .collect::<Vec<_>>();
    let has_tag = |item: &crate::ContentId, tag: &str| {
        inventory_rules
            .item_tags(item)
            .is_some_and(|tags| tags.iter().any(|candidate| candidate.as_str() == tag))
    };
    if let Some(tag) = replacement {
        let (item, _) = available
            .iter()
            .find(|(item, _)| has_tag(item, tag.as_str()))?;
        return Some(BTreeMap::from([((*item).clone(), 1)]));
    }
    for (food, food_quantity) in &available {
        if !has_tag(food, REST_FOOD_TAG) {
            continue;
        }
        for (drink, _) in &available {
            if !has_tag(drink, REST_DRINK_TAG) {
                continue;
            }
            if food == drink && **food_quantity < 2 {
                continue;
            }
            let mut consumed = BTreeMap::new();
            *consumed.entry((*food).clone()).or_default() += 1;
            *consumed.entry((*drink).clone()).or_default() += 1;
            return Some(consumed);
        }
    }
    None
}

pub(super) fn rest_provisions_match(
    inventory: &crate::Inventory,
    inventory_rules: &InventoryRules,
    provisions: &BTreeMap<crate::ContentId, (u32, u32)>,
    replacement: Option<&crate::ContentId>,
) -> bool {
    let mut consumed_food = false;
    let mut consumed_drink = false;
    let mut total_consumed = 0_u32;
    for (item, (previous, current)) in provisions {
        if previous <= current
            || inventory.stacks().get(item).copied().unwrap_or_default() != *current
        {
            return false;
        }
        let Some(tags) = inventory_rules.item_tags(item) else {
            return false;
        };
        if inventory_rules
            .get(item)
            .is_none_or(|rules| rules.quest_item)
        {
            return false;
        }
        let amount = previous - current;
        total_consumed = total_consumed.saturating_add(amount);
        if let Some(tag) = replacement
            && !tags.contains(tag)
        {
            return false;
        }
        consumed_food |= tags.iter().any(|tag| tag.as_str() == REST_FOOD_TAG);
        consumed_drink |= tags.iter().any(|tag| tag.as_str() == REST_DRINK_TAG);
    }
    if replacement.is_some() {
        total_consumed == 1
    } else {
        consumed_food && consumed_drink && total_consumed == 2
    }
}

pub(super) fn rest_exhaustion_event_matches(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    inventory_rules: &InventoryRules,
    previous: Option<u8>,
    current: Option<u8>,
    provisions: &BTreeMap<crate::ContentId, (u32, u32)>,
) -> bool {
    let (Some(previous), Some(current)) = (previous, current) else {
        return previous.is_none() && current.is_none() && provisions.is_empty();
    };
    let (Some(character), Some(profile)) = (
        state.character.as_ref(),
        ruleset_catalog.exhaustion.as_ref(),
    ) else {
        return false;
    };
    if character.exhaustion_levels != previous {
        return false;
    }
    let recovered = previous.saturating_sub(current);
    if current > previous || recovered > profile.long_rest_recovery_levels {
        return false;
    }
    if recovered == 0 {
        return provisions.is_empty();
    }
    if current != previous.saturating_sub(profile.long_rest_recovery_levels) {
        return false;
    }
    if profile.long_rest_requires_food_and_drink {
        let Ok(replacement) = rest_provision_override(state, ruleset_catalog) else {
            return false;
        };
        rest_provisions_match(&state.inventory, inventory_rules, provisions, replacement)
    } else {
        provisions.is_empty()
    }
}

pub(super) fn rest_with_preparation(
    state: &GameState,
    catalog: &RulesetCatalog,
    inventory_rules: &InventoryRules,
    fallback: &MagicRules,
    spells: &[crate::ContentId],
) -> Result<Vec<GameEvent>, String> {
    let mut events = rest(state, catalog, inventory_rules);
    if let [GameEvent::CommandRejected { reason }] = events.as_slice() {
        return Err(reason.clone());
    }
    if !events
        .iter()
        .any(|event| matches!(event, GameEvent::Rested { .. }))
    {
        return Ok(events);
    }
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "spell preparation requires a ruleset-aware character".to_owned())?;
    let rules =
        magic_rules_for_state(fallback, catalog, state).map_err(|error| error.to_string())?;
    let preparation = rules.handle(
        &character.spellcasting,
        &MagicCommand::PrepareSpells {
            spells: spells.to_vec(),
        },
        &catalog.spells,
    );
    if let [crate::MagicEvent::MagicCommandRejected { reason }] = preparation.as_slice() {
        return Err(reason.clone());
    }
    events.insert(
        0,
        GameEvent::LongRestPreparation {
            spells: spells.to_vec(),
        },
    );
    events.push(GameEvent::Magic(Box::new(preparation)));
    Ok(events)
}

/// Resolves one hour of short rest without recovering hit points or spell slots.
pub(super) fn short_rest_recovery_snapshots(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    derived: Option<&crate::DerivedCharacter>,
) -> BTreeMap<crate::ContentId, crate::CharacterResource> {
    state
        .character
        .as_ref()
        .zip(derived)
        .map(|(character, derived)| {
            ruleset_catalog
                .resources
                .iter()
                .filter(|resource| {
                    resource.short_rest_recovery.is_some()
                        || matches!(
                            resource.recovery.as_deref(),
                            Some("short-rest" | "short-or-long-rest")
                        )
                })
                .filter_map(|resource| {
                    let value = derived.resources.get(&resource.id)?;
                    let current = character.resources.get(&resource.id)?;
                    let restored = if matches!(
                        resource.recovery.as_deref(),
                        Some("short-rest" | "short-or-long-rest")
                    ) {
                        Some(value.maximum)
                    } else {
                        let recovery = resource.short_rest_recovery.as_ref()?;
                        let class_level = character
                            .classes
                            .iter()
                            .find(|class| class.class_id == recovery.class_id)?
                            .level;
                        (class_level >= recovery.minimum_class_level).then(|| {
                            current
                                .current
                                .saturating_add(i32::from(recovery.amount))
                                .min(value.maximum)
                        })
                    }?;
                    Some((
                        resource.id.clone(),
                        crate::CharacterResource {
                            current: restored,
                            maximum: value.maximum,
                        },
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn long_rest_recovery_snapshots(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    derived: Option<&crate::DerivedCharacter>,
) -> (
    BTreeMap<crate::ContentId, crate::CharacterResource>,
    BTreeMap<u8, crate::CharacterResource>,
) {
    let resources = state
        .character
        .as_ref()
        .zip(derived)
        .map(|(character, derived)| {
            ruleset_catalog
                .resources
                .iter()
                .filter(|resource| {
                    matches!(
                        resource.recovery.as_deref(),
                        Some("long-rest" | "long-rest-half" | "short-or-long-rest")
                    )
                })
                .filter_map(|resource| {
                    let value = derived.resources.get(&resource.id)?;
                    let current = match resource.recovery.as_deref() {
                        Some("long-rest-half") => {
                            let current = character.resources.get(&resource.id)?.current;
                            current
                                .saturating_add((value.maximum / 2).max(1))
                                .min(value.maximum)
                        }
                        Some("long-rest" | "short-or-long-rest") => value.maximum,
                        _ => return None,
                    };
                    Some((
                        resource.id.clone(),
                        crate::CharacterResource {
                            current,
                            maximum: value.maximum,
                        },
                    ))
                })
                .filter(|(id, _)| character.resources.contains_key(id))
                .collect::<BTreeMap<_, _>>()
        })
        .unwrap_or_default();
    let spell_slots = state
        .character
        .as_ref()
        .map(|character| {
            character
                .spellcasting
                .slots
                .iter()
                .map(|(level, slot)| {
                    (
                        *level,
                        crate::CharacterResource {
                            current: slot.maximum,
                            maximum: slot.maximum,
                        },
                    )
                })
                .collect::<BTreeMap<_, _>>()
        })
        .filter(|slots| !slots.is_empty())
        .or_else(|| {
            state.player_character.as_ref().map(|character| {
                character
                    .spellcasting
                    .slots
                    .iter()
                    .enumerate()
                    .filter(|(_, slot)| slot.maximum > 0)
                    .filter_map(|(index, slot)| {
                        u8::try_from(index + 1).ok().map(|level| {
                            (
                                level,
                                crate::CharacterResource {
                                    current: i32::from(slot.maximum),
                                    maximum: i32::from(slot.maximum),
                                },
                            )
                        })
                    })
                    .collect::<BTreeMap<_, _>>()
            })
        })
        .unwrap_or_default();
    (resources, spell_slots)
}
