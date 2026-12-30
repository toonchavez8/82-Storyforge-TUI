//! Validate dispels spell application snapshots.

mod combat_areas;

use super::super::super::{
    CombatTarget, GameState, RulesetCatalog, SpellCastSource, SpellDamageApplication, SpellEffect,
    SpellEffectApplication, apply_all_spell_dispels, apply_dispel_spell_effect,
    apply_tagged_spell_dispel_effect,
};
use combat_areas::apply_combat_area_dispel;

pub(super) fn apply(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
    _damage_application: SpellDamageApplication,
    cast_source: SpellCastSource<'_>,
) -> Result<(), String> {
    let cast_spell_level = cast_source.level;
    match (effect, application) {
        (
            SpellEffect::DispelSpell {
                automatic_spell_level,
                excludes_transfiguration,
                required_school,
                automatic_success_feature,
            },
            SpellEffectApplication::DispelResolved {
                target: actual_target,
                condition,
                source_spell,
                source_spell_level,
                cast_spell_level: actual_cast_spell_level,
                selection_roll,
                check,
                dc,
                dispelled,
                previous,
                current,
            },
        ) if target == *actual_target && cast_spell_level == *actual_cast_spell_level => {
            apply_dispel_spell_effect(
                state,
                ruleset_catalog,
                target,
                *automatic_spell_level,
                *excludes_transfiguration,
                required_school.as_deref(),
                automatic_success_feature.as_ref(),
                cast_spell_level,
                cast_source.into(),
                condition.as_ref(),
                source_spell.as_ref(),
                *source_spell_level,
                selection_roll.as_ref(),
                check.as_ref(),
                *dc,
                *dispelled,
                previous,
                current,
            )?;
        }
        (SpellEffect::DispelAllSpells, SpellEffectApplication::AllSpellsDispelled { attempts }) => {
            apply_all_spell_dispels(
                state,
                ruleset_catalog,
                target,
                cast_spell_level,
                cast_source.into(),
                attempts,
            )?;
        }
        (
            SpellEffect::DispelSpellsByConditionTag { tag },
            SpellEffectApplication::TaggedSpellsDispelled {
                target: actual_target,
                tag: actual_tag,
                removed_spells,
                previous,
                current,
            },
        ) if target == *actual_target && tag == actual_tag => {
            apply_tagged_spell_dispel_effect(
                state,
                ruleset_catalog,
                target,
                *tag,
                removed_spells,
                previous,
                current,
            )?;
        }
        (
            SpellEffect::DispelCombatAreasBySpellTag { tag },
            SpellEffectApplication::CombatAreasDispelled {
                target: actual_target,
                tag: actual_tag,
                previous,
                current,
            },
        ) if target == *actual_target && tag == actual_tag => {
            apply_combat_area_dispel(state, ruleset_catalog, target, *tag, previous, current)?;
        }
        _ => return Err("spell effect application does not match its typed effect".to_owned()),
    }
    Ok(())
}
