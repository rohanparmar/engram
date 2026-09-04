# Persistent-memory campaign

The maintainer assigned the Engram portion of the 5 September 2026
[implementation specification](sources/IMPLEMENTATION_SPEC.md) and
[acceptance matrix](sources/ACCEPTANCE_MATRIX.md). Homewalk is on a different
computer and is outside this checkout's implementation scope.

Baseline: `86278a18dcb6c4f1537eed77cb47c3c91670dc28`, verified against remote
`main` on 5 September 2026. The checkout was clean. Open pull requests were
dependency updates, with no overlapping product implementation.

The referenced `DEMO_TASKS.jsonl`, `INTERFACES.md`, and `SOURCE_AUDIT.md` were
not supplied or found locally. The breakdown below is derived from the two
supplied documents. It is not a copy of the missing task bundle and does not
change canonical milestone statuses. The user assigned this bounded campaign,
so the canonical graph's ordinary task-selection order does not select its
scope. Required contracts, checks and human approval boundaries still apply.

## Engram scope and traceability

| Campaign work | Canonical task surfaces | Acceptance |
|---|---|---|
| E-01 persistent runtime | M0-008, M1-011 | A04, A18, A20 |
| E-02 source admission | M1-002/006, M3-009 | A01–03, A15 |
| E-03 reviewed import | M1-004/006, M2-002/003, M4-007 | A02–04 |
| E-04 external identity mapping | M2-001/010, M5-004 | A03, A13 |
| E-05 reviewed validation | M2-002/003/005, M5-003/005/006/008 | A02, A07, A13 |
| E-06 world projection | M2-006/007, M5-005/006/007/010 | A02, A07 |
| E-07 temporal scoped reads | M2-004, M6-001/002/003 | A02, A04, A08 |
| E-08 compilation and freshness | M6-005/006/007/008/009/010 | A02, A08, A12 |
| E-09 episode/commitment views | M8-010/012, M9-008/009, M10-006 | A10–11 |
| E-10 procedure registry | M10-001/002 | A09–10 |
| E-11 applicability/binding | M10-003/004, M6-006, M7-006 | A10, A16 |
| E-12 recovery lifecycle | M10-006/007, M9-008/009 | A09–10 |
| E-13 simulator adapter | M10-004/005/006 | A09, A11, A16 |
| E-14 observed-effect verification | M8-010/012, M10-005/006 | A09, A11–12 |
| E-15 public SDK/CLI | M1-006/007, M6-011, M12-002 | A03–04, A10 |
| E-16 Inspector | M1-009, M2-009, M6-011, M10-008 | A19 |
| E-17 revocation propagation | M6-001/006, M7-005/006/010, M13-002/003 | A12, A19 |

M0-008 is DONE. The other mapped canonical tasks remain TODO in the graph;
existing source frequently represents tested bounded Draft implementations.
Source presence, exercised behavior, and formal acceptance remain distinct.

## Persistent local runtime

```sh
just memory-demo init
just memory-demo up
just memory-demo status
just memory-demo down
just memory-demo up
just memory-demo restart
```

`init` creates `.engram-demo/` once with private permissions, random identities
and local credentials. It refuses to replace existing state. `up` builds the
actual local Hub and Inspector API, starts a separately owned PostgreSQL
container and named volume, applies the canonical migration runner using the
dedicated migrator image, and serves the existing Inspector. Startup creates
only tenant/site/actor installation metadata. It does not seed Events, Entities,
Claims, Beliefs, policies, procedures or outcomes.

The default listeners are Inspector UI `http://127.0.0.1:18080`, Hub HTTP
`http://127.0.0.1:18081`, Inspector API `http://127.0.0.1:18082` and Hub gRPC
`127.0.0.1:15051`. Configure the API address and private memory capability in
the existing Inspector controls. Credentials are in the private profile file;
do not copy that file or raw home evidence into commits or run reports.

`down` stops the application processes and database, preserving the named
database volume, local SQLite state, evidence directory and profile. `restart`
uses the same identities and data. Use `--state-dir /absolute/new/path` before
the command for an isolated profile; the parent must exist. Its four `ports`
may be adjusted in the private profile before startup. Remote Docker endpoints
and reused resources with different ownership labels are rejected.

Before first startup, an operator may add a `source_policy` object to the private
profile with `path` (absolute regular-file path) and `sha256` (64 lowercase hex
digits over its exact bytes). The actual Hub checks the bounded file, digest,
schema and registered sources; all ingress transports share one immutable
snapshot. Its digest is included in the runtime receipt. Ambient source-policy
environment variables are deliberately ignored by this profile. Invalid
configured input never falls back to the fixture policy. This does not activate
production authority or qualify a Homewalk producer. Once the database has
recorded a candidate, changing its bytes is rejected by the existing append-once
policy lifecycle; there is no implicit rotation command.

`reset` requires `--confirm-profile-id` with the exact current ID. It stops the
profile, moves its directory to a sibling `.retired-<profile-id>` archive, and
creates new identities. The old stopped database container and named volume
are retained for recovery; reset does not reclaim disk space or implement
privacy deletion. Recover by stopping the new profile and restoring the
archived directory to its original path. Do not delete a retained archive
without also inventorying its matching database volume.

The current profile is explicitly `fixture-ci` and `LOCAL_DEVELOPMENT_ONLY`.
Captured/live/physical modes fail with `BLOCKED` before creating state. E-01
does not qualify Homewalk source admission, implement capture ingestion, run a
model, or enable a robot adapter. Those are separate campaign requirements.

## Evidence boundaries

`just memory-demo-test` runs local profile checks. The opt-in
`just memory-demo-persistence-test` starts the actual runtimes and database on
throwaway state, creates an arbitrary synthetic Entity through the existing Hub
operator interface, and reads it through the Inspector before and after a full
application/database stop. It also checks retained file bytes and identities.
This is an Engram persistence check, not A04's final captured-memory acceptance.

Real capture, fresh model sessions, reconstructed-home qualification, actual
Homewalk simulator dynamics, robot A/B integration, isolated interventions and
the 40-triple comparison remain cross-system acceptance requirements. Engram
fixtures cannot establish them. Every final result must distinguish contract
checks from real-input and empirical claims.
