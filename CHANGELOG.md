# Changelog

## Unreleased

## 0.9.1

- `sigil init` now seeds `tools.sigilc.implementation` in `.sigil/config.json` from detected top-level source directories (falling back to `{}`) so `sigilc align` works out of the box (#125).
- `sigilc prepare` and `sigilc align prepare` now emit a compact, self-contained `prompt.md` with inline compiled guidance, deduplicated per-component Facets and human-readable `qualifiedLabel` claims, zero 64-character hex IDs, per-file relevance ordering, and `--file`, `--components`, and `--refusals` options. `sigilc align prepare` drops its duplicated multi-megabyte `request.json` while keeping `binding.json` intact for `align ingest` (#129).
- Added deterministic `sigilc session start|step|commit|status` orchestration for private-store seeding, unread queue discovery, bounded re-asks, SHA-256 identity verification, and atomic per-file write-back without launching any model (#126).
- Decoupled all seven foundation skills (`requiredSkills: []`, no cross-skill `../` links) so leaf interpreters read only `prompt.md` and write `.egg` rows without loading `sigil-understand` or `sigil-egglog` (#126).

## 0.9.0

### Rust tools replace the TypeScript ones

- The `sigil` command line, the language server and the core they share are now
  Rust: `sigil` 0.9.0, `sigil-lsp` 0.8.0 and `sigil-core` 0.1.0 (a new version
  line; the TypeScript core was 0.8.x). `sigil lsp` starts the language server. The Deno
  implementations, their tests and the scripts that recorded their output are
  removed; the recorded cases stay as the specification the Rust tests replay.
  Deno remains only as the runner of repository scripts.
- `sigil` behaves as before, with these differences: `parse` reports a source
  range for each part of the document instead of the TypeScript model's internal
  objects; `sigil check` reports only workspace diagnostics, none about
  implementation sources; and the commands `graph`, `context`, `retrieve` and
  `render` exit 2 as unknown commands without reading the workspace.
- The language server drops the ownership hover and scanner and the ownership
  file-watch registration, registers one watch instead of two, answers a request
  that a queued change has overtaken with content modified, exits with status 0
  after `shutdown`, 1 without it and 3 when standard input or output fails, and
  hides a byte-order mark in disk files from every position.
- The VS Code extension no longer bundles a language server. It runs
  `sigil lsp`, from the path in the new `sigil.executable` setting if set, else
  the `sigil` shipped in the extension, else `sigil` on the `PATH`; changing the
  setting restarts the server. Each `vscode-v*` release now attaches one package
  per platform (win32-x64, linux-x64, linux-arm64, darwin-x64, darwin-arm64),
  and each carries its own `sigil`. Install the one for your platform; see the
  [extension guide](integrations/editor/vscode/README.md).
- The `cli-v*` release builds the Rust `sigil` and `sigilc` for the same five
  targets. The Linux binaries need glibc 2.35 or newer (Ubuntu 22.04, Debian 12
  and later); the RHEL 9 family is not supported yet.
- The TypeScript packages `@qoherent/sigil-core`, `@qoherent/sigil` and
  `@qoherent/sigil-lsp` are no longer published. Install `sigil` from the
  release archives or the installer instead.

### Nested workspaces in the editor

- The language server serves each `.sigil` file from the nearest workspace above
  it, so a project nested inside the open folder, such as an example or a
  benchmark attempt's design, gets diagnostics, hover, Tag highlighting,
  go-to-definition and the preview in place. The enclosing workspace's config
  must exclude it. A nested workspace is read when its first file opens and
  released when its last file closes. A new `sigil/documentWorkspace` request
  names the workspace of a document or says why none serves it, and the server
  sends `sigil/workspacesChanged` after it has read a changed workspace config,
  so the status bar entry follows a config edit without waiting.
- The VS Code extension shows the workspace of the active `.sigil` file in a
  status bar entry, and warns when the file is part of no workspace.

### Glossary

- Remove `agentContext` from the glossary format. It only hid a term from the
  agent context that `sigil context` produced, and that command is gone. A term
  that still has the key is now rejected as an unknown key
  (`SIGIL_GLOSSARY_INVALID`); delete the property from `.sigil/glossary.json`.
  `sigil init` no longer writes it and `sigil glossary` no longer reports it.

### Docs and skills

- Docs and skills no longer name `sigil graph`, `sigil context`, `sigil retrieve`
  or `sigil render`, and no longer say a command verifies `@sigil implements`
  annotations. An annotation is a navigation hint that no command verifies.
- `sigil-align` 0.1.2 and `sigil-evaluate` 0.2.5 drop the `sigil retrieve`
  instruction and the clauses about implementation annotation diagnostics, so
  an agent navigates by annotations and code reading alone.
- `sigil-evaluate` 0.2.6 names core `0.1.x` as the family that goes with CLI
  `0.9.x`, matching the Rust core.

### Release alignment

- Skills, `sigil` and `sigilc` now reach users together, only through a
  `cli-v*` release. The CLI release job publishes the GitHub release, fast-forwards
  a `release` branch to the tagged commit, then marks the release latest. Every
  agent install guide follows `release` (Gemini CLI follows the latest release),
  so a skill change merged to `main` no longer reaches installed copies. Anyone
  who installed from `main` moves once; see
  [Moving from an earlier install](docs/install/README.md#moving-from-an-earlier-install).
  The Cursor team marketplace import still reads the default branch and says so.
- Add a build-from-source install path for use before the first release, and a
  [contributor guide](docs/contributing/README.md) for setting up, working on
  skills and cutting a release.
- `sigil-compute-design` 0.5.3 and `sigil-compute-align` 0.1.2 point the
  installer offer at the release they belong to and, once `sigilc` answers,
  compare it with `sigil --version`. On a mismatch they name both releases and
  offer the matching installer; a declined offer lets the run continue. The
  plugin manifest check now fails when that installer pin differs from the CLI
  version.

### Breaking native changes

- Native `sigilc` 0.3.0 owns design claims and implementation alignment. The
  separate `sigil-claims` executable and Turtle worlds, ontology, catalog, scope,
  compare, stale and side-specific commands are removed.
- Design commands are `prepare`, `ingest`, `check` and `extract-guidance`;
  implementation commands are `align prepare`, `align ingest` and `align check`.
  Code selection lives in `tools.sigilc.implementation` in workspace config.
- Rename `sigil-compute` to `sigil-compute-design`; add `sigil-compute-align`.
  Skill installation prunes retired managed entries while preserving unmanaged
  paths. Upgrades remove managed wrappers for the retired executable.
- Remove `sigil skill`, `sigil skill list` and `sigil skill install`; they now
  exit 2 as unknown commands. The Sigil skills install through each agent's own
  plugin system (Claude Code, Codex, OpenCode, Pi, Cursor, Gemini CLI and
  Antigravity) from `qoherent/sigil`, with no `sigil` binary needed; see
  [docs/install](docs/install/README.md). CLI release archives no longer bundle
  skills. If you ran `sigil skill install`, remove its copies first: each guide
  opens with the cleanup steps.
- Delete the legacy 0.7 `sigil` skill and the rejected `sigil-anchor-indexer`
  proposal, and move the seven active skills from `integrations/skills/` to
  `skills/`. Links to the old paths no longer resolve.
- `sigil-compute-design` 0.5.2 and `sigil-compute-align` 0.1.1 check that
  `sigilc` responds before any work, start no child without it, and show the
  official installer command, running it only if the user agrees.
- Design vocabulary generation 5 adds distinct day-count bounds. Existing
  readings are asked once more; identity domains otherwise remain stable.
- VS Code compile commands use design report 6 and alignment report 1 with
  located findings and Incomplete states.


- `sigilc check` also writes a compact review view
  (`<scope>.linked.review.md`) and its evidence file
  (`<scope>.linked.review.json`) beside the linked report and judgment context,
  and names both in its result as `reviewView` and `reviewEvidence`. The view
  names every unit, claim and finding by a short alias and carries no prose; the
  evidence maps each alias to its identity and the exact source bytes the check
  read. Report 6, context 1 and exit codes are unchanged.
- `sigil-compute-design` 0.5.0 adds review preparation. `sigil-evaluate` 0.2.0
  and `sigil-write` 0.2.0 now require it: they compute the design first, judge
  from the compact review view, read prose through its verified byte ranges, and
  report computed coverage separately from advisory findings. A review that used
  computed claims returns a `computed_evidence` extension of
  `sigil-design-review/v1`; without `sigilc` both continue source-only and say so.
- Claims artifact file names percent-encode `/`, `\`, `:` and `%` in a source
  path instead of replacing them with `_`, so `a/b.sigil` and `a_b.sigil` no
  longer write to the same file. Names without those characters are unchanged.
- Each inferred conclusion in the review evidence names its `premises`: the
  claims and conclusions its law combined, also shown in the view after
  `from`. Conclusions witnessed by a component or graph, such as dependency
  reachability, delegated capabilities and flow ends, previously had no
  pointer to their support.
- `sigil-evaluate` 0.2.4 and `sigil-write` 0.2.4 require each captured
  dependency to match the digest the evidence file's `inputs` records, so a
  source edited between the check and capture cannot pass as current.
  `sigil-compute-design` 0.5.1 documents conclusion premises.
- `sigil-evaluate` 0.2.3 judges each step that reaches no end on its own, as a
  result nothing uses, and sets aside a name only as an existing Tag or as
  context wording. It never counts a Decisions note as keeping an undecided
  policy. `sigil-write` 0.2.3 never clears a name warning by deleting the word,
  and never replaces a conflict with a Decisions note.
- `sigil-evaluate` 0.2.2 lists every computed finding it does not report under
  `set_aside` in `computed_evidence`, with the reason, so a dropped warning can
  be checked.
- `sigil-evaluate` 0.2.1 and `sigil-write` 0.2.2 judge undeclared names by the
  Tag rule alone: a name that is a promise's subject or object gets a Tag even
  when it reads as ordinary wording. The writer applies this to the computed
  view before capture, without waiting for an evaluator finding.
- `sigil-write` 0.2.1 removes or weakens a promise only with an intent that
  authorizes it, keeps two contradicting promises for the human to decide, adds
  no unsupported promise, and lists every promise it removed, weakened or added.

- Rename `sigil-compute` to `sigil-compute-design` (0.4.0). Its reading,
  re-ask and store write-back behavior stays the same; it now invokes the
  merged `sigilc` binary. The installed catalog and live callers use the new name.

- The `sigil-compute-design` skill (0.4.0) writes back what a one-source run read,
  under the same rules as the full-design action: only new or changed readings
  are copied, never one the workspace changed during the run, and a failed run
  writes nothing. The next run of either action asks only about what changed.
- `sigil-claims` refuses a unit whose `requires`, `provides`, `owns`,
  `dependsOn` or `excludes` row has a Tag as its subject, and asks for it
  again. A step-level ban now binds only its subject's flows and those of the
  components the subject depends on, so one ban no longer flags every step
  that touches its object. The vocabulary generation is 4, so stored readings
  are asked for again once.
- `sigilc` and `sigil-claims` read `.sigil` sources directly through `--root`
  (default `.`) and an optional `--store`, and keep one content-addressed tree
  per source with an interface hash per component. A reformat or an edit that
  leaves a component's interface alone re-requests nothing downstream.
  `sigil export design`, the `--frontend` option and `frontend.json` are
  removed; callers pass the workspace directory instead. Run `sigilc clean`
  once after upgrading: stored projections, bindings and interpretations are
  read as incompatible once. Dependents now see only the interfaces they
  import when read, so a single source's findings can shift:
  `exclusive-foreign-write` fires only when the owner states exclusivity in its
  interface. `sigil-claims check` applies every law across components,
  including `step-excluded-action`, `step-negated-action` and `unguarded-flow`,
  over the stored readings.
- `sigil-claims` interpretation is more forgiving of a model's mistakes. Each
  Facet in a request carries a short handle (`#3`) and the list of names it may
  use; a row names a Facet by handle or by id. A flow's steps are numbered within
  their own Facet (`step:2`, or `step:#7.1` across Facets), and a flow ends with
  an `end` row instead of an edge to the graph. An `undeclared` row says the
  prose relies on something no Tag declares and is reported as a warning (the
  new `gap` class) that never fails the design. Ingest refuses a whole artifact
  only when it holds something that is not data. A data mistake refuses only its
  unit, one Facet or one Logic section; every refusal is listed at once, the
  other units are stored, and the refused unit stays unread, so `prepare` asks
  for it again and the result is `incomplete` until it is read. A name outside a
  Facet's list now refuses the unit instead of being kept and flagged
  `ungrounded`, and that finding is gone. Request format 6, accepted profile 3,
  stored readings 6 and reports 5: run `prepare` again after upgrading.
- `sigil-claims check [--source PATH]` links every valid stored reading of the
  workspace into one program, runs every claims law and writes
  `workspace.linked.json` (or `<source>.linked.json`) with a matching
  `.linked.context.json` under the store's `claims` directory. A check that
  cannot read every unit reports the new `incomplete` state, listing `unread`
  units and `unresolvedImports`, and exits 1, as does `disjoint`. The report
  moves to version 4. Ingest is unchanged and local.
- `sigil-claims` decomposes flow-shaped Logic prose into a checked graph. A
  component's Logic section is presented whole, a step and its section's flow
  are entities the tool mints, and what a step reads, writes, calls and leads to
  are ordinary claims about them. Every graph is checked for a step whose edges
  reach none of its declared ends, and that finding is a warning rather than a
  gate failure: it rests on a model's reading of prose, and a misreading must
  not fail a build. A defective row suppresses its whole graph's check rather
  than being dropped alone, and the suppression is reported, because dropping
  one edge would manufacture dead ends on well-formed steps upstream. The
  accepted profile moves to 2 and the report to 2.

- `sigil-claims` now owns the vocabulary it accepts instead of reading the
  compiler's ontology at runtime. Its runtime identity no longer folds in that
  ontology, so an edit to the compiler's predicate list no longer invalidates
  every prepared interpretation directory. The accepted set is fixed in
  `SigilClaimsVocabulary` and may diverge from the compiler's deliberately. This
  moves the guidance fingerprint once: re-run `sigil-claims prepare` on any
  directory prepared before this release.

- Add `sigil-claims`, a second native binary that computes design findings from
  an external model's reading of Facet prose. It prepares an interpretation
  request from the existing Design export, accepts returned Datalog claims as
  data only, saturates them against section-aware laws, and reports
  contradictions, ownership conflicts and unmet promises with the claims and the
  law behind each. Claims from a `decisions` Facet derive nothing, so rationale
  no longer reads as a commitment. Alongside the report it emits a judgment
  context covering every unit for a later judgment pass. The compiler's
  commands, stored projections and world cache are unchanged.

- Support language 0.8 across core, CLI, LSP, and VS Code, including exact
  component-owned Tags, explicit provider imports, and preserved Facet ownership.
  Activate the root workspace on 0.8; migrate older source using the
  [migration guide](spec/migrating-to-0.8.md).
- Preserve original UTF-8 source ranges through navigation, hover, formatting,
  and native diagnostic projection, including Unicode, BOM, and CRLF input.
  Reject stale editor results and recover from failed workspace reloads.
- Use schema 2 for structural Design export and native reports. Retain the legacy
  0.7 skill outside active discovery and reject incompatible stored evidence.
  Package the CLI and VS Code extension with their Unicode data license.
- Add separately callable Sigil 0.8 understanding, advisory design evaluation, and
  compact writing skills. The writer delegates fresh review, applies corrections
  supported by established intent, and preserves unresolved human decisions.
- Bundle reproducible language authority for offline use and validate the complete
  sibling catalog through installation and relocated releases. Keep legacy `sigil`
  explicitly scoped to 0.7 native workflows.
- Separate offline `test:skill` checks from `test:skill:native`, and document
  observed agent behavior independently from package correctness.

### Other changes

- Split 0.8 documentation into an example-led [language guide](spec/sigil-language.md),
  a [normative reference](spec/sigil-reference.md), and [EBNF grammar](spec/sigil.ebnf).
  Add progressive authoring, uncertainty, revision, and domain examples; define
  diagnostic stages, recovery, and conformance expectations. Compiler support
  remains pending.
- Define exact single-line Tag names without whitespace or Unicode normalization.
  Hyphens and dots join word segments for references. Inline definitions require
  whitespace, line boundaries, commas, or periods outside their asterisks;
  inline backticks have no special protection. Require full-line block layout,
  allow multiline import lists with an optional trailing comma, and attach one
  fenced payload per introduction. Its closing fence ends the Embedded Facet.
  These author-selected rules supersede the earlier 0.8 draft's normalized,
  wrappable names and underspecified outer asterisk boundaries.

- Reject duplicate inline Tag definitions within a component and duplicate Tag
  imports within a source in the 0.8.0 specification. Repeated grouping headings
  and bare prose references remain valid reuse. Compiler support remains pending.

- Clarify 0.8.0 validity: reject repeated contract sections, require nonempty
  Goal and Interface, keep Tag names case-sensitive, and reject unused imports.
  Sigil has no comment syntax. Require notation with significant line breaks
  or indentation to use an attached fenced payload, and correct specification
  examples to preserve ASCII layout and respect the prose-width limit.
  These are specification changes; compiler support remains pending.

- Require inline Tag delimiters to touch the name (`*tag*`), replacing optional
  padding in the earlier 0.8.0 draft. Resolve overlapping prose references by
  longest complete name. Preserve Tag declarations and references in Embedded
  Facet introductions, including imported references that count as use. Exclude
  fenced payloads, complete Inline Links (including labels), and linked content
  from Tag scanning. Attaching a payload preserves Tag recognition in unchanged
  introducing prose. These are specification changes; compiler support remains
  pending.

- Remove `expand` and language-level public/private distinctions from the
  0.8.0 specification. Place all seven contracts directly in components and
  allow imports of Tags introduced in any contract. Interpret imported Tags
  against the provider's complete component design while preserving ownership
  and selected-name scope. Runtime access remains an implementation design
  decision. This supersedes the earlier draft's Interface-only exports and
  import-free expand binding; implementation remains pending.

- Allow Tag import cycles in the 0.8.0 language specification, with collective
  resolution, terminating import traversal, and preserved ownership and
  visibility. Circular references alone do not satisfy requirements. Compiler
  support remains pending.

- Remove the behavior-algebra reference and proposed comparison machinery from
  the language specification. Mark the behavior algebra as an unaccepted idea
  and distinguish its recommendations from accepted language requirements.
- Specify Markdown-style Inline Links as general Facet content references for
  Markdown documents, API designs, schemas, images, and Figma. Define relative
  paths from the `.sigil` source, optional titles, preserved fragments, and
  linked-material interpretation without Tag imports or new Facet boundaries.
  Include link parsing, source ranges, and formatting in the 0.8 tooling
  migration; existing tooling is not claimed to implement this content model.
- Define the Sigil Language 0.8.0 specification with inline `*tag*`
  introductions, optional whitespace inside the asterisks, and bare reuse.
  Concept Tags keep the existing grouping-block syntax without asterisks.
- Replace whole-component and directory namespace imports in the language with
  `@file.sigil from Component import { tag1, tag two }`, selecting public Tags
  introduced in Interface. Unmarked Interface prose no longer implicitly
  declares exported identifiers.
- Define cross-file expand binding by unique component name in the configured
  workspace, without a component import, and accept Tag-use references in all
  seven contracts.
- Consolidate the former root `language.md` into
  [the language reference](spec/sigil-reference.md), preserving its governing
  semantics except where the 0.8.0 Tag revision explicitly changes them.
- Make the specification a standalone description of 0.8.0. Move historical
  comparisons, tooling status, repository migration work, and the rejected
  anchor proposal into the [migration guide](spec/migrating-to-0.8.md).
  Parser, resolver, formatter, editor, and compiler support for 0.8.0 remains
  pending; these entries record language and documentation changes.

- Extract the Codex CLI adapter into `@qoherent/sigil-compiler-adapter-codex`,
  registered from the CLI like its sibling adapter packages. The compiler is now
  provider-neutral: it constructs no provider implementation, and an evaluator
  provider is an opaque identifier owned by its adapter package rather than one
  of four hardcoded names. A provider naming no registered adapter is reported
  when registration resolves rather than when configuration parses.
- Export the findings schema and shared adapter execution helpers from the
  compiler as the one contract every adapter satisfies, replacing byte-identical
  copies in provider packages.

- Stop rejecting a compilation because its evaluator request carries a complete
  retrieval result. The declared initial-request limit is enforced where the
  request reaches its adapter, so exceeding it leaves that evaluator incomplete
  instead of failing the run, matching a retrieval policy that declares no
  budget in version 1.
- Remove `evaluateCompilation` and `CompilationEvaluationRunner`, a
  session-facing pass-through left with no consumer after the session boundary
  was removed, and record one-shot compilation as the evaluation pipeline's
  implementation owner.

- Make compilation-boundary selection a compiler behavior. `--component`,
  `--file`, `--position`, and the new `--directory` are affected-scope seeds
  rather than final targets: the compiler resolves the nearest module index
  whose closure covers the affected scope, otherwise the nearest covering
  component, otherwise the workspace. `--exact-target` preserves a deliberately
  narrow selection.
- Reject an unresolvable or invalid selector with a stable invocation
  diagnostic instead of silently compiling the whole workspace.
- Advance `CompilationReport` to `reportVersion` 3, adding `requestedScope`
  and `selection` beside the existing `target`, so an exported report explains
  which boundary was compiled, why, what it covered, and any uncovered evidence
  without re-running graph analysis. `target` keeps its name and meaning as the
  boundary that ran, so a consumer reading it needs no field migration.
- Remove the duplicated target-selection policy from the coding-agent skill;
  hosts now name the scope that changed and read the resolved boundary from the
  report.

- Add an optional evidence budget to purpose retrieval and
  `sigil retrieve --max-evidence-bytes`. A retrieval closure is bounded by
  relationship rules rather than size, so a broad boundary returned everything
  one hop away regardless of how much a consumer could use.
- Keep the closest evidence within the budget, always retain the selected
  contract, and report what was withheld as a summary of counts and bytes by
  evidence kind rather than one record per withheld unit.
- Report inclusion reasons only for evidence the result still contains, so a
  reason cannot outlive the evidence it explains.

- Make the coding-agent skill decide a project's module structure before
  drafting contracts, deriving bounded areas from deployment units, technology
  boundaries, independent reasons to change, shared ownership, and
  reviewability. A small project stays one boundary, and an outgrown boundary
  is proposed for splitting rather than accumulating every declaration at the
  workspace root.
- Extend implementation-ownership discovery to frontend surfaces. Markup
  (`.html`, `.htm`), stylesheet (`.css`, `.scss`, `.sass`, `.less`), and
  single-file component (`.vue`, `.svelte`, `.astro`) sources may now carry
  `@sigil` ownership annotations, so a presentation boundary participates in
  ownership projections, coverage maps, and watcher registration on the same
  terms as backend code.
- Scan a single-file component per region rather than per file: an embedded
  script region uses its code comment syntax and resolves an adjacent
  entrypoint, an embedded style region uses stylesheet comments, and remaining
  template markup uses HTML comments. A script region with no following
  definition, such as `<script setup>`, binds its annotation to the file
  instead of reporting a detached annotation, and the comment-form rule applies
  only to regions offering both a line and a multiline form.
- Scan a markup source with the same per-region split as a single-file
  component, so an ownership annotation inside an embedded `<script>` or
  `<style>` block resolves instead of being silently dropped with no
  diagnostic.
- Accept the Go-template families `.tmpl` and `.gohtml` as implementation
  sources, and recognize the `{{/* ... */}}` comment form alongside the HTML
  one. A template comment is stripped server-side, so it carries an annotation
  without emitting it to the rendered page.
- Add `references/frontend-surface-review.md` to the coding-agent skill,
  covering surface inventory, client-state ownership classification,
  presentation annotation placement, and frontend drift evidence, with a
  matching eval fixture and rubric.
- Add `PRESENTATION_BOUNDARY` and `UI_STATE_OWNERSHIP` rules to the compiler's
  architecture-design evaluation skill for presentation responsibility mixing
  and unowned client state.
- Rename the sole reserved directory-import index from `#module.sigil` to
  `_module.sigil` for portable filenames and shell-safe unquoted paths; treat
  the legacy filename as an ordinary explicitly importable Sigil source and
  retain the Sigil Language contract at 0.7.0.
- Advance the Sigil Language and configuration contract to 0.7.0 with
  matching-expand-only imported concept identity reuse, non-binding duplicate
  component names, deterministic import normalization and cycle diagnostics,
  normative recovery ranges, and UTF-16 source locations.
- Make blank-line-delimited prose paragraphs the semantic unit so physical
  wrapping does not change semantic identity.
- Reject each resolved imported name without a qualifying use; documentary
  mentions in `goal`, `decisions`, comments, annotations, and literal blocks do
  not count.
- Add directly attached, optionally typed backtick literal blocks whose bodies
  remain outside structural, reference, glossary, and width interpretation.
- Add the deterministic core formatter and `sigil fmt [path] [--check]` with a
  79-character prose content width that excludes leading indentation.
- Add shared implementation-ownership discovery, CLI integration, cached
  component and concept ownership links in LSP hover, watched-file cache
  invalidation in VS Code, and the corresponding Sigil implementation workflow;
  advance core, CLI, LSP, VS Code, and the Sigil skill to 0.7.0.
- Add contextual CLI help for every recognized command path and include the
  relevant help with usage errors; advance the CLI artifact to 0.6.1.
- Add the optional free-form `decisions` expand section for durable decision
  rationale while keeping binding outcomes in `constraints`.
- Define the Sigil skill convention for named material decisions with
  `Decision`, `Scope`, applicable assumptions, trade-offs, addressed issues,
  discarded alternatives, consequences, and revisit conditions.
- Preserve contextual imported-concept identity without exposing private
  decision rationale or making decisions transitively binding.
- Advance the Sigil Language and configuration contract to 0.5.0 and core,
  CLI, LSP, and VS Code extension to 0.6.0.
- Advance the Sigil skill to 0.6.2 with decision-rationale coverage,
  correction conversations, and semantic-readiness gates.

## 0.7.1 - 2026-08-04

- Advance the core, compiler, CLI, LSP, VS Code extension, and coding-agent
  skill artifacts to 0.7.1 over the Sigil Language and configuration contract
  0.7.0.
- Add implementation-ownership discovery with exact component and concept
  targets, source ranges, cross-language entrypoint resolution, resilient
  diagnostics, CLI projections, LSP hover/navigation, and watched-file
  invalidation.
- Add the compiler workflow with design and implementation focus, semantic
  readiness and architecture evaluations, structured reports, lifecycle
  statuses, persisted sessions and history, and proposal workspaces with
  ReviewGate-aware materialization.
- Add Markdown and JSON context assembly for direct dependencies, importing
  files, implementation ownership, bounded sources, and stable diagnostics.
- Add `sigil retrieve` for deterministic purpose-specific graph selection and
  aggregated compilation context, including stable evidence identifiers,
  fingerprints, dependency boundaries, and strongly connected component groups.
- Add compiler-facing retrieval envelopes so evaluators consume one selected
  context instead of independently traversing the workspace graph.
- Extend graph and resolver diagnostics for cross-file expands, component
  imports, duplicate identities, unreadable implementation sources, and
  platform-independent path handling.
- Complete the Sigil 0.6 semantic-unit and formatter tooling integration,
  including reviewed glossary projections, concept identity reuse, Markdown
  rendering, and deterministic formatting checks.
- Add VS Code compilation commands and the validated JSONL bridge over the
  external compatible Sigil CLI.

## 0.5.1 - 2026-07-23

- Link concept headings and their owning component names in LSP hover Markdown
  to the corresponding Sigil declarations.
- Preserve component-owner navigation for concept occurrences collected from
  expansion files.
- Advance the LSP and VS Code extension to 0.5.1 while retaining core, CLI, and
  the Sigil skill at compatible 0.5.0 versions.

## 0.5.0 - 2026-07-23

- Add the reviewed `.sigil/glossary.json` authority with workspace terms,
  path-glob-bounded contexts, aliases, strict validation, and stable
  diagnostics.
- Add deterministic glossary occurrence matching, CLI inspection, LSP
  highlighting, hover, and definition navigation.
- Include source-scoped reviewed terminology in `sigil context` for coding-agent
  handoffs without injecting unrelated glossary entries.
- Require glossary inspection and candidate extraction after every approved
  Sigil write or semantic edit, with explicit approval before glossary authority
  changes.
- Advance core, CLI, LSP, VS Code extension, and the Sigil skill to 0.5.0 while
  retaining the compatible Sigil Language and config contract at 0.4.0.

## 0.4.0 - 2026-07-22

- Add flat `ConceptIdentifier { ... }` blocks for single reusable concepts or
  related groups of semantic lines.
- Warn on contiguous ungrouped interface regions while keeping warnings
  non-fatal in the CLI and visible through LSP diagnostics.
- Resolve one case-insensitively unique namespace across a component and all
  matching expands, with collective repeated blocks and public/private concept
  visibility.
- Make imported public concepts available as bare identifiers, preserve their
  origin through contextual reuse and downstream interface re-exposure, and
  reject ambiguity without dotted notation, aliases, or shadowing.
- Add concept symbols, definition, hover, references, semantic highlighting, CLI
  context projections, and grouped Markdown rendering.
- Extend the Sigil skill with proposal-only concept-identifier subagent work,
  primary-agent validation, and an explicit anchoring exclusion.
- Record the namespace, import-reuse, and collective-block decisions in ADR-015,
  ADR-016, and ADR-017.
- Advance the language, core, CLI, LSP, VS Code extension, and skill to 0.4.0.

## 0.3.0 - 2026-07-22

- Require every `#module.sigil` to declare at least one local component and add
  `SIGIL_MODULE_WITHOUT_COMPONENT` for imports-only indexes.
- Clarify that `goal` and `interface` are both public to dependents.
- Limit interfaces to operations, data, events, results, errors, and observable
  promises; express dependencies through imports and private architecture rules
  through constraints.
- Adopt blank lines between distinct prose-level Sigil ideas while preserving
  compact free-form constructs.
- Add the Sigil 0.3 migration guide and ADR-014; supersede the affected ADR-013
  module-index decision.
- Advance the language, core, CLI, LSP, VS Code extension, and skill to 0.3.0.

## 0.2.0 - 2026-07-21

- Replace the special project-root module contract with `#module.sigil` as an
  explicit directory index allowed in any included directory.
- Keep every component public through explicit `.sigil` imports and resolve
  directory imports from an index's local declarations and direct imports.
- Preserve original declaration paths through module indexes for graphs and LSP
  definition navigation.
- Remove the project-root-only module and directory-import diagnostics.
- Keep ordinary Brownfield summary components at the workspace root and every
  declared member as a workflow convention rather than a language form.
- Add the Sigil 0.2 migration guide and ADR-013; supersede ADR-012.
- Advance the language, core, CLI, LSP, VS Code extension, and skill to 0.2.0.

- Add standalone CLI archives for macOS ARM64/x86_64, Linux ARM64/x86_64, and
  Windows x86_64, with versioned GitHub Release automation.
- Add checksum-verifying shell and PowerShell installers that require no Deno or
  Node.js runtime on destination machines.
- Replace `sigil install` with `sigil skill list` and `sigil skill install`,
  using global multi-agent installation by default and `--project` for local
  installation.
- Support Codex, Claude Code, OpenCode, and Pi skill locations, including
  managed upgrades, conflict preflight, and a Windows copy fallback.
- Publish the packaged VS Code VSIX through versioned GitHub Releases while
  Marketplace distribution remains deferred.
- Extend the standalone Codex Sigil skill 0.2.0 with implementation component
  discovery and an implementation coverage gate before coding.
- Treat dependent-facing programming abstractions, internal APIs, state
  machines, screens, views, and reusable UI surfaces as possible components.
- Distinguish component contracts, implementation-specific expands, and
  intentionally omitted trivial mechanics through a reviewable coverage map.
- Implement the pre-production Sigil VS Code extension 0.2.0 as the first
  concrete human authoring and review surface.
- Define its initial scope as TextMate highlighting, bundled LSP integration,
  editor-native language features, and hover-backed component previews.
- Implement the pre-production `@qoherent/sigil-lsp` 0.2.0 package.
- Define the initial LSP 3.18 package contract for stdio lifecycle, full
  document synchronization, diagnostics, document symbols, definition
  navigation, hover, and resolver-backed semantic highlighting.
- Require user collaboration to define and approve clear Sigil coverage before
  adding or modifying affected implementation.
- Define `#module.sigil` as an explicit directory index while retaining
  descriptive filenames for component contracts and implementation rationale.
- Clarify that logic owns behavior and execution flow while constraints own
  rules, policies, invariants, architecture decisions, and technology choices.
- Rename internal `#module.sigil` contracts and update their imports.
- Define `workspace.members` as the authority for additional Brownfield summary
  boundaries; package manifests may inform proposals but not runtime discovery.
- Require brownfield application discovery and user confirmation of the
  application goal and interface before proposing a meaningful root module.
- Reject empty and import-only root modules in the brownfield workflow fixture.
- Classify confirmed application-wide evidence into minimal root `state`,
  `logic`, `constraints`, and `cases` sections while excluding incidental and
  module-specific details.
- Rename the Codex skill contract to its member-root `#module.sigil` and define
  dedicated Greenfield and Brownfield expands under one general skill contract.
- Make Greenfield clarification conversational and iterative, including design
  choices, tradeoffs, recommendations, and user-directed alternatives.
- Run `sigil init` before Brownfield discovery, establish and review configured
  boundary summaries through evidence plus conversation, and only then focus on
  the requested task.

## 0.1.0 - 2026-07-13

- Publish the pre-production Sigil Language 0.1.0.
- Add mandatory strict `.sigil/config.json` schema 0.1.0 and config-based
  discovery.
- Allow independent nested workspaces only when their subtrees are excluded by
  configured parents.
- Configure Promise and Slotted as independent example projects.
- Release `@qoherent/sigil-core` and `@qoherent/sigil` 0.1.0.
- Add CLI `init` and `version` commands and complete workspace metadata output.
- Version the standalone Codex skill with compatibility checks and fixture
  evaluation.
- Add migration, API, compatibility, release, and configuration documentation.
