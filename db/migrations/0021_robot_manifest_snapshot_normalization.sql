SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- PostgreSQL expands BETWEEN while storing CHECK expressions, then removes
-- redundant grouping after a schema-only dump is restored. Re-declare the
-- affected constraint with the expanded comparisons so the generated schema
-- snapshot is byte-stable across restore. The predicate is logically
-- identical to its 0020 definition.
ALTER TABLE engram.robot_manifest_versions
    DROP CONSTRAINT robot_manifest_versions_manifest_version_check,
    ADD CONSTRAINT robot_manifest_versions_manifest_version_check CHECK (
        octet_length(manifest_version) >= 1
        AND octet_length(manifest_version) <= 256
        AND manifest_version = btrim(manifest_version)
        AND manifest_version !~ '[^\x20-\x7e]'
    );
