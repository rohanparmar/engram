SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Version zero preserves the exact pre-M2-002 relational projection. Version
-- one binds every new Claim to the canonical ScalarValue wire and exact EMP
-- time sidecars without pretending that legacy microseconds contained nanos.
CREATE TYPE engram.claim_value_kind AS ENUM (
    'ENTITY',
    'STRING',
    'INTEGER',
    'FLOAT',
    'BOOLEAN',
    'TIMESTAMP',
    'DURATION',
    'SPATIAL_POSE',
    'JSON',
    'BYTES',
    'GEOMETRY'
);

CREATE FUNCTION engram.bounded_unique_ascii_tokens(
    tokens text[],
    maximum_count integer,
    maximum_bytes integer
)
RETURNS boolean
LANGUAGE sql
IMMUTABLE
STRICT
PARALLEL SAFE
SET search_path = pg_catalog
RETURN
    maximum_count >= 0
    AND maximum_bytes > 0
    AND cardinality(tokens) <= maximum_count
    AND NOT EXISTS (
        SELECT 1
        FROM unnest(tokens) AS token(value)
        WHERE value IS NULL
           OR value = ''
           OR value <> btrim(value)
           OR octet_length(value) > maximum_bytes
           OR value COLLATE "C" !~ '^[!-~]+$'
    )
    AND cardinality(tokens) = (
        SELECT count(DISTINCT value)::integer
        FROM unnest(tokens) AS token(value)
    );

-- Validates ordered canonical child wires and their exact SHA-256 receipts.
-- The arrays retain caller order; exact duplicate requirements are forbidden.
CREATE FUNCTION engram.bounded_canonical_byte_values(
    wires bytea[],
    hashes bytea[],
    maximum_count integer,
    maximum_item_bytes integer,
    maximum_total_bytes integer
)
RETURNS boolean
LANGUAGE sql
IMMUTABLE
STRICT
PARALLEL SAFE
SET search_path = pg_catalog
RETURN
    maximum_count >= 0
    AND maximum_item_bytes > 0
    AND maximum_total_bytes > 0
    AND cardinality(wires) = cardinality(hashes)
    AND cardinality(wires) <= maximum_count
    AND NOT EXISTS (
        SELECT 1
        FROM generate_subscripts(wires, 1) AS item(index)
        WHERE wires[item.index] IS NULL
           OR octet_length(wires[item.index]) NOT BETWEEN 1 AND maximum_item_bytes
           OR hashes[item.index] IS NULL
           OR octet_length(hashes[item.index]) <> 32
           OR hashes[item.index] <> public.digest(wires[item.index], 'sha256')
    )
    AND cardinality(wires) = (
        SELECT count(DISTINCT value)::integer
        FROM unnest(wires) AS item(value)
    )
    AND COALESCE((
        SELECT sum(octet_length(value))
        FROM unnest(wires) AS item(value)
    ), 0) <= maximum_total_bytes;

-- PostgreSQL is a microsecond relational projection. The exact seconds/nanos
-- pair remains canonical; this helper deliberately floors nanos to that
-- projection instead of claiming PostgreSQL retained greater precision.
CREATE FUNCTION engram.protobuf_timestamp_projection(
    seconds bigint,
    nanos integer
)
RETURNS timestamptz
LANGUAGE sql
IMMUTABLE
STRICT
PARALLEL SAFE
SET search_path = pg_catalog
RETURN
    timestamptz '1970-01-01 00:00:00+00'
    + (seconds::double precision * interval '1 second')
    + ((nanos / 1000)::integer * interval '1 microsecond');

-- Rounding an exclusive upper endpoint upward prevents a positive sub-
-- microsecond EMP interval from collapsing into an empty PostgreSQL range.
-- Exact comparisons always use the authoritative seconds/nanos sidecars.
CREATE FUNCTION engram.protobuf_timestamp_upper_projection(
    seconds bigint,
    nanos integer
)
RETURNS timestamptz
LANGUAGE sql
IMMUTABLE
STRICT
PARALLEL SAFE
SET search_path = pg_catalog
RETURN
    engram.protobuf_timestamp_projection(seconds, nanos)
    + CASE
        WHEN nanos % 1000 = 0 THEN interval '0 microseconds'
        ELSE interval '1 microsecond'
    END;

ALTER TABLE engram.claims
    ADD COLUMN claim_contract_version smallint NOT NULL DEFAULT 0,
    ADD COLUMN value_kind engram.claim_value_kind,
    ADD COLUMN value_protobuf bytea,
    ADD COLUMN value_sha256 bytea,
    ADD COLUMN scalar_bytes bytea,
    ADD COLUMN valid_from_seconds bigint,
    ADD COLUMN valid_from_nanos integer,
    ADD COLUMN valid_until_seconds bigint,
    ADD COLUMN valid_until_nanos integer,
    ADD COLUMN scope_valid_from_seconds bigint,
    ADD COLUMN scope_valid_from_nanos integer,
    ADD COLUMN scope_valid_until_seconds bigint,
    ADD COLUMN scope_valid_until_nanos integer,
    ADD COLUMN recorded_at_seconds bigint,
    ADD COLUMN recorded_at_nanos integer,
    ADD COLUMN visibility_groups text[] NOT NULL DEFAULT ARRAY[]::text[],
    ADD COLUMN model_content_hash bytea,
    ADD COLUMN authority_id uuid,
    ADD COLUMN authority_epoch numeric(20, 0),
    ADD COLUMN embodiment_requirement_protobufs bytea[] NOT NULL DEFAULT ARRAY[]::bytea[],
    ADD COLUMN embodiment_requirement_sha256s bytea[] NOT NULL DEFAULT ARRAY[]::bytea[],
    ADD COLUMN append_request_sha256 bytea;

-- Existing rows materialize as the explicit legacy contract above. Every
-- future insert defaults to v1 and the parent guard below rejects callers that
-- try to opt back into the legacy write path.
ALTER TABLE engram.claims
    ALTER COLUMN claim_contract_version SET DEFAULT 1;

-- The original anonymous check covered only the draft relational arms. Replace
-- it with a named version-aware invariant. A v1 SpatialPose has no lossy SQL
-- projection; its canonical protobuf is still an exact typed value.
ALTER TABLE engram.claims
    DROP CONSTRAINT claims_check,
    ADD CONSTRAINT claims_v1_value_contract_check CHECK (
        (
            claim_contract_version = 0
            AND value_kind IS NULL
            AND value_protobuf IS NULL
            AND value_sha256 IS NULL
            AND scalar_bytes IS NULL
            AND num_nonnulls(
                object_entity_id,
                scalar_text,
                scalar_integer,
                scalar_float,
                scalar_boolean,
                scalar_timestamp,
                scalar_duration,
                scalar_geometry,
                extension_value
            ) = 1
        )
        OR
        (
            claim_contract_version = 1
            AND value_kind IS NOT NULL
            AND value_protobuf IS NOT NULL
            AND octet_length(value_protobuf) BETWEEN 1 AND 1048576
            AND value_sha256 IS NOT NULL
            AND octet_length(value_sha256) = 32
            AND value_sha256 = public.digest(value_protobuf, 'sha256')
            AND (
                (
                    value_kind = 'ENTITY'
                    AND object_entity_id IS NOT NULL
                    AND num_nonnulls(
                        object_entity_id,
                        scalar_text,
                        scalar_integer,
                        scalar_float,
                        scalar_boolean,
                        scalar_timestamp,
                        scalar_duration,
                        scalar_geometry,
                        extension_value,
                        scalar_bytes
                    ) = 1
                )
                OR
                (
                    value_kind = 'STRING'
                    AND scalar_text IS NOT NULL
                    AND num_nonnulls(
                        object_entity_id,
                        scalar_text,
                        scalar_integer,
                        scalar_float,
                        scalar_boolean,
                        scalar_timestamp,
                        scalar_duration,
                        scalar_geometry,
                        extension_value,
                        scalar_bytes
                    ) = 1
                )
                OR
                (
                    value_kind = 'INTEGER'
                    AND scalar_integer IS NOT NULL
                    AND num_nonnulls(
                        object_entity_id,
                        scalar_text,
                        scalar_integer,
                        scalar_float,
                        scalar_boolean,
                        scalar_timestamp,
                        scalar_duration,
                        scalar_geometry,
                        extension_value,
                        scalar_bytes
                    ) = 1
                )
                OR
                (
                    value_kind = 'FLOAT'
                    AND scalar_float IS NOT NULL
                    AND num_nonnulls(
                        object_entity_id,
                        scalar_text,
                        scalar_integer,
                        scalar_float,
                        scalar_boolean,
                        scalar_timestamp,
                        scalar_duration,
                        scalar_geometry,
                        extension_value,
                        scalar_bytes
                    ) = 1
                )
                OR
                (
                    value_kind = 'BOOLEAN'
                    AND scalar_boolean IS NOT NULL
                    AND num_nonnulls(
                        object_entity_id,
                        scalar_text,
                        scalar_integer,
                        scalar_float,
                        scalar_boolean,
                        scalar_timestamp,
                        scalar_duration,
                        scalar_geometry,
                        extension_value,
                        scalar_bytes
                    ) = 1
                )
                OR
                (
                    value_kind = 'TIMESTAMP'
                    AND scalar_timestamp IS NOT NULL
                    AND num_nonnulls(
                        object_entity_id,
                        scalar_text,
                        scalar_integer,
                        scalar_float,
                        scalar_boolean,
                        scalar_timestamp,
                        scalar_duration,
                        scalar_geometry,
                        extension_value,
                        scalar_bytes
                    ) = 1
                )
                OR
                (
                    value_kind = 'DURATION'
                    AND scalar_duration IS NOT NULL
                    AND num_nonnulls(
                        object_entity_id,
                        scalar_text,
                        scalar_integer,
                        scalar_float,
                        scalar_boolean,
                        scalar_timestamp,
                        scalar_duration,
                        scalar_geometry,
                        extension_value,
                        scalar_bytes
                    ) = 1
                )
                OR
                (
                    value_kind = 'SPATIAL_POSE'
                    AND num_nonnulls(
                        object_entity_id,
                        scalar_text,
                        scalar_integer,
                        scalar_float,
                        scalar_boolean,
                        scalar_timestamp,
                        scalar_duration,
                        scalar_geometry,
                        extension_value,
                        scalar_bytes
                    ) = 0
                )
                OR
                (
                    value_kind = 'JSON'
                    AND extension_value IS NOT NULL
                    AND num_nonnulls(
                        object_entity_id,
                        scalar_text,
                        scalar_integer,
                        scalar_float,
                        scalar_boolean,
                        scalar_timestamp,
                        scalar_duration,
                        scalar_geometry,
                        extension_value,
                        scalar_bytes
                    ) = 1
                )
                OR
                (
                    value_kind = 'BYTES'
                    AND scalar_bytes IS NOT NULL
                    AND octet_length(scalar_bytes) <= 1048576
                    AND num_nonnulls(
                        object_entity_id,
                        scalar_text,
                        scalar_integer,
                        scalar_float,
                        scalar_boolean,
                        scalar_timestamp,
                        scalar_duration,
                        scalar_geometry,
                        extension_value,
                        scalar_bytes
                    ) = 1
                )
                OR
                (
                    value_kind = 'GEOMETRY'
                    AND scalar_geometry IS NOT NULL
                    AND num_nonnulls(
                        object_entity_id,
                        scalar_text,
                        scalar_integer,
                        scalar_float,
                        scalar_boolean,
                        scalar_timestamp,
                        scalar_duration,
                        scalar_geometry,
                        extension_value,
                        scalar_bytes
                    ) = 1
                )
            )
        )
    ),
    ADD CONSTRAINT claims_v1_valid_time_check CHECK (
        (
            claim_contract_version = 0
            AND valid_from_seconds IS NULL
            AND valid_from_nanos IS NULL
            AND valid_until_seconds IS NULL
            AND valid_until_nanos IS NULL
        )
        OR (
            claim_contract_version = 1
            AND valid_from_seconds IS NOT NULL
            AND valid_from_seconds BETWEEN -62135596800 AND 253402300799
            AND valid_from_nanos IS NOT NULL
            AND valid_from_nanos BETWEEN 0 AND 999999999
            AND (
                (valid_until_seconds IS NULL AND valid_until_nanos IS NULL)
                OR (
                    valid_until_seconds IS NOT NULL
                    AND valid_until_nanos IS NOT NULL
                    AND valid_until_seconds BETWEEN -62135596800 AND 253402300799
                    AND valid_until_nanos BETWEEN 0 AND 999999999
                    AND (valid_until_seconds, valid_until_nanos)
                        > (valid_from_seconds, valid_from_nanos)
                )
            )
            AND lower(valid_time) = engram.protobuf_timestamp_projection(
                valid_from_seconds,
                valid_from_nanos
            )
            AND (
                (
                    valid_until_seconds IS NULL
                    AND upper(valid_time) IS NULL
                )
                OR (
                    valid_until_seconds IS NOT NULL
                    AND upper(valid_time) = engram.protobuf_timestamp_upper_projection(
                        valid_until_seconds,
                        valid_until_nanos
                    )
                )
            )
        )
    ),
    ADD CONSTRAINT claims_v1_scope_time_check CHECK (
        (
            claim_contract_version = 0
            AND scope_valid_from_seconds IS NULL
            AND scope_valid_from_nanos IS NULL
            AND scope_valid_until_seconds IS NULL
            AND scope_valid_until_nanos IS NULL
        )
        OR (
            claim_contract_version = 1
            AND (
                (
                    scope_time IS NULL
                    AND scope_valid_from_seconds IS NULL
                    AND scope_valid_from_nanos IS NULL
                    AND scope_valid_until_seconds IS NULL
                    AND scope_valid_until_nanos IS NULL
                )
                OR (
                    scope_time IS NOT NULL
                    AND scope_valid_from_seconds IS NOT NULL
                    AND scope_valid_from_seconds
                        BETWEEN -62135596800 AND 253402300799
                    AND scope_valid_from_nanos IS NOT NULL
                    AND scope_valid_from_nanos BETWEEN 0 AND 999999999
                    AND (
                        (
                            scope_valid_until_seconds IS NULL
                            AND scope_valid_until_nanos IS NULL
                        )
                        OR (
                            scope_valid_until_seconds IS NOT NULL
                            AND scope_valid_until_nanos IS NOT NULL
                            AND scope_valid_until_seconds
                                BETWEEN -62135596800 AND 253402300799
                            AND scope_valid_until_nanos BETWEEN 0 AND 999999999
                            AND (
                                scope_valid_until_seconds,
                                scope_valid_until_nanos
                            ) > (
                                scope_valid_from_seconds,
                                scope_valid_from_nanos
                            )
                        )
                    )
                    AND lower(scope_time) = engram.protobuf_timestamp_projection(
                        scope_valid_from_seconds,
                        scope_valid_from_nanos
                    )
                    AND (
                        (
                            scope_valid_until_seconds IS NULL
                            AND upper(scope_time) IS NULL
                        )
                        OR (
                            scope_valid_until_seconds IS NOT NULL
                            AND upper(scope_time) = engram.protobuf_timestamp_upper_projection(
                                scope_valid_until_seconds,
                                scope_valid_until_nanos
                            )
                        )
                    )
                )
            )
        )
    ),
    ADD CONSTRAINT claims_v1_recorded_time_check CHECK (
        (
            claim_contract_version = 0
            AND recorded_at_seconds IS NULL
            AND recorded_at_nanos IS NULL
        )
        OR (
            claim_contract_version = 1
            AND recorded_at_seconds IS NOT NULL
            AND recorded_at_seconds BETWEEN -62135596800 AND 253402300799
            AND recorded_at_nanos IS NOT NULL
            AND recorded_at_nanos BETWEEN 0 AND 999999999
            AND recorded_at_nanos % 1000 = 0
            AND recorded_at = engram.protobuf_timestamp_projection(
                recorded_at_seconds,
                recorded_at_nanos
            )
        )
    ),
    ADD CONSTRAINT claims_v1_scope_receipt_check CHECK (
        (
            claim_contract_version = 0
            AND cardinality(visibility_groups) = 0
            AND authority_id IS NULL
            AND authority_epoch IS NULL
            AND cardinality(embodiment_requirement_protobufs) = 0
            AND cardinality(embodiment_requirement_sha256s) = 0
            AND append_request_sha256 IS NULL
        )
        OR (
            claim_contract_version = 1
            AND engram.bounded_unique_ascii_tokens(
                visibility_groups,
                64,
                256
            )
            AND engram.bounded_canonical_byte_values(
                embodiment_requirement_protobufs,
                embodiment_requirement_sha256s,
                64,
                2098176,
                4194304
            )
            AND (
                (authority_id IS NULL AND authority_epoch IS NULL)
                OR (
                    authority_id IS NOT NULL AND authority_epoch IS NOT NULL
                    AND uuid_extract_version(authority_id) IS NOT DISTINCT FROM 7
                    AND authority_epoch BETWEEN 0 AND 18446744073709551615
                )
            )
            AND append_request_sha256 IS NOT NULL
            AND octet_length(append_request_sha256) = 32
        )
    ),
    ADD CONSTRAINT claims_v1_finite_confidence_check CHECK (
        claim_contract_version = 0
        OR initial_confidence NOT IN (
            'NaN'::double precision,
            'Infinity'::double precision,
            '-Infinity'::double precision
        )
    ),
    ADD CONSTRAINT claims_v1_model_provenance_check CHECK (
        (
            claim_contract_version = 0
            AND model_content_hash IS NULL
        ) OR (
            claim_contract_version = 1
            AND
            proposer_type IN (
                'HUMAN',
                'ROBOT',
                'MODEL',
                'SERVICE',
                'EXTERNAL_SYSTEM'
            )
            AND (
                (
                    proposer_type = 'MODEL'
                    AND status = 'PROPOSED'
                    AND NULLIF(btrim(model_id), '') IS NOT NULL
                    AND model_content_hash IS NOT NULL
                    AND octet_length(model_content_hash) = 32
                    AND input_hash IS NOT NULL
                    AND prompt_hash IS NOT NULL
                )
                OR (
                    proposer_type <> 'MODEL'
                    AND model_id IS NULL
                    AND model_content_hash IS NULL
                    AND input_hash IS NULL
                    AND prompt_hash IS NULL
                )
            )
        )
    );

-- New v1 rows receive one database clock sample. The typed Hub never accepts a
-- recorded time from its caller; overwriting here also prevents trusted raw DML
-- from manufacturing record time for a v1 row.
CREATE FUNCTION engram.prepare_claim_record_time()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    recorded_clock timestamptz;
    recorded_seconds numeric;
BEGIN
    IF NEW.claim_contract_version = 1 THEN
        recorded_clock := clock_timestamp();
        recorded_seconds := floor(extract(epoch FROM recorded_clock));
        NEW.recorded_at := recorded_clock;
        NEW.recorded_at_seconds := recorded_seconds::bigint;
        NEW.recorded_at_nanos := (
            (extract(epoch FROM recorded_clock) - recorded_seconds)
            * 1000000000
        )::integer;
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER prepare_claim_record_time
    BEFORE INSERT ON engram.claims
    FOR EACH ROW EXECUTE FUNCTION engram.prepare_claim_record_time();

-- Foreign keys deliberately do not stand in for authorization. For new rows,
-- this invoker guard performs ordinary forced-RLS reads and collapses absent,
-- hidden, cross-site, wrong-purpose, and spoofed-proposer parents to one error.
-- Legacy v0 rows remain readable, but no post-migration writer can append one.
CREATE FUNCTION engram.guard_claim_parent_references()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
BEGIN
    IF NEW.claim_contract_version <> 1 THEN
        RAISE EXCEPTION 'claim parent invariant violation'
            USING ERRCODE = '23514';
    END IF;

    IF engram.current_tenant_id() IS NULL
        OR engram.current_site_id() IS NULL
        OR engram.current_actor_id() IS NULL
        OR engram.current_purpose() IS NULL
        OR NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR NEW.proposed_by_actor_id IS DISTINCT FROM engram.current_actor_id()
        OR NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]::text[]
    THEN
        RAISE EXCEPTION 'claim parent invariant violation'
            USING ERRCODE = '23514';
    END IF;

    IF NOT EXISTS (
        SELECT 1
        FROM engram.sites AS site
        WHERE site.tenant_id = NEW.tenant_id
          AND site.site_id = NEW.site_id
          AND site.retired_at IS NULL
          AND (
              '*' = ANY (site.purpose_scope)
              OR NEW.purpose_scope <@ site.purpose_scope
          )
    ) OR NOT EXISTS (
        SELECT 1
        FROM engram.events AS source_event
        WHERE source_event.tenant_id = NEW.tenant_id
          AND source_event.site_id = NEW.site_id
          AND source_event.event_id = NEW.source_event_id
          AND (
              '*' = ANY (source_event.purpose_scope)
              OR NEW.purpose_scope <@ source_event.purpose_scope
          )
    ) OR NOT EXISTS (
        SELECT 1
        FROM engram.event_admission_records AS admission
        WHERE admission.tenant_id = NEW.tenant_id
          AND admission.site_id = NEW.site_id
          AND admission.event_id = NEW.source_event_id
          AND (
              '*' = ANY (admission.purpose_scope)
              OR NEW.purpose_scope <@ admission.purpose_scope
          )
    ) OR NOT EXISTS (
        SELECT 1
        FROM engram.actors AS proposer
        WHERE proposer.tenant_id = NEW.tenant_id
          AND proposer.site_id = NEW.site_id
          AND proposer.actor_id = NEW.proposed_by_actor_id
          AND (
              '*' = ANY (proposer.purpose_scope)
              OR NEW.purpose_scope <@ proposer.purpose_scope
          )
    ) THEN
        RAISE EXCEPTION 'claim parent invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER guard_claim_parent_references
    BEFORE INSERT ON engram.claims
    FOR EACH ROW EXECUTE FUNCTION engram.guard_claim_parent_references();

REVOKE ALL ON FUNCTION engram.bounded_unique_ascii_tokens(text[], integer, integer)
    FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.bounded_canonical_byte_values(bytea[], bytea[], integer, integer, integer)
    FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.protobuf_timestamp_projection(bigint, integer)
    FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.protobuf_timestamp_upper_projection(bigint, integer)
    FROM PUBLIC;
GRANT EXECUTE ON FUNCTION engram.bounded_unique_ascii_tokens(text[], integer, integer)
    TO engram_app;
GRANT EXECUTE ON FUNCTION engram.bounded_canonical_byte_values(bytea[], bytea[], integer, integer, integer)
    TO engram_app;
GRANT EXECUTE ON FUNCTION engram.protobuf_timestamp_projection(bigint, integer)
    TO engram_app;
GRANT EXECUTE ON FUNCTION engram.protobuf_timestamp_upper_projection(bigint, integer)
    TO engram_app;

REVOKE ALL ON FUNCTION engram.prepare_claim_record_time() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_claim_parent_references() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.prepare_claim_record_time()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.guard_claim_parent_references()
    FROM engram_app, engram_readonly;
