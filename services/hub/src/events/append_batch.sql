BEGIN;
SET LOCAL ROLE engram_app;
SET LOCAL engram.tenant_id = :'tenant_id';
SET LOCAL engram.site_id = :'site_id';
SET LOCAL engram.actor_id = :'actor_id';
SET LOCAL engram.purpose = :'purpose';

WITH parsed AS MATERIALIZED (
    SELECT
        ordinal::bigint AS ordinal,
        (event_json ->> 'event_id')::uuid AS event_id,
        (event_json ->> 'source_actor_id')::uuid AS source_actor_id,
        NULLIF(event_json ->> 'robot_id', '')::uuid AS robot_id,
        NULLIF(event_json ->> 'robot_boot_id', '')::uuid AS robot_boot_id,
        NULLIF(event_json ->> 'source_sequence', '')::numeric(20, 0)
            AS source_sequence,
        (event_json ->> 'observed_at')::timestamptz AS observed_at,
        (event_json ->> 'clock_uncertainty_ms')::bigint
            AS clock_uncertainty_ms,
        (event_json ->> 'hlc_physical_ms')::bigint AS hlc_physical_ms,
        (event_json ->> 'hlc_logical')::bigint AS hlc_logical,
        decode(event_json ->> 'hlc_node_id_hex', 'hex') AS hlc_node_id,
        (event_json ->> 'hlc_source_clock_uncertainty_ms')::bigint
            AS hlc_source_clock_uncertainty_ms,
        event_json ->> 'event_type' AS event_type,
        event_json ->> 'schema_version' AS schema_version,
        decode(event_json ->> 'payload_hex', 'hex') AS payload,
        CASE
            WHEN NULLIF(event_json ->> 'trace_id_hex', '') IS NULL THEN NULL
            ELSE decode(event_json ->> 'trace_id_hex', 'hex')
        END AS trace_id,
        decode(event_json ->> 'content_hash_hex', 'hex') AS content_hash,
        CASE
            WHEN NULLIF(event_json ->> 'signature_hex', '') IS NULL THEN NULL
            ELSE decode(event_json ->> 'signature_hex', 'hex')
        END AS signature,
        (event_json ->> 'privacy_class')::engram.privacy_class
            AS privacy_class,
        (event_json ->> 'retention_class')::engram.retention_class
            AS retention_class,
        ARRAY(
            SELECT jsonb_array_elements_text(event_json -> 'purpose_scope')
        ) AS purpose_scope
    FROM jsonb_array_elements(:'batch_json'::jsonb) WITH ORDINALITY
        AS batch(event_json, ordinal)
),
ranked AS (
    SELECT
        parsed.*,
        row_number() OVER (
            PARTITION BY event_id
            ORDER BY ordinal
        ) AS event_rank,
        row_number() OVER (
            PARTITION BY robot_id, robot_boot_id, source_sequence
            ORDER BY ordinal
        ) AS source_rank
    FROM parsed
),
candidates AS MATERIALIZED (
    SELECT *
    FROM ranked
    WHERE event_rank = 1
      AND (robot_id IS NULL OR source_rank = 1)
),
inserted AS (
    INSERT INTO engram.events (
        event_id,
        tenant_id,
        site_id,
        source_actor_id,
        robot_id,
        robot_boot_id,
        source_sequence,
        observed_at,
        clock_uncertainty_ms,
        hlc_physical_ms,
        hlc_logical,
        hlc_node_id,
        hlc_source_clock_uncertainty_ms,
        event_type,
        schema_version,
        payload,
        trace_id,
        content_hash,
        signature,
        privacy_class,
        retention_class,
        purpose_scope
    )
    SELECT
        event_id,
        :'tenant_id'::uuid,
        :'site_id'::uuid,
        source_actor_id,
        robot_id,
        robot_boot_id,
        source_sequence,
        observed_at,
        clock_uncertainty_ms,
        hlc_physical_ms,
        hlc_logical,
        hlc_node_id,
        hlc_source_clock_uncertainty_ms,
        event_type,
        schema_version,
        payload,
        trace_id,
        content_hash,
        signature,
        privacy_class,
        retention_class,
        purpose_scope
    FROM candidates
    ON CONFLICT DO NOTHING
    RETURNING event_id
)
SELECT
    parsed.ordinal,
    parsed.event_id,
    CASE
        WHEN inserted.event_id IS NULL THEN 'DUPLICATE'
        ELSE 'ACCEPTED'
    END AS status
FROM parsed
LEFT JOIN candidates USING (ordinal, event_id)
LEFT JOIN inserted ON inserted.event_id = candidates.event_id
ORDER BY parsed.ordinal;

COMMIT;
