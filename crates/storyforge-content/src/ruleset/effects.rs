//! Validate atomic effects against the catalog that owns them.

use super::{
    Ability, AtomicEffect, BTreeSet, ConditionTag, ContentId, Diagnostic, Severity,
    missing_reference, validate_formula,
};

mod checks;
mod combat;
mod grants;
mod passives;
mod spells;
mod travel;

// Some effects refer to a resource granted by a sibling effect, so validators
// receive the original effect list alongside the catalog's reference sets.
struct EffectReferences<'a> {
    effects: &'a [AtomicEffect],
    abilities: &'a BTreeSet<&'a str>,
    categories: &'a BTreeSet<&'a str>,
    metamagic_options: &'a BTreeSet<&'a str>,
    features: &'a BTreeSet<&'a str>,
    resources: &'a BTreeSet<&'a str>,
    rest_recovery_resources: &'a BTreeSet<&'a str>,
    skills: &'a BTreeSet<&'a str>,
    spells: &'a BTreeSet<&'a str>,
    items: &'a BTreeSet<&'a str>,
    condition_definitions: &'a [storyforge_core::ConditionDefinition],
    conditions: &'a BTreeSet<&'a str>,
    derived: &'a BTreeSet<&'a str>,
    classes: &'a BTreeSet<&'a str>,
    magic_profiles: &'a BTreeSet<&'a str>,
    condition_tags: &'a BTreeSet<storyforge_core::ConditionTag>,
    allow_feature_passives: bool,
}

#[expect(
    clippy::too_many_arguments,
    reason = "the catalog validator supplies its typed reference sets explicitly"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the exhaustive routing table keeps each atomic effect assigned to one validator"
)]
pub(super) fn validate_effects(
    effects: &[AtomicEffect],
    abilities: &BTreeSet<&str>,
    categories: &BTreeSet<&str>,
    metamagic_options: &BTreeSet<&str>,
    features: &BTreeSet<&str>,
    resources: &BTreeSet<&str>,
    rest_recovery_resources: &BTreeSet<&str>,
    skills: &BTreeSet<&str>,
    spells: &BTreeSet<&str>,
    items: &BTreeSet<&str>,
    condition_definitions: &[storyforge_core::ConditionDefinition],
    conditions: &BTreeSet<&str>,
    derived: &BTreeSet<&str>,
    classes: &BTreeSet<&str>,
    magic_profiles: &BTreeSet<&str>,
    condition_tags: &BTreeSet<storyforge_core::ConditionTag>,
    allow_feature_passives: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let references = EffectReferences {
        effects,
        abilities,
        categories,
        metamagic_options,
        features,
        resources,
        rest_recovery_resources,
        skills,
        spells,
        items,
        condition_definitions,
        conditions,
        derived,
        classes,
        magic_profiles,
        condition_tags,
        allow_feature_passives,
    };
    for effect in effects {
        // Keep this match exhaustive so each new effect receives a validator.
        match effect {
            AtomicEffect::FreezeAge
            | AtomicEffect::AgeAtOneTenthRate
            | AtomicEffect::SubstanceAversion { .. }
            | AtomicEffect::RequireResidenceInvitation
            | AtomicEffect::DisadvantageInDirectSunlight
            | AtomicEffect::DamageAtTurnStartInDirectSunlight { .. }
            | AtomicEffect::ReplaceRestProvisions { .. }
            | AtomicEffect::Darkvision { .. }
            | AtomicEffect::SenseMagic { .. }
            | AtomicEffect::SenseHuntedCreature { .. }
            | AtomicEffect::StudyCreatureTracks
            | AtomicEffect::ArmorClassBonusWhileEquipped { .. }
            | AtomicEffect::IgnoreArmorStrengthSpeedPenalty
            | AtomicEffect::OffhandWeaponAbilityModifier
            | AtomicEffect::WeaponDamageBonusWhileEquipped { .. }
            | AtomicEffect::WeaponDamageBonusWhileSoleWeaponEquipped { .. }
            | AtomicEffect::WeaponAttackBonusWhileEquipped { .. }
            | AtomicEffect::RerollLowWeaponDamageDiceWhileEquipped { .. }
            | AtomicEffect::MinimumWeaponDamageDieWhileEquipped { .. }
            | AtomicEffect::ProtectionReaction
            | AtomicEffect::LunarTransformation { .. }
            | AtomicEffect::LunarRecovery { .. }
            | AtomicEffect::SetStandingMovementCost(..)
            | AtomicEffect::PreventSurpriseWhileConscious
            | AtomicEffect::SenseIntelligentAttitudes
            | AtomicEffect::SenseHitPointsAfterObservation { .. }
            | AtomicEffect::GrantForesight { .. } => {
                passives::validate(effect, &references, diagnostics);
            }
            AtomicEffect::AddPassiveSkillBonus { .. }
            | AtomicEffect::GrantTrapSavingThrowAdvantage
            | AtomicEffect::ResistTrapDamage
            | AtomicEffect::GrantSaveAdvantageAgainst(..)
            | AtomicEffect::GrantSaveAdvantageAgainstExcept { .. }
            | AtomicEffect::GrantSaveAdvantageAgainstSpellTag(..)
            | AtomicEffect::GrantMagicSavingThrowAdvantage { .. }
            | AtomicEffect::FloorProficientAbilityCheckD20 { .. }
            | AtomicEffect::GrantAbilityCheckAdvantage { .. }
            | AtomicEffect::AddProficiencyBonusToAbilityCheck { .. }
            | AtomicEffect::GrantSkillCheckAdvantage { .. }
            | AtomicEffect::AddAbilityModifierToProficientSkillCheck { .. }
            | AtomicEffect::GrantConcentrationSaveAdvantage => {
                checks::validate(effect, &references, diagnostics);
            }
            AtomicEffect::BonusSpellHealing { .. }
            | AtomicEffect::BonusSpellDamageDice { .. }
            | AtomicEffect::ResistDamageType { .. }
            | AtomicEffect::VulnerableToDamageType { .. }
            | AtomicEffect::ImmuneToDamageType { .. }
            | AtomicEffect::DoubleCharmAreaSize
            | AtomicEffect::BonusHalfDexterityToSpellAttack
            | AtomicEffect::ReduceCoverForRangedSpellAttacks
            | AtomicEffect::AllowWandlessCasting { .. }
            | AtomicEffect::IgnoreBroomstickFlightAttackDisadvantage
            | AtomicEffect::IncreaseTaggedSpellLevel { .. }
            | AtomicEffect::ExtendHealingSpellRange
            | AtomicEffect::AllowHealingSpellsOnBeasts
            | AtomicEffect::RitualCasting
            | AtomicEffect::DeflectIncomingSpell { .. } => {
                spells::validate(effect, &references, diagnostics);
            }
            AtomicEffect::BonusProficiencyToUnarmedStrikeDamage
            | AtomicEffect::UnarmedStrikeDamageDie(..)
            | AtomicEffect::GrantAttackAdvantageAgainstGrappled
            | AtomicEffect::GrantBonusGrappleAfterUnarmedHit
            | AtomicEffect::GrantGrapplePin
            | AtomicEffect::GrantGrappleTakedown
            | AtomicEffect::GrantGrappleDisarm
            | AtomicEffect::ClassHealing { .. }
            | AtomicEffect::TacticalMind { .. }
            | AtomicEffect::TacticalShift { .. }
            | AtomicEffect::ActionSurge { .. }
            | AtomicEffect::AttackActionAttackCount { .. }
            | AtomicEffect::RerollLowHitDice
            | AtomicEffect::MinimumHitDieHealing { .. }
            | AtomicEffect::ResistOneConditionOncePerLongRest { .. }
            | AtomicEffect::HeroicInspiration { .. }
            | AtomicEffect::CalmBeast { .. }
            | AtomicEffect::CharmHumanoid { .. } => {
                combat::validate(effect, &references, diagnostics);
            }
            AtomicEffect::GrantWrittenCiphers { .. }
            | AtomicEffect::RecallSeenScenes { .. }
            | AtomicEffect::KnowNorthAndDaylight
            | AtomicEffect::ProtectRestingGroupWhileWatching
            | AtomicEffect::IgnoreDifficultTerrainWhileTraveling
            | AtomicEffect::IgnoreFastTravelPassivePenalty => {
                travel::validate(effect, &references, diagnostics);
            }
            AtomicEffect::GrantAbilityChoice { .. }
            | AtomicEffect::SetCreatureSize(..)
            | AtomicEffect::IncreaseCarryingSize(..)
            | AtomicEffect::MoveThroughLargerCreatures
            | AtomicEffect::IgnoreClimbingMovementCost
            | AtomicEffect::AdjustAbility { .. }
            | AtomicEffect::SetCastingAbility(..)
            | AtomicEffect::GrantFeature(..)
            | AtomicEffect::GrantMetamagicOption(..)
            | AtomicEffect::GrantResource { .. }
            | AtomicEffect::GrantFreeSpellCast { .. }
            | AtomicEffect::GrantAtWillSpellCast { .. }
            | AtomicEffect::GrantSpellSlots { .. }
            | AtomicEffect::GrantChoice { .. }
            | AtomicEffect::GrantProficiency { .. }
            | AtomicEffect::LearnSpell(..)
            | AtomicEffect::GrantItem(..)
            | AtomicEffect::GrantStartingMoney(..)
            | AtomicEffect::AddModifier { .. }
            | AtomicEffect::SetHitDie { .. }
            | AtomicEffect::GrantMetamorphMagic
            | AtomicEffect::AllowLeveledActionSpellAfterQuickened
            | AtomicEffect::LearnRecipe(..) => {
                grants::validate(effect, &references, diagnostics);
            }
        }
    }
}

fn validate_save_advantage_effect(
    tag: storyforge_core::ConditionTag,
    condition_tags: &BTreeSet<storyforge_core::ConditionTag>,
    allow_feature_passives: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !condition_tags.contains(&tag) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.missing-condition-tag",
            message: format!(
                "save-advantage effect references condition tag `{tag:?}` with no matching condition"
            ),
            path: None,
        });
    }
    if !allow_feature_passives {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-passive-feature-effect",
            message: "save-advantage effects must be declared by an atomic feature".to_owned(),
            path: None,
        });
    }
}

fn validate_magic_save_advantage_effect(
    abilities: &[Ability],
    allow_feature_passives: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if abilities.is_empty() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.empty-magic-save-abilities",
            message: "magic-save advantage effects must name at least one ability".to_owned(),
            path: None,
        });
    }
    if abilities.iter().copied().collect::<BTreeSet<_>>().len() != abilities.len() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.duplicate-magic-save-ability",
            message: "magic-save advantage abilities must not be repeated".to_owned(),
            path: None,
        });
    }
    if !allow_feature_passives {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-passive-feature-effect",
            message: "magic-save advantage effects must be declared by an atomic feature"
                .to_owned(),
            path: None,
        });
    }
}

fn validate_free_spell_cast_effect(
    resource: &ContentId,
    cast_level: u8,
    resources: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !resources.contains(resource.as_str()) {
        missing_reference("free-spell-cast resource", resource, diagnostics);
    }
    if !(1..=9).contains(&cast_level) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-free-spell-cast-level",
            message: format!(
                "free spell cast for resource `{resource}` must use a slot level from one to nine"
            ),
            path: None,
        });
    }
}
