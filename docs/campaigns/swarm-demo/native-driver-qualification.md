# Trusted native delivery checkpoint

The production `NativeMissionDriver` discovers original unresolved executions
from the canonical mission owner. It authenticates and observes the actual
native world, reconciles each original execution before dispatch, and asks the
current owner to release the exact stored command only when native state says
that execution was never accepted. Operator grant and driver execution retain
the original command, scope, robot and execution ID. Report admission remains
the owner's responsibility; this driver cannot declare verified success.

The private delivery journal retains exact signed report Event bytes before
canonical admission. Its owned mode-0700 directory has one exclusive writer;
files must be owned, regular, mode-0600 and single-linked. Nonblocking,
no-follow descriptors are retained through validation and synchronization.
The journal is bounded to 4,096 files and 64 MiB, with each Event at most 1 MiB.
Its binding includes exact scope, native boot/configuration/time base and source
identity/key. Changed bindings and unsafe or exhausted journals fail closed.

Qualification uses the actual HTTP adapter, an owned PostgreSQL database and
the authored MuJoCo process, with explicitly synthetic source/Cedar policy and
source signing keys. After actual native acceptance, an intentional database
permission refusal rolls back canonical report admission. Reopening delivery
then reconciles the original native execution and admits the byte-identical
original signed Event; it dispatches no replacement command. A subsequent
actual native checkpoint write failure produces retained reports and the
existing canonical EmergencyStop refusal.

The final installed runner passed all four cases in 14.809 seconds, including
the full owned process lifecycle; the Rust cases took 4.61 seconds. The three
private-file cases cover exclusive ownership and reopen, changed time-base
binding, nonprivate directory/files, symlinks, hard links and a real FIFO with
no writer. Inspector all-target Clippy passed in 6.356 seconds, scoped Rust
format checking in 0.109 seconds, and scoped Python lint in 0.154 seconds.
The final runner uses `--include-ignored` so its native and private-file cases
run together. The original owner-navigation mode remains unchanged.

The [778-entry packet](evidence/native-driver-20260917.tar.gz) has SHA256
`e650809ba16a5e1cc4b6c04c36da7fcdbf1b824295c4e7c7a69364d03d9b54aa`.
It retains command/output receipts, repeated composition/recovery runs, ten
final source copies and exact native/report artifacts. All entries were
reopened and checked, and all eight private runtime credentials were checked
absent as raw, hexadecimal and base64 bytes. Native credential files, private
journals and private CAS are excluded.

The original missing-module red and following compilation error are retained.
The two newly created driver sources were first copied into run evidence at
run03; the preceding compile-error attempt has Git-state and compiler evidence
but lacks those complete source copies. The packet does not claim otherwise.
Later lint failures and their corrections are also retained.

Reopening a delivery object is not a fresh OS process or full backend restart.
This checkpoint has no production launcher, public-observation collector,
canonical verifier orchestration, model call or browser composition. Independent
Standards/Spec review and combined root qualification remain pending. No
operative policy is activated, no LIVE time is consumed and G1 remains open.
