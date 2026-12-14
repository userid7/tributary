CREATE TABLE users (
  id INTEGER PRIMARY KEY,
  username TEXT NOT NULL UNIQUE,
  display_name TEXT NOT NULL,
  email TEXT,
  password_hash TEXT NOT NULL,
  is_site_admin INTEGER NOT NULL DEFAULT 0,
  email_notifications INTEGER NOT NULL DEFAULT 1,
  failed_logins INTEGER NOT NULL DEFAULT 0,
  locked_until INTEGER,
  must_change_password INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL,
  deactivated_at INTEGER
);

CREATE TABLE groups (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  deleted_at INTEGER
);
CREATE UNIQUE INDEX groups_name ON groups(name COLLATE NOCASE) WHERE deleted_at IS NULL;

CREATE TABLE group_members (
  group_id INTEGER NOT NULL REFERENCES groups(id),
  user_id  INTEGER NOT NULL REFERENCES users(id),
  PRIMARY KEY (group_id, user_id)
);

CREATE TABLE spaces (
  id INTEGER PRIMARY KEY,
  key TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  deleted_at INTEGER
);

CREATE TABLE space_roles (
  space_id INTEGER NOT NULL REFERENCES spaces(id),
  user_id  INTEGER REFERENCES users(id),
  group_id INTEGER REFERENCES groups(id),
  role TEXT NOT NULL CHECK (role IN ('viewer','editor','admin')),
  CHECK ((user_id IS NULL) <> (group_id IS NULL))
);
CREATE UNIQUE INDEX space_roles_user  ON space_roles(space_id, user_id)  WHERE user_id  IS NOT NULL;
CREATE UNIQUE INDEX space_roles_group ON space_roles(space_id, group_id) WHERE group_id IS NOT NULL;

CREATE TABLE pages (
  id INTEGER PRIMARY KEY,
  space_id INTEGER NOT NULL REFERENCES spaces(id),
  parent_id INTEGER REFERENCES pages(id),
  position INTEGER NOT NULL DEFAULT 0,
  slug TEXT NOT NULL,
  title TEXT NOT NULL,
  body TEXT NOT NULL,
  version INTEGER NOT NULL,
  created_by INTEGER NOT NULL REFERENCES users(id),
  created_at INTEGER NOT NULL,
  updated_by INTEGER NOT NULL REFERENCES users(id),
  updated_via TEXT,
  updated_at INTEGER NOT NULL,
  deleted_at INTEGER,
  deleted_by INTEGER REFERENCES users(id)
);
CREATE INDEX pages_tree    ON pages(space_id, parent_id, position);
CREATE INDEX pages_updated ON pages(updated_at);
CREATE UNIQUE INDEX pages_title ON pages(space_id, title) WHERE deleted_at IS NULL;

CREATE TABLE page_versions (
  page_id INTEGER NOT NULL REFERENCES pages(id),
  version INTEGER NOT NULL,
  title TEXT NOT NULL,
  body_zstd BLOB NOT NULL,
  author_id INTEGER NOT NULL REFERENCES users(id),
  via TEXT,
  summary TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  PRIMARY KEY (page_id, version)
) WITHOUT ROWID;

CREATE TABLE page_links (
  from_page INTEGER NOT NULL REFERENCES pages(id),
  to_page   INTEGER NOT NULL REFERENCES pages(id),
  PRIMARY KEY (from_page, to_page)
) WITHOUT ROWID;
CREATE INDEX page_links_to ON page_links(to_page);

CREATE TABLE attachments (
  id INTEGER PRIMARY KEY,
  page_id INTEGER NOT NULL REFERENCES pages(id),
  sha256 TEXT NOT NULL,
  filename TEXT NOT NULL,
  mime TEXT NOT NULL,
  size INTEGER NOT NULL,
  uploaded_by INTEGER NOT NULL REFERENCES users(id),
  uploaded_via TEXT,
  created_at INTEGER NOT NULL,
  deleted_at INTEGER
);
CREATE INDEX attachments_page ON attachments(page_id);
CREATE INDEX attachments_sha  ON attachments(sha256);

CREATE TABLE comments (
  id INTEGER PRIMARY KEY,
  page_id INTEGER NOT NULL REFERENCES pages(id),
  parent_id INTEGER REFERENCES comments(id),
  author_id INTEGER NOT NULL REFERENCES users(id),
  via TEXT,
  body TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  edited_at INTEGER,
  deleted_at INTEGER
);
CREATE INDEX comments_page ON comments(page_id, created_at);

CREATE TABLE watches (
  user_id INTEGER NOT NULL REFERENCES users(id),
  page_id INTEGER NOT NULL REFERENCES pages(id),
  PRIMARY KEY (user_id, page_id)
) WITHOUT ROWID;

CREATE TABLE notifications (
  id INTEGER PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id),
  kind TEXT NOT NULL CHECK (kind IN ('mention','comment','reply','edit')),
  page_id INTEGER NOT NULL REFERENCES pages(id),
  comment_id INTEGER REFERENCES comments(id),
  version INTEGER,
  actor_id INTEGER NOT NULL REFERENCES users(id),
  actor_via TEXT,
  created_at INTEGER NOT NULL,
  read_at INTEGER,
  emailed_at INTEGER
);
CREATE INDEX notifications_inbox ON notifications(user_id, read_at, created_at);

CREATE TABLE sessions (
  id_hash BLOB PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id),
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
) WITHOUT ROWID;

CREATE TABLE api_tokens (
  id INTEGER PRIMARY KEY,
  hash BLOB NOT NULL UNIQUE,
  user_id INTEGER NOT NULL REFERENCES users(id),
  name TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  last_used_at INTEGER,
  revoked_at INTEGER
);

CREATE TABLE audit_events (
  id INTEGER PRIMARY KEY,
  at INTEGER NOT NULL,
  actor_id INTEGER REFERENCES users(id),
  actor_via TEXT,
  actor_client TEXT,
  action TEXT NOT NULL,
  space_id INTEGER REFERENCES spaces(id),
  target_type TEXT,
  target_id INTEGER,
  detail TEXT NOT NULL DEFAULT '{}',
  ip TEXT
);
CREATE INDEX audit_at    ON audit_events(at);
CREATE INDEX audit_space ON audit_events(space_id, at);
CREATE INDEX audit_actor ON audit_events(actor_id, at);
