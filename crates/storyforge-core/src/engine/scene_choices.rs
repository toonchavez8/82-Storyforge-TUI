//! Resolve scene choices and their authored consequences.

use super::{
    AtomicEffect, ChaCha8Rng, CombatTarget, ContentId, GameEvent, GameState, RulesetCatalog,
    SceneChoiceSelection, SceneCondition, SceneEffect, SpellEffectApplication,
    advance_clock_events, append_encounter_start, character_has_effect, foresight_pool_size,
    rejected_command, resolve_scene_choice_check, roll_dice,
    scene_condition_matches_with_relationships,
};

pub(super) fn resolve_scene_choice(
    state: &GameState,
    choice: &SceneChoiceSelection,
    ruleset_catalog: &RulesetCatalog,
    relationships: &crate::RelationshipRules,
    regions: &crate::RegionRules,
    rng: &mut ChaCha8Rng,
    foresight_index: Option<usize>,
) -> Vec<GameEvent> {
    if matches!(&choice.condition, Some(SceneCondition::ResidenceEntryAllowed(residence)) if !residence.is_valid_for(ruleset_catalog))
    {
        return rejected_command("the residence invitation rule is invalid".into());
    }
    if choice.combat.as_ref().is_some_and(|setup| {
        !setup.has_valid_movement() || !setup.has_valid_battlefield(ruleset_catalog)
    }) {
        return rejected_command("the duel setup defines invalid movement".to_owned());
    }
    if choice.hidden
        || choice.disabled
        || choice.condition.as_ref().is_some_and(|condition| {
            !scene_condition_matches_with_relationships(state, condition, relationships)
        })
    {
        return vec![GameEvent::CommandRejected {
            reason: "that choice is not currently available".to_owned(),
        }];
    }
    if choice.check.as_ref().is_some_and(|check| {
        check.tags.iter().any(|tag| {
            matches!(
                tag,
                crate::AbilityCheckTag::TrackHuntedCreature
                    | crate::AbilityCheckTag::RecallHuntedCreature
            )
        })
    }) && !matches!(choice.condition, Some(SceneCondition::HuntedCreature(_)))
    {
        return rejected_command("a Hunted-creature check must identify the creature".into());
    }
    let foresight = if let Some(index) = foresight_index {
        if foresight_pool_size(state, ruleset_catalog).is_none()
            || choice
                .check
                .as_ref()
                .is_none_or(|check| check.tags.contains(&crate::AbilityCheckTag::Passive))
        {
            return rejected_command("Foresight is unavailable for this choice".to_owned());
        }
        let Some(value) = state
            .foresight_rolls
            .get(index)
            .copied()
            .filter(|v| (1..=20).contains(v))
        else {
            return rejected_command("that Foresight roll is unavailable".to_owned());
        };
        Some((index, value))
    } else {
        None
    };
    let mut events = vec![GameEvent::SceneChoiceResolved {
        choice_id: choice.choice_id.clone(),
    }];
    match scene_choice_effect_events(state, choice, ruleset_catalog, rng) {
        Ok(effects) => events.extend(effects),
        Err(reason) => return rejected_command(reason),
    }

    let target = if crate::substance::repels_approach(&events) {
        None
    } else if let Some(check) = &choice.check {
        match resolve_scene_choice_check(
            state,
            choice,
            check,
            ruleset_catalog,
            regions,
            rng,
            foresight,
        ) {
            Ok((check_events, target)) => {
                events.extend(check_events);
                target
            }
            Err(reason) => return rejected_command(reason),
        }
    } else {
        choice.target.clone()
    };

    if let Some(to) = target
        && !events
            .iter()
            .any(|event| matches!(event, GameEvent::SceneEntered { .. }))
    {
        events.push(GameEvent::SceneEntered {
            from: state.active_scene.clone(),
            to,
        });
    }
    if let Some(setup) = choice.combat.clone() {
        return append_encounter_start(events, state, setup, ruleset_catalog, rng);
    }
    events
}

pub(super) fn scene_choice_effect_events(
    state: &GameState,
    choice: &SceneChoiceSelection,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<Vec<GameEvent>, String> {
    if choice
        .combat
        .as_ref()
        .is_some_and(|duel| duel.rest_interruption.is_some())
        && (choice.check.is_some() || !choice.effects.is_empty() || choice.target.is_some())
    {
        return Err("a rest interruption must be a standalone choice".into());
    }
    match choice.effects.as_slice() {
        [SceneEffect::MagicalAging { effect }] => {
            plan_magical_aging(state, choice, ruleset, effect, rng)
        }
        [
            SceneEffect::InviteToResidence {
                residence,
                occupant,
            },
        ] => plan_residence_invitation(choice, ruleset, residence, occupant),
        [
            SceneEffect::InteractWithSubstance {
                substance,
                interaction,
            },
        ] => plan_substance_interaction(state, choice, ruleset, substance, *interaction),
        [
            SceneEffect::InspectDrasticDisguise {
                condition,
                observer,
                name,
                investigation_modifier,
            },
        ] => {
            if choice.check.is_some() || choice.combat.is_some() || choice.target.is_some() {
                return Err("disguise inspection must be a standalone scene choice".into());
            }
            crate::appearance::inspect_disguise(
                state,
                ruleset,
                condition,
                observer,
                name,
                *investigation_modifier,
                rng,
            )
            .map(|event| vec![event])
        }
        _ => scene_choice_other_effect_events(state, choice, ruleset),
    }
}

pub(super) fn scene_choice_other_effect_events(
    state: &GameState,
    choice: &SceneChoiceSelection,
    ruleset: &RulesetCatalog,
) -> Result<Vec<GameEvent>, String> {
    if let [
        SceneEffect::ObserveInLight {
            light,
            distance_feet,
            subject,
        },
    ] = choice.effects.as_slice()
    {
        if choice.check.is_some() || choice.combat.is_some() || choice.target.is_some() {
            return Err("visual observation must be a standalone scene choice".into());
        }
        let observation = crate::vision::observe(state, ruleset, *light, *distance_feet, subject)?;
        Ok(vec![GameEvent::VisualObservationResolved {
            observation: Box::new(observation),
        }])
    } else if let [SceneEffect::SenseMagic { sources }] = choice.effects.as_slice() {
        if choice.check.is_some() || choice.combat.is_some() || choice.target.is_some() {
            return Err("magic sensing must be a standalone scene choice".into());
        }
        let sense = crate::magic_sense::start(state, ruleset, sources)?;
        Ok(vec![GameEvent::MagicSenseStarted {
            sense: Box::new(sense),
        }])
    } else if let [SceneEffect::InspectMagic { source }] = choice.effects.as_slice() {
        if choice.check.is_some()
            || choice.combat.is_some()
            || choice.target.is_some()
            || !state
                .magic_sense
                .as_ref()
                .is_some_and(|sense| sense.can_inspect(source))
        {
            return Err("inspecting an aura requires a visible sensed source".into());
        }
        Ok(vec![GameEvent::MagicAuraInspected {
            source: source.clone(),
        }])
    } else if let [SceneEffect::EndMagicSense] = choice.effects.as_slice() {
        if choice.check.is_some()
            || choice.combat.is_some()
            || choice.target.is_some()
            || state.magic_sense.is_none()
        {
            return Err("there is no active magic sense to end".into());
        }
        Ok(vec![GameEvent::MagicSenseEnded])
    } else if let [SceneEffect::TrackHuntedCreature { creature, location }] =
        choice.effects.as_slice()
    {
        let valid_check = choice.check.as_ref().is_some_and(|check| {
            check.ability == crate::Ability::Wisdom
                && check
                    .tags
                    .contains(&crate::AbilityCheckTag::TrackHuntedCreature)
        });
        if !valid_check
            || choice.combat.is_some()
            || !matches!(&choice.condition, Some(SceneCondition::HuntedCreature(id)) if id == creature)
            || !location.is_valid()
            || !can_track_hunted_creature(state, ruleset, creature)
        {
            return Err(
                "tracking requires a matching Hunted creature, feature, and Wisdom check".into(),
            );
        }
        let range = hunted_sense_range(state, ruleset).expect("tracking requires a sensing range");
        Ok(vec![GameEvent::HuntedCreatureTrackingStarted {
            tracking: Box::new(crate::HuntedTracking {
                creature: creature.clone(),
                scene: state.active_scene.clone(),
                sensed: (location.distance_feet <= range).then_some(*location),
            }),
        }])
    } else if let [
        SceneEffect::StudyCreatureTracks {
            tracks,
            mark_hunted,
        },
    ] = choice.effects.as_slice()
    {
        if choice.check.is_some() || choice.combat.is_some() {
            return Err("track study cannot include a check or duel".into());
        }
        study_creature_tracks(state, ruleset, tracks, *mark_hunted)
    } else {
        scene_effect_events(state, &choice.effects, &ruleset.experience)
    }
}

pub(super) fn plan_residence_invitation(
    choice: &SceneChoiceSelection,
    ruleset: &RulesetCatalog,
    residence: &crate::ResidenceDefinition,
    occupant: &ContentId,
) -> Result<Vec<GameEvent>, String> {
    if choice.check.is_some()
        || choice.combat.is_some()
        || choice.target.is_some()
        || !residence.is_valid_for(ruleset)
        || !residence.occupants.contains(occupant)
    {
        return Err("an invitation requires a standalone choice by a resident".into());
    }
    Ok(vec![GameEvent::ResidenceInvitationGranted {
        residence: Box::new(residence.clone()),
        occupant: occupant.clone(),
    }])
}

pub(super) fn plan_magical_aging(
    state: &GameState,
    choice: &SceneChoiceSelection,
    ruleset: &RulesetCatalog,
    effect: &crate::MagicalAging,
    rng: &mut ChaCha8Rng,
) -> Result<Vec<GameEvent>, String> {
    let Some(character) = state.character.as_ref() else {
        return Err("magical aging requires a character".into());
    };
    if choice.check.is_some()
        || choice.combat.is_some()
        || choice.target.is_some()
        || state.world.is_none()
        || !effect.is_valid_for(ruleset)
    {
        return Err("magical aging requires a valid standalone choice and a campaign clock".into());
    }
    let roll = if crate::aging::is_frozen(character, ruleset) {
        None
    } else {
        Some(Box::new(
            roll_dice(rng, &effect.request()).ok_or("invalid magical aging dice")?,
        ))
    };
    Ok(vec![GameEvent::MagicalAgingResolved {
        effect: Box::new(effect.clone()),
        roll,
    }])
}

pub(super) fn plan_substance_interaction(
    state: &GameState,
    choice: &SceneChoiceSelection,
    ruleset: &RulesetCatalog,
    substance: &ContentId,
    interaction: crate::SubstanceInteraction,
) -> Result<Vec<GameEvent>, String> {
    if choice.check.is_some() || choice.combat.is_some() {
        return Err("a substance interaction cannot include a check or duel".into());
    }
    let reaction = crate::substance::resolve(state, ruleset, substance, interaction)
        .ok_or_else(|| format!("unknown substance {substance}"))?;
    Ok(vec![GameEvent::SubstanceInteractionResolved {
        substance: substance.clone(),
        interaction,
        reaction,
    }])
}

pub(super) fn hunted_sense_range(state: &GameState, ruleset: &RulesetCatalog) -> Option<u16> {
    let character = state.character.as_ref()?;
    ruleset
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            AtomicEffect::SenseHuntedCreature { range_feet } if *range_feet > 0 => {
                Some(*range_feet)
            }
            _ => None,
        })
        .max()
}

pub(super) fn can_track_hunted_creature(
    state: &GameState,
    ruleset: &RulesetCatalog,
    creature: &ContentId,
) -> bool {
    hunted_sense_range(state, ruleset).is_some()
        && state
            .hunted_creature
            .as_ref()
            .is_some_and(|tracks| &tracks.creature == creature)
        && state
            .player_character
            .as_ref()
            .is_some_and(|player| player.hp > 0)
        && state
            .world
            .as_ref()
            .is_some_and(|world| world.journey.is_none())
        && state
            .combat
            .as_ref()
            .is_none_or(|combat| combat.outcome.is_some())
}

pub(super) fn valid_hunted_tracking(
    state: &GameState,
    ruleset: &RulesetCatalog,
    tracking: &crate::HuntedTracking,
) -> bool {
    can_track_hunted_creature(state, ruleset, &tracking.creature)
        && tracking.scene == state.active_scene
        && tracking.sensed.is_none_or(|location| {
            location.is_valid()
                && hunted_sense_range(state, ruleset)
                    .is_some_and(|range| location.distance_feet <= range)
        })
}

pub(super) fn can_study_creature_tracks(
    state: &GameState,
    ruleset: &RulesetCatalog,
    tracks: &crate::CreatureTracks,
) -> bool {
    tracks.is_valid()
        && state
            .player_character
            .as_ref()
            .is_some_and(|player| player.hp > 0)
        && state
            .world
            .as_ref()
            .is_some_and(|world| world.journey.is_none())
        && state
            .combat
            .as_ref()
            .is_none_or(|combat| combat.outcome.is_some())
        && character_has_effect(state, ruleset, |effect| {
            matches!(effect, AtomicEffect::StudyCreatureTracks)
        })
}

pub(super) fn study_creature_tracks(
    state: &GameState,
    ruleset: &RulesetCatalog,
    tracks: &crate::CreatureTracks,
    mark_hunted: bool,
) -> Result<Vec<GameEvent>, String> {
    if !can_study_creature_tracks(state, ruleset, tracks) {
        return Err(
            "studying tracks requires an active hunting feature and a safe opportunity".into(),
        );
    }
    let mut events = vec![GameEvent::CreatureTracksStudied {
        tracks: Box::new(tracks.clone()),
        previous_hunted: state
            .hunted_creature
            .as_ref()
            .map(|entry| entry.creature.clone()),
        mark_hunted,
    }];
    events.extend(advance_clock_events(state, 10));
    Ok(events)
}

pub(super) fn event_batch_downed_target(events: &[GameEvent], target: CombatTarget) -> bool {
    events.iter().any(|event| match event {
        GameEvent::CombatDamageApplied {
            target: damaged,
            amount,
            remaining_hp,
            ..
        } => *damaged == target && *amount > 0 && *remaining_hp == 0,
        GameEvent::TargetedSpellCast(cast) => cast
            .applications
            .iter()
            .any(|application| spell_application_downed_target(application, target)),
        GameEvent::CombatHostileSpellCast(cast) => cast
            .applications
            .iter()
            .any(|application| spell_application_downed_target(application, target)),
        GameEvent::CombatHostileSpellDeflected(deflection) => deflection
            .applications
            .iter()
            .any(|application| spell_application_downed_target(application, target)),
        _ => false,
    })
}

pub(super) fn spell_application_downed_target(
    application: &SpellEffectApplication,
    target: CombatTarget,
) -> bool {
    match application {
        SpellEffectApplication::Damage {
            target: damaged,
            previous_hit_points,
            current_hit_points,
            ..
        } => *damaged == target && *previous_hit_points > 0 && *current_hit_points == 0,
        SpellEffectApplication::RangedSpellAttack { on_hit, .. }
        | SpellEffectApplication::SavingThrow {
            effects: on_hit, ..
        }
        | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
            effects: on_hit, ..
        } => on_hit
            .iter()
            .any(|nested| spell_application_downed_target(nested, target)),
        SpellEffectApplication::Area { targets, .. } => targets.iter().any(|area_target| {
            area_target.target == target
                && area_target
                    .effects
                    .iter()
                    .any(|nested| spell_application_downed_target(nested, target))
        }),
        _ => false,
    }
}

/// Resolves declarative scene effects against projected state without mutating it.
pub(super) fn scene_effect_events(
    state: &GameState,
    effects: &[SceneEffect],
    experience_rules: &crate::ExperienceRules,
) -> Result<Vec<GameEvent>, String> {
    let mut flags = state.flags.clone();
    let mut known_recipes = state.known_recipes.clone();
    let mut discovered_ciphers = state.discovered_ciphers.clone();
    let mut claimed_experience = state.claimed_experience_awards.clone();
    let mut experience = state.total_experience();
    let mut events = Vec::new();
    for effect in effects {
        match effect {
            SceneEffect::MagicalAging { .. }
            | SceneEffect::InteractWithSubstance { .. }
            | SceneEffect::InviteToResidence { .. } => {
                return Err("this effect must be a standalone scene choice".into());
            }
            SceneEffect::ObserveInLight { .. }
            | SceneEffect::InspectDrasticDisguise { .. }
            | SceneEffect::SenseMagic { .. }
            | SceneEffect::InspectMagic { .. }
            | SceneEffect::EndMagicSense => {
                return Err("magic sensing must be a standalone scene choice".into());
            }
            SceneEffect::TrackHuntedCreature { .. } => {
                return Err("tracking must be a standalone scene choice".into());
            }
            SceneEffect::StudyCreatureTracks { .. } => {
                return Err("track study must be a standalone scene choice".into());
            }
            SceneEffect::SetFlag { key, value } => {
                flags.insert(key.clone(), *value);
                events.push(GameEvent::FlagChanged {
                    key: key.clone(),
                    value: *value,
                });
            }
            SceneEffect::AddFlag { key, amount } => {
                let value = flags
                    .get(key)
                    .copied()
                    .unwrap_or_default()
                    .checked_add(*amount)
                    .ok_or_else(|| format!("story flag `{key}` would overflow"))?;
                flags.insert(key.clone(), value);
                events.push(GameEvent::FlagChanged {
                    key: key.clone(),
                    value,
                });
            }
            SceneEffect::DiscoverCipher { cipher } => {
                if !cipher.is_valid() {
                    return Err("the authored cipher is invalid".into());
                }
                if let Some(existing) = discovered_ciphers.get(&cipher.id) {
                    if !existing.matches(cipher) {
                        return Err(format!("cipher {} has conflicting definitions", cipher.id));
                    }
                } else {
                    discovered_ciphers.insert(
                        cipher.id.clone(),
                        crate::DiscoveredCipher::new((**cipher).clone()),
                    );
                    events.push(GameEvent::CipherDiscovered {
                        cipher: cipher.clone(),
                    });
                }
            }
            SceneEffect::GrantCipherAccess { cipher, method } => {
                if *method != crate::CipherAccess::Taught {
                    return Err("checks and magic must use their decipher commands".into());
                }
                let found = discovered_ciphers
                    .get_mut(cipher)
                    .ok_or_else(|| format!("cipher {cipher} has not been discovered"))?;
                if found.access().is_none() {
                    found.grant(*method);
                    events.push(GameEvent::CipherAccessGranted {
                        cipher: cipher.clone(),
                        method: *method,
                    });
                }
            }
            SceneEffect::LearnRecipe { recipe } => {
                if known_recipes.insert(recipe.clone()) {
                    events.push(GameEvent::RecipeLearned {
                        recipe: recipe.clone(),
                    });
                }
            }
            SceneEffect::AwardExperience { reward } => {
                if claimed_experience.insert(reward.clone()) {
                    let previous = experience
                        .ok_or_else(|| "XP awards require an installed character.".to_owned())?;
                    let award = experience_rules.plan_award(reward, previous)?;
                    experience = Some(award.current);
                    events.push(GameEvent::ExperienceAwarded(award));
                }
            }
        }
    }
    Ok(events)
}
