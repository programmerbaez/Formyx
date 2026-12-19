ALTER TABLE team_sync ADD COLUMN base_snapshot TEXT;
ALTER TABLE team_sync ADD COLUMN share_analysis INTEGER NOT NULL DEFAULT 0 CHECK(share_analysis IN (0,1));
ALTER TABLE team_sync ADD COLUMN conflict_details TEXT;
CREATE TABLE team_history (
 project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
 sha TEXT NOT NULL,
 actor TEXT NOT NULL,
 occurred_at TEXT NOT NULL,
 message TEXT NOT NULL,
 PRIMARY KEY(project_id,sha)
);
CREATE INDEX team_history_date ON team_history(project_id,occurred_at DESC);
