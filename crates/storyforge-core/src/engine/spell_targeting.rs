//! Validate spell targets and casting requirements.

use super::{
    AtomicEffect, CombatTarget, GameState, MagicCommand, MagicRules, RulesetCatalog, SpellEffect,
    TargetedSpellCastRequest, active_condition_definitions, bonus_action_excludes_action,
    combat_conditions, magic_rules_for_state, spell_cast_resolution_from_magic_events,
    spell_effects_require_duel, validate_casting_components,
};

pub(super) fn validate_grounded_size_target(
    opponent: crate::DuelOpponent,
    feet: u16,
    maximum_size: crate::CreatureSize,
) -> Result<(), String> {
    if !opponent.visible {
        return Err("the opponent is not visible to this spell".to_owned());
    }
    if opponent.distance_feet > feet {
        return Err(format!(
            "the opponent is outside this spell's {feet}-foot range"
        ));
    }
    match opponent.on_ground {
        Some(true) => {}
        Some(false) => {
            return Err("the opponent is not occupying a space on the ground".to_owned());
        }
        None => {
            return Err(
                "the encounter does not define whether the opponent occupies a space on the ground"
                    .to_owned(),
            );
        }
    }
    match opponent.size {
        None => Err("the encounter does not define the opponent's size for this spell".to_owned()),
        Some(size) if size > maximum_size => Err(format!(
            "the opponent is larger than this spell's maximum target size ({maximum_size:?})"
        )),
        Some(_) => Ok(()),
    }
}

pub(super) fn validate_creature_size_target(
    opponent: crate::DuelOpponent,
    feet: u16,
    maximum_size: crate::CreatureSize,
) -> Result<(), String> {
    if !opponent.visible {
        return Err("the opponent is not visible to this spell".to_owned());
    }
    if opponent.distance_feet > feet {
        return Err(format!(
            "the opponent is outside this spell's {feet}-foot range"
        ));
    }
    match opponent.size {
        None => Err("the encounter does not define the opponent's size for this spell".to_owned()),
        Some(size) if size > maximum_size => Err(format!(
            "the opponent is larger than this spell's maximum target size ({maximum_size:?})"
        )),
        Some(_) => Ok(()),
    }
}

pub(super) fn shoe_targeting_error(opponent: crate::DuelOpponent, feet: u16) -> String {
    if !opponent.visible {
        return "the spell requires a visible shoe-wearing creature".to_owned();
    }
    if opponent.distance_feet > feet {
        return format!("the target must be within {feet} feet");
    }
    match opponent.wearing_shoes {
        Some(false) => "the target is not wearing shoes".to_owned(),
        None => "the encounter does not say whether the target is wearing shoes".to_owned(),
        Some(true) => "the opponent does not meet this spell's targeting requirements".to_owned(),
    }
}

pub(super) fn player_spell_targets(
    state: &GameState,
    ruleset: &RulesetCatalog,
    spell: &crate::SpellDefinition,
) -> Option<crate::SpellTargets> {
    let extends_range = spell.school.eq_ignore_ascii_case("healing")
        && state.character.as_ref().is_some_and(|character| {
            ruleset.features.iter().any(|feature| {
                character.features.contains(&feature.id)
                    && feature
                        .effects
                        .contains(&crate::AtomicEffect::ExtendHealingSpellRange)
            })
        });
    if extends_range {
        spell
            .casting
            .targets
            .extended_range(spell.casting.touch_range)
    } else {
        Some(spell.casting.targets)
    }
}

pub(super) fn spell_target_allows_opponent(
    state: &GameState,
    ruleset: &RulesetCatalog,
    spell: &crate::SpellDefinition,
    target: CombatTarget,
    opponent: Option<crate::DuelOpponent>,
    effective_spell_level: u8,
) -> bool {
    let Some(targets) = player_spell_targets(state, ruleset, spell) else {
        return false;
    };
    let meets_target_policy = targets.allows_opponent_at_level(opponent, effective_spell_level)
        || match (targets, opponent) {
            (crate::SpellTargets::VisibleBeingWithin { feet }, Some(opponent)) => {
                let caretaker_active = state.character.as_ref().is_some_and(|character| {
                    ruleset.features.iter().any(|feature| {
                        character.features.contains(&feature.id)
                            && feature
                                .effects
                                .contains(&crate::AtomicEffect::AllowHealingSpellsOnBeasts)
                    })
                });
                spell.school.eq_ignore_ascii_case("healing")
                    && caretaker_active
                    && opponent.kind == crate::DuelCreatureKind::Beast
                    && opponent.visible
                    && opponent.distance_feet <= feet
            }
            _ => false,
        };
    let caster_can_see_opponent = !targets.requires_visible_opponent()
        || (!active_condition_definitions(combat_conditions(state), ruleset, CombatTarget::Player)
            .any(|condition| condition.tags.contains(&crate::ConditionTag::Blinded))
            && !state.combat.as_ref().is_some_and(|combat| {
                combat.area_blocks_sight_between(CombatTarget::Player, target)
            }));
    let allowed_by_policy = meets_target_policy && caster_can_see_opponent;
    if !allowed_by_policy {
        return false;
    }
    if spell
        .effects
        .iter()
        .any(|effect| matches!(effect, SpellEffect::Stabilize))
    {
        return state.combat.as_ref().is_some_and(|combat| {
            let player_hp = state
                .player_character
                .as_ref()
                .map_or(0, |character| character.hp);
            combat.life_state(target, player_hp) == crate::CombatLifeState::Downed
        });
    }
    true
}

/// Checks whether the spell's declared target policy permits the player.
pub(super) fn spell_target_allows_player(
    state: &GameState,
    ruleset: &RulesetCatalog,
    spell: &crate::SpellDefinition,
) -> bool {
    let Some(targets) = player_spell_targets(state, ruleset, spell) else {
        return false;
    };
    targets.allows_player()
}

pub(super) fn validate_opponent_spell_target(
    state: &GameState,
    ruleset: &RulesetCatalog,
    spell: &crate::SpellDefinition,
    target: CombatTarget,
    effective_spell_level: u8,
    combat: Option<&crate::CombatState>,
) -> Result<(), String> {
    let Some(combat) = combat else {
        return Err("an opponent can only be targeted during an active duel".to_owned());
    };
    let opponent = match target {
        CombatTarget::Enemy => combat.setup.opponent,
        CombatTarget::AdditionalOpponent(id) => combat
            .setup
            .additional_opponents
            .iter()
            .find(|opponent| opponent.id == id)
            .map(|opponent| opponent.targeting),
        CombatTarget::Ally(_) => {
            return Err("this spell can only target a duel opponent".to_owned());
        }
        CombatTarget::Player => None,
    };
    if spell_target_allows_opponent(
        state,
        ruleset,
        spell,
        target,
        opponent,
        effective_spell_level,
    ) {
        return Ok(());
    }
    let targets = player_spell_targets(state, ruleset, spell)
        .ok_or_else(|| "the spell's extended range exceeds the supported distance".to_owned())?;
    if let (crate::SpellTargets::VisibleCreatureWearingShoesWithin { feet }, Some(opponent)) =
        (targets, opponent)
    {
        return Err(shoe_targeting_error(opponent, feet));
    }
    if let (
        crate::SpellTargets::VisibleGroundedOpponentAtMostSizeWithin { feet, maximum_size },
        Some(opponent),
    ) = (targets, opponent)
    {
        validate_grounded_size_target(opponent, feet, maximum_size)?;
    }
    if let (crate::SpellTargets::VisibleCreatureWithinSizeBySlot { feet, .. }, Some(opponent)) =
        (targets, opponent)
        && let Some(maximum_size) = targets.maximum_size_at_level(effective_spell_level)
    {
        validate_creature_size_target(opponent, feet, maximum_size)?;
    }
    if let (
        crate::SpellTargets::BeingOrBeastWithin {
            beasts_from_slot, ..
        },
        Some(opponent),
    ) = (targets, opponent)
        && opponent.kind == crate::DuelCreatureKind::Beast
        && effective_spell_level < beasts_from_slot
    {
        return Err(format!(
            "a beast can only be targeted by this spell at slot level {beasts_from_slot} or higher"
        ));
    }
    Err("the opponent does not meet this spell's targeting requirements".to_owned())
}

pub(super) fn validate_additional_spell_targets(
    state: &GameState,
    ruleset: &RulesetCatalog,
    spell: &crate::SpellDefinition,
    resolution: &crate::SpellCastResolution,
    primary_target: CombatTarget,
    additional_targets: &[CombatTarget],
) -> Result<(), String> {
    if additional_targets.is_empty() {
        return Ok(());
    }
    if spell.casting.additional_targets_per_slot_above_base == 0 {
        return Err("this spell does not grant additional targets when upcast".to_owned());
    }
    if resolution.effects.is_empty()
        || resolution
            .effects
            .iter()
            .any(|effect| !matches!(effect, SpellEffect::ApplyCondition { .. }))
    {
        return Err(
            "additional-target casting currently supports condition effects only".to_owned(),
        );
    }

    let slot_level = resolution.slot_level.unwrap_or(spell.level);
    let maximum_targets = spell
        .casting
        .maximum_targets_at_slot_level(spell.level, slot_level);
    let selected_target_count = additional_targets.len().saturating_add(1);
    if selected_target_count > usize::from(maximum_targets) {
        return Err(format!(
            "this slot can target at most {maximum_targets} creatures"
        ));
    }

    let mut selected_targets = vec![primary_target];
    for target in additional_targets {
        if selected_targets.contains(target) {
            return Err("a creature can only be selected once for this cast".to_owned());
        }
        selected_targets.push(*target);
    }

    player_spell_targets(state, ruleset, spell)
        .ok_or_else(|| "the spell's extended range exceeds the supported distance".to_owned())?;
    for target in selected_targets {
        match target {
            CombatTarget::Player if spell_target_allows_player(state, ruleset, spell) => {}
            CombatTarget::Player => {
                return Err("this spell cannot target the player".to_owned());
            }
            CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_) => {
                validate_opponent_spell_target(
                    state,
                    ruleset,
                    spell,
                    target,
                    slot_level,
                    state.combat.as_ref(),
                )?;
            }
            CombatTarget::Ally(_) => {
                return Err("this spell can only target the player or duel opponents".to_owned());
            }
        }
        validate_targeted_spell_effects(state, ruleset, target, &resolution.effects)?;
    }
    Ok(())
}

pub(super) fn targeted_spell_casting_time(
    state: &GameState,
    ruleset: &RulesetCatalog,
    spell_id: &crate::ContentId,
    target: CombatTarget,
    effective_spell_level: u8,
    quickened_spell: bool,
    quickened_spell_action_cantrip_only: bool,
) -> Result<crate::SpellCastingTime, String> {
    let spell = ruleset
        .spells
        .iter()
        .find(|spell| &spell.id == spell_id)
        .ok_or_else(|| format!("unknown spell `{spell_id}`"))?;
    player_spell_targets(state, ruleset, spell)
        .ok_or_else(|| "the spell's extended range exceeds the supported distance".to_owned())?;
    let time = if quickened_spell {
        if spell.casting.time != crate::SpellCastingTime::Action {
            return Err("Quickened Spell applies only to action spells".to_owned());
        }
        crate::SpellCastingTime::BonusAction {
            action_cantrip_only: quickened_spell_action_cantrip_only,
        }
    } else {
        spell.casting.time
    };
    let combat = state
        .combat
        .as_ref()
        .filter(|combat| combat.outcome.is_none());
    if target != CombatTarget::Player {
        validate_opponent_spell_target(
            state,
            ruleset,
            spell,
            target,
            effective_spell_level,
            combat,
        )?;
    }
    if target == CombatTarget::Player && !spell_target_allows_player(state, ruleset, spell) {
        return Err("this spell can target only the duel opponent".to_owned());
    }
    if target == CombatTarget::Player
        && combat.is_some_and(|combat| combat.pending_enemy_attack.is_some())
        && spell.casting.reaction_trigger == Some(crate::SpellReactionTrigger::WhenHitByAttack)
    {
        return Ok(time);
    }
    if target == CombatTarget::Player
        && let Some(pending) = combat.and_then(|combat| combat.pending_enemy_spell.as_deref())
    {
        if spell.casting.targeted_spell_reaction.as_ref() == Some(&pending.action.spell)
            && pending
                .action
                .directly_targeted
                .contains(&CombatTarget::Player)
        {
            return Ok(time);
        }
        return Err("the selected spell is not a reaction to this incoming spell".to_owned());
    }
    if target != CombatTarget::Player
        && combat.is_some_and(|combat| combat.pending_enemy_spell.is_some())
    {
        if spell.casting.reaction_trigger
            == Some(crate::SpellReactionTrigger::WhenOpponentCastsSpell)
        {
            return Ok(time);
        }
        return Err("the selected spell is not a reaction to an opponent casting".to_owned());
    }
    if let Some(combat) = combat {
        match time {
            crate::SpellCastingTime::BonusAction { .. } if combat.bonus_action_used => {
                return Err("the bonus action has already been used this round".to_owned());
            }
            crate::SpellCastingTime::Action if bonus_action_excludes_action(combat, ruleset) => {
                return Err(
                    "the active condition allows an action or a bonus action this turn".to_owned(),
                );
            }
            crate::SpellCastingTime::Action
                if spell.level > 0 && combat.bonus_spell_limits_action =>
            {
                return Err(
                    "only a cantrip can be cast with an action after a bonus-action spell"
                        .to_owned(),
                );
            }
            _ => {}
        }
    }
    Ok(time)
}

pub(super) fn validate_targeted_spell_cast(
    state: &GameState,
    request: &TargetedSpellCastRequest,
) -> Result<(), String> {
    if state.character.is_none() {
        return Err(
            "targeted spellcasting requires an installed ruleset-aware character".to_owned(),
        );
    }
    if state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.outcome.is_some())
    {
        return Err("the duel has already ended".to_owned());
    }
    if request.target != CombatTarget::Player && state.combat.is_none() {
        return Err("an opponent can only be targeted during an active duel".to_owned());
    }
    if let CombatTarget::AdditionalOpponent(id) = request.target
        && !state.combat.as_ref().is_some_and(|combat| {
            combat
                .setup
                .additional_opponents
                .iter()
                .any(|opponent| opponent.id == id)
                && combat
                    .additional_opponents
                    .iter()
                    .any(|opponent| opponent.id == id)
        })
    {
        return Err("the selected opponent is not part of this encounter".to_owned());
    }
    Ok(())
}

pub(super) fn validate_ritual_spell_cast(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    spell_id: &crate::ContentId,
) -> Result<(), String> {
    let world = state
        .world
        .as_ref()
        .ok_or_else(|| "ritual casting requires an installed world clock".to_owned())?;
    if world.journey.is_some() {
        return Err("ritual casting is unavailable while traveling".to_owned());
    }
    if state.combat.is_some() {
        return Err("ritual casting is only available outside a duel".to_owned());
    }
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "ritual casting requires an installed ruleset-aware character".to_owned())?;
    let has_ritual_feature = character.features.iter().any(|feature_id| {
        ruleset_catalog
            .features
            .iter()
            .find(|feature| &feature.id == feature_id)
            .is_some_and(|feature| feature.effects.contains(&AtomicEffect::RitualCasting))
    });
    if !has_ritual_feature {
        return Err("this character does not have a ritual-casting feature".to_owned());
    }
    let spell = ruleset_catalog
        .spells
        .iter()
        .find(|spell| &spell.id == spell_id)
        .ok_or_else(|| format!("spell `{spell_id}` is not in the active ruleset"))?;
    if spell.level == 0 || !spell.ritual {
        return Err("the selected spell is not a leveled ritual spell".to_owned());
    }
    if spell.effects.is_empty() {
        return Err("this ritual has no implemented effects".to_owned());
    }
    if !spell.casting.targets.allows_player() {
        return Err("this ritual spell cannot target the player".to_owned());
    }
    validate_targeted_spell_effects(state, ruleset_catalog, CombatTarget::Player, &spell.effects)?;

    let character_level = character
        .classes
        .iter()
        .map(|class| u16::from(class.level))
        .sum::<u16>()
        .try_into()
        .ok()
        .or_else(|| {
            state
                .player_character
                .as_ref()
                .map(|character| character.level)
        })
        .filter(|level| *level > 0)
        .ok_or_else(|| "ritual casting requires a positive character level".to_owned())?;
    let active_rules = magic_rules_for_state(magic_rules, ruleset_catalog, state)
        .map_err(|error| error.to_string())?;
    let magic_events = active_rules.handle(
        &character.spellcasting,
        &MagicCommand::CastRitual {
            spell: spell_id.clone(),
            character_level,
        },
        &ruleset_catalog.spells,
    );
    if let [crate::MagicEvent::MagicCommandRejected { reason }] = magic_events.as_slice() {
        return Err(reason.clone());
    }
    let resolution = spell_cast_resolution_from_magic_events(&magic_events)
        .ok_or_else(|| "the ritual spell did not produce a cast resolution".to_owned())?;
    validate_casting_components(state, ruleset_catalog, resolution)?;
    validate_targeted_spell_effects(
        state,
        ruleset_catalog,
        CombatTarget::Player,
        &resolution.effects,
    )?;
    targeted_spell_casting_time(
        state,
        ruleset_catalog,
        &resolution.spell,
        CombatTarget::Player,
        resolution.effective_spell_level(),
        resolution.quickened_spell,
        resolution.quickened_spell_action_cantrip_only,
    )?;
    Ok(())
}

pub(super) fn validate_targeted_spell_effects(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effects: &[SpellEffect],
) -> Result<(), String> {
    if !effects.iter().any(SpellEffect::requires_target) {
        return Err("the spell has no target-based effects to apply".to_owned());
    }
    if state.combat.is_none()
        && spell_effects_require_duel(
            effects,
            ruleset_catalog,
            target,
            true,
            state.world.is_some(),
        )
    {
        return Err("this spell effect requires an active duel".to_owned());
    }
    Ok(())
}
