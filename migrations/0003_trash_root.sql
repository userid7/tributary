ALTER TABLE pages ADD COLUMN trash_root_id INTEGER REFERENCES pages(id);
CREATE INDEX pages_trash ON pages(space_id, trash_root_id) WHERE deleted_at IS NOT NULL;
UPDATE pages SET trash_root_id = id WHERE deleted_at IS NOT NULL AND trash_root_id IS NULL;
