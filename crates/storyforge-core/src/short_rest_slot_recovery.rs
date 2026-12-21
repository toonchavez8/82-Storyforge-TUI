use std::collections::BTreeMap;

use super::{GameEvent, GameState, RulesetCatalog, short_rest};
use crate::{ShortRestSlotRecoveryOptions, ShortRestSlotRecoveryProfile, SlotRecoveryBudget};

fn profile<'a>(
    state: &'a GameState,
    catalog: &'a RulesetCatalog,
) -> Option<(&'a ShortRestSlotRecoveryProfile, u8)> {
    let character = state.character.as_ref()?;
    let mut profiles = character.classes.iter().filter_map(|class| {
        let profile = catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == class.class_id)?
            .short_rest_slot_recovery
            .as_ref()?;
        (class.level >= profile.minimum_class_level).then_some((profile, class.level))
    });
    let profile = profiles.next()?;
    profiles.next().is_none().then_some(profile)
}

fn daily_resource(catalog: &RulesetCatalog, resource: &crate::ContentId) -> bool {
    catalog.resources.iter().any(|definition| {
        definition.id == *resource && definition.recovery.as_deref() == Some("daily")
    })
}

pub(super) fn options(
    state: &GameState,
    catalog: &RulesetCatalog,
) -> Option<ShortRestSlotRecoveryOptions> {
    let (profile, class_level) = profile(state, catalog)?;
    let casting = &state.character.as_ref()?.spellcasting;
    let resource = state.character.as_ref()?.resources.get(&profile.resource)?;
    let refreshes_during_rest = daily_resource(catalog, &profile.resource)
        && state.world.as_ref().is_some_and(|world| {
            let mut after = world.clock;
            after.total_minutes = after.total_minutes.saturating_add(60);
            after.day() > world.clock.day()
        });
    if resource.maximum != 1
        || !(resource.current == 1 || (resource.current == 0 && refreshes_during_rest))
    {
        return None;
    }
    let budget = match profile.budget {
        SlotRecoveryBudget::HalfClassLevelRoundedUp => class_level.div_ceil(2),
        SlotRecoveryBudget::Fixed(budget) => budget,
    };
    let available = casting
        .slots
        .iter()
        .filter_map(|(&level, slot)| {
            if level == 0
                || level > profile.maximum_slot_level
                || level > budget
                || slot.current < 0
                || slot.maximum < slot.current
            {
                return None;
            }
            let missing = u8::try_from(slot.maximum - slot.current).ok()?;
            (missing > 0).then_some((level, missing))
        })
        .collect::<BTreeMap<_, _>>();
    (!available.is_empty()).then_some(ShortRestSlotRecoveryOptions { budget, available })
}

fn recovery_event(
    state: &GameState,
    catalog: &RulesetCatalog,
    slots: &BTreeMap<u8, u8>,
) -> Result<GameEvent, String> {
    let choices = options(state, catalog)
        .ok_or_else(|| "no short-rest spell-slot recovery is available".to_owned())?;
    if slots.is_empty() {
        return Err("select at least one expended spell slot".to_owned());
    }
    let mut total = 0_u32;
    for (&level, &count) in slots {
        if count == 0
            || choices
                .available
                .get(&level)
                .is_none_or(|available| count > *available)
        {
            return Err(format!(
                "the selected level {level} spell slots are unavailable"
            ));
        }
        total += u32::from(level) * u32::from(count);
    }
    if total > u32::from(choices.budget) {
        return Err(format!(
            "the selected slots exceed the recovery budget of {}",
            choices.budget
        ));
    }
    let (profile, _) =
        profile(state, catalog).ok_or_else(|| "recovery profile is missing".to_owned())?;
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "a character is required".to_owned())?;
    let previous_resource = character.resources[&profile.resource];
    let previous_slots = character.spellcasting.slots.clone();
    let mut current_slots = previous_slots.clone();
    for (&level, &count) in slots {
        let slot = current_slots
            .get_mut(&level)
            .ok_or_else(|| "a selected slot is missing".to_owned())?;
        slot.current += i32::from(count);
    }
    Ok(GameEvent::ShortRestSlotRecovery {
        slots: slots.clone(),
        resource: profile.resource.clone(),
        previous_resource,
        current_resource: crate::CharacterResource {
            current: 0,
            maximum: 1,
        },
        previous_slots,
        current_slots,
    })
}

pub(super) fn preview(
    state: &GameState,
    catalog: &RulesetCatalog,
    slots: &BTreeMap<u8, u8>,
) -> Result<(), String> {
    recovery_event(state, catalog, slots).map(|_| ())
}

pub(super) fn resolve(
    state: &GameState,
    catalog: &RulesetCatalog,
    slots: &BTreeMap<u8, u8>,
) -> Result<Vec<GameEvent>, String> {
    let recovery = recovery_event(state, catalog, slots)?;
    let mut events = short_rest(state, catalog);
    if let [GameEvent::CommandRejected { reason }] = events.as_slice() {
        return Err(reason.clone());
    }
    if !events
        .iter()
        .any(|event| matches!(event, GameEvent::ShortRested { .. }))
    {
        return Ok(events);
    }
    if let GameEvent::ShortRestSlotRecovery {
        resource,
        current_resource,
        ..
    } = &recovery
        && daily_resource(catalog, resource)
        && let Some(GameEvent::ShortRested { resources }) = events.last_mut()
    {
        // A rest can cross midnight. The feature is used when the rest ends.
        resources.insert(resource.clone(), *current_resource);
    }
    events.insert(0, recovery);
    Ok(events)
}

pub(super) fn apply(
    state: &mut GameState,
    catalog: &RulesetCatalog,
    slots: &BTreeMap<u8, u8>,
    event: &GameEvent,
) {
    if recovery_event(state, catalog, slots).as_ref() != Ok(event) {
        return;
    }
    let GameEvent::ShortRestSlotRecovery {
        resource,
        current_resource,
        current_slots,
        ..
    } = event
    else {
        return;
    };
    if let Some(character) = state.character.as_mut() {
        character
            .resources
            .insert(resource.clone(), *current_resource);
        character.spellcasting.slots.clone_from(current_slots);
    }
    if let Some(legacy) = state.player_character.as_mut() {
        for (&level, slot) in current_slots {
            if let Some(legacy_slot) = usize::from(level)
                .checked_sub(1)
                .and_then(|index| legacy.spellcasting.slots.get_mut(index))
            {
                legacy_slot.remaining = u8::try_from(slot.current).unwrap_or(legacy_slot.maximum);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CharacterAggregate, CharacterResource, ClassLevel, ClassMagicProfile, ContentId,
        GameCommand, GameEngine, InventoryRules, LootRules, MagicRules, ResourceDefinition,
        RuleFormula, SpellPreparation, WorldState, apply_events_with_magic_rules,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn fixture() -> (GameState, RulesetCatalog) {
        let class = id("test.class.caster");
        let resource = id("test.resource.recovery");
        let mut character = CharacterAggregate::new(id("test.ruleset"), "test".to_owned());
        character.classes.push(ClassLevel {
            class_id: class.clone(),
            level: 5,
            hit_die: 6,
        });
        character.resources.insert(
            resource.clone(),
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        character.spellcasting.slots = [
            (
                1,
                CharacterResource {
                    current: 0,
                    maximum: 4,
                },
            ),
            (
                2,
                CharacterResource {
                    current: 1,
                    maximum: 3,
                },
            ),
            (
                5,
                CharacterResource {
                    current: 0,
                    maximum: 1,
                },
            ),
            (
                6,
                CharacterResource {
                    current: 0,
                    maximum: 1,
                },
            ),
        ]
        .into();
        let mut state = GameState::new(id("test.scene"));
        state.character = Some(character);
        state.world = Some(WorldState::new(id("test.location"), true, Vec::new()));
        let mut catalog = RulesetCatalog::default();
        catalog.resources.push(ResourceDefinition {
            id: resource.clone(),
            title: "Recovery".to_owned(),
            maximum: RuleFormula::Constant(1),
            recovery: Some("long-rest".to_owned()),
            short_rest_recovery: None,
        });
        catalog.magic_profiles.push(ClassMagicProfile {
            class_id: class,
            maximum_spell_level: 9,
            preparation: SpellPreparation::KnownSpells,
            preparation_capacity: None,
            allow_cantrip_replacements: false,
            allow_cantrip_exchange_on_long_rest: false,
            short_rest_prepared_exchange_minimum_level: None,
            short_rest_slot_recovery: Some(ShortRestSlotRecoveryProfile {
                resource,
                minimum_class_level: 1,
                maximum_slot_level: 5,
                budget: SlotRecoveryBudget::HalfClassLevelRoundedUp,
            }),
            metamagic_category: None,
            flexible_casting: None,
            fierce_spell: None,
            resistant_spell: None,
            spell_grants: Vec::new(),
            class_progression: Vec::new(),
            slot_progression: Vec::new(),
        });
        (state, catalog)
    }

    #[test]
    fn recovery_spends_one_use_and_replays_only_a_complete_rest() {
        let (state, catalog) = fixture();
        let inventory = InventoryRules::default();
        let loot = LootRules::default();
        let magic = MagicRules::default();
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            inventory.clone(),
            catalog.clone(),
            loot.clone(),
            magic.clone(),
        );
        let initial = engine.state().clone();
        assert_eq!(
            engine.short_rest_slot_recovery_options(),
            Some(ShortRestSlotRecoveryOptions {
                budget: 3,
                available: [(1, 4), (2, 2)].into(),
            })
        );
        let events = engine.dispatch(GameCommand::ShortRestWithSlotRecovery {
            slots: [(1, 1), (2, 1)].into(),
        });
        assert!(matches!(
            events.first(),
            Some(GameEvent::ShortRestSlotRecovery { .. })
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(
            character.resources[&id("test.resource.recovery")].current,
            0
        );
        assert_eq!(character.spellcasting.slots[&1].current, 1);
        assert_eq!(character.spellcasting.slots[&2].current, 2);
        assert_eq!(
            engine.state().world.as_ref().unwrap().clock.total_minutes,
            60
        );
        assert!(engine.short_rest_slot_recovery_options().is_none());

        let restored: Vec<GameEvent> = ron::from_str(&ron::to_string(&events).unwrap()).unwrap();
        let mut replay = initial.clone();
        apply_events_with_magic_rules(&mut replay, &restored, &inventory, &loot, &catalog, &magic);
        let mut expected = engine.state().clone();
        expected.event_log.clone_from(&initial.event_log);
        assert_eq!(replay, expected);
        let mut truncated = initial.clone();
        apply_events_with_magic_rules(
            &mut truncated,
            &restored[..restored.len() - 1],
            &inventory,
            &loot,
            &catalog,
            &magic,
        );
        assert_eq!(truncated, initial);
        let mut before = engine.state().clone();
        let rejected = engine.dispatch(GameCommand::ShortRestWithSlotRecovery {
            slots: [(1, 1)].into(),
        });
        assert!(matches!(
            rejected.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        before.event_log.clone_from(&engine.state().event_log);
        assert_eq!(engine.state(), &before);
        engine.dispatch(GameCommand::Rest);
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(
            character.resources[&id("test.resource.recovery")].current,
            1
        );
        assert!(
            character
                .spellcasting
                .slots
                .values()
                .all(|slot| slot.current == slot.maximum)
        );
    }

    #[test]
    fn invalid_selections_and_unsafe_rest_leave_state_unchanged() {
        let (state, catalog) = fixture();
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            catalog,
            LootRules::default(),
            MagicRules::default(),
        );
        for slots in [
            BTreeMap::new(),
            [(1, 0)].into(),
            [(1, 5)].into(),
            [(1, 2), (2, 1)].into(),
            [(5, 1)].into(),
            [(6, 1)].into(),
            [(0, 1)].into(),
        ] {
            let mut before = engine.state().clone();
            assert!(engine.preview_short_rest_slot_recovery(&slots).is_err());
            let events = engine.dispatch(GameCommand::ShortRestWithSlotRecovery { slots });
            assert!(matches!(
                events.as_slice(),
                [GameEvent::CommandRejected { .. }]
            ));
            before.event_log.clone_from(&engine.state().event_log);
            assert_eq!(engine.state(), &before);
        }
        let (mut state, catalog) = fixture();
        state.world.as_mut().unwrap().can_rest = false;
        assert!(resolve(&state, &catalog, &[(1, 1)].into()).is_err());
    }

    #[test]
    fn daily_recovery_uses_the_day_the_short_rest_ends() {
        let (mut state, mut catalog) = fixture();
        let resource = id("test.resource.recovery");
        catalog.resources[0].recovery = Some("daily".to_owned());
        state
            .character
            .as_mut()
            .unwrap()
            .resources
            .get_mut(&resource)
            .unwrap()
            .current = 0;
        state.world.as_mut().unwrap().clock.total_minutes = 1_380;
        state.character.as_mut().unwrap().classes.push(ClassLevel {
            class_id: id("test.class.other"),
            level: 2,
            hit_die: 8,
        });
        let inventory = InventoryRules::default();
        let loot = LootRules::default();
        let magic = MagicRules::default();
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            inventory.clone(),
            catalog.clone(),
            loot.clone(),
            magic.clone(),
        );
        let initial = engine.state().clone();
        assert_eq!(engine.short_rest_slot_recovery_options().unwrap().budget, 3);
        let events = engine.dispatch(GameCommand::ShortRestWithSlotRecovery {
            slots: [(1, 1)].into(),
        });
        assert!(matches!(
            events.first(),
            Some(GameEvent::ShortRestSlotRecovery { .. })
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(character.resources[&resource].current, 0);
        assert_eq!(
            engine.state().world.as_ref().unwrap().clock.total_minutes,
            1_440
        );
        assert!(engine.short_rest_slot_recovery_options().is_none());
        let mut replay = initial.clone();
        apply_events_with_magic_rules(&mut replay, &events, &inventory, &loot, &catalog, &magic);
        let mut expected = engine.state().clone();
        expected.event_log.clone_from(&initial.event_log);
        assert_eq!(replay, expected);

        engine.dispatch(GameCommand::Rest);
        assert_eq!(
            engine.state().character.as_ref().unwrap().resources[&resource].current,
            0
        );
        engine.dispatch(GameCommand::Wait { minutes: 960 });
        assert_eq!(
            engine.state().character.as_ref().unwrap().resources[&resource].current,
            1
        );
    }

    #[test]
    fn daily_resource_refreshes_on_an_ordinary_rest_across_midnight() {
        let (mut state, mut catalog) = fixture();
        let resource = id("test.resource.recovery");
        catalog.resources[0].recovery = Some("daily".to_owned());
        state
            .character
            .as_mut()
            .unwrap()
            .resources
            .get_mut(&resource)
            .unwrap()
            .current = 0;
        state.world.as_mut().unwrap().clock.total_minutes = 1_379;
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            catalog,
            LootRules::default(),
            MagicRules::default(),
        );
        assert!(engine.short_rest_slot_recovery_options().is_none());
        engine.dispatch(GameCommand::ShortRest);
        assert_eq!(
            engine.state().character.as_ref().unwrap().resources[&resource].current,
            0
        );
        assert!(engine.short_rest_slot_recovery_options().is_some());
        engine.dispatch(GameCommand::Wait { minutes: 1 });
        assert!(engine.short_rest_slot_recovery_options().is_some());
    }
}
