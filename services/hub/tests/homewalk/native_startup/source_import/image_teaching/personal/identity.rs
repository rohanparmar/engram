//! Candidate-free identity decisions must not assert a place relationship.
use super::*;
use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use engram_core::homewalk_image_identity::{image_identity_schema_registrations, VERSION};
use engram_core::proto::{homewalk_image_entity_intent::Decision, HomewalkHumanImageIdentity};
use hyper_util::{client::legacy::Client, rt::TokioExecutor};

#[path = "identity/refusals.rs"]
mod refusals;

const ADMISSION: &str = "engram.homewalk-human-image-identity-admission/v1";

async fn read(f: &PersonalFixture, process: &Process, path: &str) -> (StatusCode, Value) {
    let client = Client::builder(TokioExecutor::new()).build_http::<Body>();
    let response = client
        .request(
            Request::get(format!("http://{}{path}", process.address))
                .header("x-engram-homewalk-contract", VERSION)
                .header("x-engram-memory-capability", &f.capabilities["memory"])
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.headers()["cache-control"], "no-store");
    let status = response.status();
    let wire = to_bytes(Body::new(response.into_body()), 1_048_576)
        .await
        .unwrap();
    (status, serde_json::from_slice(&wire).unwrap_or(Value::Null))
}

const SDK: &str = r"
import base64, json, pathlib, sys
from engram import homewalk_image_identity_client as identity
from engram.homewalk_client import ImportClientError
from engram.homewalk_client_cli import _error
from engram.v1.common_pb2 import Scope
assert pathlib.Path(identity.__file__).resolve().is_relative_to(pathlib.Path.cwd() / 'venv')
v=json.load(sys.stdin)
scope=Scope.FromString(base64.b64decode(v['scope'],validate=True))
try:
    if v['operation']=='admit':
        result=identity.admit_image_identity(v['api'],v['review'],base64.b64decode(v['event'],validate=True),scope)
    elif v['operation']=='consume':
        result=identity.consume_image_identity(v['api'],v['import'],v['import_id'],v['assertion_id'])
    else:
        result=identity.read_image_identity(v['api'],v['memory'],scope,v['import_id'],v['assertion_id'])
except ImportClientError as error:
    _error(error.code,error.outcome_unknown,error.status,error.failure)
    raise SystemExit(1)
print(json.dumps(result.report,separators=(',',':'),allow_nan=False))
";

async fn sdk(
    f: &PersonalFixture,
    cli: &client::Cli,
    process: &Process,
    operation: &str,
    assertion: &HomewalkHumanImageIdentity,
    id: Uuid,
    wire: &[u8],
) -> (bool, Vec<u8>, Vec<u8>) {
    let input=serde_json::to_vec(&json!({"operation":operation,"api":format!("http://{}",process.address),
        "scope":STANDARD.encode(assertion.scope.as_ref().unwrap().encode_to_vec()),"event":STANDARD.encode(wire),
        "import_id":Uuid::from_slice(&assertion.source_import_id).unwrap(),"assertion_id":id,
        "review":f.capabilities["review"],"import":f.capabilities["import"],"memory":f.capabilities["memory"]})).unwrap();
    let secrets = [
        f.capabilities["review"].clone(),
        f.capabilities["import"].clone(),
        f.capabilities["memory"].clone(),
    ];
    let mut command = std::process::Command::new(cli.installation.0.join("venv/bin/python"));
    command
        .env_clear()
        .current_dir(&cli.installation.0)
        .args(["-I", "-c", SDK]);
    tokio::task::spawn_blocking(move || {
        client::run_private_command(
            command,
            &input,
            &secrets.iter().map(String::as_str).collect::<Vec<_>>(),
        )
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "pinned bounded originals, public identity API and dedicated owned PostgreSQL restart"]
#[allow(
    clippy::too_many_lines,
    reason = "ordered public SDK admission, identity retry, cold database read and revocation share one owned fixture"
)]
async fn personal_image_identity_preserves_teaching_after_database_restart() {
    let cli = tokio::task::spawn_blocking(client::install_cli)
        .await
        .unwrap();
    let f = PersonalFixture::with_permissions(FixtureProfile::Bounded22ba9d8, false, true).await;
    let mut process = Process::start(f.files.command());
    let command = f.admit(&cli, &process).await;
    f.files.assert_redacted(&process.stop());
    let mut process = f.start();
    let imported = post(
        process.address,
        "/v2/homewalk/source-imports",
        IMPORT,
        &f.capabilities["import"],
        command.encode_to_vec(),
        Some("identity-source"),
    )
    .await;
    assert_eq!(imported.0, StatusCode::OK);
    let receipt = HomewalkSourceImportReceipt::decode(imported.1.as_slice()).unwrap();
    assert_eq!(receipt.phase, 3);
    let teaching = f.teaching(&command, &receipt);
    std::fs::write(&cli.scope, teaching.scope.as_ref().unwrap().encode_to_vec()).unwrap();
    let (_, taught) = correction::teach(&f, &process, &teaching).await;
    let mut intent = teaching.place.clone().unwrap();
    let Some(Decision::CreateDistinct(named)) = intent.decision.as_mut() else {
        panic!("named fixture place")
    };
    named.name = "window desk".into();
    let assertion = HomewalkHumanImageIdentity {
        contract_version: VERSION.into(),
        scope: teaching.scope.clone(),
        source_import_id: receipt.import_id.clone(),
        source_import_request_sha256: receipt.request_sha256.clone(),
        image: teaching.image.clone(),
        entity_type: 4,
        identity: Some(intent),
    };
    let id = Uuid::now_v7();
    let wire = fixture::signed(
        &f.all,
        fixture::id(&f.all["source_actors"]["human"]),
        id.as_bytes(),
        image_identity_schema_registrations()[0],
        assertion.encode_to_vec(),
        vec![],
    );
    let admitted = sdk(&f, &cli, &process, "admit", &assertion, id, &wire).await;
    assert!(
        admitted.0 && admitted.2.is_empty(),
        "installed identity admission: {}",
        String::from_utf8_lossy(&admitted.2)
    );
    let path = format!(
        "/v2/homewalk/source-imports/{}/image-identities/{id}",
        Uuid::from_slice(&receipt.import_id).unwrap()
    );
    // Admission alone grants no canonical effects and GET must not repair them.
    assert_eq!(read(&f, &process, &path).await.0, StatusCode::FORBIDDEN);
    let result = sdk(&f, &cli, &process, "consume", &assertion, id, &[]).await;
    assert!(
        result.0 && result.2.is_empty(),
        "installed identity consume: {}",
        String::from_utf8_lossy(&result.2)
    );
    let stored: Value = serde_json::from_slice(&result.1).unwrap();
    assert_eq!(stored["phase"], "IDENTITY_STORED");
    assert_eq!(stored["entity_type"], "PLACE");
    assert!(stored["effects"]["claim_id"].is_null());
    assert_ne!(
        stored["effects"]["entity_id"],
        taught["effects"]["place_entity_id"]
    );
    let replay = post(
        process.address,
        &path,
        VERSION,
        &f.capabilities["import"],
        vec![],
        None,
    )
    .await;
    assert_eq!(replay.0, StatusCode::OK);
    assert_eq!(serde_json::from_slice::<Value>(&replay.1).unwrap(), stored);
    f.files.assert_redacted(&process.stop());
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let _admin = crate::native_startup::cold_client::restart_owned_database(admin).await;
    let mut cold = f.start();
    let reopened = sdk(&f, &cli, &cold, "read", &assertion, id, &[]).await;
    assert!(
        reopened.0 && reopened.2.is_empty(),
        "installed identity read: {}",
        String::from_utf8_lossy(&reopened.2)
    );
    let reopened: Value = serde_json::from_slice(&reopened.1).unwrap();
    assert_eq!(reopened["effects"], stored["effects"]);
    assert_eq!(reopened["name"], "window desk");
    assert_eq!(reopened["independently_observed"], false);
    assert_eq!(reopened["relationship_asserted"], false);
    assert_eq!(
        reopened["image"]["clocks"]["source_time"]["uncertainty_ns"],
        "18446744073709551615"
    );
    let query = f
        .memory(
            &cli,
            &cold,
            "personal-query",
            &["--object-name", "red camera"],
        )
        .await;
    assert!(query.0 && query.2.is_empty(), "{query:?}");
    let memory: Value = serde_json::from_slice(&query.1).unwrap();
    assert_eq!(memory["items"].as_array().unwrap().len(), 1);
    assert_eq!(memory["items"][0]["effects"], taught["effects"]);
    assert_eq!(memory["items"][0]["place_name"], "entry cabinet");
    f.revoke("memory").await;
    client::remote_refusal(
        &sdk(&f, &cli, &cold, "read", &assertion, id, &[]).await,
        403,
    );
    f.files.assert_redacted(&cold.stop());
}
