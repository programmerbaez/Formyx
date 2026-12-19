CREATE TABLE team_sync (
 project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
 repository_id INTEGER NOT NULL UNIQUE CHECK(repository_id > 0),
 full_name TEXT NOT NULL,
 enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0,1)),
 base TEXT,
 last_commit TEXT,
 conflict_local TEXT,
 conflict_remote TEXT,
 last_status TEXT NOT NULL DEFAULT 'pending',
 last_error TEXT,
 last_synced_at TEXT
);
CREATE TABLE team_members (
 id TEXT PRIMARY KEY,
 project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
 login TEXT NOT NULL COLLATE NOCASE,
 UNIQUE(project_id,login)
);
-- Older GitHub imports omitted the local task number sequence.
INSERT INTO project_sequences(project_id,next_number)
SELECT p.id,coalesce((SELECT max(t.number)+1 FROM tasks t WHERE t.project_id=p.id),1)
FROM projects p WHERE NOT EXISTS(SELECT 1 FROM project_sequences s WHERE s.project_id=p.id);
