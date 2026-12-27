//! Coalescence: merging per-block violation masks back into one global mask.
//!
//! Theorem (no lost violations): if every block's mask is exactly the set of
//! violated constraints of that block, then [`Coalescer::coalesce`] returns
//! exactly the monolithic violation mask — because blocks partition the
//! constraints and the index map is a bijection from block bits to global
//! constraint numbers. The crate does not check constraints, so the theorem
//! is only as good as the caller's per-block checks.

#[cfg(not(feature = "std"))]
use alloc::format;
#[cfg(not(feature = "std"))]
use alloc::string::String;
#[cfg(not(feature = "std"))]
use alloc::vec;
#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

/// Merges per-block violation masks.
///
/// A block mask numbers its bits within the block: bit `k` means the block's
/// `k`-th constraint. [`Coalescer::coalesce`] maps those back to global
/// constraint numbers before merging. This type does not check constraints.
pub struct Coalescer;

impl Coalescer {
    /// The (stateless) coalescer.
    pub fn new() -> Self {
        Self
    }

    /// Bitwise OR of masks whose bits are **already** global constraint numbers.
    ///
    /// Block-local masks must go through [`Coalescer::coalesce`] instead.
    pub fn coalesce_masks(&self, global_masks: &[u64]) -> u64 {
        global_masks.iter().fold(0u64, |acc, &m| acc | m)
    }

    /// Merge block-local masks; `block_constraint_indices[i]` lists block `i`'s
    /// constraints in bit order (see `Block::constraint_indices`).
    ///
    /// Errors if the two slices differ in length, a mask has a bit beyond its
    /// block, or a set bit belongs to constraint 64 or higher.
    pub fn coalesce(
        &self,
        block_masks: &[u64],
        block_constraint_indices: &[Vec<usize>],
    ) -> Result<u64, String> {
        if block_masks.len() != block_constraint_indices.len() {
            return Err(format!(
                "{} masks for {} blocks",
                block_masks.len(),
                block_constraint_indices.len()
            ));
        }
        let mut global = 0u64;
        for (block, (&mask, indices)) in
            block_masks.iter().zip(block_constraint_indices).enumerate()
        {
            let mut rest = mask;
            while rest != 0 {
                let bit = rest.trailing_zeros() as usize;
                rest &= rest - 1;
                match indices.get(bit) {
                    Some(&c) if c < 64 => global |= 1u64 << c,
                    Some(&c) => return Err(format!("constraint {c} does not fit a 64-bit mask")),
                    None => return Err(format!("block {block} has no constraint for bit {bit}")),
                }
            }
        }
        Ok(global)
    }

    /// Elementwise OR of violation arrays of one common length.
    ///
    /// Returns `None` if the lengths differ.
    pub fn coalesce_arrays(&self, block_arrays: &[Vec<u8>]) -> Option<Vec<u8>> {
        let len = block_arrays.first().map_or(0, Vec::len);
        let mut result = vec![0u8; len];
        for arr in block_arrays {
            if arr.len() != len {
                return None;
            }
            for (out, &v) in result.iter_mut().zip(arr) {
                *out |= v;
            }
        }
        Some(result)
    }

    /// Compare the merged block masks with a mask computed in one pass.
    ///
    /// Returns `(matches, message)`. Unusable input does not match.
    pub fn verify_coalescence(
        &self,
        block_masks: &[u64],
        block_constraint_indices: &[Vec<usize>],
        monolithic_mask: u64,
    ) -> (bool, String) {
        let merged = match self.coalesce(block_masks, block_constraint_indices) {
            Ok(m) => m,
            Err(e) => return (false, format!("NOT CHECKED: {e}")),
        };
        if merged == monolithic_mask {
            (true, format!("MATCH: 0x{monolithic_mask:x}"))
        } else {
            let false_neg = monolithic_mask & !merged;
            let false_pos = merged & !monolithic_mask;
            (false, format!(
                "MISMATCH: coalesced=0x{merged:x} vs monolithic=0x{monolithic_mask:x} | false_neg=0x{false_neg:x} false_pos=0x{false_pos:x}"
            ))
        }
    }
}

impl Default for Coalescer {
    fn default() -> Self {
        Self::new()
    }
}
