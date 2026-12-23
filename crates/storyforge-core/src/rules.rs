use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    Ability, AbilityCheckTag, CharacterAggregate, ContentId, DiceGroup, RollMode, SpellPreparation,
};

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
    /// Maximum simultaneously attuned items, or `None` when the pack does not
    /// define attunement.
    #[serde(default)]
    pub attunement_limit: Option<u8>,
}

/// A profile-defined effect applied at or above one exhaustion level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExhaustionPenalty {
    /// First level at which the penalty applies.
    pub minimum_level: u8,
    /// Typed penalty understood by the shared engine.
    pub effect: ExhaustionPenaltyEffect,
}

/// Supported declarative exhaustion penalties.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExhaustionPenaltyEffect {
    /// Disadvantage on ability checks.
    DisadvantageOnAbilityChecks,
    /// Halve the creature's movement speed.
    HalveSpeed,
    /// Disadvantage on attack rolls and saving throws.
    DisadvantageOnAttacksAndSaves,
    /// Halve the creature's maximum hit points.
    HalveMaximumHitPoints,
    /// The creature's movement speed becomes zero.
    SpeedZero,
    /// Subtract a fixed amount per exhaustion level from every d20 test.
    D20TestPenaltyPerLevel {
        /// Points subtracted per level.
        points: u8,
    },
    /// Reduce speed by a fixed distance per exhaustion level.
    SpeedReductionPerLevel {
        /// Feet subtracted per level.
        feet: u8,
    },
}

/// Edition-specific exhaustion rules supplied by a ruleset pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExhaustionRules {
    /// Highest exhaustion level represented by the ruleset.
    pub maximum_level: u8,
    /// Level at which the creature dies.
    pub death_level: u8,
    /// Levels removed when a qualifying long rest finishes.
    pub long_rest_recovery_levels: u8,
    /// Whether long-rest recovery requires food and drink during the rest.
    #[serde(default)]
    pub long_rest_requires_food_and_drink: bool,
    /// Cumulative penalties; every entry applies once `minimum_level` is met.
    #[serde(default)]
    pub penalties: Vec<ExhaustionPenalty>,
}

/// Exhaustion consequences resolved for one current level.
#[expect(
    clippy::struct_excessive_bools,
    reason = "ruleset penalties are independent and may apply at the same level"
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExhaustionEffects {
    /// Ability checks roll with disadvantage.
    pub ability_check_disadvantage: bool,
    /// Attack rolls and saving throws roll with disadvantage.
    pub attack_and_save_disadvantage: bool,
    /// Speed is halved before flat reductions are applied.
    pub speed_halved: bool,
    /// Speed is reduced to zero.
    pub speed_zero: bool,
    /// Maximum hit points are halved.
    pub maximum_hit_points_halved: bool,
    /// Fixed penalty subtracted from each d20 test.
    pub d20_test_penalty: u16,
    /// Fixed speed reduction in feet.
    pub speed_reduction_feet: u16,
    /// The current level has reached the profile's death threshold.
    pub dead: bool,
}

impl ExhaustionRules {
    /// Resolves the cumulative exhaustion effects for a creature's level.
    #[must_use]
    pub fn effects_at_level(&self, level: u8) -> ExhaustionEffects {
        let active_level = level.min(self.maximum_level);
        let mut effects = ExhaustionEffects {
            dead: level >= self.death_level,
            ..ExhaustionEffects::default()
        };
        for penalty in &self.penalties {
            if active_level < penalty.minimum_level {
                continue;
            }
            match &penalty.effect {
                ExhaustionPenaltyEffect::DisadvantageOnAbilityChecks => {
                    effects.ability_check_disadvantage = true;
                }
                ExhaustionPenaltyEffect::HalveSpeed => effects.speed_halved = true,
                ExhaustionPenaltyEffect::DisadvantageOnAttacksAndSaves => {
                    effects.attack_and_save_disadvantage = true;
                }
                ExhaustionPenaltyEffect::HalveMaximumHitPoints => {
                    effects.maximum_hit_points_halved = true;
                }
                ExhaustionPenaltyEffect::SpeedZero => effects.speed_zero = true,
                ExhaustionPenaltyEffect::D20TestPenaltyPerLevel { points } => {
                    effects.d20_test_penalty = effects
                        .d20_test_penalty
                        .saturating_add(u16::from(*points).saturating_mul(u16::from(active_level)));
                }
                ExhaustionPenaltyEffect::SpeedReductionPerLevel { feet } => {
                    effects.speed_reduction_feet = effects
                        .speed_reduction_feet
                        .saturating_add(u16::from(*feet).saturating_mul(u16::from(active_level)));
                }
            }
        }
        effects
    }

    /// Returns the maximum hit points after applying this profile's effects
    /// at `level` to an otherwise-normal maximum.
    #[must_use]
    pub fn maximum_hit_points_at_level(&self, level: u8, normal_maximum: i32) -> i32 {
        if self.effects_at_level(level).maximum_hit_points_halved {
            (normal_maximum / 2).max(1)
        } else {
            normal_maximum
        }
    }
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
    /// Metamagic option learned through class progression.
    Metamagic,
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

/// Broad kind of a ruleset-defined inventory item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    /// Clothing, gear, or other carried equipment.
    Equipment,
    /// A tool, kit, or implement.
    Tool,
    /// A consumable item.
    Consumable,
    /// Currency carried as inventory entries.
    Currency,
}

/// One typed inventory item supplied by a ruleset pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemDefinition {
    /// Stable item identifier.
    pub id: ContentId,
    /// Character-sheet name.
    pub title: String,
    /// Broad item category used by shared systems.
    pub kind: ItemKind,
    /// Short rules or contents summary.
    #[serde(default)]
    pub description: String,
    /// Namespaced item classifications used by pack filters and inventories.
    #[serde(default)]
    pub tags: BTreeSet<ContentId>,
    /// Formula modifiers contributed while an owned instance is equipped.
    ///
    /// These are recalculated from equipped instances instead of being stored
    /// permanently on a character.
    #[serde(default)]
    pub modifiers: BTreeMap<ContentId, Vec<RuleFormula>>,
    /// Optional runtime inventory limits for systems that use stacks or
    /// unique item instances. Older packs can omit this until item play is
    /// enabled for their campaign.
    #[serde(default)]
    pub inventory: Option<crate::InventoryItemRules>,
    /// Effects of using a unique dose, keyed by its actual quality.
    #[serde(default)]
    pub use_effects: BTreeMap<crate::ItemQuality, ItemUseEffect>,
    /// Armor proficiency needed to use this equipped item without penalties.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_proficiency: Option<ContentId>,
    /// Optional score and movement penalty for wearing this armor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_strength_requirement: Option<ArmorStrengthRequirement>,
    /// Skill checks made with this item equipped have disadvantage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipped_skill_disadvantage: Option<ContentId>,
    /// Optional combat profile for an equipped weapon item.
    #[serde(default)]
    pub weapon_profile: Option<WeaponProfile>,
}

/// Ability score required to avoid an armor's movement penalty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArmorStrengthRequirement {
    /// Ability score checked while the armor is worn.
    pub ability: ContentId,
    /// Minimum score required to avoid the penalty.
    pub minimum_score: i16,
    /// Walking speed reduction in feet when the score is below the minimum.
    pub speed_penalty_feet: u16,
}

/// Pack-authored attack and damage rules for one equipped weapon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeaponProfile {
    /// Ability used for the attack roll and damage modifier.
    pub attack_ability: Ability,
    /// Dice rolled when the weapon hits.
    pub damage_dice: Vec<DiceGroup>,
    /// Typed damage category used by resistances.
    pub damage_type: ContentId,
    /// Maximum authored duel distance in feet, including long range for ranged weapons.
    pub reach_feet: u16,
    /// Normal range for a ranged weapon. Distances above it impose Disadvantage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal_range_feet: Option<u16>,
    /// Whether this weapon has the light property.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub light: bool,
    /// Whether attacking with this weapon requires both hands.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub two_handed: bool,
    /// Weapon proficiency identifier that grants proficiency bonus when known.
    pub proficiency: ContentId,
    /// Whether attacks with this weapon count as magical for damage resistance.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub magical: bool,
}

impl ItemDefinition {
    /// Returns whether the inventory profile can represent one consumable dose.
    #[must_use]
    pub fn is_single_dose(&self) -> bool {
        self.kind == ItemKind::Consumable
            && self.inventory.as_ref().is_some_and(|profile| {
                profile.stack_limit.is_none()
                    && profile.equipment_slot.is_none()
                    && !profile.quest_item
                    && !profile.requires_attunement
            })
    }
}

/// A named condition that stays on the player until the next scene entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneStatus {
    /// Stable condition identifier from the pack.
    pub id: ContentId,
    /// Display name for the character sheet and log.
    pub title: String,
}

/// What happens when the player consumes one dose of this quality.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemUseEffect {
    /// Dice rolled for hit points restored.
    #[serde(default)]
    pub healing: Vec<DiceGroup>,
    /// Flat modifier added to the healing roll.
    #[serde(default)]
    pub modifier: i16,
    /// Optional condition visible until Storyforge enters another scene.
    #[serde(default)]
    pub scene_status: Option<SceneStatus>,
    /// Stabilize a downed living creature in the active duel.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stabilizes_downed_creature: bool,
    /// Remove this condition from a nearby opponent when a spell caused it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removes_magical_condition: Option<ContentId>,
    /// Apply a finite condition to the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timed_condition: Option<TimedItemCondition>,
}

/// A condition applied by an item for a fixed number of six-second rounds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimedItemCondition {
    /// Condition supplied by the active ruleset.
    pub condition: ContentId,
    /// Duration in combat rounds, also tracked by the world clock.
    pub rounds: u16,
    /// Remove matching conditions from the user when the dose is applied.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removes_condition_tags: Vec<ConditionTag>,
}

impl ItemUseEffect {
    /// Checks that the dose has one supported effect.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let non_healing_effects = u8::from(self.stabilizes_downed_creature)
            + u8::from(self.removes_magical_condition.is_some())
            + u8::from(self.timed_condition.is_some());
        if non_healing_effects > 1
            || self.timed_condition.as_ref().is_some_and(|effect| {
                effect.rounds == 0
                    || effect
                        .removes_condition_tags
                        .iter()
                        .enumerate()
                        .any(|(index, tag)| effect.removes_condition_tags[..index].contains(tag))
            })
        {
            return false;
        }
        if non_healing_effects == 1 {
            return self.healing.is_empty() && self.modifier == 0 && self.scene_status.is_none();
        }
        let mut minimum = 0_i32;
        let mut maximum = 0_i32;
        for group in &self.healing {
            if group.count == 0 || group.sides == 0 {
                return false;
            }
            minimum += i32::from(group.count);
            maximum += i32::from(group.count) * i32::from(group.sides);
            if maximum > i32::from(i16::MAX) {
                return false;
            }
        }
        !self.healing.is_empty()
            && minimum + i32::from(self.modifier) > 0
            && maximum + i32::from(self.modifier) <= i32::from(i16::MAX)
            && self
                .scene_status
                .as_ref()
                .is_none_or(|status| !status.title.trim().is_empty())
    }
}

/// One safe, declarative state change granted by rules content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AtomicEffect {
    /// Protect the resting group from surprise while the character keeps watch.
    ProtectRestingGroupWhileWatching,
    /// Reroll each short-rest Hit Die whose face is below proficiency once.
    RerollLowHitDice,
    /// Set a minimum for healing from a rolled Hit Die.
    MinimumHitDieHealing {
        /// Multiply the Hit Dice profile's ability modifier by this amount.
        ability_multiplier: u8,
        /// Absolute minimum healing per die.
        minimum: u8,
    },
    /// Set the character's physical size while this feature is active.
    SetCreatureSize(crate::CreatureSize),
    /// Set the movement cost of standing from prone in feet.
    SetStandingMovementCost(u16),
    /// Remove the extra movement cost of climbing.
    IgnoreClimbingMovementCost,
    /// Allow movement through the occupied space of a larger creature.
    MoveThroughLargerCreatures,
    /// Count as additional size categories for carrying and lifting only.
    IncreaseCarryingSize(u8),
    /// Allow the character to change appearance and adapt to water as an action.
    GrantMetamorphMagic,
    /// Permit writing ciphers using the named ability score and proficiency bonus.
    GrantWrittenCiphers {
        /// Ability score used to calculate the cipher difficulty.
        ability: ContentId,
        /// Derived proficiency bonus used to calculate the difficulty.
        proficiency: ContentId,
    },
    /// Always know north and the time until the next solar boundary.
    KnowNorthAndDaylight,
    /// Recall the narrative of scenes visited within this many days.
    RecallSeenScenes {
        /// Length of the recall window in campaign days.
        days: u8,
    },
    /// Adjust an ability score and optionally its cap.
    AdjustAbility {
        /// Ability to change.
        ability: ContentId,
        /// Signed score adjustment.
        amount: i16,
        /// Optional replacement maximum.
        maximum: Option<i16>,
    },
    /// Apply a temporary ability penalty, save Disadvantage, and unremovable
    /// exhaustion from a full-moon sunset through the listed following days.
    LunarRecovery {
        /// Ability penalized and subject to save Disadvantage.
        ability: ContentId,
        /// Points subtracted from the ability score during recovery.
        score_penalty: u8,
        /// Exhaustion levels added while recovering.
        exhaustion_levels: u8,
        /// Number of calendar days after the transformation day.
        days_after: u8,
    },
    /// Place the character under Headmaster control during full-moon nights.
    LunarTransformation {
        /// Alignment displayed while the transformation is active.
        alignment: String,
    },
    /// Grant a proficiency in one domain.
    GrantProficiency {
        /// Proficiency domain.
        domain: ProficiencyDomain,
        /// Skill, ability, language, tool, armor, weapon, or spell-list ID.
        id: ContentId,
    },
    /// Add Armor Class while an equipped item has the specified tag.
    ///
    /// Multiple matching items activate the bonus only once per feature.
    ArmorClassBonusWhileEquipped {
        /// Tag identifying an item that activates this bonus.
        item_tag: ContentId,
        /// Positive Armor Class bonus.
        bonus: u8,
    },
    /// Ignore the movement penalty from an armor's ability requirement.
    IgnoreArmorStrengthSpeedPenalty,
    /// Add damage to strikes with an equipped weapon bearing the specified tag.
    ///
    /// Packs can tag weapons whose profile satisfies a style's requirements.
    WeaponDamageBonusWhileEquipped {
        /// Tag identifying the qualifying weapon profile.
        item_tag: ContentId,
        /// Positive bonus added once to each qualifying damage roll.
        bonus: u8,
    },
    /// Add damage with a tagged weapon while no second weapon is equipped.
    WeaponDamageBonusWhileSoleWeaponEquipped {
        /// Tag identifying the qualifying weapon profile.
        item_tag: ContentId,
        /// Positive bonus added to each qualifying damage roll.
        bonus: u8,
    },
    /// Add the ability modifier to damage from the second weapon in two-weapon fighting.
    OffhandWeaponAbilityModifier,
    /// Add to attacks with an equipped weapon bearing the specified tag.
    WeaponAttackBonusWhileEquipped {
        /// Tag identifying the qualifying weapon profile.
        item_tag: ContentId,
        /// Positive bonus added to each qualifying attack roll.
        bonus: u8,
    },
    /// Permit one reroll of each low weapon damage die for a tagged equipped weapon.
    RerollLowWeaponDamageDiceWhileEquipped {
        /// Tag identifying weapons wielded in the qualifying manner.
        item_tag: ContentId,
        /// Highest die face eligible for a reroll.
        maximum: u8,
    },
    /// Grant Advantage on saves against effects that apply a condition with this tag.
    ///
    /// This passive effect is resolved from an active feature definition when
    /// its character is the target of a supported saving throw.
    GrantSaveAdvantageAgainst(ConditionTag),
    /// Grant save Advantage against a condition tag unless that same condition
    /// also carries the excluded source tag.
    ///
    /// This supports rules such as Bravehearted, whose fear protection does
    /// not apply to fear caused by Dementors.
    GrantSaveAdvantageAgainstExcept {
        /// Condition tag that grants Advantage.
        condition_tag: ConditionTag,
        /// Source tag that suppresses the Advantage for this condition.
        excluded_tag: ConditionTag,
    },
    /// Grant Advantage on saving throws against supported magical effects.
    ///
    /// The listed abilities qualify only when the save is resolved through the
    /// spell-effect pipeline.
    GrantMagicSavingThrowAdvantage {
        /// Abilities whose saves receive Advantage.
        abilities: Vec<Ability>,
    },
    /// Grant Advantage on Constitution saves to maintain concentration after taking damage.
    GrantConcentrationSaveAdvantage,
    /// Treat a proficient ability check's d20 result below a minimum as that
    /// minimum for checks using one of the listed abilities.
    ///
    /// This is a passive feature effect. The check must name a skill and the
    /// character must have proficiency in that skill.
    FloorProficientAbilityCheckD20 {
        /// Abilities whose proficient checks receive the floor.
        abilities: Vec<ContentId>,
        /// Minimum d20 face, from one through twenty.
        minimum: u8,
    },
    /// Grant Advantage on ability checks matching an ability and situation tag.
    ///
    /// This is a passive feature effect resolved from an active feature when
    /// an authored scene check names one of the listed tags.
    GrantAbilityCheckAdvantage {
        /// Ability used by the qualifying checks.
        ability: Ability,
        /// Narrative situations that qualify for Advantage.
        tags: Vec<AbilityCheckTag>,
    },
    /// Add the character's proficiency bonus to matching ability checks.
    ///
    /// This passive does not require proficiency in a named skill. It applies
    /// only when an authored check matches both the ability and one of the
    /// situation tags.
    AddProficiencyBonusToAbilityCheck {
        /// Ability used by the qualifying checks.
        ability: Ability,
        /// Narrative situations that qualify for the bonus.
        tags: Vec<AbilityCheckTag>,
    },
    /// Grant Advantage on checks using one of the listed skills in tagged situations.
    ///
    /// This is a passive feature effect resolved from an active feature when
    /// an authored scene check names a listed skill and situation tag.
    GrantSkillCheckAdvantage {
        /// Optional ability required for the check.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ability: Option<Ability>,
        /// Skills that qualify for Advantage.
        skills: Vec<ContentId>,
        /// Narrative situations that qualify for Advantage.
        tags: Vec<AbilityCheckTag>,
    },
    /// Add a bonus to passive checks using the specified ability and skill.
    AddPassiveSkillBonus {
        /// Ability used by the check.
        ability: Ability,
        /// Skill used by the check.
        skill: ContentId,
        /// Bonus to the passive score.
        bonus: i16,
    },
    /// Ignore the configured fast-travel penalty to passive observation.
    IgnoreFastTravelPassivePenalty,
    /// Ignore the difficult-terrain travel time penalty for the group.
    IgnoreDifficultTerrainWhileTraveling,
    /// Prevent surprise at the beginning of combat while the character is conscious.
    PreventSurpriseWhileConscious,
    /// Reveal the broad attitude of present social actors.
    SenseIntelligentAttitudes,
    /// Sense a visible creature's current hit points after observing it for
    /// this many seconds. A duel round represents six seconds.
    SenseHitPointsAfterObservation {
        /// Required uninterrupted observation time in seconds.
        seconds: u16,
    },
    /// Grant stored d20 results after a long rest, with an improved pool at a later level.
    GrantForesight {
        /// Classes whose levels determine the size of the pool.
        classes: Vec<ContentId>,
        /// Number of d20 results before the improvement.
        rolls: u8,
        /// Class level at which the improved pool becomes available.
        improved_at_level: u8,
        /// Number of results in the improved pool.
        improved_rolls: u8,
    },
    /// Grant Advantage on saving throws to avoid or resist a trap.
    GrantTrapSavingThrowAdvantage,
    /// Reduce damage dealt by traps by half.
    ResistTrapDamage,
    /// Add one ability modifier to a check when it uses a named proficient skill.
    ///
    /// This is a passive feature effect. Proficiency must already apply to the
    /// check; the configured ability modifier is added separately from the
    /// check's normal ability modifier and proficiency bonus.
    AddAbilityModifierToProficientSkillCheck {
        /// Skill whose proficiency qualifies the check.
        skill: ContentId,
        /// Ability modifier added when the check qualifies.
        ability: Ability,
    },
    /// Add a pack-defined bonus to healing from leveled spells.
    ///
    /// The bonus is `base_bonus + bonus_per_spell_level * effective_spell_level`
    /// when the effective spell level meets `minimum_spell_level`.
    BonusSpellHealing {
        /// Minimum effective spell level that receives the bonus.
        minimum_spell_level: u8,
        /// Flat bonus applied to qualifying healing.
        base_bonus: u16,
        /// Additional bonus for each effective spell level.
        bonus_per_spell_level: u16,
    },
    /// Add configured dice to the first damage roll of a damaging spell cast.
    ///
    /// The damage resolver consumes this passive once per cast. Area spells
    /// share the bonus as part of their single shared damage roll.
    BonusSpellDamageDice {
        /// Dice groups added to one resolved damage roll.
        dice: Vec<DiceGroup>,
    },
    /// Halve typed spell and hazard damage received by this character.
    ///
    /// This passive is read from the target's active features and applies
    /// after saving-throw damage adjustments in combat paths that carry a
    /// damage type. Rulesets can separately attach the same typed resistance
    /// to timed conditions through [`ConditionDamageResistance`].
    ResistDamageType {
        /// Damage type that this character resists.
        damage_type: ContentId,
    },
    /// Double damage of one type dealt to this character.
    ///
    /// The passive is read from active character features and combines with
    /// resistance of the same type to produce normal damage. Rulesets can
    /// attach the same typed vulnerability to timed conditions through
    /// [`ConditionDamageVulnerability`].
    VulnerableToDamageType {
        /// Damage type that deals double damage to this character.
        damage_type: ContentId,
    },
    /// Prevent typed damage of one kind to this character.
    ///
    /// This passive is read from active character features and takes
    /// precedence over damage resistance and vulnerability in supported duel
    /// damage paths.
    ImmuneToDamageType {
        /// Damage type that cannot harm this character.
        damage_type: ContentId,
    },
    /// Double the radius of modeled area Charms cast by the character.
    ///
    /// The current duel area model represents spheres by radius. Other area
    /// shapes need their own geometry before this passive can apply to them.
    DoubleCharmAreaSize,
    /// Add half the character's Dexterity modifier, rounded up, to spell attacks.
    ///
    /// This passive applies to the spell attack modifier only. Spell save DCs,
    /// weapon attacks, and other attack rolls keep their normal formulas.
    BonusHalfDexterityToSpellAttack,
    /// Ignore half cover and treat three-quarters cover as half cover for ranged spell attacks.
    ReduceCoverForRangedSpellAttacks,
    /// Add the character's proficiency bonus to unarmed strike damage.
    ///
    /// The bonus applies to the damage roll after the baseline unarmed strike
    /// minimum is calculated. Other attack damage and ability checks are not
    /// affected.
    BonusProficiencyToUnarmedStrikeDamage,
    /// Replace the normal one-point unarmed damage die with this die.
    ///
    /// The Strength modifier and other unarmed damage bonuses still apply.
    UnarmedStrikeDamageDie(u8),
    /// Grant Advantage on attacks against a creature grappled by this character.
    GrantAttackAdvantageAgainstGrappled,
    /// Ignore attack disadvantage caused by broomstick flight.
    IgnoreBroomstickFlightAttackDisadvantage,
    /// Allow the listed known spells without a wand or somatic components.
    AllowWandlessCasting {
        /// Spells that can be cast without these requirements.
        spells: Vec<ContentId>,
    },
    /// Offer a bonus-action grapple after a successful unarmed strike.
    GrantBonusGrappleAfterUnarmedHit,
    /// Allow a grapple contest to restrain both participants until the hold ends.
    GrantGrapplePin,
    /// Allow a grapple contest to strike and knock the held target prone.
    GrantGrappleTakedown,
    /// Allow a grapple contest to disarm the held target.
    GrantGrappleDisarm,
    /// Set the minimum number of attacks made by a supported Attack action.
    ///
    /// When several active features provide a count, the greatest count wins;
    /// Extra Attack features from different classes therefore do not stack.
    AttackActionAttackCount {
        /// Total attacks made when taking the Attack action, from two to twenty.
        attacks: u8,
    },
    /// Restore one die plus the granting class level using a tracked bonus action.
    ClassHealing {
        /// Class whose level is added to the roll.
        class: ContentId,
        /// Resource spent on each use.
        resource: ContentId,
        /// Number of sides on the healing die.
        die_sides: u8,
    },
    /// Allow Healing spells with being-only targets to target beasts.
    ///
    /// This passive is resolved when a known Healing spell targets a visible
    /// beast within the spell's configured range.
    AllowHealingSpellsOnBeasts,
    /// Double the range of Healing spells, with touch spells reaching 60 feet.
    ExtendHealingSpellRange,
    /// Grant Advantage on saving throws against spells carrying this source tag.
    GrantSaveAdvantageAgainstSpellTag(SpellTag),
    /// Treat spells with this source tag as cast at a higher level.
    /// The increase is capped by the caster's highest available spell slot.
    IncreaseTaggedSpellLevel {
        /// Source classification of affected spells.
        tag: SpellTag,
        /// Number of additional effective levels, from one through nine.
        levels: u8,
    },
    /// Allows this character to cast known spells with the ritual tag.
    ///
    /// This passive capability is checked by the spell-casting command; it
    /// does not change the character aggregate.
    RitualCasting,
    /// Deflect a hostile spell that targets this character or includes them
    /// in its area, then optionally redirect it to an eligible creature.
    ///
    /// The character must know the incoming spell and spend the configured
    /// Sorcery Point cost per cast level. Deflection automatically succeeds on
    /// the character's saving throw against that spell.
    DeflectIncomingSpell {
        /// Sorcery Points spent for each level of the incoming spell.
        sorcery_points_per_spell_level: u8,
        /// Maximum distance in feet for an optional redirected target.
        redirection_range_feet: u16,
    },
    /// Grant another atomic feature.
    GrantFeature(ContentId),
    /// Grant a Metamagic option through an active feature without adding a
    /// level-up option selection.
    GrantMetamagicOption(ContentId),
    /// Let any spell be cast with the action after Quickened Spell.
    AllowLeveledActionSpellAfterQuickened,
    /// Grant a tracked resource with a formula-defined maximum.
    GrantResource {
        /// Resource definition.
        resource: ContentId,
        /// Maximum uses or points.
        maximum: RuleFormula,
    },
    /// Allow a player to spend the granted resource to reroll one die.
    HeroicInspiration {
        /// Single-use resource spent by the reroll.
        resource: ContentId,
    },
    /// Allow the player to resist one condition caused by a hostile spell.
    ///
    /// The tracked resource is spent when the player accepts the reaction and
    /// recovers according to its ruleset resource definition.
    ResistOneConditionOncePerLongRest {
        /// Long-rest resource consumed by the reaction.
        resource: ContentId,
    },
    /// Let the character charm one attracted humanoid as a combat action.
    ///
    /// All target, save, duration, and recharge mechanics are supplied by the
    /// active ruleset. The duel model requires the encounter to author the
    /// target as humanoid, visible, and attracted to the character.
    CharmHumanoid {
        /// Long-rest resource consumed by the action.
        resource: ContentId,
        /// Maximum target distance in feet.
        range_feet: u16,
        /// Ability used for the target's saving throw.
        save_ability: ContentId,
        /// Formula for the saving throw DC.
        save_dc: RuleFormula,
        /// Condition applied when the target fails its save.
        condition: ContentId,
        /// Duration of the condition in duel rounds.
        duration_rounds: u16,
        /// Whether a hostile target has Advantage on its save.
        advantage_if_hostile: bool,
    },
    /// Use an action to calm a hostile beast with a Wisdom skill check.
    CalmBeast {
        /// Resource spent on each attempt and recovered on a short or long rest.
        resource: ContentId,
        /// Skill used for the Wisdom check.
        skill: ContentId,
        /// Difficulty selected by the ruleset for this check.
        dc: u8,
        /// Persistent condition that suppresses hostile responses until harm.
        condition: ContentId,
    },
    /// Study authored creature tracks and optionally mark the creature as Hunted.
    StudyCreatureTracks,
    /// Sense the direction and distance of a Hunted creature while tracking it.
    SenseHuntedCreature {
        /// Maximum sensing distance in feet.
        range_feet: u16,
    },
    /// Sense magical sources through concentration in the configured area.
    SenseMagic {
        /// Range and material thresholds for the sense.
        profile: crate::MagicSenseProfile,
    },
    /// See dim light and darkness within the configured distance.
    Darkvision {
        /// Maximum darkvision distance in feet.
        range_feet: u16,
    },
    /// Disadvantage on attacks and sight-based Perception in direct sunlight.
    DisadvantageInDirectSunlight,
    /// Prevent natural and magical aging.
    FreezeAge,
    /// Accumulate one year of natural aging for every ten elapsed years.
    AgeAtOneTenthRate,
    /// A residence requires an invitation from one of its occupants.
    RequireResidenceInvitation,
    /// Repel the character by the substance's smell and cause pain on contact or consumption.
    SubstanceAversion {
        /// Item representing the substance.
        substance: ContentId,
    },
    /// Hit points lost at the start of a turn spent in direct sunlight.
    DamageAtTurnStartInDirectSunlight {
        /// Damage before the current hit point limit is applied.
        amount: u16,
    },
    /// Replace food and drink with one item carrying the specified tag.
    ///
    /// This applies when the exhaustion profile requires long-rest provisions.
    ReplaceRestProvisions {
        /// Inventory tag identifying the substitute provision.
        tag: ContentId,
    },
    /// Grant a selected spell its own recoverable, slot-free cast use.
    ///
    /// The referenced resource must be defined in the ruleset. The cast level
    /// controls the spell's scaling while the resource is available.
    GrantFreeSpellCast {
        /// Resource that tracks uses of this spell's free cast.
        resource: ContentId,
        /// Slot level used when resolving the spell without spending a slot.
        cast_level: u8,
        /// Keep the selected spell prepared without using preparation capacity.
        #[serde(default)]
        always_prepared: bool,
    },
    /// Allow a selected spell to be cast at its base level without a slot.
    ///
    /// The spell must be known and the option that grants this effect must be
    /// selected. An always-prepared spell does not use preparation capacity.
    GrantAtWillSpellCast {
        /// Spell identified by this choice.
        spell: ContentId,
        /// Whether the spell is always prepared while the choice is active.
        always_prepared: bool,
        /// Restrict this choice to spells with an action casting time.
        #[serde(default)]
        requires_action: bool,
        /// Allow replacing this choice with an eligible spell after a long rest.
        #[serde(default)]
        exchange_on_long_rest: bool,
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
        /// Eligible abilities. An empty list permits any configured ability.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        allowed_abilities: Vec<ContentId>,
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
    /// Record a campaign recipe as known by the character.
    ///
    /// The owning game state records this through a `RecipeLearned` event.
    /// Recipe execution remains governed by the campaign's crafting rules.
    LearnRecipe(ContentId),
    /// Add one instance of a ruleset-defined item to the character's inventory.
    GrantItem(ContentId),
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

/// A source-defined classification used by typed spell features.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SpellTag {
    /// A spell classified as Dark magic by its source.
    Dark,
    /// A spell classified as defensive by its source.
    Defensive,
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
    /// Source classifications used by feature effects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<SpellTag>,
    /// Player-facing rules summary.
    pub description: String,
    /// Whether the ruleset permits this spell to be cast as a ritual.
    ///
    /// A ritual cast uses the spell's base level, spends no slot, and takes
    /// additional time according to the active feature.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ritual: bool,
    /// Action timing and optional target restrictions.
    #[serde(default)]
    pub casting: SpellCasting,
    /// Declarative effects applied by the spell at its base level.
    #[serde(default)]
    pub effects: Vec<SpellEffect>,
    /// Additional effects gained by a cantrip at a character-level threshold.
    /// For a single saving-throw effect, damage scales within its outcome branches.
    #[serde(default)]
    pub cantrip_scaling: Vec<CantripScale>,
    /// Additional effects gained when a leveled spell uses a higher slot.
    #[serde(default)]
    pub upcast: Vec<SpellUpcastStep>,
}

impl SpellDefinition {
    /// Whether the spell's base, scaled, and upcast effects are well formed.
    #[must_use]
    pub fn has_valid_effects(&self) -> bool {
        if self
            .tags
            .iter()
            .enumerate()
            .any(|(index, tag)| self.tags[..index].contains(tag))
        {
            return false;
        }
        if self.ritual && self.level == 0 {
            return false;
        }
        if self.casting.touch_range && !self.casting.targets.supports_touch_range() {
            return false;
        }
        if (self.casting.save_disadvantage_for.is_some()
            || !self.casting.save_disadvantage_for_kinds.is_empty())
            && !crate::magic::spell_effects_contain_saving_throw(&self.effects)
        {
            return false;
        }
        if self
            .casting
            .save_disadvantage_for_kinds
            .iter()
            .enumerate()
            .any(|(index, kind)| {
                Some(*kind) == self.casting.save_disadvantage_for
                    || self.casting.save_disadvantage_for_kinds[..index].contains(kind)
            })
        {
            return false;
        }
        if self.casting != SpellCasting::default()
            && !self.effects.iter().any(SpellEffect::requires_target)
            && self.casting.targets != SpellTargets::SelfOnly
        {
            return false;
        }
        let hostile_spell_interruption_count = self
            .effects
            .iter()
            .filter(|effect| matches!(effect, SpellEffect::InterruptHostileSpell { .. }))
            .count();
        if hostile_spell_interruption_count > 0
            && (hostile_spell_interruption_count != 1
                || self.level == 0
                || self.casting.time != SpellCastingTime::Action
                || self.casting.reaction_trigger
                    != Some(SpellReactionTrigger::WhenOpponentCastsSpell))
        {
            return false;
        }
        if (self.casting.reaction_trigger == Some(SpellReactionTrigger::WhenOpponentCastsSpell))
            != (hostile_spell_interruption_count == 1)
        {
            return false;
        }
        self.effects
            .iter()
            .chain(
                self.cantrip_scaling
                    .iter()
                    .flat_map(|scale| &scale.additional_effects),
            )
            .all(|effect| valid_spell_effect(effect, self.level))
            && valid_upcast_steps(&self.upcast, self.level, false)
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "the exhaustive declarative spell validator stays in one auditable match"
)]
fn valid_spell_effect(effect: &SpellEffect, spell_level: u8) -> bool {
    match effect {
        SpellEffect::CastingAbilityDamage {
            dice,
            ability_modifier_multiplier,
            ..
        } => *ability_modifier_multiplier > 0 && valid_spell_dice(dice),
        SpellEffect::Damage { dice, .. } | SpellEffect::Healing { dice } => valid_spell_dice(dice),
        SpellEffect::CastingAbilityHealing {
            dice,
            extra_die_per_slot,
            ability_modifier_multiplier,
            target_hp_at_most_percent,
        } => {
            *ability_modifier_multiplier > 0
                && (valid_spell_dice(dice) || (dice.is_empty() && extra_die_per_slot.is_none()))
                && extra_die_per_slot.is_none_or(|sides| spell_level > 0 && sides > 0)
                && target_hp_at_most_percent.is_none_or(|percent| (1..=100).contains(&percent))
        }
        SpellEffect::HitPointBudgetAreaCondition {
            radius_feet,
            dice,
            dice_per_slot_above_base,
            rounds,
            rounds_per_two_slots_above_base,
            ..
        } => {
            let maximum_higher_levels = 9_u8.saturating_sub(spell_level);
            let maximum_extra_rounds =
                u16::from(maximum_higher_levels / 2).checked_mul(*rounds_per_two_slots_above_base);
            *radius_feet > 0
                && valid_spell_dice(dice)
                && dice_per_slot_above_base
                    .is_none_or(|extra| spell_level > 0 && extra.count > 0 && extra.sides > 0)
                && *rounds > 0
                && *rounds < u16::MAX
                && (spell_level > 0 || *rounds_per_two_slots_above_base == 0)
                && maximum_extra_rounds
                    .and_then(|extra| (*rounds).checked_add(extra))
                    .is_some()
        }
        SpellEffect::RangedSpellAttack {
            on_hit,
            on_hit_cantrip_scaling,
            on_hit_upcast,
            additional_attacks_upcast,
        } => valid_ranged_spell_effect(
            on_hit,
            on_hit_cantrip_scaling,
            on_hit_upcast,
            additional_attacks_upcast,
            spell_level,
        ),
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            half_damage_on_success,
            upcast,
            ..
        } => valid_saving_throw_spell_effect(
            on_success,
            on_failure,
            *half_damage_on_success,
            upcast,
            spell_level,
        ),
        SpellEffect::InterruptHostileSpell {
            ability_check_dc_base,
            condition,
            rounds,
        } => {
            spell_level > 0
                && *ability_check_dc_base > 0
                && *rounds > 0
                && *rounds < u16::MAX
                && !condition.as_str().trim().is_empty()
        }
        SpellEffect::Area {
            radius_feet,
            radius_feet_per_slot_above,
            push_non_center_on_failure_feet,
            effects,
        } => valid_area_spell_effect(
            *radius_feet,
            *radius_feet_per_slot_above,
            *push_non_center_on_failure_feet,
            effects,
            spell_level,
        ),
        SpellEffect::CreateCombatArea {
            radius_feet,
            radius_feet_per_slot_above,
            duration_rounds,
            disperses_at_wind_speed_mph,
            range_feet,
            ..
        } => {
            let maximum_higher_levels = u16::from(9_u8.saturating_sub(spell_level));
            let maximum_radius = radius_feet_per_slot_above
                .checked_mul(maximum_higher_levels)
                .and_then(|extra| radius_feet.checked_add(extra));
            *radius_feet > 0
                && maximum_radius.is_some()
                && *duration_rounds > 0
                && *range_feet > 0
                && disperses_at_wind_speed_mph.is_none_or(|speed| speed > 0)
        }
        SpellEffect::ApplyCondition {
            rounds,
            damage_at_target_turn_end,
            target_duration_overrides,
            ..
        } => valid_condition_effect(
            *rounds,
            damage_at_target_turn_end.as_ref(),
            target_duration_overrides,
        ),
        SpellEffect::ApplyTemporaryExhaustionCondition {
            rounds,
            levels,
            upcast,
            ..
        } => {
            valid_condition_effect(*rounds, None, &[])
                && *levels > 0
                && *levels <= 5
                && valid_temporary_exhaustion_upcast(upcast, spell_level, *levels)
        }
        SpellEffect::ApplyConditionOnSaveFailureBy { .. } => false,
        SpellEffect::AddExhaustion { .. } => valid_exhaustion_effect(effect),
        SpellEffect::Knockback {
            base_feet,
            casting_modifier_multiplier,
            feet_per_spell_level_above_base,
            allow_held_object_target,
            contest_strength_modifier,
            ..
        } => {
            (*base_feet > 0
                || *casting_modifier_multiplier > 0
                || *feet_per_spell_level_above_base > 0)
                && (!*allow_held_object_target || contest_strength_modifier.is_some())
        }
        SpellEffect::PullTogether {
            base_feet_per_actor,
            feet_per_slot_above_base,
            ..
        } => {
            let maximum_each = u32::from(*base_feet_per_actor)
                + u32::from(*feet_per_slot_above_base)
                    * u32::from(9_u8.saturating_sub(spell_level));
            *base_feet_per_actor > 0
                && *feet_per_slot_above_base > 0
                && spell_level <= 9
                && maximum_each <= u32::from(u16::MAX / 2)
        }
        SpellEffect::DropHeldObject {
            base_distance_feet, ..
        } => spell_level > 0 && *base_distance_feet > 0,
        SpellEffect::ProtectHeldObjectAgainstDisarm { rounds } => *rounds > 0,
        SpellEffect::RestoreResource { amount, .. } => *amount > 0,
        SpellEffect::SceneFlag { key, .. } => !key.trim().is_empty(),
        SpellEffect::RemoveCondition { .. }
        | SpellEffect::DispelSpellsByConditionTag { .. }
        | SpellEffect::Stabilize
        | SpellEffect::PointWandNorth
        | SpellEffect::PriorIncantato => true,
        SpellEffect::RemoveOneCondition { conditions, .. } => {
            !conditions.is_empty()
                && conditions
                    .iter()
                    .enumerate()
                    .all(|(index, condition)| !conditions[..index].contains(condition))
        }
        SpellEffect::DispelSpell {
            automatic_spell_level,
            excludes_transfiguration,
            required_school,
            ..
        } => valid_dispel_spell_effect(
            *automatic_spell_level,
            *excludes_transfiguration,
            required_school.as_deref(),
        ),
        SpellEffect::DispelAllSpells => spell_level > 0,
    }
}

fn valid_exhaustion_effect(effect: &SpellEffect) -> bool {
    let SpellEffect::AddExhaustion { levels, maximum } = effect else {
        return false;
    };
    *levels > 0 && *maximum > 0 && *maximum >= *levels
}

fn valid_temporary_exhaustion_upcast(
    upcast: &[TemporaryExhaustionUpcast],
    spell_level: u8,
    base_levels: u8,
) -> bool {
    let mut previous_slot_level = spell_level;
    let mut previous_levels = base_levels;
    for step in upcast {
        if step.slot_level <= previous_slot_level
            || step.slot_level > 9
            || step.levels < previous_levels
            || step.levels > 5
        {
            return false;
        }
        previous_slot_level = step.slot_level;
        previous_levels = step.levels;
    }
    true
}

fn valid_condition_effect(
    rounds: u16,
    damage_at_target_turn_end: Option<&SpellDelayedDamage>,
    target_duration_overrides: &[SpellConditionDurationOverride],
) -> bool {
    rounds > 0
        && target_duration_overrides
            .iter()
            .all(|duration| duration.rounds > 0)
        && target_duration_overrides
            .iter()
            .enumerate()
            .all(|(index, duration)| {
                !target_duration_overrides[..index]
                    .iter()
                    .any(|previous| previous.target_kind == duration.target_kind)
            })
        && damage_at_target_turn_end
            .is_none_or(|damage| rounds == 1 && valid_spell_dice(&damage.dice))
}

fn valid_dispel_spell_effect(
    automatic_spell_level: u8,
    excludes_transfiguration: bool,
    required_school: Option<&str>,
) -> bool {
    (1..=9).contains(&automatic_spell_level)
        && required_school.is_none_or(|school| !school.trim().is_empty())
        && !(excludes_transfiguration
            && required_school.is_some_and(|school| school.eq_ignore_ascii_case("transfiguration")))
}

fn valid_ranged_spell_effect(
    on_hit: &[SpellEffect],
    on_hit_cantrip_scaling: &[CantripScale],
    on_hit_upcast: &[SpellUpcastStep],
    additional_attacks_upcast: &[SpellAttackUpcastStep],
    spell_level: u8,
) -> bool {
    !on_hit.is_empty()
        && on_hit.iter().all(|effect| {
            !matches!(
                effect,
                SpellEffect::RangedSpellAttack { .. }
                    | SpellEffect::Area { .. }
                    | SpellEffect::CreateCombatArea { .. }
            ) && valid_spell_effect(effect, spell_level)
        })
        && valid_on_hit_cantrip_scaling(on_hit_cantrip_scaling, spell_level)
        && valid_upcast_steps(on_hit_upcast, spell_level, true)
        && valid_attack_upcast_steps(additional_attacks_upcast, spell_level)
}

fn valid_saving_throw_spell_effect(
    on_success: &[SpellEffect],
    on_failure: &[SpellEffect],
    half_damage_on_success: bool,
    upcast: &[SpellUpcastStep],
    spell_level: u8,
) -> bool {
    (!on_success.is_empty() || !on_failure.is_empty())
        && (!half_damage_on_success
            || on_success.iter().any(|effect| {
                matches!(
                    effect,
                    SpellEffect::Damage { .. } | SpellEffect::CastingAbilityDamage { .. }
                )
            }))
        && on_success.iter().all(|effect| {
            !matches!(
                effect,
                SpellEffect::RangedSpellAttack { .. }
                    | SpellEffect::SavingThrow { .. }
                    | SpellEffect::Area { .. }
                    | SpellEffect::CreateCombatArea { .. }
                    | SpellEffect::ApplyConditionOnSaveFailureBy { .. }
            ) && valid_spell_effect(effect, spell_level)
        })
        && on_failure.iter().all(|effect| {
            if let SpellEffect::ApplyConditionOnSaveFailureBy {
                minimum_failure_by,
                effect,
            } = effect
            {
                *minimum_failure_by > 0
                    && matches!(effect.as_ref(), SpellEffect::ApplyCondition { .. })
                    && valid_spell_effect(effect, spell_level)
            } else {
                !matches!(
                    effect,
                    SpellEffect::RangedSpellAttack { .. }
                        | SpellEffect::SavingThrow { .. }
                        | SpellEffect::Area { .. }
                        | SpellEffect::CreateCombatArea { .. }
                ) && valid_spell_effect(effect, spell_level)
            }
        })
        && valid_save_upcast_steps(upcast, spell_level)
}

pub(crate) fn area_save_shares_damage(
    on_success: &[SpellEffect],
    on_failure: &[SpellEffect],
) -> bool {
    !on_success.is_empty()
        && on_success
            .iter()
            .all(|effect| matches!(effect, SpellEffect::Damage { .. }))
        && on_failure.starts_with(on_success)
        && on_failure[on_success.len()..]
            .iter()
            .all(|effect| matches!(effect, SpellEffect::ApplyCondition { .. }))
}

fn valid_area_spell_effect(
    radius_feet: u16,
    radius_feet_per_slot_above: u16,
    push_non_center_on_failure_feet: Option<u16>,
    effects: &[SpellEffect],
    spell_level: u8,
) -> bool {
    if radius_feet == 0
        || push_non_center_on_failure_feet.is_some_and(|feet| feet == 0)
        || radius_feet
            .checked_add(
                radius_feet_per_slot_above
                    .saturating_mul(u16::from(9_u8.saturating_sub(spell_level))),
            )
            .is_none()
    {
        return false;
    }
    let [
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            half_damage_on_success,
            upcast,
            ..
        },
    ] = effects
    else {
        return false;
    };
    *half_damage_on_success
        && area_save_shares_damage(on_success, on_failure)
        && valid_spell_effect(&effects[0], spell_level)
        && upcast.iter().all(|step| {
            matches!(
                step.additional_effects.as_slice(),
                [SpellEffect::Damage { damage_type, double_damage_to_magic_resistance, .. }]
                    if on_success.iter().any(|effect| matches!(effect,
                        SpellEffect::Damage { damage_type: existing_type, double_damage_to_magic_resistance: existing_resistance, .. }
                            if existing_type == damage_type && existing_resistance == double_damage_to_magic_resistance))
            )
        })
}

fn valid_save_upcast_steps(steps: &[SpellUpcastStep], spell_level: u8) -> bool {
    let mut previous_slot_level = spell_level;
    for step in steps {
        if step.slot_level <= previous_slot_level
            || step.slot_level > 9
            || step.additional_effects.is_empty()
            || !step.additional_effects.iter().all(|effect| {
                !matches!(
                    effect,
                    SpellEffect::RangedSpellAttack { .. }
                        | SpellEffect::SavingThrow { .. }
                        | SpellEffect::Area { .. }
                        | SpellEffect::CreateCombatArea { .. }
                ) && valid_spell_effect(effect, spell_level)
            })
        {
            return false;
        }
        previous_slot_level = step.slot_level;
    }
    true
}

fn valid_on_hit_cantrip_scaling(scales: &[CantripScale], spell_level: u8) -> bool {
    if scales.is_empty() {
        return true;
    }
    if spell_level != 0 {
        return false;
    }

    let mut previous_level = 0;
    for scale in scales {
        if scale.character_level <= previous_level
            || scale.character_level > 20
            || scale.additional_effects.is_empty()
            || !scale.additional_effects.iter().all(|effect| {
                !matches!(
                    effect,
                    SpellEffect::RangedSpellAttack { .. }
                        | SpellEffect::Area { .. }
                        | SpellEffect::CreateCombatArea { .. }
                ) && valid_spell_effect(effect, spell_level)
            })
        {
            return false;
        }
        previous_level = scale.character_level;
    }
    true
}

fn valid_upcast_steps(steps: &[SpellUpcastStep], spell_level: u8, on_hit: bool) -> bool {
    let mut previous_slot_level = spell_level;
    for step in steps {
        if step.slot_level <= previous_slot_level
            || step.slot_level > 9
            || step.additional_effects.is_empty()
            || !step.additional_effects.iter().all(|effect| {
                (!on_hit
                    || !matches!(
                        effect,
                        SpellEffect::RangedSpellAttack { .. }
                            | SpellEffect::Area { .. }
                            | SpellEffect::CreateCombatArea { .. }
                    ))
                    && valid_spell_effect(effect, spell_level)
            })
        {
            return false;
        }
        previous_slot_level = step.slot_level;
    }
    true
}

fn valid_attack_upcast_steps(steps: &[SpellAttackUpcastStep], spell_level: u8) -> bool {
    if spell_level == 0 && !steps.is_empty() {
        return false;
    }
    let mut previous_slot_level = spell_level;
    let mut attack_count = 1_u16;
    for step in steps {
        if step.slot_level <= previous_slot_level
            || step.slot_level > 9
            || step.additional_attacks == 0
        {
            return false;
        }
        attack_count += u16::from(step.additional_attacks);
        if attack_count > 20 {
            return false;
        }
        previous_slot_level = step.slot_level;
    }
    true
}

fn valid_spell_dice(dice: &[DiceGroup]) -> bool {
    !dice.is_empty() && dice.iter().all(|group| group.count > 0 && group.sides > 0)
}

const fn default_ability_modifier_multiplier() -> u8 {
    1
}

const fn default_spell_component() -> bool {
    true
}

/// Cast timing and targeting policy for a spell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "these independent casting flags describe separate pack-authored spell rules"
)]
pub struct SpellCasting {
    /// Action cost during a duel.
    #[serde(default)]
    pub time: SpellCastingTime,
    /// Additional restrictions for an actor target.
    #[serde(default)]
    pub targets: SpellTargets,
    /// Whether the spell's source range is touch. Its normal duel reach is five feet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub touch_range: bool,
    /// Creature kind that makes saving throws against this spell with Disadvantage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_disadvantage_for: Option<crate::DuelCreatureKind>,
    /// Additional creature kinds that roll this spell's saves with Disadvantage.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub save_disadvantage_for_kinds: Vec<crate::DuelCreatureKind>,
    /// Whether this cantrip may consume a higher-level slot to gain its
    /// configured slot scaling.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cantrip_slot_upcast: bool,
    /// Whether this cast ends the player's prior concentration and its
    /// ongoing conditions persist only while the player concentrates.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub concentration: bool,
    /// Highest spell-slot level that still requires concentration.
    ///
    /// When absent, a concentration spell requires concentration at every
    /// cast level. When set, casts above this level keep their effects without
    /// requiring or ending concentration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concentration_required_through_slot_level: Option<u8>,
    /// Whether the spell requires an action at the start of each turn to keep
    /// its ongoing effects active.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dedication: bool,
    /// Combat trigger that permits this spell to be cast as a reaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reaction_trigger: Option<SpellReactionTrigger>,
    /// Whether the spell uses a verbal component.
    #[serde(default = "default_spell_component")]
    pub verbal_component: bool,
    /// Whether the spell uses a somatic component.
    #[serde(default = "default_spell_component")]
    pub somatic_component: bool,
}

impl Default for SpellCasting {
    fn default() -> Self {
        Self {
            time: SpellCastingTime::default(),
            targets: SpellTargets::default(),
            touch_range: false,
            save_disadvantage_for: None,
            save_disadvantage_for_kinds: Vec::new(),
            cantrip_slot_upcast: false,
            concentration: false,
            concentration_required_through_slot_level: None,
            dedication: false,
            reaction_trigger: None,
            verbal_component: true,
            somatic_component: true,
        }
    }
}

/// Event that allows a spell to be cast using the caster's reaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpellReactionTrigger {
    /// The caster is hit by an attack.
    WhenHitByAttack,
    /// The caster sees an opponent attempt a spell within range.
    WhenOpponentCastsSpell,
}

/// Action required to cast a spell in combat.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpellCastingTime {
    /// Resolve the spell and end the player's turn.
    #[default]
    Action,
    /// Spend the player's bonus action and keep the turn open.
    BonusAction {
        /// Apply the ruleset's cantrip-only restriction to the next action.
        action_cantrip_only: bool,
    },
}

/// Which combatants move when a pull effect resolves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PullMode {
    /// Move both combatants, or move the one that remains able to move.
    #[default]
    BothOrAvailable,
    /// Move only the caster, as when the target resists the pull.
    CasterOnly,
}

/// Additional conditions a spell's target must meet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpellTargets {
    /// Use the actors normally available to targeted spells.
    #[default]
    AnyActor,
    /// Require the caster as the target.
    SelfOnly,
    /// Require a visible creature in range, excluding undead and constructs.
    VisibleLivingWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible wizarding being in range; beasts are excluded unless
    /// a character feature explicitly permits that Healing spell target.
    VisibleBeingWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible creature in range without restricting creature kind.
    VisibleCreatureWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Target a creature within range without requiring sight.
    CreatureWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible opponent of the specified kind in range.
    VisibleCreatureKindWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
        /// Required creature kind.
        kind: crate::DuelCreatureKind,
    },
    /// Require a visible creature in range that is not undead.
    VisibleCreatureExceptUndeadWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible humanoid in range.
    VisibleHumanoidWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible creature in range, adding range for each slot above
    /// the spell's base level.
    VisibleCreatureWithinRangeBySlot {
        /// Maximum distance from the caster at the spell's base level.
        base_feet: u16,
        /// Spell slot level at which the base range applies.
        base_slot_level: u8,
        /// Additional range for each slot level above the spell's base level.
        feet_per_slot_above_base: u16,
    },
    /// Require a visible, shoe-wearing creature in range.
    VisibleCreatureWearingShoesWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible creature in range whose size fits an upcastable space.
    ///
    /// Each slot level above `base_slot_level` raises the maximum creature size
    /// by `size_increases_per_slot_above` categories, up to Gargantuan.
    VisibleCreatureWithinSizeBySlot {
        /// Maximum distance from the caster in feet.
        feet: u16,
        /// Spell slot level at which the base space applies.
        base_slot_level: u8,
        /// Largest creature size that fits the base space.
        base_maximum_size: crate::CreatureSize,
        /// Size categories added for each slot level above the base.
        size_increases_per_slot_above: u8,
    },
    /// Select a five-foot point within range for an area spell.
    PointWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require the selected target to be the duel opponent within range.
    OpponentWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible, grounded duel opponent in range at or below a maximum size.
    VisibleGroundedOpponentAtMostSizeWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
        /// Largest creature size that can be targeted.
        maximum_size: crate::CreatureSize,
    },
    /// Require a being in range; beasts become valid targets at this spell
    /// slot level and above.
    BeingOrBeastWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
        /// Minimum effective spell level at which a beast can be targeted.
        beasts_from_slot: u8,
    },
}

impl SpellTargets {
    /// Whether this target policy can represent a spell whose source range is touch.
    #[must_use]
    pub const fn supports_touch_range(self) -> bool {
        matches!(
            self,
            Self::VisibleLivingWithin { feet: 5 }
                | Self::VisibleBeingWithin { feet: 5 }
                | Self::VisibleCreatureWithin { feet: 5 }
                | Self::CreatureWithin { feet: 5 }
                | Self::VisibleCreatureKindWithin { feet: 5, .. }
                | Self::VisibleCreatureExceptUndeadWithin { feet: 5 }
                | Self::VisibleHumanoidWithin { feet: 5 }
                | Self::OpponentWithin { feet: 5 }
        )
    }

    /// Extends a spell's range while preserving its target restrictions.
    ///
    /// Touch range becomes 60 feet. Other measured ranges and their slot
    /// scaling double. Self and unspecified ranges remain unchanged. Returns
    /// `None` if a measured range exceeds the supported distance.
    #[must_use]
    pub fn extended_range(self, touch_range: bool) -> Option<Self> {
        if touch_range && !self.supports_touch_range() {
            return None;
        }
        let range = |feet: u16| {
            if touch_range {
                Some(60)
            } else {
                feet.checked_mul(2)
            }
        };
        Some(match self {
            Self::AnyActor | Self::SelfOnly => self,
            Self::VisibleLivingWithin { feet } => Self::VisibleLivingWithin { feet: range(feet)? },
            Self::VisibleBeingWithin { feet } => Self::VisibleBeingWithin { feet: range(feet)? },
            Self::VisibleCreatureWithin { feet } => {
                Self::VisibleCreatureWithin { feet: range(feet)? }
            }
            Self::CreatureWithin { feet } => Self::CreatureWithin { feet: range(feet)? },
            Self::VisibleCreatureKindWithin { feet, kind } => Self::VisibleCreatureKindWithin {
                feet: range(feet)?,
                kind,
            },
            Self::VisibleCreatureExceptUndeadWithin { feet } => {
                Self::VisibleCreatureExceptUndeadWithin { feet: range(feet)? }
            }
            Self::VisibleHumanoidWithin { feet } => {
                Self::VisibleHumanoidWithin { feet: range(feet)? }
            }
            Self::VisibleCreatureWithinRangeBySlot {
                base_feet,
                base_slot_level,
                feet_per_slot_above_base,
            } => Self::VisibleCreatureWithinRangeBySlot {
                base_feet: range(base_feet)?,
                base_slot_level,
                feet_per_slot_above_base: feet_per_slot_above_base.checked_mul(2)?,
            },
            Self::VisibleCreatureWearingShoesWithin { feet } => {
                Self::VisibleCreatureWearingShoesWithin { feet: range(feet)? }
            }
            Self::VisibleCreatureWithinSizeBySlot {
                feet,
                base_slot_level,
                base_maximum_size,
                size_increases_per_slot_above,
            } => Self::VisibleCreatureWithinSizeBySlot {
                feet: range(feet)?,
                base_slot_level,
                base_maximum_size,
                size_increases_per_slot_above,
            },
            Self::PointWithin { feet } => Self::PointWithin { feet: range(feet)? },
            Self::OpponentWithin { feet } => Self::OpponentWithin { feet: range(feet)? },
            Self::VisibleGroundedOpponentAtMostSizeWithin { feet, maximum_size } => {
                Self::VisibleGroundedOpponentAtMostSizeWithin {
                    feet: range(feet)?,
                    maximum_size,
                }
            }
            Self::BeingOrBeastWithin {
                feet,
                beasts_from_slot,
            } => Self::BeingOrBeastWithin {
                feet: range(feet)?,
                beasts_from_slot,
            },
        })
    }

    /// Whether this target policy requires the caster to see the opponent.
    #[must_use]
    pub const fn requires_visible_opponent(self) -> bool {
        matches!(
            self,
            Self::VisibleLivingWithin { .. }
                | Self::VisibleBeingWithin { .. }
                | Self::VisibleCreatureWithin { .. }
                | Self::VisibleCreatureKindWithin { .. }
                | Self::VisibleCreatureExceptUndeadWithin { .. }
                | Self::VisibleHumanoidWithin { .. }
                | Self::VisibleCreatureWithinRangeBySlot { .. }
                | Self::VisibleCreatureWearingShoesWithin { .. }
                | Self::VisibleCreatureWithinSizeBySlot { .. }
                | Self::VisibleGroundedOpponentAtMostSizeWithin { .. }
        )
    }

    /// Whether an active duel opponent meets the spell's target requirements.
    #[must_use]
    pub fn allows_opponent(self, opponent: Option<crate::DuelOpponent>) -> bool {
        self.allows_opponent_at_level(opponent, 0)
    }

    /// Whether an active duel opponent meets the spell's target requirements
    /// at the effective spell-slot level.
    #[must_use]
    pub fn allows_opponent_at_level(
        self,
        opponent: Option<crate::DuelOpponent>,
        effective_spell_level: u8,
    ) -> bool {
        match self {
            Self::AnyActor => true,
            Self::SelfOnly | Self::PointWithin { .. } => false,
            Self::VisibleLivingWithin { feet } => opponent.is_some_and(|opponent| {
                opponent.visible
                    && opponent.distance_feet <= feet
                    && matches!(
                        opponent.kind,
                        crate::DuelCreatureKind::Living
                            | crate::DuelCreatureKind::Humanoid
                            | crate::DuelCreatureKind::Beast
                            | crate::DuelCreatureKind::Ooze
                            | crate::DuelCreatureKind::Boggart
                    )
            }),
            Self::VisibleBeingWithin { feet } => opponent.is_some_and(|opponent| {
                opponent.visible
                    && opponent.distance_feet <= feet
                    && opponent.kind == crate::DuelCreatureKind::Living
            }),
            Self::VisibleCreatureWithin { feet } => {
                opponent.is_some_and(|opponent| opponent.visible && opponent.distance_feet <= feet)
            }
            Self::CreatureWithin { feet } => {
                opponent.is_some_and(|opponent| opponent.distance_feet <= feet)
            }
            Self::VisibleCreatureKindWithin { feet, kind } => opponent.is_some_and(|opponent| {
                opponent.visible && opponent.distance_feet <= feet && opponent.kind == kind
            }),
            Self::VisibleCreatureExceptUndeadWithin { feet } => opponent.is_some_and(|opponent| {
                opponent.visible
                    && opponent.distance_feet <= feet
                    && opponent.kind != crate::DuelCreatureKind::Undead
            }),
            Self::VisibleHumanoidWithin { feet } => opponent.is_some_and(|opponent| {
                opponent.visible
                    && opponent.distance_feet <= feet
                    && opponent.kind == crate::DuelCreatureKind::Humanoid
            }),
            Self::VisibleCreatureWithinRangeBySlot {
                base_feet,
                base_slot_level,
                feet_per_slot_above_base,
            } => {
                let range = u32::from(base_feet)
                    + u32::from(feet_per_slot_above_base)
                        * u32::from(effective_spell_level.saturating_sub(base_slot_level));
                opponent.is_some_and(|opponent| {
                    opponent.visible && u32::from(opponent.distance_feet) <= range
                })
            }
            Self::VisibleCreatureWearingShoesWithin { feet } => opponent.is_some_and(|opponent| {
                opponent.visible
                    && opponent.distance_feet <= feet
                    && opponent.wearing_shoes == Some(true)
            }),
            Self::VisibleCreatureWithinSizeBySlot { feet, .. } => {
                opponent.is_some_and(|opponent| {
                    opponent.visible
                        && opponent.distance_feet <= feet
                        && opponent.size.is_some_and(|size| {
                            self.maximum_size_at_level(effective_spell_level)
                                .is_some_and(|maximum_size| size <= maximum_size)
                        })
                })
            }
            Self::OpponentWithin { feet } => {
                opponent.is_some_and(|opponent| opponent.distance_feet <= feet)
            }
            Self::VisibleGroundedOpponentAtMostSizeWithin { feet, maximum_size } => opponent
                .is_some_and(|opponent| {
                    opponent.visible
                        && opponent.on_ground == Some(true)
                        && opponent.distance_feet <= feet
                        && opponent.size.is_some_and(|size| size <= maximum_size)
                }),
            Self::BeingOrBeastWithin {
                feet,
                beasts_from_slot,
            } => opponent.is_some_and(|opponent| {
                opponent.distance_feet <= feet
                    && match opponent.kind {
                        crate::DuelCreatureKind::Living | crate::DuelCreatureKind::Humanoid => true,
                        crate::DuelCreatureKind::Beast => effective_spell_level >= beasts_from_slot,
                        crate::DuelCreatureKind::Undead
                        | crate::DuelCreatureKind::Construct
                        | crate::DuelCreatureKind::Ooze
                        | crate::DuelCreatureKind::Boggart => false,
                    }
            }),
        }
    }

    /// Whether this spell's targeting policy allows the player as target.
    #[must_use]
    pub const fn allows_player(self) -> bool {
        !matches!(
            self,
            Self::OpponentWithin { .. }
                | Self::VisibleCreatureKindWithin { .. }
                | Self::VisibleCreatureWearingShoesWithin { .. }
                | Self::VisibleCreatureWithinSizeBySlot { .. }
                | Self::VisibleCreatureWithinRangeBySlot { .. }
                | Self::VisibleGroundedOpponentAtMostSizeWithin { .. }
                | Self::BeingOrBeastWithin { .. }
        )
    }

    /// Maximum creature size allowed by the spell slot, when size-limited.
    #[must_use]
    pub const fn maximum_size_at_level(
        self,
        effective_spell_level: u8,
    ) -> Option<crate::CreatureSize> {
        match self {
            Self::VisibleCreatureWithinSizeBySlot {
                base_slot_level,
                base_maximum_size,
                size_increases_per_slot_above,
                ..
            } => Some(size_at_slot_level(
                base_maximum_size,
                effective_spell_level.saturating_sub(base_slot_level),
                size_increases_per_slot_above,
            )),
            Self::VisibleGroundedOpponentAtMostSizeWithin { maximum_size, .. } => {
                Some(maximum_size)
            }
            Self::AnyActor
            | Self::SelfOnly
            | Self::VisibleLivingWithin { .. }
            | Self::VisibleBeingWithin { .. }
            | Self::VisibleCreatureWithin { .. }
            | Self::CreatureWithin { .. }
            | Self::VisibleCreatureKindWithin { .. }
            | Self::VisibleCreatureExceptUndeadWithin { .. }
            | Self::VisibleHumanoidWithin { .. }
            | Self::VisibleCreatureWithinRangeBySlot { .. }
            | Self::VisibleCreatureWearingShoesWithin { .. }
            | Self::PointWithin { .. }
            | Self::OpponentWithin { .. }
            | Self::BeingOrBeastWithin { .. } => None,
        }
    }

    /// Whether this target's slot-based size policy matches the spell level.
    #[must_use]
    pub const fn has_valid_size_upcast(self, spell_level: u8) -> bool {
        match self {
            Self::VisibleCreatureWithinSizeBySlot {
                base_slot_level,
                size_increases_per_slot_above,
                ..
            } => {
                base_slot_level == spell_level
                    && base_slot_level >= 1
                    && base_slot_level <= 9
                    && size_increases_per_slot_above > 0
            }
            _ => true,
        }
    }

    /// Whether this spell's slot-based target range is valid for its level.
    #[must_use]
    pub fn has_valid_range_upcast(self, spell_level: u8) -> bool {
        match self {
            Self::VisibleCreatureWithinRangeBySlot {
                base_feet,
                base_slot_level,
                feet_per_slot_above_base,
            } => {
                base_feet > 0
                    && feet_per_slot_above_base > 0
                    && base_slot_level == spell_level
                    && base_slot_level <= 9
                    && spell_level <= 9
                    && u16::try_from(
                        u32::from(base_feet)
                            + u32::from(feet_per_slot_above_base)
                                * u32::from(9_u8.saturating_sub(base_slot_level)),
                    )
                    .is_ok()
            }
            _ => true,
        }
    }
}

const fn size_at_slot_level(
    base_size: crate::CreatureSize,
    slot_levels_above_base: u8,
    size_increases_per_slot_above: u8,
) -> crate::CreatureSize {
    let mut size = base_size;
    let mut increases = slot_levels_above_base.saturating_mul(size_increases_per_slot_above);
    while increases > 0 {
        size = match size {
            crate::CreatureSize::Tiny => crate::CreatureSize::Small,
            crate::CreatureSize::Small => crate::CreatureSize::Medium,
            crate::CreatureSize::Medium => crate::CreatureSize::Large,
            crate::CreatureSize::Large => crate::CreatureSize::Huge,
            crate::CreatureSize::Huge | crate::CreatureSize::Gargantuan => {
                crate::CreatureSize::Gargantuan
            }
        };
        increases -= 1;
        if matches!(size, crate::CreatureSize::Gargantuan) {
            break;
        }
    }
    size
}

/// One cantrip improvement available at a character-level threshold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CantripScale {
    /// Minimum character level for the additional effects.
    pub character_level: u8,
    /// Additional effects applied at and above this threshold.
    pub additional_effects: Vec<SpellEffect>,
}

/// Additional spell effects unlocked by using a slot of the listed level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellUpcastStep {
    /// Minimum slot level for the additional effects.
    pub slot_level: u8,
    /// Additional effects applied at and above this slot level.
    pub additional_effects: Vec<SpellEffect>,
}

/// Additional independent spell attacks unlocked by a higher slot level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellAttackUpcastStep {
    /// Minimum slot level that grants the additional attacks.
    pub slot_level: u8,
    /// Additional ranged spell attacks added at this level and above.
    pub additional_attacks: u8,
}

/// Damage scheduled for the affected creature's next turn end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellDelayedDamage {
    /// Dice rolled when the damage trigger resolves.
    pub dice: Vec<DiceGroup>,
    /// Damage type supplied by the active ruleset.
    pub damage_type: ContentId,
}

/// When a saving throw can end an active combat condition.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionSaveTiming {
    /// At the end of the affected creature's turn.
    #[default]
    EndOfTurn,
    /// At the start of the affected creature's turn.
    StartOfTurn,
    /// By spending the affected creature's action during its turn.
    SpendAction,
}

/// Override a condition's duration when it is applied to a creature kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellConditionDurationOverride {
    /// Creature kind that uses this duration instead of the base duration.
    pub target_kind: crate::DuelCreatureKind,
    /// Duration in combat rounds for the matching creature kind.
    pub rounds: u16,
}

/// A typed effect that can be resolved by an exploration or combat action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpellEffect {
    /// Roll damage against the selected target.
    Damage {
        /// Dice rolled for the damage.
        dice: Vec<DiceGroup>,
        /// Damage type supplied by the active ruleset.
        damage_type: ContentId,
        /// Double this effect's damage against a magically resistant opponent.
        #[serde(default)]
        double_damage_to_magic_resistance: bool,
    },
    /// Roll damage and add a multiple of the caster's spellcasting modifier.
    CastingAbilityDamage {
        /// Dice rolled for the damage.
        dice: Vec<DiceGroup>,
        /// Damage type supplied by the active ruleset.
        damage_type: ContentId,
        /// Multiplier applied to the caster's spellcasting modifier.
        #[serde(default = "default_ability_modifier_multiplier")]
        ability_modifier_multiplier: u8,
        /// Double this effect's damage against a magically resistant opponent.
        #[serde(default)]
        double_damage_to_magic_resistance: bool,
    },
    /// Make a ranged spell attack and apply these effects only on a hit.
    RangedSpellAttack {
        /// Effects applied to the selected target after a successful hit.
        on_hit: Vec<SpellEffect>,
        /// Additional on-hit effects unlocked at character-level thresholds.
        #[serde(default)]
        on_hit_cantrip_scaling: Vec<CantripScale>,
        /// Effects added to `on_hit` when this attack's spell is upcast.
        #[serde(default)]
        on_hit_upcast: Vec<SpellUpcastStep>,
        /// Extra independent attacks granted by higher spell slots.
        #[serde(default)]
        additional_attacks_upcast: Vec<SpellAttackUpcastStep>,
    },
    /// Ask the target to save against the caster's spell save DC.
    ///
    /// The selected branch is applied atomically. When configured, damage
    /// effects in the success branch deal half their rolled total, rounded
    /// down. One save may follow a successful ranged spell attack, but saves do
    /// not nest inside save outcomes.
    SavingThrow {
        /// Ability ID used by the target's saving throw.
        ability: ContentId,
        /// Effects applied when the target meets or exceeds the save DC.
        on_success: Vec<SpellEffect>,
        /// Effects applied when the target rolls below the save DC.
        on_failure: Vec<SpellEffect>,
        /// Whether damage effects in `on_success` are halved.
        #[serde(default)]
        half_damage_on_success: bool,
        /// Effects added to both save outcomes when cast with a higher slot.
        ///
        /// Added damage stays within the selected save branch, so success
        /// handling such as half damage still applies to it.
        #[serde(default)]
        upcast: Vec<SpellUpcastStep>,
    },
    /// Attempt to interrupt a pending opponent spell.
    ///
    /// A verbal spell at or below the chosen slot level is interrupted
    /// automatically. A higher-level verbal spell requires the caster's
    /// spellcasting ability check against the configured base plus the
    /// incoming spell level. The condition is applied after interruption, or
    /// after a nonverbal spell resolves, for the configured number of rounds.
    InterruptHostileSpell {
        /// Base added to the incoming spell's level for a counter check DC.
        ability_check_dc_base: u8,
        /// Condition imposed on the spellcaster after a successful response.
        condition: ContentId,
        /// Full-round duration of the condition after the interrupted action.
        rounds: u16,
    },
    /// Apply one shared damage roll and a separate saving throw to each
    /// combatant inside a duel-centered sphere.
    ///
    /// Current duel geometry only represents the player and one opponent.
    /// This effect requires an active duel and can center on a combatant or a
    /// selected point along the duel axis.
    Area {
        /// Base radius of the sphere in feet.
        radius_feet: u16,
        /// Radius added per spell-slot level above the base spell level.
        #[serde(default)]
        radius_feet_per_slot_above: u16,
        /// Feet a non-center creature is pushed away after failing its save.
        #[serde(default)]
        push_non_center_on_failure_feet: Option<u16>,
        /// The single saving throw and matching damage effect applied in area.
        effects: Vec<SpellEffect>,
    },
    /// Create a persistent area centered on a selected point along the duel axis.
    ///
    /// Unlike [`SpellEffect::Area`], this effect does not resolve saves or
    /// damage when cast. The area remains in combat state until its duration
    /// expires or its required concentration ends.
    CreateCombatArea {
        /// Spatial behavior supplied by the active ruleset.
        kind: crate::CombatAreaKind,
        /// Base radius of the area in feet.
        radius_feet: u16,
        /// Radius added for each slot level above the spell's base level.
        #[serde(default)]
        radius_feet_per_slot_above: u16,
        /// Maximum duration in combat rounds.
        duration_rounds: u16,
        /// Wind speed in miles per hour that disperses the area, if applicable.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        disperses_at_wind_speed_mph: Option<u16>,
        /// Maximum distance from the caster for the selected point.
        range_feet: u16,
    },
    /// Roll one shared hit-point budget through a caster-originating duel area
    /// and paralyze creatures from nearest to farthest while the budget permits.
    ///
    /// The current duel model reduces the area to its player-opponent line.
    /// It cannot represent objects, extra creatures, or the cube's other
    /// spatial dimensions.
    HitPointBudgetAreaCondition {
        /// Maximum duel distance from the caster included in the area.
        radius_feet: u16,
        /// Whether the caster is also a creature in the affected area.
        #[serde(default)]
        include_caster: bool,
        /// Base hit-point budget dice.
        dice: Vec<DiceGroup>,
        /// Additional dice rolled for each slot above the spell's base level.
        #[serde(default)]
        dice_per_slot_above_base: Option<DiceGroup>,
        /// Condition applied to each creature covered by the remaining budget.
        condition: ContentId,
        /// Base duration in combat rounds.
        rounds: u16,
        /// Additional rounds added for each two slot levels above base.
        #[serde(default)]
        rounds_per_two_slots_above_base: u16,
    },
    /// Restore hit points to the selected target.
    Healing {
        /// Dice rolled for the healing.
        dice: Vec<DiceGroup>,
    },
    /// Stabilize a living combatant who has 0 hit points.
    Stabilize,
    /// Restore hit points from base dice and a scaled spellcasting modifier.
    CastingAbilityHealing {
        /// Base dice or, in a cast resolution, the complete dice expression.
        dice: Vec<DiceGroup>,
        /// One die of this size per level above the spell's base level.
        #[serde(default)]
        extra_die_per_slot: Option<u8>,
        /// Multiplier applied to the caster's spellcasting ability modifier.
        #[serde(default = "default_ability_modifier_multiplier")]
        ability_modifier_multiplier: u8,
        /// Reject targets above this percentage of their hit point maximum.
        #[serde(default)]
        target_hp_at_most_percent: Option<u8>,
    },
    /// Apply a named condition for a number of combat rounds.
    ApplyCondition {
        /// Condition supplied by the active ruleset.
        condition: ContentId,
        /// Duration in rounds.
        rounds: u16,
        /// Ability save that can end this condition.
        #[serde(default)]
        ends_on_save: Option<ContentId>,
        /// When the save that can end this condition is made.
        #[serde(default)]
        save_timing: ConditionSaveTiming,
        /// Optional damage applied at the end of the target's next turn.
        ///
        /// This trigger requires a one-round duration so it resolves only
        /// once, at the end of the target's next duel turn.
        #[serde(default)]
        damage_at_target_turn_end: Option<SpellDelayedDamage>,
        /// Optional condition durations selected by the target's creature kind.
        #[serde(default)]
        target_duration_overrides: Vec<SpellConditionDurationOverride>,
    },
    /// Apply a save-ended condition that temporarily imposes exhaustion.
    ///
    /// The target's prior level is retained so the temporary effect can end
    /// without removing exhaustion gained while the condition was active.
    ApplyTemporaryExhaustionCondition {
        /// Condition supplied by the active ruleset.
        condition: ContentId,
        /// Duration in combat rounds.
        rounds: u16,
        /// Ability save that can end this condition.
        ends_on_save: ContentId,
        /// When the save that can end this condition is made.
        #[serde(default)]
        save_timing: ConditionSaveTiming,
        /// Exhaustion level imposed at the spell's base slot level.
        levels: u8,
        /// Exhaustion levels imposed at selected higher slot levels.
        #[serde(default)]
        upcast: Vec<TemporaryExhaustionUpcast>,
    },
    /// Apply a condition only when a failed saving throw misses its DC by at
    /// least the configured margin.
    ApplyConditionOnSaveFailureBy {
        /// Minimum amount by which the failed save must miss its DC.
        minimum_failure_by: u8,
        /// Condition effect to apply when the save misses by that margin.
        effect: Box<SpellEffect>,
    },
    /// Add exhaustion levels to the duel opponent, up to a ruleset cap.
    ///
    /// Character exhaustion requires persistent character-state support and is
    /// not represented by this duel-scoped effect.
    AddExhaustion {
        /// Number of levels added by the effect.
        levels: u8,
        /// Maximum exhaustion level this effect can reach.
        maximum: u8,
    },
    /// Remove a named condition from the selected target.
    RemoveCondition {
        /// Condition supplied by the active ruleset.
        condition: ContentId,
    },
    /// Remove one selected condition from the target's active duel conditions.
    RemoveOneCondition {
        /// Conditions the caster may select for removal, in display order.
        conditions: Vec<ContentId>,
        /// Require the cure spell's effective level to meet the active
        /// condition's recorded source spell level when that level exists.
        ///
        /// The default preserves Resistant Spell semantics in older cast
        /// snapshots that predate this field.
        #[serde(default = "default_source_level_cure_gate")]
        must_meet_source_spell_level: bool,
    },
    /// End one active spell effect on the target, using its recorded source level.
    DispelSpell {
        /// A cast at this slot level or higher automatically ends an eligible spell.
        automatic_spell_level: u8,
        /// Transfiguration spells cannot be ended by this dispel effect.
        excludes_transfiguration: bool,
        /// When set, only active spells from this school can be ended.
        #[serde(default)]
        required_school: Option<String>,
        /// Active character feature that guarantees success on a higher-level spell.
        #[serde(default)]
        automatic_success_feature: Option<ContentId>,
    },
    /// End each ongoing spell on the target, checking separately for spells
    /// above the effective level of this cast.
    DispelAllSpells,
    /// Remove every active spell effect whose target condition carries this tag.
    DispelSpellsByConditionTag {
        /// Typed condition tag identifying the defensive effects to end.
        tag: ConditionTag,
    },
    /// Increase the separation between the characters in a one-opponent duel.
    Knockback {
        /// Base distance pushed away from the caster.
        base_feet: u16,
        /// Additional feet per point of the caster's spellcasting modifier.
        casting_modifier_multiplier: u8,
        /// Additional feet for each effective spell level above the base spell level.
        #[serde(default)]
        feet_per_spell_level_above_base: u16,
        /// Permit the caster to select an opponent-held object instead of the creature.
        ///
        /// Older content keeps the original creature-only target behavior.
        #[serde(default)]
        allow_held_object_target: bool,
        /// Require a Strength contest using this caster modifier for a creature
        /// or carried-object target.
        #[serde(default)]
        contest_strength_modifier: Option<i8>,
    },
    /// Pull the caster and selected creature toward one another.
    PullTogether {
        /// Distance each combatant moves at the spell's base level.
        base_feet_per_actor: u16,
        /// Additional distance each combatant moves per slot above base.
        feet_per_slot_above_base: u16,
        /// Whether the target resisted and only the caster is pulled.
        #[serde(default)]
        mode: PullMode,
    },
    /// Drop one object held by the duel opponent.
    DropHeldObject {
        /// Distance the object lands from its holder at the spell's base level.
        base_distance_feet: u16,
        /// Additional drop distance per slot level above the spell's base level.
        #[serde(default)]
        distance_feet_per_slot_above_base: u16,
    },
    /// Make one selected opponent-held object grant its holder Advantage
    /// against nonmagical Disarm attempts for a duel-local duration.
    ProtectHeldObjectAgainstDisarm {
        /// Duration in duel rounds.
        rounds: u16,
    },
    /// Restore a named character resource by an exact amount.
    RestoreResource {
        /// Resource supplied by the active ruleset.
        resource: ContentId,
        /// Amount restored.
        amount: u16,
    },
    /// Change a story flag through the existing scene-effect model.
    SceneFlag {
        /// Story flag key.
        key: String,
        /// Value to set or add.
        value: i32,
        /// Whether `value` is added to the existing flag.
        add: bool,
    },
    /// Show that a direction-finding spell points the caster's wand north.
    PointWandNorth,
    /// Reveal the recent non-Prior-Incantato spell history of the caster's wand.
    PriorIncantato,
}

/// Exhaustion level imposed by a temporary-exhaustion spell at one slot level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporaryExhaustionUpcast {
    /// Minimum effective spell slot level for this value.
    pub slot_level: u8,
    /// Exhaustion level imposed at this slot level.
    pub levels: u8,
}

const fn default_source_level_cure_gate() -> bool {
    true
}

impl SpellEffect {
    /// Whether resolving this effect needs a selected actor.
    #[must_use]
    pub const fn requires_target(&self) -> bool {
        !matches!(
            self,
            Self::SceneFlag { .. } | Self::PointWandNorth | Self::PriorIncantato
        )
    }
}

/// Combat behavior for a named condition supplied by the active ruleset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionDefinition {
    /// Stable condition identifier.
    pub id: ContentId,
    /// Display name used by the combat panel.
    pub title: String,
    /// Player-facing rules summary.
    pub description: String,
    /// Whether the affected opponent skips its combat response.
    #[serde(default)]
    pub prevents_actions: bool,
    /// Whether a hostile target skips its combat response while affected.
    ///
    /// This is useful for a charmed duel opponent: the current one-opponent
    /// model has no alternate targets or social actions to resolve.
    #[serde(default)]
    pub prevents_hostile_actions: bool,
    /// Whether damage from the player ends this condition in a duel.
    #[serde(default)]
    pub ends_when_harmed_by_player: bool,
    /// Roll mode granted to attacks made against the affected combatant.
    #[serde(default)]
    pub attack_rolls_against: Option<RollMode>,
    /// Roll mode applied to attacks made by the affected combatant.
    #[serde(default)]
    pub attack_rolls_by: Option<RollMode>,
    /// Ability saves the affected combatant automatically fails while this
    /// condition is active.
    #[serde(default)]
    pub auto_fail_saves: Vec<ContentId>,
    /// Ability saves the affected combatant rolls with Disadvantage.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disadvantage_on_saves: Vec<ContentId>,
    /// Damage outcome used when the affected combatant succeeds or fails one
    /// of the configured saves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saving_throw_damage_adjustment: Option<SavingThrowDamageAdjustment>,
    /// Typed categories represented by this condition.
    #[serde(default)]
    pub tags: Vec<ConditionTag>,
    /// Saving-throw categories against which this condition grants Advantage.
    #[serde(default)]
    pub saving_throw_advantage_against: Vec<ConditionTag>,
    /// Caster action and opponent escape rule while this spell condition lasts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sustained_action: Option<SustainedAction>,
    /// Ability check the affected creature may spend its action to make to end
    /// this condition against the original caster's spell save DC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_escape_ability: Option<ContentId>,
    /// Voluntary movement restriction imposed by this condition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub movement_restriction: Option<MovementRestriction>,
    /// Signed armor class modifier from this active condition. Distinct
    /// conditions stack; a repeated condition on one target refreshes its
    /// existing instance. The alias keeps older content packs readable.
    #[serde(
        default,
        alias = "armor_class_bonus",
        skip_serializing_if = "Option::is_none"
    )]
    pub armor_class_modifier: Option<i8>,
    /// Signed saving throw modifiers keyed by ability ID.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub saving_throw_modifiers: std::collections::BTreeMap<ContentId, i8>,
    /// Saving throw and effects triggered whenever this creature moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub movement_trigger: Option<ConditionMovementTrigger>,
    /// Player action available to stabilize a downed combatant while this
    /// condition remains active on that target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stabilization_check: Option<StabilizationCheck>,
}

/// A typed skill check that can stabilize a target bearing a combat condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StabilizationCheck {
    /// Ability used for the check.
    pub ability: Ability,
    /// Skill used for proficiency and skill-specific modifiers.
    pub skill: ContentId,
    /// Difficulty class for the check.
    pub dc: u8,
    /// Roll mode granted by the target's active condition.
    #[serde(default)]
    pub mode: RollMode,
    /// Hit points restored to the target when the check succeeds.
    pub hit_points_on_success: u8,
}

/// A damage type resisted while a named combat condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionDamageResistance {
    /// Condition that grants the resistance while active on a combatant.
    pub condition: ContentId,
    /// Damage type reduced by this condition.
    pub damage_type: ContentId,
    /// Restrict this resistance to damage from nonmagical sources.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nonmagical_only: bool,
}

/// A damage type prevented while a named combat condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionDamageImmunity {
    /// Condition that grants immunity while active on a combatant.
    pub condition: ContentId,
    /// Damage type prevented by this condition.
    pub damage_type: ContentId,
}

/// A damage type that is doubled while a named combat condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionDamageVulnerability {
    /// Condition that grants the vulnerability while active on a combatant.
    pub condition: ContentId,
    /// Damage type doubled by this condition.
    pub damage_type: ContentId,
}

/// Advantage on a particular skill check while a condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionSkillCheckAdvantage {
    /// Condition granting the advantage.
    pub condition: ContentId,
    /// Ability used for the check.
    pub ability: Ability,
    /// Skill used for the check.
    pub skill: ContentId,
}

/// Disadvantage on a particular skill check while a condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionSkillCheckDisadvantage {
    /// Condition imposing the disadvantage.
    pub condition: ContentId,
    /// Ability used for the check.
    pub ability: Ability,
    /// Skill used for the check.
    pub skill: ContentId,
}

/// Disadvantage on checks using an ability while a condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionAbilityCheckDisadvantage {
    /// Condition imposing the disadvantage.
    pub condition: ContentId,
    /// Ability used for the check.
    pub ability: Ability,
}

/// Advantage against a condition tag, except when the applied condition has another tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionSavingThrowAdvantageExcept {
    /// Condition granting the advantage.
    pub condition: ContentId,
    /// Tag on the condition the saving throw would prevent.
    pub condition_tag: ConditionTag,
    /// Tag that excludes the saving throw from this advantage.
    pub excluded_tag: ConditionTag,
}

/// A minimum effective ability score granted while a condition is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionAbilityScoreFloor {
    /// Condition granting the minimum.
    pub condition: ContentId,
    /// Ability whose effective score is raised.
    pub ability: ContentId,
    /// Minimum score while the condition remains active.
    pub minimum: u8,
}

/// Typed save and failure effects for movement under an active condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionMovementTrigger {
    /// Ability used for the save triggered by movement.
    pub ability: ContentId,
    /// Condition applied when the movement save fails.
    pub condition_on_failure: ContentId,
    /// Duration of the failure condition in duel rounds.
    pub condition_rounds: u16,
    /// Damage dealt when the movement save fails.
    pub damage_on_failure: SpellDelayedDamage,
}

/// A condition's damage outcome override for selected saving throw abilities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavingThrowDamageAdjustment {
    /// Ability saves that use these outcome overrides.
    pub abilities: Vec<ContentId>,
    /// Damage outcome when the target succeeds on one of the configured saves.
    pub on_success: SaveDamageOutcome,
    /// Damage outcome when the target fails one of the configured saves.
    pub on_failure: SaveDamageOutcome,
}

/// Damage taken after a saving throw resolves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SaveDamageOutcome {
    /// Apply the spell's ordinary damage for this save result.
    Full,
    /// Apply half of the rolled damage, rounding down.
    Half,
    /// Apply none of the rolled damage.
    Prevented,
}

/// How an active condition changes the creature's voluntary movement speed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MovementRestriction {
    /// Halve speed, rounding down.
    Halved,
    /// Reduce speed to zero, including bonuses.
    Stopped,
    /// Reduce speed by this many feet. Multiple reductions use the largest value.
    ReducedBy(u16),
}

/// A damage action granted by a sustained spell condition in a duel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SustainedAction {
    /// Player-facing action label.
    pub title: String,
    /// Save against damage. Success halves the result.
    pub save_ability: ContentId,
    /// Dice at the spell's base level.
    pub dice: crate::DiceGroup,
    /// Extra dice of this size for each effective level above the base.
    #[serde(default)]
    pub extra_die_per_level: Option<u8>,
    /// Type of the resulting damage.
    pub damage_type: ContentId,
    /// Ability check the affected opponent can spend its action to make.
    pub escape_ability: ContentId,
}

/// A ruleset-independent category used to connect condition-specific effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionTag {
    /// Allow the player to describe the appearance changed by this condition.
    DescribableAppearance,
    /// A drastic change can be recognized through an observer's Investigation action.
    InspectableDisguise,
    /// Remove the condition after the affected creature makes an attack roll.
    DisadvantageOnNextAttack,
    /// The affected creature cannot use a wand to cast spells.
    WandUnavailable,
    /// The affected creature cannot perform somatic components.
    SomaticUnavailable,
    /// The affected creature cannot see visible targets.
    Blinded,
    /// The affected creature cannot hear sounds.
    Deafened,
    /// The condition represents becoming frightened.
    Frightened,
    /// The condition represents being charmed.
    Charmed,
    /// The frightened condition was caused by a Dementor.
    DementorFear,
    /// An active spell condition that represents defensive magic.
    DefensiveMagic,
    /// An active condition that stops low-level ranged spell attacks.
    LowLevelSpellAttackWard,
    /// Physical posture that persists until the creature stands up.
    Prone,
    /// The condition represents a creature held in a grapple.
    Grappled,
    /// Grappling uses the 2014 opposed ability-check procedure in a duel.
    GrappleContest,
    /// A Pin condition linked to the player's active grapple.
    GrapplePin,
    /// The condition persists until removed and is not shortened by round advancement.
    UntilDispelled,
    /// A form changed by instantaneous magic persists until explicitly restored.
    PersistentForm,
    /// A condition that persists until the affected creature is harmed or receives a condition.
    UntilHarmed,
    /// The creature spends its movement dancing in place without changing position.
    DancingInPlace,
    /// The affected creature can end this condition by spending its action.
    ///
    /// Action-removable conditions can be ended by spending an action.
    ActionRemovable,
    /// The affected creature can end this condition with a bonus action.
    BonusActionRemovable,
    /// Light emitted in a cone, with a further dim-light extension.
    EmitsLight {
        /// Length of the bright cone in feet.
        bright_cone_feet: u16,
        /// Additional length of dim light in feet.
        dim_extension_feet: u16,
    },
    /// Light emitted in a radius, with a further ring of dim light.
    EmitsLightRadius {
        /// Radius of bright light in feet.
        bright_radius_feet: u16,
        /// Additional radius of dim light in feet.
        dim_extension_feet: u16,
    },
    /// The affected creature can breathe underwater while this condition lasts.
    BreathesUnderwater,
    /// The affected creature can breathe in a vacuum while this condition lasts.
    BreathesInVacuum,
    /// On the creature's next saving throw, subtract a roll of this die once.
    SavingThrowPenaltyDie {
        /// Number of sides on the die subtracted from the next saving throw.
        sides: u8,
    },
    /// The creature must save with this ability to cast a verbal spell.
    VerbalSpellSave {
        /// Ability used for the save against verbal spellcasting.
        ability: crate::Ability,
    },
    /// The affected creature cannot take reactions while this condition lasts.
    PreventsReactions,
    /// The affected creature can use an action or a bonus action on its turn.
    ActionOrBonusAction,
    /// The affected creature can make at most one melee or ranged attack on its turn.
    SingleAttackPerTurn,
    /// Delay an action spell when the casting d20 reaches this value.
    DelayActionSpell {
        /// Inclusive minimum roll that delays the spell, from 1 to 20.
        minimum_roll: u8,
    },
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
    /// Ability modifier applied to each level's hit point gain, when configured.
    #[serde(default)]
    pub hit_point_ability: Option<ContentId>,
    /// Requirements for taking the first level in the class.
    #[serde(default)]
    pub prerequisites: Vec<RulePredicate>,
    /// Requirements for adding this class after another class.
    #[serde(default)]
    pub multiclass_prerequisites: Vec<RulePredicate>,
}

/// Grants received when a character enters a class through multiclassing.
///
/// An absent entry leaves the class unavailable for new multiclass levels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassMulticlassEntry {
    /// Class receiving its first level.
    pub class_id: ContentId,
    /// Starting grants specific to multiclass entry.
    #[serde(default)]
    pub effects: Vec<AtomicEffect>,
}

/// Class-specific runtime spellcasting policy loaded with a ruleset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassMagicProfile {
    /// Class that uses this policy.
    pub class_id: ContentId,
    /// Highest spell level supported by this class profile.
    pub maximum_spell_level: u8,
    /// Whether the class uses known spells or prepares known spells.
    pub preparation: SpellPreparation,
    /// Optional character-dependent limit for prepared spells.
    ///
    /// When absent, the fixed capacity in `preparation` remains in effect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preparation_capacity: Option<PreparedSpellCapacity>,
    /// Whether the class's level-up exchanges may include cantrips.
    #[serde(default)]
    pub allow_cantrip_replacements: bool,
    /// Whether the class can exchange one cantrip at the end of a long rest.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_cantrip_exchange_on_long_rest: bool,
    /// Optional feature that restores selected permanent slots after a short rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_rest_slot_recovery: Option<ShortRestSlotRecoveryProfile>,
    /// Minimum class level at which one prepared spell can be exchanged on a short rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_rest_prepared_exchange_minimum_level: Option<u8>,
    /// Choice category containing options that may be learned as Metamagic.
    ///
    /// A progression table with nonzero Metamagic counts must reference a
    /// category whose kind is `Metamagic`.
    #[serde(default)]
    pub metamagic_category: Option<ContentId>,
    /// Sorcery-point conversions available as a class feature.
    ///
    /// When present, the class may create temporary spell slots at the
    /// configured point costs once it reaches the declared class level.
    #[serde(default)]
    pub flexible_casting: Option<FlexibleCastingProfile>,
    /// A class feature that raises a spell's effective level by spending
    /// Sorcery Points without consuming a higher-level slot.
    #[serde(default)]
    pub fierce_spell: Option<FierceSpellProfile>,
    /// A class feature that raises a spell's level only for defensive checks.
    #[serde(default)]
    pub resistant_spell: Option<ResistantSpellProfile>,
    /// Spells granted by a class, feature, or selectable option.
    #[serde(default)]
    pub spell_grants: Vec<SpellGrant>,
    /// Complete per-class-level numeric advancement for this casting class.
    ///
    /// When present, this table supplies slot maxima and source-defined
    /// spellcasting counts for every supported class level. Older packs may
    /// leave it empty and use `slot_progression` until their content is updated.
    #[serde(default)]
    pub class_progression: Vec<ClassMagicProgression>,
    /// Slot maxima granted at class levels.
    ///
    /// This legacy field remains readable for rulesets that predate
    /// `class_progression`.
    #[serde(default)]
    pub slot_progression: Vec<SpellSlotProgression>,
}

/// Source-defined capacity for a class that prepares spells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PreparedSpellCapacity {
    /// Evaluate a ruleset formula using the current character.
    Formula(RuleFormula),
    /// Capacity by class level, starting at level one.
    ClassLevelTable(Vec<u8>),
}

/// Budget for recovering spell slots during a short rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlotRecoveryBudget {
    /// Half the casting class level, rounded up.
    HalfClassLevelRoundedUp,
    /// A fixed number of combined slot levels.
    Fixed(u8),
}

/// A once-per-long-rest feature that recovers expended spell slots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortRestSlotRecoveryProfile {
    /// Single-use resource consumed when the recovery is used.
    pub resource: ContentId,
    /// Minimum level in the casting class.
    pub minimum_class_level: u8,
    /// Highest slot level this feature can recover.
    pub maximum_slot_level: u8,
    /// Maximum sum of the recovered slot levels.
    pub budget: SlotRecoveryBudget,
}

/// Ruleset configuration for spending a character's class Hit Dice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HitDiceProfile {
    /// Resource tracking the number of unspent Hit Dice.
    pub resource: ContentId,
    /// Ability whose modifier is added to each healing roll.
    pub ability: ContentId,
    /// Minimum hit points restored by each die before feature bonuses.
    #[serde(default)]
    pub minimum_healing: u8,
}

/// Available Hit Dice for a short rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortRestHitDiceOptions {
    /// Sides on the class Hit Die.
    pub sides: u8,
    /// Number of unspent dice.
    pub available: u8,
}

/// Available slot choices for one short-rest recovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortRestSlotRecoveryOptions {
    /// Maximum sum of the selected slot levels.
    pub budget: u8,
    /// Expended permanent slots available to recover, by level.
    pub available: BTreeMap<u8, u8>,
}

/// Class-profile rules for converting Sorcery Points into temporary slots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlexibleCastingProfile {
    /// Minimum level in this class required to use the conversions.
    pub minimum_class_level: u8,
    /// Sorcery Point cost keyed by the level of a created slot.
    ///
    /// A profile may omit levels the class cannot create. Temporary slots
    /// gained from this table disappear on a long rest.
    pub create_slot_costs: BTreeMap<u8, u8>,
}

/// Class-profile rules for raising a spell's effective level with Sorcery Points.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FierceSpellProfile {
    /// Minimum level in this class required to use the feature.
    pub minimum_class_level: u8,
    /// Maximum number of levels by which a cast may be raised.
    pub maximum_level_increase: u8,
    /// Sorcery Point cost for each level of increase.
    pub sorcery_points_per_level: u8,
}

/// Class-profile rules for raising a spell's level when another spell acts on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResistantSpellProfile {
    /// Minimum level in this class required to use the feature.
    pub minimum_class_level: u8,
    /// Sorcery Point cost for each level of defensive resistance.
    pub sorcery_points_per_level: u8,
}

impl ClassMagicProfile {
    /// Whether this class grants spellcasting, including cantrip-only profiles.
    ///
    /// Noncasting classes may still use this table for features and choices.
    #[must_use]
    pub fn has_spellcasting(&self) -> bool {
        self.maximum_spell_level > 0
            || self
                .class_progression
                .iter()
                .any(|row| row.cantrips_known > 0 || row.spells_known > 0)
            || self
                .spell_grants
                .iter()
                .any(|grant| !grant.spells.is_empty())
    }

    /// Returns whether an exchange keeps both spells in the same category
    /// and respects the highest slot level at the next class level.
    #[must_use]
    pub const fn allows_replacement_levels(
        &self,
        previous: u8,
        replacement: u8,
        maximum_spell_level: u8,
    ) -> bool {
        if previous == 0 {
            self.allow_cantrip_replacements && replacement == 0
        } else {
            replacement > 0 && replacement <= maximum_spell_level
        }
    }

    /// Returns the source-defined magic progression for one class level.
    #[must_use]
    pub fn progression_at(&self, class_level: u8) -> Option<&ClassMagicProgression> {
        self.class_progression
            .iter()
            .find(|progression| progression.class_level == class_level)
    }
}

/// Numeric magic and proficiency values granted at one class level.
///
/// The level-one row describes starting spell counts. Later rows describe the
/// resulting totals after that class level is gained, including the number of
/// known spells the class may replace during the level-up choice.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassMagicProgression {
    /// Class level represented by this row.
    pub class_level: u8,
    /// Proficiency bonus shown by the class table.
    pub proficiency_bonus: u8,
    /// Total cantrips known at this class level.
    pub cantrips_known: u8,
    /// Total leveled spells known at this class level.
    pub spells_known: u8,
    /// Maximum spell slots by spell level; index zero stores first-level slots.
    pub slot_maxima: [u8; 9],
    /// Sorcery points shown by this class table.
    pub sorcery_points: u8,
    /// Number of metamagic options known at this class level.
    pub metamagic_options: u8,
    /// Shared limit on exchanges of known spells when gaining this level.
    pub spell_replacements_on_level_up: u8,
    /// Features granted automatically when this class level is reached.
    #[serde(default)]
    pub feature_grants: Vec<ContentId>,
    /// Choice groups offered when this class level is gained.
    #[serde(default)]
    pub feature_choices: Vec<LevelUpChoiceGrant>,
}

/// One category of selectable class, school, or feature options awarded at a
/// specific class level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelUpChoiceGrant {
    /// Category containing the options offered by this grant.
    pub category: ContentId,
    /// Conditions that must hold after earlier grants in this level-up have
    /// been applied for this choice group to be available.
    #[serde(default)]
    pub prerequisites: Vec<RulePredicate>,
    /// When set, this grant's minimum is required only when the predicate is
    /// satisfied after earlier choices in the same level-up have been applied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_when: Option<RulePredicate>,
    /// Minimum number of options the player must choose.
    pub minimum: u8,
    /// Maximum number of options the player may choose.
    pub maximum: u8,
    /// When set, choices must reference spells the character already knows
    /// at exactly this spell level. Spell IDs are used directly as option IDs.
    #[serde(default)]
    pub spell_level: Option<u8>,
}

/// Spells that a content source may teach during a learning window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellGrant {
    /// Class, feature, or selectable option that grants the spells.
    pub source: ContentId,
    /// Spell definitions available from this source.
    pub spells: Vec<ContentId>,
}

/// The kind of ruleset choice that activates an automatic spell grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BonusSpellSourceKind {
    /// The source ID is selected in a character choice category.
    Selection,
    /// The source ID is a feature granted to the character.
    Feature,
}

/// Spells a character learns automatically after meeting a slot-level gate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BonusSpellGrant {
    /// Selected option or feature that activates this grant.
    pub source: ContentId,
    /// How to find the active source on a character.
    pub source_kind: BonusSpellSourceKind,
    /// Minimum spell slot level required; zero represents a cantrip grant.
    /// `None` is used when selecting the feature itself grants the spell.
    pub slot_level: Option<u8>,
    /// Spell definitions learned without using the class's known-spell limit.
    pub spells: Vec<ContentId>,
}

/// Spell-slot maxima granted at one class level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellSlotProgression {
    /// Class level that grants these slot maxima.
    pub class_level: u8,
    /// Slot maxima by spell level; index zero stores first-level slots.
    pub maxima: [u8; 9],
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

/// Sorcery-point cost rule for applying a Metamagic option to a spell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetamagicPointCost {
    /// Spend an exact number of Sorcery Points.
    Fixed(u8),
    /// Spend points equal to the spell's base level, with cantrips costing one.
    SpellLevelMinimumOne,
}

impl MetamagicPointCost {
    /// Calculates the cost from a spell's base level.
    #[must_use]
    pub const fn points_for_spell_level(self, spell_level: u8) -> u8 {
        match self {
            Self::Fixed(points) => points,
            Self::SpellLevelMinimumOne => {
                if spell_level == 0 {
                    1
                } else {
                    spell_level
                }
            }
        }
    }
}

/// A typed spell transformation granted by a Metamagic option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetamagicTransformation {
    /// Double condition durations that meet the configured minimum, up to a cap.
    DoubleConditionDuration {
        /// Minimum current duration eligible for doubling, in combat rounds.
        minimum_rounds: u16,
        /// Maximum resulting duration, in combat rounds.
        maximum_rounds: u16,
    },
    /// Give the selected target disadvantage on its first saving throw against the spell.
    DisadvantageOnFirstSavingThrow,
    /// Change an action spell's casting time to a bonus action for this cast.
    QuickenedSpell,
}

/// Cost, pairing, and transformation rules for one selectable Metamagic option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetamagicOptionRules {
    /// Sorcery Points spent when this option modifies a spell.
    pub cost: MetamagicPointCost,
    /// Other option IDs this option may be paired with.
    #[serde(default)]
    pub compatible_with: Vec<ContentId>,
    /// Typed spell transformations applied when this option is selected.
    #[serde(default)]
    pub transformations: Vec<MetamagicTransformation>,
}

impl MetamagicOptionRules {
    /// Returns whether these two distinct options may be combined.
    ///
    /// Pairing is allowed when either option explicitly names the other. This
    /// permits packs to express an exception on the option that grants it.
    #[must_use]
    pub fn can_combine_with(
        &self,
        self_id: &ContentId,
        other: &Self,
        other_id: &ContentId,
    ) -> bool {
        self_id != other_id
            && (self.compatible_with.contains(other_id) || other.compatible_with.contains(self_id))
    }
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
    /// Typed point-cost and compatibility rules for Metamagic options.
    #[serde(default)]
    pub metamagic: Option<MetamagicOptionRules>,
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
    /// Extra points restored on a short rest after reaching a class level.
    #[serde(default)]
    pub short_rest_recovery: Option<ShortRestResourceRecovery>,
}

/// A class-gated amount of a resource restored after a short rest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortRestResourceRecovery {
    /// Class that grants this recovery.
    pub class_id: ContentId,
    /// Minimum level in `class_id` required to gain this recovery.
    pub minimum_class_level: u8,
    /// Points restored, capped at the resource's current maximum.
    pub amount: u16,
}

/// Authored information revealed when a carried magic consumable is identified.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MagicItemIdentification {
    /// Unique consumable definition covered by this profile.
    pub item: ContentId,
    /// Spell used to identify the item.
    pub spell: ContentId,
    /// Properties revealed to the player.
    pub properties: Vec<String>,
    /// Instructions for using the item's properties.
    pub usage: String,
    /// Spell that created the item, when known.
    pub created_by: Option<ContentId>,
    /// Spells currently affecting the item in the authored scenario.
    #[serde(default)]
    pub affecting_spells: Vec<ContentId>,
}

/// All atomic character content loaded from a ruleset catalog.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesetCatalog {
    /// Manifest capabilities supplied by the content loader at runtime.
    ///
    /// The manifest owns these values. Standalone catalog serialization omits
    /// them, and callers constructing catalogs directly must supply them when
    /// enabling multiclass advancement.
    #[serde(skip)]
    pub runtime_capabilities: Option<RulesetCapabilities>,
    /// Number of days in a natural year. Absence leaves natural aging unconfigured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aging_year_days: Option<u16>,
    /// Optional travel pace and passive observation rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub travel_pace: Option<crate::TravelPaceRules>,
    /// Optional rules for spending Hit Dice to heal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit_dice: Option<HitDiceProfile>,
    /// Whether ordinary spellcasting requires a wand in this ruleset.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub requires_wand: bool,
    /// Optional cover bonuses for tactical battlefields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<crate::CoverRules>,
    /// Optional identification details for unique magic consumables.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub magic_item_identifications: Vec<MagicItemIdentification>,
    /// Optional fifth-edition carrying calculation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carrying: Option<crate::CarryingRules>,
    /// Optional item weights in half pounds. A nonempty map enables weight limits.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inventory_weights_half_pounds: BTreeMap<ContentId, u32>,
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
    /// Typed items that may be granted to a character's inventory.
    #[serde(default)]
    pub items: Vec<ItemDefinition>,
    /// Reusable atomic features.
    #[serde(default)]
    pub features: Vec<FeatureDefinition>,
    /// Ruleset-specific resources.
    #[serde(default)]
    pub resources: Vec<ResourceDefinition>,
    /// Spells and magical techniques available to the ruleset.
    #[serde(default)]
    pub spells: Vec<SpellDefinition>,
    /// Automatic spells granted by selected options or features at slot levels.
    #[serde(default)]
    pub bonus_spell_grants: Vec<BonusSpellGrant>,
    /// Conditions with mechanics supported by the current combat engine.
    #[serde(default)]
    pub conditions: Vec<ConditionDefinition>,
    /// Skill checks granted advantage by active conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_skill_check_advantages: Vec<ConditionSkillCheckAdvantage>,
    /// Skill checks disadvantaged by active conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_skill_check_disadvantages: Vec<ConditionSkillCheckDisadvantage>,
    /// Ability checks disadvantaged by active conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_ability_check_disadvantages: Vec<ConditionAbilityCheckDisadvantage>,
    /// Saving throw advantages with an excluded condition tag.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_saving_throw_advantage_excepts: Vec<ConditionSavingThrowAdvantageExcept>,
    /// Effective ability score minimums granted by active conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_ability_score_floors: Vec<ConditionAbilityScoreFloor>,
    /// Damage type resistances granted by active conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_damage_resistances: Vec<ConditionDamageResistance>,
    /// Damage types prevented by active conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_damage_immunities: Vec<ConditionDamageImmunity>,
    /// Damage type vulnerabilities granted by active conditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_damage_vulnerabilities: Vec<ConditionDamageVulnerability>,
    /// Named values used by formulas and generic character sheets.
    #[serde(default)]
    pub derived: Vec<DerivedDefinition>,
    /// Multiclassable class definitions.
    #[serde(default)]
    pub classes: Vec<ClassDefinition>,
    /// Classes whose first level can be entered during play.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub multiclass_entries: Vec<ClassMulticlassEntry>,
    /// Runtime spellcasting profiles keyed by class.
    #[serde(default)]
    pub magic_profiles: Vec<ClassMagicProfile>,
    /// Optional XP requirements and rewards available to campaign choices.
    #[serde(default)]
    pub experience: ExperienceRules,
    /// Optional edition-specific exhaustion behavior.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exhaustion: Option<ExhaustionRules>,
}

/// Advancement thresholds and named experience rewards supplied by a pack.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExperienceRules {
    /// Cumulative XP by character level, starting with zero at level one.
    /// An empty table leaves advancement under manual campaign control.
    #[serde(default)]
    pub thresholds: Vec<u32>,
    /// Positive awards that scene effects can grant once per character's run.
    #[serde(default)]
    pub awards: BTreeMap<ContentId, u32>,
}

impl ExperienceRules {
    /// Looks up the cumulative XP required to enter a character level.
    #[must_use]
    pub fn threshold_for_level(&self, level: u8) -> Option<u32> {
        self.thresholds
            .get(usize::from(level.checked_sub(1)?))
            .copied()
    }

    /// Checks the XP gate shared by the level-up workflow and engine.
    ///
    /// # Errors
    ///
    /// Returns the remaining XP or a missing threshold in an XP-based pack.
    pub fn validate_level_up(&self, current_xp: u32, next_level: u8) -> Result<(), String> {
        if self.thresholds.is_empty() {
            return Ok(());
        }
        let required = self
            .threshold_for_level(next_level)
            .ok_or_else(|| format!("No XP threshold is configured for level {next_level}."))?;
        if current_xp < required {
            return Err(format!(
                "Level {next_level} requires {required} XP. You have {current_xp} XP.",
            ));
        }
        Ok(())
    }

    /// Projects a named award at the given XP total before claims are applied.
    ///
    /// # Errors
    ///
    /// Returns an error for an unknown or zero award, or an overflowing total.
    pub fn plan_award(
        &self,
        reward: &ContentId,
        previous: u32,
    ) -> Result<crate::ExperienceAward, String> {
        let amount = self
            .awards
            .get(reward)
            .copied()
            .filter(|amount| *amount > 0)
            .ok_or_else(|| format!("XP reward `{reward}` has no positive configured award."))?;
        let current = previous
            .checked_add(amount)
            .ok_or_else(|| "The XP award exceeds the maximum total.".to_owned())?;
        Ok(crate::ExperienceAward {
            reward: reward.clone(),
            previous,
            current,
        })
    }
}

impl RulesetCatalog {
    /// Returns the die for an enabled class hit point progression.
    #[must_use]
    pub fn level_up_hit_die(&self, class_id: &ContentId) -> Option<u8> {
        let class = self.classes.iter().find(|class| &class.id == class_id)?;
        class.hit_point_ability.as_ref()?;
        u8::try_from(class.hit_die).ok().filter(|sides| *sides >= 2)
    }

    /// Returns the base level and preparation policy of a selected at-will spell.
    #[must_use]
    pub fn at_will_spell_cast(
        &self,
        character: &CharacterAggregate,
        spell_id: &ContentId,
    ) -> Option<(u8, bool)> {
        if !character.spellcasting.known_spells.contains(spell_id) {
            return None;
        }
        let option = self.options.iter().find(|option| {
            &option.id == spell_id
                && character
                    .selections
                    .get(&option.category)
                    .is_some_and(|selected| selected.contains(spell_id))
        })?;
        let always_prepared = option.effects.iter().find_map(|effect| match effect {
            AtomicEffect::GrantAtWillSpellCast {
                spell,
                always_prepared,
                ..
            } if spell == spell_id => Some(*always_prepared),
            _ => None,
        })?;
        let level = self
            .spells
            .iter()
            .find(|spell| &spell.id == spell_id)?
            .level;
        (level > 0).then_some((level, always_prepared))
    }

    /// Whether an active spell choice prepares this spell without using capacity.
    #[must_use]
    pub fn is_always_prepared_spell(
        &self,
        character: &CharacterAggregate,
        spell: &ContentId,
    ) -> bool {
        self.at_will_spell_cast(character, spell)
            .is_some_and(|(_, always_prepared)| always_prepared)
            || (character.spellcasting.known_spells.contains(spell)
                && self.options.iter().any(|option| {
                    &option.id == spell
                        && character
                            .selections
                            .get(&option.category)
                            .is_some_and(|selected| selected.contains(spell))
                        && option.effects.iter().any(|effect| {
                            matches!(
                                effect,
                                AtomicEffect::GrantFreeSpellCast {
                                    always_prepared: true,
                                    ..
                                }
                            )
                        })
                }))
    }

    /// Returns a selected spell's available slot-free cast resource and level.
    ///
    /// The option must be selected, its spell must be known, and the resource
    /// granted by its typed effect must have an available use. At-will casts
    /// use the spell ID as their resource marker and consume no resource.
    #[must_use]
    pub fn available_free_spell_cast(
        &self,
        character: &CharacterAggregate,
        spell_id: &ContentId,
    ) -> Option<(ContentId, u8)> {
        if let Some((level, _)) = self.at_will_spell_cast(character, spell_id) {
            return Some((spell_id.clone(), level));
        }
        if !character.spellcasting.known_spells.contains(spell_id)
            || !character
                .selections
                .values()
                .any(|selections| selections.contains(spell_id))
        {
            return None;
        }
        let option = self.options.iter().find(|option| &option.id == spell_id)?;
        let (resource, cast_level) = option.effects.iter().find_map(|effect| match effect {
            AtomicEffect::GrantFreeSpellCast {
                resource,
                cast_level,
                ..
            } => Some((resource, *cast_level)),
            _ => None,
        })?;
        let current = character.resources.get(resource)?;
        (current.current > 0 && current.maximum > 0).then(|| (resource.clone(), cast_level))
    }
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
    /// Language proficiencies recorded on the character.
    Languages,
    /// Tool and kit proficiencies recorded on the character.
    ToolProficiencies,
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

#[cfg(test)]
mod tests {
    use crate::{ContentId, CreatureSize, DuelCreatureKind, DuelOpponent};

    use super::{
        ConditionDefinition, ExhaustionPenalty, ExhaustionPenaltyEffect, ExhaustionRules,
        SpellCasting, SpellEffect, SpellTargets,
    };

    #[test]
    fn older_spell_casting_payload_defaults_dedication_to_false() {
        let casting: SpellCasting = ron::from_str("(concentration: true)")
            .expect("older spell casting payloads omit dedication");

        assert!(casting.concentration);
        assert!(!casting.dedication);
        assert!(!casting.cantrip_slot_upcast);
        assert!(casting.verbal_component);
    }

    #[test]
    fn spell_casting_can_explicitly_omit_its_verbal_component() {
        let casting: SpellCasting = ron::from_str("(verbal_component: false)")
            .expect("spell casting can declare a nonverbal spell");

        assert!(!casting.verbal_component);
    }

    #[test]
    fn visible_creature_except_undead_checks_kind_visibility_and_range() {
        let targets = SpellTargets::VisibleCreatureExceptUndeadWithin { feet: 90 };
        let opponent = |kind, visible, distance_feet| {
            Some(DuelOpponent {
                kind,
                visible,
                distance_feet,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size: None,
                on_ground: None,
                wearing_shoes: None,
            })
        };
        assert!(targets.requires_visible_opponent());
        for kind in [
            DuelCreatureKind::Living,
            DuelCreatureKind::Humanoid,
            DuelCreatureKind::Beast,
            DuelCreatureKind::Construct,
        ] {
            assert!(targets.allows_opponent(opponent(kind, true, 90)));
        }
        assert!(!targets.allows_opponent(opponent(DuelCreatureKind::Undead, true, 30)));
        assert!(!targets.allows_opponent(opponent(DuelCreatureKind::Living, false, 30)));
        assert!(!targets.allows_opponent(opponent(DuelCreatureKind::Living, true, 91)));
        assert!(!targets.allows_opponent(None));
    }

    #[test]
    fn visible_living_targets_include_humanoids_and_exclude_constructs_and_undead() {
        let targets = SpellTargets::VisibleLivingWithin { feet: 30 };
        let opponent = |kind| {
            Some(DuelOpponent {
                kind,
                visible: true,
                distance_feet: 30,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size: None,
                on_ground: None,
                wearing_shoes: None,
            })
        };
        for kind in [
            DuelCreatureKind::Living,
            DuelCreatureKind::Humanoid,
            DuelCreatureKind::Beast,
        ] {
            assert!(targets.allows_opponent(opponent(kind)));
        }
        for kind in [DuelCreatureKind::Construct, DuelCreatureKind::Undead] {
            assert!(!targets.allows_opponent(opponent(kind)));
        }
    }

    #[test]
    fn creature_range_without_sight_allows_self_and_checks_distance() {
        let targets = SpellTargets::CreatureWithin { feet: 120 };
        let mut opponent = DuelOpponent {
            kind: DuelCreatureKind::Living,
            distance_feet: 120,
            visible: false,
            hostile: true,
            attracted_to_character: false,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        };
        assert!(targets.allows_player());
        assert!(!targets.requires_visible_opponent());
        assert!(targets.allows_opponent(Some(opponent)));
        opponent.distance_feet = 121;
        assert!(!targets.allows_opponent(Some(opponent)));
        assert_eq!(
            targets.extended_range(false),
            Some(SpellTargets::CreatureWithin { feet: 240 })
        );
    }

    #[test]
    fn visible_creature_target_checks_visibility_and_range_without_kind_filter() {
        let targets = SpellTargets::VisibleCreatureWithin { feet: 5 };
        assert!(targets.requires_visible_opponent());

        for kind in [
            DuelCreatureKind::Living,
            DuelCreatureKind::Beast,
            DuelCreatureKind::Undead,
            DuelCreatureKind::Construct,
        ] {
            assert!(targets.allows_opponent(Some(DuelOpponent {
                kind,
                distance_feet: 5,
                visible: true,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size: None,
                on_ground: None,
                wearing_shoes: None,
            })));
        }

        assert!(!targets.allows_opponent(None));
        assert!(!targets.allows_opponent(Some(DuelOpponent {
            magical_resistance: false,
            size: None,
            on_ground: None,
            kind: DuelCreatureKind::Living,
            distance_feet: 5,
            visible: false,
            hostile: true,
            attracted_to_character: false,
            wearing_shoes: None,
        })));
        assert!(!targets.allows_opponent(Some(DuelOpponent {
            magical_resistance: false,
            size: None,
            on_ground: None,
            kind: DuelCreatureKind::Living,
            distance_feet: 6,
            visible: true,
            hostile: true,
            attracted_to_character: false,
            wearing_shoes: None,
        })));
        assert!(!SpellTargets::OpponentWithin { feet: 5 }.requires_visible_opponent());
    }

    #[test]
    fn visible_creature_range_can_increase_by_slot_above_the_spell_level() {
        let targets = SpellTargets::VisibleCreatureWithinRangeBySlot {
            base_feet: 60,
            base_slot_level: 0,
            feet_per_slot_above_base: 5,
        };
        let opponent = |distance_feet, visible| {
            Some(DuelOpponent {
                kind: DuelCreatureKind::Living,
                distance_feet,
                visible,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size: None,
                on_ground: None,
                wearing_shoes: None,
            })
        };

        assert!(targets.requires_visible_opponent());
        assert!(!targets.allows_player());
        assert!(targets.allows_opponent_at_level(opponent(60, true), 0));
        assert!(!targets.allows_opponent_at_level(opponent(61, true), 0));
        assert!(targets.allows_opponent_at_level(opponent(65, true), 1));
        assert!(!targets.allows_opponent_at_level(opponent(66, true), 1));
        assert!(!targets.allows_opponent_at_level(opponent(60, false), 0));
        assert!(targets.has_valid_range_upcast(0));
        assert!(!targets.has_valid_range_upcast(1));
        assert!(
            !SpellTargets::VisibleCreatureWithinRangeBySlot {
                base_feet: u16::MAX,
                base_slot_level: 0,
                feet_per_slot_above_base: u16::MAX,
            }
            .has_valid_range_upcast(0)
        );
    }

    #[test]
    fn self_only_spell_targets_the_caster_and_never_a_duel_opponent() {
        let targets = SpellTargets::SelfOnly;

        assert!(targets.allows_player());
        assert!(!targets.allows_opponent(None));
        assert!(!targets.allows_opponent(Some(DuelOpponent {
            kind: DuelCreatureKind::Living,
            distance_feet: 5,
            visible: true,
            hostile: true,
            attracted_to_character: false,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        })));
    }

    #[test]
    fn being_or_beast_targeting_enforces_range_kind_and_upcast_level() {
        let targets = SpellTargets::BeingOrBeastWithin {
            feet: 60,
            beasts_from_slot: 3,
        };
        let opponent = |kind, distance_feet| {
            Some(DuelOpponent {
                kind,
                distance_feet,
                visible: true,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size: None,
                on_ground: None,
                wearing_shoes: None,
            })
        };

        assert!(targets.allows_opponent_at_level(opponent(DuelCreatureKind::Living, 60), 1));
        assert!(!targets.allows_opponent_at_level(opponent(DuelCreatureKind::Beast, 60), 2));
        assert!(targets.allows_opponent_at_level(opponent(DuelCreatureKind::Beast, 60), 3));
        assert!(!targets.allows_opponent_at_level(opponent(DuelCreatureKind::Beast, 61), 3));
        assert!(!targets.allows_opponent_at_level(opponent(DuelCreatureKind::Undead, 30), 9));
        assert!(!targets.allows_opponent_at_level(opponent(DuelCreatureKind::Construct, 30), 9));
    }

    #[test]
    fn size_restricted_target_requires_known_grounded_visible_in_range_opponent() {
        let targets = SpellTargets::VisibleGroundedOpponentAtMostSizeWithin {
            feet: 60,
            maximum_size: CreatureSize::Large,
        };
        let opponent = |size, on_ground, visible, distance_feet| {
            Some(DuelOpponent {
                kind: DuelCreatureKind::Living,
                distance_feet,
                visible,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size,
                on_ground,
                wearing_shoes: None,
            })
        };

        for size in [
            CreatureSize::Tiny,
            CreatureSize::Small,
            CreatureSize::Medium,
            CreatureSize::Large,
        ] {
            assert!(targets.allows_opponent(opponent(Some(size), Some(true), true, 60)));
        }
        assert!(!targets.allows_opponent(opponent(Some(CreatureSize::Huge), Some(true), true, 60)));
        assert!(!targets.allows_opponent(opponent(None, Some(true), true, 60)));
        assert!(!targets.allows_opponent(opponent(Some(CreatureSize::Medium), None, true, 60)));
        assert!(!targets.allows_opponent(opponent(
            Some(CreatureSize::Medium),
            Some(false),
            true,
            60
        )));
        assert!(!targets.allows_opponent(opponent(
            Some(CreatureSize::Medium),
            Some(true),
            false,
            60
        )));
        assert!(!targets.allows_opponent(opponent(
            Some(CreatureSize::Medium),
            Some(true),
            true,
            61
        )));
    }

    #[test]
    fn slot_based_size_target_expands_one_category_per_slot_and_caps_at_gargantuan() {
        let targets = SpellTargets::VisibleCreatureWithinSizeBySlot {
            feet: 30,
            base_slot_level: 1,
            base_maximum_size: CreatureSize::Medium,
            size_increases_per_slot_above: 1,
        };
        let opponent = |size| {
            Some(DuelOpponent {
                kind: DuelCreatureKind::Living,
                distance_feet: 30,
                visible: true,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size,
                on_ground: None,
                wearing_shoes: None,
            })
        };

        for (slot_level, maximum_size) in [
            (1, CreatureSize::Medium),
            (2, CreatureSize::Large),
            (3, CreatureSize::Huge),
            (4, CreatureSize::Gargantuan),
            (9, CreatureSize::Gargantuan),
        ] {
            assert_eq!(
                targets.maximum_size_at_level(slot_level),
                Some(maximum_size)
            );
            assert!(targets.allows_opponent_at_level(opponent(Some(maximum_size)), slot_level));
        }
        assert!(!targets.allows_opponent_at_level(opponent(Some(CreatureSize::Large)), 1));
        assert!(!targets.allows_opponent_at_level(opponent(None), 9));
        assert!(targets.has_valid_size_upcast(1));
        assert!(!targets.has_valid_size_upcast(2));
    }

    #[test]
    fn shoe_targeting_requires_visible_in_range_authored_shoe_status() {
        let targets = SpellTargets::VisibleCreatureWearingShoesWithin { feet: 90 };
        let opponent = |visible, distance_feet, wearing_shoes| {
            Some(DuelOpponent {
                kind: DuelCreatureKind::Living,
                distance_feet,
                visible,
                hostile: true,
                attracted_to_character: false,
                magical_resistance: false,
                size: None,
                on_ground: None,
                wearing_shoes,
            })
        };

        assert!(targets.allows_opponent(opponent(true, 90, Some(true))));
        assert!(!targets.allows_opponent(opponent(true, 90, None)));
        assert!(!targets.allows_opponent(opponent(true, 90, Some(false))));
        assert!(!targets.allows_opponent(opponent(false, 90, Some(true))));
        assert!(!targets.allows_opponent(opponent(true, 91, Some(true))));
        assert!(!targets.allows_player());
    }

    #[test]
    fn save_margin_condition_is_valid_only_in_a_failed_save_branch() {
        let condition = |rounds| SpellEffect::ApplyCondition {
            condition: ContentId::new("test.condition.prone").unwrap(),
            rounds,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            damage_at_target_turn_end: None,
            target_duration_overrides: Vec::new(),
        };
        let margin_effect = |minimum_failure_by| SpellEffect::ApplyConditionOnSaveFailureBy {
            minimum_failure_by,
            effect: Box::new(condition(10)),
        };
        let spell = |on_success, on_failure| crate::SpellDefinition {
            id: ContentId::new("test.spell.margin").unwrap(),
            title: "Margin test".to_owned(),
            level: 1,
            school: "Jinxes".to_owned(),
            tags: Vec::new(),
            description: "test".to_owned(),
            ritual: false,
            casting: SpellCasting::default(),
            effects: vec![SpellEffect::SavingThrow {
                ability: ContentId::new("core.ability.dexterity").unwrap(),
                on_success,
                on_failure,
                half_damage_on_success: false,
                upcast: Vec::new(),
            }],
            cantrip_scaling: Vec::new(),
            upcast: Vec::new(),
        };

        assert!(spell(Vec::new(), vec![margin_effect(5)]).has_valid_effects());
        assert!(!spell(vec![margin_effect(5)], Vec::new()).has_valid_effects());
        assert!(!spell(Vec::new(), vec![margin_effect(0)]).has_valid_effects());
    }

    #[test]
    fn old_condition_payload_defaults_to_no_automatic_save_failures() {
        let condition: ConditionDefinition = ron::from_str(
            r#"(id: "test.condition.old", title: "Old", description: "Previously supported.", prevents_actions: true, attack_rolls_against: Some(Advantage), attack_rolls_by: None, armor_class_bonus: Some(5))"#,
        )
        .expect("older condition definitions should remain readable");

        assert!(!condition.prevents_hostile_actions);
        assert!(!condition.ends_when_harmed_by_player);
        assert!(condition.auto_fail_saves.is_empty());
        assert!(condition.disadvantage_on_saves.is_empty());
        assert!(condition.tags.is_empty());
        assert!(condition.saving_throw_advantage_against.is_empty());
        assert_eq!(condition.armor_class_modifier, Some(5));
        assert!(condition.saving_throw_modifiers.is_empty());
    }

    #[test]
    fn old_ability_healing_payload_defaults_new_rule_fields() {
        let effect: SpellEffect = ron::from_str(
            "CastingAbilityHealing(dice: [(count: 2, sides: 4)], extra_die_per_slot: Some(4))",
        )
        .expect("older spell effects omit the new rule fields");

        assert!(matches!(
            effect,
            SpellEffect::CastingAbilityHealing {
                dice,
                extra_die_per_slot: Some(4),
                ability_modifier_multiplier: 1,
                target_hp_at_most_percent: None,
            } if dice == [crate::DiceGroup { count: 2, sides: 4 }]
        ));
    }

    #[test]
    fn old_knockback_payload_defaults_to_no_upcast_distance() {
        let effect: SpellEffect =
            ron::from_str("Knockback(base_feet: 5, casting_modifier_multiplier: 5)")
                .expect("older knockback effects omit the upcast distance field");

        assert!(matches!(
            effect,
            SpellEffect::Knockback {
                base_feet: 5,
                casting_modifier_multiplier: 5,
                feet_per_spell_level_above_base: 0,
                allow_held_object_target: false,
                contest_strength_modifier: None,
            }
        ));
    }

    #[test]
    fn pull_effect_requires_positive_distance_and_safe_upcast_range() {
        let effect = SpellEffect::PullTogether {
            base_feet_per_actor: 10,
            feet_per_slot_above_base: 5,
            mode: crate::PullMode::BothOrAvailable,
        };
        assert!(super::valid_spell_effect(&effect, 0));
        assert!(!super::valid_spell_effect(
            &SpellEffect::PullTogether {
                base_feet_per_actor: 0,
                feet_per_slot_above_base: 5,
                mode: crate::PullMode::BothOrAvailable,
            },
            0
        ));
        assert!(!super::valid_spell_effect(
            &SpellEffect::PullTogether {
                base_feet_per_actor: u16::MAX,
                feet_per_slot_above_base: 1,
                mode: crate::PullMode::BothOrAvailable,
            },
            0
        ));
    }

    #[test]
    fn old_damage_and_condition_effects_default_new_spell_fields() {
        let damage: SpellEffect = ron::from_str(
            "Damage(dice: [(count: 1, sides: 6)], damage_type: \"test.damage.force\")",
        )
        .expect("older damage effects omit the magic-resistance multiplier");
        assert!(matches!(
            damage,
            SpellEffect::Damage {
                double_damage_to_magic_resistance: false,
                ..
            }
        ));

        let condition: SpellEffect =
            ron::from_str("ApplyCondition(condition: \"test.condition.blinded\", rounds: 10)")
                .expect("older condition effects omit their save-ending ability");
        assert!(matches!(
            condition,
            SpellEffect::ApplyCondition {
                ends_on_save: None,
                save_timing: crate::ConditionSaveTiming::EndOfTurn,
                target_duration_overrides,
                ..
            }
            if target_duration_overrides.is_empty()
        ));
    }

    #[test]
    fn condition_duration_overrides_must_be_positive_and_unique_per_creature_kind() {
        let mut effect = SpellEffect::ApplyCondition {
            condition: ContentId::new("test.condition.unconscious").unwrap(),
            rounds: 4_800,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            damage_at_target_turn_end: None,
            target_duration_overrides: vec![crate::SpellConditionDurationOverride {
                target_kind: DuelCreatureKind::Beast,
                rounds: 100,
            }],
        };

        assert!(super::valid_spell_effect(&effect, 2));
        let SpellEffect::ApplyCondition {
            target_duration_overrides,
            ..
        } = &mut effect
        else {
            unreachable!("the test builds a condition effect");
        };
        target_duration_overrides.push(crate::SpellConditionDurationOverride {
            target_kind: DuelCreatureKind::Beast,
            rounds: 600,
        });
        let _ = target_duration_overrides;
        assert!(!super::valid_spell_effect(&effect, 2));
        let SpellEffect::ApplyCondition {
            target_duration_overrides,
            ..
        } = &mut effect
        else {
            unreachable!("the test builds a condition effect");
        };
        target_duration_overrides.pop();
        target_duration_overrides[0].rounds = 0;
        let _ = target_duration_overrides;
        assert!(!super::valid_spell_effect(&effect, 2));
    }

    #[test]
    fn spell_save_disadvantage_kinds_require_a_save_and_unique_kinds() {
        let mut spell = crate::SpellDefinition {
            id: ContentId::new("test.spell.sunburst").unwrap(),
            title: "Sunburst".to_owned(),
            level: 8,
            school: "Evocation".to_owned(),
            tags: Vec::new(),
            description: "A creature makes a save.".to_owned(),
            ritual: false,
            casting: SpellCasting::default(),
            effects: vec![SpellEffect::SavingThrow {
                ability: ContentId::new("core.ability.constitution").unwrap(),
                on_success: Vec::new(),
                on_failure: vec![SpellEffect::Damage {
                    dice: vec![crate::DiceGroup { count: 1, sides: 6 }],
                    damage_type: ContentId::new("test.damage.radiant").unwrap(),
                    double_damage_to_magic_resistance: false,
                }],
                half_damage_on_success: false,
                upcast: Vec::new(),
            }],
            cantrip_scaling: Vec::new(),
            upcast: Vec::new(),
        };
        spell.casting.save_disadvantage_for_kinds =
            vec![DuelCreatureKind::Undead, DuelCreatureKind::Ooze];
        assert!(spell.has_valid_effects());
        spell
            .casting
            .save_disadvantage_for_kinds
            .push(DuelCreatureKind::Ooze);
        assert!(!spell.has_valid_effects());
        spell.casting.save_disadvantage_for_kinds.pop();
        spell.casting.save_disadvantage_for = Some(DuelCreatureKind::Undead);
        assert!(!spell.has_valid_effects());
        spell.casting.save_disadvantage_for = None;
        spell.effects.clear();
        assert!(!spell.has_valid_effects());
    }

    #[test]
    fn area_saves_allow_conditions_after_shared_failure_damage() {
        let damage = |kind: &str| SpellEffect::Damage {
            dice: vec![crate::DiceGroup { count: 2, sides: 6 }],
            damage_type: ContentId::new(kind).unwrap(),
            double_damage_to_magic_resistance: false,
        };
        let condition = |rounds| SpellEffect::ApplyCondition {
            condition: ContentId::new("test.condition.blinded").unwrap(),
            rounds,
            ends_on_save: Some(ContentId::new("test.ability.constitution").unwrap()),
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            damage_at_target_turn_end: None,
            target_duration_overrides: Vec::new(),
        };
        let area = |failure| SpellEffect::Area {
            radius_feet: 60,
            radius_feet_per_slot_above: 0,
            push_non_center_on_failure_feet: None,
            effects: vec![SpellEffect::SavingThrow {
                ability: ContentId::new("test.ability.constitution").unwrap(),
                on_success: vec![damage("test.damage.radiant")],
                on_failure: failure,
                half_damage_on_success: true,
                upcast: Vec::new(),
            }],
        };
        assert!(super::valid_spell_effect(
            &area(vec![damage("test.damage.radiant"), condition(10)]),
            8
        ));
        for failure in [
            vec![damage("test.damage.fire"), condition(10)],
            vec![damage("test.damage.radiant"), damage("test.damage.radiant")],
            vec![damage("test.damage.radiant"), condition(0)],
        ] {
            assert!(!super::valid_spell_effect(&area(failure), 8));
        }
        let success = vec![damage("test.damage.radiant"), damage("test.damage.cold")];
        let mut failure = success.clone();
        failure.push(condition(10));
        assert!(super::area_save_shares_damage(&success, &failure));
        failure.swap(0, 1);
        assert!(!super::area_save_shares_damage(&success, &failure));
    }

    #[test]
    fn old_saving_throw_payload_defaults_upcast_steps() {
        let effect: SpellEffect = ron::from_str(
            "SavingThrow(ability: \"test.ability.strength\", on_success: [Damage(dice: [(count: 5, sides: 8)], damage_type: \"test.damage.bludgeoning\")], on_failure: [Damage(dice: [(count: 5, sides: 8)], damage_type: \"test.damage.bludgeoning\")], half_damage_on_success: true)",
        )
        .expect("older save effects omit the new upcast field");

        assert!(matches!(
            effect,
            SpellEffect::SavingThrow {
                half_damage_on_success: true,
                upcast,
                ..
            } if upcast.is_empty()
        ));
    }

    #[test]
    fn old_dispel_spell_payload_defaults_optional_school_and_success_feature() {
        let effect: SpellEffect =
            ron::from_str("DispelSpell(automatic_spell_level: 2, excludes_transfiguration: true)")
                .expect("older dispel effects omit the optional feature reference");

        assert!(matches!(
            effect,
            SpellEffect::DispelSpell {
                automatic_spell_level: 2,
                excludes_transfiguration: true,
                required_school: None,
                automatic_success_feature: None,
            }
        ));
    }

    #[test]
    fn capto_protection_requires_a_positive_duel_duration() {
        assert!(super::valid_spell_effect(
            &SpellEffect::ProtectHeldObjectAgainstDisarm { rounds: 100 },
            0
        ));
        assert!(!super::valid_spell_effect(
            &SpellEffect::ProtectHeldObjectAgainstDisarm { rounds: 0 },
            0
        ));
    }

    #[test]
    fn classic_exhaustion_penalties_accumulate_at_their_thresholds() {
        let rules = ExhaustionRules {
            maximum_level: 6,
            death_level: 6,
            long_rest_recovery_levels: 1,
            long_rest_requires_food_and_drink: true,
            penalties: vec![
                ExhaustionPenalty {
                    minimum_level: 1,
                    effect: ExhaustionPenaltyEffect::DisadvantageOnAbilityChecks,
                },
                ExhaustionPenalty {
                    minimum_level: 2,
                    effect: ExhaustionPenaltyEffect::HalveSpeed,
                },
                ExhaustionPenalty {
                    minimum_level: 3,
                    effect: ExhaustionPenaltyEffect::DisadvantageOnAttacksAndSaves,
                },
                ExhaustionPenalty {
                    minimum_level: 4,
                    effect: ExhaustionPenaltyEffect::HalveMaximumHitPoints,
                },
                ExhaustionPenalty {
                    minimum_level: 5,
                    effect: ExhaustionPenaltyEffect::SpeedZero,
                },
            ],
        };

        let level_one = rules.effects_at_level(1);
        assert!(level_one.ability_check_disadvantage);
        assert!(!level_one.speed_halved);
        assert!(!level_one.attack_and_save_disadvantage);

        let level_two = rules.effects_at_level(2);
        assert!(level_two.speed_halved);
        assert!(!level_two.speed_zero);
        assert!(!level_two.attack_and_save_disadvantage);

        let level_three = rules.effects_at_level(3);
        assert!(level_three.ability_check_disadvantage);
        assert!(level_three.speed_halved);
        assert!(level_three.attack_and_save_disadvantage);
        assert!(!level_three.maximum_hit_points_halved);
        assert!(!level_three.dead);

        let level_four = rules.effects_at_level(4);
        assert!(level_four.maximum_hit_points_halved);
        assert!(!level_four.speed_zero);
        assert_eq!(rules.maximum_hit_points_at_level(3, 123), 123);
        assert_eq!(rules.maximum_hit_points_at_level(4, 123), 61);

        let level_five = rules.effects_at_level(5);
        assert!(level_five.maximum_hit_points_halved);
        assert!(level_five.speed_zero);
        assert!(!level_five.dead);
        assert!(rules.effects_at_level(6).dead);
    }

    #[test]
    fn revised_exhaustion_penalties_scale_with_each_level() {
        let rules = ExhaustionRules {
            maximum_level: 6,
            death_level: 6,
            long_rest_recovery_levels: 1,
            long_rest_requires_food_and_drink: false,
            penalties: vec![
                ExhaustionPenalty {
                    minimum_level: 1,
                    effect: ExhaustionPenaltyEffect::D20TestPenaltyPerLevel { points: 2 },
                },
                ExhaustionPenalty {
                    minimum_level: 1,
                    effect: ExhaustionPenaltyEffect::SpeedReductionPerLevel { feet: 5 },
                },
            ],
        };

        let level_three = rules.effects_at_level(3);
        assert_eq!(level_three.d20_test_penalty, 6);
        assert_eq!(level_three.speed_reduction_feet, 15);
        assert!(rules.effects_at_level(6).dead);
    }
}
