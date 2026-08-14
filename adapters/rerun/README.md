# Native Rerun adapter

This private adapter launches the native Rerun Viewer for one already-authorized
exact evidence projection. It is pinned to Rerun `0.36.0` behavior and is not an
evidence catalog, selector, authorization layer, semantic mapper, or public
protocol.

The interface accepts projection bytes only with an explicit caller-supplied
byte ceiling. Inside an absolute mode-`0700` private parent, the adapter creates
and owns one opaque mode-`0700` launch directory and a non-empty, single-link,
regular Unix artifact. It requires the path-free projection receipt's SHA-256,
uses descriptor-relative `create_new` semantics with exact mode `0600`, and
accepts only a lowercase 128-bit opaque filename ending in `.mcap`. Existing
paths are never replaced. It rechecks digest, size, modification time, and
change time before spawn.

Callers can reserve one of the four process-wide launch slots before source
reading and projection. The reservation is consumed by the launch and remains
owned by the child reaper until Viewer exit; dropping it on any earlier failure
releases the slot. The convenience `launch` method performs that reservation
immediately before launch for callers without expensive preparation work.

Neither seam accepts a source locator, capability, topic, time range, decoder,
URL, or arbitrary Viewer argument. The only path sent to Rerun is the opaque
derived artifact. Errors and the zero-sized launch receipt contain no values.

Every process starts with an empty environment. The adapter creates isolated
mode-`0700` `HOME`/XDG state, verifies the executable reports Rerun `0.36.0`,
runs `rerun analytics disable` in that private state, and passes through only
the display-session variables
`DISPLAY`, `WAYLAND_DISPLAY`, `XDG_RUNTIME_DIR`, and `XAUTHORITY` when present.
Deployments that cannot allow those local display-session capabilities must run
Rerun in a separately confined desktop session. No evidence capability or
general ambient environment variable is inherited.

The Viewer binds to `127.0.0.1` on an automatic port. Rerun 0.36.0's
`--persist-state` option is a presence flag, so this adapter deliberately omits
it to keep persistence disabled. A process-wide four-Viewer cap bounds reaper
threads. After a successful spawn, the adapter promptly returns and a reaper
owns the child, private state, capacity permit, exact artifact, and launch
directory until Viewer exit. Spawn and preflight failures clean the owned
artifact and directory as well.

This slice makes no claim that generic MCAP bytes have video, 3D, transform, or
telemetry semantics. It also provides no web deep link and carries no observed
Rerun rendering proof. Semantic profiles require separately authorized companion
evidence, versioned mappings, and pinned runtime fixtures.

Primary provenance: Rerun CLI `0.36.0`, MIT OR Apache-2.0; the official
[CLI reference](https://rerun.io/docs/reference/cli) and tagged
[analytics documentation](https://github.com/rerun-io/rerun/blob/0.36.0/crates/utils/re_analytics/README.md).
The adapter executes a separately installed native binary and redistributes no
Rerun code or assets.
