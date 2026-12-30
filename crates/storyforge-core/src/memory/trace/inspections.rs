//! Records the latest validated disguise inspection shown to the character.

use super::{DisguiseInspectionMemory, MemoryTrace};
use crate::{ContentId, DiceRoll, WorldClock};

impl MemoryTrace {
    /// Keeps the newest inspection for each disguise and authored observer.
    pub(super) fn record_disguise_inspection(
        &mut self,
        condition: &ContentId,
        observer: &ContentId,
        name: &str,
        dc: u8,
        roll: &DiceRoll,
        recognized: bool,
    ) {
        if !self
            .disguise_inspection_ids
            .insert((condition.clone(), observer.clone()))
        {
            return;
        }
        self.disguise_inspections.push(DisguiseInspectionMemory {
            condition: condition.clone(),
            observer: observer.clone(),
            name: name.to_owned(),
            dc,
            roll: roll.clone(),
            recognized,
            inspected_at: WorldClock {
                total_minutes: self.cursor,
            },
        });
    }
}
