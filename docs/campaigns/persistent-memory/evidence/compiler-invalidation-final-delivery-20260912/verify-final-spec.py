"""Read-only independent verification of the frozen UI delivery artifact."""
from pathlib import Path, PurePosixPath
import collections, hashlib, json, re, subprocess, tarfile
R=Path('/Users/rohanparmar/Desktop/engram-compiler-invalidation-20260912')
O=Path('/tmp/engram-compiler-delivery-20260912/reviews')
HEAD='1e5600b7e13e381b47bb590b19d68b2f30fc608b'
TESTED='7daad1cfd03495d5baf638a0ddabbdd87a87bfbd'
BASE='e865be7c7142fd577fe3fdddd93b28295f6d36a3'
PREREQ='ef74630c9ff492bed225915ad88d1d6a36270852'
INTEGRATED='2cd2d6200959380301038196c921f9f0fd2c0809'
P='docs/campaigns/persistent-memory/evidence/engram-compiler-invalidation-validation-20260912'
def sha(b):return hashlib.sha256(b).hexdigest()
def git(*a):return subprocess.check_output(['git',*a],cwd=R)
def obj(h,p):return git('show',h+':'+p)
def load(n):return json.loads(bodies[n])
assert git('rev-parse','HEAD').decode().strip()==HEAD
assert git('status','--porcelain')==b''
raw=(R/(P+'.tar.gz')).read_bytes();manifest=json.loads((R/(P+'.manifest.json')).read_bytes())
assert len(raw)==manifest['archive_bytes']==3000938
assert sha(raw)==manifest['archive_sha256']=='756149584476f90eb3b48549b57bc24444d8e823b1209410b6e316a701695104'
with tarfile.open(R/(P+'.tar.gz')) as tar:
 members=tar.getmembers(); assert len(members)==138
 assert len({m.name for m in members})==len(members)
 assert all(m.isfile() and not PurePosixPath(m.name).is_absolute() and '..' not in PurePosixPath(m.name).parts for m in members)
 bodies={m.name:tar.extractfile(m).read() for m in members}
assert len(manifest['members'])==len(bodies)
assert {m['path'] for m in manifest['members']}==set(bodies)
for m in manifest['members']:
 assert len(bodies[m['path']])==m['bytes'] and sha(bodies[m['path']])==m['sha256'],m['path']
index=load('final/receipt-and-reference-index.json')
assert len(index['receipts'])==manifest['receipt_pairs']==18
for pair in index['receipts']:
 receipt=load(pair['receipt']);assert sha(bodies[pair['log']])==pair['sha256']==receipt['log_sha256']
 assert receipt['exit_code']==pair['exit_code']
assert len(index['source_references'])==manifest['source_references']==64
assert index['missing_reference_bodies']==manifest['missing_reference_bodies']==0
for ref in index['source_references']: assert sha(bodies[ref['body_member']])==ref['sha256'],ref
parent=load('final/parent-storage-reference-index.json')
parent_raw=obj(BASE,parent['storage_index_path']);assert sha(parent_raw)==parent['storage_index_sha256']
parent_index=json.loads(parent_raw);assert parent['parts']==parent_index['storage']['parts']
assert parent['archive_sha256']==parent_index['sha256']
assert len(parent['parts'])==6 and sum(x['bytes'] for x in parent['parts'])==23277190
parent_hashes={x['sha256'] for x in parent['parts']}
assert not parent_hashes.intersection(map(sha,bodies.values()))
assert not parent['excluded_loose_bodies']
gates={}
for stem in ('12-fmt','13-lint','14-full'):
 receipt=load('working/'+stem+'.json')
 assert receipt['before']==receipt['after']==dict(head=TESTED,status='',sha256={})
 assert receipt['source_unchanged'] and receipt['exit_code']==0
 gates[stem]={k:receipt[k] for k in ('command','elapsed_seconds','log_sha256')}
 assert receipt['log_sha256']==manifest['gate_log_sha256'][stem]
assert gates['14-full']['command']==['env','-u','ENGRAM_DATABASE_TEST_IMAGE','./scripts/mise.sh','exec','--','just','test']
full=bodies['working/14-full.log'].decode().splitlines();dis=load('working/full14-dispositions.json')
assert 'Foundation test gate completed.' in full
assert len(dis['selected_cases'])==402
counts=collections.Counter()
seen=set()
for c in dis['selected_cases']:
 key=(c['kind'],c['selector']);assert key not in seen;seen.add(key);counts[c['kind']]+=1
 assert full[c['marker_line']-1]=='Running '+c['kind']+' acceptance case: '+c['selector']
 assert full[c['test_line']-1]==c['test'] and full[c['result_line']-1]==c['result']
 expected=c['selector'].removeprefix('restored_') if c['kind']=='projection-guard' else c['selector']
 assert c['test'].startswith('test ') and c['test'].split(' ...')[0].endswith(expected)
 assert re.fullmatch(r'test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; [0-9]+ filtered out; finished in .+',c['result'])
 assert c['test'].endswith(' ... ok') or 'ok' in full[c['test_line']:c['result_line']-1]
assert counts==dis['selected_acceptance_counts']=={'site-ledger':367,'projection-guard':35}
ignored=[dict(line=i,text=l) for i,l in enumerate(full,1) if re.match(r'test .+ \.\.\. ignored(?:,|$)',l)]
skips=[dict(line=i,text=l) for i,l in enumerate(full,1) if re.search('ignored|skipped|skipping',l,re.I)]
assert ignored==dis['ordinary_ignored_declarations'] and len(ignored)==dis['ordinary_ignored_count']==526
assert skips==dis['raw_skip_matches'] and len(skips)==dis['raw_skip_match_count']==1114
source=load('final/source-provenance.json')
bundle=bodies['working/tested-source.bundle'];assert sha(bundle)==source['bundle_sha256']
header=bundle.split(b'\n\n',1)[0].decode();assert '-'+PREREQ+' ' in header and TESTED+' HEAD' in header
bundle_path=O/'independent-tested-source.bundle';bundle_path.write_bytes(bundle)
verify=subprocess.run(['git','bundle','verify',str(bundle_path)],cwd=R,capture_output=True,text=True)
assert verify.returncode==0,verify.stderr
heads=git('bundle','list-heads',str(bundle_path)).decode();assert heads==source['bundle_heads']
for rev in (INTEGRATED,HEAD):
 changed=git('diff','--name-only',TESTED,rev).decode().splitlines();assert all(p.startswith('docs/') for p in changed)
base_ledger=obj(BASE,'docs/engineering-ledger.md');tested_ledger=obj(TESTED,'docs/engineering-ledger.md');prereq_ledger=obj(PREREQ,'docs/engineering-ledger.md')
assert tested_ledger.startswith(prereq_ledger)
append=tested_ledger[len(prereq_ledger):];assert len(append)==643
assert obj(INTEGRATED,'docs/engineering-ledger.md')==base_ledger+append
assert obj(HEAD,'docs/engineering-ledger.md').startswith(base_ledger+append)
ui={}
for p in ('ui/inspector/app/compiler/app.js','ui/inspector/tests/compiler-contract.test.mjs'):
 b=obj(TESTED,p);assert obj(HEAD,p)==b;assert sha(b) in set(map(sha,bodies.values()));ui[p]=sha(b)
expected_history={'working/preparation-history/231219082b96cacfbd013cebe953d5a2ba8f22614b0400f5ab999a2400079000.py':'231219082b96cacfbd013cebe953d5a2ba8f22614b0400f5ab999a2400079000','working/preparation-history/b6c1af134e9c9fc2268b99d9d9dac41a2bc48c0e9d5a7e5064413b1077601bf4.py':'b6c1af134e9c9fc2268b99d9d9dac41a2bc48c0e9d5a7e5064413b1077601bf4','final/assemble.py':'b76ee792bc3448ff3c20ea0c46d6025c2d0b864c6a2ebc0c06ad7619befb5e60','working/run-post.py':'3de448af1287e781e8ffdc30502ce6e66efa0a954aa67ec1a0a4d38d1c0d5644','working/reviews/PREPARATION_SPEC.md':'4182d75dd24ac4758bb632bb194048e512c76fbca25add6db16e856b7985b248','working/reviews/CORRECTION_SPEC.md':'e24414427f3dcb3e173dc24b0798559e8a3ce5edc98cd6b4fa4996ad884c74a6'}
for n,h in expected_history.items():assert sha(bodies[n])==h,n
sidecars={}
E=Path('/tmp/engram-compiler-invalidation-20260912')
for stem in ('22-stored-tree-secret-scan','23-document-links'):
 receipt=json.loads((E/(stem+'.json')).read_bytes());log=(E/(stem+'.log')).read_bytes()
 assert receipt['before']==receipt['after'] and receipt['before']['head']==HEAD and receipt['before']['status']==''
 assert receipt['source_unchanged'] and receipt['exit_code']==0 and sha(log)==receipt['log_sha256']
 sidecars[stem]={k:receipt[k] for k in ('command','elapsed_seconds','log_sha256')}
assert git('status','--porcelain')==b'' and git('rev-parse','HEAD').decode().strip()==HEAD
out=dict(candidate=HEAD,tested_source=TESTED,base=BASE,documentation_integration=INTEGRATED,archive_sha256=sha(raw),archive_bytes=len(raw),regular_safe_members=len(bodies),all_member_hashes_verified=True,receipt_pairs_verified=len(index['receipts']),indexed_source_references_verified=len(index['source_references']),indexed_gaps=0,parent_storage_index_sha256=sha(parent_raw),parent_parts=parent['parts'],parent_part_bodies_recopied=False,parent_archive_revalidated=False,gates=gates,full_dispositions=dict(selected=dict(counts),ordinary_ignored=len(ignored),raw_skip_matches=len(skips)),ui_source_hashes=ui,product_test_config_unchanged_from_tested=True,ledger_append_bytes=len(append),ledger_append_sha256=sha(append),bundle=dict(sha256=sha(bundle),heads=heads,prerequisites=[PREREQ],verify_returncode=verify.returncode,verify_output=verify.stdout+verify.stderr),preserved_preparation_history=expected_history,sidecars=sidecars,limitations=index['limitations'],repo_unchanged=True)
(O/'final-spec-verification.json').write_text(json.dumps(out,indent=2)+'\n')
print(json.dumps({k:out[k] for k in ('candidate','archive_sha256','regular_safe_members','receipt_pairs_verified','indexed_source_references_verified','indexed_gaps','parent_part_bodies_recopied','full_dispositions','repo_unchanged')},indent=2))
