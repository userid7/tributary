-- Ticket links (SPEC 17.9) and saved list filters (SPEC 17.11).
CREATE TABLE ticket_links (
  id INTEGER PRIMARY KEY,
  from_ticket INTEGER NOT NULL REFERENCES tickets(page_id),
  to_ticket INTEGER NOT NULL REFERENCES tickets(page_id),
  kind TEXT NOT NULL CHECK (kind IN ('blocks','relates','duplicates')),
  created_by INTEGER REFERENCES users(id),
  created_at INTEGER NOT NULL,
  CHECK (from_ticket != to_ticket),
  UNIQUE (from_ticket, to_ticket, kind)
);
CREATE INDEX ticket_links_to ON ticket_links(to_ticket, kind, from_ticket);

CREATE TABLE saved_filters (
  id INTEGER PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id),
  space_id INTEGER NOT NULL REFERENCES spaces(id),
  name TEXT NOT NULL,
  query TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX saved_filters_name ON saved_filters(user_id, space_id, name COLLATE NOCASE);
