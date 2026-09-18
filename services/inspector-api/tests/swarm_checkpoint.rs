#[path = "../../../tests/swarm/execution_owner/fixture.rs"]
#[allow(dead_code, reason = "shared owned database fixture")]
mod fixture;
#[path = "../../../tests/swarm/execution_owner/gateway.rs"]
#[allow(dead_code, reason = "shared real native process fixture")]
mod gateway;

#[path = "../../../tests/swarm/restart_full/consumer.rs"]
mod consumer;

#[path = "../../../tests/swarm/restart_full/seal_native.rs"]
mod seal_native;

#[path = "../../../tests/swarm/restart_full/resting_native.rs"]
mod resting_native;
