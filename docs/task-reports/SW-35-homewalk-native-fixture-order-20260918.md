# SW-35 native Homewalk fixture ordering

The corrected full-root run at `d377d8c7` reached two failing native consent
fixture hashes after 3,394.219 seconds (exit 101, ten consent cases passed).
Its metadata records a dirty working tree; this is retained as an observed
failure, not a clean-source pass. A clean-source reproduction confirmed the
same two failures with the workspace's `serde_json/preserve_order` feature.

Four independent Rust test helpers were relying on the map implementation's
iteration order when creating canonical hash preimages. The native consent,
index, manifest and observations contracts require Python sorted compact JSON.
Each helper now calls the existing `Value::sort_all_objects()` before serializing;
index resealing sorts both its self-hash preimage and the final wire document.
Array order, Unicode escaping, numeric tokens, expected hashes and byte-count
assertions are unchanged. No production encoder, consent decision, retained
fixture JSON, protocol, dependency or physical behavior changed.

The source contracts are `specs/homewalk-demo/v1/native-consent-corpus.md`,
`native-index.md`, `native-manifest.md` and `native-observations.md` in that same
directory. This bounded gate repair supports source-v1 SW-35's executed-check
requirement; it does not complete the swarm or Homewalk acceptance campaigns.

## Actual checks

- Original workspace binary: RED, 10 passed / 2 failed, 2.341 seconds.
- Clean `d377d8c7` consent source with `serde_json/preserve_order`: RED, 10 passed /
  2 failed, 34.312 wrapper seconds (1.42 test seconds).
- Consent helper correction: 12 passed, 7.364 wrapper seconds (5.95 test seconds).
- Full core with `alloc,preserve_order,raw_value` and `--no-fail-fast`: RED,
  197.331 seconds. This exposed three additional independent fixture targets:
  index 2 passed / 5 failed, manifest 6 passed / 1 failed / 1 ignored, and
  observations 8 passed / 2 failed. All output is retained.
- Those three corrected targets: PASS, 18.729 wrapper seconds.
- Final complete `engram-core` surface with the same features: **408 passed,
  zero failed, ten explicit original-export/private-input cases ignored**,
  107.369 seconds. This includes 16 passing documentation tests. Ignored names
  and reasons remain in the receipt; none were newly ignored.
- Owning `tests/homewalk_demo/generate_manifest.py --write`: PASS, 0.166 seconds;
  its check: PASS, 0.094 seconds. Exactly three existing hashes among 740 files
  changed. The index test was not inventoried; no new inventory was invented.
- Four-test Rustfmt check: PASS, 0.136 seconds. Strict Clippy with the same
  feature set and `-D warnings`: PASS, 13.280 seconds.

The full core command is `cargo test --offline --locked -p engram-core --features serde_json/alloc,serde_json/preserve_order,serde_json/raw_value --no-fail-fast`
through the repository's pinned mise wrapper. This feature set reproduces the
observed workspace map behavior while retaining the existing float-roundtrip
feature. An owned APFS copy of the quiescent target supplied build artifacts;
no running runtime artifact was replaced.

`tests/homewalk_demo/evidence/native-fixture-order/receipt.json` binds final
source, the exact test diff, commands, raw/compressed logs, source metadata and
owning-manifest delta. Original text was secret-scanned before compression;
all raw and stored hashes and lengths were verified. Per-command metadata pins
consent source; the packet additionally pins all four final helpers and the
manifest. It does not claim a complete before/after source inventory. All
post-edit checks are recorded as dirty source, with exact final diff retained.

Final integrated `just fmt`, `just lint` and `just test` remain the coordinator's
next gates. This core pass does not retroactively upgrade any earlier full-root
failure. Independent Standards and Spec review are requested on the frozen
commit. No task is marked DONE, no LIVE/provider call or operative activation
occurred, and no acceptance criterion or test assertion was weakened.
