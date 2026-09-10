//! Atomic recorder-cut comparisons of genuine canonical structural fixtures.
//! Validator fixtures are not captured Homewalk or source qualification.

use super::*;
use engram_projection_engine::{read_world_memory_diff, WorldDiffRequest};

fn diff_request(before: ExactTimestamp, after: ExactTimestamp) -> WorldDiffRequest {
    WorldDiffRequest::new(
        context(),
        read_request(RebuildPoint::Current, time(5))
            .targets()
            .to_vec(),
        before,
        after,
    )
    .unwrap()
}

#[test]
fn world_diff_requires_strict_exact_record_cuts_and_complete_bounded_keys() {
    let target = read_request(RebuildPoint::Current, time(5)).targets()[0].clone();
    let before = ExactTimestamp::new(1_700_000_000, 1).unwrap();
    let after = ExactTimestamp::new(1_700_000_000, 2).unwrap();
    for (early, late) in [(before, before), (after, before)] {
        assert!(matches!(
            WorldDiffRequest::new(context(), vec![target.clone()], early, late),
            Err(RebuildError::InvalidRequest)
        ));
    }
    assert!(WorldDiffRequest::new(context(), vec![target.clone()], before, after).is_ok());
    assert!(matches!(
        WorldDiffRequest::new(context(), vec![], before, after),
        Err(RebuildError::InputLimitExceeded)
    ));
    assert!(matches!(
        WorldDiffRequest::new(context(), vec![target.clone(); 33], before, after),
        Err(RebuildError::InputLimitExceeded)
    ));
    assert!(matches!(
        WorldDiffRequest::new(context(), vec![target.clone(); 2], before, after),
        Err(RebuildError::InvalidRequest)
    ));
    let foreign = ClaimStoreContext::new(id(9), id(3), id(4), "fixture").unwrap();
    assert!(matches!(
        WorldDiffRequest::new(foreign, vec![target], before, after),
        Err(RebuildError::InvalidRequest)
    ));
}

async fn projected_fixture() -> (String, Client, ClaimId, ExactTimestamp) {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
    seed(&url, &admin_url).await;
    let mut claims = ClaimStore::open_local_candidate(&url, context())
        .await
        .unwrap();
    let claim = append_world_claim(&mut claims, 6, StarterProfile::TraversableV1).await;
    project_at(&url, claim, time(5)).await;
    let admin = connect(&admin_url).await;
    let cut = revision_time(&admin, 1).await;
    (url, admin, claim, cut)
}

async fn project_at(url: &str, claim: ClaimId, evaluated: ExactTimestamp) {
    let mut repository = PostgresProjectionRepository::new(connect(url).await);
    let target = read_request(RebuildPoint::Current, evaluated).targets()[0].clone();
    let result = repository
        .project_key(
            ProjectKeyRequest::new(context(), target, validations_at(claim, evaluated)).unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(result.status(), ProjectKeyStatus::Changed);
}

async fn revision_time(admin: &Client, revision: i64) -> ExactTimestamp {
    let row = admin.query_one(
        "SELECT recorded_at_seconds, recorded_at_nanos FROM engram.belief_history WHERE predicate='traversable' AND projection_revision=$1",
        &[&revision],
    ).await.unwrap();
    ExactTimestamp::new(row.get(0), u32::try_from(row.get::<_, i32>(1)).unwrap()).unwrap()
}

async fn inventory(admin: &Client) -> Vec<(String, Vec<String>)> {
    let tables = admin
        .query(
            "SELECT tablename FROM pg_tables WHERE schemaname='engram' ORDER BY tablename",
            &[],
        )
        .await
        .unwrap();
    let mut state = Vec::new();
    for row in tables {
        let table: String = row.get(0);
        assert!(table
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_'));
        let records = admin.query(&format!("SELECT encode(public.digest(row_to_json(t)::text,'sha256'),'hex') FROM engram.{table} t ORDER BY 1"), &[]).await.unwrap();
        state.push((table, records.into_iter().map(|row| row.get(0)).collect()));
    }
    state
}

#[test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
fn world_memory_diff_preserves_exact_cuts_and_readonly_state() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let (url, admin, claim, first_cut) = projected_fixture().await;
            project_at(&url, claim, time(15)).await;
            let second_cut = revision_time(&admin, 2).await;
            assert!(first_cut < second_cut);
            let before = inventory(&admin).await;
            let mut reader = connect(&url).await;
            let diff = read_world_memory_diff(&mut reader, &diff_request(first_cut, second_cut))
                .await
                .unwrap();
            assert_eq!(diff.read_at(), diff.before().read_at());
            assert_eq!(diff.read_at(), diff.after().read_at());
            assert_eq!(
                diff.before().point(),
                RebuildPoint::RecordedThrough(first_cut)
            );
            assert_eq!(
                diff.after().point(),
                RebuildPoint::RecordedThrough(second_cut)
            );
            let old = diff.before().entries()[0].revision().unwrap();
            let new = diff.after().entries()[0].revision().unwrap();
            assert_eq!(old.projection_revision(), 1);
            assert_eq!(new.projection_revision(), 2);
            assert_eq!(old.recorded_at(), first_cut);
            assert_eq!(new.recorded_at(), second_cut);
            assert_eq!(
                old.snapshot_at(time(5))
                    .unwrap()
                    .selected()
                    .unwrap()
                    .value(),
                &ScalarValue::Boolean(false)
            );
            assert!(new.snapshot_at(time(10)).unwrap().selected().is_none());
            let current =
                read_world_memory(&mut reader, &read_request(RebuildPoint::Current, time(5)))
                    .await
                    .unwrap();
            assert_eq!(
                current.entries()[0].revision().unwrap().belief_history_id(),
                new.belief_history_id()
            );
            let just_before = if first_cut.nanos() == 0 {
                ExactTimestamp::new(first_cut.seconds() - 1, 999_999_999).unwrap()
            } else {
                ExactTimestamp::new(first_cut.seconds(), first_cut.nanos() - 1).unwrap()
            };
            let exact = read_world_memory_diff(&mut reader, &diff_request(just_before, first_cut))
                .await
                .unwrap();
            assert!(exact.before().entries()[0].revision().is_none());
            assert_eq!(
                exact.after().entries()[0]
                    .revision()
                    .unwrap()
                    .projection_revision(),
                1
            );
            assert_eq!(inventory(&admin).await, before);
        });
}

#[test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "Keep the ordered database gate, writer commit, cleanup and both snapshot assertions auditable together"
)]
fn world_memory_diff_keeps_one_snapshot_across_concurrent_projection() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let (url, admin, claim, first_cut) = projected_fixture().await;
            let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
            let gate = connect(&admin_url).await;
            let gate_pid: i32 = gate
                .query_one("SELECT pg_backend_pid()", &[])
                .await
                .unwrap()
                .get(0);
            // Disposable scheduling only: no canonical row or production hook changes.
            // The untagged canonical projector never enters this gate.
            admin
                .batch_execute(
                    "CREATE FUNCTION public.world_diff_test_gate() RETURNS boolean
                 LANGUAGE plpgsql VOLATILE AS $$ BEGIN
                   IF current_setting('application_name') = 'world-diff-paused-reader' THEN
                     PERFORM pg_advisory_xact_lock(7107001);
                   END IF;
                   RETURN true;
                 END $$;
                 CREATE POLICY world_diff_test_pause ON engram.entities
                   AS RESTRICTIVE FOR SELECT TO engram_app
                   USING (public.world_diff_test_gate())",
                )
                .await
                .unwrap();
            gate.query_one("SELECT pg_advisory_lock(7107001)", &[])
                .await
                .unwrap();
            let mut reader = connect(&url).await;
            reader
                .batch_execute(
                    "SET application_name='world-diff-paused-reader'; SET statement_timeout='10s'",
                )
                .await
                .unwrap();
            let reader_pid: i32 = reader
                .query_one("SELECT pg_backend_pid()", &[])
                .await
                .unwrap()
                .get(0);
            let seconds: i64 = admin
                .query_one(
                    "SELECT floor(extract(epoch FROM clock_timestamp()))::bigint + 60",
                    &[],
                )
                .await
                .unwrap()
                .get(0);
            let after_cut = ExactTimestamp::new(seconds, 0).unwrap();
            let request = diff_request(first_cut, after_cut);
            let reading =
                tokio::spawn(async move { read_world_memory_diff(&mut reader, &request).await });
            // Observe the actual database lock, not an elapsed-time guess about
            // which query the reader reached. Its first-cut snapshot is fixed.
            let paused = tokio::time::timeout(std::time::Duration::from_secs(5), async {
                loop {
                    let blockers: Vec<i32> = admin
                        .query_one("SELECT pg_blocking_pids($1)", &[&reader_pid])
                        .await
                        .unwrap()
                        .get(0);
                    if blockers.contains(&gate_pid) {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                }
            })
            .await
            .is_ok();
            let writing = if paused {
                let writer_url = url.clone();
                Some(tokio::spawn(async move {
                    project_at(&writer_url, claim, time(15)).await;
                }))
            } else {
                None
            };
            let writer_result = match writing {
                Some(mut writing) => {
                    let result =
                        tokio::time::timeout(std::time::Duration::from_secs(5), &mut writing).await;
                    if result.is_err() {
                        writing.abort();
                        let _ = writing.await;
                    }
                    Some(result)
                }
                None => None,
            };
            // Always release the owned gate before awaiting or asserting. The
            // reader's xact lock is reentrant on later RLS evaluations.
            gate.query_one("SELECT pg_advisory_unlock(7107001)", &[])
                .await
                .unwrap();
            let read_result = reading.await;
            admin
                .batch_execute(
                    "DROP POLICY world_diff_test_pause ON engram.entities;
                 DROP FUNCTION public.world_diff_test_gate()",
                )
                .await
                .unwrap();
            assert!(
                paused,
                "reader must enter the actual first-cut database gate"
            );
            assert!(
                matches!(writer_result, Some(Ok(Ok(())))),
                "real canonical writer must commit before releasing reader"
            );
            let diff = read_result.unwrap().unwrap();
            assert_eq!(
                diff.before().entries()[0]
                    .revision()
                    .unwrap()
                    .projection_revision(),
                1
            );
            assert_eq!(
                diff.after().entries()[0]
                    .revision()
                    .unwrap()
                    .projection_revision(),
                1
            );
            assert_eq!(diff.before().read_at(), diff.after().read_at());
            let second_cut = revision_time(&admin, 2).await;
            assert!(first_cut < second_cut && second_cut <= after_cut);
            let after_writer = inventory(&admin).await;
            let mut fresh_reader = connect(&url).await;
            let fresh =
                read_world_memory_diff(&mut fresh_reader, &diff_request(first_cut, after_cut))
                    .await
                    .unwrap();
            assert_eq!(
                fresh.before().entries()[0]
                    .revision()
                    .unwrap()
                    .projection_revision(),
                1
            );
            assert_eq!(
                fresh.after().entries()[0]
                    .revision()
                    .unwrap()
                    .projection_revision(),
                2
            );
            assert_eq!(inventory(&admin).await, after_writer);
        });
}

#[test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
fn world_memory_diff_fails_wholly_and_preserves_historical_pointer_independence() {
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
        let (url, mut admin, claim, first_cut) = projected_fixture().await;
        project_at(&url, claim, time(15)).await;
        let second_cut = revision_time(&admin, 2).await;
        let baseline = inventory(&admin).await;
        let mut reader = connect(&url).await;
        let request = diff_request(first_cut, second_cut);
        // Coherent byte/hash tampering at only the later cut cannot yield a
        // successful first half or be mistaken for a missing historical key.
        let original: Vec<u8> = admin.query_one("SELECT canonical_v1_bytes FROM engram.belief_history WHERE predicate='traversable' AND projection_revision=2", &[]).await.unwrap().get(0);
        let mut corrupt = original.clone();
        corrupt[0] ^= 1;
        let statement = "UPDATE engram.belief_history SET canonical_v1_bytes=$1::bytea, canonical_v1_sha256=public.digest($1::bytea,'sha256'), projection_output_sha256=public.digest($1::bytea,'sha256') WHERE predicate='traversable' AND projection_revision=2";
        corrupt_test_row(&mut admin, statement, &corrupt).await;
        let corrupted = read_world_memory_diff(&mut reader, &request).await;
        corrupt_test_row(&mut admin, statement, &original).await;
        assert!(matches!(corrupted, Err(RebuildError::InvalidStoredState)));
        assert_eq!(inventory(&admin).await, baseline);

        // A missing first requested key must not turn a later hidden parent
        // into a partial successful result. Entity visibility is enforced by
        // the real replay join, not the audited source-policy shape check.
        let mut targets = read_request(RebuildPoint::Current, time(5)).targets().to_vec();
        targets.push(StarterProjectionTarget::new(entity(15), Predicate::new("owned_by").unwrap(), scope(), StarterProfile::OwnedByV1, time(5)));
        let multi = WorldDiffRequest::new(context(), targets, first_cut, second_cut).unwrap();
        let pristine = read_world_memory_diff(&mut reader, &multi).await.unwrap();
        assert!(pristine.before().entries()[0].revision().is_none());
        admin.batch_execute("CREATE POLICY world_diff_hidden_parent ON engram.entities AS RESTRICTIVE FOR SELECT TO engram_app USING (false)").await.unwrap();
        let hidden = read_world_memory_diff(&mut reader, &multi).await;
        admin.batch_execute("DROP POLICY world_diff_hidden_parent ON engram.entities").await.unwrap();
        assert!(matches!(hidden, Err(RebuildError::ImmutableInputUnavailable)));
        assert_eq!(inventory(&admin).await, baseline);

        // Only current reads depend on the mutable materialized pointer.
        let original: Uuid = admin.query_one("SELECT latest_belief_history_id FROM engram.beliefs_current WHERE predicate='traversable'", &[]).await.unwrap().get(0);
        let statement = "UPDATE engram.beliefs_current SET latest_belief_history_id=$1 WHERE predicate='traversable'";
        corrupt_test_row(&mut admin, statement, &id(99)).await;
        let current = read_world_memory(&mut reader, &read_request(RebuildPoint::Current, time(5))).await;
        let historical = read_world_memory_diff(&mut reader, &request).await;
        corrupt_test_row(&mut admin, statement, &original).await;
        assert!(matches!(current, Err(RebuildError::InvalidStoredState)));
        let historical = historical.unwrap();
        assert_eq!(historical.before().entries()[0].revision().unwrap().projection_revision(), 1);
        assert_eq!(historical.after().entries()[0].revision().unwrap().projection_revision(), 2);
        assert_eq!(inventory(&admin).await, baseline);
    });
}
