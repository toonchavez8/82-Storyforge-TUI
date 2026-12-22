use crate::{
    CharacterAggregate, CharacterChoiceKind, CharacterOptionDefinition, ContentId, GameState,
    RulesetCatalog, apply_option,
};

fn eligible_option<'a>(
    character: &CharacterAggregate,
    catalog: &'a RulesetCatalog,
    category_id: &ContentId,
    option_id: &ContentId,
) -> Result<&'a CharacterOptionDefinition, String> {
    let category = catalog
        .creation_categories
        .iter()
        .find(|category| &category.id == category_id)
        .ok_or_else(|| format!("unknown feature choice category `{category_id}`"))?;
    if !category.deferred_feature_choice
        || !matches!(
            category.kind,
            CharacterChoiceKind::Custom | CharacterChoiceKind::Spell
        )
        || category.minimum != 0
        || category.maximum == 0
        || !category.options.contains(option_id)
        || character
            .selections
            .get(category_id)
            .is_some_and(|choices| {
                choices.contains(option_id) || choices.len() >= usize::from(category.maximum)
            })
        || !category
            .prerequisites
            .iter()
            .all(|predicate| character.satisfies(predicate))
    {
        return Err(format!("feature choice `{option_id}` is not available"));
    }
    let granted = character.classes.iter().any(|class| {
        catalog.magic_profiles.iter().any(|profile| {
            profile.class_id == class.class_id
                && profile.class_progression.iter().any(|row| {
                    row.class_level <= class.level
                        && row.feature_choices.iter().any(|grant| {
                            &grant.category == category_id
                                && grant.minimum == category.maximum
                                && grant.maximum == category.maximum
                                && match category.kind {
                                    CharacterChoiceKind::Spell => {
                                        grant.spell_level.is_some_and(|level| {
                                            character.spellcasting.known_spells.contains(option_id)
                                                && catalog.spells.iter().any(|spell| {
                                                    &spell.id == option_id && spell.level == level
                                                })
                                        })
                                    }
                                    _ => grant.spell_level.is_none(),
                                }
                                && grant
                                    .prerequisites
                                    .iter()
                                    .all(|predicate| character.satisfies(predicate))
                                && grant
                                    .required_when
                                    .as_ref()
                                    .is_none_or(|predicate| character.satisfies(predicate))
                        })
                })
        })
    });
    if !granted {
        return Err(format!(
            "feature choice category `{category_id}` has not been granted"
        ));
    }
    catalog
        .options
        .iter()
        .find(|option| &option.id == option_id && &option.category == category_id)
        .filter(|option| {
            option
                .prerequisites
                .iter()
                .all(|predicate| character.satisfies(predicate))
        })
        .ok_or_else(|| format!("feature choice `{option_id}` is not eligible"))
}

/// Lists missing, granted class-feature choices explicitly enabled for deferred selection.
#[must_use]
pub fn available_deferred_feature_choices(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
) -> Vec<(ContentId, ContentId)> {
    catalog
        .creation_categories
        .iter()
        .filter(|category| category.deferred_feature_choice)
        .flat_map(|category| {
            category.options.iter().filter_map(move |option| {
                eligible_option(character, catalog, &category.id, option)
                    .ok()
                    .map(|_| (category.id.clone(), option.clone()))
            })
        })
        .collect()
}

pub(crate) fn plan_choice(
    state: &GameState,
    catalog: &RulesetCatalog,
    category: &ContentId,
    option: &ContentId,
) -> Result<CharacterAggregate, String> {
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "no completed character is installed".to_owned())?;
    let definition = eligible_option(character, catalog, category, option)?;
    let mut updated = character.clone();
    apply_option(&mut updated, definition, catalog).map_err(|error| error.to_string())?;
    Ok(updated)
}
