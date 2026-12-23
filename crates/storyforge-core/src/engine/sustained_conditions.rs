//! Reconcile sustained spells and temporary exhaustion.

use super::{
    CombatState, CombatTarget, GameState, RulesetCatalog, active_dedications,
    condition_concentration_slot_level, is_concentration_spell, is_dedicated_spell,
    is_sustaining_spell,
};

pub(super) fn clear_sustaining_effects(combat: &mut CombatState, ruleset: &RulesetCatalog) {
    combat.conditions.retain(|condition| {
        condition.source_spell.as_ref().is_none_or(|spell| {
            !is_sustaining_spell(
                ruleset,
                spell,
                condition_concentration_slot_level(condition),
            )
        })
    });
    combat.areas.retain(|area| {
        !area.requires_concentration && !is_dedicated_spell(ruleset, &area.source_spell)
    });
    reconcile_temporary_exhaustion(combat);
    combat.dedication_upkeep_due = false;
}

pub(super) fn reconcile_temporary_exhaustion(combat: &mut CombatState) {
    let Some(temporary) = combat.temporary_exhaustion.as_ref() else {
        return;
    };
    if combat.conditions.iter().any(|active| {
        active.target == CombatTarget::Enemy && active.condition == temporary.condition
    }) {
        return;
    }
    let exhaustion_floor = temporary.baseline_levels.max(temporary.imposed_levels);
    let gained_levels = combat
        .enemy_exhaustion_levels
        .saturating_sub(exhaustion_floor);
    combat.enemy_exhaustion_levels = temporary
        .baseline_levels
        .saturating_add(gained_levels)
        .min(5);
    combat.temporary_exhaustion = None;
}

pub(super) fn break_sustaining_effects_on_cast(
    state: &mut GameState,
    ruleset: &RulesetCatalog,
    spell: &crate::ContentId,
    slot_level: Option<u8>,
) {
    let ends_concentration = is_concentration_spell(ruleset, spell, slot_level);
    if let Some(combat) = state.combat.as_mut() {
        combat.conditions.retain(|condition| {
            condition.source_spell.as_ref().is_none_or(|source| {
                !(is_dedicated_spell(ruleset, source)
                    || ends_concentration
                        && is_concentration_spell(
                            ruleset,
                            source,
                            condition_concentration_slot_level(condition),
                        ))
            })
        });
        combat.areas.retain(|area| {
            !(is_dedicated_spell(ruleset, &area.source_spell)
                || ends_concentration && area.requires_concentration)
        });
        reconcile_temporary_exhaustion(combat);
        let has_dedications = !active_dedications(combat, ruleset).is_empty();
        combat.dedication_upkeep_due &= has_dedications;
    }
}
