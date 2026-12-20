use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{ContentId, GameState};

/// A named reputation tier with an inclusive lower bound.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReputationRank {
    /// Stable rank identifier within the faction.
    pub id: String,
    /// Lowest reputation belonging to this rank.
    pub minimum: i16,
    /// Player-facing rank name.
    pub name: String,
}

/// A group within a faction that can lead its policies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionGroup {
    /// Stable subgroup identifier.
    pub id: ContentId,
    /// Player-facing name.
    pub name: String,
}

/// Campaign-authored faction and its public relationships.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionDefinition {
    /// Stable faction identifier.
    pub id: ContentId,
    /// Player-facing name.
    pub name: String,
    /// Public reputation tiers covering -100 through 100.
    pub ranks: Vec<ReputationRank>,
    /// Internal groups with distinct policies.
    #[serde(default)]
    pub groups: Vec<FactionGroup>,
    /// Group initially responsible for leadership.
    #[serde(default)]
    pub initial_leader: Option<ContentId>,
    /// Public allies.
    #[serde(default)]
    pub allies: Vec<ContentId>,
    /// Public rivals.
    #[serde(default)]
    pub rivals: Vec<ContentId>,
    /// Relationships in this list may be explicitly one-sided.
    #[serde(default)]
    pub one_sided: BTreeSet<ContentId>,
    /// Goals already known to the player.
    #[serde(default)]
    pub known_goals: Vec<String>,
    /// Related faction quests, shown when discovered.
    #[serde(default)]
    pub quests: Vec<ContentId>,
}

/// An authored, one-time change to reputation or leadership.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionAction {
    /// Stable reason for the ledger entry.
    pub id: ContentId,
    /// Faction affected by the action.
    pub faction: ContentId,
    /// Scene where the action is available.
    pub scene: ContentId,
    /// Player-facing choice and ledger description.
    pub label: String,
    /// Requested reputation change, clamped to the supported range.
    #[serde(default)]
    pub amount: i16,
    /// Optional subgroup selected to lead the faction.
    #[serde(default)]
    pub leader: Option<ContentId>,
}

/// One validated reputation change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReputationChange {
    /// Reputation before the action.
    pub previous: i16,
    /// Authored change before clamping.
    pub requested: i16,
    /// Change actually applied.
    pub applied: i16,
    /// Resulting reputation.
    pub current: i16,
    /// Prior rank identifier.
    pub previous_rank: String,
    /// New rank identifier.
    pub current_rank: String,
}

/// A permanent, attributable faction reputation entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReputationEntry {
    /// Faction whose reputation changed.
    pub faction: ContentId,
    /// Authored reason identifier.
    pub reason: ContentId,
    /// Stable social event number.
    pub source_event: u64,
    /// Recorded change and rank transition.
    pub change: ReputationChange,
}

/// Persistent faction ledger and leadership choices.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionState {
    /// Ordered reputation history.
    pub ledger: Vec<ReputationEntry>,
    /// Leadership overrides keyed by faction.
    pub leaders: BTreeMap<ContentId, ContentId>,
    /// One-time actions already resolved.
    pub completed_actions: BTreeSet<ContentId>,
    /// Next faction event number.
    pub next_source_event: u64,
}

impl FactionState {
    /// Whether this save has any faction history.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ledger.is_empty()
            && self.leaders.is_empty()
            && self.completed_actions.is_empty()
            && self.next_source_event == 0
    }
}

/// Player intent to resolve a campaign-authored faction action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FactionCommand {
    /// Apply an available, one-time action.
    Apply {
        /// Authored action identifier.
        action: ContentId,
    },
}

/// Replayable result of a faction action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionEvent {
    /// Authored action and reason.
    pub action: ContentId,
    /// Affected faction.
    pub faction: ContentId,
    /// Stable faction event number.
    pub source_event: u64,
    /// Optional reputation and rank transition.
    pub reputation: Option<ReputationChange>,
    /// Optional leadership transition, containing the new subgroup.
    pub leader: Option<ContentId>,
}

/// Validated faction definitions and actions.
#[derive(Debug, Clone, Default)]
pub struct FactionRules {
    factions: BTreeMap<ContentId, FactionDefinition>,
    actions: BTreeMap<ContentId, FactionAction>,
}

impl FactionRules {
    /// Installs authored starting leaders without replacing saved choices.
    pub fn initialize(&self, state: &mut GameState) {
        for faction in self.factions.values() {
            if let Some(leader) = &faction.initial_leader {
                state
                    .factions
                    .leaders
                    .entry(faction.id.clone())
                    .or_insert_with(|| leader.clone());
            }
        }
    }

    /// Validates rank coverage, subgroup membership, and faction relationships.
    ///
    /// # Errors
    /// Returns a diagnostic for invalid or duplicate definitions and references.
    pub fn new(
        factions: Vec<FactionDefinition>,
        actions: Vec<FactionAction>,
    ) -> Result<Self, String> {
        let mut rules = Self::default();
        let mut group_ids = BTreeSet::new();
        for mut faction in factions {
            faction.ranks.sort_by_key(|rank| rank.minimum);
            let mut rank_ids = BTreeSet::new();
            let mut minima = BTreeSet::new();
            if faction.name.trim().is_empty()
                || faction
                    .ranks
                    .first()
                    .is_none_or(|rank| rank.minimum != -100)
                || faction.ranks.iter().any(|rank| {
                    rank.id.trim().is_empty()
                        || rank.name.trim().is_empty()
                        || !(-100..=100).contains(&rank.minimum)
                        || !rank_ids.insert(rank.id.clone())
                        || !minima.insert(rank.minimum)
                })
                || faction.groups.iter().any(|group| {
                    group.name.trim().is_empty() || !group_ids.insert(group.id.clone())
                })
                || faction
                    .known_goals
                    .iter()
                    .any(|goal| goal.trim().is_empty())
                || faction.quests.iter().collect::<BTreeSet<_>>().len() != faction.quests.len()
                || faction
                    .initial_leader
                    .as_ref()
                    .is_some_and(|leader| !faction.groups.iter().any(|group| &group.id == leader))
            {
                return Err(format!("invalid faction `{}`", faction.id));
            }
            let id = faction.id.clone();
            if rules.factions.insert(id.clone(), faction).is_some() {
                return Err(format!("duplicate faction `{id}`"));
            }
        }
        for faction in rules.factions.values() {
            let mut relations = BTreeSet::new();
            for (targets, allies) in [(&faction.allies, true), (&faction.rivals, false)] {
                for target in targets {
                    let Some(other) = rules.factions.get(target) else {
                        return Err(format!("unknown faction `{target}`"));
                    };
                    let reciprocal = if allies { &other.allies } else { &other.rivals };
                    if target == &faction.id
                        || !relations.insert(target)
                        || (!reciprocal.contains(&faction.id)
                            && !faction.one_sided.contains(target))
                    {
                        return Err(format!(
                            "inconsistent faction relationship `{} / {target}`",
                            faction.id
                        ));
                    }
                }
            }
            if faction.one_sided.iter().any(|id| !relations.contains(id)) {
                return Err(format!(
                    "invalid one-sided relationship for `{}`",
                    faction.id
                ));
            }
        }
        for action in actions {
            let Some(faction) = rules.factions.get(&action.faction) else {
                return Err(format!("unknown faction in action `{}`", action.id));
            };
            if action.label.trim().is_empty()
                || (action.amount == 0 && action.leader.is_none())
                || !(-200..=200).contains(&action.amount)
                || action
                    .leader
                    .as_ref()
                    .is_some_and(|leader| !faction.groups.iter().any(|group| &group.id == leader))
            {
                return Err(format!("invalid faction action `{}`", action.id));
            }
            let id = action.id.clone();
            if rules.actions.insert(id.clone(), action).is_some() {
                return Err(format!("duplicate faction action `{id}`"));
            }
        }
        Ok(rules)
    }

    /// Iterates factions in stable ID order.
    pub fn factions(&self) -> impl Iterator<Item = &FactionDefinition> {
        self.factions.values()
    }

    /// Iterates actions in stable ID order.
    pub fn actions(&self) -> impl Iterator<Item = &FactionAction> {
        self.actions.values()
    }

    /// Returns the current public reputation from the ledger.
    #[must_use]
    pub fn reputation(state: &GameState, faction: &ContentId) -> i16 {
        state
            .factions
            .ledger
            .iter()
            .rev()
            .find(|entry| &entry.faction == faction)
            .map_or(0, |entry| entry.change.current)
    }

    /// Returns the current rank for a validated faction.
    #[must_use]
    pub fn rank<'a>(
        &'a self,
        state: &GameState,
        faction: &ContentId,
    ) -> Option<&'a ReputationRank> {
        let score = Self::reputation(state, faction);
        self.factions
            .get(faction)?
            .ranks
            .iter()
            .rev()
            .find(|rank| rank.minimum <= score)
    }

    /// Plans an independently authored faction reaction to a regional event.
    ///
    /// # Errors
    /// Returns an error for an unknown faction, invalid amount, or exhausted ledger.
    pub fn plan_reputation_change(
        &self,
        state: &GameState,
        faction: &ContentId,
        reason: &ContentId,
        amount: i16,
    ) -> Result<FactionEvent, String> {
        let definition = self.factions.get(faction).ok_or("unknown faction")?;
        let previous = Self::reputation(state, faction);
        if !(-100..=100).contains(&previous) || !(-200..=200).contains(&amount) || amount == 0 {
            return Err("invalid faction reaction".into());
        }
        state
            .factions
            .next_source_event
            .checked_add(1)
            .ok_or("faction event limit reached")?;
        let current = previous.saturating_add(amount).clamp(-100, 100);
        let rank_at = |score| {
            definition
                .ranks
                .iter()
                .rev()
                .find(|rank| rank.minimum <= score)
                .map(|rank| rank.id.clone())
                .ok_or("invalid faction rank")
        };
        Ok(FactionEvent {
            action: reason.clone(),
            faction: faction.clone(),
            source_event: state.factions.next_source_event,
            reputation: Some(ReputationChange {
                previous,
                requested: amount,
                applied: current - previous,
                current,
                previous_rank: rank_at(previous)?,
                current_rank: rank_at(current)?,
            }),
            leader: None,
        })
    }

    /// Returns the current leadership group, including the authored default.
    #[must_use]
    pub fn leader<'a>(
        &'a self,
        state: &'a GameState,
        faction: &ContentId,
    ) -> Option<&'a ContentId> {
        state
            .factions
            .leaders
            .get(faction)
            .or_else(|| self.factions.get(faction)?.initial_leader.as_ref())
    }

    /// Previews a faction action without changing state.
    ///
    /// # Errors
    /// Returns why the action is unavailable.
    pub fn plan(
        &self,
        state: &GameState,
        command: &FactionCommand,
    ) -> Result<FactionEvent, String> {
        let FactionCommand::Apply { action } = command;
        let action = self.actions.get(action).ok_or("unknown faction action")?;
        if action.scene != state.active_scene
            || state
                .combat
                .as_ref()
                .is_some_and(|combat| combat.outcome.is_none())
            || state.factions.completed_actions.contains(&action.id)
        {
            return Err("faction action is unavailable here or already completed".into());
        }
        state
            .factions
            .next_source_event
            .checked_add(1)
            .ok_or("faction event limit reached")?;
        let previous = Self::reputation(state, &action.faction);
        if !(-100..=100).contains(&previous) {
            return Err("invalid saved reputation".into());
        }
        let current = (previous + action.amount).clamp(-100, 100);
        let reputation = if action.amount == 0 {
            None
        } else {
            let faction = &self.factions[&action.faction];
            let rank_at = |score| {
                faction
                    .ranks
                    .iter()
                    .rev()
                    .find(|rank| rank.minimum <= score)
                    .map(|rank| rank.id.clone())
            };
            Some(ReputationChange {
                previous,
                requested: action.amount,
                applied: current - previous,
                current,
                previous_rank: rank_at(previous).ok_or("invalid prior reputation")?,
                current_rank: rank_at(current).ok_or("invalid reputation")?,
            })
        };
        let leader = action
            .leader
            .clone()
            .filter(|leader| state.factions.leaders.get(&action.faction) != Some(leader));
        if reputation.is_none() && leader.is_none() {
            return Err("the requested leadership is already in place".into());
        }
        Ok(FactionEvent {
            action: action.id.clone(),
            faction: action.faction.clone(),
            source_event: state.factions.next_source_event,
            reputation,
            leader,
        })
    }

    pub(crate) fn apply(state: &mut GameState, event: &FactionEvent) {
        if let Some(change) = &event.reputation {
            state.factions.ledger.push(ReputationEntry {
                faction: event.faction.clone(),
                reason: event.action.clone(),
                source_event: event.source_event,
                change: change.clone(),
            });
        }
        if let Some(leader) = &event.leader {
            state
                .factions
                .leaders
                .insert(event.faction.clone(), leader.clone());
        }
        state
            .factions
            .completed_actions
            .insert(event.action.clone());
        state.factions.next_source_event += 1;
    }
}

/// Validated campaign rules for NPC relationships and factions.
#[derive(Debug, Clone, Default)]
pub struct SocialRules {
    /// Companion goals and scheduled downtime.
    pub companion_world: crate::CompanionWorldRules,
    /// Regional influence, access and income rules.
    pub regions: crate::RegionRules,
    /// NPC relationship rules.
    pub relationships: crate::RelationshipRules,
    /// Faction reputation and leadership rules.
    pub factions: FactionRules,
    /// Companion recruitment, approval, and control rules.
    pub companions: crate::CompanionRules,
    /// Authored sources and confidence for investigations.
    pub secrets: crate::SecretRules,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GameCommand, GameEngine, GameEvent, SceneCondition, scene_condition_matches};

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn faction() -> FactionDefinition {
        FactionDefinition {
            id: id("test.faction.watch"),
            name: "Watch".into(),
            ranks: [
                (-100, "hostile"),
                (0, "neutral"),
                (20, "trusted"),
                (100, "honored"),
            ]
            .into_iter()
            .map(|(minimum, name)| ReputationRank {
                id: name.into(),
                minimum,
                name: name.into(),
            })
            .collect(),
            groups: vec![
                FactionGroup {
                    id: id("test.group.watch"),
                    name: "Watch".into(),
                },
                FactionGroup {
                    id: id("test.group.aid"),
                    name: "Aid".into(),
                },
            ],
            initial_leader: Some(id("test.group.watch")),
            allies: Vec::new(),
            rivals: Vec::new(),
            one_sided: BTreeSet::new(),
            known_goals: Vec::new(),
            quests: Vec::new(),
        }
    }

    fn action(name: &str, amount: i16, leader: Option<ContentId>) -> FactionAction {
        FactionAction {
            id: id(name),
            faction: id("test.faction.watch"),
            scene: id("test.scene.hall"),
            label: name.into(),
            amount,
            leader,
        }
    }

    #[test]
    fn ledger_thresholds_clamping_leadership_and_replay() {
        let rules = FactionRules::new(
            vec![faction()],
            vec![
                action("test.action.help", 20, None),
                action("test.action.great", 200, None),
                action("test.action.change", 0, Some(id("test.group.aid"))),
            ],
        )
        .unwrap();
        let social = SocialRules {
            factions: rules.clone(),
            ..SocialRules::default()
        };
        let mut engine = GameEngine::new(GameState::new(id("test.scene.hall")), 42)
            .with_social_rules(social.clone());
        let initial = engine.state().clone();
        assert!(scene_condition_matches(
            &initial,
            &SceneCondition::FactionLeader {
                faction: id("test.faction.watch"),
                group: id("test.group.watch")
            }
        ));
        let mut events = Vec::new();
        for action in [
            "test.action.help",
            "test.action.great",
            "test.action.change",
        ] {
            events.extend(
                engine.dispatch(GameCommand::Faction(Box::new(FactionCommand::Apply {
                    action: id(action),
                }))),
            );
        }
        let state = engine.state();
        assert_eq!(
            rules.rank(state, &id("test.faction.watch")).unwrap().id,
            "honored"
        );
        assert_eq!(state.factions.ledger[0].change.current_rank, "trusted");
        assert_eq!(state.factions.ledger[1].change.applied, 80);
        assert!(scene_condition_matches(
            state,
            &SceneCondition::FactionLeader {
                faction: id("test.faction.watch"),
                group: id("test.group.aid")
            }
        ));
        assert!(scene_condition_matches(
            state,
            &SceneCondition::FactionReputationAtLeast {
                faction: id("test.faction.watch"),
                minimum: 100
            }
        ));
        assert!(matches!(
            engine
                .dispatch(GameCommand::Faction(Box::new(FactionCommand::Apply {
                    action: id("test.action.help")
                })))
                .as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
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
        let mut restored = initial.clone();
        replay(&mut restored, &events);
        assert_eq!(restored.factions, engine.state().factions);
        let mut forged = events;
        let GameEvent::Faction(event) = &mut forged[0] else {
            panic!("expected faction event")
        };
        event.reputation.as_mut().unwrap().applied = 100;
        let mut rejected = initial.clone();
        replay(&mut rejected, &forged);
        assert_eq!(rejected, initial);
        let encoded = ron::to_string(engine.state()).unwrap();
        let decoded: GameState = ron::from_str(&encoded).unwrap();
        assert_eq!(decoded.factions, engine.state().factions);
    }

    #[test]
    fn invalid_ranks_groups_and_relationships_are_rejected() {
        let mut invalid = faction();
        invalid.ranks.remove(0);
        assert!(FactionRules::new(vec![invalid], Vec::new()).is_err());
        let mut invalid = faction();
        invalid.initial_leader = Some(id("test.group.missing"));
        assert!(FactionRules::new(vec![invalid], Vec::new()).is_err());
        let mut invalid = faction();
        invalid.allies.push(id("test.faction.road"));
        let mut other = faction();
        other.id = id("test.faction.road");
        other.groups.clear();
        other.initial_leader = None;
        assert!(FactionRules::new(vec![invalid.clone(), other.clone()], Vec::new()).is_err());
        invalid.one_sided.insert(other.id.clone());
        assert!(FactionRules::new(vec![invalid, other], Vec::new()).is_ok());
        assert!(
            FactionRules::new(
                vec![faction()],
                vec![action("test.action.bad", 0, Some(id("test.group.missing")))]
            )
            .is_err()
        );
    }
}
