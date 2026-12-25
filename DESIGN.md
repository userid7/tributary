# Tributary design system

Status: **v1.1, owner approved 2026-12-21.** Direction "Reed", recoloured to "Channel" (below), with a serif wordmark, picked on the M4 design board (https://claude.ai/artifact/UsNipBLHDwKkqAXs1PDyN5; a copy is in `.scratch/m4-work-tracking/design/board.html`). The v0.1 direction (Atkinson Hyperlegible, Kingfisher blue and orange) is in git history before this change.

**M4 restyle, decided (owner, 2026-12-20):** v0.1 was fine but read as an open-source project. The owner compared four directions on the same screens (Estuary, Ledger, Reed, and a combined Delta) and chose **Reed unchanged, with only the "Tributary" wordmark set in Estuary's serif (Source Serif 4)**. Page and ticket titles stay in Public Sans. **R-30 owner override:** the owner asked for Confluence and Jira level density, hierarchy and polish as the reference; Tributary keeps its own identity: no Atlassian blue (#0052CC / #0C66E4 family), logo, icons or copied screens. Every token keeps its v0.1 name and only its value changes (§4), so the restyle is mostly `tokens.css` plus components (ticket 03).

**Channel recolour, decided (owner, 2026-12-21):** blue reads better for the app and feels more enterprise. The owner compared three blues on the real board, ticket and dark board (Navy `#1F4E8C`, Steel `#36597F`, Indigo `#3347A0`) and chose **Navy**. Reed green and its green-tinted Sedge greys are replaced by a navy core on cool Slate greys; type, layout, components and the Berry accent stay as Reed defined them. The R-30 line still holds: navy `#1F4E8C` is darker and greyer than Atlassian's `#0052CC` / `#0C66E4`.

Product and data rules live in [`docs/SPEC.md`](docs/SPEC.md). This file covers only how Tributary looks, sounds and behaves.

## 1. Direction

### Owner's brief

- **Personality:** precise, reliable, knowledgeable.
- **Feel:** like a good code editor, but easy for non-technical people. Developers, product and QA should all understand a screen in one look.
- **Theme:** light and dark, with a toggle.
- **Reference feeling:** Confluence and Jira level density, hierarchy and polish (M4), with Tributary's own colour, type and screens. Same mental model (spaces, a tree, pages, a board). Not the same look.
- **Logo:** the word "Tributary" in Source Serif 4 600 (§5.2). No drawn mark yet.

### Design Read

> Reading this as: a daily-use knowledge and work-tracking app (not a landing page) for mixed teams of developers, product and QA, in a calm, structured, public-service-tool style, dial **ENERGY 1 / RHYTHM 2 / MOTION 1**.

| Dial | Value | Why |
|---|---|---|
| ENERGY | 1, calm | People spend hours inside it. The content is the loud part, not the chrome. |
| RHYTHM | 2, consistent with a few breaks | Every screen shares one shell. The page view, the board, the diff and the inbox each get their own composition, because they do different jobs. |
| MOTION | 1, hover and focus only | Motion costs attention in a tool you read in. State changes are instant or near-instant. |

### What Tributary is not

- **Not a Confluence or Jira clone (R-30, owner override recorded above).** We keep the *structure* people know: spaces, a left tree, breadcrumbs, a content column, a board with status columns. We do not take Atlassian's colour, icons, typography or screens.
- **Not "AI-looking".** No gradients, glow, sparkle icons or "AI" badges. Agents are first-class here, so they are shown plainly, as people's tools, with a text label (see §5.3).

## 2. Principles

Each one is a tie-breaker for a design argument.

1. **The page is the product.** Chrome steps back. Each screen has one focal point: the page text, the board, the diff, or the notification you came for.
2. **Readable in one look.** Every screen answers three questions without scrolling: *Where am I?* (breadcrumbs), *What is this?* (title and status), *Who touched it and when?* (actor line).
3. **Humans and agents are both visible, and never confused.** Every change says who made it. Work done through an API key carries the key mark (§5.3), which names the key. It is never hidden, and it is never dressed up.
4. **Quiet until it is about you.** Ordinary activity is neutral grey and ink. Only things addressed to *you* (mentions, unread notifications) use the accent colour.
5. **Precise feedback.** Every action says what happened ("Saved as version 14", "Created ENG-54"), and every empty or failed screen says why and what to do next.

## 3. Identity motif: streams

**The motif:** thin 1 px "stream lines" that show how things flow into each other.

- **Page tree:** children hang off a vertical line from their parent, like tributaries joining a river. The line shows nesting depth better than indentation alone, which matters in deep trees.
- **History timeline:** versions sit on one vertical line. Versions made by an agent join the line from a short side branch, so a glance down the history shows where agents contributed.
- **Comment threads:** replies hang off their parent comment with the same line.
- **Ticket activity (M4):** field changes, versions and comments of a ticket sit on one line, each with its avatar or a small event glyph on the line (§5.25).

**Rules:**
- 1 px only, colour `--line`.
- Square ends, no curves, no animation.
- Use it only where it shows real structure (tree, lineage, thread, activity). It is never decoration. A line that connects nothing gets removed (R-31).

## 4. Foundations

### 4.1 Colour

**Palette logic (R-29): one core colour, tinted neutrals, one accent.**

| Role | Name | Why |
|---|---|---|
| Core | **Channel navy** (`--action`) | The deep channel of a river: dependable and calm, the colour of tools people trust with their work, and darker and greyer than Atlassian blue. Used for everything you can act on: links, primary buttons, focus, the selected sidebar row, the In progress lozenge. |
| Neutrals | **Slate** (greys with a slight blue tilt) | White work surface, a tinted sidebar and board columns, greys tuned toward the navy so the whole screen reads as one family. |
| Accent | **Berry** (`--accent`) | Far from navy on the colour wheel, so "this is for you" can never be mistaken for an action. Used only for the unread count, mentions of you, your unread inbox rows and the "Mentions you" chip on a card. Nowhere else. |

**Semantic colours:** green (`--add-*`) only in diffs and the TIP alert, and red (`--del-*`) only in diffs, the CAUTION alert, destructive text, the high and highest priority icons and the bug type icon. Selection is blue, so an insertion (green) is never read as a selection. Neither is ever decoration.

**Done is grey, not green:** the Done status lozenge is `--ink-muted` with `--surface` text. Finished work recedes, and it does not compete with the navy core. No new token is needed for it.

Every token keeps its v0.1 name. The "was" column is the Reed (v1.0) value that Channel replaced; "unchanged" means Channel kept it.

#### Light theme

| Token | Hex | Was | Use |
|---|---|---|---|
| `--surface` | `#FFFFFF` | unchanged | Content area, header, inputs, menus, board cards |
| `--chrome` | `#F5F7FA` | `#F5F6F2` | Sidebar, board columns, small tags |
| `--sunken` | `#EDF0F4` | `#EDEFEA` | Search field, code blocks, inline code, table header, avatars, points chip, To do lozenge, chart and progress tracks |
| `--hover` | `#E6EAF0` | `#E7EBE3` | Hover and open state of rows, icon buttons, ghost buttons, editable field values |
| `--line` | `#DADFE6` | `#DCE0D8` | Dividers, stream lines, card and panel edges, section header hairlines (decorative only) |
| `--line-strong` | `#838C98` | `#848C80` | Input and button borders, card hover border (3.40:1 on surface, 3.17:1 on chrome) |
| `--ink` | `#171B21` | `#1A1D18` | Body text, titles, the wordmark |
| `--ink-muted` | `#55606D` | `#586054` | Metadata, labels, icons at rest; Done lozenge background |
| `--sel-bg` / `--sel-line` | `#E5EDF7` / `#BED0E6` | `#E3EFE4` / `#BFD8C3` | Selected sidebar and tree row, In progress lozenge, pressed toolbar button, NOTE alert |
| `--action` | `#1F4E8C` | `#2F6B3F` | Links, primary button, focus ring, selected row text, progress fill |
| `--action-hover` | `#173D6E` | `#24552F` | Hover on primary |
| `--on-action` | `#FFFFFF` | unchanged | Text on primary buttons and the space tile |
| `--accent` | `#B02E66` | unchanged | Unread badge, unread marker |
| `--on-accent` | `#FFFFFF` | unchanged | Text on the unread badge |
| `--accent-tint` / `--accent-ink` | `#F8E3EC` / `#861F4C` | unchanged | Mention-of-you chip, unread inbox row, "Mentions you" card chip |
| `--accent-line` | `#E9B7CC` | unchanged | Edge of a highlighted comment (decorative) |
| `--add-bg` / `--add-ink` / `--add-line` | `#E8F2DA` / `#2E5516` / `#C5DDA8` | unchanged | Diff insertions, TIP alert |
| `--del-bg` / `--del-ink` / `--del-line` | `#F8E1E0` / `#8B1E1E` / `#E8BCB9` | unchanged | Diff deletions, CAUTION alert, destructive text, high priority and bug icons |
| `--shadow-float` | `0 8px 24px rgb(23 27 33 / 0.10), 0 1px 2px rgb(23 27 33 / 0.06)` | same with `26 29 24` | Menus, dialogs, toasts, the key tooltip, a card being dragged |
| `--backdrop` | `rgb(23 27 33 / 0.35)` | `rgb(26 29 24 / 0.35)` | Dialog backdrop |

#### Dark theme

| Token | Hex | Was |
|---|---|---|
| `--surface` | `#13171D` | `#141813` |
| `--chrome` | `#0F1217` | `#10130F` |
| `--sunken` | `#1A1F27` | `#1B2019` |
| `--hover` | `#20262F` | `#21271F` |
| `--line` | `#28303A` | `#293026` |
| `--line-strong` | `#67727F` (3.67:1 on surface, 3.83:1 on chrome) | `#687265` |
| `--ink` | `#E3E8EE` | `#E4E9E1` |
| `--ink-muted` | `#9EA8B4` | `#A0A99B` |
| `--sel-bg` / `--sel-line` | `#172A40` / `#25415F` | `#1C3322` / `#2D4D35` |
| `--action` | `#8DB5EA` | `#86C795` |
| `--action-hover` | `#ADCAF1` | `#A3D6AE` |
| `--on-action` | `#0A1A2E` | `#0B1F10` |
| `--accent` | `#EE7FAE` | unchanged |
| `--on-accent` | `#2A0716` | unchanged |
| `--accent-tint` / `--accent-ink` | `#3A1A28` / `#F4A9C8` | unchanged |
| `--accent-line` | `#6A2E48` | unchanged |
| `--add-bg` / `--add-ink` / `--add-line` | `#1E3115` / `#B5D99A` / `#3A5428` | unchanged |
| `--del-bg` / `--del-ink` / `--del-line` | `#3A1A1A` / `#F2A7A7` / `#632C2C` | unchanged |
| `--shadow-float` / `--backdrop` | unchanged | `0 8px 24px rgb(0 0 0 / 0.45), 0 0 0 1px var(--line)` / `rgb(0 0 0 / 0.6)` |

In dark, `--sunken` is no longer the same as `--chrome`: the search field, code and tracks sit a step above the sidebar, so they stay visible on it.

**Why dark is not the default:** Tributary is for reading and writing documents, and most of its users are not developers. The theme follows the operating system setting (`prefers-color-scheme`), and a toggle in the header overrides it, remembered per browser (R-21, R-34).

#### Measured contrast (WCAG AA)

Recomputed for Channel on 2026-12-21 with the WCAG 2 formula, same pairs as the Reed check of 2026-12-20. Text needs 4.5:1; rows marked 3:1 are non-text parts.

| Pair | Light | Dark |
|---|---|---|
| ink on surface (also the wordmark) | 17.28 | 14.59 |
| ink on chrome | 16.10 | 15.23 |
| ink on sel-bg | 14.64 | 11.82 |
| ink on accent-tint | 14.15 | 12.55 |
| ink-muted on surface | 6.40 | 7.46 |
| ink-muted on chrome | 5.97 | 7.79 |
| ink-muted on sunken | 5.60 | 6.87 |
| ink-muted on hover | 5.30 | 6.32 |
| ink-muted on sel-bg | 5.42 | 6.04 |
| ink-muted on accent-tint | 5.24 | 6.42 |
| action on surface | 8.31 | 8.50 |
| action on chrome | 7.74 | 8.87 |
| action on sunken | 7.27 | 7.82 |
| action on sel-bg (selected row, In progress lozenge) | 7.04 | 6.89 |
| action on accent-tint | 6.80 | 7.31 |
| on-action on action | 8.31 | 8.27 |
| on-action on action-hover | 10.89 | 10.41 |
| on-accent on accent | 6.12 | 7.26 |
| accent-ink on accent-tint | 7.43 | 8.36 |
| surface on ink-muted (Done lozenge) | 6.40 | 7.46 |
| add-ink on add-bg | 7.48 | 8.87 |
| del-ink on del-bg | 7.31 | 8.09 |
| del-ink on surface (destructive text, priority and bug icons) | 9.12 | 9.30 |
| line-strong on surface (3:1) | 3.40 | 3.67 |
| line-strong on chrome (3:1) | 3.17 | 3.83 |
| accent badge on surface (3:1) | 6.12 | 7.09 |
| accent marker on accent-tint (3:1) | 5.01 | 6.10 |
| action progress fill on sunken track (3:1) | 7.27 | 7.82 |

Mermaid (checked in ticket 03): its theme variables are read from these tokens at render time (`web/src/app/mermaid.js`), so nothing is hard-coded. Node text is `--ink` on `--sel-bg` (14.64 light, 11.82 dark), note text is `--accent-ink` on `--accent-tint` (7.43, 8.36), and lines and node borders use `--line-strong` on `--surface` (3.40, 3.67), all from the table above.

### 4.2 Typography

**Decided (owner, 2026-12-20): Public Sans for the UI and text, Red Hat Mono for code and keys, and Source Serif 4 for the wordmark only.** Replaces Atkinson Hyperlegible Next and Mono.

- **Public Sans:** made for government interfaces (USWDS). Neutral and sturdy, clear at 14 px, with tabular figures for points, dates and counts. It reads like a dependable public-service tool, which is the "professional, not open-source" feel the owner asked for.
- **Red Hat Mono:** open, wide forms that keep keys like `ENG-101`, version numbers and API keys easy to read and copy.
- **Source Serif 4 600, wordmark only:** one serif word gives the product a name with presence (the owner picked it from Estuary) without a second voice in the UI. It is never used for titles, headings or text.
- **Licence:** all three are SIL Open Font License 1.1. Ship `OFL.txt` with the font files.
- **Delivery:** self-hosted WOFF2, embedded in the binary, with `unicode-range` so the Latin Extended file loads only when a page needs it. No font CDN (runtime network dependency, privacy).

**Files and budget** (measured on 2026-12-20 from the built `@fontsource` WOFF2 files that ticket 03 ships, in bytes of the file):

| Family | File | Weights used | Latin | Latin Ext | Total |
|---|---|---|---|---|---|
| Public Sans | one variable file (`wght` axis) | 400, 600, 700 | 26.2 KB (26,832 B) | 18.0 KB (18,472 B) | 44.3 KB |
| Red Hat Mono | static | 400 | 9.5 KB (9,728 B) | 5.6 KB (5,732 B) | 15.1 KB |
| Source Serif 4 | static, full latin file | 600 | 21.0 KB (21,532 B) | n/a | 21.0 KB |
| **All fonts** | | | | | **80.4 KB** |

`shortcut: full latin 600 file, subset to the wordmark letters when fonttools is available`. The planned 1.9 KB subset of "Tributary" needs `pyftsubset`, which was not available when ticket 03 was built, so the full latin 600 file (21.5 KB decimal, 21.0 KiB) ships instead. That makes the font set 80.4 KB, not the planned 62.6 KB, still below today's Atkinson set (96.7 KB in `web/dist`). The browser fetches only the files a screen's glyphs need (`unicode-range`), and fonts are not part of the JS first-load budget. Upgrade path: subset once, replace the `@font-face` source in `web/src/styles/fonts.css`, and the saving is 19.1 KB.

Weight 500 is dropped: where v0.1 used 500 (names in actor lines and comments, unread rows), use 600.

**Where each style goes:**
- Serif 600: the wordmark "Tributary", in the header and on the sign-in pages. Nowhere else.
- Sans 700: page and ticket titles (`h1`), headings inside page content.
- Sans 600: UI emphasis, buttons, the selected sidebar row, field labels in forms, names in actor lines, column headers, status lozenges.
- Mono 400: code, inline code, ticket keys (`ENG-42`), version numbers (`v14`), points, API keys, usernames in `@mentions`. Not a key's display name and not a space key beside its name (§7.1 S6).
- Sans 400: everything else.

**Scale** (rem, base 16 px):

| Token | Size / line-height | Use |
|---|---|---|
| `--t-wordmark` (new) | 1.3125 (21 px) / 1, Serif 600, tracking -0.015em | Header wordmark (1.0625, 17 px, in the phone header; 2.0, 32 px, on sign-in pages) |
| `--t-title` | 1.75 / 1.2, Sans 700, tracking -0.01em | Page and ticket title |
| `--t-h2` | 1.375 / 1.3, Sans 700 | Heading 2 in page content |
| `--t-h3` | 1.125 / 1.35, Sans 700 | Heading 3 |
| `--t-h4` | 1.0 / 1.4, Sans 700 | Heading 4 |
| `--t-body` | 1.0 / 1.6, Sans 400 | Page text, comments, ticket text |
| `--t-ui` | 0.875 / 1.45, Sans 400 or 600 | Buttons, sidebar, metadata, cards, fields |
| `--t-small` | 0.8125 / 1.4, Sans 400 | Timestamps, helper text, lozenges, tags, keys on cards |
| `--t-code` | 0.875 / 1.55, Mono 400 | Code |

New tokens: `--font-wordmark: 'Source Serif 4', Georgia, serif` and `--t-wordmark`, with its line height and tracking as `--t-wordmark-lh` and `--t-wordmark-ls` (the same pattern as `--t-title-ls`). The phone and sign-in sizes are `calc(var(--t-wordmark) * 0.81)` and `* 1.52`, so no further size token is needed. `--font-sans` becomes `'Public Sans', system-ui, -apple-system, sans-serif`; `--font-mono` becomes `'Red Hat Mono', ui-monospace, monospace`.

**Rules:**
- Sentence case everywhere.
- No uppercase labels with wide letter-spacing (R-06).
- Reading width is at most 72 characters (content column 720 px).
- **Only the sizes in this table.** Nothing below 13 px.
- **Headings sit with what follows them:** h2 has 32 px above and 12 px below, h3 24 and 8, h4 16 and 8 (40, 32 and 24 above until the spacing round, §4.3). Equal space above and below makes headings float.

### 4.3 Spacing and density

A 4 px base scale: `4, 8, 12, 16, 24, 32, 48, 64` (`--s-1` to `--s-8`), unchanged.

**Spacing round (TRIB-100, 2026-12-25).** The audit with measurements at 360, 390, 820, 1280 and 1440 px is `.scratch/mobile-round/SPACING.md`. The scale was right and almost every value in `web/src` already used it; what drifted were the roles: the same job (page margin, section gap, heading gap, panel padding, row padding) was done with three or four different steps from screen to screen. So this round names the roles once, in `tokens.css`, and every screen and part uses the role, never a bare step, for these jobs. No colour, font or radius changes; §7.1's S, P and D rules stand, and these sit beside them.

**One scale, one extra step.**
- `--s-0` (2 px) joins the scale below `--s-1`, for inline chips (inline code, kbd, mentions, highlights, the editor's chips) and one-off optical nudges of an icon against text. Never for layout. Why: ten places already needed 2 px and wrote it as `calc(var(--s-1) / 2)` or raw `2px`; a named step is one scale, not a second one.
- `--s-8` (64) stays though only sizes use it today: the scale is the vocabulary, and removing a step would renumber nothing useful.
- A value that lines up one thing with another (an indent equal to an avatar or tile plus a gap, a stream line on an avatar's centre) is written from those size tokens plus a step, never as a sum of steps that happens to match: `calc(var(--avatar-md) + var(--s-3))`, not `calc(var(--s-5) + var(--s-4) + var(--s-3))`. Why: the sum breaks silently when the avatar or tile size changes.

**Spacing roles** (tokens in `tokens.css`; the breakpoint values are set there with `@media (min-width: 640px)` and `(min-width: 1024px)` on `:root`, so no screen repeats a breakpoint for them):

| Role token | Under 640 | 640 to 1023 | 1024 and up | Why |
|---|---|---|---|---|
| `--page-x`, page side margin | 16 (`--s-4`) | 24 (`--s-5`) | 32 (`--s-6`) | A phone needs its width for text; a tablet without the sidebar gets a step more; desktop keeps 32 beside the sidebar. Replaces `--main-pad-x` and `--main-pad-x-mobile`. |
| `--page-top`, header (or space bar) to the first line | 16 (`--s-4`) | 24 (`--s-5`) | 24 (`--s-5`) | 20 px was off the scale; 16 on a phone matches the side margin, 24 gives desktop air under the header. Replaces `--main-pad-top`. |
| `--header-x`, header side padding | 16 | 24 | 16 | Under 1024 there is no sidebar, so the wordmark sits on the page's left edge; from 1024 it lines up with the sidebar's icons (8 sidebar padding + 8 row padding). |
| `--column-gap`, between two columns | 48 (`--s-7`) | 48 | 48 | One gap for the page and its right rail, Home's two columns and the ticket text and its field panel (56, 56 and 32 before). Replaces `--rail-gap`. |
| `--section-gap`, between sections of a screen | 32 (`--s-6`) | 48 (`--s-7`) | 48 | The rhythm break of RHYTHM 2: a new part of the screen. It is the biggest gap on a screen and phones take one step less (S15). |
| `--block-gap`, between related blocks in a section | 16 (`--s-4`) | 16 | 16 | Title row to text, filters to table, Sub-tasks to Links, field to field. Clearly smaller than a section gap, so blocks read as one section. |
| `--head-gap`, a section heading to its content | 12 (`--s-3`) | 12 | 12 | Headings sit with what follows them (§4.2): smaller than the block gap. For `--t-h2` to `--t-h4` headings (Attachments, Comments, Top-level pages, Change password, Recent changes). |
| `--group-gap`, inside a heading group | 8 (`--s-2`) | 8 | 8 | Breadcrumbs to title, key row to title, title to its meta line; and a small heading (`--t-ui` or `--t-small`: sidebar sections, rail blocks, field groups, day labels, a report card's question) to its content. The tightest outside a component, because these lines are one thing. |
| `--panel-pad`, card and panel padding | 12 (`--s-3`) | 16 (`--s-4`) | 16 | One padding for boxed panels: the ticket field panel, report cards, empty-state boxes, sprint boxes' empty line, epic rows' box. A phone box gives back 8 px of width. |
| `--row-pad-y` / `--row-pad-x`, one-line rows in a box or with a hover tint | 8 / 12 | 8 / 12 | 8 / 12 | Table cells (§5.17), the space home page list, space rows, Home's assigned rows, sprint and backlog rows: 36 px with one line. 12 at the sides clears the box edge. |
| `--item-pad-y`, multi-line rows of an unboxed list | 12 (`--s-3`) | 12 | 12 | Recent changes, search results, inbox rows: rows of two to four lines divided by hairlines. Search results move from 16 to 12 so every list breathes the same. |
| `--field-gap`, between form fields | 16 (`--s-4`) | 16 | 16 | Unchanged, now named. Label to control and control to hint stay `--s-1` inside the field primitives. |
| `--control-gap`, between buttons in a group | 8 (`--s-2`) | 8 | 8 | Title actions, dialog footers, the save bar, filter rows, sprint headers (the save bar, the editor's actions and the backlog header used 12). Segmented controls (toolbar, choice group) keep 4 inside the component. |

Dialogs keep their own padding (24, 16 as a sheet under 800 px): one component, so no role token.

**The ladder: related things sit closer.** Inside a component 4 to 12; heading group 8; heading to content 12; related blocks 16; sections 32 on a phone and 48 from 640. Every step up is at least the one below plus a step, so the eye groups by distance before it reads a word. Why: the audit measured heading-to-content at 8, 12 and 16 and section gaps from 24 to 112 px, so distance said nothing about structure.

**Sections own no outer space (S15, made general).** The parent stack sets `gap: var(--section-gap)`. A section that starts with a `--line` divider (Attachments, Comments on the page view and the ticket) draws the line at its top with `padding-top: var(--section-gap)` and no `margin-top`, so the line sits in the middle of 2 x the section gap (96 px on desktop, 64 on a phone). A section without a divider (Space home's blocks, Space settings' Details, Export and Delete, Profile's two forms, Home's Unread, Assigned and Recent blocks, the rail's blocks) is just the gap. Why: on the page view Attachments and Comments added 48 px margin to the page's own gap, so the text and the comments sat 112 px apart while the ticket, built after S15, sat 96 apart.

**One left edge per screen.** Measured: under the header a phone had the wordmark at 16, the space bar's icon at 24 and the text at 16; a tablet had 16, 40 and 32.
- **E1.** Breadcrumbs, the title, section headings, tables, panels, lists and form fields all start at `--page-x`. Why: one edge is what makes a column of different things read as one page.
- **E2.** A box sits on the edge; its content is inset by `--panel-pad` or `--row-pad-x`. The box's border is the edge.
- **E3.** Rows with a hover or unread tint in an unboxed list (space rows, the rail's file links) pull back by their side padding (`margin-inline: calc(-1 * var(--row-pad-x))`), so their text sits on the edge and the tint reaches into the margin. The phone margin (16) is wider than the pull (12), so the tint stays on screen. Home's assigned rows and the inbox sit in a bordered box, so E2 applies to them instead: the box is on the edge and the rows are inset. Why: Home's space tile sat 12 px right of its heading.
- **E4.** A ghost button or ghost mini that starts a line pulls back by its side padding (12, or 8 for mini), so its label or icon sits on the edge: More fields, Show trashed files, Show all activity, the space bar's button, the first tab of a tab row (settings, Administration, ticket views). Toggles with `aria-pressed` (Watch) are not pulled: their border appears when pressed and must not move the row. Why: these labels sat 8 or 9 px right of everything else.
- **E5.** The header follows `--header-x` (above), and the space bar uses `--page-x`, so under 1024 the wordmark, the space bar's icon and the text share one edge.
- Pulling back never shrinks a target: the 44 px touch size is the button's own box (R-03).

**Content headings, on the scale.** In page text (`content.css`), h2 has 32 above and 12 below (was 40 and 12), h3 24 and 8 (was 32 and 8), h4 16 and 8 (was 24 and 8); h1 inside content keeps 32 and 16. Why: 40 was off the scale, and an in-text h2 must stay below the 48 px section gap, so a heading in the text never looks like a new part of the screen.

**Titles (S14, finished here).** The tidy-up round left Page view at 28 px on phones and Search, Edit page, New page, History, Diff, Inbox, Notification settings, Connect an agent and the Administration screens at 18 or 22 px at every width. One `h1` rule in `base.css` sets the title size (`--t-h2` under 640, `--t-title` from 640) and screens drop their own `h1` sizes; `.content h1`, the sign-in column's h1 (§5.14) and Home's block headings keep their own rules. Why: one rule cannot drift, and it costs no JavaScript.

**Phones** take the tighter steps above (page 16, top 16, section 32, panel 12) and keep 44 px targets; nothing else changes at the breakpoint, because row and field spacing is already compact.

**Build rule.** Spacing in a component or screen uses a role token for a role above and a `--s-*` step for everything inside a component. No raw `px` or `rem` in `padding`, `margin`, `gap` or `inset`, except a `-1px` margin (the visually hidden pattern, or a border laid over its neighbour's). Check: `grep -rnE "(padding|margin|gap|inset)[a-z-]*\s*:[^;]*[0-9.]+(px|rem)" web/src --include=*.svelte --include=*.css` lists only `-1px` margins (`dev/Showcase` aside).

| Thing | Size | Was |
|---|---|---|
| Page text | 16 / 1.6 | same |
| UI text | 14 px | same |
| Sidebar, tree and menu rows (`--row-h`) | 30 px | same |
| Buttons (`--btn-h`) and icon buttons | 32 px (28 px mini), 44 px on touch | 34 px |
| Header (`--header-h`) | 48 px | 52 px |
| Table rows | 8 px top and bottom padding, 12 px sides (36 px with one line) | 12 px padding |
| Board card padding | 12 px (`--s-3`) | new |
| Board column gap | 12 px | new |

- **Inside components:** 4 to 12 (`--s-1` to `--s-3`).
- **Between related blocks:** 16 (`--block-gap`; it was "16 to 24" before the spacing round).
- **Between sections of a page** (content, then attachments, then comments): `--section-gap`, 48 from 640 px and 32 under it, with a `--line` divider where the section has one. That bigger gap is the rhythm break that says "new part of the page" (RHYTHM 2).
- **Why this density:** close to v0.1, a little tighter in lists and buttons, so current users feel at home and a sprint board still fits a laptop screen. The owner found Ledger's 13 px and 28 px rows too dense.

### 4.4 Radius, borders, elevation

| Token | Value | Use |
|---|---|---|
| `--r-1` | 4 px | Chips, tags, lozenges, key chips, points chips, inline code, the key mark |
| `--r-2` | 6 px | Buttons, inputs, search, sidebar and tree rows, avatars (rounded squares), board cards, alert boxes, code blocks, figures, the data table box |
| `--r-3` | 8 px | Board columns, the ticket field panel, menus, popovers, dialogs, toasts |
| none | 0 | Header, sidebar, content column |

- **Why:** 6 px on controls and cards is a little softer than v0.1 (avatars move from 4 to 6 px), friendly while staying precise (R-11). Nothing is pill-shaped; the only round shape is the unread badge.
- **Borders** separate things. Cards on the board have a 1 px `--line` border and no shadow at rest.
- **Shadows** mean "floating above the page" and appear only on menus, pickers, dialogs, toasts, the key tooltip, the sticky editor toolbar and save bar, and a card while it is dragged (R-12). Dark adds a 1 px `--line` ring, because a shadow alone disappears on a dark ground.
- No glass, no blur, no glow (R-10, R-13).

### 4.5 Icons

- Labels come first. An icon appears only where space is tight and the meaning is universal, or where it repeats a label (sidebar rows).
- **The set:** a small custom inline-SVG set, drawn on a 16 px grid, 1.5 px stroke, square caps and mitred joins. The square ends echo the stream lines and avoid the rounded "default library" look (R-04).
- **Phase 1 icons:** search, bell, eye / eye-off, comment, paperclip, clock, chevron, plus, pencil, trash, gear, sun / moon, key (the key mark, §5.3).
- **Added for M4 (sidebar and tickets):** board (three columns), backlog (stacked lines), list (table), epics (stacked layers, never a lightning bolt), sliders (space settings), home, spaces, my tickets (person), menu, filter, copy, more (⋯), check, drag grip (six dots), chart (three rising bars, the Reports row), sidebar (the space bar, §7.1 P1).
  - **Type icons:** task (checked square), story (bookmark), bug (`--del-ink`), epic (layers), sub-task (two linked squares).
  - **Priority icons:** highest (double chevron up), high (chevron up), medium (two bars), low (chevron down), lowest (double chevron down); highest and high in `--del-ink`, the rest `--ink-muted`.
  - **Status glyphs:** ring (To do category), half-filled circle (In progress category), check (Done category).
- No sparkles, robots or magic wands for agents. The key glyph names the mechanism (an API key), not a claim about who or what was on the other end; its tooltip and accessible name carry the words (§5.3).
- Every icon that stands alone has an `aria-label` and a `title`; icons next to a word are `aria-hidden`.

### 4.6 Motion (MOTION 1)

- Allowed:
  - `120ms ease-out` on colour, background and border for hover, focus and press
  - `160ms` opacity for menus opening
  - nothing else (a dragged card follows the pointer; it does not animate into place)
- No entrance animations, no skeleton shimmer, no pulsing (R-19).
- With `prefers-reduced-motion: reduce`, all transitions are `0ms`.

### 4.7 App frame

| Part | Size and look |
|---|---|
| Header | 48 px, `--surface`, 1 px `--line` bottom. Left to right: the serif wordmark, the search field (centred, up to 420 px), bell with the berry badge, account menu (§5.2, §7.1 D1; the theme toggle lives in it). |
| Sidebar | 248 px (`--sidebar-w`), `--chrome`, 1 px `--line` right. Space header, then labelled sections, then the foot rows (below). |
| Content column | 720 px max |
| Right rail | 224 px, `--column-gap` (48 px; 56 until the spacing round) from the content, sticky |
| Main padding | `--page-top` and `--page-x` (§4.3): 16 top and 16 sides under 640 px, 24 and 24 from 640, 24 and 32 from 1024. Every screen, Administration included (it switched at 860 px until the spacing round). |

**Sidebar contents, top to bottom:**
1. **Space header:** a 32 px `--action` tile (`--r-2`) with the space's first letter in `--on-action`, the space name (15 px, 600, `--ink`) and "Space · 42 pages" (13 px, `--ink-muted`). A 1 px `--line` under it. The tile and name open the space switcher.
2. **Tickets** section (only when tickets are on, SPEC §17): Board (with the active sprint's name on the right, muted), Backlog, List, Epics, Reports.
3. **Pages** section with a New page (+) icon button, then the page tree (§5.4).
4. **Foot**, above a 1 px `--line`: Recent changes, Trash, Space settings (space admins only).

- **Browser tab title** (one helper, `app/title.svelte.js`): most specific part first, then the app name, joined with a middle dot and spaces, never a dash. Home is "Tributary" alone. A page: "<page title> · <space name> · Tributary"; Edit, History and Compare versions put their word before the page title ("Edit · Deploys · Engineering · Tributary"). A ticket: "<KEY> <ticket title> · Tributary". Other space screens: "Board · <space name> · Tributary" (also Backlog, Sprint report, Epics, Tickets, New page, Space settings and its tabs). Others: "Search · Tributary", "Inbox · Tributary", "My tickets", "Profile", "Connect an agent", "Notification settings", "Log in", "Users · Admin" and so on. An unknown route is "Page not found · Tributary". The title follows the route; a screen that knows the page or ticket title passes it with `setDetail`.
- **Repeated app name (fix round 4):** when the part before the app name is the app name itself (a space called "Tributary"), the app name is not added again: "Tickets · Tributary", not "Tickets · Tributary · Tributary".
- **Ticket activity wording (fix round 4):** a priority change names the priorities as the rest of the screen does: "changed priority from Highest to Medium", "set priority to Low". A restore reads "restored version 1", not "edited the text".
- **Section headers** in the sidebar: 13 px, 600, `--ink-muted`, sentence case, 16 px above (`--s-4`), a 1 px `--line` hairline under them with 4 px between (`--s-1`; the text said 18 and 6 until the spacing round, which were off the scale and never built). This hairline is what gives the frame its structure without a darker column.
- **Rows:** 30 px, 8 px side padding, `--r-2`, a 16 px icon in `--ink-muted` before every nav label, `--hover` on hover. Selected: `--sel-bg`, `--action` text and icon, weight 600; a count or sprint name on the right turns `--action` too.
- **Section headers in content** (right rail blocks, "Sub-tasks", "Activity", ticket field groups): `--t-ui`, 600, `--ink-muted`, 8 px below.
- **Tables:** see §5.17 (filled `--sunken` header row, 36 px rows).
- **Tabs** (Board / Backlog / List / Epics, settings tabs): 34 px, `--ink-muted` text; selected `--action` text, weight 600, 2 px `--action` bottom border.

**Built in M4 ticket 03 (and where it differs from the text above):**
- The sidebar's name and count lines use `--t-ui` (14 px) and `--t-small` (13 px), because 15 px is not in the type scale (§4.2). The tile and name link to the space home; the space switcher is not built, so nothing opens a list of spaces yet.
- Foot rows: Recent changes for everyone; Trash and Space settings only for space admins, because the Trash tab is admin-only (§5.16). Recent changes goes to `/s/<key>#recent-heading`, the block under the page list on the space home; the hash scrolls only when you are already on the space home.
- The Tickets section renders only when `GET /api/spaces/<key>` sends `tickets_enabled: true`. It does not send it yet, so no space shows the section. Until the ticket screens exist it is a single "Tickets" link to `/s/<key>/tickets`; Board, Backlog, List and Epics rows come with their screens. **Tidy-up round (§7.1 D3):** the section lists Board, Backlog, List, Epics and Reports, and the in-screen tabs show only under 1024 px.
- Header: the theme toggle is still a ghost text button and the person's name, Administration and Log out are still separate ghost buttons. The icon toggle and the avatar menu of §5.2 are not built: loading the icon set in the header put every first load over its budget by 1.4 KB gzipped. They need the header to load them lazily first. **Tidy-up round (§7.1 D1):** from 800 px the account menu reuses the lazy `HeaderMenu` chunk, which already holds these rows, so the plain row goes.

## 5. Components

Each component here maps to one Svelte component; the names and props are in [docs/FRONTEND.md](docs/FRONTEND.md) §4 and §5.

Every component below has written states. "Default, hover, focus, active, disabled" apply to every interactive element. Focus is always a **2 px `--action` outline with 2 px offset**, and is never removed (R-32).

### 5.1 Buttons

| Variant | Look | Use |
|---|---|---|
| Primary | `--action` background, `--on-action` text, weight 600 | **One per screen:** Edit page in the page view, Save page in the editor, Create ticket on the board, Create page in dialogs |
| Secondary | `--surface` background, `--line-strong` border, `--ink` text | Cancel, Post comment, Mark all read, Complete sprint |
| Ghost | No border, `--ink-muted` text, `--hover` background on hover | Watch, History, Reply, Copy, Open full size |
| Icon | 32 px square, ghost look, `aria-label` and `title` | More actions (⋯), theme, bell |
| Destructive | Secondary look with `--del-ink` text | Delete space, Purge, the bulk bar's Move to trash. Always followed by a confirm. Move to trash on a page or ticket is a `danger` More item, never a visible button (§7.1 S3). |

- Height 32 px on desktop (28 px "mini" inside figures, toasts and comment rows), **44 px tap target on touch** (R-03). Corners `--r-2`.
- Every button has a visible hover state. A control that does not react to the pointer reads as broken.
- Labels are verb + object: "Save page", "Create API key", "Restore version 3". Never "Submit", "OK" or "Get started" (R-15).
- No arrows on buttons (R-08).

### 5.2 Header (app shell)

48 px, `--surface`, 1 px `--line` bottom, 16 px side padding. Left to right:
1. **Wordmark and logo:** "Tributary" in Source Serif 4 600 (`--font-wordmark`, `--t-wordmark`: 21 px, tracking -0.015em, `--ink`), which links home. This is the logo for now (owner, 2026-12-20). It is text, not an image, so it follows the theme; its accessible name is "Tributary, home". 17 px in the phone header.
2. Search field, centred, up to 420 px, on `--sunken` with a 1 px `--line` border and `--r-2`, with a `/` key hint (`/` focuses it)
3. Theme toggle
4. Bell with unread count (a `--accent` badge, shown only when the count is above 0). The bell is a link to the Inbox, not a popover (§5.24).
5. Account menu (§7.1 D1): initials avatar, name and chevron, opening Profile, Administration, the theme toggle and Log out. The theme toggle (3) lives inside it.

**Narrow header (review M6, 2026-12-23).** Under **800 px** the right side (Administration, theme toggle, bell, name, Log out) no longer fits beside the search field: the row measured 664 px at a 390 px phone, and it squeezes the search to nothing between 640 and 800 px. So the bar is the wordmark, the search (the full field from 640 px, an icon link below it) and one **Menu** button. The button is a 44 px disclosure: the hamburger icon with the word "Menu" beside it (never an unlabelled icon), `aria-expanded` and `aria-controls`, `--hover` while open. Its accessible name carries the unread count ("Menu, 3 unread") and the `--accent` badge with the count stays on the button. It opens a panel under the bar (`--surface`, 1 px `--line`, `--r-3`, floating shadow, up to 320 px and never wider than the screen) with rows of 44 px: **Inbox** (the unread count on the right), **Profile** (the name on the right), **Administration** (site admins), the theme toggle and **Log out**. Focus moves to the first row when it opens; Escape closes it and returns focus to the button; a click outside, choosing a row, or Tab leaving the panel closes it. The sign-in screens (Choose a new password) get a Menu with only the theme toggle and Log out. The wordmark is 17 px under 640 px. The Menu is its own chunk (`parts/HeaderMenu.svelte`), loaded after sign-in with the search and the bell; the stylesheet hides the plain row under 800 px once it has loaded.

**Skip to content (review minor 9, 2026-12-23).** Every screen with the header starts with a "Skip to content" link, the first Tab stop. It is drawn only while it has focus: top left, 8 px in, `--surface` with a 1 px `--line-strong` border, `--r-2`, `--action` text, above everything (z-index 100). Choosing it moves focus to the screen's `<main>` (no outline on `main`, because it is a landing point, not a control) and scrolls there. Sign-in has no header and no navigation to skip, so it has no link.

The space switcher lives at the top of the sidebar: a 32 px `--action` tile with the space's first letter, the space name, and its page count (§4.7).

The avatar is the user's **initials** on `--sunken`, never a generated face (R-23).

### 5.3 Actor line (the signature component)

Shown under every page title, on every version, comment and notification. It is how Tributary keeps "who did this" visible:

```
Edited by Hanan Abiyyi [key] · v14 · 2 hours ago
```

- **Name:** `--ink`, weight 600.
- **Key mark** (replaces the "via Claude Code" tag, owner feedback 2026-12-19): when the change came through an API key, a small key glyph sits right after the name. It says "this wasn't typed by hand in the web app" without taking a line of text.
  - **Look:** the §4.5 key icon, 14 px, `--ink-muted`, inside a borderless button (`--r-1`) that is at least 24 px square (`--key-mark`, WCAG 2.5.8; it was 20 px until the UX round, review n11); hover and open: `--hover` background, `--ink` glyph. No border at rest: a `--line-strong` outline measures 2.84:1 on `--accent-tint` and 2.93:1 on `--sel-bg` in light (3.08 and 2.71 in dark), under the 3:1 non-text bar on unread and highlighted rows (re-measured for v1.0 on 2026-12-20). The glyph itself is `--ink-muted`, which passes 3:1 on every background it sits on (5.35 on `--accent-tint`, 5.51 on `--sel-bg`, 6.02 on `--chrome` in light; 6.36, 5.59 and 7.70 in dark).
  - **Name, visible (UX round: mobile, README claim "show its key's name next to the person"):** the button also holds the text "via <key name>" after the icon: Public Sans (Mono until the tidy-up round, §7.1 S6), `--t-small`, 400, `--ink-muted`, one line, cut with an ellipsis at 240 px (in a compact actor line it is the part that shrinks, below). It is `aria-hidden` because the button's own name is the full sentence below. Rows too tight for it (file rows under an attachment, the editor's file list) pass `compact` and keep the icon alone. The text is part of the button, so a tap on it pins the tooltip like the icon does.
  - **Tooltip:** "Made by <key name> with <owner>'s API key." (the key name in 600, not Mono; "with your API key" on your own work). `--surface`, `--ink`, 1 px `--line`, the floating shadow, 13 px, up to 240 px wide (200 on phone), below the glyph. The audit log adds a second muted line "Agent: <client name and version>, as it named itself." because only the audit log stores the client (SPEC §13); everywhere else the key name is the agent's identity (SPEC §12).
  - **Reaching it:** hover shows the tooltip; keyboard focus shows it (`:focus-visible`); a tap or click pins it open and a second tap closes it; Escape hides it while focus stays on the glyph; blur closes it. In the app, Escape anywhere in the document closes an open tooltip, hovered or pinned (WCAG 1.4.13); the board can only show Escape on the focused glyph. On touch the hit area grows to 44 px with an invisible `::after`.
  - **Accessible name:** the button's `aria-label` is the full sentence ("Made by Claude Code with Bayu Santoso's API key"), so screen readers never depend on the tooltip, which is `aria-hidden`.
  - **Where it appears:** page actor line, History rows (with the side branch of §5.22), diff header actor lines, recent changes and search results (they use the actor line), comments and replies, inbox and Home unread rows, attachment rows when the uploader used a key, and the audit log Actor column. Every one is the same `AgentMarker` component.
- **`v14`:** Red Hat Mono, links to that version once the history screen exists (until then plain text). The link is at least 24 px square (`--target-min`) and 44 px to a finger (an invisible `::after`, like the key mark). Version 1 reads "Created by" instead of "Edited by".
- **Time:** relative ("2 hours ago"), with the exact time in a `title` attribute and `<time datetime>`.
- **Exact time (polish round, review3 n14):** the `title` and hint text use the app's date words, never US numbers: "Dec 24, 2026, 1:40 PM" (month short, day, year, hour and minute, no seconds). Every caller (tooltips, Administration's last login hint) goes through `exactTime` in `app/time.js`.
- **Compact (tidy-up round, §7.1 S5).** `ActorLine` takes `compact` (default false), used by recent changes on Home and the space home, search results and History rows. One line that never wraps (`flex-wrap: nowrap`, `white-space: nowrap`, `min-width: 0`): the 24 px initials avatar, the name (600, `--ink`, never cut), the key mark when `via` is set (glyph and key name; the key name is the only part that shrinks, with an ellipsis, down to about four characters), a muted "·", and the time in its short form. It drops the "Created by" and "Edited by" words and the version, except when `versionHref` is passed (History), which keeps the version link before the time. Screen readers still hear the whole sentence: a visually hidden "Edited by" (or "Created by") before the name and ", version 4" after it. Phone example: `[H] Hanan [key] via Claude Code (thi… · 19 min`.
- **Short time (tidy-up round).** `relativeTime(at, { short: true })` in `app/time.js`: "now" under a minute, then "19 min", "3 h", "2 d" up to six days, then "Dec 20" ("Dec 20, 2025" in another year). The `title` keeps the exact time. Used by the compact actor line and the ticket table's Updated column.
- **Version 1 in a row (tidy-up round).** A recent change that created the page or ticket and has no summary shows "New page" or "New ticket" in the muted summary line, so the compact line losing "Created by" loses nothing.

### 5.4 Page tree

- Sits in the left sidebar on `--chrome`, 248 px wide, under the space header and the Tickets section, in the "Pages" section with a New page (+) icon button; Recent changes, Trash and Space settings sit in the sidebar foot (§4.7).
- Each item is a disclosure (`<details>`) with a chevron, its title and a stream line to its children.
- **Rows:** 30 px, `--r-2`, `--hover` on hover.
- **Selected page:** `--sel-bg` row, `--action` text, weight 600, plus a 2 px `--action` mark on the stream line at that level. The mark sits on the line, so it marks real state, not decoration.
- **Keyboard:** arrow keys move between items, Right and Left expand and collapse, Enter opens.
- **Built in ticket 19:** `PageTree` built on `ui/Tree` (ARIA `tree`/`treeitem`/`group`, 1 px `--line` stream lines, `aria-current="page"` on the current page's link, ancestors auto-expanded). At `< 1024 px` the space bar's button (§7.1 P1; a "Pages" button until the tidy-up round) opens it as a focus-trapped drawer that closes on Escape or after a page is opened and returns focus to the button. Empty, loading (300 ms delayed skeleton rows) and error states match §6.

### 5.5 Page view (focal point: the text)

Top to bottom:
1. Breadcrumbs (links, `--ink-muted`, `/` separators). The first crumb is the space's **name** ("Engineering"), not its key; the key shows only until the name arrives (TRIB-77). The `/` separators are drawn by CSS, not markup. Same on History, Diff and every ticket screen.
2. Title row (**tidy-up round, §7.1 S2 and D2: Watch, More and Edit page only; the rest of this item describes the earlier row and its More items keep their behaviour**): the title on the left, actions on the right in this order: Watch (ghost, pressed state in `--action`), Attach file (ghost with the paperclip icon, editors and admins only, M3; it moves into ⋯ once the overflow menu exists), History (ghost), ⋯ (icon: Copy link, Move to…, Move to trash), **Edit page** (primary). Until the overflow menu arrives with copy/watch/history, **Move to**, **New page**, **Move to trash** (destructive, opening a confirm dialog that names how many child pages go with it), and **Edit page** sit in the title row for editors and admins only, with the dialogs loading lazily on click to keep the page view's first load under budget. After deleting, the browser goes to the parent page (or space home) and refreshes the tree cache.
3. Actor line with the author's initials avatar (the full line, not compact; on the phone the key name cuts with an ellipsis before the line wraps, §7.1 S5)
4. Content
6. Divider
7. "Linked from" (backlinks)
8. Attachments
9. Divider
10. Comments

On screens 1180 px and wider, a 224 px sticky right rail holds, in order: **On this page** (h2 and h3 links from the content, current one marked with a 2 px `--action` line), Linked from (live visible pages that link here, with a mono space-key tag when from another space; hidden when empty), Attachments (name plus size in Mono, each name a link to the file; hidden below 1180 px, where the Attachments section under the text already lists the same files), Watchers (initials stack plus "You and 2 others"). Below 1180 px the rail stacks below the page content with a 1 px `--line` divider above it. The comments follow the text directly. Attachments, comments and watching are specified in §5.24.

- **Task boxes:** a task list item has no bullet; the box sits where the bullet would. People who can edit the page tick and untick boxes right in the page view (no Edit needed): each tick saves as a new version ("Ticked a task", "Unticked a task") on the version the page was read at. While it saves, every box on the page is off, so two ticks never overlap. If the page changed meanwhile, the box goes back and a toast stays: "This page changed. Reload to see the latest version." with **Reload**; a failed save goes back too, with "Couldn't save the task. Check your connection and try again." Viewers see the boxes disabled. A box's accessible name is its item's own text (not the items nested under it); on touch the box is 24 px (`--target-min`).
- **Code blocks:** a bar above the code with the language in Mono and a ghost **Copy** button that changes to "Copied" for 1.5 s.
- **Wiki links:** a link to an existing page is `--action` text like any link. A link to a page that does not exist ("missing link") is `--ink-muted` text with a 1 px dashed underline. For editors and space admins it is a real link to New page with the title filled in (tooltip: Create the page "Title"; `--action-hover` on hover, the usual focus ring); for viewers, and for a link into another space, it is plain text with the tooltip "No page has this title." and no link, so the page never says whether a hidden page exists (review fix Minor 12).
- **Diagrams:** a bar under the diagram with "Mermaid diagram" and **Open full size**.
- **Comments:** 30 px initials avatar, name, key mark on agent comments, time, ghost Reply. Replies hang off a stream line. The composer has the user's avatar, a textarea and a secondary **Post comment** button. Every state is in §5.24.
- **Toast:** confirmations ("Saved as v15. 2 watchers were notified.", "Link copied.") appear at the bottom centre in `--ink` on `--surface` colours, `--r-3`, with a Dismiss button. They stay until dismissed or the next action. No timers on important messages. UX round: one toast at a time. A new toast replaces the one on screen instead of stacking under it (an Undo toast too: the next action ends the chance to undo), and a toast's own timer, the 10 s of the Undo toast, never removes a later toast. One exception, set by the caller: the toast after **Move to trash** carries an **Undo** button and leaves by itself after 10 s (it restores through the trash route, so only a space admin sees it; an editor gets the plain toast).
- **Toast timing and focus (fix round 4).** A toast with a timer waits while the pointer is over it or focus is inside it, and starts again with its full time when both have left (every toast; WCAG 2.2.1). After a bulk change that offers Undo, focus moves to the toast's **Undo** button; Escape inside the toast dismisses it and returns focus to the list's select-all box. After Undo succeeds the toast is replaced by "Changed back." (no Undo, 5 s); if Undo fails it says "Not changed back. Check your connection and try again." and stays until dismissed. After a bulk change with no Undo (trash), after Undo, and after Escape, focus is on the select-all box (the first row box on the phone list).

### 5.6 Editor

- Tiptap styled with the tokens. It sits in a `--surface` column at the same width as the page view, so editing looks like the page you will get.
- **Formatting toolbar,** sticky under the title row: text style, bold, italic, inline code, link | bulleted, numbered, task list | table, callout, Mermaid diagram, page link (`[[ ]]`, by typing `[[`; there is no button). 30 px buttons, pressed state `--sel-bg` with `--action` text. Every button has an `aria-label` and a keyboard shortcut.
- **Built in ticket 20:** the toolbar has heading 1 to 3 (text buttons "H1" to "H3") | bold, italic, strikethrough, inline code, link | bulleted, numbered and task list | table | code block, with `--sel-bg` / `--action` pressed state that follows the cursor. The link button asks for the address with the browser prompt for now. Callout, Mermaid and page link buttons come with their nodes. The toolbar is sticky under the header and is one tab stop with arrow keys. The editor surface is a `--surface` box with a 1 px `--line` border and the focus ring on `:focus-within`; its content carries the page view's `.content` class so both look the same. Markdown shortcuts work as you type (`# `, `- `, `1. `, `[ ] `, `> `, three backticks and a space, `**bold**`, `*italic*`, `~~strike~~`, backticks). Save and Cancel sit under the summary field in the form for now; the sticky save bar is later.
- A sticky footer bar holds:
  - an optional "Summary of changes" field
  - a **Save page** (primary) button
  - Cancel
  - the save state: "Unsaved changes", "Saving…", "Saved as v15", or "Changed by Rina while you edited. Compare"
- **Callouts in the editor (review fix M3):** the title row is a text field (placeholder: the type word, accessible name "Callout title"); Enter or the down arrow in it moves the caret into the body. Enter on the body's only, empty line steps out below the callout instead of lifting the line out, which used to delete the callout, its type and its title. Backspace there does nothing while the title has text.
- **Untouched text is saved as it was (review fix M4):** blocks the user did not edit keep their exact source text on save; edited tables are written in the compact style of these docs (`| a | b |` rows, `|---|---|` rule, no padding). The editor never restyles a page just because it was opened and saved.
- **Mermaid blocks:**
  - preview by default, with "Edit diagram" switching to the code
  - a syntax error shows the code with the error message under it in `--del-ink`
- **Built in ticket 22:** fenced `mermaid` code blocks in the editor use a ProseMirror node view (`mermaidNodeView.js`) showing the editable code block with a live preview (`MermaidPreview.svelte`) below it, debounced 300 ms while typing. A syntax error shows `ErrorState` (`--del-ink` on `--del-bg`) while keeping the last good diagram (or none if never valid). `mermaid` (`securityLevel: 'strict'`, `theme: 'base'` with token variables) is imported only when a diagram is rendered, and diagrams re-render on light/dark theme changes on both the page view and the editor. (The "Edit diagram" toggle to hide the code by default is deferred.)
- **Typing `@`** opens a picker of people with access to the space. Typing `[[` opens a picker of page titles.
- **Toolbar, review fix M9:** after Code block, a group with **Insert callout** (wraps the current block in a NOTE callout, caret in the body) and **Insert diagram** (a starter `mermaid` block after the current block, caret at its end; the live preview shows at once). Icons are 16 px outlines like the others (a box with an "i"; two boxes joined by a line).
- **Page picker (`[[`):** the same floating list as the @ picker (`Suggestions`, 340 px, under the caret) with plain text rows, no avatars: titles that start with the typed text first, then titles with a word that starts with it, then the rest, at most eight. Arrow keys move, Enter or Tab inserts `[[Title]]` as a wiki link, Escape closes it for that `[[`, a click picks. States: finding ("Finding pages…" after 300 ms), none ("No page called "x". Keep typing, or finish the link yourself."), error ("Couldn't load the pages. Finish the link yourself: [[Page title]]."). Titles a link cannot hold (`[`, `]`, `|`, `#`) are not listed.
- **Tickets in the page picker (review2 n6):** after the pages, up to five tickets whose key or title matches what follows `[[`, each row the type icon (`TicketTypeIcon`), the key (`TicketKey`, mono) and the title. When both kinds are listed, the rows sit under two small group headings, "Pages" and "Tickets" (the heading style of the @ picker); with only pages the list looks as before. Typing `[[ENG-7` finds ticket ENG-7. Enter, Tab or a click on a ticket inserts `[[ENG-7]]`. Tickets come from the server a moment after the pages, so the list can grow once; the keys and the highlighted row behave as before. A failed ticket search shows only the pages, with no error text.
- **New page** is this editor under a Title field, with Create page and Cancel; the button is off until the editor has loaded (a Loading row with the usual text shows first).
- **Drafts and leaving (UX round, review N1 and n18).** Typed text is never lost without a way back.
  - **Draft on this device.** While you type in the page editor, New page, the create-ticket dialog and the comment boxes (new comment, reply, edit), the text is kept in this browser about a second after the last keystroke, and once more when the tab is hidden or closed. It is per signed-in person and per thing being written (a page, a new page under a parent, a reply under a comment). It goes when the text is saved or you press Discard, and after 30 days. If the browser refuses to store it, typing carries on unchanged and the save state stays "Unsaved changes".
  - **Save state.** Beside Save page and Cancel (and in no other place): "Unsaved changes" as soon as the text or title differs from the last save; "Draft saved on this device" once the draft is written; nothing after a save, when the usual saved feedback takes over ("Saving…" stays the button's label). Quiet `--ink-muted` small text, announced politely.
  - **Draft notice.** When you open an editor that has a draft which differs from what the server has: a strip in `--sel-bg` with a `--sel-line` border above the editor (between the Title and the text; above the box for comments; at the top of the create-ticket dialog) reading "You have unsaved changes from 2 hours ago." ("a moment ago" under a minute) with **Restore** and **Discard**. Restore puts the draft in; typing on instead replaces it. A page draft keeps the version it was written on: if the page changed since, Save goes to the conflict screen (5.8) and nobody's save is overwritten. Discard removes it.
  - **Leave question.** While an editor holds text the server does not have, moving inside Tributary (a link, the logo, Back or Forward) opens the dialog "Leave without saving?" with the body "Your changes stay on this device as a draft." and the buttons **Keep editing** (first, focused) and **Leave**. Keep editing, Escape and Close stay: for Back or Forward the address is put back. Cancel in the page editor, in a reply box and in a comment edit asks the same when there are changes. Reloading, closing the tab or typing an address shows the browser's own prompt. After a successful save, or Discard, nothing is asked. A reply box holding only the person's @name, or a New page with only the `?title=` prefill, is not unsaved text.
  - **Log out (polish round, review3 r1).** Drafts live in this browser in plain text, so Log out asks when this device holds drafts of the person logging out: the dialog "Log out with unsaved drafts?" says "You have 2 unsaved drafts on this device." ("1 unsaved draft" for one) and "Drafts stay in this browser in plain text. Delete them if others use this computer." Buttons, left to right: **Cancel** (focused first; Escape and Close do the same and keep the person signed in), **Keep drafts and log out**, and the primary **Delete drafts and log out**, which removes only this person's drafts (other people's stay). With no drafts there is no dialog. Expired drafts (30 days) are swept as before and are not counted. The phone Menu's Log out asks the same question. On a phone the three buttons wrap.
  - **New page** opens with the cursor in the Title field; Edit page keeps the focus where it is.

### 5.7 Alerts in content

| Alert | Background | Text and icon colour |
|---|---|---|
| NOTE | `--sel-bg`, `--sel-line` border | `--action` title and icon, `--ink` text |
| TIP | `--add-bg` | `--add-ink` |
| IMPORTANT | `--sunken` | `--ink`, title weight 600 |
| WARNING | `--accent-tint` | `--accent-ink` |
| CAUTION | `--del-bg` | `--del-ink` |

- Obsidian types map onto these five looks: note, info, todo, abstract and quote use NOTE; tip, success and example use TIP; question and important use IMPORTANT; warning use WARNING; danger, failure, bug and caution use CAUTION. An unknown type uses NOTE.
- A custom title replaces the type word. A foldable callout (`+` or `-`) is a `<details>` with a chevron before the title, open for `+`, closed for `-`.
- The alert's name is shown as a title word ("Warning"), so meaning never depends on colour alone.
- Layout: a 16 px icon, then the title word (600, 14 px) over the text (15 px). 1 px border in a darker shade of the tint, `--r-2`.
- No coloured left stripe: the tint plus the title word carry the meaning (antislop "Colored Left Stripe").

### 5.8 Diff view (focal point: what changed)

- **Words view (default):** a word-level diff of the Markdown text. It is not a rendered page: markup such as `**` and `|` stays visible as text (review finding M4; drawing both versions as HTML and diffing that was judged too big for what it adds, so the view is named for what it shows, "Words", not "Rendered"). The two views are the radio pair **Words** and **Lines**.
  - inserted text: `--add-bg` / `--add-ink`, underlined with `<ins>`
  - removed text: `--del-bg` / `--del-ink`, struck through with `<del>`
  - Underline and strike-through mean the view still works for colour-blind readers and in high-contrast mode.
- **Lines view:** a monospace line diff with `+` and `-` gutters.
- **Header:** the actor line of both versions, side by side, with a version picker for each.
- **Way back:** the breadcrumb is the one way back (space, pages, this page, History). The screen has no Back to history or Back to page buttons. The restore button names the version it restores: "Restore version 3" (the From version).
- **Screen readers:** each raw `+` or `-` line carries a hidden "added line:" or "removed line:" prefix, and `<ins>` and `<del>` carry "added:" and "removed:". (Built: raw lines carry `.sr-only` `"Added:"` / `"Removed:"`, and inline `<ins>` / `<del>` carry `aria-label` `"Added: ..."` / `"Removed: ..."` so `.textContent` stays clean.)

### 5.9 Mention chip and notifications

- A mention of **you** in page text or a comment gets a `--accent-tint` / `--accent-ink` chip in Mono. Mentions of other people are plain Mono text in `--ink`, not links (the display name in `title` is dropped: the server's markup carries only the username), because there is no profile page to link to (refined by the M3 board, 2026-12-19). The accent appears only when the mention is about you (principle 4).
- **Inbox row:**
  - the actor line ("Rina Putri", plus the key mark when the change came through an API key)
  - what happened ("mentioned you in *Deployment Guide*")
  - the time
  - unread rows have a `--accent-tint` background, weight 600 and an 8 px square `--accent` marker, so unread never depends on the tint alone
- **Mark all read** is a secondary button above the list.
- Full inbox, bell and Home rules: §5.24.

### 5.10 Forms

- Labels above fields, always visible. A placeholder never stands in for a label.
- Errors appear under the field in `--del-ink` with what to fix ("Use 2 to 32 lowercase letters, numbers or dashes").
- Example values are honest placeholders (`eng`, `you@company.com`), never fake people (R-38).
- An invalid field gets a `--del-ink` border and `aria-invalid`; its message is linked by `aria-describedby`. A failed check moves focus to the first field that needs fixing.
- A form-level failure ("Not saved") sits by the primary button in `--del-ink` with `role="alert"` and keeps everything typed. A failure that blocks the whole form uses the **form alert**: the CAUTION look (`--del-bg`, `--del-ink`, `--r-2`, warning icon) at the top of the form, a title word and one sentence naming the next step.
- A value the user can't change (a username, a space key) is plain text in Red Hat Mono under its label, with a hint that says why. Never a disabled input.
- Each form has its own save button. A setting that applies at once (theme) has none and says so.
- Busy buttons say what they are doing ("Saving…", "Resetting…") and ignore further clicks.

### 5.11 Secret reveal (API keys, temporary passwords)

- Red Hat Mono on `--sunken`, with a "Copy key" or "Copy password" button.
- The text "Copy it now. You won't see this key again." (or "this password") in `--ink`, not hidden in muted grey.
- A sign-in link (UX round: people) uses the same box with "Copy link" and the text "Copy it now. You won't see this link again. The link works once and expires in 7 days." It is a link a person opens once, so the secret is the whole URL, `<TRIB_BASE_URL>/welcome/<token>`.

### 5.12 Quick switcher

- Ctrl+K (Cmd+K on macOS) opens a centred dialog on every screen: one search field, then up to 8 page titles with their space and parent path in `--ink-muted`.
- Arrow keys move, Enter opens, Escape closes and returns focus to where it was. Recent pages show before you type.
- `--surface`, `--r-3`, the floating shadow, 560 px wide, 15 vh from the top.
- Empty result: "No page titled *deploy*. Press Enter to search page text."
- Built in ticket 06: `Ctrl+K` / `Cmd+K` works on every signed-in screen (including inside inputs and the Tiptap editor, since Tiptap does not bind `Mod-k`), ignored when another modal dialog is already open, and lazy-loads `QuickSwitcher` on first press. Focus lands in the search input via `Dialog` `initialFocus`, `ArrowUp` / `ArrowDown` wrap across the rows, `Enter` opens `/s/{key}/p/{id}-{slug}` (or `/search?q=...` on no match), `Escape` closes and returns focus, typing debounces at 80 ms while ignoring stale responses, and `Recent pages` appears before typing.
- Tickets (polish round, review3 r4): a ticket row shows its type icon and key before the title, like search results, and opens the ticket screen. The prompt reads "Jump to a page or ticket", the placeholder "Type a title or ticket key", and a typed key such as TRIB-80 lists that ticket first.

### 5.13 Mentioned in

Under "Linked from" in the right rail: pages that contain this page's title as plain text without linking to it. Each row has a ghost **Link it** button that turns the first mention into `[[Title]]` as a new version by you.

Built in ticket 07: `MentionedIn` renders under `LinkedFrom` in `RightRail` (hidden when empty), showing cross-space mono `Tag` labels and, for editors and admins only, a ghost mini **Link it** button (`Linking…` while busy, disabling other rows until done). On success it shows a toast (`Linked in <Title>`) and refreshes the rail; a `409` conflict shows a toast asking to reload with a **Reload** action; other failures show an inline `FormAlert` in the section.

### 5.14 Sign-in pages

Login and "Choose a new password". Owner picked **Option A, column** on the canvas (board 01).
- **No card.** One 360 px column on the `--surface` page, centred, starting about 96 px from the top (stacked from the top on phone).
- Wordmark in Source Serif 4 600 at 32 px (`--font-wordmark`), "Your team's docs and tickets." in `--ink-muted`, then a 1 px `--line` hairline.
- An h1 ("Log in" or "Choose a new password", 20 px, 600), the fields (44 px tall, labels above, 16 px text), one primary button full width. Navy appears only on that button and the focus ring.
- The help line ("Forgot your password? Ask a site admin to reset it.") sits below its own hairline.
- Errors: server answers in the form alert (§5.10) above the fields; field errors under the field in `--del-ink` with a 2 px `--del-ink` border. Hover darkens the field border to `--ink-muted`.
- "Choose a new password" has a minimal 48 px bar with the wordmark (not a link), the theme toggle and a ghost Log out.
- No illustration, side panel or marketing line.
- **Focus (polish round):** Login focuses the Username field when it opens, so typing starts at once.
- **Welcome (sign-in link):** the same column as Login at `/welcome/<token>`, signed out. h1 "Welcome, <display name>", one line "Choose a password for your account. You will be signed in as soon as you save it.", the two password fields (the same rules and strength hint as Choose a new password) and a full-width "Save password and sign in"; success signs in and lands on Home. A link that is unknown, expired, already used or for a deactivated account all show the heading "This link can't be used" and one message, "This link has expired or was already used. Ask your admin for a new one.", with a "Go to log in" link; a network failure says so with "Try again". The page learns nothing else about the link or the account.
- **Welcome shows the username (polish round, review3 r6):** under the greeting, before the intro line: "Your username is <username>. You will use it to log in next time." The first password field has focus when the page is ready. The used or expired link page is unchanged and still learns nothing.

Built in tickets 10 and 11:
- "Choose a new password" uses `AuthLayout` with `bar` (no in-column wordmark): the `Header` carries the wordmark, a ghost theme toggle and a ghost Log out. One line says why, two password fields (the second "New password again"), one primary "Save new password".
- **Profile** is one page with two sections (the sub-page question is answered: one page): the profile form (username as read-only text, display name, email, "Save profile") and "Change password" (current, new twice, the note "Your other sessions will end. This one stays signed in."). Success is a toast; errors are field errors or a form alert. The `Header` name links to Profile. Profile has no `AccountNav` yet: that arrives with API keys (M2) when there is more than one page.
- The theme preference on Profile is not built: the header theme toggle already covers it.

Built in ticket 09:
- Fields and the button are 44 px (`--field-h-lg`); an invalid field has a 2 px `--del-ink` border.
- Form alert titles: "Not logged in." (wrong credentials), "Account locked." with "Too many failed attempts. Try again at 14:32." (the time is the browser's local time), "Account deactivated." with "Ask a site admin to turn it back on.", and "Not logged in." with the server-unreachable sentence.
- Home after login is a shell for now: the bar with the person's name and Log out, the heading "Your spaces" and the empty message (site admin: "No spaces yet. Create the first space so your team has somewhere to write."; the button arrives with the spaces ticket).

Fixed already:
- Login shows the wordmark and one line: "Your team's docs and tickets. Log in with the account a site admin made for you." No sign-up, no "keep me signed in" (sessions last 30 days).
- One message for a wrong username or password. Lockout names the time it ends. "Forgot your password? Ask a site admin to reset it." is always shown.
- "Choose a new password" never asks for the current one, and only Log out and the theme toggle are reachable from it.

### 5.15 Home

**Tidy-up round (§7.1 D6):** the wide column (up to 720 px, left) holds Unread for you, Assigned to you and Recent changes; the narrow column (280 px, right) holds Your spaces. On phone: Unread, Assigned, Your spaces, Recent changes. The lines below describe the earlier layout where D6 does not change them.

Two columns: **Your spaces** (344 px) and **Recent changes** (up to 720 px), `--column-gap` apart (48 px; 56 until the spacing round); on phone they stack, spaces first. No sidebar.
- Space row: the 28 px space tile, name (600), and on the right your role and the page count (the Mono key is gone, §7.1 S7). The whole row is a link.
- Change row: page title as an `--action` link with "in <space>" muted (only when you can see more than one space), the summary on one muted line cut with an ellipsis, then the compact actor line (§5.3). Grouped under day labels (Today, Yesterday, or date), "Show older changes" at the end.
- Built in ticket 31: when the user has spaces, Home shows the two-column layout (`Your spaces` and `Recent changes`, stacking on narrow screens with spaces first), 300 ms delayed loading rows, error retry, and an empty state ("No changes yet. Edits by you and your team will show up here. Open a space to create the first page."). An empty site keeps only the empty-site state. The page count in the space row arrives separately.
- A site admin's **Create space** is secondary. The only primary on Home is **Create the first space** on an empty site.

### 5.16 Settings tabs and admin shell

- **Space settings:** tabs across the top of the main column (Details, Members and roles, Trash, Audit log), each its own URL (`/s/<key>/settings`, `/s/<key>/settings/members`, `/s/<key>/settings/trash`, `/s/<key>/settings/audit`). Details is read-only text for editors and viewers, and they get no Members, Trash or Audit log tab: controls you cannot use are hidden, never disabled. Selected tab: `--action` text, weight 600, 2 px `--action` bottom border. On narrow screens the tab row scrolls in its own box. The sidebar keeps the page tree and gains a "Space settings" row, shown only to space admins.
- **Built in ticket 29:** the Trash tab (`/s/<key>/settings/trash`) loads lazily for space admins, rendering a `DataTable` (§5.17) of deleted roots (title plus child page count, deleted by, relative time with exact time in `title`) with **Restore** and **Purge** (destructive, behind `ConfirmDialog` stating `"This can't be undone."` and naming any child pages purged with it), plus §6 loading, empty and error states.
- **Export space (growth round: ops):** on Space settings Details, space admins get an **Export space** section between the details form and Delete space: a heading, one muted line "A zip of every page and ticket as Markdown, with attachments. It opens as an Obsidian vault." and a secondary **Download zip** button that is a plain download link (`/api/spaces/<key>/export.zip`); the browser shows the progress and the file. Editors and viewers do not see it. There is no spinner or error text of its own: the download is the browser's.
- **Built in ticket 30:** on Space settings Details (`/s/<key>/settings`), space admins see a **Delete space** section below the details form with a destructive **Delete space** button that lazily loads a typed-confirm dialog asking for the space's key (§5.18); on success it navigates Home (`/`) with a toast. Editors and viewers do not see this section.
- **Site admin:** its own sidebar (Users, Groups, Spaces, Audit log, then "Back to <last space>"), reached from "Site admin" in the avatar menu, shown only to site admins. Under 860 px it becomes a row of 44 px tabs under the header.
  - Built in ticket 12: reached from the "Administration" link in `Header` (shown only to site admins). Navigation lists only what exists today (Users and "Back to Home"; Groups and Spaces arrive with their tickets). Users list shows display name, username, site admin flag, status, and last login with search, status filter, and cursor "Load more". Create user opens a dialog that reveals the generated temporary password once with a Copy password button and notice. User detail shows read-only profile fields, spaces with role, and groups.
  - Built in ticket 13: User detail gains the Access and actions section: Site admin `Switch` (revoking another user's flag opens a `ConfirmDialog`), Reset password (`ConfirmDialog`, then one-time `SecretReveal` dialog), and Deactivate user (`ConfirmDialog`) / Reactivate user, updating status and profile fields in place. For your own account, the Site admin switch and Deactivate button are disabled with `aria-describedby` pointing to the guard note ("You cannot remove your own site admin access or deactivate your own account.").
  - Built in ticket 16: `AdminNav` gains Groups (`/admin/groups` and `/admin/groups/:id`). Groups list shows name, description, and member count with a lazy-loaded `CreateGroupDialog`. Group detail shows rename, spaces where the group has a role, members list with inline-confirm remove and add-by-username form, and soft delete behind `ConfirmDialog`. User detail's Groups table links to `/admin/groups/:id`.
  - Built in ticket 17: Audit log added to `AdminNav` (`/admin/audit`) and Space settings (`/s/<key>/settings/audit`).
  - Built in ticket 30: `AdminNav` gains Deleted spaces (`/admin/spaces`), listing soft-deleted spaces (`DataTable` with space name, key in Mono, live page count, deleted by, relative time with exact time in `title`, and **Restore**), plus §6 loading, empty and error states.
- **Your account:** Profile and Change password are rows under "Your account" in the sidebar, then API keys (M2) and Notifications (M3, §5.24); a row of links at phone width.

### 5.17 Data table

A box with a 1 px `--line` border and `--r-2` corners. Header row `--sunken`, 13 px, weight 600, `--ink-muted`. Rows have 8 px top and bottom and 12 px side padding (36 px with one line) and `--line` dividers, no row hover (only the links and buttons inside react). Row actions sit on the right. Under 640 px the header hides and each row becomes a short block (tidy-up round, §7.1 P12; until then each cell stacked with its column name above it): the first column's cell is the block's title line (`--t-ui` 600), and the cell of a column marked `actions: true` sits at that line's right end; every other cell with a value follows as one label and value line (label `--t-small` `--ink-muted` in a 96 px column, value `--t-ui`), 4 px apart, with no dividers between them; 12 px padding, blocks divided by `--line`. Empty cells are left out (the hidden "none" of §5.20 stays for screen readers). From 1024 px a data table uses the full main column, not the 720 px reading column (§7.1 D8). Used by members, trash, users, groups, spaces and both audit logs.

### 5.18 Confirming destructive actions

- **Inline confirm:** removing a role or a member opens a `--del-bg` / `--del-ink` strip under the row that states the consequence ("They keep editor through group Platform.", "They lose access to Engineering at once.") with Cancel and the destructive button.
- **Confirm dialog:** purge ("This can't be undone.") and revoking another user's site admin.
- **Typed confirm:** deleting a space asks for its key to be typed.
- **Last admin rules:** your own site admin switch and Deactivate are disabled on your own account, with a NOTE saying why. Removing the last admin role of a space is refused with "This space needs at least one admin."

### 5.16a Admin users: sign-in links and dates (UX round: people)

- **Create user** asks how the person gets in, a choice group with "Sign-in link" (default; "They open the link and choose their own password. Nothing to read out loud.") and "Temporary password" ("You give them a temporary password. They must change it when they first log in."). The result is the secret reveal (§5.11) with the link or the password.
- **User detail** adds "Make a sign-in link" beside Reset password for active accounts. It shows the link once and makes every older unused link for that person stop working. Making one for a deactivated account is refused with "Turn this account back on before making a sign-in link."
- **Dates:** every date in Administration (Users last login, the audit tables and their tooltips, User detail) uses the app's date helpers: relative text ("2 hours ago") with the exact time in a `title` / hint, as in §3 Time.

### 5.19 Members and roles

One row per person, then one per group (with a Mono "group" tag). The effective role in weight 600, then every grant on one muted line, highest first ("editor through group Platform, viewer directly"). The role select edits only the role given here; a row with group access only says "None. Change it on the group's row." Under the table, an **Add a person** form (exact username, role select, Add) and an **Add a group** form (available group select, group role select, Add group). An unknown or deactivated username shows the server's message under the field. A refused change (last admin) shows a form alert above the table and the rows go back to what the server holds.

**People picker (UX round).** The username field of Add a person, and of Add a member on Group detail, is a people picker: the field stays a plain text field holding the username, and typing part of a name or a username opens a list of up to 8 active people (display name, `@username` in Mono; the shared suggestions list of §5.24). Arrow keys move, Enter picks the highlighted row and fills the field with its username, Escape closes the list, a click picks, and moving focus away closes it. Typing an exact username and pressing Enter still adds that person: an exact match is highlighted from the start and Enter then submits the form. Copy: hint "Start typing a name or a username, then pick from the list."; nothing found "No one matches \"zz\". Check the spelling, or type the exact username."; search failed "Couldn't search people. Type the exact username instead, or keep typing to try again." A screen reader hears a combobox, the highlighted row, and "3 people found" in a polite status. The search is open to any signed-in user (`GET /api/people`) and answers only the display name and username.

### 5.20 Audit log

- **Filters:** Event, Actor (text), Space (site-wide only), From and To dates, and a ghost "Clear filters".
- **Columns:** When (exact time, never relative); Actor (initials, name, key mark whose tooltip adds the agent's own client name and version; "Unknown" and "Command line" muted with no avatar); Event (a plain label over the action code in Mono); Space (site-wide only); Target; Change (one-line summary); IP address (Mono, "Local" for the CLI).
- The event label is a disclosure that opens a panel across the row: exact time, IP, made through (web app, API key or command line), and a Field / Before / After grid using `<del>` and `<ins>`. Same in Site admin and Space settings.
- **Empty cells (polish round, review3 r9):** a cell with no value (Space, Target, Change, IP address) shows nothing, never the word "None"; screen readers get "none" (a visually hidden span). The details panel leaves out the IP address row when there is no address.
- Newest first, "Load older events" below, "That's every event." at the end. Read-only, no row actions.
- **Width (fix round 5):** the table uses the whole main column (no 720 px limit). The Actor cell has the person on one line and the key mark with its name on the next. Text wraps between words; only a single token wider than its column (a path, an IPv6 address) breaks. An event with no plain label shows its code once. From 640 to 1279 px the IP address column is left out (it is in the details panel) and cells are tighter, so there is no sideways scroll from 1024 px up.
- Built in ticket 17: shared `AuditFilters`, `AuditTable`, and `AuditLogPanel` parts used by `AdminAudit` and the lazy-loaded Space settings Audit tab. Under 640 px rows stack with column labels above values.

### 5.21 Switch and choice group

- **Switch:** a `role="switch"` button, 40 × 24 track (`--r-1`), square thumb; on: `--action` track, `--on-action` thumb; a visible On or Off word beside it. When a rule blocks it, it is disabled and `aria-describedby` points to the NOTE that explains why.
- **Choice group:** a few mutually exclusive options shown together (theme: System, Light, Dark) as a `role="radiogroup"` named by its heading: each option is a `role="radio"` button with `aria-checked`, one tab stop, arrow keys, Home and End move and select. Radio semantics, not `aria-pressed`, because exactly one option is always chosen. Toolbar-button look, 30 px (44 px on touch), pressed `--sel-bg` with `--action` text, inside a 1 px `--line` frame with `--r-2`. Not pill-shaped.

### 5.22 Search, history and space home

- **Search results:** its own screen (`/search`), results update as you type, title matches first. Each result: title link, space name and key in muted 13 px, a snippet of about 150 characters, the actor line. Matched words are bold on `--sel-bg` with `--ink`, rendered via `<mark>` from highlight ranges without raw HTML, so the match does not rely on colour. One Space select beside the result count, shown only when you can see more than one space; no Search button, because results update as you type and Enter runs the search at once (tidy-up round, §7.1 P14). Each result: the space name only (no key), and the compact actor line. Under the count bar, one notice line (`--ink`, 14 px, `role="status"`) when a partial match ran: "No result has all these words. Showing the results with most of them." Search never rewrites the words typed (review2 m2: "please review" must not turn into "place review"). When nothing matches and a close spelling would, the screen shows the empty state for the words typed and, under it, one line "Search for deployment instead?" as a link (`--action`, to `/search?q=deployment`, keeping the Space filter); it is not shown when anything matched, not even a comment or a partial match. In the header, `/` focuses the search field (ignored when typing in inputs, textareas, selects, or the editor), debounced live results appear in a floating popover (up to 5 hits plus "See all results"), and widths under 640 px collapse the header field to a search icon linking to `/search`.
- **Ticket rows outside the ticket screens (review2 n7).** A ticket in search results, in the recent changes on Home and on a space home, shows the type icon (`TicketTypeIcon`, 16 px, its name as the accessible name) and the key (`TicketKey`, mono, `--ink-muted`) before the title, and the title links to the ticket screen (`/s/<space>/t/<number>`), not the page. A page row is unchanged. The match highlight and the actor line work as before.
- **History:** versions on the stream line. Tick two versions and press one primary "Compare vA and vB"; a third tick drops the oldest. The version number opens that version's own change. "Show older versions" at the end. (Built in ticket 26: agent versions join the vertical `--line` trunk from a horizontal side branch, page view shows the ghost History button for all roles and links `vN` in `ActorLine` to `?to=N`.)
- **Diff header:** From and To selects, each with its actor line. Restore (editors only) restores the From version and says "Restore saves the text of vN as a new version". (Ticket 26 builds the From and To pickers with actor lines and leaves the Restore slot for ticket 27.)
- **Save conflict:** when a save is refused because someone saved first, the editor body is replaced (not a dialog) by a warning "Changed by <name> while you were editing", the diff with a switch between "Their changes" and "Your changes", and a bar with Copy my text, Take their version (asks "Drop your edits?" first) and **Keep my text** (primary). Nothing is saved or dropped until the user chooses. When the server says the two edits touch different parts of the page (`merged` in the 409), a primary **Keep both changes** comes first in the bar with the line "Your edits and theirs touch different parts of the page, so both can be kept.", and Keep my text becomes secondary; without a merge the screen is as above.
- **Move to:** a dialog with a radio list of the space's tree (top level first, then the tree with stream lines) and a Position select ("First", "After <sibling>"), with a "New place:" preview (`<space> / ... / <page>`). The page itself and its children are listed but disabled, with the reason beside them ("This page", "Child of this page").
- **Space home:** a generated overview, not an editable page. The title comes first; **Space settings** (space admins only) is a secondary button at the end of the title row, never above the title. When tickets are off for the space and you are its admin, one muted line "Tickets are off in this space." and a **Turn on tickets** button sit under the description (UX round: the button turns tickets on right there with the call the Space settings switch makes, with a busy state; the line and button go, the sidebar gets its Tickets section, and a toast says "Tickets are on. The first key is ENG-1." with **Open tickets**, which goes to the space's ticket list. If the server refuses, "Tickets are still off. Check your connection and try again." shows under the button. Space settings, Tickets shows the space's real prefix as the prefix field's value once tickets are on, never an empty field); everyone else sees nothing about tickets. Then: description, top-level pages with child count and last editor, then "Recent changes in <space>": the newest 10 changes of that space (`GET /api/recent?space=<key>&limit=10`) in the Home rows without the space name, with their own loading, empty ("No changes yet. Edits by you and your team will show up here.") and error states. There is no longer list per space yet, so no "show more" link. It loads in its own chunk after the first paint. Empty space: "This space has no pages yet." with **Create the first page** for editors and a plain line for viewers. Until pages exist (ticket 18) the editor's button is disabled with a visible "Coming soon" beside it.

### 5.23 API keys and Connect an agent (M2)

- **API keys** is a data table (§5.17) with three columns and the actions cell: **Key**, Created, Last used ("Never used" in `--ink-muted` until the first call), and Revoke. Revised 2026-12-19 (owner feedback, M2 01 board): the Key cell leads with a 28 px `--sunken` tile holding the key glyph (§4.5), then the key name (600) over one muted 13 px line "Agent: <client last seen>" (the client name without its version; for "mcp-remote" it adds ", the bridge Claude Desktop and T3 Code use"), or "No agent has connected yet" before the first call. The separate Client last seen column is gone. Revoke uses the inline confirm (§5.18): "Agents using <name> stop working at once. Their past edits keep the key mark that names <name>." One muted line under the table shows the key glyph and says "Your edits made with a key show [key] beside your name; pointing at it, tapping it or tabbing to it shows the key's name. "Agent" is the name the agent gave itself when it last connected; site admins see it in the audit log." **Connect an agent** is the one primary.
- **Connect an agent** is its own page under API keys. At the top an **agent scope** box (1 px `--line`, `--r-2`) lists "It can" (Search and read pages and tickets you can open; Create, edit and move pages you can edit; Create, update, move and comment on tickets you can edit; Link tickets to each other; Run sprints: create, start and complete them; Restore an older version of a page or ticket; Attach files to pages; Comment on pages, watch them and read your notifications) and "It can't" (Delete anything; Manage users, groups or spaces), ending "Same permissions as you, never more." Attach files was added with M3 ticket 11; link tickets, run sprints and restore a version were added in fix round 4, so the list matches the README's MCP line and a person granting a key sees that it can complete a sprint.
- **Four numbered steps** split by `--line` dividers, each with a 28 px Mono number square that turns `--sel-bg` / `--action` when done:
  1. Pick your agent: a choice group (§5.21) of the supported clients in SPEC §12.
  2. Name the key: defaults to the agent's name. The visible hint (never a tooltip) says the name is the agent's identity and everyone who can see your edits sees it in the key mark: "Made by <key name> with <your name>'s API key". After creation it becomes the secret reveal (§5.11) and repeats that sentence.
  3. Connect it: in-page tabs (`role="tablist"`, arrow keys) for the setup command or config and for a prompt to paste into the agent. Snippets wrap instead of scrolling, so the key is never hidden. A primary Copy and "Copy it now. You won't see this key again." Clients that can't configure themselves get a note and "Show the config" instead of a prompt.
  4. Check the connection: Waiting (static clock icon, no animation, "it checks every 5 seconds"), Connected (TIP look, "Connected: <client> made its first call."), No call after 2 minutes (IMPORTANT look, "Still checking", then four causes, each with its fix: no call yet because the agent hasn't loaded the server, the URL is wrong, the agent's machine can't reach the server (open `/SKILL.md` there), the key was pasted wrong), Check failed (CAUTION look: this page lost touch with the wiki, it keeps trying every 5 seconds), or Key revoked (CAUTION look, Start again). Checking never stops while the page is open.
- **Placeholders on the board and in docs:** host `https://wiki.example.com`, key `trib_XXXXXXXXXXXX`. The real page fills in `TRIB_BASE_URL` and the new key. Setup text per client is the SPEC §12 table; Antigravity also shows the `agy mcp add` command as an alternative to the config file.

### 5.24 Comments, attachments, mentions and the inbox (M3)

Board: "M3-01 Team trial" on the design canvas (proposed 2026-12-19, revised the same day after owner feedback, approved by the owner 2026-12-19). Component names and props are in [docs/FRONTEND.md](docs/FRONTEND.md) §5.

**Owner decisions, 2026-12-19.**
- Collapsed edits in the inbox read "Rina Putri and 2 others edited <page> 5 times" with "Compare v12 and v17". The server stores `edit_count` and `from_version` with the notification (SPEC §6, migration 0010).
- Space admins can restore trashed attachments, from the page's Attachments section (below).
- The audit log records every comment delete, including a space admin deleting someone else's.
- The unread count refreshes when the tab regains focus and on every in-app navigation. No timer, no polling.
- The people picker lists every active user of the site: people who can see the space first, then the rest under "Can't see <space>".
- Restoring trashed attachments is for space admins only; editors don't get Show trashed files (the server is tightened to match).
- Agents can attach files (M3 ticket 11): MCP `upload_attachment` for generated files up to 1 MiB, returning a Markdown link, and the HTTP upload route with the agent's key for files on disk. Deleting stays browser-only. Their files carry the key mark (§5.3).
- The comment box has an **Attach file** button for editors and space admins, so a phone can attach without dragging.
- Outside the audit log the key mark's tooltip names the key, not the agent client. Showing the client there would need the server to store it per version and per comment; not done.

**Watch button.** Ghost, `aria-pressed`. Off: the label "Watch", the crossed eye icon, no border. On (UX round): the label "Watching", the open eye icon, `--sel-bg` fill, `--action` text and a 1 px `--action` border. The fill alone is 1.18:1 against the page, so the border carries the state: `--action` on `--surface` is 8.3:1 in light and 8.5:1 in dark (3:1 needed for a component boundary). The same rule applies to any ghost button with `aria-pressed` (`Button`). Pressing it says what changed in a toast, naming the thing: "Watching. You'll get a notification when someone else edits or comments." or "Stopped watching. You won't get notifications for this page." ("this ticket" on a ticket view). The rail's Watchers line follows ("You and 2 others").

**Attachments on the page view.**
- A section under the page text, above Comments, with the §4.3 section gap (`--section-gap` above and below the `--line` divider): an h2 "Attachments" with the count in `--ink-muted` ("3 files", "1 file"), then the list, then for editors the hint "Drop files anywhere on this page, or paste an image while editing. Up to 25 MB per file." (the number is the server's `TRIB_MAX_UPLOAD_MB`).
- **No files: no section at all** for viewers and editors. A space admin still sees the section with "No files on this page." so the trashed files stay reachable. Editors attach with Attach file in the title row or by dropping a file anywhere on the page; the section appears with the first upload.
- **List:** a box with a 1 px `--line` border and `--r-2`, one row per file: a 40 px `--sunken` tile with the file extension in Mono (PNG, PDF, MD; no thumbnails, so nothing is drawn from a file the browser hasn't checked), the file name as an `--action` link (images open the preview, other files download), then one muted 13 px line: size in Mono, uploader (with the key mark of §5.3 when the attachment's `via` is set), relative time with the exact time in `title`. On the right: ghost mini **Preview** for images, and for editors a 28 px trash icon button labelled "Move <name> to trash".
- **Move to trash:** the inline confirm (§5.18) under the row: "Move <name> to the trash? Links to it on this page stop working." with Cancel (focused) and **Move to trash**. Then a toast "Moved <name> to the trash." For a space admin the toast carries the action **Restore**.
- **Trashed files (space admins):** under the list, a ghost mini **Show trashed files** (`aria-expanded`, `aria-controls`; "Hide trashed files" when open). Opening it loads the page's trashed attachments (`?trashed=true`): "Loading trashed files…", then a bordered list in the same row style (extension tile, name, size, uploader, "moved to the trash <time>") with a ghost mini **Restore** ("Restore <name>" for screen readers). Restore puts the file back in the list above and toasts "Restored <name>. Links to it work again." Empty: "No files from this page are in the trash." Load failed: "Couldn't load the trashed files. Check your connection and try again. The files on this page still work." + Load trashed files again. Restore failed: "Not restored. Check your connection and try again." (`role="alert"`). Hint under it: "Space admins can restore a file here. It comes back to the list above, and links to it work again." The trashed list has no "moved by" because the server doesn't store it.
- **Dragging a file** over the page (editors only): a drop zone at the top of the section, 2 px dashed `--action` border on `--sel-bg`, "Drop to attach to <page title>" in `--action` and "Up to 25 MB per file. Several files at once are fine." in `--ink`. The dashed border is the one place a dashed line appears: it marks a drop target, which is a real state. Viewers get no drop zone, because they can't upload (SPEC §8).
- **Uploading:** a row at the top of the list with the name, a 4 px `--action` progress bar on `--line` (`role="progressbar"`, no animation beyond the width following real progress) and "Uploading, 1.1 of 2.4 MB", plus ghost mini **Cancel upload**. Success: the row becomes a normal file row and a toast says "Attached <name>."
- **Too large:** checked in the browser before any upload, against the server's limit. An error row (`--del-bg` tile with the warning icon, `--del-ink` text, `role="alert"`): "**Not attached: <name> is 180 MB.** Files can be up to 25 MB on this wiki. Share a link to the file instead, or ask a site admin to raise the limit." with Dismiss.
- **Failed:** the same error row: "**Couldn't upload <name>.** The connection dropped partway. Check your connection and try again." with **Try again** and Dismiss.
- **Image preview:** a dialog (§4.4 floating shadow, `--r-3`, up to 640 px wide) titled with the file name in Mono, the image at full width, the size, uploader and time, then Download and Close. Escape closes it and focus returns to the Preview button.
- **Viewer:** the list and Preview only; no Attach file, no trash buttons, no drop zone, no hint, no trashed files.

**Attachments in the editor.**
- The toolbar gets **Attach file** (ghost, paperclip). Dropping a file on the editor shows the same drop look over the editor surface: "Drop to attach to <page title>" and "Images appear where you drop them. Other files are added as a link. Up to 25 MB per file." Pasting an image works the same as dropping it.
- The file uploads at once and appears where it landed as a placeholder block (`--sunken`, `--r-2`): "**Uploading screenshot.png**, 0.6 of 1.0 MB", a progress bar, and Cancel upload. Done: the image itself (or a link for other files). Failed: the block turns `--del-bg` / `--del-ink`: "**Couldn't upload <name>.** Check your connection and try again. Nothing else in the page is lost." with Try again and Remove. Too large: "**Not attached: <name> is 140 MB.** Files can be up to 25 MB on this wiki. Share a link to it instead." with Remove.
- **Insert in page:** under the editor an "Attachments" list repeats the page's files (extension tile, name, size and uploader), each with a ghost mini **Insert in page** ("Insert <name> in the page" for screen readers). It puts the image at the cursor for images, or a link with the file name for any other file, and toasts "Inserted <name> at your cursor." (or "Linked <name> at your cursor."). With no cursor in the text yet, it goes at the end. Hint: "Insert in page puts an image where your cursor is, or a link for any other file. With no cursor in the text yet, it goes at the end." Picking a file by typing (a picker on `[[` or similar) is not in this round.
- Under the editor, always: "Files upload as soon as you add them and stay attached to the page, even if you cancel this edit." Saying so is the honest version of how attachments work (they belong to the page, not to the unsaved edit).
- On a new page that has not been saved yet there is no page to attach to: Attach file is disabled with the visible hint "Save the page first to attach files.", and a drop shows the same sentence instead of the drop look.

**Comments.**
- A section under Attachments: h2 "Comments" with the count of live comments in `--ink-muted`. Threads in order of their first comment, oldest first, so a thread reads top to bottom.
- **Comment:** 30 px initials avatar, name (600), the key mark for comments made through an API key (§5.3), relative time with the exact time in `title`, and "· Edited" in `--ink-muted` once edited (exact time in `title`). The body is Markdown rendered like pages, at body size. Under it, ghost mini text buttons: **Reply**, then **Edit** and **Delete** on your own comments; a space admin also gets **Delete** on everyone's (SPEC §8). Actions are text, not icons: the words are short and Delete must never be guessed from a glyph.
- **One level of replies:** replies hang 24 px in from a 1 px `--line` stream line that starts under the parent's avatar (§3). Reply on a reply answers in the same thread and starts the box with "@<their username> ", so the person still hears about it.
- **Composer:** the user's avatar, the visible label "Add a comment" (reply boxes: "Reply to <name>", or "Reply in this thread" under a deleted comment), a textarea at body size, the hint (tidy-up round, §7.1 P6 and S10: one line, "Markdown and @mentions work.", plus "Drop or paste a file here." for editors and "Ctrl+Enter posts." only on a device with a mouse; before, it was "Markdown works. Type @ to mention someone. Attach a file, or drop or paste one here. Ctrl+Enter posts."), for editors and space admins a ghost **Attach file** button with the paperclip icon and its visible label, left of Post comment (it opens the file picker and goes through the same upload states as a drop), and the secondary **Post comment** (**Post reply** in a thread, with Cancel). Viewers comment too (SPEC §8).
- **Files in a comment** (editors and space admins, who can upload; SPEC §8): Attach file, or dropping or pasting a file on the comment box, shows the drop look over the textarea, "Drop to attach to <page title>" and "It joins the page's files and a link goes in your comment. Up to 25 MB." The file uploads as a page attachment. While it uploads, a row under the box shows the name, the progress bar ("Uploading rollout-plan.pdf, 1.1 of 2.4 MB") and **Cancel upload**; posting meanwhile says "Wait for <name> to finish uploading, or cancel it." Done: the link `[<name>](<url>)` is added at the end of the draft and a status line says "Attached <name> to this page and linked it in your comment." Too large (checked before upload): "Not attached: <name> is 180 MB. Files can be up to 25 MB on this wiki. Your comment is kept; share a link to the file instead." + Dismiss. Failed: "Couldn't upload <name>. Your comment is kept. Check your connection and try again." + Try again, Dismiss. A viewer's drop is stopped (the browser must not open the file) and a status line says "Viewers can't attach files to this page. Your comment is kept." Viewers get no Attach file button, no drop look and no file hint. Phone has no drag and drop, so Attach file is the way there (paste works too).
- **Posting:** the button reads "Posting…" and ignores clicks, and the textarea is read-only. Done: the new comment appears with the `--sel-bg` highlight and a toast "Comment posted." An empty box: "Write a comment first." under it, the textarea marked invalid.
- **Failed:** "Comment not posted. Your text is kept, try again." in `--del-ink` under the button, `role="alert"`; the text stays in the box.
- **Edit:** the body becomes a textarea labelled "Edit your comment" with **Save comment** ("Saving…") and Cancel. Failure: "Comment not saved. Your text is kept, try again."
- **Delete:** the inline confirm under the comment, focus on Cancel. Own comment: "Delete your comment? This can't be undone." or, when it has replies, "Delete your comment? Its replies stay, under "Comment deleted"." A space admin on someone else's: "Delete <name>'s comment? You can do this as a space admin. This can't be undone." Then a toast "Comment deleted."
- **Deleted with replies:** the comment keeps its place as an empty 30 px avatar outline and "Comment deleted" in `--ink-muted`, with no name, time, body or actions; its replies stay under it. A deleted comment without replies disappears.
- **Opened from the inbox:** the target comment (anchor `#comment-<id>`) gets a `--sel-bg` background, without animation, and the page scrolls it into view.

**Mention picker** (comment boxes and the editor).
- Typing `@` opens a popover under the text (the floating shadow, `--r-3`, up to 340 px) that filters every active user of the site as you type (owner, 2026-12-19): up to 8 people, each a 24 px initials avatar, display name and `@username` in Mono `--ink-muted`. People who can see the space come first. Matching people who can't see it follow under a group label "Can't see <space>", each with the line "They won't be notified, because they have no role in this space." You never mention yourself, so you are not listed.
- Keyboard: the text field is a combobox (`aria-activedescendant`); ArrowUp and ArrowDown move, Enter or Tab inserts "@username ", Escape closes and leaves what you typed. Clicking a row inserts it too.
- Picking someone who can't see the space still works, and a box with the IMPORTANT look (§5.7) under the field says why it won't reach them: in a comment, "@ayu can't see Engineering, so Ayu Pratiwi won't get a notification. Ask a space admin to add them, or post without them."; in the editor, "... won't get a notification when you save. Ask a space admin to add them, or save without them." The WARNING look is not used, because its tint is the orange that means "for you".
- States: "Finding people…" (after 300 ms), "No one called "<text>". Check the spelling, or keep typing.", and "Couldn't load people. Keep typing to try again, or finish the name yourself." in `--del-ink`.
- **After the comment or the save.** The server answers with the people it could not notify (`mentions_without_access`). A comment shows the same IMPORTANT box under the new comment with the past wording: "@ayu can't see Engineering, so Ayu Pratiwi didn't get a notification. Ask a space admin to add them." A page save does not leave the editor: the screen says "Page saved", shows that box and an **Open the page** link. Without such people the save goes to the page as before.
- The picker asks the server on every change to the word and shows the newest answer; the text field keeps the textbox role and points at the active row with `aria-activedescendant`.

**Bell and inbox.**
- The bell is a link to `/inbox`, labelled "Inbox, 3 unread" or "Inbox, nothing unread" (`aria-label` and `title`), with `aria-current="page"` on the Inbox. The count refreshes when the tab regains focus and on every in-app navigation, never on a timer (owner, 2026-12-19). The badge is `--accent` with `--on-accent` text, 18 px tall, `--r-1`, and reads "99+" above 99. No popover: a popover would load notifications on every screen.
- **Inbox page:** one 720 px column, no sidebar. h1 "Inbox", **Mark all read** (secondary) on the right, and the line "Mentions of you, replies, and comments and edits on pages you watch. Newest first." Rows are grouped under day labels (Today, Yesterday, then the date) in a bordered list like §5.17.
- **Row:** the 8 px marker, a 24 px initials avatar, one sentence (actor name, the key mark when it came through an API key, what happened, and the page title as an `--action` link, weight 600), a one-line snippet in `--ink-muted` (the comment's first words, or for edits "Compare v12 and v17"), and the time on the right (on phone, under the text). Unread: `--accent-tint` background, weight 600, the `--accent` marker and a hidden "Unread:" for screen readers. The link goes to the comment anchor, or to the diff for edits and page mentions, and opening it marks the row read.
- **Sentences:** "mentioned you in <page>" (page mention, opens the diff of that version), "mentioned you in a comment on <page>", "replied to your comment on <page>", "replied to <name>'s comment on <page>", "commented on <page>", and collapsed edits "Rina Putri and 2 others edited <page> 5 times" with the snippet "Compare v12 and v17". An agent's action reads "Bayu Santoso" plus the key mark, whose tooltip says "Made by Claude Code with Bayu Santoso's API key."
- **Mark all read:** "Marking read…" while busy; then every row loses the tint, the badge goes, and a toast says "Marked 3 notifications read." Failure: "Not marked read. Check your connection and try again." under the title row.
- "Show older notifications" at the end ("Loading…" while busy), then "That's every notification."

**Home: unread notifications.** When something is unread, an "Unread for you" block sits above Recent changes in the wide column, with the unread count in `--ink-muted` and an "Open inbox" link: up to 5 unread rows in the inbox row style. On phone it comes first, above Your spaces, because it is about you. Nothing unread: no block at all. Its loading and error states stay inside the block and never block the rest of Home.

**Notifications settings** (`/profile/notifications`, a row under Your account).
- h1 "Notifications" and "How Tributary tells you about mentions, replies and changes to pages you watch."
- **Email:** a Switch (§5.21) "Email me about unread notifications", with the hint "At most one email every 5 minutes, listing what's still unread, mentions first. Sent to <email>. Applies at once." It has no save button; after a change, "Saved." and what it means ("You'll get emails about unread notifications." or "No more emails. Your inbox still fills up."). A failed save puts the switch back and says "Not saved, so the switch is back where it was. Check your connection and try again."
- **No mail server** (`TRIB_SMTP_URL` unset): the switch is disabled and a NOTE says "This wiki can't send email yet, because no mail server is set up. A site admin can add one with TRIB_SMTP_URL. The bell and your inbox work without it." **No email address** on the profile: disabled, with the NOTE "Your profile has no email address. Add one in Profile to get these emails."
- **Watched pages:** h2 with the count, the hint "You watch a page when you create it, edit it or comment on it. You get a notification when someone else edits or comments.", then a bordered list: page title (an `--action` link) over the space name, and a ghost mini **Unwatch** ("Unwatch <title>" for screen readers). Unwatching removes the row and shows a toast "Stopped watching <title>." with the action **Watch again**.

### 5.24a Writing extras: templates, comments on selected text, taking a page out (growth round, 2026-12-25)

**More menu on the page view.** Wide screens get a ghost **More** menu (`ui/Menu`) between Move to trash and Edit page; under 800 px the same items are added to the existing More menu, after History and before the destructive Move to trash. Items, in order: **Comment on selection (Ctrl+Alt+M)** (only while text is selected in the page; the shortcut is in the item's words), **Use as a template** (editors and space admins; reads **Stop using as a template** on a template), **Download Markdown**, **Print or save as PDF**. Toasts: "<title> is now a template. It shows under Start from on New page." and "<title> is no longer a template."

**Templates.**
- A template page shows a small "Template" label after its title in the page tree (`--ink-muted`, Mono 12 px, a 1 px `--line-strong` border, `--r-1`), so it is a label, not colour alone.
- **New page** gets a "Start from" choice above the editor, under the title. Blank is first and selected; this space's templates follow by title; the built-ins ("Meeting notes", "Decision record", "How-to guide") come last, each with " (built in)" after the name. It is a `ui/Select`. Hint: "Picking one fills the editor. Nothing is saved until you press Create page. {{date}}, {{title}} and {{author}} are filled in when the page is created."
- Picking a template while the editor holds text the person typed asks first, inline under the choice: "Replace what you typed with this template?" with **Replace** and **Keep my text** (the choice returns to what it was). An untouched editor or a previous template's text is replaced at once.
- States: loading "Loading templates…" (after 300 ms) beside the choice, which already works for Blank; failed "Couldn't load templates. You can still start from a blank page." with **Try again**; a space with no templates still lists the three built-ins.
- Built-in texts (headings, a task list, one line of guidance each) follow §8: plain, no exclamation marks, no em dashes.

**Comments on selected text.**
- **Selecting.** Selecting text inside the page content (not in a code block, not in the title or the comments) shows a small **Comment** button above the end of the selection (`ui/Button` mini, secondary, `--shadow-float`, `--r-2`). It is reachable by keyboard through the More menu item and Ctrl+Alt+M, which do the same. It opens the comment box under Comments with the quote above the field: the caption "Commenting on" and the quote in a block with a 2 px `--accent` line on the left, three lines at most, with a ghost mini **Remove quote** (the comment then posts as an ordinary comment). Focus moves into the textarea; the page scrolls to the box.
- **Marks.** Anchored text in the page is wrapped in a `mark` with a 2 px `--accent` underline and an `--accent-tint` fill, so it reads in both themes without relying on colour alone (the underline is the cue; the fill is the second). It is focusable (`tabindex="0"`, `role="button"`, the accessible name "Comment on this text, show comment"); clicking it or pressing Enter scrolls to its comment and focuses the comment's **Show in page** link target (the comment gets the `--sel-bg` highlight of §5.24 and the focus ring).
- **In the list.** An inline comment shows the quote above its text (the same block as in the composer) and a ghost mini **Show in page** (scrolls to the mark and focuses it). When the quote can no longer be found: "The text this comment was on has changed." with the quote still shown, and no Show in page. **Resolve** (ghost mini, editors, space admins and the comment's author) moves the thread under a folded disclosure **Resolved comments (2)** below the open ones (`aria-expanded`); resolved threads lose their mark in the page. Inside the folded list the button reads **Reopen**. Toasts: "Comment resolved." and "Comment reopened." Failure: "Couldn't resolve the comment. Check your connection and try again." (`role="alert"` under the buttons).
- **Focus after Resolve (fix round 4).** The thread leaves the list, so focus goes to the next thread's first button, or to the Comments heading (`tabindex="-1"`) when there is none. Reopen does the same.
- Replies, Edit, Delete, mentions and notifications work as for any comment (§5.24). The count in the heading counts open and resolved comments together.
- Everything for this loads lazily: the page's first load has no new code; the selection listener, marks and the folded list load with the comments after the text has rendered.

**Taking a page out.**
- **Download Markdown** is a link to `/api/spaces/<key>/pages/<id>/markdown` (a real download; the title becomes the file name).
- **Print or save as PDF** calls `window.print()`. The print stylesheet (`styles/print.css`) shows only the page title, a line "Version 3, last updated 25 December 2026" and the content. Hidden: the header, sidebar and page tree, breadcrumbs, actor line, title-row actions, right rail, attachments panel, comments, toasts and drafts notices. Links show their address after the text (`a[href]::after`, not for in-page `#` links or `[[links]]`), code blocks wrap, and images, tables and Mermaid diagrams are at most the page width. Both themes print as light: the page sets `data-theme="light"` on `beforeprint` and restores the person's theme on `afterprint`. The version line is added by the page view on `beforeprint` (hidden on screen), and link addresses come from a `data-print-href` attribute it sets at the same time.
- **Times on paper (fix round 5):** a printed comment shows the date and time as the tooltip does ("Dec 25, 2026, 6:17 AM"), never "now" or "4 minutes ago". Both forms are in the page and the print stylesheet picks one. Activity does not print.
- Tickets have the same two items in a More menu on the ticket view (§5.25, Taking a ticket out).

### 5.25 Tickets (M4, list, view, create, My tickets and settings built; board, backlog and sprints not yet)

The ticket screens of SPEC §17.8 drawn in the v1.0 look; the board's "Reed (chosen)" tab shows the board and the ticket view, on desktop and at phone width. Each part below is one component in `web/src/parts/` (names in docs/FRONTEND.md §5). Viewers see every part read-only: no drag handles, no hover on field values, no create button. Controls a viewer cannot use are hidden, never disabled.

**Key chip (`TicketKey`)**
- The key (`ENG-42`) in Red Hat Mono, `--t-small`: `--ink-muted` on cards and rows, `--ink` 600 at the top of the ticket view next to the type icon.
- As a link (in text, `[[ENG-42]]`, and in the epic field): `--action`, underlined on hover, focus ring. A resolved ticket's link gets the check glyph after the key, so "done" never depends on colour.
- Missing or no access: plain `--ink-muted` text with the title "Not found, or you don't have access." (same rule as a missing wiki link).
- Ticket view: a ghost mini **Copy key** beside the key, "Copied" for 1.5 s (tidy-up round, §7.1 P3: an icon button with the copy glyph, named "Copy key ENG-42", at every width).
- **Ticket view title row** (**tidy-up round, §7.1 S2, S3, P3 and D10: Watch, More and Edit on desktop; More and Edit on phone; History, Move to trash and the rest move into More, Move to trash last as a `danger` item; the confirm, toast and Undo below stay**) (right side, in this order before the round): **Watch** (ghost, `aria-pressed`, the same button and toasts as the page view), **History** (ghost), **Move to trash** (destructive, editors and admins), **More** (ghost menu, everyone who can see the ticket; below) and **Edit** (primary). Move to trash opens the same confirm dialog as for a page, worded for the ticket ("Move ENG-42 \"Login fails\" to the trash? Its 1 sub-task goes with it. A space admin can restore it from the trash."), then the browser goes to the ticket list and the toast has Undo (space admins). A trashed ticket shows in Space settings, Trash with its key before the title.
- **Taking a ticket out** (review 4 finding s8, 2026-12-25). The **More** menu is the page view's menu (`ui/Menu`, ghost button, menu aligned to the end) with two items: **Download Markdown**, a link to `/api/spaces/<key>/tickets/<number>/markdown` (a real download named `<KEY-n> <title>.md`; the same text the space export writes for the ticket, with its links and comments), and **Print or save as PDF**, which calls `window.print()`. Viewers get both. Wrapping rules are the title row's: the actions wrap under the title on a narrow screen.
- **Ticket print** (`styles/print.css`, the page rules stay). Kept: the key row (type icon and key), the title, the "Parent of" line on a sub-task, the fields as a plain two-column list (label, then value, no borders, no chevrons, no button chrome; the status shows as its lozenge), the text, Sub-tasks, Links, Attachments (the list) and Comments (open threads, with quotes). Hidden: the header, sidebar, toasts, breadcrumbs, the title-row actions (Watch, History, Move to trash, More, Edit), Copy key, Add sub-task, Link ticket, Remove, Attach file, the comment composer and its Post comment, every comment button, the Activity list, and any other button. Long lines wrap (`overflow-wrap: anywhere`). The ticket view sets `data-theme="light"` on `beforeprint` and puts the person's theme back on `afterprint`, as the page view does. Resolved comments stay folded (their toggle is a button), so they do not print.
- **Edit ticket** (polish round): the ticket's **Edit** button goes to `/s/{key}/t/{number}/edit`, the same editor screen in ticket mode: heading "Edit ticket", button "Save ticket", summary hint "Shown in the ticket history.", the attachment hint says "ticket", and Cancel and Save return to `/s/{key}/t/{number}`. An old `/s/{key}/p/{id}-{slug}/edit` address of a ticket moves to the new one without a history entry. Drafts, the draft notice and the leave guard are unchanged (same draft key). The Create ticket dialog hint reads "Create the ticket first to attach files."

**Status lozenge (`StatusLozenge`)**
- 22 px tall, `--r-1`, `--t-small` 600, an 11 px status glyph before the name. The look follows the status category, so custom status names still read correctly:

| Category | Background / text | Glyph | Measured (light / dark) |
|---|---|---|---|
| To do | `--sunken` / `--ink-muted` | ring | 5.64 / 6.82 |
| In progress (also In review and any custom status in that category) | `--sel-bg` / `--action` | half-filled circle | 5.38 / 6.87 |
| Done | `--ink-muted` / `--surface` | check | 6.53 / 7.39 |

- Names longer than 16 characters are cut with an ellipsis and keep the full name in `title`.
- **Interactive variant** (ticket view, phone ticket view): a button at button height (32 px, 44 px on touch) with a chevron after the name. Hover: inset 1 px `--line-strong` ring. Focus: the focus ring. Open: a menu of the space's statuses grouped by category, the current one checked. Saving: the new lozenge shows at once with the name and "Saving…" for screen readers (`aria-live`). Error: it goes back and a toast says "Status not changed. Check your connection and try again." Viewers get the plain lozenge.

**Priority icon (`PriorityIcon`) and type icon (`TicketTypeIcon`)**
- **Medium is the default** (tidy-up round, §7.1 S13): board cards, backlog rows and phone list rows show no priority for Medium; the desktop table and the field panel still do.
- 16 px glyphs from §4.5. Wherever only the glyph shows (list, board card) it carries the name "Highest priority" for screen readers (`role="img"` and `aria-label`) and as a tooltip (the SVG `<title>`); beside a written name (the ticket fields) it is decorative. Priority: highest and high in `--del-ink` (9.12 / 9.28 on surface), medium, low and lowest in `--ink-muted`. Type: bug in `--del-ink`, the rest `--ink-muted`.
- **Priority word** (polish round, review m14): wherever the glyph stood alone (ticket table, board card, phone row) the word follows it in `--t-small` `--ink-muted`: the glyph, then "Medium". The pair is one image to a screen reader (`role="img"`, "Medium priority"), the glyph and the visible word are hidden from it, so the priority is heard once. The board card keeps the word too: its meta row wraps in a narrow column. Where a written name already sits beside the glyph (the ticket fields), the glyph stays decorative with no second word.
- Always with an accessible name ("Highest priority", "Bug") and a `title`. On cards and rows the icon stands alone; in the field panel it sits before the word.

**Board card (`TicketCard`)**
- `--surface`, 1 px `--line`, `--r-2`, 12 px padding, 8 px between cards. The whole card is one link to the ticket.
- Title: `--t-ui` 400 `--ink`, up to three lines, then an ellipsis.
- Labels row (when the ticket has labels or mentions you): tags in `--sunken` / `--ink-muted`, `--r-1`, `--t-small`; first three, then "+2". The **"Mentions you"** chip (`--accent-tint` / `--accent-ink`, 600) shows only while an unread mention of you is on the ticket. It is the board's only accent.
- Meta row: type icon, key, priority icon, points chip (Mono `--t-small`, `--sunken`, 20 px tall, `--r-1`; hidden when the ticket has no points), and on the right the assignee's 22 px initials avatar (unassigned: an empty slot of the same width, heard as "Unassigned", §7.1 S12; a dashed "?" before the tidy-up round).
- **States:** hover: border `--line-strong`. Focus: the focus ring. Dragging: the card gets the floating shadow and follows the pointer; where it came from shows a dashed `--line-strong` outline of the same height. Drop target: a 2 px `--action` line between the cards where it will land (it marks real state). Saving: the card stays where it was dropped, no spinner. Error: it goes back and a toast says "Not moved. Check your connection and try again."
- **Keyboard move:** Space picks the focused card up, arrow keys move it between positions and columns, Space drops, Escape cancels. A live region says each step ("ENG-42, In review, position 2 of 3").

**Board column (`BoardColumn`)**
- `--chrome`, 1 px `--line`, `--r-3`, 8 px padding, at least 220 px wide (`--board-col-w`; 240 before the tidy-up round, §7.1 D9); columns sit 12 px apart, and more than fit scroll sideways in their own box.
- Header: the status name (`--t-ui` 600), the ticket count in `--ink-muted`, and on the right the points of the cards shown (Mono `--t-small`, `--ink-muted`, "10 pts"; hidden when no card has points).
- **States:** empty: "No tickets" in `--ink-muted` inside a 64 px dashed `--line` box, which is also the drop target. Loading: three static card outlines after 300 ms. Error: shown once for the board, not per column (§6).
- **Phone:** one column at a time (the selected column's own header hides, its tab says it, §7.1 P9; the Filters button is the first item of the tab row). Above it, a row of 44 px column tabs ("In progress 3") that scrolls sideways with no visible scrollbar (§7.1 S11); the selected tab is `--sel-bg` with `--action` text. Cards move between columns through the status lozenge on the ticket, not by drag.

**Quick create row (`QuickCreate`, UX round)**
- The last row of every backlog box (each sprint, then the Backlog) and of every board column, for people who can create tickets (editors and admins); viewers do not see it. A ghost row 32 px tall (44 px on touch) with a plus icon and **Create ticket** in `--ink-muted`; hover `--hover`.
- Activating it turns the row into a title field (placeholder "What needs doing?", a visually hidden label "Title of the new ticket in <box or column>") with a small type select beside it (Task, Story, Bug; Task first). **Enter** creates the ticket in that sprint (or the backlog, or that column's status plus the running sprint) with that title and type, shows it in the list at once, clears the field and keeps it open, still focused, for the next one. **Escape** closes the row (the typed title is dropped) and puts focus back on the row; leaving the field while it is empty also closes it; leaving it with text keeps it open.
- Error: the server's reason (or "Ticket not created. Check your connection and try again.") in `--del-ink` under the field, `role="alert"`; the typed title stays. A screen reader hears "<KEY> created in <box>." in the screen's live region.
- On the Board the row ends each column, except the Done column while no sprint runs (that board lists open tickets only, so the new ticket would not show). A board with no tickets at all shows the empty state with **Create ticket** (the full dialog) instead of columns. A ticket made from a filtered board can fall outside the filter; it shows until the next load.
- The full **Create ticket** dialog stays for everything else (description, assignee, points, epic).

**Sprint header (`SprintHeader`)**
- **Header order on every ticket view (List, Board, Backlog, Epics):** breadcrumbs, then the heading (with its actions on the right), then the view tabs. List, Backlog and Epics use `TicketsHead` (heading in `--t-title`); the Board gets the same order through the sprint header below.
- On the Board: breadcrumbs, then the sprint name as the `h1` (`--t-title`), then one `--t-ui` line in `--ink-muted`: clock icon and dates ("Dec 14 to Dec 25, 2026", with the dates in `--ink`), the goal, and "11 tickets · 9 of 30 points done". On the right: **Complete sprint** (secondary) and **Create ticket** (the screen's primary). Under 800 px Complete sprint and Sprint report move into a **More** menu beside Create ticket and the line keeps the dates and counts only (§7.1 P9). Under it the Board / Backlog / List / Epics tabs (§4.7).
- No active sprint: the `h1` is "All open tickets" and the line says "No sprint is running. Start one from the Backlog." with Backlog as a link.
- Past its end date: the dates read "Ended Dec 25, 2026" in `--del-ink`; the word "Ended" carries the meaning, not the colour.
- **Complete sprint dialog:** "Complete Sprint 14?", the counts ("8 done, 3 not done"), a choice group "Move the 3 unfinished tickets to" Backlog / Sprint 15, then Cancel and **Complete Sprint 14** (primary). Error: "Sprint not completed. Nothing changed. Check your connection and try again."

**Field side panel (`TicketFields`)**
- **Tidy-up round (§7.1 S9, P3, P4):** Assignee, Priority, Sprint and Epic always show; Points, Labels, Due and custom fields only when set; Reporter, Type and the empty ones go under a "More fields (5)" disclosure. On phone the panel has no box, rows are 44 px, the status lozenge moves to the action row. The lines below hold for everything else.
- A 300 px column right of the ticket text: 1 px `--line` box, `--r-3`, 16 px padding. At the top the interactive status lozenge, then a `--line` hairline, then a two-column grid: labels (96 px, `--t-ui`, `--ink-muted`) and values (`--t-ui`, `--ink`).
- Fields in this order: Assignee (avatar and name), Reporter (read-only), Priority (icon and word), Type (icon and word), Sprint (link), Epic (key chip and title), Points (Mono chip), Labels (tags), Due (date). Custom fields follow under a hairline, in the space's order.
- **Editing in place:** a value row has `--hover` on hover and a focus ring; Enter or a click opens its editor in the same place (a menu for selects, the mention picker's people list for users, a date field, a number field with one decimal, a tag field with suggestions). Enter or leaving the field saves, Escape cancels.
- **States:** empty values say what is missing in `--ink-muted` ("Unassigned", "No sprint", "No epic", "No points", "No labels", "No due date"). Saving: "Saving…" in `--ink-muted` beside the value. Error: the value goes back, and one line under it in `--del-ink` says "Not saved. Check your connection and try again." Validation, under the field: "Points are a number with at most one decimal." / "Labels have no spaces and are up to 40 characters." Overdue due date: "Dec 23, 2026, overdue" in `--del-ink` (the word carries it).
- **Under 1024 px** the panel moves above the text, full width; on phone the status lozenge comes first, then the fields, then the text and the activity list.

**Burndown chart (`Burndown`)**, in the sprint report
- The title states the question: "Points left in Sprint 14, Dec 14 to Dec 25". A sprint whose tickets have no points says "Tickets left in Sprint 14" and adds the line "These tickets have no points, so this counts tickets."
- An SVG drawn at its container width: remaining work as a 2 px `--action` stepped line (one step per day); the ideal line from the start total to zero as a 1 px dashed `--ink-muted` line; today as a 1 px `--line-strong` vertical line labelled "Today"; axes in `--line`; axis labels `--t-small` `--ink-muted`, days as "Dec 14". No fill, no gradient, no legend: the two lines are labelled at their right ends ("Left", "Ideal").
- `role="img"` with a summary as its name ("9 of 30 points done, 21 left, 3 days to go"), and a ghost **Show as table** that swaps in a data table (§5.17) of day, points left and ideal.
- **States:** loading: "Loading the burndown…". Not started: "Sprint 15 hasn't started. The burndown begins on its first day." Error: "Couldn't load the burndown. Reload the page, or check that the server is running." + Try again.
- Measured: `--action` line on surface 6.37 / 9.08, dashed `--ink-muted` 6.53 / 7.39, today line `--line-strong` 3.47 / 3.58 (all pass 3:1).

**Create ticket dialog (`CreateTicketDialog`)**
- Opens from **Create ticket** and from `c` on ticket screens (not while typing). A dialog with the quick switcher's look (§5.12: `--surface`, `--r-3`, the floating shadow, 560 px wide); a full-height sheet on phone.
- Fields: Type (a choice group: Task, Story, Bug, Epic; Sub-task only when opened from a ticket, with its parent named), **Title** (required, focused first), Description (the editor's compact mode), Status (the space's statuses only, the first To do one selected), Assignee (none, with a ghost "Assign to me"), Priority (Medium), Sprint (the active sprint when opened from the Board, otherwise none), Epic, Points, Labels, Due. Custom fields sit under a "More fields" disclosure.
- Buttons: Cancel (secondary) and **Create ticket** (primary), with a "Create another" checkbox that keeps the dialog open and clears the title.
- **States:** empty title: "Give the ticket a title." under the field. Creating: "Creating…" on the button. Done: the dialog closes and a toast says "Created ENG-54."; the new ticket opens. A sub-task is the exception: the parent stays open, the row appears under Sub-tasks, its link takes the focus, and the toast carries **Open ENG-54**. Error: "Ticket not created. Your text is kept. Check your connection and try again." Escape or Cancel with anything typed asks "Discard this ticket?" first.

**Backlog row (`BacklogRow`)**
- The Backlog lists work items only: epics are not rows (they stay under Epics and show as chips and links on their children). It lists each planned or active sprint as a box (1 px `--line`, `--r-3`) with a header row (sprint name 600, dates or "No dates yet", ticket count, points, and **Start sprint** or **Complete sprint**), then the Backlog box for open tickets without a sprint.
- **Early start (fix round 5):** **Start sprint** on a sprint whose start date is after today asks first, in the inline confirm (§5.18) under the box header: "<name> is set to start on Dec 28. Start it today?" with Cancel (focused) and **Start today** (primary, and the strip is `--chrome`, not red: nothing is destroyed). Cancel or Escape returns focus to Start sprint. Start today sets the start date to today, keeps the end date and starts the sprint; with no end date yet it opens the start dialog with today filled in. On or after the start date there is no question. The MCP `start_sprint` does not ask.
- A row is 36 px: a drag grip (shown on hover and focus, always on touch), type icon, key, title (one line, ellipsis), up to two label tags and "+N", the epic key chip, the status lozenge, the points chip and the assignee avatar.
- **States:** hover: `--hover`. Focus: the focus ring on the row link. Dragging and drop target: as on the board (floating shadow, 2 px `--action` insertion line), between rows and between boxes. Keyboard move: Space, arrow keys up and down (and into the next box), Space, Escape, with the live region. Empty sprint box: "No tickets in this sprint. Drag tickets here from the backlog." Empty backlog: "The backlog is empty. Open tickets without a sprint show up here." (the Create ticket row sits under it, as in every box). Start sprint blocked: disabled, with a NOTE "Sprint 14 is running. Complete it before starting another."
- **Phone:** each row wraps to two lines: key and title, then lozenge, points and avatar. Moving uses a "Move to" menu on the row instead of drag.

**Links and the Blocked marker (`TicketLinks`, `TicketLinkPicker`, `BlockedMark`; growth round)**
- **Links section** on the ticket screen, in the body under Sub-tasks (and the epic's children): a heading "Links" (same look as Sub-tasks) with **Link ticket** (ghost mini, editors and admins only) on the right. The rows are grouped under small `--ink-muted` 600 `--t-small` headings that say what the links say: "blocks", "is blocked by", "relates to", "duplicates", "is duplicated by" (a group shows only when it has rows; "relates to" is one group whichever side made the link). A row is the Sub-tasks row: type icon, key chip (a link; the check glyph when the other ticket is done), title (a link), status lozenge, and for editors a ghost mini **Remove** whose accessible name is "Remove link to ENG-9". Viewers see no buttons. With no links (and Sub-tasks with no sub-tasks) the section is the compact empty row of §7.1 S8: heading, muted "None yet.", and a ghost mini plus button named "Link ticket" ("Add sub-task").
- **States:** empty: "No links yet." in `--ink-muted`. Remove failing: the row stays and one line in `--del-ink` under the heading says "Link not removed. Check your connection and try again." (or the server's reason), `role="alert"`. There is no loading state: links come with the ticket.
- **Link ticket** opens a small picker in place, under the heading (no dialog), with focus in **Find a ticket**: a 1 px `--line` box, `--r-2`, `--surface`, 12 px padding. A **This ticket** select (blocks, is blocked by, relates to, duplicates, is duplicated by) and a **Find a ticket** field (hint "A key such as ENG-7, or words from its title.") that searches like the `[[` picker (a typed key finds that ticket, words find titles), after a 150 ms pause. Results are rows of type icon, key and title; **a click links at once**, and Enter in the field picks the first result. The ticket itself and pages are not offered. States: searching ("Finding tickets…"), no match ("No ticket matches "zzz". Check the key, or try words from the title."), linking ("Linking…"), a refusal in `--del-ink` under the list with the server's words ("ENG-7 already blocks ENG-9. Nothing to do."), and the network failure "Link not added. Check your connection and try again." **Cancel** and Escape close it and put focus back on Link ticket; so does a successful link.
- **Activity** says "added a link: this ticket blocks ENG-2" and "removed a link: this ticket blocks ENG-2", with the key mark for agents.
- **Blocked marker (`BlockedMark`):** a 12 px circle-with-slash glyph and the word "Blocked", `--del-ink`, `--t-small` 600, no background. The glyph and the word are one image to a screen reader named "Blocked by ENG-3, ENG-9" (also the tooltip). It shows on a board card under the title (above the meta row), in the list table after the title, and in the phone list row beside the key, only when an open ticket blocks that ticket (the row's `blocked_by` is not empty; a done ticket never shows it). The Backlog rows do not show it. Contrast: `--del-ink` is 9.12 / 9.28 on `--surface` (the priority icon's colour), and the word carries the meaning, not the colour.

**Bulk edit in the ticket list (`TicketBulkList`, `TicketBulkBar`; growth round)**
- **Checkboxes** (editors and admins only; viewers see none): a 16 px box with `--action` accent on every row, in a new first column of the table, and at the start of the first line of a phone row (above the row's link, so a tap on it selects and a tap elsewhere opens the ticket). The table header has one that selects (and clears) the rows shown, "indeterminate" when only some are. The phone list has no header box. Accessible names: "Select ENG-7" and "Select all tickets shown". Target 32 px, 44 px on touch.
- **The bar** appears after the list (after the table, or after the phone cards) from the first selection and stays at the bottom of the screen while anything is selected (`position: sticky; bottom: 0`, `--surface`, a 1 px `--line` top rule, wrapping, so it never moves the rows; on a phone it spans the width and its buttons wrap with 44 px targets; its menus open upward). A visually hidden polite live region says "2 selected. The actions are at the bottom of the list." when the count goes from none to some, and "2 selected" on later changes: "2 selected" (600), then **Status**, **Assignee**, **Sprint**, **Priority** (secondary menu buttons; Status, Sprint and Priority open a menu of choices, Assignee lists Assign to me, Unassign and up to eight people of the space), **Move to trash** (destructive) and **Clear** (ghost). Tab reaches each; Escape closes an open menu, and Escape again clears the selection. The bar and its menus load with the first selection; the statuses and sprints are read then.
- **Result.** A change applies to every selected ticket or none. Success clears the selection, reloads the list and shows a toast with an **Undo** button ("Moved 4 tickets to In review", "Assigned 3 tickets to bob", "Took 2 tickets out of their sprint", "Set the priority of 3 tickets to High"); Undo sends each ticket's earlier value back. A refusal stays in the bar in `--del-ink`, `role="alert"`, with the server's words naming the ticket ("ENG-9: ... Nothing was changed."), and the selection stays. **Move to trash** first shows the strip "Move 3 tickets to the trash? A space admin can restore them from the trash." ("Move 1 ticket to the trash? A space admin can restore it from the trash.") like the single-ticket dialog, because an editor cannot restore with Cancel (focused) and Move to trash; its toast has no Undo (the trash restores).
- Rows that leave the list (a filter changes, the list reloads) leave the selection.

**Saved filters (`SavedFilters`; growth round)**
- In the ticket list's filter row, after the Sort select (and the Columns menu): one secondary menu button, **Saved filters**, with **Save current filters…** first and the saved filters under it (§7.1 D4; on a phone it sits at the end of the filter sheet). Personal: nobody else sees a person's filters.
- **Save current filters…** shows, under it in the menu, a **Filter name** field (hint "Saves the filters and the sort as they are now, for you only.") and a **Save** button, disabled until a name is typed; Enter saves. It stores the list's current query. Success closes the menu and shows the toast "Saved filter Open bugs". A refusal (name taken, 50 reached) shows under the field in `--del-ink` and keeps the name; a network failure says "Filter not saved. Check your connection and try again."
- **Focus (fix round 4).** After a save (Enter or the Save button) the menu closes and focus goes back to the **Saved filters** button. After **Save name** and **Delete** the menu stays open and focus goes to that button; **Rename** focuses its field, and Cancel goes back to the row's button.
- The **Saved filters** menu reads the list when it opens: loading ("Loading your filters..."), empty ("No saved filters yet."), error ("Could not load your saved filters." with Try again), or one row per filter: the name as a ghost button (accessible name "Open Bugs for me"; **it sets the list's address query**, so the table reloads and the filter row shows it) with ghost mini **Rename** and **Delete** ("Rename Bugs for me", "Delete Bugs for me"). Rename swaps the row for a field and **Save name** and **Cancel**; Delete swaps it for the strip "Delete the filter Bugs for me?" with Cancel (focused) and Delete. A failed change shows one line under the list in `--del-ink`, `role="alert"`.

**Built in M4 ticket 04, and where it differs from the text above**
- Built in M4 tickets 07 to 09 (UI): the Sprint and Epic rows (a menu of planned and active sprints, a search box over the epics), the Epic and Sprint fields of the create dialog, custom fields under "More fields" in the dialog and under a hairline in the panel, and the custom field filters and Columns menu on the list. The Epics screen draws the progress bar with the existing `ProgressBar` (4 px, `--action` on `--line`) and the words, not the 6 px bar named below.
- The Sprint row's name links to that sprint's report.
- The create dialog has no "Create another" box (the Create ticket row on the Backlog and the Board covers making several in a row, §5.25 Quick create row). UX round: Title takes focus when it opens, the description is the rich editor (loaded with `import()`, Markdown in and out; a plain Markdown box only if the editor chunk fails to load), and closing by Escape, a click outside, Close or Cancel with a title or a description typed shows a strip "Discard this ticket?" with **Keep editing** (focused) and **Discard**, in place of the Cancel and Create buttons. The body of every dialog scrolls when it is taller than the window (the dialog is at most the window height minus 15vh and 16 px); in the create dialog the Cancel and Create buttons stay at the bottom of the scrolling body under a 1 px `--line` rule, so Create is in view at 900 px tall and on a phone. A failed create still keeps every field.
- Polish round: the Cancel and Create buttons are the dialog's **footer** (`ui/Dialog` `footer`, outside the scrolling body, under a 1 px `--line` rule, opaque), so nothing scrolls under them at 1440 x 900 or on a phone. Every dialog with a footer gets the same rule. The Create button is outside the `<form>` in the DOM and belongs to it through the `form` attribute (`ui/Button` `form` prop), so Enter and click still submit.
- Sort headers are on Key, Priority, Points and Updated; the Sort by select in the filter row also offers Rank and Due date.
- Done is the Show filter's "Done"; the filter row has a filter for each select custom field, and a Columns menu adds any custom field as a column (the values come with the rows, so a column is filled at once; an unset value is a dash).

**Built in M4 tickets 05 and 07, and where it differs from the text above**
- **Keyboard move** is a menu on each card and row, not Space and arrow keys: **Move** on a card (Move to <status>, Move up, Move down) and **Move to** on a backlog row (each other sprint, the Backlog). It shows on hover and focus, always on touch. A live region still announces a move ("ENG-42 moved to In progress, position 2 of 3."). A failed move shows an inline alert with a Dismiss button (the server's reason for a refusal), not a toast.
- **Avatar** is the 24 px one from the primitives, not 22 px. A card has no "Mentions you" chip (list rows carry no mention data) and a backlog row has no epic chip (rows now carry `epic_key`, but the chip is not drawn yet). The board and the list filter row have an **Epic** select (Any epic, No epic, then "ENG-5 Title" for each epic), an ordinary select like Type.
- **Phone:** the column tabs are as drawn; drag still works by a long press, and the Move menu is the sure way.
- **Backlog:** the API keeps no order inside a sprint or the backlog, so a drop is onto a box (outlined in `--action`), with no insertion line. Starting a sprint always opens a dialog with the dates (prefilled), so the dates are checked and the server's reason can be shown in one place. UX round: **Create sprint** and **Start sprint** on an undated sprint open with Starts on = today and Ends on = today + 14 days, both read in the user's local time zone (not UTC) and both editable; **Edit** leaves empty dates empty. The sprint name in a box header links to the sprint report; the Board's sprint header has a Sprint report link.
- **Burndown** has no hover tooltip: **Show as table** is how exact numbers are read. When "Left" and "Ideal" would land on top of each other they are pushed 14 px apart.
- **Board size:** up to 1,000 tickets load; past that a note asks for a filter.

**Ticket list, epics and activity** reuse existing parts: the List screen is a data table (§5.17) with sortable headers (`aria-sort`, a chevron on the sorted column); the Epics screen shows each epic with a progress bar (`--action` on a `--sunken` track, 6 px, `--r-1`) and the words "4 of 9 done, 12 of 30 points"; the ticket activity list uses the streams motif (§3) with an avatar for people's actions and a 22 px event glyph on the line for field changes.

**Reports tab (`ReportsView`, `ReportCard`, `VelocityChart`, `FlowChart`; growth round, owner decision 2026-12-25)**
- A fifth tab, **Reports**, after Epics in the ticket tabs (`/s/{key}/tickets/reports`). The screen is the usual ticket head (breadcrumbs Space, Tickets, Reports; the heading "Reports") and the tabs, then two report cards one under the other. Viewers see it; it has no actions. SPEC §17.9 has the data.
- **A report card** (1 px `--line`, `--r-3`, `--surface`, `--s-4` padding like the burndown card): an h2 that states the question, one sentence of summary in `--ink-muted` that answers it, the chart, a legend, and **Show the numbers**, a native disclosure (`<details>`, ghost-button look, 44 px on touch) that opens the same numbers as a data table (§5.17). The chart is an `<svg role="img">` named by the summary sentence.
- **Velocity.** Question: "How much did we finish in each sprint?" Summary: "Last 5 sprints: 23 points done on average, between 18 and 31." (one sprint: "Sprint 4: 23 points done of 30 committed."; a space without points says tickets and adds the line "These sprints have no points, so this counts tickets."). A grouped bar chart, two bars per sprint, oldest on the left: **Committed** (the To do colour) and **Completed** (the Done colour), bars 4 px rounded at the data end and anchored to the baseline, a 2 px surface gap between the pair, the sprint name under each pair (cut with an ellipsis and kept whole in the table), a y axis in `--line` with `--t-small` `--ink-muted` ticks. Each bar has a native tooltip (`<title>`: "Sprint 4, completed: 23 points"). A legend row above the table button names the two fills.
- **Cumulative flow.** Question: "How is work moving from to do to done?" Summary: "Now: 18 to do, 7 in progress, 12 done. Done grew by 6 in the last 30 days." (also "fell by", "did not change"). A stacked area chart: done at the bottom, in progress above it, to do on top, one value per day, drawn as straight segments, each band separated by a 2 px `--surface` stroke, axes as in the burndown, day labels "Dec 14" every few days. A **choice group** above the chart (label "Time range": 14 days, 30 days, 90 days; 30 is the default) refetches. The legend names the three bands in stack order.
- **Colour (fix round 4):** three named series colours, `--chart-todo`, `--chart-progress` and `--chart-done`, all blue-family. Every mark has at least 3:1 against `--surface` (WCAG 1.4.11) and each stacked band at least 3:1 against the band next to it, in both themes. Three bands cannot all be 3:1 apart on a light-to-dark ladder, so In progress is the odd one: the darkest band in light, the deepest blue in dark, with To do and Done lighter on either side of it. The same series keeps the same shade family in both themes: To do is the slate grey (so is Committed), In progress the deep blue, Done the clear blue (so is Completed), and in both themes To do is lighter than Done. Light `#8393AB`, `#091D3B`, `#2A6BCC`; dark `#D3DCE9`, `#2C68C0`, `#9CCBF8`. Velocity uses To do for Committed and Done for Completed; flow uses To do, In progress, Done. To do and Done are told apart by hue and saturation as well as lightness, and the legend, the table and the summary still carry the names. A vitest (`web/src/styles/chartContrast.test.js`) reads `tokens.css` and fails when a pair drops under 3:1.
- **States** (each card has its own; copy in §8 voice): loading "Loading velocity…" and "Loading the flow…" (the `Loading` rows); error "Couldn't load velocity." / "Couldn't load the flow." with "Reload the page, or check that the server is running." and **Try again**; empty velocity (no closed sprint) "No finished sprints yet." with "Velocity shows up after you complete a sprint." and a link **Open the Backlog**; when every closed sprint completed the same amount the summary gives one number ("Last 3 sprints: 0 points done in each.") instead of "between 0 and 0"; empty flow "No tickets yet." with "The chart fills in as tickets are created and move through the statuses." Changing the time range keeps the old chart in place until the new numbers arrive. Under 640 px the chart scrolls sideways inside its card (like the burndown), so labels never collide.

## 6. States (R-27)

Every list and every data view has three states written out. Each one names the cause and the next action.

| Screen | Empty | Loading | Error |
|---|---|---|---|
| Space tree | "This space has no pages yet." + **Create the first page** | Skeleton rows in the tree column after 300 ms, so fast loads never flash | "Couldn't load pages. Reload the page, or check that the server is running." |
| Search | "No results for *deploy*. Try fewer words, or search all spaces." (A typo with no match adds the line "Search for *deployment* instead?" under it, 5.22; a question with no exact match shows partial results with the notice line from 5.22 instead.) | "Searching…" in the results area | "Search failed. Your query is kept, try again." |
| Quick switcher | Recent empty: "No recent pages yet. Open a space to create a page." No match: "No page titled *deploy*. Press Enter to search page text." | "Finding pages…" after 300 ms | "Couldn't load pages. Your query is kept, try again." + Try again |
| Recent changes | "No changes yet. Edits by you and your team will show up here." | n/a | as above |
| Inbox | "You're all caught up. Nothing new since you last looked. Watch a page to hear when it changes." (the line under the heading already says what the inbox holds, so the empty state does not repeat it) | "Loading your notifications…" | "Couldn't load your notifications. Reload the page, or check that the server is running." + Load notifications again. Mark all read: "Not marked read. Check your connection and try again." |
| Home unread block | Block hidden when nothing is unread | "Loading notifications…" inside the block | "Couldn't load your notifications. Your spaces and recent changes still work." + Try again |
| Comments | "No comments yet. Ask a question or leave a note for the next reader." + the comment box | "Loading comments…"; "Posting…" on the button; "Saving…" when editing | "Couldn't load comments. Reload the page, or check that the server is running." + Load comments again. Posting: "Comment not posted. Your text is kept, try again." Editing: "Comment not saved. Your text is kept, try again." Empty box: "Write a comment first." |
| Attachments | Section hidden when the page has no files (space admins: "No files on this page." with Show trashed files) | Upload row: "Uploading, 1.1 of 2.4 MB" with a progress bar | Too large: "Not attached: <name> is 180 MB. Files can be up to 25 MB on this wiki. Share a link to the file instead, or ask a site admin to raise the limit." Failed: "Couldn't upload <name>. The connection dropped partway. Check your connection and try again." + Try again |
| Trashed files (space admins) | "No files from this page are in the trash." | "Loading trashed files…" | "Couldn't load the trashed files. Check your connection and try again. The files on this page still work." + Load trashed files again. Restore: "Not restored. Check your connection and try again." |
| File in a comment | n/a | "Uploading <name>, 1.1 of 2.4 MB" under the comment box + Cancel upload | Too large: "Not attached: <name> is 180 MB. Files can be up to 25 MB on this wiki. Your comment is kept; share a link to the file instead." Failed: "Couldn't upload <name>. Your comment is kept. Check your connection and try again." + Try again |
| Upload in the editor | n/a | "Uploading <name>, 0.6 of 1.0 MB" in place | "Couldn't upload <name>. Check your connection and try again. Nothing else in the page is lost." + Try again, Remove; too large as above |
| Mention picker | "No one called "<text>". Check the spelling, or keep typing." | "Finding people…" after 300 ms | "Couldn't load people. Keep typing to try again, or finish the name yourself." |
| Watched pages | "You're not watching any pages. Press Watch on a page, or edit or comment on it, to get notified when it changes." | "Loading watched pages…" | "Couldn't load your watched pages. Reload the page, or check that the server is running." + Load watched pages again |
| Email notifications switch | No mail server: disabled + NOTE naming TRIB_SMTP_URL. No email address: disabled + NOTE pointing to Profile | n/a (applies at once, then "Saved.") | "Not saved, so the switch is back where it was. Check your connection and try again." |
| Backlinks | Section hidden when empty | n/a | n/a |
| Mentioned in | Section hidden when empty | "Linking…" on the button | "Couldn't link mention. Check your connection and try again." / conflict toast asking to reload |
| Space you can't see | 404: "This page doesn't exist, or you don't have access to it." | n/a | n/a |
| Editor save | n/a | "Saving…" | "Not saved. Your changes are still here. Check your connection and save again." |
| Login | n/a (the empty form) | "Logging in…" on the button | "Wrong username or password. Check both and try again." / locked until <time> / deactivated / "Couldn't reach the server." |
| Choose a new password | n/a | "Saving…" | Field errors for length and match; "Password not changed. Your temporary password still works, so try again." |
| Home | Site admin: "No spaces yet" + **Create the first space**. Member: "You don't have any spaces yet. Ask a site admin for access." | Static placeholder rows after 300 ms | "Couldn't load your spaces. Check your connection, or check that the server is running, then try again." + Try again |
| Profile | Email empty with placeholder | "Loading your profile…" | "Couldn't load your profile. Reload the page, or check that the server is running." + Load profile again |
| Change password | n/a | "Changing password…" | Wrong current password, mismatch and too short under their fields; "Password not changed. Check your connection and try again." |
| Members | "Nobody has a role in this space yet, so only site admins can open it. Add a user or group above to let them in." | "Loading members…" | "Couldn't load members. Reload the page, or check that the server is running." + Try again |
| Trash | "The trash is empty. Pages deleted in this space show up here until an admin restores or purges them." | "Loading the trash…" | as above |
| Users | "No users match *x*. Check the spelling, or clear the search and the status filter." + Clear search and filter | "Loading users…" | as above |
| Groups | "No groups yet. A group gives a space role to several people at once." + Create the first group | "Loading groups…" | as above |
| Spaces (site admin) | "No spaces yet. Create the first space so your team has somewhere to write." + Create the first space | "Loading spaces…" | as above |
| Deleted spaces (site admin) | "No deleted spaces. Spaces deleted by a space admin show up here until a site admin restores them." | "Loading deleted spaces…" | "Couldn't load deleted spaces. Reload the page, or check that the server is running." + Try again |
| Audit log | "No events yet. Logins and every change to users, groups, spaces, roles and the page tree show up here." Filtered: "No events match these filters." + Clear filters | "Loading events…" | as above |
| History | "This page has one version so far, v1." | "Loading versions…" | as above |
| API keys | "No API keys yet. A key lets an agent like Claude Code or Codex search, read and edit this wiki for you, with exactly your permissions. Everything it changes carries a key mark beside your name, and the mark names the key, like Claude Code." + Connect an agent | "Loading your API keys…" | "Couldn't load your API keys. Reload the page, or check that the server is running." + Load keys again |
| Create key | n/a | "Creating key…" | "Key not created. Your choices are kept. Check your connection and try again." |
| Connection check | "Waiting for the first call from <key name>. Leave this page open; it checks every 5 seconds." | Same waiting line (the check is the loading state) | After 2 minutes with no call: the four causes with fixes, still checking. Poll failed: "Couldn't check the key just now, because this page lost touch with the wiki. It tries again every 5 seconds." |
| Board (M4) | Column: "No tickets" in a dashed drop box. Whole board with no tickets: "No tickets in Sprint 14 yet. Plan some from the Backlog, or create one." + Create ticket. Filtered to nothing: "No tickets match these filters." + Clear filters | Static card outlines in each column after 300 ms | "Couldn't load the board. Reload the page, or check that the server is running." + Try again. Move failed: "Not moved. Check your connection and try again." |
| Backlog (M4) | Empty sprint: "No tickets in this sprint. Drag tickets here from the backlog." Empty backlog: "The backlog is empty. Open tickets without a sprint show up here." + Create ticket. On a touch screen the empty sprint says "No tickets in this sprint. Move tickets here with a ticket's menu in the backlog." | Static rows after 300 ms | "Couldn't load the backlog. Reload the page, or check that the server is running." + Try again. Started: toast "Started Sprint 15." Completed: toast "Completed Sprint 14.", plus "3 open tickets moved to Backlog." (or the sprint's name) when any moved. Start or complete failed: "Sprint not started." / "Sprint not completed. Nothing changed." + "Check your connection and try again." |
| Ticket list (M4) | "No tickets yet. Create the first one, or import from Jira or Taiga with trib import." + Create ticket. Filtered: "No tickets match these filters." + Clear filters | "Loading tickets…" | "Couldn't load tickets. Reload the page, or check that the server is running." + Try again |
| My tickets (M4) | "Nothing is assigned to you. Tickets assigned to you in any space show up here." | "Loading your tickets…" | "Couldn't load your tickets. Your spaces and recent changes still work." + Try again |
| Ticket fields (M4) | "Unassigned", "No sprint", "No epic", "No points", "No labels", "No due date" | "Saving…" beside the value | "Not saved. Check your connection and try again." under the value, which goes back |
| Burndown (M4) | "Sprint 15 hasn't started. The burndown begins on its first day." | "Loading the burndown…" | "Couldn't load the burndown. Reload the page, or check that the server is running." + Try again. When the report screen itself cannot load: "Couldn't load the sprint report." |
| Reports (growth round) | "No finished sprints yet." / "No tickets yet." (see §5.25 Reports tab) | "Loading velocity…" / "Loading the flow…" | "Couldn't load velocity." / "Couldn't load the flow." + Try again. When the screen itself cannot load: "Couldn't load reports." |
| Create ticket (M4) | n/a (empty form; title required: "Give the ticket a title.") | "Creating…" | "Ticket not created. Your text is kept. Check your connection and try again." |
| Tickets off in a space | Space admins: "Tickets are off in this space. Turn them on in Space settings, Tickets." Others: the Tickets section is not shown | n/a | n/a |

Tributary is a single-page app, so every data view needs its own loading state. Show it only after 300 ms, so fast loads never flash.

## 7. Layout and responsive (R-03)

| Width | Layout |
|---|---|
| < 640 px | One column. The tree opens as a full-height drawer from the space bar (§7.1 P1). The header collapses search into an icon and the right side into a Menu button. Tap targets are 44 px. |
| 640 to 1023 px | The tree is a drawer. The content column is fluid with 24 px side padding. The header keeps the full search field and shows the Menu button up to 799 px (§5.2). |
| 1024 to 1279 px | The tree sidebar is always visible. The content column is up to 46 rem. |
| ≥ 1280 px | Sidebar, content and a 240 px right rail (backlinks, attachments, watchers). |

- Tables and code blocks scroll horizontally **inside their own box**. The page itself never scrolls sideways.
- **No page is wider than the screen at 360 px** (the narrowest width supported). The 664 px page width the review measured on every screen came from the header row; a board card's Move button sits in the card's meta row, after the assignee, so it cannot cover the title at any width.
- Mermaid diagrams scale down to the column width and can be opened full size.
- **Dialog focus:** a dialog opens with focus on its first field, or on its first action when it has no field (Cancel in a confirm dialog, never the destructive button), and never on Close. Escape closes it and focus returns to what opened it.

**Phones and tablets show content first (UX round: mobile).** Under 800 px, the width where the header folds into Menu (§5.2), controls that crowd the first screen fold too:
- **Filters.** The ticket list's and the board's filter rows become one secondary **Filters** button. When any filter narrows the list it carries a small `--action` count chip (the default "Open tickets" and the sort do not count); screen readers get "Filters, 2 on" and the chip is `aria-hidden`. The button opens a sheet (the standard dialog, with the controls scrolling between its title and its buttons when they are taller than the screen) holding the same controls stacked at full width, a ghost **Clear all** (disabled while nothing is on; it resets and the sheet stays open) and a primary **Done**. Focus lands on the first control and returns to the Filters button on close. At 360 x 740 the first screen shows the breadcrumbs, the heading with Create ticket, the view tabs, the Filters button and at least three ticket rows. Desktop keeps the row.
- **Page actions.** The page view shows **Edit page** and one **More** menu (the standard menu): Watch, Attach file, History, Move to, New page, Move to trash (destructive, last), in that order; viewers get Watch and History in the menu and no Edit. Desktop keeps every button in the title row.
- **Ticket list rows** (polish round, review n10): under 800 px the ticket list is a list, not a table: one row per ticket, 72 px at least and about 88 px with a two-line title (tidy-up round, §7.1 P7: 60 px, `--row-phone-h`, no checkbox column outside Select mode, no Medium priority, an empty slot when unassigned). Left: type icon and key (Mono, `--ink-muted`) over the title (`--ink`, two lines at most). Right: the status lozenge, then the priority glyph with its word and the assignee's initials (a dashed "?" when nobody). Points, Updated and custom field columns are left out (they stay on the ticket). The title link is stretched over the whole row, so the whole row is the tap target; its focus ring is the row. No horizontal overflow at 360 px. The sort is in the Filters sheet. From 800 px up the table is unchanged. Row height token: `--row-phone-h`.
- **Search field.** The header search never shows a cut placeholder ("Search pag" at 820 px, review n10): the placeholder is the one word "Search", which fits the narrowest field the bar gives it (the label stays "Search pages" for screen readers). A container query that hid a too-narrow placeholder was tried and dropped: its CSS cost every screen's first load about 90 bytes, and Epics and the ticket list have none to spare.

### 7.1 Tidy-up round: one focal point, fewer visible controls (TRIB-90, 2026-12-25)

The owner opened the app on an Android phone and found it untidy, confusing and overwhelming, and found the desktop confusing too. The audit, with screenshots at 360, 390, 820, 1280 and 1440 px in both themes, is `.scratch/mobile-round/AUDIT.md`. This round is a tidy-up inside the existing direction: no colour, font or radius changes. It moves, folds and shortens. One size token changes (`--board-col-w`, D9) and `--row-phone-h` gets a new value (P7). Rules come in three groups: shared (every width), phone (under 800 px unless the line says otherwise) and desktop (1024 px and up; 800 to 1023 px follows desktop for the header and phone for the rest, as today). Each rule ends with its reason.

**Shared rules**
- **S1 One focal point, one primary.** Each screen has one thing it is for (the per-screen table below) and at most one primary button, its main verb. Any other filled button on the screen becomes secondary (Profile's **Change password**, for example). Why: two filled buttons make the eye choose, and the owner could not tell what a screen was for.
- **S2 Three controls beside a title, at most.** The toggle that changes your relation to the thing (**Watch**), one **More** menu (`ui/Menu`), and the primary. Everything else that acts on the page or ticket is a More item: History, Attach file, Move to, New page, Use as a template, Download Markdown, Print or save as PDF, Comment on selection, and Move to trash last. Why: five to eight buttons wrapped onto two rows on the phone and at 1440 px, and buried Edit page on its own line.
- **S3 Destructive actions are never in a visible row.** Move to trash is the last More item, `danger` (`--del-ink`). Two places keep a visible destructive button, because the action is the subject of what you are looking at: Space settings' Delete space section (behind the typed confirm) and the bulk bar (a mode you entered by ticking rows). Why: on the owner's ticket the loudest bordered button was the one nobody should hit by accident.
- **S4 Menus stay on screen.** A menu or popover opens under its trigger, aligned to the trigger's end when that fits and to its start when it does not, and never comes closer than 8 px to a screen edge (`max-width: calc(100vw - 16px)`). Why: the ticket More menu opened off the left edge at 390 px and cut "Download Markdown" in half.
- **S5 Person-and-time is one line in lists.** Rows use the compact actor line (§5.3, Compact): avatar, name, key mark and time on one line that never wraps; the key name gives way first, with an ellipsis. Why: one recent change took seven lines on the owner's phone, so five changes filled the screen.
- **S6 Monospace only where characters matter.** Mono stays for ticket keys, version numbers, code, API keys and usernames. It goes from a key's display name ("Claude Code (this PC)"), from a space key printed beside the space name, and from audit event codes under a readable label. Why: mono made human labels about 30% wider, so they wrapped, and read as code to non-developers.
- **S7 Say a thing once per screen.** Removed: the space key beside the space name on Home and in search results (Space home keeps it once, with the role); "in <space>" on Home rows when you can see only one space; the ticket field panel's Type row by default (the type icon sits beside the key; Type moves under More fields, S9); **Back to page** on History (the breadcrumb is the way back, as on Diff, §5.8); "Back to <space>" on Space settings (D7); the column heading that repeats the selected column tab on the phone board; the in-screen ticket tabs where the sidebar lists the same views (D3); the **Search** button on a search that already updates as you type (P14). Why: each duplicate is one more thing to read and one more choice.
- **S8 Compact empty sections.** A section inside a screen that has nothing yet (Sub-tasks, Links, an epic's tickets, a backlog sprint box, a space admin's empty attachments, saved filters) is one row: the section heading, a muted "None yet." after it, and, for people who can add, a ghost mini button with the plus icon at the row's end ("Add sub-task", "Link ticket"). No outline button, no paragraph of its own, no extra gap; the row is 32 px tall (44 px on touch). The whole-screen empty states of §6 keep their cause and next action. Why: the empty Sub-tasks and Links took about 260 px of the owner's ticket screen.
- **S9 Empty optional fields fold.** On the ticket field panel, Assignee, Priority, Sprint and Epic always show; Points, Labels, Due and custom fields show when they have a value. Reporter, Type and the empty fields sit under a ghost mini disclosure **More fields (5)** (`aria-expanded`, `aria-controls`) at the panel's end; opened, they appear in the usual order and edit as before, and the panel stays open after an edit. Why: "No points", "No labels", "No due date" and "Not set" filled half the panel.
- **S10 Keyboard hints only where there is a keyboard.** Visible text that names a shortcut (the comment hint's "Ctrl+Enter posts.", the `/` key hint in the header search, a menu item's "(Ctrl+Alt+M)") is hidden under `@media (hover: none) and (pointer: coarse)`. The shortcut still works and its accessible text is unchanged. Why: "Ctrl+Enter posts." means nothing on a phone.
- **S11 No visible scrollbars on tab rows.** Tab rows (settings, admin, ticket views, board column tabs) scroll inside their own box with `scrollbar-width: none` (and the WebKit equivalent); the cut-off last tab is the cue that more is there. Native scrollbars elsewhere follow the theme: `color-scheme` is `light` or `dark` with the active theme, set in `tokens.css`. Why: a grey bar sat under every tab row on the phone, and the dark board showed a white scrollbar.
- **S12 Unassigned is an empty slot.** Board cards, backlog rows and phone list rows leave the avatar's place empty (so rows still line up) instead of a dashed "?" chip; screen readers still hear "Unassigned". The desktop table and the field panel keep the word "Unassigned". Why: a dashed "?" on most rows read like an error (review 5, s11).
- **S13 Medium priority is not shown on cards and rows.** Medium is the default, so board cards, backlog rows, phone list rows and Home rows show the glyph and word only for Highest, High, Low and Lowest. The field panel and the desktop table's Priority column still show Medium. Why: "= Medium" on nearly every row hid the few that are urgent.
- **S14 One title size.** Every screen's `h1` (page, ticket, Tickets, Board sprint name, Space home, Space settings, Profile, Inbox, Search, Administration) is `--t-title` from 640 px and `--t-h2` under 640 px. Why: titles were 22 px on Space home, Settings, Audit log and the ticket and 28 px on Tickets and Backlog, so screens did not look like one app, and the large size wrapped ticket titles to three lines on a phone.
- **S15 Section gaps come from the page, not the section.** Between page sections the gap is 32 px under 640 px and 48 px from 640 px (§4.3), with the `--line` divider; a section adds no outer margin of its own. Related blocks (Sub-tasks then Links) sit 16 px apart. Why: Links to Comments measured about 140 px of blank space on the phone.
- **S16 Repeated changes fold into one row.** In recent changes (Home, Space home), consecutive changes by the same person through the same key (or both without a key) within one hour, with nothing else between them, show as one row: the compact actor line, then "created 8 tickets", "edited 3 pages" or "made 5 changes" (mixed kinds), and a ghost mini **Show all (8)** disclosure (`aria-expanded`). Under it, one muted line names what changed: up to three titles (each page once, newest first) and "and N more" ("issue-tracker, SKILL, MCP and 3 more"), plain text cut with an ellipsis. The disclosure opens the rows in place without repeating the actor line, because the run's header already says who and when: each inner row is the title link, "in <space>" when shown, the one-line summary and the short time. A run of one is an ordinary row. Grouping happens in the browser on the rows already loaded; "Show older changes" keeps working and a run that crosses a page boundary is two rows. Why: on the owner's phone Recent changes was eight "Created by Hanan via Claude Code" rows in a row, so an agent's busy hour buried everything else.

**Phone (under 800 px unless the line says otherwise)**
- **P1 Space bar, not the Pages band (under 1024 px).** The tinted band with a bordered "Pages" button becomes one 44 px row on `--surface` with a 1 px `--line` bottom: a ghost button with the sidebar icon, the space name (600) and a chevron, `aria-expanded`, accessible name "<space name>: pages and tickets", opening the existing drawer. The drawer's close button moves to the top right, on the space header's line, out of the Pages heading. Under 1024 px breadcrumbs drop their first crumb (the space name), because the bar shows it. Why: the button said "Pages" but the drawer also holds Tickets and the space settings, and the band cost 108 px on every space screen.
- **P2 Page view.** Edit page (primary) and More, as built (§7, Page actions); Watch is a More item.
- **P3 Ticket view top.** Breadcrumbs; the key row (type icon, key, and a copy icon button, 44 px on touch, labelled "Copy key TRIB-74", with "Copied" announced; no visible "Copy key" text); the title; then one action row: the interactive status lozenge on the left, **More** and **Edit** on the right. More holds Watch (or Stop watching), History, Download Markdown, Print or save as PDF, and Move to trash last. The field panel then starts with Assignee; the status is not repeated in it. Desktop keeps the status at the top of the field panel. Why: the status is what people change most from a phone, and it gives the row its focal control.
- **P4 Field panel without a box.** On the phone the panel has no border and no padding, a hairline above and below; rows are 44 px with the label (88 px) and the value centred on one line. Why: a bordered box inside the page cost 34 px of width, and labels sat higher than their values.
- **P5 Ticket order and activity.** Title and actions, fields (folded, S9), text, Sub-tasks, Links, Comments, Activity. Activity shows the newest three events and a ghost **Show all activity (7)**, which reads **Show less** once open (every width). Why: the text came after 600 px of fields, and ten activity lines followed the comment box.
- **P6 Comment box.** No avatar column on the phone (the field is full width; desktop keeps the avatar). The hint is one line at every width: "Markdown and @mentions work." Editors on a device with a mouse also see "Drop or paste a file here." and "Ctrl+Enter posts." (S10). **Attach file** (ghost, paperclip and label) and **Post comment** (secondary) share one row, aligned to the field's right edge. With no comments the heading drops its "0" and the empty line becomes the field's placeholder, "Ask a question or leave a note for the next reader." (the visible label "Add a comment" stays, §5.10). Why: the owner's screenshot shows a three-line hint, a meaningless keyboard tip and buttons that do not line up with the field.
- **P7 Ticket rows.** The phone ticket list (and My tickets, Home's Assigned to you, an epic's tickets) uses one row shape: line 1 type icon, key (Mono, `--ink-muted`), the Blocked marker, and the status lozenge at the right end; line 2 the title (two lines at most) with, at the right end, the priority glyph and word when it is not Medium (S13) and the 24 px assignee avatar or an empty slot (S12). 60 px with a one-line title, about 80 px with two (`--row-phone-h` 60 px). The whole row is the link, as today. Check boxes show only in select mode: editors get a ghost **Select** button (`aria-pressed`) beside Filters; on, each row gets its box at the start of line 1 and the bulk bar appears with the first tick; **Done** in the bar, or Escape, leaves select mode and clears the selection. Why: the check box column and the stacked priority made each row about 100 px, four tickets per screen.
- **P8 Backlog.** Rows use the P7 shape without labels (they stay on the ticket). **Move to** becomes a 44 px ⋯ icon button ("More actions for TRIB-48") at the end of line 1, opening the same menu; the drag grip is hidden on the phone. A sprint box header is two lines: the name and the Active chip, with a ⋯ menu (Edit, Start sprint or Complete sprint, Sprint report) at the end; then the dates and counts in `--ink-muted`. Why: a backlog row took four lines and a sprint header three rows of controls.
- **P9 Board.** Under the sprint name: one meta line ("Dec 28 to Jan 8 · 14 days left · 1 ticket, 0 done"), then **Create ticket** (primary) and More (Complete sprint, Sprint report). The Filters button is the first item of the column tab row, and the tabs scroll beside it. The selected column's own heading is hidden, because its tab says the same. Why: the first card started 535 px down the screen.
- **P10 Editor.** In Edit page, New page and the create ticket dialog the formatting toolbar is one row that scrolls sideways inside its sticky box (44 px buttons), never three rows. The save bar is sticky at the bottom of the screen at every width (`position: sticky; bottom: 0`, `--surface`, 1 px `--line` top, `env(safe-area-inset-bottom)` padding): **Save page** (primary), Cancel and the save state. "What changed" stays in the form above the bar. Why: on the phone Save page sat 126,000 px down a long page, and the three-row toolbar covered 150 px while typing.
- **P11 Create ticket is a sheet on the phone,** as §5.25 already says: full height (`100dvh`), no outer margin, the footer at the bottom. Why: it opened as a floating dialog and the description box pushed every other field out of view.
- **P12 Data tables stack into short blocks** (§5.17). Why: one user took 560 px and one member 620 px.
- **P13 Audit log filters** (Administration and Space settings) use the Filters button and sheet of the ticket list under 800 px. Why: five fields stood before the first event.
- **P14 Search.** No Search button: results update as you type, and Enter (the field has `enterkeyhint="search"`) runs the search at once. The Space select shows only when you can see more than one space. Results use the compact actor line. Why: the button duplicated what typing already does, and a single-space wiki had a select with one choice.
- **P15 History.** Rows use the compact actor line with the version link; the tick box is 24 px with a 44 px hit area; **Compare two versions** is the only button (S7) and is secondary until two versions are ticked, then primary. Why: names and key labels wrapped over three lines, and a washed-out disabled primary read as broken.

**Desktop (1024 px and up; D1 from 800 px)**
- **D1 Account menu.** The header's right side is the bell and one account button: the 24 px initials avatar, the display name and a chevron (accessible name "Account menu, <name>", `aria-expanded`). It opens the phone Menu's panel (§5.2) without the Inbox row, which the bell covers: Profile, Administration (site admins), the theme toggle, Log out (with the drafts question of §5.6). Administration, "Switch to dark theme", the name and Log out leave the bar. It uses the existing `HeaderMenu` chunk, so first loads get smaller, not bigger. Why: five loose text links made the header the busiest part of every screen, and at 820 px they squeezed the search field to "Sea".
- **D2 Page view title row:** Watch, More, Edit page (S2). More, in order: History, Attach file, Move to, New page, Use as a template, Download Markdown, Print or save as PDF, Comment on selection (while text is selected), Move to trash. Why: at 1440 px the row wrapped and left Edit page alone on a second line.
- **D3 The sidebar lists the ticket views.** Under the Tickets heading: Board (the active sprint's name on the right, muted), Backlog, List, Epics and Reports, each a `SidebarLink` with its §4.5 icon (Reports gets a new 16 px "chart" glyph: three bars rising, square caps). The in-screen Board, Backlog, List, Epics and Reports tabs show only under 1024 px, where the sidebar is a drawer. Why: one "Tickets" row under a "Tickets" heading did not tell anyone where the board is, and showing both the rows and the tabs would be the same choice twice.
- **D4 One-line filter row.** The ticket list and board filters drop their stacked labels: each select keeps a visually hidden label and names the field in its first option ("Any status", "Any assignee", "Any type", "Any priority", "Any epic"); the Label field has a hidden label and the placeholder "Label". After them: Sort (a select reading "Sort: Rank"), Columns, and one **Saved filters** menu holding "Save current filters…" first and the saved filters under it (it replaces the separate Save filter and Saved filters buttons; their panels and states, §5.25, are unchanged). The row wraps only when the screen is too narrow. Recorded exception to §5.10 (labels above fields): in a filter row the chosen value names itself (a status, a person, a type), and the labels repeated that seven times. Why: two rows and 130 px of labels before the first ticket.
- **D5 Ticket table.** The type icon moves into the Key cell (icon, then key) and the Type column goes; Updated never wraps and uses the short time (§5.3); an empty Points cell is empty, not a dash. Why: "4 days ago" wrapped onto two lines in every row.
- **D6 Home.** The wide column (up to 720 px, left) holds what is about you, the narrow one (280 px, right) what you browse: wide: Unread for you, Assigned to you, Recent changes; narrow: Your spaces with Create space. Phone order: Unread for you, Assigned to you, Your spaces, Recent changes. Assigned rows are ticket rows (P7 on the phone; on desktop one line: type icon, key, title cut with an ellipsis, status lozenge at the end), not a three-column table. Why: assigned titles wrapped in a 344 px column next to a half-empty wide one, and what is yours should be the first thing you see.
- **D7 Space settings keep the space sidebar** (as §5.16 already says) and lose "Back to <space>". Why: Settings dropped the sidebar, so you lost where you were.
- **D8 Wide tables use the main column.** The audit logs, Users, Groups, Members and Trash use the full main column, not the 720 px reading column. In the audit log the key mark is `compact` (glyph only, the key name in its tooltip), and the event code shows only in the row's details panel when the event has a label; an event without a label shows its code once. Why: at 1440 px the key name broke letter by letter inside a 720 px table with 400 px of empty space beside it (review 5, t2).
- **D9 Four board columns fit a laptop:** `--board-col-w` is 220 px, so To do, In progress, In review and Done fit at 1280 px beside the sidebar without a sideways scroll. Why: Done was cut off at 1280 px.
- **D10 Ticket view** follows P3's key row (copy icon button), S8, S9 and P5 at every width; the title row keeps Watch, More and Edit (S2), with History and Move to trash in More.

**Per-screen decisions**

| Screen | Focal point | Primary | Phone | Desktop |
|---|---|---|---|---|
| Sign in | The form | Log in | Unchanged (clean) | Unchanged |
| Home | Unread and Assigned to you | Create the first space, empty site only | D6 order; compact recent rows (S5); no space key (S7) | D6 columns; Assigned as rows |
| Space home | Top-level pages | none (Space settings secondary) | P1 bar; compact recent rows | Key and role once under the title |
| Page view | The text | Edit page | P1, P2; compact actor line under the title | D2 |
| Page edit, New page | The text | Save page | P10 toolbar row and sticky save bar | P10 sticky save bar |
| History | The version list | Compare two versions (once two are ticked) | P15 | S7, P15 |
| Diff | What changed | none (Restore version secondary) | Unchanged | Unchanged |
| Tickets list | The rows | Create ticket | P7, Select mode | D4, D5 |
| Board | The cards | Create ticket | P9 | D3, D4, D9, S12 |
| Backlog | The rows | Create ticket | P8 | S12, S13; sprint header actions stay visible (room) |
| Epics | The epics | Create epic | Unchanged; "32 of 33 done" without ", no points" | Same |
| Reports | The charts | none | Unchanged | Unchanged |
| Ticket view | Title, status and text | Edit | P3 to P6 | D10, S8, S9 |
| Create ticket | Title field | Create ticket | P10, P11 | P10 |
| Search | The results | none | P14 | Compact rows; Space select only with several spaces |
| Inbox | Unread rows | none (Mark all read secondary) | Unchanged | Unchanged |
| Profile | The profile form | Save profile | S1 (Change password secondary), S14 | Same |
| Space settings | The current tab | The tab's save button | S11 tab row; P12 tables | D7, D8 |
| Admin users, audit | The table | Create user (Users) | P12, P13, S11 | D8 |
| Header and Menu | none (chrome) | none | Unchanged Menu panel | D1 |

## 8. Voice and copy

Precise, plain, helpful. Write like a careful colleague, not a marketing page.

- Sentence case. No em dashes (R-02). No exclamation marks in system messages.
- Say what happened, with the number: "Saved as v15", "3 pages link here", "Restored v9 as v16".
- Name the next action in empty and error states (§6).
- Banned words (R-16): seamless, powerful, effortless, revolutionary, AI-powered, magic, supercharge.
- Agents are named by their key's label ("Made by Claude Code with Bayu Santoso's API key"), never "AI" or "the bot".
- Indonesian UI translation is a later phase. Keep strings in one file per screen from M1, so they can be translated.

## 9. Implementation notes

- Epic, sprint and custom field UI (M4 tickets 07 to 09) added no token: every size and colour reuses an existing one.
- Ticket size tokens (M4 ticket 04): `--lozenge-h` 22 px (status lozenge), `--glyph` 12 px (status glyph in the picker), `--field-label-w` 96 px and `--field-panel-w` 300 px (ticket fields column). The activity stream line sits at `calc(var(--avatar-sm) / 2 - 1px)`, the avatar centre.
- Board size tokens (M4 tickets 05 and 07): `--board-col-w` 220 px (a board column's minimum width; 240 before the tidy-up round, §7.1 D9), `--row-phone-h` 60 px (a phone ticket or backlog row, §7.1 P7), `--col-empty-h` 64 px (the dashed empty column box), `--points-h` 20 px (the points chip), `--backlog-row-h` 36 px (a backlog row) and `--chart-h` 240 px (the burndown chart's height; its width is the container's).
- Chart colour tokens (growth round, renamed in fix round 4): `--chart-todo`, `--chart-progress`, `--chart-done`, three series colours for the Reports charts, each at least 3:1 against the surface and the next band, in both themes (values in §5.25, Reports tab).

- **Component-based** (owner, 2026-12-14). Every component in §5 is a Svelte component; screens only compose them. Structure, rules and the component catalogue: [docs/FRONTEND.md](docs/FRONTEND.md).
- **Tokens** are CSS custom properties in `web/src/styles/tokens.css`, the only file with colour values: `:root` for light, a dark block on `[data-theme="dark"]`, plus `@media (prefers-color-scheme: dark)` when no override is set. Component styles are scoped inside each `.svelte` file.
- **Theme toggle:** sets `data-theme` on `<html>` and stores it in `localStorage`. A tiny script in `<head>` (a file, not inline, because of the CSP) applies it before first paint, so there is no flash.
- **Editor styles:** Tiptap is headless. Style its content with the same CSS as the page view, so the editor and the rendered page cannot drift.
- **Mermaid theme:** use `theme: 'base'` with `themeVariables` taken from the tokens. Pass the light or dark values when the theme changes.
- **No CSS framework.** No Tailwind, no component library. The CSS for phase 1 should stay under about 25 KB before gzip.
- **Fonts (M4 restyle, ticket 03).** Self-hosted WOFF2 only, no font CDN, so the CSP stays same-origin. `web/src/styles/fonts.css` declares the `@font-face` rules and points at the files inside `@fontsource-variable/public-sans` (latin and latin-ext, family name `Public Sans`, weight range 400 to 700), `@fontsource/red-hat-mono` (400, latin and latin-ext) and `@fontsource/source-serif-4` (600, latin only, wordmark only). Own `@font-face` rules were used instead of the packages' CSS because the variable package's CSS also pulls in the Vietnamese file. The two Atkinson packages are removed in the same change. The wordmark ships the full latin file, not the subset (§4.2).
- **Token changes (M4).** Existing token names keep their meaning and take the values in §4.1, §4.3 and §4.4. New tokens: `--font-wordmark`, `--t-wordmark`, `--t-wordmark-lh` and `--t-wordmark-ls` only. No token is renamed.
- **Token changes (spacing round, §4.3).** New: `--s-0` and the role tokens `--page-x`, `--page-top`, `--header-x`, `--column-gap`, `--section-gap`, `--block-gap`, `--head-gap`, `--group-gap`, `--panel-pad`, `--row-pad-y`, `--row-pad-x`, `--item-pad-y`, `--field-gap`, `--control-gap`. Renamed, because their names described a place and not the role: `--main-pad-x` and `--main-pad-x-mobile` become `--page-x` (one token with breakpoint values), `--main-pad-top` becomes `--page-top`, `--rail-gap` becomes `--column-gap`.

## 10. Open decisions

| Item | Owner decides |
|---|---|
| Logo: a drawn mark next to the wordmark (a stream joining a river would fit the motif) | The Source Serif 4 wordmark is the logo from 2026-12-20. A drawn mark is still `[DECIDE]` later; none is invented until then (R-23). |
| Typography | Decided 2026-12-20: Public Sans for all text, Red Hat Mono for code and keys, Source Serif 4 for the wordmark only (§4.2). Replaces Atkinson Hyperlegible (2026-12-14). |
| Custom icons vs Phosphor stopgap | Decided 2026-12-15: custom set (§4.5) |
| Colours | Decided 2026-12-21: Channel palette, navy action and berry accent on cool Slate neutrals (§4.1), picked from three blues on the real board. Replaces the Reed palette (2026-12-20), which replaced Kingfisher and Slate (2026-12-14). |
| Visual direction (M4) | Decided 2026-12-20: Reed, unchanged except the serif wordmark from Estuary. Chosen over Estuary, Ledger and the combined Delta. Board: the status line at the top. |

## 11. Delivery gate

Every UI change runs the antislop Delivery Gate (all four blocks) plus the UI skill checklist before it ships. That includes a recorded click-through in both themes and at the mobile width (R-35).
