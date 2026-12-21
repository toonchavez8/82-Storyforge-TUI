# The Three Watches

This public fixture exercises the three-arc progression with short level ranges.
Run an isolated copy from the workspace root.

```powershell
cargo run -p storyforge-tui -- play --pack campaigns/arc-demo
```

Open `G` in Reconstruction to preview the blocked transition. Cancel it, record
the charter, and complete the watch training in the story actions. Press `u` to
level up. Open `G`, preview, and confirm the transition. Repeat the decision,
training, and level-up in Fracture to reach Convergence. The campaign panel
shows the pressure and decision history. Each confirmation creates a protected
pre-transition save in the campaign folder.

In Convergence, choose one of the three future decisions, select
**Evaluate endings**, and select the eligible ending. Use `F` in
Reconstruction to record the watch's supply action before transitioning.
Leadership changes in Fracture while the reputation ledger is retained.

## Companion conversation playtest

Prepare a fresh copy with the keeper's conversation gate enabled.

```powershell
& .\scripts\prepare-before-arc-conversation-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/before-arc-conversation-playtest
```

In Reconstruction, open `U` and recruit Iona. Return to the story, open
`G`, and select **Preview next arc**. The preview lists the conversation
among its blockers. Return to the story and open `U` again. Select **New
conversation**, then return to Reconstruction from the briefing. Open `G`
and cancel the old preview. Record the charter, complete training, and level
up with `u`. Preview the next arc again and confirm the transition.

You can close and resume the game after previewing or starting the conversation.
The playtest script preserves existing directories and accepts `-Destination`
to choose another path.

For a fresh run, copy this folder under `target` and use the copy as `--pack`.
The ruleset is included. Restore a protected save by copying it to
`.storyforge-save.ron` in that isolated copy while the game is closed.
The demo offers two new spells at each of the two required level-ups. Its
small catalog and single-opponent spell resolution serve the three-arc test.
The bundled SRD attribution is in `ruleset/ATTRIBUTION.md`.

The December 20 terminal run reached level 3 and the council ending. The
integration test covers all three ending branches, protected-state
serialization, faction continuity, and missing or changed pack fingerprints.

## Accessibility and transcript play

Preferences are stored separately from saves in the Storyforge configuration
directory. Set `STORYFORGE_SETTINGS` to a file path to isolate a test profile.

```powershell
cargo run -p storyforge-tui -- settings --color no-color --borders ascii --reduced-motion true
cargo run -p storyforge-tui -- settings --instant-text true --persistent-hints true
cargo run -p storyforge-tui -- play --pack <isolated-copy>
```

Use `settings` without options to inspect preferences. `--color` also accepts
`true-color`, `ansi256`, and `ansi16`. Set `--confirm-combat-actions true` to
request a second confirmation. A content tag can be set with
`--content tag.id=reduce` or `--content tag.id=skip`. Authors can supply
`reduced_body` or an unconditional `skip_choice` on tagged scenes. The campaign
notice lists declared tags before play. This fixture has no sensitive scene tags.

For timed reveals, set `--instant-text false --reduced-motion false`.
The next key completes the reveal. A further key performs the requested action.
Reduced motion displays the final animation frame immediately.

The line-oriented route uses the same game commands and records full events.
Copy the pack to a new directory before replaying it.

```powershell
$copy = 'target/three-watches-transcript'
if (Test-Path -LiteralPath $copy) { throw 'Choose a new copy path' }
Copy-Item -LiteralPath campaigns/arc-demo -Destination $copy -Recurse
Get-Content scripts/arc-demo-transcript.txt | cargo run -p storyforge-tui -- play --pack $copy --transcript
```

Interactive transcript input accepts numbered actions, `:confirm`, `:type TEXT`,
`:keys G Enter`, `:back`, and `:quit`. Use `:keys Tab` to change level-up sections.
The script reaches the council ending. Snapshots cover the compact and standard
layouts, no-color and ASCII presentation, reduced motion, and the size warning.

Art catalogs live under `art/**/art.ron`. Each variant names a UTF-8 text file
and its minimum panel dimensions. Optional animation frames share dimensions
and use a bounded duration and loop count. Unicode art requires an ASCII fallback
asset. Public art requires attribution. The beacon catalog is an original example.
