# DOS `PARTY.NEW` and `PARTY.SAV`

`PARTY.NEW` is the new-game template copied to `PARTY.SAV`. Both files are 502 bytes
and share the same state layout.

The gameplay shell currently reads these verified fields:

| Offset | Size | Meaning |
| ---: | ---: | --- |
| `0x0004` | 4 | Move counter, little-endian |
| `0x0008` | 39 × 8 | Eight character records |
| `0x0140` | 4 | Food in hundredths, little-endian |
| `0x0144` | 2 | Gold, little-endian |
| `0x1D4` | 1 | X coordinate |
| `0x1D5` | 1 | Y coordinate |
| `0x1D8` | 2 | Number of active party members, little-endian |
| `0x1DA` | 2 | Transportation, little-endian |
| `0x1F4` | 2 | Current location, little-endian |

The currently consumed fields inside each 39-byte character record are:

| Record offset | Size | Meaning |
| ---: | ---: | --- |
| `0` | 2 | Current HP, little-endian |
| `16` | 2 | Equipped weapon ID, little-endian |
| `20` | 16 | Null-terminated name |
| `37` | 1 | Profession ID (`0`–`7`) |
| `38` | 1 | Status: `G`, `P`, `S`, or `D` |

The profession selects the DOS combat shape (`32`–`39`). The equipped weapon selects its
original name, attack damage, range, and polearm behavior in canonical party state. The
move counter controls which overworld creature era is eligible. Unknown profession and
weapon values are rejected. Only the declared active records are imported into the party.

Location `0x0000` denotes the surface. The known GOG `PARTY.NEW` begins on the surface
at `(86, 108)`, on foot (`0x001F`).

The uninitialized GOG `PARTY.NEW` declares zero active members. Its eight character
records are templates used by original new-game setup, so Ultimate4 does not present
them as an active party.

At runtime Ultimate4 prefers `PARTY.SAV` and falls back to `PARTY.NEW` only when no save
exists. This allows a party initialized by the original DOS new-game flow to populate the
gameplay UI without treating saved data as part of release detection.

Ultimate4 can also create the currently represented portion of a new party in memory after
the virtue questionnaire. Persisting the complete 502-byte state safely requires the
remaining character attributes and inventory fields and is deliberately deferred.

Known transportation values are also shape identifiers:

| Values | Canonical transport |
| ---: | --- |
| `0x0010`–`0x0013` | Ship, including its facing |
| `0x0014`–`0x0015` | Horse, including its facing |
| `0x0018` | Balloon |
| `0x001F` | Party on foot |

The adapter preserves the exact shape identifier for rendering while translating it to a
release-neutral transport mode for movement rules. Unknown values are rejected rather than
silently interpreted as a known transport.

## Known fixture identity

The English GOG data from macOS build `52484136091631121` has:

```text
size:   502 bytes
sha256: f647ceab6d0e9dd619335988e0dfd5dfdc5b1d7690f9eac1cf686d32f04a0acb
```

Tests use generated 502-byte states and do not store original party data.

## Reference

- [Ultima IV `PARTY.SAV` format](https://wiki.ultimacodex.com/wiki/Ultima_IV_internal_formats#PARTY.SAV)
