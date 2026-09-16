# Go provenance fixture launch qualification

On 2026-09-17, a bounded SW-35 diagnosis corrected the synthetic replay fixture
in `tests/ci_security_selftest.py`. The final unchanged candidate passed all 43
CI security self-tests. The production verifier, its 60-second replay deadline,
output limits, process cleanup, and authoritative Docker path are unchanged.
This is local fixture evidence, not actual Go-build provenance or SW-35 completion.

The fixed source parent is `03c3acb49244ffc3d8fdea2c3b0087dfdd85f2d8`. The
affected test and verifier matched integration failure revision
`1dfd4aa40dff4bafababc45bad2967edaa6d4254` before this correction. Exact final file
hashes, command receipts, diagnostic scripts, original failures, and a process
sample are retained in the [evidence manifest](evidence/go-provenance-replay/manifest.json)
and its [receipt archive](evidence/go-provenance-replay/receipts.tar.gz).

## Failure and discriminating observations

The coordinator's root run failed two replay assertions with `replayed Go binary
timed out after 60 seconds`. The fixture emitted a 209-byte Python shebang file
that printed a fabricated NATS version. An unchanged two-test rerun passed in
54.357 seconds locally and 157.772 seconds in the coordinator checkout, confirming
variable latency rather than a deterministic manifest error.

The ranked hypotheses were executable startup, missed pipe EOF, general resource
contention, and inherited Python settings. They predicted, respectively, a slow
live child before Python code, an already-exited child while waiting, slow control
processes, or a difference after changing interpreter settings.

Instrumentation of the existing CLI observed `Popen` returning in 1–2 ms, the first
fake-Go invocation taking 22.968 seconds, subsequent invocations about 15 ms, and
the new replay artifact taking 25.799 seconds. During that replay delay the child
was alive with zero observed CPU time and a 112 KiB footprint. All 886 samples
were at `_dyld_start + 0`. This supports a host executable-startup delay before
Python, rather than a selector waiting on a missed EOF. The responsible macOS
mechanism was not identified.

On this macOS 26.5 ARM64 host with managed Python 3.12.13:

| Probe                                                      | Observed result                                 |
| ---------------------------------------------------------- | ----------------------------------------------- |
| Exact script read by the existing Python interpreter       | Three successes, 10–11 ms each                  |
| Same bytes launched directly by shebang                    | Three timeouts at the diagnostic 3-second bound |
| Fresh `/usr/bin/env` shebang and native-interpreter copies | Three timeouts each at 3 seconds                |
| Hard links to the existing native interpreter              | Three successes: 187, 5, 5 ms                   |
| Original fixture builder through the bounded-process seam  | Three timeouts; harness exit 1                  |
| Corrected fixture builder through the same seam            | Three successes: 128, 5, 5 ms; harness exit 0   |

The 3-second bound belongs only to the retained minimizer. No production timeout
was shortened, enlarged, bypassed, or retried.

## Correction and preserved checks

The fake builder now hard-links the resolved regular Python interpreter as its
explicitly synthetic native version witness. It never writes or changes the mode
of the linked inode. The expected output is the real Python version, and the
negative version case expects the deliberately false `Python 0.0.0`.

Only `EXDEV` falls back to copying bytes and mode into the newly owned output;
other link errors fail. That fallback emits a fixture diagnostic but was not
exercised here. Its fresh-executable behavior on macOS remains unqualified.
There is no Linux execution evidence in this slice.

The real verifier still executes the artifact at its replay path with exactly
`--version`. Its authenticated archive, source checksum, module sum, root license,
graph, binary-version rejection, non-authoritative local-runner label, and owned
process-limit tests remain active. No fake-Go output is an actual Go compilation.
The linked interpreter is a local transient fixture and is not redistributed.
No protocol, API, model, dependency pin, physical effect, or Homewalk behavior was
changed. No provider call or network download was made for this diagnosis.

## Validation and remaining acceptance

The archived recorder supplies the existing managed toolchain and offline
environment. Its exact argument arrays and before/after source digests are in
each JSON receipt. The final commands were:

```sh
./scripts/mise.sh exec -- python tests/ci_security_selftest.py
./scripts/mise.sh exec -- uv run --frozen --group ci ruff format --check tests/ci_security_selftest.py
./scripts/mise.sh exec -- uv run --frozen --group ci ruff check tests/ci_security_selftest.py
```

Receipt `12-final-ci-security-suite` passed all 43 tests in 6.841 seconds with
identical source state before and after; both Ruff checks passed. Receipt `09`
also passed 43 tests in 125.376 seconds, but the negative-version literal changed
after that process loaded its module, so it is retained as an intermediate run,
not the final source qualification. Failed probes and the coordinator's original
failure remain in the archive. No timing result is a general performance claim.

Local Standards and Spec review found no production-contract change or narrowed
rejection coverage. Independent review and the exact root `just fmt`, `just lint`,
and `just test` rerun remain with the coordinator after integration. This lane
does not claim those gates, authoritative Docker replay, M0-011, or SW-35 complete.
All owned diagnostic child processes exited or were killed and reaped by the
existing bounded-process cleanup. Debug scripts remain only in the clearly
classified evidence archive; production source contains no instrumentation.
