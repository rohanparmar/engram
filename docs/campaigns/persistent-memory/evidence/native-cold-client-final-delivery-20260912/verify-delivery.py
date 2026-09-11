"""Read-only independent PR217 delivery verification; no project gates run."""
from pathlib import Path
import collections
import hashlib
import io
import json
import re
import subprocess
import tarfile
import tomllib
import zipfile

ROOT = Path('/Users/rohanparmar/Desktop/engram-native-cold-client-20260911')
OUT = Path(__file__).parent
TESTED = 'ef74630c9ff492bed225915ad88d1d6a36270852'
FINAL = 'c57471c38c704280d6ffb561caa421e9003b0efe'
BASE = '63ad97e40d74cbd4971b211ba617a37620c20c6a'
def sha(raw): return hashlib.sha256(raw).hexdigest()
def git(*args): return subprocess.check_output(['git', *args], cwd=ROOT)
def run():
    assert git('rev-parse','HEAD').decode().strip() == FINAL
    assert git('status','--porcelain') == b''
    paths = git('diff','--name-only',TESTED,FINAL).decode().splitlines()
    assert len(paths)==13 and all(p.startswith('docs/') for p in paths)
    with tarfile.open(OUT/'reconstructed.tar.gz') as tar:
        data = {m.name:tar.extractfile(m).read() for m in tar.getmembers()}
    inventory = json.loads(data['final/evidence-inventory.json'])
    receipts=[]
    for item in inventory['log_receipts']:
        name=item['receipt']; rec=json.loads(data[name]); log=name[:-5]+'.log'
        assert sha(data[log])==rec['log_sha256']==item['sha256'],name
        assert rec['exit_code']==item['exit_code'],name
        receipts.append({'receipt':name,'log':log,'exit_code':rec['exit_code'],'sha256':item['sha256']})
    assert len(receipts)==128 and not inventory['pending_numbered_logs']
    sources=inventory['historical_sources']
    for item in sources:
        assert sha(data[item['exact_body_member']])==item['sha256'],item
    assert len(sources)==678 and inventory['historical_missing_bodies']==0
    gates={}
    for n,label in [('37-final-fmt','fmt'),('38-final-lint','lint'),('39-full-test','full'),('40-persistence','persistence')]:
        matches=[p for p in data if p.startswith('working/'+n.split('-')[0]+'-') and p.endswith('.json') and not p.endswith('-before.json')]
        assert len(matches)==1,matches
        p=matches[0]; rec=json.loads(data[p]); assert rec['exit_code']==0 and rec['source_unchanged'] is True
        assert rec['before']==rec['after']=={'head':TESTED,'status':'','sha256':{}}
        assert sha(data[p[:-5]+'.log'])==rec['log_sha256']
        gates[label]={'receipt':p,'seconds':rec['elapsed_seconds'],'log_sha256':rec['log_sha256'],'before':rec['before'],'after':rec['after']}
    lines=data['working/39-full-test.log'].decode().splitlines()
    dispositions=json.loads(data['working/full39-dispositions.json'])
    markers={i:line for i,line in enumerate(lines,1) if line.startswith(('Running site-ledger acceptance case: ','Running projection-guard acceptance case: '))}
    selected=dispositions['selected_acceptance_cases']
    assert len(markers)==len(selected)==402
    assert {v['marker_line'] for v in selected}==set(markers)
    assert len({(v['kind'],v['selector']) for v in selected})==402
    for item in selected:
        assert lines[item['marker_line']-1] == f"Running {item['kind']} acceptance case: {item['selector']}"
        assert lines[item['test_line']-1]==item['test']
        assert lines[item['result_line']-1]==item['result']
        assert item['test'].startswith('test ') and item['expected_name'] in item['test'].split(' ...',1)[0]
        assert re.fullmatch(r'test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; \d+ filtered out; finished in .+',item['result'])
        assert item['marker_line'] < item['test_line'] < item['result_line']
        assert item['test'].endswith(' ... ok') or 'ok' in lines[item['test_line']:item['result_line']-1]
    counts=dict(collections.Counter(v['kind'] for v in selected))
    assert counts=={'site-ledger':367,'projection-guard':35}
    ignored=[{'line':i,'text':line} for i,line in enumerate(lines,1) if re.match(r'test .+ \.\.\. ignored(?:,|$)',line)]
    raw_skips=[{'line':i,'text':line} for i,line in enumerate(lines,1) if re.search(r'ignored|skipped|skipping',line,re.I)]
    assert ignored==dispositions['ordinary_cargo_ignored_declarations'] and len(ignored)==526
    assert raw_skips==dispositions['raw_skip_matches']==json.loads(data['final/full-suite-skip-lines.json'])['lines'] and len(raw_skips)==1114
    assert 'Foundation test gate completed.' in lines
    persistence=data['working/40-persistence.log'].decode().splitlines()
    assert '.......' in persistence and 'Ran 7 tests in 120.248s' in persistence and 'OK' in persistence
    assert not re.search('skip', '\n'.join(persistence),re.I)
    pkg='working/packaging-delivery/package/'
    provenance=json.loads(data[pkg+'source/src/engram/native_import_provenance.json'])
    assert provenance['source_commit']==TESTED and provenance['source_dirty'] is False
    wheel_name=next(n for n in data if n.startswith(pkg+'dist/') and n.endswith('.whl'))
    sdist_name=next(n for n in data if n.startswith(pkg+'dist/') and n.endswith('.tar.gz'))
    with zipfile.ZipFile(io.BytesIO(data[wheel_name])) as z:
        assert len(z.namelist())==len(set(z.namelist()))==56
        wheel={n:z.read(n) for n in z.namelist()}
    with tarfile.open(fileobj=io.BytesIO(data[sdist_name])) as t:
        sdist={m.name:t.extractfile(m).read() for m in t.getmembers() if m.isfile()}
    assert len(provenance['files'])==49
    for entry in provenance['files']:
        raw=git('show',TESTED+':'+entry['source'])
        assert sha(raw)==entry['sha256'] and len(raw)==entry['bytes']
        assert data[pkg+'source/'+entry['destination']]==raw
        if entry['destination'].startswith('src/'):
            assert wheel[entry['destination'][4:]]==raw
        elif entry['source'] in ['LICENSE','NOTICE']:
            names=[n for n in wheel if n.endswith('/licenses/'+entry['source'])]; assert len(names)==1
            assert wheel[names[0]]==raw
        names=[n for n in sdist if n.endswith('/'+entry['destination'])]; assert len(names)==1
        distributed=sdist[names[0]]
        if entry['destination']=='pyproject.toml': assert tomllib.loads(distributed.decode())==tomllib.loads(raw.decode())
        else: assert distributed==raw
    assert wheel['engram/native_import_provenance.json']==data[pkg+'source/src/engram/native_import_provenance.json']
    package={'source_files_exact_git':49,'wheel_members':56,'wheel':{'bytes':len(data[wheel_name]),'sha256':sha(data[wheel_name])},'sdist':{'bytes':len(data[sdist_name]),'sha256':sha(data[sdist_name])},'sdist_pyproject_toml_only_semantic_comparison':True,'license_notice_byte_exact':True}
    assert len(data['working/packaging-delivery/08-final-qualification.log'])==0
    assert b'Observed command exit1' in data['working/packaging-delivery/08-failure.txt']
    bundle=data['final/candidate.bundle']; bundle_path=OUT/'verified-candidate.bundle'; bundle_path.write_bytes(bundle)
    head=git('bundle','list-heads',str(bundle_path)).decode(); assert head==TESTED+' HEAD\n'
    verification=subprocess.run(['git','bundle','verify',str(bundle_path)],cwd=ROOT,capture_output=True)
    assert verification.returncode==0,verification.stderr
    prov=json.loads(data['final/source-provenance.json']); assert prov['tree']==git('rev-parse',TESTED+'^{tree}').decode().strip()
    header=bundle.split(b'\n\n',1)[0].decode().splitlines()
    prerequisites=[line[1:41] for line in header if line.startswith('-')]
    assert prerequisites==prov['bundle_prerequisites']
    for value in prerequisites: assert subprocess.run(['git','merge-base','--is-ancestor',value,BASE],cwd=ROOT).returncode==0
    parent=json.loads(data['final/source-bundle-parent-storage.json']); assert parent['source_bundle_sha256']==sha(bundle)
    for item in parent['required_parent_part_blobs']:
        raw=git('cat-file','blob',item['git_blob']); assert len(raw)==item['bytes'] and sha(raw)==item['sha256']
    sidecars={}
    external=Path('/tmp/engram-native-cold-client-20260911')
    for name in ['45-stored-tree-secret-scan','46-final-document-links']:
        rec=json.loads((external/(name+'.json')).read_bytes()); raw=(external/(name+'.log')).read_bytes()
        assert rec['source_unchanged'] and rec['exit_code']==0 and rec['before']==rec['after']=={'head':FINAL,'status':'','sha256':{}}
        assert sha(raw)==rec['log_sha256']
        sidecars[name]={'seconds':rec['elapsed_seconds'],'log_sha256':sha(raw),'head':FINAL,'source_unchanged':True}
    output={'tested_source':TESTED,'delivery_source':FINAL,'base':BASE,'docs_evidence_only_changed_paths':paths,'product_test_config_tree_equal':True,'receipt_count':len(receipts),'receipt_log_pairs':receipts,'historical_source_bodies':len(sources),'historical_body_gaps':0,'final_gates':gates,'selected_cases':counts,'ignored_declarations':len(ignored),'raw_skip_matches':len(raw_skips),'persistence_tests':7,'persistence_skips':0,'package':package,'source_bundle':{'sha256':sha(bundle),'heads':head.strip(),'prerequisites':prerequisites,'verify_stdout':verification.stdout.decode(),'verify_stderr':verification.stderr.decode(),'parent_storage_metadata_exact':True},'sidecars':sidecars,'historical_packaging08_raw_log_empty':True,'historical_packaging08_summary_not_raw_stderr':True}
    (OUT/'independent-evidence-verification.json').write_text(json.dumps(output,indent=2)+'\n')
    print(json.dumps({k:v for k,v in output.items() if k!='receipt_log_pairs'},indent=2))
if __name__=='__main__':run()
