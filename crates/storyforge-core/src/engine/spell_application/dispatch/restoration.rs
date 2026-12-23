//! Validate restoration spell application snapshots.

use super::super::super::{
    CombatTarget, GameState, RulesetCatalog, SpellCastSource, SpellDamageApplication, SpellEffect,
    SpellEffectApplication, apply_healing_spell_effect, validate_stabilize_target,
};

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
            SpellEffect::Stabilize,
            SpellEffectApplication::Stabilized {
                target: actual_target,
            },
        ) if target == CombatTarget::Enemy && target == *actual_target => {
            validate_stabilize_target(state, ruleset_catalog, target)?;
            let combat = state
                .combat
                .as_mut()
                .ok_or_else(|| "stabilization requires an active duel".to_owned())?;
            combat.set_life_state(target, crate::CombatLifeState::Stable);
        }
        (
            SpellEffect::Healing { .. } | SpellEffect::CastingAbilityHealing { .. },
            SpellEffectApplication::Healing { .. },
        ) => {
            apply_healing_spell_effect(
                state,
                ruleset_catalog,
                target,
                effect,
                application,
                cast_spell_level,
            )?;
        }
        _ => return Err("spell effect application does not match its typed effect".to_owned()),
    }
    Ok(())
}
