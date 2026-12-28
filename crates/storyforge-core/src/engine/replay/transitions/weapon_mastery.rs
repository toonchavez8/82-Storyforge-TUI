//! Replay-check weapon mastery effects that change combat conditions.

mod push;
mod sap;
mod slow;
mod topple;
mod vex;

use super::{ReplayContext, ReplayStep};
use crate::GameEvent;

pub(super) fn apply(
    context: &mut ReplayContext<'_>,
    event_index: usize,
    event: &GameEvent,
) -> ReplayStep {
    match event {
        GameEvent::CombatWeaponMasterySapApplied { .. } => sap::apply(context, event_index, event),
        GameEvent::CombatWeaponMasterySlowApplied { .. } => {
            slow::apply(context, event_index, event)
        }
        GameEvent::CombatWeaponMasteryVexApplied { .. } => vex::apply(context, event_index, event),
        GameEvent::CombatWeaponMasteryToppleResolved { .. } => {
            topple::apply(context, event_index, event)
        }
        GameEvent::CombatWeaponMasteryPushApplied { .. } => {
            push::apply(context, event_index, event)
        }
        _ => unreachable!("weapon mastery replay received a different event"),
    }
}
