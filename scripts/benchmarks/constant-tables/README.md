# Standard library constant tables

Run the following commands from this directory with a release CLI and its installed SDK.

```sh
etas --no-config compile . -o /tmp/etas-constant-tables.artifact
etas --no-config exec /tmp/etas-constant-tables.artifact --allow-effects
```

The first three output lines give elapsed milliseconds for the first Unicode case fold, the next eight folds of the same string, and 32 population counts of a 256-bit set. The two folded strings must both equal `strasseσi̇ffi` (the dotted i expands to U+0069 U+0307). All 256 bits are set, so the final sum must be 8192.

## Release comparison

Both releases used std 0.13.1 and the default O2 setting. Each CLI compiled its own artifacts from identical Etas sources. The table reports medians from seven fresh processes per release pinned to one Linux x86_64 CPU, alternating which release ran first. The program's monotonic clock measures each operation after startup and artifact loading. For the second row all eight calls occur in the same process as the first.

| Operation | CLI 0.28.2 | CLI 0.28.3 |
| --- | ---: | ---: |
| Unicode `casefold`, first call | 35 ms | 23 ms |
| Unicode `casefold`, next 8 calls combined | 128 ms | 17 ms |
| `BitSet.count()`, 32 calls combined | 50 ms | 17 ms |
| SHA-256, one 64-byte message | 89 ms | 72 ms |
| `usize.width()`, 256 calls | 18 ms | 20 ms |
| `std.math.count_ones<u128>`, 256 calls | 6 ms | 6 ms |
| `Rng.next_u64()`, 64 calls | 9 ms | 9 ms |

The last four rows use the existing [standard library integer loops fixture](../stdlib-loops/). Both versions produced the same results, including the SHA-256 digest from Python's `hashlib`. A separate BLAKE3 comparison took 29 ms and 26 ms respectively for 1,024 hashes of a 2 KiB input. Each digest matched native BLAKE3.

In a follow-up of 21 alternating pairs using the integer loops fixture, median `usize.width()` time was 18 ms on 0.28.2 and 19 ms on 0.28.3. The observed ranges were 17–29 and 17–31 ms. SHA-256 took 86 and 74 ms in that run.

A hardware profile repeated the same SHA-256 input 16 times per process, with three recordings per release (`perf record -F 499 -e cycles:u --call-graph lbr`). We examined samples between 30% and 80% of each recording. Stacks containing `eval_const_expr` fell from 272 of 1,669 samples to zero of 1,304. On the newer release, 242 samples still landed in `memmove`, including 75 directly called from `EvalMachine::run_until_boundary`.
