BEGIN;

INSERT INTO engram.tenants (tenant_id, display_name)
VALUES ('01920000-0000-7000-8000-000000000001', 'Ownership demo tenant');

INSERT INTO engram.sites (site_id, tenant_id, display_name, purpose_scope)
VALUES (
    '01920000-0000-7000-8000-000000000101',
    '01920000-0000-7000-8000-000000000001',
    'Ownership demo site',
    ARRAY['household']
);

INSERT INTO engram.actors (
    actor_id,
    tenant_id,
    site_id,
    actor_type,
    display_name,
    purpose_scope
) VALUES (
    '01920000-0000-7000-8000-000000000201',
    '01920000-0000-7000-8000-000000000001',
    '01920000-0000-7000-8000-000000000101',
    'ROBOT',
    'Ownership demo robot',
    ARRAY['household']
);

COMMIT;
