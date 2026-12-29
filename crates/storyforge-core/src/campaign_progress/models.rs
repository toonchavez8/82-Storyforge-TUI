//! Authored campaign definitions, saved progress, and their event protocol.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{ContentId, QuestState};

/// Optional three-arc campaign definitions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignDefinition {
    /// Arcs in transition order, beginning with the starting arc.
    pub arcs: Vec<CampaignArc>,
    /// Named world pressures.
    #[serde(default)]
    pub pressures: Vec<PressureDefinition>,
    /// Irreversible decisions available in authored scenes.
    #[serde(default)]
    pub decisions: Vec<DecisionDefinition>,
    /// Outcomes available at the final decision scene.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub endings: Vec<crate::EndingDefinition>,
    /// Scene and location groups unlocked by arc transitions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub location_packs: Vec<CampaignLocationPack>,
}

/// A named group of campaign scenes and world locations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignLocationPack {
    /// Stable pack identifier.
    pub id: ContentId,
    /// Scenes available when this pack is unlocked.
    #[serde(default)]
    pub scenes: Vec<ContentId>,
    /// World locations available when this pack is unlocked.
    #[serde(default)]
    pub locations: Vec<ContentId>,
    /// Content fingerprint supplied by the content loader.
    #[serde(skip)]
    pub fingerprint: String,
}

/// One ordered part of a campaign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignArc {
    /// Stable arc identifier.
    pub id: ContentId,
    /// Player-facing arc name.
    pub title: String,
    /// Lowest level allowed in this arc.
    pub minimum_level: u8,
    /// Highest level allowed in this arc.
    pub maximum_level: u8,
    /// Scene entered when this arc begins.
    pub entry_scene: ContentId,
    /// World variant installed on entry.
    pub world_phase: ContentId,
    /// Location packs unlocked on entry.
    #[serde(default)]
    pub location_packs: Vec<ContentId>,
    /// Scenes where a transition may be previewed.
    #[serde(default)]
    pub safe_scenes: Vec<ContentId>,
    /// Conditions required to leave this arc.
    #[serde(default)]
    pub complete_when: Vec<CampaignCondition>,
    /// Conditions required to enter this arc.
    #[serde(default)]
    pub enter_when: Vec<CampaignCondition>,
    /// Leadership variants applied when entering this arc.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub faction_variants: Vec<ArcFactionVariant>,
}

/// A faction leadership change conditioned on accumulated campaign state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArcFactionVariant {
    /// Faction whose leadership changes.
    pub faction: ContentId,
    /// Faction group that takes leadership.
    pub leader: ContentId,
    /// Conditions required for this variant.
    #[serde(default)]
    pub when: Vec<CampaignCondition>,
}

/// A bounded world pressure and its named ranges.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PressureDefinition {
    /// Stable pressure identifier.
    pub id: ContentId,
    /// Name shown in the campaign panel.
    pub title: String,
    /// Lowest value.
    pub minimum: i16,
    /// Highest value.
    pub maximum: i16,
    /// Starting value.
    pub initial: i16,
    /// Nonoverlapping ranges that cover the pressure's values.
    #[serde(default)]
    pub thresholds: Vec<PressureThreshold>,
}

/// An inclusive pressure range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PressureThreshold {
    /// Stable range identifier within the pressure.
    pub id: ContentId,
    /// Inclusive lower bound.
    pub minimum: i16,
    /// Inclusive upper bound.
    pub maximum: i16,
}

/// A pressure adjustment attached to a decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PressureEffect {
    /// Pressure to change.
    pub pressure: ContentId,
    /// Requested change, clamped to the pressure's bounds.
    pub amount: i16,
}

/// An irreversible decision offered in one scene.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionDefinition {
    /// Stable decision identifier.
    pub id: ContentId,
    /// Arc in which the decision can be made.
    pub arc: ContentId,
    /// Scene in which the decision can be made.
    pub scene: ContentId,
    /// Summary retained in the decision history.
    pub summary: String,
    /// Other decisions in this group become unavailable after one is recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclusive_group: Option<ContentId>,
    /// Searchable labels for later campaign rules.
    #[serde(default)]
    pub tags: Vec<String>,
    /// World pressure changes caused by this decision.
    #[serde(default)]
    pub pressures: Vec<PressureEffect>,
}

/// A condition used by campaign transitions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CampaignCondition {
    /// A story flag must meet the given value.
    FlagAtLeast {
        /// Story flag name.
        key: String,
        /// Minimum value.
        value: i32,
    },
    /// The named irreversible decision must be recorded.
    DecisionRecorded(ContentId),
    /// A pressure must meet the given minimum.
    PressureAtLeast {
        /// Pressure to inspect.
        pressure: ContentId,
        /// Minimum value.
        minimum: i16,
    },
    /// A pressure must be at or below the given maximum.
    PressureAtMost {
        /// Pressure to inspect.
        pressure: ContentId,
        /// Maximum value.
        maximum: i16,
    },
    /// A quest must have the specified state.
    QuestState {
        /// Quest to inspect.
        quest: ContentId,
        /// Required state.
        state: QuestState,
    },
    /// A companion must have the specified recorded status.
    CompanionStatus {
        /// Companion identifier.
        actor: ContentId,
        /// Required status.
        status: crate::CompanionStatus,
    },
    /// A required companion conversation must have started.
    ConversationStarted(ContentId),
}

/// An append-only record of a campaign decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionRecord {
    /// Authored decision identifier.
    pub id: ContentId,
    /// Arc in which the decision was made.
    pub arc: ContentId,
    /// Gameplay turn on which the decision was made.
    pub source_turn: u64,
    /// Authored summary.
    pub summary: String,
    /// Authored labels.
    pub tags: Vec<String>,
}

/// Consequences and blockers shown before a transition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArcTransitionPreview {
    /// Current arc.
    pub source: ContentId,
    /// Next arc.
    pub destination: ContentId,
    /// Reasons the transition cannot be confirmed.
    pub blockers: Vec<String>,
    /// Location packs that will be unlocked.
    pub packs: Vec<ContentId>,
    /// Required conversations that remain unresolved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub companion_conversations: Vec<ContentId>,
    /// Leadership changes that will apply on confirmation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub faction_leaders: Vec<ArcFactionVariant>,
}

/// Saved progress for campaigns that opt into arc rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignProgress {
    /// Current arc.
    pub active_arc: ContentId,
    /// Completed arcs in order.
    pub completed_arcs: Vec<ContentId>,
    /// Current world variant.
    pub world_phase: ContentId,
    /// Current pressure values.
    pub pressures: BTreeMap<ContentId, i16>,
    /// Irreversible decision history.
    pub decisions: Vec<DecisionRecord>,
    /// Unlocked location pack identifiers.
    pub unlocked_packs: BTreeSet<ContentId>,
    /// Fingerprints recorded when each pack was unlocked.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pack_fingerprints: std::collections::BTreeMap<ContentId, String>,
    /// A preview awaiting confirmation or cancellation.
    pub pending: Option<ArcTransitionPreview>,
    /// Most recently evaluated ending candidates.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ending_candidates: Vec<ContentId>,
    /// Immutable snapshot of the chosen ending and its passages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ending: Option<crate::ResolvedEnding>,
}

/// Commands available to an opted-in campaign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CampaignCommand {
    /// Record a decision available in the current scene.
    RecordDecision {
        /// Authored decision identifier.
        decision: ContentId,
    },
    /// Preview the next arc.
    BeginTransition,
    /// Confirm the current preview.
    ConfirmTransition,
    /// Discard the current preview.
    CancelTransition,
    /// Evaluate eligible outcomes at the final decision scene.
    EvaluateEndings,
    /// Choose one of the most recently evaluated outcomes.
    ChooseEnding {
        /// Authored ending identifier.
        ending: ContentId,
    },
}

/// One recorded change in a campaign command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CampaignChange {
    /// A decision was appended.
    DecisionRecorded(DecisionRecord),
    /// A pressure changed after clamping.
    PressureChanged {
        /// Pressure identifier.
        pressure: ContentId,
        /// Previous value.
        previous: i16,
        /// Requested change.
        requested: i16,
        /// Applied value.
        current: i16,
        /// Decision responsible for the change.
        reason: ContentId,
    },
    /// A pressure range was entered.
    ThresholdEntered {
        /// Pressure identifier.
        pressure: ContentId,
        /// Range identifier.
        threshold: ContentId,
    },
    /// A pressure range was exited.
    ThresholdExited {
        /// Pressure identifier.
        pressure: ContentId,
        /// Range identifier.
        threshold: ContentId,
    },
    /// A transition preview was opened.
    TransitionPreviewed(ArcTransitionPreview),
    /// The pending preview was discarded.
    TransitionCancelled,
    /// An arc ended.
    ArcCompleted(ContentId),
    /// The active arc changed.
    ArcChanged {
        /// Previous arc.
        previous: ContentId,
        /// New arc.
        current: ContentId,
    },
    /// The world phase changed.
    WorldPhaseChanged {
        /// Previous phase.
        previous: ContentId,
        /// New phase.
        current: ContentId,
    },
    /// A location pack was unlocked.
    PackUnlocked {
        /// Location pack.
        pack: ContentId,
        /// Fingerprint recorded at unlock.
        fingerprint: String,
    },
    /// An arc variant changed faction leadership while retaining its ledger.
    FactionLeaderChanged {
        /// Faction identifier.
        faction: ContentId,
        /// Previous group, when tracked.
        previous: Option<ContentId>,
        /// New group.
        current: ContentId,
    },
    /// Eligible outcomes were evaluated in family order.
    EndingsEvaluated(Vec<ContentId>),
    /// The ending and its resolved passages were recorded.
    EndingChosen(crate::ResolvedEnding),
}

/// Replayable result of a campaign command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignEvent {
    /// Command that produced the changes.
    pub command: CampaignCommand,
    /// Changes in application order.
    pub changes: Vec<CampaignChange>,
}
