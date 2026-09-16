SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Opt-in SIMULATED responsibility/reservations. These projections grant no
-- actuator permission and assert no physical custody or successful Outcome.
CREATE TABLE engram.swarm_missions (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL CHECK (purpose_scope = ARRAY[purpose]),
    mission_id uuid NOT NULL CHECK (uuid_extract_version(mission_id) IS NOT DISTINCT FROM 7),
    run_id uuid NOT NULL CHECK (uuid_extract_version(run_id) IS NOT DISTINCT FROM 7),
    definition_wire bytea NOT NULL CHECK (octet_length(definition_wire) BETWEEN 1 AND 1048576),
    operator_actor_id uuid NOT NULL,
    supervisor_actor_id uuid NOT NULL,
    coordinator_generation numeric(20,0) NOT NULL CHECK (coordinator_generation BETWEEN 1 AND 18446744073709551615),
    mission_sequence numeric(20,0) NOT NULL CHECK (mission_sequence BETWEEN 1 AND 18446744073709551615),
    created_event_id uuid NOT NULL,
    last_event_id uuid NOT NULL,
    evidence_class text NOT NULL CHECK (evidence_class='SIMULATED'),
    PRIMARY KEY (tenant_id,site_id,purpose,mission_id),
    UNIQUE (tenant_id,site_id,purpose,run_id),
    FOREIGN KEY (tenant_id,site_id) REFERENCES engram.sites(tenant_id,site_id),
    FOREIGN KEY (tenant_id,site_id,operator_actor_id) REFERENCES engram.actors(tenant_id,site_id,actor_id),
    FOREIGN KEY (tenant_id,site_id,supervisor_actor_id) REFERENCES engram.actors(tenant_id,site_id,actor_id),
    FOREIGN KEY (tenant_id,site_id,created_event_id) REFERENCES engram.event_admission_records(tenant_id,site_id,event_id),
    FOREIGN KEY (tenant_id,site_id,last_event_id) REFERENCES engram.event_admission_records(tenant_id,site_id,event_id)
);

CREATE FUNCTION engram.protect_swarm_mission_definition() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $function$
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
$function$;
REVOKE ALL ON FUNCTION engram.protect_swarm_mission_definition() FROM PUBLIC;
CREATE TRIGGER protect_definition BEFORE UPDATE ON engram.swarm_missions
    FOR EACH ROW EXECUTE FUNCTION engram.protect_swarm_mission_definition();
CREATE TRIGGER reject_immutable_delete BEFORE DELETE OR TRUNCATE ON engram.swarm_missions
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();

CREATE TABLE engram.swarm_tasks (
    tenant_id uuid NOT NULL, site_id uuid NOT NULL, purpose text NOT NULL,
    purpose_scope text[] NOT NULL CHECK (purpose_scope=ARRAY[purpose]),
    mission_id uuid NOT NULL, task_name text NOT NULL CHECK (length(task_name) BETWEEN 1 AND 128),
    revision numeric(20,0) NOT NULL CHECK (revision BETWEEN 1 AND 18446744073709551615),
    assignment_fence numeric(20,0) NOT NULL CHECK (assignment_fence BETWEEN 0 AND 18446744073709551615),
    robot_id uuid,
    state text NOT NULL CHECK (state IN ('READY','RESERVED')),
    last_event_id uuid NOT NULL,
    PRIMARY KEY (tenant_id,site_id,purpose,mission_id,task_name),
    UNIQUE (tenant_id,site_id,purpose,mission_id,robot_id),
    CHECK ((state='READY' AND robot_id IS NULL AND assignment_fence=0) OR
           (state='RESERVED' AND robot_id IS NOT NULL AND assignment_fence>0)),
    FOREIGN KEY (tenant_id,site_id,purpose,mission_id) REFERENCES engram.swarm_missions(tenant_id,site_id,purpose,mission_id),
    FOREIGN KEY (tenant_id,site_id,robot_id) REFERENCES engram.actors(tenant_id,site_id,actor_id),
    FOREIGN KEY (tenant_id,site_id,last_event_id) REFERENCES engram.event_admission_records(tenant_id,site_id,event_id)
);
CREATE TABLE engram.swarm_robots (
    tenant_id uuid NOT NULL, site_id uuid NOT NULL, purpose text NOT NULL,
    purpose_scope text[] NOT NULL CHECK (purpose_scope=ARRAY[purpose]),
    mission_id uuid NOT NULL, robot_id uuid NOT NULL,
    revision numeric(20,0) NOT NULL CHECK (revision BETWEEN 1 AND 18446744073709551615),
    last_event_id uuid NOT NULL,
    PRIMARY KEY (tenant_id,site_id,purpose,mission_id,robot_id),
    FOREIGN KEY (tenant_id,site_id,purpose,mission_id) REFERENCES engram.swarm_missions(tenant_id,site_id,purpose,mission_id),
    FOREIGN KEY (tenant_id,site_id,robot_id) REFERENCES engram.actors(tenant_id,site_id,actor_id),
    FOREIGN KEY (tenant_id,site_id,last_event_id) REFERENCES engram.event_admission_records(tenant_id,site_id,event_id)
);
CREATE TABLE engram.swarm_resources (
    tenant_id uuid NOT NULL, site_id uuid NOT NULL, purpose text NOT NULL,
    purpose_scope text[] NOT NULL CHECK (purpose_scope=ARRAY[purpose]),
    mission_id uuid NOT NULL, resource_name text NOT NULL CHECK (length(resource_name) BETWEEN 1 AND 133),
    fence numeric(20,0) NOT NULL CHECK (fence BETWEEN 0 AND 18446744073709551615),
    task_name text,
    last_event_id uuid NOT NULL,
    PRIMARY KEY (tenant_id,site_id,purpose,mission_id,resource_name),
    CHECK ((task_name IS NULL AND fence=0) OR (task_name IS NOT NULL AND fence>0)),
    FOREIGN KEY (tenant_id,site_id,purpose,mission_id) REFERENCES engram.swarm_missions(tenant_id,site_id,purpose,mission_id),
    FOREIGN KEY (tenant_id,site_id,purpose,mission_id,task_name) REFERENCES engram.swarm_tasks(tenant_id,site_id,purpose,mission_id,task_name),
    FOREIGN KEY (tenant_id,site_id,last_event_id) REFERENCES engram.event_admission_records(tenant_id,site_id,event_id)
);

-- Mission-local order is allocated under the mission transaction lock, not a
-- global identity sequence or telemetry watermark. Exact admitted bytes stay
-- solely in event_admission_records; this table only indexes them.
CREATE TABLE engram.swarm_mission_history (
    tenant_id uuid NOT NULL, site_id uuid NOT NULL, purpose text NOT NULL,
    purpose_scope text[] NOT NULL CHECK (purpose_scope=ARRAY[purpose]),
    mission_id uuid NOT NULL,
    mission_sequence numeric(20,0) NOT NULL CHECK (mission_sequence BETWEEN 1 AND 18446744073709551615),
    event_id uuid NOT NULL,
    PRIMARY KEY (tenant_id,site_id,purpose,mission_id,mission_sequence),
    UNIQUE (tenant_id,site_id,event_id),
    FOREIGN KEY (tenant_id,site_id,purpose,mission_id) REFERENCES engram.swarm_missions(tenant_id,site_id,purpose,mission_id),
    FOREIGN KEY (tenant_id,site_id,event_id) REFERENCES engram.event_admission_records(tenant_id,site_id,event_id)
);
CREATE TABLE engram.swarm_operations (
    tenant_id uuid NOT NULL, site_id uuid NOT NULL, purpose text NOT NULL,
    purpose_scope text[] NOT NULL CHECK (purpose_scope=ARRAY[purpose]),
    mission_id uuid NOT NULL, actor_id uuid NOT NULL,
    coordinator_generation numeric(20,0) NOT NULL CHECK (coordinator_generation BETWEEN 1 AND 18446744073709551615),
    idempotency_key text NOT NULL CHECK (length(idempotency_key) BETWEEN 1 AND 128),
    request_sha256 bytea NOT NULL CHECK (octet_length(request_sha256)=32),
    receipt_wire bytea NOT NULL CHECK (octet_length(receipt_wire) BETWEEN 1 AND 1048576),
    event_id uuid NOT NULL,
    PRIMARY KEY (tenant_id,site_id,purpose,mission_id,actor_id,idempotency_key),
    FOREIGN KEY (tenant_id,site_id,purpose,mission_id) REFERENCES engram.swarm_missions(tenant_id,site_id,purpose,mission_id),
    FOREIGN KEY (tenant_id,site_id,actor_id) REFERENCES engram.actors(tenant_id,site_id,actor_id),
    FOREIGN KEY (tenant_id,site_id,event_id) REFERENCES engram.event_admission_records(tenant_id,site_id,event_id)
);

DO $block$
DECLARE relation_name text;
BEGIN
    FOREACH relation_name IN ARRAY ARRAY['swarm_missions','swarm_tasks','swarm_robots','swarm_resources','swarm_mission_history','swarm_operations'] LOOP
        EXECUTE format('ALTER TABLE engram.%I ENABLE ROW LEVEL SECURITY',relation_name);
        EXECUTE format('ALTER TABLE engram.%I FORCE ROW LEVEL SECURITY',relation_name);
        EXECUTE format('CREATE POLICY engram_context_guard ON engram.%I AS RESTRICTIVE FOR ALL TO engram_app,engram_readonly USING (engram.context_matches(tenant_id,site_id,purpose_scope)) WITH CHECK (engram.context_matches(tenant_id,site_id,purpose_scope))',relation_name);
        EXECUTE format('CREATE POLICY engram_app_operation ON engram.%I AS PERMISSIVE FOR ALL TO engram_app USING (true) WITH CHECK (true)',relation_name);
        EXECUTE format('CREATE POLICY engram_readonly_operation ON engram.%I AS PERMISSIVE FOR SELECT TO engram_readonly USING (true)',relation_name);
        EXECUTE format('REVOKE ALL ON engram.%I FROM PUBLIC,engram_readonly',relation_name);
        EXECUTE format('GRANT SELECT,INSERT ON engram.%I TO engram_app',relation_name);
    END LOOP;
    FOREACH relation_name IN ARRAY ARRAY['swarm_mission_history','swarm_operations'] LOOP
        EXECUTE format('CREATE TRIGGER reject_immutable_mutation BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.%I FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation()',relation_name);
    END LOOP;
END
$block$;
GRANT UPDATE ON engram.swarm_missions TO engram_app;
GRANT UPDATE,DELETE ON engram.swarm_tasks,engram.swarm_robots,engram.swarm_resources TO engram_app;
