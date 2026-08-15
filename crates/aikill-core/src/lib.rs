//! Core library for aikill: agent-adapter scanning, orphan detection, and the `Target` model.

pub mod model;
pub mod scanner;

pub use model::{AgentId, Confidence, Kind, OrphanStatus, Risk, Target};
pub use scanner::{all_adapters, reference_adapters, scan, AgentAdapter, ScanError, ScanOutcome};
