use super::*;

struct DraughtFixture {
    initial: GameState,
    inventory: InventoryRules,
    catalog: RulesetCatalog,
    instance: crate::ItemInstanceId,
    draught: ContentId,
    indifference: ContentId,
    charm: crate::CombatCondition,
    fear: crate::CombatCondition,
}

fn draught_fixture() -> Result<DraughtFixture, crate::IdError> {
    let (mut state, inventory, mut catalog, instance) = super::healing_dose_fixture(7)?;
    let draught = ContentId::new("test.condition.draught")?;
    let indifference = ContentId::new("test.condition.draught-indifference")?;
    let charm_id = ContentId::new("test.condition.charm")?;
    let fear_id = ContentId::new("test.condition.fear")?;
    catalog.conditions.extend([
        ron::from_str::<crate::ConditionDefinition>(
            r#"(id: "test.condition.draught", title: "Draught", description: "Suppresses charm and fear.", saving_throw_advantage_against: [charmed, frightened])"#,
        )
        .unwrap(),
        ron::from_str::<crate::ConditionDefinition>(
            r#"(id: "test.condition.draught-indifference", title: "Indifference", description: "Temporary indifference.")"#,
        )
        .unwrap(),
        ron::from_str::<crate::ConditionDefinition>(
            r#"(id: "test.condition.charm", title: "Charm", description: "Charmed.", tags: [charmed])"#,
        )
        .unwrap(),
        ron::from_str::<crate::ConditionDefinition>(
            r#"(id: "test.condition.fear", title: "Fear", description: "Frightened.", tags: [frightened])"#,
        )
        .unwrap(),
    ]);
    let effect = catalog.items[0].use_effects.values_mut().next().unwrap();
    effect.healing.clear();
    effect.scene_status = None;
    effect.timed_condition = Some(crate::TimedItemCondition {
        condition: draught.clone(),
        rounds: 600,
        removes_condition_tags: vec![
            crate::ConditionTag::Charmed,
            crate::ConditionTag::Frightened,
        ],
        restore_removed_conditions_on_expiry: true,
        temporary_indifference_condition: Some(indifference.clone()),
    });

    let condition = |id, rounds_remaining| crate::CombatCondition {
        appearance_description: None,
        target: CombatTarget::Player,
        condition: id,
        source_spell: Some(ContentId::new("test.spell.hostile").unwrap()),
        source_spell_level: Some(1),
        concentration_slot_level: None,
        rounds_remaining,
        ends_on_save: None,
        save_timing: crate::ConditionSaveTiming::EndOfTurn,
        save_dc: Some(12),
        pending_damage: None,
        sustained_cast: None,
    };
    let charm = condition(charm_id, 8);
    let fear = condition(fear_id, 13);
    state.world = Some(WorldState::new(
        ContentId::new("test.location.apothecary")?,
        true,
        Vec::new(),
    ));
    state
        .world
        .as_mut()
        .unwrap()
        .timed_conditions
        .extend([charm.clone(), fear.clone()]);

    Ok(DraughtFixture {
        initial: state,
        inventory,
        catalog,
        instance,
        draught,
        indifference,
        charm,
        fear,
    })
}

fn engine_for(fixture: &DraughtFixture, state: GameState) -> GameEngine {
    GameEngine::new_with_magic_rules(
        state,
        42,
        fixture.inventory.clone(),
        fixture.catalog.clone(),
        LootRules::default(),
        MagicRules::default(),
    )
}

fn use_draught(fixture: &DraughtFixture) -> (GameEngine, Vec<GameEvent>) {
    let mut engine = engine_for(fixture, fixture.initial.clone());
    let events = engine.dispatch(GameCommand::Item(Box::new(ItemCommand::UseItem {
        instance: fixture.instance,
    })));
    (engine, events)
}

fn spell_damage_event(
    target: CombatTarget,
    label: &str,
    previous_hit_points: i32,
    current_hit_points: i32,
) -> Result<GameEvent, crate::IdError> {
    use crate::{DiceRoll, DiceRollRequest, SpellEffectApplication, TargetedSpellCast};

    Ok(GameEvent::TargetedSpellCast(Box::new(TargetedSpellCast {
        target,
        additional_targets: Vec::new(),
        area_center_feet_from_player: None,
        condition_to_remove: None,
        held_object_target: None,
        object_drop_direction: None,
        magic_events: Vec::new(),
        applications: vec![SpellEffectApplication::Damage {
            target,
            damage_type: ContentId::new("core.damage.force")?,
            roll: DiceRoll {
                request: DiceRollRequest {
                    label: label.to_owned(),
                    dice: Vec::new(),
                    modifier: 0,
                    mode: crate::RollMode::Normal,
                    drop_lowest: 0,
                    drop_highest: 0,
                    d20_floor: None,
                },
                dice: Vec::new(),
                total: 1,
            },
            bonus_dice: Vec::new(),
            damage_multiplier: 1,
            half_damage: false,
            damage_resisted: false,
            damage_vulnerable: false,
            damage_immune: false,
            previous_hit_points,
            current_hit_points,
            concentration_save: None,
        }],
    })))
}

#[test]
fn old_game_state_without_suppression_field_defaults_empty() -> Result<(), crate::IdError> {
    let old_shape = ron::to_string(&GameState::new(ContentId::new("test.scene.legacy")?))
        .expect("legacy-shaped state should serialize");
    assert!(!old_shape.contains("condition_suppressions"));

    let loaded: GameState = ron::from_str(&old_shape).expect("legacy state should load");
    assert!(loaded.condition_suppressions.is_empty());
    Ok(())
}

#[test]
fn draught_restores_exact_conditions_after_expiry_and_resume() -> Result<(), crate::IdError> {
    let fixture = draught_fixture()?;
    let (engine, _) = use_draught(&fixture);
    assert_eq!(engine.state().condition_suppressions.len(), 2);
    assert!(
        engine
            .state()
            .world
            .as_ref()
            .unwrap()
            .timed_conditions
            .iter()
            .any(|active| active.condition == fixture.draught)
    );
    assert!(
        engine
            .state()
            .world
            .as_ref()
            .unwrap()
            .timed_conditions
            .iter()
            .any(|active| active.condition == fixture.indifference)
    );

    let saved = ron::to_string(engine.state()).expect("active suppression should save");
    let loaded: GameState = ron::from_str(&saved).expect("active suppression should load");
    assert_eq!(
        loaded.condition_suppressions,
        engine.state().condition_suppressions
    );
    let mut resumed = engine_for(&fixture, loaded);

    resumed.dispatch(GameCommand::Wait { minutes: 59 });
    assert_eq!(resumed.state().condition_suppressions.len(), 2);
    resumed.dispatch(GameCommand::Wait { minutes: 1 });
    let active = &resumed.state().world.as_ref().unwrap().timed_conditions;
    assert!(active.contains(&fixture.charm));
    assert!(active.contains(&fixture.fear));
    assert!(
        !active
            .iter()
            .any(|condition| condition.condition == fixture.draught)
    );
    assert!(resumed.state().condition_suppressions.is_empty());
    Ok(())
}

#[test]
fn draught_indifference_ends_on_source_triggers_and_replays() -> Result<(), crate::IdError> {
    use crate::{CombatActor, GameEvent, TimedConditionEndTrigger};

    let fixture = draught_fixture()?;
    let (engine, _) = use_draught(&fixture);
    let attack = GameEvent::CombatAttackResolved {
        attacker: CombatActor::Enemy,
        target: Some(CombatTarget::Player),
        total: 9,
        target_ac: 13,
        hit: false,
    };
    let spell_harm = spell_damage_event(CombatTarget::Player, "test spell damage", 10, 9)?;
    let ally_harmed = GameEvent::CombatDamageApplied {
        target: CombatTarget::Ally(crate::AllyId(1)),
        amount: 1,
        remaining_hp: 7,
        concentration_save: None,
        damage_adjustment: None,
    };
    let ally_spell_harmed = spell_damage_event(
        CombatTarget::Ally(crate::AllyId(1)),
        "test ally spell damage",
        8,
        7,
    )?;
    for (cause, expected) in [
        (attack.clone(), TimedConditionEndTrigger::Attacked),
        (spell_harm, TimedConditionEndTrigger::SpellHarm),
        (ally_harmed, TimedConditionEndTrigger::WitnessedAllyHarmed),
        (
            ally_spell_harmed,
            TimedConditionEndTrigger::WitnessedAllyHarmed,
        ),
    ] {
        let mut events = vec![cause];
        crate::engine::append_timed_condition_end_events(
            engine.state(),
            &fixture.catalog,
            &mut events,
        );
        assert!(matches!(
            events.last(),
            Some(GameEvent::TimedConditionEndedByTrigger {
                condition, trigger, ..
            })
                if condition == &fixture.indifference && *trigger == expected
        ));
    }

    let mut replayed = engine.state().clone();
    let conditions = std::mem::take(
        &mut replayed
            .world
            .as_mut()
            .expect("Draught tracks world time")
            .timed_conditions,
    );
    let mut combat = crate::CombatState::from_setup(duel_setup());
    combat.conditions = conditions;
    replayed.combat = Some(combat);
    let mut events = vec![attack];
    crate::engine::append_timed_condition_end_events(&replayed, &fixture.catalog, &mut events);
    apply_events_with_magic_rules(
        &mut replayed,
        &events,
        &fixture.inventory,
        &LootRules::default(),
        &fixture.catalog,
        &MagicRules::default(),
    );
    let active = &replayed.combat.as_ref().unwrap().conditions;
    assert!(
        active
            .iter()
            .any(|condition| condition.condition == fixture.draught)
    );
    assert!(
        !active
            .iter()
            .any(|condition| condition.condition == fixture.indifference)
    );
    Ok(())
}

#[test]
fn draught_restoration_replays_to_the_same_world_state() -> Result<(), crate::IdError> {
    let fixture = draught_fixture()?;
    let (mut engine, mut events) = use_draught(&fixture);
    events.extend(engine.dispatch(GameCommand::Wait { minutes: 59 }));
    events.extend(engine.dispatch(GameCommand::Wait { minutes: 1 }));

    let mut replayed = fixture.initial;
    apply_events_with_magic_rules(
        &mut replayed,
        &events,
        &fixture.inventory,
        &LootRules::default(),
        &fixture.catalog,
        &MagicRules::default(),
    );
    assert_eq!(replayed.world, engine.state().world);
    assert_eq!(
        replayed.condition_suppressions,
        engine.state().condition_suppressions
    );
    Ok(())
}
