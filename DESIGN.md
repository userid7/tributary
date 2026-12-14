# Tributary design system

Status: **proposed direction, v0.1 (2026-12-14).** The agent wrote this direction at the owner's request, from the owner's answers below. Agent-written direction tends toward generic taste, so treat every choice here as a proposal to react to, not a settled brand. Things to replace are marked `[DECIDE]`.

Product and data rules live in [`docs/SPEC.md`](docs/SPEC.md). This file covers only how Tributary looks, sounds and behaves.

## 1. Direction

### Owner's brief

- **Personality:** precise, reliable, knowledgeable.
- **Feel:** like a good code editor, but easy for non-technical people. Developers, product and QA should all understand a screen in one look.
- **Theme:** light and dark, with a toggle.
- **Reference feeling:** Confluence, but fresher and more modern. Same mental model (spaces, a tree, pages). Not the same look.
- **Logo:** the word "Tributary" for now.

### Design Read

> Reading this as: a daily-use knowledge workspace (an app, not a landing page) for mixed teams of developers, product and QA, in a calm, precise, editorial-tool style, dial **ENERGY 1 / RHYTHM 2 / MOTION 1**.

| Dial | Value | Why |
|---|---|---|
| ENERGY | 1, calm | People spend hours inside it. The content is the loud part, not the chrome. |
| RHYTHM | 2, consistent with a few breaks | Every screen shares one shell. The page view, the diff and the inbox each get their own composition, because they do different jobs. |
| MOTION | 1, hover and focus only | Motion costs attention in a tool you read in. State changes are instant or near-instant. |

### What Tributary is not

- **Not a Confluence clone (R-30).** We keep the *structure* people know: spaces, a left page tree, breadcrumbs, a content column. We do not take its colour (Atlassian blue), its icons or its typography.
- **Not "AI-looking".** No gradients, glow, sparkle icons or "AI" badges. Agents are first-class here, so they are shown plainly, as people's tools, with a text label (see §5.3).

## 2. Principles

Each one is a tie-breaker for a design argument.

1. **The page is the product.** Chrome steps back. Each screen has one focal point: the page text, the diff, or the notification you came for.
2. **Readable in one look.** Every screen answers three questions without scrolling: *Where am I?* (breadcrumbs), *What is this?* (title and status), *Who touched it and when?* (actor line).
3. **Humans and agents are both visible, and never confused.** Every change says who made it. Agent work carries a "via" label. It is never hidden, and it is never dressed up.
4. **Quiet until it is about you.** Ordinary activity is neutral grey and ink. Only things addressed to *you* (mentions, unread notifications) use the accent colour.
5. **Precise feedback.** Every action says what happened ("Saved as version 14"), and every empty or failed screen says why and what to do next.

## 3. Identity motif: streams

**The motif:** thin 1 px "stream lines" that show how things flow into each other.

- **Page tree:** children hang off a vertical line from their parent, like tributaries joining a river. The line shows nesting depth better than indentation alone, which matters in deep trees.
- **History timeline:** versions sit on one vertical line. Versions made by an agent join the line from a short side branch, so a glance down the history shows where agents contributed.
- **Comment threads:** replies hang off their parent comment with the same line.

**Rules:**
- 1 px only, colour `--line`.
- Square ends, no curves, no animation.
- Use it only where it shows real structure (tree, lineage, thread). It is never decoration. A line that connects nothing gets removed (R-31).

## 4. Foundations

### 4.1 Colour

**Palette logic (R-29): two core colours, one accent, plus neutrals.**

| Role | Name | Why |
|---|---|---|
| Core 1 | **Kingfisher blue** (`--action`) | The bright river blue of the kingfisher, the bird that lives on riverbanks. Used for everything you can act on: links, primary buttons, focus, selected tree item. Brighter and fresher than a navy, and clearly not Confluence blue. |
| Core 2 | **Silt** (warm neutrals) | Off-white paper and warm greys instead of cold blue-grey, so long reading sessions feel like paper, not a dashboard. |
| Accent | **Kingfisher orange** (`--accent`) | The bird's orange breast. Used only for "this is for you": the unread count, mentions of you, your unread inbox rows. Nowhere else. Blue and orange stay distinct for colour-blind readers. |

**Semantic colours** (green and red) appear only in diffs and alert boxes. They are never decoration.

#### Light theme

| Token | Hex | Use |
|---|---|---|
| `--bg` | `#FBFAF7` | Page background |
| `--surface` | `#FFFFFF` | Content column, inputs, menus |
| `--sunken` | `#F3F1EC` | Sidebar, code blocks, table header |
| `--line` | `#DEDAD2` | Dividers, stream lines, card edges (decorative only) |
| `--line-strong` | `#878F95` | Input and button borders (3.28:1 on white, meets the 3:1 non-text rule) |
| `--ink` | `#1C2326` | Body text, titles |
| `--ink-muted` | `#59636A` | Metadata, timestamps, labels |
| `--action` | `#0A6A86` | Links, primary button background, focus ring, selected tree item |
| `--action-hover` | `#08576E` | Hover on primary |
| `--on-action` | `#FFFFFF` | Text on primary buttons |
| `--accent` | `#C2541A` | Unread badge background |
| `--on-accent` | `#FFFFFF` | Text on unread badge |
| `--accent-tint` / `--accent-ink` | `#FBE7DA` / `#8C3A0E` | Mention-of-you chip, unread inbox row |
| `--add-bg` / `--add-ink` | `#E3F1E4` / `#1F5A2A` | Diff insertions, TIP alert |
| `--del-bg` / `--del-ink` | `#F8E1E0` / `#8B1E1E` | Diff deletions, CAUTION alert, destructive button text |

#### Dark theme

| Token | Hex |
|---|---|
| `--bg` | `#121618` |
| `--surface` | `#181D20` |
| `--sunken` | `#0E1214` |
| `--line` | `#2A3236` |
| `--line-strong` | `#66727A` (3.44:1 on surface) |
| `--ink` | `#E6E9EA` |
| `--ink-muted` | `#9AA5AB` |
| `--action` | `#4FB8D6` |
| `--action-hover` | `#74C8E0` |
| `--on-action` | `#06222B` |
| `--accent` | `#F08A4B` |
| `--on-accent` | `#1F0D03` |
| `--accent-tint` / `--accent-ink` | `#3B2414` / `#F5A877` |
| `--add-bg` / `--add-ink` | `#17311D` / `#9FD8A8` |
| `--del-bg` / `--del-ink` | `#3A1A1A` / `#F2A7A7` |

#### Neutrals: Slate (proposed) vs Silt (v0.1) `[DECIDE]`

The 2026-12-14 design review found the warm Silt neutrals (cream paper, warm greys) read as a notebook, not as a work tool. **Slate** is a cool neutral set tuned toward the Kingfisher blue. The brand colours above stay the same. Both are switchable in the design mock (Tweaks › Neutrals). Slate is the proposal.

| Token | Slate light | Slate dark | Use |
|---|---|---|---|
| `--surface` | `#FFFFFF` | `#151A1E` | Content area, header, inputs, menus |
| `--chrome` | `#F6F7F8` | `#0F1316` | Sidebar, search field, small tags |
| `--sunken` | `#F0F2F4` | `#0F1316` | Code blocks, inline code, avatars |
| `--hover` | `#EEF1F3` | `#1E252A` | Hover and open state of rows, icon buttons, ghost buttons |
| `--line` | `#E1E5E8` | `#262E34` | Dividers, stream lines, card edges |
| `--line-strong` | `#8A949C` | `#65717A` | Button and input borders (3.09 and 3.50:1, non-text) |
| `--ink` | `#161B1F` | `#E5E9EC` | Text |
| `--ink-muted` | `#57616A` | `#98A3AB` | Metadata, labels, icons at rest |
| `--sel-bg` / `--sel-line` | `#E3F1F6` / `#BFDDE8` | `#12313B` / `#1D4756` | Selected tree row, pressed toolbar button, NOTE alert |

New tokens for both neutral sets: `--chrome`, `--hover`, `--sel-bg`, `--sel-line`. Silt values: chrome `#FBFAF7` / `#121618`, hover `#EEEBE4` / `#20272B`, sel as Slate.

**Why dark is not the default:** Tributary is for reading and writing documents, and most of its users are not developers. The theme follows the operating system setting (`prefers-color-scheme`), and a toggle in the header overrides it, remembered per browser (R-21, R-34).

#### Measured contrast (WCAG AA)

Checked with the antislop contrast tool on 2026-12-14.

| Pair | Ratio | Result |
|---|---|---|
| ink on bg (light) | 15.27 | pass |
| ink-muted on sunken (light) | 5.44 | pass |
| ink-muted on surface (light) | 6.14 | pass |
| action on bg (light) | 5.88 | pass |
| action on surface (light) | 6.14 | pass |
| action on sunken (light) | 5.44 | pass |
| on-action on action (light) | 6.14 | pass |
| on-action on action-hover (light) | 8.08 | pass |
| on-accent on accent (light) | 4.59 | pass |
| accent-ink on accent-tint (light) | 6.43 | pass |
| add-ink on add-bg (light) | 7.04 | pass |
| del-ink on del-bg (light) | 7.31 | pass |
| line-strong on surface (light, non-text) | 3.28 | pass 3:1 |
| ink on bg (dark) | 14.92 | pass |
| ink-muted on surface (dark) | 6.75 | pass |
| action on bg (dark) | 7.94 | pass |
| action on surface (dark) | 7.41 | pass |
| on-action on action (dark) | 7.20 | pass |
| on-action on action-hover (dark) | 8.72 | pass |
| accent on surface (dark) | 6.83 | pass |
| on-accent on accent (dark) | 7.56 | pass |
| accent-ink on accent-tint (dark) | 7.42 | pass |
| add-ink on add-bg (dark) | 8.61 | pass |
| del-ink on del-bg (dark) | 8.09 | pass |
| line-strong on surface (dark, non-text) | 3.44 | pass 3:1 |
| Slate: ink on surface (light) | 17.35 | pass |
| Slate: ink-muted on chrome (light) | 5.89 | pass |
| Slate: ink-muted on hover (light) | 5.57 | pass |
| Slate: action on sel-bg (light) | 5.32 | pass |
| Slate: line-strong on surface (light, non-text) | 3.09 | pass 3:1 |
| Slate: ink on chrome (dark) | 15.29 | pass |
| Slate: ink-muted on surface (dark) | 6.81 | pass |
| Slate: ink-muted on chrome (dark) | 7.25 | pass |
| Slate: ink-muted on hover (dark) | 6.03 | pass |
| Slate: action on sel-bg (dark) | 5.99 | pass |
| Slate: line-strong on surface (dark, non-text) | 3.50 | pass 3:1 |
| Silt: ink-muted on hover (light) | 5.16 | pass |

Still to check in M0: Mermaid's theme colours.

### 4.2 Typography

**Decided (owner, 2026-12-14): Atkinson Hyperlegible Next + Atkinson Hyperlegible Mono.** Chosen over IBM Plex and Source after comparing all three in the design mock.

- **Reason:** it was designed by the Braille Institute for maximum legibility, so every letter is easy to tell apart (`Il1`, `O0`, `rn`/`m`). That fits a tool read all day by developers, product and QA alike, and it gives Tributary a clear accessibility story. Its Mono gives code, versions and API keys the code-editor precision.
- **Licence:** SIL Open Font License.
- **Delivery:** self-hosted WOFF2, Latin and Latin Extended subsets, embedded in the binary. Files: Next 400, 500, 700; Mono 400. Budget about 150 KB total. No font CDN (runtime network dependency, privacy).
- **No serif.** Page titles and the wordmark get their weight from **Next 700**, not from a second family. This keeps one voice across the product.

**Where each style goes:**
- Next 700: page titles (`h1` on the page view) and the wordmark.
- Next 600: headings inside page content, and emphasis in the UI.
- Mono 400: code, inline code, version numbers (`v14`), API keys, usernames in `@mentions`, the "via" tag.
- Next 400 / 500: everything else.

**Scale** (rem, base 16 px):

| Token | Size / line-height | Use |
|---|---|---|
| `--t-title` | 2.0 / 1.2, Next 700, tracking -0.015em | Page title |
| `--t-h2` | 1.5 / 1.3, Sans 600, tracking -0.01em | Heading 2 in page content |
| `--t-h3` | 1.25 / 1.35, Sans 600 | Heading 3 |
| `--t-h4` | 1.0625 / 1.4, Sans 600 | Heading 4 |
| `--t-body` | 1.0 / 1.6, Sans 400 | Page text, comments |
| `--t-ui` | 0.875 / 1.45, Sans 400 or 500 | Buttons, sidebar, metadata |
| `--t-small` | 0.8125 / 1.4, Sans 400 | Timestamps, helper text |
| `--t-code` | 0.875 / 1.55, Mono 400 | Code |

**Rules:**
- Sentence case everywhere.
- No uppercase labels with wide letter-spacing (R-06).
- Reading width is at most 72 characters (content column 720 px).
- **Only the sizes in this table.** The review found seven ad-hoc sizes in the v0.1 mock; that drift is the first thing that makes a tool look unfinished.
- **Headings sit with what follows them:** h2 has 40 px above and 12 px below, h3 32 and 8. Equal space above and below makes headings float.

### 4.3 Spacing

A 4 px base scale: `4, 8, 12, 16, 24, 32, 48, 64` (`--s-1` to `--s-8`).

- **Inside components:** 4 to 12.
- **Between related blocks:** 16 to 24.
- **Between sections of a page** (content, then backlinks, then comments): 48, with a `--line` divider. That bigger gap is the rhythm break that says "new part of the page" (RHYTHM 2).

### 4.4 Radius, borders, elevation

| Token | Value | Use |
|---|---|---|
| `--r-1` | 4 px | Chips, tags, tree rows, inline code, avatars, toolbar buttons |
| `--r-2` | 6 px | Buttons, inputs, search, alert boxes, code blocks, figures |
| `--r-3` | 8 px | Menus, popovers, dialogs, toasts |
| none | 0 | Sidebar, header, content column, tables |

- **Why small:** sharp, small corners read as precise. Large, round corners read as playful (R-11). Nothing is pill-shaped.
- **Borders** separate things. **Shadows** mean "floating above the page" and appear only on menus, the mention picker, dialogs and toasts (R-12). Light: `0 8px 24px rgb(22 27 31 / 0.10), 0 1px 2px rgb(22 27 31 / 0.06)`. Dark: `0 8px 24px rgb(0 0 0 / 0.45)` plus a 1 px `--line` ring, because a shadow alone disappears on a dark ground.
- The sticky editor toolbar and save bar also float, so they carry the same shadow.
- No glass, no blur, no glow (R-10, R-13).

### 4.5 Icons

- Labels come first. An icon appears only where space is tight and the meaning is universal.
- **The set:** a small custom inline-SVG set, drawn on a 16 px grid, 1.5 px stroke, square caps and mitred joins. The square ends echo the stream lines and avoid the rounded "default library" look (R-04).
- **Phase 1 list (12 icons):**
  - search
  - bell (notifications)
  - eye / eye-off (watch)
  - comment
  - paperclip (attachment)
  - clock (history)
  - chevron (tree expand)
  - plus (new page)
  - pencil (edit)
  - trash
  - gear (settings)
  - sun / moon (theme)
- No sparkles, robots or magic wands for agents. Agents are shown by a text label (§5.3).
- `[DECIDE]` If drawing 12 icons is too much work, use Phosphor "Regular" as a stopgap and record that override here.

### 4.6 Motion (MOTION 1)

- Allowed:
  - `120ms ease-out` on colour, background and border for hover, focus and press
  - `160ms` opacity for menus opening
  - nothing else
- No entrance animations, no skeleton shimmer, no pulsing (R-19).
- With `prefers-reduced-motion: reduce`, all transitions are `0ms`.

### 4.7 Layout grid

| Part | Size |
|---|---|
| Header | 52 px tall, `--surface`, 1 px `--line` bottom |
| Sidebar | 264 px, `--chrome`, 1 px `--line` right |
| Content column | 720 px max |
| Right rail | 224 px, 56 px gap from the content, sticky |
| Main padding | 24 px top, 40 px sides (16 px under 860 px) |

All spacing comes from the 4 px scale in §4.3. Rows in the sidebar are 30 px tall, buttons 34 px, icon buttons 34 px square.

## 5. Components

Every component below has written states. "Default, hover, focus, active, disabled" apply to every interactive element. Focus is always a **2 px `--action` outline with 2 px offset**, and is never removed (R-32).

### 5.1 Buttons

| Variant | Look | Use |
|---|---|---|
| Primary | `--action` background, `--on-action` text | **One per screen:** Edit page in the page view, Save page in the editor, Create page in dialogs |
| Secondary | `--surface` background, `--line-strong` border, `--ink` text | Cancel, Post comment, Mark all read |
| Ghost | No border, `--ink-muted` text, `--hover` background on hover | Watch, History, Reply, Copy, Open full size |
| Icon | 34 px square, ghost look, `aria-label` and `title` | More actions (⋯), theme, bell |
| Destructive | Secondary look with `--del-ink` text | Move to trash. Always followed by a confirm. |

- Height 34 px on desktop (28 px "mini" inside figures, toasts and comment rows), **44 px tap target on touch** (R-03).
- Every button has a visible hover state. A control that does not react to the pointer reads as broken.
- Labels are verb + object: "Save page", "Create API key", "Restore this version". Never "Submit", "OK" or "Get started" (R-15).
- No arrows on buttons (R-08).

### 5.2 Header (app shell)

Left to right:
1. Wordmark "Tributary" (Atkinson Next 700, 17 px, `--ink`), which links home
2. Search field, centred, up to 420 px, on `--chrome`, with a `/` key hint (`/` focuses it)
3. Theme toggle
4. Bell with unread count (a `--accent` badge, shown only when the count is above 0)
5. Avatar menu

The space switcher lives at the top of the sidebar: a 28 px `--action` tile with the space's first letter, the space name, and its page count.

The avatar is the user's **initials** on `--sunken`, never a generated face (R-23).

### 5.3 Actor line (the signature component)

Shown under every page title, on every version, comment and notification. It is how Tributary keeps "who did this" visible:

```
Edited by Hanan Abiyyi · via Claude Code · v14 · 2 hours ago
```

- **Name:** `--ink`, weight 500.
- **"via Claude Code":** Atkinson Mono, `--ink-muted`, with a 1 px `--line-strong` border and `--r-1`. It's a plain tag that reads like a label on a tool, not a badge with a glow.
- **`v14`:** Atkinson Mono, links to that version.
- **Time:** relative ("2 hours ago"), with the exact time in a `title` attribute and `<time datetime>`.

### 5.4 Page tree

- Sits in the left sidebar on `--chrome`, 264 px wide, under the space switcher, the "Recent changes" and "Trash" links, and a "Pages" label with a New page (+) icon button.
- Each item is a disclosure (`<details>`) with a chevron, its title and a stream line to its children.
- **Rows:** 30 px, `--r-1`, `--hover` on hover.
- **Selected page:** `--sel-bg` row, `--action` text, weight 600, plus a 2 px `--action` mark on the stream line at that level. The mark sits on the line, so it marks real state, not decoration.
- **Keyboard:** arrow keys move between items, Right and Left expand and collapse, Enter opens.

### 5.5 Page view (focal point: the text)

Top to bottom:
1. Breadcrumbs (links, `--ink-muted`, `/` separators)
2. Title row: the title on the left, actions on the right in this order: Watch (ghost, pressed state in `--action`), History (ghost), ⋯ (icon: Copy link, Move to…, Move to trash), **Edit page** (primary)
3. Actor line with the author's initials avatar
4. Content
6. Divider
7. "Linked from" (backlinks)
8. Attachments
9. Divider
10. Comments

On screens 1180 px and wider, a 224 px sticky right rail holds, in order: **On this page** (h2 links from the content, current one marked with a 2 px `--action` line), Linked from, Attachments (name plus size in Mono), Watchers (initials stack plus "You and 2 others"). The comments follow the text directly.

- **Code blocks:** a bar above the code with the language in Mono and a ghost **Copy** button that changes to "Copied" for 1.5 s.
- **Diagrams:** a bar under the diagram with "Mermaid diagram" and **Open full size**.
- **Comments:** 30 px initials avatar, name, via tag, time, ghost Reply. Replies hang off a stream line. The composer has the user's avatar, a textarea and a secondary **Post comment** button.
- **Toast:** confirmations ("Saved as v15. 2 watchers were notified.", "Link copied.") appear at the bottom centre in `--ink` on `--surface` colours, `--r-3`, with a Dismiss button. They stay until dismissed or the next action. No timers on important messages.

### 5.6 Editor

- Tiptap styled with the tokens. It sits in a `--surface` column at the same width as the page view, so editing looks like the page you will get.
- **Formatting toolbar,** sticky under the title row: text style, bold, italic, inline code, link | bulleted, numbered, task list | table, callout, Mermaid diagram, page link (`[[ ]]`). 30 px buttons, pressed state `--sel-bg` with `--action` text. Every button has an `aria-label` and a keyboard shortcut.
- A sticky footer bar holds:
  - an optional "Summary of changes" field
  - a **Save page** (primary) button
  - Cancel
  - the save state: "Unsaved changes", "Saving…", "Saved as v15", or "Changed by Rina while you edited. Compare"
- **Mermaid blocks:**
  - preview by default, with "Edit diagram" switching to the code
  - a syntax error shows the code with the error message under it in `--del-ink`
- **Typing `@`** opens a picker of people with access to the space. Typing `[[` opens a picker of page titles.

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

- **Rendered view (default):**
  - inserted text: `--add-bg` / `--add-ink`, underlined with `<ins>`
  - removed text: `--del-bg` / `--del-ink`, struck through with `<del>`
  - Underline and strike-through mean the view still works for colour-blind readers and in high-contrast mode.
- **Raw view:** a monospace line diff with `+` and `-` gutters.
- **Header:** the actor line of both versions, side by side, with a version picker for each.

### 5.9 Mention chip and notifications

- A mention of **you** in page text gets a `--accent-tint` / `--accent-ink` chip. Mentions of other people are plain `--action` links. The accent appears only when the mention is about you (principle 4).
- **Inbox row:**
  - the actor line ("Rina Putri · via Claude Code")
  - what happened ("mentioned you in *Deployment Guide*")
  - the time
  - unread rows have a `--accent-tint` background and weight 500
- **Mark all read** is a secondary button above the list.

### 5.10 Forms

- Labels above fields, always visible. A placeholder never stands in for a label.
- Errors appear under the field in `--del-ink` with what to fix ("Use 2 to 32 lowercase letters, numbers or dashes").
- Example values are honest placeholders (`eng`, `you@company.com`), never fake people (R-38).

### 5.11 API key reveal

- Atkinson Mono on `--sunken`, with a "Copy key" button.
- The text "Copy it now. You won't see this key again." in `--ink`, not hidden in muted grey.

### 5.12 Quick switcher

- Ctrl+K (Cmd+K on macOS) opens a centred dialog on every screen: one search field, then up to 8 page titles with their space and parent path in `--ink-muted`.
- Arrow keys move, Enter opens, Escape closes and returns focus to where it was. Recent pages show before you type.
- `--surface`, `--r-3`, the floating shadow, 560 px wide, 15 vh from the top.
- Empty result: "No page titled *deploy*. Press Enter to search page text."

### 5.13 Mentioned in

Under "Linked from" in the right rail: pages that contain this page's title as plain text without linking to it. Each row has a ghost **Link it** button that turns the first mention into `[[Title]]` as a new version by you.

## 6. States (R-27)

Every list and every data view has three states written out. Each one names the cause and the next action.

| Screen | Empty | Loading | Error |
|---|---|---|---|
| Space tree | "This space has no pages yet." + **Create the first page** | Skeleton rows in the tree column after 300 ms, so fast loads never flash | "Couldn't load pages. Reload the page, or check that the server is running." |
| Search | "No pages match *deploy*. Try fewer words, or search all spaces." | "Searching…" in the results area | "Search failed. Your query is kept, try again." |
| Recent changes | "No changes yet. Edits by you and your team will show up here." | n/a | as above |
| Inbox | "You're all caught up." | n/a | as above |
| Comments | "No comments yet." + the comment box | "Posting…" on the button | "Comment not posted. Your text is kept, try again." |
| Backlinks | Section hidden when empty | n/a | n/a |
| Space you can't see | 404: "This page doesn't exist, or you don't have access to it." | n/a | n/a |
| Editor save | n/a | "Saving…" | "Not saved. Your changes are still here. Check your connection and save again." |

Tributary is a single-page app, so every data view needs its own loading state. Show it only after 300 ms, so fast loads never flash.

## 7. Layout and responsive (R-03)

| Width | Layout |
|---|---|
| < 640 px | One column. The tree opens as a full-height drawer from a "Pages" button. The header collapses search into an icon. Tap targets are 44 px. |
| 640 to 1023 px | The tree is a drawer. The content column is fluid with 24 px side padding. |
| 1024 to 1279 px | The tree sidebar is always visible. The content column is up to 46 rem. |
| ≥ 1280 px | Sidebar, content and a 240 px right rail (backlinks, attachments, watchers). |

- Tables and code blocks scroll horizontally **inside their own box**. The page itself never scrolls sideways.
- Mermaid diagrams scale down to the column width and can be opened full size.

## 8. Voice and copy

Precise, plain, helpful. Write like a careful colleague, not a marketing page.

- Sentence case. No em dashes (R-02). No exclamation marks in system messages.
- Say what happened, with the number: "Saved as v15", "3 pages link here", "Restored v9 as v16".
- Name the next action in empty and error states (§6).
- Banned words (R-16): seamless, powerful, effortless, revolutionary, AI-powered, magic, supercharge.
- Agents are named by their key's label ("via Claude Code"), never "AI" or "the bot".
- Indonesian UI translation is a later phase. Keep strings in one file per screen from M1, so they can be translated.

## 9. Implementation notes

- **One stylesheet,** `assets/v1/tributary.css`. Tokens are CSS custom properties on `:root`, and a dark block on `[data-theme="dark"]` plus `@media (prefers-color-scheme: dark)` when no override is set.
- **Theme toggle:** sets `data-theme` on `<html>` and stores it in `localStorage`. A tiny script in `<head>` (a file, not inline, because of the CSP) applies it before first paint, so there is no flash.
- **Editor styles:** Tiptap is headless. Style its content with the same CSS as the page view, so the editor and the rendered page cannot drift.
- **Mermaid theme:** use `theme: 'base'` with `themeVariables` taken from the tokens. Pass the light or dark values when the theme changes.
- **No CSS framework.** No Tailwind, no component library. The CSS for phase 1 should stay under about 25 KB before gzip.

## 10. Open decisions

| Item | Owner decides |
|---|---|
| Logo: replace the wordmark with a real mark (a stream joining a river would fit the motif) | `[DECIDE]` later. No logo is invented until then (R-23). |
| Typography | Decided: Atkinson Hyperlegible (2026-12-14) |
| Custom icons vs Phosphor stopgap | `[DECIDE]` before M1 |
| Neutrals: Slate (proposed) vs Silt (v0.1), §4.1 | `[DECIDE]` before M1 slice 2 |
| Colours | Decided: Kingfisher palette (2026-12-14). Chosen over Riverbed, Ink and vermilion, and Nightfall in the design mock. |

## 11. Delivery gate

Every UI change runs the antislop Delivery Gate (all four blocks) plus the UI skill checklist before it ships. That includes a recorded click-through in both themes and at the mobile width (R-35).
