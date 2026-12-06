-- Install once as the local authority administrator, after the Engram migrations.
-- Provision an authority and explicit scopes in one transaction. To revoke every
-- outstanding grant for that authority, advance its epoch or disable it.
BEGIN;
CREATE SCHEMA engram_local_authority;
REVOKE ALL ON SCHEMA engram_local_authority FROM PUBLIC;
CREATE TABLE engram_local_authority.authority (
    tenant_id uuid NOT NULL, site_id uuid NOT NULL, authority_id uuid NOT NULL,
    issuer_key bytea NOT NULL CHECK (octet_length(issuer_key) = 32),
    epoch numeric(20,0) NOT NULL CHECK (epoch BETWEEN 1 AND 18446744073709551615),
    active boolean NOT NULL DEFAULT true,
    PRIMARY KEY (tenant_id, site_id, authority_id)
);
CREATE TABLE engram_local_authority.correction_scope (
    tenant_id uuid NOT NULL, site_id uuid NOT NULL, authority_id uuid NOT NULL,
    actor_id uuid NOT NULL, purpose text NOT NULL, subject uuid NOT NULL, predicate text NOT NULL,
    PRIMARY KEY (tenant_id, site_id, authority_id, actor_id, purpose, subject, predicate),
    FOREIGN KEY (tenant_id, site_id, authority_id)
        REFERENCES engram_local_authority.authority
);

CREATE VIEW engram_local_authority.current_correction_scope AS
    SELECT a.authority_id, a.issuer_key, a.epoch, s.subject, s.predicate
    FROM engram_local_authority.authority a
    JOIN engram_local_authority.correction_scope s USING (tenant_id, site_id, authority_id)
    WHERE a.active AND a.tenant_id = current_setting('engram.tenant_id', true)::uuid
      AND a.site_id = current_setting('engram.site_id', true)::uuid
      AND s.actor_id = current_setting('engram.actor_id', true)::uuid
      AND s.purpose = current_setting('engram.purpose', true);

-- The caller's role can look up only its transaction-local scope. It cannot
-- modify authority state. At write authorization the shared locks serialize
-- commit with concurrent revocation of either the issuer or the scope.
CREATE FUNCTION engram_local_authority.permits_correction(
    requested_authority uuid, signer bytea, requested_epoch numeric,
    requested_subject uuid, requested_predicate text, lock_for_commit boolean
) RETURNS boolean LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog AS $$
BEGIN
    IF lock_for_commit THEN
        PERFORM 1 FROM engram_local_authority.current_correction_scope
        WHERE (authority_id, issuer_key, epoch, subject, predicate) =
              (requested_authority, signer, requested_epoch, requested_subject, requested_predicate)
        FOR SHARE;
    ELSE
        PERFORM 1 FROM engram_local_authority.current_correction_scope
        WHERE (authority_id, issuer_key, epoch, subject, predicate) =
              (requested_authority, signer, requested_epoch, requested_subject, requested_predicate);
    END IF;
    RETURN FOUND;
END $$;
REVOKE ALL ON TABLE engram_local_authority.authority,
    engram_local_authority.correction_scope, engram_local_authority.current_correction_scope
    FROM PUBLIC, engram_app;
REVOKE ALL ON FUNCTION engram_local_authority.permits_correction(uuid,bytea,numeric,uuid,text,boolean) FROM PUBLIC;
GRANT USAGE ON SCHEMA engram_local_authority TO engram_app;
GRANT EXECUTE ON FUNCTION engram_local_authority.permits_correction(uuid,bytea,numeric,uuid,text,boolean) TO engram_app;
COMMIT;
