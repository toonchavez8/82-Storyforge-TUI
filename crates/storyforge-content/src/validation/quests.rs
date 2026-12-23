//! Checks quest definitions and their rewards.

use super::{BTreeSet, Diagnostic, LoadedCampaign, QuestCondition, SceneEffect, Severity};

use super::social::valid_cipher_effect;

pub(super) fn validate_quests(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let path = campaign.root.join("quests.ron");
    let recipe_ids = campaign
        .recipes
        .recipes
        .iter()
        .map(|recipe| recipe.id.as_str())
        .collect::<BTreeSet<_>>();
    let mut quest_ids = BTreeSet::new();
    for quest in &campaign.quests.quests {
        let mut report = |code, message: String| {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code,
                message: format!("quest `{}`: {message}", quest.id),
                path: Some(path.clone()),
            });
        };
        if !quest_ids.insert(quest.id.as_str()) {
            report("quest.duplicate-id", "ID appears more than once".to_owned());
        }
        if let Err(error) = quest.validate() {
            report("quest.invalid", error.to_string());
        }
        if quest.deadline_minute.is_some() && campaign.world.starting_location.is_none() {
            report(
                "quest.missing-clock",
                "timed quests require a world starting location".to_owned(),
            );
        }
        for condition in quest.conditions() {
            if let QuestCondition::SceneVisited { scene } = condition
                && !scene_ids.contains(scene.as_str())
            {
                report(
                    "quest.missing-scene",
                    format!("condition references unknown scene `{scene}`"),
                );
            }
        }
        for reward in &quest.rewards {
            match reward {
                SceneEffect::MagicalAging { .. }
                | SceneEffect::InteractWithSubstance { .. }
                | SceneEffect::InviteToResidence { .. }
                | SceneEffect::StudyCreatureTracks { .. }
                | SceneEffect::TrackHuntedCreature { .. }
                | SceneEffect::ObserveInLight { .. }
                | SceneEffect::InspectDrasticDisguise { .. }
                | SceneEffect::SenseMagic { .. }
                | SceneEffect::InspectMagic { .. }
                | SceneEffect::EndMagicSense => {
                    report(
                        "quest.invalid-effect",
                        "creature tracking and study must be scene choices".into(),
                    );
                }
                _ if !valid_cipher_effect(reward, &campaign.ruleset.catalog) => {
                    report(
                        "quest.invalid-cipher",
                        "reward has an invalid cipher effect".to_owned(),
                    );
                }
                SceneEffect::LearnRecipe { recipe } if !recipe_ids.contains(recipe.as_str()) => {
                    report(
                        "quest.missing-recipe",
                        format!("reward teaches unknown recipe `{recipe}`"),
                    );
                }
                SceneEffect::AwardExperience { reward }
                    if !campaign
                        .ruleset
                        .catalog
                        .experience
                        .awards
                        .contains_key(reward) =>
                {
                    report(
                        "quest.missing-experience-award",
                        format!("reward grants unknown XP award `{reward}`"),
                    );
                }
                _ => {}
            }
        }
    }
}
