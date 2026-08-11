SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Canonical-v1 Claim timeline lookups keep the coarse PostgreSQL range
-- operators indexable. The Hub always refines their microsecond projections
-- against the exact seconds/nanoseconds sidecars from migration 0011.
CREATE INDEX claims_v1_subject_predicate_valid_time_gist_idx
    ON engram.claims USING gist (
        tenant_id,
        site_id,
        subject_entity_id,
        predicate,
        valid_time
    )
    WHERE claim_contract_version = 1;

-- Record snapshots and append-only learned-window diffs use recorded_at for
-- the index range, then refine exact inclusive/exclusive endpoints using the
-- adjacent sidecars. Claim ID retains deterministic bounded pagination.
CREATE INDEX claims_v1_subject_predicate_recorded_at_idx
    ON engram.claims (
        tenant_id,
        site_id,
        subject_entity_id,
        predicate,
        recorded_at,
        recorded_at_seconds,
        recorded_at_nanos,
        claim_id
    )
    WHERE claim_contract_version = 1;
