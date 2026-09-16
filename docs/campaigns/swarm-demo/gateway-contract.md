# Private simulation gateway contract

Unreleased draft 27 belongs only to `engram-sim/mujoco-swarm-v1`. It does not
change process.v4 or grant physical authority. One native world owns the clock.
A private Unix socket carries a four-byte big-endian length followed by one
canonical GatewayFrame, at most 1,048,576 bytes. Bootstrap binds credential
names to fixed roles/actors and independent 32-byte keys; secrets never enter
model inputs or canonical Events.

Hello uses sequence 1, a fresh 32-byte client nonce and empty boot/session fields.
Its authenticated reply echoes the nonce, gives the current UUIDv7 boot and a
fresh 32-byte session nonce. Later frames bind credential, boot, session, strictly
increasing sequence and UUIDv7 request ID. HMAC-SHA256 covers ASCII
`engram.swarm-demo/gateway.v1`, one NUL byte and deterministic protobuf bytes
with authentication_tag cleared. Replies match the request identity; unknown,
noncanonical, oversized and invalidly authenticated frames are refused.

Operator Initialize fixes scope/run/epoch, native/scene/source hashes, robot
mapping, skill bindings, exact resource names and authority generations. Its
configuration digest hashes exact canonical Initialize bytes. Operator Grant
installs an exact already committed SkillCommand. The owner computes expiry
from authenticated Hello boot-relative time plus bounded duration. Delivery
only shortens usable time: the gateway never rewrites a deadline. DRIVER may
Execute only an installed command after current lease/fence/binding checks.
Acceptance is journaled before controls. Lost responses reconcile original IDs.

Cancel and operator Revoke request stopping; measured native stopping is required
for STOPPED. Observe returns declared public sensors. A separate presentation
credential reads native body poses; the parent publisher adds mission metadata.
Operator shutdown acknowledgement is not proof of stopped motion.

The first transport slice freezes policy/generation/fences. Dynamic authority
updates and coordinated checkpoint/restore remain later typed work. A local
COMPLETED report without a durable effect checkpoint cannot by itself prove
canonical success. Unknown effects remain UNKNOWN. No G1/A25/A32 result is
claimed from these types or synthetic fixtures. The six HMAC byte vectors use
the public synthetic key of 32 bytes 0x2a, never an operational credential.
