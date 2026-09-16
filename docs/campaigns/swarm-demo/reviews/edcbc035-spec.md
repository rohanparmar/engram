# Spec review: edcbc035

Reviewed the fixed diff `b9790dee4e9f0dc5cf809a759e1de6edcf853058...edcbc035c9dcc238631041e67a468b2b26b2da16`, SW-11, its referenced acceptance cases, the operator deltas, task report and retained development evidence. Read-only review; no tests or provider requests executed.

No concrete incorrect behavior or unrequested scope was established in this bounded accounting slice. The Codex driver follows the operator override; the USD 100 setting remains an inactive future API ceiling. Reservations are durably charged before use, retained after abnormal exit, mutually exclusive across processes and refunded only through explicit clean completion. The report correctly marks SW-11 IN_PROGRESS.

Material partial requirements:

- SW-11 requires “First implement get context/request assignment/request skill/read execution tools, no shell/direct state writes.” The retained forced-provider experiment exercises an installed CLI boundary and one context-tool dispatch, but this commit does not implement the production scoped tool dispatcher, assignment/skill/execution routes or the complete authorization boundary. The experiment's exposed skill metadata also prevents treating its current configuration as final isolation qualification.
- SW-11 requires “Handle async job pending, stale responses, cancellation, 429/timeout/denial and budget exhaustion without fallback.” The accounting primitive covers durable wall-clock reservations and typed exhaustion, but production subprocess deadlines, termination before refunds, bounded retries/calls and the remaining provider failure paths are explicitly pending. Accounting does not itself enforce the 1,800-second cumulative process boundary across real preflight, retries and rehearsals.
- Acceptance requires “Real model-driven first command and result logs exist” and “No SDK mock passes LIVE gate.” The retained matrix is explicitly `LOCAL_FORCED_TOOL_FIXTURE_NOT_LIVE`; it provides no actual model-availability, provider-usage, authenticated mission-command or physics-result evidence. The actual returned model, invocation/usage receipts and live failure-path evidence remain outstanding.

These are reported omissions of an initial slice, not evidence of a false completion claim. The source completion rule, “Implementation + applicable executed acceptance + review; never source presence alone,” remains unsatisfied for full SW-11. Independent Standards review and integration/root gates remain separate.
