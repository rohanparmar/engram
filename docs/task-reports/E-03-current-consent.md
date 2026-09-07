# E-03/E-17 current-consent receiver development checkpoint

Base: `05e86e7e490402236ea739ab2c1e11065d24e460`; branch:
`task/E-03-current-consent`. This is an explicitly requested unfinished parallel
integration checkpoint, not completed task acceptance. Canonical statuses,
recovered originals, baseline hashes and existing native semantics are unchanged.

Implemented and observed: closed installed key profile; real signed enrollment
with exact retained canonical Event/EvidenceObject source verification; separate
opt-in receiver credential; forced-RLS append-only enrollment/head/source/baseline
storage in additive migration 0036; exact retry and changed-signature rejection;
independent Python framed-head oracle; short READ COMMITTED pre-I/O check against
the enrolled original manifest and cumulative native state. Installing a profile
does not enroll any authority. Local positive setup is explicitly synthetic.

Not complete: authenticated cumulative append, revised-manifest binding,
suspension, deletion-outbox lifecycle tests, hardened transaction-bound bridge
Rust consumer, actual effects callback/final check, complete schemas, negative
and concurrency matrix, Clippy cleanup and independent review. The settled
internal final-check API explicitly returns `AuthorityUnavailable` for every
call. No importer may treat enrollment or pre-I/O success as an effects permit.
The migration contains the bridge skeleton; it is not qualified by the first
tracer. Root owns actual integration and independent review.

## Exact observed development evidence

Full outputs and command/exit/time/hash receipts are retained at
`/tmp/engram-current-consent-evidence.4ZckAX`:

- `01-profile-red`: genuine positive against deny-all stub, FAILED; then
  `02-profile-green`: one public profile test PASS.
- `03`, `05`: Docker named-tag resolution failed before tests. The existing
  exact cached image ID was independently inspectable; no version was changed.
- `04`: test-fixture compile error; `06`: temporary database bootstrap error.
  Neither is claimed as a behavioral RED.
- `07-enrollment-red-bootstrap`: all migrations applied, actual source Events
  admitted, public enrollment stub denied expected positive, FAILED.
- `08-enrollment-green`: same real PostgreSQL enrollment tracer PASS.
- `09-before-io-red`: enrollment/retry/signature controls passed; pre-I/O stub
  denied expected positive, FAILED.
- `10-before-io-green`: same pre-I/O tracer PASS, 9.46 seconds; full stream SHA-256
  `f169e36212fa2444581b162fd398b3c65697cb28ebd1fbabc97577038b699043`.
- `12-checkpoint-generator`: standalone fixtures unchanged, PASS.
- `13-checkpoint-pg`: enrollment/pre-I/O tracer after adding shared-policy test
  helper, PASS; 10.67 seconds, stream SHA-256
  `89942aa8d0b128389fb45c4a9a3fc4e850bd951df18dcff909c63aa7d1b5e163`.
- `14-checkpoint-fmt`: `just fmt` PASS, 5.75 seconds.

The dedicated runner uses PostgreSQL 18.4 from the existing exact cached image
`sha256:804c14567e136b89201a12a01b6dc7027d964f1a05d3f0e1857a057676b88ec3`,
starts one owned disposable container and retains its lifecycle logs. It removes
only that container. No root full/persistence gate was run in parallel.

Full `just lint`, `just test`, combined persistence, real/native authority
delegation, Homewalk adoption, remote completeness and legal/erasure acceptance
are NOT_RUN by this lane. Narrow Clippy and the remaining matrix are pending.
Existing locked Ed25519 3.0.0 is moved from Hub dev to production dependency;
no dependency version changes. Exact root/fuzz resolution evidence and final
portable archive will accompany the completed slice.

## Parallel integration fixture seam

`generate_current_consent.vectors(profile_wire, material_builder=None)` invokes
the optional callback only after exact participant attestation, verifier receipt
and native corpus hashes exist. The callback receives a deep copy of
`{'corpus': corpus, 'request': native_EXPORT_request}` and returns exact complete
native manifest bytes. Enrollment and coverage then bind that actual raw hash.
Standalone fixture output is unchanged without the callback. This avoids
pretending placeholder native authority hashes have actual preimages.

The public test helper `receiver_with(profile_wire, vectors)` admits all exact
source documents through the canonical signed Event ledger and opens the actual
receiver; the caller must invoke real enrollment. It is not production setup.

Primary native pin remains `fceb11b0879f276d4a7094dfaada74a9c7df1810`;
`specs/homewalk-demo/v1/current-consent-owner.md` defines Engram's new receiving
protocol obligations. Homewalk must consume the eventual exact reviewed revision
and synchronously deliver withdrawals before acknowledging them. No actual
cross-repository implementation or native code execution is claimed here.
