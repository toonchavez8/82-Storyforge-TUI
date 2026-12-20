//! Public, original fixtures for pack isolation and mod composition.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use storyforge_content::{
    LocalMod, Severity, create_pack, load_campaign, load_campaign_with_mods, read_local_mods,
    validate_campaign, write_local_mods,
};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct TempRoot(PathBuf);

impl TempRoot {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "storyforge-pack-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn mod_dir(&self, id: &str, dependencies: &str, overrides: &str, items: &str) -> LocalMod {
        let path = self.0.join(id);
        fs::create_dir(&path).unwrap();
        fs::write(path.join("mod.toml"), format!(
            "schema-version = 1\nid = \"{id}\"\nversion = \"1.0.0\"\ndependencies = [{dependencies}]\n{overrides}"
        )).unwrap();
        if !items.is_empty() {
            fs::write(path.join("items.ron"), items).unwrap();
        }
        LocalMod {
            id: id.into(),
            path,
        }
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn demo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/arc-demo")
}

#[test]
fn scaffold_is_valid_and_never_overwrites() {
    let temp = TempRoot::new();
    let output = temp.0.join("starter");
    create_pack("starter", &output).unwrap();
    let campaign = load_campaign(&output).unwrap();
    assert!(
        validate_campaign(&campaign)
            .iter()
            .all(|item| item.severity != Severity::Error)
    );
    assert!(campaign.world.starting_location.is_some());
    assert!(create_pack("starter", &output).is_err());
    assert!(create_pack("../escape", &temp.0.join("invalid")).is_err());
}

#[test]
fn mods_load_in_dependency_order_and_keep_exact_identities() {
    let temp = TempRoot::new();
    let first = temp.mod_dir(
        "first",
        "",
        "",
        "[(id: \"first.item.token\", title: \"Token\", kind: Equipment)]",
    );
    let second = temp.mod_dir(
        "second",
        "\"first\"",
        "",
        "[(id: \"second.item.marker\", title: \"Marker\", kind: Tool)]",
    );
    let selection = vec![second.clone(), first.clone()];
    let loaded = load_campaign_with_mods(&demo(), &selection).unwrap();
    assert_eq!(
        loaded
            .mods
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["first", "second"]
    );
    assert!(
        validate_campaign(&loaded)
            .iter()
            .all(|item| item.severity != Severity::Error)
    );
    let again = load_campaign_with_mods(&demo(), &[first, second]).unwrap();
    assert_eq!(loaded.fingerprint, again.fingerprint);
    let output = temp.0.join("starter");
    create_pack("starter", &output).unwrap();
    fs::write(
        output.join(".storyforge.local.toml"),
        "[development]\ndefault_pack = \"other\"\n",
    )
    .unwrap();
    write_local_mods(&output, &selection).unwrap();
    assert_eq!(read_local_mods(&output).unwrap().len(), 2);
    assert!(
        fs::read_to_string(output.join(".storyforge.local.toml"))
            .unwrap()
            .contains("default_pack")
    );
}

#[test]
fn overrides_require_a_reason_and_matching_kind() {
    let temp = TempRoot::new();
    let override_mod = temp.mod_dir(
        "balance",
        "",
        "[[overrides]]\ntarget = \"core.item.rations\"\nreason = \"Local balance\"\n",
        "[(id: \"core.item.rations\", title: \"Trail Rations\", kind: Consumable)]",
    );
    let loaded = load_campaign_with_mods(&demo(), std::slice::from_ref(&override_mod)).unwrap();
    assert!(
        loaded
            .ruleset
            .catalog
            .items
            .iter()
            .any(|item| item.id.as_str() == "core.item.rations" && item.title == "Trail Rations")
    );
    fs::write(
        override_mod.path.join("items.ron"),
        "[(id: \"core.item.rations\", title: \"Wrong\", kind: Tool)]",
    )
    .unwrap();
    assert!(load_campaign_with_mods(&demo(), &[override_mod]).is_err());
    let collision = temp.mod_dir(
        "collision",
        "",
        "",
        "[(id: \"core.item.rations\", title: \"Wrong\", kind: Consumable)]",
    );
    assert!(load_campaign_with_mods(&demo(), &[collision]).is_err());
}

#[test]
fn rejects_missing_cyclic_duplicate_and_unsupported_mods() {
    let temp = TempRoot::new();
    let first = temp.mod_dir("first", "\"second\"", "", "");
    let second = temp.mod_dir("second", "\"first\"", "", "");
    assert!(load_campaign_with_mods(&demo(), std::slice::from_ref(&first)).is_err());
    assert!(load_campaign_with_mods(&demo(), &[first.clone(), second]).is_err());
    assert!(load_campaign_with_mods(&demo(), &[first.clone(), first.clone()]).is_err());
    fs::write(
        first.path.join("mod.toml"),
        "schema-version = 2\nid = \"first\"\nversion = \"1\"\n",
    )
    .unwrap();
    assert!(load_campaign_with_mods(&demo(), &[first]).is_err());
}

#[test]
fn rejects_traversal_and_oversized_runtime_files() {
    let temp = TempRoot::new();
    let output = temp.0.join("starter");
    create_pack("starter", &output).unwrap();
    let manifest = output.join("campaign.toml");
    let original = fs::read_to_string(&manifest).unwrap();
    for path in ["../ruleset", "/outside", "C:/outside"] {
        fs::write(
            &manifest,
            original.replace(
                "ruleset-path = \"ruleset\"",
                &format!("ruleset-path = \"{path}\""),
            ),
        )
        .unwrap();
        assert!(load_campaign(&output).is_err());
    }
    fs::write(&manifest, original).unwrap();
    fs::File::create(output.join("large.ron"))
        .unwrap()
        .set_len(2 * 1024 * 1024 + 1)
        .unwrap();
    assert!(load_campaign(&output).is_err());
}

#[test]
fn rejects_links_when_the_platform_allows_creating_them() {
    let temp = TempRoot::new();
    let output = temp.0.join("starter");
    create_pack("starter", &output).unwrap();
    let outside = temp.0.join("outside.ron");
    fs::write(&outside, "outside").unwrap();
    #[cfg(unix)]
    let result = std::os::unix::fs::symlink(&outside, output.join("link.ron"));
    #[cfg(windows)]
    let result = std::os::windows::fs::symlink_file(&outside, output.join("link.ron"));
    #[cfg(any(unix, windows))]
    if result.is_ok() {
        assert!(load_campaign(&output).is_err());
    }
}
