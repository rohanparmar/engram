use std::error::Error;
use std::fmt::{Display, Formatter, Write as _};
use std::fs;
use std::path::{Path, PathBuf};

use ed25519_dalek::{Signature as Ed25519Signature, Signer, SigningKey, Verifier, VerifyingKey};
use prost::Message;
use prost_types::{Any, Timestamp};

#[allow(clippy::all, clippy::pedantic, dead_code)]
mod generated {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../gen/rust/engram/v1/engram.v1.rs"
    ));
}

use generated::{
    EventEnvelope, EvidenceKind, EvidenceObject, EvidenceReference, HybridLogicalClock,
    PrivacyClass, Region2D, Region3D, RetentionClass, Signature,
};

const PROFILE: &str = "engram-golden-event-v1";
const HASH_DOMAIN: &[u8] = b"ENGRAM\0GOLDEN_EVENT_HASH\0V1\0";
const SIGNATURE_DOMAIN: &[u8] = b"ENGRAM\0GOLDEN_EVENT_SIGNATURE\0V1\0";
const PAYLOAD_TYPE_URL: &str = "type.googleapis.com/engram.v1.EvidenceObject";
const SIGNATURE_ALGORITHM: &str = "Ed25519";
const SOURCE_SEQUENCE: u64 = 9_007_199_254_740_993;
const PAYLOAD_BYTE_SIZE: u64 = 9_007_199_254_740_995;
const OBSERVED_SECONDS: i64 = 1_785_853_800;
const OBSERVED_NANOS: i32 = 123_456_789;
const RECORDED_SECONDS: i64 = 1_785_853_802;
const RECORDED_NANOS: i32 = 223_456_789;
const HLC_PHYSICAL_TIME_MS: i64 = 1_785_853_800_123;

#[derive(Debug)]
struct VerificationError {
    code: &'static str,
    detail: String,
}

impl VerificationError {
    fn new(code: &'static str) -> Self {
        Self {
            code,
            detail: String::new(),
        }
    }

    fn detail(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl Display for VerificationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        if self.detail.is_empty() {
            formatter.write_str(self.code)
        } else {
            write!(formatter, "{}: {}", self.code, self.detail)
        }
    }
}

impl Error for VerificationError {}

#[derive(Clone)]
struct LosslessEnvelope {
    original_wire: Vec<u8>,
    typed: EventEnvelope,
}

impl LosslessEnvelope {
    fn parse(wire: &[u8]) -> Result<Self, VerificationError> {
        let typed = EventEnvelope::decode(wire)
            .map_err(|error| VerificationError::detail("DECODE_ERROR", error.to_string()))?;
        Ok(Self {
            original_wire: wire.to_vec(),
            typed,
        })
    }

    fn typed_view(&self) -> EventEnvelope {
        self.typed.clone()
    }

    fn forward_bytes(&self) -> Vec<u8> {
        self.original_wire.clone()
    }
}

fn hex_decode(value: &str) -> Vec<u8> {
    assert!(
        value.len().is_multiple_of(2),
        "hex input must have even length"
    );
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let text = std::str::from_utf8(pair).expect("hex is ASCII");
            u8::from_str_radix(text, 16).expect("valid fixture hex")
        })
        .collect()
}

fn fixed<const N: usize>(value: &str) -> [u8; N] {
    hex_decode(value)
        .try_into()
        .unwrap_or_else(|_| panic!("fixture value must be {N} bytes"))
}

fn hex_encode(value: &[u8]) -> String {
    let mut output = String::with_capacity(value.len() * 2);
    for byte in value {
        write!(&mut output, "{byte:02x}").expect("writing String cannot fail");
    }
    output
}

fn event_id() -> Vec<u8> {
    hex_decode("01989abc000070008000000000000001")
}

fn tenant_id() -> Vec<u8> {
    hex_decode("01989abc000070008000000000000002")
}

fn site_id() -> Vec<u8> {
    hex_decode("01989abc000070008000000000000003")
}

fn source_actor_id() -> Vec<u8> {
    hex_decode("01989abc000070008000000000000004")
}

fn robot_id() -> Vec<u8> {
    hex_decode("01989abc000070008000000000000005")
}

fn robot_boot_id() -> Vec<u8> {
    hex_decode("01989abc000070008000000000000006")
}

fn causal_parent_ids() -> Vec<Vec<u8>> {
    vec![
        hex_decode("01989abc000070008000000000000007"),
        hex_decode("01989abc000070008000000000000008"),
    ]
}

fn evidence_ids() -> [Vec<u8>; 2] {
    [
        hex_decode("01989abc000070008000000000000009"),
        hex_decode("01989abc00007000800000000000000a"),
    ]
}

fn key_reference() -> Vec<u8> {
    hex_decode("01989abc00007000800000000000000b")
}

fn trace_id() -> Vec<u8> {
    hex_decode("102132435465768798a9bacbdcedfe0f")
}

fn public_test_seed() -> [u8; 32] {
    fixed("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")
}

fn public_test_key() -> [u8; 32] {
    fixed("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a")
}

fn key_id() -> Vec<u8> {
    blake3::hash(&public_test_key()).as_bytes()[..16].to_vec()
}

fn timestamp(seconds: i64, nanos: i32) -> Timestamp {
    Timestamp { seconds, nanos }
}

fn construct_unsigned_event() -> EventEnvelope {
    let evidence_ids = evidence_ids();
    let payload = EvidenceObject {
        evidence_id: evidence_ids[0].clone(),
        site_id: site_id(),
        kind: EvidenceKind::Image as i32,
        uri: "mcap://site-fixture/camera/front/000042".to_owned(),
        mime_type: "image/jpeg".to_owned(),
        byte_size: PAYLOAD_BYTE_SIZE,
        sha256: (0_u8..32).collect(),
        created_at: Some(timestamp(OBSERVED_SECONDS, OBSERVED_NANOS)),
        encrypted: true,
        key_reference: key_reference(),
        retention_class: RetentionClass::TaskWindow as i32,
        privacy_class: PrivacyClass::SensitivePersonal as i32,
        source_actor_id: source_actor_id(),
        metadata: None,
    };
    let evidence_refs = vec![
        EvidenceReference {
            evidence_id: evidence_ids[0].clone(),
            start_time: Some(timestamp(OBSERVED_SECONDS, OBSERVED_NANOS)),
            end_time: Some(timestamp(OBSERVED_SECONDS + 1, OBSERVED_NANOS)),
            frame_start: Some(0),
            frame_end: Some(42),
            region_2d: Some(Region2D {
                x: 0.125,
                y: 0.25,
                width: 0.5,
                height: 0.375,
            }),
            region_3d: None,
            coordinate_frame: "camera_front_optical".to_owned(),
            channel_or_topic: "/camera/front/image_raw".to_owned(),
            transcript_span: String::new(),
            metadata: None,
        },
        EvidenceReference {
            evidence_id: evidence_ids[1].clone(),
            start_time: Some(timestamp(OBSERVED_SECONDS, 100_000_000)),
            end_time: Some(timestamp(OBSERVED_SECONDS + 2, 100_000_000)),
            frame_start: None,
            frame_end: None,
            region_2d: None,
            region_3d: None,
            coordinate_frame: "microphone_front".to_owned(),
            channel_or_topic: "/microphone/front/audio".to_owned(),
            transcript_span: "sample:1200-1840".to_owned(),
            metadata: None,
        },
    ];

    EventEnvelope {
        event_id: event_id(),
        tenant_id: tenant_id(),
        site_id: site_id(),
        source_actor_id: source_actor_id(),
        robot_id: robot_id(),
        robot_boot_id: robot_boot_id(),
        source_sequence: Some(SOURCE_SEQUENCE),
        observed_at: Some(timestamp(OBSERVED_SECONDS, OBSERVED_NANOS)),
        recorded_at: Some(timestamp(RECORDED_SECONDS, RECORDED_NANOS)),
        clock_uncertainty_ms: 37,
        hlc: Some(HybridLogicalClock {
            physical_time_ms: HLC_PHYSICAL_TIME_MS,
            logical_counter: 7,
            node_id: b"edge-a".to_vec(),
            source_clock_uncertainty_ms: 37,
        }),
        event_type: "engram.evidence.image.observed".to_owned(),
        schema_version: "draft-0001".to_owned(),
        payload: Some(Any {
            type_url: PAYLOAD_TYPE_URL.to_owned(),
            value: payload.encode_to_vec(),
        }),
        causal_parent_ids: causal_parent_ids(),
        evidence_refs,
        trace_id: trace_id(),
        content_hash: Vec::new(),
        signature: None,
        privacy_class: PrivacyClass::SensitivePersonal as i32,
        retention_class: RetentionClass::TaskWindow as i32,
    }
}

fn canonical_content(event: &EventEnvelope) -> Vec<u8> {
    let mut content = event.clone();
    content.content_hash.clear();
    content.signature = None;
    content.encode_to_vec()
}

fn hash_preimage(content: &[u8]) -> Vec<u8> {
    let mut output = Vec::with_capacity(HASH_DOMAIN.len() + 8 + content.len());
    output.extend_from_slice(HASH_DOMAIN);
    output.extend_from_slice(&(content.len() as u64).to_be_bytes());
    output.extend_from_slice(content);
    output
}

fn compute_content_hash(event: &EventEnvelope) -> Vec<u8> {
    blake3::hash(&hash_preimage(&canonical_content(event)))
        .as_bytes()
        .to_vec()
}

fn signature_preimage(event: &EventEnvelope) -> Result<Vec<u8>, VerificationError> {
    let signature = event
        .signature
        .as_ref()
        .ok_or_else(|| VerificationError::new("SIGNATURE_METADATA_INVALID"))?;
    let signed_at = signature
        .signed_at
        .as_ref()
        .ok_or_else(|| VerificationError::new("SIGNATURE_METADATA_INVALID"))?;
    if event.content_hash.len() != 32 || signed_at.nanos < 0 {
        return Err(VerificationError::new("SIGNATURE_METADATA_INVALID"));
    }
    let algorithm = signature.algorithm.as_bytes();
    let hash_length = u32::try_from(event.content_hash.len())
        .map_err(|_| VerificationError::new("SIGNATURE_METADATA_INVALID"))?;
    let algorithm_length = u32::try_from(algorithm.len())
        .map_err(|_| VerificationError::new("SIGNATURE_METADATA_INVALID"))?;
    let key_id_length = u32::try_from(signature.key_id.len())
        .map_err(|_| VerificationError::new("SIGNATURE_METADATA_INVALID"))?;
    let signed_nanos = u32::try_from(signed_at.nanos)
        .map_err(|_| VerificationError::new("SIGNATURE_METADATA_INVALID"))?;
    let mut output = Vec::new();
    output.extend_from_slice(SIGNATURE_DOMAIN);
    output.extend_from_slice(&hash_length.to_be_bytes());
    output.extend_from_slice(&event.content_hash);
    output.extend_from_slice(&algorithm_length.to_be_bytes());
    output.extend_from_slice(algorithm);
    output.extend_from_slice(&key_id_length.to_be_bytes());
    output.extend_from_slice(&signature.key_id);
    output.extend_from_slice(&signed_at.seconds.to_be_bytes());
    output.extend_from_slice(&signed_nanos.to_be_bytes());
    Ok(output)
}

fn construct_signed_event() -> Result<EventEnvelope, VerificationError> {
    let mut event = construct_unsigned_event();
    event.content_hash = compute_content_hash(&event);
    event.signature = Some(Signature {
        algorithm: SIGNATURE_ALGORITHM.to_owned(),
        key_id: key_id(),
        value: Vec::new(),
        signed_at: Some(timestamp(RECORDED_SECONDS, RECORDED_NANOS)),
    });
    let signing_key = SigningKey::from_bytes(&public_test_seed());
    let signature = signing_key.sign(&signature_preimage(&event)?);
    event.signature.as_mut().expect("signature exists").value = signature.to_bytes().to_vec();
    Ok(event)
}

fn decode_payload(event: &EventEnvelope) -> Result<EvidenceObject, VerificationError> {
    let payload = event
        .payload
        .as_ref()
        .ok_or_else(|| VerificationError::new("UNSUPPORTED_PAYLOAD"))?;
    if payload.type_url != PAYLOAD_TYPE_URL {
        return Err(VerificationError::new("UNSUPPORTED_PAYLOAD"));
    }
    let decoded = EvidenceObject::decode(payload.value.as_slice())
        .map_err(|error| VerificationError::detail("PAYLOAD_DECODE_ERROR", error.to_string()))?;
    if decoded.encode_to_vec() != payload.value {
        return Err(VerificationError::detail(
            "NON_CANONICAL_OR_UNKNOWN_FIELDS",
            "Any payload is unknown-bearing or noncanonical",
        ));
    }
    if decoded.metadata.is_some() {
        return Err(VerificationError::detail(
            "PROFILE_VIOLATION",
            "Struct metadata is forbidden",
        ));
    }
    Ok(decoded)
}

fn validate_evidence_reference(reference: &EvidenceReference) -> Result<(), VerificationError> {
    let invalid_region_2d = reference.region_2d.as_ref().is_some_and(|region| {
        ![region.x, region.y, region.width, region.height]
            .iter()
            .all(|value| value.is_finite())
    });
    let invalid_region_3d = reference.region_3d.as_ref().is_some_and(|region| {
        ![
            region.min_x_m,
            region.min_y_m,
            region.min_z_m,
            region.max_x_m,
            region.max_y_m,
            region.max_z_m,
        ]
        .iter()
        .all(|value| value.is_finite())
    });
    if reference.metadata.is_some() || invalid_region_2d || invalid_region_3d {
        return Err(VerificationError::new("PROFILE_VIOLATION"));
    }
    Ok(())
}

fn parse_and_validate_wire(wire: &[u8]) -> Result<EventEnvelope, VerificationError> {
    let event = EventEnvelope::decode(wire)
        .map_err(|error| VerificationError::detail("DECODE_ERROR", error.to_string()))?;
    if event.encode_to_vec() != wire {
        return Err(VerificationError::detail(
            "NON_CANONICAL_OR_UNKNOWN_FIELDS",
            "outer event is unknown-bearing or noncanonical",
        ));
    }
    decode_payload(&event)?;
    for reference in &event.evidence_refs {
        validate_evidence_reference(reference)?;
    }
    Ok(event)
}

fn verify_wire(wire: &[u8]) -> Result<EventEnvelope, VerificationError> {
    let event = parse_and_validate_wire(wire)?;
    if event.content_hash.len() != 32 || event.content_hash != compute_content_hash(&event) {
        return Err(VerificationError::new("HASH_MISMATCH"));
    }
    let signature = event
        .signature
        .as_ref()
        .ok_or_else(|| VerificationError::new("SIGNATURE_METADATA_INVALID"))?;
    if signature.algorithm != SIGNATURE_ALGORITHM
        || signature.key_id != key_id()
        || signature.signed_at.is_none()
        || signature.value.len() != 64
    {
        return Err(VerificationError::new("SIGNATURE_METADATA_INVALID"));
    }
    let verifying_key = VerifyingKey::from_bytes(&public_test_key())
        .map_err(|error| VerificationError::detail("SIGNATURE_INVALID", error.to_string()))?;
    let signature_value = Ed25519Signature::from_slice(&signature.value)
        .map_err(|error| VerificationError::detail("SIGNATURE_INVALID", error.to_string()))?;
    verifying_key
        .verify(&signature_preimage(&event)?, &signature_value)
        .map_err(|error| VerificationError::detail("SIGNATURE_INVALID", error.to_string()))?;
    let generated = SigningKey::from_bytes(&public_test_seed()).sign(&signature_preimage(&event)?);
    if generated.to_bytes().as_slice() != signature.value {
        return Err(VerificationError::detail(
            "SIGNATURE_INVALID",
            "generation mismatch",
        ));
    }
    Ok(event)
}

fn require_timestamp<'a>(
    timestamp: Option<&'a Timestamp>,
    name: &'static str,
) -> Result<&'a Timestamp, VerificationError> {
    timestamp
        .ok_or_else(|| VerificationError::detail("PROFILE_VIOLATION", format!("missing {name}")))
}

#[allow(clippy::too_many_lines)]
fn semantic_projection(event: &EventEnvelope) -> Result<String, VerificationError> {
    let payload = decode_payload(event)?;
    let observed = require_timestamp(event.observed_at.as_ref(), "observed_at")?;
    let recorded = require_timestamp(event.recorded_at.as_ref(), "recorded_at")?;
    let hlc = event
        .hlc
        .as_ref()
        .ok_or_else(|| VerificationError::detail("PROFILE_VIOLATION", "missing hlc"))?;
    let created = require_timestamp(payload.created_at.as_ref(), "payload.created_at")?;
    let mut output = String::new();
    macro_rules! line {
        ($($argument:tt)*) => {
            writeln!(&mut output, $($argument)*).expect("writing String cannot fail")
        };
    }
    line!("profile={PROFILE}");
    line!("event_id={}", hex_encode(&event.event_id));
    line!("tenant_id={}", hex_encode(&event.tenant_id));
    line!("site_id={}", hex_encode(&event.site_id));
    line!("source_actor_id={}", hex_encode(&event.source_actor_id));
    line!("robot_id={}", hex_encode(&event.robot_id));
    line!("robot_boot_id={}", hex_encode(&event.robot_boot_id));
    line!(
        "source_sequence={}",
        event.source_sequence.ok_or_else(|| {
            VerificationError::detail("PROFILE_VIOLATION", "missing source_sequence")
        })?
    );
    line!("observed_at={}:{}", observed.seconds, observed.nanos);
    line!("recorded_at={}:{}", recorded.seconds, recorded.nanos);
    line!("clock_uncertainty_ms={}", event.clock_uncertainty_ms);
    line!(
        "hlc={}:{}:{}:{}",
        hlc.physical_time_ms,
        hlc.logical_counter,
        hex_encode(&hlc.node_id),
        hlc.source_clock_uncertainty_ms
    );
    line!("event_type={}", event.event_type);
    line!("schema_version={}", event.schema_version);
    line!(
        "payload.type_url={}",
        event
            .payload
            .as_ref()
            .expect("decoded payload exists")
            .type_url
    );
    line!("payload.evidence_id={}", hex_encode(&payload.evidence_id));
    line!("payload.site_id={}", hex_encode(&payload.site_id));
    line!("payload.kind={}", payload.kind);
    line!("payload.uri={}", payload.uri);
    line!("payload.mime_type={}", payload.mime_type);
    line!("payload.byte_size={}", payload.byte_size);
    line!("payload.sha256={}", hex_encode(&payload.sha256));
    line!("payload.created_at={}:{}", created.seconds, created.nanos);
    line!("payload.encrypted={}", payload.encrypted);
    line!(
        "payload.key_reference={}",
        hex_encode(&payload.key_reference)
    );
    line!("payload.retention_class={}", payload.retention_class);
    line!("payload.privacy_class={}", payload.privacy_class);
    line!(
        "payload.source_actor_id={}",
        hex_encode(&payload.source_actor_id)
    );
    for (index, identifier) in event.causal_parent_ids.iter().enumerate() {
        line!("causal_parent_ids[{index}]={}", hex_encode(identifier));
    }
    for (index, reference) in event.evidence_refs.iter().enumerate() {
        let start = require_timestamp(reference.start_time.as_ref(), "evidence start")?;
        let end = require_timestamp(reference.end_time.as_ref(), "evidence end")?;
        line!(
            "evidence_refs[{index}].evidence_id={}",
            hex_encode(&reference.evidence_id)
        );
        line!(
            "evidence_refs[{index}].start_time={}:{}",
            start.seconds,
            start.nanos
        );
        line!(
            "evidence_refs[{index}].end_time={}:{}",
            end.seconds,
            end.nanos
        );
        match reference.frame_start {
            Some(value) => line!("evidence_refs[{index}].frame_start=present:{value}"),
            None => line!("evidence_refs[{index}].frame_start=absent"),
        }
        match reference.frame_end {
            Some(value) => line!("evidence_refs[{index}].frame_end=present:{value}"),
            None => line!("evidence_refs[{index}].frame_end=absent"),
        }
        if let Some(region) = &reference.region_2d {
            line!(
                "evidence_refs[{index}].region_2d={},{},{},{}",
                region.x,
                region.y,
                region.width,
                region.height
            );
        } else {
            line!("evidence_refs[{index}].region_2d=absent");
        }
        line!(
            "evidence_refs[{index}].coordinate_frame={}",
            reference.coordinate_frame
        );
        line!(
            "evidence_refs[{index}].channel_or_topic={}",
            reference.channel_or_topic
        );
        line!(
            "evidence_refs[{index}].transcript_span={}",
            reference.transcript_span
        );
    }
    let signature = event
        .signature
        .as_ref()
        .ok_or_else(|| VerificationError::new("SIGNATURE_METADATA_INVALID"))?;
    let signed_at = require_timestamp(signature.signed_at.as_ref(), "signature.signed_at")?;
    line!("trace_id={}", hex_encode(&event.trace_id));
    line!("content_hash={}", hex_encode(&event.content_hash));
    line!("signature.algorithm={}", signature.algorithm);
    line!("signature.key_id={}", hex_encode(&signature.key_id));
    line!("signature.value={}", hex_encode(&signature.value));
    line!(
        "signature.signed_at={}:{}",
        signed_at.seconds,
        signed_at.nanos
    );
    line!("privacy_class={}", event.privacy_class);
    line!("retention_class={}", event.retention_class);
    Ok(output)
}

fn selftest_algorithms() -> Result<(), Box<dyn Error>> {
    let expected_blake3 =
        fixed::<32>("af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262");
    if blake3::hash(b"").as_bytes() != &expected_blake3 {
        return Err("BLAKE3 empty-input vector mismatch".into());
    }
    let expected_signature = fixed::<64>(
        "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155\
         5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
    );
    let signing_key = SigningKey::from_bytes(&public_test_seed());
    if signing_key.verifying_key().to_bytes() != public_test_key() {
        return Err("RFC 8032 public-key derivation mismatch".into());
    }
    let generated = signing_key.sign(b"");
    if generated.to_bytes() != expected_signature {
        return Err("RFC 8032 signature generation mismatch".into());
    }
    signing_key
        .verifying_key()
        .verify(b"", &Ed25519Signature::from_bytes(&expected_signature))?;
    for coordinate in 0..6 {
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut region = Region3D::default();
            match coordinate {
                0 => region.min_x_m = invalid,
                1 => region.min_y_m = invalid,
                2 => region.min_z_m = invalid,
                3 => region.max_x_m = invalid,
                4 => region.max_y_m = invalid,
                5 => region.max_z_m = invalid,
                _ => unreachable!(),
            }
            let reference = EvidenceReference {
                region_3d: Some(region),
                ..EvidenceReference::default()
            };
            match validate_evidence_reference(&reference) {
                Err(error) if error.code == "PROFILE_VIOLATION" => {}
                Err(error) => {
                    return Err(format!(
                        "Region3D coordinate {coordinate}: unexpected error {}",
                        error.code
                    )
                    .into())
                }
                Ok(()) => {
                    return Err(format!(
                        "Region3D coordinate {coordinate}: non-finite value was accepted"
                    )
                    .into())
                }
            }
        }
    }
    Ok(())
}

fn negative_cases() -> [(&'static str, &'static str); 13] {
    [
        ("golden_event_nonfinite_region3d.pb", "PROFILE_VIOLATION"),
        ("golden_event_tampered_actor.pb", "HASH_MISMATCH"),
        ("golden_event_tampered_evidence.pb", "HASH_MISMATCH"),
        ("golden_event_tampered_hash.pb", "HASH_MISMATCH"),
        ("golden_event_tampered_payload.pb", "HASH_MISMATCH"),
        ("golden_event_tampered_signature.pb", "SIGNATURE_INVALID"),
        (
            "golden_event_tampered_signature_metadata.pb",
            "SIGNATURE_INVALID",
        ),
        ("golden_event_tampered_time.pb", "HASH_MISMATCH"),
        ("golden_event_truncated.pb", "DECODE_ERROR"),
        (
            "golden_event_unknown_any_payload.pb",
            "NON_CANONICAL_OR_UNKNOWN_FIELDS",
        ),
        (
            "golden_event_unknown_nested.pb",
            "NON_CANONICAL_OR_UNKNOWN_FIELDS",
        ),
        (
            "golden_event_unknown_top_level.pb",
            "NON_CANONICAL_OR_UNKNOWN_FIELDS",
        ),
        ("golden_event_wrong_any_type.pb", "UNSUPPORTED_PAYLOAD"),
    ]
}

fn negative_case_receipt() -> String {
    let mut receipt = String::new();
    for (filename, expected) in negative_cases() {
        writeln!(&mut receipt, "{filename}={expected}").expect("writing String cannot fail");
    }
    receipt
}

fn run(fixture_dir: &Path, output_dir: &Path) -> Result<(), Box<dyn Error>> {
    selftest_algorithms()?;
    fs::create_dir_all(output_dir)?;
    let constructed = construct_signed_event()?;
    let constructed_wire = constructed.encode_to_vec();
    let committed = fs::read(fixture_dir.join("golden_event.pb"))?;
    if constructed_wire != committed {
        return Err("Rust typed construction differs from committed golden bytes".into());
    }
    let verified = verify_wire(&committed)?;
    fs::write(output_dir.join("constructed.pb"), &constructed_wire)?;
    fs::write(
        output_dir.join("canonical-content.pb"),
        canonical_content(&constructed),
    )?;
    fs::write(
        output_dir.join("semantic.txt"),
        semantic_projection(&verified)?,
    )?;
    fs::write(
        output_dir.join("hash.txt"),
        format!("{}\n", hex_encode(&constructed.content_hash)),
    )?;
    fs::write(
        output_dir.join("signature.txt"),
        format!(
            "{}\n",
            hex_encode(
                &constructed
                    .signature
                    .as_ref()
                    .expect("constructed signature")
                    .value
            )
        ),
    )?;

    for (filename, expected) in negative_cases() {
        let wire = fs::read(fixture_dir.join(filename))?;
        match verify_wire(&wire) {
            Err(error) if error.code == expected => {}
            Err(error) => {
                return Err(format!("{filename}: expected {expected}, got {}", error.code).into())
            }
            Ok(_) => {
                return Err(format!("negative fixture unexpectedly verified: {filename}").into())
            }
        }
    }
    fs::write(
        output_dir.join("negative-cases.txt"),
        negative_case_receipt(),
    )?;

    let unknown_wire = fs::read(fixture_dir.join("golden_event_unknown_top_level.pb"))?;
    let lossless = LosslessEnvelope::parse(&unknown_wire)?;
    if semantic_projection(&lossless.typed_view())? != semantic_projection(&verified)? {
        return Err("unknown-bearing typed view changed known semantics".into());
    }
    let forwarded = lossless.forward_bytes();
    if forwarded != unknown_wire {
        return Err("lossless forwarding changed original bytes".into());
    }
    let typed_reencoded = lossless.typed_view().encode_to_vec();
    if typed_reencoded == unknown_wire {
        return Err(
            "Prost unexpectedly retained the unknown field; boundary assumption changed".into(),
        );
    }
    fs::write(output_dir.join("unknown-forwarded.pb"), forwarded)?;
    fs::write(
        output_dir.join("unknown-typed-reencode.pb"),
        typed_reencoded,
    )?;
    fs::write(
        output_dir.join("unknown-behavior.txt"),
        "typed_reencode_preserved=false\nforwarding_strategy=immutable-original-bytes\n",
    )?;
    println!("PASS rust");
    Ok(())
}

fn arguments() -> Result<(PathBuf, PathBuf), Box<dyn Error>> {
    let mut fixture_dir = None;
    let mut output_dir = None;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--fixture-dir" => fixture_dir = arguments.next().map(PathBuf::from),
            "--output-dir" => output_dir = arguments.next().map(PathBuf::from),
            _ => return Err(format!("unknown argument: {argument}").into()),
        }
    }
    Ok((
        fixture_dir.ok_or("--fixture-dir is required")?,
        output_dir.ok_or("--output-dir is required")?,
    ))
}

fn main() -> Result<(), Box<dyn Error>> {
    let (fixture_dir, output_dir) = arguments()?;
    run(&fixture_dir, &output_dir)
}
