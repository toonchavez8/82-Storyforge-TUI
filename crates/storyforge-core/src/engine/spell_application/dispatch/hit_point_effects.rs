//! Replay validation for non-condition effects selected by target hit points.

use super::super::super::{
    CombatTarget, GameState, RulesetCatalog, SpellCastSource, SpellDamageApplication, SpellEffect,
    SpellEffectApplication, apply_spell_effect_application_with_damage_override,
    set_target_hit_points, target_hit_points,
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
    match (effect, application) {
        (
            SpellEffect::ConditionalByTargetHitPoints {
                target_hit_points_at_most,
                at_or_below,
                above,
            },
            SpellEffectApplication::ConditionalByTargetHitPoints {
                target: actual_target,
                target_hit_points: recorded_hit_points,
                threshold,
                at_or_below: recorded_branch,
                application: inner_application,
            },
        ) if target == *actual_target && threshold == target_hit_points_at_most => {
            let (current_hit_points, _) = target_hit_points(state, ruleset_catalog, target)?;
            let selected_at_or_below = current_hit_points <= i32::from(*target_hit_points_at_most);
            if current_hit_points != *recorded_hit_points
                || selected_at_or_below != *recorded_branch
            {
                return Err(
                    "hit-point effect snapshot does not match the target's current HP".to_owned(),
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
        (
            SpellEffect::KillTarget,
            SpellEffectApplication::TargetKilled {
                target: actual_target,
                previous_hit_points,
            },
        ) if target == *actual_target => {
            if target != CombatTarget::Enemy {
                return Err("instant-death replay requires the primary duel opponent".to_owned());
            }
            let (current_hit_points, _) = target_hit_points(state, ruleset_catalog, target)?;
            if current_hit_points != *previous_hit_points || current_hit_points <= 0 {
                return Err("instant-death snapshot does not match a living target".to_owned());
            }
            set_target_hit_points(state, target, 0)
        }
        _ => Err("hit-point effect application does not match its typed effect".to_owned()),
    }
}
