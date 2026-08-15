# DOS combat maps (`*.CON`)

DOS tactical battlefields are fixed-size 192-byte files. Surface encounters currently
select `MARSH.CON`, `GRASS.CON`, `BRUSH.CON`, `FOREST.CON`, or `HILL.CON` from the
overworld terrain where the creature was spawned.

| Offset | Length | Meaning |
| --- | ---: | --- |
| `0x00` | 16 | Creature starting X coordinates |
| `0x10` | 16 | Creature starting Y coordinates |
| `0x20` | 8 | Party starting X coordinates |
| `0x28` | 8 | Party starting Y coordinates |
| `0x30` | 16 | Uninterpreted data |
| `0x40` | 121 | Row-major 11×11 tile IDs |
| `0xB9` | 7 | Uninterpreted trailing data |

Coordinates are zero-based and must be in the range 0–10. Tile bytes map directly to
the DOS `SHAPES.EGA` tile IDs. The core receives the decoded map and starting positions
through release-neutral combat types; it has no dependency on this byte layout.

The original encounter-size roll is bounded to twice the active party size and then
limited by the 16 creature positions in the file. Every living, conscious party member is
deployed at the matching party position, up to the eight slots present in the file. Party
members act in roster order, followed by one enemy round.

Creature identity and statistics are not stored in `.CON`; they are rules data supplied
separately by the DOS adapter. The 16 land creatures eligible for overworld encounters are
orc, skeleton, rogue, python, ettin, headless, cyclops, wisp, mage, liche, lava lizard,
zorn, daemon, hydra, dragon, and balron. Their base shapes begin at `SHAPES.EGA` tile 192
and advance in groups of four animation frames, placing Python at tile 204. Each creature
advances independently through those frames on the DOS presentation's four-Hz animation
clock. The first four are eligible initially, the next four after 20,000 moves, and the
remainder after 30,000. Selection applies the era mask to two independent 0–15 rolls.

Initial monster HP uses the DOS roll `(random(base HP) | base HP / 2)`, with a floor of
24. The combat party overview uses glyph `0x08` between the active member's number and
name and inverts that member's complete status row. The command area announces the active
member as `<name> with <weapon>`.

The current engine has not completed the fidelity work for hit chance, attack damage,
armor defense, or creature-specific attacks and abilities. These must be verified against
the DOS behavior before the combat implementation is considered complete.

Equipped weapon IDs are read from the party state and translated by the DOS adapter into
damage and reach. Missile weapons trace a cardinal line until they hit a creature, party
member, blocking tile, or map edge. A halberd reaches two tiles and can strike across a
companion. Other weapons attack an adjacent tile.
