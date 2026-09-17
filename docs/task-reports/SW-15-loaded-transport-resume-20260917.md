# SW-15 / SW-16 bounded native loaded transport

Status: IN_PROGRESS; native component work under the user's resumed full-demo
objective and coordinator assignment. Canonical dependencies and acceptance
remain open. No LIVE calls, operative policy activation or budget consumption.

`LoadedTransportCommand` and World submit/status/cancel methods own every actual
custodian of a held part. Single-arm custody or the exact A1/L1 joint custody is
required. Commands contain a named installed zone, bounded duration, center
travel speed and explicit forward/reverse travel. The zone is the formation
center and final yaw; raw poses are not accepted. Ordinary base motion while
holding cargo remains prohibited. Service, docking, other manipulation and
loaded commands exclude one another. Exact retries retain status; UNKNOWN
retains both custody and exclusion.

The controller sends only bounded wheel controls while the existing arms hold
fixed native joint targets. Center travel is at most 0.12 m/s, each worker's
linear command is clamped to the requested limit, yaw is at most 0.15 rad/s,
center acceleration is 0.05 m/s², and yaw acceleration is 0.08 rad/s². Original
18 Nm wheel and all arm/payload force limits remain enforced each physics step.
Native measured grasp loss, overload, unexpected contact or formation loss
stops both wheel outputs and leaves UNKNOWN. Deadline/cancel ramps both bases
to a measured stop. Cancellation retains the held payload; automatic retreat to
support and durable recovery are not yet implemented or claimed.

The explicit sensor abstraction is
`engram.swarm.ideal-loaded-surface-proximity.v1`: ideal native proximity within
0.5 m of the actual robot/link/cargo collision surfaces. It returns only a local
stopping margin to the controller. The native collision engine computes closest
surface distances; this covers cargo between the base sensor rays. Geometry is
not altered, collision masks stay active, and native contact remains a separate
fail-closed guard. Native CCD is required. This synthetic sensor is not hardware
qualification and does not expose hidden world poses to agents. Primary API:
[MuJoCo mj_geomDistance](https://mujoco.readthedocs.io/en/stable/APIreference/APIfunctions.html#mj-geomdistance).

The native checkpoint includes versioned controller limits, source digest,
commands, status, retained custody keys, formation and active ownership. It is
an evidence export, not restart/restore support or canonical ownership.

## Observed loop and diagnostics

All 28 original loose stock poses, original CAD and the authored static scene
remain unchanged in the positive fixture. A1/L1 start at explicit stock approach
poses; this does not qualify navigating from the default robot starts. Named
floor destinations are declared before compilation. The fault fixture adds one
explicit static aisle blocker between the bases, preserving original parts.

- RED missing loaded interface: 1 test ERROR, 1.589 s.
- First actual pickup → 0.982 m reverse wheeled carry → supported floor placement
  PASS, 114.057 s; transport completes at tick 14330. This diagnostic used the
  first centerline proximity implementation. Its recorder also hashed old
  evidence files removed by the concurrent exact-byte archive commit, so
  `source_unchanged=false`; it is not a frozen final-source qualification.
- Moving peer-loss negative PASS, but the same two-test run remains RED overall
  (101.911 s): the narrow blocker was detected only on contact, returning UNKNOWN.
  The expected pre-contact stop was not weakened. Geometry inspection showed
  cargo mesh centers on either side of the blocker, confirming ray coverage gaps.
- Native surface proximity replaces that approximation. The same blocker test
  now PASS in 61.133 s, returning FAILED/LOADED_OBSTACLE_DETECTED after measured
  stopping, retaining both grasps, with no blocker contact over 0.05 N.

Exact raw outputs are gzip archives with content and archive digests in adjacent
receipts. The frozen all-three rerun at `66fb2755` passed in 234.646 s with unchanged
source. The first longer route failed on its initial turn: position drift crossed
the arrival boundary and selected a position bearing instead of the requested
final yaw. The retained trace shows yaw passing through zero without stopping.
A latched final-alignment phase now uses a tighter 5 mm internal arrival band;
actual final acceptance stays 2 cm / 0.025 rad. Longer-route qualification,
broader regression, review closure and root fmt/lint/test remain pending. This slice
is not a complete construction demonstration or canonical dispatch acceptance.

## Frozen extended route and combined scene

The fixed-source original-stock panel route at `125a9050` passed in 704.990 s
wall: pickup, 1 m retreat, east turn, 4.3 m east carry, north turn, 4.5 m north
carry, and supported floor release at (-8,7), tick83200. The arm constraints
remained real throughout all five loaded commands. This is a route proof and
floor placement, not solar assembly or navigation from default robot starts.
Exact compressed model, initial/final cuts and 100-tick observations are retained
with SHA-256 inventory in `panel-stock-route-artifacts.json`. The preceding
alignment-only attempt remains archived as RED: new turn commands also need to
enter alignment when their initial center already satisfies the final position
band. No pose/formation bounds were widened.

Combined-scene review exposed two defects: mounted packs were classified as
external contacts/obstacles, and a historical exact dock retry was blocked by a
later active loaded command. Loaded transport now records the exact installed
pack identities and uses World's freshly qualified bay latch/body/contact seam.
Only the exact bracket/casing contact is internal; pack collision surfaces stay
in the loaded proximity footprint. A missing or changed expected mount stops
both drives as UNKNOWN. Foreign or unlatched packs are never broadly excluded.
Historical dock receipts are returned before new-action resource exclusion.
Native contact filtering now selects owned bodies using the same exact native
arrays before Python iteration; contact thresholds and semantics are unchanged.

The combined original-stock pair pickup/carry regression first failed on the
retained dock retry (79.440 s). After both review fixes it passed in 141.682 s:
carry completes tick15020, old dock identity remains unchanged, and severing one
real installed-pack latch stops both drives with MOUNTED_PACK_LOST. The same
World contains all28 original CAD parts, ten packs, service and chargers. A
further frozen full transport suite and final review closure remain pending.
