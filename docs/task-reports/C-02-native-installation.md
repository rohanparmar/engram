# C-02 trusted native installation prerequisite

Status: implemented and locally tested bounded receiving prerequisite, **not
C-02/E-03 acceptance**. Base `b55d279b3212474cec33d3562fb404fd1208332d`, branch
`task/C-02-native-installation`. Original campaign sources and canonical statuses
remain unchanged; this continues the reviewed `5a6ad1c` foundations.

Source: original C-02 and E-03 in the immutable recovered `DEMO_TASKS.jsonl`,
INTERFACES sections 1/2/8, the C-01 approval/mapping and existing C-02 canonical
M0-004/M0-005, M1-001/M1-002 contract boundaries. ArtifactVersion semantics,
`homewalk_ingest.proto`, accepted EMP-RFC 0003 and current retained source
admission take precedence over a convenient native body representation.

## Requirement delta

- C-02.I1/I2: implemented separate closed trusted installation descriptor and
  scoped exact artifact/native-auth inputs, without altering Event/protobuf/API
  precedence or reconstructing signed Events. Full source provenance belongs
  to the actual retained owner, not public constructor success.
- C-02.I3/A1/A2: local Rust constructor and independent Python machine-schema
  fixtures tested. Original native artifact bodies remain opaque. Actual
  Homewalk/Swift compatibility and native executable qualification are not run.
- C-02.A3: no HTTP install, Event rewrite, new transport or generated binding.
  Existing protocol bytes and recovered baseline hashes remain preserved.
- E-03.I1/I3: private binding compiles against actual RetainedReviews, but its
  current-source/actor/mode and post-I/O rebind path is not runtime tested here.
  Root owns the real transaction caller, current-consent epoch and effects.
- Blocked authentic inputs: actual retained verifier and export-policy body
  semantics/build provenance, current installed actor/key/scope mapping and
  actual successful native execution evidence. Synthetic bytes do not supply
  these or satisfy source qualification, consent, deployment or acceptance.

## Contract and lifecycle

`specs/homewalk-demo/v1/native-installation.md` and the new config machine schema
define `engram.homewalk-native-installation/v1`, registered with exact file hashes
in the existing C-02 contract manifest. This is an Engram descriptor, not an
invented JSON producer executable/export-policy body. Homewalk must consume this
exact contract/file revision at pinned native source
`fceb11b0879f276d4a7094dfaada74a9c7df1810`; no changed native marker wire schema
or cross-repository runtime is claimed.

Trusted startup is absent by default. Constructor inputs are exact retained
descriptor/verifier/export bytes plus an out-of-band secret and explicit trusted
per-artifact receiver cap. All inputs are charged before hashing/copying; caps
are 16 KiB descriptor and 1..64 MiB each native artifact. Immutable owned copies,
complete triple matching, exact native/Engram mapping, actor allow-list and
half-open owner time are retained. HMAC and signed-export/native-NOT_CONFIGURED
are closed distinct modes; no public grant Boolean or key URL exists.

The crate-private bind consumes RetainedReviews and derives the actual assertion
Event itself. Its result owns that decoded assertion and borrows only the
immutable installation. Root must re-resolve source admission and bind after I/O,
then recheck owner time/current consent/controller and serialized durable effects.
Replacement requires a quiesced old owner and resolved transaction outcomes;
process death alone does not prove a submitted commit failed. No hot reload,
multi-process revocation epoch, production activation or native body execution.

## Observed development checks and retained evidence

Exact command/raw output/status/time/hash pairs are retained under
`/tmp/engram-native-installation-evidence.AQUs22`; the coordinating root receives
a verified portable archive and fixed revision after commit. Prior evidence is
never overwritten. The initial public tracer failed on the missing module (02),
then passed (03). Expanded runtime cases exposed a real serde unsigned-mode
unknown-field acceptance (06); the empty struct variant closes that gap (08).
An earlier duplicate test helper caused only a compile failure (05), not a
behavioral RED. The separate bootstrap formatting failure is explicitly described
in `mutations.md`; its raw terminal stream was not archived by the logger.

Five public Rust tests pass at development11: 140 independently rehashed shape,
scope, artifact, version, auth and time cases; exact native opaque body retention;
16 KiB descriptor and actual 64 MiB per-artifact inclusive boundaries with +1
rejection before a deliberately stale hash; secret limits/redaction; immutable
copies; and nanosecond half-open owner time. Four independently removed production
guards produce the intended runtime REDs (13–16), then restore exact source SHA
`bb19d54b034fccfed19717d086ebbb59b003dc83360506dfaffa5d15dec1ef0e`.

Supplemental Python07 passes three tests including JSON Schema. Pinned Python20
passes two with one explicit optional-jsonschema skip. Ruff12, just fmt18, manifest
refresh21 (129 files), compile-fail22 and strict docs23 pass. Initial Clippy17
also identifies six author pass-by-value/doc markup issues, fixed without
suppression. Clippy19 still fails on 21 inherited private reader errors plus six
installation/private-binding unused-code groups. No fake caller, public bind or
dead-code allowance hides this incomplete owner composition. It is not a passing
lint gate. A final clean checkpoint run and independent review remain root-owned.

Final development reruns24–28 pass the same five public tests, formatting,
strict docs, two compile-fail checks (installation fabrication and secret
serialization), and exact 129-file manifest regeneration. Installation inputs
remain borrowed at construction and owned thereafter; typed protobuf native auth
discriminants replace numeric literals. The later fixed clean evidence is
recorded separately by immutable commit, not retroactively attributed here.

Full `just test`, explicit PostgreSQL persistence, current installation actor/
scope rebind, current-consent journal and real native execution are **not run in
this isolated lane**; root owns combined clean full/persistence gates. These local
checks do not change canonical task status or certify Homewalk acceptance.
