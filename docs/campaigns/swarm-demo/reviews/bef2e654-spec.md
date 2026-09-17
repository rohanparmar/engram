# Consent fixture reconciliation — Spec review

Read-only fixed `git diff 0d9013deb479441670e7c4ffbc332da53181210f...bef2e65470cafd95890f5e1ce24c6fa5f0e4b90c`; exactly `f7eafe81` and `bef2e654`. No tests, builds or repository edits performed.

**No confirmed Spec defect or unrequested scope expansion.**

SW-00 requires “Original task graphs, old specification hashes and fixture behavior preserved.” The 44-line fixture delta restores the independent ASCII oracle's existing sorted-key preimage under `serde_json/preserve_order`: sorting affects only a cloned value before hashing (`current_consent_original_fixture.rs:221–240`). The production native encoder already sorts object keys; its decoder, hash checks and historical corpus remain unchanged. The new order-permutation regression checks both hashes, invokes the actual native decoder and preserves original historical bytes. This corrects an internal synthetic test under the authorized post-merge reconciliation; it changes no consent policy, permission or external application.

BUILD_PLAN.md:69 assigns “manifest/lock changes” to the coordinator. The generated catalog changes exactly one digest among all 740 existing paths, with unchanged non-file metadata. I independently hashed every current catalog file. The original protected manifest, original fixture copy, previous catalog and previous receipt match their retained bytes; the other **643** protected source files match their original pins. `scope_guard.py:17–22,110–118` permits only the explicit corrected fixture hash, while the pinned full catalog transition still checks actual changed-file digests. The added tamper case rejects a further fixture edit; no general exemption is introduced.

Verified all 94 source/root-packet entries and 37 metadata-packet entries against their manifests, including final source copies. Retained evidence supports the actual insertion-order red/green, original PostgreSQL case, scope refusal then acceptance, and nine foundation cases. Earlier root failures/interruption and unsupported generator `--check` remain visible.

**Partial validation:** SW-35 requires “Run narrow actual suites, then exact root fmt/lint/test.” Documentation correctly leaves the reconciled full-root run and remaining tail pending. Narrow passes do not establish root success, LIVE G1 or campaign completion.
