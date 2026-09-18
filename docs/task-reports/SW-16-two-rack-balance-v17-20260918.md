# SW-16 second-rack balance and reserve clearance candidate

The original registered v16 route completed rack-01 but stopped during the
rack-02 loaded turn after its original 30,000-tick bound. The retained World was
not advanced. Read-only measurements found a -2.6865 kg m lateral moment and
only right-wheel floor support. A fresh original-start experiment added the
existing finite +0.25 m pickup trajectory for exactly rack-02.base. It completed
the formerly failing turn in 11,970 ticks, then stopped at a later
LOADED_OBSTACLE_DETECTED boundary. It did not place the second base.

That second World also remains paused. Its read-only snapshot, 20 ticks after
the stop, measured a 45.782 mm held-part gap to parked C3's right wheel. This is
not represented as the exact earlier contact/stop sample. The complete negative,
610 equal source inventories, command logs and prediction-only stock balance
table are preserved in the preceding bb5a61e5 evidence checkpoint.

The new immutable construction-full-v17 candidate binds rack-01.base and
rack-02.base to the existing finite +0.25 m pickup trajectory. It lowers only the
second rack's final loaded corridor and final robot position from Y=3.0 to
Y=2.6. The following empty departure turn starts at that new position. The
original CAD floor goal remains (-2, 3, 0); the placement grasp remains within
the existing arm workspace. C3 receives no motion or authority. The north and
south corner stages retain their original speeds and 30,000-tick limits, and
the final approach retains 0.05 m/s. Real proximity, contact, support, stopped
and release checks continue to decide the physical result.

The original 34 parents, 96 requirements, 28 stock parts, 89 generated tasks and
744 bindings remain. Existing profiles and assets remain byte-identical. The
new profile changes its identity and declared zones; stock changes only its
source-profile pin. Battery, charging and energy models are unchanged, as are
the RAD/XML geometry and GLB binary geometry. Existing v14/v16 navigation
acquisition is enabled for the explicit v17 digest; v15 and older behavior are
preserved. The carrier wrapper still explicitly uses its existing v12 base.

The packet retains the initial material RED, intermediate balance-only WIP
checks, clearance RED, five first-clearance fixture failures and final material
checks. One failure identified the next task's old departure coordinate, which
would have generated an unnecessary northward movement; the authored departure
now matches the changed stop. Floating interpolation is compared numerically
at the public route assertion and exactly in the complete route comparison.
These development checks have after-only source provenance, not a clean-source
physical qualification. A shell discovery command also referenced a nonexistent
test filename and exited before running any check; corrected test names were
then used.

Fresh registered original-start two-rack dynamics, canonical second-parent
verification, remaining original construction, full goal and final combined root
gates remain pending at this source freeze. No successful experimental prefix
is transferred to the new registered tuple. No prior-source checkpoint restore
compatibility, LIVE/provider acceptance or completed formal campaign is claimed.

## Registered original-start two-parent qualification

Clean `b71d4f8d` completed all 49 native stages for rack-01.base and
rack-02.base in one World from the original starts, with no constructor
overrides. The actual run took 1088.083767 seconds and ended at tick 315700. All 629 recorded source hashes match before/after and the exact Git
commit; the qualification script is separately hashed.

The former rack-02 s15 deadline completed at tick195370. The revised s22
turn completed at284210 under its unchanged30000-tick bound. Final Place
accepted at300700 reached PLACED315682, observed315700, with its grasp
released,59.330880N floor support,42.516 micrometre support-position error
and part speed9.42e-10m/s. These are public physical readings;
`physical_effect_verified` remains false and no canonical Outcome is invented.

All 8 lossless/scanned artifacts preserve the original log, public presentation,
private-diagnostic balance samples, exact script, inventories and result. A
read-only checkpoint export at this boundary records only public hashes/sizes;
private MJB, integration arrays and metadata stay local. No restore or
post-boundary advancement was used to produce this result. Both earlier
negatives remain unchanged. Remaining original construction, canonical second
parent/full-goal acceptance and combined root gates remain open.

## Same-World remaining-route negative

After the frozen two-rack boundary, the same unchanged registered World
continued with the original solar-01.base stages, without overrides, reset or
restore. Twenty more native stages completed, including pickup and the first
loaded retreat. The following s20 turn, accepted at374800, stopped at its
original deadline and reached FAILED/DEADLINE_EXCEEDED404930. The World is
paused at405000 with solar-01.base still held. No third parent completed.

This continuation consumed89300 actual physics ticks (178.6 simulated seconds)
and334.923334 wall seconds from boundary315700. The original source remained
clean, with all629 before/after hashes matching exact b71d4f8d. Eight scanned
lossless artifacts preserve the script, complete logs, source inventory, final
result, public presentation and read-only diagnosis. The earlier49-stage
two-parent proof remains byte-identical and separately scoped.

At the later paused cut, A1 is near(-12.395399,9.701658), with approximately
98.45mm position error from the declared(-12.4,9.8,0) target. The controller
remains aligning, not settling, despite near-zero speed and heading error.
Measured left-wheel support is zero; right-wheel contacts sum74.079110N.
The total lateral moment is -2.378046kg m, including the unchanged installed
pack's approximately -2kg m. These current-state readings motivate a separate
finite pickup-balance experiment; they do not establish a correction or an
exact fault-tick contact reconstruction. Inspection performed no forward,
step, control mutation or restore. Full construction, canonical second-parent
and later-parent verification, full-goal and combined root gates remain open.
