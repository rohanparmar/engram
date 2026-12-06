//! A signed control sample is selected by world time, then restrictiveness.
//! The checkpoint is a reference into the same immutable journal as past cuts.
use super::{robot::RobotScope, Identity, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

pub(super) const NAMES: [&str; 3] = ["EStopActive", "GuardMode", "ManifestDigest"];

pub(super) fn rank(name: &str, value: &Value) -> Result<u8> {
    use engram_decision::local::DegradedMode;
    match name {
        "EStopActive" => Ok(u8::from(
            value.as_bool().ok_or("invalid E-stop measurement")?,
        )),
        "GuardMode" => Ok(match serde_json::from_value(value.clone())? {
            DegradedMode::Normal => 0,
            DegradedMode::Caution => 1,
            DegradedMode::AbstainProtected => 2,
            DegradedMode::FailClosed => 3,
        }),
        "ManifestDigest"
            if value
                .as_str()
                .is_some_and(engram_decision::local::valid_digest) =>
        {
            Ok(0)
        }
        _ => Err("invalid control measurement".into()),
    }
}

type Stored = (String, String, String, String, i64, i64);

fn stored(row: &rusqlite::Row<'_>) -> rusqlite::Result<Stored> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
    ))
}

fn validated(raw: Stored, owner: &Identity, robot: &RobotScope, name: &str) -> Result<Value> {
    let (json, id, entity, predicate, world, record) = raw;
    let event: Value = serde_json::from_str(&json)?;
    if event["event_id"] != id
        || event["entity_id"] != entity
        || event["predicate"] != predicate
        || event["world_time_ns"] != world
        || event["record_time_ns"] != record
        || predicate != name
        || !robot.matches(&entity)
        || !event["robot_id"]
            .as_str()
            .is_some_and(|id| robot.matches(id))
        || !owner.verify(event.clone())?
    {
        return Err("control checkpoint integrity failure".into());
    }
    Ok(event)
}

// Each arm seeks one indexed winner, even when an alias and its wire UUID
// share history. Independent record cuts can scan back through the index.
fn winner(
    db: &Connection,
    robot: &RobotScope,
    name: &str,
    world: i64,
    record: i64,
) -> Result<Option<String>> {
    let mut stmt = db.prepare_cached("SELECT id FROM (
        SELECT * FROM (SELECT id,world,severity,recorded FROM kernel_control_samples WHERE entity=?1 AND predicate=?3 AND world<=?4 AND recorded<=?5 ORDER BY world DESC,severity DESC,recorded DESC LIMIT 1)
        UNION ALL
        SELECT * FROM (SELECT id,world,severity,recorded FROM kernel_control_samples WHERE entity=?2 AND ?1<>?2 AND predicate=?3 AND world<=?4 AND recorded<=?5 ORDER BY world DESC,severity DESC,recorded DESC LIMIT 1)
        ) ORDER BY world DESC,severity DESC,recorded DESC LIMIT 1")?;
    Ok(stmt
        .query_row(params![robot.name, robot.wire, name, world, record], |r| {
            r.get(0)
        })
        .optional()?)
}

fn read(
    db: &Connection,
    owner: &Identity,
    robot: &RobotScope,
    name: &str,
    id: Option<String>,
) -> Result<Option<Value>> {
    id.map(|id| {
        let row = db.query_row(
            "SELECT receipt,id,entity,predicate,world,recorded FROM kernel_event WHERE id=?1",
            [id],
            stored,
        )?;
        validated(row, owner, robot, name)
    })
    .transpose()
}

pub(super) fn head(
    db: &Connection,
    owner: &Identity,
    robot: &RobotScope,
    name: &str,
) -> Result<Option<Value>> {
    let current: Option<String> = db
        .query_row(
            "SELECT event_id FROM kernel_control_head WHERE robot=? AND predicate=?",
            params![robot.wire, name],
            |r| r.get(0),
        )
        .optional()?;
    let latest = winner(db, robot, name, i64::MAX, i64::MAX)?;
    if current.is_some() && current != latest {
        return Err("control checkpoint does not match journal".into());
    }
    read(db, owner, robot, name, current.or(latest))
}

fn past(
    db: &Connection,
    owner: &Identity,
    robot: &RobotScope,
    name: &str,
    world: i64,
    record: i64,
) -> Result<Option<Value>> {
    read(
        db,
        owner,
        robot,
        name,
        winner(db, robot, name, world, record)?,
    )
}

pub(super) fn at(
    db: &Connection,
    owner: &Identity,
    robot: &RobotScope,
    name: &str,
    world: i64,
    record: i64,
) -> Result<Option<Value>> {
    let current = head(db, owner, robot, name)?;
    if current.as_ref().is_some_and(|event| {
        event["world_time_ns"].as_i64().is_some_and(|t| t > world)
            || event["record_time_ns"].as_i64().is_some_and(|t| t > record)
    }) {
        past(db, owner, robot, name, world, record)
    } else {
        Ok(current)
    }
}

pub(super) fn store(db: &Connection, robot: &RobotScope, receipt: &Value) -> Result<()> {
    db.execute("INSERT INTO kernel_control_head(robot,predicate,event_id) VALUES (?1,?2,?3) ON CONFLICT(robot,predicate) DO UPDATE SET event_id=excluded.event_id",
        params![robot.wire, receipt["predicate"].as_str(), receipt["event_id"].as_str()])?;
    Ok(())
}

pub(super) fn initialize(db: &Connection, owner: &Identity, robot: &RobotScope) -> Result<()> {
    for name in NAMES {
        if let Some(receipt) = past(db, owner, robot, name, i64::MAX, i64::MAX)? {
            store(db, robot, &receipt)?;
        }
    }
    Ok(())
}

pub(super) enum Write {
    Append(Option<String>),
    Retry(Value),
}

pub(super) fn classify(
    db: &Connection,
    owner: &Identity,
    robot: &RobotScope,
    name: &str,
    world: i64,
    value: &Value,
    identical: impl Fn(&Value) -> bool,
) -> Result<Write> {
    let Some(prior) = head(db, owner, robot, name)? else {
        return Ok(Write::Append(None));
    };
    let prior_time = prior["world_time_ns"]
        .as_i64()
        .ok_or("invalid control time")?;
    if prior_time >= world {
        if prior_time == world && identical(&prior) {
            return Ok(Write::Retry(prior));
        }
        if let Some(original) = retry(db, owner, robot, name, world, identical)? {
            return Ok(Write::Retry(original));
        }
        if prior_time > world {
            return Err("out-of-order live control measurement".into());
        }
        if rank(name, value)? <= rank(name, &prior["value"])? {
            return Err("equal-time control conflict requires a newer sample for recovery".into());
        }
    }
    Ok(Write::Append(Some(
        prior["event_id"]
            .as_str()
            .ok_or("invalid control id")?
            .to_owned(),
    )))
}

fn retry(
    db: &Connection,
    owner: &Identity,
    robot: &RobotScope,
    name: &str,
    world: i64,
    identical: impl Fn(&Value) -> bool,
) -> Result<Option<Value>> {
    let mut stmt = db.prepare_cached("SELECT receipt,id,entity,predicate,world,recorded FROM kernel_event WHERE entity IN (?1,?2) AND predicate=?3 AND world=?4 ORDER BY recorded DESC")?;
    for row in stmt.query_map(params![robot.name, robot.wire, name, world], stored)? {
        let event = validated(row?, owner, robot, name)?;
        if identical(&event) {
            return Ok(Some(event));
        }
    }
    Ok(None)
}

pub(super) fn for_entity(
    db: &Connection,
    owner: &Identity,
    local: &RobotScope,
    entity: &str,
    predicate: &str,
    world: i64,
    record: i64,
) -> Result<Option<Value>> {
    if local.matches(entity) {
        return at(db, owner, local, predicate, world, record);
    }
    let other = db
        .query_row(
            "SELECT wire,name FROM kernel_robot_name WHERE wire=?1 OR name=?1",
            [entity],
            |r| {
                Ok(RobotScope {
                    wire: r.get(0)?,
                    name: r.get(1)?,
                })
            },
        )
        .optional()?;
    if let Some(robot) = other {
        at(db, owner, &robot, predicate, world, record)
    } else {
        Ok(None)
    }
}

// Expand causal edges on export only. Each parent link is authenticated by
// its child's EMP signature and each referenced event has its own signature.
pub(super) fn ancestors(db: &Connection, owner: &Identity, claims: &[Value]) -> Result<Vec<Value>> {
    use std::collections::BTreeSet;
    let mut seen: BTreeSet<String> = claims
        .iter()
        .filter_map(|v| v["event_id"].as_str().map(str::to_owned))
        .collect();
    let mut pending = Vec::new();
    let parents = |event: &Value, pending: &mut Vec<String>| {
        if event["predicate"]
            .as_str()
            .is_some_and(|p| NAMES.contains(&p))
        {
            pending.extend(
                event["supersedes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| p.as_str().map(str::to_owned)),
            );
        }
    };
    for claim in claims {
        parents(claim, &mut pending);
    }
    let mut stmt = db.prepare_cached("SELECT receipt FROM kernel_event WHERE id=?")?;
    let mut out = Vec::new();
    while let Some(id) = pending.pop() {
        if seen.insert(id.clone()) {
            let raw: String = stmt.query_row([&id], |r| r.get(0))?;
            let event: Value = serde_json::from_str(&raw)?;
            if event["event_id"] != id || !owner.verify(event.clone())? {
                return Err("control lineage integrity failure".into());
            }
            parents(&event, &mut pending);
            out.push(event);
        }
    }
    out.sort_by_key(|e| e["record_time_ns"].as_i64());
    Ok(out)
}
