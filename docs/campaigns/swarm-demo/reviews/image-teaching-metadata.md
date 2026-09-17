# Bounded metadata and scope review

Reviewed uncommitted candidate over `d4dde30d7f8d51ebfefd6e55b7607dc5033a4a30`
read-only in `engram-swarm-construction`; scope is the catalog, new transition
receipt and `scope_guard.py`/`test_foundation.py` diffs. The concurrent launcher
test change and `.venv` are excluded. No tests or builds were run by this reviewer.

The enforcement remains narrow. The canonical catalog is exactly the independently
computed `995a6b3b…90ef`; all 740 paths and non-file metadata match, and all 17
cumulative current hashes verify. Original protection remains
`0b85de7d…f246`; 642 other protected files remain byte-identical. The only source
exceptions are the prior consent test oracle and the approved canonicalizer.
The guard still authenticates the receipt and original catalog, rejects symlinks,
checks complete path sets/current hashes, and forbids other runtime name matches.

The new runtime-name exception requires both the exact
`services/hub/src/mission/local_database.rs` path and SHA
`0e238965…42792b`. Those bytes equal the independently reviewed `4c333aac`
module. Its matching names are canonical migration-0042 SQL table/function/lock
names; it imports no external Homewalk module and launches no external process.
The test copies that real file and verifies byte tampering is rejected. This
does not create a directory exemption or allow new runtime calls.

The initially stale receipt description/history chain is now corrected. Final
receipt `1a84cb21…d2d7` explicitly describes the helper correction, chains to
`shared-catalog-consent-withdrawal.json` (`c567d513…d5a6`), and retains the immediate
`5f26b42d…ee61` catalog byte-for-byte from `282a218e`. The guard pins that exact
receipt; canonical catalog `995a6b3b…90ef` and the two bounded source exceptions
are unchanged. The prior finding is closed.

Exact audits: `/tmp/engram-image-teaching-metadata-audit.json` and
`/tmp/engram-image-teaching-metadata-closure-audit.json`; initial review retained
separately. Parent reports nine foundation tests PASS2.120s before this final
receipt-only chain correction. No reviewer rerun, broader allowance, source
weakening or new material defect identified in this bounded review. Final
commit/combined root acceptance is not asserted.
