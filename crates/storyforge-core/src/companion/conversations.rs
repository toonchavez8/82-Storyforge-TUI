//! Manage authored companion conversation offers.

use super::{
    CompanionConversation, CompanionEvent, CompanionRules, CompanionStatus, ConversationOffer,
    ConversationTrigger,
};
use crate::{ContentId, GameEvent, GameState};

impl CompanionRules {
    /// Adds conversations after validating their companion and quest ownership.
    ///
    /// # Errors
    /// Returns a diagnostic for duplicate IDs or an unknown companion or personal quest.
    pub fn with_conversations(
        mut self,
        conversations: Vec<CompanionConversation>,
    ) -> Result<Self, String> {
        for conversation in conversations {
            let definition = self.definition(&conversation.actor).ok_or_else(|| {
                format!("unknown conversation companion `{}`", conversation.actor)
            })?;
            if let ConversationTrigger::PersonalQuestUpdate { quest } = &conversation.trigger
                && definition.personal_quest.as_ref() != Some(quest)
            {
                return Err(format!(
                    "conversation `{}` requires the companion's personal quest",
                    conversation.id
                ));
            }
            let id = conversation.id.clone();
            if self
                .conversations
                .insert(id.clone(), conversation)
                .is_some()
            {
                return Err(format!("duplicate companion conversation `{id}`"));
            }
        }
        Ok(self)
    }

    /// Iterates authored conversations in stable ID order.
    pub fn conversations(&self) -> impl Iterator<Item = &CompanionConversation> {
        self.conversations.values()
    }

    /// Returns the conversation IDs that can be started at the current location.
    pub fn available_conversations<'a>(
        &'a self,
        state: &'a GameState,
        actor: &'a ContentId,
    ) -> impl Iterator<Item = &'a ContentId> {
        self.conversations
            .values()
            .filter(move |conversation| {
                &conversation.actor == actor && Self::conversation_available(state, conversation)
            })
            .map(|conversation| &conversation.id)
    }

    pub(super) fn conversation_available(
        state: &GameState,
        conversation: &CompanionConversation,
    ) -> bool {
        state
            .companions
            .records
            .get(&conversation.actor)
            .is_some_and(|record| record.status != CompanionStatus::Departed)
            && !state
                .companions
                .started_conversations
                .contains(&conversation.id)
            && state
                .companions
                .conversations
                .get(&conversation.id)
                .is_some_and(|offer| {
                    offer.scene == state.active_scene
                        && match &conversation.trigger {
                            ConversationTrigger::BeforeArcTransition { arc } => state
                                .campaign
                                .as_ref()
                                .and_then(|progress| progress.pending.as_ref())
                                .is_some_and(|preview| preview.destination == *arc),
                            _ => true,
                        }
                        && (!matches!(conversation.trigger, ConversationTrigger::SafeShortRest)
                            || state.world.as_ref().is_some_and(|world| {
                                world.clock.total_minutes == offer.minute
                                    && world.can_rest
                                    && world.journey.is_none()
                            }))
                })
            && state
                .combat
                .as_ref()
                .is_none_or(|combat| combat.outcome.is_some())
    }

    pub(crate) fn conversation_offers(
        &self,
        state: &GameState,
        events: &[GameEvent],
    ) -> Vec<CompanionEvent> {
        let minute = state
            .world
            .as_ref()
            .map_or(0, |world| world.clock.total_minutes);
        self.conversations.values().filter(|conversation| {
            state.companions.records.get(&conversation.actor).is_some_and(|record| record.status != CompanionStatus::Departed)
                && !state.companions.started_conversations.contains(&conversation.id)
                && !Self::conversation_available(state, conversation)
                && state.combat.as_ref().is_none_or(|combat| combat.outcome.is_some())
                && match &conversation.trigger {
                    ConversationTrigger::Hub { scene } => state.active_scene == *scene && !events.is_empty(),
                    ConversationTrigger::SafeShortRest => state.world.as_ref().is_some_and(|world| world.can_rest && world.journey.is_none())
                        && events.iter().any(|event| matches!(event, GameEvent::ShortRested { .. })),
                    ConversationTrigger::AfterScene { scene } => state.active_scene == *scene
                        && events.iter().any(|event| matches!(event, GameEvent::SceneEntered { to, .. } if to == scene)),
                    ConversationTrigger::PersonalQuestUpdate { quest } => events.iter().any(|event| {
                        matches!(event, GameEvent::QuestSchool(event) if matches!(event.as_ref(),
                            crate::QuestSchoolEvent::ProgressChanged { quest: changed, transitions, .. }
                                if changed == quest && !transitions.is_empty()))
                    }),
                    ConversationTrigger::BeforeArcTransition { arc } => events.iter().any(|event| {
                        matches!(event, GameEvent::Campaign(campaign) if campaign.changes.iter().any(|change|
                            matches!(change, crate::CampaignChange::TransitionPreviewed(preview) if preview.destination == *arc)))
                    }),
                }
        }).map(|conversation| CompanionEvent::ConversationOffered {
            conversation: conversation.id.clone(),
            offer: ConversationOffer { scene: state.active_scene.clone(), minute },
        }).collect()
    }
}
