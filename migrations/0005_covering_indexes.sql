-- The tree query reads only these columns; covering them stops it loading every page body.
DROP INDEX pages_tree;
CREATE INDEX pages_tree ON pages(space_id, parent_id, position, id, slug, title, deleted_at);
-- Search reads these per matching page; the columns sit after the body, so the table row is slow to reach.
CREATE INDEX pages_live ON pages(id, space_id, deleted_at, updated_at);
