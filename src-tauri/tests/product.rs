use devflow_lib::{database::Database, product};
use serde_json::{json, Value};
use std::path::PathBuf;
struct Test(PathBuf);
impl Test {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!("devflow-product-{}", uuid::Uuid::new_v4())))
    }
    fn db(&self) -> Database {
        Database::open(&self.0.join("db.sqlite3")).unwrap()
    }
}
impl Drop for Test {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn make(db: &Database, table: &str, parent: Option<&str>, values: Value) -> String {
    product::save(db, table, None, parent.map(str::to_owned), values).unwrap()
}
fn setup(db: &Database) -> (String, String) {
    let w = make(db, "workspaces", None, json!({"name":"Team"}));
    let p = make(
        db,
        "projects",
        Some(&w),
        json!({"name":"App","prefix":"DEV"}),
    );
    (w, p)
}
#[test]
fn task_labels_and_automation_are_atomic() {
    let dir = Test::new();
    let db = dir.db();
    let (w, p) = setup(&db);
    let other = make(
        &db,
        "projects",
        Some(&w),
        json!({"name":"Other","prefix":"OTH"}),
    );
    let l = make(&db, "labels", Some(&other), json!({"name":"Other label"}));
    assert!(product::save_with_labels(
        &db,
        "tasks",
        None,
        Some(p.clone()),
        json!({"title":"Invalid"}),
        Some(vec![l])
    )
    .is_err());
    let rule = make(
        &db,
        "rules",
        Some(&p),
        json!({"name":"Review urgency","trigger_status":"review","action_priority":"urgent"}),
    );
    let task = make(&db, "tasks", Some(&p), json!({"title":"Task"}));
    product::move_task(&db, &task, "review", None).unwrap();
    let s = product::snapshot(&db).unwrap();
    let t = &s["tasks"][0];
    assert_eq!(t["number"], 1);
    assert_eq!(t["priority"], "urgent");
    assert_eq!(s["rules"][0]["id"], rule);
}
#[test]
fn cycle_scope_and_document_hierarchy() {
    let dir = Test::new();
    let db = dir.db();
    let (w, p) = setup(&db);
    let other = make(
        &db,
        "projects",
        Some(&w),
        json!({"name":"Other","prefix":"OTH"}),
    );
    let cycle = make(
        &db,
        "cycles",
        Some(&other),
        json!({"name":"Sprint","start_date":"2026-01-01","end_date":"2026-01-14"}),
    );
    assert!(product::save(
        &db,
        "tasks",
        None,
        Some(p.clone()),
        json!({"title":"Wrong cycle","cycle_id":cycle})
    )
    .is_err());
    let root = make(&db, "documents", Some(&p), json!({"title":"Root"}));
    let child = make(
        &db,
        "documents",
        Some(&p),
        json!({"title":"Child","parent_id":root}),
    );
    assert!(product::save(
        &db,
        "documents",
        Some(root),
        None,
        json!({"parent_id":child})
    )
    .is_err());
}
#[test]
fn move_and_restore() {
    let dir = Test::new();
    let db = dir.db();
    let (_, p) = setup(&db);
    let a = make(&db, "tasks", Some(&p), json!({"title":"A"}));
    let b = make(&db, "tasks", Some(&p), json!({"title":"B"}));
    product::move_task(&db, &b, "backlog", Some(a.clone())).unwrap();
    assert_eq!(product::snapshot(&db).unwrap()["tasks"][0]["id"], b);
    let backup = product::backup(&db).unwrap();
    product::remove(&db, "tasks", &a).unwrap();
    product::restore(&db, &backup).unwrap();
    assert_eq!(
        product::snapshot(&db).unwrap()["tasks"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(product::restore(&db, "../db.sqlite3").is_err());
}
#[test]
fn portable_workspace_roundtrip() {
    let dir = Test::new();
    let db = dir.db();
    let (w, p) = setup(&db);
    let cycle = make(
        &db,
        "cycles",
        Some(&p),
        json!({"name":"Sprint","start_date":"2026-01-01","end_date":"2026-01-14"}),
    );
    let label = make(&db, "labels", Some(&p), json!({"name":"Bug"}));
    let root = make(&db, "documents", Some(&p), json!({"title":"Root"}));
    make(
        &db,
        "documents",
        Some(&p),
        json!({"title":"Child","parent_id":root}),
    );
    let task = make(
        &db,
        "tasks",
        Some(&p),
        json!({"title":"Task","cycle_id":cycle}),
    );
    product::set_labels(&db, &task, vec![label]).unwrap();
    let file = product::export_workspace(&db, &w).unwrap();
    let source = std::fs::read_to_string(file).unwrap();
    let new = product::import_workspace(&db, &source).unwrap();
    assert_ne!(new, w);
    let s = product::snapshot(&db).unwrap();
    assert_eq!(s["workspaces"].as_array().unwrap().len(), 2);
    assert_eq!(s["tasks"].as_array().unwrap().len(), 2);
    assert_eq!(s["task_labels"].as_array().unwrap().len(), 2);
    assert_eq!(s["documents"].as_array().unwrap().len(), 4);
    assert!(product::import_workspace(&db, "{}").is_err());
}
#[test]
fn import_issue_is_idempotent() {
    let dir = Test::new();
    let db = dir.db();
    let (_, p) = setup(&db);
    db.with_connection(|c|{c.execute("INSERT INTO github_cache(id,project_id,kind,remote_key,title,state) VALUES ('g',?1,'issues','owner/repo:1','Issue','open')",[&p])?;Ok(())}).unwrap();
    let id = product::import_issue(&db, &p, "owner/repo:1").unwrap();
    assert_eq!(product::import_issue(&db, &p, "owner/repo:1").unwrap(), id);
    db.with_connection(|c| {
        c.execute(
            "UPDATE github_cache SET title='Updated',state='closed' WHERE id='g'",
            [],
        )?;
        Ok(())
    })
    .unwrap();
    product::refresh_issue(&db, &p, "owner/repo:1").unwrap();
    let s = product::snapshot(&db).unwrap();
    assert_eq!(s["tasks"][0]["status"], "completed");
    assert_eq!(s["tasks"][0]["title"], "Updated");
}
#[test]
fn unknown_entities_and_sql_injection_are_rejected() {
    let dir = Test::new();
    let db = dir.db();
    assert!(product::save(
        &db,
        "workspaces; DROP TABLE tasks;",
        None,
        None,
        json!({"name":"x"})
    )
    .is_err());
    let w = make(&db, "workspaces", None, json!({"name":"' OR 1=1; --"}));
    assert!(product::save(
        &db,
        "workspaces",
        Some(w),
        None,
        json!({"invalid_column":"x"})
    )
    .is_err());
    assert!(product::snapshot(&db).is_ok());
}
#[test]
fn github_sync_preferences_validate() {
    let dir = Test::new();
    let db = dir.db();
    product::setting(&db, "github_auto_sync", "periodic").unwrap();
    product::setting(&db, "github_sync_interval_minutes", "30").unwrap();
    assert!(product::setting(&db, "github_sync_interval_minutes", "1").is_err());
    let snapshot = product::snapshot(&db).unwrap();
    assert_eq!(snapshot["settings"]["github_auto_sync"], "periodic");
    assert_eq!(snapshot["settings"]["github_sync_interval_minutes"], "30");
}

#[test]
fn commit_panel_preferences_are_scoped_validated_and_persisted() {
    let dir = Test::new();
    let db = dir.db();
    let (w, p) = setup(&db);
    let other = make(
        &db,
        "projects",
        Some(&w),
        json!({"name":"Other","prefix":"OTH"}),
    );
    let open = format!("commits_open_{p}");
    let width = format!("commits_width_{p}");
    let other_open = format!("commits_open_{other}");
    product::setting(&db, &open, "true").unwrap();
    product::setting(&db, &width, "560").unwrap();
    product::setting(&db, &width, "260").unwrap();
    product::setting(&db, &other_open, "false").unwrap();
    for value in ["259", "561", "320.5", "-1", "NaN", "+320", ""] {
        assert!(product::setting(&db, &width, value).is_err());
    }
    assert!(product::setting(&db, &open, "yes").is_err());
    assert!(product::setting(&db, "commits_open_invalid", "true").is_err());
    assert!(product::setting(&db, &format!("commits_other_{p}"), "true").is_err());
    assert!(product::setting(
        &db,
        &format!("commits_open_{}", uuid::Uuid::new_v4()),
        "true"
    )
    .is_err());
    drop(db);
    let saved = product::snapshot(&dir.db()).unwrap();
    assert_eq!(saved["settings"][open.as_str()], "true");
    assert_eq!(saved["settings"][width.as_str()], "260");
    assert_eq!(saved["settings"][other_open.as_str()], "false");
}

#[test]
fn checklist_is_atomic_scoped_and_preserves_criteria_in_copies() {
    use product::{ChecklistChange, ChecklistEntry};
    let dir = Test::new();
    let db = dir.db();
    let (w, p) = setup(&db);
    let input = ChecklistChange {
        before: vec![],
        after: vec![
            ChecklistEntry {
                id: None,
                title: "Implementar".into(),
                completed: true,
                item_type: "item".into(),
            },
            ChecklistEntry {
                id: None,
                title: "Pruebas aprobadas".into(),
                completed: false,
                item_type: "criterion".into(),
            },
        ],
    };
    let task = product::save_with_checklist(
        &db,
        "tasks",
        None,
        Some(p.clone()),
        json!({"title":"Build"}),
        None,
        Some(input),
    )
    .unwrap();
    let snapshot = product::snapshot(&db).unwrap();
    let saved = snapshot["task_checklist_items"].as_array().unwrap();
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0]["completed"], 1);
    assert_eq!(saved[1]["item_type"], "criterion");
    let before: Vec<ChecklistEntry> = saved
        .iter()
        .map(|row| ChecklistEntry {
            id: Some(row["id"].as_str().unwrap().into()),
            title: row["title"].as_str().unwrap().into(),
            completed: row["completed"] == 1,
            item_type: row["item_type"].as_str().unwrap().into(),
        })
        .collect();
    let mut after = before.clone();
    after[1].completed = true;
    let bad_scope = product::save_with_checklist(
        &db,
        "tasks",
        Some(task.clone()),
        Some(w.clone()),
        json!({"title":"Bad scope"}),
        None,
        Some(ChecklistChange {
            before: before.clone(),
            after: after.clone(),
        }),
    );
    assert!(bad_scope.is_err());
    product::save_with_checklist(
        &db,
        "tasks",
        Some(task.clone()),
        Some(p.clone()),
        json!({"title":"Build"}),
        None,
        Some(ChecklistChange {
            before: before.clone(),
            after: after.clone(),
        }),
    )
    .unwrap();
    // A stale editor must not undo the newly completed criterion or modify the task title.
    assert!(product::save_with_checklist(
        &db,
        "tasks",
        Some(task.clone()),
        Some(p.clone()),
        json!({"title":"Stale title"}),
        None,
        Some(ChecklistChange {
            before: before.clone(),
            after: before.clone()
        })
    )
    .is_err());
    let snapshot = product::snapshot(&db).unwrap();
    assert_eq!(snapshot["tasks"][0]["title"], "Build");
    assert_eq!(snapshot["task_checklist_items"][1]["completed"], 1);

    // A malformed new item rolls back the task creation and its allocated sequence.
    assert!(product::save_with_checklist(
        &db,
        "tasks",
        None,
        Some(p.clone()),
        json!({"title":"Invalid"}),
        None,
        Some(ChecklistChange {
            before: vec![],
            after: vec![ChecklistEntry {
                id: None,
                title: "Wrong".into(),
                completed: false,
                item_type: "unknown".into()
            }]
        })
    )
    .is_err());
    assert_eq!(
        product::snapshot(&db).unwrap()["tasks"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // Copy and workspace exchange retain the classification and completion.
    let copy = product::duplicate_project(&db, &p).unwrap();
    let snapshot = product::snapshot(&db).unwrap();
    assert!(snapshot["task_checklist_items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["project_id"] == copy && r["item_type"] == "criterion" && r["completed"] == 1));
    let file = product::export_workspace(&db, &w).unwrap();
    let content = std::fs::read_to_string(file).unwrap();
    product::import_workspace(&db, &content).unwrap();
    let snapshot = product::snapshot(&db).unwrap();
    assert_eq!(
        snapshot["task_checklist_items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["item_type"] == "criterion")
            .count(),
        4
    );
    // Deleting a single entry leaves the other intact and records activity.
    let mut remaining = after.clone();
    remaining.remove(0);
    product::save_with_checklist(
        &db,
        "tasks",
        Some(task.clone()),
        Some(p.clone()),
        json!({"title":"Build"}),
        None,
        Some(ChecklistChange {
            before: after,
            after: remaining,
        }),
    )
    .unwrap();
    let snapshot = product::snapshot(&db).unwrap();
    assert_eq!(
        snapshot["task_checklist_items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["task_id"] == task)
            .count(),
        1
    );
    assert!(snapshot["task_activity"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["task_id"] == task && r["event_type"] == "checklist_removed"));
}

#[test]
fn cycle_validation_status_description_and_project_isolation() {
    let dir = Test::new();
    let db = dir.db();
    let (w, p) = setup(&db);
    let other = make(
        &db,
        "projects",
        Some(&w),
        json!({"name":"Other","prefix":"OTH"}),
    );

    for (start, end) in [
        ("2026-02-30", "2026-03-02"),
        ("2026-13-01", "2026-13-02"),
        ("2026-01-10", "2026-01-01"),
        ("2026-1-01", "2026-01-02"),
    ] {
        assert!(
            product::save(
                &db,
                "cycles",
                None,
                Some(p.clone()),
                json!({"name":"Invalid dates","start_date":start,"end_date":end}),
            )
            .is_err(),
            "las fechas inválidas deben rechazarse: {start}..{end}"
        );
    }

    let cycle = make(
        &db,
        "cycles",
        Some(&p),
        json!({
            "name": "Sprint 1",
            "description": "Descripción inicial",
            "start_date": "2026-01-01",
            "end_date": "2026-01-14",
            "status": "planned"
        }),
    );
    let assert_cycle = |status: &str, description: &str, end_date: &str| {
        let snapshot = product::snapshot(&db).unwrap();
        let row = snapshot["cycles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == cycle)
            .unwrap();
        assert_eq!(row["project_id"], p);
        assert_eq!(row["status"], status);
        assert_eq!(row["description"], description);
        assert_eq!(row["start_date"], "2026-01-01");
        assert_eq!(row["end_date"], end_date);
    };
    assert_cycle("planned", "Descripción inicial", "2026-01-14");

    assert!(product::save(
        &db,
        "cycles",
        Some(cycle.clone()),
        Some(p.clone()),
        json!({"status":"paused"}),
    )
    .is_err());
    assert!(product::save(
        &db,
        "cycles",
        Some(cycle.clone()),
        Some(p.clone()),
        json!({"start_date":"2026-02-30"}),
    )
    .is_err());
    assert!(product::save(
        &db,
        "cycles",
        Some(cycle.clone()),
        Some(p.clone()),
        json!({"end_date":"2025-12-31"}),
    )
    .is_err());
    assert_cycle("planned", "Descripción inicial", "2026-01-14");

    product::save(
        &db,
        "cycles",
        Some(cycle.clone()),
        Some(p.clone()),
        json!({
            "description": "Descripción actualizada",
            "end_date": "2026-01-21",
            "status": "active"
        }),
    )
    .unwrap();
    assert_cycle("active", "Descripción actualizada", "2026-01-21");

    product::save(
        &db,
        "cycles",
        Some(cycle.clone()),
        Some(p.clone()),
        json!({"status":"completed"}),
    )
    .unwrap();
    assert_cycle("completed", "Descripción actualizada", "2026-01-21");

    let foreign_cycle = make(
        &db,
        "cycles",
        Some(&other),
        json!({"name":"Sprint externo","start_date":"2026-02-01","end_date":"2026-02-14"}),
    );
    assert!(product::save(
        &db,
        "tasks",
        None,
        Some(p.clone()),
        json!({"title":"Ciclo ajeno","cycle_id":foreign_cycle}),
    )
    .is_err());
    let task = make(&db, "tasks", Some(&p), json!({"title":"Tarea"}));
    assert!(product::save(
        &db,
        "tasks",
        Some(task.clone()),
        Some(p.clone()),
        json!({"cycle_id":foreign_cycle}),
    )
    .is_err());
    let snapshot = product::snapshot(&db).unwrap();
    let row = snapshot["cycles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == foreign_cycle)
        .unwrap();
    assert_eq!(row["project_id"], other);
    let tasks = snapshot["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 1);
    assert!(tasks[0]["cycle_id"].is_null());
}

#[test]
fn cycle_task_assignment_unassignment_and_cycle_deletion() {
    let dir = Test::new();
    let db = dir.db();
    let (w, p) = setup(&db);
    let other = make(
        &db,
        "projects",
        Some(&w),
        json!({"name":"Other","prefix":"OTH"}),
    );
    let cycle = make(
        &db,
        "cycles",
        Some(&p),
        json!({"name":"Sprint","start_date":"2026-01-01","end_date":"2026-01-14"}),
    );
    let foreign_cycle = make(
        &db,
        "cycles",
        Some(&other),
        json!({"name":"Otro sprint","start_date":"2026-02-01","end_date":"2026-02-14"}),
    );
    let task = make(&db, "tasks", Some(&p), json!({"title":"Planificada"}));

    product::save(
        &db,
        "tasks",
        Some(task.clone()),
        Some(p.clone()),
        json!({"cycle_id": cycle}),
    )
    .unwrap();
    let snapshot = product::snapshot(&db).unwrap();
    let row = snapshot["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == task)
        .unwrap();
    assert_eq!(row["cycle_id"], cycle);

    assert!(product::save(
        &db,
        "tasks",
        Some(task.clone()),
        Some(p.clone()),
        json!({"cycle_id": foreign_cycle}),
    )
    .is_err());
    let snapshot = product::snapshot(&db).unwrap();
    let row = snapshot["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == task)
        .unwrap();
    assert_eq!(row["cycle_id"], cycle);

    product::save(
        &db,
        "tasks",
        Some(task.clone()),
        Some(p.clone()),
        json!({"cycle_id": null}),
    )
    .unwrap();
    let snapshot = product::snapshot(&db).unwrap();
    let row = snapshot["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == task)
        .unwrap();
    assert!(row["cycle_id"].is_null());

    product::save(
        &db,
        "tasks",
        Some(task.clone()),
        Some(p.clone()),
        json!({"cycle_id": cycle}),
    )
    .unwrap();
    product::remove(&db, "cycles", &cycle).unwrap();
    let snapshot = product::snapshot(&db).unwrap();
    let cycles = snapshot["cycles"].as_array().unwrap();
    assert!(cycles.iter().all(|row| row["id"] != cycle));
    assert!(cycles.iter().any(|row| row["id"] == foreign_cycle));
    let row = snapshot["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == task)
        .unwrap();
    assert_eq!(row["id"], task);
    assert!(row["cycle_id"].is_null());
}

#[test]
fn active_cycles_cannot_overlap_within_project() {
    let dir = Test::new();
    let db = dir.db();
    let (w, p) = setup(&db);
    let other = make(
        &db,
        "projects",
        Some(&w),
        json!({"name":"Other","prefix":"OTH"}),
    );
    let active = make(
        &db,
        "cycles",
        Some(&p),
        json!({"name":"Sprint 1","start_date":"2026-01-01","end_date":"2026-01-14","status":"active"}),
    );

    // Overlapping and boundary-touching active cycles are rejected on create.
    assert!(product::save(
        &db,
        "cycles",
        None,
        Some(p.clone()),
        json!({"name":"Overlap","start_date":"2026-01-10","end_date":"2026-01-20","status":"active"}),
    )
    .is_err());
    assert!(product::save(
        &db,
        "cycles",
        None,
        Some(p.clone()),
        json!({"name":"Boundary","start_date":"2026-01-14","end_date":"2026-01-21","status":"active"}),
    )
    .is_err());

    // Planned cycles and active cycles in other projects may overlap.
    let planned = make(
        &db,
        "cycles",
        Some(&p),
        json!({"name":"Planned","start_date":"2026-01-10","end_date":"2026-01-20","status":"planned"}),
    );
    let other_active = make(
        &db,
        "cycles",
        Some(&other),
        json!({"name":"Other sprint","start_date":"2026-01-01","end_date":"2026-01-14","status":"active"}),
    );
    assert_eq!(
        product::snapshot(&db).unwrap()["cycles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == other_active)
            .unwrap()["status"],
        "active"
    );

    // Adjacent active cycles are allowed, and an active cycle does not conflict with itself.
    let second = make(
        &db,
        "cycles",
        Some(&p),
        json!({"name":"Sprint 2","start_date":"2026-01-15","end_date":"2026-01-28","status":"active"}),
    );
    product::save(
        &db,
        "cycles",
        Some(second.clone()),
        Some(p.clone()),
        json!({"status":"active"}),
    )
    .unwrap();

    // Updating an active cycle or promoting a planned one into an overlap is rejected.
    assert!(product::save(
        &db,
        "cycles",
        Some(second.clone()),
        Some(p.clone()),
        json!({"start_date":"2026-01-14"}),
    )
    .is_err());
    assert!(product::save(
        &db,
        "cycles",
        Some(planned.clone()),
        Some(p.clone()),
        json!({"status":"active"}),
    )
    .is_err());

    // Completed cycles may overlap active cycles, and finishing an active cycle frees its range.
    product::save(
        &db,
        "cycles",
        Some(planned),
        Some(p.clone()),
        json!({"status":"completed","start_date":"2026-01-10","end_date":"2026-01-20"}),
    )
    .unwrap();
    product::save(
        &db,
        "cycles",
        Some(active),
        Some(p.clone()),
        json!({"status":"completed"}),
    )
    .unwrap();
    let replacement = make(
        &db,
        "cycles",
        Some(&p),
        json!({"name":"Replacement","start_date":"2026-01-01","end_date":"2026-01-14","status":"active"}),
    );
    let snapshot = product::snapshot(&db).unwrap();
    assert_eq!(
        snapshot["cycles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == replacement)
            .unwrap()["status"],
        "active"
    );
}

#[test]
fn close_cycle_moves_unfinished_tasks_to_target_or_backlog_and_logs_activity() {
    let dir = Test::new();
    let db = dir.db();
    let (_w, p) = setup(&db);
    let source = make(
        &db,
        "cycles",
        Some(&p),
        json!({"name":"Sprint 2","start_date":"2026-01-15","end_date":"2026-01-28","status":"active"}),
    );
    let target = make(
        &db,
        "cycles",
        Some(&p),
        json!({"name":"Sprint 3","start_date":"2026-01-29","end_date":"2026-02-11","status":"planned"}),
    );
    let pending = make(
        &db,
        "tasks",
        Some(&p),
        json!({"title":"Pending","cycle_id":source,"status":"pending"}),
    );
    let in_progress = make(
        &db,
        "tasks",
        Some(&p),
        json!({"title":"In progress","cycle_id":source,"status":"in_progress"}),
    );
    let review = make(
        &db,
        "tasks",
        Some(&p),
        json!({"title":"Review","cycle_id":source,"status":"review"}),
    );
    let done = make(
        &db,
        "tasks",
        Some(&p),
        json!({"title":"Done","cycle_id":source,"status":"completed"}),
    );
    let cancelled = make(
        &db,
        "tasks",
        Some(&p),
        json!({"title":"Cancelled","cycle_id":source,"status":"cancelled"}),
    );
    let unrelated = make(
        &db,
        "tasks",
        Some(&p),
        json!({"title":"Backlog task","status":"pending"}),
    );

    let moved = product::close_cycle(&db, &source, Some(target.clone())).unwrap();
    assert_eq!(moved, 3);
    let snapshot = product::snapshot(&db).unwrap();
    let cycles = snapshot["cycles"].as_array().unwrap();
    assert_eq!(
        cycles.iter().find(|row| row["id"] == source).unwrap()["status"],
        "completed"
    );
    assert_eq!(
        cycles.iter().find(|row| row["id"] == target).unwrap()["status"],
        "planned"
    );
    let task = |id: &str| {
        snapshot["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(task(&pending)["cycle_id"], target);
    assert_eq!(task(&in_progress)["cycle_id"], target);
    assert_eq!(task(&review)["cycle_id"], target);
    assert_eq!(task(&done)["cycle_id"], source);
    assert_eq!(task(&cancelled)["cycle_id"], source);
    assert!(task(&unrelated)["cycle_id"].is_null());

    let activity = snapshot["task_activity"].as_array().unwrap();
    for id in [&pending, &in_progress, &review] {
        let entry = activity
            .iter()
            .find(|row| row["task_id"] == id.as_str() && row["event_type"] == "cycle_changed")
            .unwrap();
        assert!(entry["summary"].as_str().unwrap().contains("Sprint 3"));
        assert!(entry["summary"].as_str().unwrap().contains("Sprint 2"));
        assert!(entry["meta"]
            .as_str()
            .unwrap()
            .contains("\"reason\":\"cycle_closed\""));
    }
    assert!(activity
        .iter()
        .all(|row| !(row["task_id"] == done.as_str() && row["event_type"] == "cycle_changed")));
    assert!(
        activity
            .iter()
            .all(|row| !(row["task_id"] == cancelled.as_str()
                && row["event_type"] == "cycle_changed"))
    );
    let logs = snapshot["activity_logs"].as_array().unwrap();
    assert!(logs.iter().any(|row| row["entity_type"] == "cycles"
        && row["entity_id"] == source
        && row["action"] == "completed"));
    assert_eq!(
        logs.iter()
            .filter(|row| row["entity_type"] == "tasks" && row["action"] == "moved")
            .count(),
        3
    );

    // Closing without a destination moves incomplete tasks to the backlog.
    let backlog_source = make(
        &db,
        "cycles",
        Some(&p),
        json!({"name":"Sprint 4","start_date":"2026-02-12","end_date":"2026-02-25","status":"active"}),
    );
    let open = make(
        &db,
        "tasks",
        Some(&p),
        json!({"title":"Open","cycle_id":backlog_source,"status":"testing"}),
    );
    let kept = make(
        &db,
        "tasks",
        Some(&p),
        json!({"title":"Kept","cycle_id":backlog_source,"status":"completed"}),
    );
    assert_eq!(product::close_cycle(&db, &backlog_source, None).unwrap(), 1);
    let snapshot = product::snapshot(&db).unwrap();
    let task = |id: &str| {
        snapshot["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == id)
            .unwrap()
            .clone()
    };
    assert!(task(&open)["cycle_id"].is_null());
    assert_eq!(task(&kept)["cycle_id"], backlog_source);
    assert_eq!(
        snapshot["cycles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == backlog_source)
            .unwrap()["status"],
        "completed"
    );
    let backlog_activity = snapshot["task_activity"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["task_id"] == open.as_str() && row["event_type"] == "cycle_changed")
        .unwrap();
    assert!(backlog_activity["summary"]
        .as_str()
        .unwrap()
        .contains("backlog"));
}

#[test]
fn close_cycle_rejects_invalid_source_and_destinations_atomically() {
    let dir = Test::new();
    let db = dir.db();
    let (w, p) = setup(&db);
    let other = make(
        &db,
        "projects",
        Some(&w),
        json!({"name":"Other","prefix":"OTH"}),
    );
    let source = make(
        &db,
        "cycles",
        Some(&p),
        json!({"name":"Sprint 2","start_date":"2026-03-01","end_date":"2026-03-14","status":"active"}),
    );
    let target = make(
        &db,
        "cycles",
        Some(&p),
        json!({"name":"Sprint 3","start_date":"2026-03-15","end_date":"2026-03-28","status":"planned"}),
    );
    let completed_target = make(
        &db,
        "cycles",
        Some(&p),
        json!({"name":"Sprint 1","start_date":"2026-02-01","end_date":"2026-02-14","status":"completed"}),
    );
    let foreign_target = make(
        &db,
        "cycles",
        Some(&other),
        json!({"name":"Other sprint","start_date":"2026-03-15","end_date":"2026-03-28","status":"active"}),
    );
    let task = make(
        &db,
        "tasks",
        Some(&p),
        json!({"title":"Open","cycle_id":source,"status":"in_progress"}),
    );

    assert!(product::close_cycle(&db, &source, Some(source.clone())).is_err());
    assert!(product::close_cycle(&db, &source, Some(completed_target)).is_err());
    assert!(product::close_cycle(&db, &source, Some(foreign_target)).is_err());
    assert!(product::close_cycle(&db, &source, Some(uuid::Uuid::new_v4().to_string())).is_err());
    assert!(product::close_cycle(&db, &source, Some("not-a-uuid".into())).is_err());
    assert!(product::close_cycle(&db, "not-a-uuid", None).is_err());
    assert!(product::close_cycle(&db, &uuid::Uuid::new_v4().to_string(), None).is_err());

    let before = product::snapshot(&db).unwrap();
    assert_eq!(
        before["cycles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == source)
            .unwrap()["status"],
        "active"
    );
    assert_eq!(
        before["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == task)
            .unwrap()["cycle_id"],
        source
    );

    product::close_cycle(&db, &source, Some(target.clone())).unwrap();
    assert!(product::close_cycle(&db, &source, Some(target)).is_err());
    assert!(product::close_cycle(&db, &source, None).is_err());
}
