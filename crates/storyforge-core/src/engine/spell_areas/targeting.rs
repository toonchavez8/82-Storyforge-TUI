//! Selects area targets and derives radii from player casting features.

use super::super::{
    AreaTargetApplication, CombatTarget, DiceRoll, GameState, RulesetCatalog,
    SpellEffectApplication, player_spell_targets,
};
pub(in crate::engine) fn area_affected_targets_for_spell(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    spell_id: &crate::ContentId,
    center: CombatTarget,
    radius_feet: u16,
    center_feet_from_player: Option<u16>,
    use_player_casting_features: bool,
) -> Result<Vec<CombatTarget>, String> {
    let targets = ruleset_catalog
        .spells
        .iter()
        .find(|spell| &spell.id == spell_id)
        .map(|spell| {
            if use_player_casting_features {
                player_spell_targets(state, ruleset_catalog, spell).ok_or_else(|| {
                    "the spell's extended range exceeds the supported distance".to_owned()
                })
            } else {
                Ok(spell.casting.targets)
            }
        })
        .transpose()?;
    let point_range = match targets {
        Some(crate::SpellTargets::PointWithin { feet }) => Some(feet),
        _ => None,
    };
    let Some(range) = point_range else {
        return area_affected_targets(state, center, radius_feet, center_feet_from_player);
    };
    let point = center_feet_from_player.unwrap_or(0);
    if center != CombatTarget::Player || point > range || !point.is_multiple_of(5) {
        return Err(format!(
            "the area center must be a 5-foot point within {range} feet"
        ));
    }
    let combat = state
        .combat
        .as_ref()
        .filter(|combat| combat.outcome.is_none())
        .ok_or_else(|| "area spells require an active duel".to_owned())?;
    let point = i32::from(point);
    let mut targets = Vec::new();
    let candidates = std::iter::once(CombatTarget::Player)
        .chain(std::iter::once(CombatTarget::Enemy))
        .chain(
            combat
                .setup
                .additional_opponents
                .iter()
                .map(|opponent| CombatTarget::AdditionalOpponent(opponent.id)),
        );
    for target in candidates {
        if combat
            .combatant_position_feet(target)
            .is_some_and(|position| position.abs_diff(point) <= u32::from(radius_feet))
        {
            targets.push(target);
        }
    }
    Ok(targets)
}

pub(in crate::engine) fn area_affected_targets(
    state: &GameState,
    center: CombatTarget,
    radius_feet: u16,
    center_feet_from_player: Option<u16>,
) -> Result<Vec<CombatTarget>, String> {
    let combat = state
        .combat
        .as_ref()
        .filter(|combat| combat.outcome.is_none())
        .ok_or_else(|| "area spells require an active duel".to_owned())?;
    let opponent = combat
        .setup
        .opponent
        .ok_or_else(|| "area spells require a modeled duel opponent".to_owned())?;
    if let Some(center_feet) = center_feet_from_player {
        if center_feet == 0 || center_feet >= opponent.distance_feet || center_feet % 5 != 0 {
            return Err(
                "an empty area center must be a 5-foot point between the combatants".to_owned(),
            );
        }
        let point = i32::from(center_feet);
        let candidates = std::iter::once(CombatTarget::Player)
            .chain(std::iter::once(CombatTarget::Enemy))
            .chain(
                combat
                    .setup
                    .additional_opponents
                    .iter()
                    .map(|opponent| CombatTarget::AdditionalOpponent(opponent.id)),
            );
        let targets = candidates
            .filter(|target| {
                combat
                    .combatant_position_feet(*target)
                    .is_some_and(|position| position.abs_diff(point) <= u32::from(radius_feet))
            })
            .collect();
        Ok(targets)
    } else {
        let center_position = combat
            .combatant_position_feet(center)
            .ok_or_else(|| "the selected area center has no encounter position".to_owned())?;
        let mut targets = vec![center];
        for target in std::iter::once(CombatTarget::Player)
            .chain(std::iter::once(CombatTarget::Enemy))
            .chain(
                combat
                    .setup
                    .additional_opponents
                    .iter()
                    .map(|opponent| CombatTarget::AdditionalOpponent(opponent.id)),
            )
        {
            if target != center
                && combat
                    .combatant_position_feet(target)
                    .is_some_and(|position| {
                        position.abs_diff(center_position) <= u32::from(radius_feet)
                    })
            {
                targets.push(target);
            }
        }
        Ok(targets)
    }
}

#[cfg(test)]
pub(in crate::engine) fn spell_area_radius_for_cast(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    spell_id: &crate::ContentId,
    base_radius_feet: u16,
) -> Result<u16, String> {
    spell_area_radius_for_cast_with_features(
        state,
        ruleset_catalog,
        spell_id,
        base_radius_feet,
        true,
    )
}

pub(in crate::engine) fn spell_area_radius_for_cast_with_features(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    spell_id: &crate::ContentId,
    base_radius_feet: u16,
    use_player_casting_features: bool,
) -> Result<u16, String> {
    if !use_player_casting_features {
        return Ok(base_radius_feet);
    }
    let spell = ruleset_catalog
        .spells
        .iter()
        .find(|spell| &spell.id == spell_id)
        .ok_or_else(|| format!("spell {spell_id} is missing from the active ruleset"))?;
    if !spell.school.eq_ignore_ascii_case("Charms") {
        return Ok(base_radius_feet);
    }
    let character = state.character.as_ref().ok_or_else(|| {
        "area spell casting requires an installed ruleset-aware character".to_owned()
    })?;
    let doubles_area = ruleset_catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .any(|effect| matches!(effect, crate::AtomicEffect::DoubleCharmAreaSize));
    if doubles_area {
        base_radius_feet
            .checked_mul(2)
            .ok_or_else(|| "doubled Charm area radius exceeds the supported range".to_owned())
    } else {
        Ok(base_radius_feet)
    }
}

pub(in crate::engine) fn area_target_damage_rolls(
    target: &AreaTargetApplication,
) -> Option<Vec<&DiceRoll>> {
    let [
        SpellEffectApplication::SavingThrow { effects, .. }
        | SpellEffectApplication::SavingThrowAutomaticallySucceeded { effects, .. },
    ] = target.effects.as_slice()
    else {
        return None;
    };
    let rolls: Vec<_> = effects
        .iter()
        .filter_map(|effect| match effect {
            SpellEffectApplication::Damage { roll, .. } => Some(roll),
            _ => None,
        })
        .collect();
    (!rolls.is_empty()).then_some(rolls)
}
