//! requestmerge: feature request deduplication and merging.
//!
//! Exports from feedback tools fill up with the same ask written ten
//! ways, each carrying its own votes, accounts, and revenue. This
//! crate clusters near duplicates by TF-IDF cosine similarity, folds
//! each cluster into one canonical request with votes, accounts, and
//! revenue rolled up, flags status disagreements, and keeps opposing
//! requests apart instead of merging them into the thing they oppose.

pub mod cluster;
pub mod eval;
pub mod json;
pub mod merge;
pub mod model;
pub mod redact;
pub mod report;
pub mod sample;
pub mod text;
