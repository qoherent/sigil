---
name: sigil-write
description: Create or revise compact Sigil 0.9 designs from intent and evidence, with independent delegated design review and autonomous intent-preserving corrections. Use for authoring; understanding and read-only evaluation have separate skills.
---

# Write Sigil 0.9

Write the smallest clear contract that preserves the user's consequential intent.
Follow Sigil 0.9.0 syntax and Tag semantics (consult `sigil-understand` when
deep grammar or normative rule lookup is needed; a functioning compiler is not
required to draft).

Write prose the claims check can read, as described in
[contract prose](references/contract-prose.md). Every Facet must reference or
define at least one Tag in its own prose; a group heading does not count.
Choose at least one Tag from a meaningful subject or object in each Facet;
do not reuse the group label automatically. List existing Tags and named
interactions before drafting: reuse a local Tag first, then import it from its
owning Component, and define a new Tag only when no existing Tag names the
concept. In files you edit, replace a local synonym of another Component's Tag
with an import from its owner.

A workspace may add its own write instructions in `.sigil/conventions/write.md`.
Read them before authoring or revising, and follow them in addition to language
rules; a language rule wins any conflict. Use only the conventions of the
workspace owning the design.

Read [the writing loop](references/writing-loop.md) before drafting. After a
new draft or semantic revision:

1. Run `sigil check <workspace> --format json`, fix supported non-width errors
   in authored scope, format explicit authored files with `sigil fmt`, and
   recheck (when compatible tooling is available; otherwise continue and report
   mechanical validation unavailable).
2. Run `sigilc session --mode design` for the review scope (dispatching any
   unread `task.prompt` files to stateless leaf interpreters, advancing with
   `sigilc session step`, and committing accepted readings with
   `sigilc session commit`) to produce the verified review bundle
   (`.linked.review.md` and `.linked.review.json`). When `sigilc` is
   unavailable, continue and report computed coverage unavailable.
3. Delegate independent read-only review to a fresh `sigil-evaluate` sub-agent
   with the exact draft, context, `.sigil/conventions/judge.md` (if present),
   and verified review bundle.

Apply supported corrections and commitment-preserving simplifications without
another approval request. Retrieve accessible missing evidence yourself. Preserve
consequential undecided policy for the human and stop repeated or oscillating
findings with the issue visible. Never delete a meaningful promise, or a word
the check flags, to silence review or a computed finding. Remove or weaken a
promise only with an intent that authorizes it, keep promises that contradict
each other and ask the human, and add no promise that no intent or source
states.

This skill is standalone and requires no sibling skill folders. Return the
current draft, the Tags it reused, imported, and newly defined, resolved and
remaining findings, the last computed state and coverage, and actual fresh
review coverage. If delegation is unavailable or incomplete, return an
independently unreviewed draft and portable handoff; a same-agent pass cannot
replace it.
