use super::*;

struct DraughtFixture {
    initial: GameState,
    inventory: InventoryRules,
    catalog: RulesetCatalog,
    instance: crate::ItemInstanceId,
    draught: ContentId,
    charm: crate::CombatCondition,
    fear: crate::CombatCondition,
}

fn draught_fixture() -> Result<DraughtFixture, crate::IdError> {
    let (mut state, inventory, mut catalog, instance) = super::healing_dose_fixture(7)?;
    let draught = ContentId::new("test.condition.draught")?;
    let charm_id = ContentId::new("test.condition.charm")?;
    let fear_id = ContentId::new("test.condition.fear")?;
    catalog.conditions.extend([
        ron::from_str::<crate::ConditionDefinition>(
            r#"(id: "test.condition.draught", title: "Draught", description: "Suppresses charm and fear.", saving_throw_advantage_against: [charmed, frightened])"#,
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
            .all(|active| active.condition == fixture.draught)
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
