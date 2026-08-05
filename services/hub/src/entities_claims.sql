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

COMMIT;
