-- Consent and review queue are local and never exported to team repositories.
CREATE TABLE mcp_project_access (
 project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
 enabled INTEGER NOT NULL DEFAULT 0 CHECK(enabled IN (0,1)),
 direct_write INTEGER NOT NULL DEFAULT 0 CHECK(direct_write IN (0,1)),
 remote_enabled INTEGER NOT NULL DEFAULT 0 CHECK(remote_enabled IN (0,1)),
 remote_write INTEGER NOT NULL DEFAULT 0 CHECK(remote_write IN (0,1))
);
CREATE TABLE mcp_proposals (
 id TEXT PRIMARY KEY,
 project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
 client TEXT NOT NULL,
 action TEXT NOT NULL CHECK(action IN ('create_task','update_task','update_checklist','add_checklist','link_commit')),
 payload TEXT NOT NULL,
 status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending','approved','rejected')),
 result_id TEXT,
 request_key TEXT,
 created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
 resolved_at TEXT,
 UNIQUE(project_id,request_key)
);
CREATE INDEX mcp_proposals_project ON mcp_proposals(project_id,status,created_at);

-- Minimal shared trace: no tokens, client labels, local paths or free-form evidence.
CREATE TABLE mcp_trace (
 id TEXT PRIMARY KEY NOT NULL,
 project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
 task_id TEXT NOT NULL,
 action TEXT NOT NULL CHECK(action IN ('create_task','update_task','update_checklist','add_checklist','link_commit')),
 mode TEXT NOT NULL CHECK(mode IN ('direct','reviewed')),
 repo TEXT,
 sha TEXT CHECK(sha IS NULL OR (length(sha) IN (40,64) AND sha NOT GLOB '*[^0-9a-f]*')),
 item_id TEXT,
 created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
 CHECK((action='link_commit' AND sha IS NOT NULL AND repo IS NOT NULL) OR (action!='link_commit' AND sha IS NULL AND repo IS NULL)),
 FOREIGN KEY(task_id,project_id) REFERENCES tasks(id,project_id) ON DELETE CASCADE
);
CREATE INDEX mcp_trace_task ON mcp_trace(project_id,task_id,created_at);
