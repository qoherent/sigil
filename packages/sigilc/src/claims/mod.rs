//! Computed design validation.
//!
//! Interprets a design's Facet prose into Datalog claims through an external
//! model, saturates those claims against tool-owned laws, and reports the
//! findings that follow from facts rather than from a reading.
//!
//! The compiler's own pipeline is untouched by everything here: this component
//! reads the workspace's trees, owns its own store, and never writes the files
//! whose text `eqval::fingerprint()` hashes.
pub mod canon;
pub mod cli;
pub mod context;
pub mod dialect;
pub mod findings;
pub mod guidance;
pub mod identity;
pub mod link;
pub mod memo;
pub mod prepare;
pub mod program;
pub mod prompt;
pub mod review;
pub mod vocabulary;
