# E-05 explicit aa9 source assertion receiving

Status: this bounded assertion-admission slice is published on draft PR225 with
focused checks, `just fmt`, `just lint`, full `just test` and both independent
review axes passing at `82436c62e849cb189fab655db55cb3b3537de35f`.
Joint producer-to-memory acceptance remains NOT_RUN.

Full `just lint` passed at clean `125f4ccb5712d4ec5c4d60c3a9e99117e48ddd73`
(exit 0, `Static checks completed.`), log `/tmp/engram-aa9-lint-125f4cc.log`.
Independent Spec review reports zero unresolved findings. Standards found one
P3: the canonical protobuf field comments still unconditionally named v1/fceb.
The comments now qualify each exact pair by its registered outer Event schema;
the original registry behavior is unchanged. Pinned `just proto` regenerated
Rust/TypeScript comments and the generated inventory; no generated files were
hand-edited. New append-only draft 0015 records the changed source-tree hash
with descriptor bytes identical to 0014 (SHA-256
`de2d6a22152b9f6f996cd31fcaa0e3647ad9b116cf3a7a13473126c5bd4283cd`). All earlier
descriptor and validator identities remain untouched. Generation passed in
`/tmp/engram-aa9-proto-comments.log`; the protocol gate and Standards closure
at 82436c6 pass. Reviews: `/tmp/engram-aa9-standards-125f4cc.md` and
`/tmp/engram-aa9-spec-125f4cc.md`.
Initial base: `cf94ae65eb6d45085057ae67c1a083470ec7136e`. The user assigned this
bounded integration objective independently of task-graph dependency order.
This is one usable ingress slice, not campaign or LOOP-A/LOOP-B completion.

The initial aa9 checkpoint is `d7158d0`; the combined slice incorporates operator
checkpoint `6e3786d34090ab1e8a9329b2a10290b550e1a0f7`, which is its review base.
Merge conflicts were confined to append-only ledger entries and generated
inventory/list additions: both lane entries and both file lists are preserved,
then the inventory is regenerated. The operator's 6e3786d full gate separately
failed its first Python CLI import phase assertion (EVIDENCE_PENDING versus
required REVIEW_PENDING); its unchanged isolated case and later full rerun both
passed. That separate result does not replace this branch's full gate.

Homewalk's resealed producer uses an explicit aa9 assertion/profile pair while
Engram's original five/nine-entry registries intentionally accept only fceb.
The new one-entry registry reuses the unchanged canonical protobuf descriptor
but selects a new outer schema version and immutable validator manifest. Existing
decoders/registries/validator manifests and historical schema receipts retain
their original identities. Rust and packaged Python expose an explicit aa9
decoder rather than widening the original decoder. No generated file is edited.

The real Hub now offers POST `/v1/homewalk/source-verifications/aa9aad6` under
the new closed receiving v2 opt-in. It authenticates a current BRIDGE Import grant
before body reads and reuses canonical source append, exact wire retention and
transactional authorization/revocation. It does no native material I/O, consent
enrollment, model registration, Entity/Claim/Belief creation or qualification.
The old native v2 import still requires fceb. The new OpenAPI and existing shared
handoff/local receiving contract publish exact fields, limits and failures.

## Observed evidence

All runtime inputs below are receiver-side synthetic signed Events. They are
not the actual sealer archive, app capture, native execution or empirical result.

| Check | Observed result |
| --- | --- |
| Rust decoder/registry seam | RED missing explicit functions; GREEN 11 tests across new profile, original ingest and payload suites |
| Python explicit decoder | RED missing decoder; GREEN 11 new/original ingest tests |
| Public HTTP source owner | RED missing owner/router; GREEN 1 PostgreSQL case, 0.40 s, including exact wire/schema receipt retention after owner reopen, unchanged old receipt, wrong profile and pre-body role/revocation refusal |
| Actual configured receiver | RED unsupported v2 configuration, 1 failed in 2.11 s; GREEN aa9 explicit route and unchanged HUMAN route cases, 2.15 s and 2.35 s |
| Startup schemas and Python compatibility | 16 passed in 0.161 s; v1 rejects the new field, v2 requires explicit selection and retains original native fields |
| Actual configured positive/restart | Signed aa9 Event ACCEPTED, process restart without reseeding and exact-byte DUPLICATE passed in 63.26 s; log `/tmp/engram-aa9-public-process-final.log` |
| Final public source owner rerun | 1 passed in 20.36 s after the configured process scenario, including exact historical receipts and current refusal controls |
| Formatting / affected Clippy | Formatting passed after frozen dependency setup. Initial Clippy rejected a wildcard production import; explicit imports fixed it and all-target core/Hub Clippy passed in 14.29 s |
| Final required gates | At clean 82436c6, `just fmt`, `just lint` and `just test` passed. The full test command exited 0 and ended `Foundation test gate completed.` |
| Independent review | Standards: 0 unresolved, 0 smell findings after the canonical comment correction. Spec: 0 unresolved. |

Final logs: `/tmp/engram-aa9-fmt-final.log`,
`/tmp/engram-aa9-lint-82436c6.log`, `/tmp/engram-aa9-proto-check-82436c6.log`
and `/tmp/engram-aa9-test-82436c6.log`. The full test log records 374
site-ledger case starts, including the owned database/process restart case;
35 fresh-database projection guard cases; Python/Rust/TypeScript/C++ golden
conformance; and property smoke PASS. No required check was skipped in the
successful final gate. These results remain synthetic receiver evidence.

The successful full-gate invocation used the pinned toolchain:

```sh
PYTHONDONTWRITEBYTECODE=1 \
ENGRAM_TOOL_CACHE_DIR=/Users/rohanparmar/Desktop/engram/.cache/engram-tools \
ENGRAM_MISE_ROOT=/Users/rohanparmar/Desktop/engram/.cache/mise/macos-arm64 \
./scripts/mise.sh exec -- just test
```

The initial combined Python invocation omitted `tests/homewalk_demo` from
PYTHONPATH, causing two fixture-module import errors while five startup schema
checks passed. Corrected invocation below passed all sixteen; no assertion was
removed. Logs: `/tmp/engram-aa9-profile-red.log`, `profile-green.log`,
`python-red.log`, `python-green.log`, `public-source-red.log`,
`public-source-green.log`, `startup-red.log`, `startup-green.log`,
`profile-schema-python.log` and `profile-schema-python-2.log` under the same
`/tmp/engram-aa9-` prefix.

Initial `just fmt` stopped when pnpm's automatic fresh-worktree dependency setup
reported an ignored esbuild script and inserted an unresolved build-policy
placeholder. `pnpm install --frozen-lockfile --ignore-scripts` completed; only the
automatic placeholder was removed. No dependency build or build-policy change
was authorized by this task. The worktree now has the exact pinned mise executable
with SHA-256 `d49a88ec8a5eec6f9b5ad2f46bd450a381cb05105eee6f78d7a8ca86116af98d`.
Logs: `/tmp/engram-aa9-fmt.log` and `/tmp/engram-aa9-pnpm-install.log`.
Successful formatting: `/tmp/engram-aa9-fmt-2.log`. Clippy failure/pass:
`/tmp/engram-aa9-clippy.log`, `/tmp/engram-aa9-clippy-2.log`.

```sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=python:gen/python:tests/homewalk_demo \
ENGRAM_TOOL_CACHE_DIR=/Users/rohanparmar/Desktop/engram/.cache/engram-tools \
ENGRAM_MISE_ROOT=/Users/rohanparmar/Desktop/engram/.cache/mise/macos-arm64 \
./scripts/mise.sh exec -- uv run --frozen --group ci --group conformance --group docs \
python -m unittest test_local_receiving test_aa9_profile test_c02_ingest -v

PYTHONDONTWRITEBYTECODE=1 \
ENGRAM_TOOL_CACHE_DIR=/Users/rohanparmar/Desktop/engram/.cache/engram-tools \
ENGRAM_MISE_ROOT=/Users/rohanparmar/Desktop/engram/.cache/mise/macos-arm64 \
./scripts/mise.sh exec -- uv run --frozen --group ci tests/site-ledger/postgres.sh \
  aa9_sources::aa9_source_admission_retains_exact_receipts_and_current_authorization \
  native_startup::aa9::aa9_source_route_requires_its_explicit_receiving_profile \
  native_startup::native_startup_human_route_requires_separate_explicit_opt_in
```

## Producer provenance and remaining acceptance

The independently inspected producer is `aa9aad6a476f25ed869e459bd1fc2b495bc46d0f`.
Corrected report `560e71420cc109f22b4e8f6d38cd5580535b1288` verified 95/95 inventory
hashes and Git blob identities with zero omissions/extras. Both sealer archives
are unchanged. The separate app checkpoint is
`f474e5ce922d31e04517fc6d333ed396c44d91fa`, application source
`4ae7a87481256d6c2b7da13213a6b68211b6b952`. The bounded follow-up report is
`/tmp/engram-homewalk-report-560e714-followup.md`; it reran no native/device tests.
No third-party fixture bytes were vendored and no license scope changed.

Native aa9 material/installation/consent composition, a model-independent source
import journal, actual HUMAN image OBJECT/PLACE registration, teaching and
qualified observation/history remain incomplete. Source assertion admission
does not establish current export permission or promote an unqualified result.
The Homewalk-owned runner has not demonstrated either joint loop at this pin.
