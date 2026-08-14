# DOS intro graphics

The English DOS release stores its gameplay frame, menu, and virtue-questionnaire artwork
in seven compressed 320×200 EGA images. Ultimate4 reads these files from the selected
installation; it does not ship copies or substitute generated artwork.

| File | Role |
| --- | --- |
| `START.EGA` | Gameplay frame surrounding the map, party status, and command area |
| `TITLE.EGA` | Main title artwork and the lower menu panel |
| `ABACUS.EGA` | Questionnaire background plus white and black bead sources |
| `HONCOM.EGA` | Honesty and Compassion cards |
| `VALJUS.EGA` | Valor and Justice cards |
| `SACHONOR.EGA` | Sacrifice and Honor cards |
| `SPIRHUM.EGA` | Spirituality and Humility cards |

## Compression and pixels

`START.EGA` uses a byte-oriented RLE stream. Byte value 2 introduces a run and is followed
by an 8-bit count and repeated value. The six intro images use Ultima IV's fixed-width
12-bit LZW variant. Its dictionary is a 4,096-entry hash table rather than a sequential code
table: the decoder recreates the same hash probing and periodic dictionary reset used by
the DOS data.

Successful decompression produces 32,000 bytes, containing two 4-bit pixels per byte. The
first pixel is the high nibble and the second is the low nibble; both index the standard
16-colour EGA palette.

The runtime rejects malformed streams, invalid dictionary references, and decompressed
images with any size other than 320×200 pixels.

## Screen composition

Gameplay begins by drawing all of `START.EGA`. The 11×11-tile world viewport is then drawn
at pixel `(8,8)`, preserving the frame around it. Party status begins at character column 24
and the command area at column 24, row 12.

The startup screen first draws all of `TITLE.EGA`. It then copies the image's lower menu
panel at source `(0,112)` with size `320×80` to destination `(0,120)`, matching the original
intro layout while leaving room for functional menu text.

The questionnaire draws `ABACUS.EGA` as its background. Each virtue sheet contributes one
`90×124` card: the left card begins at `(12,12)` and the right card at `(218,12)`. The bead
sources are `8×12` regions at `(8,187)` and `(24,187)` in `ABACUS.EGA`. Previous answers are
placed on the abacus using a horizontal step of 9 pixels and a vertical step of 15 pixels.
Question text occupies the original six-row text area beginning at pixel row 152.

The current implementation uses the real static artwork and updates the beads after every
answer. The original animated title sequence, moving card transitions, and creature
animations from `ANIMATE.EGA` remain future work.

Tests construct small synthetic LZW streams and do not require copyrighted game files. The
desktop data inspection path exercises the complete decoder when an installed DOS release
is available.

## Reference

- [xu4 source repository](https://sourceforge.net/p/xu4/engine/ci/master/tree/)
