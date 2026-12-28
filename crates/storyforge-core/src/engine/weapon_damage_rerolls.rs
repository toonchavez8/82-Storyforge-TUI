//! Great Weapon Fighting damage rerolls and their replay validation.

use super::{
    ChaCha8Rng, DiceGroup, DiceRollRequest, GameEvent, GameState, RulesetCatalog,
    active_character_features, apply_weapon_damage_floor, roll_dice, weapon_damage_face,
};

/// Recorded event positions and rule choices needed to verify rerolled damage.
#[derive(Clone, Copy)]
pub(super) struct WeaponDamageReplayContext<'a> {
    pub(super) state: &'a GameState,
    pub(super) events: &'a [GameEvent],
    pub(super) damage_index: usize,
    pub(super) damage_event_index: usize,
    pub(super) reroll_threshold: Option<u8>,
    pub(super) minimum: Option<u8>,
    pub(super) selected_rerolls: Option<&'a [u64; 4]>,
    pub(super) damage_die_offset: usize,
}

pub(super) fn replayed_weapon_damage_total(
    context: &WeaponDamageReplayContext<'_>,
    damage_roll: &crate::DiceRoll,
) -> Option<i16> {
    let WeaponDamageReplayContext {
        state,
        events,
        damage_index,
        damage_event_index,
        reroll_threshold,
        minimum,
        selected_rerolls,
        damage_die_offset,
    } = *context;
    let mut expected_total = apply_weapon_damage_floor(damage_roll, minimum);
    let mut event_index = damage_index + 1;
    for (die_index, die) in damage_roll.dice.iter().enumerate() {
        let eligible = die.kept && reroll_threshold.is_some_and(|threshold| die.value <= threshold);
        let selected = selected_rerolls.map_or(eligible, |mask| {
            selected_damage_die(mask, damage_die_offset.saturating_add(die_index))
        });
        if selected && !eligible {
            return None;
        }
        if !selected {
            continue;
        }
        let request = weapon_damage_reroll_request(die.sides);
        if event_index >= damage_event_index
            || !super::weapon_attacks::replayed_dice_roll_matches(
                state,
                events,
                event_index,
                damage_event_index,
                &request,
            )
        {
            return None;
        }
        let Some(GameEvent::DiceRolled { roll }) = events.get(event_index) else {
            return None;
        };
        expected_total = expected_total
            .saturating_sub(weapon_damage_face(die.value, die.sides, minimum))
            .saturating_add(weapon_damage_face(roll.dice[0].value, die.sides, minimum));
        event_index += 1;
    }
    (event_index == damage_event_index).then_some(expected_total)
}

pub(super) fn selected_damage_die(mask: &[u64; 4], index: usize) -> bool {
    let Some(word) = mask.get(index / 64) else {
        return false;
    };
    word & (1_u64 << (index % 64)) != 0
}

pub(super) fn weapon_damage_reroll_request(sides: u8) -> DiceRollRequest {
    DiceRollRequest {
        label: "Weapon damage reroll".to_owned(),
        dice: vec![DiceGroup { count: 1, sides }],
        modifier: 0,
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    }
}

pub(super) fn roll_weapon_damage(
    rng: &mut ChaCha8Rng,
    request: &DiceRollRequest,
    threshold: Option<u8>,
    minimum: Option<u8>,
) -> Option<(crate::DiceRoll, Vec<crate::DiceRoll>, i16)> {
    let damage = roll_dice(rng, request)?;
    let mut total = apply_weapon_damage_floor(&damage, minimum);
    let mut rerolls = Vec::new();
    for die in damage
        .dice
        .iter()
        .filter(|die| die.kept && threshold.is_some_and(|maximum| die.value <= maximum))
    {
        let reroll = roll_dice(rng, &weapon_damage_reroll_request(die.sides))?;
        total = total
            .saturating_sub(weapon_damage_face(die.value, die.sides, minimum))
            .saturating_add(weapon_damage_face(reroll.dice[0].value, die.sides, minimum));
        rerolls.push(reroll);
    }
    Some((damage, rerolls, total))
}

pub(super) fn roll_weapon_damage_selected(
    rng: &mut ChaCha8Rng,
    request: &DiceRollRequest,
    threshold: u8,
    minimum: Option<u8>,
    selected: &mut [u64; 4],
    damage_die_offset: usize,
) -> Option<(crate::DiceRoll, Vec<crate::DiceRoll>, i16)> {
    let damage = roll_dice(rng, request)?;
    let mut total = apply_weapon_damage_floor(&damage, minimum);
    let mut rerolls = Vec::new();
    for (die_index, die) in damage.dice.iter().enumerate() {
        let selection_index = damage_die_offset.checked_add(die_index)?;
        if !selected_damage_die(selected, selection_index) {
            continue;
        }
        if !die.kept || die.value > threshold {
            return None;
        }
        selected[selection_index / 64] &= !(1_u64 << (selection_index % 64));
        let reroll = roll_dice(rng, &weapon_damage_reroll_request(die.sides))?;
        total = total
            .saturating_sub(weapon_damage_face(die.value, die.sides, minimum))
            .saturating_add(weapon_damage_face(reroll.dice[0].value, die.sides, minimum));
        rerolls.push(reroll);
    }
    Some((damage, rerolls, total))
}

pub(super) fn weapon_damage_reroll_threshold(
    state: &GameState,
    catalog: &RulesetCatalog,
) -> Option<u8> {
    let item = state
        .equipment
        .equipped_in(crate::EquipmentSlot::Weapon)
        .and_then(|id| state.inventory.unique_items().get(&id))
        .and_then(|instance| {
            catalog
                .items
                .iter()
                .find(|item| item.id == instance.definition_id)
        })?;
    active_character_features(state, catalog)
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::RerollLowWeaponDamageDiceWhileEquipped { item_tag, maximum }
                if item.tags.contains(item_tag) =>
            {
                Some(*maximum)
            }
            _ => None,
        })
        .max()
}
