//! Validates crafting commands and produces replayable crafting events.

use super::{
    ChaCha8Rng, ContentId, CraftOutcome, CraftingCheckResult, CraftingCommand, CraftingError,
    CraftingEvent, CraftingInput, CraftingRules, DiceGroup, DiceRollRequest, GameEvent, GameState,
    InventoryRules, RulesetCatalog, ability_modifier, advance_clock_events, combine_roll_modes,
    condition_check_disadvantage, condition_skill_check_disadvantage, configured_ability_modifier,
    derive_current_character, foresight_combat, foresight_pool_size, heroic_inspiration,
    rejected_command,
};

pub(super) fn handle_game_crafting_command(
    state: &GameState,
    inventory_rules: &InventoryRules,
    ruleset_catalog: &RulesetCatalog,
    crafting_rules: &CraftingRules,
    recipe_id: &crate::ContentId,
    input: CraftingInput,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let Some(recipe) = crafting_rules.recipe(recipe_id) else {
        return rejected_crafting(CraftingError::RecipeNotFound(recipe_id.clone()).to_string());
    };
    if let Err(reason) = validate_crafting_context(state, recipe_id, recipe) {
        return rejected_crafting(reason);
    }
    let inspiration = match crafting_inspiration(state, ruleset_catalog, recipe, input) {
        Ok(selection) => selection,
        Err(reason) => return rejected_command(reason),
    };
    let ingredient_quality = match input {
        CraftingInput::IngredientQuality(grade) => Some(grade),
        _ => None,
    };
    let foresight_index = match input {
        CraftingInput::Foresight(index) => Some(index),
        _ => None,
    };
    let foresight = if let Some(index) = foresight_index {
        match crafting_foresight(state, ruleset_catalog, recipe, index) {
            Ok(selection) => Some(selection),
            Err(reason) => return rejected_crafting(reason),
        }
    } else {
        None
    };
    if recipe.ingredient_quality.is_some() != ingredient_quality.is_some() {
        return rejected_crafting(if recipe.ingredient_quality.is_some() {
            format!("recipe `{recipe_id}` requires an assessed ingredient quality")
        } else {
            format!("recipe `{recipe_id}` does not use an ingredient-quality matrix")
        });
    }
    let (mut outcome, mut check_result, mut candidate_rng) = match plan_crafting_check(
        state,
        ruleset_catalog,
        recipe,
        ingredient_quality,
        foresight,
        rng,
    ) {
        Ok(plan) => plan,
        Err(reason) => return rejected_crafting(reason),
    };
    let mut replacement = None;
    if let Some((die_index, _, _)) = &inspiration {
        let Some(result) = check_result.as_mut() else {
            return rejected_command("this recipe has no active check".into());
        };
        if *die_index >= result.dice.dice.len() {
            return rejected_command("that die is unavailable for Heroic Inspiration".into());
        }
        let Some(roll) =
            heroic_inspiration::reroll_die(&mut result.dice, *die_index, &mut candidate_rng)
        else {
            return rejected_command("the inspiration die could not be rolled".into());
        };
        result.total = result.dice.total;
        outcome = crafting_outcome(result.total, recipe.check.as_ref().unwrap());
        replacement = Some(roll);
    }
    let event = match complete_crafting_plan(
        state,
        inventory_rules,
        crafting_rules,
        recipe,
        ingredient_quality,
        outcome,
        check_result,
    ) {
        Ok(event) => event,
        Err(reason) => return rejected_crafting(reason),
    };

    *rng = candidate_rng;
    let mut game_events = Vec::new();
    if let Some((die_index, resource, previous_resource)) = inspiration {
        game_events.push(GameEvent::CraftHeroicInspirationChosen {
            recipe: recipe_id.clone(),
            die_index,
            resource,
            previous_resource,
            current_resource: crate::CharacterResource {
                current: 0,
                maximum: 1,
            },
        });
        game_events.push(GameEvent::DiceRolled {
            roll: Box::new(replacement.unwrap()),
        });
    }
    game_events.push(GameEvent::Crafting(Box::new(event)));
    if recipe.duration_minutes > 0 {
        game_events.extend(advance_clock_events(state, recipe.duration_minutes));
    }
    game_events
}

pub(super) fn crafting_inspiration(
    state: &GameState,
    catalog: &RulesetCatalog,
    recipe: &crate::RecipeDefinition,
    input: CraftingInput,
) -> Result<Option<(usize, ContentId, crate::CharacterResource)>, String> {
    let CraftingInput::Inspiration(die_index) = input else {
        return Ok(None);
    };
    if recipe.check.is_none() || recipe.ingredient_quality.is_some() {
        return Err("Heroic Inspiration requires a checked recipe".into());
    }
    let (resource, previous) = heroic_inspiration::available_resource(state, catalog)
        .ok_or_else(|| "Heroic Inspiration is unavailable".to_owned())?;
    Ok(Some((die_index, resource, previous)))
}

pub(super) fn complete_crafting_plan(
    state: &GameState,
    inventory_rules: &InventoryRules,
    crafting_rules: &CraftingRules,
    recipe: &crate::RecipeDefinition,
    ingredient_quality: Option<crate::IngredientQuality>,
    outcome: CraftOutcome,
    check_result: Option<CraftingCheckResult>,
) -> Result<CraftingEvent, String> {
    let command = match ingredient_quality {
        Some(grade) => CraftingCommand::CompleteCraftWithIngredientQuality {
            recipe: recipe.id.clone(),
            outcome,
            ingredient_quality: grade,
        },
        None => CraftingCommand::CompleteCraft {
            recipe: recipe.id.clone(),
            outcome,
        },
    };
    let mut events = crafting_rules.handle(&state.inventory, inventory_rules, &command);
    let mut event = events
        .pop()
        .ok_or_else(|| "the crafting rules returned no result".to_owned())?;
    match &mut event {
        CraftingEvent::CraftCompleted {
            check: result,
            duration_minutes,
            ingredient_quality: recorded_quality,
            ..
        } => {
            *result = check_result;
            *duration_minutes = recipe.duration_minutes;
            *recorded_quality = ingredient_quality;
        }
        CraftingEvent::CraftCommandRejected { reason } => {
            return Err(reason.clone());
        }
    }
    Ok(event)
}

pub(super) fn crafting_foresight(
    state: &GameState,
    catalog: &RulesetCatalog,
    recipe: &crate::RecipeDefinition,
    index: usize,
) -> Result<(usize, u8), String> {
    if recipe.check.is_none()
        || recipe.ingredient_quality.is_some()
        || foresight_pool_size(state, catalog).is_none()
    {
        return Err("Foresight is unavailable for this recipe".to_owned());
    }
    let value = state
        .foresight_rolls
        .get(index)
        .copied()
        .filter(|v| (1..=20).contains(v))
        .ok_or_else(|| "that Foresight roll is unavailable".to_owned())?;
    Ok((index, value))
}

pub(super) fn plan_crafting_check(
    state: &GameState,
    catalog: &RulesetCatalog,
    recipe: &crate::RecipeDefinition,
    ingredient_quality: Option<crate::IngredientQuality>,
    foresight: Option<(usize, u8)>,
    rng: &ChaCha8Rng,
) -> Result<(CraftOutcome, Option<CraftingCheckResult>, ChaCha8Rng), String> {
    let mut candidate_rng = rng.clone();
    if let Some(grade) = ingredient_quality {
        let outcome = crafting_quality_outcome(state, recipe, grade)?;
        return Ok((outcome, None, candidate_rng));
    }
    if let Some(check) = recipe.check.as_ref() {
        let (outcome, result) = roll_crafting_check(
            state,
            catalog,
            &recipe.id,
            check,
            foresight,
            &mut candidate_rng,
        )?;
        return Ok((outcome, Some(result), candidate_rng));
    }
    // Recipes without a check preserve the random stream.
    Ok((CraftOutcome::Standard, None, candidate_rng))
}

pub(super) fn roll_crafting_check(
    state: &GameState,
    ruleset: &RulesetCatalog,
    recipe: &ContentId,
    check: &crate::CraftingCheckDefinition,
    foresight: Option<(usize, u8)>,
    rng: &mut ChaCha8Rng,
) -> Result<(CraftOutcome, CraftingCheckResult), String> {
    let modifier = crafting_check_modifier(state, ruleset, check)?;
    let request = DiceRollRequest {
        label: format!("Crafting check for {recipe}"),
        dice: vec![DiceGroup {
            count: 1,
            sides: 20,
        }],
        modifier,
        mode: combine_roll_modes(
            check.mode,
            if condition_check_disadvantage(state, ruleset, check.ability)
                || condition_skill_check_disadvantage(
                    state,
                    ruleset,
                    check.ability,
                    check.skill.as_ref(),
                )
            {
                crate::RollMode::Disadvantage
            } else {
                crate::RollMode::Normal
            },
        ),
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    let (dice, _) = foresight_combat::roll_check(rng, &request, foresight)
        .ok_or_else(|| "the crafting check could not be rolled".to_owned())?;
    let total = dice.total;
    let outcome = crafting_outcome(total, check);
    Ok((
        outcome,
        CraftingCheckResult {
            ability: check.ability,
            skill: check.skill.clone(),
            dc: check.dc,
            dice,
            foresight_index: foresight.map(|(index, _)| index),
            modifier,
            total,
        },
    ))
}

pub(super) fn crafting_outcome(total: i16, check: &crate::CraftingCheckDefinition) -> CraftOutcome {
    let exceptional_total = i16::from(check.dc) + i16::from(check.exceptional_margin);
    if total >= exceptional_total {
        CraftOutcome::Exceptional
    } else if total >= i16::from(check.dc) {
        CraftOutcome::Standard
    } else {
        CraftOutcome::Flawed
    }
}

pub(super) fn validate_crafting_context(
    state: &GameState,
    recipe_id: &crate::ContentId,
    recipe: &crate::RecipeDefinition,
) -> Result<(), String> {
    if !state.known_recipes.contains(recipe_id) {
        return Err(format!("recipe `{recipe_id}` is not known"));
    }
    validate_crafting_environment(state, recipe)
}

pub(super) fn validate_crafting_environment(
    state: &GameState,
    recipe: &crate::RecipeDefinition,
) -> Result<(), String> {
    let Some(world) = &state.world else {
        return Err("the world has not been initialized".to_owned());
    };
    if world.journey.is_some() {
        return Err("crafting is unavailable during travel".to_owned());
    }
    if state.combat.is_some() {
        return Err("crafting is unavailable during combat".to_owned());
    }
    if recipe
        .required_location
        .as_ref()
        .is_some_and(|location| location != &world.current_location)
    {
        return Err("the character is not at the required crafting location".to_owned());
    }
    if let Some(permission) = &recipe.required_permission
        && state.flags.get(&permission.flag) != Some(&1)
    {
        return Err(format!("Required permission: {}", permission.description));
    }
    if recipe.required_tool.as_ref().is_some_and(|tool| {
        let carried = state
            .inventory
            .unique_items()
            .values()
            .any(|instance| &instance.definition_id == tool);
        // Creation grants remain on the character's starting inventory.
        let granted = state
            .character
            .as_ref()
            .is_some_and(|character| character.inventory.contains(tool));
        !carried && !granted
    }) {
        return Err("the required crafting tool is not in the inventory".to_owned());
    }
    if state.character.is_none() && state.player_character.is_none() {
        return Err("a player character is required to craft".to_owned());
    }
    Ok(())
}

pub(super) fn crafting_quality_outcome(
    state: &GameState,
    recipe: &crate::RecipeDefinition,
    grade: crate::IngredientQuality,
) -> Result<CraftOutcome, String> {
    let Some(profile) = recipe.ingredient_quality.as_ref() else {
        return Err(format!(
            "recipe `{}` does not use an ingredient-quality matrix",
            recipe.id
        ));
    };
    let Some(character) = state.character.as_ref() else {
        return Err("a ruleset-aware character is required for this quality matrix".to_owned());
    };
    let skills = character
        .proficiencies
        .get(&crate::ProficiencyDomain::Skill);
    let tools = character.proficiencies.get(&crate::ProficiencyDomain::Tool);
    Ok(crate::potion_quality_outcome(
        grade,
        skills.is_some_and(|ids| ids.contains(&profile.skill_proficiency)),
        tools.is_some_and(|ids| ids.contains(&profile.tool_proficiency)),
    ))
}

pub(super) fn crafting_check_modifier(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    check: &crate::CraftingCheckDefinition,
) -> Result<i16, String> {
    let derived = derive_current_character(state, ruleset_catalog)?;
    let base = if let Some(skill) = &check.skill {
        let Some(value) = derived
            .as_ref()
            .and_then(|character| character.skill_modifiers.get(skill))
        else {
            return Err(format!("crafting skill `{skill}` is unavailable"));
        };
        i16::try_from(*value)
            .map_err(|_| format!("crafting skill modifier for `{skill}` is out of range"))?
    } else {
        match configured_ability_modifier(derived.as_ref(), check.ability)? {
            Some(value) => value,
            None => state.player_character.as_ref().map_or_else(
                || Err("a character ability score is required to craft".to_owned()),
                |character| {
                    Ok(i16::from(ability_modifier(
                        character.abilities.get(check.ability),
                    )))
                },
            )?,
        }
    };
    base.checked_add(check.modifier)
        .ok_or_else(|| "the crafting check modifier is out of range".to_owned())
}

pub(super) fn rejected_crafting(reason: String) -> Vec<GameEvent> {
    vec![GameEvent::Crafting(Box::new(
        CraftingEvent::CraftCommandRejected { reason },
    ))]
}
