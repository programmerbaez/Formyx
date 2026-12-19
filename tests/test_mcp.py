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
        migrations = sorted((ROOT / "src-tauri/migrations").glob("*.sql"))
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

if __name__ == "__main__":
    unittest.main()
