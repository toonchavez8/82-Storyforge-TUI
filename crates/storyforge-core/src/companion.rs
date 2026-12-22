use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    CharacterSpellcasting, ContentId, DiceRoll, DiceRollRequest, Equipment, GameEvent, GameState,
    Inventory, QuestState, RelationshipCommand, RelationshipEvent, RelationshipRules,
    SceneCondition, scene_condition_matches_with_relationships,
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

impl CompanionRules {
    /// Validates companion capabilities and references to relationship actions.
    ///
    /// # Errors
    /// Returns a diagnostic for invalid definitions or duplicate IDs.
    pub fn new(
        definitions: Vec<CompanionDefinition>,
        approvals: Vec<CompanionApproval>,
        relationships: &RelationshipRules,
    ) -> Result<Self, String> {
        let mut rules = Self::default();
        for definition in definitions {
            let supports = |tactic: CompanionTactic| match tactic {
                CompanionTactic::ProtectPlayer | CompanionTactic::Support => {
                    definition.aid.is_some()
                }
                CompanionTactic::FocusTarget | CompanionTactic::AvoidLethalForce => {
                    definition.strike.is_some()
                }
                CompanionTactic::ConserveSpellSlots => {
                    definition.strike.is_some()
                        && definition
                            .aid
                            .as_ref()
                            .is_some_and(|aid| aid.slot_level.is_some())
                }
                CompanionTactic::PursueObjective => {
                    definition.movement_feet > 0 || definition.strike.is_some()
                }
            };
            let valid_dice = |request: &DiceRollRequest| {
                request.is_valid()
                    && (-1000..=1000).contains(&request.modifier)
                    && request
                        .dice
                        .iter()
                        .map(|group| u64::from(group.count) * u64::from(group.sides))
                        .fold(0_u64, u64::saturating_add)
                        <= 15_000
            };
            if relationships.actor(&definition.actor).is_none()
                || definition.movement_feet > 120
                || !(-5..=5).contains(&definition.loyalty)
                || definition.stress > 100
                || !definition.tactics.contains(&definition.tactic)
                || definition.tactics.iter().any(|tactic| !supports(*tactic))
                || definition.strike.as_ref().is_some_and(|strike| {
                    strike.range_feet == 0
                        || !(-100..=100).contains(&strike.attack_bonus)
                        || !valid_dice(&strike.damage)
                })
                || definition.aid.as_ref().is_some_and(|aid| {
                    !valid_dice(&aid.healing)
                        || aid.slot_level.is_some_and(|level| {
                            !(1..=9).contains(&level)
                                || definition
                                    .spellcasting
                                    .slots
                                    .get(&level)
                                    .is_none_or(|slot| {
                                        slot.maximum <= 0
                                            || slot.current < 0
                                            || slot.current > slot.maximum
                                    })
                        })
                })
                || definition.departure.as_ref().is_some_and(|policy| {
                    !(-5..=5).contains(&policy.loyalty_at_most)
                        || policy.stress_at_least.is_some_and(|stress| stress > 100)
                        || (policy.required_memory.is_none()
                            && policy.required_quest.is_none()
                            && policy.when.is_empty())
                })
            {
                return Err(format!("invalid companion `{}`", definition.actor));
            }
            let actor = definition.actor.clone();
            if rules
                .definitions
                .insert(actor.clone(), definition)
                .is_some()
            {
                return Err(format!("duplicate companion `{actor}`"));
            }
        }
        for approval in approvals {
            let Some(action) = relationships
                .actions()
                .find(|action| action.id == approval.action)
            else {
                return Err(format!("unknown approval action `{}`", approval.action));
            };
            if !rules.definitions.contains_key(&action.actor)
                || !(-10..=10).contains(&approval.loyalty)
                || !(-100..=100).contains(&approval.stress)
                || (approval.loyalty == 0 && approval.stress == 0)
            {
                return Err(format!("invalid approval action `{}`", approval.action));
            }
            let id = approval.action.clone();
            if rules.approvals.insert(id.clone(), approval).is_some() {
                return Err(format!("duplicate approval action `{id}`"));
            }
        }
        Ok(rules)
    }

    /// Adds conversations after validating their companion and quest ownership.
    ///
    /// # Errors
    /// Returns a diagnostic for duplicate IDs or an unknown companion or personal quest.
    pub fn with_conversations(
        mut self,
        conversations: Vec<CompanionConversation>,
    ) -> Result<Self, String> {
        for conversation in conversations {
            let definition = self.definition(&conversation.actor).ok_or_else(|| {
                format!("unknown conversation companion `{}`", conversation.actor)
            })?;
            if let ConversationTrigger::PersonalQuestUpdate { quest } = &conversation.trigger
                && definition.personal_quest.as_ref() != Some(quest)
            {
                return Err(format!(
                    "conversation `{}` requires the companion's personal quest",
                    conversation.id
                ));
            }
            let id = conversation.id.clone();
            if self
                .conversations
                .insert(id.clone(), conversation)
                .is_some()
            {
                return Err(format!("duplicate companion conversation `{id}`"));
            }
        }
        Ok(self)
    }

    /// Iterates authored conversations in stable ID order.
    pub fn conversations(&self) -> impl Iterator<Item = &CompanionConversation> {
        self.conversations.values()
    }

    /// Returns the conversation IDs that can be started at the current location.
    pub fn available_conversations<'a>(
        &'a self,
        state: &'a GameState,
        actor: &'a ContentId,
    ) -> impl Iterator<Item = &'a ContentId> {
        self.conversations
            .values()
            .filter(move |conversation| {
                &conversation.actor == actor && Self::conversation_available(state, conversation)
            })
            .map(|conversation| &conversation.id)
    }

    fn conversation_available(state: &GameState, conversation: &CompanionConversation) -> bool {
        state
            .companions
            .records
            .get(&conversation.actor)
            .is_some_and(|record| record.status != CompanionStatus::Departed)
            && !state
                .companions
                .started_conversations
                .contains(&conversation.id)
            && state
                .companions
                .conversations
                .get(&conversation.id)
                .is_some_and(|offer| {
                    offer.scene == state.active_scene
                        && match &conversation.trigger {
                            ConversationTrigger::BeforeArcTransition { arc } => state
                                .campaign
                                .as_ref()
                                .and_then(|progress| progress.pending.as_ref())
                                .is_some_and(|preview| preview.destination == *arc),
                            _ => true,
                        }
                        && (!matches!(conversation.trigger, ConversationTrigger::SafeShortRest)
                            || state.world.as_ref().is_some_and(|world| {
                                world.clock.total_minutes == offer.minute
                                    && world.can_rest
                                    && world.journey.is_none()
                            }))
                })
            && state
                .combat
                .as_ref()
                .is_none_or(|combat| combat.outcome.is_some())
    }

    pub(crate) fn conversation_offers(
        &self,
        state: &GameState,
        events: &[GameEvent],
    ) -> Vec<CompanionEvent> {
        let minute = state
            .world
            .as_ref()
            .map_or(0, |world| world.clock.total_minutes);
        self.conversations.values().filter(|conversation| {
            state.companions.records.get(&conversation.actor).is_some_and(|record| record.status != CompanionStatus::Departed)
                && !state.companions.started_conversations.contains(&conversation.id)
                && !Self::conversation_available(state, conversation)
                && state.combat.as_ref().is_none_or(|combat| combat.outcome.is_some())
                && match &conversation.trigger {
                    ConversationTrigger::Hub { scene } => state.active_scene == *scene && !events.is_empty(),
                    ConversationTrigger::SafeShortRest => state.world.as_ref().is_some_and(|world| world.can_rest && world.journey.is_none())
                        && events.iter().any(|event| matches!(event, GameEvent::ShortRested { .. })),
                    ConversationTrigger::AfterScene { scene } => state.active_scene == *scene
                        && events.iter().any(|event| matches!(event, GameEvent::SceneEntered { to, .. } if to == scene)),
                    ConversationTrigger::PersonalQuestUpdate { quest } => events.iter().any(|event| {
                        matches!(event, GameEvent::QuestSchool(event) if matches!(event.as_ref(),
                            crate::QuestSchoolEvent::ProgressChanged { quest: changed, transitions, .. }
                                if changed == quest && !transitions.is_empty()))
                    }),
                    ConversationTrigger::BeforeArcTransition { arc } => events.iter().any(|event| {
                        matches!(event, GameEvent::Campaign(campaign) if campaign.changes.iter().any(|change|
                            matches!(change, crate::CampaignChange::TransitionPreviewed(preview) if preview.destination == *arc)))
                    }),
                }
        }).map(|conversation| CompanionEvent::ConversationOffered {
            conversation: conversation.id.clone(),
            offer: ConversationOffer { scene: state.active_scene.clone(), minute },
        }).collect()
    }

    /// Iterates companion definitions in actor ID order.
    pub fn definitions(&self) -> impl Iterator<Item = &CompanionDefinition> {
        self.definitions.values()
    }

    /// Looks up a companion definition.
    #[must_use]
    pub fn definition(&self, actor: &ContentId) -> Option<&CompanionDefinition> {
        self.definitions.get(actor)
    }

    /// Whether an interaction must be resolved through companion approval.
    #[must_use]
    pub fn is_approval(&self, action: &ContentId) -> bool {
        self.approvals.contains_key(action)
    }

    fn departure_ready(
        state: &GameState,
        relationships: &RelationshipRules,
        actor: &ContentId,
        record: &CompanionRecord,
        policy: &DeparturePolicy,
    ) -> bool {
        record.loyalty <= policy.loyalty_at_most
            && policy
                .stress_at_least
                .is_none_or(|minimum| record.stress >= minimum)
            && policy.required_memory.as_ref().is_none_or(|memory| {
                state
                    .relationships
                    .actors
                    .get(actor)
                    .is_some_and(|entry| entry.memories.iter().any(|entry| &entry.id == memory))
            })
            && policy.required_quest.as_ref().is_none_or(|quest| {
                state
                    .quests
                    .get(&quest.quest)
                    .is_some_and(|progress| progress.state == quest.state)
            })
            && policy.when.iter().all(|condition| {
                scene_condition_matches_with_relationships(state, condition, relationships)
            })
    }

    /// Previews a management command without changing the save.
    ///
    /// # Errors
    /// Returns why the command is unavailable.
    #[expect(
        clippy::too_many_lines,
        reason = "management commands share party and departure invariants"
    )]
    pub fn plan(
        &self,
        state: &GameState,
        relationships: &RelationshipRules,
        command: &CompanionCommand,
    ) -> Result<CompanionEvent, String> {
        if state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.outcome.is_none())
            && !matches!(
                command,
                CompanionCommand::SetControl { .. } | CompanionCommand::SetTactic { .. }
            )
        {
            return Err("companion management is unavailable during a duel".into());
        }
        if state.combat.as_ref().is_some_and(|combat| {
            combat.outcome.is_none()
                && (combat.pending_enemy_attack.is_some()
                    || combat.pending_enemy_spell.is_some()
                    || combat.pending_condition_resistance.is_some())
        }) {
            return Err("resolve the pending reaction first".into());
        }
        match command {
            CompanionCommand::StartConversation { conversation } => {
                let definition = self
                    .conversations
                    .get(conversation)
                    .ok_or("unknown companion conversation")?;
                if !Self::conversation_available(state, definition) {
                    return Err("this conversation is unavailable".into());
                }
                Ok(CompanionEvent::ConversationStarted {
                    conversation: conversation.clone(),
                    scene: definition.scene.clone(),
                })
            }
            CompanionCommand::Recruit { actor } => {
                let definition = self.definition(actor).ok_or("unknown companion")?;
                if definition.recruit_scene != state.active_scene
                    || !definition.recruit_when.iter().all(|condition| {
                        scene_condition_matches_with_relationships(state, condition, relationships)
                    })
                {
                    return Err("the companion cannot join here yet".into());
                }
                let previous = state
                    .companions
                    .records
                    .get(actor)
                    .map(|record| record.status);
                if matches!(
                    previous,
                    Some(CompanionStatus::Active | CompanionStatus::Departed)
                ) {
                    return Err("the companion is already active or has departed".into());
                }
                if state
                    .companions
                    .records
                    .values()
                    .filter(|record| record.status == CompanionStatus::Active)
                    .count()
                    >= 2
                {
                    return Err("the party already has two companions".into());
                }
                Ok(CompanionEvent::Recruited {
                    actor: actor.clone(),
                    returning: previous.is_some(),
                })
            }
            CompanionCommand::Reserve { actor } => {
                let record = state
                    .companions
                    .records
                    .get(actor)
                    .filter(|record| record.status == CompanionStatus::Active)
                    .ok_or("the companion is not active")?;
                if self
                    .definition(actor)
                    .and_then(|definition| definition.departure.as_ref())
                    .is_some_and(|policy| {
                        Self::departure_ready(state, relationships, actor, record, policy)
                    })
                {
                    return Err("the companion's departure must be resolved".into());
                }
                Ok(CompanionEvent::Reserved {
                    actor: actor.clone(),
                })
            }
            CompanionCommand::SetControl { actor, control } => {
                let record = state
                    .companions
                    .records
                    .get(actor)
                    .filter(|record| record.status != CompanionStatus::Departed)
                    .ok_or("the companion is not recruited")?;
                if record.control == *control {
                    return Err("the control mode is already selected".into());
                }
                Ok(CompanionEvent::ControlChanged {
                    actor: actor.clone(),
                    control: *control,
                })
            }
            CompanionCommand::SetTactic { actor, tactic } => {
                let record = state
                    .companions
                    .records
                    .get(actor)
                    .filter(|record| record.status != CompanionStatus::Departed)
                    .ok_or("the companion is not recruited")?;
                if record.tactic == *tactic
                    || !self
                        .definition(actor)
                        .is_some_and(|definition| definition.tactics.contains(tactic))
                {
                    return Err("the tactic is already selected or unsupported".into());
                }
                Ok(CompanionEvent::TacticChanged {
                    actor: actor.clone(),
                    tactic: *tactic,
                })
            }
            CompanionCommand::Approve { action } => {
                let approval = self
                    .approvals
                    .get(action)
                    .ok_or("unknown approval action")?;
                let relationship = relationships.plan(
                    state,
                    &RelationshipCommand::Interact {
                        action: action.clone(),
                    },
                )?;
                let RelationshipEvent::InteractionResolved { actor, .. } = &relationship else {
                    return Err("approval requires an interaction".into());
                };
                let record = state
                    .companions
                    .records
                    .get(actor)
                    .filter(|record| record.status != CompanionStatus::Departed)
                    .ok_or("the companion is not recruited")?;
                let loyalty = record.loyalty.saturating_add(approval.loyalty).clamp(-5, 5);
                let stress =
                    u8::try_from((i16::from(record.stress) + approval.stress).clamp(0, 100))
                        .map_err(|_| "invalid stress")?;
                Ok(CompanionEvent::ApprovalChanged {
                    action: action.clone(),
                    actor: actor.clone(),
                    previous_loyalty: record.loyalty,
                    loyalty,
                    previous_stress: record.stress,
                    stress,
                    relationship: Box::new(relationship),
                })
            }
            CompanionCommand::EvaluateDeparture { actor } => {
                let record = state
                    .companions
                    .records
                    .get(actor)
                    .filter(|record| record.status != CompanionStatus::Departed)
                    .ok_or("the companion is not recruited")?;
                let policy = self
                    .definition(actor)
                    .and_then(|definition| definition.departure.as_ref())
                    .ok_or("the companion has no departure policy")?;
                if Self::departure_ready(state, relationships, actor, record, policy) {
                    return Ok(CompanionEvent::Departed {
                        actor: actor.clone(),
                        scene: policy.scene.clone(),
                    });
                }
                if record.loyalty <= policy.loyalty_at_most && !record.warned {
                    return Ok(CompanionEvent::DepartureWarned {
                        actor: actor.clone(),
                    });
                }
                Err("no departure or warning is due".into())
            }
            CompanionCommand::WithForesight { .. }
            | CompanionCommand::ActDirect { .. }
            | CompanionCommand::ConfirmSuggested { .. }
            | CompanionCommand::ActAutonomous { .. } => Err("use the duel action resolver".into()),
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "companion events share one state reducer"
    )]
    pub(crate) fn apply(
        &self,
        state: &mut GameState,
        relationships: &RelationshipRules,
        inventory_rules: &crate::InventoryRules,
        event: &CompanionEvent,
    ) {
        match event {
            CompanionEvent::ConversationOffered {
                conversation,
                offer,
            } => {
                state
                    .companions
                    .conversations
                    .insert(conversation.clone(), offer.clone());
            }
            CompanionEvent::ConversationStarted { conversation, .. } => {
                state.companions.conversations.remove(conversation);
                state
                    .companions
                    .started_conversations
                    .insert(conversation.clone());
            }
            CompanionEvent::TurnResolved(turn) => {
                let foresight = match turn.command.as_ref() {
                    CompanionCommand::WithForesight { roll_index, .. } => Some(*roll_index),
                    _ => None,
                };
                if let Some(index) = foresight {
                    let Some(combat) = state.combat.as_mut() else {
                        return;
                    };
                    let Some(roll) = turn.attack.as_ref() else {
                        return;
                    };
                    let [die] = roll.dice.as_slice() else { return };
                    if combat.foresight_used_round == Some(combat.round)
                        || state.foresight_rolls.get(index) != Some(&die.value)
                    {
                        return;
                    }
                    state.foresight_rolls.remove(index);
                    combat.foresight_used_round = Some(combat.round);
                }
                match turn.action {
                    CompanionAction::MoveToward | CompanionAction::MoveToObjective => {
                        if let Some((_, current)) = turn.movement
                            && let Some(field) = state
                                .combat
                                .as_mut()
                                .and_then(|combat| combat.battlefield.as_mut())
                        {
                            field.positions.insert(
                                crate::BattlefieldActor::Companion(turn.actor.clone()),
                                current,
                            );
                        }
                    }
                    CompanionAction::Interact(index) => {
                        if let Some(combat) = state.combat.as_mut()
                            && let Some(interaction) = combat
                                .setup
                                .battlefield
                                .as_ref()
                                .and_then(|map| map.tactics.as_ref())
                                .and_then(|tactics| tactics.interactables.get(usize::from(index)))
                                .map(|item| item.id.clone())
                        {
                            if let Some(item) = combat.retrieval_item(&interaction).cloned() {
                                let Some(record) = state.companions.records.get_mut(&turn.actor)
                                else {
                                    return;
                                };
                                if record
                                    .inventory
                                    .add_stack(item, 1, &inventory_rules.for_companion())
                                    .is_err()
                                {
                                    return;
                                }
                            }
                            if let Some(field) = combat.battlefield.as_mut() {
                                field.disabled_interactables.insert(interaction);
                            }
                        }
                    }
                    CompanionAction::Strike => {
                        if let Some(combat) = state.combat.as_mut() {
                            combat.enemy_hp = turn.current_hp;
                            if turn.current_hp == 0 {
                                combat.set_life_state(
                                    crate::CombatTarget::Enemy,
                                    crate::CombatLifeState::Downed,
                                );
                            }
                        }
                    }
                    CompanionAction::Aid => {
                        if let Some(player) = state.player_character.as_mut() {
                            player.hp = turn.current_hp;
                        }
                        if let Some(level) = turn.spent_slot
                            && let Some(slot) = state
                                .companions
                                .records
                                .get_mut(&turn.actor)
                                .and_then(|record| record.spellcasting.slots.get_mut(&level))
                        {
                            slot.current = slot.current.saturating_sub(1).max(0);
                        }
                    }
                }
                let dice = turn
                    .attack
                    .iter()
                    .filter(|_| foresight.is_none())
                    .chain(turn.effect.iter())
                    .map(|roll| u64::try_from(roll.dice.len()).unwrap_or(u64::MAX))
                    .fold(0_u64, u64::saturating_add);
                state.rng_counter = state.rng_counter.saturating_add(dice);
                state.companions.acted.insert(turn.actor.clone());
            }
            CompanionEvent::Recruited { actor, returning } => {
                if *returning {
                    if let Some(record) = state.companions.records.get_mut(actor) {
                        record.status = CompanionStatus::Active;
                    }
                } else if let Some(definition) = self.definition(actor) {
                    state.companions.records.insert(
                        actor.clone(),
                        CompanionRecord {
                            status: CompanionStatus::Active,
                            loyalty: definition.loyalty,
                            stress: definition.stress,
                            control: definition.control,
                            tactic: definition.tactic,
                            inventory: definition.inventory.clone(),
                            equipment: definition.equipment.clone(),
                            spellcasting: definition.spellcasting.clone(),
                            warned: false,
                        },
                    );
                }
            }
            CompanionEvent::Reserved { actor } => {
                if let Some(record) = state.companions.records.get_mut(actor) {
                    record.status = CompanionStatus::Reserve;
                }
            }
            CompanionEvent::ControlChanged { actor, control } => {
                if let Some(record) = state.companions.records.get_mut(actor) {
                    record.control = *control;
                }
            }
            CompanionEvent::TacticChanged { actor, tactic } => {
                if let Some(record) = state.companions.records.get_mut(actor) {
                    record.tactic = *tactic;
                }
            }
            CompanionEvent::ApprovalChanged {
                actor,
                loyalty,
                stress,
                relationship,
                ..
            } => {
                relationships.apply(state, relationship);
                if let Some(record) = state.companions.records.get_mut(actor) {
                    record.loyalty = *loyalty;
                    record.stress = *stress;
                }
            }
            CompanionEvent::DepartureWarned { actor } => {
                if let Some(record) = state.companions.records.get_mut(actor) {
                    record.warned = true;
                }
            }
            CompanionEvent::Departed { actor, .. } => {
                if let Some(record) = state.companions.records.get_mut(actor) {
                    record.status = CompanionStatus::Departed;
                }
            }
        }
    }
}

impl CompanionEvent {
    pub(crate) fn command(&self) -> CompanionCommand {
        match self {
            Self::ConversationStarted { conversation, .. } => CompanionCommand::StartConversation {
                conversation: conversation.clone(),
            },
            Self::ConversationOffered { .. } => {
                unreachable!("offers are verified against their triggering events")
            }
            Self::TurnResolved(turn) => (*turn.command).clone(),
            Self::Recruited { actor, .. } => CompanionCommand::Recruit {
                actor: actor.clone(),
            },
            Self::Reserved { actor } => CompanionCommand::Reserve {
                actor: actor.clone(),
            },
            Self::ControlChanged { actor, control } => CompanionCommand::SetControl {
                actor: actor.clone(),
                control: *control,
            },
            Self::TacticChanged { actor, tactic } => CompanionCommand::SetTactic {
                actor: actor.clone(),
                tactic: *tactic,
            },
            Self::ApprovalChanged { action, .. } => CompanionCommand::Approve {
                action: action.clone(),
            },
            Self::DepartureWarned { actor } | Self::Departed { actor, .. } => {
                CompanionCommand::EvaluateDeparture {
                    actor: actor.clone(),
                }
            }
        }
    }
}
