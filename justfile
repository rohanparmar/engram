set shell := ["bash", "-euo", "pipefail", "-c"]

default: doctor

# Validate the local toolchain and prepare the workspace.
bootstrap:
    ./scripts/bootstrap.sh

# Format all source currently present in the workspace.
fmt:
    ./scripts/mise.sh exec -- ./scripts/format.sh

# Run static and repository-contract checks.
lint:
    ./scripts/mise.sh exec -- ./scripts/lint.sh

# Run the current repository quality gate.
test:
    ./scripts/mise.sh exec -- ./scripts/test.sh

# Report tool availability without mutating the workstation.
doctor:
    ./scripts/doctor.sh

# Run an implemented swarm task suite; unknown/missing suites fail explicitly.
swarm-test $target:
    PYTHONDONTWRITEBYTECODE=1 python3 tools/swarm/task_test.py "$target"

# Report the complete source-checkout build identity as stable JSON.
version:
    ./scripts/mise.sh exec -- ./engram version --json

# Verify every installed tool against the cross-language version lock.
toolchain-check:
    ./scripts/mise.sh exec -- python tests/toolchain_conformance.py --installed

# Prove native dependency manifests still agree with committed lockfiles.
lock-check:
    ./scripts/check-lockfiles.sh

# Reject mutable container bases and validate committed digest syntax.
container-digest-check:
    ./scripts/check-container-digests.sh

# Resolve locked image indexes and verify their amd64 and arm64 children.
container-digest-check-remote:
    ENGRAM_VERIFY_REMOTE_DIGESTS=1 ./scripts/check-container-digests.sh

# Build the strict local documentation site.
docs:
    ./scripts/mise.sh exec -- ./scripts/docs.sh build

# Prove the docs build and that broken links fail closed.
docs-check:
    ./scripts/mise.sh exec -- ./scripts/docs.sh check

# Serve the documentation on localhost only.
docs-serve:
    ./scripts/mise.sh exec -- ./scripts/docs.sh serve

# Regenerate all four language bindings from the canonical EMP source.
proto:
    ./scripts/mise.sh exec -- ./scripts/proto.sh generate

# Run Buf STANDARD lint plus source and immutable-generator policy checks.
proto-lint:
    ./scripts/mise.sh exec -- ./scripts/proto.sh lint

# Compile the source with Buf and protoc and validate descriptor semantics.
proto-build:
    ./scripts/mise.sh exec -- ./scripts/proto.sh build

# Compare the source with the immutable base branch's accepted descriptor.
proto-breaking:
    ./scripts/mise.sh exec -- ./scripts/proto.sh breaking

# Run generation, compile, compatibility, boundary, and negative controls.
proto-check:
    ./scripts/mise.sh exec -- ./scripts/proto.sh check

# Verify migration checksums, source policy, and append-only Git history.
db-verify:
    ./scripts/mise.sh exec -- ./scripts/db.sh verify-source

# Apply all pending migrations to ENGRAM_DATABASE_URL or DATABASE_URL.
db-up:
    ./scripts/mise.sh exec -- ./scripts/db.sh up

# Show the exact applied migration receipts.
db-status:
    ./scripts/mise.sh exec -- ./scripts/db.sh status

# Exercise PostgreSQL, extensions, migration history, roles, and RLS health.
db-health:
    ./scripts/mise.sh exec -- ./scripts/db.sh health

# Compare a migrated database with the committed deterministic schema snapshot.
db-schema-check:
    ./scripts/mise.sh exec -- ./scripts/db.sh snapshot --check

# Run clean-database, tamper, concurrency, catalog, RLS, and atomicity tests.
db-test:
    ./scripts/mise.sh exec -- ./tests/database_migrations.sh

# Build and start the complete localhost-only development stack.
dev:
    ./scripts/dev.sh up

# Stop local containers while preserving PostgreSQL, NATS, and MinIO data.
dev-down:
    ./scripts/dev.sh down

# Recreate the local stack while preserving named development data.
dev-restart:
    ./scripts/dev.sh restart

# Prove every local infrastructure service and placeholder is healthy.
dev-health:
    ./scripts/dev.sh health

# Show long-running and completed one-shot local services.
dev-status:
    ./scripts/dev.sh status

# Delete only Engram's validated local Compose project and named data volumes.
reset-dev:
    ./scripts/dev.sh reset

# Run static safety tests and the destructive throwaway Compose lifecycle suite.
compose-test:
    ./scripts/mise.sh exec -- python tests/compose_contracts.py
    ./tests/dev_reset_scope.sh
    ENGRAM_COMPOSE_INTEGRATION=1 ./tests/compose_lifecycle.sh

# Check telemetry conventions, redaction, transport propagation, and both SDKs.
telemetry-test:
    ./scripts/mise.sh exec -- ./scripts/telemetry.sh check

# Emit the private hello trace/metrics/logs into a running local collector.
telemetry-hello:
    PYTHONPATH=python ./scripts/mise.sh exec -- uv run --frozen python services/hello-telemetry/main.py

# Regenerate the committed signed EventEnvelope fixture.
golden-fixtures:
    ./scripts/mise.sh exec -- ./scripts/conformance.sh fixtures-generate

# Prove fixture generation is byte-idempotent and manifest-bound.
golden-fixtures-check:
    ./scripts/mise.sh exec -- ./scripts/conformance.sh fixtures-check

# Regenerate the policy-neutral synthetic MCAP raw-facts fixture.
mcap-fixtures:
    ./scripts/mise.sh exec -- python3 adapters/mcap/fixtures/generate_synthetic_fixture.py

# Prove MCAP fixture byte identity, raw shape, and corruption controls.
mcap-fixtures-check:
    ./scripts/mise.sh exec -- python3 adapters/mcap/fixtures/generate_synthetic_fixture.py --check
    ./scripts/mise.sh exec -- python3 tests/mcap_fixture_contracts.py

# Prove generic robot records become canonical signed Event wires.
generic-grpc-adapter-test:
    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=adapters/generic-grpc:python:gen/python ./scripts/mise.sh exec -- uv run --frozen --group adapters python -m unittest discover -s adapters/generic-grpc/tests -v

# Prove LeRobotDataset v3 import ordering and byte-exact metadata round-trip.
lerobot-adapter-test:
    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=adapters/lerobot/src:python:gen/python ./scripts/mise.sh exec -- uv run --frozen --group adapters python -m unittest discover -s adapters/lerobot/tests -v

# Run the complete M3-009 adapter conformance surface.
adapter-conformance-test: generic-grpc-adapter-test lerobot-adapter-test
    ./scripts/mise.sh exec -- cargo test --locked -p engram-core --test adapter_event_schemas --test adapter_source_policy

# Validate the local OpenAI-compatible VLM proposal-only seam.
vlm-proposer-test:
    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=python ./scripts/mise.sh exec -- uv run --frozen python -m unittest -v engram.proposers.tests.test_vlm

# Validate the model-run Event, Claim, Evidence, and quarantine boundary.
proposal-ingestion-test: vlm-proposer-test
    ./scripts/mise.sh exec -- cargo test --locked -p engram-hub --test vlm_proposals --test proposal_ingestion_postgres

# Prove proposal ingestion atomically persists against disposable PostgreSQL.
proposal-ingestion-postgres-test:
    ./tests/site-ledger/postgres.sh model_proposal_ingest_atomically_appends_event_claim_and_exact_evidence out_of_domain_proposal_persists_quarantine_event_without_claim_or_belief proposal_rejects_evidence_object_outside_the_trusted_privacy_domain proposal_rejects_non_model_actor_without_durable_effect proposal_store_rejects_a_conflicting_caller_domain_policy proposal_rejects_a_missing_exact_evidence_reference proposal_receipt_reports_partial_event_completion_as_accepted

# Run the functionality-first event ledger and Inspector demo on loopback.
demo-event-ledger:
    ./scripts/demo-event-ledger.sh

# Prove the same demo path end to end, then remove its temporary state.
demo-event-ledger-smoke:
    ./scripts/demo-event-ledger.sh --smoke

# Run the ownership-transfer Claims, Belief, API, and Inspector demo.
demo-ownership:
    ./scripts/demo-ownership.sh

# Prove the same ownership demo path, then remove its disposable state.
demo-ownership-smoke:
    ./scripts/demo-ownership.sh --smoke

# Build and run two clean-state ownership demos and compare stable receipts.
demo-ownership-clean-state-test:
    ./scripts/mise.sh exec -- python3 tests/demo_ownership_clean_state.py

# Build and run two complete MVPs from independent build/runtime state.
demo-mvp-clean-state-test:
    ./scripts/mise.sh exec -- python3 tests/demo_ownership_clean_state.py --mvp

# Run ownership projection through action evaluation, commit, and Inspector.
demo-action-loop:
    ./scripts/demo-ownership.sh --action-loop

# Prove the same action loop from disposable state, then clean it up.
demo-action-loop-smoke:
    ./scripts/demo-ownership.sh --action-loop-smoke

# Run the complete interactive Event-to-two-robot MVP on disposable local state.
demo-mvp:
    ./scripts/demo-ownership.sh --mvp

# Prove the same complete MVP unattended, emit stable receipts, and clean up.
demo-mvp-smoke:
    ./scripts/demo-ownership.sh --mvp-smoke

# Manage the owned persistent local Hub/Inspector profile; init and reset are explicit.
memory-demo *args:
    ./scripts/mise.sh exec -- python3 scripts/persistent_demo.py {{ args }}

# Exercise profile safety without Docker or retained state.
memory-demo-test:
    ./scripts/mise.sh exec -- python3 tests/persistent_demo.py

# Exercise actual service and database restart on owned throwaway state.
memory-demo-persistence-test:
    ENGRAM_PERSISTENT_DEMO_INTEGRATION=1 ./scripts/mise.sh exec -- python3 tests/persistent_demo.py

# Prove the integrated action/UI spine and all deterministic compiler receipts.
demo-product-spine-smoke:
    ./scripts/demo-ownership.sh --product-spine-smoke

# Prove the deterministic simulated two-embodiment procedure pilot end to end.
demo-two-robot-pilot-smoke:
    ./scripts/demo-ownership.sh --two-robot-pilot-smoke

# Prove the same two-embodiment pilot across the bundled software-fixture process boundary.
demo-two-robot-process-pilot-smoke:
    ./scripts/demo-ownership.sh --two-robot-process-pilot-smoke

# Bind one portable semantic procedure to two different robot manifests.
demo-skill-transfer:
    ./scripts/mise.sh exec -- cargo run --quiet -p engram-skill --bin engram-skill-demo

# Run static checks for all golden-event conformance implementations.
conformance-lint:
    ./scripts/mise.sh exec -- ./scripts/conformance.sh lint

# Build and run the four-language signed golden-event suite.
conformance:
    ./scripts/mise.sh exec -- ./scripts/conformance.sh check

# Re-run conformance using only the already verified C++ source cache.
conformance-offline:
    ENGRAM_CONFORMANCE_OFFLINE=1 ./scripts/mise.sh exec -- ./scripts/conformance.sh check

# Check formatters on product trees and every Git-visible candidate source.
ci-format-check:
    ./scripts/mise.sh exec -- python3 scripts/ci_format.py

# Run lint, schema, docs, workflow-contract, and negative fixture checks.
ci-contracts:
    ./scripts/mise.sh exec -- ./scripts/ci_contracts.sh

# Run the genuine Rust generated-binding unit tests.
ci-unit-rust:
    ./scripts/mise.sh exec -- ./scripts/ci_language_tests.sh rust local

# Run the genuine Python generated-binding unit tests with coverage.
ci-unit-python:
    ./scripts/mise.sh exec -- ./scripts/ci_language_tests.sh python local

# Run the genuine TypeScript generated-binding unit tests with coverage.
ci-unit-typescript:
    ./scripts/mise.sh exec -- ./scripts/ci_language_tests.sh typescript local

# Run the genuine C++ generated-binding unit test through CTest.
ci-unit-cpp:
    ./scripts/mise.sh exec -- ./scripts/ci_language_tests.sh cpp local

# Run all four per-language unit gates locally.
ci-unit: ci-unit-rust ci-unit-python ci-unit-typescript ci-unit-cpp

# Prove hostile workflow/base/security and acceptance fixtures fail closed.
ci-selftest:
    ./scripts/mise.sh exec -- ./scripts/ci_selftest.sh

# Replay tracked regressions and exactly 256 generated histories from the fixed smoke seed.
property-test:
    ./scripts/mise.sh exec -- cargo run --locked -p engram-property-tests -- --profile smoke --cases 256 --seed a782d05facbf842afbbfb160af1c6a8cd19b4d4d64143714a45ff5213dfd3bc3 --report-dir .cache/ci/property/smoke
    python3 scripts/property_test_report.py verify --report-dir .cache/ci/property/smoke
    python3 scripts/property_test_report.py require-pass --report-dir .cache/ci/property/smoke

# Replay tracked regressions and exactly 10,000 histories with a reproducible local seed.
property-test-nightly:
    ./scripts/mise.sh exec -- cargo run --locked -p engram-property-tests -- --profile nightly --cases 10000 --seed 9e3779b97f4a7c15d1b54a32d192ed0394d049bb133111eb8538ec9d7a4e2f61 --report-dir .cache/ci/property/nightly
    python3 scripts/property_test_report.py verify --report-dir .cache/ci/property/nightly
    python3 scripts/property_test_report.py require-pass --report-dir .cache/ci/property/nightly

# Scan the current Git-visible tree for high-confidence secrets.
ci-secrets:
    ./scripts/mise.sh exec -- python3 scripts/check_secrets.py

# Scan the current tree plus an explicit immutable ancestor contribution range.
ci-secrets-history base:
    ./scripts/mise.sh exec -- python3 scripts/check_secrets.py --base-ref "{{ base }}"

# Inventory resolved Rust/Python/Node/C++/Buf licenses against policy.
ci-licenses:
    ./scripts/mise.sh exec -- ./scripts/ci_security.sh licenses

# Run the checksum-pinned OSV dependency vulnerability scanner (networked).
dependency-scan:
    ./scripts/mise.sh exec -- ./scripts/security.sh dependencies

# Prove the dependency gate rejects a known-vulnerable disposable lockfile.
dependency-vulnerability-fixture:
    ./scripts/mise.sh exec -- ./scripts/security.sh dependency-fixture

# Build and scan every repository-built image, validate runtime privilege, and emit SBOMs.
container-security:
    ./scripts/mise.sh exec -- ./scripts/security.sh container

# Run locally reproducible secret, dependency-license, and Rust source policy.
ci-security-policy:
    ./scripts/mise.sh exec -- ./scripts/security.sh policy

# Run the complete networked M0-011 security baseline, including its hostile fixture.
security-all:
    ./scripts/mise.sh exec -- ./scripts/security.sh all

# Run only the fast, host-native M0-006 subset; this omits inherited required
# workflows, hosted multiarch proof, and the separately networked OSV query.
ci-fast-local: ci-format-check ci-contracts ci-unit ci-security-policy

# Compatibility alias for the explicitly limited fast local subset above.
ci-check: ci-fast-local

# Explicit offline persistent setup; no policy activation or model call.
swarm-setup config:
    PYTHONPATH=.:python:gen/python .venv/bin/python -m tools.swarm.local_setup setup --config {{ quote(config) }}

# Check local inputs without provisioning or live inference.
swarm-doctor config:
    PYTHONPATH=.:python:gen/python .venv/bin/python -m tools.swarm.local_setup doctor --config {{ quote(config) }}

# Foreground owned run; mode and private policy approval come from configuration.
swarm-up config:
    PYTHONPATH=.:python:gen/python .venv/bin/python -m tools.swarm.local_setup up --config {{ quote(config) }}

# Report actual owned database and launcher process state.
swarm-status config:
    PYTHONPATH=.:python:gen/python .venv/bin/python -m tools.swarm.local_setup status --config {{ quote(config) }}

# Stop the owned launcher then database, preserving its volume and evidence.
swarm-down config:
    PYTHONPATH=.:python:gen/python .venv/bin/python -m tools.swarm.local_setup down --config {{ quote(config) }}
