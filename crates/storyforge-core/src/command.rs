use serde::{Deserialize, Serialize};

use crate::{
    AbilityCheckDefinition, CharacterAggregate, CombatAction, ContentId, DiceRollRequest,
    DuelSetup, ItemCommand, JourneySetup, MagicCommand, PlayerCharacter, QuestSchoolCommand,
    SceneCondition, SceneEffect, WorldState,
};

/// One Sorcery Point conversion offered by a class's Flexible Casting feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlexibleCastingAction {
    /// Spend the configured Sorcery Point cost to create a temporary slot.
    CreateSlot {
        /// Level of the slot to create.
        slot_level: u8,
    },
    /// Expend a slot to gain Sorcery Points equal to its level.
    ConvertSlot {
        /// Level of the slot to expend.
        slot_level: u8,
    },
}

/// One known leveled spell exchanged during a class level-up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelUpSpellReplacement {
    /// Previously known spell to remove.
    pub previous: ContentId,
    /// Newly learned spell to add in its place.
    pub replacement: ContentId,
}

/// One class cantrip exchanged at the end of an authorized long rest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LongRestCantripExchange {
    /// Known class cantrip to replace.
    pub previous: ContentId,
    /// New cantrip granted by the active casting class.
    pub replacement: ContentId,
}

/// One mastered spell or weapon kind exchanged for another in its category.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LongRestMasteryExchange {
    /// The granted Spell Mastery or Weapon Mastery category.
    pub category: ContentId,
    /// The currently mastered option.
    pub previous: ContentId,
    /// The eligible replacement option to master instead.
    pub replacement: ContentId,
}

/// One prepared spell exchanged for another class spell at the end of a short rest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortRestSpellExchange {
    /// Currently prepared leveled spell to remove.
    pub previous: ContentId,
    /// Unprepared leveled spell from the same class's spellbook.
    pub replacement: ContentId,
}

/// Choices made as part of one atomic class level-up command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelUpSelection {
    /// The single class whose next progression row is being applied.
    pub class_id: ContentId,
    /// Roll the class hit die instead of using the fixed hit point gain.
    #[serde(default)]
    pub roll_hit_points: bool,
    /// New cantrips required by the next class progression row.
    pub new_cantrips: Vec<ContentId>,
    /// New leveled spells required by the next class progression row.
    pub new_spells: Vec<ContentId>,
    /// Optional spell exchanges allowed by the class profile and progression row.
    pub replacements: Vec<LevelUpSpellReplacement>,
    /// Newly learned Metamagic options required by the next progression row.
    ///
    /// This defaults empty so level-up events saved before Metamagic selection
    /// was added remain readable.
    #[serde(default)]
    pub new_metamagic: Vec<ContentId>,
    /// Options selected from class progression choice grants.
    ///
    /// Older level-up events did not carry feature choices, so this defaults
    /// to an empty map when loading those payloads.
    #[serde(default)]
    pub new_feature_choices: std::collections::BTreeMap<ContentId, Vec<ContentId>>,
}

/// A player action that requests the game state to change.
///
/// Commands represent *intent*, not the result of that intent. The game state
/// is responsible for validating a command and applying any resulting changes.
///
/// For example, attempting to move to the next choice does not guarantee the
/// selection will change if there are no available choices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameCommand {
    /// A Headmaster's decision for a character under lunar transformation.
    HeadmasterAction(Box<GameCommand>),
    /// Manage a companion's goals or downtime.
    CompanionWorld(Box<crate::CompanionWorldCommand>),
    /// Resolve a regional action, income claim or travel asset request.
    Region(Box<crate::RegionCommand>),
    /// Manage decisions and arc transitions in an opted-in campaign.
    Campaign(Box<crate::CampaignCommand>),
    /// Gather testimony from one authored source.
    InvestigateSecret {
        /// Investigation source to consult.
        source: ContentId,
    },
    /// Investigate an active check using a recorded Foresight roll.
    InvestigateSecretWithForesight {
        /// Investigation source to consult.
        source: ContentId,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },
    /// Reroll one die of an active investigation with Heroic Inspiration.
    InvestigateSecretWithHeroicInspiration {
        /// Investigation source to consult.
        source: ContentId,
        /// Position of the original die.
        die_index: usize,
    },
    /// Gather from an authored resource at the current location.
    GatherResource {
        /// Resource node to gather.
        node: ContentId,
    },
    /// Manage or direct a recruited companion.
    Companion(Box<crate::CompanionCommand>),
    /// Resolve an authored faction action.
    Faction(Box<crate::FactionCommand>),
    /// Resolve a campaign-authored relationship interaction or discussion.
    Relationship(Box<crate::RelationshipCommand>),
    /// Operate a campaign puzzle.
    Puzzle(Box<crate::PuzzleCommand>),
    /// Prepare for or take a scheduled exam.
    Exam(Box<crate::ExamCommand>),
    /// Take an active final exam check with Heroic Inspiration.
    ExamWithHeroicInspiration {
        /// Final exam action and selected assistance.
        command: Box<crate::ExamCommand>,
        /// Original die selected for the reroll.
        die_index: usize,
    },
    /// Change appearance or aquatic adaptation using an active feature.
    UseMetamorphMagic {
        /// Requested transformation.
        change: crate::MetamorphChange,
    },
    /// Describe an active appearance-changing condition without spending a turn.
    DescribeConditionAppearance {
        /// Active condition on the player.
        condition: ContentId,
        /// Visible description of the changed appearance.
        description: String,
    },
    /// Attempt an Intelligence check to decipher an inscription.
    DecipherCipher {
        /// Discovered cipher to read.
        cipher: ContentId,
    },
    /// Decipher an inscription using a stored Foresight result.
    DecipherCipherWithForesight {
        /// Discovered cipher to read.
        cipher: ContentId,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },
    /// Reroll the deciphering check with Heroic Inspiration.
    DecipherCipherWithHeroicInspiration {
        /// Discovered cipher to read.
        cipher: ContentId,
        /// Original die to reroll.
        die_index: usize,
    },
    /// Cast the spell specified by an inscription to reveal its hidden message.
    DecipherCipherWithSpell {
        /// Discovered inscription with an authored reveal spell.
        cipher: ContentId,
        /// Slot to spend, or `None` for a cantrip.
        slot_level: Option<u8>,
    },
    /// Create a written cipher using an active feature.
    WriteCipher {
        /// Player-facing title.
        title: String,
        /// Original message to encode.
        plaintext: String,
    },
    /// Requests that the selection move to the next available choice.
    ///
    /// # Fields
    ///
    /// * `choice_count` - Total number of choices currently available in the
    ///   active scene. This allows the game state to wrap or clamp the
    ///   selection without needing to query the scene itself.
    SelectNextChoice {
        /// Number of available choices in the active scene.
        choice_count: usize,
    },

    /// Requests that the selection move to the previous available choice.
    ///
    /// # Fields
    ///
    /// * `choice_count` - Total number of choices currently available in the
    ///   active scene.
    SelectPreviousChoice {
        /// Number of available choices in the active scene.
        choice_count: usize,
    },

    /// Installs the finished character after creation confirmation.
    InstallCharacter {
        /// Character to place in the game aggregate.
        character: Box<PlayerCharacter>,
    },

    /// Installs the ruleset-aware character aggregate.
    InstallCharacterAggregate {
        /// Generic character aggregate to place in game state.
        character: Box<CharacterAggregate>,
    },

    /// Selects a missing, ruleset-authorized recipe choice during play.
    ChooseDeferredRecipe {
        /// Category that permits deferred recipe selection.
        category: ContentId,
        /// Recipe option selected from the category.
        option: ContentId,
    },

    /// Selects a missing class-feature choice already granted to the character.
    ChooseDeferredFeature {
        /// Category authorized by the character's class progression.
        category: ContentId,
        /// Eligible option selected from the category.
        option: ContentId,
    },

    /// Installs campaign world data when a new save is created.
    InstallWorld {
        /// Initial world aggregate.
        world: Box<WorldState>,
    },

    /// Resolves one content-defined scene choice.
    ChooseSceneChoice {
        /// Choice payload supplied by the validated content pack.
        choice: Box<SceneChoiceSelection>,
    },
    /// Resolve an active scene check using a recorded Foresight roll.
    ChooseSceneChoiceWithForesight {
        /// Validated content choice to resolve.
        choice: Box<SceneChoiceSelection>,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },

    /// Reroll one die of an active scene check using Heroic Inspiration.
    ChooseSceneChoiceWithHeroicInspiration {
        /// Validated content choice to resolve.
        choice: Box<SceneChoiceSelection>,
        /// Index of the original die to replace.
        die_index: usize,
    },

    /// Rolls a generic dice request through the authoritative gameplay stream.
    RollDice {
        /// Dice expression and modifier to resolve.
        request: Box<DiceRollRequest>,
    },

    /// Add Tactical Mind's d10 to the latest failed ability check.
    UseTacticalMind {
        /// Granted class feature to use.
        feature_index: u16,
    },
    /// Activate Action Surge for the selected granted class feature.
    UseActionSurge {
        /// Granted Action Surge feature.
        feature_index: u16,
    },

    /// Starts a content-authored one-versus-one duel.
    StartDuel {
        /// Encounter setup to install in game state.
        setup: Box<DuelSetup>,
    },

    /// Resolves one player action in the active duel.
    CombatAction {
        /// Action to resolve.
        action: CombatAction,
    },
    /// Resolves a direct unarmed strike against one encounter member.
    ///
    /// The target is selected by stable identity and is validated against the
    /// active encounter before the action spends a turn.
    CombatActionAtTarget {
        /// Direct strike to resolve.
        action: CombatAction,
        /// Living encounter member selected for the strike.
        target: crate::CombatTarget,
    },
    /// Resolves a targeted unarmed strike using a stored Foresight roll.
    CombatActionAtTargetWithForesight {
        /// Direct strike to resolve.
        action: CombatAction,
        /// Living encounter member selected for the strike.
        target: crate::CombatTarget,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },
    /// Replace the first duel attack roll with a stored Foresight result.
    CombatActionWithForesight {
        /// Attack action to resolve.
        action: CombatAction,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },

    /// Replace a visible opponent's check or saving throw during a duel action.
    CombatActionWithOpponentForesight {
        /// Contest or sustained spell action to resolve.
        action: CombatAction,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },

    /// Replaces a visible added opponent's pending attack with a stored d20.
    UseAdditionalOpponentAttackForesight {
        /// Position in the current Foresight pool.
        roll_index: usize,
    },

    /// Replaces an added opponent's pending condition save with a stored d20.
    UseAdditionalOpponentConditionSaveForesight {
        /// Position in the current Foresight pool.
        roll_index: usize,
    },

    /// Declines the currently pending combat reaction.
    DeclineCombatReaction,

    /// Uses the Protection Fighting Style against a paused attack on a nearby ally.
    UseProtectionReaction,

    /// Spend the prepared counter against the pending hostile spell.
    UsePreparedCounter,

    /// Resolves a specific reaction window, rejecting stale input.
    ResolveCombatReaction {
        /// ID from the displayed reaction prompt.
        prompt: u64,
        /// A decline, eligible spell cast, deflection, or condition resistance.
        command: Box<GameCommand>,
    },

    /// Uses Spell Deflection against a pending hostile spell.
    DeflectHostileSpell {
        /// Other combatant to receive the spell, or `None` to keep it on the caster.
        redirect_target: Option<crate::CombatTarget>,
    },

    /// Spends a long-rest resource to resist one condition from a hostile spell.
    ResistCombatCondition {
        /// Available condition selected for resistance.
        condition: ContentId,
    },

    /// Starts a deterministic journey from the current world location.
    StartTravel {
        /// Validated route setup.
        journey: Box<JourneySetup>,
    },

    /// Starts a journey using an explicitly selected travel pace.
    StartTravelAtPace {
        /// Validated route setup.
        journey: Box<JourneySetup>,
        /// Pace to use for the entire journey.
        pace: crate::TravelPace,
    },

    /// Advances one hour of an active journey.
    AdvanceJourney,

    /// Advances the world clock while the character waits at the current location.
    Wait {
        /// Number of minutes to wait, from 1 through 1,440.
        minutes: u32,
    },

    /// Ends an active finite world condition whose ruleset permits action dismissal.
    DismissWorldCondition {
        /// Player condition to dismiss.
        condition: ContentId,
    },

    /// Rests for one in-game night at a location that permits rest.
    Rest,

    /// Completes a long rest and applies a prepared caster's new spell list.
    RestWithPreparation {
        /// The complete list to prepare at the end of the rest.
        spells: Vec<ContentId>,
    },

    /// Complete a long rest and exchange one class cantrip.
    RestWithCantripExchange {
        /// Prepared spells for a prepared caster, or none for a known-spell caster.
        spells: Option<Vec<ContentId>>,
        /// Cantrip exchange authorized by the active class profile.
        exchange: LongRestCantripExchange,
    },

    /// Complete a long rest with one mastery exchange and an optional cantrip exchange.
    RestWithMasteryExchange {
        /// Prepared spells after the exchange, when applicable.
        spells: Option<Vec<ContentId>>,
        /// The mastered spell or weapon kind to replace.
        exchange: LongRestMasteryExchange,
        /// An independently permitted class cantrip exchange.
        cantrip: Option<LongRestCantripExchange>,
    },

    /// Rests for one hour and recovers resources configured for a short rest.
    ShortRest,

    /// Complete a short rest and recover the selected expended spell slots.
    ShortRestWithSlotRecovery {
        /// Number of slots to recover at each spell level.
        slots: std::collections::BTreeMap<u8, u8>,
    },

    /// Complete a short rest, spending Hit Dice and optionally recovering spell slots.
    ShortRestWithHitDice {
        /// Number of Hit Dice to spend.
        count: u8,
        /// Optional slot recovery from a separate short-rest feature.
        slots: std::collections::BTreeMap<u8, u8>,
    },

    /// Spend one Hit Die and decide whether to spend another before finishing the rest.
    SpendShortRestHitDie,

    /// Spend one Hit Die of the selected size during a short rest.
    SpendShortRestHitDieOf {
        /// Number of sides on the selected die.
        sides: u8,
    },

    /// Complete a short rest with an authorized prepared-spell exchange.
    ShortRestWithSpellExchange {
        /// The single spell to exchange.
        exchange: ShortRestSpellExchange,
        /// Number of Hit Dice to spend, if any.
        hit_dice: u8,
        /// Optional recovery of expended spell slots.
        slots: std::collections::BTreeMap<u8, u8>,
    },

    /// Uses Magical Adrenaline as a bonus action during a duel.
    UseMagicalAdrenaline,

    /// Changes the stack inventory using rules supplied by the loaded pack.
    Item(Box<ItemCommand>),

    /// Changes spellcasting state using the active profile's magic rules.
    Magic(Box<MagicCommand>),

    /// Uses the active class's Flexible Casting feature.
    FlexibleCasting {
        /// Slot creation or conversion action.
        action: FlexibleCastingAction,
    },

    /// Casts a known spell at a character or active duel opponent.
    ///
    /// The ruleset still controls spell access and slot use. The target is
    /// resolved only by the active exploration or duel context.
    CastSpellAtTarget {
        /// Spell to cast.
        spell: ContentId,
        /// Selected slot level, or `None` for a cantrip.
        slot_level: Option<u8>,
        /// Current total character level for cantrip scaling.
        character_level: u8,
        /// Character or opponent affected by the spell.
        target: crate::CombatTarget,
    },

    /// Casts one spell at several creatures while spending one slot and one
    /// action. The spell definition must explicitly grant extra targets.
    CastSpellAtTargets {
        /// Spell to cast.
        spell: ContentId,
        /// Selected slot level.
        slot_level: u8,
        /// Current total character level for cantrip scaling.
        character_level: u8,
        /// Distinct targets selected for the single cast, in application order.
        targets: Vec<crate::CombatTarget>,
    },

    /// Cast a targeted spell using a stored result for its first attack roll.
    CastSpellAtTargetWithForesight {
        /// Spell to cast.
        spell: ContentId,
        /// Selected slot level, or `None` for a cantrip.
        slot_level: Option<u8>,
        /// Current total character level for cantrip scaling.
        character_level: u8,
        /// Opponent affected by the spell.
        target: crate::CombatTarget,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },

    /// Cast a targeted spell with its selected adjustments and a stored result.
    CastAdjustedSpellWithForesight {
        /// A targeted spell command, including any selected resources or adjustments.
        cast: Box<GameCommand>,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },

    /// Casts a known ritual-tagged spell on the player after one minute passes.
    ///
    /// This action is available only when a ruleset-granted feature permits
    /// ritual casting and the campaign is outside an active duel or journey.
    CastRitualSpellAtTarget {
        /// Ritual spell to cast.
        spell: ContentId,
        /// Current total character level for cast resolution.
        character_level: u8,
    },

    /// Casts a selected feature-granted spell at a target without spending a slot.
    CastFreeSpellAtTarget {
        /// Spell to cast.
        spell: ContentId,
        /// Resource granted by the selected spell option.
        resource: ContentId,
        /// Slot level used to resolve the free cast.
        cast_level: u8,
        /// Current total character level for cantrip scaling.
        character_level: u8,
        /// Character or opponent affected by the spell.
        target: crate::CombatTarget,
    },

    /// Casts a spell at a target while applying learned Metamagic options.
    CastSpellAtTargetWithMetamagic {
        /// Spell to cast.
        spell: ContentId,
        /// Selected slot level, or `None` for a cantrip.
        slot_level: Option<u8>,
        /// Current total character level for cantrip scaling.
        character_level: u8,
        /// Character or opponent affected by the spell.
        target: crate::CombatTarget,
        /// Learned Metamagic options applied to the spell.
        metamagic_options: Vec<ContentId>,
    },

    /// Casts a feature-granted spell at a target with Metamagic and no slot.
    CastFreeSpellAtTargetWithMetamagic {
        /// Spell to cast.
        spell: ContentId,
        /// Resource granted by the selected spell option.
        resource: ContentId,
        /// Slot level used to resolve the free cast.
        cast_level: u8,
        /// Current total character level for cantrip scaling.
        character_level: u8,
        /// Character or opponent affected by the spell.
        target: crate::CombatTarget,
        /// Learned Metamagic options applied to the spell.
        metamagic_options: Vec<ContentId>,
    },

    /// Cast a targeted spell with a feature-granted level increase and
    /// optional Metamagic while preserving its selected slot or free cast.
    CastSpellAtTargetWithAdjustments {
        /// Spell to cast.
        spell: ContentId,
        /// Slot level consumed, or the level of a free cast.
        slot_level: Option<u8>,
        /// Free-cast use consumed instead of a slot, when applicable.
        free_cast_resource: Option<ContentId>,
        /// Current total character level for cantrip scaling.
        character_level: u8,
        /// Character or opponent affected by the spell.
        target: crate::CombatTarget,
        /// Learned Metamagic options applied to the spell.
        metamagic_options: Vec<ContentId>,
        /// Effective spell-level increase granted by Fierce Spell.
        fierce_spell_level_increase: u8,
        /// Defensive-only level increase granted by Resistant Spell.
        #[serde(default)]
        resistant_spell_level_increase: u8,
        /// Optional condition selected for a typed one-condition cure effect.
        #[serde(default)]
        condition_to_remove: Option<ContentId>,
        /// Opponent-held object selected by a spell effect, when required.
        #[serde(default, alias = "object_to_drop")]
        held_object_target: Option<ContentId>,
        /// Optional direction selected for a drop effect that permits choice.
        #[serde(default)]
        object_drop_direction: Option<crate::DuelObjectDirection>,
    },

    /// Cast a targeted area spell around an empty point between duel combatants.
    CastSpellAtAreaPoint {
        /// Spell to cast.
        spell: ContentId,
        /// Slot level consumed, or the level of a free cast.
        slot_level: Option<u8>,
        /// Free-cast use consumed instead of a slot, when applicable.
        free_cast_resource: Option<ContentId>,
        /// Current total character level for cantrip scaling.
        character_level: u8,
        /// Combatant used for the spell's target-policy checks.
        target: crate::CombatTarget,
        /// Empty point along the player-opponent line in feet from the player.
        center_feet_from_player: u16,
        /// Learned Metamagic options applied to the spell.
        metamagic_options: Vec<ContentId>,
        /// Effective spell-level increase granted by Fierce Spell.
        fierce_spell_level_increase: u8,
        /// Defensive-only level increase granted by Resistant Spell.
        #[serde(default)]
        resistant_spell_level_increase: u8,
        /// Optional condition selected for a typed one-condition cure effect.
        #[serde(default)]
        condition_to_remove: Option<ContentId>,
        /// Opponent-held object selected by a spell effect, when required.
        #[serde(default, alias = "object_to_drop")]
        held_object_target: Option<ContentId>,
        /// Optional direction selected for a drop effect that permits choice.
        #[serde(default)]
        object_drop_direction: Option<crate::DuelObjectDirection>,
    },

    /// Advances the character by one class level and resolves its spell picks.
    ///
    /// The engine accepts this command only when the active class has complete
    /// current and next progression rows. Learning choices are validated and
    /// applied atomically with the class-level increase.
    LevelUp(Box<LevelUpSelection>),

    /// Attempts a learned recipe using its configured check and time cost.
    CraftRecipe {
        /// Known recipe to complete.
        recipe: ContentId,
    },

    /// Attempt a checked recipe using a stored Foresight result.
    CraftRecipeWithForesight {
        /// Known recipe to complete.
        recipe: ContentId,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },
    /// Reroll a checked crafting recipe with Heroic Inspiration.
    CraftRecipeWithHeroicInspiration {
        /// Known recipe to complete.
        recipe: ContentId,
        /// Original die selected for the reroll.
        die_index: usize,
    },

    /// Attempts a matrix-based recipe using a GM-assessed ingredient grade.
    CraftRecipeWithIngredientQuality {
        /// Known recipe to complete.
        recipe: ContentId,
        /// Assessed ingredient grade used by the recipe's quality matrix.
        ingredient_quality: crate::IngredientQuality,
    },

    /// Destroys a potion to attempt to learn its recipe.
    DeconstructPotion {
        /// Unique potion instance to analyze.
        item: crate::ItemInstanceId,
        /// Spell slot used for the required analysis spell.
        slot_level: u8,
    },

    /// Analyze a potion using a stored Foresight result.
    DeconstructPotionWithForesight {
        /// Unique potion instance to analyze.
        item: crate::ItemInstanceId,
        /// Spell slot used for the required analysis spell.
        slot_level: u8,
        /// Position in the current Foresight pool.
        roll_index: usize,
    },

    /// Reroll the active check used to analyze a potion.
    DeconstructPotionWithHeroicInspiration {
        /// Unique potion instance to analyze.
        item: crate::ItemInstanceId,
        /// Spell slot used for the analysis spell.
        slot_level: u8,
        /// Original die selected for the reroll.
        die_index: usize,
    },

    /// Identifies a carried magic consumable using its configured spell.
    IdentifyMagicItem {
        /// Unique item to touch with the wand.
        item: crate::ItemInstanceId,
        /// Spell slot selected for the cast.
        slot_level: u8,
    },

    /// Advances campaign quest progress using loaded quest definitions.
    QuestSchool(Box<QuestSchoolCommand>),
}

impl GameCommand {
    /// Returns the target of a spell command eligible for Foresight selection.
    #[must_use]
    pub fn foresight_cast_target(&self) -> Option<crate::CombatTarget> {
        match self {
            Self::CastSpellAtTarget { target, .. }
            | Self::CastFreeSpellAtTarget { target, .. }
            | Self::CastSpellAtTargetWithMetamagic { target, .. }
            | Self::CastFreeSpellAtTargetWithMetamagic { target, .. }
            | Self::CastSpellAtTargetWithAdjustments { target, .. } => Some(*target),
            Self::CastSpellAtTargets { targets, .. } => targets.first().copied(),
            _ => None,
        }
    }

    /// Returns the command's kind without including player input or content.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::HeadmasterAction(_) => "headmaster-action",
            Self::Campaign(_) => "campaign",
            Self::InvestigateSecret { .. } => "investigate-secret",
            Self::InvestigateSecretWithForesight { .. } => "investigate-secret-foresight",
            Self::InvestigateSecretWithHeroicInspiration { .. } => "investigate-secret-inspiration",
            Self::Companion(_) => "companion",
            Self::CompanionWorld(_) => "companion-world",
            Self::Region(_) => "region",
            Self::Faction(_) => "faction",
            Self::Relationship(_) => "relationship",
            Self::GatherResource { .. } => "gather-resource",
            Self::Puzzle(_) => "puzzle",
            Self::Exam(_) => "exam",
            Self::ExamWithHeroicInspiration { .. } => "exam-inspiration",
            Self::UseMetamorphMagic { .. } => "metamorph-magic",
            Self::DescribeConditionAppearance { .. } => "describe-appearance",
            Self::WriteCipher { .. } => "write-cipher",
            Self::DecipherCipher { .. }
            | Self::DecipherCipherWithForesight { .. }
            | Self::DecipherCipherWithHeroicInspiration { .. }
            | Self::DecipherCipherWithSpell { .. } => "decipher-cipher",
            Self::SelectNextChoice { .. } => "next-choice",
            Self::SelectPreviousChoice { .. } => "previous-choice",
            Self::InstallCharacter { .. } | Self::InstallCharacterAggregate { .. } => {
                "install-character"
            }
            Self::ChooseDeferredRecipe { .. } => "deferred-recipe",
            Self::ChooseDeferredFeature { .. } => "deferred-feature",
            Self::InstallWorld { .. } => "install-world",
            Self::ChooseSceneChoice { .. } => "scene-choice",
            Self::ChooseSceneChoiceWithForesight { .. } => "scene-choice-foresight",
            Self::ChooseSceneChoiceWithHeroicInspiration { .. } => "scene-choice-inspiration",
            Self::RollDice { .. } => "roll-dice",
            Self::UseTacticalMind { .. } => "tactical-mind",
            Self::UseActionSurge { .. } => "action-surge",
            Self::StartDuel { .. } => "start-duel",
            Self::CombatAction { .. } => "combat-action",
            Self::CombatActionAtTarget { .. } => "combat-action-targeted",
            Self::CombatActionAtTargetWithForesight { .. } => "combat-action-targeted-foresight",
            Self::CombatActionWithForesight { .. } => "combat-action-foresight",
            Self::CombatActionWithOpponentForesight { .. } => "combat-opponent-foresight",
            Self::UseAdditionalOpponentAttackForesight { .. } => {
                "additional-opponent-attack-foresight"
            }
            Self::UseAdditionalOpponentConditionSaveForesight { .. } => {
                "additional-opponent-condition-foresight"
            }
            Self::DeclineCombatReaction
            | Self::UseProtectionReaction
            | Self::UsePreparedCounter
            | Self::ResolveCombatReaction { .. }
            | Self::DeflectHostileSpell { .. }
            | Self::ResistCombatCondition { .. } => "combat-reaction",
            Self::StartTravel { .. } | Self::StartTravelAtPace { .. } | Self::AdvanceJourney => {
                "travel"
            }
            Self::Wait { .. } => "wait",
            Self::DismissWorldCondition { .. } => "dismiss-condition",
            Self::Rest
            | Self::RestWithPreparation { .. }
            | Self::RestWithCantripExchange { .. }
            | Self::RestWithMasteryExchange { .. }
            | Self::ShortRest
            | Self::ShortRestWithSlotRecovery { .. }
            | Self::ShortRestWithHitDice { .. }
            | Self::SpendShortRestHitDie
            | Self::SpendShortRestHitDieOf { .. }
            | Self::ShortRestWithSpellExchange { .. } => "rest",
            Self::UseMagicalAdrenaline => "magical-adrenaline",
            Self::Item(_) => "item",
            Self::Magic(_)
            | Self::FlexibleCasting { .. }
            | Self::CastSpellAtTarget { .. }
            | Self::CastSpellAtTargets { .. }
            | Self::CastSpellAtTargetWithForesight { .. }
            | Self::CastAdjustedSpellWithForesight { .. }
            | Self::CastRitualSpellAtTarget { .. }
            | Self::CastFreeSpellAtTarget { .. }
            | Self::CastSpellAtTargetWithMetamagic { .. }
            | Self::CastFreeSpellAtTargetWithMetamagic { .. }
            | Self::CastSpellAtTargetWithAdjustments { .. }
            | Self::CastSpellAtAreaPoint { .. } => "magic",
            Self::LevelUp(_) => "level-up",
            Self::CraftRecipe { .. }
            | Self::CraftRecipeWithForesight { .. }
            | Self::CraftRecipeWithHeroicInspiration { .. }
            | Self::CraftRecipeWithIngredientQuality { .. }
            | Self::DeconstructPotion { .. }
            | Self::DeconstructPotionWithHeroicInspiration { .. }
            | Self::DeconstructPotionWithForesight { .. } => "craft",
            Self::IdentifyMagicItem { .. } => "identify-item",
            Self::QuestSchool(_) => "quest-school",
        }
    }
}

/// Content-independent scene choice data passed to the game engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneChoiceSelection {
    /// Stable choice identifier.
    pub choice_id: String,
    /// Whether content hides this choice from the player.
    #[serde(default)]
    pub hidden: bool,
    /// Whether the content currently marks this choice as unavailable.
    pub disabled: bool,
    /// Optional condition required before this choice may resolve.
    pub condition: Option<SceneCondition>,
    /// Optional duel that starts after entering the choice target.
    pub combat: Option<DuelSetup>,
    /// Default destination when no check overrides it.
    pub target: Option<crate::ContentId>,
    /// Effects to apply after resolving the choice.
    pub effects: Vec<SceneEffect>,
    /// Optional visible ability check.
    pub check: Option<AbilityCheckDefinition>,
}

#[cfg(test)]
mod tests {
    use super::{LevelUpSelection, SceneChoiceSelection};

    #[test]
    fn old_scene_choice_payload_defaults_hidden_to_false() {
        let previous = r#"(choice_id: "ask_gate", disabled: false, condition: None, combat: None, target: None, effects: [], check: None)"#;

        let selection: SceneChoiceSelection =
            ron::from_str(previous).expect("older scene choice payload should decode");

        assert!(!selection.hidden);
    }

    #[test]
    fn old_level_up_selection_defaults_new_choice_fields() {
        let old_event_selection = r#"(class_id: "ww.casting.willpower", new_cantrips: [], new_spells: [], replacements: [])"#;

        let selection: LevelUpSelection =
            ron::from_str(old_event_selection).expect("older level-up payload should decode");

        assert!(selection.new_metamagic.is_empty());
        assert!(selection.new_feature_choices.is_empty());
        assert!(!selection.roll_hit_points);
    }
}
