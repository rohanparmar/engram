# Current authenticated gateway status

Draft 31 adds private GatewayReply.status: the current native time,
configuration hash and conservative dispatch fault. A production owner must not
construct a clear safety state from a successful Observe alone, because public
observation remains available while dispatch durability is faulted.

The native owner publishes this status at operation completion on its single
world thread, immediately before the reply monotonic clock. The fault includes
dispatch failure, owner failure and stopping. Hello, pre-initialization and
unrestored state omit status; absence never means safe. The client must verify
the authenticated boot, run/epoch, configuration and current cut before building
a GatewaySession. Model inputs and public HTTP schemas cannot supply this fact.

This commit defines the additive contract; native status publication and the
Rust client remain separate implementations. The missing-field test failed,
then passed after canonical generation. Protocol checks pass (11.235 s) and the
installed four-language contract suite passes (13.287 s), with all 31 historical
vectors exact among 32. Descriptor SHA-256:
`2235570101b6cfd7de01534080f92bfcdfd844356b4db6d1c50a7263d85b5c72`.
The [archive](evidence/draft31-status-20260917.tar.gz) and
[manifest](evidence/draft31-status-20260917.manifest.json) retain all commands,
source states and outputs. Combined root gates, operative policy approval and
LIVE/G1 qualification remain pending.

The Cedar replay review's two outside-docs artifact links now resolve to
immutable commit 79637113, closing the identified documentation defect.
