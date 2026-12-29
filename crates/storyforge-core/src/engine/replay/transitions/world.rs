//! Replays world events.

use super::super::super::{
    CombatAction, GameEvent, can_study_creature_tracks, foresight_combat, foresight_pool_size,
    foresight_spell, long_rest_mastery, magic_rules_for_state, plan_cipher_spell_cast, roll_dice,
    spell_cast_resolution_from_magic_events, tactical_mind, valid_hunted_tracking,
    validate_metamorph_state,
};
use super::super::{apply_foresight_event, rng_from_state};
use super::{ReplayContext, ReplayStep};

#[expect(
    clippy::too_many_lines,
    reason = "keeps related event validation and state updates together"
)]
pub(super) fn apply(
    context: &mut ReplayContext<'_>,
    event_index: usize,
    event: &GameEvent,
) -> ReplayStep {
    let state = &mut *context.state;
    let events = context.events;
    let inventory_rules = context.inventory_rules;
    let ruleset_catalog = context.ruleset_catalog;
    let magic_rules = context.magic_rules;
    match event {
        GameEvent::ForesightSpellRollUsed { .. } => {
            foresight_spell::apply(state, events, event_index, ruleset_catalog);
        }
        GameEvent::ForesightCombatRollUsed { .. } => {
            foresight_combat::apply(state, events, event_index, ruleset_catalog);
        }
        GameEvent::ForesightRefreshed { .. } | GameEvent::ForesightRollUsed { .. } => {
            apply_foresight_event(state, events, event_index, ruleset_catalog);
        }
        GameEvent::LivingWorld(event) => {
            crate::simulation::apply_event(state, event, inventory_rules);
        }
        // Update the selected choice.
        GameEvent::ChoiceSelectionChanged { current, .. } => {
            state.selected_choice = *current;
        }

        // Advance the game's turn counter.
        GameEvent::TurnAdvanced { turn } => {
            state.turn = *turn;
        }

        GameEvent::CharacterInstalled { character } => {
            state.player_character = Some((**character).clone());
        }

        GameEvent::CharacterAggregateInstalled { character } => {
            state.character = Some((**character).clone());
        }

        GameEvent::ConditionAppearanceDescribed {
            condition,
            description,
        } => {
            crate::appearance::apply(state, ruleset_catalog, condition, description);
        }
        GameEvent::CharacterMetamorphosed { change } => {
            let declared = state.combat.is_none()
                || matches!(
                    events.first(),
                    Some(GameEvent::CombatActionDeclared {
                        action: CombatAction::UseMetamorphMagic
                    })
                );
            if declared
                && validate_metamorph_state(state, ruleset_catalog).is_ok()
                && let Some(character) = state.character.as_mut()
                && crate::metamorph::validate(character, ruleset_catalog, change).is_ok()
            {
                crate::metamorph::apply(character, change);
            }
        }

        GameEvent::CharacterRecipeChoiceSelected {
            category,
            option,
            recipe,
        } => {
            if let Ok((character, expected_recipe)) =
                crate::recipe_choices::plan_choice(state, ruleset_catalog, category, option)
                && &expected_recipe == recipe
            {
                state.character = Some(character);
                state.known_recipes.insert(recipe.clone());
            }
        }

        GameEvent::CharacterFeatureChoiceSelected { category, option } => {
            if let Ok(character) =
                crate::feature_choices::plan_choice(state, ruleset_catalog, category, option)
            {
                state.character = Some(character);
            }
        }

        GameEvent::LongRestMasteryExchange { exchange, .. } => {
            // The complete rest batch was validated by the replay path.
            if long_rest_mastery::options(state, ruleset_catalog).contains(exchange)
                && let Some(character) = state.character.as_mut()
            {
                long_rest_mastery::apply(character, ruleset_catalog, exchange);
                if let Some(legacy) = state.player_character.as_mut() {
                    legacy
                        .spellcasting
                        .prepared_spells
                        .clone_from(&character.spellcasting.prepared_spells);
                }
            }
        }
        GameEvent::CharacterLeveledUp { .. } => {
            crate::level_up::apply_level_up_event(state, event, ruleset_catalog);
        }

        GameEvent::CipherDiscovered { cipher } => {
            if cipher.is_valid_for(ruleset_catalog) {
                state
                    .discovered_ciphers
                    .entry(cipher.id.clone())
                    .or_insert_with(|| crate::DiscoveredCipher::new((**cipher).clone()));
            }
        }
        GameEvent::CipherAccessGranted { cipher, method } => {
            if *method != crate::CipherAccess::IntelligenceCheck
                && let Some(found) = state.discovered_ciphers.get_mut(cipher)
            {
                found.grant(*method);
            }
        }
        GameEvent::CipherSpellCast {
            cipher,
            magic_events,
        } => {
            let Some(resolution) = spell_cast_resolution_from_magic_events(magic_events) else {
                return ReplayStep::SkipCleanup;
            };
            let Ok(expected) = plan_cipher_spell_cast(
                state,
                ruleset_catalog,
                magic_rules,
                cipher,
                resolution.slot_level,
            ) else {
                return ReplayStep::SkipCleanup;
            };
            if expected != *event {
                return ReplayStep::SkipCleanup;
            }
            let Ok(active_rules) = magic_rules_for_state(magic_rules, ruleset_catalog, state)
            else {
                return ReplayStep::SkipCleanup;
            };
            let Some(character) = state.character.as_mut() else {
                return ReplayStep::SkipCleanup;
            };
            if active_rules
                .apply_events(
                    &mut character.spellcasting,
                    magic_events,
                    &ruleset_catalog.spells,
                )
                .is_ok()
                && let Some(found) = state.discovered_ciphers.get_mut(cipher)
            {
                found.grant(crate::CipherAccess::Magic);
            }
        }
        GameEvent::CipherDeciphered {
            cipher,
            roll,
            foresight_index,
            success,
        } => {
            let Ok((request, difficulty)) =
                crate::cipher::decipher_request(state, ruleset_catalog, cipher)
            else {
                return ReplayStep::SkipCleanup;
            };
            let valid_roll = if let Some(index) = foresight_index {
                foresight_pool_size(state, ruleset_catalog).is_some()
                    && foresight_combat::matches_roll(roll, &request)
                    && state.foresight_rolls.get(*index) == roll.dice.first().map(|die| &die.value)
            } else {
                roll_dice(&mut rng_from_state(state), &request).as_ref() == Some(roll.as_ref())
            };
            if valid_roll && *success == (roll.total >= difficulty) {
                if let Some(index) = foresight_index {
                    state.foresight_rolls.remove(*index);
                } else {
                    state.rng_counter = state.rng_counter.saturating_add(1);
                }
                if *success && let Some(found) = state.discovered_ciphers.get_mut(cipher) {
                    found.grant(crate::CipherAccess::IntelligenceCheck);
                }
            }
        }
        GameEvent::CipherWritten { cipher } => {
            crate::cipher::apply_written_cipher(state, ruleset_catalog, cipher);
        }
        GameEvent::WorldInstalled { world } => {
            state.world = Some((**world).clone());
        }

        GameEvent::FlagChanged { key, value } => {
            state.flags.insert(key.clone(), *value);
        }

        GameEvent::HuntedCreatureTrackingStarted { tracking } => {
            if valid_hunted_tracking(state, ruleset_catalog, tracking) {
                state.hunted_tracking = Some((**tracking).clone());
            }
        }
        GameEvent::MagicSenseStarted { sense } => {
            if crate::magic_sense::valid_start(state, ruleset_catalog, sense) {
                state.magic_sense = Some((**sense).clone());
            }
        }
        GameEvent::MagicAuraInspected { source } => {
            if let Some(sense) = state.magic_sense.as_mut()
                && sense.can_inspect(source)
            {
                sense.inspected.insert(source.clone());
            }
        }
        GameEvent::MagicSenseEnded => state.magic_sense = None,
        GameEvent::VisualObservationResolved { observation } => {
            if crate::vision::valid_observation(state, ruleset_catalog, observation) {
                state.visual_observation = Some((**observation).clone());
            }
        }
        GameEvent::SceneChoiceResolved { .. } => {
            state.hunted_tracking = None;
            state.visual_observation = None;
        }
        GameEvent::ResidenceInvitationGranted {
            residence,
            occupant,
        } => {
            if event_index > 0
                && matches!(
                    events.get(event_index - 1),
                    Some(GameEvent::SceneChoiceResolved { .. })
                )
                && residence.is_valid_for(ruleset_catalog)
                && residence.occupants.contains(occupant)
            {
                state
                    .residence_invitations
                    .insert(residence.id.clone(), occupant.clone());
            }
        }
        GameEvent::MagicalAgingResolved { effect, roll } => {
            if !crate::aging::valid_event(state, ruleset_catalog, events, event_index) {
                return ReplayStep::Stop;
            }
            crate::aging::apply(state, effect, roll.as_deref());
        }
        GameEvent::SubstanceInteractionResolved { .. } => {
            if !crate::substance::valid_event(state, ruleset_catalog, events, event_index) {
                return ReplayStep::Stop;
            }
        }
        GameEvent::CreatureTracksStudied {
            tracks,
            previous_hunted,
            mark_hunted,
        } => {
            if can_study_creature_tracks(state, ruleset_catalog, tracks)
                && state.hunted_creature.as_ref().map(|entry| &entry.creature)
                    == previous_hunted.as_ref()
            {
                state.hunted_creature = mark_hunted.then(|| (**tracks).clone());
            }
        }

        GameEvent::RecipeLearned { recipe } => {
            state.known_recipes.insert(recipe.clone());
        }

        GameEvent::ExperienceAwarded(award) => {
            let Some(previous) = state.total_experience() else {
                return ReplayStep::SkipCleanup;
            };
            if ruleset_catalog
                .experience
                .plan_award(&award.reward, previous)
                .as_ref()
                .ok()
                == Some(award)
                && state.claimed_experience_awards.insert(award.reward.clone())
            {
                if let Some(character) = state.character.as_mut() {
                    character.experience = award.current;
                }
                if let Some(character) = state.player_character.as_mut() {
                    character.experience = award.current;
                }
            }
        }

        GameEvent::PassiveAbilityCheckResolved(result) => {
            state.last_check = Some(result.clone());
        }
        GameEvent::AbilityCheckRolled {
            ability,
            dc,
            roll,
            modifier,
            total,
            success,
            dice,
        } => {
            state.last_check = Some(crate::CheckResult {
                ability: *ability,
                dc: *dc,
                dice: dice.as_deref().cloned(),
                roll: *roll,
                modifier: *modifier,
                total: *total,
                success: *success,
            });
        }
        GameEvent::TacticalMindApplied { .. } => {
            tactical_mind::apply(state, ruleset_catalog, event);
        }

        GameEvent::DiceRolled { roll } | GameEvent::DisguiseInspected { roll, .. } => {
            state.rng_counter = state
                .rng_counter
                .saturating_add(u64::try_from(roll.dice.len()).unwrap_or(u64::MAX));
        }

        GameEvent::SceneEntered { to, .. } => {
            state.magic_sense = None;
            state.visual_observation = None;
            if state
                .hunted_tracking
                .as_ref()
                .is_some_and(|tracking| &tracking.scene != to)
            {
                state.hunted_tracking = None;
            }
            state.active_scene = to.clone();
            state.selected_choice = 0;
            state.scene_history.push(to.clone());
            state.scene_conditions.clear();
            // A scene transition ends the prior encounter before a choice
            // can optionally install a new one in the same event batch.
            state.combat = None;
            state.companions.acted.clear();
        }

        // These events do not currently modify state. Future implementations
        // could increment statistics or write additional diagnostics here.
        _ => unreachable!("event routed to the wrong replay handler"),
    }
    ReplayStep::Applied
}
