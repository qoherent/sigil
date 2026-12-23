# Compact authoring with independent review

## Establish the draft

Read the user's intent, selected design, and relevant provider or linked
evidence. Distinguish authored commitments, supported deductions, unresolved
human choices, and details implementation can choose. Preserve responsibility,
contract roles, Tag identities, and ownership when revising. Replacing a local
synonym with its owner's Tag keeps identity and removes a duplicate.

If the workspace has `.sigil/conventions/write.md`, read it now and follow it
as added guidance: where it conflicts with a language rule, the language rule
wins. Without the file, nothing changes.

Take the Tag inventory from [contract prose](contract-prose.md) before drafting.
Reuse and import existing Tags first; define a new Tag only in the Component
that owns its concept.

Draft or revise the requested scope. Keep Goal and Interface meaningful without
adding optional sections, exhaustive cases, helper decomposition, or internal
code structure as completion requirements. Follow [contract prose](contract-prose.md):
every Facet names at least one Tag in its own prose, and each promise uses the
exact Tag and plain relation it is about. Consolidate repetition while
retaining independent promises and meaningful constraints. Record consequential
unresolved questions without deciding policy on the user's behalf.

## Check and format the authored scope

When a compatible Sigil 0.9 CLI (`sigil version <workspace> --format json`) is
available:

1. Run `sigil check <workspace> --format json`.
2. Fix supported non-width errors in the authored scope (leave `SIGIL_LINE_TOO_LONG`
   for `fmt`).
3. Format only the explicit authored files (`sigil fmt <files...> --root <workspace> --format json`)
   and recheck the workspace. Never use bare `sigil fmt` as shorthand for a
   scoped edit.
4. Keep completed diagnostics visible, including unrelated workspace errors. Do
   not broaden writes or weaken promises to clear them.

If tooling is unavailable, continue writing and report mechanical validation
unavailable. Run the [contract prose](contract-prose.md) checklist over the
authored scope before computing.

## Compute the draft with `sigilc session`

After the mechanical pass, when `sigilc` is available, run a computed design
session outside the workspace for the review scope:

```sh
sigilc session start --mode design --run <NEW_DIR> --root <WORKSPACE> [--source <PATH> ...]
```

1. While `manifest.tasks` is non-empty, dispatch each task to a fresh stateless
   leaf interpreter child (`fast` / `medium` tier) given ONLY `task.prompt` and
   `task.output`. Never interpret prose into claims yourself.
2. Run `sigilc session step --run <NEW_DIR>` (passing `--failed TASK_ID=REASON`
   for any crashed child) until `phase` is `complete`.
3. If `readyToCommit` is `true`, run `sigilc session commit --run <NEW_DIR>` to
   write accepted readings back atomically. `sigilc` verifies all report,
   context, review-view, and evidence SHA-256 hashes deterministically.

Before delegating review, apply the Tag order in [contract prose](contract-prose.md)
to every undeclared or unreferenced name the review view (`.linked.review.md`)
lists for the authored scope, then recompute after the edit. If `sigilc` is
missing or fails, continue from sources and record computed coverage as
unavailable with the reason; do not auto-install a compiler.

## Delegate independent review

Keep review captures and records in temporary storage outside authored Sigil
and workspace source discovery. Invoke a fresh, separate read-only
`sigil-evaluate` sub-agent after each new draft or semantic revision. Supply:

- Scope, established intent, unresolved questions, and the workspace root.
- The exact draft revision, provider/linked context, and `.sigil/conventions/judge.md`
  (when present — never `write.md` or `check.json`).
- The verified review bundle from `sigilc session` (`reviewView`,
  `reviewEvidence`, `report`, `judgmentContext`, `workspaceDigest`, and computed
  state) when available.
- Read-only instructions (and actual host restrictions). Give the evaluator no
  inherited conversation, no acceptance notes, and no argument defending the
  draft.

Keep the returned report as evidence. An interrupted, missing, malformed, or
unverifiable report leaves independent coverage incomplete; retry once with a
fresh evaluator if recoverable, or return the draft as independently unreviewed
with a portable handoff. Never replace unavailable delegation with a same-agent
review.

## Check freshness, then act

Before acting on any finding or claiming current coverage, verify that no draft,
provider, linked context, `judge.md`, or workspace source changed since the
review ran. If anything changed, recompute and delegate a fresh assessment
before applying suggestions.

For a valid, fresh report, evaluate each suggestion against its cited evidence:

- **Determined correction:** Confirm the authorizing commitment settles the
  change and read the affected prose yourself first (through the bundle's byte
  range when the finding cites aliases). Apply supported corrections and
  commitment-preserving simplifications autonomously. Reject unsupported
  suggestions with a concrete reason.
- **Design choice:** Preserve the affected commitment and return the smallest
  consequential decision owned by the human. When two promises contradict and no
  intent chooses between them, keep both intact and ask the human (deleting both
  or replacing them with a Decisions note is never a resolution).
- **Evidence gap:** Retrieve accessible local/linked context, add it to the
  review inputs, and delegate again. Ask the user only when retrieval is
  unavailable.

Never remove or weaken a promise without naming an authorizing commitment, and
never drop a flagged word solely to silence an undeclared-name warning. After
any edit (including formatting), repeat check/format, `sigilc session`, and
fresh `sigil-evaluate` review before claiming current bytes were reviewed.

## Track progress and stop accurately

Track issues by **affected commitment and consequence**, not diagnostic wording.
Stop any cycle where an attempted correction leaves the same issue unchanged or
oscillates between states; explain why another pass cannot resolve it. Do not
leave unrelated supported corrections undone because one finding requires human
input.

Finish when a fresh assessment has no actionable material findings, or return
the exact human decision, missing evidence, delegation limit, or repeated issue.
Every exit reports:

- Current draft path and revision identity.
- Every promise removed, weakened, or added (with its authority).
- Resolved findings, rejected suggestions with reasons, and remaining findings.
- Actual independent review coverage (distinguishing reviewed vs unreviewed
  revisions) and any host limits.
- Mechanical check/format commands and outcomes, plus the last computed state,
  `workspaceDigest`, and coverage (kept separate from advisory findings).
- Portable handoff whenever delegation could not complete.
