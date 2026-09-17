Standards closure — 2026-09-17

Fixed range: `082569d515af6c04cecb19d4ff87e511385bccf9...f03ed009b89c2caf795b231fb6f7e074ed19c20b`. Both references resolve; the base is the direct parent. One DCO-signed commit, “Keep validated mission retry receipts open through durability checks,” changes five files. Read-only review; no tests or builds rerun.

**Documented standards: prior P2 closed; no new material violation found.** Against AGENTS’ safety/evidence requirements and SW-11/SW-13’s bounded tool and original-key recovery contract, `mission_tools.py` now keeps the `O_NOFOLLOW | O_NONBLOCK` receipt descriptor open through bounded reading, complete existing record validation and fsync. `_post` no longer reopens a replaceable pathname. The descriptor/current-entry identity check refuses the observed replacement; fsync uses the already validated regular file. Typed journal failures retain the original operation key. Canonical authority, idempotency, HTTP fields and private journal format are unchanged.

`test_mission_tools.py` schedules an actual regular-file-to-FIFO replacement through a wrapper that still executes the real decoder, then checks the public tool result and actual TCP transcript. Its parent owns the child, enforces the three-second deadline, kills/reaps it on timeout, and cleans the owned temporary directory. The retained red reached the FIFO and timed out; green returned `INVALID_OPERATION_JOURNAL`, retained the original key and made zero TCP requests.

Evidence archive SHA256 `5ec36936fbbd3b205b3f74bb1a640f6f7afc1cef028ca639ad3b055ce9116c30` matches. All 119 entries, seven receipts and eleven fixed source hashes authenticate; the original archive/manifest remain byte-exact. Final 17-case module invocation passed in 3.586818 seconds including startup; scoped Ruff checks passed. The earlier direct-script fixture-import failure is retained and accurately distinguished from the unchanged-source module success.

**Heuristic smells:** none material in this delta. Keeping validation and durability on one descriptor removes the unsafe duplicated open without introducing a new abstraction. The `sync` option has a concrete current caller.

Dependencies/generated contracts remain unchanged. Qualification labels the installed Codex fixture synthetic and makes no LIVE, canonical-owner, combined root or G1 claim. Those acceptance boundaries remain pending separately.
