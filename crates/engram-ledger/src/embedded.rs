//! Local kernel journal. The writer owns the file and the embedded signing key.
use rusqlite::{params, Connection, OptionalExtension};
use std::{path::Path, time::Duration};
use uuid::Uuid;

const SCHEMA: &str = r"
CREATE TABLE IF NOT EXISTS kernel_identity(singleton INTEGER PRIMARY KEY CHECK(singleton=1), key BLOB NOT NULL CHECK(length(key)=32), tenant TEXT NOT NULL, site TEXT NOT NULL, actor TEXT NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS kernel_alias(alias TEXT PRIMARY KEY, robot TEXT UNIQUE NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS kernel_robot_name(wire TEXT PRIMARY KEY, name TEXT UNIQUE NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS kernel_policy(robot TEXT PRIMARY KEY, epoch INTEGER NOT NULL CHECK(epoch>0), digest TEXT NOT NULL, cedar TEXT NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS kernel_predicate(name TEXT PRIMARY KEY, schema TEXT NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS kernel_event(seq INTEGER PRIMARY KEY, id TEXT UNIQUE NOT NULL, entity TEXT NOT NULL, predicate TEXT NOT NULL, world INTEGER NOT NULL, recorded INTEGER UNIQUE NOT NULL, receipt TEXT NOT NULL) STRICT;
CREATE INDEX IF NOT EXISTS kernel_entity_cut ON kernel_event(entity,predicate,world,recorded);
CREATE TABLE IF NOT EXISTS kernel_control_head(robot TEXT NOT NULL, predicate TEXT NOT NULL, event_id TEXT NOT NULL REFERENCES kernel_event(id), PRIMARY KEY(robot,predicate)) STRICT;
CREATE VIEW IF NOT EXISTS kernel_control_samples AS
    SELECT id,entity,predicate,world,recorded,CASE json_extract(receipt,'$.value') WHEN 1 THEN 1 WHEN 'CAUTION' THEN 1 WHEN 'ABSTAIN_PROTECTED' THEN 2 WHEN 'FAIL_CLOSED' THEN 3 ELSE 0 END AS severity
    FROM kernel_event WHERE predicate IN ('EStopActive','GuardMode','ManifestDigest');
CREATE INDEX IF NOT EXISTS kernel_control_order ON kernel_event(entity,predicate,world DESC,(CASE json_extract(receipt,'$.value') WHEN 1 THEN 1 WHEN 'CAUTION' THEN 1 WHEN 'ABSTAIN_PROTECTED' THEN 2 WHEN 'FAIL_CLOSED' THEN 3 ELSE 0 END) DESC,recorded DESC)
    WHERE predicate IN ('EStopActive','GuardMode','ManifestDigest');
CREATE TRIGGER IF NOT EXISTS kernel_control_checkpoint AFTER INSERT ON kernel_event
WHEN NEW.predicate IN ('EStopActive','GuardMode','ManifestDigest') BEGIN
    INSERT INTO kernel_control_head(robot,predicate,event_id)
        SELECT wire,NEW.predicate,NEW.id FROM kernel_robot_name
        WHERE wire=NEW.entity OR name=NEW.entity
    ON CONFLICT(robot,predicate) DO UPDATE SET event_id=excluded.event_id
    WHERE (SELECT (e.world,
        CASE json_extract(e.receipt,'$.value') WHEN 1 THEN 1 WHEN 'CAUTION' THEN 1
             WHEN 'ABSTAIN_PROTECTED' THEN 2 WHEN 'FAIL_CLOSED' THEN 3 ELSE 0 END)
        <= (NEW.world,
        CASE json_extract(NEW.receipt,'$.value') WHEN 1 THEN 1 WHEN 'CAUTION' THEN 1
             WHEN 'ABSTAIN_PROTECTED' THEN 2 WHEN 'FAIL_CLOSED' THEN 3 ELSE 0 END)
        FROM kernel_event e WHERE e.id=kernel_control_head.event_id);
END;
CREATE INDEX IF NOT EXISTS kernel_noncontrol_cut ON kernel_event(entity,recorded) WHERE predicate NOT IN ('EStopActive','GuardMode','ManifestDigest');
CREATE TABLE IF NOT EXISTS kernel_decision(id TEXT PRIMARY KEY, proof TEXT NOT NULL) STRICT;
CREATE TRIGGER IF NOT EXISTS kernel_event_no_update BEFORE UPDATE ON kernel_event BEGIN SELECT RAISE(ABORT,'immutable event'); END;
CREATE TRIGGER IF NOT EXISTS kernel_event_no_delete BEFORE DELETE ON kernel_event BEGIN SELECT RAISE(ABORT,'immutable event'); END;
CREATE TRIGGER IF NOT EXISTS kernel_decision_no_update BEFORE UPDATE ON kernel_decision BEGIN SELECT RAISE(ABORT,'immutable decision'); END;
CREATE TRIGGER IF NOT EXISTS kernel_decision_no_delete BEFORE DELETE ON kernel_decision BEGIN SELECT RAISE(ABORT,'immutable decision'); END;
";

/// # Errors
/// Rejects storage failures and database files readable by other OS users.
pub fn open(path: Option<&Path>) -> Result<Connection, Box<dyn std::error::Error>> {
    let db = if let Some(path) = path {
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let file = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .mode(0o600)
                .open(path)?;
            if file.metadata()?.permissions().mode() & 0o077 != 0 {
                return Err("kernel database must have private permissions".into());
            }
        }
        Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_CREATE,
        )?
    } else {
        Connection::open_in_memory()?
    };
    db.busy_timeout(Duration::from_secs(5))?;
    let alien:bool=db.query_row(r"SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'kernel\_%' ESCAPE '\' AND name NOT LIKE 'sqlite\_%' ESCAPE '\')",[],|r|r.get(0))?;
    if alien {
        return Err("database belongs to another ledger".into());
    }
    let mode: String = db.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
    if path.is_some() && mode != "wal" {
        return Err("WAL unavailable".into());
    }
    db.execute_batch(
        "PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL; PRAGMA recursive_triggers=ON;",
    )?;
    db.execute_batch(SCHEMA)?;
    Ok(db)
}

#[must_use]
pub fn alias_key(name: &str) -> Option<String> {
    if name.len() == 36 && name.as_bytes().get(8) == Some(&b'-') {
        return None;
    }
    if name.is_empty()
        || name.len() > 128
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return None;
    }
    Some(
        Uuid::new_v5(
            &Uuid::NAMESPACE_URL,
            format!("urn:engram:robot:{name}").as_bytes(),
        )
        .to_string(),
    )
}

/// Looks up a human alias or canonical `UUIDv7`. Wire IDs retain their EMP type.
/// # Errors
/// Fails for malformed IDs, unknown aliases or invalid storage.
pub fn resolve_robot(
    db: &Connection,
    name: &str,
    create: bool,
) -> Result<Uuid, Box<dyn std::error::Error>> {
    if let Ok(id) = Uuid::parse_str(name) {
        if id.get_version_num() == 7
            && id.get_variant() == uuid::Variant::RFC4122
            && id.to_string() == name
        {
            return Ok(id);
        }
        return Err("robot UUID must be canonical UUIDv7".into());
    }
    let alias = alias_key(name).ok_or("invalid robot alias")?;
    if create {
        db.execute(
            "INSERT INTO kernel_alias(alias,robot) VALUES (?1,?2) ON CONFLICT(alias) DO NOTHING",
            params![alias, Uuid::now_v7().to_string()],
        )?;
    }
    let id: String = db
        .query_row(
            "SELECT robot FROM kernel_alias WHERE alias=?1",
            [alias],
            |r| r.get(0),
        )
        .optional()?
        .ok_or("unregistered robot alias")?;
    Ok(Uuid::parse_str(&id)?)
}
