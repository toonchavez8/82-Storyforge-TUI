# The Quiet Observatory

This short campaign exercises 2014 SRD Wizard creation, spell preparation,
and a practice duel. The ruleset in `ruleset/` matches
`rulesets/dnd-5e-2014-srd`. The content test checks their fingerprints.

From the workspace root, make a disposable copy and play it in a terminal.
Use a fresh destination name for each playtest.

```powershell
Copy-Item -LiteralPath campaigns/srd-2014-wizard -Destination target/observatory-playtest -Recurse
cargo run -p storyforge-tui -- play --pack target/observatory-playtest
```

Choose Human, Acolyte, and Wizard. Select two available Wizard skills, three
additional languages, a pack, and spellcasting supplies. Enter a name and
pronouns, confirm ability scores, and choose three cantrips and six spellbook
spells. Finish Review.

At the reading desk, press `r` for a long rest and select spells to prepare.
With Intelligence 14 or 15, a level-one Wizard can prepare three spells.
Open `c` for the sheet and `p` for the spellbook. Return to the story, enter
the practice circle, and cast a prepared spell. Quit and run the same command
again to check the saved character and remaining slots.

After casting a leveled spell, press `R` to begin a short rest. Select an
expended slot with Enter, then press `R` to finish. Backspace removes a
selection, and Esc cancels the rest. Arcane Recovery can be used once per
world day. The clock changes days at midnight.

The fixture covers one species, background, and class, with a limited set of
spells and equipment. The duel represents one opponent. Some spell details,
including Shield's Magic Missile immunity, remain unmodeled. Higher-level
class features and the full SRD catalogs remain open.

The embedded ruleset contains the SRD source and license credit in
`ruleset/ATTRIBUTION.md`.
After taking damage in the practice circle, return to the library and press
`R`. Add a Hit Die with Enter and press `R` to finish the short rest.
Open `c` to check the remaining Hit Dice. A long rest restores half the pool,
rounded down with a minimum of one die. Quit and relaunch to verify resume.
