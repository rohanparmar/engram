# SW-29 cumulative terminal evidence deadline

This test-only slice qualifies the existing 60-second cumulative terminal
capture correction at `c2372907ce6d38d79eb62cb3611b515973b67d31`. It changes
no production code, physics profile, command lease, public contract, evidence
validity, policy or acceptance predicate.

The agreed public seam is the compiled G1 runtime with a real NativeRun, owned
PostgreSQL and authenticated mission tools. The fault delays each original
Observe reply by 0.12 seconds in the test transport send hook while the actual
native owner continues ticking. The test checks serialized reply bytes remain
unchanged; it does not create readings or write simulator state. It requires
more than 128 delayed replies, original native COMPLETED, canonical UNKNOWN,
no VERIFIED projection, all consecutive same-execution observation gaps above
50 ticks, and runtime failure with its real terminal-evidence-timeout diagnostic
before 80 seconds from backend startup. This outer test bound includes normal
navigation and process overhead; the production bound remains 60 seconds from
first terminal capture, not 80 seconds.

## Actual differential evidence

The retained bbae binary has the original two-file deadline regression; the
retained c237 binary has only that correction. An APFS copy-on-write clone of the
quiescent build target kept the parent target independent. The old variant was
compiled in the isolated checkout (46.24 compiler seconds; 46.34 wrapper).

| Final run      | Actual result                                            | Runtime elapsed | Replies | Test / wrapper seconds |
| -------------- | -------------------------------------------------------- | --------------- | ------- | ---------------------- |
| bbae7c06 RED   | Still alive; original task UNKNOWN                       | 80.269651 s     | 420     | 82.477 / 88.54         |
| c2372907 GREEN | Exit 1, terminal evidence timeout; original task UNKNOWN | 70.594292 s     | 331     | 72.982 / 79.12         |

Both runs retained the single original native COMPLETED execution and a live
native host until fixture cleanup. Neither produced canonical success. The
correction therefore prevents successive 128-cut capture batches from renewing
the same execution's deadline.

The earlier RED (89.29 wrapper seconds) and GREEN (79.76 wrapper seconds) remain
in the packet. Their production snapshots omitted the two new test files. Only
the runner's source inventory was corrected before repeating both variants;
the final runs capture all 116 source paths, including the exact test and runner,
before and after. Every production byte was checked against its named source.
The initial results are not presented as fully pinned fixture qualification.

## Reproduction and provenance

Run from this checkout with its installed native Python environment, existing
owned database image and an explicitly retained compiled binary:

```sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=.:python:gen/python \
ENGRAM_SWARM_EVIDENCE_DIR=/absolute/new/evidence-directory \
ENGRAM_SWARM_LAUNCH_BINARY=/absolute/retained/engram-swarm \
python -B tests/swarm/g1/run_terminal_capture_deadline.py
```

For differential qualification the Rust source must match the supplied binary;
the final receipt records both binary SHA-256 values and exact source snapshots.
The runner creates and removes only its labelled owned database and exports
original admitted canonical Events before cleanup.

`tests/swarm/g1/evidence/terminal-capture-deadline/receipt.json` binds all four
runs, original commands/logs, signed public observations/reports, canonical
Events, captured sources and the archival script. The 9,912 public payloads were
individually bounded and secret-scanned before lossless compression; the
4,357,855-byte archive and its 29,685,760-byte decoded tar have separate hashes.
Private credentials, native checkpoints and database files are excluded.

Repository-owned synthetic fixtures and existing dependencies are reused; no
third-party asset or dependency was added. There is no production compatibility,
policy, safety-limit or source-checkpoint identity change. Ruff format/check and
diff checks passed. Independent review and integrated root fmt/lint/test remain
pending at this slice's source freeze. This is a failure-path runtime test, not
whole-World restart, fresh-provider, full construction, final-goal or LIVE
acceptance.
