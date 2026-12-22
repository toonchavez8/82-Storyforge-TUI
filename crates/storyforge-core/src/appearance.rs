use crate::{
    CombatCondition, CombatTarget, ConditionTag, ContentId, DiceGroup, DiceRollRequest, GameEvent,
    GameState, RollMode, RulesetCatalog,
};
use rand_chacha::ChaCha8Rng;

fn conditions(state: &GameState) -> &[CombatCondition] {
    if let Some(combat) = state
        .combat
        .as_ref()
        .filter(|combat| combat.outcome.is_none())
    {
        &combat.conditions
    } else {
        state
            .world
            .as_ref()
            .map_or(&[], |world| world.timed_conditions.as_slice())
    }
}

fn describes_appearance(active: &CombatCondition, catalog: &RulesetCatalog) -> bool {
    active.target == CombatTarget::Player
        && active.rounds_remaining > 0
        && active.source_spell.is_some()
        && catalog.conditions.iter().any(|definition| {
            definition.id == active.condition
                && definition
                    .tags
                    .contains(&ConditionTag::DescribableAppearance)
        })
}

impl GameState {
    /// Returns active spell conditions whose appearance the player can describe.
    #[must_use]
    pub fn appearance_conditions(
        &self,
        catalog: &RulesetCatalog,
    ) -> Vec<(ContentId, Option<String>)> {
        conditions(self)
            .iter()
            .filter(|active| describes_appearance(active, catalog))
            .map(|active| {
                (
                    active.condition.clone(),
                    active.appearance_description.clone(),
                )
            })
            .collect()
    }
}

pub(crate) fn describe(
    state: &GameState,
    catalog: &RulesetCatalog,
    condition: &ContentId,
    description: &str,
) -> Result<GameEvent, String> {
    if state
        .player_character
        .as_ref()
        .is_none_or(|player| player.hp <= 0)
    {
        return Err("a conscious character is required".to_owned());
    }
    if !conditions(state)
        .iter()
        .any(|active| &active.condition == condition && describes_appearance(active, catalog))
    {
        return Err("the selected appearance condition is not active".to_owned());
    }
    if description.trim() != description
        || description.is_empty()
        || description.chars().count() > 160
        || description.chars().any(char::is_control)
    {
        return Err("appearance must contain 1 to 160 visible characters".to_owned());
    }
    if conditions(state).iter().any(|active| {
        &active.condition == condition
            && active.target == CombatTarget::Player
            && active.appearance_description.as_deref() == Some(description)
    }) {
        return Err("the appearance is already described this way".to_owned());
    }
    Ok(GameEvent::ConditionAppearanceDescribed {
        condition: condition.clone(),
        description: description.to_owned(),
    })
}

pub(crate) fn apply(
    state: &mut GameState,
    catalog: &RulesetCatalog,
    condition: &ContentId,
    description: &str,
) {
    if describe(state, catalog, condition, description).is_err() {
        return;
    }
    let active = if let Some(combat) = state
        .combat
        .as_mut()
        .filter(|combat| combat.outcome.is_none())
    {
        &mut combat.conditions
    } else if let Some(world) = state.world.as_mut() {
        &mut world.timed_conditions
    } else {
        return;
    };
    if let Some(active) = active
        .iter_mut()
        .find(|active| active.target == CombatTarget::Player && &active.condition == condition)
    {
        active.appearance_description = Some(description.to_owned());
    }
}

/// Resolve an authored observer's action against a described, drastic disguise.
/// The scene choice explicitly identifies the change as drastic.
pub(crate) fn inspect_disguise(
    state: &GameState,
    catalog: &RulesetCatalog,
    condition: &ContentId,
    observer: &ContentId,
    name: &str,
    modifier: i16,
    rng: &mut ChaCha8Rng,
) -> Result<GameEvent, String> {
    if state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.outcome.is_none())
        || state
            .player_character
            .as_ref()
            .is_none_or(|player| player.hp <= 0)
        || name.trim() != name
        || name.is_empty()
        || name.chars().count() > 80
        || name.chars().any(char::is_control)
    {
        return Err("a conscious player and a named scene observer are required".into());
    }
    let active = conditions(state)
        .iter()
        .find(|active| {
            &active.condition == condition
                && describes_appearance(active, catalog)
                && active.appearance_description.is_some()
                && catalog.conditions.iter().any(|definition| {
                    definition.id == *condition
                        && definition.tags.contains(&ConditionTag::InspectableDisguise)
                })
        })
        .ok_or_else(|| "there is no described, inspectable disguise".to_owned())?;
    // Older active disguises did not capture a DC. The caster is the player,
    // so their current spell DC is the compatible fallback for those saves.
    let dc = active
        .save_dc
        .map_or_else(|| crate::engine::spell_save_dc(state, catalog), Ok)?;
    let request = DiceRollRequest {
        label: format!("{name} Investigation"),
        dice: vec![DiceGroup {
            count: 1,
            sides: 20,
        }],
        modifier,
        mode: RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    let roll = crate::roll_dice(rng, &request)
        .ok_or_else(|| "the observer's Investigation could not be rolled".to_owned())?;
    let recognized = roll.total >= i16::from(dc);
    Ok(GameEvent::DisguiseInspected {
        condition: condition.clone(),
        observer: observer.clone(),
        name: name.to_owned(),
        dc,
        roll: Box::new(roll),
        recognized,
    })
}

pub(crate) fn valid_disguise_inspection(
    state: &GameState,
    catalog: &RulesetCatalog,
    event: &GameEvent,
) -> bool {
    let GameEvent::DisguiseInspected {
        condition,
        observer,
        name,
        roll,
        ..
    } = event
    else {
        return false;
    };
    inspect_disguise(
        state,
        catalog,
        condition,
        observer,
        name,
        roll.request.modifier,
        &mut crate::engine::rng_from_state(state),
    )
    .is_ok_and(|expected| expected == *event)
}
