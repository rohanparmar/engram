---
name: research
description: Investigate technical questions against high-trust primary sources. Use automatically when external standards, official documentation, APIs, papers, source code, licenses, or provenance facts are needed, or when reading legwork can run in a background agent.
---

Spin up a **background agent** to do the research, so you keep working while it reads.

Its job:

1. Investigate the question against **primary sources** — official docs, source code, specs, first-party APIs — not a secondary write-up of them. Follow every claim back to the source that owns it.
2. Write the findings to a single Markdown artifact, citing each claim's
   primary source. Record source version/date, license or redistribution terms
   where relevant, confidence, conflicts, and explicit source gaps. Never turn
   an inference into a claimed benchmark, safety guarantee, supported hardware
   fact, or regulatory conclusion.
3. Match an existing task-report, RFC, ADR, or documentation convention when
   the research is an accepted project artifact. Otherwise write it to the OS
   temporary directory and report the path so exploratory notes do not enter
   the repository by accident. Do not commit or publish the artifact unless
   the user requests that state change.
