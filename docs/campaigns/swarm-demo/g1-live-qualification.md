# G1 LIVE navigation qualification — 2026-09-17

G1's live-model → canonical authorization → native MuJoCo → verified Outcome →
headed browser path passed for one C1 navigation task. This is not full
construction-demo acceptance. All later construction, service, recovery and
three-rehearsal gates remain required.

Runtime source: frozen `51a2f627`, separate `engram-swarm-live` worktree. The
current binary was built using managed offline Cargo at that source and copied
to the frozen checkout. Its SHA-256 is
`fe80790e0079f50293039149502724add61d09d2d6e5229097096476f33f49a5`.
The existing built viewer was copied unchanged; its exact installed-input hashes
remain in the private setup receipt. This was not a fresh viewer build.

The operator explicitly approved candidate
`92b9b81e13ef0de15e988cd6c0bb92bbf38e60b2c43eb25ec692f0337057ad53`
and Cedar policy
`dd49fe2d8783219c69af50565f65d62a0624e7e23c8eb9c3cf0f4fdd997d3caf`.
This authorizes only the retained mission/boot's C1 navigation to `work-c1`,
maximum speed 0.65 m/s, bounded 10-second leases. It cannot authorize another
boot or construction/service policy. Approval/configuration files remain private.

## Observed result

- Mission `01a0af3d-267e-71ac-93b3-36d0b92a9bc5`;
  run `01a0af3d-267e-7836-aa03-42cbcfea5c74`.
- Two real Codex-login turns selected `gpt-6-astra` and provider `openai`.
  Supervisor: 4,739 total tokens, 19.021305 seconds. Worker: 5,015 total tokens,
  20.63434 seconds. Each retained four tool calls; both driver receipts COMPLETED.
  Immutable returned provider identity was absent; no stronger model pin claimed.
- Canonical cursor 9: task VERIFIED, Decision USE, acknowledged command,
  completed AdapterReport, SUCCEEDED Outcome with VERIFIED effect and **66**
  observation references. Public resources were available after verification.
- The headed Chrome live screenshot shows actual C1 movement. The final frame
  of the same continuous recording shows Complete, cursor 9 and C1 near
  `(0.94, -2.00, 0.22)` versus initial `(-3, -2, 0.22)`.
- Continuous VP8 recording: 48.120 seconds, 1920×1080. Both inspected frames and
  recording are retained. Hardware GPU renderer identity was not captured;
  full visual/occlusion/performance acceptance remains NOT_RUN.
- Shared LIVE budget charged 46.506900833 seconds; 1753.493099167 seconds remain.
  The previous missing budget file was created by the existing budget owner at
  first reservation, not reset. No fallback or other paid API allowance was used.
- Launcher ended normally and stopped its browser/native/backend children.
  Its owned PostgreSQL database is preserved for subsequent inspection.

## Commands and evidence

Managed `cargo build --offline --locked -p engram-inspector-api --bin engram-swarm`
passed. With the qualified native Python environment and `PYTHONPATH=.:python:gen/python`,
`python -B -m tools.swarm.local_setup setup --config <private-g1c-config>` returned
SETUP_READY, policy false, calls 0. `... local_setup up ...` prepared the exact
candidate, waited for approval, activated it, recorded the LIVE result and exited
0 with LAUNCH_STOPPED. Private paths and command subprocess logs remain under
`~/.local/share/engram/swarm/g1c/`; they are not distributable credentials.

Initial setup failed because Docker Desktop was stopped. After `docker desktop
start`, the same offline setup passed. A post-run screenshot command found the
browser already closed; the final frame was extracted from the retained recording
and visually inspected. These failures were not replaced by success claims.

[Public manifest](evidence/g1-live-20260917.json) and
[evidence archive](evidence/g1-live-20260917.tar.gz) retain the sanitized model
receipts, canonical result, video and frames. Archive SHA-256:
`752d5ba1b0c9cecfb8abfd3aa2eadaa250fcfa5ac73be319efb63e085b6032b4`.
The runtime result's original `browser_acceptance: NOT_RUN` field is preserved;
the later manual inspection above is separate evidence, not a rewritten receipt.
