//! Explicit local operator commands. Never invoked by receiver startup.
mod capability;
mod consent;
mod runtime_logins;
mod source_policy;
pub use capability::{
    issue_capability, revoke_capability, LocalCapabilityReceipt, LocalRevocationReceipt,
};
pub use consent::{
    admit_consent_source, change_consent, ConsentOperation, LocalConsentReceipt,
    LocalConsentSourceReceipt,
};
pub use runtime_logins::{provision_runtime_logins, LocalRuntimeLoginsReceipt};
pub use source_policy::{install_source_policy, LocalSourcePolicyReceipt};

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use engram_core::entity::ScopeValue;
use serde::{Deserialize, Serialize};
use tokio_postgres::{NoTls, Transaction};
use uuid::Uuid;

use super::{database, pins::Pin};
use crate::homewalk::admission::LocalHomewalkContext;

/// Fixed operator failures never include credentials, source values or SQL.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OperatorError {
    InvalidConfiguration,
    InvalidCommand,
    AccessDenied,
    Conflict,
    Database,
    OutcomeUnknown,
}
impl std::fmt::Display for OperatorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for OperatorError {}
use OperatorError as Error;

impl From<database::ConnectionError> for Error {
    fn from(error: database::ConnectionError) -> Self {
        match error {
            database::ConnectionError::InvalidConfiguration => Self::InvalidConfiguration,
            database::ConnectionError::AccessDenied => Self::AccessDenied,
            database::ConnectionError::Unavailable => Self::Database,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScopeConfiguration {
    contract_version: String,
    database: Pin,
    source_profile: Pin,
    tenant_display_name: String,
    site_display_name: String,
    site_purposes: Vec<String>,
    actors: Vec<RequestedActor>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestedActor {
    actor_id: String,
    actor_type: String,
    display_name: String,
    purposes: Vec<String>,
}

/// Scope registration only; this does not assert receiver readiness or consent.
#[derive(Serialize)]
pub struct LocalScopeReceipt {
    contract_version: &'static str,
    status: &'static str,
    tenant_id: Uuid,
    site_id: Uuid,
    operator_actor_id: Uuid,
    actor_count: usize,
}

/// Register exact explicitly requested local-development identities atomically.
/// Existing rows must agree completely; this never overwrites or resets them.
///
/// # Errors
/// Requires a private pinned command and administrative loopback credential,
/// migrated canonical tables, explicit bounded scope/actors and exact retries.
pub async fn initialize_scope(path: &Path, sha256: &str) -> Result<LocalScopeReceipt, Error> {
    tokio::time::timeout(Duration::from_secs(15), initialize(path, sha256))
        .await
        .map_err(|_| Error::Database)?
}

async fn initialize(path: &Path, sha256: &str) -> Result<LocalScopeReceipt, Error> {
    let raw = Pin {
        path: path.into(),
        sha256: sha256.into(),
    }
    .read(1_048_576, true)
    .await
    .map_err(|_| Error::InvalidConfiguration)?;
    let mut config: ScopeConfiguration =
        serde_json::from_slice(&raw).map_err(|_| Error::InvalidConfiguration)?;
    let profile = config
        .source_profile
        .read(65_536, false)
        .await
        .map_err(|_| Error::InvalidConfiguration)?;
    let context =
        LocalHomewalkContext::decode_profile(&profile).map_err(|_| Error::InvalidConfiguration)?;
    config.validate(&context)?;
    let dsn = config
        .database
        .read(8192, true)
        .await
        .map_err(|_| Error::InvalidConfiguration)?;
    let dsn = std::str::from_utf8(&dsn).map_err(|_| Error::InvalidConfiguration)?;
    let database =
        crate::events::local_database_config(dsn).map_err(|_| Error::InvalidConfiguration)?;
    database::endpoint(&database).map_err(|_| Error::InvalidConfiguration)?;
    if database.get_dbname().is_none() {
        return Err(Error::InvalidConfiguration);
    }
    let (mut client, connection) = database
        .connect(NoTls)
        .await
        .map_err(database::ConnectionError::from)?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    // Scope bootstrap is administrative. The runtime app/consent credentials
    // remain separately constrained by their existing startup and current-use owners.
    let authority = client
        .query_one(
            "SELECT current_user=session_user, (r.rolsuper OR r.rolbypassrls)
         FROM pg_roles r WHERE r.rolname=current_user",
            &[],
        )
        .await
        .map_err(|_| Error::Database)?;
    if (0..2).any(|i| !authority.get::<_, bool>(i)) {
        return Err(Error::AccessDenied);
    }
    // Reject a runtime login before looking up schema objects it cannot use.
    let privileges = client
        .query_one(
            "SELECT has_table_privilege(current_user,'engram.tenants','INSERT'),
         has_table_privilege(current_user,'engram.sites','INSERT'),
         has_table_privilege(current_user,'engram.actors','INSERT')",
            &[],
        )
        .await
        .map_err(|_| Error::Database)?;
    if (0..3).any(|i| !privileges.get::<_, bool>(i)) {
        return Err(Error::AccessDenied);
    }
    let tx = client.transaction().await.map_err(|_| Error::Database)?;
    tx.batch_execute("SET LOCAL lock_timeout='3s'; SET LOCAL statement_timeout='5s'")
        .await
        .map_err(|_| Error::Database)?;
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
        &[&format!(
            "engram.local-homewalk-scope/v1/{}",
            context.tenant_id()
        )],
    )
    .await
    .map_err(|_| Error::Database)?;
    config.register(&tx, &context).await?;
    tx.commit().await.map_err(|_| Error::Database)?;
    Ok(LocalScopeReceipt {
        contract_version: "engram.local-homewalk-scope-receipt/v1",
        status: "SCOPE_REGISTERED",
        tenant_id: context.tenant_id(),
        site_id: context.site_id(),
        operator_actor_id: context.operator_actor_id(),
        actor_count: config.actors.len(),
    })
}

impl ScopeConfiguration {
    fn validate(&mut self, context: &LocalHomewalkContext) -> Result<(), Error> {
        if self.contract_version != "engram.local-homewalk-scope/v1"
            || self.actors.is_empty()
            || self.actors.len() > 64
        {
            return Err(Error::InvalidConfiguration);
        }
        name(&self.tenant_display_name)?;
        name(&self.site_display_name)?;
        purposes(&mut self.site_purposes)?;
        if !self.site_purposes.iter().any(|p| p == context.purpose()) {
            return Err(Error::InvalidConfiguration);
        }
        let mut ids = BTreeSet::new();
        let mut has_operator = false;
        for actor in &mut self.actors {
            let id = uuid(&actor.actor_id)?;
            if !ids.insert(id)
                || !matches!(
                    actor.actor_type.as_str(),
                    "HUMAN" | "SERVICE" | "MODEL" | "ADAPTER" | "EXTERNAL_SYSTEM"
                )
            {
                return Err(Error::InvalidConfiguration);
            }
            name(&actor.display_name)?;
            purposes(&mut actor.purposes)?;
            if actor
                .purposes
                .iter()
                .any(|p| !self.site_purposes.contains(p))
            {
                return Err(Error::InvalidConfiguration);
            }
            if id == context.operator_actor_id() {
                if !matches!(actor.actor_type.as_str(), "HUMAN" | "SERVICE")
                    || !actor.purposes.iter().any(|p| p == context.purpose())
                {
                    return Err(Error::InvalidConfiguration);
                }
                has_operator = true;
            }
        }
        if !has_operator {
            return Err(Error::InvalidConfiguration);
        }
        Ok(())
    }

    async fn register(
        &self,
        tx: &Transaction<'_>,
        context: &LocalHomewalkContext,
    ) -> Result<(), Error> {
        let tenant = context.tenant_id();
        let site = context.site_id();
        tx.execute("INSERT INTO engram.tenants (tenant_id,display_name) VALUES ($1,$2) ON CONFLICT DO NOTHING",
            &[&tenant, &self.tenant_display_name]).await.map_err(|_| Error::Database)?;
        let row = tx
            .query_one(
                "SELECT display_name,status::text FROM engram.tenants WHERE tenant_id=$1",
                &[&tenant],
            )
            .await
            .map_err(|_| Error::Database)?;
        if row.get::<_, String>(0) != self.tenant_display_name
            || row.get::<_, String>(1) != "ACTIVE"
        {
            return Err(Error::Conflict);
        }
        tx.execute("INSERT INTO engram.sites (site_id,tenant_id,display_name,purpose_scope) VALUES ($1,$2,$3,$4) ON CONFLICT DO NOTHING",
            &[&site, &tenant, &self.site_display_name, &self.site_purposes]).await.map_err(|_| Error::Database)?;
        let row = tx.query_opt("SELECT display_name,purpose_scope,retired_at IS NULL FROM engram.sites WHERE tenant_id=$1 AND site_id=$2", &[&tenant,&site])
            .await.map_err(|_| Error::Database)?.ok_or(Error::Conflict)?;
        if row.get::<_, String>(0) != self.site_display_name
            || row.get::<_, Vec<String>>(1) != self.site_purposes
            || !row.get::<_, bool>(2)
        {
            return Err(Error::Conflict);
        }
        let metadata = serde_json::json!({ "local_admission_scope": "local-development-only",
            "source_profile_sha256": hex(context.profile_sha256()) });
        for actor in &self.actors {
            let id = uuid(&actor.actor_id)?;
            tx.execute("INSERT INTO engram.actors (actor_id,tenant_id,site_id,actor_type,display_name,purpose_scope,metadata) VALUES ($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING",
                &[&id,&tenant,&site,&actor.actor_type,&actor.display_name,&actor.purposes,&metadata]).await.map_err(|_| Error::Database)?;
            let row = tx.query_opt("SELECT actor_type,display_name,purpose_scope,metadata FROM engram.actors WHERE tenant_id=$1 AND site_id=$2 AND actor_id=$3", &[&tenant,&site,&id])
                .await.map_err(|_| Error::Database)?.ok_or(Error::Conflict)?;
            if row.get::<_, String>(0) != actor.actor_type
                || row.get::<_, Option<String>>(1).as_deref() != Some(&actor.display_name)
                || row.get::<_, Vec<String>>(2) != actor.purposes
                || row.get::<_, serde_json::Value>(3) != metadata
            {
                return Err(Error::Conflict);
            }
        }
        Ok(())
    }
}

fn name(value: &str) -> Result<(), Error> {
    if value.is_empty()
        || value.len() > 256
        || value.trim() != value
        || value.contains(['\0', '\r', '\n'])
    {
        return Err(Error::InvalidConfiguration);
    }
    Ok(())
}
fn purposes(values: &mut [String]) -> Result<(), Error> {
    if values.is_empty() || values.len() > 64 {
        return Err(Error::InvalidConfiguration);
    }
    for value in values.iter() {
        if value == "*" {
            return Err(Error::InvalidConfiguration);
        }
        ScopeValue::new(value.clone()).map_err(|_| Error::InvalidConfiguration)?;
    }
    values.sort();
    if values.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(Error::InvalidConfiguration);
    }
    Ok(())
}
fn uuid(value: &str) -> Result<Uuid, Error> {
    let id = Uuid::parse_str(value).map_err(|_| Error::InvalidConfiguration)?;
    if id.get_version_num() != 7
        || id.get_variant() != uuid::Variant::RFC4122
        || id.to_string() != value
    {
        return Err(Error::InvalidConfiguration);
    }
    Ok(id)
}
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").expect("String writing is infallible");
        text
    })
}
