# Synthetic native wear v1

This opt-in component profile changes actual MuJoCo actuator force limits.
It is not hardware lifespan data, canonical eligibility, or a LIVE policy.
The default World and G1 configuration do not enable it.

`native-v1.json` raw SHA-256:
`1b293a47e1bdf61db312c437c5e3fff8bd161451a244ccd99c3b44de027054ab`.
Call `WearProfile.load(raw, expected_sha256=...)` with this trusted pin.
The private cut also records the normalized profile digest.

For each fixed module, the most loaded member supplies
`r = max(abs(actual_effort) / original_directional_force_bound)`.
Each native timestep accumulates `usage += r^p * dt` and
`wear = min(1, wear + alpha * r^p * dt)`.
The force-range multiplier is `1 - (1 - minimum_force_fraction) * wear`.
The original force ranges remain the normalization reference. The module
members are not added together, so fitting more actuators does not itself
accelerate wear. There is no elapsed-wall-time failure trigger or reset API.
Impact coefficient beta and temperature coefficient gamma are zero in this
bounded model; impacts, heat and friction/backlash degradation are unmodeled.

The disclosed initial fractions are 0.85 for the existing C2 drivetrain and
0.70 for the existing A1 wrist drive; alpha is 0.02/s, exponent 2, and the
minimum force fraction is 0.20. These are accelerated synthetic commissioning
values, not qualified service/retirement thresholds. A1's wrist is an existing
actuator module abstraction, **not a physically replaceable gripper**. Module
bodies, replacement stock, installation/rebinding and requalification remain
SW-23. No runtime command can set wear or restore another module's limits.

`World.wear_observation(module_id)` returns measured effort and velocity with
module, robot, actuator and simulation-tick identities. It exposes neither
wear nor a future failure schedule; after a native fault it fails closed.
This local diagnostic has no canonical transport/admission route yet. The
private checkpoint holds the initial profile, source hash, accumulated usage,
module identities, current/baseline force ranges and mutable MJB digest.
Exporting and deserializing that MJB is tested; whole-World continuation and
whole-stack restore are not implemented or claimed here.
