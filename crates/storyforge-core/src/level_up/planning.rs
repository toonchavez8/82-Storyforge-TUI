//! Build a complete candidate level-up before emitting an event.

use super::{
    ChaCha8Rng, GameState, LevelUpPlan, LevelUpSelection, RulesetCatalog,
    apply_eligible_bonus_spell_grants, apply_level_up_feature_choices, apply_level_up_hit_points,
    apply_level_up_resources, apply_level_up_spells, project_legacy_level_up,
    roll_level_up_hit_die, validate_level_up_context,
};

pub(super) fn plan_level_up(
    state: &GameState,
    ruleset: &RulesetCatalog,
    selection: &LevelUpSelection,
    rng: Option<&mut ChaCha8Rng>,
) -> Result<LevelUpPlan, String> {
    let context = validate_level_up_context(state, ruleset, selection)?;
    let mut character = if context.new_class {
        ruleset.prepare_multiclass_entry(context.character, &selection.class_id)?
    } else {
        let mut character = context.character.clone();
        let class = character
            .classes
            .iter_mut()
            .find(|class| class.class_id == selection.class_id)
            .ok_or_else(|| "the selected class is missing".to_owned())?;
        class.level = context.current_level;
        character
    };
    let (spellcasting, mut magic_events) =
        apply_level_up_spells(&context, &character, ruleset, selection)?;
    character.spellcasting = spellcasting;
    if !context.new_class {
        for feature in context.feature_grants {
            character.features.insert(feature.clone());
            character
                .provenance
                .entry(feature.as_str().to_owned())
                .or_default()
                .push(selection.class_id.clone());
        }
    }
    if !selection.new_metamagic.is_empty()
        && let Some(category) = &context.profile.metamagic_category
    {
        character
            .selections
            .entry(category.clone())
            .or_default()
            .extend(selection.new_metamagic.iter().cloned());
    }
    apply_level_up_feature_choices(
        &mut character,
        context.feature_choices,
        &selection.new_feature_choices,
        ruleset,
    )?;
    apply_eligible_bonus_spell_grants(&mut character, ruleset, &mut magic_events)?;
    let spellcasting = character.spellcasting.clone();
    let hit_die = ruleset.level_up_hit_die(&selection.class_id);
    let hit_point_roll = if selection.roll_hit_points {
        let roll = roll_level_up_hit_die(hit_die, rng)?;
        let result = u8::try_from(roll.total).map_err(|_| "invalid hit die roll".to_owned())?;
        character
            .hit_point_rolls
            .entry(selection.class_id.clone())
            .or_default()
            .insert(context.current_level, result);
        Some(roll)
    } else {
        None
    };
    apply_level_up_resources(context.character, &mut character, ruleset)?;
    let mut player_character = state
        .player_character
        .as_ref()
        .map(|legacy| {
            project_legacy_level_up(
                legacy,
                context.character.total_level(),
                context.character.total_level().saturating_add(1),
                &spellcasting,
                &ruleset.spells,
            )
        })
        .transpose()?;
    if hit_die.is_some() {
        apply_level_up_hit_points(state, &mut character, player_character.as_mut(), ruleset)?;
    }

    Ok(LevelUpPlan {
        previous_level: context.previous_level,
        current_level: context.current_level,
        magic_events,
        hit_point_roll,
        character,
        player_character,
    })
}
