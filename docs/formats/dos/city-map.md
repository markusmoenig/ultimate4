# DOS `.ULT` city maps

The DOS city and castle files contain a 32×32 map followed by 32 parallel NPC records. The
known English files are 1,280 bytes long.

## Tile grid

The first 1,024 bytes are a headerless, row-major tile grid. Each byte indexes the installed
`SHAPES.EGA` tile set directly:

```text
offset = y * 32 + x
```

Unlike `WORLD.MAP`, city data is not chunked and its edges do not wrap. The original game
renders grass outside the grid. Walking beyond an edge exits to the parent overworld
location.

## NPC records

The final 256 bytes are eight arrays of 32 bytes:

| Offset | Field |
| ---: | --- |
| `0x400` | Tile identifier |
| `0x420` | X coordinate |
| `0x440` | Y coordinate |
| `0x460` | Previous tile identifier |
| `0x480` | Reserved movement state |
| `0x4A0` | Reserved movement state |
| `0x4C0` | Movement behavior |
| `0x4E0` | Conversation index |

The engine imports NPC tiles, starting positions, movement behavior, and conversation indices.
Movement values `0`, `1`, `0x80`, and `0xFF` represent fixed, wandering, following, and
attacking behavior. Unknown values are retained and treated as stationary. The mutable
previous-tile fields are not active yet.

Standard town dialogue is stored as fixed 288-byte records in the matching `.TLK` file.
Each record begins with three behavior bytes followed by twelve null-terminated strings:
name, pronoun, description, job, health, two custom responses, a question, yes/no replies,
and two custom keywords. The first behavior byte selects which response triggers the
follow-up question.

The Talk state accepts the four standard information topics, both custom keywords, and
yes/no answers. NPC hostility probabilities, voice lines, joining, donations, vendor roles,
and virtue effects remain future work.

## Surface location catalog

The DOS adapter describes every town and castle entered directly from `WORLD.MAP`.
The engine receives ordinary `LocationMap` values and contains no place-specific logic.

| Location | Map | Overworld entrance | Local start |
| --- | --- | ---: | ---: |
| Britannia | `LCB_1.ULT` | `(86,107)` | `(15,30)` |
| Lycaeum | `LYCAEUM.ULT` | `(218,107)` | `(15,30)` |
| Empath Abbey | `EMPATH.ULT` | `(28,50)` | `(15,30)` |
| Serpents Hold | `SERPENT.ULT` | `(146,241)` | `(15,30)` |
| Moonglow | `MOONGLOW.ULT` | `(232,135)` | `(1,15)` |
| Britain | `BRITAIN.ULT` | `(82,106)` | `(1,15)` |
| Jhelom | `JHELOM.ULT` | `(36,222)` | `(1,15)` |
| Yew | `YEW.ULT` | `(58,43)` | `(1,15)` |
| Minoc | `MINOC.ULT` | `(159,20)` | `(1,15)` |
| Trinsic | `TRINSIC.ULT` | `(106,184)` | `(1,15)` |
| Skara Brae | `SKARA.ULT` | `(22,128)` | `(1,15)` |
| Magincia | `MAGINCIA.ULT` | `(187,169)` | `(1,15)` |
| Paws | `PAWS.ULT` | `(98,145)` | `(1,15)` |
| Buccaneers Den | `DEN.ULT` | `(136,158)` | `(1,15)` |
| Vesper | `VESPER.ULT` | `(201,59)` | `(1,15)` |
| Cove | `COVE.ULT` | `(136,90)` | `(1,15)` |

`LCB_2.ULT`, the upper floor of Britannia, has no overworld entrance. Two bidirectional
stair portals connect it to `LCB_1.ULT` at `(3,3)` and `(27,3)`. Portals use stable,
release-neutral location IDs in the core; the DOS adapter supplies the file and coordinate
mapping.

Tests use generated `.ULT`-shaped buffers and do not store the original map.

## Reference

- [xu4 source repository](https://sourceforge.net/p/xu4/engine/ci/master/tree/)
