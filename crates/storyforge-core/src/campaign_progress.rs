//! Campaign progress models and deterministic transition rules.
//!
//! Saved definitions and events are kept separate from their validator and
//! command planner; this facade preserves the existing public type paths.

mod models;
mod rules;

pub use models::*;
pub use rules::CampaignRules;
pub(crate) use rules::condition_met;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Ability, AbilityScores, CastingStyle, ContentId, GameCommand, GameEngine, GameEvent,
        GameState, PlayerCharacter, SpellSlotState, SpellcastingState,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn definition() -> CampaignDefinition {
        let arcs = (1..=3)
            .map(|level| CampaignArc {
                id: id(&format!("test.arc.{level}")),
                title: format!("Arc {level}"),
                minimum_level: level,
                maximum_level: level,
                entry_scene: id(&format!("test.scene.{level}")),
                world_phase: id(&format!("test.phase.{level}")),
                location_packs: vec![id(&format!("test.pack.{level}"))],
                safe_scenes: vec![id(&format!("test.scene.{level}"))],
                complete_when: if level < 3 {
                    vec![CampaignCondition::DecisionRecorded(id(&format!(
                        "test.decision.{level}"
                    )))]
                } else {
                    Vec::new()
                },
                enter_when: Vec::new(),
                faction_variants: Vec::new(),
            })
            .collect();
        CampaignDefinition {
            arcs,
            endings: Vec::new(),
            location_packs: (1..=3)
                .map(|level| CampaignLocationPack {
                    id: id(&format!("test.pack.{level}")),
                    scenes: vec![id(&format!("test.scene.{level}"))],
                    locations: Vec::new(),
                    fingerprint: format!("fingerprint-{level}"),
                })
                .collect(),
            pressures: vec![PressureDefinition {
                id: id("test.pressure"),
                title: "Stability".into(),
                minimum: 0,
                maximum: 100,
                initial: 45,
                thresholds: vec![
                    PressureThreshold {
                        id: id("test.low"),
                        minimum: 0,
                        maximum: 49,
                    },
                    PressureThreshold {
                        id: id("test.high"),
                        minimum: 50,
                        maximum: 100,
                    },
                ],
            }],
            decisions: (1..=2)
                .map(|level| DecisionDefinition {
                    id: id(&format!("test.decision.{level}")),
                    arc: id(&format!("test.arc.{level}")),
                    scene: id(&format!("test.scene.{level}")),
                    summary: format!("Decision {level}"),
                    exclusive_group: None,
                    tags: vec!["watch".into()],
                    pressures: vec![PressureEffect {
                        pressure: id("test.pressure"),
                        amount: 80,
                    }],
                })
                .collect(),
        }
    }

    fn character() -> PlayerCharacter {
        PlayerCharacter {
            name: "Mira".into(),
            pronouns: "they".into(),
            level: 1,
            experience: 0,
            abilities: AbilityScores {
                strength: 10,
                dexterity: 10,
                constitution: 10,
                intelligence: 10,
                wisdom: 10,
                charisma: 10,
            },
            background: id("test.background"),
            casting_style: CastingStyle::Intellect,
            study_interest: id("test.study"),
            affiliation: id("test.affiliation"),
            equipment_package: id("test.equipment"),
            wand: id("test.wand"),
            companion: id("test.companion"),
            traits: Vec::new(),
            skill_proficiencies: Vec::new(),
            hp: 10,
            spellcasting: SpellcastingState {
                casting_ability: Ability::Intelligence,
                known_cantrips: Vec::new(),
                known_spells: Vec::new(),
                prepared_spells: Vec::new(),
                slots: [SpellSlotState {
                    remaining: 0,
                    maximum: 0,
                }; 9],
            },
        }
    }

    fn send(engine: &mut GameEngine, command: CampaignCommand) -> Vec<GameEvent> {
        engine.dispatch(GameCommand::Campaign(Box::new(command)))
    }

    #[test]
    fn validates_pressure_ranges_and_references() {
        let mut invalid = definition();
        invalid.pressures[0].thresholds[1].minimum = 49;
        assert!(CampaignRules::new(invalid).is_err());
        let mut invalid = definition();
        invalid.decisions[0].pressures[0].pressure = id("test.missing");
        assert!(CampaignRules::new(invalid).is_err());
        let mut invalid = definition();
        invalid.arcs[0].complete_when =
            vec![CampaignCondition::DecisionRecorded(id("test.missing"))];
        assert!(CampaignRules::new(invalid).is_err());
        let mut invalid = definition();
        invalid.arcs[1].minimum_level = 1;
        assert!(CampaignRules::new(invalid).is_err());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the regression follows a decision through replay, save, and two transitions"
    )]
    fn transitions_require_decisions_and_level_and_replay_after_resume() {
        let rules = CampaignRules::new(definition()).unwrap();
        let mut state = GameState::new(id("test.scene.1"));
        state.player_character = Some(character());
        let mut engine = GameEngine::new(state, 42).with_campaign_rules(rules.clone());
        let events = send(&mut engine, CampaignCommand::BeginTransition);
        assert!(matches!(events.first(), Some(GameEvent::Campaign(_))));
        assert_eq!(
            engine
                .state()
                .campaign
                .as_ref()
                .unwrap()
                .pending
                .as_ref()
                .unwrap()
                .blockers
                .len(),
            2
        );
        assert!(matches!(
            send(&mut engine, CampaignCommand::ConfirmTransition).first(),
            Some(GameEvent::CommandRejected { .. })
        ));
        send(&mut engine, CampaignCommand::CancelTransition);
        let before = engine.state().clone();
        let events = send(
            &mut engine,
            CampaignCommand::RecordDecision {
                decision: id("test.decision.1"),
            },
        );
        let GameEvent::Campaign(event) = &events[0] else {
            panic!("expected campaign event")
        };
        assert!(
            event
                .changes
                .iter()
                .any(|change| matches!(change, CampaignChange::ThresholdExited { .. }))
        );
        assert!(
            event
                .changes
                .iter()
                .any(|change| matches!(change, CampaignChange::ThresholdEntered { .. }))
        );
        assert_eq!(
            engine.state().campaign.as_ref().unwrap().pressures[&id("test.pressure")],
            100
        );
        assert!(matches!(
            send(
                &mut engine,
                CampaignCommand::RecordDecision {
                    decision: id("test.decision.1")
                }
            )
            .first(),
            Some(GameEvent::CommandRejected { .. })
        ));
        let replay = |state: &mut GameState, events: &[GameEvent]| {
            crate::apply_events_with_campaign_rules(
                state,
                events,
                &crate::InventoryRules::default(),
                &crate::LootRules::default(),
                &crate::RulesetCatalog::default(),
                &crate::MagicRules::default(),
                &crate::CraftingRules::default(),
                None,
                &crate::QuestRules::default(),
                &crate::SocialRules::default(),
                &rules,
            );
        };
        let mut replayed = before.clone();
        replay(&mut replayed, &events);
        assert_eq!(replayed.campaign, engine.state().campaign);
        let mut forged = events.clone();
        if let GameEvent::Campaign(event) = &mut forged[0] {
            event.changes.clear();
        }
        let mut unchanged = before.clone();
        replay(&mut unchanged, &forged);
        assert_eq!(unchanged, before);

        let mut ready = engine.state().clone();
        ready.player_character.as_mut().unwrap().level = 2;
        let mut engine = GameEngine::new(ready, 42).with_campaign_rules(rules.clone());
        send(&mut engine, CampaignCommand::BeginTransition);
        let saved: GameState = ron::from_str(&ron::to_string(engine.state()).unwrap()).unwrap();
        let mut resumed = GameEngine::new(saved.clone(), 42).with_campaign_rules(rules.clone());
        let confirmed = send(&mut resumed, CampaignCommand::ConfirmTransition);
        let mut replayed = saved;
        replay(&mut replayed, &confirmed);
        assert_eq!(replayed.campaign, resumed.state().campaign);
        assert_eq!(replayed.active_scene, id("test.scene.2"));
        assert!(matches!(
            send(&mut resumed, CampaignCommand::ConfirmTransition).first(),
            Some(GameEvent::CommandRejected { .. })
        ));
        send(
            &mut resumed,
            CampaignCommand::RecordDecision {
                decision: id("test.decision.2"),
            },
        );
        let mut next = resumed.state().clone();
        next.player_character.as_mut().unwrap().level = 3;
        let mut next = GameEngine::new(next, 42).with_campaign_rules(rules);
        send(&mut next, CampaignCommand::BeginTransition);
        send(&mut next, CampaignCommand::ConfirmTransition);
        assert_eq!(next.state().active_scene, id("test.scene.3"));
        let progress = next.state().campaign.as_ref().unwrap();
        assert_eq!(progress.completed_arcs.len(), 2);
        assert_eq!(progress.decisions.len(), 2);
        assert_eq!(progress.unlocked_packs.len(), 3);
    }
}
