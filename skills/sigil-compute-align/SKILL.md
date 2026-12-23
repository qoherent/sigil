---
name: sigil-compute-align
description: Run a computed Sigil 0.9 implementation check with `sigilc session --mode align`, reading the full design first and then whole code files, and hand back Closed, Converged, Drift, or Incomplete with verified findings and proposed excludes. Use for explicit computed implementation checks, `sigilc align`, or this skill; plain advisory code alignment stays with `sigil-align`.
---

# Computed implementation alignment

Run design-first computed implementation checks through
`sigilc session --mode align`. `sigilc` owns every deterministic step across
both phases — single private store seeding from design and implementation
caches, full-design queue and linked check, design gate (`disjoint`/`incomplete`
blocks code readers), deduplicated per-file `prompt.md` generation with
relevance-ordered component contracts, bounded re-asks (up to two per target),
six-file identity verification, and atomic write-back — while launching no
model or worker.

Read the [orchestration contract](references/computed-alignment.md) before
running. First confirm `sigilc --version` responds (if missing, launch no child
and return the official installer command; check `sigil --version` once for
release mismatch). Then require effective `tools.sigilc.implementation` in
`.sigil/config.json` / `.sigil/local.json`; if absent, launch no child and
return a proposed minimal JSON selection block as output only.

The session loop is:

1. Start the session outside the workspace:
   `sigilc session start --mode align --run <NEW_DIR> --root <WORKSPACE> [--components A,B]`
2. While `manifest.tasks` is non-empty (first any unread design sources in
   `phase: "design"`, then stale implementation files in `phase: "align"`),
   delegate each task to a fresh, stateless interpreter child (`fast` / `medium`
   tier). Give the child ONLY `task.prompt` (one self-contained `prompt.md`)
   and `task.output` (where it writes flat `.egg` data rows). Do NOT load
   `sigil-understand`, `sigil-egglog`, `request.json`, or `binding.json` into
   the child.
3. Advance with `sigilc session step --run <NEW_DIR>` (passing
   `--failed TASK_ID=REASON` for any crashed/timed-out child). Repeat step 2
   for any re-asks or when `phase` transitions from `design` to `align`.
4. When `phase` is `complete` and `readyToCommit` is `true`, run
   `sigilc session commit --run <NEW_DIR>` to atomically write back accepted
   readings from both design and implementation stores. If `failed` is `true`,
   do not commit and report the exact failure.
5. Hand back the verified Implementation state (`Closed`, `Converged`, `Drift`,
   or `Incomplete`), separate design state, matched report/context paths and
   identities, findings, unread files, selection excludes and outside
   components, and proposed excludes or design additions for undesigned
   plumbing (output only).

This skill is standalone and requires no sibling skill folders. Never edit
configuration, excludes, code, or design, and never assign the design state
`Coherent` to implementation.
