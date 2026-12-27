# Thor proving ground — flux-fracture 0.2.0

Disjoint linear algebra for constraint systems — fracture into independent blocks, merge per-block violation masks

Measured 2026-12-26 (America/Anchorage) as part of the SuperInstance
math-crate sweep: this crate's manifest version 0.2.0 was ahead of the
crates.io registry, so it was rebuilt, tested, and measured on two
machines before publishing.

## Workload

`examples/proving_ground.rs` runs the crate's README quick-start workload
(the same code as `examples/basic.rs`, with its assertions) repeatedly in
a release build and prints a deterministic iteration count, a count
checksum (sum of 1..=iterations), and measured wall time. The counts must
match on every machine; the elapsed time is the measured part.

```sh
cargo run --release --example basic
cargo run --release --example proving_ground
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Builds were capped at `CARGO_BUILD_JOBS=2`, one cargo build at a time per
machine, with a shared target directory per machine.

## Measured results

| Machine | Arch | Tests passed | Proving iterations | Count checksum | Elapsed run 1 (ms) | Elapsed run 2 (ms) |
|---|---|---:|---:|---:|---:|---:|
| Thor (Jetson AGX Thor) | aarch64 | 21 | 20 | 210 | 0.093 | 0.070 |
| ProArt (WSL2) | x86_64 | 21 | 20 | 210 | 0.102 | 0.060 |

Deterministic counts (tests passed, iterations, count checksum)
match across
Thor and ProArt. Elapsed times are single-run wall times of the whole
iteration loop in a release build; at these magnitudes they are dominated
by timer resolution and machine load, so treat them as a smoke measurement
that the workload runs fast on both, not as a benchmark ranking.

Gates on ProArt before publish: `cargo test` rc=0,
`cargo clippy --all-targets -- -D warnings` rc=0,
`cargo fmt` applied, basic and proving-ground examples rc=0/0.
Thor cross-check: `cargo test` rc=0, examples rc=0/0.
