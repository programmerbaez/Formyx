-- Existing checklist entries remain ordinary work items.
ALTER TABLE task_checklist_items ADD COLUMN item_type TEXT NOT NULL DEFAULT 'item'
 CHECK(item_type IN ('item','criterion'));

DROP TRIGGER task_checklist_updated;
CREATE TRIGGER task_checklist_updated AFTER UPDATE OF title,completed,position,item_type ON task_checklist_items BEGIN
 UPDATE task_checklist_items SET updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=NEW.id;
END;
