use super::{
    ChaCha8Rng, ContentId, CraftingCheckResult, DiceGroup, DiceRollRequest, GameEvent, GameState,
    MagicCommand, RuntimeRules, apply_events_with_magic_rules_and_shop_locations,
    crafting_check_modifier, foresight_combat, foresight_pool_size, handle_game_magic_command,
    rejected_command, rng_from_state, spell_cast_resolution_from_magic_events,
    validate_crafting_environment,
};

pub(super) struct AnalysisContext {
    item: crate::ItemInstance,
    recipe: ContentId,
    profile: crate::PotionDeconstruction,
    pub(super) modifier: i16,
    spell_event: GameEvent,
}

pub(super) fn handle(
    state: &GameState,
    rules: &RuntimeRules<'_>,
    item_id: crate::ItemInstanceId,
    slot_level: u8,
    foresight_index: Option<usize>,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let AnalysisContext {
        item,
        recipe,
        profile,
        modifier,
        spell_event,
    } = match analysis_context(state, rules, item_id, slot_level) {
        Ok(context) => context,
        Err(reason) => return rejected_command(reason),
    };
    let foresight = if let Some(index) = foresight_index {
        if foresight_pool_size(state, rules.ruleset).is_none() {
            return rejected_command("Foresight is unavailable for this analysis".to_owned());
        }
        let Some(value) = state
            .foresight_rolls
            .get(index)
            .copied()
            .filter(|value| (1..=20).contains(value))
        else {
            return rejected_command("that Foresight roll is unavailable".to_owned());
        };
        Some((index, value))
    } else {
        None
    };
    let request = DiceRollRequest {
        label: format!("Potion analysis for {}", item.definition_id),
        dice: vec![DiceGroup {
            count: 1,
            sides: 20,
        }],
        modifier,
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    let mut candidate_rng = rng.clone();
    let Some((dice, _)) = foresight_combat::roll_check(&mut candidate_rng, &request, foresight)
    else {
        return rejected_command("the potion analysis check could not be rolled".to_owned());
    };
    let learned_recipe = (dice.total >= i16::from(profile.dc)).then_some(recipe);
    let check = CraftingCheckResult {
        ability: profile.ability,
        skill: Some(profile.skill),
        dc: profile.dc,
        modifier,
        total: dice.total,
        dice,
        foresight_index,
    };
    *rng = candidate_rng;
    vec![
        GameEvent::PotionDeconstructed(Box::new(crate::PotionDeconstructionResolution {
            item,
            slot_level,
            check,
            learned_recipe,
        })),
        spell_event,
    ]
}

pub(super) fn analysis_context(
    state: &GameState,
    rules: &RuntimeRules<'_>,
    item_id: crate::ItemInstanceId,
    slot_level: u8,
) -> Result<AnalysisContext, String> {
    let item = state
        .inventory
        .unique_items()
        .get(&item_id)
        .ok_or_else(|| "the potion is not in the inventory".to_owned())?;
    if state.equipment.contains_instance(item_id) {
        return Err("unequip the potion before analyzing it".to_owned());
    }
    // This also checks quest-item protection without changing the real inventory.
    state
        .inventory
        .clone()
        .remove_unique_item(item_id, rules.inventory)
        .map_err(|error| error.to_string())?;
    let recipe = rules
        .crafting
        .deconstruction_for_item(&item.definition_id)
        .ok_or_else(|| "this item has no deconstruction profile".to_owned())?;
    if state.known_recipes.contains(&recipe.id) {
        return Err("the recipe is already known".to_owned());
    }
    validate_crafting_environment(state, recipe)?;
    let profile = recipe
        .deconstruction
        .as_ref()
        .ok_or_else(|| "this recipe has no deconstruction profile".to_owned())?;
    let spell = rules
        .ruleset
        .spells
        .iter()
        .find(|spell| spell.id == profile.spell)
        .ok_or_else(|| format!("analysis spell `{}` is not defined", profile.spell))?;
    // Analysis supplies the spell's object effect. Other spell effects need
    // their own target resolution and cannot safely be discarded here.
    if spell.level == 0
        || !spell.effects.is_empty()
        || !spell.upcast.is_empty()
        || !spell.cantrip_scaling.is_empty()
    {
        return Err("the analysis spell must be a leveled spell without other effects".to_owned());
    }
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "a ruleset-aware character is required to analyze a potion".to_owned())?;
    let check = crate::CraftingCheckDefinition {
        ability: profile.ability,
        skill: Some(profile.skill.clone()),
        dc: profile.dc,
        exceptional_margin: 1,
        mode: crate::RollMode::Normal,
        modifier: 0,
    };
    let modifier = crafting_check_modifier(state, rules.ruleset, &check)?;
    let cast = MagicCommand::CastSpell {
        spell: profile.spell.clone(),
        slot_level: Some(slot_level),
        character_level: character.total_level(),
    };
    let mut events = handle_game_magic_command(state, rules.ruleset, rules.magic, &cast);
    let event = events
        .pop()
        .ok_or_else(|| "the analysis spell produced no result".to_owned())?;
    match &event {
        GameEvent::Magic(events) if spell_cast_resolution_from_magic_events(events).is_some() => {}
        GameEvent::Magic(events) => {
            let reason = events
                .iter()
                .find_map(|event| match event {
                    crate::MagicEvent::MagicCommandRejected { reason } => Some(reason.clone()),
                    _ => None,
                })
                .unwrap_or_else(|| "the analysis spell could not be cast".to_owned());
            return Err(reason);
        }
        GameEvent::CommandRejected { reason } => return Err(reason.clone()),
        _ => return Err("the analysis spell could not be cast".to_owned()),
    }
    Ok(AnalysisContext {
        item: item.clone(),
        recipe: recipe.id.clone(),
        profile: profile.clone(),
        modifier,
        spell_event: event,
    })
}

pub(super) fn replay(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    rules: &RuntimeRules<'_>,
) -> Option<usize> {
    let GameEvent::PotionDeconstructed(resolution) = events.get(index)? else {
        return None;
    };
    let mut rng = rng_from_state(state);
    let expected = handle(
        state,
        rules,
        resolution.item.instance_id,
        resolution.slot_level,
        resolution.check.foresight_index,
        &mut rng,
    );
    let end = index.checked_add(expected.len())?;
    if expected.len() != 2 || events.get(index..end) != Some(expected.as_slice()) {
        return None;
    }
    let mut projected = state.clone();
    projected
        .inventory
        .remove_unique_item(resolution.item.instance_id, rules.inventory)
        .ok()?;
    if let Some(recipe) = &resolution.learned_recipe {
        projected.known_recipes.insert(recipe.clone());
    }
    if let Some(index) = resolution.check.foresight_index {
        projected.foresight_rolls.remove(index);
    } else {
        projected.rng_counter = projected
            .rng_counter
            .saturating_add(u64::try_from(resolution.check.dice.dice.len()).unwrap_or(u64::MAX));
    }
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
