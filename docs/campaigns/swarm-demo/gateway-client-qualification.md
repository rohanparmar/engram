# Native gateway client qualification

The trusted Rust caller now connects directly to the private native MuJoCo
Unix socket. It checks socket type, private mode, owner and kernel peer UID;
authenticates the challenge and every bounded protobuf frame with HMAC-SHA256;
and binds request ID, sequence, UUIDv7 boot, nonce and increasing native clock.
Malformed or unauthenticated transport poisons the connection. Credentials are
launcher-owned values without a Debug or serialization implementation.

`sample_session` obtains a fresh native Observe reply and requires draft 31
status. It checks exact boot, run, epoch, configuration, timestep and observation
scope before constructing the existing owner `GatewaySession`. It carries the
actual dispatch-fault value rather than assuming a successful observation means
clear safety. Missing or unrestored status cannot authorize a session.

## Actual checks and retained failures

The first attempt failed before tests because the CI dependency synchronization
had removed the native Python group. Explicit frozen swarm/conformance/CI groups
restored the already locked environment. The actual native handshake then
failed against the initial unimplemented Rust connection and passed after the
client implementation.

An actual hostile Unix-socket reply exposed a UUID validation gap: checking
the version nibble alone accepted a non-RFC variant. The client now checks both
variant and version. That failed test also left unused listening fixture threads
waiting until their timeout; owned shutdown now signals them and uses bounded
accept polling. Compilation finishes before sockets/processes are allocated.
Both failures are retained, not relabeled as successful negative checks.

The final dedicated runner passed four Rust tests in 7.756 seconds overall.
It used two actual native host processes plus explicitly hostile transport
fixtures. Coverage includes native handshake/observations, kernel UID and secret
refusal, nine malformed or forged Hello replies, successful initialized status,
wrong boot/run/epoch/configuration/timestep refusal, uninitialized host refusal,
and an otherwise successful observation reply with its required status removed.
The hostile replies are declared test fixtures, not physical evidence.

Ruff checks passed in 0.078 seconds, Rust formatting in 0.071 seconds and
Inspector all-target Clippy in 5.488 seconds. Earlier format and native test
runs are also retained. The dedicated runner supplies private fixtures and
rejects any NOT_RUN output; ordinary unconfigured Cargo invocation explicitly
reports that this native-process test requires its dedicated runner.

## Evidence and remaining integration

The 61-entry archive `evidence/native-gateway-client-20260917.tar.gz` has SHA-256
`06b350ae37d345d5da56b9f959a9142174c8a845dd2327a44f1fc06f9e223b8a`.
The adjacent manifest binds all eighteen command receipts and outputs plus
seven exact source files, based on native status integration `cb1395f4`.
All retained local fixture secret values were checked absent from every public
entry. Private socket/credential files and native journals are excluded and
remain in owned private local directories.

The producer's separate eighteen-test qualification covers real checkpoint
write failure, shutdown and unrecovered restart. This client check does not yet
prove the composed HTTP-to-owner fault denial or the full G1 action/browser
loop. Independent fixed-commit review, launcher wiring and final combined root
gates remain required. No model call or operative policy activation occurred.
