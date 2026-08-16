SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Keep the exact-boot Inspector read bounded while covering only rejected and
-- quarantined Event results. The table's existing RLS policies still decide
-- which scoped rows are visible to the caller.
ALTER TABLE engram.hub_sync_event_results
    ADD CONSTRAINT hub_sync_event_results_single_purpose_scope_check
    CHECK (
        cardinality(purpose_scope) = 1
        AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256)
        AND array_ndims(purpose_scope) = 1
        AND array_lower(purpose_scope, 1) = 1
        AND array_upper(purpose_scope, 1) = 1
        AND purpose_scope[1] IS NOT NULL
    ) NOT VALID;

ALTER TABLE engram.hub_sync_event_results
    VALIDATE CONSTRAINT hub_sync_event_results_single_purpose_scope_check;

CREATE INDEX hub_sync_event_results_error_inspector_idx
    ON engram.hub_sync_event_results (
        tenant_id,
        site_id,
        (purpose_scope[1]),
        robot_id,
        robot_boot_id,
        persisted_at DESC,
        message_id DESC,
        input_index DESC
    )
    INCLUDE (result_status, reason_code)
    WHERE result_status IN ('REJECTED', 'QUARANTINED');
