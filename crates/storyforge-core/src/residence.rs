use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{AtomicEffect, ContentId, GameState, RulesetCatalog};

/// A residence and the occupants authorized to invite a visitor inside.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResidenceDefinition {
    /// Stable residence identifier used in saved invitations.
    pub id: ContentId,
    /// Actors who live here and can extend an invitation.
    pub occupants: BTreeSet<ContentId>,
    /// Feature that requires an occupant's invitation to enter.
    pub invitation_feature: ContentId,
}

impl ResidenceDefinition {
    /// Checks that the feature declares the invitation rule in this ruleset.
    #[must_use]
    pub fn is_valid_for(&self, ruleset: &RulesetCatalog) -> bool {
        !self.occupants.is_empty()
            && ruleset.features.iter().any(|feature| {
                feature.id == self.invitation_feature
                    && feature
                        .effects
                        .contains(&AtomicEffect::RequireResidenceInvitation)
            })
    }

    /// Whether the character may enter under the current invitation state.
    #[must_use]
    pub fn permits_entry(&self, state: &GameState) -> bool {
        let restricted = state
            .character
            .as_ref()
            .is_some_and(|character| character.features.contains(&self.invitation_feature));
        !restricted
            || state
                .residence_invitations
                .get(&self.id)
                .is_some_and(|occupant| self.occupants.contains(occupant))
    }
}
