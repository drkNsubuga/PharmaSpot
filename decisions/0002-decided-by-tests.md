# Choices settled by measuring

`crates/core/tests/{search,one_year}.rs` and `apps/client/tests/decisions.test.ts` repeat these measures on every check.

| Question | Measured | Choice |
|---|---|---|
| May Enter add the first of several matches? | After 3 to 6 letters the first match is the wrong product 40 to 57% of the time | No. The cashier picks one |
| Does search forgive typing mistakes? | One wrong, missing, extra or swapped letter: 100% still found. But "aspir" also showed spironolactone | Near matches appear only when nothing matches exactly |
| Is search fast enough? | 10,000 products: 1 ms, at worst 33 ms (was 198 ms) | An index in memory, rebuilt when a product changes |
| Does the app slow down over the years? | 110,000 sales: every job under 1 ms (receipts took 184 ms) | An index for every search. Receipts are found by number, total or medicine |
| Can a scan be told from typing? | Scanners up to 30 ms between keys are caught in any field; a 60 ms typist is not | The limit is 45 ms |
| How much work is a sale? | Scan or tap: 4 actions. Search: 8 | Keep "Exact" as the first cash button, and F9 for payment |

These count work, speed and mistakes. They cannot show what confuses people. The cashier test does that.
