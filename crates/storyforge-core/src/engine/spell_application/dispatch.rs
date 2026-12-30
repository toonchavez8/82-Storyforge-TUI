//! Dispatch typed spell applications to their validation rules.

use super::super::{
    CombatTarget, GameState, RulesetCatalog, SpellCastSource, SpellDamageApplication, SpellEffect,
    SpellEffectApplication,
};

mod areas;
mod attacks;
mod conditions;
mod dispels;
mod hit_point_conditions;
mod hit_point_effects;
mod interruptions;
mod movement;
mod resources;
mod restoration;
mod saves;

pub(in crate::engine) fn apply_spell_effect_application(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
    half_damage: bool,
    cast_source: SpellCastSource<'_>,
) -> Result<(), String> {
    apply_spell_effect_application_with_damage_override(
        state,
        ruleset_catalog,
        target,
        effect,
        application,
        SpellDamageApplication {
            half_damage,
            damage_multiplier_override: None,
        },
        cast_source,
    )
}

#[expect(
    clippy::too_many_lines,
    reason = "the dispatcher routes each typed spell effect to its domain handler"
)]
pub(in crate::engine) fn apply_spell_effect_application_with_damage_override(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
    damage_application: SpellDamageApplication,
    cast_source: SpellCastSource<'_>,
) -> Result<(), String> {
    match effect {
        SpellEffect::RangedSpellAttack { .. }
        | SpellEffect::Damage { .. }
        | SpellEffect::CastingAbilityDamage { .. } => attacks::apply(
            state,
            ruleset_catalog,
            target,
            effect,
            application,
            damage_application,
            cast_source,
        ),
        SpellEffect::SavingThrow { .. } => saves::apply(
            state,
            ruleset_catalog,
            target,
            effect,
            application,
            damage_application,
            cast_source,
        ),
        SpellEffect::CreateCombatArea { .. }
        | SpellEffect::Area { .. }
        | SpellEffect::HitPointBudgetAreaCondition { .. } => areas::apply(
            state,
            ruleset_catalog,
            target,
            effect,
            application,
            damage_application,
            cast_source,
        ),
        SpellEffect::Stabilize
        | SpellEffect::Healing { .. }
        | SpellEffect::CastingAbilityHealing { .. } => restoration::apply(
            state,
            ruleset_catalog,
            target,
            effect,
            application,
            damage_application,
            cast_source,
        ),
        SpellEffect::ApplyCondition { .. }
        | SpellEffect::ConditionalConditionByTargetHitPoints { .. }
        | SpellEffect::ConditionalByTargetHitPoints { .. }
        | SpellEffect::KillTarget
        | SpellEffect::RemoveCondition { .. }
        | SpellEffect::ApplyTemporaryExhaustionCondition { .. }
        | SpellEffect::AddExhaustion { .. }
        | SpellEffect::RemoveOneCondition { .. } => conditions::apply(
            state,
            ruleset_catalog,
            target,
            effect,
            application,
            damage_application,
            cast_source,
        ),
        SpellEffect::DispelSpell { .. }
        | SpellEffect::DispelAllSpells
        | SpellEffect::DispelSpellsByConditionTag { .. }
        | SpellEffect::DispelCombatAreasBySpellTag { .. } => dispels::apply(
            state,
            ruleset_catalog,
            target,
            effect,
            application,
            damage_application,
            cast_source,
        ),
        SpellEffect::Knockback { .. }
        | SpellEffect::PullTogether { .. }
        | SpellEffect::DropHeldObject { .. }
        | SpellEffect::ProtectHeldObjectAgainstDisarm { .. } => movement::apply(
            state,
            ruleset_catalog,
            target,
            effect,
            application,
            damage_application,
            cast_source,
        ),
        SpellEffect::InterruptHostileSpell { .. } => interruptions::apply(
            state,
            ruleset_catalog,
            target,
            effect,
            application,
            damage_application,
            cast_source,
        ),
        SpellEffect::RestoreResource { .. } | SpellEffect::SceneFlag { .. } => resources::apply(
            state,
            ruleset_catalog,
            target,
            effect,
            application,
            damage_application,
            cast_source,
        ),
        _ => Err("spell effect application does not match its typed effect".to_owned()),
    }
}
