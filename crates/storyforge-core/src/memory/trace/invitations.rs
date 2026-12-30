//! Records accepted invitations to residences for the character's recall.

use super::{MemoryTrace, ResidenceInvitationMemory};
use crate::{ContentId, GameState, ResidenceDefinition, WorldClock};

impl MemoryTrace {
    /// Keeps the latest accepted invitation for a residence.
    pub(super) fn record_residence_invitation(
        &mut self,
        residence: &ResidenceDefinition,
        occupant: &ContentId,
        state: &GameState,
    ) {
        if !residence.occupants.contains(occupant)
            || state.residence_invitations.get(&residence.id) != Some(occupant)
            || !self.residence_invitation_ids.insert(residence.id.clone())
        {
            return;
        }
        self.residence_invitations.push(ResidenceInvitationMemory {
            residence: residence.id.clone(),
            occupant: occupant.clone(),
            received_at: WorldClock {
                total_minutes: self.cursor,
            },
        });
    }
}
