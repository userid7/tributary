CREATE VIRTUAL TABLE pages_fts USING fts5(
  title,
  body,
  content='pages',
  content_rowid='id',
  tokenize='unicode61 remove_diacritics 2',
  prefix='2 3'
);

CREATE TRIGGER pages_ai AFTER INSERT ON pages WHEN NEW.deleted_at IS NULL BEGIN
  INSERT INTO pages_fts(rowid, title, body) VALUES (NEW.id, NEW.title, NEW.body);
END;

CREATE TRIGGER pages_ad AFTER DELETE ON pages WHEN OLD.deleted_at IS NULL BEGIN
  INSERT INTO pages_fts(pages_fts, rowid, title, body)
  VALUES ('delete', OLD.id, OLD.title, OLD.body);
END;

CREATE TRIGGER pages_au AFTER UPDATE OF title, body, deleted_at ON pages BEGIN
  INSERT INTO pages_fts(pages_fts, rowid, title, body)
  SELECT 'delete', OLD.id, OLD.title, OLD.body WHERE OLD.deleted_at IS NULL;
  INSERT INTO pages_fts(rowid, title, body)
  SELECT NEW.id, NEW.title, NEW.body WHERE NEW.deleted_at IS NULL;
END;

INSERT INTO pages_fts(rowid, title, body)
SELECT id, title, body FROM pages WHERE deleted_at IS NULL;
