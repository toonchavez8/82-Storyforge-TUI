use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::{
    Ability, AbilityDefinition, AbilityScores, CastingStyle, CharacterAggregate,
    CharacterChoiceKind, CharacterError, CharacterIdentity, CharacterOptionDefinition, ContentId,
    CreationCategoryDefinition, CreationStepDefinition, CreationStepKind, DiceGroup, DiceRoll,
    DiceRollRequest, PlayerCharacter, ProficiencyDomain, RollMode, RulePredicate, RuleValue,
    RulesetCapabilities, RulesetCatalog, SpellSlotState, SpellcastingState,
    ability_adjustment_grants, ability_modifier, derive_character, eligible_bonus_spells,
    roll_dice,
};

/// Stages of the character creation prologue.
///
/// The player moves through these stages linearly, collecting choices, until
/// reaching `Review` and finally `Complete`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CreationStage {
    /// Ruleset-configured creation step.
    Configured,

    /// Name and pronouns.
    #[default]
    Identity,

    /// Background or origin choice.
    Background,

    /// Personality traits.
    Traits,

    /// Willpower, Technique, or Intellect.
    CastingStyle,

    /// Field of study.
    StudyInterest,

    /// Narrative transition to Lantern Row.
    MarketArrival,

    /// Choose the starting equipment package.
    EquipmentShop,

    /// Meet and choose a companion.
    CompanionShop,

    /// Try wands and select one.
    WandShop,

    /// Choose and assign ability scores.
    AbilityScores,

    /// Final validation before confirming.
    Review,

    /// Character creation is finished.
    Complete,
}

impl CreationStage {
    /// Returns the next stage in the prologue, if any.
    #[must_use]
    const fn next(self) -> Option<Self> {
        match self {
            Self::Identity => Some(Self::Background),
            Self::Background => Some(Self::Traits),
            Self::Traits => Some(Self::CastingStyle),
            Self::CastingStyle => Some(Self::StudyInterest),
            Self::StudyInterest => Some(Self::MarketArrival),
            Self::MarketArrival => Some(Self::EquipmentShop),
            Self::EquipmentShop => Some(Self::CompanionShop),
            Self::CompanionShop => Some(Self::WandShop),
            Self::WandShop => Some(Self::AbilityScores),
            Self::AbilityScores => Some(Self::Review),
            Self::Review => Some(Self::Complete),
            Self::Configured | Self::Complete => None,
        }
    }

    /// Returns the previous stage in the prologue, if any.
    #[must_use]
    const fn previous(self) -> Option<Self> {
        match self {
            Self::Configured | Self::Identity => None,
            Self::Background => Some(Self::Identity),
            Self::Traits => Some(Self::Background),
            Self::CastingStyle => Some(Self::Traits),
            Self::StudyInterest => Some(Self::CastingStyle),
            Self::MarketArrival => Some(Self::StudyInterest),
            Self::EquipmentShop => Some(Self::MarketArrival),
            Self::CompanionShop => Some(Self::EquipmentShop),
            Self::WandShop => Some(Self::CompanionShop),
            Self::AbilityScores => Some(Self::WandShop),
            Self::Review => Some(Self::AbilityScores),
            Self::Complete => Some(Self::Review),
        }
    }
}

/// Unfinished character choices held during creation.
///
/// Every field is optional because the player fills them in one at a time.
/// Only after the draft passes validation is it turned into a
/// [`PlayerCharacter`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterDraft {
    /// Character name.
    pub name: String,

    /// Character pronouns.
    pub pronouns: String,
    /// Optional age at creation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_years: Option<u16>,

    /// Selected background content ID.
    pub background: Option<ContentId>,

    /// Selected casting style.
    pub casting_style: Option<CastingStyle>,

    /// Method used to generate ability scores.
    pub ability_generation: Option<AbilityGenerationMethod>,

    /// Final assigned ability scores.
    pub ability_scores: Option<AbilityScores>,

    /// Field of study content ID.
    pub study_interest: Option<ContentId>,

    /// Affiliation preference content ID.
    pub affiliation: Option<ContentId>,

    /// Equipment package content ID.
    pub equipment_package: Option<ContentId>,

    /// Companion content ID.
    pub companion: Option<ContentId>,

    /// Wand content ID.
    pub wand: Option<ContentId>,

    /// Selected personality traits.
    pub traits: Vec<ContentId>,

    /// Selected skill proficiencies.
    pub skill_proficiencies: Vec<ContentId>,

    /// Ruleset-defined selections grouped by category ID.
    #[serde(default)]
    pub selections: BTreeMap<ContentId, Vec<ContentId>>,

    /// Flexible ability increases keyed by the pack option that granted them.
    #[serde(default)]
    pub ability_adjustments: BTreeMap<ContentId, Vec<ContentId>>,
}

/// State machine that tracks an in-progress character.
///
/// This struct can be serialized so creation can be saved and resumed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterCreationState {
    /// Current stage of the prologue.
    pub stage: CreationStage,

    /// Active index in the ruleset-configured creation sequence.
    #[serde(default)]
    pub configured_step: usize,

    /// Collected character choices.
    pub draft: CharacterDraft,

    /// Shops the player has already visited.
    pub visited_shops: BTreeSet<ContentId>,

    /// Companions the player has inspected before choosing.
    pub inspected_companions: BTreeSet<ContentId>,

    /// Wands available during the wand trial.
    pub wand_candidates: Vec<ContentId>,

    /// Seed used for deterministic candidate generation.
    pub candidate_seed: u64,

    /// Number of ability-roll generations already consumed by this draft.
    pub roll_nonce: u64,

    /// Methods visited in order. Each method can be visited at most twice.
    pub ability_method_history: Vec<AbilityGenerationMethod>,

    /// Scores generated by the digital-roll method.
    pub ability_rolls: Vec<u8>,

    /// Roll indices assigned to Strength through Charisma.
    pub assigned_rolls: [Option<usize>; 6],

    /// Working values for the point-buy method.
    pub point_buy_scores: AbilityScores,
}

impl CharacterCreationState {
    /// Creates a fresh character creation state.
    ///
    /// The `candidate_seed` makes wand candidate generation reproducible.
    #[must_use]
    pub fn new(candidate_seed: u64) -> Self {
        Self {
            stage: CreationStage::Identity,
            configured_step: 0,
            draft: CharacterDraft::default(),
            visited_shops: BTreeSet::new(),
            inspected_companions: BTreeSet::new(),
            wand_candidates: Vec::new(),
            candidate_seed,
            roll_nonce: 0,
            ability_method_history: Vec::new(),
            ability_rolls: Vec::new(),
            assigned_rolls: [None; 6],
            point_buy_scores: AbilityScores::point_buy_default(),
        }
    }

    /// Creates a creation state with a fresh runtime seed.
    #[must_use]
    pub fn new_random() -> Self {
        Self::new(rand::rng().next_u64())
    }

    /// Returns every problem currently preventing confirmation.
    ///
    /// The list is empty once the draft is complete enough to build a
    /// [`PlayerCharacter`].
    #[must_use]
    pub fn problems(&self) -> Vec<CharacterProblem> {
        let mut problems = Vec::new();
        let visible_name_length = self.draft.name.trim().chars().count();

        if !(1..=32).contains(&visible_name_length) {
            problems.push(CharacterProblem::new(
                "name",
                "Enter a name containing 1 to 32 characters.",
            ));
        }
        if self.draft.pronouns.trim().is_empty() {
            problems.push(CharacterProblem::new(
                "pronouns",
                "Choose or enter the character's pronouns.",
            ));
        }
        if self.draft.background.is_none() {
            problems.push(CharacterProblem::new("background", "Choose a background."));
        }
        if self.draft.traits.len() != 2 {
            problems.push(CharacterProblem::new(
                "traits",
                "Choose exactly two personality traits.",
            ));
        }
        if self.draft.casting_style.is_none() {
            problems.push(CharacterProblem::new(
                "casting_style",
                "Choose Willpower, Technique, or Intellect.",
            ));
        }
        if self.draft.ability_scores.is_none() {
            problems.push(CharacterProblem::new(
                "ability_scores",
                "Choose and assign your ability scores.",
            ));
        }
        for (field, value, message) in [
            (
                "study_interest",
                &self.draft.study_interest,
                "Choose a field of study.",
            ),
            (
                "affiliation",
                &self.draft.affiliation,
                "Choose an affiliation preference.",
            ),
            (
                "equipment_package",
                &self.draft.equipment_package,
                "Collect an equipment package.",
            ),
            (
                "companion",
                &self.draft.companion,
                "Choose a pet or familiar.",
            ),
            ("wand", &self.draft.wand, "Complete a wand trial."),
        ] {
            if value.is_none() {
                problems.push(CharacterProblem::new(field, message));
            }
        }

        problems
    }
}

/// Method used to generate the six ability scores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AbilityGenerationMethod {
    /// Roll four six-sided dice and drop the lowest die for each score.
    DigitalRoll,

    /// Spend up to 27 points on scores from 8 through 15.
    PointBuy,
}

/// Campaign-owned IDs available to the creation reducer.
///
/// The content crate owns the full definitions and descriptions. Core only
/// needs borrowed IDs to reject choices that do not belong to the active pack.
#[derive(Debug, Clone, Copy, Default)]
pub struct CreationCatalog<'a> {
    /// Ordered ruleset-configured creation screens.
    pub steps: &'a [CreationStepDefinition],
    /// Ruleset creation categories referenced by configured screens.
    pub categories: &'a [CreationCategoryDefinition],
    /// Ruleset options referenced by configured categories.
    pub options: &'a [CharacterOptionDefinition],
    /// Ruleset-defined abilities available for flexible increases.
    pub abilities: &'a [AbilityDefinition],
    /// Ruleset features referenced by selected options.
    pub features: &'a [crate::FeatureDefinition],
    /// Valid background IDs.
    pub backgrounds: &'a [ContentId],
    /// Valid trait IDs.
    pub traits: &'a [ContentId],
    /// Casting styles exposed by the active pack.
    pub casting_styles: &'a [CastingStyle],
    /// Valid study IDs.
    pub study_interests: &'a [ContentId],
    /// Valid affiliation IDs.
    pub affiliations: &'a [ContentId],
    /// Valid equipment package IDs.
    pub equipment_packages: &'a [ContentId],
    /// Valid companion IDs.
    pub companions: &'a [ContentId],
    /// Valid wand IDs.
    pub wands: &'a [ContentId],
}

impl CreationCatalog<'_> {
    /// Returns an empty catalog for tests and campaign-less bootstrap screens.
    #[must_use]
    pub const fn empty() -> CreationCatalog<'static> {
        CreationCatalog {
            steps: &[],
            categories: &[],
            options: &[],
            abilities: &[],
            features: &[],
            backgrounds: &[],
            traits: &[],
            casting_styles: &[],
            study_interests: &[],
            affiliations: &[],
            equipment_packages: &[],
            companions: &[],
            wands: &[],
        }
    }
}

/// Description of one missing or invalid draft field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterProblem {
    /// Stable field identifier.
    pub field: &'static str,

    /// Human-readable explanation.
    pub message: String,
}

impl CharacterProblem {
    /// Creates a new problem.
    #[must_use]
    pub fn new(field: &'static str, message: impl Into<String>) -> Self {
        Self {
            field,
            message: message.into(),
        }
    }
}

/// Result of successfully finishing character creation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreationOutcome {
    /// The finished player character.
    pub character: PlayerCharacter,

    /// Scene where the game should start after creation.
    pub opening_scene: ContentId,
}

/// Completed legacy projection and authoritative ruleset character aggregate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfiguredCreationOutcome {
    /// Compatibility character used by gameplay systems still under migration.
    pub character: PlayerCharacter,
    /// Authoritative ruleset-driven character source state.
    pub aggregate: CharacterAggregate,
    /// Scene where play begins.
    pub opening_scene: ContentId,
}

/// A player action during character creation.
///
/// Commands represent intent. They are validated and turned into
/// [`CreationEvent`]s before the draft is mutated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CreationCommand {
    /// Select one option from the active configured category.
    ChooseConfiguredOption {
        /// Category being changed.
        category: ContentId,
        /// Selected option.
        option: ContentId,
    },

    /// Remove one option from the active configured category.
    RemoveConfiguredOption {
        /// Category being changed.
        category: ContentId,
        /// Removed option.
        option: ContentId,
    },

    /// Assign one pack-granted ability increase.
    ChooseAbilityAdjustment {
        /// Option or feature that granted the increase.
        source: ContentId,
        /// Ability receiving the increase.
        ability: ContentId,
    },

    /// Remove one pack-granted ability increase.
    RemoveAbilityAdjustment {
        /// Option or feature that granted the increase.
        source: ContentId,
        /// Ability losing the increase.
        ability: ContentId,
    },

    /// Set the character name.
    SetName {
        /// Raw name entered by the player.
        name: String,
    },

    /// Updates the name editor without committing the identity step.
    EditName {
        /// Current contents of the name editor.
        name: String,
    },

    /// Remove the last character from the name field.
    ClearName,

    /// Set or clear the optional starting age.
    SetAge {
        /// Starting age in years.
        years: Option<u16>,
    },
    /// Set the character pronouns.
    SetPronouns {
        /// Raw pronouns entered by the player.
        pronouns: String,
    },

    /// Choose a background.
    ChooseBackground {
        /// Background content ID.
        background: ContentId,
    },

    /// Choose a casting style.
    ChooseCastingStyle {
        /// Selected casting style.
        style: CastingStyle,
    },

    /// Choose a field of study.
    ChooseStudyInterest {
        /// Study interest content ID.
        interest: ContentId,
    },

    /// Choose digital rolling or point buy.
    ChooseAbilityMethod {
        /// The selected score-generation method.
        method: AbilityGenerationMethod,
    },

    /// Generate six deterministic 4d6-drop-lowest scores.
    RollAbilityScores,

    /// Reroll one generated score while it remains below 8.
    RerollLowScore {
        /// Index in the generated score pool.
        roll_index: usize,
    },

    /// Assign one generated score to an ability.
    AssignRolledScore {
        /// Ability receiving the score.
        ability: Ability,
        /// Index in the generated score pool.
        roll_index: usize,
    },

    /// Move one point-buy score by one point.
    AdjustPointBuy {
        /// Ability being edited.
        ability: Ability,
        /// Direction of change, normally `-1` or `1`.
        delta: i8,
    },

    /// Confirm the ability-score method and values.
    ConfirmAbilityScores,

    /// Choose an affiliation.
    ChooseAffiliation {
        /// Affiliation content ID.
        affiliation: ContentId,
    },

    /// Choose an equipment package.
    ChooseEquipmentPackage {
        /// Equipment package content ID.
        package: ContentId,
    },

    /// Inspect a companion before choosing.
    InspectCompanion {
        /// Companion content ID.
        companion: ContentId,
    },

    /// Choose a companion.
    ChooseCompanion {
        /// Companion content ID.
        companion: ContentId,
    },

    /// Register the wand candidates available for trial.
    RegisterWandCandidates {
        /// Candidate wand content IDs.
        candidates: Vec<ContentId>,
    },

    /// Choose a wand.
    ChooseWand {
        /// Wand content ID.
        wand: ContentId,
    },

    /// Add a personality trait.
    AddTrait {
        /// Trait content ID.
        trait_id: ContentId,
    },

    /// Remove a personality trait.
    RemoveTrait {
        /// Trait content ID.
        trait_id: ContentId,
    },

    /// Move to the next creation stage.
    AdvanceStage,

    /// Move to the previous creation stage.
    GoBack,

    /// Attempt to finish character creation.
    Confirm,

    /// Confirm the reviewed draft and create the player character.
    ConfirmCharacter,
}

/// A change that occurred during character creation.
///
/// Events are applied to [`CharacterCreationState`] by
/// [`apply_creation_events`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CreationEvent {
    /// A ruleset-configured option was selected.
    ConfiguredOptionSelected {
        /// Category containing the option.
        category: ContentId,
        /// Selected option.
        option: ContentId,
    },

    /// A ruleset-configured option was removed.
    ConfiguredOptionRemoved {
        /// Category containing the option.
        category: ContentId,
        /// Removed option.
        option: ContentId,
    },

    /// A flexible ability increase was assigned.
    AbilityAdjustmentChosen {
        /// Option or feature that granted the increase.
        source: ContentId,
        /// Ability receiving the increase.
        ability: ContentId,
    },

    /// A flexible ability increase was removed.
    AbilityAdjustmentRemoved {
        /// Option or feature that granted the increase.
        source: ContentId,
        /// Ability losing the increase.
        ability: ContentId,
    },

    /// The active ruleset-configured step changed.
    ConfiguredStepChanged {
        /// New index in the configured step sequence.
        index: usize,
    },

    /// Name was accepted.
    NameSet {
        /// Normalized name.
        name: String,
    },

    /// The name field became empty while the player edited it.
    NameCleared,

    /// The optional starting age changed.
    AgeSet {
        /// Starting age in years.
        years: Option<u16>,
    },
    /// Pronouns were accepted.
    PronounsSet {
        /// Normalized pronouns.
        pronouns: String,
    },

    /// Background was chosen.
    BackgroundChosen {
        /// Background content ID.
        background: ContentId,
    },

    /// Casting style was chosen.
    CastingStyleChosen {
        /// Selected casting style.
        style: CastingStyle,
    },

    /// Field of study was chosen.
    StudyInterestChosen {
        /// Study interest content ID.
        interest: ContentId,
    },

    /// Ability generation method was chosen.
    AbilityMethodChosen {
        /// Selected method.
        method: AbilityGenerationMethod,
    },

    /// A complete dice result emitted before its creation consequence.
    DiceRolled {
        /// Every face and modifier shown in the dice tray.
        roll: Box<DiceRoll>,
    },

    /// Digital scores were generated.
    AbilityScoresRolled {
        /// Six generated scores.
        scores: Vec<u8>,
    },

    /// One generated score below 8 was rerolled.
    AbilityScoreRerolled {
        /// Index in the generated score pool.
        roll_index: usize,
        /// Replacement score.
        score: u8,
    },

    /// One generated score was assigned.
    RolledScoreAssigned {
        /// Ability receiving the score.
        ability: Ability,
        /// Index in the generated score pool.
        roll_index: usize,
    },

    /// A point-buy score changed.
    PointBuyAdjusted {
        /// Ability being edited.
        ability: Ability,
        /// New score.
        score: u8,
    },

    /// Ability scores passed their final creation validation.
    AbilityScoresConfirmed {
        /// Final ability scores.
        scores: AbilityScores,
    },

    /// Affiliation was chosen.
    AffiliationChosen {
        /// Affiliation content ID.
        affiliation: ContentId,
    },

    /// Equipment package was chosen.
    EquipmentPackageChosen {
        /// Equipment package content ID.
        package: ContentId,
    },

    /// A companion was inspected.
    CompanionInspected {
        /// Companion content ID.
        companion: ContentId,
    },

    /// A companion was chosen.
    CompanionChosen {
        /// Companion content ID.
        companion: ContentId,
    },

    /// Wand candidates were registered.
    WandCandidatesRegistered {
        /// Candidate wand content IDs.
        candidates: Vec<ContentId>,
    },

    /// A wand was chosen.
    WandChosen {
        /// Wand content ID.
        wand: ContentId,
    },

    /// A personality trait was added.
    TraitAdded {
        /// Trait content ID.
        trait_id: ContentId,
    },

    /// A personality trait was removed.
    TraitRemoved {
        /// Trait content ID.
        trait_id: ContentId,
    },

    /// The prologue advanced to a new stage.
    StageAdvanced {
        /// New stage.
        stage: CreationStage,
    },

    /// The prologue reverted to a previous stage.
    StageReverted {
        /// New stage.
        stage: CreationStage,
    },

    /// The draft passed final validation.
    CreationConfirmed,

    /// A reviewed character was created and the prologue is complete.
    CharacterCreated,

    /// A command could not be processed.
    CreationRejected {
        /// Human-readable reason.
        reason: String,
    },
}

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
fn rejected(reason: impl Into<String>) -> Vec<CreationEvent> {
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

/// Applies campaign catalog membership checks to an otherwise valid command.
#[must_use]
pub fn handle_creation_command_with_catalog(
    creation: &CharacterCreationState,
    command: &CreationCommand,
    catalog: CreationCatalog<'_>,
) -> Vec<CreationEvent> {
    if !catalog.steps.is_empty() && creation.stage == CreationStage::Configured {
        return handle_configured_command(creation, command, catalog);
    }

    let events = handle_creation_command(creation, command);
    if events
        .iter()
        .any(|event| matches!(event, CreationEvent::CreationRejected { .. }))
    {
        return events;
    }

    let invalid = match command {
        CreationCommand::ChooseBackground { background } => {
            (!catalog.backgrounds.contains(background)).then_some("background")
        }
        CreationCommand::ChooseCastingStyle { style } => {
            (!catalog.casting_styles.contains(style)).then_some("casting style")
        }
        CreationCommand::ChooseStudyInterest { interest } => {
            (!catalog.study_interests.contains(interest)).then_some("field of study")
        }
        CreationCommand::ChooseAffiliation { affiliation } => {
            (!catalog.affiliations.contains(affiliation)).then_some("affiliation")
        }
        CreationCommand::ChooseEquipmentPackage { package } => {
            (!catalog.equipment_packages.contains(package)).then_some("equipment package")
        }
        CreationCommand::InspectCompanion { companion }
        | CreationCommand::ChooseCompanion { companion } => {
            (!catalog.companions.contains(companion)).then_some("companion")
        }
        CreationCommand::RegisterWandCandidates { candidates } => candidates
            .iter()
            .find(|candidate| !catalog.wands.contains(candidate))
            .map(|_| "wand candidate"),
        CreationCommand::ChooseWand { wand } => (!catalog.wands.contains(wand)).then_some("wand"),
        CreationCommand::AddTrait { trait_id } | CreationCommand::RemoveTrait { trait_id } => {
            (!catalog.traits.contains(trait_id)).then_some("trait")
        }
        _ => None,
    };

    invalid.map_or(events, |kind| {
        rejected(format!("That {kind} is not in the active catalog."))
    })
}

/// Handles one command while a ruleset-configured creation step is active.
#[expect(
    clippy::too_many_lines,
    reason = "configured creation dispatch keeps each serializable command explicit"
)]
fn handle_configured_command(
    creation: &CharacterCreationState,
    command: &CreationCommand,
    catalog: CreationCatalog<'_>,
) -> Vec<CreationEvent> {
    let Some(step) = catalog.steps.get(creation.configured_step) else {
        return rejected("The active creation step is not in the ruleset catalog.");
    };
    if !creation_step_is_available(creation, step, catalog.options, catalog.features) {
        return rejected("This creation step's prerequisites are not satisfied.");
    }

    match command {
        CreationCommand::ChooseConfiguredOption { category, option } => {
            let Some(definition) = configured_category(step, catalog.categories) else {
                return rejected("This creation step does not accept a ruleset option.");
            };
            if &definition.id != category || !definition.options.contains(option) {
                return rejected("That option is not part of the active creation step.");
            }
            if !definition.prerequisites.iter().all(|predicate| {
                creation_predicate_matches(creation, predicate, catalog.options, catalog.features)
            }) {
                return rejected("This choice category's prerequisites are not satisfied.");
            }
            let Some(option_definition) = catalog
                .options
                .iter()
                .find(|candidate| &candidate.id == option && candidate.category == *category)
            else {
                return rejected("That option is not defined by the active ruleset.");
            };
            if !creation_option_prerequisites_match(
                creation,
                option_definition,
                catalog.options,
                catalog.features,
            ) {
                return rejected("That option's prerequisites are not satisfied.");
            }
            let selected = creation
                .draft
                .selections
                .get(category)
                .cloned()
                .unwrap_or_default();
            if selected.contains(option) {
                return rejected("That option is already selected.");
            }
            let mut events = Vec::new();
            if definition.maximum == 1 {
                events.extend(selected.into_iter().map(|option| {
                    CreationEvent::ConfiguredOptionRemoved {
                        category: category.clone(),
                        option,
                    }
                }));
            } else if selected.len() >= usize::from(definition.maximum) {
                return rejected(format!(
                    "Choose no more than {} options for {}.",
                    definition.maximum, definition.title
                ));
            }
            events.push(CreationEvent::ConfiguredOptionSelected {
                category: category.clone(),
                option: option.clone(),
            });
            events.extend(invalid_option_removal_events(creation, &events, catalog));
            events
        }
        CreationCommand::ChooseAbilityAdjustment { source, ability } => {
            if !matches!(step.kind, CreationStepKind::AbilityAdjustments) {
                return rejected("Ability increases are not available during this step.");
            }
            let rules_catalog = RulesetCatalog {
                abilities: catalog.abilities.to_vec(),
                features: catalog.features.to_vec(),
                options: catalog.options.to_vec(),
                ..RulesetCatalog::default()
            };
            let Some(grant) = ability_adjustment_grants(&creation.draft.selections, &rules_catalog)
                .into_iter()
                .find(|grant| grant.source == *source)
            else {
                return rejected("That ability-increase grant is not active.");
            };
            if !catalog
                .abilities
                .iter()
                .any(|candidate| &candidate.id == ability)
            {
                return rejected("That ability is not defined by the active ruleset.");
            }
            if !grant.allowed_abilities.is_empty() && !grant.allowed_abilities.contains(ability) {
                return rejected("That ability is not eligible for this increase.");
            }
            let selected = creation
                .draft
                .ability_adjustments
                .get(source)
                .cloned()
                .unwrap_or_default();
            if selected.len() >= usize::from(grant.count) {
                return rejected("All increases from that grant are already assigned.");
            }
            vec![CreationEvent::AbilityAdjustmentChosen {
                source: source.clone(),
                ability: ability.clone(),
            }]
        }
        CreationCommand::RemoveAbilityAdjustment { source, ability } => {
            if !matches!(step.kind, CreationStepKind::AbilityAdjustments) {
                return rejected("Ability increases are not available during this step.");
            }
            let Some(selected) = creation.draft.ability_adjustments.get(source) else {
                return rejected("That ability increase has not been assigned.");
            };
            if !selected.contains(ability) {
                return rejected("That ability increase has not been assigned.");
            }
            vec![CreationEvent::AbilityAdjustmentRemoved {
                source: source.clone(),
                ability: ability.clone(),
            }]
        }
        CreationCommand::RemoveConfiguredOption { category, option } => {
            let Some(definition) = configured_category(step, catalog.categories) else {
                return rejected("This creation step does not accept a ruleset option.");
            };
            if &definition.id != category
                || !creation
                    .draft
                    .selections
                    .get(category)
                    .is_some_and(|selected| selected.contains(option))
            {
                return rejected("That option is not selected in the active creation step.");
            }
            let mut events = vec![CreationEvent::ConfiguredOptionRemoved {
                category: category.clone(),
                option: option.clone(),
            }];
            events.extend(invalid_option_removal_events(creation, &events, catalog));
            events
        }
        CreationCommand::AdvanceStage => {
            if let Some(reason) = configured_step_problem(creation, step, catalog) {
                return rejected(reason);
            }
            let Some(next) = ((creation.configured_step + 1)..catalog.steps.len()).find(|index| {
                creation_step_is_available(
                    creation,
                    &catalog.steps[*index],
                    catalog.options,
                    catalog.features,
                )
            }) else {
                return rejected("Already at the final configured step.");
            };
            vec![CreationEvent::ConfiguredStepChanged { index: next }]
        }
        CreationCommand::GoBack => {
            let Some(previous) = (0..creation.configured_step).rev().find(|index| {
                creation_step_is_available(
                    creation,
                    &catalog.steps[*index],
                    catalog.options,
                    catalog.features,
                )
            }) else {
                return rejected("Already at the first configured step.");
            };
            vec![CreationEvent::ConfiguredStepChanged { index: previous }]
        }
        CreationCommand::Confirm | CreationCommand::ConfirmCharacter => {
            if !matches!(step.kind, CreationStepKind::Review) {
                return rejected("Character can only be confirmed from the review step.");
            }
            let problems = configured_creation_problems(creation, catalog);
            if problems.is_empty() {
                vec![if matches!(command, CreationCommand::ConfirmCharacter) {
                    CreationEvent::CharacterCreated
                } else {
                    CreationEvent::CreationConfirmed
                }]
            } else {
                rejected(format!(
                    "{} required choices are still missing.",
                    problems.len()
                ))
            }
        }
        _ => {
            let mut adapted = creation.clone();
            adapted.stage = match step.kind {
                CreationStepKind::Identity => CreationStage::Identity,
                CreationStepKind::AbilityScores => CreationStage::AbilityScores,
                CreationStepKind::Review
                | CreationStepKind::Category(_)
                | CreationStepKind::AbilityAdjustments => {
                    return rejected("That action is not available in this creation step.");
                }
            };
            handle_creation_command(&adapted, command)
        }
    }
}

/// Evaluates one ruleset prerequisite against a character-creation draft.
#[must_use]
pub fn creation_predicate_matches(
    creation: &CharacterCreationState,
    predicate: &RulePredicate,
    options: &[CharacterOptionDefinition],
    features: &[crate::FeatureDefinition],
) -> bool {
    creation_predicate_matches_excluding(creation, predicate, options, features, None)
}

fn creation_predicate_matches_excluding(
    creation: &CharacterCreationState,
    predicate: &RulePredicate,
    options: &[CharacterOptionDefinition],
    features: &[crate::FeatureDefinition],
    excluded_option: Option<&ContentId>,
) -> bool {
    match predicate {
        RulePredicate::HasOption(option) => creation
            .draft
            .selections
            .values()
            .flatten()
            .any(|selected| selected == option && excluded_option != Some(selected)),
        RulePredicate::MinimumAbility { ability, score } => creation
            .draft
            .ability_scores
            .as_ref()
            .and_then(|scores| match ability.as_str() {
                "core.ability.strength" => Some(scores.strength),
                "core.ability.dexterity" => Some(scores.dexterity),
                "core.ability.constitution" => Some(scores.constitution),
                "core.ability.intelligence" => Some(scores.intelligence),
                "core.ability.wisdom" => Some(scores.wisdom),
                "core.ability.charisma" => Some(scores.charisma),
                _ => None,
            })
            .is_some_and(|value| i16::from(value) >= *score),
        RulePredicate::MinimumLevel(level) => *level <= 1,
        RulePredicate::HasFeature(feature) => creation
            .draft
            .selections
            .values()
            .flatten()
            .filter_map(|selected| {
                (excluded_option != Some(selected))
                    .then(|| options.iter().find(|option| &option.id == selected))
                    .flatten()
            })
            .any(|option| {
                option.features.contains(feature)
                    || option.effects.iter().any(|effect| {
                        matches!(effect, crate::AtomicEffect::GrantFeature(granted) if granted == feature)
                    })
            }),
        RulePredicate::HasSkillProficiency(id)
        | RulePredicate::HasToolProficiency(id)
        | RulePredicate::HasArmorProficiency(id)
        | RulePredicate::HasLanguageProficiency(id) => {
            let domain = match predicate {
                RulePredicate::HasSkillProficiency(_) => crate::ProficiencyDomain::Skill,
                RulePredicate::HasToolProficiency(_) => crate::ProficiencyDomain::Tool,
                RulePredicate::HasArmorProficiency(_) => crate::ProficiencyDomain::Armor,
                _ => crate::ProficiencyDomain::Language,
            };
            creation.draft.selections.values().flatten()
                .filter(|selected| excluded_option != Some(*selected))
                .filter_map(|selected| options.iter().find(|option| &option.id == selected))
                .any(|option| option_grants_proficiency(option, domain, id, features))
        }
        RulePredicate::All(predicates) => predicates
            .iter()
            .all(|predicate| {
                creation_predicate_matches_excluding(
                    creation,
                    predicate,
                    options,
                    features,
                    excluded_option,
                )
            }),
        RulePredicate::Any(predicates) => predicates
            .iter()
            .any(|predicate| {
                creation_predicate_matches_excluding(
                    creation,
                    predicate,
                    options,
                    features,
                    excluded_option,
                )
            }),
        RulePredicate::Not(predicate) => {
            !creation_predicate_matches_excluding(
                creation,
                predicate,
                options,
                features,
                excluded_option,
            )
        }
    }
}

/// Evaluates an option's prerequisites without treating its own effects as prior choices.
///
/// A selected option may grant the very proficiency that its prerequisite says
/// must not already be present. Excluding that option while evaluating its own
/// prerequisites keeps it valid while still checking every other selection.
#[must_use]
pub fn creation_option_prerequisites_match(
    creation: &CharacterCreationState,
    option: &CharacterOptionDefinition,
    options: &[CharacterOptionDefinition],
    features: &[crate::FeatureDefinition],
) -> bool {
    option.prerequisites.iter().all(|predicate| {
        creation_predicate_matches_excluding(
            creation,
            predicate,
            options,
            features,
            Some(&option.id),
        )
    })
}

/// Returns whether a configured creation step applies to the current draft.
#[must_use]
pub fn creation_step_is_available(
    creation: &CharacterCreationState,
    step: &CreationStepDefinition,
    options: &[CharacterOptionDefinition],
    features: &[crate::FeatureDefinition],
) -> bool {
    step.prerequisites
        .iter()
        .all(|predicate| creation_predicate_matches(creation, predicate, options, features))
}

fn invalid_option_removal_events(
    creation: &CharacterCreationState,
    planned_events: &[CreationEvent],
    catalog: CreationCatalog<'_>,
) -> Vec<CreationEvent> {
    let mut simulated = creation.clone();
    apply_creation_events(&mut simulated, planned_events);
    let mut removals = Vec::new();

    loop {
        let invalid = simulated
            .draft
            .selections
            .iter()
            .flat_map(|(category, selected)| {
                let step_available = catalog
                    .steps
                    .iter()
                    .find(|step| matches!(&step.kind, CreationStepKind::Category(id) if id == category))
                    .is_none_or(|step| creation_step_is_available(&simulated, step, catalog.options, catalog.features));
                let simulated = &simulated;
                selected.iter().filter_map(move |selected_id| {
                    let option = catalog.options.iter().find(|option| &option.id == selected_id)?;
                    (!step_available || !creation_option_prerequisites_match(simulated, option, catalog.options, catalog.features))
                        .then(|| CreationEvent::ConfiguredOptionRemoved {
                            category: category.clone(),
                            option: selected_id.clone(),
                        })
                })
            })
            .collect::<Vec<_>>();
        if invalid.is_empty() {
            break;
        }
        apply_creation_events(&mut simulated, &invalid);
        removals.extend(invalid);
    }
    removals
}

fn option_grants_proficiency(
    option: &CharacterOptionDefinition,
    domain: crate::ProficiencyDomain,
    id: &ContentId,
    features: &[crate::FeatureDefinition],
) -> bool {
    let grants = |effect: &crate::AtomicEffect| {
        matches!(
            effect,
            crate::AtomicEffect::GrantProficiency { domain: granted, id: proficiency }
                if *granted == domain && proficiency == id
        )
    };
    option.effects.iter().any(grants)
        || option
            .features
            .iter()
            .chain(option.effects.iter().filter_map(|effect| match effect {
                crate::AtomicEffect::GrantFeature(feature) => Some(feature),
                _ => None,
            }))
            .filter_map(|id| features.iter().find(|feature| &feature.id == id))
            .any(|feature| feature.effects.iter().any(grants))
}

fn configured_category<'a>(
    step: &CreationStepDefinition,
    categories: &'a [CreationCategoryDefinition],
) -> Option<&'a CreationCategoryDefinition> {
    let CreationStepKind::Category(category_id) = &step.kind else {
        return None;
    };
    categories
        .iter()
        .find(|category| category.id == *category_id)
}

fn configured_step_problem(
    creation: &CharacterCreationState,
    step: &CreationStepDefinition,
    catalog: CreationCatalog<'_>,
) -> Option<String> {
    if !creation_step_is_available(creation, step, catalog.options, catalog.features) {
        return None;
    }
    match &step.kind {
        CreationStepKind::Category(_) => {
            let category = configured_category(step, catalog.categories)?;
            let count = creation
                .draft
                .selections
                .get(&category.id)
                .map_or(0, Vec::len);
            let minimum = category.creation_minimum.unwrap_or(category.minimum);
            (!(usize::from(minimum)..=usize::from(category.maximum)).contains(&count)).then(|| {
                format!(
                    "Choose between {} and {} options for {} before continuing.",
                    minimum, category.maximum, category.title
                )
            })
        }
        CreationStepKind::Identity if creation.draft.name.trim().is_empty() => {
            Some("Enter a name before continuing.".to_owned())
        }
        CreationStepKind::Identity if creation.draft.pronouns.trim().is_empty() => {
            Some("Choose pronouns before continuing.".to_owned())
        }
        CreationStepKind::AbilityScores if creation.draft.ability_scores.is_none() => {
            Some("Confirm your ability scores before continuing.".to_owned())
        }
        CreationStepKind::AbilityAdjustments => ability_adjustment_grants(
            &creation.draft.selections,
            &RulesetCatalog {
                abilities: catalog.abilities.to_vec(),
                features: catalog.features.to_vec(),
                options: catalog.options.to_vec(),
                ..RulesetCatalog::default()
            },
        )
        .into_iter()
        .find_map(|grant| {
            let count = creation
                .draft
                .ability_adjustments
                .get(&grant.source)
                .map_or(0, Vec::len);
            (count != usize::from(grant.count)).then(|| {
                format!(
                    "Assign {} ability increase(s) from {} before continuing.",
                    usize::from(grant.count).saturating_sub(count),
                    grant.source
                )
            })
        }),
        CreationStepKind::Identity | CreationStepKind::AbilityScores | CreationStepKind::Review => {
            None
        }
    }
}

/// Returns every missing value in a ruleset-configured creation flow.
#[must_use]
pub fn configured_creation_problems(
    creation: &CharacterCreationState,
    catalog: CreationCatalog<'_>,
) -> Vec<CharacterProblem> {
    let mut problems = catalog
        .steps
        .iter()
        .filter(|step| {
            creation_step_is_available(creation, step, catalog.options, catalog.features)
        })
        .filter_map(|step| configured_step_problem(creation, step, catalog))
        .map(|message| CharacterProblem::new("configured_step", message))
        .collect::<Vec<_>>();

    for (category, selected) in &creation.draft.selections {
        for selected_id in selected {
            let Some(option) = catalog
                .options
                .iter()
                .find(|option| &option.id == selected_id && &option.category == category)
            else {
                problems.push(CharacterProblem::new(
                    "configured_option",
                    format!("A selected option in {category} is no longer available."),
                ));
                continue;
            };
            if !creation_option_prerequisites_match(
                creation,
                option,
                catalog.options,
                catalog.features,
            ) {
                problems.push(CharacterProblem::new(
                    "configured_option",
                    format!(
                        "The selected option {} no longer meets its prerequisites.",
                        option.title
                    ),
                ));
            }
        }
    }
    problems
}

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

/// Validates the draft and builds a permanent [`PlayerCharacter`].
///
/// # Errors
///
/// Returns [`CharacterError`] when the draft is incomplete or contains invalid
/// values.
pub fn complete_character(
    state: &CharacterCreationState,
    opening_scene: ContentId,
) -> Result<CreationOutcome, CharacterError> {
    if state.stage != CreationStage::Complete {
        return Err(CharacterError::MissingField("creation not confirmed"));
    }

    let problems = state.problems();
    if !problems.is_empty() {
        return Err(CharacterError::MissingField("draft has problems"));
    }

    let casting_style = state
        .draft
        .casting_style
        .ok_or(CharacterError::MissingField("casting_style"))?;
    let casting_ability = casting_style.casting_ability();

    let abilities = state
        .draft
        .ability_scores
        .clone()
        .ok_or(CharacterError::MissingField("ability_scores"))?;
    abilities.validate()?;

    let constitution_modifier = ability_modifier(abilities.constitution);
    let hp = i32::from(8 + constitution_modifier);

    let mut slots = [SpellSlotState {
        remaining: 0,
        maximum: 0,
    }; 9];
    slots[0] = SpellSlotState {
        remaining: 2,
        maximum: 2,
    };

    let character = PlayerCharacter {
        name: state.draft.name.clone(),
        pronouns: state.draft.pronouns.clone(),
        level: 1,
        experience: 0,
        abilities,
        background: state
            .draft
            .background
            .clone()
            .ok_or(CharacterError::MissingField("background"))?,
        casting_style,
        study_interest: state
            .draft
            .study_interest
            .clone()
            .ok_or(CharacterError::MissingField("study_interest"))?,
        affiliation: state
            .draft
            .affiliation
            .clone()
            .ok_or(CharacterError::MissingField("affiliation"))?,
        equipment_package: state
            .draft
            .equipment_package
            .clone()
            .ok_or(CharacterError::MissingField("equipment_package"))?,
        wand: state
            .draft
            .wand
            .clone()
            .ok_or(CharacterError::MissingField("wand"))?,
        companion: state
            .draft
            .companion
            .clone()
            .ok_or(CharacterError::MissingField("companion"))?,
        traits: state.draft.traits.clone(),
        skill_proficiencies: state.draft.skill_proficiencies.clone(),
        hp,
        spellcasting: SpellcastingState {
            casting_ability,
            known_cantrips: Vec::new(),
            known_spells: Vec::new(),
            prepared_spells: Vec::new(),
            slots,
        },
    };

    Ok(CreationOutcome {
        character,
        opening_scene,
    })
}

/// Builds both character representations from ruleset-configured selections.
///
/// # Errors
///
/// Returns a [`CharacterError`] when creation is not confirmed, a required
/// category is absent, or the selected rules cannot build a valid aggregate.
#[expect(
    clippy::too_many_lines,
    reason = "completion assembles the generic aggregate and compatibility projection together"
)]
pub fn complete_configured_character(
    state: &CharacterCreationState,
    ruleset_id: ContentId,
    ruleset_fingerprint: String,
    catalog: &RulesetCatalog,
    capabilities: &RulesetCapabilities,
    opening_scene: ContentId,
) -> Result<ConfiguredCreationOutcome, CharacterError> {
    if state.stage != CreationStage::Complete {
        return Err(CharacterError::MissingField("creation not confirmed"));
    }
    let scores = state
        .draft
        .ability_scores
        .clone()
        .ok_or(CharacterError::MissingField("ability_scores"))?;
    scores.validate()?;
    let abilities = BTreeMap::from([
        (
            content_id("core.ability.strength")?,
            i16::from(scores.strength),
        ),
        (
            content_id("core.ability.dexterity")?,
            i16::from(scores.dexterity),
        ),
        (
            content_id("core.ability.constitution")?,
            i16::from(scores.constitution),
        ),
        (
            content_id("core.ability.intelligence")?,
            i16::from(scores.intelligence),
        ),
        (content_id("core.ability.wisdom")?, i16::from(scores.wisdom)),
        (
            content_id("core.ability.charisma")?,
            i16::from(scores.charisma),
        ),
    ]);
    let identity = CharacterIdentity {
        name: state.draft.name.trim().to_owned(),
        pronouns: state.draft.pronouns.trim().to_owned(),
    };
    let mut aggregate = CharacterAggregate::from_configured_selections_with_ability_adjustments(
        ruleset_id,
        ruleset_fingerprint,
        identity,
        abilities,
        state.draft.selections.clone(),
        &state.draft.ability_adjustments,
        catalog,
        capabilities,
    )?;
    aggregate.age.initial_years = state.draft.age_years;
    let derived = derive_character(&aggregate, catalog)?;
    aggregate.spellcasting.slots = derived.spell_slots.clone();
    aggregate.resources.extend(derived.resources.clone());
    for (_, spell) in eligible_bonus_spells(&aggregate, catalog) {
        if !aggregate.spellcasting.known_spells.contains(&spell) {
            aggregate.spellcasting.known_spells.push(spell.clone());
            aggregate.spellcasting.bonus_spells.push(spell);
        }
    }

    let selection = |kind| {
        catalog
            .creation_categories
            .iter()
            .find(|category| category.kind == kind)
            .and_then(|category| state.draft.selections.get(&category.id))
            .and_then(|selected| selected.first())
            .cloned()
    };
    let class_id =
        selection(CharacterChoiceKind::Class).ok_or(CharacterError::MissingField("class"))?;
    let class_title = catalog
        .options
        .iter()
        .find(|option| option.id == class_id)
        .map_or("", |option| option.title.as_str());
    if let Some(RuleValue::Id(ability)) = aggregate.extensions.get("core.casting_ability") {
        aggregate.spellcasting.casting_ability = Some(ability.clone());
    }
    let casting_style = if class_title.eq_ignore_ascii_case("Willpower") {
        CastingStyle::Willpower
    } else if class_title.eq_ignore_ascii_case("Technique") {
        CastingStyle::Technique
    } else if class_title.eq_ignore_ascii_case("Intellect") {
        CastingStyle::Intellect
    } else {
        let ability = aggregate
            .spellcasting
            .casting_ability
            .as_ref()
            .and_then(|id| match id.as_str() {
                "core.ability.strength" => Some(Ability::Strength),
                "core.ability.dexterity" => Some(Ability::Dexterity),
                "core.ability.constitution" => Some(Ability::Constitution),
                "core.ability.intelligence" => Some(Ability::Intelligence),
                "core.ability.wisdom" => Some(Ability::Wisdom),
                "core.ability.charisma" => Some(Ability::Charisma),
                _ => None,
            });
        CastingStyle::Configured(ability)
    };
    // The compatibility projection has required IDs for fields absent from many
    // rulesets. The generic aggregate retains the actual selections.
    let absent = content_id("core.selection.none")?;
    let background = selection(CharacterChoiceKind::Background).unwrap_or_else(|| absent.clone());
    let study_interest = selection(CharacterChoiceKind::Subclass).unwrap_or_else(|| absent.clone());
    let affiliation = selection(CharacterChoiceKind::House)
        .or_else(|| selection(CharacterChoiceKind::Species))
        .unwrap_or_else(|| absent.clone());
    let equipment_package =
        selection(CharacterChoiceKind::Equipment).unwrap_or_else(|| absent.clone());
    let wand = selection(CharacterChoiceKind::Wand).unwrap_or_else(|| absent.clone());
    let companion = selection(CharacterChoiceKind::Familiar).unwrap_or(absent);
    let traits = catalog
        .creation_categories
        .iter()
        .filter(|category| category.kind == CharacterChoiceKind::Feat)
        .filter_map(|category| state.draft.selections.get(&category.id))
        .flatten()
        .cloned()
        .collect();
    let skill_proficiencies = aggregate
        .proficiencies
        .get(&ProficiencyDomain::Skill)
        .map_or_else(Vec::new, |skills| skills.iter().cloned().collect());
    let hp_id = content_id("core.derived.max_hit_points")?;
    let hp = derived.values.get(&hp_id).copied().unwrap_or(1).max(1);
    let mut slots = [SpellSlotState {
        remaining: 0,
        maximum: 0,
    }; 9];
    for (level, resource) in &derived.spell_slots {
        let Some(index) = usize::from(*level)
            .checked_sub(1)
            .filter(|index| *index < slots.len())
        else {
            continue;
        };
        slots[index] = SpellSlotState {
            remaining: u8::try_from(resource.current.max(0)).unwrap_or(u8::MAX),
            maximum: u8::try_from(resource.maximum.max(0)).unwrap_or(u8::MAX),
        };
    }
    let known_cantrips = aggregate
        .spellcasting
        .known_spells
        .iter()
        .filter(|id| {
            catalog
                .spells
                .iter()
                .any(|spell| &spell.id == *id && spell.level == 0)
        })
        .cloned()
        .collect::<Vec<_>>();
    let known_spells = aggregate
        .spellcasting
        .known_spells
        .iter()
        .filter(|id| {
            catalog
                .spells
                .iter()
                .any(|spell| &spell.id == *id && spell.level > 0)
        })
        .cloned()
        .collect::<Vec<_>>();
    let prepared_spells = if catalog.magic_profiles.iter().any(|profile| {
        profile.class_id == class_id
            && matches!(
                profile.preparation,
                crate::SpellPreparation::Prepared { .. }
            )
    }) {
        Vec::new()
    } else {
        known_spells.clone()
    };
    let character = PlayerCharacter {
        name: aggregate.identity.name.clone(),
        pronouns: aggregate.identity.pronouns.clone(),
        level: aggregate.total_level().max(1),
        experience: aggregate.experience,
        abilities: scores,
        background,
        casting_style,
        study_interest,
        affiliation,
        equipment_package,
        wand,
        companion,
        traits,
        skill_proficiencies,
        hp,
        spellcasting: SpellcastingState {
            casting_ability: casting_style.casting_ability(),
            known_cantrips,
            known_spells,
            prepared_spells,
            slots,
        },
    };

    aggregate.spellcasting.known_spells = character
        .spellcasting
        .known_cantrips
        .iter()
        .chain(&character.spellcasting.known_spells)
        .cloned()
        .collect();
    aggregate
        .spellcasting
        .prepared_spells
        .clone_from(&character.spellcasting.prepared_spells);

    Ok(ConfiguredCreationOutcome {
        character,
        aggregate,
        opening_scene,
    })
}

fn content_id(value: &str) -> Result<ContentId, CharacterError> {
    ContentId::new(value).map_err(|_| CharacterError::MissingField("built-in content ID"))
}

/// Engine that owns a [`CharacterCreationState`] and processes commands.
///
/// Mirrors the design of [`crate::GameEngine`]: commands become events, and
/// events are applied to state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreationEngine {
    state: CharacterCreationState,
}

impl CreationEngine {
    /// Creates a new creation engine with the given seed.
    #[must_use]
    pub fn new(candidate_seed: u64) -> Self {
        Self {
            state: CharacterCreationState::new(candidate_seed),
        }
    }

    /// Returns an immutable reference to the creation state.
    #[must_use]
    pub fn state(&self) -> &CharacterCreationState {
        &self.state
    }

    /// Executes a creation command.
    ///
    /// # Returns
    ///
    /// The events produced while handling the command.
    #[allow(clippy::needless_pass_by_value)]
    pub fn dispatch(&mut self, command: CreationCommand) -> Vec<CreationEvent> {
        let events = handle_creation_command(&self.state, &command);
        apply_creation_events(&mut self.state, &events);
        events
    }

    /// Finishes character creation and returns the permanent character.
    ///
    /// # Errors
    ///
    /// Returns [`CharacterError`] when the draft is not ready.
    pub fn complete(&self, opening_scene: ContentId) -> Result<CreationOutcome, CharacterError> {
        complete_character(&self.state, opening_scene)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AbilityGenerationMethod, AbilityScores, CastingStyle, CharacterCreationState,
        CreationCatalog, CreationCommand, CreationEngine, CreationEvent, CreationStage,
        apply_creation_events, complete_character, configured_creation_problems,
        handle_creation_command, handle_creation_command_with_catalog,
    };
    use crate::{
        AtomicEffect, CharacterChoiceKind, CharacterOptionDefinition, ContentId,
        CreationCategoryDefinition, CreationStepDefinition, CreationStepKind, ProficiencyDomain,
        RulePredicate,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).expect("test IDs should be valid")
    }

    #[test]
    fn optional_age_is_recorded_only_during_identity() {
        let mut state = CharacterCreationState::new(1);
        let events = handle_creation_command(&state, &CreationCommand::SetAge { years: Some(20) });
        apply_creation_events(&mut state, &events);
        assert_eq!(state.draft.age_years, Some(20));
        assert!(matches!(
            handle_creation_command(&state, &CreationCommand::SetAge { years: Some(0) }).as_slice(),
            [CreationEvent::CreationRejected { .. }]
        ));
        let events = handle_creation_command(&state, &CreationCommand::SetAge { years: None });
        apply_creation_events(&mut state, &events);
        assert_eq!(state.draft.age_years, None);
        state.stage = CreationStage::Review;
        assert!(matches!(
            handle_creation_command(&state, &CreationCommand::SetAge { years: Some(20) })
                .as_slice(),
            [CreationEvent::CreationRejected { .. }]
        ));
    }

    fn configured_option(
        option_id: &str,
        category_id: &str,
        prerequisites: Vec<RulePredicate>,
        effects: Vec<AtomicEffect>,
    ) -> CharacterOptionDefinition {
        CharacterOptionDefinition {
            id: id(option_id),
            category: id(category_id),
            title: option_id.to_owned(),
            description: String::new(),
            details: Vec::new(),
            prerequisites,
            effects,
            features: Vec::new(),
            values: std::collections::BTreeMap::new(),
            metamagic: None,
        }
    }

    fn proficiency_choice(skill: &str) -> AtomicEffect {
        AtomicEffect::GrantProficiency {
            domain: ProficiencyDomain::Skill,
            id: id(skill),
        }
    }

    #[test]
    fn selected_option_can_grant_the_proficiency_its_prerequisite_excludes() {
        let feat_category = id("ww.category.feat");
        let skill_category = id("ww.category.veela-skill");
        let feat_id = id("ww.feat.veela-charm");
        let skill_option = configured_option(
            "ww.veela-skill.intimidation",
            "ww.category.veela-skill",
            vec![RulePredicate::Not(Box::new(
                RulePredicate::HasSkillProficiency(id("ww.skill.intimidation")),
            ))],
            vec![proficiency_choice("ww.skill.intimidation")],
        );
        let categories = [
            CreationCategoryDefinition {
                deferred_recipe_choice: false,
                creation_minimum: None,
                deferred_feature_choice: false,
                prerequisites: Vec::new(),
                id: feat_category.clone(),
                title: "Feat".to_owned(),
                kind: CharacterChoiceKind::Feat,
                minimum: 1,
                maximum: 1,
                options: vec![feat_id.clone()],
            },
            CreationCategoryDefinition {
                deferred_recipe_choice: false,
                creation_minimum: None,
                deferred_feature_choice: false,
                prerequisites: Vec::new(),
                id: skill_category.clone(),
                title: "Veela Charm Skill".to_owned(),
                kind: CharacterChoiceKind::Skill,
                minimum: 1,
                maximum: 1,
                options: vec![skill_option.id.clone()],
            },
        ];
        let feat = configured_option(
            "ww.feat.veela-charm",
            "ww.category.feat",
            Vec::new(),
            Vec::new(),
        );
        let options = [feat, skill_option.clone()];
        let steps = [CreationStepDefinition {
            id: id("ww.step.veela-skill"),
            title: "Veela Charm Skill".to_owned(),
            description: String::new(),
            kind: CreationStepKind::Category(skill_category.clone()),
            prerequisites: vec![RulePredicate::HasOption(feat_id.clone())],
        }];
        let catalog = CreationCatalog {
            steps: &steps,
            categories: &categories,
            options: &options,
            ..CreationCatalog::empty()
        };
        let mut creation = CharacterCreationState::new(1);
        creation.stage = CreationStage::Configured;
        creation
            .draft
            .selections
            .insert(feat_category, vec![feat_id]);

        let events = handle_creation_command_with_catalog(
            &creation,
            &CreationCommand::ChooseConfiguredOption {
                category: skill_category.clone(),
                option: skill_option.id.clone(),
            },
            catalog,
        );
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, CreationEvent::CreationRejected { .. }))
        );
        apply_creation_events(&mut creation, &events);

        assert_eq!(
            creation.draft.selections.get(&skill_category),
            Some(&vec![skill_option.id])
        );
        assert!(configured_creation_problems(&creation, catalog).is_empty());
    }

    #[test]
    fn option_prerequisite_still_rejects_proficiency_from_another_choice() {
        let feat_category = id("ww.category.feat");
        let prior_category = id("ww.category.prior-skill");
        let skill_category = id("ww.category.veela-skill");
        let feat_id = id("ww.feat.veela-charm");
        let prior_option = configured_option(
            "ww.prior-skill.intimidation",
            "ww.category.prior-skill",
            Vec::new(),
            vec![proficiency_choice("ww.skill.intimidation")],
        );
        let veela_option = configured_option(
            "ww.veela-skill.intimidation",
            "ww.category.veela-skill",
            vec![RulePredicate::Not(Box::new(
                RulePredicate::HasSkillProficiency(id("ww.skill.intimidation")),
            ))],
            vec![proficiency_choice("ww.skill.intimidation")],
        );
        let categories = [
            CreationCategoryDefinition {
                deferred_recipe_choice: false,
                creation_minimum: None,
                deferred_feature_choice: false,
                prerequisites: Vec::new(),
                id: feat_category.clone(),
                title: "Feat".to_owned(),
                kind: CharacterChoiceKind::Feat,
                minimum: 1,
                maximum: 1,
                options: vec![feat_id.clone()],
            },
            CreationCategoryDefinition {
                deferred_recipe_choice: false,
                creation_minimum: None,
                deferred_feature_choice: false,
                prerequisites: Vec::new(),
                id: prior_category.clone(),
                title: "Prior Skill".to_owned(),
                kind: CharacterChoiceKind::Skill,
                minimum: 1,
                maximum: 1,
                options: vec![prior_option.id.clone()],
            },
            CreationCategoryDefinition {
                deferred_recipe_choice: false,
                creation_minimum: None,
                deferred_feature_choice: false,
                prerequisites: Vec::new(),
                id: skill_category.clone(),
                title: "Veela Charm Skill".to_owned(),
                kind: CharacterChoiceKind::Skill,
                minimum: 1,
                maximum: 1,
                options: vec![veela_option.id.clone()],
            },
        ];
        let feat = configured_option(
            "ww.feat.veela-charm",
            "ww.category.feat",
            Vec::new(),
            Vec::new(),
        );
        let options = [feat, prior_option.clone(), veela_option.clone()];
        let steps = [CreationStepDefinition {
            id: id("ww.step.veela-skill"),
            title: "Veela Charm Skill".to_owned(),
            description: String::new(),
            kind: CreationStepKind::Category(skill_category.clone()),
            prerequisites: vec![RulePredicate::HasOption(feat_id.clone())],
        }];
        let catalog = CreationCatalog {
            steps: &steps,
            categories: &categories,
            options: &options,
            ..CreationCatalog::empty()
        };
        let mut creation = CharacterCreationState::new(1);
        creation.stage = CreationStage::Configured;
        creation
            .draft
            .selections
            .insert(feat_category, vec![feat_id]);
        creation
            .draft
            .selections
            .insert(prior_category, vec![prior_option.id]);

        let events = handle_creation_command_with_catalog(
            &creation,
            &CreationCommand::ChooseConfiguredOption {
                category: skill_category,
                option: veela_option.id,
            },
            catalog,
        );

        assert!(matches!(
            events.as_slice(),
            [CreationEvent::CreationRejected { reason }] if reason.contains("prerequisites")
        ));
    }

    fn complete_draft(engine: &mut CreationEngine) {
        engine.dispatch(CreationCommand::SetName {
            name: "Iren".to_owned(),
        });
        engine.dispatch(CreationCommand::SetPronouns {
            pronouns: "she/her".to_owned(),
        });
        engine.dispatch(CreationCommand::AdvanceStage);
        engine.dispatch(CreationCommand::ChooseBackground {
            background: id("background.academy"),
        });
        engine.dispatch(CreationCommand::AdvanceStage);
        engine.dispatch(CreationCommand::AddTrait {
            trait_id: id("trait.curious"),
        });
        engine.dispatch(CreationCommand::AddTrait {
            trait_id: id("trait.stubborn"),
        });
        engine.dispatch(CreationCommand::AdvanceStage);
        engine.dispatch(CreationCommand::ChooseCastingStyle {
            style: CastingStyle::Intellect,
        });
        engine.dispatch(CreationCommand::AdvanceStage);
        engine.dispatch(CreationCommand::ChooseStudyInterest {
            interest: id("study.enchantment"),
        });
        engine.dispatch(CreationCommand::AdvanceStage);
        engine.dispatch(CreationCommand::ChooseAffiliation {
            affiliation: id("faction.scholars"),
        });
        engine.dispatch(CreationCommand::AdvanceStage);
        engine.dispatch(CreationCommand::ChooseEquipmentPackage {
            package: id("equipment.scholar"),
        });
        engine.dispatch(CreationCommand::AdvanceStage);
        engine.dispatch(CreationCommand::InspectCompanion {
            companion: id("companion.owl"),
        });
        engine.dispatch(CreationCommand::ChooseCompanion {
            companion: id("companion.owl"),
        });
        engine.dispatch(CreationCommand::AdvanceStage);
        engine.dispatch(CreationCommand::RegisterWandCandidates {
            candidates: vec![id("wand.rowan")],
        });
        engine.dispatch(CreationCommand::ChooseWand {
            wand: id("wand.rowan"),
        });
        engine.dispatch(CreationCommand::AdvanceStage);
        engine.dispatch(CreationCommand::ChooseAbilityMethod {
            method: AbilityGenerationMethod::PointBuy,
        });
        engine.dispatch(CreationCommand::ConfirmAbilityScores);
        engine.dispatch(CreationCommand::AdvanceStage);
    }

    #[test]
    fn empty_draft_should_report_problems() {
        let state = CharacterCreationState::new(0);
        let problems = state.problems();

        assert_ne!(problems, Vec::new());
    }

    #[test]
    fn setting_name_should_trim_and_normalize() {
        let mut engine = CreationEngine::new(0);

        let events = engine.dispatch(CreationCommand::SetName {
            name: "  Iren  ".to_owned(),
        });

        assert_eq!(
            events,
            vec![CreationEvent::NameSet {
                name: "Iren".to_owned()
            }]
        );
        assert_eq!(engine.state().draft.name, "Iren");
    }

    #[test]
    fn editing_name_preserves_spaces_and_capitalizes_each_word() {
        let mut engine = CreationEngine::new(0);

        engine.dispatch(CreationCommand::EditName {
            name: "mara   vale ".to_owned(),
        });

        assert_eq!(engine.state().draft.name, "Mara Vale ");

        engine.dispatch(CreationCommand::SetName {
            name: engine.state().draft.name.clone(),
        });
        assert_eq!(engine.state().draft.name, "Mara Vale");
    }

    #[test]
    fn advancing_stage_should_move_forward() {
        let mut engine = CreationEngine::new(0);

        engine.dispatch(CreationCommand::SetName {
            name: "Iren".to_owned(),
        });
        engine.dispatch(CreationCommand::SetPronouns {
            pronouns: "they/them".to_owned(),
        });

        let events = engine.dispatch(CreationCommand::AdvanceStage);

        assert_eq!(
            events,
            vec![CreationEvent::StageAdvanced {
                stage: CreationStage::Background
            }]
        );
        assert_eq!(engine.state().stage, CreationStage::Background);
    }

    #[test]
    fn confirm_before_review_should_be_rejected() {
        let mut engine = CreationEngine::new(0);

        let events = engine.dispatch(CreationCommand::Confirm);

        assert!(matches!(
            events.as_slice(),
            [CreationEvent::CreationRejected { .. }]
        ));
    }

    #[test]
    fn complete_draft_should_confirm_at_review() {
        let mut engine = CreationEngine::new(0);
        complete_draft(&mut engine);
        let events = engine.dispatch(CreationCommand::Confirm);

        assert_eq!(events, vec![CreationEvent::CreationConfirmed]);
        assert_eq!(engine.state().stage, CreationStage::Complete);
    }

    #[test]
    fn complete_character_should_produce_level_one_caster() {
        let mut engine = CreationEngine::new(0);
        complete_draft(&mut engine);
        engine.dispatch(CreationCommand::Confirm);

        let outcome = engine
            .complete(id("scene.opening"))
            .expect("should complete");

        assert_eq!(outcome.character.name, "Iren");
        assert_eq!(outcome.character.level, 1);
        assert_eq!(outcome.character.spellcasting.slots[0].maximum, 2);
    }

    #[test]
    fn digital_rolls_are_deterministic_and_assignable() {
        let mut state = CharacterCreationState::new(42);
        state.stage = CreationStage::AbilityScores;

        let choose = handle_creation_command(
            &state,
            &CreationCommand::ChooseAbilityMethod {
                method: AbilityGenerationMethod::DigitalRoll,
            },
        );
        apply_creation_events(&mut state, &choose);
        let rolled = handle_creation_command(&state, &CreationCommand::RollAbilityScores);
        apply_creation_events(&mut state, &rolled);

        assert_eq!(state.ability_rolls.len(), 6);
        for (index, ability) in AbilityScores::abilities().into_iter().enumerate() {
            let events = handle_creation_command(
                &state,
                &CreationCommand::AssignRolledScore {
                    ability,
                    roll_index: index,
                },
            );
            apply_creation_events(&mut state, &events);
        }

        let confirmed = handle_creation_command(&state, &CreationCommand::ConfirmAbilityScores);
        assert!(matches!(
            confirmed.as_slice(),
            [CreationEvent::AbilityScoresConfirmed { .. }]
        ));
    }

    #[test]
    fn only_low_digital_scores_can_be_rerolled() {
        let mut state = CharacterCreationState::new(42);
        state.stage = CreationStage::AbilityScores;
        state.draft.ability_generation = Some(AbilityGenerationMethod::DigitalRoll);
        state.ability_rolls = vec![7, 12];

        let reroll =
            handle_creation_command(&state, &CreationCommand::RerollLowScore { roll_index: 0 });
        assert!(matches!(
            reroll.as_slice(),
            [
                CreationEvent::DiceRolled { .. },
                CreationEvent::AbilityScoreRerolled { .. }
            ]
        ));

        let rejected =
            handle_creation_command(&state, &CreationCommand::RerollLowScore { roll_index: 1 });
        assert!(matches!(
            rejected.as_slice(),
            [CreationEvent::CreationRejected { .. }]
        ));
    }

    #[test]
    fn ability_method_route_allows_two_attempts_each_then_locks() {
        let mut state = CharacterCreationState::new(42);
        state.stage = CreationStage::AbilityScores;
        let route = [
            AbilityGenerationMethod::DigitalRoll,
            AbilityGenerationMethod::PointBuy,
            AbilityGenerationMethod::DigitalRoll,
            AbilityGenerationMethod::PointBuy,
        ];

        for method in route {
            let events =
                handle_creation_command(&state, &CreationCommand::ChooseAbilityMethod { method });
            assert!(matches!(
                events.as_slice(),
                [CreationEvent::AbilityMethodChosen { .. }]
            ));
            apply_creation_events(&mut state, &events);
        }

        let rejected = handle_creation_command(
            &state,
            &CreationCommand::ChooseAbilityMethod {
                method: AbilityGenerationMethod::DigitalRoll,
            },
        );
        assert!(matches!(
            rejected.as_slice(),
            [CreationEvent::CreationRejected { .. }]
        ));
    }

    #[test]
    fn choosing_wand_outside_candidates_should_be_rejected() {
        let mut engine = CreationEngine::new(0);
        engine.dispatch(CreationCommand::RegisterWandCandidates {
            candidates: vec![id("wand.ash")],
        });

        let events = engine.dispatch(CreationCommand::ChooseWand {
            wand: id("wand.rowan"),
        });

        assert!(matches!(
            events.as_slice(),
            [CreationEvent::CreationRejected { .. }]
        ));
    }

    #[test]
    fn add_trait_beyond_limit_should_be_rejected() {
        let mut engine = CreationEngine::new(0);
        engine.dispatch(CreationCommand::SetName {
            name: "Iren".to_owned(),
        });
        engine.dispatch(CreationCommand::SetPronouns {
            pronouns: "they/them".to_owned(),
        });
        engine.dispatch(CreationCommand::AdvanceStage);
        engine.dispatch(CreationCommand::AddTrait {
            trait_id: id("trait.curious"),
        });
        engine.dispatch(CreationCommand::AdvanceStage);
        engine.dispatch(CreationCommand::AddTrait {
            trait_id: id("trait.stubborn"),
        });

        let events = engine.dispatch(CreationCommand::AddTrait {
            trait_id: id("trait.brave"),
        });

        assert!(matches!(
            events.as_slice(),
            [CreationEvent::CreationRejected { .. }]
        ));
    }

    #[test]
    fn complete_character_before_confirmation_should_fail() {
        let engine = CreationEngine::new(0);

        let result = complete_character(engine.state(), id("scene.opening"));

        assert!(result.is_err());
    }
}
