# SW-06: preserve the original goal during native startup

The combined carrier material check at `984be772` exposed a regression in the
earlier `52b0f8ec` CAD import fix. `Design` deliberately includes the CAD package
source files in its design and goal fingerprints. Changing `cad/__init__.py`
therefore changed the accepted goal identity even though all 28 parts and 96
requirements remained geometrically identical. Four material checks correctly
refused with `GOAL_CONFLICT: OPERATOR_REVISION_REQUIRED`. The earlier source
inventory check did not compare the accepted goal hash and missed this failure.

The correction restores the exact original CAD package bytes. Native startup
loads the qualified CAD/VTK toolchain on the calling thread before starting its
owner thread, alongside the existing trusted restore-codec preload. The owner
wait, Initialize timeout, dispatch limits and immutable goal/profile hashes are
unchanged. No accepted goal revision or policy activation is requested.

A focused original-goal test reproduces the refusal before the fix and passes
afterward, preserving all 96 requirements. The earlier geometry-absent import
test is replaced because that optional loading behavior is withdrawn. Actual
native kill/reopen and canonical seal validation passes on the development
correction in 21.670 wrapper seconds. All five actual compiled carrier-v3
material/native-admission/scene checks pass in 38.921 test seconds, 40.954 wrapper
seconds, using the binary rebuilt from the combined Rust source. The original
wrong-package build invocation and goal-conflict failures are retained.

These are development results, not frozen-source or full-demo acceptance.
Fixed-source validation, review and root gates follow. The independent original
v19 and carrier-v3 physical runs use their own unchanged CAD sources and are not
rewritten or credited to this correction.
