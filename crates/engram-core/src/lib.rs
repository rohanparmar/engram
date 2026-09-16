#![forbid(unsafe_code)]

//! Shared, deterministic Engram domain contracts.

pub mod artifact;
pub mod claim;
pub mod claim_edge;
pub mod entity;
pub mod event;
pub mod hash;
pub mod homewalk_admission;
pub mod homewalk_app_inventory;
pub mod homewalk_demo;
pub mod homewalk_human_teaching;
pub mod homewalk_image_correction;
pub mod homewalk_image_identity;
pub mod homewalk_image_teaching;
pub mod homewalk_ingest;
pub mod homewalk_native_access_receipts;
pub mod homewalk_native_archive;
pub mod homewalk_native_clock;
pub mod homewalk_native_consent;
pub mod homewalk_native_index;
mod homewalk_native_json;
pub mod homewalk_native_manifest;
pub mod homewalk_native_material;
pub mod homewalk_native_observations;
pub mod homewalk_native_seal;
mod homewalk_native_timestamp;
pub mod homewalk_native_tree;
pub mod homewalk_operations;
pub mod homewalk_profiles;
pub mod homewalk_review;
pub mod homewalk_review_inputs;
pub mod homewalk_source_import;
pub mod model_binding;
pub mod robot_manifest;
pub mod signature;
pub mod source_admission;
pub mod sync;

#[allow(clippy::all, clippy::pedantic, dead_code, missing_docs)]
mod demo_bindings {
    pub use crate::proto as v1;
    pub mod demo {
        pub mod v1 {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../gen/rust/engram/demo/v1/engram.demo.v1.rs"
            ));
        }
    }
}

/// Generated unreleased simulation messages; these grant no physical authority.
pub use demo_bindings::demo::v1 as demo;

/// Generated EMP messages and service boundaries.
#[allow(clippy::all, clippy::pedantic, dead_code, missing_docs)]
pub mod proto {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../gen/rust/engram/v1/engram.v1.rs"
    ));
}
