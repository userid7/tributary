CREATE VIRTUAL TABLE comments_fts USING fts5(
  body,
  content='comments',
  content_rowid='id',
  tokenize='unicode61 remove_diacritics 2',
  prefix='2 3'
);

CREATE TRIGGER comments_ai AFTER INSERT ON comments WHEN NEW.deleted_at IS NULL BEGIN
  INSERT INTO comments_fts(rowid, body) VALUES (NEW.id, NEW.body);
END;

CREATE TRIGGER comments_ad AFTER DELETE ON comments WHEN OLD.deleted_at IS NULL BEGIN
  INSERT INTO comments_fts(comments_fts, rowid, body)
  VALUES ('delete', OLD.id, OLD.body);
END;

CREATE TRIGGER comments_au AFTER UPDATE OF body, deleted_at ON comments BEGIN
  INSERT INTO comments_fts(comments_fts, rowid, body)
  SELECT 'delete', OLD.id, OLD.body WHERE OLD.deleted_at IS NULL;
  INSERT INTO comments_fts(rowid, body)
  SELECT NEW.id, NEW.body WHERE NEW.deleted_at IS NULL;
END;

INSERT INTO comments_fts(rowid, body)
SELECT id, body FROM comments WHERE deleted_at IS NULL;
