# Standard library integer loops

The fixture times four public APIs with the program's monotonic clock. Each CLI release compiles its own artifact from this directory. Run the artifact from the same directory to select its local host profile.

```sh
etas --no-config compile . -o /tmp/stdlib-loops.artifact
etas --no-config exec /tmp/stdlib-loops.artifact --allow-effects
```

The first four lines contain execution times in milliseconds, in table order. The last three contain the combined width and population count, the final SplitMix64 word for seed 42, and the SHA-256 digest of 64 input bytes. On x86_64 the first two checksums are `31744` and `828042018597943978`. The digest can be reproduced with `hashlib.sha256(b"abcd1234" * 8)` in Python.

## Release comparison

Both releases used std 0.13.1 and default O2. On Linux x86_64 each process ran on CPU 16. CLI startup and artifact loading precede the four measured intervals. The table reports medians of seven fresh processes per release, alternating which release ran first. All outputs were checked against independent integer, SplitMix64 and SHA-256 calculations.

| Operation | Calls | CLI 0.28.1 | CLI 0.28.2 |
| --- | ---: | ---: | ---: |
| `usize.width()` | 256 | 41 ms | 24 ms |
| `std.math.count_ones<u128>` | 256 | 45 ms | 7 ms |
| `Rng.next_u64()` | 64 | 56 ms | 9 ms |
| `std.crypto.sha256` on 64 bytes | 1 | 99 ms | 98 ms |

A separate regression measurement ran 1,024 complete BLAKE3 hashes on the same 2 KiB message. Both versions took 29 ms at the median of seven alternating runs.

SHA-256 uses a record to represent each 32-bit word. Its compression loop indexes constant tables and invokes methods on these records. A separate CLI 0.28.2 hardware sampling run repeated the 64-byte hash 16 times. In the middle half of the sampling interval, 87 of 436 samples had `memmove` as the leaf and 81 included `eval_const_expr` on the stack. These counts overlap.
