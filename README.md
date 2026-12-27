# flux-fracture

Split a constraint system into independent blocks — the connected
components of its bipartite constraint–dimension graph — and merge the
per-block violation masks back into one global 64-bit mask, with the
guarantee that no violation is lost or invented when the per-block
checks are correct.

```toml
[dependencies]
flux-fracture = "0.2.2"
```

## Why it exists

Which of my constraints can be checked separately, and how do I put
the separate answers back together without losing a violation? If
constraint 1 reads sensors A and B and constraint 2 reads only sensor C,
the two never interact; checking them as one coupled system wastes the
chance to run them in parallel or to re-check only the part whose inputs
changed. This crate finds the independent groups and does the
bookkeeping of the merge.

Negative space:

- **It does not check constraints.** Bounds checking is your code; for
  engines that check as well as fracture, use
  [flux-engine-c](https://github.com/SuperInstance/flux-engine-c) (C,
  single header), [flux-lib-py](https://github.com/SuperInstance/flux-lib-py)
  (Python), or [flux-check-js](https://github.com/SuperInstance/flux-check-js)
  (TypeScript).
- **No linear algebra**, despite the historical "disjoint linear algebra"
  tagline: the work is breadth-first search on a 0/1 matrix plus bit
  mapping.
- **No parallel runtime.** Blocks are plain owned `Vec`s you can hand to
  threads; the crate spawns nothing.
- **Not a general graph library.** For connected components of arbitrary
  graphs use `petgraph::algo::connected_components` or a union–find
  crate; this one is specialised to the constraint×dimension bipartite
  shape and to mask merging.

## Theory

**Definitions.** A *dependency graph* `G` has constraints
`c ∈ {0, …, C−1}`, dimensions `d ∈ {0, …, D−1}`, and an edge `(c, d)` iff
constraint `c` reads dimension `d` (stored as a dense row-major `C × D`
0/1 matrix, at most `MAX_CELLS = 2²⁴` cells). A *block* is a connected
component of `G` viewed as an undirected bipartite graph. A *violation
mask* is a `u64` whose bit `c` is set iff constraint `c` is violated; a
*block-local mask* numbers its bits by position in the block's ascending
constraint list.

**Partition theorem** (by construction of BFS; pinned on 300
pseudo-random graphs up to 11 × 11): every constraint and every dimension
lies in exactly one block, and every edge joins a constraint and a
dimension of the same block. Consequently a constraint's value depends
only on its block's dimensions.

**No-lost-violations theorem.** If each block-local mask is exactly the
violation set of its block, then `Coalescer::coalesce` returns exactly
the monolithic mask. Proof: the map "bit `k` of block `b` ↦
`blocks[b].constraint_indices[k]`" is a bijection from block bits onto
`{0, …, C−1}` (by the partition theorem), and OR over disjoint bit sets
is union. Pinned exhaustively: all 256 violation patterns of 8
constraints × 3 block shapes. The theorem says nothing about checks that
are wrong; that is the caller's obligation.

**Conventions.**

- Blocks with constraints come first, ordered by their smallest
  constraint; then **one size-0 block per dimension that no constraint
  uses**, in dimension order. `n_blocks` counts both kinds.
- A constraint that reads no dimension is a block of its own (size 1,
  no dimensions).
- `speedup_potential = C / largest_block_size` (1.0 if either is 0) is an
  **upper bound**, reached only if every constraint costs the same,
  there is one worker per block, and splitting and merging are free. It
  is a ratio of counts, not a measurement.
- Masks hold constraints 0–63; `coalesce` refuses a set bit that maps to
  constraint ≥ 64.

**Cost.** `fracture` is `O(C · D)`: each constraint scans its row and
each dimension its column once. `coalesce` is `O(set bits)`.

## Worked example

Constraints `c0` and `c1` both read dimension `d0`; `c2` reads `d3`;
`d1` and `d2` are unused. The components are `{c0, c1, d0}`,
`{c2, d3}`, `{d1}`, `{d2}`: `n_blocks = 4`, largest block 2 constraints,
`speedup_potential = 3/2 = 1.5`. If the first block reports local mask
`0b10` (its second constraint, `c1`, failed) and the second reports
`0b1` (`c2` failed), the global mask is `0b110`.

```rust
use flux_fracture::{AdaptiveFracturer, Coalescer, DependencyGraph, Fracturer};

let g = DependencyGraph::from_masks(&[&[0], &[0], &[3]]).unwrap();
let r = Fracturer::new().fracture(&g);
assert_eq!(r.n_blocks, 4);
assert_eq!(r.blocks[0].constraint_indices, vec![0, 1]);
assert_eq!(r.blocks[1].constraint_indices, vec![2]);
assert_eq!(r.largest_block_size, 2);
assert_eq!(r.speedup_potential, 1.5);

let indices: Vec<Vec<usize>> = r.blocks.iter().map(|b| b.constraint_indices.clone()).collect();
let local = [0b10, 0b1, 0, 0];
assert_eq!(Coalescer::new().coalesce(&local, &indices), Ok(0b110));

// 8 constraints, each on its own dimension: 8 blocks, bound 8.
let id = DependencyGraph::identity(8).unwrap();
let r8 = Fracturer::new().fracture(&id);
assert_eq!((r8.n_blocks, r8.speedup_potential), (8, 8.0));

// Re-fracture only tells you whether membership changed.
let mut a = AdaptiveFracturer::new();
let (_, first) = a.update(&id);
let (_, same) = a.update(&id);
assert!(first.structure_changed && !same.structure_changed);
assert_eq!(a.refracture_count, 1);
```

Structures from the test suite (`tests/fracture_test.rs`):

| Structure (8 constraints, 8 dimensions) | Blocks | `speedup_potential` |
|---|:-:|:-:|
| Identity (each constraint its own dimension) | 8 | 8.0 |
| Block diagonal, two 4×4 blocks | 2 | 2.0 |
| Chain: constraint `i` reads dimensions `i` and `i+1 mod 8` | 1 | 1.0 |
| Fully connected | 1 | 1.0 |

Measured runtimes of the README workload on two machines (Jetson AGX
Thor aarch64 and an x86_64 WSL2 host, 2026-12-26, version 0.2.0) are in
[`docs/THOR-PROVING-GROUND.md`](docs/THOR-PROVING-GROUND.md); they are
sub-millisecond smoke measurements, not benchmarks. `cargo bench` runs
the Criterion benchmark in `benches/`.

## API guide

**`DependencyGraph`** (dense bipartite adjacency):

| Operation | Cost | Failure mode |
|---|---|---|
| `from_adjacency(adj: Vec<u8>, n_constraints: usize, n_dimensions: usize) -> Option<Self>` | O(C·D) | `None` if `adj.len() != C·D` or `C·D > MAX_CELLS` |
| `from_masks(masks: &[&[usize]]) -> Option<Self>` (D = 1 + largest index) | O(C·D) | `None` if over `MAX_CELLS` |
| `identity(n: usize) -> Option<Self>` | O(n²) | `None` if `n² > MAX_CELLS` |
| `n_constraints()`, `n_dimensions()` | O(1) | — |
| `involves(c, d) -> bool` | O(1) | `false` outside the graph |
| `constraint_dims(c) -> Vec<usize>`, `dim_constraints(d) -> Vec<usize>` | O(D), O(C) | empty outside the graph |
| `set_edge(&mut self, c, d, val: u8) -> bool` (`#[must_use]`) | O(1) | `false`, unchanged, outside the graph |
| `fill_block(&mut self, c_start, c_end, d_start, d_end) -> bool` (half-open) | O(area) | `false`, unchanged, if reversed or outside |
| `stats() -> GraphStats` | one fracture | — |

Public fields `constraint_names`, `dimension_names` are display labels
(`"c0"`, `"d0"`, …) that no algorithm reads.

**`Fracturer::new().fracture(&graph) -> FractureResult`** — never panics.
`FractureResult { blocks: Vec<Block>, graph, n_blocks, largest_block_size,
speedup_potential }`; `Block { constraint_indices, dimension_indices, size }`.

**`Coalescer`**:

| Operation | Failure mode |
|---|---|
| `coalesce(&self, block_masks: &[u64], block_constraint_indices: &[Vec<usize>]) -> Result<u64, String>` | `Err` if the slices differ in length, a set bit has no constraint in its block, or a set bit maps to constraint ≥ 64 |
| `coalesce_masks(&self, global_masks: &[u64]) -> u64` (plain OR; only for masks already globally numbered) | none |
| `coalesce_arrays(&self, block_arrays: &[Vec<u8>]) -> Option<Vec<u8>>` (elementwise OR) | `None` if lengths differ |
| `verify_coalescence(&self, masks, indices, monolithic: u64) -> (bool, String)` | unusable input → `(false, "NOT CHECKED: …")`; mismatch message lists false negatives/positives |

**`AdaptiveFracturer`**: `new()`, `update(&mut self, &graph) ->
(FractureResult, FractureDelta)`, `current() -> Option<&FractureResult>`,
public `refracture_count`. Each `update` is a full fracture (no
incremental algorithm); `FractureDelta { blocks_before, blocks_after,
structure_changed, max_block_size_delta, speedup_delta }` summarises the
change and does not list which blocks moved. The first update has
`structure_changed = true` and counts in `refracture_count`.

Features: `std` (default). With `default-features = false` the crate is
`no_std` + `alloc`. No dependencies; `#![forbid(unsafe_code)]`.

## Honest limitations

- Dense `C × D` matrix: memory and fracture time are `O(C·D)` even for
  sparse graphs; capped at `2²⁴` cells (16 MiB).
- Masks are 64-bit: `coalesce` handles constraints 0–63 only. For more,
  use `coalesce_arrays` with your own global numbering.
- `AdaptiveFracturer` recomputes from scratch; the delta is a summary.
- `speedup_potential` ignores per-constraint cost, worker count, and
  overhead.
- Errors from `coalesce` are `String`, not a typed error enum.

Corrected in 0.2.2 (documentation; behaviour unchanged, now pinned by
`tests/textbook_invariants.rs`): the README said re-fracture "updates
only what moved" (it recomputes everything), presented
`speedup_potential` as a speed-up rather than an upper bound, did not
say that `n_blocks` includes size-0 blocks for unused dimensions, and
did not say that the first `update` counts as a refracture.

## Not this? Look next

- Need to actually check values against bounds? Use
  [flux-engine-c](https://github.com/SuperInstance/flux-engine-c),
  [flux-lib-py](https://github.com/SuperInstance/flux-lib-py), or
  [flux-check-js](https://github.com/SuperInstance/flux-check-js) —
  they check and fracture; this crate only fractures and merges.
- Need the same algorithm in C? Use
  [flux-fracture-c](https://github.com/SuperInstance/flux-fracture-c)
  (single-header C99).
- Need general graph algorithms (shortest paths, flows, spectral
  analysis)? Use
  [lau-graph-theory](https://github.com/SuperInstance/lau-graph-theory).
- Need to call fleet math from C or another language? See
  [flux-ffi](https://github.com/SuperInstance/flux-ffi).

Arriving from a checking engine because you want only the
decomposition, in Rust, `no_std`? Start at *Worked example*.

## Goes with

- Recipe — *parallel check*: your constraint list → `Vec<&[usize]>` of
  dimension indices → `DependencyGraph::from_masks` → `Fracturer::fracture`
  → for each `Block`, check `constraint_indices` against your values on a
  worker, producing a block-local `u64` → `Coalescer::coalesce(&masks,
  &indices)` → global `u64` violation mask.
- Recipe — *re-check on structural change*: hold an `AdaptiveFracturer`;
  on each configuration change call `update`; when
  `delta.structure_changed` is `false`, keep your per-block workers and
  caches.
- The checking engines above produce the masks this crate merges. The
  SuperInstance synergy catalog (`PARTS.jsonl`, `INTERCONNECTIONS.md`)
  carries this crate's entry.

## Help improve / expand

Each item is one sitting; done = `cargo test --all-targets` passes with
the new test.

- **Sparse graphs.** Add `DependencyGraph::from_edges(n_c, n_d, &[(usize,
  usize)])` backed by adjacency lists, and make `fracture` `O(C + D +
  E)`. Pin: same blocks as the dense path on the
  `blocks_partition_and_separate` sweep.
- **Wide masks.** `coalesce_wide(&self, &[Vec<u64>], &[Vec<usize>]) ->
  Result<Vec<u64>, _>` for more than 64 constraints. Pin: equals
  `coalesce` when all constraints are < 64.
- **Typed errors.** A `CoalesceError` enum with `LengthMismatch`,
  `BitBeyondBlock { block, bit }`, `ConstraintTooLarge(usize)` behind a
  new `try_coalesce`. Pin: each variant from `coalesce_refusals`.
- **Changed-block list.** Extend `FractureDelta` construction (new
  struct, additive) with the indices of blocks whose membership changed.

## References

- Hopcroft, J. & Tarjan, R. (1973). Algorithm 447: Efficient algorithms
  for graph manipulation. *Comm. ACM* 16(6), 372–378. (Connected
  components by search in linear time.)
- Cormen, T. H., Leiserson, C. E., Rivest, R. L. & Stein, C. (2009).
  *Introduction to Algorithms*, 3rd ed., §22.2 (breadth-first search)
  and ch. 21 (disjoint sets, used by the test oracle in
  `tests/repair.rs`).
- Amdahl, G. M. (1967). Validity of the single processor approach to
  achieving large scale computing capabilities. *AFIPS Conf. Proc.* 30,
  483–485. (Why `speedup_potential` is an upper bound.)

MIT. No dependencies.
