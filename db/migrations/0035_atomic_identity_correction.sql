-- Preserve deferred final-state validation for one explicit HUMAN corrected SAME.
-- Exact split/new merge/outcome/source/actor/purpose lineage is required; no
-- constraint timing, historical bytes, ACLs or ACTIVE reset rule changes.
-- Rationale: docs/rfcs/proposed-atomic-identity-correction.md.

CREATE OR REPLACE FUNCTION engram.require_entity_split_members()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    target_count bigint;
    evidence_count bigint;
    affected_claim_count bigint;
    merge_source_count bigint;
    merge_claim_count bigint;
    current_claim_count bigint;
    mismatched_target_count bigint;
    mismatched_claim_count bigint;
    projection_mismatch_count bigint;
    merge_target_entity_id uuid;
    merge_source_entity_id uuid;
    merge_source_event_id uuid;
    observation_event_id uuid;
    split_source_event_id uuid := NEW.source_event_id;
    source_projection_status text;
    source_projection_target_id uuid;
BEGIN
    SELECT
        merge.target_entity_id,
        merge.source_event_id,
        hypothesis.observation_event_id
    INTO merge_target_entity_id, merge_source_event_id, observation_event_id
    FROM engram.entity_merges AS merge
    JOIN engram.identity_hypotheses AS hypothesis
      ON hypothesis.tenant_id = merge.tenant_id
     AND hypothesis.site_id = merge.site_id
     AND hypothesis.hypothesis_id = merge.source_hypothesis_id
    WHERE merge.tenant_id = NEW.tenant_id
      AND merge.site_id = NEW.site_id
      AND merge.merge_id = NEW.compensates_merge_id;

    SELECT count(*) INTO target_count
    FROM engram.entity_split_targets AS target
    WHERE target.tenant_id = NEW.tenant_id
      AND target.site_id = NEW.site_id
      AND target.split_id = NEW.split_id;
    SELECT count(*) INTO evidence_count
    FROM engram.entity_split_evidence_segments AS evidence
    WHERE evidence.tenant_id = NEW.tenant_id
      AND evidence.site_id = NEW.site_id
      AND evidence.split_id = NEW.split_id;
    SELECT count(*) INTO affected_claim_count
    FROM engram.entity_split_affected_claims AS claim
    WHERE claim.tenant_id = NEW.tenant_id
      AND claim.site_id = NEW.site_id
      AND claim.split_id = NEW.split_id;
    SELECT count(*) INTO merge_source_count
    FROM engram.entity_merge_sources AS source
    WHERE source.tenant_id = NEW.tenant_id
      AND source.site_id = NEW.site_id
      AND source.merge_id = NEW.compensates_merge_id;
    SELECT source.source_entity_id INTO merge_source_entity_id
    FROM engram.entity_merge_sources AS source
    WHERE source.tenant_id = NEW.tenant_id
      AND source.site_id = NEW.site_id
      AND source.merge_id = NEW.compensates_merge_id
    ORDER BY source.source_entity_id
    LIMIT 1;
    SELECT count(*) INTO merge_claim_count
    FROM engram.entity_merge_affected_claims AS claim
    WHERE claim.tenant_id = NEW.tenant_id
      AND claim.site_id = NEW.site_id
      AND claim.merge_id = NEW.compensates_merge_id;

    SELECT count(*) INTO mismatched_target_count
    FROM engram.entity_split_targets AS target
    LEFT JOIN engram.entity_merge_sources AS source
      ON source.tenant_id = target.tenant_id
     AND source.site_id = target.site_id
     AND source.merge_id = NEW.compensates_merge_id
     AND source.source_entity_id = target.target_entity_id
    WHERE target.tenant_id = NEW.tenant_id
      AND target.site_id = NEW.site_id
      AND target.split_id = NEW.split_id
      AND source.source_entity_id IS NULL;
    SELECT count(*) INTO mismatched_claim_count
    FROM engram.entity_split_affected_claims AS split_claim
    LEFT JOIN engram.entity_merge_affected_claims AS merge_claim
      ON merge_claim.tenant_id = split_claim.tenant_id
     AND merge_claim.site_id = split_claim.site_id
     AND merge_claim.merge_id = NEW.compensates_merge_id
     AND merge_claim.claim_id = split_claim.claim_id
    WHERE split_claim.tenant_id = NEW.tenant_id
      AND split_claim.site_id = NEW.site_id
      AND split_claim.split_id = NEW.split_id
      AND merge_claim.claim_id IS NULL;

    SELECT count(*) INTO projection_mismatch_count
    FROM engram.entity_merge_sources AS source
    LEFT JOIN engram.entities AS entity
      ON entity.tenant_id = source.tenant_id
     AND entity.site_id = source.site_id
     AND entity.entity_id = source.source_entity_id
    WHERE source.tenant_id = NEW.tenant_id
      AND source.site_id = NEW.site_id
      AND source.merge_id = NEW.compensates_merge_id
      AND NOT (
          (
              entity.status IS NOT DISTINCT FROM source.prior_status
              AND entity.merge_target_entity_id IS NULL
              AND entity.current_merge_id IS NULL
          )
          OR (
              source.prior_status = 'UNRESOLVED'
              AND entity.status = 'MERGED'
              AND EXISTS (
                  SELECT 1
                  FROM engram.entity_merges AS replacement
                  JOIN engram.entity_merge_sources AS replacement_source
                    ON replacement_source.tenant_id = replacement.tenant_id
                   AND replacement_source.site_id = replacement.site_id
                   AND replacement_source.merge_id = replacement.merge_id
                  JOIN engram.identity_hypotheses AS replacement_hypothesis
                    ON replacement_hypothesis.tenant_id = replacement.tenant_id
                   AND replacement_hypothesis.site_id = replacement.site_id
                   AND replacement_hypothesis.hypothesis_id = replacement.source_hypothesis_id
                  JOIN engram.identity_resolution_outcomes AS correction
                    ON correction.tenant_id = replacement.tenant_id
                   AND correction.site_id = replacement.site_id
                   AND correction.resolution_id = replacement.resolution_id
                  JOIN engram.actors AS reviewer
                    ON reviewer.tenant_id = correction.tenant_id
                   AND reviewer.site_id = correction.site_id
                   AND reviewer.actor_id = correction.actor_id
                  JOIN engram.entity_merges AS compensated
                    ON compensated.tenant_id = NEW.tenant_id
                   AND compensated.site_id = NEW.site_id
                   AND compensated.merge_id = NEW.compensates_merge_id
                  WHERE replacement.tenant_id = NEW.tenant_id
                    AND replacement.site_id = NEW.site_id
                    AND replacement.merge_id = entity.current_merge_id
                    AND replacement.merge_id <> NEW.compensates_merge_id
                    AND replacement.target_entity_id = entity.merge_target_entity_id
                    AND replacement.decision_basis = 'HUMAN'
                    AND replacement.source_event_id = NEW.source_event_id
                    AND replacement.actor_id = NEW.actor_id
                    AND replacement.purpose_scope = NEW.purpose_scope
                    AND replacement.source_hypothesis_id <> compensated.source_hypothesis_id
                    AND replacement_source.source_entity_id = source.source_entity_id
                    AND replacement_source.prior_status = source.prior_status
                    AND replacement_source.purpose_scope = NEW.purpose_scope
                    AND replacement_hypothesis.observed_entity_id = source.source_entity_id
                    AND replacement_hypothesis.status = 'UNRESOLVED'
                    AND replacement_hypothesis.purpose_scope = NEW.purpose_scope
                    AND correction.hypothesis_id = replacement.source_hypothesis_id
                    AND correction.resolution_event_id = NEW.source_event_id
                    AND correction.actor_id = NEW.actor_id
                    AND correction.outcome = 'MERGE_EXISTING_ENTITY'
                    AND correction.selected_entity_id = replacement.target_entity_id
                    AND correction.merge_id = replacement.merge_id
                    AND correction.purpose_scope = NEW.purpose_scope
                    AND reviewer.actor_type = 'HUMAN'
                    AND NOT EXISTS (
                        SELECT 1
                        FROM engram.entity_splits AS later_split
                        WHERE later_split.tenant_id = replacement.tenant_id
                          AND later_split.site_id = replacement.site_id
                          AND later_split.compensates_merge_id = replacement.merge_id
                    )
              )
          )
      );
    SELECT entity.status::text, entity.merge_target_entity_id
    INTO source_projection_status, source_projection_target_id
    FROM engram.entities AS entity
    WHERE entity.tenant_id = NEW.tenant_id
      AND entity.site_id = NEW.site_id
      AND entity.entity_id = NEW.source_entity_id;

    SELECT count(*) INTO current_claim_count
    FROM engram.claims AS claim
    WHERE claim.tenant_id = NEW.tenant_id
      AND claim.site_id = NEW.site_id
      AND (
          claim.subject_entity_id = merge_source_entity_id
          OR claim.object_entity_id = merge_source_entity_id
      )
      AND engram.context_matches(
          claim.tenant_id,
          claim.site_id,
          claim.purpose_scope
      );

    IF target_count <> NEW.expected_target_count
        OR evidence_count <> NEW.expected_evidence_segment_count
        OR affected_claim_count <> NEW.expected_affected_claim_count
        OR merge_source_count <> NEW.expected_target_count
        OR merge_claim_count <> NEW.expected_affected_claim_count
        OR current_claim_count <> NEW.expected_affected_claim_count
        OR mismatched_target_count <> 0
        OR mismatched_claim_count <> 0
        OR projection_mismatch_count <> 0
        OR NEW.source_entity_id IS DISTINCT FROM merge_target_entity_id
        OR source_projection_status IS DISTINCT FROM 'ACTIVE'
        OR source_projection_target_id IS NOT NULL
        OR split_source_event_id = merge_source_event_id
        OR split_source_event_id = observation_event_id
    THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;
