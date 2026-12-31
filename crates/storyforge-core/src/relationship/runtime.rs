//! Plan and apply validated relationship interactions.
//!
//! Runtime checks stay beside the transition logic so scene presence,
//! memory timing, gift, and milestone rules remain explicit and replayable.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    ActorDefinition, ActorState, AttitudeBand, Memory, MemoryDefinition, MemoryRepeat,
    RelationshipAction, RelationshipAxis, RelationshipCommand, RelationshipEvent,
    RelationshipRules, VeelaCharmTarget, VisibleAura,
};
use crate::{ContentId, GameState};

impl RelationshipRules {
    /// Previews a relationship command using the active inventory rules.
    ///
    /// # Errors
    /// Returns the first unmet requirement for the requested interaction.
    pub fn plan_with_inventory(
        &self,
        state: &GameState,
        command: &RelationshipCommand,
        inventory: &crate::InventoryRules,
    ) -> Result<RelationshipEvent, String> {
        if let RelationshipCommand::GiveGift { actor, item } = command {
            return self
                .plan_gift(state, actor, item, inventory)
                .map(|gift| RelationshipEvent::GiftGiven(Box::new(gift)));
        }
        self.plan(state, command)
    }

    /// Builds the runtime catalog and validates local references and ranges.
    ///
    /// # Errors
    /// Returns a diagnostic for duplicate IDs, invalid profiles, or missing references.
    pub fn new(
        actors: Vec<ActorDefinition>,
        memories: Vec<MemoryDefinition>,
        actions: Vec<RelationshipAction>,
    ) -> Result<Self, String> {
        let mut rules = Self::default();
        for actor in actors {
            if actor.name.trim().is_empty()
                || actor.pronouns.trim().is_empty()
                || actor
                    .relationship
                    .values()
                    .any(|value| !(-5..=5).contains(value))
                || !actor.attitude.validate()
            {
                return Err(format!("invalid actor `{}`", actor.id));
            }
            let id = actor.id.clone();
            if rules.actors.insert(id.clone(), actor).is_some() {
                return Err(format!("duplicate actor `{id}`"));
            }
        }
        for memory in memories {
            if memory.summary.trim().is_empty()
                || matches!(memory.repeat, MemoryRepeat::AfterMinutes(0))
                || memory.expires_after_minutes == Some(0)
            {
                return Err(format!("invalid memory `{}`", memory.id));
            }
            let id = memory.id.clone();
            if rules.memories.insert(id.clone(), memory).is_some() {
                return Err(format!("duplicate memory `{id}`"));
            }
        }
        for action in actions {
            if action.label.trim().is_empty()
                || action.amount == 0
                || !(-10..=10).contains(&action.amount)
                || !rules.actors.contains_key(&action.actor)
                || !rules.memories.contains_key(&action.memory)
            {
                return Err(format!("invalid relationship action `{}`", action.id));
            }
            let id = action.id.clone();
            if rules.actions.insert(id.clone(), action).is_some() {
                return Err(format!("duplicate relationship action `{id}`"));
            }
        }
        Ok(rules)
    }

    /// Looks up an actor's immutable definition.
    #[must_use]
    pub fn actor(&self, id: &ContentId) -> Option<&ActorDefinition> {
        self.actors.get(id)
    }

    /// Iterates actors in stable ID order.
    pub fn actors(&self) -> impl Iterator<Item = &ActorDefinition> {
        self.actors.values()
    }

    /// Iterates authored actions in stable ID order.
    pub fn actions(&self) -> impl Iterator<Item = &RelationshipAction> {
        self.actions.values()
    }

    /// Iterates campaign-authored actors eligible for an out-of-duel charm.
    pub fn veela_charm_targets(&self) -> impl Iterator<Item = &VeelaCharmTarget> {
        self.veela_charm_targets.values()
    }

    /// Adds explicit actor eligibility and save modifiers for non-duel Veela Charm.
    ///
    /// # Errors
    /// Returns a diagnostic when a profile targets an unknown or repeated actor,
    /// or when its saving throw modifier is outside the supported range.
    pub fn with_veela_charm_targets(
        mut self,
        targets: Vec<VeelaCharmTarget>,
    ) -> Result<Self, String> {
        for target in targets {
            if !self.actors.contains_key(&target.actor)
                || !(-20..=20).contains(&target.wisdom_save_modifier)
            {
                return Err(format!(
                    "invalid Veela Charm target profile for `{}`",
                    target.actor
                ));
            }
            let actor = target.actor.clone();
            if self
                .veela_charm_targets
                .insert(actor.clone(), target)
                .is_some()
            {
                return Err(format!(
                    "duplicate Veela Charm target profile for `{actor}`"
                ));
            }
        }
        Ok(self)
    }

    /// Returns an actor's current axes, including authored starting values before interaction.
    #[must_use]
    pub fn relationship(
        &self,
        state: &GameState,
        actor: &ContentId,
    ) -> Option<BTreeMap<RelationshipAxis, i8>> {
        let definition = self.actor(actor)?;
        Some(state.relationships.actors.get(actor).map_or_else(
            || definition.relationship.clone(),
            |entry| entry.relationship.clone(),
        ))
    }

    /// Derives the actor's attitude from the current relationship or starting values.
    #[must_use]
    pub fn attitude(&self, state: &GameState, actor: &ContentId) -> Option<AttitudeBand> {
        if self.veela_charm_is_active(state, actor) {
            return Some(AttitudeBand::Warm);
        }
        let axes = self.relationship(state, actor)?;
        let profile = &self.actor(actor)?.attitude;
        profile.band(profile.score(&axes)?)
    }

    /// Returns whether the actor's saved Veela Charm effect is active at the world clock.
    #[must_use]
    pub fn veela_charm_is_active(&self, state: &GameState, actor: &ContentId) -> bool {
        let now = world_minute(state);
        state.relationships.actors.get(actor).is_some_and(|entry| {
            entry
                .veela_charms
                .iter()
                .any(|record| charm_active(record, now))
        })
    }

    /// Returns whether the actor knows the player used Veela Charm after an effect ended.
    #[must_use]
    pub fn actor_knows_veela_charm(&self, state: &GameState, actor: &ContentId) -> bool {
        let now = world_minute(state);
        state.relationships.actors.get(actor).is_some_and(|entry| {
            entry.veela_charms.iter().any(|record| {
                now >= record.applied_at_minute
                    && (record.ended_at_minute.is_some_and(|ended| now >= ended)
                        || now >= record.expires_at_minute)
            })
        })
    }

    /// Returns the remaining whole world minutes for the actor's active charm.
    #[must_use]
    pub fn veela_charm_minutes_remaining(
        &self,
        state: &GameState,
        actor: &ContentId,
    ) -> Option<u64> {
        let now = world_minute(state);
        state
            .relationships
            .actors
            .get(actor)?
            .veela_charms
            .iter()
            .filter(|record| charm_active(record, now))
            .map(|record| {
                record
                    .ended_at_minute
                    .map_or(record.expires_at_minute, |ended| {
                        record.expires_at_minute.min(ended)
                    })
                    .saturating_sub(now)
            })
            .max()
    }

    /// Builds the saved transition that ends an active charm after positive damage.
    #[must_use]
    pub(crate) fn charm_ended_by_harm(
        state: &GameState,
        actor: &ContentId,
        source: super::VeelaCharmHarmSource,
    ) -> Option<RelationshipEvent> {
        let previous_charms = state.relationships.actors.get(actor)?.veela_charms.clone();
        let now = world_minute(state);
        let mut current_charms = previous_charms.clone();
        let mut ended_active_charm = false;
        for charm in &mut current_charms {
            if charm_active(charm, now) {
                charm.ended_at_minute = Some(now);
                ended_active_charm = true;
            }
        }
        ended_active_charm.then(|| RelationshipEvent::VeelaCharmEndedByHarm {
            actor: actor.clone(),
            source,
            previous_charms,
            current_charms,
        })
    }

    pub(crate) fn visible_auras(
        &self,
        state: &GameState,
        world: &crate::simulation::LivingWorldDefinition,
    ) -> Vec<VisibleAura> {
        let mut present = self
            .actions()
            .filter(|action| action.scene == state.active_scene)
            .map(|action| action.actor.clone())
            .collect::<BTreeSet<_>>();
        if state.world.is_some() {
            present.extend(
                world
                    .schedules
                    .iter()
                    .map(|schedule| schedule.actor.clone()),
            );
        }
        present
            .into_iter()
            .filter(|actor| world.actor_present(state, actor))
            .filter_map(|actor| {
                let name = self.actor(&actor)?.name.clone();
                let disposition = self.attitude(state, &actor)?.into();
                Some(VisibleAura {
                    actor,
                    name,
                    disposition,
                })
            })
            .collect()
    }

    /// Previews a command without changing state.
    ///
    /// # Errors
    /// Returns the reason the interaction or discussion is unavailable.
    #[expect(
        clippy::too_many_lines,
        reason = "the two relationship commands share their clock and availability checks"
    )]
    pub fn plan(
        &self,
        state: &GameState,
        command: &RelationshipCommand,
    ) -> Result<RelationshipEvent, String> {
        let now = state
            .world
            .as_ref()
            .map_or(0, |world| world.clock.total_minutes);
        match command {
            RelationshipCommand::ListenRumor { .. } | RelationshipCommand::DisproveRumor { .. } => {
                Err("rumor interactions require the living-world catalog".into())
            }
            RelationshipCommand::ClaimMilestone { milestone } => {
                self.plan_milestone(state, milestone)
            }
            RelationshipCommand::GiveGift { .. } => Err("gifts require inventory rules".into()),
            RelationshipCommand::TeachCipher { actor, cipher } => {
                if self.actor(actor).is_none()
                    || !self
                        .actions
                        .values()
                        .any(|action| &action.actor == actor && action.scene == state.active_scene)
                    || state
                        .combat
                        .as_ref()
                        .is_some_and(|combat| combat.outcome.is_none())
                {
                    return Err("the recipient is unavailable here".into());
                }
                let written = state.ciphers.get(cipher).ok_or("unknown written cipher")?;
                if written.recipients().contains(actor) {
                    return Err("this character already knows the cipher".into());
                }
                Ok(RelationshipEvent::CipherTaught {
                    actor: actor.clone(),
                    cipher: *cipher,
                })
            }
            RelationshipCommand::Interact { action } => {
                let action = self
                    .actions
                    .get(action)
                    .ok_or("unknown relationship action")?;
                if action.scene != state.active_scene
                    || state
                        .combat
                        .as_ref()
                        .is_some_and(|combat| combat.outcome.is_none())
                {
                    return Err("relationship action is unavailable here".into());
                }
                let definition = &self.memories[&action.memory];
                let actor = state.relationships.actors.get(&action.actor);
                if let Some(previous) = actor.and_then(|entry| {
                    entry
                        .memories
                        .iter()
                        .rev()
                        .find(|memory| memory.id == definition.id)
                }) {
                    let allowed = match definition.repeat {
                        MemoryRepeat::Once => false,
                        MemoryRepeat::AfterMinutes(minutes) => {
                            now >= previous.created_at.saturating_add(u64::from(minutes))
                        }
                    };
                    if !allowed {
                        return Err("this memory cannot be repeated yet".into());
                    }
                }
                let axes = self
                    .relationship(state, &action.actor)
                    .ok_or("unknown actor")?;
                if axes.values().any(|value| !(-5..=5).contains(value)) {
                    return Err("invalid saved relationship".into());
                }
                let previous = axes.get(&action.axis).copied().unwrap_or_default();
                let current = previous.saturating_add(action.amount).clamp(-5, 5);
                let source_event = state.relationships.next_source_event;
                source_event
                    .checked_add(1)
                    .ok_or("memory occurrence limit reached")?;
                Ok(RelationshipEvent::InteractionResolved {
                    action: action.id.clone(),
                    actor: action.actor.clone(),
                    axis: action.axis,
                    requested: action.amount,
                    applied: current - previous,
                    current,
                    memory: Memory {
                        id: definition.id.clone(),
                        source_event,
                        summary: definition.summary.clone(),
                        emotion: definition.emotion,
                        arc: definition.arc.clone(),
                        discussed: false,
                        created_at: now,
                        expires_at: definition
                            .expires_after_minutes
                            .map(|minutes| now.saturating_add(u64::from(minutes))),
                    },
                })
            }
            RelationshipCommand::MarkMemoryDiscussed {
                actor,
                memory,
                source_event,
            } => {
                if !self
                    .actions
                    .values()
                    .any(|action| &action.actor == actor && action.scene == state.active_scene)
                    || state
                        .combat
                        .as_ref()
                        .is_some_and(|combat| combat.outcome.is_none())
                {
                    return Err("the actor is unavailable here".into());
                }
                let occurrence = state
                    .relationships
                    .actors
                    .get(actor)
                    .and_then(|entry| {
                        entry.memories.iter().find(|entry| {
                            &entry.id == memory && entry.source_event == *source_event
                        })
                    })
                    .ok_or("unknown memory occurrence")?;
                if occurrence.discussed
                    || occurrence.expires_at.is_some_and(|expires| now >= expires)
                {
                    return Err("memory is already discussed or expired".into());
                }
                Ok(RelationshipEvent::MemoryMarkedDiscussed {
                    actor: actor.clone(),
                    memory: memory.clone(),
                    source_event: *source_event,
                })
            }
            RelationshipCommand::UseVeelaCharm { .. } => {
                Err("Veela Charm requires the active ruleset and deterministic dice stream".into())
            }
        }
    }

    pub(crate) fn apply(&self, state: &mut GameState, event: &RelationshipEvent) {
        match event {
            RelationshipEvent::MilestoneReached { milestone, .. } => {
                state
                    .relationships
                    .claimed_milestones
                    .insert(milestone.clone());
            }
            RelationshipEvent::GiftGiven(_) => {}
            RelationshipEvent::CipherTaught { actor, cipher } => {
                if let Some(written) = state.ciphers.get_mut(cipher) {
                    written.teach(actor.clone());
                }
            }
            RelationshipEvent::InteractionResolved {
                actor,
                axis,
                current,
                memory,
                ..
            } => {
                let initial = self.actors[actor].relationship.clone();
                let entry = state
                    .relationships
                    .actors
                    .entry(actor.clone())
                    .or_insert_with(|| ActorState {
                        relationship: initial,
                        memories: Vec::new(),
                        ..ActorState::default()
                    });
                entry.relationship.insert(*axis, *current);
                entry.memories.push(memory.clone());
                state.relationships.next_source_event += 1;
            }
            RelationshipEvent::MemoryMarkedDiscussed {
                actor,
                memory,
                source_event,
            } => {
                if let Some(entry) = state.relationships.actors.get_mut(actor).and_then(|entry| {
                    entry
                        .memories
                        .iter_mut()
                        .find(|entry| &entry.id == memory && entry.source_event == *source_event)
                }) {
                    entry.discussed = true;
                }
            }
            RelationshipEvent::VeelaCharmResolved {
                actor,
                resource,
                current_resource,
                current_charms,
                ..
            } => {
                if let Some(character) = state.character.as_mut() {
                    character
                        .resources
                        .insert(resource.clone(), *current_resource);
                }
                let initial = self.actors[actor].relationship.clone();
                let entry = state
                    .relationships
                    .actors
                    .entry(actor.clone())
                    .or_insert_with(|| ActorState {
                        relationship: initial,
                        ..ActorState::default()
                    });
                entry.veela_charms.clone_from(current_charms);
            }
            RelationshipEvent::VeelaCharmEndedByHarm {
                actor,
                current_charms,
                ..
            } => {
                if let Some(entry) = state.relationships.actors.get_mut(actor) {
                    entry.veela_charms.clone_from(current_charms);
                }
            }
        }
    }
}

impl RelationshipEvent {
    pub(crate) fn command(&self) -> Option<RelationshipCommand> {
        Some(match self {
            Self::MilestoneReached { milestone, .. } => RelationshipCommand::ClaimMilestone {
                milestone: milestone.clone(),
            },
            Self::GiftGiven(gift) => RelationshipCommand::GiveGift {
                actor: gift.actor.clone(),
                item: gift.record.item.clone(),
            },
            Self::CipherTaught { actor, cipher } => RelationshipCommand::TeachCipher {
                actor: actor.clone(),
                cipher: *cipher,
            },
            Self::InteractionResolved { action, .. } => RelationshipCommand::Interact {
                action: action.clone(),
            },
            Self::MemoryMarkedDiscussed {
                actor,
                memory,
                source_event,
            } => RelationshipCommand::MarkMemoryDiscussed {
                actor: actor.clone(),
                memory: memory.clone(),
                source_event: *source_event,
            },
            Self::VeelaCharmResolved { actor, .. } => RelationshipCommand::UseVeelaCharm {
                actor: actor.clone(),
            },
            Self::VeelaCharmEndedByHarm { .. } => return None,
        })
    }
}

fn world_minute(state: &GameState) -> u64 {
    state
        .world
        .as_ref()
        .map_or(0, |world| world.clock.total_minutes)
}

fn charm_active(record: &super::VeelaCharmRecord, now: u64) -> bool {
    now >= record.applied_at_minute
        && now < record.expires_at_minute
        && record.ended_at_minute.is_none_or(|ended_at| now < ended_at)
}
