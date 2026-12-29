use crate::{
    AtomicEffect, CharacterAggregate, CharacterChoiceKind, CharacterOptionDefinition, ContentId,
    CreationCategoryDefinition, GameState, RulesetCatalog, apply_option,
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
        .ok_or_else(|| format!("unknown recipe choice category `{category_id}`"))?;
    if !category.deferred_recipe_choice
        || category.kind != CharacterChoiceKind::Custom
        || category.minimum == 0
        || category.minimum != category.maximum
    {
        return Err(format!(
            "category `{category_id}` does not allow deferred recipe choices"
        ));
    }
    let selected = character
        .selections
        .get(category_id)
        .map_or(&[][..], Vec::as_slice);
    if selected.len() >= usize::from(category.maximum)
        || selected.contains(option_id)
        || !category
            .prerequisites
            .iter()
            .all(|predicate| character.satisfies(predicate))
        || !category.options.contains(option_id)
    {
        return Err(format!("recipe choice `{option_id}` is not available"));
    }
    let option = catalog
        .options
        .iter()
        .find(|option| &option.id == option_id && &option.category == category_id)
        .ok_or_else(|| format!("unknown recipe option `{option_id}`"))?;
    if !option.features.is_empty()
        || !option.values.is_empty()
        || !matches!(option.effects.as_slice(), [AtomicEffect::LearnRecipe(_)])
        || !option
            .prerequisites
            .iter()
            .all(|predicate| character.satisfies(predicate))
    {
        return Err(format!("recipe option `{option_id}` is not eligible"));
    }
    Ok(option)
}

/// Returns missing, ruleset-authorized recipe choices for a completed character.
///
/// Categories must explicitly allow deferred selection and contain only recipe grants.
#[must_use]
pub fn available_deferred_recipe_choices(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
) -> Vec<(ContentId, ContentId)> {
    catalog
        .creation_categories
        .iter()
        .filter(|category| category.deferred_recipe_choice)
        .flat_map(|category: &CreationCategoryDefinition| {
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
) -> Result<(CharacterAggregate, ContentId), String> {
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "no completed character is installed".to_owned())?;
    let definition = eligible_option(character, catalog, category, option)?;
    let [AtomicEffect::LearnRecipe(recipe)] = definition.effects.as_slice() else {
        return Err("the choice does not grant exactly one recipe".to_owned());
    };
    let mut updated = character.clone();
    apply_option(&mut updated, definition, catalog).map_err(|error| error.to_string())?;
    Ok((updated, recipe.clone()))
}

#[cfg(test)]
mod tests {
    use super::available_deferred_recipe_choices;
    use crate::{
        AtomicEffect, CharacterAggregate, CharacterChoiceKind, CharacterOptionDefinition,
        ContentId, CreationCategoryDefinition, GameCommand, GameEngine, GameEvent, GameState,
        InventoryRules, LootRules, MagicRules, RulePredicate, RulesetCatalog,
        apply_events_with_magic_rules,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    #[test]
    fn deferred_choices_require_the_source_and_replay_only_the_selected_recipe() {
        let category = id("test.category.recipe");
        let option = id("test.option.tonic");
        let source = id("test.background.potioneer");
        let recipe = id("test.recipe.tonic");
        let mut catalog = RulesetCatalog::default();
        catalog
            .creation_categories
            .push(CreationCategoryDefinition {
                id: category.clone(),
                title: "Recipe".to_owned(),
                kind: CharacterChoiceKind::Custom,
                minimum: 1,
                maximum: 1,
                options: vec![option.clone()],
                prerequisites: vec![RulePredicate::HasOption(source.clone())],
                deferred_recipe_choice: true,
                creation_minimum: None,
                creation_maximum: None,
                deferred_feature_choice: false,
            });
        catalog.options.push(CharacterOptionDefinition {
            id: option.clone(),
            category: category.clone(),
            title: "Tonic".to_owned(),
            description: String::new(),
            details: Vec::new(),
            prerequisites: Vec::new(),
            effects: vec![AtomicEffect::LearnRecipe(recipe.clone())],
            features: Vec::new(),
            values: std::collections::BTreeMap::new(),
            metamagic: None,
        });
        let mut character = CharacterAggregate::new(id("test.rules"), "test".to_owned());
        assert!(available_deferred_recipe_choices(&character, &catalog).is_empty());
        let mut state = GameState::new(id("test.scene"));
        state.character = Some(character.clone());
        let command = GameCommand::ChooseDeferredRecipe {
            category: category.clone(),
            option: option.clone(),
        };
        let mut denied =
            GameEngine::new_with_ruleset(state.clone(), 1, InventoryRules::new(), catalog.clone());
        assert!(matches!(
            denied.dispatch(command.clone()).as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(denied.state().character, state.character);
        character
            .selections
            .insert(id("test.category.background"), vec![source]);
        state.character = Some(character);
        assert_eq!(
            available_deferred_recipe_choices(state.character.as_ref().unwrap(), &catalog),
            vec![(category.clone(), option.clone())]
        );
        let mut engine =
            GameEngine::new_with_ruleset(state.clone(), 1, InventoryRules::new(), catalog.clone());
        let events = engine.dispatch(command.clone());
        assert!(matches!(
            events.as_slice(),
            [GameEvent::CharacterRecipeChoiceSelected { .. }]
        ));
        assert!(engine.state().known_recipes.contains(&recipe));
        assert!(
            available_deferred_recipe_choices(engine.state().character.as_ref().unwrap(), &catalog)
                .is_empty()
        );
        assert!(matches!(
            engine.dispatch(command).as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        let mut replay = state.clone();
        apply_events_with_magic_rules(
            &mut replay,
            &events,
            &InventoryRules::new(),
            &LootRules::default(),
            &catalog,
            &MagicRules::default(),
        );
        assert_eq!(replay.character, engine.state().character);
        assert_eq!(replay.known_recipes, engine.state().known_recipes);
        let mut forged = state.clone();
        let bad = GameEvent::CharacterRecipeChoiceSelected {
            category,
            option,
            recipe: id("test.recipe.other"),
        };
        apply_events_with_magic_rules(
            &mut forged,
            &[bad],
            &InventoryRules::new(),
            &LootRules::default(),
            &catalog,
            &MagicRules::default(),
        );
        assert_eq!(forged.character, state.character);
        assert_eq!(forged.known_recipes, state.known_recipes);
    }
}
