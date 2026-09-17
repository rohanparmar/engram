# Native status at mission admission

This SW-13 integration connects the actual authenticated native gateway client
to the concrete mission HTTP clock interface. It remains deterministic
qualification with explicitly synthetic source admission and Cedar policy;
no LIVE model call or operative policy activation occurs. G1/A05 remains open.

`NativeGatewayClockSource` owns immutable launcher credentials, initialized
world binding and clock robot. Every sample opens a new authenticated Unix
connection and observes the native world. Sample age includes handshake and
observation, and the existing HTTP request enforces its one-second deadline
and 250 ms freshness ceiling. Missing status, wrong scope/configuration/boot,
authentication failure or unavailable native state becomes a sanitized
dependency failure. A real native durability fault remains present in the
owner's `GatewaySession`; neither transport invents a clear safety state.

An independent Standards review of the earlier client at `68cef35d` identified
a cancellation defect: an outer timeout could drop the exchange before it
marked the connection failed. The client now marks it unusable before the
first I/O await and restores usability only after a complete authenticated
reply. The real-socket regression withholds a reply, cancels the request,
attempts another request and confirms the peer received only one frame.
Its failing run is retained alongside the correction.

The actual HTTP/native test starts an owned PostgreSQL database and authored
MuJoCo scene, admits a navigation request over TCP and obtains the canonical
command through current dispatch checks. It grants and executes that exact
command through the Rust gateway client. An intentional OS write failure in
the test's own checkpoint directory then produces a native dispatch fault.
A second HTTP request receives a retained denial without an execution ID;
the canonical public result identifies `EmergencyStop`, the exact retry keeps
its receipt and further dispatch is refused. This checks the composed trust
path, not successful navigation or live model behavior. Successful authored
navigation and verification have their separate earlier qualification.

Commands use the locked managed toolchain, installed native process and
isolated database image. The native HTTP command is:

```sh
./scripts/mise.sh exec -- uv run --frozen --group swarm --group conformance --group ci python tests/swarm/g1/run.py --http
```

The same runner without `--http` retains the original navigation qualification.
The test bridge exports client keys only when explicitly requested, into an
owned mode-0600 file inside its mode-0700 private runtime directory. Public
evidence excludes that file and all native private CAS, socket and key data.
This is a test handoff, not the production launcher.

The retained packet records the missing-adapter compilation failure,
cancellation regression failure, initial scoped Clippy findings and all
subsequent commands, output hashes, exits, elapsed times and exact source
copies. Final native client cases, native HTTP composition and scoped Rust
and Python checks passed. Full runtime root gates, independent closure review,
the production launcher, model-tool composition, GPU browser integration and
operative policy approval are outstanding. The full campaign requires the
unchanged source acceptance cases, including three canonical LIVE runs and
held-out disruptions. No inference time has been consumed by these tests.

The final five client cases passed in command `11` (8.967 seconds including
build and process lifecycle). The retained native HTTP run `13` passed in
14.154 seconds, with its one composed case taking 4.23 seconds. Command `14`
only formatted the added artifact-retention statements after that run; the
packet preserves both the exercised source and final formatted source.
A separate direct formatter invocation omitted the existing shared cache
environment, began a redundant pinned download and was interrupted before
formatting. Its exit 130 and the output-retention limitation are recorded.

The [505-entry packet](evidence/native-http-integration-20260917.tar.gz) has
SHA256 `f17162bf5f49c2a5a07ed3770488ce2f3a103847e1e202c023864b7336093dc3`.
Its internal manifest hashes every retained entry and includes eleven final
source copies. All entries were reopened and checked, and all fourteen
private fixture credentials were checked absent from the public bytes.
Final scoped Clippy after the retention additions passed in 3.799 seconds.
