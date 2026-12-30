//! Authored rumor definitions and saved actor/player knowledge.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::ContentId;
/// How an actor learned a rumor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RumorConfidence {
    /// Heard from an original source.
    Heard,
    /// Heard from another actor.
    Repeated,
    /// Evidence confirmed the report.
    Confirmed,
    /// Evidence disproved the report.
    Disproved,
}

/// An authored version of a rumor's text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RumorVariant {
    /// Stable version identifier.
    pub id: ContentId,
    /// Text heard by the player.
    pub text: String,
}

/// A report whose truth is independent of its transmission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RumorDefinition {
    /// Stable report identifier.
    pub id: ContentId,
    /// Person, place, or event the report concerns.
    pub subject: ContentId,
    /// Authored versions available during transmission.
    pub variants: Vec<RumorVariant>,
    /// Chance of transmission at a meeting, from zero through 100.
    pub spread_percent: u8,
    /// Last zero-based day on which the report spreads.
    #[serde(default)]
    pub expires_on_day: Option<u64>,
    /// Restrict listeners to these factions when nonempty.
    #[serde(default)]
    pub allowed_factions: BTreeSet<ContentId>,
    /// Evidence that can disprove this report.
    #[serde(default)]
    pub disproof_evidence: BTreeSet<ContentId>,
}

/// An authored starting source at an absolute world minute.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RumorSeed {
    /// Actor who first knows the report.
    pub actor: ContentId,
    /// Report identifier.
    pub rumor: ContentId,
    /// Initial authored version.
    pub variant: ContentId,
    /// Minute at which the actor learns it.
    pub at_minute: u64,
}

/// Evidence becomes available when its story flag has the specified value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RumorEvidence {
    /// Evidence identifier.
    pub id: ContentId,
    /// Story flag that establishes possession of the evidence.
    pub flag: String,
    /// Required flag value.
    pub value: i32,
}

/// Optional rumor content and the places where actors exchange reports.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RumorCatalog {
    /// Reports available to this campaign.
    #[serde(default)]
    pub definitions: Vec<RumorDefinition>,
    /// Initial sources introduced as time advances.
    #[serde(default)]
    pub seeds: Vec<RumorSeed>,
    /// Places where scheduled actors exchange reports.
    #[serde(default)]
    pub social_locations: BTreeSet<ContentId>,
    /// Optional actor memberships used by restricted reports.
    #[serde(default)]
    pub actor_factions: BTreeMap<ContentId, BTreeSet<ContentId>>,
    /// Evidence used to disprove reports.
    #[serde(default)]
    pub evidence: Vec<RumorEvidence>,
    /// Maximum transmissions at a single schedule boundary.
    #[serde(default)]
    pub max_per_boundary: u16,
}

/// One actor's knowledge of a report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RumorKnowledge {
    /// Report identifier.
    pub rumor: ContentId,
    /// Version actually heard.
    pub variant: ContentId,
    /// Actor who shared it, when applicable.
    pub heard_from: Option<ContentId>,
    /// World minute when it was heard.
    pub heard_at: u64,
    /// Source or evidence status.
    pub confidence: RumorConfidence,
    /// Number of times this actor has shared the report.
    pub repetitions: u32,
}

/// Knowledge is kept separate from story facts and quest flags.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RumorState {
    /// Reports known by each actor.
    pub known_by_actor: BTreeMap<ContentId, BTreeMap<ContentId, RumorKnowledge>>,
    /// Reports personally heard by the player.
    pub player_known: BTreeMap<ContentId, RumorKnowledge>,
}

impl RumorState {
    /// Returns whether there is any rumor history to save.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.known_by_actor.is_empty() && self.player_known.is_empty()
    }
}

/// A replayable change to rumor knowledge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RumorEvent {
    /// An authored source introduced a report.
    Seeded {
        /// Actor who learned it.
        actor: ContentId,
        /// Initial knowledge.
        knowledge: RumorKnowledge,
    },
    /// Two scheduled actors met and shared a report.
    Transmitted {
        /// Actor who shared the report.
        speaker: ContentId,
        /// Actor who received it.
        listener: ContentId,
        /// Location of the meeting.
        location: ContentId,
        /// Version heard by the listener.
        knowledge: RumorKnowledge,
        /// Speaker's repetition count before the meeting.
        previous_repetitions: u32,
    },
    /// The player listened to a present actor.
    Heard {
        /// Actor who shared the report.
        actor: ContentId,
        /// Version heard by the player.
        knowledge: RumorKnowledge,
    },
    /// Evidence disproved a report for an actor and the player.
    Disproved {
        /// Actor shown the evidence.
        actor: ContentId,
        /// Report identifier.
        rumor: ContentId,
        /// Authored evidence identifier.
        evidence: ContentId,
    },
}
