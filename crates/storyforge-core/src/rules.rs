use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{CharacterAggregate, ContentId, DiceGroup, RollMode, SpellPreparation};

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
    /// Effects of drinking a single unique dose, keyed by its actual quality.
    #[serde(default)]
    pub use_effects: BTreeMap<crate::ItemQuality, ItemUseEffect>,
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
    pub healing: Vec<DiceGroup>,
    /// Flat modifier added to the healing roll.
    #[serde(default)]
    pub modifier: i16,
    /// Optional condition visible until Storyforge enters another scene.
    #[serde(default)]
    pub scene_status: Option<SceneStatus>,
}

impl ItemUseEffect {
    /// Checks that the roll can be evaluated safely and always heals at least 1 HP.
    #[must_use]
    pub fn is_valid(&self) -> bool {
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
    /// Grant a selected spell its own recoverable, slot-free cast use.
    ///
    /// The referenced resource must be defined in the ruleset. The cast level
    /// controls the spell's scaling while the resource is available.
    GrantFreeSpellCast {
        /// Resource that tracks uses of this spell's free cast.
        resource: ContentId,
        /// Slot level used when resolving the spell without spending a slot.
        cast_level: u8,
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
    /// Action timing and optional target restrictions.
    #[serde(default)]
    pub casting: SpellCasting,
    /// Declarative effects applied by the spell at its base level.
    #[serde(default)]
    pub effects: Vec<SpellEffect>,
    /// Additional effects gained by a cantrip at a character-level threshold.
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
        if self.casting != SpellCasting::default()
            && !self.effects.iter().any(SpellEffect::requires_target)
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
        SpellEffect::RangedSpellAttack {
            on_hit,
            on_hit_cantrip_scaling,
            on_hit_upcast,
            additional_attacks_upcast,
        } => {
            !on_hit.is_empty()
                && on_hit.iter().all(|effect| {
                    !matches!(
                        effect,
                        SpellEffect::RangedSpellAttack { .. } | SpellEffect::SavingThrow { .. }
                    ) && valid_spell_effect(effect, spell_level)
                })
                && valid_on_hit_cantrip_scaling(on_hit_cantrip_scaling, spell_level)
                && valid_upcast_steps(on_hit_upcast, spell_level, true)
                && valid_attack_upcast_steps(additional_attacks_upcast, spell_level)
        }
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            half_damage_on_success,
            upcast,
            ..
        } => {
            (!on_success.is_empty() || !on_failure.is_empty())
                && (!half_damage_on_success
                    || on_success.iter().any(|effect| {
                        matches!(
                            effect,
                            SpellEffect::Damage { .. } | SpellEffect::CastingAbilityDamage { .. }
                        )
                    }))
                && on_success.iter().chain(on_failure).all(|effect| {
                    !matches!(
                        effect,
                        SpellEffect::RangedSpellAttack { .. } | SpellEffect::SavingThrow { .. }
                    ) && valid_spell_effect(effect, spell_level)
                })
                && valid_save_upcast_steps(upcast, spell_level)
        }
        SpellEffect::ApplyCondition { rounds, .. } => *rounds > 0,
        SpellEffect::Knockback {
            base_feet,
            casting_modifier_multiplier,
        } => *base_feet > 0 || *casting_modifier_multiplier > 0,
        SpellEffect::RestoreResource { amount, .. } => *amount > 0,
        SpellEffect::SceneFlag { key, .. } => !key.trim().is_empty(),
        SpellEffect::RemoveCondition { .. } => true,
        SpellEffect::RemoveOneCondition { conditions } => {
            !conditions.is_empty()
                && conditions
                    .iter()
                    .enumerate()
                    .all(|(index, condition)| !conditions[..index].contains(condition))
        }
    }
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
                    SpellEffect::RangedSpellAttack { .. } | SpellEffect::SavingThrow { .. }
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
                !matches!(effect, SpellEffect::RangedSpellAttack { .. })
                    && valid_spell_effect(effect, spell_level)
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
                (!on_hit || !matches!(effect, SpellEffect::RangedSpellAttack { .. }))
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

/// Cast timing and targeting policy for a spell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellCasting {
    /// Action cost during a duel.
    #[serde(default)]
    pub time: SpellCastingTime,
    /// Additional restrictions for an actor target.
    #[serde(default)]
    pub targets: SpellTargets,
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

/// Additional conditions a spell's target must meet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpellTargets {
    /// Use the actors normally available to targeted spells.
    #[default]
    AnyActor,
    /// Require a visible creature in range, excluding undead and constructs.
    VisibleLivingWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require a visible creature in range without restricting creature kind.
    VisibleCreatureWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
    },
    /// Require the selected target to be the duel opponent within range.
    OpponentWithin {
        /// Maximum distance from the caster in feet.
        feet: u16,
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
            Self::VisibleLivingWithin { feet } => opponent.is_some_and(|opponent| {
                opponent.visible
                    && opponent.distance_feet <= feet
                    && matches!(
                        opponent.kind,
                        crate::DuelCreatureKind::Living | crate::DuelCreatureKind::Beast
                    )
            }),
            Self::VisibleCreatureWithin { feet } => {
                opponent.is_some_and(|opponent| opponent.visible && opponent.distance_feet <= feet)
            }
            Self::OpponentWithin { feet } => {
                opponent.is_some_and(|opponent| opponent.distance_feet <= feet)
            }
            Self::BeingOrBeastWithin {
                feet,
                beasts_from_slot,
            } => opponent.is_some_and(|opponent| {
                opponent.distance_feet <= feet
                    && match opponent.kind {
                        crate::DuelCreatureKind::Living => true,
                        crate::DuelCreatureKind::Beast => effective_spell_level >= beasts_from_slot,
                        crate::DuelCreatureKind::Undead | crate::DuelCreatureKind::Construct => {
                            false
                        }
                    }
            }),
        }
    }

    /// Whether this spell's targeting policy allows the player as target.
    #[must_use]
    pub const fn allows_player(self) -> bool {
        !matches!(
            self,
            Self::OpponentWithin { .. } | Self::BeingOrBeastWithin { .. }
        )
    }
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
    /// down. Save effects cannot be nested inside attacks or other saves.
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
    /// Restore hit points to the selected target.
    Healing {
        /// Dice rolled for the healing.
        dice: Vec<DiceGroup>,
    },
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
        /// Ability save made at the target's turn end to end this condition.
        #[serde(default)]
        ends_on_save: Option<ContentId>,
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
    },
    /// Increase the separation between the characters in a one-opponent duel.
    Knockback {
        /// Base distance pushed away from the caster.
        base_feet: u16,
        /// Additional feet per point of the caster's spellcasting modifier.
        casting_modifier_multiplier: u8,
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
}

impl SpellEffect {
    /// Whether resolving this effect needs a selected actor.
    #[must_use]
    pub const fn requires_target(&self) -> bool {
        !matches!(self, Self::SceneFlag { .. })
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

/// Class-specific runtime spellcasting policy loaded with a ruleset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassMagicProfile {
    /// Class that uses this policy.
    pub class_id: ContentId,
    /// Highest spell level supported by this class profile.
    pub maximum_spell_level: u8,
    /// Whether the class uses known spells or prepares known spells.
    pub preparation: SpellPreparation,
    /// Whether the class's level-up exchanges may include cantrips.
    #[serde(default)]
    pub allow_cantrip_replacements: bool,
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

impl ClassMagicProfile {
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Named values used by formulas and generic character sheets.
    #[serde(default)]
    pub derived: Vec<DerivedDefinition>,
    /// Multiclassable class definitions.
    #[serde(default)]
    pub classes: Vec<ClassDefinition>,
    /// Runtime spellcasting profiles keyed by class.
    #[serde(default)]
    pub magic_profiles: Vec<ClassMagicProfile>,
    /// Optional XP requirements and rewards available to campaign choices.
    #[serde(default)]
    pub experience: ExperienceRules,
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

    /// Returns a selected spell's available slot-free cast resource and level.
    ///
    /// The option must be selected, its spell must be known, and the resource
    /// granted by its typed effect must have an available use.
    #[must_use]
    pub fn available_free_spell_cast(
        &self,
        character: &CharacterAggregate,
        spell_id: &ContentId,
    ) -> Option<(ContentId, u8)> {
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
    use crate::{DuelCreatureKind, DuelOpponent};

    use super::{ConditionDefinition, SpellEffect, SpellTargets};

    #[test]
    fn visible_creature_target_checks_visibility_and_range_without_kind_filter() {
        let targets = SpellTargets::VisibleCreatureWithin { feet: 5 };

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
                magical_resistance: false,
            })));
        }

        assert!(!targets.allows_opponent(None));
        assert!(!targets.allows_opponent(Some(DuelOpponent {
            magical_resistance: false,
            kind: DuelCreatureKind::Living,
            distance_feet: 5,
            visible: false,
        })));
        assert!(!targets.allows_opponent(Some(DuelOpponent {
            magical_resistance: false,
            kind: DuelCreatureKind::Living,
            distance_feet: 6,
            visible: true,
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
                magical_resistance: false,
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
    fn old_condition_payload_defaults_to_no_automatic_save_failures() {
        let condition: ConditionDefinition = ron::from_str(
            r#"(id: "test.condition.old", title: "Old", description: "Previously supported.", prevents_actions: true, attack_rolls_against: Some(Advantage), attack_rolls_by: None)"#,
        )
        .expect("older condition definitions should remain readable");

        assert!(condition.auto_fail_saves.is_empty());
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
                ..
            }
        ));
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
}
