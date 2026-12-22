use serde::{Deserialize, Serialize};

use crate::{ContentId, CreatureSize};

/// The kinds of creature whose tracks can be studied by a hunting feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CreatureTrackKind {
    /// Tracks belonging to a beast.
    Beast,
    /// Tracks belonging to a dark being.
    DarkBeing,
}

/// Authored facts revealed by studying one creature's tracks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatureTracks {
    /// Stable identity of the individual creature.
    pub creature: ContentId,
    /// Name of the creature type revealed by the tracks.
    pub name: String,
    /// Creature kind required by the hunting feature.
    pub kind: CreatureTrackKind,
    /// Size revealed by the tracks.
    pub size: CreatureSize,
    /// Speed in feet revealed by the tracks.
    pub speed_feet: u16,
}

impl CreatureTracks {
    /// Whether the tracks contain the facts needed for an identification.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        !self.name.trim().is_empty() && !self.name.chars().any(char::is_control)
    }
}
