# SW-30 native resting transition

This user-assigned bounded slice implements the native half of the shared
resting-restore contract. INTERFACES section8 requires a mutually consistent cut,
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
capsules are not silently adapted. Focused Ruff checks/format pass. Clean frozen
source repetition, independent two-axis review, evidence packaging and combined
root gates are pending.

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
separately. Clean final-source qualification and combined gates remain pending.
