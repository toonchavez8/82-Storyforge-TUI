//! Collect and apply source-defined ability adjustments.

use super::CharacterAggregate;
use crate::{AbilityAdjustmentGrant, AtomicEffect, CharacterError, ContentId, RulesetCatalog};
use std::collections::BTreeMap;
use std::collections::BTreeSet;

/// Resolves every flexible ability-increase grant produced by selected pack
/// options and their features.
#[must_use]
pub fn ability_adjustment_grants(
    selections: &BTreeMap<ContentId, Vec<ContentId>>,
    catalog: &RulesetCatalog,
) -> Vec<AbilityAdjustmentGrant> {
    let mut grants = Vec::new();
    let mut visited_features = BTreeSet::new();
    for option_id in selections.values().flatten() {
        let Some(option) = catalog
            .options
            .iter()
            .find(|option| &option.id == option_id)
        else {
            continue;
        };
        collect_ability_adjustment_effects(
            option_id,
            &option.effects,
            catalog,
            &mut visited_features,
            &mut grants,
        );
        for feature in &option.features {
            collect_ability_adjustment_feature(
                option_id,
                feature,
                catalog,
                &mut visited_features,
                &mut grants,
            );
        }
    }
    grants
}

fn collect_ability_adjustment_feature(
    source: &ContentId,
    feature_id: &ContentId,
    catalog: &RulesetCatalog,
    visited_features: &mut BTreeSet<ContentId>,
    grants: &mut Vec<AbilityAdjustmentGrant>,
) {
    if !visited_features.insert(feature_id.clone()) {
        return;
    }
    let Some(feature) = catalog
        .features
        .iter()
        .find(|feature| &feature.id == feature_id)
    else {
        return;
    };
    collect_ability_adjustment_effects(source, &feature.effects, catalog, visited_features, grants);
}

fn collect_ability_adjustment_effects(
    source: &ContentId,
    effects: &[AtomicEffect],
    catalog: &RulesetCatalog,
    visited_features: &mut BTreeSet<ContentId>,
    grants: &mut Vec<AbilityAdjustmentGrant>,
) {
    for effect in effects {
        match effect {
            AtomicEffect::GrantAbilityChoice {
                amount,
                count,
                maximum,
                allowed_abilities,
            } => grants.push(AbilityAdjustmentGrant {
                source: source.clone(),
                amount: *amount,
                count: *count,
                maximum: *maximum,
                allowed_abilities: allowed_abilities.clone(),
            }),
            AtomicEffect::GrantFeature(feature) => collect_ability_adjustment_feature(
                source,
                feature,
                catalog,
                visited_features,
                grants,
            ),
            _ => {}
        }
    }
}

pub(super) fn apply_ability_adjustments(
    aggregate: &mut CharacterAggregate,
    selections: &BTreeMap<ContentId, Vec<ContentId>>,
    catalog: &RulesetCatalog,
) -> Result<(), CharacterError> {
    let grants = ability_adjustment_grants(&aggregate.selections, catalog);
    let known_sources = grants
        .iter()
        .map(|grant| grant.source.clone())
        .collect::<BTreeSet<_>>();
    if let Some(source) = selections
        .keys()
        .find(|source| !known_sources.contains(*source))
    {
        return Err(CharacterError::MissingRuleReference(source.clone()));
    }
    for grant in grants {
        let selected = selections.get(&grant.source).cloned().unwrap_or_default();
        if selected.len() != usize::from(grant.count) {
            return Err(CharacterError::InvalidAbilityAdjustmentCount {
                grant_source: grant.source,
                actual: selected.len(),
                expected: grant.count,
            });
        }
        for ability_id in selected {
            if !grant.allowed_abilities.is_empty() && !grant.allowed_abilities.contains(&ability_id)
            {
                return Err(CharacterError::DisallowedAbilityAdjustment {
                    grant_source: grant.source,
                    ability: ability_id,
                });
            }
            let ability = catalog
                .abilities
                .iter()
                .find(|ability| ability.id == ability_id)
                .ok_or_else(|| CharacterError::UnknownAbilityAdjustment(ability_id.clone()))?;
            let score = aggregate.abilities.entry(ability_id.clone()).or_default();
            *score = score
                .checked_add(grant.amount)
                .ok_or(CharacterError::FormulaOverflow)?;
            let maximum = grant.maximum.unwrap_or(ability.maximum);
            *score = (*score).min(maximum);
            aggregate
                .provenance
                .entry(ability_id.as_str().to_owned())
                .or_default()
                .push(grant.source.clone());
        }
    }
    Ok(())
}
