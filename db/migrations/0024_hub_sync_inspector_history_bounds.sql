SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Inspector-owned Hub writers persist one exact purpose token. Make that
-- writer contract machine-visible before indexes rely on purpose_scope[1].
ALTER TABLE engram.robot_manifest_active
    ADD CONSTRAINT robot_manifest_active_single_purpose_scope_check
    CHECK (
        cardinality(purpose_scope) = 1
        AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256)
        AND array_ndims(purpose_scope) = 1
        AND array_lower(purpose_scope, 1) = 1
        AND array_upper(purpose_scope, 1) = 1
        AND purpose_scope[1] IS NOT NULL
    ) NOT VALID;
ALTER TABLE engram.robot_manifest_active
    VALIDATE CONSTRAINT robot_manifest_active_single_purpose_scope_check;

ALTER TABLE engram.hub_sync_heads
    ADD CONSTRAINT hub_sync_heads_single_purpose_scope_check
    CHECK (
        cardinality(purpose_scope) = 1
        AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256)
        AND array_ndims(purpose_scope) = 1
        AND array_lower(purpose_scope, 1) = 1
        AND array_upper(purpose_scope, 1) = 1
        AND purpose_scope[1] IS NOT NULL
    ) NOT VALID;
ALTER TABLE engram.hub_sync_heads
    VALIDATE CONSTRAINT hub_sync_heads_single_purpose_scope_check;

ALTER TABLE engram.hub_sync_sessions
    ADD CONSTRAINT hub_sync_sessions_single_purpose_scope_check
    CHECK (
        cardinality(purpose_scope) = 1
        AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256)
        AND array_ndims(purpose_scope) = 1
        AND array_lower(purpose_scope, 1) = 1
        AND array_upper(purpose_scope, 1) = 1
        AND purpose_scope[1] IS NOT NULL
    ) NOT VALID;
ALTER TABLE engram.hub_sync_sessions
    VALIDATE CONSTRAINT hub_sync_sessions_single_purpose_scope_check;

ALTER TABLE engram.hub_sync_checkpoints
    ADD CONSTRAINT hub_sync_checkpoints_single_purpose_scope_check
    CHECK (
        cardinality(purpose_scope) = 1
        AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256)
        AND array_ndims(purpose_scope) = 1
        AND array_lower(purpose_scope, 1) = 1
        AND array_upper(purpose_scope, 1) = 1
        AND purpose_scope[1] IS NOT NULL
    ) NOT VALID;
ALTER TABLE engram.hub_sync_checkpoints
    VALIDATE CONSTRAINT hub_sync_checkpoints_single_purpose_scope_check;

ALTER TABLE engram.hub_sync_operations
    ADD CONSTRAINT hub_sync_operations_single_purpose_scope_check
    CHECK (
        cardinality(purpose_scope) = 1
        AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256)
        AND array_ndims(purpose_scope) = 1
        AND array_lower(purpose_scope, 1) = 1
        AND array_upper(purpose_scope, 1) = 1
        AND purpose_scope[1] IS NOT NULL
    ) NOT VALID;
ALTER TABLE engram.hub_sync_operations
    VALIDATE CONSTRAINT hub_sync_operations_single_purpose_scope_check;

ALTER TABLE engram.hub_evidence_upload_tickets
    ADD CONSTRAINT hub_evidence_upload_tickets_single_purpose_scope_check
    CHECK (
        cardinality(purpose_scope) = 1
        AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256)
        AND array_ndims(purpose_scope) = 1
        AND array_lower(purpose_scope, 1) = 1
        AND array_upper(purpose_scope, 1) = 1
        AND purpose_scope[1] IS NOT NULL
    ) NOT VALID;
ALTER TABLE engram.hub_evidence_upload_tickets
    VALIDATE CONSTRAINT hub_evidence_upload_tickets_single_purpose_scope_check;

ALTER TABLE engram.hub_evidence_upload_observations
    ADD CONSTRAINT hub_evidence_upload_observations_single_purpose_scope_check
    CHECK (
        cardinality(purpose_scope) = 1
        AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256)
        AND array_ndims(purpose_scope) = 1
        AND array_lower(purpose_scope, 1) = 1
        AND array_upper(purpose_scope, 1) = 1
        AND purpose_scope[1] IS NOT NULL
    ) NOT VALID;
ALTER TABLE engram.hub_evidence_upload_observations
    VALIDATE CONSTRAINT hub_evidence_upload_observations_single_purpose_scope_check;

ALTER TABLE engram.hub_evidence_durability_receipts
    ADD CONSTRAINT hub_evidence_durability_receipts_single_purpose_scope_check
    CHECK (
        cardinality(purpose_scope) = 1
        AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256)
        AND array_ndims(purpose_scope) = 1
        AND array_lower(purpose_scope, 1) = 1
        AND array_upper(purpose_scope, 1) = 1
        AND purpose_scope[1] IS NOT NULL
    ) NOT VALID;
ALTER TABLE engram.hub_evidence_durability_receipts
    VALIDATE CONSTRAINT hub_evidence_durability_receipts_single_purpose_scope_check;

-- Each Inspector history domain can now seek directly to the authorized
-- purpose (or wildcard) before applying its bounded sentinel read.
CREATE INDEX robot_manifest_active_inspector_scope_idx
    ON engram.robot_manifest_active (
        tenant_id, site_id, (purpose_scope[1]), robot_id
    );

CREATE INDEX hub_sync_heads_inspector_scope_idx
    ON engram.hub_sync_heads (
        tenant_id, site_id, (purpose_scope[1]), robot_id, robot_boot_id
    );

CREATE INDEX hub_sync_sessions_inspector_scope_idx
    ON engram.hub_sync_sessions (
        tenant_id, site_id, robot_id, robot_boot_id, (purpose_scope[1])
    );

CREATE INDEX hub_sync_operations_inspector_scope_idx
    ON engram.hub_sync_operations (
        tenant_id, site_id, robot_id, robot_boot_id, (purpose_scope[1])
    );

CREATE INDEX hub_sync_event_results_fleet_inspector_idx
    ON engram.hub_sync_event_results (
        tenant_id, site_id, robot_id, robot_boot_id, (purpose_scope[1])
    );

CREATE INDEX hub_evidence_upload_tickets_inspector_scope_idx
    ON engram.hub_evidence_upload_tickets (
        tenant_id, site_id, robot_id, robot_boot_id, (purpose_scope[1])
    );

CREATE INDEX hub_evidence_upload_observations_inspector_scope_idx
    ON engram.hub_evidence_upload_observations (
        tenant_id, site_id, robot_id, robot_boot_id, (purpose_scope[1])
    );

CREATE INDEX hub_evidence_durability_receipts_inspector_scope_idx
    ON engram.hub_evidence_durability_receipts (
        tenant_id, site_id, robot_id, robot_boot_id, (purpose_scope[1])
    );
