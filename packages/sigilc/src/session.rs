//! Deterministic orchestration for computed design and implementation checks.
//!
//! Moves private-store seeding, unread-queue discovery, bounded re-ask rounds,
//! identity/SHA-256 verification, and atomic per-file write-back into `sigilc`
//! so callers spend zero LLM tokens on filesystem and hash bookkeeping.
//! Like every `sigilc` command, this module launches no model or worker.
use crate::{
    align, claims,
    command::{Output, json},
    locations::sha256,
    sources,
    tree::design_input::load_design,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub const SESSION_VERSION: u32 = 1;
const MAX_ROUNDS: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Design,
    Align,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Design,
    Align,
    Complete,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub kind: Mode,
    /// Design source path (design mode) or implementation file path (align mode).
    pub target: String,
    pub round: u32,
    pub prompt: PathBuf,
    pub binding: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<PathBuf>,
    pub output: PathBuf,
    pub requested_units: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prior_refusals: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    pub step: String,
    pub target: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnreadRecord {
    pub kind: Mode,
    pub target: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionState {
    version: u32,
    mode: Mode,
    phase: Phase,
    root: PathBuf,
    run_dir: PathBuf,
    store_dir: PathBuf,
    seed_dir: PathBuf,
    scope_sources: Vec<String>,
    components: Vec<String>,
    prep_seq: u32,
    tasks: Vec<Task>,
    failed: bool,
    failures: Vec<Failure>,
    unread: Vec<UnreadRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    align_names_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    design_check: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    align_check: Option<Value>,
    committed: bool,
}

pub fn help() -> String {
    r#"sigilc session — deterministic orchestration for computed design and align checks

Commands:
  session start --mode design|align --run NEW_DIR [--root DIR] [--source PATH ...] [--components A,B]
  session step --run DIR [--failed TASK_ID=REASON ...]
  session commit --run DIR
  session status --run DIR

Manages the private store outside --root, seeds it from workspace claims, builds
the unread queue, prepares self-contained prompt.md interpreter tasks, runs
bounded re-ask rounds (up to 3 total answers per target), verifies report and
review-bundle identities, and atomically writes accepted readings back.
Launches no model or worker.
"#
    .into()
}

pub fn run(args: &[&str]) -> Output {
    if matches!(args, [] | ["--help"] | ["-h"]) {
        return Ok((0, help()));
    }
    let [sub @ ("start" | "step" | "commit" | "status"), tail @ ..] = args else {
        return Err((
            2,
            "Invalid session command. Run sigilc session --help.".into(),
        ));
    };
    match *sub {
        "start" => start(tail),
        "step" => step(tail),
        "commit" => commit(tail),
        _ => status(tail),
    }
}

fn start(tail: &[&str]) -> Output {
    let mut mode_raw: Option<&str> = None;
    let mut run_raw: Option<&str> = None;
    let mut root_raw = ".";
    let mut sources_filter: Vec<String> = Vec::new();
    let mut components_raw: Option<&str> = None;

    let mut rest = tail;
    while let Some((flag, next)) = rest.split_first() {
        let Some((value, remaining)) = next.split_first() else {
            return Err((2, format!("missing value for {flag}")));
        };
        match *flag {
            "--mode" if mode_raw.is_none() => mode_raw = Some(*value),
            "--run" if run_raw.is_none() => run_raw = Some(*value),
            "--root" => root_raw = *value,
            "--source" => sources_filter.push((*value).to_owned()),
            "--components" if components_raw.is_none() => components_raw = Some(*value),
            _ => return Err((2, format!("unknown or duplicate option: {flag}"))),
        }
        rest = remaining;
    }

    let mode = match mode_raw.ok_or_else(|| (2, "missing required option: --mode".into()))? {
        "design" => Mode::Design,
        "align" => Mode::Align,
        other => {
            return Err((
                2,
                format!("invalid --mode {other:?} (expected design or align)"),
            ));
        }
    };
    let run_path =
        PathBuf::from(run_raw.ok_or_else(|| (2, "missing required option: --run".into()))?);
    if mode == Mode::Align && !sources_filter.is_empty() {
        return Err((
            2,
            "--source cannot be used with --mode align; align checks the full design first".into(),
        ));
    }
    if mode == Mode::Design && components_raw.is_some() {
        return Err((2, "--components is only valid with --mode align".into()));
    }

    let root = fs::canonicalize(root_raw).map_err(|e| {
        (
            3,
            format!("cannot resolve workspace root {root_raw:?}: {e}"),
        )
    })?;
    ensure_outside_workspace(&run_path, &root)?;
    ensure_empty_dir(&run_path)?;

    // In align mode, validate implementation selection before creating or
    // reading anything so missing config fails fast as usage (exit 2).
    if mode == Mode::Align {
        align::selection::load(&root).map_err(|e| (2, e))?;
    }

    fs::create_dir_all(&run_path).map_err(|e| (3, format!("{}: {e}", run_path.display())))?;
    let run_dir =
        fs::canonicalize(&run_path).map_err(|e| (3, format!("{}: {e}", run_path.display())))?;
    let store_dir = run_dir.join("store");
    let seed_dir = run_dir.join("seed");
    fs::create_dir_all(run_dir.join("prep")).map_err(|e| (3, e.to_string()))?;
    fs::create_dir_all(run_dir.join("answers")).map_err(|e| (3, e.to_string()))?;

    seed_store(&root, &seed_dir, &store_dir, mode).map_err(|e| (3, e))?;

    // Validate explicit --source paths against the workspace.
    if !sources_filter.is_empty() {
        let (input, _) = load_design(&root, &store_dir).map_err(|e| (3, e))?;
        let known: BTreeSet<&str> = input.sources.iter().map(|s| s.path.as_str()).collect();
        for src in &sources_filter {
            if !known.contains(src.as_str()) {
                return Err((2, format!("design source not found: {src}")));
            }
        }
    }

    let components: Vec<String> = match components_raw {
        Some(raw) => {
            let ws = align::prepare::load(&root, &store_dir)
                .map_err(align::prepare::LoadError::output)?;
            align::cli::parse_components(Some(raw), &ws)?
                .into_iter()
                .collect()
        }
        None => Vec::new(),
    };

    let mut state = SessionState {
        version: SESSION_VERSION,
        mode,
        phase: Phase::Design,
        root,
        run_dir,
        store_dir,
        seed_dir,
        scope_sources: sources_filter,
        components,
        prep_seq: 0,
        tasks: Vec::new(),
        failed: false,
        failures: Vec::new(),
        unread: Vec::new(),
        align_names_digest: None,
        design_check: None,
        align_check: None,
        committed: false,
    };

    // Initial linked check discovers the unread queue.
    let initial_check = run_linked_check(&state)?;
    let queue = queued_design_sources(&initial_check, &state.scope_sources)?;
    for source in queue {
        if let Some(task) = prepare_design_task(&mut state, &source, 1, &[])? {
            state.tasks.push(task);
        }
    }

    if state.tasks.is_empty() {
        // Nothing unread in scope: verify the linked check immediately.
        verify_linked_check(&state, &initial_check)?;
        state.design_check = Some(initial_check);
        if state.mode == Mode::Design {
            state.phase = Phase::Complete;
        } else {
            enter_align_phase(&mut state)?;
        }
    } else {
        state.design_check = Some(initial_check);
    }

    save_state(&state)?;
    manifest_output(&state)
}

fn step(tail: &[&str]) -> Output {
    let mut run_raw: Option<&str> = None;
    let mut failed_tasks: BTreeMap<String, String> = BTreeMap::new();
    let mut rest = tail;
    while let Some((flag, next)) = rest.split_first() {
        let Some((value, remaining)) = next.split_first() else {
            return Err((2, format!("missing value for {flag}")));
        };
        match *flag {
            "--run" if run_raw.is_none() => run_raw = Some(*value),
            "--failed" => {
                let (id, reason) = value
                    .split_once('=')
                    .unwrap_or((*value, "interpreter task failed"));
                failed_tasks.insert(id.to_owned(), reason.to_owned());
            }
            _ => return Err((2, format!("unknown or duplicate option: {flag}"))),
        }
        rest = remaining;
    }
    let run_dir =
        PathBuf::from(run_raw.ok_or_else(|| (2, "missing required option: --run".into()))?);
    let mut state = load_state(&run_dir)?;
    if state.phase == Phase::Complete {
        return manifest_output(&state);
    }

    match state.phase {
        Phase::Design => step_design(&mut state, &failed_tasks)?,
        Phase::Align => step_align(&mut state, &failed_tasks)?,
        Phase::Complete => {}
    }

    save_state(&state)?;
    manifest_output(&state)
}

fn step_design(
    state: &mut SessionState,
    failed_tasks: &BTreeMap<String, String>,
) -> Result<(), (u8, String)> {
    let pending = std::mem::take(&mut state.tasks);
    let mut next_tasks = Vec::new();
    let root_s = path_str(&state.root)?;
    let store_s = path_str(&state.store_dir)?;

    for task in pending {
        if let Some(reason) = failed_tasks.get(&task.id) {
            state.failed = true;
            state.failures.push(Failure {
                step: "design-interpret".into(),
                target: task.target,
                reason: reason.clone(),
            });
            continue;
        }
        if !task.output.is_file() {
            state.failed = true;
            state.failures.push(Failure {
                step: "design-interpret".into(),
                target: task.target,
                reason: format!("missing output artifact: {}", task.output.display()),
            });
            continue;
        }
        let binding_s = path_str(&task.binding)?;
        let output_s = path_str(&task.output)?;
        let res = claims::cli::run(&[
            "ingest",
            "--root",
            &root_s,
            "--store",
            &store_s,
            "--binding",
            &binding_s,
            "--claims",
            &output_s,
        ]);
        match res {
            Ok((code, stdout)) => {
                let payload: Value = serde_json::from_str(&stdout)
                    .map_err(|e| (3, format!("invalid ingest JSON: {e}")))?;
                if let Err(reason) = verify_design_ingest(state, &task, code, &payload) {
                    state.failed = true;
                    state.failures.push(Failure {
                        step: "design-ingest-verify".into(),
                        target: task.target,
                        reason,
                    });
                    continue;
                }
                let unread_units = payload["unreadUnits"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                if !unread_units.is_empty() {
                    let prior = extract_design_refusals(&payload);
                    if task.round < MAX_ROUNDS {
                        if let Some(reask) =
                            prepare_design_task(state, &task.target, task.round + 1, &prior)?
                        {
                            next_tasks.push(reask);
                        }
                    } else {
                        let reasons = prior.into_iter().map(|r| r.reason).collect::<Vec<_>>();
                        state.unread.push(UnreadRecord {
                            kind: Mode::Design,
                            target: task.target,
                            reasons,
                        });
                    }
                }
            }
            Err((1, err)) => {
                // Whole-artifact refusal (e.g. a rule or non-data syntax) counts as a round.
                let prior = vec![claims::prompt::PriorRefusal {
                    handles: Vec::new(),
                    section: String::new(),
                    row: String::new(),
                    reason: err.clone(),
                }];
                if task.round < MAX_ROUNDS {
                    if let Some(reask) =
                        prepare_design_task(state, &task.target, task.round + 1, &prior)?
                    {
                        next_tasks.push(reask);
                    }
                } else {
                    state.unread.push(UnreadRecord {
                        kind: Mode::Design,
                        target: task.target,
                        reasons: vec![err],
                    });
                }
            }
            Err((code, err)) => {
                // Binding mismatch (2) or operational error (3) fails this source.
                state.failed = true;
                state.failures.push(Failure {
                    step: format!("design-ingest-exit-{code}"),
                    target: task.target,
                    reason: err,
                });
            }
        }
    }

    if !next_tasks.is_empty() {
        state.tasks = next_tasks;
        return Ok(());
    }

    // All design sources settled: run final unfiltered linked check and verify.
    let final_check = run_linked_check(state)?;
    if let Err((_, reason)) = verify_linked_check(state, &final_check) {
        state.failed = true;
        state.failures.push(Failure {
            step: "design-check-verify".into(),
            target: "workspace".into(),
            reason,
        });
    }
    state.design_check = Some(final_check);

    if state.mode == Mode::Design {
        state.phase = Phase::Complete;
    } else {
        enter_align_phase(state)?;
    }
    Ok(())
}

fn enter_align_phase(state: &mut SessionState) -> Result<(), (u8, String)> {
    let design_state = state
        .design_check
        .as_ref()
        .and_then(|v| v["state"].as_str())
        .unwrap_or("incomplete");
    let usable_design = !state.failed && matches!(design_state, "coherent" | "loose");
    if !usable_design {
        // Gate: disjoint/incomplete/failed design launches no code readers.
        let align_check = run_align_check(state)?;
        if let Err(reason) = verify_align_check(state, &align_check) {
            state.failed = true;
            state.failures.push(Failure {
                step: "align-check-verify".into(),
                target: "workspace".into(),
                reason,
            });
        }
        state.align_check = Some(align_check);
        state.phase = Phase::Complete;
        return Ok(());
    }

    let tasks = prepare_align_tasks(state, 1, &[], &BTreeMap::new())?;
    if tasks.is_empty() {
        let align_check = run_align_check(state)?;
        if let Err(reason) = verify_align_check(state, &align_check) {
            state.failed = true;
            state.failures.push(Failure {
                step: "align-check-verify".into(),
                target: "workspace".into(),
                reason,
            });
        }
        state.align_check = Some(align_check);
        state.phase = Phase::Complete;
    } else {
        state.phase = Phase::Align;
        state.tasks = tasks;
    }
    Ok(())
}

fn step_align(
    state: &mut SessionState,
    failed_tasks: &BTreeMap<String, String>,
) -> Result<(), (u8, String)> {
    let pending = std::mem::take(&mut state.tasks);
    let root_s = path_str(&state.root)?;
    let store_s = path_str(&state.store_dir)?;

    // Track re-asks grouped by next round number.
    type ReaskBatch = (Vec<String>, BTreeMap<String, Vec<String>>);
    let mut reask_by_round: BTreeMap<u32, ReaskBatch> = BTreeMap::new();

    for task in pending {
        if let Some(reason) = failed_tasks.get(&task.id) {
            state.failed = true;
            state.failures.push(Failure {
                step: "align-interpret".into(),
                target: task.target,
                reason: reason.clone(),
            });
            continue;
        }
        if !task.output.is_file() {
            state.failed = true;
            state.failures.push(Failure {
                step: "align-interpret".into(),
                target: task.target,
                reason: format!("missing output artifact: {}", task.output.display()),
            });
            continue;
        }
        let binding_s = path_str(&task.binding)?;
        let output_s = path_str(&task.output)?;
        let res = align::cli::run(&[
            "ingest",
            "--root",
            &root_s,
            "--store",
            &store_s,
            "--binding",
            &binding_s,
            "--claims",
            &output_s,
        ]);
        match res {
            Ok((0, stdout)) => {
                let payload: Value = serde_json::from_str(&stdout)
                    .map_err(|e| (3, format!("invalid align ingest JSON: {e}")))?;
                if payload["path"].as_str() != Some(task.target.as_str()) {
                    state.failed = true;
                    state.failures.push(Failure {
                        step: "align-ingest-verify".into(),
                        target: task.target,
                        reason: "align ingest path mismatch".into(),
                    });
                }
            }
            Ok((1, stdout)) => {
                let payload: Value = serde_json::from_str(&stdout)
                    .map_err(|e| (3, format!("invalid align ingest JSON: {e}")))?;
                if payload["path"].as_str() != Some(task.target.as_str()) {
                    state.failed = true;
                    state.failures.push(Failure {
                        step: "align-ingest-verify".into(),
                        target: task.target,
                        reason: "align ingest path mismatch".into(),
                    });
                    continue;
                }
                let mut reasons: Vec<String> = payload["refusals"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|r| r["reason"].as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default();
                if reasons.is_empty() {
                    reasons.push("answer was empty or declared no element row".into());
                }
                if task.round < MAX_ROUNDS {
                    let entry = reask_by_round.entry(task.round + 1).or_default();
                    entry.0.push(task.target.clone());
                    entry.1.insert(task.target, reasons);
                } else {
                    state.unread.push(UnreadRecord {
                        kind: Mode::Align,
                        target: task.target,
                        reasons,
                    });
                }
            }
            Ok((code, _)) => {
                state.failed = true;
                state.failures.push(Failure {
                    step: format!("align-ingest-exit-{code}"),
                    target: task.target,
                    reason: format!("unexpected align ingest exit code {code}"),
                });
            }
            Err((code, err)) => {
                state.failed = true;
                state.failures.push(Failure {
                    step: format!("align-ingest-exit-{code}"),
                    target: task.target,
                    reason: err,
                });
            }
        }
    }

    let mut next_tasks = Vec::new();
    for (round, (files, refusals)) in reask_by_round {
        next_tasks.extend(prepare_align_tasks(state, round, &files, &refusals)?);
    }

    if !next_tasks.is_empty() {
        state.tasks = next_tasks;
        return Ok(());
    }

    // All code files settled: run final align check and verify all 6 identity checks.
    let align_check = run_align_check(state)?;
    if let Err(reason) = verify_align_check(state, &align_check) {
        state.failed = true;
        state.failures.push(Failure {
            step: "align-check-verify".into(),
            target: "workspace".into(),
            reason,
        });
    }
    state.align_check = Some(align_check);
    state.phase = Phase::Complete;
    Ok(())
}

fn commit(tail: &[&str]) -> Output {
    let run_dir = parse_run_only(tail)?;
    let mut state = load_state(&run_dir)?;
    if state.phase != Phase::Complete {
        return Err((
            2,
            "session is not complete yet; finish all pending tasks with `sigilc session step`"
                .into(),
        ));
    }
    if state.failed {
        return Err((
            1,
            format!(
                "session recorded {} failure(s); refusing write-back to workspace store",
                state.failures.len()
            ),
        ));
    }

    let mut dirs = vec!["claims/interpretations"];
    if state.mode == Mode::Align {
        dirs.push("claims/implementation");
    }

    let mut written: Vec<PathBuf> = Vec::new();
    let mut skipped_unchanged = 0usize;
    let mut retained_concurrent: Vec<PathBuf> = Vec::new();

    for rel_dir in dirs {
        let private_dir = state.store_dir.join(rel_dir);
        let seed_dir = state.seed_dir.join(rel_dir);
        let ws_dir = state.root.join(".sigil").join(rel_dir);
        let Ok(entries) = fs::read_dir(&private_dir) else {
            continue;
        };
        let mut names: Vec<String> = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| (3, e.to_string()))?;
            if entry.file_type().map_err(|e| (3, e.to_string()))?.is_file()
                && let Some(name) = entry.file_name().to_str()
            {
                names.push(name.to_owned());
            }
        }
        names.sort();

        for (idx, name) in names.into_iter().enumerate() {
            let private_path = private_dir.join(&name);
            let seed_path = seed_dir.join(&name);
            let ws_path = ws_dir.join(&name);

            let private_bytes = fs::read(&private_path).map_err(|e| (3, e.to_string()))?;
            let seed_bytes = fs::read(&seed_path).ok();
            let ws_bytes = fs::read(&ws_path).ok();

            let should_write = match (&ws_bytes, &seed_bytes) {
                (None, _) => true,
                (Some(ws), _) if *ws == private_bytes => {
                    skipped_unchanged += 1;
                    false
                }
                (Some(_), Some(seed)) if *seed == private_bytes => {
                    skipped_unchanged += 1;
                    false
                }
                (Some(ws), Some(seed)) if *ws == *seed => true,
                (Some(_), _) => {
                    retained_concurrent.push(ws_path.clone());
                    false
                }
            };

            if should_write {
                fs::create_dir_all(&ws_dir).map_err(|e| (3, e.to_string()))?;
                let tmp = ws_dir.join(format!(".{name}.tmp.{}.{idx}", std::process::id()));
                fs::write(&tmp, &private_bytes).map_err(|e| (3, e.to_string()))?;
                fs::rename(&tmp, &ws_path).map_err(|e| {
                    let _ = fs::remove_file(&tmp);
                    (3, format!("{}: {e}", ws_path.display()))
                })?;
                written.push(ws_path);
            }
        }
    }

    state.committed = true;
    save_state(&state)?;
    json(
        0,
        &serde_json::json!({
            "version": SESSION_VERSION,
            "run": state.run_dir,
            "mode": state.mode,
            "written": written,
            "skippedUnchanged": skipped_unchanged,
            "retainedConcurrent": retained_concurrent,
        }),
    )
}

fn status(tail: &[&str]) -> Output {
    let run_dir = parse_run_only(tail)?;
    let state = load_state(&run_dir)?;
    manifest_output(&state)
}

fn parse_run_only(tail: &[&str]) -> Result<PathBuf, (u8, String)> {
    match tail {
        ["--run", dir] => Ok(PathBuf::from(*dir)),
        _ => Err((2, "Usage: sigilc session <commit|status> --run DIR".into())),
    }
}

fn manifest_output(state: &SessionState) -> Output {
    json(
        0,
        &serde_json::json!({
            "version": state.version,
            "run": state.run_dir,
            "root": state.root,
            "store": state.store_dir,
            "mode": state.mode,
            "phase": state.phase,
            "tasks": state.tasks,
            "readyToCommit": state.phase == Phase::Complete && !state.failed,
            "committed": state.committed,
            "failed": state.failed,
            "failures": state.failures,
            "unread": state.unread,
            "designCheck": state.design_check,
            "alignCheck": state.align_check,
        }),
    )
}

fn prepare_design_task(
    state: &mut SessionState,
    source: &str,
    round: u32,
    prior_refusals: &[claims::prompt::PriorRefusal],
) -> Result<Option<Task>, (u8, String)> {
    let (input, basis) = load_design(&state.root, &state.store_dir).map_err(|e| (3, e))?;
    let request = claims::prepare::project(&input, &basis, source).map_err(|e| (2, e))?;
    let split = claims::memo::split(&request, &input, &state.store_dir);
    claims::memo::refresh(&state.store_dir, &split).map_err(|e| (3, e))?;
    if split.stale.is_empty() {
        return Ok(None);
    }

    state.prep_seq += 1;
    let source_hash = &sources::hash(source.as_bytes())[..16];
    let out_dir = state
        .run_dir
        .join("prep")
        .join(format!("design-s{}-r{round}-{source_hash}", state.prep_seq));
    let asked = claims::prepare::presenting(&request, &split.stale);
    claims::prepare::write_with_refusals(&asked, &out_dir, prior_refusals).map_err(|e| (3, e))?;

    let output = state
        .run_dir
        .join("answers")
        .join(format!("design-{source_hash}-answer-{round}.egg"));
    Ok(Some(Task {
        id: format!("design:{source}"),
        kind: Mode::Design,
        target: source.to_owned(),
        round,
        prompt: out_dir.join("prompt.md"),
        binding: out_dir.join("binding.json"),
        source: None,
        output,
        requested_units: split.stale.len(),
        binding_digest: Some(request.binding.digest()),
        prior_refusals: prior_refusals.iter().map(|r| r.reason.clone()).collect(),
    }))
}

fn prepare_align_tasks(
    state: &mut SessionState,
    round: u32,
    only_files: &[String],
    prior_refusals: &BTreeMap<String, Vec<String>>,
) -> Result<Vec<Task>, (u8, String)> {
    let workspace = align::prepare::load(&state.root, &state.store_dir)
        .map_err(align::prepare::LoadError::output)?;
    state.align_names_digest = Some(workspace.names_digest.clone());

    let requests = workspace.requests(&state.root).map_err(|e| (3, e))?;
    let split = align::memo::split(&requests, &state.store_dir);
    let stale: Vec<_> = if only_files.is_empty() {
        split.stale
    } else {
        let wanted: BTreeSet<&str> = only_files.iter().map(String::as_str).collect();
        split
            .stale
            .into_iter()
            .filter(|r| wanted.contains(r.binding.path.as_str()))
            .collect()
    };
    if stale.is_empty() {
        return Ok(Vec::new());
    }

    state.prep_seq += 1;
    let out_dir = state
        .run_dir
        .join("prep")
        .join(format!("align-s{}-r{round}", state.prep_seq));
    let prep_options = align::prepare::PrepareOptions {
        components: state.components.iter().cloned().collect(),
        prior_refusals: prior_refusals.clone(),
    };
    let prepared =
        align::prepare::write_with_options(&stale, &out_dir, &prep_options).map_err(|e| (3, e))?;

    let mut tasks = Vec::with_capacity(prepared.len());
    for entry in prepared {
        let file_hash = &sources::hash(entry.path.as_bytes())[..16];
        let output = state
            .run_dir
            .join("answers")
            .join(format!("align-{file_hash}-answer-{round}.egg"));
        tasks.push(Task {
            id: format!("align:{}", entry.path),
            kind: Mode::Align,
            target: entry.path.clone(),
            round,
            prompt: entry.prompt,
            binding: entry.binding,
            source: Some(entry.source),
            output,
            requested_units: 1,
            binding_digest: None,
            prior_refusals: prior_refusals.get(&entry.path).cloned().unwrap_or_default(),
        });
    }
    Ok(tasks)
}

fn run_linked_check(state: &SessionState) -> Result<Value, (u8, String)> {
    let root_s = path_str(&state.root)?;
    let store_s = path_str(&state.store_dir)?;
    let (_, stdout) = claims::cli::run(&["check", "--root", &root_s, "--store", &store_s])?;
    serde_json::from_str(&stdout).map_err(|e| (3, format!("invalid check JSON: {e}")))
}

fn run_align_check(state: &SessionState) -> Result<Value, (u8, String)> {
    let root_s = path_str(&state.root)?;
    let store_s = path_str(&state.store_dir)?;
    let (_, stdout) = align::cli::run(&["check", "--root", &root_s, "--store", &store_s])?;
    serde_json::from_str(&stdout).map_err(|e| (3, format!("invalid align check JSON: {e}")))
}

fn queued_design_sources(
    check: &Value,
    scope_sources: &[String],
) -> Result<Vec<String>, (u8, String)> {
    let report_path = check["report"]
        .as_str()
        .ok_or_else(|| (3, "check output missing report path".to_string()))?;
    let report: Value = serde_json::from_slice(
        &fs::read(report_path).map_err(|e| (3, format!("{report_path}: {e}")))?,
    )
    .map_err(|e| (3, format!("{report_path}: {e}")))?;

    let scope: BTreeSet<&str> = scope_sources.iter().map(String::as_str).collect();
    let mut sources = BTreeSet::new();
    if let Some(unread) = report["unread"].as_array() {
        for unit in unread {
            if let Some(src) = unit["source"].as_str()
                && (scope.is_empty() || scope.contains(src))
            {
                sources.insert(src.to_owned());
            }
        }
    }
    Ok(sources.into_iter().collect())
}

fn verify_design_ingest(
    state: &SessionState,
    task: &Task,
    code: u8,
    summary: &Value,
) -> Result<(), String> {
    let state_str = summary["state"]
        .as_str()
        .ok_or("ingest summary missing state")?;
    let expected_code = match state_str {
        "coherent" | "loose" => 0,
        "disjoint" | "incomplete" => 1,
        other => return Err(format!("unexpected ingest state {other:?}")),
    };
    if code != expected_code {
        return Err(format!(
            "ingest exit code {code} disagrees with state {state_str}"
        ));
    }
    if summary["source"].as_str() != Some(task.target.as_str()) {
        return Err("ingest summary source mismatch".into());
    }
    let report_path = Path::new(
        summary["report"]
            .as_str()
            .ok_or("ingest summary missing report")?,
    );
    let context_path = Path::new(
        summary["judgmentContext"]
            .as_str()
            .ok_or("ingest summary missing judgmentContext")?,
    );
    if !report_path.starts_with(&state.store_dir) || !context_path.starts_with(&state.store_dir) {
        return Err("ingest paths escaped private store".into());
    }
    let report: Value = serde_json::from_slice(&fs::read(report_path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    if report["state"] != summary["state"] || report["source"] != summary["source"] {
        return Err("ingest report disagrees with summary".into());
    }
    if let Some(expected_digest) = task.binding_digest.as_deref()
        && report["identity"]["bindingDigest"].as_str() != Some(expected_digest)
    {
        return Err("ingest report bindingDigest mismatch".into());
    }
    if report["identity"]["guidanceFingerprint"] != summary["guidanceFingerprint"]
        || report["identity"]["vocabularyGeneration"] != summary["vocabularyGeneration"]
    {
        return Err("ingest report guidance/vocabulary mismatch".into());
    }
    Ok(())
}

fn verify_linked_check(state: &SessionState, summary: &Value) -> Result<(), (u8, String)> {
    let check_path = |field: &str| -> Result<PathBuf, (u8, String)> {
        let p = PathBuf::from(
            summary[field]
                .as_str()
                .ok_or_else(|| (3, format!("linked check missing {field}")))?,
        );
        if !p.starts_with(&state.store_dir) {
            return Err((3, format!("linked check {field} escaped private store")));
        }
        Ok(p)
    };
    let report_path = check_path("report")?;
    let context_path = check_path("judgmentContext")?;
    let view_path = check_path("reviewView")?;
    let evidence_path = check_path("reviewEvidence")?;

    let report_bytes = fs::read(&report_path).map_err(|e| (3, e.to_string()))?;
    let context_bytes = fs::read(&context_path).map_err(|e| (3, e.to_string()))?;
    let view_bytes = fs::read(&view_path).map_err(|e| (3, e.to_string()))?;
    let evidence_bytes = fs::read(&evidence_path).map_err(|e| (3, e.to_string()))?;

    let report: Value = serde_json::from_slice(&report_bytes).map_err(|e| (3, e.to_string()))?;
    let evidence: Value =
        serde_json::from_slice(&evidence_bytes).map_err(|e| (3, e.to_string()))?;

    if report["source"] != summary["scope"]
        || report["state"] != summary["state"]
        || report["linked"]["workspaceDigest"] != summary["workspaceDigest"]
        || report["identity"]["guidanceFingerprint"] != summary["guidanceFingerprint"]
        || report["identity"]["vocabularyGeneration"] != summary["vocabularyGeneration"]
    {
        return Err((
            3,
            "linked report identity disagrees with check summary".into(),
        ));
    }
    if evidence["artifacts"]["view"]["sha256"].as_str() != Some(sha256(&view_bytes).as_str())
        || evidence["artifacts"]["report"]["sha256"].as_str()
            != Some(sha256(&report_bytes).as_str())
        || evidence["artifacts"]["context"]["sha256"].as_str()
            != Some(sha256(&context_bytes).as_str())
    {
        return Err((3, "review evidence artifact SHA-256 mismatch".into()));
    }
    Ok(())
}

fn verify_align_check(state: &SessionState, summary: &Value) -> Result<(), String> {
    let report_path = Path::new(
        summary["report"]
            .as_str()
            .ok_or("align check missing report")?,
    );
    let context_path = Path::new(
        summary["judgmentContext"]
            .as_str()
            .ok_or("align check missing judgmentContext")?,
    );
    if !report_path.starts_with(&state.store_dir) || !context_path.starts_with(&state.store_dir) {
        return Err("align check paths escaped private store".into());
    }
    let report: Value = serde_json::from_slice(&fs::read(report_path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let context: Value =
        serde_json::from_slice(&fs::read(context_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;

    if report["version"].as_u64() != Some(1)
        || report["source"].as_str() != Some("workspace")
        || report["state"] != summary["state"]
        || report["designState"] != summary["designState"]
    {
        return Err("align report disagrees with check summary".into());
    }
    if report["findings"].as_array().map(Vec::len)
        != summary["findings"].as_u64().map(|n| n as usize)
        || report["unreadFiles"].as_array().map(Vec::len)
            != summary["unreadUnits"].as_u64().map(|n| n as usize)
    {
        return Err("align report counts disagree with summary".into());
    }
    if report["identity"]["workspaceDigest"] != summary["workspaceDigest"]
        || report["identity"]["guidanceFingerprint"] != summary["guidanceFingerprint"]
        || report["identity"]["vocabularyGeneration"] != summary["vocabularyGeneration"]
    {
        return Err("align report identity disagrees with summary".into());
    }
    if let Some(expected_names) = state.align_names_digest.as_deref()
        && report["identity"]["namesDigest"].as_str() != Some(expected_names)
    {
        return Err("align report namesDigest disagrees with preparation".into());
    }
    if context["version"].as_u64() != Some(1) || context["identity"] != report["identity"] {
        return Err("align context identity disagrees with report".into());
    }
    if context["designCheck"]["identity"]["bindingDigest"]
        != report["identity"]["designBindingDigest"]
        || context["designCheck"]["linked"]["workspaceDigest"]
            != report["identity"]["workspaceDigest"]
    {
        return Err("align context designCheck disagrees with report identity".into());
    }
    Ok(())
}

fn extract_design_refusals(payload: &Value) -> Vec<claims::prompt::PriorRefusal> {
    let mut out = Vec::new();
    if let Some(arr) = payload["refusals"].as_array() {
        for item in arr {
            let reason = item["reason"].as_str().unwrap_or_default().to_owned();
            let row = item["row"].as_str().unwrap_or_default().to_owned();
            let section = item["unit"]["section"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            let handles = item["unit"]["handles"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            if !reason.is_empty() {
                out.push(claims::prompt::PriorRefusal {
                    handles,
                    section,
                    row,
                    reason,
                });
            }
        }
    }
    if out.is_empty()
        && let Some(unread) = payload["unreadUnits"].as_array()
    {
        for unit in unread {
            let section = unit["section"].as_str().unwrap_or_default().to_owned();
            let reason = unit["refusal"]
                .as_str()
                .unwrap_or("unit received no reading row")
                .to_owned();
            out.push(claims::prompt::PriorRefusal {
                handles: Vec::new(),
                section,
                row: String::new(),
                reason,
            });
        }
    }
    out
}

fn seed_store(root: &Path, seed_dir: &Path, store_dir: &Path, mode: Mode) -> Result<(), String> {
    let mut dirs = vec!["claims/interpretations"];
    if mode == Mode::Align {
        dirs.push("claims/implementation");
    }
    for rel in dirs {
        let src = root.join(".sigil").join(rel);
        let seed_dst = seed_dir.join(rel);
        let store_dst = store_dir.join(rel);
        fs::create_dir_all(&seed_dst).map_err(|e| format!("{}: {e}", seed_dst.display()))?;
        fs::create_dir_all(&store_dst).map_err(|e| format!("{}: {e}", store_dst.display()))?;
        let Ok(entries) = fs::read_dir(&src) else {
            continue;
        };
        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            if entry.file_type().map_err(|e| e.to_string())?.is_file() {
                let bytes = fs::read(entry.path()).map_err(|e| e.to_string())?;
                let name = entry.file_name();
                fs::write(seed_dst.join(&name), &bytes).map_err(|e| e.to_string())?;
                fs::write(store_dst.join(&name), &bytes).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

fn ensure_outside_workspace(target: &Path, root: &Path) -> Result<(), (u8, String)> {
    let abs = if target.is_absolute() {
        target.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| (3, e.to_string()))?
            .join(target)
    };
    let mut probe = abs.clone();
    let mut tail = Vec::new();
    while !probe.exists() {
        if let Some(name) = probe.file_name() {
            tail.push(name.to_os_string());
        } else {
            break;
        }
        if !probe.pop() {
            break;
        }
    }
    let mut resolved = fs::canonicalize(&probe).unwrap_or(probe);
    for seg in tail.into_iter().rev() {
        resolved.push(seg);
    }
    if resolved == root || resolved.starts_with(root) {
        return Err((
            2,
            format!(
                "--run directory must be outside the workspace: {}",
                target.display()
            ),
        ));
    }
    Ok(())
}

fn ensure_empty_dir(path: &Path) -> Result<(), (u8, String)> {
    match fs::read_dir(path) {
        Ok(mut entries) => {
            if entries.next().is_some() {
                Err((2, format!("run directory is not empty: {}", path.display())))
            } else {
                Ok(())
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err((3, format!("{}: {e}", path.display()))),
    }
}

fn save_state(state: &SessionState) -> Result<(), (u8, String)> {
    let path = state.run_dir.join("session.json");
    let mut bytes = serde_json::to_vec_pretty(state).map_err(|e| (3, e.to_string()))?;
    bytes.push(b'\n');
    let tmp = state
        .run_dir
        .join(format!(".session.json.tmp.{}", std::process::id()));
    fs::write(&tmp, bytes).map_err(|e| (3, e.to_string()))?;
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        (3, format!("{}: {e}", path.display()))
    })
}

fn load_state(run_dir: &Path) -> Result<SessionState, (u8, String)> {
    let path = run_dir.join("session.json");
    let bytes = fs::read(&path).map_err(|e| {
        (
            2,
            format!("cannot read session state {}: {e}", path.display()),
        )
    })?;
    serde_json::from_slice(&bytes)
        .map_err(|e| (3, format!("invalid session state {}: {e}", path.display())))
}

fn path_str(path: &Path) -> Result<String, (u8, String)> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| (3, format!("non-UTF-8 path: {}", path.display())))
}
