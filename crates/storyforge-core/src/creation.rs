use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use rand::RngCore;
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

mod commands;
mod completion;
mod configured;
mod replay;

pub use commands::handle_creation_command;
pub use completion::{complete_character, complete_configured_character};
pub use configured::{
    configured_creation_problems, creation_option_prerequisites_match, creation_predicate_matches,
    creation_step_is_available, handle_creation_command_with_catalog,
};
pub use replay::apply_creation_events;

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
                creation_maximum: None,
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
                creation_maximum: None,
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
    #[expect(
        clippy::too_many_lines,
        reason = "the prerequisite regression keeps its full configured-choice fixture together"
    )]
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
                creation_maximum: None,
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
                creation_maximum: None,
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
                creation_maximum: None,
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
