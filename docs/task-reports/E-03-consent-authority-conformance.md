# E-03/C-02 intrinsic authority conformance

Bounded Spec-review correction from implementation
`1bcccf6ab5a770efbe6eaddc9910e55b3d63092c`; canonical campaign statuses remain
unchanged. The reviewed mismatch was between the closed receiving schema and
enrollment of a valid native participant corpus containing no consent/revocation
records. Existing comparison-only validation accidentally accepted unknown
authority basis, unknown attestation method and malformed native authority ID
when matching verifier bytes carried the same invalid values.

## Public-seam correction

The generator now retains separate empty-baseline fixtures; original default,
negative, lifecycle, native and composed fixture bytes are unchanged. Each case
rebuilds the complete native corpus, baseline coverage hash and verifier
delegation, then independently signs the exact enrollment bytes. PostgreSQL setup
admits all four exact EvidenceObject Events with their installed enrollment,
participant and verifier source keys. These are not stale-hash or invalid-signature
shortcuts.

The Hub now calls the same native authority identity validator used by native
consent/revocation records. Its closed vocabulary, scoped-ID and SELF/representative
relationship checks were extracted without changing native accepted/rejected
semantics or hash material. The public helper returns consistency only, not a
verified authority or protected-use permit. The valid empty baseline still
enrolls, while current-use checking still denies it.

## Retained development evidence

Exact outputs and command/UTC/revision/status/changed-source/log SHA-256 receipts:
`/tmp/engram-consent-schema-evidence.SzwxAy/`. These development checks do not
replace root's clean fixed combined gates or independent two-axis review.

- `02-empty-valid-before`: one actual PostgreSQL positive passed on unchanged
  production; no current use was granted.
- `03-empty-basis-red`, `04-empty-method-red`, `05-empty-authority-red`: each
  actually ran one test and failed because enrollment returned
  `Ok(ConsentJournalHead(REDACTED))` instead of `Err(InvalidCommand)`.
- `06-empty-basis-green`, `07-empty-method-green`, `08-empty-authority-green`:
  each actual PostgreSQL regression passed after the intrinsic validation fix.
- `09-empty-valid-after`: one actual PostgreSQL positive passed; current use
  remained denied.
- `10-python-conformance`: two tests passed, independently verifying original
  command signatures, exact baseline hashes, closed enrollment/delegation shapes,
  generator equality and preservation of the original default fixture.
- `11-native-corpus-tests`: all 12 native Rust tests passed, including the new
  public intrinsic validator matrix and existing full corpus/hash/endpoint tests.
- `12-format`: repository `just fmt` passed.
- `13-scoped-clippy`: failed on three pre-existing missing terminal semicolons
  and the race-test documentation's missing `PostgreSQL` backticks. The minimal
  style corrections are included, without behavior changes or suppressions.
- `14-receiver-regression`: one original public PostgreSQL receiver test passed,
  including nonempty native corpus, retries, revised binding and withdrawal.
- `15-fixtures-check`: the canonical generator's exact-byte check passed.
- `16-core-strict-clippy` and `18-hub-strict-clippy`: both library and affected
  public test targets passed with `-D warnings` after the four style corrections.
- `17-python-formatted`: both Python tests passed after repository formatting.
- `19-manifest-regenerate` is a mislabeled failed *check*: the generator defaults
  to check-only, and correctly found pending manifest refresh. It is not a runtime
  defect or the security reproduction. Subsequent receipts retain the explicit
  `--write` regeneration and verification.

Required shared-gate names (registration is owned by root):
`current_consent_empty_baseline`,
`current_consent_empty_baseline_unknown_basis`,
`current_consent_empty_baseline_unknown_method`,
`current_consent_empty_baseline_malformed_authority`.

Root owns the combined clean `just fmt`, `just lint`,
`just test` and explicit persistence gate after integration; full lint/test and
persistence are NOT_RUN in this bounded author lane. Homewalk adoption, Swift,
device/native authority qualification, protocol release and cross-repository
acceptance remain NOT_RUN. No migration, policy, retention, original source hash,
production deployment or task status changes are included.
