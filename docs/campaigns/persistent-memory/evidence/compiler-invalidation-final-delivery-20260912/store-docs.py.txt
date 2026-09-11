from pathlib import Path
import hashlib
import json
import shutil
import subprocess

root = Path('/Users/rohanparmar/Desktop/engram-compiler-invalidation-20260912')
working = Path('/tmp/engram-compiler-invalidation-20260912')
out = Path(__file__).parent
def git(*args):
    return subprocess.check_output(['git',*args],cwd=root)
assert not git('status','--porcelain')
stem = 'engram-compiler-invalidation-validation-20260912'
manifest = json.loads((out/(stem+'.manifest.json')).read_text())
assert git('rev-parse','HEAD').decode().strip()==manifest['documentation_integration']
archive = (out/(stem+'.tar.gz')).read_bytes()
assert len(archive)==manifest['archive_bytes']<=5*1024*1024
assert hashlib.sha256(archive).hexdigest()==manifest['archive_sha256']
destination = root/'docs/campaigns/persistent-memory/evidence'
for suffix in ['.tar.gz','.manifest.json']:
    target = destination/(stem+suffix)
    assert not target.exists()
    shutil.copyfile(out/(stem+suffix),target)
dispositions = json.loads((working/'full14-dispositions.json').read_text())
gates = {name:json.loads((working/(name+'.json')).read_text()) for name in ['12-fmt','13-lint','14-full']}
report = root/'docs/task-reports/M6-007-compiler-result-invalidation-20260912.md'
old = report.read_bytes()
title,rest = old.split(b'\n',1)
intro = f'''

## Read first: final bounded validation

The compiler input/result lifecycle correction passed six focused Node tests,
the actual synthetic-fixture browser check, and all three required root gates on
clean unchanged `7daad1cfd03495d5baf638a0ddabbdd87a87bfbd`. The browser DOM log is
the direct clearing proof; the screenshot captures only its viewport. Full14
records {dispositions['selected_acceptance_counts']['site-ledger']} site-ledger and
{dispositions['selected_acceptance_counts']['projection-guard']} projection-guard
selected cases with named nonignored successes. Its {dispositions['ordinary_ignored_count']}
ordinary ignored declarations and {dispositions['raw_skip_match_count']} raw skip-pattern
matches are separate populations; raw matches include summaries/diagnostics.

The [validation archive](../campaigns/persistent-memory/evidence/{stem}.tar.gz)
and [member manifest](../campaigns/persistent-memory/evidence/{stem}.manifest.json)
retain the original failures, exact source bodies, reviews, browser evidence,
setup and final gates. Earlier pending statements below are historical checkpoints.
Final archive/delivery reviews and stored-tree checks accompany the delivery successor.
No native observation, source qualification, authority, full M6-007/E-08/IP-M07/R1,
hardware or hosted acceptance is inferred.
'''.encode()
report.write_bytes(title+b'\n'+intro+rest)
with report.open('a') as f:
    f.write('\n\n## Final gates and delivered prerequisite integration\n\n')
    f.write('| Gate | Result | Runner seconds | Raw log SHA256 |\n|---|---|---:|---|\n')
    for label,target in [('12-fmt','just fmt'),('13-lint','just lint'),('14-full','just test')]:
        r=gates[label]
        f.write(f"|{label} `{target}`|PASS|{r['elapsed_seconds']:.9f}|`{r['log_sha256']}`|\n")
    f.write(f'''
Full14 explicitly unsets the database-image override, reaches four-language
conformance, property verification and Foundation completion. No additional explicit
persistence suite was run for this presentation-only change; predecessor cold-client
persistence40's seven passes remain separate evidence on ef74630.

Delivered import/status/restart PR217 at
`e865be7c7142fd577fe3fdddd93b28295f6d36a3` is integrated after testing. The clean
documentation integration is `{manifest['documentation_integration']}`. Retained
merge stages and deterministic resolution preserve the complete delivered ledger
plus the exact 643-byte UI append. Product, test, configuration and contract bytes
remain identical to tested 7daad1c; the contribution over delivered main remains
the two UI files, this report and ledger. Generated manifest remains the same
412-entry corpus verified in06/07. No broad runtime rerun is assigned to a
documentation/evidence-only successor.

PREP-SPEC-01 identified that post-merge snapshots would recopy six predecessor
archive parts. This was a source-review finding before execution, not a runtime
failure. Original scripts/review remain retained; corrected recording hashes exact
delivered parts and references their bodies. The assembler independently checks
known path/digest/length before omitting any loose predecessor part. No unrelated
body is excluded. Both corrective review and actual member readback are retained.

Archive: {manifest['archive_bytes']} bytes, SHA256 `{manifest['archive_sha256']}`;
{len(manifest['members'])} regular members, {manifest['receipt_pairs']} matching
receipt/log pairs and {manifest['source_references']} indexed source references
with zero indexed body gaps. This does not erase incomplete intermediate02/03
snapshots or manufacture a raw browser-setup failure receipt. The incremental
tested-source bundle requires ef74630 ancestry, retained by the referenced cold-client
archive; that parent archive is not recopied. Canonical high-confidence text rules
were applied separately to UTF8 archive members, with binary scope explicit.

GitHub Actions and all eight repository-owned workflows were observed disabled
at this checkpoint. No hosted result is claimed; no workflow or policy was changed.
''')
assert report.read_bytes().startswith(title+b'\n'+intro+rest)
ledger = root/'docs/engineering-ledger.md'
with ledger.open('a') as f:
    f.write(f'''\n\n### 2026-09-12 — M6-007 bounded compiler invalidation validation

Existing compiler inputs now clear stale results and reject late response/status/busy updates through the shared generation guard. Six focused Node tests and actual fixture DOM proof pass; final fmt12/lint13/full14 pass on clean unchanged7daad1c. Delivered PR217 is integrated with source equality and exact ledger append preservation. Archive `{stem}.tar.gz` ({manifest['archive_bytes']}bytes, SHA256 {manifest['archive_sha256']}) retains failures, source/review identities, {len(manifest['members'])}members and {manifest['receipt_pairs']}matching receipt/log pairs. PREP-SPEC-01 parent-archive duplication was corrected before execution, with originals preserved. Native/context/qualification and full M6-007/E08/R1 remain open; no hosted or new explicit persistence result is claimed.
''')
with (destination/'ARCHIVE_STORAGE.md').open('a') as f:
    f.write(f'''\n\n## Compiler invalidation validation — 12 September 2026

`{stem}.tar.gz` is one {manifest['archive_bytes']}-byte original stream, SHA256
`{manifest['archive_sha256']}`, below the unchanged tracked-file size limit.
Its adjacent manifest records {len(manifest['members'])} verified regular members.
The incremental tested-source bundle requires ef74630 ancestry from the cold-client
source archive. Exact predecessor part hashes are referenced; parent bytes are not
recopied. Auxiliary UTF8 member scanning and canonical stored-tree scanning retain
their separate scope; neither claims inspection of all binary content.
''')
assert all(p.startswith('docs/') for p in git('diff','--name-only','7daad1cfd03495d5baf638a0ddabbdd87a87bfbd').decode().splitlines())
print(json.dumps({'archive_sha256':manifest['archive_sha256'],'archive_bytes':manifest['archive_bytes'],'members':len(manifest['members']),'product_test_config_contract_unchanged':True}))
