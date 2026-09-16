# Authored G1 base models

These are original Apache-2.0 primitive models for an early base-motion slice.
They implement seven distinct wheeled bases; the role labels do not establish
the full carrier, lifting, manipulation or service capabilities in the handoff.
There are no decorative arms or fake lift joints. C3 is present from tick zero
and rejects ordinary commands; commissioning/rejoin is not implemented here.

| Name | Declared role | Chassis half extents, m | Chassis mass, kg | Whole base mass, kg |
|---|---|---|---|---|
| C1 | carrier base | 0.40, 0.25, 0.10 | 55 | 59.8 |
| C2 | carrier base | 0.41, 0.25, 0.10 | 57 | 61.8 |
| C3 | parked carrier spare | 0.40, 0.25, 0.11 | 56 | 60.8 |
| A1 | assembly base | 0.42, 0.25, 0.13 | 65 | 69.8 |
| L1 | lift-assist base | 0.41, 0.25, 0.12 | 63 | 67.8 |
| I1 | inspection base | 0.34, 0.24, 0.10 | 30 | 34.8 |
| S1 | service base | 0.40, 0.25, 0.12 | 60 | 64.8 |

The whole-base addition is two 2 kg wheels, one 0.4 kg rigid sensor mast and
two 0.2 kg supports. Every chassis has a free joint. Each cylinder wheel has
a real hinge about local +Y and a bounded velocity servo. Wheel radius is
0.12 m, half width 0.045 m and track width 0.62 m. The two 0.035 m spherical
supports are rigidly attached sliding caster abstractions with low friction;
they are not independently rotating caster mechanisms. All contacts remain
enabled. The mast is rigid, not a manipulator.

MuJoCo computes each body's COM and principal inertia from the declared
primitive geometry and mass. `World.evaluator_snapshot()` reports those native
values, including the inertial-frame transform. The observed aggregate mass is
419.6 kg. These are synthetic model parameters, not product or hardware ratings.

The canonical authoring inputs are
[g1-profile.json](../physics/g1-profile.json) and
[world.py](../../../python/engram_swarm/sim/world.py). The actual composed MJCF
and compiled-model evidence are retained by the qualification command. No
third-party meshes, textures, models, captures or trained weights are bundled.
Original additions use the repository [Apache-2.0 license](../../../LICENSE).

## Renderer binding

[g1-visuals.json](g1-visuals.json) is the frozen export of the compiled native
robot geometry for the composed authored worksite. It contains 42 geoms attached
to 21 streamed body names. For each of C1/C2/C3/A1/L1/I1/S1:

- `<name>.base` carries chassis, mast and the two support spheres.
- `<name>.wheel.left` and `<name>.wheel.right` carry the wheel cylinders.
- Streamed poses are world poses; geometry transforms are local to the named
  body. Do not apply the base pose again to an already world-positioned wheel.

Coordinates are meters, right-handed +Z up, and quaternions are xyzw. Box sizes
are half extents. Sphere size[0] is radius. Cylinder size[0] is radius and size[1]
is half length; the cylinder's intrinsic axis is +Z before its local quaternion.
Renderers whose default cylinder axis is +Y must account for that difference.
RGBA and primitive geometry come directly from the compiled model. The export
is not an authorization manifest and must not become a worker state-query tool.

The geometry export SHA-256 is
`8b24407b28343ae2f8dce94e4c86ddc7c1857b72442b7c8a9dcfc4e60cf365fd`.
Its source profile, composed model and static recipe hashes are embedded in it.
The qualification command reproduces it as `robot-visuals.json`; changes require
regenerating the viewer asset and rerunning the physical/visual checks.

## Declared controller and sensor abstractions

The controller follows an approved named target using own-base localization
and three geometric forward rays. It turns in place, drives forward, brakes on
a sensed obstruction and stops after non-support contact. It does not implement
global navigation, reverse driving, footprint reservations or multi-robot
collision avoidance. The deliberately low-obstacle test documents the rays'
coverage limit: native contact detects an obstacle below the ray plane.

Native `xbody` frame sensors provide ideal, noiseless own-base pose and velocity;
wheel angle/rate sensors are actual hinge measurements. This is a synthetic
localization/odometry model, not a validated estimator or wheel-odometry drift
model. `xbody` is intentional: MuJoCo `body` refers to the inertial frame, which
can have a different orientation. See the
[MuJoCo sensor reference](https://mujoco.readthedocs.io/en/stable/XMLreference.html#sensor-framepos).

Proximity uses native geometric rays limited to 3 m. Public contact readings
contain only counts and aggregate normal force involving the observed robot's
body tree. They expose no counterpart IDs or other robots' states. The source
sensor profile is `engram.swarm.ideal-own-odometry-rays-contact.v1`; noise and
latency are zero in this early profile. Presentation and private evaluator data
are separate trusted interfaces, not public observations.

See the [qualification report](../../../docs/campaigns/swarm-demo/physics-qualification.md)
for measured results, evidence and remaining acceptance.
