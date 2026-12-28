-- Planning actions for MCP (cycles and task-cycle assignment) plus cycle versioning.
ALTER TABLE cycles ADD COLUMN updated_at TEXT;
UPDATE cycles SET updated_at = coalesce(created_at, strftime('%Y-%m-%dT%H:%M:%fZ','now'));
CREATE TRIGGER cycles_updated_insert AFTER INSERT ON cycles BEGIN
 UPDATE cycles SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = NEW.id;
END;
CREATE TRIGGER cycles_updated_fields AFTER UPDATE OF name, description, start_date, end_date, status ON cycles BEGIN
 UPDATE cycles SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = NEW.id;
END;

CREATE TABLE mcp_proposals_new (
 id TEXT PRIMARY KEY,
 project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
 client TEXT NOT NULL,
 action TEXT NOT NULL CHECK(action IN ('create_task','update_task','update_checklist','add_checklist','link_commit','create_cycle','update_cycle','set_task_cycle')),
 payload TEXT NOT NULL,
 status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','approved','rejected')),
 result_id TEXT,
 request_key TEXT,
 created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
 resolved_at TEXT,
 UNIQUE(project_id,request_key)
);
INSERT INTO mcp_proposals_new(id,project_id,client,action,payload,status,result_id,request_key,created_at,resolved_at)
 SELECT id,project_id,client,action,payload,status,result_id,request_key,created_at,resolved_at FROM mcp_proposals;
DROP TABLE mcp_proposals;
ALTER TABLE mcp_proposals_new RENAME TO mcp_proposals;
CREATE INDEX mcp_proposals_project ON mcp_proposals(project_id,status,created_at);

CREATE TABLE mcp_trace_new (
 id TEXT PRIMARY KEY NOT NULL,
 project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
 task_id TEXT,
 action TEXT NOT NULL CHECK(action IN ('create_task','update_task','update_checklist','add_checklist','link_commit','create_cycle','update_cycle','set_task_cycle')),
 mode TEXT NOT NULL CHECK(mode IN ('direct','reviewed')),
 repo TEXT,
 sha TEXT CHECK(sha IS NULL OR (length(sha) IN (40,64) AND sha NOT GLOB '*[^0-9a-f]*')),
 item_id TEXT,
 created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
 CHECK((action='link_commit' AND sha IS NOT NULL AND repo IS NOT NULL) OR (action!='link_commit' AND sha IS NULL AND repo IS NULL)),
 CHECK((action IN ('create_cycle','update_cycle') AND task_id IS NULL) OR (action NOT IN ('create_cycle','update_cycle') AND task_id IS NOT NULL)),
 FOREIGN KEY(task_id,project_id) REFERENCES tasks(id,project_id) ON DELETE CASCADE
);
INSERT INTO mcp_trace_new(id,project_id,task_id,action,mode,repo,sha,item_id,created_at)
 SELECT id,project_id,task_id,action,mode,repo,sha,item_id,created_at FROM mcp_trace;
DROP TABLE mcp_trace;
ALTER TABLE mcp_trace_new RENAME TO mcp_trace;
CREATE INDEX mcp_trace_task ON mcp_trace(project_id,task_id,created_at);
