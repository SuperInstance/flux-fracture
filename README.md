# flux-fracture

**Disjoint Linear Algebra for Constraint Systems** — fracture constraint systems into independent blocks, merge the results.

> **This crate handles the dependency graph analysis** — splitting independent constraints into parallel blocks. It does NOT do bounds checking. For actual constraint validation, use:
> - **[flux-engine-c](https://github.com/SuperInstance/flux-engine-c)** — C single-header with checking + fracture + sediment
> - **[flux-lib-py](https://github.com/SuperInstance/flux-lib-py)** — Python with checking + everything
> - **[flux-check-js](https://github.com/SuperInstance/flux-check-js)** — TypeScript with checking + fracture

## How It Works

Imagine you're checking 8 sensor readings against 8 safety limits. The naive approach checks all 8 together as one big system. But if sensor 1 has nothing to do with sensor 2 — they don't share any underlying variables — why treat them as coupled?

**Fracture** finds those independent groups. It builds a bipartite graph (constraints on one side, dimensions on the other, edges between them), then runs BFS to find connected components. Each component is an independent block you can solve in parallel.

**Coalesce** stitches the results back together. Each block numbers its mask bits from 0, so the bits are first mapped back to global constraint numbers and then OR-ed.

**Adapt** handles the case where the dependency structure changes at runtime. Re-run fracture, get a delta of what changed, update only what moved.

```rust
use flux_fracture::{DependencyGraph, Fracturer, Coalescer};

// 8 constraints, each on its own dimension — fully independent
let graph = DependencyGraph::identity(8).unwrap();
let result = Fracturer::new().fracture(&graph);

// 8 independent blocks → 8× parallel speedup
assert_eq!(result.n_blocks, 8);

// Each block numbers its own bits from 0: here constraints 0, 1 and 2 failed
let block_masks: Vec<u64> = vec![1, 1, 1, 0, 0, 0, 0, 0];
let indices: Vec<Vec<usize>> = result.blocks.iter().map(|b| b.constraint_indices.clone()).collect();

let total = Coalescer::new().coalesce(&block_masks, &indices).unwrap();
assert_eq!(total, 0b0111);
```

### Why This Works

Blocks share no dimensions, and every constraint is in exactly one block. So if each block is checked correctly, mapping its bits back to global numbers and OR-ing them gives the same mask as checking everything at once. Checking is your code; this crate only splits and merges. Masks hold 64 constraints.

## Dependency Structures

The parallel speedup you could get depends entirely on how coupled your constraints are:

| Structure | Constraints | Blocks | Speedup | Example |
|-----------|:-----------:|:------:|:-------:|---------|
| Fully independent | 8 | 8 | 8× | Each sensor has its own range |
| Block diagonal | 8 (2×4) | 2 | 2× | Two subsystems, no cross-talk |
| Chain (cyclic pairs) | 8 | 1 | 1× | Every constraint shares a variable with its neighbor |
| Fully connected | 8 | 1 | 1× | All constraints depend on all variables |

Independent constraints are the best case. Fully connected means fracture finds no decomposition — you're back to monolithic checking. Real systems usually land somewhere in between.

## What Rust Teaches Us

Blocks are plain owned `Vec`s, so they can be handed to threads without sharing mutable state. There are no dependencies and no `unsafe`.

## Installation

```toml
[dependencies]
flux-fracture = "0.2"
```

Or from source:

```bash
git clone https://github.com/SuperInstance/flux-fracture
cd flux-fracture
cargo build --release
```

## API Reference

### `DependencyGraph`

Bipartite constraint×dimension adjacency graph.

| Method | Description |
|--------|-------------|
| `from_adjacency(adj, n_c, n_d)` | Build from flat row-major adjacency (`None` if wrong or too large) |
| `from_masks(masks)` | Build from per-constraint dimension index lists |
| `identity(n)` | Identity: constraint `i` touches only dimension `i` |
| `involves(c, d)` | Check if constraint `c` involves dimension `d` |
| `constraint_dims(c)` | Dimensions involved in constraint `c` |
| `dim_constraints(d)` | Constraints involving dimension `d` |
| `set_edge(c, d, val)` | Set an adjacency entry (`false` if outside) |
| `fill_block(c0, c1, d0, d1)` | Fill a rectangular block with 1s |
| `stats()` | Connected-component statistics |

### `Fracturer`

Splits a dependency graph into independent blocks via BFS.

| Method | Description |
|--------|-------------|
| `fracture(&graph)` | Find connected components → `FractureResult` |

### `FractureResult`

| Field | Type | Description |
|-------|------|-------------|
| `blocks` | `Vec<Block>` | Independent blocks |
| `n_blocks` | `usize` | Number of blocks |
| `largest_block_size` | `usize` | Constraints in the biggest block |
| `speedup_potential` | `f64` | `n_constraints / largest_block_size` |

### `Coalescer`

Merges block results.

| Method | Description |
|--------|-------------|
| `coalesce(masks, indices)` | Map block-local bits to global numbers and OR them |
| `coalesce_masks(&[u64])` | Bitwise OR of masks already numbered globally |
| `coalesce_arrays(&[Vec<u8>])` | Elementwise OR of violation arrays |
| `verify_coalescence(masks, indices, mono)` | Verify coalesced == monolithic |

### `AdaptiveFracturer`

Re-fractures when the dependency structure changes.

| Method | Description |
|--------|-------------|
| `update(&graph)` | Re-fracture, returns `(FractureResult, FractureDelta)` |
| `current()` | Get last fracture result |
| `refracture_count` | How many times structure actually changed |

## Testing

```bash
cargo test
```

The tests cover the four structures above and compare block counts with a union-find on random graphs.

## Performance

Pure Rust, zero dependencies. The graph is a dense matrix, so fracture takes time proportional to constraints × dimensions. Measure on your own system:

```bash
cargo bench
```

## Version history

- **0.2.0** — see `CHANGELOG.md`; release dates: see crates.io.

## Where to Go Next

| Repo | Language | What You'll Learn |
|------|----------|-------------------|
| [flux-fracture-c](https://github.com/SuperInstance/flux-fracture-c) | C | Same algorithm, single-header distribution, manual memory management |
| [flux-check-js](https://github.com/SuperInstance/flux-check-js) | TypeScript | Full engine with fracture + sediment + industry presets |
| [flux-engine-c](https://github.com/SuperInstance/flux-engine-c) | C | Combined engine: check + fracture + sediment in one header |
| [plato-types](https://github.com/SuperInstance/plato-types) | Python | Tile lifecycle and Lamport clocks for fleet coordination |
| [tensor-spline](https://github.com/SuperInstance/tensor-spline) | Python | SplineLinear compression for micro models |

## Example

See [`examples/basic.rs`](examples/basic.rs) for the smallest working use:

```sh
cargo run --example basic
```

## Links

- API docs: https://docs.rs/flux-fracture
- crates.io: https://crates.io/crates/flux-fracture
- Sibling crate: [flux-ffi](https://crates.io/crates/flux-ffi)

## License

MIT
