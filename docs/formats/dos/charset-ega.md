# DOS `CHARSET.EGA`

`CHARSET.EGA` is the bitmap font and symbol set used by the DOS interface. It is a raw,
headerless 4-bit EGA image containing 256 glyphs.

## Layout

- Each glyph is 8×8 pixels.
- Glyphs are stored consecutively in byte-code order.
- Each byte contains two horizontal pixels, high nibble first.
- A glyph occupies 32 bytes; the complete file occupies 8,192 bytes.
- Nibbles index the standard 16-color EGA palette.

The set includes normal character bytes and interface symbols. For example, glyph
`0x0D` is the horizontal rule used above the party overview. Ultimate4 expands the raw
pixels into a release-neutral RGBA bitmap font while preserving all source colors.

## Known fixture identity

The English GOG data from macOS build `52484136091631121` has:

```text
size:   8192 bytes
sha256: dd07a339132658a52fec94f716d1308fa597d5919682951bec81d1611efa6558
```

Tests use generated font buffers and do not store original glyph data.

## Reference

- [xu4 source repository](https://sourceforge.net/p/xu4/engine/ci/master/tree/)
