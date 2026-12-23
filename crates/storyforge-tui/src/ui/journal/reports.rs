//! Renders reports the character personally heard.

use super::App;

pub(super) fn memory_entry(
    app: &App,
    memory: &storyforge_core::HeardRumorMemory,
) -> Option<(u64, String)> {
    let text = app
        .campaign
        .as_ref()?
        .living_world
        .rumors
        .text(&memory.rumor, &memory.variant)?;
    let speaker = app
        .engine
        .relationship_rules()
        .actor(&memory.speaker)
        .map_or(memory.speaker.as_str(), |actor| actor.name.as_str());
    Some((
        memory.last_heard.total_minutes,
        format!(
            "Heard from {speaker} [{}]\n{text}",
            memory.last_heard.display()
        ),
    ))
}
