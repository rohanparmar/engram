# SW-15 full-carrier-v4 mast approach composition

The explicit new full-carrier-v4 tuple composes exact full-v20 with the reviewed
full-carrier-v3 insertion and bypass. Relative to v3, only solar02/03/04 mast
final loaded approach caps change from .12 to .05 m/s. The complete solar04
32-stage chain, nine C2 approach commands, 98 tasks, 64 ancillary tasks and
766 bindings remain. Original starts, stock, geometry, all 34 parents and 96
requirements, stage targets, deadlines, energy and every acceptance guard stay.
The carrier parent still belongs to A1 and only its original final floor stage
completes it. Defaults remain full-v18 and carrier-v1 as before; all 571 older
asset, physics and mission files are byte-identical.

The existing offline author adds explicit `--v4`, using the full-v20 base and
retaining byte-reproducible v1/v2/v3 output. Scene export and the physical helper
select the same explicit version. Registration and material preparation reuse
existing v7 carrier semantics. No controller algorithm, authority, policy,
protocol or database change is introduced. The new profile digest is
`ea1193ff4e7eef13cdc5fe82acccf5167adb4bf41e99606af78f268a59b9277f`.

The independent absent-material RED precedes the change. Five development
checks pass in 31.301 seconds: exact three-cap delta and old/new generation,
original goal/ownership/counts, actual compiled preparation, native v6 refusal
and v7 Ready, and real exported scene import. The compiled launcher is the
same frozen d6ae0aa2 artifact used for v2/v3, with its unchanged hash retained;
this is not a fresh current-Rust build. Thirteen CI selftests pass in 1.154 seconds.
Initial Ruff rejects a new test semicolon; formatted source passes focused Ruff
and diff checks. Existing locked Node dependencies were reused unchanged.

`tests/swarm/carrier/evidence/mast-approach-v4/receipt.json` retains lossless
scanned development logs, after-only source pins, old-file invariance and the
exact compiled artifact identity. A new original-start v4 run is required;
v20 commissioned component and prior v3 carrier acceptance are not transferred.
The separate unchanged ec78 full-carrier-v3 run now completes seven parents,
then fails solar02's first empty navigation on its original 5000-tick deadline.
That distinct empty-turn route failure occurs before the changed loaded cap and
is not repaired by this tuple. Its retained World and source remain untouched;
any route correction needs a separate immutable successor and actual proof.
Canonical completion, remaining assembly/cooperative parents, evaluator, complete
goal, LIVE/provider acceptance and combined root gates remain pending.
