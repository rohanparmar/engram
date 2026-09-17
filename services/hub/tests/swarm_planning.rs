//! Canonical construction plans, qualified only against an owned `PostgreSQL`.
#[path = "../../../tests/swarm/execution_owner/fixture.rs"]
#[allow(dead_code)]
mod fixture;
#[path = "../../../tests/swarm/planning_owner/owner.rs"]
mod owner;

#[path = "../../../tests/swarm/execution_owner/gateway.rs"]
mod gateway;
#[path = "../../../tests/swarm/planning_owner/native.rs"]
mod native;
