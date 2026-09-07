-- Explicitly separate receiver credential; no membership is granted to app roles.
DO $receiver_role$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'engram_consent_receiver') THEN
        -- Roles are cluster-global; concurrent database bootstraps can both
        -- observe absence. Match 0001's race handling, then validate the winner.
        BEGIN
            CREATE ROLE engram_consent_receiver NOLOGIN NOSUPERUSER NOCREATEDB
                NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS;
        EXCEPTION
            WHEN duplicate_object OR unique_violation THEN NULL;
        END;
    END IF;
    IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'engram_consent_receiver'
        AND (rolcanlogin OR rolsuper OR rolcreatedb OR rolcreaterole
             OR rolinherit OR rolreplication OR rolbypassrls))
        OR EXISTS (SELECT FROM pg_auth_members m
            JOIN pg_roles r ON r.oid=m.roleid JOIN pg_roles u ON u.oid=m.member
            WHERE r.rolname='engram_consent_receiver'
              AND u.rolname IN ('engram_app','engram_readonly')) THEN
        RAISE EXCEPTION 'unsafe consent receiver role';
    END IF;
END
$receiver_role$;

SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

CREATE TABLE engram.homewalk_consent_enrollments (
    enrollment_id uuid PRIMARY KEY CHECK (uuid_extract_version(enrollment_id) IS NOT DISTINCT FROM 7),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    receiver_actor_id uuid NOT NULL,
    native_session_id text NOT NULL CHECK (octet_length(native_session_id) BETWEEN 1 AND 256),
    profile_sha256 bytea NOT NULL CHECK (octet_length(profile_sha256)=32),
    command_wire bytea NOT NULL CHECK (octet_length(command_wire) BETWEEN 1 AND 134217728),
    command_sha256 bytea NOT NULL CHECK (command_sha256=digest(command_wire,'sha256')),
    signature bytea NOT NULL CHECK (octet_length(signature)=64),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    UNIQUE (tenant_id,site_id,native_session_id),
    UNIQUE (tenant_id,site_id,receiver_actor_id,native_session_id,enrollment_id),
    FOREIGN KEY (tenant_id,site_id,receiver_actor_id)
        REFERENCES engram.actors (tenant_id,site_id,actor_id)
);

CREATE TABLE engram.homewalk_consent_heads (
    enrollment_id uuid NOT NULL,
    revision bigint NOT NULL CHECK (revision>0),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    receiver_actor_id uuid NOT NULL,
    native_session_id text NOT NULL,
    request_id text NOT NULL CHECK (request_id ~ '^[A-Za-z0-9._:-]{1,128}$'),
    prior_head_sha256 bytea NOT NULL CHECK (octet_length(prior_head_sha256)=32),
    head_sha256 bytea NOT NULL CHECK (octet_length(head_sha256)=32),
    command_wire bytea NOT NULL CHECK (octet_length(command_wire) BETWEEN 1 AND 134217728),
    command_sha256 bytea NOT NULL CHECK (command_sha256=digest(command_wire,'sha256')),
    signature bytea NOT NULL CHECK (octet_length(signature)=64),
    corpus_wire bytea NOT NULL CHECK (octet_length(corpus_wire) BETWEEN 1 AND 67108864),
    corpus_sha256 bytea NOT NULL CHECK (corpus_sha256=digest(corpus_wire,'sha256')),
    state text NOT NULL CHECK (state IN ('ACTIVE','SUSPENDED')),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (enrollment_id,revision),
    UNIQUE (enrollment_id,request_id),
    FOREIGN KEY (tenant_id,site_id,receiver_actor_id,native_session_id,enrollment_id)
        REFERENCES engram.homewalk_consent_enrollments
        (tenant_id,site_id,receiver_actor_id,native_session_id,enrollment_id)
);

CREATE TABLE engram.homewalk_consent_manifest_bindings (
    enrollment_id uuid NOT NULL,
    revision bigint NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    receiver_actor_id uuid NOT NULL,
    native_session_id text NOT NULL,
    imported_revision numeric(20,0) NOT NULL CHECK (imported_revision BETWEEN 1 AND 18446744073709551615),
    manifest_sha256 bytea NOT NULL CHECK (octet_length(manifest_sha256)=32),
    historical_corpus_wire bytea NOT NULL CHECK (octet_length(historical_corpus_wire) BETWEEN 1 AND 67108864),
    historical_corpus_sha256 bytea NOT NULL CHECK (historical_corpus_sha256=digest(historical_corpus_wire,'sha256')),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (enrollment_id,imported_revision),
    FOREIGN KEY (enrollment_id,revision) REFERENCES engram.homewalk_consent_heads (enrollment_id,revision),
    FOREIGN KEY (tenant_id,site_id,receiver_actor_id,native_session_id,enrollment_id)
        REFERENCES engram.homewalk_consent_enrollments
        (tenant_id,site_id,receiver_actor_id,native_session_id,enrollment_id)
);

CREATE TABLE engram.homewalk_consent_sources (
    enrollment_id uuid NOT NULL,
    revision bigint NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    receiver_actor_id uuid NOT NULL,
    native_session_id text NOT NULL,
    event_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    event_wire_sha256 bytea NOT NULL CHECK (octet_length(event_wire_sha256)=32),
    source_sha256 bytea NOT NULL CHECK (octet_length(source_sha256)=32),
    source_bytes bigint NOT NULL CHECK (source_bytes BETWEEN 1 AND 67108864),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (enrollment_id,revision,event_id,evidence_id),
    FOREIGN KEY (enrollment_id,revision) REFERENCES engram.homewalk_consent_heads (enrollment_id,revision),
    FOREIGN KEY (tenant_id,site_id,receiver_actor_id,native_session_id,enrollment_id)
        REFERENCES engram.homewalk_consent_enrollments
        (tenant_id,site_id,receiver_actor_id,native_session_id,enrollment_id),
    FOREIGN KEY (tenant_id,site_id,event_id) REFERENCES engram.event_admission_records (tenant_id,site_id,event_id),
    FOREIGN KEY (tenant_id,site_id,evidence_id) REFERENCES engram.evidence_objects (tenant_id,site_id,evidence_id)
);

CREATE TABLE engram.homewalk_consent_deletion_outbox (
    enrollment_id uuid NOT NULL,
    revision bigint NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    receiver_actor_id uuid NOT NULL,
    native_session_id text NOT NULL,
    deletion_request_id text NOT NULL CHECK (deletion_request_id ~ '^deletion:sha256:[0-9a-f]{64}$'),
    revocation_sha256 bytea NOT NULL CHECK (octet_length(revocation_sha256)=32),
    request_receipt_sha256 bytea NOT NULL CHECK (octet_length(request_receipt_sha256)=32),
    state text NOT NULL DEFAULT 'QUEUED' CHECK (state='QUEUED'),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (enrollment_id,deletion_request_id),
    FOREIGN KEY (enrollment_id,revision) REFERENCES engram.homewalk_consent_heads (enrollment_id,revision),
    FOREIGN KEY (tenant_id,site_id,receiver_actor_id,native_session_id,enrollment_id)
        REFERENCES engram.homewalk_consent_enrollments
        (tenant_id,site_id,receiver_actor_id,native_session_id,enrollment_id)
);

-- Private one-transaction read capabilities, not consent decisions or head state.
-- Store only a hash, never the random ticket secret. Issuance needs the receiver
-- credential, not an import/review capability. No ticket can alter consent.
CREATE TABLE engram.homewalk_consent_read_requests (
    ticket_sha256 bytea PRIMARY KEY CHECK (octet_length(ticket_sha256)=32),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    receiver_actor_id uuid NOT NULL,
    enrollment_id uuid NOT NULL,
    native_session_id text NOT NULL,
    transaction_id xid8 NOT NULL,
    backend_pid integer NOT NULL,
    caller_actor_id uuid NOT NULL,
    caller_purpose text NOT NULL CHECK (octet_length(caller_purpose) >= 1 AND octet_length(caller_purpose) <= 256 AND caller_purpose<>'*'),
    profile_sha256 bytea NOT NULL CHECK (octet_length(profile_sha256)=32),
    imported_revision numeric(20,0) NOT NULL CHECK (imported_revision BETWEEN 1 AND 18446744073709551615),
    manifest_sha256 bytea NOT NULL CHECK (octet_length(manifest_sha256)=32),
    import_request_sha256 bytea NOT NULL CHECK (octet_length(import_request_sha256)=32),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (tenant_id,site_id,receiver_actor_id,native_session_id,enrollment_id)
        REFERENCES engram.homewalk_consent_enrollments
        (tenant_id,site_id,receiver_actor_id,native_session_id,enrollment_id)
);

CREATE FUNCTION engram.lock_current_consent(tenant uuid, site uuid, native_session text, enrollment uuid)
RETURNS void LANGUAGE plpgsql SET search_path=pg_catalog,engram AS $lock$
DECLARE
    scope_bytes bytea := uuid_send(tenant)||uuid_send(site)||int8send(octet_length(native_session)::bigint)||convert_to(native_session,'UTF8');
    key_bytes bytea;
BEGIN
    key_bytes := public.digest(decode('454e4752414d0043555252454e545f434f4e53454e545f53455353494f4e00563100','hex')||scope_bytes,'sha256');
    PERFORM pg_advisory_xact_lock(('x'||substr(encode(key_bytes,'hex'),1,16))::bit(64)::bigint);
    key_bytes := public.digest(decode('454e4752414d0043555252454e545f434f4e53454e545f454e524f4c4c4d454e5400563100','hex')||scope_bytes||uuid_send(enrollment),'sha256');
    PERFORM pg_advisory_xact_lock(('x'||substr(encode(key_bytes,'hex'),1,16))::bit(64)::bigint);
END
$lock$;
REVOKE ALL ON FUNCTION engram.lock_current_consent(uuid,uuid,text,uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION engram.lock_current_consent(uuid,uuid,text,uuid) TO engram_consent_receiver;

CREATE FUNCTION engram.guard_current_consent_append()
RETURNS trigger LANGUAGE plpgsql SET search_path=pg_catalog,engram AS $guard$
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
$guard$;
REVOKE ALL ON FUNCTION engram.guard_current_consent_append() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION engram.guard_current_consent_append() TO engram_consent_receiver;

DO $guards$
DECLARE table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY['homewalk_consent_enrollments','homewalk_consent_heads',
        'homewalk_consent_manifest_bindings','homewalk_consent_sources',
        'homewalk_consent_deletion_outbox','homewalk_consent_read_requests'] LOOP
        EXECUTE format('ALTER TABLE engram.%I ENABLE ROW LEVEL SECURITY',table_name);
        EXECUTE format('ALTER TABLE engram.%I FORCE ROW LEVEL SECURITY',table_name);
        EXECUTE format('CREATE POLICY consent_owner_scope ON engram.%I AS RESTRICTIVE FOR ALL TO engram_consent_receiver '
            'USING (tenant_id=engram.current_tenant_id() AND site_id=engram.current_site_id() '
            'AND receiver_actor_id=engram.current_actor_id() AND engram.current_purpose()=''engram-current-consent'') '
            'WITH CHECK (tenant_id=engram.current_tenant_id() AND site_id=engram.current_site_id() '
            'AND receiver_actor_id=engram.current_actor_id() AND engram.current_purpose()=''engram-current-consent'')',table_name);
        EXECUTE format('CREATE POLICY consent_receiver_operation ON engram.%I AS PERMISSIVE FOR ALL TO engram_consent_receiver USING (true) WITH CHECK (true)',table_name);
        EXECUTE format('CREATE TRIGGER reject_immutable_mutation BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.%I FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation()',table_name);
        IF table_name<>'homewalk_consent_read_requests' THEN
            EXECUTE format('CREATE TRIGGER current_consent_append BEFORE INSERT ON engram.%I FOR EACH ROW EXECUTE FUNCTION engram.guard_current_consent_append()',table_name);
        END IF;
        EXECUTE format('REVOKE ALL ON engram.%I FROM PUBLIC,engram_app,engram_readonly',table_name);
        EXECUTE format('GRANT SELECT,INSERT ON engram.%I TO engram_consent_receiver',table_name);
    END LOOP;
END
$guards$;
GRANT USAGE ON SCHEMA engram TO engram_consent_receiver;
GRANT EXECUTE ON FUNCTION engram.current_tenant_id(), engram.current_site_id(),
    engram.current_actor_id(), engram.current_purpose(), engram.reject_immutable_mutation()
    TO engram_consent_receiver;

-- This is the only bridge available to engram_app. A trusted separate receiver
-- issues the exact ticket; the read and locks execute inside the caller's tx.
CREATE FUNCTION engram.read_current_consent(ticket bytea, receiver uuid)
RETURNS TABLE (enrollment_wire bytea,enrollment_signature bytea,current_corpus bytea,historical_corpus bytea,
    journal_revision bigint,journal_head bytea,sampled_at timestamptz)
LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog,engram AS $read$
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
$read$;
REVOKE ALL ON FUNCTION engram.read_current_consent(bytea,uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION engram.read_current_consent(bytea,uuid) TO engram_app;

-- Only the limited receiver role owns the security-definer bridge, never a
-- superuser or table owner. This migration's privileged runner assigns it.
SET LOCAL ROLE NONE;
ALTER FUNCTION engram.read_current_consent(bytea,uuid) OWNER TO engram_consent_receiver;
