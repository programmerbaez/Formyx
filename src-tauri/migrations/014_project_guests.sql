-- Invitados permitidos en el repositorio GitHub original del proyecto,
-- sus permisos migrados a responsables locales y su historial de cambios.
ALTER TABLE members ADD COLUMN github_login TEXT COLLATE NOCASE;
CREATE UNIQUE INDEX members_workspace_login ON members(workspace_id, github_login) WHERE github_login IS NOT NULL;

CREATE TABLE project_guests (
 id TEXT PRIMARY KEY NOT NULL,
 project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
 member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
 login TEXT NOT NULL COLLATE NOCASE CHECK(length(trim(login)) BETWEEN 1 AND 39),
 permission TEXT NOT NULL CHECK(permission IN ('admin','maintain','push','triage','pull')),
 role TEXT NOT NULL CHECK(role IN ('admin','maintainer','developer','tester','viewer')),
 status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('active','removed')),
 source TEXT NOT NULL DEFAULT 'sync' CHECK(source IN ('sync','manual')),
 last_synced_at TEXT,
 created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
 updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
 UNIQUE(project_id, login),
 UNIQUE(project_id, member_id)
);
CREATE INDEX project_guests_project ON project_guests(project_id, status);

CREATE TRIGGER project_guests_updated
AFTER UPDATE OF permission, role, status, login, member_id, source ON project_guests
BEGIN
 UPDATE project_guests SET updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=NEW.id;
END;

CREATE TRIGGER project_guests_scope_insert
BEFORE INSERT ON project_guests
WHEN NOT EXISTS (
  SELECT 1 FROM projects p JOIN members m ON m.workspace_id=p.workspace_id
  WHERE p.id=NEW.project_id AND m.id=NEW.member_id
    AND m.github_login IS NOT NULL AND lower(m.github_login)=lower(NEW.login)
)
BEGIN
 SELECT RAISE(ABORT,'invalid guest scope');
END;

CREATE TRIGGER project_guests_scope_update
BEFORE UPDATE OF project_id, member_id, login ON project_guests
WHEN NOT EXISTS (
  SELECT 1 FROM projects p JOIN members m ON m.workspace_id=p.workspace_id
  WHERE p.id=NEW.project_id AND m.id=NEW.member_id
    AND m.github_login IS NOT NULL AND lower(m.github_login)=lower(NEW.login)
)
BEGIN
 SELECT RAISE(ABORT,'invalid guest scope');
END;

CREATE TABLE project_guest_history (
 id TEXT PRIMARY KEY NOT NULL,
 project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
 guest_id TEXT REFERENCES project_guests(id) ON DELETE SET NULL,
 login TEXT NOT NULL COLLATE NOCASE CHECK(length(trim(login)) BETWEEN 1 AND 39),
 action TEXT NOT NULL CHECK(action IN ('added','updated','removed','restored')),
 previous_permission TEXT CHECK(previous_permission IS NULL OR previous_permission IN ('admin','maintain','push','triage','pull')),
 permission TEXT CHECK(permission IS NULL OR permission IN ('admin','maintain','push','triage','pull')),
 previous_role TEXT CHECK(previous_role IS NULL OR previous_role IN ('admin','maintainer','developer','tester','viewer')),
 role TEXT CHECK(role IS NULL OR role IN ('admin','maintainer','developer','tester','viewer')),
 actor TEXT NOT NULL CHECK(length(trim(actor)) BETWEEN 1 AND 120),
 source TEXT NOT NULL CHECK(source IN ('sync','manual')),
 created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX project_guest_history_project_date ON project_guest_history(project_id, created_at DESC, id DESC);
