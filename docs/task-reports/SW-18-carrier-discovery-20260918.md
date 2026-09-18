# SW-18 carrier qualification discovery

The running root gate at f857f296 selected the owned-database canonical carrier
fixture from the native component runner's carrier/test_*.py glob. Unlike the
explicit run_canonical launcher, this runner does not provision its database,
release binary or evidence directory. The exact unchanged test reproduced
KeyError(ENGRAM_SWARM_EVIDENCE_DIR) before constructing a World in 1.561 seconds.
The full root gate is still running; this report does not assign its final result.

The canonical fixture moves byte-for-byte to canonical.py, outside native
component discovery. Its explicit owned-database launcher selects the new module;
the original-plan fixture imports the same helpers through the new module.
Every physical, canonical, retry and failure assertion remains unchanged. No
skip guard, environment fallback, acceptance limit or production change is added.
This is a user-assigned bounded gate repair, not completion of SW-18 dependencies
or its six-worker/model acceptance criteria.

The retained probe invokes the real native runner and intercepts only unittest's
execution runner to inspect its selected tests. Before the rename, selection is
239 cases and the intended exclusion assertion fails. Afterward, 238 cases are
selected: the single owned-database canonical case is the only removed ID, with
no added cases. Explicit loading of the dedicated module still selects its one
unchanged canonical case. This is discovery proof, not execution of those 238
physical tests or a repeat of the dedicated canonical scenario.

Five scanned lossless raw/gzip pairs and four source hashes are retained in
tests/swarm/carrier/evidence/discovery/receipt.json, including the direct missing-
environment failure, selection RED/GREEN, exact probe and focused Ruff check/
format PASS. Root fmt/lint/test await the combined source; the ongoing QA tree
and its original log were not changed or stopped. Earlier actual dedicated
carrier evidence remains attached to its original source revision.
