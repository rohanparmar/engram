#![forbid(unsafe_code)]

//! Shared exact-wire Event append admission and gRPC transport.

pub mod append;
pub mod grpc;

pub use append::*;
