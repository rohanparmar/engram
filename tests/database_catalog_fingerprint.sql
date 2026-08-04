\set ON_ERROR_STOP on
\pset tuples_only on
\pset format unaligned

SELECT jsonb_pretty(jsonb_build_object(
    'extensions', (
        SELECT jsonb_agg(to_jsonb(extension_row) ORDER BY extension_row.extname)
        FROM (
            SELECT extension.extname, extension.extversion, owner.rolname AS owner
            FROM pg_extension AS extension
            JOIN pg_roles AS owner ON owner.oid = extension.extowner
            WHERE extension.extname IN ('btree_gist', 'pgcrypto', 'postgis', 'vector')
        ) AS extension_row
    ),
    'schemas', (
        SELECT jsonb_agg(to_jsonb(schema_row) ORDER BY schema_row.nspname)
        FROM (
            SELECT
                namespace.nspname,
                owner.rolname AS owner,
                (
                    SELECT jsonb_agg(
                        jsonb_build_object(
                            'grantor', grantor.rolname,
                            'grantee', COALESCE(grantee.rolname, 'PUBLIC'),
                            'privilege', access.privilege_type,
                            'grantable', access.is_grantable
                        )
                        ORDER BY
                            COALESCE(grantee.rolname, 'PUBLIC'),
                            access.privilege_type,
                            access.is_grantable
                    )
                    FROM aclexplode(
                        COALESCE(
                            namespace.nspacl,
                            acldefault('n', namespace.nspowner)
                        )
                    ) AS access
                    JOIN pg_roles AS grantor ON grantor.oid = access.grantor
                    LEFT JOIN pg_roles AS grantee ON grantee.oid = access.grantee
                ) AS effective_acl
            FROM pg_namespace AS namespace
            JOIN pg_roles AS owner ON owner.oid = namespace.nspowner
            WHERE namespace.nspname IN ('engram', 'engram_meta')
        ) AS schema_row
    ),
    'relations', (
        SELECT jsonb_agg(
            to_jsonb(relation_row)
            ORDER BY relation_row.relkind, relation_row.relname
        )
        FROM (
            SELECT
                relation.relname,
                relation.relkind,
                owner.rolname AS owner,
                relation.relrowsecurity,
                relation.relforcerowsecurity,
                (
                    SELECT jsonb_agg(
                        jsonb_build_object(
                            'grantor', grantor.rolname,
                            'grantee', COALESCE(grantee.rolname, 'PUBLIC'),
                            'privilege', access.privilege_type,
                            'grantable', access.is_grantable
                        )
                        ORDER BY
                            COALESCE(grantee.rolname, 'PUBLIC'),
                            access.privilege_type,
                            access.is_grantable
                    )
                    FROM aclexplode(
                        COALESCE(
                            relation.relacl,
                            acldefault(
                                CASE
                                    WHEN relation.relkind = 'S' THEN 'S'::"char"
                                    ELSE 'r'::"char"
                                END,
                                relation.relowner
                            )
                        )
                    ) AS access
                    JOIN pg_roles AS grantor ON grantor.oid = access.grantor
                    LEFT JOIN pg_roles AS grantee ON grantee.oid = access.grantee
                ) AS effective_acl
            FROM pg_class AS relation
            JOIN pg_namespace AS namespace ON namespace.oid = relation.relnamespace
            JOIN pg_roles AS owner ON owner.oid = relation.relowner
            WHERE namespace.nspname IN ('engram', 'engram_meta')
              AND relation.relkind IN ('r', 'p', 'S', 'v', 'm')
        ) AS relation_row
    ),
    'policies', (
        SELECT jsonb_agg(
            to_jsonb(policy_row)
            ORDER BY policy_row.tablename, policy_row.policyname
        )
        FROM (
            SELECT
                tablename,
                policyname,
                permissive,
                roles,
                cmd,
                qual,
                with_check
            FROM pg_policies
            WHERE schemaname = 'engram'
        ) AS policy_row
    )
));
