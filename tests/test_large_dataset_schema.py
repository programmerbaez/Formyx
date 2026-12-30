"""Validate migration 015 indexes and preservation of existing data."""
import sqlite3
import unittest
from pathlib import Path

MIGRATIONS = Path(__file__).resolve().parents[1] / "src-tauri/migrations"


def migrations_until(version):
    paths = sorted(MIGRATIONS.glob("*.sql"), key=lambda p: int(p.name[:3]))
    return [p for p in paths if int(p.name[:3]) <= version]


class LargeDatasetSchema(unittest.TestCase):
    INDEXES = {
        "task_activity_project_date",
        "tasks_project_position",
        "tasks_project_updated",
        "tasks_project_completed",
        "tasks_updated",
        "task_activity_created",
        "activity_logs_created",
        "github_commits_date",
    }

    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys=ON")
        self.db.execute("PRAGMA trusted_schema=OFF")
        for path in migrations_until(14):
            self.db.executescript(path.read_text())
        self.db.executescript("""
            INSERT INTO workspaces(id,name) VALUES ('w','Workspace');
            INSERT INTO projects(id,workspace_id,name,prefix) VALUES ('p','w','Project','PRO');
            INSERT INTO project_sequences(project_id) VALUES ('p');
            INSERT INTO tasks(id,project_id,number,title) VALUES ('t','p',1,'Existing');
            INSERT INTO task_activity(id,task_id,project_id,event_type,summary) VALUES ('a','t','p','updated','Existing');
            INSERT INTO activity_logs(id,workspace_id,entity_type,entity_id,action) VALUES ('l','w','task','t','updated');
        """)
        self.db.executescript((MIGRATIONS / "015_large_dataset_indexes.sql").read_text())

    def tearDown(self):
        self.db.close()

    def test_migration_creates_expected_indexes(self):
        names = {
            row[0]
            for row in self.db.execute(
                "SELECT name FROM sqlite_master WHERE type='index' AND name NOT LIKE 'sqlite_%'"
            )
        }
        self.assertTrue(self.INDEXES <= names)

    def test_migration_preserves_existing_rows(self):
        self.assertEqual(self.db.execute("SELECT title FROM tasks WHERE id='t'").fetchone(), ("Existing",))
        self.assertEqual(self.db.execute("SELECT summary FROM task_activity WHERE id='a'").fetchone(), ("Existing",))
        self.assertEqual(self.db.execute("SELECT action FROM activity_logs WHERE id='l'").fetchone(), ("updated",))


if __name__ == "__main__":
    unittest.main()
