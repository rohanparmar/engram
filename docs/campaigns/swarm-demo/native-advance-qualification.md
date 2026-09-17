# Native advancement qualification

Frozen source: b031465a1c034344837918958706e9003cb2396c, direct parent e8af15615cba24258d9e1f75aac67e92ff05a671. DCO-signed and pushed as task/SW-06-native-advance. Only World and its focused public API tests changed. Parent owns gateway call sites and integrated qualification.

World.advance(ticks=1) runs the unchanged existing per-tick loop and returns None. World.presentation_poses() returns the same copied immutable body-pose tuple without observations. World.step(ticks=1) remains advance followed by snapshot; snapshot reuses presentation_poses. Health, bounds, controllers, simulation timestep and native integrator are unchanged. Gateway integration may replace discarded step results with advance and snapshot().presentation with presentation_poses; current tick remains the simulation-time source on the one owner thread.

Actual NativeOwner profiling used a real 49-body construction World and its private SQLite/CAS, with explicitly synthetic configuration and trusted role inputs submitted directly to the owner thread. It did not qualify authenticated transport, PostgreSQL, launcher or model behavior. The four-second steady workload made 81 presentation and 40 Observe requests with no dispatch fault. Snapshot inclusive time was 0.1261905 seconds of 4.0290403 wall seconds, approximately 3.1%. Nested method timings are not additive, and the initial/final ticks do not establish an aligned whole-owner RTF. The separate cProfile run includes startup and is diagnostic only. Both runs used the existing 10-second lease ceiling, 5000-tick command bound and 0.65 m/s speed; neither completed a full lease qualification.

The focused actual World comparison settled two independent worlds for 1000 ticks, then advanced two moving robots for 200 ten-tick calls (four simulated seconds) using the old discarded-frame calls and new APIs. Timed wall fell from 3.9863617 to 3.8082790 seconds (approximately 4.5%); RTF was 1.0034 versus 1.0503. Timing excludes identical retained trace serialization in both modes. Full public trace SHA256 f38dd89282ea91a6238f9de25892b0f6e72273a00542e132e82d4f3ac0a0af73 and complete integration-state SHA256 f1661004a861de64adee1a2331c51ae328724892dfd9d76db4873b046e214580 were identical.

The compiled construction model SHA256 remains 240de501f2562888f377d19ec14b7277040cb3e45ed6832ca091484929a02a5b. Profile, cooking source, geometry, mass, inertia, aperture contacts and original null-construction model are unchanged. No GLB regeneration follows from this change.

Retained validation:
- 03-public-api-red: exit 1, 2.832 seconds; missing advance seam before implementation.
- 05-public-api-green: exit 0, 6.316 seconds; two public API tests cover construction and null construction, varying batch sizes, moving commands, cancellation, exact frames/state, copied poses, bounds and native-fault latching.
- 06-boundary-comparison: exit 0, 14.596 seconds; exact trace and state comparison above.
- 07-physics-regression: exit 0, 33.043 seconds; all 27 native physics tests passed.
- 08-ruff-format, 09-ruff-lint and 10-diff-check: exit 0.
All seven formal receipts preserve unchanged per-command source hashes. Original setup failure using nonexistent GatewayRequest is retained separately; correcting the profiling script to GatewayFrame is not a production bug fix.

No root gates, downloads, model calls, DB or authenticated socket tests were run by this slice. The integrated construction workload previously stopped near the 10-second wall lease. This small optimization does not prove that failure is resolved, and does not establish G1 or full campaign acceptance. The parent owns the actual gateway integration and terminal-reason diagnosis.
