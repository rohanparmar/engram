//! Deterministic native composition only; this does not qualify LIVE or G1.
#[allow(
    dead_code,
    reason = "shared owner fixture preserves all existing callers"
)]
#[path = "../../../tests/swarm/execution_owner/fixture.rs"]
mod fixture;
#[allow(
    dead_code,
    reason = "shared capture helper preserves its original default"
)]
#[path = "../../../tests/swarm/execution_owner/gateway.rs"]
mod gateway;
#[path = "../../../tests/swarm/g1/owner_navigation.rs"]
mod owner_navigation;
