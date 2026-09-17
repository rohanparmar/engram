Canonical single-arm execution continuation — 2026-09-17

This is the coordinator-assigned SW-09/SW-10/SW-15 continuation from
54dc057c on task/SW-09-canonical-resume. The exact source is source-v1/TASKS.jsonl,
INTERFACES sections 6–9 and SIMULATION_AND_SERVICE sections 2–3 and 6,
plus FR-AUT-003 and the frozen descriptor 36 manipulation contract.
It is an unfinished qualification, not a full-demo acceptance or LIVE approval.

The actual native bridge omitted the requested private Rust-client credential
handoff. A subprocess regression reproduced the missing file after healthy
native startup; the bridge now writes it only on explicit request, with exclusive
creation and mode 0600, before exposing readiness. Credentials stay out of public
evidence and stdout. No production credential or policy activation changes.

The next actual owned-PostgreSQL attempt reached request_skill and failed
AdmissionDenied: the v3 profile requested 60 s but the legacy decision evaluator
clipped expiry to 10 s, making command duration and expiry inconsistent. There is
now an explicitly selected manipulation evaluator with a 60 s ceiling, its own
receipt hash domain and policy_logic_version. The owner selects it only for the
validated execution-profile.v3. The old evaluator, 10 s cap, receipt domain,
v1/v2 descriptors and manifests are preserved. The manipulation validator
requires the new exact logic version; its draft validator manifest records it.
No duration argument automatically selects or upgrades authority.

Observed narrow checks: subprocess bridge 1 PASS, decision 4 PASS, public profile
admission 1 PASS (including v1/v2 rejection and overlong v3 refusal). Rust formatting,
changed Python Ruff checks and targeted Clippy pass after two test-style fixes.
Root just fmt/lint/test, global manifest/ledger updates and fixed-point Standards
and Spec reviews remain coordinator-owned and are not claimed here.

The actual production gateway, driver and collector reached native pickup,
ADAPTER_PHASE_COMPLETED and canonical signed observation admission. The run
reconciles an intentionally lost acknowledgement under its original execution
ID and reopens the delivery journal. Actual gateway grants reject wrong binding,
boot, assignment fence and policy epoch. Missing evidence produces UNKNOWN and
retains unresolved custody. The bounded positive run fails correctly: held mast
angular motion repeatedly exceeds the unchanged 0.02 rad/s qualification bound,
so no complete 1000-tick stable interval is observed. A fixed polling count was
replaced with bounded repeated verification; this still does not promote success.
The physics lane is investigating grasp-connector compliance.

Additional stale-session and wrong-execution checks are present in the extended
canonical scenario; they require the final rerun with a stable physical profile
before being reported passed. Full canonical pickup/place, terminal Held/Placed
custody, resource release and replay equality remain unqualified at this point.
One earlier initialization closed at the production 3 s timeout; the next identical
setup initialized. That failure is retained; no timeout was relaxed.

All runs use an explicitly commissioned synthetic single-mast workcell and an
owned disposable PostgreSQL container. They do not qualify the full stock layout,
all parts, cooperative cargo, physical hardware, browser, model supervision or
LIVE provider behavior. No provider call was made and the LIVE budget is intact.

Development evidence is retained in evidence/canonical-manipulation-resume-20260917.tar.gz
and its adjacent SHA-256 manifest. Source checkpoint: 72afe192. Earlier working-tree
attempts are explicitly labeled; the archive does not claim they ran the final
source verbatim. Private socket credentials and hidden native checkpoints are excluded.
