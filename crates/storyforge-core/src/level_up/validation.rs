//! Validate progression and required level-up choices.

use super::{
    CharacterAggregate, ClassMagicProfile, ClassMagicProgression, GameState, LevelUpSelection,
    RulesetCatalog, ValidatedLevelUp, count_known_spells, validate_feature_choice_selection,
    validate_metamagic_selection,
};

#[expect(
    clippy::too_many_lines,
    reason = "level-up validation checks progression rows and choices against one consistent before-and-after state"
)]
pub(super) fn validate_level_up_context<'a>(
    state: &'a GameState,
    ruleset: &'a RulesetCatalog,
    selection: &LevelUpSelection,
) -> Result<ValidatedLevelUp<'a>, String> {
    let Some(current_character) = state.character.as_ref() else {
        return Err("level-up requires an installed ruleset-aware character".to_owned());
    };
    let current_class = current_character
        .classes
        .iter()
        .find(|class| class.class_id == selection.class_id);
    let new_class = current_class.is_none();
    if new_class {
        ruleset.prepare_multiclass_entry(current_character, &selection.class_id)?;
    }
    ruleset
        .magic_rules_for_character(current_character)
        .map_err(|error| error.to_string())?;
    let next_total_level = current_character
        .total_level()
        .checked_add(1)
        .ok_or_else(|| "character level cannot exceed 255".to_owned())?;
    if ruleset
        .runtime_capabilities
        .as_ref()
        .is_some_and(|capabilities| next_total_level > capabilities.maximum_level)
    {
        return Err("the character has reached the ruleset's maximum level".to_owned());
    }
    let profile = ruleset
        .magic_profiles
        .iter()
        .find(|profile| profile.class_id == selection.class_id)
        .ok_or_else(|| format!("class `{}` has no magic profile", selection.class_id))?;
    if profile.class_progression.is_empty() {
        return Err(format!(
            "class `{}` has no complete level-up progression",
            selection.class_id
        ));
    }

    let previous_level = current_class.map_or(0, |class| class.level);
    let current_level = previous_level
        .checked_add(1)
        .ok_or_else(|| "class level cannot exceed 255".to_owned())?;
    let empty_row = ClassMagicProgression::default();
    let previous_row = if new_class {
        &empty_row
    } else {
        profile.progression_at(previous_level).ok_or_else(|| {
            format!(
                "class `{}` has no progression row for level {previous_level}",
                selection.class_id
            )
        })?
    };
    let current_row = profile.progression_at(current_level).ok_or_else(|| {
        format!(
            "class `{}` has no progression row for level {current_level}",
            selection.class_id
        )
    })?;
    ruleset
        .experience
        .validate_level_up(current_character.experience, next_total_level)?;

    if profile.has_spellcasting() && !new_class {
        let (known_cantrips, known_spells) =
            count_known_spells(&current_character.spellcasting, &ruleset.spells)?;
        if known_cantrips != usize::from(previous_row.cantrips_known)
            || known_spells != usize::from(previous_row.spells_known)
        {
            return Err(format!(
                "known spell counts do not match class `{}` level {previous_level}",
                selection.class_id
            ));
        }
    }

    let new_cantrip_count = usize::from(
        current_row
            .cantrips_known
            .checked_sub(previous_row.cantrips_known)
            .ok_or_else(|| "class cantrip progression cannot decrease".to_owned())?,
    );
    let new_spell_count = usize::from(
        current_row
            .spells_known
            .checked_sub(previous_row.spells_known)
            .ok_or_else(|| "class known-spell progression cannot decrease".to_owned())?,
    );
    if selection.new_cantrips.len() != new_cantrip_count {
        return Err(format!(
            "level {current_level} requires {new_cantrip_count} new cantrip(s)"
        ));
    }
    if selection.new_spells.len() != new_spell_count {
        return Err(format!(
            "level {current_level} requires {new_spell_count} new leveled spell(s)"
        ));
    }
    if selection.replacements.len() > usize::from(current_row.spell_replacements_on_level_up) {
        return Err(format!(
            "level {current_level} allows at most {} spell replacement(s)",
            current_row.spell_replacements_on_level_up
        ));
    }
    validate_level_up_choices(
        current_character,
        profile,
        ruleset,
        previous_row,
        current_row,
        selection,
    )?;

    let maximum_spell_level =
        highest_slot_spell_level(current_row).min(profile.maximum_spell_level);

    Ok(ValidatedLevelUp {
        character: current_character,
        profile,
        previous_level,
        current_level,
        new_class,
        maximum_spell_level,
        feature_grants: &current_row.feature_grants,
        feature_choices: &current_row.feature_choices,
    })
}

pub(super) fn highest_slot_spell_level(row: &crate::ClassMagicProgression) -> u8 {
    row.slot_maxima
        .iter()
        .rposition(|maximum| *maximum > 0)
        .map_or(0, |index| u8::try_from(index + 1).unwrap_or_default())
}

pub(super) fn validate_level_up_choices(
    character: &CharacterAggregate,
    profile: &ClassMagicProfile,
    ruleset: &RulesetCatalog,
    previous_row: &crate::ClassMagicProgression,
    current_row: &crate::ClassMagicProgression,
    selection: &LevelUpSelection,
) -> Result<(), String> {
    validate_metamagic_selection(
        character,
        profile,
        ruleset,
        previous_row.metamagic_options,
        current_row.metamagic_options,
        &selection.new_metamagic,
    )?;
    // Feature choices may use spells learned during this same level-up.
    // The spell-learning step independently validates these selections.
    let mut choice_character = character.clone();
    choice_character
        .spellcasting
        .known_spells
        .extend(selection.new_spells.iter().cloned());
    validate_feature_choice_selection(
        &choice_character,
        &profile.class_id,
        current_row.class_level,
        &current_row.feature_choices,
        &selection.new_feature_choices,
        ruleset,
    )
}
