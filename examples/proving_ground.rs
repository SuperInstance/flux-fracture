//! Proving-ground harness for `flux-fracture`: runs the README quick-start workload
//! 20 times, asserting its checks every iteration, and prints a deterministic
//! iteration count plus measured wall time. Same count on every machine;
//! elapsed time is the measured part. See docs/THOR-PROVING-GROUND.md.
#![allow(unused_variables, unused_mut)]

use flux_fracture::{Coalescer, DependencyGraph, Fracturer};

fn main() {
    let iterations: u64 = 20;
    let start = std::time::Instant::now();
    let mut count_checksum: u64 = 0;
    for i in 0..iterations {
        count_checksum += i + 1;
        // 8 constraints, each on its own dimension — fully independent
        let graph = DependencyGraph::identity(8).unwrap();
        let result = Fracturer::new().fracture(&graph);

        // 8 independent blocks → 8× parallel speedup
        assert_eq!(result.n_blocks, 8);

        // Each block numbers its own bits from 0: here constraints 0, 1 and 2 failed
        let block_masks: Vec<u64> = vec![1, 1, 1, 0, 0, 0, 0, 0];
        let indices: Vec<Vec<usize>> = result
            .blocks
            .iter()
            .map(|b| b.constraint_indices.clone())
            .collect();

        let total = Coalescer::new().coalesce(&block_masks, &indices).unwrap();
        assert_eq!(total, 0b0111);
    }
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    println!(
        "proving_ground crate=flux-fracture iterations={iterations} count_checksum={count_checksum} elapsed_ms={elapsed_ms:.3}"
    );
}
