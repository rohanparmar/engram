# E-05 public consent operator

Status: development checkpoint. Existing receiver-only lifecycle and both actual
operator process cases pass; added isolation/output-loss assertions, canonical
schema snapshot, independent review and final root gates are pending.
Base: `641d4a6093f39629aa179766905bde639c09fbec` (source-only PR226).
The user assigned this bounded integration objective independently of unfinished
campaign dependency order. Joint LOOP-A/LOOP-B remain NOT_RUN.

## Problem, change and trust boundary

Homewalk needs a supported local way to submit actual consent sources and signed
journal commands. The existing owner already validates those bytes, but consent
source resolution switched a receiver-only connection to `engram_app`. Test
logins with both memberships concealed the defect and disagreed with configured
receiver credential validation.

Five `engram-homewalk-operator` verbs now compose the canonical source ledger and
consent journal: consent-admit-source, consent-enroll, consent-append,
consent-bind-manifest and consent-suspend. Closed hash-pinned wrappers explicitly
select authority v1/fceb or v2/aa9. Source admission requires an already-installed
exact policy and app-only credentials, matches the authority's tenant/site/actor/
source purpose, and retains original signed HUMAN/SERVICE EvidenceObject Events.
Journal commands require receiver-only credentials and unchanged original JSON
plus detached Ed25519 signatures. No private SQL or Rust call is required of
Homewalk. COMMITTED identifies an immutable journal head, never current consent.

Migration 0041 adds receiver SELECT and restrictive canonical context RLS on
exactly events, event_admission_records, actors, evidence_objects and
site_event_local_policy, plus context_matches EXECUTE. Source resolution keeps
the receiver role in the same transaction and restores journal scope before
writes. All three PostgreSQL harnesses now give the receiver login only its
receiver role; source helpers use the separate app-only credential.

Existing command/signature domains, participant authority, coverage obligations,
withdrawal synchronization, source key validity, native corpus limits, permanent
retry identity, locking, suspension and deletion-outbox semantics are unchanged.
No app membership, source mutation rights, policy replacement, consent grant,
automatic enrollment, signer, new listener or production activation is added.
The original four operator operations retain their existing output-failure codes.

The new operations return typed OUTCOME_UNKNOWN on ambiguous dispatch/receipt
output failure. A caller must retain and retry the exact original input; a later
key-currentness refusal does not prove that an earlier attempt was uncommitted.
The executable handoff is in `specs/homewalk-demo/v1/local-operator.md`, under
"Original consent sources and signed journal commands", linked from the existing
shared memory-loop entry point. New source/command/
receipt schemas do not replace the existing signed consent command schemas.

## Observed development evidence

| Check | Observed result |
| --- | --- |
| Receiver-only credential regression | RED: PostgreSQL refused SET ROLE engram_app; `/tmp/engram-consent-receiver-role-red.log` |
| Canonical lifecycle under receiver-only credential | GREEN: current_consent_receiver, 1 pass in 0.34 s; `/tmp/engram-consent-receiver-role-green.log` |
| Public operator contract | RED: missing public owner symbols. GREEN: 1 private/exact/closed input test; `/tmp/engram-consent-operator-contract-red.log`, `/tmp/engram-consent-operator-contract-green.log` |
| Actual fceb operator processes | PASS: source duplicate/new admission, enrollment, binding, cumulative withdrawal, suspension, exact fresh-process retries and credential refusal; 1.70 s, `/tmp/engram-consent-operator-process-green.log` |
| Actual aa9 operator processes | PASS: explicit authority pairing, enrollment and fresh retry; 0.92 s, `/tmp/engram-consent-operator-aa9-process-green.log` |
| Closed JSON Schema | PASS: 2 tests, 0.030 s; `/tmp/engram-consent-operator-schema-green.log` |
| Latest affected Clippy | PASS: Hub all targets, 5.09 s; `/tmp/engram-consent-operator-clippy-3.log` |
| Added output-loss and signature replay checks | Pending execution after the independent source-import PostgreSQL gate |
| Source SELECT isolation matrix | Pending execution: exact context positive; missing/wrong tenant, site, actor and purpose denied; no source writes or unrelated canonical SELECT |
| Migration snapshot / full fmt / lint / test | Pending final gate; database revision metadata is 41 and historical migration bytes are unchanged |
| Standards / Spec review | Pending fixed-point independent review |

The test seams are the supported operator process/receipt, canonical consent
owner and PostgreSQL RLS/ACL boundary. Explicit synthetic authorities supply the
test inputs. They do not establish actual participant authorization, native
producer adoption, physical capture or joint acceptance.

Initial all-target Clippy caught two doc-markdown items, then one test hex-format
iterator; both were corrected without relaxing lint. Initial root formatting
stopped because a fresh pnpm workspace attempted installation and reported
unapproved esbuild scripts. Frozen installation with scripts ignored completed;
the generated allowBuilds placeholder was removed, preserving the existing
lockfile/build policy. Logs: `/tmp/engram-consent-operator-fmt.log`,
`/tmp/engram-consent-operator-pnpm-setup.log`,
`/tmp/engram-consent-operator-fmt-2.log` and the three Clippy logs.

Commands use the pinned shared toolchain and a separately SHA-verified local mise
cache. PostgreSQL checks serialize with the source-import gate and clean up only
their own disposable containers. No shared service or source data is removed.

```sh
./scripts/mise.sh exec -- cargo test --locked -p engram-hub --test homewalk_consent_operator_contract
bash tests/homewalk_demo/current_consent_postgres.sh current_consent_receiver
bash tests/homewalk_demo/current_consent_postgres.sh operator::current_consent_public_operator
bash tests/homewalk_demo/current_consent_postgres.sh operator::current_consent_public_operator_aa9
bash tests/homewalk_demo/current_consent_postgres.sh source_scope::current_consent_source_reader_has_only_scoped_select
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance python -m unittest discover -s tests/homewalk_demo -p test_consent_operator_schema.py
```

## Provenance and remaining integration

Read-only research traced the existing owner/source/credential contracts at
4be824e and audited every consent test credential use. No third-party source or
fixture bytes were copied; Engram remains Apache-2.0. No generated protobuf files
change. The canonical migration snapshot and C-02 inventory must be mechanically
regenerated before final acceptance.

This subset makes legitimate consent inputs executable; their real owners still
must provide them. Source-only selected evidence retrieval, candidate-free HUMAN
image identity/teaching, populated qualified observation/history and fresh-agent
consumption remain required downstream work. Both joint loops remain NOT_RUN.
