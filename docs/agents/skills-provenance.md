# Agent skills provenance

The skill packages below are vendored as editable repository files. Local
changes adapt invocation and behavior to Engram's task graph, glossary,
quality gates, DCO, safety, and evidence requirements.

| Source | Pinned revision | License | Installed packages |
|---|---|---|---|
| [`mattpocock/skills`](https://github.com/mattpocock/skills) | `a621cc4f755d1da9c35dc3bb3abbd1d2a3208670` | MIT, Matt Pocock, 2026 | `diagnosing-bugs`, `tdd`, `codebase-design`, `code-review`, `resolving-merge-conflicts`, `research`, `writing-for-agents`, `domain-modeling` |
| [`DietrichGebert/ponytail`](https://github.com/DietrichGebert/ponytail) | `16f29800fd2681bdf24f3eb4ccffe38be3baec6b` (`package.json` 4.8.4, post-`v4.8.4`) | MIT, DietrichGebert, 2026 | `ponytail` |

The upstream license notices are preserved under `.agents/skills/licenses/`.
The packages were installed with Codex's GitHub skill installer and then
modified in place. Updating from upstream requires reviewing and reapplying
the Engram adaptations; do not blindly overwrite the vendored copies.
