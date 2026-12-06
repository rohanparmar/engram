//! Scoped local worker for the canonical Postgres belief projector.
use engram_hub::claims::{
    local_database_config, scope_claim_transaction, ClaimStore, ClaimStoreContext, PageLimit,
};
use engram_projection_engine::{PostgresProjectionRepository, ProjectKeyStatus, ProjectionError};
use std::{env, process::ExitCode, time::Duration};
use tokio_postgres::{Client, Config, NoTls};

const USAGE: &str = "engram-projection-engine [--check-ready | --once | --help]";
type Result<T> = std::result::Result<T, &'static str>;

async fn connect(config: &Config) -> Result<Client> {
    let (client, driver) = config
        .connect(NoTls)
        .await
        .map_err(|_| "projection database unavailable")?;
    tokio::spawn(async move {
        let _ = driver.await;
    });
    Ok(client)
}

async fn check_ready(client: &mut Client, scope: &ClaimStoreContext) -> Result<()> {
    let tx = client
        .transaction()
        .await
        .map_err(|_| "projection database unavailable")?;
    scope_claim_transaction(&tx, scope)
        .await
        .map_err(|_| "projection scope unavailable")?;
    tx.batch_execute(
        "SELECT claim_contract_version FROM engram.claims LIMIT 0;
        SELECT stable_belief_key_bytes FROM engram.beliefs_current LIMIT 0;
        SELECT replay_input_validator_count FROM engram.belief_history LIMIT 0;
        SELECT belief_history_id FROM engram.belief_projection_outbox LIMIT 0",
    )
    .await
    .map_err(|_| "projection schema unavailable")?;
    tx.commit()
        .await
        .map_err(|_| "projection database unavailable")
}

async fn sweep(
    store: &mut ClaimStore,
    repo: &mut PostgresProjectionRepository,
    context: &ClaimStoreContext,
) -> Result<(u64, u64)> {
    let mut cursor = None;
    let mut changed = 0;
    let mut deferred = 0;
    loop {
        let page = store
            .list_canonical_claims(cursor, PageLimit::new(16).expect("valid page size"))
            .await
            .map_err(|_| "canonical claim discovery failed")?;
        for claim in page.claims() {
            match repo.reconcile_claim(context, claim).await {
                Ok(Some(o)) if o.status() == ProjectKeyStatus::Changed => changed += 1,
                Ok(_) => {}
                Err(ProjectionError::Database) => return Err("projection database unavailable"),
                Err(_) => deferred += 1,
            }
        }
        cursor = page.next_cursor();
        if cursor.is_none() {
            break;
        }
    }
    Ok((changed, deferred))
}

async fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let mode = match args.as_slice() {
        [] => "worker",
        [flag] if flag == "--help" => {
            println!("{USAGE}");
            return Ok(());
        }
        [flag] if flag == "--once" || flag == "--check-ready" => flag,
        _ => return Err(USAGE),
    };
    let var = |key| env::var(key).map_err(|_| key);
    let id = |key| var(key)?.parse().map_err(|_| key);
    let dsn = var("ENGRAM_DATABASE_URL")?;
    let mut config =
        local_database_config(&dsn).map_err(|_| "invalid local ENGRAM_DATABASE_URL")?;
    config.connect_timeout(Duration::from_secs(2));
    let context = ClaimStoreContext::new(
        id("ENGRAM_TENANT_ID")?,
        id("ENGRAM_SITE_ID")?,
        id("ENGRAM_ACTOR_ID")?,
        var("ENGRAM_PURPOSE")?,
    )
    .map_err(|_| "invalid projection scope")?;
    let mut client = connect(&config).await?;
    tokio::time::timeout(Duration::from_secs(3), check_ready(&mut client, &context))
        .await
        .map_err(|_| "projection readiness timeout")??;
    if mode == "--check-ready" {
        println!("ready");
        return Ok(());
    }
    let mut repo = PostgresProjectionRepository::new(client);
    let mut store = ClaimStore::open_local_candidate(&dsn, context.clone())
        .await
        .map_err(|_| "claim store unavailable")?;
    let mut interval = tokio::time::interval(Duration::from_secs(5));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        interval.tick().await;
        let (changed, deferred) = sweep(&mut store, &mut repo, &context).await?;
        if changed > 0 || mode == "--once" {
            println!("changed projections: {changed}");
        }
        if deferred != 0 {
            eprintln!("deferred projections: {deferred}");
            if mode == "--once" {
                return Err("at least one projection remains pending");
            }
        }
        if mode == "--once" {
            return Ok(());
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
