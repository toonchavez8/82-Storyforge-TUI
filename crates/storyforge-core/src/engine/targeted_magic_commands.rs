//! Validate targeted magic commands and cure selections.

use super::{
    CombatTarget, GameState, MagicCommand, RulesetCatalog, SpellCastResolution, SpellEffect,
    TargetedSpellCastRequest, active_dispel_candidates,
};

pub(super) fn targeted_magic_command(request: &TargetedSpellCastRequest) -> MagicCommand {
    if request.ritual {
        return MagicCommand::CastRitual {
            spell: request.spell.clone(),
            character_level: request.character_level,
        };
    }
    if request.fierce_spell_level_increase > 0 || request.resistant_spell_level_increase > 0 {
        return MagicCommand::CastSpellWithAdjustments {
            spell: request.spell.clone(),
            slot_level: request.slot_level,
            free_cast_resource: request.free_cast_resource.clone(),
            character_level: request.character_level,
            metamagic_options: request.metamagic_options.clone(),
            fierce_spell_level_increase: request.fierce_spell_level_increase,
            resistant_spell_level_increase: request.resistant_spell_level_increase,
        };
    }
    match (
        request.free_cast_resource.as_ref(),
        request.metamagic_options.is_empty(),
    ) {
        (None, true) => MagicCommand::CastSpell {
            spell: request.spell.clone(),
            slot_level: request.slot_level,
            character_level: request.character_level,
        },
        (None, false) => MagicCommand::CastSpellWithMetamagic {
            spell: request.spell.clone(),
            slot_level: request.slot_level,
            character_level: request.character_level,
            metamagic_options: request.metamagic_options.clone(),
        },
        (Some(resource), true) => MagicCommand::CastFreeSpell {
            spell: request.spell.clone(),
            resource: resource.clone(),
            cast_level: request.slot_level.unwrap_or_default(),
            character_level: request.character_level,
        },
        (Some(resource), false) => MagicCommand::CastFreeSpellWithMetamagic {
            spell: request.spell.clone(),
            resource: resource.clone(),
            cast_level: request.slot_level.unwrap_or_default(),
            character_level: request.character_level,
            metamagic_options: request.metamagic_options.clone(),
        },
    }
}

pub(super) fn validate_condition_cure_selection(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    resolution: &SpellCastResolution,
    selected_condition: Option<&crate::ContentId>,
) -> Result<(), String> {
    let Some(condition) = selected_condition else {
        return Ok(());
    };
    let active_conditions = state
        .combat
        .as_ref()
        .map_or(&[][..], |combat| combat.conditions.as_slice());
    let active_condition = active_conditions
        .iter()
        .find(|active| active.target == target && active.condition == *condition);
    let cure_is_configured = resolution.effects.iter().any(|effect| match effect {
        SpellEffect::RemoveOneCondition { conditions, .. } => conditions.contains(condition),
        _ => false,
    });
    let cure_is_available = resolution.can_cure_condition(target, condition, active_conditions);
    if cure_is_configured && active_condition.is_some() && !cure_is_available {
        return Err("the condition's source spell level exceeds this cure's level".to_owned());
    }
    let is_available = cure_is_available
        || resolution.effects.iter().any(|effect| match effect {
            SpellEffect::DispelSpell {
                excludes_transfiguration,
                required_school,
                ..
            } => active_condition
                .and_then(|active| active.source_spell.as_ref())
                .is_some_and(|source_spell| {
                    active_dispel_candidates(
                        state
                            .combat
                            .as_ref()
                            .map_or(&[], |combat| combat.conditions.as_slice()),
                        ruleset_catalog,
                        target,
                        *excludes_transfiguration,
                        required_school.as_deref(),
                    )
                    .iter()
                    .any(|candidate| candidate.source_spell == *source_spell)
                }),
            _ => false,
        });
    if !is_available {
        return Err("the selected condition is not available to this spell".to_owned());
    }
    if active_condition.is_none() {
        return Err("the selected condition is not active on the chosen target".to_owned());
    }
    Ok(())
}
