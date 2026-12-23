//! Applies creation events to the draft.

use super::{AbilityScores, CharacterCreationState, CreationEvent, CreationStage};

/// Applies creation events to the state.
///
/// This function is intentionally simple: it only updates state to reflect the
/// supplied events, in order.
#[expect(
    clippy::too_many_lines,
    reason = "the reducer mirrors every serializable creation event"
)]
pub fn apply_creation_events(state: &mut CharacterCreationState, events: &[CreationEvent]) {
    for event in events {
        match event {
            CreationEvent::ConfiguredOptionSelected { category, option } => {
                let selected = state.draft.selections.entry(category.clone()).or_default();
                if !selected.contains(option) {
                    selected.push(option.clone());
                }
            }
            CreationEvent::ConfiguredOptionRemoved { category, option } => {
                state.draft.ability_adjustments.remove(option);
                if let Some(selected) = state.draft.selections.get_mut(category) {
                    selected.retain(|candidate| candidate != option);
                }
            }
            CreationEvent::AbilityAdjustmentChosen { source, ability } => {
                state
                    .draft
                    .ability_adjustments
                    .entry(source.clone())
                    .or_default()
                    .push(ability.clone());
            }
            CreationEvent::AbilityAdjustmentRemoved { source, ability } => {
                if let Some(selected) = state.draft.ability_adjustments.get_mut(source)
                    && let Some(index) = selected.iter().position(|candidate| candidate == ability)
                {
                    selected.remove(index);
                }
            }
            CreationEvent::ConfiguredStepChanged { index } => state.configured_step = *index,
            CreationEvent::NameSet { name } => state.draft.name.clone_from(name),
            CreationEvent::NameCleared => state.draft.name.clear(),
            CreationEvent::AgeSet { years } => state.draft.age_years = *years,
            CreationEvent::PronounsSet { pronouns } => {
                state.draft.pronouns.clone_from(pronouns);
            }
            CreationEvent::BackgroundChosen { background } => {
                state.draft.background = Some(background.clone());
            }
            CreationEvent::CastingStyleChosen { style } => {
                state.draft.casting_style = Some(*style);
            }
            CreationEvent::StudyInterestChosen { interest } => {
                state.draft.study_interest = Some(interest.clone());
            }
            CreationEvent::AbilityMethodChosen { method } => {
                if state.draft.ability_generation != Some(*method) {
                    state.ability_rolls.clear();
                    state.assigned_rolls = [None; 6];
                    state.draft.ability_scores = None;
                    state.roll_nonce = 0;
                    state.point_buy_scores = AbilityScores::point_buy_default();
                }
                state.draft.ability_generation = Some(*method);
                state.ability_method_history.push(*method);
            }
            CreationEvent::AbilityScoresRolled { scores } => {
                state.ability_rolls.clone_from(scores);
                state.assigned_rolls = [None; 6];
                state.draft.ability_scores = None;
                state.roll_nonce = state.roll_nonce.saturating_add(1);
            }
            CreationEvent::AbilityScoreRerolled { roll_index, score } => {
                if let Some(current) = state.ability_rolls.get_mut(*roll_index) {
                    *current = *score;
                }
                state.draft.ability_scores = None;
                state.roll_nonce = state.roll_nonce.saturating_add(1);
            }
            CreationEvent::RolledScoreAssigned {
                ability,
                roll_index,
            } => {
                let index = AbilityScores::abilities()
                    .into_iter()
                    .position(|candidate| candidate == *ability)
                    .unwrap_or_default();
                state.assigned_rolls[index] = Some(*roll_index);
            }
            CreationEvent::PointBuyAdjusted { ability, score } => {
                state.point_buy_scores.set(*ability, *score);
            }
            CreationEvent::AbilityScoresConfirmed { scores } => {
                state.draft.ability_scores = Some(scores.clone());
            }
            CreationEvent::AffiliationChosen { affiliation } => {
                state.draft.affiliation = Some(affiliation.clone());
            }
            CreationEvent::EquipmentPackageChosen { package } => {
                state.draft.equipment_package = Some(package.clone());
                state.visited_shops.insert(package.clone());
            }
            CreationEvent::CompanionInspected { companion } => {
                state.inspected_companions.insert(companion.clone());
            }
            CreationEvent::CompanionChosen { companion } => {
                state.draft.companion = Some(companion.clone());
                state.visited_shops.insert(companion.clone());
            }
            CreationEvent::WandCandidatesRegistered { candidates } => {
                state.wand_candidates.clone_from(candidates);
            }
            CreationEvent::WandChosen { wand } => {
                state.draft.wand = Some(wand.clone());
                state.visited_shops.insert(wand.clone());
            }
            CreationEvent::TraitAdded { trait_id } => {
                if !state.draft.traits.contains(trait_id) {
                    state.draft.traits.push(trait_id.clone());
                }
            }
            CreationEvent::TraitRemoved { trait_id } => {
                state.draft.traits.retain(|id| id != trait_id);
            }
            CreationEvent::StageAdvanced { stage } | CreationEvent::StageReverted { stage } => {
                state.stage = *stage;
            }
            CreationEvent::CreationConfirmed | CreationEvent::CharacterCreated => {
                state.stage = CreationStage::Complete;
            }
            CreationEvent::DiceRolled { .. } | CreationEvent::CreationRejected { .. } => {}
        }
    }
}
