//! Compatibility shim that re-exports [`clvkr`] under the upstream `clvmr` crate name.
//!
//! Rust resolves trait implementations and types by crate identity, so a third-party crate that
//! declares `clvmr = "0.22"` normally pulls in a second, incompatible copy of the VM. Pointing that
//! name at this shim maps it onto `clvkr` instead, which keeps one implementation in the graph and
//! keeps every allocator, dialect and node pointer identical across the boundary.
//!
//! The aliases below cover the items the Chik fork renamed, so upstream sources that still spell
//! them the Chia way compile unchanged.

pub use clvkr::*;

/// The Chik fork renamed this dialect; upstream callers still use the old name.
pub use clvkr::ChikDialect as ChiaDialect;

/// Likewise for the run-program flag set.
pub use clvkr::ClvkFlags as ClvmFlags;
