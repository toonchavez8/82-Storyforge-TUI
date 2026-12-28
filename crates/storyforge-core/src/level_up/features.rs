//! Validate and apply feature, metamagic, and resource grants.

use super::{
    BTreeSet, CharacterAggregate, CharacterChoiceKind, CharacterResource, ClassMagicProfile,
    ContentId, LevelUpChoiceGrant, RulesetCatalog, apply_option, derive_character,
};

mod replacement;

use replacement::apply_feature_choice_replacement;

pub(super) fn validate_feature_choice_selection(
    character: &CharacterAggregate,
    class_id: &ContentId,
    current_level: u8,
    grants: &[LevelUpChoiceGrant],
    selections: &std::collections::BTreeMap<ContentId, Vec<ContentId>>,
    ruleset: &RulesetCatalog,
) -> Result<(), String> {
    let mut categories = BTreeSet::new();
    let mut simulated = character.clone();
    if let Some(class) = simulated
        .classes
        .iter_mut()
        .find(|class| &class.class_id == class_id)
    {
        class.level = current_level;
    } else {
        let class = ruleset
            .classes
            .iter()
            .find(|class| &class.id == class_id)
            .ok_or_else(|| format!("class `{class_id}` is missing"))?;
        simulated.classes.push(crate::ClassLevel {
            class_id: class_id.clone(),
            level: current_level,
            hit_die: class.hit_die,
        });
    }
    for grant in grants {
        if !categories.insert(&grant.category) {
            return Err(format!(
                "level-up repeats feature-choice category `{}`",
                grant.category
            ));
        }
        if grant.minimum > grant.maximum || grant.maximum == 0 {
            return Err(format!(
                "level-up has an invalid feature-choice range for `{}`",
                grant.category
            ));
        }
        if grant
            .spell_level
            .is_some_and(|level| !(1..=9).contains(&level))
        {
            return Err(format!(
                "level-up has an invalid spell level for feature-choice category `{}`",
                grant.category
            ));
        }
    }
    if let Some(category) = selections
        .keys()
        .find(|category| !categories.contains(category))
    {
        return Err(format!(
            "level-up supplied undeclared feature-choice category `{category}`"
        ));
    }

    for grant in grants {
        let selected = selections
            .get(&grant.category)
            .map_or(&[][..], Vec::as_slice);
        validate_and_apply_feature_choice_grant(&mut simulated, grant, selected, ruleset)?;
    }
    Ok(())
}

pub(super) fn validate_and_apply_feature_choice_grant(
    simulated: &mut CharacterAggregate,
    grant: &LevelUpChoiceGrant,
    selected: &[ContentId],
    ruleset: &RulesetCatalog,
) -> Result<(), String> {
    apply_feature_choice_replacement(simulated, grant, selected, ruleset)?;
    let active = grant
        .prerequisites
        .iter()
        .all(|prerequisite| simulated.satisfies(prerequisite));
    if !active {
        if selected.is_empty() {
            return Ok(());
        }
        return Err(format!(
            "feature-choice category `{}` has unmet prerequisites",
            grant.category
        ));
    }
    let minimum = grant
        .required_when
        .as_ref()
        .filter(|required_when| !simulated.satisfies(required_when))
        .map_or(grant.minimum, |_| 0);
    let category = ruleset
        .creation_categories
        .iter()
        .find(|category| category.id == grant.category)
        .ok_or_else(|| format!("feature-choice category `{}` is missing", grant.category))?;
    if category.kind == CharacterChoiceKind::Metamagic {
        return Err(format!(
            "Metamagic category `{}` must use the class Metamagic progression",
            category.id
        ));
    }
    if grant.spell_level.is_some() && category.kind != CharacterChoiceKind::Spell {
        return Err(format!(
            "spell-choice category `{}` must have kind Spell",
            category.id
        ));
    }
    let available = category.options.iter().collect::<BTreeSet<_>>();
    let known = simulated
        .selections
        .get(&grant.category)
        .cloned()
        .unwrap_or_default();
    let mut unique_known = BTreeSet::new();
    for option_id in &known {
        if !unique_known.insert(option_id) || !available.contains(&option_id) {
            return Err(format!(
                "known feature choice `{option_id}` is duplicated or unavailable from `{}`",
                grant.category
            ));
        }
    }

    if selected.len() < usize::from(minimum) || selected.len() > usize::from(grant.maximum) {
        return Err(format!(
            "level-up requires {} to {} choice(s) from `{}`",
            minimum, grant.maximum, grant.category
        ));
    }
    let mut unique_selected = BTreeSet::new();
    for option_id in selected {
        if !unique_selected.insert(option_id) {
            return Err(format!(
                "feature choice `{option_id}` was selected more than once"
            ));
        }
        if known.contains(option_id) {
            return Err(format!("feature choice `{option_id}` is already selected"));
        }
        let Some(option) = ruleset
            .options
            .iter()
            .find(|option| option.id == *option_id && option.category == grant.category)
        else {
            return Err(format!(
                "feature choice `{option_id}` is not available from `{}`",
                grant.category
            ));
        };
        if let Some(spell_level) = grant.spell_level {
            if !simulated.spellcasting.known_spells.contains(option_id) {
                return Err(format!("spell choice `{option_id}` is not a known spell"));
            }
            if !ruleset
                .spells
                .iter()
                .any(|spell| spell.id == *option_id && spell.level == spell_level)
            {
                return Err(format!(
                    "spell choice `{option_id}` must be a level-{spell_level} spell"
                ));
            }
        }
        apply_option(simulated, option, ruleset).map_err(|error| error.to_string())?;
    }
    if usize::from(grant.maximum) > available.len() {
        return Err(format!(
            "feature-choice category `{}` has fewer options than its progression grant",
            grant.category
        ));
    }
    Ok(())
}

pub(super) fn apply_level_up_feature_choices(
    character: &mut CharacterAggregate,
    grants: &[LevelUpChoiceGrant],
    selections: &std::collections::BTreeMap<ContentId, Vec<ContentId>>,
    ruleset: &RulesetCatalog,
) -> Result<(), String> {
    for grant in grants {
        let selected = selections
            .get(&grant.category)
            .map_or(&[][..], Vec::as_slice);
        apply_feature_choice_replacement(character, grant, selected, ruleset)?;
        for option_id in selected {
            let option = ruleset
                .options
                .iter()
                .find(|option| option.id == *option_id && option.category == grant.category)
                .ok_or_else(|| {
                    format!(
                        "feature choice `{option_id}` is not available from `{}`",
                        grant.category
                    )
                })?;
            apply_option(character, option, ruleset).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

pub(super) fn validate_metamagic_selection(
    character: &CharacterAggregate,
    profile: &ClassMagicProfile,
    ruleset: &RulesetCatalog,
    previous_count: u8,
    current_count: u8,
    selections: &[ContentId],
) -> Result<(), String> {
    let new_count = current_count
        .checked_sub(previous_count)
        .ok_or_else(|| "Metamagic progression cannot decrease".to_owned())?;
    if selections.len() != usize::from(new_count) {
        return Err(format!(
            "this level requires {new_count} new Metamagic option(s)"
        ));
    }

    let Some(category_id) = &profile.metamagic_category else {
        if previous_count == 0 && current_count == 0 {
            return Ok(());
        }
        return Err(format!(
            "class `{}` has Metamagic progression but no selectable option category",
            profile.class_id
        ));
    };
    let category = ruleset
        .creation_categories
        .iter()
        .find(|category| &category.id == category_id)
        .ok_or_else(|| format!("Metamagic category `{category_id}` is missing"))?;
    if category.kind != CharacterChoiceKind::Metamagic {
        return Err(format!(
            "category `{category_id}` is not a Metamagic option category"
        ));
    }

    let known = character
        .selections
        .get(category_id)
        .map_or(&[][..], Vec::as_slice);
    if known.len() != usize::from(previous_count) {
        return Err(format!(
            "known Metamagic option count does not match class `{}` level {}",
            profile.class_id,
            character
                .classes
                .iter()
                .find(|class| class.class_id == profile.class_id)
                .map_or(0, |class| class.level)
        ));
    }
    let mut unique_known = BTreeSet::new();
    for option_id in known {
        if !unique_known.insert(option_id) {
            return Err(format!(
                "Metamagic option `{option_id}` appears more than once"
            ));
        }
        if !category.options.contains(option_id)
            || !ruleset
                .options
                .iter()
                .any(|option| &option.id == option_id && &option.category == category_id)
        {
            return Err(format!(
                "known Metamagic option `{option_id}` is not in category `{category_id}`"
            ));
        }
    }

    let mut unique_new = BTreeSet::new();
    for option_id in selections {
        if !unique_new.insert(option_id) {
            return Err(format!("Metamagic option `{option_id}` was selected twice"));
        }
        if known.contains(option_id) {
            return Err(format!("Metamagic option `{option_id}` is already known"));
        }
        if !category.options.contains(option_id)
            || !ruleset
                .options
                .iter()
                .any(|option| &option.id == option_id && &option.category == category_id)
        {
            return Err(format!(
                "Metamagic option `{option_id}` is not available from category `{category_id}`"
            ));
        }
    }
    Ok(())
}

pub(super) fn apply_level_up_resources(
    previous: &CharacterAggregate,
    next: &mut CharacterAggregate,
    ruleset: &RulesetCatalog,
) -> Result<(), String> {
    let previous_derived =
        derive_character(previous, ruleset).map_err(|error| error.to_string())?;
    let next_derived = derive_character(next, ruleset).map_err(|error| error.to_string())?;

    for definition in &ruleset.resources {
        let Some(previous_resource) = previous_derived.resources.get(&definition.id) else {
            continue;
        };
        let Some(next_resource) = next_derived.resources.get(&definition.id) else {
            continue;
        };
        let spent = previous_resource
            .maximum
            .saturating_sub(previous_resource.current);
        let current = next_resource
            .maximum
            .saturating_sub(spent)
            .clamp(0, next_resource.maximum);
        if previous_resource.maximum != next_resource.maximum
            || previous.resources.contains_key(&definition.id)
        {
            next.resources.insert(
                definition.id.clone(),
                CharacterResource {
                    current,
                    maximum: next_resource.maximum,
                },
            );
        }
    }
    Ok(())
}
