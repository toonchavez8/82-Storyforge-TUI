use super::{
    ContentId, GameEvent, GameState, InventoryRules, MagicRules, RulesetCatalog, rest,
    rest_with_preparation,
};
use crate::{AtomicEffect, CharacterAggregate, CharacterOptionDefinition, LongRestMasteryExchange};
use crate::{CharacterChoiceKind, ItemDefinition, RuleValue};

fn exchangeable_option<'a>(
    catalog: &'a RulesetCatalog,
    category: &ContentId,
    spell: &ContentId,
) -> Option<&'a CharacterOptionDefinition> {
    catalog.options.iter().find(|option| {
        &option.category == category
            && &option.id == spell
            && option.features.is_empty()
            && option.values.is_empty()
            && matches!(
                option.effects.as_slice(),
                [AtomicEffect::GrantAtWillSpellCast {
                    spell: granted,
                    exchange_on_long_rest: true,
                    ..
                }] if granted == spell
            )
    })
}

pub(super) fn options(state: &GameState, catalog: &RulesetCatalog) -> Vec<LongRestMasteryExchange> {
    let Some(character) = state.character.as_ref() else {
        return Vec::new();
    };
    let mut exchanges = Vec::new();
    for (category_id, selected) in &character.selections {
        let Some(category) = catalog
            .creation_categories
            .iter()
            .find(|item| &item.id == category_id)
        else {
            continue;
        };
        match category.kind {
            CharacterChoiceKind::Spell => {
                let [previous] = selected.as_slice() else {
                    continue;
                };
                if !character.spellcasting.known_spells.contains(previous)
                    || exchangeable_option(catalog, category_id, previous).is_none()
                {
                    continue;
                }
                let Some(level) = catalog
                    .spells
                    .iter()
                    .find(|spell| &spell.id == previous)
                    .map(|spell| spell.level)
                else {
                    continue;
                };
                for replacement in &category.options {
                    if replacement == previous
                        || !character.spellcasting.known_spells.contains(replacement)
                        || !catalog
                            .spells
                            .iter()
                            .any(|spell| &spell.id == replacement && spell.level == level)
                    {
                        continue;
                    }
                    if exchangeable_option(catalog, category_id, replacement).is_some_and(
                        |option| {
                            option
                                .prerequisites
                                .iter()
                                .all(|predicate| character.satisfies(predicate))
                        },
                    ) {
                        exchanges.push(LongRestMasteryExchange {
                            category: category_id.clone(),
                            previous: previous.clone(),
                            replacement: replacement.clone(),
                        });
                    }
                }
            }
            CharacterChoiceKind::WeaponMastery => {
                for previous in selected {
                    if weapon_mastery_option(catalog, category_id, previous).is_none() {
                        continue;
                    }
                    for replacement in &category.options {
                        if selected.contains(replacement)
                            || weapon_mastery_option(catalog, category_id, replacement).is_none_or(
                                |option| {
                                    !option
                                        .prerequisites
                                        .iter()
                                        .all(|predicate| character.satisfies(predicate))
                                },
                            )
                        {
                            continue;
                        }
                        exchanges.push(LongRestMasteryExchange {
                            category: category_id.clone(),
                            previous: previous.clone(),
                            replacement: replacement.clone(),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    exchanges
}

fn weapon_mastery_option<'a>(
    catalog: &'a RulesetCatalog,
    category: &ContentId,
    option_id: &ContentId,
) -> Option<&'a CharacterOptionDefinition> {
    let option = catalog
        .options
        .iter()
        .find(|option| &option.category == category && &option.id == option_id)?;
    if !option.effects.is_empty() || !option.features.is_empty() || option.values.len() != 1 {
        return None;
    }
    let Some(RuleValue::Id(item_id)) = option.values.get("weapon") else {
        return None;
    };
    let item: &ItemDefinition = catalog.items.iter().find(|item| &item.id == item_id)?;
    item.weapon_profile
        .as_ref()
        .is_some_and(|profile| profile.mastery.is_some())
        .then_some(option)
}

pub(super) fn apply(
    character: &mut CharacterAggregate,
    catalog: &RulesetCatalog,
    exchange: &LongRestMasteryExchange,
) {
    let Some(selected) = character.selections.get_mut(&exchange.category) else {
        return;
    };
    if catalog.creation_categories.iter().any(|category| {
        category.id == exchange.category && category.kind == CharacterChoiceKind::WeaponMastery
    }) {
        // Weapon mastery is a multi-choice category, so replace one entry in place.
        if let Some(previous) = selected
            .iter_mut()
            .find(|option| **option == exchange.previous)
        {
            *previous = exchange.replacement.clone();
        }
        return;
    }
    selected.clone_from(&vec![exchange.replacement.clone()]);
    character
        .spellcasting
        .prepared_spells
        .retain(|spell| spell != &exchange.previous);
    if catalog.is_always_prepared_spell(character, &exchange.replacement)
        && !character
            .spellcasting
            .prepared_spells
            .contains(&exchange.replacement)
    {
        character
            .spellcasting
            .prepared_spells
            .push(exchange.replacement.clone());
    }
    character.provenance.remove(exchange.previous.as_str());
    character.provenance.insert(
        exchange.replacement.to_string(),
        vec![exchange.replacement.clone()],
    );
}

pub(super) fn resolve(
    state: &GameState,
    catalog: &RulesetCatalog,
    inventory: &InventoryRules,
    fallback: &MagicRules,
    spells: Option<&[ContentId]>,
    exchange: &LongRestMasteryExchange,
    cantrip: Option<&crate::LongRestCantripExchange>,
) -> Result<Vec<GameEvent>, String> {
    if !options(state, catalog).contains(exchange) {
        return Err("the selected spell mastery exchange is unavailable".to_owned());
    }
    let mut projected = state.clone();
    let character = projected
        .character
        .as_mut()
        .ok_or("a character is required")?;
    apply(character, catalog, exchange);
    let mut events = if let Some(cantrip) = cantrip {
        super::long_rest_cantrip::resolve(
            &projected, catalog, inventory, fallback, spells, cantrip,
        )?
    } else if let Some(spells) = spells {
        rest_with_preparation(&projected, catalog, inventory, fallback, spells)?
    } else {
        let events = rest(&projected, catalog, inventory);
        if let [GameEvent::CommandRejected { reason }] = events.as_slice() {
            return Err(reason.clone());
        }
        events
    };
    if events
        .iter()
        .any(|event| matches!(event, GameEvent::Rested { .. }))
    {
        events.insert(
            0,
            GameEvent::LongRestMasteryExchange {
                spells: spells.map(<[ContentId]>::to_vec),
                exchange: exchange.clone(),
                cantrip: cantrip.cloned(),
            },
        );
    }
    Ok(events)
}
