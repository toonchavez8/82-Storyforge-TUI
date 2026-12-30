//! Scheduled rumor transmission and player knowledge.
//!
//! The facade keeps the existing `Rumor*` imports while separating authored
//! models, deterministic planning, and replay validation.

mod model;
mod planning;
mod replay;

pub use model::{
    RumorCatalog, RumorConfidence, RumorDefinition, RumorEvent, RumorEvidence, RumorKnowledge,
    RumorSeed, RumorState, RumorVariant,
};
pub(super) use replay::apply;
#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::simulation::{
        LivingWorldDefinition, NpcScheduleDefinition, NpcScheduleSlot, Weekday,
    };
    use crate::{ContentId, GameState, WorldClock, WorldState};

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn fixture() -> LivingWorldDefinition {
        LivingWorldDefinition {
            schedules: vec![
                NpcScheduleDefinition {
                    actor: id("test.actor.mira"),
                    default_location: id("test.location.hall"),
                    slots: vec![NpcScheduleSlot {
                        id: "garden".into(),
                        weekdays: vec![Weekday::Monday],
                        start_minute: 540,
                        end_minute: 660,
                        location: id("test.location.garden"),
                        priority: 1,
                        conditions: vec![],
                    }],
                    known_when: None,
                },
                NpcScheduleDefinition {
                    actor: id("test.actor.omar"),
                    default_location: id("test.location.garden"),
                    slots: vec![],
                    known_when: None,
                },
            ],
            rumors: RumorCatalog {
                definitions: vec![RumorDefinition {
                    id: id("test.rumor.ledger"),
                    subject: id("test.subject.ledger"),
                    variants: vec![RumorVariant {
                        id: id("test.variant.ledger"),
                        text: "A ledger is missing.".into(),
                    }],
                    spread_percent: 100,
                    expires_on_day: None,
                    allowed_factions: BTreeSet::new(),
                    disproof_evidence: [id("test.evidence.ledger")].into(),
                }],
                seeds: vec![RumorSeed {
                    actor: id("test.actor.mira"),
                    rumor: id("test.rumor.ledger"),
                    variant: id("test.variant.ledger"),
                    at_minute: 480,
                }],
                social_locations: [id("test.location.garden")].into(),
                evidence: vec![RumorEvidence {
                    id: id("test.evidence.ledger"),
                    flag: "ledger_found".into(),
                    value: 1,
                }],
                max_per_boundary: 4,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn advance(world: &LivingWorldDefinition, state: &mut GameState, minute: u64) {
        let from = state.world.as_ref().unwrap().clock;
        let to = WorldClock {
            total_minutes: minute,
        };
        state.world.as_mut().unwrap().clock = to;
        for event in world.plan(state, from, to).unwrap() {
            super::super::apply_event(state, &event, &crate::InventoryRules::default());
        }
    }

    #[test]
    fn scheduled_meetings_match_skips_and_resumes() {
        let world = fixture();
        let mut initial = GameState::new(id("test.scene.hall"));
        initial.world = Some(WorldState::new(id("test.location.garden"), true, vec![]));
        let mut skipped = initial.clone();
        advance(&world, &mut skipped, 7 * 1440 + 600);
        let mut stepped = initial;
        for minute in [480, 539, 540, 600, 660, 1440, 7 * 1440 + 600] {
            advance(&world, &mut stepped, minute);
            stepped = ron::from_str(&ron::to_string(&stepped).unwrap()).unwrap();
        }
        assert_eq!(skipped.living_world.rumors, stepped.living_world.rumors);
        let rumor = id("test.rumor.ledger");
        let omar = id("test.actor.omar");
        assert!(skipped.living_world.rumors.known_by_actor[&omar].contains_key(&rumor));
        assert!(skipped.flags.is_empty());
    }

    #[test]
    fn hearing_and_disproof_require_presence_and_evidence() {
        let world = fixture();
        let mut state = GameState::new(id("test.scene.hall"));
        state.world = Some(WorldState::new(id("test.location.garden"), true, vec![]));
        advance(&world, &mut state, 600);
        let actor = id("test.actor.omar");
        let rumor = id("test.rumor.ledger");
        let evidence = id("test.evidence.ledger");
        let heard = world
            .rumors
            .plan_hear(&world, &state, &actor, &rumor)
            .unwrap();
        apply(&mut state, &heard);
        assert!(
            world
                .rumors
                .plan_hear(&world, &state, &actor, &rumor)
                .is_err()
        );
        assert!(
            world
                .rumors
                .plan_disprove(&world, &state, &actor, &rumor, &evidence)
                .is_err()
        );
        state.flags.insert("ledger_found".into(), 1);
        let disproved = world
            .rumors
            .plan_disprove(&world, &state, &actor, &rumor, &evidence)
            .unwrap();
        apply(&mut state, &disproved);
        assert_eq!(
            state.living_world.rumors.player_known[&rumor].confidence,
            RumorConfidence::Disproved
        );
        assert_eq!(
            state.living_world.rumors.known_by_actor[&actor][&rumor].confidence,
            RumorConfidence::Disproved
        );
        state.world.as_mut().unwrap().current_location = id("test.location.hall");
        assert!(
            world
                .rumors
                .plan_disprove(&world, &state, &actor, &rumor, &evidence)
                .is_err()
        );
    }

    #[test]
    fn reports_respect_spread_limits_factions_and_expiry() {
        let mut world = fixture();
        let mut state = GameState::new(id("test.scene.hall"));
        state.world = Some(WorldState::new(id("test.location.garden"), true, vec![]));
        world.rumors.definitions[0]
            .allowed_factions
            .insert(id("test.faction.watch"));
        advance(&world, &mut state, 600);
        assert!(
            !state
                .living_world
                .rumors
                .known_by_actor
                .contains_key(&id("test.actor.omar"))
        );

        world
            .rumors
            .actor_factions
            .insert(id("test.actor.omar"), [id("test.faction.watch")].into());
        world.rumors.definitions[0].expires_on_day = Some(0);
        advance(&world, &mut state, 7 * 1440 + 600);
        assert!(
            !state
                .living_world
                .rumors
                .known_by_actor
                .contains_key(&id("test.actor.omar"))
        );
    }
}
