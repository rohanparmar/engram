//! Local-only Hub synchronization receiver.
//!
//! The M3-004A candidate keeps stream validation, durable `PostgreSQL` effects,
//! and gRPC transport in separate modules. Production workload identity and
//! authenticated Hub receipt authority remain unavailable.

pub mod postgres;
pub mod service;
pub mod state;
