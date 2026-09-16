# Acceptance matrix

All cases start NOT_RUN. A01-A34 are required for full functional-demo acceptance; X01-X03 are separate scale experiments.

| Case | Requirement | Class | Required |
|---|---|---|---|
| A01 | Engram-only scope and no Homewalk dependency | CONTRACT | Yes |
| A02 | Prepared world is cached, permitted and reusable | BROWSER | Yes |
| A03 | Coordinates, scaling and physics scene match | PHYSICS | Yes |
| A04 | Public observation visibility and simulation provenance | PHYSICS | Yes |
| A05 | Live single-task vertical integration | LIVE | Yes |
| A06 | CAD-linked goal cannot be gamed | INTEGRATION | Yes |
| A07 | Capability, reach, mass and stock feasibility | PHYSICS | Yes |
| A08 | Real multi-worker concurrency and attribution | LIVE | Yes |
| A09 | Resources have one valid holder and no silent deadlock | INTEGRATION | Yes |
| A10 | Verified work and custody handoff | PHYSICS | Yes |
| A11 | Uncertain effects and idempotent reconciliation | INTEGRATION | Yes |
| A12 | Energy feasibility, estimation and conservation | PHYSICS | Yes |
| A13 | Charging requires actual docking | PHYSICS | Yes |
| A14 | Service robot physically exchanges pack | PHYSICS | Yes |
| A15 | Wear changes dynamics and eligibility | PHYSICS | Yes |
| A16 | Repair is real supported service plus requalification | PHYSICS | Yes |
| A17 | Failed repair does not fake health recovery | PHYSICS | Yes |
| A18 | Retirement and distinct replacement worker | PHYSICS | Yes |
| A19 | Observed and independent final completion agree | PHYSICS | Yes |
| A20 | New blockage is discovered and replanned | LIVE | Yes |
| A21 | Persistent experience is retrieved and checked | LIVE | Yes |
| A22 | Genuinely fresh supervisor resumes | LIVE | Yes |
| A23 | Coordinator/database restart with active physical execution | INTEGRATION | Yes |
| A24 | Whole-stack restore preserves a coherent physical cut | PHYSICS | Yes |
| A25 | Scope, role, policy and revocation propagation | SECURITY | Yes |
| A26 | Model latency, failures and budget are explicit | LIVE | Yes |
| A27 | Real-GPU visuals and state binding | BROWSER | Yes |
| A28 | Replay and live/sim/wall-time labels | BROWSER | Yes |
| A29 | Canonical launch-machine performance | PERFORMANCE | Yes |
| A30 | One-command reproducible setup and owned cleanup | DEPLOYMENT | Yes |
| A31 | Fixed-head regression and compatibility evidence | INTEGRATION | Yes |
| A32 | No evaluator leak, success forgery or prompt-driven state override | SECURITY | Yes |
| A33 | Full mission readiness and held-out outcomes | LIVE | Yes |
| A34 | Continuous final demonstration and evidence package | DELIVERY | Yes |
| X01 | 32 actual bodies in one world | PERFORMANCE | Separate |
| X02 | 1,000 logical worker contexts | PERFORMANCE | Separate |
| X03 | Thousand-body physics experiment | PERFORMANCE | Separate |

See ACCEPTANCE.jsonl for actual procedures/pass conditions. The commands are new implementation targets, not commands asserted to exist on audited main. A33 includes expected safe blocking for an intentionally infeasible repair case; that result never counts as a completed construction mission. G5 still requires three canonical full completions.
