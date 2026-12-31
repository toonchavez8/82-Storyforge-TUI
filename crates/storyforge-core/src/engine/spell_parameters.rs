//! Resolve spell save DCs and sustained spell snapshots.

use super::{
    CombatCondition, CombatState, GameState, RulesetCatalog, combat_conditions,
    configured_derived_value, derive_current_character, spellcasting_attack_modifier,
};

pub(crate) fn spell_save_dc(state: &GameState, ruleset: &RulesetCatalog) -> Result<u8, String> {
    let derived = derive_current_character(state, ruleset)?;
    if let Some(value) = configured_derived_value(derived.as_ref(), "core.derived.spell_save_dc") {
        return u8::try_from(value)
            .map_err(|_| "derived spell save DC exceeds the supported range".to_owned());
    }
    let value = spellcasting_attack_modifier(state, ruleset)?
        .checked_add(8)
        .ok_or_else(|| "spell save DC exceeds the supported range".to_owned())?;
    u8::try_from(value).map_err(|_| "spell save DC exceeds the supported range".to_owned())
}

pub(super) fn spell_save_dc_for_resolution(
    state: &GameState,
    ruleset: &RulesetCatalog,
    override_dc: Option<u8>,
) -> Result<u8, String> {
    match override_dc {
        Some(dc) if (1..=30).contains(&dc) => Ok(dc),
        Some(_) => Err("spell save DC override must be between 1 and 30".to_owned()),
        None => spell_save_dc(state, ruleset),
    }
}

pub(super) fn active_sustaining_spell<'a>(
    state: &'a GameState,
    ruleset: &RulesetCatalog,
) -> Option<&'a crate::ContentId> {
    combat_conditions(state)
        .iter()
        .filter(|active| active.rounds_remaining > 0)
        .find_map(|active| {
            let spell = active.source_spell.as_ref()?;
            is_sustaining_spell(ruleset, spell, condition_concentration_slot_level(active))
                .then_some(spell)
        })
        .or_else(|| {
            state
                .combat
                .as_ref()?
                .areas
                .iter()
                .find(|area| {
                    area.rounds_remaining > 0
                        && (area.requires_concentration
                            || is_dedicated_spell(ruleset, &area.source_spell))
                })
                .map(|area| &area.source_spell)
        })
}

pub(super) fn is_concentration_spell(
    ruleset: &RulesetCatalog,
    spell: &crate::ContentId,
    slot_level: Option<u8>,
) -> bool {
    ruleset
        .spells
        .iter()
        .find(|definition| definition.id == *spell)
        .is_some_and(|definition| {
            definition.casting.concentration
                && definition
                    .casting
                    .concentration_required_through_slot_level
                    .is_none_or(|required_through| {
                        slot_level.unwrap_or(definition.level) <= required_through
                    })
        })
}

pub(super) fn is_dedicated_spell(ruleset: &RulesetCatalog, spell: &crate::ContentId) -> bool {
    ruleset
        .spells
        .iter()
        .any(|definition| definition.id == *spell && definition.casting.dedication)
}

pub(super) fn is_sustaining_spell(
    ruleset: &RulesetCatalog,
    spell: &crate::ContentId,
    source_spell_level: Option<u8>,
) -> bool {
    is_concentration_spell(ruleset, spell, source_spell_level) || is_dedicated_spell(ruleset, spell)
}

pub(super) fn condition_concentration_slot_level(condition: &CombatCondition) -> Option<u8> {
    condition
        .concentration_slot_level
        .or(condition.source_spell_level)
}

pub(super) fn concentration_slot_level_override(
    ruleset: &RulesetCatalog,
    spell: &crate::ContentId,
    source_spell_level: u8,
    slot_level: Option<u8>,
) -> Option<u8> {
    let slot_level = slot_level?;
    (is_concentration_spell(ruleset, spell, Some(slot_level))
        != is_concentration_spell(ruleset, spell, Some(source_spell_level)))
    .then_some(slot_level)
}

pub(super) fn active_dedications(
    combat: &CombatState,
    ruleset: &RulesetCatalog,
) -> Vec<crate::ContentId> {
    let mut spells: Vec<_> = combat
        .conditions
        .iter()
        .filter(|condition| condition.rounds_remaining > 0)
        .filter_map(|condition| condition.source_spell.as_ref())
        .filter(|spell| is_dedicated_spell(ruleset, spell))
        .cloned()
        .collect();
    spells.extend(
        combat
            .areas
            .iter()
            .filter(|area| area.rounds_remaining > 0)
            .map(|area| &area.source_spell)
            .filter(|spell| is_dedicated_spell(ruleset, spell))
            .cloned(),
    );
    spells.sort();
    spells.dedup();
    spells
}

pub(super) fn sustained_action_rule<'a>(
    ruleset: &'a RulesetCatalog,
    condition: &crate::ContentId,
) -> Option<&'a crate::SustainedAction> {
    ruleset
        .conditions
        .iter()
        .find(|definition| definition.id == *condition)?
        .sustained_action
        .as_ref()
}

pub(super) fn condition_action_escape_ability<'a>(
    ruleset: &'a RulesetCatalog,
    condition: &crate::ContentId,
) -> Option<&'a crate::ContentId> {
    let definition = ruleset
        .conditions
        .iter()
        .find(|definition| definition.id == *condition)?;
    definition.action_escape_ability.as_ref().or_else(|| {
        definition
            .sustained_action
            .as_ref()
            .map(|action| &action.escape_ability)
    })
}

pub(super) fn capture_sustained_cast(
    state: &GameState,
    ruleset: &RulesetCatalog,
    condition: &crate::ContentId,
    spell: &crate::ContentId,
    level: Option<u8>,
) -> Result<Option<crate::SustainedCast>, String> {
    level
        .filter(|level| {
            condition_action_escape_ability(ruleset, condition).is_some()
                && is_concentration_spell(ruleset, spell, Some(*level))
        })
        .map(|level| {
            Ok(crate::SustainedCast {
                level,
                dc: spell_save_dc(state, ruleset)?,
            })
        })
        .transpose()
}
