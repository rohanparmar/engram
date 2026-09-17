# SW-18 bounded recovery of completed UNKNOWN executions

The runtime previously skipped every execution with an Outcome and reused one
verification key for every observation window. A completed command whose initial
public evidence was incomplete could therefore never reconcile its original
UNKNOWN. Source-v1 INTERFACES requires retained exact identities and UNKNOWN
recovery; fresh verification remains owned by the canonical transaction seam.

The runtime now retains the original execution and retries only a COMPLETED
report with an UNKNOWN Outcome. FAILED, STOPPED and UNKNOWN adapter terminals
still receive their first canonical verification but do not receive fresh success
retries. Already verified Outcomes are skipped. Verification keys commit a fixed
domain, original execution UUID and every ordered original observation UUID.
The same window therefore preserves its key across restart; a new window cannot
silently replace the original receipt.

Attempt count and earlier windows are reconstructed from admitted public execution
history, not a new authority journal. At most eight verification Outcomes are
attempted, with at most sixteen pages of 64 admitted history entries scanned;
incomplete or changing history fails closed. The first admitted terminal report
anchors a 30000-tick evidence horizon, so later report timestamps cannot reset it.
Retries wait successive frozen dwell intervals from that cut. The existing
60-second runtime terminal deadline remains. Native leases, evidence freshness,
source admission, verification predicates and cumulative LIVE budgets are not
extended. An exhausted horizon/count preserves UNKNOWN for operator recovery.

The coordinator's nonblocking dwell change is included: each normal delivery
iteration polls once and releases the owner mutex, instead of sleeping through
native dwell while blocking all mission HTTP reads. Scheduling never substitutes
elapsed wall time for observed simulation ticks or a canonical verifier result.

Evidence: the original skip predicate failed the completed-UNKNOWN regression;
three scheduling tests now pass, covering terminal failures, exact ordered keys,
retained-window refusal, count, dwell and first-terminal horizon. The actual
native authenticated Unix gateway, signed collector and isolated PostgreSQL test
first produced UNKNOWN from missing public evidence, recovered retained originals
across a real database admission failure and a cold collector process, then used
the new history-derived scheduler key for a Verified Outcome on that same
execution. Retrying the original missing-evidence key still returned its original
UNKNOWN. This is native G1 recovery evidence, not full construction/service/LIVE
acceptance or a whole runtime process restart proof.

Validation: actual native canonical recovery passed in 24.89 seconds. A final
negative-only guard then rejected a prior unsuccessful terminal followed by
COMPLETED even before its first Outcome; all three scheduling tests and focused
strict Clippy passed afterward. This final guard does not change the positive
native route. Exact source hashes and the validation order are in the receipt.

Exact failed/successful command logs and hashes are retained in
`tests/swarm/odometry/evidence/runtime-recovery`. No dependencies, generated
contracts, operative policy or private LIVE configuration changed. Root gates
and independent canonical review remain integration responsibilities.
