---
name: sigil-egglog
description: Teach egglog/datalog as this repository pins it — data-only claims rows for interpreters, and authoring or review of `.egg` law programs. Use for the claims dialect and law language; Sigil design understanding, writing, and evaluation have separate skills.
---

# Egglog for Sigil claims and laws

Teach the egglog/datalog language this repository pins. Hosts inject this file first; the language lives in `references/`. No compiler, repository checkout, or network is required to read the bundled instruction.

For a design claims interpreter, read the [design dialect](references/dialect.md).
For a whole-file implementation interpreter, read only the
[code dialect](references/code-dialect.md); it uses prepared code guidance
without loading design-row instructions. Prepared `prompt.md` files from
`sigilc prepare`, `sigilc align prepare`, and `sigilc session` are already
self-contained and do not require loading this skill into leaf interpreters;
use this skill for dialect reference or when authoring/reviewing `.egg` laws.

For authoring or reviewing repo `.egg` laws, read the [language reference](references/language.md). Examples are in-bundle excerpts named to the law programs; do not follow checkout paths.

Do not emit rules, commands, schedules, or non-literal arguments in a claims artifact. Do not parse Turtle in egglog. Do not teach Sigil design language here.
