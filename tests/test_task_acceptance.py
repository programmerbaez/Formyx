"""Migration 011: preserve old items and enforce checklist ownership/type."""
import sqlite3
import unittest
from pathlib import Path


class TaskAcceptanceSchema(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys=ON")
        migrations = sorted((Path(__file__).resolve().parents[1] / "src-tauri/migrations").glob("*.sql"))
        for migration in migrations[:10]:
            self.db.executescript(migration.read_text())
        self.db.executescript("""
            INSERT INTO workspaces(id,name) VALUES ('w','Workspace');
            INSERT INTO projects(id,workspace_id,name,prefix) VALUES ('p','w','One','ONE'),('q','w','Two','TWO');
            INSERT INTO tasks(id,project_id,number,title) VALUES ('t','p',1,'Existing task'),('other','q',1,'Other task');
            INSERT INTO task_checklist_items(id,task_id,project_id,title,completed,position) VALUES ('i','t','p','Existing item',1,4);
        """)
        self.db.executescript(migrations[10].read_text())

    def tearDown(self):
        self.db.close()

    def test_existing_checklist_survives_with_default_type(self):
        self.assertEqual(self.db.execute("SELECT id,title,completed,position,item_type FROM task_checklist_items").fetchone(),
                         ('i', 'Existing item', 1, 4, 'item'))
        self.assertEqual(self.db.execute("PRAGMA foreign_key_check").fetchall(), [])

    def test_criterion_type_completion_and_timestamp_constraint(self):
        self.db.execute("INSERT INTO task_checklist_items(id,task_id,project_id,title,item_type) VALUES ('c','t','p','Pass tests','criterion')")
        self.db.execute("UPDATE task_checklist_items SET updated_at='2000-01-01' WHERE id='c'")
        self.db.execute("UPDATE task_checklist_items SET item_type='item',completed=1 WHERE id='c'")
        self.assertEqual(self.db.execute("SELECT item_type,completed,updated_at>'2000-01-01' FROM task_checklist_items WHERE id='c'").fetchone(), ('item', 1, 1))
        for value in ['unknown', '']:
            with self.assertRaises(sqlite3.IntegrityError):
                self.db.execute("UPDATE task_checklist_items SET item_type=? WHERE id='c'", (value,))
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("UPDATE task_checklist_items SET completed=2 WHERE id='c'")

    def test_foreign_scope_and_cascade(self):
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("INSERT INTO task_checklist_items(id,task_id,project_id,title,item_type) VALUES ('wrong','t','q','Invalid','criterion')")
        self.db.execute("DELETE FROM tasks WHERE id='t'")
        self.assertEqual(self.db.execute("SELECT count(*) FROM task_checklist_items").fetchone()[0], 0)
