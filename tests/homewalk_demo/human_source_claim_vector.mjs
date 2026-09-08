// Independent byte encoder: no Rust/prost/Claim implementation or generated bindings.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
const artifact = readFileSync('specs/homewalk-demo/v1/native-human-source-claim-v1.json');
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const u64 = n => { const b = Buffer.alloc(8); b.writeBigUInt64BE(BigInt(n)); return b; };
const i64 = n => { const b = Buffer.alloc(8); b.writeBigInt64BE(BigInt(n)); return b; };
const u32 = n => { const b = Buffer.alloc(4); b.writeUInt32BE(n); return b; };
const concat = values => Buffer.concat(values);
const raw = text => Buffer.from(text);
const hex = text => Buffer.from(text, 'hex');
const uuid = n => `01910000000070008000${n.toString(16).padStart(12, '0')}`;
const varint = n => { const b = []; do { b.push((n & 127) | (n > 127 ? 128 : 0)); n = Math.floor(n / 128); } while (n); return Buffer.from(b); };
const pb = (field, bytes) => concat([varint(field * 8 + 2), varint(bytes.length), bytes]);
const value = x => typeof x === 'string' ? pb(3, raw(x))
  : Array.isArray(x) ? pb(6, concat(x.map(v => pb(1, value(v))))) : pb(5, struct(x));
const struct = x => concat(Object.keys(x).sort().map(k => pb(1, concat([pb(1, raw(k)), pb(2, value(x[k]))]))));
const field = bytes => concat([u64(bytes.length), bytes]);
const text = s => field(raw(s));
const id = n => field(hex(uuid(n)));
const absent = Buffer.from([0]);
const present = Buffer.from([1]);
const timestamp = (s, ns) => concat([field(i64(s)), field(u32(ns))]);
const interval = concat([timestamp(1700000000, 123456789), present, timestamp(1700000060, 987654321)]);
const vectors = ['0000000000000000', '8000000000000000'].map(prior => {
  const metadata = {
    transformation: { name: 'engram.native-human-normal-location-claim', version: '1', sha256: sha(artifact) },
    import_id: uuid(7), import_request_sha256: '11'.repeat(32), assertion_event_id: uuid(4),
    assertion_wire_sha256: '22'.repeat(32), original_prior_ieee754_hex: prior,
    candidate: { source_session_id: uuid(8), source_package_sha256: '33'.repeat(32),
      imported_revision: '18446744073709551615', candidate_batch_event_id: uuid(9),
      candidate_batch_sha256: '44'.repeat(32), external_candidate_id: 'candidate-original',
      candidate_sha256: '55'.repeat(32), subject_external_id: 'native-original-object', predicate: 'normal_location',
      canonical_value_entity_id: uuid(10), valid_start_seconds: '1700000000', valid_start_nanos: '123456789',
      valid_end_seconds: '1700000060', valid_end_nanos: '987654321' },
    mapping: { declaration_event_id: uuid(11), assessment_event_id: uuid(12), review_event_id: uuid(13),
      mapping_effect_event_id: uuid(14), identity_hypothesis_id: uuid(15), identity_resolution_id: uuid(16),
      observed_entity_id: uuid(2) },
    source_evidence: [{ event_id: uuid(17), ordinal: '0' }, { event_id: uuid(18), ordinal: '4294967295' }],
  };
  const wire = struct(metadata);
  // Canonical Claim v1 framing: all fields except recorder-owned recorded_at.
  const preimage = concat([text('engram.claim.append.v1'), id(1), id(2), text('normal_location'),
    field(pb(1, hex(uuid(10)))), absent, interval, id(4), id(5), text('HUMAN'),
    text('engram.native-human-normal-location-claim/v1'), absent, id(6), id(3),
    absent, absent, absent, absent, absent, text('fixture'), absent,
    field(u64(0)), text('SENSITIVE_PERSONAL'), field(u64(0)), absent,
    field(hex(prior)), text('PROPOSED'), field(wire)]);
  return { prior_ieee754_hex: prior, metadata, metadata_protobuf_hex: wire.toString('hex'),
    metadata_sha256: sha(wire), append_preimage_hex: preimage.toString('hex'), append_sha256: sha(preimage) };
});
const result = JSON.stringify({ artifact_sha256: sha(artifact), vectors }, null, 2) + '\n';
const path = 'specs/homewalk-demo/v1/fixtures/native-human-source-claim-v1.json';
if (process.argv[2] === '--write') writeFileSync(path, result);
else if (process.argv[2] !== '--check' || readFileSync(path, 'utf8') !== result) throw new Error('golden vector mismatch');
console.log(JSON.stringify({ artifact_sha256: sha(artifact), fixture_sha256: sha(result), append_sha256: vectors.map(v => v.append_sha256) }));
