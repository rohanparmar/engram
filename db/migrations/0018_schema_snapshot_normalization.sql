SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- PostgreSQL expands BETWEEN while storing CHECK expressions. Re-declare the
-- three affected constraints with the expanded comparisons so a schema-only
-- dump remains byte-identical after restore. These predicates are logically
-- identical to their 0013 and 0017 definitions.
ALTER TABLE engram.claim_edges
    DROP CONSTRAINT claim_edges_v1_canonical_bytes_check,
    ADD CONSTRAINT claim_edges_v1_canonical_bytes_check CHECK (
        claim_edge_contract_version = 0
        OR (
            octet_length(canonical_v1_bytes) >= 1
            AND octet_length(canonical_v1_bytes) <= 270336
            AND octet_length(canonical_v1_sha256) = 32
            AND canonical_v1_sha256
                = public.digest(canonical_v1_bytes, 'sha256')
            AND append_request_sha256 = canonical_v1_sha256
        )
    ),
    DROP CONSTRAINT claim_edges_v1_record_time_check,
    ADD CONSTRAINT claim_edges_v1_record_time_check CHECK (
        claim_edge_contract_version = 0
        OR (
            recorded_at_seconds >= -62135596800
            AND recorded_at_seconds <= 253402300799
            AND recorded_at_nanos >= 0
            AND recorded_at_nanos <= 999999999
            AND recorded_at_nanos % 1000 = 0
            AND recorded_at = engram.protobuf_timestamp_projection(
                recorded_at_seconds,
                recorded_at_nanos
            )
        )
    );

ALTER TABLE engram.identity_resolution_outcomes
    DROP CONSTRAINT identity_resolution_outcomes_reason_check,
    ADD CONSTRAINT identity_resolution_outcomes_reason_check CHECK (
        octet_length(reason) >= 1
        AND octet_length(reason) <= 256
        AND reason = btrim(reason)
    );
