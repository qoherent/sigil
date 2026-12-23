# Setting up a project

Install the paired language and native executables using the [root guide](../README.md),
then inspect `sigil --version` and `sigilc --version` separately. For the first
contract and native commands, see [quickstart](quickstart.md).

## Workspace configuration

Run `sigil init . --name my-project` at the intended root. It creates missing
`.sigil/config.json` and `.sigil/glossary.json` without overwriting existing files.
Configuration declares the language version, workspace, authored source
patterns, and starter `tools.sigilc.implementation` settings. That language
version is distinct from both executable versions.
No model provider configuration is required.

`sigil init` populates `tools.sigilc.implementation` using any repeated
`--impl-dir <dir>` flags when given. Otherwise it checks for existing top-level
source directories (`src`, `packages`, `lib`, `app`, `crates`, `cmd`,
`internal`, `pkg`) and records any non-symlink directories it finds in `dirs`,
falling back to `{}` when none are present.

Review `files.exclude` and `tools.sigilc.implementation`, especially in large
repositories. For example, in a repository with a `src/` directory:

```json
{
  "sigilVersion": "0.9.0",
  "workspace": { "name": "my-project", "members": [] },
  "files": {
    "include": ["**/*.sigil"],
    "exclude": [".git/**", ".deno/**", "node_modules/**", "build/**", "coverage/**"]
  },
  "tools": {
    "sigilc": {
      "implementation": {
        "dirs": ["src"]
      }
    }
  }
}
```

Declared members and configuration determine language workspace membership.
Do not infer members from every directory or package manifest. Preserve existing
configuration and unrelated changes when adopting Sigil into an existing project.
Use `sigil check . --format json` to inspect config and language diagnostics.

## Skill and ownership

The Sigil skills install through your coding agent's own plugin system; see the
[install guides](install/README.md). The skills help author contracts and instructs the model to call `sigilc`
directly. It does not supply verdicts or launch reconstruction workers.

Keep contracts beside cohesive owners.
Use existing public identities and matching expands. Optional source comments
can connect stable entrypoints to governing section occurrences:

```ts
// @sigil implements notifier.sigil::Notifier::Send interface
```

The `Send` concept must actually occur in the selected section. These comments
are a navigation hint only: no command verifies them, and they do not prove
semantic correspondence.

## Implementation selection and stored readings

`sigil init` seeds `tools.sigilc.implementation` so `sigilc align prepare` and
`sigilc align check` can run right away. Pass `--impl-dir <dir>` to choose
explicit implementation directories at initialization, or refine the committed
code and design roots in `.sigil/config.json`:

```json
{ "tools": { "sigilc": { "implementation": {
  "dirs": ["src"],
  "exclude": ["**/generated/**"],
  "vendorDirs": ["vendor"],
  "design": ["notifier.sigil"]
} } } }
```

The implementation block also accepts `paths`, `include` and `allowEmpty`.
`.sigil/local.json` can override it: objects merge, arrays replace. Optional
`design` roots expand through required imports and owners; omission selects
the whole design. `sigilc align prepare --root . --out DIR` reports the resolved
selection, exclusions and out-of-scope components. A full-design check always
gates alignment. Intentional empty selections require `allowEmpty`.

Use [sigil-compute-align](../skills/sigil-compute-align/SKILL.md)
for the design-first reading loop and
[the native guide](../packages/sigilc/README.md) for exact commands and exits.
Stored claims live in `.sigil/claims/`. `sigilc clean --root .` removes generated
trees and old worlds while keeping readings, authored files and config.
