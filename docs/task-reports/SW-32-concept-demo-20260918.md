# SW-32 isolated concept presentation — 2026-09-18

This is the user's separately assigned [scripted concept objective](../campaigns/swarm-demo/concept-demo.md),
not completion of the original SW-32 task or formal campaign acceptance.

## Implementation

A separate browser page composes the original 28-part solar/rack CAD with
procedural robots, deterministic choreography, a simulated CAD workstation,
Codex coordination messages, six worker cards, timeline/camera controls and
local World Labs splat/collider import with alignment settings. Persistent labels
identify authored behavior. No canonical, backend, policy or physical dispatch
surface is changed. Existing index viewer and source-plan acceptance stay intact.

## Development evidence

- Initial concept build/typecheck passed. Viewer tests initially passed 11/11.
- Headed Chrome exposed a genuine CAD load failure: multi-primitive GLB nodes
  are groups, not individual meshes. The renderer now clones complete component
  groups and their target edges. The same browser then reported ready=true and
  displayed the original CAD assembly.
- Private cached reference standalone RAD import rendered successfully. No user
  World Labs export has been supplied or aligned; the default remains a layout
  preview. No reference assets are added to the repository.
- Review reproduced a duplicate-JSON GLB resource-validation bypass without
  making an external fetch. The extracted old validator failed the regression
  with 'Missing expected exception'; complete chunk validation plus a local-only
  loading manager fixes it. All 13 viewer tests then passed.
- Additional review fixes remove stale colliders when changing worlds, serialize
  import controls, preserve inspection/service positions through chapter joins,
  and dispose owned Spark, sprite and replaced collider resources.

## Final verification

Final source pin, browser checks, two-axis review, root gate results and any
limitations will be appended after execution. No full acceptance claim is made
by this development snapshot.
