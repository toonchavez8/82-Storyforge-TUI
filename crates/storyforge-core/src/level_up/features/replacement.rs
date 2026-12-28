//! Reversible feature-choice replacement during class progression.

use super::{CharacterAggregate, ContentId, LevelUpChoiceGrant, RulesetCatalog};
use crate::AtomicEffect;

/// Removes a previous choice only for explicitly replaceable, reversible
/// feature options. The old option remains in the event's pre-state so replay
/// can recompute the same replacement from its recorded new choice.
pub(super) fn apply_feature_choice_replacement(
    character: &mut CharacterAggregate,
    grant: &LevelUpChoiceGrant,
    selected: &[ContentId],
    ruleset: &RulesetCatalog,
) -> Result<(), String> {
    if !grant.replace_existing || selected.is_empty() {
        return Ok(());
    }
    if grant.minimum != 0 || grant.maximum != 1 || selected.len() != 1 {
        return Err(format!(
            "replacement grant for `{}` must allow one optional choice",
            grant.category
        ));
    }
    let existing = character
        .selections
        .get(&grant.category)
        .map_or(&[][..], Vec::as_slice);
    let [previous_id] = existing else {
        return Err(format!(
            "replacement grant for `{}` requires exactly one existing choice",
            grant.category
        ));
    };
    if selected[0] == *previous_id {
        return Err(format!(
            "replacement choice `{previous_id}` must differ from the existing choice"
        ));
    }
    let previous = ruleset
        .options
        .iter()
        .find(|option| option.id == *previous_id && option.category == grant.category)
        .ok_or_else(|| {
            format!(
                "existing choice `{previous_id}` is missing from `{}`",
                grant.category
            )
        })?;
    if !previous.effects.is_empty() || !previous.values.is_empty() || previous.features.is_empty() {
        return Err(format!(
            "existing choice `{previous_id}` has grants that cannot be safely replaced"
        ));
    }
    for feature_id in &previous.features {
        let feature = ruleset
            .features
            .iter()
            .find(|feature| feature.id == *feature_id)
            .ok_or_else(|| format!("existing choice feature `{feature_id}` is missing"))?;
        if !feature
            .effects
            .iter()
            .all(is_reversible_fighting_style_effect)
        {
            return Err(format!(
                "existing choice feature `{feature_id}` has effects that cannot be safely replaced"
            ));
        }
        if feature_has_another_source(character, &grant.category, previous_id, feature_id, ruleset)
        {
            if let Some(sources) = character.provenance.get_mut(feature_id.as_str()) {
                sources.retain(|source| source != previous_id);
            }
        } else {
            character.features.remove(feature_id);
            character.provenance.remove(feature_id.as_str());
        }
    }
    let previous_id = previous_id.clone();
    character.selections.remove(&grant.category);
    character.provenance.remove(previous_id.as_str());
    Ok(())
}

/// Fighting Style effects are derived from active features at use time, so
/// removing the old feature fully removes its behavior without reversing
/// stored ability, proficiency, resource, or inventory grants.
fn is_reversible_fighting_style_effect(effect: &AtomicEffect) -> bool {
    matches!(
        effect,
        AtomicEffect::ArmorClassBonusWhileEquipped { .. }
            | AtomicEffect::WeaponDamageBonusWhileEquipped { .. }
            | AtomicEffect::WeaponDamageBonusWhileSoleWeaponEquipped { .. }
            | AtomicEffect::OffhandWeaponAbilityModifier
            | AtomicEffect::WeaponAttackBonusWhileEquipped { .. }
            | AtomicEffect::RerollLowWeaponDamageDiceWhileEquipped { .. }
            | AtomicEffect::MinimumWeaponDamageDieWhileEquipped { .. }
    )
}

/// Keeps a feature active when another selection, class grant, or feature
/// still supplies it after the replaceable option is removed.
fn feature_has_another_source(
    character: &CharacterAggregate,
    replacing_category: &ContentId,
    replacing_option: &ContentId,
    feature_id: &ContentId,
    ruleset: &RulesetCatalog,
) -> bool {
    if character
        .provenance
        .get(feature_id.as_str())
        .is_some_and(|sources| {
            sources
                .iter()
                .any(|source| source != feature_id && source != replacing_option)
        })
    {
        return true;
    }
    if character
        .selections
        .iter()
        .filter(|(category, _)| *category != replacing_category)
        .flat_map(|(_, option_ids)| option_ids)
        .filter_map(|option_id| {
            ruleset
                .options
                .iter()
                .find(|option| option.id == *option_id)
        })
        .any(|option| {
            option.features.contains(feature_id)
                || option.effects.iter().any(|effect| {
                    matches!(effect, AtomicEffect::GrantFeature(granted) if granted == feature_id)
                })
        })
    {
        return true;
    }
    character.features.iter().any(|active_id| {
        active_id != feature_id
            && ruleset
                .features
                .iter()
                .find(|feature| feature.id == *active_id)
                .is_some_and(|feature| {
                    feature.effects.iter().any(|effect| {
                        matches!(effect, AtomicEffect::GrantFeature(granted) if granted == feature_id)
                    })
                })
    })
}
