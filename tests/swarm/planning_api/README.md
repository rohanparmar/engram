# Canonical planning HTTP and tools qualification

Source commit `d782adac` adds supervisor-only stateless preview, exact-intent
SHA256 acceptance, and revision-paged plan context with the frozen denominator.
`MissionApiState::open_with_planning` receives trusted nominal qualification
separately; model requests cannot supply it. Existing auth, Origin/Host/CSRF,
revocation, timeout and owner current-manifest checks remain in force.

Enable supervisor model tools with `planning_enabled=True`. Keep `inspect_cad`
from CAD tools; use canonical `MissionTools.propose_plan` rather than registering
two tools under that name. Acceptance reuses the saved original intent/key and
reconciles through `results`. An append-only private marker distinguishes a
preview from an acceptance request after restart. Retrying a preview cannot
implicitly accept it. Native-only lift remains absent from deployed model and
HTTP skill request schemas until its canonical verifier is qualified.

Evidence: [manifest](evidence/manifest.json) and [full retained qualification](evidence/qualification-20260917.tar.gz).
Final results: 2 actual TCP/PostgreSQL planning cases, 23 legacy HTTP cases,
3 planning tool cases, 17 existing mission tool cases, and 3 generated HTTP
schema cases passed. Clippy, focused Rust formatting and Ruff passed. Python
planning tests use synthetic HTTP and are not owner or LIVE evidence. TCP/DB
fixtures use two task nodes and a fixed synthetic 96-requirement catalogue;
they are not full CAD construction acceptance.

Failures retained include missing implementation RED, fixture source admission
and profile mismatch, preview-response size, preview-retry semantics, native
lift tool advertisement, Clippy cleanup, and generated-output parsing mistakes.
All owned DB containers were removed by the identity-checked harness cleanup.

Run with the repository managed tool environment and independent Cargo target:

```sh
PYTHONPATH=.:python:gen/python ./scripts/mise.sh exec -- python tests/swarm/planning_api/run.py
PYTHONPATH=.:python:gen/python ./scripts/mise.sh exec -- python -m unittest discover -s tests/swarm/planning_api -p test_tools.py
```

On this host qualification reused the existing physics Python environment
read-only and cloned the Cargo/node dependency caches into this worktree.
`pnpm_config_verify_deps_before_run=false` prevented automatic install attempts
while generating/checking the already installed formatter's output. The generator
now rejects non-YAML diagnostics rather than writing corrupted output.

Root `just fmt`, `just lint`, `just test`, independent review, launcher wiring,
full CAD-model alternatives, presentation integration and LIVE acceptance remain
coordinator work. No operative policy was activated and this is not SW-14 or
full-demo completion.
