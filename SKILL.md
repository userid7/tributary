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
