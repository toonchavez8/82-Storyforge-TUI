use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::{
    Ability, CombatTarget, ContentId, DiceGroup, DiceRollRequest, GameState, RulesetCatalog,
    foresight_scene_bonus_count, rng_from_state, scene_check_bonus_dice,
};
use crate::{
    AbilityCheckDefinition, CombatCondition, ConditionSaveTiming, ConditionSkillCheckBonus,
    GameEvent, RollMode, SceneChoiceSelection, SkillDefinition, WorldState,
    engine::scene_checks::resolve_scene_ability_check,
};

fn id(value: &str) -> ContentId {
    ContentId::new(value).unwrap()
}

fn fixture() -> (GameState, RulesetCatalog) {
    let condition = id("test.condition.beautification");
    let skill = id("test.skill.deception");
    let mut state = GameState::new(id("test.scene.start"));
    let mut world = WorldState::new(id("test.location.start"), true, Vec::new());
    world.timed_conditions.push(CombatCondition {
        appearance_description: None,
        target: CombatTarget::Player,
        condition: condition.clone(),
        source_spell: None,
        source_spell_level: None,
        concentration_slot_level: None,
        rounds_remaining: 100,
        ends_on_save: None,
        save_timing: ConditionSaveTiming::EndOfTurn,
        save_dc: None,
        pending_damage: None,
        sustained_cast: None,
    });
    state.world = Some(world);
    let catalog = RulesetCatalog {
        skills: vec![SkillDefinition {
            id: skill.clone(),
            title: "Deception".to_owned(),
            ability: id("core.ability.charisma"),
            aliases: Vec::new(),
            description: String::new(),
        }],
        condition_skill_check_bonuses: vec![ConditionSkillCheckBonus {
            condition,
            ability: Ability::Charisma,
            skill,
            die_sides: 4,
        }],
        ..RulesetCatalog::default()
    };
    (state, catalog)
}

#[test]
fn bonus_applies_only_to_the_matching_active_player_check() {
    let (mut state, catalog) = fixture();
    let skill = id("test.skill.deception");
    assert_eq!(
        scene_check_bonus_dice(&state, &catalog, Ability::Charisma, Some(&skill)),
        vec![DiceGroup { count: 1, sides: 4 }]
    );
    assert!(scene_check_bonus_dice(&state, &catalog, Ability::Wisdom, Some(&skill)).is_empty());
    assert!(scene_check_bonus_dice(&state, &catalog, Ability::Charisma, None).is_empty());
    assert!(
        scene_check_bonus_dice(
            &state,
            &catalog,
            Ability::Charisma,
            Some(&id("test.skill.intimidation"))
        )
        .is_empty()
    );
    let active = &mut state.world.as_mut().unwrap().timed_conditions[0];
    active.target = CombatTarget::Enemy;
    assert!(scene_check_bonus_dice(&state, &catalog, Ability::Charisma, Some(&skill)).is_empty());
    let active = &mut state.world.as_mut().unwrap().timed_conditions[0];
    active.target = CombatTarget::Player;
    active.rounds_remaining = 0;
    assert!(scene_check_bonus_dice(&state, &catalog, Ability::Charisma, Some(&skill)).is_empty());
}

#[test]
fn scene_checks_roll_bonus_with_advantage_and_validate_foresight() {
    let (state, catalog) = fixture();
    let choice = SceneChoiceSelection {
        choice_id: "test".to_owned(),
        hidden: false,
        disabled: false,
        condition: None,
        combat: None,
        target: None,
        effects: Vec::new(),
        check: None,
    };
    let mut check = AbilityCheckDefinition {
        ability: Ability::Charisma,
        skill: Some(id("test.skill.deception")),
        tags: Vec::new(),
        dc: 12,
        stealth: None,
        mode: RollMode::Advantage,
        modifier: 2,
        success_target: None,
        failure_target: None,
    };
    let regions = crate::RegionRules::default();
    let (events, _) = resolve_scene_ability_check(
        &state,
        &choice,
        &check,
        &catalog,
        &regions,
        &mut ChaCha8Rng::seed_from_u64(42),
        None,
    )
    .unwrap();
    let GameEvent::DiceRolled { roll } = &events[0] else {
        panic!("expected a dice roll");
    };
    assert_eq!(roll.dice.len(), 3);
    assert_eq!(roll.dice[2].sides, 4);
    assert!(roll.dice[2].kept);
    assert_eq!(
        super::roll_dice(&mut ChaCha8Rng::seed_from_u64(42), &roll.request).as_ref(),
        Some(roll.as_ref())
    );
    check.mode = RollMode::Disadvantage;
    let (events, _) = resolve_scene_ability_check(
        &state,
        &choice,
        &check,
        &catalog,
        &regions,
        &mut rng_from_state(&state),
        Some((0, 17)),
    )
    .unwrap();
    let GameEvent::AbilityCheckRolled {
        dice: Some(roll), ..
    } = &events[1]
    else {
        panic!("expected a Foresight check");
    };
    assert_eq!(roll.dice.len(), 2);
    assert_eq!(roll.dice[0].value, 17);
    assert_eq!(
        foresight_scene_bonus_count(&state, &catalog, Ability::Charisma, roll, 17),
        Some(1)
    );
    let mut forged = (**roll).clone();
    forged.dice[1].value = if forged.dice[1].value == 4 { 1 } else { 4 };
    assert_eq!(
        foresight_scene_bonus_count(&state, &catalog, Ability::Charisma, &forged, 17),
        None
    );
    let mut missing_bonus = (**roll).clone();
    missing_bonus.dice.truncate(1);
    missing_bonus.total = 17 + missing_bonus.request.modifier;
    assert_eq!(
        foresight_scene_bonus_count(&state, &catalog, Ability::Charisma, &missing_bonus, 17),
        None
    );
}

#[test]
fn heroic_inspiration_rerolls_a_bonus_die_without_dropping_other_dice() {
    let request = DiceRollRequest {
        label: "test".to_owned(),
        dice: vec![
            DiceGroup {
                count: 1,
                sides: 20,
            },
            DiceGroup { count: 1, sides: 4 },
        ],
        modifier: 2,
        mode: RollMode::Advantage,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    let mut rng = ChaCha8Rng::seed_from_u64(42);
    let mut roll = super::roll_dice(&mut rng, &request).unwrap();
    let original = roll.clone();
    let replacement = super::super::heroic_inspiration::reroll_die(&mut roll, 2, &mut rng).unwrap();
    assert_eq!(replacement.dice[0].sides, 4);
    assert_eq!(&roll.dice[..2], &original.dice[..2]);
    assert!(roll.dice[2].kept);
    let expected = roll
        .dice
        .iter()
        .filter(|die| die.kept)
        .map(|die| i16::from(die.value))
        .sum::<i16>()
        + 2;
    assert_eq!(roll.total, expected);
}
