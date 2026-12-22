use super::{
    ContentId, GameEvent, GameState, InventoryRules, MagicCommand, MagicRules, RulesetCatalog,
    magic_rules_for_state, rest, rest_with_preparation,
};
use crate::LongRestCantripExchange;

fn exchange_class<'a>(state: &'a GameState, catalog: &'a RulesetCatalog) -> Option<&'a ContentId> {
    let character = state.character.as_ref()?;
    let [class] = character.classes.as_slice() else {
        return None;
    };
    catalog
        .magic_profiles
        .iter()
        .find(|profile| {
            profile.class_id == class.class_id && profile.allow_cantrip_exchange_on_long_rest
        })
        .map(|profile| &profile.class_id)
}

pub(super) fn options(state: &GameState, catalog: &RulesetCatalog) -> Vec<LongRestCantripExchange> {
    let Some(class) = exchange_class(state, catalog) else {
        return Vec::new();
    };
    let Some(character) = state.character.as_ref() else {
        return Vec::new();
    };
    let Some(profile) = catalog
        .magic_profiles
        .iter()
        .find(|profile| &profile.class_id == class)
    else {
        return Vec::new();
    };
    let class_cantrips: Vec<_> = catalog
        .spells
        .iter()
        .filter(|spell| {
            spell.level == 0
                && profile
                    .spell_grants
                    .iter()
                    .any(|grant| &grant.source == class && grant.spells.contains(&spell.id))
        })
        .map(|spell| &spell.id)
        .collect();
    let casting = &character.spellcasting;
    let mut exchanges = Vec::new();
    for previous in &casting.known_spells {
        if !class_cantrips.contains(&previous) || casting.bonus_spells.contains(previous) {
            continue;
        }
        for replacement in &class_cantrips {
            if !casting.known_spells.contains(replacement) {
                exchanges.push(LongRestCantripExchange {
                    previous: previous.clone(),
                    replacement: (*replacement).clone(),
                });
            }
        }
    }
    exchanges
}

pub(super) fn resolve(
    state: &GameState,
    catalog: &RulesetCatalog,
    inventory: &InventoryRules,
    fallback: &MagicRules,
    spells: Option<&[ContentId]>,
    exchange: &LongRestCantripExchange,
) -> Result<Vec<GameEvent>, String> {
    let class = exchange_class(state, catalog)
        .ok_or_else(|| "the active class cannot exchange cantrips during a long rest".to_owned())?;
    if !options(state, catalog).contains(exchange) {
        return Err("the selected cantrip exchange is unavailable".to_owned());
    }
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "a ruleset-aware character is required".to_owned())?;
    let mut rules =
        magic_rules_for_state(fallback, catalog, state).map_err(|error| error.to_string())?;
    rules.set_learning_window_open(true);
    let replacement = rules.handle(
        &character.spellcasting,
        &MagicCommand::ReplaceSpell {
            previous: exchange.previous.clone(),
            replacement: exchange.replacement.clone(),
            source: class.clone(),
        },
        &catalog.spells,
    );
    if let [crate::MagicEvent::MagicCommandRejected { reason }] = replacement.as_slice() {
        return Err(reason.clone());
    }
    let mut events = if let Some(spells) = spells {
        let mut events = rest_with_preparation(state, catalog, inventory, fallback, spells)?;
        if !events
            .iter()
            .any(|event| matches!(event, GameEvent::Rested { .. }))
        {
            return Ok(events);
        }
        events.remove(0);
        events
    } else {
        let events = rest(state, catalog, inventory);
        if let [GameEvent::CommandRejected { reason }] = events.as_slice() {
            return Err(reason.clone());
        }
        events
    };
    if !events
        .iter()
        .any(|event| matches!(event, GameEvent::Rested { .. }))
    {
        return Ok(events);
    }
    events.insert(
        0,
        GameEvent::LongRestCantripExchange {
            spells: spells.map(<[ContentId]>::to_vec),
            exchange: exchange.clone(),
        },
    );
    events.push(GameEvent::Magic(Box::new(replacement)));
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CharacterAggregate, ClassLevel, ClassMagicProfile, GameCommand, GameEngine, LootRules,
        SpellDefinition, SpellGrant, SpellPreparation, WorldState, apply_events_with_magic_rules,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    fn fixture() -> (GameState, RulesetCatalog, LongRestCantripExchange) {
        let class = id("test.class.wizard");
        let previous = id("test.spell.first");
        let replacement = id("test.spell.second");
        let leveled = id("test.spell.leveled");
        let mut character = CharacterAggregate::new(id("test.ruleset"), "test".to_owned());
        character.classes.push(ClassLevel {
            class_id: class.clone(),
            level: 1,
            hit_die: 6,
        });
        character.spellcasting.known_spells = vec![previous.clone(), leveled.clone()];
        let mut state = GameState::new(id("test.scene"));
        state.character = Some(character);
        state.world = Some(WorldState::new(id("test.location"), true, Vec::new()));
        let mut catalog = RulesetCatalog::default();
        for (spell, level) in [
            (previous.clone(), 0),
            (replacement.clone(), 0),
            (leveled, 1),
        ] {
            catalog.spells.push(SpellDefinition {
                id: spell,
                title: "Test spell".to_owned(),
                level,
                school: "Test".to_owned(),
                tags: Vec::new(),
                description: "Test spell.".to_owned(),
                ritual: false,
                effects: Vec::new(),
                casting: crate::SpellCasting::default(),
                cantrip_scaling: Vec::new(),
                upcast: Vec::new(),
            });
        }
        catalog.magic_profiles.push(ClassMagicProfile {
            class_id: class.clone(),
            maximum_spell_level: 1,
            preparation: SpellPreparation::Prepared { capacity: 1 },
            preparation_capacity: None,
            allow_cantrip_replacements: false,
            allow_cantrip_exchange_on_long_rest: true,
            short_rest_prepared_exchange_minimum_level: None,
            short_rest_slot_recovery: None,
            metamagic_category: None,
            flexible_casting: None,
            fierce_spell: None,
            resistant_spell: None,
            spell_grants: vec![SpellGrant {
                source: class,
                spells: catalog
                    .spells
                    .iter()
                    .map(|spell| spell.id.clone())
                    .collect(),
            }],
            class_progression: Vec::new(),
            slot_progression: Vec::new(),
        });
        (
            state,
            catalog,
            LongRestCantripExchange {
                previous,
                replacement,
            },
        )
    }

    #[test]
    fn exchange_and_preparation_are_atomic_and_replay_checked() {
        let (state, catalog, exchange) = fixture();
        let fallback = MagicRules::default();
        let mut engine = GameEngine::new_with_magic_rules(
            state,
            42,
            InventoryRules::default(),
            catalog.clone(),
            LootRules::default(),
            fallback.clone(),
        );
        let before = engine.state().clone();
        let preparation = vec![id("test.spell.leveled")];
        let command = GameCommand::RestWithCantripExchange {
            spells: Some(preparation.clone()),
            exchange: exchange.clone(),
        };
        let events = engine.dispatch(command);
        assert!(matches!(
            events.first(),
            Some(GameEvent::LongRestCantripExchange { .. })
        ));
        let character = engine.state().character.as_ref().unwrap();
        assert_eq!(character.spellcasting.prepared_spells, preparation);
        assert!(
            character
                .spellcasting
                .known_spells
                .contains(&exchange.replacement)
        );
        assert!(
            !character
                .spellcasting
                .known_spells
                .contains(&exchange.previous)
        );
        assert_eq!(
            engine.state().world.as_ref().unwrap().clock.total_minutes,
            480
        );
        let serialized = ron::to_string(&events).unwrap();
        let restored: Vec<GameEvent> = ron::from_str(&serialized).unwrap();
        let mut replay = before.clone();
        apply_events_with_magic_rules(
            &mut replay,
            &restored,
            &InventoryRules::default(),
            &LootRules::default(),
            &catalog,
            &fallback,
        );
        let mut expected = engine.state().clone();
        expected.event_log.clone_from(&before.event_log);
        assert_eq!(replay, expected);
        let mut truncated = before.clone();
        apply_events_with_magic_rules(
            &mut truncated,
            &restored[..restored.len() - 1],
            &InventoryRules::default(),
            &LootRules::default(),
            &catalog,
            &fallback,
        );
        assert_eq!(truncated, before);
    }

    #[test]
    fn exchange_rejects_wrong_levels_disabled_profiles_and_unsafe_rest() {
        let (mut state, mut catalog, exchange) = fixture();
        let inventory = InventoryRules::default();
        let magic = MagicRules::default();
        let invalid = LongRestCantripExchange {
            previous: id("test.spell.leveled"),
            replacement: exchange.replacement.clone(),
        };
        assert!(resolve(&state, &catalog, &inventory, &magic, Some(&[]), &invalid).is_err());
        state.world.as_mut().unwrap().can_rest = false;
        assert!(resolve(&state, &catalog, &inventory, &magic, Some(&[]), &exchange).is_err());
        state.world.as_mut().unwrap().can_rest = true;
        catalog.magic_profiles[0].allow_cantrip_exchange_on_long_rest = false;
        assert!(options(&state, &catalog).is_empty());
        assert!(resolve(&state, &catalog, &inventory, &magic, Some(&[]), &exchange).is_err());
    }

    #[test]
    fn speed_reductions_do_not_stack_and_respect_other_restrictions() {
        let mut catalog = RulesetCatalog::default();
        for (name, restriction) in [
            ("first", "ReducedBy(10)"),
            ("second", "ReducedBy(15)"),
            ("half", "Halved"),
            ("stop", "Stopped"),
        ] {
            let definition = format!(
                r#"(id: "test.condition.{name}", title: "Test", description: "Test.", movement_restriction: Some({restriction}))"#
            );
            catalog.conditions.push(ron::from_str(&definition).unwrap());
        }
        let condition = |name: &str| crate::CombatCondition {
            appearance_description: None,
            target: crate::CombatTarget::Enemy,
            condition: id(&format!("test.condition.{name}")),
            source_spell: None,
            source_spell_level: None,
            concentration_slot_level: None,
            rounds_remaining: 1,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::default(),
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        };
        let mut conditions = vec![condition("first"), condition("second")];
        let speed = |conditions: &[crate::CombatCondition]| {
            super::super::restricted_movement_speed(
                conditions,
                &catalog,
                crate::CombatTarget::Enemy,
                30,
            )
        };
        assert_eq!(speed(&conditions), 15);
        conditions.push(condition("half"));
        assert_eq!(speed(&conditions), 7);
        conditions.push(condition("stop"));
        assert_eq!(speed(&conditions), 0);
    }
}
