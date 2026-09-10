# E-05 integrated schema-version test correction

Base: `a7d5353791de4787249bcf8d3da817b73c150025`.

The recovered integration candidate includes migration0039 (capability-revocation
insertion exclusion), its immutable manifest entry and schema metadata39. Its
Python CLI contract still pinned38. Change that single assertion to39; no runtime,
migration, policy, generated binding or qualification behavior changes.

The existing static contract independently checks metadata against the contiguous
immutable migration manifest. The existing CLI test checks actual public output.
Keeping its explicit schema pin avoids replacing the assertion with the same
metadata lookup under test.

Observed RED: the full `just test` at base fails exactly at
`RuntimeVersionContracts.test_source_cli_reports_complete_deterministic_json`,
with `39 != 38`. The preceding eleven-test run had ten passes and one failure.
Observed GREEN after the assertion correction: managed `python
tests/version_contracts.py` passes all11 tests in17.606seconds, including the
migration-manifest contract and actual CLI deterministic JSON.

Raw original full-gate outputs/receipts are retained outside the tested tree at
`/Users/rohanparmar/Desktop/engram-integrated-evidence/2026-09-10-a7d5353/`
under `retry-local-mise-cache/06-test.log` and its JSON receipt. The earlier
missing local pinned-mise cache was corrected without changing source; the
subsequent CI fixture selftest passed all4 tests. These narrow results do not
claim a passing combined suite, campaign acceptance, or hardware qualification.
Required combined gates and incremental review follow this signed commit.
