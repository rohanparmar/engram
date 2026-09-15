# Private native import client

`engram-native-import-client` is the local Python import-client distribution,
version `0.1.0-dev.0`, requiring Python 3.12 and protobuf 7.36.1. It is private;
this build does not publish a package or deliver the Homewalk producer bridge.
The installed entry point is `engram-import` (`engram.homewalk_client_cli:main`).
Consult the client command help and the bounded native import contract for its
operations and credential input rules. Retrieval or an import receipt never
grants execution authority or positive native qualification.

From the checkout, with the repository's pinned uv 0.12.1 already installed:

```sh
python3 scripts/build_native_import_client.py --output /tmp/engram-import-package
```

The destination must be new and outside the checkout. The script stages selected
canonical sources byte-for-byte into `source/src/engram`, then runs standard
`uv build --offline` to create wheel and sdist under `dist`. Pass `--uv` with the
pinned binary's absolute path when it is not on PATH. No backend is implemented
here, no `PYTHONPATH` is needed, and no generated source or workspace dependency
file is modified. Rebuild the self-contained sdist with pinned `uv build --offline`
from its extracted project directory. Offline installation additionally requires
the exact protobuf dependency to be available in the local uv cache or in a
wheelhouse whose original wheel matches the canonical `uv.lock` hash. For example:

```sh
uv venv --offline --python 3.12 /tmp/engram-import-venv
uv pip install --offline --python /tmp/engram-import-venv/bin/python \
  /tmp/engram-import-package/dist/engram_native_import_client-0.1.0.dev0-py3-none-any.whl
/tmp/engram-import-venv/bin/engram-import --help
```

Supply `--find-links /path/to/verified-wheelhouse` to the install command if the
registry cache is incomplete. Do not copy installed packages or edit cache metadata.
The build never downloads dependencies. Preparing a missing locked wheel is a
separate setup operation, with its source URL and exact hash recorded.

The package includes the canonical `engram` initializer/version helper, import
client/CLI and their Homewalk protobuf helpers, generated protobuf messages/types,
and root LICENSE/NOTICE. It excludes gRPC stubs and their unrelated runtime.
`engram/native_import_provenance.json` records the source Git commit, sampled dirty
state, exact source/destination map, sizes and SHA-256 hashes. These describe the
packaged bytes; a dirty-source build is not a release attestation. Canonical files
remain maintained in their original locations, not in this packaging template.

Package build, isolated installation and public-client behavior require separate
acceptance evidence. A successful build alone does not establish network behavior,
current consent, retries/restart, real Homewalk capture or full R1 completion.

The package test's fast path checks source staging and destination refusal.
`ENGRAM_NATIVE_IMPORT_PACKAGE_INTEGRATION=1 python3 tests/native_import_package.py`
additionally qualifies the offline build, self-contained sdist rebuild, isolated
installation, installed help entry point and one installed status GET against a
synthetic loopback HTTP peer from outside the checkout. This proves that bounded
package/network composition; configured Hub owner, process/database restart and
real-site acceptance require their separate cases. Use pinned Python 3.12/uv 0.12.1;
`ENGRAM_NATIVE_IMPORT_UV` can name the uv binary and
`ENGRAM_NATIVE_IMPORT_WHEELHOUSE` can name a preverified wheelhouse.

For readable retained progress, use `engram-import status` with the same arguments
and capability stdin as `receipt`. It issues one validated GET and prints JSON
with canonical phase, decimal-string revision, import ID, direct effect counts
and typed failure fields. REVIEW_PENDING is not complete/qualified memory, and a
historical receipt does not grant MemoryRead authority. Existing submit/receipt
binary output remains unchanged; no polling or automatic retry is added.

Before offline qualification on a fresh supported CPython 3.12 host, prepare the
native protobuf wheel directly from the canonical lock:

```sh
./scripts/mise.sh exec -- python scripts/prepare_native_import_wheelhouse.py --output .cache/native-import-wheelhouse
export ENGRAM_NATIVE_IMPORT_WHEELHOUSE="$PWD/.cache/native-import-wheelhouse"
```

This setup may download only the selected locked native wheel. It verifies its
size and SHA256 before storing it; `--offline` verifies an existing wheelhouse.
Corrupt cached files are refused, not replaced. Offline build/install tests stay
offline and use the existing wheelhouse environment variable. No installed
package or resolver-cache metadata is copied, and no pure-Python wheel fallback
is selected. Supported native setup hosts are macOS arm64/x86_64 and glibc Linux
aarch64/x86_64; this does not extend product hardware qualification.
