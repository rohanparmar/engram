# SW-30 private native continuation component

This bounded component implements a new local native export/decoder/rebinder at
`python/engram_swarm/sim/checkpoint.py`. SW-30 and the source-v1 INTERFACES section8
still require a coordinated durable native/database cut, new boot/fences, original
finalized effect identities, and servicing coverage. None is inferred from this
component. Existing gateway cuts remain export-only and cannot be resumed here.

The trusted local owner calls `export_world(world)` and supplies its trusted SHA256
and an exact fresh constructor to `restore_world(raw, digest, factory)`. New
`EGSWCON1` / `engram.swarm-demo/native-continuation.v1` bytes contain bounded
canonical metadata, compiled native model and mjSTATE_INTEGRATION. Decoding uses
an explicit dataclass whitelist; it does not execute a pickle or construct an
arbitrary configuration. Source, engine/platform, all installed configuration,
sensor behavior, original run/epoch, lengths, numeric finiteness and native clock
must agree. Every compiled model byte must match the trusted constructor except
the exact wear actuator rows reconstructed from the retained wear values.

The admitted state includes original drive and loaded-transport command histories,
active command references and integrators; held manipulation attachments and
history; assembly constraints/state and carrier exclusions; installed pack mapping,
energy balances, last current, thermal state and service accounting; wear usage,
observations and actuator derating. Objects are rebound to the new model/data and
derived forward caches are cleared. Current deterministic sensors have no mutable
RNG. External callbacks and native plugins refuse. Active manipulation, any mobile
or module service state, energy isolation, and any docking command/connection
history refuse explicitly until those complete state machines are supported.

Actual development tests passed10 cases in178.379s. A real original solar-04
pickup reaches HELD, starts a bounded loaded command, exports after500 actual
ticks of carry, and continues original/restored Worlds through COMPLETED. Every
100 ticks, public command status, held-part identity and exact energy/wear
observations agree; private evaluator copies independently bound qpos/qvel error
to1e-8 with zero relative tolerance. Original pickup/transport retries return the
same histories. Resting installed-energy/wear continuation and original drive
retry also pass. A subsequent additive actual docking refusal case passed0.775s:
CHARGING at2000 ticks remains unchanged, including exact original retry.

Negative cases reject old formats, truncated/corrupt bytes, incompatible source,
configuration and version, missing fields, nonfinite state, foreign models with
identical dimensions, mistyped controller history and rewritten energy parameters.
Actual unfinished manipulation and mobile service refuse without advancing.
Development failures remain retained: missing implementation, dictionary-order
snapshot mismatch, numpy scalar handling, foreign-model acceptance, command-type
acceptance and energy-parameter acceptance. Each drove its corresponding fix.
An additional oversized integer clock exposed an untyped OverflowError; the
decoder now bounds ticks to the existing unsigned64-bit clock and normalizes
numeric conversion errors. That negative passed in0.045s after its actual RED.
The fixed11-case full rerun is pending at this source freeze.
The sensor mismatch test already refused through the derived sensor profile;
explicit flag/provenance fields now make that binding direct.

Exact commands appear in this report's reproduction below; scanned compressed/raw
logs and after-only source pins are in
`tests/swarm/restart_full/evidence/native-continuation/receipt.json`. These checks
ran on uncommitted source without a complete prelaunch inventory; no clean-source
claim is made. Private MJB/numeric checkpoint bytes remain outside Git.

```sh
PYTHONPATH=.:python:gen/python PYTHONDONTWRITEBYTECODE=1 \
  python -B -m unittest -v tests.swarm.restart_full.test_native_continuation
```

Root formatting passed10.766s before the last integer guard; final fmt/lint and
fixed independent reviews are pending at this freeze. The final
full root gate belongs to the coordinator's combined source and remains pending.
`just swarm-test SW-30` remains explicitly unimplemented for full task acceptance;
the command above qualifies only this component. No public protocol, generated
binding, dependency, policy, physical limit or existing runtime path changes. The
module adds no gateway/API endpoint and creates no authority or database event.
The trusted caller must serialize capture on the World owner thread and retain
the expected digest privately. Coherent persistence and crash orchestration are
the next required slice, not an implicit guarantee of this in-memory codec.

## Fixed-source qualification

Clean DCO source `f8b97019ab014c6fdd0eea1f5c6f1f8eaa864251` passes all11 actual
native cases in171.881 seconds (174.067-second wrapper). All263 prelaunch and
post-run source/asset hashes match, with clean unchanged HEAD. The complete
resting/held-carry differential, old command retries and all refusal cases ran
on this exact source. Both independent review axes closed without a blocker.

Local root lint did not pass: the first55.488-second run reached repository
structure then rejected default DCO ancestry; the corrected DCO run reached
docs/proto then rejected hardcoded migration ancestry after45.702 seconds.
The shared origin/main had advanced outside this isolated task branch. Neither
failed gate is upgraded to PASS. A separate clone was prepared but no third lint
was started: the coordinator has integrated the exact production bytes and owns
the final combined gate with its valid baseline. Both failures and the clean
11-case log/source snapshots are retained. Full root and whole-stack acceptance
remain pending. This followup changes only evidence, report and ledgers.
