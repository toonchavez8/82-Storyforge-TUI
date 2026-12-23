//! Validate resource and scene flag spell applications.

use super::super::super::{
    CombatTarget, GameState, RulesetCatalog, SpellCastSource, SpellDamageApplication, SpellEffect,
    SpellEffectApplication, apply_resource_spell_effect, apply_scene_flag_spell_effect,
};

pub(super) fn apply(
    state: &mut GameState,
    _ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
    _damage_application: SpellDamageApplication,
    _cast_source: SpellCastSource<'_>,
) -> Result<(), String> {
    match (effect, application) {
        (
            SpellEffect::RestoreResource { resource, amount },
            SpellEffectApplication::ResourceRestored {
                resource: actual_resource,
                previous,
                current,
            },
        ) if target == CombatTarget::Player && resource == actual_resource => {
            apply_resource_spell_effect(state, resource, *amount, *previous, *current)?;
        }
        (
            SpellEffect::SceneFlag { key, value, add },
            SpellEffectApplication::SceneFlagChanged {
                key: actual_key,
                previous,
                current,
            },
        ) if key == actual_key => {
            apply_scene_flag_spell_effect(state, key, *value, *add, *previous, *current)?;
        }
        _ => return Err("spell effect application does not match its typed effect".to_owned()),
    }
    Ok(())
}
