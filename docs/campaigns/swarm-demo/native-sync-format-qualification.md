# Native sync-fault formatter reconciliation

The clean merged revision `2e3603fc0f289cf5e2e304afbc3ef9c8ba6a3329`
ran exact `just fmt` in 4.827 seconds with exit code zero. Its locked formatter
rewrote `tests/swarm/g1/native_sync_fault.c` and
`tests/swarm/g1/native_sync_fault_preflight.c`, so qualification stopped before
`just lint` or `just test`. Those two gates were **NOT_RUN**.

This correction retains exactly that formatter output: indentation, pointer
spacing, wrapping and equivalent adjacent string literals. The existing
`scripts/ci_format.py` selects tracked C files and invokes pinned
**clang-format 23.1.0** with the repository's Google-derived `.clang-format`.
No formatter exception, source logic, dependency, catalog, public contract or
production driver change was introduced.

The existing actual Apple arm64 preflight ran with:

```sh
./scripts/mise.sh exec -- uv run --frozen --group ci \
  python -m unittest tests.swarm.g1.test_native_sync_fault -v
```

All three tests passed in 2.589 seconds (2.684-second recorded command), with
no skips. Six compiler commands and eight native probe commands succeeded.
They cover original `fcntl` forwarding and errno, intact report bytes, one-shot
directory EIO, the Python Cargo runner, and the six unarmed/mismatched cases.
Apple clang 17.0.0 (`clang-1700.6.3.2`) and SDK 26.2 were observed; builds retain
`-Wall -Wextra -Werror`. All three exact owned temporary directories were absent
after the test completed.

The required subsequent `just fmt` passed in 4.683 seconds, with identical
before/after source state and unchanged corrected C hashes. It used the same
explicit fixed comparison inputs as the initial run. Root lint/test were not
started again before the requested merge. This is local C/ABI proof, not a new
MuJoCo/PostgreSQL quota run, operative policy activation, LIVE or G1 acceptance.

The [81-entry evidence packet](evidence/native-sync-format-20260917.tar.gz),
SHA256 `a654768b6d2c30a2bf6c5f6767fedd71d5e36a64bed4901b843a520702a3ec41`,
retains the original root command, formatter patch, both C preimages, exact
tool/source identities, native child outputs, cleanup proof and idempotence
receipt. Every entry was reopened and verified. The earlier interposer packet
(`e00b26c3`) and quota packet (`1305e2b8`) remain byte-identical; their original
source hashes describe the earlier bytes and have not been relabeled.

The existing consent [Spec review](reviews/bef2e654-spec.md) and
[metadata Standards review](reviews/bef2e654-standards.md) are retained verbatim
with their distinct scopes. Independent review of this formatting correction
and full qualification of the next merged revision remain pending.
