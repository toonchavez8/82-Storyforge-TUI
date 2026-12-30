//! Renders the entries shown in the character's Memories journal tab.

mod character;
mod world;

use self::character::{
    exam_memory_entry, magic_item_memory_entry, puzzle_hint_memory_entry, quest_memory_entry,
    recipe_memory_entry, testimony_memory_entry,
};
use self::world::{
    class_memory_entry, companion_return_memory_entry, disguise_inspection_memory_entry,
    hunted_tracking_memory_entry, observation_memory_entry, residence_invitation_memory_entry,
    scene_check_memory_entry, scene_memory_entry, track_study_memory_entry, travel_memory_entry,
};
use super::{App, auras, reports};
use storyforge_core::RecentMemories;

pub(in crate::ui) fn memory_journal(app: &App) -> String {
    let Some(campaign) = &app.campaign else {
        return "No memories recorded.".to_owned();
    };
    let memories = storyforge_core::recent_memories(app.engine.state(), &campaign.ruleset.catalog);
    let mut entries = Vec::new();
    append_world_memories(&mut entries, app, &memories);
    entries.extend(
        memories
            .scenes
            .into_iter()
            .filter_map(|memory| scene_memory_entry(app, &memory)),
    );
    entries.extend(
        memories
            .observations
            .into_iter()
            .filter_map(|memory| observation_memory_entry(app, &memory)),
    );
    entries.extend(
        memories
            .auras
            .into_iter()
            .filter_map(|memory| auras::memory_entry(app, &memory)),
    );
    entries.extend(
        memories
            .reports
            .iter()
            .filter_map(|memory| reports::memory_entry(app, memory)),
    );
    entries.extend(memories.ciphers.into_iter().map(|memory| {
        (
            memory.learned_at.total_minutes,
            format!(
                "Read {} [{}]\n{}",
                memory.title,
                memory.learned_at.display(),
                memory.text
            ),
        )
    }));
    entries.extend(
        memories
            .testimonies
            .into_iter()
            .map(|memory| testimony_memory_entry(app, memory)),
    );
    entries.extend(
        memories
            .recipes
            .into_iter()
            .filter_map(|memory| recipe_memory_entry(app, &memory)),
    );
    entries.extend(
        memories
            .puzzle_hints
            .into_iter()
            .filter_map(|memory| puzzle_hint_memory_entry(app, &memory)),
    );
    entries.extend(
        memories
            .exams
            .into_iter()
            .filter_map(|memory| exam_memory_entry(app, &memory)),
    );
    entries.extend(
        memories
            .classes
            .into_iter()
            .filter_map(|memory| class_memory_entry(app, &memory)),
    );
    entries.extend(
        memories
            .quests
            .iter()
            .filter_map(|memory| quest_memory_entry(app, memory)),
    );
    entries.extend(memories.travel_events.iter().map(travel_memory_entry));
    entries.extend(
        memories
            .magic_items
            .into_iter()
            .filter_map(|memory| magic_item_memory_entry(app, &memory)),
    );
    entries.sort_by_key(|(minute, _)| std::cmp::Reverse(*minute));
    if entries.is_empty() {
        "No memories recorded.".to_owned()
    } else {
        entries
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

fn append_world_memories(entries: &mut Vec<(u64, String)>, app: &App, memories: &RecentMemories) {
    entries.extend(memories.track_studies.iter().map(track_study_memory_entry));
    entries.extend(
        memories.hunted_tracking.iter().filter_map(|memory| {
            hunted_tracking_memory_entry(app, memory, &memories.track_studies)
        }),
    );
    entries.extend(
        memories
            .residence_invitations
            .iter()
            .map(|memory| residence_invitation_memory_entry(app, memory)),
    );
    entries.extend(
        memories
            .disguise_inspections
            .iter()
            .map(disguise_inspection_memory_entry),
    );
    entries.extend(
        memories
            .scene_checks
            .iter()
            .filter_map(|memory| scene_check_memory_entry(app, memory)),
    );
    entries.extend(
        memories
            .companion_returns
            .iter()
            .map(|memory| companion_return_memory_entry(app, memory)),
    );
}
