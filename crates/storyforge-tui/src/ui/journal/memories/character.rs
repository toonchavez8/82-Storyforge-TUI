//! Formats character progress and learned-content memories.

use super::super::{App, ObjectiveState, QuestState};
use storyforge_core::ContentId;

pub(super) fn quest_memory_entry(
    app: &App,
    memory: &storyforge_core::QuestMemory,
) -> Option<(u64, String)> {
    let quest = app
        .campaign
        .as_ref()?
        .quests
        .quests
        .iter()
        .find(|quest| quest.id == memory.quest)?;
    let text = match &memory.change {
        storyforge_core::QuestMemoryChange::Quest(state) => {
            let status = match state {
                QuestState::Hidden => return None,
                QuestState::Active => "Active",
                QuestState::Completed => "Completed",
                QuestState::Failed => "Failed",
                QuestState::Abandoned => "Abandoned",
            };
            format!(
                "Quest · {} [{status}] [{}]\n{}",
                quest.title,
                memory.learned_at.display(),
                quest.summary
            )
        }
        storyforge_core::QuestMemoryChange::Objective { id, state } => {
            let objective = quest
                .objectives
                .iter()
                .find(|objective| &objective.id == id)?;
            let status = match state {
                ObjectiveState::Locked => return None,
                ObjectiveState::Active => "Open",
                ObjectiveState::Completed => "Done",
                ObjectiveState::Failed => "Failed",
                ObjectiveState::Abandoned => "Abandoned",
            };
            format!(
                "{} · {status} [{}]\n{}",
                quest.title,
                memory.learned_at.display(),
                objective.text
            )
        }
    };
    Some((memory.learned_at.total_minutes, text))
}

pub(super) fn magic_item_memory_entry(
    app: &App,
    memory: &storyforge_core::MagicItemMemory,
) -> Option<(u64, String)> {
    let catalog = &app.campaign.as_ref()?.ruleset.catalog;
    let profile = catalog
        .magic_item_identifications
        .iter()
        .find(|profile| profile.item == memory.definition)?;
    let title = catalog
        .items
        .iter()
        .find(|item| item.id == memory.definition)?
        .title
        .as_str();
    let spell_title = |id: &ContentId| {
        catalog
            .spells
            .iter()
            .find(|spell| &spell.id == id)
            .map_or_else(|| id.to_string(), |spell| spell.title.clone())
    };
    let mut lines = vec![format!(
        "Identified {title} [{}]",
        memory.identified_at.display()
    )];
    lines.extend(profile.properties.iter().cloned());
    lines.push(format!("Usage: {}", profile.usage));
    if let Some(spell) = &profile.created_by {
        lines.push(format!("Created by: {}", spell_title(spell)));
    }
    if !profile.affecting_spells.is_empty() {
        lines.push(format!(
            "Affecting spells: {}",
            profile
                .affecting_spells
                .iter()
                .map(spell_title)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    Some((memory.identified_at.total_minutes, lines.join("\n")))
}

pub(super) fn testimony_memory_entry(
    app: &App,
    memory: storyforge_core::TestimonyMemory,
) -> (u64, String) {
    let entry = memory.entry;
    let title = app
        .engine
        .social_rules()
        .secrets
        .definition(&entry.secret)
        .map_or(entry.secret.as_str(), |secret| secret.title.as_str());
    let speaker = app
        .engine
        .relationship_rules()
        .actor(&entry.actor)
        .map_or(entry.actor.as_str(), |actor| actor.name.as_str());
    (
        memory.learned_at.total_minutes,
        format!(
            "{title} · {speaker} · {:?} [{}]\n{}",
            entry.confidence,
            memory.learned_at.display(),
            entry.testimony,
        ),
    )
}

pub(super) fn exam_memory_entry(
    app: &App,
    memory: &storyforge_core::ExamMemory,
) -> Option<(u64, String)> {
    let exam = app
        .engine
        .exam_definitions()
        .find(|exam| exam.id == memory.exam)?;
    let preparation = exam
        .preparations
        .iter()
        .find(|option| option.id == memory.preparation)?;
    let result = &memory.result;
    let assistance = result.assistance.as_ref().and_then(|id| {
        exam.assistance
            .iter()
            .find(|option| &option.id == id)
            .map(|option| option.title.as_str())
    });
    let outcome = if result.score.passed {
        "Passed"
    } else {
        "Failed"
    };
    let mut text = format!(
        "Exam result · {} [{}]\n{outcome} · Score {}/{} · Check {} vs DC {}\nPreparation: {}",
        exam.title,
        memory.learned_at.display(),
        result.score.total,
        exam.passing_score,
        result.check.total,
        result.check.dc,
        preparation.title,
    );
    if let Some(assistance) = assistance {
        text.push_str("\nAssistance: ");
        text.push_str(assistance);
    }
    Some((memory.learned_at.total_minutes, text))
}

pub(super) fn puzzle_hint_memory_entry(
    app: &App,
    memory: &storyforge_core::PuzzleHintMemory,
) -> Option<(u64, String)> {
    let campaign = app.campaign.as_ref()?;
    let puzzle = campaign
        .puzzles
        .puzzles
        .iter()
        .find(|puzzle| puzzle.id == memory.puzzle)?;
    let hint = puzzle.hints.iter().find(|hint| hint.id == memory.hint)?;
    Some((
        memory.learned_at.total_minutes,
        format!(
            "Revealed hint · {} · {} [{}]\n{}",
            puzzle.title,
            hint.title,
            memory.learned_at.display(),
            hint.text
        ),
    ))
}

pub(super) fn recipe_memory_entry(
    app: &App,
    memory: &storyforge_core::RecipeMemory,
) -> Option<(u64, String)> {
    let campaign = app.campaign.as_ref()?;
    let item_title = |id: &storyforge_core::ContentId| {
        campaign
            .ruleset
            .catalog
            .items
            .iter()
            .find(|item| item.id == *id)
            .map_or_else(|| id.to_string(), |item| item.title.clone())
    };
    let recipe = app.engine.recipe_definition(&memory.recipe)?;
    let output = recipe.standard.first().map_or_else(
        || recipe.id.to_string(),
        |item| item_title(&item.definition),
    );
    let ingredients = recipe
        .ingredients
        .iter()
        .map(|ingredient| format!("{} × {}", ingredient.quantity, item_title(&ingredient.item)))
        .collect::<Vec<_>>()
        .join(", ");
    Some((
        memory.learned_at.total_minutes,
        format!(
            "Learned recipe · {output} [{}]\nRequires {ingredients}",
            memory.learned_at.display()
        ),
    ))
}
