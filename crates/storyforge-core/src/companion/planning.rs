//! Plan companion management commands and departure decisions.

use super::{
    CompanionCommand, CompanionEvent, CompanionRecord, CompanionRules, CompanionStatus,
    DeparturePolicy,
};
use crate::{
    ContentId, GameState, RelationshipCommand, RelationshipEvent, RelationshipRules,
    scene_condition_matches_with_relationships,
};

impl CompanionRules {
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
}
