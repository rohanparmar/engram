---
name: resolving-merge-conflicts
description: "Use when you need to resolve an in-progress git merge/rebase conflict."
---

1. **See the current state** of the merge/rebase. Check git history, and the conflicting files.

2. **Find the primary sources** for each conflict. Understand deeply why each change was made, and what the original intent was. Read the commit messages, check the PRs, check original issues/tickets.

   For Engram task branches, start with the exact task blocks, task reports,
   accepted RFCs/ADRs, and affected machine contracts. GitHub context is
   secondary unless the user identifies it as authoritative.

3. **Resolve each hunk.** Preserve both intents where possible. Where
   incompatible, pick the one matching the merge's stated goal and note the
   trade-off. Do **not** invent new behaviour. A conflict involving public
   semantics, locked safety/security/privacy decisions, or incompatible
   machine contracts requires the RFC or human approval prescribed by Engram;
   stop at that decision boundary. Regenerate generated files from the chosen
   canonical source instead of hand-editing them. Always resolve; never
   `--abort`.

4. Run the narrow checks for every conflicted surface, then Engram's root
   `just fmt`, `just lint`, and `just test` gates. Fix anything the merge broke
   and record every skipped or unavailable check.

5. **Finish the merge/rebase.** Stage only the resolved scope and preserve DCO
   sign-off (`git commit -s`) when a merge commit is required. If rebasing,
   continue until all commits are rebased and verify the resulting history.
