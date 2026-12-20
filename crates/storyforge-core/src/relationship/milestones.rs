//! Once-only relationship scenes and their authored consequences.

use serde::{Deserialize, Serialize};

use super::{AttitudeBand, RelationshipRules};
use crate::{ContentId, GameState, SceneEffect};

/// The kind of story moment associated with a relationship milestone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelationshipMilestoneKind {
    /// A character offers a benefit.
    Reward,
    /// An unfavorable relationship creates a complication.
    Complication,
    /// An authored duel becomes available.
    Duel,
    /// An authored combat becomes available.
    Combat,
}

/// A character-specific scene available at an exact attitude band.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationshipMilestone {
    /// Stable identifier, claimed once per save.
    pub id: ContentId,
    /// Actor whose attitude controls the milestone.
    pub actor: ContentId,
    /// Scene in which the actor offers the milestone.
    pub source_scene: ContentId,
    /// Optional location where the actor must be present.
    #[serde(default)]
    pub location: Option<ContentId>,
    /// Required current attitude.
    pub band: AttitudeBand,
    /// Narrative category for presentation and validation.
    pub kind: RelationshipMilestoneKind,
    /// Scene entered when the milestone is claimed.
    pub scene: ContentId,
    /// Optional alternative route from the milestone scene.
    #[serde(default)]
    pub fallback_scene: Option<ContentId>,
    /// Declarative effects granted once on entering the scene.
    #[serde(default)]
    pub effects: Vec<SceneEffect>,
}

impl RelationshipRules {
    /// Installs validated, once-only milestones.
    ///
    /// # Errors
    /// Returns an error for duplicate IDs, unknown actors, or invalid scene boundaries.
    pub fn with_milestones(
        mut self,
        milestones: Vec<RelationshipMilestone>,
    ) -> Result<Self, String> {
        for milestone in milestones {
            if !self.actors.contains_key(&milestone.actor)
                || milestone.source_scene == milestone.scene
                || milestone.fallback_scene.as_ref() == Some(&milestone.scene)
                || (matches!(milestone.kind, RelationshipMilestoneKind::Duel | RelationshipMilestoneKind::Combat)
                    && milestone.fallback_scene.is_none())
                || self.milestones.contains_key(&milestone.id)
                || milestone.effects.iter().any(|effect| matches!(effect,
                    SceneEffect::SetFlag { key, .. } | SceneEffect::AddFlag { key, .. } if key.trim().is_empty()))
            {
                return Err(format!("invalid relationship milestone `{}`", milestone.id));
            }
            self.milestones.insert(milestone.id.clone(), milestone);
        }
        Ok(self)
    }

    /// Returns an authored milestone by ID.
    #[must_use]
    pub fn milestone(&self, id: &ContentId) -> Option<&RelationshipMilestone> {
        self.milestones.get(id)
    }

    /// Iterates authored milestones in stable ID order.
    pub fn milestones(&self) -> impl Iterator<Item = &RelationshipMilestone> {
        self.milestones.values()
    }

    pub(super) fn plan_milestone(
        &self,
        state: &GameState,
        id: &ContentId,
    ) -> Result<super::RelationshipEvent, String> {
        let milestone = self.milestone(id).ok_or("unknown relationship milestone")?;
        if state.relationships.claimed_milestones.contains(id) {
            return Err("this relationship milestone has already occurred".into());
        }
        if state.active_scene != milestone.source_scene
            || state
                .combat
                .as_ref()
                .is_some_and(|combat| combat.outcome.is_none())
            || milestone.location.as_ref().is_some_and(|location| {
                state.world.as_ref().is_none_or(|world| {
                    world.journey.is_some() || &world.current_location != location
                })
            })
            || self.attitude(state, &milestone.actor) != Some(milestone.band)
        {
            return Err("this relationship milestone is unavailable here".into());
        }
        Ok(super::RelationshipEvent::MilestoneReached {
            milestone: id.clone(),
            actor: milestone.actor.clone(),
        })
    }
}
