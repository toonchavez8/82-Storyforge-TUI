//! Find available reactions and spell options.

use super::{GameState, RulesetCatalog, player_can_react};

pub(super) fn available_reaction_spells(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> Vec<crate::ContentId> {
    let Some(character) = state.character.as_ref() else {
        return Vec::new();
    };
    if state
        .combat
        .as_ref()
        .is_some_and(|combat| !player_can_react(combat, ruleset_catalog))
    {
        return Vec::new();
    }
    ruleset_catalog
        .spells
        .iter()
        .filter(|spell| {
            let free_cast = ruleset_catalog.available_free_spell_cast(character, &spell.id);
            let known_or_prepared = character.spellcasting.known_spells.contains(&spell.id)
                || character.spellcasting.bonus_spells.contains(&spell.id)
                || character.spellcasting.prepared_spells.contains(&spell.id)
                || free_cast.is_some();
            let reaction = spell.casting.reaction_trigger
                == Some(crate::SpellReactionTrigger::WhenHitByAttack);
            let slot_available = spell.level == 0
                || character
                    .spellcasting
                    .slots
                    .iter()
                    .any(|(level, resource)| *level >= spell.level && resource.current > 0)
                || character
                    .spellcasting
                    .temporary_slots
                    .iter()
                    .any(|(level, count)| *level >= spell.level && *count > 0)
                || free_cast.is_some_and(|(_, cast_level)| cast_level >= spell.level);
            known_or_prepared && reaction && slot_available
        })
        .map(|spell| spell.id.clone())
        .collect()
}
