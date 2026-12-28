"""Validate migration 014 and repository guest constraints without native dependencies."""
import sqlite3
import unittest
from pathlib import Path

MIGRATIONS = Path(__file__).resolve().parents[1] / "src-tauri/migrations"


def migrations_until(version):
    paths = sorted(MIGRATIONS.glob("*.sql"), key=lambda p: int(p.name[:3]))
    return [p for p in paths if int(p.name[:3]) <= version]


class GuestSchema(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.db.execute("PRAGMA foreign_keys=ON")
        self.db.execute("PRAGMA trusted_schema=OFF")
        for path in migrations_until(13):
            self.db.executescript(path.read_text())
        self.db.executescript("""
            INSERT INTO workspaces(id,name) VALUES ('w','Workspace'),('w2','Other');
            INSERT INTO projects(id,workspace_id,name,prefix) VALUES ('p','w','Project','PRO'),('q','w','Other','ALT'),('r','w2','Foreign','FOR');
            INSERT INTO project_sequences(project_id) VALUES ('p'),('q'),('r');
            INSERT INTO members(id,workspace_id,name,role) VALUES ('m','w','Alice','developer'),('m2','w2','Eve','developer');
            INSERT INTO tasks(id,project_id,number,title,assignee_id) VALUES ('t','p',1,'Existing','m');
        """)
        self.db.executescript((MIGRATIONS / "014_project_guests.sql").read_text())

    def tearDown(self):
        self.db.close()

    def test_migration_preserves_members_and_tasks(self):
        self.assertEqual(
            self.db.execute("SELECT name,role,github_login FROM members WHERE id='m'").fetchone(),
            ("Alice", "developer", None),
        )
        self.assertEqual(
            self.db.execute("SELECT title,assignee_id FROM tasks WHERE id='t'").fetchone(),
            ("Existing", "m"),
        )

    def test_member_login_unique_per_workspace_case_insensitive(self):
        self.db.execute("UPDATE members SET github_login='Alice' WHERE id='m'")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO members(id,workspace_id,name,role,github_login) VALUES ('m3','w','Other','developer','alice')"
            )
        self.db.execute(
            "INSERT INTO members(id,workspace_id,name,role,github_login) VALUES ('m4','w2','Other','developer','alice')"
        )

    def test_guest_scope_requires_same_workspace_and_matching_login(self):
        self.db.execute("UPDATE members SET github_login='alice' WHERE id='m'")
        self.db.execute("UPDATE members SET github_login='eve' WHERE id='m2'")
        self.db.execute(
            "INSERT INTO project_guests(id,project_id,member_id,login,permission,role) VALUES ('g1','p','m','alice','push','developer')"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO project_guests(id,project_id,member_id,login,permission,role) VALUES ('g2','p','m2','eve','push','developer')"
            )
        self.db.execute(
            "INSERT INTO members(id,workspace_id,name,role,github_login) VALUES ('m5','w','Bob','developer','bob')"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO project_guests(id,project_id,member_id,login,permission,role) VALUES ('g3','p','m5','other','push','developer')"
            )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO project_guests(id,project_id,member_id,login,permission,role) VALUES ('g4','p','m','alice','push','developer')"
            )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO project_guests(id,project_id,member_id,login,permission,role) VALUES ('g5','q','m','alice','owner','developer')"
            )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO project_guests(id,project_id,member_id,login,permission,role) VALUES ('g6','q','m','alice','push','owner')"
            )

    def test_updated_at_trigger(self):
        self.db.execute("UPDATE members SET github_login='alice' WHERE id='m'")
        self.db.execute(
            "INSERT INTO project_guests(id,project_id,member_id,login,permission,role) VALUES ('g1','p','m','alice','push','developer')"
        )
        self.db.execute("UPDATE project_guests SET updated_at='2000-01-01T00:00:00.000Z' WHERE id='g1'")
        self.db.execute("UPDATE project_guests SET permission='admin', role='admin' WHERE id='g1'")
        updated = self.db.execute("SELECT updated_at FROM project_guests WHERE id='g1'").fetchone()[0]
        self.assertNotEqual(updated, "2000-01-01T00:00:00.000Z")

    def test_history_constraints_and_deletion_rules(self):
        self.db.execute("UPDATE members SET github_login='alice' WHERE id='m'")
        self.db.execute(
            "INSERT INTO project_guests(id,project_id,member_id,login,permission,role) VALUES ('g1','p','m','alice','push','developer')"
        )
        self.db.execute(
            "INSERT INTO project_guest_history(id,project_id,guest_id,login,action,previous_permission,permission,previous_role,role,actor,source) "
            "VALUES ('h1','p','g1','alice','updated','push','admin','developer','admin','octocat','sync')"
        )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO project_guest_history(id,project_id,guest_id,login,action,actor,source) VALUES ('bad','p','g1','alice','invalid','octocat','sync')"
            )
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute(
                "INSERT INTO project_guest_history(id,project_id,guest_id,login,action,actor,source) VALUES ('bad2','p','g1','alice','added','','sync')"
            )
        self.db.execute("DELETE FROM members WHERE id='m'")
        self.assertEqual(self.db.execute("SELECT count(*) FROM project_guests").fetchone()[0], 0)
        self.assertEqual(
            self.db.execute("SELECT guest_id,actor FROM project_guest_history WHERE id='h1'").fetchone(),
            (None, "octocat"),
        )
        self.assertEqual(self.db.execute("SELECT assignee_id FROM tasks WHERE id='t'").fetchone()[0], None)
        self.db.execute(
            "INSERT INTO project_guest_history(id,project_id,guest_id,login,action,actor,source) VALUES ('h2','q',NULL,'bob','added','local','manual')"
        )
        self.db.execute("DELETE FROM projects WHERE id='q'")
        self.assertEqual(
            self.db.execute("SELECT count(*) FROM project_guest_history WHERE project_id='q'").fetchone()[0], 0
        )


if __name__ == "__main__":
    unittest.main()
