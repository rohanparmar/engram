Standards review — no material finding.

Fixed base 2e7d33b2829ef2be18523e7119d8dd281404f69b; head
282a218ea5a03fbe5391e54bcbce68065e432231. Reviewed the nonempty
`git diff 2e7d33b2...282a218e` and its single DCO-signed commit, read-only.
I did not author this correction. No builds/tests or external app access.

The existing canonical helper clones its bounded JSON value, recursively sorts
objects, and serializes through the existing serde_json implementation. Array
order, scalar representation, raw-document hash checks, source/projector
pairing, admission rules and existing error types remain intact. The change
restores canonical ordering independently of the workspace preserve_order
feature. It uses the installed library operation rather than a second serializer;
no material smell from the required baseline applies.

This follows CONTRIBUTING.md's one-objective and invariant-preservation rules
(lines 24–33), existing-dependency preference (94–100), and AGENTS.md's smallest
complete change/provenance requirements. No schema, generated bindings,
dependency pin, fixture, policy, consent rule or physical path changes are present.

I verified the packet SHA-256
af985d03a350b2f9ff428d8ba07ff4f78ecc953fedb88b15e33f45cc9dddad52,
all 69 manifest-listed entries, and the final source preimage against the fixed
commit. Receipts retain the actual original-publication red, sorted green,
original HTTP green, five unchanged public material tests including wrong-pair
and resealed-input negatives, Rust formatting and Hub Clippy. The observed
Cargo feature tree supports the stated preserve_order cause. Original failure
and diagnostic attempts remain retained.

Evidence limits are stated honestly: intermediate probes 03/04 lack separate
source preimages; the HTTP green predates only the explanatory comment. Final
material checks use the final code. Root tests were not rerun under the explicit
bounded assignment, and the prior root FAIL is not relabeled PASS. Catalog
reconciliation and integrated checks remain coordinator responsibilities, not
runtime defects in this correction. No acceptance or LIVE claim is inferred.
