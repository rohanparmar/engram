# Full nominal input ordering

The actual owner admitted the full scene and policy but rejected `plans:propose`
because generated nominal workers and task qualifications were not strictly
ordered by their names, as required by `plan_codec::nominal_from_proto`.
Sort those two outer repeated collections before computing `inputs_sha256`.
Ordered participant combinations, including service `[S1, C1]`, are unchanged:
their order carries primary/grasp assignment meaning.

The public material regression observes the original unsorted worker sequence
as RED and then verifies both sorted collections, the exact recomputed digest,
and preserved service participant order as GREEN. Exact logs and SHA-256
receipts are in `tests/swarm/full_material/evidence/nominal-order`.
Command: `PYTHONPATH=.:python:gen/python PYTHONDONTWRITEBYTECODE=1 /Users/rohanparmar/Desktop/engram-swarm-physics/.venv/bin/python -m unittest tests.swarm.full_material.test_material`.
Scoped Ruff formatting and lint passed. This generator-only correction does not
claim a successful accepted model plan; canonical startup and root integration
gates remain separate.
