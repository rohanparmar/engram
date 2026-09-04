#!/usr/bin/env python3
"""Validate this proposed task bundle. This does NOT run either product's tests."""
from __future__ import annotations
import json
import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent

def main() -> int:
    errors: list[str] = []
    records: list[dict] = []
    for number, line in enumerate((ROOT / 'DEMO_TASKS.jsonl').read_text().splitlines(), 1):
        try:
            records.append(json.loads(line))
        except json.JSONDecodeError as exc:
            errors.append(f'Line {number}: invalid JSON: {exc}')
    if not records:
        print('ERROR: no records', file=sys.stderr)
        return 1
    header, *tasks = records
    required = {'record_type','id','repo','title','status','priority','depends_on','base_refs',
                'existing_paths','proposed_paths','implementation_changes','acceptance',
                'test_commands_to_implement_or_run','canonical_references','human_gates',
                'completion_rule','scheduling_rule'}
    if header.get('record_type') != 'campaign' or header.get('status') != 'PROPOSED_NOT_EXECUTED':
        errors.append('Invalid campaign record or misleading execution status')
    ids = [t.get('id') for t in tasks]
    if len(ids) != len(set(ids)):
        errors.append('Duplicate task identifiers')
    if len(tasks) != header.get('task_count'):
        errors.append('Header task count mismatch')
    all_ids = set(ids)
    seen: set[str] = set()
    depths: dict[str,int] = {}
    for task in tasks:
        tid = task.get('id','')
        if set(task) != required:
            errors.append(f'{tid}: missing/unknown fields {sorted(required ^ set(task))}')
        if not re.fullmatch(r'(C|E|H|X)-\d{2}', tid):
            errors.append(f'{tid}: invalid task ID')
        if task.get('status') != 'PROPOSED':
            errors.append(f'{tid}: this bundle must not claim implementation acceptance')
        if task.get('repo') not in ('engram','Homewalk','integration'):
            errors.append(f'{tid}: invalid repository')
        if task.get('base_refs') != header.get('base_refs'):
            errors.append(f'{tid}: base revision mismatch')
        deps = task.get('depends_on',[])
        if len(deps) != len(set(deps)):
            errors.append(f'{tid}: duplicate dependencies')
        for dep in deps:
            if dep not in all_ids or dep == tid:
                errors.append(f'{tid}: unknown/self dependency {dep}')
            if dep not in seen:
                errors.append(f'{tid}: dependency {dep} is not earlier in file')
        if not task.get('implementation_changes') or len(task.get('acceptance',[])) < 2:
            errors.append(f'{tid}: missing implementation or acceptance detail')
        if not task.get('test_commands_to_implement_or_run'):
            errors.append(f'{tid}: missing test plan')
        for path in task.get('existing_paths',[]) + task.get('proposed_paths',[]):
            if path.startswith('/') or '..' in Path(path).parts:
                errors.append(f'{tid}: unsafe repository-relative path {path}')
        depths[tid] = max((depths.get(d,-1)+1 for d in deps), default=0)
        seen.add(tid)
    for ref in header.get('base_refs',{}).values():
        if not re.fullmatch('[0-9a-f]{40}',ref):
            errors.append('Invalid pinned Git revision')
    schema_status = 'NOT_RUN: jsonschema is not installed; explicit checks still ran'
    try:
        import jsonschema
        schema = json.loads((ROOT / 'TASK_SCHEMA.json').read_text())
        validator = jsonschema.Draft202012Validator(schema)
        for i, record in enumerate(records,1):
            for error in validator.iter_errors(record):
                errors.append(f'Schema record {i}: {error.message}')
        schema_status = 'PASS' if not errors else 'FAIL'
    except ImportError:
        pass
    required_docs = ['README.md','IMPLEMENTATION_SPEC.md','INTERFACES.md','ACCEPTANCE_MATRIX.md','SOURCE_AUDIT.md']
    for name in required_docs:
        if not (ROOT/name).is_file() or not (ROOT/name).stat().st_size:
            errors.append(f'Missing/empty document {name}')
    audit = (ROOT/'SOURCE_AUDIT.md').read_text()
    known_sources = set(re.findall(r'\bS[0-9]+\b', audit))
    for name in ('IMPLEMENTATION_SPEC.md','INTERFACES.md','ACCEPTANCE_MATRIX.md'):
        used_sources = set(re.findall(r'\bS[0-9]+\b', (ROOT/name).read_text()))
        for source in sorted(used_sources-known_sources):
            errors.append(f'{name}: unknown source reference {source}')
    report = {
        'kind':'PLANNING_BUNDLE_VALIDATION_ONLY',
        'status':'PASS' if not errors else 'FAIL',
        'task_count':len(tasks),
        'task_counts_by_repo':dict(Counter(t['repo'] for t in tasks)),
        'dependency_waves':max(depths.values(),default=-1)+1,
        'schema_validation':schema_status,
        'repository_tests_run':False,
        'device_or_model_runs_performed':False,
        'empirical_results_available':False,
        'errors':errors,
    }
    (ROOT/'VALIDATION_REPORT.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report,indent=2))
    return 1 if errors else 0

if __name__ == '__main__':
    raise SystemExit(main())
