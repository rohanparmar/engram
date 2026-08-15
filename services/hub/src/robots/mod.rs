//! Immutable local-development `RobotManifest` registry.

use std::error::Error;
use std::fmt::{Display, Formatter};
use std::net::IpAddr;
use std::str::FromStr as _;

use chrono::{DateTime, Utc};
use engram_core::robot_manifest::{CompatibilityDiff, ManifestError, ValidatedRobotManifest};
use tokio_postgres::config::Host;
use tokio_postgres::{Config, IsolationLevel, NoTls, Row, Transaction};
use uuid::Uuid;

use crate::append::TrustedEventScope;
use crate::events::{scope_transaction, SiteEventContext};

const MAX_ACTIVE_MANIFESTS: i64 = 256;

/// Stable failures for the concrete `PostgreSQL` registry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RobotRegistryError {
    /// The configured endpoint is not a loopback/Unix-socket `PostgreSQL` database.
    LocalDatabaseRequired,
    /// The validated manifest does not match the transport-owned robot Scope.
    RobotMismatch,
    /// The Scope robot is absent, invisible, or not registered as a robot actor.
    RobotActorRequired,
    /// The same immutable version was previously registered with other bytes.
    VersionConflict,
    /// An older inactive version was presented and will not be silently reactivated.
    HistoricalVersion,
    /// A compiler/planner token no longer names the active manifest generation.
    StaleToken,
    /// `PostgreSQL` failed the operation.
    Database,
    /// Durable rows could not be decoded back into their validated form.
    InvalidStoredState,
    /// A bounded Inspector/list read exceeded its result ceiling.
    ResourceLimit,
}

impl Display for RobotRegistryError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::LocalDatabaseRequired => "robot registry requires loopback PostgreSQL",
            Self::RobotMismatch => "manifest robot does not match trusted Scope",
            Self::RobotActorRequired => "manifest registration requires a visible ROBOT actor",
            Self::VersionConflict => "manifest version is already bound to different bytes",
            Self::HistoricalVersion => {
                "historical manifest versions are never silently reactivated"
            }
            Self::StaleToken => "active robot manifest token is stale",
            Self::Database => "robot registry database operation failed",
            Self::InvalidStoredState => "robot registry stored state is invalid",
            Self::ResourceLimit => "robot registry read exceeded its bounded result limit",
        })
    }
}

impl Error for RobotRegistryError {}

impl From<tokio_postgres::Error> for RobotRegistryError {
    fn from(_: tokio_postgres::Error) -> Self {
        Self::Database
    }
}

impl From<ManifestError> for RobotRegistryError {
    fn from(_: ManifestError) -> Self {
        Self::InvalidStoredState
    }
}

/// Cache/binding identity for one active manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActiveManifestToken {
    /// Robot identity.
    pub robot_id: Uuid,
    /// Exact active immutable version.
    pub manifest_version: String,
    /// Monotonic activation generation for cache invalidation.
    pub activation_generation: u64,
    /// Local storage digest of the retained known-field manifest bytes.
    pub manifest_storage_sha256: [u8; 32],
}

/// Whether registration inserted a new version or replayed the exact active one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RegistrationApplication {
    /// New immutable version inserted and activated.
    Inserted,
    /// Exact active version/digest replayed without a generation bump.
    Idempotent,
}

/// Committed registration receipt.
#[derive(Clone, Debug, PartialEq)]
pub struct RegistrationReceipt {
    /// First application versus exact replay.
    pub application: RegistrationApplication,
    /// Previous active version, if this activation superseded one.
    pub previous_version: Option<String>,
    /// New active cache token.
    pub active: ActiveManifestToken,
    /// Conservative capability diff from the previous active version.
    pub compatibility: Option<CompatibilityDiff>,
}

/// One active manifest projected from immutable storage.
#[derive(Clone, PartialEq)]
pub struct ActiveRobotManifest {
    /// Active compiler/planner cache token.
    pub token: ActiveManifestToken,
    /// Validated active capabilities.
    pub manifest: ValidatedRobotManifest,
    /// Durable version registration time.
    pub registered_at: DateTime<Utc>,
    /// Integrity remains unverified until the protocol defines a canonical preimage.
    pub integrity_verified: bool,
}

/// Concrete local-development `PostgreSQL` registry.
#[derive(Clone)]
pub struct RobotRegistry {
    database_url: String,
    scope: TrustedEventScope,
    context: SiteEventContext,
}

impl RobotRegistry {
    /// Validates the local endpoint and retains one trusted registration Scope.
    ///
    /// # Errors
    ///
    /// Returns [`RobotRegistryError::LocalDatabaseRequired`] for remote or
    /// malformed endpoints.
    pub fn open_local_candidate(
        database_url: &str,
        scope: TrustedEventScope,
    ) -> Result<Self, RobotRegistryError> {
        validate_local_database(database_url)?;
        let context = SiteEventContext::new(
            scope.tenant_id(),
            scope.site_id(),
            scope.principal_id(),
            scope.purpose(),
        )
        .map_err(|_| RobotRegistryError::InvalidStoredState)?;
        Ok(Self {
            database_url: database_url.to_owned(),
            scope,
            context,
        })
    }

    /// Inserts an immutable version and atomically makes it active.
    ///
    /// Exact active replay is idempotent. A same-version/different-digest
    /// registration conflicts permanently, and a historical version is never
    /// silently reactivated.
    ///
    /// # Errors
    ///
    /// Returns [`RobotRegistryError`] for Scope, idempotency, database, or
    /// stored-state violations.
    pub async fn register_manifest(
        &self,
        manifest: &ValidatedRobotManifest,
    ) -> Result<RegistrationReceipt, RobotRegistryError> {
        let robot_id = Uuid::from_bytes(manifest.identity().robot_id().into_bytes());
        if robot_id != self.scope.robot_id() {
            return Err(RobotRegistryError::RobotMismatch);
        }
        let (mut client, connection) = tokio_postgres::connect(&self.database_url, NoTls).await?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        let transaction = client
            .build_transaction()
            .isolation_level(IsolationLevel::Serializable)
            .start()
            .await?;
        scope_transaction(&transaction, &self.context)
            .await
            .map_err(|_| RobotRegistryError::Database)?;
        lock_robot(&transaction, &self.scope).await?;
        require_robot_actor(&transaction, &self.scope).await?;

        let active = load_active_for_update(&transaction, &self.scope).await?;
        let manifest_version = manifest.identity().manifest_version();
        let storage_sha256 = manifest.identity().storage_digest();
        let existing = load_version_digest(
            &transaction,
            self.scope.tenant_id(),
            self.scope.site_id(),
            robot_id,
            manifest_version,
        )
        .await?;
        if let Some(existing_digest) = existing {
            if existing_digest != *storage_sha256 {
                return Err(RobotRegistryError::VersionConflict);
            }
            let Some(active) = active else {
                return Err(RobotRegistryError::InvalidStoredState);
            };
            if active.token.manifest_version != manifest_version {
                return Err(RobotRegistryError::HistoricalVersion);
            }
            transaction.commit().await?;
            return Ok(RegistrationReceipt {
                application: RegistrationApplication::Idempotent,
                previous_version: None,
                active: active.token,
                compatibility: None,
            });
        }

        insert_version(&transaction, &self.scope, manifest).await?;
        let (previous_version, compatibility, active_token) = if let Some(active) = active {
            let compatibility = active.manifest.diff(manifest)?;
            let generation = active
                .token
                .activation_generation
                .checked_add(1)
                .ok_or(RobotRegistryError::InvalidStoredState)?;
            update_active(&transaction, &self.scope, manifest_version, generation).await?;
            (
                Some(active.token.manifest_version),
                Some(compatibility),
                ActiveManifestToken {
                    robot_id,
                    manifest_version: manifest_version.to_owned(),
                    activation_generation: generation,
                    manifest_storage_sha256: *storage_sha256,
                },
            )
        } else {
            insert_active(&transaction, &self.scope, manifest_version).await?;
            (
                None,
                None,
                ActiveManifestToken {
                    robot_id,
                    manifest_version: manifest_version.to_owned(),
                    activation_generation: 1,
                    manifest_storage_sha256: *storage_sha256,
                },
            )
        };
        transaction.commit().await?;
        Ok(RegistrationReceipt {
            application: RegistrationApplication::Inserted,
            previous_version,
            active: active_token,
            compatibility,
        })
    }

    /// Requires an exact current compiler/planner cache token.
    ///
    /// # Errors
    ///
    /// Returns [`RobotRegistryError::StaleToken`] after any activation changes
    /// version, generation, or storage digest.
    pub async fn require_current(
        &self,
        token: &ActiveManifestToken,
    ) -> Result<(), RobotRegistryError> {
        if token.robot_id != self.scope.robot_id() {
            return Err(RobotRegistryError::RobotMismatch);
        }
        let (mut client, connection) = tokio_postgres::connect(&self.database_url, NoTls).await?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        let transaction = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .start()
            .await?;
        scope_transaction(&transaction, &self.context)
            .await
            .map_err(|_| RobotRegistryError::Database)?;
        let current = load_active_for_update(&transaction, &self.scope)
            .await?
            .ok_or(RobotRegistryError::StaleToken)?;
        transaction.commit().await?;
        if current.token == *token {
            Ok(())
        } else {
            Err(RobotRegistryError::StaleToken)
        }
    }
}

/// Reads the bounded active manifest projection inside an already-scoped transaction.
///
/// # Errors
///
/// Returns [`RobotRegistryError`] for database, resource, or stored-state failures.
pub async fn list_active_manifests_in_scoped_transaction(
    transaction: &Transaction<'_>,
) -> Result<Vec<ActiveRobotManifest>, RobotRegistryError> {
    let rows = transaction
        .query(
            "SELECT active.robot_id, active.active_manifest_version,
                    active.activation_generation::text,
                    version.manifest_wire, version.manifest_storage_sha256,
                    version.registered_at, version.integrity_verified
             FROM engram.robot_manifest_active AS active
             JOIN engram.robot_manifest_versions AS version
               ON version.tenant_id = active.tenant_id
              AND version.site_id = active.site_id
              AND version.robot_id = active.robot_id
              AND version.manifest_version = active.active_manifest_version
             ORDER BY active.robot_id
             LIMIT $1",
            &[&(MAX_ACTIVE_MANIFESTS + 1)],
        )
        .await?;
    if i64::try_from(rows.len()).map_err(|_| RobotRegistryError::ResourceLimit)?
        > MAX_ACTIVE_MANIFESTS
    {
        return Err(RobotRegistryError::ResourceLimit);
    }
    rows.iter().map(active_from_row).collect()
}

async fn lock_robot(
    transaction: &Transaction<'_>,
    scope: &TrustedEventScope,
) -> Result<(), RobotRegistryError> {
    let identity = format!(
        "{}:{}:{}",
        scope.tenant_id(),
        scope.site_id(),
        scope.robot_id()
    );
    transaction
        .query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended($1::text, 0))",
            &[&identity],
        )
        .await?;
    Ok(())
}

async fn require_robot_actor(
    transaction: &Transaction<'_>,
    scope: &TrustedEventScope,
) -> Result<(), RobotRegistryError> {
    let visible = transaction
        .query_opt(
            "SELECT 1
             FROM engram.actors
             WHERE tenant_id = $1 AND site_id = $2 AND actor_id = $3
               AND actor_type = 'ROBOT'
               AND ('*' = ANY (purpose_scope) OR $4 = ANY (purpose_scope))",
            &[
                &scope.tenant_id(),
                &scope.site_id(),
                &scope.robot_id(),
                &scope.purpose(),
            ],
        )
        .await?
        .is_some();
    if visible {
        Ok(())
    } else {
        Err(RobotRegistryError::RobotActorRequired)
    }
}

async fn load_version_digest(
    transaction: &Transaction<'_>,
    tenant_id: Uuid,
    site_id: Uuid,
    robot_id: Uuid,
    manifest_version: &str,
) -> Result<Option<[u8; 32]>, RobotRegistryError> {
    transaction
        .query_opt(
            "SELECT manifest_storage_sha256
             FROM engram.robot_manifest_versions
             WHERE tenant_id = $1 AND site_id = $2 AND robot_id = $3
               AND manifest_version = $4",
            &[&tenant_id, &site_id, &robot_id, &manifest_version],
        )
        .await?
        .map(|row| exact_digest(row.get(0)))
        .transpose()
}

async fn load_active_for_update(
    transaction: &Transaction<'_>,
    scope: &TrustedEventScope,
) -> Result<Option<ActiveRobotManifest>, RobotRegistryError> {
    transaction
        .query_opt(
            "SELECT active.robot_id, active.active_manifest_version,
                    active.activation_generation::text,
                    version.manifest_wire, version.manifest_storage_sha256,
                    version.registered_at, version.integrity_verified
             FROM engram.robot_manifest_active AS active
             JOIN engram.robot_manifest_versions AS version
               ON version.tenant_id = active.tenant_id
              AND version.site_id = active.site_id
              AND version.robot_id = active.robot_id
              AND version.manifest_version = active.active_manifest_version
             WHERE active.tenant_id = $1 AND active.site_id = $2 AND active.robot_id = $3
             FOR UPDATE OF active",
            &[&scope.tenant_id(), &scope.site_id(), &scope.robot_id()],
        )
        .await?
        .as_ref()
        .map(active_from_row)
        .transpose()
}

async fn insert_version(
    transaction: &Transaction<'_>,
    scope: &TrustedEventScope,
    manifest: &ValidatedRobotManifest,
) -> Result<(), RobotRegistryError> {
    let issued_at = manifest
        .as_proto()
        .issued_at
        .as_ref()
        .ok_or(RobotRegistryError::InvalidStoredState)?;
    let issued_at = DateTime::<Utc>::from_timestamp(
        issued_at.seconds,
        u32::try_from(issued_at.nanos).map_err(|_| RobotRegistryError::InvalidStoredState)?,
    )
    .ok_or(RobotRegistryError::InvalidStoredState)?;
    transaction
        .execute(
            "INSERT INTO engram.robot_manifest_versions (
                tenant_id, site_id, robot_id, manifest_version, manifest_wire,
                manifest_storage_sha256, declared_content_hash, issued_at,
                registered_by_actor_id, purpose_scope
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, ARRAY[$10]::text[])",
            &[
                &scope.tenant_id(),
                &scope.site_id(),
                &scope.robot_id(),
                &manifest.identity().manifest_version(),
                &manifest.storage_bytes(),
                &manifest.identity().storage_digest().as_slice(),
                &manifest.identity().declared_content_hash().as_slice(),
                &issued_at,
                &scope.principal_id(),
                &scope.purpose(),
            ],
        )
        .await?;
    Ok(())
}

async fn insert_active(
    transaction: &Transaction<'_>,
    scope: &TrustedEventScope,
    manifest_version: &str,
) -> Result<(), RobotRegistryError> {
    transaction
        .execute(
            "INSERT INTO engram.robot_manifest_active (
                tenant_id, site_id, robot_id, active_manifest_version,
                activation_generation, activated_by_actor_id, purpose_scope
             ) VALUES ($1, $2, $3, $4, 1, $5, ARRAY[$6]::text[])",
            &[
                &scope.tenant_id(),
                &scope.site_id(),
                &scope.robot_id(),
                &manifest_version,
                &scope.principal_id(),
                &scope.purpose(),
            ],
        )
        .await?;
    Ok(())
}

async fn update_active(
    transaction: &Transaction<'_>,
    scope: &TrustedEventScope,
    manifest_version: &str,
    generation: u64,
) -> Result<(), RobotRegistryError> {
    let generation = generation.to_string();
    let changed = transaction
        .execute(
            "UPDATE engram.robot_manifest_active
             SET active_manifest_version = $4,
                 activation_generation = $5::text::numeric,
                 activated_by_actor_id = $6,
                 activated_at = clock_timestamp()
             WHERE tenant_id = $1 AND site_id = $2 AND robot_id = $3",
            &[
                &scope.tenant_id(),
                &scope.site_id(),
                &scope.robot_id(),
                &manifest_version,
                &generation,
                &scope.principal_id(),
            ],
        )
        .await?;
    if changed == 1 {
        Ok(())
    } else {
        Err(RobotRegistryError::InvalidStoredState)
    }
}

fn active_from_row(row: &Row) -> Result<ActiveRobotManifest, RobotRegistryError> {
    let robot_id: Uuid = row.get(0);
    let manifest_version: String = row.get(1);
    let activation_generation = row
        .get::<_, String>(2)
        .parse::<u64>()
        .map_err(|_| RobotRegistryError::InvalidStoredState)?;
    let wire: Vec<u8> = row.get(3);
    let stored_digest = exact_digest(row.get(4))?;
    let manifest = ValidatedRobotManifest::decode_exact(&wire)?;
    if manifest.identity().manifest_version() != manifest_version
        || manifest.identity().robot_id().as_bytes() != robot_id.as_bytes()
        || manifest.identity().storage_digest() != &stored_digest
    {
        return Err(RobotRegistryError::InvalidStoredState);
    }
    Ok(ActiveRobotManifest {
        token: ActiveManifestToken {
            robot_id,
            manifest_version,
            activation_generation,
            manifest_storage_sha256: stored_digest,
        },
        manifest,
        registered_at: row.get(5),
        integrity_verified: row.get(6),
    })
}

fn exact_digest(value: Vec<u8>) -> Result<[u8; 32], RobotRegistryError> {
    value
        .try_into()
        .map_err(|_| RobotRegistryError::InvalidStoredState)
}

fn validate_local_database(database_url: &str) -> Result<(), RobotRegistryError> {
    let config =
        Config::from_str(database_url).map_err(|_| RobotRegistryError::LocalDatabaseRequired)?;
    let hosts_are_local = !config.get_hosts().is_empty()
        && config.get_hosts().iter().all(|host| match host {
            Host::Tcp(hostname) => {
                hostname.eq_ignore_ascii_case("localhost")
                    || hostname
                        .parse::<IpAddr>()
                        .is_ok_and(|address| address.is_loopback())
            }
            #[cfg(unix)]
            Host::Unix(_) => true,
        });
    let addresses_are_local = config.get_hostaddrs().iter().all(IpAddr::is_loopback);
    if hosts_are_local && addresses_are_local {
        Ok(())
    } else {
        Err(RobotRegistryError::LocalDatabaseRequired)
    }
}
