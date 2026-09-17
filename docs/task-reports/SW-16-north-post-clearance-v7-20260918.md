# Finite loaded clearance beside the north post

The fresh full-v6 original-stock route completed rack-01.base, then stopped
rack-02.base at tick 226800: FAILED/LOADED_OBSTACLE_DETECTED. Actual native
geometry distance was 0.0572676 m between the held rack base and north-post--3;
the finite stopping margin made the original Y=9.8 m corridor insufficient.
The stop guard worked. No collision margin, force, speed or deadline is relaxed.

Full-v7 retains the original high stock-clearance turn, then moves to Y=9.5 m
at X=-6.5 m before eastbound routes crossing the post. Other routes and original
stock/goal geometry remain unchanged. Previous immutable tuples remain installed.
The full material contains 739 bindings, 89 tasks, at most 29 bindings per parent,
and the original 34 CAD parents/96 requirements. This is candidate material,
not an accepted full route or operative policy.

- Physics profile: `9369c56214f415e378aee1b21a4ec4b8cfc9661be5b7850fa5d9242e061887a9`.
- Tuple manifest: `16b8c722eabaf4eda552952cd0b0cf6c1eca7e272f09b64f79a55d2f22ae4819`.
- Imported canonical scene: `a263645b7b945fadc68d852aa3edf2b32ad173472a97be2c327e48e11522413b`.
- Native model: `24b51147f4b02a85f6bdbe42d5166cb93f6b181658539fc411c16274f39424d5`.

The public route-material regression first failed on the original corridor.
An initial test counted ancillary L1 approach stages inside the construction
parent; corrected accounting preserves the existing 32-stage owner bound.
The actual importer/bootstrap test also rejected the old scene pin and then the
source-pretty-JSON hash: the imported cache uses canonical JSON bytes. The exact
imported hash above passed, without weakening bootstrap. All nine full material,
route, native geometry and actual import/tamper tests passed in 6.839 s. Scoped
Ruff and git diff checks passed. Exact outputs and source are retained under
`tests/swarm/full_material/evidence/north-post-v7/receipts.json`.

Commands use `PYTHONPATH=.:python:gen/python PYTHONDONTWRITEBYTECODE=1` and
`/Users/rohanparmar/Desktop/engram-swarm-physics/.venv/bin/python -m unittest`
with `tests.swarm.full_material.test_material`, `test_routes`, and `test_scene`.
The original failure used the committed `qualify_route.py` with a fresh World
and default starts. After that failure, explicitly declared noncanonical
waypoints in the retained physical World reached the lower corridor and crossed
the post (COMPLETED at tick 251180), then turned south (265180). No native pose,
velocity, geometry, controller, guard or force limit was changed. Those diagnostic
commands do not qualify the installed v7 route; the fresh v7 route and final
canonical/evaluator agreement remain pending. Root gates, review and activation
remain coordinator-owned. No LIVE or model call occurred in this lane.

Further retained-World diagnostics confirm a second independent obstruction:
the south approach stops at tick 284380 near the initial parked C3 forks.
A1 is at (-1.997719, 5.593961); actual rack/C3.fork.1 surface distance is
0.0992704 m. The originally declared final robot approach also intersects that
parked footprint. A diagnostic C3 navigation request was correctly refused by
World with PARKED_REPLACEMENT/REJOIN_NOT_IMPLEMENTED before any effect. C3
remains parked and cannot be counted as one of the six original contributors.
The v7 north-corridor fix therefore does not establish rack-02 completion.
An alternate finite west-side robot approach, retaining the original final CAD
part pose and C3 location, is a separate diagnostic now running. Exact native
outputs and refusal/probe sources are retained with the existing receipts.
