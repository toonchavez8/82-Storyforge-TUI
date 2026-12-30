//! Deterministic conversation and scheduled rumor transmission planning.

use std::collections::{BTreeMap, BTreeSet};

use super::model::{
    RumorCatalog, RumorConfidence, RumorDefinition, RumorEvent, RumorKnowledge, RumorState,
};
use super::replay::apply_knowledge;
use crate::simulation::{
    LivingWorldDefinition, Weekday, resolve_npc_location, resolve_npc_location_at,
};
use crate::{ContentId, GameState, WorldClock};
fn stable_roll(parts: &[&str], minute: u64) -> u64 {
    // Fixed FNV-1a makes results independent of process hash seeds and time-skip size.
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in parts
        .iter()
        .flat_map(|part| part.bytes().chain([0]))
        .chain(minute.to_le_bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

impl RumorCatalog {
    /// Looks up a report by identifier.
    #[must_use]
    pub fn definition(&self, id: &ContentId) -> Option<&RumorDefinition> {
        self.definitions.iter().find(|entry| &entry.id == id)
    }

    /// Returns the authored text for a heard version.
    #[must_use]
    pub fn text(&self, rumor: &ContentId, variant: &ContentId) -> Option<&str> {
        self.definition(rumor)?
            .variants
            .iter()
            .find(|entry| &entry.id == variant)
            .map(|entry| entry.text.as_str())
    }

    /// Lists reports a present actor can share with the player.
    #[must_use]
    pub fn available<'a>(
        &'a self,
        world: &'a LivingWorldDefinition,
        state: &'a GameState,
    ) -> Vec<(&'a ContentId, &'a RumorKnowledge)> {
        let Some(current) = state.world.as_ref().filter(|world| world.journey.is_none()) else {
            return Vec::new();
        };
        if !self.social_locations.contains(&current.current_location)
            || state
                .combat
                .as_ref()
                .is_some_and(|combat| combat.outcome.is_none())
        {
            return Vec::new();
        }
        let mut results = Vec::new();
        for schedule in &world.schedules {
            if resolve_npc_location(
                schedule,
                state.living_world.overrides.get(&schedule.actor),
                state,
            ) != current.current_location
            {
                continue;
            }
            if let Some(known) = state
                .living_world
                .rumors
                .known_by_actor
                .get(&schedule.actor)
            {
                for knowledge in known.values() {
                    if !state
                        .living_world
                        .rumors
                        .player_known
                        .contains_key(&knowledge.rumor)
                    {
                        results.push((&schedule.actor, knowledge));
                    }
                }
            }
        }
        results.sort_by(|a, b| a.0.cmp(b.0).then(a.1.rumor.cmp(&b.1.rumor)));
        results
    }

    /// Plans a conversation without changing knowledge.
    ///
    /// # Errors
    /// Returns an error if the report is unavailable or already heard.
    pub fn plan_hear(
        &self,
        world: &LivingWorldDefinition,
        state: &GameState,
        actor: &ContentId,
        rumor: &ContentId,
    ) -> Result<RumorEvent, String> {
        let knowledge = self
            .available(world, state)
            .into_iter()
            .find(|(speaker, entry)| *speaker == actor && &entry.rumor == rumor)
            .map(|(_, entry)| entry.clone())
            .ok_or("this report is unavailable here")?;
        Ok(RumorEvent::Heard {
            actor: actor.clone(),
            knowledge,
        })
    }

    /// Plans showing evidence to a present actor.
    ///
    /// # Errors
    /// Returns an error when the evidence or report is unavailable.
    pub fn plan_disprove(
        &self,
        world: &LivingWorldDefinition,
        state: &GameState,
        actor: &ContentId,
        rumor: &ContentId,
        evidence: &ContentId,
    ) -> Result<RumorEvent, String> {
        let present = world
            .schedules
            .iter()
            .find(|schedule| &schedule.actor == actor)
            .zip(state.world.as_ref())
            .is_some_and(|(schedule, current)| {
                current.journey.is_none()
                    && self.social_locations.contains(&current.current_location)
                    && resolve_npc_location(
                        schedule,
                        state.living_world.overrides.get(actor),
                        state,
                    ) == current.current_location
            });
        let known = state
            .living_world
            .rumors
            .known_by_actor
            .get(actor)
            .and_then(|entries| entries.get(rumor));
        let valid_evidence = self
            .definition(rumor)
            .is_some_and(|definition| definition.disproof_evidence.contains(evidence))
            && self.evidence.iter().any(|entry| {
                &entry.id == evidence && state.flags.get(&entry.flag) == Some(&entry.value)
            });
        if !present
            || !valid_evidence
            || !state.living_world.rumors.player_known.contains_key(rumor)
            || known.is_none_or(|entry| entry.confidence == RumorConfidence::Disproved)
            || state
                .combat
                .as_ref()
                .is_some_and(|combat| combat.outcome.is_none())
        {
            return Err("this report cannot be disproved here".into());
        }
        Ok(RumorEvent::Disproved {
            actor: actor.clone(),
            rumor: rumor.clone(),
            evidence: evidence.clone(),
        })
    }

    fn transmissions_at(
        &self,
        world: &LivingWorldDefinition,
        state: &GameState,
        projected: &RumorState,
        minute: u64,
    ) -> Vec<RumorEvent> {
        let mut meetings: BTreeMap<ContentId, Vec<ContentId>> = BTreeMap::new();
        for schedule in &world.schedules {
            let location = resolve_npc_location_at(
                schedule,
                state.living_world.overrides.get(&schedule.actor),
                state,
                WorldClock {
                    total_minutes: minute,
                },
            );
            if self.social_locations.contains(&location) {
                meetings
                    .entry(location)
                    .or_default()
                    .push(schedule.actor.clone());
            }
        }
        let mut transmissions = Vec::new();
        let mut reserved = BTreeSet::new();
        let mut repetitions = BTreeMap::new();
        for (location, actors) in &mut meetings {
            actors.sort();
            for speaker in actors.iter() {
                for listener in actors.iter().filter(|actor| *actor != speaker) {
                    let Some(known) = projected.known_by_actor.get(speaker) else {
                        continue;
                    };
                    for knowledge in known.values() {
                        if transmissions.len() >= usize::from(self.max_per_boundary) {
                            break;
                        }
                        let Some(definition) = self.definition(&knowledge.rumor) else {
                            continue;
                        };
                        if knowledge.confidence == RumorConfidence::Disproved
                            || definition
                                .expires_on_day
                                .is_some_and(|day| minute / 1440 > day)
                            || (!definition.allowed_factions.is_empty()
                                && self.actor_factions.get(listener).is_none_or(|factions| {
                                    factions.is_disjoint(&definition.allowed_factions)
                                }))
                            || projected
                                .known_by_actor
                                .get(listener)
                                .is_some_and(|entries| entries.contains_key(&knowledge.rumor))
                            || reserved.contains(&(listener.clone(), knowledge.rumor.clone()))
                        {
                            continue;
                        }
                        let roll = stable_roll(
                            &[
                                speaker.as_str(),
                                listener.as_str(),
                                knowledge.rumor.as_str(),
                            ],
                            minute,
                        );
                        if roll % 100 >= u64::from(definition.spread_percent)
                            || definition.variants.is_empty()
                        {
                            continue;
                        }
                        let count = u64::try_from(definition.variants.len()).unwrap_or(u64::MAX);
                        let index = usize::try_from((roll / 100) % count).unwrap_or(0);
                        let previous_repetitions = repetitions
                            .entry((speaker.clone(), knowledge.rumor.clone()))
                            .or_insert(knowledge.repetitions);
                        let event = RumorEvent::Transmitted {
                            speaker: speaker.clone(),
                            listener: listener.clone(),
                            location: location.clone(),
                            knowledge: RumorKnowledge {
                                rumor: knowledge.rumor.clone(),
                                variant: definition.variants[index].id.clone(),
                                heard_from: Some(speaker.clone()),
                                heard_at: minute,
                                confidence: RumorConfidence::Repeated,
                                repetitions: 0,
                            },
                            previous_repetitions: *previous_repetitions,
                        };
                        *previous_repetitions = previous_repetitions.saturating_add(1);
                        reserved.insert((listener.clone(), knowledge.rumor.clone()));
                        transmissions.push(event);
                        break;
                    }
                }
            }
        }
        transmissions
    }

    pub(in crate::simulation) fn plan_boundaries(
        &self,
        world: &LivingWorldDefinition,
        state: &GameState,
        from: WorldClock,
        to: WorldClock,
    ) -> Vec<RumorEvent> {
        if self.definitions.is_empty() {
            return Vec::new();
        }
        let mut boundaries = BTreeSet::new();
        let in_range = |minute| minute > from.total_minutes && minute <= to.total_minutes;
        for seed in &self.seeds {
            if in_range(seed.at_minute) {
                boundaries.insert(seed.at_minute);
            }
        }
        for day in from.total_minutes / 1440..=to.total_minutes / 1440 {
            let Some(base) = day.checked_mul(1440) else {
                continue;
            };
            if in_range(base) {
                boundaries.insert(base);
            }
            for schedule in &world.schedules {
                for slot in &schedule.slots {
                    if slot.weekdays.contains(&Weekday::from_day(day)) {
                        for minute in [slot.start_minute, slot.end_minute] {
                            if let Some(at) = base.checked_add(u64::from(minute))
                                && in_range(at)
                            {
                                boundaries.insert(at);
                            }
                        }
                    }
                }
            }
        }
        for entry in state.living_world.overrides.values() {
            for minute in [entry.begins, entry.ends] {
                if in_range(minute) {
                    boundaries.insert(minute);
                }
            }
        }
        let mut projected = state.living_world.rumors.clone();
        let mut events = Vec::new();
        for minute in boundaries {
            let mut seeds: Vec<_> = self
                .seeds
                .iter()
                .filter(|seed| seed.at_minute == minute)
                .collect();
            seeds.sort_by(|a, b| a.actor.cmp(&b.actor).then(a.rumor.cmp(&b.rumor)));
            for seed in seeds {
                let event = RumorEvent::Seeded {
                    actor: seed.actor.clone(),
                    knowledge: RumorKnowledge {
                        rumor: seed.rumor.clone(),
                        variant: seed.variant.clone(),
                        heard_from: None,
                        heard_at: minute,
                        confidence: RumorConfidence::Heard,
                        repetitions: 0,
                    },
                };
                if apply_knowledge(&mut projected, &event) {
                    events.push(event);
                }
            }
            let transmissions = self.transmissions_at(world, state, &projected, minute);
            for event in transmissions {
                if apply_knowledge(&mut projected, &event) {
                    events.push(event);
                }
            }
        }
        events
    }
}
