//! Indexes scene IDs and checks content accessibility metadata.

use super::{BTreeMap, BTreeSet, Diagnostic, LoadedCampaign, Severity};

pub(super) fn validate<'a>(
    campaign: &'a LoadedCampaign,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeSet<&'a str> {
    // Count how many times each scene ID appears so duplicate
    // identifiers can be reported later.
    let mut scene_counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut content_tags = BTreeSet::new();
    for tag in &campaign.manifest.content_tags {
        if !content_tags.insert(&tag.id)
            || tag.title.trim().is_empty()
            || tag.description.trim().is_empty()
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "content.invalid-tag",
                message: format!(
                    "content tag `{}` must have a unique ID, title, and description",
                    tag.id
                ),
                path: Some(campaign.root.join("campaign.toml")),
            });
        }
    }
    for scene in &campaign.scenes {
        *scene_counts.entry(scene.id.as_str()).or_default() += 1;
        if let Some(art) = &scene.art
            && !campaign.art.contains_key(art)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.unknown-art",
                message: format!("scene `{}` references unknown art `{art}`", scene.id),
                path: None,
            });
        }
        for tag in &scene.content_tags {
            if !content_tags.contains(tag) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.unknown-content-tag",
                    message: format!(
                        "scene `{}` references unknown content tag `{tag}`",
                        scene.id
                    ),
                    path: None,
                });
            }
        }
        if scene
            .reduced_body
            .as_ref()
            .is_some_and(|body| body.iter().all(|line| line.trim().is_empty()))
            || scene.skip_choice.as_ref().is_some_and(|id| {
                !scene.choices.iter().any(|choice| {
                    choice.id == *id
                        && !choice.hidden
                        && !choice.disabled
                        && choice.condition.is_none()
                        && choice.target.is_some()
                })
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-content-alternate",
                message: format!(
                    "scene `{}` needs nonempty reduced prose and an unconditional skip destination",
                    scene.id
                ),
                path: None,
            });
        }
    }

    // Every scene ID should be unique.
    for (id, count) in &scene_counts {
        if *count > 1 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.duplicate-id",
                message: format!("scene ID `{id}` appears {count} times"),
                path: None,
            });
        }
    }

    scene_counts.keys().copied().collect()
}
