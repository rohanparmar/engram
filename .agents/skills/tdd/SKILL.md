---
name: tdd
description: Test-driven development. Use automatically when implementing or changing behavior at a testable seam, fixing a bug with a reproducible failure, or when the user asks for test-first work, red-green-refactor, or integration tests.
---

# Test-Driven Development

TDD is the red → green loop. This skill is the reference that makes that loop produce tests worth keeping: what a good test is, where tests go, the anti-patterns, and the rules of the loop. Every section applies on every cycle — consult them before and during the loop, not after.

When exploring the codebase, read `docs/glossary.md` so test names and
interface vocabulary match Engram's domain language, and respect accepted RFCs
and ADRs in the area you're touching.

For Engram, the exact task's acceptance criteria and required tests are a
floor. Machine contracts, protocol compatibility, migrations, safety and
security invariants, and cross-language conformance may require multiple test
levels; never collapse them to a single check for minimalism.

## What a good test is

Tests verify behavior through public interfaces, not implementation details. Code can change entirely; tests shouldn't. A good test reads like a specification — "user can checkout with valid cart" tells you exactly what capability exists — and survives refactors because it doesn't care about internal structure.

See [tests.md](tests.md) for examples and [mocking.md](mocking.md) for mocking guidelines.

## Seams — where tests go

A **seam** is the public boundary you test at: the interface where you observe behavior without reaching inside. Tests live at seams, never against internals.

**Test only at pre-agreed seams.** Before writing any test, write down the
seams under test. A seam explicitly established by the task graph, canonical
protocol/API/schema, accepted RFC/ADR, or the user's request is already agreed;
state it and proceed. Ask the user only when the correct public seam is
materially ambiguous. You can't test everything — agreeing the seams up front
is how testing effort lands on critical paths and changed invariants.

Ask: "What's the public interface, and which seams should we test?"

## Anti-patterns

- **Implementation-coupled** — mocks internal collaborators, tests private methods, or verifies through a side channel (querying the database instead of using the interface). The tell: the test breaks when you refactor but behavior hasn't changed.
- **Tautological** — the assertion recomputes the expected value the way the code does (`expect(add(a, b)).toBe(a + b)`, a snapshot derived by hand the same way, a constant asserted equal to itself), so it passes by construction and can never disagree with the code. Expected values must come from an independent source of truth — a known-good literal, a worked example, the spec.
- **Horizontal slicing** — writing all tests first, then all implementation. Bulk tests verify _imagined_ behavior: you test the _shape_ of things rather than user-facing behavior, the tests go insensitive to real changes, and you commit to test structure before understanding the implementation. Work in **vertical slices** instead — one test → one implementation → repeat, each test a **tracer bullet** that responds to what the last cycle taught you.

## Rules of the loop

- **Red before green.** Write the failing test first, then only enough code to pass it. Don't anticipate future tests or add speculative features.
- **One slice at a time.** One seam, one test, one minimal implementation per cycle.
- **Refactoring is not part of the loop.** It belongs to the review stage (see the `code-review` skill), not the red → green implementation cycle.

After the narrow loop is green, run the affected Engram checks and the root
`just fmt`, `just lint`, and `just test` gates before claiming completion.
Never hand-edit generated files to make a test pass; change the canonical
source and regenerate them.
