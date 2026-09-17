# Native report quota recovery

The driver now reserves a newly created report file and its full byte budget
before writing or synchronizing it. A failed write or sync can leave that file
behind; it remains charged during recovery. Reopening recounts actual retained
bytes. This conservatively reserves space after a partial write and leaves
existing signed-Event admission and original-execution reconciliation intact.

Independent Standards review of `4832feee` identified this quota-accounting
defect. The actual HTTP/PostgreSQL/MuJoCo regression opened a journal containing
4,095 files, then injected one directory-sync EIO after the complete 535-byte
report Event had been written. The original implementation subsequently grew
to 4,097 files despite its 4,096-file limit. After the correction, the same
public recovery path stays at 4,096 and refuses the next new file with
`ResponseBudgetExceeded`. Both runs admitted byte-identical original signed
Event bytes after the one-shot fault. Public native cancellation supplied the
later reports; no replacement command or model result was introduced.

The reproducible controlled case is `python tests/swarm/g1/run.py --http-quota`
inside the managed locked environment. It builds the test-only arm64 macOS
interposer and sets the Cargo runner immediately before the actual test binary.
Injection requires the exact owned directory, process, private marker and
nonempty report; other calls forward. This is deliberately injected EIO,
not evidence of a physical storage failure. The
[separate interposer qualification](https://github.com/rohanparmar/engram/blob/8e26219e7e79949593628f97f9aa74a9df5160fb/tests/swarm/g1/native-sync-fault-qualification.md)
records forwarding and negative cases.

The intended red failed in 16.952 seconds. The first corrected run passed in
13.765 seconds; the final packaged command passed all four cases in 14.982
seconds. The normal `--http` command, including real database refusal/reopen
and native checkpoint failure, passed all four cases in 14.243 seconds.
Integrated Inspector all-target Clippy passed in 6.335 seconds, scoped Rust
format checking in 0.077 seconds and Python lint in 0.083 seconds. A missing
previously cached database image and both earlier lint failures are retained.
The observed replacement cached image is pinned by its exact SHA in the run
receipts; no image was downloaded by these commands.

The [705-entry evidence packet](evidence/native-quota-20260917.tar.gz), SHA256
`1305e2b8c5c7fd9cfe89e0e1b45c511a665651917932d62f00fc498c03db0901`,
contains all command receipts, failure and recovery artifacts, thirteen final
source copies, original review findings and both independent Python-bootstrap
reviews. Every entry was reopened; eight actual private transport credentials
were checked absent in raw, hexadecimal and base64 form. Private native
journals are excluded. The file limit was fault-tested; the corresponding
64-MiB reservation uses the same correction but was not separately exhausted.

Python native bootstrap and the mission candidate/provisioning module are now
integrated on this runtime branch. Exporting the latter required six
`must_use` attributes, with no behavior change. The mission-bootstrap test-child
lifecycle finding is corrected by `d2b60291`. Independent
[quota Standards closure](evidence/runtime-reviewed-20260917/engram-native-driver-439e5ef6-standards-closure.md)
and both
[bootstrap Standards](evidence/runtime-reviewed-20260917/engram-mission-bootstrap-d2b60291-standards-closure.md)
and [Spec closure](evidence/runtime-reviewed-20260917/engram-bootstrap-d2b60291-spec-closure.md)
are retained. Combined root checks remain pending. The merged `0d9013de` root format and
lint checks passed; its full test stopped after 763.228 seconds at an unrelated
consent-fixture hash mismatch, whose reconciliation is separate. No operative
policy, LIVE time, completed G1 or full campaign acceptance is claimed.
