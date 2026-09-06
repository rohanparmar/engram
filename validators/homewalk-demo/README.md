# Local Homewalk validator v1

Unreleased deterministic checks, separate from the frozen starter-v0 catalog.
A named SUPPORT check is not an accepted Claim, independent observation count,
model promotion, clock calibration, frame qualification or action permission.
The Hub, not a request body, resolves admitted source ownership and current scope.

## Explicit numerical configuration

`MeasurementProfile::from_retained` is a trusted local startup/configuration seam.
It consumes three exact retained byte buffers and their existing typed artifact
references, never a caller path/URL or `qualified` boolean. The operator must
explicitly configure 1..256 distinct canonical SERVICE Actor IDs; an allowlist
does not replace admission, current source policy or immutable Actor checks.

Each buffer is 1..16384 bytes, SHA-256 of the exact complete bytes (including
whitespace), with matching bounded artifact name and version. Clock and frame
references use their existing artifact kinds; quality uses WORLD_PROFILE as in
the candidate/measurement contract. All use SHA256_EXACT_BYTES. These numeric
profiles do not change `WorldMemoryProfile` or its LOCAL_UNQUALIFIED status.

The [closed schemas](../../config/schema/homewalk-measurement-limits-v1.schema.json)
require explicit maximum clock uncertainty (nanoseconds), frame plus maximum
observation age (nanoseconds), explicit increasing-upward X/Y/Z axis, maximum
metric error and maximum support/contact gap (metres). Duplicate or
unknown JSON fields are rejected by the runtime, as are nonfinite numbers and
identifiers exceeding 256 **UTF-8 bytes** or containing Unicode controls. The
schema's string lengths are only a structural ceiling; runtime byte/token
checks are additionally required. Frame tokens use the existing canonical
`Region3DValue` constructor. No threshold, time uncertainty or transformation is
defaulted. Test-only numbers demonstrate arithmetic, not measured qualification.

Time validity is exact nanosecond, start-inclusive/end-exclusive. Clock checks
require the whole explicit uncertainty interval to lie no later than evaluation
and no earlier than the configured maximum age. Geometry containment compares
finite axis-aligned boxes in one exact frame and overlapping valid intervals;
combined error can yield UNKNOWN near a boundary. `on` additionally checks
positive overlap on both horizontal axes and contact within the explicit gap,
including both boxes' error bounds. It does not infer an up axis, free space or
traversability from containment. Missing required geometry,
clock/frame input or identity owners remains UNKNOWN.
