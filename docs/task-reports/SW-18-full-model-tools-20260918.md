# SW-18 full-profile model tools

Bounded integration against source-v1 TASKS SW-18 and INTERFACES: workers propose
only through scoped tools, with original operation identity retained across lost
replies. This is local HTTP and forced-provider boundary evidence, not LIVE,
canonical owner acceptance, useful physical concurrency, or full-demo completion.

The trusted constructor selects `full=True, staged=True`. Only this mode admits
battery exchange and inspection; standalone navigation/service use intent v1 and
staged operations use v2. Empty-stage peer consent is v2 and requires a separate
trusted `service_primary_ids` roster. The canonical owner still authenticates the
exact service qualification, current manifests, consent and resources. Service
context wakes the recipient before consent and the primary afterward; running
work does not wake either worker. No model argument selects a capability profile.

Full operation journals retain at most 1024 originals, versus the unchanged old 128. Worker record bytes remain 32768; a full planning supervisor has a 65536-byte
record bound. These explicit limits and service rosters enter the immutable
journal binding. Maximum record storage is 32 MiB per full worker and 64 MiB per
full planning supervisor, plus small binding/acceptance markers. No originals are
removed, rotated or replaced; exhaustion fails closed. Old binding bytes remain
unchanged.

The generated original catalogue has 69 nodes and a canonical proposal of 8679
bytes (hash in receipts). The trusted full supervisor's `propose_plan` alone gets
32768 input bytes through `Tool.max_argument_bytes`. Every other tool and all
outputs retain 8192 bytes. The driver rejects larger limits for non-supervisor or
non-planning tools. No tool or schema gives access to private configuration or
native poses. Canonical protobuf JSON accepts omitted default fields while still
rejecting unknown keys, enum values and noncanonical supplied scalar types.

Evidence is under tests/swarm/agents/evidence/full-tools. Initial RED demonstrates
missing full-mode support and old omitted-default refusal. Intermediate fixture
failures are retained verbatim. Tests exercise actual loopback HTTP, retained
service/consent retries, wrong peer scope, legacy mode refusal, 129 durable worker
originals/reopen, a 69-node plan, and the installed local Codex app-server with a
forced localhost provider proving the default 8 KiB denial and explicit planning
acceptance. No provider credentials or LIVE calls were used. Final combined test
result is recorded in the evidence manifest. Focused Ruff format/check and git
diff --check pass. Root just fmt/lint/test and independent review are assigned to
the coordinator after integration; they were not run in this isolated lane.

No dependencies or generated contracts changed. Changes are repository-authored
Python and synthetic test inputs; the installed pinned Codex binary is exercised
through the existing fixture. Rollback selects legacy constructors with their
original journal identity; never reopen full journals under a different identity.
