#!/usr/bin/env python3
"""Validate the handoff only. Never execute product tests, APIs or a repository write."""
from __future__ import annotations
import hashlib
import json
import math
import sys
from pathlib import Path
try:
    from jsonschema import Draft202012Validator
except ImportError:
    raise SystemExit('jsonschema is required to validate this plan; use a dedicated validation environment, not a global repository dependency change.')
ROOT=Path(__file__).resolve().parents[1]
def load(p: Path):
    return json.loads(p.read_text(),parse_constant=lambda x: (_ for _ in ()).throw(ValueError('Nonfinite JSON '+x)))
def lines(p: Path):
    return [json.loads(s) for s in p.read_text().splitlines() if s.strip()]
def require(test: bool,msg: str):
    if not test: raise ValueError(msg)
def main():
    tasks=lines(ROOT/'TASKS.jsonl'); cases=lines(ROOT/'ACCEPTANCE.jsonl')
    ti={t['id']:t for t in tasks}; ai={a['id']:a for a in cases}
    require(len(ti)==len(tasks),'Duplicate task ID');require(len(ai)==len(cases),'Duplicate acceptance ID')
    schemas={p.name:load(p) for p in (ROOT/'schemas').glob('*.json')}
    for s in schemas.values(): Draft202012Validator.check_schema(s)
    for t in tasks:
        Draft202012Validator(schemas['task-record.schema.json']).validate(t)
        for d in t['depends_on']:
            require(d in ti and d!=t['id'],f'Invalid dependency {t["id"]}->{d}')
            require(not t['required_for_full_demo'] or ti[d]['required_for_full_demo'],f'Required task depends on optional {d}')
        for a in t['acceptance_cases']:
            require(a in ai and t['id'] in ai[a]['task_ids'],f'Asymmetric acceptance mapping {t["id"]} {a}')
        require(all('Homewalk' not in p and 'homewalk' not in p for p in t['owned_paths']),f'Homewalk path in {t["id"]}')
    for a in cases:
        Draft202012Validator(schemas['acceptance-record.schema.json']).validate(a)
        require(a['status']=='NOT_RUN','Invented product acceptance')
        for t in a['task_ids']:require(t in ti and a['id'] in ti[t]['acceptance_cases'],f'Asymmetric task mapping {a["id"]} {t}')
    remaining=set(ti);done=set();waves=[]
    while remaining:
        ready=sorted(t for t in remaining if set(ti[t]['depends_on'])<=done)
        require(bool(ready),'Cyclic task graph')
        waves.append(ready);done.update(ready);remaining.difference_update(ready)
    checked=0
    for p in (ROOT/'examples').glob('*.json'):
        if p.name=='negative-tests.json': continue
        s=schemas[p.stem+'.schema.json']; value=load(p)
        Draft202012Validator(s).validate(value);checked+=1
        def finite(v):
            if isinstance(v,float):require(math.isfinite(v),'Nonfinite numeric example')
            elif isinstance(v,dict):
                for vv in v.values():finite(vv)
            elif isinstance(v,list):
                for vv in v:finite(vv)
        finite(value)
    negatives=load(ROOT/'examples/negative-tests.json')
    for n in negatives:
        require(not Draft202012Validator(schemas[n['schema']]).is_valid(n['value']),'Negative accepted: '+n['reason'])
    manifest=ROOT/'MANIFEST.json'
    if manifest.exists():
        for e in load(manifest)['files']:
            p=ROOT/e['path'];require(p.is_file(),'Missing '+e['path'])
            b=p.read_bytes();require(len(b)==e['bytes'] and hashlib.sha256(b).hexdigest()==e['sha256'],'Integrity mismatch '+e['path'])
    print(json.dumps({'handoff_validation':'PASS','tasks':len(tasks),'required_tasks':sum(t['required_for_full_demo'] for t in tasks),'optional_scale_tasks':sum(not t['required_for_full_demo'] for t in tasks),'acceptance_cases':len(cases),'required_acceptance_cases':sum(a['required_for_full_demo'] for a in cases),'schemas':len(schemas),'positive_examples':checked,'negative_examples':len(negatives),'dependency_waves':len(waves),'product_tests':'NOT_RUN','world_assets':'NOT_INCLUDED','live_model_calls':0},indent=2))
if __name__=='__main__':
    try:main()
    except Exception as e:
        print(f'PLAN_VALIDATION_FAILED: {e}',file=sys.stderr);sys.exit(1)
