//! Render a compact, deduplicated, self-contained interpreter prompt for one
//! implementation source file.
//!
//! Eliminates per-Tag `FacetRow`/`Fact` duplication, strips all 64-character
//! hex IDs, renders claims with human-readable `qualifiedLabel` names, orders
//! relevant component contracts first, and embeds concise compiled code
//! guidance so a stateless leaf interpreter needs to read only `prompt.md`.
use super::{
    prepare::{DesignName, Request},
    vocabulary,
};
use crate::claims::identity::{Body, Fact};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

struct ComponentContract<'a> {
    id: &'a str,
    label: &'a str,
    source: &'a str,
    tags: Vec<&'a str>,
    facets: Vec<(&'a str, &'a str)>,
    claims: Vec<String>,
    score: usize,
}

/// Render the self-contained LLM prompt for one prepared implementation file.
///
/// When `focus_components` is non-empty, only those components receive full
/// Facet prose and claims; other in-scope components are listed in a compact
/// name index so the interpreter still sees all valid names without bloating
/// context.
pub fn render(
    request: &Request,
    focus_components: &BTreeSet<String>,
    prior_refusals: &[String],
) -> String {
    let mut out = String::with_capacity(16_384);
    write_instructions(&mut out);

    let contracts = build_contracts(request);
    let path = &request.binding.path;

    out.push_str("\n## Target file\n\n");
    let _ = writeln!(out, "; path: {path}");
    let _ = writeln!(out, "; in-scope components: {}", contracts.len());

    if !prior_refusals.is_empty() {
        out.push_str("\n## Prior refusals (fix every listed error)\n\n");
        for reason in prior_refusals {
            let _ = writeln!(out, "- {reason}");
        }
    }

    if !focus_components.is_empty() {
        let mut focused: Vec<&ComponentContract<'_>> = contracts
            .iter()
            .filter(|c| focus_components.contains(c.label))
            .collect();
        let others: Vec<&ComponentContract<'_>> = contracts
            .iter()
            .filter(|c| !focus_components.contains(c.label))
            .collect();
        focused.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.label.cmp(b.label)));

        out.push_str("\n## Scoped component contracts\n\n");
        for contract in focused {
            write_full_contract(&mut out, contract);
        }
        if !others.is_empty() {
            out.push_str("## Other in-scope component names (index only)\n\n");
            for contract in others {
                write_index_contract(&mut out, contract);
            }
            out.push('\n');
        }
    } else {
        let mut relevant: Vec<&ComponentContract<'_>> =
            contracts.iter().filter(|c| c.score > 0).collect();
        let mut others: Vec<&ComponentContract<'_>> =
            contracts.iter().filter(|c| c.score == 0).collect();
        relevant.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.label.cmp(b.label)));
        others.sort_by(|a, b| a.label.cmp(b.label));

        if !relevant.is_empty() {
            out.push_str("\n## Relevant component contracts (matched to this file)\n\n");
            for contract in relevant {
                write_full_contract(&mut out, contract);
            }
        }
        if !others.is_empty() {
            if contracts.iter().any(|c| c.score > 0) {
                out.push_str("## Other in-scope component contracts\n\n");
            } else {
                out.push_str("\n## In-scope component contracts\n\n");
            }
            for contract in others {
                write_full_contract(&mut out, contract);
            }
        }
    }

    let line_count = request.source.lines().count();
    let _ = writeln!(out, "## Source file: `{path}` ({line_count} lines)\n");
    let fence = code_fence(&request.source);
    let lang = fence_language(path);
    let _ = writeln!(out, "{fence}{lang}");
    out.push_str(&request.source);
    if !request.source.ends_with('\n') {
        out.push('\n');
    }
    let _ = writeln!(out, "{fence}");

    out
}

fn build_contracts<'a>(request: &'a Request) -> Vec<ComponentContract<'a>> {
    // Map entity id -> human-readable qualifiedLabel so no 64-char hex ID leaks.
    let id_to_label: BTreeMap<&'a str, &'a str> = request
        .names
        .iter()
        .map(|n| (n.id.as_str(), n.qualified_label.as_str()))
        .collect();

    // Collect step id -> "step:<ordinal>" per component from all Step facts.
    let mut step_labels: BTreeMap<&'a str, String> = BTreeMap::new();
    for name in &request.names {
        for fact in &name.claims {
            if let Body::Step { ordinal } = &fact.body {
                step_labels
                    .entry(fact.id.as_str())
                    .or_insert_with(|| format!("step:{ordinal}"));
            }
        }
    }

    // Group tags by owner component id.
    let mut tags_by_owner: BTreeMap<&'a str, Vec<&'a DesignName>> = BTreeMap::new();
    let mut components: Vec<&'a DesignName> = Vec::new();
    for name in &request.names {
        if name.kind == "Component" {
            components.push(name);
        } else if let Some(owner) = name.owner.as_deref() {
            tags_by_owner.entry(owner).or_default().push(name);
        }
    }

    let file_tokens = FileTokens::from_file(&request.binding.path, &request.source);

    let mut contracts = Vec::with_capacity(components.len());
    for comp in components {
        let comp_tags = tags_by_owner
            .get(comp.id.as_str())
            .map(Vec::as_slice)
            .unwrap_or_default();

        // Deduplicate Facets ONCE per component (by facet ID, ordered by section then prose).
        let mut seen_facets: BTreeMap<&'a str, (&'a str, &'a str)> = BTreeMap::new();
        for facet in &comp.facets {
            seen_facets
                .entry(facet.facet.as_str())
                .or_insert((facet.section.as_str(), facet.prose.trim()));
        }
        for tag in comp_tags {
            for facet in &tag.facets {
                if facet.component == comp.id {
                    seen_facets
                        .entry(facet.facet.as_str())
                        .or_insert((facet.section.as_str(), facet.prose.trim()));
                }
            }
        }
        let mut facets: Vec<(&'a str, &'a str)> = seen_facets.into_values().collect();
        facets.sort_by_key(|(section, prose)| (section_rank(section), *prose));

        // Deduplicate admitted claims authored by this component, rendered with readable labels.
        let mut seen_claims: BTreeSet<String> = BTreeSet::new();
        for fact in &comp.claims {
            if fact.component == comp.id
                && let Some(line) = format_fact(fact, &id_to_label, &step_labels)
            {
                seen_claims.insert(line);
            }
        }
        for tag in comp_tags {
            for fact in &tag.claims {
                if fact.component == comp.id
                    && let Some(line) = format_fact(fact, &id_to_label, &step_labels)
                {
                    seen_claims.insert(line);
                }
            }
        }

        let mut tags: Vec<&'a str> = comp_tags
            .iter()
            .map(|t| t.qualified_label.as_str())
            .collect();
        tags.sort_unstable();
        tags.dedup();

        let score = score_component(&file_tokens, comp, comp_tags);
        contracts.push(ComponentContract {
            id: comp.id.as_str(),
            label: comp.qualified_label.as_str(),
            source: comp.source.as_str(),
            tags,
            facets,
            claims: seen_claims.into_iter().collect(),
            score,
        });
    }
    contracts.sort_by(|a, b| a.label.cmp(b.label).then_with(|| a.id.cmp(b.id)));
    contracts
}

fn format_fact(
    fact: &Fact,
    id_to_label: &BTreeMap<&str, &str>,
    step_labels: &BTreeMap<&str, String>,
) -> Option<String> {
    let resolve = |raw: &str| -> String {
        if let Some(label) = id_to_label.get(raw) {
            return (*label).to_owned();
        }
        if let Some(step) = step_labels.get(raw) {
            return step.clone();
        }
        // Fallback: never emit a 64-char hex digest.
        strip_hex_id(raw)
    };
    match &fact.body {
        Body::Claim {
            subject,
            relation,
            object,
            modality,
            expected,
        } => Some(format!(
            "[{}] {} {} {} ({} {})",
            fact.section,
            resolve(subject),
            relation,
            resolve(object),
            modality,
            expected
        )),
        Body::Property {
            subject,
            property,
            value,
        } => Some(format!(
            "[{}] property {} {} = {}",
            fact.section,
            resolve(subject),
            property,
            value
        )),
        Body::Measure {
            subject,
            property,
            number,
        } => Some(format!(
            "[{}] measure {} {} = {}",
            fact.section,
            resolve(subject),
            property,
            number
        )),
        Body::Guard {
            step,
            operand,
            value,
        } => {
            let rendered_value = match operand.as_str() {
                "state" => resolve(value),
                "constraint" => "constraint".to_owned(),
                _ => value.clone(),
            };
            Some(format!(
                "[{}] guard step:{step} {operand} {rendered_value}",
                fact.section
            ))
        }
        Body::Undeclared { name, .. } => Some(format!("[{}] undeclared \"{name}\"", fact.section)),
        Body::Reading { .. } | Body::Step { .. } => None,
    }
}

fn strip_hex_id(raw: &str) -> String {
    if let Some((_, tail)) = raw.rsplit_once(':')
        && tail.len() >= 32
        && tail.chars().all(|c| c.is_ascii_hexdigit())
    {
        return raw.split(':').next().unwrap_or("entity").to_owned();
    }
    if raw.len() >= 32 && raw.chars().all(|c| c.is_ascii_hexdigit()) {
        return "entity".to_owned();
    }
    raw.to_owned()
}

fn section_rank(section: &str) -> u8 {
    match section {
        "goal" => 0,
        "interface" => 1,
        "state" => 2,
        "logic" => 3,
        "constraints" => 4,
        "cases" => 5,
        "decisions" => 6,
        _ => 7,
    }
}

fn write_full_contract(out: &mut String, contract: &ComponentContract<'_>) {
    let _ = writeln!(out, "### `{}` (`{}`)", contract.label, contract.source);
    if !contract.tags.is_empty() {
        let _ = writeln!(out, "Tags: {}", contract.tags.join(", "));
    }
    if !contract.facets.is_empty() {
        out.push_str("Facets:\n");
        for (section, prose) in &contract.facets {
            let _ = writeln!(out, "- [{section}] {prose}");
        }
    }
    if !contract.claims.is_empty() {
        out.push_str("Claims:\n");
        for claim in &contract.claims {
            let _ = writeln!(out, "- {claim}");
        }
    }
    out.push('\n');
}

fn write_index_contract(out: &mut String, contract: &ComponentContract<'_>) {
    if contract.tags.is_empty() {
        let _ = writeln!(out, "- `{}` (`{}`)", contract.label, contract.source);
    } else {
        let _ = writeln!(
            out,
            "- `{}` (`{}`): {}",
            contract.label,
            contract.source,
            contract.tags.join(", ")
        );
    }
}

struct FileTokens {
    path_compact: String,
    path_words: BTreeSet<String>,
    source_lower: String,
    source_words: BTreeSet<String>,
}

impl FileTokens {
    fn from_file(path: &str, source: &str) -> Self {
        let path_compact = compact_alnum(path);
        let path_words = split_identifier_words(path);
        let source_lower = source.to_ascii_lowercase();
        let source_words = split_identifier_words(source);
        Self {
            path_compact,
            path_words,
            source_lower,
            source_words,
        }
    }
}

fn score_component(file: &FileTokens, comp: &DesignName, tags: &[&DesignName]) -> usize {
    let mut score = 0usize;
    let comp_compact = compact_alnum(&comp.label);
    if comp_compact.len() >= 3 && file.path_compact.contains(&comp_compact) {
        score += 100;
    }
    if comp_compact.len() >= 3 && file.source_lower.contains(&comp_compact) {
        score += 40;
    }

    let mut comp_words = split_identifier_words(&comp.label);
    let stem = comp
        .source
        .rsplit('/')
        .next()
        .unwrap_or(&comp.source)
        .trim_end_matches(".sigil");
    comp_words.extend(split_identifier_words(stem));

    for word in &comp_words {
        if word.len() < 3 || is_stop_word(word) {
            continue;
        }
        if file.path_words.contains(word) {
            score += 20;
        }
        if file.source_words.contains(word) {
            score += 5;
        }
    }

    let mut tag_hits = 0usize;
    for tag in tags {
        let lower = tag.label.to_ascii_lowercase();
        let compact = compact_alnum(&tag.label);
        if (lower.len() >= 4 && file.source_lower.contains(&lower))
            || (compact.len() >= 5 && file.source_lower.contains(&compact))
        {
            tag_hits += 1;
            if tag_hits <= 4 {
                score += 15;
            }
        }
    }

    score
}

fn compact_alnum(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn split_identifier_words(text: &str) -> BTreeSet<String> {
    let mut words = BTreeSet::new();
    let mut current = String::new();
    let mut prev_lower = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            if ch.is_ascii_uppercase() && prev_lower && !current.is_empty() {
                words.insert(std::mem::take(&mut current));
            }
            current.push(ch.to_ascii_lowercase());
            prev_lower = ch.is_ascii_lowercase();
        } else {
            if !current.is_empty() {
                words.insert(std::mem::take(&mut current));
            }
            prev_lower = false;
        }
    }
    if !current.is_empty() {
        words.insert(current);
    }
    words
}

fn is_stop_word(word: &str) -> bool {
    matches!(
        word,
        "src" | "lib" | "mod" | "index" | "main" | "core" | "sigil" | "design" | "test" | "tests"
    )
}

fn code_fence(source: &str) -> &'static str {
    if source.contains("```") {
        "~~~~"
    } else {
        "```"
    }
}

fn fence_language(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "rs" => "rust",
        "ts" | "tsx" => "ts",
        "js" | "jsx" | "mjs" | "cjs" => "js",
        "py" => "python",
        "go" => "go",
        "json" => "json",
        "sh" | "bash" | "zsh" => "sh",
        _ => "",
    }
}

fn write_instructions(out: &mut String) {
    out.push_str(
        "# Sigil Whole-File Implementation Interpretation\n\n\
Read the Source file and in-scope component contracts below, and output ONLY flat S-expression `.egg` data rows, one row per line.\n\
Everything needed to answer this file is in this single document. Do not read other code files or design sources.\n\n\
## Output format rules\n\n\
- Plain text `.egg` rows ONLY: no JSON, no markdown fences, no commentary, no rules, no declarations, no tool IDs, no design `claim`/`property`/`reading` rows.\n\
- Every argument is a double-quoted string literal.\n\
- Describe EVERY part of the whole file, including helpers, state, initialization, undocumented work, and tests.\n\
- An answer with no rows or no `element` row leaves the file unread.\n\n\
## Row shapes\n\n\
```\n\
(element \"<local name>\" \"<kind>\")\n\
(realizes \"<local name>\" \"<Component>\")\n\
(realizes \"<local name>\" \"<Component::tag label>\")\n\
(act \"<local name>\" \"<relation>\" \"<Component or Component::tag label>\")\n\
(measure \"<local name>\" \"<measure>\" \"<number>\")\n\
```\n\n\
## Allowed vocabulary\n\n",
    );
    let _ = writeln!(
        out,
        "- **Element kinds**: `{}` (use `module` for file-level work no smaller element covers; use `test` for test code)",
        vocabulary::ELEMENT_KINDS.join("`, `")
    );
    let _ = writeln!(
        out,
        "- **Act relations**: `{}` (targets MUST be listed in-scope design names, never another file's element)",
        vocabulary::RELATIONS.join("`, `")
    );
    let _ = writeln!(
        out,
        "- **Measures**: `{}` (`durationDays` -> `maxDurationDays`, `leadDays` -> `maxLeadDays`, `spanDays` -> `maxSpanDays` in whole days; `latencyMs` -> `latencyBudgetMs` in ms)",
        vocabulary::MEASURES.join("`, `")
    );
    out.push_str(
        "\n## Rules\n\n\
1. **Local element names**: Nonempty and local to this file; every `realizes`/`act`/`measure` must reference a declared `element` in the same answer.\n\
2. **Observation vs mapping**: `element`, `act`, and `measure` describe what code does. `realizes` states your reading of design alignment. Annotations like `@sigil implements` and file location are NOT mapping evidence.\n\
3. **Component membership vs Tag delivery**: `(realizes \"fn\" \"Component\")` requires at least one in-scope design claim of that component accounting for the element's work. `(realizes \"fn\" \"Component::tag\")` states delivery of that Tag; delivering a Tag does not automatically grant Component membership.\n\
4. **Keep undesigned work unmapped**: When no presented design claim accounts for an element's work, emit ONLY its `(element ...)` row and omit `realizes`. Never invent a mapping to hide undesigned code.\n\
5. **Prefer qualified labels**: Use `Component::tag label` (exact spelling from the contracts below). Ambiguous bare labels are refused.\n\
6. **Tests**: Use kind `test`. Map `realizes` to the Component and Tags the test actually exercises (tests keep coverage accounted for but never establish production delivery or ownership).\n\n\
## Examples\n\n\
```lisp\n\
; Production function delivering a promised Tag and enforcing bounds:\n\
(element \"validate_request\" \"function\")\n\
(realizes \"validate_request\" \"Booking\")\n\
(realizes \"validate_request\" \"Booking::booking request\")\n\
(measure \"validate_request\" \"durationDays\" \"7\")\n\
(measure \"validate_request\" \"leadDays\" \"180\")\n\
; Function owning state and invoking another component:\n\
(element \"refresh\" \"function\")\n\
(realizes \"refresh\" \"SearchPanel\")\n\
(realizes \"refresh\" \"SearchPanel::active request\")\n\
(act \"refresh\" \"owns\" \"SearchPanel::active request\")\n\
(act \"refresh\" \"invokes\" \"SearchService\")\n\
(act \"refresh\" \"uses\" \"SearchService::search results\")\n\
; Undocumented helper with no matching design claim (keep unmapped):\n\
(element \"export_records\" \"function\")\n\
; Test exercising a component and Tag:\n\
(element \"test_search\" \"test\")\n\
(realizes \"test_search\" \"SearchService\")\n\
(realizes \"test_search\" \"SearchService::search results\")\n\
```\n",
    );
}
