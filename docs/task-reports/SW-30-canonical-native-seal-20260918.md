# SW-30: private canonical/native seal component

This bounded source slice consumes the draft47 authenticated Freeze reply,
reconciles every original accepted report through the existing driver, and binds
one exact canonical mission watermark to the frozen native cut. It grants no
new command, lease, verified Outcome, restoration or boot authority. Its recheck
supports the original frozen host only; replacement-host activation and complete
whole-stack recovery remain open.

## Contracts and implementation

SW-30 and INTERFACES sections7–8 require a mutually consistent durable cut and
refuse rollback behind admitted effects. The trusted operator is checked before
freeze. Original boot/config/run/epoch/dt, checkpoint UUID, generation, same-tick
status, frozen dispatch, sorted unique execution references, unique global report
cursors and the exact final cursor must agree. Report reconciliation uses the
existing signed original-Event journal; no Observe/Grant/Execute path is called.
The canonical owner matches the complete latest report set and admitted history.

A dedicated mode0700 directory uses existing bounded, owned, no-symlink private
file checks. Complete mode0600 staging bytes are synced before atomic
no-overwrite publication; the directory is synced afterward. Exact retries
recheck retained bytes. Partial staging refuses, and complete staging can finish
publication. Recheck does not create files or admit history. Canonical changes
during file persistence refuse the operation while retaining the historical file.

## Observed development validation

- Independent Python wire: initial consumer RED, then positive GREEN. Duplicate
  global-cursor RED and contradictory dispatch-not-frozen RED each reproduced;
  explicit validation now passes five consumer cases, with the owned-DB case
  separately ignored in that invocation.
- Actual MuJoCo/owned-DB public driver test: missing-seal implementation RED after
  real dispatch; first freeze/reconcile/seal/retry/recheck GREEN5.61s.
- Expanded actual test passes corruption, role, absent-file read-only behavior,
  partial staging refusal, complete staging retry, later canonical history and
  changed-source owner reopening refusal. Initial wrong source-policy rotation
  expectation was refused by append-once policy; that fixture failure remains.
- Missing Cargo PATH and cached-mise setup failures remain retained. Strict
  Clippy initially requested clone_into; corrected strict Clippy passes5.47s.

Frozen clean qualification, archive verification, both independent review axes,
and root fmt/lint/test results will be appended after they finish. Existing
whole-stack/new-boot/LIVE/full-goal acceptance is not claimed by this component.
