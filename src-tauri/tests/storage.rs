use devflow_lib::{database::Database, services};
use std::path::PathBuf;
struct Sandbox(PathBuf);
impl Sandbox {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!("devflow-test-{}", uuid::Uuid::new_v4())))
    }
    fn path(&self) -> PathBuf {
        self.0.join("test.sqlite3")
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
#[test]
fn persistence_and_sequences() {
    let temp = Sandbox::new();
    let project_id;
    {
        let db = Database::open(&temp.path()).unwrap();
        let info = services::info(&db).unwrap();
        assert_eq!(info.schema_version, devflow_lib::database::SCHEMA_VERSION);
        assert!(info.foreign_keys);
        assert_eq!(info.journal_mode, "wal");
        let w = services::create_workspace(&db, " Development ").unwrap();
        assert_eq!(w.name, "Development");
        let p = services::create_project(&db, &w.id, "DevFlow", "dev").unwrap();
        assert_eq!(p.prefix, "DEV");
        assert!(services::create_project(&db, &w.id, "Duplicado", "DEV").is_err());
        let t = services::create_task(&db, &p.id, "Primera tarea").unwrap();
        assert_eq!(t.number, 1);
        assert_eq!(t.position, 0);
        project_id = p.id;
    }
    let db = Database::open(&temp.path()).unwrap();
    let t = services::create_task(&db, &project_id, "Segunda tarea").unwrap();
    assert_eq!(t.number, 2);
    assert_eq!(t.position, 1);
    let count = db
        .with_connection(|c| {
            Ok(c.query_row("SELECT count(*) FROM activity_logs", [], |r| {
                r.get::<_, i64>(0)
            })?)
        })
        .unwrap();
    assert_eq!(count, 4);
}
#[test]
fn rollback_and_constraints() {
    let temp = Sandbox::new();
    let db = Database::open(&temp.path()).unwrap();
    assert!(services::create_workspace(&db, " ").is_err());
    let w = services::create_workspace(&db, "Local").unwrap();
    let p = services::create_project(&db, &w.id, "App", "APP").unwrap();
    db.with_connection(|c| { c.execute_batch("CREATE TRIGGER fail_task BEFORE INSERT ON tasks BEGIN SELECT RAISE(ABORT,'test'); END;")?; Ok(()) }).unwrap();
    assert!(services::create_task(&db, &p.id, "Fallo").is_err());
    db.with_connection(|c| {
        c.execute_batch("DROP TRIGGER fail_task;")?;
        Ok(())
    })
    .unwrap();
    assert_eq!(
        services::create_task(&db, &p.id, "Correcta")
            .unwrap()
            .number,
        1
    );
    assert!(db.with_connection(|c| { c.execute("INSERT INTO projects(id,workspace_id,name,prefix) VALUES ('x','missing','Test','XX')",[])?; Ok(()) }).is_err());
}
#[test]
fn rejects_unknown_schema_and_corrupt_file() {
    let temp = Sandbox::new();
    {
        let db = Database::open(&temp.path()).unwrap();
        db.with_connection(|c| {
            c.execute("INSERT INTO schema_migrations(version) VALUES (99)", [])?;
            Ok(())
        })
        .unwrap();
    }
    assert!(Database::open(&temp.path()).is_err());
    let conn = rusqlite::Connection::open(temp.path()).unwrap();
    assert_eq!(
        conn.query_row("SELECT max(version) FROM schema_migrations", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        99
    );
    let invalid = temp.0.join("invalid.sqlite3");
    std::fs::write(&invalid, b"not a database").unwrap();
    assert!(Database::open(&invalid).is_err());
    assert_eq!(std::fs::read(invalid).unwrap(), b"not a database");
}
