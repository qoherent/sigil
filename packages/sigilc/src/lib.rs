//! Native Sigil compiler and claims checks. Model orchestration is external.
pub mod align;
pub mod claims;
pub mod cli;
pub use sigil_core::language;
pub mod scope;
pub mod session;
pub mod sources;
pub mod store;
pub mod structure;
pub mod tree;

pub mod basis;
pub mod command;
pub mod engine;
pub mod locations;
