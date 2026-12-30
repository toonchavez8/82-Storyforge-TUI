//! Validate and apply condition branches selected by current target hit points.

use super::super::super::{
    CombatTarget, GameState, RulesetCatalog, SpellCastSource, SpellDamageApplication, SpellEffect,
    SpellEffectApplication, apply_spell_effect_application_with_damage_override, target_hit_points,
};

pub(super) fn apply(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
    damage_application: SpellDamageApplication,
    cast_source: SpellCastSource<'_>,
) -> Result<(), String> {
    let (
        SpellEffect::ConditionalConditionByTargetHitPoints {
            target_hit_points_at_most,
            at_or_below,
            above,
        },
        SpellEffectApplication::ConditionalConditionByTargetHitPoints {
            target: actual_target,
            target_hit_points: actual_hit_points,
            threshold,
            at_or_below: actual_at_or_below,
            application: inner_application,
        },
    ) = (effect, application)
    else {
        return Err("hit-point condition application does not match its typed effect".to_owned());
    };

    if target != *actual_target || threshold != target_hit_points_at_most {
        return Err("hit-point condition snapshot has a different target or threshold".to_owned());
    }

    let (current_hit_points, _) = target_hit_points(state, ruleset_catalog, target)?;
    let selected_at_or_below = current_hit_points <= i32::from(*target_hit_points_at_most);
    if current_hit_points != *actual_hit_points || selected_at_or_below != *actual_at_or_below {
        return Err(
            "hit-point condition snapshot does not match the target's current HP".to_owned(),
        );
    }

    let selected_effect = if selected_at_or_below {
        at_or_below.as_ref()
    } else {
        above.as_ref()
    };
    apply_spell_effect_application_with_damage_override(
        state,
        ruleset_catalog,
        target,
        selected_effect,
        inner_application,
        damage_application,
        cast_source,
    )
}
