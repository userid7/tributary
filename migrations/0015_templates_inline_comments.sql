-- Writing extras (SPEC "Writing extras"): page templates and comments on selected text.
-- pages.template marks a page as a template for New page. comments.anchor is JSON
-- {quote, prefix, suffix} on a top-level comment; resolved_at and resolved_by close it.
ALTER TABLE pages ADD COLUMN template INTEGER NOT NULL DEFAULT 0;
ALTER TABLE comments ADD COLUMN anchor TEXT;
ALTER TABLE comments ADD COLUMN resolved_at INTEGER;
ALTER TABLE comments ADD COLUMN resolved_by INTEGER REFERENCES users(id);
CREATE INDEX pages_template ON pages(space_id) WHERE template = 1 AND deleted_at IS NULL;
