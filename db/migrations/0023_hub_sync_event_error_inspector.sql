SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Keep the exact-boot Inspector read bounded while covering only rejected and
-- quarantined Event results. The table's existing RLS policies still decide
-- which scoped rows are visible to the caller.
CREATE INDEX hub_sync_event_results_error_inspector_idx
    ON engram.hub_sync_event_results (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        persisted_at DESC,
        message_id DESC,
        input_index DESC
    )
    INCLUDE (result_status, reason_code)
    WHERE result_status IN ('REJECTED', 'QUARANTINED');
