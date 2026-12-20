# The Lantern Keeper

This public fixture demonstrates an authored NPC interaction, a timed memory,
and a conversation recorded in the save. It uses the shared 2014 SRD ruleset.

Run from the workspace root with an isolated copy of this folder. Keep its
relative ruleset path valid, or play the bundled folder and retain its save.

```powershell
cargo run -p storyforge-tui -- play --pack campaigns/relationship-demo
```

Finish character creation, then press `O` in the Lantern Hall. Select the
offer of help and press Enter. Move down to the discussion and press Enter.
The details show the changed trust and the discussed memory. Press Esc, quit
with `q`, and relaunch the same pack to verify the saved relationship. The
offer becomes available again after 60 world minutes. The memory expires for
discussion after 1,440 minutes and remains in the history.
