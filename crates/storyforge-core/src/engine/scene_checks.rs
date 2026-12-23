//! Resolves configured scene checks and their deterministic modifiers.

use super::scene_check_bonuses::{append_foresight_scene_bonus, scene_check_dice};

use super::{
    Ability, ChaCha8Rng, CombatTarget, ContentId, DiceGroup, DiceRoll, DiceRollRequest, GameEvent,
    GameState, QuestRules, RulesetCatalog, RuntimeRules, SceneChoiceSelection, ability_modifier,
    accumulate_attack_roll_mode, active_timeline_conditions, apply_exhaustion_d20_penalty,
    condition_check_advantage, derive_current_character, exhaustion_effects_for_target,
    foresight_pool_size, player_check_disadvantage, proficiency_bonus, rejected_command, roll_dice,
};

pub(super) fn configured_ability_modifier(
    derived: Option<&crate::DerivedCharacter>,
    ability: Ability,
) -> Result<Option<i16>, String> {
    let id = match ability {
        Ability::Strength => "core.ability.strength",
        Ability::Dexterity => "core.ability.dexterity",
        Ability::Constitution => "core.ability.constitution",
        Ability::Intelligence => "core.ability.intelligence",
        Ability::Wisdom => "core.ability.wisdom",
        Ability::Charisma => "core.ability.charisma",
    };
    let Some(value) = derived.and_then(|derived| {
        derived
            .ability_modifiers
            .iter()
            .find_map(|(ability_id, value)| (ability_id.as_str() == id).then_some(*value))
    }) else {
        return Ok(None);
    };
    i16::try_from(value)
        .map(Some)
        .map_err(|_| format!("derived modifier for `{id}` exceeds the supported range"))
}

pub(super) fn configured_derived_value(
    derived: Option<&crate::DerivedCharacter>,
    id: &str,
) -> Option<i32> {
    derived.and_then(|derived| {
        derived
            .values
            .iter()
            .find_map(|(value_id, value)| (value_id.as_str() == id).then_some(*value))
    })
}

pub(super) fn has_skill_proficiency(state: &GameState, skill: &crate::ContentId) -> bool {
    if let Some(character) = &state.character {
        character
            .proficiencies
            .get(&crate::ProficiencyDomain::Skill)
            .is_some_and(|skills| skills.contains(skill))
    } else {
        state
            .player_character
            .as_ref()
            .is_some_and(|character| character.skill_proficiencies.contains(skill))
    }
}

pub(super) fn scene_check_skill_modifier(
    state: &GameState,
    derived: Option<&crate::DerivedCharacter>,
    ruleset_catalog: &RulesetCatalog,
    skill: Option<&crate::ContentId>,
) -> Result<i16, String> {
    let Some(skill) = skill.filter(|skill| has_skill_proficiency(state, skill)) else {
        return Ok(0);
    };
    if state.character.is_some() {
        let bonus = i32::from(scene_check_proficiency_bonus(state, derived)?);
        let default_skill_ability_modifier = ruleset_catalog
            .skills
            .iter()
            .find(|definition| &definition.id == skill)
            .and_then(|definition| derived?.ability_modifiers.get(&definition.ability).copied())
            .unwrap_or_default();
        let full_skill_modifier = derived
            .and_then(|character| character.skill_modifiers.get(skill).copied())
            .unwrap_or(default_skill_ability_modifier.saturating_add(bonus));
        let supplemental_modifier = full_skill_modifier
            .saturating_sub(default_skill_ability_modifier)
            .saturating_sub(bonus);
        return i16::try_from(bonus.saturating_add(supplemental_modifier)).map_err(|_| {
            format!("proficiency and skill modifiers for `{skill}` are out of range")
        });
    }
    scene_check_proficiency_bonus(state, derived)
}

pub(super) fn scene_check_proficiency_bonus(
    state: &GameState,
    derived: Option<&crate::DerivedCharacter>,
) -> Result<i16, String> {
    if state.character.is_some() {
        let bonus = derived
            .and_then(|character| {
                character.values.iter().find_map(|(id, value)| {
                    (id.as_str() == "core.derived.proficiency_bonus").then_some(*value)
                })
            })
            .ok_or_else(|| "proficiency bonus is unavailable for this ability check".to_owned())?;
        return i16::try_from(bonus)
            .map_err(|_| "proficiency bonus for this ability check is out of range".to_owned());
    }

    Ok(state
        .player_character
        .as_ref()
        .map_or(0, |character| i16::from(proficiency_bonus(character.level))))
}

pub(super) fn proficient_ability_check_d20_floor(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    ability: Ability,
    skill: Option<&crate::ContentId>,
) -> Option<u8> {
    skill.filter(|skill| has_skill_proficiency(state, skill))?;
    let character = state.character.as_ref()?;
    let ability_id = match ability {
        Ability::Strength => "core.ability.strength",
        Ability::Dexterity => "core.ability.dexterity",
        Ability::Constitution => "core.ability.constitution",
        Ability::Intelligence => "core.ability.intelligence",
        Ability::Wisdom => "core.ability.wisdom",
        Ability::Charisma => "core.ability.charisma",
    };
    ruleset_catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::FloorProficientAbilityCheckD20 { abilities, minimum }
                if abilities
                    .iter()
                    .any(|configured| configured.as_str() == ability_id) =>
            {
                Some(*minimum)
            }
            _ => None,
        })
        .max()
}

pub(super) fn handle_exam_command(
    state: &GameState,
    quests: &QuestRules,
    ruleset: &RulesetCatalog,
    regions: &crate::RegionRules,
    command: &crate::ExamCommand,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let definition = match crate::exam::validate_action(state, quests, command) {
        Ok(definition) => definition,
        Err(reason) => return rejected_command(reason),
    };
    let foresight = if let crate::ExamCommand::TakeWithForesight { roll_index, .. } = command {
        if foresight_pool_size(state, ruleset).is_none()
            || definition
                .check
                .tags
                .contains(&crate::AbilityCheckTag::Passive)
        {
            return rejected_command("Foresight is unavailable for this exam".into());
        }
        let Some(value) = state
            .foresight_rolls
            .get(*roll_index)
            .copied()
            .filter(|value| (1..=20).contains(value))
        else {
            return rejected_command("that Foresight roll is unavailable".into());
        };
        Some((*roll_index, value))
    } else {
        None
    };
    let check = if matches!(
        command,
        crate::ExamCommand::Take { .. } | crate::ExamCommand::TakeWithForesight { .. }
    ) {
        let choice = SceneChoiceSelection {
            choice_id: definition.id.to_string(),
            hidden: false,
            disabled: false,
            condition: None,
            combat: None,
            target: None,
            effects: Vec::new(),
            check: None,
        };
        let events = match resolve_scene_ability_check(
            state,
            &choice,
            &definition.check,
            ruleset,
            regions,
            rng,
            foresight,
        ) {
            Ok((events, _)) => events,
            Err(reason) => return rejected_command(reason),
        };
        match events.as_slice() {
            [GameEvent::PassiveAbilityCheckResolved(result)] => Some(result.clone()),
            [
                _,
                GameEvent::AbilityCheckRolled {
                    ability,
                    dc,
                    roll,
                    modifier,
                    total,
                    success,
                    dice,
                },
            ] => Some(crate::CheckResult {
                ability: *ability,
                dc: *dc,
                roll: *roll,
                modifier: *modifier,
                total: *total,
                success: *success,
                dice: dice.as_deref().cloned(),
            }),
            _ => return rejected_command("the final exam check could not be resolved".to_owned()),
        }
    } else {
        None
    };
    match crate::exam::transition(state, definition, command, check) {
        Ok(transition) => vec![GameEvent::ExamChanged(Box::new(transition))],
        Err(reason) => rejected_command(reason),
    }
}

pub(super) fn regional_check_modifiers(
    state: &GameState,
    choice: &SceneChoiceSelection,
    check: &crate::AbilityCheckDefinition,
    regions: &crate::RegionRules,
) -> (i16, String) {
    let modifiers = check
        .skill
        .as_ref()
        .map_or_else(Vec::new, |skill| regions.skill_modifiers(state, skill));
    let amount = modifiers
        .iter()
        .fold(0_i16, |total, entry| total.saturating_add(entry.amount));
    let label = if modifiers.is_empty() {
        format!("{} check", choice.choice_id)
    } else {
        format!(
            "{} check ({})",
            choice.choice_id,
            modifiers
                .iter()
                .map(|entry| entry.description.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    (amount, label)
}

pub(super) fn resolve_scene_ability_check(
    state: &GameState,
    choice: &SceneChoiceSelection,
    check: &crate::AbilityCheckDefinition,
    ruleset_catalog: &RulesetCatalog,
    regions: &crate::RegionRules,
    rng: &mut ChaCha8Rng,
    foresight: Option<(usize, u8)>,
) -> Result<(Vec<GameEvent>, Option<crate::ContentId>), String> {
    if check.stealth.is_some() {
        return Err("opposed stealth openings require a scene choice".to_owned());
    }
    let sight = crate::vision::check_vision(state, ruleset_catalog, check)?;
    let derived = derive_current_character(state, ruleset_catalog)?;
    let base_modifier = match configured_ability_modifier(derived.as_ref(), check.ability)? {
        Some(modifier) => modifier,
        None => state.player_character.as_ref().map_or(0, |character| {
            i16::from(ability_modifier(character.abilities.get(check.ability)))
        }),
    };
    let skill_modifier = scene_check_skill_modifier(
        state,
        derived.as_ref(),
        ruleset_catalog,
        check.skill.as_ref(),
    )?;
    let feature_modifier =
        scene_check_feature_modifier(state, check, derived.as_ref(), ruleset_catalog)?;
    let travel_modifier = travel_passive_modifier(state, check, ruleset_catalog);
    let (regional_modifier, check_label) = regional_check_modifiers(state, choice, check, regions);
    let exhaustion = exhaustion_effects_for_target(state, ruleset_catalog, CombatTarget::Player);
    let modifier = base_modifier
        .saturating_add(skill_modifier)
        .saturating_add(feature_modifier)
        .saturating_add(travel_modifier)
        .saturating_add(regional_modifier)
        .saturating_add(check.modifier);
    let modifier = apply_exhaustion_d20_penalty(modifier, exhaustion)?;
    let d20_floor = proficient_ability_check_d20_floor(
        state,
        ruleset_catalog,
        check.ability,
        check.skill.as_ref(),
    );
    let feature_advantage = scene_check_advantage(state, check, ruleset_catalog);
    let mut advantage = feature_advantage;
    let mut disadvantage = player_check_disadvantage(state, ruleset_catalog, check, exhaustion)
        || sight.is_some_and(crate::VisionMode::impairs_sight_perception)
        || (sight.is_some()
            && crate::vision::sight_in_direct_sunlight(check)
            && crate::vision::sunlight_disadvantage(state, ruleset_catalog));
    accumulate_attack_roll_mode(Some(check.mode), &mut advantage, &mut disadvantage);
    for mode in travel_check_modes(state, check, ruleset_catalog) {
        accumulate_attack_roll_mode(Some(mode), &mut advantage, &mut disadvantage);
    }
    let mode = match (advantage, disadvantage) {
        (true, false) => crate::RollMode::Advantage,
        (false, true) => crate::RollMode::Disadvantage,
        (true, true) | (false, false) => crate::RollMode::Normal,
    };
    if check.tags.contains(&crate::AbilityCheckTag::Passive) {
        return resolve_passive_scene_check(check, choice, modifier, mode);
    }
    let request = DiceRollRequest {
        label: check_label,
        dice: scene_check_dice(state, ruleset_catalog, check),
        modifier,
        mode,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor,
    };
    let (roll, roll_event) = roll_scene_check(request, rng, foresight)?;
    let total = roll.total;
    let success = total >= i16::from(check.dc);
    let selected_roll = roll
        .dice
        .iter()
        .find(|die| die.kept)
        .map_or(0, |die| die.value);
    let events = vec![
        roll_event,
        GameEvent::AbilityCheckRolled {
            ability: check.ability,
            dc: check.dc,
            roll: selected_roll,
            modifier: i8::try_from(modifier).unwrap_or_default(),
            total,
            success,
            dice: Some(Box::new(roll)),
        },
    ];
    let target = if success {
        check
            .success_target
            .clone()
            .or_else(|| choice.target.clone())
    } else {
        check
            .failure_target
            .clone()
            .or_else(|| choice.target.clone())
    };
    Ok((events, target))
}

pub(super) fn travel_check_modes<'a>(
    state: &GameState,
    check: &'a crate::AbilityCheckDefinition,
    catalog: &'a RulesetCatalog,
) -> impl Iterator<Item = crate::RollMode> + 'a {
    let pace = state
        .world
        .as_ref()
        .and_then(|world| world.journey.as_ref())
        .map(|journey| journey.pace);
    catalog
        .travel_pace
        .iter()
        .flat_map(|rules| &rules.check_modifiers)
        .filter(move |modifier| {
            pace == Some(modifier.pace)
                && check.ability == modifier.ability
                && check
                    .skill
                    .as_ref()
                    .is_some_and(|skill| modifier.skills.contains(skill))
        })
        .map(|modifier| modifier.mode)
}

pub(super) fn travel_passive_modifier(
    state: &GameState,
    check: &crate::AbilityCheckDefinition,
    catalog: &RulesetCatalog,
) -> i16 {
    let Some(rules) = &catalog.travel_pace else {
        return 0;
    };
    if check.ability != Ability::Wisdom
        || check.skill.as_ref() != Some(&rules.perception_skill)
        || !check.tags.contains(&crate::AbilityCheckTag::Passive)
        || state
            .world
            .as_ref()
            .and_then(|world| world.journey.as_ref())
            .is_none_or(|journey| journey.pace != crate::TravelPace::Fast)
    {
        return 0;
    }
    let ignores_penalty = state.character.as_ref().is_some_and(|character| {
        catalog
            .features
            .iter()
            .filter(|feature| character.features.contains(&feature.id))
            .flat_map(|feature| &feature.effects)
            .any(|effect| matches!(effect, crate::AtomicEffect::IgnoreFastTravelPassivePenalty))
    });
    if ignores_penalty {
        0
    } else {
        -i16::from(rules.fast_passive_penalty)
    }
}

pub(super) fn roll_scene_check(
    request: DiceRollRequest,
    rng: &mut ChaCha8Rng,
    foresight: Option<(usize, u8)>,
) -> Result<(DiceRoll, GameEvent), String> {
    if let Some((index, value)) = foresight {
        let mut request = request;
        request.mode = crate::RollMode::Normal;
        request.d20_floor = None;
        let total = i16::from(value).saturating_add(request.modifier);
        let mut roll = DiceRoll {
            request,
            dice: vec![crate::RolledDie {
                sides: 20,
                value,
                kept: true,
            }],
            total,
        };
        append_foresight_scene_bonus(&mut roll, rng)
            .ok_or_else(|| "the ability check bonus could not be rolled".to_owned())?;
        Ok((roll, GameEvent::ForesightRollUsed { index, value }))
    } else {
        let roll = roll_dice(rng, &request)
            .ok_or_else(|| "that ability check could not be rolled".to_owned())?;
        let event = GameEvent::DiceRolled {
            roll: Box::new(roll.clone()),
        };
        Ok((roll, event))
    }
}

pub(super) fn resolve_passive_scene_check(
    check: &crate::AbilityCheckDefinition,
    choice: &SceneChoiceSelection,
    modifier: i16,
    mode: crate::RollMode,
) -> Result<(Vec<GameEvent>, Option<crate::ContentId>), String> {
    let adjustment = match mode {
        crate::RollMode::Advantage => 5,
        crate::RollMode::Disadvantage => -5,
        crate::RollMode::Normal => 0,
    };
    let modifier = modifier.saturating_add(adjustment);
    let total = 10_i16.saturating_add(modifier);
    let result = crate::CheckResult {
        ability: check.ability,
        dc: check.dc,
        roll: 10,
        modifier: i8::try_from(modifier)
            .map_err(|_| "the passive check modifier is out of range".to_owned())?,
        total,
        success: total >= i16::from(check.dc),
        dice: None,
    };
    let target = if result.success {
        &check.success_target
    } else {
        &check.failure_target
    };
    Ok((
        vec![GameEvent::PassiveAbilityCheckResolved(result)],
        target.clone().or_else(|| choice.target.clone()),
    ))
}

pub(super) fn resolve_scene_choice_check(
    state: &GameState,
    choice: &SceneChoiceSelection,
    check: &crate::AbilityCheckDefinition,
    ruleset: &RulesetCatalog,
    regions: &crate::RegionRules,
    rng: &mut ChaCha8Rng,
    foresight: Option<(usize, u8)>,
) -> Result<(Vec<GameEvent>, Option<ContentId>), String> {
    if check.stealth.is_some() && check.tags.contains(&crate::AbilityCheckTag::Passive) {
        return Err("a stealth opening cannot use a passive approach".to_owned());
    }
    let Some(stealth) = &check.stealth else {
        return resolve_scene_ability_check(state, choice, check, ruleset, regions, rng, foresight);
    };
    let (Some(undetected), Some(detected)) = (&check.success_target, &check.failure_target) else {
        return Err("a stealth opening needs all three destination scenes".to_owned());
    };
    if !(1..=30).contains(&check.dc)
        || undetected == detected
        || stealth.partial_target == *undetected
        || stealth.partial_target == *detected
    {
        return Err(
            "a stealth opening needs a valid detection score and distinct destinations".to_owned(),
        );
    }
    let mut ordinary = check.clone();
    ordinary.stealth = None;
    let (mut events, _) =
        resolve_scene_ability_check(state, choice, &ordinary, ruleset, regions, rng, foresight)?;
    let [
        GameEvent::DiceRolled { .. } | GameEvent::ForesightRollUsed { .. },
        GameEvent::AbilityCheckRolled {
            dice: Some(approach),
            ..
        },
    ] = events.as_slice()
    else {
        return Err("the stealth approach could not be resolved".to_owned());
    };
    // A passive score of 10 + modifier becomes an active d20 detection roll.
    let detection_request = DiceRollRequest {
        label: "Stealth detection".to_owned(),
        dice: vec![crate::DiceGroup {
            count: 1,
            sides: 20,
        }],
        modifier: i16::from(check.dc) - 10,
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    let detection = roll_dice(rng, &detection_request)
        .ok_or_else(|| "the stealth detection could not be resolved".to_owned())?;
    let approach_total = approach.total;
    let detection_total = detection.total;
    let outcome = crate::StealthOpeningOutcome::from_totals(approach_total, detection_total);
    let target = match outcome {
        crate::StealthOpeningOutcome::Undetected => undetected.clone(),
        crate::StealthOpeningOutcome::Partial => stealth.partial_target.clone(),
        crate::StealthOpeningOutcome::Detected => detected.clone(),
    };
    let GameEvent::AbilityCheckRolled { dc, success, .. } = &mut events[1] else {
        unreachable!("the approach check was verified above");
    };
    *dc = u8::try_from(detection_total).unwrap_or(0);
    *success = outcome != crate::StealthOpeningOutcome::Detected;
    events.insert(
        1,
        GameEvent::DiceRolled {
            roll: Box::new(detection),
        },
    );
    events.push(GameEvent::StealthOpeningResolved {
        approach_total,
        detection_total,
        outcome,
    });
    Ok((events, Some(target)))
}

pub(super) fn investigate_secret(
    state: &GameState,
    rules: &RuntimeRules<'_>,
    source: &ContentId,
    foresight_index: Option<usize>,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let source = match rules
        .social
        .secrets
        .available(state, &rules.social.relationships, source)
    {
        Ok(source) => source,
        Err(reason) => return rejected_command(reason),
    };
    let foresight = if let Some(index) = foresight_index {
        if foresight_pool_size(state, rules.ruleset).is_none()
            || source
                .check
                .as_ref()
                .is_none_or(|check| check.tags.contains(&crate::AbilityCheckTag::Passive))
        {
            return rejected_command("Foresight is unavailable for this investigation".into());
        }
        let Some(value) = state
            .foresight_rolls
            .get(index)
            .copied()
            .filter(|value| (1..=20).contains(value))
        else {
            return rejected_command("that Foresight roll is unavailable".into());
        };
        Some((index, value))
    } else {
        None
    };
    let mut candidate = rng.clone();
    let (roll, success) = if let Some(check) = &source.check {
        let choice = SceneChoiceSelection {
            choice_id: source.id.to_string(),
            hidden: false,
            disabled: false,
            condition: None,
            combat: None,
            target: None,
            effects: Vec::new(),
            check: None,
        };
        let (events, _) = match resolve_scene_ability_check(
            state,
            &choice,
            check,
            rules.ruleset,
            &rules.social.regions,
            &mut candidate,
            foresight,
        ) {
            Ok(result) => result,
            Err(reason) => return rejected_command(reason),
        };
        match events.as_slice() {
            [GameEvent::PassiveAbilityCheckResolved(result)] => (None, result.success),
            [
                GameEvent::DiceRolled { .. } | GameEvent::ForesightRollUsed { .. },
                GameEvent::AbilityCheckRolled {
                    dice: Some(roll),
                    success,
                    ..
                },
            ] => (Some((**roll).clone()), *success),
            _ => return rejected_command("the investigation check could not be resolved".into()),
        }
    } else {
        (None, true)
    };
    *rng = candidate;
    vec![GameEvent::Secret(Box::new(crate::SecretRules::event(
        source,
        roll,
        foresight_index,
        success,
    )))]
}

pub(super) fn scene_check_advantage(
    state: &GameState,
    check: &crate::AbilityCheckDefinition,
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    if condition_check_advantage(state, ruleset_catalog, check.ability) {
        return true;
    }
    let condition_advantage = ruleset_catalog
        .condition_skill_check_advantages
        .iter()
        .any(|rule| {
            rule.ability == check.ability
                && check.skill.as_ref() == Some(&rule.skill)
                && active_timeline_conditions(state).iter().any(|active| {
                    active.target == CombatTarget::Player
                        && active.rounds_remaining > 0
                        && active.condition == rule.condition
                })
        });
    if condition_advantage {
        return true;
    }
    if check.tags.is_empty() {
        return false;
    }
    state.character.as_ref().is_some_and(|character| {
        ruleset_catalog
            .features
            .iter()
            .filter(|feature| character.features.contains(&feature.id))
            .flat_map(|feature| &feature.effects)
            .any(|effect| match effect {
                crate::AtomicEffect::GrantAbilityCheckAdvantage { ability, tags } => {
                    *ability == check.ability && tags.iter().any(|tag| check.tags.contains(tag))
                }
                crate::AtomicEffect::GrantSkillCheckAdvantage {
                    ability,
                    skills,
                    tags,
                } => {
                    ability.is_none_or(|required| required == check.ability)
                        && check
                            .skill
                            .as_ref()
                            .is_some_and(|skill| skills.contains(skill))
                        && tags.iter().any(|tag| check.tags.contains(tag))
                }
                _ => false,
            })
    })
}

pub(super) fn scene_check_feature_modifier(
    state: &GameState,
    check: &crate::AbilityCheckDefinition,
    derived: Option<&crate::DerivedCharacter>,
    ruleset_catalog: &RulesetCatalog,
) -> Result<i16, String> {
    let Some(character) = state.character.as_ref() else {
        return Ok(0);
    };
    let proficient_skill = check
        .skill
        .as_ref()
        .filter(|skill| has_skill_proficiency(state, skill));
    let mut modifier = 0_i16;
    for effect in ruleset_catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
    {
        match effect {
            crate::AtomicEffect::AddPassiveSkillBonus {
                ability,
                skill,
                bonus,
            } if check.tags.contains(&crate::AbilityCheckTag::Passive)
                && *ability == check.ability
                && check.skill.as_ref() == Some(skill) =>
            {
                modifier = modifier.saturating_add(*bonus);
            }
            crate::AtomicEffect::AddAbilityModifierToProficientSkillCheck {
                skill: configured_skill,
                ability,
            } if proficient_skill.is_some_and(|skill| configured_skill == skill) => {
                modifier = modifier
                    .saturating_add(configured_ability_modifier(derived, *ability)?.unwrap_or(0));
            }
            crate::AtomicEffect::AddProficiencyBonusToAbilityCheck { ability, tags }
                if *ability == check.ability && tags.iter().any(|tag| check.tags.contains(tag)) =>
            {
                modifier = modifier.saturating_add(scene_check_proficiency_bonus(state, derived)?);
            }
            _ => {}
        }
    }
    Ok(modifier)
}

pub(super) fn intimidation_check_request(
    state: &GameState,
    ruleset: &RulesetCatalog,
) -> Result<(DiceRollRequest, u8), String> {
    let combat = state
        .combat
        .as_ref()
        .filter(|combat| combat.can_intimidate())
        .ok_or_else(|| "intimidation is unavailable".to_owned())?;
    let rule = combat
        .morale_definition()
        .and_then(|morale| morale.intimidation.as_ref())
        .ok_or_else(|| "the encounter has no intimidation rule".to_owned())?;
    if rule
        .skill
        .as_ref()
        .is_some_and(|skill| !ruleset.skills.iter().any(|entry| entry.id == *skill))
    {
        return Err("the intimidation skill is unavailable".to_owned());
    }
    let check = crate::AbilityCheckDefinition {
        ability: rule.ability,
        skill: rule.skill.clone(),
        tags: vec![crate::AbilityCheckTag::Intimidation],
        dc: rule.dc,
        stealth: None,
        mode: crate::RollMode::Normal,
        modifier: 0,
        success_target: None,
        failure_target: None,
    };
    let derived = derive_current_character(state, ruleset)?;
    let base = configured_ability_modifier(derived.as_ref(), check.ability)?.unwrap_or_else(|| {
        state.player_character.as_ref().map_or(0, |character| {
            i16::from(ability_modifier(character.abilities.get(check.ability)))
        })
    });
    let skill = scene_check_skill_modifier(state, derived.as_ref(), ruleset, check.skill.as_ref())?;
    let feature = scene_check_feature_modifier(state, &check, derived.as_ref(), ruleset)?;
    let exhaustion = exhaustion_effects_for_target(state, ruleset, CombatTarget::Player);
    let modifier = apply_exhaustion_d20_penalty(
        base.saturating_add(skill).saturating_add(feature),
        exhaustion,
    )?;
    let advantage = scene_check_advantage(state, &check, ruleset);
    let disadvantage = player_check_disadvantage(state, ruleset, &check, exhaustion);
    let mode = match (advantage, disadvantage) {
        (true, false) => crate::RollMode::Advantage,
        (false, true) => crate::RollMode::Disadvantage,
        _ => crate::RollMode::Normal,
    };
    Ok((
        DiceRollRequest {
            label: "Combat intimidation".to_owned(),
            dice: vec![DiceGroup {
                count: 1,
                sides: 20,
            }],
            modifier,
            mode,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: proficient_ability_check_d20_floor(
                state,
                ruleset,
                check.ability,
                check.skill.as_ref(),
            ),
        },
        rule.dc,
    ))
}
