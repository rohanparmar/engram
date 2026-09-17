# Browser command output bound correction

This fixes the Standards P2 identified on `e166dbf7`: `BrowserRun.command`
accumulated both child streams through `communicate()` before checking their
sizes. It now reads at most one byte beyond each existing limit and refuses
immediately on overflow. The limits remain 1 MiB stdout and 64 KiB stderr; the
30-second deadline, nonzero-exit refusal, and owned-child kill/reap are retained.
No public contract, dependency, authority, policy, or browser credential changes.

The public command test uses actual installed Node 24.19.0 subprocesses with
synthetic output. Both streams exceeded their limit by one byte and kept the
child alive. Before correction, both reached the test's two-second deadline
instead of returning the required typed refusal (command exit 1, 4.372 seconds).
The corrected overflow command passed in 0.312 seconds. The final three tests
passed in 0.375 seconds overall, including exact-limit bytes on both streams,
nonzero exit, external cancellation, and observed child termination/reaping.

The actual narrow command is:

```sh
scripts/mise.sh exec -- .venv/bin/python -B -m unittest discover -s tests/swarm/g1 -p test_launch.py -k BrowserCommandTest -v
```

Ruff lint passed in 0.131 seconds; the initial format check found one layout
change, which was applied before the final test. Final format check passed in
0.131 seconds. Default offline tool variables and the isolated workspace remain
in force. Exact commands, exits, stdout/stderr, before/after source hashes, source
preimages, and the runner are retained in
`evidence/browser-output-review-20260917.tar.gz`.
Packet SHA-256: `bfc554cdcf7b089bba2c34e4bfcb3b05b0e5139e98d81f7939a2709519a507de`.

This proves the subprocess boundary only. No actual browser, world, database,
operative policy, or model was launched. The coordinator owns integrated review
and root checks; this correction does not establish G1 acceptance.
