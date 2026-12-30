//! Declarative feature effects and option descriptions.

use super::{
    Ability, AbilityCheckTag, ConditionTag, ContentId, Deserialize, DiceGroup, ProficiencyDomain,
    RuleFormula, RulePredicate, Serialize, SpellTag,
};
use crate::Money;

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
    /// Allow the character to protect a nearby ally with a shield as a reaction.
    ProtectionReaction,
    /// Permit one reroll of each low weapon damage die for a tagged equipped weapon.
    RerollLowWeaponDamageDiceWhileEquipped {
        /// Tag identifying weapons wielded in the qualifying manner.
        item_tag: ContentId,
        /// Highest die face eligible for a reroll.
        maximum: u8,
    },
    /// Treat low damage dice as at least this value with a two-handed melee weapon.
    MinimumWeaponDamageDieWhileEquipped {
        /// Tag identifying the qualifying melee weapon.
        item_tag: ContentId,
        /// Minimum face used for each weapon damage die.
        minimum: u8,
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
    /// to timed conditions through [`crate::ConditionDamageResistance`].
    ResistDamageType {
        /// Damage type that this character resists.
        damage_type: ContentId,
    },
    /// Double damage of one type dealt to this character.
    ///
    /// The passive is read from active character features and combines with
    /// resistance of the same type to produce normal damage. Rulesets can
    /// attach the same typed vulnerability to timed conditions through
    /// [`crate::ConditionDamageVulnerability`].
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
    /// Add 1d10 to a failed ability check and spend Second Wind on success.
    TacticalMind {
        /// Class that grants this feature.
        class: ContentId,
        /// Resource spent only when the check succeeds after the added die.
        resource: ContentId,
    },
    /// Grant extra movement when the character uses the class's healing feature.
    TacticalShift {
        /// Class whose movement feature is active.
        class: ContentId,
        /// Bonus-action healing resource that activates the movement.
        resource: ContentId,
    },
    /// Grant the Fighter's once-per-turn extra action, excluding the Magic action.
    ActionSurge {
        /// Class that grants this feature.
        class: ContentId,
        /// Rest-recovered resource spent on activation.
        resource: ContentId,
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
    /// Add currency to the character's campaign wallet when creation is
    /// confirmed. The campaign determines the smallest currency unit.
    GrantStartingMoney(Money),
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
