//! Stable ordering and validation for simultaneous world-clock boundaries.

use super::SimulationError;
use crate::{ContentId, WorldClock};
/// Ordered categories for simultaneous world boundaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SimulationBoundaryKind {
    /// Quest deadline.
    QuestDeadline,
    /// World phase change.
    WorldPhase,
    /// Calendar activity.
    CalendarActivity,
    /// NPC schedule change.
    NpcSchedule,
    /// Stock replenishment.
    Restock,
    /// Ambient event.
    Ambient,
}

/// A candidate boundary on the shared clock.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SimulationBoundary {
    /// Absolute world minute.
    pub minute: u64,
    /// Priority within the minute.
    pub kind: SimulationBoundaryKind,
    /// Stable tie-breaking identifier.
    pub id: ContentId,
}

/// Orders unique boundaries in the half-open interval after `from` through `to`.
///
/// # Errors
/// Returns an error when time moves backward or the result exceeds the limit.
pub fn process_due_boundaries(
    candidates: &[SimulationBoundary],
    from: WorldClock,
    to: WorldClock,
    limit: usize,
) -> Result<Vec<SimulationBoundary>, SimulationError> {
    if to.total_minutes < from.total_minutes {
        return Err(SimulationError::BackwardTime);
    }
    let mut due: Vec<_> = candidates
        .iter()
        .filter(|entry| entry.minute > from.total_minutes && entry.minute <= to.total_minutes)
        .cloned()
        .collect();
    due.sort();
    due.dedup();
    if due.len() > limit {
        return Err(SimulationError::BoundaryLimit);
    }
    Ok(due)
}
