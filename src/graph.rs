//! Dependency graph, connected-component fracture, and adaptive re-fracture.

#[cfg(not(feature = "std"))]
use alloc::collections::VecDeque;
#[cfg(not(feature = "std"))]
use alloc::format;
#[cfg(not(feature = "std"))]
use alloc::string::String;
#[cfg(not(feature = "std"))]
use alloc::vec;
#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

#[cfg(feature = "std")]
use std::collections::VecDeque;

// ---------------------------------------------------------------------------
// DependencyGraph — Bipartite constraint×dimension adjacency
// ---------------------------------------------------------------------------

/// Largest adjacency matrix (constraints × dimensions) a graph may hold.
pub const MAX_CELLS: usize = 1 << 24;

/// Bipartite graph: constraints (rows) × dimensions (columns).
///
/// Edge (i, j) exists iff constraint `i` involves dimension `j`.
#[derive(Clone, Debug)]
pub struct DependencyGraph {
    /// Row-major adjacency: `adj[c * n_dimensions + d]` is 1 if connected.
    adj: Vec<u8>,
    n_constraints: usize,
    n_dimensions: usize,
    /// Display names, `"c0"`, `"c1"`, … by default. Not used by any
    /// algorithm in this crate.
    pub constraint_names: Vec<String>,
    /// Display names, `"d0"`, `"d1"`, … by default. Not used by any
    /// algorithm in this crate.
    pub dimension_names: Vec<String>,
}

impl DependencyGraph {
    /// Build from a flat adjacency matrix (row-major, `n_constraints × n_dimensions`).
    ///
    /// Returns `None` if the length is wrong or the graph is larger than
    /// [`MAX_CELLS`].
    pub fn from_adjacency(adj: Vec<u8>, n_constraints: usize, n_dimensions: usize) -> Option<Self> {
        if Self::cells(n_constraints, n_dimensions) != Some(adj.len()) {
            return None;
        }
        Some(Self {
            adj,
            n_constraints,
            n_dimensions,
            constraint_names: (0..n_constraints).map(|i| format!("c{i}")).collect(),
            dimension_names: (0..n_dimensions).map(|j| format!("d{j}")).collect(),
        })
    }

    fn cells(n_constraints: usize, n_dimensions: usize) -> Option<usize> {
        if n_constraints > MAX_CELLS || n_dimensions > MAX_CELLS {
            return None;
        }
        n_constraints
            .checked_mul(n_dimensions)
            .filter(|&n| n <= MAX_CELLS)
    }

    /// Build from per-constraint dimension masks.
    ///
    /// `masks[i]` contains the dimension indices that constraint `i` involves.
    /// The number of dimensions is one more than the largest index seen (0 if
    /// none). Repeated indices are harmless. Returns `None` if the graph would
    /// be larger than [`MAX_CELLS`].
    pub fn from_masks(masks: &[&[usize]]) -> Option<Self> {
        let n_c = masks.len();
        let n_d = match masks.iter().flat_map(|m| m.iter()).max() {
            Some(&m) => m.checked_add(1)?,
            None => 0,
        };
        let mut adj = vec![0u8; Self::cells(n_c, n_d)?];
        for (i, m) in masks.iter().enumerate() {
            for &d in *m {
                adj[i * n_d + d] = 1;
            }
        }
        Self::from_adjacency(adj, n_c, n_d)
    }

    /// Build an identity graph (each constraint touches exactly its own dimension).
    ///
    /// Returns `None` if `n * n` is larger than [`MAX_CELLS`].
    pub fn identity(n: usize) -> Option<Self> {
        let mut adj = vec![0u8; Self::cells(n, n)?];
        for i in 0..n {
            adj[i * n + i] = 1;
        }
        Self::from_adjacency(adj, n, n)
    }

    /// Number of constraints (rows).
    pub fn n_constraints(&self) -> usize {
        self.n_constraints
    }

    /// Number of dimensions (columns).
    pub fn n_dimensions(&self) -> usize {
        self.n_dimensions
    }

    #[inline]
    fn idx(&self, c: usize, d: usize) -> usize {
        c * self.n_dimensions + d
    }

    /// Whether constraint `c` involves dimension `d`. False outside the graph.
    #[inline]
    pub fn involves(&self, c: usize, d: usize) -> bool {
        c < self.n_constraints && d < self.n_dimensions && self.adj[self.idx(c, d)] != 0
    }

    /// Dimensions involved in constraint `c`, ascending; empty if `c` is out
    /// of range. Cost `O(n_dimensions)`.
    pub fn constraint_dims(&self, c: usize) -> Vec<usize> {
        (0..self.n_dimensions)
            .filter(|&d| self.involves(c, d))
            .collect()
    }

    /// Constraints involving dimension `d`, ascending; empty if `d` is out of
    /// range. Cost `O(n_constraints)`.
    pub fn dim_constraints(&self, d: usize) -> Vec<usize> {
        (0..self.n_constraints)
            .filter(|&c| self.involves(c, d))
            .collect()
    }

    /// Set an edge. Returns false, changing nothing, if it is outside the graph.
    #[must_use]
    pub fn set_edge(&mut self, c: usize, d: usize, val: u8) -> bool {
        if c >= self.n_constraints || d >= self.n_dimensions {
            return false;
        }
        let idx = self.idx(c, d);
        self.adj[idx] = val;
        true
    }

    /// Fill the block `c_start..c_end × d_start..d_end` with 1s.
    ///
    /// Returns false, changing nothing, if the block is reversed or reaches
    /// outside the graph.
    #[must_use]
    pub fn fill_block(
        &mut self,
        c_start: usize,
        c_end: usize,
        d_start: usize,
        d_end: usize,
    ) -> bool {
        if c_start > c_end || d_start > d_end {
            return false;
        }
        if c_end > self.n_constraints || d_end > self.n_dimensions {
            return false;
        }
        for c in c_start..c_end {
            for d in d_start..d_end {
                let idx = self.idx(c, d);
                self.adj[idx] = 1;
            }
        }
        true
    }

    /// Graph statistics, counted the same way as [`Fracturer::fracture`].
    pub fn stats(&self) -> GraphStats {
        let r = Fracturer::new().fracture(self);
        GraphStats {
            n_blocks: r.n_blocks,
            largest_block: r.largest_block_size,
            speedup_potential: r.speedup_potential,
        }
    }
}

/// Statistics about the graph's connected-component structure (the same
/// numbers as the matching [`FractureResult`] fields).
#[derive(Clone, Debug)]
pub struct GraphStats {
    /// [`FractureResult::n_blocks`], including constraint-free blocks.
    pub n_blocks: usize,
    /// [`FractureResult::largest_block_size`].
    pub largest_block: usize,
    /// [`FractureResult::speedup_potential`].
    pub speedup_potential: f64,
}

// ---------------------------------------------------------------------------
// Block — One independent block of the fractured system
// ---------------------------------------------------------------------------

/// One independent block of the fractured system: a connected component of
/// the constraint–dimension graph.
#[derive(Clone, Debug)]
pub struct Block {
    /// Global constraint numbers in this block, ascending. Bit `k` of a
    /// block-local mask means `constraint_indices[k]`.
    pub constraint_indices: Vec<usize>,
    /// Global dimension numbers in this block, ascending.
    pub dimension_indices: Vec<usize>,
    /// `constraint_indices.len()`; 0 for a block that is a single unused
    /// dimension.
    pub size: usize,
}

// ---------------------------------------------------------------------------
// FractureResult — The fractured system
// ---------------------------------------------------------------------------

/// Result of fracturing a constraint system into independent blocks.
///
/// Block order: blocks containing constraints first, in order of their
/// smallest constraint number; then one block per unused dimension, in
/// dimension order.
#[derive(Clone, Debug)]
pub struct FractureResult {
    /// The connected components.
    pub blocks: Vec<Block>,
    /// A copy of the fractured graph.
    pub graph: DependencyGraph,
    /// `blocks.len()`, **including** the size-0 blocks of dimensions that no
    /// constraint uses.
    pub n_blocks: usize,
    /// Constraints in the biggest block (0 if there are no constraints).
    pub largest_block_size: usize,
    /// `n_constraints / largest_block_size` (1.0 when either is 0): an upper
    /// bound on the speed-up from checking blocks in parallel, reached only
    /// if every constraint costs the same, there is a worker per block, and
    /// splitting/merging is free. Not a measurement.
    pub speedup_potential: f64,
}

impl FractureResult {
    fn new(blocks: Vec<Block>, graph: DependencyGraph) -> Self {
        let n_blocks = blocks.len();
        let largest_block_size = blocks.iter().map(|b| b.size).max().unwrap_or(0);
        let speedup_potential = if largest_block_size > 0 && graph.n_constraints > 0 {
            graph.n_constraints as f64 / largest_block_size as f64
        } else {
            1.0
        };
        Self {
            blocks,
            graph,
            n_blocks,
            largest_block_size,
            speedup_potential,
        }
    }
}

// ---------------------------------------------------------------------------
// Fracturer — BFS connected-component detection
// ---------------------------------------------------------------------------

/// Fractures a constraint system by finding connected components
/// of the constraint–dimension bipartite dependency graph.
pub struct Fracturer;

impl Fracturer {
    /// The (stateless) fracturer.
    pub fn new() -> Self {
        Self
    }

    /// Find connected components via BFS on the bipartite graph.
    ///
    /// Every constraint lands in exactly one block, every dimension in
    /// exactly one block, and no constraint in one block involves a
    /// dimension of another. A constraint with no dimensions is a block of
    /// its own (size 1, no dimensions). Cost `O(n_constraints ·
    /// n_dimensions)` (dense adjacency scans). Never panics.
    pub fn fracture(&self, graph: &DependencyGraph) -> FractureResult {
        let mut visited_c = vec![false; graph.n_constraints];
        let mut visited_d = vec![false; graph.n_dimensions];
        let mut blocks: Vec<Block> = Vec::new();

        for seed_c in 0..graph.n_constraints {
            if visited_c[seed_c] {
                continue;
            }
            let mut comp_c: Vec<usize> = Vec::new();
            let mut comp_d: Vec<usize> = Vec::new();
            let mut queue: VecDeque<(bool, usize)> = VecDeque::new();
            queue.push_back((true, seed_c));

            while let Some((is_constraint, idx)) = queue.pop_front() {
                if is_constraint {
                    if visited_c[idx] {
                        continue;
                    }
                    visited_c[idx] = true;
                    comp_c.push(idx);
                    for d in graph.constraint_dims(idx) {
                        if !visited_d[d] {
                            queue.push_back((false, d));
                        }
                    }
                } else {
                    if visited_d[idx] {
                        continue;
                    }
                    visited_d[idx] = true;
                    comp_d.push(idx);
                    for c in graph.dim_constraints(idx) {
                        if !visited_c[c] {
                            queue.push_back((true, c));
                        }
                    }
                }
            }

            comp_c.sort_unstable();
            comp_d.sort_unstable();
            let size = comp_c.len();
            blocks.push(Block {
                constraint_indices: comp_c,
                dimension_indices: comp_d,
                size,
            });
        }

        // Isolated dimensions (no constraints)
        for (d, &seen) in visited_d.iter().enumerate() {
            if !seen {
                blocks.push(Block {
                    constraint_indices: Vec::new(),
                    dimension_indices: vec![d],
                    size: 0,
                });
            }
        }

        FractureResult::new(blocks, graph.clone())
    }
}

// ---------------------------------------------------------------------------
// AdaptiveFracturer — Dynamic re-fracturing on structure change
// ---------------------------------------------------------------------------

/// Summary of how the fracture changed between two updates. It says
/// *whether* membership changed and by how much the counts moved; it does
/// not list which blocks changed.
#[derive(Clone, Debug)]
pub struct FractureDelta {
    /// `n_blocks` of the previous result (0 on the first update).
    pub blocks_before: usize,
    /// `n_blocks` of the new result.
    pub blocks_after: usize,
    /// `true` if any block's constraint or dimension list differs from the
    /// previous result (block lists compared in order); always `true` on
    /// the first update.
    pub structure_changed: bool,
    /// New largest block size minus the old one (old = 0 on the first update).
    pub max_block_size_delta: isize,
    /// New speed-up potential minus the old one (old = 0.0 on the first update).
    pub speedup_delta: f64,
}

/// Re-fractures on every update and reports a [`FractureDelta`] against the
/// previous result.
///
/// Each [`update`](Self::update) runs a full [`Fracturer::fracture`]; there
/// is no incremental algorithm. The value is the comparison: callers can
/// keep their per-block work when `structure_changed` is `false`.
pub struct AdaptiveFracturer {
    last_result: Option<FractureResult>,
    fracturer: Fracturer,
    /// Number of updates whose `structure_changed` was `true`, **including
    /// the first update**.
    pub refracture_count: usize,
}

impl AdaptiveFracturer {
    /// A fracturer with no previous result.
    pub fn new() -> Self {
        Self {
            last_result: None,
            fracturer: Fracturer::new(),
            refracture_count: 0,
        }
    }

    /// Fracture `graph` from scratch and return the result with its delta
    /// from the previous result. Cost: one full fracture plus an
    /// `O(n_constraints + n_dimensions)` comparison. Never panics.
    pub fn update(&mut self, graph: &DependencyGraph) -> (FractureResult, FractureDelta) {
        let new_result = self.fracturer.fracture(graph);

        let delta = match &self.last_result {
            None => FractureDelta {
                blocks_before: 0,
                blocks_after: new_result.n_blocks,
                structure_changed: true,
                max_block_size_delta: new_result.largest_block_size as isize,
                speedup_delta: new_result.speedup_potential,
            },
            Some(old) => {
                // Blocks come out in a fixed order, so members compare directly.
                let members =
                    |b: &Block| (b.constraint_indices.clone(), b.dimension_indices.clone());
                let changed = !old
                    .blocks
                    .iter()
                    .map(members)
                    .eq(new_result.blocks.iter().map(members));
                FractureDelta {
                    blocks_before: old.n_blocks,
                    blocks_after: new_result.n_blocks,
                    structure_changed: changed,
                    max_block_size_delta: new_result.largest_block_size as isize
                        - old.largest_block_size as isize,
                    speedup_delta: new_result.speedup_potential - old.speedup_potential,
                }
            }
        };

        if delta.structure_changed {
            self.refracture_count += 1;
        }

        self.last_result = Some(new_result.clone());
        (new_result, delta)
    }

    /// The most recent result, or `None` before the first update.
    pub fn current(&self) -> Option<&FractureResult> {
        self.last_result.as_ref()
    }
}

impl Default for Fracturer {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for AdaptiveFracturer {
    fn default() -> Self {
        Self::new()
    }
}
