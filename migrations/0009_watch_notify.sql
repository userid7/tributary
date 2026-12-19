-- Watchers of a page, for the edit fan-out and the watcher count on the page view.
-- (page_id, user_id) covers both reads from the index alone; the primary key
-- (user_id, page_id) serves "pages I watch".
CREATE INDEX watches_page ON watches(page_id, user_id);

-- Collapsing edits: "is there an unread edit notification for this person and page?" is one
-- probe, however many unread notifications the person has.
CREATE INDEX notifications_unread_edit ON notifications(user_id, page_id)
  WHERE kind = 'edit' AND read_at IS NULL;
