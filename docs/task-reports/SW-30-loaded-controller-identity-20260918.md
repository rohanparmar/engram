# SW-30 loaded controller source identity

The combined-release review found that the native implementation identity
included `sim/transport.py` under `transport.py`, but omitted the separately
changed `controllers/transport.py`. A controller-only change could therefore
leave the aggregate source hash unchanged. This conflicts with the source
compatibility boundary for native cuts; SW-30 requires incompatible cuts to be
rejected and INTERFACES §8 includes controller state in the coherent cut.

The fix adds one explicit `controllers/transport.py` key. It preserves the
existing `transport.py` key and all service, carrier, generation, proximity,
manipulation and other entries. There is no physics, command, profile, deadline,
authority, envelope or geometry change. Existing cuts from the previous source
identity are not claimed compatible with this new implementation identity.

The public `implementation_identity()` regression loads the real helper from
an isolated copied package and modifies each actual transport source in turn.
RED on `a8215b53` showed the loaded controller mutation left the aggregate hash
identical: one failed test, 0.027 seconds (0.17 wrapper). GREEN checks each
mutation changes exactly its own key and the aggregate, restores the original
bytes, and also runs the service source regression and actual native storage,
compressed-cut and missing-cut refusal cases: seven tests PASS in 5.065 seconds
(5.19 wrapper). No active checkout or running World was modified.

Exact commands and lossless original logs are in
`tests/swarm/gateway/evidence/loaded-controller-identity/receipt.json`.
The command is `PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=.:python:gen/python python -m unittest -v tests.swarm.gateway.test_transport_source_identity tests.swarm.mobile_service.test_source_identity tests.swarm.gateway.test_checkpoint_storage`.
Ruff format/check and diff checks passed. Independent review and root
fmt/lint/test on the integrated source remain pending. This evidence does not
qualify whole-World restoration or full mission acceptance.

The change and regression reuse repository-owned source and synthetic fixture
mechanisms. No dependency, generated binding or third-party asset changed.
