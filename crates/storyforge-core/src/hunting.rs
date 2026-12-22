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

/// Direction relative to the observer when sensing a tracked creature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CreatureDirection {
    /// At the observer's location.
    Here,
    /// North of the observer.
    North,
    /// Northeast of the observer.
    Northeast,
    /// East of the observer.
    East,
    /// Southeast of the observer.
    Southeast,
    /// South of the observer.
    South,
    /// Southwest of the observer.
    Southwest,
    /// West of the observer.
    West,
    /// Northwest of the observer.
    Northwest,
    /// Above the observer.
    Above,
    /// Below the observer.
    Below,
}

/// An authored observation relative to the player in a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatureLocation {
    /// Direction from the observer.
    pub direction: CreatureDirection,
    /// Distance from the observer in feet.
    pub distance_feet: u16,
}

impl CreatureLocation {
    /// Whether the direction and distance describe a meaningful observation.
    #[must_use]
    pub fn is_valid(self) -> bool {
        (self.direction == CreatureDirection::Here) == (self.distance_feet == 0)
    }
}

/// The current tracking activity and the location sensed within the feature's range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HuntedTracking {
    /// Individual creature being tracked.
    pub creature: ContentId,
    /// Scene in which the observation was made.
    pub scene: ContentId,
    /// Location is absent when the creature is beyond the sensing range.
    pub sensed: Option<CreatureLocation>,
}

impl std::fmt::Display for CreatureDirection {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Here => "here",
            Self::North => "north",
            Self::Northeast => "northeast",
            Self::East => "east",
            Self::Southeast => "southeast",
            Self::South => "south",
            Self::Southwest => "southwest",
            Self::West => "west",
            Self::Northwest => "northwest",
            Self::Above => "above",
            Self::Below => "below",
        })
    }
}
