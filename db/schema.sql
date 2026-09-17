-- Engram reference schema reconstructed from Engram_Product_Spec_v1.0.md.
-- Generated from the committed migrations; protocol prose remains authoritative.
--
-- PostgreSQL database dump
--

\restrict 456cf34595a0c6d0102cd40c1c82953b2a1a6d00543afe59bce32313ceb121c8

-- Dumped from database version 18.4 (Debian 18.4-1.pgdg13+1)
-- Dumped by pg_dump version 18.4 (Debian 18.4-1.pgdg13+1)

SET statement_timeout = 0;
SET lock_timeout = 0;
SET idle_in_transaction_session_timeout = 0;
SET transaction_timeout = 0;
SET client_encoding = 'UTF8';
SET standard_conforming_strings = on;
SELECT pg_catalog.set_config('search_path', '', false);
SET check_function_bodies = false;
SET xmloption = content;
SET client_min_messages = warning;
SET row_security = off;

--
-- Name: engram; Type: SCHEMA; Schema: -; Owner: engram_owner
--

CREATE SCHEMA engram;


ALTER SCHEMA engram OWNER TO engram_owner;

--
-- Name: engram_meta; Type: SCHEMA; Schema: -; Owner: engram_owner
--

CREATE SCHEMA engram_meta;


ALTER SCHEMA engram_meta OWNER TO engram_owner;

--
-- Name: btree_gist; Type: EXTENSION; Schema: -; Owner: -
--

CREATE EXTENSION IF NOT EXISTS btree_gist WITH SCHEMA public;


--
-- Name: EXTENSION btree_gist; Type: COMMENT; Schema: -; Owner: 
--

COMMENT ON EXTENSION btree_gist IS 'support for indexing common datatypes in GiST';


--
-- Name: pgcrypto; Type: EXTENSION; Schema: -; Owner: -
--

CREATE EXTENSION IF NOT EXISTS pgcrypto WITH SCHEMA public;


--
-- Name: EXTENSION pgcrypto; Type: COMMENT; Schema: -; Owner: 
--

COMMENT ON EXTENSION pgcrypto IS 'cryptographic functions';


--
-- Name: postgis; Type: EXTENSION; Schema: -; Owner: -
--

CREATE EXTENSION IF NOT EXISTS postgis WITH SCHEMA public;


--
-- Name: EXTENSION postgis; Type: COMMENT; Schema: -; Owner: 
--

COMMENT ON EXTENSION postgis IS 'PostGIS geometry and geography spatial types and functions';


--
-- Name: vector; Type: EXTENSION; Schema: -; Owner: -
--

CREATE EXTENSION IF NOT EXISTS vector WITH SCHEMA public;


--
-- Name: EXTENSION vector; Type: COMMENT; Schema: -; Owner: 
--

COMMENT ON EXTENSION vector IS 'vector data type and ivfflat and hnsw access methods';


--
-- Name: action_outcome_status; Type: TYPE; Schema: engram; Owner: engram_owner
--

CREATE TYPE engram.action_outcome_status AS ENUM (
    'STARTED',
    'SUCCEEDED',
    'FAILED',
    'CANCELLED',
    'OUTCOME_UNKNOWN'
);


ALTER TYPE engram.action_outcome_status OWNER TO engram_owner;

--
-- Name: belief_status; Type: TYPE; Schema: engram; Owner: engram_owner
--

CREATE TYPE engram.belief_status AS ENUM (
    'UNKNOWN',
    'PROVISIONAL',
    'CORROBORATED',
    'DISPUTED',
    'STALE',
    'SUPERSEDED',
    'REDACTED'
);


ALTER TYPE engram.belief_status OWNER TO engram_owner;

--
-- Name: claim_edge_kind; Type: TYPE; Schema: engram; Owner: engram_owner
--

CREATE TYPE engram.claim_edge_kind AS ENUM (
    'SUPPORTS',
    'CONTRADICTS',
    'SUPERSEDES',
    'CORRECTS',
    'DERIVED_FROM',
    'DEPENDS_ON',
    'SAME_PROPOSITION_AS',
    'NARROWS_SCOPE_OF'
);


ALTER TYPE engram.claim_edge_kind OWNER TO engram_owner;

--
-- Name: claim_status; Type: TYPE; Schema: engram; Owner: engram_owner
--

CREATE TYPE engram.claim_status AS ENUM (
    'RAW',
    'PROPOSED',
    'PROVISIONAL',
    'CORROBORATED',
    'DISPUTED',
    'REJECTED',
    'STALE',
    'SUPERSEDED',
    'REDACTED'
);


ALTER TYPE engram.claim_status OWNER TO engram_owner;

--
-- Name: claim_value_kind; Type: TYPE; Schema: engram; Owner: engram_owner
--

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


ALTER TYPE engram.claim_value_kind OWNER TO engram_owner;

--
-- Name: commitment_status; Type: TYPE; Schema: engram; Owner: engram_owner
--

CREATE TYPE engram.commitment_status AS ENUM (
    'OPEN',
    'IN_PROGRESS',
    'BLOCKED',
    'COMPLETED',
    'CANCELLED',
    'EXPIRED',
    'TRANSFERRED'
);


ALTER TYPE engram.commitment_status OWNER TO engram_owner;

--
-- Name: decision_kind; Type: TYPE; Schema: engram; Owner: engram_owner
--

CREATE TYPE engram.decision_kind AS ENUM (
    'USE',
    'INSPECT',
    'ASK',
    'IGNORE',
    'ABSTAIN',
    'DENY'
);


ALTER TYPE engram.decision_kind OWNER TO engram_owner;

--
-- Name: entity_status; Type: TYPE; Schema: engram; Owner: engram_owner
--

CREATE TYPE engram.entity_status AS ENUM (
    'ACTIVE',
    'UNRESOLVED',
    'MERGED',
    'SPLIT',
    'RETIRED',
    'REDACTED'
);


ALTER TYPE engram.entity_status OWNER TO engram_owner;

--
-- Name: evaluation_result_kind; Type: TYPE; Schema: engram; Owner: engram_owner
--

CREATE TYPE engram.evaluation_result_kind AS ENUM (
    'ALLOW',
    'REQUIRE_INSPECTION',
    'REQUIRE_HUMAN',
    'ABSTAIN',
    'DENY',
    'ERROR'
);


ALTER TYPE engram.evaluation_result_kind OWNER TO engram_owner;

--
-- Name: evidence_kind; Type: TYPE; Schema: engram; Owner: engram_owner
--

CREATE TYPE engram.evidence_kind AS ENUM (
    'MCAP',
    'IMAGE',
    'VIDEO_CLIP',
    'AUDIO_CLIP',
    'TRANSCRIPT',
    'POINT_CLOUD',
    'TELEMETRY',
    'DOCUMENT',
    'EXTERNAL_RECORD',
    'MODEL_ARTIFACT',
    'HUMAN_ATTESTATION'
);


ALTER TYPE engram.evidence_kind OWNER TO engram_owner;

--
-- Name: privacy_class; Type: TYPE; Schema: engram; Owner: engram_owner
--

CREATE TYPE engram.privacy_class AS ENUM (
    'PUBLIC',
    'SITE_INTERNAL',
    'PERSONAL',
    'SENSITIVE_PERSONAL',
    'RESTRICTED_OPERATIONAL',
    'SAFETY_CRITICAL'
);


ALTER TYPE engram.privacy_class OWNER TO engram_owner;

--
-- Name: retention_class; Type: TYPE; Schema: engram; Owner: engram_owner
--

CREATE TYPE engram.retention_class AS ENUM (
    'EPHEMERAL_RING',
    'TASK_WINDOW',
    'INCIDENT',
    'TRAINING_OPT_IN',
    'AUDIT_REQUIRED',
    'LEGAL_HOLD',
    'DELETE_ON_COMPLETION'
);


ALTER TYPE engram.retention_class OWNER TO engram_owner;

--
-- Name: risk_group_kind; Type: TYPE; Schema: engram; Owner: engram_owner
--

CREATE TYPE engram.risk_group_kind AS ENUM (
    'LOW',
    'MODERATE',
    'HIGH',
    'CRITICAL'
);


ALTER TYPE engram.risk_group_kind OWNER TO engram_owner;

--
-- Name: tenant_status; Type: TYPE; Schema: engram; Owner: engram_owner
--

CREATE TYPE engram.tenant_status AS ENUM (
    'ACTIVE',
    'SUSPENDED',
    'RETIRED'
);


ALTER TYPE engram.tenant_status OWNER TO engram_owner;

--
-- Name: admit_sync_pause(uuid, uuid, uuid, text, bigint); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.admit_sync_pause(p_control_request_id uuid, p_robot_id uuid, p_robot_boot_id uuid, p_reason text, p_lifetime_milliseconds bigint) RETURNS TABLE(admission_result text, control_request_id uuid, audit_event_id uuid, outcome_id uuid, status text, requested_at timestamp with time zone, expires_at timestamp with time zone)
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'engram', 'public'
    AS $$
DECLARE
    trusted_tenant_id uuid;
    trusted_site_id uuid;
    trusted_actor_id uuid;
    trusted_purpose text;
    trusted_purpose_scope text[];
    requested_at_value timestamptz;
    expires_at_value timestamptz;
    generated_audit_event_id uuid;
    generated_trace_id bytea;
    existing_audit_event_id uuid;
    existing_robot_id uuid;
    existing_robot_boot_id uuid;
    existing_requested_by uuid;
    existing_reason text;
    existing_requested_at timestamptz;
    existing_expires_at timestamptz;
    existing_purpose text;
    existing_outcome_id uuid;
    existing_status text;
    ignored_head_purpose_scope text[];
    conflict_constraint text;
BEGIN
    trusted_tenant_id := engram.current_tenant_id();
    trusted_site_id := engram.current_site_id();
    trusted_actor_id := engram.current_actor_id();
    trusted_purpose := engram.current_purpose();
    trusted_purpose_scope := ARRAY[trusted_purpose];

    IF trusted_tenant_id IS NULL
       OR trusted_site_id IS NULL
       OR trusted_actor_id IS NULL
       OR trusted_purpose IS NULL
       OR trusted_purpose = '*'
       OR octet_length(trusted_purpose) < 1
       OR octet_length(trusted_purpose) > 256
       OR trusted_purpose <> btrim(trusted_purpose)
       OR trusted_purpose ~ '[^\x20-\x7e]'
    THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::timestamptz,
            NULL::timestamptz;
        RETURN;
    END IF;

    IF p_control_request_id IS NULL
       OR uuid_extract_version(p_control_request_id) IS DISTINCT FROM 7
       OR p_robot_id IS NULL
       OR uuid_extract_version(p_robot_id) IS DISTINCT FROM 7
       OR p_robot_boot_id IS NULL
       OR uuid_extract_version(p_robot_boot_id) IS DISTINCT FROM 7
       OR p_reason IS NULL
       OR octet_length(p_reason) < 1
       OR octet_length(p_reason) > 256
       OR p_reason <> btrim(p_reason)
       OR p_reason ~ '[^\x20-\x7e]'
       OR p_lifetime_milliseconds IS NULL
       OR p_lifetime_milliseconds < 1
       OR p_lifetime_milliseconds > 600000
    THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::timestamptz,
            NULL::timestamptz;
        RETURN;
    END IF;

    -- This lock serializes all retries for one caller-minted command ID while
    -- leaving independent control requests concurrent.
    PERFORM pg_advisory_xact_lock(
        hashtextextended(p_control_request_id::text, 27)
    );

    -- The requester's actor row is part of trusted context, not caller input.
    -- Requiring its purpose scope here avoids turning a malformed GUC into a
    -- foreign-key error inside the security-definer transaction.
    IF NOT EXISTS (
        SELECT 1
        FROM engram.actors AS requester
        WHERE requester.tenant_id = trusted_tenant_id
          AND requester.site_id = trusted_site_id
          AND requester.actor_id = trusted_actor_id
          AND (
              '*' = ANY (requester.purpose_scope)
              OR trusted_purpose = ANY (requester.purpose_scope)
          )
    ) THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::timestamptz,
            NULL::timestamptz;
        RETURN;
    END IF;

    -- Head and robot visibility are deliberately exact. A hidden, unknown, or
    -- wrong-purpose target has one non-disclosing structured result, including
    -- when the caller reuses an existing command ID.
    SELECT head.purpose_scope
    INTO ignored_head_purpose_scope
    FROM engram.hub_sync_heads AS head
    JOIN engram.actors AS robot
      ON robot.tenant_id = head.tenant_id
     AND robot.site_id = head.site_id
     AND robot.actor_id = head.robot_id
    WHERE head.tenant_id = trusted_tenant_id
      AND head.site_id = trusted_site_id
      AND head.robot_id = p_robot_id
      AND head.robot_boot_id = p_robot_boot_id
      AND robot.actor_type = 'ROBOT'
      AND head.purpose_scope = trusted_purpose_scope;

    IF NOT FOUND THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::timestamptz,
            NULL::timestamptz;
        RETURN;
    END IF;

    -- A caller in the trusted current scope receives the original immutable
    -- identities only when the target, reason, purpose, and lifetime are
    -- byte-for-byte equivalent.
    SELECT
        request.audit_event_id,
        request.robot_id,
        request.robot_boot_id,
        request.requested_by,
        request.reason,
        request.requested_at,
        request.expires_at,
        request.purpose
    INTO
        existing_audit_event_id,
        existing_robot_id,
        existing_robot_boot_id,
        existing_requested_by,
        existing_reason,
        existing_requested_at,
        existing_expires_at,
        existing_purpose
    FROM engram.sync_control_requests AS request
    WHERE request.control_request_id = p_control_request_id;

    IF FOUND THEN
        SELECT outcome.outcome_id, outcome.status
        INTO existing_outcome_id, existing_status
        FROM engram.sync_control_outcomes AS outcome
        WHERE outcome.tenant_id = trusted_tenant_id
          AND outcome.site_id = trusted_site_id
          AND outcome.robot_id = existing_robot_id
          AND outcome.robot_boot_id = existing_robot_boot_id
          AND outcome.control_request_id = p_control_request_id
          AND outcome.purpose = existing_purpose
          AND outcome.status <> 'CONFLICT'
        ORDER BY outcome.observed_at DESC, outcome.outcome_id DESC
        LIMIT 1;

        IF existing_robot_id = p_robot_id
           AND existing_robot_boot_id = p_robot_boot_id
           AND existing_requested_by = trusted_actor_id
           AND existing_reason = p_reason
           AND existing_purpose = trusted_purpose
           AND existing_expires_at - existing_requested_at =
               p_lifetime_milliseconds * interval '1 millisecond'
        THEN
            RETURN QUERY SELECT
                'EXACT_REPLAY'::text,
                p_control_request_id,
                existing_audit_event_id,
                existing_outcome_id,
                COALESCE(existing_status, 'PENDING_EDGE_CONTACT')::text,
                existing_requested_at,
                existing_expires_at;
        ELSE
            RETURN QUERY SELECT
                'IDEMPOTENCY_CONFLICT'::text,
                p_control_request_id,
                existing_audit_event_id,
                existing_outcome_id,
                COALESCE(existing_status, 'PENDING_EDGE_CONTACT')::text,
                existing_requested_at,
                existing_expires_at;
        END IF;
        RETURN;
    END IF;

    requested_at_value := date_trunc('milliseconds', clock_timestamp());
    expires_at_value := requested_at_value
        + (p_lifetime_milliseconds * interval '1 millisecond');
    generated_audit_event_id := uuidv7();

    LOOP
        generated_trace_id := gen_random_bytes(16);
        EXIT WHEN generated_trace_id <>
            decode('00000000000000000000000000000000', 'hex');
    END LOOP;

    INSERT INTO engram.sync_control_audit_events (
        audit_event_id,
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        control_request_id,
        requested_by,
        trace_id,
        lane,
        command_type,
        reason,
        requested_at,
        expires_at,
        authorization_profile,
        authorization_result,
        purpose,
        purpose_scope
    ) VALUES (
        generated_audit_event_id,
        trusted_tenant_id,
        trusted_site_id,
        p_robot_id,
        p_robot_boot_id,
        p_control_request_id,
        trusted_actor_id,
        generated_trace_id,
        'EVIDENCE',
        'PAUSE_EVIDENCE_UPLOAD',
        p_reason,
        requested_at_value,
        expires_at_value,
        'engram.local-sync-control-capability/v1',
        'AUTHORIZED',
        trusted_purpose,
        trusted_purpose_scope
    );

    INSERT INTO engram.sync_control_requests (
        control_request_id,
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        requested_by,
        trace_id,
        lane,
        command_type,
        reason,
        requested_at,
        expires_at,
        authorization_profile,
        audit_event_id,
        purpose,
        purpose_scope
    ) VALUES (
        p_control_request_id,
        trusted_tenant_id,
        trusted_site_id,
        p_robot_id,
        p_robot_boot_id,
        trusted_actor_id,
        generated_trace_id,
        'EVIDENCE',
        'PAUSE_EVIDENCE_UPLOAD',
        p_reason,
        requested_at_value,
        expires_at_value,
        'engram.local-sync-control-capability/v1',
        generated_audit_event_id,
        trusted_purpose,
        trusted_purpose_scope
    );

    RETURN QUERY SELECT
        'CREATED'::text,
        p_control_request_id,
        generated_audit_event_id,
        NULL::uuid,
        'PENDING_EDGE_CONTACT'::text,
        requested_at_value,
        expires_at_value;
EXCEPTION
    WHEN unique_violation THEN
        -- A command ID that exists outside the current RLS scope is not
        -- disclosed. The structured result is the same non-disclosing
        -- NOT_FOUND shape; exact in-scope replays were returned above.
        GET STACKED DIAGNOSTICS conflict_constraint = CONSTRAINT_NAME;
        IF conflict_constraint NOT IN (
            'sync_control_requests_pkey',
            'sync_control_requests_audit_event_id_key',
            'sync_control_audit_events_pkey',
            'sync_control_audit_events_control_request_id_key'
        ) THEN
            RAISE;
        END IF;
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::timestamptz,
            NULL::timestamptz;
END
$$;


ALTER FUNCTION engram.admit_sync_pause(p_control_request_id uuid, p_robot_id uuid, p_robot_boot_id uuid, p_reason text, p_lifetime_milliseconds bigint) OWNER TO engram_owner;

--
-- Name: append_image_memory_correction_audit(uuid, uuid, uuid, uuid, uuid, uuid, uuid, uuid, bytea, text[], uuid, uuid); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.append_image_memory_correction_audit(p_event uuid, p_tenant uuid, p_site uuid, p_target uuid, p_new uuid, p_corrects uuid, p_evidence uuid, p_actor uuid, p_trace bytea, p_purposes text[], p_root uuid, p_controller uuid) RETURNS TABLE(correction_event_id uuid)
    LANGUAGE sql
    SET search_path TO 'pg_catalog'
    AS $$
    INSERT INTO engram.memory_correction_audit AS inserted (
        correction_event_id,tenant_id,site_id,target_claim_id,new_claim_id,corrects_edge_id,
        evidence_edge_id,actor_id,authority_id,authority_epoch,trace_id,purpose_scope,
        audit_contract_version,image_root_claim_id,controller_grant_id)
    SELECT p_event,p_tenant,p_site,p_target,p_new,p_corrects,p_evidence,p_actor,NULL,NULL,p_trace,p_purposes,2,p_root,p_controller
    WHERE engram.context_matches(p_tenant,p_site,p_purposes)
    ON CONFLICT DO NOTHING RETURNING inserted.correction_event_id
$$;


ALTER FUNCTION engram.append_image_memory_correction_audit(p_event uuid, p_tenant uuid, p_site uuid, p_target uuid, p_new uuid, p_corrects uuid, p_evidence uuid, p_actor uuid, p_trace bytea, p_purposes text[], p_root uuid, p_controller uuid) OWNER TO engram_owner;

--
-- Name: append_memory_correction_audit(uuid, uuid, uuid, uuid, uuid, uuid, uuid, uuid, uuid, numeric, bytea, text[]); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.append_memory_correction_audit(p_correction_event_id uuid, p_tenant_id uuid, p_site_id uuid, p_target_claim_id uuid, p_new_claim_id uuid, p_corrects_edge_id uuid, p_evidence_edge_id uuid, p_actor_id uuid, p_authority_id uuid, p_authority_epoch numeric, p_trace_id bytea, p_purpose_scope text[]) RETURNS TABLE(correction_event_id uuid)
    LANGUAGE sql
    SET search_path TO 'pg_catalog'
    AS $$
    INSERT INTO engram.memory_correction_audit AS inserted (
        correction_event_id, tenant_id, site_id, target_claim_id,
        new_claim_id, corrects_edge_id, evidence_edge_id, actor_id,
        authority_id, authority_epoch, trace_id, purpose_scope
    )
    SELECT
        p_correction_event_id, p_tenant_id, p_site_id, p_target_claim_id,
        p_new_claim_id, p_corrects_edge_id, p_evidence_edge_id, p_actor_id,
        p_authority_id, p_authority_epoch, p_trace_id, p_purpose_scope
    WHERE engram.context_matches(
          p_tenant_id,
          p_site_id,
          p_purpose_scope
      )
    ON CONFLICT DO NOTHING
    RETURNING inserted.correction_event_id
$$;


ALTER FUNCTION engram.append_memory_correction_audit(p_correction_event_id uuid, p_tenant_id uuid, p_site_id uuid, p_target_claim_id uuid, p_new_claim_id uuid, p_corrects_edge_id uuid, p_evidence_edge_id uuid, p_actor_id uuid, p_authority_id uuid, p_authority_epoch numeric, p_trace_id bytea, p_purpose_scope text[]) OWNER TO engram_owner;

--
-- Name: bounded_canonical_byte_values(bytea[], bytea[], integer, integer, integer); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.bounded_canonical_byte_values(wires bytea[], hashes bytea[], maximum_count integer, maximum_item_bytes integer, maximum_total_bytes integer) RETURNS boolean
    LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
    SET search_path TO 'pg_catalog'
    RETURN ((maximum_count >= 0) AND (maximum_item_bytes > 0) AND (maximum_total_bytes > 0) AND (cardinality(wires) = cardinality(hashes)) AND (cardinality(wires) <= maximum_count) AND (NOT (EXISTS (SELECT 1 FROM generate_subscripts(bounded_canonical_byte_values.wires, 1) item(index) WHERE (((bounded_canonical_byte_values.wires)[item.index] IS NULL) OR ((octet_length((bounded_canonical_byte_values.wires)[item.index]) < 1) OR (octet_length((bounded_canonical_byte_values.wires)[item.index]) > bounded_canonical_byte_values.maximum_item_bytes)) OR ((bounded_canonical_byte_values.hashes)[item.index] IS NULL) OR (octet_length((bounded_canonical_byte_values.hashes)[item.index]) <> 32) OR ((bounded_canonical_byte_values.hashes)[item.index] <> public.digest((bounded_canonical_byte_values.wires)[item.index], 'sha256'::text)))))) AND (cardinality(wires) = (SELECT (count(DISTINCT item.value))::integer AS count FROM unnest(bounded_canonical_byte_values.wires) item(value))) AND (COALESCE((SELECT sum(octet_length(item.value)) AS sum FROM unnest(bounded_canonical_byte_values.wires) item(value)), (0)::bigint) <= maximum_total_bytes));


ALTER FUNCTION engram.bounded_canonical_byte_values(wires bytea[], hashes bytea[], maximum_count integer, maximum_item_bytes integer, maximum_total_bytes integer) OWNER TO engram_owner;

--
-- Name: bounded_unique_ascii_tokens(text[], integer, integer); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.bounded_unique_ascii_tokens(tokens text[], maximum_count integer, maximum_bytes integer) RETURNS boolean
    LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
    SET search_path TO 'pg_catalog'
    RETURN ((maximum_count >= 0) AND (maximum_bytes > 0) AND (cardinality(tokens) <= maximum_count) AND (NOT (EXISTS (SELECT 1 FROM unnest(bounded_unique_ascii_tokens.tokens) token(value) WHERE ((token.value IS NULL) OR (token.value = ''::text) OR (token.value <> btrim(token.value)) OR (octet_length(token.value) > bounded_unique_ascii_tokens.maximum_bytes) OR ((token.value COLLATE "C") !~ '^[!-~]+$'::text))))) AND (cardinality(tokens) = (SELECT (count(DISTINCT token.value))::integer AS count FROM unnest(bounded_unique_ascii_tokens.tokens) token(value))));


ALTER FUNCTION engram.bounded_unique_ascii_tokens(tokens text[], maximum_count integer, maximum_bytes integer) OWNER TO engram_owner;

--
-- Name: check_homewalk_image_identity(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.check_homewalk_image_identity() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM engram.homewalk_imports i
        JOIN engram.homewalk_source_admissions a ON (a.tenant_id,a.site_id,a.event_id)=
            (i.tenant_id,i.site_id,NEW.assertion_event_id)
        JOIN engram.homewalk_capability_grants g ON (g.tenant_id,g.site_id,g.grant_id)=
            (a.tenant_id,a.site_id,a.grant_id)
        JOIN engram.events e ON (e.tenant_id,e.site_id,e.event_id)=
            (a.tenant_id,a.site_id,a.event_id)
        WHERE (i.tenant_id,i.site_id,i.import_id)=(NEW.tenant_id,NEW.site_id,NEW.source_import_id)
          AND i.contract_version='engram.homewalk-source-import/v2'
          AND i.purpose=NEW.purpose AND i.profile_sha256=NEW.profile_sha256
          AND i.producer_namespace=NEW.producer_namespace AND i.request_sha256=NEW.source_import_request_sha256
          AND a.purpose=NEW.purpose AND a.profile_sha256=NEW.profile_sha256
          AND a.producer_namespace=NEW.producer_namespace AND a.wire_sha256=NEW.assertion_wire_sha256
          AND g.source_role='HUMAN' AND g.capability_kind='REVIEW'
          AND e.event_type='engram.homewalk.human.image.identity.asserted'
          AND e.schema_version='homewalk-human-image-identity-v1' AND e.source_actor_id=g.actor_id
    ) OR NOT EXISTS (
        SELECT 1 FROM engram.homewalk_identity_evidence h
        WHERE (h.tenant_id,h.site_id,h.purpose,h.source_event_id,h.reference_ordinal,h.evidence_segment_id)=
            (NEW.tenant_id,NEW.site_id,NEW.purpose,NEW.source_event_id,NEW.reference_ordinal,NEW.evidence_segment_id)
    ) OR NOT EXISTS (
        SELECT 1 FROM engram.entities e
        WHERE (e.tenant_id,e.site_id,e.entity_id)=(NEW.tenant_id,NEW.site_id,NEW.entity_id)
          AND e.entity_type=NEW.entity_type AND e.status='ACTIVE' AND e.merge_target_entity_id IS NULL
          AND e.purpose_scope=NEW.purpose_scope AND e.privacy_scope=NEW.entity_privacy_scope
    ) THEN
        RAISE EXCEPTION 'image identity prerequisites unavailable' USING ERRCODE='23514';
    END IF;
    IF NEW.alias_id IS NOT NULL AND NOT EXISTS (
        SELECT 1 FROM engram.entity_aliases a
        WHERE (a.tenant_id,a.site_id,a.alias_id,a.entity_id,a.source_event_id)=
            (NEW.tenant_id,NEW.site_id,NEW.alias_id,NEW.entity_id,NEW.assertion_event_id)
          AND a.alias_kind='NAME' AND a.version=1 AND a.purpose_scope=NEW.purpose_scope
    ) THEN
        RAISE EXCEPTION 'image identity alias unavailable' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.check_homewalk_image_identity() OWNER TO engram_owner;

--
-- Name: check_homewalk_image_teaching(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.check_homewalk_image_teaching() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM engram.homewalk_imports i
        JOIN engram.homewalk_source_admissions a ON (a.tenant_id,a.site_id,a.event_id)=
            (i.tenant_id,i.site_id,NEW.assertion_event_id)
        JOIN engram.homewalk_capability_grants g ON (g.tenant_id,g.site_id,g.grant_id)=
            (a.tenant_id,a.site_id,a.grant_id)
        JOIN engram.events e ON (e.tenant_id,e.site_id,e.event_id)=
            (a.tenant_id,a.site_id,a.event_id)
        WHERE (i.tenant_id,i.site_id,i.import_id)=(NEW.tenant_id,NEW.site_id,NEW.source_import_id)
          AND i.contract_version IN ('engram.homewalk-source-import/v1', 'engram.homewalk-source-import/v2')
          AND i.purpose=NEW.purpose AND i.profile_sha256=NEW.profile_sha256
          AND i.producer_namespace=NEW.producer_namespace
          AND i.request_sha256=NEW.source_import_request_sha256
          AND a.purpose=NEW.purpose AND a.profile_sha256=NEW.profile_sha256
          AND a.producer_namespace=NEW.producer_namespace AND a.wire_sha256=NEW.assertion_wire_sha256
          AND g.source_role='HUMAN' AND g.capability_kind='REVIEW'
          AND e.event_type='engram.homewalk.human.image.teaching.asserted'
          AND e.schema_version='homewalk-human-image-teaching-v1'
          AND e.source_actor_id=g.actor_id
    ) OR NOT EXISTS (
        SELECT 1 FROM engram.homewalk_identity_evidence h
        WHERE (h.tenant_id,h.site_id,h.purpose,h.source_event_id,h.reference_ordinal,h.evidence_segment_id)=
            (NEW.tenant_id,NEW.site_id,NEW.purpose,NEW.source_event_id,NEW.reference_ordinal,NEW.evidence_segment_id)
    ) OR NOT EXISTS (
        SELECT 1 FROM engram.entities o JOIN engram.entities p USING(tenant_id,site_id)
        WHERE (o.tenant_id,o.site_id,o.entity_id,p.entity_id)=
            (NEW.tenant_id,NEW.site_id,NEW.object_entity_id,NEW.place_entity_id)
          AND o.entity_type='OBJECT_INSTANCE' AND p.entity_type='PLACE'
          AND o.status='ACTIVE' AND p.status='ACTIVE'
          AND o.purpose_scope=NEW.purpose_scope AND p.purpose_scope=NEW.purpose_scope
          AND o.privacy_scope=NEW.entity_privacy_scope AND p.privacy_scope=NEW.entity_privacy_scope
    ) OR NOT EXISTS (
        SELECT 1 FROM engram.claims c WHERE (c.tenant_id,c.site_id,c.claim_id,c.source_event_id)=
            (NEW.tenant_id,NEW.site_id,NEW.claim_id,NEW.assertion_event_id)
          AND c.subject_entity_id=NEW.object_entity_id AND c.object_entity_id=NEW.place_entity_id
          AND c.predicate='normal_location' AND c.proposer_type='HUMAN' AND c.status='PROPOSED'
          AND c.proposer_version='engram.human-image-normal-location-claim/v1'
          AND c.purpose_scope=NEW.purpose_scope
    ) THEN
        RAISE EXCEPTION 'image teaching prerequisites unavailable' USING ERRCODE='23514';
    END IF;
    IF (NEW.object_alias_id IS NOT NULL AND NOT EXISTS (
        SELECT 1 FROM engram.entity_aliases a WHERE (a.tenant_id,a.site_id,a.alias_id,a.entity_id,a.source_event_id)=
            (NEW.tenant_id,NEW.site_id,NEW.object_alias_id,NEW.object_entity_id,NEW.assertion_event_id)
          AND a.alias_kind='NAME' AND a.version=1 AND a.purpose_scope=NEW.purpose_scope
    )) OR (NEW.place_alias_id IS NOT NULL AND NOT EXISTS (
        SELECT 1 FROM engram.entity_aliases a WHERE (a.tenant_id,a.site_id,a.alias_id,a.entity_id,a.source_event_id)=
            (NEW.tenant_id,NEW.site_id,NEW.place_alias_id,NEW.place_entity_id,NEW.assertion_event_id)
          AND a.alias_kind='NAME' AND a.version=1 AND a.purpose_scope=NEW.purpose_scope
    )) THEN
        RAISE EXCEPTION 'image teaching aliases unavailable' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.check_homewalk_image_teaching() OWNER TO engram_owner;

--
-- Name: claim_edge_cycle_family(engram.claim_edge_kind); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.claim_edge_cycle_family(kind engram.claim_edge_kind) RETURNS text
    LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
    SET search_path TO 'pg_catalog'
    RETURN CASE WHEN (kind = ANY (ARRAY['SUPERSEDES'::engram.claim_edge_kind, 'CORRECTS'::engram.claim_edge_kind])) THEN 'REPLACEMENT'::text WHEN (kind = ANY (ARRAY['DERIVED_FROM'::engram.claim_edge_kind, 'DEPENDS_ON'::engram.claim_edge_kind])) THEN 'DEPENDENCY'::text WHEN (kind = 'SUPPORTS'::engram.claim_edge_kind) THEN 'SUPPORT'::text WHEN (kind = 'NARROWS_SCOPE_OF'::engram.claim_edge_kind) THEN 'SCOPE'::text ELSE NULL::text END;


ALTER FUNCTION engram.claim_edge_cycle_family(kind engram.claim_edge_kind) OWNER TO engram_owner;

--
-- Name: current_actor_id(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.current_actor_id() RETURNS uuid
    LANGUAGE plpgsql STABLE
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    value text;
BEGIN
    value := NULLIF(btrim(current_setting('engram.actor_id', true)), '');
    IF value IS NULL THEN
        RETURN NULL;
    END IF;
    RETURN value::uuid;
EXCEPTION
    WHEN invalid_text_representation THEN
        RETURN NULL;
END
$$;


ALTER FUNCTION engram.current_actor_id() OWNER TO engram_owner;

--
-- Name: current_purpose(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.current_purpose() RETURNS text
    LANGUAGE sql STABLE
    SET search_path TO 'pg_catalog'
    RETURN NULLIF(btrim(current_setting('engram.purpose'::text, true)), ''::text);


ALTER FUNCTION engram.current_purpose() OWNER TO engram_owner;

--
-- Name: current_site_id(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.current_site_id() RETURNS uuid
    LANGUAGE plpgsql STABLE
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    value text;
BEGIN
    value := NULLIF(btrim(current_setting('engram.site_id', true)), '');
    IF value IS NULL THEN
        RETURN NULL;
    END IF;
    RETURN value::uuid;
EXCEPTION
    WHEN invalid_text_representation THEN
        RETURN NULL;
END
$$;


ALTER FUNCTION engram.current_site_id() OWNER TO engram_owner;

--
-- Name: current_tenant_id(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.current_tenant_id() RETURNS uuid
    LANGUAGE plpgsql STABLE
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    value text;
BEGIN
    value := NULLIF(btrim(current_setting('engram.tenant_id', true)), '');
    IF value IS NULL THEN
        RETURN NULL;
    END IF;
    RETURN value::uuid;
EXCEPTION
    WHEN invalid_text_representation THEN
        RETURN NULL;
END
$$;


ALTER FUNCTION engram.current_tenant_id() OWNER TO engram_owner;

--
-- Name: context_matches(uuid, uuid, text[]); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.context_matches(row_tenant_id uuid, row_site_id uuid, row_purpose_scope text[]) RETURNS boolean
    LANGUAGE sql STABLE
    SET search_path TO 'pg_catalog', 'engram'
    RETURN ((engram.current_tenant_id() IS NOT NULL) AND (engram.current_site_id() IS NOT NULL) AND (engram.current_actor_id() IS NOT NULL) AND (engram.current_purpose() IS NOT NULL) AND (row_tenant_id = engram.current_tenant_id()) AND (row_site_id = engram.current_site_id()) AND (('*'::text = ANY (row_purpose_scope)) OR (engram.current_purpose() = ANY (row_purpose_scope))));


ALTER FUNCTION engram.context_matches(row_tenant_id uuid, row_site_id uuid, row_purpose_scope text[]) OWNER TO engram_owner;

--
-- Name: dispatch_sync_pause(uuid, uuid, numeric, text); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.dispatch_sync_pause(p_control_request_id uuid, p_session_id uuid, p_session_epoch numeric, p_selected_protocol_version text) RETURNS TABLE(writer_result text, outcome_id uuid, control_request_id uuid, status text, trace_id bytea, reason text, expires_at timestamp with time zone, session_id uuid, session_epoch numeric, directive_id uuid, directive_revision numeric, selected_protocol_version text)
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'engram', 'public'
    AS $$
DECLARE
    trusted_tenant_id uuid;
    trusted_site_id uuid;
    trusted_purpose text;
    trusted_purpose_scope text[];
    request_row engram.sync_control_requests%ROWTYPE;
    existing_outcome engram.sync_control_outcomes%ROWTYPE;
    existing_outcome_commit_status text;
    observed_at_value timestamptz;
    generated_outcome_id uuid;
    generated_directive_id uuid;
BEGIN
    IF current_setting('transaction_isolation') <> 'read committed' THEN
        RAISE EXCEPTION
            'sync control dispatch writer requires read committed isolation'
            USING ERRCODE = '25001';
    END IF;

    trusted_tenant_id := engram.current_tenant_id();
    trusted_site_id := engram.current_site_id();
    trusted_purpose := engram.current_purpose();
    trusted_purpose_scope := ARRAY[trusted_purpose];

    IF trusted_tenant_id IS NULL
       OR trusted_site_id IS NULL
       OR engram.current_actor_id() IS NULL
       OR trusted_purpose IS NULL
       OR trusted_purpose = '*'
       OR octet_length(trusted_purpose) < 1
       OR octet_length(trusted_purpose) > 256
       OR trusted_purpose <> btrim(trusted_purpose)
       OR trusted_purpose ~ '[^\x20-\x7e]'
       OR p_control_request_id IS NULL
       OR uuid_extract_version(p_control_request_id) IS DISTINCT FROM 7
       OR p_session_id IS NULL
       OR uuid_extract_version(p_session_id) IS DISTINCT FROM 7
       OR p_session_epoch IS NULL
       OR p_session_epoch < 1
       OR p_session_epoch > 18446744073709551615
       OR p_session_epoch <> trunc(p_session_epoch)
       OR p_selected_protocol_version IS NULL
       OR octet_length(p_selected_protocol_version) < 1
       OR octet_length(p_selected_protocol_version) > 128
       OR p_selected_protocol_version <> btrim(p_selected_protocol_version)
       OR p_selected_protocol_version ~ '[^\x21-\x7e]'
    THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::bytea,
            NULL::text,
            NULL::timestamptz,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            NULL::text;
        RETURN;
    END IF;

    SELECT request.*
    INTO request_row
    FROM engram.sync_control_requests AS request
    JOIN engram.sync_control_audit_events AS audit
      ON audit.tenant_id = request.tenant_id
     AND audit.site_id = request.site_id
     AND audit.robot_id = request.robot_id
     AND audit.robot_boot_id = request.robot_boot_id
     AND audit.control_request_id = request.control_request_id
     AND audit.audit_event_id = request.audit_event_id
     AND audit.trace_id = request.trace_id
     AND audit.lane = request.lane
     AND audit.command_type = request.command_type
     AND audit.reason = request.reason
     AND audit.requested_at = request.requested_at
     AND audit.expires_at = request.expires_at
     AND audit.authorization_profile = request.authorization_profile
     AND audit.purpose = request.purpose
     AND audit.canonical_request_hash = request.canonical_request_hash
     AND audit.authorization_result = 'AUTHORIZED'
    WHERE request.tenant_id = trusted_tenant_id
      AND request.site_id = trusted_site_id
      AND request.control_request_id = p_control_request_id
      AND request.purpose = trusted_purpose
      AND request.purpose_scope = trusted_purpose_scope
      AND request.lane = 'EVIDENCE'
      AND request.command_type = 'PAUSE_EVIDENCE_UPLOAD'
      -- Admission and dispatch are separate durable phases. A request created
      -- by this still-open transaction is not dispatchable.
      AND pg_xact_status(request.xmin::text::xid8) = 'committed';

    IF NOT FOUND THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::bytea,
            NULL::text,
            NULL::timestamptz,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            NULL::text;
        RETURN;
    END IF;

    -- Match the Hub stream's lock order: scope advisory lock, then command
    -- advisory lock, then head row lock. The request supplies the exact Scope
    -- before either lock; taking the command lock first would deadlock a future
    -- stream transaction that already owns the Scope while calling this writer.
    PERFORM pg_advisory_xact_lock(
        hashtextextended(
            request_row.tenant_id::text || ':'
                || request_row.site_id::text || ':'
                || request_row.robot_id::text || ':'
                || request_row.robot_boot_id::text,
            0
        )
    );

    PERFORM pg_advisory_xact_lock(
        hashtextextended(p_control_request_id::text, 28)
    );

    PERFORM 1
    FROM engram.hub_sync_heads AS head
    WHERE head.tenant_id = request_row.tenant_id
      AND head.site_id = request_row.site_id
      AND head.robot_id = request_row.robot_id
      AND head.robot_boot_id = request_row.robot_boot_id
      AND head.purpose_scope = request_row.purpose_scope
      AND head.active_session_id = p_session_id
      AND head.active_session_epoch = p_session_epoch
    FOR UPDATE;

    IF NOT FOUND THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::bytea,
            NULL::text,
            NULL::timestamptz,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            NULL::text;
        RETURN;
    END IF;

    IF NOT EXISTS (
           SELECT 1
           FROM engram.hub_sync_sessions AS session
           WHERE session.tenant_id = request_row.tenant_id
             AND session.site_id = request_row.site_id
             AND session.robot_id = request_row.robot_id
             AND session.robot_boot_id = request_row.robot_boot_id
             AND session.session_id = p_session_id
             AND session.session_epoch = p_session_epoch
             AND session.purpose_scope = request_row.purpose_scope
             AND session.selected_protocol_version = p_selected_protocol_version
       ) THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::bytea,
            NULL::text,
            NULL::timestamptz,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            NULL::text;
        RETURN;
    END IF;

    SELECT outcome.*
    INTO existing_outcome
    FROM engram.sync_control_outcomes AS outcome
    WHERE outcome.tenant_id = request_row.tenant_id
      AND outcome.site_id = request_row.site_id
      AND outcome.robot_id = request_row.robot_id
      AND outcome.robot_boot_id = request_row.robot_boot_id
      AND outcome.control_request_id = request_row.control_request_id
      AND outcome.purpose = request_row.purpose
      AND outcome.status <> 'CONFLICT'
    ORDER BY outcome.observed_at DESC, outcome.outcome_id DESC
    LIMIT 1;

    IF FOUND THEN
        SELECT pg_xact_status(outcome.xmin::text::xid8)
        INTO existing_outcome_commit_status
        FROM engram.sync_control_outcomes AS outcome
        WHERE outcome.outcome_id = existing_outcome.outcome_id;
    END IF;

    IF FOUND
       AND existing_outcome.status = 'DISPATCHED'
       AND existing_outcome.session_id = p_session_id
       AND existing_outcome.session_epoch = p_session_epoch
       AND existing_outcome_commit_status = 'committed'
    THEN
        RETURN QUERY SELECT
            'EXACT_REPLAY'::text,
            existing_outcome.outcome_id,
            request_row.control_request_id,
            existing_outcome.status,
            request_row.trace_id,
            request_row.reason,
            request_row.expires_at,
            existing_outcome.session_id,
            existing_outcome.session_epoch,
            existing_outcome.directive_id,
            existing_outcome.directive_revision,
            p_selected_protocol_version;
        RETURN;
    ELSIF FOUND
          AND existing_outcome.status = 'DISPATCHED'
          AND existing_outcome.session_id = p_session_id
          AND existing_outcome.session_epoch = p_session_epoch
    THEN
        -- The first call has written only an uncommitted candidate. Returning
        -- no delivery fields makes a later committed exact replay the sole
        -- source of wire authority.
        RETURN QUERY SELECT
            'PENDING_COMMIT'::text,
            NULL::uuid,
            request_row.control_request_id,
            'DISPATCHED'::text,
            NULL::bytea,
            NULL::text,
            NULL::timestamptz,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            NULL::text;
        RETURN;
    ELSIF FOUND THEN
        -- A terminal result or a dispatch from an earlier session is history,
        -- not permission to emit old session-bound bytes on this stream.
        RETURN QUERY SELECT
            'ALREADY_RECORDED'::text,
            existing_outcome.outcome_id,
            request_row.control_request_id,
            existing_outcome.status,
            request_row.trace_id,
            request_row.reason,
            request_row.expires_at,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            p_selected_protocol_version;
        RETURN;
    END IF;

    observed_at_value := date_trunc('milliseconds', clock_timestamp());
    generated_outcome_id := uuidv7();

    IF observed_at_value >= request_row.expires_at THEN
        INSERT INTO engram.sync_control_outcomes (
            outcome_id,
            tenant_id,
            site_id,
            robot_id,
            robot_boot_id,
            control_request_id,
            trace_id,
            status,
            observed_at,
            purpose,
            purpose_scope
        ) VALUES (
            generated_outcome_id,
            request_row.tenant_id,
            request_row.site_id,
            request_row.robot_id,
            request_row.robot_boot_id,
            request_row.control_request_id,
            request_row.trace_id,
            'EXPIRED',
            observed_at_value,
            request_row.purpose,
            request_row.purpose_scope
        );

        RETURN QUERY SELECT
            'CREATED'::text,
            generated_outcome_id,
            request_row.control_request_id,
            'EXPIRED'::text,
            request_row.trace_id,
            request_row.reason,
            request_row.expires_at,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            p_selected_protocol_version;
        RETURN;
    END IF;

    IF EXISTS (
           SELECT 1
           FROM engram.sync_control_outcomes AS outcome
           WHERE outcome.tenant_id = request_row.tenant_id
             AND outcome.site_id = request_row.site_id
             AND outcome.robot_id = request_row.robot_id
             AND outcome.robot_boot_id = request_row.robot_boot_id
             AND outcome.session_id = p_session_id
             AND outcome.session_epoch = p_session_epoch
             AND outcome.status = 'DISPATCHED'
       ) THEN
        -- This Draft controller supports one revision only. Leave the current
        -- request pending for a later session instead of reusing revision 1.
        RETURN QUERY SELECT
            'SESSION_LIMIT'::text,
            NULL::uuid,
            request_row.control_request_id,
            NULL::text,
            NULL::bytea,
            NULL::text,
            NULL::timestamptz,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            NULL::text;
        RETURN;
    END IF;

    generated_directive_id := uuidv7();
    INSERT INTO engram.sync_control_outcomes (
        outcome_id,
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        control_request_id,
        trace_id,
        status,
        observed_at,
        session_id,
        session_epoch,
        directive_id,
        directive_revision,
        purpose,
        purpose_scope
    ) VALUES (
        generated_outcome_id,
        request_row.tenant_id,
        request_row.site_id,
        request_row.robot_id,
        request_row.robot_boot_id,
        request_row.control_request_id,
        request_row.trace_id,
        'DISPATCHED',
        observed_at_value,
        p_session_id,
        p_session_epoch,
        generated_directive_id,
        1,
        request_row.purpose,
        request_row.purpose_scope
    );

    RETURN QUERY SELECT
        'CREATED'::text,
        generated_outcome_id,
        request_row.control_request_id,
        'DISPATCHED'::text,
        NULL::bytea,
        NULL::text,
        NULL::timestamptz,
        NULL::uuid,
        NULL::numeric,
        NULL::uuid,
        NULL::numeric,
        NULL::text;
END
$$;


ALTER FUNCTION engram.dispatch_sync_pause(p_control_request_id uuid, p_session_id uuid, p_session_epoch numeric, p_selected_protocol_version text) OWNER TO engram_owner;

--
-- Name: emp_time_interval(tstzrange); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.emp_time_interval(value tstzrange) RETURNS boolean
    LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
    SET search_path TO 'pg_catalog'
    RETURN ((NOT isempty(value)) AND (lower(value) IS NOT NULL) AND isfinite(lower(value)) AND lower_inc(value) AND ((upper(value) IS NULL) OR (isfinite(upper(value)) AND (NOT upper_inc(value)))));


ALTER FUNCTION engram.emp_time_interval(value tstzrange) OWNER TO engram_owner;

--
-- Name: enqueue_belief_projection_outbox(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.enqueue_belief_projection_outbox() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    enqueued_clock timestamptz;
    enqueued_epoch numeric;
BEGIN
    IF NEW.belief_contract_version = 1 THEN
        enqueued_clock := clock_timestamp();
        enqueued_epoch := extract(epoch FROM enqueued_clock);
        INSERT INTO engram.belief_projection_outbox (
            tenant_id,
            site_id,
            belief_id,
            belief_history_id,
            projection_revision,
            projection_output_sha256,
            enqueued_at,
            enqueued_at_seconds,
            enqueued_at_nanos,
            purpose_scope
        ) VALUES (
            NEW.tenant_id,
            NEW.site_id,
            NEW.belief_id,
            NEW.belief_history_id,
            NEW.projection_revision,
            NEW.projection_output_sha256,
            enqueued_clock,
            floor(enqueued_epoch)::bigint,
            ((enqueued_epoch - floor(enqueued_epoch)) * 1000000000)::integer,
            NEW.purpose_scope
        );
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.enqueue_belief_projection_outbox() OWNER TO engram_owner;

--
-- Name: enqueue_event_projection_outbox(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.enqueue_event_projection_outbox() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    INSERT INTO engram.event_projection_outbox (
        tenant_id,
        site_id,
        event_id,
        purpose_scope
    ) VALUES (
        NEW.tenant_id,
        NEW.site_id,
        NEW.event_id,
        NEW.purpose_scope
    );
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.enqueue_event_projection_outbox() OWNER TO engram_owner;

--
-- Name: guard_claim_edge_v1_parents(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_claim_edge_v1_parents() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    IF NEW.claim_edge_contract_version <> 1
        OR engram.current_tenant_id() IS NULL
        OR engram.current_site_id() IS NULL
        OR engram.current_actor_id() IS NULL
        OR engram.current_purpose() IS NULL
        OR NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR NEW.proposed_by_actor_id IS DISTINCT FROM engram.current_actor_id()
        OR NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]::text[]
    THEN
        RAISE EXCEPTION 'claim edge parent invariant violation'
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
        FROM engram.claims AS source_claim
        WHERE source_claim.tenant_id = NEW.tenant_id
          AND source_claim.site_id = NEW.site_id
          AND source_claim.claim_id = NEW.from_claim_id
          AND source_claim.claim_contract_version = 1
          AND (
              '*' = ANY (source_claim.purpose_scope)
              OR NEW.purpose_scope <@ source_claim.purpose_scope
          )
    ) OR (
        NEW.to_claim_id IS NOT NULL
        AND NOT EXISTS (
            SELECT 1
            FROM engram.claims AS target_claim
            WHERE target_claim.tenant_id = NEW.tenant_id
              AND target_claim.site_id = NEW.site_id
              AND target_claim.claim_id = NEW.to_claim_id
              AND target_claim.claim_contract_version = 1
              AND (
                  '*' = ANY (target_claim.purpose_scope)
                  OR NEW.purpose_scope <@ target_claim.purpose_scope
              )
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
        FROM engram.event_admission_records AS source_admission
        WHERE source_admission.tenant_id = NEW.tenant_id
          AND source_admission.site_id = NEW.site_id
          AND source_admission.event_id = NEW.source_event_id
          AND (
              '*' = ANY (source_admission.purpose_scope)
              OR NEW.purpose_scope <@ source_admission.purpose_scope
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
    ) OR (
        NEW.target_event_id IS NOT NULL
        AND (
            NOT EXISTS (
                SELECT 1
                FROM engram.events AS evidence_event
                WHERE evidence_event.tenant_id = NEW.tenant_id
                  AND evidence_event.site_id = NEW.site_id
                  AND evidence_event.event_id = NEW.target_event_id
                  AND (
                      '*' = ANY (evidence_event.purpose_scope)
                      OR NEW.purpose_scope <@ evidence_event.purpose_scope
                  )
            ) OR NOT EXISTS (
                SELECT 1
                FROM engram.event_admission_records AS evidence_admission
                WHERE evidence_admission.tenant_id = NEW.tenant_id
                  AND evidence_admission.site_id = NEW.site_id
                  AND evidence_admission.event_id = NEW.target_event_id
                  AND (
                      '*' = ANY (evidence_admission.purpose_scope)
                      OR NEW.purpose_scope <@ evidence_admission.purpose_scope
                  )
            ) OR NOT EXISTS (
                SELECT 1
                FROM engram.event_mcap_evidence_references AS evidence_reference
                WHERE evidence_reference.tenant_id = NEW.tenant_id
                  AND evidence_reference.site_id = NEW.site_id
                  AND evidence_reference.event_id = NEW.target_event_id
                  AND evidence_reference.reference_ordinal
                      = NEW.target_evidence_reference_ordinal
                  AND (
                      '*' = ANY (evidence_reference.purpose_scope)
                      OR NEW.purpose_scope <@ evidence_reference.purpose_scope
                  )
            )
        )
    ) THEN
        RAISE EXCEPTION 'claim edge parent invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_claim_edge_v1_parents() OWNER TO engram_owner;

--
-- Name: guard_claim_entity_references(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_claim_entity_references() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    entity_status text;
    entity_purpose_scope text[];
    claim_purpose_scope text[] := NEW.purpose_scope;
BEGIN
    -- Lock the unique endpoint rows in UUID order before reading their current
    -- projection states. FOR SHARE safely collapses subject == object and
    -- conflicts with both Hub and direct-role projection updates.
    PERFORM 1
    FROM engram.entities AS endpoint
    WHERE endpoint.tenant_id = NEW.tenant_id
      AND endpoint.site_id = NEW.site_id
      AND (
          endpoint.entity_id = NEW.subject_entity_id
          OR endpoint.entity_id = NEW.object_entity_id
      )
    ORDER BY endpoint.entity_id
    FOR SHARE;

    -- Recheck each status and scope after the endpoint locks are held.
    SELECT entity.status::text, entity.purpose_scope
    INTO entity_status, entity_purpose_scope
    FROM engram.entities AS entity
    WHERE entity.tenant_id = NEW.tenant_id
      AND entity.site_id = NEW.site_id
      AND entity.entity_id = NEW.subject_entity_id;
    IF entity_status IS NULL
        OR entity_status = 'MERGED'
        OR NOT (
            '*' = ANY (entity_purpose_scope)
            OR claim_purpose_scope <@ entity_purpose_scope
        )
    THEN
        RAISE EXCEPTION 'claim entity invariant violation'
            USING ERRCODE = '23514';
    END IF;
    IF NEW.object_entity_id IS NOT NULL THEN
        entity_status := NULL;
        entity_purpose_scope := NULL;
        SELECT entity.status::text, entity.purpose_scope
        INTO entity_status, entity_purpose_scope
        FROM engram.entities AS entity
        WHERE entity.tenant_id = NEW.tenant_id
          AND entity.site_id = NEW.site_id
          AND entity.entity_id = NEW.object_entity_id;
        IF entity_status IS NULL
            OR entity_status = 'MERGED'
            OR NOT (
                '*' = ANY (entity_purpose_scope)
                OR claim_purpose_scope <@ entity_purpose_scope
            )
        THEN
            RAISE EXCEPTION 'claim entity invariant violation'
                USING ERRCODE = '23514';
        END IF;
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_claim_entity_references() OWNER TO engram_owner;

--
-- Name: guard_claim_parent_references(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_claim_parent_references() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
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
$$;


ALTER FUNCTION engram.guard_claim_parent_references() OWNER TO engram_owner;

--
-- Name: guard_current_consent_append(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_current_consent_append() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'engram'
    AS $$
DECLARE
    previous engram.homewalk_consent_heads%ROWTYPE;
    profile bytea;
BEGIN
    PERFORM engram.lock_current_consent(NEW.tenant_id,NEW.site_id,NEW.native_session_id,NEW.enrollment_id);
    NEW.recorded_at := clock_timestamp();
    IF TG_TABLE_NAME='homewalk_consent_heads' THEN
        SELECT * INTO previous FROM engram.homewalk_consent_heads
            WHERE enrollment_id=NEW.enrollment_id ORDER BY revision DESC LIMIT 1;
        IF NEW.revision<>coalesce(previous.revision,0)+1
            OR NEW.prior_head_sha256<>coalesce(previous.head_sha256,decode(repeat('00',32),'hex'))
            OR previous.state='SUSPENDED' THEN
            RAISE EXCEPTION 'consent head conflict' USING ERRCODE='23514';
        END IF;
        SELECT profile_sha256 INTO STRICT profile FROM engram.homewalk_consent_enrollments WHERE enrollment_id=NEW.enrollment_id;
        IF NEW.head_sha256<>public.digest(
            decode('454e4752414d0043555252454e545f434f4e53454e545f4845414400563100','hex')
            ||profile||uuid_send(NEW.enrollment_id)||int8send(NEW.revision)||NEW.prior_head_sha256
            ||int8send(octet_length(NEW.command_wire)::bigint)||NEW.command_wire||NEW.signature,'sha256') THEN
            RAISE EXCEPTION 'consent head digest mismatch' USING ERRCODE='23514';
        END IF;
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_current_consent_append() OWNER TO engram_owner;

--
-- Name: guard_entity_alias_insert(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_entity_alias_insert() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    entity_purpose_scope text[];
    event_purpose_scope text[];
BEGIN
    SELECT entity.purpose_scope
    INTO entity_purpose_scope
    FROM engram.entities AS entity
    WHERE entity.tenant_id = NEW.tenant_id
      AND entity.site_id = NEW.site_id
      AND entity.entity_id = NEW.entity_id;
    SELECT event.purpose_scope
    INTO event_purpose_scope
    FROM engram.events AS event
    WHERE event.tenant_id = NEW.tenant_id
      AND event.site_id = NEW.site_id
      AND event.event_id = NEW.source_event_id;
    IF NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR engram.current_purpose() IS NULL
        OR NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]
        OR entity_purpose_scope IS NULL
        OR event_purpose_scope IS NULL
        OR NOT (
            '*' = ANY (entity_purpose_scope)
            OR NEW.purpose_scope <@ entity_purpose_scope
        )
        OR NOT (
            '*' = ANY (event_purpose_scope)
            OR NEW.purpose_scope <@ event_purpose_scope
        )
    THEN
        RAISE EXCEPTION 'entity alias invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_entity_alias_insert() OWNER TO engram_owner;

--
-- Name: guard_entity_insert(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_entity_insert() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    site_purpose_scope text[];
BEGIN
    SELECT site.purpose_scope
    INTO site_purpose_scope
    FROM engram.sites AS site
    WHERE site.tenant_id = NEW.tenant_id
      AND site.site_id = NEW.site_id;
    IF NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR engram.current_purpose() IS NULL
        OR NEW.status NOT IN ('ACTIVE', 'UNRESOLVED')
        OR NEW.merge_target_entity_id IS NOT NULL
        OR NEW.retired_at IS NOT NULL
        OR NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]
        OR site_purpose_scope IS NULL
        OR NOT (
            '*' = ANY (site_purpose_scope)
            OR NEW.purpose_scope <@ site_purpose_scope
        )
    THEN
        RAISE EXCEPTION 'entity insert invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_entity_insert() OWNER TO engram_owner;

--
-- Name: guard_entity_merge_member_append(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_entity_merge_member_append() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    expected_member_count integer;
    existing_member_count bigint;
    parent_purpose_scope text[];
BEGIN
    PERFORM pg_catalog.pg_advisory_xact_lock(
        pg_catalog.hashtextextended(
            'entity-merge|'
                || NEW.tenant_id::text || '|'
                || NEW.site_id::text || '|'
                || NEW.merge_id::text,
            0
        )
    );
    SELECT CASE TG_TABLE_NAME
        WHEN 'entity_merge_sources' THEN merge.expected_source_count
        WHEN 'entity_merge_evidence_segments'
            THEN merge.expected_evidence_segment_count
        ELSE merge.expected_affected_claim_count
    END,
    merge.purpose_scope
    INTO expected_member_count, parent_purpose_scope
    FROM engram.entity_merges AS merge
    WHERE merge.tenant_id = NEW.tenant_id
      AND merge.site_id = NEW.site_id
      AND merge.merge_id = NEW.merge_id
      AND engram.context_matches(
          merge.tenant_id,
          merge.site_id,
          merge.purpose_scope
      );
    IF TG_TABLE_NAME = 'entity_merge_sources' THEN
        SELECT count(*) INTO existing_member_count
        FROM engram.entity_merge_sources AS source
        WHERE source.tenant_id = NEW.tenant_id
          AND source.site_id = NEW.site_id
          AND source.merge_id = NEW.merge_id;
    ELSIF TG_TABLE_NAME = 'entity_merge_evidence_segments' THEN
        SELECT count(*) INTO existing_member_count
        FROM engram.entity_merge_evidence_segments AS evidence
        WHERE evidence.tenant_id = NEW.tenant_id
          AND evidence.site_id = NEW.site_id
          AND evidence.merge_id = NEW.merge_id;
    ELSE
        SELECT count(*) INTO existing_member_count
        FROM engram.entity_merge_affected_claims AS claim
        WHERE claim.tenant_id = NEW.tenant_id
          AND claim.site_id = NEW.site_id
          AND claim.merge_id = NEW.merge_id;
    END IF;
    IF NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR engram.current_purpose() IS NULL
        OR NOT (
            '*' = ANY (parent_purpose_scope)
            OR engram.current_purpose() = ANY (parent_purpose_scope)
        )
        OR NEW.purpose_scope IS DISTINCT FROM parent_purpose_scope
        OR expected_member_count IS NULL
        OR existing_member_count >= expected_member_count
    THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_entity_merge_member_append() OWNER TO engram_owner;

--
-- Name: guard_entity_projection_transition_v2(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_entity_projection_transition_v2() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    matching_history_count bigint;
BEGIN
    IF NEW.status IS NOT DISTINCT FROM OLD.status
        AND NEW.merge_target_entity_id IS NOT DISTINCT FROM OLD.merge_target_entity_id
        AND NEW.current_merge_id IS NOT DISTINCT FROM OLD.current_merge_id
    THEN
        RETURN NEW;
    END IF;
    IF OLD.status = 'MERGED'
        AND OLD.merge_target_entity_id IS NULL
        AND OLD.current_merge_id IS NULL
    THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    IF OLD.status = 'UNRESOLVED'
        AND NEW.status = 'ACTIVE'
        AND OLD.merge_target_entity_id IS NULL
        AND NEW.merge_target_entity_id IS NULL
        AND OLD.current_merge_id IS NULL
        AND NEW.current_merge_id IS NULL
    THEN
        SELECT count(*)
        INTO matching_history_count
        FROM engram.identity_resolution_outcomes AS outcome
        JOIN engram.identity_hypotheses AS hypothesis
          ON hypothesis.tenant_id = outcome.tenant_id
         AND hypothesis.site_id = outcome.site_id
         AND hypothesis.hypothesis_id = outcome.hypothesis_id
        WHERE outcome.tenant_id = NEW.tenant_id
          AND outcome.site_id = NEW.site_id
          AND outcome.outcome = 'CONFIRM_NEW_ENTITY'
          AND hypothesis.observed_entity_id = NEW.entity_id
          AND outcome.purpose_scope = NEW.purpose_scope;
    ELSIF NEW.status = 'MERGED'
        AND OLD.status = 'UNRESOLVED'
        AND OLD.merge_target_entity_id IS NULL
        AND NEW.merge_target_entity_id IS NOT NULL
        AND OLD.current_merge_id IS NULL
        AND NEW.current_merge_id IS NOT NULL
    THEN
        SELECT count(*)
        INTO matching_history_count
        FROM engram.entity_merges AS merge
        JOIN engram.entity_merge_sources AS source
          ON source.tenant_id = merge.tenant_id
         AND source.site_id = merge.site_id
         AND source.merge_id = merge.merge_id
        LEFT JOIN engram.identity_resolution_outcomes AS outcome
          ON outcome.tenant_id = merge.tenant_id
         AND outcome.site_id = merge.site_id
         AND outcome.resolution_id = merge.resolution_id
        WHERE merge.tenant_id = NEW.tenant_id
          AND merge.site_id = NEW.site_id
          AND merge.merge_id = NEW.current_merge_id
          AND merge.target_entity_id = NEW.merge_target_entity_id
          AND merge.purpose_scope = NEW.purpose_scope
          AND source.source_entity_id = NEW.entity_id
          AND source.prior_status = OLD.status
          AND source.purpose_scope = NEW.purpose_scope
          AND (
              merge.decision_basis = 'AUTOMATIC'
              OR (
                  merge.decision_basis = 'HUMAN'
                  AND outcome.outcome = 'MERGE_EXISTING_ENTITY'
                  AND outcome.resolution_event_id = merge.source_event_id
              )
          )
          AND NOT EXISTS (
              SELECT 1
              FROM engram.entity_splits AS split
              WHERE split.tenant_id = merge.tenant_id
                AND split.site_id = merge.site_id
                AND split.compensates_merge_id = merge.merge_id
          );
    ELSIF OLD.status = 'MERGED'
        AND OLD.merge_target_entity_id IS NOT NULL
        AND OLD.current_merge_id IS NOT NULL
        AND NEW.status = 'UNRESOLVED'
        AND NEW.merge_target_entity_id IS NULL
        AND NEW.current_merge_id IS NULL
    THEN
        SELECT count(*)
        INTO matching_history_count
        FROM engram.entity_splits AS split
        JOIN engram.entity_merges AS merge
          ON merge.tenant_id = split.tenant_id
         AND merge.site_id = split.site_id
         AND merge.merge_id = split.compensates_merge_id
        JOIN engram.entity_merge_sources AS source
          ON source.tenant_id = merge.tenant_id
         AND source.site_id = merge.site_id
         AND source.merge_id = merge.merge_id
        JOIN engram.entity_split_targets AS target
          ON target.tenant_id = split.tenant_id
         AND target.site_id = split.site_id
         AND target.split_id = split.split_id
        WHERE split.tenant_id = NEW.tenant_id
          AND split.site_id = NEW.site_id
          AND split.compensates_merge_id = OLD.current_merge_id
          AND split.source_entity_id = OLD.merge_target_entity_id
          AND split.purpose_scope = NEW.purpose_scope
          AND source.source_entity_id = NEW.entity_id
          AND source.prior_status = NEW.status
          AND target.target_entity_id = NEW.entity_id;
    ELSE
        matching_history_count := 0;
    END IF;
    IF matching_history_count <> 1 THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_entity_projection_transition_v2() OWNER TO engram_owner;

--
-- Name: guard_entity_registry_header_insert(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_entity_registry_header_insert() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    entity_status text;
    entity_merge_target_id uuid;
    entity_purpose_scope text[];
    event_purpose_scope text[];
    actor_purpose_scope text[];
    parent_purpose_scope text[];
BEGIN
    IF NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR engram.current_purpose() IS NULL
        OR NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]
    THEN
        RAISE EXCEPTION 'entity registry header scope violation'
            USING ERRCODE = '23514';
    END IF;
    IF TG_TABLE_NAME = 'identity_hypotheses' THEN
        SELECT entity.status::text, entity.merge_target_entity_id, entity.purpose_scope
        INTO entity_status, entity_merge_target_id, entity_purpose_scope
        FROM engram.entities AS entity
        WHERE entity.tenant_id = NEW.tenant_id
          AND entity.site_id = NEW.site_id
          AND entity.entity_id = NEW.observed_entity_id;
        SELECT event.purpose_scope
        INTO event_purpose_scope
        FROM engram.events AS event
        WHERE event.tenant_id = NEW.tenant_id
          AND event.site_id = NEW.site_id
          AND event.event_id = NEW.observation_event_id;
        SELECT actor.purpose_scope
        INTO actor_purpose_scope
        FROM engram.actors AS actor
        WHERE actor.tenant_id = NEW.tenant_id
          AND actor.site_id = NEW.site_id
          AND actor.actor_id = NEW.proposed_by_actor_id;
        IF entity_status IS DISTINCT FROM 'UNRESOLVED'
            OR entity_merge_target_id IS NOT NULL
            OR NEW.purpose_scope IS DISTINCT FROM entity_purpose_scope
            OR NEW.proposed_by_actor_id IS DISTINCT FROM engram.current_actor_id()
            OR event_purpose_scope IS NULL
            OR actor_purpose_scope IS NULL
            OR NOT (
                '*' = ANY (event_purpose_scope)
                OR NEW.purpose_scope <@ event_purpose_scope
            )
            OR NOT (
                '*' = ANY (actor_purpose_scope)
                OR NEW.purpose_scope <@ actor_purpose_scope
            )
        THEN
            RAISE EXCEPTION 'entity registry invariant violation'
                USING ERRCODE = '23514';
        END IF;
    ELSIF TG_TABLE_NAME = 'entity_merges' THEN
        SELECT hypothesis.purpose_scope
        INTO parent_purpose_scope
        FROM engram.identity_hypotheses AS hypothesis
        WHERE hypothesis.tenant_id = NEW.tenant_id
          AND hypothesis.site_id = NEW.site_id
          AND hypothesis.hypothesis_id = NEW.source_hypothesis_id;
        SELECT entity.status::text, entity.merge_target_entity_id, entity.purpose_scope
        INTO entity_status, entity_merge_target_id, entity_purpose_scope
        FROM engram.entities AS entity
        WHERE entity.tenant_id = NEW.tenant_id
          AND entity.site_id = NEW.site_id
          AND entity.entity_id = NEW.target_entity_id;
        SELECT event.purpose_scope
        INTO event_purpose_scope
        FROM engram.events AS event
        WHERE event.tenant_id = NEW.tenant_id
          AND event.site_id = NEW.site_id
          AND event.event_id = NEW.source_event_id;
        SELECT actor.purpose_scope
        INTO actor_purpose_scope
        FROM engram.actors AS actor
        WHERE actor.tenant_id = NEW.tenant_id
          AND actor.site_id = NEW.site_id
          AND actor.actor_id = NEW.actor_id;
        IF NEW.purpose_scope IS DISTINCT FROM parent_purpose_scope
            OR entity_status IS DISTINCT FROM 'ACTIVE'
            OR entity_merge_target_id IS NOT NULL
            OR NOT (
                '*' = ANY (entity_purpose_scope)
                OR NEW.purpose_scope <@ entity_purpose_scope
            )
            OR NEW.actor_id IS DISTINCT FROM engram.current_actor_id()
            OR event_purpose_scope IS NULL
            OR actor_purpose_scope IS NULL
            OR NOT (
                '*' = ANY (event_purpose_scope)
                OR NEW.purpose_scope <@ event_purpose_scope
            )
            OR NOT (
                '*' = ANY (actor_purpose_scope)
                OR NEW.purpose_scope <@ actor_purpose_scope
            )
        THEN
            RAISE EXCEPTION 'entity registry invariant violation'
                USING ERRCODE = '23514';
        END IF;
    ELSIF TG_TABLE_NAME = 'entity_splits' THEN
        SELECT merge.purpose_scope
        INTO parent_purpose_scope
        FROM engram.entity_merges AS merge
        WHERE merge.tenant_id = NEW.tenant_id
          AND merge.site_id = NEW.site_id
          AND merge.merge_id = NEW.compensates_merge_id
          AND merge.target_entity_id = NEW.source_entity_id;
        SELECT entity.status::text, entity.merge_target_entity_id, entity.purpose_scope
        INTO entity_status, entity_merge_target_id, entity_purpose_scope
        FROM engram.entities AS entity
        WHERE entity.tenant_id = NEW.tenant_id
          AND entity.site_id = NEW.site_id
          AND entity.entity_id = NEW.source_entity_id;
        SELECT event.purpose_scope
        INTO event_purpose_scope
        FROM engram.events AS event
        WHERE event.tenant_id = NEW.tenant_id
          AND event.site_id = NEW.site_id
          AND event.event_id = NEW.source_event_id;
        SELECT actor.purpose_scope
        INTO actor_purpose_scope
        FROM engram.actors AS actor
        WHERE actor.tenant_id = NEW.tenant_id
          AND actor.site_id = NEW.site_id
          AND actor.actor_id = NEW.actor_id;
        IF NEW.purpose_scope IS DISTINCT FROM parent_purpose_scope
            OR entity_status IS DISTINCT FROM 'ACTIVE'
            OR entity_merge_target_id IS NOT NULL
            OR NOT (
                '*' = ANY (entity_purpose_scope)
                OR NEW.purpose_scope <@ entity_purpose_scope
            )
            OR NEW.actor_id IS DISTINCT FROM engram.current_actor_id()
            OR event_purpose_scope IS NULL
            OR actor_purpose_scope IS NULL
            OR NOT (
                '*' = ANY (event_purpose_scope)
                OR NEW.purpose_scope <@ event_purpose_scope
            )
            OR NOT (
                '*' = ANY (actor_purpose_scope)
                OR NEW.purpose_scope <@ actor_purpose_scope
            )
        THEN
            RAISE EXCEPTION 'entity registry invariant violation'
                USING ERRCODE = '23514';
        END IF;
    ELSE
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_entity_registry_header_insert() OWNER TO engram_owner;

--
-- Name: guard_entity_registry_reference_insert(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_entity_registry_reference_insert() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    parent_observed_entity_id uuid;
    entity_status text;
    entity_purpose_scope text[];
    reference_purpose_scope text[];
BEGIN
    IF TG_TABLE_NAME = 'identity_hypothesis_candidates' THEN
        SELECT hypothesis.observed_entity_id
        INTO parent_observed_entity_id
        FROM engram.identity_hypotheses AS hypothesis
        WHERE hypothesis.tenant_id = NEW.tenant_id
          AND hypothesis.site_id = NEW.site_id
          AND hypothesis.hypothesis_id = NEW.hypothesis_id;
        IF NEW.candidate_entity_id IS NOT NULL THEN
            SELECT entity.status::text, entity.purpose_scope
            INTO entity_status, entity_purpose_scope
            FROM engram.entities AS entity
            WHERE entity.tenant_id = NEW.tenant_id
              AND entity.site_id = NEW.site_id
              AND entity.entity_id = NEW.candidate_entity_id;
            IF NEW.candidate_entity_id = parent_observed_entity_id
                OR entity_status IS NULL
                OR NOT (
                    '*' = ANY (entity_purpose_scope)
                    OR NEW.purpose_scope <@ entity_purpose_scope
                )
            THEN
                RAISE EXCEPTION 'entity registry invariant violation'
                    USING ERRCODE = '23514';
            END IF;
        END IF;
    ELSIF TG_TABLE_NAME IN (
        'identity_hypothesis_evidence_segments',
        'entity_merge_evidence_segments',
        'entity_split_evidence_segments'
    ) THEN
        SELECT evidence.purpose_scope
        INTO reference_purpose_scope
        FROM engram.evidence_segments AS evidence
        WHERE evidence.tenant_id = NEW.tenant_id
          AND evidence.site_id = NEW.site_id
          AND evidence.evidence_segment_id = NEW.evidence_segment_id;
        IF reference_purpose_scope IS NULL
            OR NOT (
                '*' = ANY (reference_purpose_scope)
                OR NEW.purpose_scope <@ reference_purpose_scope
            )
        THEN
            RAISE EXCEPTION 'entity registry invariant violation'
                USING ERRCODE = '23514';
        END IF;
    ELSIF TG_TABLE_NAME IN ('entity_merge_sources', 'entity_split_targets') THEN
        SELECT entity.status::text, entity.purpose_scope
        INTO entity_status, entity_purpose_scope
        FROM engram.entities AS entity
        WHERE entity.tenant_id = NEW.tenant_id
          AND entity.site_id = NEW.site_id
          AND entity.entity_id = CASE
              WHEN TG_TABLE_NAME = 'entity_merge_sources'
                  THEN NEW.source_entity_id
              ELSE NEW.target_entity_id
          END;
        IF entity_status IS NULL
            OR NEW.purpose_scope IS DISTINCT FROM entity_purpose_scope
        THEN
            RAISE EXCEPTION 'entity registry invariant violation'
                USING ERRCODE = '23514';
        END IF;
    ELSIF TG_TABLE_NAME IN (
        'entity_merge_affected_claims',
        'entity_split_affected_claims'
    ) THEN
        SELECT claim.purpose_scope
        INTO reference_purpose_scope
        FROM engram.claims AS claim
        WHERE claim.tenant_id = NEW.tenant_id
          AND claim.site_id = NEW.site_id
          AND claim.claim_id = NEW.claim_id;
        IF reference_purpose_scope IS NULL
            OR NOT (
                '*' = ANY (reference_purpose_scope)
                OR NEW.purpose_scope <@ reference_purpose_scope
            )
        THEN
            RAISE EXCEPTION 'entity registry invariant violation'
                USING ERRCODE = '23514';
        END IF;
    ELSE
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_entity_registry_reference_insert() OWNER TO engram_owner;

--
-- Name: guard_entity_split_member_append(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_entity_split_member_append() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    expected_member_count integer;
    existing_member_count bigint;
    parent_purpose_scope text[];
BEGIN
    PERFORM pg_catalog.pg_advisory_xact_lock(
        pg_catalog.hashtextextended(
            'entity-split|'
                || NEW.tenant_id::text || '|'
                || NEW.site_id::text || '|'
                || NEW.split_id::text,
            0
        )
    );
    SELECT CASE TG_TABLE_NAME
        WHEN 'entity_split_targets' THEN split.expected_target_count
        WHEN 'entity_split_evidence_segments'
            THEN split.expected_evidence_segment_count
        ELSE split.expected_affected_claim_count
    END,
    split.purpose_scope
    INTO expected_member_count, parent_purpose_scope
    FROM engram.entity_splits AS split
    WHERE split.tenant_id = NEW.tenant_id
      AND split.site_id = NEW.site_id
      AND split.split_id = NEW.split_id
      AND engram.context_matches(
          split.tenant_id,
          split.site_id,
          split.purpose_scope
      );
    IF TG_TABLE_NAME = 'entity_split_targets' THEN
        SELECT count(*) INTO existing_member_count
        FROM engram.entity_split_targets AS target
        WHERE target.tenant_id = NEW.tenant_id
          AND target.site_id = NEW.site_id
          AND target.split_id = NEW.split_id;
    ELSIF TG_TABLE_NAME = 'entity_split_evidence_segments' THEN
        SELECT count(*) INTO existing_member_count
        FROM engram.entity_split_evidence_segments AS evidence
        WHERE evidence.tenant_id = NEW.tenant_id
          AND evidence.site_id = NEW.site_id
          AND evidence.split_id = NEW.split_id;
    ELSE
        SELECT count(*) INTO existing_member_count
        FROM engram.entity_split_affected_claims AS claim
        WHERE claim.tenant_id = NEW.tenant_id
          AND claim.site_id = NEW.site_id
          AND claim.split_id = NEW.split_id;
    END IF;
    IF NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR engram.current_purpose() IS NULL
        OR NOT (
            '*' = ANY (parent_purpose_scope)
            OR engram.current_purpose() = ANY (parent_purpose_scope)
        )
        OR NEW.purpose_scope IS DISTINCT FROM parent_purpose_scope
        OR expected_member_count IS NULL
        OR existing_member_count >= expected_member_count
    THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_entity_split_member_append() OWNER TO engram_owner;

--
-- Name: guard_generic_projection_legacy_history(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_generic_projection_legacy_history() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE effect record; snapshot engram.belief_history%ROWTYPE;
    parent engram.beliefs_current%ROWTYPE; anchor_id uuid; anchors_seen integer := 0;
    relation text; declared jsonb; retained jsonb; declared_count integer := 0;
BEGIN
    IF TG_OP = 'DELETE' THEN effect := OLD; ELSE effect := NEW; END IF;
    PERFORM engram.require_generic_projection_visibility();
    SELECT history.* INTO snapshot FROM engram.belief_history AS history
        WHERE history.tenant_id = effect.tenant_id AND history.site_id = effect.site_id
          AND history.belief_history_id = effect.belief_history_id;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    IF snapshot.belief_contract_version <> 0 THEN RETURN NULL; END IF;
    SELECT current.* INTO parent FROM engram.beliefs_current AS current
        WHERE current.tenant_id = snapshot.tenant_id AND current.site_id = snapshot.site_id
          AND current.belief_id = snapshot.belief_id;
    -- Context-only RLS cannot establish complete ancestry for other purposes.
    -- Do not treat a wildcard/multi-purpose legacy snapshot as a local proof.
    IF NOT FOUND OR parent.belief_contract_version <> 0
        OR snapshot.purpose_scope <> ARRAY[engram.current_purpose()]
        OR parent.purpose_scope <> snapshot.purpose_scope THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    FOR anchor_id IN SELECT claim.claim_id FROM engram.claims AS claim
        WHERE claim.tenant_id = parent.tenant_id AND claim.site_id = parent.site_id
          AND claim.subject_entity_id = parent.subject_entity_id AND claim.predicate = parent.predicate
          AND engram.context_matches(claim.tenant_id,claim.site_id,claim.purpose_scope)
        ORDER BY claim.claim_id LIMIT 257
    LOOP
        anchors_seen := anchors_seen + 1;
        IF anchors_seen > 256 THEN
            RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
        END IF;
        PERFORM engram.require_generic_projection_sources(anchor_id);
    END LOOP;
    -- These are the established Inspector snapshot fields, not a new general
    -- legacy JSON schema. Unknown legacy fields never supply source authority.
    IF snapshot.snapshot ?| ARRAY['supporting_claim_ids','contradicting_claim_ids'] THEN
        IF snapshot.snapshot -> 'subject_entity_id' IS DISTINCT FROM to_jsonb(parent.subject_entity_id) THEN
            RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
        END IF;
        FOREACH relation IN ARRAY ARRAY['SUPPORTS','CONTRADICTS'] LOOP
            declared := snapshot.snapshot -> CASE relation
                WHEN 'SUPPORTS' THEN 'supporting_claim_ids' ELSE 'contradicting_claim_ids' END;
            IF jsonb_typeof(declared) IS DISTINCT FROM 'array' THEN
                RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
            END IF;
            declared_count := declared_count + jsonb_array_length(declared);
            IF declared_count > 256 THEN
                RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
            END IF;
            SELECT coalesce(jsonb_agg(to_jsonb(bounded.claim_id)), '[]'::jsonb) INTO retained FROM (
                SELECT lineage.claim_id FROM engram.belief_history_claims AS lineage
                WHERE lineage.tenant_id = snapshot.tenant_id AND lineage.site_id = snapshot.site_id
                  AND lineage.belief_history_id = snapshot.belief_history_id
                  AND lineage.relationship::text = relation
                ORDER BY lineage.claim_id LIMIT 257
            ) AS bounded;
            IF jsonb_array_length(retained) > 256 OR NOT (declared <@ retained AND retained <@ declared)
                OR jsonb_array_length(declared) <> jsonb_array_length(retained) THEN
                RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
            END IF;
        END LOOP;
    END IF;
    RETURN NULL;
EXCEPTION WHEN SQLSTATE 'P7501' OR SQLSTATE 'P7502' OR SQLSTATE 'P7504' THEN
    RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
END
$$;


ALTER FUNCTION engram.guard_generic_projection_legacy_history() OWNER TO engram_owner;

--
-- Name: guard_generic_projection_sources(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_generic_projection_sources() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE effect record; anchor_id uuid; anchors_seen integer := 0; relation engram.claim_edges%ROWTYPE;
BEGIN
    IF TG_OP = 'DELETE' THEN effect := OLD; ELSE effect := NEW; END IF;
    IF NOT engram.context_matches(effect.tenant_id,effect.site_id,effect.purpose_scope) THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    IF TG_TABLE_NAME IN ('beliefs_current','belief_history') THEN
        -- A v0 history has no normalized key. The mandatory independent invoker
        -- trigger below binds its visible current parent and known JSON lineage.
        -- This owner function never gains SELECT on mutable current Beliefs.
        IF effect.subject_entity_id IS NULL THEN RETURN NULL; END IF;
        FOR anchor_id IN SELECT claim.claim_id FROM engram.claims AS claim
            WHERE claim.tenant_id = effect.tenant_id AND claim.site_id = effect.site_id
              AND claim.claim_contract_version = 1
              AND claim.subject_entity_id = effect.subject_entity_id AND claim.predicate = effect.predicate
              AND ('*' = ANY(effect.purpose_scope) OR claim.purpose_scope <@ effect.purpose_scope)
              AND (effect.belief_contract_version = 0 OR ROW(
                    claim.organization_scope_id,claim.household_scope_id,claim.user_scope_id,
                    claim.robot_scope_id,claim.task_scope_id,claim.purpose_scope,
                    claim.scope_valid_from_seconds,claim.scope_valid_from_nanos,
                    claim.scope_valid_until_seconds,claim.scope_valid_until_nanos,
                    claim.visibility_groups,claim.privacy_class)
                IS NOT DISTINCT FROM ROW(effect.organization_scope_id,effect.household_scope_id,
                    effect.user_scope_id,effect.robot_scope_id,effect.task_scope_id,effect.purpose_scope,
                    effect.scope_valid_from_seconds,effect.scope_valid_from_nanos,
                    effect.scope_valid_until_seconds,effect.scope_valid_until_nanos,
                    effect.visibility_groups,effect.privacy_class))
            ORDER BY claim.claim_id LIMIT 257
        LOOP
            anchors_seen := anchors_seen + 1;
            IF anchors_seen > 256 THEN
                RAISE EXCEPTION 'generic projection origin exceeds bounded input' USING ERRCODE = 'P7504';
            END IF;
            PERFORM engram.require_generic_projection_sources(anchor_id);
        END LOOP;
    ELSIF TG_TABLE_NAME IN ('belief_current_claim_edges','belief_history_claim_edges',
        'belief_history_replay_claim_edges') THEN
        SELECT edge.* INTO relation FROM engram.claim_edges AS edge
        WHERE edge.tenant_id = effect.tenant_id AND edge.site_id = effect.site_id
          AND edge.edge_id = effect.edge_id AND edge.claim_edge_contract_version = 1;
        IF NOT FOUND THEN
            RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
        END IF;
        PERFORM engram.require_generic_projection_event(relation.source_event_id,
            effect.tenant_id,effect.site_id,engram.current_purpose());
        PERFORM engram.require_generic_projection_sources(relation.from_claim_id);
        IF relation.to_claim_id IS NOT NULL THEN
            PERFORM engram.require_generic_projection_sources(relation.to_claim_id);
        ELSE
            PERFORM engram.require_generic_projection_event(relation.target_event_id,
                effect.tenant_id,effect.site_id,engram.current_purpose());
        END IF;
    ELSE
        PERFORM engram.require_generic_projection_sources(effect.claim_id);
    END IF;
    RETURN NULL;
EXCEPTION WHEN SQLSTATE 'P7501' OR SQLSTATE 'P7502' OR SQLSTATE 'P7504' THEN
    RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
END
$$;


ALTER FUNCTION engram.guard_generic_projection_sources() OWNER TO engram_owner;

--
-- Name: guard_hub_sync_head(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_hub_sync_head() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM engram.hub_sync_sessions AS session
        WHERE session.tenant_id = NEW.tenant_id
          AND session.site_id = NEW.site_id
          AND session.robot_id = NEW.robot_id
          AND session.robot_boot_id = NEW.robot_boot_id
          AND session.session_epoch = NEW.active_session_epoch
          AND session.session_id = NEW.active_session_id
    ) THEN
        RAISE EXCEPTION 'Hub sync head requires its exact active session'
            USING ERRCODE = '23503';
    END IF;
    IF NEW.cursor_receipt_id IS NULL OR NOT EXISTS (
        SELECT 1
        FROM engram.hub_sync_checkpoints AS checkpoint
        WHERE checkpoint.tenant_id = NEW.tenant_id
          AND checkpoint.site_id = NEW.site_id
          AND checkpoint.robot_id = NEW.robot_id
          AND checkpoint.robot_boot_id = NEW.robot_boot_id
          AND checkpoint.cursor_token = NEW.current_cursor_token
          AND checkpoint.cursor_receipt_id = NEW.cursor_receipt_id
          AND checkpoint.resolved_through_source_sequence
              IS NOT DISTINCT FROM NEW.resolved_through_source_sequence
    ) THEN
        RAISE EXCEPTION 'Hub sync head requires its exact cursor checkpoint'
            USING ERRCODE = '23503';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_hub_sync_head() OWNER TO engram_owner;

--
-- Name: guard_hub_sync_head_transition(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_hub_sync_head_transition() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    IF NEW.active_session_id IS NOT DISTINCT FROM OLD.active_session_id THEN
        IF NEW.active_session_epoch IS DISTINCT FROM OLD.active_session_epoch THEN
            RAISE EXCEPTION 'Hub sync session epoch cannot change without a new session'
                USING ERRCODE = '23514';
        END IF;
    ELSIF NEW.active_session_epoch IS DISTINCT FROM OLD.active_session_epoch + 1 THEN
        RAISE EXCEPTION 'Hub sync session transition must advance exactly one epoch'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_hub_sync_head_transition() OWNER TO engram_owner;

--
-- Name: guard_hub_sync_runtime_observation_close(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_hub_sync_runtime_observation_close() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    maximum_revision numeric;
    retained_observations bigint;
    retained_bytes bigint;
    session_purpose text;
BEGIN
    PERFORM pg_advisory_xact_lock(
        hashtextextended(
            format(
                '%s:%s:%s:%s',
                NEW.tenant_id,
                NEW.site_id,
                NEW.robot_id,
                NEW.robot_boot_id
            ),
            0
        )
    );
    NEW.recorded_at := clock_timestamp();
    SELECT session.purpose_scope[1]
      INTO session_purpose
      FROM engram.hub_sync_sessions AS session
     WHERE session.tenant_id = NEW.tenant_id
       AND session.site_id = NEW.site_id
       AND session.robot_id = NEW.robot_id
       AND session.robot_boot_id = NEW.robot_boot_id
       AND session.session_id = NEW.session_id
       AND session.session_epoch = NEW.session_epoch;
    IF session_purpose IS NULL
       OR session_purpose = '*'
       OR session_purpose IS DISTINCT FROM NEW.purpose_scope[1] THEN
        RAISE EXCEPTION 'runtime observation purpose does not match session purpose'
            USING ERRCODE = '23514';
    END IF;
    IF EXISTS (
        SELECT 1
        FROM engram.hub_sync_runtime_observations AS prior
        WHERE prior.tenant_id = NEW.tenant_id
          AND prior.site_id = NEW.site_id
          AND prior.robot_id = NEW.robot_id
          AND prior.robot_boot_id = NEW.robot_boot_id
          AND prior.session_id = NEW.session_id
          AND prior.session_epoch = NEW.session_epoch
          AND prior.observation_kind = 'GOODBYE'
    ) THEN
        RAISE EXCEPTION 'runtime observation session is already closed'
            USING ERRCODE = '23514';
    END IF;
    SELECT max(prior.producer_revision)
      INTO maximum_revision
      FROM engram.hub_sync_runtime_observations AS prior
     WHERE prior.tenant_id = NEW.tenant_id
       AND prior.site_id = NEW.site_id
       AND prior.robot_id = NEW.robot_id
       AND prior.robot_boot_id = NEW.robot_boot_id
       AND prior.session_id = NEW.session_id
       AND prior.session_epoch = NEW.session_epoch;
    IF maximum_revision IS NULL THEN
        IF NEW.observation_kind <> 'HEARTBEAT' OR NEW.producer_revision <> 1 THEN
            RAISE EXCEPTION 'runtime observation session must begin with heartbeat revision one'
                USING ERRCODE = '23514';
        END IF;
    ELSIF NEW.producer_revision <> maximum_revision + 1 THEN
        RAISE EXCEPTION 'runtime observation producer revision is not contiguous'
            USING ERRCODE = '23514';
    END IF;
    SELECT count(*), COALESCE(sum(candidate.body_bytes), 0)
      INTO retained_observations, retained_bytes
      FROM (
          SELECT octet_length(prior.canonical_observation_bytes) AS body_bytes
            FROM engram.hub_sync_runtime_observations AS prior
           WHERE prior.tenant_id = NEW.tenant_id
             AND prior.site_id = NEW.site_id
             AND prior.robot_id = NEW.robot_id
             AND prior.robot_boot_id = NEW.robot_boot_id
             AND prior.purpose_scope[1] IN (NEW.purpose_scope[1], '*')
           ORDER BY prior.session_epoch,
                    prior.producer_revision,
                    prior.server_observation_id
           LIMIT 16385
      ) AS candidate;
    IF retained_observations >= 16384
       OR retained_bytes + octet_length(NEW.canonical_observation_bytes) > 16777216 THEN
        RAISE EXCEPTION 'runtime observation retention limit is exhausted'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_hub_sync_runtime_observation_close() OWNER TO engram_owner;

--
-- Name: guard_human_entity_split_event(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_human_entity_split_event() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    merge_decision_basis text;
    event_actor_id uuid;
    actor_type text;
    admitted_event_id uuid;
    other_split_event_count bigint;
BEGIN
    SELECT merge.decision_basis
    INTO merge_decision_basis
    FROM engram.entity_merges AS merge
    WHERE merge.tenant_id = NEW.tenant_id
      AND merge.site_id = NEW.site_id
      AND merge.merge_id = NEW.compensates_merge_id;

    IF merge_decision_basis IS NULL THEN
        RAISE EXCEPTION 'entity split requires a visible compensated merge'
            USING ERRCODE = '23503';
    END IF;

    IF merge_decision_basis = 'HUMAN' THEN
        IF current_setting('transaction_isolation') <> 'read committed' THEN
            RAISE EXCEPTION
                'human entity split guard requires read committed isolation'
                USING ERRCODE = '25001';
        END IF;
        PERFORM pg_advisory_xact_lock(
            hashtextextended(NEW.source_event_id::text, 0)
        );

        SELECT event.source_actor_id, actor.actor_type, admission.event_id
        INTO event_actor_id, actor_type, admitted_event_id
        FROM engram.events AS event
        JOIN engram.actors AS actor
          ON actor.tenant_id = event.tenant_id
         AND actor.site_id = event.site_id
         AND actor.actor_id = event.source_actor_id
        JOIN engram.event_admission_records AS admission
          ON admission.tenant_id = event.tenant_id
         AND admission.site_id = event.site_id
         AND admission.event_id = event.event_id
        WHERE event.tenant_id = NEW.tenant_id
          AND event.site_id = NEW.site_id
          AND event.event_id = NEW.source_event_id;

        SELECT count(*)
        INTO other_split_event_count
        FROM engram.entity_splits AS split
        WHERE split.tenant_id = NEW.tenant_id
          AND split.site_id = NEW.site_id
          AND split.source_event_id = NEW.source_event_id
          AND split.split_id <> NEW.split_id;

        IF event_actor_id IS DISTINCT FROM NEW.actor_id
            OR actor_type IS DISTINCT FROM 'HUMAN'
            OR admitted_event_id IS NULL
            OR other_split_event_count <> 0
        THEN
            RAISE EXCEPTION 'human entity split Event invariant violation'
                USING ERRCODE = '23514';
        END IF;
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_human_entity_split_event() OWNER TO engram_owner;

--
-- Name: guard_identity_hypothesis_member_append(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_identity_hypothesis_member_append() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    expected_member_count integer;
    existing_member_count bigint;
    parent_purpose_scope text[];
BEGIN
    PERFORM pg_catalog.pg_advisory_xact_lock(
        pg_catalog.hashtextextended(
            'entity-hypothesis|'
                || NEW.tenant_id::text || '|'
                || NEW.site_id::text || '|'
                || NEW.hypothesis_id::text,
            0
        )
    );
    IF TG_TABLE_NAME = 'identity_hypothesis_candidates' THEN
        SELECT hypothesis.expected_candidate_count, hypothesis.purpose_scope
        INTO expected_member_count, parent_purpose_scope
        FROM engram.identity_hypotheses AS hypothesis
        WHERE hypothesis.tenant_id = NEW.tenant_id
          AND hypothesis.site_id = NEW.site_id
          AND hypothesis.hypothesis_id = NEW.hypothesis_id
          AND engram.context_matches(
              hypothesis.tenant_id,
              hypothesis.site_id,
              hypothesis.purpose_scope
          );
        SELECT count(*)
        INTO existing_member_count
        FROM engram.identity_hypothesis_candidates AS candidate
        WHERE candidate.tenant_id = NEW.tenant_id
          AND candidate.site_id = NEW.site_id
          AND candidate.hypothesis_id = NEW.hypothesis_id;
    ELSE
        SELECT hypothesis.expected_evidence_segment_count, hypothesis.purpose_scope
        INTO expected_member_count, parent_purpose_scope
        FROM engram.identity_hypotheses AS hypothesis
        WHERE hypothesis.tenant_id = NEW.tenant_id
          AND hypothesis.site_id = NEW.site_id
          AND hypothesis.hypothesis_id = NEW.hypothesis_id
          AND engram.context_matches(
              hypothesis.tenant_id,
              hypothesis.site_id,
              hypothesis.purpose_scope
          );
        SELECT count(*)
        INTO existing_member_count
        FROM engram.identity_hypothesis_evidence_segments AS evidence
        WHERE evidence.tenant_id = NEW.tenant_id
          AND evidence.site_id = NEW.site_id
          AND evidence.hypothesis_id = NEW.hypothesis_id;
    END IF;
    IF NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR engram.current_purpose() IS NULL
        OR NOT (
            '*' = ANY (parent_purpose_scope)
            OR engram.current_purpose() = ANY (parent_purpose_scope)
        )
        OR NEW.purpose_scope IS DISTINCT FROM parent_purpose_scope
        OR expected_member_count IS NULL
        OR existing_member_count >= expected_member_count
    THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_identity_hypothesis_member_append() OWNER TO engram_owner;

--
-- Name: guard_identity_resolution_outcome_insert(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_identity_resolution_outcome_insert() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    hypothesis_purpose_scope text[];
    hypothesis_status text;
    actor_type text;
    actor_purpose_scope text[];
    event_actor_id uuid;
    event_purpose_scope text[];
    admitted_event_id uuid;
BEGIN
    SELECT hypothesis.purpose_scope, hypothesis.status
    INTO hypothesis_purpose_scope, hypothesis_status
    FROM engram.identity_hypotheses AS hypothesis
    WHERE hypothesis.tenant_id = NEW.tenant_id
      AND hypothesis.site_id = NEW.site_id
      AND hypothesis.hypothesis_id = NEW.hypothesis_id;

    SELECT actor.actor_type, actor.purpose_scope
    INTO actor_type, actor_purpose_scope
    FROM engram.actors AS actor
    WHERE actor.tenant_id = NEW.tenant_id
      AND actor.site_id = NEW.site_id
      AND actor.actor_id = NEW.actor_id;

    SELECT event.source_actor_id, event.purpose_scope, admission.event_id
    INTO event_actor_id, event_purpose_scope, admitted_event_id
    FROM engram.events AS event
    JOIN engram.event_admission_records AS admission
      ON admission.tenant_id = event.tenant_id
     AND admission.site_id = event.site_id
     AND admission.event_id = event.event_id
    WHERE event.tenant_id = NEW.tenant_id
      AND event.site_id = NEW.site_id
      AND event.event_id = NEW.resolution_event_id;

    IF NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR NEW.actor_id IS DISTINCT FROM engram.current_actor_id()
        OR engram.current_purpose() IS NULL
        OR NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]
        OR NEW.purpose_scope IS DISTINCT FROM hypothesis_purpose_scope
        OR hypothesis_status IS DISTINCT FROM 'UNRESOLVED'
        OR actor_type IS DISTINCT FROM 'HUMAN'
        OR event_actor_id IS DISTINCT FROM NEW.actor_id
        OR admitted_event_id IS NULL
        OR NOT (
            '*' = ANY (actor_purpose_scope)
            OR NEW.purpose_scope <@ actor_purpose_scope
        )
        OR NOT (
            '*' = ANY (event_purpose_scope)
            OR NEW.purpose_scope <@ event_purpose_scope
        )
    THEN
        RAISE EXCEPTION 'identity resolution invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_identity_resolution_outcome_insert() OWNER TO engram_owner;

--
-- Name: guard_image_memory_correction_audit(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_image_memory_correction_audit() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE h engram.homewalk_image_teachings%ROWTYPE; root_claim engram.claims%ROWTYPE;
    target_claim engram.claims%ROWTYPE; correcting_claim engram.claims%ROWTYPE;
BEGIN
    IF NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]::text[]
        OR NEW.actor_id IS DISTINCT FROM engram.current_actor_id()
        OR engram.context_matches(NEW.tenant_id,NEW.site_id,NEW.purpose_scope) IS DISTINCT FROM true
        OR current_setting('engram.image_history_contract',true) IS DISTINCT FROM 'engram.homewalk-image-teaching-history/v1'
    THEN RAISE EXCEPTION 'image correction prerequisites unavailable' USING ERRCODE='23514'; END IF;
    PERFORM engram.lock_image_teaching_history(NEW.tenant_id,NEW.site_id,NEW.purpose_scope[1],true);
    PERFORM engram.require_image_correction_audit_visibility();
    SELECT * INTO h FROM engram.homewalk_image_teachings
        WHERE (tenant_id,site_id,claim_id)=(NEW.tenant_id,NEW.site_id,NEW.image_root_claim_id)
            AND purpose_scope=NEW.purpose_scope;
    IF NOT FOUND THEN RAISE EXCEPTION 'image correction root unavailable' USING ERRCODE='23514'; END IF;
    SELECT e.content_hash INTO NEW.event_content_sha256
    FROM engram.events e JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id)
    JOIN engram.homewalk_source_admissions s USING(tenant_id,site_id,event_id)
    JOIN engram.homewalk_capability_grants g ON g.grant_id=s.grant_id
    JOIN engram.homewalk_capability_grants controller ON controller.grant_id=NEW.controller_grant_id
    JOIN engram.events original ON (original.tenant_id,original.site_id,original.event_id)=
        (h.tenant_id,h.site_id,h.assertion_event_id)
    JOIN engram.homewalk_imports i ON (i.tenant_id,i.site_id,i.import_id)=
        (h.tenant_id,h.site_id,h.source_import_id)
    WHERE (e.tenant_id,e.site_id,e.event_id)=(NEW.tenant_id,NEW.site_id,NEW.correction_event_id)
        AND e.event_type='engram.homewalk.human.image.teaching.corrected'
        AND e.schema_version='homewalk-human-image-correction-v1'
        AND a.payload_type_url='type.googleapis.com/engram.v1.HomewalkHumanImageCorrection'
        AND substring(a.schema_receipt FROM 98 FOR 32)=decode('74bd026b2ce85120c5167633f2b7dd0dfdb384bee45280a262dec90aafa431ca','hex')
        AND substring(a.schema_receipt FROM 130 FOR 32)=decode('c0ba2873c922596bce9c0ad3f70230f0a82029a35e2196f26b65442152772d2b','hex')
        AND a.purpose_scope=NEW.purpose_scope AND e.purpose_scope=NEW.purpose_scope
        AND e.trace_id IS NOT DISTINCT FROM NEW.trace_id AND e.privacy_class=original.privacy_class
        AND e.source_actor_id=NEW.actor_id AND original.source_actor_id=NEW.actor_id
        AND s.profile_sha256=h.profile_sha256 AND s.producer_namespace=h.producer_namespace
        AND s.purpose=h.purpose AND s.wire_sha256=public.digest(a.protobuf,'sha256')
        AND (g.tenant_id,g.site_id,g.purpose,g.profile_sha256,g.producer_namespace)=
            (h.tenant_id,h.site_id,h.purpose,h.profile_sha256,h.producer_namespace)
        AND g.actor_id=NEW.actor_id AND g.source_role='HUMAN' AND g.capability_kind='REVIEW'
        AND g.issued_at<=clock_timestamp() AND g.expires_at>clock_timestamp()
        AND NOT EXISTS (SELECT 1 FROM engram.homewalk_capability_revocations v WHERE v.grant_id=g.grant_id)
        AND (controller.tenant_id,controller.site_id,controller.purpose,controller.profile_sha256,controller.producer_namespace)=
            (h.tenant_id,h.site_id,h.purpose,h.profile_sha256,h.producer_namespace)
        AND controller.source_role IN ('HUMAN','BRIDGE') AND controller.capability_kind='IMPORT'
        AND controller.issued_at<=clock_timestamp() AND controller.expires_at>clock_timestamp()
        AND NOT EXISTS (SELECT 1 FROM engram.homewalk_capability_revocations v WHERE v.grant_id=controller.grant_id)
        AND i.contract_version='engram.homewalk-source-import/v2'
        AND i.purpose=h.purpose AND i.profile_sha256=h.profile_sha256 AND i.producer_namespace=h.producer_namespace
        AND i.request_sha256=h.source_import_request_sha256;
    IF NOT FOUND THEN RAISE EXCEPTION 'image correction source unavailable' USING ERRCODE='23514'; END IF;
    SELECT * INTO root_claim FROM engram.claims WHERE (tenant_id,site_id,claim_id)=(NEW.tenant_id,NEW.site_id,h.claim_id);
    IF NOT FOUND THEN RAISE EXCEPTION 'image correction Claim unavailable' USING ERRCODE='23514'; END IF;
    SELECT * INTO target_claim FROM engram.claims WHERE (tenant_id,site_id,claim_id)=(NEW.tenant_id,NEW.site_id,NEW.target_claim_id);
    IF NOT FOUND THEN RAISE EXCEPTION 'image correction Claim unavailable' USING ERRCODE='23514'; END IF;
    SELECT * INTO correcting_claim FROM engram.claims WHERE (tenant_id,site_id,claim_id)=(NEW.tenant_id,NEW.site_id,NEW.new_claim_id);
    IF NOT FOUND THEN RAISE EXCEPTION 'image correction Claim unavailable' USING ERRCODE='23514'; END IF;
    IF NEW.target_claim_id<>h.claim_id AND NOT EXISTS (
        SELECT 1 FROM engram.memory_correction_audit WHERE tenant_id=NEW.tenant_id AND site_id=NEW.site_id
            AND audit_contract_version=2 AND image_root_claim_id=h.claim_id AND new_claim_id=NEW.target_claim_id)
    THEN RAISE EXCEPTION 'image correction target unavailable' USING ERRCODE='23514'; END IF;
    IF root_claim.source_event_id<>h.assertion_event_id OR root_claim.subject_entity_id<>h.object_entity_id
        OR root_claim.object_entity_id<>h.place_entity_id OR root_claim.proposer_version<>'engram.human-image-normal-location-claim/v1'
        OR correcting_claim.proposer_version<>'engram.human-image-normal-location-correction/v1'
        OR correcting_claim.source_event_id<>NEW.correction_event_id
        OR correcting_claim.object_entity_id IS NOT DISTINCT FROM target_claim.object_entity_id
        OR correcting_claim.object_entity_id IS NULL OR correcting_claim.unit IS NOT NULL
        OR target_claim.object_entity_id IS NULL OR target_claim.unit IS NOT NULL
        OR root_claim.claim_contract_version<>1 OR root_claim.predicate<>'normal_location'
        OR root_claim.value_kind<>'ENTITY' OR root_claim.subject_entity_id<>h.object_entity_id
        OR root_claim.proposer_type<>'HUMAN' OR root_claim.status<>'PROPOSED' OR root_claim.proposed_by_actor_id<>NEW.actor_id
        OR root_claim.authority_id IS NOT NULL OR root_claim.authority_epoch IS NOT NULL
        OR target_claim.claim_contract_version<>1 OR target_claim.predicate<>'normal_location'
        OR target_claim.value_kind<>'ENTITY' OR target_claim.subject_entity_id<>h.object_entity_id
        OR target_claim.proposer_type<>'HUMAN' OR target_claim.status<>'PROPOSED' OR target_claim.proposed_by_actor_id<>NEW.actor_id
        OR target_claim.authority_id IS NOT NULL OR target_claim.authority_epoch IS NOT NULL
        OR correcting_claim.claim_contract_version<>1 OR correcting_claim.predicate<>'normal_location'
        OR correcting_claim.value_kind<>'ENTITY' OR correcting_claim.subject_entity_id<>h.object_entity_id
        OR correcting_claim.proposer_type<>'HUMAN' OR correcting_claim.status<>'PROPOSED' OR correcting_claim.proposed_by_actor_id<>NEW.actor_id
        OR correcting_claim.authority_id IS NOT NULL OR correcting_claim.authority_epoch IS NOT NULL
        OR target_claim.organization_scope_id IS DISTINCT FROM root_claim.organization_scope_id
        OR target_claim.household_scope_id IS DISTINCT FROM root_claim.household_scope_id
        OR target_claim.user_scope_id IS DISTINCT FROM root_claim.user_scope_id
        OR target_claim.robot_scope_id IS DISTINCT FROM root_claim.robot_scope_id
        OR target_claim.task_scope_id IS DISTINCT FROM root_claim.task_scope_id
        OR target_claim.purpose_scope IS DISTINCT FROM root_claim.purpose_scope
        OR target_claim.scope_time IS DISTINCT FROM root_claim.scope_time
        OR target_claim.scope_valid_from_seconds IS DISTINCT FROM root_claim.scope_valid_from_seconds
        OR target_claim.scope_valid_from_nanos IS DISTINCT FROM root_claim.scope_valid_from_nanos
        OR target_claim.scope_valid_until_seconds IS DISTINCT FROM root_claim.scope_valid_until_seconds
        OR target_claim.scope_valid_until_nanos IS DISTINCT FROM root_claim.scope_valid_until_nanos
        OR target_claim.visibility_groups IS DISTINCT FROM root_claim.visibility_groups
        OR target_claim.privacy_class IS DISTINCT FROM root_claim.privacy_class
        OR target_claim.valid_from_seconds IS DISTINCT FROM root_claim.valid_from_seconds
        OR target_claim.valid_from_nanos IS DISTINCT FROM root_claim.valid_from_nanos
        OR target_claim.valid_until_seconds IS DISTINCT FROM root_claim.valid_until_seconds
        OR target_claim.valid_until_nanos IS DISTINCT FROM root_claim.valid_until_nanos
        OR correcting_claim.organization_scope_id IS DISTINCT FROM root_claim.organization_scope_id
        OR correcting_claim.household_scope_id IS DISTINCT FROM root_claim.household_scope_id
        OR correcting_claim.user_scope_id IS DISTINCT FROM root_claim.user_scope_id
        OR correcting_claim.robot_scope_id IS DISTINCT FROM root_claim.robot_scope_id
        OR correcting_claim.task_scope_id IS DISTINCT FROM root_claim.task_scope_id
        OR correcting_claim.purpose_scope IS DISTINCT FROM root_claim.purpose_scope
        OR correcting_claim.scope_time IS DISTINCT FROM root_claim.scope_time
        OR correcting_claim.scope_valid_from_seconds IS DISTINCT FROM root_claim.scope_valid_from_seconds
        OR correcting_claim.scope_valid_from_nanos IS DISTINCT FROM root_claim.scope_valid_from_nanos
        OR correcting_claim.scope_valid_until_seconds IS DISTINCT FROM root_claim.scope_valid_until_seconds
        OR correcting_claim.scope_valid_until_nanos IS DISTINCT FROM root_claim.scope_valid_until_nanos
        OR correcting_claim.visibility_groups IS DISTINCT FROM root_claim.visibility_groups
        OR correcting_claim.privacy_class IS DISTINCT FROM root_claim.privacy_class
        OR correcting_claim.valid_from_seconds IS DISTINCT FROM root_claim.valid_from_seconds
        OR correcting_claim.valid_from_nanos IS DISTINCT FROM root_claim.valid_from_nanos
        OR correcting_claim.valid_until_seconds IS DISTINCT FROM root_claim.valid_until_seconds
        OR correcting_claim.valid_until_nanos IS DISTINCT FROM root_claim.valid_until_nanos
        OR root_claim.purpose_scope<>NEW.purpose_scope
    THEN RAISE EXCEPTION 'image correction Claim invariant violation' USING ERRCODE='23514'; END IF;
    IF NOT EXISTS (
        SELECT 1 FROM engram.entities o JOIN engram.entities p USING(tenant_id,site_id)
        WHERE (o.tenant_id,o.site_id,o.entity_id,p.entity_id)=
            (h.tenant_id,h.site_id,h.object_entity_id,correcting_claim.object_entity_id)
            AND o.entity_type='OBJECT_INSTANCE' AND p.entity_type='PLACE'
            AND o.status='ACTIVE' AND p.status='ACTIVE'
            AND o.merge_target_entity_id IS NULL AND p.merge_target_entity_id IS NULL
            AND o.purpose_scope=NEW.purpose_scope AND p.purpose_scope=NEW.purpose_scope
            AND o.privacy_scope=h.entity_privacy_scope AND p.privacy_scope=h.entity_privacy_scope)
        OR NOT EXISTS (SELECT 1 FROM engram.claim_edges edge
            WHERE (edge.tenant_id,edge.site_id,edge.edge_id)=(NEW.tenant_id,NEW.site_id,NEW.corrects_edge_id)
                AND edge.claim_edge_contract_version=1 AND edge.edge_kind='CORRECTS'
                AND edge.from_claim_id=NEW.new_claim_id AND edge.to_claim_id=NEW.target_claim_id
                AND edge.source_event_id=NEW.correction_event_id AND edge.proposed_by_actor_id=NEW.actor_id
                AND edge.purpose_scope=NEW.purpose_scope AND edge.authority_id IS NULL AND edge.authority_epoch IS NULL)
        OR NOT EXISTS (SELECT 1 FROM engram.claim_edges edge
            WHERE (edge.tenant_id,edge.site_id,edge.edge_id)=(NEW.tenant_id,NEW.site_id,NEW.evidence_edge_id)
                AND edge.claim_edge_contract_version=1 AND edge.edge_kind='DERIVED_FROM'
                AND edge.from_claim_id=NEW.new_claim_id AND edge.to_claim_id IS NULL
                AND edge.target_event_id=h.source_event_id AND edge.target_evidence_reference_ordinal=h.reference_ordinal
                AND edge.source_event_id=NEW.correction_event_id AND edge.proposed_by_actor_id=NEW.actor_id
                AND edge.purpose_scope=NEW.purpose_scope AND edge.authority_id IS NULL AND edge.authority_epoch IS NULL)
        OR NOT EXISTS (SELECT 1 FROM engram.homewalk_identity_evidence e
            WHERE (e.tenant_id,e.site_id,e.purpose,e.source_event_id,e.reference_ordinal,e.evidence_segment_id)=
                (h.tenant_id,h.site_id,h.purpose,h.source_event_id,h.reference_ordinal,h.evidence_segment_id))
    THEN RAISE EXCEPTION 'image correction lineage unavailable' USING ERRCODE='23514'; END IF;
    NEW.accepted_at := clock_timestamp();
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_image_memory_correction_audit() OWNER TO engram_owner;

--
-- Name: guard_memory_correction_audit_parents(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_memory_correction_audit_parents() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    SELECT correction_event.content_hash
    INTO NEW.event_content_sha256
    FROM engram.events AS correction_event
    JOIN engram.event_admission_records AS correction_admission
      ON correction_admission.tenant_id = correction_event.tenant_id
     AND correction_admission.site_id = correction_event.site_id
     AND correction_admission.event_id = correction_event.event_id
    WHERE correction_event.tenant_id = NEW.tenant_id
      AND correction_event.site_id = NEW.site_id
      AND correction_event.event_id = NEW.correction_event_id
      AND correction_event.event_type = 'engram.memory.correction.recorded'
      AND correction_event.schema_version = 'draft-0001'
      AND correction_admission.payload_type_url =
          'type.googleapis.com/engram.v1.CorrectMemoryRequest'
      AND substring(correction_admission.schema_receipt FROM 98 FOR 32) =
          decode(
              '03f834fee3f4a173207d4691211703efe8f15bffc46ff4aa9096ab9b465aa416',
              'hex'
          )
      AND substring(correction_admission.schema_receipt FROM 130 FOR 32) =
          decode(
              'e1abf391a8293add55b94ed3c1f78bd13c1a91b1335bcf25a871180cff4ef7c3',
              'hex'
          )
      AND correction_admission.purpose_scope = NEW.purpose_scope;

    IF NOT EXISTS (
        SELECT 1
        FROM engram.claim_edges AS correction_edge
        JOIN engram.claims AS correcting_claim
          ON correcting_claim.tenant_id = correction_edge.tenant_id
         AND correcting_claim.site_id = correction_edge.site_id
         AND correcting_claim.claim_id = correction_edge.from_claim_id
        JOIN engram.claims AS target_claim
          ON target_claim.tenant_id = correction_edge.tenant_id
         AND target_claim.site_id = correction_edge.site_id
         AND target_claim.claim_id = correction_edge.to_claim_id
        JOIN engram.events AS correction_event
          ON correction_event.tenant_id = correction_edge.tenant_id
         AND correction_event.site_id = correction_edge.site_id
         AND correction_event.event_id = correction_edge.source_event_id
        JOIN engram.event_admission_records AS correction_admission
          ON correction_admission.tenant_id = correction_event.tenant_id
         AND correction_admission.site_id = correction_event.site_id
         AND correction_admission.event_id = correction_event.event_id
        WHERE correction_edge.tenant_id = NEW.tenant_id
          AND correction_edge.site_id = NEW.site_id
          AND correction_edge.claim_edge_contract_version = 1
          AND correction_edge.edge_id = NEW.corrects_edge_id
          AND correction_edge.from_claim_id = NEW.new_claim_id
          AND correction_edge.to_claim_id = NEW.target_claim_id
          AND correction_edge.edge_kind = 'CORRECTS'
          AND correction_edge.source_event_id = NEW.correction_event_id
          AND correction_edge.proposed_by_actor_id = NEW.actor_id
          AND correction_edge.purpose_scope = NEW.purpose_scope
          AND correction_edge.authority_id = NEW.authority_id
          AND correction_edge.authority_epoch = NEW.authority_epoch
          AND correcting_claim.claim_contract_version = 1
          AND target_claim.claim_contract_version = 1
          AND correcting_claim.claim_id = NEW.new_claim_id
          AND correcting_claim.predicate = 'owned_by'
          AND correcting_claim.predicate = target_claim.predicate
          AND correcting_claim.subject_entity_id = target_claim.subject_entity_id
          AND correcting_claim.value_kind = 'ENTITY'
          AND target_claim.value_kind = 'ENTITY'
          AND correcting_claim.object_entity_id IS NOT NULL
          AND target_claim.object_entity_id IS NOT NULL
          AND correcting_claim.object_entity_id <> target_claim.object_entity_id
          AND correcting_claim.unit IS NULL
          AND target_claim.unit IS NULL
          AND correcting_claim.organization_scope_id IS NOT DISTINCT FROM
              target_claim.organization_scope_id
          AND correcting_claim.household_scope_id IS NOT DISTINCT FROM
              target_claim.household_scope_id
          AND correcting_claim.user_scope_id IS NOT DISTINCT FROM
              target_claim.user_scope_id
          AND correcting_claim.robot_scope_id IS NOT DISTINCT FROM
              target_claim.robot_scope_id
          AND correcting_claim.task_scope_id IS NOT DISTINCT FROM
              target_claim.task_scope_id
          AND correcting_claim.purpose_scope = target_claim.purpose_scope
          AND correcting_claim.scope_time IS NOT DISTINCT FROM
              target_claim.scope_time
          AND correcting_claim.scope_valid_from_seconds IS NOT DISTINCT FROM
              target_claim.scope_valid_from_seconds
          AND correcting_claim.scope_valid_from_nanos IS NOT DISTINCT FROM
              target_claim.scope_valid_from_nanos
          AND correcting_claim.scope_valid_until_seconds IS NOT DISTINCT FROM
              target_claim.scope_valid_until_seconds
          AND correcting_claim.scope_valid_until_nanos IS NOT DISTINCT FROM
              target_claim.scope_valid_until_nanos
          AND correcting_claim.visibility_groups = target_claim.visibility_groups
          AND correcting_claim.privacy_class = target_claim.privacy_class
          AND (
              correcting_claim.valid_until_seconds IS NULL
              OR (
                  correcting_claim.valid_until_seconds,
                  correcting_claim.valid_until_nanos
              ) > (
                  target_claim.valid_from_seconds,
                  target_claim.valid_from_nanos
              )
          )
          AND (
              target_claim.valid_until_seconds IS NULL
              OR (
                  target_claim.valid_until_seconds,
                  target_claim.valid_until_nanos
              ) > (
                  correcting_claim.valid_from_seconds,
                  correcting_claim.valid_from_nanos
              )
          )
          AND correcting_claim.source_event_id = NEW.correction_event_id
          AND correcting_claim.proposed_by_actor_id = NEW.actor_id
          AND correcting_claim.purpose_scope = NEW.purpose_scope
          AND correcting_claim.authority_id = NEW.authority_id
          AND correcting_claim.authority_epoch = NEW.authority_epoch
          AND correction_event.source_actor_id = NEW.actor_id
          AND correction_event.event_type = 'engram.memory.correction.recorded'
          AND correction_event.schema_version = 'draft-0001'
          AND correction_event.content_hash = NEW.event_content_sha256
          AND correction_event.trace_id IS NOT DISTINCT FROM NEW.trace_id
          AND correction_event.purpose_scope = NEW.purpose_scope
          AND correction_admission.payload_type_url =
              'type.googleapis.com/engram.v1.CorrectMemoryRequest'
          AND substring(correction_admission.schema_receipt FROM 98 FOR 32) =
              decode(
                  '03f834fee3f4a173207d4691211703efe8f15bffc46ff4aa9096ab9b465aa416',
                  'hex'
              )
          AND substring(correction_admission.schema_receipt FROM 130 FOR 32) =
              decode(
                  'e1abf391a8293add55b94ed3c1f78bd13c1a91b1335bcf25a871180cff4ef7c3',
                  'hex'
              )
          AND correction_admission.purpose_scope = NEW.purpose_scope
    ) OR (
        NEW.evidence_edge_id IS NOT NULL
        AND NOT EXISTS (
            SELECT 1
            FROM engram.claim_edges AS evidence_edge
            WHERE evidence_edge.tenant_id = NEW.tenant_id
              AND evidence_edge.site_id = NEW.site_id
              AND evidence_edge.claim_edge_contract_version = 1
              AND evidence_edge.edge_id = NEW.evidence_edge_id
              AND evidence_edge.from_claim_id = NEW.new_claim_id
              AND evidence_edge.to_claim_id IS NULL
              AND evidence_edge.target_event_id IS NOT NULL
              AND evidence_edge.edge_kind = 'SUPPORTS'
              AND evidence_edge.source_event_id = NEW.correction_event_id
              AND evidence_edge.proposed_by_actor_id = NEW.actor_id
              AND evidence_edge.purpose_scope = NEW.purpose_scope
              AND evidence_edge.authority_id = NEW.authority_id
              AND evidence_edge.authority_epoch = NEW.authority_epoch
        )
    ) THEN
        RAISE EXCEPTION 'memory correction audit parent invariant violation'
            USING ERRCODE = '23514';
    END IF;
    NEW.accepted_at := clock_timestamp();
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_memory_correction_audit_parents() OWNER TO engram_owner;

--
-- Name: guard_robot_manifest_activation(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_robot_manifest_activation() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    context_actor_id uuid;
BEGIN
    context_actor_id := engram.current_actor_id();
    IF context_actor_id IS NULL THEN
        RAISE EXCEPTION 'robot manifest activation requires trusted actor context'
            USING ERRCODE = '42501';
    END IF;
    IF TG_OP = 'INSERT' THEN
        IF NEW.activation_generation IS DISTINCT FROM 1 THEN
            RAISE EXCEPTION 'first robot manifest activation generation must be one'
                USING ERRCODE = '23514';
        END IF;
    ELSE
        IF NEW.active_manifest_version IS NOT DISTINCT FROM OLD.active_manifest_version THEN
            RAISE EXCEPTION 'robot manifest activation must select a new immutable version'
                USING ERRCODE = '23514';
        END IF;
        IF NEW.activation_generation IS DISTINCT FROM OLD.activation_generation + 1 THEN
            RAISE EXCEPTION 'robot manifest activation generation must advance exactly once'
                USING ERRCODE = '23514';
        END IF;
    END IF;
    IF EXISTS (
        SELECT 1
        FROM engram.robot_manifest_activations AS history
        WHERE history.tenant_id = NEW.tenant_id
          AND history.site_id = NEW.site_id
          AND history.robot_id = NEW.robot_id
          AND history.manifest_version = NEW.active_manifest_version
    ) THEN
        RAISE EXCEPTION 'historical robot manifest versions cannot be reactivated'
            USING ERRCODE = '23514';
    END IF;
    NEW.activated_by_actor_id := context_actor_id;
    NEW.activated_at := clock_timestamp();
    INSERT INTO engram.robot_manifest_activations (
        tenant_id,
        site_id,
        robot_id,
        activation_generation,
        manifest_version,
        activated_by_actor_id,
        purpose_scope,
        activated_at
    ) VALUES (
        NEW.tenant_id,
        NEW.site_id,
        NEW.robot_id,
        NEW.activation_generation,
        NEW.active_manifest_version,
        NEW.activated_by_actor_id,
        NEW.purpose_scope,
        NEW.activated_at
    );
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_robot_manifest_activation() OWNER TO engram_owner;

--
-- Name: guard_sync_control_audit_event(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_sync_control_audit_event() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    robot_actor_type text;
    head_purpose_scope text[];
BEGIN
    SELECT robot.actor_type
    INTO robot_actor_type
    FROM engram.actors AS robot
    WHERE robot.tenant_id = NEW.tenant_id
      AND robot.site_id = NEW.site_id
      AND robot.actor_id = NEW.robot_id;

    SELECT head.purpose_scope
    INTO head_purpose_scope
    FROM engram.hub_sync_heads AS head
    WHERE head.tenant_id = NEW.tenant_id
      AND head.site_id = NEW.site_id
      AND head.robot_id = NEW.robot_id
      AND head.robot_boot_id = NEW.robot_boot_id;

    IF engram.current_actor_id() IS NULL
       OR engram.current_actor_id() IS DISTINCT FROM NEW.requested_by
       OR robot_actor_type IS DISTINCT FROM 'ROBOT'
       OR head_purpose_scope IS DISTINCT FROM NEW.purpose_scope THEN
        RAISE EXCEPTION 'sync control audit requires its current actor and exact robot boot'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_sync_control_audit_event() OWNER TO engram_owner;

--
-- Name: guard_sync_control_outcome_transition(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_sync_control_outcome_transition() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    request_requested_at timestamptz;
    request_expires_at timestamptz;
    session_purpose text;
    dispatched engram.sync_control_outcomes%ROWTYPE;
BEGIN
    PERFORM pg_catalog.pg_advisory_xact_lock(
        pg_catalog.hashtextextended(NEW.control_request_id::text, 26)
    );

    SELECT request.requested_at, request.expires_at
    INTO request_requested_at, request_expires_at
    FROM engram.sync_control_requests AS request
    WHERE request.tenant_id = NEW.tenant_id
      AND request.site_id = NEW.site_id
      AND request.robot_id = NEW.robot_id
      AND request.robot_boot_id = NEW.robot_boot_id
      AND request.control_request_id = NEW.control_request_id
      AND request.purpose = NEW.purpose;

    IF request_requested_at IS NULL
       OR NEW.observed_at < request_requested_at THEN
        RAISE EXCEPTION 'sync control outcome precedes its request'
            USING ERRCODE = '23514';
    END IF;

    IF NEW.status = 'EXPIRED'
       AND NEW.observed_at < request_expires_at THEN
        RAISE EXCEPTION 'sync control request cannot expire before its deadline'
            USING ERRCODE = '23514';
    END IF;

    IF NEW.status = 'DISPATCHED'
       AND NEW.observed_at >= request_expires_at THEN
        RAISE EXCEPTION 'expired sync control request cannot be dispatched'
            USING ERRCODE = '23514';
    END IF;

    IF NEW.session_id IS NOT NULL THEN
        SELECT session.purpose_scope[1]
        INTO session_purpose
        FROM engram.hub_sync_sessions AS session
        WHERE session.tenant_id = NEW.tenant_id
          AND session.site_id = NEW.site_id
          AND session.robot_id = NEW.robot_id
          AND session.robot_boot_id = NEW.robot_boot_id
          AND session.session_epoch = NEW.session_epoch
          AND session.session_id = NEW.session_id;
        IF session_purpose IS NULL
           OR session_purpose = '*'
           OR session_purpose IS DISTINCT FROM NEW.purpose THEN
            RAISE EXCEPTION 'sync control outcome requires an exact-purpose session'
                USING ERRCODE = '23514';
        END IF;
    END IF;

    SELECT prior.*
    INTO dispatched
    FROM engram.sync_control_outcomes AS prior
    WHERE prior.tenant_id = NEW.tenant_id
      AND prior.site_id = NEW.site_id
      AND prior.robot_id = NEW.robot_id
      AND prior.robot_boot_id = NEW.robot_boot_id
      AND prior.control_request_id = NEW.control_request_id
      AND prior.status = 'DISPATCHED';

    IF NEW.status = 'DISPATCHED' THEN
        IF EXISTS (
            SELECT 1
            FROM engram.sync_control_outcomes AS prior
            WHERE prior.tenant_id = NEW.tenant_id
              AND prior.site_id = NEW.site_id
              AND prior.robot_id = NEW.robot_id
              AND prior.robot_boot_id = NEW.robot_boot_id
              AND prior.control_request_id = NEW.control_request_id
        ) THEN
            RAISE EXCEPTION 'sync control dispatch must be the first outcome'
                USING ERRCODE = '23514';
        END IF;
    ELSIF NEW.status IN ('APPLIED', 'REJECTED', 'SUPERSEDED', 'CONFLICT')
          OR (NEW.status = 'EXPIRED' AND NEW.directive_id IS NOT NULL) THEN
        IF dispatched.outcome_id IS NULL
           OR dispatched.session_id IS DISTINCT FROM NEW.session_id
           OR dispatched.session_epoch IS DISTINCT FROM NEW.session_epoch
           OR dispatched.directive_id IS DISTINCT FROM NEW.directive_id
           OR dispatched.directive_revision IS DISTINCT FROM NEW.directive_revision
           OR NEW.observed_at < dispatched.observed_at THEN
            RAISE EXCEPTION 'sync control acknowledgement requires its exact dispatch'
                USING ERRCODE = '23514';
        END IF;
    ELSIF NEW.status IN ('EXPIRED', 'UNSUPPORTED')
          AND EXISTS (
              SELECT 1
              FROM engram.sync_control_outcomes AS prior
              WHERE prior.tenant_id = NEW.tenant_id
                AND prior.site_id = NEW.site_id
                AND prior.robot_id = NEW.robot_id
                AND prior.robot_boot_id = NEW.robot_boot_id
                AND prior.control_request_id = NEW.control_request_id
          ) THEN
        RAISE EXCEPTION 'pre-dispatch terminal outcome must be the first outcome'
            USING ERRCODE = '23514';
    END IF;

    IF NEW.status <> 'CONFLICT'
       AND EXISTS (
           SELECT 1
           FROM engram.sync_control_outcomes AS prior
           WHERE prior.tenant_id = NEW.tenant_id
             AND prior.site_id = NEW.site_id
             AND prior.robot_id = NEW.robot_id
             AND prior.robot_boot_id = NEW.robot_boot_id
             AND prior.control_request_id = NEW.control_request_id
             AND prior.status IN (
                 'APPLIED',
                 'REJECTED',
                 'SUPERSEDED',
                 'EXPIRED',
                 'UNSUPPORTED'
             )
       ) THEN
        RAISE EXCEPTION 'sync control request already has a terminal outcome'
            USING ERRCODE = '23514';
    END IF;

    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_sync_control_outcome_transition() OWNER TO engram_owner;

--
-- Name: guard_sync_control_request_audit(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.guard_sync_control_request_audit() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    IF engram.current_actor_id() IS NULL
       OR engram.current_actor_id() IS DISTINCT FROM NEW.requested_by THEN
        RAISE EXCEPTION 'sync control request requires its exact prior audit event'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.guard_sync_control_request_audit() OWNER TO engram_owner;

--
-- Name: lock_claim_edge_insertion_scope(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.lock_claim_edge_insertion_scope() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    -- Check only the existing scalar receiving scope before any wait. The
    -- unchanged parent guard still proves real parent visibility afterwards.
    IF NEW.claim_edge_contract_version IS DISTINCT FROM 1
        OR engram.current_tenant_id() IS NULL
        OR engram.current_site_id() IS NULL
        OR engram.current_actor_id() IS NULL
        OR engram.current_purpose() IS NULL
        OR NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR NEW.proposed_by_actor_id IS DISTINCT FROM engram.current_actor_id()
        OR NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]::text[]
    THEN
        RAISE EXCEPTION 'claim edge parent invariant violation'
            USING ERRCODE = '23514';
    END IF;

    -- ponytail: serialize all Edge insertions in one exact scope. Refine only
    -- after measured contention and a separately proved complete-graph protocol.
    -- No graph read occurs here: old non-cycle isolation compatibility remains.
    PERFORM pg_catalog.pg_advisory_xact_lock(pg_catalog.hashtextextended(
        'engram.claim-edge-insertion-scope/v1' || chr(31)
            || NEW.tenant_id::text || chr(31)
            || NEW.site_id::text || chr(31) || NEW.purpose_scope[1],
        0
    ));
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.lock_claim_edge_insertion_scope() OWNER TO engram_owner;

--
-- Name: lock_current_consent(uuid, uuid, text, uuid); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.lock_current_consent(tenant uuid, site uuid, native_session text, enrollment uuid) RETURNS void
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'engram'
    AS $$
DECLARE
    scope_bytes bytea := uuid_send(tenant)||uuid_send(site)||int8send(octet_length(native_session)::bigint)||convert_to(native_session,'UTF8');
    key_bytes bytea;
BEGIN
    key_bytes := public.digest(decode('454e4752414d0043555252454e545f434f4e53454e545f53455353494f4e00563100','hex')||scope_bytes,'sha256');
    PERFORM pg_advisory_xact_lock(('x'||substr(encode(key_bytes,'hex'),1,16))::bit(64)::bigint);
    key_bytes := public.digest(decode('454e4752414d0043555252454e545f434f4e53454e545f454e524f4c4c4d454e5400563100','hex')||scope_bytes||uuid_send(enrollment),'sha256');
    PERFORM pg_advisory_xact_lock(('x'||substr(encode(key_bytes,'hex'),1,16))::bit(64)::bigint);
END
$$;


ALTER FUNCTION engram.lock_current_consent(tenant uuid, site uuid, native_session text, enrollment uuid) OWNER TO engram_owner;

--
-- Name: lock_homewalk_capability_revocation(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.lock_homewalk_capability_revocation() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    token_digest bytea;
    check_round integer;
BEGIN
    -- Repeat the same current scope and visible immutable grant checks after
    -- the wait. No caller-provided digest or new advisory-lock domain is used.
    FOR check_round IN 1..2 LOOP
        IF engram.context_matches(NEW.tenant_id, NEW.site_id, NEW.purpose_scope)
                IS NOT TRUE
            OR NEW.purpose IS DISTINCT FROM engram.current_purpose()
            OR NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]::text[]
            OR NEW.revoked_by_actor_id IS DISTINCT FROM engram.current_actor_id()
        THEN
            RAISE EXCEPTION 'Homewalk capability revocation unavailable'
                USING ERRCODE = '42501';
        END IF;

        SELECT g.token_sha256 INTO token_digest
        FROM engram.homewalk_capability_grants AS g
        WHERE g.grant_id = NEW.grant_id
            AND g.tenant_id = NEW.tenant_id AND g.site_id = NEW.site_id
            AND g.purpose = NEW.purpose
            AND g.issuer_actor_id = NEW.revoked_by_actor_id;
        IF NOT FOUND THEN
            RAISE EXCEPTION 'Homewalk capability revocation unavailable'
                USING ERRCODE = '42501';
        END IF;

        IF check_round = 1 THEN
            -- Same signed big-endian first eight SHA-256 bytes as the existing
            -- canonical authorize/revoke owner; do not hash this value again.
            PERFORM pg_catalog.pg_advisory_xact_lock(
                ('x' || pg_catalog.substr(pg_catalog.encode(token_digest, 'hex'), 1, 16))
                    ::bit(64)::bigint
            );
        END IF;
    END LOOP;
    NEW.recorded_at := pg_catalog.clock_timestamp();
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.lock_homewalk_capability_revocation() OWNER TO engram_owner;

--
-- Name: lock_image_teaching_history(uuid, uuid, text, boolean); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.lock_image_teaching_history(p_tenant uuid, p_site uuid, p_purpose text, p_exclusive boolean) RETURNS void
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE key bigint;
BEGIN
    IF p_exclusive IS NULL OR p_tenant IS DISTINCT FROM engram.current_tenant_id()
        OR p_site IS DISTINCT FROM engram.current_site_id()
        OR p_purpose IS DISTINCT FROM engram.current_purpose()
        OR engram.current_actor_id() IS NULL OR p_tenant IS NULL OR p_site IS NULL
        OR p_purpose IS NULL OR p_purpose='*'
        OR current_setting('transaction_isolation')<>'read committed'
    THEN RAISE EXCEPTION 'image teaching history unavailable' USING ERRCODE='P7505'; END IF;
    key := hashtextextended('engram.image-teaching-history/v1'||chr(31)||p_tenant::text||chr(31)||p_site::text||chr(31)||p_purpose,0);
    IF p_exclusive THEN PERFORM pg_advisory_xact_lock(key);
    ELSE PERFORM pg_advisory_xact_lock_shared(key); END IF;
END
$$;


ALTER FUNCTION engram.lock_image_teaching_history(p_tenant uuid, p_site uuid, p_purpose text, p_exclusive boolean) OWNER TO engram_owner;

--
-- Name: prepare_claim_edge_record_time(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.prepare_claim_edge_record_time() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    recorded_clock timestamptz;
    recorded_seconds numeric;
BEGIN
    IF NEW.claim_edge_contract_version = 1 THEN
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
$$;


ALTER FUNCTION engram.prepare_claim_edge_record_time() OWNER TO engram_owner;

--
-- Name: prepare_claim_record_time(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.prepare_claim_record_time() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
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
$$;


ALTER FUNCTION engram.prepare_claim_record_time() OWNER TO engram_owner;

--
-- Name: prevent_claim_edge_cycle(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.prevent_claim_edge_cycle() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    family text;
    closes_cycle boolean;
    separator text := chr(31);
BEGIN
    family := engram.claim_edge_cycle_family(NEW.edge_kind);
    IF NEW.claim_edge_contract_version <> 1
        OR NEW.to_claim_id IS NULL
        OR family IS NULL
    THEN
        RETURN NEW;
    END IF;

    -- The PL/pgSQL recursive SELECT refreshes its snapshot after the advisory
    -- wait only under READ COMMITTED. Refuse fixed-snapshot isolation rather
    -- than permit two concurrent cycle closers to miss one another.
    IF current_setting('transaction_isolation') <> 'read committed' THEN
        RAISE EXCEPTION 'claim edge cycle guard requires read committed isolation'
            USING ERRCODE = '25001';
    END IF;

    PERFORM pg_catalog.pg_advisory_xact_lock(
        pg_catalog.hashtextextended(
            NEW.tenant_id::text || separator
                || NEW.site_id::text || separator
                || NEW.purpose_scope[1] || separator
                || family,
            0
        )
    );

    WITH RECURSIVE family_edges(from_claim_id, to_claim_id) AS (
        SELECT existing.from_claim_id, existing.to_claim_id
        FROM engram.claim_edges AS existing
        WHERE existing.tenant_id = NEW.tenant_id
          AND existing.site_id = NEW.site_id
          AND existing.to_claim_id IS NOT NULL
          AND (
              (
                  existing.claim_edge_contract_version = 1
                  AND existing.purpose_scope = NEW.purpose_scope
              ) OR (
                  existing.claim_edge_contract_version = 0
                  AND (
                      '*' = ANY (existing.purpose_scope)
                      OR NEW.purpose_scope <@ existing.purpose_scope
                  )
              )
          )
          AND engram.claim_edge_cycle_family(existing.edge_kind) = family
    ), reachable(claim_id) AS (
        SELECT existing.to_claim_id
        FROM family_edges AS existing
        WHERE existing.from_claim_id = NEW.to_claim_id
        UNION
        SELECT existing.to_claim_id
        FROM family_edges AS existing
        JOIN reachable
          ON existing.from_claim_id = reachable.claim_id
    )
    SELECT EXISTS (
        SELECT 1
        FROM reachable
        WHERE reachable.claim_id = NEW.from_claim_id
    ) INTO closes_cycle;

    IF closes_cycle THEN
        RAISE EXCEPTION 'claim edge cycle invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.prevent_claim_edge_cycle() OWNER TO engram_owner;

--
-- Name: protect_swarm_command_identity(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.protect_swarm_command_identity() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    IF (NEW.tenant_id,NEW.site_id,NEW.purpose,NEW.mission_id,NEW.execution_id)
       IS DISTINCT FROM (OLD.tenant_id,OLD.site_id,OLD.purpose,OLD.mission_id,OLD.execution_id) THEN
        RAISE EXCEPTION 'immutable swarm command identity' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.protect_swarm_command_identity() OWNER TO engram_owner;

--
-- Name: protect_swarm_mission_definition(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.protect_swarm_mission_definition() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    IF (NEW.tenant_id,NEW.site_id,NEW.purpose,NEW.mission_id,NEW.run_id,
        NEW.definition_wire,NEW.operator_actor_id,NEW.created_event_id,NEW.evidence_class)
       IS DISTINCT FROM
       (OLD.tenant_id,OLD.site_id,OLD.purpose,OLD.mission_id,OLD.run_id,
        OLD.definition_wire,OLD.operator_actor_id,OLD.created_event_id,OLD.evidence_class) THEN
        RAISE EXCEPTION 'immutable simulated mission definition' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.protect_swarm_mission_definition() OWNER TO engram_owner;

--
-- Name: protobuf_timestamp_projection(bigint, integer); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.protobuf_timestamp_projection(seconds bigint, nanos integer) RETURNS timestamp with time zone
    LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
    SET search_path TO 'pg_catalog'
    RETURN (('1970-01-01 00:00:00+00'::timestamp with time zone + ((seconds)::double precision * '00:00:01'::interval)) + (((nanos / 1000))::double precision * '00:00:00.000001'::interval));


ALTER FUNCTION engram.protobuf_timestamp_projection(seconds bigint, nanos integer) OWNER TO engram_owner;

--
-- Name: protobuf_timestamp_upper_projection(bigint, integer); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.protobuf_timestamp_upper_projection(seconds bigint, nanos integer) RETURNS timestamp with time zone
    LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
    SET search_path TO 'pg_catalog'
    RETURN (engram.protobuf_timestamp_projection(seconds, nanos) + CASE WHEN ((nanos % 1000) = 0) THEN '00:00:00'::interval ELSE '00:00:00.000001'::interval END);


ALTER FUNCTION engram.protobuf_timestamp_upper_projection(seconds bigint, nanos integer) OWNER TO engram_owner;

--
-- Name: read_current_consent(bytea, uuid); Type: FUNCTION; Schema: engram; Owner: engram_consent_receiver
--

CREATE FUNCTION engram.read_current_consent(ticket bytea, receiver uuid) RETURNS TABLE(enrollment_wire bytea, enrollment_signature bytea, current_corpus bytea, historical_corpus bytea, journal_revision bigint, journal_head bytea, sampled_at timestamp with time zone)
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'engram'
    AS $$
DECLARE
    saved_actor text := current_setting('engram.actor_id',true);
    saved_purpose text := current_setting('engram.purpose',true);
    request engram.homewalk_consent_read_requests%ROWTYPE;
    original_actor uuid := engram.current_actor_id();
BEGIN
    IF current_setting('transaction_isolation')<>'read committed' OR octet_length(ticket)<>32 THEN
        RAISE EXCEPTION 'consent read denied' USING ERRCODE='42501';
    END IF;
    PERFORM set_config('engram.actor_id',receiver::text,true),set_config('engram.purpose','engram-current-consent',true);
    SELECT * INTO request FROM engram.homewalk_consent_read_requests
        WHERE ticket_sha256=public.digest(ticket,'sha256')
          AND transaction_id=pg_current_xact_id() AND backend_pid=pg_backend_pid()
          AND caller_actor_id=original_actor AND caller_purpose=saved_purpose;
    IF NOT FOUND THEN RAISE EXCEPTION 'consent read denied' USING ERRCODE='42501'; END IF;
    PERFORM engram.lock_current_consent(request.tenant_id,request.site_id,request.native_session_id,request.enrollment_id);
    RETURN QUERY SELECT e.command_wire,e.signature,h.corpus_wire,b.historical_corpus_wire,h.revision,h.head_sha256,clock_timestamp()
        FROM engram.homewalk_consent_enrollments e
        JOIN LATERAL (SELECT * FROM engram.homewalk_consent_heads x WHERE x.enrollment_id=e.enrollment_id ORDER BY x.revision DESC LIMIT 1) h ON true
        JOIN engram.homewalk_consent_manifest_bindings b ON b.enrollment_id=e.enrollment_id
        WHERE e.enrollment_id=request.enrollment_id AND e.profile_sha256=request.profile_sha256
          AND b.imported_revision=request.imported_revision AND b.manifest_sha256=request.manifest_sha256
          AND h.state='ACTIVE';
    IF NOT FOUND THEN RAISE EXCEPTION 'consent read denied' USING ERRCODE='42501'; END IF;
    PERFORM set_config('engram.actor_id',coalesce(saved_actor,''),true),set_config('engram.purpose',coalesce(saved_purpose,''),true);
EXCEPTION WHEN OTHERS THEN
    -- PL/pgSQL exception subtransactions also roll back local GUC changes.
    PERFORM set_config('engram.actor_id',coalesce(saved_actor,''),true),set_config('engram.purpose',coalesce(saved_purpose,''),true);
    RAISE EXCEPTION 'consent read denied' USING ERRCODE='42501';
END
$$;


ALTER FUNCTION engram.read_current_consent(ticket bytea, receiver uuid) OWNER TO engram_consent_receiver;

--
-- Name: record_sync_pause_ack(uuid, uuid, numeric, uuid, numeric, uuid, bytea, text); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.record_sync_pause_ack(p_control_request_id uuid, p_session_id uuid, p_session_epoch numeric, p_directive_id uuid, p_directive_revision numeric, p_ack_message_id uuid, p_ack_operation_digest bytea, p_status text) RETURNS TABLE(writer_result text, outcome_id uuid, control_request_id uuid, status text)
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'engram', 'public'
    AS $$
DECLARE
    trusted_tenant_id uuid;
    trusted_site_id uuid;
    trusted_purpose text;
    request_row engram.sync_control_requests%ROWTYPE;
    dispatched engram.sync_control_outcomes%ROWTYPE;
    existing_terminal engram.sync_control_outcomes%ROWTYPE;
    existing_terminal_commit_status text;
    generated_outcome_id uuid;
    observed_at_value timestamptz;
    reason_code_value text;
    conflict_constraint text;
BEGIN
    IF current_setting('transaction_isolation') <> 'read committed' THEN
        RAISE EXCEPTION
            'sync control acknowledgement writer requires read committed isolation'
            USING ERRCODE = '25001';
    END IF;

    trusted_tenant_id := engram.current_tenant_id();
    trusted_site_id := engram.current_site_id();
    trusted_purpose := engram.current_purpose();

    IF trusted_tenant_id IS NULL
       OR trusted_site_id IS NULL
       OR engram.current_actor_id() IS NULL
       OR trusted_purpose IS NULL
       OR trusted_purpose = '*'
       OR p_control_request_id IS NULL
       OR uuid_extract_version(p_control_request_id) IS DISTINCT FROM 7
       OR p_session_id IS NULL
       OR uuid_extract_version(p_session_id) IS DISTINCT FROM 7
       OR p_session_epoch IS NULL
       OR p_session_epoch < 1
       OR p_session_epoch > 18446744073709551615
       OR p_session_epoch <> trunc(p_session_epoch)
       OR p_directive_id IS NULL
       OR uuid_extract_version(p_directive_id) IS DISTINCT FROM 7
       OR p_directive_revision IS NULL
       OR p_directive_revision < 1
       OR p_directive_revision > 18446744073709551615
       OR p_directive_revision <> trunc(p_directive_revision)
       OR p_ack_message_id IS NULL
       OR uuid_extract_version(p_ack_message_id) IS DISTINCT FROM 7
       OR p_ack_operation_digest IS NULL
       OR octet_length(p_ack_operation_digest) <> 32
       OR p_status IS NULL
       OR p_status NOT IN ('APPLIED', 'REJECTED', 'SUPERSEDED', 'EXPIRED')
    THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text;
        RETURN;
    END IF;

    PERFORM pg_advisory_xact_lock(
        hashtextextended(p_control_request_id::text, 28)
    );

    SELECT request.*
    INTO request_row
    FROM engram.sync_control_requests AS request
    WHERE request.tenant_id = trusted_tenant_id
      AND request.site_id = trusted_site_id
      AND request.control_request_id = p_control_request_id
      AND request.purpose = trusted_purpose
      AND request.purpose_scope = ARRAY[trusted_purpose]
      AND pg_xact_status(request.xmin::text::xid8) = 'committed';

    SELECT outcome.*
    INTO dispatched
    FROM engram.sync_control_outcomes AS outcome
    WHERE outcome.tenant_id = request_row.tenant_id
      AND outcome.site_id = request_row.site_id
      AND outcome.robot_id = request_row.robot_id
      AND outcome.robot_boot_id = request_row.robot_boot_id
      AND outcome.control_request_id = request_row.control_request_id
      AND outcome.purpose = request_row.purpose
      AND outcome.status = 'DISPATCHED'
      AND outcome.session_id = p_session_id
      AND outcome.session_epoch = p_session_epoch
      AND outcome.directive_id = p_directive_id
      AND outcome.directive_revision = p_directive_revision
      AND pg_xact_status(outcome.xmin::text::xid8) = 'committed';

    IF request_row.control_request_id IS NULL OR NOT FOUND THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text;
        RETURN;
    END IF;

    SELECT outcome.*
    INTO existing_terminal
    FROM engram.sync_control_outcomes AS outcome
    WHERE outcome.tenant_id = request_row.tenant_id
      AND outcome.site_id = request_row.site_id
      AND outcome.robot_id = request_row.robot_id
      AND outcome.robot_boot_id = request_row.robot_boot_id
      AND outcome.control_request_id = request_row.control_request_id
      AND outcome.purpose = request_row.purpose
      AND outcome.status IN (
          'APPLIED', 'REJECTED', 'SUPERSEDED', 'EXPIRED', 'UNSUPPORTED'
      )
    ORDER BY outcome.observed_at DESC, outcome.outcome_id DESC
    LIMIT 1;

    IF FOUND THEN
        SELECT pg_xact_status(outcome.xmin::text::xid8)
        INTO existing_terminal_commit_status
        FROM engram.sync_control_outcomes AS outcome
        WHERE outcome.outcome_id = existing_terminal.outcome_id;
    END IF;

    reason_code_value := CASE WHEN p_status = 'REJECTED'
        THEN 'EDGE_REJECTED'
        ELSE NULL
    END;

    IF FOUND THEN
        IF existing_terminal_commit_status IS DISTINCT FROM 'committed' THEN
            RETURN QUERY SELECT
                'PENDING_COMMIT'::text,
                NULL::uuid,
                request_row.control_request_id,
                NULL::text;
        ELSIF existing_terminal.session_id = p_session_id
           AND existing_terminal.session_epoch = p_session_epoch
           AND existing_terminal.directive_id = p_directive_id
           AND existing_terminal.directive_revision = p_directive_revision
           AND existing_terminal.ack_message_id = p_ack_message_id
           AND existing_terminal.ack_operation_digest = p_ack_operation_digest
           AND existing_terminal.status = p_status
           AND existing_terminal.reason_code IS NOT DISTINCT FROM reason_code_value
        THEN
            RETURN QUERY SELECT
                'EXACT_REPLAY'::text,
                existing_terminal.outcome_id,
                request_row.control_request_id,
                existing_terminal.status;
        ELSE
            RETURN QUERY SELECT
                'IDEMPOTENCY_CONFLICT'::text,
                existing_terminal.outcome_id,
                request_row.control_request_id,
                existing_terminal.status;
        END IF;
        RETURN;
    END IF;

    generated_outcome_id := uuidv7();
    observed_at_value := date_trunc('milliseconds', clock_timestamp());
    BEGIN
        INSERT INTO engram.sync_control_outcomes (
            outcome_id,
            tenant_id,
            site_id,
            robot_id,
            robot_boot_id,
            control_request_id,
            trace_id,
            status,
            observed_at,
            session_id,
            session_epoch,
            directive_id,
            directive_revision,
            ack_message_id,
            ack_operation_digest,
            reason_code,
            purpose,
            purpose_scope
        ) VALUES (
            generated_outcome_id,
            request_row.tenant_id,
            request_row.site_id,
            request_row.robot_id,
            request_row.robot_boot_id,
            request_row.control_request_id,
            request_row.trace_id,
            p_status,
            observed_at_value,
            p_session_id,
            p_session_epoch,
            p_directive_id,
            p_directive_revision,
            p_ack_message_id,
            p_ack_operation_digest,
            reason_code_value,
            request_row.purpose,
            request_row.purpose_scope
        );
    EXCEPTION
        WHEN unique_violation THEN
            GET STACKED DIAGNOSTICS conflict_constraint = CONSTRAINT_NAME;
            IF conflict_constraint IS DISTINCT FROM
               'sync_control_outcomes_ack_message_idx' THEN
                RAISE;
            END IF;
            RETURN QUERY SELECT
                'IDEMPOTENCY_CONFLICT'::text,
                NULL::uuid,
                request_row.control_request_id,
                NULL::text;
            RETURN;
    END;

    RETURN QUERY SELECT
        'CREATED'::text,
        generated_outcome_id,
        request_row.control_request_id,
        p_status;
END
$$;


ALTER FUNCTION engram.record_sync_pause_ack(p_control_request_id uuid, p_session_id uuid, p_session_epoch numeric, p_directive_id uuid, p_directive_revision numeric, p_ack_message_id uuid, p_ack_operation_digest bytea, p_status text) OWNER TO engram_owner;

--
-- Name: reject_immutable_column_rewrite(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.reject_immutable_column_rewrite() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    column_name text;
BEGIN
    FOREACH column_name IN ARRAY TG_ARGV
    LOOP
        IF to_jsonb(OLD) -> column_name IS DISTINCT FROM to_jsonb(NEW) -> column_name THEN
            RAISE EXCEPTION '% cannot rewrite immutable column %',
                TG_TABLE_SCHEMA || '.' || TG_TABLE_NAME,
                column_name
                USING ERRCODE = '55000';
        END IF;
    END LOOP;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.reject_immutable_column_rewrite() OWNER TO engram_owner;

--
-- Name: reject_immutable_mutation(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.reject_immutable_mutation() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    RAISE EXCEPTION '% is append-only; % is forbidden',
        TG_TABLE_SCHEMA || '.' || TG_TABLE_NAME,
        TG_OP
        USING ERRCODE = '55000';
END
$$;


ALTER FUNCTION engram.reject_immutable_mutation() OWNER TO engram_owner;

--
-- Name: reject_v1_belief_current_delete(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.reject_v1_belief_current_delete() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    IF OLD.belief_contract_version = 1 THEN
        RAISE EXCEPTION 'v1 current Beliefs are superseded, never deleted'
            USING ERRCODE = '55000';
    END IF;
    RETURN OLD;
END
$$;


ALTER FUNCTION engram.reject_v1_belief_current_delete() OWNER TO engram_owner;

--
-- Name: reject_v1_belief_key_projection_rewrite(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.reject_v1_belief_key_projection_rewrite() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    IF OLD.belief_contract_version IS DISTINCT FROM NEW.belief_contract_version THEN
        RAISE EXCEPTION 'Belief contract version is immutable'
            USING ERRCODE = '55000';
    END IF;

    -- An unchanged output is handled before persistence. Every application
    -- update therefore represents a new immutable history revision and must
    -- move the current projection strictly forward.
    IF current_user = 'engram_app'
       AND OLD.belief_contract_version = 1
       AND NEW.projection_revision <= OLD.projection_revision THEN
        RAISE EXCEPTION 'v1 current Belief revision must advance'
            USING ERRCODE = '55000';
    END IF;

    -- Changed inputs may be reprojected at the same evaluation instant, but a
    -- current v1 Belief must never move its authoritative world-time target
    -- backwards.
    IF current_user = 'engram_app'
       AND OLD.belief_contract_version = 1
       AND (NEW.evaluated_at_seconds, NEW.evaluated_at_nanos)
            < (OLD.evaluated_at_seconds, OLD.evaluated_at_nanos) THEN
        RAISE EXCEPTION 'v1 current Belief evaluation time cannot regress'
            USING ERRCODE = '55000';
    END IF;

    IF OLD.belief_contract_version = 1
       AND (
            OLD.stable_belief_key_bytes IS DISTINCT FROM NEW.stable_belief_key_bytes
            OR OLD.stable_belief_key_sha256 IS DISTINCT FROM NEW.stable_belief_key_sha256
            OR OLD.organization_scope_id IS DISTINCT FROM NEW.organization_scope_id
            OR OLD.household_scope_id IS DISTINCT FROM NEW.household_scope_id
            OR OLD.user_scope_id IS DISTINCT FROM NEW.user_scope_id
            OR OLD.robot_scope_id IS DISTINCT FROM NEW.robot_scope_id
            OR OLD.task_scope_id IS DISTINCT FROM NEW.task_scope_id
            OR OLD.purpose_scope IS DISTINCT FROM NEW.purpose_scope
            OR OLD.visibility_groups IS DISTINCT FROM NEW.visibility_groups
            OR OLD.projection_profile IS DISTINCT FROM NEW.projection_profile
            OR OLD.scope_time IS DISTINCT FROM NEW.scope_time
            OR OLD.scope_valid_from_seconds IS DISTINCT FROM NEW.scope_valid_from_seconds
            OR OLD.scope_valid_from_nanos IS DISTINCT FROM NEW.scope_valid_from_nanos
            OR OLD.scope_valid_until_seconds IS DISTINCT FROM NEW.scope_valid_until_seconds
            OR OLD.scope_valid_until_nanos IS DISTINCT FROM NEW.scope_valid_until_nanos
            OR OLD.privacy_class IS DISTINCT FROM NEW.privacy_class
       ) THEN
        RAISE EXCEPTION 'v1 Belief key and Scope projections are immutable'
            USING ERRCODE = '55000';
    END IF;

    RETURN NEW;
END
$$;


ALTER FUNCTION engram.reject_v1_belief_key_projection_rewrite() OWNER TO engram_owner;

--
-- Name: require_belief_lineage_source_v1(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.require_belief_lineage_source_v1() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    lineage_parent_visible boolean := TRUE;
BEGIN
    IF TG_TABLE_NAME = 'belief_current_claims' THEN
        SELECT EXISTS (
            SELECT 1
            FROM engram.beliefs_current AS parent_belief
            WHERE parent_belief.tenant_id = NEW.tenant_id
              AND parent_belief.site_id = NEW.site_id
              AND parent_belief.belief_id = NEW.belief_id
              AND parent_belief.belief_contract_version = NEW.belief_contract_version
        ) INTO lineage_parent_visible;
    ELSIF TG_TABLE_NAME = 'belief_history_claims' THEN
        SELECT EXISTS (
            SELECT 1
            FROM engram.belief_history AS parent_history
            WHERE parent_history.tenant_id = NEW.tenant_id
              AND parent_history.site_id = NEW.site_id
              AND parent_history.belief_history_id = NEW.belief_history_id
              AND parent_history.belief_contract_version = NEW.belief_contract_version
        ) INTO lineage_parent_visible;
    END IF;

    IF NOT lineage_parent_visible THEN
        RAISE EXCEPTION 'Belief lineage parent is unavailable'
            USING ERRCODE = '23503';
    END IF;

    IF TG_TABLE_NAME IN (
        'belief_current_claims',
        'belief_history_claims',
        'belief_current_unresolved_claims',
        'belief_history_unresolved_claims'
    ) THEN
        IF NEW.belief_contract_version = 1
           AND NOT EXISTS (
               SELECT 1
               FROM engram.claims AS source_claim
               WHERE source_claim.tenant_id = NEW.tenant_id
                 AND source_claim.site_id = NEW.site_id
                 AND source_claim.claim_id = NEW.claim_id
                 AND source_claim.claim_contract_version = 1
           ) THEN
            RAISE EXCEPTION 'v1 Belief lineage requires a canonical v1 Claim'
                USING ERRCODE = '23503';
        END IF;
    ELSIF TG_TABLE_NAME IN (
        'belief_current_claim_edges',
        'belief_history_claim_edges'
    ) THEN
        IF NOT EXISTS (
            SELECT 1
            FROM engram.claim_edges AS source_edge
            WHERE source_edge.tenant_id = NEW.tenant_id
              AND source_edge.site_id = NEW.site_id
              AND source_edge.edge_id = NEW.edge_id
              AND source_edge.claim_edge_contract_version = 1
        ) THEN
            RAISE EXCEPTION 'v1 Belief lineage requires a canonical v1 Claim edge'
                USING ERRCODE = '23503';
        END IF;
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.require_belief_lineage_source_v1() OWNER TO engram_owner;

--
-- Name: require_complete_mcap_catalog(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.require_complete_mcap_catalog() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    catalog engram.mcap_catalogs%ROWTYPE;
    observed_schema_count numeric(20, 0);
    observed_channel_count numeric(20, 0);
    observed_message_count numeric(20, 0);
    observed_metadata_count numeric(20, 0);
BEGIN
    SELECT * INTO catalog
    FROM engram.mcap_catalogs
    WHERE tenant_id = NEW.tenant_id
      AND site_id = NEW.site_id
      AND evidence_id = NEW.evidence_id;

    IF NOT FOUND THEN
        RAISE EXCEPTION 'MCAP catalog publication has no parent'
            USING ERRCODE = '23503';
    END IF;

    SELECT count(*) INTO observed_schema_count
    FROM engram.mcap_schemas
    WHERE tenant_id = NEW.tenant_id
      AND site_id = NEW.site_id
      AND evidence_id = NEW.evidence_id;

    SELECT count(*) INTO observed_channel_count
    FROM engram.mcap_channels
    WHERE tenant_id = NEW.tenant_id
      AND site_id = NEW.site_id
      AND evidence_id = NEW.evidence_id;

    SELECT count(*) INTO observed_message_count
    FROM engram.mcap_messages
    WHERE tenant_id = NEW.tenant_id
      AND site_id = NEW.site_id
      AND evidence_id = NEW.evidence_id;

    SELECT count(*) INTO observed_metadata_count
    FROM engram.mcap_metadata_records
    WHERE tenant_id = NEW.tenant_id
      AND site_id = NEW.site_id
      AND evidence_id = NEW.evidence_id;

    IF observed_schema_count <> catalog.schema_count
       OR observed_channel_count <> catalog.channel_count
       OR observed_message_count <> catalog.message_count
       OR observed_metadata_count <> catalog.metadata_count
       OR EXISTS (
           SELECT 1 FROM engram.mcap_schemas
           WHERE tenant_id = NEW.tenant_id
             AND site_id = NEW.site_id
             AND evidence_id = NEW.evidence_id
             AND purpose_scope IS DISTINCT FROM catalog.purpose_scope
       )
       OR EXISTS (
           SELECT 1 FROM engram.mcap_channels
           WHERE tenant_id = NEW.tenant_id
             AND site_id = NEW.site_id
             AND evidence_id = NEW.evidence_id
             AND purpose_scope IS DISTINCT FROM catalog.purpose_scope
       )
       OR EXISTS (
           SELECT 1 FROM engram.mcap_messages
           WHERE tenant_id = NEW.tenant_id
             AND site_id = NEW.site_id
             AND evidence_id = NEW.evidence_id
             AND purpose_scope IS DISTINCT FROM catalog.purpose_scope
       )
       OR EXISTS (
           SELECT 1 FROM engram.mcap_metadata_records
           WHERE tenant_id = NEW.tenant_id
             AND site_id = NEW.site_id
             AND evidence_id = NEW.evidence_id
             AND purpose_scope IS DISTINCT FROM catalog.purpose_scope
       ) THEN
        RAISE EXCEPTION 'MCAP catalog publication is incomplete'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.require_complete_mcap_catalog() OWNER TO engram_owner;

--
-- Name: require_entity_merge_members_v2(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.require_entity_merge_members_v2() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    source_count bigint;
    evidence_count bigint;
    affected_claim_count bigint;
    current_claim_count bigint;
    mismatched_claim_count bigint;
    winner_candidate_count bigint;
    competing_candidate_count bigint;
    winner_probability double precision;
    hypothesis_status text;
    hypothesis_merge_threshold double precision;
    hypothesis_merge_tolerance double precision;
    observed_entity_id uuid;
    observation_event_id uuid;
    source_entity_id uuid;
    source_target_entity_id uuid;
    source_prior_status text;
    source_projection_status text;
    source_projection_target_id uuid;
    source_projection_merge_id uuid;
    target_projection_status text;
    target_projection_target_id uuid;
    target_projection_merge_id uuid;
    outcome_kind text;
    outcome_hypothesis_id uuid;
    outcome_event_id uuid;
    outcome_actor_id uuid;
    outcome_selected_entity_id uuid;
    outcome_selected_probability double precision;
    outcome_merge_id uuid;
    resolution_outcome_count bigint;
BEGIN
    IF current_setting('transaction_isolation') <> 'read committed' THEN
        RAISE EXCEPTION
            'entity merge guard requires read committed isolation'
            USING ERRCODE = '25001';
    END IF;
    PERFORM pg_advisory_xact_lock(
        hashtextextended(NEW.source_hypothesis_id::text, 0)
    );

    SELECT
        hypothesis.status,
        hypothesis.automatic_merge_threshold,
        hypothesis.automatic_merge_tolerance,
        hypothesis.observed_entity_id,
        hypothesis.observation_event_id
    INTO
        hypothesis_status,
        hypothesis_merge_threshold,
        hypothesis_merge_tolerance,
        observed_entity_id,
        observation_event_id
    FROM engram.identity_hypotheses AS hypothesis
    WHERE hypothesis.tenant_id = NEW.tenant_id
      AND hypothesis.site_id = NEW.site_id
      AND hypothesis.hypothesis_id = NEW.source_hypothesis_id;

    SELECT count(*), max(candidate.probability)
    INTO winner_candidate_count, winner_probability
    FROM engram.identity_hypothesis_candidates AS candidate
    WHERE candidate.tenant_id = NEW.tenant_id
      AND candidate.site_id = NEW.site_id
      AND candidate.hypothesis_id = NEW.source_hypothesis_id
      AND candidate.candidate_entity_id = NEW.target_entity_id
      AND NOT candidate.new_entity;

    SELECT count(*)
    INTO competing_candidate_count
    FROM engram.identity_hypothesis_candidates AS candidate
    WHERE candidate.tenant_id = NEW.tenant_id
      AND candidate.site_id = NEW.site_id
      AND candidate.hypothesis_id = NEW.source_hypothesis_id
      AND (
          candidate.candidate_entity_id IS DISTINCT FROM NEW.target_entity_id
          OR candidate.new_entity
      )
      AND NEW.automatic_merge_tolerance IS NOT NULL
      AND (
          candidate.probability > winner_probability
          OR abs(candidate.probability - winner_probability)
                <= NEW.automatic_merge_tolerance
      );

    SELECT count(*) INTO source_count
    FROM engram.entity_merge_sources AS source
    WHERE source.tenant_id = NEW.tenant_id
      AND source.site_id = NEW.site_id
      AND source.merge_id = NEW.merge_id;
    SELECT source.source_entity_id, source.target_entity_id, source.prior_status::text
    INTO source_entity_id, source_target_entity_id, source_prior_status
    FROM engram.entity_merge_sources AS source
    WHERE source.tenant_id = NEW.tenant_id
      AND source.site_id = NEW.site_id
      AND source.merge_id = NEW.merge_id
    ORDER BY source.source_entity_id
    LIMIT 1;
    SELECT count(*) INTO evidence_count
    FROM engram.entity_merge_evidence_segments AS evidence
    WHERE evidence.tenant_id = NEW.tenant_id
      AND evidence.site_id = NEW.site_id
      AND evidence.merge_id = NEW.merge_id;
    SELECT count(*) INTO affected_claim_count
    FROM engram.entity_merge_affected_claims AS claim
    WHERE claim.tenant_id = NEW.tenant_id
      AND claim.site_id = NEW.site_id
      AND claim.merge_id = NEW.merge_id;

    SELECT entity.status::text, entity.merge_target_entity_id, entity.current_merge_id
    INTO source_projection_status, source_projection_target_id, source_projection_merge_id
    FROM engram.entities AS entity
    WHERE entity.tenant_id = NEW.tenant_id
      AND entity.site_id = NEW.site_id
      AND entity.entity_id = source_entity_id;
    SELECT entity.status::text, entity.merge_target_entity_id, entity.current_merge_id
    INTO target_projection_status, target_projection_target_id, target_projection_merge_id
    FROM engram.entities AS entity
    WHERE entity.tenant_id = NEW.tenant_id
      AND entity.site_id = NEW.site_id
      AND entity.entity_id = NEW.target_entity_id;

    SELECT count(*) INTO current_claim_count
    FROM engram.claims AS claim
    WHERE claim.tenant_id = NEW.tenant_id
      AND claim.site_id = NEW.site_id
      AND (
          claim.subject_entity_id = source_entity_id
          OR claim.object_entity_id = source_entity_id
      )
      AND engram.context_matches(claim.tenant_id, claim.site_id, claim.purpose_scope);
    SELECT count(*) INTO mismatched_claim_count
    FROM engram.entity_merge_affected_claims AS affected
    JOIN engram.claims AS claim
      ON claim.tenant_id = affected.tenant_id
     AND claim.site_id = affected.site_id
     AND claim.claim_id = affected.claim_id
    WHERE affected.tenant_id = NEW.tenant_id
      AND affected.site_id = NEW.site_id
      AND affected.merge_id = NEW.merge_id
      AND claim.subject_entity_id <> source_entity_id
      AND claim.object_entity_id IS DISTINCT FROM source_entity_id;

    SELECT count(*)
    INTO resolution_outcome_count
    FROM engram.identity_resolution_outcomes AS outcome
    WHERE outcome.tenant_id = NEW.tenant_id
      AND outcome.site_id = NEW.site_id
      AND outcome.hypothesis_id = NEW.source_hypothesis_id;

    IF NEW.resolution_id IS NOT NULL THEN
        SELECT
            outcome.outcome,
            outcome.hypothesis_id,
            outcome.resolution_event_id,
            outcome.actor_id,
            outcome.selected_entity_id,
            outcome.selected_probability,
            outcome.merge_id
        INTO
            outcome_kind,
            outcome_hypothesis_id,
            outcome_event_id,
            outcome_actor_id,
            outcome_selected_entity_id,
            outcome_selected_probability,
            outcome_merge_id
        FROM engram.identity_resolution_outcomes AS outcome
        WHERE outcome.tenant_id = NEW.tenant_id
          AND outcome.site_id = NEW.site_id
          AND outcome.resolution_id = NEW.resolution_id;
    END IF;

    IF source_count <> NEW.expected_source_count
        OR evidence_count <> NEW.expected_evidence_segment_count
        OR affected_claim_count <> NEW.expected_affected_claim_count
        OR hypothesis_status <> 'UNRESOLVED'
        OR observation_event_id = NEW.source_event_id
        OR winner_candidate_count <> 1
        OR source_entity_id IS DISTINCT FROM observed_entity_id
        OR source_target_entity_id IS DISTINCT FROM NEW.target_entity_id
        OR source_prior_status IS DISTINCT FROM 'UNRESOLVED'
        OR source_projection_status IS DISTINCT FROM 'MERGED'
        OR source_projection_target_id IS DISTINCT FROM NEW.target_entity_id
        OR source_projection_merge_id IS DISTINCT FROM NEW.merge_id
        OR target_projection_status IS DISTINCT FROM 'ACTIVE'
        OR target_projection_target_id IS NOT NULL
        OR target_projection_merge_id IS NOT NULL
        OR current_claim_count <> NEW.expected_affected_claim_count
        OR mismatched_claim_count <> 0
        OR (
            NEW.decision_basis = 'AUTOMATIC'
            AND (
                resolution_outcome_count <> 0
                OR hypothesis_merge_threshold IS DISTINCT FROM NEW.merge_threshold
                OR hypothesis_merge_tolerance
                    IS DISTINCT FROM NEW.automatic_merge_tolerance
                OR winner_probability < NEW.merge_threshold
                OR abs(NEW.confidence - winner_probability)
                    > NEW.automatic_merge_tolerance
                OR competing_candidate_count <> 0
            )
        )
        OR (
            NEW.decision_basis = 'HUMAN'
            AND (
                resolution_outcome_count <> 1
                OR outcome_kind IS DISTINCT FROM 'MERGE_EXISTING_ENTITY'
                OR outcome_hypothesis_id IS DISTINCT FROM NEW.source_hypothesis_id
                OR outcome_event_id IS DISTINCT FROM NEW.source_event_id
                OR outcome_actor_id IS DISTINCT FROM NEW.actor_id
                OR outcome_selected_entity_id IS DISTINCT FROM NEW.target_entity_id
                OR outcome_selected_probability IS DISTINCT FROM NEW.confidence
                OR outcome_merge_id IS DISTINCT FROM NEW.merge_id
            )
        )
    THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.require_entity_merge_members_v2() OWNER TO engram_owner;

--
-- Name: require_entity_split_members(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.require_entity_split_members() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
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
$$;


ALTER FUNCTION engram.require_entity_split_members() OWNER TO engram_owner;

--
-- Name: require_exact_evidence_upload_parent(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.require_exact_evidence_upload_parent() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM engram.evidence_objects AS object
        WHERE object.tenant_id = NEW.tenant_id
          AND object.site_id = NEW.site_id
          AND object.evidence_id = NEW.evidence_id
          AND object.kind = NEW.evidence_kind
          AND object.mime_type = NEW.mime_type
          AND object.byte_size = NEW.evidence_byte_size
          AND object.sha256 = NEW.evidence_sha256
          AND object.created_at = NEW.source_created_at
          AND object.encrypted = NEW.encrypted
          AND object.key_reference IS NOT DISTINCT FROM NEW.key_reference
          AND object.retention_class = NEW.retention_class
          AND object.privacy_class = NEW.privacy_class
          AND object.source_actor_id = NEW.source_actor_id
    ) THEN
        RAISE EXCEPTION 'Evidence upload ticket requires its exact existing parent'
            USING ERRCODE = '23503';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.require_exact_evidence_upload_parent() OWNER TO engram_owner;

--
-- Name: require_generic_projection_event(uuid, uuid, uuid, text, uuid); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.require_generic_projection_event(event_id_to_check uuid, tenant_to_check uuid, site_to_check uuid, purpose_to_check text, historical_claim_id uuid DEFAULT NULL::uuid) RETURNS void
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE source_type text; source_purposes text[]; admission_purposes text[];
    source_actor uuid; source_recorded_at timestamptz; source_wire bytea; source_policy bytea;
BEGIN
    SELECT event.event_type, event.purpose_scope, admission.purpose_scope,
        event.source_actor_id, admission_clock.enqueued_at, admission.protobuf, policy.exact_policy
    INTO source_type, source_purposes, admission_purposes, source_actor,
        source_recorded_at, source_wire, source_policy
    FROM engram.events AS event
    LEFT JOIN engram.event_admission_records AS admission
      ON admission.tenant_id = event.tenant_id AND admission.site_id = event.site_id
     AND admission.event_id = event.event_id
    LEFT JOIN engram.site_event_local_policy AS policy ON policy.tenant_id = admission.tenant_id
      AND policy.site_id = admission.site_id AND policy.policy_snapshot_sha256 = admission.policy_snapshot_sha256
    LEFT JOIN engram.event_projection_outbox AS admission_clock
      ON admission_clock.tenant_id = admission.tenant_id AND admission_clock.site_id = admission.site_id
     AND admission_clock.event_id = admission.event_id
    WHERE event.tenant_id = tenant_to_check AND event.site_id = site_to_check
      AND event.event_id = event_id_to_check;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    IF NOT ('*' = ANY(source_purposes) OR purpose_to_check = ANY(source_purposes)) THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    IF source_wire IS NULL THEN
        -- Historical compatibility only, never a modern admission/qualification
        -- receipt. The caller cannot assert age: an immutable actual v0 Claim
        -- must already bind this exact source. New v0 writes are forbidden by 0011.
        IF NOT EXISTS (SELECT 1 FROM engram.claims AS old_claim
            WHERE old_claim.tenant_id = tenant_to_check AND old_claim.site_id = site_to_check
              AND old_claim.claim_id = historical_claim_id AND old_claim.claim_contract_version = 0
              AND old_claim.source_event_id = event_id_to_check
              AND engram.context_matches(old_claim.tenant_id,old_claim.site_id,old_claim.purpose_scope))
            OR starts_with(source_type,'engram.homewalk.')
            OR EXISTS (SELECT 1 FROM engram.homewalk_source_admissions AS native
                WHERE native.tenant_id = tenant_to_check AND native.site_id = site_to_check
                  AND native.event_id = event_id_to_check)
            OR EXISTS (SELECT 1 FROM engram.homewalk_capability_grants AS capability
                WHERE capability.tenant_id = tenant_to_check AND capability.site_id = site_to_check
                  AND capability.actor_id = source_actor AND capability.source_role = 'CAPTURE') THEN
            RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
        END IF;
        RETURN;
    END IF;
    IF source_policy IS NULL OR source_recorded_at IS NULL
        OR NOT ('*' = ANY(admission_purposes) OR purpose_to_check = ANY(admission_purposes)) THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    IF starts_with(source_type, 'engram.homewalk.') OR EXISTS (
        SELECT 1 FROM engram.homewalk_source_admissions AS native
        JOIN engram.homewalk_capability_grants AS capability
          ON capability.tenant_id = native.tenant_id AND capability.site_id = native.site_id
         AND capability.grant_id = native.grant_id AND capability.purpose = native.purpose
         AND capability.profile_sha256 = native.profile_sha256
         AND capability.producer_namespace = native.producer_namespace
        WHERE native.tenant_id = tenant_to_check AND native.site_id = site_to_check
          AND native.event_id = event_id_to_check AND native.wire_sha256 = public.digest(source_wire,'sha256')
          AND capability.actor_id = source_actor
    ) THEN
        RAISE EXCEPTION 'generic projection requires source qualification' USING ERRCODE = 'P7501';
    END IF;
    -- This is ambiguity, not a claim that generic evidence was Homewalk-admitted.
    -- Historical grants are provenance: expiration/revocation cannot erase them.
    IF source_type = 'engram.evidence.image.observed' AND (
        source_purposes <> ARRAY[purpose_to_check] OR admission_purposes <> ARRAY[purpose_to_check]
        OR EXISTS (SELECT 1 FROM engram.homewalk_capability_grants AS capability
            WHERE capability.tenant_id = tenant_to_check AND capability.site_id = site_to_check
              AND capability.actor_id = source_actor AND capability.source_role = 'CAPTURE'
              AND capability.issued_at <= source_recorded_at)
        OR EXISTS (SELECT 1 FROM jsonb_array_elements(convert_from(source_policy,'UTF8')::jsonb -> 'sources') AS registration,
            jsonb_array_elements_text(registration -> 'allowed_event_types') AS registered_type
            WHERE registration ->> 'tenant_id' = replace(tenant_to_check::text,'-','')
              AND registration ->> 'site_id' = replace(site_to_check::text,'-','')
              AND registration ->> 'source_actor_id' = replace(source_actor::text,'-','')
              AND starts_with(registered_type,'engram.homewalk.'))
    ) THEN
        RAISE EXCEPTION 'generic projection source origin is ambiguous' USING ERRCODE = 'P7502';
    END IF;
END
$$;


ALTER FUNCTION engram.require_generic_projection_event(event_id_to_check uuid, tenant_to_check uuid, site_to_check uuid, purpose_to_check text, historical_claim_id uuid) OWNER TO engram_owner;

--
-- Name: require_generic_projection_sources(uuid); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.require_generic_projection_sources(anchor_id uuid) RETURNS void
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    anchor engram.claims%ROWTYPE;
    candidate engram.claims%ROWTYPE;
    relation engram.claim_edges%ROWTYPE;
    queue uuid[];
    visited uuid[] := ARRAY[]::uuid[];
    visited_edges uuid[] := ARRAY[]::uuid[];
    next_claim uuid;
    related_claim uuid;
BEGIN
    IF current_user <> 'engram_owner' THEN
        PERFORM engram.require_generic_projection_visibility();
    END IF;
    SELECT entry.* INTO anchor FROM engram.claims AS entry
    WHERE entry.claim_id = anchor_id
      AND engram.context_matches(entry.tenant_id, entry.site_id, entry.purpose_scope);
    IF NOT FOUND THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    -- The whole key is classified, including Claims not selected as support.
    IF current_user <> 'engram_owner' AND anchor.claim_contract_version = 0
        AND anchor.purpose_scope <> ARRAY[engram.current_purpose()] THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    SELECT array_agg(bounded.claim_id ORDER BY bounded.claim_id) INTO queue FROM (
        SELECT claim.claim_id FROM engram.claims AS claim
        WHERE claim.tenant_id = anchor.tenant_id AND claim.site_id = anchor.site_id
          AND claim.subject_entity_id = anchor.subject_entity_id AND claim.predicate = anchor.predicate
          AND ((anchor.claim_contract_version = 0 AND
                ('*' = ANY(anchor.purpose_scope) OR claim.purpose_scope <@ anchor.purpose_scope))
            OR (claim.claim_contract_version = 1 AND ROW(claim.organization_scope_id,claim.household_scope_id,claim.user_scope_id,
            claim.robot_scope_id,claim.task_scope_id,claim.purpose_scope,
            claim.scope_valid_from_seconds,claim.scope_valid_from_nanos,
            claim.scope_valid_until_seconds,claim.scope_valid_until_nanos,
            claim.visibility_groups,claim.privacy_class)
          IS NOT DISTINCT FROM ROW(anchor.organization_scope_id,anchor.household_scope_id,
            anchor.user_scope_id,anchor.robot_scope_id,anchor.task_scope_id,anchor.purpose_scope,
            anchor.scope_valid_from_seconds,anchor.scope_valid_from_nanos,
            anchor.scope_valid_until_seconds,anchor.scope_valid_until_nanos,
            anchor.visibility_groups,anchor.privacy_class)))
        ORDER BY claim.claim_id LIMIT 257
    ) AS bounded;
    IF cardinality(queue) > 256 THEN
        RAISE EXCEPTION 'generic projection origin exceeds bounded input' USING ERRCODE = 'P7504';
    END IF;
    WHILE cardinality(queue) > 0 LOOP
        next_claim := queue[1]; queue := queue[2:];
        IF next_claim = ANY(visited) THEN CONTINUE; END IF;
        visited := array_append(visited, next_claim);
        IF cardinality(visited) > 256 THEN
            RAISE EXCEPTION 'generic projection origin exceeds bounded input' USING ERRCODE = 'P7504';
        END IF;
        SELECT claim.* INTO candidate FROM engram.claims AS claim
        WHERE claim.tenant_id = anchor.tenant_id AND claim.site_id = anchor.site_id
          AND claim.claim_id = next_claim;
        IF NOT FOUND OR NOT engram.context_matches(candidate.tenant_id,candidate.site_id,candidate.purpose_scope) THEN
            RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
        END IF;
        PERFORM engram.require_generic_projection_event(candidate.source_event_id,
            anchor.tenant_id,anchor.site_id,engram.current_purpose(),
            CASE WHEN candidate.claim_contract_version = 0 THEN candidate.claim_id ELSE NULL END);
        FOR relation IN SELECT edge.* FROM engram.claim_edges AS edge
            WHERE edge.tenant_id = anchor.tenant_id AND edge.site_id = anchor.site_id
              AND ((edge.from_claim_id = next_claim AND
                  (edge.to_claim_id IS NULL OR edge.edge_kind <> 'SUPPORTS'))
                OR (edge.to_claim_id = next_claim AND edge.edge_kind IN
                    ('SUPPORTS','CONTRADICTS','SAME_PROPOSITION_AS')))
            ORDER BY edge.edge_id LIMIT 1025
        LOOP
            IF relation.claim_edge_contract_version <> 1 OR relation.edge_id IS NULL
                OR NOT engram.context_matches(relation.tenant_id,relation.site_id,relation.purpose_scope) THEN
                RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
            END IF;
            IF relation.edge_id = ANY(visited_edges) THEN CONTINUE; END IF;
            visited_edges := array_append(visited_edges, relation.edge_id);
            IF cardinality(visited_edges) > 1024 THEN
                RAISE EXCEPTION 'generic projection origin exceeds bounded input' USING ERRCODE = 'P7504';
            END IF;
            PERFORM engram.require_generic_projection_event(relation.source_event_id,
                anchor.tenant_id,anchor.site_id,engram.current_purpose());
            IF relation.target_event_id IS NOT NULL THEN
                PERFORM engram.require_generic_projection_event(relation.target_event_id,
                    anchor.tenant_id,anchor.site_id,engram.current_purpose());
            ELSE
                related_claim := CASE WHEN relation.from_claim_id = next_claim
                    THEN relation.to_claim_id ELSE relation.from_claim_id END;
                IF NOT related_claim = ANY(visited) AND NOT related_claim = ANY(queue) THEN
                    queue := array_append(queue,related_claim);
                    IF cardinality(visited) + cardinality(queue) > 256 THEN
                        RAISE EXCEPTION 'generic projection origin exceeds bounded input' USING ERRCODE = 'P7504';
                    END IF;
                END IF;
            END IF;
        END LOOP;
    END LOOP;
END
$$;


ALTER FUNCTION engram.require_generic_projection_sources(anchor_id uuid) OWNER TO engram_owner;

--
-- Name: require_generic_projection_visibility(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.require_generic_projection_visibility() RETURNS void
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE table_name text; relation_id oid; policy_count bigint; policies_match boolean;
BEGIN
    IF current_user NOT IN ('engram_app','engram_readonly') OR NOT EXISTS (
        SELECT 1 FROM pg_catalog.pg_roles WHERE rolname = current_user
          AND NOT rolsuper AND NOT rolbypassrls AND NOT rolinherit
    ) THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    FOREACH table_name IN ARRAY ARRAY['claims','claim_edges','events','event_admission_records',
        'event_projection_outbox','site_event_local_policy','homewalk_source_admissions',
        'homewalk_capability_grants','belief_history','belief_history_claims',
        'belief_history_replay_claims','belief_history_replay_claim_edges','belief_history_replay_validators']
    LOOP
        relation_id := to_regclass(format('engram.%I',table_name));
        IF relation_id IS NULL OR NOT has_table_privilege(current_user,relation_id,'SELECT')
            OR NOT row_security_active(relation_id)
            OR NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class WHERE oid = relation_id
                AND relrowsecurity AND relforcerowsecurity) THEN
            RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
        END IF;
        SELECT count(*), bool_and(
            (policy.polname = 'engram_context_guard' AND NOT policy.polpermissive
                AND pg_get_expr(policy.polqual,policy.polrelid)
                    = 'engram.context_matches(tenant_id, site_id, purpose_scope)')
            OR (policy.polname = current_user || '_operation' AND policy.polpermissive
                AND pg_get_expr(policy.polqual,policy.polrelid) = 'true'))
        INTO policy_count, policies_match FROM pg_catalog.pg_policy AS policy
        WHERE policy.polrelid = relation_id AND policy.polcmd IN ('r','*')
          AND EXISTS (SELECT 1 FROM unnest(policy.polroles) AS policy_role
              WHERE CASE WHEN policy_role = 0 THEN true
                    ELSE pg_has_role(current_user,policy_role,'USAGE') END);
        IF policy_count <> 2 OR policies_match IS DISTINCT FROM true THEN
            RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
        END IF;
    END LOOP;
END
$$;


ALTER FUNCTION engram.require_generic_projection_visibility() OWNER TO engram_owner;

--
-- Name: require_identity_hypothesis_candidates(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.require_identity_hypothesis_candidates() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    candidate_count bigint;
    evidence_count bigint;
    new_entity_count bigint;
    self_candidate_count bigint;
    probability_mass double precision;
BEGIN
    SELECT
        count(*),
        count(*) FILTER (WHERE candidate.new_entity),
        count(*) FILTER (
            WHERE candidate.candidate_entity_id = NEW.observed_entity_id
        ),
        COALESCE(sum(candidate.probability), 0.0)
    INTO
        candidate_count,
        new_entity_count,
        self_candidate_count,
        probability_mass
    FROM engram.identity_hypothesis_candidates AS candidate
    WHERE candidate.tenant_id = NEW.tenant_id
      AND candidate.site_id = NEW.site_id
      AND candidate.hypothesis_id = NEW.hypothesis_id;
    SELECT count(*)
    INTO evidence_count
    FROM engram.identity_hypothesis_evidence_segments AS evidence
    WHERE evidence.tenant_id = NEW.tenant_id
      AND evidence.site_id = NEW.site_id
      AND evidence.hypothesis_id = NEW.hypothesis_id;
    IF candidate_count <> NEW.expected_candidate_count
        OR evidence_count <> NEW.expected_evidence_segment_count
        OR new_entity_count <> 1
        OR self_candidate_count <> 0
        OR abs(probability_mass - 1.0) > NEW.probability_tolerance
    THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.require_identity_hypothesis_candidates() OWNER TO engram_owner;

--
-- Name: require_identity_resolution_outcome(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.require_identity_resolution_outcome() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    observed_entity_id uuid;
    observation_event_id uuid;
    candidate_probability double precision;
    projection_status text;
    projection_target_id uuid;
    projection_merge_id uuid;
    merge_hypothesis_id uuid;
    merge_event_id uuid;
    merge_actor_id uuid;
    merge_target_id uuid;
    merge_resolution_id uuid;
    merge_decision_basis text;
    merge_confidence double precision;
    hypothesis_merge_count bigint;
BEGIN
    IF current_setting('transaction_isolation') <> 'read committed' THEN
        RAISE EXCEPTION
            'identity resolution guard requires read committed isolation'
            USING ERRCODE = '25001';
    END IF;
    PERFORM pg_advisory_xact_lock(
        hashtextextended(NEW.hypothesis_id::text, 0)
    );

    SELECT hypothesis.observed_entity_id, hypothesis.observation_event_id
    INTO observed_entity_id, observation_event_id
    FROM engram.identity_hypotheses AS hypothesis
    WHERE hypothesis.tenant_id = NEW.tenant_id
      AND hypothesis.site_id = NEW.site_id
      AND hypothesis.hypothesis_id = NEW.hypothesis_id
      AND hypothesis.status = 'UNRESOLVED';

    IF NEW.outcome = 'CONFIRM_NEW_ENTITY' THEN
        SELECT candidate.probability
        INTO candidate_probability
        FROM engram.identity_hypothesis_candidates AS candidate
        WHERE candidate.tenant_id = NEW.tenant_id
          AND candidate.site_id = NEW.site_id
          AND candidate.hypothesis_id = NEW.hypothesis_id
          AND candidate.new_entity
          AND candidate.candidate_entity_id IS NULL;
    ELSIF NEW.outcome = 'MERGE_EXISTING_ENTITY' THEN
        SELECT candidate.probability
        INTO candidate_probability
        FROM engram.identity_hypothesis_candidates AS candidate
        WHERE candidate.tenant_id = NEW.tenant_id
          AND candidate.site_id = NEW.site_id
          AND candidate.hypothesis_id = NEW.hypothesis_id
          AND NOT candidate.new_entity
          AND candidate.candidate_entity_id = NEW.selected_entity_id;
    END IF;

    SELECT entity.status::text, entity.merge_target_entity_id, entity.current_merge_id
    INTO projection_status, projection_target_id, projection_merge_id
    FROM engram.entities AS entity
    WHERE entity.tenant_id = NEW.tenant_id
      AND entity.site_id = NEW.site_id
      AND entity.entity_id = observed_entity_id;

    SELECT count(*)
    INTO hypothesis_merge_count
    FROM engram.entity_merges AS merge
    WHERE merge.tenant_id = NEW.tenant_id
      AND merge.site_id = NEW.site_id
      AND merge.source_hypothesis_id = NEW.hypothesis_id;

    IF NEW.merge_id IS NOT NULL THEN
        SELECT
            merge.source_hypothesis_id,
            merge.source_event_id,
            merge.actor_id,
            merge.target_entity_id,
            merge.resolution_id,
            merge.decision_basis,
            merge.confidence
        INTO
            merge_hypothesis_id,
            merge_event_id,
            merge_actor_id,
            merge_target_id,
            merge_resolution_id,
            merge_decision_basis,
            merge_confidence
        FROM engram.entity_merges AS merge
        WHERE merge.tenant_id = NEW.tenant_id
          AND merge.site_id = NEW.site_id
          AND merge.merge_id = NEW.merge_id;
    END IF;

    IF observed_entity_id IS NULL
        OR NEW.resolution_event_id = observation_event_id
        OR (
            NEW.outcome IN ('REMAIN_UNRESOLVED', 'CONFIRM_NEW_ENTITY')
            AND hypothesis_merge_count <> 0
        )
        OR (
            NEW.outcome = 'REMAIN_UNRESOLVED'
            AND (
                projection_status IS DISTINCT FROM 'UNRESOLVED'
                OR projection_target_id IS NOT NULL
                OR projection_merge_id IS NOT NULL
            )
        )
        OR (
            NEW.outcome = 'CONFIRM_NEW_ENTITY'
            AND (
                candidate_probability IS NULL
                OR NEW.selected_probability IS DISTINCT FROM candidate_probability
                OR projection_status IS DISTINCT FROM 'ACTIVE'
                OR projection_target_id IS NOT NULL
                OR projection_merge_id IS NOT NULL
            )
        )
        OR (
            NEW.outcome = 'MERGE_EXISTING_ENTITY'
            AND (
                candidate_probability IS NULL
                OR NEW.selected_probability IS DISTINCT FROM candidate_probability
                OR projection_status IS DISTINCT FROM 'MERGED'
                OR projection_target_id IS DISTINCT FROM NEW.selected_entity_id
                OR projection_merge_id IS DISTINCT FROM NEW.merge_id
                OR merge_hypothesis_id IS DISTINCT FROM NEW.hypothesis_id
                OR merge_event_id IS DISTINCT FROM NEW.resolution_event_id
                OR merge_actor_id IS DISTINCT FROM NEW.actor_id
                OR merge_target_id IS DISTINCT FROM NEW.selected_entity_id
                OR merge_resolution_id IS DISTINCT FROM NEW.resolution_id
                OR merge_decision_basis IS DISTINCT FROM 'HUMAN'
                OR merge_confidence IS DISTINCT FROM NEW.selected_probability
            )
        )
    THEN
        RAISE EXCEPTION 'identity resolution invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.require_identity_resolution_outcome() OWNER TO engram_owner;

--
-- Name: require_image_correction_audit_visibility(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.require_image_correction_audit_visibility() RETURNS void
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE relation_name text; relation_id oid; policy_count bigint; policies_match boolean;
BEGIN
    FOREACH relation_name IN ARRAY ARRAY['memory_correction_audit','claims','claim_edges'] LOOP
    relation_id := to_regclass('engram.'||relation_name);
    IF current_user <> 'engram_app' OR NOT EXISTS (
        SELECT 1 FROM pg_catalog.pg_roles WHERE rolname=current_user
            AND NOT rolsuper AND NOT rolbypassrls AND NOT rolinherit)
        OR NOT has_table_privilege(current_user,relation_id,'SELECT')
        OR NOT row_security_active(relation_id)
        OR NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class WHERE oid=relation_id
            AND relrowsecurity AND relforcerowsecurity)
    THEN RAISE EXCEPTION 'image teaching history unavailable' USING ERRCODE='P7505'; END IF;
    SELECT count(*), bool_and(
        (polname='engram_context_guard' AND NOT polpermissive
            AND pg_get_expr(polqual,polrelid)='engram.context_matches(tenant_id, site_id, purpose_scope)')
        OR (polname='engram_app_operation' AND polpermissive AND pg_get_expr(polqual,polrelid)='true'))
    INTO policy_count,policies_match FROM pg_catalog.pg_policy
    WHERE polrelid=relation_id AND polcmd IN ('r','*') AND EXISTS (
        SELECT 1 FROM unnest(polroles) AS policy_role WHERE CASE WHEN policy_role=0 THEN true
            ELSE pg_has_role(current_user,policy_role,'USAGE') END);
    IF policy_count<>2 OR policies_match IS DISTINCT FROM true THEN
        RAISE EXCEPTION 'image teaching history unavailable' USING ERRCODE='P7505';
    END IF;
    END LOOP;
END
$$;


ALTER FUNCTION engram.require_image_correction_audit_visibility() OWNER TO engram_owner;

--
-- Name: require_image_teaching_history(uuid, uuid, text); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.require_image_teaching_history(p_tenant uuid, p_site uuid, p_purpose text) RETURNS boolean
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    PERFORM engram.require_image_correction_audit_visibility();
    PERFORM engram.lock_image_teaching_history(p_tenant,p_site,p_purpose,false);
    -- RLS can run before the caller's name/ID predicate. Check protocol support
    -- only for selected roots in the reader, never for unrelated scanned rows.
    -- Frozen readers reject CORRECTS in their subsequent canonical lineage read;
    -- READ COMMITTED plus this shared latch orders it after a waiting correction.
    RETURN true;
END
$$;


ALTER FUNCTION engram.require_image_teaching_history(p_tenant uuid, p_site uuid, p_purpose text) OWNER TO engram_owner;

--
-- Name: require_site_event_admission(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.require_site_event_admission() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
BEGIN
    IF current_user = 'engram_app'
       AND NOT EXISTS (
           SELECT 1
           FROM engram.event_admission_records AS admission
           WHERE admission.tenant_id = NEW.tenant_id
             AND admission.site_id = NEW.site_id
             AND admission.event_id = NEW.event_id
       ) THEN
        RAISE EXCEPTION 'new site event requires an admission record'
            USING ERRCODE = '23503';
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.require_site_event_admission() OWNER TO engram_owner;

--
-- Name: stamp_belief_history_recorded_at(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.stamp_belief_history_recorded_at() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    recorded_clock timestamptz;
    recorded_epoch numeric;
BEGIN
    IF NEW.belief_contract_version = 1 THEN
        recorded_clock := clock_timestamp();
        recorded_epoch := extract(epoch FROM recorded_clock);
        NEW.recorded_at := recorded_clock;
        NEW.recorded_at_seconds := floor(recorded_epoch)::bigint;
        NEW.recorded_at_nanos := (
            (recorded_epoch - floor(recorded_epoch)) * 1000000000
        )::integer;
    END IF;
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.stamp_belief_history_recorded_at() OWNER TO engram_owner;

--
-- Name: stamp_homewalk_model_recorded_at(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.stamp_homewalk_model_recorded_at() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'engram'
    AS $$
BEGIN
    NEW.recorded_at := clock_timestamp();
    RETURN NEW;
END
$$;


ALTER FUNCTION engram.stamp_homewalk_model_recorded_at() OWNER TO engram_owner;

--
-- Name: sync_control_request_hash(uuid, uuid, uuid, uuid, uuid, uuid, bytea, text, text, text, timestamp with time zone, timestamp with time zone, text, uuid, text); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.sync_control_request_hash(request_control_request_id uuid, request_tenant_id uuid, request_site_id uuid, request_robot_id uuid, request_robot_boot_id uuid, request_requested_by uuid, request_trace_id bytea, request_lane text, request_command_type text, request_reason text, request_requested_at timestamp with time zone, request_expires_at timestamp with time zone, request_authorization_profile text, request_audit_event_id uuid, request_purpose text) RETURNS bytea
    LANGUAGE sql IMMUTABLE PARALLEL SAFE
    SET search_path TO 'pg_catalog', 'public'
    RETURN public.digest(convert_to((jsonb_build_array('engram.sync-control-request/v1', (request_control_request_id)::text, (request_tenant_id)::text, (request_site_id)::text, (request_robot_id)::text, (request_robot_boot_id)::text, (request_requested_by)::text, encode(request_trace_id, 'hex'::text), request_lane, request_command_type, request_reason, (EXTRACT(epoch FROM request_requested_at))::text, (EXTRACT(epoch FROM request_expires_at))::text, request_authorization_profile, (request_audit_event_id)::text, request_purpose))::text, 'UTF8'::name), 'sha256'::text);


ALTER FUNCTION engram.sync_control_request_hash(request_control_request_id uuid, request_tenant_id uuid, request_site_id uuid, request_robot_id uuid, request_robot_boot_id uuid, request_requested_by uuid, request_trace_id bytea, request_lane text, request_command_type text, request_reason text, request_requested_at timestamp with time zone, request_expires_at timestamp with time zone, request_authorization_profile text, request_audit_event_id uuid, request_purpose text) OWNER TO engram_owner;

--
-- Name: verify_belief_projection_revision(); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.verify_belief_projection_revision() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog'
    AS $$
DECLARE
    affected_tenant_id uuid;
    affected_site_id uuid;
    affected_belief_id uuid;
    current_row engram.beliefs_current%ROWTYPE;
    latest_history_row engram.belief_history%ROWTYPE;
    candidate_history_row engram.belief_history%ROWTYPE;
    supporting_claim_count bigint;
    contradicting_claim_count bigint;
    unresolved_claim_count bigint;
    claim_edge_count bigint;
    validator_snapshot_count bigint;
    replay_claim_count bigint;
    replay_edge_count bigint;
    replay_validator_count bigint;
BEGIN
    IF TG_OP = 'DELETE' THEN
        affected_tenant_id := OLD.tenant_id;
        affected_site_id := OLD.site_id;
        affected_belief_id := OLD.belief_id;
    ELSE
        affected_tenant_id := NEW.tenant_id;
        affected_site_id := NEW.site_id;
        affected_belief_id := NEW.belief_id;
    END IF;

    FOR candidate_history_row IN
        SELECT history.*
        FROM engram.belief_history AS history
        WHERE history.tenant_id = affected_tenant_id
          AND history.site_id = affected_site_id
          AND history.belief_id = affected_belief_id
          AND history.belief_contract_version = 1
    LOOP
        IF candidate_history_row.snapshot #>
                '{replay_input_manifest,counts,claims}'
                IS DISTINCT FROM to_jsonb(
                    candidate_history_row.replay_input_claim_count
                )
           OR (
              CASE
                WHEN jsonb_typeof(
                    candidate_history_row.snapshot #>
                        '{replay_input_manifest,claims}'
                ) = 'array' THEN
                    jsonb_array_length(
                        candidate_history_row.snapshot #>
                            '{replay_input_manifest,claims}'
                    ) IS DISTINCT FROM
                        candidate_history_row.replay_input_claim_count
                ELSE true
              END
           ) THEN
            RAISE EXCEPTION
                'Belief history replay Claim manifest does not match declared count'
                USING ERRCODE = '23514';
        END IF;

        SELECT
            count(*) FILTER (WHERE relationship = 'SUPPORTS'),
            count(*) FILTER (WHERE relationship = 'CONTRADICTS')
        INTO supporting_claim_count, contradicting_claim_count
        FROM engram.belief_history_claims AS history_claim
        WHERE history_claim.tenant_id = candidate_history_row.tenant_id
          AND history_claim.site_id = candidate_history_row.site_id
          AND history_claim.belief_history_id
                = candidate_history_row.belief_history_id
          AND history_claim.belief_contract_version = 1;

        SELECT count(*)
        INTO unresolved_claim_count
        FROM engram.belief_history_unresolved_claims AS unresolved_claim
        WHERE unresolved_claim.tenant_id = candidate_history_row.tenant_id
          AND unresolved_claim.site_id = candidate_history_row.site_id
          AND unresolved_claim.belief_history_id
                = candidate_history_row.belief_history_id;

        SELECT count(*)
        INTO claim_edge_count
        FROM engram.belief_history_claim_edges AS history_edge
        WHERE history_edge.tenant_id = candidate_history_row.tenant_id
          AND history_edge.site_id = candidate_history_row.site_id
          AND history_edge.belief_history_id
                = candidate_history_row.belief_history_id;

        SELECT count(*)
        INTO validator_snapshot_count
        FROM engram.belief_history_validator_snapshots AS validator_snapshot
        WHERE validator_snapshot.tenant_id = candidate_history_row.tenant_id
          AND validator_snapshot.site_id = candidate_history_row.site_id
          AND validator_snapshot.belief_history_id
                = candidate_history_row.belief_history_id;

        SELECT count(*)
        INTO replay_claim_count
        FROM engram.belief_history_replay_claims AS replay_claim
        WHERE replay_claim.tenant_id = candidate_history_row.tenant_id
          AND replay_claim.site_id = candidate_history_row.site_id
          AND replay_claim.belief_history_id
                = candidate_history_row.belief_history_id;

        SELECT count(*)
        INTO replay_edge_count
        FROM engram.belief_history_replay_claim_edges AS replay_edge
        WHERE replay_edge.tenant_id = candidate_history_row.tenant_id
          AND replay_edge.site_id = candidate_history_row.site_id
          AND replay_edge.belief_history_id
                = candidate_history_row.belief_history_id;

        SELECT count(*)
        INTO replay_validator_count
        FROM engram.belief_history_replay_validators AS replay_validator
        WHERE replay_validator.tenant_id = candidate_history_row.tenant_id
          AND replay_validator.site_id = candidate_history_row.site_id
          AND replay_validator.belief_history_id
                = candidate_history_row.belief_history_id;

        IF replay_claim_count
                <> candidate_history_row.replay_input_claim_count THEN
            RAISE EXCEPTION
                'Belief history replay Claim membership does not match declared count'
                USING ERRCODE = '23514';
        END IF;

        IF replay_edge_count
                <> candidate_history_row.replay_input_edge_count THEN
            RAISE EXCEPTION
                'Belief history replay Edge membership does not match declared count'
                USING ERRCODE = '23514';
        END IF;

        IF replay_validator_count
                <> candidate_history_row.replay_input_validator_count THEN
            RAISE EXCEPTION
                'Belief history replay validator membership does not match declared count'
                USING ERRCODE = '23514';
        END IF;

        IF NOT EXISTS (
            SELECT 1
            FROM engram.beliefs_current AS key_parent
            WHERE key_parent.tenant_id = candidate_history_row.tenant_id
              AND key_parent.site_id = candidate_history_row.site_id
              AND key_parent.belief_id = candidate_history_row.belief_id
              AND key_parent.belief_contract_version = 1
              AND ROW(
                    key_parent.subject_entity_id,
                    key_parent.predicate,
                    key_parent.organization_scope_id,
                    key_parent.household_scope_id,
                    key_parent.user_scope_id,
                    key_parent.robot_scope_id,
                    key_parent.task_scope_id,
                    key_parent.purpose_scope,
                    key_parent.scope_time,
                    key_parent.scope_valid_from_seconds,
                    key_parent.scope_valid_from_nanos,
                    key_parent.scope_valid_until_seconds,
                    key_parent.scope_valid_until_nanos,
                    key_parent.visibility_groups,
                    key_parent.privacy_class,
                    key_parent.projection_profile,
                    key_parent.stable_belief_key_bytes,
                    key_parent.stable_belief_key_sha256
                  ) IS NOT DISTINCT FROM ROW(
                    candidate_history_row.subject_entity_id,
                    candidate_history_row.predicate,
                    candidate_history_row.organization_scope_id,
                    candidate_history_row.household_scope_id,
                    candidate_history_row.user_scope_id,
                    candidate_history_row.robot_scope_id,
                    candidate_history_row.task_scope_id,
                    candidate_history_row.purpose_scope,
                    candidate_history_row.scope_time,
                    candidate_history_row.scope_valid_from_seconds,
                    candidate_history_row.scope_valid_from_nanos,
                    candidate_history_row.scope_valid_until_seconds,
                    candidate_history_row.scope_valid_until_nanos,
                    candidate_history_row.visibility_groups,
                    candidate_history_row.privacy_class,
                    candidate_history_row.projection_profile,
                    candidate_history_row.stable_belief_key_bytes,
                    candidate_history_row.stable_belief_key_sha256
                  )
        ) THEN
            RAISE EXCEPTION
                'Belief history revision target differs from current Belief identity'
                USING ERRCODE = '23514';
        END IF;

        IF EXISTS (
            SELECT 1
            FROM engram.belief_history_replay_claims AS replay_claim
            JOIN engram.claims AS source_claim
              ON source_claim.tenant_id = replay_claim.tenant_id
             AND source_claim.site_id = replay_claim.site_id
             AND source_claim.claim_id = replay_claim.claim_id
             AND source_claim.claim_contract_version
                    = replay_claim.claim_contract_version
             AND source_claim.purpose_scope = replay_claim.purpose_scope
            WHERE replay_claim.tenant_id = candidate_history_row.tenant_id
              AND replay_claim.site_id = candidate_history_row.site_id
              AND replay_claim.belief_history_id
                    = candidate_history_row.belief_history_id
              AND (
                    ROW(
                        source_claim.subject_entity_id,
                        source_claim.predicate,
                        source_claim.organization_scope_id,
                        source_claim.household_scope_id,
                        source_claim.user_scope_id,
                        source_claim.robot_scope_id,
                        source_claim.task_scope_id,
                        source_claim.purpose_scope,
                        source_claim.scope_time,
                        source_claim.scope_valid_from_seconds,
                        source_claim.scope_valid_from_nanos,
                        source_claim.scope_valid_until_seconds,
                        source_claim.scope_valid_until_nanos,
                        source_claim.visibility_groups,
                        source_claim.privacy_class
                    ) IS DISTINCT FROM ROW(
                        candidate_history_row.subject_entity_id,
                        candidate_history_row.predicate,
                        candidate_history_row.organization_scope_id,
                        candidate_history_row.household_scope_id,
                        candidate_history_row.user_scope_id,
                        candidate_history_row.robot_scope_id,
                        candidate_history_row.task_scope_id,
                        candidate_history_row.purpose_scope,
                        candidate_history_row.scope_time,
                        candidate_history_row.scope_valid_from_seconds,
                        candidate_history_row.scope_valid_from_nanos,
                        candidate_history_row.scope_valid_until_seconds,
                        candidate_history_row.scope_valid_until_nanos,
                        candidate_history_row.visibility_groups,
                        candidate_history_row.privacy_class
                    )
                    OR source_claim.value_kind IS DISTINCT FROM (
                        CASE candidate_history_row.projection_profile
                            WHEN 'TRAVERSABLE_V1' THEN 'BOOLEAN'
                            ELSE 'ENTITY'
                        END
                    )::engram.claim_value_kind
                    OR source_claim.unit IS NOT NULL
                    OR (
                        candidate_history_row.projection_profile = 'TRAVERSABLE_V1'
                        AND source_claim.valid_until_seconds IS NULL
                    )
                    OR (
                        candidate_history_row.projection_profile <> 'OWNED_BY_V1'
                        AND NOT EXISTS (
                            SELECT 1
                            FROM engram.belief_history_replay_claim_edges AS evidence_member
                            JOIN engram.claim_edges AS evidence_edge
                              ON evidence_edge.tenant_id = evidence_member.tenant_id
                             AND evidence_edge.site_id = evidence_member.site_id
                             AND evidence_edge.edge_id = evidence_member.edge_id
                             AND evidence_edge.claim_edge_contract_version = 1
                             AND evidence_edge.purpose_scope = evidence_member.purpose_scope
                            WHERE evidence_member.tenant_id = replay_claim.tenant_id
                              AND evidence_member.site_id = replay_claim.site_id
                              AND evidence_member.belief_history_id = replay_claim.belief_history_id
                              AND evidence_edge.from_claim_id = source_claim.claim_id
                              AND evidence_edge.target_event_id IS NOT NULL
                              AND evidence_edge.target_evidence_reference_ordinal IS NOT NULL
                        )
                    )
              )
        ) THEN
            RAISE EXCEPTION
                'Belief history replay Claim does not match Belief target'
                USING ERRCODE = '23514';
        END IF;

        IF EXISTS (
            SELECT 1
            FROM engram.belief_history_replay_claim_edges AS replay_edge
            JOIN engram.claim_edges AS source_edge
              ON source_edge.tenant_id = replay_edge.tenant_id
             AND source_edge.site_id = replay_edge.site_id
             AND source_edge.edge_id = replay_edge.edge_id
             AND source_edge.claim_edge_contract_version
                    = replay_edge.claim_edge_contract_version
             AND source_edge.purpose_scope = replay_edge.purpose_scope
            WHERE replay_edge.tenant_id = candidate_history_row.tenant_id
              AND replay_edge.site_id = candidate_history_row.site_id
              AND replay_edge.belief_history_id
                    = candidate_history_row.belief_history_id
              AND (
                    NOT EXISTS (
                        SELECT 1
                        FROM engram.belief_history_replay_claims AS from_claim
                        WHERE from_claim.tenant_id = replay_edge.tenant_id
                          AND from_claim.site_id = replay_edge.site_id
                          AND from_claim.belief_history_id
                                = replay_edge.belief_history_id
                          AND from_claim.claim_id = source_edge.from_claim_id
                    )
                    OR (
                        source_edge.to_claim_id IS NOT NULL
                        AND NOT EXISTS (
                            SELECT 1
                            FROM engram.belief_history_replay_claims AS to_claim
                            WHERE to_claim.tenant_id = replay_edge.tenant_id
                              AND to_claim.site_id = replay_edge.site_id
                              AND to_claim.belief_history_id
                                    = replay_edge.belief_history_id
                              AND to_claim.claim_id = source_edge.to_claim_id
                        )
                    )
              )
        ) THEN
            RAISE EXCEPTION
                'Belief history replay Edge endpoints are absent from replay Claims'
                USING ERRCODE = '23514';
        END IF;

        IF EXISTS (
            SELECT 1
            FROM engram.belief_history_replay_validators AS replay_validator
            WHERE replay_validator.tenant_id = candidate_history_row.tenant_id
              AND replay_validator.site_id = candidate_history_row.site_id
              AND replay_validator.belief_history_id
                    = candidate_history_row.belief_history_id
              AND ROW(
                    replay_validator.evaluated_at_seconds,
                    replay_validator.evaluated_at_nanos
                  ) IS DISTINCT FROM ROW(
                    candidate_history_row.evaluated_at_seconds,
                    candidate_history_row.evaluated_at_nanos
                  )
        ) THEN
            RAISE EXCEPTION
                'Belief history replay validator evaluation time differs from revision'
                USING ERRCODE = '23514';
        END IF;

        IF EXISTS (
            SELECT 1
            FROM engram.belief_history_replay_validators AS replay_validator
            JOIN engram.claim_edges AS source_edge
              ON source_edge.tenant_id = replay_validator.tenant_id
             AND source_edge.site_id = replay_validator.site_id
             AND source_edge.edge_id = replay_validator.relation_edge_id
             AND source_edge.claim_edge_contract_version = 1
             AND source_edge.purpose_scope = replay_validator.purpose_scope
            WHERE replay_validator.tenant_id = candidate_history_row.tenant_id
              AND replay_validator.site_id = candidate_history_row.site_id
              AND replay_validator.belief_history_id
                    = candidate_history_row.belief_history_id
              AND replay_validator.relation_edge_id IS NOT NULL
              AND (
                    source_edge.to_claim_id IS NULL
                    OR NOT (
                        (
                            source_edge.from_claim_id
                                = replay_validator.target_claim_id
                            AND source_edge.to_claim_id
                                = replay_validator.second_target_claim_id
                        ) OR (
                            source_edge.from_claim_id
                                = replay_validator.second_target_claim_id
                            AND source_edge.to_claim_id
                                = replay_validator.target_claim_id
                        )
                    )
                    OR (
                        replay_validator.validator_kind = 'EXACT_CONTRADICTION'
                        AND source_edge.edge_kind <> 'CONTRADICTS'
                    )
              )
        ) THEN
            RAISE EXCEPTION
                'Belief history replay validator relation does not match target pair'
                USING ERRCODE = '23514';
        END IF;

        IF supporting_claim_count
                <> candidate_history_row.expected_supporting_claim_count
           OR contradicting_claim_count
                <> candidate_history_row.expected_contradicting_claim_count
           OR unresolved_claim_count
                <> candidate_history_row.expected_unresolved_claim_count
           OR claim_edge_count
                <> candidate_history_row.expected_claim_edge_count
           OR validator_snapshot_count
                <> candidate_history_row.expected_validator_snapshot_count THEN
            RAISE EXCEPTION
                'Belief history revision lineage does not match declared counts'
                USING ERRCODE = '23514';
        END IF;

        IF EXISTS (
            SELECT 1
            FROM engram.belief_history_claims AS history_claim
            WHERE history_claim.tenant_id = candidate_history_row.tenant_id
              AND history_claim.site_id = candidate_history_row.site_id
              AND history_claim.belief_history_id
                    = candidate_history_row.belief_history_id
              AND history_claim.belief_contract_version = 1
              AND history_claim.purpose_scope IS DISTINCT FROM candidate_history_row.purpose_scope
            UNION ALL
            SELECT 1
            FROM engram.belief_history_unresolved_claims AS unresolved_claim
            WHERE unresolved_claim.tenant_id = candidate_history_row.tenant_id
              AND unresolved_claim.site_id = candidate_history_row.site_id
              AND unresolved_claim.belief_history_id
                    = candidate_history_row.belief_history_id
              AND unresolved_claim.purpose_scope IS DISTINCT FROM candidate_history_row.purpose_scope
            UNION ALL
            SELECT 1
            FROM engram.belief_history_claim_edges AS history_edge
            WHERE history_edge.tenant_id = candidate_history_row.tenant_id
              AND history_edge.site_id = candidate_history_row.site_id
              AND history_edge.belief_history_id
                    = candidate_history_row.belief_history_id
              AND history_edge.purpose_scope IS DISTINCT FROM candidate_history_row.purpose_scope
            UNION ALL
            SELECT 1
            FROM engram.belief_history_validator_snapshots AS validator_snapshot
            WHERE validator_snapshot.tenant_id = candidate_history_row.tenant_id
              AND validator_snapshot.site_id = candidate_history_row.site_id
              AND validator_snapshot.belief_history_id
                    = candidate_history_row.belief_history_id
              AND validator_snapshot.purpose_scope IS DISTINCT FROM candidate_history_row.purpose_scope
        ) THEN
            RAISE EXCEPTION
                'Belief history lineage purpose Scope differs from its revision'
                USING ERRCODE = '23514';
        END IF;
    END LOOP;

    SELECT current_belief.*
    INTO current_row
    FROM engram.beliefs_current AS current_belief
    WHERE current_belief.tenant_id = affected_tenant_id
      AND current_belief.site_id = affected_site_id
      AND current_belief.belief_id = affected_belief_id;

    IF NOT FOUND THEN
        IF EXISTS (
            SELECT 1
            FROM engram.belief_history AS orphan_history
            WHERE orphan_history.tenant_id = affected_tenant_id
              AND orphan_history.site_id = affected_site_id
              AND orphan_history.belief_id = affected_belief_id
              AND orphan_history.belief_contract_version = 1
        ) THEN
            RAISE EXCEPTION 'v1 Belief history requires a current projection'
                USING ERRCODE = '23503';
        END IF;
        RETURN NULL;
    END IF;

    IF current_row.belief_contract_version = 0 THEN
        IF EXISTS (
            SELECT 1
            FROM engram.belief_history AS incompatible_history
            WHERE incompatible_history.tenant_id = affected_tenant_id
              AND incompatible_history.site_id = affected_site_id
              AND incompatible_history.belief_id = affected_belief_id
              AND incompatible_history.belief_contract_version = 1
        ) THEN
            RAISE EXCEPTION 'v1 Belief history requires a v1 current projection'
                USING ERRCODE = '23503';
        END IF;
        RETURN NULL;
    END IF;

    SELECT history.*
    INTO latest_history_row
    FROM engram.belief_history AS history
    WHERE history.tenant_id = current_row.tenant_id
      AND history.site_id = current_row.site_id
      AND history.belief_id = current_row.belief_id
      AND history.belief_history_id = current_row.latest_belief_history_id
      AND history.projection_revision = current_row.projection_revision
      AND history.belief_contract_version = 1;

    IF NOT FOUND THEN
        RAISE EXCEPTION 'current v1 Belief does not name its exact v1 history revision'
            USING ERRCODE = '23503';
    END IF;

    IF current_row.purpose_scope IS DISTINCT FROM latest_history_row.purpose_scope THEN
        RAISE EXCEPTION 'current v1 Belief purpose Scope differs from its revision'
            USING ERRCODE = '23514';
    END IF;

    IF ROW(
        current_row.subject_entity_id,
        current_row.predicate,
        current_row.organization_scope_id,
        current_row.household_scope_id,
        current_row.user_scope_id,
        current_row.robot_scope_id,
        current_row.task_scope_id,
        current_row.visibility_groups,
        current_row.privacy_class,
        current_row.projection_profile,
        current_row.stable_belief_key_bytes,
        current_row.stable_belief_key_sha256,
        current_row.selected_value,
        current_row.alternative_values,
        current_row.selected_value_protobuf,
        current_row.selected_value_sha256,
        current_row.alternative_value_protobufs,
        current_row.alternative_value_sha256s,
        current_row.probability,
        current_row.status,
        current_row.independent_evidence_count,
        current_row.actionability_summary,
        current_row.canonical_v1_bytes,
        current_row.canonical_v1_sha256,
        current_row.projection_input_sha256,
        current_row.projection_output_sha256,
        current_row.projection_revision,
        current_row.projection_artifact_name,
        current_row.projection_version,
        current_row.projection_artifact_sha256,
        current_row.adjudicator_artifact_name,
        current_row.adjudicator_version,
        current_row.adjudicator_artifact_sha256,
        current_row.valid_time,
        current_row.valid_from_seconds,
        current_row.valid_from_nanos,
        current_row.valid_until_seconds,
        current_row.valid_until_nanos,
        current_row.scope_time,
        current_row.scope_valid_from_seconds,
        current_row.scope_valid_from_nanos,
        current_row.scope_valid_until_seconds,
        current_row.scope_valid_until_nanos,
        current_row.evaluated_at_seconds,
        current_row.evaluated_at_nanos,
        current_row.computed_at,
        current_row.computed_at_seconds,
        current_row.computed_at_nanos,
        current_row.expected_supporting_claim_count,
        current_row.expected_contradicting_claim_count,
        current_row.expected_unresolved_claim_count,
        current_row.expected_claim_edge_count,
        current_row.expected_validator_snapshot_count,
        current_row.lineage_manifest_sha256
    ) IS DISTINCT FROM ROW(
        latest_history_row.subject_entity_id,
        latest_history_row.predicate,
        latest_history_row.organization_scope_id,
        latest_history_row.household_scope_id,
        latest_history_row.user_scope_id,
        latest_history_row.robot_scope_id,
        latest_history_row.task_scope_id,
        latest_history_row.visibility_groups,
        latest_history_row.privacy_class,
        latest_history_row.projection_profile,
        latest_history_row.stable_belief_key_bytes,
        latest_history_row.stable_belief_key_sha256,
        latest_history_row.selected_value,
        latest_history_row.alternative_values,
        latest_history_row.selected_value_protobuf,
        latest_history_row.selected_value_sha256,
        latest_history_row.alternative_value_protobufs,
        latest_history_row.alternative_value_sha256s,
        latest_history_row.probability,
        latest_history_row.status,
        latest_history_row.independent_evidence_count,
        latest_history_row.actionability_summary,
        latest_history_row.canonical_v1_bytes,
        latest_history_row.canonical_v1_sha256,
        latest_history_row.projection_input_sha256,
        latest_history_row.projection_output_sha256,
        latest_history_row.projection_revision,
        latest_history_row.projection_artifact_name,
        latest_history_row.projection_version,
        latest_history_row.projection_artifact_sha256,
        latest_history_row.adjudicator_artifact_name,
        latest_history_row.adjudicator_version,
        latest_history_row.adjudicator_artifact_sha256,
        latest_history_row.valid_time,
        latest_history_row.valid_from_seconds,
        latest_history_row.valid_from_nanos,
        latest_history_row.valid_until_seconds,
        latest_history_row.valid_until_nanos,
        latest_history_row.scope_time,
        latest_history_row.scope_valid_from_seconds,
        latest_history_row.scope_valid_from_nanos,
        latest_history_row.scope_valid_until_seconds,
        latest_history_row.scope_valid_until_nanos,
        latest_history_row.evaluated_at_seconds,
        latest_history_row.evaluated_at_nanos,
        latest_history_row.computed_at,
        latest_history_row.computed_at_seconds,
        latest_history_row.computed_at_nanos,
        latest_history_row.expected_supporting_claim_count,
        latest_history_row.expected_contradicting_claim_count,
        latest_history_row.expected_unresolved_claim_count,
        latest_history_row.expected_claim_edge_count,
        latest_history_row.expected_validator_snapshot_count,
        latest_history_row.lineage_manifest_sha256
    ) THEN
        RAISE EXCEPTION 'current v1 Belief differs from its named history revision'
            USING ERRCODE = '23514';
    END IF;

    SELECT
        count(*) FILTER (WHERE relationship = 'SUPPORTS'),
        count(*) FILTER (WHERE relationship = 'CONTRADICTS')
    INTO supporting_claim_count, contradicting_claim_count
    FROM engram.belief_current_claims AS current_claim
    WHERE current_claim.tenant_id = current_row.tenant_id
      AND current_claim.site_id = current_row.site_id
      AND current_claim.belief_id = current_row.belief_id
      AND current_claim.belief_contract_version = 1;

    SELECT count(*)
    INTO unresolved_claim_count
    FROM engram.belief_current_unresolved_claims AS unresolved_claim
    WHERE unresolved_claim.tenant_id = current_row.tenant_id
      AND unresolved_claim.site_id = current_row.site_id
      AND unresolved_claim.belief_id = current_row.belief_id;

    SELECT count(*)
    INTO claim_edge_count
    FROM engram.belief_current_claim_edges AS current_edge
    WHERE current_edge.tenant_id = current_row.tenant_id
      AND current_edge.site_id = current_row.site_id
      AND current_edge.belief_id = current_row.belief_id;

    IF supporting_claim_count <> current_row.expected_supporting_claim_count
       OR contradicting_claim_count
            <> current_row.expected_contradicting_claim_count
       OR unresolved_claim_count <> current_row.expected_unresolved_claim_count
       OR claim_edge_count <> current_row.expected_claim_edge_count THEN
        RAISE EXCEPTION 'current v1 Belief lineage does not match declared counts'
            USING ERRCODE = '23514';
    END IF;

    IF EXISTS (
        SELECT 1
        FROM engram.belief_current_claims AS current_claim
        WHERE current_claim.tenant_id = current_row.tenant_id
          AND current_claim.site_id = current_row.site_id
          AND current_claim.belief_id = current_row.belief_id
          AND current_claim.belief_contract_version = 1
          AND current_claim.purpose_scope IS DISTINCT FROM current_row.purpose_scope
        UNION ALL
        SELECT 1
        FROM engram.belief_current_unresolved_claims AS current_unresolved
        WHERE current_unresolved.tenant_id = current_row.tenant_id
          AND current_unresolved.site_id = current_row.site_id
          AND current_unresolved.belief_id = current_row.belief_id
          AND current_unresolved.purpose_scope IS DISTINCT FROM current_row.purpose_scope
        UNION ALL
        SELECT 1
        FROM engram.belief_current_claim_edges AS current_edge
        WHERE current_edge.tenant_id = current_row.tenant_id
          AND current_edge.site_id = current_row.site_id
          AND current_edge.belief_id = current_row.belief_id
          AND current_edge.purpose_scope IS DISTINCT FROM current_row.purpose_scope
    ) THEN
        RAISE EXCEPTION
            'current v1 Belief lineage purpose Scope differs from its revision'
            USING ERRCODE = '23514';
    END IF;

    IF EXISTS (
        (
            SELECT current_unresolved.claim_id
            FROM engram.belief_current_unresolved_claims AS current_unresolved
            WHERE current_unresolved.tenant_id = current_row.tenant_id
              AND current_unresolved.site_id = current_row.site_id
              AND current_unresolved.belief_id = current_row.belief_id
            EXCEPT
            SELECT history_unresolved.claim_id
            FROM engram.belief_history_unresolved_claims AS history_unresolved
            WHERE history_unresolved.tenant_id = latest_history_row.tenant_id
              AND history_unresolved.site_id = latest_history_row.site_id
              AND history_unresolved.belief_history_id
                    = latest_history_row.belief_history_id
        ) UNION ALL (
            SELECT history_unresolved.claim_id
            FROM engram.belief_history_unresolved_claims AS history_unresolved
            WHERE history_unresolved.tenant_id = latest_history_row.tenant_id
              AND history_unresolved.site_id = latest_history_row.site_id
              AND history_unresolved.belief_history_id
                    = latest_history_row.belief_history_id
            EXCEPT
            SELECT current_unresolved.claim_id
            FROM engram.belief_current_unresolved_claims AS current_unresolved
            WHERE current_unresolved.tenant_id = current_row.tenant_id
              AND current_unresolved.site_id = current_row.site_id
              AND current_unresolved.belief_id = current_row.belief_id
        )
    ) THEN
        RAISE EXCEPTION
            'current and history unresolved Claim lineage sets differ'
            USING ERRCODE = '23514';
    END IF;

    IF EXISTS (
        (
            SELECT current_claim.claim_id, current_claim.relationship
            FROM engram.belief_current_claims AS current_claim
            WHERE current_claim.tenant_id = current_row.tenant_id
              AND current_claim.site_id = current_row.site_id
              AND current_claim.belief_id = current_row.belief_id
              AND current_claim.belief_contract_version = 1
            EXCEPT
            SELECT history_claim.claim_id, history_claim.relationship
            FROM engram.belief_history_claims AS history_claim
            WHERE history_claim.tenant_id = latest_history_row.tenant_id
              AND history_claim.site_id = latest_history_row.site_id
              AND history_claim.belief_history_id
                    = latest_history_row.belief_history_id
              AND history_claim.belief_contract_version = 1
        ) UNION ALL (
            SELECT history_claim.claim_id, history_claim.relationship
            FROM engram.belief_history_claims AS history_claim
            WHERE history_claim.tenant_id = latest_history_row.tenant_id
              AND history_claim.site_id = latest_history_row.site_id
              AND history_claim.belief_history_id
                    = latest_history_row.belief_history_id
              AND history_claim.belief_contract_version = 1
            EXCEPT
            SELECT current_claim.claim_id, current_claim.relationship
            FROM engram.belief_current_claims AS current_claim
            WHERE current_claim.tenant_id = current_row.tenant_id
              AND current_claim.site_id = current_row.site_id
              AND current_claim.belief_id = current_row.belief_id
              AND current_claim.belief_contract_version = 1
        )
    ) THEN
        RAISE EXCEPTION 'current and history Claim lineage sets differ'
            USING ERRCODE = '23514';
    END IF;

    IF EXISTS (
        (
            SELECT current_edge.edge_id
            FROM engram.belief_current_claim_edges AS current_edge
            WHERE current_edge.tenant_id = current_row.tenant_id
              AND current_edge.site_id = current_row.site_id
              AND current_edge.belief_id = current_row.belief_id
            EXCEPT
            SELECT history_edge.edge_id
            FROM engram.belief_history_claim_edges AS history_edge
            WHERE history_edge.tenant_id = latest_history_row.tenant_id
              AND history_edge.site_id = latest_history_row.site_id
              AND history_edge.belief_history_id
                    = latest_history_row.belief_history_id
        ) UNION ALL (
            SELECT history_edge.edge_id
            FROM engram.belief_history_claim_edges AS history_edge
            WHERE history_edge.tenant_id = latest_history_row.tenant_id
              AND history_edge.site_id = latest_history_row.site_id
              AND history_edge.belief_history_id
                    = latest_history_row.belief_history_id
            EXCEPT
            SELECT current_edge.edge_id
            FROM engram.belief_current_claim_edges AS current_edge
            WHERE current_edge.tenant_id = current_row.tenant_id
              AND current_edge.site_id = current_row.site_id
              AND current_edge.belief_id = current_row.belief_id
        )
    ) THEN
        RAISE EXCEPTION 'current and history Claim-edge lineage sets differ'
            USING ERRCODE = '23514';
    END IF;

    RETURN NULL;
END
$$;


ALTER FUNCTION engram.verify_belief_projection_revision() OWNER TO engram_owner;

--
-- Name: homewalk_runtime_logins_valid(boolean); Type: FUNCTION; Schema: engram_meta; Owner: engram_owner
--

CREATE FUNCTION engram_meta.homewalk_runtime_logins_valid(require_dedicated boolean DEFAULT false) RETURNS boolean
    LANGUAGE plpgsql
    SET search_path TO 'pg_catalog', 'engram_meta', 'public'
    AS $_$
DECLARE
    retained engram_meta.homewalk_runtime_logins%ROWTYPE;
    capabilities oid[];
    runtime oid[] := ARRAY[]::oid[];
    protected oid[];
    database_id oid := (SELECT oid FROM pg_database WHERE datname=current_database());
BEGIN
    SELECT array_agg(oid) INTO capabilities FROM pg_roles
        WHERE rolname IN ('engram_owner','engram_app','engram_readonly','engram_consent_receiver')
          AND NOT (rolcanlogin OR rolsuper OR rolinherit OR rolcreatedb
                   OR rolcreaterole OR rolreplication OR rolbypassrls);
    IF cardinality(capabilities) IS DISTINCT FROM 4 THEN RETURN false; END IF;
    SELECT * INTO retained FROM engram_meta.homewalk_runtime_logins;
    IF FOUND THEN
        runtime := ARRAY[retained.app_login_oid,retained.consent_login_oid];
        IF retained.database_oid<>database_id OR retained.database_name<>current_database()
            OR retained.cluster_identifier<>(SELECT system_identifier::text FROM pg_control_system())
            OR NOT EXISTS (SELECT FROM pg_roles WHERE oid=retained.app_role_oid AND rolname='engram_app')
            OR NOT EXISTS (SELECT FROM pg_roles WHERE oid=retained.consent_role_oid AND rolname='engram_consent_receiver')
            OR NOT EXISTS (SELECT FROM pg_roles WHERE oid=retained.grantor_oid AND rolsuper)
            OR NOT EXISTS (SELECT FROM pg_roles WHERE oid=retained.provisioner_oid AND rolsuper)
        THEN RETURN false; END IF;
        IF (SELECT count(*) FROM pg_authid r WHERE r.oid=ANY(runtime)
            AND r.rolcanlogin AND NOT (r.rolsuper OR r.rolinherit OR r.rolcreatedb
                OR r.rolcreaterole OR r.rolreplication OR r.rolbypassrls)
            AND r.rolconnlimit=-1 AND r.rolvaliduntil IS NULL
            AND left(r.rolpassword,14)='SCRAM-SHA-256$'
            AND ((r.oid=retained.app_login_oid AND r.rolname=retained.app_login
                    AND digest(r.rolpassword,'sha256')=retained.app_verifier_sha256)
              OR (r.oid=retained.consent_login_oid AND r.rolname=retained.consent_login
                    AND digest(r.rolpassword,'sha256')=retained.consent_verifier_sha256)))<>2
        THEN RETURN false; END IF;
        IF (SELECT count(*) FROM pg_auth_members m
            WHERE NOT m.admin_option AND NOT m.inherit_option AND m.set_option
              AND m.grantor=retained.grantor_oid
              AND ((m.oid=retained.app_membership_oid AND m.roleid=retained.app_role_oid AND m.member=retained.app_login_oid)
                OR (m.oid=retained.consent_membership_oid AND m.roleid=retained.consent_role_oid AND m.member=retained.consent_login_oid)))<>2
        THEN RETURN false; END IF;
    END IF;
    protected := capabilities || runtime;
    IF EXISTS (SELECT FROM pg_auth_members m
        WHERE (m.roleid=ANY(protected) OR m.member=ANY(protected) OR m.grantor=ANY(protected))
          AND NOT (retained.singleton IS TRUE AND NOT m.admin_option AND NOT m.inherit_option
            AND m.set_option AND m.grantor=retained.grantor_oid
            AND ((m.oid=retained.app_membership_oid AND m.roleid=retained.app_role_oid AND m.member=retained.app_login_oid)
              OR (m.oid=retained.consent_membership_oid AND m.roleid=retained.consent_role_oid AND m.member=retained.consent_login_oid))))
        OR EXISTS (SELECT FROM pg_db_role_setting WHERE setrole=ANY(protected))
        OR EXISTS (SELECT FROM pg_shdepend d WHERE d.refclassid='pg_authid'::regclass
            AND d.refobjid=ANY(protected) AND (d.refobjid=ANY(runtime)
              OR ((retained.singleton IS TRUE OR require_dedicated)
                AND d.dbid<>database_id)))
    THEN RETURN false; END IF;
    RETURN true;
END
$_$;


ALTER FUNCTION engram_meta.homewalk_runtime_logins_valid(require_dedicated boolean) OWNER TO engram_owner;

SET default_table_access_method = heap;

--
-- Name: action_outcome_evidence; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.action_outcome_evidence (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    action_outcome_id uuid NOT NULL,
    evidence_segment_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT action_outcome_evidence_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.action_outcome_evidence FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.action_outcome_evidence OWNER TO engram_owner;

--
-- Name: action_outcomes; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.action_outcomes (
    action_outcome_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    action_proposal_id uuid NOT NULL,
    decision_id uuid NOT NULL,
    started_at timestamp with time zone NOT NULL,
    ended_at timestamp with time zone,
    status engram.action_outcome_status NOT NULL,
    observed_effects jsonb DEFAULT '[]'::jsonb NOT NULL,
    failure_codes text[] DEFAULT '{}'::text[] NOT NULL,
    human_correction text,
    robot_telemetry_evidence_segment_id uuid,
    purpose_scope text[] NOT NULL,
    CONSTRAINT action_outcomes_action_outcome_id_check CHECK ((NOT (uuid_extract_version(action_outcome_id) IS DISTINCT FROM 7))),
    CONSTRAINT action_outcomes_check CHECK (((ended_at IS NULL) OR (ended_at >= started_at))),
    CONSTRAINT action_outcomes_observed_effects_check CHECK ((jsonb_typeof(observed_effects) = 'array'::text)),
    CONSTRAINT action_outcomes_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.action_outcomes FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.action_outcomes OWNER TO engram_owner;

--
-- Name: action_proposal_beliefs; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.action_proposal_beliefs (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    action_proposal_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT action_proposal_beliefs_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.action_proposal_beliefs FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.action_proposal_beliefs OWNER TO engram_owner;

--
-- Name: action_proposal_claims; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.action_proposal_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    action_proposal_id uuid NOT NULL,
    claim_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT action_proposal_claims_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.action_proposal_claims FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.action_proposal_claims OWNER TO engram_owner;

--
-- Name: action_proposals; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.action_proposals (
    action_proposal_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    task_id uuid,
    skill text NOT NULL,
    parameters jsonb NOT NULL,
    expected_effects jsonb NOT NULL,
    planner_version text NOT NULL,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT action_proposals_action_proposal_id_check CHECK ((NOT (uuid_extract_version(action_proposal_id) IS DISTINCT FROM 7))),
    CONSTRAINT action_proposals_expected_effects_check CHECK ((jsonb_typeof(expected_effects) = 'array'::text)),
    CONSTRAINT action_proposals_parameters_check CHECK ((jsonb_typeof(parameters) = 'object'::text)),
    CONSTRAINT action_proposals_planner_version_check CHECK ((btrim(planner_version) <> ''::text)),
    CONSTRAINT action_proposals_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT action_proposals_skill_check CHECK ((btrim(skill) <> ''::text)),
    CONSTRAINT action_proposals_task_id_check CHECK (((task_id IS NULL) OR (NOT (uuid_extract_version(task_id) IS DISTINCT FROM 7))))
);

ALTER TABLE ONLY engram.action_proposals FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.action_proposals OWNER TO engram_owner;

--
-- Name: actors; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.actors (
    actor_id uuid DEFAULT uuidv7() NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    actor_type text NOT NULL,
    display_name text,
    purpose_scope text[] DEFAULT ARRAY['*'::text] NOT NULL,
    metadata jsonb DEFAULT '{}'::jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT actors_actor_id_check CHECK ((NOT (uuid_extract_version(actor_id) IS DISTINCT FROM 7))),
    CONSTRAINT actors_actor_type_check CHECK ((btrim(actor_type) <> ''::text)),
    CONSTRAINT actors_metadata_check CHECK ((jsonb_typeof(metadata) = 'object'::text)),
    CONSTRAINT actors_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.actors FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.actors OWNER TO engram_owner;

--
-- Name: audit_events; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.audit_events (
    audit_event_id uuid DEFAULT uuidv7() NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    action text NOT NULL,
    resource_type text NOT NULL,
    resource_id uuid,
    purpose text NOT NULL,
    decision engram.decision_kind NOT NULL,
    reason_codes text[] DEFAULT '{}'::text[] NOT NULL,
    occurred_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    trace_id bytea,
    event_hash bytea NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT audit_events_action_check CHECK ((btrim(action) <> ''::text)),
    CONSTRAINT audit_events_audit_event_id_check CHECK ((NOT (uuid_extract_version(audit_event_id) IS DISTINCT FROM 7))),
    CONSTRAINT audit_events_event_hash_check CHECK ((octet_length(event_hash) = 32)),
    CONSTRAINT audit_events_purpose_check CHECK ((btrim(purpose) <> ''::text)),
    CONSTRAINT audit_events_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT audit_events_resource_id_check CHECK (((resource_id IS NULL) OR (NOT (uuid_extract_version(resource_id) IS DISTINCT FROM 7)))),
    CONSTRAINT audit_events_resource_type_check CHECK ((btrim(resource_type) <> ''::text)),
    CONSTRAINT audit_events_trace_id_check CHECK (((trace_id IS NULL) OR (octet_length(trace_id) = 16)))
);

ALTER TABLE ONLY engram.audit_events FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.audit_events OWNER TO engram_owner;

--
-- Name: authorization_decisions; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.authorization_decisions (
    decision_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    action_proposal_id uuid NOT NULL,
    policy_result engram.evaluation_result_kind NOT NULL,
    authority_result engram.evaluation_result_kind NOT NULL,
    memtrust_result engram.evaluation_result_kind NOT NULL,
    final_decision engram.decision_kind NOT NULL,
    reason_codes text[] NOT NULL,
    risk_group engram.risk_group_kind NOT NULL,
    risk_budget double precision NOT NULL,
    risk_upper_bound double precision NOT NULL,
    validity_estimates jsonb NOT NULL,
    repair_options jsonb DEFAULT '[]'::jsonb NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    policy_version text NOT NULL,
    authority_epoch numeric(20,0) NOT NULL,
    model_versions jsonb DEFAULT '[]'::jsonb NOT NULL,
    decided_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT authorization_decisions_authority_epoch_check CHECK (((authority_epoch >= (0)::numeric) AND (authority_epoch <= '18446744073709551615'::numeric))),
    CONSTRAINT authorization_decisions_decision_id_check CHECK ((NOT (uuid_extract_version(decision_id) IS DISTINCT FROM 7))),
    CONSTRAINT authorization_decisions_model_versions_check CHECK ((jsonb_typeof(model_versions) = 'array'::text)),
    CONSTRAINT authorization_decisions_policy_version_check CHECK ((btrim(policy_version) <> ''::text)),
    CONSTRAINT authorization_decisions_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT authorization_decisions_repair_options_check CHECK ((jsonb_typeof(repair_options) = 'array'::text)),
    CONSTRAINT authorization_decisions_risk_budget_check CHECK (((risk_budget >= (0.0)::double precision) AND (risk_budget <= (1.0)::double precision))),
    CONSTRAINT authorization_decisions_risk_upper_bound_check CHECK (((risk_upper_bound >= (0.0)::double precision) AND (risk_upper_bound <= (1.0)::double precision))),
    CONSTRAINT authorization_decisions_validity_estimates_check CHECK ((jsonb_typeof(validity_estimates) = 'array'::text))
);

ALTER TABLE ONLY engram.authorization_decisions FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.authorization_decisions OWNER TO engram_owner;

--
-- Name: belief_current_claim_edges; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.belief_current_claim_edges (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    edge_id uuid NOT NULL,
    belief_contract_version smallint DEFAULT 1 NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT belief_current_claim_edges_v1_contract_check CHECK (((belief_contract_version = 1) AND (NOT (uuid_extract_version(edge_id) IS DISTINCT FROM 7)) AND ((projection_revision >= 1) AND (projection_revision <= '9223372036854775807'::bigint)) AND (cardinality(purpose_scope) > 0)))
);

ALTER TABLE ONLY engram.belief_current_claim_edges FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.belief_current_claim_edges OWNER TO engram_owner;

--
-- Name: belief_current_claims; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.belief_current_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    claim_id uuid NOT NULL,
    relationship engram.claim_edge_kind NOT NULL,
    purpose_scope text[] NOT NULL,
    belief_contract_version smallint DEFAULT 0 NOT NULL,
    belief_history_id uuid,
    projection_revision bigint,
    CONSTRAINT belief_current_claims_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT belief_current_claims_relationship_check CHECK ((relationship = ANY (ARRAY['SUPPORTS'::engram.claim_edge_kind, 'CONTRADICTS'::engram.claim_edge_kind]))),
    CONSTRAINT belief_current_claims_v1_contract_check CHECK ((((belief_contract_version = 0) AND (belief_history_id IS NULL) AND (projection_revision IS NULL)) OR ((belief_contract_version = 1) AND (belief_history_id IS NOT NULL) AND (NOT (uuid_extract_version(belief_history_id) IS DISTINCT FROM 7)) AND (projection_revision IS NOT NULL) AND ((projection_revision >= 1) AND (projection_revision <= '9223372036854775807'::bigint)))))
);

ALTER TABLE ONLY engram.belief_current_claims FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.belief_current_claims OWNER TO engram_owner;

--
-- Name: belief_current_unresolved_claims; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.belief_current_unresolved_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    claim_id uuid NOT NULL,
    belief_contract_version smallint DEFAULT 1 CONSTRAINT belief_current_unresolved_clai_belief_contract_version_not_null NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT belief_current_unresolved_claims_v1_contract_check CHECK (((belief_contract_version = 1) AND ((projection_revision >= 1) AND (projection_revision <= '9223372036854775807'::bigint)) AND (cardinality(purpose_scope) > 0)))
);

ALTER TABLE ONLY engram.belief_current_unresolved_claims FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.belief_current_unresolved_claims OWNER TO engram_owner;

--
-- Name: belief_history; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.belief_history (
    belief_history_id uuid DEFAULT uuidv7() NOT NULL,
    belief_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    snapshot jsonb NOT NULL,
    projection_version text NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    purpose_scope text[] NOT NULL,
    belief_contract_version smallint DEFAULT 0 NOT NULL,
    subject_entity_id uuid,
    predicate text,
    organization_scope_id uuid,
    household_scope_id uuid,
    user_scope_id uuid,
    robot_scope_id uuid,
    task_scope_id uuid,
    visibility_groups text[] DEFAULT ARRAY[]::text[] NOT NULL,
    privacy_class engram.privacy_class,
    projection_profile text,
    stable_belief_key_bytes bytea,
    stable_belief_key_sha256 bytea,
    selected_value jsonb,
    alternative_values jsonb,
    selected_value_protobuf bytea,
    selected_value_sha256 bytea,
    alternative_value_protobufs bytea[] DEFAULT ARRAY[]::bytea[] NOT NULL,
    alternative_value_sha256s bytea[] DEFAULT ARRAY[]::bytea[] NOT NULL,
    probability double precision,
    status engram.belief_status,
    independent_evidence_count bigint DEFAULT 0 NOT NULL,
    actionability_summary jsonb DEFAULT '{}'::jsonb NOT NULL,
    canonical_v1_bytes bytea,
    canonical_v1_sha256 bytea,
    projection_input_v1_bytes bytea,
    projection_input_sha256 bytea,
    replay_input_claim_count integer,
    replay_input_edge_count integer,
    replay_input_validator_count integer,
    projection_output_sha256 bytea,
    projection_revision bigint,
    projection_artifact_name text,
    projection_artifact_sha256 bytea,
    adjudicator_version text,
    adjudicator_artifact_name text,
    adjudicator_artifact_sha256 bytea,
    valid_time tstzrange,
    valid_from_seconds bigint,
    valid_from_nanos integer,
    valid_until_seconds bigint,
    valid_until_nanos integer,
    scope_time tstzrange,
    scope_valid_from_seconds bigint,
    scope_valid_from_nanos integer,
    scope_valid_until_seconds bigint,
    scope_valid_until_nanos integer,
    evaluated_at_seconds bigint,
    evaluated_at_nanos integer,
    computed_at timestamp with time zone,
    computed_at_seconds bigint,
    computed_at_nanos integer,
    recorded_at_seconds bigint,
    recorded_at_nanos integer,
    expected_supporting_claim_count integer,
    expected_contradicting_claim_count integer,
    expected_unresolved_claim_count integer,
    expected_claim_edge_count integer,
    expected_validator_snapshot_count integer,
    lineage_manifest_sha256 bytea,
    CONSTRAINT belief_history_belief_history_id_check CHECK ((NOT (uuid_extract_version(belief_history_id) IS DISTINCT FROM 7))),
    CONSTRAINT belief_history_belief_id_check CHECK ((NOT (uuid_extract_version(belief_id) IS DISTINCT FROM 7))),
    CONSTRAINT belief_history_contract_version_check CHECK ((belief_contract_version = ANY (ARRAY[0, 1]))),
    CONSTRAINT belief_history_projection_version_check CHECK ((btrim(projection_version) <> ''::text)),
    CONSTRAINT belief_history_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT belief_history_snapshot_check CHECK ((jsonb_typeof(snapshot) = 'object'::text)),
    CONSTRAINT belief_history_v1_computed_time_check CHECK ((((belief_contract_version = 0) AND (computed_at IS NULL) AND (computed_at_seconds IS NULL) AND (computed_at_nanos IS NULL)) OR ((belief_contract_version = 1) AND (computed_at IS NOT NULL) AND (computed_at_seconds IS NOT NULL) AND ((computed_at_seconds >= '-62135596800'::bigint) AND (computed_at_seconds <= '253402300799'::bigint)) AND (computed_at_nanos IS NOT NULL) AND ((computed_at_nanos >= 0) AND (computed_at_nanos <= 999999999)) AND (computed_at = engram.protobuf_timestamp_projection(computed_at_seconds, computed_at_nanos))))),
    CONSTRAINT belief_history_v1_deferred_fields_check CHECK (((belief_contract_version = 0) OR ((independent_evidence_count = 0) AND (actionability_summary = '{}'::jsonb)))),
    CONSTRAINT belief_history_v1_evaluated_time_check CHECK ((((belief_contract_version = 0) AND (evaluated_at_seconds IS NULL) AND (evaluated_at_nanos IS NULL)) OR ((belief_contract_version = 1) AND (evaluated_at_seconds IS NOT NULL) AND ((evaluated_at_seconds >= '-62135596800'::bigint) AND (evaluated_at_seconds <= '253402300799'::bigint)) AND (evaluated_at_nanos IS NOT NULL) AND ((evaluated_at_nanos >= 0) AND (evaluated_at_nanos <= 999999999))))),
    CONSTRAINT belief_history_v1_exact_contract_check CHECK ((((belief_contract_version = 0) AND (subject_entity_id IS NULL) AND (predicate IS NULL) AND (organization_scope_id IS NULL) AND (household_scope_id IS NULL) AND (user_scope_id IS NULL) AND (robot_scope_id IS NULL) AND (task_scope_id IS NULL) AND (cardinality(visibility_groups) = 0) AND (privacy_class IS NULL) AND (projection_profile IS NULL) AND (stable_belief_key_bytes IS NULL) AND (stable_belief_key_sha256 IS NULL) AND (canonical_v1_bytes IS NULL) AND (canonical_v1_sha256 IS NULL) AND (projection_input_v1_bytes IS NULL) AND (projection_input_sha256 IS NULL) AND (replay_input_claim_count IS NULL) AND (replay_input_edge_count IS NULL) AND (replay_input_validator_count IS NULL) AND (projection_output_sha256 IS NULL) AND (projection_revision IS NULL) AND (projection_artifact_name IS NULL) AND (projection_artifact_sha256 IS NULL) AND (adjudicator_version IS NULL) AND (adjudicator_artifact_name IS NULL) AND (adjudicator_artifact_sha256 IS NULL) AND (cardinality(alternative_value_protobufs) = 0) AND (cardinality(alternative_value_sha256s) = 0)) OR ((belief_contract_version = 1) AND (subject_entity_id IS NOT NULL) AND (NOT (uuid_extract_version(subject_entity_id) IS DISTINCT FROM 7)) AND ((((predicate = 'owned_by'::text) AND (projection_profile = 'OWNED_BY_V1'::text)) OR ((predicate = 'normal_location'::text) AND (projection_profile = 'NORMAL_LOCATION_V1'::text)) OR ((predicate = 'observed_at'::text) AND (projection_profile = 'OBSERVED_AT_V1'::text)) OR ((predicate = 'inside'::text) AND (projection_profile = 'INSIDE_V1'::text)) OR ((predicate = 'on'::text) AND (projection_profile = 'ON_V1'::text)) OR ((predicate = 'in_room'::text) AND (projection_profile = 'IN_ROOM_V1'::text)) OR ((predicate = 'traversable'::text) AND (projection_profile = 'TRAVERSABLE_V1'::text))) IS TRUE) AND ((organization_scope_id IS NULL) OR (NOT (uuid_extract_version(organization_scope_id) IS DISTINCT FROM 7))) AND ((household_scope_id IS NULL) OR (NOT (uuid_extract_version(household_scope_id) IS DISTINCT FROM 7))) AND ((user_scope_id IS NULL) OR (NOT (uuid_extract_version(user_scope_id) IS DISTINCT FROM 7))) AND ((robot_scope_id IS NULL) OR (NOT (uuid_extract_version(robot_scope_id) IS DISTINCT FROM 7))) AND ((task_scope_id IS NULL) OR (NOT (uuid_extract_version(task_scope_id) IS DISTINCT FROM 7))) AND (cardinality(purpose_scope) = 1) AND engram.bounded_unique_ascii_tokens(visibility_groups, 64, 256) AND (privacy_class IS NOT NULL) AND (stable_belief_key_bytes IS NOT NULL) AND ((octet_length(stable_belief_key_bytes) >= 1) AND (octet_length(stable_belief_key_bytes) <= 1024)) AND (stable_belief_key_sha256 IS NOT NULL) AND (octet_length(stable_belief_key_sha256) = 32) AND (stable_belief_key_sha256 = public.digest(stable_belief_key_bytes, 'sha256'::text)) AND (canonical_v1_bytes IS NOT NULL) AND ((octet_length(canonical_v1_bytes) >= 1) AND (octet_length(canonical_v1_bytes) <= 4194304)) AND (canonical_v1_sha256 IS NOT NULL) AND (octet_length(canonical_v1_sha256) = 32) AND (canonical_v1_sha256 = public.digest(canonical_v1_bytes, 'sha256'::text)) AND (projection_input_v1_bytes IS NOT NULL) AND ((octet_length(projection_input_v1_bytes) >= 1) AND (octet_length(projection_input_v1_bytes) <= 4194304)) AND (projection_input_sha256 IS NOT NULL) AND (octet_length(projection_input_sha256) = 32) AND (projection_input_sha256 = public.digest(projection_input_v1_bytes, 'sha256'::text)) AND (replay_input_claim_count IS NOT NULL) AND ((replay_input_claim_count >= 1) AND (replay_input_claim_count <= 256)) AND (replay_input_edge_count IS NOT NULL) AND ((replay_input_edge_count >= 0) AND (replay_input_edge_count <= 1024)) AND (replay_input_validator_count IS NOT NULL) AND ((replay_input_validator_count >= 0) AND (replay_input_validator_count <= 4096)) AND (projection_output_sha256 IS NOT NULL) AND (projection_output_sha256 = canonical_v1_sha256) AND (projection_revision IS NOT NULL) AND ((projection_revision >= 1) AND (projection_revision <= '9223372036854775807'::bigint)) AND (projection_artifact_name IS NOT NULL) AND ((octet_length(projection_artifact_name) >= 1) AND (octet_length(projection_artifact_name) <= 256)) AND (projection_artifact_name = btrim(projection_artifact_name)) AND ((projection_artifact_name COLLATE "C") ~ '^[!-~]+$'::text) AND ((octet_length(projection_version) >= 1) AND (octet_length(projection_version) <= 256)) AND (projection_version = btrim(projection_version)) AND ((projection_version COLLATE "C") ~ '^[!-~]+$'::text) AND (projection_artifact_sha256 IS NOT NULL) AND (octet_length(projection_artifact_sha256) = 32) AND (adjudicator_version IS NOT NULL) AND ((octet_length(adjudicator_version) >= 1) AND (octet_length(adjudicator_version) <= 256)) AND (adjudicator_version = btrim(adjudicator_version)) AND ((adjudicator_version COLLATE "C") ~ '^[!-~]+$'::text) AND (adjudicator_artifact_name IS NOT NULL) AND ((octet_length(adjudicator_artifact_name) >= 1) AND (octet_length(adjudicator_artifact_name) <= 256)) AND (adjudicator_artifact_name = btrim(adjudicator_artifact_name)) AND ((adjudicator_artifact_name COLLATE "C") ~ '^[!-~]+$'::text) AND (adjudicator_artifact_sha256 IS NOT NULL) AND (octet_length(adjudicator_artifact_sha256) = 32)))),
    CONSTRAINT belief_history_v1_lineage_counts_check CHECK ((((belief_contract_version = 0) AND (expected_supporting_claim_count IS NULL) AND (expected_contradicting_claim_count IS NULL) AND (expected_unresolved_claim_count IS NULL) AND (expected_claim_edge_count IS NULL) AND (expected_validator_snapshot_count IS NULL) AND (lineage_manifest_sha256 IS NULL)) OR ((belief_contract_version = 1) AND (expected_supporting_claim_count IS NOT NULL) AND ((expected_supporting_claim_count >= 0) AND (expected_supporting_claim_count <= 65535)) AND (expected_contradicting_claim_count IS NOT NULL) AND ((expected_contradicting_claim_count >= 0) AND (expected_contradicting_claim_count <= 65535)) AND (expected_unresolved_claim_count IS NOT NULL) AND ((expected_unresolved_claim_count >= 0) AND (expected_unresolved_claim_count <= 65535)) AND (expected_claim_edge_count IS NOT NULL) AND ((expected_claim_edge_count >= 0) AND (expected_claim_edge_count <= 65535)) AND (expected_validator_snapshot_count IS NOT NULL) AND ((expected_validator_snapshot_count >= 0) AND (expected_validator_snapshot_count <= 65535)) AND (lineage_manifest_sha256 IS NOT NULL) AND (octet_length(lineage_manifest_sha256) = 32)))),
    CONSTRAINT belief_history_v1_recorded_time_check CHECK ((((belief_contract_version = 0) AND (recorded_at_seconds IS NULL) AND (recorded_at_nanos IS NULL)) OR ((belief_contract_version = 1) AND (recorded_at_seconds IS NOT NULL) AND ((recorded_at_seconds >= '-62135596800'::bigint) AND (recorded_at_seconds <= '253402300799'::bigint)) AND (recorded_at_nanos IS NOT NULL) AND ((recorded_at_nanos >= 0) AND (recorded_at_nanos <= 999999999)) AND (recorded_at = engram.protobuf_timestamp_projection(recorded_at_seconds, recorded_at_nanos))))),
    CONSTRAINT belief_history_v1_scope_time_check CHECK ((((belief_contract_version = 0) AND (scope_time IS NULL) AND (scope_valid_from_seconds IS NULL) AND (scope_valid_from_nanos IS NULL) AND (scope_valid_until_seconds IS NULL) AND (scope_valid_until_nanos IS NULL)) OR ((belief_contract_version = 1) AND (((scope_time IS NULL) AND (scope_valid_from_seconds IS NULL) AND (scope_valid_from_nanos IS NULL) AND (scope_valid_until_seconds IS NULL) AND (scope_valid_until_nanos IS NULL)) OR ((scope_time IS NOT NULL) AND engram.emp_time_interval(scope_time) AND (scope_valid_from_seconds IS NOT NULL) AND ((scope_valid_from_seconds >= '-62135596800'::bigint) AND (scope_valid_from_seconds <= '253402300799'::bigint)) AND (scope_valid_from_nanos IS NOT NULL) AND ((scope_valid_from_nanos >= 0) AND (scope_valid_from_nanos <= 999999999)) AND (((scope_valid_until_seconds IS NULL) AND (scope_valid_until_nanos IS NULL)) OR ((scope_valid_until_seconds IS NOT NULL) AND (scope_valid_until_nanos IS NOT NULL) AND ((scope_valid_until_seconds >= '-62135596800'::bigint) AND (scope_valid_until_seconds <= '253402300799'::bigint)) AND ((scope_valid_until_nanos >= 0) AND (scope_valid_until_nanos <= 999999999)) AND (ROW(scope_valid_until_seconds, scope_valid_until_nanos) > ROW(scope_valid_from_seconds, scope_valid_from_nanos)))) AND (lower(scope_time) = engram.protobuf_timestamp_projection(scope_valid_from_seconds, scope_valid_from_nanos)) AND (((scope_valid_until_seconds IS NULL) AND (upper(scope_time) IS NULL)) OR (upper(scope_time) = engram.protobuf_timestamp_upper_projection(scope_valid_until_seconds, scope_valid_until_nanos)))))))),
    CONSTRAINT belief_history_v1_valid_time_check CHECK ((((belief_contract_version = 0) AND (valid_time IS NULL) AND (valid_from_seconds IS NULL) AND (valid_from_nanos IS NULL) AND (valid_until_seconds IS NULL) AND (valid_until_nanos IS NULL)) OR ((belief_contract_version = 1) AND (valid_time IS NOT NULL) AND engram.emp_time_interval(valid_time) AND (valid_from_seconds IS NOT NULL) AND ((valid_from_seconds >= '-62135596800'::bigint) AND (valid_from_seconds <= '253402300799'::bigint)) AND (valid_from_nanos IS NOT NULL) AND ((valid_from_nanos >= 0) AND (valid_from_nanos <= 999999999)) AND (((valid_until_seconds IS NULL) AND (valid_until_nanos IS NULL)) OR ((valid_until_seconds IS NOT NULL) AND (valid_until_nanos IS NOT NULL) AND ((valid_until_seconds >= '-62135596800'::bigint) AND (valid_until_seconds <= '253402300799'::bigint)) AND ((valid_until_nanos >= 0) AND (valid_until_nanos <= 999999999)) AND (ROW(valid_until_seconds, valid_until_nanos) > ROW(valid_from_seconds, valid_from_nanos)))) AND (lower(valid_time) = engram.protobuf_timestamp_projection(valid_from_seconds, valid_from_nanos)) AND (((valid_until_seconds IS NULL) AND (upper(valid_time) IS NULL)) OR (upper(valid_time) = engram.protobuf_timestamp_upper_projection(valid_until_seconds, valid_until_nanos)))))),
    CONSTRAINT belief_history_v1_value_contract_check CHECK ((((belief_contract_version = 0) AND (selected_value IS NULL) AND (alternative_values IS NULL) AND (selected_value_protobuf IS NULL) AND (selected_value_sha256 IS NULL) AND (probability IS NULL) AND (status IS NULL)) OR ((belief_contract_version = 1) AND (alternative_values IS NOT NULL) AND (jsonb_typeof(alternative_values) = 'array'::text) AND (status IS NOT NULL) AND (((status = 'UNKNOWN'::engram.belief_status) AND (selected_value IS NULL) AND (selected_value_protobuf IS NULL) AND (selected_value_sha256 IS NULL) AND (cardinality(alternative_value_protobufs) = 0)) OR ((status = 'DISPUTED'::engram.belief_status) AND (selected_value IS NULL) AND (selected_value_protobuf IS NULL) AND (selected_value_sha256 IS NULL) AND (cardinality(alternative_value_protobufs) > 0)) OR ((status <> ALL (ARRAY['UNKNOWN'::engram.belief_status, 'DISPUTED'::engram.belief_status])) AND (selected_value IS NOT NULL) AND (selected_value_protobuf IS NOT NULL) AND ((octet_length(selected_value_protobuf) >= 1) AND (octet_length(selected_value_protobuf) <= 1048576)) AND (selected_value_sha256 IS NOT NULL) AND (octet_length(selected_value_sha256) = 32) AND (selected_value_sha256 = public.digest(selected_value_protobuf, 'sha256'::text)))) AND engram.bounded_canonical_byte_values(alternative_value_protobufs, alternative_value_sha256s, 64, 1048576, 4194304) AND (jsonb_array_length(alternative_values) = cardinality(alternative_value_protobufs)) AND (probability IS NOT NULL) AND ((probability >= (0.0)::double precision) AND (probability <= (1.0)::double precision)) AND (probability <> ALL (ARRAY['Infinity'::double precision, '-Infinity'::double precision, 'NaN'::double precision])))))
);

ALTER TABLE ONLY engram.belief_history FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.belief_history OWNER TO engram_owner;

--
-- Name: belief_history_claim_edges; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.belief_history_claim_edges (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    edge_id uuid NOT NULL,
    belief_contract_version smallint DEFAULT 1 NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT belief_history_claim_edges_v1_contract_check CHECK (((belief_contract_version = 1) AND (NOT (uuid_extract_version(edge_id) IS DISTINCT FROM 7)) AND ((projection_revision >= 1) AND (projection_revision <= '9223372036854775807'::bigint)) AND (cardinality(purpose_scope) > 0)))
);

ALTER TABLE ONLY engram.belief_history_claim_edges FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.belief_history_claim_edges OWNER TO engram_owner;

--
-- Name: belief_history_claims; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.belief_history_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    claim_id uuid NOT NULL,
    relationship engram.claim_edge_kind NOT NULL,
    purpose_scope text[] NOT NULL,
    belief_contract_version smallint DEFAULT 0 NOT NULL,
    belief_id uuid,
    projection_revision bigint,
    CONSTRAINT belief_history_claims_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT belief_history_claims_relationship_check CHECK ((relationship = ANY (ARRAY['SUPPORTS'::engram.claim_edge_kind, 'CONTRADICTS'::engram.claim_edge_kind]))),
    CONSTRAINT belief_history_claims_v1_contract_check CHECK ((((belief_contract_version = 0) AND (belief_id IS NULL) AND (projection_revision IS NULL)) OR ((belief_contract_version = 1) AND (belief_id IS NOT NULL) AND (NOT (uuid_extract_version(belief_id) IS DISTINCT FROM 7)) AND (projection_revision IS NOT NULL) AND ((projection_revision >= 1) AND (projection_revision <= '9223372036854775807'::bigint)))))
);

ALTER TABLE ONLY engram.belief_history_claims FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.belief_history_claims OWNER TO engram_owner;

--
-- Name: belief_history_replay_claim_edges; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.belief_history_replay_claim_edges (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    belief_contract_version smallint DEFAULT 1 CONSTRAINT belief_history_replay_claim_ed_belief_contract_version_not_null NOT NULL,
    edge_id uuid NOT NULL,
    claim_edge_contract_version smallint DEFAULT 1 CONSTRAINT belief_history_replay_claim_claim_edge_contract_versio_not_null NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT belief_history_replay_claim_edges_v1_contract_check CHECK (((belief_contract_version = 1) AND (claim_edge_contract_version = 1) AND ((projection_revision >= 1) AND (projection_revision <= '9223372036854775807'::bigint)) AND (cardinality(purpose_scope) > 0)))
);

ALTER TABLE ONLY engram.belief_history_replay_claim_edges FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.belief_history_replay_claim_edges OWNER TO engram_owner;

--
-- Name: belief_history_replay_claims; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.belief_history_replay_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    belief_contract_version smallint DEFAULT 1 NOT NULL,
    claim_id uuid NOT NULL,
    claim_contract_version smallint DEFAULT 1 NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT belief_history_replay_claims_v1_contract_check CHECK (((belief_contract_version = 1) AND (claim_contract_version = 1) AND ((projection_revision >= 1) AND (projection_revision <= '9223372036854775807'::bigint)) AND (cardinality(purpose_scope) > 0)))
);

ALTER TABLE ONLY engram.belief_history_replay_claims FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.belief_history_replay_claims OWNER TO engram_owner;

--
-- Name: belief_history_replay_validators; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.belief_history_replay_validators (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    belief_contract_version smallint DEFAULT 1 CONSTRAINT belief_history_replay_validato_belief_contract_version_not_null NOT NULL,
    validator_kind text NOT NULL,
    validation_target_bytes bytea CONSTRAINT belief_history_replay_validato_validation_target_bytes_not_null NOT NULL,
    validation_target_sha256 bytea CONSTRAINT belief_history_replay_validat_validation_target_sha256_not_null NOT NULL,
    validation_target_kind text CONSTRAINT belief_history_replay_validator_validation_target_kind_not_null NOT NULL,
    target_claim_id uuid NOT NULL,
    second_target_claim_id uuid,
    relation_edge_id uuid,
    evaluated_at_seconds bigint NOT NULL,
    evaluated_at_nanos integer NOT NULL,
    validator_contract_version smallint CONSTRAINT belief_history_replay_valid_validator_contract_version_not_null NOT NULL,
    validator_version text NOT NULL,
    verdict text NOT NULL,
    reason_codes text[] NOT NULL,
    canonical_result_bytes bytea CONSTRAINT belief_history_replay_validator_canonical_result_bytes_not_null NOT NULL,
    canonical_result_sha256 bytea CONSTRAINT belief_history_replay_validato_canonical_result_sha256_not_null NOT NULL,
    validator_input_sha256 bytea CONSTRAINT belief_history_replay_validator_validator_input_sha256_not_null NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT belief_history_replay_validators_v1_contract_check CHECK (((belief_contract_version = 1) AND ((projection_revision >= 1) AND (projection_revision <= '9223372036854775807'::bigint)) AND ((octet_length(validator_kind) >= 1) AND (octet_length(validator_kind) <= 128)) AND (validator_kind = btrim(validator_kind)) AND ((validator_kind COLLATE "C") ~ '^[!-~]+$'::text) AND ((octet_length(validation_target_bytes) >= 1) AND (octet_length(validation_target_bytes) <= 1024)) AND (octet_length(validation_target_sha256) = 32) AND (validation_target_sha256 = public.digest(validation_target_bytes, 'sha256'::text)) AND (((validator_kind = ANY (ARRAY['SCHEMA'::text, 'SIGNATURE'::text, 'SOURCE_REGISTRATION'::text, 'EXPIRY'::text])) AND (validation_target_kind = 'CLAIM'::text) AND (second_target_claim_id IS NULL) AND (relation_edge_id IS NULL)) OR ((validator_kind = 'EXACT_CONTRADICTION'::text) AND (validation_target_kind = 'CLAIM_PAIR'::text) AND (second_target_claim_id IS NOT NULL) AND (target_claim_id < second_target_claim_id) AND (relation_edge_id IS NOT NULL)) OR ((validator_kind = 'SIMPLE_TEMPORAL'::text) AND (validation_target_kind = 'CLAIM_PAIR'::text) AND (second_target_claim_id IS NOT NULL) AND (target_claim_id < second_target_claim_id))) AND ((evaluated_at_seconds >= '-62135596800'::bigint) AND (evaluated_at_seconds <= '253402300799'::bigint)) AND ((evaluated_at_nanos >= 0) AND (evaluated_at_nanos <= 999999999)) AND (validator_contract_version = 0) AND ((octet_length(validator_version) >= 1) AND (octet_length(validator_version) <= 256)) AND (validator_version = btrim(validator_version)) AND ((validator_version COLLATE "C") ~ '^[!-~]+$'::text) AND (verdict = ANY (ARRAY['SUPPORT'::text, 'CONTRADICT'::text, 'UNKNOWN'::text])) AND engram.bounded_unique_ascii_tokens(reason_codes, 64, 128) AND ((octet_length(canonical_result_bytes) >= 1) AND (octet_length(canonical_result_bytes) <= 1048576)) AND (octet_length(canonical_result_sha256) = 32) AND (canonical_result_sha256 = public.digest(canonical_result_bytes, 'sha256'::text)) AND (octet_length(validator_input_sha256) = 32) AND (cardinality(purpose_scope) > 0)))
);

ALTER TABLE ONLY engram.belief_history_replay_validators FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.belief_history_replay_validators OWNER TO engram_owner;

--
-- Name: belief_history_unresolved_claims; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.belief_history_unresolved_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    claim_id uuid NOT NULL,
    belief_contract_version smallint DEFAULT 1 CONSTRAINT belief_history_unresolved_clai_belief_contract_version_not_null NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT belief_history_unresolved_claims_v1_contract_check CHECK (((belief_contract_version = 1) AND ((projection_revision >= 1) AND (projection_revision <= '9223372036854775807'::bigint)) AND (cardinality(purpose_scope) > 0)))
);

ALTER TABLE ONLY engram.belief_history_unresolved_claims FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.belief_history_unresolved_claims OWNER TO engram_owner;

--
-- Name: belief_history_validator_snapshots; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.belief_history_validator_snapshots (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    belief_contract_version smallint DEFAULT 1 CONSTRAINT belief_history_validator_snaps_belief_contract_version_not_null NOT NULL,
    validator_kind text NOT NULL,
    validation_target_bytes bytea CONSTRAINT belief_history_validator_snaps_validation_target_bytes_not_null NOT NULL,
    validation_target_sha256 bytea CONSTRAINT belief_history_validator_snap_validation_target_sha256_not_null NOT NULL,
    validator_contract_version smallint CONSTRAINT belief_history_validator_sn_validator_contract_version_not_null NOT NULL,
    validator_version text NOT NULL,
    verdict text NOT NULL,
    reason_codes text[] NOT NULL,
    canonical_result_bytes bytea CONSTRAINT belief_history_validator_snapsh_canonical_result_bytes_not_null NOT NULL,
    canonical_result_sha256 bytea CONSTRAINT belief_history_validator_snaps_canonical_result_sha256_not_null NOT NULL,
    validator_input_sha256 bytea CONSTRAINT belief_history_validator_snapsh_validator_input_sha256_not_null NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT belief_history_validator_snapshots_v1_contract_check CHECK (((belief_contract_version = 1) AND ((projection_revision >= 1) AND (projection_revision <= '9223372036854775807'::bigint)) AND ((octet_length(validator_kind) >= 1) AND (octet_length(validator_kind) <= 128)) AND (validator_kind = btrim(validator_kind)) AND ((validator_kind COLLATE "C") ~ '^[!-~]+$'::text) AND ((octet_length(validation_target_bytes) >= 1) AND (octet_length(validation_target_bytes) <= 1024)) AND (octet_length(validation_target_sha256) = 32) AND (validation_target_sha256 = public.digest(validation_target_bytes, 'sha256'::text)) AND (validator_contract_version = 0) AND ((octet_length(validator_version) >= 1) AND (octet_length(validator_version) <= 256)) AND (validator_version = btrim(validator_version)) AND ((validator_version COLLATE "C") ~ '^[!-~]+$'::text) AND (verdict = ANY (ARRAY['SUPPORT'::text, 'CONTRADICT'::text, 'UNKNOWN'::text])) AND engram.bounded_unique_ascii_tokens(reason_codes, 64, 128) AND ((octet_length(canonical_result_bytes) >= 1) AND (octet_length(canonical_result_bytes) <= 1048576)) AND (octet_length(canonical_result_sha256) = 32) AND (canonical_result_sha256 = public.digest(canonical_result_bytes, 'sha256'::text)) AND (octet_length(validator_input_sha256) = 32) AND (cardinality(purpose_scope) > 0)))
);

ALTER TABLE ONLY engram.belief_history_validator_snapshots FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.belief_history_validator_snapshots OWNER TO engram_owner;

--
-- Name: belief_projection_outbox; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.belief_projection_outbox (
    outbox_sequence bigint NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    projection_output_sha256 bytea NOT NULL,
    enqueued_at timestamp with time zone NOT NULL,
    enqueued_at_seconds bigint NOT NULL,
    enqueued_at_nanos integer NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT belief_projection_outbox_check CHECK ((enqueued_at = engram.protobuf_timestamp_projection(enqueued_at_seconds, enqueued_at_nanos))),
    CONSTRAINT belief_projection_outbox_enqueued_at_nanos_check CHECK (((enqueued_at_nanos >= 0) AND (enqueued_at_nanos <= 999999999))),
    CONSTRAINT belief_projection_outbox_enqueued_at_seconds_check CHECK (((enqueued_at_seconds >= '-62135596800'::bigint) AND (enqueued_at_seconds <= '253402300799'::bigint))),
    CONSTRAINT belief_projection_outbox_projection_output_sha256_check CHECK ((octet_length(projection_output_sha256) = 32)),
    CONSTRAINT belief_projection_outbox_projection_revision_check CHECK (((projection_revision >= 1) AND (projection_revision <= '9223372036854775807'::bigint))),
    CONSTRAINT belief_projection_outbox_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.belief_projection_outbox FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.belief_projection_outbox OWNER TO engram_owner;

--
-- Name: belief_projection_outbox_outbox_sequence_seq; Type: SEQUENCE; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_projection_outbox ALTER COLUMN outbox_sequence ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME engram.belief_projection_outbox_outbox_sequence_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);


--
-- Name: beliefs_current; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.beliefs_current (
    belief_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    subject_entity_id uuid NOT NULL,
    predicate text NOT NULL,
    selected_value jsonb,
    alternative_values jsonb DEFAULT '[]'::jsonb NOT NULL,
    probability double precision NOT NULL,
    status engram.belief_status NOT NULL,
    valid_time tstzrange NOT NULL,
    computed_at timestamp with time zone NOT NULL,
    projection_version text NOT NULL,
    adjudicator_version text NOT NULL,
    independent_evidence_count bigint DEFAULT 0 NOT NULL,
    organization_scope_id uuid,
    household_scope_id uuid,
    user_scope_id uuid,
    robot_scope_id uuid,
    task_scope_id uuid,
    purpose_scope text[] NOT NULL,
    scope_time tstzrange,
    privacy_class engram.privacy_class NOT NULL,
    actionability_summary jsonb DEFAULT '{}'::jsonb NOT NULL,
    belief_contract_version smallint DEFAULT 0 NOT NULL,
    stable_belief_key_bytes bytea,
    stable_belief_key_sha256 bytea,
    selected_value_protobuf bytea,
    selected_value_sha256 bytea,
    alternative_value_protobufs bytea[] DEFAULT ARRAY[]::bytea[] NOT NULL,
    alternative_value_sha256s bytea[] DEFAULT ARRAY[]::bytea[] NOT NULL,
    canonical_v1_bytes bytea,
    canonical_v1_sha256 bytea,
    projection_input_sha256 bytea,
    projection_output_sha256 bytea,
    projection_revision bigint,
    latest_belief_history_id uuid,
    projection_artifact_name text,
    projection_artifact_sha256 bytea,
    adjudicator_artifact_name text,
    adjudicator_artifact_sha256 bytea,
    valid_from_seconds bigint,
    valid_from_nanos integer,
    valid_until_seconds bigint,
    valid_until_nanos integer,
    scope_valid_from_seconds bigint,
    scope_valid_from_nanos integer,
    scope_valid_until_seconds bigint,
    scope_valid_until_nanos integer,
    evaluated_at_seconds bigint,
    evaluated_at_nanos integer,
    computed_at_seconds bigint,
    computed_at_nanos integer,
    expected_supporting_claim_count integer,
    expected_contradicting_claim_count integer,
    expected_unresolved_claim_count integer,
    expected_claim_edge_count integer,
    expected_validator_snapshot_count integer,
    lineage_manifest_sha256 bytea,
    visibility_groups text[] DEFAULT ARRAY[]::text[] NOT NULL,
    projection_profile text,
    CONSTRAINT beliefs_current_actionability_summary_check CHECK ((jsonb_typeof(actionability_summary) = 'object'::text)),
    CONSTRAINT beliefs_current_adjudicator_version_check CHECK ((btrim(adjudicator_version) <> ''::text)),
    CONSTRAINT beliefs_current_alternative_values_check CHECK ((jsonb_typeof(alternative_values) = 'array'::text)),
    CONSTRAINT beliefs_current_belief_id_check CHECK ((NOT (uuid_extract_version(belief_id) IS DISTINCT FROM 7))),
    CONSTRAINT beliefs_current_contract_version_check CHECK ((belief_contract_version = ANY (ARRAY[0, 1]))),
    CONSTRAINT beliefs_current_household_scope_id_check CHECK (((household_scope_id IS NULL) OR (NOT (uuid_extract_version(household_scope_id) IS DISTINCT FROM 7)))),
    CONSTRAINT beliefs_current_independent_evidence_count_check CHECK (((independent_evidence_count >= 0) AND (independent_evidence_count <= '4294967295'::bigint))),
    CONSTRAINT beliefs_current_organization_scope_id_check CHECK (((organization_scope_id IS NULL) OR (NOT (uuid_extract_version(organization_scope_id) IS DISTINCT FROM 7)))),
    CONSTRAINT beliefs_current_predicate_check CHECK ((btrim(predicate) <> ''::text)),
    CONSTRAINT beliefs_current_probability_check CHECK (((probability >= (0.0)::double precision) AND (probability <= (1.0)::double precision))),
    CONSTRAINT beliefs_current_projection_version_check CHECK ((btrim(projection_version) <> ''::text)),
    CONSTRAINT beliefs_current_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT beliefs_current_robot_scope_id_check CHECK (((robot_scope_id IS NULL) OR (NOT (uuid_extract_version(robot_scope_id) IS DISTINCT FROM 7)))),
    CONSTRAINT beliefs_current_scope_time_check CHECK (((scope_time IS NULL) OR engram.emp_time_interval(scope_time))),
    CONSTRAINT beliefs_current_task_scope_id_check CHECK (((task_scope_id IS NULL) OR (NOT (uuid_extract_version(task_scope_id) IS DISTINCT FROM 7)))),
    CONSTRAINT beliefs_current_user_scope_id_check CHECK (((user_scope_id IS NULL) OR (NOT (uuid_extract_version(user_scope_id) IS DISTINCT FROM 7)))),
    CONSTRAINT beliefs_current_v1_computed_time_check CHECK ((((belief_contract_version = 0) AND (computed_at_seconds IS NULL) AND (computed_at_nanos IS NULL)) OR ((belief_contract_version = 1) AND (computed_at_seconds IS NOT NULL) AND ((computed_at_seconds >= '-62135596800'::bigint) AND (computed_at_seconds <= '253402300799'::bigint)) AND (computed_at_nanos IS NOT NULL) AND ((computed_at_nanos >= 0) AND (computed_at_nanos <= 999999999)) AND (computed_at = engram.protobuf_timestamp_projection(computed_at_seconds, computed_at_nanos))))),
    CONSTRAINT beliefs_current_v1_deferred_fields_check CHECK (((belief_contract_version = 0) OR ((independent_evidence_count = 0) AND (actionability_summary = '{}'::jsonb)))),
    CONSTRAINT beliefs_current_v1_evaluated_time_check CHECK ((((belief_contract_version = 0) AND (evaluated_at_seconds IS NULL) AND (evaluated_at_nanos IS NULL)) OR ((belief_contract_version = 1) AND (evaluated_at_seconds IS NOT NULL) AND ((evaluated_at_seconds >= '-62135596800'::bigint) AND (evaluated_at_seconds <= '253402300799'::bigint)) AND (evaluated_at_nanos IS NOT NULL) AND ((evaluated_at_nanos >= 0) AND (evaluated_at_nanos <= 999999999))))),
    CONSTRAINT beliefs_current_v1_exact_contract_check CHECK ((((belief_contract_version = 0) AND (stable_belief_key_bytes IS NULL) AND (stable_belief_key_sha256 IS NULL) AND (canonical_v1_bytes IS NULL) AND (canonical_v1_sha256 IS NULL) AND (projection_input_sha256 IS NULL) AND (projection_output_sha256 IS NULL) AND (projection_revision IS NULL) AND (latest_belief_history_id IS NULL) AND (projection_artifact_name IS NULL) AND (projection_artifact_sha256 IS NULL) AND (adjudicator_artifact_name IS NULL) AND (adjudicator_artifact_sha256 IS NULL) AND (cardinality(visibility_groups) = 0) AND (projection_profile IS NULL) AND (cardinality(alternative_value_protobufs) = 0) AND (cardinality(alternative_value_sha256s) = 0)) OR ((belief_contract_version = 1) AND (stable_belief_key_bytes IS NOT NULL) AND ((octet_length(stable_belief_key_bytes) >= 1) AND (octet_length(stable_belief_key_bytes) <= 1024)) AND (stable_belief_key_sha256 IS NOT NULL) AND (octet_length(stable_belief_key_sha256) = 32) AND (stable_belief_key_sha256 = public.digest(stable_belief_key_bytes, 'sha256'::text)) AND (canonical_v1_bytes IS NOT NULL) AND ((octet_length(canonical_v1_bytes) >= 1) AND (octet_length(canonical_v1_bytes) <= 4194304)) AND (canonical_v1_sha256 IS NOT NULL) AND (octet_length(canonical_v1_sha256) = 32) AND (canonical_v1_sha256 = public.digest(canonical_v1_bytes, 'sha256'::text)) AND (projection_input_sha256 IS NOT NULL) AND (octet_length(projection_input_sha256) = 32) AND (projection_output_sha256 IS NOT NULL) AND (projection_output_sha256 = canonical_v1_sha256) AND (projection_revision IS NOT NULL) AND ((projection_revision >= 1) AND (projection_revision <= '9223372036854775807'::bigint)) AND (latest_belief_history_id IS NOT NULL) AND (NOT (uuid_extract_version(latest_belief_history_id) IS DISTINCT FROM 7)) AND (projection_artifact_name IS NOT NULL) AND ((octet_length(projection_artifact_name) >= 1) AND (octet_length(projection_artifact_name) <= 256)) AND (projection_artifact_name = btrim(projection_artifact_name)) AND ((projection_artifact_name COLLATE "C") ~ '^[!-~]+$'::text) AND ((octet_length(projection_version) >= 1) AND (octet_length(projection_version) <= 256)) AND (projection_version = btrim(projection_version)) AND ((projection_version COLLATE "C") ~ '^[!-~]+$'::text) AND (projection_artifact_sha256 IS NOT NULL) AND (octet_length(projection_artifact_sha256) = 32) AND (adjudicator_artifact_name IS NOT NULL) AND ((octet_length(adjudicator_artifact_name) >= 1) AND (octet_length(adjudicator_artifact_name) <= 256)) AND (adjudicator_artifact_name = btrim(adjudicator_artifact_name)) AND ((adjudicator_artifact_name COLLATE "C") ~ '^[!-~]+$'::text) AND ((octet_length(adjudicator_version) >= 1) AND (octet_length(adjudicator_version) <= 256)) AND (adjudicator_version = btrim(adjudicator_version)) AND ((adjudicator_version COLLATE "C") ~ '^[!-~]+$'::text) AND (adjudicator_artifact_sha256 IS NOT NULL) AND (octet_length(adjudicator_artifact_sha256) = 32) AND ((((predicate = 'owned_by'::text) AND (projection_profile = 'OWNED_BY_V1'::text)) OR ((predicate = 'normal_location'::text) AND (projection_profile = 'NORMAL_LOCATION_V1'::text)) OR ((predicate = 'observed_at'::text) AND (projection_profile = 'OBSERVED_AT_V1'::text)) OR ((predicate = 'inside'::text) AND (projection_profile = 'INSIDE_V1'::text)) OR ((predicate = 'on'::text) AND (projection_profile = 'ON_V1'::text)) OR ((predicate = 'in_room'::text) AND (projection_profile = 'IN_ROOM_V1'::text)) OR ((predicate = 'traversable'::text) AND (projection_profile = 'TRAVERSABLE_V1'::text))) IS TRUE) AND (cardinality(purpose_scope) = 1) AND engram.bounded_unique_ascii_tokens(visibility_groups, 64, 256)))),
    CONSTRAINT beliefs_current_v1_lineage_counts_check CHECK ((((belief_contract_version = 0) AND (expected_supporting_claim_count IS NULL) AND (expected_contradicting_claim_count IS NULL) AND (expected_unresolved_claim_count IS NULL) AND (expected_claim_edge_count IS NULL) AND (expected_validator_snapshot_count IS NULL) AND (lineage_manifest_sha256 IS NULL)) OR ((belief_contract_version = 1) AND (expected_supporting_claim_count IS NOT NULL) AND ((expected_supporting_claim_count >= 0) AND (expected_supporting_claim_count <= 65535)) AND (expected_contradicting_claim_count IS NOT NULL) AND ((expected_contradicting_claim_count >= 0) AND (expected_contradicting_claim_count <= 65535)) AND (expected_unresolved_claim_count IS NOT NULL) AND ((expected_unresolved_claim_count >= 0) AND (expected_unresolved_claim_count <= 65535)) AND (expected_claim_edge_count IS NOT NULL) AND ((expected_claim_edge_count >= 0) AND (expected_claim_edge_count <= 65535)) AND (expected_validator_snapshot_count IS NOT NULL) AND ((expected_validator_snapshot_count >= 0) AND (expected_validator_snapshot_count <= 65535)) AND (lineage_manifest_sha256 IS NOT NULL) AND (octet_length(lineage_manifest_sha256) = 32)))),
    CONSTRAINT beliefs_current_v1_scope_time_check CHECK ((((belief_contract_version = 0) AND (scope_valid_from_seconds IS NULL) AND (scope_valid_from_nanos IS NULL) AND (scope_valid_until_seconds IS NULL) AND (scope_valid_until_nanos IS NULL)) OR ((belief_contract_version = 1) AND (((scope_time IS NULL) AND (scope_valid_from_seconds IS NULL) AND (scope_valid_from_nanos IS NULL) AND (scope_valid_until_seconds IS NULL) AND (scope_valid_until_nanos IS NULL)) OR ((scope_time IS NOT NULL) AND (scope_valid_from_seconds IS NOT NULL) AND ((scope_valid_from_seconds >= '-62135596800'::bigint) AND (scope_valid_from_seconds <= '253402300799'::bigint)) AND (scope_valid_from_nanos IS NOT NULL) AND ((scope_valid_from_nanos >= 0) AND (scope_valid_from_nanos <= 999999999)) AND (((scope_valid_until_seconds IS NULL) AND (scope_valid_until_nanos IS NULL)) OR ((scope_valid_until_seconds IS NOT NULL) AND (scope_valid_until_nanos IS NOT NULL) AND ((scope_valid_until_seconds >= '-62135596800'::bigint) AND (scope_valid_until_seconds <= '253402300799'::bigint)) AND ((scope_valid_until_nanos >= 0) AND (scope_valid_until_nanos <= 999999999)) AND (ROW(scope_valid_until_seconds, scope_valid_until_nanos) > ROW(scope_valid_from_seconds, scope_valid_from_nanos)))) AND (lower(scope_time) = engram.protobuf_timestamp_projection(scope_valid_from_seconds, scope_valid_from_nanos)) AND (((scope_valid_until_seconds IS NULL) AND (upper(scope_time) IS NULL)) OR (upper(scope_time) = engram.protobuf_timestamp_upper_projection(scope_valid_until_seconds, scope_valid_until_nanos)))))))),
    CONSTRAINT beliefs_current_v1_valid_time_check CHECK ((((belief_contract_version = 0) AND (valid_from_seconds IS NULL) AND (valid_from_nanos IS NULL) AND (valid_until_seconds IS NULL) AND (valid_until_nanos IS NULL)) OR ((belief_contract_version = 1) AND (valid_from_seconds IS NOT NULL) AND ((valid_from_seconds >= '-62135596800'::bigint) AND (valid_from_seconds <= '253402300799'::bigint)) AND (valid_from_nanos IS NOT NULL) AND ((valid_from_nanos >= 0) AND (valid_from_nanos <= 999999999)) AND (((valid_until_seconds IS NULL) AND (valid_until_nanos IS NULL)) OR ((valid_until_seconds IS NOT NULL) AND (valid_until_nanos IS NOT NULL) AND ((valid_until_seconds >= '-62135596800'::bigint) AND (valid_until_seconds <= '253402300799'::bigint)) AND ((valid_until_nanos >= 0) AND (valid_until_nanos <= 999999999)) AND (ROW(valid_until_seconds, valid_until_nanos) > ROW(valid_from_seconds, valid_from_nanos)))) AND (lower(valid_time) = engram.protobuf_timestamp_projection(valid_from_seconds, valid_from_nanos)) AND (((valid_until_seconds IS NULL) AND (upper(valid_time) IS NULL)) OR (upper(valid_time) = engram.protobuf_timestamp_upper_projection(valid_until_seconds, valid_until_nanos)))))),
    CONSTRAINT beliefs_current_v1_value_contract_check CHECK ((((belief_contract_version = 0) AND (selected_value_protobuf IS NULL) AND (selected_value_sha256 IS NULL)) OR ((belief_contract_version = 1) AND (((status = 'UNKNOWN'::engram.belief_status) AND (selected_value IS NULL) AND (selected_value_protobuf IS NULL) AND (selected_value_sha256 IS NULL) AND (cardinality(alternative_value_protobufs) = 0)) OR ((status = 'DISPUTED'::engram.belief_status) AND (selected_value IS NULL) AND (selected_value_protobuf IS NULL) AND (selected_value_sha256 IS NULL) AND (cardinality(alternative_value_protobufs) > 0)) OR ((status <> ALL (ARRAY['UNKNOWN'::engram.belief_status, 'DISPUTED'::engram.belief_status])) AND (selected_value IS NOT NULL) AND (selected_value_protobuf IS NOT NULL) AND ((octet_length(selected_value_protobuf) >= 1) AND (octet_length(selected_value_protobuf) <= 1048576)) AND (selected_value_sha256 IS NOT NULL) AND (octet_length(selected_value_sha256) = 32) AND (selected_value_sha256 = public.digest(selected_value_protobuf, 'sha256'::text)))) AND engram.bounded_canonical_byte_values(alternative_value_protobufs, alternative_value_sha256s, 64, 1048576, 4194304) AND (jsonb_array_length(alternative_values) = cardinality(alternative_value_protobufs)) AND (probability <> ALL (ARRAY['Infinity'::double precision, '-Infinity'::double precision, 'NaN'::double precision]))))),
    CONSTRAINT beliefs_current_valid_time_check CHECK (engram.emp_time_interval(valid_time))
);

ALTER TABLE ONLY engram.beliefs_current FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.beliefs_current OWNER TO engram_owner;

--
-- Name: claim_edges; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.claim_edges (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    from_claim_id uuid NOT NULL,
    to_claim_id uuid,
    edge_kind engram.claim_edge_kind NOT NULL,
    source_event_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    claim_edge_contract_version smallint DEFAULT 1 NOT NULL,
    edge_id uuid,
    target_event_id uuid,
    target_evidence_reference_ordinal integer,
    proposed_by_actor_id uuid,
    proposer_type text,
    proposer_version text,
    model_id uuid,
    model_content_hash bytea,
    input_hash bytea,
    prompt_hash bytea,
    authority_id uuid,
    authority_epoch numeric(20,0),
    metadata jsonb,
    metadata_protobuf bytea,
    metadata_sha256 bytea,
    canonical_v1_bytes bytea,
    canonical_v1_sha256 bytea,
    append_request_sha256 bytea,
    recorded_at timestamp with time zone,
    recorded_at_seconds bigint,
    recorded_at_nanos integer,
    CONSTRAINT claim_edges_check CHECK ((from_claim_id <> to_claim_id)),
    CONSTRAINT claim_edges_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT claim_edges_v1_authority_check CHECK (((claim_edge_contract_version = 0) OR ((authority_id IS NULL) AND (authority_epoch IS NULL)) OR ((authority_id IS NOT NULL) AND (authority_epoch IS NOT NULL) AND (NOT (uuid_extract_version(authority_id) IS DISTINCT FROM 7)) AND ((authority_epoch >= (0)::numeric) AND (authority_epoch <= '18446744073709551615'::numeric))))),
    CONSTRAINT claim_edges_v1_canonical_bytes_check CHECK (((claim_edge_contract_version = 0) OR ((octet_length(canonical_v1_bytes) >= 1) AND (octet_length(canonical_v1_bytes) <= 270336) AND (octet_length(canonical_v1_sha256) = 32) AND (canonical_v1_sha256 = public.digest(canonical_v1_bytes, 'sha256'::text)) AND (append_request_sha256 = canonical_v1_sha256)))),
    CONSTRAINT claim_edges_v1_evidence_kind_check CHECK (((claim_edge_contract_version = 0) OR (to_claim_id IS NOT NULL) OR (edge_kind = ANY (ARRAY['SUPPORTS'::engram.claim_edge_kind, 'CONTRADICTS'::engram.claim_edge_kind, 'DERIVED_FROM'::engram.claim_edge_kind, 'DEPENDS_ON'::engram.claim_edge_kind])))),
    CONSTRAINT claim_edges_v1_evidence_ordinal_check CHECK (((claim_edge_contract_version = 0) OR (target_evidence_reference_ordinal IS NULL) OR ((target_evidence_reference_ordinal >= 0) AND (target_evidence_reference_ordinal <= 255)))),
    CONSTRAINT claim_edges_v1_identity_check CHECK (((claim_edge_contract_version = 0) OR (NOT (uuid_extract_version(edge_id) IS DISTINCT FROM 7)))),
    CONSTRAINT claim_edges_v1_metadata_check CHECK (((claim_edge_contract_version = 0) OR ((jsonb_typeof(metadata) = 'object'::text) AND (pg_column_size(metadata) <= 2097152) AND ((octet_length(metadata_protobuf) >= 0) AND (octet_length(metadata_protobuf) <= 262144)) AND (octet_length(metadata_sha256) = 32) AND (metadata_sha256 = public.digest(metadata_protobuf, 'sha256'::text))))),
    CONSTRAINT claim_edges_v1_model_provenance_check CHECK (((claim_edge_contract_version = 0) OR ((proposer_type = ANY (ARRAY['HUMAN'::text, 'ROBOT'::text, 'MODEL'::text, 'SERVICE'::text, 'EXTERNAL_SYSTEM'::text])) AND (NULLIF(btrim(proposer_version), ''::text) IS NOT NULL) AND (octet_length(proposer_version) <= 256) AND ((proposer_version COLLATE "C") ~ '^[!-~]+$'::text) AND (((proposer_type = 'MODEL'::text) AND (model_id IS NOT NULL) AND (NOT (uuid_extract_version(model_id) IS DISTINCT FROM 7)) AND (model_content_hash IS NOT NULL) AND (octet_length(model_content_hash) = 32) AND (input_hash IS NOT NULL) AND (octet_length(input_hash) = 32) AND (prompt_hash IS NOT NULL) AND (octet_length(prompt_hash) = 32)) OR ((proposer_type <> 'MODEL'::text) AND (model_id IS NULL) AND (model_content_hash IS NULL) AND (input_hash IS NULL) AND (prompt_hash IS NULL)))))),
    CONSTRAINT claim_edges_v1_no_self_loop_check CHECK (((claim_edge_contract_version = 0) OR (to_claim_id IS NULL) OR (from_claim_id <> to_claim_id))),
    CONSTRAINT claim_edges_v1_one_target_check CHECK (((claim_edge_contract_version = 0) OR (((to_claim_id IS NOT NULL) AND (target_event_id IS NULL) AND (target_evidence_reference_ordinal IS NULL)) OR ((to_claim_id IS NULL) AND (target_event_id IS NOT NULL) AND (target_evidence_reference_ordinal IS NOT NULL))))),
    CONSTRAINT claim_edges_v1_purpose_check CHECK (((claim_edge_contract_version = 0) OR engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256))),
    CONSTRAINT claim_edges_v1_record_time_check CHECK (((claim_edge_contract_version = 0) OR ((recorded_at_seconds >= '-62135596800'::bigint) AND (recorded_at_seconds <= '253402300799'::bigint) AND (recorded_at_nanos >= 0) AND (recorded_at_nanos <= 999999999) AND ((recorded_at_nanos % 1000) = 0) AND (recorded_at = engram.protobuf_timestamp_projection(recorded_at_seconds, recorded_at_nanos))))),
    CONSTRAINT claim_edges_v1_symmetric_order_check CHECK (((claim_edge_contract_version = 0) OR (to_claim_id IS NULL) OR (edge_kind <> ALL (ARRAY['CONTRADICTS'::engram.claim_edge_kind, 'SAME_PROPOSITION_AS'::engram.claim_edge_kind])) OR (from_claim_id < to_claim_id))),
    CONSTRAINT claim_edges_versioned_contract_check CHECK ((((claim_edge_contract_version = 0) AND (to_claim_id IS NOT NULL) AND (edge_id IS NULL) AND (target_event_id IS NULL) AND (target_evidence_reference_ordinal IS NULL) AND (proposed_by_actor_id IS NULL) AND (proposer_type IS NULL) AND (proposer_version IS NULL) AND (model_id IS NULL) AND (model_content_hash IS NULL) AND (input_hash IS NULL) AND (prompt_hash IS NULL) AND (authority_id IS NULL) AND (authority_epoch IS NULL) AND (metadata IS NULL) AND (metadata_protobuf IS NULL) AND (metadata_sha256 IS NULL) AND (canonical_v1_bytes IS NULL) AND (canonical_v1_sha256 IS NULL) AND (append_request_sha256 IS NULL) AND (recorded_at IS NULL) AND (recorded_at_seconds IS NULL) AND (recorded_at_nanos IS NULL)) OR ((claim_edge_contract_version = 1) AND (edge_id IS NOT NULL) AND (proposed_by_actor_id IS NOT NULL) AND (proposer_type IS NOT NULL) AND (proposer_version IS NOT NULL) AND (metadata IS NOT NULL) AND (metadata_protobuf IS NOT NULL) AND (metadata_sha256 IS NOT NULL) AND (canonical_v1_bytes IS NOT NULL) AND (canonical_v1_sha256 IS NOT NULL) AND (append_request_sha256 IS NOT NULL) AND (recorded_at IS NOT NULL) AND (recorded_at_seconds IS NOT NULL) AND (recorded_at_nanos IS NOT NULL))))
);

ALTER TABLE ONLY engram.claim_edges FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.claim_edges OWNER TO engram_owner;

--
-- Name: claims; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.claims (
    claim_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    subject_entity_id uuid NOT NULL,
    predicate text NOT NULL,
    object_entity_id uuid,
    scalar_text text,
    scalar_integer bigint,
    scalar_float double precision,
    scalar_boolean boolean,
    scalar_timestamp timestamp with time zone,
    scalar_duration interval,
    scalar_geometry public.geometry,
    extension_value jsonb,
    unit text,
    valid_time tstzrange NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    source_event_id uuid NOT NULL,
    proposed_by_actor_id uuid NOT NULL,
    proposer_type text NOT NULL,
    proposer_version text NOT NULL,
    model_id text,
    input_hash bytea,
    prompt_hash bytea,
    initial_confidence double precision NOT NULL,
    organization_scope_id uuid,
    household_scope_id uuid,
    user_scope_id uuid,
    robot_scope_id uuid,
    task_scope_id uuid,
    purpose_scope text[] NOT NULL,
    scope_time tstzrange,
    privacy_class engram.privacy_class NOT NULL,
    status engram.claim_status DEFAULT 'PROPOSED'::engram.claim_status NOT NULL,
    metadata jsonb DEFAULT '{}'::jsonb NOT NULL,
    claim_contract_version smallint DEFAULT 1 NOT NULL,
    value_kind engram.claim_value_kind,
    value_protobuf bytea,
    value_sha256 bytea,
    scalar_bytes bytea,
    valid_from_seconds bigint,
    valid_from_nanos integer,
    valid_until_seconds bigint,
    valid_until_nanos integer,
    scope_valid_from_seconds bigint,
    scope_valid_from_nanos integer,
    scope_valid_until_seconds bigint,
    scope_valid_until_nanos integer,
    recorded_at_seconds bigint,
    recorded_at_nanos integer,
    visibility_groups text[] DEFAULT ARRAY[]::text[] NOT NULL,
    model_content_hash bytea,
    authority_id uuid,
    authority_epoch numeric(20,0),
    embodiment_requirement_protobufs bytea[] DEFAULT ARRAY[]::bytea[] NOT NULL,
    embodiment_requirement_sha256s bytea[] DEFAULT ARRAY[]::bytea[] NOT NULL,
    append_request_sha256 bytea,
    CONSTRAINT claims_check1 CHECK (((upper(btrim(proposer_type)) <> 'MODEL'::text) OR ((NULLIF(btrim(model_id), ''::text) IS NOT NULL) AND (input_hash IS NOT NULL) AND (prompt_hash IS NOT NULL)))),
    CONSTRAINT claims_claim_id_check CHECK ((NOT (uuid_extract_version(claim_id) IS DISTINCT FROM 7))),
    CONSTRAINT claims_extension_value_check CHECK (((extension_value IS NULL) OR (jsonb_typeof(extension_value) = 'object'::text))),
    CONSTRAINT claims_household_scope_id_check CHECK (((household_scope_id IS NULL) OR (NOT (uuid_extract_version(household_scope_id) IS DISTINCT FROM 7)))),
    CONSTRAINT claims_initial_confidence_check CHECK (((initial_confidence >= (0.0)::double precision) AND (initial_confidence <= (1.0)::double precision))),
    CONSTRAINT claims_input_hash_check CHECK (((input_hash IS NULL) OR (octet_length(input_hash) = 32))),
    CONSTRAINT claims_metadata_check CHECK ((jsonb_typeof(metadata) = 'object'::text)),
    CONSTRAINT claims_organization_scope_id_check CHECK (((organization_scope_id IS NULL) OR (NOT (uuid_extract_version(organization_scope_id) IS DISTINCT FROM 7)))),
    CONSTRAINT claims_predicate_check CHECK ((btrim(predicate) <> ''::text)),
    CONSTRAINT claims_prompt_hash_check CHECK (((prompt_hash IS NULL) OR (octet_length(prompt_hash) = 32))),
    CONSTRAINT claims_proposer_type_check CHECK ((btrim(proposer_type) <> ''::text)),
    CONSTRAINT claims_proposer_version_check CHECK ((btrim(proposer_version) <> ''::text)),
    CONSTRAINT claims_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT claims_robot_scope_id_check CHECK (((robot_scope_id IS NULL) OR (NOT (uuid_extract_version(robot_scope_id) IS DISTINCT FROM 7)))),
    CONSTRAINT claims_scalar_float_check CHECK (((scalar_float IS NULL) OR (scalar_float <> ALL (ARRAY['NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision])))),
    CONSTRAINT claims_scope_time_check CHECK (((scope_time IS NULL) OR engram.emp_time_interval(scope_time))),
    CONSTRAINT claims_task_scope_id_check CHECK (((task_scope_id IS NULL) OR (NOT (uuid_extract_version(task_scope_id) IS DISTINCT FROM 7)))),
    CONSTRAINT claims_user_scope_id_check CHECK (((user_scope_id IS NULL) OR (NOT (uuid_extract_version(user_scope_id) IS DISTINCT FROM 7)))),
    CONSTRAINT claims_v1_finite_confidence_check CHECK (((claim_contract_version = 0) OR (initial_confidence <> ALL (ARRAY['NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision])))),
    CONSTRAINT claims_v1_model_provenance_check CHECK ((((claim_contract_version = 0) AND (model_content_hash IS NULL)) OR ((claim_contract_version = 1) AND (proposer_type = ANY (ARRAY['HUMAN'::text, 'ROBOT'::text, 'MODEL'::text, 'SERVICE'::text, 'EXTERNAL_SYSTEM'::text])) AND (((proposer_type = 'MODEL'::text) AND (status = 'PROPOSED'::engram.claim_status) AND (NULLIF(btrim(model_id), ''::text) IS NOT NULL) AND (model_content_hash IS NOT NULL) AND (octet_length(model_content_hash) = 32) AND (input_hash IS NOT NULL) AND (prompt_hash IS NOT NULL)) OR ((proposer_type <> 'MODEL'::text) AND (model_id IS NULL) AND (model_content_hash IS NULL) AND (input_hash IS NULL) AND (prompt_hash IS NULL)))))),
    CONSTRAINT claims_v1_recorded_time_check CHECK ((((claim_contract_version = 0) AND (recorded_at_seconds IS NULL) AND (recorded_at_nanos IS NULL)) OR ((claim_contract_version = 1) AND (recorded_at_seconds IS NOT NULL) AND ((recorded_at_seconds >= '-62135596800'::bigint) AND (recorded_at_seconds <= '253402300799'::bigint)) AND (recorded_at_nanos IS NOT NULL) AND ((recorded_at_nanos >= 0) AND (recorded_at_nanos <= 999999999)) AND ((recorded_at_nanos % 1000) = 0) AND (recorded_at = engram.protobuf_timestamp_projection(recorded_at_seconds, recorded_at_nanos))))),
    CONSTRAINT claims_v1_scope_receipt_check CHECK ((((claim_contract_version = 0) AND (cardinality(visibility_groups) = 0) AND (authority_id IS NULL) AND (authority_epoch IS NULL) AND (cardinality(embodiment_requirement_protobufs) = 0) AND (cardinality(embodiment_requirement_sha256s) = 0) AND (append_request_sha256 IS NULL)) OR ((claim_contract_version = 1) AND engram.bounded_unique_ascii_tokens(visibility_groups, 64, 256) AND engram.bounded_canonical_byte_values(embodiment_requirement_protobufs, embodiment_requirement_sha256s, 64, 2098176, 4194304) AND (((authority_id IS NULL) AND (authority_epoch IS NULL)) OR ((authority_id IS NOT NULL) AND (authority_epoch IS NOT NULL) AND (NOT (uuid_extract_version(authority_id) IS DISTINCT FROM 7)) AND ((authority_epoch >= (0)::numeric) AND (authority_epoch <= '18446744073709551615'::numeric)))) AND (append_request_sha256 IS NOT NULL) AND (octet_length(append_request_sha256) = 32)))),
    CONSTRAINT claims_v1_scope_time_check CHECK ((((claim_contract_version = 0) AND (scope_valid_from_seconds IS NULL) AND (scope_valid_from_nanos IS NULL) AND (scope_valid_until_seconds IS NULL) AND (scope_valid_until_nanos IS NULL)) OR ((claim_contract_version = 1) AND (((scope_time IS NULL) AND (scope_valid_from_seconds IS NULL) AND (scope_valid_from_nanos IS NULL) AND (scope_valid_until_seconds IS NULL) AND (scope_valid_until_nanos IS NULL)) OR ((scope_time IS NOT NULL) AND (scope_valid_from_seconds IS NOT NULL) AND ((scope_valid_from_seconds >= '-62135596800'::bigint) AND (scope_valid_from_seconds <= '253402300799'::bigint)) AND (scope_valid_from_nanos IS NOT NULL) AND ((scope_valid_from_nanos >= 0) AND (scope_valid_from_nanos <= 999999999)) AND (((scope_valid_until_seconds IS NULL) AND (scope_valid_until_nanos IS NULL)) OR ((scope_valid_until_seconds IS NOT NULL) AND (scope_valid_until_nanos IS NOT NULL) AND ((scope_valid_until_seconds >= '-62135596800'::bigint) AND (scope_valid_until_seconds <= '253402300799'::bigint)) AND ((scope_valid_until_nanos >= 0) AND (scope_valid_until_nanos <= 999999999)) AND (ROW(scope_valid_until_seconds, scope_valid_until_nanos) > ROW(scope_valid_from_seconds, scope_valid_from_nanos)))) AND (lower(scope_time) = engram.protobuf_timestamp_projection(scope_valid_from_seconds, scope_valid_from_nanos)) AND (((scope_valid_until_seconds IS NULL) AND (upper(scope_time) IS NULL)) OR ((scope_valid_until_seconds IS NOT NULL) AND (upper(scope_time) = engram.protobuf_timestamp_upper_projection(scope_valid_until_seconds, scope_valid_until_nanos))))))))),
    CONSTRAINT claims_v1_valid_time_check CHECK ((((claim_contract_version = 0) AND (valid_from_seconds IS NULL) AND (valid_from_nanos IS NULL) AND (valid_until_seconds IS NULL) AND (valid_until_nanos IS NULL)) OR ((claim_contract_version = 1) AND (valid_from_seconds IS NOT NULL) AND ((valid_from_seconds >= '-62135596800'::bigint) AND (valid_from_seconds <= '253402300799'::bigint)) AND (valid_from_nanos IS NOT NULL) AND ((valid_from_nanos >= 0) AND (valid_from_nanos <= 999999999)) AND (((valid_until_seconds IS NULL) AND (valid_until_nanos IS NULL)) OR ((valid_until_seconds IS NOT NULL) AND (valid_until_nanos IS NOT NULL) AND ((valid_until_seconds >= '-62135596800'::bigint) AND (valid_until_seconds <= '253402300799'::bigint)) AND ((valid_until_nanos >= 0) AND (valid_until_nanos <= 999999999)) AND (ROW(valid_until_seconds, valid_until_nanos) > ROW(valid_from_seconds, valid_from_nanos)))) AND (lower(valid_time) = engram.protobuf_timestamp_projection(valid_from_seconds, valid_from_nanos)) AND (((valid_until_seconds IS NULL) AND (upper(valid_time) IS NULL)) OR ((valid_until_seconds IS NOT NULL) AND (upper(valid_time) = engram.protobuf_timestamp_upper_projection(valid_until_seconds, valid_until_nanos))))))),
    CONSTRAINT claims_v1_value_contract_check CHECK ((((claim_contract_version = 0) AND (value_kind IS NULL) AND (value_protobuf IS NULL) AND (value_sha256 IS NULL) AND (scalar_bytes IS NULL) AND (num_nonnulls(object_entity_id, scalar_text, scalar_integer, scalar_float, scalar_boolean, scalar_timestamp, scalar_duration, scalar_geometry, extension_value) = 1)) OR ((claim_contract_version = 1) AND (value_kind IS NOT NULL) AND (value_protobuf IS NOT NULL) AND ((octet_length(value_protobuf) >= 1) AND (octet_length(value_protobuf) <= 1048576)) AND (value_sha256 IS NOT NULL) AND (octet_length(value_sha256) = 32) AND (value_sha256 = public.digest(value_protobuf, 'sha256'::text)) AND (((value_kind = 'ENTITY'::engram.claim_value_kind) AND (object_entity_id IS NOT NULL) AND (num_nonnulls(object_entity_id, scalar_text, scalar_integer, scalar_float, scalar_boolean, scalar_timestamp, scalar_duration, scalar_geometry, extension_value, scalar_bytes) = 1)) OR ((value_kind = 'STRING'::engram.claim_value_kind) AND (scalar_text IS NOT NULL) AND (num_nonnulls(object_entity_id, scalar_text, scalar_integer, scalar_float, scalar_boolean, scalar_timestamp, scalar_duration, scalar_geometry, extension_value, scalar_bytes) = 1)) OR ((value_kind = 'INTEGER'::engram.claim_value_kind) AND (scalar_integer IS NOT NULL) AND (num_nonnulls(object_entity_id, scalar_text, scalar_integer, scalar_float, scalar_boolean, scalar_timestamp, scalar_duration, scalar_geometry, extension_value, scalar_bytes) = 1)) OR ((value_kind = 'FLOAT'::engram.claim_value_kind) AND (scalar_float IS NOT NULL) AND (num_nonnulls(object_entity_id, scalar_text, scalar_integer, scalar_float, scalar_boolean, scalar_timestamp, scalar_duration, scalar_geometry, extension_value, scalar_bytes) = 1)) OR ((value_kind = 'BOOLEAN'::engram.claim_value_kind) AND (scalar_boolean IS NOT NULL) AND (num_nonnulls(object_entity_id, scalar_text, scalar_integer, scalar_float, scalar_boolean, scalar_timestamp, scalar_duration, scalar_geometry, extension_value, scalar_bytes) = 1)) OR ((value_kind = 'TIMESTAMP'::engram.claim_value_kind) AND (scalar_timestamp IS NOT NULL) AND (num_nonnulls(object_entity_id, scalar_text, scalar_integer, scalar_float, scalar_boolean, scalar_timestamp, scalar_duration, scalar_geometry, extension_value, scalar_bytes) = 1)) OR ((value_kind = 'DURATION'::engram.claim_value_kind) AND (scalar_duration IS NOT NULL) AND (num_nonnulls(object_entity_id, scalar_text, scalar_integer, scalar_float, scalar_boolean, scalar_timestamp, scalar_duration, scalar_geometry, extension_value, scalar_bytes) = 1)) OR ((value_kind = 'SPATIAL_POSE'::engram.claim_value_kind) AND (num_nonnulls(object_entity_id, scalar_text, scalar_integer, scalar_float, scalar_boolean, scalar_timestamp, scalar_duration, scalar_geometry, extension_value, scalar_bytes) = 0)) OR ((value_kind = 'JSON'::engram.claim_value_kind) AND (extension_value IS NOT NULL) AND (num_nonnulls(object_entity_id, scalar_text, scalar_integer, scalar_float, scalar_boolean, scalar_timestamp, scalar_duration, scalar_geometry, extension_value, scalar_bytes) = 1)) OR ((value_kind = 'BYTES'::engram.claim_value_kind) AND (scalar_bytes IS NOT NULL) AND (octet_length(scalar_bytes) <= 1048576) AND (num_nonnulls(object_entity_id, scalar_text, scalar_integer, scalar_float, scalar_boolean, scalar_timestamp, scalar_duration, scalar_geometry, extension_value, scalar_bytes) = 1)) OR ((value_kind = 'GEOMETRY'::engram.claim_value_kind) AND (scalar_geometry IS NOT NULL) AND (num_nonnulls(object_entity_id, scalar_text, scalar_integer, scalar_float, scalar_boolean, scalar_timestamp, scalar_duration, scalar_geometry, extension_value, scalar_bytes) = 1)))))),
    CONSTRAINT claims_valid_time_check CHECK (engram.emp_time_interval(valid_time))
);

ALTER TABLE ONLY engram.claims FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.claims OWNER TO engram_owner;

--
-- Name: commitments; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.commitments (
    commitment_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    requested_by uuid NOT NULL,
    assigned_to uuid,
    beneficiary uuid,
    purpose text NOT NULL,
    requested_effect jsonb NOT NULL,
    deadline timestamp with time zone,
    priority bigint DEFAULT 0 NOT NULL,
    status engram.commitment_status DEFAULT 'OPEN'::engram.commitment_status NOT NULL,
    created_event_id uuid NOT NULL,
    completion_event_id uuid,
    cancel_event_id uuid,
    purpose_scope text[] NOT NULL,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT commitments_beneficiary_check CHECK (((beneficiary IS NULL) OR (NOT (uuid_extract_version(beneficiary) IS DISTINCT FROM 7)))),
    CONSTRAINT commitments_check CHECK (((status <> 'COMPLETED'::engram.commitment_status) OR (completion_event_id IS NOT NULL))),
    CONSTRAINT commitments_check1 CHECK (((status <> 'CANCELLED'::engram.commitment_status) OR (cancel_event_id IS NOT NULL))),
    CONSTRAINT commitments_commitment_id_check CHECK ((NOT (uuid_extract_version(commitment_id) IS DISTINCT FROM 7))),
    CONSTRAINT commitments_priority_check CHECK (((priority >= 0) AND (priority <= '4294967295'::bigint))),
    CONSTRAINT commitments_purpose_check CHECK ((btrim(purpose) <> ''::text)),
    CONSTRAINT commitments_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT commitments_requested_effect_check CHECK ((jsonb_typeof(requested_effect) = 'object'::text))
);

ALTER TABLE ONLY engram.commitments FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.commitments OWNER TO engram_owner;

--
-- Name: entities; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.entities (
    entity_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    entity_type text NOT NULL,
    canonical_name text,
    display_name text,
    status engram.entity_status DEFAULT 'UNRESOLVED'::engram.entity_status NOT NULL,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    retired_at timestamp with time zone,
    metadata jsonb DEFAULT '{}'::jsonb NOT NULL,
    privacy_scope text[] NOT NULL,
    purpose_scope text[] NOT NULL,
    merge_target_entity_id uuid,
    current_merge_id uuid,
    CONSTRAINT entities_check CHECK (((retired_at IS NULL) OR (retired_at >= created_at))),
    CONSTRAINT entities_current_merge_shape_check CHECK ((((status = 'MERGED'::engram.entity_status) AND (((merge_target_entity_id IS NULL) AND (current_merge_id IS NULL)) OR ((merge_target_entity_id IS NOT NULL) AND (current_merge_id IS NOT NULL)))) OR ((status <> 'MERGED'::engram.entity_status) AND (merge_target_entity_id IS NULL) AND (current_merge_id IS NULL)))),
    CONSTRAINT entities_entity_id_check CHECK ((NOT (uuid_extract_version(entity_id) IS DISTINCT FROM 7))),
    CONSTRAINT entities_entity_type_check CHECK ((btrim(entity_type) <> ''::text)),
    CONSTRAINT entities_merge_target_status_check CHECK (((merge_target_entity_id IS NULL) OR ((status = 'MERGED'::engram.entity_status) AND (merge_target_entity_id <> entity_id)))),
    CONSTRAINT entities_metadata_check CHECK ((jsonb_typeof(metadata) = 'object'::text)),
    CONSTRAINT entities_privacy_scope_check CHECK ((cardinality(privacy_scope) > 0)),
    CONSTRAINT entities_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.entities FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.entities OWNER TO engram_owner;

--
-- Name: entity_aliases; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.entity_aliases (
    alias_id uuid DEFAULT uuidv7() NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    entity_id uuid NOT NULL,
    alias_kind text NOT NULL,
    alias_value text NOT NULL,
    valid_time tstzrange NOT NULL,
    source_event_id uuid NOT NULL,
    version integer NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT entity_aliases_alias_id_check CHECK ((NOT (uuid_extract_version(alias_id) IS DISTINCT FROM 7))),
    CONSTRAINT entity_aliases_alias_kind_check CHECK ((btrim(alias_kind) <> ''::text)),
    CONSTRAINT entity_aliases_alias_value_check CHECK ((btrim(alias_value) <> ''::text)),
    CONSTRAINT entity_aliases_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT entity_aliases_valid_time_check CHECK (engram.emp_time_interval(valid_time)),
    CONSTRAINT entity_aliases_version_check CHECK ((version > 0))
);

ALTER TABLE ONLY engram.entity_aliases FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.entity_aliases OWNER TO engram_owner;

--
-- Name: entity_merge_affected_claims; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.entity_merge_affected_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    merge_id uuid NOT NULL,
    claim_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT entity_merge_affected_claims_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.entity_merge_affected_claims FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.entity_merge_affected_claims OWNER TO engram_owner;

--
-- Name: entity_merge_evidence_segments; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.entity_merge_evidence_segments (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    merge_id uuid NOT NULL,
    evidence_segment_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT entity_merge_evidence_segments_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.entity_merge_evidence_segments FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.entity_merge_evidence_segments OWNER TO engram_owner;

--
-- Name: entity_merge_sources; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.entity_merge_sources (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    merge_id uuid NOT NULL,
    target_entity_id uuid NOT NULL,
    source_entity_id uuid NOT NULL,
    prior_status engram.entity_status NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT entity_merge_sources_check CHECK ((source_entity_id <> target_entity_id)),
    CONSTRAINT entity_merge_sources_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.entity_merge_sources FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.entity_merge_sources OWNER TO engram_owner;

--
-- Name: entity_merges; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.entity_merges (
    merge_id uuid DEFAULT uuidv7() NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    source_hypothesis_id uuid NOT NULL,
    target_entity_id uuid NOT NULL,
    source_event_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    confidence double precision NOT NULL,
    merge_threshold double precision,
    automatic_merge_tolerance double precision,
    expected_source_count integer NOT NULL,
    expected_evidence_segment_count integer NOT NULL,
    expected_affected_claim_count integer NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    purpose_scope text[] NOT NULL,
    decision_basis text DEFAULT 'AUTOMATIC'::text NOT NULL,
    resolution_id uuid,
    CONSTRAINT entity_merges_confidence_check CHECK (((confidence <> ALL (ARRAY['NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision])) AND (confidence >= (0.0)::double precision) AND (confidence <= (1.0)::double precision))),
    CONSTRAINT entity_merges_decision_basis_check CHECK ((decision_basis = ANY (ARRAY['AUTOMATIC'::text, 'HUMAN'::text]))),
    CONSTRAINT entity_merges_decision_shape_check CHECK ((((decision_basis = 'AUTOMATIC'::text) AND (resolution_id IS NULL) AND (merge_threshold IS NOT NULL) AND (automatic_merge_tolerance IS NOT NULL) AND (merge_threshold <> ALL (ARRAY['NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision])) AND (merge_threshold > (0.0)::double precision) AND (merge_threshold <= (1.0)::double precision) AND (automatic_merge_tolerance <> ALL (ARRAY['NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision])) AND (automatic_merge_tolerance >= (0.0)::double precision) AND (automatic_merge_tolerance <= (0.000001)::double precision) AND (confidence >= merge_threshold)) OR ((decision_basis = 'HUMAN'::text) AND (resolution_id IS NOT NULL) AND (merge_threshold IS NULL) AND (automatic_merge_tolerance IS NULL)))),
    CONSTRAINT entity_merges_expected_affected_claim_count_check CHECK (((expected_affected_claim_count >= 1) AND (expected_affected_claim_count <= 256))),
    CONSTRAINT entity_merges_expected_evidence_segment_count_check CHECK (((expected_evidence_segment_count >= 1) AND (expected_evidence_segment_count <= 256))),
    CONSTRAINT entity_merges_expected_source_count_check CHECK ((expected_source_count = 1)),
    CONSTRAINT entity_merges_merge_id_check CHECK ((NOT (uuid_extract_version(merge_id) IS DISTINCT FROM 7))),
    CONSTRAINT entity_merges_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.entity_merges FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.entity_merges OWNER TO engram_owner;

--
-- Name: entity_split_affected_claims; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.entity_split_affected_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    split_id uuid NOT NULL,
    claim_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT entity_split_affected_claims_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.entity_split_affected_claims FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.entity_split_affected_claims OWNER TO engram_owner;

--
-- Name: entity_split_evidence_segments; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.entity_split_evidence_segments (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    split_id uuid NOT NULL,
    evidence_segment_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT entity_split_evidence_segments_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.entity_split_evidence_segments FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.entity_split_evidence_segments OWNER TO engram_owner;

--
-- Name: entity_split_targets; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.entity_split_targets (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    split_id uuid NOT NULL,
    source_entity_id uuid NOT NULL,
    target_entity_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT entity_split_targets_check CHECK ((source_entity_id <> target_entity_id)),
    CONSTRAINT entity_split_targets_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.entity_split_targets FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.entity_split_targets OWNER TO engram_owner;

--
-- Name: entity_splits; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.entity_splits (
    split_id uuid DEFAULT uuidv7() NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    source_entity_id uuid NOT NULL,
    compensates_merge_id uuid NOT NULL,
    source_event_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    confidence double precision NOT NULL,
    expected_target_count integer NOT NULL,
    expected_evidence_segment_count integer NOT NULL,
    expected_affected_claim_count integer NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT entity_splits_compensates_merge_id_check CHECK ((NOT (uuid_extract_version(compensates_merge_id) IS DISTINCT FROM 7))),
    CONSTRAINT entity_splits_confidence_check CHECK (((confidence <> ALL (ARRAY['NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision])) AND (confidence >= (0.0)::double precision) AND (confidence <= (1.0)::double precision))),
    CONSTRAINT entity_splits_expected_affected_claim_count_check CHECK (((expected_affected_claim_count >= 1) AND (expected_affected_claim_count <= 256))),
    CONSTRAINT entity_splits_expected_evidence_segment_count_check CHECK (((expected_evidence_segment_count >= 1) AND (expected_evidence_segment_count <= 256))),
    CONSTRAINT entity_splits_expected_target_count_check CHECK (((expected_target_count >= 1) AND (expected_target_count <= 256))),
    CONSTRAINT entity_splits_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT entity_splits_split_id_check CHECK ((NOT (uuid_extract_version(split_id) IS DISTINCT FROM 7)))
);

ALTER TABLE ONLY engram.entity_splits FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.entity_splits OWNER TO engram_owner;

--
-- Name: event_admission_records; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.event_admission_records (
    event_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    observed_at_seconds bigint NOT NULL,
    observed_at_nanos integer NOT NULL,
    recorded_at_seconds bigint NOT NULL,
    recorded_at_nanos integer NOT NULL,
    payload_type_url text NOT NULL,
    protobuf bytea NOT NULL,
    schema_receipt bytea NOT NULL,
    integrity_profile text NOT NULL,
    integrity_receipt bytea NOT NULL,
    source_policy_profile text NOT NULL,
    source_policy_receipt bytea NOT NULL,
    admission_scope text DEFAULT 'local-development-only'::text NOT NULL,
    policy_snapshot_sha256 bytea NOT NULL,
    policy_epoch numeric(20,0) NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT event_admission_records_admission_scope_check CHECK ((admission_scope = 'local-development-only'::text)),
    CONSTRAINT event_admission_records_check CHECK ((SUBSTRING(integrity_receipt FROM 34 FOR 32) = public.digest(protobuf, 'sha256'::text))),
    CONSTRAINT event_admission_records_check1 CHECK ((SUBSTRING(source_policy_receipt FROM 2 FOR 32) = policy_snapshot_sha256)),
    CONSTRAINT event_admission_records_integrity_profile_check CHECK ((btrim(integrity_profile) <> ''::text)),
    CONSTRAINT event_admission_records_integrity_receipt_check CHECK ((octet_length(integrity_receipt) = 125)),
    CONSTRAINT event_admission_records_integrity_receipt_check1 CHECK ((get_byte(integrity_receipt, 0) = 1)),
    CONSTRAINT event_admission_records_observed_at_nanos_check CHECK (((observed_at_nanos >= 0) AND (observed_at_nanos <= 999999999))),
    CONSTRAINT event_admission_records_observed_at_seconds_check CHECK (((observed_at_seconds >= '-62135596800'::bigint) AND (observed_at_seconds <= '253402300799'::bigint))),
    CONSTRAINT event_admission_records_payload_type_url_check CHECK ((btrim(payload_type_url) <> ''::text)),
    CONSTRAINT event_admission_records_policy_epoch_check CHECK (((policy_epoch >= (1)::numeric) AND (policy_epoch <= '18446744073709551615'::numeric))),
    CONSTRAINT event_admission_records_policy_snapshot_sha256_check CHECK ((octet_length(policy_snapshot_sha256) = 32)),
    CONSTRAINT event_admission_records_protobuf_check CHECK (((octet_length(protobuf) >= 1) AND (octet_length(protobuf) <= 1048576))),
    CONSTRAINT event_admission_records_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT event_admission_records_recorded_at_nanos_check CHECK (((recorded_at_nanos >= 0) AND (recorded_at_nanos <= 999999999))),
    CONSTRAINT event_admission_records_recorded_at_seconds_check CHECK (((recorded_at_seconds >= '-62135596800'::bigint) AND (recorded_at_seconds <= '253402300799'::bigint))),
    CONSTRAINT event_admission_records_schema_receipt_check CHECK ((octet_length(schema_receipt) = 161)),
    CONSTRAINT event_admission_records_schema_receipt_check1 CHECK ((get_byte(schema_receipt, 0) = 1)),
    CONSTRAINT event_admission_records_source_policy_profile_check CHECK ((btrim(source_policy_profile) <> ''::text)),
    CONSTRAINT event_admission_records_source_policy_receipt_check CHECK ((octet_length(source_policy_receipt) = 42)),
    CONSTRAINT event_admission_records_source_policy_receipt_check1 CHECK ((get_byte(source_policy_receipt, 0) = 1)),
    CONSTRAINT event_admission_records_source_policy_receipt_check2 CHECK ((get_byte(source_policy_receipt, 41) = ANY (ARRAY[1, 2])))
);

ALTER TABLE ONLY engram.event_admission_records FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.event_admission_records OWNER TO engram_owner;

--
-- Name: event_causal_parents; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.event_causal_parents (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    event_id uuid NOT NULL,
    parent_event_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT event_causal_parents_check CHECK ((event_id <> parent_event_id)),
    CONSTRAINT event_causal_parents_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.event_causal_parents FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.event_causal_parents OWNER TO engram_owner;

--
-- Name: event_evidence_segments; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.event_evidence_segments (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    event_id uuid NOT NULL,
    evidence_segment_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT event_evidence_segments_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.event_evidence_segments FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.event_evidence_segments OWNER TO engram_owner;

--
-- Name: event_mcap_evidence_references; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.event_mcap_evidence_references (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    event_id uuid NOT NULL,
    reference_ordinal integer NOT NULL,
    evidence_id uuid NOT NULL,
    selector_profile text NOT NULL,
    channel_or_topic text NOT NULL,
    time_mode text NOT NULL,
    time_start_ns numeric(20,0),
    time_end_exclusive_ns numeric(20,0),
    frame_start numeric(20,0),
    frame_end_exclusive numeric(20,0),
    purpose_scope text[] NOT NULL,
    CONSTRAINT event_mcap_evidence_references_channel_or_topic_check CHECK ((btrim(channel_or_topic) <> ''::text)),
    CONSTRAINT event_mcap_evidence_references_check CHECK ((((time_mode = 'ALL'::text) AND (time_start_ns IS NULL) AND (time_end_exclusive_ns IS NULL)) OR ((time_mode = 'POINT'::text) AND (time_start_ns IS NOT NULL) AND (time_end_exclusive_ns IS NULL)) OR ((time_mode = 'HALF_OPEN'::text) AND (time_start_ns IS NOT NULL) AND (time_end_exclusive_ns IS NOT NULL) AND (time_start_ns < time_end_exclusive_ns)))),
    CONSTRAINT event_mcap_evidence_references_check1 CHECK ((((frame_start IS NULL) AND (frame_end_exclusive IS NULL)) OR ((frame_start IS NOT NULL) AND (frame_end_exclusive IS NOT NULL) AND (frame_start < frame_end_exclusive)))),
    CONSTRAINT event_mcap_evidence_references_frame_end_exclusive_check CHECK (((frame_end_exclusive IS NULL) OR ((frame_end_exclusive >= (0)::numeric) AND (frame_end_exclusive <= '18446744073709551615'::numeric)))),
    CONSTRAINT event_mcap_evidence_references_frame_start_check CHECK (((frame_start IS NULL) OR ((frame_start >= (0)::numeric) AND (frame_start <= '18446744073709551615'::numeric)))),
    CONSTRAINT event_mcap_evidence_references_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT event_mcap_evidence_references_reference_ordinal_check CHECK (((reference_ordinal >= 0) AND (reference_ordinal <= 255))),
    CONSTRAINT event_mcap_evidence_references_selector_profile_check CHECK ((selector_profile = 'mcap-log-time-channel-order-half-open-v0'::text)),
    CONSTRAINT event_mcap_evidence_references_time_end_exclusive_ns_check CHECK (((time_end_exclusive_ns IS NULL) OR ((time_end_exclusive_ns >= (0)::numeric) AND (time_end_exclusive_ns <= '18446744073709551615'::numeric)))),
    CONSTRAINT event_mcap_evidence_references_time_mode_check CHECK ((time_mode = ANY (ARRAY['ALL'::text, 'POINT'::text, 'HALF_OPEN'::text]))),
    CONSTRAINT event_mcap_evidence_references_time_start_ns_check CHECK (((time_start_ns IS NULL) OR ((time_start_ns >= (0)::numeric) AND (time_start_ns <= '18446744073709551615'::numeric))))
);

ALTER TABLE ONLY engram.event_mcap_evidence_references FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.event_mcap_evidence_references OWNER TO engram_owner;

--
-- Name: event_projection_outbox; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.event_projection_outbox (
    outbox_sequence bigint NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    event_id uuid NOT NULL,
    enqueued_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT event_projection_outbox_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.event_projection_outbox FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.event_projection_outbox OWNER TO engram_owner;

--
-- Name: event_projection_outbox_outbox_sequence_seq; Type: SEQUENCE; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.event_projection_outbox ALTER COLUMN outbox_sequence ADD GENERATED ALWAYS AS IDENTITY (
    SEQUENCE NAME engram.event_projection_outbox_outbox_sequence_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1
);


--
-- Name: event_quarantine; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.event_quarantine (
    quarantine_id uuid DEFAULT uuidv7() NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    claimed_source_actor_id uuid NOT NULL,
    received_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    protobuf bytea NOT NULL,
    wire_sha256 bytea NOT NULL,
    reason_code text NOT NULL,
    claimed_privacy_class engram.privacy_class NOT NULL,
    claimed_retention_class engram.retention_class NOT NULL,
    privacy_class engram.privacy_class NOT NULL,
    retention_class engram.retention_class NOT NULL,
    admission_scope text DEFAULT 'local-development-only'::text NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT event_quarantine_admission_scope_check CHECK ((admission_scope = 'local-development-only'::text)),
    CONSTRAINT event_quarantine_check CHECK ((wire_sha256 = public.digest(protobuf, 'sha256'::text))),
    CONSTRAINT event_quarantine_privacy_class_check CHECK ((privacy_class = 'SAFETY_CRITICAL'::engram.privacy_class)),
    CONSTRAINT event_quarantine_protobuf_check CHECK (((octet_length(protobuf) >= 1) AND (octet_length(protobuf) <= 1048576))),
    CONSTRAINT event_quarantine_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT event_quarantine_quarantine_id_check CHECK ((NOT (uuid_extract_version(quarantine_id) IS DISTINCT FROM 7))),
    CONSTRAINT event_quarantine_reason_code_check CHECK ((reason_code ~ '^[A-Z][A-Z0-9_]*$'::text)),
    CONSTRAINT event_quarantine_retention_class_check CHECK ((retention_class = 'AUDIT_REQUIRED'::engram.retention_class)),
    CONSTRAINT event_quarantine_wire_sha256_check CHECK ((octet_length(wire_sha256) = 32))
);

ALTER TABLE ONLY engram.event_quarantine FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.event_quarantine OWNER TO engram_owner;

--
-- Name: events; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.events (
    event_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    source_actor_id uuid NOT NULL,
    robot_id uuid,
    robot_boot_id uuid,
    source_sequence numeric(20,0),
    observed_at timestamp with time zone NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    clock_uncertainty_ms bigint NOT NULL,
    hlc_physical_ms bigint NOT NULL,
    hlc_logical bigint NOT NULL,
    hlc_node_id bytea NOT NULL,
    hlc_source_clock_uncertainty_ms bigint NOT NULL,
    event_type text NOT NULL,
    schema_version text NOT NULL,
    payload bytea NOT NULL,
    trace_id bytea,
    content_hash bytea NOT NULL,
    signature bytea,
    privacy_class engram.privacy_class NOT NULL,
    retention_class engram.retention_class NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT events_check CHECK ((((robot_id IS NULL) AND (robot_boot_id IS NULL) AND (source_sequence IS NULL)) OR ((robot_id IS NOT NULL) AND (robot_boot_id IS NOT NULL) AND (source_sequence IS NOT NULL)))),
    CONSTRAINT events_clock_uncertainty_ms_check CHECK (((clock_uncertainty_ms >= 0) AND (clock_uncertainty_ms <= '4294967295'::bigint))),
    CONSTRAINT events_content_hash_check CHECK ((octet_length(content_hash) = 32)),
    CONSTRAINT events_event_id_check CHECK ((NOT (uuid_extract_version(event_id) IS DISTINCT FROM 7))),
    CONSTRAINT events_event_type_check CHECK ((btrim(event_type) <> ''::text)),
    CONSTRAINT events_hlc_logical_check CHECK (((hlc_logical >= 0) AND (hlc_logical <= '4294967295'::bigint))),
    CONSTRAINT events_hlc_node_id_check CHECK ((octet_length(hlc_node_id) > 0)),
    CONSTRAINT events_hlc_source_clock_uncertainty_ms_check CHECK (((hlc_source_clock_uncertainty_ms >= 0) AND (hlc_source_clock_uncertainty_ms <= '4294967295'::bigint))),
    CONSTRAINT events_payload_check CHECK ((octet_length(payload) > 0)),
    CONSTRAINT events_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT events_robot_boot_id_check CHECK (((robot_boot_id IS NULL) OR (NOT (uuid_extract_version(robot_boot_id) IS DISTINCT FROM 7)))),
    CONSTRAINT events_schema_version_check CHECK ((btrim(schema_version) <> ''::text)),
    CONSTRAINT events_source_sequence_check CHECK (((source_sequence IS NULL) OR ((source_sequence >= (0)::numeric) AND (source_sequence <= '18446744073709551615'::numeric)))),
    CONSTRAINT events_trace_id_check CHECK (((trace_id IS NULL) OR (octet_length(trace_id) = 16)))
);

ALTER TABLE ONLY engram.events FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.events OWNER TO engram_owner;

--
-- Name: evidence_objects; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.evidence_objects (
    evidence_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    kind engram.evidence_kind NOT NULL,
    uri text NOT NULL,
    mime_type text NOT NULL,
    byte_size numeric(20,0) NOT NULL,
    sha256 bytea NOT NULL,
    created_at timestamp with time zone NOT NULL,
    encrypted boolean DEFAULT false NOT NULL,
    key_reference bytea,
    retention_class engram.retention_class NOT NULL,
    privacy_class engram.privacy_class NOT NULL,
    source_actor_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT evidence_objects_byte_size_check CHECK (((byte_size >= (0)::numeric) AND (byte_size <= '18446744073709551615'::numeric))),
    CONSTRAINT evidence_objects_check CHECK (((NOT encrypted) OR ((key_reference IS NOT NULL) AND (octet_length(key_reference) > 0)))),
    CONSTRAINT evidence_objects_evidence_id_check CHECK ((NOT (uuid_extract_version(evidence_id) IS DISTINCT FROM 7))),
    CONSTRAINT evidence_objects_mime_type_check CHECK ((btrim(mime_type) <> ''::text)),
    CONSTRAINT evidence_objects_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT evidence_objects_sha256_check CHECK ((octet_length(sha256) = 32)),
    CONSTRAINT evidence_objects_uri_check CHECK ((btrim(uri) <> ''::text))
);

ALTER TABLE ONLY engram.evidence_objects FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.evidence_objects OWNER TO engram_owner;

--
-- Name: evidence_segments; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.evidence_segments (
    evidence_segment_id uuid DEFAULT uuidv7() NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    start_time timestamp with time zone,
    end_time timestamp with time zone,
    frame_start numeric(20,0),
    frame_end numeric(20,0),
    region_2d public.geometry,
    region_3d public.geometry,
    coordinate_frame text,
    channel_or_topic text,
    transcript_span text,
    purpose_scope text[] NOT NULL,
    metadata jsonb DEFAULT '{}'::jsonb NOT NULL,
    CONSTRAINT evidence_segments_check CHECK (((end_time IS NULL) OR (start_time IS NULL) OR (end_time >= start_time))),
    CONSTRAINT evidence_segments_check1 CHECK (((frame_end IS NULL) OR (frame_start IS NULL) OR (frame_end >= frame_start))),
    CONSTRAINT evidence_segments_evidence_segment_id_check CHECK ((NOT (uuid_extract_version(evidence_segment_id) IS DISTINCT FROM 7))),
    CONSTRAINT evidence_segments_frame_end_check CHECK (((frame_end IS NULL) OR ((frame_end >= (0)::numeric) AND (frame_end <= '18446744073709551615'::numeric)))),
    CONSTRAINT evidence_segments_frame_start_check CHECK (((frame_start IS NULL) OR ((frame_start >= (0)::numeric) AND (frame_start <= '18446744073709551615'::numeric)))),
    CONSTRAINT evidence_segments_metadata_check CHECK ((jsonb_typeof(metadata) = 'object'::text)),
    CONSTRAINT evidence_segments_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT evidence_segments_transcript_span_check CHECK (((transcript_span IS NULL) OR (btrim(transcript_span) <> ''::text)))
);

ALTER TABLE ONLY engram.evidence_segments FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.evidence_segments OWNER TO engram_owner;

--
-- Name: homewalk_capability_grants; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_capability_grants (
    grant_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    actor_type text NOT NULL,
    source_role text NOT NULL,
    capability_kind text NOT NULL,
    token_sha256 bytea NOT NULL,
    profile_sha256 bytea NOT NULL,
    producer_namespace text NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    issuer_actor_id uuid NOT NULL,
    issued_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    admission_scope text DEFAULT 'local-development-only'::text NOT NULL,
    CONSTRAINT homewalk_capability_grants_admission_scope_check CHECK ((admission_scope = 'local-development-only'::text)),
    CONSTRAINT homewalk_capability_grants_capability_kind_check CHECK ((capability_kind = ANY (ARRAY['IMPORT'::text, 'REVIEW'::text, 'EVIDENCE_READ'::text, 'MEMORY_READ'::text, 'SIMULATOR_CONTROL'::text]))),
    CONSTRAINT homewalk_capability_grants_check CHECK ((actor_type =
CASE source_role
    WHEN 'CAPTURE'::text THEN 'ADAPTER'::text
    WHEN 'HUMAN'::text THEN 'HUMAN'::text
    WHEN 'MODEL'::text THEN 'MODEL'::text
    WHEN 'BRIDGE'::text THEN 'SERVICE'::text
    WHEN 'SIMULATOR'::text THEN 'ROBOT'::text
    ELSE NULL::text
END)),
    CONSTRAINT homewalk_capability_grants_check1 CHECK (((capability_kind = 'IMPORT'::text) OR ((capability_kind = 'REVIEW'::text) AND (source_role = 'HUMAN'::text)) OR ((capability_kind = ANY (ARRAY['EVIDENCE_READ'::text, 'MEMORY_READ'::text])) AND (source_role = ANY (ARRAY['HUMAN'::text, 'MODEL'::text, 'BRIDGE'::text]))) OR ((capability_kind = 'SIMULATOR_CONTROL'::text) AND (source_role = ANY (ARRAY['HUMAN'::text, 'BRIDGE'::text]))))),
    CONSTRAINT homewalk_capability_grants_check2 CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT homewalk_capability_grants_check3 CHECK ((isfinite(issued_at) AND isfinite(expires_at) AND (expires_at > issued_at) AND (expires_at <= (issued_at + '24:00:00'::interval)))),
    CONSTRAINT homewalk_capability_grants_grant_id_check CHECK ((NOT (uuid_extract_version(grant_id) IS DISTINCT FROM 7))),
    CONSTRAINT homewalk_capability_grants_producer_namespace_check CHECK (engram.bounded_unique_ascii_tokens(ARRAY[producer_namespace], 1, 256)),
    CONSTRAINT homewalk_capability_grants_profile_sha256_check CHECK ((octet_length(profile_sha256) = 32)),
    CONSTRAINT homewalk_capability_grants_purpose_check CHECK ((engram.bounded_unique_ascii_tokens(ARRAY[purpose], 1, 256) AND (purpose <> '*'::text))),
    CONSTRAINT homewalk_capability_grants_source_role_check CHECK ((source_role = ANY (ARRAY['CAPTURE'::text, 'HUMAN'::text, 'MODEL'::text, 'BRIDGE'::text, 'SIMULATOR'::text]))),
    CONSTRAINT homewalk_capability_grants_token_sha256_check CHECK ((octet_length(token_sha256) = 32))
);

ALTER TABLE ONLY engram.homewalk_capability_grants FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_capability_grants OWNER TO engram_owner;

--
-- Name: homewalk_capability_revocations; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_capability_revocations (
    grant_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    revoked_by_actor_id uuid NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_capability_revocations_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT homewalk_capability_revocations_recorded_at_check CHECK (isfinite(recorded_at))
);

ALTER TABLE ONLY engram.homewalk_capability_revocations FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_capability_revocations OWNER TO engram_owner;

--
-- Name: homewalk_consent_deletion_outbox; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_consent_deletion_outbox (
    enrollment_id uuid NOT NULL,
    revision bigint NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    receiver_actor_id uuid NOT NULL,
    native_session_id text NOT NULL,
    deletion_request_id text NOT NULL,
    revocation_sha256 bytea NOT NULL,
    request_receipt_sha256 bytea CONSTRAINT homewalk_consent_deletion_outbo_request_receipt_sha256_not_null NOT NULL,
    state text DEFAULT 'QUEUED'::text NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_consent_deletion_outbox_deletion_request_id_check CHECK ((deletion_request_id ~ '^deletion:sha256:[0-9a-f]{64}$'::text)),
    CONSTRAINT homewalk_consent_deletion_outbox_request_receipt_sha256_check CHECK ((octet_length(request_receipt_sha256) = 32)),
    CONSTRAINT homewalk_consent_deletion_outbox_revocation_sha256_check CHECK ((octet_length(revocation_sha256) = 32)),
    CONSTRAINT homewalk_consent_deletion_outbox_state_check CHECK ((state = 'QUEUED'::text))
);

ALTER TABLE ONLY engram.homewalk_consent_deletion_outbox FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_consent_deletion_outbox OWNER TO engram_owner;

--
-- Name: homewalk_consent_enrollments; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_consent_enrollments (
    enrollment_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    receiver_actor_id uuid NOT NULL,
    native_session_id text NOT NULL,
    profile_sha256 bytea NOT NULL,
    command_wire bytea NOT NULL,
    command_sha256 bytea NOT NULL,
    signature bytea NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_consent_enrollments_check CHECK ((command_sha256 = public.digest(command_wire, 'sha256'::text))),
    CONSTRAINT homewalk_consent_enrollments_command_wire_check CHECK (((octet_length(command_wire) >= 1) AND (octet_length(command_wire) <= 134217728))),
    CONSTRAINT homewalk_consent_enrollments_enrollment_id_check CHECK ((NOT (uuid_extract_version(enrollment_id) IS DISTINCT FROM 7))),
    CONSTRAINT homewalk_consent_enrollments_native_session_id_check CHECK (((octet_length(native_session_id) >= 1) AND (octet_length(native_session_id) <= 256))),
    CONSTRAINT homewalk_consent_enrollments_profile_sha256_check CHECK ((octet_length(profile_sha256) = 32)),
    CONSTRAINT homewalk_consent_enrollments_signature_check CHECK ((octet_length(signature) = 64))
);

ALTER TABLE ONLY engram.homewalk_consent_enrollments FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_consent_enrollments OWNER TO engram_owner;

--
-- Name: homewalk_consent_heads; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_consent_heads (
    enrollment_id uuid NOT NULL,
    revision bigint NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    receiver_actor_id uuid NOT NULL,
    native_session_id text NOT NULL,
    request_id text NOT NULL,
    prior_head_sha256 bytea NOT NULL,
    head_sha256 bytea NOT NULL,
    command_wire bytea NOT NULL,
    command_sha256 bytea NOT NULL,
    signature bytea NOT NULL,
    corpus_wire bytea NOT NULL,
    corpus_sha256 bytea NOT NULL,
    state text NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_consent_heads_check CHECK ((command_sha256 = public.digest(command_wire, 'sha256'::text))),
    CONSTRAINT homewalk_consent_heads_check1 CHECK ((corpus_sha256 = public.digest(corpus_wire, 'sha256'::text))),
    CONSTRAINT homewalk_consent_heads_command_wire_check CHECK (((octet_length(command_wire) >= 1) AND (octet_length(command_wire) <= 134217728))),
    CONSTRAINT homewalk_consent_heads_corpus_wire_check CHECK (((octet_length(corpus_wire) >= 1) AND (octet_length(corpus_wire) <= 67108864))),
    CONSTRAINT homewalk_consent_heads_head_sha256_check CHECK ((octet_length(head_sha256) = 32)),
    CONSTRAINT homewalk_consent_heads_prior_head_sha256_check CHECK ((octet_length(prior_head_sha256) = 32)),
    CONSTRAINT homewalk_consent_heads_request_id_check CHECK ((request_id ~ '^[A-Za-z0-9._:-]{1,128}$'::text)),
    CONSTRAINT homewalk_consent_heads_revision_check CHECK ((revision > 0)),
    CONSTRAINT homewalk_consent_heads_signature_check CHECK ((octet_length(signature) = 64)),
    CONSTRAINT homewalk_consent_heads_state_check CHECK ((state = ANY (ARRAY['ACTIVE'::text, 'SUSPENDED'::text])))
);

ALTER TABLE ONLY engram.homewalk_consent_heads FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_consent_heads OWNER TO engram_owner;

--
-- Name: homewalk_consent_manifest_bindings; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_consent_manifest_bindings (
    enrollment_id uuid NOT NULL,
    revision bigint NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    receiver_actor_id uuid NOT NULL,
    native_session_id text NOT NULL,
    imported_revision numeric(20,0) NOT NULL,
    manifest_sha256 bytea NOT NULL,
    historical_corpus_wire bytea CONSTRAINT homewalk_consent_manifest_bindi_historical_corpus_wire_not_null NOT NULL,
    historical_corpus_sha256 bytea CONSTRAINT homewalk_consent_manifest_bin_historical_corpus_sha256_not_null NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_consent_manifest_bindings_check CHECK ((historical_corpus_sha256 = public.digest(historical_corpus_wire, 'sha256'::text))),
    CONSTRAINT homewalk_consent_manifest_bindings_historical_corpus_wire_check CHECK (((octet_length(historical_corpus_wire) >= 1) AND (octet_length(historical_corpus_wire) <= 67108864))),
    CONSTRAINT homewalk_consent_manifest_bindings_imported_revision_check CHECK (((imported_revision >= (1)::numeric) AND (imported_revision <= '18446744073709551615'::numeric))),
    CONSTRAINT homewalk_consent_manifest_bindings_manifest_sha256_check CHECK ((octet_length(manifest_sha256) = 32))
);

ALTER TABLE ONLY engram.homewalk_consent_manifest_bindings FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_consent_manifest_bindings OWNER TO engram_owner;

--
-- Name: homewalk_consent_read_requests; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_consent_read_requests (
    ticket_sha256 bytea NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    receiver_actor_id uuid NOT NULL,
    enrollment_id uuid NOT NULL,
    native_session_id text NOT NULL,
    transaction_id xid8 NOT NULL,
    backend_pid integer NOT NULL,
    caller_actor_id uuid NOT NULL,
    caller_purpose text NOT NULL,
    profile_sha256 bytea NOT NULL,
    imported_revision numeric(20,0) NOT NULL,
    manifest_sha256 bytea NOT NULL,
    import_request_sha256 bytea NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_consent_read_requests_caller_purpose_check CHECK (((octet_length(caller_purpose) >= 1) AND (octet_length(caller_purpose) <= 256) AND (caller_purpose <> '*'::text))),
    CONSTRAINT homewalk_consent_read_requests_import_request_sha256_check CHECK ((octet_length(import_request_sha256) = 32)),
    CONSTRAINT homewalk_consent_read_requests_imported_revision_check CHECK (((imported_revision >= (1)::numeric) AND (imported_revision <= '18446744073709551615'::numeric))),
    CONSTRAINT homewalk_consent_read_requests_manifest_sha256_check CHECK ((octet_length(manifest_sha256) = 32)),
    CONSTRAINT homewalk_consent_read_requests_profile_sha256_check CHECK ((octet_length(profile_sha256) = 32)),
    CONSTRAINT homewalk_consent_read_requests_ticket_sha256_check CHECK ((octet_length(ticket_sha256) = 32))
);

ALTER TABLE ONLY engram.homewalk_consent_read_requests FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_consent_read_requests OWNER TO engram_owner;

--
-- Name: homewalk_consent_sources; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_consent_sources (
    enrollment_id uuid NOT NULL,
    revision bigint NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    receiver_actor_id uuid NOT NULL,
    native_session_id text NOT NULL,
    event_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    event_wire_sha256 bytea NOT NULL,
    source_sha256 bytea NOT NULL,
    source_bytes bigint NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_consent_sources_event_wire_sha256_check CHECK ((octet_length(event_wire_sha256) = 32)),
    CONSTRAINT homewalk_consent_sources_source_bytes_check CHECK (((source_bytes >= 1) AND (source_bytes <= 67108864))),
    CONSTRAINT homewalk_consent_sources_source_sha256_check CHECK ((octet_length(source_sha256) = 32))
);

ALTER TABLE ONLY engram.homewalk_consent_sources FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_consent_sources OWNER TO engram_owner;

--
-- Name: homewalk_external_identities; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_external_identities (
    identity_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    producer_namespace text NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    source_session_id text NOT NULL,
    identity_kind text NOT NULL,
    external_identity_id text NOT NULL,
    observed_entity_id uuid NOT NULL,
    declaration_event_id uuid NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_external_identities_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT homewalk_external_identities_external_identity_id_check CHECK (((octet_length(external_identity_id) >= 1) AND (octet_length(external_identity_id) <= 256))),
    CONSTRAINT homewalk_external_identities_identity_id_check CHECK ((NOT (uuid_extract_version(identity_id) IS DISTINCT FROM 7))),
    CONSTRAINT homewalk_external_identities_identity_kind_check CHECK ((identity_kind = ANY (ARRAY['OBJECT'::text, 'OBSERVED_ANCHOR'::text]))),
    CONSTRAINT homewalk_external_identities_producer_namespace_check CHECK (engram.bounded_unique_ascii_tokens(ARRAY[producer_namespace], 1, 256)),
    CONSTRAINT homewalk_external_identities_purpose_check CHECK ((engram.bounded_unique_ascii_tokens(ARRAY[purpose], 1, 256) AND (purpose <> '*'::text))),
    CONSTRAINT homewalk_external_identities_recorded_at_check CHECK (isfinite(recorded_at)),
    CONSTRAINT homewalk_external_identities_source_session_id_check CHECK (((octet_length(source_session_id) >= 1) AND (octet_length(source_session_id) <= 256)))
);

ALTER TABLE ONLY engram.homewalk_external_identities FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_external_identities OWNER TO engram_owner;

--
-- Name: homewalk_identity_evidence; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_identity_evidence (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    source_event_id uuid NOT NULL,
    reference_ordinal integer NOT NULL,
    evidence_segment_id uuid NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_identity_evidence_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT homewalk_identity_evidence_purpose_check CHECK ((engram.bounded_unique_ascii_tokens(ARRAY[purpose], 1, 256) AND (purpose <> '*'::text))),
    CONSTRAINT homewalk_identity_evidence_recorded_at_check CHECK (isfinite(recorded_at)),
    CONSTRAINT homewalk_identity_evidence_reference_ordinal_check CHECK (((reference_ordinal >= 0) AND (reference_ordinal <= 255)))
);

ALTER TABLE ONLY engram.homewalk_identity_evidence FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_identity_evidence OWNER TO engram_owner;

--
-- Name: homewalk_identity_reviews; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_identity_reviews (
    mapping_event_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    identity_id uuid NOT NULL,
    candidate_batch_event_id uuid NOT NULL,
    external_candidate_id text NOT NULL,
    candidate_sha256 bytea NOT NULL,
    assessment_event_id uuid NOT NULL,
    review_event_id uuid NOT NULL,
    hypothesis_id uuid NOT NULL,
    resolution_id uuid,
    compensation_split_id uuid,
    supersedes_mapping_event_id uuid,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_identity_reviews_candidate_sha256_check CHECK ((octet_length(candidate_sha256) = 32)),
    CONSTRAINT homewalk_identity_reviews_check CHECK (((supersedes_mapping_event_id IS NULL) OR (supersedes_mapping_event_id <> mapping_event_id))),
    CONSTRAINT homewalk_identity_reviews_check1 CHECK (((compensation_split_id IS NULL) OR (supersedes_mapping_event_id IS NOT NULL))),
    CONSTRAINT homewalk_identity_reviews_check2 CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT homewalk_identity_reviews_external_candidate_id_check CHECK (((octet_length(external_candidate_id) >= 1) AND (octet_length(external_candidate_id) <= 256))),
    CONSTRAINT homewalk_identity_reviews_recorded_at_check CHECK (isfinite(recorded_at))
);

ALTER TABLE ONLY engram.homewalk_identity_reviews FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_identity_reviews OWNER TO engram_owner;

--
-- Name: homewalk_image_identities; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_image_identities (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    profile_sha256 bytea NOT NULL,
    producer_namespace text NOT NULL,
    assertion_event_id uuid NOT NULL,
    assertion_wire_sha256 bytea NOT NULL,
    source_import_id uuid NOT NULL,
    source_import_request_sha256 bytea NOT NULL,
    source_event_id uuid NOT NULL,
    reference_ordinal integer NOT NULL,
    evidence_segment_id uuid NOT NULL,
    entity_id uuid NOT NULL,
    alias_id uuid,
    entity_type text NOT NULL,
    entity_privacy_scope text[] NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_image_identities_assertion_wire_sha256_check CHECK ((octet_length(assertion_wire_sha256) = 32)),
    CONSTRAINT homewalk_image_identities_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT homewalk_image_identities_entity_privacy_scope_check CHECK (engram.bounded_unique_ascii_tokens(entity_privacy_scope, 256, 256)),
    CONSTRAINT homewalk_image_identities_entity_type_check CHECK ((entity_type = ANY (ARRAY['OBJECT_INSTANCE'::text, 'PLACE'::text]))),
    CONSTRAINT homewalk_image_identities_profile_sha256_check CHECK ((octet_length(profile_sha256) = 32)),
    CONSTRAINT homewalk_image_identities_purpose_check CHECK ((engram.bounded_unique_ascii_tokens(ARRAY[purpose], 1, 256) AND (purpose <> '*'::text))),
    CONSTRAINT homewalk_image_identities_recorded_at_check CHECK (isfinite(recorded_at)),
    CONSTRAINT homewalk_image_identities_reference_ordinal_check CHECK (((reference_ordinal >= 0) AND (reference_ordinal <= 255))),
    CONSTRAINT homewalk_image_identities_source_import_request_sha256_check CHECK ((octet_length(source_import_request_sha256) = 32))
);

ALTER TABLE ONLY engram.homewalk_image_identities FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_image_identities OWNER TO engram_owner;

--
-- Name: homewalk_image_teachings; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_image_teachings (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    profile_sha256 bytea NOT NULL,
    producer_namespace text NOT NULL,
    assertion_event_id uuid NOT NULL,
    assertion_wire_sha256 bytea NOT NULL,
    source_import_id uuid NOT NULL,
    source_import_request_sha256 bytea NOT NULL,
    source_event_id uuid NOT NULL,
    reference_ordinal integer NOT NULL,
    evidence_segment_id uuid NOT NULL,
    object_entity_id uuid NOT NULL,
    place_entity_id uuid NOT NULL,
    object_alias_id uuid,
    place_alias_id uuid,
    claim_id uuid NOT NULL,
    entity_privacy_scope text[] NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_image_teachings_assertion_wire_sha256_check CHECK ((octet_length(assertion_wire_sha256) = 32)),
    CONSTRAINT homewalk_image_teachings_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT homewalk_image_teachings_check1 CHECK ((place_entity_id <> object_entity_id)),
    CONSTRAINT homewalk_image_teachings_entity_privacy_scope_check CHECK (engram.bounded_unique_ascii_tokens(entity_privacy_scope, 256, 256)),
    CONSTRAINT homewalk_image_teachings_profile_sha256_check CHECK ((octet_length(profile_sha256) = 32)),
    CONSTRAINT homewalk_image_teachings_purpose_check CHECK ((engram.bounded_unique_ascii_tokens(ARRAY[purpose], 1, 256) AND (purpose <> '*'::text))),
    CONSTRAINT homewalk_image_teachings_recorded_at_check CHECK (isfinite(recorded_at)),
    CONSTRAINT homewalk_image_teachings_reference_ordinal_check CHECK (((reference_ordinal >= 0) AND (reference_ordinal <= 255))),
    CONSTRAINT homewalk_image_teachings_source_import_request_sha256_check CHECK ((octet_length(source_import_request_sha256) = 32))
);

ALTER TABLE ONLY engram.homewalk_image_teachings FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_image_teachings OWNER TO engram_owner;

--
-- Name: homewalk_import_keys; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_import_keys (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    producer_namespace text NOT NULL,
    caller_key text NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    import_id uuid NOT NULL,
    CONSTRAINT homewalk_import_keys_caller_key_check CHECK (((octet_length(caller_key) >= 1) AND (octet_length(caller_key) <= 128))),
    CONSTRAINT homewalk_import_keys_caller_key_check1 CHECK ((caller_key ~ '^[A-Za-z0-9._:-]+$'::text)),
    CONSTRAINT homewalk_import_keys_check CHECK ((purpose_scope = ARRAY[purpose]))
);

ALTER TABLE ONLY engram.homewalk_import_keys FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_import_keys OWNER TO engram_owner;

--
-- Name: homewalk_import_receipts; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_import_receipts (
    import_id uuid NOT NULL,
    receipt_revision bigint NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    producer_namespace text NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    phase smallint NOT NULL,
    protobuf bytea NOT NULL,
    wire_sha256 bytea NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_import_receipts_check CHECK ((wire_sha256 = public.digest(protobuf, 'sha256'::text))),
    CONSTRAINT homewalk_import_receipts_check1 CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT homewalk_import_receipts_phase_check CHECK (((phase >= 1) AND (phase <= 7))),
    CONSTRAINT homewalk_import_receipts_protobuf_check CHECK (((octet_length(protobuf) >= 1) AND (octet_length(protobuf) <= 1048576))),
    CONSTRAINT homewalk_import_receipts_receipt_revision_check CHECK ((receipt_revision > 0)),
    CONSTRAINT homewalk_import_receipts_recorded_at_check CHECK (isfinite(recorded_at))
);

ALTER TABLE ONLY engram.homewalk_import_receipts FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_import_receipts OWNER TO engram_owner;

--
-- Name: homewalk_imports; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_imports (
    import_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    profile_sha256 bytea NOT NULL,
    producer_namespace text NOT NULL,
    source_session_id text NOT NULL,
    imported_revision numeric(20,0) NOT NULL,
    request_wire bytea NOT NULL,
    request_sha256 bytea NOT NULL,
    created_by_actor_id uuid NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    contract_version text DEFAULT 'engram.homewalk-import/v1'::text NOT NULL,
    CONSTRAINT homewalk_imports_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT homewalk_imports_contract_version_check CHECK ((contract_version = ANY (ARRAY['engram.homewalk-import/v1'::text, 'engram.homewalk-import/v2'::text, 'engram.homewalk-source-import/v1'::text, 'engram.homewalk-source-import/v2'::text]))),
    CONSTRAINT homewalk_imports_import_id_check CHECK ((NOT (uuid_extract_version(import_id) IS DISTINCT FROM 7))),
    CONSTRAINT homewalk_imports_imported_revision_check CHECK (((imported_revision >= (1)::numeric) AND (imported_revision <= '18446744073709551615'::numeric))),
    CONSTRAINT homewalk_imports_producer_namespace_check CHECK (engram.bounded_unique_ascii_tokens(ARRAY[producer_namespace], 1, 256)),
    CONSTRAINT homewalk_imports_profile_sha256_check CHECK ((octet_length(profile_sha256) = 32)),
    CONSTRAINT homewalk_imports_purpose_check CHECK ((engram.bounded_unique_ascii_tokens(ARRAY[purpose], 1, 256) AND (purpose <> '*'::text))),
    CONSTRAINT homewalk_imports_recorded_at_check CHECK (isfinite(recorded_at)),
    CONSTRAINT homewalk_imports_request_digest_check CHECK ((request_sha256 = public.digest((decode(
CASE contract_version
    WHEN 'engram.homewalk-import/v1'::text THEN '454e4752414d00484f4d4557414c4b5f494d504f52545f5245515545535400563100'::text
    WHEN 'engram.homewalk-import/v2'::text THEN '454e4752414d00484f4d4557414c4b5f494d504f52545f5245515545535400563200'::text
    WHEN 'engram.homewalk-source-import/v1'::text THEN '454e4752414d00484f4d4557414c4b5f534f555243455f494d504f52545f5245515545535400563100'::text
    WHEN 'engram.homewalk-source-import/v2'::text THEN '454e4752414d00484f4d4557414c4b5f534f555243455f494d504f52545f5245515545535400563200'::text
    ELSE NULL::text
END, 'hex'::text) || request_wire), 'sha256'::text))),
    CONSTRAINT homewalk_imports_request_sha256_check CHECK ((octet_length(request_sha256) = 32)),
    CONSTRAINT homewalk_imports_request_wire_check CHECK (((octet_length(request_wire) >= 1) AND (octet_length(request_wire) <= 1048576))),
    CONSTRAINT homewalk_imports_source_session_id_check CHECK (((octet_length(source_session_id) >= 1) AND (octet_length(source_session_id) <= 256)))
);

ALTER TABLE ONLY engram.homewalk_imports FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_imports OWNER TO engram_owner;

--
-- Name: homewalk_model_bindings; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_model_bindings (
    event_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    profile_sha256 bytea NOT NULL,
    model_id uuid NOT NULL,
    proposer_version text NOT NULL,
    proposing_actor_id uuid NOT NULL,
    proposing_actor_type text NOT NULL,
    payload_sha256 bytea NOT NULL,
    manifest_wire_sha256 bytea NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_model_bindings_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT homewalk_model_bindings_manifest_wire_sha256_check CHECK ((octet_length(manifest_wire_sha256) = 32)),
    CONSTRAINT homewalk_model_bindings_model_id_check CHECK ((NOT (uuid_extract_version(model_id) IS DISTINCT FROM 7))),
    CONSTRAINT homewalk_model_bindings_payload_sha256_check CHECK ((octet_length(payload_sha256) = 32)),
    CONSTRAINT homewalk_model_bindings_proposer_version_check CHECK (engram.bounded_unique_ascii_tokens(ARRAY[proposer_version], 1, 256)),
    CONSTRAINT homewalk_model_bindings_proposing_actor_type_check CHECK ((proposing_actor_type = 'MODEL'::text)),
    CONSTRAINT homewalk_model_bindings_recorded_at_check CHECK (isfinite(recorded_at))
);

ALTER TABLE ONLY engram.homewalk_model_bindings FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_model_bindings OWNER TO engram_owner;

--
-- Name: homewalk_model_registrar_profiles; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_model_registrar_profiles (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    profile_sha256 bytea NOT NULL,
    registrar_actor_id uuid NOT NULL,
    registrar_actor_type text NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_model_registrar_profiles_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT homewalk_model_registrar_profiles_profile_sha256_check CHECK ((octet_length(profile_sha256) = 32)),
    CONSTRAINT homewalk_model_registrar_profiles_purpose_check CHECK ((engram.bounded_unique_ascii_tokens(ARRAY[purpose], 1, 256) AND (purpose <> '*'::text))),
    CONSTRAINT homewalk_model_registrar_profiles_recorded_at_check CHECK (isfinite(recorded_at)),
    CONSTRAINT homewalk_model_registrar_profiles_registrar_actor_type_check CHECK ((registrar_actor_type = ANY (ARRAY['HUMAN'::text, 'SERVICE'::text])))
);

ALTER TABLE ONLY engram.homewalk_model_registrar_profiles FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_model_registrar_profiles OWNER TO engram_owner;

--
-- Name: homewalk_source_admissions; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.homewalk_source_admissions (
    event_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    grant_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    profile_sha256 bytea NOT NULL,
    producer_namespace text NOT NULL,
    wire_sha256 bytea NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_source_admissions_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT homewalk_source_admissions_recorded_at_check CHECK (isfinite(recorded_at)),
    CONSTRAINT homewalk_source_admissions_wire_sha256_check CHECK ((octet_length(wire_sha256) = 32))
);

ALTER TABLE ONLY engram.homewalk_source_admissions FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.homewalk_source_admissions OWNER TO engram_owner;

--
-- Name: hub_evidence_durability_receipts; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.hub_evidence_durability_receipts (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    completion_message_id bytea NOT NULL,
    completion_operation_digest bytea CONSTRAINT hub_evidence_durability_rec_completion_operation_diges_not_null NOT NULL,
    ticket_id uuid NOT NULL,
    receipt_id uuid DEFAULT uuidv7() NOT NULL,
    evidence_id uuid NOT NULL,
    object_digest bytea NOT NULL,
    durable_bytes numeric(20,0) NOT NULL,
    verified_object_version text CONSTRAINT hub_evidence_durability_receip_verified_object_version_not_null NOT NULL,
    applied_session_id uuid NOT NULL,
    applied_session_epoch numeric(20,0) NOT NULL,
    receipt_authority text DEFAULT 'local-development-only'::text NOT NULL,
    signature bytea DEFAULT '\x'::bytea NOT NULL,
    purpose_scope text[] NOT NULL,
    persisted_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT hub_evidence_durability_recei_completion_operation_digest_check CHECK ((octet_length(completion_operation_digest) = 32)),
    CONSTRAINT hub_evidence_durability_receipts_applied_session_epoch_check CHECK (((applied_session_epoch >= (1)::numeric) AND (applied_session_epoch <= '18446744073709551615'::numeric))),
    CONSTRAINT hub_evidence_durability_receipts_completion_message_id_check CHECK (((octet_length(completion_message_id) >= 1) AND (octet_length(completion_message_id) <= 64))),
    CONSTRAINT hub_evidence_durability_receipts_durable_bytes_check CHECK (((durable_bytes >= (0)::numeric) AND (durable_bytes <= '18446744073709551615'::numeric))),
    CONSTRAINT hub_evidence_durability_receipts_evidence_id_check CHECK ((NOT (uuid_extract_version(evidence_id) IS DISTINCT FROM 7))),
    CONSTRAINT hub_evidence_durability_receipts_object_digest_check CHECK ((octet_length(object_digest) = 32)),
    CONSTRAINT hub_evidence_durability_receipts_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT hub_evidence_durability_receipts_receipt_authority_check CHECK ((receipt_authority = 'local-development-only'::text)),
    CONSTRAINT hub_evidence_durability_receipts_receipt_id_check CHECK ((NOT (uuid_extract_version(receipt_id) IS DISTINCT FROM 7))),
    CONSTRAINT hub_evidence_durability_receipts_signature_check CHECK ((octet_length(signature) = 0)),
    CONSTRAINT hub_evidence_durability_receipts_single_purpose_scope_check CHECK (((cardinality(purpose_scope) = 1) AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256) AND (array_ndims(purpose_scope) = 1) AND (array_lower(purpose_scope, 1) = 1) AND (array_upper(purpose_scope, 1) = 1) AND (purpose_scope[1] IS NOT NULL))),
    CONSTRAINT hub_evidence_durability_receipts_verified_object_version_check CHECK ((verified_object_version ~ '^[0-9a-f]{64}$'::text))
);

ALTER TABLE ONLY engram.hub_evidence_durability_receipts FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.hub_evidence_durability_receipts OWNER TO engram_owner;

--
-- Name: hub_evidence_upload_observations; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.hub_evidence_upload_observations (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    ticket_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    evidence_sha256 bytea NOT NULL,
    uploaded_bytes numeric(20,0) NOT NULL,
    object_version text NOT NULL,
    purpose_scope text[] NOT NULL,
    verified_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT hub_evidence_upload_observations_check CHECK ((decode(object_version, 'hex'::text) = evidence_sha256)),
    CONSTRAINT hub_evidence_upload_observations_evidence_sha256_check CHECK ((octet_length(evidence_sha256) = 32)),
    CONSTRAINT hub_evidence_upload_observations_object_version_check CHECK ((object_version ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT hub_evidence_upload_observations_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT hub_evidence_upload_observations_single_purpose_scope_check CHECK (((cardinality(purpose_scope) = 1) AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256) AND (array_ndims(purpose_scope) = 1) AND (array_lower(purpose_scope, 1) = 1) AND (array_upper(purpose_scope, 1) = 1) AND (purpose_scope[1] IS NOT NULL))),
    CONSTRAINT hub_evidence_upload_observations_uploaded_bytes_check CHECK (((uploaded_bytes >= (0)::numeric) AND (uploaded_bytes <= '18446744073709551615'::numeric)))
);

ALTER TABLE ONLY engram.hub_evidence_upload_observations FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.hub_evidence_upload_observations OWNER TO engram_owner;

--
-- Name: hub_evidence_upload_tickets; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.hub_evidence_upload_tickets (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    manifest_message_id bytea NOT NULL,
    manifest_operation_digest bytea NOT NULL,
    ticket_id uuid DEFAULT uuidv7() NOT NULL,
    evidence_id uuid NOT NULL,
    evidence_kind engram.evidence_kind NOT NULL,
    mime_type text NOT NULL,
    evidence_byte_size numeric(20,0) NOT NULL,
    evidence_sha256 bytea NOT NULL,
    source_created_at timestamp with time zone NOT NULL,
    encrypted boolean NOT NULL,
    key_reference bytea,
    retention_class engram.retention_class NOT NULL,
    privacy_class engram.privacy_class NOT NULL,
    source_actor_id uuid NOT NULL,
    ticket_token_sha256 bytea NOT NULL,
    local_root_id text NOT NULL,
    relative_path text NOT NULL,
    method text DEFAULT 'PUT'::text NOT NULL,
    issued_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    applied_session_id uuid NOT NULL,
    applied_session_epoch numeric(20,0) NOT NULL,
    admission_scope text DEFAULT 'local-development-only'::text NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT hub_evidence_upload_tickets_admission_scope_check CHECK ((admission_scope = 'local-development-only'::text)),
    CONSTRAINT hub_evidence_upload_tickets_applied_session_epoch_check CHECK (((applied_session_epoch >= (1)::numeric) AND (applied_session_epoch <= '18446744073709551615'::numeric))),
    CONSTRAINT hub_evidence_upload_tickets_check CHECK ((((NOT encrypted) AND (key_reference IS NULL)) OR (encrypted AND (key_reference IS NOT NULL) AND (octet_length(key_reference) > 0)))),
    CONSTRAINT hub_evidence_upload_tickets_check1 CHECK (((expires_at > issued_at) AND (expires_at <= (issued_at + '00:15:00'::interval)))),
    CONSTRAINT hub_evidence_upload_tickets_evidence_byte_size_check CHECK (((evidence_byte_size >= (0)::numeric) AND (evidence_byte_size <= '18446744073709551615'::numeric))),
    CONSTRAINT hub_evidence_upload_tickets_evidence_id_check CHECK ((NOT (uuid_extract_version(evidence_id) IS DISTINCT FROM 7))),
    CONSTRAINT hub_evidence_upload_tickets_evidence_sha256_check CHECK ((octet_length(evidence_sha256) = 32)),
    CONSTRAINT hub_evidence_upload_tickets_local_root_id_check CHECK (((octet_length(local_root_id) >= 1) AND (octet_length(local_root_id) <= 128))),
    CONSTRAINT hub_evidence_upload_tickets_local_root_id_check1 CHECK ((local_root_id ~ '^[A-Za-z0-9][A-Za-z0-9._-]*$'::text)),
    CONSTRAINT hub_evidence_upload_tickets_manifest_message_id_check CHECK (((octet_length(manifest_message_id) >= 1) AND (octet_length(manifest_message_id) <= 64))),
    CONSTRAINT hub_evidence_upload_tickets_manifest_operation_digest_check CHECK ((octet_length(manifest_operation_digest) = 32)),
    CONSTRAINT hub_evidence_upload_tickets_method_check CHECK ((method = 'PUT'::text)),
    CONSTRAINT hub_evidence_upload_tickets_mime_type_check CHECK (((octet_length(mime_type) >= 1) AND (octet_length(mime_type) <= 256))),
    CONSTRAINT hub_evidence_upload_tickets_mime_type_check1 CHECK (((mime_type = btrim(mime_type)) AND (mime_type !~ '[^\x20-\x7e]'::text))),
    CONSTRAINT hub_evidence_upload_tickets_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT hub_evidence_upload_tickets_relative_path_check CHECK (((octet_length(relative_path) >= 1) AND (octet_length(relative_path) <= 4096))),
    CONSTRAINT hub_evidence_upload_tickets_relative_path_check1 CHECK ((relative_path !~ '(^/|\\|://|(^|/)\.{1,2}(/|$)|//)'::text)),
    CONSTRAINT hub_evidence_upload_tickets_single_purpose_scope_check CHECK (((cardinality(purpose_scope) = 1) AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256) AND (array_ndims(purpose_scope) = 1) AND (array_lower(purpose_scope, 1) = 1) AND (array_upper(purpose_scope, 1) = 1) AND (purpose_scope[1] IS NOT NULL))),
    CONSTRAINT hub_evidence_upload_tickets_source_actor_id_check CHECK ((NOT (uuid_extract_version(source_actor_id) IS DISTINCT FROM 7))),
    CONSTRAINT hub_evidence_upload_tickets_ticket_id_check CHECK ((NOT (uuid_extract_version(ticket_id) IS DISTINCT FROM 7))),
    CONSTRAINT hub_evidence_upload_tickets_ticket_token_sha256_check CHECK ((octet_length(ticket_token_sha256) = 32))
);

ALTER TABLE ONLY engram.hub_evidence_upload_tickets FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.hub_evidence_upload_tickets OWNER TO engram_owner;

--
-- Name: hub_sync_checkpoints; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.hub_sync_checkpoints (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    cursor_token bytea NOT NULL,
    cursor_receipt_id uuid DEFAULT uuidv7() NOT NULL,
    created_by_session_id uuid NOT NULL,
    created_by_session_epoch numeric(20,0) NOT NULL,
    operation_message_id bytea,
    resolved_through_source_sequence numeric(20,0),
    durable_watermark numeric(20,0),
    receipt_authority text DEFAULT 'local-development-only'::text NOT NULL,
    purpose_scope text[] NOT NULL,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT hub_sync_checkpoints_check CHECK (((resolved_through_source_sequence IS NULL) OR (durable_watermark >= resolved_through_source_sequence))),
    CONSTRAINT hub_sync_checkpoints_created_by_session_epoch_check CHECK (((created_by_session_epoch >= (1)::numeric) AND (created_by_session_epoch <= '18446744073709551615'::numeric))),
    CONSTRAINT hub_sync_checkpoints_cursor_receipt_id_check CHECK ((NOT (uuid_extract_version(cursor_receipt_id) IS DISTINCT FROM 7))),
    CONSTRAINT hub_sync_checkpoints_cursor_token_check CHECK ((octet_length(cursor_token) = 32)),
    CONSTRAINT hub_sync_checkpoints_durable_watermark_check CHECK (((durable_watermark IS NULL) OR ((durable_watermark >= (0)::numeric) AND (durable_watermark <= '18446744073709551615'::numeric)))),
    CONSTRAINT hub_sync_checkpoints_operation_message_id_check CHECK (((operation_message_id IS NULL) OR ((octet_length(operation_message_id) >= 1) AND (octet_length(operation_message_id) <= 64)))),
    CONSTRAINT hub_sync_checkpoints_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT hub_sync_checkpoints_receipt_authority_check CHECK ((receipt_authority = 'local-development-only'::text)),
    CONSTRAINT hub_sync_checkpoints_resolved_through_source_sequence_check CHECK (((resolved_through_source_sequence IS NULL) OR ((resolved_through_source_sequence >= (0)::numeric) AND (resolved_through_source_sequence <= '18446744073709551615'::numeric)))),
    CONSTRAINT hub_sync_checkpoints_single_purpose_scope_check CHECK (((cardinality(purpose_scope) = 1) AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256) AND (array_ndims(purpose_scope) = 1) AND (array_lower(purpose_scope, 1) = 1) AND (array_upper(purpose_scope, 1) = 1) AND (purpose_scope[1] IS NOT NULL)))
);

ALTER TABLE ONLY engram.hub_sync_checkpoints FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.hub_sync_checkpoints OWNER TO engram_owner;

--
-- Name: hub_sync_event_results; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.hub_sync_event_results (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    message_id bytea NOT NULL,
    input_index smallint NOT NULL,
    exact_wire_sha256 bytea NOT NULL,
    claimed_event_id uuid,
    durable_event_id uuid,
    source_sequence numeric(20,0),
    result_status text NOT NULL,
    reason_code text,
    receipt_id uuid,
    receipt_authority text,
    purpose_scope text[] NOT NULL,
    persisted_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT hub_sync_event_results_check CHECK ((((result_status = ANY (ARRAY['ACCEPTED'::text, 'DUPLICATE'::text])) AND (claimed_event_id IS NOT NULL) AND (durable_event_id = claimed_event_id) AND (source_sequence IS NOT NULL) AND (reason_code IS NULL) AND (receipt_id IS NOT NULL) AND (receipt_authority = 'local-development-only'::text)) OR ((result_status = ANY (ARRAY['REJECTED'::text, 'QUARANTINED'::text])) AND (durable_event_id IS NULL) AND (source_sequence IS NULL) AND (reason_code IS NOT NULL) AND (receipt_id IS NULL) AND (receipt_authority IS NULL)))),
    CONSTRAINT hub_sync_event_results_exact_wire_sha256_check CHECK ((octet_length(exact_wire_sha256) = 32)),
    CONSTRAINT hub_sync_event_results_input_index_check CHECK (((input_index >= 0) AND (input_index <= 63))),
    CONSTRAINT hub_sync_event_results_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT hub_sync_event_results_reason_code_check CHECK (((reason_code IS NULL) OR (reason_code ~ '^[A-Z][A-Z0-9_]*$'::text))),
    CONSTRAINT hub_sync_event_results_receipt_id_check CHECK (((receipt_id IS NULL) OR (NOT (uuid_extract_version(receipt_id) IS DISTINCT FROM 7)))),
    CONSTRAINT hub_sync_event_results_result_status_check CHECK ((result_status = ANY (ARRAY['ACCEPTED'::text, 'DUPLICATE'::text, 'REJECTED'::text, 'QUARANTINED'::text]))),
    CONSTRAINT hub_sync_event_results_single_purpose_scope_check CHECK (((cardinality(purpose_scope) = 1) AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256) AND (array_ndims(purpose_scope) = 1) AND (array_lower(purpose_scope, 1) = 1) AND (array_upper(purpose_scope, 1) = 1) AND (purpose_scope[1] IS NOT NULL))),
    CONSTRAINT hub_sync_event_results_source_sequence_check CHECK (((source_sequence IS NULL) OR ((source_sequence >= (0)::numeric) AND (source_sequence <= '18446744073709551615'::numeric))))
);

ALTER TABLE ONLY engram.hub_sync_event_results FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.hub_sync_event_results OWNER TO engram_owner;

--
-- Name: hub_sync_heads; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.hub_sync_heads (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    active_session_id uuid NOT NULL,
    active_session_epoch numeric(20,0) NOT NULL,
    current_cursor_token bytea NOT NULL,
    cursor_receipt_id uuid NOT NULL,
    resolved_through_source_sequence numeric(20,0),
    durable_watermark numeric(20,0),
    admission_scope text DEFAULT 'local-development-only'::text NOT NULL,
    purpose_scope text[] NOT NULL,
    updated_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT hub_sync_heads_active_session_epoch_check CHECK (((active_session_epoch >= (1)::numeric) AND (active_session_epoch <= '18446744073709551615'::numeric))),
    CONSTRAINT hub_sync_heads_active_session_id_check CHECK ((NOT (uuid_extract_version(active_session_id) IS DISTINCT FROM 7))),
    CONSTRAINT hub_sync_heads_admission_scope_check CHECK ((admission_scope = 'local-development-only'::text)),
    CONSTRAINT hub_sync_heads_check CHECK (((resolved_through_source_sequence IS NULL) OR (durable_watermark >= resolved_through_source_sequence))),
    CONSTRAINT hub_sync_heads_current_cursor_token_check CHECK ((octet_length(current_cursor_token) = 32)),
    CONSTRAINT hub_sync_heads_cursor_receipt_id_check CHECK ((NOT (uuid_extract_version(cursor_receipt_id) IS DISTINCT FROM 7))),
    CONSTRAINT hub_sync_heads_durable_watermark_check CHECK (((durable_watermark IS NULL) OR ((durable_watermark >= (0)::numeric) AND (durable_watermark <= '18446744073709551615'::numeric)))),
    CONSTRAINT hub_sync_heads_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT hub_sync_heads_resolved_through_source_sequence_check CHECK (((resolved_through_source_sequence IS NULL) OR ((resolved_through_source_sequence >= (0)::numeric) AND (resolved_through_source_sequence <= '18446744073709551615'::numeric)))),
    CONSTRAINT hub_sync_heads_robot_boot_id_check CHECK ((NOT (uuid_extract_version(robot_boot_id) IS DISTINCT FROM 7))),
    CONSTRAINT hub_sync_heads_single_purpose_scope_check CHECK (((cardinality(purpose_scope) = 1) AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256) AND (array_ndims(purpose_scope) = 1) AND (array_lower(purpose_scope, 1) = 1) AND (array_upper(purpose_scope, 1) = 1) AND (purpose_scope[1] IS NOT NULL)))
);

ALTER TABLE ONLY engram.hub_sync_heads FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.hub_sync_heads OWNER TO engram_owner;

--
-- Name: hub_sync_operations; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.hub_sync_operations (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    message_id bytea NOT NULL,
    operation_digest bytea NOT NULL,
    batch_id bytea NOT NULL,
    batch_sha256 bytea NOT NULL,
    applied_session_id uuid NOT NULL,
    applied_session_epoch numeric(20,0) NOT NULL,
    committed_cursor_token bytea NOT NULL,
    resolved_through_source_sequence numeric(20,0),
    durable_watermark numeric(20,0),
    admission_scope text DEFAULT 'local-development-only'::text NOT NULL,
    purpose_scope text[] NOT NULL,
    committed_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT hub_sync_operations_admission_scope_check CHECK ((admission_scope = 'local-development-only'::text)),
    CONSTRAINT hub_sync_operations_applied_session_epoch_check CHECK (((applied_session_epoch >= (1)::numeric) AND (applied_session_epoch <= '18446744073709551615'::numeric))),
    CONSTRAINT hub_sync_operations_batch_id_check CHECK (((octet_length(batch_id) >= 1) AND (octet_length(batch_id) <= 64))),
    CONSTRAINT hub_sync_operations_batch_sha256_check CHECK ((octet_length(batch_sha256) = 32)),
    CONSTRAINT hub_sync_operations_check CHECK (((resolved_through_source_sequence IS NULL) OR (durable_watermark >= resolved_through_source_sequence))),
    CONSTRAINT hub_sync_operations_committed_cursor_token_check CHECK ((octet_length(committed_cursor_token) = 32)),
    CONSTRAINT hub_sync_operations_durable_watermark_check CHECK (((durable_watermark IS NULL) OR ((durable_watermark >= (0)::numeric) AND (durable_watermark <= '18446744073709551615'::numeric)))),
    CONSTRAINT hub_sync_operations_message_id_check CHECK (((octet_length(message_id) >= 1) AND (octet_length(message_id) <= 64))),
    CONSTRAINT hub_sync_operations_operation_digest_check CHECK ((octet_length(operation_digest) = 32)),
    CONSTRAINT hub_sync_operations_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT hub_sync_operations_resolved_through_source_sequence_check CHECK (((resolved_through_source_sequence IS NULL) OR ((resolved_through_source_sequence >= (0)::numeric) AND (resolved_through_source_sequence <= '18446744073709551615'::numeric)))),
    CONSTRAINT hub_sync_operations_single_purpose_scope_check CHECK (((cardinality(purpose_scope) = 1) AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256) AND (array_ndims(purpose_scope) = 1) AND (array_lower(purpose_scope, 1) = 1) AND (array_upper(purpose_scope, 1) = 1) AND (purpose_scope[1] IS NOT NULL)))
);

ALTER TABLE ONLY engram.hub_sync_operations FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.hub_sync_operations OWNER TO engram_owner;

--
-- Name: hub_sync_runtime_observations; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.hub_sync_runtime_observations (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    session_id uuid NOT NULL,
    session_epoch numeric(20,0) NOT NULL,
    server_observation_id uuid DEFAULT uuidv7() NOT NULL,
    message_id bytea NOT NULL,
    operation_digest bytea NOT NULL,
    producer_revision numeric(20,0) NOT NULL,
    observation_kind text NOT NULL,
    transport_profile text NOT NULL,
    observed_at_seconds bigint NOT NULL,
    observed_at_nanos integer NOT NULL,
    last_local_source_sequence numeric(20,0),
    last_acknowledged_source_sequence numeric(20,0),
    cursor_token bytea,
    cursor_receipt_id uuid,
    cursor_tenant_id uuid,
    cursor_site_id uuid,
    cursor_robot_id uuid,
    cursor_robot_boot_id uuid,
    cursor_resolved_through_source_sequence numeric(20,0),
    canonical_observation_bytes bytea CONSTRAINT hub_sync_runtime_observatio_canonical_observation_byte_not_null NOT NULL,
    purpose_scope text[] NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT hub_sync_runtime_observation_cursor_resolved_through_sour_check CHECK (((cursor_resolved_through_source_sequence IS NULL) OR ((cursor_resolved_through_source_sequence >= (0)::numeric) AND (cursor_resolved_through_source_sequence <= '18446744073709551615'::numeric)))),
    CONSTRAINT hub_sync_runtime_observation_last_acknowledged_source_seq_check CHECK (((last_acknowledged_source_sequence IS NULL) OR ((last_acknowledged_source_sequence >= (0)::numeric) AND (last_acknowledged_source_sequence <= '18446744073709551615'::numeric)))),
    CONSTRAINT hub_sync_runtime_observations_canonical_observation_bytes_check CHECK (((octet_length(canonical_observation_bytes) >= 1) AND (octet_length(canonical_observation_bytes) <= 1048576))),
    CONSTRAINT hub_sync_runtime_observations_check CHECK (((observation_kind = 'HEARTBEAT'::text) OR ((observation_kind = 'GOODBYE'::text) AND (last_local_source_sequence IS NULL) AND (last_acknowledged_source_sequence IS NULL) AND (cursor_token IS NULL) AND (cursor_receipt_id IS NULL) AND (cursor_tenant_id IS NULL) AND (cursor_site_id IS NULL) AND (cursor_robot_id IS NULL) AND (cursor_robot_boot_id IS NULL) AND (cursor_resolved_through_source_sequence IS NULL)))),
    CONSTRAINT hub_sync_runtime_observations_check1 CHECK ((((cursor_token IS NULL) AND (cursor_receipt_id IS NULL) AND (cursor_tenant_id IS NULL) AND (cursor_site_id IS NULL) AND (cursor_robot_id IS NULL) AND (cursor_robot_boot_id IS NULL) AND (cursor_resolved_through_source_sequence IS NULL)) OR ((cursor_token IS NOT NULL) AND (cursor_receipt_id IS NOT NULL) AND (cursor_tenant_id IS NOT NULL) AND (cursor_site_id IS NOT NULL) AND (cursor_robot_id IS NOT NULL) AND (cursor_robot_boot_id IS NOT NULL)))),
    CONSTRAINT hub_sync_runtime_observations_cursor_receipt_id_check CHECK (((cursor_receipt_id IS NULL) OR (NOT (uuid_extract_version(cursor_receipt_id) IS DISTINCT FROM 7)))),
    CONSTRAINT hub_sync_runtime_observations_cursor_token_check CHECK (((cursor_token IS NULL) OR (octet_length(cursor_token) = 32))),
    CONSTRAINT hub_sync_runtime_observations_last_local_source_sequence_check CHECK (((last_local_source_sequence IS NULL) OR ((last_local_source_sequence >= (0)::numeric) AND (last_local_source_sequence <= '18446744073709551615'::numeric)))),
    CONSTRAINT hub_sync_runtime_observations_message_id_check CHECK (((octet_length(message_id) >= 1) AND (octet_length(message_id) <= 64))),
    CONSTRAINT hub_sync_runtime_observations_observation_kind_check CHECK ((observation_kind = ANY (ARRAY['HEARTBEAT'::text, 'GOODBYE'::text]))),
    CONSTRAINT hub_sync_runtime_observations_observed_at_nanos_check CHECK (((observed_at_nanos >= 0) AND (observed_at_nanos <= 999999999))),
    CONSTRAINT hub_sync_runtime_observations_observed_at_seconds_check CHECK (((observed_at_seconds >= '-62135596800'::bigint) AND (observed_at_seconds <= '253402300799'::bigint))),
    CONSTRAINT hub_sync_runtime_observations_operation_digest_check CHECK ((octet_length(operation_digest) = 32)),
    CONSTRAINT hub_sync_runtime_observations_producer_revision_check CHECK (((producer_revision >= (1)::numeric) AND (producer_revision <= '18446744073709551615'::numeric))),
    CONSTRAINT hub_sync_runtime_observations_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT hub_sync_runtime_observations_server_observation_id_check CHECK ((NOT (uuid_extract_version(server_observation_id) IS DISTINCT FROM 7))),
    CONSTRAINT hub_sync_runtime_observations_session_epoch_check CHECK (((session_epoch >= (1)::numeric) AND (session_epoch <= '18446744073709551615'::numeric))),
    CONSTRAINT hub_sync_runtime_observations_session_id_check CHECK ((NOT (uuid_extract_version(session_id) IS DISTINCT FROM 7))),
    CONSTRAINT hub_sync_runtime_observations_single_purpose_scope_check CHECK (((cardinality(purpose_scope) = 1) AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256) AND (array_ndims(purpose_scope) = 1) AND (array_lower(purpose_scope, 1) = 1) AND (array_upper(purpose_scope, 1) = 1) AND (purpose_scope[1] IS NOT NULL) AND (purpose_scope[1] <> '*'::text))),
    CONSTRAINT hub_sync_runtime_observations_transport_profile_check CHECK ((transport_profile = ANY (ARRAY['LOCAL_DEVELOPMENT_ONLY'::text, 'WORKLOAD_MTLS'::text])))
);

ALTER TABLE ONLY engram.hub_sync_runtime_observations FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.hub_sync_runtime_observations OWNER TO engram_owner;

--
-- Name: hub_sync_sessions; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.hub_sync_sessions (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    session_id uuid NOT NULL,
    session_epoch numeric(20,0) NOT NULL,
    selected_protocol_version text NOT NULL,
    presented_cursor_token bytea,
    admission_scope text DEFAULT 'local-development-only'::text NOT NULL,
    purpose_scope text[] NOT NULL,
    opened_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT hub_sync_sessions_admission_scope_check CHECK ((admission_scope = 'local-development-only'::text)),
    CONSTRAINT hub_sync_sessions_presented_cursor_token_check CHECK (((presented_cursor_token IS NULL) OR (octet_length(presented_cursor_token) = 32))),
    CONSTRAINT hub_sync_sessions_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT hub_sync_sessions_selected_protocol_version_check CHECK (((octet_length(selected_protocol_version) >= 1) AND (octet_length(selected_protocol_version) <= 128) AND (selected_protocol_version = btrim(selected_protocol_version)) AND (selected_protocol_version !~ '[^\x20-\x7e]'::text) AND (selected_protocol_version !~ '\+'::text))),
    CONSTRAINT hub_sync_sessions_session_epoch_check CHECK (((session_epoch >= (1)::numeric) AND (session_epoch <= '18446744073709551615'::numeric))),
    CONSTRAINT hub_sync_sessions_session_id_check CHECK ((NOT (uuid_extract_version(session_id) IS DISTINCT FROM 7))),
    CONSTRAINT hub_sync_sessions_single_purpose_scope_check CHECK (((cardinality(purpose_scope) = 1) AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256) AND (array_ndims(purpose_scope) = 1) AND (array_lower(purpose_scope, 1) = 1) AND (array_upper(purpose_scope, 1) = 1) AND (purpose_scope[1] IS NOT NULL)))
);

ALTER TABLE ONLY engram.hub_sync_sessions FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.hub_sync_sessions OWNER TO engram_owner;

--
-- Name: identity_hypotheses; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.identity_hypotheses (
    hypothesis_id uuid DEFAULT uuidv7() NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    observed_entity_id uuid NOT NULL,
    observation_event_id uuid NOT NULL,
    proposed_by_actor_id uuid NOT NULL,
    status text NOT NULL,
    probability_tolerance double precision NOT NULL,
    automatic_merge_threshold double precision NOT NULL,
    automatic_merge_tolerance double precision NOT NULL,
    expected_candidate_count integer NOT NULL,
    expected_evidence_segment_count integer NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT identity_hypotheses_automatic_merge_threshold_check CHECK (((automatic_merge_threshold <> ALL (ARRAY['NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision])) AND (automatic_merge_threshold > (0.0)::double precision) AND (automatic_merge_threshold <= (1.0)::double precision))),
    CONSTRAINT identity_hypotheses_automatic_merge_tolerance_check CHECK (((automatic_merge_tolerance <> ALL (ARRAY['NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision])) AND (automatic_merge_tolerance >= (0.0)::double precision) AND (automatic_merge_tolerance <= (0.000001)::double precision))),
    CONSTRAINT identity_hypotheses_expected_candidate_count_check CHECK (((expected_candidate_count >= 1) AND (expected_candidate_count <= 256))),
    CONSTRAINT identity_hypotheses_expected_evidence_segment_count_check CHECK (((expected_evidence_segment_count >= 1) AND (expected_evidence_segment_count <= 256))),
    CONSTRAINT identity_hypotheses_hypothesis_id_check CHECK ((NOT (uuid_extract_version(hypothesis_id) IS DISTINCT FROM 7))),
    CONSTRAINT identity_hypotheses_probability_tolerance_check CHECK (((probability_tolerance <> ALL (ARRAY['NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision])) AND (probability_tolerance >= (0.0)::double precision) AND (probability_tolerance <= (0.000001)::double precision))),
    CONSTRAINT identity_hypotheses_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT identity_hypotheses_status_check CHECK ((btrim(status) <> ''::text))
);

ALTER TABLE ONLY engram.identity_hypotheses FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.identity_hypotheses OWNER TO engram_owner;

--
-- Name: identity_hypothesis_candidates; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.identity_hypothesis_candidates (
    candidate_id uuid DEFAULT uuidv7() NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    hypothesis_id uuid NOT NULL,
    candidate_entity_id uuid,
    new_entity boolean DEFAULT false NOT NULL,
    probability double precision NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT identity_hypothesis_candidates_candidate_id_check CHECK ((NOT (uuid_extract_version(candidate_id) IS DISTINCT FROM 7))),
    CONSTRAINT identity_hypothesis_candidates_check CHECK ((num_nonnulls(candidate_entity_id, NULLIF(new_entity, false)) = 1)),
    CONSTRAINT identity_hypothesis_candidates_probability_check CHECK (((probability <> ALL (ARRAY['NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision])) AND (probability >= (0.0)::double precision) AND (probability <= (1.0)::double precision))),
    CONSTRAINT identity_hypothesis_candidates_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.identity_hypothesis_candidates FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.identity_hypothesis_candidates OWNER TO engram_owner;

--
-- Name: identity_hypothesis_evidence_segments; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.identity_hypothesis_evidence_segments (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    hypothesis_id uuid NOT NULL,
    evidence_segment_id uuid CONSTRAINT identity_hypothesis_evidence_segme_evidence_segment_id_not_null NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT identity_hypothesis_evidence_segments_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.identity_hypothesis_evidence_segments FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.identity_hypothesis_evidence_segments OWNER TO engram_owner;

--
-- Name: identity_resolution_outcomes; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.identity_resolution_outcomes (
    resolution_id uuid DEFAULT uuidv7() NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    hypothesis_id uuid NOT NULL,
    resolution_event_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    outcome text NOT NULL,
    selected_entity_id uuid,
    selected_probability double precision,
    merge_id uuid,
    reason text NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT identity_resolution_outcomes_check CHECK ((((outcome = 'REMAIN_UNRESOLVED'::text) AND (selected_entity_id IS NULL) AND (selected_probability IS NULL) AND (merge_id IS NULL)) OR ((outcome = 'CONFIRM_NEW_ENTITY'::text) AND (selected_entity_id IS NULL) AND (selected_probability IS NOT NULL) AND (merge_id IS NULL)) OR ((outcome = 'MERGE_EXISTING_ENTITY'::text) AND (selected_entity_id IS NOT NULL) AND (selected_probability IS NOT NULL) AND (merge_id IS NOT NULL)))),
    CONSTRAINT identity_resolution_outcomes_outcome_check CHECK ((outcome = ANY (ARRAY['REMAIN_UNRESOLVED'::text, 'CONFIRM_NEW_ENTITY'::text, 'MERGE_EXISTING_ENTITY'::text]))),
    CONSTRAINT identity_resolution_outcomes_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT identity_resolution_outcomes_reason_check CHECK (((octet_length(reason) >= 1) AND (octet_length(reason) <= 256) AND (reason = btrim(reason)))),
    CONSTRAINT identity_resolution_outcomes_resolution_id_check CHECK ((NOT (uuid_extract_version(resolution_id) IS DISTINCT FROM 7))),
    CONSTRAINT identity_resolution_outcomes_selected_probability_check CHECK (((selected_probability IS NULL) OR ((selected_probability <> ALL (ARRAY['NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision])) AND (selected_probability >= (0.0)::double precision) AND (selected_probability <= (1.0)::double precision))))
);

ALTER TABLE ONLY engram.identity_resolution_outcomes FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.identity_resolution_outcomes OWNER TO engram_owner;

--
-- Name: mcap_catalogs; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.mcap_catalogs (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    evidence_kind engram.evidence_kind NOT NULL,
    file_bytes numeric(20,0) NOT NULL,
    content_sha256 bytea NOT NULL,
    catalog_sha256 bytea NOT NULL,
    locator_kind text NOT NULL,
    local_root_id text,
    relative_path text,
    endpoint_origin text,
    bucket text,
    object_key text,
    selector_profile text NOT NULL,
    schema_count numeric(20,0) NOT NULL,
    channel_count numeric(20,0) NOT NULL,
    message_count numeric(20,0) NOT NULL,
    metadata_count numeric(20,0) NOT NULL,
    indexed_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT mcap_catalogs_bucket_check CHECK (((bucket IS NULL) OR (btrim(bucket) <> ''::text))),
    CONSTRAINT mcap_catalogs_catalog_sha256_check CHECK ((octet_length(catalog_sha256) = 32)),
    CONSTRAINT mcap_catalogs_channel_count_check CHECK (((channel_count >= (0)::numeric) AND (channel_count <= '18446744073709551615'::numeric))),
    CONSTRAINT mcap_catalogs_check CHECK ((((locator_kind = 'LOCAL'::text) AND (local_root_id IS NOT NULL) AND (relative_path IS NOT NULL) AND (endpoint_origin IS NULL) AND (bucket IS NULL) AND (object_key IS NULL)) OR ((locator_kind = 'S3_COMPATIBLE'::text) AND (local_root_id IS NULL) AND (relative_path IS NULL) AND (endpoint_origin IS NOT NULL) AND (bucket IS NOT NULL) AND (object_key IS NOT NULL)))),
    CONSTRAINT mcap_catalogs_content_sha256_check CHECK ((octet_length(content_sha256) = 32)),
    CONSTRAINT mcap_catalogs_endpoint_origin_check CHECK (((endpoint_origin IS NULL) OR (btrim(endpoint_origin) <> ''::text))),
    CONSTRAINT mcap_catalogs_evidence_kind_check CHECK ((evidence_kind = 'MCAP'::engram.evidence_kind)),
    CONSTRAINT mcap_catalogs_file_bytes_check CHECK (((file_bytes >= (0)::numeric) AND (file_bytes <= '18446744073709551615'::numeric))),
    CONSTRAINT mcap_catalogs_local_root_id_check CHECK (((local_root_id IS NULL) OR (btrim(local_root_id) <> ''::text))),
    CONSTRAINT mcap_catalogs_locator_kind_check CHECK ((locator_kind = ANY (ARRAY['LOCAL'::text, 'S3_COMPATIBLE'::text]))),
    CONSTRAINT mcap_catalogs_message_count_check CHECK (((message_count >= (0)::numeric) AND (message_count <= '18446744073709551615'::numeric))),
    CONSTRAINT mcap_catalogs_metadata_count_check CHECK (((metadata_count >= (0)::numeric) AND (metadata_count <= '18446744073709551615'::numeric))),
    CONSTRAINT mcap_catalogs_object_key_check CHECK (((object_key IS NULL) OR (btrim(object_key) <> ''::text))),
    CONSTRAINT mcap_catalogs_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT mcap_catalogs_relative_path_check CHECK (((relative_path IS NULL) OR (btrim(relative_path) <> ''::text))),
    CONSTRAINT mcap_catalogs_schema_count_check CHECK (((schema_count >= (0)::numeric) AND (schema_count <= '18446744073709551615'::numeric))),
    CONSTRAINT mcap_catalogs_selector_profile_check CHECK ((selector_profile = 'mcap-log-time-channel-order-half-open-v0'::text))
);

ALTER TABLE ONLY engram.mcap_catalogs FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.mcap_catalogs OWNER TO engram_owner;

--
-- Name: mcap_channels; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.mcap_channels (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    channel_id integer NOT NULL,
    record_ordinal numeric(20,0) NOT NULL,
    schema_id integer,
    topic text NOT NULL,
    message_encoding text NOT NULL,
    sensor_metadata jsonb DEFAULT '{}'::jsonb NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT mcap_channels_channel_id_check CHECK (((channel_id >= 0) AND (channel_id <= 65535))),
    CONSTRAINT mcap_channels_message_encoding_check CHECK ((btrim(message_encoding) <> ''::text)),
    CONSTRAINT mcap_channels_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT mcap_channels_record_ordinal_check CHECK (((record_ordinal >= (0)::numeric) AND (record_ordinal <= '18446744073709551615'::numeric))),
    CONSTRAINT mcap_channels_schema_id_check CHECK (((schema_id IS NULL) OR ((schema_id >= 1) AND (schema_id <= 65535)))),
    CONSTRAINT mcap_channels_sensor_metadata_check CHECK ((jsonb_typeof(sensor_metadata) = 'object'::text)),
    CONSTRAINT mcap_channels_topic_check CHECK ((btrim(topic) <> ''::text))
);

ALTER TABLE ONLY engram.mcap_channels FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.mcap_channels OWNER TO engram_owner;

--
-- Name: mcap_messages; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.mcap_messages (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    message_ordinal numeric(20,0) NOT NULL,
    record_ordinal numeric(20,0) NOT NULL,
    channel_message_ordinal numeric(20,0) NOT NULL,
    channel_id integer NOT NULL,
    sequence bigint NOT NULL,
    log_time_ns numeric(20,0) NOT NULL,
    publish_time_ns numeric(20,0) NOT NULL,
    data_bytes numeric(20,0) NOT NULL,
    data_byte_sha256 bytea NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT mcap_messages_channel_message_ordinal_check CHECK (((channel_message_ordinal >= (0)::numeric) AND (channel_message_ordinal <= '18446744073709551615'::numeric))),
    CONSTRAINT mcap_messages_data_byte_sha256_check CHECK ((octet_length(data_byte_sha256) = 32)),
    CONSTRAINT mcap_messages_data_bytes_check CHECK (((data_bytes >= (0)::numeric) AND (data_bytes <= '18446744073709551615'::numeric))),
    CONSTRAINT mcap_messages_log_time_ns_check CHECK (((log_time_ns >= (0)::numeric) AND (log_time_ns <= '18446744073709551615'::numeric))),
    CONSTRAINT mcap_messages_message_ordinal_check CHECK (((message_ordinal >= (0)::numeric) AND (message_ordinal <= '18446744073709551615'::numeric))),
    CONSTRAINT mcap_messages_publish_time_ns_check CHECK (((publish_time_ns >= (0)::numeric) AND (publish_time_ns <= '18446744073709551615'::numeric))),
    CONSTRAINT mcap_messages_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT mcap_messages_record_ordinal_check CHECK (((record_ordinal >= (0)::numeric) AND (record_ordinal <= '18446744073709551615'::numeric))),
    CONSTRAINT mcap_messages_sequence_check CHECK (((sequence >= 0) AND (sequence <= '4294967295'::bigint)))
);

ALTER TABLE ONLY engram.mcap_messages FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.mcap_messages OWNER TO engram_owner;

--
-- Name: mcap_metadata_records; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.mcap_metadata_records (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    record_ordinal numeric(20,0) NOT NULL,
    name text NOT NULL,
    fields jsonb NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT mcap_metadata_records_fields_check CHECK ((jsonb_typeof(fields) = 'object'::text)),
    CONSTRAINT mcap_metadata_records_name_check CHECK ((btrim(name) <> ''::text)),
    CONSTRAINT mcap_metadata_records_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT mcap_metadata_records_record_ordinal_check CHECK (((record_ordinal >= (0)::numeric) AND (record_ordinal <= '18446744073709551615'::numeric)))
);

ALTER TABLE ONLY engram.mcap_metadata_records FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.mcap_metadata_records OWNER TO engram_owner;

--
-- Name: mcap_schemas; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.mcap_schemas (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    schema_id integer NOT NULL,
    record_ordinal numeric(20,0) NOT NULL,
    name text NOT NULL,
    encoding text NOT NULL,
    data_bytes numeric(20,0) NOT NULL,
    data_byte_sha256 bytea NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT mcap_schemas_data_byte_sha256_check CHECK ((octet_length(data_byte_sha256) = 32)),
    CONSTRAINT mcap_schemas_data_bytes_check CHECK (((data_bytes >= (0)::numeric) AND (data_bytes <= '18446744073709551615'::numeric))),
    CONSTRAINT mcap_schemas_encoding_check CHECK ((btrim(encoding) <> ''::text)),
    CONSTRAINT mcap_schemas_name_check CHECK ((btrim(name) <> ''::text)),
    CONSTRAINT mcap_schemas_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT mcap_schemas_record_ordinal_check CHECK (((record_ordinal >= (0)::numeric) AND (record_ordinal <= '18446744073709551615'::numeric))),
    CONSTRAINT mcap_schemas_schema_id_check CHECK (((schema_id >= 1) AND (schema_id <= 65535)))
);

ALTER TABLE ONLY engram.mcap_schemas FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.mcap_schemas OWNER TO engram_owner;

--
-- Name: memory_correction_audit; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.memory_correction_audit (
    correction_event_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    target_claim_id uuid NOT NULL,
    new_claim_id uuid NOT NULL,
    corrects_edge_id uuid NOT NULL,
    evidence_edge_id uuid,
    actor_id uuid NOT NULL,
    authority_id uuid,
    authority_epoch numeric(20,0),
    event_content_sha256 bytea NOT NULL,
    trace_id bytea,
    accepted_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    purpose_scope text[] NOT NULL,
    audit_contract_version smallint DEFAULT 1 NOT NULL,
    image_root_claim_id uuid,
    controller_grant_id uuid,
    CONSTRAINT memory_correction_audit_actor_id_check CHECK ((NOT (uuid_extract_version(actor_id) IS DISTINCT FROM 7))),
    CONSTRAINT memory_correction_audit_authority_epoch_check CHECK (((authority_epoch >= (0)::numeric) AND (authority_epoch <= '18446744073709551615'::numeric))),
    CONSTRAINT memory_correction_audit_authority_id_check CHECK (((authority_id IS NULL) OR (NOT (uuid_extract_version(authority_id) IS DISTINCT FROM 7)))),
    CONSTRAINT memory_correction_audit_check CHECK ((target_claim_id <> new_claim_id)),
    CONSTRAINT memory_correction_audit_check1 CHECK (((evidence_edge_id IS NULL) OR (evidence_edge_id <> corrects_edge_id))),
    CONSTRAINT memory_correction_audit_controller_check CHECK (((controller_grant_id IS NULL) OR (NOT (uuid_extract_version(controller_grant_id) IS DISTINCT FROM 7)))),
    CONSTRAINT memory_correction_audit_correction_event_id_check CHECK ((NOT (uuid_extract_version(correction_event_id) IS DISTINCT FROM 7))),
    CONSTRAINT memory_correction_audit_corrects_edge_id_check CHECK ((NOT (uuid_extract_version(corrects_edge_id) IS DISTINCT FROM 7))),
    CONSTRAINT memory_correction_audit_event_content_sha256_check CHECK ((octet_length(event_content_sha256) = 32)),
    CONSTRAINT memory_correction_audit_evidence_edge_id_check CHECK (((evidence_edge_id IS NULL) OR (NOT (uuid_extract_version(evidence_edge_id) IS DISTINCT FROM 7)))),
    CONSTRAINT memory_correction_audit_image_root_check CHECK (((image_root_claim_id IS NULL) OR (NOT (uuid_extract_version(image_root_claim_id) IS DISTINCT FROM 7)))),
    CONSTRAINT memory_correction_audit_new_claim_id_check CHECK ((NOT (uuid_extract_version(new_claim_id) IS DISTINCT FROM 7))),
    CONSTRAINT memory_correction_audit_profile_check CHECK ((((audit_contract_version = 1) AND (authority_id IS NOT NULL) AND (authority_epoch IS NOT NULL) AND (image_root_claim_id IS NULL) AND (controller_grant_id IS NULL)) OR ((audit_contract_version = 2) AND (authority_id IS NULL) AND (authority_epoch IS NULL) AND (image_root_claim_id IS NOT NULL) AND (controller_grant_id IS NOT NULL) AND (evidence_edge_id IS NOT NULL)))),
    CONSTRAINT memory_correction_audit_purpose_scope_check CHECK (engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256)),
    CONSTRAINT memory_correction_audit_target_claim_id_check CHECK ((NOT (uuid_extract_version(target_claim_id) IS DISTINCT FROM 7))),
    CONSTRAINT memory_correction_audit_trace_id_check CHECK (((trace_id IS NULL) OR (octet_length(trace_id) = 16)))
);

ALTER TABLE ONLY engram.memory_correction_audit FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.memory_correction_audit OWNER TO engram_owner;

--
-- Name: procedure_assessment_access_receipts; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.procedure_assessment_access_receipts (
    assessment_id uuid NOT NULL,
    execution_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    receipt jsonb NOT NULL,
    receipt_hash bytea NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT procedure_assessment_access_receipts_assessment_id_check CHECK ((NOT (uuid_extract_version(assessment_id) IS DISTINCT FROM 7))),
    CONSTRAINT procedure_assessment_access_receipts_execution_id_check CHECK ((NOT (uuid_extract_version(execution_id) IS DISTINCT FROM 7))),
    CONSTRAINT procedure_assessment_access_receipts_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT procedure_assessment_access_receipts_receipt_check CHECK ((jsonb_typeof(receipt) = 'object'::text)),
    CONSTRAINT procedure_assessment_access_receipts_receipt_hash_check CHECK ((octet_length(receipt_hash) = 32))
);

ALTER TABLE ONLY engram.procedure_assessment_access_receipts FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.procedure_assessment_access_receipts OWNER TO engram_owner;

--
-- Name: procedure_demonstrations; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.procedure_demonstrations (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    procedure_id uuid NOT NULL,
    procedure_version text NOT NULL,
    evidence_segment_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT procedure_demonstrations_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.procedure_demonstrations FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.procedure_demonstrations OWNER TO engram_owner;

--
-- Name: procedure_run_assessments; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.procedure_run_assessments (
    assessment_id uuid NOT NULL,
    execution_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    revision bigint NOT NULL,
    request_hash bytea NOT NULL,
    previous_projection_hash bytea NOT NULL,
    projection_hash bytea NOT NULL,
    refinement jsonb NOT NULL,
    resulting_projection jsonb NOT NULL,
    assessed_by uuid NOT NULL,
    projector_id text NOT NULL,
    projector_version text NOT NULL,
    recorded_at timestamp with time zone NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT procedure_run_assessments_assessment_id_check CHECK ((NOT (uuid_extract_version(assessment_id) IS DISTINCT FROM 7))),
    CONSTRAINT procedure_run_assessments_execution_id_check CHECK ((NOT (uuid_extract_version(execution_id) IS DISTINCT FROM 7))),
    CONSTRAINT procedure_run_assessments_previous_projection_hash_check CHECK ((octet_length(previous_projection_hash) = 32)),
    CONSTRAINT procedure_run_assessments_projection_hash_check CHECK ((octet_length(projection_hash) = 32)),
    CONSTRAINT procedure_run_assessments_projector_id_check CHECK ((btrim(projector_id) <> ''::text)),
    CONSTRAINT procedure_run_assessments_projector_version_check CHECK ((btrim(projector_version) <> ''::text)),
    CONSTRAINT procedure_run_assessments_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT procedure_run_assessments_refinement_check CHECK ((jsonb_typeof(refinement) = 'object'::text)),
    CONSTRAINT procedure_run_assessments_request_hash_check CHECK ((octet_length(request_hash) = 32)),
    CONSTRAINT procedure_run_assessments_resulting_projection_check CHECK ((jsonb_typeof(resulting_projection) = 'object'::text)),
    CONSTRAINT procedure_run_assessments_revision_check CHECK (((revision >= 1) AND (revision <= '9007199254740991'::bigint)))
);

ALTER TABLE ONLY engram.procedure_run_assessments FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.procedure_run_assessments OWNER TO engram_owner;

--
-- Name: procedure_run_cancel_requests; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.procedure_run_cancel_requests (
    cancel_request_id uuid NOT NULL,
    execution_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    requested_by uuid NOT NULL,
    reason text NOT NULL,
    requested_at timestamp with time zone NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT procedure_run_cancel_requests_cancel_request_id_check CHECK ((NOT (uuid_extract_version(cancel_request_id) IS DISTINCT FROM 7))),
    CONSTRAINT procedure_run_cancel_requests_execution_id_check CHECK ((NOT (uuid_extract_version(execution_id) IS DISTINCT FROM 7))),
    CONSTRAINT procedure_run_cancel_requests_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT procedure_run_cancel_requests_reason_check CHECK (((octet_length(reason) >= 1) AND (octet_length(reason) <= 256))),
    CONSTRAINT procedure_run_cancel_requests_reason_check1 CHECK ((btrim(reason) = reason))
);

ALTER TABLE ONLY engram.procedure_run_cancel_requests FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.procedure_run_cancel_requests OWNER TO engram_owner;

--
-- Name: procedure_run_receipts; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.procedure_run_receipts (
    execution_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    action_outcome_id uuid NOT NULL,
    status engram.action_outcome_status NOT NULL,
    simulation_receipt jsonb NOT NULL,
    response_receipt jsonb NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT procedure_run_receipts_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT procedure_run_receipts_response_receipt_check CHECK ((jsonb_typeof(response_receipt) = 'object'::text)),
    CONSTRAINT procedure_run_receipts_simulation_receipt_check CHECK ((jsonb_typeof(simulation_receipt) = 'object'::text))
);

ALTER TABLE ONLY engram.procedure_run_receipts FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.procedure_run_receipts OWNER TO engram_owner;

--
-- Name: procedure_run_reservations; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.procedure_run_reservations (
    execution_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    action_proposal_id uuid NOT NULL,
    decision_id uuid NOT NULL,
    idempotency_key text NOT NULL,
    semantic_request_hash bytea NOT NULL,
    decision_input_snapshot_hash text CONSTRAINT procedure_run_reservations_decision_input_snapshot_has_not_null NOT NULL,
    procedure_id text NOT NULL,
    procedure_version text NOT NULL,
    source_procedure_hash text NOT NULL,
    target_binding_hash text NOT NULL,
    robot_id text NOT NULL,
    robot_manifest_version text NOT NULL,
    adapter_id text NOT NULL,
    adapter_version text NOT NULL,
    committed_at timestamp with time zone NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT procedure_run_reservations_adapter_id_check CHECK ((btrim(adapter_id) <> ''::text)),
    CONSTRAINT procedure_run_reservations_adapter_version_check CHECK ((btrim(adapter_version) <> ''::text)),
    CONSTRAINT procedure_run_reservations_decision_input_snapshot_hash_check CHECK ((btrim(decision_input_snapshot_hash) <> ''::text)),
    CONSTRAINT procedure_run_reservations_execution_id_check CHECK ((NOT (uuid_extract_version(execution_id) IS DISTINCT FROM 7))),
    CONSTRAINT procedure_run_reservations_idempotency_key_check CHECK (((octet_length(idempotency_key) >= 1) AND (octet_length(idempotency_key) <= 128))),
    CONSTRAINT procedure_run_reservations_idempotency_key_check1 CHECK ((btrim(idempotency_key) = idempotency_key)),
    CONSTRAINT procedure_run_reservations_procedure_id_check CHECK ((btrim(procedure_id) <> ''::text)),
    CONSTRAINT procedure_run_reservations_procedure_version_check CHECK ((btrim(procedure_version) <> ''::text)),
    CONSTRAINT procedure_run_reservations_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT procedure_run_reservations_robot_id_check CHECK ((robot_id = ANY (ARRAY['robot_a'::text, 'robot_b'::text]))),
    CONSTRAINT procedure_run_reservations_robot_manifest_version_check CHECK ((btrim(robot_manifest_version) <> ''::text)),
    CONSTRAINT procedure_run_reservations_semantic_request_hash_check CHECK ((octet_length(semantic_request_hash) = 32)),
    CONSTRAINT procedure_run_reservations_source_procedure_hash_check CHECK ((source_procedure_hash ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT procedure_run_reservations_target_binding_hash_check CHECK ((target_binding_hash ~ '^[0-9a-f]{64}$'::text))
);

ALTER TABLE ONLY engram.procedure_run_reservations FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.procedure_run_reservations OWNER TO engram_owner;

--
-- Name: procedure_source_outcomes; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.procedure_source_outcomes (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    procedure_id uuid NOT NULL,
    procedure_version text NOT NULL,
    action_outcome_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT procedure_source_outcomes_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.procedure_source_outcomes FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.procedure_source_outcomes OWNER TO engram_owner;

--
-- Name: procedures; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.procedures (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    procedure_id uuid NOT NULL,
    version text NOT NULL,
    goal text NOT NULL,
    parameters jsonb DEFAULT '[]'::jsonb NOT NULL,
    preconditions jsonb DEFAULT '[]'::jsonb NOT NULL,
    desired_effects jsonb DEFAULT '[]'::jsonb NOT NULL,
    constraints jsonb DEFAULT '[]'::jsonb NOT NULL,
    skill_slots jsonb DEFAULT '[]'::jsonb NOT NULL,
    checkpoints jsonb DEFAULT '[]'::jsonb NOT NULL,
    failure_recovery jsonb DEFAULT '[]'::jsonb NOT NULL,
    embodiment_requirements jsonb DEFAULT '[]'::jsonb NOT NULL,
    success_statistics jsonb DEFAULT '{}'::jsonb NOT NULL,
    validity_conditions jsonb DEFAULT '[]'::jsonb NOT NULL,
    source_event_id uuid NOT NULL,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT procedures_checkpoints_check CHECK ((jsonb_typeof(checkpoints) = 'array'::text)),
    CONSTRAINT procedures_constraints_check CHECK ((jsonb_typeof(constraints) = 'array'::text)),
    CONSTRAINT procedures_desired_effects_check CHECK ((jsonb_typeof(desired_effects) = 'array'::text)),
    CONSTRAINT procedures_embodiment_requirements_check CHECK ((jsonb_typeof(embodiment_requirements) = 'array'::text)),
    CONSTRAINT procedures_failure_recovery_check CHECK ((jsonb_typeof(failure_recovery) = 'array'::text)),
    CONSTRAINT procedures_goal_check CHECK ((btrim(goal) <> ''::text)),
    CONSTRAINT procedures_parameters_check CHECK ((jsonb_typeof(parameters) = 'array'::text)),
    CONSTRAINT procedures_preconditions_check CHECK ((jsonb_typeof(preconditions) = 'array'::text)),
    CONSTRAINT procedures_procedure_id_check CHECK ((NOT (uuid_extract_version(procedure_id) IS DISTINCT FROM 7))),
    CONSTRAINT procedures_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT procedures_skill_slots_check CHECK ((jsonb_typeof(skill_slots) = 'array'::text)),
    CONSTRAINT procedures_success_statistics_check CHECK ((jsonb_typeof(success_statistics) = 'object'::text)),
    CONSTRAINT procedures_validity_conditions_check CHECK ((jsonb_typeof(validity_conditions) = 'array'::text)),
    CONSTRAINT procedures_version_check CHECK ((btrim(version) <> ''::text))
);

ALTER TABLE ONLY engram.procedures FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.procedures OWNER TO engram_owner;

--
-- Name: robot_manifest_activations; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.robot_manifest_activations (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    activation_generation numeric(20,0) NOT NULL,
    manifest_version text NOT NULL,
    activated_by_actor_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    activated_at timestamp with time zone NOT NULL,
    authority text DEFAULT 'local-development-only'::text NOT NULL,
    CONSTRAINT robot_manifest_activations_activation_generation_check CHECK (((activation_generation >= (1)::numeric) AND (activation_generation <= '18446744073709551615'::numeric))),
    CONSTRAINT robot_manifest_activations_authority_check CHECK ((authority = 'local-development-only'::text)),
    CONSTRAINT robot_manifest_activations_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT robot_manifest_activations_robot_id_check CHECK ((NOT (uuid_extract_version(robot_id) IS DISTINCT FROM 7)))
);

ALTER TABLE ONLY engram.robot_manifest_activations FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.robot_manifest_activations OWNER TO engram_owner;

--
-- Name: robot_manifest_active; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.robot_manifest_active (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    active_manifest_version text NOT NULL,
    activation_generation numeric(20,0) NOT NULL,
    activated_by_actor_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    activated_at timestamp with time zone NOT NULL,
    authority text DEFAULT 'local-development-only'::text NOT NULL,
    CONSTRAINT robot_manifest_active_activation_generation_check CHECK (((activation_generation >= (1)::numeric) AND (activation_generation <= '18446744073709551615'::numeric))),
    CONSTRAINT robot_manifest_active_authority_check CHECK ((authority = 'local-development-only'::text)),
    CONSTRAINT robot_manifest_active_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT robot_manifest_active_robot_id_check CHECK ((NOT (uuid_extract_version(robot_id) IS DISTINCT FROM 7))),
    CONSTRAINT robot_manifest_active_single_purpose_scope_check CHECK (((cardinality(purpose_scope) = 1) AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256) AND (array_ndims(purpose_scope) = 1) AND (array_lower(purpose_scope, 1) = 1) AND (array_upper(purpose_scope, 1) = 1) AND (purpose_scope[1] IS NOT NULL)))
);

ALTER TABLE ONLY engram.robot_manifest_active FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.robot_manifest_active OWNER TO engram_owner;

--
-- Name: robot_manifest_versions; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.robot_manifest_versions (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    manifest_version text NOT NULL,
    manifest_wire bytea NOT NULL,
    manifest_storage_sha256 bytea NOT NULL,
    declared_content_hash bytea NOT NULL,
    issued_at timestamp with time zone NOT NULL,
    registered_by_actor_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    registered_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    integrity_verified boolean DEFAULT false NOT NULL,
    authority text DEFAULT 'local-development-only'::text NOT NULL,
    CONSTRAINT robot_manifest_versions_authority_check CHECK ((authority = 'local-development-only'::text)),
    CONSTRAINT robot_manifest_versions_declared_content_hash_check CHECK ((octet_length(declared_content_hash) = 32)),
    CONSTRAINT robot_manifest_versions_integrity_verified_check CHECK ((integrity_verified = false)),
    CONSTRAINT robot_manifest_versions_manifest_storage_sha256_check CHECK ((octet_length(manifest_storage_sha256) = 32)),
    CONSTRAINT robot_manifest_versions_manifest_version_check CHECK (((octet_length(manifest_version) >= 1) AND (octet_length(manifest_version) <= 256) AND (manifest_version = btrim(manifest_version)) AND (manifest_version !~ '[^\x20-\x7e]'::text))),
    CONSTRAINT robot_manifest_versions_manifest_wire_check CHECK (((octet_length(manifest_wire) >= 1) AND (octet_length(manifest_wire) <= 4194304))),
    CONSTRAINT robot_manifest_versions_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT robot_manifest_versions_robot_id_check CHECK ((NOT (uuid_extract_version(robot_id) IS DISTINCT FROM 7)))
);

ALTER TABLE ONLY engram.robot_manifest_versions FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.robot_manifest_versions OWNER TO engram_owner;

--
-- Name: site_event_local_policy; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.site_event_local_policy (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    policy_snapshot_sha256 bytea NOT NULL,
    policy_epoch numeric(20,0) NOT NULL,
    exact_policy bytea NOT NULL,
    admission_scope text DEFAULT 'local-development-only'::text NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT site_event_local_policy_admission_scope_check CHECK ((admission_scope = 'local-development-only'::text)),
    CONSTRAINT site_event_local_policy_exact_policy_check CHECK (((octet_length(exact_policy) >= 1) AND (octet_length(exact_policy) <= 1048576))),
    CONSTRAINT site_event_local_policy_policy_epoch_check CHECK (((policy_epoch >= (1)::numeric) AND (policy_epoch <= '18446744073709551615'::numeric))),
    CONSTRAINT site_event_local_policy_policy_snapshot_sha256_check CHECK ((octet_length(policy_snapshot_sha256) = 32)),
    CONSTRAINT site_event_local_policy_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
);

ALTER TABLE ONLY engram.site_event_local_policy FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.site_event_local_policy OWNER TO engram_owner;

--
-- Name: sites; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.sites (
    site_id uuid DEFAULT uuidv7() NOT NULL,
    tenant_id uuid NOT NULL,
    display_name text NOT NULL,
    purpose_scope text[] DEFAULT ARRAY['*'::text] NOT NULL,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    retired_at timestamp with time zone,
    CONSTRAINT sites_check CHECK (((retired_at IS NULL) OR (retired_at >= created_at))),
    CONSTRAINT sites_display_name_check CHECK ((btrim(display_name) <> ''::text)),
    CONSTRAINT sites_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT sites_site_id_check CHECK ((NOT (uuid_extract_version(site_id) IS DISTINCT FROM 7)))
);

ALTER TABLE ONLY engram.sites FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.sites OWNER TO engram_owner;

--
-- Name: swarm_command_outbox; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.swarm_command_outbox (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    mission_id uuid NOT NULL,
    execution_id uuid NOT NULL,
    state text NOT NULL,
    CONSTRAINT swarm_command_outbox_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT swarm_command_outbox_state_check CHECK ((state = ANY (ARRAY['PENDING'::text, 'DISPATCHED'::text, 'ACKNOWLEDGED'::text, 'UNKNOWN'::text])))
);

ALTER TABLE ONLY engram.swarm_command_outbox FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.swarm_command_outbox OWNER TO engram_owner;

--
-- Name: swarm_execution_policies; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.swarm_execution_policies (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    mission_id uuid NOT NULL,
    policy_epoch numeric(20,0) NOT NULL,
    bundle_sha256 bytea NOT NULL,
    event_id uuid NOT NULL,
    CONSTRAINT swarm_execution_policies_bundle_sha256_check CHECK ((octet_length(bundle_sha256) = 32)),
    CONSTRAINT swarm_execution_policies_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT swarm_execution_policies_policy_epoch_check CHECK (((policy_epoch >= (1)::numeric) AND (policy_epoch <= '18446744073709551615'::numeric)))
);

ALTER TABLE ONLY engram.swarm_execution_policies FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.swarm_execution_policies OWNER TO engram_owner;

--
-- Name: swarm_execution_profiles; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.swarm_execution_profiles (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    mission_id uuid NOT NULL,
    profile_sha256 bytea NOT NULL,
    event_id uuid NOT NULL,
    CONSTRAINT swarm_execution_profiles_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT swarm_execution_profiles_profile_sha256_check CHECK ((octet_length(profile_sha256) = 32))
);

ALTER TABLE ONLY engram.swarm_execution_profiles FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.swarm_execution_profiles OWNER TO engram_owner;

--
-- Name: swarm_execution_reports; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.swarm_execution_reports (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    mission_id uuid NOT NULL,
    execution_id uuid NOT NULL,
    report_cursor numeric(20,0) NOT NULL,
    event_id uuid NOT NULL,
    CONSTRAINT swarm_execution_reports_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT swarm_execution_reports_report_cursor_check CHECK (((report_cursor >= (1)::numeric) AND (report_cursor <= '18446744073709551615'::numeric)))
);

ALTER TABLE ONLY engram.swarm_execution_reports FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.swarm_execution_reports OWNER TO engram_owner;

--
-- Name: swarm_execution_requests; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.swarm_execution_requests (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    mission_id uuid NOT NULL,
    proposal_id uuid NOT NULL,
    decision_id uuid NOT NULL,
    execution_id uuid,
    task_name text NOT NULL,
    robot_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    event_id uuid NOT NULL,
    CONSTRAINT swarm_execution_requests_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT swarm_execution_requests_execution_id_check CHECK (((execution_id IS NULL) OR (NOT (uuid_extract_version(execution_id) IS DISTINCT FROM 7))))
);

ALTER TABLE ONLY engram.swarm_execution_requests FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.swarm_execution_requests OWNER TO engram_owner;

--
-- Name: swarm_execution_verifications; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.swarm_execution_verifications (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    mission_id uuid NOT NULL,
    execution_id uuid NOT NULL,
    verification_id uuid NOT NULL,
    outcome_id uuid NOT NULL,
    event_id uuid NOT NULL,
    CONSTRAINT swarm_execution_verifications_check CHECK ((purpose_scope = ARRAY[purpose]))
);

ALTER TABLE ONLY engram.swarm_execution_verifications FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.swarm_execution_verifications OWNER TO engram_owner;

--
-- Name: swarm_mission_history; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.swarm_mission_history (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    mission_id uuid NOT NULL,
    mission_sequence numeric(20,0) NOT NULL,
    event_id uuid NOT NULL,
    CONSTRAINT swarm_mission_history_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT swarm_mission_history_mission_sequence_check CHECK (((mission_sequence >= (1)::numeric) AND (mission_sequence <= '18446744073709551615'::numeric)))
);

ALTER TABLE ONLY engram.swarm_mission_history FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.swarm_mission_history OWNER TO engram_owner;

--
-- Name: swarm_missions; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.swarm_missions (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    mission_id uuid NOT NULL,
    run_id uuid NOT NULL,
    definition_wire bytea NOT NULL,
    operator_actor_id uuid NOT NULL,
    supervisor_actor_id uuid NOT NULL,
    coordinator_generation numeric(20,0) NOT NULL,
    mission_sequence numeric(20,0) NOT NULL,
    created_event_id uuid NOT NULL,
    last_event_id uuid NOT NULL,
    evidence_class text NOT NULL,
    CONSTRAINT swarm_missions_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT swarm_missions_coordinator_generation_check CHECK (((coordinator_generation >= (1)::numeric) AND (coordinator_generation <= '18446744073709551615'::numeric))),
    CONSTRAINT swarm_missions_definition_wire_check CHECK (((octet_length(definition_wire) >= 1) AND (octet_length(definition_wire) <= 1048576))),
    CONSTRAINT swarm_missions_evidence_class_check CHECK ((evidence_class = 'SIMULATED'::text)),
    CONSTRAINT swarm_missions_mission_id_check CHECK ((NOT (uuid_extract_version(mission_id) IS DISTINCT FROM 7))),
    CONSTRAINT swarm_missions_mission_sequence_check CHECK (((mission_sequence >= (1)::numeric) AND (mission_sequence <= '18446744073709551615'::numeric))),
    CONSTRAINT swarm_missions_run_id_check CHECK ((NOT (uuid_extract_version(run_id) IS DISTINCT FROM 7)))
);

ALTER TABLE ONLY engram.swarm_missions FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.swarm_missions OWNER TO engram_owner;

--
-- Name: swarm_observations; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.swarm_observations (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    mission_id uuid NOT NULL,
    observation_id uuid NOT NULL,
    execution_id uuid,
    robot_id uuid NOT NULL,
    tick numeric(20,0) NOT NULL,
    event_id uuid NOT NULL,
    evidence_segment_id uuid NOT NULL,
    CONSTRAINT swarm_observations_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT swarm_observations_tick_check CHECK (((tick >= (0)::numeric) AND (tick <= '18446744073709551615'::numeric)))
);

ALTER TABLE ONLY engram.swarm_observations FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.swarm_observations OWNER TO engram_owner;

--
-- Name: swarm_operations; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.swarm_operations (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    mission_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    coordinator_generation numeric(20,0) NOT NULL,
    idempotency_key text NOT NULL,
    request_sha256 bytea NOT NULL,
    receipt_wire bytea NOT NULL,
    event_id uuid NOT NULL,
    CONSTRAINT swarm_operations_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT swarm_operations_coordinator_generation_check CHECK (((coordinator_generation >= (1)::numeric) AND (coordinator_generation <= '18446744073709551615'::numeric))),
    CONSTRAINT swarm_operations_idempotency_key_check CHECK (((length(idempotency_key) >= 1) AND (length(idempotency_key) <= 128))),
    CONSTRAINT swarm_operations_receipt_wire_check CHECK (((octet_length(receipt_wire) >= 1) AND (octet_length(receipt_wire) <= 1048576))),
    CONSTRAINT swarm_operations_request_sha256_check CHECK ((octet_length(request_sha256) = 32))
);

ALTER TABLE ONLY engram.swarm_operations FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.swarm_operations OWNER TO engram_owner;

--
-- Name: swarm_resources; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.swarm_resources (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    mission_id uuid NOT NULL,
    resource_name text NOT NULL,
    fence numeric(20,0) NOT NULL,
    task_name text,
    last_event_id uuid NOT NULL,
    CONSTRAINT swarm_resource_owner_fence_check CHECK (((task_name IS NULL) OR (fence > (0)::numeric))),
    CONSTRAINT swarm_resources_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT swarm_resources_fence_check CHECK (((fence >= (0)::numeric) AND (fence <= '18446744073709551615'::numeric))),
    CONSTRAINT swarm_resources_resource_name_check CHECK (((length(resource_name) >= 1) AND (length(resource_name) <= 133)))
);

ALTER TABLE ONLY engram.swarm_resources FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.swarm_resources OWNER TO engram_owner;

--
-- Name: swarm_robots; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.swarm_robots (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    mission_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    revision numeric(20,0) NOT NULL,
    last_event_id uuid NOT NULL,
    CONSTRAINT swarm_robots_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT swarm_robots_revision_check CHECK (((revision >= (1)::numeric) AND (revision <= '18446744073709551615'::numeric)))
);

ALTER TABLE ONLY engram.swarm_robots FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.swarm_robots OWNER TO engram_owner;

--
-- Name: swarm_tasks; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.swarm_tasks (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    mission_id uuid NOT NULL,
    task_name text NOT NULL,
    revision numeric(20,0) NOT NULL,
    assignment_fence numeric(20,0) NOT NULL,
    robot_id uuid,
    state text NOT NULL,
    last_event_id uuid NOT NULL,
    CONSTRAINT swarm_tasks_assignment_fence_check CHECK (((assignment_fence >= (0)::numeric) AND (assignment_fence <= '18446744073709551615'::numeric))),
    CONSTRAINT swarm_tasks_check CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT swarm_tasks_responsibility_check CHECK ((((state = 'READY'::text) AND (robot_id IS NULL) AND (assignment_fence = (0)::numeric)) OR ((state = ANY (ARRAY['RESERVED'::text, 'RUNNING'::text, 'OUTCOME_UNKNOWN'::text])) AND (robot_id IS NOT NULL) AND (assignment_fence > (0)::numeric)) OR ((state = 'VERIFIED'::text) AND (robot_id IS NULL) AND (assignment_fence > (0)::numeric)))),
    CONSTRAINT swarm_tasks_revision_check CHECK (((revision >= (1)::numeric) AND (revision <= '18446744073709551615'::numeric))),
    CONSTRAINT swarm_tasks_state_check CHECK ((state = ANY (ARRAY['READY'::text, 'RESERVED'::text, 'RUNNING'::text, 'OUTCOME_UNKNOWN'::text, 'VERIFIED'::text]))),
    CONSTRAINT swarm_tasks_task_name_check CHECK (((length(task_name) >= 1) AND (length(task_name) <= 128)))
);

ALTER TABLE ONLY engram.swarm_tasks FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.swarm_tasks OWNER TO engram_owner;

--
-- Name: sync_control_audit_events; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.sync_control_audit_events (
    audit_event_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    control_request_id uuid NOT NULL,
    requested_by uuid NOT NULL,
    trace_id bytea NOT NULL,
    lane text NOT NULL,
    command_type text NOT NULL,
    reason text NOT NULL,
    requested_at timestamp with time zone NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    authorization_profile text NOT NULL,
    authorization_result text NOT NULL,
    canonical_request_hash bytea GENERATED ALWAYS AS (engram.sync_control_request_hash(control_request_id, tenant_id, site_id, robot_id, robot_boot_id, requested_by, trace_id, lane, command_type, reason, requested_at, expires_at, authorization_profile, audit_event_id, purpose)) STORED,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT sync_control_audit_events_audit_event_id_check CHECK ((NOT (uuid_extract_version(audit_event_id) IS DISTINCT FROM 7))),
    CONSTRAINT sync_control_audit_events_authorization_profile_check CHECK ((authorization_profile = 'engram.local-sync-control-capability/v1'::text)),
    CONSTRAINT sync_control_audit_events_authorization_result_check CHECK ((authorization_result = 'AUTHORIZED'::text)),
    CONSTRAINT sync_control_audit_events_check CHECK ((expires_at > requested_at)),
    CONSTRAINT sync_control_audit_events_check1 CHECK ((expires_at <= (requested_at + '00:10:00'::interval))),
    CONSTRAINT sync_control_audit_events_check2 CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT sync_control_audit_events_command_type_check CHECK ((command_type = 'PAUSE_EVIDENCE_UPLOAD'::text)),
    CONSTRAINT sync_control_audit_events_control_request_id_check CHECK ((NOT (uuid_extract_version(control_request_id) IS DISTINCT FROM 7))),
    CONSTRAINT sync_control_audit_events_expires_at_check CHECK ((expires_at = date_trunc('milliseconds'::text, expires_at))),
    CONSTRAINT sync_control_audit_events_lane_check CHECK ((lane = 'EVIDENCE'::text)),
    CONSTRAINT sync_control_audit_events_purpose_check CHECK (((octet_length(purpose) >= 1) AND (octet_length(purpose) <= 256) AND (purpose = btrim(purpose)) AND (purpose <> '*'::text) AND (purpose !~ '[^\x20-\x7e]'::text))),
    CONSTRAINT sync_control_audit_events_purpose_scope_check CHECK ((cardinality(purpose_scope) = 1)),
    CONSTRAINT sync_control_audit_events_purpose_scope_check1 CHECK ((purpose_scope[1] <> '*'::text)),
    CONSTRAINT sync_control_audit_events_reason_check CHECK (((octet_length(reason) >= 1) AND (octet_length(reason) <= 256) AND (reason = btrim(reason)) AND (reason !~ '[^\x20-\x7e]'::text))),
    CONSTRAINT sync_control_audit_events_requested_at_check CHECK ((requested_at = date_trunc('milliseconds'::text, requested_at))),
    CONSTRAINT sync_control_audit_events_robot_boot_id_check CHECK ((NOT (uuid_extract_version(robot_boot_id) IS DISTINCT FROM 7))),
    CONSTRAINT sync_control_audit_events_trace_id_check CHECK (((octet_length(trace_id) = 16) AND (trace_id <> decode('00000000000000000000000000000000'::text, 'hex'::text))))
);

ALTER TABLE ONLY engram.sync_control_audit_events FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.sync_control_audit_events OWNER TO engram_owner;

--
-- Name: sync_control_outcomes; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.sync_control_outcomes (
    outcome_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    control_request_id uuid NOT NULL,
    trace_id bytea NOT NULL,
    status text NOT NULL,
    observed_at timestamp with time zone NOT NULL,
    session_id uuid,
    session_epoch numeric(20,0),
    directive_id uuid,
    directive_revision numeric(20,0),
    ack_message_id uuid,
    ack_operation_digest bytea,
    reason_code text,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT sync_control_outcomes_ack_message_id_check CHECK (((ack_message_id IS NULL) OR (NOT (uuid_extract_version(ack_message_id) IS DISTINCT FROM 7)))),
    CONSTRAINT sync_control_outcomes_ack_operation_digest_check CHECK (((ack_operation_digest IS NULL) OR (octet_length(ack_operation_digest) = 32))),
    CONSTRAINT sync_control_outcomes_check CHECK ((((status = 'DISPATCHED'::text) AND (session_id IS NOT NULL) AND (session_epoch IS NOT NULL) AND (directive_id IS NOT NULL) AND (directive_revision IS NOT NULL) AND (ack_message_id IS NULL) AND (ack_operation_digest IS NULL) AND (reason_code IS NULL)) OR ((status = ANY (ARRAY['APPLIED'::text, 'SUPERSEDED'::text])) AND (session_id IS NOT NULL) AND (session_epoch IS NOT NULL) AND (directive_id IS NOT NULL) AND (directive_revision IS NOT NULL) AND (ack_message_id IS NOT NULL) AND (ack_operation_digest IS NOT NULL) AND (reason_code IS NULL)) OR ((status = ANY (ARRAY['REJECTED'::text, 'CONFLICT'::text])) AND (session_id IS NOT NULL) AND (session_epoch IS NOT NULL) AND (directive_id IS NOT NULL) AND (directive_revision IS NOT NULL) AND (ack_message_id IS NOT NULL) AND (ack_operation_digest IS NOT NULL) AND (reason_code IS NOT NULL)) OR ((status = 'EXPIRED'::text) AND (((session_id IS NULL) AND (session_epoch IS NULL) AND (directive_id IS NULL) AND (directive_revision IS NULL) AND (ack_message_id IS NULL) AND (ack_operation_digest IS NULL)) OR ((session_id IS NOT NULL) AND (session_epoch IS NOT NULL) AND (directive_id IS NOT NULL) AND (directive_revision IS NOT NULL) AND (ack_message_id IS NOT NULL) AND (ack_operation_digest IS NOT NULL))) AND (reason_code IS NULL)) OR ((status = 'UNSUPPORTED'::text) AND (session_id IS NOT NULL) AND (session_epoch IS NOT NULL) AND (directive_id IS NULL) AND (directive_revision IS NULL) AND (ack_message_id IS NULL) AND (ack_operation_digest IS NULL) AND (reason_code IS NOT NULL)))),
    CONSTRAINT sync_control_outcomes_check1 CHECK ((((session_id IS NULL) = (session_epoch IS NULL)) AND ((directive_id IS NULL) = (directive_revision IS NULL)) AND ((ack_message_id IS NULL) = (ack_operation_digest IS NULL)))),
    CONSTRAINT sync_control_outcomes_check2 CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT sync_control_outcomes_directive_id_check CHECK (((directive_id IS NULL) OR (NOT (uuid_extract_version(directive_id) IS DISTINCT FROM 7)))),
    CONSTRAINT sync_control_outcomes_directive_revision_check CHECK (((directive_revision IS NULL) OR ((directive_revision >= (1)::numeric) AND (directive_revision <= '18446744073709551615'::numeric)))),
    CONSTRAINT sync_control_outcomes_observed_at_check CHECK ((observed_at = date_trunc('milliseconds'::text, observed_at))),
    CONSTRAINT sync_control_outcomes_outcome_id_check CHECK ((NOT (uuid_extract_version(outcome_id) IS DISTINCT FROM 7))),
    CONSTRAINT sync_control_outcomes_purpose_check CHECK (((octet_length(purpose) >= 1) AND (octet_length(purpose) <= 256) AND (purpose = btrim(purpose)) AND (purpose <> '*'::text) AND (purpose !~ '[^\x20-\x7e]'::text))),
    CONSTRAINT sync_control_outcomes_purpose_scope_check CHECK ((cardinality(purpose_scope) = 1)),
    CONSTRAINT sync_control_outcomes_purpose_scope_check1 CHECK ((purpose_scope[1] <> '*'::text)),
    CONSTRAINT sync_control_outcomes_reason_code_check CHECK (((reason_code IS NULL) OR ((octet_length(reason_code) >= 1) AND (octet_length(reason_code) <= 128) AND (reason_code = btrim(reason_code)) AND (reason_code !~ '[^A-Z0-9_]'::text)))),
    CONSTRAINT sync_control_outcomes_session_epoch_check CHECK (((session_epoch IS NULL) OR ((session_epoch >= (1)::numeric) AND (session_epoch <= '18446744073709551615'::numeric)))),
    CONSTRAINT sync_control_outcomes_session_id_check CHECK (((session_id IS NULL) OR (NOT (uuid_extract_version(session_id) IS DISTINCT FROM 7)))),
    CONSTRAINT sync_control_outcomes_status_check CHECK ((status = ANY (ARRAY['DISPATCHED'::text, 'APPLIED'::text, 'REJECTED'::text, 'SUPERSEDED'::text, 'EXPIRED'::text, 'UNSUPPORTED'::text, 'CONFLICT'::text]))),
    CONSTRAINT sync_control_outcomes_trace_id_check CHECK (((octet_length(trace_id) = 16) AND (trace_id <> decode('00000000000000000000000000000000'::text, 'hex'::text))))
);

ALTER TABLE ONLY engram.sync_control_outcomes FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.sync_control_outcomes OWNER TO engram_owner;

--
-- Name: sync_control_requests; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.sync_control_requests (
    control_request_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    requested_by uuid NOT NULL,
    trace_id bytea NOT NULL,
    lane text NOT NULL,
    command_type text NOT NULL,
    reason text NOT NULL,
    requested_at timestamp with time zone NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    authorization_profile text NOT NULL,
    audit_event_id uuid NOT NULL,
    canonical_request_hash bytea GENERATED ALWAYS AS (engram.sync_control_request_hash(control_request_id, tenant_id, site_id, robot_id, robot_boot_id, requested_by, trace_id, lane, command_type, reason, requested_at, expires_at, authorization_profile, audit_event_id, purpose)) STORED,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT sync_control_requests_authorization_profile_check CHECK ((authorization_profile = 'engram.local-sync-control-capability/v1'::text)),
    CONSTRAINT sync_control_requests_check CHECK ((expires_at > requested_at)),
    CONSTRAINT sync_control_requests_check1 CHECK ((expires_at <= (requested_at + '00:10:00'::interval))),
    CONSTRAINT sync_control_requests_check2 CHECK ((purpose_scope = ARRAY[purpose])),
    CONSTRAINT sync_control_requests_command_type_check CHECK ((command_type = 'PAUSE_EVIDENCE_UPLOAD'::text)),
    CONSTRAINT sync_control_requests_control_request_id_check CHECK ((NOT (uuid_extract_version(control_request_id) IS DISTINCT FROM 7))),
    CONSTRAINT sync_control_requests_expires_at_check CHECK ((expires_at = date_trunc('milliseconds'::text, expires_at))),
    CONSTRAINT sync_control_requests_lane_check CHECK ((lane = 'EVIDENCE'::text)),
    CONSTRAINT sync_control_requests_purpose_check CHECK (((octet_length(purpose) >= 1) AND (octet_length(purpose) <= 256) AND (purpose = btrim(purpose)) AND (purpose <> '*'::text) AND (purpose !~ '[^\x20-\x7e]'::text))),
    CONSTRAINT sync_control_requests_purpose_scope_check CHECK ((cardinality(purpose_scope) = 1)),
    CONSTRAINT sync_control_requests_purpose_scope_check1 CHECK ((purpose_scope[1] <> '*'::text)),
    CONSTRAINT sync_control_requests_reason_check CHECK (((octet_length(reason) >= 1) AND (octet_length(reason) <= 256) AND (reason = btrim(reason)) AND (reason !~ '[^\x20-\x7e]'::text))),
    CONSTRAINT sync_control_requests_requested_at_check CHECK ((requested_at = date_trunc('milliseconds'::text, requested_at))),
    CONSTRAINT sync_control_requests_robot_boot_id_check CHECK ((NOT (uuid_extract_version(robot_boot_id) IS DISTINCT FROM 7))),
    CONSTRAINT sync_control_requests_trace_id_check CHECK (((octet_length(trace_id) = 16) AND (trace_id <> decode('00000000000000000000000000000000'::text, 'hex'::text))))
);

ALTER TABLE ONLY engram.sync_control_requests FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.sync_control_requests OWNER TO engram_owner;

--
-- Name: tenants; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.tenants (
    tenant_id uuid DEFAULT uuidv7() NOT NULL,
    status engram.tenant_status DEFAULT 'ACTIVE'::engram.tenant_status NOT NULL,
    display_name text NOT NULL,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT tenants_display_name_check CHECK ((btrim(display_name) <> ''::text)),
    CONSTRAINT tenants_tenant_id_check CHECK ((NOT (uuid_extract_version(tenant_id) IS DISTINCT FROM 7)))
);


ALTER TABLE engram.tenants OWNER TO engram_owner;

--
-- Name: homewalk_runtime_logins; Type: TABLE; Schema: engram_meta; Owner: engram_owner
--

CREATE TABLE engram_meta.homewalk_runtime_logins (
    singleton boolean DEFAULT true NOT NULL,
    provisioning_id uuid NOT NULL,
    request_sha256 bytea NOT NULL,
    app_credential_sha256 bytea NOT NULL,
    consent_credential_sha256 bytea NOT NULL,
    database_oid oid NOT NULL,
    database_name name NOT NULL,
    cluster_identifier text NOT NULL,
    app_login_oid oid NOT NULL,
    app_login name NOT NULL,
    consent_login_oid oid NOT NULL,
    consent_login name NOT NULL,
    app_role_oid oid NOT NULL,
    consent_role_oid oid NOT NULL,
    app_membership_oid oid NOT NULL,
    consent_membership_oid oid NOT NULL,
    grantor_oid oid NOT NULL,
    provisioner_oid oid NOT NULL,
    app_verifier_sha256 bytea NOT NULL,
    consent_verifier_sha256 bytea NOT NULL,
    recorded_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT homewalk_runtime_logins_app_credential_sha256_check CHECK ((octet_length(app_credential_sha256) = 32)),
    CONSTRAINT homewalk_runtime_logins_app_verifier_sha256_check CHECK ((octet_length(app_verifier_sha256) = 32)),
    CONSTRAINT homewalk_runtime_logins_check CHECK ((consent_login_oid <> app_login_oid)),
    CONSTRAINT homewalk_runtime_logins_check1 CHECK ((consent_login <> app_login)),
    CONSTRAINT homewalk_runtime_logins_check2 CHECK ((consent_role_oid <> app_role_oid)),
    CONSTRAINT homewalk_runtime_logins_check3 CHECK ((consent_membership_oid <> app_membership_oid)),
    CONSTRAINT homewalk_runtime_logins_consent_credential_sha256_check CHECK ((octet_length(consent_credential_sha256) = 32)),
    CONSTRAINT homewalk_runtime_logins_consent_verifier_sha256_check CHECK ((octet_length(consent_verifier_sha256) = 32)),
    CONSTRAINT homewalk_runtime_logins_provisioning_id_check CHECK ((NOT (uuid_extract_version(provisioning_id) IS DISTINCT FROM 7))),
    CONSTRAINT homewalk_runtime_logins_request_sha256_check CHECK ((octet_length(request_sha256) = 32)),
    CONSTRAINT homewalk_runtime_logins_singleton_check CHECK (singleton)
);


ALTER TABLE engram_meta.homewalk_runtime_logins OWNER TO engram_owner;

--
-- Name: schema_migrations; Type: TABLE; Schema: engram_meta; Owner: engram_owner
--

CREATE TABLE engram_meta.schema_migrations (
    version integer NOT NULL,
    name text NOT NULL,
    checksum text NOT NULL,
    applied_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    applied_by name DEFAULT SESSION_USER NOT NULL,
    server_version integer DEFAULT (current_setting('server_version_num'::text))::integer NOT NULL,
    CONSTRAINT schema_migrations_checksum_check CHECK ((checksum ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT schema_migrations_name_check CHECK ((name ~ '^[0-9]{4}_[a-z0-9_]+[.]sql$'::text)),
    CONSTRAINT schema_migrations_version_check CHECK ((version > 0))
);


ALTER TABLE engram_meta.schema_migrations OWNER TO engram_owner;

--
-- Name: action_outcome_evidence action_outcome_evidence_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_outcome_evidence
    ADD CONSTRAINT action_outcome_evidence_pkey PRIMARY KEY (tenant_id, site_id, action_outcome_id, evidence_segment_id);


--
-- Name: action_outcomes action_outcomes_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_outcomes
    ADD CONSTRAINT action_outcomes_pkey PRIMARY KEY (action_outcome_id);


--
-- Name: action_outcomes action_outcomes_tenant_id_site_id_action_outcome_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_outcomes
    ADD CONSTRAINT action_outcomes_tenant_id_site_id_action_outcome_id_key UNIQUE (tenant_id, site_id, action_outcome_id);


--
-- Name: action_proposal_beliefs action_proposal_beliefs_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_proposal_beliefs
    ADD CONSTRAINT action_proposal_beliefs_pkey PRIMARY KEY (tenant_id, site_id, action_proposal_id, belief_id);


--
-- Name: action_proposal_claims action_proposal_claims_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_proposal_claims
    ADD CONSTRAINT action_proposal_claims_pkey PRIMARY KEY (tenant_id, site_id, action_proposal_id, claim_id);


--
-- Name: action_proposals action_proposals_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_proposals
    ADD CONSTRAINT action_proposals_pkey PRIMARY KEY (action_proposal_id);


--
-- Name: action_proposals action_proposals_tenant_id_site_id_action_proposal_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_proposals
    ADD CONSTRAINT action_proposals_tenant_id_site_id_action_proposal_id_key UNIQUE (tenant_id, site_id, action_proposal_id);


--
-- Name: actors actors_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.actors
    ADD CONSTRAINT actors_pkey PRIMARY KEY (actor_id);


--
-- Name: actors actors_tenant_id_site_id_actor_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.actors
    ADD CONSTRAINT actors_tenant_id_site_id_actor_id_key UNIQUE (tenant_id, site_id, actor_id);


--
-- Name: audit_events audit_events_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.audit_events
    ADD CONSTRAINT audit_events_pkey PRIMARY KEY (audit_event_id);


--
-- Name: authorization_decisions authorization_decisions_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.authorization_decisions
    ADD CONSTRAINT authorization_decisions_pkey PRIMARY KEY (decision_id);


--
-- Name: authorization_decisions authorization_decisions_tenant_id_site_id_action_proposal_i_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.authorization_decisions
    ADD CONSTRAINT authorization_decisions_tenant_id_site_id_action_proposal_i_key UNIQUE (tenant_id, site_id, action_proposal_id, decision_id);


--
-- Name: authorization_decisions authorization_decisions_tenant_id_site_id_decision_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.authorization_decisions
    ADD CONSTRAINT authorization_decisions_tenant_id_site_id_decision_id_key UNIQUE (tenant_id, site_id, decision_id);


--
-- Name: belief_current_claim_edges belief_current_claim_edges_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_current_claim_edges
    ADD CONSTRAINT belief_current_claim_edges_pkey PRIMARY KEY (tenant_id, site_id, belief_id, edge_id);


--
-- Name: belief_current_claims belief_current_claims_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_current_claims
    ADD CONSTRAINT belief_current_claims_pkey PRIMARY KEY (tenant_id, site_id, belief_id, claim_id, relationship);


--
-- Name: belief_current_unresolved_claims belief_current_unresolved_claims_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_current_unresolved_claims
    ADD CONSTRAINT belief_current_unresolved_claims_pkey PRIMARY KEY (tenant_id, site_id, belief_id, claim_id);


--
-- Name: belief_history_claim_edges belief_history_claim_edges_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_claim_edges
    ADD CONSTRAINT belief_history_claim_edges_pkey PRIMARY KEY (tenant_id, site_id, belief_history_id, edge_id);


--
-- Name: belief_history_claims belief_history_claims_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_claims
    ADD CONSTRAINT belief_history_claims_pkey PRIMARY KEY (tenant_id, site_id, belief_history_id, claim_id, relationship);


--
-- Name: belief_history belief_history_exact_revision_unique; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history
    ADD CONSTRAINT belief_history_exact_revision_unique UNIQUE (tenant_id, site_id, belief_history_id, belief_id, projection_revision);


--
-- Name: belief_history belief_history_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history
    ADD CONSTRAINT belief_history_pkey PRIMARY KEY (belief_history_id);


--
-- Name: belief_history_replay_claim_edges belief_history_replay_claim_edges_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_replay_claim_edges
    ADD CONSTRAINT belief_history_replay_claim_edges_pkey PRIMARY KEY (tenant_id, site_id, belief_history_id, edge_id);


--
-- Name: belief_history_replay_claims belief_history_replay_claims_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_replay_claims
    ADD CONSTRAINT belief_history_replay_claims_pkey PRIMARY KEY (tenant_id, site_id, belief_history_id, claim_id);


--
-- Name: belief_history_replay_validators belief_history_replay_validators_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_replay_validators
    ADD CONSTRAINT belief_history_replay_validators_pkey PRIMARY KEY (tenant_id, site_id, belief_history_id, validator_kind, validation_target_sha256, validation_target_bytes, evaluated_at_seconds, evaluated_at_nanos);


--
-- Name: belief_history belief_history_tenant_id_site_id_belief_history_id_belief_i_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history
    ADD CONSTRAINT belief_history_tenant_id_site_id_belief_history_id_belief_i_key UNIQUE (tenant_id, site_id, belief_history_id, belief_id);


--
-- Name: belief_history belief_history_tenant_id_site_id_belief_history_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history
    ADD CONSTRAINT belief_history_tenant_id_site_id_belief_history_id_key UNIQUE (tenant_id, site_id, belief_history_id);


--
-- Name: belief_history_unresolved_claims belief_history_unresolved_claims_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_unresolved_claims
    ADD CONSTRAINT belief_history_unresolved_claims_pkey PRIMARY KEY (tenant_id, site_id, belief_history_id, claim_id);


--
-- Name: belief_history belief_history_v1_replay_parent_unique; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history
    ADD CONSTRAINT belief_history_v1_replay_parent_unique UNIQUE (tenant_id, site_id, belief_history_id, belief_id, projection_revision, belief_contract_version, purpose_scope);


--
-- Name: belief_history_validator_snapshots belief_history_validator_snapshots_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_validator_snapshots
    ADD CONSTRAINT belief_history_validator_snapshots_pkey PRIMARY KEY (tenant_id, site_id, belief_history_id, validator_kind, validation_target_sha256, validation_target_bytes);


--
-- Name: belief_projection_outbox belief_projection_outbox_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_projection_outbox
    ADD CONSTRAINT belief_projection_outbox_pkey PRIMARY KEY (outbox_sequence);


--
-- Name: belief_projection_outbox belief_projection_outbox_tenant_id_site_id_belief_history_i_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_projection_outbox
    ADD CONSTRAINT belief_projection_outbox_tenant_id_site_id_belief_history_i_key UNIQUE (tenant_id, site_id, belief_history_id);


--
-- Name: beliefs_current beliefs_current_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.beliefs_current
    ADD CONSTRAINT beliefs_current_pkey PRIMARY KEY (belief_id);


--
-- Name: beliefs_current beliefs_current_tenant_id_site_id_belief_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.beliefs_current
    ADD CONSTRAINT beliefs_current_tenant_id_site_id_belief_id_key UNIQUE (tenant_id, site_id, belief_id);


--
-- Name: claim_edges claim_edges_replay_identity_unique; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claim_edges
    ADD CONSTRAINT claim_edges_replay_identity_unique UNIQUE (tenant_id, site_id, edge_id, claim_edge_contract_version, purpose_scope);


--
-- Name: claims claims_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claims
    ADD CONSTRAINT claims_pkey PRIMARY KEY (claim_id);


--
-- Name: claims claims_replay_identity_unique; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claims
    ADD CONSTRAINT claims_replay_identity_unique UNIQUE (tenant_id, site_id, claim_id, claim_contract_version, purpose_scope);


--
-- Name: claims claims_tenant_id_site_id_claim_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claims
    ADD CONSTRAINT claims_tenant_id_site_id_claim_id_key UNIQUE (tenant_id, site_id, claim_id);


--
-- Name: commitments commitments_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.commitments
    ADD CONSTRAINT commitments_pkey PRIMARY KEY (commitment_id);


--
-- Name: commitments commitments_tenant_id_site_id_commitment_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.commitments
    ADD CONSTRAINT commitments_tenant_id_site_id_commitment_id_key UNIQUE (tenant_id, site_id, commitment_id);


--
-- Name: entities entities_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entities
    ADD CONSTRAINT entities_pkey PRIMARY KEY (entity_id);


--
-- Name: entities entities_tenant_id_site_id_entity_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entities
    ADD CONSTRAINT entities_tenant_id_site_id_entity_id_key UNIQUE (tenant_id, site_id, entity_id);


--
-- Name: entity_aliases entity_aliases_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_aliases
    ADD CONSTRAINT entity_aliases_pkey PRIMARY KEY (alias_id);


--
-- Name: entity_aliases entity_aliases_tenant_id_site_id_alias_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_aliases
    ADD CONSTRAINT entity_aliases_tenant_id_site_id_alias_id_key UNIQUE (tenant_id, site_id, alias_id);


--
-- Name: entity_merge_affected_claims entity_merge_affected_claims_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merge_affected_claims
    ADD CONSTRAINT entity_merge_affected_claims_pkey PRIMARY KEY (tenant_id, site_id, merge_id, claim_id);


--
-- Name: entity_merge_evidence_segments entity_merge_evidence_segments_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merge_evidence_segments
    ADD CONSTRAINT entity_merge_evidence_segments_pkey PRIMARY KEY (tenant_id, site_id, merge_id, evidence_segment_id);


--
-- Name: entity_merge_sources entity_merge_sources_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merge_sources
    ADD CONSTRAINT entity_merge_sources_pkey PRIMARY KEY (tenant_id, site_id, merge_id, source_entity_id);


--
-- Name: entity_merges entity_merges_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merges
    ADD CONSTRAINT entity_merges_pkey PRIMARY KEY (merge_id);


--
-- Name: entity_merges entity_merges_resolution_unique; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merges
    ADD CONSTRAINT entity_merges_resolution_unique UNIQUE (tenant_id, site_id, resolution_id);


--
-- Name: entity_merges entity_merges_tenant_id_site_id_merge_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merges
    ADD CONSTRAINT entity_merges_tenant_id_site_id_merge_id_key UNIQUE (tenant_id, site_id, merge_id);


--
-- Name: entity_merges entity_merges_tenant_id_site_id_merge_id_target_entity_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merges
    ADD CONSTRAINT entity_merges_tenant_id_site_id_merge_id_target_entity_id_key UNIQUE (tenant_id, site_id, merge_id, target_entity_id);


--
-- Name: entity_merges entity_merges_tenant_id_site_id_source_hypothesis_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merges
    ADD CONSTRAINT entity_merges_tenant_id_site_id_source_hypothesis_id_key UNIQUE (tenant_id, site_id, source_hypothesis_id);


--
-- Name: entity_split_affected_claims entity_split_affected_claims_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_split_affected_claims
    ADD CONSTRAINT entity_split_affected_claims_pkey PRIMARY KEY (tenant_id, site_id, split_id, claim_id);


--
-- Name: entity_split_evidence_segments entity_split_evidence_segments_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_split_evidence_segments
    ADD CONSTRAINT entity_split_evidence_segments_pkey PRIMARY KEY (tenant_id, site_id, split_id, evidence_segment_id);


--
-- Name: entity_split_targets entity_split_targets_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_split_targets
    ADD CONSTRAINT entity_split_targets_pkey PRIMARY KEY (tenant_id, site_id, split_id, target_entity_id);


--
-- Name: entity_splits entity_splits_one_compensation; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_splits
    ADD CONSTRAINT entity_splits_one_compensation UNIQUE (tenant_id, site_id, compensates_merge_id);


--
-- Name: entity_splits entity_splits_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_splits
    ADD CONSTRAINT entity_splits_pkey PRIMARY KEY (split_id);


--
-- Name: entity_splits entity_splits_tenant_id_site_id_split_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_splits
    ADD CONSTRAINT entity_splits_tenant_id_site_id_split_id_key UNIQUE (tenant_id, site_id, split_id);


--
-- Name: entity_splits entity_splits_tenant_id_site_id_split_id_source_entity_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_splits
    ADD CONSTRAINT entity_splits_tenant_id_site_id_split_id_source_entity_id_key UNIQUE (tenant_id, site_id, split_id, source_entity_id);


--
-- Name: event_admission_records event_admission_records_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_admission_records
    ADD CONSTRAINT event_admission_records_pkey PRIMARY KEY (event_id);


--
-- Name: event_admission_records event_admission_records_tenant_id_site_id_event_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_admission_records
    ADD CONSTRAINT event_admission_records_tenant_id_site_id_event_id_key UNIQUE (tenant_id, site_id, event_id);


--
-- Name: event_causal_parents event_causal_parents_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_causal_parents
    ADD CONSTRAINT event_causal_parents_pkey PRIMARY KEY (tenant_id, site_id, event_id, parent_event_id);


--
-- Name: event_evidence_segments event_evidence_segments_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_evidence_segments
    ADD CONSTRAINT event_evidence_segments_pkey PRIMARY KEY (tenant_id, site_id, event_id, evidence_segment_id);


--
-- Name: event_mcap_evidence_references event_mcap_evidence_references_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_mcap_evidence_references
    ADD CONSTRAINT event_mcap_evidence_references_pkey PRIMARY KEY (tenant_id, site_id, event_id, reference_ordinal);


--
-- Name: event_projection_outbox event_projection_outbox_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_projection_outbox
    ADD CONSTRAINT event_projection_outbox_pkey PRIMARY KEY (outbox_sequence);


--
-- Name: event_projection_outbox event_projection_outbox_tenant_id_site_id_event_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_projection_outbox
    ADD CONSTRAINT event_projection_outbox_tenant_id_site_id_event_id_key UNIQUE (tenant_id, site_id, event_id);


--
-- Name: event_quarantine event_quarantine_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_quarantine
    ADD CONSTRAINT event_quarantine_pkey PRIMARY KEY (quarantine_id);


--
-- Name: event_quarantine event_quarantine_tenant_id_site_id_wire_sha256_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_quarantine
    ADD CONSTRAINT event_quarantine_tenant_id_site_id_wire_sha256_key UNIQUE (tenant_id, site_id, wire_sha256);


--
-- Name: events events_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.events
    ADD CONSTRAINT events_pkey PRIMARY KEY (event_id);


--
-- Name: events events_tenant_id_site_id_event_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.events
    ADD CONSTRAINT events_tenant_id_site_id_event_id_key UNIQUE (tenant_id, site_id, event_id);


--
-- Name: evidence_objects evidence_objects_mcap_identity_unique; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.evidence_objects
    ADD CONSTRAINT evidence_objects_mcap_identity_unique UNIQUE (tenant_id, site_id, evidence_id, kind, byte_size, sha256);


--
-- Name: evidence_objects evidence_objects_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.evidence_objects
    ADD CONSTRAINT evidence_objects_pkey PRIMARY KEY (evidence_id);


--
-- Name: evidence_objects evidence_objects_tenant_id_site_id_evidence_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.evidence_objects
    ADD CONSTRAINT evidence_objects_tenant_id_site_id_evidence_id_key UNIQUE (tenant_id, site_id, evidence_id);


--
-- Name: evidence_segments evidence_segments_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.evidence_segments
    ADD CONSTRAINT evidence_segments_pkey PRIMARY KEY (evidence_segment_id);


--
-- Name: evidence_segments evidence_segments_tenant_id_site_id_evidence_segment_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.evidence_segments
    ADD CONSTRAINT evidence_segments_tenant_id_site_id_evidence_segment_id_key UNIQUE (tenant_id, site_id, evidence_segment_id);


--
-- Name: actors homewalk_actor_type_reference_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.actors
    ADD CONSTRAINT homewalk_actor_type_reference_key UNIQUE (tenant_id, site_id, actor_id, actor_type);


--
-- Name: homewalk_capability_grants homewalk_capability_grants_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_capability_grants
    ADD CONSTRAINT homewalk_capability_grants_pkey PRIMARY KEY (grant_id);


--
-- Name: homewalk_capability_grants homewalk_capability_grants_tenant_id_site_id_grant_id_purpo_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_capability_grants
    ADD CONSTRAINT homewalk_capability_grants_tenant_id_site_id_grant_id_purpo_key UNIQUE (tenant_id, site_id, grant_id, purpose);


--
-- Name: homewalk_capability_grants homewalk_capability_grants_token_sha256_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_capability_grants
    ADD CONSTRAINT homewalk_capability_grants_token_sha256_key UNIQUE (token_sha256);


--
-- Name: homewalk_capability_revocations homewalk_capability_revocations_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_capability_revocations
    ADD CONSTRAINT homewalk_capability_revocations_pkey PRIMARY KEY (grant_id);


--
-- Name: homewalk_consent_deletion_outbox homewalk_consent_deletion_outbox_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_deletion_outbox
    ADD CONSTRAINT homewalk_consent_deletion_outbox_pkey PRIMARY KEY (enrollment_id, deletion_request_id);


--
-- Name: homewalk_consent_enrollments homewalk_consent_enrollments_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_enrollments
    ADD CONSTRAINT homewalk_consent_enrollments_pkey PRIMARY KEY (enrollment_id);


--
-- Name: homewalk_consent_enrollments homewalk_consent_enrollments_tenant_id_site_id_native_sessi_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_enrollments
    ADD CONSTRAINT homewalk_consent_enrollments_tenant_id_site_id_native_sessi_key UNIQUE (tenant_id, site_id, native_session_id);


--
-- Name: homewalk_consent_enrollments homewalk_consent_enrollments_tenant_id_site_id_receiver_act_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_enrollments
    ADD CONSTRAINT homewalk_consent_enrollments_tenant_id_site_id_receiver_act_key UNIQUE (tenant_id, site_id, receiver_actor_id, native_session_id, enrollment_id);


--
-- Name: homewalk_consent_heads homewalk_consent_heads_enrollment_id_request_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_heads
    ADD CONSTRAINT homewalk_consent_heads_enrollment_id_request_id_key UNIQUE (enrollment_id, request_id);


--
-- Name: homewalk_consent_heads homewalk_consent_heads_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_heads
    ADD CONSTRAINT homewalk_consent_heads_pkey PRIMARY KEY (enrollment_id, revision);


--
-- Name: homewalk_consent_manifest_bindings homewalk_consent_manifest_bindings_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_manifest_bindings
    ADD CONSTRAINT homewalk_consent_manifest_bindings_pkey PRIMARY KEY (enrollment_id, imported_revision);


--
-- Name: homewalk_consent_read_requests homewalk_consent_read_requests_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_read_requests
    ADD CONSTRAINT homewalk_consent_read_requests_pkey PRIMARY KEY (ticket_sha256);


--
-- Name: homewalk_consent_sources homewalk_consent_sources_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_sources
    ADD CONSTRAINT homewalk_consent_sources_pkey PRIMARY KEY (enrollment_id, revision, event_id, evidence_id);


--
-- Name: homewalk_external_identities homewalk_external_identities_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_external_identities
    ADD CONSTRAINT homewalk_external_identities_pkey PRIMARY KEY (identity_id);


--
-- Name: homewalk_external_identities homewalk_external_identities_tenant_id_site_id_observed_ent_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_external_identities
    ADD CONSTRAINT homewalk_external_identities_tenant_id_site_id_observed_ent_key UNIQUE (tenant_id, site_id, observed_entity_id);


--
-- Name: homewalk_external_identities homewalk_external_identities_tenant_id_site_id_producer_nam_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_external_identities
    ADD CONSTRAINT homewalk_external_identities_tenant_id_site_id_producer_nam_key UNIQUE (tenant_id, site_id, producer_namespace, purpose, source_session_id, identity_kind, external_identity_id);


--
-- Name: homewalk_external_identities homewalk_external_identities_tenant_id_site_id_purpose_iden_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_external_identities
    ADD CONSTRAINT homewalk_external_identities_tenant_id_site_id_purpose_iden_key UNIQUE (tenant_id, site_id, purpose, identity_id);


--
-- Name: homewalk_capability_grants homewalk_grant_source_reference_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_capability_grants
    ADD CONSTRAINT homewalk_grant_source_reference_key UNIQUE (tenant_id, site_id, grant_id, purpose, profile_sha256, producer_namespace);


--
-- Name: homewalk_identity_evidence homewalk_identity_evidence_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_evidence
    ADD CONSTRAINT homewalk_identity_evidence_pkey PRIMARY KEY (tenant_id, site_id, purpose, source_event_id, reference_ordinal);


--
-- Name: homewalk_identity_evidence homewalk_identity_evidence_tenant_id_site_id_evidence_segme_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_evidence
    ADD CONSTRAINT homewalk_identity_evidence_tenant_id_site_id_evidence_segme_key UNIQUE (tenant_id, site_id, evidence_segment_id);


--
-- Name: homewalk_identity_reviews homewalk_identity_reviews_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_reviews
    ADD CONSTRAINT homewalk_identity_reviews_pkey PRIMARY KEY (mapping_event_id);


--
-- Name: homewalk_identity_reviews homewalk_identity_reviews_tenant_id_site_id_hypothesis_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_reviews
    ADD CONSTRAINT homewalk_identity_reviews_tenant_id_site_id_hypothesis_id_key UNIQUE (tenant_id, site_id, hypothesis_id);


--
-- Name: homewalk_identity_reviews homewalk_identity_reviews_tenant_id_site_id_purpose_identit_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_reviews
    ADD CONSTRAINT homewalk_identity_reviews_tenant_id_site_id_purpose_identit_key UNIQUE (tenant_id, site_id, purpose, identity_id, mapping_event_id);


--
-- Name: homewalk_identity_reviews homewalk_identity_reviews_tenant_id_site_id_review_event_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_reviews
    ADD CONSTRAINT homewalk_identity_reviews_tenant_id_site_id_review_event_id_key UNIQUE (tenant_id, site_id, review_event_id);


--
-- Name: homewalk_image_identities homewalk_image_identities_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_identities
    ADD CONSTRAINT homewalk_image_identities_pkey PRIMARY KEY (tenant_id, site_id, purpose, assertion_event_id);


--
-- Name: homewalk_image_teachings homewalk_image_teachings_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_teachings
    ADD CONSTRAINT homewalk_image_teachings_pkey PRIMARY KEY (tenant_id, site_id, purpose, assertion_event_id);


--
-- Name: homewalk_image_teachings homewalk_image_teachings_tenant_id_site_id_claim_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_teachings
    ADD CONSTRAINT homewalk_image_teachings_tenant_id_site_id_claim_id_key UNIQUE (tenant_id, site_id, claim_id);


--
-- Name: homewalk_import_keys homewalk_import_keys_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_import_keys
    ADD CONSTRAINT homewalk_import_keys_pkey PRIMARY KEY (tenant_id, site_id, producer_namespace, caller_key);


--
-- Name: homewalk_import_receipts homewalk_import_receipts_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_import_receipts
    ADD CONSTRAINT homewalk_import_receipts_pkey PRIMARY KEY (import_id, receipt_revision);


--
-- Name: homewalk_imports homewalk_imports_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_imports
    ADD CONSTRAINT homewalk_imports_pkey PRIMARY KEY (import_id);


--
-- Name: homewalk_imports homewalk_imports_tenant_id_site_id_producer_namespace_purpo_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_imports
    ADD CONSTRAINT homewalk_imports_tenant_id_site_id_producer_namespace_purpo_key UNIQUE (tenant_id, site_id, producer_namespace, purpose, import_id);


--
-- Name: homewalk_imports homewalk_imports_tenant_id_site_id_producer_namespace_sourc_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_imports
    ADD CONSTRAINT homewalk_imports_tenant_id_site_id_producer_namespace_sourc_key UNIQUE (tenant_id, site_id, producer_namespace, source_session_id, imported_revision);


--
-- Name: homewalk_model_bindings homewalk_model_bindings_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_model_bindings
    ADD CONSTRAINT homewalk_model_bindings_pkey PRIMARY KEY (event_id);


--
-- Name: homewalk_model_bindings homewalk_model_bindings_tenant_id_site_id_model_id_proposer_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_model_bindings
    ADD CONSTRAINT homewalk_model_bindings_tenant_id_site_id_model_id_proposer_key UNIQUE (tenant_id, site_id, model_id, proposer_version);


--
-- Name: homewalk_model_registrar_profiles homewalk_model_registrar_prof_tenant_id_site_id_purpose_pro_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_model_registrar_profiles
    ADD CONSTRAINT homewalk_model_registrar_prof_tenant_id_site_id_purpose_pro_key UNIQUE (tenant_id, site_id, purpose, profile_sha256);


--
-- Name: homewalk_model_registrar_profiles homewalk_model_registrar_profiles_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_model_registrar_profiles
    ADD CONSTRAINT homewalk_model_registrar_profiles_pkey PRIMARY KEY (tenant_id, site_id, purpose);


--
-- Name: homewalk_source_admissions homewalk_source_admissions_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_source_admissions
    ADD CONSTRAINT homewalk_source_admissions_pkey PRIMARY KEY (event_id);


--
-- Name: hub_evidence_durability_receipts hub_evidence_durability_recei_tenant_id_site_id_robot_id_r_key1; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_evidence_durability_receipts
    ADD CONSTRAINT hub_evidence_durability_recei_tenant_id_site_id_robot_id_r_key1 UNIQUE (tenant_id, site_id, robot_id, robot_boot_id, evidence_id, object_digest);


--
-- Name: hub_evidence_durability_receipts hub_evidence_durability_recei_tenant_id_site_id_robot_id_ro_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_evidence_durability_receipts
    ADD CONSTRAINT hub_evidence_durability_recei_tenant_id_site_id_robot_id_ro_key UNIQUE (tenant_id, site_id, robot_id, robot_boot_id, ticket_id);


--
-- Name: hub_evidence_durability_receipts hub_evidence_durability_receipts_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_evidence_durability_receipts
    ADD CONSTRAINT hub_evidence_durability_receipts_pkey PRIMARY KEY (tenant_id, site_id, robot_id, robot_boot_id, completion_message_id);


--
-- Name: hub_evidence_durability_receipts hub_evidence_durability_receipts_receipt_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_evidence_durability_receipts
    ADD CONSTRAINT hub_evidence_durability_receipts_receipt_id_key UNIQUE (receipt_id);


--
-- Name: hub_evidence_upload_observations hub_evidence_upload_observati_tenant_id_site_id_robot_id_ro_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_evidence_upload_observations
    ADD CONSTRAINT hub_evidence_upload_observati_tenant_id_site_id_robot_id_ro_key UNIQUE (tenant_id, site_id, robot_id, robot_boot_id, ticket_id, evidence_id, evidence_sha256, uploaded_bytes, object_version);


--
-- Name: hub_evidence_upload_observations hub_evidence_upload_observations_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_evidence_upload_observations
    ADD CONSTRAINT hub_evidence_upload_observations_pkey PRIMARY KEY (tenant_id, site_id, robot_id, robot_boot_id, ticket_id);


--
-- Name: hub_evidence_upload_tickets hub_evidence_upload_tickets_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_evidence_upload_tickets
    ADD CONSTRAINT hub_evidence_upload_tickets_pkey PRIMARY KEY (tenant_id, site_id, robot_id, robot_boot_id, manifest_message_id);


--
-- Name: hub_evidence_upload_tickets hub_evidence_upload_tickets_tenant_id_site_id_robot_id_robo_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_evidence_upload_tickets
    ADD CONSTRAINT hub_evidence_upload_tickets_tenant_id_site_id_robot_id_robo_key UNIQUE (tenant_id, site_id, robot_id, robot_boot_id, ticket_id, evidence_id, evidence_sha256, evidence_byte_size);


--
-- Name: hub_evidence_upload_tickets hub_evidence_upload_tickets_tenant_id_site_id_ticket_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_evidence_upload_tickets
    ADD CONSTRAINT hub_evidence_upload_tickets_tenant_id_site_id_ticket_id_key UNIQUE (tenant_id, site_id, ticket_id);


--
-- Name: hub_sync_checkpoints hub_sync_checkpoints_cursor_receipt_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_checkpoints
    ADD CONSTRAINT hub_sync_checkpoints_cursor_receipt_id_key UNIQUE (cursor_receipt_id);


--
-- Name: hub_sync_checkpoints hub_sync_checkpoints_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_checkpoints
    ADD CONSTRAINT hub_sync_checkpoints_pkey PRIMARY KEY (tenant_id, site_id, robot_id, robot_boot_id, cursor_token);


--
-- Name: hub_sync_event_results hub_sync_event_results_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_event_results
    ADD CONSTRAINT hub_sync_event_results_pkey PRIMARY KEY (tenant_id, site_id, robot_id, robot_boot_id, message_id, input_index);


--
-- Name: hub_sync_event_results hub_sync_event_results_receipt_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_event_results
    ADD CONSTRAINT hub_sync_event_results_receipt_id_key UNIQUE (receipt_id);


--
-- Name: hub_sync_heads hub_sync_heads_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_heads
    ADD CONSTRAINT hub_sync_heads_pkey PRIMARY KEY (tenant_id, site_id, robot_id, robot_boot_id);


--
-- Name: hub_sync_operations hub_sync_operations_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_operations
    ADD CONSTRAINT hub_sync_operations_pkey PRIMARY KEY (tenant_id, site_id, robot_id, robot_boot_id, message_id);


--
-- Name: hub_sync_operations hub_sync_operations_tenant_id_site_id_robot_id_robot_boot_i_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_operations
    ADD CONSTRAINT hub_sync_operations_tenant_id_site_id_robot_id_robot_boot_i_key UNIQUE (tenant_id, site_id, robot_id, robot_boot_id, batch_id);


--
-- Name: hub_sync_runtime_observations hub_sync_runtime_observations_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_runtime_observations
    ADD CONSTRAINT hub_sync_runtime_observations_pkey PRIMARY KEY (tenant_id, site_id, robot_id, robot_boot_id, message_id);


--
-- Name: hub_sync_runtime_observations hub_sync_runtime_observations_tenant_id_site_id_robot_id_r_key1; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_runtime_observations
    ADD CONSTRAINT hub_sync_runtime_observations_tenant_id_site_id_robot_id_r_key1 UNIQUE (tenant_id, site_id, robot_id, robot_boot_id, session_id, session_epoch, producer_revision);


--
-- Name: hub_sync_runtime_observations hub_sync_runtime_observations_tenant_id_site_id_robot_id_ro_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_runtime_observations
    ADD CONSTRAINT hub_sync_runtime_observations_tenant_id_site_id_robot_id_ro_key UNIQUE (tenant_id, site_id, robot_id, robot_boot_id, server_observation_id);


--
-- Name: hub_sync_sessions hub_sync_sessions_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_sessions
    ADD CONSTRAINT hub_sync_sessions_pkey PRIMARY KEY (tenant_id, site_id, robot_id, robot_boot_id, session_epoch);


--
-- Name: hub_sync_sessions hub_sync_sessions_tenant_id_site_id_robot_id_robot_boot_id__key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_sessions
    ADD CONSTRAINT hub_sync_sessions_tenant_id_site_id_robot_id_robot_boot_id__key UNIQUE (tenant_id, site_id, robot_id, robot_boot_id, session_id);


--
-- Name: hub_sync_sessions hub_sync_sessions_tenant_id_site_id_robot_id_robot_boot_id_key1; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_sessions
    ADD CONSTRAINT hub_sync_sessions_tenant_id_site_id_robot_id_robot_boot_id_key1 UNIQUE (tenant_id, site_id, robot_id, robot_boot_id, session_epoch, session_id);


--
-- Name: identity_hypotheses identity_hypotheses_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_hypotheses
    ADD CONSTRAINT identity_hypotheses_pkey PRIMARY KEY (hypothesis_id);


--
-- Name: identity_hypotheses identity_hypotheses_tenant_id_site_id_hypothesis_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_hypotheses
    ADD CONSTRAINT identity_hypotheses_tenant_id_site_id_hypothesis_id_key UNIQUE (tenant_id, site_id, hypothesis_id);


--
-- Name: identity_hypothesis_candidates identity_hypothesis_candidate_tenant_id_site_id_candidate_i_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_hypothesis_candidates
    ADD CONSTRAINT identity_hypothesis_candidate_tenant_id_site_id_candidate_i_key UNIQUE (tenant_id, site_id, candidate_id);


--
-- Name: identity_hypothesis_candidates identity_hypothesis_candidates_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_hypothesis_candidates
    ADD CONSTRAINT identity_hypothesis_candidates_pkey PRIMARY KEY (candidate_id);


--
-- Name: identity_hypothesis_evidence_segments identity_hypothesis_evidence_segments_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_hypothesis_evidence_segments
    ADD CONSTRAINT identity_hypothesis_evidence_segments_pkey PRIMARY KEY (tenant_id, site_id, hypothesis_id, evidence_segment_id);


--
-- Name: identity_resolution_outcomes identity_resolution_outcomes_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_resolution_outcomes
    ADD CONSTRAINT identity_resolution_outcomes_pkey PRIMARY KEY (resolution_id);


--
-- Name: identity_resolution_outcomes identity_resolution_outcomes_tenant_id_site_id_hypothesis_i_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_resolution_outcomes
    ADD CONSTRAINT identity_resolution_outcomes_tenant_id_site_id_hypothesis_i_key UNIQUE (tenant_id, site_id, hypothesis_id);


--
-- Name: identity_resolution_outcomes identity_resolution_outcomes_tenant_id_site_id_merge_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_resolution_outcomes
    ADD CONSTRAINT identity_resolution_outcomes_tenant_id_site_id_merge_id_key UNIQUE (tenant_id, site_id, merge_id);


--
-- Name: identity_resolution_outcomes identity_resolution_outcomes_tenant_id_site_id_resolution_e_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_resolution_outcomes
    ADD CONSTRAINT identity_resolution_outcomes_tenant_id_site_id_resolution_e_key UNIQUE (tenant_id, site_id, resolution_event_id);


--
-- Name: identity_resolution_outcomes identity_resolution_outcomes_tenant_id_site_id_resolution_i_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_resolution_outcomes
    ADD CONSTRAINT identity_resolution_outcomes_tenant_id_site_id_resolution_i_key UNIQUE (tenant_id, site_id, resolution_id);


--
-- Name: mcap_catalogs mcap_catalogs_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.mcap_catalogs
    ADD CONSTRAINT mcap_catalogs_pkey PRIMARY KEY (tenant_id, site_id, evidence_id);


--
-- Name: mcap_channels mcap_channels_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.mcap_channels
    ADD CONSTRAINT mcap_channels_pkey PRIMARY KEY (tenant_id, site_id, evidence_id, channel_id);


--
-- Name: mcap_channels mcap_channels_tenant_id_site_id_evidence_id_record_ordinal_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.mcap_channels
    ADD CONSTRAINT mcap_channels_tenant_id_site_id_evidence_id_record_ordinal_key UNIQUE (tenant_id, site_id, evidence_id, record_ordinal);


--
-- Name: mcap_messages mcap_messages_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.mcap_messages
    ADD CONSTRAINT mcap_messages_pkey PRIMARY KEY (tenant_id, site_id, evidence_id, message_ordinal);


--
-- Name: mcap_messages mcap_messages_tenant_id_site_id_evidence_id_channel_id_chan_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.mcap_messages
    ADD CONSTRAINT mcap_messages_tenant_id_site_id_evidence_id_channel_id_chan_key UNIQUE (tenant_id, site_id, evidence_id, channel_id, channel_message_ordinal);


--
-- Name: mcap_messages mcap_messages_tenant_id_site_id_evidence_id_record_ordinal_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.mcap_messages
    ADD CONSTRAINT mcap_messages_tenant_id_site_id_evidence_id_record_ordinal_key UNIQUE (tenant_id, site_id, evidence_id, record_ordinal);


--
-- Name: mcap_metadata_records mcap_metadata_records_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.mcap_metadata_records
    ADD CONSTRAINT mcap_metadata_records_pkey PRIMARY KEY (tenant_id, site_id, evidence_id, record_ordinal);


--
-- Name: mcap_schemas mcap_schemas_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.mcap_schemas
    ADD CONSTRAINT mcap_schemas_pkey PRIMARY KEY (tenant_id, site_id, evidence_id, schema_id);


--
-- Name: mcap_schemas mcap_schemas_tenant_id_site_id_evidence_id_record_ordinal_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.mcap_schemas
    ADD CONSTRAINT mcap_schemas_tenant_id_site_id_evidence_id_record_ordinal_key UNIQUE (tenant_id, site_id, evidence_id, record_ordinal);


--
-- Name: memory_correction_audit memory_correction_audit_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.memory_correction_audit
    ADD CONSTRAINT memory_correction_audit_pkey PRIMARY KEY (correction_event_id);


--
-- Name: memory_correction_audit memory_correction_audit_tenant_id_site_id_correction_event__key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.memory_correction_audit
    ADD CONSTRAINT memory_correction_audit_tenant_id_site_id_correction_event__key UNIQUE (tenant_id, site_id, correction_event_id);


--
-- Name: memory_correction_audit memory_correction_audit_tenant_id_site_id_corrects_edge_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.memory_correction_audit
    ADD CONSTRAINT memory_correction_audit_tenant_id_site_id_corrects_edge_id_key UNIQUE (tenant_id, site_id, corrects_edge_id);


--
-- Name: memory_correction_audit memory_correction_audit_tenant_id_site_id_new_claim_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.memory_correction_audit
    ADD CONSTRAINT memory_correction_audit_tenant_id_site_id_new_claim_id_key UNIQUE (tenant_id, site_id, new_claim_id);


--
-- Name: procedure_assessment_access_receipts procedure_assessment_access_receipts_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_assessment_access_receipts
    ADD CONSTRAINT procedure_assessment_access_receipts_pkey PRIMARY KEY (assessment_id);


--
-- Name: procedure_demonstrations procedure_demonstrations_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_demonstrations
    ADD CONSTRAINT procedure_demonstrations_pkey PRIMARY KEY (tenant_id, site_id, procedure_id, procedure_version, evidence_segment_id);


--
-- Name: procedure_run_assessments procedure_run_assessments_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_assessments
    ADD CONSTRAINT procedure_run_assessments_pkey PRIMARY KEY (assessment_id);


--
-- Name: procedure_run_assessments procedure_run_assessments_scoped_assessment_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_assessments
    ADD CONSTRAINT procedure_run_assessments_scoped_assessment_key UNIQUE (tenant_id, site_id, execution_id, assessment_id);


--
-- Name: procedure_run_assessments procedure_run_assessments_tenant_id_site_id_execution_id_re_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_assessments
    ADD CONSTRAINT procedure_run_assessments_tenant_id_site_id_execution_id_re_key UNIQUE (tenant_id, site_id, execution_id, revision);


--
-- Name: procedure_run_cancel_requests procedure_run_cancel_requests_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_cancel_requests
    ADD CONSTRAINT procedure_run_cancel_requests_pkey PRIMARY KEY (cancel_request_id);


--
-- Name: procedure_run_cancel_requests procedure_run_cancel_requests_tenant_id_site_id_cancel_requ_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_cancel_requests
    ADD CONSTRAINT procedure_run_cancel_requests_tenant_id_site_id_cancel_requ_key UNIQUE (tenant_id, site_id, cancel_request_id);


--
-- Name: procedure_run_cancel_requests procedure_run_cancel_requests_tenant_id_site_id_execution_i_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_cancel_requests
    ADD CONSTRAINT procedure_run_cancel_requests_tenant_id_site_id_execution_i_key UNIQUE (tenant_id, site_id, execution_id);


--
-- Name: procedure_run_receipts procedure_run_receipts_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_receipts
    ADD CONSTRAINT procedure_run_receipts_pkey PRIMARY KEY (execution_id);


--
-- Name: procedure_run_receipts procedure_run_receipts_tenant_id_site_id_action_outcome_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_receipts
    ADD CONSTRAINT procedure_run_receipts_tenant_id_site_id_action_outcome_id_key UNIQUE (tenant_id, site_id, action_outcome_id);


--
-- Name: procedure_run_receipts procedure_run_receipts_tenant_id_site_id_execution_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_receipts
    ADD CONSTRAINT procedure_run_receipts_tenant_id_site_id_execution_id_key UNIQUE (tenant_id, site_id, execution_id);


--
-- Name: procedure_run_reservations procedure_run_reservations_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_reservations
    ADD CONSTRAINT procedure_run_reservations_pkey PRIMARY KEY (execution_id);


--
-- Name: procedure_run_reservations procedure_run_reservations_tenant_id_site_id_action_proposa_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_reservations
    ADD CONSTRAINT procedure_run_reservations_tenant_id_site_id_action_proposa_key UNIQUE (tenant_id, site_id, action_proposal_id, decision_id);


--
-- Name: procedure_run_reservations procedure_run_reservations_tenant_id_site_id_execution_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_reservations
    ADD CONSTRAINT procedure_run_reservations_tenant_id_site_id_execution_id_key UNIQUE (tenant_id, site_id, execution_id);


--
-- Name: procedure_run_reservations procedure_run_reservations_tenant_id_site_id_idempotency_ke_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_reservations
    ADD CONSTRAINT procedure_run_reservations_tenant_id_site_id_idempotency_ke_key UNIQUE (tenant_id, site_id, idempotency_key);


--
-- Name: procedure_source_outcomes procedure_source_outcomes_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_source_outcomes
    ADD CONSTRAINT procedure_source_outcomes_pkey PRIMARY KEY (tenant_id, site_id, procedure_id, procedure_version, action_outcome_id);


--
-- Name: procedures procedures_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedures
    ADD CONSTRAINT procedures_pkey PRIMARY KEY (tenant_id, site_id, procedure_id, version);


--
-- Name: robot_manifest_activations robot_manifest_activations_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.robot_manifest_activations
    ADD CONSTRAINT robot_manifest_activations_pkey PRIMARY KEY (tenant_id, site_id, robot_id, activation_generation);


--
-- Name: robot_manifest_activations robot_manifest_activations_tenant_id_site_id_robot_id_manif_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.robot_manifest_activations
    ADD CONSTRAINT robot_manifest_activations_tenant_id_site_id_robot_id_manif_key UNIQUE (tenant_id, site_id, robot_id, manifest_version);


--
-- Name: robot_manifest_active robot_manifest_active_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.robot_manifest_active
    ADD CONSTRAINT robot_manifest_active_pkey PRIMARY KEY (tenant_id, site_id, robot_id);


--
-- Name: robot_manifest_versions robot_manifest_versions_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.robot_manifest_versions
    ADD CONSTRAINT robot_manifest_versions_pkey PRIMARY KEY (tenant_id, site_id, robot_id, manifest_version);


--
-- Name: site_event_local_policy site_event_local_policy_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.site_event_local_policy
    ADD CONSTRAINT site_event_local_policy_pkey PRIMARY KEY (tenant_id, site_id);


--
-- Name: site_event_local_policy site_event_local_policy_tenant_id_site_id_policy_snapshot_s_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.site_event_local_policy
    ADD CONSTRAINT site_event_local_policy_tenant_id_site_id_policy_snapshot_s_key UNIQUE (tenant_id, site_id, policy_snapshot_sha256, policy_epoch, admission_scope);


--
-- Name: sites sites_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sites
    ADD CONSTRAINT sites_pkey PRIMARY KEY (site_id);


--
-- Name: sites sites_tenant_id_site_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sites
    ADD CONSTRAINT sites_tenant_id_site_id_key UNIQUE (tenant_id, site_id);


--
-- Name: swarm_command_outbox swarm_command_outbox_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_command_outbox
    ADD CONSTRAINT swarm_command_outbox_pkey PRIMARY KEY (tenant_id, site_id, purpose, mission_id, execution_id);


--
-- Name: swarm_execution_policies swarm_execution_policies_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_policies
    ADD CONSTRAINT swarm_execution_policies_pkey PRIMARY KEY (tenant_id, site_id, purpose, mission_id, policy_epoch);


--
-- Name: swarm_execution_profiles swarm_execution_profiles_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_profiles
    ADD CONSTRAINT swarm_execution_profiles_pkey PRIMARY KEY (tenant_id, site_id, purpose, mission_id);


--
-- Name: swarm_execution_reports swarm_execution_reports_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_reports
    ADD CONSTRAINT swarm_execution_reports_pkey PRIMARY KEY (tenant_id, site_id, purpose, mission_id, execution_id, report_cursor);


--
-- Name: swarm_execution_requests swarm_execution_requests_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_requests
    ADD CONSTRAINT swarm_execution_requests_pkey PRIMARY KEY (tenant_id, site_id, purpose, mission_id, proposal_id);


--
-- Name: swarm_execution_requests swarm_execution_requests_tenant_id_site_id_purpose_mission__key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_requests
    ADD CONSTRAINT swarm_execution_requests_tenant_id_site_id_purpose_mission__key UNIQUE (tenant_id, site_id, purpose, mission_id, execution_id);


--
-- Name: swarm_execution_requests swarm_execution_requests_tenant_id_site_id_purpose_mission_key1; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_requests
    ADD CONSTRAINT swarm_execution_requests_tenant_id_site_id_purpose_mission_key1 UNIQUE (tenant_id, site_id, purpose, mission_id, decision_id);


--
-- Name: swarm_execution_verifications swarm_execution_verifications_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_verifications
    ADD CONSTRAINT swarm_execution_verifications_pkey PRIMARY KEY (tenant_id, site_id, purpose, mission_id, verification_id);


--
-- Name: swarm_mission_history swarm_mission_history_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_mission_history
    ADD CONSTRAINT swarm_mission_history_pkey PRIMARY KEY (tenant_id, site_id, purpose, mission_id, mission_sequence);


--
-- Name: swarm_mission_history swarm_mission_history_tenant_id_site_id_event_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_mission_history
    ADD CONSTRAINT swarm_mission_history_tenant_id_site_id_event_id_key UNIQUE (tenant_id, site_id, event_id);


--
-- Name: swarm_missions swarm_missions_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_missions
    ADD CONSTRAINT swarm_missions_pkey PRIMARY KEY (tenant_id, site_id, purpose, mission_id);


--
-- Name: swarm_missions swarm_missions_tenant_id_site_id_purpose_run_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_missions
    ADD CONSTRAINT swarm_missions_tenant_id_site_id_purpose_run_id_key UNIQUE (tenant_id, site_id, purpose, run_id);


--
-- Name: swarm_observations swarm_observations_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_observations
    ADD CONSTRAINT swarm_observations_pkey PRIMARY KEY (tenant_id, site_id, purpose, mission_id, observation_id);


--
-- Name: swarm_operations swarm_operations_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_operations
    ADD CONSTRAINT swarm_operations_pkey PRIMARY KEY (tenant_id, site_id, purpose, mission_id, actor_id, idempotency_key);


--
-- Name: swarm_resources swarm_resources_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_resources
    ADD CONSTRAINT swarm_resources_pkey PRIMARY KEY (tenant_id, site_id, purpose, mission_id, resource_name);


--
-- Name: swarm_robots swarm_robots_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_robots
    ADD CONSTRAINT swarm_robots_pkey PRIMARY KEY (tenant_id, site_id, purpose, mission_id, robot_id);


--
-- Name: swarm_tasks swarm_tasks_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_tasks
    ADD CONSTRAINT swarm_tasks_pkey PRIMARY KEY (tenant_id, site_id, purpose, mission_id, task_name);


--
-- Name: swarm_tasks swarm_tasks_tenant_id_site_id_purpose_mission_id_robot_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_tasks
    ADD CONSTRAINT swarm_tasks_tenant_id_site_id_purpose_mission_id_robot_id_key UNIQUE (tenant_id, site_id, purpose, mission_id, robot_id);


--
-- Name: sync_control_audit_events sync_control_audit_events_control_request_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_audit_events
    ADD CONSTRAINT sync_control_audit_events_control_request_id_key UNIQUE (control_request_id);


--
-- Name: sync_control_audit_events sync_control_audit_events_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_audit_events
    ADD CONSTRAINT sync_control_audit_events_pkey PRIMARY KEY (audit_event_id);


--
-- Name: sync_control_audit_events sync_control_audit_events_tenant_id_site_id_robot_id_robot__key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_audit_events
    ADD CONSTRAINT sync_control_audit_events_tenant_id_site_id_robot_id_robot__key UNIQUE (tenant_id, site_id, robot_id, robot_boot_id, control_request_id, audit_event_id, trace_id, purpose, canonical_request_hash);


--
-- Name: sync_control_outcomes sync_control_outcomes_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_outcomes
    ADD CONSTRAINT sync_control_outcomes_pkey PRIMARY KEY (outcome_id);


--
-- Name: sync_control_outcomes sync_control_outcomes_tenant_id_site_id_robot_id_robot_boot_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_outcomes
    ADD CONSTRAINT sync_control_outcomes_tenant_id_site_id_robot_id_robot_boot_key UNIQUE (tenant_id, site_id, robot_id, robot_boot_id, control_request_id, outcome_id);


--
-- Name: sync_control_requests sync_control_requests_audit_event_id_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_requests
    ADD CONSTRAINT sync_control_requests_audit_event_id_key UNIQUE (audit_event_id);


--
-- Name: sync_control_requests sync_control_requests_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_requests
    ADD CONSTRAINT sync_control_requests_pkey PRIMARY KEY (control_request_id);


--
-- Name: sync_control_requests sync_control_requests_tenant_id_site_id_robot_id_robot_boot_key; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_requests
    ADD CONSTRAINT sync_control_requests_tenant_id_site_id_robot_id_robot_boot_key UNIQUE (tenant_id, site_id, robot_id, robot_boot_id, control_request_id, trace_id, purpose);


--
-- Name: tenants tenants_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.tenants
    ADD CONSTRAINT tenants_pkey PRIMARY KEY (tenant_id);


--
-- Name: homewalk_runtime_logins homewalk_runtime_logins_pkey; Type: CONSTRAINT; Schema: engram_meta; Owner: engram_owner
--

ALTER TABLE ONLY engram_meta.homewalk_runtime_logins
    ADD CONSTRAINT homewalk_runtime_logins_pkey PRIMARY KEY (singleton);


--
-- Name: homewalk_runtime_logins homewalk_runtime_logins_provisioning_id_key; Type: CONSTRAINT; Schema: engram_meta; Owner: engram_owner
--

ALTER TABLE ONLY engram_meta.homewalk_runtime_logins
    ADD CONSTRAINT homewalk_runtime_logins_provisioning_id_key UNIQUE (provisioning_id);


--
-- Name: schema_migrations schema_migrations_name_key; Type: CONSTRAINT; Schema: engram_meta; Owner: engram_owner
--

ALTER TABLE ONLY engram_meta.schema_migrations
    ADD CONSTRAINT schema_migrations_name_key UNIQUE (name);


--
-- Name: schema_migrations schema_migrations_pkey; Type: CONSTRAINT; Schema: engram_meta; Owner: engram_owner
--

ALTER TABLE ONLY engram_meta.schema_migrations
    ADD CONSTRAINT schema_migrations_pkey PRIMARY KEY (version);


--
-- Name: audit_events_lookup_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX audit_events_lookup_idx ON engram.audit_events USING btree (tenant_id, site_id, occurred_at, audit_event_id);


--
-- Name: authorization_decisions_proposal_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX authorization_decisions_proposal_idx ON engram.authorization_decisions USING btree (tenant_id, site_id, action_proposal_id);


--
-- Name: belief_history_lookup_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX belief_history_lookup_idx ON engram.belief_history USING btree (tenant_id, site_id, belief_id, recorded_at);


--
-- Name: belief_history_replay_claim_edges_revision_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX belief_history_replay_claim_edges_revision_idx ON engram.belief_history_replay_claim_edges USING btree (tenant_id, site_id, belief_id, projection_revision);


--
-- Name: belief_history_replay_claims_revision_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX belief_history_replay_claims_revision_idx ON engram.belief_history_replay_claims USING btree (tenant_id, site_id, belief_id, projection_revision);


--
-- Name: belief_history_replay_validators_revision_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX belief_history_replay_validators_revision_idx ON engram.belief_history_replay_validators USING btree (tenant_id, site_id, belief_id, projection_revision);


--
-- Name: belief_history_v1_revision_unique; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE UNIQUE INDEX belief_history_v1_revision_unique ON engram.belief_history USING btree (tenant_id, site_id, belief_id, projection_revision) WHERE (belief_contract_version = 1);


--
-- Name: belief_history_validator_snapshots_revision_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX belief_history_validator_snapshots_revision_idx ON engram.belief_history_validator_snapshots USING btree (tenant_id, site_id, belief_id, projection_revision);


--
-- Name: belief_projection_outbox_scope_sequence_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX belief_projection_outbox_scope_sequence_idx ON engram.belief_projection_outbox USING btree (tenant_id, site_id, outbox_sequence);


--
-- Name: beliefs_current_lookup_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX beliefs_current_lookup_idx ON engram.beliefs_current USING btree (tenant_id, site_id, subject_entity_id, predicate);


--
-- Name: beliefs_current_v1_exact_key_unique; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE UNIQUE INDEX beliefs_current_v1_exact_key_unique ON engram.beliefs_current USING btree (tenant_id, site_id, stable_belief_key_sha256, stable_belief_key_bytes) WHERE (belief_contract_version = 1);


--
-- Name: claim_edges_v0_tuple_unique; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE UNIQUE INDEX claim_edges_v0_tuple_unique ON engram.claim_edges USING btree (tenant_id, site_id, from_claim_id, to_claim_id, edge_kind) WHERE (claim_edge_contract_version = 0);


--
-- Name: claim_edges_v1_cycle_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX claim_edges_v1_cycle_idx ON engram.claim_edges USING btree (tenant_id, site_id, purpose_scope, engram.claim_edge_cycle_family(edge_kind), from_claim_id, to_claim_id, edge_id) WHERE ((claim_edge_contract_version = 1) AND (to_claim_id IS NOT NULL));


--
-- Name: claim_edges_v1_evidence_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX claim_edges_v1_evidence_idx ON engram.claim_edges USING btree (tenant_id, site_id, target_event_id, target_evidence_reference_ordinal, edge_id) WHERE ((claim_edge_contract_version = 1) AND (target_event_id IS NOT NULL));


--
-- Name: claim_edges_v1_incoming_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX claim_edges_v1_incoming_idx ON engram.claim_edges USING btree (tenant_id, site_id, to_claim_id, edge_id) WHERE ((claim_edge_contract_version = 1) AND (to_claim_id IS NOT NULL));


--
-- Name: claim_edges_v1_outgoing_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX claim_edges_v1_outgoing_idx ON engram.claim_edges USING btree (tenant_id, site_id, from_claim_id, edge_id) WHERE (claim_edge_contract_version = 1);


--
-- Name: claim_edges_v1_scope_edge_id_unique; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE UNIQUE INDEX claim_edges_v1_scope_edge_id_unique ON engram.claim_edges USING btree (tenant_id, site_id, edge_id) WHERE (claim_edge_contract_version = 1);


--
-- Name: claims_subject_predicate_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX claims_subject_predicate_idx ON engram.claims USING btree (tenant_id, site_id, subject_entity_id, predicate, recorded_at);


--
-- Name: claims_v1_subject_predicate_recorded_at_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX claims_v1_subject_predicate_recorded_at_idx ON engram.claims USING btree (tenant_id, site_id, subject_entity_id, predicate, recorded_at, recorded_at_seconds, recorded_at_nanos, claim_id) WHERE (claim_contract_version = 1);


--
-- Name: claims_v1_subject_predicate_valid_time_gist_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX claims_v1_subject_predicate_valid_time_gist_idx ON engram.claims USING gist (tenant_id, site_id, subject_entity_id, predicate, valid_time) WHERE (claim_contract_version = 1);


--
-- Name: claims_valid_time_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX claims_valid_time_idx ON engram.claims USING gist (tenant_id, site_id, valid_time);


--
-- Name: commitments_status_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX commitments_status_idx ON engram.commitments USING btree (tenant_id, site_id, status, deadline);


--
-- Name: entities_type_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX entities_type_idx ON engram.entities USING btree (tenant_id, site_id, entity_type, status);


--
-- Name: entity_aliases_lookup_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX entity_aliases_lookup_idx ON engram.entity_aliases USING btree (tenant_id, site_id, alias_kind, alias_value);


--
-- Name: event_admission_records_observed_time_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX event_admission_records_observed_time_idx ON engram.event_admission_records USING btree (tenant_id, site_id, observed_at_seconds, observed_at_nanos, event_id);


--
-- Name: event_admission_records_recorded_time_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX event_admission_records_recorded_time_idx ON engram.event_admission_records USING btree (tenant_id, site_id, recorded_at_seconds, recorded_at_nanos, event_id);


--
-- Name: event_mcap_evidence_object_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX event_mcap_evidence_object_idx ON engram.event_mcap_evidence_references USING btree (tenant_id, site_id, evidence_id, event_id, reference_ordinal);


--
-- Name: event_projection_outbox_scope_sequence_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX event_projection_outbox_scope_sequence_idx ON engram.event_projection_outbox USING btree (tenant_id, site_id, outbox_sequence);


--
-- Name: events_hub_sync_identity_unique; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE UNIQUE INDEX events_hub_sync_identity_unique ON engram.events USING btree (tenant_id, site_id, robot_id, robot_boot_id, source_sequence, event_id);


--
-- Name: events_observed_at_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX events_observed_at_idx ON engram.events USING btree (tenant_id, site_id, observed_at, event_id);


--
-- Name: events_recorded_at_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX events_recorded_at_idx ON engram.events USING btree (tenant_id, site_id, recorded_at, event_id);


--
-- Name: events_source_sequence_unique; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE UNIQUE INDEX events_source_sequence_unique ON engram.events USING btree (tenant_id, site_id, robot_id, robot_boot_id, source_sequence) WHERE (robot_id IS NOT NULL);


--
-- Name: evidence_created_at_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX evidence_created_at_idx ON engram.evidence_objects USING btree (tenant_id, site_id, created_at, evidence_id);


--
-- Name: evidence_segments_evidence_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX evidence_segments_evidence_idx ON engram.evidence_segments USING btree (tenant_id, site_id, evidence_id);


--
-- Name: evidence_segments_region_2d_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX evidence_segments_region_2d_idx ON engram.evidence_segments USING gist (region_2d);


--
-- Name: evidence_segments_region_3d_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX evidence_segments_region_3d_idx ON engram.evidence_segments USING gist (region_3d);


--
-- Name: homewalk_image_teachings_object; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX homewalk_image_teachings_object ON engram.homewalk_image_teachings USING btree (tenant_id, site_id, purpose, object_entity_id, assertion_event_id);


--
-- Name: hub_evidence_durability_receipts_inspector_scope_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX hub_evidence_durability_receipts_inspector_scope_idx ON engram.hub_evidence_durability_receipts USING btree (tenant_id, site_id, robot_id, robot_boot_id, (purpose_scope[1]));


--
-- Name: hub_evidence_upload_observations_inspector_scope_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX hub_evidence_upload_observations_inspector_scope_idx ON engram.hub_evidence_upload_observations USING btree (tenant_id, site_id, robot_id, robot_boot_id, (purpose_scope[1]));


--
-- Name: hub_evidence_upload_tickets_inspector_scope_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX hub_evidence_upload_tickets_inspector_scope_idx ON engram.hub_evidence_upload_tickets USING btree (tenant_id, site_id, robot_id, robot_boot_id, (purpose_scope[1]));


--
-- Name: hub_sync_event_results_durable_sequence_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX hub_sync_event_results_durable_sequence_idx ON engram.hub_sync_event_results USING btree (tenant_id, site_id, robot_id, robot_boot_id, source_sequence) WHERE (receipt_id IS NOT NULL);


--
-- Name: hub_sync_event_results_error_inspector_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX hub_sync_event_results_error_inspector_idx ON engram.hub_sync_event_results USING btree (tenant_id, site_id, (purpose_scope[1]), robot_id, robot_boot_id, persisted_at DESC, message_id DESC, input_index DESC) INCLUDE (result_status, reason_code) WHERE (result_status = ANY (ARRAY['REJECTED'::text, 'QUARANTINED'::text]));


--
-- Name: hub_sync_event_results_fleet_inspector_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX hub_sync_event_results_fleet_inspector_idx ON engram.hub_sync_event_results USING btree (tenant_id, site_id, robot_id, robot_boot_id, (purpose_scope[1]));


--
-- Name: hub_sync_heads_inspector_scope_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX hub_sync_heads_inspector_scope_idx ON engram.hub_sync_heads USING btree (tenant_id, site_id, (purpose_scope[1]), robot_id, robot_boot_id);


--
-- Name: hub_sync_operations_inspector_scope_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX hub_sync_operations_inspector_scope_idx ON engram.hub_sync_operations USING btree (tenant_id, site_id, robot_id, robot_boot_id, (purpose_scope[1]));


--
-- Name: hub_sync_runtime_observations_inspector_scope_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX hub_sync_runtime_observations_inspector_scope_idx ON engram.hub_sync_runtime_observations USING btree (tenant_id, site_id, robot_id, robot_boot_id, (purpose_scope[1]), session_epoch DESC, producer_revision DESC, server_observation_id DESC);


--
-- Name: hub_sync_runtime_observations_latest_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX hub_sync_runtime_observations_latest_idx ON engram.hub_sync_runtime_observations USING btree (tenant_id, site_id, robot_id, robot_boot_id, session_epoch DESC, producer_revision DESC);


--
-- Name: hub_sync_runtime_observations_one_goodbye_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE UNIQUE INDEX hub_sync_runtime_observations_one_goodbye_idx ON engram.hub_sync_runtime_observations USING btree (tenant_id, site_id, robot_id, robot_boot_id, session_id, session_epoch) WHERE (observation_kind = 'GOODBYE'::text);


--
-- Name: hub_sync_runtime_observations_session_revision_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX hub_sync_runtime_observations_session_revision_idx ON engram.hub_sync_runtime_observations USING btree (tenant_id, site_id, robot_id, robot_boot_id, session_id, session_epoch, producer_revision);


--
-- Name: hub_sync_sessions_inspector_scope_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX hub_sync_sessions_inspector_scope_idx ON engram.hub_sync_sessions USING btree (tenant_id, site_id, robot_id, robot_boot_id, (purpose_scope[1]));


--
-- Name: hub_sync_sessions_scope_opened_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX hub_sync_sessions_scope_opened_idx ON engram.hub_sync_sessions USING btree (tenant_id, site_id, robot_id, robot_boot_id, opened_at DESC);


--
-- Name: identity_hypothesis_candidates_known_entity_unique; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE UNIQUE INDEX identity_hypothesis_candidates_known_entity_unique ON engram.identity_hypothesis_candidates USING btree (tenant_id, site_id, hypothesis_id, candidate_entity_id) WHERE (candidate_entity_id IS NOT NULL);


--
-- Name: identity_hypothesis_candidates_one_new_entity; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE UNIQUE INDEX identity_hypothesis_candidates_one_new_entity ON engram.identity_hypothesis_candidates USING btree (tenant_id, site_id, hypothesis_id) WHERE new_entity;


--
-- Name: mcap_channels_topic_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX mcap_channels_topic_idx ON engram.mcap_channels USING btree (tenant_id, site_id, evidence_id, topic, channel_id);


--
-- Name: mcap_messages_time_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX mcap_messages_time_idx ON engram.mcap_messages USING btree (tenant_id, site_id, evidence_id, channel_id, log_time_ns, message_ordinal);


--
-- Name: memory_correction_audit_image_history; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX memory_correction_audit_image_history ON engram.memory_correction_audit USING btree (tenant_id, site_id, image_root_claim_id, correction_event_id) WHERE (audit_contract_version = 2);


--
-- Name: memory_correction_audit_image_successor; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE UNIQUE INDEX memory_correction_audit_image_successor ON engram.memory_correction_audit USING btree (tenant_id, site_id, target_claim_id) WHERE (audit_contract_version = 2);


--
-- Name: memory_correction_audit_scope_time_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX memory_correction_audit_scope_time_idx ON engram.memory_correction_audit USING btree (tenant_id, site_id, accepted_at, correction_event_id);


--
-- Name: procedure_assessment_access_receipts_execution_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX procedure_assessment_access_receipts_execution_idx ON engram.procedure_assessment_access_receipts USING btree (tenant_id, site_id, execution_id, assessment_id);


--
-- Name: robot_manifest_active_inspector_scope_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX robot_manifest_active_inspector_scope_idx ON engram.robot_manifest_active USING btree (tenant_id, site_id, (purpose_scope[1]), robot_id);


--
-- Name: sync_control_outcomes_ack_message_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE UNIQUE INDEX sync_control_outcomes_ack_message_idx ON engram.sync_control_outcomes USING btree (tenant_id, site_id, robot_id, robot_boot_id, ack_message_id) WHERE (ack_message_id IS NOT NULL);


--
-- Name: sync_control_outcomes_one_dispatch_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE UNIQUE INDEX sync_control_outcomes_one_dispatch_idx ON engram.sync_control_outcomes USING btree (tenant_id, site_id, robot_id, robot_boot_id, control_request_id) WHERE (status = 'DISPATCHED'::text);


--
-- Name: sync_control_outcomes_one_session_dispatch_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE UNIQUE INDEX sync_control_outcomes_one_session_dispatch_idx ON engram.sync_control_outcomes USING btree (tenant_id, site_id, robot_id, robot_boot_id, session_id, session_epoch) WHERE (status = 'DISPATCHED'::text);


--
-- Name: sync_control_outcomes_one_terminal_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE UNIQUE INDEX sync_control_outcomes_one_terminal_idx ON engram.sync_control_outcomes USING btree (tenant_id, site_id, robot_id, robot_boot_id, control_request_id) WHERE (status = ANY (ARRAY['APPLIED'::text, 'REJECTED'::text, 'SUPERSEDED'::text, 'EXPIRED'::text, 'UNSUPPORTED'::text]));


--
-- Name: sync_control_outcomes_ordered_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX sync_control_outcomes_ordered_idx ON engram.sync_control_outcomes USING btree (tenant_id, site_id, robot_id, robot_boot_id, control_request_id, observed_at, outcome_id);


--
-- Name: sync_control_requests_pending_dispatch_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX sync_control_requests_pending_dispatch_idx ON engram.sync_control_requests USING btree (tenant_id, site_id, robot_id, robot_boot_id, expires_at, requested_at, control_request_id);


--
-- Name: homewalk_image_identities check_homewalk_image_identity; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER check_homewalk_image_identity BEFORE INSERT ON engram.homewalk_image_identities FOR EACH ROW EXECUTE FUNCTION engram.check_homewalk_image_identity();


--
-- Name: homewalk_image_teachings check_homewalk_image_teaching; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER check_homewalk_image_teaching BEFORE INSERT ON engram.homewalk_image_teachings FOR EACH ROW EXECUTE FUNCTION engram.check_homewalk_image_teaching();


--
-- Name: homewalk_consent_deletion_outbox current_consent_append; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER current_consent_append BEFORE INSERT ON engram.homewalk_consent_deletion_outbox FOR EACH ROW EXECUTE FUNCTION engram.guard_current_consent_append();


--
-- Name: homewalk_consent_enrollments current_consent_append; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER current_consent_append BEFORE INSERT ON engram.homewalk_consent_enrollments FOR EACH ROW EXECUTE FUNCTION engram.guard_current_consent_append();


--
-- Name: homewalk_consent_heads current_consent_append; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER current_consent_append BEFORE INSERT ON engram.homewalk_consent_heads FOR EACH ROW EXECUTE FUNCTION engram.guard_current_consent_append();


--
-- Name: homewalk_consent_manifest_bindings current_consent_append; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER current_consent_append BEFORE INSERT ON engram.homewalk_consent_manifest_bindings FOR EACH ROW EXECUTE FUNCTION engram.guard_current_consent_append();


--
-- Name: homewalk_consent_sources current_consent_append; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER current_consent_append BEFORE INSERT ON engram.homewalk_consent_sources FOR EACH ROW EXECUTE FUNCTION engram.guard_current_consent_append();


--
-- Name: belief_history enqueue_belief_projection_outbox; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER enqueue_belief_projection_outbox AFTER INSERT ON engram.belief_history FOR EACH ROW EXECUTE FUNCTION engram.enqueue_belief_projection_outbox();


--
-- Name: event_admission_records enqueue_event_projection_outbox; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER enqueue_event_projection_outbox AFTER INSERT ON engram.event_admission_records FOR EACH ROW EXECUTE FUNCTION engram.enqueue_event_projection_outbox();


--
-- Name: claim_edges guard_claim_edge_00_scope_latch; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_claim_edge_00_scope_latch BEFORE INSERT ON engram.claim_edges FOR EACH ROW EXECUTE FUNCTION engram.lock_claim_edge_insertion_scope();


--
-- Name: claim_edges guard_claim_edge_v1_parents; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_claim_edge_v1_parents BEFORE INSERT ON engram.claim_edges FOR EACH ROW EXECUTE FUNCTION engram.guard_claim_edge_v1_parents();


--
-- Name: claims guard_claim_entity_references; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_claim_entity_references BEFORE INSERT ON engram.claims FOR EACH ROW EXECUTE FUNCTION engram.guard_claim_entity_references();


--
-- Name: claims guard_claim_parent_references; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_claim_parent_references BEFORE INSERT ON engram.claims FOR EACH ROW EXECUTE FUNCTION engram.guard_claim_parent_references();


--
-- Name: entity_aliases guard_entity_alias_insert; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_alias_insert BEFORE INSERT ON engram.entity_aliases FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_alias_insert();


--
-- Name: entities guard_entity_insert; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_insert BEFORE INSERT ON engram.entities FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_insert();


--
-- Name: entity_merge_affected_claims guard_entity_merge_claim_append; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_merge_claim_append BEFORE INSERT ON engram.entity_merge_affected_claims FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_merge_member_append();


--
-- Name: entity_merge_affected_claims guard_entity_merge_claim_reference; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_merge_claim_reference BEFORE INSERT ON engram.entity_merge_affected_claims FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();


--
-- Name: entity_merge_evidence_segments guard_entity_merge_evidence_append; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_merge_evidence_append BEFORE INSERT ON engram.entity_merge_evidence_segments FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_merge_member_append();


--
-- Name: entity_merge_evidence_segments guard_entity_merge_evidence_reference; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_merge_evidence_reference BEFORE INSERT ON engram.entity_merge_evidence_segments FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();


--
-- Name: entity_merges guard_entity_merge_header_insert; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_merge_header_insert BEFORE INSERT ON engram.entity_merges FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_header_insert();


--
-- Name: entity_merge_sources guard_entity_merge_source_append; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_merge_source_append BEFORE INSERT ON engram.entity_merge_sources FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_merge_member_append();


--
-- Name: entity_merge_sources guard_entity_merge_source_reference; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_merge_source_reference BEFORE INSERT ON engram.entity_merge_sources FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();


--
-- Name: entities guard_entity_projection_transition; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_projection_transition BEFORE UPDATE OF status, merge_target_entity_id, current_merge_id ON engram.entities FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_projection_transition_v2();


--
-- Name: entity_split_affected_claims guard_entity_split_claim_append; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_split_claim_append BEFORE INSERT ON engram.entity_split_affected_claims FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_split_member_append();


--
-- Name: entity_split_affected_claims guard_entity_split_claim_reference; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_split_claim_reference BEFORE INSERT ON engram.entity_split_affected_claims FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();


--
-- Name: entity_split_evidence_segments guard_entity_split_evidence_append; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_split_evidence_append BEFORE INSERT ON engram.entity_split_evidence_segments FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_split_member_append();


--
-- Name: entity_split_evidence_segments guard_entity_split_evidence_reference; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_split_evidence_reference BEFORE INSERT ON engram.entity_split_evidence_segments FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();


--
-- Name: entity_splits guard_entity_split_header_insert; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_split_header_insert BEFORE INSERT ON engram.entity_splits FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_header_insert();


--
-- Name: entity_split_targets guard_entity_split_target_append; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_split_target_append BEFORE INSERT ON engram.entity_split_targets FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_split_member_append();


--
-- Name: entity_split_targets guard_entity_split_target_reference; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_entity_split_target_reference BEFORE INSERT ON engram.entity_split_targets FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();


--
-- Name: belief_history guard_generic_projection_legacy_history; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER guard_generic_projection_legacy_history AFTER INSERT OR DELETE OR UPDATE ON engram.belief_history DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.guard_generic_projection_legacy_history();


--
-- Name: belief_history_claims guard_generic_projection_legacy_history; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER guard_generic_projection_legacy_history AFTER INSERT OR DELETE OR UPDATE ON engram.belief_history_claims DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.guard_generic_projection_legacy_history();


--
-- Name: belief_current_claim_edges guard_generic_projection_sources; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER guard_generic_projection_sources AFTER INSERT OR DELETE OR UPDATE ON engram.belief_current_claim_edges DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.guard_generic_projection_sources();


--
-- Name: belief_current_claims guard_generic_projection_sources; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER guard_generic_projection_sources AFTER INSERT OR DELETE OR UPDATE ON engram.belief_current_claims DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.guard_generic_projection_sources();


--
-- Name: belief_current_unresolved_claims guard_generic_projection_sources; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER guard_generic_projection_sources AFTER INSERT OR DELETE OR UPDATE ON engram.belief_current_unresolved_claims DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.guard_generic_projection_sources();


--
-- Name: belief_history guard_generic_projection_sources; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER guard_generic_projection_sources AFTER INSERT OR DELETE OR UPDATE ON engram.belief_history DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.guard_generic_projection_sources();


--
-- Name: belief_history_claim_edges guard_generic_projection_sources; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER guard_generic_projection_sources AFTER INSERT OR DELETE OR UPDATE ON engram.belief_history_claim_edges DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.guard_generic_projection_sources();


--
-- Name: belief_history_claims guard_generic_projection_sources; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER guard_generic_projection_sources AFTER INSERT OR DELETE OR UPDATE ON engram.belief_history_claims DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.guard_generic_projection_sources();


--
-- Name: belief_history_replay_claim_edges guard_generic_projection_sources; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER guard_generic_projection_sources AFTER INSERT OR DELETE OR UPDATE ON engram.belief_history_replay_claim_edges DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.guard_generic_projection_sources();


--
-- Name: belief_history_replay_claims guard_generic_projection_sources; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER guard_generic_projection_sources AFTER INSERT OR DELETE OR UPDATE ON engram.belief_history_replay_claims DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.guard_generic_projection_sources();


--
-- Name: belief_history_unresolved_claims guard_generic_projection_sources; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER guard_generic_projection_sources AFTER INSERT OR DELETE OR UPDATE ON engram.belief_history_unresolved_claims DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.guard_generic_projection_sources();


--
-- Name: beliefs_current guard_generic_projection_sources; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER guard_generic_projection_sources AFTER INSERT OR DELETE OR UPDATE ON engram.beliefs_current DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.guard_generic_projection_sources();


--
-- Name: homewalk_capability_revocations guard_homewalk_capability_revocation_00_latch; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_homewalk_capability_revocation_00_latch BEFORE INSERT ON engram.homewalk_capability_revocations FOR EACH ROW EXECUTE FUNCTION engram.lock_homewalk_capability_revocation();


--
-- Name: hub_sync_heads guard_hub_sync_head; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER guard_hub_sync_head AFTER INSERT OR UPDATE ON engram.hub_sync_heads DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.guard_hub_sync_head();


--
-- Name: hub_sync_heads guard_hub_sync_head_transition; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_hub_sync_head_transition BEFORE UPDATE OF active_session_id, active_session_epoch ON engram.hub_sync_heads FOR EACH ROW EXECUTE FUNCTION engram.guard_hub_sync_head_transition();


--
-- Name: hub_sync_runtime_observations guard_hub_sync_runtime_observation_close; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_hub_sync_runtime_observation_close BEFORE INSERT ON engram.hub_sync_runtime_observations FOR EACH ROW EXECUTE FUNCTION engram.guard_hub_sync_runtime_observation_close();


--
-- Name: entity_splits guard_human_entity_split_event; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_human_entity_split_event BEFORE INSERT ON engram.entity_splits FOR EACH ROW EXECUTE FUNCTION engram.guard_human_entity_split_event();


--
-- Name: identity_hypothesis_candidates guard_identity_hypothesis_candidate_append; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_identity_hypothesis_candidate_append BEFORE INSERT ON engram.identity_hypothesis_candidates FOR EACH ROW EXECUTE FUNCTION engram.guard_identity_hypothesis_member_append();


--
-- Name: identity_hypothesis_candidates guard_identity_hypothesis_candidate_reference; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_identity_hypothesis_candidate_reference BEFORE INSERT ON engram.identity_hypothesis_candidates FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();


--
-- Name: identity_hypothesis_evidence_segments guard_identity_hypothesis_evidence_append; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_identity_hypothesis_evidence_append BEFORE INSERT ON engram.identity_hypothesis_evidence_segments FOR EACH ROW EXECUTE FUNCTION engram.guard_identity_hypothesis_member_append();


--
-- Name: identity_hypothesis_evidence_segments guard_identity_hypothesis_evidence_reference; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_identity_hypothesis_evidence_reference BEFORE INSERT ON engram.identity_hypothesis_evidence_segments FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();


--
-- Name: identity_hypotheses guard_identity_hypothesis_header_insert; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_identity_hypothesis_header_insert BEFORE INSERT ON engram.identity_hypotheses FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_header_insert();


--
-- Name: identity_resolution_outcomes guard_identity_resolution_outcome_insert; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_identity_resolution_outcome_insert BEFORE INSERT ON engram.identity_resolution_outcomes FOR EACH ROW EXECUTE FUNCTION engram.guard_identity_resolution_outcome_insert();


--
-- Name: memory_correction_audit guard_image_memory_correction_audit; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_image_memory_correction_audit BEFORE INSERT ON engram.memory_correction_audit FOR EACH ROW WHEN ((new.audit_contract_version = 2)) EXECUTE FUNCTION engram.guard_image_memory_correction_audit();


--
-- Name: memory_correction_audit guard_memory_correction_audit_parents; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_memory_correction_audit_parents BEFORE INSERT ON engram.memory_correction_audit FOR EACH ROW WHEN ((new.audit_contract_version = 1)) EXECUTE FUNCTION engram.guard_memory_correction_audit_parents();


--
-- Name: robot_manifest_active guard_robot_manifest_activation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_robot_manifest_activation BEFORE INSERT OR UPDATE ON engram.robot_manifest_active FOR EACH ROW EXECUTE FUNCTION engram.guard_robot_manifest_activation();


--
-- Name: sync_control_audit_events guard_sync_control_audit_event; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_sync_control_audit_event BEFORE INSERT ON engram.sync_control_audit_events FOR EACH ROW EXECUTE FUNCTION engram.guard_sync_control_audit_event();


--
-- Name: sync_control_outcomes guard_sync_control_outcome_transition; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_sync_control_outcome_transition BEFORE INSERT ON engram.sync_control_outcomes FOR EACH ROW EXECUTE FUNCTION engram.guard_sync_control_outcome_transition();


--
-- Name: sync_control_requests guard_sync_control_request_audit; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER guard_sync_control_request_audit BEFORE INSERT ON engram.sync_control_requests FOR EACH ROW EXECUTE FUNCTION engram.guard_sync_control_request_audit();


--
-- Name: claim_edges lock_and_prevent_claim_edge_cycle; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER lock_and_prevent_claim_edge_cycle BEFORE INSERT ON engram.claim_edges FOR EACH ROW EXECUTE FUNCTION engram.prevent_claim_edge_cycle();


--
-- Name: claim_edges prepare_claim_edge_record_time; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER prepare_claim_edge_record_time BEFORE INSERT ON engram.claim_edges FOR EACH ROW EXECUTE FUNCTION engram.prepare_claim_edge_record_time();


--
-- Name: claims prepare_claim_record_time; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER prepare_claim_record_time BEFORE INSERT ON engram.claims FOR EACH ROW EXECUTE FUNCTION engram.prepare_claim_record_time();


--
-- Name: swarm_missions protect_definition; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER protect_definition BEFORE UPDATE ON engram.swarm_missions FOR EACH ROW EXECUTE FUNCTION engram.protect_swarm_mission_definition();


--
-- Name: swarm_command_outbox protect_identity; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER protect_identity BEFORE UPDATE ON engram.swarm_command_outbox FOR EACH ROW EXECUTE FUNCTION engram.protect_swarm_command_identity();


--
-- Name: actors reject_actor_identity_rewrite; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_actor_identity_rewrite BEFORE UPDATE ON engram.actors FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite('actor_id', 'tenant_id', 'site_id', 'actor_type', 'created_at');


--
-- Name: beliefs_current reject_belief_identity_rewrite; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_belief_identity_rewrite BEFORE UPDATE ON engram.beliefs_current FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite('belief_id', 'tenant_id', 'site_id', 'subject_entity_id', 'predicate');


--
-- Name: commitments reject_commitment_origin_rewrite; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_commitment_origin_rewrite BEFORE UPDATE ON engram.commitments FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite('commitment_id', 'tenant_id', 'site_id', 'requested_by', 'beneficiary', 'purpose', 'requested_effect', 'created_event_id', 'created_at');


--
-- Name: entities reject_entity_identity_rewrite; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_entity_identity_rewrite BEFORE UPDATE ON engram.entities FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite('entity_id', 'tenant_id', 'site_id', 'created_at');


--
-- Name: actors reject_hard_delete; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_hard_delete BEFORE DELETE OR TRUNCATE ON engram.actors FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: commitments reject_hard_delete; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_hard_delete BEFORE DELETE OR TRUNCATE ON engram.commitments FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: entities reject_hard_delete; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_hard_delete BEFORE DELETE OR TRUNCATE ON engram.entities FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: sites reject_hard_delete; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_hard_delete BEFORE DELETE OR TRUNCATE ON engram.sites FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: tenants reject_hard_delete; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_hard_delete BEFORE DELETE OR TRUNCATE ON engram.tenants FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: hub_sync_heads reject_hub_sync_head_delete; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_hub_sync_head_delete BEFORE DELETE OR TRUNCATE ON engram.hub_sync_heads FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: hub_sync_heads reject_hub_sync_head_identity_rewrite; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_hub_sync_head_identity_rewrite BEFORE UPDATE ON engram.hub_sync_heads FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite('tenant_id', 'site_id', 'robot_id', 'robot_boot_id', 'admission_scope', 'purpose_scope');


--
-- Name: hub_sync_runtime_observations reject_hub_sync_runtime_observation_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_hub_sync_runtime_observation_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.hub_sync_runtime_observations FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: swarm_command_outbox reject_immutable_delete; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_delete BEFORE DELETE OR TRUNCATE ON engram.swarm_command_outbox FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: swarm_missions reject_immutable_delete; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_delete BEFORE DELETE OR TRUNCATE ON engram.swarm_missions FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: action_outcome_evidence reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.action_outcome_evidence FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: action_outcomes reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.action_outcomes FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: action_proposal_beliefs reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.action_proposal_beliefs FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: action_proposal_claims reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.action_proposal_claims FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: action_proposals reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.action_proposals FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: audit_events reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.audit_events FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: authorization_decisions reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.authorization_decisions FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: belief_history reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.belief_history FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: belief_history_claim_edges reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.belief_history_claim_edges FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: belief_history_claims reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.belief_history_claims FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: belief_history_replay_claim_edges reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.belief_history_replay_claim_edges FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: belief_history_replay_claims reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.belief_history_replay_claims FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: belief_history_replay_validators reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.belief_history_replay_validators FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: belief_history_unresolved_claims reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.belief_history_unresolved_claims FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: belief_history_validator_snapshots reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.belief_history_validator_snapshots FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: belief_projection_outbox reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.belief_projection_outbox FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: claim_edges reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.claim_edges FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: claims reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.claims FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: entity_aliases reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.entity_aliases FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: entity_merge_affected_claims reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.entity_merge_affected_claims FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: entity_merge_evidence_segments reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.entity_merge_evidence_segments FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: entity_merge_sources reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.entity_merge_sources FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: entity_merges reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.entity_merges FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: entity_split_affected_claims reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.entity_split_affected_claims FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: entity_split_evidence_segments reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.entity_split_evidence_segments FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: entity_split_targets reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.entity_split_targets FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: entity_splits reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.entity_splits FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: event_admission_records reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.event_admission_records FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: event_causal_parents reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.event_causal_parents FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: event_evidence_segments reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.event_evidence_segments FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: event_mcap_evidence_references reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.event_mcap_evidence_references FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: event_projection_outbox reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.event_projection_outbox FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: event_quarantine reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.event_quarantine FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: events reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.events FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: evidence_objects reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.evidence_objects FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: evidence_segments reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.evidence_segments FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_capability_grants reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_capability_grants FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_capability_revocations reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_capability_revocations FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_consent_deletion_outbox reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_consent_deletion_outbox FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_consent_enrollments reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_consent_enrollments FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_consent_heads reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_consent_heads FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_consent_manifest_bindings reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_consent_manifest_bindings FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_consent_read_requests reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_consent_read_requests FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_consent_sources reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_consent_sources FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_external_identities reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_external_identities FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_identity_evidence reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_identity_evidence FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_identity_reviews reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_identity_reviews FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_image_identities reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_image_identities FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_image_teachings reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_image_teachings FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_import_keys reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_import_keys FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_import_receipts reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_import_receipts FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_imports reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_imports FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_model_bindings reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_model_bindings FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_model_registrar_profiles reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_model_registrar_profiles FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: homewalk_source_admissions reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.homewalk_source_admissions FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: hub_evidence_durability_receipts reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.hub_evidence_durability_receipts FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: hub_evidence_upload_observations reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.hub_evidence_upload_observations FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: hub_evidence_upload_tickets reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.hub_evidence_upload_tickets FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: hub_sync_checkpoints reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.hub_sync_checkpoints FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: hub_sync_event_results reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.hub_sync_event_results FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: hub_sync_operations reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.hub_sync_operations FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: hub_sync_sessions reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.hub_sync_sessions FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: identity_hypotheses reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.identity_hypotheses FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: identity_hypothesis_candidates reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.identity_hypothesis_candidates FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: identity_hypothesis_evidence_segments reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.identity_hypothesis_evidence_segments FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: identity_resolution_outcomes reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.identity_resolution_outcomes FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: mcap_catalogs reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.mcap_catalogs FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: mcap_channels reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.mcap_channels FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: mcap_messages reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.mcap_messages FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: mcap_metadata_records reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.mcap_metadata_records FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: mcap_schemas reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.mcap_schemas FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: memory_correction_audit reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.memory_correction_audit FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: procedure_assessment_access_receipts reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.procedure_assessment_access_receipts FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: procedure_demonstrations reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.procedure_demonstrations FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: procedure_run_assessments reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.procedure_run_assessments FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: procedure_run_cancel_requests reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.procedure_run_cancel_requests FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: procedure_run_receipts reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.procedure_run_receipts FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: procedure_run_reservations reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.procedure_run_reservations FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: procedure_source_outcomes reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.procedure_source_outcomes FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: procedures reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.procedures FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: site_event_local_policy reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.site_event_local_policy FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: swarm_execution_policies reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.swarm_execution_policies FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: swarm_execution_profiles reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.swarm_execution_profiles FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: swarm_execution_reports reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.swarm_execution_reports FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: swarm_execution_requests reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.swarm_execution_requests FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: swarm_execution_verifications reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.swarm_execution_verifications FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: swarm_mission_history reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.swarm_mission_history FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: swarm_observations reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.swarm_observations FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: swarm_operations reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.swarm_operations FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: robot_manifest_activations reject_robot_manifest_activation_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_robot_manifest_activation_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.robot_manifest_activations FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: robot_manifest_active reject_robot_manifest_active_delete; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_robot_manifest_active_delete BEFORE DELETE OR TRUNCATE ON engram.robot_manifest_active FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: robot_manifest_active reject_robot_manifest_active_identity_rewrite; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_robot_manifest_active_identity_rewrite BEFORE UPDATE ON engram.robot_manifest_active FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite('tenant_id', 'site_id', 'robot_id', 'purpose_scope', 'authority');


--
-- Name: robot_manifest_versions reject_robot_manifest_version_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_robot_manifest_version_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.robot_manifest_versions FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: sites reject_site_identity_rewrite; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_site_identity_rewrite BEFORE UPDATE ON engram.sites FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite('site_id', 'tenant_id', 'created_at');


--
-- Name: sync_control_audit_events reject_sync_control_audit_event_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_sync_control_audit_event_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.sync_control_audit_events FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: sync_control_outcomes reject_sync_control_outcome_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_sync_control_outcome_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.sync_control_outcomes FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: sync_control_requests reject_sync_control_request_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_sync_control_request_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.sync_control_requests FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: tenants reject_tenant_identity_rewrite; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_tenant_identity_rewrite BEFORE UPDATE ON engram.tenants FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite('tenant_id', 'created_at');


--
-- Name: beliefs_current reject_v1_belief_current_delete; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_v1_belief_current_delete BEFORE DELETE ON engram.beliefs_current FOR EACH ROW EXECUTE FUNCTION engram.reject_v1_belief_current_delete();


--
-- Name: beliefs_current reject_v1_belief_key_projection_rewrite; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_v1_belief_key_projection_rewrite BEFORE UPDATE ON engram.beliefs_current FOR EACH ROW EXECUTE FUNCTION engram.reject_v1_belief_key_projection_rewrite();


--
-- Name: belief_current_claims require_belief_current_claim_source_v1; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER require_belief_current_claim_source_v1 BEFORE INSERT OR UPDATE ON engram.belief_current_claims FOR EACH ROW EXECUTE FUNCTION engram.require_belief_lineage_source_v1();


--
-- Name: belief_current_claim_edges require_belief_current_edge_source_v1; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER require_belief_current_edge_source_v1 BEFORE INSERT OR UPDATE ON engram.belief_current_claim_edges FOR EACH ROW EXECUTE FUNCTION engram.require_belief_lineage_source_v1();


--
-- Name: belief_current_unresolved_claims require_belief_current_unresolved_claim_source_v1; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER require_belief_current_unresolved_claim_source_v1 BEFORE INSERT OR UPDATE ON engram.belief_current_unresolved_claims FOR EACH ROW EXECUTE FUNCTION engram.require_belief_lineage_source_v1();


--
-- Name: belief_history_claims require_belief_history_claim_source_v1; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER require_belief_history_claim_source_v1 BEFORE INSERT OR UPDATE ON engram.belief_history_claims FOR EACH ROW EXECUTE FUNCTION engram.require_belief_lineage_source_v1();


--
-- Name: belief_history_claim_edges require_belief_history_edge_source_v1; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER require_belief_history_edge_source_v1 BEFORE INSERT OR UPDATE ON engram.belief_history_claim_edges FOR EACH ROW EXECUTE FUNCTION engram.require_belief_lineage_source_v1();


--
-- Name: belief_history_unresolved_claims require_belief_history_unresolved_claim_source_v1; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER require_belief_history_unresolved_claim_source_v1 BEFORE INSERT OR UPDATE ON engram.belief_history_unresolved_claims FOR EACH ROW EXECUTE FUNCTION engram.require_belief_lineage_source_v1();


--
-- Name: mcap_catalogs require_complete_mcap_catalog; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER require_complete_mcap_catalog AFTER INSERT ON engram.mcap_catalogs DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.require_complete_mcap_catalog();


--
-- Name: mcap_channels require_complete_mcap_catalog_after_channel; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER require_complete_mcap_catalog_after_channel AFTER INSERT ON engram.mcap_channels DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.require_complete_mcap_catalog();


--
-- Name: mcap_messages require_complete_mcap_catalog_after_message; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER require_complete_mcap_catalog_after_message AFTER INSERT ON engram.mcap_messages DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.require_complete_mcap_catalog();


--
-- Name: mcap_metadata_records require_complete_mcap_catalog_after_metadata; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER require_complete_mcap_catalog_after_metadata AFTER INSERT ON engram.mcap_metadata_records DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.require_complete_mcap_catalog();


--
-- Name: mcap_schemas require_complete_mcap_catalog_after_schema; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER require_complete_mcap_catalog_after_schema AFTER INSERT ON engram.mcap_schemas DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.require_complete_mcap_catalog();


--
-- Name: entity_merges require_entity_merge_members; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER require_entity_merge_members AFTER INSERT ON engram.entity_merges DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.require_entity_merge_members_v2();


--
-- Name: entity_splits require_entity_split_members; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER require_entity_split_members AFTER INSERT ON engram.entity_splits DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.require_entity_split_members();


--
-- Name: hub_evidence_upload_tickets require_exact_evidence_upload_parent; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER require_exact_evidence_upload_parent BEFORE INSERT ON engram.hub_evidence_upload_tickets FOR EACH ROW EXECUTE FUNCTION engram.require_exact_evidence_upload_parent();


--
-- Name: identity_hypotheses require_identity_hypothesis_candidates; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER require_identity_hypothesis_candidates AFTER INSERT ON engram.identity_hypotheses DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.require_identity_hypothesis_candidates();


--
-- Name: identity_resolution_outcomes require_identity_resolution_outcome; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER require_identity_resolution_outcome AFTER INSERT ON engram.identity_resolution_outcomes DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.require_identity_resolution_outcome();


--
-- Name: events require_site_event_admission; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER require_site_event_admission AFTER INSERT ON engram.events DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.require_site_event_admission();


--
-- Name: belief_history stamp_belief_history_recorded_at; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER stamp_belief_history_recorded_at BEFORE INSERT ON engram.belief_history FOR EACH ROW EXECUTE FUNCTION engram.stamp_belief_history_recorded_at();


--
-- Name: homewalk_external_identities stamp_recorded_at; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER stamp_recorded_at BEFORE INSERT ON engram.homewalk_external_identities FOR EACH ROW EXECUTE FUNCTION engram.stamp_homewalk_model_recorded_at();


--
-- Name: homewalk_identity_evidence stamp_recorded_at; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER stamp_recorded_at BEFORE INSERT ON engram.homewalk_identity_evidence FOR EACH ROW EXECUTE FUNCTION engram.stamp_homewalk_model_recorded_at();


--
-- Name: homewalk_identity_reviews stamp_recorded_at; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER stamp_recorded_at BEFORE INSERT ON engram.homewalk_identity_reviews FOR EACH ROW EXECUTE FUNCTION engram.stamp_homewalk_model_recorded_at();


--
-- Name: homewalk_image_identities stamp_recorded_at; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER stamp_recorded_at BEFORE INSERT ON engram.homewalk_image_identities FOR EACH ROW EXECUTE FUNCTION engram.stamp_homewalk_model_recorded_at();


--
-- Name: homewalk_image_teachings stamp_recorded_at; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER stamp_recorded_at BEFORE INSERT ON engram.homewalk_image_teachings FOR EACH ROW EXECUTE FUNCTION engram.stamp_homewalk_model_recorded_at();


--
-- Name: homewalk_model_bindings stamp_recorded_at; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER stamp_recorded_at BEFORE INSERT ON engram.homewalk_model_bindings FOR EACH ROW EXECUTE FUNCTION engram.stamp_homewalk_model_recorded_at();


--
-- Name: homewalk_model_registrar_profiles stamp_recorded_at; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER stamp_recorded_at BEFORE INSERT ON engram.homewalk_model_registrar_profiles FOR EACH ROW EXECUTE FUNCTION engram.stamp_homewalk_model_recorded_at();


--
-- Name: belief_current_claim_edges verify_belief_projection_revision; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER verify_belief_projection_revision AFTER INSERT OR DELETE OR UPDATE ON engram.belief_current_claim_edges DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();


--
-- Name: belief_current_claims verify_belief_projection_revision; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER verify_belief_projection_revision AFTER INSERT OR DELETE OR UPDATE ON engram.belief_current_claims DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();


--
-- Name: belief_current_unresolved_claims verify_belief_projection_revision; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER verify_belief_projection_revision AFTER INSERT OR DELETE OR UPDATE ON engram.belief_current_unresolved_claims DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();


--
-- Name: belief_history verify_belief_projection_revision; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER verify_belief_projection_revision AFTER INSERT ON engram.belief_history DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();


--
-- Name: belief_history_claim_edges verify_belief_projection_revision; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER verify_belief_projection_revision AFTER INSERT ON engram.belief_history_claim_edges DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();


--
-- Name: belief_history_claims verify_belief_projection_revision; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER verify_belief_projection_revision AFTER INSERT ON engram.belief_history_claims DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();


--
-- Name: belief_history_replay_claim_edges verify_belief_projection_revision; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER verify_belief_projection_revision AFTER INSERT ON engram.belief_history_replay_claim_edges DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();


--
-- Name: belief_history_replay_claims verify_belief_projection_revision; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER verify_belief_projection_revision AFTER INSERT ON engram.belief_history_replay_claims DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();


--
-- Name: belief_history_replay_validators verify_belief_projection_revision; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER verify_belief_projection_revision AFTER INSERT ON engram.belief_history_replay_validators DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();


--
-- Name: belief_history_unresolved_claims verify_belief_projection_revision; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER verify_belief_projection_revision AFTER INSERT ON engram.belief_history_unresolved_claims DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();


--
-- Name: belief_history_validator_snapshots verify_belief_projection_revision; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER verify_belief_projection_revision AFTER INSERT ON engram.belief_history_validator_snapshots DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();


--
-- Name: beliefs_current verify_belief_projection_revision; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER verify_belief_projection_revision AFTER INSERT OR DELETE OR UPDATE ON engram.beliefs_current DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();


--
-- Name: homewalk_runtime_logins reject_runtime_login_audit_mutation; Type: TRIGGER; Schema: engram_meta; Owner: engram_owner
--

CREATE TRIGGER reject_runtime_login_audit_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram_meta.homewalk_runtime_logins FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: schema_migrations reject_schema_migration_history_mutation; Type: TRIGGER; Schema: engram_meta; Owner: engram_owner
--

CREATE TRIGGER reject_schema_migration_history_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram_meta.schema_migrations FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


--
-- Name: action_outcome_evidence action_outcome_evidence_tenant_id_site_id_action_outcome_i_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_outcome_evidence
    ADD CONSTRAINT action_outcome_evidence_tenant_id_site_id_action_outcome_i_fkey FOREIGN KEY (tenant_id, site_id, action_outcome_id) REFERENCES engram.action_outcomes(tenant_id, site_id, action_outcome_id);


--
-- Name: action_outcome_evidence action_outcome_evidence_tenant_id_site_id_evidence_segment_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_outcome_evidence
    ADD CONSTRAINT action_outcome_evidence_tenant_id_site_id_evidence_segment_fkey FOREIGN KEY (tenant_id, site_id, evidence_segment_id) REFERENCES engram.evidence_segments(tenant_id, site_id, evidence_segment_id);


--
-- Name: action_outcomes action_outcomes_tenant_id_site_id_action_proposal_id_decis_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_outcomes
    ADD CONSTRAINT action_outcomes_tenant_id_site_id_action_proposal_id_decis_fkey FOREIGN KEY (tenant_id, site_id, action_proposal_id, decision_id) REFERENCES engram.authorization_decisions(tenant_id, site_id, action_proposal_id, decision_id);


--
-- Name: action_outcomes action_outcomes_tenant_id_site_id_robot_telemetry_evidence_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_outcomes
    ADD CONSTRAINT action_outcomes_tenant_id_site_id_robot_telemetry_evidence_fkey FOREIGN KEY (tenant_id, site_id, robot_telemetry_evidence_segment_id) REFERENCES engram.evidence_segments(tenant_id, site_id, evidence_segment_id);


--
-- Name: action_proposal_beliefs action_proposal_beliefs_tenant_id_site_id_action_proposal__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_proposal_beliefs
    ADD CONSTRAINT action_proposal_beliefs_tenant_id_site_id_action_proposal__fkey FOREIGN KEY (tenant_id, site_id, action_proposal_id) REFERENCES engram.action_proposals(tenant_id, site_id, action_proposal_id);


--
-- Name: action_proposal_beliefs action_proposal_beliefs_tenant_id_site_id_belief_history_i_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_proposal_beliefs
    ADD CONSTRAINT action_proposal_beliefs_tenant_id_site_id_belief_history_i_fkey FOREIGN KEY (tenant_id, site_id, belief_history_id, belief_id) REFERENCES engram.belief_history(tenant_id, site_id, belief_history_id, belief_id);


--
-- Name: action_proposal_claims action_proposal_claims_tenant_id_site_id_action_proposal_i_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_proposal_claims
    ADD CONSTRAINT action_proposal_claims_tenant_id_site_id_action_proposal_i_fkey FOREIGN KEY (tenant_id, site_id, action_proposal_id) REFERENCES engram.action_proposals(tenant_id, site_id, action_proposal_id);


--
-- Name: action_proposal_claims action_proposal_claims_tenant_id_site_id_claim_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_proposal_claims
    ADD CONSTRAINT action_proposal_claims_tenant_id_site_id_claim_id_fkey FOREIGN KEY (tenant_id, site_id, claim_id) REFERENCES engram.claims(tenant_id, site_id, claim_id);


--
-- Name: action_proposals action_proposals_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_proposals
    ADD CONSTRAINT action_proposals_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: action_proposals action_proposals_tenant_id_site_id_robot_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.action_proposals
    ADD CONSTRAINT action_proposals_tenant_id_site_id_robot_id_fkey FOREIGN KEY (tenant_id, site_id, robot_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: actors actors_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.actors
    ADD CONSTRAINT actors_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: audit_events audit_events_tenant_id_site_id_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.audit_events
    ADD CONSTRAINT audit_events_tenant_id_site_id_actor_id_fkey FOREIGN KEY (tenant_id, site_id, actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: audit_events audit_events_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.audit_events
    ADD CONSTRAINT audit_events_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: authorization_decisions authorization_decisions_tenant_id_site_id_action_proposal__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.authorization_decisions
    ADD CONSTRAINT authorization_decisions_tenant_id_site_id_action_proposal__fkey FOREIGN KEY (tenant_id, site_id, action_proposal_id) REFERENCES engram.action_proposals(tenant_id, site_id, action_proposal_id);


--
-- Name: belief_current_claim_edges belief_current_claim_edges_tenant_id_site_id_belief_histor_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_current_claim_edges
    ADD CONSTRAINT belief_current_claim_edges_tenant_id_site_id_belief_histor_fkey FOREIGN KEY (tenant_id, site_id, belief_history_id, belief_id, projection_revision) REFERENCES engram.belief_history(tenant_id, site_id, belief_history_id, belief_id, projection_revision) DEFERRABLE INITIALLY DEFERRED;


--
-- Name: belief_current_claim_edges belief_current_claim_edges_tenant_id_site_id_belief_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_current_claim_edges
    ADD CONSTRAINT belief_current_claim_edges_tenant_id_site_id_belief_id_fkey FOREIGN KEY (tenant_id, site_id, belief_id) REFERENCES engram.beliefs_current(tenant_id, site_id, belief_id);


--
-- Name: belief_current_claims belief_current_claims_history_revision_fk; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_current_claims
    ADD CONSTRAINT belief_current_claims_history_revision_fk FOREIGN KEY (tenant_id, site_id, belief_history_id, belief_id, projection_revision) REFERENCES engram.belief_history(tenant_id, site_id, belief_history_id, belief_id, projection_revision) DEFERRABLE INITIALLY DEFERRED;


--
-- Name: belief_current_claims belief_current_claims_tenant_id_site_id_belief_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_current_claims
    ADD CONSTRAINT belief_current_claims_tenant_id_site_id_belief_id_fkey FOREIGN KEY (tenant_id, site_id, belief_id) REFERENCES engram.beliefs_current(tenant_id, site_id, belief_id);


--
-- Name: belief_current_claims belief_current_claims_tenant_id_site_id_claim_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_current_claims
    ADD CONSTRAINT belief_current_claims_tenant_id_site_id_claim_id_fkey FOREIGN KEY (tenant_id, site_id, claim_id) REFERENCES engram.claims(tenant_id, site_id, claim_id);


--
-- Name: belief_current_unresolved_claims belief_current_unresolved_cla_tenant_id_site_id_belief_his_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_current_unresolved_claims
    ADD CONSTRAINT belief_current_unresolved_cla_tenant_id_site_id_belief_his_fkey FOREIGN KEY (tenant_id, site_id, belief_history_id, belief_id, projection_revision) REFERENCES engram.belief_history(tenant_id, site_id, belief_history_id, belief_id, projection_revision) DEFERRABLE INITIALLY DEFERRED;


--
-- Name: belief_current_unresolved_claims belief_current_unresolved_clai_tenant_id_site_id_belief_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_current_unresolved_claims
    ADD CONSTRAINT belief_current_unresolved_clai_tenant_id_site_id_belief_id_fkey FOREIGN KEY (tenant_id, site_id, belief_id) REFERENCES engram.beliefs_current(tenant_id, site_id, belief_id);


--
-- Name: belief_current_unresolved_claims belief_current_unresolved_claim_tenant_id_site_id_claim_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_current_unresolved_claims
    ADD CONSTRAINT belief_current_unresolved_claim_tenant_id_site_id_claim_id_fkey FOREIGN KEY (tenant_id, site_id, claim_id) REFERENCES engram.claims(tenant_id, site_id, claim_id);


--
-- Name: belief_history_claim_edges belief_history_claim_edges_tenant_id_site_id_belief_histor_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_claim_edges
    ADD CONSTRAINT belief_history_claim_edges_tenant_id_site_id_belief_histor_fkey FOREIGN KEY (tenant_id, site_id, belief_history_id, belief_id, projection_revision) REFERENCES engram.belief_history(tenant_id, site_id, belief_history_id, belief_id, projection_revision);


--
-- Name: belief_history_claims belief_history_claims_history_revision_fk; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_claims
    ADD CONSTRAINT belief_history_claims_history_revision_fk FOREIGN KEY (tenant_id, site_id, belief_history_id, belief_id, projection_revision) REFERENCES engram.belief_history(tenant_id, site_id, belief_history_id, belief_id, projection_revision) DEFERRABLE INITIALLY DEFERRED;


--
-- Name: belief_history_claims belief_history_claims_tenant_id_site_id_belief_history_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_claims
    ADD CONSTRAINT belief_history_claims_tenant_id_site_id_belief_history_id_fkey FOREIGN KEY (tenant_id, site_id, belief_history_id) REFERENCES engram.belief_history(tenant_id, site_id, belief_history_id);


--
-- Name: belief_history_claims belief_history_claims_tenant_id_site_id_claim_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_claims
    ADD CONSTRAINT belief_history_claims_tenant_id_site_id_claim_id_fkey FOREIGN KEY (tenant_id, site_id, claim_id) REFERENCES engram.claims(tenant_id, site_id, claim_id);


--
-- Name: belief_history_replay_claim_edges belief_history_replay_claim_e_tenant_id_site_id_belief_his_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_replay_claim_edges
    ADD CONSTRAINT belief_history_replay_claim_e_tenant_id_site_id_belief_his_fkey FOREIGN KEY (tenant_id, site_id, belief_history_id, belief_id, projection_revision, belief_contract_version, purpose_scope) REFERENCES engram.belief_history(tenant_id, site_id, belief_history_id, belief_id, projection_revision, belief_contract_version, purpose_scope) DEFERRABLE INITIALLY DEFERRED;


--
-- Name: belief_history_replay_claim_edges belief_history_replay_claim_e_tenant_id_site_id_edge_id_cl_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_replay_claim_edges
    ADD CONSTRAINT belief_history_replay_claim_e_tenant_id_site_id_edge_id_cl_fkey FOREIGN KEY (tenant_id, site_id, edge_id, claim_edge_contract_version, purpose_scope) REFERENCES engram.claim_edges(tenant_id, site_id, edge_id, claim_edge_contract_version, purpose_scope);


--
-- Name: belief_history_replay_claims belief_history_replay_claims_tenant_id_site_id_belief_hist_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_replay_claims
    ADD CONSTRAINT belief_history_replay_claims_tenant_id_site_id_belief_hist_fkey FOREIGN KEY (tenant_id, site_id, belief_history_id, belief_id, projection_revision, belief_contract_version, purpose_scope) REFERENCES engram.belief_history(tenant_id, site_id, belief_history_id, belief_id, projection_revision, belief_contract_version, purpose_scope) DEFERRABLE INITIALLY DEFERRED;


--
-- Name: belief_history_replay_claims belief_history_replay_claims_tenant_id_site_id_claim_id_cl_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_replay_claims
    ADD CONSTRAINT belief_history_replay_claims_tenant_id_site_id_claim_id_cl_fkey FOREIGN KEY (tenant_id, site_id, claim_id, claim_contract_version, purpose_scope) REFERENCES engram.claims(tenant_id, site_id, claim_id, claim_contract_version, purpose_scope);


--
-- Name: belief_history_replay_validators belief_history_replay_valida_tenant_id_site_id_belief_his_fkey1; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_replay_validators
    ADD CONSTRAINT belief_history_replay_valida_tenant_id_site_id_belief_his_fkey1 FOREIGN KEY (tenant_id, site_id, belief_history_id, target_claim_id) REFERENCES engram.belief_history_replay_claims(tenant_id, site_id, belief_history_id, claim_id);


--
-- Name: belief_history_replay_validators belief_history_replay_valida_tenant_id_site_id_belief_his_fkey2; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_replay_validators
    ADD CONSTRAINT belief_history_replay_valida_tenant_id_site_id_belief_his_fkey2 FOREIGN KEY (tenant_id, site_id, belief_history_id, second_target_claim_id) REFERENCES engram.belief_history_replay_claims(tenant_id, site_id, belief_history_id, claim_id);


--
-- Name: belief_history_replay_validators belief_history_replay_valida_tenant_id_site_id_belief_his_fkey3; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_replay_validators
    ADD CONSTRAINT belief_history_replay_valida_tenant_id_site_id_belief_his_fkey3 FOREIGN KEY (tenant_id, site_id, belief_history_id, relation_edge_id) REFERENCES engram.belief_history_replay_claim_edges(tenant_id, site_id, belief_history_id, edge_id);


--
-- Name: belief_history_replay_validators belief_history_replay_validat_tenant_id_site_id_belief_his_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_replay_validators
    ADD CONSTRAINT belief_history_replay_validat_tenant_id_site_id_belief_his_fkey FOREIGN KEY (tenant_id, site_id, belief_history_id, belief_id, projection_revision, belief_contract_version, purpose_scope) REFERENCES engram.belief_history(tenant_id, site_id, belief_history_id, belief_id, projection_revision, belief_contract_version, purpose_scope) DEFERRABLE INITIALLY DEFERRED;


--
-- Name: belief_history belief_history_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history
    ADD CONSTRAINT belief_history_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: belief_history_unresolved_claims belief_history_unresolved_cla_tenant_id_site_id_belief_his_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_unresolved_claims
    ADD CONSTRAINT belief_history_unresolved_cla_tenant_id_site_id_belief_his_fkey FOREIGN KEY (tenant_id, site_id, belief_history_id, belief_id, projection_revision) REFERENCES engram.belief_history(tenant_id, site_id, belief_history_id, belief_id, projection_revision);


--
-- Name: belief_history_unresolved_claims belief_history_unresolved_claim_tenant_id_site_id_claim_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_unresolved_claims
    ADD CONSTRAINT belief_history_unresolved_claim_tenant_id_site_id_claim_id_fkey FOREIGN KEY (tenant_id, site_id, claim_id) REFERENCES engram.claims(tenant_id, site_id, claim_id);


--
-- Name: belief_history belief_history_v1_subject_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history
    ADD CONSTRAINT belief_history_v1_subject_fkey FOREIGN KEY (tenant_id, site_id, subject_entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: belief_history_validator_snapshots belief_history_validator_snap_tenant_id_site_id_belief_his_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_validator_snapshots
    ADD CONSTRAINT belief_history_validator_snap_tenant_id_site_id_belief_his_fkey FOREIGN KEY (tenant_id, site_id, belief_history_id, belief_id, projection_revision) REFERENCES engram.belief_history(tenant_id, site_id, belief_history_id, belief_id, projection_revision);


--
-- Name: belief_projection_outbox belief_projection_outbox_tenant_id_site_id_belief_history__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_projection_outbox
    ADD CONSTRAINT belief_projection_outbox_tenant_id_site_id_belief_history__fkey FOREIGN KEY (tenant_id, site_id, belief_history_id, belief_id, projection_revision) REFERENCES engram.belief_history(tenant_id, site_id, belief_history_id, belief_id, projection_revision);


--
-- Name: beliefs_current beliefs_current_latest_history_fk; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.beliefs_current
    ADD CONSTRAINT beliefs_current_latest_history_fk FOREIGN KEY (tenant_id, site_id, latest_belief_history_id, belief_id) REFERENCES engram.belief_history(tenant_id, site_id, belief_history_id, belief_id) DEFERRABLE INITIALLY DEFERRED;


--
-- Name: beliefs_current beliefs_current_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.beliefs_current
    ADD CONSTRAINT beliefs_current_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: beliefs_current beliefs_current_tenant_id_site_id_subject_entity_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.beliefs_current
    ADD CONSTRAINT beliefs_current_tenant_id_site_id_subject_entity_id_fkey FOREIGN KEY (tenant_id, site_id, subject_entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: claim_edges claim_edges_tenant_id_site_id_from_claim_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claim_edges
    ADD CONSTRAINT claim_edges_tenant_id_site_id_from_claim_id_fkey FOREIGN KEY (tenant_id, site_id, from_claim_id) REFERENCES engram.claims(tenant_id, site_id, claim_id);


--
-- Name: claim_edges claim_edges_tenant_id_site_id_source_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claim_edges
    ADD CONSTRAINT claim_edges_tenant_id_site_id_source_event_id_fkey FOREIGN KEY (tenant_id, site_id, source_event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: claim_edges claim_edges_tenant_id_site_id_to_claim_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claim_edges
    ADD CONSTRAINT claim_edges_tenant_id_site_id_to_claim_id_fkey FOREIGN KEY (tenant_id, site_id, to_claim_id) REFERENCES engram.claims(tenant_id, site_id, claim_id);


--
-- Name: claim_edges claim_edges_v1_evidence_reference_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claim_edges
    ADD CONSTRAINT claim_edges_v1_evidence_reference_fkey FOREIGN KEY (tenant_id, site_id, target_event_id, target_evidence_reference_ordinal) REFERENCES engram.event_mcap_evidence_references(tenant_id, site_id, event_id, reference_ordinal);


--
-- Name: claim_edges claim_edges_v1_proposer_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claim_edges
    ADD CONSTRAINT claim_edges_v1_proposer_fkey FOREIGN KEY (tenant_id, site_id, proposed_by_actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: claims claims_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claims
    ADD CONSTRAINT claims_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: claims claims_tenant_id_site_id_object_entity_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claims
    ADD CONSTRAINT claims_tenant_id_site_id_object_entity_id_fkey FOREIGN KEY (tenant_id, site_id, object_entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: claims claims_tenant_id_site_id_proposed_by_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claims
    ADD CONSTRAINT claims_tenant_id_site_id_proposed_by_actor_id_fkey FOREIGN KEY (tenant_id, site_id, proposed_by_actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: claims claims_tenant_id_site_id_source_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claims
    ADD CONSTRAINT claims_tenant_id_site_id_source_event_id_fkey FOREIGN KEY (tenant_id, site_id, source_event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: claims claims_tenant_id_site_id_subject_entity_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claims
    ADD CONSTRAINT claims_tenant_id_site_id_subject_entity_id_fkey FOREIGN KEY (tenant_id, site_id, subject_entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: commitments commitments_tenant_id_site_id_assigned_to_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.commitments
    ADD CONSTRAINT commitments_tenant_id_site_id_assigned_to_fkey FOREIGN KEY (tenant_id, site_id, assigned_to) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: commitments commitments_tenant_id_site_id_beneficiary_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.commitments
    ADD CONSTRAINT commitments_tenant_id_site_id_beneficiary_fkey FOREIGN KEY (tenant_id, site_id, beneficiary) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: commitments commitments_tenant_id_site_id_cancel_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.commitments
    ADD CONSTRAINT commitments_tenant_id_site_id_cancel_event_id_fkey FOREIGN KEY (tenant_id, site_id, cancel_event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: commitments commitments_tenant_id_site_id_completion_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.commitments
    ADD CONSTRAINT commitments_tenant_id_site_id_completion_event_id_fkey FOREIGN KEY (tenant_id, site_id, completion_event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: commitments commitments_tenant_id_site_id_created_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.commitments
    ADD CONSTRAINT commitments_tenant_id_site_id_created_event_id_fkey FOREIGN KEY (tenant_id, site_id, created_event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: commitments commitments_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.commitments
    ADD CONSTRAINT commitments_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: commitments commitments_tenant_id_site_id_requested_by_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.commitments
    ADD CONSTRAINT commitments_tenant_id_site_id_requested_by_fkey FOREIGN KEY (tenant_id, site_id, requested_by) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: entities entities_current_merge_fk; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entities
    ADD CONSTRAINT entities_current_merge_fk FOREIGN KEY (tenant_id, site_id, current_merge_id, merge_target_entity_id) REFERENCES engram.entity_merges(tenant_id, site_id, merge_id, target_entity_id) DEFERRABLE INITIALLY DEFERRED;


--
-- Name: entities entities_merge_target_entity_fk; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entities
    ADD CONSTRAINT entities_merge_target_entity_fk FOREIGN KEY (tenant_id, site_id, merge_target_entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: entities entities_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entities
    ADD CONSTRAINT entities_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: entity_aliases entity_aliases_tenant_id_site_id_entity_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_aliases
    ADD CONSTRAINT entity_aliases_tenant_id_site_id_entity_id_fkey FOREIGN KEY (tenant_id, site_id, entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: entity_aliases entity_aliases_tenant_id_site_id_source_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_aliases
    ADD CONSTRAINT entity_aliases_tenant_id_site_id_source_event_id_fkey FOREIGN KEY (tenant_id, site_id, source_event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: entity_merge_affected_claims entity_merge_affected_claims_tenant_id_site_id_claim_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merge_affected_claims
    ADD CONSTRAINT entity_merge_affected_claims_tenant_id_site_id_claim_id_fkey FOREIGN KEY (tenant_id, site_id, claim_id) REFERENCES engram.claims(tenant_id, site_id, claim_id);


--
-- Name: entity_merge_affected_claims entity_merge_affected_claims_tenant_id_site_id_merge_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merge_affected_claims
    ADD CONSTRAINT entity_merge_affected_claims_tenant_id_site_id_merge_id_fkey FOREIGN KEY (tenant_id, site_id, merge_id) REFERENCES engram.entity_merges(tenant_id, site_id, merge_id);


--
-- Name: entity_merge_evidence_segments entity_merge_evidence_segment_tenant_id_site_id_evidence_s_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merge_evidence_segments
    ADD CONSTRAINT entity_merge_evidence_segment_tenant_id_site_id_evidence_s_fkey FOREIGN KEY (tenant_id, site_id, evidence_segment_id) REFERENCES engram.evidence_segments(tenant_id, site_id, evidence_segment_id);


--
-- Name: entity_merge_evidence_segments entity_merge_evidence_segments_tenant_id_site_id_merge_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merge_evidence_segments
    ADD CONSTRAINT entity_merge_evidence_segments_tenant_id_site_id_merge_id_fkey FOREIGN KEY (tenant_id, site_id, merge_id) REFERENCES engram.entity_merges(tenant_id, site_id, merge_id);


--
-- Name: entity_merge_sources entity_merge_sources_tenant_id_site_id_merge_id_target_ent_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merge_sources
    ADD CONSTRAINT entity_merge_sources_tenant_id_site_id_merge_id_target_ent_fkey FOREIGN KEY (tenant_id, site_id, merge_id, target_entity_id) REFERENCES engram.entity_merges(tenant_id, site_id, merge_id, target_entity_id);


--
-- Name: entity_merge_sources entity_merge_sources_tenant_id_site_id_source_entity_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merge_sources
    ADD CONSTRAINT entity_merge_sources_tenant_id_site_id_source_entity_id_fkey FOREIGN KEY (tenant_id, site_id, source_entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: entity_merges entity_merges_resolution_fk; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merges
    ADD CONSTRAINT entity_merges_resolution_fk FOREIGN KEY (tenant_id, site_id, resolution_id) REFERENCES engram.identity_resolution_outcomes(tenant_id, site_id, resolution_id) DEFERRABLE INITIALLY DEFERRED;


--
-- Name: entity_merges entity_merges_tenant_id_site_id_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merges
    ADD CONSTRAINT entity_merges_tenant_id_site_id_actor_id_fkey FOREIGN KEY (tenant_id, site_id, actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: entity_merges entity_merges_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merges
    ADD CONSTRAINT entity_merges_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: entity_merges entity_merges_tenant_id_site_id_source_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merges
    ADD CONSTRAINT entity_merges_tenant_id_site_id_source_event_id_fkey FOREIGN KEY (tenant_id, site_id, source_event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: entity_merges entity_merges_tenant_id_site_id_source_hypothesis_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merges
    ADD CONSTRAINT entity_merges_tenant_id_site_id_source_hypothesis_id_fkey FOREIGN KEY (tenant_id, site_id, source_hypothesis_id) REFERENCES engram.identity_hypotheses(tenant_id, site_id, hypothesis_id);


--
-- Name: entity_merges entity_merges_tenant_id_site_id_target_entity_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_merges
    ADD CONSTRAINT entity_merges_tenant_id_site_id_target_entity_id_fkey FOREIGN KEY (tenant_id, site_id, target_entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: entity_split_affected_claims entity_split_affected_claims_tenant_id_site_id_claim_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_split_affected_claims
    ADD CONSTRAINT entity_split_affected_claims_tenant_id_site_id_claim_id_fkey FOREIGN KEY (tenant_id, site_id, claim_id) REFERENCES engram.claims(tenant_id, site_id, claim_id);


--
-- Name: entity_split_affected_claims entity_split_affected_claims_tenant_id_site_id_split_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_split_affected_claims
    ADD CONSTRAINT entity_split_affected_claims_tenant_id_site_id_split_id_fkey FOREIGN KEY (tenant_id, site_id, split_id) REFERENCES engram.entity_splits(tenant_id, site_id, split_id);


--
-- Name: entity_split_evidence_segments entity_split_evidence_segment_tenant_id_site_id_evidence_s_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_split_evidence_segments
    ADD CONSTRAINT entity_split_evidence_segment_tenant_id_site_id_evidence_s_fkey FOREIGN KEY (tenant_id, site_id, evidence_segment_id) REFERENCES engram.evidence_segments(tenant_id, site_id, evidence_segment_id);


--
-- Name: entity_split_evidence_segments entity_split_evidence_segments_tenant_id_site_id_split_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_split_evidence_segments
    ADD CONSTRAINT entity_split_evidence_segments_tenant_id_site_id_split_id_fkey FOREIGN KEY (tenant_id, site_id, split_id) REFERENCES engram.entity_splits(tenant_id, site_id, split_id);


--
-- Name: entity_split_targets entity_split_targets_tenant_id_site_id_split_id_source_ent_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_split_targets
    ADD CONSTRAINT entity_split_targets_tenant_id_site_id_split_id_source_ent_fkey FOREIGN KEY (tenant_id, site_id, split_id, source_entity_id) REFERENCES engram.entity_splits(tenant_id, site_id, split_id, source_entity_id);


--
-- Name: entity_split_targets entity_split_targets_tenant_id_site_id_target_entity_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_split_targets
    ADD CONSTRAINT entity_split_targets_tenant_id_site_id_target_entity_id_fkey FOREIGN KEY (tenant_id, site_id, target_entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: entity_splits entity_splits_tenant_id_site_id_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_splits
    ADD CONSTRAINT entity_splits_tenant_id_site_id_actor_id_fkey FOREIGN KEY (tenant_id, site_id, actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: entity_splits entity_splits_tenant_id_site_id_compensates_merge_id_sourc_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_splits
    ADD CONSTRAINT entity_splits_tenant_id_site_id_compensates_merge_id_sourc_fkey FOREIGN KEY (tenant_id, site_id, compensates_merge_id, source_entity_id) REFERENCES engram.entity_merges(tenant_id, site_id, merge_id, target_entity_id);


--
-- Name: entity_splits entity_splits_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_splits
    ADD CONSTRAINT entity_splits_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: entity_splits entity_splits_tenant_id_site_id_source_entity_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_splits
    ADD CONSTRAINT entity_splits_tenant_id_site_id_source_entity_id_fkey FOREIGN KEY (tenant_id, site_id, source_entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: entity_splits entity_splits_tenant_id_site_id_source_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.entity_splits
    ADD CONSTRAINT entity_splits_tenant_id_site_id_source_event_id_fkey FOREIGN KEY (tenant_id, site_id, source_event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: event_admission_records event_admission_records_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_admission_records
    ADD CONSTRAINT event_admission_records_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: event_admission_records event_admission_records_tenant_id_site_id_policy_snapshot__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_admission_records
    ADD CONSTRAINT event_admission_records_tenant_id_site_id_policy_snapshot__fkey FOREIGN KEY (tenant_id, site_id, policy_snapshot_sha256, policy_epoch, admission_scope) REFERENCES engram.site_event_local_policy(tenant_id, site_id, policy_snapshot_sha256, policy_epoch, admission_scope);


--
-- Name: event_causal_parents event_causal_parents_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_causal_parents
    ADD CONSTRAINT event_causal_parents_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: event_causal_parents event_causal_parents_tenant_id_site_id_parent_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_causal_parents
    ADD CONSTRAINT event_causal_parents_tenant_id_site_id_parent_event_id_fkey FOREIGN KEY (tenant_id, site_id, parent_event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: event_evidence_segments event_evidence_segments_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_evidence_segments
    ADD CONSTRAINT event_evidence_segments_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: event_evidence_segments event_evidence_segments_tenant_id_site_id_evidence_segment_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_evidence_segments
    ADD CONSTRAINT event_evidence_segments_tenant_id_site_id_evidence_segment_fkey FOREIGN KEY (tenant_id, site_id, evidence_segment_id) REFERENCES engram.evidence_segments(tenant_id, site_id, evidence_segment_id);


--
-- Name: event_mcap_evidence_references event_mcap_evidence_reference_tenant_id_site_id_evidence_i_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_mcap_evidence_references
    ADD CONSTRAINT event_mcap_evidence_reference_tenant_id_site_id_evidence_i_fkey FOREIGN KEY (tenant_id, site_id, evidence_id) REFERENCES engram.mcap_catalogs(tenant_id, site_id, evidence_id);


--
-- Name: event_mcap_evidence_references event_mcap_evidence_references_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_mcap_evidence_references
    ADD CONSTRAINT event_mcap_evidence_references_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: event_projection_outbox event_projection_outbox_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_projection_outbox
    ADD CONSTRAINT event_projection_outbox_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: event_quarantine event_quarantine_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_quarantine
    ADD CONSTRAINT event_quarantine_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: events events_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.events
    ADD CONSTRAINT events_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: events events_tenant_id_site_id_robot_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.events
    ADD CONSTRAINT events_tenant_id_site_id_robot_id_fkey FOREIGN KEY (tenant_id, site_id, robot_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: events events_tenant_id_site_id_source_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.events
    ADD CONSTRAINT events_tenant_id_site_id_source_actor_id_fkey FOREIGN KEY (tenant_id, site_id, source_actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: evidence_objects evidence_objects_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.evidence_objects
    ADD CONSTRAINT evidence_objects_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: evidence_objects evidence_objects_tenant_id_site_id_source_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.evidence_objects
    ADD CONSTRAINT evidence_objects_tenant_id_site_id_source_actor_id_fkey FOREIGN KEY (tenant_id, site_id, source_actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: evidence_segments evidence_segments_tenant_id_site_id_evidence_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.evidence_segments
    ADD CONSTRAINT evidence_segments_tenant_id_site_id_evidence_id_fkey FOREIGN KEY (tenant_id, site_id, evidence_id) REFERENCES engram.evidence_objects(tenant_id, site_id, evidence_id);


--
-- Name: homewalk_capability_grants homewalk_capability_grants_tenant_id_site_id_actor_id_acto_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_capability_grants
    ADD CONSTRAINT homewalk_capability_grants_tenant_id_site_id_actor_id_acto_fkey FOREIGN KEY (tenant_id, site_id, actor_id, actor_type) REFERENCES engram.actors(tenant_id, site_id, actor_id, actor_type);


--
-- Name: homewalk_capability_grants homewalk_capability_grants_tenant_id_site_id_issuer_actor__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_capability_grants
    ADD CONSTRAINT homewalk_capability_grants_tenant_id_site_id_issuer_actor__fkey FOREIGN KEY (tenant_id, site_id, issuer_actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: homewalk_capability_revocations homewalk_capability_revocatio_tenant_id_site_id_grant_id_p_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_capability_revocations
    ADD CONSTRAINT homewalk_capability_revocatio_tenant_id_site_id_grant_id_p_fkey FOREIGN KEY (tenant_id, site_id, grant_id, purpose) REFERENCES engram.homewalk_capability_grants(tenant_id, site_id, grant_id, purpose);


--
-- Name: homewalk_capability_revocations homewalk_capability_revocatio_tenant_id_site_id_revoked_by_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_capability_revocations
    ADD CONSTRAINT homewalk_capability_revocatio_tenant_id_site_id_revoked_by_fkey FOREIGN KEY (tenant_id, site_id, revoked_by_actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: homewalk_consent_deletion_outbox homewalk_consent_deletion_out_tenant_id_site_id_receiver_a_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_deletion_outbox
    ADD CONSTRAINT homewalk_consent_deletion_out_tenant_id_site_id_receiver_a_fkey FOREIGN KEY (tenant_id, site_id, receiver_actor_id, native_session_id, enrollment_id) REFERENCES engram.homewalk_consent_enrollments(tenant_id, site_id, receiver_actor_id, native_session_id, enrollment_id);


--
-- Name: homewalk_consent_deletion_outbox homewalk_consent_deletion_outbox_enrollment_id_revision_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_deletion_outbox
    ADD CONSTRAINT homewalk_consent_deletion_outbox_enrollment_id_revision_fkey FOREIGN KEY (enrollment_id, revision) REFERENCES engram.homewalk_consent_heads(enrollment_id, revision);


--
-- Name: homewalk_consent_enrollments homewalk_consent_enrollments_tenant_id_site_id_receiver_ac_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_enrollments
    ADD CONSTRAINT homewalk_consent_enrollments_tenant_id_site_id_receiver_ac_fkey FOREIGN KEY (tenant_id, site_id, receiver_actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: homewalk_consent_heads homewalk_consent_heads_tenant_id_site_id_receiver_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_heads
    ADD CONSTRAINT homewalk_consent_heads_tenant_id_site_id_receiver_actor_id_fkey FOREIGN KEY (tenant_id, site_id, receiver_actor_id, native_session_id, enrollment_id) REFERENCES engram.homewalk_consent_enrollments(tenant_id, site_id, receiver_actor_id, native_session_id, enrollment_id);


--
-- Name: homewalk_consent_manifest_bindings homewalk_consent_manifest_bin_tenant_id_site_id_receiver_a_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_manifest_bindings
    ADD CONSTRAINT homewalk_consent_manifest_bin_tenant_id_site_id_receiver_a_fkey FOREIGN KEY (tenant_id, site_id, receiver_actor_id, native_session_id, enrollment_id) REFERENCES engram.homewalk_consent_enrollments(tenant_id, site_id, receiver_actor_id, native_session_id, enrollment_id);


--
-- Name: homewalk_consent_manifest_bindings homewalk_consent_manifest_bindings_enrollment_id_revision_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_manifest_bindings
    ADD CONSTRAINT homewalk_consent_manifest_bindings_enrollment_id_revision_fkey FOREIGN KEY (enrollment_id, revision) REFERENCES engram.homewalk_consent_heads(enrollment_id, revision);


--
-- Name: homewalk_consent_read_requests homewalk_consent_read_request_tenant_id_site_id_receiver_a_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_read_requests
    ADD CONSTRAINT homewalk_consent_read_request_tenant_id_site_id_receiver_a_fkey FOREIGN KEY (tenant_id, site_id, receiver_actor_id, native_session_id, enrollment_id) REFERENCES engram.homewalk_consent_enrollments(tenant_id, site_id, receiver_actor_id, native_session_id, enrollment_id);


--
-- Name: homewalk_consent_sources homewalk_consent_sources_enrollment_id_revision_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_sources
    ADD CONSTRAINT homewalk_consent_sources_enrollment_id_revision_fkey FOREIGN KEY (enrollment_id, revision) REFERENCES engram.homewalk_consent_heads(enrollment_id, revision);


--
-- Name: homewalk_consent_sources homewalk_consent_sources_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_sources
    ADD CONSTRAINT homewalk_consent_sources_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: homewalk_consent_sources homewalk_consent_sources_tenant_id_site_id_evidence_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_sources
    ADD CONSTRAINT homewalk_consent_sources_tenant_id_site_id_evidence_id_fkey FOREIGN KEY (tenant_id, site_id, evidence_id) REFERENCES engram.evidence_objects(tenant_id, site_id, evidence_id);


--
-- Name: homewalk_consent_sources homewalk_consent_sources_tenant_id_site_id_receiver_actor__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_consent_sources
    ADD CONSTRAINT homewalk_consent_sources_tenant_id_site_id_receiver_actor__fkey FOREIGN KEY (tenant_id, site_id, receiver_actor_id, native_session_id, enrollment_id) REFERENCES engram.homewalk_consent_enrollments(tenant_id, site_id, receiver_actor_id, native_session_id, enrollment_id);


--
-- Name: homewalk_external_identities homewalk_external_identities_tenant_id_site_id_declaration_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_external_identities
    ADD CONSTRAINT homewalk_external_identities_tenant_id_site_id_declaration_fkey FOREIGN KEY (tenant_id, site_id, declaration_event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: homewalk_external_identities homewalk_external_identities_tenant_id_site_id_observed_en_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_external_identities
    ADD CONSTRAINT homewalk_external_identities_tenant_id_site_id_observed_en_fkey FOREIGN KEY (tenant_id, site_id, observed_entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: homewalk_identity_evidence homewalk_identity_evidence_tenant_id_site_id_evidence_segm_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_evidence
    ADD CONSTRAINT homewalk_identity_evidence_tenant_id_site_id_evidence_segm_fkey FOREIGN KEY (tenant_id, site_id, evidence_segment_id) REFERENCES engram.evidence_segments(tenant_id, site_id, evidence_segment_id);


--
-- Name: homewalk_identity_evidence homewalk_identity_evidence_tenant_id_site_id_source_event__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_evidence
    ADD CONSTRAINT homewalk_identity_evidence_tenant_id_site_id_source_event__fkey FOREIGN KEY (tenant_id, site_id, source_event_id, reference_ordinal) REFERENCES engram.event_mcap_evidence_references(tenant_id, site_id, event_id, reference_ordinal);


--
-- Name: homewalk_identity_reviews homewalk_identity_reviews_tenant_id_site_id_assessment_eve_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_reviews
    ADD CONSTRAINT homewalk_identity_reviews_tenant_id_site_id_assessment_eve_fkey FOREIGN KEY (tenant_id, site_id, assessment_event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: homewalk_identity_reviews homewalk_identity_reviews_tenant_id_site_id_candidate_batc_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_reviews
    ADD CONSTRAINT homewalk_identity_reviews_tenant_id_site_id_candidate_batc_fkey FOREIGN KEY (tenant_id, site_id, candidate_batch_event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: homewalk_identity_reviews homewalk_identity_reviews_tenant_id_site_id_compensation_s_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_reviews
    ADD CONSTRAINT homewalk_identity_reviews_tenant_id_site_id_compensation_s_fkey FOREIGN KEY (tenant_id, site_id, compensation_split_id) REFERENCES engram.entity_splits(tenant_id, site_id, split_id);


--
-- Name: homewalk_identity_reviews homewalk_identity_reviews_tenant_id_site_id_hypothesis_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_reviews
    ADD CONSTRAINT homewalk_identity_reviews_tenant_id_site_id_hypothesis_id_fkey FOREIGN KEY (tenant_id, site_id, hypothesis_id) REFERENCES engram.identity_hypotheses(tenant_id, site_id, hypothesis_id);


--
-- Name: homewalk_identity_reviews homewalk_identity_reviews_tenant_id_site_id_mapping_event__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_reviews
    ADD CONSTRAINT homewalk_identity_reviews_tenant_id_site_id_mapping_event__fkey FOREIGN KEY (tenant_id, site_id, mapping_event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: homewalk_identity_reviews homewalk_identity_reviews_tenant_id_site_id_purpose_ident_fkey1; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_reviews
    ADD CONSTRAINT homewalk_identity_reviews_tenant_id_site_id_purpose_ident_fkey1 FOREIGN KEY (tenant_id, site_id, purpose, identity_id, supersedes_mapping_event_id) REFERENCES engram.homewalk_identity_reviews(tenant_id, site_id, purpose, identity_id, mapping_event_id);


--
-- Name: homewalk_identity_reviews homewalk_identity_reviews_tenant_id_site_id_purpose_identi_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_reviews
    ADD CONSTRAINT homewalk_identity_reviews_tenant_id_site_id_purpose_identi_fkey FOREIGN KEY (tenant_id, site_id, purpose, identity_id) REFERENCES engram.homewalk_external_identities(tenant_id, site_id, purpose, identity_id);


--
-- Name: homewalk_identity_reviews homewalk_identity_reviews_tenant_id_site_id_resolution_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_reviews
    ADD CONSTRAINT homewalk_identity_reviews_tenant_id_site_id_resolution_id_fkey FOREIGN KEY (tenant_id, site_id, resolution_id) REFERENCES engram.identity_resolution_outcomes(tenant_id, site_id, resolution_id);


--
-- Name: homewalk_identity_reviews homewalk_identity_reviews_tenant_id_site_id_review_event_i_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_identity_reviews
    ADD CONSTRAINT homewalk_identity_reviews_tenant_id_site_id_review_event_i_fkey FOREIGN KEY (tenant_id, site_id, review_event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: homewalk_image_identities homewalk_image_identities_tenant_id_site_id_alias_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_identities
    ADD CONSTRAINT homewalk_image_identities_tenant_id_site_id_alias_id_fkey FOREIGN KEY (tenant_id, site_id, alias_id) REFERENCES engram.entity_aliases(tenant_id, site_id, alias_id);


--
-- Name: homewalk_image_identities homewalk_image_identities_tenant_id_site_id_assertion_even_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_identities
    ADD CONSTRAINT homewalk_image_identities_tenant_id_site_id_assertion_even_fkey FOREIGN KEY (tenant_id, site_id, assertion_event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: homewalk_image_identities homewalk_image_identities_tenant_id_site_id_entity_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_identities
    ADD CONSTRAINT homewalk_image_identities_tenant_id_site_id_entity_id_fkey FOREIGN KEY (tenant_id, site_id, entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: homewalk_image_identities homewalk_image_identities_tenant_id_site_id_evidence_segme_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_identities
    ADD CONSTRAINT homewalk_image_identities_tenant_id_site_id_evidence_segme_fkey FOREIGN KEY (tenant_id, site_id, evidence_segment_id) REFERENCES engram.homewalk_identity_evidence(tenant_id, site_id, evidence_segment_id);


--
-- Name: homewalk_image_identities homewalk_image_identities_tenant_id_site_id_producer_names_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_identities
    ADD CONSTRAINT homewalk_image_identities_tenant_id_site_id_producer_names_fkey FOREIGN KEY (tenant_id, site_id, producer_namespace, purpose, source_import_id) REFERENCES engram.homewalk_imports(tenant_id, site_id, producer_namespace, purpose, import_id);


--
-- Name: homewalk_image_identities homewalk_image_identities_tenant_id_site_id_purpose_source_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_identities
    ADD CONSTRAINT homewalk_image_identities_tenant_id_site_id_purpose_source_fkey FOREIGN KEY (tenant_id, site_id, purpose, source_event_id, reference_ordinal) REFERENCES engram.homewalk_identity_evidence(tenant_id, site_id, purpose, source_event_id, reference_ordinal);


--
-- Name: homewalk_image_teachings homewalk_image_teachings_tenant_id_site_id_assertion_event_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_teachings
    ADD CONSTRAINT homewalk_image_teachings_tenant_id_site_id_assertion_event_fkey FOREIGN KEY (tenant_id, site_id, assertion_event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: homewalk_image_teachings homewalk_image_teachings_tenant_id_site_id_claim_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_teachings
    ADD CONSTRAINT homewalk_image_teachings_tenant_id_site_id_claim_id_fkey FOREIGN KEY (tenant_id, site_id, claim_id) REFERENCES engram.claims(tenant_id, site_id, claim_id);


--
-- Name: homewalk_image_teachings homewalk_image_teachings_tenant_id_site_id_evidence_segmen_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_teachings
    ADD CONSTRAINT homewalk_image_teachings_tenant_id_site_id_evidence_segmen_fkey FOREIGN KEY (tenant_id, site_id, evidence_segment_id) REFERENCES engram.homewalk_identity_evidence(tenant_id, site_id, evidence_segment_id);


--
-- Name: homewalk_image_teachings homewalk_image_teachings_tenant_id_site_id_object_alias_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_teachings
    ADD CONSTRAINT homewalk_image_teachings_tenant_id_site_id_object_alias_id_fkey FOREIGN KEY (tenant_id, site_id, object_alias_id) REFERENCES engram.entity_aliases(tenant_id, site_id, alias_id);


--
-- Name: homewalk_image_teachings homewalk_image_teachings_tenant_id_site_id_object_entity_i_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_teachings
    ADD CONSTRAINT homewalk_image_teachings_tenant_id_site_id_object_entity_i_fkey FOREIGN KEY (tenant_id, site_id, object_entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: homewalk_image_teachings homewalk_image_teachings_tenant_id_site_id_place_alias_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_teachings
    ADD CONSTRAINT homewalk_image_teachings_tenant_id_site_id_place_alias_id_fkey FOREIGN KEY (tenant_id, site_id, place_alias_id) REFERENCES engram.entity_aliases(tenant_id, site_id, alias_id);


--
-- Name: homewalk_image_teachings homewalk_image_teachings_tenant_id_site_id_place_entity_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_teachings
    ADD CONSTRAINT homewalk_image_teachings_tenant_id_site_id_place_entity_id_fkey FOREIGN KEY (tenant_id, site_id, place_entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: homewalk_image_teachings homewalk_image_teachings_tenant_id_site_id_producer_namesp_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_teachings
    ADD CONSTRAINT homewalk_image_teachings_tenant_id_site_id_producer_namesp_fkey FOREIGN KEY (tenant_id, site_id, producer_namespace, purpose, source_import_id) REFERENCES engram.homewalk_imports(tenant_id, site_id, producer_namespace, purpose, import_id);


--
-- Name: homewalk_image_teachings homewalk_image_teachings_tenant_id_site_id_purpose_source__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_image_teachings
    ADD CONSTRAINT homewalk_image_teachings_tenant_id_site_id_purpose_source__fkey FOREIGN KEY (tenant_id, site_id, purpose, source_event_id, reference_ordinal) REFERENCES engram.homewalk_identity_evidence(tenant_id, site_id, purpose, source_event_id, reference_ordinal);


--
-- Name: homewalk_import_keys homewalk_import_keys_tenant_id_site_id_producer_namespace__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_import_keys
    ADD CONSTRAINT homewalk_import_keys_tenant_id_site_id_producer_namespace__fkey FOREIGN KEY (tenant_id, site_id, producer_namespace, purpose, import_id) REFERENCES engram.homewalk_imports(tenant_id, site_id, producer_namespace, purpose, import_id);


--
-- Name: homewalk_import_receipts homewalk_import_receipts_tenant_id_site_id_producer_namesp_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_import_receipts
    ADD CONSTRAINT homewalk_import_receipts_tenant_id_site_id_producer_namesp_fkey FOREIGN KEY (tenant_id, site_id, producer_namespace, purpose, import_id) REFERENCES engram.homewalk_imports(tenant_id, site_id, producer_namespace, purpose, import_id);


--
-- Name: homewalk_imports homewalk_imports_tenant_id_site_id_created_by_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_imports
    ADD CONSTRAINT homewalk_imports_tenant_id_site_id_created_by_actor_id_fkey FOREIGN KEY (tenant_id, site_id, created_by_actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: homewalk_model_bindings homewalk_model_bindings_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_model_bindings
    ADD CONSTRAINT homewalk_model_bindings_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: homewalk_model_bindings homewalk_model_bindings_tenant_id_site_id_proposing_actor__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_model_bindings
    ADD CONSTRAINT homewalk_model_bindings_tenant_id_site_id_proposing_actor__fkey FOREIGN KEY (tenant_id, site_id, proposing_actor_id, proposing_actor_type) REFERENCES engram.actors(tenant_id, site_id, actor_id, actor_type);


--
-- Name: homewalk_model_bindings homewalk_model_bindings_tenant_id_site_id_purpose_profile__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_model_bindings
    ADD CONSTRAINT homewalk_model_bindings_tenant_id_site_id_purpose_profile__fkey FOREIGN KEY (tenant_id, site_id, purpose, profile_sha256) REFERENCES engram.homewalk_model_registrar_profiles(tenant_id, site_id, purpose, profile_sha256);


--
-- Name: homewalk_model_registrar_profiles homewalk_model_registrar_prof_tenant_id_site_id_registrar__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_model_registrar_profiles
    ADD CONSTRAINT homewalk_model_registrar_prof_tenant_id_site_id_registrar__fkey FOREIGN KEY (tenant_id, site_id, registrar_actor_id, registrar_actor_type) REFERENCES engram.actors(tenant_id, site_id, actor_id, actor_type);


--
-- Name: homewalk_source_admissions homewalk_source_admissions_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_source_admissions
    ADD CONSTRAINT homewalk_source_admissions_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: homewalk_source_admissions homewalk_source_admissions_tenant_id_site_id_grant_id_purp_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.homewalk_source_admissions
    ADD CONSTRAINT homewalk_source_admissions_tenant_id_site_id_grant_id_purp_fkey FOREIGN KEY (tenant_id, site_id, grant_id, purpose, profile_sha256, producer_namespace) REFERENCES engram.homewalk_capability_grants(tenant_id, site_id, grant_id, purpose, profile_sha256, producer_namespace);


--
-- Name: hub_evidence_durability_receipts hub_evidence_durability_rece_tenant_id_site_id_robot_id_r_fkey1; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_evidence_durability_receipts
    ADD CONSTRAINT hub_evidence_durability_rece_tenant_id_site_id_robot_id_r_fkey1 FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, ticket_id, evidence_id, object_digest, durable_bytes, verified_object_version) REFERENCES engram.hub_evidence_upload_observations(tenant_id, site_id, robot_id, robot_boot_id, ticket_id, evidence_id, evidence_sha256, uploaded_bytes, object_version);


--
-- Name: hub_evidence_durability_receipts hub_evidence_durability_recei_tenant_id_site_id_robot_id_r_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_evidence_durability_receipts
    ADD CONSTRAINT hub_evidence_durability_recei_tenant_id_site_id_robot_id_r_fkey FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, applied_session_epoch, applied_session_id) REFERENCES engram.hub_sync_sessions(tenant_id, site_id, robot_id, robot_boot_id, session_epoch, session_id);


--
-- Name: hub_evidence_upload_observations hub_evidence_upload_observati_tenant_id_site_id_robot_id_r_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_evidence_upload_observations
    ADD CONSTRAINT hub_evidence_upload_observati_tenant_id_site_id_robot_id_r_fkey FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, ticket_id, evidence_id, evidence_sha256, uploaded_bytes) REFERENCES engram.hub_evidence_upload_tickets(tenant_id, site_id, robot_id, robot_boot_id, ticket_id, evidence_id, evidence_sha256, evidence_byte_size);


--
-- Name: hub_evidence_upload_tickets hub_evidence_upload_tickets_tenant_id_site_id_evidence_id__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_evidence_upload_tickets
    ADD CONSTRAINT hub_evidence_upload_tickets_tenant_id_site_id_evidence_id__fkey FOREIGN KEY (tenant_id, site_id, evidence_id, evidence_kind, evidence_byte_size, evidence_sha256) REFERENCES engram.evidence_objects(tenant_id, site_id, evidence_id, kind, byte_size, sha256);


--
-- Name: hub_evidence_upload_tickets hub_evidence_upload_tickets_tenant_id_site_id_robot_id_rob_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_evidence_upload_tickets
    ADD CONSTRAINT hub_evidence_upload_tickets_tenant_id_site_id_robot_id_rob_fkey FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, applied_session_epoch, applied_session_id) REFERENCES engram.hub_sync_sessions(tenant_id, site_id, robot_id, robot_boot_id, session_epoch, session_id);


--
-- Name: hub_sync_checkpoints hub_sync_checkpoints_tenant_id_site_id_robot_id_robot_boo_fkey1; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_checkpoints
    ADD CONSTRAINT hub_sync_checkpoints_tenant_id_site_id_robot_id_robot_boo_fkey1 FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, operation_message_id) REFERENCES engram.hub_sync_operations(tenant_id, site_id, robot_id, robot_boot_id, message_id) DEFERRABLE INITIALLY DEFERRED;


--
-- Name: hub_sync_checkpoints hub_sync_checkpoints_tenant_id_site_id_robot_id_robot_boot_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_checkpoints
    ADD CONSTRAINT hub_sync_checkpoints_tenant_id_site_id_robot_id_robot_boot_fkey FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, created_by_session_epoch, created_by_session_id) REFERENCES engram.hub_sync_sessions(tenant_id, site_id, robot_id, robot_boot_id, session_epoch, session_id);


--
-- Name: hub_sync_event_results hub_sync_event_results_tenant_id_site_id_durable_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_event_results
    ADD CONSTRAINT hub_sync_event_results_tenant_id_site_id_durable_event_id_fkey FOREIGN KEY (tenant_id, site_id, durable_event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: hub_sync_event_results hub_sync_event_results_tenant_id_site_id_robot_id_robot_b_fkey1; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_event_results
    ADD CONSTRAINT hub_sync_event_results_tenant_id_site_id_robot_id_robot_b_fkey1 FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, source_sequence, durable_event_id) REFERENCES engram.events(tenant_id, site_id, robot_id, robot_boot_id, source_sequence, event_id);


--
-- Name: hub_sync_event_results hub_sync_event_results_tenant_id_site_id_robot_id_robot_bo_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_event_results
    ADD CONSTRAINT hub_sync_event_results_tenant_id_site_id_robot_id_robot_bo_fkey FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, message_id) REFERENCES engram.hub_sync_operations(tenant_id, site_id, robot_id, robot_boot_id, message_id) DEFERRABLE INITIALLY DEFERRED;


--
-- Name: hub_sync_heads hub_sync_heads_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_heads
    ADD CONSTRAINT hub_sync_heads_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: hub_sync_heads hub_sync_heads_tenant_id_site_id_robot_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_heads
    ADD CONSTRAINT hub_sync_heads_tenant_id_site_id_robot_id_fkey FOREIGN KEY (tenant_id, site_id, robot_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: hub_sync_operations hub_sync_operations_tenant_id_site_id_robot_id_robot_boot__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_operations
    ADD CONSTRAINT hub_sync_operations_tenant_id_site_id_robot_id_robot_boot__fkey FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, applied_session_epoch, applied_session_id) REFERENCES engram.hub_sync_sessions(tenant_id, site_id, robot_id, robot_boot_id, session_epoch, session_id);


--
-- Name: hub_sync_operations hub_sync_operations_tenant_id_site_id_robot_id_robot_boot_fkey1; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_operations
    ADD CONSTRAINT hub_sync_operations_tenant_id_site_id_robot_id_robot_boot_fkey1 FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, committed_cursor_token) REFERENCES engram.hub_sync_checkpoints(tenant_id, site_id, robot_id, robot_boot_id, cursor_token);


--
-- Name: hub_sync_runtime_observations hub_sync_runtime_observations_tenant_id_site_id_robot_id_r_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_runtime_observations
    ADD CONSTRAINT hub_sync_runtime_observations_tenant_id_site_id_robot_id_r_fkey FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, session_epoch, session_id) REFERENCES engram.hub_sync_sessions(tenant_id, site_id, robot_id, robot_boot_id, session_epoch, session_id);


--
-- Name: hub_sync_sessions hub_sync_sessions_tenant_id_site_id_robot_id_robot_boot_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.hub_sync_sessions
    ADD CONSTRAINT hub_sync_sessions_tenant_id_site_id_robot_id_robot_boot_id_fkey FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id) REFERENCES engram.hub_sync_heads(tenant_id, site_id, robot_id, robot_boot_id);


--
-- Name: identity_hypotheses identity_hypotheses_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_hypotheses
    ADD CONSTRAINT identity_hypotheses_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: identity_hypotheses identity_hypotheses_tenant_id_site_id_observation_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_hypotheses
    ADD CONSTRAINT identity_hypotheses_tenant_id_site_id_observation_event_id_fkey FOREIGN KEY (tenant_id, site_id, observation_event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: identity_hypotheses identity_hypotheses_tenant_id_site_id_observed_entity_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_hypotheses
    ADD CONSTRAINT identity_hypotheses_tenant_id_site_id_observed_entity_id_fkey FOREIGN KEY (tenant_id, site_id, observed_entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: identity_hypotheses identity_hypotheses_tenant_id_site_id_proposed_by_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_hypotheses
    ADD CONSTRAINT identity_hypotheses_tenant_id_site_id_proposed_by_actor_id_fkey FOREIGN KEY (tenant_id, site_id, proposed_by_actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: identity_hypothesis_candidates identity_hypothesis_candidate_tenant_id_site_id_candidate__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_hypothesis_candidates
    ADD CONSTRAINT identity_hypothesis_candidate_tenant_id_site_id_candidate__fkey FOREIGN KEY (tenant_id, site_id, candidate_entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: identity_hypothesis_candidates identity_hypothesis_candidate_tenant_id_site_id_hypothesis_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_hypothesis_candidates
    ADD CONSTRAINT identity_hypothesis_candidate_tenant_id_site_id_hypothesis_fkey FOREIGN KEY (tenant_id, site_id, hypothesis_id) REFERENCES engram.identity_hypotheses(tenant_id, site_id, hypothesis_id);


--
-- Name: identity_hypothesis_evidence_segments identity_hypothesis_evidence__tenant_id_site_id_evidence_s_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_hypothesis_evidence_segments
    ADD CONSTRAINT identity_hypothesis_evidence__tenant_id_site_id_evidence_s_fkey FOREIGN KEY (tenant_id, site_id, evidence_segment_id) REFERENCES engram.evidence_segments(tenant_id, site_id, evidence_segment_id);


--
-- Name: identity_hypothesis_evidence_segments identity_hypothesis_evidence__tenant_id_site_id_hypothesis_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_hypothesis_evidence_segments
    ADD CONSTRAINT identity_hypothesis_evidence__tenant_id_site_id_hypothesis_fkey FOREIGN KEY (tenant_id, site_id, hypothesis_id) REFERENCES engram.identity_hypotheses(tenant_id, site_id, hypothesis_id);


--
-- Name: identity_resolution_outcomes identity_resolution_merge_fk; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_resolution_outcomes
    ADD CONSTRAINT identity_resolution_merge_fk FOREIGN KEY (tenant_id, site_id, merge_id) REFERENCES engram.entity_merges(tenant_id, site_id, merge_id) DEFERRABLE INITIALLY DEFERRED;


--
-- Name: identity_resolution_outcomes identity_resolution_outcomes_tenant_id_site_id_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_resolution_outcomes
    ADD CONSTRAINT identity_resolution_outcomes_tenant_id_site_id_actor_id_fkey FOREIGN KEY (tenant_id, site_id, actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: identity_resolution_outcomes identity_resolution_outcomes_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_resolution_outcomes
    ADD CONSTRAINT identity_resolution_outcomes_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: identity_resolution_outcomes identity_resolution_outcomes_tenant_id_site_id_hypothesis__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_resolution_outcomes
    ADD CONSTRAINT identity_resolution_outcomes_tenant_id_site_id_hypothesis__fkey FOREIGN KEY (tenant_id, site_id, hypothesis_id) REFERENCES engram.identity_hypotheses(tenant_id, site_id, hypothesis_id);


--
-- Name: identity_resolution_outcomes identity_resolution_outcomes_tenant_id_site_id_resolution__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_resolution_outcomes
    ADD CONSTRAINT identity_resolution_outcomes_tenant_id_site_id_resolution__fkey FOREIGN KEY (tenant_id, site_id, resolution_event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: identity_resolution_outcomes identity_resolution_outcomes_tenant_id_site_id_selected_en_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.identity_resolution_outcomes
    ADD CONSTRAINT identity_resolution_outcomes_tenant_id_site_id_selected_en_fkey FOREIGN KEY (tenant_id, site_id, selected_entity_id) REFERENCES engram.entities(tenant_id, site_id, entity_id);


--
-- Name: mcap_catalogs mcap_catalogs_tenant_id_site_id_evidence_id_evidence_kind__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.mcap_catalogs
    ADD CONSTRAINT mcap_catalogs_tenant_id_site_id_evidence_id_evidence_kind__fkey FOREIGN KEY (tenant_id, site_id, evidence_id, evidence_kind, file_bytes, content_sha256) REFERENCES engram.evidence_objects(tenant_id, site_id, evidence_id, kind, byte_size, sha256);


--
-- Name: mcap_channels mcap_channels_tenant_id_site_id_evidence_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.mcap_channels
    ADD CONSTRAINT mcap_channels_tenant_id_site_id_evidence_id_fkey FOREIGN KEY (tenant_id, site_id, evidence_id) REFERENCES engram.mcap_catalogs(tenant_id, site_id, evidence_id);


--
-- Name: mcap_channels mcap_channels_tenant_id_site_id_evidence_id_schema_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.mcap_channels
    ADD CONSTRAINT mcap_channels_tenant_id_site_id_evidence_id_schema_id_fkey FOREIGN KEY (tenant_id, site_id, evidence_id, schema_id) REFERENCES engram.mcap_schemas(tenant_id, site_id, evidence_id, schema_id);


--
-- Name: mcap_messages mcap_messages_tenant_id_site_id_evidence_id_channel_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.mcap_messages
    ADD CONSTRAINT mcap_messages_tenant_id_site_id_evidence_id_channel_id_fkey FOREIGN KEY (tenant_id, site_id, evidence_id, channel_id) REFERENCES engram.mcap_channels(tenant_id, site_id, evidence_id, channel_id);


--
-- Name: mcap_metadata_records mcap_metadata_records_tenant_id_site_id_evidence_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.mcap_metadata_records
    ADD CONSTRAINT mcap_metadata_records_tenant_id_site_id_evidence_id_fkey FOREIGN KEY (tenant_id, site_id, evidence_id) REFERENCES engram.mcap_catalogs(tenant_id, site_id, evidence_id);


--
-- Name: mcap_schemas mcap_schemas_tenant_id_site_id_evidence_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.mcap_schemas
    ADD CONSTRAINT mcap_schemas_tenant_id_site_id_evidence_id_fkey FOREIGN KEY (tenant_id, site_id, evidence_id) REFERENCES engram.mcap_catalogs(tenant_id, site_id, evidence_id);


--
-- Name: memory_correction_audit memory_correction_audit_controller_fk; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.memory_correction_audit
    ADD CONSTRAINT memory_correction_audit_controller_fk FOREIGN KEY (controller_grant_id) REFERENCES engram.homewalk_capability_grants(grant_id);


--
-- Name: memory_correction_audit memory_correction_audit_image_root_fk; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.memory_correction_audit
    ADD CONSTRAINT memory_correction_audit_image_root_fk FOREIGN KEY (tenant_id, site_id, image_root_claim_id) REFERENCES engram.homewalk_image_teachings(tenant_id, site_id, claim_id);


--
-- Name: memory_correction_audit memory_correction_audit_tenant_id_site_id_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.memory_correction_audit
    ADD CONSTRAINT memory_correction_audit_tenant_id_site_id_actor_id_fkey FOREIGN KEY (tenant_id, site_id, actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: memory_correction_audit memory_correction_audit_tenant_id_site_id_correction_event_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.memory_correction_audit
    ADD CONSTRAINT memory_correction_audit_tenant_id_site_id_correction_event_fkey FOREIGN KEY (tenant_id, site_id, correction_event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: memory_correction_audit memory_correction_audit_tenant_id_site_id_new_claim_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.memory_correction_audit
    ADD CONSTRAINT memory_correction_audit_tenant_id_site_id_new_claim_id_fkey FOREIGN KEY (tenant_id, site_id, new_claim_id) REFERENCES engram.claims(tenant_id, site_id, claim_id);


--
-- Name: memory_correction_audit memory_correction_audit_tenant_id_site_id_target_claim_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.memory_correction_audit
    ADD CONSTRAINT memory_correction_audit_tenant_id_site_id_target_claim_id_fkey FOREIGN KEY (tenant_id, site_id, target_claim_id) REFERENCES engram.claims(tenant_id, site_id, claim_id);


--
-- Name: procedure_assessment_access_receipts procedure_assessment_access_r_tenant_id_site_id_execution__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_assessment_access_receipts
    ADD CONSTRAINT procedure_assessment_access_r_tenant_id_site_id_execution__fkey FOREIGN KEY (tenant_id, site_id, execution_id, assessment_id) REFERENCES engram.procedure_run_assessments(tenant_id, site_id, execution_id, assessment_id);


--
-- Name: procedure_demonstrations procedure_demonstrations_tenant_id_site_id_evidence_segmen_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_demonstrations
    ADD CONSTRAINT procedure_demonstrations_tenant_id_site_id_evidence_segmen_fkey FOREIGN KEY (tenant_id, site_id, evidence_segment_id) REFERENCES engram.evidence_segments(tenant_id, site_id, evidence_segment_id);


--
-- Name: procedure_demonstrations procedure_demonstrations_tenant_id_site_id_procedure_id_pr_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_demonstrations
    ADD CONSTRAINT procedure_demonstrations_tenant_id_site_id_procedure_id_pr_fkey FOREIGN KEY (tenant_id, site_id, procedure_id, procedure_version) REFERENCES engram.procedures(tenant_id, site_id, procedure_id, version);


--
-- Name: procedure_run_assessments procedure_run_assessments_tenant_id_site_id_assessed_by_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_assessments
    ADD CONSTRAINT procedure_run_assessments_tenant_id_site_id_assessed_by_fkey FOREIGN KEY (tenant_id, site_id, assessed_by) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: procedure_run_assessments procedure_run_assessments_tenant_id_site_id_execution_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_assessments
    ADD CONSTRAINT procedure_run_assessments_tenant_id_site_id_execution_id_fkey FOREIGN KEY (tenant_id, site_id, execution_id) REFERENCES engram.procedure_run_receipts(tenant_id, site_id, execution_id);


--
-- Name: procedure_run_cancel_requests procedure_run_cancel_requests_tenant_id_site_id_execution__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_cancel_requests
    ADD CONSTRAINT procedure_run_cancel_requests_tenant_id_site_id_execution__fkey FOREIGN KEY (tenant_id, site_id, execution_id) REFERENCES engram.procedure_run_reservations(tenant_id, site_id, execution_id);


--
-- Name: procedure_run_cancel_requests procedure_run_cancel_requests_tenant_id_site_id_requested__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_cancel_requests
    ADD CONSTRAINT procedure_run_cancel_requests_tenant_id_site_id_requested__fkey FOREIGN KEY (tenant_id, site_id, requested_by) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: procedure_run_receipts procedure_run_receipts_tenant_id_site_id_action_outcome_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_receipts
    ADD CONSTRAINT procedure_run_receipts_tenant_id_site_id_action_outcome_id_fkey FOREIGN KEY (tenant_id, site_id, action_outcome_id) REFERENCES engram.action_outcomes(tenant_id, site_id, action_outcome_id);


--
-- Name: procedure_run_receipts procedure_run_receipts_tenant_id_site_id_execution_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_receipts
    ADD CONSTRAINT procedure_run_receipts_tenant_id_site_id_execution_id_fkey FOREIGN KEY (tenant_id, site_id, execution_id) REFERENCES engram.procedure_run_reservations(tenant_id, site_id, execution_id);


--
-- Name: procedure_run_reservations procedure_run_reservations_tenant_id_site_id_action_propos_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_run_reservations
    ADD CONSTRAINT procedure_run_reservations_tenant_id_site_id_action_propos_fkey FOREIGN KEY (tenant_id, site_id, action_proposal_id, decision_id) REFERENCES engram.authorization_decisions(tenant_id, site_id, action_proposal_id, decision_id);


--
-- Name: procedure_source_outcomes procedure_source_outcomes_tenant_id_site_id_action_outcome_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_source_outcomes
    ADD CONSTRAINT procedure_source_outcomes_tenant_id_site_id_action_outcome_fkey FOREIGN KEY (tenant_id, site_id, action_outcome_id) REFERENCES engram.action_outcomes(tenant_id, site_id, action_outcome_id);


--
-- Name: procedure_source_outcomes procedure_source_outcomes_tenant_id_site_id_procedure_id_p_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedure_source_outcomes
    ADD CONSTRAINT procedure_source_outcomes_tenant_id_site_id_procedure_id_p_fkey FOREIGN KEY (tenant_id, site_id, procedure_id, procedure_version) REFERENCES engram.procedures(tenant_id, site_id, procedure_id, version);


--
-- Name: procedures procedures_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedures
    ADD CONSTRAINT procedures_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: procedures procedures_tenant_id_site_id_source_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.procedures
    ADD CONSTRAINT procedures_tenant_id_site_id_source_event_id_fkey FOREIGN KEY (tenant_id, site_id, source_event_id) REFERENCES engram.events(tenant_id, site_id, event_id);


--
-- Name: robot_manifest_activations robot_manifest_activations_tenant_id_site_id_activated_by__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.robot_manifest_activations
    ADD CONSTRAINT robot_manifest_activations_tenant_id_site_id_activated_by__fkey FOREIGN KEY (tenant_id, site_id, activated_by_actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: robot_manifest_activations robot_manifest_activations_tenant_id_site_id_robot_id_mani_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.robot_manifest_activations
    ADD CONSTRAINT robot_manifest_activations_tenant_id_site_id_robot_id_mani_fkey FOREIGN KEY (tenant_id, site_id, robot_id, manifest_version) REFERENCES engram.robot_manifest_versions(tenant_id, site_id, robot_id, manifest_version);


--
-- Name: robot_manifest_active robot_manifest_active_tenant_id_site_id_activated_by_actor_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.robot_manifest_active
    ADD CONSTRAINT robot_manifest_active_tenant_id_site_id_activated_by_actor_fkey FOREIGN KEY (tenant_id, site_id, activated_by_actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: robot_manifest_active robot_manifest_active_tenant_id_site_id_robot_id_active_ma_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.robot_manifest_active
    ADD CONSTRAINT robot_manifest_active_tenant_id_site_id_robot_id_active_ma_fkey FOREIGN KEY (tenant_id, site_id, robot_id, active_manifest_version) REFERENCES engram.robot_manifest_versions(tenant_id, site_id, robot_id, manifest_version);


--
-- Name: robot_manifest_versions robot_manifest_versions_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.robot_manifest_versions
    ADD CONSTRAINT robot_manifest_versions_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: robot_manifest_versions robot_manifest_versions_tenant_id_site_id_registered_by_ac_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.robot_manifest_versions
    ADD CONSTRAINT robot_manifest_versions_tenant_id_site_id_registered_by_ac_fkey FOREIGN KEY (tenant_id, site_id, registered_by_actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: robot_manifest_versions robot_manifest_versions_tenant_id_site_id_robot_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.robot_manifest_versions
    ADD CONSTRAINT robot_manifest_versions_tenant_id_site_id_robot_id_fkey FOREIGN KEY (tenant_id, site_id, robot_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: site_event_local_policy site_event_local_policy_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.site_event_local_policy
    ADD CONSTRAINT site_event_local_policy_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: sites sites_tenant_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sites
    ADD CONSTRAINT sites_tenant_id_fkey FOREIGN KEY (tenant_id) REFERENCES engram.tenants(tenant_id);


--
-- Name: swarm_command_outbox swarm_command_outbox_tenant_id_site_id_purpose_mission_id__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_command_outbox
    ADD CONSTRAINT swarm_command_outbox_tenant_id_site_id_purpose_mission_id__fkey FOREIGN KEY (tenant_id, site_id, purpose, mission_id, execution_id) REFERENCES engram.swarm_execution_requests(tenant_id, site_id, purpose, mission_id, execution_id);


--
-- Name: swarm_execution_policies swarm_execution_policies_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_policies
    ADD CONSTRAINT swarm_execution_policies_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: swarm_execution_policies swarm_execution_policies_tenant_id_site_id_purpose_mission_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_policies
    ADD CONSTRAINT swarm_execution_policies_tenant_id_site_id_purpose_mission_fkey FOREIGN KEY (tenant_id, site_id, purpose, mission_id) REFERENCES engram.swarm_missions(tenant_id, site_id, purpose, mission_id);


--
-- Name: swarm_execution_profiles swarm_execution_profiles_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_profiles
    ADD CONSTRAINT swarm_execution_profiles_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: swarm_execution_profiles swarm_execution_profiles_tenant_id_site_id_purpose_mission_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_profiles
    ADD CONSTRAINT swarm_execution_profiles_tenant_id_site_id_purpose_mission_fkey FOREIGN KEY (tenant_id, site_id, purpose, mission_id) REFERENCES engram.swarm_missions(tenant_id, site_id, purpose, mission_id);


--
-- Name: swarm_execution_reports swarm_execution_reports_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_reports
    ADD CONSTRAINT swarm_execution_reports_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: swarm_execution_reports swarm_execution_reports_tenant_id_site_id_purpose_mission__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_reports
    ADD CONSTRAINT swarm_execution_reports_tenant_id_site_id_purpose_mission__fkey FOREIGN KEY (tenant_id, site_id, purpose, mission_id, execution_id) REFERENCES engram.swarm_execution_requests(tenant_id, site_id, purpose, mission_id, execution_id);


--
-- Name: swarm_execution_requests swarm_execution_requests_tenant_id_site_id_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_requests
    ADD CONSTRAINT swarm_execution_requests_tenant_id_site_id_actor_id_fkey FOREIGN KEY (tenant_id, site_id, actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: swarm_execution_requests swarm_execution_requests_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_requests
    ADD CONSTRAINT swarm_execution_requests_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: swarm_execution_requests swarm_execution_requests_tenant_id_site_id_proposal_id_dec_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_requests
    ADD CONSTRAINT swarm_execution_requests_tenant_id_site_id_proposal_id_dec_fkey FOREIGN KEY (tenant_id, site_id, proposal_id, decision_id) REFERENCES engram.authorization_decisions(tenant_id, site_id, action_proposal_id, decision_id);


--
-- Name: swarm_execution_requests swarm_execution_requests_tenant_id_site_id_purpose_mission_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_requests
    ADD CONSTRAINT swarm_execution_requests_tenant_id_site_id_purpose_mission_fkey FOREIGN KEY (tenant_id, site_id, purpose, mission_id) REFERENCES engram.swarm_missions(tenant_id, site_id, purpose, mission_id);


--
-- Name: swarm_execution_requests swarm_execution_requests_tenant_id_site_id_robot_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_requests
    ADD CONSTRAINT swarm_execution_requests_tenant_id_site_id_robot_id_fkey FOREIGN KEY (tenant_id, site_id, robot_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: swarm_execution_verifications swarm_execution_verifications_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_verifications
    ADD CONSTRAINT swarm_execution_verifications_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: swarm_execution_verifications swarm_execution_verifications_tenant_id_site_id_outcome_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_verifications
    ADD CONSTRAINT swarm_execution_verifications_tenant_id_site_id_outcome_id_fkey FOREIGN KEY (tenant_id, site_id, outcome_id) REFERENCES engram.action_outcomes(tenant_id, site_id, action_outcome_id);


--
-- Name: swarm_execution_verifications swarm_execution_verifications_tenant_id_site_id_purpose_mi_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_execution_verifications
    ADD CONSTRAINT swarm_execution_verifications_tenant_id_site_id_purpose_mi_fkey FOREIGN KEY (tenant_id, site_id, purpose, mission_id, execution_id) REFERENCES engram.swarm_execution_requests(tenant_id, site_id, purpose, mission_id, execution_id);


--
-- Name: swarm_mission_history swarm_mission_history_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_mission_history
    ADD CONSTRAINT swarm_mission_history_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: swarm_mission_history swarm_mission_history_tenant_id_site_id_purpose_mission_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_mission_history
    ADD CONSTRAINT swarm_mission_history_tenant_id_site_id_purpose_mission_id_fkey FOREIGN KEY (tenant_id, site_id, purpose, mission_id) REFERENCES engram.swarm_missions(tenant_id, site_id, purpose, mission_id);


--
-- Name: swarm_missions swarm_missions_tenant_id_site_id_created_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_missions
    ADD CONSTRAINT swarm_missions_tenant_id_site_id_created_event_id_fkey FOREIGN KEY (tenant_id, site_id, created_event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: swarm_missions swarm_missions_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_missions
    ADD CONSTRAINT swarm_missions_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: swarm_missions swarm_missions_tenant_id_site_id_last_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_missions
    ADD CONSTRAINT swarm_missions_tenant_id_site_id_last_event_id_fkey FOREIGN KEY (tenant_id, site_id, last_event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: swarm_missions swarm_missions_tenant_id_site_id_operator_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_missions
    ADD CONSTRAINT swarm_missions_tenant_id_site_id_operator_actor_id_fkey FOREIGN KEY (tenant_id, site_id, operator_actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: swarm_missions swarm_missions_tenant_id_site_id_supervisor_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_missions
    ADD CONSTRAINT swarm_missions_tenant_id_site_id_supervisor_actor_id_fkey FOREIGN KEY (tenant_id, site_id, supervisor_actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: swarm_observations swarm_observations_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_observations
    ADD CONSTRAINT swarm_observations_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: swarm_observations swarm_observations_tenant_id_site_id_evidence_segment_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_observations
    ADD CONSTRAINT swarm_observations_tenant_id_site_id_evidence_segment_id_fkey FOREIGN KEY (tenant_id, site_id, evidence_segment_id) REFERENCES engram.evidence_segments(tenant_id, site_id, evidence_segment_id);


--
-- Name: swarm_observations swarm_observations_tenant_id_site_id_purpose_mission_id_ex_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_observations
    ADD CONSTRAINT swarm_observations_tenant_id_site_id_purpose_mission_id_ex_fkey FOREIGN KEY (tenant_id, site_id, purpose, mission_id, execution_id) REFERENCES engram.swarm_execution_requests(tenant_id, site_id, purpose, mission_id, execution_id);


--
-- Name: swarm_observations swarm_observations_tenant_id_site_id_purpose_mission_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_observations
    ADD CONSTRAINT swarm_observations_tenant_id_site_id_purpose_mission_id_fkey FOREIGN KEY (tenant_id, site_id, purpose, mission_id) REFERENCES engram.swarm_missions(tenant_id, site_id, purpose, mission_id);


--
-- Name: swarm_observations swarm_observations_tenant_id_site_id_robot_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_observations
    ADD CONSTRAINT swarm_observations_tenant_id_site_id_robot_id_fkey FOREIGN KEY (tenant_id, site_id, robot_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: swarm_operations swarm_operations_tenant_id_site_id_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_operations
    ADD CONSTRAINT swarm_operations_tenant_id_site_id_actor_id_fkey FOREIGN KEY (tenant_id, site_id, actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: swarm_operations swarm_operations_tenant_id_site_id_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_operations
    ADD CONSTRAINT swarm_operations_tenant_id_site_id_event_id_fkey FOREIGN KEY (tenant_id, site_id, event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: swarm_operations swarm_operations_tenant_id_site_id_purpose_mission_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_operations
    ADD CONSTRAINT swarm_operations_tenant_id_site_id_purpose_mission_id_fkey FOREIGN KEY (tenant_id, site_id, purpose, mission_id) REFERENCES engram.swarm_missions(tenant_id, site_id, purpose, mission_id);


--
-- Name: swarm_resources swarm_resources_tenant_id_site_id_last_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_resources
    ADD CONSTRAINT swarm_resources_tenant_id_site_id_last_event_id_fkey FOREIGN KEY (tenant_id, site_id, last_event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: swarm_resources swarm_resources_tenant_id_site_id_purpose_mission_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_resources
    ADD CONSTRAINT swarm_resources_tenant_id_site_id_purpose_mission_id_fkey FOREIGN KEY (tenant_id, site_id, purpose, mission_id) REFERENCES engram.swarm_missions(tenant_id, site_id, purpose, mission_id);


--
-- Name: swarm_resources swarm_resources_tenant_id_site_id_purpose_mission_id_task__fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_resources
    ADD CONSTRAINT swarm_resources_tenant_id_site_id_purpose_mission_id_task__fkey FOREIGN KEY (tenant_id, site_id, purpose, mission_id, task_name) REFERENCES engram.swarm_tasks(tenant_id, site_id, purpose, mission_id, task_name);


--
-- Name: swarm_robots swarm_robots_tenant_id_site_id_last_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_robots
    ADD CONSTRAINT swarm_robots_tenant_id_site_id_last_event_id_fkey FOREIGN KEY (tenant_id, site_id, last_event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: swarm_robots swarm_robots_tenant_id_site_id_purpose_mission_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_robots
    ADD CONSTRAINT swarm_robots_tenant_id_site_id_purpose_mission_id_fkey FOREIGN KEY (tenant_id, site_id, purpose, mission_id) REFERENCES engram.swarm_missions(tenant_id, site_id, purpose, mission_id);


--
-- Name: swarm_robots swarm_robots_tenant_id_site_id_robot_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_robots
    ADD CONSTRAINT swarm_robots_tenant_id_site_id_robot_id_fkey FOREIGN KEY (tenant_id, site_id, robot_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: swarm_tasks swarm_tasks_tenant_id_site_id_last_event_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_tasks
    ADD CONSTRAINT swarm_tasks_tenant_id_site_id_last_event_id_fkey FOREIGN KEY (tenant_id, site_id, last_event_id) REFERENCES engram.event_admission_records(tenant_id, site_id, event_id);


--
-- Name: swarm_tasks swarm_tasks_tenant_id_site_id_purpose_mission_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_tasks
    ADD CONSTRAINT swarm_tasks_tenant_id_site_id_purpose_mission_id_fkey FOREIGN KEY (tenant_id, site_id, purpose, mission_id) REFERENCES engram.swarm_missions(tenant_id, site_id, purpose, mission_id);


--
-- Name: swarm_tasks swarm_tasks_tenant_id_site_id_robot_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.swarm_tasks
    ADD CONSTRAINT swarm_tasks_tenant_id_site_id_robot_id_fkey FOREIGN KEY (tenant_id, site_id, robot_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: sync_control_audit_events sync_control_audit_events_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_audit_events
    ADD CONSTRAINT sync_control_audit_events_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: sync_control_audit_events sync_control_audit_events_tenant_id_site_id_requested_by_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_audit_events
    ADD CONSTRAINT sync_control_audit_events_tenant_id_site_id_requested_by_fkey FOREIGN KEY (tenant_id, site_id, requested_by) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: sync_control_audit_events sync_control_audit_events_tenant_id_site_id_robot_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_audit_events
    ADD CONSTRAINT sync_control_audit_events_tenant_id_site_id_robot_id_fkey FOREIGN KEY (tenant_id, site_id, robot_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: sync_control_audit_events sync_control_audit_events_tenant_id_site_id_robot_id_robot_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_audit_events
    ADD CONSTRAINT sync_control_audit_events_tenant_id_site_id_robot_id_robot_fkey FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id) REFERENCES engram.hub_sync_heads(tenant_id, site_id, robot_id, robot_boot_id);


--
-- Name: sync_control_outcomes sync_control_outcomes_tenant_id_site_id_robot_id_robot_bo_fkey1; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_outcomes
    ADD CONSTRAINT sync_control_outcomes_tenant_id_site_id_robot_id_robot_bo_fkey1 FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, session_epoch, session_id) REFERENCES engram.hub_sync_sessions(tenant_id, site_id, robot_id, robot_boot_id, session_epoch, session_id);


--
-- Name: sync_control_outcomes sync_control_outcomes_tenant_id_site_id_robot_id_robot_boo_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_outcomes
    ADD CONSTRAINT sync_control_outcomes_tenant_id_site_id_robot_id_robot_boo_fkey FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, control_request_id, trace_id, purpose) REFERENCES engram.sync_control_requests(tenant_id, site_id, robot_id, robot_boot_id, control_request_id, trace_id, purpose);


--
-- Name: sync_control_requests sync_control_requests_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_requests
    ADD CONSTRAINT sync_control_requests_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


--
-- Name: sync_control_requests sync_control_requests_tenant_id_site_id_requested_by_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_requests
    ADD CONSTRAINT sync_control_requests_tenant_id_site_id_requested_by_fkey FOREIGN KEY (tenant_id, site_id, requested_by) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: sync_control_requests sync_control_requests_tenant_id_site_id_robot_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_requests
    ADD CONSTRAINT sync_control_requests_tenant_id_site_id_robot_id_fkey FOREIGN KEY (tenant_id, site_id, robot_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


--
-- Name: sync_control_requests sync_control_requests_tenant_id_site_id_robot_id_robot_bo_fkey1; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_requests
    ADD CONSTRAINT sync_control_requests_tenant_id_site_id_robot_id_robot_bo_fkey1 FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, control_request_id, audit_event_id, trace_id, purpose, canonical_request_hash) REFERENCES engram.sync_control_audit_events(tenant_id, site_id, robot_id, robot_boot_id, control_request_id, audit_event_id, trace_id, purpose, canonical_request_hash);


--
-- Name: sync_control_requests sync_control_requests_tenant_id_site_id_robot_id_robot_boo_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.sync_control_requests
    ADD CONSTRAINT sync_control_requests_tenant_id_site_id_robot_id_robot_boo_fkey FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id) REFERENCES engram.hub_sync_heads(tenant_id, site_id, robot_id, robot_boot_id);


--
-- Name: action_outcome_evidence; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.action_outcome_evidence ENABLE ROW LEVEL SECURITY;

--
-- Name: action_outcomes; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.action_outcomes ENABLE ROW LEVEL SECURITY;

--
-- Name: action_proposal_beliefs; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.action_proposal_beliefs ENABLE ROW LEVEL SECURITY;

--
-- Name: action_proposal_claims; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.action_proposal_claims ENABLE ROW LEVEL SECURITY;

--
-- Name: action_proposals; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.action_proposals ENABLE ROW LEVEL SECURITY;

--
-- Name: actors; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.actors ENABLE ROW LEVEL SECURITY;

--
-- Name: audit_events; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.audit_events ENABLE ROW LEVEL SECURITY;

--
-- Name: authorization_decisions; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.authorization_decisions ENABLE ROW LEVEL SECURITY;

--
-- Name: belief_current_claim_edges; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_current_claim_edges ENABLE ROW LEVEL SECURITY;

--
-- Name: belief_current_claims; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_current_claims ENABLE ROW LEVEL SECURITY;

--
-- Name: belief_current_unresolved_claims; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_current_unresolved_claims ENABLE ROW LEVEL SECURITY;

--
-- Name: belief_history; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_history ENABLE ROW LEVEL SECURITY;

--
-- Name: belief_history_claim_edges; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_history_claim_edges ENABLE ROW LEVEL SECURITY;

--
-- Name: belief_history_claims; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_history_claims ENABLE ROW LEVEL SECURITY;

--
-- Name: belief_history_replay_claim_edges; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_history_replay_claim_edges ENABLE ROW LEVEL SECURITY;

--
-- Name: belief_history_replay_claims; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_history_replay_claims ENABLE ROW LEVEL SECURITY;

--
-- Name: belief_history_replay_validators; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_history_replay_validators ENABLE ROW LEVEL SECURITY;

--
-- Name: belief_history_unresolved_claims; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_history_unresolved_claims ENABLE ROW LEVEL SECURITY;

--
-- Name: belief_history_validator_snapshots; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_history_validator_snapshots ENABLE ROW LEVEL SECURITY;

--
-- Name: belief_projection_outbox; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_projection_outbox ENABLE ROW LEVEL SECURITY;

--
-- Name: beliefs_current; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.beliefs_current ENABLE ROW LEVEL SECURITY;

--
-- Name: claim_edges; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.claim_edges ENABLE ROW LEVEL SECURITY;

--
-- Name: claims; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.claims ENABLE ROW LEVEL SECURITY;

--
-- Name: commitments; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.commitments ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_consent_deletion_outbox consent_owner_scope; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_owner_scope ON engram.homewalk_consent_deletion_outbox AS RESTRICTIVE TO engram_consent_receiver USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id()) AND (receiver_actor_id = engram.current_actor_id()) AND (engram.current_purpose() = 'engram-current-consent'::text))) WITH CHECK (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id()) AND (receiver_actor_id = engram.current_actor_id()) AND (engram.current_purpose() = 'engram-current-consent'::text)));


--
-- Name: homewalk_consent_enrollments consent_owner_scope; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_owner_scope ON engram.homewalk_consent_enrollments AS RESTRICTIVE TO engram_consent_receiver USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id()) AND (receiver_actor_id = engram.current_actor_id()) AND (engram.current_purpose() = 'engram-current-consent'::text))) WITH CHECK (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id()) AND (receiver_actor_id = engram.current_actor_id()) AND (engram.current_purpose() = 'engram-current-consent'::text)));


--
-- Name: homewalk_consent_heads consent_owner_scope; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_owner_scope ON engram.homewalk_consent_heads AS RESTRICTIVE TO engram_consent_receiver USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id()) AND (receiver_actor_id = engram.current_actor_id()) AND (engram.current_purpose() = 'engram-current-consent'::text))) WITH CHECK (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id()) AND (receiver_actor_id = engram.current_actor_id()) AND (engram.current_purpose() = 'engram-current-consent'::text)));


--
-- Name: homewalk_consent_manifest_bindings consent_owner_scope; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_owner_scope ON engram.homewalk_consent_manifest_bindings AS RESTRICTIVE TO engram_consent_receiver USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id()) AND (receiver_actor_id = engram.current_actor_id()) AND (engram.current_purpose() = 'engram-current-consent'::text))) WITH CHECK (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id()) AND (receiver_actor_id = engram.current_actor_id()) AND (engram.current_purpose() = 'engram-current-consent'::text)));


--
-- Name: homewalk_consent_read_requests consent_owner_scope; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_owner_scope ON engram.homewalk_consent_read_requests AS RESTRICTIVE TO engram_consent_receiver USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id()) AND (receiver_actor_id = engram.current_actor_id()) AND (engram.current_purpose() = 'engram-current-consent'::text))) WITH CHECK (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id()) AND (receiver_actor_id = engram.current_actor_id()) AND (engram.current_purpose() = 'engram-current-consent'::text)));


--
-- Name: homewalk_consent_sources consent_owner_scope; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_owner_scope ON engram.homewalk_consent_sources AS RESTRICTIVE TO engram_consent_receiver USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id()) AND (receiver_actor_id = engram.current_actor_id()) AND (engram.current_purpose() = 'engram-current-consent'::text))) WITH CHECK (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id()) AND (receiver_actor_id = engram.current_actor_id()) AND (engram.current_purpose() = 'engram-current-consent'::text)));


--
-- Name: homewalk_consent_deletion_outbox consent_receiver_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_receiver_operation ON engram.homewalk_consent_deletion_outbox TO engram_consent_receiver USING (true) WITH CHECK (true);


--
-- Name: homewalk_consent_enrollments consent_receiver_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_receiver_operation ON engram.homewalk_consent_enrollments TO engram_consent_receiver USING (true) WITH CHECK (true);


--
-- Name: homewalk_consent_heads consent_receiver_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_receiver_operation ON engram.homewalk_consent_heads TO engram_consent_receiver USING (true) WITH CHECK (true);


--
-- Name: homewalk_consent_manifest_bindings consent_receiver_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_receiver_operation ON engram.homewalk_consent_manifest_bindings TO engram_consent_receiver USING (true) WITH CHECK (true);


--
-- Name: homewalk_consent_read_requests consent_receiver_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_receiver_operation ON engram.homewalk_consent_read_requests TO engram_consent_receiver USING (true) WITH CHECK (true);


--
-- Name: homewalk_consent_sources consent_receiver_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_receiver_operation ON engram.homewalk_consent_sources TO engram_consent_receiver USING (true) WITH CHECK (true);


--
-- Name: actors consent_source_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_source_context_guard ON engram.actors AS RESTRICTIVE FOR SELECT TO engram_consent_receiver USING (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: event_admission_records consent_source_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_source_context_guard ON engram.event_admission_records AS RESTRICTIVE FOR SELECT TO engram_consent_receiver USING (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: events consent_source_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_source_context_guard ON engram.events AS RESTRICTIVE FOR SELECT TO engram_consent_receiver USING (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: evidence_objects consent_source_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_source_context_guard ON engram.evidence_objects AS RESTRICTIVE FOR SELECT TO engram_consent_receiver USING (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: site_event_local_policy consent_source_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_source_context_guard ON engram.site_event_local_policy AS RESTRICTIVE FOR SELECT TO engram_consent_receiver USING (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: actors consent_source_read; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_source_read ON engram.actors FOR SELECT TO engram_consent_receiver USING (true);


--
-- Name: event_admission_records consent_source_read; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_source_read ON engram.event_admission_records FOR SELECT TO engram_consent_receiver USING (true);


--
-- Name: events consent_source_read; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_source_read ON engram.events FOR SELECT TO engram_consent_receiver USING (true);


--
-- Name: evidence_objects consent_source_read; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_source_read ON engram.evidence_objects FOR SELECT TO engram_consent_receiver USING (true);


--
-- Name: site_event_local_policy consent_source_read; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY consent_source_read ON engram.site_event_local_policy FOR SELECT TO engram_consent_receiver USING (true);


--
-- Name: action_outcome_evidence engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.action_outcome_evidence TO engram_app USING (true) WITH CHECK (true);


--
-- Name: action_outcomes engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.action_outcomes TO engram_app USING (true) WITH CHECK (true);


--
-- Name: action_proposal_beliefs engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.action_proposal_beliefs TO engram_app USING (true) WITH CHECK (true);


--
-- Name: action_proposal_claims engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.action_proposal_claims TO engram_app USING (true) WITH CHECK (true);


--
-- Name: action_proposals engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.action_proposals TO engram_app USING (true) WITH CHECK (true);


--
-- Name: actors engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.actors TO engram_app USING (true) WITH CHECK (true);


--
-- Name: audit_events engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.audit_events TO engram_app USING (true) WITH CHECK (true);


--
-- Name: authorization_decisions engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.authorization_decisions TO engram_app USING (true) WITH CHECK (true);


--
-- Name: belief_current_claim_edges engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.belief_current_claim_edges TO engram_app USING (true) WITH CHECK (true);


--
-- Name: belief_current_claims engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.belief_current_claims TO engram_app USING (true) WITH CHECK (true);


--
-- Name: belief_current_unresolved_claims engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.belief_current_unresolved_claims TO engram_app USING (true) WITH CHECK (true);


--
-- Name: belief_history engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.belief_history TO engram_app USING (true) WITH CHECK (true);


--
-- Name: belief_history_claim_edges engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.belief_history_claim_edges TO engram_app USING (true) WITH CHECK (true);


--
-- Name: belief_history_claims engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.belief_history_claims TO engram_app USING (true) WITH CHECK (true);


--
-- Name: belief_history_replay_claim_edges engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.belief_history_replay_claim_edges TO engram_app USING (true) WITH CHECK (true);


--
-- Name: belief_history_replay_claims engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.belief_history_replay_claims TO engram_app USING (true) WITH CHECK (true);


--
-- Name: belief_history_replay_validators engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.belief_history_replay_validators TO engram_app USING (true) WITH CHECK (true);


--
-- Name: belief_history_unresolved_claims engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.belief_history_unresolved_claims TO engram_app USING (true) WITH CHECK (true);


--
-- Name: belief_history_validator_snapshots engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.belief_history_validator_snapshots TO engram_app USING (true) WITH CHECK (true);


--
-- Name: belief_projection_outbox engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.belief_projection_outbox FOR SELECT TO engram_app USING (true);


--
-- Name: beliefs_current engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.beliefs_current TO engram_app USING (true) WITH CHECK (true);


--
-- Name: claim_edges engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.claim_edges TO engram_app USING (true) WITH CHECK (true);


--
-- Name: claims engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.claims TO engram_app USING (true) WITH CHECK (true);


--
-- Name: commitments engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.commitments TO engram_app USING (true) WITH CHECK (true);


--
-- Name: entities engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.entities TO engram_app USING (true) WITH CHECK (true);


--
-- Name: entity_aliases engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.entity_aliases TO engram_app USING (true) WITH CHECK (true);


--
-- Name: entity_merge_affected_claims engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.entity_merge_affected_claims TO engram_app USING (true) WITH CHECK (true);


--
-- Name: entity_merge_evidence_segments engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.entity_merge_evidence_segments TO engram_app USING (true) WITH CHECK (true);


--
-- Name: entity_merge_sources engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.entity_merge_sources TO engram_app USING (true) WITH CHECK (true);


--
-- Name: entity_merges engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.entity_merges TO engram_app USING (true) WITH CHECK (true);


--
-- Name: entity_split_affected_claims engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.entity_split_affected_claims TO engram_app USING (true) WITH CHECK (true);


--
-- Name: entity_split_evidence_segments engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.entity_split_evidence_segments TO engram_app USING (true) WITH CHECK (true);


--
-- Name: entity_split_targets engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.entity_split_targets TO engram_app USING (true) WITH CHECK (true);


--
-- Name: entity_splits engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.entity_splits TO engram_app USING (true) WITH CHECK (true);


--
-- Name: event_admission_records engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.event_admission_records TO engram_app USING (true) WITH CHECK (true);


--
-- Name: event_causal_parents engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.event_causal_parents TO engram_app USING (true) WITH CHECK (true);


--
-- Name: event_evidence_segments engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.event_evidence_segments TO engram_app USING (true) WITH CHECK (true);


--
-- Name: event_mcap_evidence_references engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.event_mcap_evidence_references TO engram_app USING (true) WITH CHECK (true);


--
-- Name: event_projection_outbox engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.event_projection_outbox TO engram_app USING (true) WITH CHECK (true);


--
-- Name: event_quarantine engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.event_quarantine TO engram_app USING (true) WITH CHECK (true);


--
-- Name: events engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.events TO engram_app USING (true) WITH CHECK (true);


--
-- Name: evidence_objects engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.evidence_objects TO engram_app USING (true) WITH CHECK (true);


--
-- Name: evidence_segments engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.evidence_segments TO engram_app USING (true) WITH CHECK (true);


--
-- Name: homewalk_capability_grants engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.homewalk_capability_grants TO engram_app USING (true) WITH CHECK (true);


--
-- Name: homewalk_capability_revocations engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.homewalk_capability_revocations TO engram_app USING (true) WITH CHECK (true);


--
-- Name: homewalk_external_identities engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.homewalk_external_identities TO engram_app USING (true) WITH CHECK (true);


--
-- Name: homewalk_identity_evidence engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.homewalk_identity_evidence TO engram_app USING (true) WITH CHECK (true);


--
-- Name: homewalk_identity_reviews engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.homewalk_identity_reviews TO engram_app USING (true) WITH CHECK (true);


--
-- Name: homewalk_image_identities engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.homewalk_image_identities TO engram_app USING (true) WITH CHECK (true);


--
-- Name: homewalk_image_teachings engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.homewalk_image_teachings TO engram_app USING (true) WITH CHECK (true);


--
-- Name: homewalk_import_keys engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.homewalk_import_keys TO engram_app USING (true) WITH CHECK (true);


--
-- Name: homewalk_import_receipts engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.homewalk_import_receipts TO engram_app USING (true) WITH CHECK (true);


--
-- Name: homewalk_imports engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.homewalk_imports TO engram_app USING (true) WITH CHECK (true);


--
-- Name: homewalk_model_bindings engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.homewalk_model_bindings TO engram_app USING (true) WITH CHECK (true);


--
-- Name: homewalk_model_registrar_profiles engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.homewalk_model_registrar_profiles TO engram_app USING (true) WITH CHECK (true);


--
-- Name: homewalk_source_admissions engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.homewalk_source_admissions TO engram_app USING (true) WITH CHECK (true);


--
-- Name: hub_evidence_durability_receipts engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.hub_evidence_durability_receipts TO engram_app USING (true) WITH CHECK (true);


--
-- Name: hub_evidence_upload_observations engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.hub_evidence_upload_observations TO engram_app USING (true) WITH CHECK (true);


--
-- Name: hub_evidence_upload_tickets engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.hub_evidence_upload_tickets TO engram_app USING (true) WITH CHECK (true);


--
-- Name: hub_sync_checkpoints engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.hub_sync_checkpoints TO engram_app USING (true) WITH CHECK (true);


--
-- Name: hub_sync_event_results engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.hub_sync_event_results TO engram_app USING (true) WITH CHECK (true);


--
-- Name: hub_sync_heads engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.hub_sync_heads TO engram_app USING (true) WITH CHECK (true);


--
-- Name: hub_sync_operations engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.hub_sync_operations TO engram_app USING (true) WITH CHECK (true);


--
-- Name: hub_sync_runtime_observations engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.hub_sync_runtime_observations TO engram_app USING (true) WITH CHECK (true);


--
-- Name: hub_sync_sessions engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.hub_sync_sessions TO engram_app USING (true) WITH CHECK (true);


--
-- Name: identity_hypotheses engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.identity_hypotheses TO engram_app USING (true) WITH CHECK (true);


--
-- Name: identity_hypothesis_candidates engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.identity_hypothesis_candidates TO engram_app USING (true) WITH CHECK (true);


--
-- Name: identity_hypothesis_evidence_segments engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.identity_hypothesis_evidence_segments TO engram_app USING (true) WITH CHECK (true);


--
-- Name: identity_resolution_outcomes engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.identity_resolution_outcomes TO engram_app USING (true) WITH CHECK (true);


--
-- Name: mcap_catalogs engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.mcap_catalogs TO engram_app USING (true) WITH CHECK (true);


--
-- Name: mcap_channels engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.mcap_channels TO engram_app USING (true) WITH CHECK (true);


--
-- Name: mcap_messages engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.mcap_messages TO engram_app USING (true) WITH CHECK (true);


--
-- Name: mcap_metadata_records engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.mcap_metadata_records TO engram_app USING (true) WITH CHECK (true);


--
-- Name: mcap_schemas engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.mcap_schemas TO engram_app USING (true) WITH CHECK (true);


--
-- Name: memory_correction_audit engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.memory_correction_audit TO engram_app USING (true) WITH CHECK (true);


--
-- Name: procedure_assessment_access_receipts engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.procedure_assessment_access_receipts TO engram_app USING (true) WITH CHECK (true);


--
-- Name: procedure_demonstrations engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.procedure_demonstrations TO engram_app USING (true) WITH CHECK (true);


--
-- Name: procedure_run_assessments engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.procedure_run_assessments TO engram_app USING (true) WITH CHECK (true);


--
-- Name: procedure_run_cancel_requests engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.procedure_run_cancel_requests TO engram_app USING (true) WITH CHECK (true);


--
-- Name: procedure_run_receipts engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.procedure_run_receipts TO engram_app USING (true) WITH CHECK (true);


--
-- Name: procedure_run_reservations engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.procedure_run_reservations TO engram_app USING (true) WITH CHECK (true);


--
-- Name: procedure_source_outcomes engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.procedure_source_outcomes TO engram_app USING (true) WITH CHECK (true);


--
-- Name: procedures engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.procedures TO engram_app USING (true) WITH CHECK (true);


--
-- Name: robot_manifest_activations engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.robot_manifest_activations TO engram_app USING (true) WITH CHECK (true);


--
-- Name: robot_manifest_active engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.robot_manifest_active TO engram_app USING (true) WITH CHECK (true);


--
-- Name: robot_manifest_versions engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.robot_manifest_versions TO engram_app USING (true) WITH CHECK (true);


--
-- Name: site_event_local_policy engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.site_event_local_policy TO engram_app USING (true) WITH CHECK (true);


--
-- Name: sites engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.sites TO engram_app USING (true) WITH CHECK (true);


--
-- Name: swarm_command_outbox engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.swarm_command_outbox TO engram_app USING (true) WITH CHECK (true);


--
-- Name: swarm_execution_policies engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.swarm_execution_policies TO engram_app USING (true) WITH CHECK (true);


--
-- Name: swarm_execution_profiles engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.swarm_execution_profiles TO engram_app USING (true) WITH CHECK (true);


--
-- Name: swarm_execution_reports engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.swarm_execution_reports TO engram_app USING (true) WITH CHECK (true);


--
-- Name: swarm_execution_requests engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.swarm_execution_requests TO engram_app USING (true) WITH CHECK (true);


--
-- Name: swarm_execution_verifications engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.swarm_execution_verifications TO engram_app USING (true) WITH CHECK (true);


--
-- Name: swarm_mission_history engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.swarm_mission_history TO engram_app USING (true) WITH CHECK (true);


--
-- Name: swarm_missions engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.swarm_missions TO engram_app USING (true) WITH CHECK (true);


--
-- Name: swarm_observations engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.swarm_observations TO engram_app USING (true) WITH CHECK (true);


--
-- Name: swarm_operations engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.swarm_operations TO engram_app USING (true) WITH CHECK (true);


--
-- Name: swarm_resources engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.swarm_resources TO engram_app USING (true) WITH CHECK (true);


--
-- Name: swarm_robots engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.swarm_robots TO engram_app USING (true) WITH CHECK (true);


--
-- Name: swarm_tasks engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.swarm_tasks TO engram_app USING (true) WITH CHECK (true);


--
-- Name: sync_control_audit_events engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.sync_control_audit_events TO engram_app USING (true) WITH CHECK (true);


--
-- Name: sync_control_outcomes engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.sync_control_outcomes TO engram_app USING (true) WITH CHECK (true);


--
-- Name: sync_control_requests engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.sync_control_requests TO engram_app USING (true) WITH CHECK (true);


--
-- Name: action_outcome_evidence engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.action_outcome_evidence AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: action_outcomes engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.action_outcomes AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: action_proposal_beliefs engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.action_proposal_beliefs AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: action_proposal_claims engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.action_proposal_claims AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: action_proposals engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.action_proposals AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: actors engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.actors AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: audit_events engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.audit_events AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: authorization_decisions engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.authorization_decisions AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: belief_current_claim_edges engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.belief_current_claim_edges AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: belief_current_claims engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.belief_current_claims AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: belief_current_unresolved_claims engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.belief_current_unresolved_claims AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: belief_history engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.belief_history AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: belief_history_claim_edges engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.belief_history_claim_edges AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: belief_history_claims engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.belief_history_claims AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: belief_history_replay_claim_edges engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.belief_history_replay_claim_edges AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: belief_history_replay_claims engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.belief_history_replay_claims AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: belief_history_replay_validators engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.belief_history_replay_validators AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: belief_history_unresolved_claims engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.belief_history_unresolved_claims AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: belief_history_validator_snapshots engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.belief_history_validator_snapshots AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: belief_projection_outbox engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.belief_projection_outbox AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: beliefs_current engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.beliefs_current AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: claim_edges engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.claim_edges AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: claims engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.claims AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: commitments engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.commitments AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: entities engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.entities AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: entity_aliases engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.entity_aliases AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: entity_merge_affected_claims engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.entity_merge_affected_claims AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: entity_merge_evidence_segments engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.entity_merge_evidence_segments AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: entity_merge_sources engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.entity_merge_sources AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: entity_merges engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.entity_merges AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: entity_split_affected_claims engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.entity_split_affected_claims AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: entity_split_evidence_segments engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.entity_split_evidence_segments AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: entity_split_targets engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.entity_split_targets AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: entity_splits engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.entity_splits AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: event_admission_records engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.event_admission_records AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: event_causal_parents engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.event_causal_parents AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: event_evidence_segments engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.event_evidence_segments AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: event_mcap_evidence_references engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.event_mcap_evidence_references AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: event_projection_outbox engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.event_projection_outbox AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: event_quarantine engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.event_quarantine AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: events engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.events AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: evidence_objects engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.evidence_objects AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: evidence_segments engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.evidence_segments AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: homewalk_capability_grants engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.homewalk_capability_grants AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: homewalk_capability_revocations engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.homewalk_capability_revocations AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: homewalk_external_identities engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.homewalk_external_identities AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: homewalk_identity_evidence engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.homewalk_identity_evidence AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: homewalk_identity_reviews engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.homewalk_identity_reviews AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: homewalk_image_identities engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.homewalk_image_identities AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: homewalk_image_teachings engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.homewalk_image_teachings AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: homewalk_import_keys engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.homewalk_import_keys AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: homewalk_import_receipts engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.homewalk_import_receipts AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: homewalk_imports engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.homewalk_imports AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: homewalk_model_bindings engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.homewalk_model_bindings AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: homewalk_model_registrar_profiles engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.homewalk_model_registrar_profiles AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: homewalk_source_admissions engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.homewalk_source_admissions AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: hub_evidence_durability_receipts engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.hub_evidence_durability_receipts AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: hub_evidence_upload_observations engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.hub_evidence_upload_observations AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: hub_evidence_upload_tickets engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.hub_evidence_upload_tickets AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: hub_sync_checkpoints engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.hub_sync_checkpoints AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: hub_sync_event_results engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.hub_sync_event_results AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: hub_sync_heads engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.hub_sync_heads AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: hub_sync_operations engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.hub_sync_operations AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: hub_sync_runtime_observations engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.hub_sync_runtime_observations AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: hub_sync_sessions engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.hub_sync_sessions AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: identity_hypotheses engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.identity_hypotheses AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: identity_hypothesis_candidates engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.identity_hypothesis_candidates AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: identity_hypothesis_evidence_segments engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.identity_hypothesis_evidence_segments AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: identity_resolution_outcomes engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.identity_resolution_outcomes AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: mcap_catalogs engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.mcap_catalogs AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: mcap_channels engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.mcap_channels AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: mcap_messages engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.mcap_messages AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: mcap_metadata_records engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.mcap_metadata_records AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: mcap_schemas engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.mcap_schemas AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: memory_correction_audit engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.memory_correction_audit AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: procedure_assessment_access_receipts engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.procedure_assessment_access_receipts AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: procedure_demonstrations engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.procedure_demonstrations AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: procedure_run_assessments engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.procedure_run_assessments AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: procedure_run_cancel_requests engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.procedure_run_cancel_requests AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: procedure_run_receipts engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.procedure_run_receipts AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: procedure_run_reservations engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.procedure_run_reservations AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: procedure_source_outcomes engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.procedure_source_outcomes AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: procedures engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.procedures AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: robot_manifest_activations engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.robot_manifest_activations AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: robot_manifest_active engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.robot_manifest_active AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: robot_manifest_versions engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.robot_manifest_versions AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: site_event_local_policy engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.site_event_local_policy AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: sites engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.sites AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: swarm_command_outbox engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.swarm_command_outbox AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: swarm_execution_policies engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.swarm_execution_policies AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: swarm_execution_profiles engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.swarm_execution_profiles AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: swarm_execution_reports engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.swarm_execution_reports AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: swarm_execution_requests engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.swarm_execution_requests AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: swarm_execution_verifications engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.swarm_execution_verifications AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: swarm_mission_history engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.swarm_mission_history AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: swarm_missions engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.swarm_missions AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: swarm_observations engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.swarm_observations AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: swarm_operations engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.swarm_operations AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: swarm_resources engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.swarm_resources AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: swarm_robots engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.swarm_robots AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: swarm_tasks engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.swarm_tasks AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: sync_control_audit_events engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.sync_control_audit_events AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: sync_control_outcomes engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.sync_control_outcomes AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: sync_control_requests engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.sync_control_requests AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: robot_manifest_activations engram_owner_activation_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_owner_activation_operation ON engram.robot_manifest_activations TO engram_owner USING (true) WITH CHECK (true);


--
-- Name: belief_projection_outbox engram_owner_trigger_insert; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_owner_trigger_insert ON engram.belief_projection_outbox FOR INSERT TO engram_owner WITH CHECK (true);


--
-- Name: event_projection_outbox engram_owner_trigger_insert; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_owner_trigger_insert ON engram.event_projection_outbox FOR INSERT TO engram_owner WITH CHECK (true);


--
-- Name: action_outcome_evidence engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.action_outcome_evidence FOR SELECT TO engram_readonly USING (true);


--
-- Name: action_outcomes engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.action_outcomes FOR SELECT TO engram_readonly USING (true);


--
-- Name: action_proposal_beliefs engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.action_proposal_beliefs FOR SELECT TO engram_readonly USING (true);


--
-- Name: action_proposal_claims engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.action_proposal_claims FOR SELECT TO engram_readonly USING (true);


--
-- Name: action_proposals engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.action_proposals FOR SELECT TO engram_readonly USING (true);


--
-- Name: actors engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.actors FOR SELECT TO engram_readonly USING (true);


--
-- Name: audit_events engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.audit_events FOR SELECT TO engram_readonly USING (true);


--
-- Name: authorization_decisions engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.authorization_decisions FOR SELECT TO engram_readonly USING (true);


--
-- Name: belief_current_claim_edges engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.belief_current_claim_edges FOR SELECT TO engram_readonly USING (true);


--
-- Name: belief_current_claims engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.belief_current_claims FOR SELECT TO engram_readonly USING (true);


--
-- Name: belief_current_unresolved_claims engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.belief_current_unresolved_claims FOR SELECT TO engram_readonly USING (true);


--
-- Name: belief_history engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.belief_history FOR SELECT TO engram_readonly USING (true);


--
-- Name: belief_history_claim_edges engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.belief_history_claim_edges FOR SELECT TO engram_readonly USING (true);


--
-- Name: belief_history_claims engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.belief_history_claims FOR SELECT TO engram_readonly USING (true);


--
-- Name: belief_history_replay_claim_edges engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.belief_history_replay_claim_edges FOR SELECT TO engram_readonly USING (true);


--
-- Name: belief_history_replay_claims engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.belief_history_replay_claims FOR SELECT TO engram_readonly USING (true);


--
-- Name: belief_history_replay_validators engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.belief_history_replay_validators FOR SELECT TO engram_readonly USING (true);


--
-- Name: belief_history_unresolved_claims engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.belief_history_unresolved_claims FOR SELECT TO engram_readonly USING (true);


--
-- Name: belief_history_validator_snapshots engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.belief_history_validator_snapshots FOR SELECT TO engram_readonly USING (true);


--
-- Name: belief_projection_outbox engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.belief_projection_outbox FOR SELECT TO engram_readonly USING (true);


--
-- Name: beliefs_current engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.beliefs_current FOR SELECT TO engram_readonly USING (true);


--
-- Name: claim_edges engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.claim_edges FOR SELECT TO engram_readonly USING (true);


--
-- Name: claims engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.claims FOR SELECT TO engram_readonly USING (true);


--
-- Name: commitments engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.commitments FOR SELECT TO engram_readonly USING (true);


--
-- Name: entities engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.entities FOR SELECT TO engram_readonly USING (true);


--
-- Name: entity_aliases engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.entity_aliases FOR SELECT TO engram_readonly USING (true);


--
-- Name: entity_merge_affected_claims engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.entity_merge_affected_claims FOR SELECT TO engram_readonly USING (true);


--
-- Name: entity_merge_evidence_segments engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.entity_merge_evidence_segments FOR SELECT TO engram_readonly USING (true);


--
-- Name: entity_merge_sources engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.entity_merge_sources FOR SELECT TO engram_readonly USING (true);


--
-- Name: entity_merges engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.entity_merges FOR SELECT TO engram_readonly USING (true);


--
-- Name: entity_split_affected_claims engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.entity_split_affected_claims FOR SELECT TO engram_readonly USING (true);


--
-- Name: entity_split_evidence_segments engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.entity_split_evidence_segments FOR SELECT TO engram_readonly USING (true);


--
-- Name: entity_split_targets engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.entity_split_targets FOR SELECT TO engram_readonly USING (true);


--
-- Name: entity_splits engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.entity_splits FOR SELECT TO engram_readonly USING (true);


--
-- Name: event_admission_records engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.event_admission_records FOR SELECT TO engram_readonly USING (true);


--
-- Name: event_causal_parents engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.event_causal_parents FOR SELECT TO engram_readonly USING (true);


--
-- Name: event_evidence_segments engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.event_evidence_segments FOR SELECT TO engram_readonly USING (true);


--
-- Name: event_mcap_evidence_references engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.event_mcap_evidence_references FOR SELECT TO engram_readonly USING (true);


--
-- Name: event_projection_outbox engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.event_projection_outbox FOR SELECT TO engram_readonly USING (true);


--
-- Name: event_quarantine engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.event_quarantine FOR SELECT TO engram_readonly USING (true);


--
-- Name: events engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.events FOR SELECT TO engram_readonly USING (true);


--
-- Name: evidence_objects engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.evidence_objects FOR SELECT TO engram_readonly USING (true);


--
-- Name: evidence_segments engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.evidence_segments FOR SELECT TO engram_readonly USING (true);


--
-- Name: homewalk_capability_grants engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.homewalk_capability_grants FOR SELECT TO engram_readonly USING (false);


--
-- Name: homewalk_capability_revocations engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.homewalk_capability_revocations FOR SELECT TO engram_readonly USING (false);


--
-- Name: homewalk_external_identities engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.homewalk_external_identities FOR SELECT TO engram_readonly USING (false);


--
-- Name: homewalk_identity_evidence engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.homewalk_identity_evidence FOR SELECT TO engram_readonly USING (false);


--
-- Name: homewalk_identity_reviews engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.homewalk_identity_reviews FOR SELECT TO engram_readonly USING (false);


--
-- Name: homewalk_image_identities engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.homewalk_image_identities FOR SELECT TO engram_readonly USING (false);


--
-- Name: homewalk_image_teachings engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.homewalk_image_teachings FOR SELECT TO engram_readonly USING (false);


--
-- Name: homewalk_import_keys engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.homewalk_import_keys FOR SELECT TO engram_readonly USING (false);


--
-- Name: homewalk_import_receipts engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.homewalk_import_receipts FOR SELECT TO engram_readonly USING (false);


--
-- Name: homewalk_imports engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.homewalk_imports FOR SELECT TO engram_readonly USING (false);


--
-- Name: homewalk_model_bindings engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.homewalk_model_bindings FOR SELECT TO engram_readonly USING (false);


--
-- Name: homewalk_model_registrar_profiles engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.homewalk_model_registrar_profiles FOR SELECT TO engram_readonly USING (false);


--
-- Name: homewalk_source_admissions engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.homewalk_source_admissions FOR SELECT TO engram_readonly USING (false);


--
-- Name: hub_evidence_durability_receipts engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.hub_evidence_durability_receipts FOR SELECT TO engram_readonly USING (true);


--
-- Name: hub_evidence_upload_observations engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.hub_evidence_upload_observations FOR SELECT TO engram_readonly USING (true);


--
-- Name: hub_evidence_upload_tickets engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.hub_evidence_upload_tickets FOR SELECT TO engram_readonly USING (true);


--
-- Name: hub_sync_checkpoints engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.hub_sync_checkpoints FOR SELECT TO engram_readonly USING (true);


--
-- Name: hub_sync_event_results engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.hub_sync_event_results FOR SELECT TO engram_readonly USING (true);


--
-- Name: hub_sync_heads engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.hub_sync_heads FOR SELECT TO engram_readonly USING (true);


--
-- Name: hub_sync_operations engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.hub_sync_operations FOR SELECT TO engram_readonly USING (true);


--
-- Name: hub_sync_runtime_observations engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.hub_sync_runtime_observations FOR SELECT TO engram_readonly USING (true);


--
-- Name: hub_sync_sessions engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.hub_sync_sessions FOR SELECT TO engram_readonly USING (true);


--
-- Name: identity_hypotheses engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.identity_hypotheses FOR SELECT TO engram_readonly USING (true);


--
-- Name: identity_hypothesis_candidates engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.identity_hypothesis_candidates FOR SELECT TO engram_readonly USING (true);


--
-- Name: identity_hypothesis_evidence_segments engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.identity_hypothesis_evidence_segments FOR SELECT TO engram_readonly USING (true);


--
-- Name: identity_resolution_outcomes engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.identity_resolution_outcomes FOR SELECT TO engram_readonly USING (true);


--
-- Name: mcap_catalogs engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.mcap_catalogs FOR SELECT TO engram_readonly USING (true);


--
-- Name: mcap_channels engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.mcap_channels FOR SELECT TO engram_readonly USING (true);


--
-- Name: mcap_messages engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.mcap_messages FOR SELECT TO engram_readonly USING (true);


--
-- Name: mcap_metadata_records engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.mcap_metadata_records FOR SELECT TO engram_readonly USING (true);


--
-- Name: mcap_schemas engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.mcap_schemas FOR SELECT TO engram_readonly USING (true);


--
-- Name: memory_correction_audit engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.memory_correction_audit FOR SELECT TO engram_readonly USING (true);


--
-- Name: procedure_assessment_access_receipts engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.procedure_assessment_access_receipts FOR SELECT TO engram_readonly USING (true);


--
-- Name: procedure_demonstrations engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.procedure_demonstrations FOR SELECT TO engram_readonly USING (true);


--
-- Name: procedure_run_assessments engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.procedure_run_assessments FOR SELECT TO engram_readonly USING (true);


--
-- Name: procedure_run_cancel_requests engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.procedure_run_cancel_requests FOR SELECT TO engram_readonly USING (true);


--
-- Name: procedure_run_receipts engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.procedure_run_receipts FOR SELECT TO engram_readonly USING (true);


--
-- Name: procedure_run_reservations engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.procedure_run_reservations FOR SELECT TO engram_readonly USING (true);


--
-- Name: procedure_source_outcomes engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.procedure_source_outcomes FOR SELECT TO engram_readonly USING (true);


--
-- Name: procedures engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.procedures FOR SELECT TO engram_readonly USING (true);


--
-- Name: robot_manifest_activations engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.robot_manifest_activations FOR SELECT TO engram_readonly USING (true);


--
-- Name: robot_manifest_active engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.robot_manifest_active FOR SELECT TO engram_readonly USING (true);


--
-- Name: robot_manifest_versions engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.robot_manifest_versions FOR SELECT TO engram_readonly USING (true);


--
-- Name: site_event_local_policy engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.site_event_local_policy FOR SELECT TO engram_readonly USING (true);


--
-- Name: sites engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.sites FOR SELECT TO engram_readonly USING (true);


--
-- Name: swarm_command_outbox engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.swarm_command_outbox FOR SELECT TO engram_readonly USING (true);


--
-- Name: swarm_execution_policies engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.swarm_execution_policies FOR SELECT TO engram_readonly USING (true);


--
-- Name: swarm_execution_profiles engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.swarm_execution_profiles FOR SELECT TO engram_readonly USING (true);


--
-- Name: swarm_execution_reports engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.swarm_execution_reports FOR SELECT TO engram_readonly USING (true);


--
-- Name: swarm_execution_requests engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.swarm_execution_requests FOR SELECT TO engram_readonly USING (true);


--
-- Name: swarm_execution_verifications engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.swarm_execution_verifications FOR SELECT TO engram_readonly USING (true);


--
-- Name: swarm_mission_history engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.swarm_mission_history FOR SELECT TO engram_readonly USING (true);


--
-- Name: swarm_missions engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.swarm_missions FOR SELECT TO engram_readonly USING (true);


--
-- Name: swarm_observations engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.swarm_observations FOR SELECT TO engram_readonly USING (true);


--
-- Name: swarm_operations engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.swarm_operations FOR SELECT TO engram_readonly USING (true);


--
-- Name: swarm_resources engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.swarm_resources FOR SELECT TO engram_readonly USING (true);


--
-- Name: swarm_robots engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.swarm_robots FOR SELECT TO engram_readonly USING (true);


--
-- Name: swarm_tasks engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.swarm_tasks FOR SELECT TO engram_readonly USING (true);


--
-- Name: sync_control_audit_events engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.sync_control_audit_events FOR SELECT TO engram_readonly USING (true);


--
-- Name: sync_control_outcomes engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.sync_control_outcomes FOR SELECT TO engram_readonly USING (true);


--
-- Name: sync_control_requests engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.sync_control_requests FOR SELECT TO engram_readonly USING (true);


--
-- Name: entities; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.entities ENABLE ROW LEVEL SECURITY;

--
-- Name: entity_aliases; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.entity_aliases ENABLE ROW LEVEL SECURITY;

--
-- Name: entity_merge_affected_claims; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.entity_merge_affected_claims ENABLE ROW LEVEL SECURITY;

--
-- Name: entity_merge_evidence_segments; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.entity_merge_evidence_segments ENABLE ROW LEVEL SECURITY;

--
-- Name: entity_merge_sources; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.entity_merge_sources ENABLE ROW LEVEL SECURITY;

--
-- Name: entity_merges; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.entity_merges ENABLE ROW LEVEL SECURITY;

--
-- Name: entity_split_affected_claims; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.entity_split_affected_claims ENABLE ROW LEVEL SECURITY;

--
-- Name: entity_split_evidence_segments; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.entity_split_evidence_segments ENABLE ROW LEVEL SECURITY;

--
-- Name: entity_split_targets; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.entity_split_targets ENABLE ROW LEVEL SECURITY;

--
-- Name: entity_splits; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.entity_splits ENABLE ROW LEVEL SECURITY;

--
-- Name: event_admission_records; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.event_admission_records ENABLE ROW LEVEL SECURITY;

--
-- Name: event_causal_parents; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.event_causal_parents ENABLE ROW LEVEL SECURITY;

--
-- Name: event_evidence_segments; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.event_evidence_segments ENABLE ROW LEVEL SECURITY;

--
-- Name: event_mcap_evidence_references; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.event_mcap_evidence_references ENABLE ROW LEVEL SECURITY;

--
-- Name: event_projection_outbox; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.event_projection_outbox ENABLE ROW LEVEL SECURITY;

--
-- Name: event_quarantine; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.event_quarantine ENABLE ROW LEVEL SECURITY;

--
-- Name: events; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.events ENABLE ROW LEVEL SECURITY;

--
-- Name: evidence_objects; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.evidence_objects ENABLE ROW LEVEL SECURITY;

--
-- Name: evidence_segments; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.evidence_segments ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_capability_grants; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_capability_grants ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_capability_revocations; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_capability_revocations ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_consent_deletion_outbox; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_consent_deletion_outbox ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_consent_enrollments; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_consent_enrollments ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_consent_heads; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_consent_heads ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_consent_manifest_bindings; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_consent_manifest_bindings ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_consent_read_requests; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_consent_read_requests ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_consent_sources; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_consent_sources ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_external_identities; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_external_identities ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_identity_evidence; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_identity_evidence ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_identity_reviews; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_identity_reviews ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_image_teachings homewalk_image_history_contract; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY homewalk_image_history_contract ON engram.homewalk_image_teachings AS RESTRICTIVE FOR SELECT TO engram_app USING (engram.require_image_teaching_history(tenant_id, site_id, purpose));


--
-- Name: homewalk_image_identities; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_image_identities ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_image_teachings; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_image_teachings ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_import_keys; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_import_keys ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_import_receipts; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_import_receipts ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_imports; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_imports ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_model_bindings; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_model_bindings ENABLE ROW LEVEL SECURITY;

--
-- Name: homewalk_model_registrar_profiles; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_model_registrar_profiles ENABLE ROW LEVEL SECURITY;

--
-- Name: claim_edges homewalk_projection_origin_owner; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY homewalk_projection_origin_owner ON engram.claim_edges FOR SELECT TO engram_owner USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id())));


--
-- Name: claims homewalk_projection_origin_owner; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY homewalk_projection_origin_owner ON engram.claims FOR SELECT TO engram_owner USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id())));


--
-- Name: event_admission_records homewalk_projection_origin_owner; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY homewalk_projection_origin_owner ON engram.event_admission_records FOR SELECT TO engram_owner USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id())));


--
-- Name: event_projection_outbox homewalk_projection_origin_owner; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY homewalk_projection_origin_owner ON engram.event_projection_outbox FOR SELECT TO engram_owner USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id())));


--
-- Name: events homewalk_projection_origin_owner; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY homewalk_projection_origin_owner ON engram.events FOR SELECT TO engram_owner USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id())));


--
-- Name: homewalk_capability_grants homewalk_projection_origin_owner; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY homewalk_projection_origin_owner ON engram.homewalk_capability_grants FOR SELECT TO engram_owner USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id())));


--
-- Name: homewalk_source_admissions homewalk_projection_origin_owner; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY homewalk_projection_origin_owner ON engram.homewalk_source_admissions FOR SELECT TO engram_owner USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id())));


--
-- Name: site_event_local_policy homewalk_projection_origin_owner; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY homewalk_projection_origin_owner ON engram.site_event_local_policy FOR SELECT TO engram_owner USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id())));


--
-- Name: homewalk_source_admissions; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.homewalk_source_admissions ENABLE ROW LEVEL SECURITY;

--
-- Name: hub_evidence_durability_receipts; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.hub_evidence_durability_receipts ENABLE ROW LEVEL SECURITY;

--
-- Name: hub_evidence_upload_observations; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.hub_evidence_upload_observations ENABLE ROW LEVEL SECURITY;

--
-- Name: hub_evidence_upload_tickets; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.hub_evidence_upload_tickets ENABLE ROW LEVEL SECURITY;

--
-- Name: hub_sync_checkpoints; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.hub_sync_checkpoints ENABLE ROW LEVEL SECURITY;

--
-- Name: hub_sync_event_results; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.hub_sync_event_results ENABLE ROW LEVEL SECURITY;

--
-- Name: hub_sync_heads; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.hub_sync_heads ENABLE ROW LEVEL SECURITY;

--
-- Name: hub_sync_operations; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.hub_sync_operations ENABLE ROW LEVEL SECURITY;

--
-- Name: hub_sync_runtime_observations; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.hub_sync_runtime_observations ENABLE ROW LEVEL SECURITY;

--
-- Name: hub_sync_sessions; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.hub_sync_sessions ENABLE ROW LEVEL SECURITY;

--
-- Name: identity_hypotheses; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.identity_hypotheses ENABLE ROW LEVEL SECURITY;

--
-- Name: identity_hypothesis_candidates; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.identity_hypothesis_candidates ENABLE ROW LEVEL SECURITY;

--
-- Name: identity_hypothesis_evidence_segments; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.identity_hypothesis_evidence_segments ENABLE ROW LEVEL SECURITY;

--
-- Name: identity_resolution_outcomes; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.identity_resolution_outcomes ENABLE ROW LEVEL SECURITY;

--
-- Name: mcap_catalogs; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.mcap_catalogs ENABLE ROW LEVEL SECURITY;

--
-- Name: mcap_channels; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.mcap_channels ENABLE ROW LEVEL SECURITY;

--
-- Name: mcap_messages; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.mcap_messages ENABLE ROW LEVEL SECURITY;

--
-- Name: mcap_metadata_records; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.mcap_metadata_records ENABLE ROW LEVEL SECURITY;

--
-- Name: mcap_schemas; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.mcap_schemas ENABLE ROW LEVEL SECURITY;

--
-- Name: memory_correction_audit; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.memory_correction_audit ENABLE ROW LEVEL SECURITY;

--
-- Name: procedure_assessment_access_receipts; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.procedure_assessment_access_receipts ENABLE ROW LEVEL SECURITY;

--
-- Name: procedure_demonstrations; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.procedure_demonstrations ENABLE ROW LEVEL SECURITY;

--
-- Name: procedure_run_assessments; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.procedure_run_assessments ENABLE ROW LEVEL SECURITY;

--
-- Name: procedure_run_cancel_requests; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.procedure_run_cancel_requests ENABLE ROW LEVEL SECURITY;

--
-- Name: procedure_run_receipts; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.procedure_run_receipts ENABLE ROW LEVEL SECURITY;

--
-- Name: procedure_run_reservations; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.procedure_run_reservations ENABLE ROW LEVEL SECURITY;

--
-- Name: procedure_source_outcomes; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.procedure_source_outcomes ENABLE ROW LEVEL SECURITY;

--
-- Name: procedures; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.procedures ENABLE ROW LEVEL SECURITY;

--
-- Name: robot_manifest_activations; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.robot_manifest_activations ENABLE ROW LEVEL SECURITY;

--
-- Name: robot_manifest_active; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.robot_manifest_active ENABLE ROW LEVEL SECURITY;

--
-- Name: robot_manifest_versions; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.robot_manifest_versions ENABLE ROW LEVEL SECURITY;

--
-- Name: site_event_local_policy; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.site_event_local_policy ENABLE ROW LEVEL SECURITY;

--
-- Name: sites; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.sites ENABLE ROW LEVEL SECURITY;

--
-- Name: swarm_command_outbox; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.swarm_command_outbox ENABLE ROW LEVEL SECURITY;

--
-- Name: swarm_execution_policies; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.swarm_execution_policies ENABLE ROW LEVEL SECURITY;

--
-- Name: swarm_execution_profiles; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.swarm_execution_profiles ENABLE ROW LEVEL SECURITY;

--
-- Name: swarm_execution_reports; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.swarm_execution_reports ENABLE ROW LEVEL SECURITY;

--
-- Name: swarm_execution_requests; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.swarm_execution_requests ENABLE ROW LEVEL SECURITY;

--
-- Name: swarm_execution_verifications; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.swarm_execution_verifications ENABLE ROW LEVEL SECURITY;

--
-- Name: swarm_mission_history; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.swarm_mission_history ENABLE ROW LEVEL SECURITY;

--
-- Name: swarm_missions; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.swarm_missions ENABLE ROW LEVEL SECURITY;

--
-- Name: swarm_observations; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.swarm_observations ENABLE ROW LEVEL SECURITY;

--
-- Name: swarm_operations; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.swarm_operations ENABLE ROW LEVEL SECURITY;

--
-- Name: swarm_resources; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.swarm_resources ENABLE ROW LEVEL SECURITY;

--
-- Name: swarm_robots; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.swarm_robots ENABLE ROW LEVEL SECURITY;

--
-- Name: swarm_tasks; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.swarm_tasks ENABLE ROW LEVEL SECURITY;

--
-- Name: actors sync_control_admit_owner_actor_read; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY sync_control_admit_owner_actor_read ON engram.actors FOR SELECT TO engram_owner USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id())));


--
-- Name: sync_control_audit_events sync_control_admit_owner_audit_insert; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY sync_control_admit_owner_audit_insert ON engram.sync_control_audit_events FOR INSERT TO engram_owner WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: hub_sync_heads sync_control_admit_owner_head_read; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY sync_control_admit_owner_head_read ON engram.hub_sync_heads FOR SELECT TO engram_owner USING (((tenant_id = engram.current_tenant_id()) AND (site_id = engram.current_site_id())));


--
-- Name: sync_control_outcomes sync_control_admit_owner_outcome_read; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY sync_control_admit_owner_outcome_read ON engram.sync_control_outcomes FOR SELECT TO engram_owner USING (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: sync_control_requests sync_control_admit_owner_request_insert; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY sync_control_admit_owner_request_insert ON engram.sync_control_requests FOR INSERT TO engram_owner WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: sync_control_requests sync_control_admit_owner_request_read; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY sync_control_admit_owner_request_read ON engram.sync_control_requests FOR SELECT TO engram_owner USING (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: sync_control_audit_events; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.sync_control_audit_events ENABLE ROW LEVEL SECURITY;

--
-- Name: sync_control_outcomes; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.sync_control_outcomes ENABLE ROW LEVEL SECURITY;

--
-- Name: sync_control_requests; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.sync_control_requests ENABLE ROW LEVEL SECURITY;

--
-- Name: sync_control_audit_events sync_control_writer_owner_audit_read; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY sync_control_writer_owner_audit_read ON engram.sync_control_audit_events FOR SELECT TO engram_owner USING (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: hub_sync_heads sync_control_writer_owner_head_lock; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY sync_control_writer_owner_head_lock ON engram.hub_sync_heads FOR UPDATE TO engram_owner USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: sync_control_outcomes sync_control_writer_owner_outcome_insert; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY sync_control_writer_owner_outcome_insert ON engram.sync_control_outcomes FOR INSERT TO engram_owner WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: hub_sync_sessions sync_control_writer_owner_session_read; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY sync_control_writer_owner_session_read ON engram.hub_sync_sessions FOR SELECT TO engram_owner USING (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: SCHEMA engram; Type: ACL; Schema: -; Owner: engram_owner
--

GRANT USAGE ON SCHEMA engram TO engram_app;
GRANT USAGE ON SCHEMA engram TO engram_readonly;
GRANT USAGE ON SCHEMA engram TO engram_consent_receiver;


--
-- Name: FUNCTION admit_sync_pause(p_control_request_id uuid, p_robot_id uuid, p_robot_boot_id uuid, p_reason text, p_lifetime_milliseconds bigint); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.admit_sync_pause(p_control_request_id uuid, p_robot_id uuid, p_robot_boot_id uuid, p_reason text, p_lifetime_milliseconds bigint) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.admit_sync_pause(p_control_request_id uuid, p_robot_id uuid, p_robot_boot_id uuid, p_reason text, p_lifetime_milliseconds bigint) TO engram_app;


--
-- Name: FUNCTION append_image_memory_correction_audit(p_event uuid, p_tenant uuid, p_site uuid, p_target uuid, p_new uuid, p_corrects uuid, p_evidence uuid, p_actor uuid, p_trace bytea, p_purposes text[], p_root uuid, p_controller uuid); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.append_image_memory_correction_audit(p_event uuid, p_tenant uuid, p_site uuid, p_target uuid, p_new uuid, p_corrects uuid, p_evidence uuid, p_actor uuid, p_trace bytea, p_purposes text[], p_root uuid, p_controller uuid) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.append_image_memory_correction_audit(p_event uuid, p_tenant uuid, p_site uuid, p_target uuid, p_new uuid, p_corrects uuid, p_evidence uuid, p_actor uuid, p_trace bytea, p_purposes text[], p_root uuid, p_controller uuid) TO engram_app;


--
-- Name: FUNCTION append_memory_correction_audit(p_correction_event_id uuid, p_tenant_id uuid, p_site_id uuid, p_target_claim_id uuid, p_new_claim_id uuid, p_corrects_edge_id uuid, p_evidence_edge_id uuid, p_actor_id uuid, p_authority_id uuid, p_authority_epoch numeric, p_trace_id bytea, p_purpose_scope text[]); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.append_memory_correction_audit(p_correction_event_id uuid, p_tenant_id uuid, p_site_id uuid, p_target_claim_id uuid, p_new_claim_id uuid, p_corrects_edge_id uuid, p_evidence_edge_id uuid, p_actor_id uuid, p_authority_id uuid, p_authority_epoch numeric, p_trace_id bytea, p_purpose_scope text[]) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.append_memory_correction_audit(p_correction_event_id uuid, p_tenant_id uuid, p_site_id uuid, p_target_claim_id uuid, p_new_claim_id uuid, p_corrects_edge_id uuid, p_evidence_edge_id uuid, p_actor_id uuid, p_authority_id uuid, p_authority_epoch numeric, p_trace_id bytea, p_purpose_scope text[]) TO engram_app;


--
-- Name: FUNCTION bounded_canonical_byte_values(wires bytea[], hashes bytea[], maximum_count integer, maximum_item_bytes integer, maximum_total_bytes integer); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.bounded_canonical_byte_values(wires bytea[], hashes bytea[], maximum_count integer, maximum_item_bytes integer, maximum_total_bytes integer) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.bounded_canonical_byte_values(wires bytea[], hashes bytea[], maximum_count integer, maximum_item_bytes integer, maximum_total_bytes integer) TO engram_app;


--
-- Name: FUNCTION bounded_unique_ascii_tokens(tokens text[], maximum_count integer, maximum_bytes integer); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.bounded_unique_ascii_tokens(tokens text[], maximum_count integer, maximum_bytes integer) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.bounded_unique_ascii_tokens(tokens text[], maximum_count integer, maximum_bytes integer) TO engram_app;


--
-- Name: FUNCTION check_homewalk_image_identity(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.check_homewalk_image_identity() FROM PUBLIC;


--
-- Name: FUNCTION check_homewalk_image_teaching(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.check_homewalk_image_teaching() FROM PUBLIC;


--
-- Name: FUNCTION claim_edge_cycle_family(kind engram.claim_edge_kind); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.claim_edge_cycle_family(kind engram.claim_edge_kind) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.claim_edge_cycle_family(kind engram.claim_edge_kind) TO engram_app;
GRANT ALL ON FUNCTION engram.claim_edge_cycle_family(kind engram.claim_edge_kind) TO engram_readonly;


--
-- Name: FUNCTION current_actor_id(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.current_actor_id() FROM PUBLIC;
GRANT ALL ON FUNCTION engram.current_actor_id() TO engram_app;
GRANT ALL ON FUNCTION engram.current_actor_id() TO engram_readonly;
GRANT ALL ON FUNCTION engram.current_actor_id() TO engram_consent_receiver;


--
-- Name: FUNCTION current_purpose(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.current_purpose() FROM PUBLIC;
GRANT ALL ON FUNCTION engram.current_purpose() TO engram_app;
GRANT ALL ON FUNCTION engram.current_purpose() TO engram_readonly;
GRANT ALL ON FUNCTION engram.current_purpose() TO engram_consent_receiver;


--
-- Name: FUNCTION current_site_id(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.current_site_id() FROM PUBLIC;
GRANT ALL ON FUNCTION engram.current_site_id() TO engram_app;
GRANT ALL ON FUNCTION engram.current_site_id() TO engram_readonly;
GRANT ALL ON FUNCTION engram.current_site_id() TO engram_consent_receiver;


--
-- Name: FUNCTION current_tenant_id(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.current_tenant_id() FROM PUBLIC;
GRANT ALL ON FUNCTION engram.current_tenant_id() TO engram_app;
GRANT ALL ON FUNCTION engram.current_tenant_id() TO engram_readonly;
GRANT ALL ON FUNCTION engram.current_tenant_id() TO engram_consent_receiver;


--
-- Name: FUNCTION context_matches(row_tenant_id uuid, row_site_id uuid, row_purpose_scope text[]); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.context_matches(row_tenant_id uuid, row_site_id uuid, row_purpose_scope text[]) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.context_matches(row_tenant_id uuid, row_site_id uuid, row_purpose_scope text[]) TO engram_app;
GRANT ALL ON FUNCTION engram.context_matches(row_tenant_id uuid, row_site_id uuid, row_purpose_scope text[]) TO engram_readonly;
GRANT ALL ON FUNCTION engram.context_matches(row_tenant_id uuid, row_site_id uuid, row_purpose_scope text[]) TO engram_consent_receiver;


--
-- Name: FUNCTION dispatch_sync_pause(p_control_request_id uuid, p_session_id uuid, p_session_epoch numeric, p_selected_protocol_version text); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.dispatch_sync_pause(p_control_request_id uuid, p_session_id uuid, p_session_epoch numeric, p_selected_protocol_version text) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.dispatch_sync_pause(p_control_request_id uuid, p_session_id uuid, p_session_epoch numeric, p_selected_protocol_version text) TO engram_app;


--
-- Name: FUNCTION emp_time_interval(value tstzrange); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.emp_time_interval(value tstzrange) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.emp_time_interval(value tstzrange) TO engram_app;


--
-- Name: FUNCTION enqueue_belief_projection_outbox(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.enqueue_belief_projection_outbox() FROM PUBLIC;


--
-- Name: FUNCTION enqueue_event_projection_outbox(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.enqueue_event_projection_outbox() FROM PUBLIC;


--
-- Name: FUNCTION guard_claim_edge_v1_parents(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_claim_edge_v1_parents() FROM PUBLIC;


--
-- Name: FUNCTION guard_claim_entity_references(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_claim_entity_references() FROM PUBLIC;


--
-- Name: FUNCTION guard_claim_parent_references(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_claim_parent_references() FROM PUBLIC;


--
-- Name: FUNCTION guard_current_consent_append(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_current_consent_append() FROM PUBLIC;
GRANT ALL ON FUNCTION engram.guard_current_consent_append() TO engram_consent_receiver;


--
-- Name: FUNCTION guard_entity_alias_insert(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_entity_alias_insert() FROM PUBLIC;


--
-- Name: FUNCTION guard_entity_insert(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_entity_insert() FROM PUBLIC;


--
-- Name: FUNCTION guard_entity_merge_member_append(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_entity_merge_member_append() FROM PUBLIC;


--
-- Name: FUNCTION guard_entity_projection_transition_v2(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_entity_projection_transition_v2() FROM PUBLIC;


--
-- Name: FUNCTION guard_entity_registry_header_insert(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_entity_registry_header_insert() FROM PUBLIC;


--
-- Name: FUNCTION guard_entity_registry_reference_insert(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_entity_registry_reference_insert() FROM PUBLIC;


--
-- Name: FUNCTION guard_entity_split_member_append(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_entity_split_member_append() FROM PUBLIC;


--
-- Name: FUNCTION guard_generic_projection_legacy_history(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_generic_projection_legacy_history() FROM PUBLIC;


--
-- Name: FUNCTION guard_generic_projection_sources(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_generic_projection_sources() FROM PUBLIC;


--
-- Name: FUNCTION guard_hub_sync_head(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_hub_sync_head() FROM PUBLIC;


--
-- Name: FUNCTION guard_hub_sync_head_transition(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_hub_sync_head_transition() FROM PUBLIC;


--
-- Name: FUNCTION guard_hub_sync_runtime_observation_close(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_hub_sync_runtime_observation_close() FROM PUBLIC;


--
-- Name: FUNCTION guard_human_entity_split_event(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_human_entity_split_event() FROM PUBLIC;


--
-- Name: FUNCTION guard_identity_hypothesis_member_append(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_identity_hypothesis_member_append() FROM PUBLIC;


--
-- Name: FUNCTION guard_identity_resolution_outcome_insert(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_identity_resolution_outcome_insert() FROM PUBLIC;


--
-- Name: FUNCTION guard_image_memory_correction_audit(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_image_memory_correction_audit() FROM PUBLIC;


--
-- Name: FUNCTION guard_memory_correction_audit_parents(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_memory_correction_audit_parents() FROM PUBLIC;


--
-- Name: FUNCTION guard_robot_manifest_activation(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_robot_manifest_activation() FROM PUBLIC;


--
-- Name: FUNCTION guard_sync_control_audit_event(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_sync_control_audit_event() FROM PUBLIC;


--
-- Name: FUNCTION guard_sync_control_outcome_transition(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_sync_control_outcome_transition() FROM PUBLIC;


--
-- Name: FUNCTION guard_sync_control_request_audit(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.guard_sync_control_request_audit() FROM PUBLIC;


--
-- Name: FUNCTION lock_claim_edge_insertion_scope(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.lock_claim_edge_insertion_scope() FROM PUBLIC;


--
-- Name: FUNCTION lock_current_consent(tenant uuid, site uuid, native_session text, enrollment uuid); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.lock_current_consent(tenant uuid, site uuid, native_session text, enrollment uuid) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.lock_current_consent(tenant uuid, site uuid, native_session text, enrollment uuid) TO engram_consent_receiver;


--
-- Name: FUNCTION lock_homewalk_capability_revocation(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.lock_homewalk_capability_revocation() FROM PUBLIC;


--
-- Name: FUNCTION lock_image_teaching_history(p_tenant uuid, p_site uuid, p_purpose text, p_exclusive boolean); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.lock_image_teaching_history(p_tenant uuid, p_site uuid, p_purpose text, p_exclusive boolean) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.lock_image_teaching_history(p_tenant uuid, p_site uuid, p_purpose text, p_exclusive boolean) TO engram_app;


--
-- Name: FUNCTION prepare_claim_edge_record_time(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.prepare_claim_edge_record_time() FROM PUBLIC;


--
-- Name: FUNCTION prepare_claim_record_time(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.prepare_claim_record_time() FROM PUBLIC;


--
-- Name: FUNCTION prevent_claim_edge_cycle(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.prevent_claim_edge_cycle() FROM PUBLIC;


--
-- Name: FUNCTION protect_swarm_command_identity(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.protect_swarm_command_identity() FROM PUBLIC;


--
-- Name: FUNCTION protect_swarm_mission_definition(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.protect_swarm_mission_definition() FROM PUBLIC;


--
-- Name: FUNCTION protobuf_timestamp_projection(seconds bigint, nanos integer); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.protobuf_timestamp_projection(seconds bigint, nanos integer) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.protobuf_timestamp_projection(seconds bigint, nanos integer) TO engram_app;


--
-- Name: FUNCTION protobuf_timestamp_upper_projection(seconds bigint, nanos integer); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.protobuf_timestamp_upper_projection(seconds bigint, nanos integer) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.protobuf_timestamp_upper_projection(seconds bigint, nanos integer) TO engram_app;


--
-- Name: FUNCTION read_current_consent(ticket bytea, receiver uuid); Type: ACL; Schema: engram; Owner: engram_consent_receiver
--

REVOKE ALL ON FUNCTION engram.read_current_consent(ticket bytea, receiver uuid) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.read_current_consent(ticket bytea, receiver uuid) TO engram_app;


--
-- Name: FUNCTION record_sync_pause_ack(p_control_request_id uuid, p_session_id uuid, p_session_epoch numeric, p_directive_id uuid, p_directive_revision numeric, p_ack_message_id uuid, p_ack_operation_digest bytea, p_status text); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.record_sync_pause_ack(p_control_request_id uuid, p_session_id uuid, p_session_epoch numeric, p_directive_id uuid, p_directive_revision numeric, p_ack_message_id uuid, p_ack_operation_digest bytea, p_status text) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.record_sync_pause_ack(p_control_request_id uuid, p_session_id uuid, p_session_epoch numeric, p_directive_id uuid, p_directive_revision numeric, p_ack_message_id uuid, p_ack_operation_digest bytea, p_status text) TO engram_app;


--
-- Name: FUNCTION reject_immutable_column_rewrite(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.reject_immutable_column_rewrite() FROM PUBLIC;


--
-- Name: FUNCTION reject_immutable_mutation(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.reject_immutable_mutation() FROM PUBLIC;
GRANT ALL ON FUNCTION engram.reject_immutable_mutation() TO engram_consent_receiver;


--
-- Name: FUNCTION reject_v1_belief_current_delete(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.reject_v1_belief_current_delete() FROM PUBLIC;


--
-- Name: FUNCTION reject_v1_belief_key_projection_rewrite(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.reject_v1_belief_key_projection_rewrite() FROM PUBLIC;


--
-- Name: FUNCTION require_belief_lineage_source_v1(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.require_belief_lineage_source_v1() FROM PUBLIC;


--
-- Name: FUNCTION require_complete_mcap_catalog(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.require_complete_mcap_catalog() FROM PUBLIC;


--
-- Name: FUNCTION require_entity_merge_members_v2(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.require_entity_merge_members_v2() FROM PUBLIC;


--
-- Name: FUNCTION require_entity_split_members(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.require_entity_split_members() FROM PUBLIC;


--
-- Name: FUNCTION require_exact_evidence_upload_parent(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.require_exact_evidence_upload_parent() FROM PUBLIC;


--
-- Name: FUNCTION require_generic_projection_event(event_id_to_check uuid, tenant_to_check uuid, site_to_check uuid, purpose_to_check text, historical_claim_id uuid); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.require_generic_projection_event(event_id_to_check uuid, tenant_to_check uuid, site_to_check uuid, purpose_to_check text, historical_claim_id uuid) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.require_generic_projection_event(event_id_to_check uuid, tenant_to_check uuid, site_to_check uuid, purpose_to_check text, historical_claim_id uuid) TO engram_app;
GRANT ALL ON FUNCTION engram.require_generic_projection_event(event_id_to_check uuid, tenant_to_check uuid, site_to_check uuid, purpose_to_check text, historical_claim_id uuid) TO engram_readonly;


--
-- Name: FUNCTION require_generic_projection_sources(anchor_id uuid); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.require_generic_projection_sources(anchor_id uuid) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.require_generic_projection_sources(anchor_id uuid) TO engram_app;
GRANT ALL ON FUNCTION engram.require_generic_projection_sources(anchor_id uuid) TO engram_readonly;


--
-- Name: FUNCTION require_generic_projection_visibility(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.require_generic_projection_visibility() FROM PUBLIC;
GRANT ALL ON FUNCTION engram.require_generic_projection_visibility() TO engram_app;
GRANT ALL ON FUNCTION engram.require_generic_projection_visibility() TO engram_readonly;


--
-- Name: FUNCTION require_identity_hypothesis_candidates(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.require_identity_hypothesis_candidates() FROM PUBLIC;


--
-- Name: FUNCTION require_identity_resolution_outcome(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.require_identity_resolution_outcome() FROM PUBLIC;


--
-- Name: FUNCTION require_image_correction_audit_visibility(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.require_image_correction_audit_visibility() FROM PUBLIC;
GRANT ALL ON FUNCTION engram.require_image_correction_audit_visibility() TO engram_app;


--
-- Name: FUNCTION require_image_teaching_history(p_tenant uuid, p_site uuid, p_purpose text); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.require_image_teaching_history(p_tenant uuid, p_site uuid, p_purpose text) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.require_image_teaching_history(p_tenant uuid, p_site uuid, p_purpose text) TO engram_app;


--
-- Name: FUNCTION require_site_event_admission(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.require_site_event_admission() FROM PUBLIC;


--
-- Name: FUNCTION stamp_belief_history_recorded_at(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.stamp_belief_history_recorded_at() FROM PUBLIC;


--
-- Name: FUNCTION stamp_homewalk_model_recorded_at(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.stamp_homewalk_model_recorded_at() FROM PUBLIC;


--
-- Name: FUNCTION sync_control_request_hash(request_control_request_id uuid, request_tenant_id uuid, request_site_id uuid, request_robot_id uuid, request_robot_boot_id uuid, request_requested_by uuid, request_trace_id bytea, request_lane text, request_command_type text, request_reason text, request_requested_at timestamp with time zone, request_expires_at timestamp with time zone, request_authorization_profile text, request_audit_event_id uuid, request_purpose text); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.sync_control_request_hash(request_control_request_id uuid, request_tenant_id uuid, request_site_id uuid, request_robot_id uuid, request_robot_boot_id uuid, request_requested_by uuid, request_trace_id bytea, request_lane text, request_command_type text, request_reason text, request_requested_at timestamp with time zone, request_expires_at timestamp with time zone, request_authorization_profile text, request_audit_event_id uuid, request_purpose text) FROM PUBLIC;


--
-- Name: FUNCTION verify_belief_projection_revision(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.verify_belief_projection_revision() FROM PUBLIC;


--
-- Name: FUNCTION homewalk_runtime_logins_valid(require_dedicated boolean); Type: ACL; Schema: engram_meta; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram_meta.homewalk_runtime_logins_valid(require_dedicated boolean) FROM PUBLIC;


--
-- Name: TABLE action_outcome_evidence; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.action_outcome_evidence TO engram_app;
GRANT SELECT ON TABLE engram.action_outcome_evidence TO engram_readonly;


--
-- Name: TABLE action_outcomes; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.action_outcomes TO engram_app;
GRANT SELECT ON TABLE engram.action_outcomes TO engram_readonly;


--
-- Name: TABLE action_proposal_beliefs; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.action_proposal_beliefs TO engram_app;
GRANT SELECT ON TABLE engram.action_proposal_beliefs TO engram_readonly;


--
-- Name: TABLE action_proposal_claims; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.action_proposal_claims TO engram_app;
GRANT SELECT ON TABLE engram.action_proposal_claims TO engram_readonly;


--
-- Name: TABLE action_proposals; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.action_proposals TO engram_app;
GRANT SELECT ON TABLE engram.action_proposals TO engram_readonly;


--
-- Name: TABLE actors; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT ON TABLE engram.actors TO engram_app;
GRANT SELECT ON TABLE engram.actors TO engram_readonly;
GRANT SELECT ON TABLE engram.actors TO engram_consent_receiver;


--
-- Name: TABLE audit_events; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.audit_events TO engram_app;
GRANT SELECT ON TABLE engram.audit_events TO engram_readonly;


--
-- Name: TABLE authorization_decisions; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.authorization_decisions TO engram_app;
GRANT SELECT ON TABLE engram.authorization_decisions TO engram_readonly;


--
-- Name: TABLE belief_current_claim_edges; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT,DELETE ON TABLE engram.belief_current_claim_edges TO engram_app;
GRANT SELECT ON TABLE engram.belief_current_claim_edges TO engram_readonly;


--
-- Name: TABLE belief_current_claims; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT,DELETE ON TABLE engram.belief_current_claims TO engram_app;
GRANT SELECT ON TABLE engram.belief_current_claims TO engram_readonly;


--
-- Name: TABLE belief_current_unresolved_claims; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT,DELETE ON TABLE engram.belief_current_unresolved_claims TO engram_app;
GRANT SELECT ON TABLE engram.belief_current_unresolved_claims TO engram_readonly;


--
-- Name: TABLE belief_history; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.belief_history TO engram_app;
GRANT SELECT ON TABLE engram.belief_history TO engram_readonly;


--
-- Name: TABLE belief_history_claim_edges; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.belief_history_claim_edges TO engram_app;
GRANT SELECT ON TABLE engram.belief_history_claim_edges TO engram_readonly;


--
-- Name: TABLE belief_history_claims; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.belief_history_claims TO engram_app;
GRANT SELECT ON TABLE engram.belief_history_claims TO engram_readonly;


--
-- Name: TABLE belief_history_replay_claim_edges; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.belief_history_replay_claim_edges TO engram_app;
GRANT SELECT ON TABLE engram.belief_history_replay_claim_edges TO engram_readonly;


--
-- Name: TABLE belief_history_replay_claims; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.belief_history_replay_claims TO engram_app;
GRANT SELECT ON TABLE engram.belief_history_replay_claims TO engram_readonly;


--
-- Name: TABLE belief_history_replay_validators; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.belief_history_replay_validators TO engram_app;
GRANT SELECT ON TABLE engram.belief_history_replay_validators TO engram_readonly;


--
-- Name: TABLE belief_history_unresolved_claims; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.belief_history_unresolved_claims TO engram_app;
GRANT SELECT ON TABLE engram.belief_history_unresolved_claims TO engram_readonly;


--
-- Name: TABLE belief_history_validator_snapshots; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.belief_history_validator_snapshots TO engram_app;
GRANT SELECT ON TABLE engram.belief_history_validator_snapshots TO engram_readonly;


--
-- Name: TABLE belief_projection_outbox; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT ON TABLE engram.belief_projection_outbox TO engram_app;
GRANT SELECT ON TABLE engram.belief_projection_outbox TO engram_readonly;


--
-- Name: SEQUENCE belief_projection_outbox_outbox_sequence_seq; Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON SEQUENCE engram.belief_projection_outbox_outbox_sequence_seq FROM engram_owner;
GRANT USAGE ON SEQUENCE engram.belief_projection_outbox_outbox_sequence_seq TO engram_owner;


--
-- Name: TABLE beliefs_current; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT,DELETE ON TABLE engram.beliefs_current TO engram_app;
GRANT SELECT ON TABLE engram.beliefs_current TO engram_readonly;


--
-- Name: COLUMN beliefs_current.selected_value; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(selected_value) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.alternative_values; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(alternative_values) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.probability; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(probability) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.status; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(status) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.valid_time; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(valid_time) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.computed_at; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(computed_at) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.projection_version; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(projection_version) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.adjudicator_version; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(adjudicator_version) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.independent_evidence_count; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(independent_evidence_count) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.organization_scope_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(organization_scope_id) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.household_scope_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(household_scope_id) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.user_scope_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(user_scope_id) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.robot_scope_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(robot_scope_id) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.task_scope_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(task_scope_id) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.purpose_scope; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(purpose_scope) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.scope_time; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(scope_time) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.privacy_class; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(privacy_class) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.actionability_summary; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(actionability_summary) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.selected_value_protobuf; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(selected_value_protobuf) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.selected_value_sha256; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(selected_value_sha256) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.alternative_value_protobufs; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(alternative_value_protobufs) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.alternative_value_sha256s; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(alternative_value_sha256s) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.canonical_v1_bytes; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(canonical_v1_bytes) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.canonical_v1_sha256; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(canonical_v1_sha256) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.projection_input_sha256; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(projection_input_sha256) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.projection_output_sha256; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(projection_output_sha256) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.projection_revision; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(projection_revision) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.latest_belief_history_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(latest_belief_history_id) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.projection_artifact_name; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(projection_artifact_name) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.projection_artifact_sha256; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(projection_artifact_sha256) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.adjudicator_artifact_name; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(adjudicator_artifact_name) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.adjudicator_artifact_sha256; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(adjudicator_artifact_sha256) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.valid_from_seconds; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(valid_from_seconds) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.valid_from_nanos; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(valid_from_nanos) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.valid_until_seconds; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(valid_until_seconds) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.valid_until_nanos; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(valid_until_nanos) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.scope_valid_from_seconds; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(scope_valid_from_seconds) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.scope_valid_from_nanos; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(scope_valid_from_nanos) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.scope_valid_until_seconds; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(scope_valid_until_seconds) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.scope_valid_until_nanos; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(scope_valid_until_nanos) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.evaluated_at_seconds; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(evaluated_at_seconds) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.evaluated_at_nanos; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(evaluated_at_nanos) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.computed_at_seconds; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(computed_at_seconds) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.computed_at_nanos; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(computed_at_nanos) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.expected_supporting_claim_count; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(expected_supporting_claim_count) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.expected_contradicting_claim_count; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(expected_contradicting_claim_count) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.expected_unresolved_claim_count; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(expected_unresolved_claim_count) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.expected_claim_edge_count; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(expected_claim_edge_count) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.expected_validator_snapshot_count; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(expected_validator_snapshot_count) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.lineage_manifest_sha256; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(lineage_manifest_sha256) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: COLUMN beliefs_current.visibility_groups; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(visibility_groups) ON TABLE engram.beliefs_current TO engram_app;


--
-- Name: TABLE claim_edges; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.claim_edges TO engram_app;
GRANT SELECT ON TABLE engram.claim_edges TO engram_readonly;


--
-- Name: TABLE claims; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.claims TO engram_app;
GRANT SELECT ON TABLE engram.claims TO engram_readonly;


--
-- Name: TABLE commitments; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.commitments TO engram_app;
GRANT SELECT ON TABLE engram.commitments TO engram_readonly;


--
-- Name: COLUMN commitments.assigned_to; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(assigned_to) ON TABLE engram.commitments TO engram_app;


--
-- Name: COLUMN commitments.deadline; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(deadline) ON TABLE engram.commitments TO engram_app;


--
-- Name: COLUMN commitments.priority; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(priority) ON TABLE engram.commitments TO engram_app;


--
-- Name: COLUMN commitments.status; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(status) ON TABLE engram.commitments TO engram_app;


--
-- Name: COLUMN commitments.completion_event_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(completion_event_id) ON TABLE engram.commitments TO engram_app;


--
-- Name: COLUMN commitments.cancel_event_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(cancel_event_id) ON TABLE engram.commitments TO engram_app;


--
-- Name: COLUMN commitments.purpose_scope; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(purpose_scope) ON TABLE engram.commitments TO engram_app;


--
-- Name: TABLE entities; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.entities TO engram_app;
GRANT SELECT ON TABLE engram.entities TO engram_readonly;


--
-- Name: COLUMN entities.entity_type; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(entity_type) ON TABLE engram.entities TO engram_app;


--
-- Name: COLUMN entities.canonical_name; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(canonical_name) ON TABLE engram.entities TO engram_app;


--
-- Name: COLUMN entities.display_name; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(display_name) ON TABLE engram.entities TO engram_app;


--
-- Name: COLUMN entities.status; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(status) ON TABLE engram.entities TO engram_app;


--
-- Name: COLUMN entities.retired_at; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(retired_at) ON TABLE engram.entities TO engram_app;


--
-- Name: COLUMN entities.metadata; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(metadata) ON TABLE engram.entities TO engram_app;


--
-- Name: COLUMN entities.privacy_scope; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(privacy_scope) ON TABLE engram.entities TO engram_app;


--
-- Name: COLUMN entities.purpose_scope; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(purpose_scope) ON TABLE engram.entities TO engram_app;


--
-- Name: COLUMN entities.merge_target_entity_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(merge_target_entity_id) ON TABLE engram.entities TO engram_app;


--
-- Name: COLUMN entities.current_merge_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(current_merge_id) ON TABLE engram.entities TO engram_app;


--
-- Name: TABLE entity_aliases; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.entity_aliases TO engram_app;
GRANT SELECT ON TABLE engram.entity_aliases TO engram_readonly;


--
-- Name: TABLE entity_merge_affected_claims; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.entity_merge_affected_claims TO engram_app;
GRANT SELECT ON TABLE engram.entity_merge_affected_claims TO engram_readonly;


--
-- Name: TABLE entity_merge_evidence_segments; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.entity_merge_evidence_segments TO engram_app;
GRANT SELECT ON TABLE engram.entity_merge_evidence_segments TO engram_readonly;


--
-- Name: TABLE entity_merge_sources; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.entity_merge_sources TO engram_app;
GRANT SELECT ON TABLE engram.entity_merge_sources TO engram_readonly;


--
-- Name: TABLE entity_merges; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.entity_merges TO engram_app;
GRANT SELECT ON TABLE engram.entity_merges TO engram_readonly;


--
-- Name: TABLE entity_split_affected_claims; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.entity_split_affected_claims TO engram_app;
GRANT SELECT ON TABLE engram.entity_split_affected_claims TO engram_readonly;


--
-- Name: TABLE entity_split_evidence_segments; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.entity_split_evidence_segments TO engram_app;
GRANT SELECT ON TABLE engram.entity_split_evidence_segments TO engram_readonly;


--
-- Name: TABLE entity_split_targets; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.entity_split_targets TO engram_app;
GRANT SELECT ON TABLE engram.entity_split_targets TO engram_readonly;


--
-- Name: TABLE entity_splits; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.entity_splits TO engram_app;
GRANT SELECT ON TABLE engram.entity_splits TO engram_readonly;


--
-- Name: TABLE event_admission_records; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.event_admission_records TO engram_app;
GRANT SELECT ON TABLE engram.event_admission_records TO engram_readonly;
GRANT SELECT ON TABLE engram.event_admission_records TO engram_consent_receiver;


--
-- Name: TABLE event_causal_parents; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.event_causal_parents TO engram_app;
GRANT SELECT ON TABLE engram.event_causal_parents TO engram_readonly;


--
-- Name: TABLE event_evidence_segments; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.event_evidence_segments TO engram_app;
GRANT SELECT ON TABLE engram.event_evidence_segments TO engram_readonly;


--
-- Name: TABLE event_mcap_evidence_references; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.event_mcap_evidence_references TO engram_app;
GRANT SELECT ON TABLE engram.event_mcap_evidence_references TO engram_readonly;


--
-- Name: TABLE event_projection_outbox; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT ON TABLE engram.event_projection_outbox TO engram_app;
GRANT SELECT ON TABLE engram.event_projection_outbox TO engram_readonly;


--
-- Name: SEQUENCE event_projection_outbox_outbox_sequence_seq; Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON SEQUENCE engram.event_projection_outbox_outbox_sequence_seq FROM engram_owner;
GRANT USAGE ON SEQUENCE engram.event_projection_outbox_outbox_sequence_seq TO engram_owner;


--
-- Name: TABLE event_quarantine; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.event_quarantine TO engram_app;


--
-- Name: TABLE events; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.events TO engram_app;
GRANT SELECT ON TABLE engram.events TO engram_readonly;
GRANT SELECT ON TABLE engram.events TO engram_consent_receiver;


--
-- Name: TABLE evidence_objects; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.evidence_objects TO engram_app;
GRANT SELECT ON TABLE engram.evidence_objects TO engram_readonly;
GRANT SELECT ON TABLE engram.evidence_objects TO engram_consent_receiver;


--
-- Name: TABLE evidence_segments; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.evidence_segments TO engram_app;
GRANT SELECT ON TABLE engram.evidence_segments TO engram_readonly;


--
-- Name: TABLE homewalk_capability_grants; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_capability_grants TO engram_app;


--
-- Name: TABLE homewalk_capability_revocations; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_capability_revocations TO engram_app;


--
-- Name: TABLE homewalk_consent_deletion_outbox; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_consent_deletion_outbox TO engram_consent_receiver;


--
-- Name: TABLE homewalk_consent_enrollments; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_consent_enrollments TO engram_consent_receiver;


--
-- Name: TABLE homewalk_consent_heads; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_consent_heads TO engram_consent_receiver;


--
-- Name: TABLE homewalk_consent_manifest_bindings; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_consent_manifest_bindings TO engram_consent_receiver;


--
-- Name: TABLE homewalk_consent_read_requests; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_consent_read_requests TO engram_consent_receiver;


--
-- Name: TABLE homewalk_consent_sources; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_consent_sources TO engram_consent_receiver;


--
-- Name: TABLE homewalk_external_identities; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_external_identities TO engram_app;


--
-- Name: TABLE homewalk_identity_evidence; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_identity_evidence TO engram_app;


--
-- Name: TABLE homewalk_identity_reviews; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_identity_reviews TO engram_app;


--
-- Name: TABLE homewalk_image_identities; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_image_identities TO engram_app;


--
-- Name: TABLE homewalk_image_teachings; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_image_teachings TO engram_app;


--
-- Name: TABLE homewalk_import_keys; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_import_keys TO engram_app;


--
-- Name: TABLE homewalk_import_receipts; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_import_receipts TO engram_app;


--
-- Name: TABLE homewalk_imports; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_imports TO engram_app;


--
-- Name: TABLE homewalk_model_bindings; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_model_bindings TO engram_app;


--
-- Name: TABLE homewalk_model_registrar_profiles; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_model_registrar_profiles TO engram_app;


--
-- Name: TABLE homewalk_source_admissions; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.homewalk_source_admissions TO engram_app;


--
-- Name: TABLE hub_evidence_durability_receipts; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.hub_evidence_durability_receipts TO engram_app;
GRANT SELECT ON TABLE engram.hub_evidence_durability_receipts TO engram_readonly;


--
-- Name: TABLE hub_evidence_upload_observations; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.hub_evidence_upload_observations TO engram_app;
GRANT SELECT ON TABLE engram.hub_evidence_upload_observations TO engram_readonly;


--
-- Name: TABLE hub_evidence_upload_tickets; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.hub_evidence_upload_tickets TO engram_app;
GRANT SELECT ON TABLE engram.hub_evidence_upload_tickets TO engram_readonly;


--
-- Name: TABLE hub_sync_checkpoints; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.hub_sync_checkpoints TO engram_app;


--
-- Name: TABLE hub_sync_event_results; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.hub_sync_event_results TO engram_app;


--
-- Name: TABLE hub_sync_heads; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.hub_sync_heads TO engram_app;


--
-- Name: COLUMN hub_sync_heads.active_session_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(active_session_id) ON TABLE engram.hub_sync_heads TO engram_app;


--
-- Name: COLUMN hub_sync_heads.active_session_epoch; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(active_session_epoch) ON TABLE engram.hub_sync_heads TO engram_app;


--
-- Name: COLUMN hub_sync_heads.current_cursor_token; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(current_cursor_token) ON TABLE engram.hub_sync_heads TO engram_app;


--
-- Name: COLUMN hub_sync_heads.cursor_receipt_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(cursor_receipt_id) ON TABLE engram.hub_sync_heads TO engram_app;


--
-- Name: COLUMN hub_sync_heads.resolved_through_source_sequence; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(resolved_through_source_sequence) ON TABLE engram.hub_sync_heads TO engram_app;


--
-- Name: COLUMN hub_sync_heads.durable_watermark; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(durable_watermark) ON TABLE engram.hub_sync_heads TO engram_app;


--
-- Name: COLUMN hub_sync_heads.updated_at; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(updated_at) ON TABLE engram.hub_sync_heads TO engram_app;


--
-- Name: TABLE hub_sync_operations; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.hub_sync_operations TO engram_app;


--
-- Name: TABLE hub_sync_runtime_observations; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.hub_sync_runtime_observations TO engram_app;
GRANT SELECT ON TABLE engram.hub_sync_runtime_observations TO engram_readonly;


--
-- Name: TABLE hub_sync_sessions; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.hub_sync_sessions TO engram_app;


--
-- Name: TABLE identity_hypotheses; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.identity_hypotheses TO engram_app;
GRANT SELECT ON TABLE engram.identity_hypotheses TO engram_readonly;


--
-- Name: TABLE identity_hypothesis_candidates; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.identity_hypothesis_candidates TO engram_app;
GRANT SELECT ON TABLE engram.identity_hypothesis_candidates TO engram_readonly;


--
-- Name: TABLE identity_hypothesis_evidence_segments; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.identity_hypothesis_evidence_segments TO engram_app;
GRANT SELECT ON TABLE engram.identity_hypothesis_evidence_segments TO engram_readonly;


--
-- Name: TABLE identity_resolution_outcomes; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.identity_resolution_outcomes TO engram_app;
GRANT SELECT ON TABLE engram.identity_resolution_outcomes TO engram_readonly;


--
-- Name: TABLE mcap_catalogs; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.mcap_catalogs TO engram_app;
GRANT SELECT ON TABLE engram.mcap_catalogs TO engram_readonly;


--
-- Name: TABLE mcap_channels; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.mcap_channels TO engram_app;
GRANT SELECT ON TABLE engram.mcap_channels TO engram_readonly;


--
-- Name: TABLE mcap_messages; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.mcap_messages TO engram_app;
GRANT SELECT ON TABLE engram.mcap_messages TO engram_readonly;


--
-- Name: TABLE mcap_metadata_records; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.mcap_metadata_records TO engram_app;
GRANT SELECT ON TABLE engram.mcap_metadata_records TO engram_readonly;


--
-- Name: TABLE mcap_schemas; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.mcap_schemas TO engram_app;
GRANT SELECT ON TABLE engram.mcap_schemas TO engram_readonly;


--
-- Name: TABLE memory_correction_audit; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT ON TABLE engram.memory_correction_audit TO engram_app;
GRANT SELECT ON TABLE engram.memory_correction_audit TO engram_readonly;


--
-- Name: COLUMN memory_correction_audit.correction_event_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT INSERT(correction_event_id) ON TABLE engram.memory_correction_audit TO engram_app;


--
-- Name: COLUMN memory_correction_audit.tenant_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT INSERT(tenant_id) ON TABLE engram.memory_correction_audit TO engram_app;


--
-- Name: COLUMN memory_correction_audit.site_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT INSERT(site_id) ON TABLE engram.memory_correction_audit TO engram_app;


--
-- Name: COLUMN memory_correction_audit.target_claim_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT INSERT(target_claim_id) ON TABLE engram.memory_correction_audit TO engram_app;


--
-- Name: COLUMN memory_correction_audit.new_claim_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT INSERT(new_claim_id) ON TABLE engram.memory_correction_audit TO engram_app;


--
-- Name: COLUMN memory_correction_audit.corrects_edge_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT INSERT(corrects_edge_id) ON TABLE engram.memory_correction_audit TO engram_app;


--
-- Name: COLUMN memory_correction_audit.evidence_edge_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT INSERT(evidence_edge_id) ON TABLE engram.memory_correction_audit TO engram_app;


--
-- Name: COLUMN memory_correction_audit.actor_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT INSERT(actor_id) ON TABLE engram.memory_correction_audit TO engram_app;


--
-- Name: COLUMN memory_correction_audit.authority_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT INSERT(authority_id) ON TABLE engram.memory_correction_audit TO engram_app;


--
-- Name: COLUMN memory_correction_audit.authority_epoch; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT INSERT(authority_epoch) ON TABLE engram.memory_correction_audit TO engram_app;


--
-- Name: COLUMN memory_correction_audit.trace_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT INSERT(trace_id) ON TABLE engram.memory_correction_audit TO engram_app;


--
-- Name: COLUMN memory_correction_audit.purpose_scope; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT INSERT(purpose_scope) ON TABLE engram.memory_correction_audit TO engram_app;


--
-- Name: COLUMN memory_correction_audit.audit_contract_version; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT INSERT(audit_contract_version) ON TABLE engram.memory_correction_audit TO engram_app;


--
-- Name: COLUMN memory_correction_audit.image_root_claim_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT INSERT(image_root_claim_id) ON TABLE engram.memory_correction_audit TO engram_app;


--
-- Name: COLUMN memory_correction_audit.controller_grant_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT INSERT(controller_grant_id) ON TABLE engram.memory_correction_audit TO engram_app;


--
-- Name: TABLE procedure_assessment_access_receipts; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.procedure_assessment_access_receipts TO engram_app;
GRANT SELECT ON TABLE engram.procedure_assessment_access_receipts TO engram_readonly;


--
-- Name: TABLE procedure_demonstrations; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.procedure_demonstrations TO engram_app;
GRANT SELECT ON TABLE engram.procedure_demonstrations TO engram_readonly;


--
-- Name: TABLE procedure_run_assessments; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.procedure_run_assessments TO engram_app;
GRANT SELECT ON TABLE engram.procedure_run_assessments TO engram_readonly;


--
-- Name: TABLE procedure_run_cancel_requests; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.procedure_run_cancel_requests TO engram_app;
GRANT SELECT ON TABLE engram.procedure_run_cancel_requests TO engram_readonly;


--
-- Name: TABLE procedure_run_receipts; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.procedure_run_receipts TO engram_app;
GRANT SELECT ON TABLE engram.procedure_run_receipts TO engram_readonly;


--
-- Name: TABLE procedure_run_reservations; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.procedure_run_reservations TO engram_app;
GRANT SELECT ON TABLE engram.procedure_run_reservations TO engram_readonly;


--
-- Name: TABLE procedure_source_outcomes; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.procedure_source_outcomes TO engram_app;
GRANT SELECT ON TABLE engram.procedure_source_outcomes TO engram_readonly;


--
-- Name: TABLE procedures; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.procedures TO engram_app;
GRANT SELECT ON TABLE engram.procedures TO engram_readonly;


--
-- Name: TABLE robot_manifest_activations; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT ON TABLE engram.robot_manifest_activations TO engram_app;
GRANT SELECT ON TABLE engram.robot_manifest_activations TO engram_readonly;


--
-- Name: TABLE robot_manifest_active; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.robot_manifest_active TO engram_app;
GRANT SELECT ON TABLE engram.robot_manifest_active TO engram_readonly;


--
-- Name: COLUMN robot_manifest_active.active_manifest_version; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(active_manifest_version) ON TABLE engram.robot_manifest_active TO engram_app;


--
-- Name: COLUMN robot_manifest_active.activation_generation; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT UPDATE(activation_generation) ON TABLE engram.robot_manifest_active TO engram_app;


--
-- Name: TABLE robot_manifest_versions; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.robot_manifest_versions TO engram_app;
GRANT SELECT ON TABLE engram.robot_manifest_versions TO engram_readonly;


--
-- Name: TABLE site_event_local_policy; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.site_event_local_policy TO engram_app;
GRANT SELECT ON TABLE engram.site_event_local_policy TO engram_consent_receiver;


--
-- Name: TABLE sites; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT ON TABLE engram.sites TO engram_app;
GRANT SELECT ON TABLE engram.sites TO engram_readonly;


--
-- Name: TABLE swarm_command_outbox; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT,UPDATE ON TABLE engram.swarm_command_outbox TO engram_app;


--
-- Name: TABLE swarm_execution_policies; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.swarm_execution_policies TO engram_app;


--
-- Name: TABLE swarm_execution_profiles; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.swarm_execution_profiles TO engram_app;


--
-- Name: TABLE swarm_execution_reports; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.swarm_execution_reports TO engram_app;


--
-- Name: TABLE swarm_execution_requests; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.swarm_execution_requests TO engram_app;


--
-- Name: TABLE swarm_execution_verifications; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.swarm_execution_verifications TO engram_app;


--
-- Name: TABLE swarm_mission_history; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.swarm_mission_history TO engram_app;


--
-- Name: TABLE swarm_missions; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT,UPDATE ON TABLE engram.swarm_missions TO engram_app;


--
-- Name: TABLE swarm_observations; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.swarm_observations TO engram_app;


--
-- Name: TABLE swarm_operations; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.swarm_operations TO engram_app;


--
-- Name: TABLE swarm_resources; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT,DELETE,UPDATE ON TABLE engram.swarm_resources TO engram_app;


--
-- Name: TABLE swarm_robots; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT,DELETE,UPDATE ON TABLE engram.swarm_robots TO engram_app;


--
-- Name: TABLE swarm_tasks; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT,DELETE,UPDATE ON TABLE engram.swarm_tasks TO engram_app;


--
-- Name: TABLE sync_control_audit_events; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT ON TABLE engram.sync_control_audit_events TO engram_app;
GRANT SELECT ON TABLE engram.sync_control_audit_events TO engram_readonly;


--
-- Name: TABLE sync_control_outcomes; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT ON TABLE engram.sync_control_outcomes TO engram_readonly;


--
-- Name: COLUMN sync_control_outcomes.outcome_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT(outcome_id) ON TABLE engram.sync_control_outcomes TO engram_app;


--
-- Name: COLUMN sync_control_outcomes.tenant_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT(tenant_id) ON TABLE engram.sync_control_outcomes TO engram_app;


--
-- Name: COLUMN sync_control_outcomes.site_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT(site_id) ON TABLE engram.sync_control_outcomes TO engram_app;


--
-- Name: COLUMN sync_control_outcomes.robot_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT(robot_id) ON TABLE engram.sync_control_outcomes TO engram_app;


--
-- Name: COLUMN sync_control_outcomes.robot_boot_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT(robot_boot_id) ON TABLE engram.sync_control_outcomes TO engram_app;


--
-- Name: COLUMN sync_control_outcomes.control_request_id; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT(control_request_id) ON TABLE engram.sync_control_outcomes TO engram_app;


--
-- Name: COLUMN sync_control_outcomes.status; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT(status) ON TABLE engram.sync_control_outcomes TO engram_app;


--
-- Name: COLUMN sync_control_outcomes.observed_at; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT(observed_at) ON TABLE engram.sync_control_outcomes TO engram_app;


--
-- Name: COLUMN sync_control_outcomes.reason_code; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT(reason_code) ON TABLE engram.sync_control_outcomes TO engram_app;


--
-- Name: COLUMN sync_control_outcomes.purpose; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT(purpose) ON TABLE engram.sync_control_outcomes TO engram_app;


--
-- Name: COLUMN sync_control_outcomes.purpose_scope; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT(purpose_scope) ON TABLE engram.sync_control_outcomes TO engram_app;


--
-- Name: TABLE sync_control_requests; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT ON TABLE engram.sync_control_requests TO engram_app;
GRANT SELECT ON TABLE engram.sync_control_requests TO engram_readonly;


--
-- PostgreSQL database dump complete
--

\unrestrict 456cf34595a0c6d0102cd40c1c82953b2a1a6d00543afe59bce32313ceb121c8

