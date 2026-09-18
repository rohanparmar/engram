# SW-16 stopped loaded-target settling

This narrow follow-up to6712083c/e16de3ce preserves the failed original
v13 World at114750 and its original30,000-tick final-turn deadline. A fresh
exact50-tick-boundary reproduction retained public pose/motion and loaded
controller state every500ticks. It measured final position15–17mm, heading
under.025rad and measured linear/yaw speeds under.02 while aligning was true
and settling stayed false. The internal15mm entry continued tiny steering
commands, so the original continuous stopped dwell could never start.

Explicit full-v15 adds one opt-in control-mode transition: when aligning and
ALL original final pose and measured stopped bounds already hold, brake and
enter settling. The unchanged continuous dwell and every later pose/stop check
remain required; leaving final bounds exits settling. Position20mm, heading
.025rad, speed/yaw.02, all force/contact/lease/deadline bounds are unchanged.
Earlier tuples retain false by default. Versioned controller checkpoint metadata
binds this option; compatibility with previous-source cuts is not claimed.

The new tuple differs from frozenv13 only in profile identity and this explicit
flag (plus content-addressed stock/manifest/scene provenance). All original
34parents/96requirements/28stock and743stages remain. Root navigation owns a
separatev14; this slice does not include or qualify that navigation change.

The exact negative trace/source and read-only private-cut hash/size metadata are
retained; native arrays remain private. A fresh complete commissioned original
mast pickup/carry/mate/release/stow run is required and pending. No native full
mission, canonical, provider, LIVE or final-goal acceptance is claimed.

## Frozen complete component result

The clean frozen ab50706a source passed both native cases in 477.786s
wrapper time. All 61 measured source hashes match before/after. The original
mast pickup, seven authored loaded moves, original base-to-mast placement,
release and empty stow completed. The formerly failing final-heading leg
completed at 98,700; Place accepted 106,300 and reached PLACED 126,171 inside
its unchanged 30,000-tick bound. The final public reading reports an active,
correctly bound mate, no grasp attachment, 0.3059989323 N actual mate contact,
5.6984e-7 m mate residual and 3.1677e-7 m/s part speed; latch fault is false.
The separate actual cancellation-before-attachment regression also passed.

This test commissions A1 at the measured preceding empty posture and the
required base at its final pose before the first tick. It proves this complete
component path, not original-start construction, canonical verification,
provider behavior or full-goal acceptance. The sensor's physical_effect_verified
field remains false. Prior v13 failure and its paused World remain retained.
Exact command, source inventory, public readings and lossless/scanned logs are
in evidence/mast-settling-v15/green-receipt.json; no private native arrays enter
the packet. Independent Spec and Standards reviews of e16de3ce...ab50706a found
no blocker. Root gates and combined-source qualification remain pending.
