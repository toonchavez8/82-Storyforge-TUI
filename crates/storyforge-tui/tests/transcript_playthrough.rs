//! Exercises the public three-arc route through the actual line-oriented binary.

use std::{
    fmt::Write as _,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

struct TestDirectory(PathBuf);

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

impl TestDirectory {
    fn new() -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        loop {
            let sequence = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let directory = std::env::temp_dir().join(format!(
                "storyforge-transcript-{}-{unique}-{sequence}",
                std::process::id()
            ));
            match fs::create_dir(&directory) {
                Ok(()) => return Self(directory),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("cannot create transcript directory: {error}"),
            }
        }
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_pack(source: &Path, destination: &Path) {
    fs::create_dir(destination).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        // Runtime saves belong to the local playthrough and must not seed a test pack.
        if matches!(
            name.to_str(),
            Some(".storyforge-save.ron" | ".storyforge-save.ron.bak")
        ) {
            continue;
        }
        let target = destination.join(name);
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            copy_pack(&entry.path(), &target);
        } else if kind.is_file() {
            fs::copy(entry.path(), target).unwrap();
        } else {
            panic!("the public test pack must not contain symbolic links");
        }
    }
}

fn run_transcript(pack: &Path, settings: &Path, input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_storyforge-tui"))
        .args(["play", "--pack"])
        .arg(pack)
        .arg("--transcript")
        .env("STORYFORGE_SETTINGS", settings)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn transcript_stdout(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn action_number(output: &str, label: &str) -> usize {
    output
        .lines()
        .find_map(|line| {
            let (number, value) = line.trim().split_once(". ")?;
            value
                .starts_with(label)
                .then(|| number.parse::<usize>().ok())
                .flatten()
        })
        .unwrap_or_else(|| panic!("{label} missing: {output}"))
}

fn add_travel_watch_fixture(pack: &Path) {
    let path = pack.join("world.ron");
    let world = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
    let anchor = "                [],\n                [\n                    (\n                        id: \"academy.event.lost-letter\",";
    assert_eq!(world.matches(anchor).count(), 1);
    let event = include_str!("../../../scripts/fixtures/travel-watch-event.ron").trim();
    let replacement = format!(
        "                [{event}],{}",
        &anchor[anchor.find('\n').unwrap()..]
    );
    fs::write(path, world.replacen(anchor, &replacement, 1)).unwrap();
    let watch_path = pack.join("scenes/observant-watch.ron");
    let watch = fs::read_to_string(&watch_path)
        .unwrap()
        .replace("\r\n", "\n");
    let watch_anchor = "    ],\n    terminal: false,";
    assert_eq!(watch.matches(watch_anchor).count(), 1);
    let choice = include_str!("../../../scripts/fixtures/travel-stealth-choice.ron");
    fs::write(
        watch_path,
        watch.replacen(watch_anchor, &format!("{choice}{watch_anchor}"), 1),
    )
    .unwrap();
    fs::write(
        pack.join("scenes/travel-quiet-passage.ron"),
        include_str!("../../../scripts/fixtures/travel-stealth-result.ron"),
    )
    .unwrap();
}

fn prepare_academy_travel_character(root: &Path, pack: &Path, settings: &Path, feat: usize) {
    copy_pack(&root.join("campaigns/academy-demo"), pack);
    add_travel_watch_fixture(pack);
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}{feat}\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n"
    );
    let story = transcript_stdout(&run_transcript(pack, settings, &creation));
    assert!(story.contains("Your character is ready"), "{story}");
}

fn fast_travel_watch(root: &Path, pack: &Path, settings: &Path, feat: usize) -> String {
    prepare_academy_travel_character(root, pack, settings, feat);
    transcript_stdout(&run_transcript(
        pack,
        settings,
        ":keys m x\n1\n:keys n\n:back\n1\n:quit\n",
    ))
}

#[test]
fn academy_slow_travel_offers_a_stealth_approach() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let probe = temporary.0.join("probe");
    copy_pack(&root.join("campaigns/academy-demo"), &probe);
    let options = transcript_stdout(&run_transcript(
        &probe,
        &temporary.0.join("probe.ron"),
        &format!("{}:quit\n", "1\n".repeat(9)),
    ));
    let feat = action_number(&options, "Dungeon Delver");
    for (name, pace_keys) in [("fast", " x"), ("normal", ""), ("slow", " x x")] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        prepare_academy_travel_character(&root, &pack, &settings, feat);
        let input = format!(":keys m{pace_keys}\n1\n:keys n\n:back\n:quit\n");
        let watch = transcript_stdout(&run_transcript(&pack, &settings, &input));
        assert_eq!(
            watch.contains("Move past the prefect quietly."),
            name == "slow",
            "{watch}"
        );
        if name == "slow" {
            let choice = action_number(&watch, "Move past the prefect quietly.");
            let result = transcript_stdout(&run_transcript(
                &pack,
                &settings,
                &format!("{choice}\n:quit\n"),
            ));
            assert!(
                result.contains("label:\"travel-stealth check\""),
                "{result}"
            );
        }
    }
}

fn passive_watch_total(output: &str) -> i16 {
    let (_, result) = output
        .split_once("PassiveAbilityCheckResolved(")
        .unwrap_or_else(|| panic!("no passive travel check: {output}"));
    result
        .split_once("total:")
        .and_then(|(_, total)| total.split(',').next())
        .and_then(|total| total.parse().ok())
        .unwrap_or_else(|| panic!("no passive total: {result}"))
}

#[test]
fn wizard_2014_travel_paces_change_duration_and_passive_perception() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let mut totals = Vec::new();
    for (name, pace_keys, minutes) in [("fast", " x", 45), ("normal", "", 60), ("slow", " x x", 90)]
    {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/srd-2014-wizard"), &pack);
        fs::write(
            pack.join("world.ron"),
            include_str!("../../../scripts/fixtures/srd2014-travel-world.ron"),
        )
        .unwrap();
        fs::write(
            pack.join("scenes/road-watch.ron"),
            include_str!("../../../scripts/fixtures/srd2014-travel-watch.ron"),
        )
        .unwrap();
        fs::write(
            pack.join("scenes/quiet-passage.ron"),
            include_str!("../../../scripts/fixtures/srd2014-travel-stealth-result.ron"),
        )
        .unwrap();
        let creation = "1\n1\n1\n1\n2\n1\n2\n3\n1\n1\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n1\n2\n3\n1\n2\n3\n4\n5\n6\n:confirm\n";
        let sneak = if name == "slow" { "2\n" } else { "" };
        let input = format!("{creation}:keys m{pace_keys}\n1\n:keys n\n:back\n1\n{sneak}:quit\n");
        let output = transcript_stdout(&run_transcript(&pack, &settings, &input));
        assert!(output.contains("Your character is ready"), "{output}");
        assert!(
            output.contains(&format!("ClockAdvanced(minutes:{minutes})")),
            "{output}"
        );
        assert_eq!(
            output.contains("Slip past the keeper under cover."),
            name == "slow",
            "{output}"
        );
        if name == "slow" {
            assert!(output.contains("label:\"sneak check\""), "{output}");
        }
        totals.push(passive_watch_total(&output));
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys m\n:quit\n"));
        assert!(resumed.contains("Journey active"), "{resumed}");
    }
    assert_eq!(totals[0] + 5, totals[1]);
    assert_eq!(totals[1], totals[2]);
}

#[test]
fn wizard_2024_travel_paces_change_active_and_passive_checks() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let mut totals = Vec::new();
    for (name, pace_keys, minutes, modes) in [
        (
            "fast",
            " x",
            45,
            ["Disadvantage", "Disadvantage", "Disadvantage"],
        ),
        ("normal", "", 60, ["Normal", "Normal", "Disadvantage"]),
        ("slow", " x x", 90, ["Advantage", "Advantage", "Normal"]),
    ] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/srd-2024-wizard"), &pack);
        fs::write(
            pack.join("world.ron"),
            include_str!("../../../scripts/fixtures/srd2024-travel-world.ron"),
        )
        .unwrap();
        fs::write(
            pack.join("scenes/road-watch.ron"),
            include_str!("../../../scripts/fixtures/srd2024-travel-watch.ron"),
        )
        .unwrap();
        let creation = "1\n1\n1\n5\n1\n2\n1\n1\n2\n3\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n1\n2\n3\n1\n2\n3\n4\n5\n6\n:confirm\n";
        let input = format!(
            "{creation}:keys m{pace_keys}\n1\n:keys n\n:back\n1\n2\n3\n4\n:confirm\n5\n:confirm\n6\n:confirm\n:quit\n"
        );
        let output = transcript_stdout(&run_transcript(&pack, &settings, &input));
        assert!(output.contains("Your character is ready"), "{output}");
        assert!(
            output.contains(&format!("ClockAdvanced(minutes:{minutes})")),
            "{output}"
        );
        let passive = output
            .lines()
            .filter(|line| line.contains("Event: PassiveAbilityCheckResolved("))
            .map(|line| {
                line.split_once("total:")
                    .and_then(|(_, value)| value.split(',').next())
                    .and_then(|value| value.parse::<i16>().ok())
                    .expect("passive total")
            })
            .collect::<Vec<_>>();
        assert_eq!(passive.len(), 3, "{output}");
        totals.push(passive);
        for (skill, mode) in ["perception", "survival", "stealth"].into_iter().zip(modes) {
            let roll = output
                .lines()
                .find(|line| line.contains(&format!("label:\"active-{skill} check\"")))
                .unwrap_or_else(|| panic!("missing {skill} roll: {output}"));
            assert!(roll.contains(&format!("mode:{mode},")), "{roll}");
        }
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys m\n:quit\n"));
        assert!(resumed.contains("Journey active"), "{resumed}");
    }
    for ((fast, normal), slow) in totals[0].iter().zip(&totals[1]).zip(&totals[2]).take(2) {
        assert_eq!(fast + 5, *normal);
        assert_eq!(normal + 5, *slow);
    }
    assert_eq!(totals[0][2], totals[1][2]);
    assert_eq!(totals[1][2] + 5, totals[2][2]);
}

#[test]
fn academy_dungeon_delver_preserves_passive_perception_at_fast_pace() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let probe = temporary.0.join("probe");
    copy_pack(&root.join("campaigns/academy-demo"), &probe);
    let options = transcript_stdout(&run_transcript(
        &probe,
        &temporary.0.join("probe-settings.ron"),
        &format!("{}:quit\n", "1\n".repeat(9)),
    ));
    let delver = action_number(&options, "Dungeon Delver");
    let tough = action_number(&options, "Tough");
    let fast = fast_travel_watch(
        &root,
        &temporary.0.join("delver"),
        &temporary.0.join("delver.ron"),
        delver,
    );
    let ordinary = fast_travel_watch(
        &root,
        &temporary.0.join("tough"),
        &temporary.0.join("tough.ron"),
        tough,
    );
    assert!(fast.contains("pace:Fast"), "{fast}");
    assert_eq!(
        passive_watch_total(&fast),
        passive_watch_total(&ordinary) + 5
    );
    let resumed = transcript_stdout(&run_transcript(
        &temporary.0.join("delver"),
        &temporary.0.join("delver.ron"),
        ":keys m\n:quit\n",
    ));
    assert!(resumed.contains("Journey active · Fast pace"), "{resumed}");
}

#[test]
fn academy_sensing_danger_prevents_opening_surprise_in_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    for (name, feature, protected) in [("sensing", 2, true), ("fortune", 1, false)] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/academy-demo"), &pack);
        let route = pack.join("scenes/route-found.ron");
        let scene = fs::read_to_string(&route).unwrap();
        let anchor = "encounter_id: \"academy.encounter.rain-wraith\",";
        assert_eq!(scene.matches(anchor).count(), 1);
        fs::write(
            route,
            scene
                .replacen(anchor, &format!("player_surprised: true, {anchor}"), 1)
                .replacen("enemy_attack_bonus: 2", "enemy_attack_bonus: -20", 1),
        )
        .unwrap();
        let creation = format!(
            "1\n1\n5\n{feature}\n{}1\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n",
            "1\n".repeat(5)
        );
        let story = transcript_stdout(&run_transcript(&pack, &settings, &creation));
        let stair = action_number(&story, "Take the service stair toward the practice ring.");
        let route = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{stair}\n:quit\n"),
        ));
        let ring = action_number(&route, "Step into the practice ring.");
        let duel = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{ring}\n:quit\n"),
        ));
        assert!(
            duel.contains(&format!(
                "CombatOpeningSurpriseResolved(prevented:{protected})"
            )),
            "{duel}"
        );
        assert_eq!(
            duel.contains("CombatRoundAdvanced(round:2)"),
            !protected,
            "{duel}"
        );
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
        let round = if protected { 1 } else { 2 };
        assert!(
            resumed.contains(&format!("Duel, round {round}")),
            "{resumed}"
        );
    }
}

#[test]
fn academy_sensing_danger_shows_initiative_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    for (name, feature, initiative) in [("sensing", 2, 4), ("fortune", 1, 3)] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/academy-demo"), &pack);
        let creation = format!(
            "1\n1\n5\n{feature}\n{}1\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n",
            "1\n".repeat(5)
        );
        let story = transcript_stdout(&run_transcript(&pack, &settings, &creation));
        assert!(story.contains("School of Magic: Divination"), "{story}");
        let sheet = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
        assert!(
            sheet.contains(&format!("Initiative: {initiative}")),
            "{sheet}"
        );
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
        assert!(
            resumed.contains(&format!("Initiative: {initiative}")),
            "{resumed}"
        );
    }
}

#[test]
fn academy_keen_mind_shows_direction_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}23\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n"
    );
    let story = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    assert!(story.contains("Your character is ready"), "{story}");
    let sheet = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(sheet.contains("Keen Mind"), "{sheet}");
    assert!(
        sheet.contains("North known, 6h 00m until sunrise"),
        "{sheet}"
    );
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(
        resumed.contains("North known, 6h 00m until sunrise"),
        "{resumed}"
    );
    let stair = action_number(&story, "Take the service stair toward the practice ring.");
    let route = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{stair}\n:quit\n"),
    ));
    assert!(route.contains("A Narrow Route"), "{route}");
    let journal = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys l ddddddd\n:quit\n",
    ));
    assert!(journal.contains("[Memories]"), "{journal}");
    assert!(journal.contains("A Narrow Route"), "{journal}");
    assert!(journal.contains("The Rain Gate"), "{journal}");
    assert!(
        journal.contains("Rain ticks against the glass roof"),
        "{journal}"
    );
}

#[test]
fn academy_keen_mind_recalls_a_deciphered_message() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}23\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n"
    );
    let story = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    let inspect = action_number(&story, "Inspect the coded note on the gate.");
    let discovered = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{inspect}\n:quit\n"),
    ));
    let unread = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys l ddddddd\n:quit\n",
    ));
    assert!(
        !unread.contains("The service stair opens after the bell."),
        "{unread}"
    );
    let lesson = action_number(&discovered, "Ask Iren to teach you the code.");
    let learned = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{lesson}\n:keys l ddddddd\n:quit\n"),
    ));
    assert!(learned.contains("Read Gate note"), "{learned}");
    assert!(
        learned.contains("The service stair opens after the bell."),
        "{learned}"
    );
    let resumed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys l ddddddd\n:quit\n",
    ));
    assert!(resumed.contains("Read Gate note"), "{resumed}");
}

#[test]
fn academy_keen_mind_recalls_a_report_after_hearing_it() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}23\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n"
    );
    let story = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    assert!(story.contains("Your character is ready"), "{story}");
    let options = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys m W\n:confirm\n:keys O\n:quit\n",
    ));
    let listen = action_number(&options, "Iren · Listen to a report");
    let heard = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys O\n{listen}\n:quit\n"),
    ));
    assert!(
        heard.contains("The gate bell can be heard from the Ash Grove."),
        "{heard}"
    );
    let journal = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys l ddddddd\n:quit\n",
    ));
    assert!(journal.contains("Heard from Iren"), "{journal}");
    assert!(
        journal.contains("The gate bell can be heard from the Ash Grove."),
        "{journal}"
    );
}

#[test]
fn academy_keen_mind_recalls_investigation_testimony() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}23\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n"
    );
    let story = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    assert!(story.contains("Your character is ready"), "{story}");
    let unread = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys l ddddddd\n:quit\n",
    ));
    assert!(!unread.contains("The gate seal · Iren"), "{unread}");
    let options = transcript_stdout(&run_transcript(&pack, &settings, ":keys V\n:quit\n"));
    let ask = action_number(&options, "Ask Iren about the gate seal");
    let journal = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys V\n{ask}\n:back\n:keys l ddddddd\n:quit\n"),
    ));
    assert!(
        journal.contains("The gate seal · Iren · Confirmed"),
        "{journal}"
    );
    assert!(
        journal.contains("Iren confirms that the brass gate seal is renewed at sunrise."),
        "{journal}"
    );
    let resumed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys l ddddddd\n:quit\n",
    ));
    assert!(
        resumed.contains("The gate seal · Iren · Confirmed"),
        "{resumed}"
    );
}

#[test]
fn academy_keen_mind_recalls_a_copied_recipe() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}23\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n"
    );
    let story = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    let copy = action_number(&story, "Ask Iren for a copy of the Mending Tonic recipe.");
    let unread = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys l ddddddd\n:quit\n",
    ));
    assert!(
        !unread.contains("Learned recipe · Mending Tonic"),
        "{unread}"
    );
    let journal = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{copy}\n:keys l ddddddd\n:quit\n"),
    ));
    assert!(
        journal.contains("Learned recipe · Mending Tonic"),
        "{journal}"
    );
    assert!(
        journal.contains("1 × Common Herb, 1 × Clean Water"),
        "{journal}"
    );
    let resumed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys l ddddddd\n:quit\n",
    ));
    assert!(
        resumed.contains("Learned recipe · Mending Tonic"),
        "{resumed}"
    );
}

#[test]
fn academy_linguist_writes_and_resumes_a_cipher() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}22\n1\n2\n3\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n"
    );
    let story = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    assert!(story.contains("Your character is ready"), "{story}");
    let written = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys C\n:confirm\n:type Gate note\n:confirm\n:type Meet at dusk\n:confirm\n:quit\n",
    ));
    assert!(written.contains("Cipher written."), "{written}");
    assert!(written.contains("Original: Meet at dusk"), "{written}");
    assert!(written.contains("Decipher DC:"), "{written}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys C s\n:quit\n"));
    assert!(resumed.contains("Gate note"), "{resumed}");
    assert!(resumed.contains("Original: Meet at dusk"), "{resumed}");
}

#[test]
fn academy_linguist_teaches_a_cipher_to_iren_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}22\n1\n2\n3\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n"
    );
    let story = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    assert!(story.contains("Your character is ready"), "{story}");
    let taught = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys C\n:confirm\n:type Gate note\n:confirm\n:type Meet at dusk\n:confirm\n:keys s\n:confirm\n:quit\n",
    ));
    assert!(taught.contains("Cipher taught."), "{taught}");
    assert!(taught.contains("Taught to: Iren"), "{taught}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys C s\n:quit\n"));
    assert!(resumed.contains("Taught to: Iren"), "{resumed}");
    assert!(!resumed.contains("Teach Gate note to Iren"), "{resumed}");
}

#[test]
fn academy_revelio_reveals_a_cipher_and_spends_a_slot() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    fs::write(
        pack.join(".storyforge-save.ron"),
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron"),
    )
    .unwrap();
    let revealed = transcript_stdout(&run_transcript(&pack, &settings, ":keys C\n2\n:quit\n"));
    assert!(
        revealed.contains("Reveal Sealed note with Revelio"),
        "{revealed}"
    );
    assert!(
        revealed.contains("SpellSlotSpent(level:3,previous:2,current:1)"),
        "{revealed}"
    );
    assert!(
        revealed.contains("Original: The brass key is kept in the west cabinet."),
        "{revealed}"
    );
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys C\n:quit\n"));
    assert!(
        resumed.contains("Original: The brass key is kept in the west cabinet."),
        "{resumed}"
    );
    assert!(
        !resumed.contains("Reveal Sealed note with Revelio"),
        "{resumed}"
    );
}

#[test]
fn academy_discovered_cipher_can_be_taught_and_resumed_without_linguist() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let scene = pack.join("scenes/arrival.ron");
    let source = fs::read_to_string(&scene).unwrap();
    fs::write(
        &scene,
        source
            .replace("author_intelligence: 14", "author_intelligence: 20")
            .replace("author_proficiency: 2", "author_proficiency: 6"),
    )
    .unwrap();
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}23\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n"
    );
    let story = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    assert!(story.contains("Your character is ready"), "{story}");
    let inspect = action_number(&story, "Inspect the coded note on the gate.");
    let discovered = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{inspect}\n:keys C\n:quit\n"),
    ));
    assert!(discovered.contains("Ciphertext:"), "{discovered}");
    assert!(
        !discovered.contains("The service stair opens after the bell."),
        "{discovered}"
    );
    let failed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys C\n:confirm\n:quit\n",
    ));
    assert!(failed.contains("The code remains unclear."), "{failed}");
    assert!(!failed.contains("Original: The service stair"), "{failed}");
    let choices = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    let lesson = action_number(&choices, "Ask Iren to teach you the code.");
    let taught = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{lesson}\n:keys C\n:quit\n"),
    ));
    assert!(
        taught.contains("Original: The service stair opens after the bell."),
        "{taught}"
    );
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys C\n:quit\n"));
    assert!(
        resumed.contains("Original: The service stair opens after the bell."),
        "{resumed}"
    );
}

#[test]
fn academy_linguist_selects_languages_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}22\n1\n2\n3\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n"
    );
    let story = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    assert!(story.contains("Your character is ready"), "{story}");
    let sheet = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    for language in ["Arabic", "English", "French"] {
        assert!(sheet.contains(language), "{sheet}");
    }
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(resumed.contains("French"), "{resumed}");
}

#[test]
fn srd_wizards_spend_hit_dice_in_terminal_and_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    for (edition, prefix) in [
        ("2014", vec![1, 1, 1, 1, 2, 1, 2, 3, 1, 1]),
        ("2024", vec![1, 1, 1, 1, 1, 2, 1, 1, 2, 3, 1, 2]),
    ] {
        let pack = temporary.0.join(edition);
        let settings = temporary.0.join(format!("{edition}.ron"));
        copy_pack(&root.join(format!("campaigns/srd-{edition}-wizard")), &pack);
        let scene = pack.join("scenes/arrival.ron");
        let source = fs::read_to_string(&scene).unwrap();
        assert!(source.contains("enemy_attack_bonus: 2"));
        fs::write(
            scene,
            source
                .replacen(
                    "enemy_attack_target: Some(AllyId(1))",
                    "enemy_attack_target: None",
                    1,
                )
                .replacen("enemy_hp: 12", "enemy_hp: 100", 1)
                .replacen("enemy_attack_bonus: 2", "enemy_attack_bonus: 100", 1)
                .replacen("escape_dc: 10", "escape_dc: 1", 1)
                .replacen(
                    "label: \"Practice echo\", dice: [(count: 1, sides: 4)]",
                    "label: \"Practice echo\", dice: [(count: 1, sides: 1)]",
                    1,
                ),
        )
        .unwrap();
        let mut creation = String::new();
        for number in prefix {
            writeln!(creation, "{number}").unwrap();
        }
        creation.push_str(":type Mira\n:confirm\n1\n1\n");
        for number in 2..=6 {
            writeln!(creation, ":keys Right\n{number}").unwrap();
        }
        creation.push_str("7\n1\n1\n2\n3\n1\n2\n3\n4\n5\n6\n:confirm\n:quit\n");
        let story = transcript_stdout(&run_transcript(&pack, &settings, &creation));
        let enter = action_number(&story, "Enter the practice circle.");
        let duel = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{enter}\n:quit\n"),
        ));
        let cast = action_number(&duel, "Cast cantrip");
        transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{cast}\n:quit\n"),
        ));
        let damaged = transcript_stdout(&run_transcript(&pack, &settings, ":back\n:quit\n"));
        assert!(
            damaged.contains("CombatDamageApplied(target:Player"),
            "{damaged}"
        );
        let escape = action_number(&damaged, "Attempt escape");
        let escaped = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{escape}\n:quit\n"),
        ));
        assert!(escaped.contains("SceneEntered"), "{escaped}");
        let rest = transcript_stdout(&run_transcript(&pack, &settings, ":keys R\n1\n:quit\n"));
        assert!(rest.contains("Roll a d6 Hit Die"), "{rest}");
        assert!(rest.contains("ShortRestHitDieSpent"), "{rest}");
        assert!(!rest.contains("Event: ShortRested"), "{rest}");
        let rest = transcript_stdout(&run_transcript(&pack, &settings, ":keys R\n:quit\n"));
        assert!(
            rest.contains("Short Rest") && rest.contains("ShortRested"),
            "{rest}"
        );
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
        assert!(resumed.contains("Hit Dice: 0/1"), "{resumed}");
    }
}

#[test]
fn academy_keen_mind_recalls_a_travel_event_after_arrival_and_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    let save = fixture.replacen(
        "                features: [",
        "                features: [\n                    \"ww.feature.feat.keen-mind\",",
        1,
    );
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
    let map = transcript_stdout(&run_transcript(&pack, &settings, ":keys m\n:quit\n"));
    let route = action_number(&map, "Lantern Row");
    let arrived = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys m\n{route}\n:keys n n\n:quit\n"),
    ));
    assert!(arrived.contains("Event: A lost letter"), "{arrived}");
    let journal = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys l ddddddd\n:quit\n",
    ));
    assert!(journal.contains("Travel event A lost letter"), "{journal}");
    assert!(
        journal.contains("A sealed letter waits beneath a bench"),
        "{journal}"
    );
}

#[test]
fn academy_vampirism_sunlight_checks_and_zones_are_playable() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    for (name, vampire) in [("ordinary", false), ("vampire", true)] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/academy-demo"), &pack);
        let save = if vampire {
            fixture.replacen(
                "                features: [",
                "                features: [\n                    \"ww.feature.feat.vampirism\",",
                1,
            )
        } else {
            fixture.clone()
        };
        fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
        let arrival = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
        let stair = action_number(&arrival, "Take the service stair toward the practice ring.");
        let route = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{stair}\n:quit\n"),
        ));
        for label in [
            "Study the markings in direct sunlight.",
            "Watch the shaded arch from the sunlit steps.",
        ] {
            let check = action_number(&route, label);
            let output = transcript_stdout(&run_transcript(
                &pack,
                &settings,
                &format!("{check}\n:quit\n"),
            ));
            assert_eq!(output.contains("mode:Disadvantage"), vampire, "{output}");
        }
        let enter = action_number(&route, "Enter the sunlit practice court.");
        let duel = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{enter}\n:quit\n"),
        ));
        assert!(
            duel.contains("You zone: Sunlit court (direct sunlight)"),
            "{duel}"
        );
        assert_eq!(
            duel.contains("Direct sunlight deals 1 damage to you."),
            vampire,
            "{duel}"
        );
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
        assert!(
            resumed.contains("You zone: Sunlit court (direct sunlight)"),
            "{resumed}"
        );
        assert!(
            !resumed.contains("Event: Direct sunlight deals 1 damage to you."),
            "{resumed}"
        );
        let hit_points = |screen: &str| {
            screen
                .lines()
                .find(|line| line.contains("HP ["))
                .map(str::to_owned)
        };
        assert!(hit_points(&duel).is_some(), "{duel}");
        assert_eq!(hit_points(&duel), hit_points(&resumed));
        let closer = action_number(&resumed, "Move closer");
        let moved = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{closer}\n:quit\n"),
        ));
        assert!(moved.contains("CombatMoved"), "{moved}");
        assert!(moved.contains("You zone: Shaded arch"), "{moved}");
        let after_move = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
        assert!(after_move.contains("You zone: Shaded arch"), "{after_move}");
    }
}

#[test]
fn academy_vampirism_uses_blood_for_exhaustion_recovery() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    for (name, blood) in [("blood", true), ("food", false)] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/academy-demo"), &pack);
        let save = fixture
            .replacen(
                "                features: [",
                "                features: [\n                    \"ww.feature.feat.vampirism\",",
                1,
            )
            .replacen("                exhaustion_levels: 0,", "                exhaustion_levels: 2,", 1)
            .replacen(
                "                stacks: {},",
                if blood {
                    "                stacks: { \"academy.item.animal-blood-flask\": 2 },"
                } else {
                    "                stacks: { \"core.item.rations\": 2, \"core.item.water-flask\": 2 },"
                },
                1,
            );
        fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
        let output = transcript_stdout(&run_transcript(&pack, &settings, ":keys m r\n:quit\n"));
        assert!(output.contains("Rested"), "{output}");
        let save = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
        assert!(
            save.contains(if blood {
                "exhaustion_levels: 1"
            } else {
                "exhaustion_levels: 2"
            }),
            "{save}"
        );
    }
}

#[test]
fn academy_keen_mind_recalls_inspected_auras_after_concentration_ends() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    for keen in [true, false] {
        let pack = temporary.0.join(if keen { "recall" } else { "control" });
        let settings = temporary
            .0
            .join(if keen { "recall.ron" } else { "control.ron" });
        copy_pack(&root.join("campaigns/academy-demo"), &pack);
        let mut features = String::from(
            "                features: [\n                    \"ww.feature.feat.detecting-traces\",",
        );
        if keen {
            features.push_str("\n                    \"ww.feature.feat.keen-mind\",");
        }
        assert_eq!(fixture.matches("                features: [").count(), 1);
        fs::write(
            pack.join(".storyforge-save.ron"),
            fixture.replacen("                features: [", &features, 1),
        )
        .unwrap();
        let mut output = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
        for label in [
            "Take the service stair toward the practice ring.",
            "Concentrate to sense nearby magic.",
            "Inspect the stair lantern's aura.",
            "End your magic sense.",
        ] {
            let number = action_number(&output, label);
            output = transcript_stdout(&run_transcript(
                &pack,
                &settings,
                &format!("{number}\n:quit\n"),
            ));
        }
        let journal = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            ":keys l ddddddd\n:quit\n",
        ));
        assert_eq!(
            journal.contains("Magic aura · Stair lantern"),
            keen,
            "{journal}"
        );
        assert!(!journal.contains("Magic aura · Hidden note"), "{journal}");
        if keen {
            assert!(journal.contains("Charms"), "{journal}");
            let resumed = transcript_stdout(&run_transcript(
                &pack,
                &settings,
                ":keys l ddddddd\n:quit\n",
            ));
            assert!(resumed.contains("Magic aura · Stair lantern"), "{resumed}");
        }
    }
}

#[test]
fn academy_keen_mind_recalls_scene_checks_after_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    assert_eq!(fixture.matches("                features: [").count(), 1);
    let save = fixture.replacen(
        "                features: [",
        "                features: [\n                    \"ww.feature.feat.keen-mind\",",
        1,
    );
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();

    let arrival = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    let search = action_number(&arrival, "Search for another route.");
    let check = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{search}\n:quit\n"),
    ));
    assert!(check.contains("AbilityCheckRolled"), "{check}");

    let memories = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys l ddddddd\n:quit\n",
    ));
    assert!(
        memories.contains("Scene check · Search for another route."),
        "{memories}"
    );
    assert!(memories.contains("vs DC 12"), "{memories}");
    let resumed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys l ddddddd\n:quit\n",
    ));
    assert!(
        resumed.contains("Scene check · Search for another route."),
        "{resumed}"
    );
}

#[test]
fn academy_keen_mind_recalls_only_visible_observations_after_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    for (name, keen, darkvision) in [
        ("seen", true, true),
        ("unseen", true, false),
        ("no-recall", false, true),
    ] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/academy-demo"), &pack);
        let mut features = String::from("                features: [");
        if keen {
            features.push_str("\n                    \"ww.feature.feat.keen-mind\",");
        }
        if darkvision {
            features.push_str("\n                    \"ww.feature.feat.vampirism\",");
        }
        assert_eq!(fixture.matches("                features: [").count(), 1);
        fs::write(
            pack.join(".storyforge-save.ron"),
            fixture.replacen("                features: [", &features, 1),
        )
        .unwrap();
        let arrival = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
        let stair = action_number(&arrival, "Take the service stair toward the practice ring.");
        let route = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{stair}\n:quit\n"),
        ));
        let look = action_number(&route, "Look into the dark alcove.");
        let _ = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{look}\n:quit\n"),
        ));
        let journal = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            ":keys l ddddddd\n:quit\n",
        ));
        assert_eq!(
            journal.contains("Observation ·"),
            keen && darkvision,
            "{journal}"
        );
        if keen && darkvision {
            assert!(journal.contains("A star marks the center"), "{journal}");
            assert!(!journal.contains("A blue star"), "{journal}");
            let resumed = transcript_stdout(&run_transcript(
                &pack,
                &settings,
                ":keys l ddddddd\n:quit\n",
            ));
            assert!(resumed.contains("A star marks the center"), "{resumed}");
        }
    }
}

#[test]
fn academy_vampirism_sees_in_darkness_and_resumes_without_color() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    for (name, has_darkvision) in [("ordinary", false), ("vampire", true)] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/academy-demo"), &pack);
        let save = if has_darkvision {
            fixture.replacen(
                "                features: [",
                "                features: [\n                    \"ww.feature.feat.vampirism\",",
                1,
            )
        } else {
            fixture.clone()
        };
        fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
        let arrival = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
        let stair = action_number(&arrival, "Take the service stair toward the practice ring.");
        let route = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{stair}\n:quit\n"),
        ));
        let look = action_number(&route, "Look into the dark alcove.");
        let observed = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{look}\n:quit\n"),
        ));
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
        if has_darkvision {
            assert!(
                observed.contains("Star plaque · shades of gray"),
                "{observed}"
            );
            assert!(resumed.contains("A star marks the center"), "{resumed}");
        } else {
            assert!(
                observed.contains("The darkness hides the subject."),
                "{observed}"
            );
            assert!(!resumed.contains("Star plaque"), "{resumed}");
        }
        assert!(!observed.contains("A blue star"), "{observed}");
        let examine = action_number(&resumed, "Examine the markings in the dark alcove.");
        let check = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{examine}\n:quit\n"),
        ));
        if has_darkvision {
            assert!(check.contains("mode:Disadvantage"), "{check}");
        } else {
            assert!(
                check.contains("the subject cannot be seen in this light"),
                "{check}"
            );
            assert!(!check.contains("DiceRolled"), "{check}");
        }
    }
}

#[test]
fn academy_detecting_traces_inspects_visible_auras_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    let save = fixture.replacen(
        "                features: [",
        "                features: [\n                    \"ww.feature.feat.detecting-traces\",",
        1,
    );
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
    let arrival = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    let stair = action_number(&arrival, "Take the service stair toward the practice ring.");
    let route = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{stair}\n:quit\n"),
    ));
    let sense = action_number(&route, "Concentrate to sense nearby magic.");
    let sensed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{sense}\n:quit\n"),
    ));
    assert!(sensed.contains("Magic sense · magic detected"), "{sensed}");
    assert!(!sensed.contains("Aura: Stair lantern"), "{sensed}");
    assert!(!sensed.contains("Hidden note"), "{sensed}");
    let inspect = action_number(&sensed, "Inspect the stair lantern's aura.");
    let inspected = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{inspect}\n:quit\n"),
    ));
    assert!(
        inspected.contains("Aura: Stair lantern · Charms"),
        "{inspected}"
    );
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(
        resumed.contains("Aura: Stair lantern · Charms"),
        "{resumed}"
    );
    let end = action_number(&resumed, "End your magic sense.");
    let ended = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{end}\n:quit\n"),
    ));
    assert!(ended.contains("Magic sense ended."), "{ended}");
    let after_end = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(
        !after_end.contains("Magic sense · magic detected"),
        "{after_end}"
    );
}

#[test]
fn academy_survivalist_travels_difficult_terrain_without_delay() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    for (name, feature, minutes) in [("ordinary", false, 120), ("survivalist", true, 60)] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/academy-demo"), &pack);
        let save = if feature {
            fixture.replacen("                features: [", "                features: [\n                    \"ww.feature.school.magizoology.survivalist\",", 1)
        } else {
            fixture.clone()
        };
        fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
        let map = transcript_stdout(&run_transcript(&pack, &settings, ":keys m\n:quit\n"));
        let route = map
            .lines()
            .find(|line| line.contains("Ash Grove") && line.contains("difficult terrain"))
            .unwrap_or_else(|| panic!("difficult route missing: {map}"));
        assert!(route.contains(&format!("{}m", minutes * 2)), "{route}");
        let choice = action_number(&map, "Ash Grove");
        let travel = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!(":keys m\n{choice}\n:keys n\n:quit\n"),
        ));
        assert!(
            travel.contains(&format!("ClockAdvanced(minutes:{minutes})")),
            "{travel}"
        );
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys m\n:quit\n"));
        assert!(resumed.contains("Journey active"), "{resumed}");
    }
}

#[test]
fn academy_crinus_muto_appearance_is_playable_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    let original =
        "                    known_spells: [\n                        \"ww.spell.accio\",";
    assert_eq!(fixture.matches(original).count(), 1);
    let save = fixture.replacen(
        original,
        "                    known_spells: [\n                        \"ww.spell.crinus-muto\",\n                        \"ww.spell.accio\",",
        1,
    );
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
    let cast = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p\n:keys z\n:confirm\n:back\n:keys L\n:confirm\n:type Silver hair with violet tips\n:confirm\n:keys c\n:quit\n",
    ));
    assert!(cast.contains("Spell cast resolved."), "{cast}");
    assert!(cast.contains("Silver hair with violet tips"), "{cast}");
    let save = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(
        save.contains("appearance_description: Some(\"Silver hair with violet tips\")"),
        "{save}"
    );
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(
        resumed.contains("Silver hair with violet tips"),
        "{resumed}"
    );
}

#[test]
fn academy_memory_potion_advantage_in_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    let inventory = "                inventory: [\n";
    let recipes = "            known_recipes: [],";
    let stacks = "                stacks: {},";
    let location = "            current_location: \"academy.location.grounds\",";
    for anchor in [inventory, recipes, stacks, location] {
        assert_eq!(fixture.matches(anchor).count(), 1);
    }
    let save = fixture
        .replacen(inventory, &format!("{inventory}                    \"ww.item.potioneers-kit\",\n"), 1)
        .replacen(recipes, "            known_recipes: [\"ww.recipe.memory-potion\"],", 1)
        .replacen(stacks, "                stacks: {\"ww.item.galanthus-nivalis\": 1, \"ww.item.sneezewort\": 1, \"ww.item.jobberknoll-feather\": 1},", 1)
        .replacen(location, "            current_location: \"academy.location.potions-laboratory\",", 1);
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
    let brewed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys b\n:confirm\n:back\n:quit\n",
    ));
    assert!(brewed.contains("CraftCompleted"), "{brewed}");
    let travel = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys m\n:confirm\n:keys n\n:keys m\n3\n:keys n\n:keys n\n:quit\n",
    ));
    assert!(
        travel.contains("TravelCompleted(location:\"academy.location.grounds\""),
        "{travel}"
    );
    let inventory = transcript_stdout(&run_transcript(&pack, &settings, ":keys I\n:quit\n"));
    let index = inventory
        .lines()
        .filter(|line| line.contains(" × "))
        .position(|line| line.contains("Memory Potion (carried)"))
        .unwrap_or_else(|| panic!("potion missing: {inventory}"));
    let keys = vec!["Down"; index].join(" ");
    let used = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys I\n:keys {keys}\n:confirm\n:back\n:quit\n"),
    ));
    assert!(used.contains("ItemTimedConditionApplied"), "{used}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(resumed.contains("Memory Potion"), "{resumed}");
    let exam = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys X\n:confirm\n:confirm\n:quit\n",
    ));
    assert!(exam.contains("Advantage"), "{exam}");
    let saved = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(saved.contains("ww.condition.memory-potion"));
}

#[test]
fn academy_draught_of_peace_removes_fear_in_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    let inventory = "                inventory: [\n";
    let recipes = "            known_recipes: [],";
    let stacks = "                stacks: {},";
    let location = "            current_location: \"academy.location.grounds\",";
    for anchor in [inventory, recipes, stacks, location] {
        assert_eq!(fixture.matches(anchor).count(), 1);
    }
    let journey = "                journey: None,";
    assert_eq!(fixture.matches(journey).count(), 1);
    let fixture = fixture.replacen(journey, "                timed_conditions: [(target: Player, condition: \"ww.condition.frightened\", rounds_remaining: 600)],\n                journey: None,", 1);
    let save = fixture
        .replacen(inventory, &format!("{inventory}                    \"ww.item.potioneers-kit\",\n"), 1)
        .replacen(recipes, "            known_recipes: [\"ww.recipe.draught-of-peace\"],", 1)
        .replacen(stacks, "                stacks: {\"ww.item.porcupine-quill\": 1, \"ww.item.powdered-moonstone\": 1, \"ww.item.syrup-of-hellebore\": 1},", 1)
        .replacen(location, "            current_location: \"academy.location.potions-laboratory\",", 1);
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
    let brewed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys b\n:confirm\n:back\n:quit\n",
    ));
    assert!(brewed.contains("CraftCompleted"), "{brewed}");
    let before = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(before.contains("Frightened (600 rounds)"), "{before}");
    let inventory = transcript_stdout(&run_transcript(&pack, &settings, ":keys I\n:quit\n"));
    let index = inventory
        .lines()
        .filter(|line| line.contains(" × "))
        .position(|line| line.contains("Draught of Peace (carried)"))
        .unwrap_or_else(|| panic!("potion missing: {inventory}"));
    let keys = vec!["Down"; index].join(" ");
    let used = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys I\n:keys {keys}\n:confirm\n:back\n:quit\n"),
    ));
    assert!(used.contains("ItemTimedConditionApplied"), "{used}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(resumed.contains("Draught of Peace"), "{resumed}");
    assert!(!resumed.contains("Frightened ("), "{resumed}");
    let saved = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(saved.contains("ww.condition.draught-of-peace"));
}

#[test]
fn academy_draught_counters_euphoria_in_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    let save = fixture
        .replacen("                inventory: [\n", "                inventory: [\n                    \"ww.item.potioneers-kit\",\n", 1)
        .replacen("            known_recipes: [],", "            known_recipes: [\"ww.recipe.draught-of-peace\", \"ww.recipe.elixir-to-induce-euphoria\"],", 1)
        .replacen("                stacks: {},", "                stacks: {\"ww.item.porcupine-quill\": 2, \"ww.item.powdered-moonstone\": 1, \"ww.item.syrup-of-hellebore\": 1, \"ww.item.peppermint\": 1, \"ww.item.shrivelfigs\": 1, \"ww.item.wormwood-infusion\": 1},", 1)
        .replacen("            current_location: \"academy.location.grounds\",", "            current_location: \"academy.location.potions-laboratory\",", 1)
        .replacen("                journey: None,", "                timed_conditions: [(target: Player, condition: \"ww.condition.elixir-to-induce-euphoria\", rounds_remaining: 600)],\n                journey: None,", 1);
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
    let brewed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys b\n:confirm\n:keys Down\n:confirm\n:back\n:quit\n",
    ));
    assert_eq!(brewed.matches("CraftCompleted").count(), 2, "{brewed}");
    let use_potion = |title: &str| {
        let inventory = transcript_stdout(&run_transcript(&pack, &settings, ":keys I\n:quit\n"));
        let index = inventory
            .lines()
            .filter(|line| line.contains(" × "))
            .position(|line| line.contains(&format!("{title} (carried)")))
            .unwrap_or_else(|| panic!("potion missing: {inventory}"));
        let keys = vec!["Down"; index].join(" ");
        transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!(":keys I\n:keys {keys}\n:confirm\n:back\n:quit\n"),
        ))
    };
    assert!(use_potion("Draught of Peace").contains("ItemTimedConditionApplied"));
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(resumed.contains("Draught of Peace"), "{resumed}");
    assert!(
        !resumed.contains("Elixir to Induce Euphoria ("),
        "{resumed}"
    );
    let blocked = use_potion("Elixir to Induce Euphoria");
    assert!(blocked.contains("had no effect"), "{blocked}");
}

#[test]
fn academy_strengthening_solution_projects_and_resumes_in_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    let inventory = "                inventory: [\n";
    let recipes = "            known_recipes: [],";
    let stacks = "                stacks: {},";
    let location = "            current_location: \"academy.location.grounds\",";
    for anchor in [inventory, recipes, stacks, location] {
        assert_eq!(fixture.matches(anchor).count(), 1);
    }
    let save = fixture
        .replacen(inventory, &format!("{inventory}                    \"ww.item.potioneers-kit\",\n"), 1)
        .replacen(recipes, "            known_recipes: [\"ww.recipe.strengthening-solution\"],", 1)
        .replacen(stacks, "                stacks: {\"ww.item.reem-blood\": 1, \"ww.item.fanged-geranium-fangs\": 1, \"ww.item.salamander-blood\": 1},", 1)
        .replacen(location, "            current_location: \"academy.location.potions-laboratory\",", 1);
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
    let brewed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys b\n:confirm\n:back\n:quit\n",
    ));
    assert!(brewed.contains("CraftCompleted"), "{brewed}");
    let inventory = transcript_stdout(&run_transcript(&pack, &settings, ":keys I\n:quit\n"));
    let index = inventory
        .lines()
        .filter(|line| line.contains(" × "))
        .position(|line| line.contains("Strengthening Solution (carried)"))
        .unwrap_or_else(|| panic!("potion missing: {inventory}"));
    let keys = vec!["Down"; index].join(" ");
    let used = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys I\n:keys {keys}\n:confirm\n:back\n:quit\n"),
    ));
    assert!(used.contains("ItemTimedConditionApplied"), "{used}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(resumed.contains("Strengthening Solution"), "{resumed}");
    assert!(resumed.contains("STR 21 (+5)"), "{resumed}");
    let saved = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(saved.contains("ww.condition.strengthening-solution"));
}

#[test]
fn academy_befuddlement_draught_projects_and_resumes_in_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    let inventory = "                inventory: [\n";
    let recipes = "            known_recipes: [],";
    let stacks = "                stacks: {},";
    let location = "            current_location: \"academy.location.grounds\",";
    for anchor in [inventory, recipes, stacks, location] {
        assert_eq!(fixture.matches(anchor).count(), 1);
    }
    let save = fixture
        .replacen(inventory, &format!("{inventory}                    \"ww.item.potioneers-kit\",\n"), 1)
        .replacen(recipes, "            known_recipes: [\"ww.recipe.befuddlement-draught\"],", 1)
        .replacen(stacks, "                stacks: {\"ww.item.lovage\": 1, \"ww.item.scurvy-grass\": 1, \"ww.item.sneezewort\": 1},", 1)
        .replacen(location, "            current_location: \"academy.location.potions-laboratory\",", 1);
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
    let brewed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys b\n:confirm\n:back\n:quit\n",
    ));
    assert!(brewed.contains("CraftCompleted"), "{brewed}");
    let travel = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys m\n:confirm\n:keys n\n:keys m\n3\n:keys n\n:keys n\n:quit\n",
    ));
    assert!(
        travel.contains("TravelCompleted(location:\"academy.location.grounds\""),
        "{travel}"
    );
    let inventory = transcript_stdout(&run_transcript(&pack, &settings, ":keys I\n:quit\n"));
    let index = inventory
        .lines()
        .filter(|line| line.contains(" × "))
        .position(|line| line.contains("Befuddlement Draught (carried)"))
        .unwrap_or_else(|| panic!("potion missing: {inventory}"));
    let keys = vec!["Down"; index].join(" ");
    let used = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys I\n:keys {keys}\n:confirm\n:back\n:quit\n"),
    ));
    assert!(used.contains("ItemTimedConditionApplied"), "{used}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(resumed.contains("Befuddlement Draught"), "{resumed}");
    let exam = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys X\n:confirm\n:confirm\n:quit\n",
    ));
    assert!(exam.contains("Disadvantage"), "{exam}");
    let saved = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(saved.contains("ww.condition.befuddlement-draught"));
}

#[test]
fn academy_elixir_to_induce_euphoria_projects_and_resumes_in_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    let inventory = "                inventory: [\n";
    let recipes = "            known_recipes: [],";
    let stacks = "                stacks: {},";
    let location = "            current_location: \"academy.location.grounds\",";
    for anchor in [inventory, recipes, stacks, location] {
        assert_eq!(fixture.matches(anchor).count(), 1);
    }
    let save = fixture
        .replacen(inventory, &format!("{inventory}                    \"ww.item.potioneers-kit\",\n"), 1)
        .replacen(recipes, "            known_recipes: [\"ww.recipe.elixir-to-induce-euphoria\"],", 1)
        .replacen(stacks, "                stacks: {\"ww.item.peppermint\": 1, \"ww.item.shrivelfigs\": 1, \"ww.item.wormwood-infusion\": 1, \"ww.item.porcupine-quill\": 1},", 1)
        .replacen(location, "            current_location: \"academy.location.potions-laboratory\",", 1)
        .replacen(
            "active_scene: \"academy.scene.arrival\"",
            "active_scene: \"academy.scene.actor-rehearsal\"",
            1,
        );
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
    let brewed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys b\n:confirm\n:back\n:quit\n",
    ));
    assert!(brewed.contains("CraftCompleted"), "{brewed}");
    let inventory = transcript_stdout(&run_transcript(&pack, &settings, ":keys I\n:quit\n"));
    let index = inventory
        .lines()
        .filter(|line| line.contains(" × "))
        .position(|line| line.contains("Elixir to Induce Euphoria (carried)"))
        .unwrap_or_else(|| panic!("potion missing: {inventory}"));
    let keys = vec!["Down"; index].join(" ");
    let used = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys I\n:keys {keys}\n:confirm\n:back\n:quit\n"),
    ));
    assert!(used.contains("ItemTimedConditionApplied"), "{used}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(resumed.contains("Elixir to Induce Euphoria"), "{resumed}");
    let check = transcript_stdout(&run_transcript(&pack, &settings, "1\n:quit\n"));
    assert!(check.contains("Disadvantage"), "{check}");
    let saved = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(saved.contains("ww.condition.elixir-to-induce-euphoria"));
}

#[test]
fn academy_baruffios_elixir_counters_and_advantages_in_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    let location = "            current_location: \"academy.location.grounds\",";
    let journey = "                journey: None,";
    assert_eq!(fixture.matches(location).count(), 1);
    assert_eq!(fixture.matches(journey).count(), 1);
    let save = fixture
        .replacen(location, "            current_location: \"academy.location.lantern-row\",", 1)
        .replacen(journey, &format!("                timed_conditions: [(target: Player, condition: \"ww.condition.befuddlement-draught\", rounds_remaining: 600)],\n{journey}"), 1);
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();

    let shop = transcript_stdout(&run_transcript(&pack, &settings, ":keys S\n:quit\n"));
    let product = shop
        .lines()
        .filter(|line| line.contains("(stock:"))
        .position(|line| line.contains("Baruffio’s Brain Elixir"))
        .unwrap_or_else(|| panic!("elixir missing from shop: {shop}"));
    let keys = vec!["Down"; product].join(" ");
    let bought = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys S\n:keys {keys}\n:confirm\n:confirm\n:back\n:quit\n"),
    ));
    assert!(bought.contains("ItemPurchased"), "{bought}");
    let inventory = transcript_stdout(&run_transcript(&pack, &settings, ":keys I\n:quit\n"));
    let item = inventory
        .lines()
        .filter(|line| line.contains(" × "))
        .position(|line| line.contains("Baruffio’s Brain Elixir (carried)"))
        .unwrap_or_else(|| panic!("elixir missing from inventory: {inventory}"));
    let keys = vec!["Down"; item].join(" ");
    let used = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys I\n:keys {keys}\n:confirm\n:back\n10\n:quit\n"),
    ));
    assert!(
        used.contains("ItemTimedConditionApplied")
            && used.contains("ww.condition.befuddlement-draught"),
        "{used}"
    );
    assert!(
        used.contains("AbilityCheckRolled(ability:Intelligence") && used.contains("mode:Advantage"),
        "{used}"
    );
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(resumed.contains("Baruffio’s Brain Elixir ("), "{resumed}");
    assert!(!resumed.contains("Befuddlement Draught ("), "{resumed}");
}

#[test]
fn academy_wit_sharpening_brews_counters_and_resumes_in_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    let inventory = "                inventory: [\n";
    let recipes = "            known_recipes: [],";
    let stacks = "                stacks: {},";
    let location = "            current_location: \"academy.location.grounds\",";
    for anchor in [inventory, recipes, stacks, location] {
        assert_eq!(fixture.matches(anchor).count(), 1);
    }
    let save = fixture
        .replacen(inventory, &format!("{inventory}                    \"ww.item.potioneers-kit\",\n"), 1)
        .replacen(recipes, "            known_recipes: [\"ww.recipe.wit-sharpening-potion\"],", 1)
        .replacen(stacks, "                stacks: {\"ww.item.runespoor-eggs\": 1, \"ww.item.newt-spleen\": 1, \"ww.item.powdered-dragon-claw\": 1, \"ww.item.powdered-scarab-beetle\": 1, \"ww.item.sloth-brain\": 1},", 1)
        .replacen(location, "            current_location: \"academy.location.potions-laboratory\",", 1);
    let save = save.replacen(
        "                journey: None,",
        "                timed_conditions: [(target: Player, condition: \"ww.condition.befuddlement-draught\", rounds_remaining: 600)],\n                journey: None,",
        1,
    );
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
    let brewed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys b\n:confirm\n:back\n:quit\n",
    ));
    assert!(brewed.contains("CraftCompleted"), "{brewed}");
    let inventory = transcript_stdout(&run_transcript(&pack, &settings, ":keys I\n:quit\n"));
    let index = inventory
        .lines()
        .filter(|line| line.contains(" × "))
        .position(|line| line.contains("Wit-Sharpening Potion (carried)"))
        .unwrap_or_else(|| panic!("potion missing: {inventory}"));
    let keys = vec!["Down"; index].join(" ");
    let used = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys I\n:keys {keys}\n:confirm\n:back\n:quit\n"),
    ));
    assert!(used.contains("ItemTimedConditionApplied"), "{used}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(resumed.contains("Wit-Sharpening Potion"), "{resumed}");
    assert!(!resumed.contains("Befuddlement Draught ("), "{resumed}");
    let saved = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(saved.contains("ww.condition.wit-sharpening-potion"));
}

#[test]
fn academy_fire_protection_brews_and_persists_in_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    let inventory = "                inventory: [\n";
    let recipes = "            known_recipes: [],";
    let stacks = "                stacks: {},";
    let location = "            current_location: \"academy.location.grounds\",";
    for anchor in [inventory, recipes, stacks, location] {
        assert_eq!(fixture.matches(anchor).count(), 1);
    }
    let save = fixture
        .replacen(inventory, &format!("{inventory}                    \"ww.item.potioneers-kit\",\n"), 1)
        .replacen(recipes, "            known_recipes: [\"ww.recipe.fire-protection-potion\"],", 1)
        .replacen(stacks, "                stacks: {\"ww.item.bursting-mushroom\": 1, \"ww.item.wartcap-powder\": 1, \"ww.item.salamander-blood\": 1},", 1)
        .replacen(location, "            current_location: \"academy.location.potions-laboratory\",", 1);
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
    let brewed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys b\n:confirm\n:back\n:quit\n",
    ));
    assert!(brewed.contains("CraftCompleted"), "{brewed}");
    let inventory = transcript_stdout(&run_transcript(&pack, &settings, ":keys I\n:quit\n"));
    let index = inventory
        .lines()
        .filter(|line| line.contains(" × "))
        .position(|line| line.contains("Fire Protection Potion (carried)"))
        .unwrap_or_else(|| panic!("potion missing: {inventory}"));
    let keys = vec!["Down"; index].join(" ");
    let used = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys I\n:keys {keys}\n:confirm\n:back\n:quit\n"),
    ));
    assert!(used.contains("ItemTimedConditionApplied"), "{used}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(resumed.contains("Fire Protection Potion"), "{resumed}");
    let saved = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(saved.contains("ww.condition.fire-protection-potion"));
}

#[test]
fn academy_wiggenweld_brews_and_removes_spell_sleep_in_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let mut fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    let known = "                    known_spells: [\n";
    let prepared = "                    prepared_spells: [\n                        \"ww.spell.arresto-momentum\",";
    assert_eq!(fixture.matches(known).count(), 2);
    assert_eq!(fixture.matches(prepared).count(), 2);
    fixture = fixture.replace(
        known,
        &format!("{known}                        \"ww.spell.stupefy\",\n"),
    );
    fixture = fixture.replace(
        prepared,
        "                    prepared_spells: [\n                        \"ww.spell.stupefy\",",
    );
    let inventory = "                inventory: [\n";
    let recipes = "            known_recipes: [],";
    let stacks = "                stacks: {},";
    let location = "            current_location: \"academy.location.grounds\",";
    for anchor in [inventory, recipes, stacks, location] {
        assert_eq!(fixture.matches(anchor).count(), 1);
    }
    let save = fixture
        .replacen(inventory, &format!("{inventory}                    \"ww.item.potioneers-kit\",\n"), 1)
        .replacen(recipes, "            known_recipes: [\"ww.recipe.wiggenweld-potion\"],", 1)
        .replacen(stacks, "                stacks: {\"ww.item.wiggentree-bark\": 1, \"ww.item.honeywater\": 1, \"ww.item.asphodel-root-powder\": 1},", 1)
        .replacen(location, "            current_location: \"academy.location.potions-laboratory\",", 1);
    let save_path = pack.join(".storyforge-save.ron");
    fs::write(&save_path, save).unwrap();
    let brewed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys b\n:confirm\n:back\n:quit\n",
    ));
    assert!(brewed.contains("CraftCompleted"), "{brewed}");
    let stair = action_number(&brewed, "Take the service stair toward the practice ring.");
    let route = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{stair}\n:quit\n"),
    ));
    let practice = action_number(&route, "Practice with the recovery partner.");
    let _ = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{practice}\n:quit\n"),
    ));
    let cast = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p\n:keys z\n:confirm\n:back\n:quit\n",
    ));
    assert!(cast.contains("Opponent gained Unconscious"), "{cast}");
    let inventory = transcript_stdout(&run_transcript(&pack, &settings, ":keys I\n:quit\n"));
    let index = inventory
        .lines()
        .filter(|line| line.contains(" × "))
        .position(|line| line.contains("Wiggenweld Potion (carried)"))
        .unwrap_or_else(|| panic!("potion missing: {inventory}"));
    let keys = vec!["Down"; index].join(" ");
    let used = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys I\n:keys {keys}\n:confirm\n:quit\n"),
    ));
    assert!(used.contains("ItemConditionRemoved"), "{used}");
    assert!(used.contains("Used Wiggenweld Potion to remove"), "{used}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys I\n:quit\n"));
    assert!(
        !resumed.contains("Wiggenweld Potion (carried)"),
        "{resumed}"
    );
}

#[test]
fn academy_wound_cleaning_potion_brews_and_stabilizes_in_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    let inventory = "                inventory: [\n";
    let recipes = "            known_recipes: [],";
    let stacks = "                stacks: {},";
    let location = "            current_location: \"academy.location.grounds\",";
    for anchor in [inventory, recipes, stacks, location] {
        assert_eq!(fixture.matches(anchor).count(), 1);
    }
    let save = fixture
        .replacen(inventory, &format!("{inventory}                    \"ww.item.potioneers-kit\",\n"), 1)
        .replacen(recipes, "            known_recipes: [\"ww.recipe.wound-cleaning-potion\"],", 1)
        .replacen(stacks, "                stacks: {\"ww.item.star-grass\": 1, \"ww.item.vervain-infusion\": 1, \"ww.item.staghorn-mushroom\": 1, \"ww.item.spirit-of-myrrh\": 1},", 1)
        .replacen(location, "            current_location: \"academy.location.potions-laboratory\",", 1);
    let save_path = pack.join(".storyforge-save.ron");
    fs::write(&save_path, save).unwrap();
    let brewed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys b\n:confirm\n:back\n:quit\n",
    ));
    assert!(brewed.contains("CraftCompleted"), "{brewed}");
    assert!(
        fs::read_to_string(&save_path)
            .unwrap()
            .contains("charges: Some(10)")
    );
    let stair = action_number(&brewed, "Take the service stair toward the practice ring.");
    let route = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{stair}\n:quit\n"),
    ));
    let practice = action_number(&route, "Practice Riddikulus against a boggart.");
    let _ = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{practice}\n:quit\n"),
    ));
    // Seed a downed opponent in this disposable save to exercise the item action.
    let duel = fs::read_to_string(&save_path)
        .unwrap()
        .replace("\r\n", "\n");
    let start = duel.rfind("            combat: Some((").unwrap();
    let (prefix, combat) = duel.split_at(start);
    let mut combat = combat.to_owned();
    for (before, after) in [
        (
            "\n                enemy_hp: 16,",
            "\n                enemy_hp: 0,",
        ),
        (
            "\n                enemy_life_state: Some(Conscious),",
            "\n                enemy_life_state: Some(Downed),",
        ),
        (
            "\n                        distance_feet: 20,",
            "\n                        distance_feet: 5,",
        ),
    ] {
        assert_eq!(combat.matches(before).count(), 1);
        combat = combat.replacen(before, after, 1);
    }
    fs::write(&save_path, format!("{prefix}{combat}")).unwrap();
    let inventory = transcript_stdout(&run_transcript(&pack, &settings, ":keys I\n:quit\n"));
    let index = inventory
        .lines()
        .filter(|line| line.contains(" × "))
        .position(|line| line.contains("Wound-Cleaning Potion (carried)"))
        .unwrap_or_else(|| panic!("potion missing: {inventory}"));
    let keys = vec!["Down"; index].join(" ");
    let used = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys I\n:keys {keys}\n:confirm\n:quit\n"),
    ));
    assert!(
        used.contains("ItemStabilized"),
        "selected row {index}\n{inventory}\n{used}"
    );
    assert!(used.contains("9 doses remain"), "{used}");
    assert!(used.contains("CombatEnded(outcome:Victory"), "{used}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys I\n:quit\n"));
    assert!(resumed.contains("Wound-Cleaning Potion"), "{resumed}");
    assert!(
        fs::read_to_string(save_path)
            .unwrap()
            .contains("charges: Some(9)")
    );
}

#[test]
fn academy_riddikulus_transforms_a_boggart_in_terminal_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let mut save =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    for field in ["known_spells", "prepared_spells"] {
        let anchor = format!("                    {field}: [\n");
        assert_eq!(save.matches(&anchor).count(), 2);
        save = save.replace(
            &anchor,
            &format!("{anchor}                        \"ww.spell.riddikulus\",\n"),
        );
    }
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
    let opening = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    let stair = action_number(&opening, "Take the service stair toward the practice ring.");
    let route = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{stair}\n:quit\n"),
    ));
    let practice = action_number(&route, "Practice Riddikulus against a boggart.");
    let _ = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{practice}\n:quit\n"),
    ));
    let cast = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p\n:keys z\n:confirm\n:back\n:quit\n",
    ));
    assert!(
        cast.contains("Opponent gained Comical form (until restored)"),
        "{cast}"
    );
    assert!(
        cast.contains("Boggart: Comical form (until restored)"),
        "{cast}"
    );
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(
        resumed.contains("Boggart: Comical form (until restored)"),
        "{resumed}"
    );
}

#[test]
fn academy_disguise_inspection_uses_an_observer_action_in_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    let original =
        "                    known_spells: [\n                        \"ww.spell.accio\",";
    assert_eq!(fixture.matches(original).count(), 1);
    let first_feature =
        "                features: [\n                    \"ww.feature.feat.remarkable-aim\",";
    assert_eq!(fixture.matches(first_feature).count(), 1);
    let save = fixture
        .replacen(original, "                    known_spells: [\n                        \"ww.spell.crinus-muto\",\n                        \"ww.spell.accio\",", 1)
        .replacen(
            first_feature,
            "                features: [\n                    \"ww.feature.feat.keen-mind\",\n                    \"ww.feature.feat.remarkable-aim\",",
            1,
        );
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
    let story = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p\n:keys z\n:confirm\n:back\n:keys L\n:confirm\n:type An unfamiliar white beard\n:confirm\n:quit\n",
    ));
    let stair = action_number(&story, "Take the service stair toward the practice ring.");
    let route = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{stair}\n:quit\n"),
    ));
    let study = action_number(&route, "Visit Iren's disguise study.");
    let scene = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{study}\n:quit\n"),
    ));
    let inspect = action_number(&scene, "Ask Iren to inspect your drastic change.");
    let result = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{inspect}\n:quit\n"),
    ));
    assert!(
        result.contains("Iren inspects your disguise. Investigation"),
        "{result}"
    );
    let save = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(save.contains("DisguiseInspected"), "{save}");
    let resumed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys l\n:keys Left\n:quit\n",
    ));
    assert!(resumed.contains("Disguise inspection · Iren"), "{resumed}");
    assert!(resumed.contains("Investigation"), "{resumed}");
    let sheet = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(sheet.contains("An unfamiliar white beard"), "{sheet}");
}

#[test]
fn academy_survivalist_rerolls_hit_dice_in_terminal_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/academy-revelio-cipher.ron").replace("\r\n", "\n");
    assert!(fixture.contains("rng_seed: 42,"));
    let save = fixture
        .replacen("rng_seed: 42,", "rng_seed: 1,", 1)
        .replacen("                features: [", "                features: [\n                    \"ww.feature.school.magizoology.survivalist\",", 1)
        .replacen("                hp: 49,", "                hp: 1,", 1)
        .replacen("\"core.resource.hit_points\": (\n                        current: 49,", "\"core.resource.hit_points\": (\n                        current: 1,", 1);
    fs::write(pack.join(".storyforge-save.ron"), save).unwrap();
    let rest = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys R\n1\n1\n1\n1\n1\n:keys R\n:quit\n",
    ));
    assert!(rest.contains("Hit Die Reroll"), "{rest}");
    assert!(rest.contains("ShortRested"), "{rest}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(resumed.contains("Survivalist"), "{resumed}");
}

#[test]
fn academy_durable_spends_hit_dice_in_terminal_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let route = pack.join("scenes/route-found.ron");
    let source = fs::read_to_string(&route).unwrap();
    fs::write(
        route,
        source
            .replacen("enemy_attack_bonus: 2", "enemy_attack_bonus: 100", 1)
            .replacen("escape_dc: 13", "escape_dc: 1", 1),
    )
    .unwrap();
    let number = |output: &str, label: &str| {
        output
            .lines()
            .find_map(|line| {
                let (number, value) = line.trim().split_once(". ")?;
                value
                    .starts_with(label)
                    .then(|| number.parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or_else(|| panic!("{label} missing: {output}"))
    };
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}21\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n"
    );
    let arrival = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    let stair = number(&arrival, "Take the service stair toward the practice ring.");
    let route = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{stair}\n:quit\n"),
    ));
    let ring = number(&route, "Step into the practice ring.");
    let duel = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{ring}\n:quit\n"),
    ));
    let cast = number(&duel, "Cast cantrip");
    let damaged = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{cast}\n:quit\n"),
    ));
    assert!(
        damaged.contains("CombatDamageApplied(target:Player"),
        "{damaged}"
    );
    let escape = number(&damaged, "Attempt escape");
    let escaped = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{escape}\n:quit\n"),
    ));
    assert!(escaped.contains("A Narrow Escape"), "{escaped}");
    let rest = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys R\n1\n:keys R\n:quit\n",
    ));
    assert!(rest.contains("Roll a d10 Hit Die"), "{rest}");
    assert!(
        rest.contains("ShortRestHitDieSpent") && rest.contains("ShortRested"),
        "{rest}"
    );
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(resumed.contains("Durable"), "{resumed}");
}

#[test]
fn academy_dungeon_delver_finds_doors_and_resists_traps() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let number = |output: &str, label: &str| {
        output
            .lines()
            .find_map(|line| {
                let (number, value) = line.trim().split_once(". ")?;
                value
                    .starts_with(label)
                    .then(|| number.parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or_else(|| panic!("{label} missing: {output}"))
    };
    for (name, feat, delver, damage) in [("delver", 20, true, 4), ("other", 4, false, 8)] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/academy-demo"), &pack);
        let route = pack.join("scenes/route-found.ron");
        let source = fs::read_to_string(&route).unwrap();
        let anchor = "encounter_id: \"academy.encounter.rain-wraith\",";
        assert_eq!(source.matches(anchor).count(), 1);
        let trap = r#"battlefield: Some((cover_areas: [], tactics: Some((
            hazards: [(id: "academy.hazard.practice-trap", warning: "A practice trap guards the floor",
                start: 0, end: 5, duration_rounds: 5, save_ability: "core.ability.dexterity", save_dc: 30,
                damage: 8, half_on_save: true, disabled_by: "academy.interaction.trap-switch", is_trap: true)],
            interactables: [(id: "academy.interaction.trap-switch", title: "Disable the practice trap", position: 0, range_feet: 5)],
            objectives: [],
        )))),
        "#;
        fs::write(
            route,
            source
                .replacen(anchor, &format!("{trap}{anchor}"), 1)
                .replacen("enemy_attack_bonus: 2", "enemy_attack_bonus: -20", 1)
                .replacen("escape_dc: 13", "escape_dc: 99", 1),
        )
        .unwrap();
        let prefix = "1\n".repeat(9);
        let creation = format!(
            "{prefix}{feat}\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n"
        );
        let arrival = transcript_stdout(&run_transcript(&pack, &settings, &creation));
        let search = number(&arrival, "Search the gate for a hidden door.");
        let searched = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{search}\n:quit\n"),
        ));
        assert_eq!(searched.contains("mode:Advantage"), delver, "{searched}");
        let route = if searched.contains("A Narrow Route") {
            searched
        } else {
            let stair = number(
                &searched,
                "Take the service stair toward the practice ring.",
            );
            transcript_stdout(&run_transcript(
                &pack,
                &settings,
                &format!("{stair}\n:quit\n"),
            ))
        };
        let ring = number(&route, "Step into the practice ring.");
        let duel = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{ring}\n:quit\n"),
        ));
        let escape = number(&duel, "Attempt escape");
        let trap = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{escape}\n:quit\n"),
        ));
        assert!(
            trap.contains(&format!(
                "CombatDamageApplied(target:Player,amount:{damage},"
            )),
            "{trap}"
        );
        assert_eq!(trap.contains("mode:Advantage"), delver, "{trap}");
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
        assert!(resumed.contains("Duel, round 2"), "{resumed}");
    }
}

#[test]
fn academy_observant_passive_checks_and_lip_reading_survive_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let number = |output: &str, label: &str| {
        output.lines().find_map(|line| {
            let (number, value) = line.trim().split_once(". ")?;
            value
                .starts_with(label)
                .then(|| number.parse::<usize>().ok())
                .flatten()
        })
    };
    for (name, feat, observant) in [("observant", 19, true), ("other", 4, false)] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/academy-demo"), &pack);
        let prefix = "1\n".repeat(9);
        let adjustments = if observant { "2\n2\n" } else { "2\n" };
        let creation = format!(
            "{prefix}{feat}\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n{adjustments}1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n"
        );
        let arrival = transcript_stdout(&run_transcript(&pack, &settings, &creation));
        let watch = number(&arrival, "Watch the prefect for a silent signal.")
            .unwrap_or_else(|| panic!("{arrival}"));
        let watched = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{watch}\n:quit\n"),
        ));
        assert_eq!(
            number(&watched, "Read the prefect's lips.").is_some(),
            observant,
            "{watched}"
        );
        if observant {
            let read = number(&watched, "Read the prefect's lips.").unwrap();
            let understood = transcript_stdout(&run_transcript(
                &pack,
                &settings,
                &format!("{read}\n:quit\n"),
            ));
            assert!(understood.contains("A Signal Understood"), "{understood}");
        } else {
            let check = number(&watched, "Keep watch for the prefect's hand signal.").unwrap();
            let result = transcript_stdout(&run_transcript(
                &pack,
                &settings,
                &format!("{check}\n:quit\n"),
            ));
            assert!(result.contains("PassiveAbilityCheckResolved"), "{result}");
            assert!(!result.contains("Event: DiceRolled"), "{result}");
        }
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
        assert!(
            resumed.contains("A Signal Understood")
                || resumed.contains("Rain Gate")
                || resumed.contains("prefect"),
            "{resumed}"
        );
    }
}

#[test]
fn academy_athlete_choices_and_five_foot_standing_cost_play_in_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let route = pack.join("scenes/route-found.ron");
    let source = fs::read_to_string(&route).unwrap();
    let anchor = "encounter_id: \"academy.encounter.rain-wraith\",";
    assert_eq!(source.matches(anchor).count(), 1);
    let hazard = r#"battlefield: Some((cover_areas: [], tactics: Some((
        hazards: [(id: "academy.hazard.balance-ward", warning: "A balance ward knocks you prone",
            start: 0, end: 5, duration_rounds: 5, save_ability: "core.ability.dexterity", save_dc: 30,
            damage: 0, half_on_save: false, disabled_by: "academy.interaction.balance-switch",
            magical_condition: Some((condition: "ww.condition.petrificus-prone", rounds: 4)))],
        interactables: [(id: "academy.interaction.balance-switch", title: "Disable the balance ward", position: 0, range_feet: 5)],
        objectives: [],
    )))),
    "#;
    fs::write(
        route,
        source
            .replacen(anchor, &format!("{hazard}{anchor}"), 1)
            .replacen("enemy_attack_bonus: 2", "enemy_attack_bonus: -20", 1)
            .replacen("escape_dc: 13", "escape_dc: 99", 1),
    )
    .unwrap();
    let prefix = "1\n".repeat(9);
    let initial = format!(
        "{prefix}18\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n:quit\n"
    );
    let choices = transcript_stdout(&run_transcript(&pack, &settings, &initial));
    let adjustment = choices.rsplit("Character creation").next().unwrap();
    assert!(
        adjustment.contains("Strength — Assign a pack-granted increase"),
        "{choices}"
    );
    assert!(
        adjustment.contains("Dexterity — Assign a pack-granted increase"),
        "{choices}"
    );
    assert!(
        !adjustment.contains("Wisdom — Assign a pack-granted increase"),
        "{choices}"
    );
    let finish = "2\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n4\n1\n:quit\n";
    let entered = transcript_stdout(&run_transcript(&pack, &settings, finish));
    assert!(entered.contains("Duel, round"), "{entered}");
    let number = |output: &str, label: &str| {
        output
            .lines()
            .find_map(|line| {
                let (number, value) = line.trim().split_once(". ")?;
                (value == label)
                    .then(|| number.parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or_else(|| panic!("{label} missing: {output}"))
    };
    let prone = if entered.contains("Stand up (5 ft)") {
        entered
    } else {
        let escape = number(&entered, "Attempt escape");
        transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{escape}\n:quit\n"),
        ))
    };
    assert!(prone.contains("Stand up (5 ft)"), "{prone}");
    let stand = number(&prone, "Stand up (5 ft)");
    let stood = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{stand}\n:quit\n"),
    ));
    assert!(
        stood.contains("CombatStoodUp") && stood.contains("movement_spent_feet:5"),
        "{stood}"
    );
}

#[test]
fn academy_athlete_climbs_with_full_movement_in_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    {
        let (name, feat, destination) = ("athlete", 18, 5);
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/academy-demo"), &pack);
        let route = pack.join("scenes/route-found.ron");
        let source = fs::read_to_string(&route).unwrap();
        let anchor = "encounter_id: \"academy.encounter.rain-wraith\",";
        assert_eq!(source.matches(anchor).count(), 1);
        let start = source.find(anchor).unwrap();
        let movement = start + source[start..].find("movement: Some((").unwrap();
        let mut scene = source;
        scene.insert_str(
            movement + "movement: Some((".len(),
            "environment: Climbing, ",
        );
        fs::write(route, scene).unwrap();
        let prefix = "1\n".repeat(9);
        let creation = format!(
            "{prefix}{feat}\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n:quit\n"
        );
        run_transcript(&pack, &settings, &creation);
        let entered = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            "2\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n4\n1\n:quit\n",
        ));
        assert!(
            entered.contains(&format!("Move closer (to {destination} ft)")),
            "{entered}"
        );
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, "1\n:quit\n"));
        assert!(
            resumed.contains(&format!("Move closer (to {destination} ft)")),
            "{resumed}"
        );
    }
}

#[test]
fn academy_actor_rehearsal_is_available_and_survives_terminal_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    for (name, feat, actor) in [("actor", 17, true), ("other", 4, false)] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/academy-demo"), &pack);
        let prefix = "1\n".repeat(9);
        let creation = format!(
            "{prefix}{feat}\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:quit\n"
        );
        let output = transcript_stdout(&run_transcript(&pack, &settings, &creation));
        let choice = output.lines().find_map(|line| {
            let (number, label) = line.trim().split_once(". ")?;
            label
                .starts_with("Rehearse the prefect's voice.")
                .then(|| number.parse::<usize>().ok())
                .flatten()
        });
        assert_eq!(choice.is_some(), actor, "{output}");
        if let Some(choice) = choice {
            let entered = transcript_stdout(&run_transcript(
                &pack,
                &settings,
                &format!("{choice}\n:quit\n"),
            ));
            assert!(entered.contains("A Familiar Voice"), "{entered}");
            let resumed = transcript_stdout(&run_transcript(&pack, &settings, "1\n:quit\n"));
            assert!(resumed.contains("Impersonate the prefect"), "{resumed}");
            assert!(resumed.contains("A Familiar Voice"), "{resumed}");
            assert!(resumed.contains("DiceRolled"), "{resumed}");
            assert!(resumed.contains("Advantage"), "{resumed}");
            assert!(
                resumed.contains("A Narrow Route") || resumed.contains("No Way Through"),
                "{resumed}"
            );
        }
    }
}

#[test]
fn academy_tough_increases_hit_points_and_survives_terminal_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let mut maxima = Vec::new();
    for (name, feat) in [("tough", 4), ("baseline", 3)] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/academy-demo"), &pack);
        let prefix = "1\n".repeat(9);
        let creation = format!(
            "{prefix}{feat}\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:keys c\n:quit\n"
        );
        let sheet = transcript_stdout(&run_transcript(&pack, &settings, &creation));
        let maximum = |output: &str| {
            output
                .lines()
                .find_map(|line| {
                    let (_, max) = line.strip_prefix("Health: ")?.split_once('/')?;
                    max.trim().parse::<i32>().ok()
                })
                .unwrap_or_else(|| panic!("Health missing: {output}"))
        };
        let hp = maximum(&sheet);
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
        assert_eq!(maximum(&resumed), hp);
        maxima.push(hp);
    }
    assert_eq!(maxima[0], maxima[1] + 2);
}

#[test]
fn academy_skilled_choices_and_tool_proficiency_survive_terminal_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);

    let prefix = "1\n".repeat(9);
    let choices = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{prefix}16\n1\n2\n:quit\n"),
    ));
    assert!(
        choices.contains("Character creation: Skilled Proficiencies"),
        "{choices}"
    );
    let tool = choices
        .lines()
        .find_map(|line| {
            let (number, label) = line.split_once(". ")?;
            label
                .starts_with("Potioneer's Kit")
                .then(|| number.parse::<usize>().ok())
                .flatten()
        })
        .expect("the pack should offer the Potioneer's Kit");
    let creation = format!(
        "1\n2\n{tool}\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n:keys c\n:quit\n"
    );
    let sheet = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    assert!(sheet.contains("Character · Mira"), "{sheet}");
    assert!(sheet.contains("Tool Proficiencies:"), "{sheet}");
    assert!(sheet.contains("Potioneer's Kit"), "{sheet}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(resumed.contains("Tool Proficiencies:"), "{resumed}");
    assert!(resumed.contains("Potioneer's Kit"), "{resumed}");
}

#[test]
fn academy_remarkable_aim_changes_ranged_spell_cover_after_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    for (name, feat, expected_ac) in [("aim", 11, 14), ("ordinary", 10, 17)] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/academy-demo"), &pack);
        let prefix = "1\n".repeat(9);
        let creation = format!(
            "{prefix}{feat}\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n3\n:confirm\n4\n2\n:quit\n"
        );
        let entered = transcript_stdout(&run_transcript(&pack, &settings, &creation));
        assert!(
            entered.contains("Opponent: three-quarters cover"),
            "{entered}"
        );
        let cast = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            ":keys p Down Down Down z\n:confirm\n:quit\n",
        ));
        assert!(cast.contains("ww.spell.devicto"), "{cast}");
        assert!(cast.contains(&format!("target_ac:{expected_ac}")), "{cast}");
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
        assert!(resumed.contains("Duel, round 2"), "{resumed}");
    }
}

#[test]
fn academy_martial_artist_attacks_with_advantage_after_grappling() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let route = pack.join("scenes/route-found.ron");
    let source = fs::read_to_string(&route).unwrap();
    let source = source
        .replacen("enemy_hp: 16", "enemy_hp: 100", 1)
        .replacen("enemy_ac: 12", "enemy_ac: 5", 1)
        .replacen("distance_feet: 30", "distance_feet: 5", 1)
        .replacen("enemy_attack_bonus: 2", "enemy_attack_bonus: -100", 1)
        .replacen(
            "enemy_ability_check_modifiers: {\"core.ability.strength\": 1}",
            "enemy_ability_check_modifiers: {\"core.ability.strength\": -100}",
            1,
        );
    fs::write(route, source).unwrap();
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}12\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n26\n8\n:confirm\n4\n1\n:quit\n"
    );
    let entered = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    let action_number = |output: &str, label: &str| {
        output
            .lines()
            .find_map(|line| line.trim().strip_suffix(label)?.parse::<usize>().ok())
            .unwrap_or_else(|| panic!("{label} missing: {output}"))
    };
    let grapple = action_number(&entered, ". Grapple (contest)");
    let held = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{grapple}\n:quit\n"),
    ));
    assert!(held.contains("CombatGrappleResolved"), "{held}");
    assert!(held.contains("success:true"), "{held}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    let strike = action_number(&resumed, ". Unarmed strike");
    let attacked = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{strike}\n:quit\n"),
    ));
    assert!(
        attacked.contains(
            "label:\"Unarmed strike attack\",dice:[(count:1,sides:20)],modifier:1,mode:Advantage"
        ),
        "{attacked}"
    );
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    let takedown = action_number(&resumed, ". Martial Artist: Takedown (grapple contest)");
    let knocked = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{takedown}\n:quit\n"),
    ));
    assert!(knocked.contains("CombatTakedownKnockedProne"), "{knocked}");
    let saved = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(saved.contains("ww.condition.petrificus-prone"), "{saved}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    let pin = action_number(&resumed, ". Martial Artist: Pin (grapple contest)");
    let pinned = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{pin}\n:quit\n"),
    ));
    assert!(pinned.contains("CombatGrappleResolved"), "{pinned}");
    assert!(pinned.contains("success:true"), "{pinned}");
    let saved = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(saved.contains("ww.condition.martial-pin"), "{saved}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    let release = action_number(&resumed, ". Release grapple");
    let released = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{release}\n:quit\n"),
    ));
    assert!(released.contains("CombatGrappleReleased"), "{released}");
    let saved = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(
        !saved.contains("condition:\"ww.condition.martial-pin\""),
        "{saved}"
    );
}

#[test]
fn academy_lunar_calendar_is_visible_before_and_during_full_moon() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}12\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n26\n8\n:confirm\n"
    );
    let waits = ":keys W Down Enter\n".repeat(9);
    let input = format!("{creation}:keys D\n:back\n:keys m\n{waits}:keys D\n:quit\n");
    let output = transcript_stdout(&run_transcript(&pack, &settings, &input));
    assert!(
        output.contains("Next full-moon night — Day 1 18:00 to Day 2 06:00"),
        "{output}"
    );
    assert!(
        output.contains("Full-moon night — Day 1 18:00 to Day 2 06:00"),
        "{output}"
    );
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys D\n:quit\n"));
    assert!(
        resumed.contains("Full-moon night — Day 1 18:00 to Day 2 06:00"),
        "{resumed}"
    );
}

#[test]
fn academy_carrying_limit_blocks_a_second_training_kit() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let catalog = pack.join("ruleset/catalog.ron");
    let source = fs::read_to_string(&catalog).unwrap();
    let weights =
        include_str!("../../storyforge-content/tests/fixtures/academy-inventory-weights.ron");
    fs::write(&catalog, source.replacen('(', &format!("(\n{weights}"), 1)).unwrap();
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}1\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n26\n8\n:confirm\n"
    );
    let output = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(
            "{creation}\n:keys m Enter n n\n:back\n:keys S\n:confirm\n:confirm\n:back\n:keys I\n:quit\n"
        ),
    ));
    assert_eq!(output.matches("Event: Item(ItemPurchased").count(), 1);
    assert!(output.contains("carrying limit"), "{output}");
    assert!(output.contains("Carried weight: 100 lb"), "{output}");
    assert!(output.contains("Wallet: 8 base units"), "{output}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys I\n:quit\n"));
    assert!(resumed.contains("Carried weight: 100 lb"), "{resumed}");
}

#[test]
fn academy_lycanthropy_transformation_returns_control_at_sunrise() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}13\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n26\n8\n:confirm\n"
    );
    let waits = ":keys W Down Enter\n".repeat(9);
    let sunset = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{creation}:keys m\n{waits}:keys c\n:quit\n"),
    ));
    assert!(
        sunset.contains("Headmaster control · Chaotic Evil"),
        "{sunset}"
    );
    assert!(sunset.contains("Alignment: Chaotic Evil"), "{sunset}");
    let waits = ":keys W Down Enter\n".repeat(6);
    let sunrise = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys m\n{waits}:keys c\n:quit\n"),
    ));
    assert!(sunrise.contains("HeadmasterActionChosen"), "{sunrise}");
    let sheet = sunrise.rsplit_once("Character · Mira").unwrap().1;
    assert!(!sheet.contains("Alignment: Chaotic Evil"), "{sunrise}");
    assert!(sheet.contains("Exhaustion 2"), "{sunrise}");
}

#[test]
fn academy_lycanthropy_recovery_expires_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}13\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n26\n8\n:confirm\n"
    );
    let initial = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{creation}:keys c\n:quit\n"),
    ));
    let constitution = |output: &str| {
        output
            .lines()
            .find_map(|line| {
                let mut words = line.split_whitespace();
                (words.next()? == "CON")
                    .then(|| words.next()?.parse::<i16>().ok())
                    .flatten()
            })
            .unwrap_or_else(|| panic!("Constitution missing: {output}"))
    };
    let original = constitution(&initial);
    assert!(initial.contains("Exhaustion 0"), "{initial}");
    let waits = ":keys W Down Enter\n".repeat(9);
    let active = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys m\n{waits}:keys c\n:quit\n"),
    ));
    assert!(active.contains("Exhaustion 2"), "{active}");
    assert_eq!(constitution(&active), original - 3);
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys c\n:quit\n"));
    assert!(resumed.contains("Exhaustion 2"), "{resumed}");
    assert_eq!(constitution(&resumed), original - 3);
    let waits = ":keys W Down Enter\n".repeat(39);
    let expired = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys m\n{waits}:keys c\n:quit\n"),
    ));
    assert!(expired.contains("Exhaustion 0"), "{expired}");
    assert_eq!(constitution(&expired), original);
}

#[test]
fn academy_lycanthropy_smell_benefit() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let arrival = pack.join("scenes/arrival.ron");
    let source = fs::read_to_string(&arrival).unwrap();
    assert_eq!(source.matches("mode: Disadvantage,").count(), 1);
    fs::write(
        &arrival,
        source
            .replace(
                "Follow the bell's echo through the rain.",
                "Follow the scent of wet herbs.",
            )
            .replace("mode: Disadvantage,", "tags: [Smell], mode: Normal,"),
    )
    .unwrap();
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}13\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n26\n8\n:confirm\n3\n:quit\n"
    );
    let output = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    assert!(output.contains("mode:Advantage"), "{output}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(!resumed.contains("Choose a listed action."), "{resumed}");
    let saved = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(saved.contains("ww.feature.feat.lycanthropy"), "{saved}");
}

#[test]
fn academy_martial_artist_takes_a_disarmed_item_after_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let route = pack.join("scenes/route-found.ron");
    let source = fs::read_to_string(&route)
        .unwrap()
        .replace("enemy_attack_bonus: 2,", "enemy_attack_bonus: -100,")
        .replace(
            "enemy_ability_check_modifiers: {\"core.ability.strength\": 1}",
            "enemy_ability_check_modifiers: {\"core.ability.strength\": -100}",
        );
    fs::write(route, source).unwrap();
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}12\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n26\n8\n:confirm\n4\n6\n:quit\n"
    );
    let entered = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    let action_number = |output: &str, label: &str| {
        output
            .lines()
            .find_map(|line| line.trim().strip_suffix(label)?.parse::<usize>().ok())
            .unwrap_or_else(|| panic!("{label} missing: {output}"))
    };
    let grapple = action_number(&entered, ". Grapple (contest)");
    let held = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{grapple}\n:quit\n"),
    ));
    assert!(
        held.contains("CombatGrappleResolved") && held.contains("success:true"),
        "{held}"
    );
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    let take = action_number(
        &resumed,
        ". Martial Artist: Disarm Ward Pin (take on success)",
    );
    let taken = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{take}\n:quit\n"),
    ));
    assert!(taken.contains("CombatMartialDisarmTaken"), "{taken}");
    assert!(taken.contains("CombatGrappleReleased"), "{taken}");
    let saved = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(
        saved.contains("definition_id: \"academy.item.ward-pin\""),
        "{saved}"
    );
}

#[test]
fn academy_martial_artist_rolls_unarmed_damage_after_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let route = pack.join("scenes/route-found.ron");
    let source = fs::read_to_string(&route).unwrap();
    let source = source
        .replacen("enemy_ac: 12", "enemy_ac: 5", 1)
        .replacen("distance_feet: 30", "distance_feet: 5", 1)
        .replacen("enemy_attack_bonus: 2", "enemy_attack_bonus: -100", 1);
    fs::write(route, source).unwrap();
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}12\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n26\n8\n:confirm\n4\n1\n:quit\n"
    );
    let entered = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    assert!(entered.contains("Duel, round 1"), "{entered}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    let action = resumed
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_suffix(". Unarmed strike")?
                .parse::<usize>()
                .ok()
        })
        .unwrap_or_else(|| panic!("unarmed strike action missing: {resumed}"));
    let strike = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{action}\n:quit\n"),
    ));
    assert!(strike.contains("Unarmed strike damage"), "{strike}");
    assert!(strike.contains("count:1,sides:6"), "{strike}");
    assert!(strike.contains("CombatMartialGrappleOffered"), "{strike}");
    let saved = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(saved.contains("ww.feature.feat.martial-artist"), "{saved}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    let grapple = resumed
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_suffix(". Grapple (bonus action)")?
                .parse::<usize>()
                .ok()
        })
        .unwrap_or_else(|| panic!("bonus grapple missing: {resumed}"));
    let resolved = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{grapple}\n:quit\n"),
    ));
    assert!(
        resolved.contains("CombatMartialGrappleClosed(used:true)"),
        "{resolved}"
    );
    assert!(resolved.contains("CombatGrappleResolved"), "{resolved}");
}

#[test]
fn academy_impedimenta_blocks_reactions_after_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}11\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n2\n8\n:confirm\n4\n5\n:keys p Down Down Down z\n:confirm\n:quit\n"
    );
    let cast = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    assert!(cast.contains("CombatHostileSpellCast"), "{cast}");
    let save = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(save.contains("ww.condition.impedimenta"), "{save}");
    assert!(save.contains("save_dc: Some(18)"), "{save}");
    let resumed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p Down Down Down z\n:confirm\n:quit\n",
    ));
    assert!(resumed.contains("CombatAttackResolved"), "{resumed}");
    assert!(!resumed.contains("CombatReactionOffered"), "{resumed}");
}

#[test]
fn academy_impedimenta_limits_actions_after_a_bonus_spell() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}11\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n26\n8\n:confirm\n4\n5\n:keys p Down Down Down z\n:confirm\n:quit\n"
    );
    let cast = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    assert!(cast.contains("CombatHostileSpellCast"), "{cast}");
    let bonus = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p Down Down Down Down Down z\n:confirm\n:quit\n",
    ));
    assert!(bonus.contains("Episkey healing"), "{bonus}");
    let rejected = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p Down Down Down z\n:confirm\n:quit\n",
    ));
    assert!(rejected.contains("1. End turn"), "{rejected}");
    assert!(
        rejected.contains("the active condition allows an action or a bonus action"),
        "{rejected}"
    );
    let ended = transcript_stdout(&run_transcript(&pack, &settings, "1\n:quit\n"));
    assert!(ended.contains("CombatRoundAdvanced(round:3)"), "{ended}");
}

#[test]
fn academy_hostile_spell_delay_survives_terminal_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    // The isolated fixture applies Impedimenta to the echo. An extra damage
    // roll makes the delay deterministic for the terminal's fixed seed.
    let catalog = pack.join("ruleset/catalog.ron");
    let source = fs::read_to_string(&catalog).unwrap();
    let mut replaced = false;
    let modified = source
        .lines()
        .map(|line| {
            if line.contains("(id: \"ww.spell.devicto\", title: \"Devicto\", level:") {
                replaced = true;
            line.replace(
                    "condition: \"ww.condition.devicto\", rounds: 1",
                    "condition: \"ww.condition.impedimenta\", rounds: 10",
            ).replace(
                "ApplyCondition(condition: \"ww.condition.impedimenta\"",
                "Damage(dice: [(count: 1, sides: 6)], damage_type: \"ww.damage.force\"), ApplyCondition(condition: \"ww.condition.impedimenta\"",
            )
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(replaced);
    fs::write(&catalog, modified).unwrap();
    let scene = pack.join("scenes/route-found.ron");
    let source = fs::read_to_string(&scene).unwrap();
    let (before, encounter) = source
        .split_once("academy.encounter.impediment-echo")
        .unwrap();
    let (encounter, after) = encounter.split_once("escape_dc: 13").unwrap();
    fs::write(
        &scene,
        format!("{before}academy.encounter.impediment-echo{encounter}escape_dc: 30{after}"),
    )
    .unwrap();
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}11\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n26\n8\n:confirm\n4\n5\n:keys p Down Down Down z\n:confirm\n:quit\n"
    );
    let first = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    assert!(
        first.contains("CombatHostileSpellCastingChecked"),
        "{first}"
    );
    assert!(first.contains("delayed:true"), "{first}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, "4\n:quit\n"));
    assert!(resumed.contains("CombatHostileSpellCast"), "{resumed}");
}

#[test]
fn academy_impedimenta_delays_an_action_spell_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/academy-demo"), &pack);
    let prefix = "1\n".repeat(9);
    let creation = format!(
        "{prefix}11\n1\n2\n:type Mira\n:confirm\n2\n:keys sddddddd sddddddd sddddddd\n7\n:confirm\n2\n1\n2\n3\n26\n1\n26\n8\n:confirm\n4\n5\n:keys p Down Down Down z\n:confirm\n:quit\n"
    );
    let first = transcript_stdout(&run_transcript(&pack, &settings, &creation));
    assert!(first.contains("CombatHostileSpellCast"), "{first}");
    let second = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p Down Down Down z\n:confirm\n:quit\n",
    ));
    assert!(second.contains("CombatSpellCastingChecked"), "{second}");
    assert!(second.contains("delayed:Some"), "{second}");
    assert!(!second.contains("The spell did not resolve."), "{second}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    let action = resumed
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_suffix(". Complete delayed spell")?
                .parse::<usize>()
                .ok()
        })
        .unwrap_or_else(|| panic!("delayed spell action missing: {resumed}"));
    let completed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{action}\n:quit\n"),
    ));
    assert!(
        completed.contains("CombatDelayedSpellCompleted"),
        "{completed}"
    );
}

#[test]
fn three_arc_transcript_reaches_the_council_ending() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    copy_pack(&root.join("campaigns/arc-demo"), &pack);
    let output = run_transcript(
        &pack,
        &temporary.0.join("settings.ron"),
        include_str!("../../../scripts/arc-demo-transcript.txt"),
    );
    let stdout = transcript_stdout(&output);
    assert!(!stdout.contains('\u{1b}'));
    assert!(!stdout.contains("Choose a listed action."));
    assert!(stdout.contains("EndingChosen") && stdout.contains("arc.ending.council"));
    assert!(pack.join(".storyforge-save.ron").is_file());
}

#[test]
fn arc_conversation_is_playable_and_resumes_from_the_preview() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/arc-demo"), &pack);
    for (path, fixture) in [
        (
            "relationships.ron",
            include_str!("../../../scripts/fixtures/before-arc-relationships.ron"),
        ),
        (
            "companions.ron",
            include_str!("../../../scripts/fixtures/before-arc-companions.ron"),
        ),
        (
            "scenes/keeper-briefing.ron",
            include_str!("../../../scripts/fixtures/before-arc-conversation-scene.ron"),
        ),
    ] {
        fs::write(pack.join(path), fixture).unwrap();
    }
    let arcs_path = pack.join("arcs.ron");
    let arcs = fs::read_to_string(&arcs_path).unwrap();
    let anchor = r#"complete_when: [DecisionRecorded("arc.decision.charter")]"#;
    assert_eq!(arcs.matches(anchor).count(), 1);
    fs::write(&arcs_path, arcs.replace(anchor,
        r#"complete_when: [DecisionRecorded("arc.decision.charter"), ConversationStarted("arc.conversation.fracture")]"#)).unwrap();
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let output = run_transcript(
        &pack,
        &settings,
        &format!("{creation}\n:keys U\n1\n:back\n:keys G\n1\n1\n:quit\n"),
    );
    let stdout = transcript_stdout(&output);
    assert!(
        stdout.contains("ConversationOffered") && stdout.contains("arc.conversation.fracture"),
        "{stdout}"
    );
    let output = run_transcript(
        &pack,
        &settings,
        ":keys U\n2\n:back\n1\n:keys G\n1\n:quit\n",
    );
    let stdout = transcript_stdout(&output);
    assert!(
        stdout.contains("ConversationStarted") && stdout.contains("The keeper's briefing"),
        "{stdout}"
    );
    assert!(stdout.contains("TransitionCancelled"), "{stdout}");
    assert!(stdout.contains("arc.scene.reconstruction"), "{stdout}");
    assert!(!stdout.contains("Choose a listed action."), "{stdout}");
    let output = run_transcript(
        &pack,
        &settings,
        "1\n:keys u\n1\n2\n:keys Tab\n1\n:keys G\n1\n1\n:quit\n",
    );
    let stdout = transcript_stdout(&output);
    assert!(
        stdout.contains("ArcChanged") && stdout.contains("arc.fracture"),
        "{stdout}"
    );
    assert!(stdout.contains("Fracture"), "{stdout}");
    assert!(!stdout.contains("Choose a listed action."), "{stdout}");
    let output = run_transcript(&pack, &settings, ":quit\n");
    assert!(transcript_stdout(&output).contains("Fracture"));
}

#[test]
fn living_world_wait_and_resume_preserve_the_calendar_and_stock() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/living-world-demo"), &pack);
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let input = format!(
        "{creation}\n:keys S\n:keys x\n:confirm\n:keys W Enter\n:keys D\n:keys m Enter n\n:keys O Down Down\n:confirm\n:back\n:keys J\n:confirm\n:confirm\n:confirm\n:confirm\n:keys m Enter n\n:keys O\n2\n3\n2\n3\n:confirm\n:keys O\n1\n4\n:confirm\n:quit\n"
    );
    let output = run_transcript(&pack, &settings, &input);
    let stdout = transcript_stdout(&output);
    assert!(!stdout.contains("Choose a listed action."));
    assert!(stdout.contains("Supply Desk is closed."), "{stdout}");
    assert!(stdout.contains("Next opening: Day 1 08:00"), "{stdout}");
    assert!(stdout.contains("World planner"), "{stdout}");
    assert!(stdout.contains("Resource(Gathered"), "{stdout}");
    assert!(stdout.contains("this resource is depleted"), "{stdout}");
    assert!(stdout.contains("GiftGiven"), "{stdout}");
    assert!(stdout.contains("Rumor(Heard"), "{stdout}");
    assert!(stdout.contains("A ledger went missing"), "{stdout}");
    assert!(!stdout.contains("Rumor(Transmitted"), "{stdout}");
    assert!(stdout.contains("exchange.milestone.shortcut"), "{stdout}");
    assert!(stdout.contains("exchange.milestone.dispute"), "{stdout}");
    assert!(
        stdout.contains("needs time before accepting another gift"),
        "{stdout}"
    );
    assert!(stdout.contains("ShopRestocked"), "{stdout}");
    assert!(stdout.contains("CalendarActivityBegan"), "{stdout}");
    assert!(stdout.contains("People here: Mira"), "{stdout}");
    assert!(stdout.contains("Day 1 11:00"), "{stdout}");
    let save = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    let resumed = run_transcript(&pack, &settings, ":keys m\n:quit\n");
    let stdout = transcript_stdout(&resumed);
    assert!(stdout.contains("Day 1 11:00"), "{stdout}");
    assert!(!stdout.contains("Event: LivingWorld"));
    assert_eq!(
        save,
        fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap()
    );
}

#[test]
fn regional_control_changes_access_and_survives_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/regional-demo"), &pack);
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let output = run_transcript(
        &pack,
        &settings,
        &format!("{creation}\n:keys N\n1\n:back\n:keys m\n:quit\n"),
    );
    let stdout = transcript_stdout(&output);
    assert!(stdout.contains("Region(ActionResolved"), "{stdout}");
    assert!(stdout.contains("Council permits garden access"), "{stdout}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys N\n:quit\n"));
    assert!(resumed.contains("Archive Council · 62"), "{resumed}");
    assert!(!resumed.contains("Event: Region("));
}

#[test]
fn companion_goal_and_downtime_return_survive_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/companion-world-demo"), &pack);
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let output = run_transcript(
        &pack,
        &settings,
        &format!("{creation}\n:keys U\n1\n1\n:back\n:keys Z\n1\n1\n:quit\n"),
    );
    let stdout = transcript_stdout(&output);
    assert!(stdout.contains("Companion(Reserved"), "{stdout}");
    assert!(stdout.contains("StartGoal"), "{stdout}");
    assert!(stdout.contains("Assign"), "{stdout}");
    let output = run_transcript(
        &pack,
        &settings,
        ":keys m W Down Down Down Down Enter\n:keys W Down Down Down Down Enter\n:keys Z\n:quit\n",
    );
    let stdout = transcript_stdout(&output);
    assert!(
        stdout.contains("ResolveAssignment") && stdout.contains("Return"),
        "{stdout}"
    );
    assert!(stdout.contains("Read return summary"), "{stdout}");

    let read_summary = action_number(&stdout, "Read return summary");
    let acknowledged = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(":keys Z\n{read_summary}\n:quit\n"),
    ));
    assert!(acknowledged.contains("Acknowledge"), "{acknowledged}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys Z\n:quit\n"));
    assert!(
        !resumed.contains("Read return summary"),
        "the acknowledged report remains read after resume: {resumed}"
    );
}

#[test]
fn companion_crosses_difficult_terrain_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/social-demo"), &pack);
    let catalog_path = pack.join("ruleset/catalog.ron");
    let mut catalog = fs::read_to_string(&catalog_path).unwrap();
    let anchors = [
        "        (id: \"srd2014.option.spell-sleep\"",
        "        (id: \"srd2014.spell.sleep\"",
    ];
    let replacements: Vec<_> = include_str!("../../../scripts/fixtures/companion-frost-path.ron")
        .lines()
        .collect();
    assert_eq!(anchors.len(), replacements.len());
    for (anchor, replacement) in anchors.into_iter().zip(replacements) {
        let original = catalog
            .lines()
            .find(|line| line.starts_with(anchor))
            .unwrap();
        assert_eq!(catalog.matches(original).count(), 1);
        catalog = catalog.replace(original, replacement);
    }
    catalog = catalog
        .replace(
            "\"srd2014.option.spell-sleep\"",
            "\"lantern.option.frost-path\"",
        )
        .replace("\"srd2014.spell.sleep\"", "\"lantern.spell.frost-path\"");
    fs::write(catalog_path, catalog).unwrap();
    let scene_path = pack.join("scenes/yard.ron");
    let scene = fs::read_to_string(&scene_path).unwrap();
    assert_eq!(scene.matches("enemy_speed_feet: 30").count(), 1);
    fs::write(
        scene_path,
        scene.replace("enemy_speed_feet: 30", "enemy_speed_feet: 0"),
    )
    .unwrap();

    let creation = "1\n1\n1\n1\n2\n1\n2\n3\n1\n1\n:type Mira\n:confirm\n1\n1\n:keys d\n2\n:keys d\n3\n:keys d\n4\n:keys d\n5\n:keys d\n6\n7\n1\n1\n2\n3\n1\n2\n3\n4\n5\n7\n1\n";
    let route = ":keys O\n1\n3\n:back\n:keys U\n1\n4\n:back\n:keys r Down Down Down Down Down Enter r\n1\n1\n:keys p Down Down Down Down Down Down Down Down z o o o o o o o o Enter\n:back\n:keys U\n1\n:back\n:quit\n";
    let output = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{creation}{route}"),
    ));
    assert!(
        output.contains("CombatAreaCreated(area:(kind:DifficultTerrain"),
        "{output}"
    );
    assert!(output.contains("movement:Some((0,25))"), "{output}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys U\n:quit\n"));
    assert!(resumed.contains("Companions"), "{resumed}");
    assert!(!resumed.contains("Act · MoveToward"), "{resumed}");
    let save = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
    assert!(save.contains("Companion(\"lantern.actor.keeper\"): 25"));
}

#[test]
fn observatory_objectives_and_ritual_defeat_are_playable() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    for (name, actions, expected) in [
        ("victory", "1\n1\n6\n8\n6", "CombatEnded(outcome:Victory"),
        ("defeat", "1\n1\n7\n6\n6", "CombatEnded(outcome:Defeat"),
    ] {
        let pack = temporary.0.join(name);
        copy_pack(&root.join("campaigns/shattered-observatory"), &pack);
        let output = run_transcript(
            &pack,
            &temporary.0.join("settings.ron"),
            &format!("{creation}\n{actions}\n:quit\n"),
        );
        let stdout = transcript_stdout(&output);
        assert!(stdout.contains(expected), "{name}: {stdout}");
        assert!(stdout.contains("CombatThreatAdvanced"), "{name}: {stdout}");
    }
}

#[test]
fn boss_condition_application_is_playable_and_survives_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/tactical-demo"), &pack);
    let scene_path = pack.join("scenes/courtyard.ron");
    let scene = fs::read_to_string(&scene_path).unwrap();
    let anchor = r#"encounter_id: "tactics.encounter.boss""#;
    assert_eq!(scene.matches(anchor).count(), 1);
    let scene = scene
        .replace(anchor, &format!("{anchor}, enemy_saving_throw_modifiers: {{\"core.ability.constitution\": -100}}"))
        .replace("when: HitPointsAtMostPercent(60)", "when: HitPointsAtMostPercent(99)")
        .replace(
            "attack_bonus: Some(4), cover: Some(Partial)",
            r#"attack_bonus: Some(4), cover: Some(Partial), entry_effect: Some(ApplyCondition(condition: "srd2014.condition.shield", rounds: 3))"#,
        );
    fs::write(scene_path, scene).unwrap();
    fs::write(
        pack.join("world.ron"),
        include_str!("../../../scripts/fixtures/boss-cleanse-world.ron"),
    )
    .unwrap();
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let output = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(
            "{creation}\n:keys r\n:keys Down Down Down Down Down\n:confirm\n:keys r\n4\n:keys p\n:keys Down Down Down Down Down Down Down Down z\n:confirm\n:quit\n"
        ),
    ));
    assert!(output.contains("CombatBossConditionApplied"), "{output}");
    assert!(output.contains("srd2014.condition.shield"), "{output}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(
        !resumed.contains("Event: CombatBossConditionApplied"),
        "{resumed}"
    );
}

#[test]
fn boss_entry_sequence_is_playable_and_survives_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/tactical-demo"), &pack);
    let path = pack.join("scenes/courtyard.ron");
    let scene = fs::read_to_string(&path).unwrap();
    let anchor = r#"encounter_id: "tactics.encounter.boss""#;
    assert_eq!(scene.matches(anchor).count(), 1);
    let scene = scene.replace(anchor, &format!("{anchor}, enemy_saving_throw_modifiers: {{\"core.ability.constitution\": -100}}"))
        .replace("when: HitPointsAtMostPercent(60)", "when: HitPointsAtMostPercent(99)")
        .replace("attack_bonus: Some(4), cover: Some(Partial)",
            r#"attack_bonus: Some(4), cover: Some(Partial), entry_effect: Some(Sequence([ClearCondition("srd2014.condition.poisoned"), RestoreHitPoints(3), ApplyCondition(condition: "srd2014.condition.shield", rounds: 3)]))"#);
    fs::write(path, scene).unwrap();
    fs::write(
        pack.join("world.ron"),
        include_str!("../../../scripts/fixtures/boss-cleanse-world.ron"),
    )
    .unwrap();
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let output = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(
            "{creation}\n:keys r\n:keys Down Down Down Down Down\n:confirm\n:keys r\n4\n:keys p\n:keys Down Down Down Down Down Down Down Down z\n:confirm\n:quit\n"
        ),
    ));
    let cleared = output
        .find("Event: CombatBossConditionCleared")
        .expect("clear effect");
    let healed = output.find("Event: CombatBossHealed").expect("heal effect");
    let applied = output
        .find("Event: CombatBossConditionApplied")
        .expect("condition effect");
    assert!(cleared < healed && healed < applied, "{output}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(
        !resumed.contains("Event: CombatBossConditionApplied"),
        "{resumed}"
    );
}

#[test]
fn boss_condition_clearing_is_playable_and_survives_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/tactical-demo"), &pack);
    let scene_path = pack.join("scenes/courtyard.ron");
    let scene = fs::read_to_string(&scene_path).unwrap();
    let anchor = r#"encounter_id: "tactics.encounter.boss""#;
    assert_eq!(scene.matches(anchor).count(), 1);
    let scene = scene
        .replace(anchor, &format!("{anchor}, enemy_saving_throw_modifiers: {{\"core.ability.constitution\": -100}}"))
        .replace("when: HitPointsAtMostPercent(60)", "when: HitPointsAtMostPercent(99)")
        .replace(
            "attack_bonus: Some(4), cover: Some(Partial)",
            r#"attack_bonus: Some(4), cover: Some(Partial), entry_effect: Some(ClearCondition("srd2014.condition.poisoned"))"#,
        );
    fs::write(scene_path, scene).unwrap();
    fs::write(
        pack.join("world.ron"),
        include_str!("../../../scripts/fixtures/boss-cleanse-world.ron"),
    )
    .unwrap();
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let output = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!(
            "{creation}\n:keys r\n:keys Down Down Down Down Down\n:confirm\n:keys r\n4\n:keys p\n:keys Down Down Down Down Down Down Down Down z\n:confirm\n:quit\n"
        ),
    ));
    assert!(
        output.contains("ConditionsChanged(target:Enemy,condition:\"srd2014.condition.poisoned\""),
        "{output}"
    );
    assert!(output.contains("CombatBossConditionCleared"), "{output}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(
        !resumed.contains("Event: CombatBossConditionCleared"),
        "{resumed}"
    );
}

#[test]
fn boss_action_changes_are_playable_and_survive_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/tactical-demo"), &pack);
    let scene_path = pack.join("scenes/courtyard.ron");
    let scene = fs::read_to_string(&scene_path)
        .unwrap()
        .replace("\r\n", "\n");
    let start = scene.find(r#"(id: "tactics.boss.shelter""#).unwrap();
    let end = start
        + scene[start..].find("cover: Some(Partial))").unwrap()
        + "cover: Some(Partial))".len();
    let scene = scene.replacen(
        &scene[start..end],
        include_str!("../../../scripts/fixtures/boss-action-phases.ron").trim(),
        1,
    );
    let boss = "boss: Some((phases: [";
    let encounter = r#"encounter_id: "tactics.encounter.boss""#;
    assert_eq!(scene.matches(boss).count(), 1);
    assert_eq!(scene.matches(encounter).count(), 1);
    let scene = scene.replace(boss, &format!("ai: Some((personality: Strategic)), {boss}"))
        .replace(encounter, &format!(r#"{encounter}, enemy_spell_action: Some((spell: "srd2014.spell.fire-bolt", cast_level: 0, caster_level: 1, save_dc: 12, spell_attack_bonus: Some(3), directly_targeted: [Player]))"#))
        .replace("enemy_hp: 20,\n            enemy_ac: 11, enemy_attack_bonus: 1,", "enemy_hp: 20,\n            enemy_ac: 1, enemy_attack_bonus: 1,");
    fs::write(scene_path, scene).unwrap();
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let story = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{creation}\n:quit\n"),
    ));
    let drill = action_number(&story, "Practice against a changing opponent.");
    let combat = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{drill}\n:quit\n"),
    ));
    let cast = action_number(&combat, "Cast cantrip");
    let output = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{cast}\n1\n:quit\n"),
    ));
    assert!(
        output.contains("CombatBossPhaseChanged") && output.contains("tactics.boss.channel"),
        "{output}"
    );
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(
        !resumed.contains("Event: CombatBossPhaseChanged"),
        "{resumed}"
    );
    let cast = action_number(&resumed, "Cast cantrip");
    let output = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{cast}\n1\n:quit\n"),
    ));
    assert!(output.contains("CastSpell"), "{output}");
    let mut output = output;
    for _ in 0..12 {
        if output.contains("tactics.boss.resolve") {
            break;
        }
        let cast = action_number(&output, "Cast cantrip");
        output = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{cast}\n1\n:quit\n"),
        ));
    }
    assert!(output.contains("tactics.boss.resolve"), "{output}");
    assert!(output.contains("BasicAttack"), "{output}");
}

#[test]
fn named_zone_objective_is_playable_and_simulatable() {
    zone_objective_playtest(false);
}

#[test]
fn escape_zone_objective_is_playable_and_simulatable() {
    zone_objective_playtest(true);
}

fn zone_objective_playtest(escape: bool) {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/tactical-demo"), &pack);
    let scene_path = pack.join("scenes/courtyard.ron");
    let scene = fs::read_to_string(&scene_path).unwrap();
    let anchor = r#"hazards: [], interactables: [], objectives: [(id: "tactics.objective.survive""#;
    assert_eq!(scene.matches(anchor).count(), 1);
    let (kind, label, title, outcome, report) = if escape {
        (
            "EscapeZone",
            "Practice escaping through the shelter.",
            "Escape through the shelter",
            "CombatEnded(outcome:Escaped",
            "Other: 1",
        )
    } else {
        (
            "ReachZone",
            "Practice reaching the shelter.",
            "Reach the shelter",
            "CombatEnded(outcome:Victory",
            "Victories: 1",
        )
    };
    let scene = scene
        .replace(anchor, &format!(r#"zones: [(id: "tactics.zone.shelter", title: "Courtyard shelter", start: -30, end: -25)], {anchor}"#))
        .replace("SurviveRounds(2)", &format!(r#"{kind}("tactics.zone.shelter")"#))
        .replace("Practice holding the courtyard for two rounds.", label)
        .replace("Hold for two rounds", title);
    fs::write(scene_path, scene).unwrap();
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let story = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{creation}\n:quit\n"),
    ));
    let drill = action_number(&story, label);
    let combat = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{drill}\n:quit\n"),
    ));
    let movement = action_number(&combat, "Move away");
    let result = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{movement}\n:quit\n"),
    ));
    assert!(result.contains("CombatObjectiveCompleted"), "{result}");
    assert!(result.contains(outcome), "{result}");
    let simulation = std::process::Command::new(env!("CARGO_BIN_EXE_storyforge-tui"))
        .args(["simulate", "combat", "tactics.encounter.survive", "--pack"])
        .arg(&pack)
        .args(["--runs", "1", "--first-seed", "1", "--max-rounds", "10"])
        .output()
        .unwrap();
    assert!(
        simulation.status.success(),
        "{}",
        String::from_utf8_lossy(&simulation.stderr)
    );
    assert!(String::from_utf8_lossy(&simulation.stdout).contains(report));
}

#[test]
fn observatory_opponent_escapes_from_a_named_zone_after_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/shattered-observatory"), &pack);
    let scene_path = pack.join("scenes/floor.ron");
    let scene = fs::read_to_string(&scene_path).unwrap();
    let goal = include_str!("../../../scripts/fixtures/observatory-escape-goal.ron").trim();
    assert_eq!(scene.matches("ai_goals: [").count(), 1);
    let scene = scene
        .replace(
            "ai_goals: [",
            &format!(
                "opponent_escape_target: Some(\"observatory.scene.entry\"), ai_goals: [\n{goal}"
            ),
        )
        .replace("enemy_speed_feet: 0", "enemy_speed_feet: 15")
        .replace("escape_dc: 12", "escape_dc: 100");
    fs::write(scene_path, scene).unwrap();
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let initial = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{creation}\n1\n1\n4\n:quit\n"),
    ));
    assert!(initial.contains("MoveToZone"), "{initial}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, "4\n4\n:quit\n"));
    assert!(resumed.contains("Escape("), "{resumed}");
    assert!(resumed.contains("OpponentEscaped"), "{resumed}");
    assert!(resumed.contains("observatory.scene.entry"), "{resumed}");
}

#[test]
fn observatory_zone_goal_moves_the_keeper_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/shattered-observatory"), &pack);
    let scene_path = pack.join("scenes/floor.ron");
    let scene = std::fs::read_to_string(&scene_path).unwrap();
    let goal = include_str!("../../../scripts/fixtures/observatory-reach-zone-goal.ron").trim();
    assert_eq!(scene.matches("ai_goals: [").count(), 1);
    assert_eq!(scene.matches("enemy_speed_feet: 0").count(), 1);
    let scene = scene
        .replace("ai_goals: [", &format!("ai_goals: [\n{goal}"))
        .replace("enemy_speed_feet: 0", "enemy_speed_feet: 15");
    std::fs::write(scene_path, scene).unwrap();
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let initial = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{creation}\n1\n1\n7\n:quit\n"),
    ));
    assert!(initial.contains("MoveToZone"), "{initial}");
    assert!(initial.contains("CombatMoved"), "{initial}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, "7\n:quit\n"));
    assert!(resumed.contains("MoveToZone"), "{resumed}");
    assert!(resumed.contains("Mirror dais"), "{resumed}");
}

#[test]
fn observatory_zone_control_keeps_the_keeper_on_the_dais() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    copy_pack(&root.join("campaigns/shattered-observatory"), &pack);
    let scene_path = pack.join("scenes/floor.ron");
    let scene = std::fs::read_to_string(&scene_path).unwrap();
    let goal = include_str!("../../../scripts/fixtures/observatory-reach-zone-goal.ron")
        .trim()
        .replace("kind: ReachZone", "kind: ControlZone");
    let scene = scene
        .replace("ai_goals: [", &format!("ai_goals: [\n{goal}"))
        .replace("enemy_speed_feet: 0", "enemy_speed_feet: 15");
    std::fs::write(scene_path, scene).unwrap();
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let output = transcript_stdout(&run_transcript(
        &pack,
        &temporary.0.join("settings.ron"),
        &format!("{creation}\n1\n1\n7\n7\n7\n:quit\n"),
    ));
    assert!(output.contains("MoveToZone"), "{output}");
    assert!(output.contains("Mirror dais"), "{output}");
    assert!(
        output.contains("goal:\"observatory.goal.dais\",score:100"),
        "{output}"
    );
    assert!(output.contains("CombatThreatAdvanced"), "{output}");
}

#[test]
fn observatory_stealth_and_helper_survive_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/shattered-observatory"), &pack);
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let output = run_transcript(
        &pack,
        &settings,
        &format!("{creation}\n2\n1\n8\n8\n:quit\n"),
    );
    let stdout = transcript_stdout(&output);
    assert!(stdout.contains("observatory.scene.high"), "{stdout}");
    assert!(stdout.contains("CombatSummonCalled"), "{stdout}");
    assert!(stdout.contains("CombatSummonInteraction"), "{stdout}");
    assert!(stdout.contains("CombatBossPhaseChanged"), "{stdout}");
    assert!(stdout.contains("observatory.goal.ritual"), "{stdout}");
    assert!(stdout.contains("observatory.goal.resources"), "{stdout}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(resumed.contains("Duel, round 3"), "{resumed}");
    assert!(!resumed.contains("Event: CombatSummonCalled"));
}

#[test]
fn observatory_helper_expires_after_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/shattered-observatory"), &pack);
    let scene = pack.join("scenes/high.ron");
    let contents = fs::read_to_string(&scene).unwrap();
    assert_eq!(contents.matches("rounds: 3, range_feet: 40").count(), 1);
    fs::write(
        &scene,
        contents.replace("rounds: 3, range_feet: 40", "rounds: 2, range_feet: 40"),
    )
    .unwrap();
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let called = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{creation}\n2\n1\n8\n:quit\n"),
    ));
    assert!(called.contains("CombatSummonCalled"), "{called}");
    assert!(!called.contains("CombatSummonExpired"));
    let expired = transcript_stdout(&run_transcript(&pack, &settings, "5\n:quit\n"));
    assert!(expired.contains("CombatSummonExpired"), "{expired}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(!resumed.contains("Direct helper:"), "{resumed}");
    assert!(!resumed.contains("Call lantern mote"), "{resumed}");
}

#[test]
fn observatory_helper_can_be_dismissed_after_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/shattered-observatory"), &pack);
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let called = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{creation}\n2\n1\n8\n:quit\n"),
    ));
    let dismiss = action_number(&called, "Dismiss lantern mote");
    let dismissed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{dismiss}\n:quit\n"),
    ));
    assert!(dismissed.contains("CombatSummonDismissed"), "{dismissed}");
    assert!(
        !dismissed.contains("Event: CombatRoundAdvanced"),
        "{dismissed}"
    );
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(resumed.contains("Duel, round 2"), "{resumed}");
    assert!(!resumed.contains("Dismiss lantern mote"), "{resumed}");
    assert!(!resumed.contains("Call lantern mote"), "{resumed}");
}

#[test]
fn observatory_summon_limit_releases_capacity_after_dismissal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/shattered-observatory"), &pack);
    let scene = pack.join("scenes/high.ron");
    let contents = fs::read_to_string(&scene).unwrap();
    let start = contents.find("summons: [").unwrap();
    let end = start + contents[start..].find("],").unwrap() + 2;
    let summons = r#"max_active_summons: Some(1), summons: [
        (id: "observatory.summon.mote", title: "lantern mote", rounds: 3, range_feet: 40,
         interactions: ["observatory.interaction.mirror-one", "observatory.interaction.mirror-two"]),
        (id: "observatory.summon.echo", title: "mirror echo", rounds: 3, range_feet: 40,
         interactions: ["observatory.interaction.mirror-one"]),
    ],"#;
    fs::write(
        &scene,
        format!("{}{summons}{}", &contents[..start], &contents[end..]),
    )
    .unwrap();
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let called = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{creation}\n2\n1\n8\n:quit\n"),
    ));
    let menu = called.rsplit("Duel, round 2").next().unwrap();
    assert!(!menu.contains("Call mirror echo"), "{menu}");
    let dismiss = action_number(menu, "Dismiss lantern mote");
    let dismissed = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{dismiss}\n:quit\n"),
    ));
    let menu = dismissed.rsplit("Duel, round 2").next().unwrap();
    let echo = action_number(menu, "Call mirror echo");
    let called = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{echo}\n:quit\n"),
    ));
    assert!(
        called.contains("CombatSummonCalled(summon:\"observatory.summon.echo\""),
        "{called}"
    );
}

#[test]
fn observatory_objective_loss_offers_surrender_after_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/shattered-observatory"), &pack);
    let scene = pack.join("scenes/high.ron");
    let contents = fs::read_to_string(&scene).unwrap();
    let anchor = "loss_per_hit_point: 1,";
    assert_eq!(contents.matches(anchor).count(), 1);
    fs::write(
        &scene,
        contents.replace(
            anchor,
            "loss_per_hit_point: 1, loss_on_objectives: {\"observatory.objective.mirror-one\": 6},",
        ),
    )
    .unwrap();
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let output = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{creation}\n2\n1\n6\n:quit\n"),
    ));
    assert!(output.contains("CombatMoraleObjectiveLost"), "{output}");
    assert!(output.contains("CombatSurrenderOffered"), "{output}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(resumed.contains("Refuse surrender"), "{resumed}");
    assert!(
        !resumed.contains("Event: CombatMoraleObjectiveLost"),
        "{resumed}"
    );
}

#[test]
fn observatory_intimidation_uses_the_ruleset_and_survives_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/shattered-observatory"), &pack);
    let scene = pack.join("scenes/high.ron");
    let contents = fs::read_to_string(&scene).unwrap();
    let anchor = "loss_per_hit_point: 1,";
    assert_eq!(contents.matches(anchor).count(), 1);
    fs::write(&scene, contents.replace(anchor,
        "loss_per_hit_point: 1, intimidation: Some((ability: Charisma, skill: Some(\"srd2014.skill.intimidation\"), dc: 1, loss: 6)),")).unwrap();
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let entered = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{creation}\n2\n1\n:quit\n"),
    ));
    let menu = entered.rsplit("Duel, round 1").next().unwrap();
    let intimidate = action_number(menu, "Intimidate opponent");
    let output = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{intimidate}\n:quit\n"),
    ));
    assert!(output.contains("CombatIntimidationResolved"), "{output}");
    assert!(output.contains("CombatSurrenderOffered"), "{output}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(resumed.contains("Refuse surrender"), "{resumed}");
    assert!(
        !resumed.contains("Event: CombatIntimidationResolved"),
        "{resumed}"
    );
}

#[test]
fn wizard_level_three_spells_are_playable_in_the_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    for (edition, fixture) in [
        (
            "2014",
            include_str!("../../../scripts/fixtures/srd2014-wizard-level-three-spells.ron"),
        ),
        (
            "2024",
            include_str!("../../../scripts/fixtures/srd2024-wizard-level-three-spells.ron"),
        ),
    ] {
        for (name, input, damage) in [
            (
                "fireball",
                "1\n:keys p\n:keys z\n:keys o\n:confirm\n:quit\n",
                "fire",
            ),
            (
                "lightning",
                "1\n:keys p\n:keys Down z\n:confirm\n:quit\n",
                "lightning",
            ),
        ] {
            let pack = temporary.0.join(format!("{edition}-{name}"));
            let settings = temporary.0.join(format!("{edition}-{name}.ron"));
            copy_pack(&root.join(format!("campaigns/srd-{edition}-wizard")), &pack);
            fs::write(pack.join(".storyforge-save.ron"), fixture).unwrap();
            let output = transcript_stdout(&run_transcript(&pack, &settings, input));
            assert!(output.contains("Spell cast resolved."), "{output}");
            assert!(
                output.contains(&format!("srd{edition}.damage.{damage}")),
                "{output}"
            );
            assert!(output.contains("SavingThrow"), "{output}");
            if name == "fireball" {
                assert!(
                    output.contains("area_center_feet_from_player:Some(35)"),
                    "{output}"
                );
            }
            let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
            assert!(
                resumed.contains("Duel") || resumed.contains("Practice Echo"),
                "{resumed}"
            );
            assert!(!resumed.contains("Event: TargetedSpellCast"), "{resumed}");
        }
    }
}

#[test]
fn wizard_blur_affects_attacks_and_releases_after_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/srd-2024-wizard"), &pack);
    fs::write(
        pack.join(".storyforge-save.ron"),
        include_str!("../../../scripts/fixtures/srd2024-wizard-blur.ron"),
    )
    .unwrap();
    let cast = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        "1\n:keys p\n:keys z\n:confirm\n:quit\n",
    ));
    assert!(cast.contains("Spell cast resolved."), "{cast}");
    assert!(cast.contains("srd2024.condition.blur"), "{cast}");
    assert!(cast.lines().any(|line| line.contains("Practice Echo attack")
        && line.contains("mode:Disadvantage")), "{cast}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    let release = action_number(&resumed, "Release concentration");
    let released = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{release}\n3\n:quit\n"),
    ));
    assert!(released.contains("ConcentrationReleased"), "{released}");
    assert!(
        released
            .lines()
            .any(|line| line.contains("Practice Echo attack") && line.contains("mode:Normal")),
        "{released}"
    );
}

#[test]
fn wizard_2014_chain_lightning_saves_and_resumes_in_the_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/srd-2014-wizard"), &pack);
    fs::write(
        pack.join(".storyforge-save.ron"),
        include_str!("../../../scripts/fixtures/srd2014-wizard-chain-lightning.ron"),
    )
    .unwrap();
    let cast = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p\n:keys z\n:confirm\n:quit\n",
    ));
    assert!(cast.contains("Spell cast resolved."), "{cast}");
    assert!(cast.contains("srd2014.damage.lightning"), "{cast}");
    assert!(cast.contains("core.ability.dexterity"), "{cast}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(!resumed.contains("Event: TargetedSpellCast"), "{resumed}");
}

#[test]
fn wizard_meteor_swarm_casts_and_resumes_in_both_editions() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    for (edition, fixture) in [
        (
            "2014",
            include_str!("../../../scripts/fixtures/srd2014-wizard-meteor-swarm.ron"),
        ),
        (
            "2024",
            include_str!("../../../scripts/fixtures/srd2024-wizard-meteor-swarm.ron"),
        ),
    ] {
        let pack = temporary.0.join(edition);
        let settings = temporary.0.join(format!("{edition}.ron"));
        copy_pack(&root.join(format!("campaigns/srd-{edition}-wizard")), &pack);
        fs::write(pack.join(".storyforge-save.ron"), fixture).unwrap();
        let cast = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            ":keys p\n:keys z\n:confirm\n:quit\n",
        ));
        assert!(cast.contains("Spell cast resolved."), "{cast}");
        assert!(cast.contains("core.ability.dexterity"), "{cast}");
        assert!(
            cast.contains(&format!("srd{edition}.damage.fire")),
            "{cast}"
        );
        assert!(
            cast.contains(&format!("srd{edition}.damage.bludgeoning")),
            "{cast}"
        );
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
        assert!(!resumed.contains("Event: TargetedSpellCast"), "{resumed}");
    }
}

#[test]
fn wizard_2014_blight_saves_and_resumes_in_the_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/srd-2014-wizard"), &pack);
    fs::write(
        pack.join(".storyforge-save.ron"),
        include_str!("../../../scripts/fixtures/srd2014-wizard-blight.ron"),
    )
    .unwrap();
    let cast = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p\n:keys z\n:confirm\n:quit\n",
    ));
    assert!(cast.contains("Spell cast resolved."), "{cast}");
    assert!(cast.contains("srd2014.damage.necrotic"), "{cast}");
    assert!(cast.contains("core.ability.constitution"), "{cast}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(!resumed.contains("Event: TargetedSpellCast"), "{resumed}");
}

#[test]
fn wizard_2024_chain_lightning_saves_and_resumes_in_the_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/srd-2024-wizard"), &pack);
    fs::write(
        pack.join(".storyforge-save.ron"),
        include_str!("../../../scripts/fixtures/srd2024-wizard-chain-lightning.ron"),
    )
    .unwrap();
    let cast = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p\n:keys z\n:confirm\n:quit\n",
    ));
    assert!(cast.contains("Spell cast resolved."), "{cast}");
    assert!(cast.contains("srd2024.damage.lightning"), "{cast}");
    assert!(cast.contains("core.ability.dexterity"), "{cast}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(!resumed.contains("Event: TargetedSpellCast"), "{resumed}");
}

#[test]
fn wizard_2014_sunburst_disadvantages_undead_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/srd-2014-wizard"), &pack);
    fs::write(
        pack.join(".storyforge-save.ron"),
        include_str!("../../../scripts/fixtures/srd2014-wizard-sunburst.ron"),
    )
    .unwrap();
    let cast = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p\n:keys z\n:confirm\n:quit\n",
    ));
    assert!(cast.contains("Spell cast resolved."), "{cast}");
    assert!(cast.contains("srd2014.damage.radiant"), "{cast}");
    assert!(cast.contains("mode:Disadvantage"), "{cast}");
    assert!(cast.contains("CombatConditionSaveResolved"), "{cast}");
    assert!(
        cast.contains("srd2014.condition.sunburst-blinded"),
        "{cast}"
    );
    assert!(cast.contains(
        "label:\"Blinded: Constitution save at end of turn\",dice:[(count:1,sides:20)],modifier:1,mode:Normal"
    ), "{cast}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(!resumed.contains("Event: TargetedSpellCast"), "{resumed}");
}

#[test]
fn wizard_2024_sunburst_casts_and_resumes_in_the_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/srd-2024-wizard"), &pack);
    fs::write(
        pack.join(".storyforge-save.ron"),
        include_str!("../../../scripts/fixtures/srd2024-wizard-sunburst.ron"),
    )
    .unwrap();
    let cast = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p\n:keys z\n:confirm\n:quit\n",
    ));
    assert!(cast.contains("Spell cast resolved."), "{cast}");
    assert!(cast.contains("srd2024.damage.radiant"), "{cast}");
    assert!(cast.contains("core.ability.constitution"), "{cast}");
    assert!(cast.contains("CombatConditionSaveResolved"), "{cast}");
    assert!(
        cast.contains("srd2024.condition.sunburst-blinded"),
        "{cast}"
    );
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(!resumed.contains("Event: TargetedSpellCast"), "{resumed}");
}

#[test]
fn wizard_2024_blight_saves_and_resumes_in_the_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/srd-2024-wizard"), &pack);
    fs::write(
        pack.join(".storyforge-save.ron"),
        include_str!("../../../scripts/fixtures/srd2024-wizard-blight.ron"),
    )
    .unwrap();
    let cast = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p\n:keys z\n:confirm\n:quit\n",
    ));
    assert!(cast.contains("Spell cast resolved."), "{cast}");
    assert!(cast.contains("srd2024.damage.necrotic"), "{cast}");
    assert!(cast.contains("core.ability.constitution"), "{cast}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(!resumed.contains("Event: TargetedSpellCast"), "{resumed}");
}

#[test]
fn wizard_2014_stoneskin_resists_nonmagical_damage_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/srd-2014-wizard"), &pack);
    fs::write(
        pack.join(".storyforge-save.ron"),
        include_str!("../../../scripts/fixtures/srd2014-wizard-stoneskin.ron"),
    )
    .unwrap();
    let cast = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p\n:keys z\n:confirm\n:quit\n",
    ));
    assert!(cast.contains("Spell cast resolved."), "{cast}");
    assert!(cast.contains("srd2014.condition.stoneskin"), "{cast}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":back\n:quit\n"));
    assert!(
        resumed.contains("damage_type:\"srd2014.damage.slashing\""),
        "{resumed}"
    );
    assert!(resumed.contains("resisted:true"), "{resumed}");
    assert!(
        resumed.contains("Stoneskin: Constitution concentration save"),
        "{resumed}"
    );
    let final_resume = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(
        !final_resume.contains("Event: TargetedSpellCast"),
        "{final_resume}"
    );
}

#[test]
fn wizard_2024_stoneskin_resists_physical_damage_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/srd-2024-wizard"), &pack);
    fs::write(
        pack.join(".storyforge-save.ron"),
        include_str!("../../../scripts/fixtures/srd2024-wizard-stoneskin.ron"),
    )
    .unwrap();
    let cast = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p\n:keys z\n:confirm\n:quit\n",
    ));
    assert!(cast.contains("Spell cast resolved."), "{cast}");
    assert!(cast.contains("srd2024.condition.stoneskin"), "{cast}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":back\n:quit\n"));
    assert!(
        resumed.contains("damage_type:\"srd2024.damage.slashing\""),
        "{resumed}"
    );
    assert!(resumed.contains("resisted:true"), "{resumed}");
    assert!(
        resumed.contains("Stoneskin: Constitution concentration save"),
        "{resumed}"
    );
    let final_resume = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(
        !final_resume.contains("Event: TargetedSpellCast"),
        "{final_resume}"
    );
}

#[test]
fn wizard_cone_of_cold_saves_and_resumes_in_the_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/srd-2024-wizard"), &pack);
    fs::write(
        pack.join(".storyforge-save.ron"),
        include_str!("../../../scripts/fixtures/srd2024-wizard-cone-of-cold.ron"),
    )
    .unwrap();
    let cast = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p\n:keys z\n:confirm\n:quit\n",
    ));
    assert!(cast.contains("Spell cast resolved."), "{cast}");
    assert!(cast.contains("srd2024.damage.cold"), "{cast}");
    assert!(cast.contains("core.ability.constitution"), "{cast}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(!resumed.contains("Event: TargetedSpellCast"), "{resumed}");
}

#[test]
fn wizard_hold_monster_repeats_saves_and_resumes_concentration() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/srd-2024-wizard"), &pack);
    fs::write(
        pack.join(".storyforge-save.ron"),
        include_str!("../../../scripts/fixtures/srd2024-wizard-hold-monster.ron"),
    )
    .unwrap();
    let cast = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p\n:keys z\n:confirm\n:quit\n",
    ));
    assert!(cast.contains("Spell cast resolved."), "{cast}");
    assert!(cast.contains("srd2024.condition.paralyzed"), "{cast}");
    assert!(cast.contains("CombatConditionSaveResolved"), "{cast}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    let release = action_number(&resumed, "Release concentration");
    let released = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{release}\n:quit\n"),
    ));
    assert!(released.contains("ConcentrationReleased"), "{released}");
}

#[test]
fn wizard_hold_person_repeats_saves_and_resumes_concentration() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/srd-2024-wizard"), &pack);
    fs::write(
        pack.join(".storyforge-save.ron"),
        include_str!("../../../scripts/fixtures/srd2024-wizard-hold-person.ron"),
    )
    .unwrap();
    let cast = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys p\n:keys z\n:confirm\n:quit\n",
    ));
    assert!(cast.contains("Spell cast resolved."), "{cast}");
    assert!(cast.contains("srd2024.condition.paralyzed"), "{cast}");
    assert!(cast.contains("CombatConditionSaveResolved"), "{cast}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    let release = action_number(&resumed, "Release concentration");
    let released = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{release}\n:quit\n"),
    ));
    assert!(released.contains("ConcentrationReleased"), "{released}");
}

#[test]
fn wizard_2014_level_two_spells_are_playable_in_the_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    // This circle targets its partner, so Blur correctly leaves that attack normal.
    for (name, input, expected) in [
        (
            "blur",
            "1\n:keys p\n:keys z\n:confirm\n:quit\n",
            "mode:Normal",
        ),
        (
            "ray",
            "1\n:keys p\n:keys Down z\n:confirm\n:quit\n",
            "RangedSpellAttack(roll:",
        ),
        (
            "shatter",
            "1\n:keys p\n:keys Down Down z\n:keys o\n:confirm\n:quit\n",
            "roll_mode:Disadvantage",
        ),
        (
            "fog",
            "1\n:keys p\n:keys Down Down Down z\n:confirm\n:quit\n",
            "CombatAreaCreated",
        ),
    ] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/srd-2014-wizard"), &pack);
        fs::write(
            pack.join(".storyforge-save.ron"),
            include_str!("../../../scripts/fixtures/srd2014-wizard-level-two-spells.ron"),
        )
        .unwrap();
        let output = transcript_stdout(&run_transcript(&pack, &settings, input));
        assert!(output.contains("Spell cast resolved."), "{output}");
        assert!(output.contains(expected), "{output}");
        if name == "ray" {
            assert_eq!(output.matches("RangedSpellAttack(roll:").count(), 3);
        }
        if name == "shatter" {
            assert!(
                output.contains("area_center_feet_from_player:Some(35)"),
                "{output}"
            );
        }
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
        assert!(
            resumed.contains("Duel") || resumed.contains("Practice Echo"),
            "{resumed}"
        );
        assert!(!resumed.contains("Event: TargetedSpellCast"), "{resumed}");
    }
}

#[test]
fn wizard_level_two_spells_are_playable_in_the_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    for (name, input, expected) in [
        (
            "ray",
            "1\n:keys p\n:keys z\n:confirm\n:quit\n",
            "RangedSpellAttack(roll:",
        ),
        (
            "shatter",
            "1\n:keys p\n:keys Down z\n:keys o\n:confirm\n:quit\n",
            "roll_mode:Disadvantage",
        ),
    ] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/srd-2024-wizard"), &pack);
        fs::write(
            pack.join(".storyforge-save.ron"),
            include_str!("../../../scripts/fixtures/srd2024-wizard-level-two-spells.ron"),
        )
        .unwrap();
        let output = transcript_stdout(&run_transcript(&pack, &settings, input));
        assert!(output.contains("Spell cast resolved."), "{output}");
        assert!(output.contains(expected), "{output}");
        if name == "ray" {
            assert_eq!(output.matches("RangedSpellAttack(roll:").count(), 3);
        } else {
            assert!(output.contains("Shatter shared area damage"), "{output}");
            assert!(
                output.contains("area_center_feet_from_player:Some(35)"),
                "{output}"
            );
        }
        let resume_input = if name == "shatter" {
            ":back\n:keys p\n:quit\n"
        } else {
            ":keys p\n:quit\n"
        };
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, resume_input));
        assert!(
            resumed.contains("Level 2: Scorching Ray [prepared]"),
            "{resumed}"
        );
        assert!(resumed.contains("Level 2: Shatter [prepared]"), "{resumed}");
    }
}

#[test]
fn observatory_surrender_terms_survive_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    for (name, response, expected) in [
        ("accept", "1", "CombatSurrenderResolved(response:Accept)"),
        ("refuse", "2", "CombatSurrenderResolved(response:Refuse)"),
    ] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/shattered-observatory"), &pack);
        let initial = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{creation}\n1\n1\n1\n3\n:quit\n"),
        ));
        assert!(initial.contains("CombatSurrenderOffered"), "{initial}");
        assert!(
            initial.contains("CombatSurrenderTermsRequested"),
            "{initial}"
        );
        let resumed = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{response}\n:quit\n"),
        ));
        assert!(resumed.contains(expected), "{resumed}");
        assert!(!resumed.contains("Event: CombatSurrenderOffered"));
        if name == "accept" {
            assert!(resumed.contains(
                "CombatObjectiveCompleted(objective:\"observatory.objective.surrender\")"
            ));
            assert!(resumed.contains("CombatEnded(outcome:Victory"));
        } else {
            assert!(!resumed.contains("CombatEnded("));
        }
    }
}

#[test]
fn wizard_2014_dispel_magic_ends_multiple_spells_in_the_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/srd-2014-wizard"), &pack);
    let fixture = include_str!("../../../scripts/fixtures/srd2014-wizard-level-two-spells.ron")
        .replace("\r\n", "\n");
    let prepared = concat!(
        "prepared_spells: [\n",
        "                        \"srd2014.spell.blur\",\n",
        "                        \"srd2014.spell.scorching-ray\",\n",
        "                        \"srd2014.spell.shatter\",\n",
        "                        \"srd2014.spell.fog-cloud\",\n",
        "                        \"srd2014.spell.fireball\",\n",
    );
    assert_eq!(fixture.matches(prepared).count(), 2);
    let fixture = fixture.replace(
        prepared,
        "prepared_spells: [\n                        \"srd2014.spell.blur\",\n",
    );
    let armor = "                        \"srd2014.spell.mage-armor\",\n";
    assert_eq!(fixture.matches(armor).count(), 2);
    let fixture = fixture.replace(armor, "");
    let blur = "\"srd2014.spell.blur\",";
    assert_eq!(fixture.matches(blur).count(), 4);
    let fixture = fixture.replace(blur, &format!("{blur}\n                        \"srd2014.spell.mage-armor\",\n                        \"srd2014.spell.dispel-magic\","));
    let shield = "                        \"srd2014.spell.shield\",\n";
    assert_eq!(fixture.matches(shield).count(), 2);
    fs::write(
        pack.join(".storyforge-save.ron"),
        fixture.replace(shield, ""),
    )
    .unwrap();
    let output = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        "1\n:keys p\n:keys z\n:confirm\n:back\n:keys p\n:keys Down z\n:confirm\n:back\n:keys p\n:keys Down Down z Tab\n:confirm\n:quit\n",
    ));
    let dispel = output
        .lines()
        .find(|line| line.contains("AllSpellsDispelled"))
        .unwrap_or_else(|| panic!("Dispel Magic did not resolve: {output}"));
    assert_eq!(dispel.matches("DispelResolved(").count(), 2, "{dispel}");
    assert!(dispel.contains("srd2014.spell.blur"), "{dispel}");
    assert!(dispel.contains("srd2014.spell.mage-armor"), "{dispel}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(!resumed.contains("You: Mage Armor"), "{resumed}");
    assert!(!resumed.contains("You: Blur"), "{resumed}");
}

#[test]
fn wizard_dispel_magic_ends_multiple_spells_in_the_terminal() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/srd-2024-wizard"), &pack);
    let fixture =
        include_str!("../../../scripts/fixtures/srd2024-wizard-blur.ron").replace("\r\n", "\n");
    let blur = "\"srd2024.spell.blur\",";
    assert_eq!(fixture.matches(blur).count(), 4);
    let fixture = fixture.replace(
        blur,
        &format!("{blur}\n                        \"srd2024.spell.dispel-magic\","),
    );
    let prepared = format!("prepared_spells: [\n                        {blur}");
    assert_eq!(fixture.matches(&prepared).count(), 2);
    let fixture = fixture
        .replace(
            &prepared,
            &format!("{prepared}\n                        \"srd2024.spell.mage-armor\","),
        )
        .lines()
        .filter(|line| !line.contains("\"srd2024.spell.shield\","))
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(pack.join(".storyforge-save.ron"), fixture).unwrap();
    let output = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        "1\n:keys p\n:keys Down Down Down Down Down Down Down Down z\n:confirm\n:back\n:keys p\n:keys z\n:confirm\n:back\n:keys p\n:keys Down z Tab\n:confirm\n:quit\n",
    ));
    let dispel = output
        .lines()
        .find(|line| line.contains("AllSpellsDispelled"))
        .unwrap();
    assert_eq!(dispel.matches("DispelResolved(").count(), 2, "{dispel}");
    assert!(dispel.contains("srd2024.spell.blur"), "{dispel}");
    assert!(dispel.contains("srd2024.spell.mage-armor"), "{dispel}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(!resumed.contains("You: Mage Armor"), "{resumed}");
    assert!(!resumed.contains("You: Blur"), "{resumed}");
}

#[test]
fn wizard_signature_spells_are_selectable_and_survive_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("signature");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/srd-2024-wizard"), &pack);
    let fixture = include_str!("../../../scripts/fixtures/srd2024-wizard-memorize.ron");
    assert_eq!(fixture.matches("level: 5,").count(), 2);
    assert_eq!(fixture.matches("experience: 6500,").count(), 2);
    let ray = "\"srd2024.spell.ray-of-sickness\",";
    assert_eq!(fixture.matches(ray).count(), 2);
    let fixture = fixture
        .replace("level: 5,", "level: 20,")
        .replace("experience: 6500,", "experience: 500000,")
        .replace(ray, &format!("{ray}\n                        \"srd2024.spell.fireball\",\n                        \"srd2024.spell.lightning-bolt\","));
    fs::write(pack.join(".storyforge-save.ron"), fixture).unwrap();
    let selected = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        ":keys E\n:keys Down Down\n:confirm\n:keys Down Down\n:confirm\n:back\n:keys p\n:quit\n",
    ));
    assert!(
        selected.contains("option:\"srd2024.spell.fireball\""),
        "{selected}"
    );
    assert!(
        selected.contains("option:\"srd2024.spell.lightning-bolt\""),
        "{selected}"
    );
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":keys p\n:quit\n"));
    assert!(
        resumed.contains("Level 3: Fireball [prepared]"),
        "{resumed}"
    );
    assert!(
        resumed.contains("Level 3: Lightning Bolt [prepared]"),
        "{resumed}"
    );
}

#[test]
fn wizard_ice_storm_casts_and_resumes_in_both_editions() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    for (edition, fixture) in [
        (
            "2014",
            include_str!("../../../scripts/fixtures/srd2014-wizard-ice-storm.ron"),
        ),
        (
            "2024",
            include_str!("../../../scripts/fixtures/srd2024-wizard-ice-storm.ron"),
        ),
    ] {
        let pack = temporary.0.join(edition);
        let settings = temporary.0.join(format!("{edition}.ron"));
        copy_pack(&root.join(format!("campaigns/srd-{edition}-wizard")), &pack);
        fs::write(pack.join(".storyforge-save.ron"), fixture).unwrap();
        let cast = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            ":keys p\n:keys z\n:confirm\n:quit\n",
        ));
        assert!(cast.contains("Spell cast resolved."), "{cast}");
        assert!(cast.contains("core.ability.dexterity"), "{cast}");
        assert!(
            cast.contains(&format!("srd{edition}.damage.cold")),
            "{cast}"
        );
        assert!(
            cast.contains(&format!("srd{edition}.damage.bludgeoning")),
            "{cast}"
        );
        let save = fs::read_to_string(pack.join(".storyforge-save.ron")).unwrap();
        assert!(save.contains("DifficultTerrain"), "{save}");
        let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
        assert!(!resumed.contains("Event: TargetedSpellCast"), "{resumed}");
    }
}

#[test]
fn tactical_retrieval_is_playable_and_resumes() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let pack = temporary.0.join("pack");
    let settings = temporary.0.join("settings.ron");
    copy_pack(&root.join("campaigns/tactical-demo"), &pack);
    let manifest = pack.join("campaign.toml");
    let contents = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, format!("{contents}\ninventory-capacity = 12\n")).unwrap();
    let scene_path = pack.join("scenes/courtyard.ron");
    let scene = fs::read_to_string(&scene_path).unwrap()
        .replace(r#"title: "Ward switch""#, r#"title: "Ward control cache""#)
        .replace(
            r#"id: "tactics.objective.disable-ward", title: "Disable the ward""#,
            r#"id: "tactics.objective.retrieve-supplies", title: "Recover the ward supplies""#,
        )
        .replace(
            r#"DisableInteractable("tactics.interaction.ward-switch")"#,
            r#"RetrieveItem(interactable: "tactics.interaction.ward-switch", item: "core.item.rations")"#,
        );
    fs::write(scene_path, scene).unwrap();
    fs::write(
        pack.join("world.ron"),
        include_str!("../../../scripts/fixtures/tactical-courtyard-world.ron"),
    )
    .unwrap();
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    let entered = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{creation}\n3\n:quit\n"),
    ));
    let retrieve = action_number(&entered, "Retrieve Ward control cache");
    let resolved = transcript_stdout(&run_transcript(
        &pack,
        &settings,
        &format!("{retrieve}\n:quit\n"),
    ));
    assert!(resolved.contains("CombatObjectiveCompleted"), "{resolved}");
    assert!(resolved.contains("core.item.rations"), "{resolved}");
    let resumed = transcript_stdout(&run_transcript(&pack, &settings, ":quit\n"));
    assert!(
        !resumed.contains("Event: CombatInteractableUsed"),
        "{resumed}"
    );
}

#[test]
fn opponent_surrender_demand_is_playable_after_resume() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    for (name, response, expected) in [
        ("accept", "1", "CombatEnded(outcome:Defeat"),
        ("refuse", "2", "CombatRoundAdvanced(round:2)"),
    ] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/tactical-demo"), &pack);
        let path = pack.join("scenes/courtyard.ron");
        let scene = fs::read_to_string(&path).unwrap();
        let anchor = "                counters: [(id: \"tactics.counter.focus\"";
        assert_eq!(scene.matches(anchor).count(), 1);
        let goal = include_str!("../../../scripts/fixtures/tactical-force-surrender-goal.ron");
        fs::write(path, scene.replace(anchor, &format!("{goal}{anchor}"))).unwrap();
        let offered = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{creation}\n7\n5\n:quit\n"),
        ));
        assert!(
            offered.contains("CombatPlayerSurrenderDemanded"),
            "{offered}"
        );
        assert!(
            offered.contains("1. Surrender") && offered.contains("2. Refuse to surrender"),
            "{offered}"
        );
        let resumed = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{response}\n:quit\n"),
        ));
        assert!(resumed.contains(expected), "{resumed}");
        assert!(
            !resumed.contains("Event: CombatPlayerSurrenderDemanded"),
            "{resumed}"
        );
    }
}

#[test]
fn protected_target_drill_is_playable() {
    let temporary = TestDirectory::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let anchor = "        (id: \"counter\", label: \"Practice preparing a counter.\"";
    let drill = include_str!("../../../scripts/fixtures/tactical-protected-target.ron");
    let creation = include_str!("../../../scripts/arc-demo-transcript.txt")
        .lines()
        .take(26)
        .collect::<Vec<_>>()
        .join("\n");
    for (name, response, expected, disabled) in [
        ("spell", "1", "CombatEnded(outcome:Defeat", true),
        ("escape", "4", "CombatEnded(outcome:Victory", false),
    ] {
        let pack = temporary.0.join(name);
        let settings = temporary.0.join(format!("{name}.ron"));
        copy_pack(&root.join("campaigns/tactical-demo"), &pack);
        let path = pack.join("scenes/courtyard.ron");
        let scene = fs::read_to_string(&path).unwrap();
        assert_eq!(scene.matches(anchor).count(), 1);
        fs::write(path, scene.replace(anchor, &format!("{drill}{anchor}"))).unwrap();
        let started = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{creation}\n7\n4\n:quit\n"),
        ));
        assert!(
            !started.contains("Event: CombatOpponentDisabledTarget"),
            "{started}"
        );
        let resumed = transcript_stdout(&run_transcript(
            &pack,
            &settings,
            &format!("{response}\n:quit\n"),
        ));
        assert_eq!(
            resumed.contains("Event: CombatOpponentDisabledTarget"),
            disabled,
            "{resumed}"
        );
        assert!(resumed.contains(expected), "{resumed}");
    }
}
