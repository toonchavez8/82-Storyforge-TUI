//! Serializable commands and events that form the character-creation protocol.
//!
//! Keeping these variants together makes changes to replay and saved event logs
//! reviewable at one boundary. The parent module re-exports them to preserve the
//! existing public paths.

use serde::{Deserialize, Serialize};

use super::{AbilityGenerationMethod, CreationStage};
use crate::{Ability, AbilityScores, CastingStyle, ContentId, DiceRoll};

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
/// Events are applied to [`crate::creation::CharacterCreationState`] by
/// [`crate::creation::apply_creation_events`].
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
