//! Scheduled rumor transmission and player knowledge.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{LivingWorldDefinition, resolve_npc_location, resolve_npc_location_at};
use crate::{ContentId, GameState, WorldClock};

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

    pub(super) fn plan_boundaries(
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
                    if slot.weekdays.contains(&super::Weekday::from_day(day)) {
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

fn apply_knowledge(state: &mut RumorState, event: &RumorEvent) -> bool {
    match event {
        RumorEvent::Seeded { actor, knowledge } => {
            let entries = state.known_by_actor.entry(actor.clone()).or_default();
            if entries.contains_key(&knowledge.rumor) {
                return false;
            }
            entries.insert(knowledge.rumor.clone(), knowledge.clone());
        }
        RumorEvent::Transmitted {
            speaker,
            listener,
            knowledge,
            previous_repetitions,
            ..
        } => {
            if speaker == listener
                || state
                    .known_by_actor
                    .get(listener)
                    .is_some_and(|entries| entries.contains_key(&knowledge.rumor))
            {
                return false;
            }
            let Some(source) = state
                .known_by_actor
                .get_mut(speaker)
                .and_then(|entries| entries.get_mut(&knowledge.rumor))
            else {
                return false;
            };
            if source.confidence == RumorConfidence::Disproved
                || source.repetitions != *previous_repetitions
            {
                return false;
            }
            source.repetitions = source.repetitions.saturating_add(1);
            state
                .known_by_actor
                .entry(listener.clone())
                .or_default()
                .insert(knowledge.rumor.clone(), knowledge.clone());
        }
        RumorEvent::Heard { actor, knowledge } => {
            if state.player_known.contains_key(&knowledge.rumor)
                || state
                    .known_by_actor
                    .get(actor)
                    .and_then(|entries| entries.get(&knowledge.rumor))
                    != Some(knowledge)
            {
                return false;
            }
            state
                .player_known
                .insert(knowledge.rumor.clone(), knowledge.clone());
        }
        RumorEvent::Disproved { actor, rumor, .. } => {
            let Some(known) = state
                .known_by_actor
                .get_mut(actor)
                .and_then(|entries| entries.get_mut(rumor))
            else {
                return false;
            };
            let Some(player) = state.player_known.get_mut(rumor) else {
                return false;
            };
            if known.confidence == RumorConfidence::Disproved {
                return false;
            }
            known.confidence = RumorConfidence::Disproved;
            player.confidence = RumorConfidence::Disproved;
        }
    }
    true
}

pub(super) fn apply(state: &mut GameState, event: &RumorEvent) {
    let occurred = match event {
        RumorEvent::Seeded { knowledge, .. }
        | RumorEvent::Transmitted { knowledge, .. }
        | RumorEvent::Heard { knowledge, .. } => Some(knowledge.heard_at),
        RumorEvent::Disproved { .. } => None,
    };
    if state
        .world
        .as_ref()
        .is_some_and(|world| occurred.is_none_or(|at| at <= world.clock.total_minutes))
    {
        apply_knowledge(&mut state.living_world.rumors, event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WorldState;
    use crate::simulation::{NpcScheduleDefinition, NpcScheduleSlot, Weekday};

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn fixture() -> LivingWorldDefinition {
        LivingWorldDefinition {
            schedules: vec![
                NpcScheduleDefinition {
                    actor: id("test.actor.mira"),
                    default_location: id("test.location.hall"),
                    slots: vec![NpcScheduleSlot {
                        id: "garden".into(),
                        weekdays: vec![Weekday::Monday],
                        start_minute: 540,
                        end_minute: 660,
                        location: id("test.location.garden"),
                        priority: 1,
                        conditions: vec![],
                    }],
                    known_when: None,
                },
                NpcScheduleDefinition {
                    actor: id("test.actor.omar"),
                    default_location: id("test.location.garden"),
                    slots: vec![],
                    known_when: None,
                },
            ],
            rumors: RumorCatalog {
                definitions: vec![RumorDefinition {
                    id: id("test.rumor.ledger"),
                    subject: id("test.subject.ledger"),
                    variants: vec![RumorVariant {
                        id: id("test.variant.ledger"),
                        text: "A ledger is missing.".into(),
                    }],
                    spread_percent: 100,
                    expires_on_day: None,
                    allowed_factions: BTreeSet::new(),
                    disproof_evidence: [id("test.evidence.ledger")].into(),
                }],
                seeds: vec![RumorSeed {
                    actor: id("test.actor.mira"),
                    rumor: id("test.rumor.ledger"),
                    variant: id("test.variant.ledger"),
                    at_minute: 480,
                }],
                social_locations: [id("test.location.garden")].into(),
                evidence: vec![RumorEvidence {
                    id: id("test.evidence.ledger"),
                    flag: "ledger_found".into(),
                    value: 1,
                }],
                max_per_boundary: 4,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn advance(world: &LivingWorldDefinition, state: &mut GameState, minute: u64) {
        let from = state.world.as_ref().unwrap().clock;
        let to = WorldClock {
            total_minutes: minute,
        };
        state.world.as_mut().unwrap().clock = to;
        for event in world.plan(state, from, to).unwrap() {
            super::super::apply_event(state, &event, &crate::InventoryRules::default());
        }
    }

    #[test]
    fn scheduled_meetings_match_skips_and_resumes() {
        let world = fixture();
        let mut initial = GameState::new(id("test.scene.hall"));
        initial.world = Some(WorldState::new(id("test.location.garden"), true, vec![]));
        let mut skipped = initial.clone();
        advance(&world, &mut skipped, 7 * 1440 + 600);
        let mut stepped = initial;
        for minute in [480, 539, 540, 600, 660, 1440, 7 * 1440 + 600] {
            advance(&world, &mut stepped, minute);
            stepped = ron::from_str(&ron::to_string(&stepped).unwrap()).unwrap();
        }
        assert_eq!(skipped.living_world.rumors, stepped.living_world.rumors);
        let rumor = id("test.rumor.ledger");
        let omar = id("test.actor.omar");
        assert!(skipped.living_world.rumors.known_by_actor[&omar].contains_key(&rumor));
        assert!(skipped.flags.is_empty());
    }

    #[test]
    fn hearing_and_disproof_require_presence_and_evidence() {
        let world = fixture();
        let mut state = GameState::new(id("test.scene.hall"));
        state.world = Some(WorldState::new(id("test.location.garden"), true, vec![]));
        advance(&world, &mut state, 600);
        let actor = id("test.actor.omar");
        let rumor = id("test.rumor.ledger");
        let evidence = id("test.evidence.ledger");
        let heard = world
            .rumors
            .plan_hear(&world, &state, &actor, &rumor)
            .unwrap();
        apply(&mut state, &heard);
        assert!(
            world
                .rumors
                .plan_hear(&world, &state, &actor, &rumor)
                .is_err()
        );
        assert!(
            world
                .rumors
                .plan_disprove(&world, &state, &actor, &rumor, &evidence)
                .is_err()
        );
        state.flags.insert("ledger_found".into(), 1);
        let disproved = world
            .rumors
            .plan_disprove(&world, &state, &actor, &rumor, &evidence)
            .unwrap();
        apply(&mut state, &disproved);
        assert_eq!(
            state.living_world.rumors.player_known[&rumor].confidence,
            RumorConfidence::Disproved
        );
        assert_eq!(
            state.living_world.rumors.known_by_actor[&actor][&rumor].confidence,
            RumorConfidence::Disproved
        );
        state.world.as_mut().unwrap().current_location = id("test.location.hall");
        assert!(
            world
                .rumors
                .plan_disprove(&world, &state, &actor, &rumor, &evidence)
                .is_err()
        );
    }

    #[test]
    fn reports_respect_spread_limits_factions_and_expiry() {
        let mut world = fixture();
        let mut state = GameState::new(id("test.scene.hall"));
        state.world = Some(WorldState::new(id("test.location.garden"), true, vec![]));
        world.rumors.definitions[0]
            .allowed_factions
            .insert(id("test.faction.watch"));
        advance(&world, &mut state, 600);
        assert!(
            !state
                .living_world
                .rumors
                .known_by_actor
                .contains_key(&id("test.actor.omar"))
        );

        world
            .rumors
            .actor_factions
            .insert(id("test.actor.omar"), [id("test.faction.watch")].into());
        world.rumors.definitions[0].expires_on_day = Some(0);
        advance(&world, &mut state, 7 * 1440 + 600);
        assert!(
            !state
                .living_world
                .rumors
                .known_by_actor
                .contains_key(&id("test.actor.omar"))
        );
    }
}
