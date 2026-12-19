use devflow_lib::{database::Database,product};
use serde_json::{json,Value};
use std::path::PathBuf;
struct Test(PathBuf);
impl Test {fn new()->Self{Self(std::env::temp_dir().join(format!("devflow-product-{}",uuid::Uuid::new_v4())))} fn db(&self)->Database{Database::open(&self.0.join("db.sqlite3")).unwrap()}}
impl Drop for Test {fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
fn make(db:&Database,table:&str,parent:Option<&str>,values:Value)->String{product::save(db,table,None,parent.map(str::to_owned),values).unwrap()}
fn setup(db:&Database)->(String,String){let w=make(db,"workspaces",None,json!({"name":"Team"}));let p=make(db,"projects",Some(&w),json!({"name":"App","prefix":"DEV"}));(w,p)}
#[test]fn task_labels_and_automation_are_atomic(){let dir=Test::new();let db=dir.db();let (w,p)=setup(&db);let other=make(&db,"projects",Some(&w),json!({"name":"Other","prefix":"OTH"}));let l=make(&db,"labels",Some(&other),json!({"name":"Other label"}));assert!(product::save_with_labels(&db,"tasks",None,Some(p.clone()),json!({"title":"Invalid"}),Some(vec![l])).is_err());let rule=make(&db,"rules",Some(&p),json!({"name":"Review urgency","trigger_status":"review","action_priority":"urgent"}));let task=make(&db,"tasks",Some(&p),json!({"title":"Task"}));product::move_task(&db,&task,"review",None).unwrap();let s=product::snapshot(&db).unwrap();let t=&s["tasks"][0];assert_eq!(t["number"],1);assert_eq!(t["priority"],"urgent");assert_eq!(s["rules"][0]["id"],rule);}
#[test]fn cycle_scope_and_document_hierarchy(){let dir=Test::new();let db=dir.db();let (w,p)=setup(&db);let other=make(&db,"projects",Some(&w),json!({"name":"Other","prefix":"OTH"}));let cycle=make(&db,"cycles",Some(&other),json!({"name":"Sprint","start_date":"2026-01-01","end_date":"2026-01-14"}));assert!(product::save(&db,"tasks",None,Some(p.clone()),json!({"title":"Wrong cycle","cycle_id":cycle})).is_err());let root=make(&db,"documents",Some(&p),json!({"title":"Root"}));let child=make(&db,"documents",Some(&p),json!({"title":"Child","parent_id":root}));assert!(product::save(&db,"documents",Some(root),None,json!({"parent_id":child})).is_err());}
#[test]fn move_and_restore(){let dir=Test::new();let db=dir.db();let (_,p)=setup(&db);let a=make(&db,"tasks",Some(&p),json!({"title":"A"}));let b=make(&db,"tasks",Some(&p),json!({"title":"B"}));product::move_task(&db,&b,"backlog",Some(a.clone())).unwrap();assert_eq!(product::snapshot(&db).unwrap()["tasks"][0]["id"],b);let backup=product::backup(&db).unwrap();product::remove(&db,"tasks",&a).unwrap();product::restore(&db,&backup).unwrap();assert_eq!(product::snapshot(&db).unwrap()["tasks"].as_array().unwrap().len(),2);assert!(product::restore(&db,"../db.sqlite3").is_err());}
#[test]fn portable_workspace_roundtrip(){let dir=Test::new();let db=dir.db();let (w,p)=setup(&db);let cycle=make(&db,"cycles",Some(&p),json!({"name":"Sprint","start_date":"2026-01-01","end_date":"2026-01-14"}));let label=make(&db,"labels",Some(&p),json!({"name":"Bug"}));let root=make(&db,"documents",Some(&p),json!({"title":"Root"}));make(&db,"documents",Some(&p),json!({"title":"Child","parent_id":root}));let task=make(&db,"tasks",Some(&p),json!({"title":"Task","cycle_id":cycle}));product::set_labels(&db,&task,vec![label]).unwrap();let file=product::export_workspace(&db,&w).unwrap();let source=std::fs::read_to_string(file).unwrap();let new=product::import_workspace(&db,&source).unwrap();assert_ne!(new,w);let s=product::snapshot(&db).unwrap();assert_eq!(s["workspaces"].as_array().unwrap().len(),2);assert_eq!(s["tasks"].as_array().unwrap().len(),2);assert_eq!(s["task_labels"].as_array().unwrap().len(),2);assert_eq!(s["documents"].as_array().unwrap().len(),4);assert!(product::import_workspace(&db,"{}").is_err());}
#[test]fn import_issue_is_idempotent(){let dir=Test::new();let db=dir.db();let (_,p)=setup(&db);db.with_connection(|c|{c.execute("INSERT INTO github_cache(id,project_id,kind,remote_key,title,state) VALUES ('g',?1,'issues','owner/repo:1','Issue','open')",[&p])?;Ok(())}).unwrap();let id=product::import_issue(&db,&p,"owner/repo:1").unwrap();assert_eq!(product::import_issue(&db,&p,"owner/repo:1").unwrap(),id);db.with_connection(|c|{c.execute("UPDATE github_cache SET title='Updated',state='closed' WHERE id='g'",[])?;Ok(())}).unwrap();product::refresh_issue(&db,&p,"owner/repo:1").unwrap();let s=product::snapshot(&db).unwrap();assert_eq!(s["tasks"][0]["status"],"completed");assert_eq!(s["tasks"][0]["title"],"Updated");}
#[test]fn unknown_entities_and_sql_injection_are_rejected(){let dir=Test::new();let db=dir.db();assert!(product::save(&db,"workspaces; DROP TABLE tasks;",None,None,json!({"name":"x"})).is_err());let w=make(&db,"workspaces",None,json!({"name":"' OR 1=1; --"}));assert!(product::save(&db,"workspaces",Some(w),None,json!({"invalid_column":"x"})).is_err());assert!(product::snapshot(&db).is_ok());}
#[test]fn github_sync_preferences_validate(){let dir=Test::new();let db=dir.db();product::setting(&db,"github_auto_sync","periodic").unwrap();product::setting(&db,"github_sync_interval_minutes","30").unwrap();assert!(product::setting(&db,"github_sync_interval_minutes","1").is_err());let snapshot=product::snapshot(&db).unwrap();assert_eq!(snapshot["settings"]["github_auto_sync"],"periodic");assert_eq!(snapshot["settings"]["github_sync_interval_minutes"],"30");}

#[test]
fn commit_panel_preferences_are_scoped_validated_and_persisted() {
    let dir = Test::new();
    let db = dir.db();
    let (w, p) = setup(&db);
    let other = make(&db, "projects", Some(&w), json!({"name":"Other","prefix":"OTH"}));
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
    assert!(product::setting(&db, &format!("commits_open_{}", uuid::Uuid::new_v4()), "true").is_err());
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
            ChecklistEntry { id: None, title: "Implementar".into(), completed: true, item_type: "item".into() },
            ChecklistEntry { id: None, title: "Pruebas aprobadas".into(), completed: false, item_type: "criterion".into() },
        ],
    };
    let task = product::save_with_checklist(&db, "tasks", None, Some(p.clone()), json!({"title":"Build"}), None, Some(input)).unwrap();
    let snapshot = product::snapshot(&db).unwrap();
    let saved = snapshot["task_checklist_items"].as_array().unwrap();
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0]["completed"], 1);
    assert_eq!(saved[1]["item_type"], "criterion");
    let before: Vec<ChecklistEntry> = saved.iter().map(|row| ChecklistEntry {
        id: Some(row["id"].as_str().unwrap().into()),
        title: row["title"].as_str().unwrap().into(),
        completed: row["completed"] == 1,
        item_type: row["item_type"].as_str().unwrap().into(),
    }).collect();
    let mut after = before.clone();
    after[1].completed = true;
    let bad_scope = product::save_with_checklist(&db, "tasks", Some(task.clone()), Some(w.clone()), json!({"title":"Bad scope"}), None,
        Some(ChecklistChange {before: before.clone(), after: after.clone()}));
    assert!(bad_scope.is_err());
    product::save_with_checklist(&db, "tasks", Some(task.clone()), Some(p.clone()), json!({"title":"Build"}), None,
        Some(ChecklistChange {before: before.clone(), after: after.clone()})).unwrap();
    // A stale editor must not undo the newly completed criterion or modify the task title.
    assert!(product::save_with_checklist(&db, "tasks", Some(task.clone()), Some(p.clone()), json!({"title":"Stale title"}), None,
        Some(ChecklistChange {before: before.clone(), after: before.clone()})).is_err());
    let snapshot = product::snapshot(&db).unwrap();
    assert_eq!(snapshot["tasks"][0]["title"], "Build");
    assert_eq!(snapshot["task_checklist_items"][1]["completed"], 1);

    // A malformed new item rolls back the task creation and its allocated sequence.
    assert!(product::save_with_checklist(&db, "tasks", None, Some(p.clone()), json!({"title":"Invalid"}), None,
        Some(ChecklistChange {before: vec![], after: vec![ChecklistEntry {id: None,title:"Wrong".into(),completed:false,item_type:"unknown".into()}]})).is_err());
    assert_eq!(product::snapshot(&db).unwrap()["tasks"].as_array().unwrap().len(), 1);

    // Copy and workspace exchange retain the classification and completion.
    let copy = product::duplicate_project(&db, &p).unwrap();
    let snapshot = product::snapshot(&db).unwrap();
    assert!(snapshot["task_checklist_items"].as_array().unwrap().iter().any(|r| r["project_id"]==copy && r["item_type"]=="criterion" && r["completed"]==1));
    let file = product::export_workspace(&db, &w).unwrap();
    let content = std::fs::read_to_string(file).unwrap();
    product::import_workspace(&db, &content).unwrap();
    let snapshot = product::snapshot(&db).unwrap();
    assert_eq!(snapshot["task_checklist_items"].as_array().unwrap().iter().filter(|r|r["item_type"]=="criterion").count(),4);
    // Deleting a single entry leaves the other intact and records activity.
    let mut remaining = after.clone();
    remaining.remove(0);
    product::save_with_checklist(&db, "tasks", Some(task.clone()), Some(p.clone()), json!({"title":"Build"}), None,
        Some(ChecklistChange {before: after, after: remaining})).unwrap();
    let snapshot = product::snapshot(&db).unwrap();
    assert_eq!(snapshot["task_checklist_items"].as_array().unwrap().iter().filter(|r| r["task_id"]==task).count(),1);
    assert!(snapshot["task_activity"].as_array().unwrap().iter().any(|r| r["task_id"]==task && r["event_type"]=="checklist_removed"));
}
