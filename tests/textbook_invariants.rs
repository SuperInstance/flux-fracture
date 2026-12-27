//! Invariants stated in the README, and regression pins for the
//! documentation corrections made in the textbook pass.

use flux_fracture::*;

/// Partition invariant on a sweep of pseudo-random graphs: every
/// constraint and every dimension is in exactly one block, and no edge
/// crosses blocks.
#[test]
fn blocks_partition_and_separate() {
    let mut seed = 7u64;
    let mut next = |n: u64| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    for _ in 0..300 {
        let nc = next(12) as usize;
        let nd = next(12) as usize;
        let adj: Vec<u8> = (0..nc * nd).map(|_| u8::from(next(6) == 0)).collect();
        let g = DependencyGraph::from_adjacency(adj, nc, nd).unwrap();
        let r = Fracturer::new().fracture(&g);
        let mut cb = vec![usize::MAX; nc];
        let mut db = vec![usize::MAX; nd];
        for (b, blk) in r.blocks.iter().enumerate() {
            assert_eq!(blk.size, blk.constraint_indices.len());
            for &c in &blk.constraint_indices {
                assert_eq!(cb[c], usize::MAX);
                cb[c] = b;
            }
            for &d in &blk.dimension_indices {
                assert_eq!(db[d], usize::MAX);
                db[d] = b;
            }
        }
        assert!(cb.iter().all(|&b| b != usize::MAX));
        assert!(db.iter().all(|&b| b != usize::MAX));
        for (c, &bc) in cb.iter().enumerate() {
            for (d, &bd) in db.iter().enumerate() {
                if g.involves(c, d) {
                    assert_eq!(bc, bd);
                }
            }
        }
        assert_eq!(r.n_blocks, r.blocks.len());
    }
}

/// Doc correction: `n_blocks` counts one size-0 block per unused dimension.
#[test]
fn unused_dimensions_are_counted_as_blocks() {
    let g = DependencyGraph::from_masks(&[&[0], &[0], &[3]]).unwrap();
    let r = Fracturer::new().fracture(&g);
    // {c0, c1, d0}, {c2, d3}, {d1}, {d2}
    assert_eq!(r.n_blocks, 4);
    assert_eq!(r.blocks.iter().filter(|b| b.size == 0).count(), 2);
    assert_eq!(r.largest_block_size, 2);
    assert_eq!(r.speedup_potential, 1.5);
    assert_eq!(r.blocks[2].dimension_indices, vec![1]);
}

/// A constraint with no dimensions is its own block.
#[test]
fn dimensionless_constraint_is_its_own_block() {
    let g = DependencyGraph::from_masks(&[&[], &[0]]).unwrap();
    let r = Fracturer::new().fracture(&g);
    assert_eq!(r.n_blocks, 2);
    assert_eq!(r.blocks[0].constraint_indices, vec![0]);
    assert!(r.blocks[0].dimension_indices.is_empty());
}

/// Doc correction: the first update counts as a refracture, and an
/// unchanged graph does not.
#[test]
fn refracture_count_includes_first_update() {
    let g = DependencyGraph::identity(3).unwrap();
    let mut a = AdaptiveFracturer::new();
    assert!(a.current().is_none());
    let (_, d0) = a.update(&g);
    assert!(d0.structure_changed);
    assert_eq!(d0.blocks_before, 0);
    assert_eq!(a.refracture_count, 1);
    let (_, d1) = a.update(&g);
    assert!(!d1.structure_changed);
    assert_eq!(a.refracture_count, 1);
    let mut g2 = g.clone();
    assert!(g2.set_edge(0, 1, 1));
    let (_, d2) = a.update(&g2);
    assert!(d2.structure_changed);
    assert_eq!((d2.blocks_before, d2.blocks_after), (3, 2));
    assert_eq!(a.refracture_count, 2);
}

/// No-lost-violations theorem: with correct per-block masks, coalescing
/// equals the monolithic mask, on a sweep of block-diagonal graphs and
/// every violation pattern of 8 constraints.
#[test]
fn coalesce_equals_monolithic_exhaustive_8() {
    let shapes: [&[(usize, usize)]; 3] = [&[(0, 8)], &[(0, 4), (4, 8)], &[(0, 1), (1, 3), (3, 8)]];
    for shape in shapes {
        let mut g = DependencyGraph::from_adjacency(vec![0; 64], 8, 8).unwrap();
        for &(a, b) in shape {
            assert!(g.fill_block(a, b, a, b));
        }
        let r = Fracturer::new().fracture(&g);
        let idx: Vec<Vec<usize>> = r
            .blocks
            .iter()
            .map(|b| b.constraint_indices.clone())
            .collect();
        for mono in 0u64..256 {
            let local: Vec<u64> = idx
                .iter()
                .map(|cs| {
                    cs.iter()
                        .enumerate()
                        .fold(0, |m, (k, &c)| m | (((mono >> c) & 1) << k))
                })
                .collect();
            assert_eq!(Coalescer::new().coalesce(&local, &idx), Ok(mono));
            assert!(Coalescer::new().verify_coalescence(&local, &idx, mono).0);
        }
    }
}

#[test]
fn coalesce_refusals() {
    let c = Coalescer::new();
    assert!(c.coalesce(&[1], &[]).is_err()); // length mismatch
    assert!(c.coalesce(&[0b10], &[vec![0]]).is_err()); // bit beyond block
    assert!(c.coalesce(&[1], &[vec![64]]).is_err()); // constraint ≥ 64
    assert_eq!(c.coalesce(&[0], &[vec![64]]), Ok(0)); // unset bits are fine
    assert_eq!(c.coalesce_arrays(&[vec![1, 0], vec![0]]), None);
    assert!(DependencyGraph::from_adjacency(vec![0; 3], 2, 2).is_none());
    assert!(DependencyGraph::identity(1 << 13).is_none()); // 2^26 > MAX_CELLS
}
