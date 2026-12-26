// The first two cases also build against 0.1.0, where they fail.
use flux_fracture::*;

#[test]
fn stats_and_fracture_count_the_same_blocks() {
    let mut s = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move |n: u64| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s % n) as usize
    };
    for _ in 0..500 {
        let (nc, nd) = (1 + next(6), 1 + next(6));
        let adj: Vec<u8> = (0..nc * nd).map(|_| u8::from(next(4) == 0)).collect();
        let g = DependencyGraph::from_adjacency(adj.clone(), nc, nd);
        let g = g.unwrap();
        // Union-find over nc + nd nodes is the independent answer.
        let mut root: Vec<usize> = (0..nc + nd).collect();
        fn find(r: &mut [usize], mut x: usize) -> usize {
            while r[x] != x {
                x = r[x];
            }
            x
        }
        for c in 0..nc {
            for d in 0..nd {
                if adj[c * nd + d] != 0 {
                    let (a, b) = (find(&mut root, c), find(&mut root, nc + d));
                    root[a] = b;
                }
            }
        }
        let want = (0..nc + nd).filter(|&x| find(&mut root, x) == x).count();
        assert_eq!(Fracturer::new().fracture(&g).n_blocks, want);
        assert_eq!(g.stats().n_blocks, want);
    }
}

#[test]
fn changed_membership_is_a_change() {
    let mut a = AdaptiveFracturer::new();
    let g1: &[&[usize]] = &[&[0], &[0], &[1], &[1]];
    let g2: &[&[usize]] = &[&[0], &[1], &[0], &[1]];
    let (g1, g2) = (
        DependencyGraph::from_masks(g1),
        DependencyGraph::from_masks(g2),
    );
    a.update(&g1.unwrap());
    assert!(a.update(&g2.unwrap()).1.structure_changed);
}

#[test]
fn local_masks_map_to_global_bits() {
    let c = Coalescer::new();
    assert_eq!(c.coalesce(&[1, 1], &[vec![0], vec![1]]), Ok(3));
    assert!(c.coalesce(&[2], &[vec![0]]).is_err());
    assert!(c.coalesce(&[1], &[vec![64]]).is_err());
    assert!(c.coalesce(&[1], &[]).is_err());
    assert!(c.coalesce_arrays(&[vec![0], vec![0, 1]]).is_none());
}

#[test]
fn outside_and_oversized_are_refused() {
    let mut g = DependencyGraph::identity(3).unwrap();
    assert!(!g.set_edge(0, 3, 1) && !g.involves(1, 0));
    assert!(!g.fill_block(0, 4, 0, 1));
    assert!(DependencyGraph::identity(usize::MAX).is_none());
    assert!(DependencyGraph::from_masks(&[&[usize::MAX]]).is_none());
    assert!(DependencyGraph::from_adjacency(vec![1], 2, 2).is_none());
}
