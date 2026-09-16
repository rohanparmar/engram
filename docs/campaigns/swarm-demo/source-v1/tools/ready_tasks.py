#!/usr/bin/env python3
"""Print dependency-ready work from separately supplied completed IDs; does not mark anything done."""
import json,sys
from pathlib import Path
root=Path(__file__).resolve().parents[1]
done=set(sys.argv[1:])
tasks=[json.loads(x) for x in (root/'TASKS.jsonl').read_text().splitlines() if x]
known={t['id'] for t in tasks}
if done-known:raise SystemExit('Unknown task IDs: '+','.join(sorted(done-known)))
for t in tasks:
    if t['id'] not in done and set(t['depends_on'])<=done:
        print(json.dumps({'id':t['id'],'lane':t['lane'],'title':t['title'],'required':t['required_for_full_demo']}))
