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

## Frozen qualification and evidence

Clean `b6c1b55497cf08c4c66da39e13f18485114af18a` passes the actual native and
owned-Postgres test in 5.77 seconds. Its 10 original public Events are retained;
all 250 before/after source digests match that exact Git revision. The existing
native generation regression also passes on this source in 6.75 seconds. Both
owned database lifetimes and native processes finish cleanup.

The five consumer negatives/positive checks, strict Clippy and root `just fmt`
pass. The first broad lint reaches the migration checker but refuses a newly
advanced shared `origin/main`; it is not a source failure or a lint pass. An
independent clone pins its own `origin/main` to the actual source base
`1aa89bbe971beddf3cb9c30acad23472d120f06b`, with all four baseline environment
variables matching. That clean-source root `just lint` passes in 231.10 seconds.
Its exact baseline and result are retained in the receipt. Initial Cargo,
mise trust and pnpm setup refusals, and the append-once policy fixture correction,
remain in the packet. Formatting only reflows the existing Python frozen-frame
fixture; its 390-byte golden reply is unchanged.

Read-only recheck means no seal-byte rewrite or canonical history admission.
The existing private journal read synchronizes the retained file descriptor and
directory before returning, including exact seal retries after publication.
The post-rename directory-sync failure branch was reviewed, but no deterministic
OS fsync fault was injected. Actual partial and complete staging-file cases are
filesystem retry tests, not a process-crash qualification.

The receipt is
`tests/swarm/restart_full/evidence/canonical-native-seal/receipt.json`.
It retains public synthetic Events, original report references, source snapshots
and raw/stored hashes; database connection records, private runtime pointers,
gateway credentials and native capsules are excluded. Both independent fixed
source review axes closed with no remaining finding. Evidence review follows
this packet. Root `just test` remains the coordinator's pending combined gate;
it is not claimed by these focused checks. Replacement-host recheck, new-boot
authority, resumed dispatch, complete whole-stack restoration, LIVE and full-goal
acceptance remain open.
