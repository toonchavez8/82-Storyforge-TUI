//! Mind Blank condition immunity and replay coverage.

use super::*;

const SPELL_ID: &str = "test.spell.charm-self";
const CHARMED_ID: &str = "test.condition.charmed";
const MIND_BLANK_ID: &str = "test.condition.mind-blank";

fn condition_definition(id: &str, tags: &[crate::ConditionTag]) -> crate::ConditionDefinition {
    crate::ConditionDefinition {
        id: ContentId::new(id).expect("condition ID is valid"),
        title: id.to_owned(),
        description: "Test condition.".to_owned(),
        prevents_actions: false,
        prevents_hostile_actions: false,
        ends_when_harmed_by_player: false,
        attack_rolls_against: None,
        attack_rolls_by: None,
        auto_fail_saves: Vec::new(),
        disadvantage_on_saves: Vec::new(),
        saving_throw_damage_adjustment: None,
        tags: tags.to_vec(),
        saving_throw_advantage_against: Vec::new(),
        sustained_action: None,
        action_escape_ability: None,
        movement_restriction: None,
        armor_class_modifier: None,
        saving_throw_modifiers: std::collections::BTreeMap::new(),
        movement_trigger: None,
        stabilization_check: None,
    }
}

fn charm_engine(with_mind_blank: bool) -> GameEngine {
    let spell_id = ContentId::new(SPELL_ID).expect("spell ID is valid");
    let mut ruleset = super::spell_catalog(spell_id.clone());
    ruleset.spells[0].title = "Test Charm".to_owned();
    ruleset.spells[0].casting.targets = crate::SpellTargets::SelfOnly;
    ruleset.spells[0].effects = vec![SpellEffect::ApplyCondition {
        condition: ContentId::new(CHARMED_ID).expect("condition ID is valid"),
        rounds: 10,
        ends_on_save: None,
        save_timing: crate::ConditionSaveTiming::EndOfTurn,
        damage_at_target_turn_end: None,
        target_duration_overrides: Vec::new(),
    }];
    ruleset.conditions.push(condition_definition(
        CHARMED_ID,
        &[crate::ConditionTag::Charmed],
    ));
    ruleset.conditions.push(condition_definition(
        MIND_BLANK_ID,
        &[crate::ConditionTag::ImmuneToCharmed],
    ));

    let mut character =
        super::character_with_known_spell(spell_id).expect("test character is valid");
    character.spellcasting.slots.insert(
        1,
        crate::CharacterResource {
            current: 1,
            maximum: 1,
        },
    );
    let mut setup = super::duel_setup();
    setup.enemy_hp = 1_000;
    setup.enemy_attack_bonus = i8::MIN;
    setup.victory_target = None;
    let mut state = GameState::new(ContentId::new("test.scene.duel").unwrap());
    state.character = Some(character);
    state.player_character = Some(super::combat_character(100, 0));
    state.combat = Some(CombatState::from_setup(setup));
    if with_mind_blank {
        state
            .combat
            .as_mut()
            .unwrap()
            .conditions
            .push(CombatCondition {
                appearance_description: None,
                target: CombatTarget::Player,
                condition: ContentId::new(MIND_BLANK_ID).unwrap(),
                source_spell: None,
                source_spell_level: None,
                concentration_slot_level: None,
                rounds_remaining: 100,
                ends_on_save: None,
                save_timing: crate::ConditionSaveTiming::EndOfTurn,
                save_dc: None,
                pending_damage: None,
                sustained_cast: None,
            });
    }
    GameEngine::new_with_magic_rules(
        state,
        47,
        InventoryRules::default(),
        ruleset,
        LootRules::default(),
        crate::MagicRules::new(9, crate::SpellPreparation::KnownSpells).unwrap(),
    )
}

#[test]
fn active_mind_blank_blocks_charmed_application_and_replays_the_no_op() {
    let mut engine = charm_engine(true);
    let before = engine.state().clone();
    let events = engine.dispatch(GameCommand::CastSpellAtTarget {
        spell: ContentId::new(SPELL_ID).unwrap(),
        slot_level: Some(1),
        character_level: 1,
        target: CombatTarget::Player,
    });
    let cast = events
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(cast),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the charm cast is recorded: {events:#?}"));
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::ConditionsChanged { condition, previous, current, .. }]
            if condition.as_str() == CHARMED_ID && previous == current
    ));
    assert_eq!(
        engine.state().combat.as_ref().unwrap().conditions.len(),
        1,
        "the Charmed condition is not added"
    );

    let mut replayed = before;
    super::apply_events_with_magic_rules(
        &mut replayed,
        &events,
        &InventoryRules::default(),
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(replayed.combat, engine.state().combat);
    assert_eq!(
        replayed.character.as_ref().unwrap().spellcasting.slots[&1].current,
        0
    );
}

#[test]
fn charm_applies_when_mind_blank_is_not_active() {
    let mut engine = charm_engine(false);
    let events = engine.dispatch(GameCommand::CastSpellAtTarget {
        spell: ContentId::new(SPELL_ID).unwrap(),
        slot_level: Some(1),
        character_level: 1,
        target: CombatTarget::Player,
    });
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::TargetedSpellCast(cast)
            if cast.applications.iter().any(|application| matches!(
                application,
                SpellEffectApplication::ConditionsChanged { condition, current, .. }
                    if condition.as_str() == CHARMED_ID
                        && current.iter().any(|active| active.condition.as_str() == CHARMED_ID)
            ))
    )));
    assert!(
        engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .conditions
            .iter()
            .any(|active| active.condition.as_str() == CHARMED_ID)
    );
}
