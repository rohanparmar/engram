SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Existing commands retain their exact v1 bytes/digests. Version is explicit;
-- neither the permanent caller key nor logical session/revision is widened.
ALTER TABLE engram.homewalk_imports
    ADD COLUMN contract_version text NOT NULL DEFAULT 'engram.homewalk-import/v1',
    ADD CONSTRAINT homewalk_imports_contract_version_check
        CHECK (contract_version IN ('engram.homewalk-import/v1', 'engram.homewalk-import/v2'));

ALTER TABLE engram.homewalk_imports
    DROP CONSTRAINT homewalk_imports_check1,
    ADD CONSTRAINT homewalk_imports_request_digest_check CHECK (
        request_sha256 = public.digest(
            decode(CASE contract_version
                WHEN 'engram.homewalk-import/v1' THEN '454e4752414d00484f4d4557414c4b5f494d504f52545f5245515545535400563100'
                WHEN 'engram.homewalk-import/v2' THEN '454e4752414d00484f4d4557414c4b5f494d504f52545f5245515545535400563200'
            END, 'hex') || request_wire, 'sha256'));
