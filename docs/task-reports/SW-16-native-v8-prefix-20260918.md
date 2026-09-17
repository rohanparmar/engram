# Fresh original-start v8 native prefix

Clean source `9feee53a` combines integrated `6390b26e` with the immutable v8
route change. The native qualification began from the declared original seven
robot starts and all 28 CAD stock poses, with the installed battery/charging
bodies present. No commissioning pose, state reset, policy, model, canonical
success setter or private evaluator flag was used.

All 24 stages of rack-01.base completed through public bounded World commands.
The base reported PLACED at tick 140080, observed at tick 140100, after physical
release and empty-arm stow. Its actual presentation position was
(-6.000025906, 2.999957175, -0.000013361) metres. The final robot reading had
zero non-support contacts. Sum of measured stage durations was 520.850 wall
seconds; placement itself took 20.860 seconds. These are measured component
durations, not a whole-demo throughput claim.

The same untouched World then began rack-02.base. Its result is pending at this
receipt cut. The exact log prefix ends after the first parent completion; the
process is still running rather than having a successful final exit. Actual
81-body presentation frames at ticks 0 and 140100, the frozen source inventory,
the exact command and compressed/raw byte hashes are retained in
`tests/swarm/full_material/evidence/fresh-v8-prefix/receipts.json`.

The integrated material, route, native geometry, actual importer and tamper
checks passed ten tests in 7.210 seconds on the same fixed source. This receipt
does not establish canonical task verification, two-parent route completion,
six-worker useful participation, battery compatibility or final-goal acceptance.
Those gates remain separate. Root fmt/lint/test are the coordinator's integrated
checks and are not claimed by this native receipt.

The fresh two-parent prefix subsequently completed: rack-02.base reached PLACED
at tick 322082, observed 322100, after every installed west-approach stage. Its
placement/release/stow took 63.167 wall seconds. Both public floor readings had
59.33088 N support, inactive grasp connectors, approximately 9.42e-10 m/s part
speed and below 1.9e-12 rad/s angular speed. Actual base positions remained
(-6.000025894,2.999956832,-0.000013361) and
(-2.000012846,2.999991972,-0.000013361). C3 received no command or state edit.
This is fresh original-start native feasibility of the two bases; both readings
correctly retain physical_effect_verified=false outside canonical verification.

Continuation in the same World exposed the next real route failure:
solar-01.base's first empty navigation stopped CONTACT_DETECTED at 323540.
The turning empty arm contacts C3.chassis through A1.arm.roll and A1.arm.pitch;
the measured depths at the stopped reading were 0.00014553 and 0.00006759 m.
The northbound turn is therefore not a qualified departure from this new west
approach. No next route or recovery is accepted by this receipt. The World is
retained at tick 323600 for diagnosis without a reset. Exact full logs, actual
three native frames, continuation source and the 49-stage measured timing are
archived in `tests/swarm/full_material/evidence/fresh-v8-two-bases/receipts.json`.

The retained World subsequently placed solar-01.base through an explicitly
diagnostic recovery. After the original contact stop, passive simulation let
the contact separate; bounded new navigation commands used declared diagnostic
waypoints. A second diagnostic turn stopped CONTACT_DETECTED at tick 330210;
its contact identity was not captured before separation. A fresh bounded
recovery completed at tick 339930, observed 339940, and the unchanged original
third-parent stages 4 onward then physically placed the base at tick 444136,
observed 444140. No robot, stock, or installed-part pose was reset.

The final public reading reports position
(-8.000001550,6.999988585,-0.000000600) metres, actual floor support
64.478058871 N, inactive grasp, part speed 2.73e-13 m/s and angular speed
2.22e-12 rad/s. physical_effect_verified remains false. The completed original
parent prefix remains exactly two parents: the third base is a diagnostic
physical placement after retained failures, not a passing original route or
canonical task. The exact full log, all four actual native frames, diagnostic
probe sources, public reading, and archive/raw hashes are retained in
`tests/swarm/full_material/evidence/v8-third-base-diagnostic/receipts.json`.
Six archive/raw pairs were independently decompressed and hash checked during
this evidence-only update; no source behavior changed or acceptance gate reran.
