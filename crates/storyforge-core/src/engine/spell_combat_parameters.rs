//! Resolve concentration, damage, and spell attack parameters.

use super::{
    Ability, AtomicEffect, ChaCha8Rng, CombatTarget, DiceRoll, GameState, RulesetCatalog,
    SpellEffect, ability_modifier, apply_exhaustion_d20_penalty, armor_class_with_conditions,
    clear_sustaining_effects, concentration_save_rule, configured_ability_modifier,
    configured_derived_value, derive_current_character, duel_armor_class,
    duel_armor_class_with_cover, duel_cover, exhaustion_effects_for_target, proficiency_bonus,
    roll_attack_with_mode, set_target_hit_points, spellcasting_ability_modifier,
    validate_attack_roll,
};

pub(super) fn roll_concentration_save(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    damage: i32,
    remaining_hp: i32,
    rng: &mut ChaCha8Rng,
) -> Result<Option<Box<crate::ConcentrationSave>>, String> {
    let Some(rule) = concentration_save_rule(state, ruleset, target, damage, remaining_hp)? else {
        return Ok(None);
    };
    let title = ruleset
        .spells
        .iter()
        .find(|spell| spell.id == *rule.spell)
        .map_or(rule.spell.as_str(), |spell| spell.title.as_str());
    let roll = roll_attack_with_mode(
        rng,
        &format!("{title}: Constitution concentration save (DC {})", rule.dc),
        rule.modifier,
        rule.mode,
    )
    .ok_or_else(|| "the concentration saving throw could not be rolled".to_owned())?;
    let success = !rule.auto_failed && i32::from(roll.total) >= rule.dc;
    Ok(Some(Box::new(crate::ConcentrationSave {
        spell: rule.spell.clone(),
        roll,
        dc: rule.dc,
        success,
    })))
}

pub(super) fn apply_combat_damage(
    state: &mut GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    damage: i32,
    remaining_hp: i32,
    save: Option<&crate::ConcentrationSave>,
) -> Result<(), String> {
    match (
        save,
        concentration_save_rule(state, ruleset, target, damage, remaining_hp)?,
    ) {
        (Some(save), Some(rule)) => {
            validate_attack_roll(&save.roll, rule.modifier, rule.mode)?;
            let success = !rule.auto_failed && i32::from(save.roll.total) >= rule.dc;
            if save.spell != *rule.spell || save.dc != rule.dc || save.success != success {
                return Err("concentration save snapshot does not match the damage".to_owned());
            }
        }
        (None, None) => {}
        _ => return Err("damage has a missing or unexpected concentration save".to_owned()),
    }
    set_target_hit_points(state, target, remaining_hp)?;
    if target == CombatTarget::Player
        && (remaining_hp == 0 || save.is_some_and(|save| !save.success))
        && let Some(combat) = state.combat.as_mut()
    {
        clear_sustaining_effects(combat, ruleset);
    }
    Ok(())
}

pub(super) fn spell_attack_modifier(
    state: &GameState,
    ruleset: &RulesetCatalog,
) -> Result<i16, String> {
    let base_modifier = spellcasting_attack_modifier(state, ruleset)?;
    let feature_bonus = spell_attack_feature_bonus(state, ruleset)?;
    base_modifier
        .checked_add(feature_bonus)
        .ok_or_else(|| "spell attack modifier exceeds the supported range".to_owned())
}

pub(super) fn spell_attack_modifier_for_cast(
    state: &GameState,
    ruleset: &RulesetCatalog,
    override_modifier: Option<i16>,
    attacker: CombatTarget,
) -> Result<i16, String> {
    let modifier = override_modifier.map_or_else(|| spell_attack_modifier(state, ruleset), Ok)?;
    apply_exhaustion_d20_penalty(
        modifier,
        exhaustion_effects_for_target(state, ruleset, attacker),
    )
}

pub(super) fn spellcasting_attack_modifier(
    state: &GameState,
    ruleset: &RulesetCatalog,
) -> Result<i16, String> {
    let derived = derive_current_character(state, ruleset)?;
    if let Some(value) =
        configured_derived_value(derived.as_ref(), "core.derived.spell_attack_bonus")
    {
        return i16::try_from(value)
            .map_err(|_| "derived spell attack bonus exceeds the supported range".to_owned());
    }
    let casting_ability = spellcasting_ability_modifier(state, ruleset)?;
    let proficiency = if let Some(value) =
        configured_derived_value(derived.as_ref(), "core.derived.proficiency_bonus")
    {
        i16::try_from(value)
            .map_err(|_| "derived proficiency bonus exceeds the supported range".to_owned())?
    } else if let Some(character) = state.character.as_ref() {
        i16::from(proficiency_bonus(character.total_level()))
    } else if let Some(player) = state.player_character.as_ref() {
        i16::from(proficiency_bonus(player.level))
    } else {
        return Err("spell attack proficiency requires a character".to_owned());
    };
    casting_ability
        .checked_add(proficiency)
        .ok_or_else(|| "spell attack modifier exceeds the supported range".to_owned())
}

pub(super) fn spell_attack_feature_bonus(
    state: &GameState,
    ruleset: &RulesetCatalog,
) -> Result<i16, String> {
    let Some(character) = state.character.as_ref() else {
        return Ok(0);
    };
    let has_target_practice = ruleset.features.iter().any(|feature| {
        character.features.contains(&feature.id)
            && feature.effects.iter().any(|effect| {
                matches!(effect, crate::AtomicEffect::BonusHalfDexterityToSpellAttack)
            })
    });
    if !has_target_practice {
        return Ok(0);
    }
    let player = state
        .player_character
        .as_ref()
        .ok_or_else(|| "a player character is required for a spell attack".to_owned())?;
    let derived = derive_current_character(state, ruleset)?;
    let dexterity_modifier = configured_ability_modifier(derived.as_ref(), Ability::Dexterity)?
        .unwrap_or_else(|| i16::from(ability_modifier(player.abilities.get(Ability::Dexterity))));
    let dexterity_modifier = i32::from(dexterity_modifier);
    let per_effect =
        dexterity_modifier / 2 + i32::from(dexterity_modifier > 0 && dexterity_modifier % 2 != 0);
    let bonus = ruleset
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::BonusHalfDexterityToSpellAttack => Some(per_effect),
            _ => None,
        })
        .try_fold(0_i32, i32::checked_add)
        .ok_or_else(|| "spell attack feature bonus exceeds the supported range".to_owned())?;
    i16::try_from(bonus)
        .map_err(|_| "spell attack feature bonus exceeds the supported range".to_owned())
}

pub(super) fn spell_target_armor_class(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
) -> Result<u8, String> {
    match target {
        CombatTarget::Enemy => {
            let combat = state
                .combat
                .as_ref()
                .ok_or_else(|| "a spell attack requires an active duel opponent".to_owned())?;
            duel_armor_class(combat.setup.enemy_ac, combat, ruleset, CombatTarget::Enemy)
        }
        CombatTarget::AdditionalOpponent(id) => {
            let combat = state
                .combat
                .as_ref()
                .ok_or_else(|| "a spell attack requires an active duel opponent".to_owned())?;
            let opponent = combat
                .setup
                .additional_opponents
                .iter()
                .find(|opponent| opponent.id == id)
                .ok_or_else(|| "the selected opponent is not part of this encounter".to_owned())?;
            duel_armor_class(opponent.armor_class, combat, ruleset, target)
        }
        CombatTarget::Ally(_) => Err("spell attacks cannot target encounter allies".to_owned()),
        CombatTarget::Player => {
            let armor_class = player_base_armor_class(state, ruleset)?;
            if let Some(combat) = state.combat.as_ref() {
                duel_armor_class(armor_class, combat, ruleset, CombatTarget::Player)
            } else {
                armor_class_with_conditions(armor_class, &[], ruleset, CombatTarget::Player)
            }
        }
    }
}

pub(super) fn player_base_armor_class(
    state: &GameState,
    ruleset: &RulesetCatalog,
) -> Result<u8, String> {
    let player = state
        .player_character
        .as_ref()
        .ok_or_else(|| "a player character is required for a spell attack".to_owned())?;
    let derived = derive_current_character(state, ruleset)?;
    let dexterity_modifier = configured_ability_modifier(derived.as_ref(), Ability::Dexterity)?
        .unwrap_or_else(|| i16::from(ability_modifier(player.abilities.dexterity)));
    configured_derived_value(derived.as_ref(), "core.derived.armor_class")
        .unwrap_or_else(|| 10 + i32::from(dexterity_modifier))
        .try_into()
        .map_err(|_| "derived armor class exceeds the supported range".to_owned())
}

pub(super) fn ranged_spell_target_armor_class(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    player_cast: bool,
) -> Result<u8, String> {
    let reduces_cover = player_cast
        && target != CombatTarget::Player
        && state.character.as_ref().is_some_and(|character| {
            ruleset.features.iter().any(|feature| {
                character.features.contains(&feature.id)
                    && feature
                        .effects
                        .contains(&AtomicEffect::ReduceCoverForRangedSpellAttacks)
            })
        });
    if reduces_cover && let Some(combat) = state.combat.as_ref() {
        let base_armor_class = match target {
            CombatTarget::Enemy => combat.setup.enemy_ac,
            CombatTarget::AdditionalOpponent(id) => combat
                .setup
                .additional_opponents
                .iter()
                .find(|opponent| opponent.id == id)
                .map(|opponent| opponent.armor_class)
                .ok_or_else(|| "the selected opponent is not part of this encounter".to_owned())?,
            CombatTarget::Player | CombatTarget::Ally(_) => {
                return spell_target_armor_class(state, ruleset, target);
            }
        };
        let cover = match duel_cover(combat, target) {
            crate::Cover::Partial => crate::Cover::None,
            crate::Cover::ThreeQuarters => crate::Cover::Partial,
            cover => cover,
        };
        return duel_armor_class_with_cover(base_armor_class, combat, ruleset, target, cover);
    }
    spell_target_armor_class(state, ruleset, target)
}

pub(super) fn attack_hits(roll: &DiceRoll, target_ac: u8) -> bool {
    match roll.dice.iter().find(|die| die.kept).map(|die| die.value) {
        Some(1) => false,
        Some(20) => true,
        _ => roll.total >= i16::from(target_ac),
    }
}

pub(super) fn spell_attack_on_hit_effects(
    effects: &[SpellEffect],
    attack_roll: &DiceRoll,
) -> Vec<SpellEffect> {
    let critical_hit = attack_roll
        .dice
        .iter()
        .any(|die| die.kept && die.sides == 20 && die.value == 20);
    if !critical_hit {
        return effects.to_vec();
    }

    effects
        .iter()
        .map(|effect| match effect {
            SpellEffect::Damage {
                dice,
                damage_type,
                double_damage_to_magic_resistance,
            } => {
                let mut critical_dice = dice.clone();
                critical_dice.extend_from_slice(dice);
                SpellEffect::Damage {
                    dice: critical_dice,
                    damage_type: damage_type.clone(),
                    double_damage_to_magic_resistance: *double_damage_to_magic_resistance,
                }
            }
            SpellEffect::CastingAbilityDamage {
                dice,
                damage_type,
                ability_modifier_multiplier,
                double_damage_to_magic_resistance,
            } => {
                let mut critical_dice = dice.clone();
                critical_dice.extend_from_slice(dice);
                SpellEffect::CastingAbilityDamage {
                    dice: critical_dice,
                    damage_type: damage_type.clone(),
                    ability_modifier_multiplier: *ability_modifier_multiplier,
                    double_damage_to_magic_resistance: *double_damage_to_magic_resistance,
                }
            }
            _ => effect.clone(),
        })
        .collect()
}
