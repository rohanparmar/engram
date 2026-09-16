# Native acquisition clock binding

Status: additive Engram implementation draft for the assigned E-05 observation
path. This is a bounded source-to-session check, not a qualified observation,
model promotion, UTC conversion, or source-access capability. The shared
[consumer handoff](native-import-client.md) still owns the integration surface.

## Inputs and version combination

The foreign wire contract is Homewalk `homewalk.v2.ClockMapping` and
`SourceTimestamp` **2.0.0** at
[`91e0b91ba069d676f5f817addf5cdaf2f6fdab85`](https://github.com/rohanparmar/Homewalk/blob/91e0b91ba069d676f5f817addf5cdaf2f6fdab85/proto/homewalk/v2/time.proto).
The independently implemented Engram decoder retains exact wire bytes and their
SHA-256. It does not vendor Homewalk implementation code or alter EMP bindings.
The native map's `mapping_receipt_sha256` is a separate identity from its wire
SHA-256. Source `ticks` and anchor `session_time_ns` use Protobuf `sint64`.

Actual iPhone topic headers use the existing **1.0.0** capture wire contract,
`clock:` identifiers, and independently assigned numeric capture segments. A
native core map uses canonical `hw:v2:stream:` identifiers. Equal-looking names,
prefix removal, or equal segment numbers never establish a correspondence.

The Engram-owned closed descriptor is
[`homewalk-capture-clock-binding-v1.schema.json`](../../../config/schema/homewalk-capture-clock-binding-v1.schema.json).
It requires all nine fields: `contract_version`, `source_profile_sha256`,
`session_id`, `capture_clock_id`, `capture_segment_id`,
`capture_mapping_receipt_sha256`, `native_mapping_sha256`, `native_clock_id`, and
`native_segment_id`. Segment IDs are canonical decimal strings within uint64;
capture segments are positive and native segments may be zero. Every digest is
64 lowercase hexadecimal characters. Unknown and duplicate fields reject.

An operator must retain and pin the descriptor's exact bytes independently of
the installed source profile. Its SHA-256 does not authenticate its author or
establish empirical correspondence. The consuming receiver remains responsible
for authenticated configuration, original acquisition evidence, current source
permission, controller/read access, applicable consent, retention, and revocation.
No HTTP request installs these artifacts. This checkpoint does not add a startup
configuration option or supply missing calibration files.

## Executable checks

`engram_core::homewalk_native_clock::decode_native_clock_mapping` accepts one
closed native map up to 64 KiB, exactly two anchors, a canonical session and
same-scope native clock. Its independent Engram algorithm identity is
`engram.homewalk-native-clock/v1` (`VERSION`), separate from native wire 2.0.0.
Both anchors and the outer map must agree on domain,
clock, segment, timescale and wrap modulus. Source coordinates and session
coordinates strictly increase. Wrapped ticks use checked integer arithmetic;
no wrap modulus means a zero wrap count. Wall-source maps require the native
correlated monotonic clock field; that field does not establish a UTC epoch.
Wall-source timestamps require a valid RFC3339 label; a true leap flag requires
a leap-second label with the native `Z` suffix. Other domains forbid a wall
label or true leap flag. These checks apply to both anchors and mapped samples.

Every anchor's source uncertainty and total anchor uncertainty must be explicitly
present, finite, and consistent with the total covering at least the declared
source uncertainty, including its upward scaling when the map expands time.
This additional Engram structural lower-bound check does not prove that the
total covers every real source of error. Missing uncertainty and the uint64
maximum sentinel remain unknown/unbounded, distinct from an explicit zero.

`map_source` checks the exact source tuple, interpolates with round-half-up integer
arithmetic, and retains the original source/map digests. The native arithmetic is
documented in the pinned
[clock owner](https://github.com/rohanparmar/Homewalk/blob/91e0b91ba069d676f5f817addf5cdaf2f6fdab85/crates/homewalk-core/src/time.rs).
Engram adds two conservative restrictions: the entire source uncertainty interval
must fit between the observed anchors, and any expansion of time scales source
uncertainty upward with an integer ceiling. The result adds the larger total
anchor uncertainty and one nanosecond. Overflow, extrapolation and an uncertainty
above the caller's explicit ceiling reject; values never saturate to pass.

`check_session_timestamp` additionally checks the exact nested original source
bytes, session, computed time, native mapping receipt, privacy and parent receipt.
A larger retained session uncertainty is preserved. Semantically equivalent
reencoding does not replace the original acquisition bytes.

`NativeCaptureClock::from_retained` checks the descriptor's externally pinned
bytes, installed source-profile fingerprint and native map identity.
`check_header` consumes an opaque, decoded original `AppTopicHeader`; it checks
the capture tuple, acquisition receipt, session, applicability, domain, units,
wrap state and privacy. The original `clock:` timestamp bytes remain the source
digest. Neither clock identity nor receipt is rewritten to its counterpart.

Errors are value-free and distinguish resource limits, malformed/versioned wire,
source/session mismatch, missing/unbounded uncertainty, invalid anchors, an
out-of-domain input, exceeded uncertainty and arithmetic overflow. Debug output
redacts private identifiers. Successful results contain session time, propagated
uncertainty and exact input identities; they are not reusable permissions.

## Qualification and evidence boundary

MCAP log/publish time, native session time and UTC are separate domains. A log
number equal to a declared UTC measurement is not a measured clock correlation.
The existing measurement reader must retain UNKNOWN for that missing input; it
may report independent numerical geometry checks without a qualified observation.

The retained clock-binding tests are synthetic arithmetic/wire cases. The current
personal export has no supplied measured clock/frame/quality/model qualification
reports. No empirical accuracy, source-to-UTC correlation, positive observation
owner, canonical observed Claim/Belief, or joint LOOP-B acceptance is established
by this draft. Completing that owner requires authenticated, scoped qualification
inputs and current-use composition with identity, original evidence, canonical
storage and the public memory read. Existing teaching attribution and import
phase semantics remain intact.
