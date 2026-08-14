# Claims and Beliefs property suite

This test-only workspace crate generates deterministic, non-cyclic Claim
histories and replays each history through the public starter projector under
multiple arrival orders. It checks immutable correction, deterministic replay,
temporal consistency, complete lineage, and replacement-cycle rejection.

The smoke profile runs 256 histories with the fixed seed in
`config/property-tests.json`. The nightly profile runs 10,000 histories with a
versioned seed derived by the scheduled workflow. Both profiles replay every
tracked JSON fixture in the Claims and Beliefs regression directories first.

On a semantic failure, the runner stages a minimized `counterexample.json` and
prints its exact reproduction command and `promotion_path`. After reproducing
the failure, copy that file unchanged to its `promotion_path`; the fixture
loader accepts the counterexample envelope directly, so the original seed,
case index, invariant, and shrink metadata remain available for future work.

The tracked `generated-smoke-99-deterministic-replay.json` regression is the
public shrinker probe's exact pretty-serialized controlled negative-control
envelope. The runner test byte-compares it with a newly emitted probe, validates
its promotion metadata, and identifies its successful public replay by name and
content digest.

Report verification is intentionally separate from execution. The runner
returns success after staging a semantic failure so CI can verify and upload
the bounded evidence set; `scripts/property_test_report.py require-pass` is the
step that fails the job.
