//! Journal entries for personally inspected magic auras.

use super::App;

pub(super) fn memory_entry(
    app: &App,
    memory: &storyforge_core::AuraMemory,
) -> Option<(u64, String)> {
    let scene = app.campaign.as_ref()?.scene(&memory.scene)?;
    if app.settings.preference(&scene.content_tags) == crate::accessibility::ContentPreference::Skip
        && scene.skip_choice.is_some()
    {
        return None;
    }
    let school = memory
        .school
        .as_deref()
        .unwrap_or("no associated spell school");
    Some((
        memory.inspected_at.total_minutes,
        format!(
            "Magic aura · {} [{}]\n{school}",
            memory.name,
            memory.inspected_at.display()
        ),
    ))
}
