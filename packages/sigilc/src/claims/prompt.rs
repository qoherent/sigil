//! Render a compact, self-contained interpreter prompt for one design source.
//!
//! Everything a stateless leaf interpreter needs travels in `prompt.md`:
//! concise compiled instructions, exact row shapes, allowed vocabulary, the
//! requested Facets (by `#handle` and allowed `names`), Logic handle groupings,
//! deduplicated read-only context, and any prior refusals on re-ask rounds.
//! Tool-only hashes, `entities`, and `binding` stay in `binding.json`.
use super::{prepare::Request, vocabulary};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

/// One refusal from a prior round, forwarded verbatim into the next prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PriorRefusal {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub handles: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub section: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub row: String,
    pub reason: String,
}

/// Parse prior refusals from either a flat `PriorRefusal` array or `sigilc ingest`'s
/// `refusals` entries (`{ unit?: { section, handles }, row, reason }`).
pub fn parse_prior_refusals(bytes: &[u8]) -> Result<Vec<PriorRefusal>, String> {
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|e| format!("invalid refusals JSON: {e}"))?;
    let items = if let Some(arr) = value.as_array() {
        arr.as_slice()
    } else if let Some(arr) = value.get("refusals").and_then(|v| v.as_array()) {
        arr.as_slice()
    } else {
        return Err("refusals file must be a JSON array or an object with a refusals array".into());
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let reason = item
            .get("reason")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "each refusal must carry a string reason".to_string())?
            .to_owned();
        let row = item
            .get("row")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned();
        let unit = item.get("unit").and_then(|v| v.as_object());
        let section = unit
            .and_then(|u| u.get("section"))
            .or_else(|| item.get("section"))
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned();
        let handles = unit
            .and_then(|u| u.get("handles"))
            .or_else(|| item.get("handles"))
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        out.push(PriorRefusal {
            handles,
            section,
            row,
            reason,
        });
    }
    Ok(out)
}

/// Render the self-contained LLM prompt for a prepared design request.
// @sigil implements packages/sigilc/claims.sigil::SigilComputedClaims::InterpretationRequest interface
pub fn render(request: &Request, prior_refusals: &[PriorRefusal]) -> String {
    let mut out = String::with_capacity(8192);

    write_instructions(&mut out);

    // Header comments with source, components, imports, and Logic flow handles.
    out.push_str("\n## Target design\n\n");
    let _ = writeln!(out, "; source: {}", request.binding.source);

    let components: BTreeSet<&str> = request
        .own_rows()
        .map(|r| r.component_label.as_str())
        .collect();
    if !components.is_empty() {
        let list: Vec<&str> = components.into_iter().collect();
        let _ = writeln!(out, "; components: {}", list.join(", "));
    }

    let imported: Vec<String> = request
        .imports
        .iter()
        .flat_map(|src| src.from.iter())
        .map(|imp| {
            if imp.names.is_empty() {
                imp.component_label.clone()
            } else {
                format!("{} ({})", imp.component_label, imp.names.join(", "))
            }
        })
        .collect();
    if !imported.is_empty() {
        let _ = writeln!(out, "; imported components: {}", imported.join("; "));
    }

    for flow in &request.flows {
        let _ = writeln!(
            out,
            "; logic flow {}: {}",
            flow.component_label,
            flow.handles.join(", ")
        );
    }

    if !prior_refusals.is_empty() {
        out.push_str("\n## Prior refusals (fix every listed unit)\n\n");
        for refusal in prior_refusals {
            out.push_str("- ");
            if !refusal.handles.is_empty() {
                let _ = write!(out, "[{}]", refusal.handles.join(", "));
                if !refusal.section.is_empty() {
                    let _ = write!(out, " ({})", refusal.section);
                }
                out.push(' ');
            }
            if !refusal.row.is_empty() {
                let _ = write!(out, "row `{}` — ", refusal.row);
            }
            let _ = writeln!(out, "{}", refusal.reason);
        }
    }

    out.push_str("\n## Requested Facets\n\n");
    let own: Vec<_> = request.own_rows().collect();
    if own.is_empty() {
        out.push_str("; no stale units — write an empty .egg file.\n");
    } else {
        for row in own {
            let _ = writeln!(
                out,
                "{} [{}] {} | names: [{}]",
                row.handle,
                row.section,
                row.component_label,
                row.names.join(", ")
            );
            out.push_str(row.prose.trim());
            out.push_str("\n\n");
        }
    }

    // Deduplicated read-only context: own Constraints shown for Logic guards,
    // and imported provider interface Facets.
    let guard_context: Vec<_> = request
        .rows
        .iter()
        .filter(|r| r.context && !r.handle.is_empty())
        .collect();
    let imported_context: Vec<_> = request
        .rows
        .iter()
        .filter(|r| r.context && r.handle.is_empty())
        .collect();

    if !guard_context.is_empty() || !imported_context.is_empty() {
        out.push_str("## Read-only context (do not emit rows for these)\n\n");
        if !guard_context.is_empty() {
            out.push_str(
                "; guard context: Constraints Facets of this source (reference by #handle in guard rows only)\n\n",
            );
            for row in guard_context {
                let _ = writeln!(
                    out,
                    "{} [{}] {}",
                    row.handle, row.section, row.component_label
                );
                out.push_str(row.prose.trim());
                out.push_str("\n\n");
            }
        }
        if !imported_context.is_empty() {
            let mut by_provider: BTreeMap<(&str, &str), Vec<&str>> = BTreeMap::new();
            for row in imported_context {
                by_provider
                    .entry((row.component_label.as_str(), row.source.as_str()))
                    .or_default()
                    .push(row.prose.trim());
            }
            for ((component, source), proses) in by_provider {
                let _ = writeln!(out, "; imported interface: {component} ({source})");
                for prose in proses {
                    let _ = writeln!(out, "[interface] {component}");
                    out.push_str(prose);
                    out.push_str("\n\n");
                }
            }
        }
    }

    out
}

fn write_instructions(out: &mut String) {
    let relations: Vec<&str> = vocabulary::relations().iter().copied().collect();
    let booleans: Vec<&str> = vocabulary::boolean_properties().iter().copied().collect();
    let numerics: Vec<&str> = vocabulary::numeric_properties().iter().copied().collect();

    out.push_str(
        "# Sigil Design Claims Interpretation\n\n\
Read each Requested Facet below and output ONLY flat S-expression `.egg` data rows, one row per line.\n\
Output format rules:\n\
- Plain text `.egg` rows ONLY: no JSON, no markdown fences, no commentary, no rules, no commands, no schedules, no nested expressions.\n\
- Every argument is a double-quoted string literal.\n\
- Emit rows ONLY for Requested Facets (identified by `#N` handle). Emit nothing for Read-only context.\n\
- Every Requested Facet must receive at least one row (claims/properties/measures/steps/undeclared, or a `reading` row).\n\n\
## Row shapes\n\n\
```\n\
(claim \"#N\" \"<subject>\" \"<relation>\" \"<object>\" \"<modality>\" \"<expected>\")\n\
(property \"#N\" \"<subject>\" \"<property>\" \"<true|false>\")\n\
(measure \"#N\" \"<subject>\" \"<property>\" \"<number>\")\n\
(reading \"#N\" \"no-commitment\"|\"unresolved\")\n\
(step \"#N\" \"<ordinal>\")\n\
(end \"#N\" \"<ordinal>\")\n\
(guard \"#N\" \"<step>\" \"state\"|\"input\"|\"constraint\" \"<value>\")\n\
(undeclared \"#N\" \"<prose name>\")\n\
```\n\n\
## Allowed vocabulary\n\n",
    );
    let _ = writeln!(out, "- **Relations**: `{}`", relations.join("`, `"));
    let _ = writeln!(
        out,
        "- **Modalities**: `{}` (`required` raises obligations; `permitted` allows without demanding; `assumed` depends without promising)",
        vocabulary::MODALITIES.join("`, `")
    );
    let _ = writeln!(
        out,
        "- **Expected**: `{}`",
        vocabulary::EXPECTATIONS.join("`, `")
    );
    let _ = writeln!(out, "- **Boolean properties**: `{}`", booleans.join("`, `"));
    let _ = writeln!(
        out,
        "- **Numeric properties**: `{}` (non-negative decimal string; `risk` in 0..1; day bounds in whole days)",
        numerics.join("`, `")
    );
    let _ = writeln!(
        out,
        "- **Reading outcomes**: `{}`",
        vocabulary::READING_OUTCOMES.join("`, `")
    );
    let _ = writeln!(
        out,
        "- **Guard operands**: `{}` (`state` = Tag, `input` = literal text, `constraint` = `#handle` of the Constraints Facet)",
        vocabulary::GUARD_OPERANDS.join("`, `")
    );

    out.push_str(
        "\n## Contract roles\n\n\
- `goal`: Purpose, responsibility, and intended outcomes.\n\
- `interface`: Offered interactions and observable promises.\n\
- `state`: Meaningful data, modes, and conditions.\n\
- `logic`: Behavior, flows, guards, and transitions.\n\
- `constraints`: Binding invariants, prohibitions, bounds, and architecture choices.\n\
- `decisions`: Rationale, assumptions, alternatives, trade-offs, and revisit conditions (recorded, raise no obligation; pure rationale -> `no-commitment`).\n\
- `cases`: Examples or families (prefer `permitted` unless stated as a general rule).\n\n\
## Rules\n\n\
1. **Authored commitments only**: Never assert deductions (laws derive dependency/delegation/contradictions). Use `(reading \"#N\" \"no-commitment\")` if a Facet commits to nothing, or `(reading \"#N\" \"unresolved\")` if consequential intent is left open.\n\
2. **Exact `names` only**: Every entity in `claim`/`property`/`measure`/`guard(state)` MUST appear verbatim in that Facet's `names: [...]` list. Never invent names or borrow from another Facet. If prose relies on an untagged concept, emit `(undeclared \"#N\" \"<exact prose phrase>\")`.\n\
3. **Subject discipline**: Never write subject == object. For `requires`, `provides`, `owns`, `dependsOn`, `excludes`, subject MUST be a Component (or `step:K` in `logic`), never a Tag.\n\
4. **Sole ownership is two rows**: When prose says a component is the ONLY one that may change/set/clear/own a state, emit BOTH `(claim \"#N\" \"<Component>\" \"owns\" \"<state>\" \"required\" \"true\")` AND `(property \"#N\" \"<state>\" \"exclusive\" \"true\")`.\n\
5. **No false prohibitions**: A scoped exception (\"with no X in this view\") asserts only the positive part, not `expected=\"false\"`. A rule about what is refused or conditional (\"must not change while pending\") is NOT `excludes`; emit `reading` or the positive requirement.\n\
6. **Logic flows**: Read a component's `; logic flow` Facets together. Number steps from `1` within each Facet (`(step \"#N\" \"1\")`). Refer to local steps as `step:K` and other Facets' steps in the same Logic section as `step:#M.K`. Step claims are always `required` `true`. Emit `to` edges ONLY when a later step consumes what an earlier step produced (not mere \"then\" sequence). Emit `(end \"#N\" \"K\")` ONLY where prose explicitly returns, refuses, commits, or finishes (never infer an end from position). Tie steps that check a constraint to its `#handle` with `(guard \"#N\" \"step:K\" \"constraint\" \"#C\")`.\n\
7. **Never supply section names or mint IDs**: Do not include the section name as a column; the tool fills roles from the workspace.\n\n\
## Examples\n\n\
```lisp\n\
; interface: Accept a *query* and return *search results*. A *cached result* may be returned.\n\
(claim \"#2\" \"SearchService\" \"provides\" \"query\" \"required\" \"true\")\n\
(claim \"#2\" \"SearchService\" \"provides\" \"search results\" \"required\" \"true\")\n\
(claim \"#2\" \"SearchService\" \"provides\" \"cached result\" \"permitted\" \"true\")\n\
; state: The *active request* is the only one whose results may be published.\n\
(claim \"#3\" \"SearchPanel\" \"owns\" \"active request\" \"required\" \"true\")\n\
(property \"#3\" \"active request\" \"exclusive\" \"true\")\n\
; constraints: A *booking request* lasts at most 7 days and starts at most 180 days ahead.\n\
(measure \"#11\" \"booking request\" \"maxDurationDays\" \"7\")\n\
(measure \"#11\" \"booking request\" \"maxLeadDays\" \"180\")\n\
; logic flow checking constraint #14: Step 1 reads query length and rejects over-long; Step 2 reads record store and returns search results.\n\
(step \"#15\" \"1\")\n\
(step \"#15\" \"2\")\n\
(claim \"#15\" \"step:1\" \"reads\" \"query length\" \"required\" \"true\")\n\
(claim \"#15\" \"step:2\" \"reads\" \"record store\" \"required\" \"true\")\n\
(claim \"#15\" \"step:2\" \"writes\" \"search results\" \"required\" \"true\")\n\
(guard \"#15\" \"step:1\" \"constraint\" \"#14\")\n\
(claim \"#15\" \"step:1\" \"to\" \"step:2\" \"required\" \"true\")\n\
(end \"#15\" \"1\")\n\
(end \"#15\" \"2\")\n\
; undeclared concept or pure rationale:\n\
(undeclared \"#19\" \"database transaction\")\n\
(reading \"#6\" \"no-commitment\")\n\
```\n",
    );
}
