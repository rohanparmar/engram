//! Hub synchronization receiver and workload-authentication boundary.
//!
//! The M3-004A candidate keeps stream validation, durable `PostgreSQL` effects,
//! gRPC transport, and certificate-backed workload authorization in separate
//! modules. Production Hub receipt authority remains unavailable.

pub mod evidence;
pub mod inspector;
pub mod postgres;
pub mod service;
pub mod state;
pub mod workload_identity;
