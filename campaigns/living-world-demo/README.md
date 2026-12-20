# The Morning Exchange

This original fixture uses the shared world clock for weekly NPC locations,
calendar activities, time-sensitive dialogue, and daily shop restocking.

Run an isolated copy with `play --pack <copy>`. Finish character creation,
then press `D` to inspect the planner. Open the supply desk with `S` while it
is closed. Press `x` to preview the wait until opening and confirm with Enter.
At 08:00, return to the story with Esc and open `S` to check the stock.
Return to the map with `m`. At 09:00 on the first day, Mira moves
to the Teaching Garden. Travel there and inspect the map. At 11:00 the lesson
ends and she returns to the hall.

At the garden, press `J` and Enter to gather edible roots. Continue until the
node is depleted. The next daily boundary replenishes one unit, up to capacity.
Open `O` while Mira and Omar meet in the garden. Listen to the delivery
report from either speaker. The relationship panel keeps the version you heard.
Keep at least two roots, return to the hall, and press `O` to offer one to
Mira. An immediate second offer is rejected and leaves the remaining root
in your inventory. Wait 60 minutes to offer it again.

After sharing a root, choose Mira's reward milestone on the relationship
screen. Return to the exchange, open relationships, and dismiss her advice.
The disagreement milestone then opens a separate scene with an unconditional
return to the hall. Each milestone can be claimed once per save.
Find the delivery ledger in the hall's story choices. Open `O` and present
the evidence to a speaker who knows the report. The panel marks it disproved
for that speaker and the player.

Save during the lesson, resume, and compare the map and stock. Advance seven
days in a test using repeated waits or rests and check the same boundaries.
The bundled ruleset attribution is in `ruleset/ATTRIBUTION.md`.

The planner displays schedules and activities with no discovery condition or
with a satisfied `known_when` flag. A closed-shop preview advances at most one
day per confirmation. Use it again if the next opening is farther away.
