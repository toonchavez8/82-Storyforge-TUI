//! Character creation choices and rule predicates.

use super::{ContentId, Deserialize, Serialize};

/// Categories of character choices understood by shared engine behavior.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CharacterChoiceKind {
    /// 2014 race or 2024 species selection.
    Species,
    /// Wands & Wizards House selection.
    House,
    /// Ancestry, blood, or heritage extension.
    Heritage,
    /// Primary class or Wands & Wizards casting style.
    Class,
    /// Subclass, archetype, or school of magic.
    Subclass,
    /// Narrative and mechanical background.
    Background,
    /// Wand definition or selection.
    Wand,
    /// Familiar or companion selection.
    Familiar,
    /// Starting equipment or equipment-package selection.
    Equipment,
    /// Feat selection.
    Feat,
    /// Skill proficiency selected during character creation.
    Skill,
    /// Spell learned during character creation.
    Spell,
    /// Metamagic option learned through class progression.
    Metamagic,
    /// Weapon kinds whose mastery properties are available to the character.
    WeaponMastery,
    /// Alignment selection.
    Alignment,
    /// Ruleset-defined category with no shared special behavior.
    Custom,
}

/// A creation category and its allowed selections.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreationCategoryDefinition {
    /// Stable category identifier.
    pub id: ContentId,
    /// Label shown during creation and on sheets.
    pub title: String,
    /// Shared semantic role.
    pub kind: CharacterChoiceKind,
    /// Minimum number of selected options.
    pub minimum: u8,
    /// Maximum number of selected options.
    pub maximum: u8,
    /// Minimum required during an active creation step, when different from the usual minimum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creation_minimum: Option<u8>,
    /// Maximum allowed during character creation, when different from the
    /// maximum used for later progression and completed characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creation_maximum: Option<u8>,
    /// Options that belong to this category.
    pub options: Vec<ContentId>,
    /// Requirements for selecting this category. Ordered steps can also gate visibility.
    #[serde(default)]
    pub prerequisites: Vec<RulePredicate>,
    /// Allow a completed character to make missing recipe-only choices in play.
    #[serde(default)]
    pub deferred_recipe_choice: bool,
    /// Allow a missing, granted class-feature choice to be selected during play.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deferred_feature_choice: bool,
}

/// One pack-granted group of ability increases that must be assigned by the
/// player during character creation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilityAdjustmentGrant {
    /// Option or feature that granted the increases.
    pub source: ContentId,
    /// Amount added for each assigned ability.
    pub amount: i16,
    /// Number of ability assignments required.
    pub count: u8,
    /// Optional maximum applied after the increase.
    pub maximum: Option<i16>,
    /// Eligible abilities. An empty list permits any configured ability.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_abilities: Vec<ContentId>,
}

/// One ordered screen in a ruleset-configured character-creation flow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreationStepDefinition {
    /// Stable step identifier.
    pub id: ContentId,
    /// Heading shown while this step is active.
    pub title: String,
    /// Player-facing instructions for completing the step.
    #[serde(default)]
    pub description: String,
    /// Behavior supplied by this step.
    pub kind: CreationStepKind,
    /// Requirements that must be true before this step is shown or validated.
    #[serde(default)]
    pub prerequisites: Vec<RulePredicate>,
}

/// Shared behaviors available to an ordered creation step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CreationStepKind {
    /// Select options from the referenced ruleset category.
    Category(ContentId),
    /// Enter the character's name and pronouns.
    Identity,
    /// Generate and assign the six ability scores.
    AbilityScores,
    /// Assign ability increases granted by selected pack content.
    AbilityAdjustments,
    /// Review and confirm the completed character.
    Review,
}

/// A numeric expression evaluated from character state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleFormula {
    /// Literal numeric value.
    Constant(i32),
    /// Modifier for a configured ability.
    AbilityModifier(ContentId),
    /// Character proficiency bonus.
    ProficiencyBonus,
    /// Total character level across all classes.
    TotalLevel,
    /// Character level in one class.
    ClassLevel(ContentId),
    /// Values indexed by class level, starting at level one. An absent class has value zero.
    ClassLevelTable(ContentId, Vec<i32>),
    /// Hit points contributed by one class using its hit die and configured ability.
    ClassHitPoints(ContentId),
    /// One value from a class's progression row at the character's current level.
    ClassMagicProgression(ContentId, ClassMagicValue),
    /// A named derived value from this ruleset.
    Derived(ContentId),
    /// Sum of all child expressions.
    Add(Vec<Self>),
    /// Product of all child expressions.
    Multiply(Vec<Self>),
    /// Half of an expression, rounded down toward negative infinity.
    HalfRoundedDown(Box<Self>),
    /// Lower of two expressions.
    Minimum(Box<Self>, Box<Self>),
    /// Higher of two expressions.
    Maximum(Box<Self>, Box<Self>),
}

/// A numeric value stored in a class magic progression row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClassMagicValue {
    /// Total cantrips known at the class level.
    CantripsKnown,
    /// Total leveled spells known at the class level.
    SpellsKnown,
    /// Sorcery point maximum at the class level.
    SorceryPoints,
    /// Number of metamagic choices available at the class level.
    MetamagicOptions,
}

/// A named derived value calculated from character source state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DerivedDefinition {
    /// Stable derived-value identifier.
    pub id: ContentId,
    /// Display label used by generic sheets.
    pub title: String,
    /// Formula used to calculate the value.
    pub formula: RuleFormula,
}

/// A declarative requirement checked before granting an option or feature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RulePredicate {
    /// Character selected a specific option.
    HasOption(ContentId),
    /// Character has a specific feature.
    HasFeature(ContentId),
    /// Character has proficiency in a named skill.
    HasSkillProficiency(ContentId),
    /// Character is proficient with a named tool or kit.
    HasToolProficiency(ContentId),
    /// Character is proficient with a named armor category.
    HasArmorProficiency(ContentId),
    /// Character speaks or understands the named language.
    HasLanguageProficiency(ContentId),
    /// Ability score meets a threshold.
    MinimumAbility {
        /// Ability being tested.
        ability: ContentId,
        /// Inclusive minimum score.
        score: i16,
    },
    /// Total character level meets a threshold.
    MinimumLevel(u8),
    /// Every child predicate must match.
    All(Vec<Self>),
    /// At least one child predicate must match.
    Any(Vec<Self>),
    /// Child predicate must not match.
    Not(Box<Self>),
}

/// Domains in which a character may be proficient.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ProficiencyDomain {
    /// Skill checks.
    Skill,
    /// Ability saving throws.
    SavingThrow,
    /// Languages.
    Language,
    /// Tools and kits.
    Tool,
    /// Armor categories.
    Armor,
    /// Weapon categories or individual weapons.
    Weapon,
    /// Spellcasting traditions or spell lists.
    Spell,
}
