# Tributary frontend: component architecture

How the Svelte app in `web/` is split into components, so the design direction can change with a small, local diff. Read [DESIGN.md](../DESIGN.md) for what things look like. This file covers how the code is built. The backend side is in [ARCHITECTURE.md](ARCHITECTURE.md).

Decided by the owner on 2026-12-14: **component-based UI development**, so a later change of design direction touches tokens and a few components, not every screen.

## 1. Goal

| Change | What it should touch |
|---|---|
| New colours, fonts, radii, spacing or shadows | `tokens.css` only |
| New look for buttons, inputs, menus, callouts | The one component that draws it |
| New layout for a screen | That screen's file |
| New screen | A new screen file built from existing components |

If a design change needs edits in many screens, a component is missing. Add the component and replace the copies.

## 2. Layers

```
web/src/
  styles/        tokens and base styles. The only place with colour values.
     │
  ui/            primitives: Button, Input, Menu... Know nothing about Tributary.
     │
  parts/         Tributary building blocks: ActorLine, PageTree, Callout... Built from ui/.
     │
  screens/       one file per screen from SPEC §15. Layout plus data loading. Built from parts/ and ui/.
     │
  app/           router, API client, session, theme, shortcuts. No visual markup.
```

Imports point down only: a `ui/` component never imports from `parts/` or `screens/`, and `parts/` never imports from `screens/`.

## 3. Folder layout

```
web/
  index.html
  vite.config.js
  src/
    main.js                  mounts App
    App.svelte               shell: Header, Sidebar slot, Main slot, ToastHost, QuickSwitcher
    styles/
      tokens.css             every design token, light and dark (DESIGN.md §4)
      base.css               reset, body type, focus ring, reduced motion
      content.css            Markdown content styles, shared by page view and editor
    ui/                      primitives (see §4)
    parts/                   Tributary parts (see §5)
    screens/                 Login, Home, Space, PageView, PageEdit, History, Diff,
                             Search, Inbox, Profile, NotificationSettings, SpaceSettings, SiteAdmin
    app/
      router.svelte.js       History API router
      api.js                 fetch wrapper: JSON, errors to typed results, 409 handling
      session.svelte.js      current user
      theme.svelte.js        data-theme toggle, saved in localStorage
      shortcuts.js           "/" search, Ctrl+K quick switcher, Escape
      drafts.js              drafts on this device: localStorage per user, kind and id (§11, UX round: drafts)
      draftSession.svelte.js one editor's draft, save state and leave guard, for the screens
      leave.js               the leave guard: "Leave without saving?" and the browser prompt
      account.js             changePassword and saveProfile (kept out of the first load)
      strings/               UI text, one file per screen, ready for translation
    editor/
      extensions.js          Tiptap config: standard Markdown, obsidian.js and mermaidNodeView.js
      obsidian.js            Obsidian nodes and marks: callout, highlight, footnote definition, and raw atoms (front matter, wiki links, comments, math, block ids, footnotes)
      mermaidNodeView.js     ProseMirror node view for fenced mermaid blocks (editable code + lazy live preview)
      MermaidPreview.svelte  debounced (300 ms) live Mermaid preview with theme tracking and last-good-diagram error state
      mermaidState.svelte.js reactive $state props bridge for mounted MermaidPreview instances
      Editor.svelte          the editor part, lazy-loaded
      EditorToolbar.svelte   presentational toolbar (items in, clicks out), no Tiptap import
      icons.js               toolbar icons, registered with Icon when the editor chunk loads
      fixtures/              standard Markdown files for the round-trip seam
    dev/
      Showcase.svelte        every component in every state, both themes (see §7)
  dist/                      committed build output
```

## 4. Primitives (`ui/`)

Generic, reusable, styled only with tokens. Each one implements its DESIGN.md states: default, hover, focus, active, disabled, plus loading or error where it has them.

| Component | Props (main ones) | DESIGN.md |
|---|---|---|
| `Button` | `variant`: primary, secondary, ghost, destructive; `size`: default, mini, large (44 px, sign-in); `block` (full width); `icon`; `loading`; `href` (renders `<a>`); `aria-describedby` | §5.1, §5.14 |
| `IconButton` | `icon`, `label` (required, becomes `aria-label` and `title`), `size` (12, 14, 16 or 18), `pressed`, `expanded`, `disabled`, `onclick` | §5.1 |
| `Icon` | `name` from the icon set, `size` 12, 14, 16 or 18; M3 adds `key` to `Icon.svelte` itself (not `extraIcons`), because `AgentMarker` is in first loads | §4.5 |
| `Input`, `Textarea` | `label` (required, always visible), `error`, `hint`, `large` (44 px, sign-in); `Textarea` also takes `readonly`, `invalid` and the combobox props `expanded`, `controls`, `activedescendant` (M3, for the mention picker) | §5.10, §5.14, §5.24 |
| `SearchField` | `label` (required, visually hidden), `value` (bindable), `placeholder`, `shortcut` (`/`), `disabled`, `oninput`, `onsubmit` (Escape clears) | §5.2 |
| `Avatar` | `name` (initials derived), `size` 24 or 30, `decorative` | §5.2 |
| `AvatarStack` | `names`, `max`, `size` 24 or 30, `label` (accessible list, `+N` overflow) | §5.5 |
| `Tag` | `text`, `mono` | §5.19 group tag (the via tag became `AgentMarker`, M3) |
| `Kbd` | `text` (key text in `<kbd>`) | §5.2 |
| `Menu`, `MenuItem` | Menu: `label`, `variant`, `size`, `align`, `open`; item: `danger`, `disabled`, `onclick`. Arrow keys, Home, End; Escape and outside click close; built on `Popover`, so it stays on screen (below) | §5.5 |
| `Popover` | `label` (trigger text), `align` (start, end), `open`, `panelRole`; Escape closes, focus returns to the trigger. The panel stays 8 px inside the viewport with no prop: the side `align` names when it fits, else the other side, else pushed in; measured again on window resize and when the panel's content changes | §5.9, §7.1 S4 |
| `Dialog` | `title`, focus trap, Escape closes | §5.12 |
| `Toast`, `ToastHost` | message, optional action, Dismiss | §5.5 |
| `Toolbar`, `ToolbarButton` | Toolbar: `label`, `orientation`, roving tab index, arrow/Home/End keys; ToolbarButton: `label`, `icon`, `size`, `pressed`, `disabled`, `onclick` | §5.6 |
| `Tree`, `TreeItem` | `items` (`id`, `label`, `href`, `children`), `label`, `selected` (bindable), `expanded` (bindable), `onselect`, `ontoggle`; ARIA tree pattern, arrow/Home/End/Enter keys | §5.4 |
| `EmptyState`, `ErrorState`, `Loading` | cause, next action, delay 300 ms | §6 |
| `FormAlert` | `title`, `message`; renders `role="alert"` | §5.10 |
| `ReadonlyField` | `label`, `value`, `hint`, `mono` | §5.10 |
| `Select` | `label` (required), `options`, `error` | §5.10 |
| `Tabs` | `items` (`id`, `label`, `href`), `current`, `label`, `onchange`, `panel` snippet (panels mode), `mode`: `links` (default, `aria-current="page"`) or `panels` (`role="tablist"`, roving tab index, arrow keys, Home and End). The row scrolls with no visible scrollbar | §5.16, §5.23, §7.1 S11 |
| `CopyButton` | `text`, `label`, `copiedLabel` ("Copied", 1.5 s), `variant` | §5.5, §5.23 |
| `DataTable` | `columns` (`key`, `label`, `actions?`), `rows`, `rowKey`, optional `cell(row, col)` snippet, `confirming` (row key) with `confirmRow(row)` snippet shown under that row, `expanded` (row keys) with `detailRow(row)` snippet; each cell carries `data-label`. Under 640 px each row is a block: the first cell is the title line (600), the cell of the `actions: true` column sits at its end, other cells are label (96 px) and value lines; `:empty` cells and cells holding only an `.sr-only` span are not shown | §5.17 |
| `InlineConfirm` | `message`, `confirmLabel`, `cancelLabel`, `onConfirm`, `onCancel`; focus lands on Cancel, Escape cancels | §5.18 |
| `ConfirmDialog` | `open` (bindable), `title`, `message`, `confirmLabel`, `cancelLabel`, `typeToConfirm` (optional, exact match enables confirm), `typeLabel`, `onConfirm`; built on `Dialog` | §5.18 |
| `Switch` | `label` (required, visible), `checked`, `disabled`, `describedBy`, `onchange`, `onLabel` and `offLabel` (default On, Off) | §5.21 |
| `ChoiceGroup` | `label`, `options`, `value`, `onchange` | §5.21 |
| `FileDrop` (M3) | `label`, `hint`, `disabled`, `active` (bindable), `onfiles(files)`; wraps a region, shows the drop look while files are dragged over it, nothing when `disabled`; also takes pasted files | §5.24 |
| `ProgressBar` (M3) | `label` (required, becomes `aria-label`), `value` 0 to 100, `text` (the visible line under it); `role="progressbar"`, no animation | §5.24 |
| `Suggestions` (M3) | `label`, `id`, `options` (`id`, `label`, `detail`, `note`, `group`), `active` (index), `status`: ready, loading, empty, error, with `emptyText`, `loadingText`, `errorText`; `onpick`; a `role="listbox"` popover the text field drives with `aria-activedescendant`, so it never takes focus | §5.24 |

## 5. Tributary parts (`parts/`)

Built only from primitives and tokens. These carry Tributary's identity.

| Component | Used on | DESIGN.md |
|---|---|---|
| `Header` | every screen (plus lazy `HeaderSearch` and `HeaderSearchPopover` via `App.svelte`) | §5.2 |
| `SpaceSwitcher` | sidebar | §5.2 |
| `SidebarSpace`, `SidebarLink` | sidebar (inside `PageTree`): the space header (`href`, `name`, `line`) and one nav row (`href`, `icon`, `label`, `note`, `current`) | §4.7 |
| `PageTree` | sidebar (`Space`, `Page`, `NewPage`); props: `spaceKey`, `pages`, `status`, `currentId`, `canEdit`, `expanded` (bindable), `drawerOpen` (bindable), `drawerOnly`, `onretry`, `onselect`, `onnavigate` | §5.4, stream lines §3 |
| `Breadcrumbs` | page view, edit, history | §5.5 |
| `ActorLine` | page title, versions, comments, inbox; takes `via` (key name) and `isMe`, and renders `AgentMarker` after the name when `via` is set. `compact` (lists: recent changes, search, History) is one line that never wraps: prefix and version are screen-reader text only, the time is short, only the key name is cut; `versionHref` keeps the visible version link; `prefix` and `version` may be left out | §5.3, §7.1 S5 |
| `AgentMarker` (M3 revision) | `ActorLine`, `CommentItem`, `NotificationItem`, `AttachmentList`, `AuditTable`; props: `keyName` (required), `owner` (display name), `isMe`, `client` (audit log only), `id`. A real `<button type="button">` with the key `Icon` and `aria-label` "Made by <keyName> with <owner>'s API key" ("your API key" when `isMe`), plus an `aria-hidden` tooltip. Hover and `:focus-visible` show it in CSS; click or tap pins it (`open` state), a second click, blur or Escape closes it; while one is open a document `keydown` listener closes it on Escape and is removed on close. Touch: `::after` grows the hit area to 44 px. States for the Showcase: at rest, hover, focus, pinned, on an unread row, on a highlighted comment, with `client` line, phone. One shared component so the wording never drifts | §5.3 |
| `PageActions` | page view title row | §5.5 |
| `PageContent` | page view; props: `html`, `copyLabel`, `copiedLabel`, `diagramLabel`, `openDiagramLabel`, `loadingDiagramLabel`, `diagramErrorTitle`, `closeDialogLabel`; renders server HTML inside `.content`, swaps Mermaid blocks for `MermaidBlock` (imported lazily, only when the page has a diagram), adds `CopyButton` to other code blocks (also imported lazily), preserves anchors | §5.5, §5.7 |
| `MermaidBlock` | content and editor; props: `source`, `label`, `openLabel`, `loadingLabel`, `errorTitle`, `closeLabel`; renders one diagram via lazy `mermaid.js`, shows `Loading` after 300 ms, shows `ErrorState` with source kept visible on error, opens full-size `Dialog` | §5.5, §7 |
| `Callout` | content and editor | §5.7 |
| `CodeBlock`, `DiagramFigure` | content | §5.5 |
| `RightRail`, `OnThisPage`, `LinkedFrom`, `MentionedIn`, `Watchers` | page view; the rail's Attachments list is a few lines inside `RightRail`, shown at 1180 px and wider | §5.5, §5.13 |
| `WatchButton`, `AttachmentSection`, `AttachmentList`, `ImagePreviewDialog` | page view (M3, see §5.1 below) | §5.24 |
| `PageComments`, `CommentSection`, `CommentThread`, `CommentItem`, `CommentComposer`, `MentionPicker`, `MentionWarning`, `SearchCommentHits` | page view; `MentionPicker` and `MentionWarning` also in the editor (M3, see §5.1 below) | §5.24 |
| `SaveBar` | editor | §5.6 |
| `VersionTimeline` (with two-version selection), `DiffView`, `DiffPanel`, `VersionPicker` | history, diff | §3, §5.8, §5.22 |
| `SaveConflict` | editor | §5.22 |
| `MoveDialog`, `TreePicker` | page view (`MoveDialog` lazy-loaded on click; `TreePicker` renders the radio tree with disabled self/descendants and reasons) | §5.22 |
| `SearchResults`, `SearchResult`, `SearchSnippet` | search, header search popover | §5.22 |
| `SpaceHome` | space home | §5.22 |
| `SpaceDetails`, `SpaceMembers`, `SpaceMembersPanel` | space settings (Details, Members and roles; person rows and group rows with Mono "group" `Tag` and Add a group form) | §5.16, §5.18, §5.19 |
| `CreateGroupDialog` | site admin groups list | §5.16 |
| `AuthLayout` | login, choose a new password (the `<main>` landmark belongs to the screen) | §5.14 |
| `ChangeRun` | several changes by one person in an hour, inside `RecentChanges`: `run` (newest first), `showSpace`, `open` (bindable); compact actor line, "created 8 tickets", ghost mini Show all (8) with `aria-expanded` and `aria-controls`. States: closed, open | §7.1 S16 |
| `SpaceList`, `SpaceRow`, `RecentChanges`, `ChangeRow` | home, space home | §5.15, §5.3 |
| `AccountNav` | profile, change password, API keys | §5.16 |
| `ApiKeyTable` | API keys; the Key cell is a key-glyph tile, the name and the muted "Agent: <client_last_seen>" line ("No agent has connected yet" when null); no Client last seen column since the M3 revision | §5.17, §5.23 |
| `AgentScope`, `SetupSteps`, `SetupStep`, `AgentPicker`, `SetupSnippet`, `ConnectionCheck` | connect an agent; snippets and prompts come from one strings entry per client (an optional alternative snippet, such as Antigravity's `agy mcp add`); `ConnectionCheck` states: waiting, connected, no call after 2 minutes (four causes), check failed, revoked | §5.23 |
| `AdminNav` | site admin | §5.16 |
| `MemberList`, `MemberRow`, `AddMember`, `RoleSelect` | space settings | §5.19 |
| `TrashList`, `SpaceTrashPanel`, `DeletePageDialog`, `DeleteSpaceDialog`, `DeletedSpacesList` | space settings (`TrashList`, lazy `SpaceTrashPanel`, lazy `DeleteSpaceDialog`), page view (lazy `DeletePageDialog` naming child count), site admin (`DeletedSpacesList` on `AdminSpaces`) | §5.5, §5.16, §5.17, §5.18 |
| `AuditFilters`, `AuditTable` (`showSpace`, expandable rows), `AuditLogPanel` | space settings, site admin | §5.20 |
| `BellLink` | `Header` (M3) | §5.2, §5.24 |
| `NotificationList`, `NotificationItem`, `UnreadBlock` | inbox, Home (M3, see §5.1 below; there is no bell popover) | §5.9, §5.24 |
| `EmailDigestSetting`, `WatchedPages` | notification settings (M3) | §5.24 |
| `MentionChip` | dropped in M3: mentions are styled by `content.css` (see §5.1 below) | §5.9 |
| `QuickSwitcher` | global | §5.12 |
| `SecretReveal` (`label`, `value`, `copyLabel`) | connect an agent, site admin temporary passwords | §5.11 |

### 5.1 M3 components: props, states and loading

Designed in M3 ticket 01 (board "M3-01 Team trial", DESIGN §5.24). Each one goes in the Showcase with every state listed here. Labels come from `app/strings/` as always.

**Page view (`Page.svelte`, 37.7 of 40 KB before M3, so everything new loads with `import()`):**
- `PageActions` (merge of the attachments and inbox UIs, 2026-12-20): `page`, `spaceKey`, `canEdit`, `watchLabel`, `attachLabel`, `onwatch(next)`, `onattach`, `onfiles(files)`. Holds the Watch toggle (and its PUT/DELETE through `app/watch.js`), the Attach file button and its hidden file input. `Page.svelte` imports it alongside its data fetch, and the window-wide file drag and drop lives in `app/pageDrop.js`, imported after render for editors only: together they keep Page at 38.9 of 40 KB and Space at 34.4 of 35 KB after both UIs merged.
- `WatchButton`: `watching`, `busy`, `ontoggle`. Ghost `Button` with `aria-pressed`; the label never changes. Small enough to sit in the first load.
- `AttachmentSection`: `files`, `uploads`, `canManage`, `isSpaceAdmin`, `maxMb`, `pageTitle`, `onupload(files)`, `onpreview`, `ontrash`, `onrestore`, `oncancel`, `onretry`, `ondismiss`. Heading with count, `FileDrop`, `AttachmentList`, editor hint, and for space admins the Show trashed files button. Renders nothing when `files` and `uploads` are both empty, except for a space admin, who gets "No files on this page." and the trash button. Loaded only when the page has files, or on the first Attach file click or file drag (the page-wide drag listener and the hidden file input stay in `Page.svelte`).
- `AttachmentList`: `files` (`id`, `name`, `size`, `mime`, `uploader`, `created_at`, `href`), `uploads` (`id`, `name`, `loaded`, `total`, `state`: uploading, too_large, failed), `canManage`, `confirming` (file id), `onpreview`, `ontrash`, `oncancel`, `onretry`, `ondismiss`. States: list, uploading row (`ProgressBar`), too-large row, failed row, inline confirm (`InlineConfirm`), viewer (no trash buttons).
- `ImagePreviewDialog`: `file`, `open` (bindable), `ondownload`. Built on `Dialog`; lazy on the first Preview click.
- `TrashedAttachments` (M3 revision): `status` (loading, ready, error), `files` (`id`, `name`, `size`, `uploader`, `deleted_at`), `restoring` (file id), `restoreError`, `onrestore(id)`, `onretry`. Lazy on the first Show trashed files click (space admins only), and fetches `?trashed=true` then. States: loading, list, empty, load failed, restoring, restore failed.
- `AttachmentList` rows render `AgentMarker` after the uploader when the attachment's `via` is set.
- `PageComments` (the stateful part, like `PageAttachmentsPanel`): `page`. Imported by `Page.svelte` with `import()` once the page has rendered, for every page (the composer is always there). It loads `GET .../comments`, posts, edits and deletes, reloads after a delete (the server decides whether a deleted comment with replies stays as "Comment deleted"), scrolls to `#comment-<id>` once the list is drawn, builds `attach` (editors and admins only) and `people` (the @ lookup and the space name, fetched with the first @), and turns `mentions_without_access` from a post into the warning under the new comment. A file attached from the comment box joins the page's file list through the upload queue's `onUploaded` while the Attachments panel is mounted.
- `CommentSection`: `status` (loading, ready, error), `threads`, `me` (the session user), `isSpaceAdmin`, `highlight` (comment id), `attach`, `people`, `warning` (`commentId`, `people`), `onpost(parentId | null, markdown)`, `onsave(comment, markdown)`, `ondelete(comment)`, `onretry`. The callbacks answer `{ ok, message? }`, so the parts keep their own busy and failed states. Draws the heading with the count of live comments, the threads, then the top composer.
- `CommentThread`: `thread` (top comment plus `replies`), the same props and callbacks. Draws the stream line, the reply box (a reply on a reply starts with `@username `, "Reply in this thread" under a deleted comment) and the after-post `MentionWarning`.
- `CommentItem`: `comment` (`id`, `parent_id`, `author`, `via`, `created_at`, `edited_at`, `deleted`, `html`, `markdown`), `me`, `isSpaceAdmin`, `hasReplies`, `highlighted`, `onreply(comment)`, `onsave(markdown)`, `ondelete()`. It owns editing, saving, save failed, the inline delete confirm and delete failed. Edit is for the author only; Delete for the author and space admins. The action buttons carry a visually hidden rest of their name ("Reply" plus " to Alice"). `mention-you` is added to `.mention` spans of the signed-in user (`markMentions`). States: normal, agent (`AgentMarker`), edited, editing, saving, save failed, delete confirm, deleted with replies, highlighted.
- `CommentComposer`: `label`, `value` (bindable), `me`, `postLabel`, `cancelLabel` (reply boxes only), `autofocus`, `attach` (`spaceKey`, `pageId`, `title`, `maxBytes`, `onattached`; absent for viewers), `people` (`search(query)` answering `{ ok, people }`, and `spaceName`; absent turns the picker off), `uploads` and `note` (bindable, so the Showcase can preset them), `onpost(markdown)` answering `{ ok, message? }`, `oncancel`. Owns Ctrl+Enter, the empty-box error, "Posting…" and post failed, the `@` detection (`mentionToken`) and the keyboard for the picker. With `attach` it shows the ghost Attach file button (paperclip and visible label), wraps the textarea in `FileDrop` (drop and paste; a viewer's drop is stopped and says "Viewers can't attach files to this page. Your comment is kept."), and uses `app/uploads.svelte.js`, imported on the first file. A done upload appends `[name](url)`; posting during an upload says "Wait for <name> to finish uploading, or cancel it."; too large and failed rows have Dismiss and Try again. States: idle, picker open, posting, empty-box error, post failed, no-access warning, Attach file shown or hidden, dragging, uploading, attached, too large, upload failed, viewer drop.
- `MentionPicker`: `id`, `query`, `people` (`username`, `display_name`, `can_see`), `status`, `active`, `spaceName`, `onpick(person)`. Built on `Suggestions`: people who can see the space first, then the "Can't see <space>" group with the note. Imported on the first `@` typed in the comment box; the editor chunk imports it directly.
- `MentionWarning`: `people` (`username`, `display_name`), `spaceName`, `context` (comment or save), `done` (the wording after the save). The IMPORTANT look from DESIGN §5.7 with the title "Not everyone will be told".
- `SearchCommentHits`: `comments` (the list `/api/search` returns). Under the page results on the Search screen, imported only when comments match; each links to `/s/<key>/p/<id>-<slug>#comment-<id>`. `SearchResults` takes `comments` and shows "No matching pages" only when both lists are empty.
- **Mentions in rendered HTML:** the server renders a known `@username` as `<span class="mention" data-username="...">` in pages and comments; `content.css` styles `.mention` (Mono, `--ink`) and `.mention-you` (the accent chip). `PageContent` (which `Page.svelte` now also loads when the page has a `.mention`) and `CommentItem` add `mention-you` where `data-username` is the signed-in user, so the HTML stays the same for every reader. The markup has no display name, so the chip has no `title` with it. This replaces the planned `MentionChip` part. SPEC §7 needs this markup written down when the renderer ticket builds it.

**Editor (`editor/`, already a lazy chunk):** `EditorAttachments` (M3 revision): `files`, `oninsert(file)`; the list under the editor with a ghost mini Insert in page per file; `oninsert` runs an editor command that puts an image node (images) or a link with the file name (other files) at the selection, or at the end when the editor has never had a selection. `uploadNodeView.js` plus `UploadPlaceholder.svelte` (`name`, `loaded`, `total`, `state`: uploading, failed, too_large; `oncancel`, `onretry`, `onremove`), the toolbar's Attach file item, paste and drop handling, and the mention suggestion (`mentionSuggestion.js`, a small ProseMirror plugin because the stack has no suggestion package; `Editor` takes `mentions` (`search`, `spaceName`), shows `MentionPicker` under the cursor with its position passed as CSS variables, and shows `MentionWarning` under the editor until the picked @name is gone). `EditPage` shows `MentionWarning` (after-save wording) and an Open the page link instead of leaving when the save response has `mentions_without_access`. `app/uploads.svelte.js` holds the upload queue (XHR for progress, the size check against the server's limit, cancel) and is shared by the page view and the editor.

**Header (every screen):** `BellLink`: `href`, `count`, `current`; the label is built from the count ("Inbox, 3 unread" or "Inbox, nothing unread"). A link, not a popover. `parts/HeaderBell.svelte` wires it to `app/notifications.svelte.js` (`notices.unread`, `refreshUnread`, `watchUnread`): the count is read when the bell mounts (with the session), on every route change, on `focus` and on `visibilitychange` to visible, and the Inbox and Home call `refreshUnread` after marking rows read. No timer and no polling (owner, 2026-12-19; a test with fake timers proves it). The bell and its store load with `parts/headerLazy.js` (the same `import()` as the header search, which `App.svelte` runs once signed in), so they add nothing to any first load beyond the `session.bell` slot in `Header`.

**Inbox (`screens/Inbox.svelte`, `/inbox`, 40 KB budget):** `NotificationList`: `groups` (`key`, `label`, `items`), `onopen`. `NotificationItem`: `n` (the API row: `id`, `kind`, `actor`, `via`, `others_count`, `page`, `snippet`, `edit_count`, `from_version`, `version`, `comment_id`, `created_at`, `read_at`), `compact`, `onopen`; the page title is the link and a `::after` makes the whole row the target (the key mark sits above it). `app/inbox.js` holds the row link (`#comment-<id>` for comments, the diff `?from=&to=` for edits and page mentions), the compare range, day grouping and `markRead`. A collapsed edit links the diff from `from_version` to `version` (what the "Compare vA and vB" line says); a single save compares the version with the one before it. A reply to someone else's comment arrives as kind `comment` ("commented on"), because the server does not send the parent author. States on the screen: list, empty, loading, error, marking, mark failed, older loading, older failed, end of list. `budget.mjs` counts `Inbox` and `NotificationSettings` among the 40 KB screens.

**Home (`Home.svelte`, 32.9 of 35 KB):** `UnreadBlock`: `status`, `items`, `count`, `inboxHref`, `onretry`, `onopen`; renders nothing when ready and empty. Imported after Home mounts, and only when the header's count is above 0 (Home reads `notices.unread`, then fetches `?unread_only=true&limit=5`). Home's grid has areas `spaces`, `unread` and `recent`: the block sits above Recent changes on wide screens and first on phones.

**Notification settings (`screens/NotificationSettings.svelte`, `/profile/notifications`, 40 KB budget as a settings screen):** `WatchedPages` only: `status`, `pages` (`id`, `title`, `space_name`, `href`), `onunwatch`, `onretry`; the screen fetches `/api/me/watches` and the spaces list (for the space name; it falls back to the key), and the toast's Watch again calls back into the screen. **Email is a later phase (owner decision), so there is no `EmailDigestSetting` and no email setting.** There is no `AccountNav` component yet: Profile gets one `Notifications` link under its heading.

**Budgets.** Every screen keeps its `npm run budget` limit, checked on every merge: 35 KB gzipped first load for entry screens such as Home and Space, 40 KB for the others (Page, Inbox, settings). `AgentMarker` and the `key` icon are in the first load of Page, History, Diff, Search, Inbox and Home (through `ActorLine`); keep them small (CSS tooltip, one state, no tooltip library). `TrashedAttachments`, `EditorAttachments` (editor chunk), the upload queue and `ImagePreviewDialog` are all behind `import()`.

**Strings:** `strings/comments.js` holds the comment, picker, warning and comment-match copy and loads only with those parts. `strings/attachments.js` (also the trashed-files and Insert in page text), `strings/comments.js` (with the picker and warning text), `strings/inbox.js` (also used by `UnreadBlock`) and `strings/notifySettings.js`, each loaded with the components that use it.

### 5.2 M4 ticket components

Designed in M4 ticket 01 (Reed direction, owner approved 2026-12-20). Looks, sizes and every state are in DESIGN §5.25; data and screens in SPEC §17. Built in M4 ticket 04 (see §11): the ticket list, the ticket view, the create dialog, My tickets and the settings tab. The board, backlog, sprint and burndown parts were built in M4 tickets 05 and 07 (below).

| Component | Status | Used on | DESIGN.md |
|---|---|---|---|
| `TicketKey`, `StatusLozenge` (static), `PriorityIcon`, `TicketTypeIcon` | built, in `parts/` (they know Tributary's categories and key look, so not `ui/`) | list, ticket view, sub-tasks, Home, mentions of a ticket | §5.25, §4.5 |
| `StatusPicker` (the interactive lozenge) | built | ticket fields | §5.25 |
| `TicketFields` (the field side panel) with `FieldRow` and `AssigneePicker` | built | ticket view | §5.25 |
| `CreateTicketDialog` | built | list, ticket view (`c`, Add sub-task) | §5.25, §5.12 |
| `TicketTable`, `TicketFilters` | built (a sortable table of its own: `DataTable` has no sortable headers, and the restyle owns `ui/`) | list, My tickets | §5.17, §5.25 |
| `TicketHeader`, `TicketSubtasks`, `TicketActivity` | built | ticket view | §5.25 |
| `AssignedBlock` (with the loader `AssignedTickets`) | built | Home | §6 |
| `StatusManager`, `TicketSettingsPanel` | built | space settings, Tickets tab | §5.25 |
| `TicketCard`, `BoardColumn`, `ColumnTabs`, `BoardFilters`, `BoardView` | built (M4 ticket 05) | board | §5.25 |
| `SprintHeader`, `CompleteSprintDialog` | built (M4 tickets 05, 07) | board, sprint report | §5.25 |
| `BacklogRow`, `SprintBox` (a sprint's or the backlog's box with its header), `SprintDialog` (create, edit, start), `BacklogView` | built (M4 ticket 07) | backlog | §5.25 |
| `QuickCreate` (the Create ticket row: a title field with a type select) | built (UX round) | backlog boxes, board columns | §5.25 |
| `Burndown`, `SprintReportView` | built (M4 ticket 07) | sprint report | §5.25 |
| `ReportsView`, `ReportCard` (frame), `VelocityChart`, `FlowChart` | built (growth round) | Reports tab | §5.25 |
| `TicketsNav` (List, Board, Backlog, Epics, Reports tabs), `TicketsFrame`, `TicketSpaceGate` | built | ticket list, board, backlog, sprint report | §4.7 |
| `EpicPicker`, `SprintPicker` | built (M4 tickets 07 and 08, UI) | ticket view fields | §5.25 |
| `EpicProgress`, `EpicList`, `EpicTickets` (with the loader `EpicChildren`) | built | Epics screen, an epic's ticket view | §5.25 |
| `CustomFieldsManager` | built | space settings, Tickets tab | §5.25 |
| `CustomFieldRows`, `CustomFieldInput` | built | ticket view, create dialog | §5.25 |
| `FilterSheet` (the Filters button and its sheet under 800 px) | built (UX round: mobile) | ticket list, board | DESIGN §7 |

## 6. Rules

1. **Colour, size, radius, shadow and font values live only in `styles/tokens.css`.** Components use `var(--token)`. CI check: `! grep -rnE '#[0-9a-fA-F]{3,8}\b|rgb\(' web/src --include=*.svelte`.
2. **Screens do not style raw elements.** A screen's `<style>` may only lay out: grid, flex, gap, width and order. Anything with colour, border, radius or type goes in a component.
3. **One component per file,** PascalCase name, styles scoped inside the `.svelte` file. Global CSS is only `tokens.css`, `base.css` and `content.css`.
4. **Props are the interface.** A component takes data and callbacks, never fetches. Data loading lives in screens and `app/api.js`.
5. **Every interactive component is keyboard-complete and labelled** (R-32): real `<button>` and `<a>`, visible focus, Escape closes anything that floats.
6. **No text inside components.** Labels come in as props or from `app/strings/`, so translation (DESIGN.md §8) needs no component edits.
7. **A new component is added to the Showcase** (§7) in the same change, with every state.
8. **Add before you copy.** If the same markup and style appears in two places, make it a component.
9. **Primitives take explicit props, not `{...rest}` attribute spreads.** The spread machinery cost 2.7 KB gzipped in the main chunk. Add the prop you need (`id`, `name`, `autocomplete`) instead.
10. **No UI library and no CSS framework** (DESIGN.md §9). Primitives are ours, so their look is fully under the design system.
11. **JS budget: `npm run budget` must pass.** It measures each screen's first load (the entry chunk plus every chunk that screen imports, gzipped) and fails over the limit: 35 KB for entry screens (Login, Home, Space, Profile, ChoosePassword), 40 KB for page screens (`*Page.svelte`: view, new, edit; also History, Diff and Search) and for admin, settings and Connect an agent screens (it holds the setup text for seven clients; 37.6 KB). Page screens moved from 35 to 40 KB on 2026-12-15: the shared entry is 24.8 KB, almost all Svelte runtime, which left the page view about 10 KB for the tree, breadcrumbs, actor line and page actions, and it was over after tickets 21, 25 and 31 even with Mermaid, CopyButton and the tree loading lazily. Screens, dialogs and ToastHost load with `import()`. Most of the entry chunk is the Svelte runtime the screens share. History: the main chunk was capped at 25 KB until 2026-12-15; after tickets 10 to 15 the shared runtime alone reached that, so the cap moved to the per-screen first load, measured one way by this script. The owner confirmed the 35 and 40 KB limits on 2026-12-15.

## 7. Showcase

`dev/Showcase.svelte` renders every primitive and part in every state, in light and dark, at desktop and phone widths. It is served at `/_showcase` in development builds only (`import.meta.env.DEV`), so it adds nothing to the shipped bundle.

It is our Storybook without the dependency. Use it to:
- review a design change in one place before touching screens
- run the antislop Delivery Gate click-through (R-35)
- spot a missing state

## 8. Changing the design direction later

| Change | Recipe |
|---|---|
| New palette | Edit `tokens.css` (both themes), re-run the contrast table in DESIGN.md §4.1, check the Showcase |
| New font | `tokens.css` font tokens and the embedded font files. Nothing else. |
| Rounder or sharper | `--r-1` to `--r-3` in `tokens.css` |
| Denser or roomier | Spacing tokens `--s-1` to `--s-8` and the size tokens for rows and buttons |
| New button style | `ui/Button.svelte` and `ui/IconButton.svelte` |
| New page layout | `screens/Page.svelte` (layout only) and `parts/RightRail.svelte` |
| New icon set | `ui/Icon.svelte` and its SVG map |

Always update DESIGN.md first (CLAUDE.md rule), then the code.

## 9. Testing

- **Primitives:** one Vitest + `@testing-library/svelte` test per interactive behaviour (Escape closes Menu, Tree arrow keys, Dialog focus trap). Dev dependency only.
- **Editor:** the M0 round-trip test (`roundtrip.mjs`) becomes a Vitest suite over a folder of Markdown fixtures (`editor/fixtures/`; the Obsidian sample comes with the nodes for it). Ticket 20 covers the standard Markdown fixtures: `roundtrip.test.js` loads each through the shipped Tiptap config and serialises it, and the output must equal the input apart from table padding, with a second pass changing nothing. The server's half is the Rust test `fixtures_survive_the_normaliser` over the same files (chosen over a JS port of the normaliser, so there is one implementation): Tiptap leaves the fixture alone and the normaliser leaves it alone, so what is typed is what is stored. `Editor.test.js` drives the toolbar buttons and the Markdown shortcuts.
- **Screens:** a few Playwright flows for M1's exit (log in, open a page, edit, save, see history). Added when CI exists (M4).

## 10. Not done, on purpose

- No component library (shadcn, Skeleton, Flowbite): their look would fight DESIGN.md, and they add weight.
- No Storybook: the Showcase route does the job with zero dependencies.
- No CSS-in-JS and no Tailwind: Svelte's scoped styles plus tokens are enough.
- No design-token build pipeline (Style Dictionary): one hand-written `tokens.css` is the source of truth until a second consumer exists.

## 11. Implementation status

### Built (`web/`, ticket 08)

- **Shell & build:** `web/index.html`, `web/vite.config.js`, `web/src/main.js` (fonts, global styles, theme init, mounts `App.svelte`), `web/src/App.svelte` (router outlet, a last `/*` route that loads `screens/NotFound.svelte`, and `ToastHost`), and committed production output in `web/dist/`.
- **Styles (`web/src/styles/`):** `tokens.css` (light and dark colour tokens, typography, spacing, radii, shadows, motion, and layout grid from DESIGN.md §4), `base.css`, and `colours.test.js`.
- **App (`web/src/app/`):** `router.svelte.js` (History API router with pattern matching, link interception, and `popstate`), `api.js` (JSON fetch wrapper with typed error results, `409` `current` field, network failure mapping, and `X-Requested-With: tributary` on non-GET), and `theme.svelte.js` (`prefers-color-scheme` default with `data-theme` + `localStorage` override).
- **Primitives (`web/src/ui/`):**
  - `Button.svelte`: `primary`, `secondary`, `ghost`, and `destructive` variants; `default` and `mini` sizes; `disabled`, `loading`, and `href` (`<a>`) support.
  - `Input.svelte`: always-visible `label`, `hint`, `error` linked via `aria-describedby`, `aria-invalid`, and `disabled`.
  - `Dialog.svelte`: `title`, modal focus trap (`Tab` / `Shift+Tab`), `Escape` close, and focus restoration to the trigger.
  - `Tabs`, `DataTable`, `InlineConfirm`, `ConfirmDialog`, `Menu`, `MenuItem` and `Popover` (showcase in `dev/showcase/InteractionShowcase.svelte`).
  - `Toast.svelte`, `ToastHost.svelte`, and `toast.svelte.js`: bottom-centre toast stack with `message`, optional `action`, and `Dismiss`.
- **Showcase (`web/src/dev/Showcase.svelte`):** served at `/_showcase` only when `import.meta.env.DEV` is true and excluded from the production bundle.

### Built (`web/`, ticket 09)

- **App:** `session.svelte.js` (`session` state, `loadSession`, `logIn`, `logOut`, `safeNext`; status `loading`, `in` or `out`) and `strings/login.js` (Login and Home text). `api.js` keeps `until` from a `423` answer.
- **Guard (`App.svelte`):** routes `/` (Home) and `/login`. While `status` is `out`, any other path goes to `/login?next=<path and query>`; Login sends the person to `safeNext(next)` once `status` is `in` (same-site paths only). A failed `/api/me` that is not a 401 stays on the loading state instead of bouncing to Login.
- **Parts:** `AuthLayout` (360 px column, wordmark, tagline, hairlines, help line), `Header` (wordmark, name, Log out).
- **Primitives:** `FormAlert`; `Button` `size="large"` and `block`; `Input` `large`, hover border and 2 px error border.
- **Screens:** `Login` (field errors with focus on the first, form alerts for wrong credentials, lockout time in local time, deactivated and network failure, busy button) and `Home` (empty shell: "Your spaces" and the empty message for admin or member; **Create the first space** arrives with the spaces ticket).
- **Tokens:** `--field-h-lg`, `--auth-w`, `--auth-top`.
- **Showcase:** FormAlert (4 messages), Header (with and without a user), AuthLayout in its empty, field error, server error and busy states.

### Built (`web/`, content view)

- **Styles (`web/src/styles/`):** `content.css` (`.content`-scoped styles for headings and anchors, paragraphs, lists, task lists, tables, blockquotes, inline code and `.code-block` bars, `<mark>`, footnotes, `<hr>`, column-scaled images, five callout looks with folded `<details>`/`<summary>`, resolved and missing wiki links, and plain monospace `[data-math-style]` spans) imported globally in `main.js`; callout border tokens (`--add-line`, `--accent-line`, `--del-line`) added to `tokens.css` in light and dark themes.
- **App (`web/src/app/`):** `mermaid.js` (`renderMermaid`) dynamically imports `mermaid` on first use, initializes with `startOnLoad: false`, `securityLevel: 'strict'`, `theme: 'base'`, and `themeVariables` read from computed CSS custom properties, re-renders on theme changes, and returns readable errors without throwing.
- **Parts (`web/src/parts/`):** `MermaidBlock.svelte` (300 ms delayed `Loading`, `ErrorState` keeping source visible, bottom bar with `Open full size` `Dialog`, column-width scaling) and `PageContent.svelte` (mounts `MermaidBlock` and `CopyButton` over server HTML without building HTML from user text).
- **Showcase:** `web/src/dev/showcase/ContentShowcase.svelte` rendered in `web/src/dev/Showcase.svelte`.

### Built (`web/`, ticket 14)

- **Routes:** `/` Home, `/login`, `/s/:key` space home (and empty space). Every screen is loaded with `import()` from `App.svelte` (route entries have `load`), as is `ToastHost`, and `vite.config.js` turns off the modulepreload polyfill. Chunk and asset names use a 7-character hash (the shortest rolldown accepts for this many chunks): the entry carries every lazy chunk's name in its preload map, and the 8th character cost every screen about 180 bytes gzipped. Reason: the main chunk was 30 KB gzipped once Home grew; it is 24.8 KB now (Svelte's runtime is most of it). Tests wait for screens with `findBy*` and `src/test-setup.js` raises the async timeout.
- **Parts:** `SpaceRow` (28 px tile via `--tile`, name, key in Mono, role; the row is a link), `SpaceList`, `SpaceHome` (generated overview: title row with the admin-only Space settings button, tickets-off prompt for admins (reads `tickets_enabled` from the space JSON), description, top-level pages empty state, then `SpaceRecent`), `SpaceRecent` (the space's newest 10 changes from `GET /api/recent?space=<key>&limit=10` through `RecentChanges` with `showSpace` off; imported by `SpaceHome` with `import()` so the Space first load stays small; `load` prop replaceable for the Showcase), `CreateSpaceDialog` (name and key, key suggested from the name until edited, the same key rules as the server, server messages shown under the field they belong to).
- **Screens:** `Home` (loading rows after 300 ms, error with Try again, empty site for admin or member, secondary Create space for admins) and `Space` (loading, 404 shown as "doesn't exist, or you don't have access", error).
- **Strings:** `app/strings/spaces.js` (Home, create dialog, space home). The Home strings moved out of `login.js`.
- **Create the first page:** shown disabled with a visible "Coming soon" next to it for editors until ticket 18 builds pages. Viewers get a plain line.
- **Showcase:** `dev/showcase/SpacesShowcase.svelte`.

### Built (`web/`, ticket 15: space settings)

- **Routes:** `/s/:key/settings` (Details) and `/s/:key/settings/members`, both the `SpaceSettings` screen; the tabs are links, so each has its own URL. A "Space settings" button on the space page is shown to space admins only.
- **Parts:** `SpaceDetails` (admin: name, description, read-only key; everyone else: the same facts as plain text and one line saying only admins can change them; no disabled controls), `SpaceMembers` (data table with effective role, the grants line "editor through group Platform, viewer directly", a role select for the direct role, Remove with the inline confirm that says what they keep or lose, and the add-by-username form), `SpaceMembersPanel` (loads and changes the list, then asks the screen to re-read the space in case you lowered your own role).
- **Loading:** the Members tab (`SpaceMembersPanel` and `SpaceMembers`) is a dynamic import, fetched only for an admin who opens it; `FormAlert` in `SpaceDetails` is imported when a save first fails. The first load of the Details tab is the entry chunk plus the screen's chunks: about 34.8 KB gzipped (gzip -9, entry 25.5). Margin is small, so the next addition to this screen must be lazy too.
- **Strings:** `app/strings/settings.js` (screen and Details, the small set the first load needs) and `app/strings/members.js` (members table, loaded with the Members tab). The settings screen carries its own two theme-switch labels so it does not pull in `account.js`.
- **404:** an unseen space shows the same "This page doesn't exist, or you don't have access to it." as the space page, with no mention of admins, permissions or the key.
- **Select in the table:** it is driven by `value` and `onchange`, not `bind:value`, so a failed change can be reset by re-keying the rows.
- **Showcase:** `dev/showcase/SpaceSettingsShowcase.svelte`.

### Forced password change and Profile (tickets 10, 11)

- **Parts:** `NewPasswordFields` (new password twice, errors passed in); `AuthLayout` gains `bar`; `Header` gains `profileHref`, `ontheme` and `themeLabel`.
- **Screens (lazy-loaded like the others; `/profile` route):** `ChoosePassword` (shown by `App` for any URL while `session.status === 'must_change'`, so after the change the user lands on the page they asked for) and `Profile` at `/profile`.
- **App modules:** `password.js` (the 12-character and match check), `strings/account.js`, and in `session.svelte.js` the `must_change` status plus `changePassword` and `saveProfile`. `/api/me` answering `403 password_change_required` sets that status.
- **Showcase:** `dev/showcase/AccountShowcase.svelte` (NewPasswordFields states, the minimal and the account Header).

### Built (`web/`, remaining primitives)

- **Primitives (`web/src/ui/`):** `Icon` (18 inline SVG paths on a 16 px grid, sizes 12, 14, 16, 18), `IconButton` (34 px square ghost button, 44 px coarse pointer), `SearchField` (visually hidden label, `Kbd` shortcut hint, Enter submit, Escape clear), `Kbd`, `Tag` (`mono` option), `Avatar` (initials at 24 or 30 px, no images), `AvatarStack` (`+N` overflow and accessible list of names), `Toolbar` / `ToolbarButton` (roving tabindex, arrow/Home/End keys, 30 px buttons), and `Tree` / `TreeItem` (data-driven ARIA tree pattern, arrow/Home/End/Enter keys, one tab stop, 30 px rows, stream lines).
- **Tokens (`web/src/styles/tokens.css`):** `--avatar-sm` (24 px) and `--avatar-md` (30 px).
- **Showcase:** `web/src/dev/showcase/PrimitivesShowcase.svelte` rendered in `web/src/dev/Showcase.svelte`.

### Site admin Users (ticket 12)

- **Routes (lazy-loaded):** `/admin/users` (`AdminUsers.svelte`) and `/admin/users/:username` (`AdminUserDetail.svelte`). Non-admins see a 404 `EmptyState` without loading admin data or rendering admin navigation.
- **Header:** gains `adminHref` and `adminLabel`; `Home`, `Space`, `Profile`, and admin screens pass `/admin/users` only when `session.user?.is_site_admin` is true.
- **Parts:** `AdminNav` (sidebar on desktop, horizontal tab row under 860 px, showing only implemented sections and "Back to Home"), `AdminShell`, `SecretReveal` (monospace secret box, `CopyButton`, high-contrast notice), and `CreateUserDialog` (lazy-loaded on demand; switches to one-time `SecretReveal` on success and clears the password on close).
- **Strings:** `app/strings/admin.js`, plus `bar.admin` in `app/strings/account.js`.
- **Showcase:** `dev/showcase/AdminShowcase.svelte` (AdminNav, SecretReveal, CreateUserDialog).
- **Bundle budget:** removed remaining `{...rest}` attribute spreads from `Select`, `EmptyState`, `ErrorState`, `Loading`, `ReadonlyField`, `CopyButton`, and `Switch` (Rule 9), keeping the entry chunk at 23.0 KB gzipped and the Users screen first load at 32.7 KB gzipped.

### Site admin User actions (ticket 13)

- **User detail (`AdminUserDetail.svelte`):** adds the Access and actions section: `Switch` for the site admin flag (confirming revoke via `ConfirmDialog`), Reset password (`ConfirmDialog` then a one-time `SecretReveal` inside `Dialog`), and Deactivate user (`ConfirmDialog`) / Reactivate user, updating user status and fields in place with `FormAlert` for errors and toasts for confirmations. When viewing your own account, the Site admin switch and Deactivate button are disabled with `aria-describedby` pointing to the guard note. `ConfirmDialog`, `Dialog`, and `SecretReveal` load lazily on demand so the screen's first load stays under the 35 KB gzipped budget.
- **Primitives (`ui/`):** `Button` gains explicit `aria-describedby`. Removed the remaining `{...rest}` attribute spreads from `ChoiceGroup` and `Textarea` (Rule 9), leaving zero `{...rest}` spreads across `web/src/`.

### Groups and space group roles (ticket 16)

- **Routes (lazy-loaded):** `/admin/groups` (`AdminGroups.svelte`) and `/admin/groups/:id` (`AdminGroupDetail.svelte`). `AdminShell` adds Groups to `AdminNav`.
- **Parts:** `CreateGroupDialog` (lazy-loaded on demand from `AdminGroups`, validates name and description and maps 422 errors under the field), `SpaceMembersPanel` (fetches both `/members` and `/groups`), and `SpaceMembers` (renders person rows followed by group rows with a Mono `"group"` `Tag`, role select, inline-confirm remove, and the Add a group form). `AdminUserDetail` links group rows to `/admin/groups/:id`. `AdminGroupDetail` lazy-loads `ConfirmDialog` and `FormAlert` on demand so first load stays under the 40 KB gzipped budget.
- **Strings:** `app/strings/groups.js`, `nav.groups` in `app/strings/admin.js`, and group-row strings in `app/strings/members.js`.
- **Showcase:** `dev/showcase/GroupsShowcase.svelte` rendered in `dev/Showcase.svelte`.

### Audit log (ticket 17)

- **Routes (lazy-loaded):** `/admin/audit` (`AdminAudit.svelte`) and `/s/:key/settings/audit` (`SpaceSettings.svelte`, dynamically importing `AuditLogPanel.svelte` so the Details tab stays under budget).
- **Parts:** `AuditFilters` (event action/prefix select, actor text input, space select when `showSpace` is true, from/to dates, ghost Clear filters), `AuditTable` (`DataTable` with `detailRow` / `expanded` for expandable before/after rows using `<del>` and `<ins>`, `data-label` mobile stacking, "Command line" / "Unknown" muted actors, "Local" IP for CLI), and `AuditLogPanel` (shared fetching; imports `AuditTable` with `import()` as it mounts, so the table loads alongside the first events and not in the first load; debounced actor search, cursor "Load older events", loading/empty/error states).
- **Navigation:** `AdminShell` adds the "Audit log" entry to `AdminNav`; `SpaceSettings` adds the "Audit log" tab for space admins only.
- **Strings:** `app/strings/audit.js` plus nav labels in `app/strings/admin.js` and `app/strings/settings.js`.
- **Showcase:** `dev/showcase/AuditShowcase.svelte` rendered in `dev/Showcase.svelte`.

### Built (`web/`, M4 ticket 04: ticket screens)

- **Routes (one lazy entry, `screens/Tickets.svelte`):** `/s/:key/tickets` (`TicketList`), `/s/:key/t/:number` (`Ticket`), `/tickets` (`MyTickets`), and `/s/:key/settings/tickets` (a tab of `SpaceSettings`). `Tickets.svelte` only picks the screen from the path and imports it, so `App.svelte`'s route table grew by three repeated lines instead of three distinct imports (each distinct route cost the shared entry about 0.1 KB gzipped, and `AdminGroupDetail` is at 40.0 of 40 KB). `budget.mjs` counts `Ticket` and `MyTickets` among the 40 KB screens.
- **List:** filters live in the address (`?assignee=me&type=bug&sort=updated&order=asc`; no `category` means open tickets, `category=all` sends none), paging with the cursor is a Load more button, and a header click sorts (`aria-sort`; the same column flips). States: loading, error with the server's reason for a refused filter, none yet (editors get Create ticket), none match (Clear filters), tickets off (admins get a link to settings). `app/tickets.js` holds the address and API query helpers, the `c` shortcut (`watchCreateKey`) and `createTicket`.
- **Ticket view:** the page text through `PageContent` (the same rule as `Page`), `PageComments`, the attachments panel when the page has files, sub-tasks and the merged activity (`app/ticketActivity.js`: field events from the ticket JSON, versions and comments fetched once the ticket has rendered; if either fails the rest is shown with a note). Fields edit in place through PATCH (`FieldRow`: Enter or leaving the editor saves, a select saves on change, Escape cancels, "Saving…" beside the value, the server's reason under the row, the old value back). Viewers get the same panel with no buttons.
- **Create dialog:** plain Markdown text, `c` on the list and the ticket view (not while typing or with a dialog open), Add sub-task sets the parent. What was typed stays when the dialog closes (no "Discard this ticket?" prompt) and is cleared after a ticket is created, which then opens.
- **Page view:** `Page.svelte` replaces its URL with `/s/:key/t/:number` when the page JSON has `ticket` (SPEC §17.6a), so `[[ENG-42]]` and search results land on the ticket view.
- **My tickets and Home:** `/tickets` lists open tickets assigned to you in every space, newest first, with a category select. Home imports `AssignedTickets` after it has rendered; the block draws nothing when empty or loading.
- **Settings tab:** `TicketSettingsPanel` (switch, prefix, locked with the reason once the space has a ticket) and `StatusManager` (Move up and Move down buttons, Edit strip for name and category, Delete with "Move this status's tickets to", Add status).
- **Gotcha:** `Select` with `bind:value` alone did not update in tests; pass `value` and an `onchange` handler (as `AdminUsers` does).
- **Strings:** `strings/tickets.js` (shared words, in the primitives), `ticketList.js`, `ticketScreen.js` (the ticket screen's own few words), `ticketView.js` (fields, activity), `ticketCreate.js`, `ticketSettings.js`.
- **Showcase:** `dev/showcase/TicketsShowcase.svelte` shows every part above in its states (the settings panel and the screens need a server, so the Showcase has `StatusManager` and the presentational parts).

### Built (`web/`, M4 tickets 05 and 07: board, backlog, sprint report)

- **Routes.** `App.svelte`'s `/s/:key/tickets` line became `/s/:key/tickets/*` (no new line): `matchRoute` takes a trailing `*` that matches the bare path and everything below it. `screens/Tickets.svelte` picks the screen from the path: `/tickets/board`, `/tickets/backlog` and `/tickets/sprints/:id` are one screen, `screens/TicketViews.svelte`; anything else under `/tickets/` is the list. `/tickets/epics` belongs to the Epics screen of ticket 06.
- **Why a gate and lazy views.** The first load of a ticket screen is tight, and each distinct lazy chunk, each Svelte runtime helper (an action, `bind:clientWidth`) and each route line grows the shared entry for every screen (`AdminGroupDetail` is at 39.9 of 40 KB). `TicketSpaceGate` loads the space, the settings, the statuses and the sprints and shows the loading, error, not found and "tickets are off" states; the board, backlog and report themselves (`TicketViews` with `BoardView`, `BacklogView`, `SprintReportView` and the dialogs) are one chunk it imports at the same time. Drag uses `app/dnd.js` from an `$effect` with an options function, not `use:drag`, and `Burndown` measures its box with a resize listener, for the same reason.
- **Board.** One column per status, cards in rank order. The active sprint's tickets (`sprint=active`, so its Done cards show), or every open ticket when no sprint runs. Filters (assignee, type, label) live in the address like the list's. Up to 1,000 tickets load (5 pages of 200) and a note says when the board is cut. A move is applied at once and posted with `after` and `before` (the keys of the cards that end up above and below); a failure puts the card back and shows an inline alert (the server's reason for a 422), and while one move is in flight another cannot start. After a move that changes status category the sprints are fetched again so the header's progress is right. A live region announces each move.
- **Drag (`app/dnd.js`).** A mouse drag starts after 5 px, touch and pen after a 250 ms hold (a swipe still scrolls; a non-passive `touchmove` listener stops the scroll once a drag is on); Escape cancels; the click that ends a drag is swallowed; links are not natively dragged. The floating copy is the card's clone moved with a transform; the card's place shows a dashed outline. Drop targets are `[data-drop]` boxes; a target is `{ container, index, before, after }`.
- **Backlog.** The running sprint, planned sprints (by start date, undated last) and the open tickets with no sprint, each with ticket count and points. A row drags onto a box or uses its Move to menu (`PATCH sprint_id`). The API has no order inside a sprint or the backlog, so dropping onto a box is all there is: the box is outlined, there is no insertion line, and a moved row keeps its place in the rank order. Create sprint, Edit, Start (a dialog with the dates; Start sprint is disabled with a note while another sprint runs, and a refusal from the server stays in the dialog) and Complete sprint (the choice of the backlog or a planned sprint).
- **Sprint report.** The header, the burndown (`Burndown`: stepped actual line, dashed ideal line, today, "Left" and "Ideal" at the line ends, `role="img"` with a summary, a hidden table always present and Show as table to swap it in; states for loading, not started, no dates and error) and the sprint's tickets in `TicketTable`. Closed and planned sprints open too; only a running sprint has Complete sprint.
- **Strings:** `strings/ticketNav.js` (tiny, in the list's first load), `ticketGate.js`, `board.js`, `boardParts.js`, `sprints.js`, `backlog.js`, `sprintReport.js`.
- **Tests:** `app/dnd.test.js` (mouse, touch, Escape, click swallowed), `parts/BoardParts.test.js`, `parts/Burndown.test.js`, `screens/Board.test.js`, `Backlog.test.js`, `SprintReport.test.js`. Drag tests fake the layout (`app/dnd.test.helper.js`, happy-dom has none).
- **Showcase:** `BoardShowcase` (cards, columns, a live board), `BoardScreenShowcase` (sprint header, complete dialog, filters, column tabs), `BacklogShowcase`, `SprintReportShowcase`.
- **Not done:** the epic chip on cards and backlog rows (list rows now carry `epic_key`; the chip itself is not drawn), the "Mentions you" chip on cards (list rows have no mention data), a sprint on the create dialog (that dialog is ticket 06's), a hover tooltip on the burndown (the table is the way to read exact numbers), edge scrolling while dragging. Not checked in a browser: touch drag, the look of every part. The 5,000-ticket speed check ran with `scripts/loadtest.py --tickets 5000` (SPEC §17.6c) but is not shown met at ten users on a busy machine.

### Built (`web/`, M4 tickets 07, 08 and 09: epics, sprint field and custom fields on screen)

- **Routes:** `/s/:key/tickets/epics` falls under main's `/s/:key/tickets/*` route; `Tickets.svelte` picks `Epics.svelte` for it. `Epics` is in the 40 KB group of `scripts/budget.mjs`. The Epics screen shows the `TicketsNav` tabs like the list.
- **Epics:** `app/ticketLookups.js` reads `GET .../tickets?type=epic` (200 rows a page, following `next_cursor`); each epic row carries `progress` ({done, total, done_points, total_points}), which `EpicList` shows with `EpicProgress`. There is no read per epic. An epic's own ticket view ("Tickets in this epic", `EpicChildren`) still reads its tickets with `?epic=KEY` (one paged read) and sums them with `progress()`.
- **Ticket view fields:** the Epic row is an `EpicPicker` (a search box over the space's epics, Enter takes the first match, Remove from epic clears) and a Sprint row is a `SprintPicker` (planned and active sprints from `GET .../sprints`; a ticket already in a closed sprint keeps it in the menu; the row's name links to the sprint report). Both lists load when the editor opens. The server's refusal shows under the row. A sub-task names its parent under the key. `FieldRow` now moves focus into its editor when it opens.
- **Create dialog:** Sprint and Epic selects (the Epic select is hidden for an epic), a `initialType` prop (Create epic), and the space's custom fields under a "More fields" disclosure. The lists load the first time the dialog opens; a list that fails says so and the ticket can still be created.
- **Custom fields:** `CustomFieldsManager` in the Tickets tab (add, edit name and select options, Move up and Move down, Delete after a confirm that says the values go; the kind never changes). On the ticket view `CustomFieldRows` edits each kind in place (`app/ticketFieldValues.js` checks number, date and text length first; a select reads its options from `GET .../ticket-fields` because the ticket JSON carries values only; a user uses the assignee lookup). The list has a Columns menu (checkboxes in a popover) and one filter per select field (`field:<id>` in the address and the request). List rows carry their set custom values in `fields`, so `TicketTable` makes no read per ticket; an empty cell shows a dash ("Not set"). The chosen columns are not remembered across reloads.
- **Epic filter:** `EpicFilter` (a `Select` labelled Epic: Any epic, No epic, then each epic as "KEY Title") is in the filter row of the list (`TicketFilters`, when given `spaceKey`) and the board (`BoardFilters`). It reads the epics with `fetchEpics` once when the row mounts, so it adds no request to the first load of the list or board. The choice is `epic=KEY` or `epic=none` in the address and the request (`epic` is one of the keys of `app/tickets.js`); Clear filters removes it. While the epics load, the address's own choice is shown as an option. Strings in `ticketList.js` (`filters.epic`, `anyEpic`, `noEpic`).
- **Strings:** `ticketEpics.js`, `ticketFields.js`, and additions to `ticketView.js`, `ticketCreate.js` and `ticketList.js`. **Showcase:** `dev/showcase/TicketFieldsShowcase.svelte`.
- **Budget at the end (gzipped first load):** Ticket 38.5 KB, TicketList 38.3 KB, Epics 38.6 KB, SpaceSettings 38.4 KB of 40; Page 39.3 KB of 40; Space and Home 34.5 KB of 35.

### Not yet built

- **App modules:** `shortcuts.js`, and `strings/` for every screen except login.
- **Feature layers:** the rest of `parts/` and `screens/` (real Home content), and `editor/`.

### Built (`web/`, ticket 18: create and view a page)

- **Routes (lazy-loaded):** `/s/:key/p/:page` (`Page.svelte`; `:page` is `id-slug`, only the id is used, and a stale slug is replaced with `go(..., { replace: true })` once the page loads) and `/s/:key/new` (`NewPage.svelte`; `?parent=ID` creates under that page).
- **Parts:** `ActorLine` (avatar, "Edited by" or "Created by" on version 1, optional via tag for agents, `vN`, relative time with the exact time in `title`; DESIGN 5.3) and `Breadcrumbs` (`nav` with an `ol`, last item is `aria-current="page"`).
- **App modules:** `time.js` (`relativeTime`, `exactTime`) and `strings/pages.js`.
- **Role handling:** the page response carries the caller's `role`; the New page button is shown to editors and admins only. `NewPage` shows "You can't create pages here" to viewers and the server answers `404` anyway. The empty space's "Create the first page" is now a real link to `/s/:key/new` (the "Coming soon" label is gone).
- **States:** loading rows, 404 ("doesn't exist, or you don't have access"), server error with Try again; the create form keeps the text on failure and shows a title error under the field.
- **Budget:** `Page` first load is 33.9 KB of 35 KB gzipped (after tickets 19 and 20). `PageContent` imports `MermaidBlock` (and with it `Dialog`) and `CopyButton` only when the page has a diagram or a code block. Strings a screen does not show live in their own file so the bundler can leave them out: `strings/editor.js` (edit screen, toolbar) and `strings/tree.js` (page tree) are split from `strings/pages.js`. `AdminAudit` is 35.7 KB of 40 KB with `AuditTable` lazy. Every route added to `App.svelte` grows the shared entry chunk (24.3 KB) for every screen, so check `npm run budget` on each merge.
- **Showcase:** `dev/showcase/PagesShowcase.svelte` (Breadcrumbs nested and top-level, ActorLine for a person and an agent).

### Built (`web/`, ticket 19: page tree)

- **App modules:** `app/spaceTree.svelte.js` (`nestPages`, `ancestorsOf`, `topLevelPages`, and a module-level cache keyed by space key that resets when the signed-in user changes and refreshes after creating a page), plus `tree` copy in `app/strings/pages.js` and `subpages` in `app/strings/spaces.js`.
- **Primitives (`ui/`):** `TreeItem` marks the selected page link with `aria-current="page"` and ignores modifier-key clicks in row activation.
- **Parts:** `PageTree` (built on `ui/Tree`: stream lines, ancestor auto-expansion, keyboard navigation, 300 ms skeleton loading, empty and error states, and `< 1024 px` "Pages" button opening a focus-trapped Escape-closable drawer that closes on page open and returns focus to the trigger), `SpaceTree` (loads `PageTree` lazily via `import('./PageTree.svelte')` and caches the resolved component so screen first loads stay under 35 KB), and `SpaceHome` top-level page list when pages exist.
- **Screens:** `Space`, `Page`, and `NewPage` render `SpaceTree` in a left column at `>= 1024 px` and stack the mobile trigger bar below `1024 px`.
- **Showcase:** `dev/showcase/PageTreeShowcase.svelte` (empty editor/viewer, loading, error, collapsed, expanded, deep nesting, current page, and interactive drawer).

### Built (`web/`, ticket 20: editor and saving)

- **Route (lazy):** `/s/:key/p/:page/edit` (`EditPage.svelte`). It loads the page, shows the title field, the editor, an optional summary field, **Save page** (primary) and Cancel (a link back to the page). Viewers see "You can't edit this page" and no editor is loaded for them. The Page view shows **Edit page** (primary) to editors and admins only.
- **Editor chunk:** `EditPage` loads `editor/Editor.svelte` with `import()` after the page has loaded, with a loading row meanwhile. Tiptap (core, starter-kit, markdown, list, table) and ProseMirror live only in that chunk: about 155 KB gzipped, never part of any screen's first load. `scripts/budget.mjs` prints the chunk's size and fails if any screen imports it statically. `EditPage` itself is 32.5 KB of 35 KB.
- **Parts (`editor/`):** `Editor` (props: `markdown`, `labels`; exports `getMarkdown()` and `focus()`; the surface carries `content` and `editor-surface` classes so `content.css` styles both the page and the editor; task list and selected-cell rules live in the part's scoped style) and `EditorToolbar` (props: `label`, `items` of `{id, label, icon?, text?, pressed?, disabled?, gap?, onclick}`; built on `Toolbar` and `ToolbarButton`).
- **Icons:** the ten toolbar icons live in `editor/icons.js` and register with `Icon` through `extraIcons` (a module export of `Icon.svelte`) when the editor chunk loads, so they cost the first load nothing (adding them to `Icon.svelte` pushed `AdminAudit` over its 40 KB budget).
- **Save:** sends `{title, markdown, summary, base_version}` where `base_version` is the version loaded. On success it goes to the page. On `409` it shows "Not saved: someone saved this page first" with what to do; on any other failure "Not saved. Your changes are still here. Check your connection and save again.". In every failure the editor, title and summary keep their text and Save works again. A `422` shows under the title.
- **Strings:** `strings/pages.js` gains `edit` and `toolbar`; `strings/audit.js` gains labels for `page.created` and `page.updated`.
- **Showcase:** `dev/showcase/EditorShowcase.svelte` (toolbar default, pressed and disabled; the live editor with sample content, loaded lazily; saving button; save-failed and save-refused alerts).
- **Comment box files:** `PageComments` passes `attach.onattached` up to Page, which adds the file to `page.attachments` and loads the Attachments panel, so a page that had no files shows it at once.
- **Not done here:** Mermaid node (ticket 22), callout insert button, a link popover (the link button uses `window.prompt`), table row and column buttons (Tab in the last cell adds a row), autosave to the server (typed text is kept as a draft on this device instead, see "Built (UX round: drafts)"; the leave warning is built).

### Built (`web/`, ticket 23: Obsidian Markdown in the editor)

- **`editor/obsidian.js`** adds the Obsidian syntax to the shipped Tiptap config (`extensions.js` spreads `obsidianExtensions()`), using `markdownTokenizer`, `parseMarkdown` and `renderMarkdown` on each node. Editable: `callout` (attributes `type`, `fold`, `title`; body is real blocks; rendered with the same `callout callout-LOOK` classes as the page, always open, title not editable), `highlight` mark (`==text==`), `footnoteDef` (`[^id]: one line`). Raw atoms with a `raw` attribute written back byte for byte (the `rawInline` and `rawBlock` helpers): `frontMatter` (first block only), `wikiLink` (all forms and `![[embed]]`), `inlineComment`, `commentBlock`, `inlineMath`, `mathBlock`, `blockId`, `inlineFootnote`, `footnoteRef`. Atoms are styled in `Editor.svelte` as code-like text from tokens.
- **The look table** in `obsidian.js` mirrors `look()` in `render.rs`; change both together (DESIGN 5.7).
- **Seam:** `fixtures/obsidian.md` covers every construct above; `roundtrip.test.js` requires the output to equal it, a second pass to change nothing, each construct to load as its own node, ordinary text with `$`, `^` and `==` not to be hijacked, and an edit inside a callout to keep its marker and title. The Rust `fixtures_survive_the_normaliser` test runs over the same file.
- **Gotcha:** `@tiptap/markdown` registers custom tokenizers on a marked instance shared by every editor in the page, so a test cannot build a second editor without the Obsidian nodes in the same file.
- **Editor chunk:** 156.8 KB gzipped (was about 155 KB). Still loaded only with `import()`.
- **Showcase:** `dev/showcase/ObsidianShowcase.svelte` (every callout type, custom title, folded and open, highlight, hidden comment, math, footnotes; then the same syntax in the live editor).
- **Not done here:** callout icons (the page shows the tint and the title word, DESIGN 5.7 mentions a 16 px icon that content.css does not draw yet), editing a callout fold in the editor (the title is editable since the review fixes), multi-line footnote definitions.

### Built (`web/`, ticket 21: save conflicts)

- **Parts:** `DiffView` (props: `diff` as the API's `{inline, lines}`, `mode` `inline` or `raw`; draws `<ins>` and `<del>` or `+`/`-` gutter rows with text interpolation only, never `{@html}`, coloured with the `--add-*` and `--del-*` tokens; says "No differences." for an empty diff; ticket 26 reuses it) and `ConflictPanel` (props: `name`, `via?`, `theirs`, `yours`, `mine`, `busy`, `failed`, `onkeep`, `ontake`; the warning, a Rendered / Raw Markdown choice, Their changes / Your changes tabs, and the bar Copy my text, Take their version (swaps the bar for the `InlineConfirm` "Drop your edits?") and Keep my text (primary)). It decides nothing itself.
- **Edit screen:** a `409` with the diff data replaces the editor with `ConflictPanel`; the title and summary stay. `api.js` hands the 409 body to the caller as `res.conflict`. Keep my text sends the text held in memory with `base_version` = their version; Take their version re-reads the page from the 409 into the editor.
- **Loading:** `ConflictPanel` (with `DiffView`, `Tabs`, `ChoiceGroup`, `CopyButton`, `InlineConfirm`) and `strings/diff.js` are one dynamic import, fetched only on the first conflict, so the EditPage first load moved from 32.5 to 33.5 KB of 35 KB gzipped (the `api.js` change and the lazy import call).
- **Showcase:** `dev/showcase/DiffShowcase.svelte` (inline, raw, no differences, and the conflict screen idle, saving and failed).

### Built (`web/`, ticket 25: move pages)

- **Page view action:** `Page.svelte` shows a ghost **Move to** button beside **New page** for editors and admins only. Clicking it lazily loads `parts/MoveDialog.svelte` via `import()`, keeping `Page.svelte` at 34.8 KB of 35 KB gzipped.
- **Parts:** `TreePicker` (radiogroup of the space's page tree with **Top level** first, 1 px `--line` stream lines, arrow/Home/End keyboard navigation skipping disabled items, loading/empty/error states, and disabled states for the current page `"This page"` and its descendants `"Child of this page"`), and `MoveDialog` (built on `Dialog`: `TreePicker`, `Select` for `First` and `After <sibling>` excluding the moved page, live `"New place:"` breadcrumb preview, `FormAlert` for 422/network errors, Escape closes and returns focus to the trigger, and success toast).
- **Cache and breadcrumbs:** on success, `Page.svelte` updates `page` with the server response (fresh `breadcrumbs`) and calls `refreshTree(spaceKey)` in `app/spaceTree.svelte.js`.
- **Tokens & Strings:** `tokens.css` adds `--picker-max-h` (240 px); `strings/pages.js` adds `pageView.moveTo`; `strings/move.js` holds all lazy `MoveDialog` and `TreePicker` strings so other screens do not grow.
- **Showcase:** `dev/showcase/MoveShowcase.svelte` (interactive `MoveDialog` in ready, loading, tree error, and refused-move states, plus inline `TreePicker` states).

### Built (`web/`, review fixes: shell)

- **Sprint report list (M1):** `fetchTickets` drops `category=all` (the server has no such value); the report's error state shows the server's own words for a 4xx (`cause`), not the network line. Tests: `SprintReport.test.js`.
- **Space home (M2, M8, Minor 5):** see `SpaceRecent` and `SpaceHome` in the Spaces section above. `GET /api/recent` now takes `?space=<key>` (SPEC).
- **Budgets:** the new main-chunk code (title loader, chunk-failure catch) is paid for by moving `create` (Create space dialog) and `home` strings out of `strings/spaces.js` into `spaceCreate.js` and `home.js` (every screen that imports `spaces.js` carried them), by dropping the not-found placeholder from `App.svelte`, and by loading `ErrorState` with `import()` in Space, TicketList and Epics (shown only on failure). After this work the tightest screens are AdminGroupDetail (39.9 of 40 KB), Epics (39.8), TicketList (39.7) and Home (34.9 of 35).
- **Tab titles (M5):** `app/title.svelte.js` (loaded by `App.svelte` with `import()` right after mount, so the main chunk stays small) turns the route into `document.title` (DESIGN 4.7); `titleParts(path, { space, detail })` is the pure part and is unit-tested. The space name comes from `spaceInfo` (the sidebar's cached `GET /api/spaces/{key}`; `loadSpaceInfo` now shares one request between the sidebar and the title). Page, EditPage, History, Diff and Ticket call `setDetail(...)` from `app/titleDetail.svelte.js` (tiny, tied to the path it was set on). Strings: `app/strings/title.js`.
- **A screen that cannot be loaded (M10 client):** after an upgrade, an open tab asks for chunk files that no longer exist. `App.svelte` catches the failed `import()`, shows "This screen couldn't be loaded." in place of the screen and pushes a toast "Tributary was updated. Reload to get the new version." with a **Reload** button (`location.reload()`). The toast module is imported with `import()` at that moment: it is already in the module map (ToastHost loaded it), so it needs no network. Strings: `app/strings/chunk.js`, imported by `App.svelte` itself because the new files cannot be fetched. Test: `app/ChunkFailure.test.js`.
- **Minor fixes:** `TicketsHead` (breadcrumbs, heading with actions, view tabs) is the header of List, Backlog and Epics, so the three views share the Board's order (4, 6); the Diff screen keeps only the breadcrumb as the way back and its restore button reads "Restore version N" (11); `PriorityIcon` already carried its name and a tooltip, now pinned by a test (14); the inbox empty state no longer repeats the intro line (16); the login line names docs and tickets (17); the Connect an agent "It can" list names tickets (4).
- **Unknown route (Minor 7):** the last route `/*` lazy-loads `screens/NotFound.svelte`: the normal `Header`, an `EmptyState` "Page not found" with "Back to Home". Strings: `app/strings/notFound.js`. It has no Showcase entry of its own: it only composes `Header` and `EmptyState`, which have them.

### Built (`web/`, ticket 31: recent changes on Home)

- **Home (`screens/Home.svelte`):** two-column grid when spaces exist (`Your spaces` and `Recent changes`, `var(--column-gap)` apart, stacking with spaces first below 900 px; empty site keeps only the empty-site state). First load is 32.9 KB of 35 KB gzipped.
- **Parts (`parts/`):** `ChangeRow` (page title link to `/s/:key/p/:id-:slug`, muted space name, optional summary, and `ActorLine`) and `RecentChanges` (day-grouped feed via `dayBucket` in `app/time.js`, 300 ms delayed `Loading`, `ErrorState` retry, `EmptyState` with next action, and cursor `Show older changes` pagination with load-more error retry).
- **Strings (`app/strings/recent.js`):** recent-changes copy kept in its own module so other screens' first load stays unchanged.
- **Showcase:** `dev/showcase/RecentShowcase.svelte` rendered in `dev/Showcase.svelte`.

### Built (`web/`, ticket 05 of M2: forgiving search)

- `SearchResults` takes `suggestion` and `partial` (review2 m2): `partial` shows one notice line (DESIGN 5.22); `suggestion` adds one line with a plain link "Search for <suggestion> instead?" (`/search?q=...`, keeping the space) under the no-match empty state. The words typed are never replaced, and the old `exact=1` URL parameter is gone. No new component. Showcase has "No match with a suggested spelling" and "Partial match".

### Built (`web/`, ticket 28: search)

- **Route (lazy-loaded):** `/search?q=&space=` (`Search.svelte`), tracked via `route.search` in `app/router.svelte.js`.
- **Header search & shortcut:** `App.svelte` lazily imports `parts/HeaderSearch.svelte` into `session.search` after login so `Header.svelte` stays minimal and does not inflate any screen's first load. `HeaderSearch` renders `ui/SearchField` (`/` shortcut via `app/shortcuts.js`, ignoring inputs, textareas, selects, modal dialogs, and `contenteditable` / `.ProseMirror` editors) on viewports `>= 640 px` and a search icon link to `/search` below `640 px`. Debounced typing (150 ms) lazy-loads `parts/HeaderSearchPopover.svelte` with up to 5 hits (title matches first) and a link to `/search?q=...`.
- **Parts & helpers:** `app/searchRanges.js` (`splitHighlightRanges`, `hasSearchTerm`), `parts/SearchSnippet.svelte` (renders plain text and `<mark>` elements from ranges, never `{@html}`), `parts/SearchResult.svelte` (title link, space name and key, snippet, `ActorLine`), and `parts/SearchResults.svelte` (count, Space filter `Select`, idle prompt, 300 ms `Loading`, error with retry, no-match message suggesting fewer words or clearing space filter; lazy-loads `SearchResult` and `strings/pages.js` so `Search.svelte` first load is `34.8 KB / 35 KB`).
- **Budget adjustments:** `Page.svelte` lazy-loads `ErrorState` (`34.7 KB / 35 KB`) and `NewPage.svelte` lazy-loads `FormAlert` and `ErrorState` (`33.8 KB / 35 KB`).
- **Strings & tokens:** `app/strings/search.js`; `--search-max-w` (`420px`) and `--search-popover-max-h` (`420px`) in `styles/tokens.css`.
- **Showcase:** `dev/showcase/SearchShowcase.svelte` (header search, empty, loading, results, no match, error) rendered in `dev/Showcase.svelte`.

### Built (`web/`, ticket 26: history and diff)

- **Routes (lazy):** `/s/:key/p/:page/history` (`History.svelte`) and `/s/:key/p/:page/diff` (`Diff.svelte`, query `?from=&to=`). Both correct a stale slug with `replace: true` and show 404/error/loading states.
- **Page view (`Page.svelte`):** adds the ghost **History** button in the title row for all roles (viewers included) and links the version in `ActorLine` to `/diff?to=N`. Lazy-loads `PageContent.svelte` when `page.html` contains `<pre` so `Page` first load stays at 34.4 KB of 35 KB gzipped.
- **Parts:** `VersionTimeline` (1 px `--line` vertical trunk with horizontal side branches for `via` agent versions, checkboxes with the third-tick drop rule, `ActorLine` with `vN` link and summary), `VersionPicker` (`Select` + `ActorLine` + summary or initial-version note), `DiffPanel` (side-by-side From/To `VersionPicker`s, title-change note, Rendered / Raw Markdown `ChoiceGroup`, `DiffView`, and the `RestoreAction` button (confirm `Dialog` with a primary action and an inline failure alert) in the header when the screen passes `onrestore`). `DiffView` adds `aria-label` prefixes on `<ins>` / `<del>` and underlines `<ins>`.
- **Loading & strings:** `app/strings/history.js` is separate from `pages.js`. `History` lazy-loads `VersionTimeline` and `Diff` lazy-loads `DiffPanel` so first loads stay at 33.3 KB (`History`) and 31.6 KB (`Diff`) of 35 KB gzipped.
- **Showcase:** `dev/showcase/HistoryShowcase.svelte` (interactive timeline, From/To diff pickers with view switch, empty, loading and error states).

### Built (`web/`, ticket 22: Mermaid live preview)

- **Page view (`parts/PageContent.svelte`, `parts/MermaidBlock.svelte`, `app/mermaid.js`):** already lazy-loads `MermaidBlock` and `mermaid` (`securityLevel: 'strict'`) only when a diagram is present, keeps source visible on error, and re-renders when `theme.current` / `data-theme` changes. Added explicit test coverage verifying `mermaid` is not imported when a page has no diagram.
- **Editor node view (`editor/mermaidNodeView.js`, `editor/MermaidPreview.svelte`, `editor/mermaidState.svelte.js`):** ProseMirror `Plugin` node view on `codeBlock` leaves non-mermaid blocks as `<pre><code>` and wraps `language === 'mermaid'` blocks with a `"Mermaid diagram"` header, editable `<pre class="mermaid-source"><code>`, and a lazily mounted `MermaidPreview` below (`contenteditable="false"`). Typing updates are debounced 300 ms; syntax errors render `ErrorState` while preserving the last good SVG (or none if never valid); empty source shows a hint; theme changes re-render immediately. Headless editors (`roundtrip.test.js` without `element`) do not mount the preview or import `mermaid`.
- **Round-trip seam (`editor/fixtures/mermaid.md`):** LF fixture with flowchart, sequence, and state diagrams; passes both `roundtrip.test.js` and Rust `fixtures_survive_the_normaliser` unchanged.
- **Strings & budget:** `mermaidEditor` in `app/strings/editor.js`. Lazy editor chunk is 168.3 KB gzipped (not in any screen's first load); `npm run budget` passes across all screens.
- **Showcase:** `dev/showcase/MermaidEditorShowcase.svelte` (live editor plus empty, valid, and syntax-error preview cards) rendered in `dev/Showcase.svelte`.
### Built (`web/`, ticket 29: page trash)

- **Page view (`screens/Page.svelte`):** adds the destructive **Move to trash** button for editors and admins. Clicking it lazily loads `parts/DeletePageDialog.svelte` via `import()`, which names how many child pages in the live tree go with the page (`0`, `1`, or `N`), handles loading/error state, deletes via `DELETE /api/spaces/:key/pages/:id`, refreshes the tree cache (`refreshTree`), and navigates to the parent page or space home.
- **Space settings Trash tab (`screens/SpaceSettings.svelte`, route `/s/:key/settings/trash`):** shown to space admins only; lazily imports `parts/SpaceTrashPanel.svelte` (and `parts/TrashList.svelte` built on `ui/DataTable`) with DESIGN §6 loading, empty, and error states, **Restore** (refreshes the tree cache and reports 422 title collisions in `FormAlert`), and **Purge** behind `ui/ConfirmDialog` (`"This can't be undone."`).
- **Strings:** `app/strings/trash.js` holds all trash dialog, table, and state strings so other screens' first load does not grow; `strings/pages.js` adds `pageView.moveToTrash` and `strings/settings.js` adds `settings.trash`.
- **Showcase:** `dev/showcase/TrashShowcase.svelte` (delete confirm with and without children, trash table, empty, loading, error, restore failure, and purge confirm) rendered in `dev/Showcase.svelte`.
### Built (`web/`, ticket 24: wiki links, backlinks and On this page)

- **Parts (`parts/`):** `OnThisPage` (filters `headings` to h2 and h3, renders anchor links on a 1 px `--line` stream line with a 2 px `--action` active mark, hides when empty), `LinkedFrom` (renders visible backlinks with mono `Tag` for cross-space sources and count label, hides when empty per DESIGN 6), and `RightRail` (composes both and hides when both are empty; stacks with a `--line` top border below 1180 px).
- **Page view (`Page.svelte`):** lays out `.page-layout` as a two-column grid (`minmax(0, var(--content-max)) var(--rail-w)`, `--column-gap` gap) with a sticky `.rail-slot` at `>= 1180 px` and a single stacked column below `1180 px`. `RightRail` and `strings/rail.js` load lazily via `import()` only when the page has h2/h3 headings or `linked_from`, keeping `Page.svelte` first load at 36.7 KB of 40 KB gzipped.
- **Anchor navigation (`app/router.svelte.js`, `Page.svelte`):** `route` tracks `hash` and exports `scrollToHash` (percent-decoding fragments so both `#heading` and `#%5Eblock` scroll to their element `id`); `Page.svelte` preserves `search` and `hash` when correcting a stale slug and scrolls to `route.hash` after the page content mounts.
- **Strings:** `app/strings/rail.js` holds the rail labels so other screens do not grow.
- **Showcase:** `dev/showcase/RailShowcase.svelte` rendered in `dev/Showcase.svelte`.

### Built (`web/`, ticket 30: space delete and restore)

- **Space settings (`screens/SpaceSettings.svelte`):** adds a **Delete space** section below the Details form for space admins only (hidden from viewers and editors). Clicking **Delete space** lazily loads `parts/DeleteSpaceDialog.svelte` via `import()`, requiring exact typing of `space.key` to enable the destructive confirm button, keeping the dialog open with `FormAlert` on failure, and navigating Home (`/`) with a toast on success.
- **Site admin (`screens/AdminSpaces.svelte`, route `/admin/spaces`):** added to `AdminShell` / `AdminNav` (`Deleted spaces`). Loads `GET /api/admin/spaces/deleted` with DESIGN §6 loading (300 ms delay), empty, and error states, rendering `parts/DeletedSpacesList.svelte` (`DataTable` with space name, Mono key, live page count, deleted by, relative time with exact time in `title`, and **Restore** with `FormAlert` on error and toast on success).
- **Strings & budget:** `app/strings/spaceTrash.js` holds all dialog and deleted-spaces strings; `app/strings/settings.js` adds `danger`; `app/strings/admin.js` adds `nav.spaces`; `app/strings/audit.js` adds `space.deleted` and `space.restored` to `filters.actionOptions`. First load: `SpaceSettings` 36.9 KB / 40 KB, `AdminSpaces` 36.2 KB / 40 KB, `Space` 34.7 KB / 35 KB.
- **Showcase:** `dev/showcase/SpaceTrashShowcase.svelte` (typed-confirm dialog success and server-error states, populated `DeletedSpacesList`, restore error alert, empty, loading, and error) rendered in `dev/Showcase.svelte`.

### Built (`web/`, ticket 08: API keys)

- **Profile (`screens/Profile.svelte`):** gets an API keys section below Change password. `parts/ApiKeys.svelte` is lazy-loaded with `import()` after the page mounts, so Profile's first load stays within its 35 KB budget. Profile's main column now uses `--content-max`; its forms keep `--auth-w`.
- **Parts:** `ApiKeys` (loads `GET /api/me/tokens`, revokes; Connect an agent navigates to `/profile/agents/connect`), `ApiKeysPanel` (presentational: loading, error, empty, table with the inline confirm per row, revoking and revoke-failed alert; props `status`, `tokens`, `alert`, `confirming`, `revokingId`, `onconnect`, `onretry`, `onrevoke`). Client names show without versions through `clientName()`.
- **Connect an agent (ticket 12):** lazy screen `screens/ConnectAgent.svelte` at `/profile/agents/connect`: Header, back link, and `parts/ConnectFlow.svelte` (steps 1 to 4; props `person`, `base` (default `location.origin`), `create`, `list`, `pollMs`, `slowMs`, so the Showcase runs it with fakes), `AgentScope`, `ConnectionCheck` (states waiting, slow, connected, revoked, plus `failed`). Polling is one `$effect` whose cleanup stops it when the page is left. The ticket 08 create dialog is gone: one create path.
- **Strings:** `app/strings/apikeys.js`, and `app/strings/connect.js` (one entry per client in `clients`, the prompt, `clientName`, page copy). The top-bar strings moved from `account.js` to `strings/bar.js` so screens that only need the bar no longer load the whole account file (Space went from 35.0 to 34.7 KB, which paid for the new route in the entry chunk). **Showcase:** `ApiKeysShowcase.svelte` (panel in every state) and `ConnectAgentShowcase.svelte` (the live flow with create and check scenarios, every ConnectionCheck state). **Tests:** `parts/ApiKeys.test.js`, `screens/ConnectAgent.test.js`.

### Built (`web/`, ticket 07: Mentioned in)

- **Parts (`parts/`):** `MentionedIn` (renders unlinked mentions under `LinkedFrom` with cross-space mono `Tag`, ghost mini **Link it** button per row for editors and admins only with `Linking…` busy state and `FormAlert` error display, hidden when empty) and `RightRail` (adds `MentionedIn` under `LinkedFrom`).
- **Page view (`screens/Page.svelte`):** includes `page.mentioned_in` in `showRail` / lazy `RightRail` loading; on **Link it**, fetches the mentioning page's current version and calls `POST /api/spaces/:key/pages/:id/link-mention`, showing a toast and refreshing the page/rail on `200`, showing a reload toast on `409`, or showing an inline alert on other errors. `Page.svelte` first load is 37.7 KB of 40 KB gzipped.
- **Strings:** `app/strings/rail.js` adds `mentionedIn`, `mentionedCount`, `linkIt`, `linking`, `linkedToast`, `linkConflict`, `reload`, and link error messages (lazy-loaded with `RightRail`).
- **Showcase:** `dev/showcase/MentionedInShowcase.svelte` (none, some, Link it busy, error) rendered in `dev/Showcase.svelte`.

### Built (`web/`, ticket 06: Quick switcher)

- **Global shortcut (`parts/SwitcherKey.svelte`):** when `session.status === 'in'`, a small window `keydown` listener intercepts `Ctrl+K` / `Cmd+K` (including inside inputs and the Tiptap editor, as Tiptap does not bind `Mod-k`), skips opening if another modal dialog is already open, toggles its `open`, and lazy-loads `parts/QuickSwitcher.svelte` via `import()` on first use. The listener itself comes with `parts/headerLazy.js` (exported as `switcher`, rendered by `App.svelte` as `<session.switcher />`), so it is off the first load (about 0.25 KB gzipped, UX round budget pass): a Ctrl+K pressed before the header's late pieces arrive does nothing.
- **Primitives (`ui/Dialog.svelte`):** gains an optional `initialFocus` CSS selector prop so dialogs can focus their primary input on open instead of the Close button.
- **Parts (`parts/QuickSwitcher.svelte`):** built on `Dialog` (`role="combobox"` input + `role="listbox"` results, up to 8 rows showing title and `space / parent path` in `--ink-muted`), fetches `GET /api/switch` for recent pages before typing, debounces queries by 80 ms while ignoring stale responses, supports `ArrowUp` / `ArrowDown` wrapping, `Enter` to open the active page or `/search?q=...` when empty, `Escape` to close and return focus, and §6 loading (300 ms delay), empty, no-match, and error states.
- **Strings:** `app/strings/quickSwitcher.js` (lazy-loaded with `QuickSwitcher.svelte`).
- **Showcase:** `dev/showcase/QuickSwitcherShowcase.svelte` (recent/empty, loading, results, no match, and error states) rendered in `dev/Showcase.svelte`.

### Built (`web/`, M3 inbox UI: key mark, watch, bell, inbox, watched pages)

- **Key mark (ticket 01):** `AgentMarker` and the `key` icon, used by `ActorLine` (page, History, Diff, Recent changes, Search) and the audit log with its "Agent: <client>" line. `ActorLine` loads `AgentMarker` with `import()` only when `via` is set, so the mark is out of every first load; tests that look for it use `findByRole`.
- **Watch (ticket 04):** `WatchButton` (ghost `Button`, `aria-pressed`, new `aria-pressed` prop and pressed look on `Button`), `Watchers` in `RightRail`, `app/watch.js` (the PUT or DELETE and the toast, imported on the first press), `strings/watch.js`.
- **Bell, inbox, Home (ticket 04):** `BellLink`, `HeaderBell`, `headerLazy.js`, `app/notifications.svelte.js`, `app/inbox.js`, `NotificationItem`, `NotificationList`, `UnreadBlock`, `screens/Inbox.svelte` (route `/inbox`), `strings/inbox.js`. The server rows carry `others_count` and `snippet` (SPEC §16).
- **Watched pages (ticket 04):** `WatchedPages`, `screens/NotificationSettings.svelte` (route `/profile/notifications`, a link on Profile), `strings/notifySettings.js`.
- **Showcase:** `AgentMarkerShowcase`, `WatchShowcase`, `InboxShowcase` and `WatchedPagesShowcase` under `dev/showcase/`.
- **Budgets (bytes gzipped, limit 35 KB = 35840 and 40 KB = 40960):** Space 35798, Home 34919, Page 40381, Inbox 39020, Notification settings 32849. Space has about 40 bytes left: anything new in `App.svelte` or `Header` must be paid for elsewhere.
- **Not built:** the API keys table revision (built on another branch), the email setting.

### Built (`web/`, M3 ticket 02: attachments UI)

- **Session limit:** `GET /api/me` and `POST /api/login` carry `max_upload_bytes`; `session.maxUploadBytes` holds it (25 MB until the first answer). Every size check and "Up to N MB" line reads it.
- **Upload queue (`app/uploads.svelte.js`):** one XHR per file to `POST /api/spaces/{key}/pages/{id}/attachments?filename=<name>` with the raw file as the body and the `X-Requested-With` header the api helper uses. A file over the limit is `too_large` before anything is sent. States: `uploading`, `done`, `too_large`, `failed` (a `413` from the server is `too_large` too), `cancelled`. API: `enqueueFiles(spaceKey, pageId, files, { maxBytes, onDone, onError })` returns one snapshot per file (`id`, `name`, `loaded`, `total`, `state`, `error`, `attachment`); `subscribeUpload(id, fn)` calls `fn` with the current snapshot at once and on every change and returns an unsubscribe; `onUploaded(spaceKey, pageId, fn)` fires with the new attachment of any upload for that page; `uploadsFor(spaceKey, pageId)` lists the unfinished ones; `cancelUpload(id)`, `retryUpload(id)`, `dismissUpload(id)`. Shared by the page view, the editor and, later, the comment composer.
- **Page view:** `Page.svelte` keeps the page-wide drag listener, the hidden file input and the Attach file button; everything else is in `parts/PageAttachmentsPanel.svelte` (state and calls) over `AttachmentSection`, `AttachmentList`, `ImagePreviewDialog` and `TrashedAttachments`, all behind `import()` (the panel loads when the page has files, for space admins, or on the first Attach file click or file drag). Only space admins see Show trashed files and fetch `?trashed=true`; the "Moved to the trash" toast offers Restore to admins only. `AttachmentList`, `TrashedAttachments`, `ImagePreviewDialog` and the editor's `EditorAttachments` take an `agentMarker` snippet; `PageAttachmentsPanel` and `Editor` pass one that renders `AgentMarker` for files with `via`. Page first load: 37.7 KB before M3, 39.1 of 40 KB after.
- **Editor (`editor/`, all in the editor chunk):** `Editor.svelte` takes `attach` (`spaceKey`, `pageId`, `title`, `files`) from `EditPage`; without it (a page with no id yet) the toolbar's Attach file item is off and "Save the page first to attach files." shows. Attach file (paperclip) opens a hidden file input; paste goes through `editorProps.handlePaste` (a pasted file is queued and not pasted as an image link); drop goes through `FileDrop` (overlay variant, which passes the event so the file lands at the drop point). Each file becomes an `uploadPlaceholder` block (`uploadNodeView.js`, `UploadPlaceholder.svelte`: uploading, failed, too large; Cancel upload, Try again, Remove) that follows its upload in the queue and is replaced by an image or a link when it is done; the node writes nothing to Markdown, so an unfinished upload never reaches a saved page. `imageNode.js` adds the inline `image` node (`![alt](/files/<sha256>/<name>)`). `EditorAttachments` shows the page's files (plus any uploaded while editing) with Insert in page, which puts the image or a link at the cursor, or at the end if the cursor was never placed, and toasts.
- **Showcase:** `dev/showcase/AttachmentsShowcase.svelte` (page view parts) and `dev/showcase/EditorAttachmentsShowcase.svelte` (placeholder states, `EditorAttachments`, the editor with and without a page).

### Built (`web/`, M3 tickets 03 and 06: comments and mentions UI)

- **Comments (`parts/`):** `PageComments`, `CommentSection`, `CommentThread`, `CommentItem`, `CommentComposer` as in §5.1. `Page.svelte` gains one `import()` after the page renders and one render line, and loads `PageContent` for pages with a mention. `ActorLine` now imports `AgentMarker` with `import()` when `via` is set: after the AgentMarker merge the Page first load was 40.8 KB of 40, and this brought it to 39.0 KB. `AgentMarker` is still static in `CommentItem` and the other lazy parts.
- **Files in comments:** the composer uses the shared upload queue, imported on the first file. `FileDrop` now stops propagation of drag events it handles, so the page-wide drop look does not appear twice.
- **Search:** `SearchCommentHits` and a `comments` prop on `SearchResults`; `Search.svelte` keeps `res.data.comments`. The header search popover does not show comment matches.
- **Mentions:** `ui/Suggestions`, `MentionPicker`, `MentionWarning`, `app/mentions.js` (`mentionToken`, `applyMention`, `markMentions`, `findPeople`, `namePeople`, `spaceNameOf`), `editor/mentionSuggestion.js`. The picker asks `GET /api/spaces/{key}/people?q=&limit=9` on every change to the word (no debounce; the newest answer wins), drops the signed-in user, and shows 8. The space name comes from `GET /api/spaces` once. The text field keeps its textbox role and carries `aria-activedescendant` and `aria-controls` while the list is open (a combobox role on a textarea is not allowed by ARIA in HTML).
- **Tokens:** `--suggest-w` (340px) and `--suggest-max-h` (320px). `Textarea` gains `readonly`, `onkeydown`, `onkeyup`, `onclick`, `element` (bindable), `activedescendant` and `controls`.
- **Budget:** Page 39.3 KB of 40 (after this ticket; 38.9 on main after the inbox merge), Search 36.6 of 40, EditPage 36.4 of 40, Space 34.86 of 35 (the new lazy parts share `ErrorState` and `Avatar` chunks with the entry screens), editor chunk 181.2 KB (not in any first load).
- **Showcase:** `dev/showcase/CommentsShowcase.svelte` (items, editing, delete, the section in every state, composer, files, search matches) and `dev/showcase/MentionsShowcase.svelte` (Suggestions, MentionPicker, MentionWarning, the picker in a box and in the editor, the chip).
- **Not done here:** comment matches in the header search popover; no `title` with the display name on a mention.

### Built (`web/`, M4 ticket 03: restyle to Reed)

- **Tokens and fonts:** `styles/tokens.css` takes the Reed values of DESIGN §4 (recoloured to the Channel navy and Slate values on 2026-12-21: only values changed, in `tokens.css` alone) (every name kept; new: `--font-wordmark`, `--t-wordmark`, `--t-wordmark-lh`, `--t-wordmark-ls`). `styles/fonts.css` declares Public Sans (variable, latin and latin-ext), Red Hat Mono 400 (latin and latin-ext) and the Source Serif 4 600 wordmark (full latin file, see DESIGN §4.2) from the `@fontsource` packages; `main.js` imports it and the two Atkinson packages are gone from `package.json`. Weight 500 is now 600 everywhere. Fonts are not part of the JS budget.
- **Frame:** `Header` is white with the serif wordmark as the logo (named "Tributary, home"); `AuthLayout` uses the same wordmark at 32 px. The sidebar (`PageTree`) gains `SidebarSpace` (tile, name, "Space · N pages", links to the space home), a Pages section with a hairline, and a foot of `SidebarLink` rows: Recent changes for everyone, Trash and Space settings for space admins. `app/spaceTree.svelte.js` gains `spaceInfo` and `loadSpaceInfo` (one cached `GET /api/spaces/{key}` per space for the name and role). The Tickets section is in `PageTree` but renders only when that space JSON has `tickets_enabled: true`, which the server does not send yet, so nothing shows until the ticket UI work adds the field.
- **Components:** avatars, tree rows and quick switcher rows use `--r-2`; `DataTable` cells 8 px by 12 px; tabs 34 px; `SearchField` on `--sunken` with a `--line` border; page title uses `--t-title`; headings inside page content are 700.
- **Not done:** an avatar menu and an icon theme toggle in the header (the icon set pulled into every first load costs 1.4 KB gzipped and broke the budget); a space switcher; the Tickets rows (Board, Backlog, List, Epics) and the ticket parts of DESIGN §5.25.
- **Budget (gzipped first load, before then after):** Page 39.2 then 39.2 of 40, Space 34.4 then 34.4 of 35, Home 34.3 then 34.2 of 35, EditPage 36.8 then 36.7 of 40, Search 36.9 then 36.8 of 40.
- **Showcase:** `dev/showcase/FoundationsShowcase.svelte` (wordmark sizes, type scale, colour tokens) and `dev/showcase/SidebarShowcase.svelte` (`SidebarSpace` and `SidebarLink` in every state); `PageTreeShowcase` shows the whole sidebar.

### Built (`web/`, review fixes: the editor)

- **M3, callouts survive Enter and have an editable title (`editor/obsidian.js`).** Root cause: a title-only callout (`> [!note] A callout`) loads with one empty paragraph as its body, and Enter or Backspace on that only line made ProseMirror lift the paragraph out, which removes the callout with its type and title. The callout now has a keymap: Enter on the body's only empty line moves the caret to the empty paragraph below the callout (adding one if the document has none), and Backspace there is ignored while the callout has a title. The title is a real text field in the title row (a node view with an `<input>`, label "Callout title", the type word as placeholder), so it is edited in place and written back as `> [!type]+- Title`. Guarded by `editor/callout.test.js` (keys go through the view's key handlers; Tiptap's `keyboardShortcut` command drops selection changes).
- **M4, saving never rewrites untouched Markdown (`editor/sourceKeep.js`, `editor/compactTable.js`).** `Editor.svelte` calls `keepSource(editor, markdown)` after creating the editor; `getMarkdown()` now comes from it. The loaded text is lexed with the editor's own marked lexer into top-level groups (source text plus the nodes each token became). On save, runs of blocks equal to a loaded group are written from the source; the rest go through `editor.markdown.serialize`. Blank lines belong to the block before them, and a token that makes no node (a link reference definition) rides with the block before it. If the groups do not rebuild the loaded document exactly, `ok` is false and the old whole-document serialiser is used (this happens for text with tab characters, which the lexer rewrites; CRLF is read as LF like the server does). It reads three members of `MarkdownManager` that the typings mark private; `@tiptap/markdown` is pinned at 3.35.2 and the rebuild check catches drift. Tables use `CompactTable` (`Table.extend` over Tiptap's `renderTableToMarkdown`, trimmed to `| a | b |` and `|---|---|`, alignment `:--`, `:-:`, `--:`); `fixtures/table.md` is now in that style and `roundtrip.test.js` compares exactly. Guarded by `sourceKeep.test.js` (the repo's own README, DESIGN, SPEC, ARCHITECTURE, FRONTEND, MCP, the vault Guide and every editor fixture load and save byte for byte; one edited paragraph changes only that paragraph) and a case in `Editor.test.js`. The diff screen's views are now named **Words** and **Lines** (`strings/diff.js`): the default view is a word diff of Markdown source, not a rendered page, and rendering both versions to diff the HTML was judged too large for what it adds (DESIGN 5.8).
- **M9, one editor and the page picker.** `NewPage.svelte` loads `editor/Editor.svelte` (and the toolbar strings, and the @ lookups) with `import()` after the space, shows a Loading row meanwhile and an `ErrorState` with a retry if the chunk fails, keeps Create page off until the editor exists, and posts `editor.getMarkdown().trim()`; `?title=` fills the title. The "Content (Markdown)" textarea and its string are gone. The toolbar gains **Insert callout** (`wrapIn('callout')`, so existing text is kept) and **Insert diagram** (a starter `mermaid` block after the current block, or in place of an empty line); the icons `callout` and `diagram` are in `editor/icons.js`. The `[[` picker: `editor/mentionSuggestion.js` now holds both suggestion plugins (`MentionSuggestion`, `PageLinkSuggestion`, sharing `textBefore`); `Editor` takes a `spaceKey` prop (Edit and New page pass it) and imports `editor/PageLinkPicker.svelte` on the first `[[`, which reads titles through `app/pageLinks.js` (`matchPages`, `findPages`: the space's cached tree from `loadTree`, filtered on the client, so there is no new API) and draws them with `ui/Suggestions` (new prop `avatars={false}`). It inserts a `wikiLink` atom, so `[[Title]]` is a link at once and saves as typed. Guarded by `editor/PageLinkPicker.test.js`, `app/pageLinks.test.js`, the toolbar cases in `editor/Editor.test.js` and the New page cases in `screens/Pages.test.js`. Showcase: `dev/showcase/PageLinkShowcase.svelte` (picker states, the missing link in both forms, the live editor) and two new toolbar buttons in `EditorShowcase`.
- **Minor 12, a missing wiki link creates the page.** `PageContent` takes `createIn` (the space key when the reader is an editor or admin), `createTitle` and `missingTitle`; after each render it turns `span.wikilink-missing` (without `data-space`) into `<a href="/s/<key>/new?title=...">` and gives every other missing link the tooltip. `Page.svelte` loads `PageContent` for editors when the HTML has a missing link, and passes `canEdit` as `createIn`. `content.css` keeps the dashed muted look for the anchor too. Guarded by the cases in `parts/PageContent.test.js` and `screens/Pages.test.js`.

### Built (`web/`, review fixes: phone header, dialogs, skip link)

- **Editor state writes (review minor 1):** a focused editor that a Svelte block removes (a save that navigates away, the conflict screen taking its place) fires blur while the block runs; Tiptap answers with a transaction, and the editor's own state writes (`mentionChanged`, the `tick` counter) threw `state_unsafe_mutation`. Both now run through `quiet()` (`untrack`) in `editor/Editor.svelte`. Guarded by `editor/EditorUnsafeWrite.test.js`, which dispatches a transaction inside a block and fails without the fix. The change sits in an editor file; the r-editor worker owns that file.
- **Dialog focus (review minor 8):** `ui/Dialog` focuses `initialFocus`, else the first focusable that is not in its header (so not Close), else the header's own. Confirm dialogs open on Cancel. Guarded by `ui/Dialog.test.js` and `ui/ConfirmDialog.test.js`.
- **Narrow header (review M6):** `parts/HeaderMenu.svelte` is a lazy part (`parts/headerLazy.js` exports it as `menu`, loaded after sign-in and for the forced password change, like the search and the bell). It reads the person, theme and log out from `session` and `theme` (every screen hands Header the same values), so Header passes it nothing: `<session.menu />`, which draws nothing unless `narrow.on` (its module script: `matchMedia('(max-width: 799px)')`, false where matchMedia is missing, so tests set `narrow.on`) or `forced`. Header marks its plain row `data-menu` once the Menu is loaded and its stylesheet hides that row under 800 px, so the first load carries no Menu code. The Menu is a disclosure (button with `aria-expanded`, Escape and click-outside close, Tab leaving closes, 44 px rows), registers its own `menu` icon with `extraIcons`, and reads the unread count from `notices`, which the bell (hidden inside the row, still mounted) keeps fresh. It repeats a few bar strings in `app/strings/headerMenu.js` because importing `bar.js` from it would split `bar.js` into a chunk of its own (about 0.2 KB on every first load). `TicketCard` moves its Move button into the meta row (no absolute position). New: tokens `--phone-frame-w` and `--phone-frame-h`, Showcase `dev/showcase/HeaderMenuShowcase.svelte` (`demo`, `forced`, `unread` and `open` props exist for it). Guarded by `parts/Header.test.js` and `parts/BoardParts.test.js`.
- **Skip link (review minor 9):** `HeaderMenu.svelte` also exports the `skip` snippet from its module script; `headerLazy.js` exposes it as `session.skip` and `Header` renders it first (`{@render session.skip()}`), so it is the first Tab stop of every screen with the header and costs the first load only that call. Its click handler focuses the screen's `<main>`. Login has no header and no link. Guarded by `parts/HeaderSkip.test.js`.
- **Budget (gzipped first load, base then now, KB of limit):** Home 34.5 then 34.6 of 35, Space 34.5 then 34.6 of 35, AdminGroupDetail 39.9 then 40.0 of 40 (40,959 of 40,960 bytes), Epics 39.8 then 39.9, TicketList 39.7 then 39.8, Page 39.3 then 39.4. The margin on AdminGroupDetail is one byte: the next change to a shared chunk needs a matching cut.

### Built (`web/`, review fixes: tickets)

- **Ticket view:** `parts/TicketHeader.svelte` gains **Watch** (`WatchButton`, the page watch route with the ticket's page id, `app/watch.js` loaded on the first press) and, for editors and admins, a destructive **Move to trash**. `screens/Ticket.svelte` lazy-loads `parts/DeletePageDialog.svelte` and `app/ticketTrash.js` on that click, so the screen's first load only grows by a few lines.
- **Move to trash and Undo:** `DeletePageDialog` takes an optional `ticket` (`{ key, subtasks }`) for the ticket wording and shows an **Undo** toast when `ondelete()` returns an `undo` function. `Page.svelte` and `app/ticketTrash.js` return `undo` for space admins only (restore is an admin route); Undo restores, goes back to the page or ticket and says "Restored ...". `ui/toast.svelte.js` `pushToast` takes an optional `duration` in ms (the Undo toast uses 10 000); without it a toast stays until dismissed.
- **Trash list:** `TrashList` shows the ticket key (`TicketKey`) before the title when the row has a `key`.
- **Backlog:** `BacklogView` drops epics from its rows.
- **Tests:** `screens/Ticket.test.js` (Watch, viewer, trash, Undo, refusal), `parts/Trash.test.js` (Undo, key row), `ui/Toast.test.js` (duration), `screens/Backlog.test.js` (no epics).
- **Showcase:** `dev/showcase/TicketTrashShowcase.svelte` (ticket wording and Undo toast).

### Built (UX round: drafts)

Review2 finding N1 (typed text lost without a warning) and n18 (New page did not focus Title). Decisions are in DESIGN §5.6 "Drafts and leaving".
- **`app/drafts.js`:** `readDraft`, `writeDraft`, `clearDraft` and `createDrafts(user, kind, id, { delay, onwrite })`. Entries are `trib:draft:<username>:<kind>:<id>` holding `{ text, title?, baseVersion?, savedAt }`. Kinds and ids: `page` (page id; a ticket is a page, so editing a ticket's title and description is this kind), `newpage` (`<space key>:<parent id or root>`), `ticket` (`new:<space key>`, the create dialog), `comment` (`<page id>:new`, `<page id>:<parent comment id>`, `<page id>:edit-<comment id>`). `createDrafts` writes about 1 s after the last `queue(get)` and again on `pagehide` and `beforeunload`; `get()` answering null removes the draft, throwing changes nothing. Drafts older than 30 days are dropped when read. A storage that throws (full, blocked) gives null reads and `'failed'` writes and never breaks typing; the save state then stays "Unsaved changes".
- **`app/draftSession.svelte.js`:** `draftSession({ user, kind, id, isDirty, snapshot, same })` joins a draft to the leave guard for one editor and gives the screen `state` (`clean`, `unsaved`, `drafted`), `offered` (a stored draft that differs from what the server has), and `mark()`, `restore()`, `discard()`, `clear()` (text saved, box stays in use), `done()` (saved, editor finished) and `stop()` (editor closed with unsaved text: one last write). `parts/DraftNotice.svelte` is the notice with Restore and Discard.
- **Leave guard (`app/leave.js`):** `guardLeave(isDirty)` registers an editor and returns the function that takes it away; any dirty editor is enough. The first guard sets `hooks.ask` on the router and the `beforeunload` prompt; the last one to go removes both, so the router's entry-bundle cost is one hook object, one call in `go()` and one in the `popstate` listener (a few dozen bytes). `go()` asks before a move to another path (a hash or query change on the same path passes); `popstate` asks after the browser moved and, on Keep editing, puts the address back with `pushState`. The question is `parts/LeaveDialog.svelte` (a `ConfirmDialog`), imported and mounted by `askToLeave(proceed, stay)` only when asked; Cancel buttons with changes call `askToLeave` too. If the dialog cannot load, the move goes on (the draft keeps the text).
- **Screens:** `EditPage` and `NewPage` restart the editor with `{#key restoreKey}` on Restore (their editor takes `markdown={initial}`); `Editor.svelte` gains `onchange()` (document changes only). A restored page draft keeps its `baseVersion`, so a page changed since goes through `ConflictPanel`. `CommentComposer` (prop `draftId`), `CommentItem` (prop `draftBase`) and `CreateTicketDialog` keep their own sessions (the dialog's rich editor copies its text out through `onchange` and remounts with `{#key restoreKey}` on Restore, like `EditPage`; Discard this ticket also clears the draft); `CommentSection`, `CommentThread` and `PageComments` pass `draftBase` (the page id) down. Without it (the Showcase) there are no drafts and no guard.
- **Strings:** `strings/drafts.js` (notice, save state, leave question), loaded with the editors.
- **Budget:** `changePassword` and `saveProfile` moved from `session.svelte.js` to `app/account.js` (Profile and Choose a new password import it) so the first load, which holds `session.svelte.js`, has room for the router hook: Home was 36 bytes under 35 KB and Admin group detail 16 bytes under 40 KB before.
- **Tests:** `app/drafts.test.js`, `app/leave.test.js` (router guard: navigate, popstate, URL restored on stay, browser prompt, registry), `screens/EditPageDrafts.test.js`, `screens/NewPageDrafts.test.js` (includes the Title focus), `parts/CommentDrafts.test.js`, `parts/CreateTicketDrafts.test.js`.
- **Showcase:** `dev/showcase/DraftsShowcase.svelte` (notice at three ages, save state, the leave question).
- **Not done:** drafts are not shared across devices or tabs, autosave to the server, an offline queue.

### Built (`web/`, UX round: tickets)

- **Quick create (step 1):** `parts/QuickCreate.svelte` is the Create ticket row (`where`, `onsubmit({ title, type })` answering `{ ok, message? }`, bindable `open` and `title`). `SprintBox` shows it at the end of a box when it gets `onquick` and `canEdit`; `BoardColumn` at the bottom of a column the same way (`canMove`, `onquick`). `BacklogView` and `BoardView` own the create: `app/quickCreate.js` (`quickCreate(spaceKey, body)`, kept out of `app/tickets.js` so the first loads that import it do not grow) posts to the create route and answers a list row built from the response (`page.id`, `page.title`, the ticket fields). A backlog box sends `sprint_id` (none for the backlog); a board column sends `status_id` and the running sprint's id. The empty backlog box lost its own Create ticket button (the row and the header button cover it). Strings: `app/strings/quickCreate.js`. The type select uses `value` and `onchange`, like `CreateTicketDialog`, because `bind:value` on a native select did not update under jsdom.
- **Tests:** `screens/QuickCreate.test.js` (create and stay open, backlog, Escape, blur, error keeps text, offline, viewer, board), `parts/QuickCreate.test.js` (type). **Showcase:** `dev/showcase/QuickCreateShowcase.svelte`.
- **Create ticket dialog (step 2):** `CreateTicketDialog` focuses Title (`Dialog`'s `initialFocus`), loads `editor/Editor.svelte`, `strings/editor.js` and `app/mentions.js` with `import()` when it first opens (like New page; the description is `editor.getMarkdown().trim()`, a plain `Textarea` shows only if the chunk fails), and on Escape, a click outside, Close or Cancel with a title or description typed puts `InlineConfirm` ("Discard this ticket?", Keep editing, Discard) where the buttons were. `Dialog`'s `onclose` reopens it while the confirm shows. `ui/Dialog.svelte`: `.dialog` gets a `max-height` and `.body` scrolls (a few lines of CSS that apply to every dialog; the padding and negative margin keep the focus rings from being clipped); the create dialog's `.actions` row is `position: sticky; bottom: 0`. Tests: `screens/CreateTicket.test.js` (Title focus, editor description, discard confirm).
- **Turn on tickets (step 3):** `parts/SpaceHome.svelte` turns the admin's Turn on tickets link into a button (busy state, an inline alert on failure). The work is in `app/turnOnTickets.js`, loaded with `import()` on the press so Space's first load (33.9 of 35 KB) barely grows: it PUTs `{ enabled: true }` to `/tickets/settings` (the switch's route), sets `tickets_enabled` on the sidebar's cached space info (`spaceInfo(key)`, so the Tickets section appears at once) and pushes the toast with an **Open tickets** action (`go`). Strings: `strings/spaceTickets.js` (kept out of `strings/spaces.js`, which Home loads too). Tests: `screens/Spaces.test.js` (one click, refusal), `screens/TicketSettings.test.js` (the prefix field shows the server's prefix after the switch).
- **Sprint dates (step 4):** `app/board.js` gets `localDay(plus)` (the browser's calendar day as `YYYY-MM-DD`); `today()` now uses it, so "days left" no longer lags a day east of UTC. `SprintDialog` prefills Starts on = `localDay()` and Ends on = `localDay(14)` for create and start when the sprint has no dates. Tests: `parts/SprintDialog.test.js` (clock faked with `vi.useFakeTimers({ toFake: ['Date'] })`), `screens/Backlog.test.js`.
- **Burndown in local time (step 5):** `SprintReportView` asks for `.../burndown?today=<localDay()>` and, if the server answers 400 (a clock more than a day off), asks again without it; `Burndown`'s default `today` is `localDay()`. Server: `GET .../burndown?today=` (SPEC 17.1). Tests: `screens/SprintReport.test.js`.
- **Watch toggle (step 6):** `WatchButton` takes `label` (Watch) and `onLabel` (Watching, defaults to the same label); `PageActions` takes `watchingLabel`, `TicketHeader` and `Page` pass `t.watching` (new in `strings/pages.js` and `strings/ticketScreen.js`). `ui/Button.svelte`: a ghost button with `aria-pressed="true"` gets `border-color: var(--action)`. `app/watch.js` `setWatch(url, want, watchers, what = 'page')` and `strings/watch.js` `off(what)` name the page or the ticket in the toast. Tests: `parts/WatchButton.test.js`, `screens/Pages.test.js`, `screens/Ticket.test.js`.
- **Toasts (step 7):** `ui/toast.svelte.js` `pushToast` replaces the toast list with the new one (one on screen); the timer of a `duration` toast removes only its own id. Test: `ui/Toast.test.js` (replace, the 10 s timer, a later toast surviving an older timer).
- **Budget (gzipped first load, bytes of limit):** measured with `node scripts/budget.mjs` after step 7. Before the round: Home 35.0 of 35, AdminGroupDetail 40.0 of 40, Epics 39.9, Page 39.8, TicketList 39.8, Ticket 39.0, Space 33.7, TicketViews 36.3. After: Space 33.9, Home 35.0 (35,793 of 35,840), AdminGroupDetail 40.0 (40,920 of 40,960), Epics 40.0 (40,933), TicketList 39.9, Page 39.8, Ticket 39.1, TicketViews 36.5. Quick create, the create dialog's editor and Turn on tickets all load with `import()`. These margins are tens of bytes: the lazy chunks' file names are inside the entry chunk, so any change to a shared module can move a screen by a few bytes either way.
- **Showcase:** `dev/showcase/QuickCreateShowcase.svelte`; the watch and tickets showcases gained the new labels and the discard strip.

### Built (`web/`, UX round: people)

- **People picker (item 2):** `parts/PeoplePicker.svelte` (props `label`, `hint`, `error`, `name`, bindable `value` (always the username), `onpick(person)`, `search(query)` answering `{ ok, people }`, default `app/people.js` `searchPeople` = `GET /api/people`). A combobox: it wraps `ui/Input` and `ui/Suggestions`, and sets `role`, `aria-autocomplete`, `aria-expanded`, `aria-controls` and `aria-activedescendant` on the inner input from an effect (so the shared `ui/Input` chunk did not grow); a polite status counts the results. Enter on an exact username is left to the form. Strings: `app/strings/people.js`. Used by `parts/SpaceMembers.svelte` (Add a person) and by the new `parts/GroupAddMember.svelte` (Add a member on Group detail), which `screens/AdminGroupDetail.svelte` loads with `import()` because that screen sits at its 40 KB limit; the form's state and styles moved out of the screen with it.
- **Sign-in links (item 3):** `screens/Welcome.svelte` (`/welcome/:token`, signed out; states checking, ready, invalid, error) is opened through `screens/Auth.svelte`, one chunk with Login, so the route costs the main chunk a few bytes instead of a new set of chunk names (Home had 21 bytes of margin). `parts/CreateUserDialog.svelte` gains a ChoiceGroup (Sign-in link default, Temporary password); `parts/SecretDialog.svelte` shows a new link or password from User detail (`Make a sign-in link`, `Reset password`) through `ui/SecretReveal`. Strings: `app/strings/signin.js`. `App.svelte` treats `/welcome/...` as an open path (no redirect to Login).
- **Space settings header (n2):** `screens/SpaceSettings.svelte` passes `adminHref` and `adminLabel` to `Header` like Home, Space and the other screens, so site admins see Administration there too. Guarded by `Space settings header` in `screens/SpaceSettings.test.js`.
- **Admin dates (n14):** `screens/AdminUsers.svelte`, `parts/AuditTable.svelte` and `screens/AdminUserDetail.svelte` use `relativeTime` / `exactTime` from `app/time.js`.
- **Unknown CLI command (n17):** server side, see SPEC §15 (`trib <word> --help`).
- **Budget:** Home 35837 of 35840 bytes (was 35819 before this round's `App.svelte` change; `r.load &&` dropped from the route lookup, every route has `load`). AdminGroupDetail 40926, AdminUserDetail 40896 of 40960.
- **Tests:** `parts/PeoplePicker.test.js`, a pick-and-add case in `screens/SpaceSettings.test.js` and `screens/AdminGroups.test.js`, `screens/Welcome.test.js` (valid, expired, error, password rules), and the link flows in `screens/AdminUsers.test.js`. **Showcase:** `dev/showcase/PeopleShowcase.svelte` (idle, no match, loading, failed, field error) and `dev/showcase/SignInLinkShowcase.svelte` (Create user choice, link result, Welcome states).

### Built (UX round: mobile)

- **Narrow flag.** `app/viewport.svelte.js` exports `narrow` (`{ on }`), true under 800 px, the same width where the header folds into Menu. Parts that fold on phones read it; tests set `narrow.on` directly (no matchMedia in jsdom). `HeaderMenu` keeps its own copy of the same query.
- **Filters sheet.** `TicketFilters` and `BoardFilters` keep their controls in one snippet and render it either in the filter row (wide) or inside `parts/FilterSheet.svelte` (narrow): a "Filters" button with the active count (`countActive`: every key but the sort, and the default open category does not count), and a `ui/Dialog` sheet with Clear all and Done. The Dialog loads with `import()` on the first tap, so TicketViews pays only for the small button part. Strings: `app/strings/filterSheet.js`. The controls scroll inside the sheet (`max-height` of 85 dvh minus the `--sheet-chrome` token), so `ui/Dialog` is unchanged. Test: `parts/FilterSheet.test.js`. Showcase: `dev/showcase/MobileShowcase.svelte`.
- **Page actions.** `parts/PageActions.svelte` now draws the whole title-row action set (it was Watch and Attach file; History, Move to, New page, Move to trash and Edit page moved in from `Page.svelte`, which opens the Move and Delete dialogs through `onmove` and `ondelete`). Wide: the same row as before. With `narrow.on`: **Edit page** and a `ui/Menu` "More" holding Watch (Stop watching when on), Attach file, History, Move to, New page and Move to trash (danger, last). The buttons show only when `pagePath` is passed (the Showcase's old Watch and Attach examples still work). Strings: `app/strings/pageActions.js`. Page first load did not grow. Test: `parts/PageActions.test.js`.
- **Search field placeholder.** The header search's placeholder is "Search" (`app/strings/search.js`; the accessible label is "Search pages and tickets" since review3 r5; counts and empty states say "results"), so it fits at 800 px. `ui/SearchField` is unchanged: a container query that hid a too-narrow placeholder cost every first load about 90 bytes (Epics went over budget), so it was dropped.
- **Task boxes.** The server (`domain/markdown/render.rs`) writes `class="task-list-item-checkbox" data-line="N"` on each box, `N` being the Markdown line of its `[ ]` (SPEC 7). `PageContent` takes `ontoggle(line, checked)` (only editors get it): it enables the boxes, names each from its item's text, turns every box off while a tick saves, puts a refused box back and returns the focus to the saved box's new copy. `Page.svelte` loads `app/taskToggle.js` on the first tick: `tickLine` changes that one line, `tickTask` saves it through the page update with the current version, and shows the "This page changed" toast with Reload on a 409. `Page.svelte` also loads `PageContent` when the page has task boxes, so every reader gets named boxes. New token `--target-min` (24 px). Tests: `app/taskToggle.test.js`, `screens/PageTasks.test.js`, and the Rust `task_boxes_*` tests.
- **Breadcrumb names (TRIB-77).** `Breadcrumbs` items may carry `space: true` with the space key as `label`; the crumb then shows `spaceInfo(key).name` (the cached read the tab title already asks for on every space route) and falls back to the key until it arrives; the key is not shown after that (a tooltip cost the Epics first load bytes it does not have). The `/` separators moved from markup to CSS (`::after`, empty alt text) to pay for it. Page, History, Diff, `TicketsHead`, `SprintHeader` and `TicketHeader` pass `space: true`. Test: `parts/Breadcrumbs.test.js`.
- **Agent marker text and targets.** `AgentMarker` shows `via <key name>` after the icon (`compact` hides it; the file rows pass it), and the button is at least `--key-mark` (now `var(--target-min)`, 24 px) square with the 44 px `::after` on coarse pointers. The byline's `vN` link is the same size. Both carry the class `target-min`, which the tests look for. Tests: `parts/AgentMarker.test.js`.

### Built (`web/`, UX round: search and linking)
- **Ticket rows (review2 n7):** `ChangeRow` (Home and space home recent changes) and `SearchResult` read the optional `ticket` (`{key, number, type}`) of the API row. A ticket shows `TicketTypeIcon` and `TicketKey` before its title and links to `/s/<space>/t/<number>`; a page row is unchanged. Both parts already load behind `import()` (`RecentChanges` from Home and `SpaceRecent`, `SearchResult` from `SearchResults`), so the icon, the key and `strings/tickets.js` add nothing to Home, Space or Search first loads. Guarded by `parts/TicketRows.test.js`. Showcase: `dev/showcase/SearchLinkingShowcase.svelte`.
- **Tickets in the `[[` picker (review2 n6):** `editor/PageLinkPicker.svelte` shows the pages from the tree, then up to five tickets from `findTickets(spaceKey, query)` in `app/pageLinks.js` (`GET /api/search?q=&space=&limit=50`, rows with a `ticket`; 150 ms after the last key, never for an empty query, failure means no tickets). `ui/Suggestions` gained an optional `lead(option)` snippet drawn before the row text; the picker passes the `TicketTypeIcon` and `TicketKey`. Rows carry `group` ("Pages", "Tickets", `groupPages` and `groupTickets` in `strings/editor.js`) only when both kinds are listed. Budget note: Home sits at 35,832 of 35,840 bytes and the entry chunk's chunk-file hashes move every first load by about 10 bytes, so a new string or import in `strings/tickets.js` (it is in the entry chunk) or a new shared module can push Home or AdminGroupDetail over; the picker therefore keeps its strings in `strings/editor.js` and tests for a word with an inline regex instead of importing `app/searchRanges.js`. The picker chunk loads on the first `[[`, so no first load changes. Strings: `groupPages`, `groupTickets` in `strings/editor.js`. Guarded by `editor/PageLinkPicker.test.js`. Showcase: `dev/showcase/SearchLinkingShowcase.svelte`.

### Built (polish round: onboarding and shared computers)

Review3 findings r1, r6, r7, r9 and n14. Decisions are in DESIGN §5.3 (exact time), §5.6 (Log out and drafts), §5.14 (focus) and §5.16a (audit cells).
- **Log out and drafts (r1):** `logOut` in `app/session.svelte.js` runs `session.leave` when it is there, else `finishLogOut` (the plain POST and sign-out). `session.leave` comes from `parts/headerLazy.js` with the header's other late pieces (so the main chunk gained only a few dozen bytes) and does `import('../app/logout.js')` at Log out time. `app/logout.js` counts this person's live drafts with `draftKeys(user)` (new in `app/drafts.js`; it drops expired ones) and, if there are any, mounts `parts/LogoutDraftsDialog.svelte` on `document.body` with `mount`; the dialog calls back `onlogout(remove)` (Delete drafts: `deleteDrafts(user)` then `finishLogOut`) and `onclose` (unmounts after the dialog has handed focus back). Cancel, Escape and Close keep the person signed in. Strings: `strings/logoutDrafts.js`, loaded with the dialog. `ui/Dialog.svelte`'s footer now wraps (`flex-wrap`) so three buttons fit a phone. Both Log out buttons (the header row and the phone Menu) call the same `logOut`. If `session.leave` is not loaded yet (a click in the first moments after sign-in) Log out just logs out and the drafts stay.
- **Tests (r1):** `app/logoutDrafts.test.js` (no drafts: no dialog and another person's draft stays; expired draft not counted and swept; count named and Delete removes only this person's keys; Keep keeps them; Cancel and Escape stay signed in), `parts/LogoutDraftsDialog.test.js`. Showcase: `dev/showcase/LogoutDraftsShowcase.svelte` (one and three drafts).
- **Login and Welcome focus (r6):** both screens focus the first input of their form once it is drawn (`form.querySelector('input')`); Welcome reads `username` from `GET /api/welcome/<token>` (SPEC §13; `domain::welcome::peek` now answers the display name and the username) and shows `strings/signin.js` `welcome.username(username)` under the greeting. Tests: `screens/Login.test.js`, `screens/Welcome.test.js`, `api/people_test.rs`, `domain/welcome.rs`.
- **Create user focus (r7):** after Create user succeeds (link or temporary password) `parts/CreateUserDialog.svelte` moves focus to the Copy button of the result, as Make a sign-in link does (the Create user button that had focus is gone). Tests: `screens/AdminUsers.test.js`.
- **Audit empty cells (r9):** `parts/AuditTable.svelte` draws `<span class="sr-only">none</span>` (`strings/audit.js` `table.none`, now lower case) for a missing space, target, change or IP, and hides the IP row in the details panel. The word came from the web formatting (`t.none`), the server sends `null`. Test: `parts/AuditLog.test.js`.
- **Exact time (n14):** `exactTime` in `app/time.js` formats with `toLocaleString('en', { month: 'short', day: 'numeric', year: 'numeric', hour: 'numeric', minute: '2-digit' })`. All callers are tooltips and one hint, none needed seconds. Tests: `app/time.test.js`, `screens/AdminUsers.test.js`.

### Built (polish round: tickets, item 1 and 2)
`EditPage` also serves `/s/:key/t/:number/edit` (ticket mode): it loads `GET /api/spaces/{key}/tickets/{number}`, uses `editTicket` strings from `strings/editor.js` over the page words (heading, Save ticket, summary hint, loading, refusal), passes `ticket` to the editor (`persistTicketHint`, `unsavedTicketHint` in `strings/attachments.js`) and returns to `/s/{key}/t/{number}`. The old page edit route of a ticket moves to the new one with `go(..., { replace: true })` when the page JSON carries `ticket`. The ticket header's Edit button and the tab title (`Edit · <title> · <space>`) follow. `CreateTicketDialog` puts its buttons in the `Dialog` footer snippet; `ui/Button` gets a `form` prop (id of a form elsewhere). Guarded by `screens/EditTicket.test.js`, `screens/CreateTicket.test.js`, `app/title.test.js`.

### Built (polish round: tickets, item 3 and 4)
`PriorityIcon` has a `word` prop: glyph plus the written priority as one `role="img"` named "Medium priority" (glyph and word `aria-hidden`), used by `TicketTable` and `TicketCard`. `TicketTable` renders one compact row per ticket (`<ul>`, the title link stretched over the row) while `narrow.on` is true (under 800 px; the `compact` prop forces either layout for the Showcase); the old 639 px stacked-table CSS is gone. Token `--row-phone-h`. Guarded by `screens/TicketList.test.js`, `parts/TicketPrimitives.test.js`, `parts/BoardParts.test.js`. Showcase: `dev/showcase/TicketRowsShowcase.svelte`.

### Built (polish round: words)
- **Quick switcher tickets (review3 r4):** `QuickSwitcher` reads the optional `ticket` of each `/api/switch` row and shows `TicketTypeIcon` and `TicketKey` before the title, opening `/s/<space>/t/<n>` for a ticket. The prompt reads "Jump to a page or ticket". It loads lazily, so no first load grew.
- **Search wording (review3 r5):** counts and empty states in `app/strings/search.js` say "results" ("3 results", "No results for ..."), because tickets are in the list. The header box keeps the visible placeholder "Search" and is named "Search pages and tickets" for assistive tech.

### Built (growth round: ops)
- **Export space:** `parts/ExportSpace.svelte` (heading, one line, a `Button` link with `download` to `/api/spaces/<key>/export.zip`), rendered by `SpaceSettings` between the details form and Delete space for space admins only. The link is a styled `<a download>` rather than a `Button`: the router skips links with `download` so the browser saves the zip, and `Button` takes no such prop (adding one grew Epics, which has no room). Strings are `exportSpace` in `app/strings/settings.js`. Showcase: `ExportSpaceShowcase.svelte`. No loading or error state: a plain link has none.

### Built (polish round: merge)

- **Keep both changes:** `ConflictPanel` takes `merged` (the 409's `merged`, null by default) and `onboth`. With a merged text the bar starts with a primary **Keep both changes** (described by the one-line hint, `aria-describedby`), and Keep my text turns secondary; without it the screen is unchanged. `EditPage` passes `conflict.merged` and saves it through the same path as Keep my text (`base_version` = their version, draft cleared on success, a new 409 shows the screen again). Strings `both`, `bothHint` in `strings/diff.js` (lazy with the panel, so the EditPage first load only gains the two props and one callback). Guarded by `parts/ConflictPanel.test.js` and `screens/EditPage.test.js`. Showcase: `DiffShowcase.svelte` (conflict with a merge).

### Built (growth round: reports)

- **Reports tab (step 1):** `TicketsNav` has a fifth tab, Reports (`/s/:key/tickets/reports`), built from one `PATHS` map so the tab costs a few bytes on the ticket list and Epics first loads. `Tickets.svelte` sends the path to the `TicketViews` screen, whose gate shows the heading "Reports" and opens `parts/TicketViews.svelte` (one chunk, now with `ReportsView`). `ReportCard` is the frame of one report (question heading, summary sentence, `controls`, the chart, a legend, and the numbers under a native "Show the numbers" disclosure; loading, error and empty states). Strings: `app/strings/reports.js`. Chart colour tokens `--chart-todo`, `--chart-progress`, `--chart-done` (renamed in fix round 4; the chart classes `low`, `mid`, `high` keep their names) are in `tokens.css` (values and the 3:1 rule in DESIGN §5.25). Showcase: `dev/showcase/ReportsShowcase.svelte`. Test: `screens/Reports.test.js`.
- **Velocity and flow (steps 2 and 3):** `ReportsView` loads both reports on its own (one failing leaves the other readable). `VelocityChart` (grouped bars, a native `<title>` tooltip on each, a zero draws no bar) and `FlowChart` (stacked areas, a `ChoiceGroup` for 14, 30 or 90 days; a new range keeps the old chart and shows "Updating…" until the numbers arrive; the request carries `today=` like the burndown and asks again without it on a 400) are SVG drawn at the card's width, colours from `--chart-*` only. `app/chart.js` holds the shared helpers (`scale`, `barPath`, `fitWidth`, `clip`, `fmt`). **No Svelte action** (`use:`) in the charts: its runtime function grew every first load by about 75 bytes; the width is measured in an `$effect` over `bind:this`, as the burndown does. Showcase: `ReportsShowcase` (card, velocity and flow, every state). Tests: `screens/Reports.test.js`, `parts/VelocityChart.test.js`, `parts/FlowChart.test.js`.
- **Interactive elements on the tab:** the Reports tab link (goes to `/s/:key/tickets/reports`), the time range radios (refetch the flow), "Show the numbers" (opens the table), "Try again" on an error (loads that report again), "Open the Backlog" on the empty velocity card (link). The charts themselves are images with a text summary and a table, not controls.

### Built (growth round: writing)
- **Templates:** `parts/StartFrom` (a `ui/Select` with Blank, this space's templates, then the built-ins, `InlineConfirm` before replacing typed text, Loading and an error with Try again) loads lazily on `NewPage` from `GET /api/spaces/{key}/templates`; picking one fills the editor through `initial` and `restoreKey`, and the create call sends `template_date` (the person's local date) so the server fills `{{date}}`, `{{title}}` and `{{author}}`. `PageTree` adds a `tag` to template pages and `ui/TreeItem` shows it as a small bordered label (named with the title through `aria-labelledby`). Strings in `strings/startFrom.js`.
- **More menu:** `PageActions` has a ghost More menu on wide screens (the same items sit after History in the narrow one): Comment on selection, Use as a template, Download Markdown (`parts/MenuLink`, a menu item that is a real link with `download`), Print or save as PDF. Strings in `strings/pageActions.js`.
- **Comments on selected text:** `parts/InlineComments` (loaded by `PageComments` on the first selection or when the page has anchored threads) tracks the selection in the content, shows the floating Comment button (mouse down does not take focus; Ctrl+Alt+M does the same) and wraps anchored text in `mark.inline-mark` (focusable; click or Enter opens its comment). `app/anchors.js` builds and finds anchors over the text nodes (quote plus up to 32 characters either side); `app/inlineSelection.svelte.js` is the small shared state between the menu item and the part. `CommentComposer` takes a `quote` (shown by `parts/InlineQuote` with Remove quote), `CommentItem` shows the quote, Show in page, the "changed" message and Resolve or Reopen, and `CommentSection` folds resolved threads under "Resolved comments (n)". Strings in `strings/comments.js` (`inline`).
- **Print:** `styles/print.css` (imported by `main.js`) hides everything but the title, a version line and the content; `PageActions` adds the version line, link addresses and the light theme on `beforeprint` and undoes them on `afterprint`.
- **Budget:** every new part is lazy. Each new lazy chunk adds a few bytes to the entry (Vite's preload map), so the new parts share one strings file and `TreeItem` names its tag by an id that may not exist. Guarded by `screens/NewPageStartFrom.test.js`, `screens/PageWriting.test.js`, `screens/PageInlineComments.test.js`, `parts/PageActions.test.js`. Showcase: `dev/showcase/WritingShowcase.svelte`.
### Built (growth round: tickets, item 1: links)
- **Parts:** `TicketLinks` (the Links section: groups by phrase, rows like the sub-task rows, Remove for editors), `TicketLinkPicker` (kind select and a ticket search through `findTickets`, the `[[` picker's search; a click or Enter links), `BlockedMark` (glyph and the word, one `role="img"` named "Blocked by ENG-3, ENG-9"). Words in `app/strings/ticketLinks.js` (the Links section, the picker and the `link` activity sentences used by `ticketActivity.js`). The words of `BlockedMark` are in the component itself, an exception to the strings rule: a strings file of its own put one more chunk name in the list screen's first load, which has no room.
- **Wiring:** `Ticket` imports `TicketLinks` with the other parts after the ticket loads, passes `ticket.links`, and after a change (the routes answer `{links}`) shows them at once and reads the ticket again for the new activity line. `TicketCard` and `TicketTable` (desktop cell and phone row) draw `BlockedMark` from the row's `blocked_by`; both are already lazy, so the list's first load did not grow for it. Keep new strings out of `ticketView.js`, `ticketList.js` and `strings/tickets.js`: Epics, Home and the list share them and have 15 to 120 bytes of room. The picker uses a plain `value` and `onchange` on `Select`, not `bind:value` (a bound select did not report its change).
- **Showcase:** `showcase/TicketLinksShowcase.svelte` (editor, viewer, empty, picker, the marker alone, on a card, in both list layouts).
- **Tests:** `parts/TicketLinks.test.js` (groups, read-only, Remove both directions and its refusal, Link ticket with direction, Enter, refusal, Escape, no match, the marker on card, table and phone rows).

### Built (growth round: tickets, item 2: bulk edit)
- **Parts:** `TicketTable` owns the selection when it gets `canEdit` and `onchanged` (a checkbox per row, one in the header for the rows shown, Escape clears, rows that leave the list leave the selection) and loads `TicketBulkBar` with `import()` on the first selection. The bar has the menus (Status, Assignee, Sprint and Priority), Move to trash with `InlineConfirm`, Clear and the toast with Undo. Without those two props nothing changes, so My tickets and the sprint report are as before. `TicketList` passes `spaceKey`, `canEdit` and `onchanged` and costs 14 bytes of its first load; a part of its own (a wrapper around the table) cost 50 more and moved Epics over its limit, because every new lazy chunk adds its name to the lists of the screens that load it.
- **Assignee menu, not the picker:** the bar's Assignee menu lists Assign to me, Unassign and up to eight people of the space (`findPeople` with an empty query). `AssigneePicker` is not used there: importing it from one more lazy part split it out of the create dialog's chunk and added its name to Epics' first load (15 bytes of room before, 35 over after).
- **Logic:** `app/ticketBulk.js` (the route calls and the Undo, one call per distinct earlier value). Words in `app/strings/ticketBulk.js`, loaded with the table and bar only.
- **Showcase:** `showcase/TicketBulkShowcase.svelte` (the bar, the table and the phone rows with checkboxes).
- **Tests:** `parts/TicketBulk.test.js` (no boxes for viewers, select, select all, Escape, phone rows, a status change with its toast and Undo, assigning, one undo call per earlier value, a refusal, trash with its confirm).

### Built (growth round: tickets, item 3: saved filters)
- **Part:** `SavedFilters` (Save filter and Saved filters: the name panel, the list panel with Open, Rename, Delete). `TicketFilters` loads it with `import()` once it has a `spaceKey` and draws it at the end of the filter controls, so it is in the phone filter sheet too; opening one calls the row's `onchange(filtersFromSearch(query))`, which the list turns into its address. The list is read when the menu opens, never before. Words in `app/strings/savedFilters.js`. `TicketList` did not change for this item.
- **Showcase:** `showcase/SavedFiltersShowcase.svelte` (no server there, so the list menu shows its error state).
- **Tests:** `parts/SavedFilters.test.js` (save with the current query, a refusal, open sets the query, empty and error, rename, delete after the strip).

### Built (fix round 4: bulk edit and focus)
- **Bulk bar:** `TicketTable` draws `TicketBulkBar` after the list (after the table, after the phone cards) in a `position: sticky; bottom: 0` wrapper, so it stays at the bottom of the screen while anything is selected and never shifts a row. A hidden polite live region in the table says "2 selected. The actions are at the bottom of the list." for the first selection and "2 selected" after. `Popover` and `Menu` take an `up` prop (the panel opens above its button); the bar menus use it. The bar's visible count is no longer a live region.
- **Trash wording:** the bulk confirm says "A space admin can restore them (it) from the trash", like the single dialog.
- **Toast:** `toast.svelte.js` keeps the timer per toast and `holdToast(id, held)` pauses it; `Toast` calls it while the pointer is over it or focus is inside it, and the full time runs again when both are gone. `pushToast` takes `focus` (focus the first button when it appears) and `onescape` (runs after Escape inside the toast dismissed it). After a bulk change that offers Undo focus goes to Undo; Undo swaps the toast for "Changed back." (5 s, no button) or "Not changed back. Check your connection and try again." (stays); after trash, after Undo and after Escape focus goes to the select-all box (the first row box on the phone list), looked up after the list reloads.
- **Focus:** `SavedFilters` returns focus to the Save filter button after a save; `CommentItem` moves focus to the next thread's first button after Resolve or Reopen, or to the Comments heading (`tabindex="-1"`) when there is none.
- **Showcase:** the bulk section text names the new placement; `showcase/ToastStatesShowcase.svelte` pushes the Undo, "Changed back." and "Not changed back." toasts.
- **Tests:** `parts/TicketBulk.test.js` (bar after the list and the phone cards, live region, trash sentence for one and several, focus on Undo, "Changed back.", failed Undo, Escape, focus after trash), `ui/Toast.test.js` (pause while hovered or focused, focus and Escape), `parts/SavedFilters.test.js`, `parts/CommentSection.test.js`.

### Built (fix round 4: export)
- **Ticket More menu:** `TicketHeader` (loaded with `import()`, so Ticket's first load is unchanged) gets the page view's `Menu`, `MenuItem` and `MenuLink` with **Download Markdown** (`/api/spaces/<key>/tickets/<number>/markdown`) and **Print or save as PDF** (`print()`). The words are the page More menu's (`strings/pageActions.js`, loaded with the header, not with the screen). It also sets the light theme on `beforeprint` and puts the person's theme back on `afterprint`.
- **Print:** `Ticket.svelte` marks its root `layout ticket-view`; `styles/print.css` has the ticket rules (DESIGN 5.25, Ticket print). Field values and the status are buttons, so their chrome is flattened (`.edit`, `.trigger`) and the status chevron is hidden; every other button, the title-row actions, the breadcrumbs, the comment composer, the hints and the Activity list are hidden.
- **Showcase:** the ticket title row in `showcase/TicketTrashShowcase.svelte` shows More (editor and viewer rows).
- **Tests:** `parts/TicketHeader.test.js` (items and the download link, Print calls `window.print`, viewers get More, the light theme while printing, and a guard on the ticket print rules and the `ticket-view` class); `screens/SpaceSettings.test.js` has the new export line.
- **Budget:** unchanged (Ticket 39.0 KB of 40 KB before and after; the header and the menu are behind `import()`).

### Built (fix round 4: agent and trust polish)
- **Restore (s5):** `restoreVersion` in `screens/Diff.svelte` reads `unchanged: true` from the restore route and toasts `restore.same(v)` ("Version N is already the current text. Nothing to do.") instead of "Restored vN as vM". Ticket activity (`app/ticketActivity.js`) reads a version whose summary is "Restored from version N" as "restored version N" (`activity.restored` in `strings/ticketView.js`). Tests: `screens/Restore.test.js`, `app/ticketActivity.test.js`.
- **Connect an agent (s6):** the "It can" list in `strings/connect.js` gained three lines (link tickets, run sprints, restore an older version). Test: `screens/ConnectAgent.test.js`.
- **Chart colours (s7):** `--chart-todo`, `--chart-progress` and `--chart-done` replace `--chart-low`, `--chart-mid` and `--chart-high` in `tokens.css`; the chart classes (`low`, `mid`, `high`) keep their names. `styles/chartContrast.test.js` reads `tokens.css` and asserts 3:1 against the surface and between stacked bands in both themes (DESIGN 5.25).
- **Audit log (s12):** `strings/audit.js` labels `site.backed_up` ("Backup made") and `site.restored` ("Backup restored"), summarises them as "Backed up to <dir>" and "Restored from <dir>", and adds the "Backups and restores" filter. Test: `parts/AuditLog.test.js`.
- **Words (s15):** ticket activity shows priorities as `strings/tickets.js` does ("Highest", "Medium"); `titleOf` in `app/title.svelte.js` does not repeat the app name. Tests: `app/ticketActivity.test.js`, `app/title.test.js`.

### Built (fix round 5: web)

- **Undo keeps rank (TRIB-79).** `bulkUndo` sends `ranks` (each row's `rank` before the change) with a status undo; see SPEC 17.6e.
- **Audit table (TRIB-80).** `AdminAudit` has no width limit. `AuditTable` stacks the key mark under the person, lets only too-long tokens break (`--audit-text-min`, `--audit-name-max`), breaks event codes after `.` and `_`, and leaves the IP column out from 640 to 1279 px (it stays in the details).
- **Print times (TRIB-83).** `CommentItem` renders `.time-screen` and `.time-print`; `styles/print.css` picks one.
- **Early start (TRIB-84).** `SprintBox` asks with `InlineConfirm` (`confirmVariant="primary"`, new) before starting ahead of the start date; `BacklogView.startToday` patches the date, starts, and focuses Complete sprint after the reload.

### Built (tidy-up round: T-1)

- **Short time.** `relativeTime(at, { short: true })` in `app/time.js`: "now", "19 min", "3 h", "2 d" (up to six days), then "Dec 20" or "Dec 20, 2025". The second argument may still be a bare `now` number.
- **Compact actor line.** `ActorLine` `compact` (§5 table). Recent changes, search results and History rows use it. A key's name is Public Sans in the mark (600 in the tooltip), cut at `--key-name-max` (240 px). A recent change on version 1 with no summary says "New page" or "New ticket"; the summary is one line. Search results show the space name without its key.
- **Folded runs (S16).** `app/recentRuns.js`: a run is the same actor and key (or none), each change at most an hour older than the run's newest one, within one day group. It names one verb and noun only when all changes are alike and on different pages, else "made N changes". Loading older changes can extend the last run.
- **Menus on screen (S4), tab rows (S11), phone tables (P12).** See the §4 table. `color-scheme` already followed the theme in `tokens.css`.
- **Keyboard hints (S10).** Put the class `keys-only` (in `styles/base.css`) on visible text that names a shortcut: under `(hover: none) and (pointer: coarse)` it is hidden from the eye and still read. The header search's `/` key uses it.
- **Tokens.** `--row-phone-h` is 60 px (a phone ticket or backlog row), `--board-col-w` 220 px, new `--key-name-max` 240 px.
- **History and Diff.** No Back to page button in the History title row; the tick boxes are 24 px (44 px to a finger); Compare is secondary until two versions are ticked, then primary. The Diff breadcrumb reads "History", not "Back to history".

### Built (tidy-up round: T-2)

- **Header (D1).** `Header` shows the bell and `HeaderMenu`; its plain theme, name and Log out row is now only for signed-out screens (no `profileHref`). `HeaderMenu` is the Menu under 800 px and the account button ("Account menu, <name>") from 800 px, where it drops the Inbox row. Its rows are a list built from the session, so a mode without accounts can leave rows out. It draws nothing signed out and wide.
- **Space bar (P1).** Under 1024 px `PageTree` shows a button with the space name ("<space>: pages and tickets") that opens the drawer; the close button sits beside the space header. `Breadcrumbs` hides its first crumb (the space) under 1024 px by CSS.
- **Ticket views (D3).** The sidebar lists Board (with the running sprint's name, from `GET .../sprints`), Backlog, List, Epics and Reports; `TicketsNav` shows only under 1024 px. New icons in `parts/sidebarIcons.js`: board, backlog, table, epics, chart, sidebar.
- **Space settings (D7).** Keeps the sidebar (`SpaceTree` loaded with `import()`, for the budget) and has no Back link.
- **Titles (S14, S1).** Space home, Space settings and Profile use `--t-title`, `--t-h2` under 640 px. Change password is secondary.

### Built (tidy-up round: T-3)

- **Ticket title row (TRIB-97).** `TicketHeader` shows Watch, More and Edit. More holds History, Download Markdown, Print or save as PDF and Move to trash (`danger`, last). Under 1024 px (`app/ticketNarrow.svelte.js`, `stacked.on`; a test sets it) the status leads the action row, Watch is a More item and the field panel has no status. `parts/TicketStatus.svelte` is the status picker or lozenge both places use. The key row's copy button is `CopyButton` with an `icon` snippet: the label is hidden text and still the button's name.
- **Folded fields.** `TicketFields` always shows Assignee, Priority, Sprint and Epic (and Parent on a sub-task); Points, Labels, Due and custom fields when set; the rest under "More fields (N)". `beforeprint` opens them all, so paper keeps every field. Under 1024 px the panel has no box and `FieldRow` rows are 44 px with `--field-label-w-phone`.
- **Compact sections.** Empty Sub-tasks, Links and an epic's tickets are one row ("None yet." and a ghost mini plus button). Activity shows the newest three and "Show all activity (N)". `Ticket.svelte` owns the section gaps (16 px between Sub-tasks and Links, 32 or 48 px between sections) and drops the comments' own top margin.
- **Comment box.** `Textarea` `hint` may be a snippet, so the drop and Ctrl+Enter sentences carry `keys-only`. No avatar under 1024 px, actions aligned right; with no comments the heading has no count and the field's placeholder is the empty line.
- **Showcase:** `showcase/TicketTidyShowcase.svelte`.

### Built (tidy-up round: T-4)

- **Page title row (S2, D2).** `PageActions` draws Watch, More and Edit page (under 800 px: Edit page and More, Watch first inside). More holds History, Attach file, Move to, New page, template, Download Markdown, Print, Comment on selection (its shortcut text is `keys-only`) and Move to trash last as `danger`. From 800 px the row does not wrap.
- **Editor (P10).** The formatting toolbar is one row that scrolls sideways. `parts/SaveBar.svelte` is the sticky bottom bar of Edit page and New page (safe area padding, `scroll-padding-bottom` while it is on screen); `Editor.svelte` gives ProseMirror the matching scroll margin.
- **Create ticket (P11).** `ui/Dialog` takes `sheet`: under 800 px it fills the screen with the footer at the bottom.
- **Home (D6).** Wide from 1024 px: Unread, Assigned and Recent in the wide column, Your spaces in the `--home-side-w` (280 px) column; one column below, in the order Unread, Assigned, Your spaces, Recent. `AssignedBlock` rows are ticket rows (one line, two under 800 px). Space rows have no key; "in <space>" shows only with more than one space.
- **Search (P14).** No Search button, `ui/SearchField` takes `enterkeyhint`, and the Space select shows only with more than one space.
- **Folded runs (S16).** The folded row names up to three titles and "and N more"; an opened run's rows drop the actor line (`ChangeRow` `inRun`).

### Built (tidy-up round: T-5)

- **Phone ticket rows (P7).** `TicketTable`'s narrow list is two lines at `--row-phone-h`: type, key, Blocked, status; then title, priority (not Medium) and avatar or an empty slot. Check boxes show only in select mode: `app/selectMode.svelte.js` holds `{ can, on }`; `TicketTable` offers it, `TicketFilters` puts **Select** beside Filters (`FilterSheet`'s `extra` snippet), and Select again, **Done** in the bulk bar or Escape leaves it. The desktop table has the type icon in the Key cell, a short Updated time and empty Points cells.
- **Filter rows (D4).** Labels are for screen readers from 800 px; first options name the field. `SavedFilters` is one menu with "Save current filters…" first.
- **Board and backlog (P8, P9, S12, S13).** Under 800 px the sprint header has a More menu, backlog rows and sprint boxes have "⋯" menus, and under 640 px the Filters button leads the column tabs. The class `dots` (`styles/base.css`) draws a `ui/Menu` button as "⋯" and keeps its words as the accessible name.
- **Audit log (P13, D8).** Under 800 px the fields sit in the Filters sheet; the key mark is compact and the event code of a labelled event shows only in the row's details.
- **Epics.** The progress words leave out points when no ticket has any.

### Built (spacing round)

- **Spacing roles (TRIB-100).** `tokens.css` holds the role tokens of DESIGN 4.3 with their breakpoints, plus `--s-0`, `--file-tile` and `--dot`. Every screen and frame part pads with `--page-top` and `--page-x`; no screen repeats a breakpoint for them.
- **Section gaps.** A section has no outer margin of its own; the parent stack sets the gap. Where a stack's gap is the block gap (page view, Space settings, Profile), the parent adds `calc(var(--section-gap) - var(--block-gap))` above the section with `:global()`. Home puts the margin on the block in the column, so an empty column adds no gap.
- **One left edge.** Ghost buttons that start a line, the space bar's button, Administration's tabs, the space list and the rail's file links pull back by their side padding.
- **Titles (S14).** One `h1` rule in `styles/base.css`; a screen does not style its `h1`. Home's block headings and `AuthLayout` keep their own.

### Built (personal modes)

- **No-login mode (TRIB-93).** `session.noLogin` comes from `no_login` in `GET /api/me`. `HeaderMenu` drops Log out and points Administration at Spaces; `AdminShell` drops Users and Groups (their routes show Not found); Profile swaps the password form for one line; `ApiKeysPanel` has a `no_login` state (the `trib user create-key` command, no request to `/api/me/tokens`), and Connect an agent shows the same command. Tests: `app/noLogin.test.js`.

### Built (gate sweep: ticket list, board, backlog and reports, TRIB-103)

- Focus follows the thing that changed. Bulk bar (Escape inside it, Done): select-all, or the phone's Select button. Saved filters: the name field on Rename, the row button on Cancel, the Saved filters button after Save name and Delete. Board Move menu: the card's Move button, or the column tab when the card went to a hidden column. Backlog Move to: the next row's menu button, else the backlog heading; a refused move goes back to the row. Start sprint: the sprint's Complete sprint button. Complete sprint: the first box heading (backlog) or the page heading (board, sprint report).
- Those headings carry `tabindex="-1"` with a focus ring.
- Start and Complete sprint toast (the Complete toast lives in `CompleteSprintDialog`, so all three screens share it).
- The gate names the screen in its load error; the velocity summary gives one number when every sprint completed the same; burndown ticks come from `scale()` in `app/chart.js`; on `(hover: none)` an empty sprint does not say to drag; `/s/:key/tickets/list` has the list's title.

### Built (gate sweep: ticket screen)

- **Focus after an action.** `FieldRow` gives its button the focus back when its editor closes and nothing else took it; an editor still loading its list holds the focus until its first control is there. `TicketFields` sends the focus to More fields when a cleared row folds away. `TicketLinks` moves it to the next Remove, then the previous, then the heading. `WatchButton` takes it back after its busy state (page view too).
- **Next action.** A saved field or changed link clears the toast on screen (`Ticket.svelte`); Watch replaces it with its own.
- **Sub-tasks.** `createTicket(space, body, stay)` calls `stay(data, strings)` instead of opening the ticket; the ticket screen passes it for sub-tasks.
- **Activity.** `ticketActivity.js` writes due dates with `showValue('date')` and assignees by display name (`namesFor`: the people on screen, then the people lookup).
- **Ticket history** breadcrumb is space, Tickets, key, History.

### Built (gate sweep: administration, space settings, profile)

- **Focus after an action.** `app/focus.js`: `refocus(get)` puts focus on `get()` once the DOM settles, only if focus fell to `<body>`; `focusMoved(row, delta)` follows a row after Move up or Move down. A busy `Button` is disabled and so drops focus in a browser; happy-dom does not, so tests blur it by hand.
- A change that re-reads its own screen keeps it mounted (`AdminGroupDetail` `load(id, quiet)`, `SpaceMembersPanel` rebuilds the rows only after a refusal).
- **Audit words.** `strings/audit.js` holds the filters and states; labels and formatting for the lazy table are in `strings/auditTable.js`. A new audit code on the server needs a label there.
- The tab title (`app/title.svelte.js`) follows what is shown: not found under `/admin` for non-admins, the Details title under `settings/*` for people who are not space admins.


### Built (gate sweep: pages, Home, Search, shared header)

- **Focus after a change (TRIB-105).** `CommentItem` focuses its textarea when editing opens and the comment when it closes; an empty post or save focuses the field, and saving unchanged text sends nothing. `RecentChanges` focuses the first new row after Show older changes. Choosing a page in the phone drawer replaces the screen, so `PageTree` waits for the new `main h1` and focuses it.
- **After saving.** `app/afterSave.js` (loaded at that moment, in no first load) holds the "Saved as vN." and "Created <title>." toasts and the mention warning's data.
- **Not found.** A screen calls `setDetail(false)` to give the tab "Page not found". On the space home the sidebar waits for the space's answer and the title does not ask by itself, so a missing space is asked for once.
- **Touch.** Header wordmark, breadcrumb links, ticket key links and search result titles carry a 44 px `::after` hit area on `pointer: coarse`; `ui/Tabs` tabs are at least 44 px wide.
