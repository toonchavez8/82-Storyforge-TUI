//! Reconstruct information the player directly learned from game events.

use super::super::{
    CipherMemory, ExamMemory, HeardRumorMemory, MagicItemMemory, PuzzleHintMemory, RecipeMemory,
    SceneMemory, TestimonyMemory, TravelEventMemory,
};
use super::MemoryTrace;
use crate::{ContentId, GameEvent, GameState, WorldClock};

impl MemoryTrace {
    pub(super) fn record_magic_item(
        &mut self,
        item: crate::ItemInstanceId,
        definition: Option<&ContentId>,
        state: &GameState,
    ) {
        if !state.identified_magic_items.contains(&item) {
            return;
        }
        let carried = state
            .inventory
            .unique_items()
            .get(&item)
            .map(|item| &item.definition_id);
        if definition
            .zip(carried)
            .is_some_and(|(recorded, actual)| recorded != actual)
        {
            return;
        }
        let Some(definition) = definition.or(carried) else {
            return;
        };
        if self.magic_item_ids.insert(definition.clone()) {
            self.magic_items.push(MagicItemMemory {
                definition: definition.clone(),
                identified_at: WorldClock {
                    total_minutes: self.cursor,
                },
            });
        }
    }

    fn record_recipe(&mut self, recipe: &ContentId) {
        if self.recipe_ids.insert(recipe.clone()) {
            self.recipes.push(RecipeMemory {
                recipe: recipe.clone(),
                learned_at: WorldClock {
                    total_minutes: self.cursor,
                },
            });
        }
    }

    pub(super) fn record_exam(&mut self, transition: &crate::ExamTransition, state: &GameState) {
        let exam = transition.command.exam();
        let Some(result) = &transition.current.result else {
            return;
        };
        if matches!(
            transition.command,
            crate::ExamCommand::Take { .. } | crate::ExamCommand::TakeWithForesight { .. }
        ) && transition
            .previous
            .as_ref()
            .is_some_and(|previous| previous.result.is_none())
            && state.exams.get(exam) == Some(&transition.current)
            && self.exam_ids.insert(exam.clone())
        {
            self.exams.push(ExamMemory {
                exam: exam.clone(),
                preparation: transition.current.preparation.clone(),
                result: result.clone(),
                learned_at: WorldClock {
                    total_minutes: self.cursor,
                },
            });
        }
    }

    pub(super) fn record(&mut self) {
        if self.cursor >= self.oldest && self.seen.insert(self.scene.clone()) {
            self.memories.push(SceneMemory {
                scene: self.scene.clone(),
                last_seen: WorldClock {
                    total_minutes: self.cursor,
                },
            });
        }
    }

    pub(super) fn record_travel_event(&mut self, event: &crate::TravelEventSetup) {
        if self.travel_event_ids.insert(event.id.clone()) {
            self.travel_events.push(TravelEventMemory {
                event: event.id.clone(),
                title: event.title.clone(),
                description: event.description.clone(),
                observed_at: WorldClock {
                    total_minutes: self.cursor,
                },
            });
        }
    }

    pub(super) fn record_cipher(&mut self, cipher: &ContentId, state: &GameState) {
        let Some(found) = state.discovered_ciphers.get(cipher) else {
            return;
        };
        let Some(text) = found.readable_text() else {
            return;
        };
        if self.cipher_ids.insert(cipher.clone()) {
            self.ciphers.push(CipherMemory {
                cipher: cipher.clone(),
                title: found.title().to_owned(),
                text: text.to_owned(),
                learned_at: WorldClock {
                    total_minutes: self.cursor,
                },
            });
        }
    }

    pub(super) fn record_puzzle_hint(
        &mut self,
        transition: &crate::PuzzleTransition,
        state: &GameState,
    ) {
        if let crate::PuzzleCommand::Hint { puzzle, hint } = &transition.command
            && transition.current.revealed_hints.contains(hint)
            && transition
                .previous
                .as_ref()
                .is_none_or(|previous| !previous.revealed_hints.contains(hint))
            && state
                .puzzles
                .get(puzzle)
                .is_some_and(|progress| progress.revealed_hints.contains(hint))
            && self.puzzle_hint_ids.insert((puzzle.clone(), hint.clone()))
        {
            self.puzzle_hints.push(PuzzleHintMemory {
                puzzle: puzzle.clone(),
                hint: hint.clone(),
                learned_at: WorldClock {
                    total_minutes: self.cursor,
                },
            });
        }
    }

    // Only events that deliver information to the player belong in recall.
    pub(super) fn record_received(
        &mut self,
        event: &GameEvent,
        state: &GameState,
        previous: Option<&GameEvent>,
    ) {
        match event {
            GameEvent::CompanionWorld(event) => self.record_companion_return(event, state),
            GameEvent::CipherAccessGranted { cipher, .. }
            | GameEvent::CipherSpellCast { cipher, .. }
            | GameEvent::CipherDeciphered {
                cipher,
                success: true,
                ..
            } => {
                self.record_cipher(cipher, state);
            }
            GameEvent::Secret(event) => {
                if let Some(entry) = &event.entry
                    && entry.source == event.source
                    && self.testimony_sources.insert(entry.source.clone())
                {
                    self.testimonies.push(TestimonyMemory {
                        entry: entry.clone(),
                        learned_at: WorldClock {
                            total_minutes: self.cursor,
                        },
                    });
                }
            }
            GameEvent::RecipeLearned { recipe } => {
                self.record_recipe(recipe);
            }
            GameEvent::PotionDeconstructed(resolution) => {
                if let Some(recipe) = &resolution.learned_recipe
                    && state.known_recipes.contains(recipe)
                {
                    self.record_recipe(recipe);
                }
            }
            GameEvent::VisualObservationResolved { observation }
                if matches!(previous, Some(GameEvent::SceneChoiceResolved { .. })) =>
            {
                self.record_observation(observation);
            }
            GameEvent::LivingWorld(crate::simulation::LivingWorldEvent::Rumor(event)) => {
                if let crate::simulation::RumorEvent::Heard { actor, knowledge } = event.as_ref()
                    && self
                        .heard_ids
                        .insert((knowledge.rumor.clone(), knowledge.variant.clone()))
                {
                    self.heard.push(HeardRumorMemory {
                        rumor: knowledge.rumor.clone(),
                        variant: knowledge.variant.clone(),
                        speaker: actor.clone(),
                        last_heard: WorldClock {
                            total_minutes: self.cursor,
                        },
                    });
                }
            }
            _ => {}
        }
    }
}
