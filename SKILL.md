# Tributary wiki guide for agents

You are connected to a Tributary wiki. You act as the person who made your key, so you see and change exactly what they can. Every edit you make shows your key name next to that person's name, in history, recent changes and notifications.

## Find your way

- Call `list_spaces` first. It lists each space you can use, with its key and your role: viewer, editor or admin.
- A viewer can read and comment, but cannot edit pages. If an edit is refused with a role error, do not retry. Tell the person to ask a space admin for the editor role.

## Comment tools

- `list_comments`: read threaded comments (`parent_id` and `replies`) on a page you can see.
- `add_comment`: add a Markdown comment or one-level reply (`parent_id`) on a page you can see.

## Watch and notification tools

- `watch_page` and `unwatch_page`: follow a page you can see. You already follow pages you create, edit or comment on.
- `list_notifications`: what changed on pages you follow, newest first. Each has a `url` that opens the change. A busy page gives one line, not one per save. You are never told about your own changes.
- `mark_notifications_read`: pass `ids`, or `all: true`, once you have dealt with them.

## Tickets

Some spaces keep tickets (tasks, bugs, stories, epics, subtasks). A ticket is a page with work fields and a key such as `ENG-42`.

- `list_tickets`: filter by status name, category (`open` means not done), assignee (`me` is the person who made your key, `none` is unassigned), type, label, priority, epic, parent or title words. Leave out `space_key` to see your own assigned tickets in every space.
- `read_page` with `ticket: "ENG-42"`: the text and the work fields. It also works with `page_id`.
- `list_ticket_fields`: the statuses, types, priorities and custom fields a space accepts. `list_people`: usernames for `assignee`.
- `create_ticket`: search or list first so you do not duplicate one. Status is a name such as `In progress`, assignee a username or `me`.
- `update_ticket`: pass the `ticket` key and only the fields that change; put fields to empty in `clear`. Moving to a Done status marks the ticket resolved. Change the text with `update_page` or `edit_section` using the ticket's `page_id`.
- `create_sprint`: a planned sprint; start defaults to today and end to two weeks later. `start_sprint`: by name or id; only one sprint is active, so complete the running one first (the error names it). `complete_sprint`: `move_open_to` is `backlog` or the name of a planned sprint; done tickets stay in the sprint. Call `list_sprints` for the names.
- `restore_version`: `page_id` or `ticket`, and a `version` from `page_history`. It saves that text as a new version on top; nothing in history is lost. Use it to undo a bad edit instead of retyping the old text.
- Link to a ticket with `[[ENG-42]]`. A viewer cannot create or change tickets: do not retry, ask for the editor role.

## Attaching files

- `list_attachments`: shows a page's files (name, size, type, web address).
- `upload_attachment`: attach a file you generated (diagram, CSV, log excerpt) to a page, up to 1 MiB decoded. Returns `markdown` ready to put in the page with `edit_section` or `update_page`.
- For bigger files or files already on disk, upload raw bytes to the HTTP route with your key:
  `curl --data-binary @diagram.png -H "Authorization: Bearer $TRIB_KEY" "<base>/api/spaces/<space>/pages/<page_id>/attachments?filename=diagram.png"`
  Returns JSON with `url` (`/files/<sha256>/<filename>`) and `filename`; put `![<filename>](<url>)` (for images) or `[<filename>](<url>)` in the page.

## Content format

Pages are Markdown with Obsidian extensions:

- Link pages with `[[Page title]]`, `[[Page title|label]]`, or `[[space-key:Page title]]` across spaces. Use `[[#Heading]]` for a heading on the same page.
- Callouts: start a quote with `> [!note]`, `> [!warning]`, `> [!tip]` and so on.
- Diagrams: a fenced code block with the language `mermaid`.
- Also available: tables, task lists, footnotes, `==highlight==`, `%%comments%%` and `^block-ids`.
- Raw HTML is dropped. Do not use it.

## Rules for editing

1. Search before you create. Look for an existing page on the topic and update it instead of adding a near copy.
2. Always pass `base_version` when you update a page. It is the version you read. If someone saved in between, you get a conflict: read the page again, merge your change, and save again.
3. Write a short `summary` on every update, in plain words: what changed and why.
4. Use `@mentions` (`@username`) only when a human must act; `create_page`, `update_page` and `add_comment` return `mentions_without_access` when mentioned users cannot see the space and were not notified.
5. Prefer `edit_section` for a change inside one section of a long page (`replace` by heading anchor with `base_version`, or `append` to a section or the end of the page). Do not rewrite a whole page to change one section; keep the rest as it is.

## Your own notes

Put session notes, plans and scratch work where the team keeps them. Each space sets its own convention, often a page called "Agent notes". Read the space home page or search for it. If there is none, ask the person before you create one.

## What you cannot do

- Deleting pages, comments, attachments or anything else is not available to agents. Ask the person to do it in the browser.
- You cannot manage users, groups, spaces or keys.
