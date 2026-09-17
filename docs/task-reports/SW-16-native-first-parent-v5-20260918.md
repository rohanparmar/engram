# Declared v5 original-stock route and headed presentation

The fresh installed full-v5 World completed all 24 bounded stages for the first
original CAD parent, `rack-01.base`: ordinary navigation from the default A1
start, native pickup, reverse stock clearance, loaded turns and transport, and
floor placement. Native `PLACED` was observed at tick 136667, with the complete
81-body frame retained at tick 136700. The summed measured stage wall time is
650.783698499 seconds. The same World continues toward the remaining parents.

This uses profile
`df6ad818f8d6192f48cf0ca8f766adedda9de2c3b748f0a20c641924c5460a31`, the
original 28 CAD stock poses, ten installed/service packs, and all seven default
robot starts. No pose writes, runtime cap overrides, commissioning starts, or
controller tolerance changes occurred. The captured source inventory exactly
matches `git archive 48778a52`. Qualification command:

```sh
PYTHONPATH=.:python:gen/python PYTHONDONTWRITEBYTECODE=1 \
  /Users/rohanparmar/Desktop/engram-swarm-physics/.venv/bin/python -i \
  tests/swarm/full_material/qualify_route.py /tmp/engram-native-full-v5-route
```

The original first-parent log prefix, source inventory and actual presentation
frames are retained verbatim in
`tests/swarm/full_material/evidence/native-v5-first-parent/original-evidence.tar.gz`.
`receipt.json` identifies every archive member and its exact SHA-256.

A separate headed Chrome renderer qualification passed all 13 recorded-fixture
commands on the Apple M5 Max WebGL renderer. It imported the exact full-v5 scene,
loaded all 81 native body poses and all 38 part bodies, loaded fixed service
geometry, compared every rendered numeric pose with the original tick-zero and
tick-136700 recording, checked local-only assets and zero WebGL error, and
verified unchanged snapshots do not animate body poses. Overview and top-view
screenshots were visually inspected; the worksite, stock, actual moved base,
service fixtures, robots and explicit recorded-fixture provenance are visible.
The exact adapted qualification script, JavaScript checks, command receipts,
screenshots and server cleanup receipt are archive members.

This is native first-parent feasibility and recorded renderer evidence only.
The renderer performed zero model calls and zero live dispatch. No canonical
Outcome, remaining-parent feasibility, complete assembly, six-worker useful
contribution, or independent final-goal acceptance is claimed. Root integration
gates and the full mission acceptance remain outstanding.
