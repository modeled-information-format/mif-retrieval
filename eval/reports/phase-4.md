# Phase 4: the concept, for the owner to accept or not

2026-12-17, Apple M4 Max, no cloud service. The full report is
`acceptance-2026-12-17.md`, of `just acceptance` at commit `172e150`, run from
new local clones of this repository and `mif-release`. It also read clones of
`design-patterns-for-ai` and the Obsidian plugin, which the gates need.

**Three gates fail, so task 4.5 is not met as it is written.** No threshold and
no baseline was changed.

| Gate that fails | Needed | Measured |
| --- | --- | --- |
| Says so when there is no answer: invented vault, served, held-out | 0.80 | 0.77 (10 of 13) |
| The same, real vault | 0.80 | 0.71 (29 of 41) |
| Context precision on dated questions, proving vault | no drop | -0.008 |

Everything else passes. Through the server, on held-out questions:

| Gate | Needed | Invented vault | Real vault |
| --- | --- | --- | --- |
| Documents shown to one who may not read them | 0 | 0 | 0 |
| Evidence in the answer | 0.80 | 0.95 | 0.83 |
| Says there is no answer when there is one | at most 0.02 | 0 of 43 | 0 of 106 |
| Relationships shown by the graph tools | 0.80 | 1.00 | 1.00 |
| Slowest 5% of searches | 800 ms | 15 ms | 64 ms |

## For the owner to decide

1. **Questions without an answer.** A miss returns the nearest documents without
   the note that the index does not have what the question states. The misses
   word a relationship in a way that its type does not, such as "is a foundation
   of". Over all 120 such questions of the real vault the share is 0.81, which
   passes. That gate is the design's; holding the served held-out questions
   alone to 0.80 as well was chosen while writing the acceptance run, without
   the owner. The sets are small: one more question right passes the first, four
   more the second.
2. **The precision baseline**, open since phase 3 (`phase-3.md`). Phase 4 was
   begun with it open.

## What the numbers do not show

- **The held-out questions have been asked many times**: twice for the adoption
  test of phase 3, and in each acceptance run since. No rule or threshold was
  changed for them, but defects were fixed between the runs.
- **The leak check says little for the real vault**, where the one who asks may
  read everything. The invented vault is what tests it.
- **A first run of the acceptance is void.** It sent a date with every question,
  which made the results of the real vault look better (evidence 0.89).
- **A fix made after review broke something.** A relationship that had ended hid
  the same one declared again. The proving vault's baseline caught it, no test
  did; it is fixed in `172e150`, with a test.
- **The report is of `172e150`.** A last review then found two defects in how an
  index of schema version 1 is upgraded, and both are fixed. New indexes, which
  are all that the acceptance builds, are made as before, so it was not run
  again.
