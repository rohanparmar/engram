# Controlled native directory-sync fault preflight

This test-only helper supports the coordinator's bounded SW-13 report-journal
quota regression. It injects one `EIO` into an actual local macOS directory
`fcntl(F_FULLFSYNC)` call after a complete synthetic file exists. It does not
change the native world, database, production driver or source policy, and does
not establish a hardware storage fault, canonical Outcome or G1/LIVE acceptance.
The originating contracts are source-v1 `INTERFACES.md` section 7 (original-ID
reconciliation) and SW-13's requirement to correct integration defects before
broadening features. No task dependency or full completion claim is made here.

## Build and launch

Build with the installed Apple clang; no dependency or source download occurs:

```sh
xcrun clang -arch arm64 -O1 -Wall -Wextra -Werror -dynamiclib \
  tests/swarm/g1/native_sync_fault.c -o /ABSOLUTE/OWNED/native-sync-fault.dylib
```

The coordinator retains its existing database setup/cleanup runner. Configure
its Cargo target runner with the absolute local, non-SIP Python interpreter and
`tests/swarm/g1/native_sync_fault_runner.py`, and provide these environment
variables through trusted test setup:

```text
CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER=/ABSOLUTE/.venv/bin/python /ABSOLUTE/tests/swarm/g1/native_sync_fault_runner.py
ENGRAM_SWARM_SYNC_FAULT_LIBRARY=/ABSOLUTE/OWNED/native-sync-fault.dylib
ENGRAM_SWARM_SYNC_FAULT_MARKER=/CANONICAL/OWNED/arm
```

The Python runner sets `DYLD_INSERT_LIBRARIES` immediately before `os.execve`
of the actual native test executable. This avoids relying on DYLD variables
surviving protected macOS shells; it does not disable SIP. Arguments, exit code
and PID pass through `execve` unchanged. The test arms only after the driver
constructor has scanned its journal, using an exclusive mode-0600 regular,
single-link marker with ASCII contents:

```text
<test-pid> <delivery-st_dev> <delivery-st_ino> <canonical-execution-UUIDv7>\n
```

The marker parent must be owned mode 0700, have a canonical absolute pathname,
and be outside the delivery directory. The target descriptor must itself be
an owned mode-0700 directory with exactly the armed device/inode. The marker
PID must equal the process making the call. The shim scans at most 4098 entries
for `<execution>-<positive-u64-cursor>.pb`, opens without following symlinks or
blocking, and requires an owned mode-0600 single-link regular file of 1 byte
through 1 MiB. It creates `<marker>.fired` exclusively, writes and fsyncs a JSON
receipt identifying the actual basename/size/PID/device/inode, consumes the
marker and syncs its parent before returning `EIO`. Other calls forward to the
original `fcntl`; forwarding preserves the original stack varargs and errno.

The shim checks bounded file existence, not protobuf validity. The coordinator's
actual driver case must independently decode/hash the full surviving signed
Event, prove no admission on the refused write, retry original bytes, and
verify quota accounting on the next report. Arming targets that execution's
first report; the helper is not an arbitrary fault scheduler. A missing or
invalid marker and any failure to record the injection forward the original
sync, so the integration test must require the expected receipt and failure.

## Executed evidence

`python -m unittest tests.swarm.g1.test_native_sync_fault` builds and launches
real local C executables and the dylib. The final three tests (eight native
cases) passed in **2.365 seconds**. They cover zero-argument `F_GETFD`, integer
`F_SETFD`, pointer `F_GETPATH`, original `EBADF`, successful regular-file sync,
one directory `EIO`, intact full file bytes, and successful second directory
sync. Wrong PID, device, inode, missing report, nonprivate marker and no marker
all forward without an injection receipt. A separate case executes the same
probe through the Python Cargo runner with no incoming DYLD variable.

The first red loaded an inert dylib, wrote/synced the entire file successfully,
and failed because directory sync returned success instead of injected `EIO`.
The first runner red was a missing runner file, not an ABI failure. All twelve
command receipts, raw child outputs, source preimages and the final built dylib
are retained in `evidence/native-sync-fault.json.gz`; its adjacent manifest
hashes the archive and final sources. Runner source snapshots start at attempt
05; its first green at 04 did not yet include a per-run runner source copy.
The unchanged runner is exercised again in the fully captured final suite.

Apple clang **17.0.0 (clang-1700.6.3.2)** and SDK **26.2** are recorded. Both C
files compile with warnings treated as errors. Scoped Ruff format/check pass.
The coordinator owns independent review, the real Rust driver regression,
engineering-ledger integration and root `just fmt`, `just lint`, `just test`;
those gates and model/native mission tests were not run by this helper slice.

## Implementation provenance

Installed Rust **1.97.1**, commit
`8bab26f4f68e0e26f0bb7960be334d5b520ea452`, implements Apple `File::sync_all`
using `fcntl(F_FULLFSYNC)` and retries interrupted errors only. See the
[pinned standard-library source](https://github.com/rust-lang/rust/blob/8bab26f4f68e0e26f0bb7960be334d5b520ea452/library/std/src/sys/fs/unix.rs#L1391-L1402).
The SDK declares the variadic `fcntl` interface and command 51. Apple's
[arm64 ABI documentation](https://developer.apple.com/documentation/apple-silicon/addressing-architectural-differences-in-your-macos-code)
places unnamed arguments on the stack; the original assembly veneer restores
the caller's stack before tail-calling the replacee. The
[Apple interposition declaration](https://raw.githubusercontent.com/apple-oss-distributions/dyld/main/include/mach-o/dyld-interposing.h)
documents the two-pointer section mechanism. That upstream `main` is a primary
reference, not an immutable claim about the host dyld binary.

The helper is original code, with no copied Rust or Apple macro implementation.
Rust sources are MIT/Apache-2.0; referenced Apple headers carry APSL-2.0. The
retained read-only research report records installed source hashes and source
gaps. Qualification is limited to this Apple arm64 host; x86_64, arm64e and
other platforms are not claimed. No portable generic varargs wrapper is used.
