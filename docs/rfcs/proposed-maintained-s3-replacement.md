# EMP-RFC TBD: Qualify a maintained S3 replacement for MinIO

- **Status:** Draft / NOT ACCEPTED; no route selected
- **Authors:** Agent-prepared for human review; accountable sponsor pending designation
- **Created:** 2026-09-12
- **Discussion:** Not opened
- **Supersedes / superseded by:** None

## Summary

Propose selecting `rfc_backed_maintained_s3_replacement` as the route for a separately reviewed SeaweedFS adoption implementation, using the exact SeaweedFS 4.46/grpc-development candidate below as the qualification target. This draft records a concrete candidate and remaining acceptance work. It does not approve that candidate, switch Compose, promise a support architecture, authorize distribution, or complete M0-011. All decision, maintenance and acceptance owners remain pending human designation.

Approval to select this route would establish direction and authorize its bounded implementation scope. Eventual operational/release admission requires the accepted RFC’s evidence, required reviews and frozen security gates independently. A failed candidate may be revised through a reviewed new identity or rejected; route acceptance does not waive its failures.

## Motivation and governance

The current decision is `PENDING_HUMAN_OR_RFC` with null selection. It requires accepted RFC/ownership, immutable identity and license receipt, S3/health/volume/migration equivalence, and a complete zero-actionable ten-image receipt. The validator deliberately rejects non-null selection. Consequently, changing JSON alone cannot constitute adoption. [Decision contract](https://github.com/rohanparmar/engram/blob/e865be7c7142fd577fe3fdddd93b28295f6d36a3/config/grafana-provenance.json#L267-L279), [verifier](https://github.com/rohanparmar/engram/blob/e865be7c7142fd577fe3fdddd93b28295f6d36a3/scripts/verify_grafana_provenance.py#L565-L583).

M0-011 remains TODO; its M0-003/M0-008 dependencies are DONE. Threat modeling, CI auditing and hostile fixtures remain broader obligations than replacing one container. Existing MinIO/security and unrelated license source gaps remain visible. Although the product permits ordinary ADR changes to implementation defaults when semantics remain unchanged, the specific MinIO replacement contract calls for an RFC-backed route. [Task](https://github.com/rohanparmar/engram/blob/e865be7c7142fd577fe3fdddd93b28295f6d36a3/Engram_Agent_Task_Graph_v1.0.yaml#L506-L542), [source gaps](https://github.com/rohanparmar/engram/blob/e865be7c7142fd577fe3fdddd93b28295f6d36a3/config/ci-source-gaps.json#L47-L57).

Maintainers designate domain, security, safety/privacy and compatibility reviewers. A non-conflicted maintainer records the decision and rationale; a locked-decision change additionally needs explicit human approval. An RFC does not itself authorize release. [Governance](https://github.com/rohanparmar/engram/blob/e865be7c7142fd577fe3fdddd93b28295f6d36a3/GOVERNANCE.md#L74-L101). No existing accepted RFC selects this backend; the older external remediation draft and repository RFCs remain unchanged.

## Detailed design and immutable candidate

Use Seaweed source `d997fba1575583a89cf0cc50dc0150642286c86d`, with only go.mod/go.sum changed and 4,025 other tracked inputs unchanged. The grpc version is explicitly prerelease `v1.85.0-dev.0.20260825072537-93e31b48545e`, identifying [maintainer commit 93e31b4](https://github.com/grpc/grpc-go/commit/93e31b48545e2a8aaeb6e06b47fb249f94e6297f). Its [owner advisory](https://github.com/grpc/grpc-go/security/advisories/GHSA-2v4p-qf9q-27wj) and source ancestry support the fix analysis, not full-image clearance. [Seaweed pinned source](https://github.com/seaweedfs/seaweedfs/tree/d997fba1575583a89cf0cc50dc0150642286c86d).

The resolved graph remains 1,160 modules: eight upgrades, no additions/removals/downgrades; rclone unchanged. Patch SHA256 is `00df82400c349e93c571a27d3c05a8c2f934cb598e6ffdf26d26b15e0ef405a0`. Go 1.26.7 cross-compilation on macOS ARM64 targeting Linux ARM64 and module-integrity checks passed. The resulting ELF aarch64 binary was separately exercised in the Linux ARM64 container. Weed binary SHA256 is `0ae9d81347eb19cf9cfd1c49fda80f7e3040100ae6201457cf1c1497369ec392`. One successful build is not reproducibility qualification.

Candidate image identity is `sha256:ef6596f027c59488ad780d9b9ae63381e0800ba741526ed477cd8de50dca6462`, replacing weed and adding license/provenance over official ARM64 image `sha256:cc476c229cb2b7c86401070ed791ec6c5c1f3193b37db5a13f510e770a15dc6c`. The build’s config digest `f812db…` is not the runtime manifest identity: initial scan 10 refused it; inspected identity 11 and scan 12 correct this without rebuilding.

Planned implementation surfaces are the decision/provenance schema and validator above; `config/ci-source-gaps.json`; `versions.lock` source/platform/build pins; `deploy/compose/docker-compose.yml` MinIO service, volume initializer, health/dependency edges and volume declaration; container inventory/runtime/security proofs; and Compose contract/lifecycle tests. Replace MinIO-specific credentials, initialization and health assumptions with reviewed Seaweed equivalents. Use separately named storage; never reuse `minio_data` as Seaweed disk. Stable bucket/key references remain canonical. Endpoint, DNS/TLS trust, credentials and presigner configuration require explicit cutover mapping; do not rewrite retained evidence IDs or treat signed URLs as durable portable locators.

## Compatibility

Preserve authenticated S3 whole-object reads and required writer metadata, exact content bytes/hash/length, canonical locator binding, explicit CA, expiry/signature denial and the current no-redirect/no-retry reader behavior. No Event/Claim schema, authority, retention or generated-client change is proposed. Any discovered semantic incompatibility stops this slice for review. Reader ownership remains in [remote.rs](https://github.com/rohanparmar/engram/blob/e865be7c7142fd577fe3fdddd93b28295f6d36a3/services/hub/src/evidence/remote.rs#L25-L165).

Successful copy does not imply identical cross-backend ETags or last-modified timestamps. The experiment observed matching ETags but later destination modification times. Inventory comparison must use exact object bytes and required metadata, while documenting these storage-generated fields. Consumers that require stronger semantics must be identified before adoption; no silent exception is allowed.

## Security, privacy and safety

Diagnostic scan 12 found zero HIGH/CRITICAL occurrences with no VEX/ignore/version suppression. It is neither an all-severity audit nor the canonical security gate. Trivy executable SHA256 `3122de2c39d6ae433c2355a87508fb18dca637cf7f149e0006b63ddefb0cdc52`, DB SHA256 `1fa7141ab2be96236603b6ccd1f7050075f238afe6fc27900390a87c42783306`, and scan log SHA256 `4d303056712a77caa4fbeb74dcd01a063f6688785f25eaec10177a735681dad8` identify that observation.

Seaweed’s Apache-2.0 root license does not clear the complete image. Root assets for eight changed modules and 252/253 embedded Go modules were retained; Flatbuffers’ parent LICENSE.txt is separate evidence. Ancillary Rust/OS licenses, notices, source/distribution obligations and full-image approval remain open. The development/test allowlist is scope-limited and denies AGPL; it is not blanket server permission. [License policy](https://github.com/rohanparmar/engram/blob/e865be7c7142fd577fe3fdddd93b28295f6d36a3/config/license-policy.json#L1-L31).

Maintenance, security acceptance, license/distribution review and migration acceptance owners are pending designation. No finding is suppressed. No policy exception, consent/retention change or physical dispatch is requested. Optional local risk acceptance would require a separate human-reviewed schema 4 decision, named owner/reviewer and expiry at most 31 days; it cannot grant release permission.

## Validation and observability

The first fixed-dev restart attempt failed: HEAD 200 followed by GET 500 and missing volume lookup; Engram’s reader was not reached. Its cause and permanent data loss were not established. Later independent original/dev readiness cases each passed first read, leader/exact-chunk checks and one unchanged Engram reader/refusal suite after owned crash/replacement. They did not reproduce the earlier failure or observe delayed recovery. Keep all attempts and source identities.

Migration receipt 02 passed in 6.892412083 s, raw log SHA256 `e30fe159e37a7806a14e4858839f80f42076b005b66820fe5c3fa7b4357222f7`: actual authenticated MinIO GET supplied Seaweed PUT bodies for three distinct payloads totaling 908 bytes, including valid 857-byte MCAP. Target bytes/hash/length/content type/user metadata matched, the actual reader passed, and source GET/HEAD/previous presigned targets retained originals unchanged. Cleanup removed only owned resources. This is small unversioned single-part evidence, not production migration or general durability.

Before adoption require controlled integrated startup/readiness and ownership proof, exact-image SBOM/vulnerability/secret/misconfiguration/runtime and full ancillary-license closure, appropriate narrow tests plus fmt/lint/test/compose/docs/security gates, and the complete frozen zero-actionable ten-image receipt with required hosted evidence. Native amd64 is NOT_RUN. Supported architectures are a pending product decision; ARM64 observations do not define an ARM64-only product scope. No native amd64, hosted or reproducible-build success is claimed.

## Migration and rollback

Prepare an explicit source/destination inventory and supported-operation matrix. Design write quiescence or reviewed synchronization, copy through authenticated S3 APIs to separate storage, verify all required content and metadata, and validate current reads before cutover. Versioning, multipart, concurrent writes, IAM, encryption, retention/legal hold and large inventories were not exercised; determine applicability and close gaps before admitting any deployment relying on them.

Retain the original MinIO objects and endpoint for an approved rollback window. Issue endpoint-correct presigned URLs through existing authorization, allowing existing targets only for their lawful lifetime. Rollback restores routing to retained originals; destination-era writes require a separately reviewed reconciliation strategy before cutover. The fixture proves untouched-original rollback only, not reverse synchronization. Deletion, deprecation timing and support window await human approval where required.

## Alternatives and unresolved questions

Keep current MinIO pending a repository-owned patched build or separately approved temporary local risk route. The patched candidate’s diagnostic result does not resolve six source-applicable server findings or AGPL/maintenance obligations. Official Seaweed 4.46 retains its diagnostic grpc HIGH finding. Stable grpc resolution changed additional modules and was stopped before build; RustFS was source research only. None is silently selected.

Pending decisions: sponsor and maintenance owner; required reviewers; prerelease dependency acceptability and upgrade cadence; actual architecture/deployment support; applicable S3 features; migration/cutover/rollback window; license closure; residual-security treatment and release evidence. Missing owners must not be assigned by this draft.

## Decision and portable evidence

**Not recorded:** selection, RFC number, acceptance date, decision-maker, reviewers, human approvals or release admission. Proposed decision is route selection for the exact qualification candidate subject to the obligations above. Configuration remains null until a reviewed accepted decision and corresponding contract implementation exist.

`replacement-rfc-artifact-index.json` binds the original packet filenames, sizes and SHA256s, including build/module/scan corrections, license intake, readiness pair and migration result. Local paths are discovery locations, not artifact identities. Preserve older packets unchanged; historical NOT_RUN statements retain their dates and are superseded only for the exact new bounded observations. This draft is planning evidence, not an executed acceptance receipt.
