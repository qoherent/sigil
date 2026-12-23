# Computed alignment orchestration contract

`sigilc session --mode align` owns the complete deterministic design-first
alignment pipeline in one shared private store outside the workspace. It never
launches a model or reads skills; the host runs `sigilc` and dispatches
stateless leaf interpreters. Plain advisory alignment ("align this
implementation") belongs to `sigil-align`.

## Confirm the tool and selection first

1. Run `sigilc --version`. If missing or failing, stop before starting any
   session or child, name the missing binary, and show the official installer:
   - macOS or Linux: `curl -fsSL https://github.com/qoherent/sigil/releases/download/cli-v0.9.0/install.sh | sh`
   - Windows PowerShell: `irm https://github.com/qoherent/sigil/releases/download/cli-v0.9.0/install.ps1 | iex`
   Run an installer only after explicit user agreement. When `sigilc` answers,
   check `sigil --version` once and report any release mismatch without
   blocking the run.
2. Inspect `.sigil/config.json` (and `.sigil/local.json` if present) for
   `tools.sigilc.implementation`. If absent, launch no child and return a
   minimal proposed JSON selection block based on actual observed code
   directories (output only, never editing config). An existing block is
   validated strictly by `sigilc`.

## Session commands

```text
sigilc session start --mode align --run NEW_DIR [--root DIR] [--components A,B]
sigilc session step --run DIR [--failed TASK_ID=REASON ...]
sigilc session commit --run DIR
sigilc session status --run DIR
```

- `--run NEW_DIR` must be outside `--root` and empty/non-existent.
- Optional `--components A,B` narrows full component prose in each file's
  `prompt.md` to the listed components while keeping other in-scope components
  as a compact name index (useful on very large repositories). Without it,
  `sigilc` automatically ranks relevant component contracts first for each file
  with deduplicated Facets, human-readable `qualifiedLabel` claims, and zero
  64-character hex hashes.
- Lower-level primitives (`sigilc align prepare`, `sigilc align ingest`,
  `sigilc align check`) remain available for single-step use.

## Two-phase execution and design gate

`sigilc session` automatically orchestrates both phases in one private store:

1. **Design phase (`phase: "design"`)**: Seeds the private store from both
   `.sigil/claims/interpretations/` and `.sigil/claims/implementation/`, checks
   the full workspace design, and emits self-contained design tasks for any
   unread `.sigil` sources.
2. **Design gate**: After design settles, `sigilc` runs and verifies the final
   linked design check. If the design state is `disjoint` or `incomplete` (or
   any design step failed), `sigilc` launches NO code readers, runs and
   verifies `sigilc align check` on the same private store, and completes with
   the matching `Incomplete` alignment report and design findings.
3. **Code phase (`phase: "align"`)**: If the design is `coherent` or `loose`,
   `sigilc` prepares stale selected files and emits one task per file. If zero
   files are stale, it runs and verifies `sigilc align check` immediately.

## Stateless leaf interpreter handoff (`fast` / `medium` tier)

Every task in `manifest.tasks` — whether `kind: "design"` or `kind: "align"` —
has the same stateless contract:

- Give a fresh, isolated child ONLY `task.prompt` (one self-contained
  `prompt.md` with compiled rules, examples, contracts, target text, and any
  verbatim prior refusals) and `task.output` (path to write flat `.egg` rows).
- Do NOT load `sigil-understand`, `sigil-egglog`, `request.json`, `binding.json`,
  or other workspace files into the child.
- The child writes plain-text `.egg` data rows only (no JSON, no markdown
  fences, no rules, no commentary). Never edit or repair rows in the host.
- Pass `--failed <task.id>=<reason>` to `sigilc session step` for any child
  that crashes, times out, or produces no output file.

## Re-asks, verification, and atomic write-back

`sigilc session step` handles all bookkeeping deterministically:

- Ingests answers serially, verifying binding and path identity on every step.
- Re-asks only refused or unread targets, up to round 3 (at most two re-asks),
  embedding verbatim refusal reasons in each new `prompt.md`. Drift,
  undesigned elements, and unanswered promises never trigger a re-ask.
- Stops on binding mismatch (exit 2) or operational error (exit 3) as a failed
  run without silently re-preparing.
- At completion, runs `sigilc align check` and verifies all report, context,
  and linked design-check identities (`workspaceDigest`, `designBindingDigest`,
  `selectionDigest`, `namesDigest`, `guidanceFingerprint`,
  `vocabularyGeneration`, paths inside the private store, and exact counts).

When `phase` is `complete`:

- If `readyToCommit` is `true`, run `sigilc session commit --run NEW_DIR`. It
  atomically writes back (`tmp` + `rename`) accepted readings for both
  `claims/interpretations/` and `claims/implementation/`, preserving any
  concurrently modified workspace entries and never copying reports or contexts.
  A completed `Incomplete` after legitimate re-asks still commits accepted
  readings.
- If `failed` is `true`, do NOT commit (design readings from earlier in the run
  are not written back either); report every failure and emit no verdict.

## Hand back the bound result

Report from the verified `alignCheck` and matched `workspace.align.json`:

- Exact Implementation state: `Closed`, `Converged`, `Drift`, or `Incomplete`,
  keeping the separate `designState` explicit (never assign `Coherent` to
  implementation).
- Report and context paths, full report `identity`, workspace scope, promise
  roots, private store path, and commit summary.
- For `Drift`: laws, claims, code rows, and locations. For `Incomplete`:
  `incompleteReasons`, `unreadFiles` with last refusals, and `designFindings`.
- Selection limits: exclude patterns with removed counts, `autoExcludedDesign`,
  `emptyFiles`, `unpresentable`, `skippedSymlinks`, and
  `selection.outsideComponents`.
- For undesigned plumbing (logging, build glue, generated code), propose
  specific excludes or designing that behavior as output only. Never edit
  config, excludes, code, or design.
