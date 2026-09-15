//! The configured receiver consumes a BRIDGE Event signed by the installed public SDK.

use super::*;

const SIGN: &str = r"
import base64, json, pathlib, sys
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from engram import crypto
from engram.crypto import KeyValidity, SigningKeyRecord, VerificationKeyRecord, admit_event_wire, sign, verify
installation = pathlib.Path.cwd().resolve()
assert pathlib.Path(crypto.__file__).resolve().is_relative_to(installation / 'venv')
request = json.load(sys.stdin)
original = base64.b64decode(request['event'], validate=True)
key = Ed25519PrivateKey.from_private_bytes(bytes.fromhex(request['fixture_seed']))
validity = KeyValidity(1_700_000_000, 0, 1_900_000_000, 0)
admitted = admit_event_wire(original)
signed = sign(admitted, SigningKeyRecord(key, validity))
verified = verify(admit_event_wire(signed.wire), VerificationKeyRecord(key.public_key(), validity))
assert verified.event.payload.value == admitted.event.payload.value
print(base64.b64encode(signed.wire).decode('ascii'))
";

pub(super) async fn sign(f: &PersonalFixture, cli: &client::Cli, identity: Uuid) -> Vec<u8> {
    let actor = fixture::id(&f.all["source_actors"]["bridge"]);
    let original = fixture::unsigned(
        &f.all,
        actor,
        identity.as_bytes(),
        personal_source_verification_schema_registrations()[0],
        f.assertion.encode_to_vec(),
        vec![],
    );
    // This is the existing explicitly provisioned synthetic actor key. Signing
    // neither creates a source-policy entry nor grants a receiver capability.
    let input = serde_json::to_vec(&json!({
        "event": STANDARD.encode(&original),
        "fixture_seed": crate::source_import::hex(&fixture::key(actor).to_bytes()),
    }))
    .unwrap();
    let mut command = std::process::Command::new(cli.installation.0.join("venv/bin/python"));
    command
        .env_clear()
        .current_dir(&cli.installation.0)
        .args(["-I", "-c", SIGN]);
    let output =
        tokio::task::spawn_blocking(move || client::run_private_command(command, &input, &[]))
            .await
            .unwrap();
    assert!(
        output.0 && output.2.is_empty(),
        "installed BRIDGE signer: {}",
        String::from_utf8_lossy(&output.2)
    );
    let signed = STANDARD
        .decode(std::str::from_utf8(&output.1).unwrap().trim())
        .unwrap();
    let mut decoded = engram_core::proto::EventEnvelope::decode(signed.as_slice()).unwrap();
    assert!(decoded.signature.is_some() && decoded.content_hash.len() == 32);
    decoded.signature = None;
    decoded.content_hash.clear();
    assert_eq!(decoded.encode_to_vec(), original);
    println!("personal_bridge_signing=installed_public_sdk_exact_payload_and_outer_content");
    signed
}
