//! Player-facing text for Foresight lifecycle events.

use super::super::GameEvent;

/// Hides internal prompt choices while describing visible Foresight results.
pub(super) fn foresight_event_line(event: &GameEvent) -> Option<String> {
    let line = match event {
        GameEvent::ForesightCombatRollUsed { roll, .. } => {
            format!("Foresight roll: {}", roll.total)
        }
        GameEvent::ForesightSpellRollUsed { roll, .. } => {
            format!("Foresight spell roll: {}", roll.total)
        }
        GameEvent::ForesightAdjustedSpellCastChosen { .. }
        | GameEvent::ForesightSpellCastChosen { .. }
        | GameEvent::ForesightCombatActionChosen { .. }
        | GameEvent::ForesightOpponentCheckChosen { .. }
        | GameEvent::ForesightAdditionalOpponentAttackChosen { .. }
        | GameEvent::CombatAdditionalOpponentForesightOffered { .. } => String::new(),
        GameEvent::ForesightRefreshed { rolls } => format!("Foresight recorded: {rolls:?}"),
        GameEvent::ForesightRollUsed { value, .. } => format!("Foresight used: {value}"),
        _ => return None,
    };
    Some(line)
}
