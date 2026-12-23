//! Companion models and validated rule catalog.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    CharacterSpellcasting, ContentId, DiceRoll, DiceRollRequest, Equipment, Inventory, QuestState,
    RelationshipEvent, SceneCondition,
};

/// How the player directs a companion during a duel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompanionControl {
    /// The player selects the companion's action.
    Direct,
    /// The player confirms a scored proposal.
    Suggested,
    /// The companion selects its highest-scored legal action.
    Autonomous,
}

/// An authored preference used when scoring legal companion actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CompanionTactic {
    /// Prioritize aiding the player when injured.
    ProtectPlayer,
    /// Prioritize a strike against the opponent.
    FocusTarget,
    /// Prioritize restoring the player.
    Support,
    /// Keep the opponent conscious when striking.
    AvoidLethalForce,
    /// Prioritize required battlefield interactions.
    PursueObjective,
    /// Save spell slots for urgent healing while free actions are available.
    ConserveSpellSlots,
}

/// A companion's supported duel actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CompanionAction {
    /// Move toward the opponent using the companion's authored movement.
    MoveToward,
    /// Make an abstract duel strike.
    Strike,
    /// Restore some of the player's hit points.
    Aid,
    /// Move toward the nearest unfinished required interaction.
    MoveToObjective,
    /// Use a reachable battlefield interaction by its authored index.
    Interact(u16),
}

/// Authored values for a companion's duel strike.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionStrike {
    /// Attack roll modifier.
    pub attack_bonus: i16,
    /// Maximum distance to the opponent.
    pub range_feet: u16,
    /// Damage roll on a hit.
    pub damage: DiceRollRequest,
}

/// Authored healing available to a companion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionAid {
    /// Hit points restored by this action.
    pub healing: DiceRollRequest,
    /// Optional spell-slot level spent when the companion provides aid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_level: Option<u8>,
}

/// A quest state required by a departure policy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionQuestRequirement {
    /// Personal quest to inspect.
    pub quest: ContentId,
    /// Required quest state.
    pub state: QuestState,
}

/// Explicit conditions under which a companion leaves the party.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeparturePolicy {
    /// Highest loyalty at which departure can occur.
    pub loyalty_at_most: i8,
    /// Optional minimum stress.
    #[serde(default)]
    pub stress_at_least: Option<u8>,
    /// Optional boundary memory held by the companion.
    #[serde(default)]
    pub required_memory: Option<ContentId>,
    /// Optional personal quest state.
    #[serde(default)]
    pub required_quest: Option<CompanionQuestRequirement>,
    /// Additional story conditions required for departure.
    #[serde(default)]
    pub when: Vec<SceneCondition>,
    /// Scene entered when departure occurs.
    pub scene: ContentId,
}

/// Immutable recruitment, capabilities, and initial state for an NPC companion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionDefinition {
    /// Actor who can join the party.
    pub actor: ContentId,
    /// Scene where the actor can join or rejoin.
    pub recruit_scene: ContentId,
    /// Conditions for recruitment.
    #[serde(default)]
    pub recruit_when: Vec<SceneCondition>,
    /// Optional personal quest.
    #[serde(default)]
    pub personal_quest: Option<ContentId>,
    /// Optional explicit departure rules.
    #[serde(default)]
    pub departure: Option<DeparturePolicy>,
    /// Initial loyalty from -5 through 5.
    pub loyalty: i8,
    /// Initial stress from 0 through 100.
    pub stress: u8,
    /// Initial control mode.
    pub control: CompanionControl,
    /// Initial tactic.
    pub tactic: CompanionTactic,
    /// Distance a companion can move with a duel action. Zero disables movement.
    #[serde(default)]
    pub movement_feet: u16,
    /// Tactics supported by this companion.
    pub tactics: BTreeSet<CompanionTactic>,
    /// Optional duel strike.
    #[serde(default)]
    pub strike: Option<CompanionStrike>,
    /// Optional duel aid.
    #[serde(default)]
    pub aid: Option<CompanionAid>,
    /// Initial carried items.
    #[serde(default)]
    pub inventory: Inventory,
    /// Initial equipped items.
    #[serde(default)]
    pub equipment: Equipment,
    /// Initial spellcasting state.
    #[serde(default)]
    pub spellcasting: CharacterSpellcasting,
}

/// An authored relationship action that also changes companion approval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionApproval {
    /// Relationship action providing the reason, scene, memory, and cooldown.
    pub action: ContentId,
    /// Requested loyalty change.
    pub loyalty: i8,
    /// Requested stress change.
    pub stress: i16,
}

/// The story moment that makes a companion conversation available.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConversationTrigger {
    /// Enter a hub scene, or recruit the companion there.
    Hub {
        /// Hub scene.
        scene: ContentId,
    },
    /// Complete a short rest at a safe location.
    SafeShortRest,
    /// Enter a scene representing a major event.
    AfterScene {
        /// Scene representing the major event.
        scene: ContentId,
    },
    /// The companion's personal quest changes.
    PersonalQuestUpdate {
        /// Companion's personal quest.
        quest: ContentId,
    },
    /// Previewing a transition to the named arc opens the conversation.
    BeforeArcTransition {
        /// Destination arc.
        arc: ContentId,
    },
}

/// An authored conversation whose subject is revealed only after it starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionConversation {
    /// Stable conversation identifier.
    pub id: ContentId,
    /// Companion who offers the conversation.
    pub actor: ContentId,
    /// Scene entered when the player accepts.
    pub scene: ContentId,
    /// Moment at which the conversation becomes available.
    pub trigger: ConversationTrigger,
}

/// A conversation offer tied to its current scene and world time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationOffer {
    /// Scene where the offer can be accepted.
    pub scene: ContentId,
    /// World time when the offer was made.
    pub minute: u64,
}

/// A companion's current party status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompanionStatus {
    /// Participates in the active party.
    Active,
    /// Recruited and available to rejoin at the hub.
    Reserve,
    /// Left through an authored departure.
    Departed,
}

/// Persistent companion state, including resources retained in reserve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionRecord {
    /// Current party status.
    pub status: CompanionStatus,
    /// Loyalty from -5 through 5.
    pub loyalty: i8,
    /// Stress from 0 through 100.
    pub stress: u8,
    /// Current control mode.
    pub control: CompanionControl,
    /// Current tactic.
    pub tactic: CompanionTactic,
    /// Carried items.
    pub inventory: Inventory,
    /// Equipped items.
    pub equipment: Equipment,
    /// Current spellcasting resources.
    pub spellcasting: CharacterSpellcasting,
    /// Whether a departure warning has been issued.
    pub warned: bool,
}

/// Persistent party membership and per-round action tracking.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionState {
    /// Recruited companions, including those in reserve or departed.
    pub records: BTreeMap<ContentId, CompanionRecord>,
    /// Companions who acted during the current duel round.
    pub acted: BTreeSet<ContentId>,
    /// Unread conversation offers. Older saves start with none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub conversations: BTreeMap<ContentId, ConversationOffer>,
    /// Conversations already started in this run.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub started_conversations: BTreeSet<ContentId>,
}

impl CompanionState {
    /// Whether this save contains any companion state.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
            && self.acted.is_empty()
            && self.conversations.is_empty()
            && self.started_conversations.is_empty()
    }
}

/// Player intent for companion management or combat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompanionCommand {
    /// Resolve a companion strike using a stored Foresight result.
    WithForesight {
        /// The original direct, suggested, or autonomous action.
        command: Box<CompanionCommand>,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },
    /// Accept an available conversation.
    StartConversation {
        /// Offered conversation.
        conversation: ContentId,
    },
    /// Recruit or return a reserve companion to the active party.
    Recruit {
        /// Actor to recruit.
        actor: ContentId,
    },
    /// Move an active companion to reserve.
    Reserve {
        /// Actor to move.
        actor: ContentId,
    },
    /// Change the companion's control mode.
    SetControl {
        /// Actor to change.
        actor: ContentId,
        /// Requested mode.
        control: CompanionControl,
    },
    /// Change the companion's tactic.
    SetTactic {
        /// Actor to change.
        actor: ContentId,
        /// Requested tactic.
        tactic: CompanionTactic,
    },
    /// Resolve an authored approval action and its memory.
    Approve {
        /// Relationship action defining the reason.
        action: ContentId,
    },
    /// Evaluate the authored departure policy.
    EvaluateDeparture {
        /// Actor to evaluate.
        actor: ContentId,
    },
    /// Select an action in direct mode.
    ActDirect {
        /// Acting companion.
        actor: ContentId,
        /// Selected action.
        action: CompanionAction,
    },
    /// Confirm the current suggested action.
    ConfirmSuggested {
        /// Proposal previously shown to the player.
        proposal: CompanionProposal,
    },
    /// Resolve the highest-scored action in autonomous mode.
    ActAutonomous {
        /// Acting companion.
        actor: ContentId,
    },
}

/// A deterministic companion action proposal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionProposal {
    /// Acting companion.
    pub actor: ContentId,
    /// Current encounter identifier.
    pub encounter: ContentId,
    /// Round for which the proposal was scored.
    pub round: u32,
    /// Highest-scored legal action.
    pub action: CompanionAction,
    /// Player-facing reason for the proposal.
    pub reason: String,
}

/// Recorded dice and effects for one companion's duel action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionTurn {
    /// Command that authorized the action.
    pub command: Box<CompanionCommand>,
    /// Acting companion.
    pub actor: ContentId,
    /// Resolved action.
    pub action: CompanionAction,
    /// Attack roll, when striking.
    pub attack: Option<DiceRoll>,
    /// Defense tested by the attack.
    pub target_ac: Option<u8>,
    /// Damage or healing roll, when applicable.
    pub effect: Option<DiceRoll>,
    /// Hit points before the effect.
    pub previous_hp: i32,
    /// Hit points after the effect.
    pub current_hp: i32,
    /// Slot spent by an authored aid action, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spent_slot: Option<u8>,
    /// Previous and new battlefield coordinates for a movement action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub movement: Option<(i32, i32)>,
}

/// Replayable companion state transitions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompanionEvent {
    /// A story moment offered a conversation.
    ConversationOffered {
        /// Offered conversation.
        conversation: ContentId,
        /// Where and when the offer was made.
        offer: ConversationOffer,
    },
    /// The player accepted a conversation.
    ConversationStarted {
        /// Accepted conversation.
        conversation: ContentId,
        /// Destination scene.
        scene: ContentId,
    },
    /// A legal duel action resolved using the saved random stream.
    TurnResolved(Box<CompanionTurn>),
    /// A companion joined the active party.
    Recruited {
        /// Actor who joined.
        actor: ContentId,
        /// Whether the actor returned from reserve.
        returning: bool,
    },
    /// A companion moved to reserve.
    Reserved {
        /// Actor who moved.
        actor: ContentId,
    },
    /// Control mode changed.
    ControlChanged {
        /// Actor affected.
        actor: ContentId,
        /// New mode.
        control: CompanionControl,
    },
    /// Tactic changed.
    TacticChanged {
        /// Actor affected.
        actor: ContentId,
        /// New tactic.
        tactic: CompanionTactic,
    },
    /// Loyalty, stress, and the associated memory changed together.
    ApprovalChanged {
        /// Authored relationship action.
        action: ContentId,
        /// Actor affected.
        actor: ContentId,
        /// Previous loyalty.
        previous_loyalty: i8,
        /// New loyalty.
        loyalty: i8,
        /// Previous stress.
        previous_stress: u8,
        /// New stress.
        stress: u8,
        /// Associated relationship event.
        relationship: Box<RelationshipEvent>,
    },
    /// Low loyalty triggered a warning while departure conditions remain unmet.
    DepartureWarned {
        /// Actor affected.
        actor: ContentId,
    },
    /// An explicit departure policy was met.
    Departed {
        /// Actor who left.
        actor: ContentId,
        /// Authored departure scene.
        scene: ContentId,
    },
}

/// Validated companion definitions and approval actions.
#[derive(Debug, Clone, Default)]
pub struct CompanionRules {
    definitions: BTreeMap<ContentId, CompanionDefinition>,
    approvals: BTreeMap<ContentId, CompanionApproval>,
    conversations: BTreeMap<ContentId, CompanionConversation>,
}

mod application;
mod conversations;
mod definitions;
mod planning;
