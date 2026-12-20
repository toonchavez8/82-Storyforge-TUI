//! Public living-world fixtures and cross-reference failures.

use std::path::{Path, PathBuf};

use storyforge_content::{Severity, load_campaign, validate_campaign};
use storyforge_core::{CompanionWorldEffect, ContentId, RegionEffectKind};

fn pack(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../campaigns")
        .join(name)
}

#[test]
fn public_fixtures_validate_without_warnings() {
    for name in [
        "living-world-demo",
        "regional-demo",
        "companion-world-demo",
        "shattered-observatory",
    ] {
        let campaign = load_campaign(&pack(name)).unwrap();
        let diagnostics = validate_campaign(&campaign);
        assert!(diagnostics.is_empty(), "{name}: {diagnostics:?}");
    }
}

#[test]
fn region_references_are_checked() {
    let mut campaign = load_campaign(&pack("regional-demo")).unwrap();
    let effect = campaign
        .factions
        .regional
        .regions
        .iter_mut()
        .flat_map(|region| &mut region.effects)
        .find(|effect| matches!(effect.kind, RegionEffectKind::Skill { .. }))
        .unwrap();
    if let RegionEffectKind::Skill { skill, .. } = &mut effect.kind {
        *skill = ContentId::new("test.skill.missing").unwrap();
    }
    assert!(validate_campaign(&campaign).iter().any(|item| {
        item.severity == Severity::Error && item.code == "region.invalid-reference"
    }));
}

#[test]
fn companion_rumor_versions_are_checked() {
    let mut campaign = load_campaign(&pack("companion-world-demo")).unwrap();
    let effect = campaign
        .companions
        .world
        .activities
        .iter_mut()
        .flat_map(|activity| &mut activity.success)
        .find(|effect| matches!(effect, CompanionWorldEffect::Rumor { .. }))
        .unwrap();
    if let CompanionWorldEffect::Rumor { variant, .. } = effect {
        *variant = ContentId::new("test.variant.missing").unwrap();
    }
    assert!(validate_campaign(&campaign).iter().any(|item| {
        item.severity == Severity::Error && item.code == "companion-world.invalid"
    }));
}
