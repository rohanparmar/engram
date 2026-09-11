from pathlib import Path
import hashlib
import json
import shutil
import subprocess

root = Path('/Users/rohanparmar/Desktop/engram-compiler-invalidation-20260912')
out = Path(__file__).parent
working = Path('/tmp/engram-compiler-invalidation-20260912')
reviewed = '1e5600b7e13e381b47bb590b19d68b2f30fc608b'
corrected = 'c09db96fd4917e70f36c87b7a5f22348ffaa1d26'
def git(*args):
    return subprocess.check_output(['git', *args], cwd=root)
def sha(body):
    return hashlib.sha256(body).hexdigest()
assert git('rev-parse', 'HEAD').decode().strip() == corrected
assert not git('status', '--porcelain')
for axis in ('SPEC', 'STANDARDS'):
    assert corrected in (out / f'reviews/CORRECTED_FINAL_{axis}.md').read_text()
destination = root / 'docs/campaigns/persistent-memory/evidence/compiler-invalidation-final-delivery-20260912'
destination.mkdir()
already_archived = {'PREPARATION_SPEC.md', 'PREPARATION_SPEC.json', 'CORRECTION_SPEC.md',
                    'CORRECTION_SPEC.json', 'preparation-inspection.json'}
files = [path for path in sorted((out / 'reviews').iterdir()) if path.name not in already_archived]
files += [out / name for name in ('correct-provenance.py', 'provenance-correction.json',
                                  'store-docs.py', 'retain-final-delivery.py')]
for label in ('22-stored-tree-secret-scan', '23-document-links', '24-correct-provenance', '25-commit-provenance'):
    files += [working / (label + suffix) for suffix in ('.json', '.log')]
members = []
for path in files:
    assert path.is_file() and not path.is_symlink()
    body = path.read_bytes()
    target = destination / path.name
    assert not target.exists() and len(body) <= 5*1024*1024
    shutil.copyfile(path, target)
    assert target.read_bytes() == body
    members.append(dict(path=path.name, source=str(path), bytes=len(body), sha256=sha(body)))
index = dict(reviewed_candidate=reviewed, corrected_candidate=corrected,
             implementation_and_validation_archive_unchanged=True, members=members,
             limits=['Original reviews bind 1e560; targeted closures bind c09db96.',
                     '22/23 checks bind their original clean candidate, not this later documentation successor.',
                     'Initial reviewer script schema lookup failed; its exact script/error summary and corrected readback are retained.',
                     'Parent archives and early incomplete source snapshots retain the scopes recorded in the main validation archive.'])
(destination / 'INDEX.json').write_text(json.dumps(index, indent=2)+'\n')
(destination / 'README.md').write_text('''# Compiler invalidation final delivery evidence

The original [Spec review](FINAL_SPEC.md) and [Standards review](FINAL_STANDARDS.md)
bind clean `1e5600b7e13e381b47bb590b19d68b2f30fc608b`. Both found only the report
opening's overbroad clean-source qualification. The [Spec closure](CORRECTED_FINAL_SPEC.md)
and [Standards closure](CORRECTED_FINAL_STANDARDS.md) verify its correction at
`c09db96fd4917e70f36c87b7a5f22348ffaa1d26`; implementation and archive are unchanged.

`INDEX.json` identifies exact copied review, readback, correction and check bodies.
The original report and an initial review-script schema lookup error are preserved;
that error was review analysis, not a product gate. Stored-tree22 and links23 retain
their original source identity. Later final scans are recorded externally without
recursively rewriting this packet. No runtime rerun or new acceptance scope is claimed.
''')
report = root / 'docs/task-reports/M6-007-compiler-result-invalidation-20260912.md'
with report.open('a') as file:
    file.write('''

## Final delivery review

Independent Spec and Standards readback verified the 138-member archive, 18 raw
receipt/log pairs, 64 indexed source references, selected-case counts and source/ledger
preservation at `1e5600b7e13e381b47bb590b19d68b2f30fc608b`. Their sole shared P3
finding was the report opening's clean-source qualification. The documentation-only
correction at `c09db96fd4917e70f36c87b7a5f22348ffaa1d26` scopes that claim to root
gates12/13/14 and preserves early Node/browser limits. Both targeted closures pass.

The [final delivery packet](../campaigns/persistent-memory/evidence/compiler-invalidation-final-delivery-20260912/README.md)
retains original/corrected reviews, exact readback metadata, the original report,
correction and check receipts. An initial reviewer-only schema lookup error remains
explicit; corrected inspection passed. Stored-tree22 and links23 passed on their
original clean checkpoint. Final scans run after this documentation checkpoint;
no repeated runtime suite is claimed or needed for this unchanged implementation.
''')
ledger = root / 'docs/engineering-ledger.md'
with ledger.open('a') as file:
    file.write('''

### 2026-09-12 — M6-007 compiler delivery review closure

Independent Spec/Standards archive and source review passed with one shared P3
report wording finding. Clean c09db96 corrects its scope; both targeted closures
pass without implementation or archive changes. Exact original/corrected reviews,
readback metadata, report and check bodies are retained in
`compiler-invalidation-final-delivery-20260912/`. The initial review-only schema
lookup error is preserved. Root gates remain bound to clean7daad, early UI evidence
retains its limits, and full M6-007/E08/R1/native/hosted acceptance remains open.
''')
assert all(path.startswith('docs/') for path in git('diff', '--name-only', corrected).decode().splitlines())
archive_path = 'docs/campaigns/persistent-memory/evidence/engram-compiler-invalidation-validation-20260912.tar.gz'
assert (root / archive_path).read_bytes() == git('show', reviewed+':'+archive_path)
print(json.dumps(dict(retained_members=len(members), implementation_and_archive_unchanged=True)))
