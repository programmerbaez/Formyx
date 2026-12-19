"""Validate migrations 009 and 010 on an existing database without native dependencies."""
import sqlite3
import unittest
from pathlib import Path

class TeamSchema(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(':memory:')
        self.db.execute("PRAGMA foreign_keys=ON")
        migrations = sorted((Path(__file__).resolve().parents[1] / 'src-tauri/migrations').glob('*.sql'))
        for migration in migrations[:8]:
            self.db.executescript(migration.read_text())
        self.db.executescript("""
            INSERT INTO workspaces(id,name) VALUES ('w','Workspace');
            INSERT INTO projects(id,workspace_id,name,prefix) VALUES ('p','w','One','ONE'),('q','w','Two','TWO');
            INSERT INTO tasks(id,project_id,number,title) VALUES ('t','p',12,'Existing task');
        """)
        for migration in migrations[8:]:
            self.db.executescript(migration.read_text())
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
    def test_history_is_local_scoped_and_cascades(self):
        self.db.execute("INSERT INTO team_history VALUES ('p','sha','alice','2026-12-19','change')")
        self.db.execute("INSERT INTO team_history VALUES ('q','sha','bob','2026-12-19','other')")
        self.assertEqual(self.db.execute("SELECT actor FROM team_history WHERE project_id='p'").fetchone()[0], 'alice')
        self.db.execute("DELETE FROM projects WHERE id='p'")
        self.assertEqual(self.db.execute("SELECT actor FROM team_history").fetchall(), [('bob',)])
    def test_010_preserves_existing_sync_configuration(self):
        db = sqlite3.connect(':memory:')
        try:
            migrations = sorted((Path(__file__).resolve().parents[1] / 'src-tauri/migrations').glob('*.sql'))
            for migration in migrations[:9]:
                db.executescript(migration.read_text())
            db.executescript("INSERT INTO workspaces(id,name) VALUES ('w','W'); INSERT INTO projects(id,workspace_id,name,prefix) VALUES ('p','w','P','PP'); INSERT INTO team_sync(project_id,repository_id,full_name,base,last_commit) VALUES ('p',123,'owner/private','old-hash','old-sha');")
            db.executescript(migrations[9].read_text())
            self.assertEqual(db.execute("SELECT base,last_commit,share_analysis,base_snapshot FROM team_sync").fetchone(), ('old-hash','old-sha',0,None))
        finally:
            db.close()
    def test_new_sync_is_opt_in_for_analysis(self):
        self.db.execute("INSERT INTO team_sync(project_id,repository_id,full_name) VALUES ('p',123,'owner/private')")
        self.assertEqual(self.db.execute("SELECT share_analysis,base_snapshot,conflict_details FROM team_sync").fetchone(), (0,None,None))
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("UPDATE team_sync SET share_analysis=2")
    def test_sync_defaults(self):
        self.db.execute("INSERT INTO team_sync(project_id,repository_id,full_name) VALUES ('p',123,'owner/private')")
        self.assertEqual(self.db.execute("SELECT enabled,base,last_status FROM team_sync").fetchone(), (1,None,'pending'))
