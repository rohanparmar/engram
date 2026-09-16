SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Additive navigate/park lifecycle. UNKNOWN retains reservations; only the
-- admitted verifier's stopped conclusion closes the task. Fences never reset.
ALTER TABLE engram.swarm_tasks DROP CONSTRAINT swarm_tasks_state_check;
ALTER TABLE engram.swarm_tasks DROP CONSTRAINT swarm_tasks_check1;
ALTER TABLE engram.swarm_tasks ADD CONSTRAINT swarm_tasks_state_check
    CHECK (state IN ('READY','RESERVED','RUNNING','OUTCOME_UNKNOWN','VERIFIED'));
ALTER TABLE engram.swarm_tasks ADD CONSTRAINT swarm_tasks_responsibility_check
    CHECK ((state='READY' AND robot_id IS NULL AND assignment_fence=0) OR
           (state IN ('RESERVED','RUNNING','OUTCOME_UNKNOWN') AND robot_id IS NOT NULL AND assignment_fence>0) OR
           (state='VERIFIED' AND robot_id IS NULL AND assignment_fence>0));
ALTER TABLE engram.swarm_resources DROP CONSTRAINT swarm_resources_check1;
ALTER TABLE engram.swarm_resources ADD CONSTRAINT swarm_resource_owner_fence_check
    CHECK (task_name IS NULL OR fence>0);

-- Exact bytes remain in canonical Event admission; these tables index them.
CREATE TABLE engram.swarm_execution_profiles (
    tenant_id uuid NOT NULL, site_id uuid NOT NULL, purpose text NOT NULL,
    purpose_scope text[] NOT NULL CHECK (purpose_scope=ARRAY[purpose]),
    mission_id uuid NOT NULL,
    profile_sha256 bytea NOT NULL CHECK (octet_length(profile_sha256)=32),
    event_id uuid NOT NULL,
    PRIMARY KEY (tenant_id,site_id,purpose,mission_id),
    FOREIGN KEY (tenant_id,site_id,purpose,mission_id) REFERENCES engram.swarm_missions(tenant_id,site_id,purpose,mission_id),
    FOREIGN KEY (tenant_id,site_id,event_id) REFERENCES engram.event_admission_records(tenant_id,site_id,event_id)
);
CREATE TABLE engram.swarm_execution_requests (
    tenant_id uuid NOT NULL, site_id uuid NOT NULL, purpose text NOT NULL,
    purpose_scope text[] NOT NULL CHECK (purpose_scope=ARRAY[purpose]),
    mission_id uuid NOT NULL,
    proposal_id uuid NOT NULL,
    decision_id uuid NOT NULL,
    execution_id uuid CHECK (execution_id IS NULL OR uuid_extract_version(execution_id) IS NOT DISTINCT FROM 7),
    task_name text NOT NULL,
    robot_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    event_id uuid NOT NULL,
    PRIMARY KEY (tenant_id,site_id,purpose,mission_id,proposal_id),
    UNIQUE (tenant_id,site_id,purpose,mission_id,execution_id),
    UNIQUE (tenant_id,site_id,purpose,mission_id,decision_id),
    FOREIGN KEY (tenant_id,site_id,purpose,mission_id) REFERENCES engram.swarm_missions(tenant_id,site_id,purpose,mission_id),
    FOREIGN KEY (tenant_id,site_id,proposal_id,decision_id) REFERENCES engram.authorization_decisions(tenant_id,site_id,action_proposal_id,decision_id),
    FOREIGN KEY (tenant_id,site_id,robot_id) REFERENCES engram.actors(tenant_id,site_id,actor_id),
    FOREIGN KEY (tenant_id,site_id,actor_id) REFERENCES engram.actors(tenant_id,site_id,actor_id),
    FOREIGN KEY (tenant_id,site_id,event_id) REFERENCES engram.event_admission_records(tenant_id,site_id,event_id)
);
-- This is command delivery, separate from the canonical Event projection outbox.
CREATE TABLE engram.swarm_command_outbox (
    tenant_id uuid NOT NULL, site_id uuid NOT NULL, purpose text NOT NULL,
    purpose_scope text[] NOT NULL CHECK (purpose_scope=ARRAY[purpose]),
    mission_id uuid NOT NULL, execution_id uuid NOT NULL,
    state text NOT NULL CHECK (state IN ('PENDING','DISPATCHED','ACKNOWLEDGED','UNKNOWN')),
    PRIMARY KEY (tenant_id,site_id,purpose,mission_id,execution_id),
    FOREIGN KEY (tenant_id,site_id,purpose,mission_id,execution_id) REFERENCES engram.swarm_execution_requests(tenant_id,site_id,purpose,mission_id,execution_id)
);
CREATE FUNCTION engram.protect_swarm_command_identity() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $function$
BEGIN
    IF (NEW.tenant_id,NEW.site_id,NEW.purpose,NEW.mission_id,NEW.execution_id)
       IS DISTINCT FROM (OLD.tenant_id,OLD.site_id,OLD.purpose,OLD.mission_id,OLD.execution_id) THEN
        RAISE EXCEPTION 'immutable swarm command identity' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END
$function$;
REVOKE ALL ON FUNCTION engram.protect_swarm_command_identity() FROM PUBLIC;
CREATE TRIGGER protect_identity BEFORE UPDATE ON engram.swarm_command_outbox
    FOR EACH ROW EXECUTE FUNCTION engram.protect_swarm_command_identity();
CREATE TRIGGER reject_immutable_delete BEFORE DELETE OR TRUNCATE ON engram.swarm_command_outbox
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();
CREATE TABLE engram.swarm_execution_reports (
    tenant_id uuid NOT NULL, site_id uuid NOT NULL, purpose text NOT NULL,
    purpose_scope text[] NOT NULL CHECK (purpose_scope=ARRAY[purpose]),
    mission_id uuid NOT NULL, execution_id uuid NOT NULL,
    report_cursor numeric(20,0) NOT NULL CHECK (report_cursor BETWEEN 1 AND 18446744073709551615),
    event_id uuid NOT NULL,
    PRIMARY KEY (tenant_id,site_id,purpose,mission_id,execution_id,report_cursor),
    FOREIGN KEY (tenant_id,site_id,purpose,mission_id,execution_id) REFERENCES engram.swarm_execution_requests(tenant_id,site_id,purpose,mission_id,execution_id),
    FOREIGN KEY (tenant_id,site_id,event_id) REFERENCES engram.event_admission_records(tenant_id,site_id,event_id)
);
CREATE TABLE engram.swarm_observations (
    tenant_id uuid NOT NULL, site_id uuid NOT NULL, purpose text NOT NULL,
    purpose_scope text[] NOT NULL CHECK (purpose_scope=ARRAY[purpose]),
    mission_id uuid NOT NULL, observation_id uuid NOT NULL,
    execution_id uuid,
    robot_id uuid NOT NULL,
    tick numeric(20,0) NOT NULL CHECK (tick BETWEEN 0 AND 18446744073709551615),
    event_id uuid NOT NULL,
    evidence_segment_id uuid NOT NULL,
    PRIMARY KEY (tenant_id,site_id,purpose,mission_id,observation_id),
    FOREIGN KEY (tenant_id,site_id,purpose,mission_id) REFERENCES engram.swarm_missions(tenant_id,site_id,purpose,mission_id),
    FOREIGN KEY (tenant_id,site_id,purpose,mission_id,execution_id) REFERENCES engram.swarm_execution_requests(tenant_id,site_id,purpose,mission_id,execution_id),
    FOREIGN KEY (tenant_id,site_id,robot_id) REFERENCES engram.actors(tenant_id,site_id,actor_id),
    FOREIGN KEY (tenant_id,site_id,event_id) REFERENCES engram.event_admission_records(tenant_id,site_id,event_id),
    FOREIGN KEY (tenant_id,site_id,evidence_segment_id) REFERENCES engram.evidence_segments(tenant_id,site_id,evidence_segment_id)
);
CREATE TABLE engram.swarm_execution_verifications (
    tenant_id uuid NOT NULL, site_id uuid NOT NULL, purpose text NOT NULL,
    purpose_scope text[] NOT NULL CHECK (purpose_scope=ARRAY[purpose]),
    mission_id uuid NOT NULL, execution_id uuid NOT NULL,
    verification_id uuid NOT NULL,
    outcome_id uuid NOT NULL,
    event_id uuid NOT NULL,
    PRIMARY KEY (tenant_id,site_id,purpose,mission_id,verification_id),
    FOREIGN KEY (tenant_id,site_id,purpose,mission_id,execution_id) REFERENCES engram.swarm_execution_requests(tenant_id,site_id,purpose,mission_id,execution_id),
    FOREIGN KEY (tenant_id,site_id,outcome_id) REFERENCES engram.action_outcomes(tenant_id,site_id,action_outcome_id),
    FOREIGN KEY (tenant_id,site_id,event_id) REFERENCES engram.event_admission_records(tenant_id,site_id,event_id)
);
DO $block$
DECLARE relation_name text;
BEGIN
    FOREACH relation_name IN ARRAY ARRAY['swarm_execution_profiles','swarm_execution_requests','swarm_command_outbox','swarm_execution_reports','swarm_observations','swarm_execution_verifications'] LOOP
        EXECUTE format('ALTER TABLE engram.%I ENABLE ROW LEVEL SECURITY',relation_name);
        EXECUTE format('ALTER TABLE engram.%I FORCE ROW LEVEL SECURITY',relation_name);
        EXECUTE format('CREATE POLICY engram_context_guard ON engram.%I AS RESTRICTIVE FOR ALL TO engram_app,engram_readonly USING (engram.context_matches(tenant_id,site_id,purpose_scope)) WITH CHECK (engram.context_matches(tenant_id,site_id,purpose_scope))',relation_name);
        EXECUTE format('CREATE POLICY engram_app_operation ON engram.%I AS PERMISSIVE FOR ALL TO engram_app USING (true) WITH CHECK (true)',relation_name);
        EXECUTE format('CREATE POLICY engram_readonly_operation ON engram.%I AS PERMISSIVE FOR SELECT TO engram_readonly USING (true)',relation_name);
        EXECUTE format('REVOKE ALL ON engram.%I FROM PUBLIC,engram_readonly',relation_name);
        EXECUTE format('GRANT SELECT,INSERT ON engram.%I TO engram_app',relation_name);
        IF relation_name <> 'swarm_command_outbox' THEN
            EXECUTE format('CREATE TRIGGER reject_immutable_mutation BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.%I FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation()',relation_name);
        END IF;
    END LOOP;
END
$block$;
GRANT UPDATE ON engram.swarm_command_outbox TO engram_app;
