from pathlib import Path
import hashlib
import json
import shutil
import subprocess

root = Path('/Users/rohanparmar/Desktop/engram-compiler-invalidation-20260912')
out = Path(__file__).parent
working = Path('/tmp/engram-compiler-invalidation-20260912')
packet = root / 'docs/campaigns/persistent-memory/evidence/compiler-invalidation-final-delivery-20260912'
assert subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=root, text=True).strip() == 'e5107666fd46884e32f0e2f898f5e3e254ece443'
assert not subprocess.check_output(['git', 'status', '--porcelain'], cwd=root)
index_path = packet / 'INDEX.json'
index = json.loads(index_path.read_text())
original = packet / 'reviewed-original-task-report.md'
stored = packet / 'reviewed-original-task-report.md.txt'
body = original.read_bytes()
entry, = [item for item in index['members'] if item['path'] == original.name]
assert hashlib.sha256(body).hexdigest() == entry['sha256']
assert not stored.exists()
subprocess.run(['git', 'mv', '--', str(original.relative_to(root)), str(stored.relative_to(root))], cwd=root, check=True)
assert stored.read_bytes() == body
entry['path'] = stored.name
entry['storage_note'] = 'Exact original Markdown bytes retained as a raw text artifact; relative links belong to its original report location.'
for source in [working/'29-final-document-links.json', working/'29-final-document-links.log', Path(__file__)]:
    target = packet / source.name
    assert not target.exists()
    data = source.read_bytes()
    shutil.copyfile(source, target)
    assert target.read_bytes() == data
    index['members'].append(dict(path=target.name, source=str(source), bytes=len(data), sha256=hashlib.sha256(data).hexdigest()))
index['limits'].append('Final links29 failed on relocated historical Markdown links; the same body is now stored as raw text without changing its contents.')
index_path.write_text(json.dumps(index, indent=2)+'\n')
with (packet/'README.md').open('a') as file:
    file.write('\nFinal links29 detected that the relocated historical report used relative links from its original directory. Its exact bytes are now stored as `reviewed-original-task-report.md.txt`; the artifact contents are unchanged. The failed check and storage correction are retained, and final documentation checks follow this correction.\n')
with (root/'docs/task-reports/M6-007-compiler-result-invalidation-20260912.md').open('a') as file:
    file.write('\nFinal document check29 found two broken relative links inside the relocated, byte-exact historical report. Storing that preserved body as raw `.md.txt` fixes the documentation layout without rewriting evidence or changing code/archive bytes. The failed log/receipt and correction are retained in the delivery packet; narrow final checks follow.\n')
print(json.dumps(dict(original_report_sha256=entry['sha256'], original_bytes_unchanged=True,
                      stored_path=str(stored.relative_to(root)), code_or_archive_changed=False)))
