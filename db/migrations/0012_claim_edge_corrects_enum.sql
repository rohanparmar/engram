SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- PostgreSQL cannot safely use a newly added enum value until the transaction
-- that adds it commits. Keep CORRECTS isolated from the v1 lineage shape in
-- the next migration. This internal candidate does not change the Draft EMP.
ALTER TYPE engram.claim_edge_kind ADD VALUE 'CORRECTS' AFTER 'SUPERSEDES';
