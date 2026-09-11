from pathlib import Path
import hashlib
import json
import subprocess

root = Path('/Users/rohanparmar/Desktop/engram-compiler-invalidation-20260912')
out = Path(__file__).parent
candidate = '1e5600b7e13e381b47bb590b19d68b2f30fc608b'
assert subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=root, text=True).strip() == candidate
assert not subprocess.check_output(['git', 'status', '--porcelain'], cwd=root)
path = root / 'docs/task-reports/M6-007-compiler-result-invalidation-20260912.md'
before = path.read_bytes()
assert before == (out / 'reviews/reviewed-original-task-report.md').read_bytes()
old = b'''The compiler input/result lifecycle correction passed six focused Node tests,
the actual synthetic-fixture browser check, and all three required root gates on
clean unchanged `7daad1cfd03495d5baf638a0ddabbdd87a87bfbd`. The browser DOM log is
the direct clearing proof; the screenshot captures only its viewport. Full14
'''
new = b'''The compiler input/result lifecycle correction passed six focused Node tests
and the actual synthetic-fixture browser check during development. Those earlier
checks retain the source-snapshot and formatting limits described below. All three
required root gates later passed on clean unchanged
`7daad1cfd03495d5baf638a0ddabbdd87a87bfbd`. The browser DOM log is the direct
clearing proof; the screenshot captures only its viewport. Full14
'''
assert before.count(old) == 1
after = before.replace(old, new, 1)
path.write_bytes(after)
record = dict(reviewed_candidate=candidate, path=str(path.relative_to(root)),
              original_sha256=hashlib.sha256(before).hexdigest(),
              corrected_sha256=hashlib.sha256(after).hexdigest(),
              change='Limit the clean unchanged7daad qualification to root gates12/13/14; retain early Node/browser source limits.',
              implementation_or_archive_changed=False, runtime_rerun=False)
with (out / 'provenance-correction.json').open('x') as file:
    json.dump(record, file, indent=2)
    file.write('\n')
print(json.dumps(record))
