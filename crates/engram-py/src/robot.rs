//! One physical robot has a single policy epoch and control stream.
use super::{claims, events, Connection, Identity, PredicateClaim, Result, Value};
use engram_ledger::embedded::resolve_robot;
use rusqlite::{params, OptionalExtension};

pub(super) struct RobotScope {
    pub wire: String,
    pub name: String,
}

impl RobotScope {
    pub fn open(db: &Connection, supplied: &str, installing: bool) -> Result<Self> {
        let id = resolve_robot(db, supplied, true)?;
        let wire = id.to_string();
        let mut stmt = db.prepare("SELECT robot FROM kernel_policy WHERE robot != ?1")?;
        let mut legacy = None;
        for name in stmt.query_map([&wire], |r| r.get::<_, String>(0))? {
            let name = name?;
            if resolve_robot(db, &name, false).ok() == Some(id) {
                legacy = Some(name);
                break;
            }
        }
        let display = legacy.as_deref().unwrap_or(supplied);
        db.execute(
            "INSERT INTO kernel_robot_name(wire,name) VALUES (?1,?2) ON CONFLICT(wire) DO NOTHING",
            params![wire, display],
        )?;
        if let Some(alias) = legacy {
            let prior: Option<i64> = db
                .query_row(
                    "SELECT epoch FROM kernel_policy WHERE robot=?1",
                    [&wire],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(prior) = prior {
                if !installing {
                    return Err(
                        "conflicting legacy robot policies require explicit policy installation"
                            .into(),
                    );
                }
                db.execute("UPDATE kernel_policy SET epoch=MAX(?1,(SELECT epoch FROM kernel_policy WHERE robot=?2))+1 WHERE robot=?3", params![prior,alias,wire])?;
                db.execute("DELETE FROM kernel_policy WHERE robot=?1", [&alias])?;
            } else {
                db.execute(
                    "UPDATE kernel_policy SET robot=?1 WHERE robot=?2",
                    params![wire, alias],
                )?;
            }
        }
        let name: String = db.query_row(
            "SELECT name FROM kernel_robot_name WHERE wire=?1",
            [&wire],
            |r| r.get(0),
        )?;
        Ok(Self { wire, name })
    }

    pub fn parse_request(&self, raw: &Value) -> pyo3::PyResult<super::LocalCommitRequest> {
        let mut req: super::LocalCommitRequest =
            serde_json::from_value(raw.clone()).map_err(super::py)?;
        super::label(&req.action)?;
        super::label(&req.robot_id)?;
        super::label(&req.target_entity)?;
        if self.matches(&req.robot_id) {
            req.robot_id.clone_from(&self.name);
        }
        if self.matches(&req.target_entity) {
            req.target_entity.clone_from(&self.name);
        }
        Ok(req)
    }

    pub fn matches(&self, input: &str) -> bool {
        input == self.name || input == self.wire
    }

    pub fn entity<'a>(&'a self, input: &'a str) -> &'a str {
        if self.matches(input) {
            &self.name
        } else {
            input
        }
    }

    pub fn events(
        &self,
        db: &Connection,
        owner: &Identity,
        entity: &str,
        world: i64,
        record: i64,
    ) -> Result<Vec<Value>> {
        let mut rows = events(db, owner, self.entity(entity), world, record)?;
        if self.matches(entity) && self.wire != self.name {
            rows.extend(events(db, owner, &self.wire, world, record)?);
        }
        for name in super::controls::NAMES {
            rows.extend(super::controls::for_entity(
                db, owner, self, entity, name, world, record,
            )?);
        }
        rows.sort_by_key(|row| row["record_time_ns"].as_i64());
        Ok(rows)
    }

    pub fn read_claims(
        &self,
        db: &Connection,
        owner: &Identity,
        entity: &str,
        world: i64,
        record: i64,
    ) -> Result<Vec<PredicateClaim>> {
        self.claims(&self.events(db, owner, entity, world, record)?)
    }

    pub fn claims(&self, rows: &[Value]) -> Result<Vec<PredicateClaim>> {
        let mut result = claims(rows)?;
        for claim in &mut result {
            if self.matches(&claim.entity_id) {
                claim.entity_id.clone_from(&self.name);
            }
        }
        Ok(result)
    }
}
