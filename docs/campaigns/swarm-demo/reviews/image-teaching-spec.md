# Spec review — canonical image-source correction

Fixed base: `2e7d33b2829ef2be18523e7119d8dd281404f69b`.
Fixed head: `282a218ea5a03fbe5391e54bcbce68065e432231` (one commit).
Reviewed with `git diff 2e7d33b2...282a218e`; read-only Git objects and retained
artifacts, with no builds, tests or external application execution.

No confirmed Spec defect or unrequested scope in this bounded correction.

`specs/homewalk-demo/v1/native-material.md` requires: “Match every role's exact
raw SHA-256 and byte count, not just JSON identities.” The receiving index
contract additionally “requires canonical JSON equality” and says “input is
never normalized.” The existing `canonical()` helper now recursively sorts a
clone before serialization. Its callers still compare the resulting bytes to
the untouched originals, or compare the derived hash to the original manifest.
This restores the earlier sorted-map behavior despite unified `preserve_order`;
it does not rewrite inputs, remove source checks or substitute expected hashes.
The pinned [serde_json 1.0.151 implementation](https://github.com/serde-rs/json/blob/v1.0.151/src/value/mod.rs#L838)
sorts object keys recursively while retaining array order and scalar values.

The original public material test keeps its exact producer/projector pairing
and wrong-pair rejection; the original HTTP assertion is restored unchanged.
Verified all 69 archive entries, 14 command receipt stream hashes, 31 unchanged
input identities against both commits, and the final helper source hash.
Receipts retain the actual public red, sorting green, original HTTP green and
five material cases with zero ignored. HTTP evidence precedes only the final
comment; the complete material target uses final source.

Missing/partial acceptance is accurately stated: this is an internal foundational
regression with synthetic receiving authority, not participant consent, LIVE,
external app or joint campaign acceptance. Intermediate diagnostic decoder
probes lack separate source preimages and are explicitly not the final proof.
Root failure remains recorded; whole-root rerun and derived catalog integration
are coordinator work. No acceptance threshold or protected invariant was relaxed.
