//! Real previous binary and two observed `PostgreSQL` lock schedules.
use super::*;
use std::process::{Command, Stdio};
use std::time::Duration;

pub(super) fn start_frozen(f: &PersonalFixture) -> Process {
    let binary = std::env::var_os("ENGRAM_HOMEWALK_HISTORY_BASELINE_BINARY")
        .expect("explicit separately built previous receiver is required");
    let digest = std::env::var("ENGRAM_HOMEWALK_HISTORY_BASELINE_SHA256")
        .expect("explicit previous receiver SHA256 is required");
    assert!(std::path::Path::new(&binary).is_absolute());
    assert_eq!(sha(&std::fs::read(&binary).unwrap()), digest);
    let config = f.files.receiving();
    assert_eq!(
        config["contract_version"],
        "engram.local-homewalk-receiving/v6"
    );
    let receiving = material::pin(
        &f.directory.0,
        "previous-receiving.json",
        &serde_json::to_vec(&config).unwrap(),
    );
    let template = f.command();
    let mut command = Command::new(binary);
    command
        .env_clear()
        .args(template.get_args())
        .envs(
            template
                .get_envs()
                .map(|(key, value)| (key, value.expect("explicit test environment"))),
        )
        .env(
            crate::native_startup::RECEIVING_FILE,
            receiving["path"].as_str().unwrap(),
        )
        .env(
            crate::native_startup::RECEIVING_SHA,
            receiving["sha256"].as_str().unwrap(),
        )
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    println!("previous_image_reader_sha256={digest}");
    Process::start(command)
}

pub(super) async fn blocked_by(
    admin: &tokio_postgres::Client,
    blocker: i32,
    advisory: bool,
) -> i32 {
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let rows = admin
                .query(
                    "SELECT pid FROM pg_stat_activity WHERE datname=current_database()
                AND wait_event_type='Lock' AND $1=ANY(pg_blocking_pids(pid))
                AND (NOT $2 OR EXISTS(SELECT 1 FROM pg_locks l WHERE l.pid=pg_stat_activity.pid
                    AND l.locktype='advisory' AND NOT l.granted))",
                    &[&blocker, &advisory],
                )
                .await
                .unwrap();
            if let Some(row) = rows.first() {
                assert_eq!(rows.len(), 1, "one controlled request must reach this lock");
                return row.get(0);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("observe the actual request lock before its lock timeout")
}

pub(super) async fn ordered_read_and_correction(
    f: &PersonalFixture,
    writer: &Process,
    reader: &Process,
    object: &str,
    path: &str,
    read_first: bool,
) -> (StatusCode, Vec<u8>) {
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut blocker = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let tx = blocker.transaction().await.unwrap();
    let blocker_pid: i32 = tx
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    tx.query_one(
        "SELECT entity_id FROM engram.entities WHERE entity_id=$1 FOR UPDATE",
        &[&Uuid::parse_str(object).unwrap()],
    )
    .await
    .unwrap();
    let start_read = || {
        let address = reader.address;
        let secret = f.capabilities["memory"].clone();
        let object = object.to_owned();
        tokio::spawn(async move { query_at(address, &secret, &object, false).await })
    };
    let start_write = || {
        let address = writer.address;
        let secret = f.capabilities["import"].clone();
        let path = path.to_owned();
        tokio::spawn(async move { post(address, &path, VERSION, &secret, vec![], None).await })
    };
    let (read, write, leader, follower) = if read_first {
        let read = start_read();
        let leader = blocked_by(&admin, blocker_pid, false).await;
        let write = start_write();
        let follower = blocked_by(&admin, leader, true).await;
        (read, write, leader, follower)
    } else {
        let write = start_write();
        let leader = blocked_by(&admin, blocker_pid, false).await;
        let read = start_read();
        let follower = blocked_by(&admin, leader, true).await;
        (read, write, leader, follower)
    };
    assert!(!read.is_finished() && !write.is_finished());
    tx.rollback().await.unwrap();
    let (read, write) =
        tokio::time::timeout(Duration::from_secs(15), async { tokio::join!(read, write) })
            .await
            .unwrap();
    let (read, write) = (read.unwrap(), write.unwrap());
    assert_eq!(
        write.0,
        StatusCode::OK,
        "correction must commit after the controlled lock releases"
    );
    if read_first {
        assert_eq!(
            read.0,
            StatusCode::OK,
            "the already-running original read completes before correction"
        );
        let value: Value = serde_json::from_slice(&read.1).unwrap();
        assert_eq!(value["items"][0]["effects"]["object_entity_id"], object);
    } else {
        assert_eq!(
            read.0,
            StatusCode::CONFLICT,
            "the old reader must reject committed CORRECTS lineage after its wait"
        );
        let failure = engram_core::proto::HomewalkFailure::decode(read.1.as_slice()).unwrap();
        assert_eq!(
            failure.reason,
            engram_core::proto::HomewalkFailureReason::DigestConflict as i32
        );
        assert!(!String::from_utf8_lossy(&read.1).contains(object));
    }
    println!(
        "image_history_lock_order={}",
        json!({"read_first":read_first,
        "entity_blocker_pid":blocker_pid,"leader_pid":leader,"advisory_waiter_pid":follower,
        "read_status":read.0.as_u16(),"correction_status":write.0.as_u16()})
    );
    write
}
