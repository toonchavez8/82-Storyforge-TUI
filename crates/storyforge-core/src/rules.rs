use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ContentId;

/// Supported families of d20 rules represented by a ruleset pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RulesEdition {
    /// Classic fifth-edition rules first published in 2014.
    Dnd5e2014,
    /// Revised fifth-edition rules first published in 2024.
    Dnd5e2024,
    /// Wands & Wizards adaptation built on the 2014 chassis.
    WandsAndWizards,
    /// A user-authored rules family.
    Custom,
}

/// Runtime capabilities declared by one ruleset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesetCapabilities {
    /// Whether one character may hold levels in multiple classes.
    pub multiclass: bool,
    /// Highest supported total character level.
    pub maximum_level: u8,
    /// Highest supported spell level.
    pub maximum_spell_level: u8,
}

/// One configurable ability score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilityDefinition {
    /// Stable ability identifier.
    pub id: ContentId,
    /// Character-sheet label.
    pub title: String,
    /// Compact character-sheet label.
    pub abbreviation: String,
    /// Lowest legal player score.
    pub minimum: i16,
    /// Highest legal player score.
    pub maximum: i16,
}

/// One skill and the ability used by its default check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillDefinition {
    /// Stable skill identifier.
    pub id: ContentId,
    /// Character-sheet label.
    pub title: String,
    /// Ability used when no rule overrides the check.
    pub ability: ContentId,
    /// Alternate source or import names.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Author-facing summary of the skill's purpose.
    #[serde(default)]
    pub description: String,
}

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
    /// Options that belong to this category.
    pub options: Vec<ContentId>,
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
    /// A named derived value from this ruleset.
    Derived(ContentId),
    /// Sum of all child expressions.
    Add(Vec<Self>),
    /// Product of all child expressions.
    Multiply(Vec<Self>),
    /// Lower of two expressions.
    Minimum(Box<Self>, Box<Self>),
    /// Higher of two expressions.
    Maximum(Box<Self>, Box<Self>),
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

/// One safe, declarative state change granted by rules content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AtomicEffect {
    /// Adjust an ability score and optionally its cap.
    AdjustAbility {
        /// Ability to change.
        ability: ContentId,
        /// Signed score adjustment.
        amount: i16,
        /// Optional replacement maximum.
        maximum: Option<i16>,
    },
    /// Grant a proficiency in one domain.
    GrantProficiency {
        /// Proficiency domain.
        domain: ProficiencyDomain,
        /// Skill, ability, language, tool, armor, weapon, or spell-list ID.
        id: ContentId,
    },
    /// Grant another atomic feature.
    GrantFeature(ContentId),
    /// Grant a tracked resource with a formula-defined maximum.
    GrantResource {
        /// Resource definition.
        resource: ContentId,
        /// Maximum uses or points.
        maximum: RuleFormula,
    },
    /// Grant spell slots at one spell level.
    GrantSpellSlots {
        /// Spell level, starting at one.
        level: u8,
        /// Maximum slots at this character level.
        maximum: RuleFormula,
    },
    /// Grant one or more ability increases that must be assigned during
    /// character creation.
    GrantAbilityChoice {
        /// Amount added for each selected ability.
        amount: i16,
        /// Number of ability selections granted by this effect.
        count: u8,
        /// Optional maximum applied after the increase.
        maximum: Option<i16>,
    },
    /// Set the class hit die.
    SetHitDie {
        /// Number of die sides.
        sides: u16,
    },
    /// Set the ability used for spellcasting calculations.
    SetCastingAbility(ContentId),
    /// Add a formula-derived modifier to a derived statistic.
    AddModifier {
        /// Derived statistic identifier.
        target: ContentId,
        /// Modifier expression.
        value: RuleFormula,
    },
    /// Grant an additional configured character choice.
    GrantChoice {
        /// Category from which options are chosen.
        category: ContentId,
        /// Minimum choices.
        minimum: u8,
        /// Maximum choices.
        maximum: u8,
    },
    /// Add one spell to the character's known-spell list.
    LearnSpell(ContentId),
}

/// Structured player-facing material attached to a character option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum OptionDetailBlock {
    /// One or more prose paragraphs, optionally grouped under a heading.
    Prose {
        /// Optional local heading.
        #[serde(default)]
        title: Option<String>,
        /// Paragraphs rendered in source order.
        paragraphs: Vec<String>,
    },
    /// A compact labeled rules callout.
    Callout {
        /// Callout heading.
        title: String,
        /// Callout body.
        body: String,
    },
    /// A rectangular table whose rows must match the configured columns.
    Table {
        /// Optional table heading.
        #[serde(default)]
        title: Option<String>,
        /// Column headings.
        columns: Vec<String>,
        /// Cells for each row, in column order.
        rows: Vec<Vec<String>>,
    },
}

/// A reusable atomic feature composed from declarative effects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureDefinition {
    /// Stable feature identifier.
    pub id: ContentId,
    /// Display name.
    pub title: String,
    /// Rules summary.
    pub description: String,
    /// Requirements that must all be met.
    #[serde(default)]
    pub prerequisites: Vec<RulePredicate>,
    /// Effects applied when the feature is active.
    #[serde(default)]
    pub effects: Vec<AtomicEffect>,
}

/// One spell or magical technique supplied by a ruleset pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellDefinition {
    /// Stable spell identifier.
    pub id: ContentId,
    /// Display name.
    pub title: String,
    /// Spell level, where zero represents a cantrip.
    pub level: u8,
    /// School or tradition used by the ruleset.
    pub school: String,
    /// Player-facing rules summary.
    pub description: String,
}

/// A class progression entry used by generic characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassDefinition {
    /// Stable class identifier.
    pub id: ContentId,
    /// Display name.
    pub title: String,
    /// Hit die sides granted by this class.
    pub hit_die: u16,
    /// Requirements for taking the first level in the class.
    #[serde(default)]
    pub prerequisites: Vec<RulePredicate>,
    /// Requirements for adding this class after another class.
    #[serde(default)]
    pub multiclass_prerequisites: Vec<RulePredicate>,
}

/// Typed extension value carried by user-authored rules content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleValue {
    /// Text value.
    Text(String),
    /// Integer value.
    Integer(i32),
    /// Boolean value.
    Boolean(bool),
    /// Reference to another content definition.
    Id(ContentId),
    /// Ordered collection of extension values.
    List(Vec<Self>),
}

/// One selectable ruleset option, assembled from atomic effects and features.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterOptionDefinition {
    /// Stable option identifier.
    pub id: ContentId,
    /// Category containing this option.
    pub category: ContentId,
    /// Display name.
    pub title: String,
    /// Rules and narrative summary.
    pub description: String,
    /// Long-form prose, callouts, and tables rendered in the details panel.
    #[serde(default)]
    pub details: Vec<OptionDetailBlock>,
    /// Requirements that must all be met.
    #[serde(default)]
    pub prerequisites: Vec<RulePredicate>,
    /// Direct effects supplied by the option.
    #[serde(default)]
    pub effects: Vec<AtomicEffect>,
    /// Reusable features granted by the option.
    #[serde(default)]
    pub features: Vec<ContentId>,
    /// Ruleset-defined typed values such as wand wood, core, or length.
    #[serde(default)]
    pub values: BTreeMap<String, RuleValue>,
}

/// A tracked ruleset-specific character resource.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceDefinition {
    /// Stable resource identifier.
    pub id: ContentId,
    /// Character-sheet label.
    pub title: String,
    /// Default maximum formula.
    pub maximum: RuleFormula,
    /// Rest or event key that restores the resource.
    pub recovery: Option<String>,
}

/// All atomic character content loaded from a ruleset catalog.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesetCatalog {
    /// Ability definitions.
    #[serde(default)]
    pub abilities: Vec<AbilityDefinition>,
    /// Skill definitions.
    #[serde(default)]
    pub skills: Vec<SkillDefinition>,
    /// Creation categories.
    #[serde(default)]
    pub creation_categories: Vec<CreationCategoryDefinition>,
    /// Ordered character-creation screens. Empty means a legacy host flow.
    #[serde(default)]
    pub creation_steps: Vec<CreationStepDefinition>,
    /// Selectable character options.
    #[serde(default)]
    pub options: Vec<CharacterOptionDefinition>,
    /// Reusable atomic features.
    #[serde(default)]
    pub features: Vec<FeatureDefinition>,
    /// Ruleset-specific resources.
    #[serde(default)]
    pub resources: Vec<ResourceDefinition>,
    /// Spells and magical techniques available to the ruleset.
    #[serde(default)]
    pub spells: Vec<SpellDefinition>,
    /// Named values used by formulas and generic character sheets.
    #[serde(default)]
    pub derived: Vec<DerivedDefinition>,
    /// Multiclassable class definitions.
    #[serde(default)]
    pub classes: Vec<ClassDefinition>,
}

/// Shared widgets available to ruleset-configured character sheets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SheetFieldKind {
    /// Single text value.
    Text,
    /// Single numeric value.
    Number,
    /// Ability score and modifier grid.
    Abilities,
    /// Saving throw proficiency list.
    SavingThrows,
    /// Skill proficiency list.
    Skills,
    /// Tracked resource.
    Resource,
    /// Selected options or granted features.
    Features,
    /// Inventory and currency.
    Inventory,
    /// Spellcasting statistics and spells.
    Spellcasting,
    /// Familiar or companion statistics.
    Familiar,
    /// Wands & Wizards wand details.
    Wand,
    /// Calendar or class schedule.
    Schedule,
}

/// One field rendered inside a configured sheet section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetFieldDefinition {
    /// Stable field identifier.
    pub id: ContentId,
    /// Field label.
    pub label: String,
    /// Shared renderer.
    pub kind: SheetFieldKind,
    /// Character value path or referenced content ID.
    pub source: String,
}

/// A titled group of character-sheet fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetSectionDefinition {
    /// Stable section identifier.
    pub id: ContentId,
    /// Section title.
    pub title: String,
    /// Ordered fields in this section.
    pub fields: Vec<SheetFieldDefinition>,
}

/// Ruleset-configured character sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterSheetDefinition {
    /// Sheet title.
    pub title: String,
    /// Ordered sheet sections.
    pub sections: Vec<SheetSectionDefinition>,
}
