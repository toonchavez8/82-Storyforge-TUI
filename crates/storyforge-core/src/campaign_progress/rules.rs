//! Validates and advances authored multi-arc campaign progress.

use std::collections::BTreeSet;

use super::models::{
    ArcTransitionPreview, CampaignChange, CampaignCommand, CampaignCondition, CampaignDefinition,
    CampaignEvent, CampaignProgress, DecisionRecord, PressureDefinition,
};
use crate::{ContentId, GameEvent, GameState};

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
