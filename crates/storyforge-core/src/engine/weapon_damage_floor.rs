//! Apply feature minimums to weapon damage without changing the recorded roll.

use super::{GameState, RulesetCatalog, active_character_features};

/// Find the minimum for a qualifying two-handed melee attack in this slot.
pub(super) fn weapon_damage_floor(
    state: &GameState,
    catalog: &RulesetCatalog,
    slot: crate::EquipmentSlot,
    two_handed_grip: bool,
) -> Option<u8> {
    let item = state
        .equipment
        .equipped_in(slot)
        .and_then(|id| state.inventory.unique_items().get(&id))
        .and_then(|instance| {
            catalog
                .items
                .iter()
                .find(|item| item.id == instance.definition_id)
        })?;
    let profile = item.weapon_profile.as_ref()?;
    if !(profile.two_handed || (two_handed_grip && profile.versatile_damage_dice.is_some()))
        || profile.normal_range_feet.is_some()
    {
        return None;
    }
    active_character_features(state, catalog)
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::MinimumWeaponDamageDieWhileEquipped { item_tag, minimum }
                if item.tags.contains(item_tag) =>
            {
                Some(*minimum)
            }
            _ => None,
        })
        .max()
}

/// Preserve the raw dice for replay and apply the minimum to each kept die.
pub(super) fn apply_weapon_damage_floor(roll: &crate::DiceRoll, minimum: Option<u8>) -> i16 {
    let Some(minimum) = minimum else {
        return roll.total;
    };
    roll.dice
        .iter()
        .filter(|die| die.kept)
        .fold(roll.total, |total, die| {
            let adjustment = minimum.min(die.sides).saturating_sub(die.value);
            total.saturating_add(i16::from(adjustment))
        })
}

/// Apply the same floor when replacing a rerolled weapon die.
pub(super) fn weapon_damage_face(value: u8, sides: u8, minimum: Option<u8>) -> i16 {
    i16::from(value.max(minimum.unwrap_or(0).min(sides)))
}

#[cfg(test)]
mod tests {
    use super::apply_weapon_damage_floor;
    use crate::{DiceGroup, DiceRoll, DiceRollRequest, RollMode, RolledDie};

    #[test]
    fn minimum_applies_to_each_weapon_die_without_changing_the_roll() {
        let roll = DiceRoll {
            request: DiceRollRequest {
                label: "weapon damage".into(),
                dice: vec![DiceGroup { count: 4, sides: 6 }],
                modifier: 2,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            dice: [1, 2, 3, 6]
                .into_iter()
                .map(|value| RolledDie {
                    sides: 6,
                    value,
                    kept: true,
                })
                .collect(),
            total: 14,
        };
        assert_eq!(apply_weapon_damage_floor(&roll, None), 14);
        assert_eq!(apply_weapon_damage_floor(&roll, Some(3)), 17);
        assert_eq!(roll.dice[0].value, 1);
    }
}
