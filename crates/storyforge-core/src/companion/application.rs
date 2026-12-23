//! Apply companion events and recover their originating commands.

use super::{
    CompanionAction, CompanionCommand, CompanionEvent, CompanionRecord, CompanionRules,
    CompanionStatus,
};
use crate::{GameState, RelationshipRules};

impl CompanionRules {
    #[expect(
        clippy::too_many_lines,
        reason = "companion events share one state reducer"
    )]
    pub(crate) fn apply(
        &self,
        state: &mut GameState,
        relationships: &RelationshipRules,
        inventory_rules: &crate::InventoryRules,
        event: &CompanionEvent,
    ) {
        match event {
            CompanionEvent::ConversationOffered {
                conversation,
                offer,
            } => {
                state
                    .companions
                    .conversations
                    .insert(conversation.clone(), offer.clone());
            }
            CompanionEvent::ConversationStarted { conversation, .. } => {
                state.companions.conversations.remove(conversation);
                state
                    .companions
                    .started_conversations
                    .insert(conversation.clone());
            }
            CompanionEvent::TurnResolved(turn) => {
                let foresight = match turn.command.as_ref() {
                    CompanionCommand::WithForesight { roll_index, .. } => Some(*roll_index),
                    _ => None,
                };
                if let Some(index) = foresight {
                    let Some(combat) = state.combat.as_mut() else {
                        return;
                    };
                    let Some(roll) = turn.attack.as_ref() else {
                        return;
                    };
                    let [die] = roll.dice.as_slice() else { return };
                    if combat.foresight_used_round == Some(combat.round)
                        || state.foresight_rolls.get(index) != Some(&die.value)
                    {
                        return;
                    }
                    state.foresight_rolls.remove(index);
                    combat.foresight_used_round = Some(combat.round);
                }
                match turn.action {
                    CompanionAction::MoveToward | CompanionAction::MoveToObjective => {
                        if let Some((_, current)) = turn.movement
                            && let Some(field) = state
                                .combat
                                .as_mut()
                                .and_then(|combat| combat.battlefield.as_mut())
                        {
                            field.positions.insert(
                                crate::BattlefieldActor::Companion(turn.actor.clone()),
                                current,
                            );
                        }
                    }
                    CompanionAction::Interact(index) => {
                        if let Some(combat) = state.combat.as_mut()
                            && let Some(interaction) = combat
                                .setup
                                .battlefield
                                .as_ref()
                                .and_then(|map| map.tactics.as_ref())
                                .and_then(|tactics| tactics.interactables.get(usize::from(index)))
                                .map(|item| item.id.clone())
                        {
                            if let Some(item) = combat.retrieval_item(&interaction).cloned() {
                                let Some(record) = state.companions.records.get_mut(&turn.actor)
                                else {
                                    return;
                                };
                                if record
                                    .inventory
                                    .add_stack(item, 1, &inventory_rules.for_companion())
                                    .is_err()
                                {
                                    return;
                                }
                            }
                            if let Some(field) = combat.battlefield.as_mut() {
                                field.disabled_interactables.insert(interaction);
                            }
                        }
                    }
                    CompanionAction::Strike => {
                        if let Some(combat) = state.combat.as_mut() {
                            combat.enemy_hp = turn.current_hp;
                            if turn.current_hp == 0 {
                                combat.set_life_state(
                                    crate::CombatTarget::Enemy,
                                    crate::CombatLifeState::Downed,
                                );
                            }
                        }
                    }
                    CompanionAction::Aid => {
                        if let Some(player) = state.player_character.as_mut() {
                            player.hp = turn.current_hp;
                        }
                        if let Some(level) = turn.spent_slot
                            && let Some(slot) = state
                                .companions
                                .records
                                .get_mut(&turn.actor)
                                .and_then(|record| record.spellcasting.slots.get_mut(&level))
                        {
                            slot.current = slot.current.saturating_sub(1).max(0);
                        }
                    }
                }
                let dice = turn
                    .attack
                    .iter()
                    .filter(|_| foresight.is_none())
                    .chain(turn.effect.iter())
                    .map(|roll| u64::try_from(roll.dice.len()).unwrap_or(u64::MAX))
                    .fold(0_u64, u64::saturating_add);
                state.rng_counter = state.rng_counter.saturating_add(dice);
                state.companions.acted.insert(turn.actor.clone());
            }
            CompanionEvent::Recruited { actor, returning } => {
                if *returning {
                    if let Some(record) = state.companions.records.get_mut(actor) {
                        record.status = CompanionStatus::Active;
                    }
                } else if let Some(definition) = self.definition(actor) {
                    state.companions.records.insert(
                        actor.clone(),
                        CompanionRecord {
                            status: CompanionStatus::Active,
                            loyalty: definition.loyalty,
                            stress: definition.stress,
                            control: definition.control,
                            tactic: definition.tactic,
                            inventory: definition.inventory.clone(),
                            equipment: definition.equipment.clone(),
                            spellcasting: definition.spellcasting.clone(),
                            warned: false,
                        },
                    );
                }
            }
            CompanionEvent::Reserved { actor } => {
                if let Some(record) = state.companions.records.get_mut(actor) {
                    record.status = CompanionStatus::Reserve;
                }
            }
            CompanionEvent::ControlChanged { actor, control } => {
                if let Some(record) = state.companions.records.get_mut(actor) {
                    record.control = *control;
                }
            }
            CompanionEvent::TacticChanged { actor, tactic } => {
                if let Some(record) = state.companions.records.get_mut(actor) {
                    record.tactic = *tactic;
                }
            }
            CompanionEvent::ApprovalChanged {
                actor,
                loyalty,
                stress,
                relationship,
                ..
            } => {
                relationships.apply(state, relationship);
                if let Some(record) = state.companions.records.get_mut(actor) {
                    record.loyalty = *loyalty;
                    record.stress = *stress;
                }
            }
            CompanionEvent::DepartureWarned { actor } => {
                if let Some(record) = state.companions.records.get_mut(actor) {
                    record.warned = true;
                }
            }
            CompanionEvent::Departed { actor, .. } => {
                if let Some(record) = state.companions.records.get_mut(actor) {
                    record.status = CompanionStatus::Departed;
                }
            }
        }
    }
}

impl CompanionEvent {
    pub(crate) fn command(&self) -> CompanionCommand {
        match self {
            Self::ConversationStarted { conversation, .. } => CompanionCommand::StartConversation {
                conversation: conversation.clone(),
            },
            Self::ConversationOffered { .. } => {
                unreachable!("offers are verified against their triggering events")
            }
            Self::TurnResolved(turn) => (*turn.command).clone(),
            Self::Recruited { actor, .. } => CompanionCommand::Recruit {
                actor: actor.clone(),
            },
            Self::Reserved { actor } => CompanionCommand::Reserve {
                actor: actor.clone(),
            },
            Self::ControlChanged { actor, control } => CompanionCommand::SetControl {
                actor: actor.clone(),
                control: *control,
            },
            Self::TacticChanged { actor, tactic } => CompanionCommand::SetTactic {
                actor: actor.clone(),
                tactic: *tactic,
            },
            Self::ApprovalChanged { action, .. } => CompanionCommand::Approve {
                action: action.clone(),
            },
            Self::DepartureWarned { actor } | Self::Departed { actor, .. } => {
                CompanionCommand::EvaluateDeparture {
                    actor: actor.clone(),
                }
            }
        }
    }
}
