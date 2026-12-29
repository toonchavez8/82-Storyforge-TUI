//! Eligibility for spells that react to an incoming targeted spell.

use super::{CombatTarget, GameState, RulesetCatalog, player_can_react};

/// A known spell and available slots for reacting to a spell targeting the
/// player directly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetedSpellReactionOptions {
    /// Reaction spell whose authored trigger matches the incoming spell.
    pub spell: crate::ContentId,
    /// Slot levels currently available to cast the reaction spell.
    pub slot_levels: Vec<u8>,
}

/// Returns a self-targeted spell reaction for the active incoming spell.
#[must_use]
pub fn targeted_spell_reaction_options(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> Option<TargetedSpellReactionOptions> {
    let combat = state.combat.as_ref()?;
    if combat.outcome.is_some()
        || combat.pending_enemy_attack.is_some()
        || !player_can_react(combat, ruleset_catalog)
    {
        return None;
    }
    let pending = combat.pending_enemy_spell.as_deref()?;
    if combat.setup.enemy_spell_action.as_deref() != Some(&pending.action)
        || !pending.action.has_valid_setup()
        || pending
            .casting_save
            .as_ref()
            .is_some_and(|save| !save.success)
        || !pending
            .action
            .directly_targeted
            .contains(&CombatTarget::Player)
    {
        return None;
    }
    let character = state.character.as_ref()?;
    let magic_rules = ruleset_catalog
        .magic_rules_for_character(character)
        .ok()??;
    ruleset_catalog.spells.iter().find_map(|spell| {
        if spell.casting.targeted_spell_reaction.as_ref() != Some(&pending.action.spell)
            || spell.casting.reaction_trigger != Some(crate::SpellReactionTrigger::WhenHitByAttack)
            || spell.casting.targets != crate::SpellTargets::SelfOnly
            || !character.spellcasting.known_spells.contains(&spell.id)
            || (spell.level > 0
                && matches!(
                    magic_rules.preparation_policy(),
                    crate::SpellPreparation::Prepared { .. }
                )
                && !character.spellcasting.prepared_spells.contains(&spell.id))
        {
            return None;
        }
        let mut slot_levels =
            character
                .spellcasting
                .slots
                .iter()
                .filter_map(|(level, slot)| {
                    (*level >= spell.level && slot.current > 0 && slot.current <= slot.maximum)
                        .then_some(*level)
                })
                .chain(character.spellcasting.temporary_slots.iter().filter_map(
                    |(level, count)| (*level >= spell.level && *count > 0).then_some(*level),
                ))
                .collect::<Vec<_>>();
        slot_levels.sort_unstable();
        slot_levels.dedup();
        (!slot_levels.is_empty()).then(|| TargetedSpellReactionOptions {
            spell: spell.id.clone(),
            slot_levels,
        })
    })
}
