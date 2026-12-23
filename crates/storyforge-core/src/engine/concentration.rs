//! Determine concentration saving-throw requirements.

use super::{
    CombatTarget, ConcentrationSaveRule, GameState, RulesetCatalog, active_sustaining_spell,
    combat_conditions, combat_save_roll_mode, combine_roll_modes, target_saving_throw_state,
};

pub(super) fn concentration_save_rule<'a>(
    state: &'a GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    damage: i32,
    remaining_hp: i32,
) -> Result<Option<ConcentrationSaveRule<'a>>, String> {
    if target != CombatTarget::Player || damage <= 0 || remaining_hp <= 0 {
        return Ok(None);
    }
    let Some(spell) = active_sustaining_spell(state, ruleset) else {
        return Ok(None);
    };
    let ability =
        crate::ContentId::new("core.ability.constitution").map_err(|error| error.to_string())?;
    let (modifier, auto_failed) =
        target_saving_throw_state(state, ruleset, CombatTarget::Player, &ability)?;
    let mode = combat_save_roll_mode(state, combat_conditions(state), ruleset, target, &ability);
    let mode = if target == CombatTarget::Player
        && state.character.as_ref().is_some_and(|character| {
            character.features.iter().any(|feature_id| {
                ruleset
                    .features
                    .iter()
                    .find(|feature| &feature.id == feature_id)
                    .is_some_and(|feature| {
                        feature
                            .effects
                            .contains(&crate::AtomicEffect::GrantConcentrationSaveAdvantage)
                    })
            })
        }) {
        combine_roll_modes(mode, crate::RollMode::Advantage)
    } else {
        mode
    };
    Ok(Some(ConcentrationSaveRule {
        spell,
        modifier,
        auto_failed,
        mode,
        dc: (damage / 2).max(10),
    }))
}
