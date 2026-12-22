use serde::{Deserialize, Serialize};

use crate::{AtomicEffect, ContentId, GameEvent, GameState, RulesetCatalog};

/// An interaction with an authored substance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubstanceInteraction {
    /// Encounter the substance's smell while approaching it.
    Smell,
    /// Touch the substance.
    Touch,
    /// Eat the substance.
    Eat,
}

/// The character's response to an interaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubstanceReaction {
    /// No active feature changes the interaction.
    Unaffected,
    /// The smell prevents the authored approach.
    Repelled,
    /// Contact or consumption causes intense pain.
    IntensePain,
}

pub(crate) fn resolve(
    state: &GameState,
    ruleset: &RulesetCatalog,
    substance: &ContentId,
    interaction: SubstanceInteraction,
) -> Option<SubstanceReaction> {
    if !ruleset.items.iter().any(|item| &item.id == substance) {
        return None;
    }
    let affected = state.character.as_ref().is_some_and(|character| {
        ruleset.features.iter().any(|feature| {
            character.features.contains(&feature.id)
                && feature.effects.iter().any(|effect| {
                    matches!(effect, AtomicEffect::SubstanceAversion { substance: id } if id == substance)
                })
        })
    });
    Some(if affected {
        match interaction {
            SubstanceInteraction::Smell => SubstanceReaction::Repelled,
            SubstanceInteraction::Touch | SubstanceInteraction::Eat => {
                SubstanceReaction::IntensePain
            }
        }
    } else {
        SubstanceReaction::Unaffected
    })
}

pub(crate) fn repels_approach(events: &[GameEvent]) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            GameEvent::SubstanceInteractionResolved {
                reaction: SubstanceReaction::Repelled,
                ..
            }
        )
    })
}

pub(crate) fn valid_event(
    state: &GameState,
    ruleset: &RulesetCatalog,
    events: &[GameEvent],
    index: usize,
) -> bool {
    index > 0
        && matches!(
            events.get(index - 1),
            Some(GameEvent::SceneChoiceResolved { .. })
        )
        && matches!(
            events.get(index),
            Some(GameEvent::SubstanceInteractionResolved { substance, interaction, reaction })
                if resolve(state, ruleset, substance, *interaction) == Some(*reaction)
        )
        && !(matches!(
            events.get(index),
            Some(GameEvent::SubstanceInteractionResolved {
                reaction: SubstanceReaction::Repelled,
                ..
            })
        ) && matches!(events.get(index + 1), Some(GameEvent::SceneEntered { .. })))
}
