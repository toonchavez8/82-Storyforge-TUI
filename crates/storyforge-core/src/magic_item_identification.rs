use super::{
    GameEvent, GameState, MagicCommand, RuntimeRules,
    apply_events_with_magic_rules_and_shop_locations, handle_game_magic_command, rejected_command,
    spell_cast_resolution_from_magic_events,
};

pub(super) fn cast(
    state: &GameState,
    rules: &RuntimeRules<'_>,
    item_id: crate::ItemInstanceId,
    slot_level: u8,
) -> Result<GameEvent, String> {
    let item = state
        .inventory
        .unique_items()
        .get(&item_id)
        .ok_or_else(|| "the item is not in the inventory".to_owned())?;
    if state.identified_magic_items.contains(&item_id) {
        return Err("this item is already identified".to_owned());
    }
    let definition = rules
        .ruleset
        .items
        .iter()
        .find(|definition| definition.id == item.definition_id)
        .ok_or_else(|| "the item definition is missing".to_owned())?;
    if definition.kind != crate::ItemKind::Consumable
        || definition.weapon_profile.is_some()
        || definition
            .inventory
            .as_ref()
            .is_none_or(|inventory| inventory.stack_limit.is_some())
    {
        return Err("identification requires a unique consumable".to_owned());
    }
    let profile = rules
        .ruleset
        .magic_item_identifications
        .iter()
        .find(|profile| profile.item == item.definition_id)
        .ok_or_else(|| "this item has no identification profile".to_owned())?;
    let spell = rules
        .ruleset
        .spells
        .iter()
        .find(|spell| spell.id == profile.spell)
        .ok_or_else(|| format!("identification spell `{}` is not defined", profile.spell))?;
    if spell.level == 0
        || !spell.effects.is_empty()
        || !spell.upcast.is_empty()
        || !spell.cantrip_scaling.is_empty()
    {
        return Err(
            "the identification spell must be a leveled spell without other effects".to_owned(),
        );
    }
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "identification requires a ruleset-aware character".to_owned())?;
    let command = MagicCommand::CastSpell {
        spell: profile.spell.clone(),
        slot_level: Some(slot_level),
        character_level: character.total_level(),
    };
    let event = handle_game_magic_command(state, rules.ruleset, rules.magic, &command)
        .pop()
        .ok_or_else(|| "the identification spell produced no result".to_owned())?;
    match &event {
        GameEvent::Magic(events) if spell_cast_resolution_from_magic_events(events).is_some() => {
            Ok(event)
        }
        GameEvent::Magic(events) => Err(events
            .iter()
            .find_map(|event| match event {
                crate::MagicEvent::MagicCommandRejected { reason } => Some(reason.clone()),
                _ => None,
            })
            .unwrap_or_else(|| "the identification spell could not be cast".to_owned())),
        GameEvent::CommandRejected { reason } => Err(reason.clone()),
        _ => Err("the identification spell could not be cast".to_owned()),
    }
}

pub(super) fn handle(
    state: &GameState,
    rules: &RuntimeRules<'_>,
    item: crate::ItemInstanceId,
    slot_level: u8,
) -> Vec<GameEvent> {
    match cast(state, rules, item, slot_level) {
        Ok(spell_event) => {
            let definition = state
                .inventory
                .unique_items()
                .get(&item)
                .map(|item| item.definition_id.clone());
            vec![
                GameEvent::MagicItemIdentified {
                    item,
                    slot_level,
                    definition,
                },
                spell_event,
            ]
        }
        Err(reason) => rejected_command(reason),
    }
}

pub(super) fn replay(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    rules: &RuntimeRules<'_>,
) -> Option<usize> {
    let GameEvent::MagicItemIdentified {
        item,
        slot_level,
        definition,
    } = events.get(index)?
    else {
        return None;
    };
    let mut expected = handle(state, rules, *item, *slot_level);
    // Legacy events did not retain the definition. The original cast still
    // validates the carried instance and its identification profile.
    if definition.is_none()
        && let Some(GameEvent::MagicItemIdentified { definition, .. }) = expected.first_mut()
    {
        *definition = None;
    }
    let end = index.checked_add(expected.len())?;
    if expected.len() != 2 || events.get(index..end) != Some(expected.as_slice()) {
        return None;
    }
    let mut projected = state.clone();
    projected.identified_magic_items.insert(*item);
    apply_events_with_magic_rules_and_shop_locations(
        &mut projected,
        &expected[1..],
        rules.inventory,
        rules.loot,
        rules.ruleset,
        rules.magic,
        rules.shop_locations,
        rules.quests,
        &rules.social.regions,
    );
    *state = projected;
    Some(expected.len())
}
