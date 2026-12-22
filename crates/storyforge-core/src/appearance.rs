use crate::{
    CombatCondition, CombatTarget, ConditionTag, ContentId, GameEvent, GameState, RulesetCatalog,
};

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
