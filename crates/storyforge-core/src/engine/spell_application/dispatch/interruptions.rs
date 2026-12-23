//! Validate hostile spell interruptions.

use super::super::super::{
    CombatTarget, GameState, RulesetCatalog, SpellCastSource, SpellDamageApplication, SpellEffect,
    SpellEffectApplication, apply_hostile_spell_interruption_application,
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
    match (effect, application) {
        (
            SpellEffect::InterruptHostileSpell { .. },
            SpellEffectApplication::HostileSpellInterruption { .. },
        ) => apply_hostile_spell_interruption_application(
            state,
            ruleset_catalog,
            target,
            effect,
            application,
            cast_source,
        ),
        _ => Err("spell effect application does not match its typed effect".to_owned()),
    }
}
