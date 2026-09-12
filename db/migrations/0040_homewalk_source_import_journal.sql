SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Add only the source-only command identity. Existing wire/digest domains,
-- defaults, permanent cross-version keys, RLS and immutable receipts stay intact.
ALTER TABLE engram.homewalk_imports
    DROP CONSTRAINT homewalk_imports_contract_version_check,
    ADD CONSTRAINT homewalk_imports_contract_version_check CHECK (contract_version IN (
        'engram.homewalk-import/v1', 'engram.homewalk-import/v2',
        'engram.homewalk-source-import/v1')),
    DROP CONSTRAINT homewalk_imports_request_digest_check,
    ADD CONSTRAINT homewalk_imports_request_digest_check CHECK (
        request_sha256 = public.digest(
            decode(CASE contract_version
                WHEN 'engram.homewalk-import/v1' THEN '454e4752414d00484f4d4557414c4b5f494d504f52545f5245515545535400563100'
                WHEN 'engram.homewalk-import/v2' THEN '454e4752414d00484f4d4557414c4b5f494d504f52545f5245515545535400563200'
                WHEN 'engram.homewalk-source-import/v1' THEN '454e4752414d00484f4d4557414c4b5f534f555243455f494d504f52545f5245515545535400563100'
            END, 'hex') || request_wire, 'sha256'));
