# DOS `TITLE.EXE` new-game questions

The known English DOS `TITLE.EXE` stores the 28 pairwise virtue questions as consecutive,
null-terminated strings beginning at file offset `17,444` (`0x4424`). Embedded newline
bytes describe the original 40-column wrapping.

There is one question for each unordered pair of the eight virtues. Given zero-based virtue
indices `first < second`, the corresponding triangular-table index is:

```text
sum(7 - preceding for preceding in 0..first) + second - first - 1
```

The questionnaire begins with the eight virtues in a shuffled order and resolves them as a
seven-question elimination tree. Before each comparison, the pair is ordered so its text can
be looked up in the triangular table. The final surviving virtue determines the Avatar's
profession and starting location.

Ultimate4 imports the question strings rather than embedding their copyrighted text. Tests
use generated null-terminated tables.

## Reference

- [xu4 source repository](https://sourceforge.net/p/xu4/engine/ci/master/tree/)
