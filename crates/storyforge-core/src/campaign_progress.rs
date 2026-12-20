use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{ContentId, GameEvent, GameState, QuestState};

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

/// Validated campaign progression rules.
#[derive(Debug, Clone, Default)]
pub struct CampaignRules {
    definition: Option<Box<CampaignDefinition>>,
}

impl CampaignRules {
    /// Validates identifiers, ranges, and references in an authored definition.
    ///
    /// # Errors
    /// Returns a diagnostic when the definition cannot be used safely.
    pub fn new(definition: CampaignDefinition) -> Result<Self, String> {
        if definition.arcs.is_empty() {
            return Err("a campaign needs at least one arc".into());
        }
        let mut ids = BTreeSet::new();
        let mut packs = BTreeSet::new();
        let mut scenes = BTreeSet::new();
        let mut locations = BTreeSet::new();
        for pack in &definition.location_packs {
            if !packs.insert(&pack.id)
                || pack.scenes.iter().any(|scene| !scenes.insert(scene))
                || pack
                    .locations
                    .iter()
                    .any(|location| !locations.insert(location))
            {
                return Err(format!(
                    "invalid or overlapping location pack `{}`",
                    pack.id
                ));
            }
        }
        for (index, arc) in definition.arcs.iter().enumerate() {
            if !ids.insert(&arc.id)
                || arc.title.trim().is_empty()
                || arc.minimum_level == 0
                || arc.maximum_level < arc.minimum_level
                || (index > 0 && definition.arcs[index - 1].maximum_level >= arc.minimum_level)
                || arc.location_packs.iter().any(|pack| !packs.contains(pack))
            {
                return Err(format!("invalid or overlapping arc `{}`", arc.id));
            }
        }
        let mut pressure_ids = BTreeSet::new();
        for pressure in &definition.pressures {
            if !pressure_ids.insert(&pressure.id)
                || pressure.title.trim().is_empty()
                || !(pressure.minimum..=pressure.maximum).contains(&pressure.initial)
                || !valid_thresholds(pressure)
            {
                return Err(format!("invalid pressure `{}`", pressure.id));
            }
        }
        let mut decision_ids = BTreeSet::new();
        for decision in &definition.decisions {
            let mut changed = BTreeSet::new();
            if !decision_ids.insert(&decision.id)
                || !definition.arcs.iter().any(|arc| arc.id == decision.arc)
                || decision.summary.trim().is_empty()
                || decision.pressures.iter().any(|effect| {
                    !pressure_ids.contains(&effect.pressure) || !changed.insert(&effect.pressure)
                })
            {
                return Err(format!("invalid decision `{}`", decision.id));
            }
        }
        let valid_condition = |condition: &CampaignCondition| match condition {
            CampaignCondition::DecisionRecorded(id) => decision_ids.contains(id),
            CampaignCondition::PressureAtLeast { pressure, .. }
            | CampaignCondition::PressureAtMost { pressure, .. } => pressure_ids.contains(pressure),
            CampaignCondition::FlagAtLeast { key, .. } => !key.trim().is_empty(),
            CampaignCondition::QuestState { .. }
            | CampaignCondition::CompanionStatus { .. }
            | CampaignCondition::ConversationStarted(_) => true,
        };
        for arc in &definition.arcs {
            let mut factions = BTreeSet::new();
            if arc
                .enter_when
                .iter()
                .chain(&arc.complete_when)
                .any(|c| !valid_condition(c))
                || arc.faction_variants.iter().any(|variant| {
                    !factions.insert(&variant.faction)
                        || variant.when.iter().any(|c| !valid_condition(c))
                })
            {
                return Err(format!(
                    "invalid conditions or faction variants for arc `{}`",
                    arc.id
                ));
            }
        }
        crate::ending::validate_endings(&definition.endings)?;
        for ending in &definition.endings {
            for condition in &ending.eligible_when {
                if !valid_condition(condition) {
                    return Err(format!("invalid condition for ending `{}`", ending.id));
                }
            }
        }
        Ok(Self {
            definition: Some(Box::new(definition)),
        })
    }

    /// Returns the authored definitions when progression is enabled.
    #[must_use]
    pub fn definition(&self) -> Option<&CampaignDefinition> {
        self.definition.as_deref()
    }

    /// Installs initial progress for an opted-in campaign once.
    pub fn initialize(&self, state: &mut GameState) {
        let Some(definition) = &self.definition else {
            return;
        };
        let Some(arc) = definition.arcs.first() else {
            return;
        };
        if state.campaign.is_none() {
            state.campaign = Some(Box::new(CampaignProgress {
                active_arc: arc.id.clone(),
                completed_arcs: Vec::new(),
                world_phase: arc.world_phase.clone(),
                pressures: definition
                    .pressures
                    .iter()
                    .map(|p| (p.id.clone(), p.initial))
                    .collect(),
                decisions: Vec::new(),
                unlocked_packs: arc.location_packs.iter().cloned().collect(),
                pack_fingerprints: definition
                    .location_packs
                    .iter()
                    .filter(|pack| arc.location_packs.contains(&pack.id))
                    .map(|pack| (pack.id.clone(), pack.fingerprint.clone()))
                    .collect(),
                pending: None,
                ending_candidates: Vec::new(),
                ending: None,
            }));
        }
    }

    /// Returns commands the player can currently select.
    #[must_use]
    pub fn available_commands(&self, state: &GameState) -> Vec<CampaignCommand> {
        if state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.outcome.is_none())
        {
            return Vec::new();
        }
        let Some(definition) = &self.definition else {
            return Vec::new();
        };
        let Some(progress) = &state.campaign else {
            return Vec::new();
        };
        if progress.ending.is_some() {
            return Vec::new();
        }
        if let Some(preview) = &progress.pending {
            let mut commands = vec![CampaignCommand::CancelTransition];
            if preview.blockers.is_empty() {
                commands.insert(0, CampaignCommand::ConfirmTransition);
            }
            return commands;
        }
        let mut commands: Vec<_> = definition
            .decisions
            .iter()
            .filter(|d| {
                d.arc == progress.active_arc
                    && d.scene == state.active_scene
                    && !progress.decisions.iter().any(|record| {
                        record.id == d.id
                            || d.exclusive_group.as_ref().is_some_and(|group| {
                                definition.decisions.iter().any(|other| {
                                    other.id == record.id
                                        && other.exclusive_group.as_ref() == Some(group)
                                })
                            })
                    })
            })
            .map(|d| CampaignCommand::RecordDecision {
                decision: d.id.clone(),
            })
            .collect();
        if self.transition_preview(state).is_some() {
            commands.push(CampaignCommand::BeginTransition);
        }
        if definition
            .arcs
            .last()
            .is_some_and(|arc| arc.id == progress.active_arc)
            && definition
                .endings
                .iter()
                .any(|ending| ending.scene == state.active_scene)
        {
            commands.push(CampaignCommand::EvaluateEndings);
            let candidates = crate::ending::candidates(&definition.endings, state, progress);
            if candidates == progress.ending_candidates {
                commands.extend(
                    candidates
                        .into_iter()
                        .map(|ending| CampaignCommand::ChooseEnding { ending }),
                );
            }
        }
        commands
    }

    /// Returns the next transition preview from an eligible safe scene.
    #[must_use]
    pub fn transition_preview(&self, state: &GameState) -> Option<ArcTransitionPreview> {
        let definition = self.definition.as_ref()?;
        let progress = state.campaign.as_ref()?;
        let index = definition
            .arcs
            .iter()
            .position(|arc| arc.id == progress.active_arc)?;
        let current = &definition.arcs[index];
        let next = definition.arcs.get(index + 1)?;
        if !current.safe_scenes.contains(&state.active_scene)
            || state
                .combat
                .as_ref()
                .is_some_and(|combat| combat.outcome.is_none())
        {
            return None;
        }
        let mut blockers = Vec::new();
        let mut companion_conversations = Vec::new();
        let level = state
            .player_character
            .as_ref()
            .map_or(0, |character| character.level);
        if !(next.minimum_level..=next.maximum_level).contains(&level) {
            blockers.push(format!(
                "Requires level {} through {}.",
                next.minimum_level, next.maximum_level
            ));
        }
        for condition in current.complete_when.iter().chain(&next.enter_when) {
            if !condition_met(state, progress, condition) {
                blockers.push(condition_description(condition));
                if let CampaignCondition::ConversationStarted(conversation) = condition {
                    companion_conversations.push(conversation.clone());
                }
            }
        }
        Some(ArcTransitionPreview {
            source: current.id.clone(),
            destination: next.id.clone(),
            blockers,
            packs: next
                .location_packs
                .iter()
                .filter(|pack| !progress.unlocked_packs.contains(*pack))
                .cloned()
                .collect(),
            companion_conversations,
            faction_leaders: next
                .faction_variants
                .iter()
                .filter(|variant| {
                    variant
                        .when
                        .iter()
                        .all(|condition| condition_met(state, progress, condition))
                })
                .cloned()
                .collect(),
        })
    }

    /// Plans a command without mutating gameplay state.
    ///
    /// # Errors
    /// Returns a reason when the command is unavailable or its preview is stale.
    pub fn plan(
        &self,
        state: &GameState,
        command: &CampaignCommand,
    ) -> Result<Vec<GameEvent>, String> {
        let definition = self
            .definition
            .as_ref()
            .ok_or("campaign progression is not configured")?;
        let progress = state
            .campaign
            .as_ref()
            .ok_or("campaign progress is not initialized")?;
        if !self.available_commands(state).contains(command) {
            return Err("the campaign action is unavailable here".into());
        }
        let mut changes = Vec::new();
        let mut scene = None;
        match command {
            CampaignCommand::RecordDecision { decision } => {
                changes.extend(decision_changes(
                    definition, progress, state.turn, decision,
                )?);
            }
            CampaignCommand::BeginTransition => changes.push(CampaignChange::TransitionPreviewed(
                self.transition_preview(state)
                    .ok_or("no transition is available")?,
            )),
            CampaignCommand::CancelTransition => changes.push(CampaignChange::TransitionCancelled),
            CampaignCommand::EvaluateEndings => changes.push(CampaignChange::EndingsEvaluated(
                crate::ending::candidates(&definition.endings, state, progress),
            )),
            CampaignCommand::ChooseEnding { ending } => {
                let authored = definition
                    .endings
                    .iter()
                    .find(|entry| entry.id == *ending)
                    .ok_or("unknown ending")?;
                changes.push(CampaignChange::ArcCompleted(progress.active_arc.clone()));
                changes.push(CampaignChange::EndingChosen(crate::ending::resolve(
                    authored, state,
                )));
                scene = Some(authored.final_scene.clone());
            }
            CampaignCommand::ConfirmTransition => {
                let preview = progress
                    .pending
                    .as_ref()
                    .ok_or("no transition was previewed")?;
                if self.transition_preview(state).as_ref() != Some(preview)
                    || !preview.blockers.is_empty()
                {
                    return Err("the transition preview has changed".into());
                }
                let next = definition
                    .arcs
                    .iter()
                    .find(|arc| arc.id == preview.destination)
                    .ok_or("unknown destination arc")?;
                changes.push(CampaignChange::ArcCompleted(progress.active_arc.clone()));
                changes.push(CampaignChange::ArcChanged {
                    previous: progress.active_arc.clone(),
                    current: next.id.clone(),
                });
                changes.push(CampaignChange::WorldPhaseChanged {
                    previous: progress.world_phase.clone(),
                    current: next.world_phase.clone(),
                });
                for id in &preview.packs {
                    let pack = definition
                        .location_packs
                        .iter()
                        .find(|pack| pack.id == *id)
                        .ok_or("unknown location pack")?;
                    changes.push(CampaignChange::PackUnlocked {
                        pack: id.clone(),
                        fingerprint: pack.fingerprint.clone(),
                    });
                }
                for variant in &preview.faction_leaders {
                    changes.push(CampaignChange::FactionLeaderChanged {
                        faction: variant.faction.clone(),
                        previous: state.factions.leaders.get(&variant.faction).cloned(),
                        current: variant.leader.clone(),
                    });
                }
                changes.push(CampaignChange::TransitionCancelled);
                scene = Some(next.entry_scene.clone());
            }
        }
        let mut events = vec![GameEvent::Campaign(Box::new(CampaignEvent {
            command: command.clone(),
            changes,
        }))];
        if let Some(to) = scene {
            events.push(GameEvent::SceneEntered {
                from: state.active_scene.clone(),
                to,
            });
        }
        Ok(events)
    }

    pub(crate) fn apply(state: &mut GameState, event: &CampaignEvent) {
        let Some(progress) = state.campaign.as_mut() else {
            return;
        };
        for change in &event.changes {
            match change {
                CampaignChange::DecisionRecorded(record) => progress.decisions.push(record.clone()),
                CampaignChange::PressureChanged {
                    pressure, current, ..
                } => {
                    progress.pressures.insert(pressure.clone(), *current);
                }
                CampaignChange::TransitionPreviewed(preview) => {
                    progress.pending = Some(preview.clone());
                }
                CampaignChange::TransitionCancelled => progress.pending = None,
                CampaignChange::ArcCompleted(arc) => progress.completed_arcs.push(arc.clone()),
                CampaignChange::ArcChanged { current, .. } => progress.active_arc = current.clone(),
                CampaignChange::WorldPhaseChanged { current, .. } => {
                    progress.world_phase = current.clone();
                }
                CampaignChange::PackUnlocked { pack, fingerprint } => {
                    progress.unlocked_packs.insert(pack.clone());
                    progress
                        .pack_fingerprints
                        .insert(pack.clone(), fingerprint.clone());
                }
                CampaignChange::FactionLeaderChanged {
                    faction, current, ..
                } => {
                    state
                        .factions
                        .leaders
                        .insert(faction.clone(), current.clone());
                }
                CampaignChange::EndingsEvaluated(candidates) => {
                    progress.ending_candidates.clone_from(candidates);
                }
                CampaignChange::EndingChosen(ending) => {
                    progress.ending = Some(ending.clone());
                }
                CampaignChange::ThresholdEntered { .. }
                | CampaignChange::ThresholdExited { .. } => {}
            }
        }
    }

    /// Checks whether a scene or location belongs to a currently unlocked pack.
    #[must_use]
    pub fn content_available(&self, state: &GameState, id: &ContentId) -> bool {
        let Some(definition) = &self.definition else {
            return true;
        };
        let Some(pack) = definition
            .location_packs
            .iter()
            .find(|pack| pack.scenes.contains(id) || pack.locations.contains(id))
        else {
            return true;
        };
        state
            .campaign
            .as_ref()
            .is_some_and(|progress| progress.unlocked_packs.contains(&pack.id))
    }

    /// Checks saved pack fingerprints against the currently loaded definitions.
    ///
    /// # Errors
    /// Returns the first missing or changed pack identifier.
    pub fn validate_saved_packs(&self, state: &GameState) -> Result<(), ContentId> {
        let Some(progress) = &state.campaign else {
            return Ok(());
        };
        for id in &progress.unlocked_packs {
            let found = self.definition.as_ref().and_then(|definition| {
                definition.location_packs.iter().find(|pack| pack.id == *id)
            });
            if found
                .is_none_or(|pack| progress.pack_fingerprints.get(id) != Some(&pack.fingerprint))
            {
                return Err(id.clone());
            }
        }
        Ok(())
    }
}

fn decision_changes(
    definition: &CampaignDefinition,
    progress: &CampaignProgress,
    turn: u64,
    decision: &ContentId,
) -> Result<Vec<CampaignChange>, String> {
    let authored = definition
        .decisions
        .iter()
        .find(|d| d.id == *decision)
        .ok_or("unknown decision")?;
    let mut changes = vec![CampaignChange::DecisionRecorded(DecisionRecord {
        id: decision.clone(),
        arc: progress.active_arc.clone(),
        source_turn: turn,
        summary: authored.summary.clone(),
        tags: authored.tags.clone(),
    })];
    for effect in &authored.pressures {
        let pressure = definition
            .pressures
            .iter()
            .find(|p| p.id == effect.pressure)
            .ok_or("unknown pressure")?;
        let previous = *progress
            .pressures
            .get(&pressure.id)
            .ok_or("missing pressure")?;
        let current = i16::try_from(
            (i32::from(previous) + i32::from(effect.amount))
                .clamp(i32::from(pressure.minimum), i32::from(pressure.maximum)),
        )
        .map_err(|_| "pressure is outside its supported range")?;
        changes.push(CampaignChange::PressureChanged {
            pressure: pressure.id.clone(),
            previous,
            requested: effect.amount,
            current,
            reason: decision.clone(),
        });
        let old = threshold_at(pressure, previous);
        let new = threshold_at(pressure, current);
        if old != new {
            if let Some(id) = old {
                changes.push(CampaignChange::ThresholdExited {
                    pressure: pressure.id.clone(),
                    threshold: id.clone(),
                });
            }
            if let Some(id) = new {
                changes.push(CampaignChange::ThresholdEntered {
                    pressure: pressure.id.clone(),
                    threshold: id.clone(),
                });
            }
        }
    }
    Ok(changes)
}

fn threshold_at(pressure: &PressureDefinition, value: i16) -> Option<&ContentId> {
    pressure
        .thresholds
        .iter()
        .find(|t| (t.minimum..=t.maximum).contains(&value))
        .map(|t| &t.id)
}

fn valid_thresholds(pressure: &PressureDefinition) -> bool {
    if pressure.thresholds.is_empty() {
        return true;
    }
    let mut ranges: Vec<_> = pressure.thresholds.iter().collect();
    ranges.sort_by_key(|range| range.minimum);
    let mut ids = BTreeSet::new();
    let mut next = i32::from(pressure.minimum);
    for range in ranges {
        if !ids.insert(&range.id)
            || i32::from(range.minimum) != next
            || range.maximum < range.minimum
        {
            return false;
        }
        next = i32::from(range.maximum) + 1;
    }
    next == i32::from(pressure.maximum) + 1
}

pub(crate) fn condition_met(
    state: &GameState,
    progress: &CampaignProgress,
    condition: &CampaignCondition,
) -> bool {
    match condition {
        CampaignCondition::FlagAtLeast { key, value } => {
            state.flags.get(key).copied().unwrap_or(0) >= *value
        }
        CampaignCondition::DecisionRecorded(id) => {
            progress.decisions.iter().any(|record| record.id == *id)
        }
        CampaignCondition::PressureAtLeast { pressure, minimum } => progress
            .pressures
            .get(pressure)
            .is_some_and(|value| value >= minimum),
        CampaignCondition::PressureAtMost { pressure, maximum } => progress
            .pressures
            .get(pressure)
            .is_some_and(|value| value <= maximum),
        CampaignCondition::QuestState {
            quest,
            state: required,
        } => state
            .quests
            .get(quest)
            .is_some_and(|progress| progress.state == *required),
        CampaignCondition::CompanionStatus { actor, status } => state
            .companions
            .records
            .get(actor)
            .is_some_and(|record| record.status == *status),
        CampaignCondition::ConversationStarted(id) => {
            state.companions.started_conversations.contains(id)
        }
    }
}

fn condition_description(condition: &CampaignCondition) -> String {
    match condition {
        CampaignCondition::FlagAtLeast { key, value } => {
            format!("Requires {key} at {value} or above.")
        }
        CampaignCondition::DecisionRecorded(id) => format!("Requires decision {id}."),
        CampaignCondition::PressureAtLeast { pressure, minimum } => {
            format!("Requires {pressure} at {minimum} or above.")
        }
        CampaignCondition::PressureAtMost { pressure, maximum } => {
            format!("Requires {pressure} at {maximum} or below.")
        }
        CampaignCondition::QuestState { quest, state } => {
            format!("Requires quest {quest} to be {state:?}.")
        }
        CampaignCondition::CompanionStatus { actor, status } => {
            format!("Requires {actor} to be {status:?}.")
        }
        CampaignCondition::ConversationStarted(id) => format!("Requires conversation {id}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Ability, AbilityScores, CastingStyle, GameCommand, GameEngine, PlayerCharacter,
        SpellSlotState, SpellcastingState,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn definition() -> CampaignDefinition {
        let arcs = (1..=3)
            .map(|level| CampaignArc {
                id: id(&format!("test.arc.{level}")),
                title: format!("Arc {level}"),
                minimum_level: level,
                maximum_level: level,
                entry_scene: id(&format!("test.scene.{level}")),
                world_phase: id(&format!("test.phase.{level}")),
                location_packs: vec![id(&format!("test.pack.{level}"))],
                safe_scenes: vec![id(&format!("test.scene.{level}"))],
                complete_when: if level < 3 {
                    vec![CampaignCondition::DecisionRecorded(id(&format!(
                        "test.decision.{level}"
                    )))]
                } else {
                    Vec::new()
                },
                enter_when: Vec::new(),
                faction_variants: Vec::new(),
            })
            .collect();
        CampaignDefinition {
            arcs,
            endings: Vec::new(),
            location_packs: (1..=3)
                .map(|level| CampaignLocationPack {
                    id: id(&format!("test.pack.{level}")),
                    scenes: vec![id(&format!("test.scene.{level}"))],
                    locations: Vec::new(),
                    fingerprint: format!("fingerprint-{level}"),
                })
                .collect(),
            pressures: vec![PressureDefinition {
                id: id("test.pressure"),
                title: "Stability".into(),
                minimum: 0,
                maximum: 100,
                initial: 45,
                thresholds: vec![
                    PressureThreshold {
                        id: id("test.low"),
                        minimum: 0,
                        maximum: 49,
                    },
                    PressureThreshold {
                        id: id("test.high"),
                        minimum: 50,
                        maximum: 100,
                    },
                ],
            }],
            decisions: (1..=2)
                .map(|level| DecisionDefinition {
                    id: id(&format!("test.decision.{level}")),
                    arc: id(&format!("test.arc.{level}")),
                    scene: id(&format!("test.scene.{level}")),
                    summary: format!("Decision {level}"),
                    exclusive_group: None,
                    tags: vec!["watch".into()],
                    pressures: vec![PressureEffect {
                        pressure: id("test.pressure"),
                        amount: 80,
                    }],
                })
                .collect(),
        }
    }

    fn character() -> PlayerCharacter {
        PlayerCharacter {
            name: "Mira".into(),
            pronouns: "they".into(),
            level: 1,
            experience: 0,
            abilities: AbilityScores {
                strength: 10,
                dexterity: 10,
                constitution: 10,
                intelligence: 10,
                wisdom: 10,
                charisma: 10,
            },
            background: id("test.background"),
            casting_style: CastingStyle::Intellect,
            study_interest: id("test.study"),
            affiliation: id("test.affiliation"),
            equipment_package: id("test.equipment"),
            wand: id("test.wand"),
            companion: id("test.companion"),
            traits: Vec::new(),
            skill_proficiencies: Vec::new(),
            hp: 10,
            spellcasting: SpellcastingState {
                casting_ability: Ability::Intelligence,
                known_cantrips: Vec::new(),
                known_spells: Vec::new(),
                prepared_spells: Vec::new(),
                slots: [SpellSlotState {
                    remaining: 0,
                    maximum: 0,
                }; 9],
            },
        }
    }

    fn send(engine: &mut GameEngine, command: CampaignCommand) -> Vec<GameEvent> {
        engine.dispatch(GameCommand::Campaign(Box::new(command)))
    }

    #[test]
    fn validates_pressure_ranges_and_references() {
        let mut invalid = definition();
        invalid.pressures[0].thresholds[1].minimum = 49;
        assert!(CampaignRules::new(invalid).is_err());
        let mut invalid = definition();
        invalid.decisions[0].pressures[0].pressure = id("test.missing");
        assert!(CampaignRules::new(invalid).is_err());
        let mut invalid = definition();
        invalid.arcs[0].complete_when =
            vec![CampaignCondition::DecisionRecorded(id("test.missing"))];
        assert!(CampaignRules::new(invalid).is_err());
        let mut invalid = definition();
        invalid.arcs[1].minimum_level = 1;
        assert!(CampaignRules::new(invalid).is_err());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the regression follows a decision through replay, save, and two transitions"
    )]
    fn transitions_require_decisions_and_level_and_replay_after_resume() {
        let rules = CampaignRules::new(definition()).unwrap();
        let mut state = GameState::new(id("test.scene.1"));
        state.player_character = Some(character());
        let mut engine = GameEngine::new(state, 42).with_campaign_rules(rules.clone());
        let events = send(&mut engine, CampaignCommand::BeginTransition);
        assert!(matches!(events.first(), Some(GameEvent::Campaign(_))));
        assert_eq!(
            engine
                .state()
                .campaign
                .as_ref()
                .unwrap()
                .pending
                .as_ref()
                .unwrap()
                .blockers
                .len(),
            2
        );
        assert!(matches!(
            send(&mut engine, CampaignCommand::ConfirmTransition).first(),
            Some(GameEvent::CommandRejected { .. })
        ));
        send(&mut engine, CampaignCommand::CancelTransition);
        let before = engine.state().clone();
        let events = send(
            &mut engine,
            CampaignCommand::RecordDecision {
                decision: id("test.decision.1"),
            },
        );
        let GameEvent::Campaign(event) = &events[0] else {
            panic!("expected campaign event")
        };
        assert!(
            event
                .changes
                .iter()
                .any(|change| matches!(change, CampaignChange::ThresholdExited { .. }))
        );
        assert!(
            event
                .changes
                .iter()
                .any(|change| matches!(change, CampaignChange::ThresholdEntered { .. }))
        );
        assert_eq!(
            engine.state().campaign.as_ref().unwrap().pressures[&id("test.pressure")],
            100
        );
        assert!(matches!(
            send(
                &mut engine,
                CampaignCommand::RecordDecision {
                    decision: id("test.decision.1")
                }
            )
            .first(),
            Some(GameEvent::CommandRejected { .. })
        ));
        let replay = |state: &mut GameState, events: &[GameEvent]| {
            crate::apply_events_with_campaign_rules(
                state,
                events,
                &crate::InventoryRules::default(),
                &crate::LootRules::default(),
                &crate::RulesetCatalog::default(),
                &crate::MagicRules::default(),
                &crate::CraftingRules::default(),
                None,
                &crate::QuestRules::default(),
                &crate::SocialRules::default(),
                &rules,
            );
        };
        let mut replayed = before.clone();
        replay(&mut replayed, &events);
        assert_eq!(replayed.campaign, engine.state().campaign);
        let mut forged = events.clone();
        if let GameEvent::Campaign(event) = &mut forged[0] {
            event.changes.clear();
        }
        let mut unchanged = before.clone();
        replay(&mut unchanged, &forged);
        assert_eq!(unchanged, before);

        let mut ready = engine.state().clone();
        ready.player_character.as_mut().unwrap().level = 2;
        let mut engine = GameEngine::new(ready, 42).with_campaign_rules(rules.clone());
        send(&mut engine, CampaignCommand::BeginTransition);
        let saved: GameState = ron::from_str(&ron::to_string(engine.state()).unwrap()).unwrap();
        let mut resumed = GameEngine::new(saved.clone(), 42).with_campaign_rules(rules.clone());
        let confirmed = send(&mut resumed, CampaignCommand::ConfirmTransition);
        let mut replayed = saved;
        replay(&mut replayed, &confirmed);
        assert_eq!(replayed.campaign, resumed.state().campaign);
        assert_eq!(replayed.active_scene, id("test.scene.2"));
        assert!(matches!(
            send(&mut resumed, CampaignCommand::ConfirmTransition).first(),
            Some(GameEvent::CommandRejected { .. })
        ));
        send(
            &mut resumed,
            CampaignCommand::RecordDecision {
                decision: id("test.decision.2"),
            },
        );
        let mut next = resumed.state().clone();
        next.player_character.as_mut().unwrap().level = 3;
        let mut next = GameEngine::new(next, 42).with_campaign_rules(rules);
        send(&mut next, CampaignCommand::BeginTransition);
        send(&mut next, CampaignCommand::ConfirmTransition);
        assert_eq!(next.state().active_scene, id("test.scene.3"));
        let progress = next.state().campaign.as_ref().unwrap();
        assert_eq!(progress.completed_arcs.len(), 2);
        assert_eq!(progress.decisions.len(), 2);
        assert_eq!(progress.unlocked_packs.len(), 3);
    }
}
