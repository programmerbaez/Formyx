"""Independent SQLite migration checks; native MCP is tested separately in Rust."""
import pathlib
import sqlite3
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]


class McpSchemaTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys=ON")
        self.db.execute("PRAGMA trusted_schema=OFF")
        migrations = [p for p in sorted((ROOT / "src-tauri/migrations").glob("*.sql")) if int(p.name[:3]) <= 13]
        for path in migrations[:-1]:
            self.db.executescript(path.read_text())
        self.db.executescript("""
            INSERT INTO workspaces(id,name) VALUES('w','Workspace');
            INSERT INTO projects(id,workspace_id,name,prefix) VALUES('p','w','Project','PRO'),('q','w','Other','ALT');
            INSERT INTO tasks(id,project_id,number,title) VALUES('t','p',1,'Existing'),('u','q',1,'Other');
        """)
        self.db.executescript(migrations[-1].read_text())

    def tearDown(self):
        self.db.close()

    def test_migration_preserves_tasks_and_consent_defaults_off(self):
        self.assertEqual(self.db.execute("SELECT title FROM tasks WHERE id='t'").fetchone(), ("Existing",))
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM mcp_project_access").fetchone(), (0,))
        self.db.execute("INSERT INTO mcp_project_access(project_id) VALUES('p')")
        self.assertEqual(self.db.execute("SELECT enabled,direct_write,remote_enabled,remote_write FROM mcp_project_access").fetchone(), (0, 0, 0, 0))

    def test_direct_request_id_unique_within_project(self):
        self.db.execute("INSERT INTO mcp_proposals(id,project_id,client,action,payload,request_key) VALUES('a','p','client','create_task','{}','request')")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("INSERT INTO mcp_proposals(id,project_id,client,action,payload,request_key) VALUES('b','p','client','create_task','{}','request')")
        self.db.execute("INSERT INTO mcp_proposals(id,project_id,client,action,payload,request_key) VALUES('c','q','client','create_task','{}','request')")

    def test_trace_cross_project_and_invalid_sha_rejected(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("INSERT INTO mcp_trace(id,project_id,task_id,action,mode) VALUES('a','p','u','create_task','direct')")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("INSERT INTO mcp_trace(id,project_id,task_id,action,mode,repo,sha) VALUES('a','p','t','link_commit','direct','owner/repo','wrong')")
        self.db.execute("INSERT INTO mcp_trace(id,project_id,task_id,action,mode,repo,sha) VALUES('b','p','t','link_commit','direct','owner/repo',?)", ("a" * 40,))
        self.db.execute("DELETE FROM tasks WHERE id='t'")
        self.assertEqual(self.db.execute("SELECT COUNT(*) FROM mcp_trace").fetchone(), (0,))

    def test_cycle_actions_and_null_task_trace_rules(self):
        for index, action in enumerate(("create_cycle", "update_cycle", "set_task_cycle")):
            self.db.execute(
                "INSERT INTO mcp_proposals(id,project_id,client,action,payload,request_key) VALUES(?,'p','client',?,'{}',?)",
                (f"proposal-{index}", action, f"request-{index}"),
            )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("INSERT INTO mcp_proposals(id,project_id,client,action,payload) VALUES('invalid','p','client','delete_task','{}')")
        for index, action in enumerate(("create_cycle", "update_cycle")):
            self.db.execute("INSERT INTO mcp_trace(id,project_id,task_id,action,mode) VALUES(?,'p',NULL,?,'direct')", (f"cycle-{index}", action))
        for action in ("set_task_cycle", "create_task"):
            with self.assertRaises(sqlite3.IntegrityError):
                self.db.execute("INSERT INTO mcp_trace(id,project_id,task_id,action,mode) VALUES(?, 'p', NULL, ?, 'direct')", (f"null-{action}", action))
        self.db.execute("INSERT INTO mcp_trace(id,project_id,task_id,action,mode) VALUES('task-cycle','p','t','set_task_cycle','direct')")
        self.db.execute("INSERT INTO cycles(id,project_id,name,start_date,end_date) VALUES('c1','p','Sprint','2027-01-01','2027-01-14')")
        self.assertIsNotNone(self.db.execute("SELECT updated_at FROM cycles WHERE id='c1'").fetchone()[0])
        self.db.execute("UPDATE cycles SET updated_at='2000-01-01T00:00:00.000Z' WHERE id='c1'")
        self.db.execute("UPDATE cycles SET name='Sprint 2' WHERE id='c1'")
        self.assertNotEqual(self.db.execute("SELECT updated_at FROM cycles WHERE id='c1'").fetchone()[0], "2000-01-01T00:00:00.000Z")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("INSERT INTO cycles(id,project_id,name,start_date,end_date) VALUES('c2','p','Bad','2027-01-14','2027-01-01')")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("INSERT INTO cycles(id,project_id,name,start_date,end_date,status) VALUES('c3','p','Bad','2027-01-01','2027-01-14','paused')")

    def test_migration_013_preserves_existing_mcp_rows(self):
        migrations = [p for p in sorted((ROOT / "src-tauri/migrations").glob("*.sql")) if int(p.name[:3]) <= 13]
        legacy = sqlite3.connect(":memory:")
        try:
            legacy.execute("PRAGMA foreign_keys=ON")
            legacy.execute("PRAGMA trusted_schema=OFF")
            for path in migrations[:-1]:
                legacy.executescript(path.read_text())
            legacy.executescript("""
                INSERT INTO workspaces(id,name) VALUES('w','Workspace');
                INSERT INTO projects(id,workspace_id,name,prefix) VALUES('p','w','Project','PRO');
                INSERT INTO tasks(id,project_id,number,title) VALUES('t','p',1,'Existing');
                INSERT INTO mcp_proposals(id,project_id,client,action,payload,request_key,status)
                    VALUES('old','p','client','create_task','{"title":"A"}','old-request','approved');
                INSERT INTO mcp_trace(id,project_id,task_id,action,mode) VALUES('oldtrace','p','t','create_task','direct');
            """)
            legacy.executescript(migrations[-1].read_text())
            self.assertEqual(legacy.execute("SELECT action,payload,status FROM mcp_proposals WHERE id='old'").fetchone(), ("create_task", '{"title":"A"}', "approved"))
            self.assertEqual(legacy.execute("SELECT task_id,action,mode FROM mcp_trace WHERE id='oldtrace'").fetchone(), ("t", "create_task", "direct"))
            legacy.execute("INSERT INTO mcp_trace(id,project_id,task_id,action,mode) VALUES('cycle','p',NULL,'create_cycle','direct')")
            legacy.execute("INSERT INTO mcp_proposals(id,project_id,client,action,payload) VALUES('cycleproposal','p','client','create_cycle','{}')")
            indexes = {row[0] for row in legacy.execute("SELECT name FROM sqlite_master WHERE type='index'")}
            self.assertTrue({"mcp_proposals_project", "mcp_trace_task"} <= indexes)
            self.assertEqual(legacy.execute("SELECT COUNT(*) FROM tasks WHERE id='t'").fetchone(), (1,))
        finally:
            legacy.close()

if __name__ == "__main__":
    unittest.main()
