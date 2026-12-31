use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::ContentId;

mod gifts;
mod milestones;
mod runtime;
pub use gifts::{
    GiftImpact, GiftPreference, GiftProfile, GiftReaction, GiftRecord, GiftResolution,
};
pub use milestones::{RelationshipMilestone, RelationshipMilestoneKind};

/// Independent dimensions of an NPC's relationship with the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RelationshipAxis {
    /// Confidence in the player's reliability.
    Trust,
    /// Regard for the player's conduct or ability.
    Respect,
    /// Fear of the player.
    Fear,
    /// Personal warmth toward the player.
    Affection,
    /// Sense of competition with the player.
    Rivalry,
    /// A felt debt or duty to the player.
    Obligation,
}

/// An authored summary of a relationship's current attitude.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AttitudeBand {
    /// Open hostility.
    Hostile,
    /// Active opposition.
    Adversarial,
    /// Distant or wary.
    Cold,
    /// Neither warm nor cold.
    Neutral,
    /// Friendly.
    Warm,
    /// Deeply loyal.
    Devoted,
}

/// The broad attitude revealed by an aura-reading feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuraDisposition {
    /// The actor is actively hostile or opposed.
    Hostile,
    /// The actor is neutral, distant, or wary.
    Neutral,
    /// The actor is friendly or loyal.
    Friendly,
}

impl From<AttitudeBand> for AuraDisposition {
    fn from(band: AttitudeBand) -> Self {
        match band {
            AttitudeBand::Hostile | AttitudeBand::Adversarial => Self::Hostile,
            AttitudeBand::Cold | AttitudeBand::Neutral => Self::Neutral,
            AttitudeBand::Warm | AttitudeBand::Devoted => Self::Friendly,
        }
    }
}

/// An actor whose broad attitude can currently be sensed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleAura {
    /// Stable actor identifier.
    pub actor: ContentId,
    /// Display name of the actor.
    pub name: String,
    /// Broad attitude toward the player.
    pub disposition: AuraDisposition,
}

/// One axis's contribution to an actor's attitude score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttitudeWeight {
    /// Relationship dimension to read.
    pub axis: RelationshipAxis,
    /// Signed multiplier for this actor.
    pub weight: i16,
}

/// Lowest score that selects an attitude band.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttitudeThreshold {
    /// Inclusive lower bound.
    pub minimum: i16,
    /// Band selected from this bound until the next threshold.
    pub band: AttitudeBand,
}

/// Per-actor weights and thresholds for deriving an attitude.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttitudeProfile {
    /// Each relationship dimension may appear once.
    pub weights: Vec<AttitudeWeight>,
    /// Thresholds must cover every possible score.
    pub thresholds: Vec<AttitudeThreshold>,
}

impl AttitudeProfile {
    /// Calculates the score from axes in the supported range.
    #[must_use]
    pub fn score(&self, axes: &BTreeMap<RelationshipAxis, i8>) -> Option<i16> {
        self.weights.iter().try_fold(0_i16, |score, entry| {
            let value = axes.get(&entry.axis).copied().unwrap_or_default();
            score.checked_add(i16::from(value).checked_mul(entry.weight)?)
        })
    }

    /// Finds the band at an inclusive score boundary.
    #[must_use]
    pub fn band(&self, score: i16) -> Option<AttitudeBand> {
        self.thresholds
            .iter()
            .filter(|entry| entry.minimum <= score)
            .max_by_key(|entry| entry.minimum)
            .map(|entry| entry.band)
    }

    fn validate(&self) -> bool {
        let mut axes = BTreeSet::new();
        let mut bound = 0_i32;
        for entry in &self.weights {
            if entry.weight == 0 || !axes.insert(entry.axis) {
                return false;
            }
            bound += i32::from(entry.weight).abs() * 5;
            if bound > i32::from(i16::MAX) {
                return false;
            }
        }
        let mut minima = BTreeSet::new();
        !axes.is_empty()
            && self
                .thresholds
                .iter()
                .all(|entry| minima.insert(entry.minimum))
            && self
                .thresholds
                .iter()
                .any(|entry| i32::from(entry.minimum) <= -bound)
    }
}

/// Immutable campaign definition of an NPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorDefinition {
    /// Stable actor identifier.
    pub id: ContentId,
    /// Display name.
    pub name: String,
    /// Display pronouns.
    pub pronouns: String,
    /// Starting values, each between -5 and 5.
    #[serde(default)]
    pub relationship: BTreeMap<RelationshipAxis, i8>,
    /// Rules for the actor's derived attitude.
    pub attitude: AttitudeProfile,
}

/// Campaign-authored social target facts for a non-duel Veela Charm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VeelaCharmTarget {
    /// Actor who is a humanoid the campaign says would be attracted to the player.
    pub actor: ContentId,
    /// Wisdom saving throw modifier used outside a duel.
    pub wisdom_save_modifier: i8,
}

/// One saved use of Veela Charm on a campaign actor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VeelaCharmRecord {
    /// Feature that created the effect.
    pub feature: ContentId,
    /// Ruleset condition applied while the charm is active.
    pub condition: ContentId,
    /// Absolute world minute when the charm began.
    pub applied_at_minute: u64,
    /// Absolute world minute when the charm ends naturally.
    pub expires_at_minute: u64,
    /// Absolute world minute when harm ended the effect early, if applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at_minute: Option<u64>,
}

/// Source of harm that ended an active social Veela Charm early.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum VeelaCharmHarmSource {
    /// A player action caused positive damage.
    Player,
    /// An active companion dealt positive damage.
    Companion(ContentId),
}

/// Emotional context attached to a remembered action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoryEmotion {
    /// Appreciation for a favor.
    Gratitude,
    /// Respect for an achievement.
    Admiration,
    /// Worry about an event.
    Concern,
    /// Personal injury or disappointment.
    Hurt,
    /// Anger at an action.
    Anger,
    /// Fear of a consequence.
    Fear,
}

/// Limits how often an authored memory may be created.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemoryRepeat {
    /// The actor remembers this meaning once per game.
    Once,
    /// Another occurrence is allowed after this many world minutes.
    AfterMinutes(u32),
}

/// Immutable text and repetition policy for one kind of memory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryDefinition {
    /// Stable meaning of the memory.
    pub id: ContentId,
    /// Player-facing summary.
    pub summary: String,
    /// Emotional context.
    pub emotion: MemoryEmotion,
    /// Story arc containing this memory.
    pub arc: ContentId,
    /// Repetition policy.
    pub repeat: MemoryRepeat,
    /// Optional time until the memory stops being available for discussion.
    #[serde(default)]
    pub expires_after_minutes: Option<u32>,
}

/// An authored interaction available with an actor in a scene.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationshipAction {
    /// Stable action and reason identifier.
    pub id: ContentId,
    /// Actor affected by the action.
    pub actor: ContentId,
    /// Scene where this action is available.
    pub scene: ContentId,
    /// Player-facing choice.
    pub label: String,
    /// Dimension to change.
    pub axis: RelationshipAxis,
    /// Requested change, clamped at the axis boundaries.
    pub amount: i8,
    /// Memory created when the action succeeds.
    pub memory: ContentId,
}

/// One occurrence of a remembered action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    /// Meaning shared by repeated occurrences.
    pub id: ContentId,
    /// Stable social event number identifying this occurrence.
    pub source_event: u64,
    /// Text at the time the memory was created.
    pub summary: String,
    /// Emotional context at creation.
    pub emotion: MemoryEmotion,
    /// Story arc at creation.
    pub arc: ContentId,
    /// Whether this occurrence has been discussed.
    pub discussed: bool,
    /// Absolute world minute at creation.
    pub created_at: u64,
    /// Absolute world minute when discussion becomes unavailable.
    pub expires_at: Option<u64>,
}

/// Mutable relationship data for one actor.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorState {
    /// Current independent relationship dimensions.
    pub relationship: BTreeMap<RelationshipAxis, i8>,
    /// Ordered memory occurrences, including discussed and expired ones.
    pub memories: Vec<Memory>,
    /// Historical Veela Charm effects. Expired records preserve the actor's
    /// knowledge that the player charmed them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub veela_charms: Vec<VeelaCharmRecord>,
}

/// Persistent social state. Actors are initialized from content on first interaction.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationshipState {
    /// State for actors who have been interacted with.
    pub actors: BTreeMap<ContentId, ActorState>,
    /// Next occurrence number, independent of other event log entries.
    pub next_source_event: u64,
    /// Accepted gifts by recipient, in chronological order.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub gifts: BTreeMap<ContentId, Vec<GiftRecord>>,
    /// Relationship scenes already claimed in this save.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub claimed_milestones: BTreeSet<ContentId>,
}

impl RelationshipState {
    /// Returns whether the save has any relationship history.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.actors.is_empty()
            && self.next_source_event == 0
            && self.gifts.is_empty()
            && self.claimed_milestones.is_empty()
    }
}

/// Player intent for an authored relationship interaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelationshipCommand {
    /// Listen to a report shared by a present actor.
    ListenRumor {
        /// Speaker.
        actor: ContentId,
        /// Report identifier.
        rumor: ContentId,
    },
    /// Present authored evidence to a present actor.
    DisproveRumor {
        /// Actor who knows the report.
        actor: ContentId,
        /// Report identifier.
        rumor: ContentId,
        /// Evidence established by the story.
        evidence: ContentId,
    },
    /// Enter an eligible, once-only relationship scene.
    ClaimMilestone {
        /// Authored milestone identifier.
        milestone: ContentId,
    },
    /// Give one carried stackable item to an actor.
    GiveGift {
        /// Recipient.
        actor: ContentId,
        /// Item definition.
        item: ContentId,
    },
    /// Teach a cipher written by the player to a present character.
    TeachCipher {
        /// Recipient.
        actor: ContentId,
        /// Written cipher identifier.
        cipher: u64,
    },
    /// Resolve a campaign-authored action and create its memory atomically.
    Interact {
        /// Authored action identifier.
        action: ContentId,
    },
    /// Mark one exact memory occurrence as discussed.
    MarkMemoryDiscussed {
        /// Actor who holds the memory.
        actor: ContentId,
        /// Meaning of the memory.
        memory: ContentId,
        /// Occurrence number.
        source_event: u64,
    },
    /// Attempt the ruleset's once-per-long-rest Veela Charm on a present actor.
    UseVeelaCharm {
        /// Campaign actor who is being charmed.
        actor: ContentId,
    },
}

/// Replayable result of a relationship command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelationshipEvent {
    /// A relationship milestone was claimed.
    MilestoneReached {
        /// Authored milestone identifier.
        milestone: ContentId,
        /// Actor whose attitude unlocked it.
        actor: ContentId,
    },
    /// An item was transferred and its authored response applied.
    GiftGiven(Box<GiftResolution>),
    /// The recipient learned the player's written cipher.
    CipherTaught {
        /// Recipient.
        actor: ContentId,
        /// Written cipher identifier.
        cipher: u64,
    },
    /// An action changed an axis and created a memory in one operation.
    InteractionResolved {
        /// Authored reason for the change.
        action: ContentId,
        /// Actor affected.
        actor: ContentId,
        /// Dimension changed.
        axis: RelationshipAxis,
        /// Requested change before clamping.
        requested: i8,
        /// Actual change after clamping.
        applied: i8,
        /// New value of the dimension.
        current: i8,
        /// New memory occurrence.
        memory: Memory,
    },
    /// One memory occurrence was marked discussed.
    MemoryMarkedDiscussed {
        /// Actor who holds the memory.
        actor: ContentId,
        /// Meaning of the memory.
        memory: ContentId,
        /// Occurrence number.
        source_event: u64,
    },
    /// Resolve an out-of-duel Veela Charm save and its resource use atomically.
    VeelaCharmResolved {
        /// Campaign actor targeted by the feature.
        actor: ContentId,
        /// Feature that supplied the action.
        feature: ContentId,
        /// Once-per-long-rest resource spent on the attempt.
        resource: ContentId,
        /// Resource before the attempt.
        previous_resource: crate::CharacterResource,
        /// Resource after the attempt.
        current_resource: crate::CharacterResource,
        /// Target's deterministic Wisdom saving throw.
        roll: Box<crate::DiceRoll>,
        /// Player's authored saving throw DC.
        dc: u8,
        /// Whether the target resisted the charm.
        success: bool,
        /// Charm history before the attempt.
        previous_charms: Vec<VeelaCharmRecord>,
        /// Charm history after the attempt.
        current_charms: Vec<VeelaCharmRecord>,
    },
    /// Harm by the player or an active companion ended an ongoing social charm.
    VeelaCharmEndedByHarm {
        /// Campaign actor whose charm ended.
        actor: ContentId,
        /// Source of the positive damage that ended it.
        source: VeelaCharmHarmSource,
        /// Charm history before the harm.
        previous_charms: Vec<VeelaCharmRecord>,
        /// Charm history with active records ended at the current world minute.
        current_charms: Vec<VeelaCharmRecord>,
    },
}

/// Validated campaign relationship definitions.
#[derive(Debug, Clone, Default)]
pub struct RelationshipRules {
    actors: BTreeMap<ContentId, ActorDefinition>,
    memories: BTreeMap<ContentId, MemoryDefinition>,
    actions: BTreeMap<ContentId, RelationshipAction>,
    gifts: BTreeMap<ContentId, GiftProfile>,
    milestones: BTreeMap<ContentId, RelationshipMilestone>,
    veela_charm_targets: BTreeMap<ContentId, VeelaCharmTarget>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GameCommand, GameEngine, GameEvent, GameState, WorldState};

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn profile() -> AttitudeProfile {
        AttitudeProfile {
            weights: vec![AttitudeWeight {
                axis: RelationshipAxis::Trust,
                weight: 3,
            }],
            thresholds: vec![
                AttitudeThreshold {
                    minimum: -15,
                    band: AttitudeBand::Hostile,
                },
                AttitudeThreshold {
                    minimum: 0,
                    band: AttitudeBand::Neutral,
                },
                AttitudeThreshold {
                    minimum: 6,
                    band: AttitudeBand::Warm,
                },
                AttitudeThreshold {
                    minimum: 15,
                    band: AttitudeBand::Devoted,
                },
            ],
        }
    }

    fn rules() -> RelationshipRules {
        RelationshipRules::new(
            vec![ActorDefinition {
                id: id("test.actor.iona"),
                name: "Iona".into(),
                pronouns: "she/her".into(),
                relationship: [(RelationshipAxis::Trust, 4)].into(),
                attitude: profile(),
            }],
            vec![MemoryDefinition {
                id: id("test.memory.help"),
                summary: "Helped with the lantern.".into(),
                emotion: MemoryEmotion::Gratitude,
                arc: id("test.arc.watch"),
                repeat: MemoryRepeat::AfterMinutes(60),
                expires_after_minutes: Some(120),
            }],
            vec![RelationshipAction {
                id: id("test.action.help"),
                actor: id("test.actor.iona"),
                scene: id("test.scene.hall"),
                label: "Help".into(),
                axis: RelationshipAxis::Trust,
                amount: 3,
                memory: id("test.memory.help"),
            }],
        )
        .unwrap()
    }

    fn state() -> GameState {
        let mut state = GameState::new(id("test.scene.hall"));
        state.world = Some(WorldState::new(id("test.location.hall"), true, Vec::new()));
        state
    }

    fn charm_ruleset() -> crate::RulesetCatalog {
        let charisma = id("core.ability.charisma");
        let wisdom = id("core.ability.wisdom");
        let class = id("test.class.charmer");
        let feature = id("ww.feature.veela-charm");
        let resource = id("ww.resource.veela-charm");
        let condition = id("ww.condition.veela-charmed");
        crate::RulesetCatalog {
            abilities: vec![
                crate::AbilityDefinition {
                    id: charisma.clone(),
                    title: "Charisma".into(),
                    abbreviation: "CHA".into(),
                    minimum: 1,
                    maximum: 30,
                },
                crate::AbilityDefinition {
                    id: wisdom.clone(),
                    title: "Wisdom".into(),
                    abbreviation: "WIS".into(),
                    minimum: 1,
                    maximum: 30,
                },
            ],
            classes: vec![crate::ClassDefinition {
                id: class,
                title: "Charmer".into(),
                hit_die: 6,
                hit_point_ability: None,
                prerequisites: Vec::new(),
                multiclass_prerequisites: Vec::new(),
            }],
            resources: vec![crate::ResourceDefinition {
                id: resource.clone(),
                title: "Veela Charm Uses".into(),
                maximum: crate::RuleFormula::Constant(1),
                recovery: Some("long-rest".into()),
                short_rest_recovery: None,
            }],
            features: vec![crate::FeatureDefinition {
                id: feature,
                title: "Veela Charm".into(),
                description: "Charm an eligible humanoid.".into(),
                prerequisites: Vec::new(),
                effects: vec![
                    crate::AtomicEffect::GrantResource {
                        resource: resource.clone(),
                        maximum: crate::RuleFormula::Constant(1),
                    },
                    crate::AtomicEffect::CharmHumanoid {
                        resource,
                        range_feet: 30,
                        save_ability: wisdom,
                        save_dc: crate::RuleFormula::Add(vec![
                            crate::RuleFormula::Constant(8),
                            crate::RuleFormula::ProficiencyBonus,
                            crate::RuleFormula::AbilityModifier(charisma),
                        ]),
                        condition: condition.clone(),
                        duration_rounds: 600,
                        advantage_if_hostile: true,
                    },
                ],
            }],
            conditions: vec![crate::ConditionDefinition {
                id: condition,
                title: "Charmed".into(),
                description: "The target is charmed by the Veela.".into(),
                prevents_actions: false,
                prevents_hostile_actions: true,
                ends_when_harmed_by_player: true,
                attack_rolls_against: None,
                attack_rolls_by: None,
                auto_fail_saves: Vec::new(),
                disadvantage_on_saves: Vec::new(),
                saving_throw_damage_adjustment: None,
                tags: Vec::new(),
                saving_throw_advantage_against: Vec::new(),
                sustained_action: None,
                action_escape_ability: None,
                movement_restriction: None,
                armor_class_modifier: None,
                saving_throw_modifiers: BTreeMap::new(),
                movement_trigger: None,
                stabilization_check: None,
            }],
            ..Default::default()
        }
    }

    fn veela_rules(wisdom_save_modifier: i8) -> RelationshipRules {
        rules()
            .with_veela_charm_targets(vec![VeelaCharmTarget {
                actor: id("test.actor.iona"),
                wisdom_save_modifier,
            }])
            .unwrap()
    }

    fn veela_state(hostile: bool) -> GameState {
        let mut state = state();
        let mut character = crate::CharacterAggregate::new(id("test.rules"), "test".into());
        character.features.insert(id("ww.feature.veela-charm"));
        character.abilities.insert(id("core.ability.charisma"), 18);
        character.abilities.insert(id("core.ability.wisdom"), 10);
        character.classes.push(crate::ClassLevel {
            class_id: id("test.class.charmer"),
            level: 1,
            hit_die: 6,
        });
        state.character = Some(character);
        if hostile {
            state.relationships.actors.insert(
                id("test.actor.iona"),
                ActorState {
                    relationship: [(RelationshipAxis::Trust, -5)].into(),
                    ..ActorState::default()
                },
            );
        }
        state
    }

    fn interact() -> RelationshipCommand {
        RelationshipCommand::Interact {
            action: id("test.action.help"),
        }
    }

    #[test]
    fn aura_reading_reveals_only_present_actors_and_uses_current_attitudes() {
        let feature = id("test.feature.aura");
        let mut initial = state();
        let mut character = crate::CharacterAggregate::new(id("test.rules"), "test".into());
        character.features.insert(feature.clone());
        initial.character = Some(character);
        let catalog = crate::RulesetCatalog {
            features: vec![crate::FeatureDefinition {
                id: feature,
                title: "Aura Reading".into(),
                description: "Sense attitudes".into(),
                prerequisites: Vec::new(),
                effects: vec![crate::AtomicEffect::SenseIntelligentAttitudes],
            }],
            ..Default::default()
        };
        let world = crate::simulation::LivingWorldDefinition {
            schedules: vec![crate::simulation::NpcScheduleDefinition {
                actor: id("test.actor.iona"),
                default_location: id("test.location.hall"),
                slots: Vec::new(),
                known_when: None,
            }],
            ..Default::default()
        };
        let engine = |state| {
            GameEngine::new_with_ruleset(
                state,
                42,
                crate::InventoryRules::default(),
                catalog.clone(),
            )
            .with_relationship_rules(rules())
            .with_living_world(world.clone())
        };
        let visible = engine(initial.clone()).visible_auras();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].disposition, AuraDisposition::Friendly);
        let mut away = initial.clone();
        away.world.as_mut().unwrap().current_location = id("test.location.away");
        assert!(engine(away).visible_auras().is_empty());
        let mut unaware = initial.clone();
        unaware.character.as_mut().unwrap().features.clear();
        assert!(engine(unaware).visible_auras().is_empty());
        initial.relationships.actors.insert(
            id("test.actor.iona"),
            ActorState {
                relationship: [(RelationshipAxis::Trust, -4)].into(),
                memories: Vec::new(),
                ..ActorState::default()
            },
        );
        assert_eq!(
            engine(initial).visible_auras()[0].disposition,
            AuraDisposition::Hostile
        );
        assert_eq!(
            AuraDisposition::from(AttitudeBand::Adversarial),
            AuraDisposition::Hostile
        );
        assert_eq!(
            AuraDisposition::from(AttitudeBand::Cold),
            AuraDisposition::Neutral
        );
        assert_eq!(
            AuraDisposition::from(AttitudeBand::Devoted),
            AuraDisposition::Friendly
        );
    }

    #[test]
    fn teaching_a_written_cipher_requires_a_present_recipient_and_replays() {
        let rules = rules();
        let mut initial = state();
        let cipher: crate::WrittenCipher = ron::from_str(
            r#"(id: 1, title: "Letter", ciphertext: "Encoded", difficulty: 15, plaintext: "Meet at dusk")"#,
        ).unwrap();
        initial.ciphers.insert(1, cipher);
        let actor = id("test.actor.iona");
        let command = RelationshipCommand::TeachCipher {
            actor: actor.clone(),
            cipher: 1,
        };
        let mut engine =
            GameEngine::new(initial.clone(), 42).with_relationship_rules(rules.clone());
        assert_eq!(
            engine.cipher_teaching_recipients(),
            vec![(actor.clone(), "Iona".into())]
        );
        let events = engine.dispatch(GameCommand::Relationship(Box::new(command.clone())));
        assert!(
            matches!(events.first(), Some(GameEvent::Relationship(event)) if matches!(event.as_ref(), RelationshipEvent::CipherTaught { .. }))
        );
        assert!(engine.state().ciphers[&1].recipients().contains(&actor));
        assert!(rules.plan(engine.state(), &command).is_err());
        let mut away = initial.clone();
        away.active_scene = id("test.scene.away");
        assert!(rules.plan(&away, &command).is_err());
        assert!(
            rules
                .plan(
                    &initial,
                    &RelationshipCommand::TeachCipher { actor, cipher: 2 }
                )
                .is_err()
        );

        let social = crate::SocialRules {
            relationships: rules,
            ..crate::SocialRules::default()
        };
        let replay = |state: &mut GameState, events: &[GameEvent]| {
            crate::apply_events_with_social_rules(
                state,
                events,
                &crate::InventoryRules::default(),
                &crate::LootRules::default(),
                &crate::RulesetCatalog::default(),
                &crate::MagicRules::default(),
                &crate::CraftingRules::default(),
                None,
                &crate::QuestRules::default(),
                &social,
            );
        };
        let mut replayed = initial.clone();
        replay(&mut replayed, &events);
        assert_eq!(replayed.ciphers, engine.state().ciphers);
        let saved: GameState = ron::from_str(&ron::to_string(engine.state()).unwrap()).unwrap();
        assert_eq!(saved.ciphers, engine.state().ciphers);
        let mut forged = events;
        let GameEvent::Relationship(event) = &mut forged[0] else {
            panic!("expected relationship")
        };
        let RelationshipEvent::CipherTaught { cipher, .. } = event.as_mut() else {
            panic!("expected lesson")
        };
        *cipher = 2;
        let mut rejected = initial.clone();
        replay(&mut rejected, &forged);
        assert_eq!(rejected.ciphers, initial.ciphers);
    }

    #[test]
    fn milestones_enter_authored_scenes_and_cannot_be_claimed_twice() {
        let milestone = RelationshipMilestone {
            id: id("test.milestone.reward"),
            actor: id("test.actor.iona"),
            source_scene: id("test.scene.hall"),
            location: Some(id("test.location.hall")),
            band: AttitudeBand::Warm,
            kind: RelationshipMilestoneKind::Reward,
            scene: id("test.scene.reward"),
            fallback_scene: Some(id("test.scene.hall")),
            effects: vec![crate::SceneEffect::SetFlag {
                key: "reward_open".into(),
                value: 1,
            }],
        };
        let mut unsafe_milestone = milestone.clone();
        unsafe_milestone.kind = RelationshipMilestoneKind::Duel;
        unsafe_milestone.fallback_scene = None;
        assert!(rules().with_milestones(vec![unsafe_milestone]).is_err());
        let rules = rules().with_milestones(vec![milestone.clone()]).unwrap();
        let initial = state();
        let command = RelationshipCommand::ClaimMilestone {
            milestone: milestone.id.clone(),
        };
        let mut engine =
            GameEngine::new(initial.clone(), 42).with_relationship_rules(rules.clone());
        let events = engine.dispatch(GameCommand::Relationship(Box::new(command.clone())));
        assert_eq!(engine.state().active_scene, milestone.scene);
        assert_eq!(engine.state().flags["reward_open"], 1);
        assert!(
            engine
                .state()
                .relationships
                .claimed_milestones
                .contains(&milestone.id)
        );
        let mut replay = initial;
        let social = crate::SocialRules {
            relationships: rules.clone(),
            ..Default::default()
        };
        crate::apply_events_with_social_rules(
            &mut replay,
            &events,
            &crate::InventoryRules::default(),
            &crate::LootRules::default(),
            &crate::RulesetCatalog::default(),
            &crate::MagicRules::default(),
            &crate::CraftingRules::default(),
            None,
            &crate::QuestRules::default(),
            &social,
        );
        assert_eq!(replay.active_scene, engine.state().active_scene);
        assert_eq!(replay.flags, engine.state().flags);
        assert_eq!(replay.relationships, engine.state().relationships);
        let mut restored: GameState = ron::from_str(&ron::to_string(&replay).unwrap()).unwrap();
        restored.active_scene = milestone.source_scene;
        let mut resumed = GameEngine::new(restored, 42).with_relationship_rules(rules);
        assert!(matches!(
            resumed
                .dispatch(GameCommand::Relationship(Box::new(command)))
                .first(),
            Some(GameEvent::CommandRejected { .. })
        ));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the gift regression checks transfer, cooldown, replay, and resume together"
    )]
    fn gifts_transfer_atomically_and_repeat_after_cooldown() {
        let actor = id("test.actor.iona");
        let item = id("test.item.food");
        let reaction = GiftReaction {
            preference: GiftPreference::Loved,
            required_tags: [id("test.tag.food")].into(),
            forbidden_tags: BTreeSet::new(),
            first_effects: vec![GiftImpact {
                axis: RelationshipAxis::Respect,
                amount: 2,
            }],
            repeat_effects: vec![GiftImpact {
                axis: RelationshipAxis::Respect,
                amount: 1,
            }],
            cooldown_minutes: 60,
            comment: "Thank you.".into(),
            memory: Some(id("test.memory.help")),
        };
        let mut default_reaction = reaction.clone();
        default_reaction.preference = GiftPreference::Neutral;
        default_reaction.required_tags.clear();
        let rules = rules()
            .with_gifts(vec![GiftProfile {
                actor: actor.clone(),
                scene: id("test.scene.hall"),
                location: Some(id("test.location.hall")),
                reactions: vec![reaction],
                default_reaction,
            }])
            .unwrap();
        let mut inventory = crate::InventoryRules::new();
        inventory
            .insert(
                item.clone(),
                crate::InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: Some(10),
                    quest_item: false,
                    equipment_slot: None,
                    equipment_requirements: vec![],
                    requires_attunement: false,
                    attunement_requirements: vec![],
                    incompatible_equipment_tags: BTreeSet::new(),
                },
            )
            .unwrap();
        inventory
            .set_item_tags(item.clone(), [id("test.tag.food")].into())
            .unwrap();
        let mut initial = state();
        initial.inventory = crate::Inventory::new(10);
        initial
            .inventory
            .add_stack(item.clone(), 3, &inventory)
            .unwrap();
        let mut engine =
            GameEngine::new_with_inventory_rules(initial.clone(), 42, inventory.clone())
                .with_relationship_rules(rules.clone());
        let command = RelationshipCommand::GiveGift {
            actor: actor.clone(),
            item: item.clone(),
        };
        let mut elsewhere = initial.clone();
        elsewhere.world.as_mut().unwrap().current_location = id("test.location.elsewhere");
        assert!(
            rules
                .plan_gift(&elsewhere, &actor, &item, engine.inventory_rules())
                .is_err()
        );
        let events = engine.dispatch(GameCommand::Relationship(Box::new(command.clone())));
        assert_eq!(engine.state().inventory.stacks()[&item], 2);
        assert_eq!(
            engine.state().relationships.actors[&actor].relationship[&RelationshipAxis::Respect],
            2
        );
        let before = engine.state().clone();
        assert!(matches!(
            engine
                .dispatch(GameCommand::Relationship(Box::new(command.clone())))
                .first(),
            Some(GameEvent::CommandRejected { .. })
        ));
        assert_eq!(engine.state().inventory, before.inventory);
        assert_eq!(engine.state().relationships, before.relationships);
        let mut replay = initial;
        let social = crate::SocialRules {
            relationships: rules.clone(),
            ..Default::default()
        };
        crate::apply_events_with_social_rules(
            &mut replay,
            &events,
            &inventory,
            &crate::LootRules::default(),
            &crate::RulesetCatalog::default(),
            &crate::MagicRules::default(),
            &crate::CraftingRules::default(),
            None,
            &crate::QuestRules::default(),
            &social,
        );
        assert_eq!(replay.inventory, before.inventory);
        assert_eq!(replay.relationships, before.relationships);
        let mut restored: GameState = ron::from_str(&ron::to_string(&before).unwrap()).unwrap();
        restored.world.as_mut().unwrap().clock.total_minutes = 60;
        let mut resumed = GameEngine::new_with_inventory_rules(restored, 42, inventory)
            .with_relationship_rules(rules);
        resumed.dispatch(GameCommand::Relationship(Box::new(command)));
        assert_eq!(resumed.state().inventory.stacks()[&item], 1);
        assert_eq!(
            resumed.state().relationships.actors[&actor].relationship[&RelationshipAxis::Respect],
            3
        );
    }

    #[test]
    fn attitude_boundaries_and_profiles_are_validated() {
        let profile = profile();
        assert!(profile.validate());
        for (score, band) in [
            (-15, AttitudeBand::Hostile),
            (-1, AttitudeBand::Hostile),
            (0, AttitudeBand::Neutral),
            (5, AttitudeBand::Neutral),
            (6, AttitudeBand::Warm),
            (15, AttitudeBand::Devoted),
        ] {
            assert_eq!(profile.band(score), Some(band));
        }
        assert_eq!(
            profile.score(&[(RelationshipAxis::Trust, 4)].into()),
            Some(12)
        );
        let mut invalid = profile.clone();
        invalid.thresholds.remove(0);
        assert!(!invalid.validate());
        let mut invalid = profile;
        invalid.weights.push(AttitudeWeight {
            axis: RelationshipAxis::Trust,
            weight: 1,
        });
        assert!(!invalid.validate());
    }

    #[test]
    fn dialogue_conditions_use_saved_memories_and_authored_attitudes() {
        let rules = rules();
        let mut engine = GameEngine::new(state(), 42).with_relationship_rules(rules.clone());
        let actor = id("test.actor.iona");
        let count = crate::SceneCondition::MemoryCountAtLeast {
            actor: actor.clone(),
            memory: id("test.memory.help"),
            minimum: 2,
        };
        let emotion = crate::SceneCondition::MemoryEmotion {
            actor: actor.clone(),
            emotion: MemoryEmotion::Gratitude,
        };
        let devoted = crate::SceneCondition::AttitudeAtLeast {
            actor,
            band: AttitudeBand::Devoted,
        };
        let matches = |state: &GameState, condition: &crate::SceneCondition| {
            crate::scene_condition_matches_with_relationships(state, condition, &rules)
        };
        assert!(!matches(engine.state(), &count));
        assert!(!matches(engine.state(), &emotion));
        assert!(!matches(engine.state(), &devoted));
        engine.dispatch(GameCommand::Relationship(Box::new(interact())));
        assert!(matches(engine.state(), &emotion));
        assert!(matches(engine.state(), &devoted));
        assert!(!matches(engine.state(), &count));
        let mut resumed = engine.state().clone();
        resumed.world.as_mut().unwrap().clock.total_minutes = 60;
        let mut engine = GameEngine::new(resumed, 42).with_relationship_rules(rules.clone());
        engine.dispatch(GameCommand::Relationship(Box::new(interact())));
        let encoded = ron::to_string(engine.state()).unwrap();
        let restored: GameState = ron::from_str(&encoded).unwrap();
        assert!(matches(&restored, &count));
        assert!(matches(&restored, &emotion));
        assert!(matches(&restored, &devoted));
    }

    #[test]
    fn interaction_clamps_and_replay_rejects_forged_results() {
        let rules = rules();
        let initial = state();
        let mut engine =
            GameEngine::new(initial.clone(), 42).with_relationship_rules(rules.clone());
        let events = engine.dispatch(GameCommand::Relationship(Box::new(interact())));
        assert!(
            matches!(events.as_slice(), [GameEvent::Relationship(event)] if matches!(event.as_ref(), RelationshipEvent::InteractionResolved { requested: 3, applied: 1, current: 5, .. }))
        );
        let unchanged = engine.state().relationships.clone();
        assert!(matches!(
            engine
                .dispatch(GameCommand::Relationship(Box::new(interact())))
                .as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(engine.state().relationships, unchanged);

        let mut replayed = initial.clone();
        let social_rules = crate::SocialRules {
            relationships: rules,
            ..crate::SocialRules::default()
        };
        let replay = |state: &mut GameState, events: &[GameEvent]| {
            crate::apply_events_with_social_rules(
                state,
                events,
                &crate::InventoryRules::default(),
                &crate::LootRules::default(),
                &crate::RulesetCatalog::default(),
                &crate::MagicRules::default(),
                &crate::CraftingRules::default(),
                None,
                &crate::QuestRules::default(),
                &social_rules,
            );
        };
        replay(&mut replayed, &events);
        assert_eq!(replayed.relationships, unchanged);
        let mut forged = events;
        let GameEvent::Relationship(event) = &mut forged[0] else {
            panic!("expected relationship event")
        };
        let RelationshipEvent::InteractionResolved { applied, .. } = event.as_mut() else {
            panic!("expected interaction")
        };
        *applied = 3;
        let mut rejected = initial.clone();
        replay(&mut rejected, &forged);
        assert_eq!(rejected, initial);
    }

    #[test]
    fn cooldown_discussion_expiry_and_save_resume_use_world_time() {
        let rules = rules();
        let mut engine = GameEngine::new(state(), 42).with_relationship_rules(rules.clone());
        engine.dispatch(GameCommand::Relationship(Box::new(interact())));
        let encoded = ron::to_string(engine.state()).unwrap();
        let mut resumed: GameState = ron::from_str(&encoded).unwrap();
        assert_eq!(resumed.relationships, engine.state().relationships);
        let discussion = RelationshipCommand::MarkMemoryDiscussed {
            actor: id("test.actor.iona"),
            memory: id("test.memory.help"),
            source_event: 0,
        };
        resumed.world.as_mut().unwrap().clock.total_minutes = 59;
        assert!(rules.plan(&resumed, &interact()).is_err());
        resumed.world.as_mut().unwrap().clock.total_minutes = 60;
        assert!(rules.plan(&resumed, &interact()).is_ok());
        let mut engine =
            GameEngine::new(resumed.clone(), 42).with_relationship_rules(rules.clone());
        engine.dispatch(GameCommand::Relationship(Box::new(discussion.clone())));
        assert!(engine.state().relationships.actors[&id("test.actor.iona")].memories[0].discussed);
        assert!(rules.plan(engine.state(), &discussion).is_err());
        resumed.world.as_mut().unwrap().clock.total_minutes = 120;
        assert!(rules.plan(&resumed, &discussion).is_err());
        resumed.active_scene = id("test.scene.away");
        assert!(rules.plan(&resumed, &interact()).is_err());
        assert!(rules.plan(&resumed, &discussion).is_err());
    }

    #[test]
    fn legacy_saves_start_with_empty_relationships() {
        let original = state();
        let encoded = ron::to_string(&original).unwrap();
        assert!(!encoded.contains("relationships:"));
        let decoded: GameState = ron::from_str(&encoded).unwrap();
        assert!(decoded.relationships.is_empty());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the test follows save, replay, forgery, and expiry as one feature lifecycle"
    )]
    fn social_veela_charm_uses_hostile_advantage_and_expires_on_world_time() {
        let rules = veela_rules(-20);
        let mut initial = veela_state(true);
        initial.rng_seed = 42;
        let mut engine = crate::GameEngine::new_with_ruleset(
            initial.clone(),
            42,
            crate::InventoryRules::default(),
            charm_ruleset(),
        )
        .with_relationship_rules(rules.clone());
        assert!(
            engine
                .veela_charm_options()
                .iter()
                .any(|(actor, _)| { actor == &id("test.actor.iona") })
        );

        let events = engine.dispatch(GameCommand::Relationship(Box::new(
            RelationshipCommand::UseVeelaCharm {
                actor: id("test.actor.iona"),
            },
        )));
        let GameEvent::Relationship(event) = &events[0] else {
            panic!("expected the atomic charm result")
        };
        let RelationshipEvent::VeelaCharmResolved {
            roll,
            previous_resource,
            current_resource,
            success,
            current_charms,
            ..
        } = event.as_ref()
        else {
            panic!("expected the Veela Charm result")
        };
        assert!(!success);
        assert_eq!(roll.request.mode, crate::RollMode::Advantage);
        assert_eq!(previous_resource.current, 1);
        assert_eq!(current_resource.current, 0);
        assert_eq!(current_charms.len(), 1);
        assert!(matches!(events.get(1), Some(GameEvent::DiceRolled { .. })));
        let actor = id("test.actor.iona");
        assert_eq!(
            engine.state().relationships.actors[&actor].veela_charms,
            *current_charms
        );
        assert!(
            engine
                .relationship_rules()
                .veela_charm_is_active(engine.state(), &actor)
        );
        assert_eq!(
            engine.relationship_rules().attitude(engine.state(), &actor),
            Some(AttitudeBand::Warm)
        );
        assert_eq!(
            engine
                .relationship_rules()
                .veela_charm_minutes_remaining(engine.state(), &actor),
            Some(60)
        );

        let social = crate::SocialRules {
            relationships: rules.clone(),
            ..crate::SocialRules::default()
        };
        let mut replayed = initial.clone();
        crate::apply_events_with_social_rules(
            &mut replayed,
            &events,
            &crate::InventoryRules::default(),
            &crate::LootRules::default(),
            &charm_ruleset(),
            &crate::MagicRules::default(),
            &crate::CraftingRules::default(),
            None,
            &crate::QuestRules::default(),
            &social,
        );
        assert_eq!(replayed.relationships, engine.state().relationships);
        assert_eq!(replayed.character, engine.state().character);
        assert_eq!(replayed.rng_counter, engine.state().rng_counter);

        let mut forged = events.clone();
        let GameEvent::Relationship(event) = &mut forged[0] else {
            panic!("expected the atomic charm result")
        };
        let RelationshipEvent::VeelaCharmResolved { dc, .. } = event.as_mut() else {
            panic!("expected the Veela Charm result")
        };
        *dc = dc.saturating_add(1);
        let mut rejected = initial.clone();
        crate::apply_events_with_social_rules(
            &mut rejected,
            &forged,
            &crate::InventoryRules::default(),
            &crate::LootRules::default(),
            &charm_ruleset(),
            &crate::MagicRules::default(),
            &crate::CraftingRules::default(),
            None,
            &crate::QuestRules::default(),
            &social,
        );
        assert_eq!(rejected.relationships, initial.relationships);
        assert_eq!(rejected.rng_counter, 0);

        let mut resumed: GameState =
            ron::from_str(&ron::to_string(engine.state()).unwrap()).unwrap();
        resumed.world.as_mut().unwrap().clock.total_minutes = 60;
        assert!(!rules.veela_charm_is_active(&resumed, &actor));
        assert!(rules.actor_knows_veela_charm(&resumed, &actor));
        assert_eq!(rules.veela_charm_minutes_remaining(&resumed, &actor), None);
    }

    #[test]
    fn social_veela_charm_is_single_use_and_nonhostile_targets_roll_normally() {
        let rules = veela_rules(20);
        let initial = veela_state(false);
        let mut engine = crate::GameEngine::new_with_ruleset(
            initial,
            77,
            crate::InventoryRules::default(),
            charm_ruleset(),
        )
        .with_relationship_rules(rules);
        let command = GameCommand::Relationship(Box::new(RelationshipCommand::UseVeelaCharm {
            actor: id("test.actor.iona"),
        }));
        let events = engine.dispatch(command.clone());
        assert!(matches!(
            &events[0],
            GameEvent::Relationship(event)
                if matches!(event.as_ref(), RelationshipEvent::VeelaCharmResolved { roll, success: true, .. }
                    if roll.request.mode == crate::RollMode::Normal)
        ));
        let before = engine.state().clone();
        assert!(matches!(
            engine.dispatch(command).as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(engine.state().relationships, before.relationships);
        assert_eq!(engine.state().rng_counter, before.rng_counter);
    }

    #[test]
    fn veela_charm_profiles_validate_actor_and_saving_throw_modifier() {
        assert!(
            rules()
                .with_veela_charm_targets(vec![VeelaCharmTarget {
                    actor: id("test.actor.missing"),
                    wisdom_save_modifier: 0,
                }])
                .is_err()
        );
        assert!(
            rules()
                .with_veela_charm_targets(vec![VeelaCharmTarget {
                    actor: id("test.actor.iona"),
                    wisdom_save_modifier: 21,
                }])
                .is_err()
        );
        assert!(
            rules()
                .with_veela_charm_targets(vec![
                    VeelaCharmTarget {
                        actor: id("test.actor.iona"),
                        wisdom_save_modifier: 0,
                    },
                    VeelaCharmTarget {
                        actor: id("test.actor.iona"),
                        wisdom_save_modifier: 1,
                    },
                ])
                .is_err()
        );
        let old_actor: ActorState = ron::from_str("(relationship: {}, memories: [])").unwrap();
        assert!(old_actor.veela_charms.is_empty());
    }
}
