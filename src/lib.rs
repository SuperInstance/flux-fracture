//! # flux-fracture
//!
//! FRACTURE-COALESCE: split a constraint system into independent blocks
//! (connected components of the bipartite constraint–dimension graph) and
//! merge per-block violation masks. Despite the historical "disjoint linear
//! algebra" tagline, no linear algebra is performed: the work is graph
//! search plus bit mapping.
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
//!
//! The README is included below as the crate's textbook chapter; its
//! examples run as doctests.

#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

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
