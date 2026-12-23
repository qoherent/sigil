mod support;

use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::Command};
use support::Workspace;

fn run(args: &[&str]) -> (i32, Value, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_sigilc"))
        .args(args)
        .output()
        .unwrap();
    (
        output.status.code().unwrap(),
        serde_json::from_slice(&output.stdout).unwrap_or(Value::Null),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn fresh_run_dir(name: &str) -> PathBuf {
    let path =
        std::env::temp_dir().join(format!("sigilc-session-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    path
}

fn align_workspace() -> Workspace {
    let ws = Workspace::new();
    let mut config: Value = serde_json::from_str(support::CONFIG).unwrap();
    config["tools"] = json!({"sigilc":{"implementation":{"dirs":["src"]}}});
    ws.write(".sigil/config.json", config.to_string().as_bytes());
    ws.write(
        "search.sigil",
        b"component SearchService {\n  goal {\n    Provide *record search*.\n  }\n  interface {\n    Return *search results* for *query*.\n  }\n}\n",
    );
    ws.write(
        "src/search.rs",
        b"pub fn search(query: &str) -> Vec<String> { vec![query.to_owned()] }\n",
    );
    ws
}

#[test]
fn design_session_orchestrates_reask_verification_and_atomic_commit() {
    let ws = align_workspace();
    let run_dir = fresh_run_dir("design-reask");

    // 1. Start session: discovers unread search.sigil and writes self-contained prompt.md.
    let (code, m1, err) = run(&[
        "session",
        "start",
        "--mode",
        "design",
        "--root",
        ws.0.to_str().unwrap(),
        "--run",
        run_dir.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{m1} {err}");
    assert_eq!(m1["phase"], "design");
    assert_eq!(m1["readyToCommit"], false);
    let tasks = m1["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 1);
    let task = &tasks[0];
    assert_eq!(task["target"], "search.sigil");
    assert_eq!(task["round"], 1);
    let prompt1 = fs::read_to_string(task["prompt"].as_str().unwrap()).unwrap();
    assert!(prompt1.contains("#1 [") && prompt1.contains("#2 ["));

    // Round 1: answer #1 cleanly, but emit a bad name on #2 so #2 is refused and re-asked.
    // Find which handle is goal vs interface from prompt.md.
    let (goal_h, iface_h) = if prompt1.contains("#1 [goal]") {
        ("#1", "#2")
    } else {
        ("#2", "#1")
    };
    fs::write(
        task["output"].as_str().unwrap(),
        format!(
            "(claim \"{goal_h}\" \"SearchService\" \"provides\" \"record search\" \"required\" \"true\")\n\
             (claim \"{iface_h}\" \"SearchService\" \"provides\" \"nonexistent ghost\" \"required\" \"true\")\n"
        ),
    )
    .unwrap();

    // 2. Step: ingests round 1, accepts goal, refuses interface, emits round 2 with verbatim refusal.
    let (code, m2, err) = run(&["session", "step", "--run", run_dir.to_str().unwrap()]);
    assert_eq!(code, 0, "{m2} {err}");
    assert_eq!(m2["phase"], "design");
    let tasks2 = m2["tasks"].as_array().unwrap();
    assert_eq!(tasks2.len(), 1);
    assert_eq!(tasks2[0]["round"], 2);
    assert_eq!(tasks2[0]["requestedUnits"], 1);
    let prompt2 = fs::read_to_string(tasks2[0]["prompt"].as_str().unwrap()).unwrap();
    assert!(prompt2.contains("Prior refusals"));
    assert!(prompt2.contains("nonexistent ghost"));

    // Round 2: fix interface claim.
    fs::write(
        tasks2[0]["output"].as_str().unwrap(),
        format!(
            "(claim \"{iface_h}\" \"SearchService\" \"provides\" \"search results\" \"required\" \"true\")\n"
        ),
    )
    .unwrap();

    // 3. Step: completes design check, verifies reviewView & reviewEvidence SHA-256.
    let (code, m3, err) = run(&["session", "step", "--run", run_dir.to_str().unwrap()]);
    assert_eq!(code, 0, "{m3} {err}");
    assert_eq!(m3["phase"], "complete");
    assert_eq!(m3["readyToCommit"], true);
    assert_eq!(m3["failed"], false);
    assert_eq!(m3["designCheck"]["state"], "coherent");
    assert!(std::path::Path::new(m3["designCheck"]["reviewView"].as_str().unwrap()).is_file());

    // Workspace store must still be untouched before commit!
    assert!(!ws.0.join(".sigil/claims/interpretations").exists());

    // 4. Commit atomically writes accepted readings to workspace store (and no reports).
    let (code, committed, err) = run(&["session", "commit", "--run", run_dir.to_str().unwrap()]);
    assert_eq!(code, 0, "{committed} {err}");
    assert_eq!(committed["written"].as_array().unwrap().len(), 2);
    assert!(ws.0.join(".sigil/claims/interpretations").is_dir());
    assert!(!ws.0.join(".sigil/claims/workspace.linked.json").exists());

    // 5. Starting a new session reuses every cached reading and finishes immediately with 0 tasks.
    let run_dir2 = fresh_run_dir("design-reused");
    let (code, reused, err) = run(&[
        "session",
        "start",
        "--mode",
        "design",
        "--root",
        ws.0.to_str().unwrap(),
        "--run",
        run_dir2.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{reused} {err}");
    assert_eq!(reused["phase"], "complete");
    assert_eq!(reused["tasks"].as_array().unwrap().len(), 0);
    assert_eq!(reused["designCheck"]["state"], "coherent");

    let _ = fs::remove_dir_all(&run_dir);
    let _ = fs::remove_dir_all(&run_dir2);
}

#[test]
fn session_refuses_workspace_run_dir_and_refuses_commit_on_failure() {
    let ws = align_workspace();

    // --run inside --root is refused (exit 2).
    let inside = ws.0.join("inside-run");
    let (code, _, err) = run(&[
        "session",
        "start",
        "--mode",
        "design",
        "--root",
        ws.0.to_str().unwrap(),
        "--run",
        inside.to_str().unwrap(),
    ]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("outside the workspace"), "{err}");

    // Failed task blocks commit and writes nothing to workspace.
    let run_dir = fresh_run_dir("design-fail");
    let (code, m1, err) = run(&[
        "session",
        "start",
        "--mode",
        "design",
        "--root",
        ws.0.to_str().unwrap(),
        "--run",
        run_dir.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{m1} {err}");
    let task_id = m1["tasks"][0]["id"].as_str().unwrap().to_owned();
    let (code, m2, err) = run(&[
        "session",
        "step",
        "--run",
        run_dir.to_str().unwrap(),
        "--failed",
        &format!("{task_id}=worker timed out"),
    ]);
    assert_eq!(code, 0, "{m2} {err}");
    assert_eq!(m2["phase"], "complete");
    assert_eq!(m2["failed"], true);
    assert_eq!(m2["readyToCommit"], false);

    let (code, _, err) = run(&["session", "commit", "--run", run_dir.to_str().unwrap()]);
    assert_eq!(code, 1, "{err}");
    assert!(!ws.0.join(".sigil/claims/interpretations").exists());

    let _ = fs::remove_dir_all(&run_dir);
}

#[test]
fn align_session_runs_design_first_reasks_code_verifies_and_commits_both_stores() {
    let ws = align_workspace();
    let run_dir = fresh_run_dir("align-full");

    // 1. Start align session: begins in design phase.
    let (code, m1, err) = run(&[
        "session",
        "start",
        "--mode",
        "align",
        "--root",
        ws.0.to_str().unwrap(),
        "--run",
        run_dir.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{m1} {err}");
    assert_eq!(m1["phase"], "design");
    let dtask = &m1["tasks"][0];
    let dprompt = fs::read_to_string(dtask["prompt"].as_str().unwrap()).unwrap();
    let (goal_h, iface_h) = if dprompt.contains("#1 [goal]") {
        ("#1", "#2")
    } else {
        ("#2", "#1")
    };
    fs::write(
        dtask["output"].as_str().unwrap(),
        format!(
            "(reading \"{goal_h}\" \"no-commitment\")\n\
             (claim \"{iface_h}\" \"SearchService\" \"provides\" \"search results\" \"required\" \"true\")\n"
        ),
    )
    .unwrap();

    // 2. Step: finishes design (coherent) and transitions directly into align phase.
    let (code, m2, err) = run(&["session", "step", "--run", run_dir.to_str().unwrap()]);
    assert_eq!(code, 0, "{m2} {err}");
    assert_eq!(m2["phase"], "align");
    assert_eq!(m2["designCheck"]["state"], "coherent");
    let ctasks = m2["tasks"].as_array().unwrap();
    assert_eq!(ctasks.len(), 1);
    assert_eq!(ctasks[0]["target"], "src/search.rs");
    assert_eq!(ctasks[0]["round"], 1);
    let cprompt1 = fs::read_to_string(ctasks[0]["prompt"].as_str().unwrap()).unwrap();
    assert!(cprompt1.contains("SearchService::search results"));
    assert!(cprompt1.contains("pub fn search"));

    // Round 1 code answer has an invalid design name -> refused and re-asked.
    fs::write(
        ctasks[0]["output"].as_str().unwrap(),
        "(element \"search\" \"function\")\n(realizes \"search\" \"UnknownComponent\")\n",
    )
    .unwrap();
    let (code, m3, err) = run(&["session", "step", "--run", run_dir.to_str().unwrap()]);
    assert_eq!(code, 0, "{m3} {err}");
    assert_eq!(m3["phase"], "align");
    assert_eq!(m3["tasks"][0]["round"], 2);
    let cprompt2 = fs::read_to_string(m3["tasks"][0]["prompt"].as_str().unwrap()).unwrap();
    assert!(cprompt2.contains("Prior refusals"));
    assert!(cprompt2.contains("UnknownComponent"));

    // Round 2 code answer maps cleanly.
    fs::write(
        m3["tasks"][0]["output"].as_str().unwrap(),
        "(element \"search\" \"function\")\n\
         (realizes \"search\" \"SearchService\")\n\
         (realizes \"search\" \"SearchService::search results\")\n",
    )
    .unwrap();
    let (code, m4, err) = run(&["session", "step", "--run", run_dir.to_str().unwrap()]);
    assert_eq!(code, 0, "{m4} {err}");
    assert_eq!(m4["phase"], "complete");
    assert_eq!(m4["readyToCommit"], true);
    assert_eq!(m4["failed"], false);
    assert_eq!(m4["alignCheck"]["state"], "closed");

    // Commit writes back BOTH interpretations and implementation stores!
    let (code, committed, err) = run(&["session", "commit", "--run", run_dir.to_str().unwrap()]);
    assert_eq!(code, 0, "{committed} {err}");
    assert_eq!(committed["written"].as_array().unwrap().len(), 3);
    assert!(ws.0.join(".sigil/claims/interpretations").is_dir());
    assert!(ws.0.join(".sigil/claims/implementation").is_dir());

    let _ = fs::remove_dir_all(&run_dir);
}

#[test]
fn align_session_disjoint_design_launches_no_code_readers() {
    let ws = align_workspace();
    let run_dir = fresh_run_dir("align-disjoint");

    let (code, m1, err) = run(&[
        "session",
        "start",
        "--mode",
        "align",
        "--root",
        ws.0.to_str().unwrap(),
        "--run",
        run_dir.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{m1} {err}");
    let dtask = &m1["tasks"][0];
    let dprompt = fs::read_to_string(dtask["prompt"].as_str().unwrap()).unwrap();
    let (goal_h, iface_h) = if dprompt.contains("#1 [goal]") {
        ("#1", "#2")
    } else {
        ("#2", "#1")
    };
    // Write a contradiction on interface so design becomes disjoint.
    fs::write(
        dtask["output"].as_str().unwrap(),
        format!(
            "(reading \"{goal_h}\" \"no-commitment\")\n\
             (claim \"{iface_h}\" \"SearchService\" \"provides\" \"search results\" \"required\" \"true\")\n\
             (claim \"{iface_h}\" \"SearchService\" \"provides\" \"search results\" \"required\" \"false\")\n"
        ),
    )
    .unwrap();

    let (code, m2, err) = run(&["session", "step", "--run", run_dir.to_str().unwrap()]);
    assert_eq!(code, 0, "{m2} {err}");
    assert_eq!(m2["phase"], "complete");
    assert_eq!(m2["tasks"].as_array().unwrap().len(), 0);
    assert_eq!(m2["designCheck"]["state"], "disjoint");
    assert_eq!(m2["alignCheck"]["state"], "incomplete");
    assert!(
        m2["alignCheck"]["incompleteReasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "design-disjoint")
    );

    let _ = fs::remove_dir_all(&run_dir);
}

#[test]
fn session_commit_preserves_concurrently_modified_workspace_entries() {
    let ws = align_workspace();
    let run_dir = fresh_run_dir("concurrent");

    let (code, m1, err) = run(&[
        "session",
        "start",
        "--mode",
        "design",
        "--root",
        ws.0.to_str().unwrap(),
        "--run",
        run_dir.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{m1} {err}");
    let dtask = &m1["tasks"][0];
    let dprompt = fs::read_to_string(dtask["prompt"].as_str().unwrap()).unwrap();
    let (goal_h, iface_h) = if dprompt.contains("#1 [goal]") {
        ("#1", "#2")
    } else {
        ("#2", "#1")
    };
    fs::write(
        dtask["output"].as_str().unwrap(),
        format!(
            "(reading \"{goal_h}\" \"no-commitment\")\n\
             (claim \"{iface_h}\" \"SearchService\" \"provides\" \"search results\" \"required\" \"true\")\n"
        ),
    )
    .unwrap();
    let (code, m2, err) = run(&["session", "step", "--run", run_dir.to_str().unwrap()]);
    assert_eq!(code, 0, "{m2} {err}");
    assert_eq!(m2["readyToCommit"], true);

    // Simulate a concurrent writer creating one of the memo files in the workspace
    // with different bytes AFTER the session seeded.
    let store_interp = run_dir.join("store/claims/interpretations");
    let first_entry = fs::read_dir(&store_interp)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .file_name();
    let ws_interp = ws.0.join(".sigil/claims/interpretations");
    fs::create_dir_all(&ws_interp).unwrap();
    let concurrent_path = ws_interp.join(&first_entry);
    fs::write(&concurrent_path, b"{\"concurrent\":true}\n").unwrap();

    let (code, committed, err) = run(&["session", "commit", "--run", run_dir.to_str().unwrap()]);
    assert_eq!(code, 0, "{committed} {err}");
    assert_eq!(committed["written"].as_array().unwrap().len(), 1);
    assert_eq!(committed["retainedConcurrent"].as_array().unwrap().len(), 1);
    assert_eq!(
        fs::read(&concurrent_path).unwrap(),
        b"{\"concurrent\":true}\n"
    );

    let _ = fs::remove_dir_all(&run_dir);
}
