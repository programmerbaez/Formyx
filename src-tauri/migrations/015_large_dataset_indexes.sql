-- Indexes for paginated reads and aggregate queries on large databases.
CREATE INDEX IF NOT EXISTS task_activity_project_date
  ON task_activity(project_id, created_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS tasks_project_position
  ON tasks(project_id, position, number, id);
CREATE INDEX IF NOT EXISTS tasks_project_updated
  ON tasks(project_id, updated_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS tasks_project_completed
  ON tasks(project_id, completed_at);
CREATE INDEX IF NOT EXISTS tasks_updated
  ON tasks(updated_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS task_activity_created
  ON task_activity(created_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS activity_logs_created
  ON activity_logs(created_at DESC);
CREATE INDEX IF NOT EXISTS github_commits_date
  ON github_commits(committed_at DESC, created_at DESC);
