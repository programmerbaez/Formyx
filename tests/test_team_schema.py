"""Validate migration 009 on an existing database without native dependencies."""
import sqlite3
import unittest
from pathlib import Path

class TeamSchema(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(':memory:')
        self.db.execute("PRAGMA foreign_keys=ON")
        migrations = sorted((Path(__file__).resolve().parents[1] / 'src-tauri/migrations').glob('*.sql'))
        for migration in migrations[:-1]:
            self.db.executescript(migration.read_text())
        self.db.executescript("""
            INSERT INTO workspaces(id,name) VALUES ('w','Workspace');
            INSERT INTO projects(id,workspace_id,name,prefix) VALUES ('p','w','One','ONE'),('q','w','Two','TWO');
            INSERT INTO tasks(id,project_id,number,title) VALUES ('t','p',12,'Existing task');
        """)
        self.db.executescript(migrations[-1].read_text())
    def tearDown(self):
        self.db.close()
    def test_backfills_missing_sequences(self):
        self.assertEqual(self.db.execute("SELECT next_number FROM project_sequences WHERE project_id='p'").fetchone()[0], 13)
        self.assertEqual(self.db.execute("SELECT title FROM tasks WHERE id='t'").fetchone()[0], 'Existing task')
    def test_private_target_unique(self):
        self.db.execute("INSERT INTO team_sync(project_id,repository_id,full_name) VALUES ('p',123,'owner/private')")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("INSERT INTO team_sync(project_id,repository_id,full_name) VALUES ('q',123,'owner/private')")
    def test_team_scope_and_cascade(self):
        self.db.execute("INSERT INTO team_members VALUES ('a','p','alice')")
        self.db.execute("INSERT INTO team_members VALUES ('b','q','alice')")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("INSERT INTO team_members VALUES ('c','p','Alice')")
        self.db.execute("DELETE FROM projects WHERE id='p'")
        self.assertEqual(self.db.execute("SELECT project_id FROM team_members").fetchall(), [('q',)])
    def test_sync_defaults(self):
        self.db.execute("INSERT INTO team_sync(project_id,repository_id,full_name) VALUES ('p',123,'owner/private')")
        self.assertEqual(self.db.execute("SELECT enabled,base,last_status FROM team_sync").fetchone(), (1,None,'pending'))
