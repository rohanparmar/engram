# E-03: reviewed runtime integration

Status: partial integration; no canonical task acceptance. The clean full gate
at `3efe969` covers the earlier native receiving baseline, not this work.

## Admission and first mapping checkpoint

Join the separately signed HUMAN admission (`9070f57`, integration `1d5287e`)
and first native mapping effects (`98fda0f`) without changing their original
contracts or default-disabled behavior. Regenerate the union consumer manifest
to 228 file identities and register all eight new mapping PostgreSQL cases in
addition to the ten HUMAN cases. The full database schedule now has 180 cases.

Development evidence is retained under
`/tmp/engram-reviewed-runtime-evidence.8lzSFD`: the unchanged combined Python
suite first failed only on manifest drift (92/93); after mechanical generation,
all 93 tests pass. The actual integrated
`native_mapping::native_mapping_confirm_new_writes_real_source_bound_identity_effect`
case passes with real PostgreSQL and canonical effects. Formatting passes.
The exact numbered logs retain argv, revision, dirty diff, result and SHA-256;
these development checks are not a clean fixed implementation gate.

The signed mapping author archive is retained at
`docs/campaigns/persistent-memory/evidence/native-reviewed-mapping-98fda0f-development.tar.gz`:
234068 bytes, SHA-256
`fc629eae234f471f67aa42ba369267d94f5fb0b00c055bec4a6901e11a042efc`.
It preserves all 55 author attempts, including failures. The HUMAN archive and
individual reports remain unchanged.

## Remaining work and acceptance limits

Explicit startup and the source-projection refusal guard are separate incoming
checkpoints. SAME/second-view mapping requires real canonical affected Claims;
the existing nonempty-Claim merge requirement will not be weakened. Reviewed
source-bound Claims, qualified validation/projection, completed import stages
and freshness-aware compilation remain incomplete. REVIEW_PENDING is not
COMPLETE. Homewalk, Swift, native/device/model and cross-repository acceptance
are not run or claimed here.

Independent Standards/Spec review, complete formatting/lint/test and explicit
persistence must run on the final clean fixed integration revision. Actual main
ancestry must be merged before that gate; cherry-picked documentation with
equivalent bytes does not satisfy the immutable migration-history guard.
Original source files, reviewed baseline hashes and canonical task statuses
remain unchanged.
