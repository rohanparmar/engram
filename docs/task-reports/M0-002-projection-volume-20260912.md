# M0-002: release projection fixture volumes

The projection acceptance harness now removes its test container's anonymous
PostgreSQL volume during normal EXIT cleanup. Every selector still creates a
fresh database and runs the same migrations and exact-result guards. This is
bounded CI maintenance; canonical data retention and task statuses are unchanged.

The full hosted run at `6bfb181ced7523a0d066455b5320d9fa371ce2c7`
[failed with runner ENOSPC](https://github.com/rohanparmar/engram/actions/runs/34685679628).
Its log proves 367 site selections and 27 projection scenarios passed before
logging stopped during scenario 28 setup. The official annotation reports no
space for the runner diagnostic log. The missing later log does not establish
whether unlogged work occurred or identify every disk consumer.

One actual local projection selector on clean, unchanged `6bfb181` passed while
leaving its anonymous volume behind. Read-only measurement found 82,763,776
allocated bytes after container removal. The observer subsequently removed only
that invocation's unused volume and its measurement container. This is a
reproduced resource leak, not a measurement of total hosted leakage or a speed
benchmark.

The only script change adds `--volumes` to the existing container-scoped
`docker rm --force` call. Docker documents that this removes associated anonymous
volumes while preserving named volumes. No global prune or retroactive cleanup
of older orphan volumes is added. See the [Docker command reference](https://docs.docker.com/reference/cli/docker/container/rm/).
The existing trap preserves the original test exit; container-removal success
alone does not prove volume removal, so focused validation checks the owned
container and volume identities for absence.

The canonical Homewalk manifest is regenerated from its existing generator;
only this script's digest changes among the same 416 members. Selectors,
migrations, PostgreSQL image, assertions, compiler/toolchain settings and the
full root command retain their existing definitions.

Focused checks reused the original real Docker observer and existing offline
build cache. The positive selector
`homewalk_generic_supports_cannot_project_without_source_qualification` passed
exactly once with zero ignored tests (exit 0; 71.670918 seconds including the
observer). The deliberately unmatched `engram_projection_cleanup_missing_case`
ran zero tests and triggered the existing exact-case guard (expected exit 1;
8.829355 seconds). Both normal cleanup paths left the exact created container
and anonymous volume absent. No manual cleanup was needed on the fixed runs.

One shared postcondition verifier returned exit 1 on the retained original RED
observation and exit 0 on each new observation. The baseline was not rerun; its
actual product test remains PASS and its resource-release postcondition FAIL.
Both new executions had unchanged, hash-recorded dirty source over `6bfb181`.
These are local lifecycle checks, not clean-commit or whole-suite results.

The [portable archive](evidence/m0-002-projection-volume-20260912.tar.gz) and
[manifest](evidence/m0-002-projection-volume-20260912.manifest.json) retain the
original and fixed observations, exact commands/source bodies, postcondition
verifier, hosted termination records and primary Docker references. All
212 regular members passed exact byte readback. Archive SHA256:
`76f5e4bb4f402d6651049cad8b651c3fdc7288e9719786f669f77f7ab5a8b804`.

`./scripts/mise.sh exec -- just fmt` passed in 4.823616
seconds; `./scripts/mise.sh exec -- just lint` passed in
52.215090 seconds. Both retained unchanged source snapshots.
Their raw log SHA256 values are respectively
`4157e67281bd861796b259ed6b1233f9d9ce8984c1c12b5e2519d1d1b576fce4` and
`1ae709c6e0b13691f2a3178118a8c914760f7de52aec72a59c81ebfc04f4f5d6`; exact receipts remain in
`/tmp/engram-hosted-disk-20260912/implementation/82-projection-volume-fmt.json`
and `83-projection-volume-lint.json`. The canonical secret rules also found zero
findings across all 212 decoded text members of the archive. This is a bounded
secret scan, not complete supply-chain acceptance.

After those gates, only this report was updated with their terminal results.
The full test command will run once through the hosted locked-toolchain workflow
at the signed successor; a duplicate local full suite is not claimed.

Full acceptance requires the next exact hosted candidate to finish all root
phases, container-index checks and unchanged-lock checks. Existing successful
workflows retain their original source identities. The absent required
security-supply-chain check remains a separate merge blocker. No native parity,
Homewalk physical capture, device qualification or whole-product completion is
claimed by this repair.
