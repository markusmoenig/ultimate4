# DOS `WORLD.MAP`

`WORLD.MAP` contains the surface of Britannia as 256×256 tile identifiers. It has no
header and is exactly 65,536 bytes long.

## Source layout

The DOS file is chunk-major rather than globally row-major:

- The world contains 8×8 chunks.
- Each chunk contains 32×32 tiles.
- Chunks are ordered left-to-right, then top-to-bottom.
- Tiles inside each chunk are ordered left-to-right, then top-to-bottom.
- Each byte is an index into `SHAPES.EGA`.

For world coordinate `(x, y)`:

```text
chunk_x    = x / 32
chunk_y    = y / 32
local_x    = x % 32
local_y    = y % 32
chunk      = chunk_y * 8 + chunk_x
file_offset = chunk * 1024 + local_y * 32 + local_x
```

Ultimate4 converts this into a release-neutral row-major `WorldMap` during import.
Both axes wrap at the world edges.

## Known fixture identity

The English GOG data from macOS build `52484136091631121` has:

```text
size:   65536 bytes
sha256: 255ed28a43fa25549bbc43a8ecf242e11264f9809d6ca5896f234ff0ebe6cb70
```

Tests use generated chunks and do not store original map content.

## References

- [Ultima IV internal formats](https://wiki.ultimacodex.com/wiki/Ultima_IV_internal_formats#WORLD.MAP)
- [WORLD.MAP file specification](https://mithyr.com/Ultima/4.0_IV_QuestOfTheAvatar/devFileSpecWORLD_MAP.htm)
