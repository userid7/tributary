-- Tickets (SPEC section 17.2): a ticket is a page with work fields.
ALTER TABLE spaces ADD COLUMN tickets_enabled INTEGER NOT NULL DEFAULT 0;
ALTER TABLE spaces ADD COLUMN ticket_prefix TEXT;
ALTER TABLE spaces ADD COLUMN next_ticket INTEGER NOT NULL DEFAULT 1;
CREATE UNIQUE INDEX spaces_ticket_prefix ON spaces(ticket_prefix) WHERE ticket_prefix IS NOT NULL;

ALTER TABLE pages ADD COLUMN kind TEXT NOT NULL DEFAULT 'page' CHECK (kind IN ('page','ticket'));
DROP INDEX pages_title;
CREATE UNIQUE INDEX pages_title ON pages(space_id, title) WHERE deleted_at IS NULL AND kind = 'page';
-- The tree query reads kind too; keep it covered.
DROP INDEX pages_tree;
CREATE INDEX pages_tree ON pages(space_id, parent_id, position, id, slug, title, deleted_at, kind);

CREATE TABLE ticket_statuses (
  id INTEGER PRIMARY KEY,
  space_id INTEGER NOT NULL REFERENCES spaces(id),
  name TEXT NOT NULL,
  category TEXT NOT NULL CHECK (category IN ('todo','in_progress','done')),
  position INTEGER NOT NULL
);
CREATE UNIQUE INDEX ticket_statuses_name ON ticket_statuses(space_id, name COLLATE NOCASE);

CREATE TABLE sprints (
  id INTEGER PRIMARY KEY,
  space_id INTEGER NOT NULL REFERENCES spaces(id),
  name TEXT NOT NULL,
  goal TEXT NOT NULL DEFAULT '',
  starts_on TEXT,
  ends_on TEXT,
  state TEXT NOT NULL DEFAULT 'planned' CHECK (state IN ('planned','active','closed')),
  closed_at INTEGER
);
CREATE UNIQUE INDEX sprints_active ON sprints(space_id) WHERE state = 'active';

CREATE TABLE tickets (
  page_id INTEGER PRIMARY KEY REFERENCES pages(id),
  space_id INTEGER NOT NULL REFERENCES spaces(id),
  number INTEGER NOT NULL,
  type TEXT NOT NULL CHECK (type IN ('task','story','bug','epic','subtask')),
  status_id INTEGER NOT NULL REFERENCES ticket_statuses(id),
  assignee_id INTEGER REFERENCES users(id),
  priority TEXT NOT NULL DEFAULT 'medium' CHECK (priority IN ('lowest','low','medium','high','highest')),
  due TEXT,
  points REAL,
  sprint_id INTEGER REFERENCES sprints(id),
  epic_id INTEGER REFERENCES tickets(page_id),
  rank REAL NOT NULL,
  resolved_at INTEGER,
  external_key TEXT
);
CREATE UNIQUE INDEX tickets_key ON tickets(space_id, number);
CREATE INDEX tickets_board ON tickets(space_id, status_id, rank);
CREATE INDEX tickets_assignee ON tickets(assignee_id, resolved_at);
CREATE INDEX tickets_sprint ON tickets(sprint_id);
CREATE INDEX tickets_epic ON tickets(epic_id);

CREATE TABLE ticket_labels (
  page_id INTEGER NOT NULL REFERENCES tickets(page_id),
  label TEXT NOT NULL,
  PRIMARY KEY (page_id, label)
) WITHOUT ROWID;
CREATE INDEX ticket_labels_label ON ticket_labels(label, page_id);

CREATE TABLE ticket_fields (
  id INTEGER PRIMARY KEY,
  space_id INTEGER NOT NULL REFERENCES spaces(id),
  name TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('text','number','date','select','user')),
  options TEXT NOT NULL DEFAULT '[]',
  position INTEGER NOT NULL
);
CREATE TABLE ticket_field_values (
  page_id INTEGER NOT NULL REFERENCES tickets(page_id),
  field_id INTEGER NOT NULL REFERENCES ticket_fields(id),
  value TEXT NOT NULL,
  PRIMARY KEY (page_id, field_id)
) WITHOUT ROWID;

CREATE TABLE ticket_events (
  id INTEGER PRIMARY KEY,
  page_id INTEGER NOT NULL REFERENCES tickets(page_id),
  at INTEGER NOT NULL,
  actor_id INTEGER REFERENCES users(id),
  actor_via TEXT,
  field TEXT NOT NULL,
  old TEXT,
  new TEXT
);
CREATE INDEX ticket_events_page ON ticket_events(page_id, at);

-- notifications.kind gains 'assigned' and 'status': SQLite cannot change a CHECK, so rebuild the table.
CREATE TABLE notifications_new (
  id INTEGER PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id),
  kind TEXT NOT NULL CHECK (kind IN ('mention','comment','reply','edit','assigned','status')),
  page_id INTEGER NOT NULL REFERENCES pages(id),
  comment_id INTEGER REFERENCES comments(id),
  version INTEGER,
  actor_id INTEGER NOT NULL REFERENCES users(id),
  actor_via TEXT,
  created_at INTEGER NOT NULL,
  read_at INTEGER,
  emailed_at INTEGER,
  edit_count INTEGER NOT NULL DEFAULT 1,
  from_version INTEGER
);
INSERT INTO notifications_new
  (id, user_id, kind, page_id, comment_id, version, actor_id, actor_via, created_at, read_at, emailed_at, edit_count, from_version)
  SELECT id, user_id, kind, page_id, comment_id, version, actor_id, actor_via, created_at, read_at, emailed_at, edit_count, from_version
  FROM notifications;
DROP TABLE notifications;
ALTER TABLE notifications_new RENAME TO notifications;
CREATE INDEX notifications_inbox ON notifications(user_id, read_at, created_at);
CREATE INDEX notifications_unread_edit ON notifications(user_id, page_id)
  WHERE kind = 'edit' AND read_at IS NULL;
