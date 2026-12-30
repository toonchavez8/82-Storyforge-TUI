//! Deterministic calendar, schedule, and restock calculations on the world clock.
//!
//! Child modules own focused simulation domains while this facade preserves the
//! established `simulation::*` imports and serialized living-world models.

mod boundaries;
mod calendar;
mod error;
mod living_world;
mod resources;
mod restock;
mod rumors;
mod schedule;

pub use boundaries::{SimulationBoundary, SimulationBoundaryKind, process_due_boundaries};
pub use calendar::{ActivityOccurrence, CalendarEventDefinition, SchoolActivityKind};
pub use error::SimulationError;
pub(crate) use living_world::apply_event;
pub use living_world::{LivingWorldDefinition, LivingWorldEvent, LivingWorldState, StockChange};
pub(crate) use resources::plan_gather;
pub use resources::{ResourceEvent, ResourceNodeDefinition, ResourceNodeState};
pub use restock::{
    RestockDue, RestockEntry, RestockPolicy, RestockState, ShopHoursDefinition,
    ShopRestockDefinition, WeeklyHours,
};
pub use rumors::{
    RumorCatalog, RumorConfidence, RumorDefinition, RumorEvent, RumorEvidence, RumorKnowledge,
    RumorSeed, RumorState, RumorVariant,
};
pub(crate) use schedule::resolve_npc_location_at;
pub use schedule::{
    DialogueTimeCondition, NpcScheduleDefinition, NpcScheduleSlot, ScheduleCondition,
    ScheduleOverride, TimeOfDay, Weekday, next_npc_location_change, resolve_npc_location,
};
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ContentId, GameState, WorldClock, WorldState};

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }
    fn clock(total_minutes: u64) -> WorldClock {
        WorldClock { total_minutes }
    }

    #[test]
    fn schedules_resolve_ties_and_exclusive_overrides() {
        let mut state = GameState::new(id("test.scene"));
        let mut world = WorldState::new(id("test.hall"), true, vec![]);
        world.clock = clock(600);
        state.world = Some(world);
        let slot = |name: &str, location: &str| NpcScheduleSlot {
            id: name.into(),
            weekdays: vec![Weekday::Monday],
            start_minute: 540,
            end_minute: 660,
            location: id(location),
            priority: 1,
            conditions: vec![],
        };
        let schedule = NpcScheduleDefinition {
            actor: id("test.actor"),
            default_location: id("test.home"),
            slots: vec![slot("b", "test.b"), slot("a", "test.a")],
            known_when: None,
        };
        assert_eq!(resolve_npc_location(&schedule, None, &state), id("test.a"));
        let override_ = ScheduleOverride {
            location: id("test.infirmary"),
            begins: 600,
            ends: 601,
            reason: id("test.reason"),
        };
        assert_eq!(
            resolve_npc_location(&schedule, Some(&override_), &state),
            id("test.infirmary")
        );
        state.world.as_mut().unwrap().clock = clock(601);
        assert_eq!(
            resolve_npc_location(&schedule, Some(&override_), &state),
            id("test.a")
        );
        state.world.as_mut().unwrap().clock = clock(660);
        assert_eq!(
            resolve_npc_location(&schedule, None, &state),
            id("test.home")
        );
    }

    #[test]
    fn planner_respects_discovery_and_finds_actual_location_changes() {
        let mut state = GameState::new(id("test.scene"));
        state.world = Some(WorldState::new(id("test.hall"), true, vec![]));
        let schedule = NpcScheduleDefinition {
            actor: id("test.actor"),
            default_location: id("test.hall"),
            slots: vec![NpcScheduleSlot {
                id: "lesson".into(),
                weekdays: vec![Weekday::Monday],
                start_minute: 540,
                end_minute: 660,
                location: id("test.garden"),
                priority: 1,
                conditions: vec![],
            }],
            known_when: Some(ScheduleCondition {
                flag: "met-clerk".into(),
                value: 1,
            }),
        };
        assert!(!schedule.is_known(&state));
        state.flags.insert("met-clerk".into(), 1);
        assert!(schedule.is_known(&state));
        assert_eq!(
            next_npc_location_change(&schedule, None, &state, clock(539)),
            Some((clock(540), id("test.garden")))
        );
        assert_eq!(
            next_npc_location_change(&schedule, None, &state, clock(540)),
            Some((clock(660), id("test.hall")))
        );
    }

    #[test]
    fn shop_hours_use_exclusive_closing_and_wrap_the_week() {
        let shop = crate::Shop::new(id("test.shop")).with_opening_hours(vec![WeeklyHours {
            weekdays: vec![Weekday::Monday],
            opens: 480,
            closes: 1080,
        }]);
        assert!(!shop.is_open(clock(479)));
        assert!(shop.is_open(clock(480)));
        assert!(!shop.is_open(clock(1080)));
        assert_eq!(shop.next_open(clock(1080)), Some(clock(7 * 1440 + 480)));
    }

    #[test]
    fn restock_skips_days_and_never_repeats_a_boundary() {
        let policy = RestockPolicy::DailyAt { minute: 480 };
        let due = policy
            .due(
                &RestockState::default(),
                clock(479),
                clock(7 * 1440 + 480),
                None,
            )
            .unwrap()
            .unwrap();
        assert_eq!(
            due,
            RestockDue {
                last_minute: 7 * 1440 + 480,
                count: 8
            }
        );
        let state = RestockState {
            last_minute: Some(due.last_minute),
            last_phase: None,
        };
        assert_eq!(
            policy
                .due(&state, clock(479), clock(due.last_minute), None)
                .unwrap(),
            None
        );
        assert_eq!(
            policy.due(&state, clock(1), clock(0), None),
            Err(SimulationError::BackwardTime)
        );
        assert_eq!(
            RestockPolicy::EveryDays { days: 0, minute: 0 }.due(&state, clock(0), clock(1), None),
            Err(SimulationError::InvalidTime)
        );
    }

    #[test]
    fn weekly_calendar_and_boundary_order_are_stable() {
        let event = CalendarEventDefinition {
            id: id("test.class"),
            title: "Class".into(),
            kind: SchoolActivityKind::Class,
            weekdays: vec![Weekday::Tuesday],
            specific_days: vec![],
            start_minute: 1430,
            duration_minutes: 30,
            location: id("test.hall"),
            scene: None,
            known_when: None,
        };
        assert_eq!(event.occurrence_on(0).unwrap(), None);
        assert_eq!(event.occurrence_on(1).unwrap().unwrap().ends, 2 * 1440 + 20);
        let weekly = RestockPolicy::Weekly {
            weekday: Weekday::Tuesday,
            minute: 60,
        };
        assert_eq!(
            weekly
                .due(
                    &RestockState::default(),
                    clock(0),
                    clock(8 * 1440 + 60),
                    None
                )
                .unwrap()
                .unwrap()
                .count,
            2
        );
        let a = SimulationBoundary {
            minute: 10,
            kind: SimulationBoundaryKind::Restock,
            id: id("test.a"),
        };
        let b = SimulationBoundary {
            minute: 10,
            kind: SimulationBoundaryKind::QuestDeadline,
            id: id("test.b"),
        };
        assert_eq!(
            process_due_boundaries(&[a.clone(), b.clone(), a.clone()], clock(0), clock(10), 2)
                .unwrap(),
            [b, a]
        );
    }

    #[test]
    fn time_skips_and_resumes_preserve_stock_and_calendar_state() {
        use crate::{Money, PriceModifiers, Shop};

        let shop_id = id("test.shop");
        let item = id("test.item");
        let mut shop = Shop::new(shop_id.clone());
        shop.define_product(item.clone(), 0, Money::ZERO, PriceModifiers::default())
            .unwrap();
        let mut initial = GameState::new(id("test.scene"));
        initial.world = Some(WorldState::new(id("test.hall"), true, vec![]));
        initial.shops.insert(shop_id.clone(), shop);
        let rules = LivingWorldDefinition {
            rumors: RumorCatalog::default(),
            schedules: vec![],
            shop_hours: vec![],
            resources: vec![],
            calendar: vec![CalendarEventDefinition {
                id: id("test.lesson"),
                title: "Lesson".into(),
                kind: SchoolActivityKind::Class,
                weekdays: vec![Weekday::Monday, Weekday::Wednesday],
                specific_days: vec![],
                start_minute: 540,
                duration_minutes: 60,
                location: id("test.hall"),
                scene: None,
                known_when: None,
            }],
            restocks: vec![ShopRestockDefinition {
                shop: shop_id.clone(),
                policy: RestockPolicy::DailyAt { minute: 480 },
                entries: vec![RestockEntry {
                    item: item.clone(),
                    target_quantity: 5,
                    add_per_restock: 2,
                }],
            }],
        };
        let advance = |state: &mut GameState, minute| {
            let from = state.world.as_ref().unwrap().clock;
            let to = clock(minute);
            state.world.as_mut().unwrap().clock = to;
            for event in rules.plan(state, from, to).unwrap() {
                apply_event(state, &event, &crate::InventoryRules::default());
            }
        };
        let mut skipped = initial.clone();
        advance(&mut skipped, 7 * 1440 + 600);
        let mut stepped = initial;
        for day in 0..=7 {
            advance(&mut stepped, day * 1440 + 600);
            let encoded = ron::to_string(&stepped).unwrap();
            stepped = ron::from_str(&encoded).unwrap();
        }
        assert_eq!(skipped.shops, stepped.shops);
        assert_eq!(skipped.living_world, stepped.living_world);
        assert_eq!(skipped.shops[&shop_id].stock(&item), Some(5));
    }
}
