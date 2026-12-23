# Computed design orchestration contract

`sigilc session --mode design` owns all deterministic state and bookkeeping:
private store seeding, immutable seed copies, queue discovery, per-source
self-contained `prompt.md` preparation, bounded re-ask rounds, identity and
SHA-256 verification, and atomic per-file write-back. `sigilc` never launches a
model or reads skills; the host only runs `sigilc` and dispatches stateless leaf
interpreters.

## Confirm the tool first

These skills belong to the Sigil release named in the installer URLs below, and
`sigil` and `sigilc` should come from that same release. Before starting a
session, run `sigilc --version`. When it fails or is not found, stop before any
session, child, or store write. Hand back that `sigilc` is missing and show the
official installer for the user's platform:

```text
macOS or Linux: curl -fsSL https://github.com/qoherent/sigil/releases/download/cli-v0.9.1/install.sh | sh
Windows PowerShell: irm https://github.com/qoherent/sigil/releases/download/cli-v0.9.1/install.ps1 | iex
```

Run the installer only after the user explicitly agrees, and only once. Judge
the install by printed errors and `sigilc --version` (or `~/.local/bin/sigilc`
on macOS/Linux, `%LOCALAPPDATA%\Sigil\bin\sigilc.cmd` on Windows). If the
release is unavailable, point to
https://github.com/qoherent/sigil/blob/main/docs/install/README.md#build-from-source
and do not retry. Never replace an already-working `sigilc` unless asked or the
user accepts a release mismatch offer.

When `sigilc` responds, check `sigil --version` once per run:

- Matches the release named above: continue.
- Older release: name both versions, show the installer above, ask once without
  waiting, and continue. Run the installer only if the user says yes.
- Newer release: note it and continue with no installer offer.
- `sigil` not found: note release match is unconfirmed and continue.

## Session commands

```text
sigilc session start --mode design --run NEW_DIR [--root DIR] [--source PATH ...]
sigilc session step --run DIR [--failed TASK_ID=REASON ...]
sigilc session commit --run DIR
sigilc session status --run DIR
```

- `--run NEW_DIR` is a unique run directory outside the design workspace
  (`--root`) and must be empty/non-existent; `sigilc` enforces both.
- Omit `--source` to read every unread source in the workspace (full design).
- Pass one or more `--source PATH` flags (exact workspace-relative paths, e.g.
  discovered via `sigilc tree --root .`) to read only those sources while
  running an unfiltered linked check over the workspace.
- Lower-level primitives (`sigilc prepare`, `sigilc ingest`, `sigilc check`,
  `sigilc extract-guidance`) remain available for single-step inspection.

## Stateless leaf interpreter handoff (`fast` / `medium` tier)

Each entry in `manifest.tasks` carries:

| Field | Meaning |
| --- | --- |
| `id` | Task identifier (`design:<source>`), used with `--failed` if a child cannot finish. |
| `target` | Exact workspace-relative `.sigil` source path. |
| `round` | Attempt number (`1`, `2`, or `3`). |
| `prompt` | Path to one self-contained `prompt.md` containing compiled rules, allowed vocabulary, worked examples, `#handle` Facets with `names`, Logic flow groupings, deduplicated read-only context, and any verbatim prior refusals. |
| `output` | Path where the child writes its flat `.egg` data rows. |
| `requestedUnits` | Number of stale units presented. |
| `priorRefusals` | Verbatim refusal reasons from the previous round (already embedded in `prompt.md`). |

Dispatch one fresh, stateless child per task with no inherited conversation:

- Give the child ONLY `task.prompt` and `task.output`.
- Do NOT load `sigil-understand`, `sigil-egglog`, `request.json`, `binding.json`,
  or separate guidance files into the child.
- The child reads `task.prompt` and writes ONLY plain-text flat `.egg` rows to
  `task.output` (no JSON, no markdown fences, no rules, no commentary).
- Never edit, repair, or synthesize rows in the host. Pass exact child output
  unchanged into `sigilc session step --run NEW_DIR`.
- If a child crashes, times out, or fails to produce `task.output`, pass
  `--failed <task.id>=<reason>` to `sigilc session step`.

## Re-asks, verification, and atomic write-back

`sigilc session step` automatically:

1. Ingests each completed `task.output` serially against its `binding.json` in
   the private store and verifies ingest identities.
2. Re-prepares any source with refused or unread units (up to round 3, i.e. at
   most two re-asks) into a fresh directory with verbatim prior refusals
   embedded in the new `prompt.md`.
3. Stops a source as failed on binding mismatch (workspace changed mid-run) or
   operational error rather than silently re-preparing.
4. Once all design tasks settle, runs the final unfiltered linked `sigilc check`
   and verifies every identity field and SHA-256 hash across the report,
   judgment context, review view (`.linked.review.md`), and review evidence
   (`.linked.review.json`).

When `phase` is `complete`:

- If `readyToCommit` is `true` (no operational/delegation/identity failures),
  run `sigilc session commit --run NEW_DIR`. It atomically copies accepted
  readings (`tmp` + `rename`) into `<root>/.sigil/claims/interpretations/`,
  leaving concurrently modified workspace entries untouched and never copying
  reports or contexts back. An `incomplete` state after legitimate re-asks
  still commits accepted readings.
- If `failed` is `true`, do NOT commit; report every entry in `failures` and
  emit no design verdict.

## Hand back the result

Report from the verified `designCheck` object:

- State: `Coherent`, `Loose`, `Disjoint`, or `Incomplete` (never implementation
  states `Closed`, `Converged`, or `Drift`).
- Findings from the matched report (class, law, claims, component, section,
  detail); flow findings are warnings.
- Artifact paths (`report`, `judgmentContext`, `reviewView`, `reviewEvidence`),
  `workspaceDigest`, private store path, and commit summary (`written`,
  `retainedConcurrent`).
- For `Incomplete`, list remaining `unread` units with their last refusal
  reasons and any `unresolvedImports`.
