-- The ticket list in rank order walks the statuses of one space by position and reads each
-- column from tickets_board, so it stops after one page instead of sorting every ticket.
CREATE INDEX ticket_statuses_position ON ticket_statuses(space_id, position);
