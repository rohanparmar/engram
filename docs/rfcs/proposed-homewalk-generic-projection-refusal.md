# E-05: refuse unqualified Homewalk generic projection

- Status: bounded, unreleased refusal prerequisite; not qualified projection.
- Base: `a82b3f6c2a48bddc85d7acdeaeb883d21e464c7b`.
- Approval: maintainer's campaign approval (`docs/campaigns/persistent-memory/APPROVALS.md`),
  with explicit review of the additive 0037 privilege and historical-compatibility design.
- Supersedes: none. Starter validator identities, outputs and replay hashes are unchanged.

## Requirement and scope

E-05 (`docs/campaigns/persistent-memory/sources/DEMO_TASKS.jsonl`) requires actual
source-bound observation/teaching validation and keeps model-only proposals out
of accepted Beliefs. Its dependencies E-04/C-03 are not accepted by this change.
The assigned prerequisite closes a downgrade: four valid generic starter
Supports do not establish Homewalk review, geometry, identity, independent roots,
or current consent. The original trust chain (`docs/campaigns/persistent-memory/sources/IMPLEMENTATION_SPEC.md`)
also says an attributed HUMAN Event does not bypass type, evidence, scope or
conflict handling. This is a refusal rule, never a qualification permit.

## Origin and whole-key refusal

The PostgreSQL adapter checks immutable canonical Claim/Edge/Event lineage,
actual Event admission and the exact admitted local source policy. Reserved
`engram.homewalk.` sources and exact retained Homewalk admission bindings require
source qualification. A generic EvidenceObject from an historically enrolled
capture producer or a Homewalk-enabled source registration is ambiguous, not
proof of Homewalk admission. Capture-grant expiry/revocation cannot erase that
historical provenance; grants are not current consent or physical Authority.
The admission clock is the immutable Event projection-outbox enqueue timestamp,
not the source-supplied Event timestamp.

The complete requested key is refused, rather than silently removing Claims.
Traversal follows correction/replacement/dependency lineage, incoming Supports
and Contradicts, symmetric proposition links and actual evidence targets. Each
used Edge's source Event is checked too. Existing 256-Claim/1024-Edge ceilings
bound traversal; visited identities terminate cycles. These are refusal-work
ceilings, not performance or throughput acceptance. No Claim or Belief status,
generic validator verdict, artifact identity or replay encoding is changed.

## Visibility and privilege split

The application-facing source check is SECURITY INVOKER. A missing or hidden
row cannot establish legacy origin. Accepted canonical Claims and Edges have
exact single-purpose constraints and compatible parents (0011/0013). Before
using those constraints to enumerate complete ancestry, invoker paths check
forced/active RLS, SELECT ACLs, actual role attributes and the applicable policy
catalog. Only the existing restrictive context guard plus the existing
permissive role operation policy are accepted. An additional permissive policy
is unknown too; unknown/changed visibility means uniform source-unavailable,
not proof that a hidden source is Homewalk. Deparsed catalog expressions use a
fixed search path; the runtime matrix includes fresh apply and dump/restore.

Mutable `beliefs_current` is not an immutable-source completeness dependency.
Historical world reads remain independent of its visibility; current reads
still require the exact visible current pointer. The legacy-history guard
requires its one actual visible parent explicitly and refuses a hidden parent.

Generic projection checks before returning Unchanged. Read-only rebuild and
world reads check visibility before enumerating heads and source ancestry before
replaying stored input. They retain their established scoped `engram_app` role,
even though the transactions are read-only. No qualified report may arise from
an incomplete source view. This does not add a current-consent authorization
service, a policy hot-reload fence, or live concurrent administrative-policy
activation acceptance.

Application SQL cannot bypass the owner through a legacy-format Belief. Deferred
trigger-only SECURITY DEFINER enforcement covers current/history headers and
their Claim/Edge/unresolved/replay memberships. Its owner-only SELECT policies
cover tenant/site-bounded immutable provenance, not mutable Beliefs. The
privileged entry points are uncallable by PUBLIC/app/readonly and collapse
source classifications to one value-free unavailable error. No new role,
application SELECT policy, receiver membership or transaction permit is added.

## Historical compatibility and its limits

Accepted migrations 0001–0036 remain byte-identical. An actual immutable
pre-0011 contract-v0 Claim may retain historical source compatibility; absence
of its old admission receipt is never called qualification. New v0 Claims and
v1-to-v0 conversion remain forbidden. Historical compatibility cannot hide
modern Homewalk Claims on the same target key. The private header check handles
wildcard scope coverage explicitly. An invoker v0 anchor whose purpose is not
exactly the current purpose is refused because other-purpose ancestry is not
enumerable. Legacy Edges without canonical Edge identities remain unavailable
to this new source traversal; this is not blanket validation of old graphs.

New v0 history additionally runs an independent deferred SECURITY INVOKER guard.
It requires an actual visible, same-scope v0 current parent and checks the
parent's real key, not a key invented in JSON. Both known Inspector snapshot
arrays must match the normalized retained lineage exactly, with a combined
256-entry ceiling; missing, malformed, duplicate or substituted IDs fail closed.
An empty real UNKNOWN snapshot remains possible. This does not redefine every
legacy JSON field as a qualified schema or source authority.

New wildcard/multi-purpose v0 history writes are a compatibility tightening:
both history and parent must have the exact current purpose. Existing historical
rows are not rewritten. The actual Inspector process-level single-purpose writer
and exact retry remain supported and are tested through `/v1/ownership:project`.

## Deferred work

Qualified Homewalk source validators and projection remain NotImplemented.
Source qualification must eventually be connected by its own owned path with
current identity/privacy/consent checks, not by removing this refusal or
reinterpreting generic Supports. E-03 COMPLETE, E-04 acceptance, Homewalk device
and cross-repository acceptance, policy release and real deployment are not
claimed. See the task report (`docs/task-reports/E-05-homewalk-projection-guard.md`)
for observed evidence and remaining gates.
