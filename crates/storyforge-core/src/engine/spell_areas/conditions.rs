//! Removes area-disallowed conditions and checks ongoing flame coverage.

use super::super::{CombatTarget, RulesetCatalog, condition_has_tag};
/// Returns conditions removed when a persistent area is created. Darkness
/// removes eligible light sources, while Aguamenti removes exposed flames
/// whose combatants occupy the forward duel-axis cone.
pub(in crate::engine) fn conditions_removed_by_area(
    combat: &crate::CombatState,
    ruleset_catalog: &RulesetCatalog,
    area: &crate::CombatArea,
    maximum_spell_level: Option<u8>,
) -> Vec<crate::CombatCondition> {
    let mut removed = exposed_flame_conditions_in_area(combat, ruleset_catalog, area);
    let Some(maximum_spell_level) = maximum_spell_level else {
        return removed;
    };

    let mut light_sources = Vec::new();
    for active in &combat.conditions {
        if active.rounds_remaining == 0
            || active
                .source_spell_level
                .is_none_or(|level| level > maximum_spell_level)
        {
            continue;
        }
        let Some(light_extent_feet) =
            condition_light_extent_feet(ruleset_catalog, &active.condition)
        else {
            continue;
        };
        let (Some(source_spell), Some(position)) = (
            active.source_spell.as_ref(),
            combat.combatant_position_feet(active.target),
        ) else {
            continue;
        };
        let overlap_distance =
            u32::from(area.radius_feet).saturating_add(u32::from(light_extent_feet));
        if position.abs_diff(area.center_feet_from_player) > overlap_distance {
            continue;
        }

        let source = (active.target, source_spell.clone());
        if !light_sources.contains(&source) {
            light_sources.push(source);
        }
    }

    for active in &combat.conditions {
        // A spell may own multiple conditions on one target. Remove that
        // target-local spell bundle together, preserving persistent forms.
        let persistent_form = condition_has_tag(
            ruleset_catalog,
            &active.condition,
            crate::ConditionTag::PersistentForm,
        );
        let source_is_inside = active
            .source_spell
            .as_ref()
            .is_some_and(|spell| light_sources.contains(&(active.target, spell.clone())));
        if !persistent_form && source_is_inside && !removed.contains(active) {
            removed.push(active.clone());
        }
    }
    removed
}

/// Returns exposed flame conditions inside one active Aguamenti cone.
pub(in crate::engine) fn exposed_flame_conditions_in_area(
    combat: &crate::CombatState,
    ruleset_catalog: &RulesetCatalog,
    area: &crate::CombatArea,
) -> Vec<crate::CombatCondition> {
    if area.kind != crate::CombatAreaKind::FlameDousingCone {
        return Vec::new();
    }

    combat
        .conditions
        .iter()
        .filter(|active| {
            active.rounds_remaining > 0
                && condition_has_tag(
                    ruleset_catalog,
                    &active.condition,
                    crate::ConditionTag::ExposedFlame,
                )
                && combat
                    .combatant_position_feet(active.target)
                    .is_some_and(|position| area.contains_axis_position(position))
        })
        .cloned()
        .collect()
}

/// Returns active exposed flames currently covered by dedicated Aguamenti areas.
pub(in crate::engine) fn exposed_flame_conditions_in_dousing_areas(
    combat: &crate::CombatState,
    ruleset_catalog: &RulesetCatalog,
) -> Vec<crate::CombatCondition> {
    let mut removed = Vec::new();
    for area in combat.areas.iter().filter(|area| {
        area.rounds_remaining > 0 && area.kind == crate::CombatAreaKind::FlameDousingCone
    }) {
        for condition in exposed_flame_conditions_in_area(combat, ruleset_catalog, area) {
            if !removed.contains(&condition) {
                removed.push(condition);
            }
        }
    }
    removed
}

/// Whether a target carrying the named condition is in an active water cone.
pub(in crate::engine) fn condition_is_inside_dousing_area(
    combat: &crate::CombatState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    condition: &crate::ContentId,
) -> bool {
    condition_has_tag(
        ruleset_catalog,
        condition,
        crate::ConditionTag::ExposedFlame,
    ) && combat
        .combatant_position_feet(target)
        .is_some_and(|position| {
            combat.areas.iter().any(|area| {
                area.kind == crate::CombatAreaKind::FlameDousingCone
                    && area.rounds_remaining > 0
                    && area.contains_axis_position(position)
            })
        })
}

fn condition_light_extent_feet(
    ruleset_catalog: &RulesetCatalog,
    condition: &crate::ContentId,
) -> Option<u16> {
    ruleset_catalog
        .conditions
        .iter()
        .find(|definition| definition.id == *condition)
        .and_then(|definition| {
            definition
                .tags
                .iter()
                .filter_map(|tag| match tag {
                    crate::ConditionTag::EmitsLight {
                        bright_cone_feet,
                        dim_extension_feet,
                    } => Some(bright_cone_feet.saturating_add(*dim_extension_feet)),
                    crate::ConditionTag::EmitsLightRadius {
                        bright_radius_feet,
                        dim_extension_feet,
                    } => Some(bright_radius_feet.saturating_add(*dim_extension_feet)),
                    _ => None,
                })
                .max()
        })
}
