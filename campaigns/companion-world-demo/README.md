# Iona's Bell Research

This original fixture demonstrates a companion goal, scheduled downtime,
weekly limits, a requested scene and travel during recall. Use an isolated
copy when playing.

```powershell
cargo run -p storyforge-tui -- validate --pack campaigns/companion-world-demo --strict
cargo run -p storyforge-tui -- doctor --pack campaigns/companion-world-demo
cargo run -p storyforge-tui -- play --pack <isolated-copy>
```

Recruit Iona with `U`, then move her to reserve. Open `Z` and start The
Silent Bell. Assign Collect bell accounts twice, using `m`, `W` and the
120-minute preview to advance the clock as needed. Read each return summary
in the planner. Assign Survey the ward, advance to its return, and choose
Help with The Silent Bell. In the requested scene, open `Z` and select
Help Iona inspect the ward. The goal completes once.

In a fresh copy, assign an account activity and travel to the Road Archive.
Use `Z` to recall Iona. The return takes the authored 15 minutes. Save and
resume during the return, then wait for the summary. The interrupted activity
grants its interruption stress and no goal progress.

The Monday watch window runs from minute 600 to 720. An assignment that
overlaps it is unavailable. Weekly limits count interrupted assignments too.
The ruleset attribution is in `ruleset/ATTRIBUTION.md`.
