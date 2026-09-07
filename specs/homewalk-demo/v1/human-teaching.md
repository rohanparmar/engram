# Separate HUMAN teaching assertion

Status: proposed/unreleased Engram-owned C-02 prerequisite for E-05. Registration
is not admission, human authentication, empirical qualification or acceptance.

Homewalk must consume `engram.homewalk-human-teaching-assertion/v1`, message
`engram.v1.HomewalkHumanTeachingAssertion`, from descriptor 14:
`proto/compatibility/draft-baselines/0014-homewalk-human-teaching.binpb`, SHA-256
`de2d6a22152b9f6f996cd31fcaa0e3647ad9b116cf3a7a13473126c5bd4283cd`.
The source tree SHA-256 is
`c9cde7df0bbe1c7d408eb3208313f5013025090fa46bcf4d4aee65d5ad14e64c`.
The pinned proposal is [the HUMAN assertion RFC](../../../docs/rfcs/proposed-human-teaching-assertion.md).
This additive lock does not replace any original Event, teaching-v1, five-entry,
nine-entry or model-binding descriptor/registry receipt.

| Tag | Field | Required semantics |
| --- | --- | --- |
| 1 | `contract_version` | Exact version above |
| 2 | `teaching` | Unchanged closed `HomewalkPredicateTeaching` v1 |
| 3 | `initial_confidence` | Present `optional double`, finite in `[0,1]` |

Zero is present and valid. Negative zero remains bit-preserved under the existing
canonical float rules. Absence, NaN, either infinity and out-of-range values fail
closed; no policy/default value or MODEL probability may supply the HUMAN prior.
The number is an attributed prior, not a calibration result or posterior Belief.

The HUMAN signs a **new complete enclosing Event** carrying this payload. Never
append confidence to, reconstruct, re-sign on behalf of the HUMAN, or normalize
an existing signed teaching Event. Re-encoding nested teaching is only internal
shape validation after whole-payload canonical equality; no signed Event enters
these decoders or is returned as rewritten wire.

Rust and Python expose `decode_human_teaching_assertion`. Rust additionally
exposes `human_teaching_schema_registrations()`, exactly one separate entry:
event type `engram.homewalk.human.teaching.asserted`, payload type URL
`type.googleapis.com/engram.v1.HomewalkHumanTeachingAssertion`, schema version
`homewalk-human-teaching-assertion-v1`. Its validator manifest records the HUMAN
owner requirement but does not enforce source identity or enroll that role.

All original nested teaching semantics apply: exact candidate/evidence binding,
Scope, validity, subject, explicit `owned_by` or `normal_location` typed value and
append-only correction reference. Identity review is not teaching; `observed_at`
cannot replace normal location. The new root shares one pre-allocation scanner
budget with every nested message: 1 MiB total, 4096 field occurrences, eight
message levels, 256 bytes per string/bytes field. Rust caller budgets may only
reduce these limits. Unknown, duplicate, malformed and noncanonical payloads
fail closed. Old teaching v1 and this wrapper reject each other's payloads.

Actual HUMAN signature/admission, current consent/capability/scope, canonical
identity mapping, exact retained native candidate correlation, Claim/Edge writes,
source-bound validators/profile and projection remain separate owner work.
`LOCAL_UNQUALIFIED`, MODEL `PROPOSED`/`UNKNOWN`, and generic-v0 starter semantics
are untouched. Synthetic fixtures demonstrate Rust/Python shape compatibility
only; Homewalk/Swift, device, measured qualification and release are NOT RUN.
