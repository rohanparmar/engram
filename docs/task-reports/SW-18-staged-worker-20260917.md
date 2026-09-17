# SW-18 staged worker coordination

Status: IN_PROGRESS; explicit model-tool and scheduler integration.

Installed construction workers can propose named v2 stages and separately retain
their own partner consent. Trusted launcher bindings determine the permitted
primary roster. Operation journals retain exact scoped request bytes across
restart and refuse roster substitution. The public context guard admits only
the worker's assigned task or the exact configured cooperative stage.

The scheduler waits for stage predecessors, wakes the partner for current
consent, then wakes the primary for the effect. A running stage does not create
repeated model turns; UNKNOWN can wake recovery. The launcher includes declared
partners in its worker roster while retaining the existing cumulative LIVE
budget and four-call ceiling. No provider calls or policy activation occurred.

The new retained-consent test first failed on unsupported staged configuration;
the partner-context test failed with HTTP_SCOPE_MISMATCH before implementation.
Staged and legacy model-tool tests passed 19 cases in 3.461 seconds. Fleet,
staged-wake, launcher and staged-tool checks passed 12 cases in 1.648 seconds.
These synthetic HTTP/provider tests are not canonical or LIVE acceptance.
