# SW-30 native resting transition

This user-assigned bounded slice implements the native half of the shared
resting-restore contract. INTERFACES section 8 requires a mutually consistent cut,
new boot/fences and preservation of accepted effects. Complete carrying/service
recovery and canonical mission activation remain open.

The authenticated private operator PREPARE rechecks the exact original cut,
configuration, clock, report set, scope, replacement boot, generation and unchanged
native authority epoch. It refuses unresolved effects, active motion, held or
carrier-supported cargo, charging, battery service and module service. It retains
the binding in the existing SQLite journal while the World stays frozen.
The prepared database must remain exact through ACTIVATE. An atomic writer
reservation protects both the read-only connection handover and activation;
SQLite EXTRA/fullfsync durability precedes publishing the new generation.
ACTIVATE requires the exact authenticated operator's canonical COMMIT identity.
The native host trusts this existing operator; a digest is not a signature.
Canonical seal/profile/policy hashes are bounded and retained here; independent
canonical admission is the mission owner's responsibility.

Activation preserves original configuration bytes, authority epoch, reports and
physical state. It updates only active boot metadata and coordinator generation,
revokes unaccepted old grants, and permits fresh fenced commands. Exact retries
retain their transition/commit identity. A third process can reopen a new seal
containing both original-boot and new-boot reports unchanged. A further native
crash during a pending transition refuses the old cut; there is no automatic
successor adoption or dead-boot reuse. This is not database backup restoration.

The actual authenticated socket/process seam reproduced ROLE_METHOD_DENIED
before implementation. Separate real failures showed that deleting the sealed
native artifact and changing the prepared database could wrongly permit progress;
both now refuse. Seven development tests passed in 65.813 seconds, including real
kill/reopen, frozen PREPARE, fresh-generation native completion, exact historical
reports, third-process reseal/reopen, wrong role/boot/scope/cut/time/reports/fences,
changed retry/COMMIT, pending-transition crash, held pickup, active motion and
active battery service. The operator COMMIT in these native tests is explicitly
synthetic. No canonical restore, LIVE policy, model behavior or full-goal
acceptance is inferred. The driver connection in the service refusal fixture is
opened after initialization so its existing idle deadline is not consumed by
scene setup; no production timeout was changed.

The new journal table participates in whole-database size bounds and snapshots;
the restore module participates in native implementation identity. Older source
capsules are not silently adapted. Focused Ruff checks/format pass. At this initial
source freeze, clean repetition, independent two-axis review, evidence packaging
and combined root gates remained pending.

## Database schema is part of the retained cut

A further actual negative case added a SQLite trigger after PREPARE, without
changing any existing row. At `9b0830f6`, ACTIVATE succeeded and the trigger rewrote
historical report storage during the configuration update. The earlier rows-only
snapshot and review did not cover this schema change; `9b` is not the final native
activation qualification.

The bounded snapshot now includes sqlite_schema type, name, owning table and SQL
text. Root pages are physical storage locations and are not execution semantics.
The same metadata participates in startup size preflight, standalone cuts and
the exact prepared-database comparison. The injected trigger now causes refusal
before activation, while the actual fresh effect and third-process mixed-boot
reseal still pass. The two-case development check passes in 12.497 seconds. Old
source capsules are not upgraded, and the immutable `9b` regression run is retained
separately. At this schema-fix source freeze, clean final-source qualification and
combined gates remained pending.

## Clean source qualification

The immutable `9b0830f6` suite passed 18 actual process cases in 212.156 seconds
(441.078877 seconds including process startup). Its later trigger-injection RED
remains a real blocker to the rows-only database defense; this earlier passing
suite is retained as superseded evidence, not final activation qualification.

On clean `9484ae3b`, all 19 actual cases pass in 206.903 seconds (312.851198 seconds
including process startup): eight resting-restore cases, nine standalone-freeze
regressions, and the original terminal-cut and bounded-database checks. They cover
the new trigger refusal, fresh-generation native completion and mixed-boot
resealing, active motion, held cargo, active service, exact retries, corruption,
storage failure and oversized journals. Native activation still uses the explicitly
synthetic trusted-operator COMMIT in this fixture; it does not prove canonical
mission activation.

Each run has 1,267 tracked source hashes that are equal before and after, match
its exact Git revision, and include native source, wire bindings, world assets,
tests and canonical contracts. Both test worktrees stayed clean. Private APFS
environment clones used Python 3.12.13 and MuJoCo 3.13.0 without shared environment
changes. The first run's cold CAD/VTK library load was sampled before its first
case; wrapper durations include startup and are separate from unittest durations.
The final clone completed during initial Python startup, before its first case,
and was unchanged throughout the tests.

The receipt at `tests/swarm/restart_full/evidence/native-resting-final/receipt.json`
retains 45 lossless, fully scanned raw/gzip pairs. These include both clean runs,
their exact runners and source inventories, and all 16 original development/setup
gate log/metadata pairs. Missing-import and idle-driver setup failures, the actual
role/cut/database/schema negatives, and dirty development source metadata remain
unchanged. No runtime database, credentials, private configuration, native arrays
or private cut bytes are published.

Clean `9484ae3b` root lint passes in 77.528234667 seconds; root fmt of the exact
production delta passes in 5.978741042 seconds with its precommit provenance
retained. Earlier `9b` lint and development fmt remain separate. Both native source
review axes are closed. Final combined root testing, canonical/native activation
composition, held/service adoption, LIVE and full-demo acceptance remain open.
