# Scoped mission context and recovery contract

Draft 30 adds public read projections for SW-11's mission tools. Context pages
carry the accepted goal/design/scene/profile hashes, current task and robot
revisions, frozen public skill choices and reservation availability. They expose
no execution profile, policy, authority, controller target or private world state.
Worker pages cover only tasks currently assigned to the authenticated binding;
the supervisor receives a bounded mission view. Identity and generation are
server session properties, never query fields.

Results support recovery by the original request key or execution ID. An
authorized original worker may retrieve its retained receipt and intent after
assignment release; a new context must not rewrite the old request revisions.
Admitted history uses the mission Event cursor. Delivery disposition is read
fresh in the same transaction and does not advance that cursor. An acknowledged
command remains distinct from an observed, verified effect, and UNKNOWN remains
UNKNOWN. A missing original-key result is not evidence of no physical effect.

The additive canonical messages generate all four language bindings and closed
HTTP schemas for GET context/results. Bounded queries, exact selector oneofs,
large decimal cursors and omission of server identity are covered by contract
tests. This commit defines the boundary; owner authorization, actual HTTP reads,
model tools, launcher and G1 qualification remain separate work.

The first new wire test failed because MissionResult was absent, then passed
after generation. The first generator attempt identified the required direct
common.proto import, which was added. The full protocol gate passes (11.416 s),
and the installed four-language contract suite passes (14.068 s): 31 wire
vectors, with all 25 historical vectors byte-exact. The source descriptor SHA-256
is `706d6dbb274ba0ddb3e70d4f7ee4dd66510896a3792667d1dff1784214bfda47`.
Commands, failed attempts, source states and exact outputs are retained in
[the archive](evidence/draft30-context-20260917.tar.gz) and
[manifest](evidence/draft30-context-20260917.manifest.json).

This unreleased draft changes no policy or dispatch authority. Combined root
gates and independent review remain pending on the integrated implementation.
