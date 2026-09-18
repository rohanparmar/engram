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
