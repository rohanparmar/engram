# Private native import client

`engram-native-import-client` is the local Python import-client distribution,
version `0.1.0-dev.0`, requiring Python 3.12, protobuf 7.36.1, blake3 1.0.9 and
cryptography 50.0.1. It is private;
this build does not publish a package or deliver the Homewalk producer bridge.
The installed entry points are `engram-import` (`engram.homewalk_client_cli:main`),
`engram-evidence` (`engram.homewalk_source_evidence_cli:main`) and
`engram-memory` (`engram.homewalk_memory_cli:main`).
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
the exact dependencies to be available in the local uv cache or in a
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
The HUMAN image client also includes the existing canonical signer, closed input
validators and exact `config/event-integrity/draft-m1-002-profile.json` bytes as
`engram/draft-m1-002-profile.json`, permitting isolated use outside the checkout.
It does not introduce another signing algorithm or create enrolled keys.
The same public signer also accepts the exact registered personal BRIDGE
source-verification Event through its existing closed personal validator. See
the archived personal signing contract (`specs/homewalk-demo/v1/native-import-client.md#personal-device-source-and-memory-operations`)
for the exact tuple, public call and separate receiver authorization requirements.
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
installation, installed help entry points and installed status/memory GETs against a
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

For the separately versioned source-only contract, use `source-submit`,
`source-receipt` and `source-status` with a `HomewalkSourceImportRequest` file.
Python exposes `reconcile_source_import` and `get_source_import` explicitly.
These select `/v1/homewalk/source-imports` and `engram.homewalk-source-import/v1`;
the old operations never switch versions automatically. SOURCE_VERIFIED certifies
only the receiving attempt's exact material/consent checks. There are no Entity,
Claim, projection or observation counts in this status response. See the shared
archived source-only contract (`specs/homewalk-demo/v1/native-import-client.md#source-only-import-without-model-input`)
for correlation, startup and remaining semantic limitations.

`engram-evidence metadata` performs a fresh authorized source-only evidence read;
`engram-evidence mcap --output /absolute/private/new-selection.mcap` performs fresh
metadata and separately authorized, hash-correlated selected-byte reads. Both take
`--api`, `--scope`, `--import`, `--event`, `--ordinal` and `--request-sha256`.
Stdin is a closed JSON object containing `memory_capability` and
`evidence_capability`, at most 1024 bytes with a five-second intake deadline.
Capabilities never appear in command arguments or output. The MCAP destination
must be new; publication uses a private mode-0600 temporary file and an atomic
no-replace link. A failed output operation is reported as `OUTPUT_UNAVAILABLE`;
an already published file is not deleted because later stdout failed.

Python exposes `SourceEvidenceReference`, `get_source_evidence_metadata` and
`read_source_evidence` from `engram.homewalk_source_evidence_client`. The last call
returns `SourceEvidence(metadata, mcap_bytes)` after two current owner reads within
one 35-second client deadline. No cached-metadata argument, automatic retry or
whole-file fallback exists. The receiver selects original messages; the SDK
checks bounded transport, exact scope/reference and hashes; the consumer decodes
the media. See the shared archived source evidence contract (`specs/homewalk-demo/v1/native-import-client.md#source-only-selected-evidence`).

`engram-memory query` prints the exact fresh HUMAN teaching query response for
`--object-name` xor `--object-id`. `engram-memory evidence` takes `--object-id`,
`--assertion` and a new absolute `--output`; it freshly requeries, reads metadata
and reads original selected bytes before publishing the private MCAP and printing
the existing teaching item JSON. Both take `--api` and `--scope`. Query stdin is
closed JSON containing only `memory_capability`; evidence stdin also requires
`evidence_capability`. The same bounded private input, typed errors and no-replace
artifact publication apply. No cached result authorizes a later call. See the
shared archived fresh-consumer contract (`specs/homewalk-demo/v1/native-import-client.md#fresh-memory-tool-command`)
for exact tool inputs, output semantics, failure handling and separate acceptance.

The local receiving/v7 candidate adds `engram.homewalk_image_correction_client`
for independently signed HUMAN correction admission, exact correction
consumption, complete history queries and original evidence reads. Its installed
commands are `engram-memory personal-history-query` and
`engram-memory personal-history-evidence`, using the same private stdin rules.
The history result preserves original and correcting HUMAN PROPOSED Claims;
the selected current Claim is testimony. Current authorization is checked on
every invocation. See the archived correction/history contract (`specs/homewalk-demo/v1/native-import-client.md#personal-human-correction-and-complete-history`)
for prerequisites, exact calls, retries, refusal behavior and validation status.

The native identity candidate includes
`engram.homewalk_identity_client.consume_native_identity_review` for an already
admitted HUMAN review reversing an original SAME mapping to UNRESOLVED. Supply
the import/review IDs, the review payload bytes and `previous_mapping_wire`
from the original import receipt. The SDK sends an empty POST and checks the
returned mapping against those expectations. Its immutable `original_wire`
and fresh `.mapping` view preserve the correction receipt. On an unknown
outcome, retry the same IDs and expectations under current authorization.
See the shared archived native identity operation (`specs/homewalk-demo/v1/native-import-client.md#native-identity-review-consumption-implementation-candidate`)
for the supported transition, exact call and remaining acceptance work.
