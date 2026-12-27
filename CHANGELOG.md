# Changelog

## 0.2.2

Documentation (behaviour unchanged; each point pinned in
`tests/textbook_invariants.rs`):
- `AdaptiveFracturer` recomputes the whole fracture on every update; the
  README said it updates "only what moved".
- `speedup_potential` is an upper bound, not a speed-up.
- `n_blocks` includes one size-0 block per unused dimension.
- The first `update` counts as a refracture.
- README rewritten as a textbook chapter (partition and no-lost-violations
  theorems, worked example, API failure modes); `#![warn(missing_docs)]`,
  `#![forbid(unsafe_code)]`.

## 0.2.0

Breaking:
- `DependencyGraph` constructors return `Option`; `set_edge` and `fill_block` return `bool`; `n_constraints` and `n_dimensions` are now methods. Out-of-range edges used to change another row, and huge sizes panicked.
- `coalesce_arrays` returns `Option`; unequal lengths used to panic or be dropped.

Fixed:
- Block-local masks can now be merged correctly with the new `coalesce`; `coalesce_masks` is only for globally numbered masks.
- `verify_coalescence` reports unusable input as a mismatch instead of overflowing or ignoring bits.
- `stats` counts unused dimensions like `fracture` does.
- `AdaptiveFracturer` notices a change of block membership, not only of block sizes.

## 0.1.0

First release.
