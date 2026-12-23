---
name: sigil-compute-design
description: Run the computed Sigil 0.9 design claims session with `sigilc session` and hand back the verified state — Coherent, Loose, Disjoint, or Incomplete — with the computed findings report and review bundle. Use when the request names design claims, `sigilc check`, `sigilc session`, computed design findings, or this skill; plain advisory design review belongs to `sigil-evaluate`.
---

# Computed design evaluation

Run computed Sigil 0.9 design validation through `sigilc session --mode design`.
`sigilc` owns every deterministic step — private store seeding, unread queue
discovery, self-contained `prompt.md` generation, bounded re-ask rounds (up to
two re-asks per source), SHA-256 identity verification, and atomic per-file
write-back — while launching no model or worker.

Confirm `sigilc` responds before any other step. When it does not, launch no
child, name the missing binary, show the official installer command from the
[orchestration contract](references/computed-evaluation.md), and run it only if
the user explicitly agrees. Check `sigil --version` once per run and note any
release mismatch as the contract describes.

Read the [orchestration contract](references/computed-evaluation.md) before
running. Its loop is:

1. Start a session outside the workspace:
   `sigilc session start --mode design --run <NEW_DIR> --root <WORKSPACE> [--source PATH ...]`
2. While the returned manifest lists pending `tasks`, delegate each task to a
   fresh, stateless interpreter child (`fast` / `medium` tier). Give the child
   ONLY `task.prompt` (a single self-contained `prompt.md` with compiled rules,
   examples, `#handle` Facets, and any verbatim prior refusals) and `task.output`
   (where it writes flat `.egg` data rows). Do NOT load `sigil-understand`,
   `sigil-egglog`, `request.json`, or `binding.json` into the child.
3. Advance the session with `sigilc session step --run <NEW_DIR>` (passing
   `--failed TASK_ID=REASON` for any crashed/timed-out child). Repeat step 2
   only for any re-ask tasks the step emits.
4. When `phase` is `complete` and `readyToCommit` is `true`, run
   `sigilc session commit --run <NEW_DIR>` to write accepted readings back
   atomically. If `failed` is `true`, do not commit and report the exact failure.
5. Hand back the verified state (`Coherent`, `Loose`, `Disjoint`, or
   `Incomplete`), findings report, review view/evidence paths, and any remaining
   unread units or unresolved imports.

This skill is standalone and requires no sibling skill folders. It evaluates an
existing Sigil 0.9 design and never authors, revises, or deletes design files.
Never emit a design state without a verified report from `sigilc`.
