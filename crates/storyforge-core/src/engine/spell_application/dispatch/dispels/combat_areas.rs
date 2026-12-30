//! Replay-check tagged combat-area dispels against the active duel snapshot.

use super::super::super::super::{
    CombatTarget, GameState, RulesetCatalog, tagged_combat_area_dispel_snapshot,
};
use crate::{CombatArea, SpellTag};

/// Applies a replay-checked removal of matching areas containing the target.
pub(super) fn apply_combat_area_dispel(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    tag: SpellTag,
    previous: &[CombatArea],
    current: &[CombatArea],
) -> Result<(), String> {
    let Some(combat) = state.combat.as_ref() else {
        if previous.is_empty() && current.is_empty() {
            return Ok(());
        }
        return Err("combat-area dispel snapshot requires an active duel".to_owned());
    };
    let target_position = combat
        .combatant_position_feet(target)
        .ok_or_else(|| "the area-dispel target has no encounter position".to_owned())?;
    if combat.areas != previous
        || tagged_combat_area_dispel_snapshot(previous, ruleset_catalog, target_position, tag)
            != current
    {
        return Err("combat-area dispel snapshot does not match the duel".to_owned());
    }
    let areas = &mut state
        .combat
        .as_mut()
        .ok_or_else(|| "combat-area dispel requires an active duel".to_owned())?
        .areas;
    areas.clear();
    areas.extend_from_slice(current);
    Ok(())
}
