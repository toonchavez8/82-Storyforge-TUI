//! Formats scene, travel, and creature-tracking memories.

use super::super::App;

pub(super) fn track_study_memory_entry(
    memory: &storyforge_core::TrackStudyMemory,
) -> (u64, String) {
    let tracks = &memory.tracks;
    (
        memory.learned_at.total_minutes,
        format!(
            "Studied tracks · {} [{}]\n{:?} · {:?} · {} ft",
            tracks.name,
            memory.learned_at.display(),
            tracks.kind,
            tracks.size,
            tracks.speed_feet
        ),
    )
}

pub(super) fn hunted_tracking_memory_entry(
    app: &App,
    memory: &storyforge_core::HuntedTrackingMemory,
    track_studies: &[storyforge_core::TrackStudyMemory],
) -> Option<(u64, String)> {
    let location = memory.tracking.sensed?;
    let scene = app.campaign.as_ref()?.scene(&memory.tracking.scene)?;
    let name = track_studies
        .iter()
        .find(|study| study.tracks.creature == memory.tracking.creature)
        .map_or("Hunted creature", |study| study.tracks.name.as_str());
    Some((
        memory.observed_at.total_minutes,
        format!(
            "{name} sensed {} · {} ft at {} [{}]",
            location.direction,
            location.distance_feet,
            scene.title,
            memory.observed_at.display()
        ),
    ))
}

pub(super) fn residence_invitation_memory_entry(
    app: &App,
    memory: &storyforge_core::ResidenceInvitationMemory,
) -> (u64, String) {
    let occupant = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .relationships
                .actors
                .iter()
                .find(|actor| actor.id == memory.occupant)
        })
        .map_or(memory.occupant.as_str(), |actor| actor.name.as_str());
    (
        memory.received_at.total_minutes,
        format!(
            "Residence invitation · {occupant} [{}]\nResidence: {}",
            memory.received_at.display(),
            memory.residence
        ),
    )
}

pub(super) fn disguise_inspection_memory_entry(
    memory: &storyforge_core::DisguiseInspectionMemory,
) -> (u64, String) {
    let outcome = if memory.recognized {
        "recognized the disguise"
    } else {
        "did not recognize the disguise"
    };
    (
        memory.inspected_at.total_minutes,
        format!(
            "Disguise inspection · {} [{}]\nInvestigation {} vs DC {} · {outcome}",
            memory.name,
            memory.inspected_at.display(),
            memory.roll.total,
            memory.dc
        ),
    )
}

pub(super) fn scene_check_memory_entry(
    app: &App,
    memory: &storyforge_core::SceneCheckMemory,
) -> Option<(u64, String)> {
    let campaign = app.campaign.as_ref()?;
    let scene = campaign.scene(&memory.scene)?;
    if app.settings.preference(&scene.content_tags) == crate::accessibility::ContentPreference::Skip
        && scene.skip_choice.is_some()
    {
        return None;
    }
    let choice = scene
        .choices
        .iter()
        .find(|choice| choice.id == memory.choice_id)
        .map_or(memory.choice_id.as_str(), |choice| choice.label.as_str());
    let outcome = if memory.success { "success" } else { "failure" };
    Some((
        memory.completed_at.total_minutes,
        format!(
            "Scene check · {choice} [{}]\n{:?}: {} {:+} = {} vs DC {} · {outcome}",
            memory.completed_at.display(),
            memory.ability,
            memory.roll,
            memory.modifier,
            memory.total,
            memory.dc
        ),
    ))
}

pub(super) fn companion_return_memory_entry(
    app: &App,
    memory: &storyforge_core::CompanionReturnMemory,
) -> (u64, String) {
    let social = app.engine.social_rules();
    let actor = social
        .relationships
        .actor(&memory.actor)
        .map_or_else(|| memory.actor.to_string(), |actor| actor.name.clone());
    let activity = social
        .companion_world
        .catalog()
        .activities
        .iter()
        .find(|activity| activity.id == memory.activity)
        .map_or_else(
            || memory.activity.to_string(),
            |activity| activity.title.clone(),
        );
    let outcome = if memory.success {
        "Succeeded"
    } else {
        "Failed"
    };
    let roll = memory
        .roll
        .map_or_else(String::new, |roll| format!(" · d20 {roll}"));
    (
        memory.read_at.total_minutes,
        format!(
            "Read companion return · {actor} · {activity} [{}]\n{outcome}{roll}",
            memory.read_at.display()
        ),
    )
}

pub(super) fn observation_memory_entry(
    app: &App,
    memory: &storyforge_core::ObservationMemory,
) -> Option<(u64, String)> {
    let scene = app.campaign.as_ref()?.scene(&memory.observation.scene)?;
    if app.settings.preference(&scene.content_tags) == crate::accessibility::ContentPreference::Skip
        && scene.skip_choice.is_some()
    {
        return None;
    }
    Some((
        memory.observed_at.total_minutes,
        format!(
            "Observation · {} [{}]\n{}",
            scene.title,
            memory.observed_at.display(),
            super::super::super::visual_observation_text(&memory.observation)
        ),
    ))
}

pub(super) fn scene_memory_entry(
    app: &App,
    memory: &storyforge_core::SceneMemory,
) -> Option<(u64, String)> {
    let scene = app.campaign.as_ref()?.scene(&memory.scene)?;
    if app.settings.preference(&scene.content_tags) == crate::accessibility::ContentPreference::Skip
        && scene.skip_choice.is_some()
    {
        return None;
    }
    Some((
        memory.last_seen.total_minutes,
        format!(
            "{} [{}]\n{}",
            scene.title,
            memory.last_seen.display(),
            app.scene_body(scene)
        ),
    ))
}

pub(super) fn class_memory_entry(
    app: &App,
    memory: &storyforge_core::ClassMemory,
) -> Option<(u64, String)> {
    let session = app
        .engine
        .class_schedule()
        .find(|session| session.id == memory.session)?;
    let attendance = if memory.status == storyforge_core::ClassStatus::Late {
        "Attended late"
    } else {
        "Attended"
    };
    let mut lines = vec![format!(
        "{attendance} {} [{}]",
        session.title,
        memory.completed_at.display()
    )];
    let campaign = app.campaign.as_ref()?;
    let standings = app.engine.cohort_standings();
    for point in &memory.points {
        let Some(cohort) = standings
            .iter()
            .find(|standing| standing.cohort == point.cohort)
        else {
            continue;
        };
        lines.push(format!(
            "{} {:+} points · {}",
            cohort.title, point.amount, point.reason
        ));
    }
    for change in &memory.training {
        let Some(subject) = app.engine.training_subject(&change.subject) else {
            continue;
        };
        if change.current.learned {
            if change.learned_feature.as_ref() != Some(&subject.feature) {
                continue;
            }
            let Some(feature) = campaign
                .ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id == subject.feature)
            else {
                continue;
            };
            lines.push(format!("{} · Learned {}", subject.title, feature.title));
        } else {
            lines.push(format!(
                "{} · {}/{} points",
                subject.title, change.current.points, subject.threshold
            ));
        }
    }
    Some((memory.completed_at.total_minutes, lines.join("\n")))
}

pub(super) fn travel_memory_entry(memory: &storyforge_core::TravelEventMemory) -> (u64, String) {
    (
        memory.observed_at.total_minutes,
        format!(
            "Travel event {} [{}]\n{}",
            memory.title,
            memory.observed_at.display(),
            memory.description
        ),
    )
}
