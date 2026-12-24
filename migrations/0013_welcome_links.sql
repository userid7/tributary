-- One-time sign-in links (SPEC section 13, Sign-in links). Only the sha256 of the token is stored.
-- A new link for a user deletes that user's unused ones; a used row stays as the record.
CREATE TABLE welcome_links (
  id INTEGER PRIMARY KEY,
  token_hash BLOB NOT NULL UNIQUE,
  user_id INTEGER NOT NULL REFERENCES users(id),
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER
);
CREATE INDEX welcome_links_user ON welcome_links(user_id);
