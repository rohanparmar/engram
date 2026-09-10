# E-06 campaign-gate prerequisite: process cancellation test synchronization

Base: `2cf5235d0a08f403d447dbf5365c31503b3e6f6b`, containing fixed runtime
`2fe78406c4919ffa3315a21c9d011e1db3604010` and its retained failed gate.
Branch: `task/E-06-process-cancellation-wait`.
Status: bounded test/fixture correction; integrated full gate and review pending.

## Scope and requirement delta

The user-assigned campaign includes repairing its full-gate blockers. Canonical
M10-003 and its M10-001/M3-007 dependencies remain TODO; this is not their
acceptance. Preserve the [existing private process lifecycle](M10-003.md),
FR-OUT-001 and the product rules requiring explicit deadlines, stable execution
keys, no duplicate dispatch, and cancellation-aware code. Original E-13 keeps
the bundled executable/identity restrictions intact. No new adapter or protocol
contract is introduced here.

The [clean fixed2fe full gate](E-03-runtime-gate-2fe7840.md) fails two existing
cancellation tests waiting for lifecycle cursor1. The same failure is recorded
historically in [M0-009](M0-009.md). Their polling helper permits400 five-millisecond
sleeps while every raced adapter permits ten seconds including child startup.
Twenty-five subsequent warm sequential/concurrent runs pass700 tests; they do
not establish the actual cold-launch cause or replace the failed full result.

A new deterministic fixture-only case delays Start by five seconds before opening
the genuine SQLite journal. It uses the existing public ProcessRobot owner,
canonical bound procedure and authorized Execution. Cancellation and Observe are
not delayed. The unchanged test helper fails with the exact cursor1 symptom at
2.69 seconds. Wrapping its same read-only polling loop in the existing ten-second
adapter-sized timeout makes the unchanged test pass at5.24 seconds. No runtime
deadline or cancellation assertion is relaxed. The historical full-run delay's
cause remains unobserved; the shorter test synchronization budget is independently
reproduced and corrected.

The regression verifies STARTED -> STOP_REQUESTED -> SAFE_STOPPED, one terminal
report/cancellation, unchanged cursor progression and exact terminal replay.
All original three racing scenarios and all other execution tests remain.
The general ProcessRobot implementation, process wire epoch, fixture identity,
HTTP executable restrictions, policy, Authority and physical dispatch are unchanged.
Only one new synthetic idempotency key in the bundled fixture gains delayed Start.
No sensor/device/model/robot qualification or Homewalk execution is claimed.

## Exact development checks

Original numbered receipts/logs and before-command source patches are retained
under `/tmp/engram-process-cancel-wait.lLXf6v`; the coordinator seals them and
publishes their immutable archive with final fixed-source checks. These are
source-identified development runs, not a clean combined full-test certificate.

| Receipt | Exit | Output bytes | SHA-256 |
| --- | ---: | ---: | --- |
| 01-delayed-start-red.json | 101 | 2379 | `f38d076aef73eb657406f13e382e0827ada98f03d008d7edb8d6b4cf671e81b3` |
| 02-delayed-start-green.json | 0 | 518 | `08c5c9501c4ff6a2828cfe3e13859ab5a82453035ce8810856378c260526f2fe` |
| 03-wait-format.json | 0 | 2031 | `38b665e6cce3e03145a877c77a5c2cd8e73a1613562f4fccee713b26f4a3f565` |
| 04-process-runtime-all.json | 0 | 2571 | `09fd089bb56fd127fc3c51599dd63bc8c0e8f6a114d2b5aa0c397a005e8a5b19` |
| 05-execution-all-targets.json | 0 | 4386 | `b6ec0bcc196a93742bc194794a89f1c7ededf33e1c4713c606ae1ddfac36980b` |
| 06-wait-lint.json | 0 | 35006 | `d26a375d3afb2edd8b42a1527df3ff1ca544ee1cafcfb67ae96ec79856cccdb1` |

Receipt01 is the genuine RED and02 the corresponding GREEN. Formatting03,
all29 process-runtime tests04, all42 execution-crate all-target tests05 and
full root lint06 pass. All original failures remain retained, not overwritten.
The full combined `just test`, explicit persistence integration, independent
Standards/Spec reviews and main promotion remain pending. No canonical task,
Homewalk consumer lock, RFC acceptance or campaign acceptance status changes.
