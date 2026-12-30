//! Reconstructs only the aura details that an inspection revealed.

use crate::{ContentId, GameEvent, WorldClock};

use super::trace::MemoryTrace;

/// A visible magic aura the character personally inspected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuraMemory {
    /// Scene containing the inspected source.
    pub scene: ContentId,
    /// Stable identity of the source in that scene.
    pub source: ContentId,
    /// Name shown during the inspection.
    pub name: String,
    /// Spell school shown during the inspection, when present.
    pub school: Option<String>,
    /// Time the character inspected the aura.
    pub inspected_at: WorldClock,
}

impl MemoryTrace {
    pub(super) fn record_aura(&mut self, events: &[GameEvent], index: usize) {
        let Some(memory) = inspected_aura(
            events,
            index,
            &self.scene,
            WorldClock {
                total_minutes: self.cursor,
            },
        ) else {
            return;
        };
        if self
            .aura_ids
            .insert((memory.scene.clone(), memory.source.clone()))
        {
            self.auras.push(memory);
        }
    }
}

fn inspected_aura(
    events: &[GameEvent],
    index: usize,
    scene: &ContentId,
    inspected_at: WorldClock,
) -> Option<AuraMemory> {
    let GameEvent::MagicAuraInspected { source } = events.get(index)? else {
        return None;
    };
    if !follows_choice(events, index) {
        return None;
    }

    // A source is visible only while the sense that revealed it remains active.
    // Stop at every transition that clears the scene-local sense.
    for (earlier, event) in events[..index].iter().enumerate().rev() {
        match event {
            GameEvent::MagicSenseStarted { sense } => {
                if !follows_choice(events, earlier)
                    || &sense.scene != scene
                    || !sense.inspected.is_empty()
                    || !crate::magic_sense::valid_sources(&sense.sources)
                {
                    return None;
                }
                let visible = sense
                    .sources
                    .iter()
                    .find(|entry| &entry.id == source && entry.visible)?;
                return Some(AuraMemory {
                    scene: scene.clone(),
                    source: source.clone(),
                    name: visible.name.clone(),
                    school: visible.school.clone(),
                    inspected_at,
                });
            }
            GameEvent::MagicSenseEnded
            | GameEvent::SceneEntered { .. }
            | GameEvent::CombatStarted { .. }
            | GameEvent::Rested { .. }
            | GameEvent::ShortRested { .. }
            | GameEvent::ShortRestHitDieSpent { .. }
            | GameEvent::JourneyStarted { .. }
            | GameEvent::WorldInstalled { .. } => return None,
            _ => {}
        }
    }
    None
}

fn follows_choice(events: &[GameEvent], index: usize) -> bool {
    matches!(
        index
            .checked_sub(1)
            .and_then(|previous| events.get(previous)),
        Some(GameEvent::SceneChoiceResolved { .. })
    )
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::super::recent_memories;
    use crate::{
        AtomicEffect, CharacterAggregate, ContentId, FeatureDefinition, GameEvent, GameState,
        MagicSenseState, MagicSource, RulesetCatalog, WorldState,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    #[test]
    fn recall_keeps_only_inspected_visible_auras_from_the_active_sense() {
        let feature = id("test.feature.recall");
        let mut catalog = RulesetCatalog::default();
        catalog.features.push(FeatureDefinition {
            id: feature.clone(),
            title: "Recall".into(),
            description: String::new(),
            prerequisites: vec![],
            effects: vec![AtomicEffect::RecallSeenScenes { days: 30 }],
        });
        let mut character = CharacterAggregate::new(id("test.ruleset"), "test".into());
        character.features.insert(feature.clone());
        let mut state = GameState::new(id("test.scene"));
        state.character = Some(character);
        state.world = Some(WorldState::new(id("test.location"), true, vec![]));
        let visible = MagicSource {
            id: id("test.magic.lantern"),
            name: "Lantern".into(),
            distance_feet: 15,
            visible: true,
            school: Some("Charms".into()),
            barriers: vec![],
        };
        let hidden = MagicSource {
            id: id("test.magic.hidden"),
            name: "Hidden note".into(),
            visible: false,
            ..visible.clone()
        };
        let choice = || GameEvent::SceneChoiceResolved {
            choice_id: "inspect".into(),
        };
        let inspect = |source| GameEvent::MagicAuraInspected { source };
        state.world.as_mut().unwrap().clock.total_minutes = 15;
        state.event_log = vec![
            choice(),
            GameEvent::MagicSenseStarted {
                sense: Box::new(MagicSenseState {
                    scene: id("test.scene"),
                    sources: vec![visible.clone(), hidden.clone()],
                    inspected: BTreeSet::default(),
                }),
            },
            choice(),
            inspect(visible.id.clone()),
            GameEvent::ClockAdvanced { minutes: 15 },
            choice(),
            inspect(visible.id.clone()),
            choice(),
            inspect(hidden.id),
            inspect(visible.id.clone()),
            GameEvent::MagicSenseEnded,
            choice(),
            inspect(visible.id),
        ];
        let memories = recent_memories(&state, &catalog).auras;
        assert_eq!(memories.len(), 1);
        assert_eq!(memories[0].name, "Lantern");
        assert_eq!(memories[0].school.as_deref(), Some("Charms"));
        assert_eq!(memories[0].inspected_at.total_minutes, 15);

        let restored: GameState = ron::from_str(&ron::to_string(&state).unwrap()).unwrap();
        assert_eq!(recent_memories(&restored, &catalog).auras, memories);
        state.character.as_mut().unwrap().features.remove(&feature);
        assert!(recent_memories(&state, &catalog).auras.is_empty());

        state.character.as_mut().unwrap().features.insert(feature);
        state.world.as_mut().unwrap().clock.total_minutes += 30 * 1_440;
        state.event_log.push(GameEvent::ClockAdvanced {
            minutes: 30 * 1_440,
        });
        assert_eq!(recent_memories(&state, &catalog).auras.len(), 1);
        state.world.as_mut().unwrap().clock.total_minutes += 1;
        state
            .event_log
            .push(GameEvent::ClockAdvanced { minutes: 1 });
        assert!(recent_memories(&state, &catalog).auras.is_empty());
    }
}
