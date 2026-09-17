# Production native bootstrap qualification

Status: **deterministic component qualification only**, not LIVE, G1 or SW-13
acceptance. This slice supplies the production native host entrypoint required
by the coordinator's launcher. The tests use explicitly synthetic private
identities and a synthetic immutable navigate binding. They do not configure
an owner/source policy, activate Cedar, admit a command, or call a model.

## Launcher handoff

Run the existing `tools/swarm/import_assets.py` first with the approved local
ScenePackage and explicit run configuration. Pass its returned `asset_root`
to this entrypoint; the bootstrap never downloads or imports assets itself.
Use the pinned environment from the checkout root, including that root on
`PYTHONPATH` so the canonical importer module remains available:

```sh
PYTHONPATH=.:python:gen/python .venv/bin/python -B -m engram_swarm.sim.bootstrap \
  --bootstrap-fd "$BOOTSTRAP_FD" \
  --scene-root "$IMPORTED_SCENE_ROOT" \
  --initialize "$INITIALIZE_PROTOBUF" \
  --configuration-sha256 "$CONFIGURATION_SHA256"
```

The launcher supplies one inherited descriptor containing the existing
`engram.swarm-demo/gateway-bootstrap.v1` private JSON, then closes its writer.
That document specifies an absolute, canonical, owned mode-0700 `private_dir`
and separately named role credentials. Pre-initialization requires exactly
one OPERATOR credential. The existing transport enforces its three-second
descriptor deadline, 64 KiB bound, UUIDv7 actors, distinct keys/actors, allowed
roles and key sizes. Secrets never enter command arguments, readiness or the
public evidence packet. The socket and artifact root remain inside this
private directory; the launcher owns its lifecycle and any stale-path cleanup.

`initialize.pb` is the exact deterministic generated `GatewayInitialize`, at
most 1 MiB. Its SHA-256 argument is hexadecimal. The loader rejects unknown,
duplicate or noncanonical wire fields using the existing canonical decoder.
The imported normalized manifest digest must equal both `scene_sha256` and
its cache directory name. Every cached asset is reopened without following
symlinks and checked against the complete roster, sizes and hashes. The
bounded authored recipe must exactly match the Initialize bytes and digest.
The canonical semantic WorldProfile must match `source_profile_sha256`.

`NativeOwner.initialize` remains the sole constructor of the world and the
authority for native configuration validation: scope/epochs, robot mapping,
skill bounds, named-zone pose, resources and compiled-model digest. The
bootstrap calls it once on the owner thread through the inherited trusted
operator identity. It adds no grant, policy, Decision or ownership store.

Only after that initialization succeeds and the real mode-0600 Unix socket is
bound does stdout emit one compact `engram.swarm-demo/native-ready.v1` record.
It contains the actual boot UUID bytes as hexadecimal and the original
generated `GatewayReply` in ProtoJSON, including its real configuration digest,
owner status and boot-relative clock. It exposes no poses or credential data.
Readiness is a startup observation: the launcher must still authenticate a
fresh client and sample current owner status before constructing a dispatch
session. It cannot treat old readiness as current safety or command authority.

`serve_native(fd, scene_root, initialize, expected_sha256, on_ready)` provides
the same callable seam in the main process event loop. Its callback receives
the actual boot bytes and original initialization reply. The smaller public
`transport.serve_gateway` wraps the existing host and preserves the original
uninitialized transport CLI when no Initialize is supplied. Callback failures
and startup refusals close the owner; existing signal and operator shutdown
behavior remains in the transport. The launcher must consume stdout promptly.

CLI failure emits only `{"status":"BLOCKED","reason":"NATIVE_BOOTSTRAP_FAILED"}`
and exits 1. An existing socket path is preserved and refused before owner
construction. An existing initialized journal requires coordinated restore;
this entrypoint refuses a fresh replacement world and preserves journal bytes.

## Observed native checks

The installed environment was CPython 3.12.13, MuJoCo 3.13.0, protobuf 7.36.1
and jsonschema 4.26.0 on macOS 26.5 arm64. The test ran the actual canonical
asset importer, then the actual production module in an owned subprocess.
The final smoke observed ambient C1 sensor ticks 10 and 80 and boot-relative
clocks 100188500 and 240064083 ns. These are two startup observations, not a
continuous effect-verifier evidence interval. Four public sensor readings per
frame and all eight public CAS preimages were retained; a separate presentation
credential observed 21 registered bodies. Driver presentation access refused.
Authenticated shutdown exited 0, removed its socket and left no child process.

| Native input | SHA-256 |
| --- | --- |
| Normalized authored ScenePackage | `9ea05ab8312c2a79331cda81829a39f7ca24b828c60160b47c0ed3c319476bc3` |
| Complete static recipe | `5c3697408d63dc53265befcd29d462da5402b9db7966c1fe9b5c5137bebfdf3b` |
| Semantic WorldProfile | `652557cecd867388de21a7b643735a9b4299c20373e9b873630c3af5690a3973` |
| Compiled native model | `5e7fd0423c35a5eb4970b5a16b657b1cf63d93e3a79a38a5ffb154fac402ee98` |

Eight tests cover this native lifecycle, callable unknown-field refusal,
occupied socket preservation, missing/corrupt cached recipe, configuration /
profile / static-recipe mismatch, compiled-model mismatch, nonprivate or
symlinked directories and missing operator, and restart refusal. The first
smoke failed because the production module did not yet exist. Two subsequent
actual reds caught callable unknown fields reaching readiness and an occupied
socket path creating private owner files before refusal. Their source bytes,
failures and green corrections are retained unchanged.

The combined eight new plus eighteen existing native gateway tests passed in
27.542669 seconds. After adding raw public CAS/frame retention to the smoke,
the eight bootstrap cases passed again in 4.520125 seconds. Scoped Ruff format
and lint passed. Production source did not change between these successful
runs. The evidence archive and manifest under `evidence/native-bootstrap.*`
retain every development receipt and source preimage, final source digests,
canonical Initialize and public readiness/observation bytes. Early attempts
recorded importer stdout/stderr and command-construction source; explicit
importer argv/exit and separate child-attempt records were added before the
final refusal suite. Temporary private journals and credential inputs
are not published. No native terminal cut is claimed because no command ran.

Reproduce the focused checks with:

```sh
PYTHONPATH=.:python:gen/python .venv/bin/python -B -m unittest \
  tests.swarm.g1.test_bootstrap tests.swarm.gateway.test_transport
```

The coordinator owns the engineering ledger, independent fixed-commit review,
combined root `just fmt`, `just lint` and `just test`, and the later approved
operative source/policy/HTTP/model/collector/verifier/viewer composition.
Those root checks and campaign acceptance were not rerun or claimed here.
