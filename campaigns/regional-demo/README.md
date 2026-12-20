# The Exchange District

This original fixture demonstrates regional control, faction reactions, travel
permissions, shop prices and capped income. Use an isolated copy when playing.

```powershell
cargo run -p storyforge-tui -- validate --pack campaigns/regional-demo --strict
cargo run -p storyforge-tui -- doctor --pack campaigns/regional-demo
cargo run -p storyforge-tui -- play --pack <isolated-copy>
```

After character creation, press `N` to inspect the contested district. Support
the Archive Council and reopen the panel to see control and reputation change.
The map (`m`) now permits the garden route and shows its danger and duration.
Wait two game days in increments through the map's `W` preview, then return to
the hall and claim the income through `N`. Further claims require another
period. Unclaimed income is capped.

Start a fresh copy and support the Merchants Guild instead. The supply desk
offers a reduced price when open. Request the guide through `N` to obtain the
garden permission and a shorter journey. Save during travel and resume to
check that the departure-time duration is retained.

The living-world schedule and relationship interactions remain available.
The ruleset attribution is in `ruleset/ATTRIBUTION.md`.
