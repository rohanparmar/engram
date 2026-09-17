# Full construction recipient joint sensors

Bounded SW-16/SW-21 integration correction, following the actual full backend
`ScopeDenied` diagnosis: the installed C1 service recipient lacked its public
joint sensor declaration. The offline material now declares the existing
`C1.lift.joints`, `C2.lift.joints`, and `C3.lift.joints` sensors with modality
`joints`, AVAILABLE status, actual named lift body frames, and the installed
mechanism profile digest. This changes declarations only; no new lift dispatch,
actuator bounds, service phase, observation, or approval authority is added.

The public material regression failed on missing C1 in 2.834 seconds, then
passed in 2.749 seconds with all three exact sensor declarations. Command:
`PYTHONPATH=.:python:gen/python PYTHONDONTWRITEBYTECODE=1 /Users/rohanparmar/Desktop/engram-swarm-physics/.venv/bin/python -m unittest tests.swarm.full_material.test_material`.
Exact logs and compressed/content digests are retained in
`tests/swarm/full_material/evidence/manifest-sensors/receipts.json`. Scoped Ruff
format and lint passed. Full canonical service startup and root gates remain
coordinator-owned and are not claimed by this component regression.
