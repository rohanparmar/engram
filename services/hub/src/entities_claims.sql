BEGIN;
SET LOCAL ROLE engram_app;
SET LOCAL engram.tenant_id = :'tenant_id';
SET LOCAL engram.site_id = :'site_id';
SET LOCAL engram.actor_id = :'actor_id';
SET LOCAL engram.purpose = :'purpose';

\if :entity_create
WITH created AS (
    INSERT INTO engram.entities (
        entity_id,
        tenant_id,
        site_id,
        entity_type,
        display_name,
        status,
        privacy_scope,
        purpose_scope
    ) VALUES (
        :'entity_id'::uuid,
        :'tenant_id'::uuid,
        :'site_id'::uuid,
        :'entity_type',
        :'display_name',
        :'entity_status'::engram.entity_status,
        ARRAY[:'privacy_scope']::text[],
        ARRAY[:'purpose']::text[]
    )
    RETURNING *
)
SELECT
    'ENTITY',
    entity_id::text,
    entity_type,
    status::text,
    display_name,
    array_to_string(privacy_scope, ','),
    array_to_string(purpose_scope, ',')
FROM created;
\endif

\if :entity_list
SELECT
    'ENTITY',
    entity_id::text,
    entity_type,
    status::text,
    display_name,
    array_to_string(privacy_scope, ','),
    array_to_string(purpose_scope, ',')
FROM engram.entities
ORDER BY entity_id;
\endif

\if :entity_get
WITH selected AS MATERIALIZED (
    SELECT *
    FROM engram.entities
    WHERE entity_id = :'entity_id'::uuid
)
SELECT
    'ENTITY',
    entity_id::text,
    entity_type,
    status::text,
    display_name,
    array_to_string(privacy_scope, ','),
    array_to_string(purpose_scope, ',')
FROM selected
UNION ALL
SELECT
    'NOT_FOUND',
    :'entity_id',
    '',
    '',
    '',
    '',
    ''
WHERE NOT EXISTS (SELECT 1 FROM selected);
\endif

\if :ownership_append
WITH created AS (
    INSERT INTO engram.claims (
        claim_id,
        tenant_id,
        site_id,
        subject_entity_id,
        predicate,
        object_entity_id,
        valid_time,
        source_event_id,
        proposed_by_actor_id,
        proposer_type,
        proposer_version,
        initial_confidence,
        purpose_scope,
        privacy_class
    ) VALUES (
        :'claim_id'::uuid,
        :'tenant_id'::uuid,
        :'site_id'::uuid,
        :'subject_id'::uuid,
        'owned_by',
        :'owner_id'::uuid,
        tstzrange(
            :'valid_from'::timestamptz,
            NULLIF(:'valid_to', '-')::timestamptz,
            '[)'
        ),
        :'source_event_id'::uuid,
        :'actor_id'::uuid,
        :'proposer_type',
        :'proposer_version',
        :'confidence'::double precision,
        ARRAY[:'purpose']::text[],
        :'privacy_class'::engram.privacy_class
    )
    RETURNING *
)
SELECT
    'OWNERSHIP',
    claim_id::text,
    subject_entity_id::text,
    predicate,
    object_entity_id::text,
    to_char(
        lower(valid_time) AT TIME ZONE 'UTC',
        'YYYY-MM-DD"T"HH24:MI:SS.US"Z"'
    ),
    COALESCE(
        to_char(
            upper(valid_time) AT TIME ZONE 'UTC',
            'YYYY-MM-DD"T"HH24:MI:SS.US"Z"'
        ),
        ''
    ),
    to_char(
        recorded_at AT TIME ZONE 'UTC',
        'YYYY-MM-DD"T"HH24:MI:SS.US"Z"'
    ),
    source_event_id::text,
    proposed_by_actor_id::text,
    proposer_type,
    proposer_version,
    initial_confidence::text,
    array_to_string(purpose_scope, ','),
    privacy_class::text,
    status::text
FROM created;
\endif

\if :ownership_transfer
SET LOCAL engram.transfer_claim_id = :'claim_id';
SET LOCAL engram.transfer_subject_id = :'subject_id';
SET LOCAL engram.transfer_owner_id = :'owner_id';
SET LOCAL engram.transfer_valid_from = :'valid_from';
SET LOCAL engram.transfer_valid_to = :'valid_to';
SET LOCAL engram.transfer_source_event_id = :'source_event_id';
SET LOCAL engram.transfer_superseded_claim_id = :'superseded_claim_id';
SET LOCAL engram.transfer_proposer_type = :'proposer_type';
SET LOCAL engram.transfer_proposer_version = :'proposer_version';
SET LOCAL engram.transfer_confidence = :'confidence';
SET LOCAL engram.transfer_privacy_class = :'privacy_class';

DO $ownership_transfer$
DECLARE
    new_claim_id uuid := current_setting('engram.transfer_claim_id')::uuid;
    new_subject_id uuid := current_setting('engram.transfer_subject_id')::uuid;
    new_owner_id uuid := current_setting('engram.transfer_owner_id')::uuid;
    new_source_event_id uuid :=
        current_setting('engram.transfer_source_event_id')::uuid;
    old_claim_id uuid :=
        current_setting('engram.transfer_superseded_claim_id')::uuid;
    new_valid_time tstzrange := tstzrange(
        current_setting('engram.transfer_valid_from')::timestamptz,
        NULLIF(current_setting('engram.transfer_valid_to'), '-')::timestamptz,
        '[)'
    );
    old_claim engram.claims%ROWTYPE;
BEGIN
    IF EXISTS (
        SELECT 1
        FROM engram.claims
        WHERE claim_id = new_claim_id
    ) THEN
        RAISE EXCEPTION 'ownership transfer claim ID already exists: %',
            new_claim_id;
    END IF;

    SELECT *
    INTO old_claim
    FROM engram.claims
    WHERE claim_id = old_claim_id
      AND tenant_id = engram.current_tenant_id()
      AND site_id = engram.current_site_id()
      AND engram.current_purpose() = ANY (purpose_scope);

    IF NOT FOUND THEN
        RAISE EXCEPTION
            'superseded ownership claim % was not found in the current scope',
            old_claim_id;
    END IF;
    IF old_claim.predicate <> 'owned_by' THEN
        RAISE EXCEPTION
            'superseded ownership claim % must use predicate owned_by',
            old_claim_id;
    END IF;
    IF old_claim.subject_entity_id <> new_subject_id THEN
        RAISE EXCEPTION
            'superseded ownership claim % must have the same subject',
            old_claim_id;
    END IF;
    IF old_claim.object_entity_id IS NULL THEN
        RAISE EXCEPTION
            'superseded ownership claim % must have an entity owner',
            old_claim_id;
    END IF;
    IF old_claim.object_entity_id = new_owner_id THEN
        RAISE EXCEPTION
            'ownership transfer must change owner from the superseded claim';
    END IF;
    IF NOT engram.emp_time_interval(new_valid_time) THEN
        RAISE EXCEPTION 'ownership transfer has an invalid world-valid interval';
    END IF;
    IF lower(old_claim.valid_time) >= lower(new_valid_time) THEN
        RAISE EXCEPTION
            'ownership transfer must begin later in world time than the superseded claim';
    END IF;
    IF NOT EXISTS (
        SELECT 1
        FROM engram.events
        WHERE event_id = new_source_event_id
          AND tenant_id = engram.current_tenant_id()
          AND site_id = engram.current_site_id()
          AND engram.current_purpose() = ANY (purpose_scope)
    ) THEN
        RAISE EXCEPTION
            'ownership transfer source Event % was not found in the current scope',
            new_source_event_id;
    END IF;

    INSERT INTO engram.claims (
        claim_id,
        tenant_id,
        site_id,
        subject_entity_id,
        predicate,
        object_entity_id,
        valid_time,
        source_event_id,
        proposed_by_actor_id,
        proposer_type,
        proposer_version,
        initial_confidence,
        purpose_scope,
        privacy_class
    ) VALUES (
        new_claim_id,
        engram.current_tenant_id(),
        engram.current_site_id(),
        new_subject_id,
        'owned_by',
        new_owner_id,
        new_valid_time,
        new_source_event_id,
        engram.current_actor_id(),
        current_setting('engram.transfer_proposer_type'),
        current_setting('engram.transfer_proposer_version'),
        current_setting('engram.transfer_confidence')::double precision,
        ARRAY[engram.current_purpose()]::text[],
        current_setting('engram.transfer_privacy_class')::engram.privacy_class
    );

    INSERT INTO engram.claim_edges (
        tenant_id,
        site_id,
        from_claim_id,
        to_claim_id,
        edge_kind,
        source_event_id,
        purpose_scope
    ) VALUES (
        engram.current_tenant_id(),
        engram.current_site_id(),
        new_claim_id,
        old_claim_id,
        'SUPERSEDES',
        new_source_event_id,
        ARRAY[engram.current_purpose()]::text[]
    );
END
$ownership_transfer$;

SELECT
    'OWNERSHIP_TRANSFER',
    claim.claim_id::text,
    claim.subject_entity_id::text,
    claim.object_entity_id::text,
    to_char(
        lower(claim.valid_time) AT TIME ZONE 'UTC',
        'YYYY-MM-DD"T"HH24:MI:SS.US"Z"'
    ),
    COALESCE(
        to_char(
            upper(claim.valid_time) AT TIME ZONE 'UTC',
            'YYYY-MM-DD"T"HH24:MI:SS.US"Z"'
        ),
        ''
    ),
    to_char(
        claim.recorded_at AT TIME ZONE 'UTC',
        'YYYY-MM-DD"T"HH24:MI:SS.US"Z"'
    ),
    claim.source_event_id::text,
    claim.proposed_by_actor_id::text,
    claim.proposer_type,
    claim.proposer_version,
    claim.initial_confidence::text,
    array_to_string(claim.purpose_scope, ','),
    claim.privacy_class::text,
    claim.status::text,
    edge.edge_kind::text,
    edge.to_claim_id::text
FROM engram.claims AS claim
JOIN engram.claim_edges AS edge
  ON edge.tenant_id = claim.tenant_id
 AND edge.site_id = claim.site_id
 AND edge.from_claim_id = claim.claim_id
 AND edge.edge_kind = 'SUPERSEDES'
WHERE claim.claim_id = :'claim_id'::uuid
  AND edge.to_claim_id = :'superseded_claim_id'::uuid;
\endif

\if :ownership_list
SELECT
    'OWNERSHIP',
    claim_id::text,
    subject_entity_id::text,
    predicate,
    object_entity_id::text,
    to_char(
        lower(valid_time) AT TIME ZONE 'UTC',
        'YYYY-MM-DD"T"HH24:MI:SS.US"Z"'
    ),
    COALESCE(
        to_char(
            upper(valid_time) AT TIME ZONE 'UTC',
            'YYYY-MM-DD"T"HH24:MI:SS.US"Z"'
        ),
        ''
    ),
    to_char(
        recorded_at AT TIME ZONE 'UTC',
        'YYYY-MM-DD"T"HH24:MI:SS.US"Z"'
    ),
    source_event_id::text,
    proposed_by_actor_id::text,
    proposer_type,
    proposer_version,
    initial_confidence::text,
    array_to_string(purpose_scope, ','),
    privacy_class::text,
    status::text
FROM engram.claims
WHERE predicate = 'owned_by'
  AND object_entity_id IS NOT NULL
ORDER BY recorded_at, claim_id;
\endif

\if :ownership_lineage
SELECT
    'OWNERSHIP_LINEAGE_CLAIM',
    claim_id::text,
    subject_entity_id::text,
    object_entity_id::text,
    to_char(
        lower(valid_time) AT TIME ZONE 'UTC',
        'YYYY-MM-DD"T"HH24:MI:SS.US"Z"'
    ),
    COALESCE(
        to_char(
            upper(valid_time) AT TIME ZONE 'UTC',
            'YYYY-MM-DD"T"HH24:MI:SS.US"Z"'
        ),
        ''
    ),
    source_event_id::text
FROM engram.claims
WHERE subject_entity_id = :'subject_id'::uuid
  AND predicate = 'owned_by'
  AND object_entity_id IS NOT NULL
ORDER BY lower(valid_time), claim_id;

SELECT
    'OWNERSHIP_LINEAGE_EDGE',
    edge.from_claim_id::text,
    edge.edge_kind::text,
    edge.to_claim_id::text,
    edge.source_event_id::text,
    array_to_string(edge.purpose_scope, ',')
FROM engram.claim_edges AS edge
JOIN engram.claims AS newer
  ON newer.tenant_id = edge.tenant_id
 AND newer.site_id = edge.site_id
 AND newer.claim_id = edge.from_claim_id
JOIN engram.claims AS older
  ON older.tenant_id = edge.tenant_id
 AND older.site_id = edge.site_id
 AND older.claim_id = edge.to_claim_id
WHERE edge.edge_kind = 'SUPERSEDES'
  AND newer.subject_entity_id = :'subject_id'::uuid
  AND older.subject_entity_id = :'subject_id'::uuid
  AND newer.predicate = 'owned_by'
  AND older.predicate = 'owned_by'
ORDER BY lower(newer.valid_time), edge.from_claim_id, edge.to_claim_id;
\endif

COMMIT;
