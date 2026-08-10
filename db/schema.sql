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
-- Name: emp_time_interval(tstzrange); Type: FUNCTION; Schema: engram; Owner: engram_owner
--

CREATE FUNCTION engram.emp_time_interval(value tstzrange) RETURNS boolean
    LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE
    SET search_path TO 'pg_catalog'
    RETURN ((NOT isempty(value)) AND (lower(value) IS NOT NULL) AND isfinite(lower(value)) AND lower_inc(value) AND ((upper(value) IS NULL) OR (isfinite(upper(value)) AND (NOT upper_inc(value)))));


ALTER FUNCTION engram.emp_time_interval(value tstzrange) OWNER TO engram_owner;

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
-- Name: belief_current_claims; Type: TABLE; Schema: engram; Owner: engram_owner
--

CREATE TABLE engram.belief_current_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    claim_id uuid NOT NULL,
    relationship engram.claim_edge_kind NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT belief_current_claims_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT belief_current_claims_relationship_check CHECK ((relationship = ANY (ARRAY['SUPPORTS'::engram.claim_edge_kind, 'CONTRADICTS'::engram.claim_edge_kind])))
);

ALTER TABLE ONLY engram.belief_current_claims FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.belief_current_claims OWNER TO engram_owner;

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
    CONSTRAINT belief_history_belief_history_id_check CHECK ((NOT (uuid_extract_version(belief_history_id) IS DISTINCT FROM 7))),
    CONSTRAINT belief_history_belief_id_check CHECK ((NOT (uuid_extract_version(belief_id) IS DISTINCT FROM 7))),
    CONSTRAINT belief_history_projection_version_check CHECK ((btrim(projection_version) <> ''::text)),
    CONSTRAINT belief_history_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT belief_history_snapshot_check CHECK ((jsonb_typeof(snapshot) = 'object'::text))
);

ALTER TABLE ONLY engram.belief_history FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.belief_history OWNER TO engram_owner;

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
    CONSTRAINT belief_history_claims_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT belief_history_claims_relationship_check CHECK ((relationship = ANY (ARRAY['SUPPORTS'::engram.claim_edge_kind, 'CONTRADICTS'::engram.claim_edge_kind])))
);

ALTER TABLE ONLY engram.belief_history_claims FORCE ROW LEVEL SECURITY;


ALTER TABLE engram.belief_history_claims OWNER TO engram_owner;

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
    CONSTRAINT beliefs_current_actionability_summary_check CHECK ((jsonb_typeof(actionability_summary) = 'object'::text)),
    CONSTRAINT beliefs_current_adjudicator_version_check CHECK ((btrim(adjudicator_version) <> ''::text)),
    CONSTRAINT beliefs_current_alternative_values_check CHECK ((jsonb_typeof(alternative_values) = 'array'::text)),
    CONSTRAINT beliefs_current_belief_id_check CHECK ((NOT (uuid_extract_version(belief_id) IS DISTINCT FROM 7))),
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
    to_claim_id uuid NOT NULL,
    edge_kind engram.claim_edge_kind NOT NULL,
    source_event_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT claim_edges_check CHECK ((from_claim_id <> to_claim_id)),
    CONSTRAINT claim_edges_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0))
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
    CONSTRAINT claims_check CHECK ((num_nonnulls(object_entity_id, scalar_text, scalar_integer, scalar_float, scalar_boolean, scalar_timestamp, scalar_duration, scalar_geometry, extension_value) = 1)),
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
    CONSTRAINT entities_check CHECK (((retired_at IS NULL) OR (retired_at >= created_at))),
    CONSTRAINT entities_entity_id_check CHECK ((NOT (uuid_extract_version(entity_id) IS DISTINCT FROM 7))),
    CONSTRAINT entities_entity_type_check CHECK ((btrim(entity_type) <> ''::text)),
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
    source_actor_id uuid NOT NULL,
    received_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    protobuf bytea NOT NULL,
    wire_sha256 bytea NOT NULL,
    reason_code text NOT NULL,
    privacy_class engram.privacy_class NOT NULL,
    retention_class engram.retention_class NOT NULL,
    admission_scope text DEFAULT 'local-development-only'::text NOT NULL,
    purpose_scope text[] NOT NULL,
    CONSTRAINT event_quarantine_admission_scope_check CHECK ((admission_scope = 'local-development-only'::text)),
    CONSTRAINT event_quarantine_check CHECK ((wire_sha256 = public.digest(protobuf, 'sha256'::text))),
    CONSTRAINT event_quarantine_protobuf_check CHECK (((octet_length(protobuf) >= 1) AND (octet_length(protobuf) <= 1048576))),
    CONSTRAINT event_quarantine_purpose_scope_check CHECK ((cardinality(purpose_scope) > 0)),
    CONSTRAINT event_quarantine_quarantine_id_check CHECK ((NOT (uuid_extract_version(quarantine_id) IS DISTINCT FROM 7))),
    CONSTRAINT event_quarantine_reason_code_check CHECK ((reason_code ~ '^[A-Z][A-Z0-9_]*$'::text)),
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
-- Name: belief_current_claims belief_current_claims_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_current_claims
    ADD CONSTRAINT belief_current_claims_pkey PRIMARY KEY (tenant_id, site_id, belief_id, claim_id, relationship);


--
-- Name: belief_history_claims belief_history_claims_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history_claims
    ADD CONSTRAINT belief_history_claims_pkey PRIMARY KEY (tenant_id, site_id, belief_history_id, claim_id, relationship);


--
-- Name: belief_history belief_history_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history
    ADD CONSTRAINT belief_history_pkey PRIMARY KEY (belief_history_id);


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
-- Name: claim_edges claim_edges_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claim_edges
    ADD CONSTRAINT claim_edges_pkey PRIMARY KEY (tenant_id, site_id, from_claim_id, to_claim_id, edge_kind);


--
-- Name: claims claims_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.claims
    ADD CONSTRAINT claims_pkey PRIMARY KEY (claim_id);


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
-- Name: tenants tenants_pkey; Type: CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.tenants
    ADD CONSTRAINT tenants_pkey PRIMARY KEY (tenant_id);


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
-- Name: beliefs_current_lookup_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX beliefs_current_lookup_idx ON engram.beliefs_current USING btree (tenant_id, site_id, subject_entity_id, predicate);


--
-- Name: claims_subject_predicate_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX claims_subject_predicate_idx ON engram.claims USING btree (tenant_id, site_id, subject_entity_id, predicate, recorded_at);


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
-- Name: event_projection_outbox_scope_sequence_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX event_projection_outbox_scope_sequence_idx ON engram.event_projection_outbox USING btree (tenant_id, site_id, outbox_sequence);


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
-- Name: procedure_assessment_access_receipts_execution_idx; Type: INDEX; Schema: engram; Owner: engram_owner
--

CREATE INDEX procedure_assessment_access_receipts_execution_idx ON engram.procedure_assessment_access_receipts USING btree (tenant_id, site_id, execution_id, assessment_id);


--
-- Name: event_admission_records enqueue_event_projection_outbox; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER enqueue_event_projection_outbox AFTER INSERT ON engram.event_admission_records FOR EACH ROW EXECUTE FUNCTION engram.enqueue_event_projection_outbox();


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
-- Name: belief_history_claims reject_immutable_mutation; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_immutable_mutation BEFORE DELETE OR UPDATE OR TRUNCATE ON engram.belief_history_claims FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();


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
-- Name: sites reject_site_identity_rewrite; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_site_identity_rewrite BEFORE UPDATE ON engram.sites FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite('site_id', 'tenant_id', 'created_at');


--
-- Name: tenants reject_tenant_identity_rewrite; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE TRIGGER reject_tenant_identity_rewrite BEFORE UPDATE ON engram.tenants FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite('tenant_id', 'created_at');


--
-- Name: events require_site_event_admission; Type: TRIGGER; Schema: engram; Owner: engram_owner
--

CREATE CONSTRAINT TRIGGER require_site_event_admission AFTER INSERT ON engram.events DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION engram.require_site_event_admission();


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
-- Name: belief_history belief_history_tenant_id_site_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.belief_history
    ADD CONSTRAINT belief_history_tenant_id_site_id_fkey FOREIGN KEY (tenant_id, site_id) REFERENCES engram.sites(tenant_id, site_id);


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
-- Name: event_quarantine event_quarantine_tenant_id_site_id_source_actor_id_fkey; Type: FK CONSTRAINT; Schema: engram; Owner: engram_owner
--

ALTER TABLE ONLY engram.event_quarantine
    ADD CONSTRAINT event_quarantine_tenant_id_site_id_source_actor_id_fkey FOREIGN KEY (tenant_id, site_id, source_actor_id) REFERENCES engram.actors(tenant_id, site_id, actor_id);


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
-- Name: belief_current_claims; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_current_claims ENABLE ROW LEVEL SECURITY;

--
-- Name: belief_history; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_history ENABLE ROW LEVEL SECURITY;

--
-- Name: belief_history_claims; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.belief_history_claims ENABLE ROW LEVEL SECURITY;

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
-- Name: belief_current_claims engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.belief_current_claims TO engram_app USING (true) WITH CHECK (true);


--
-- Name: belief_history engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.belief_history TO engram_app USING (true) WITH CHECK (true);


--
-- Name: belief_history_claims engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.belief_history_claims TO engram_app USING (true) WITH CHECK (true);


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
-- Name: site_event_local_policy engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.site_event_local_policy TO engram_app USING (true) WITH CHECK (true);


--
-- Name: sites engram_app_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_app_operation ON engram.sites TO engram_app USING (true) WITH CHECK (true);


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
-- Name: belief_current_claims engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.belief_current_claims AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: belief_history engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.belief_history AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: belief_history_claims engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.belief_history_claims AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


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
-- Name: site_event_local_policy engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.site_event_local_policy AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


--
-- Name: sites engram_context_guard; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_context_guard ON engram.sites AS RESTRICTIVE TO engram_app, engram_readonly USING (engram.context_matches(tenant_id, site_id, purpose_scope)) WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));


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
-- Name: belief_current_claims engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.belief_current_claims FOR SELECT TO engram_readonly USING (true);


--
-- Name: belief_history engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.belief_history FOR SELECT TO engram_readonly USING (true);


--
-- Name: belief_history_claims engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.belief_history_claims FOR SELECT TO engram_readonly USING (true);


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
-- Name: site_event_local_policy engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.site_event_local_policy FOR SELECT TO engram_readonly USING (true);


--
-- Name: sites engram_readonly_operation; Type: POLICY; Schema: engram; Owner: engram_owner
--

CREATE POLICY engram_readonly_operation ON engram.sites FOR SELECT TO engram_readonly USING (true);


--
-- Name: entities; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.entities ENABLE ROW LEVEL SECURITY;

--
-- Name: entity_aliases; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.entity_aliases ENABLE ROW LEVEL SECURITY;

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
-- Name: site_event_local_policy; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.site_event_local_policy ENABLE ROW LEVEL SECURITY;

--
-- Name: sites; Type: ROW SECURITY; Schema: engram; Owner: engram_owner
--

ALTER TABLE engram.sites ENABLE ROW LEVEL SECURITY;

--
-- Name: SCHEMA engram; Type: ACL; Schema: -; Owner: engram_owner
--

GRANT USAGE ON SCHEMA engram TO engram_app;
GRANT USAGE ON SCHEMA engram TO engram_readonly;


--
-- Name: FUNCTION current_actor_id(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.current_actor_id() FROM PUBLIC;
GRANT ALL ON FUNCTION engram.current_actor_id() TO engram_app;
GRANT ALL ON FUNCTION engram.current_actor_id() TO engram_readonly;


--
-- Name: FUNCTION current_purpose(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.current_purpose() FROM PUBLIC;
GRANT ALL ON FUNCTION engram.current_purpose() TO engram_app;
GRANT ALL ON FUNCTION engram.current_purpose() TO engram_readonly;


--
-- Name: FUNCTION current_site_id(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.current_site_id() FROM PUBLIC;
GRANT ALL ON FUNCTION engram.current_site_id() TO engram_app;
GRANT ALL ON FUNCTION engram.current_site_id() TO engram_readonly;


--
-- Name: FUNCTION current_tenant_id(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.current_tenant_id() FROM PUBLIC;
GRANT ALL ON FUNCTION engram.current_tenant_id() TO engram_app;
GRANT ALL ON FUNCTION engram.current_tenant_id() TO engram_readonly;


--
-- Name: FUNCTION context_matches(row_tenant_id uuid, row_site_id uuid, row_purpose_scope text[]); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.context_matches(row_tenant_id uuid, row_site_id uuid, row_purpose_scope text[]) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.context_matches(row_tenant_id uuid, row_site_id uuid, row_purpose_scope text[]) TO engram_app;
GRANT ALL ON FUNCTION engram.context_matches(row_tenant_id uuid, row_site_id uuid, row_purpose_scope text[]) TO engram_readonly;


--
-- Name: FUNCTION emp_time_interval(value tstzrange); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.emp_time_interval(value tstzrange) FROM PUBLIC;
GRANT ALL ON FUNCTION engram.emp_time_interval(value tstzrange) TO engram_app;


--
-- Name: FUNCTION enqueue_event_projection_outbox(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.enqueue_event_projection_outbox() FROM PUBLIC;


--
-- Name: FUNCTION reject_immutable_column_rewrite(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.reject_immutable_column_rewrite() FROM PUBLIC;


--
-- Name: FUNCTION reject_immutable_mutation(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.reject_immutable_mutation() FROM PUBLIC;


--
-- Name: FUNCTION require_site_event_admission(); Type: ACL; Schema: engram; Owner: engram_owner
--

REVOKE ALL ON FUNCTION engram.require_site_event_admission() FROM PUBLIC;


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
-- Name: TABLE belief_current_claims; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT,DELETE ON TABLE engram.belief_current_claims TO engram_app;
GRANT SELECT ON TABLE engram.belief_current_claims TO engram_readonly;


--
-- Name: TABLE belief_history; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.belief_history TO engram_app;
GRANT SELECT ON TABLE engram.belief_history TO engram_readonly;


--
-- Name: TABLE belief_history_claims; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.belief_history_claims TO engram_app;
GRANT SELECT ON TABLE engram.belief_history_claims TO engram_readonly;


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
-- Name: TABLE entity_aliases; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.entity_aliases TO engram_app;
GRANT SELECT ON TABLE engram.entity_aliases TO engram_readonly;


--
-- Name: TABLE event_admission_records; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.event_admission_records TO engram_app;
GRANT SELECT ON TABLE engram.event_admission_records TO engram_readonly;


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


--
-- Name: TABLE evidence_objects; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.evidence_objects TO engram_app;
GRANT SELECT ON TABLE engram.evidence_objects TO engram_readonly;


--
-- Name: TABLE evidence_segments; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.evidence_segments TO engram_app;
GRANT SELECT ON TABLE engram.evidence_segments TO engram_readonly;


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
-- Name: TABLE site_event_local_policy; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT,INSERT ON TABLE engram.site_event_local_policy TO engram_app;


--
-- Name: TABLE sites; Type: ACL; Schema: engram; Owner: engram_owner
--

GRANT SELECT ON TABLE engram.sites TO engram_app;
GRANT SELECT ON TABLE engram.sites TO engram_readonly;


--
-- PostgreSQL database dump complete
--

\unrestrict 456cf34595a0c6d0102cd40c1c82953b2a1a6d00543afe59bce32313ceb121c8

