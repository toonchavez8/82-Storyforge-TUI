//! Legacy creation commands and stage transitions.

use rand::SeedableRng;

use super::{
    AbilityGenerationMethod, AbilityScores, ChaCha8Rng, CharacterCreationState, CreationCommand,
    CreationEvent, CreationStage, DiceGroup, DiceRollRequest, RollMode, roll_dice,
};

/// Converts a player command into the events that should occur.
///
/// This function contains the creation rules. It never mutates state.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "dispatch functions naturally match every command variant"
)]
pub fn handle_creation_command(
    creation: &CharacterCreationState,
    command: &CreationCommand,
) -> Vec<CreationEvent> {
    match command {
        CreationCommand::ChooseConfiguredOption { .. }
        | CreationCommand::RemoveConfiguredOption { .. }
        | CreationCommand::ChooseAbilityAdjustment { .. }
        | CreationCommand::RemoveAbilityAdjustment { .. } => {
            rejected("Configured choices require an active ruleset catalog.")
        }
        CreationCommand::SetName { name } => {
            if creation.stage != CreationStage::Identity {
                return rejected("Name can only be edited during identity.");
            }
            let trimmed = normalize_name(name, false);
            if trimmed.is_empty() {
                return vec![CreationEvent::CreationRejected {
                    reason: "Name cannot be empty.".to_owned(),
                }];
            }
            if trimmed.chars().count() > 32 {
                return vec![CreationEvent::CreationRejected {
                    reason: "Name must be 32 characters or fewer.".to_owned(),
                }];
            }
            vec![CreationEvent::NameSet { name: trimmed }]
        }

        CreationCommand::EditName { name } => {
            if creation.stage != CreationStage::Identity {
                return rejected("Name can only be edited during identity.");
            }
            let normalized = normalize_name(name, true);
            if normalized.chars().count() > 32 {
                return rejected("Name must be 32 characters or fewer.");
            }
            vec![CreationEvent::NameSet { name: normalized }]
        }

        CreationCommand::ClearName => {
            if creation.stage != CreationStage::Identity {
                return rejected("Name can only be edited during identity.");
            }
            vec![CreationEvent::NameCleared]
        }

        CreationCommand::SetAge { years } => {
            if creation.stage != CreationStage::Identity || *years == Some(0) {
                return rejected("Age must be positive and can only be edited during identity.");
            }
            vec![CreationEvent::AgeSet { years: *years }]
        }
        CreationCommand::SetPronouns { pronouns } => {
            if creation.stage != CreationStage::Identity {
                return rejected("Pronouns can only be edited during identity.");
            }
            let trimmed = pronouns.trim();
            if trimmed.is_empty() {
                return vec![CreationEvent::CreationRejected {
                    reason: "Pronouns cannot be empty.".to_owned(),
                }];
            }
            vec![CreationEvent::PronounsSet {
                pronouns: trimmed.to_owned(),
            }]
        }

        CreationCommand::ChooseBackground { background } => {
            if let Some(events) = require_stage(creation, CreationStage::Background) {
                return events;
            }
            vec![CreationEvent::BackgroundChosen {
                background: background.clone(),
            }]
        }

        CreationCommand::ChooseCastingStyle { style } => {
            if let Some(events) = require_stage(creation, CreationStage::CastingStyle) {
                return events;
            }
            vec![CreationEvent::CastingStyleChosen { style: *style }]
        }

        CreationCommand::ChooseStudyInterest { interest } => {
            if let Some(events) = require_stage(creation, CreationStage::StudyInterest) {
                return events;
            }
            vec![CreationEvent::StudyInterestChosen {
                interest: interest.clone(),
            }]
        }

        CreationCommand::ChooseAbilityMethod { method } => {
            if let Some(events) = require_stage(creation, CreationStage::AbilityScores) {
                return events;
            }
            if let Some(current) = creation.draft.ability_generation {
                if current == *method {
                    return rejected("Choose the other ability method to switch.");
                }
                if creation.ability_method_history.len() >= 4
                    || creation
                        .ability_method_history
                        .iter()
                        .filter(|visited| **visited == *method)
                        .count()
                        >= 2
                {
                    return rejected("That ability method has no remaining attempt.");
                }
            }
            vec![CreationEvent::AbilityMethodChosen { method: *method }]
        }

        CreationCommand::RollAbilityScores => {
            if let Some(events) = require_stage(creation, CreationStage::AbilityScores) {
                return events;
            }
            if creation.draft.ability_generation != Some(AbilityGenerationMethod::DigitalRoll) {
                return rejected("Choose digital roll before rolling ability scores.");
            }

            let mut rng = ChaCha8Rng::seed_from_u64(
                creation.candidate_seed.wrapping_add(creation.roll_nonce),
            );
            let mut rolls = Vec::with_capacity(6);
            for index in 0..6 {
                let Some(roll) = roll_dice(
                    &mut rng,
                    &DiceRollRequest {
                        label: format!("Ability score {}", index + 1),
                        dice: vec![DiceGroup { count: 4, sides: 6 }],
                        modifier: 0,
                        mode: RollMode::Normal,
                        drop_lowest: 1,
                        drop_highest: 0,
                        d20_floor: None,
                    },
                ) else {
                    return rejected("The ability dice could not be rolled.");
                };
                rolls.push(roll);
            }
            let scores = rolls
                .iter()
                .map(|roll| u8::try_from(roll.total).unwrap_or_default())
                .collect();
            let mut events = rolls
                .into_iter()
                .map(|roll| CreationEvent::DiceRolled {
                    roll: Box::new(roll),
                })
                .collect::<Vec<_>>();
            events.push(CreationEvent::AbilityScoresRolled { scores });
            events
        }

        CreationCommand::RerollLowScore { roll_index } => {
            if let Some(events) = require_stage(creation, CreationStage::AbilityScores) {
                return events;
            }
            if creation.draft.ability_generation != Some(AbilityGenerationMethod::DigitalRoll) {
                return rejected("Choose digital roll before rerolling scores.");
            }
            let Some(score) = creation.ability_rolls.get(*roll_index) else {
                return rejected("That roll is not in the generated score pool.");
            };
            if *score >= 8 {
                return rejected("Only scores below 8 may be rerolled.");
            }
            let seed = creation
                .candidate_seed
                .wrapping_add(creation.roll_nonce)
                .wrapping_add((*roll_index as u64).wrapping_mul(0x9E37_79B9));
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            let Some(roll) = roll_dice(
                &mut rng,
                &DiceRollRequest {
                    label: format!("Ability score {} reroll", roll_index + 1),
                    dice: vec![DiceGroup { count: 4, sides: 6 }],
                    modifier: 0,
                    mode: RollMode::Normal,
                    drop_lowest: 1,
                    drop_highest: 0,
                    d20_floor: None,
                },
            ) else {
                return rejected("The ability die could not be rerolled.");
            };
            let score = u8::try_from(roll.total).unwrap_or_default();
            vec![
                CreationEvent::DiceRolled {
                    roll: Box::new(roll),
                },
                CreationEvent::AbilityScoreRerolled {
                    roll_index: *roll_index,
                    score,
                },
            ]
        }

        CreationCommand::AssignRolledScore {
            ability,
            roll_index,
        } => {
            if let Some(events) = require_stage(creation, CreationStage::AbilityScores) {
                return events;
            }
            if creation.draft.ability_generation != Some(AbilityGenerationMethod::DigitalRoll) {
                return rejected("Choose digital roll before assigning scores.");
            }
            if *roll_index >= creation.ability_rolls.len() {
                return rejected("That roll is not in the generated score pool.");
            }
            let ability_index = AbilityScores::abilities()
                .into_iter()
                .position(|candidate| candidate == *ability)
                .unwrap_or_default();
            if creation
                .assigned_rolls
                .iter()
                .enumerate()
                .any(|(index, assigned)| index != ability_index && *assigned == Some(*roll_index))
            {
                return rejected("That rolled score is already assigned.");
            }
            vec![CreationEvent::RolledScoreAssigned {
                ability: *ability,
                roll_index: *roll_index,
            }]
        }

        CreationCommand::AdjustPointBuy { ability, delta } => {
            if let Some(events) = require_stage(creation, CreationStage::AbilityScores) {
                return events;
            }
            if creation.draft.ability_generation != Some(AbilityGenerationMethod::PointBuy) {
                return rejected("Choose point buy before adjusting scores.");
            }
            if !(-1..=1).contains(delta) || *delta == 0 {
                return rejected("Point buy changes one point at a time.");
            }
            let current = i16::from(creation.point_buy_scores.get(*ability));
            let next = current + i16::from(*delta);
            if !(8..=15).contains(&next) {
                return rejected("Point-buy scores must stay between 8 and 15.");
            }
            let Ok(next) = u8::try_from(next) else {
                return rejected("Point-buy score is outside the supported range.");
            };
            let mut scores = creation.point_buy_scores.clone();
            scores.set(*ability, next);
            if scores.point_buy_cost_total() > 27 {
                return rejected("That change would spend more than 27 points.");
            }
            vec![CreationEvent::PointBuyAdjusted {
                ability: *ability,
                score: next,
            }]
        }

        CreationCommand::ConfirmAbilityScores => {
            if let Some(events) = require_stage(creation, CreationStage::AbilityScores) {
                return events;
            }
            match creation.draft.ability_generation {
                Some(AbilityGenerationMethod::DigitalRoll) => {
                    if creation.ability_rolls.len() != 6
                        || creation.assigned_rolls.iter().any(Option::is_none)
                    {
                        return rejected("Assign all six rolled scores before continuing.");
                    }
                    let mut scores = [0_u8; 6];
                    for (index, roll_index) in creation.assigned_rolls.iter().enumerate() {
                        scores[index] = creation.ability_rolls[roll_index.unwrap_or_default()];
                    }
                    vec![CreationEvent::AbilityScoresConfirmed {
                        scores: AbilityScores {
                            strength: scores[0],
                            dexterity: scores[1],
                            constitution: scores[2],
                            intelligence: scores[3],
                            wisdom: scores[4],
                            charisma: scores[5],
                        },
                    }]
                }
                Some(AbilityGenerationMethod::PointBuy) => {
                    if AbilityScores::abilities().into_iter().any(|ability| {
                        AbilityScores::point_buy_cost(creation.point_buy_scores.get(ability))
                            .is_none()
                    }) || creation.point_buy_scores.point_buy_cost_total() > 27
                    {
                        return rejected("Point-buy scores must use no more than 27 points.");
                    }
                    vec![CreationEvent::AbilityScoresConfirmed {
                        scores: creation.point_buy_scores.clone(),
                    }]
                }
                None => rejected("Choose digital roll or point buy first."),
            }
        }

        CreationCommand::ChooseAffiliation { affiliation } => {
            if let Some(events) = require_stage(creation, CreationStage::MarketArrival) {
                return events;
            }
            vec![CreationEvent::AffiliationChosen {
                affiliation: affiliation.clone(),
            }]
        }

        CreationCommand::ChooseEquipmentPackage { package } => {
            if let Some(events) = require_stage(creation, CreationStage::EquipmentShop) {
                return events;
            }
            vec![CreationEvent::EquipmentPackageChosen {
                package: package.clone(),
            }]
        }

        CreationCommand::InspectCompanion { companion } => {
            if let Some(events) = require_stage(creation, CreationStage::CompanionShop) {
                return events;
            }
            vec![CreationEvent::CompanionInspected {
                companion: companion.clone(),
            }]
        }

        CreationCommand::ChooseCompanion { companion } => {
            if let Some(events) = require_stage(creation, CreationStage::CompanionShop) {
                return events;
            }
            if !creation.inspected_companions.contains(companion) {
                return vec![CreationEvent::CreationRejected {
                    reason: "Inspect a companion before adopting it.".to_owned(),
                }];
            }
            vec![CreationEvent::CompanionChosen {
                companion: companion.clone(),
            }]
        }

        CreationCommand::RegisterWandCandidates { candidates } => {
            if let Some(events) = require_stage(creation, CreationStage::WandShop) {
                return events;
            }
            if candidates.is_empty() {
                return rejected("The wand trial needs at least one candidate.");
            }
            if candidates.iter().any(|candidate| {
                candidates
                    .iter()
                    .filter(|other| *other == candidate)
                    .count()
                    > 1
            }) {
                return rejected("The wand trial cannot repeat a candidate.");
            }
            vec![CreationEvent::WandCandidatesRegistered {
                candidates: candidates.clone(),
            }]
        }

        CreationCommand::ChooseWand { wand } => {
            if let Some(events) = require_stage(creation, CreationStage::WandShop) {
                return events;
            }
            if !creation.wand_candidates.contains(wand) {
                return vec![CreationEvent::CreationRejected {
                    reason: "That wand was not among the trial candidates.".to_owned(),
                }];
            }
            vec![CreationEvent::WandChosen { wand: wand.clone() }]
        }

        CreationCommand::AddTrait { trait_id } => {
            if let Some(events) = require_stage(creation, CreationStage::Traits) {
                return events;
            }
            if creation.draft.traits.contains(trait_id) {
                return vec![CreationEvent::CreationRejected {
                    reason: "Trait already selected.".to_owned(),
                }];
            }
            if creation.draft.traits.len() >= 2 {
                return vec![CreationEvent::CreationRejected {
                    reason: "Only two personality traits may be selected.".to_owned(),
                }];
            }
            vec![CreationEvent::TraitAdded {
                trait_id: trait_id.clone(),
            }]
        }

        CreationCommand::RemoveTrait { trait_id } => {
            if let Some(events) = require_stage(creation, CreationStage::Traits) {
                return events;
            }
            if !creation.draft.traits.contains(trait_id) {
                return vec![CreationEvent::CreationRejected {
                    reason: "Trait was not selected.".to_owned(),
                }];
            }
            vec![CreationEvent::TraitRemoved {
                trait_id: trait_id.clone(),
            }]
        }

        CreationCommand::AdvanceStage => {
            if creation.stage == CreationStage::Configured {
                return rejected("Configured steps require an active ruleset catalog.");
            }
            if let Some(reason) = stage_completion_problem(creation) {
                return rejected(reason);
            }
            match creation.stage.next() {
                Some(next) => vec![CreationEvent::StageAdvanced { stage: next }],
                None => rejected("Already at the final stage."),
            }
        }

        CreationCommand::GoBack if creation.stage == CreationStage::Configured => {
            rejected("Configured steps require an active ruleset catalog.")
        }

        CreationCommand::GoBack => match creation.stage.previous() {
            Some(previous) => vec![CreationEvent::StageReverted { stage: previous }],
            None => vec![CreationEvent::CreationRejected {
                reason: "Already at the first stage.".to_owned(),
            }],
        },

        CreationCommand::Confirm | CreationCommand::ConfirmCharacter => {
            if creation.stage != CreationStage::Review {
                return vec![CreationEvent::CreationRejected {
                    reason: "Character can only be confirmed from the review stage.".to_owned(),
                }];
            }
            let problems = creation.problems();
            if problems.is_empty() {
                vec![if matches!(command, CreationCommand::ConfirmCharacter) {
                    CreationEvent::CharacterCreated
                } else {
                    CreationEvent::CreationConfirmed
                }]
            } else {
                vec![CreationEvent::CreationRejected {
                    reason: format!("{} required choices are still missing.", problems.len()),
                }]
            }
        }
    }
}

/// Converts a rejected command into the event shape used by the reducer.
pub(super) fn rejected(reason: impl Into<String>) -> Vec<CreationEvent> {
    vec![CreationEvent::CreationRejected {
        reason: reason.into(),
    }]
}

/// Normalizes display names while retaining one trailing space for live editing.
fn normalize_name(input: &str, allow_trailing_space: bool) -> String {
    let has_trailing_space = input.chars().last().is_some_and(char::is_whitespace);
    let mut name = input
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            let Some(first) = chars.next() else {
                return String::new();
            };
            first
                .to_uppercase()
                .chain(chars.flat_map(char::to_lowercase))
                .collect()
        })
        .collect::<Vec<_>>()
        .join(" ");
    if allow_trailing_space && has_trailing_space && !name.is_empty() {
        name.push(' ');
    }
    name
}

/// Rejects a command that belongs to a different creation stage.
fn require_stage(
    creation: &CharacterCreationState,
    expected: CreationStage,
) -> Option<Vec<CreationEvent>> {
    (creation.stage != expected).then(|| {
        rejected(format!(
            "That choice is only available during the {expected:?} stage."
        ))
    })
}

/// Returns the first missing requirement for the current stage.
fn stage_completion_problem(creation: &CharacterCreationState) -> Option<&'static str> {
    match creation.stage {
        CreationStage::Identity if creation.draft.name.trim().is_empty() => {
            Some("Enter a name before continuing.")
        }
        CreationStage::Identity if creation.draft.pronouns.trim().is_empty() => {
            Some("Choose pronouns before continuing.")
        }
        CreationStage::Background if creation.draft.background.is_none() => {
            Some("Choose a background before continuing.")
        }
        CreationStage::Traits if creation.draft.traits.len() != 2 => {
            Some("Choose exactly two traits before continuing.")
        }
        CreationStage::CastingStyle if creation.draft.casting_style.is_none() => {
            Some("Choose a casting style before continuing.")
        }
        CreationStage::StudyInterest if creation.draft.study_interest.is_none() => {
            Some("Choose a field of study before continuing.")
        }
        CreationStage::MarketArrival if creation.draft.affiliation.is_none() => {
            Some("Choose an affiliation before continuing.")
        }
        CreationStage::EquipmentShop if creation.draft.equipment_package.is_none() => {
            Some("Choose an equipment package before continuing.")
        }
        CreationStage::CompanionShop if creation.draft.companion.is_none() => {
            Some("Adopt a companion before continuing.")
        }
        CreationStage::WandShop if creation.draft.wand.is_none() => {
            Some("Choose a wand before continuing.")
        }
        CreationStage::AbilityScores if creation.draft.ability_scores.is_none() => {
            Some("Confirm your ability scores before continuing.")
        }
        _ => None,
    }
}
