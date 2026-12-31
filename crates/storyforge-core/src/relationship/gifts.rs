//! Authored gift preferences and atomic inventory transfers.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{Memory, MemoryRepeat, RelationshipAxis, RelationshipRules};
use crate::{ContentId, GameState, InventoryRules};

/// An NPC's response to a gift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GiftPreference {
    /// A particularly welcome gift.
    Loved,
    /// A welcome gift.
    Liked,
    /// A gift with no strong preference.
    Neutral,
    /// An unwelcome gift.
    Disliked,
    /// An offensive gift.
    Hated,
}

/// One authored change to a relationship axis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GiftImpact {
    /// Dimension affected.
    pub axis: RelationshipAxis,
    /// Signed change before clamping.
    pub amount: i8,
}

/// A response selected by the tags on the gifted item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GiftReaction {
    /// Visible preference.
    pub preference: GiftPreference,
    /// All these tags must be present.
    #[serde(default)]
    pub required_tags: BTreeSet<ContentId>,
    /// None of these tags may be present.
    #[serde(default)]
    pub forbidden_tags: BTreeSet<ContentId>,
    /// Effects on the first gift of this item to this actor.
    #[serde(default)]
    pub first_effects: Vec<GiftImpact>,
    /// Effects on later gifts of the same item.
    #[serde(default)]
    pub repeat_effects: Vec<GiftImpact>,
    /// Minimum delay before the actor accepts another gift.
    pub cooldown_minutes: u32,
    /// Authored response shown to the player.
    pub comment: String,
    /// Optional memory created on the first eligible gift.
    #[serde(default)]
    pub memory: Option<ContentId>,
}

/// Gift preferences for an actor in a particular scene.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GiftProfile {
    /// Recipient.
    pub actor: ContentId,
    /// Scene in which gifts can be offered.
    pub scene: ContentId,
    /// Optional world location where the recipient is present.
    #[serde(default)]
    pub location: Option<ContentId>,
    /// Ordered tag matches, with the first match taking precedence.
    pub reactions: Vec<GiftReaction>,
    /// Response when no tag rule matches.
    pub default_reaction: GiftReaction,
}

/// One accepted gift, retained for cooldown and repeat checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GiftRecord {
    /// Item given.
    pub item: ContentId,
    /// Response selected.
    pub preference: GiftPreference,
    /// World minute when the gift was given.
    pub given_at: u64,
    /// Earliest minute for another gift to this actor.
    pub available_after: u64,
}

/// A validated gift and its relationship effects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GiftResolution {
    /// Recipient.
    pub actor: ContentId,
    /// Accepted item and cooldown.
    pub record: GiftRecord,
    /// Final axis values after applying the authored effects.
    pub axes: BTreeMap<RelationshipAxis, i8>,
    /// Optional newly created memory.
    pub memory: Option<Memory>,
    /// Authored response.
    pub comment: String,
}

impl RelationshipRules {
    /// Installs validated gift profiles for existing actors.
    ///
    /// # Errors
    /// Returns an error for duplicate actors, invalid reactions, or unknown memories.
    pub fn with_gifts(mut self, profiles: Vec<GiftProfile>) -> Result<Self, String> {
        for profile in profiles {
            if !self.actors.contains_key(&profile.actor)
                || self.gifts.contains_key(&profile.actor)
                || !profile.default_reaction.required_tags.is_empty()
                || !profile.default_reaction.forbidden_tags.is_empty()
                || profile
                    .reactions
                    .iter()
                    .chain([&profile.default_reaction])
                    .any(|reaction| {
                        reaction.comment.trim().is_empty()
                            || reaction.cooldown_minutes == 0
                            || !reaction.required_tags.is_disjoint(&reaction.forbidden_tags)
                            || reaction
                                .memory
                                .as_ref()
                                .is_some_and(|id| !self.memories.contains_key(id))
                            || reaction
                                .first_effects
                                .iter()
                                .chain(&reaction.repeat_effects)
                                .any(|impact| {
                                    impact.amount == 0 || !(-10..=10).contains(&impact.amount)
                                })
                    })
            {
                return Err(format!("invalid gift profile for `{}`", profile.actor));
            }
            self.gifts.insert(profile.actor.clone(), profile);
        }
        Ok(self)
    }

    /// Returns the gift profile for an actor, if one is authored.
    #[must_use]
    pub fn gift_profile(&self, actor: &ContentId) -> Option<&GiftProfile> {
        self.gifts.get(actor)
    }

    /// Previews a gift without removing the item or changing the relationship.
    ///
    /// # Errors
    /// Returns the first unmet scene, inventory, or cooldown requirement.
    pub fn plan_gift(
        &self,
        state: &GameState,
        actor: &ContentId,
        item: &ContentId,
        inventory_rules: &InventoryRules,
    ) -> Result<GiftResolution, String> {
        let profile = self
            .gifts
            .get(actor)
            .ok_or("this actor does not accept gifts")?;
        if profile.scene != state.active_scene
            || state.world.as_ref().is_none_or(|world| {
                world.journey.is_some()
                    || profile
                        .location
                        .as_ref()
                        .is_some_and(|location| location != &world.current_location)
            })
            || state
                .combat
                .as_ref()
                .is_some_and(|combat| combat.outcome.is_none())
        {
            return Err("this actor is unavailable here".into());
        }
        let now = state
            .world
            .as_ref()
            .map_or(0, |world| world.clock.total_minutes);
        let history = state.relationships.gifts.get(actor);
        if history
            .and_then(|entries| entries.last())
            .is_some_and(|entry| now < entry.available_after)
        {
            return Err("this actor needs time before accepting another gift".into());
        }
        let mut inventory = state.inventory.clone();
        inventory
            .remove_stack(item, 1, inventory_rules)
            .map_err(|error| error.to_string())?;
        let empty = BTreeSet::new();
        let tags = inventory_rules.item_tags(item).unwrap_or(&empty);
        let reaction = profile
            .reactions
            .iter()
            .find(|reaction| {
                reaction.required_tags.is_subset(tags) && reaction.forbidden_tags.is_disjoint(tags)
            })
            .unwrap_or(&profile.default_reaction);
        let repeated =
            history.is_some_and(|entries| entries.iter().any(|entry| &entry.item == item));
        let mut axes = self.relationship(state, actor).ok_or("unknown actor")?;
        if axes.values().any(|value| !(-5..=5).contains(value)) {
            return Err("invalid saved relationship".into());
        }
        for impact in if repeated {
            &reaction.repeat_effects
        } else {
            &reaction.first_effects
        } {
            let value = axes.entry(impact.axis).or_default();
            *value = value.saturating_add(impact.amount).clamp(-5, 5);
        }
        let memory = self.gift_memory(state, actor, reaction, now)?;
        Ok(GiftResolution {
            actor: actor.clone(),
            record: GiftRecord {
                item: item.clone(),
                preference: reaction.preference,
                given_at: now,
                available_after: now.saturating_add(u64::from(reaction.cooldown_minutes)),
            },
            axes,
            memory,
            comment: reaction.comment.clone(),
        })
    }

    fn gift_memory(
        &self,
        state: &GameState,
        actor: &ContentId,
        reaction: &GiftReaction,
        now: u64,
    ) -> Result<Option<Memory>, String> {
        let Some(id) = &reaction.memory else {
            return Ok(None);
        };
        let definition = self.memories.get(id).ok_or("unknown gift memory")?;
        let prior = state
            .relationships
            .actors
            .get(actor)
            .and_then(|entry| entry.memories.iter().rev().find(|memory| &memory.id == id));
        if prior.is_some_and(|memory| match definition.repeat {
            MemoryRepeat::Once => true,
            MemoryRepeat::AfterMinutes(minutes) => {
                now < memory.created_at.saturating_add(u64::from(minutes))
            }
        }) {
            return Ok(None);
        }
        let source_event = state.relationships.next_source_event;
        source_event
            .checked_add(1)
            .ok_or("memory occurrence limit reached")?;
        Ok(Some(Memory {
            id: id.clone(),
            source_event,
            summary: definition.summary.clone(),
            emotion: definition.emotion,
            arc: definition.arc.clone(),
            discussed: false,
            created_at: now,
            expires_at: definition
                .expires_after_minutes
                .map(|minutes| now.saturating_add(u64::from(minutes))),
        }))
    }

    pub(crate) fn apply_gift(
        &self,
        state: &mut GameState,
        gift: &GiftResolution,
        rules: &InventoryRules,
    ) {
        if self
            .plan_gift(state, &gift.actor, &gift.record.item, rules)
            .as_ref()
            != Ok(gift)
        {
            return;
        }
        let mut inventory = state.inventory.clone();
        if inventory.remove_stack(&gift.record.item, 1, rules).is_err() {
            return;
        }
        let Some(initial) = self.actors.get(&gift.actor) else {
            return;
        };
        let actor = state
            .relationships
            .actors
            .entry(gift.actor.clone())
            .or_insert_with(|| super::ActorState {
                relationship: initial.relationship.clone(),
                memories: Vec::new(),
                ..super::ActorState::default()
            });
        actor.relationship.clone_from(&gift.axes);
        if let Some(memory) = &gift.memory {
            actor.memories.push(memory.clone());
            state.relationships.next_source_event += 1;
        }
        state.inventory = inventory;
        state
            .relationships
            .gifts
            .entry(gift.actor.clone())
            .or_default()
            .push(gift.record.clone());
    }
}
