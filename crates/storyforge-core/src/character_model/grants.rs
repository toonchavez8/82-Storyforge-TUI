//! Apply selectable options and their transactional feature grants.

use super::formulas::evaluate_formula;
use super::{CharacterAggregate, CharacterResource};
use crate::{
    AtomicEffect, BonusSpellSourceKind, CharacterError, CharacterOptionDefinition, ContentId,
    RuleValue, RulesetCatalog,
};

/// Returns the automatic spell grants currently unlocked by this character.
///
/// A zero slot-level grant represents a cantrip and is active for any character
/// who selected its source. Leveled spells require at least one slot of the
/// listed level. Returned pairs contain the grant source and spell ID.
#[must_use]
pub fn eligible_bonus_spells(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
) -> Vec<(ContentId, ContentId)> {
    catalog
        .bonus_spell_grants
        .iter()
        .filter(|grant| match grant.source_kind {
            BonusSpellSourceKind::Selection => character
                .selections
                .values()
                .any(|selected| selected.contains(&grant.source)),
            BonusSpellSourceKind::Feature => character.features.contains(&grant.source),
        })
        .filter(|grant| {
            grant.slot_level.is_none_or(|slot_level| {
                slot_level == 0
                    || character
                        .spellcasting
                        .slots
                        .get(&slot_level)
                        .is_some_and(|slot| slot.maximum > 0)
            })
        })
        .flat_map(|grant| {
            grant
                .spells
                .iter()
                .cloned()
                .map(|spell| (grant.source.clone(), spell))
        })
        .collect()
}

/// Applies one selectable option and all transitively granted features.
///
/// The operation is transactional: the aggregate is only changed after all
/// prerequisites, references, effects, and feature cycles have succeeded.
///
/// # Errors
///
/// Returns a [`CharacterError`] when content is missing, a prerequisite fails,
/// or a declarative feature graph contains a cycle.
pub fn apply_option(
    character: &mut CharacterAggregate,
    option: &CharacterOptionDefinition,
    catalog: &RulesetCatalog,
) -> Result<(), CharacterError> {
    if !option
        .prerequisites
        .iter()
        .all(|predicate| character.satisfies(predicate))
    {
        return Err(CharacterError::EffectPrerequisites(option.id.clone()));
    }

    let mut candidate = character.clone();
    let selected = candidate
        .selections
        .entry(option.category.clone())
        .or_default();
    if !selected.contains(&option.id) {
        selected.push(option.id.clone());
    }
    for (key, value) in &option.values {
        candidate
            .extensions
            .insert(format!("option.{}.{}", option.id, key), value.clone());
    }

    let mut active_features = Vec::new();
    apply_effects(
        &mut candidate,
        &option.id,
        &option.effects,
        catalog,
        &mut active_features,
    )?;
    for feature in &option.features {
        apply_feature(&mut candidate, feature, catalog, &mut active_features)?;
    }
    crate::physical::character_size(&candidate, catalog)?;
    candidate
        .provenance
        .entry(option.id.as_str().to_owned())
        .or_default()
        .push(option.id.clone());
    *character = candidate;
    Ok(())
}

/// Applies a learned feature transactionally using the active ruleset.
pub(crate) fn apply_trained_feature(
    character: &mut CharacterAggregate,
    feature: &ContentId,
    catalog: &RulesetCatalog,
) -> Result<(), CharacterError> {
    let mut candidate = character.clone();
    apply_feature(&mut candidate, feature, catalog, &mut Vec::new())?;
    crate::physical::character_size(&candidate, catalog)?;
    *character = candidate;
    Ok(())
}

/// Applies a class's multiclass grants to a candidate character.
pub(crate) fn apply_multiclass_grants(
    character: &mut CharacterAggregate,
    source: &ContentId,
    effects: &[AtomicEffect],
    features: &[ContentId],
    catalog: &RulesetCatalog,
) -> Result<(), CharacterError> {
    let mut candidate = character.clone();
    let mut active_features = Vec::new();
    apply_effects(
        &mut candidate,
        source,
        effects,
        catalog,
        &mut active_features,
    )?;
    for feature in features {
        apply_feature(&mut candidate, feature, catalog, &mut active_features)?;
        candidate
            .provenance
            .entry(feature.as_str().to_owned())
            .or_default()
            .push(source.clone());
    }
    if let Some(crate::RuleValue::Id(ability)) = candidate.extensions.get("core.casting_ability") {
        candidate.spellcasting.casting_ability = Some(ability.clone());
    }
    crate::physical::character_size(&candidate, catalog)?;
    *character = candidate;
    Ok(())
}

fn apply_feature(
    character: &mut CharacterAggregate,
    feature_id: &ContentId,
    catalog: &RulesetCatalog,
    active_features: &mut Vec<ContentId>,
) -> Result<(), CharacterError> {
    if active_features.contains(feature_id) {
        let start = active_features
            .iter()
            .position(|id| id == feature_id)
            .unwrap_or(0);
        let mut cycle = active_features[start..].to_vec();
        cycle.push(feature_id.clone());
        return Err(CharacterError::FeatureCycle(cycle));
    }
    let feature = catalog
        .features
        .iter()
        .find(|candidate| &candidate.id == feature_id)
        .ok_or_else(|| CharacterError::MissingRuleReference(feature_id.clone()))?;
    if !feature
        .prerequisites
        .iter()
        .all(|predicate| character.satisfies(predicate))
    {
        return Err(CharacterError::EffectPrerequisites(feature_id.clone()));
    }
    if character.features.contains(feature_id) {
        return Ok(());
    }
    active_features.push(feature_id.clone());
    apply_effects(
        character,
        feature_id,
        &feature.effects,
        catalog,
        active_features,
    )?;
    character.features.insert(feature_id.clone());
    character
        .provenance
        .entry(feature_id.as_str().to_owned())
        .or_default()
        .push(feature_id.clone());
    active_features.pop();
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "the exhaustive typed-effect match keeps character mutations auditable"
)]
fn apply_effects(
    character: &mut CharacterAggregate,
    source: &ContentId,
    effects: &[AtomicEffect],
    catalog: &RulesetCatalog,
    active_features: &mut Vec<ContentId>,
) -> Result<(), CharacterError> {
    for effect in effects {
        match effect {
            AtomicEffect::AdjustAbility {
                ability,
                amount,
                maximum,
            } => {
                let score = character.abilities.entry(ability.clone()).or_default();
                *score = score
                    .checked_add(*amount)
                    .ok_or(CharacterError::FormulaOverflow)?;
                if let Some(maximum) = maximum {
                    *score = (*score).min(*maximum);
                }
            }
            AtomicEffect::GrantProficiency { domain, id } => {
                character
                    .proficiencies
                    .entry(*domain)
                    .or_default()
                    .insert(id.clone());
            }
            AtomicEffect::GrantFeature(feature) => {
                apply_feature(character, feature, catalog, active_features)?;
            }
            AtomicEffect::RerollLowHitDice
            | AtomicEffect::MinimumHitDieHealing { .. }
            | AtomicEffect::ArmorClassBonusWhileEquipped { .. }
            | AtomicEffect::WeaponDamageBonusWhileEquipped { .. }
            | AtomicEffect::WeaponDamageBonusWhileSoleWeaponEquipped { .. }
            | AtomicEffect::OffhandWeaponAbilityModifier
            | AtomicEffect::WeaponAttackBonusWhileEquipped { .. }
            | AtomicEffect::RerollLowWeaponDamageDiceWhileEquipped { .. }
            | AtomicEffect::MinimumWeaponDamageDieWhileEquipped { .. }
            | AtomicEffect::ProtectionReaction
            | AtomicEffect::SetCreatureSize(_)
            | AtomicEffect::SetStandingMovementCost(_)
            | AtomicEffect::IgnoreClimbingMovementCost
            | AtomicEffect::MoveThroughLargerCreatures
            | AtomicEffect::LunarRecovery { .. }
            | AtomicEffect::LunarTransformation { .. }
            | AtomicEffect::KnowNorthAndDaylight
            | AtomicEffect::GrantWrittenCiphers { .. }
            | AtomicEffect::RecallSeenScenes { .. }
            | AtomicEffect::IncreaseCarryingSize(_)
            | AtomicEffect::GrantMetamorphMagic
            | AtomicEffect::GrantMetamagicOption(_)
            | AtomicEffect::AllowLeveledActionSpellAfterQuickened
            | AtomicEffect::ResistOneConditionOncePerLongRest { .. }
            | AtomicEffect::CharmHumanoid { .. }
            | AtomicEffect::CalmBeast { .. }
            | AtomicEffect::StudyCreatureTracks
            | AtomicEffect::SenseHuntedCreature { .. }
            | AtomicEffect::SenseMagic { .. }
            | AtomicEffect::Darkvision { .. }
            | AtomicEffect::DisadvantageInDirectSunlight
            | AtomicEffect::RequireResidenceInvitation
            | AtomicEffect::FreezeAge
            | AtomicEffect::AgeAtOneTenthRate
            | AtomicEffect::SubstanceAversion { .. }
            | AtomicEffect::DamageAtTurnStartInDirectSunlight { .. }
            | AtomicEffect::ReplaceRestProvisions { .. }
            | AtomicEffect::GrantSaveAdvantageAgainst(_)
            | AtomicEffect::GrantSaveAdvantageAgainstExcept { .. }
            | AtomicEffect::GrantMagicSavingThrowAdvantage { .. }
            | AtomicEffect::GrantSaveAdvantageAgainstSpellTag(_)
            | AtomicEffect::GrantConcentrationSaveAdvantage
            | AtomicEffect::FloorProficientAbilityCheckD20 { .. }
            | AtomicEffect::GrantAbilityCheckAdvantage { .. }
            | AtomicEffect::AddProficiencyBonusToAbilityCheck { .. }
            | AtomicEffect::GrantSkillCheckAdvantage { .. }
            | AtomicEffect::AddPassiveSkillBonus { .. }
            | AtomicEffect::IgnoreFastTravelPassivePenalty
            | AtomicEffect::IgnoreDifficultTerrainWhileTraveling
            | AtomicEffect::ProtectRestingGroupWhileWatching
            | AtomicEffect::PreventSurpriseWhileConscious
            | AtomicEffect::SenseIntelligentAttitudes
            | AtomicEffect::SenseHitPointsAfterObservation { .. }
            | AtomicEffect::GrantForesight { .. }
            | AtomicEffect::HeroicInspiration { .. }
            | AtomicEffect::GrantTrapSavingThrowAdvantage
            | AtomicEffect::ResistTrapDamage
            | AtomicEffect::AddAbilityModifierToProficientSkillCheck { .. }
            | AtomicEffect::BonusSpellHealing { .. }
            | AtomicEffect::BonusSpellDamageDice { .. }
            | AtomicEffect::ResistDamageType { .. }
            | AtomicEffect::VulnerableToDamageType { .. }
            | AtomicEffect::ImmuneToDamageType { .. }
            | AtomicEffect::DoubleCharmAreaSize
            | AtomicEffect::BonusHalfDexterityToSpellAttack
            | AtomicEffect::ReduceCoverForRangedSpellAttacks
            | AtomicEffect::BonusProficiencyToUnarmedStrikeDamage
            | AtomicEffect::UnarmedStrikeDamageDie(_)
            | AtomicEffect::GrantAttackAdvantageAgainstGrappled
            | AtomicEffect::IgnoreBroomstickFlightAttackDisadvantage
            | AtomicEffect::IgnoreArmorStrengthSpeedPenalty
            | AtomicEffect::AllowWandlessCasting { .. }
            | AtomicEffect::GrantBonusGrappleAfterUnarmedHit
            | AtomicEffect::GrantGrapplePin
            | AtomicEffect::GrantGrappleTakedown
            | AtomicEffect::GrantGrappleDisarm
            | AtomicEffect::AttackActionAttackCount { .. }
            | AtomicEffect::ClassHealing { .. }
            | AtomicEffect::TacticalMind { .. }
            | AtomicEffect::TacticalShift { .. }
            | AtomicEffect::ActionSurge { .. }
            | AtomicEffect::AllowHealingSpellsOnBeasts
            | AtomicEffect::IncreaseTaggedSpellLevel { .. }
            | AtomicEffect::ExtendHealingSpellRange
            | AtomicEffect::RitualCasting
            // Combat reads this passive directly from the active feature.
            | AtomicEffect::DeflectIncomingSpell { .. }
            | AtomicEffect::GrantAbilityChoice { .. }
            | AtomicEffect::LearnRecipe(_) => {}
            AtomicEffect::GrantResource { resource, maximum } => {
                let value = evaluate_formula(maximum, character, catalog)?;
                character.resources.insert(
                    resource.clone(),
                    CharacterResource {
                        current: value,
                        maximum: value,
                    },
                );
            }
            AtomicEffect::GrantFreeSpellCast {
                resource,
                cast_level,
                always_prepared,
            } => {
                apply_free_spell_cast_grant(character, resource, *cast_level, catalog)?;
                if *always_prepared {
                    if !character.spellcasting.known_spells.contains(source) {
                        return Err(CharacterError::MissingRuleReference(source.clone()));
                    }
                    if !character.spellcasting.prepared_spells.contains(source) {
                        character.spellcasting.prepared_spells.push(source.clone());
                    }
                }
            }
            AtomicEffect::GrantAtWillSpellCast {
                spell,
                always_prepared,
                ..
            } => {
                if !character.spellcasting.known_spells.contains(spell) {
                    return Err(CharacterError::MissingRuleReference(spell.clone()));
                }
                if *always_prepared && !character.spellcasting.prepared_spells.contains(spell) {
                    character.spellcasting.prepared_spells.push(spell.clone());
                }
            }
            AtomicEffect::GrantSpellSlots { level, maximum } => {
                let value = evaluate_formula(maximum, character, catalog)?;
                character.spellcasting.slots.insert(
                    *level,
                    CharacterResource {
                        current: value,
                        maximum: value,
                    },
                );
            }
            AtomicEffect::SetHitDie { sides } => {
                character.extensions.insert(
                    "core.hit_die".to_owned(),
                    RuleValue::Integer(i32::from(*sides)),
                );
            }
            AtomicEffect::SetCastingAbility(ability) => {
                character.extensions.insert(
                    "core.casting_ability".to_owned(),
                    RuleValue::Id(ability.clone()),
                );
            }
            AtomicEffect::AddModifier { target, value } => {
                character
                    .modifiers
                    .entry(target.clone())
                    .or_default()
                    .push(value.clone());
                character
                    .provenance
                    .entry(format!("modifier.{target}"))
                    .or_default()
                    .push(source.clone());
            }
            AtomicEffect::GrantChoice {
                category,
                minimum,
                maximum,
            } => {
                character.extensions.insert(
                    format!("choice.{category}.count"),
                    RuleValue::List(vec![
                        RuleValue::Integer(i32::from(*minimum)),
                        RuleValue::Integer(i32::from(*maximum)),
                    ]),
                );
            }
            AtomicEffect::LearnSpell(spell) => {
                if !character.spellcasting.known_spells.contains(spell) {
                    character.spellcasting.known_spells.push(spell.clone());
                }
            }
            AtomicEffect::GrantItem(item) => apply_item_grant(character, source, item, catalog)?,
            AtomicEffect::GrantStartingMoney(amount) => {
                character.starting_money = character
                    .starting_money
                    .checked_add(*amount)
                    .map_err(|_| CharacterError::StartingMoneyOverflow)?;
            }
        }
    }
    Ok(())
}

fn apply_free_spell_cast_grant(
    character: &mut CharacterAggregate,
    resource: &ContentId,
    cast_level: u8,
    catalog: &RulesetCatalog,
) -> Result<(), CharacterError> {
    if cast_level == 0 {
        return Err(CharacterError::MissingRuleReference(resource.clone()));
    }
    let definition = catalog
        .resources
        .iter()
        .find(|definition| definition.id == *resource)
        .ok_or_else(|| CharacterError::MissingRuleReference(resource.clone()))?;
    let maximum = evaluate_formula(&definition.maximum, character, catalog)?;
    character.resources.insert(
        resource.clone(),
        CharacterResource {
            current: maximum,
            maximum,
        },
    );
    Ok(())
}

fn apply_item_grant(
    character: &mut CharacterAggregate,
    source: &ContentId,
    item: &ContentId,
    catalog: &RulesetCatalog,
) -> Result<(), CharacterError> {
    if !catalog
        .items
        .iter()
        .any(|definition| &definition.id == item)
    {
        return Err(CharacterError::MissingRuleReference(item.clone()));
    }
    character.inventory.push(item.clone());
    character
        .provenance
        .entry(format!("inventory.{item}"))
        .or_default()
        .push(source.clone());
    Ok(())
}
