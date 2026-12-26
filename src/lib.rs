//! # flux-fracture
//!
//! FRACTURE-COALESCE: Disjoint Linear Algebra for Constraint Systems.
//!
//! Constraints that share no dimension can be checked separately. This crate
//! finds those groups (connected components of the constraint–dimension graph)
//! and merges per-group violation masks back into global constraint numbers.
//! It does not check constraints itself.
//!
//! ## `no_std` support
//!
//! Disable the default `std` feature to use with `alloc` only (e.g. embedded targets):
//!
//! ```toml
//! [dependencies]
//! flux-fracture = { version = "0.2", default-features = false }
//! ```

#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(not(feature = "std"))]
extern crate alloc;

pub mod coalesce;
pub mod graph;

pub use coalesce::Coalescer;
pub use graph::{
    AdaptiveFracturer, Block, DependencyGraph, FractureDelta, FractureResult, Fracturer,
};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExamples;
