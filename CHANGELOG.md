# Changelog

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
