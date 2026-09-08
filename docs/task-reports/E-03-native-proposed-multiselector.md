# E-03 native proposed Claims — disjoint-selector evidence followup

Fixed base `0226f9a4855c2b7b06267640556fc46969845dc8`, branch
`task/E-03-native-proposed-claims`. The coordinator assigned this bounded
followup after independent Standards/Spec review. It addresses the required
extra-selector source-opening, byte-budget and rollback evidence gap; it does
not reinterpret the first checkpoint as complete E-03/E-04/E-05 acceptance.
The original 77-receipt evidence and its archive remain sealed and unchanged.

## Requirement delta and compatibility

Original E-03 I2/I3/A2/A3 require canonical proposals, staged retries and evidence
before projection; E-04 preserves original source/identity lineage. C-02 requires
independent Rust/Python compatibility vectors. The exact rows remain in
`docs/campaigns/persistent-memory/sources/DEMO_TASKS.jsonl`; canonical M2-002
append-only Claims and M2-010 reviewed identity semantics remain unchanged.

- **Implemented and tested:** an additive independently generated synthetic
  fixture has two distinct signed CAPTURE Events selecting `[0,1)` and `[1,2)`
  from the same genuine manifest MCAP. Signed source/candidate/assessment/review
  tuples include both selectors; the BRIDGE identity binds only the first.
  Public canonical readback checks the real MODEL Claim and both independently
  pinned DERIVED_FROM Edge IDs, including exact retry without extra effects.
- **Tested resource and denial boundary:** independent total 45,612 bytes
  includes the extra 857-byte MCAP reopening. Exact budget succeeds; one byte
  below refuses before mapping I/O. Missing extra original yields retryable
  EVIDENCE_PENDING. Hash tampering yields terminal QUARANTINED even after repair.
  Extra-source policy denial rolls back the already normalized parent segment;
  post-effect denial rolls back the Claim, both Edges and mapping/identity effects.
  Supplementary read-only inventories verify zero Object/Segment orphans.
- **Still partial / NOT_RUN here:** Claim-enabled whole-owner/process restart,
  interruption at every stage, native correction/reversal and compensating
  reprojection, positive E-05 qualification and independent-root acceptance.
  Existing real generic projection refusal is preserved, not positive validation.
  Two selectors of one MCAP never become two independent evidence roots.

Production behavior is byte-identical to the base; the only production diff is
the corrected mapping-effects module heading, which now acknowledges optional
Claim composition. Test fixture setup admits/indexes only explicitly selected
members and retains original single-member defaults. Named review-decision enums
replace raw numeric matching without removing assertions. No dependency, source
policy, native role, receiving applicability/privacy rule, proto, generated
binding, migration, schema snapshot, source bundle or task status changes.

The receiver contract documents the new overlay and per-read budget at
`specs/homewalk-demo/v1/native-proposed-claims.md`.
Homewalk must consume the existing `engram.native-proposed-normal-location/v1`
profile hash `d482a28ea6d0f722b989453c6fb32fda036148db28c43491729884eb3380fbdb`
plus overlay hash `f538b2666baa8a5e3d4a544ec512b7c1129475dda80f1b49926ca9b59dad17aa`
and the coordinator's pinned descriptor/handoff. Local Rust/Python agreement is
not cross-repository acceptance. The synthetic fixture derives from existing
repository-authored bytes through standard-library Python; no foreign native
example, personal data, model weights or new licensed dependency is copied.

## Exact verification evidence

All new attempts are in `/tmp/engram-native-multiselector-evidence.ZQk5zy`.
Each receipt retains exact argv/environment, HEAD/status, tracked patch SHA,
untracked file hashes, original output, exit code and timestamps. These are
development checks until a separately identified clean checkpoint is recorded.

Receipt02 is a real public fixture-wiring RED (only the first member was admitted),
not an invented runtime defect. Receipt04 passes after explicitly admitting both.
Receipts03/05 preserve compile mistakes. Receipt10 preserves the initially wrong
test expectation that hash tampering was pending; the existing typed contract
correctly quarantines it, verified in receipt11. Receipt12 preserves two Python
oracle mistakes (fixture key location and eight-byte framing), corrected in14/19.

Controlled regression probes prove sensitivity to the exact reviewed branch:
receipt15 deliberately skips the extra budget charge and the one-byte-below
test fails because import wrongly succeeds; receipt16 passes with the original
charge restored. Receipt17 deliberately normalizes only the parent and the real
two-Edge import fails AccessDenied; receipt18 passes after restoration. These are
temporary test-sensitivity mutations, not baseline production bugs or delivered
changes. The restored native mapping file SHA is
`91d626a43207dda8e6b60eb31f6418133ba265b1bf5da6a681878138938895d5`.

Seven actual PostgreSQL cases pass individually in receipts04/06/07/08/09/11/13;
each reports one passed, zero ignored with real PostgreSQL 18.4, all 37 migrations,
scoped NO-BYPASS-RLS importing role and explicit owner READ COMMITTED despite
ambient REPEATABLE READ. Receipt19 passes four independent Python tests.
Receipt20 passes `just fmt`; receipts21/22 preserve test-helper length and exhaustive
enum Clippy findings before their minimal correction. Receipt24 passes strict
workspace/all-target Clippy. Receipt38 retains a strict documentation-link failure
before correcting the reference to a repository path outside the documentation tree.
Final receipts25–31 rerun all seven new PostgreSQL cases PASS on the final code.
Receipts32–37 and42 pass seven existing actual PostgreSQL regressions: original
one-selector Claim, actual generic projection refusal, default CONFIRM_NEW,
REJECT, UNRESOLVED, native MCAP retry/reopen and real HUMAN SAME. Receipt39 passes
all nine old/new Python compatibility tests; receipt40 reproduces the exact new
fixture. Receipt41 `just lint`, receipt43 `just fmt`, and receipt44 protected
source/contract/fixture comparison all PASS. The final matrix is fourteen actual
PostgreSQL cases, not fourteen skipped declarations. Separately recorded clean
fixed-checkpoint checks, original outputs and identity are in the delivery archive.

Shared PostgreSQL registration, canonical manifest/handoff regeneration, fresh
two-axis review, clean integrated `just test` and explicit persistence are
coordinator-owned and **NOT_RUN by this author**. No skipped gate is claimed green.
