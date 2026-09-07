# Separate HUMAN assertion admission

Status: proposed/unreleased, local-development-only E-02 prerequisite. This does
not complete E-02, E-05 or C-02 cross-repository acceptance.

The explicit receiving interface is
`engram.homewalk-human-teaching-admission/v1`,
`POST /v1/homewalk/human-teaching-assertions`, with the exact
`X-Engram-Homewalk-Contract` value and existing `X-Engram-Review-Capability` header.
The [OpenAPI contract](../../../../api/homewalk-human-teaching-v1.openapi.yaml)
reuses the existing exact Event body, private failure and bounded HTTP conventions.
JSON is a response receipt, never a substitute for signed input bytes.

Homewalk must consume the separately named [HUMAN assertion contract](human-teaching.md):
descriptor 14 SHA-256
`de2d6a22152b9f6f996cd31fcaa0e3647ad9b116cf3a7a13473126c5bd4283cd`,
event type `engram.homewalk.human.teaching.asserted`, payload type
`type.googleapis.com/engram.v1.HomewalkHumanTeachingAssertion`, schema version
`homewalk-human-teaching-assertion-v1`. The enclosing Event must be newly signed
by the actual HUMAN source. Explicit zero confidence remains present; signed-zero
wire bits are retained. No receiver supplies defaults or copies MODEL confidence.

Rust composition is explicit:
`HumanTeachingAdmissionStore::open_local_candidate(database_url, context, policy)`
and `http::homewalk::human_teaching_router(Arc<Mutex<...>>)`. The separate receiver
exposes `append_human_teaching_assertion(secret, exact_event_wire)` with REVIEW
fixed internally. It delegates to the existing transaction-local Event append
owner, not another Event store. Existing router/native-router constructors retain
their eight routes; the new route is absent until separately mounted. No new
environment variable or automatic startup activation is added by this slice.

The trusted context and exact source policy are explicitly supplied local
configuration. An installed source policy is append-once: constructing this
receiver cannot add a source, key or Event permission. If that policy excludes
the assertion Event, admission is denied; trying to open with a changed policy
is an invalid configuration. This is a source-contract gap to resolve through
the future policy owner, not permission to rewrite policy or reset a site.

Current REVIEW grant, HUMAN Actor role, exact source/key permission and envelope
tenant/site/actor/privacy are checked. Neither IMPORT nor native capture
credentials substitute for review. The signed teaching Scope also matches trusted
tenant/site/purpose/privacy. Neither that Scope nor the Event borrows a robot
identity. Other typed Scope dimensions are retained assertions, not new access
permissions. Actual candidate/evidence/identity correlation remains later owner
work; admission does not dereference protected originals.

HTTP authenticates before body polling, refuses query credentials, duplicate or
incorrect headers, JSON/compression, over-limit bodies and deadline overruns. The
shared READ COMMITTED append transaction rechecks current authorization after
blocking writes before commit. Exact retries retain original wire/receipts and
still require current authorization. Changed content under a retained Event ID
returns Conflict/HTTP 409 on this new profile; old route behavior is unchanged.

Permitted durable effects are only the canonical Event, admission/outbox records
and existing source-admission binding. No Claims, Claim Edges, identities, Beliefs,
qualification receipts, import completion, consent enrollment or action Authority
are created. `LOCAL_UNQUALIFIED` and MODEL PROPOSED/UNKNOWN remain unchanged.

The [task report](../../../../docs/task-reports/E-02-human-assertion-admission.md)
records exact implementation/test identity and limits. Homewalk must pin the final
independently reviewed integrated revision there/in the delivery lock, not infer
adoption from local fixtures. Homewalk/Swift/device/empirical/legal/release
acceptance is NOT_RUN in this lane.
