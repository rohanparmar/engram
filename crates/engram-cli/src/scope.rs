use std::fmt::{self, Display, Formatter};
use std::fs::File;
use std::io::Read;
use std::path::Path;

use engram_core::proto::RequestContext;
use engram_hub::append::TrustedEventScope;
use serde::Deserialize;
use uuid::{Uuid, Variant};

const PROFILE: &str = "engram.local-event-cli-scope/v0";
const MAX_SCOPE_BYTES: u64 = 16 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScopeDocument {
    profile: String,
    tenant_id: String,
    site_id: String,
    principal_id: String,
    robot_id: String,
    robot_boot_id: String,
    purpose: String,
}

/// Server-owned local configuration for one Draft CLI session.
pub(crate) struct LocalScope {
    trusted: TrustedEventScope,
    robot_boot_id: Uuid,
}

impl LocalScope {
    pub(crate) fn load(path: &Path, ledger: &Path) -> Result<Self, ScopeError> {
        let metadata = path.metadata().map_err(|_| ScopeError::Unavailable)?;
        if !metadata.is_file() || metadata.len() > MAX_SCOPE_BYTES {
            return Err(ScopeError::Invalid);
        }
        let file = File::open(path).map_err(|_| ScopeError::Unavailable)?;
        let mut bytes = Vec::new();
        file.take(MAX_SCOPE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| ScopeError::Unavailable)?;
        if bytes.len() as u64 > MAX_SCOPE_BYTES {
            return Err(ScopeError::Invalid);
        }
        let document: ScopeDocument =
            serde_json::from_slice(&bytes).map_err(|_| ScopeError::Invalid)?;
        if document.profile != PROFILE {
            return Err(ScopeError::Invalid);
        }
        let tenant_id = parse_uuid(&document.tenant_id)?;
        let site_id = parse_uuid(&document.site_id)?;
        let principal_id = parse_uuid(&document.principal_id)?;
        let robot_id = resolve_robot(ledger, &document.robot_id)?;
        let robot_boot_id = parse_uuid(&document.robot_boot_id)?;
        let trusted =
            TrustedEventScope::new(tenant_id, site_id, principal_id, robot_id, document.purpose)
                .map_err(|_| ScopeError::Invalid)?;
        Ok(Self {
            trusted,
            robot_boot_id,
        })
    }

    pub(crate) const fn trusted(&self) -> &TrustedEventScope {
        &self.trusted
    }

    pub(crate) const fn robot_boot_id(&self) -> Uuid {
        self.robot_boot_id
    }

    pub(crate) fn request_context(&self) -> RequestContext {
        RequestContext {
            principal_id: self.trusted.principal_id().as_bytes().to_vec(),
            tenant_id: self.trusted.tenant_id().as_bytes().to_vec(),
            site_id: self.trusted.site_id().as_bytes().to_vec(),
            robot_id: self.trusted.robot_id().as_bytes().to_vec(),
            purpose: self.trusted.purpose().to_owned(),
            ..RequestContext::default()
        }
    }
}

pub(crate) fn alias_path(ledger: &Path) -> std::path::PathBuf {
    let mut path = ledger.as_os_str().to_owned();
    path.push(".aliases.sqlite");
    path.into()
}

pub(crate) fn resolve_robot(ledger: &Path, value: &str) -> Result<Uuid, ScopeError> {
    if let Ok(id) = parse_uuid(value) {
        return Ok(id);
    }
    engram_ledger::embedded::alias_key(value).ok_or(ScopeError::Invalid)?;
    let db = rusqlite::Connection::open_with_flags(
        alias_path(ledger),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|_| ScopeError::Invalid)?;
    engram_ledger::embedded::resolve_robot(&db, value, false).map_err(|_| ScopeError::Invalid)
}

fn parse_uuid(value: &str) -> Result<Uuid, ScopeError> {
    let parsed = Uuid::parse_str(value).map_err(|_| ScopeError::Invalid)?;
    if parsed.to_string() != value
        || parsed.get_version_num() != 7
        || parsed.get_variant() != Variant::RFC4122
    {
        return Err(ScopeError::Invalid);
    }
    Ok(parsed)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ScopeError {
    Unavailable,
    Invalid,
}

impl Display for ScopeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Unavailable => "local scope configuration is unavailable",
            Self::Invalid => "local scope configuration is invalid",
        })
    }
}

impl std::error::Error for ScopeError {}
