use std::collections::BTreeMap;

use rand_chacha::ChaCha8Rng;

use super::{
    GameEvent, GameState, MagicCommand, MagicRules, RulesetCatalog, magic_rules_for_state,
    short_rest, short_rest_hit_dice, short_rest_slot_recovery,
};
use crate::ShortRestSpellExchange;

pub(super) fn options(state: &GameState, catalog: &RulesetCatalog) -> Vec<ShortRestSpellExchange> {
    let Some(character) = state.character.as_ref() else {
        return Vec::new();
    };
    if character.classes.len() != 1 {
        return Vec::new();
    }
    let mut eligible = character.classes.iter().filter_map(|class| {
        catalog.magic_profiles.iter().find(|profile| {
            profile.class_id == class.class_id
                && profile
                    .short_rest_prepared_exchange_minimum_level
                    .is_some_and(|minimum| class.level >= minimum)
        })
    });
    let Some(profile) = eligible.next() else {
        return Vec::new();
    };
    if eligible.next().is_some() {
        return Vec::new();
    }
    let class_spells: Vec<_> = catalog
        .spells
        .iter()
        .filter(|spell| {
            spell.level > 0
                && spell.level <= profile.maximum_spell_level
                && character
                    .spellcasting
                    .slots
                    .get(&spell.level)
                    .is_some_and(|slot| slot.maximum > 0)
                && profile.spell_grants.iter().any(|grant| {
                    grant.source == profile.class_id && grant.spells.contains(&spell.id)
                })
        })
        .map(|spell| &spell.id)
        .collect();
    let casting = &character.spellcasting;
    let mut exchanges = Vec::new();
    for previous in &casting.prepared_spells {
        if !class_spells.contains(&previous)
            || !casting.known_spells.contains(previous)
            || casting.bonus_spells.contains(previous)
            || catalog.is_always_prepared_spell(character, previous)
        {
            continue;
        }
        for replacement in &class_spells {
            if casting.known_spells.contains(replacement)
                && !casting.prepared_spells.contains(replacement)
                && !casting.bonus_spells.contains(replacement)
                && !catalog.is_always_prepared_spell(character, replacement)
            {
                exchanges.push(ShortRestSpellExchange {
                    previous: previous.clone(),
                    replacement: (*replacement).clone(),
                });
            }
        }
    }
    exchanges
}

pub(super) fn resolve(
    state: &GameState,
    catalog: &RulesetCatalog,
    fallback: &MagicRules,
    exchange: &ShortRestSpellExchange,
    hit_dice: u8,
    slots: &BTreeMap<u8, u8>,
    rng: &mut ChaCha8Rng,
) -> Result<Vec<GameEvent>, String> {
    if !options(state, catalog).contains(exchange) {
        return Err("the selected prepared-spell exchange is unavailable".to_owned());
    }
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "a ruleset-aware character is required".to_owned())?;
    let mut prepared = character.spellcasting.prepared_spells.clone();
    let previous = prepared
        .iter_mut()
        .find(|spell| **spell == exchange.previous)
        .ok_or_else(|| "the selected spell is not prepared".to_owned())?;
    *previous = exchange.replacement.clone();
    let mut rules =
        magic_rules_for_state(fallback, catalog, state).map_err(|error| error.to_string())?;
    rules.set_preparation_window_open(true);
    let preparation = rules.handle(
        &character.spellcasting,
        &MagicCommand::PrepareSpells { spells: prepared },
        &catalog.spells,
    );
    if let [crate::MagicEvent::MagicCommandRejected { reason }] = preparation.as_slice() {
        return Err(reason.clone());
    }

    let rest = if hit_dice > 0 {
        short_rest_hit_dice::resolve(state, catalog, hit_dice, slots, rng)?
    } else if slots.is_empty() {
        short_rest(state, catalog)
    } else {
        short_rest_slot_recovery::resolve(state, catalog, slots)?
    };
    if let [GameEvent::CommandRejected { reason }] = rest.as_slice() {
        return Err(reason.clone());
    }
    if !rest
        .iter()
        .any(|event| matches!(event, GameEvent::ShortRested { .. }))
    {
        return Ok(rest);
    }
    let mut events = vec![GameEvent::ShortRestSpellExchange {
        exchange: exchange.clone(),
        hit_dice,
        slots: slots.clone(),
    }];
    events.extend(rest);
    events.push(GameEvent::Magic(Box::new(preparation)));
    Ok(events)
}
