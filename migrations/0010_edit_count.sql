-- Collapsed edit rows keep how many saves they cover and the first version (SPEC section 11).
ALTER TABLE notifications ADD COLUMN edit_count INTEGER NOT NULL DEFAULT 1;
ALTER TABLE notifications ADD COLUMN from_version INTEGER;
